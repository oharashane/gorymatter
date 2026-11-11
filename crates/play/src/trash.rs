//! The trash trucks (D-143; the owner: "automated trash trucks that clean the roads of gibs and
//! debris"; the sandbox plan's: "A rear hopper; a blade sweeps what's in it inside, bins and bodies
//! included, slapstick. A slider with a motor and a zone in the hopper; what's crushed is removed
//! after a while"). Their body is `vehicles/trash.toml`; their driver is `autodrive.rs`'s.
//!
//! - **Patrol.** Each drives itself round the town's streets (`autodrive::Goal::Patrol`) on the
//!   inputs a player gives, keeping right, slowing for corners, stopping for players, creatures,
//!   the dead and vehicles in its way and passing what stays. At a junction it turns toward a
//!   street with the dead lying in it, if one is on.
//! - **Picking up.** The dead lying on the road ahead of it (a zombie's remains, a severed part, a
//!   gib, a dead player's body: what `tidy.rs` clears) it drives past a lane's width to one side,
//!   stops beyond, lowers its scoop onto the road and backs up along the line the dead lie on,
//!   until they are on the scoop's plate or it has gone past where they lay; then it swings the
//!   scoop up and over the hopper's sill and packs: the hopper's floor tips up and pushes what fell
//!   in into the body. Nothing moves them but the scoop's plate, its arm and the packer (D-03).
//! - **Removed after a while.** The dead in its body or its hopper `KEEP` s fade as D-130's do, but
//!   in place, unseen in the closed body (no sinking through the floor), and their blood fades with
//!   them on every page (D-130's addition: a pool is its body's). A zombie still moving in there
//!   that long is crushed: it dies, and goes as the dead do.
//! - **A player at the wheel** drives it as any truck (the key, the gears); L lowers the scoop, and
//!   L again swings it up and packs. Out again, its driver takes over from where it stands.
//! - **Wrecked**, or stuck `STUCK` s, with nobody within `comeback::NEAR` m, a fresh one stands at
//!   its home `AGAIN` s on (the wreck goes, as the homes' do, D-113); erased, it comes back home as
//!   every erased vehicle does.
//! - **How many**: the world's `trash_trucks` (0 to 2; 0 none). They live at a depot on the open
//!   ground in the south-west outskirts, west of the first street's run south to the highway and
//!   across it from Dock Road's west end (`DEPOT`), made at the first step after everything else.
//!   A test's game makes none unless it sets `trash.on`.

use super::*;
use crate::autodrive::{Command, Driver, Goal, Roads};

/// The model's name, as its file and the game call it.
pub(crate) const MODEL: &str = "trash";
/// The scoop's panel (its hinge has the scoop's motor) and the packer's.
pub(crate) const SCOOP: &str = "scoop";
pub(crate) const PACKER: &str = "packer";
/// The panels that carry what is put in: they meet flesh as any body does, not as D-93 has a
/// vehicle meet it (`dump::carries`).
pub(crate) const CARRIES: [&str; 14] = [
    "scoop",
    "scoop_plate",
    "scoop_lip",
    "scoop_l",
    "scoop_r",
    "packer",
    "hopper_pan",
    "hopper_l",
    "hopper_r",
    "body_floor",
    "body_l",
    "body_r",
    "body_front",
    "body_header",
];
/// Its paint: a municipal green.
pub(crate) const PAINT: &str = "#3f7a3c";
/// The scoop's angles (degrees): down on the road, up and shut; the packer's, up and over.
pub(crate) const SCOOP_UP: f32 = 175.0;
pub(crate) const PACK_UP: f32 = 115.0;
/// The scoop's motor while it lies on the road (N·m): enough to hold it down on its stop against
/// what it backs into, little enough that the road lifts it over a bump.
pub(crate) const SCOOP_LIGHT: f32 = 4000.0;
/// What lies in the body or the hopper this long (s) is removed.
pub(crate) const KEEP: f32 = 20.0;
/// The body and the hopper inside, in the chassis's frame (its low and high corners).
pub(crate) const ZONE: (Vec3, Vec3) = (Vec3::new(-1.15, 0.2, -4.42), Vec3::new(1.15, 2.25, -0.2));
/// Its speed in town (m/s) and how far right of a street's middle it keeps (m).
pub(crate) const CRUISE: f32 = 25.0 / 3.6;
pub(crate) const KEEP_RIGHT: f32 = 4.0;
/// The dead it goes for: on the road ahead of it along its way, this far at most and this far at
/// least (m), and no nearer a player than this.
pub(crate) const SEEK: f32 = 70.0;
const SEEK_LEAST: f32 = 26.0;
const NOT_NEAR: f32 = 2.0;
/// Passing them, its side this far from where they lie (m); it stops with its rear axle this far
/// beyond them, and backs up to this far past them.
const PASS_BY: f32 = 3.4;
const STOP_PAST: f32 = 18.0;
const BACK_PAST: f32 = 4.0;
/// Backing up (m/s): briskly, so what lies on the road rides up the scoop's lip onto its plate
/// (backed into at 0.5 and 1.5 m/s, the dead were pushed along at its edge; at 3 m/s they went
/// onto it, `trash_lift_probe`); it stops when they have been pushed this far (m) or its edge is
/// this far past where they lay.
const BACK: f32 = 2.5;
const PUSHED: f32 = 3.0;
/// The dead lying within this of the one it goes for go with it (m).
const WITH: f32 = 2.5;
/// The most goes at the same dead.
const TRIES: u32 = 4;
const PAST: f32 = 2.5;
/// The scoop's plate from the chassis's middle (its far edge and its near one, along z) and half
/// its width (m).
const PLATE: [f32; 3] = [-5.85, -4.5, 1.05];
/// A wrecked or stuck one is replaced at home this long after (s); stuck means this long (s).
pub(crate) const AGAIN: f32 = 60.0;
pub(crate) const STUCK: f32 = 30.0;
/// One it gave up on is left this long (s).
const LEAVE: f32 = 120.0;
/// The depot (D-143): its pad's middle (x, z), the bays' places along its west side, each truck
/// facing east to the gate, and the gate where its drive meets the first street's run south.
pub(crate) const DEPOT: [f32; 2] = [-166.0, -178.0];
pub(crate) const BAYS: [[f32; 2]; 2] = [[-170.0, -174.0], [-170.0, -182.0]];
pub(crate) const BAY_HEADING: f32 = 90.0;
const GATE_X: f32 = -148.0;

