//! Bent axles and wheels knocked off (D-200; the owner, 2026-11-18: "could be cool to use physics
//! to knock a wheel off a car, or bend the axle"; 2026-11-19, Q207: "sure i like putting the wheel
//! back but i think you should have wheel in hand, repair bay can fix with a new wheel"; Q208, of a
//! loose wheel against a zombie: "seems unlikely but sure if it hits hard enough, probably just
//! knock over").
//!
//! - **The jolt at a hub.** Each tick, for every Jolt car awake (not a bike, not the helicopter, not
//!   a works roller, not a tracked machine; the beam jeeps bend their own axles, D-40), each wheel's
//!   attachment point is followed as a point of the chassis turning with its yaw alone (its roll
//!   and pitch swing a hub to and fro and push nothing into it), and its acceleration over three
//!   ticks (`hub_jolts`) is read in the car's own frame, the part of it that pushes that wheel in toward the
//!   car: across, toward the middle, and along, a front wheel back or a rear one forward. Only a
//!   wheel that something is against counts (`against`: anything not of the car within a few
//!   centimetres of its tyre, not the ground under it), so a car's nose in a wall jolts its front
//!   wheels hard and bends nothing, and a side hit at a door between them neither.
//! - **Bent.** A hit whose jolt passes `BEND_G` toes that wheel in by up to `BEND_MOST`, in
//!   proportion between `BEND_G` and `OFF_G`, and takes it in toward the middle by up to
//!   `INSET_MOST`, through Jolt's wheel geometry (`set_wheel_geometry`), added to D-25's crush toe
//!   and D-27's frame toe, never undoing them. Hits add up to `BEND_MOST`. It leans by `CAMBER_PER` of its toe, its top in:
//!   drawn only (Jolt's tyre makes no force from camber), in the snapshot's pose of it.
//! - **Off.** A hit past `OFF_G`, or past `BEND_G` on a corner whose crush panel is already torn off,
//!   knocks the wheel off: Jolt's wheel becomes the hub (`TyreState::Off`, gmat's `HUB_*`: the
//!   corner drops onto it, gripping little and dragging as it grinds, sparking as it goes), and a
//!   wheel of its own is made where it was (`knock_wheel_off`): a solid cylinder of the tyre's radius
//!   and width, `WHEEL_DENSITY` of its volume in mass (the sedan's 20 kg), moving as its hub did and
//!   spinning as it rolled, kept clear of its own car by its collision group until it is out of
//!   the car's box. It rolls, meets everything, sleeps when still, the hands carry it (D-172), the
//!   wand takes it, and against a zombie it is any heavy loose thing (D-29: 15 kg or more past 12
//!   m/s takes one apart; slower, its knock is its momentum).
//! - **Fitted by hand.** Carrying a loose wheel (hands, 1) to a car's bare hub of the same size, its
//!   middle within `FIT_NEAR` of the hub, E held `FIT_SECS` without moving `puncture::FIX_STRAY` from
//!   where you began puts it on (`hands_on_wheels`): the hand's carry is drawn to the hub meanwhile,
//!   so everyone sees it offered up. Any loose wheel of the same size, not only the car's own (a
//!   car the bay made new leaves its old wheel lying, and another car's spare fits). A bent axle
//!   stays bent: only the repair bay straightens one, and it fits a new wheel (its rebuild).
//! - **Sounds** (`loud.rs`): `axle_bent`, `wheel_off`, `hub_scrape` (every `SCRAPE_EVERY` ticks
//!   while a hub grinds along), a loose wheel's bounces as `hit` with its stuff `tyre`, `wheel_fit`
//!   (a wrench's turn each second of the fitting, and the clunk as it goes on).

use super::*;
use gmat::vehicle::TyreState;

/// A hub's inward jolt (g, over three ticks) that bends its axle, and the one that knocks the
/// wheel off. Chosen by measure (play's `axles::side_measure` and `post_measure`, D-200).
pub(crate) const BEND_G: f32 = 12.0;
pub(crate) const OFF_G: f32 = 35.0;
/// The most a wheel is toed by bending (degrees), the most it is taken in (m), and how much it
/// leans for each degree of toe (drawn only).
pub(crate) const BEND_MOST: f32 = 8.0;
pub(crate) const INSET_MOST: f32 = 0.05;
pub(crate) const CAMBER_PER: f32 = 1.0;
/// A vehicle set down settles this long (ticks) before its hubs' jolts are read: one set down
/// across a kerb's edge for a picture was thrown 23 g sideways at a front hub as it settled.
const SETTLE: u32 = 60;
/// Below `BEND_G` this long (ticks), a hit is over: the next adds to what it left.
const HIT_ENDS: u32 = 15;
/// How near the tyre something must be to be against it (m, past its radius and its faces).
const AGAINST: f32 = 0.12;
/// A loose wheel's mass for its volume (kg/m³): a steel wheel and its tyre, the sedan's 0.32 m by
/// 0.2 m about 20 kg.
pub(crate) const WHEEL_DENSITY: f32 = 310.0;
/// A loose wheel's grip and bounce: rubber. Its tyre's rolling resistance is Jolt's angular
/// damping on it (1/s): a wheel rolling upright slows by about a third of that a second (its turning
/// a third of its moving, a solid wheel's). Measured (play's `axles` tests): knocked off the sedan at
/// 11.0 m/s it rolled 18.5 m in 3 s, still up; with Jolt's own (0.05) one stood up on its tread was
/// still rolling at 0.24 m/s 20 s on and never slept.
const WHEEL_FRICTION: f32 = 1.0;
const WHEEL_BOUNCE: f32 = 0.35;
const WHEEL_ROLLING: f32 = 1.0;
/// Holding E with a loose wheel at a bare hub this long fits it (s); its middle within this of the
/// hub (m); and two wheels are the same size within this (m).
pub(crate) const FIT_SECS: f32 = 4.0;
pub(crate) const FIT_NEAR: f32 = 0.8;
pub(crate) const SAME_SIZE: f32 = 0.012;
/// A hub grinding along at this or faster (m/s) is heard and sparks every this many ticks.
const SCRAPE_FROM: f32 = 1.0;
const SCRAPE_EVERY: u64 = 12;
/// At most this many loose wheels lie about: the oldest goes.
pub(crate) const LOOSE_MOST: usize = 24;

