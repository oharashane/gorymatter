//! The helicopter in the game (D-134; the owner said "sure" to it, D-124; the plan's words:
//! "Climb and descend on W and S, tilt with the mouse, turn on A and D; the rotor is a real
//! spinning part that chops zombies and breaks on walls"). Its body and its flight are
//! `vehicles/heli.toml` and `gmat::heli`.
//!
//! - **Flying it**: W and S, the mouse and A and D through the assist (`gmat::heli::Pilot`, the
//!   world's `heli_assist`; `HELI_ASSIST=0` for a test), or by hand with it off: W and S move the
//!   collective lever and leave it, the mouse tilts the disc, A and D are the pedals.
//! - **Its engine** starts as you sit (the key turned for you, D-96's starter), and the rotor spins
//!   up on its clutch; E stops and starts it as on every vehicle. Out, by the door or by Q, the
//!   engine stops and the rotor runs down; slow enough, its brake stops it.
//! - **Its rotor through flesh** (`rotor_flesh`): the blades' sweep each tick (each blade's line at
//!   every `gmat::heli::SWEEP_STEP` radians of its turn), as the sword's is swept (D-78), met
//!   against the zombies, the players, the dead and the spiders. What a blade's point does is
//!   what its speed and its mass there decide, by the game's own rules: under a thrown thing's
//!   speed (`GIB_THROWN_SPEED`, D-29) it only knocks; faster, a head comes off (as the sword or any
//!   round takes it, D-88), a limb comes off once the momentum it is given (the part's mass
//!   brought to the blade's speed, against the rotor's inertia there) has added up to what a limb
//!   takes (`limb_takes`, D-88), and the trunk is taken apart when the blade's point brings a
//!   thrown thing's momentum or more (`GIB_THROWN_MASS` at `GIB_THROWN_SPEED`); a player is
//!   struck where it meets them (D-84). The blade passes through what it cuts, giving it only
//!   what cutting it took, and the rotor takes that back: its spin, its push on the airframe, and
//!   the moment at the blade's root (`Built::rotor_struck`).
//! - **Its home** is a helipad on the dealership's roof (D-152, `city::HomeKind::Heli`), made
//!   at the first step after the dump truck, last of all (`make_heli`); it comes home as the
//!   monster truck does (`comeback::Kind::Car`). `PLAY_NO_HELI=1` leaves it and its pad out.

use super::*;
use gmat::heli::{Broke, Keys};

/// The model's name, as its file and the game call it.
pub(crate) const MODEL: &str = "heli";
/// Its paint: an off-white on its cab, cowl and tail, the panels its file colours olive (a hex
/// paint, as the shop's, D-36).
pub(crate) const PAINT: &str = "#d8d2c2";
/// The engine's revs over the rotor's (a piston engine geared down to it: 2,700 rpm at its 400),
/// for the dash and the sound.
pub(crate) const ENGINE_RATIO: f32 = 6.75;
/// The helipad: its middle (x, z) and its floor's height, half its side (m), and the helicopter's
/// heading on it (degrees, 0 along +Z): on the dealership's showroom's roof since D-152 (the owner,
/// 2026-11-11: "lets move the helicopter to be on top of the dealership building, with outdoor
/// stairs to access"; it stood on the open ground west of the dealership at (-140, 185), D-140,
/// and at (84, 180) before), its nose to the town; the stair up the showroom's north side.
pub(crate) const PAD: [f32; 2] = city::DEALER_ROOF_PAD;
pub(crate) const PAD_Y: f32 = city::DEALER_ROOF_TOP;
pub(crate) const PAD_HALF: f32 = 7.0;
/// The half side the paint of a pad is drawn for at its full size (the ring's bars, the H's): the
/// helicopter's own pad on the ground was 18 m across; the roofs' are drawn smaller to scale.
const PAINT_HALF: f32 = 9.0;
pub(crate) const HEADING: f32 = 180.0;
/// Landed (D-138): its skids' clearance under this (m; the assist's own "on the ground"), and
/// moving under this (m/s).
const LANDED: f32 = 0.08;
const LANDED_SPEED: f32 = 0.3;
/// A body struck by the sweep is not struck again for this many ticks (one pass, one stroke).
const AGAIN: u32 = 15;

/// Whether `model` is a helicopter the game flies by its rotor (D-134's, and the robots' attack
/// helicopter, D-205).
pub(crate) fn is_heli(model: &str) -> bool {
    model == MODEL || model == crate::gunship::MODEL
}

/// Whether the assist flies it (the world's `heli_assist`; `HELI_ASSIST=0` turns it off for a
/// test or a comparison).
fn assist(g: &Game) -> bool {
    g.settings.get(settings::K::HeliAssist) > 0.5
        && !std::env::var("HELI_ASSIST").is_ok_and(|v| v == "0")
}

impl Game {
    /// The helicopter at its pad north of the town (D-134), at the first step after the dump
    /// truck, last of all: a body added to a finished place moves every body made after it along
    /// (AGENTS.md); and the paint of every helipad (D-138), drawn and never a body.
    /// `PLAY_NO_HELI=1` leaves them all out.
    pub(crate) fn make_heli(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("PLAY_NO_HELI").is_some() {
            return Ok(());
        }
        for i in 0..self.city.homes.len() {
            if self.city.homes[i].kind == city::HomeKind::Heli {
                self.make_home_car(i)?;
            }
        }
        for i in 0..self.city.helipads.len() {
            let pad = self.city.helipads[i];
            self.make_pad(&pad);
        }
        Ok(())
    }