/// What a truck is doing.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Job {
    /// Round the streets, looking for the dead on the road ahead.
    Patrol,
    /// Driving past the dead to stop beyond them.
    Pass(Target),
    /// The scoop going down.
    Lower(Target),
    /// Backing up onto them.
    Back(Target),
    /// The scoop up, then the packer: the dead in (or not).
    Cycle(Option<Target>),
    /// Driving to its driver's goal as told (a scene's, a test's): no looking for the dead.
    #[cfg_attr(not(test), allow(dead_code))]
    Told,
}

/// The dead it goes for: the body (its reference part), where it lay, the street's way the truck
/// goes, and the bodies lying with it (they fit on the scoop too).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Target {
    pub(crate) body: BodyId,
    pub(crate) at: Vec3,
    pub(crate) way: Vec3,
    pub(crate) with: Vec<BodyId>,
    pub(crate) since: u64,
    /// Goes at it so far (it goes again, up to `TRIES`, while some of them still lie there).
    pub(crate) tries: u32,
}

/// The scoop and the packer between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Arm {
    /// Up and shut, the packer down.
    Stowed,
    /// Going down, or down on the road.
    Down,
    /// Swinging up (since the tick), then the packer up, then down.
    Lifting(u64),
    PackUp(u64),
    PackDown(u64),
}

pub(crate) struct Truck {
    /// Its home (an index into the town's homes) and its vehicle's slot (none until made).
    pub(crate) home: usize,
    pub(crate) slot: Option<usize>,
    pub(crate) driver: Driver,
    pub(crate) job: Job,
    pub(crate) arm: Arm,
    /// Someone at its wheel last tick.
    pub(crate) manned: bool,
    /// The tick it was first found wrecked or stuck.
    pub(crate) bad: Option<u64>,
    /// The dead it gave up on, and when.
    pub(crate) left: Vec<(BodyId, u64)>,
    /// What it has taken in, and fresh ones made at home.
    pub(crate) taken: u32,
    pub(crate) fresh: u32,
}

/// What the trash trucks keep.
#[derive(Default)]
pub(crate) struct Trash {
    /// Whether the game makes them at all: a server does; a test's game only if it sets this.
    pub(crate) on: bool,
    pub(crate) trucks: Vec<Truck>,
    pub(crate) roads: Roads,
    /// The dead inside a truck and how long they have lain there (s), by their reference part.
    pub(crate) inside: Vec<(BodyId, f32)>,
    /// Removed so far, and zombies crushed.
    pub(crate) removed: u32,
    pub(crate) crushed: u32,
}

/// Whether panel `id` of `model` carries what is put in it: the trash truck's scoop, hopper and
/// body.
pub(crate) fn carries(model: &str, id: &str) -> bool {
    model == MODEL && CARRIES.contains(&id)
}

/// A body's first part that is not cut off (a cut part is a sensor, D-55): where it lies.
pub(crate) fn ref_part(b: &h::Body) -> BodyId {
    b.parts
        .iter()
        .zip(b.spec.parts.iter())
        .find(|(_, s)| !s.cut)
        .map_or(b.parts[0], |(&p, _)| p)
}

/// The roads the trucks know: the town's streets, and a spur from its south-west junction down the
/// first street's run south to the depot's drive, along it to the gate and into the depot.
pub(crate) fn roads(c: &city::City) -> Roads {
    let mut r = Roads::town(c);
    if c.streets.len() < 2 {
        return r;
    }
    let x0 = c.streets[0];
    let [dx, dz] = DEPOT;
    r.spur(
        0,
        &[
            Vec3::new(x0, 0.0, dz),
            Vec3::new(GATE_X, 0.0, dz),
            Vec3::new(dx, 0.0, dz),
        ],
        6.0,
    );
    // (the first street's own half, down to the drive)
    let e = r.edges.len() - 3;
    r.half[e] = city::STREET / 2.0;
    r
}

impl Game {
    /// The trash trucks' world setting: how many (D-143), none in a test's game that did not ask.
    pub(crate) fn trash_wanted(&self) -> usize {
        if !self.trash.on
            || self
                .city
                .homes
                .iter()
                .all(|h| h.kind != city::HomeKind::Trash)
        {
            return 0;
        }
        (self.settings.n(settings::K::TrashTrucks) as usize).min(BAYS.len())
    }

    /// The depot's paint (drawn, never a body) and the trucks the setting asks for, at the first
    /// step after everything else: every body made before is made as it was.
    pub(crate) fn make_trash(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if !self.trash.on {
            return Ok(());
        }
        self.trash.roads = roads(&self.city);
        let homes: Vec<usize> = (0..self.city.homes.len())
            .filter(|&i| self.city.homes[i].kind == city::HomeKind::Trash)
            .collect();
        if homes.is_empty() {
            return Ok(());
        }
        self.make_depot();
        for (n, &i) in homes.iter().enumerate() {
            self.trash.trucks.push(Truck {
                home: i,
                slot: None,
                driver: Driver::new(Goal::Patrol, CRUISE, KEEP_RIGHT, 7 + n as u32),
                job: Job::Patrol,
                arm: Arm::Stowed,
                manned: false,
                bad: None,
                left: Vec::new(),
                taken: 0,
                fresh: 0,
            });
        }
        for n in 0..self.trash_wanted() {
            self.make_truck(n)?;
        }
        Ok(())
    }