/// A car's axles between ticks (D-200), one entry a wheel.
#[derive(Default, Clone, Debug)]
pub(crate) struct Axles {
    /// Each wheel's bend: its toe (rad, in positive) and how far in (m).
    pub(crate) toe: Vec<f32>,
    pub(crate) inset: Vec<f32>,
    /// D-25's crush and D-27's frame on it, as `Game::damage` last set them: how far back (m) and
    /// its toe (rad, Jolt's turn about up, out positive on the left).
    pub(crate) crush: Vec<(f32, f32)>,
    /// The hit going on at each wheel: its hardest jolt yet (g), the toe it began from, which way
    /// it bends (1 in; -1 out, for a wheel `bend_axle` toed out), and the ticks since its jolt was
    /// last over `BEND_G`.
    hit: Vec<Option<(f32, f32, f32, u32)>>,
    /// The chassis's turn, its speed and its spin over the last ticks, newest last.
    trail: VecDeque<(Quat, Vec3, Vec3)>,
    /// For the measures: each wheel's hardest inward jolt (g) with something against it, any, and
    /// across alone; the hardest across and along at the hub, any way.
    pub(crate) peak_hit: Vec<f32>,
    pub(crate) peak_in: Vec<f32>,
    pub(crate) peak_across: Vec<f32>,
    pub(crate) peak_xz: Vec<(f32, f32)>,
}

impl Axles {
    pub(crate) fn new(wheels: usize) -> Self {
        Axles {
            toe: vec![0.0; wheels],
            inset: vec![0.0; wheels],
            crush: vec![(0.0, 0.0); wheels],
            hit: vec![None; wheels],
            trail: VecDeque::new(),
            peak_hit: vec![0.0; wheels],
            peak_in: vec![0.0; wheels],
            peak_across: vec![0.0; wheels],
            peak_xz: vec![(0.0, 0.0); wheels],
        }
    }

    /// Whether any axle of it is bent.
    pub(crate) fn bent(&self) -> bool {
        self.toe.iter().any(|t| t.abs() > 1e-4)
    }

    /// Wheel `w`'s lean (rad, its top in), drawn only.
    pub(crate) fn camber(&self, w: usize) -> f32 {
        self.toe.get(w).map_or(0.0, |t| t.abs() * CAMBER_PER)
    }
}

/// A wheel knocked off, lying about (D-200).
#[derive(Clone, Debug)]
pub(crate) struct Loose {
    pub(crate) obj: usize,
    pub(crate) body: BodyId,
    /// Its radius and width (m), and its tyre (whole, flat or on its bare rim).
    pub(crate) r: f32,
    pub(crate) w: f32,
    pub(crate) tyre: TyreState,
    /// The car it came off, while it is still kept clear of it (its collision group's).
    pub(crate) clear_of: Option<usize>,
}

/// One player's hands fitting a loose wheel (D-200).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fit {
    pub(crate) who: u32,
    pub(crate) body: BodyId,
    pub(crate) slot: usize,
    pub(crate) wheel: usize,
    pub(crate) since: u64,
    pub(crate) feet: Vec3,
}

/// The game's loose wheels and the hands fitting them (D-200).
#[derive(Default)]
pub(crate) struct Wheels {
    pub(crate) loose: Vec<Loose>,
    pub(crate) fits: Vec<Fit>,
    /// For the measures: jolts are read and kept but nothing bends or comes off.
    pub(crate) watch_only: bool,
    /// Axles bent, wheels knocked off and wheels fitted by hand, so far.
    pub(crate) counts: [u32; 3],
    /// The car `PLAY_WHEEL_DEMO` set down, and the tick the first player joined, for pictures.
    pub(crate) demo: Option<usize>,
    pub(crate) demo_from: Option<u64>,
}