    /// A helipad's paint where it stands: a square of concrete, a yellow ring and a white H (its
    /// bars along the pad's heading), a few centimetres over its floor (the north band's ground is
    /// drawn a little proud of where it collides), drawn only. Scaled to the pad: the
    /// helicopter's own 18 m across, the roofs' 9.
    pub(crate) fn make_pad(&mut self, pad: &city::Helipad) {
        let at = Vec3::from(pad.at);
        let half = pad.half;
        let k = half / PAINT_HALF;
        let floor = self.floor_at(at.x, at.z, at.y + 1.5);
        let flat = |x: f32, z: f32, hx: f32, hz: f32, y: f32, colour: Value| Vis {
            kind: "box",
            dims: [hx, 0.01, hz],
            at: Vec3::new(x, y, z),
            rot: Quat::IDENTITY,
            colour,
        };
        let mut parts = vec![flat(0.0, 0.0, half, half, 0.04, json!({"hex": "#55534f"}))];
        // the ring: 24 bars round a circle two thirds of the pad across
        let r = half * 2.0 / 3.0;
        for i in 0..24 {
            let a = i as f32 / 24.0 * std::f32::consts::TAU;
            parts.push(Vis {
                kind: "box",
                dims: [0.2 * k.max(0.6), 0.01, 0.82 * k],
                at: Vec3::new(a.cos() * r, 0.06, a.sin() * r),
                rot: Quat::from_rotation_y(-a),
                colour: json!({"hex": "#d6b02a"}),
            });
        }
        // the H, its bars along the pad's length (the helicopter's nose)
        let white = json!({"hex": "#e4e2da"});
        let h = k.max(0.6);
        parts.push(flat(1.4 * h, 0.0, 0.3 * h, 2.4 * h, 0.06, white.clone()));
        parts.push(flat(-1.4 * h, 0.0, 0.3 * h, 2.4 * h, 0.06, white.clone()));
        parts.push(flat(0.0, 0.0, 1.1 * h, 0.3 * h, 0.06, white));
        let id = self.add_obj(None, None, parts);
        let turn = Quat::from_rotation_y(pad.heading.to_radians());
        self.objs[id].fixed = Some((at.with_y(floor), turn));
        self.objs[id].mat = "concrete";
    }

    /// The helipad helicopter `slot` stands on, if it is down on one: on its skids (their
    /// clearance under `LANDED`, as the assist judges it on the ground), still (under
    /// `LANDED_SPEED`), its middle over the pad's square and on its floor's level, not under a roof
    /// pad in the street (D-138: "it should heal people who land"; only the hospital's heals,
    /// `city::Helipad::heals`).
    pub(crate) fn landed_on(&self, slot: usize) -> Option<usize> {
        let v = self.vehs.get(slot)?;
        if !is_heli(v.model) {
            return None;
        }
        let (p, _) = pose(&self.world, v.built.chassis)?;
        let speed = self
            .world
            .body(v.built.chassis)
            .ok()
            .map_or(f32::INFINITY, |b| Vec3::from(b.linear_velocity()).length());
        let down = v
            .built
            .heli
            .as_ref()
            .and_then(|h| h.out.clearance)
            .is_some_and(|c| c < LANDED);
        if speed > LANDED_SPEED || !down {
            return None;
        }
        self.city.helipads.iter().position(|pad| {
            let floor = self.floor_at(pad.at[0], pad.at[2], pad.at[1] + 1.5);
            let up = p.y - floor;
            // (its floor where the pad is: a roof's, not the street under a roof left out)
            (floor - pad.at[1]).abs() < 0.5
                && (p.x - pad.at[0]).abs() <= pad.half
                && (p.z - pad.at[2]).abs() <= pad.half
                && (0.0..=1.5).contains(&up)
        })
    }