    /// Truck `n` made at its home (in its slot if it had one), running, in first, its scoop going
    /// up to shut the hopper; its home watched for an erased one.
    pub(crate) fn make_truck(&mut self, n: usize) -> Result<(), Box<dyn std::error::Error>> {
        let h = self.city.homes[self.trash.trucks[n].home].clone();
        let slot = self.trash.trucks[n].slot.unwrap_or(self.vehs.len());
        if slot < self.vehs.len() && self.standing(slot) {
            self.despawn_vehicle(slot);
        }
        let slot = self.lot_vehicle(&h.bay(), slot)?;
        let at = Vec3::from(h.at);
        let floor = self.floor_at(at.x, at.z, at.y + 1.5);
        if self.homes.len() <= slot {
            self.homes.resize(slot + 1, None);
        }
        self.homes[slot] = Some((at.with_y(floor), h.heading));
        self.truck_ready(n, slot);
        println!(
            "play: a trash truck at its depot at ({:.0}, {:.0}), slot {slot}",
            at.x, at.z
        );
        Ok(())
    }

    /// Truck `n` set down at `at` facing `heading` (degrees), running, its scoop going up, its
    /// driver planning afresh from there (for a scene or a test): its slot.
    pub(crate) fn place_truck(
        &mut self,
        n: usize,
        at: Vec3,
        heading: f32,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let slot = self.trash.trucks[n].slot.unwrap_or(self.vehs.len());
        if slot < self.vehs.len() && self.standing(slot) {
            self.despawn_vehicle(slot);
        }
        let mut file =
            vehicle::load(&self.root.join(vehicle::model_path(MODEL))).map_err(|e| e.join("; "))?;
        tune(&mut file);
        let floor = self.floor_at(at.x, at.z, at.y + 3.0);
        let slot = self.spawn_vehicle(
            MODEL,
            file,
            slot as u32 + 1,
            at.with_y(floor),
            heading,
            false,
            crate::fastcars::paint_of(MODEL),
        )?;
        self.truck_ready(n, slot);
        Ok(slot)
    }

    /// Truck `n` in `slot`: running, in first, its patrol planned from where it stands, its scoop
    /// going up (it is built down on the road).
    fn truck_ready(&mut self, n: usize, slot: usize) {
        let v = &mut self.vehs[slot];
        v.ign.run = ignition::Run::On;
        v.ign.parked = false;
        self.set_gear(slot, 1);
        self.rouse(slot);
        let t = &mut self.trash.trucks[n];
        t.slot = Some(slot);
        t.job = Job::Patrol;
        t.bad = None;
        t.manned = false;
        t.driver.set(Goal::Patrol);
        t.driver.replan();
        self.trash_arm(n, false);
    }

    /// The depot's yard, drawn and never a body (as the helicopter's pad, D-134): a concrete pad,
    /// the bays' lines, a kerb's stripe round it, and its drive out to the first street's run south.
    fn make_depot(&mut self) {
        let [dx, dz] = DEPOT;
        let floor = self.floor_at(dx, dz, 2.0);
        let flat = |x: f32, z: f32, hx: f32, hz: f32, y: f32, colour: Value| Vis {
            kind: "box",
            dims: [hx, 0.01, hz],
            at: Vec3::new(x - dx, y, z - dz),
            rot: Quat::IDENTITY,
            colour,
        };
        let concrete = json!({"hex": "#6d6b66"});
        let white = json!({"hex": "#e4e2da"});
        let yellow = json!({"hex": "#d6b02a"});
        let x0 = self.city.streets.first().copied().unwrap_or(-123.0) - city::STREET / 2.0;
        let mut parts = vec![
            flat(dx, dz, 14.0, 10.0, 0.04, concrete.clone()),
            // (the drive to the street, 10 m wide)
            flat(
                (dx + 14.0 + x0) / 2.0,
                dz,
                (x0 - dx - 14.0) / 2.0,
                5.0,
                0.035,
                json!({"hex": "#45443f"}),
            ),
        ];
        for [bx, bz] in BAYS {
            for s in [-1.0, 1.0] {
                parts.push(flat(bx, bz + s * 1.9, 6.0, 0.08, 0.05, white.clone()));
            }
            parts.push(flat(bx - 6.0, bz, 0.08, 1.9, 0.05, white.clone()));
        }
        for s in [-1.0f32, 1.0] {
            parts.push(flat(dx, dz + s * 9.8, 14.0, 0.15, 0.05, yellow.clone()));
            parts.push(flat(
                dx - 13.8,
                dz + s * 5.0,
                0.15,
                5.0,
                0.05,
                yellow.clone(),
            ));
        }
        let id = self.add_obj(None, None, parts);
        self.objs[id].fixed = Some((Vec3::new(dx, floor, dz), Quat::IDENTITY));
        self.objs[id].mat = "concrete";
    }

    /// Truck `n`'s scoop down (`down`) onto the road, light, or up: up runs the packer after.
    pub(crate) fn trash_arm(&mut self, n: usize, down: bool) {
        let Some(slot) = self.trash.trucks[n].slot else {
            return;
        };
        let tick = self.tick;
        if let Some(s) = self.vehs[slot].built.powered(SCOOP) {
            if down {
                s.motor.torque = SCOOP_LIGHT;
                s.aim(0.0);
            } else {
                s.motor.torque = scoop_torque();
                s.aim(SCOOP_UP.to_radians());
            }
        }
        if let Some(p) = self.vehs[slot].built.powered(PACKER) {
            p.aim(0.0);
        }
        self.trash.trucks[n].arm = if down { Arm::Down } else { Arm::Lifting(tick) };
        self.wake_vehicle(slot);
    }

    /// A hinge's angle on truck slot `slot` (degrees), if it still hangs.
    pub(crate) fn trash_angle(&mut self, slot: usize, panel: &str) -> Option<f32> {
        let world = &self.world;
        self.vehs[slot]
            .built
            .powered(panel)
            .and_then(|b| b.angle(world))
            .map(f32::to_degrees)
    }