/// The crush panels at a car's four corners, front left, front right, rear left, rear right (D-25);
/// "" where nothing crushes. None for a car without them.
pub(crate) fn crush_corners(model: &str) -> Option<[&'static str; 4]> {
    Some(match model {
        "sedan" | "police" | "muscle" | "wagon" | "hatch" | "mini" | "saloon" | "rally" => {
            ["wing_l", "wing_r", "quarter_l", "quarter_r"]
        }
        "jeep" | "jeep2" => ["fender_fl", "fender_fr", "fender_rl", "fender_rr"],
        "trackcar" => ["", "", "", ""],
        // (the work trucks' front wings, D-118: nothing at their back corners crushes)
        "pickup" | "van" => ["wing_l", "wing_r", "", ""],
        _ => return None,
    })
}

/// A wheel's mass (kg) for its radius and width (m).
pub(crate) fn wheel_mass(r: f32, w: f32) -> f32 {
    WHEEL_DENSITY * std::f32::consts::PI * r * r * w
}

impl Game {
    /// Whether vehicle `slot`'s axles can bend and its wheels come off (D-200): a Jolt car's (its
    /// file's kind a car), not the helicopter's hidden wheels, the works yard's roller or the track
    /// car.
    pub(crate) fn axle_able(&self, slot: usize) -> bool {
        let v = &self.vehs[slot];
        matches!(v.built.vehicle, Ride::Car(_))
            && v.file.kind == "car"
            && !heli::is_heli(v.model)
            && v.model != "roller"
            // (the track car's wheels keep to its frame alone, D-110's 2026-11-06 addition: with
            // its axles bending too, its frame test's hit at 30 km/h toed its front wheels 0.77°
            // where its bent frame asked 0.12°)
            && v.model != "trackcar"
            && !v.wheels0.is_empty()
            && self.world.body(v.built.chassis).is_ok()
    }

    /// Wheel `w` of vehicle `slot` set where its crush, its frame and its axle put it: D-25's
    /// setback and toe, then the axle's toe and how far in (D-200), through Jolt's wheel geometry.
    pub(crate) fn wheel_geometry(&mut self, slot: usize, w: usize) {
        let v = &self.vehs[slot];
        let Ride::Car(id) = v.built.vehicle else {
            return;
        };
        let Some(&(p0, f0)) = v.wheels0.get(w) else {
            return;
        };
        let (back, toe25) = v.axles.crush.get(w).copied().unwrap_or((0.0, 0.0));
        let (toe, inset) = (
            v.axles.toe.get(w).copied().unwrap_or(0.0),
            v.axles.inset.get(w).copied().unwrap_or(0.0),
        );
        let left = p0.x > 0.0;
        // (in: the front of a left wheel turned right, toward the middle; Jolt's turn about up
        // takes +z toward +x, the left)
        let toe_in = if left { -toe } else { toe };
        let inward = if left { -1.0 } else { 1.0 };
        let at = p0 + Vec3::Z * back + Vec3::X * inward * inset;
        let f = Quat::from_rotation_y(toe25 + toe_in) * f0;
        if let Ok(mut c) = self.world.vehicle_mut(id) {
            let _ = c.set_wheel_geometry(w as u32, at.into(), f.into());
        }
    }

    /// Wheel `w` of vehicle `slot`'s axle bent to `toe` (rad, in positive; at most `BEND_MOST`), in
    /// by its share of `INSET_MOST`; set at once.
    pub(crate) fn bend_axle(&mut self, slot: usize, w: usize, toe: f32) {
        let most = BEND_MOST.to_radians();
        let toe = toe.clamp(-most, most);
        let a = &mut self.vehs[slot].axles;
        if w >= a.toe.len() {
            return;
        }
        a.toe[w] = toe;
        a.inset[w] = INSET_MOST * (toe.abs() / most);
        self.wheel_geometry(slot, w);
        if let Ok(mut b) = self.world.body_mut(self.vehs[slot].built.chassis) {
            b.activate();
        }
    }