    /// One tick of helicopter `slot` flown by player `k`'s keys and mouse, or with nobody in it
    /// (`None`: nothing pressed, its engine as it is).
    pub(crate) fn fly_heli(&mut self, k: Option<usize>, slot: usize, input: Input) {
        let assist = assist(self);
        let v = &mut self.vehs[slot];
        // (Jolt's hidden wheels never touch the ground; held, as a parked car's are)
        v.built.set_input(
            &mut self.world,
            DriverInput {
                hand_brake: 1.0,
                ..DriverInput::default()
            },
        );
        // (for pictures, a flight flown by a script with nobody in it, `PLAY_HELI_DEMO`)
        let demo = if k.is_none() {
            demo_keys(self.tick, slot, &self.vehs)
        } else {
            None
        };
        // (the robots' attack helicopter flown by its own pilot, D-205: its keys through the same
        // assist, and its asks of it)
        let robot = if k.is_none() {
            self.gunship_flies(slot)
        } else {
            None
        };
        let robot_keys = robot.and_then(|_| self.gunship_keys_now(slot));
        let v = &mut self.vehs[slot];
        let keys = match (k, demo, robot_keys) {
            (_, _, Some(keys)) => keys,
            (_, Some(keys), None) => keys,
            (Some(_), None, None) => Keys {
                f: input.f.clamp(-1.0, 1.0),
                s: input.s.clamp(-1.0, 1.0),
                stick: [
                    input.stick[0].clamp(-1.0, 1.0),
                    input.stick[1].clamp(-1.0, 1.0),
                ],
            },
            (None, None, None) => Keys::default(),
        };
        let engine = v.ign.running();
        let Some(mut pilot) = v.built.heli.as_ref().map(|h| h.pilot) else {
            return;
        };
        // (nobody aboard, nothing flies it: the lever stays where the hands left it, the stick and
        // the pedals in the middle, as a pilot thrown out leaves them)
        let assist = (assist && (k.is_some() || demo.is_some())) || robot.is_some();
        if v.model == crate::gunship::MODEL && !self.gunship.measuring {
            pilot.ask_tilt = robot.map(|r| r.0);
            pilot.ask_climb = robot.map(|r| r.1);
        }
        let mut c = pilot.controls(&self.world, &v.built, &v.file, keys, assist, engine);
        // (nobody flying it: its brake may stop its rotor once it has run down)
        c.brake |= k.is_none() && demo.is_none() && robot.is_none();
        if let Some(h) = v.built.heli.as_mut() {
            h.pilot = pilot;
        }
        v.built.fly(&mut self.world, &v.file, &c);
        let omega = v.built.heli.as_ref().map_or(0.0, |h| h.out.omega);
        v.revs = omega.abs() * 60.0 / std::f32::consts::TAU * ENGINE_RATIO;
        v.steer = 0.0;
    }

    /// Getting in: its engine started for you (D-134: the key turned as you sit, D-96's starter),
    /// unless it is running already.
    pub(crate) fn heli_seated(&mut self, k: usize, slot: usize) {
        if !is_heli(self.vehs[slot].model) {
            return;
        }
        // (the robots' attack helicopter taken, its robots thrown out, D-205)
        self.gunship_taken(k, slot);
        self.set_gear(slot, 0);
        if matches!(
            self.vehs[slot].ign.run,
            ignition::Run::Off | ignition::Run::Stalled
        ) {
            let id = self.players[k].id;
            self.crank(seats::Car::Jolt(slot), Some(id));
        }
    }

    /// Getting out (by the door or by Q): its engine stops, and the rotor runs down.
    pub(crate) fn heli_left(&mut self, slot: usize, by: Option<u32>) {
        if is_heli(self.vehs[slot].model) && self.vehs[slot].ign.run != ignition::Run::Off {
            self.switch_off(seats::Car::Jolt(slot), by);
        }
    }

    /// After the world's step, each helicopter: what its rotor struck in the step and in its sweep
    /// (a blade off, or the mast), and its sweep through flesh.
    pub(crate) fn heli_after(&mut self) {
        for slot in 0..self.vehs.len() {
            if !is_heli(self.vehs[slot].model)
                || self.world.body(self.vehs[slot].built.chassis).is_err()
            {
                continue;
            }
            let rotor_was = self.rotor_on(slot);
            let v = &mut self.vehs[slot];
            let broke = v.built.after_flight(&mut self.world, &v.file);
            let struck: Vec<gmat::heli::Strike> = v
                .built
                .heli
                .as_ref()
                .map(|h| h.struck.clone())
                .unwrap_or_default();
            for s in &struck {
                if std::env::var_os("HELI_TRACE").is_some() {
                    let layer = self
                        .world
                        .body(s.body)
                        .ok()
                        .map(|b| format!("{:?} {:?}", b.motion_type(), b.mass()));
                    let zombie = self.zombies.iter().any(|z| z.body.parts.contains(&s.body));
                    let piece = self.pieces.iter().any(|z| z.parts.contains(&s.body));
                    println!(
                        "HELI_TRACE solid strike {:?} blade {} at {:.2?} impulse {:.0} speed {:.0} ({layer:?}, a zombie's {zombie}, a piece {piece})",
                        s.body,
                        s.blade,
                        s.at,
                        s.impulse.length(),
                        s.speed
                    );
                }
                // (heard as a crash, by the blade's speed there)
                self.event(
                    "crash",
                    s.at,
                    json!({"dv": (s.speed / 6.0).max(2.0), "rotor": true}),
                );
            }
            for b in broke {
                let Broke::Blade {
                    side,
                    moment,
                    body,
                    mast,
                } = b;
                self.blade_off(slot, side, body);
                let at = self.body_at(body);
                println!(
                    "play: a helicopter's blade broke ({:.1} kN·m at its root){}",
                    moment / 1000.0,
                    if mast { ", and its mast" } else { "" }
                );
                self.event("tear", at, json!({"panel": "blade", "rotor": true}));
            }
            if rotor_was && !self.rotor_on(slot) {
                let at = self.body_at(self.vehs[slot].built.chassis);
                println!("play: a helicopter lost its rotor");
                self.event("tear", at, json!({"panel": "rotor", "rotor": true}));
            }
            // (off its mast, the rotor made again as a loose body, drawn as it was)
            if let Some((old, new)) = self.vehs[slot].built.free_rotor(&mut self.world) {
                self.rebody(slot, old, new);
            }
            self.rotor_flesh(slot);
        }
    }