    /// The scoop and the packer each tick: up, then the packer up and down again.
    fn arm_tick(&mut self, n: usize) {
        let Some(slot) = self.trash.trucks[n].slot else {
            return;
        };
        let tick = self.tick;
        let secs = |t0: u64| (tick - t0) as f32 * DT;
        let scoop = self.trash_angle(slot, SCOOP);
        let pack = self.trash_angle(slot, PACKER);
        match self.trash.trucks[n].arm {
            Arm::Lifting(t0) => {
                // (up and a second for what is in it to slide off, or longer than it takes)
                let up = scoop.is_none_or(|a| a > SCOOP_UP - 5.0);
                if (up && secs(t0) > 1.0 && self.trash_settled(t0, slot)) || secs(t0) > 9.0 {
                    if let Some(p) = self.vehs[slot].built.powered(PACKER) {
                        p.aim(PACK_UP.to_radians());
                    }
                    self.trash.trucks[n].arm = Arm::PackUp(tick);
                    self.wake_vehicle(slot);
                }
            }
            Arm::PackUp(t0) => {
                if pack.is_none_or(|a| a > PACK_UP - 5.0) || secs(t0) > 4.0 {
                    if let Some(p) = self.vehs[slot].built.powered(PACKER) {
                        p.aim(0.0);
                    }
                    self.trash.trucks[n].arm = Arm::PackDown(tick);
                }
            }
            Arm::PackDown(t0) => {
                if pack.is_none_or(|a| a < 3.0) || secs(t0) > 4.0 {
                    self.trash.trucks[n].arm = Arm::Stowed;
                }
            }
            Arm::Stowed | Arm::Down => {}
        }
    }

    /// Whether the scoop has stood up long enough for what it lifted to slide off (1 s at the
    /// top).
    fn trash_settled(&self, t0: u64, _slot: usize) -> bool {
        // (it takes about 4 s to swing up at its 45 degrees a second)
        (self.tick - t0) as f32 * DT > SCOOP_UP / scoop_speed() + 1.0
    }

    /// L at the wheel of trash truck `slot` (player `k`): the scoop down, or up and packing.
    pub(crate) fn trash_key(&mut self, k: usize, slot: usize) {
        let Some(n) = self.trash.trucks.iter().position(|t| t.slot == Some(slot)) else {
            // (one not of the patrol's: a scene's)
            if let Some(s) = self.vehs[slot].built.powered(SCOOP) {
                let down = s.target().is_some_and(|t| t > 1.0);
                s.motor.torque = if down { SCOOP_LIGHT } else { scoop_torque() };
                s.aim(if down { 0.0 } else { SCOOP_UP.to_radians() });
            }
            self.wake_vehicle(slot);
            return;
        };
        let down = !matches!(self.trash.trucks[n].arm, Arm::Down);
        self.trash_arm(n, down);
        println!(
            "play: player {} {} a trash truck's scoop",
            self.players[k].id,
            if down { "lowered" } else { "raised" }
        );
    }

    /// Each tick: the setting's trucks made or let go, each truck's arm, its job and its driver's
    /// inputs for `engines_before`, and the dead inside removed after a while.
    pub(crate) fn trash_tick(&mut self) {
        if !self.trash.on || self.trash.trucks.is_empty() {
            return;
        }
        if self.tick % 60 == 0 {
            self.trash_count();
        }
        for n in 0..self.trash.trucks.len() {
            let Some(slot) = self.trash.trucks[n].slot else {
                continue;
            };
            if !self.standing(slot) || self.vehs[slot].model != MODEL {
                self.trash_gone(n);
                continue;
            }
            self.arm_tick(n);
            if self.wrecked(slot) || self.vehs[slot].burning {
                self.trash_bad(n, slot);
                continue;
            }
            if self.vehs[slot].driver.is_some() {
                let t = &mut self.trash.trucks[n];
                t.manned = true;
                t.bad = None;
                if !matches!(t.job, Job::Patrol) {
                    t.job = Job::Patrol;
                }
                continue;
            }
            if self.trash.trucks[n].manned {
                // handed back: on from where it stands, its scoop up and packed first
                let t = &mut self.trash.trucks[n];
                t.manned = false;
                t.driver.set(Goal::Patrol);
                t.driver.replan();
                if t.arm == Arm::Down {
                    self.trash_arm(n, false);
                    self.trash.trucks[n].job = Job::Cycle(None);
                }
                // (left switched off: its key turned again, D-96)
                let v = &mut self.vehs[slot];
                v.ign.parked = false;
            }
            self.trash_job(n, slot);
            if self.trash.trucks[n].driver.stuck > STUCK {
                self.trash_bad(n, slot);
            } else {
                self.trash.trucks[n].bad = None;
            }
        }
        if self.tick % 30 == 0 {
            self.trash_inside();
        }
    }

    /// The setting's number of trucks: one made at its home when wanted (its place clear), the
    /// last let go when not (nobody in it, nobody near it).
    fn trash_count(&mut self) {
        let want = self.trash_wanted();
        for n in 0..self.trash.trucks.len() {
            let out = self.trash.trucks[n].slot.is_some_and(|s| self.standing(s));
            if n < want && !out && self.trash.trucks[n].bad.is_none() {
                if self.bay_clear(n)
                    && let Err(e) = self.make_truck(n)
                {
                    eprintln!("play: a trash truck: {e}");
                }
            } else if n >= want
                && out
                && let Some(s) = self.trash.trucks[n].slot
                && !self.occupied(s)
                && !self.near_player(s, comeback::NEAR)
            {
                self.despawn_vehicle(s);
                println!("play: a trash truck taken off the streets (trash_trucks {want})");
            }
        }
    }

    /// Whether truck `n`'s bay is clear of vehicles and players.
    fn bay_clear(&self, n: usize) -> bool {
        let at = Vec3::from(self.city.homes[self.trash.trucks[n].home].at);
        let cars = self.vehs.iter().enumerate().all(|(k, v)| {
            Some(k) == self.trash.trucks[n].slot
                || pose(&self.world, v.built.chassis)
                    .is_none_or(|(p, _)| (p - at).with_y(0.0).length() > 6.0)
        });
        let people = self.players.iter().all(|p| {
            p.character
                .and_then(|c| self.world.character(c).ok())
                .is_none_or(|c| (Vec3::from(c.position()) - at).with_y(0.0).length() > 6.0)
        });
        cars && people
    }