    /// Wheel `w` of vehicle `slot` knocked off (D-200): Jolt's wheel the hub, a loose wheel made
    /// where it was, moving at `vel` and spinning as it rolled. The loose wheel's index.
    pub(crate) fn knock_wheel_off(&mut self, slot: usize, w: usize, vel: Vec3) -> Option<usize> {
        let tyre = *self.vehs[slot].built.tyres.get(w)?;
        if tyre == TyreState::Off {
            return None;
        }
        let Ride::Car(id) = self.vehs[slot].built.vehicle else {
            return None;
        };
        let (at, rot, spin) = {
            let c = self.world.vehicle(id).ok()?;
            let (p, q) = c.wheel_world_transform(w as u32)?;
            let spin = c.wheels().get(w).map_or(0.0, |s| s.angular_velocity);
            (Vec3::from(p), Quat::from(q), spin)
        };
        let (_, cr) = pose(&self.world, self.vehs[slot].built.chassis)?;
        let omega = self
            .world
            .body(self.vehs[slot].built.chassis)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.angular_velocity()));
        let (r, width) = self.vehs[slot].file.wheel_size(w);
        {
            let v = &mut self.vehs[slot];
            if !v
                .built
                .set_tyre(&mut self.world, &v.file, w, TyreState::Off)
            {
                return None;
            }
        }
        // its body: the tyre's cylinder (Jolt's along y, the wheel's axle as Jolt poses it), its
        // spin about that axle the way that rolls it forward (Jolt's wheel's spin is positive
        // rolling forward: about up x forward)
        let shape = Shape::new_cylinder(width / 2.0, r).ok()?;
        let axle = rot * Vec3::Y;
        let ahead = (cr * Vec3::Y).cross(cr * Vec3::Z);
        let roll = if axle.dot(ahead) >= 0.0 { axle } else { -axle };
        let settings = BodySettings::new_dynamic()
            .position(v3(at))
            .rotation(rot.into())
            .mass(wheel_mass(r, width))
            .friction(WHEEL_FRICTION)
            .restitution(WHEEL_BOUNCE)
            .angular_damping(WHEEL_ROLLING)
            .motion_quality(MotionQuality::LinearCast)
            // (spinning, it holds its axle as a real wheel does: it rolls on upright)
            .gyroscopic_force(true)
            // (on the panels' layer until it is out of its car's box, as a wheel being fitted is
            // (D-204): no wheel's cast meets it there. Its own bare hub stood on it as it left
            // and, the car carrying a cabin cage, threw it 11 m at 6.6 m/s, D-202 step two)
            .object_layer(gmat::vehicle::PANEL);
        let body = self.world.create_body(&shape, &settings).ok()?;
        if let Ok(mut b) = self.world.body_mut(body) {
            // (kept clear of its own car, its panels' group, until it is out of its box)
            let _ = b.set_collision_group(&self.vehs[slot].built.collision);
            let _ = b.set_linear_velocity(vel.into());
            let _ = b.set_angular_velocity((omega + roll * spin).into());
        }
        let parts = self.vehs[slot]
            .objs
            .iter()
            .copied()
            .filter(|&o| self.objs[o].wheel == Some((slot, self.vehs[slot].built.wheels[w])))
            .map(|o| self.objs[o].parts.clone())
            .next()
            .unwrap_or_default();
        let obj = self.add_obj(Some(body), None, parts);
        self.objs[obj].mat = "tyre";
        self.wheels.loose.push(Loose {
            obj,
            body,
            r,
            w: width,
            tyre,
            clear_of: Some(slot),
        });
        self.wheels.counts[1] += 1;
        println!(
            "play: the {}'s wheel {w} knocked off at {:.1} m/s",
            self.vehs[slot].model,
            vel.length()
        );
        self.event(
            "wheel_off",
            at,
            json!({"veh": slot, "wheel": w, "obj": obj, "dv": vel.length()}),
        );
        // (at most `LOOSE_MOST` lying about: the oldest goes)
        while self.wheels.loose.len() > LOOSE_MOST {
            let gone = self.wheels.loose.remove(0);
            self.wheels.fits.retain(|f| f.body != gone.body);
            self.remove_obj(gone.obj);
        }
        Some(self.wheels.loose.len() - 1)
    }

    /// Loose wheel `n` fitted to vehicle `slot`'s bare hub `w` (D-200): gone from the world, the
    /// car's wheel there again with the loose one's tyre (whole, flat or bare). Whether it went on.
    pub(crate) fn fit_wheel(&mut self, slot: usize, w: usize, n: usize, who: Option<u32>) -> bool {
        if self.vehs[slot].built.tyres.get(w) != Some(&TyreState::Off)
            || n >= self.wheels.loose.len()
        {
            return false;
        }
        let l = self.wheels.loose[n].clone();
        let v = &mut self.vehs[slot];
        if !v.built.set_tyre(&mut self.world, &v.file, w, l.tyre) {
            return false;
        }
        self.wheels.loose.remove(n);
        self.wheels.fits.retain(|f| f.body != l.body);
        for p in self.players.iter_mut() {
            p.bare.moved(l.body, None);
            if p.held == Some(l.body) {
                p.held = None;
            }
        }
        self.remove_obj(l.obj);
        self.wheels.counts[2] += 1;
        let at = self.wheel_now(slot, w).map_or(Vec3::ZERO, |x| x.0);
        println!(
            "play: a wheel fitted to the {}'s hub {w}",
            self.vehs[slot].model
        );
        let mut e = json!({"veh": slot, "wheel": w, "done": true});
        if let Some(id) = who {
            e["by"] = json!(id);
        }
        self.event("wheel_fit", at, e);
        true
    }

    /// After each step (D-200): each car's hubs' jolts (a hit bends an axle or knocks a wheel off),
    /// the hubs grinding, the loose wheels let meet their cars again, and the hands fitting wheels.
    pub(crate) fn axles_after(&mut self) {
        for slot in 0..self.vehs.len() {
            self.hub_jolts(slot);
        }
        self.hubs_grind();
        self.loose_clear();
        self.hands_on_wheels();
    }

    /// Vehicle `slot`'s hubs this tick: each wheel's inward jolt, and what a hit does.
    fn hub_jolts(&mut self, slot: usize) {
        if !self.axle_able(slot) {
            return;
        }
        // (the world's `bent_axles` off, triage, D-214: no blow bends an axle or takes a wheel)
        if !self.settings.on(settings::K::BentAxles) {
            self.vehs[slot].axles.trail.clear();
            return;
        }
        let chassis = self.vehs[slot].built.chassis;
        let Ok(b) = self.world.body(chassis) else {
            return;
        };
        // (asleep, or set down less than `SETTLE` ago and settling onto its wheels: no jolt read)
        if !b.is_active() || self.vehs[slot].built.age < SETTLE {
            self.vehs[slot].axles.trail.clear();
            return;
        }
        let (at, rot) = (Vec3::from(b.position()), Quat::from(b.rotation()));
        let (vel, spin) = (
            Vec3::from(b.linear_velocity()),
            Vec3::from(b.angular_velocity()),
        );
        let com = Vec3::from(self.vehs[slot].file.chassis.centre_of_mass);
        let wheels: Vec<Vec3> = self.vehs[slot].wheels0.iter().map(|w| w.0).collect();
        let a = &mut self.vehs[slot].axles;
        a.trail.push_back((rot, vel, spin));
        while a.trail.len() > 4 {
            a.trail.pop_front();
        }
        if a.trail.len() < 4 {
            return;
        }
        let t: Vec<(Quat, Vec3, Vec3)> = a.trail.iter().copied().collect();
        let mut hits: Vec<(usize, f32, Vec3)> = Vec::new();
        for (w, &p0) in wheels.iter().enumerate() {
            // (the hub as a point of the chassis going round with its yaw alone: its roll and its
            // pitch swing a hub below the middle to and fro and push nothing into the wheel)
            let hub = |k: usize| {
                let (q, v, s) = t[k];
                let up = q * Vec3::Y;
                v + (up * s.dot(up)).cross(q * (p0 - com))
            };
            let (v_now, v_was) = (hub(3), hub(0));
            let acc = rot.inverse() * ((v_now - v_was) / (3.0 * DT)) / GRAVITY;
            let side = if p0.x > 0.0 { -1.0 } else { 1.0 };
            let end = if p0.z > 0.0 { -1.0 } else { 1.0 };
            let across = (acc.x * side).max(0.0);
            let along = (acc.z * end).max(0.0);
            let jolt = across.hypot(along);
            let a = &mut self.vehs[slot].axles;
            a.peak_in[w] = a.peak_in[w].max(jolt);
            a.peak_across[w] = a.peak_across[w].max(across);
            let (px, pz) = a.peak_xz[w];
            a.peak_xz[w] = (px.max(acc.x.abs()), pz.max(acc.z.abs()));
            if jolt >= BEND_G {
                hits.push((w, jolt, v_now));
            } else if let Some(h) = a.hit[w].as_mut() {
                h.3 += 1;
                if h.3 > HIT_ENDS {
                    a.hit[w] = None;
                }
            }
        }
        for (w, jolt, v_now) in hits {
            if !self.against(slot, w) {
                if let Some(h) = self.vehs[slot].axles.hit[w].as_mut() {
                    h.3 += 1;
                }
                continue;
            }
            let off = self.vehs[slot].built.tyres[w] == TyreState::Off;
            let a = &mut self.vehs[slot].axles;
            a.peak_hit[w] = a.peak_hit[w].max(jolt);
            if self.wheels.watch_only || off {
                continue;
            }
            let fresh = a.hit[w].is_none();
            let (peak, from, way) = match a.hit[w] {
                Some((p, from, way, _)) => (p.max(jolt), from, way),
                // (in: a blow at the wheel pushes its steering arm and its tie rod in)
                None => (jolt, a.toe[w], if a.toe[w] < 0.0 { -1.0 } else { 1.0 }),
            };
            a.hit[w] = Some((peak, from, way, 0));
            // (a corner whose crush panel is torn off already gives its wheel up at the bend)
            let torn = crush_corners(self.vehs[slot].model)
                .and_then(|c| c.get(w).copied())
                .filter(|id| !id.is_empty())
                .is_some_and(|id| {
                    self.vehs[slot]
                        .built
                        .panels
                        .iter()
                        .any(|p| p.id == id && p.weld.is_none())
                });
            if peak >= OFF_G || torn {
                self.vehs[slot].axles.hit[w] = None;
                self.knock_wheel_off(slot, w, v_now);
                continue;
            }
            let share = ((peak - BEND_G) / (OFF_G - BEND_G)).clamp(0.0, 1.0);
            let toe = from + way * share * BEND_MOST.to_radians();
            if (toe - self.vehs[slot].axles.toe[w]).abs() > 1e-4 {
                self.bend_axle(slot, w, toe);
            }
            if fresh {
                self.wheels.counts[0] += 1;
                let c = self.wheel_now(slot, w).map_or(at, |x| x.0);
                println!(
                    "play: the {}'s axle {w} bent by a {jolt:.0} g jolt",
                    self.vehs[slot].model
                );
                self.event("axle_bent", c, json!({"veh": slot, "wheel": w, "g": jolt}));
            }
        }
    }

    /// Whether something not of vehicle `slot` is against its wheel `w` now (not the ground under
    /// it: an obstacle whose face there is not lying flat).
    fn against(&self, slot: usize, w: usize) -> bool {
        self.against_at(slot, w).unwrap_or(false)
    }

    fn against_at(&self, slot: usize, w: usize) -> Option<bool> {
        let v = &self.vehs[slot];
        let Ride::Car(id) = v.built.vehicle else {
            return None;
        };
        let (c, q) = self
            .world
            .vehicle(id)
            .ok()?
            .wheel_world_transform(w as u32)?;
        let (c, q) = (Vec3::from(c), Quat::from(q));
        let (r, width) = v.file.wheel_size(w);
        let shape = Shape::new_cylinder(width / 2.0 + AGAINST, r + AGAINST).ok()?;
        let mut own: Vec<BodyId> = vec![v.built.chassis];
        own.extend(v.built.panels.iter().map(|p| p.body));
        own.extend(v.seat.as_ref().map(|s| s.body));
        own.extend(
            self.riders
                .iter()
                .filter(|r| r.car == seats::Car::Jolt(slot))
                .filter_map(|r| r.seat.as_ref().map(|s| s.body)),
        );
        let q_shape = oxijolt::CollideShape::new(&shape, v3(c), q.into());
        let filter = QueryFilter::new().exclude_bodies(&own);
        let hits = self.world.collide_shape(&q_shape, &filter).ok()?;
        Some(hits.iter().any(|h| Vec3::from(h.normal).y.abs() < 0.7))
    }

    /// The bare hubs grinding along (D-200): heard and sparking every `SCRAPE_EVERY` ticks while
    /// one touches the road with its car going.
    fn hubs_grind(&mut self) {
        if self.tick % SCRAPE_EVERY != 0 {
            return;
        }
        let mut out = Vec::new();
        for slot in 0..self.vehs.len() {
            let v = &self.vehs[slot];
            if !v.built.tyres.contains(&TyreState::Off) {
                continue;
            }
            let Ride::Car(id) = v.built.vehicle else {
                continue;
            };
            let speed = self
                .world
                .body(v.built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
            if speed < SCRAPE_FROM {
                continue;
            }
            let Ok(c) = self.world.vehicle(id) else {
                continue;
            };
            for (w, s) in c.wheels().iter().enumerate() {
                if v.built.tyres.get(w) == Some(&TyreState::Off)
                    && let Some(k) = s.contact
                {
                    out.push((slot, w, Vec3::from(k.position), speed));
                }
            }
        }
        for (slot, w, at, s) in out {
            self.event("hub_scrape", at, json!({"veh": slot, "wheel": w, "s": s}));
        }
    }

    /// Each loose wheel still kept clear of the car it came off: let meet it once out of its box
    /// (or the car gone).
    fn loose_clear(&mut self) {
        for n in 0..self.wheels.loose.len() {
            let l = &self.wheels.loose[n];
            let Some(slot) = l.clear_of else {
                continue;
            };
            // (being fitted, it is let into its arch: kept clear of the car until it is done)
            if self.wheels.fits.iter().any(|f| f.body == l.body) {
                continue;
            }
            let Some((p, _)) = pose(&self.world, l.body) else {
                continue;
            };
            let m = Vec3::splat(l.r.max(l.w) + 0.05);
            let out = match self
                .vehs
                .get(slot)
                .and_then(|v| pose(&self.world, v.built.chassis).map(|c| (c, v.bounds)))
            {
                Some(((cp, cr), (lo, hi))) => {
                    let at = cr.inverse() * (p - cp);
                    at.cmplt(lo - m).any() || at.cmpgt(hi + m).any()
                }
                None => true,
            };
            if out {
                let body = l.body;
                self.wheels.loose[n].clear_of = None;
                if let Ok(mut b) = self.world.body_mut(body) {
                    let _ = b.clear_collision_group();
                    let _ = b.set_object_layer(oxijolt::ObjectLayer::MOVING);
                }
            }
        }
    }

    /// The loose wheel player `k` carries in their hands, if any: its index.
    pub(crate) fn wheel_in_hands(&self, k: usize) -> Option<usize> {
        let p = self.players.get(k)?;
        if p.mode != Mode::Walk {
            return None;
        }
        p.bare
            .hands
            .iter()
            .filter(|h| !h.point)
            .filter_map(|h| h.held)
            .find_map(|b| self.wheels.loose.iter().position(|l| l.body == b))
    }

    /// The bare hub player `k`'s carried wheel would go on (D-200): the nearest of the same size
    /// whose hub is within `FIT_NEAR` of the wheel's middle, its car, its wheel and the wheel's index.
    pub(crate) fn hub_to_fit(&self, k: usize) -> Option<(usize, usize, usize)> {
        let n = self.wheel_in_hands(k)?;
        let l = &self.wheels.loose[n];
        let (at, _) = pose(&self.world, l.body)?;
        let mut best: Option<(f32, usize, usize)> = None;
        for slot in 0..self.vehs.len() {
            let v = &self.vehs[slot];
            if !v.built.tyres.contains(&TyreState::Off) {
                continue;
            }
            for w in 0..v.built.tyres.len() {
                if v.built.tyres[w] != TyreState::Off {
                    continue;
                }
                let (r, width) = v.file.wheel_size(w);
                if (r - l.r).abs() > SAME_SIZE || (width - l.w).abs() > SAME_SIZE {
                    continue;
                }
                let Some((c, ..)) = self.wheel_now(slot, w) else {
                    continue;
                };
                let d = c.distance(at);
                if d <= FIT_NEAR && best.is_none_or(|b| d < b.0) {
                    best = Some((d, slot, w));
                }
            }
        }
        best.map(|(_, slot, w)| (slot, w, n))
    }

    /// Where player `k`'s hand carrying `held` takes it while they fit it (the hub), and the turn it
    /// is brought to (the hub's): none, not fitting.
    pub(crate) fn fit_carry(&self, k: usize, held: BodyId) -> Option<(Vec3, Quat)> {
        let who = self.players.get(k)?.id;
        let f = self
            .wheels
            .fits
            .iter()
            .find(|f| f.who == who && f.body == held)?;
        let Ride::Car(id) = self.vehs.get(f.slot)?.built.vehicle else {
            return None;
        };
        let (c, q) = self
            .world
            .vehicle(id)
            .ok()?
            .wheel_world_transform(f.wheel as u32)?;
        Some((Vec3::from(c), Quat::from(q)))
    }

    /// The hands fitting wheels, each tick: E held with a loose wheel carried to a bare hub of its
    /// size, from where you began, counts on; `FIT_SECS` of it and it is on. Anything else lets go.
    fn hands_on_wheels(&mut self) {
        let tick = self.tick;
        let mut keep: Vec<Fit> = Vec::new();
        let mut done: Vec<(usize, usize, BodyId, u32)> = Vec::new();
        let mut wrench: Vec<(Vec3, usize, usize, u32)> = Vec::new();
        for k in 0..self.players.len() {
            let p = &self.players[k];
            if !p.input.eh || p.mode != Mode::Walk {
                continue;
            }
            let Some((slot, w, n)) = self.hub_to_fit(k) else {
                continue;
            };
            let Some(feet) = p.character.and_then(|c| {
                self.world
                    .character(c)
                    .ok()
                    .map(|c| Vec3::from(c.position()))
            }) else {
                continue;
            };
            let (who, body) = (p.id, self.wheels.loose[n].body);
            let was = self
                .wheels
                .fits
                .iter()
                .find(|f| f.who == who && f.slot == slot && f.wheel == w && f.body == body)
                .filter(|f| f.feet.distance(feet) <= puncture::FIX_STRAY)
                .copied();
            let f = was.unwrap_or(Fit {
                who,
                body,
                slot,
                wheel: w,
                since: tick,
                feet,
            });
            let held = tick - f.since;
            if held as f32 * DT >= FIT_SECS {
                done.push((slot, w, body, who));
            } else {
                if held % 60 == 30 {
                    let at = self.wheel_now(slot, w).map_or(feet, |x| x.0);
                    wrench.push((at, slot, w, who));
                }
                keep.push(f);
            }
        }
        // (a wheel newly being fitted is let into its car's wheel arch: the car's panels' group,
        // so it meets the car no more until it is out of its box again, `loose_clear`)
        for f in keep.iter().filter(|f| f.since == tick) {
            if let Some(l) = self.wheels.loose.iter_mut().find(|l| l.body == f.body) {
                l.clear_of = Some(f.slot);
                let group = self.vehs[f.slot].built.collision.clone();
                if let Ok(mut b) = self.world.body_mut(f.body) {
                    let _ = b.set_collision_group(&group);
                    // (and on the panels' layer, which the wheels' casts never meet: the car's bare
                    // hub, its suspension at full stretch, stood its corner on the wheel being
                    // drawn in under it and threw it out past the hub's reach, D-204)
                    let _ = b.set_object_layer(gmat::vehicle::PANEL);
                }
            }
        }
        self.wheels.fits = keep;
        for (at, slot, w, who) in wrench {
            self.event(
                "wheel_fit",
                at,
                json!({"veh": slot, "wheel": w, "by": who, "done": false}),
            );
        }
        for (slot, w, body, who) in done {
            if let Some(n) = self.wheels.loose.iter().position(|l| l.body == body) {
                self.fit_wheel(slot, w, n, Some(who));
            }
        }
    }

    /// Player `k`'s hands fitting a wheel, 0 to 1 of the way (none: not fitting).
    pub(crate) fn fit_progress(&self, k: usize) -> Option<f32> {
        let who = self.players.get(k)?.id;
        let f = self.wheels.fits.iter().find(|f| f.who == who)?;
        Some(((self.tick - f.since) as f32 * DT / FIT_SECS).clamp(0.0, 1.0))
    }

    /// The bent wheels' lean (D-200), drawn: each one's pose as the snapshot sends it turned about
    /// its car's length, its top in, by `Axles::camber`.
    pub(crate) fn camber_wheels(&mut self) {
        for slot in 0..self.vehs.len() {
            let v = &self.vehs[slot];
            if !v.axles.bent() {
                continue;
            }
            let Some((_, cr)) = pose(&self.world, v.built.chassis) else {
                continue;
            };
            let tracked = v.rec.tracked();
            let mut set = Vec::new();
            for (w, &h) in v.built.wheels.iter().enumerate() {
                let lean = v.axles.camber(w);
                let Some(&(p0, _)) = v.wheels0.get(w) else {
                    continue;
                };
                if lean <= 0.0 {
                    continue;
                }
                let Some((p, q)) = tracked.get(h).and_then(|t| t.pose) else {
                    continue;
                };
                // (about the car's length: +θ takes its top toward its right, -x; in for a left wheel)
                let turn =
                    Quat::from_axis_angle(cr * Vec3::Z, if p0.x > 0.0 { lean } else { -lean });
                set.push((h, p, turn * q));
            }
            let v = &mut self.vehs[slot];
            for (h, p, q) in set {
                v.rec.set_pose(h, p, q);
            }
        }
    }

    /// For pictures (D-200): `PLAY_WHEEL_DEMO=what:x,z,heading[,kmh,yaw,secs,wall,len,ahead]` sets a
    /// new sedan down at (x, z) facing `heading` degrees at the second step, its hand brake off and
    /// out of gear (but `bend`'s, parked to be driven). `slide`: with `wall` (m) a concrete wall
    /// `len` m long (16) along its left that far from its side, its middle `ahead` m (4) ahead of the
    /// car's, and `secs` s (3) after the first player joined every body of it sent at `kmh` km/h
    /// along `yaw` degrees (0 its nose's way, 90 its left). `bend`: its front left axle bent in
    /// `BEND_MOST` at once. `off`: its front left wheel knocked off `secs` s after the first player
    /// joined, out to its left at 2 m/s.
    pub(crate) fn wheel_demo(&mut self) {
        let Ok(v) = std::env::var("PLAY_WHEEL_DEMO") else {
            return;
        };
        let (what, rest) = v.split_once(':').unwrap_or(("slide", v.as_str()));
        let f: Vec<&str> = rest.split(',').collect();
        let num = |i: usize, d: f32| f.get(i).and_then(|s| s.parse::<f32>().ok()).unwrap_or(d);
        let (x, z, heading) = (num(0, 0.0), num(1, 0.0), num(2, 0.0));
        let (kmh, yaw, secs, wall) = (num(3, 70.0), num(4, 70.0), num(5, 3.0), num(6, 0.0));
        let (len, ahead) = (num(7, 16.0), num(8, 4.0));
        if self.tick == 2 {
            match vehicle::load(&self.root.join(vehicle::model_path("sedan"))) {
                Ok(mut file) => {
                    tune(&mut file);
                    let floor = self.floor_at(x, z, 3.0);
                    let group = self.vehs.len() as u32 + 1;
                    let at = Vec3::new(x, floor, z);
                    match self.spawn_vehicle("sedan", file, group, at, heading, false, None) {
                        Ok(s) => {
                            self.wheels.demo = Some(s);
                            // (left to roll or slide as it is sent; one to be driven as parked)
                            if what != "bend" {
                                let v = &mut self.vehs[s];
                                v.ign.parked = false;
                                v.gear = 0;
                                v.want = 0;
                            }
                            if what == "bend" {
                                self.bend_axle(s, 0, BEND_MOST.to_radians());
                            }
                            if what == "slide" && wall > 0.0 {
                                let rot = Quat::from_rotation_y(heading.to_radians());
                                let side = self.vehs[s].bounds.1.x;
                                let mid = at + rot * Vec3::new(side + wall + 0.25, 0.75, ahead);
                                let half = Vec3::new(0.25, 0.75, len / 2.0);
                                let body = self.world.create_body(
                                    &Shape::new_box(half.into()).expect("a box"),
                                    &BodySettings::new_static()
                                        .position(v3(mid))
                                        .rotation(rot.into())
                                        .friction(0.8),
                                );
                                if let Ok(b) = body {
                                    let vis = Vis {
                                        kind: "box",
                                        dims: half.into(),
                                        at: Vec3::ZERO,
                                        rot: Quat::IDENTITY,
                                        colour: json!({"hex": "#9c978d"}),
                                    };
                                    self.add_obj(Some(b), None, vec![vis]);
                                }
                            }
                        }
                        Err(e) => eprintln!("play: PLAY_WHEEL_DEMO: {e}"),
                    }
                }
                Err(e) => eprintln!("play: PLAY_WHEEL_DEMO: {}", e.join("; ")),
            }
        }
        // (`secs` from the first player's joining)
        if self.wheels.demo_from.is_none() && !self.players.is_empty() {
            self.wheels.demo_from = Some(self.tick);
        }
        let Some(from) = self.wheels.demo_from else {
            return;
        };
        if self.tick != from + (secs / DT) as u64 {
            return;
        }
        let Some(slot) = self.wheels.demo else {
            return;
        };
        let Some((_, r)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        match what {
            "off" => {
                self.knock_wheel_off(slot, 0, r * Vec3::X * 2.0);
            }
            "slide" => {
                let dir = r * (Quat::from_rotation_y(yaw.to_radians()) * Vec3::Z);
                let vel = dir.with_y(0.0).normalize_or_zero() * kmh / 3.6;
                let v = &self.vehs[slot];
                let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
                    .chain(v.built.panels.iter().map(|p| p.body))
                    .collect();
                for b in bodies {
                    if let Ok(mut b) = self.world.body_mut(b) {
                        b.activate();
                        let _ = b.set_linear_velocity(vel.into());
                    }
                }
                println!("play: PLAY_WHEEL_DEMO sent the sedan at {kmh} km/h");
            }
            _ => {}
        }
    }
}