    /// Whether helicopter `slot`'s rotor is on its mast.
    pub(crate) fn rotor_on(&self, slot: usize) -> bool {
        let v = &self.vehs[slot];
        v.built
            .heli
            .as_ref()
            .is_some_and(|h| v.built.panels[h.rotor].weld.is_some())
    }

    /// Vehicle `slot`'s object drawn on body `old` drawn on `new` instead, as it was.
    fn rebody(&mut self, slot: usize, old: BodyId, new: BodyId) {
        let Some(&o) = self.vehs[slot].by_body.get(&old) else {
            return;
        };
        let parts = self.objs[o].parts.clone();
        let mat = self.objs[o].mat;
        self.objs[o].alive = false;
        self.removed.push(o);
        let id = self.add_obj(Some(new), None, parts);
        self.objs[id].mat = mat;
        let v = &mut self.vehs[slot];
        v.by_body.remove(&old);
        v.by_body.insert(new, id);
        for x in v.objs.iter_mut() {
            if *x == o {
                *x = id;
            }
        }
    }

    /// Blade `side` of helicopter `slot`'s rotor came off as `body`: the rotor drawn as what is
    /// left of it, the blade drawn on its own.
    fn blade_off(&mut self, slot: usize, side: usize, body: BodyId) {
        let v = &self.vehs[slot];
        let Some(h) = v.built.heli.as_ref() else {
            return;
        };
        let rp = &v.built.panels[h.rotor];
        let (rotor, half) = (rp.body, rp.half);
        let sign = if side == 0 { 1.0 } else { -1.0 };
        let blade = |x: f32| Vis {
            kind: "box",
            dims: [half.x / 2.0, half.y, half.z],
            at: Vec3::new(x, 0.0, 0.0),
            rot: Quat::IDENTITY,
            colour: json!({"p": 6}),
        };
        // (the blade left on the hub, unless both are gone)
        let left: Vec<Vis> = if h.blades_on() > 0 {
            let mut v = vec![blade(-sign * half.x / 2.0)];
            v.extend(rotor_hub());
            v
        } else {
            rotor_hub()
        };
        if let Some(&o) = self.vehs[slot].by_body.get(&rotor) {
            self.objs[o].alive = false;
            self.removed.push(o);
            let id = self.add_obj(Some(rotor), None, left);
            let v = &mut self.vehs[slot];
            v.by_body.insert(rotor, id);
            for x in v.objs.iter_mut() {
                if *x == o {
                    *x = id;
                }
            }
        }
        let id = self.add_obj(Some(body), None, vec![blade(0.0)]);
        self.objs[id].mat = "metal";
    }