    /// Whether a player is within `r` m of vehicle `slot`.
    fn near_player(&self, slot: usize, r: f32) -> bool {
        let at = self.body_at(self.vehs[slot].built.chassis);
        self.players.iter().any(|p| {
            p.character
                .and_then(|c| self.world.character(c).ok())
                .is_some_and(|c| Vec3::from(c.position()).distance(at) < r)
        })
    }

    /// Truck `n` wrecked or stuck: `AGAIN` s on, with nobody in it or near it, the wreck goes and a
    /// fresh one stands at home (its place clear).
    fn trash_bad(&mut self, n: usize, slot: usize) {
        let tick = self.tick;
        let since = *self.trash.trucks[n].bad.get_or_insert(tick);
        if (tick - since) as f32 * DT < AGAIN
            || self.occupied(slot)
            || self.near_player(slot, comeback::NEAR)
            || !self.bay_clear(n)
        {
            return;
        }
        println!("play: a trash truck wrecked or stuck: a fresh one at its depot");
        self.trash.trucks[n].fresh += 1;
        if let Err(e) = self.make_truck(n) {
            eprintln!("play: a fresh trash truck: {e}");
        }
    }

    /// Truck `n`'s vehicle gone (cleared as a wreck, D-130): a fresh one at home when its place is
    /// clear and the setting still wants it; erased, it comes back as every erased vehicle does.
    fn trash_gone(&mut self, n: usize) {
        let Some(slot) = self.trash.trucks[n].slot else {
            return;
        };
        if self.gone.iter().any(|g| g.slot == slot) || n >= self.trash_wanted() {
            return;
        }
        if self.bay_clear(n) {
            self.trash.trucks[n].fresh += 1;
            if let Err(e) = self.make_truck(n) {
                eprintln!("play: a fresh trash truck: {e}");
            }
        }
    }

    /// Truck `n`'s job this tick, and its driver's inputs.
    fn trash_job(&mut self, n: usize, slot: usize) {
        let tick = self.tick;
        let job = self.trash.trucks[n].job.clone();
        let (pos, rot) = pose(&self.world, self.vehs[slot].built.chassis).unwrap_or_default();
        let f = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
        let rear_axle = pos
            + f * (-self.vehs[slot].file.wheels.wheelbase / 2.0
                + self.vehs[slot].file.wheels.offset);
        match job {
            Job::Patrol => {
                self.trash.trucks[n].driver.ignore.clear();
                self.trash.trucks[n].driver.through_dead = false;
                self.trash.trucks[n].driver.set(Goal::Patrol);
                if tick % 30 == (n as u64 * 7) % 30
                    && let Some(t) = self.trash_seek(n, slot)
                {
                    let side = autodrive::right_of(t.way);
                    // (past them on the side with more road: toward the street's middle)
                    let across = self.trash.roads.on_road(t.at).map_or(0.0, |(e, _, c)| {
                        let [a, b] = self.trash.roads.edges[e];
                        let u = (self.trash.roads.nodes[b] - self.trash.roads.nodes[a])
                            .with_y(0.0)
                            .normalize_or_zero();
                        if u.dot(t.way) > 0.0 { c } else { -c }
                    });
                    let off = if across > -2.0 { -PASS_BY } else { PASS_BY };
                    let points = vec![
                        rear_axle,
                        t.at + t.way * -10.0 + side * off,
                        t.at + t.way * STOP_PAST + side * off,
                    ];
                    let d = &mut self.trash.trucks[n].driver;
                    d.ignore = std::iter::once(t.body)
                        .chain(t.with.iter().copied())
                        .collect();
                    d.set(Goal::Follow {
                        points,
                        reverse: false,
                    });
                    println!(
                        "play: a trash truck going for the dead at ({:.1}, {:.1})",
                        t.at.x, t.at.z
                    );
                    self.trash.trucks[n].job = Job::Pass(t);
                }
            }
            Job::Pass(t) => {
                // (its scoop down once it is there and its last packing done)
                if self.trash.trucks[n].driver.arrived && self.trash.trucks[n].arm == Arm::Stowed {
                    self.trash_arm(n, true);
                    self.trash.trucks[n].job = Job::Lower(Target { since: tick, ..t });
                } else if self.trash_lost(&t) || (tick - t.since) as f32 * DT > 60.0 {
                    self.trash_give_up(n, &t);
                }
            }
            Job::Lower(t) => {
                let a = self.trash_angle(slot, SCOOP).unwrap_or(0.0);
                if a < 3.0 || (tick - t.since) as f32 * DT > 6.0 {
                    let points = vec![rear_axle, t.at + t.way * 8.0, t.at - t.way * BACK_PAST];
                    // (backing into the dead: those lying about where it goes are its work too)
                    let with: Vec<BodyId> = self
                        .lying_dead()
                        .iter()
                        .map(|(b, _)| *b)
                        .filter(|&b| b != t.body && self.body_at(b).distance(t.at) < WITH)
                        .collect();
                    let d = &mut self.trash.trucks[n].driver;
                    d.through_dead = true;
                    d.set(Goal::Follow {
                        points,
                        reverse: true,
                    });
                    self.trash.trucks[n].job = Job::Back(Target {
                        since: tick,
                        with,
                        ..t
                    });
                }
            }
            Job::Back(t) => {
                // on the plate; or pushed along by its edge (it lay that far back), or the plate's
                // edge well past where it lay; or the line's end
                let inv = rot.inverse();
                let on = {
                    let q = inv * (self.body_at(t.body) - pos);
                    q.z > PLATE[0] + 0.3 && q.z < PLATE[1] + 0.2 && q.x.abs() < PLATE[2]
                };
                let tip = pos + rot * Vec3::new(0.0, 0.0, PLATE[0]);
                let to_it = (tip - t.at).with_y(0.0).dot(-t.way);
                let pushed = (self.body_at(t.body) - t.at).with_y(0.0).length() > PUSHED;
                let past = to_it > PAST;
                self.trash.trucks[n].driver.back = BACK;
                let d = &self.trash.trucks[n].driver;
                let done = on || pushed || past || d.arrived || (tick - t.since) as f32 * DT > 40.0;
                if done {
                    self.trash.trucks[n].driver.set(Goal::Halt);
                    self.trash_arm(n, false);
                    self.trash.trucks[n].job = Job::Cycle(Some(Target { since: tick, ..t }));
                }
            }
            Job::Told => {}
            Job::Cycle(t) => {
                self.trash.trucks[n].driver.set(Goal::Halt);
                if self.trash.trucks[n].arm == Arm::Stowed {
                    let mut next = None;
                    if let Some(t) = t {
                        let inside = std::iter::once(t.body)
                            .chain(t.with.iter().copied())
                            .filter(|&b| self.in_truck(slot, self.body_at(b)))
                            .count();
                        self.trash.trucks[n].taken += inside as u32;
                        if inside > 0 {
                            println!("play: a trash truck took in {inside} of the dead");
                        }
                        // some still lying there: pulled forward along their line and at them
                        // again
                        let left: Vec<BodyId> = self
                            .lying_dead()
                            .iter()
                            .map(|(b, _)| *b)
                            .filter(|&b| {
                                let at = self.body_at(b);
                                at.distance(t.at) < WITH + 1.0
                                    && !self.in_any_truck(at)
                                    && self.trash.roads.on_road(at).is_some()
                            })
                            .collect();
                        let nearest = left.iter().copied().min_by(|&a, &b| {
                            let d = |x: BodyId| self.body_at(x).distance(rear_axle);
                            d(a).total_cmp(&d(b))
                        });
                        match nearest {
                            Some(b) if t.tries < TRIES => {
                                let at = self.body_at(b);
                                next = Some(Target {
                                    body: b,
                                    at,
                                    way: t.way,
                                    with: left.iter().copied().filter(|&x| x != b).collect(),
                                    since: tick,
                                    tries: t.tries + 1,
                                });
                            }
                            Some(_) if inside == 0 => self.trash_give_up(n, &t),
                            _ => {}
                        }
                    }
                    match next {
                        Some(t) => {
                            let ahead = t.at + t.way * STOP_PAST;
                            let d = &mut self.trash.trucks[n].driver;
                            d.through_dead = true;
                            d.ignore = std::iter::once(t.body)
                                .chain(t.with.iter().copied())
                                .collect();
                            d.set(Goal::Follow {
                                points: vec![rear_axle, ahead],
                                reverse: false,
                            });
                            self.trash.trucks[n].job = Job::Pass(t);
                        }
                        None => {
                            self.trash.trucks[n].job = Job::Patrol;
                            self.trash.trucks[n].driver.set(Goal::Patrol);
                            self.trash.trucks[n].driver.replan();
                        }
                    }
                }
            }
        }
        // its patrol turns toward a street with the dead lying in it
        let prefer = self.mess_edges();
        let roads = std::mem::take(&mut self.trash.roads);
        let mut d = std::mem::replace(
            &mut self.trash.trucks[n].driver,
            Driver::new(Goal::Halt, 0.0, 0.0, 1),
        );
        d.prefer = prefer;
        let c = self.auto_drive(slot, &mut d, &roads);
        self.trash.trucks[n].driver = d;
        self.trash.roads = roads;
        self.auto_command(slot, c);
    }