    /// Helicopter `slot`'s blades' sweep through the tick against flesh (see the module's note):
    /// each blade's line from the hub to its tip at every `gmat::heli::SWEEP_STEP` radians of its
    /// turn, a ray against flesh's layer, and each player's body as drawn.
    fn rotor_flesh(&mut self, slot: usize) {
        let v = &self.vehs[slot];
        let Some(h) = v.built.heli.as_ref() else {
            return;
        };
        let Some((last, now)) = h.swept else {
            return;
        };
        let rp = &v.built.panels[h.rotor];
        if rp.weld.is_none() {
            return;
        }
        let (rotor, reach, blades) = (rp.body, rp.half.x, h.blades);
        let inertia = gmat::heli::rotor_inertia(&v.file, h);
        let recent: Vec<BodyId> = h.recent.iter().map(|r| r.0).collect();
        let by = v.driver;
        let chassis = v.built.chassis;
        let Ok(cb) = self.world.body(chassis) else {
            return;
        };
        let mast = Quat::from(cb.rotation()) * Vec3::Y;
        // the blade's line at each step through the tick's turn, hub to tip
        let lines = gmat::heli::blade_lines(last, now, reach);
        let (rv, rw) = self
            .world
            .body(rotor)
            .map(|b| {
                (
                    Vec3::from(b.linear_velocity()),
                    Vec3::from(b.angular_velocity()),
                )
            })
            .unwrap_or_default();
        let mut segments: Vec<(Vec3, Vec3)> = Vec::new();
        for (hub, tips) in &lines {
            for side in 0..2 {
                if blades[side] {
                    segments.push((*hub, tips[side]));
                }
            }
        }
        // the zombies, their pieces and the dead (flesh's layer): where each line first meets
        // one, its speed there and the way it goes
        let layers = [vehicle::FLESH];
        let filter = QueryFilter::new().object_layers(&layers);
        let mut met: Vec<(BodyId, Vec3, Vec3, f32, f32)> = Vec::new();
        for &(a, b) in &segments {
            let d = b - a;
            if let Ok(Some(hit)) = self
                .world
                .cast_ray(&oxijolt::RayCast::new(v3(a), d.into()), &filter)
            {
                if !recent.contains(&hit.body) && !met.iter().any(|m| m.0 == hit.body) {
                    let at = a + d * hit.fraction;
                    let other = self
                        .world
                        .body(hit.body)
                        .map(|b| Vec3::from(b.linear_velocity()))
                        .unwrap_or_default();
                    let v = rv + rw.cross(at - a) - other;
                    met.push((
                        hit.body,
                        at,
                        v.normalize_or_zero(),
                        v.length(),
                        hit.fraction * reach,
                    ));
                }
            }
        }
        // the players, as drawn (not those aboard it)
        let mut hurt: Vec<(usize, Vec3, wounds::Zone, Vec3, f32)> = Vec::new();
        for j in 0..self.players.len() {
            if !self.struck_able(j)
                || matches!(self.players[j].mode, Mode::Drive { veh } if veh == slot)
                || matches!(self.players[j].mode, Mode::Ride { car: seats::Car::Jolt(c) } if c == slot)
            {
                continue;
            }
            let body = self.body_of(j, None);
            let mut best: Option<(f32, Vec3, wounds::Zone, Vec3, f32)> = None;
            for &(a, b) in &segments {
                if let Some((s, at, zone)) = wounds::segment_worst(&body, a, b) {
                    let v = rv + rw.cross(at - a);
                    if best.is_none_or(|q| s < q.0) {
                        best = Some((s, at, zone, v.normalize_or_zero(), v.length()));
                    }
                }
            }
            if let Some((_, at, zone, along, speed)) = best {
                hurt.push((j, at, zone, along, speed));
            }
        }
        if let Some(h) = self.vehs[slot].built.heli.as_mut() {
            for r in h.recent.iter_mut() {
                r.1 = r.1.saturating_sub(1);
            }
            h.recent.retain(|r| r.1 > 0);
            h.recent.extend(met.iter().map(|m| (m.0, AGAIN)));
        }
        let fast = GIB_THROWN_SPEED;
        let mut back = Vec::new();
        let mut fresh = Vec::new();
        for (body, at, along, speed, r) in met {
            let pieces = self.pieces.len();
            let z = self
                .zombies
                .iter()
                .position(|z| z.body.parts.contains(&body));
            let given = self.blade_through(slot, body, at, along, speed, inertia / (r * r), by);
            back.push((at, along * given));
            // (what it cut off or took apart, and what is left of the zombie, it does not strike
            // again for `AGAIN` ticks: one pass, one stroke, as the sword's, D-83)
            fresh.extend(
                self.pieces[pieces.min(self.pieces.len())..]
                    .iter()
                    .flat_map(|p| p.parts.iter().copied()),
            );
            if let Some(z) = z.filter(|&z| z < self.zombies.len()) {
                fresh.extend(self.zombies[z].body.parts.iter().copied());
            }
        }
        if let Some(h) = self.vehs[slot].built.heli.as_mut() {
            h.recent.extend(fresh.into_iter().map(|b| (b, AGAIN)));
        }
        for (j, at, zone, along, speed) in hurt {
            if speed < fast || !self.struck_able(j) {
                continue;
            }
            let who = self.players[j].id;
            println!(
                "play: a helicopter's rotor through player {who}'s {} at {speed:.0} m/s",
                zone.word()
            );
            self.event(
                "blade_hit",
                at,
                json!({"by": by, "who": who, "head": zone == wounds::Zone::Head, "zone": zone.word(), "rotor": true}),
            );
            self.wound(j, zone, at, along * 0.5, by, Cause::Car, wounds::Hit::Blade);
        }
        // what the blade gave, the rotor gives up: its spin, its push on the airframe, its root
        let Ok(rb) = self.world.body(rotor) else {
            return;
        };
        let hub = Vec3::from(rb.position());
        let mut moment = 0.0;
        for (at, j) in back {
            let m = (at - hub).cross(-j);
            let about = m.dot(mast);
            moment += about.abs();
            if let Ok(mut b) = self.world.body_mut(rotor) {
                let _ = b.add_angular_impulse((mast * about).into());
            }
            if let Ok(mut c) = self.world.body_mut(chassis) {
                let _ = c.add_impulse((-j).into());
                let _ = c.add_angular_impulse((m - mast * about).into());
            }
        }
        if moment > 0.0 {
            self.vehs[slot].built.rotor_struck(moment);
        }
    }