    /// A driver's command handed to vehicle `slot`: its gear and its key now, its pedals and its
    /// wheel to `engines_before`, which drives it with them as it would a player's keys.
    pub(crate) fn auto_command(&mut self, slot: usize, c: Command) {
        if let Some(g) = c.gear {
            self.set_gear(slot, g);
        }
        if c.crank && !matches!(self.vehs[slot].ign.run, ignition::Run::Cranking { .. }) {
            self.crank(seats::Car::Jolt(slot), None);
        }
        self.auto.insert(
            slot,
            Input {
                f: c.f,
                s: c.s,
                hb: c.hb,
                ..Input::default()
            },
        );
    }

    /// The edges with the dead lying on them.
    fn mess_edges(&self) -> Vec<usize> {
        let mut out = Vec::new();
        for (b, _) in self.lying_dead() {
            if let Some((e, _, _)) = self.trash.roads.on_road(self.body_at(b))
                && !out.contains(&e)
            {
                out.push(e);
            }
        }
        out
    }

    /// The dead lying about: each body's reference part and its whole body's parts.
    fn lying_dead(&self) -> Vec<(BodyId, Vec<BodyId>)> {
        self.pieces
            .iter()
            .chain(self.corpses.iter())
            .chain(
                self.zombies
                    .iter()
                    .filter(|z| z.brain.is_none())
                    .map(|z| &z.body),
            )
            .map(|b| (ref_part(b), b.parts.clone()))
            .collect()
    }

    /// Whether `p` is inside trash truck `slot`'s body or hopper.
    pub(crate) fn in_truck(&self, slot: usize, p: Vec3) -> bool {
        let Some((pos, rot)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return false;
        };
        let q = rot.inverse() * (p - pos);
        let (lo, hi) = ZONE;
        q.x > lo.x && q.x < hi.x && q.y > lo.y && q.y < hi.y && q.z > lo.z && q.z < hi.z
    }

    /// Whether `p` is inside any trash truck.
    fn in_any_truck(&self, p: Vec3) -> bool {
        self.trash
            .trucks
            .iter()
            .filter_map(|t| t.slot)
            .any(|s| self.standing(s) && self.vehs[s].model == MODEL && self.in_truck(s, p))
    }