    /// A blade's point at `at`, moving `along` at `speed` m/s with `mass` kg behind it (the rotor's
    /// inertia over the radius squared there), through flesh `body` (see the module's note). What
    /// it gave it, N·s.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn blade_through(
        &mut self,
        slot: usize,
        body: BodyId,
        at: Vec3,
        along: Vec3,
        speed: f32,
        mass: f32,
        by: Option<u32>,
    ) -> f32 {
        let part_mass = self
            .world
            .body(body)
            .ok()
            .and_then(|b| b.mass())
            .unwrap_or(1.0);
        // the part brought to the blade's speed against the rotor's inertia there
        let full = part_mass * mass / (part_mass + mass) * speed;
        let fast = speed >= GIB_THROWN_SPEED;
        let knock = |g: &mut Game, j: f32| {
            if let Ok(mut b) = g.world.body_mut(body) {
                b.activate();
                let _ = b.add_impulse((along * j).into());
            }
            g.flesh_strike(at, along, by);
            j
        };
        // (a wreck's or one of the dead's clock starts again, D-130)
        self.tidy.hit(body);
        if let Some((z, part)) = self.zombies.iter().enumerate().find_map(|(z, zb)| {
            zb.body
                .parts
                .iter()
                .position(|&p| p == body)
                .map(|i| (z, i))
        }) {
            if self.zombies[z].body.spec.parts[part].cut {
                return 0.0;
            }
            if !fast {
                return knock(self, full);
            }
            if part == h::HEAD || (gore::limb(part) && self.wears_off(body, part, full)) {
                let give = full.min(self.limb_takes(part).min(if part == h::HEAD {
                    self.limb_takes(h::FOREARM_L)
                } else {
                    f32::INFINITY
                }));
                let e = self.cut_news(&self.zombies[z].body, part, at, along, by);
                self.event("cut", at, e);
                let was = self.zombie_alive(z);
                let before = self.pieces.len();
                if let Err(e) = self.cut_zombie(z, part) {
                    eprintln!("play: a rotor through a zombie: {e}");
                }
                // (the part off goes with what the blade gave it)
                if let Some(b) = self.pieces[before..]
                    .iter()
                    .find(|p| !p.spec.parts[part].cut)
                    .map(|p| p.parts[part])
                    && let Ok(mut b) = self.world.body_mut(b)
                {
                    b.activate();
                    let _ = b.add_impulse((along * give).into());
                }
                println!(
                    "play: {} took a zombie's {} off at {speed:.0} m/s",
                    blade_word(&self.vehs[slot].model),
                    h::PARTS[part].name
                );
                self.tally_zombie(z, was, "zombies_car", by);
                return give;
            }
            if !gore::limb(part) && mass * speed >= GIB_THROWN_MASS * GIB_THROWN_SPEED {
                let was = self.zombie_alive(z);
                if let Err(e) = self.gib_zombie(z, along * GIB_THROWN_SPEED, Some(slot)) {
                    eprintln!("play: a rotor through a zombie: {e}");
                }
                println!(
                    "play: {} took a zombie apart at {speed:.0} m/s",
                    blade_word(&self.vehs[slot].model)
                );
                self.tally_zombie(z, was, "zombies_car", by);
                return (GIB_THROWN_MASS * GIB_THROWN_SPEED).min(full);
            }
            return knock(self, full);
        }
        if fast && self.blade_on_spider(body, along, by.unwrap_or(u32::MAX)) {
            return full.min(self.limb_takes(h::THIGH_L));
        }
        if let Some((c, part)) = self.corpse_part(body)
            && fast
            && (gore::limb(part) || part == h::HEAD)
        {
            self.corpse_loses(c, part, at, along, by);
            return full.min(self.limb_takes(part));
        }
        // anything else of flesh (a part already off, the dead's trunk): the blade goes through it,
        // giving it no more than cutting it would take
        let cap = if fast { self.cut_takes(body) } else { full };
        knock(self, full.min(cap))
    }

    /// What cutting through flesh `body` takes (N·s): a limb or a head as a round takes it off
    /// (`limb_takes`, the head as a forearm), a trunk what a thrown thing takes a zombie apart
    /// with (`GIB_THROWN_MASS` at `GIB_THROWN_SPEED`).
    fn cut_takes(&self, body: BodyId) -> f32 {
        let part = self
            .pieces
            .iter()
            .chain(self.corpses.iter())
            .chain(self.zombies.iter().map(|z| &z.body))
            .find_map(|b| b.parts.iter().position(|&p| p == body));
        match part {
            Some(h::HEAD) => self.limb_takes(h::FOREARM_L),
            Some(p) if gore::limb(p) => self.limb_takes(p),
            _ => GIB_THROWN_MASS * GIB_THROWN_SPEED,
        }
    }
}

/// What a blade through flesh is called in the log: the helicopter's rotor, or a roof saw (D-158).
fn blade_word(model: &str) -> &'static str {
    if is_heli(model) {
        "a helicopter's rotor"
    } else {
        "a roof saw"
    }
}

/// The rotor's hub as drawn: a short drum on the mast's top and the blades' grips.
pub(crate) fn rotor_hub() -> Vec<Vis> {
    vec![
        Vis {
            kind: "cyl",
            dims: [0.07, 0.16, 0.0],
            at: Vec3::new(0.0, 0.03, 0.0),
            rot: Quat::IDENTITY,
            colour: json!({"p": 9}),
        },
        Vis {
            kind: "box",
            dims: [0.45, 0.04, 0.12],
            at: Vec3::new(0.0, 0.0, 0.0),
            rot: Quat::IDENTITY,
            colour: json!({"p": 5}),
        },
    ]
}