    /// The dead truck `n` goes for: on a road its line runs along, ahead of it between `SEEK_LEAST`
    /// and `SEEK` m, on the ground, no player near, not given up on, not in a truck; the nearest,
    /// with those lying within a metre of it.
    fn trash_seek(&self, n: usize, slot: usize) -> Option<Target> {
        let t = &self.trash.trucks[n];
        let path = t.driver.path();
        if path.len() < 2 {
            return None;
        }
        let (pos, rot) = pose(&self.world, self.vehs[slot].built.chassis)?;
        let f = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
        let people: Vec<Vec3> = self
            .players
            .iter()
            .filter_map(|p| p.character)
            .filter_map(|c| {
                self.world
                    .character(c)
                    .ok()
                    .map(|c| Vec3::from(c.position()))
            })
            .collect();
        let dead = self.lying_dead();
        // (not what another truck is going for)
        let theirs: Vec<Vec3> = self
            .trash
            .trucks
            .iter()
            .enumerate()
            .filter(|&(k, _)| k != n)
            .filter_map(|(_, o)| match &o.job {
                Job::Pass(x) | Job::Lower(x) | Job::Back(x) | Job::Cycle(Some(x)) => Some(x.at),
                _ => None,
            })
            .collect();
        let mut best: Option<(f32, BodyId, Vec3, Vec3)> = None;
        for (b, _) in &dead {
            if t.left.iter().any(|(l, _)| l == b) {
                continue;
            }
            if theirs
                .iter()
                .any(|x| x.distance(self.body_at(*b)) < WITH + 2.0)
            {
                continue;
            }
            let at = self.body_at(*b);
            let floor = self.floor_at(at.x, at.z, at.y + 0.5);
            if at.y - floor > 0.6
                || self.trash.roads.on_road(at).is_none()
                || people
                    .iter()
                    .any(|p| p.with_y(0.0).distance(at.with_y(0.0)) < NOT_NEAR)
                || self.in_any_truck(at)
            {
                continue;
            }
            // on its line ahead: within its lane's reach of a straight stretch of it, ahead
            let rel = (at - pos).with_y(0.0);
            let ahead = rel.dot(f);
            if !(SEEK_LEAST..=SEEK).contains(&ahead) {
                continue;
            }
            let mut on = None;
            for w in path.windows(2) {
                let ab = (w[1] - w[0]).with_y(0.0);
                let len = ab.length();
                if len < 1.0 {
                    continue;
                }
                let u = ab / len;
                let s = (at - w[0]).with_y(0.0).dot(u);
                let across = (at - w[0]).with_y(0.0).dot(autodrive::right_of(u));
                // (a stretch of street: lies along it, and the truck goes its way)
                if s > -2.0 && s < len + 2.0 && across.abs() < city::STREET / 2.0 && u.dot(f) > 0.9
                {
                    on = Some(u);
                    break;
                }
            }
            let Some(way) = on else {
                continue;
            };
            if best.is_none_or(|(d, ..)| ahead < d) {
                best = Some((ahead, *b, at, way));
            }
        }
        let (_, body, at, way) = best?;
        let with: Vec<BodyId> = dead
            .iter()
            .map(|(b, _)| *b)
            .filter(|&b| b != body && self.body_at(b).distance(at) < WITH)
            .collect();
        Some(Target {
            body,
            at,
            way,
            with,
            since: self.tick,
            tries: 1,
        })
    }

    /// Whether the target has moved off from where it lay (someone took it, it was blown away).
    fn trash_lost(&self, t: &Target) -> bool {
        self.body_at(t.body).with_y(0.0).distance(t.at.with_y(0.0)) > 2.0
            || !self.lying_dead().iter().any(|(b, _)| *b == t.body)
    }

    /// Truck `n` gives up on `t` for a while, and patrols on.
    fn trash_give_up(&mut self, n: usize, t: &Target) {
        let tick = self.tick;
        let leave = (LEAVE / DT) as u64;
        let tr = &mut self.trash.trucks[n];
        tr.left.retain(|(_, at)| tick < at + leave);
        tr.left.push((t.body, tick));
        tr.job = Job::Patrol;
        tr.driver.set(Goal::Patrol);
        tr.driver.replan();
        if tr.arm == Arm::Down {
            self.trash_arm(n, false);
        }
        println!(
            "play: a trash truck gave up on the dead at ({:.1}, {:.1})",
            t.at.x, t.at.z
        );
    }

    /// The dead inside a truck's body or hopper timed; past `KEEP` s, faded in place with their
    /// blood; a zombie moving in there that long, crushed.
    fn trash_inside(&mut self) {
        let step = 30.0 * DT;
        let keep = KEEP;
        let mut was = std::mem::take(&mut self.trash.inside);
        let mut now: Vec<(BodyId, f32)> = Vec::new();
        let mut due: Vec<BodyId> = Vec::new();
        for (b, _) in self.lying_dead() {
            if self.in_any_truck(self.body_at(b)) {
                let t = was.iter().find(|(x, _)| *x == b).map_or(0.0, |w| w.1) + step;
                if t >= keep {
                    due.push(b);
                } else {
                    now.push((b, t));
                }
            }
        }
        // (the living crushed: dead, and gone as the dead go)
        for z in 0..self.zombies.len() {
            if self.zombies[z].brain.is_none() {
                continue;
            }
            let b = self.zombies[z].body.parts[h::PELVIS];
            if self.in_any_truck(self.body_at(b)) {
                let t = was.iter().find(|(x, _)| *x == b).map_or(0.0, |w| w.1) + step;
                if t >= keep {
                    self.zombies[z].brain = None;
                    if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[z].body.id) {
                        r.stop_motors();
                    }
                    self.trash.crushed += 1;
                    println!("play: a zombie crushed in a trash truck");
                } else {
                    now.push((b, t));
                }
            }
        }
        was.clear();
        self.trash.inside = now;
        for b in due {
            let body = if let Some(i) = self.pieces.iter().position(|x| ref_part(x) == b) {
                Some(self.pieces.remove(i))
            } else if let Some(i) = self.corpses.iter().position(|x| ref_part(x) == b) {
                Some(self.corpses.remove(i))
            } else if let Some(i) = self
                .zombies
                .iter()
                .position(|z| z.brain.is_none() && ref_part(&z.body) == b)
            {
                Some(self.zombies.remove(i).body)
            } else {
                None
            };
            if let Some(body) = body {
                self.trash.removed += 1;
                self.fade_body_where(body, false);
            }
        }
    }
}