/// What the helicopter is drawn with that its physics does not have: its skids' tubes, cross
/// tubes and legs (boxes of the chassis's own body), the rotor's hub and a disc the page shows as
/// it spins (`{"rotor": "disc"}`), the tail rotor's blades the page turns (`{"rotor": "tail"}`),
/// its landing lamp, its beacon and its navigation lamps.
pub(crate) fn dress(
    model: &str,
    part: &str,
    centre: Vec3,
    veh: usize,
    file: &VehicleFile,
) -> Option<Vec<Vis>> {
    if !is_heli(model) {
        return None;
    }
    let tube = |a: Vec3, b: Vec3, r: f32, colour: Value| {
        let d = b - a;
        Vis {
            kind: "cyl",
            dims: [d.length() / 2.0, r, 0.0],
            at: (a + b) / 2.0 - centre,
            rot: Quat::from_rotation_arc(Vec3::Y, d.normalize()),
            colour,
        }
    };
    let steel = json!({"p": 9});
    Some(match part {
        "chassis" => {
            let mut v = Vec::new();
            if let Some(sk) = file.skids.as_ref() {
                let y = sk.bottom + sk.tube / 2.0;
                for x in [sk.track / 2.0, -sk.track / 2.0] {
                    // the tube, its toe turned up
                    let back = Vec3::new(x, y, sk.ahead - sk.length / 2.0);
                    let front = Vec3::new(x, y, sk.ahead + sk.length / 2.0 - 0.25);
                    let toe = Vec3::new(x, y + 0.18, sk.ahead + sk.length / 2.0 + 0.05);
                    v.push(tube(back, front, sk.tube / 2.0, steel.clone()));
                    v.push(tube(front, toe, sk.tube / 2.0, steel.clone()));
                }
            }
            for p in &file.chassis.parts {
                let (at, size) = (Vec3::from(p.at), Vec3::from(p.size));
                let long = size.max_element();
                let axis = if size.x == long {
                    Vec3::X
                } else if size.y == long {
                    Vec3::Y
                } else {
                    Vec3::Z
                };
                v.push(tube(
                    at - axis * long / 2.0,
                    at + axis * long / 2.0,
                    size.min_element() / 2.0,
                    steel.clone(),
                ));
            }
            v
        }
        "rotor" => {
            let mut v = rotor_hub();
            v.push(Vis {
                kind: "cyl",
                dims: [0.004, file.rotor.as_ref().map_or(4.25, |r| r.radius), 0.0],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"rotor": "disc", "veh": veh}),
            });
            v
        }
        "tail_rotor" => vec![
            Vis {
                kind: "box",
                dims: [
                    0.012,
                    file.tail_rotor.as_ref().map_or(0.6, |t| t.radius),
                    file.tail_rotor.as_ref().map_or(0.05, |t| t.chord / 2.0),
                ],
                at: Vec3::new(0.02, 0.0, 0.0),
                rot: Quat::IDENTITY,
                colour: json!({"rotor": "tail", "veh": veh}),
            },
            Vis {
                kind: "cyl",
                dims: [0.05, 0.06, 0.0],
                at: Vec3::new(-0.02, 0.0, 0.0),
                rot: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                colour: json!({"p": 5}),
            },
        ],
        "fin" if model == MODEL => vec![Vis {
            kind: "box",
            dims: [0.03, 0.03, 0.03],
            at: Vec3::new(-0.02, 1.43, -5.25) - centre,
            rot: Quat::IDENTITY,
            colour: json!({"lamp": "tail", "veh": veh}),
        }],
        "roof" if model == MODEL => vec![Vis {
            kind: "box",
            dims: [0.03, 0.02, 0.03],
            at: Vec3::new(0.0, 1.455, 0.2) - centre,
            rot: Quat::IDENTITY,
            colour: json!({"lamp": "tail", "veh": veh}),
        }],
        _ => return None,
    })
}

/// For pictures, `PLAY_HELI_DEMO=start;secs,f,s,right,forward;...` (seconds by the server's clock):
/// at `start` the first helicopter's engine is started with nobody in it, then each leg's keys and
/// mouse for its seconds, as a pilot's through the assist; after the last, nothing pressed (it holds
/// its hover, or sits with its rotor running).
#[derive(Clone)]
struct Demo {
    start: f32,
    legs: Vec<(f32, Keys)>,
}

fn demo() -> Option<&'static Demo> {
    static DEMO: std::sync::OnceLock<Option<Demo>> = std::sync::OnceLock::new();
    DEMO.get_or_init(|| {
        let v = std::env::var("PLAY_HELI_DEMO").ok()?;
        let mut parts = v.split(';');
        let start: f32 = parts.next()?.trim().parse().ok()?;
        let mut legs = Vec::new();
        for leg in parts {
            let f: Vec<f32> = leg
                .split(',')
                .filter_map(|x| x.trim().parse().ok())
                .collect();
            if let [secs, f, s, x, y] = f[..] {
                legs.push((
                    secs,
                    Keys {
                        f,
                        s,
                        stick: [x, y],
                    },
                ));
            } else {
                eprintln!("play: PLAY_HELI_DEMO's legs are secs,f,s,right,forward, not {leg:?}");
            }
        }
        Some(Demo { start, legs })
    })
    .as_ref()
}

/// The demo's keys for helicopter `slot` at `tick`, if it flies one now.
fn demo_keys(tick: u64, slot: usize, vehs: &[Veh]) -> Option<Keys> {
    let d = demo()?;
    if vehs.iter().position(|v| v.model == MODEL) != Some(slot) {
        return None;
    }
    let t = tick as f32 * DT - d.start;
    if t < 0.0 {
        return None;
    }
    let mut at = 0.0;
    for (secs, keys) in &d.legs {
        at += secs;
        if t < at {
            return Some(*keys);
        }
    }
    Some(Keys::default())
}

impl Game {
    /// For pictures: the demo's engine started at its start (`PLAY_HELI_DEMO`); at the same second
    /// `PLAY_HELI_WALL` (below); and `PLAY_HELI_PREY=x,z,height,n[,at]`: at `at` s (the demo's start
    /// unless given) a block `height` m high, 1 m by 1.2, at (x, z), and `n` zombies dropped onto it
    /// (made at runtime, for a scene only).
    pub(crate) fn heli_demo(&mut self) {
        // (`PLAY_HELI_SEAT=1`, for a page that flies it: the first player on foot put in it)
        if std::env::var_os("PLAY_HELI_SEAT").is_some()
            && let Some(slot) = self.vehs.iter().position(|v| v.model == MODEL)
            && self.vehs[slot].driver.is_none()
            && let Some(k) = self
                .players
                .iter()
                .position(|p| p.mode == Mode::Walk && p.character.is_some())
            && self.tick % 60 == 0
        {
            let id = self.players[k].id;
            if self.enter_vehicle(k, slot).is_ok() {
                println!("play: PLAY_HELI_SEAT: player {id} in the helicopter");
            }
        }
        // (`PLAY_HELI_HURT=1`, for a landing that heals, D-138: everyone aboard a helicopter
        // whose skids are 2 m up, injured once, shot)
        if std::env::var_os("PLAY_HELI_HURT").is_some() && !self.heli_hurt {
            for k in 0..self.players.len() {
                if let Some(seats::Car::Jolt(slot)) = self.aboard(k)
                    && self.vehs[slot].model == MODEL
                    && self.vehs[slot]
                        .built
                        .heli
                        .as_ref()
                        .and_then(|h| h.out.clearance)
                        .is_some_and(|c| c > 2.0)
                {
                    self.injure(k, crate::stats::Cause::Gun, false);
                    self.heli_hurt = true;
                }
            }
        }
        let Some(d) = demo() else {
            return;
        };
        self.heli_prey(d.start);
        if self.tick != (d.start / DT).round() as u64 {
            return;
        }
        if let Some(slot) = self.vehs.iter().position(|v| v.model == MODEL) {
            self.vehs[slot].ign.parked = false;
            self.crank(seats::Car::Jolt(slot), None);
            println!("play: PLAY_HELI_DEMO: its engine started");
            // (`PLAY_HELI_SEARCH=1`: its searchlight on, D-138)
            if std::env::var_os("PLAY_HELI_SEARCH").is_some() {
                self.vehs[slot].siren = true;
            }
        }
        // (`PLAY_HELI_WALL=x,z,half_x,half_z,height`: a wall standing there, for the rotor to strike)
        if let Some([x, z, hx, hz, high]) = std::env::var("PLAY_HELI_WALL").ok().and_then(|v| {
            let f: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            <[f32; 5]>::try_from(f).ok()
        }) {
            let floor = self.floor_at(x, z, 2.0);
            if let Ok(shape) = Shape::new_box(oxijolt::Vec3::new(hx, high / 2.0, hz))
                && let Ok(body) = self.world.create_body(
                    &shape,
                    &BodySettings::new_static()
                        .position(RVec3::new(x, floor + high / 2.0, z))
                        .friction(0.8),
                )
            {
                let id = self.add_obj(
                    Some(body),
                    None,
                    vec![Vis {
                        kind: "box",
                        dims: [hx, high / 2.0, hz],
                        at: Vec3::ZERO,
                        rot: Quat::IDENTITY,
                        colour: json!({"s": "brick"}),
                    }],
                );
                self.objs[id].mat = "concrete";
                println!("play: PLAY_HELI_WALL: a wall {high} m high at ({x}, {z})");
            }
        }
    }

    /// `PLAY_HELI_PREY` (see `heli_demo`), at its second.
    fn heli_prey(&mut self, start: f32) {
        let Some((x, z, high, n, at)) = std::env::var("PLAY_HELI_PREY").ok().and_then(|v| {
            let f: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            match f[..] {
                [x, z, h, n] => Some((x, z, h, n, start)),
                [x, z, h, n, at] => Some((x, z, h, n, at)),
                _ => None,
            }
        }) else {
            return;
        };
        if self.tick != (at / DT).round() as u64 {
            return;
        }
        let floor = self.floor_at(x, z, 2.0);
        let shape = Shape::new_box(oxijolt::Vec3::new(0.5, high / 2.0, 0.6));
        if let Ok(shape) = shape
            && let Ok(body) = self.world.create_body(
                &shape,
                &BodySettings::new_static()
                    .position(RVec3::new(x, floor + high / 2.0, z))
                    .friction(0.9),
            )
        {
            let id = self.add_obj(
                Some(body),
                None,
                vec![Vis {
                    kind: "box",
                    dims: [0.5, high / 2.0, 0.6],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour: json!({"s": "concrete"}),
                }],
            );
            self.objs[id].mat = "concrete";
        }
        for i in 0..n.max(0.0) as usize {
            let dz = (i as f32 - (n - 1.0) / 2.0) * 0.4;
            let feet = Vec3::new(x, floor + high + 0.05, z + dz);
            if let Err(e) = self.spawn_zombie_of(0, feet, std::f32::consts::PI) {
                eprintln!("play: PLAY_HELI_PREY: {e}");
            }
        }
        println!("play: PLAY_HELI_PREY: {n} on a block {high} m high at ({x}, {z})");
    }
}