/// The scoop's motor's torque and speed as its file gives them (N·m, degrees a second).
fn scoop_torque() -> f32 {
    30000.0
}
fn scoop_speed() -> f32 {
    45.0
}

/// What the trash truck is drawn with that its physics does not have: tail lamps low on the
/// hopper's sides, amber lamps along the cab's roof and a beacon on the body's, its stack.
pub(crate) fn dress(model: &str, part: &str, centre: Vec3, veh: usize) -> Option<Vec<Vis>> {
    if model != MODEL {
        return None;
    }
    let boxed = |at: [f32; 3], size: [f32; 3], colour: Value| Vis {
        kind: "box",
        dims: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0],
        at: Vec3::from(at) - centre,
        rot: Quat::IDENTITY,
        colour,
    };
    let lamp = |kind: &str| json!({"lamp": kind, "veh": veh});
    Some(match part {
        "hopper_l" => vec![boxed([1.215, 0.35, -4.2], [0.02, 0.2, 0.2], lamp("tail"))],
        "hopper_r" => vec![boxed([-1.215, 0.35, -4.2], [0.02, 0.2, 0.2], lamp("tail"))],
        "cab_back" => vec![Vis {
            kind: "cyl",
            dims: [0.75, 0.065, 0.0],
            at: Vec3::new(-0.92, 1.3, -0.06) - centre,
            rot: Quat::IDENTITY,
            colour: json!({"p": 9}),
        }],
        "roof" => (0..5)
            .map(|i| {
                let x = -0.5 + 0.25 * i as f32;
                boxed(
                    [x, 1.705, 1.4],
                    [0.09, 0.04, 0.05],
                    json!({"hex": "#e8a030"}),
                )
            })
            .collect(),
        "body_roof" => vec![boxed(
            [0.0, 2.36, -0.6],
            [0.22, 0.1, 0.22],
            json!({"hex": "#f0a020"}),
        )],
        _ => return None,
    })
}

impl Game {
    /// For pictures, `PLAY_TRASH_DEMO=x,z,heading,secs[,again]` (seconds by the server's clock,
    /// `again` 0 for one round): at `secs` the first trash truck is set down at (x, z) facing
    /// `heading` (degrees) on patrol, the vehicles in the 90 m of street ahead of it are taken away,
    /// and 45 m on in its lane a zombie is dropped dead, and another beside it comes apart (the
    /// pickup test's scene); every `again` s the same, so a page that joins late sees a whole round.
    pub(crate) fn trash_demo(&mut self) {
        static DEMO: std::sync::OnceLock<Option<[f32; 5]>> = std::sync::OnceLock::new();
        let Some([x, z, heading, secs, again]) = *DEMO.get_or_init(|| {
            let v = std::env::var("PLAY_TRASH_DEMO").ok()?;
            let f: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            match f[..] {
                [x, z, h, s] => Some([x, z, h, s, 0.0]),
                [x, z, h, s, a] => Some([x, z, h, s, a]),
                _ => {
                    eprintln!("play: PLAY_TRASH_DEMO is x,z,heading,secs[,again], not {v:?}");
                    None
                }
            }
        }) else {
            return;
        };
        if self.trash.trucks.is_empty() {
            return;
        }
        // (a second in, one lies dead on the depot's pad off the roads: a page that joins a world
        // with no zombie in it yet draws none it meets later, D-130's addition)
        if self.tick == 60 {
            let [dx, dz] = DEPOT;
            let feet = Vec3::new(dx + 12.0, self.floor_at(dx + 12.0, dz + 8.0, 2.0), dz + 8.0);
            if self.spawn_zombie_of(0, feet, 0.0).is_ok() {
                let z = self.zombies.len() - 1;
                if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[z].body.id) {
                    r.stop_motors();
                }
                self.zombies[z].brain = None;
                self.zombies[z].settle = 0;
            }
        }
        let ticks = |s: f32| (s / DT).round() as u64;
        let due = match ticks(again) {
            0 => self.tick == ticks(secs),
            every => self.tick >= ticks(secs) && (self.tick - ticks(secs)) % every == 0,
        };
        if !due {
            return;
        }
        let at = Vec3::new(x, 0.0, z);
        let way = Quat::from_rotation_y(heading.to_radians()) * Vec3::Z;
        let keep = self.trash.trucks[0].slot;
        for k in 0..self.vehs.len() {
            if Some(k) == keep {
                continue;
            }
            if let Some((p, _)) = pose(&self.world, self.vehs[k].built.chassis) {
                let rel = (p - at).with_y(0.0);
                let along = rel.dot(way);
                if along > -15.0 && along < 90.0 && rel.dot(autodrive::right_of(way)).abs() < 11.0 {
                    self.despawn_vehicle(k);
                }
            }
        }
        if let Err(e) = self.place_truck(0, at, heading) {
            eprintln!("play: PLAY_TRASH_DEMO: {e}");
            return;
        }
        let dead = at + way * 45.0;
        for (i, off) in [Vec3::ZERO, Vec3::new(0.6, 0.0, 0.5)]
            .into_iter()
            .enumerate()
        {
            let feet = dead + off;
            let feet = feet.with_y(self.floor_at(feet.x, feet.z, 2.0));
            if let Err(e) = self.spawn_zombie_of(0, feet, 0.3 + i as f32) {
                eprintln!("play: PLAY_TRASH_DEMO: {e}");
                return;
            }
            let z = self.zombies.len() - 1;
            if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[z].body.id) {
                r.stop_motors();
            }
            self.zombies[z].brain = None;
            self.zombies[z].settle = 0;
            if i == 1 {
                let _ = self.gib_zombie(z, Vec3::new(0.3, 0.0, 0.2), None);
            }
        }
        println!(
            "play: PLAY_TRASH_DEMO: a trash truck at ({x:.0}, {z:.0}), the dead at ({:.1}, {:.1})",
            dead.x, dead.z
        );
    }
}
