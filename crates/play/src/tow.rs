//! The tow truck (D-147; the owner, 2026-11-10: "an automated towtruck to take broken abandoned
//! cars away maybe it just goes around looking cars (except the racetrack clearing should be
//! instant)"). Its body is `vehicles/tow.toml`; its driver is `autodrive.rs`'s whole-town driver
//! on the whole town's roads (D-148: `Roads::whole`, `Driver::whole`), as the cabs' is.
//!
//! - **Until it is needed** (D-168; the owner: "tire trucks and trash trucks should sleep until
//!   needed"): with no car to take it stands at its place in the yard, its engine off, its hand
//!   brake on, its robot at its wheel, asleep in Jolt as every parked vehicle (`sleep`), looking
//!   once a second (`tow_seek`). With one to take it leaves by the west gate; a car dropped and
//!   none left, it goes out by the west gate, past it, and backs in through it to its place
//!   (`tow_home`, `tow_back_in`, `tow_wait`). `Tow::roam` is the patrol it had before, for a
//!   comparison.
//! - **Looking.** Out in the streets (`autodrive::Goal::Patrol`, until its next look) and at home, every
//!   `LOOK_EVERY` s it looks over the vehicles for one to take: **broken** (`Game::wrecked`, the
//!   tidying's rule) and left so `WRECK_WAIT` s with nobody within `WRECK_CLEAR` m, or
//!   **abandoned**: a car that still runs, moved from where the world first had it, standing in a
//!   street with nobody within `NEAR` m for the world's `abandoned_after` minutes. Parked cars
//!   where the town, the lot or a home put them are left alone. It takes the nearest it can line
//!   up with (along the street, not across it); one across a street, off the streets, or given up
//!   on is left to the tidying's half hour (D-130), which stays as the backstop for those alone.
//! - **Hooking.** It drives to the car's street by road, coming along it the way the car faces
//!   (the whole-town driver's kerb stop, `Goal::Stop`, in its lane `ENTRY` m short of it), passes
//!   it on the side toward the street's middle, pulls in
//!   onto its line beyond it and backs up straight until its wheel-lift's crossbar is under the
//!   car's nose, just short of its wheels; there the crossbar takes hold of the car (a ball
//!   joint at the crossbar, the wheel grids' grip, rated `HOOK_HOLDS`) and its motor lifts that end
//!   off the road. The car rolls behind on its other wheels, its hand brake off, out of gear
//!   (an electric, which has no neutral, D-167, with its motor let go of its wheels for as long
//!   as it hangs on the lift: `Game::tow_hooked`, read by `drive_electric`).
//! - **Towing** to the junk yard (`junk.rs`): by road to the street before its east gate (a kerb
//!   stop coming east or west, whichever is shorter, its corners laid out for a long rig,
//!   `autodrive::widen`), through the gate (the gates open for it), west along the lane to the
//!   drop, where it lowers the car and lets go, and out by the west gate. The crane takes it from
//!   there. It never backs out of a blocked street (`Driver::back_out` off): it waits longer for a
//!   way past, then turns round where it stands.
//! - **A player at the wheel** drives it as any truck; L lowers the wheel-lift, and L again lifts
//!   it, taking hold of a car whose end is over the crossbar; L with a car on it sets it down and
//!   lets go. Out again, its driver takes over from where it stands, the car on it still on it.
//! - **Wrecked**, or stuck `STUCK` s, with nobody near, a fresh one stands at its home in the yard
//!   `AGAIN` s on (as the trash trucks', D-143).
//! - **How many**: the world's `tow_trucks` (0 to 2, 1 by default). A test's game makes none
//!   unless it sets `tow.on`.

use super::*;
use crate::autodrive::{Driver, Goal, Roads};
use oxijolt::{ConstraintId, PointConstraint, PointConstraintSettings};

pub(crate) const MODEL: &str = "tow";
/// A wrecker's red.
pub(crate) const PAINT: &str = "#b3261e";
/// The wheel-lift's arm (its hinge has the motor) and its crossbar.
pub(crate) const LIFT: &str = "lift_arm";
pub(crate) const CROSSBAR: &str = "crossbar";
/// The lift's angle carrying a car (degrees).
pub(crate) const LIFT_UP: f32 = 12.0;
/// The crossbar's middle behind the truck's rear axle (m, the lift down), and how far the hook's
/// place on a car is from the middle between its axles (its axle's half wheelbase and this).
const CROSS_BEHIND_AXLE: f32 = 3.45;
const HOOK_PAST_AXLE: f32 = 0.4;
/// What the crossbar's hold carries before it lets go (N, averaged over `HOLD_TICKS`).
pub(crate) const HOOK_HOLDS: f32 = 90_000.0;
const HOLD_TICKS: usize = 6;
/// Its speeds (m/s): looking (in town, and on the highway), and towing (at 30 km/h with a pickup on
/// its lift it ran on past the corner it was to turn at: the car's own brakes are off, and the
/// truck's alone slow the rig); its corner speeds as the driver's (degrees, m/s), looking and
/// towing.
pub(crate) const CRUISE: f32 = 36.0 / 3.6;
const TOP: f32 = 60.0 / 3.6;
pub(crate) const TOWING: f32 = 20.0 / 3.6;
const TOWING_TOP: f32 = 40.0 / 3.6;
const CORNER: [(f32, f32); 2] = [(35.0, 3.0), (12.0, 6.0)];
const TOW_CORNER: [(f32, f32); 2] = [(35.0, 2.5), (12.0, 4.5)];
/// How far short of what stays it stops, and how far past it its way past must be clear (m): the
/// plain driver's 6 m (D-143) and 14 m.
const GAP: f32 = 6.0;
const PASS_FAR: f32 = 14.0;
/// Right of a street's middle (m): the cabs' keep, clear of the cars parked at the kerbs (D-148).
const KEEP_RIGHT: f32 = 3.0;
/// Its right turns swung over the new street's middle going to a car and towing (`autodrive::
/// widen`: this far left of the lane, this far into the new street, m).
const WIDE: (f32, f32) = (2.0, 9.0);
/// Going to a car, it stops in its lane this far short of the car's middle (m), then passes it;
/// less than this into the car's street, the stop is on the street before, straight on.
const ENTRY: f32 = 18.0;
const START_ROOM: f32 = 10.0;
/// Stopped right against what stays this long (s), within this (m), it backs off this far (m)
/// first, as the cabs do (D-148): not with a car on its lift.
const BACK_OFF: f32 = 4.0;
const BACK_NEAR: f32 = 2.0;
const BACK_BY: f32 = 6.0;
/// Wanting to go and not going this long (s) with nothing seen in its way (its nose against a
/// corner's post it turned too tight for), it backs off as far (m; with a car on its lift, this).
const UNSTICK: f32 = 3.0;
/// Looking round the streets, held this long (s) behind what stays with no way past, it leaves that
/// street alone this long (s) and goes round another way.
const PATROL_HELD: f32 = 15.0;
const PATROL_AVOID: f32 = 120.0;
/// Backing off this many times within this long (s), it goes round another way.
const BACKED_MOST: usize = 4;
const BACKED_FOR: f32 = 60.0;
const UNSTICK_TOWING: f32 = 3.0;
/// How often it looks (s); how long a wreck lies before it takes it, with nobody within how far
/// (m); the abandoned's nobody within how far (m), and moved how far from where it first stood
/// (m) to be anyone's.
const LOOK_EVERY: f32 = 2.0;
const WRECK_WAIT: f32 = 30.0;
const WRECK_CLEAR: f32 = 10.0;
const NEAR: f32 = 30.0;
const MOVED: f32 = 5.0;
/// Along the street within this (the cosine of the car's axis on the street's way).
const ALONG: f32 = 0.8;
/// Its pass beside the car (m from the car's line), how far past it it stops (m, its rear axle
/// past where it hooks), and how near the crossbar must come to the hook's place (m, along and
/// across) to take hold.
const PASS_BY: f32 = 3.8;
const STOP_PAST: f32 = 14.0;
const HOOK_ALONG: f32 = 0.45;
const HOOK_ACROSS: f32 = 0.6;
/// Pressed home short of the hook's place: within this much more (m), the car going back with the
/// crossbar faster than this (m/s) (D-202's addition).
const PRESSED: f32 = 0.3;
const PRESSED_GOING: f32 = 0.2;
/// A wrecked or stuck one is replaced at home this long after (s); stuck means this long (s); a
/// job taking longer than this (s) is given up.
pub(crate) const AGAIN: f32 = 60.0;
pub(crate) const STUCK: f32 = 40.0;
const JOB_MOST: f32 = 240.0;
/// Where it stops coming along the street to the yard's east gate (its middle, in its lane),
/// before it turns in: coming east short of the gate, coming west past it (whichever way is the
/// shorter: one way only, a pickup facing away from the yard was towed round by the highway).
const GATE_STREET: [f32; 2] = [236.0, 126.0];
const GATE_STREET_WEST: [f32; 2] = [266.0, 120.0];
/// Coming home with nothing to tow (D-168): where it stops in the street, going west past the
/// yard's west gate, to back in through it (its middle, in its lane); backing in longer than this
/// (s), or held this long (s), it gives the try up; and how long a truck that could not get home
/// looks round the streets before it tries again (s).
const HOME_STREET: [f32; 2] = [163.0, 120.0];
const BACK_IN_MOST: f32 = 90.0;
const BACK_IN_HELD: f32 = 12.0;
const HOME_AGAIN: f32 = 120.0;
/// At home: within this (m) of its place and this (the cosine) of its heading.
const HOME_NEAR: f32 = 3.0;
const HOME_FACING: f32 = 0.94;

/// The vehicles it never takes (the stretch limo's halves among them, D-155: welded, too long for
/// its lift).
const NOT_TOWED: [&str; 16] = [
    "gunship",
    "bus",
    "semi",
    "trailer",
    "dump",
    "heli",
    "monster",
    "dozer",
    "roller",
    "trash",
    "loader",
    "tow",
    "motorbike",
    "ebike",
    "limo",
    "limo_rear",
];

/// How it lines up with a car: the way it goes along the street as it passes (`w`), the hook's
/// place under the car's near end, where its rear axle stops past it, and the car's slot.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Approach {
    pub(crate) car: usize,
    pub(crate) w: Vec3,
    pub(crate) hook: Vec3,
    pub(crate) stop: Vec3,
    pub(crate) end: Vec3,
}

/// What a tow truck is doing.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Job {
    /// Round the streets, looking.
    Patrol,
    /// Driving to the car (its slot).
    Go(usize),
    /// Passing it and pulling in beyond it.
    Line(Approach),
    /// Backing up under it.
    Back(Approach),
    /// Hooked, the lift going up (since the tick).
    Lift(usize, u64),
    /// Towing it to the yard's gate.
    Tow(usize),
    /// In through the gate, along the lane to the drop.
    Enter(usize),
    /// The lift down, then letting go (since the tick).
    Lower(usize, u64),
    /// Out of the yard by its west gate (from home, or from the drop).
    Leave,
    /// Driving to its driver's goal as told (a test's, a picture's): no looking.
    Told,
    /// Nothing to tow (D-168): to the street by the yard's west gate, past it, to back in.
    Home,
    /// Backing in through the west gate to its place by the fence (since the tick).
    BackIn(u64),
    /// At its place in the yard, off, its hand brake on, until there is a car to take.
    Wait,
}

pub(crate) struct Truck {
    pub(crate) home: usize,
    pub(crate) slot: Option<usize>,
    pub(crate) driver: Driver,
    pub(crate) job: Job,
    pub(crate) since: u64,
    pub(crate) manned: bool,
    pub(crate) bad: Option<u64>,
    /// The car it is after or towing, and its hook on it.
    pub(crate) target: Option<usize>,
    pub(crate) hook: Option<(ConstraintId<PointConstraint>, usize)>,
    pulls: VecDeque<f32>,
    /// The car its lift was pressed home against, short of the hook's place (D-202's addition).
    pressed: Option<usize>,
    /// The yard's drop it is bringing its car to (an index into `junk::DROPS`).
    pub(crate) drop: Option<usize>,
    /// Where its kerb stop short of a car was set (planned once, not again as the car is nudged).
    pub(crate) heading_to: Option<Vec3>,
    /// When it last backed off (ticks): backing off again and again in one place, it goes round.
    pub(crate) backed: Vec<u64>,
    /// Cars brought in, and fresh trucks made at home.
    pub(crate) towed: u32,
    pub(crate) fresh: u32,
    /// Not trying for home before this tick (it could not get in).
    pub(crate) home_after: u64,
}

/// What the tow trucks keep.
#[derive(Default)]
pub(crate) struct Tow {
    pub(crate) on: bool,
    pub(crate) trucks: Vec<Truck>,
    pub(crate) roads: Roads,
    /// Each vehicle's first place seen, since when nobody has been near it, and since when it has
    /// been a wreck (ticks).
    pub(crate) first: Vec<Option<Vec3>>,
    pub(crate) alone: Vec<Option<u64>>,
    pub(crate) broke: Vec<Option<u64>>,
    /// Cars given up on (it could not line up with them, or a job ran too long).
    pub(crate) given_up: Vec<usize>,
    /// As before D-168 (for a comparison): with nothing to tow the trucks go round the streets
    /// looking, and never go home.
    pub(crate) roam: bool,
    /// The yard's gates it opened.
    pub(crate) opened: Vec<usize>,
    pub(crate) last_look: u64,
}

/// Whether `model` is a tow truck's.
pub(crate) fn is_tow(model: &str) -> bool {
    model == MODEL
}

impl Game {
    /// The tow trucks' setting: how many (none in a test's game that did not ask).
    pub(crate) fn tow_wanted(&self) -> usize {
        if !self.tow.on || !self.junk.made {
            return 0;
        }
        (self.settings.n(settings::K::TowTrucks) as usize).min(self.tow.trucks.len())
    }

    /// The tow trucks at their homes in the yard (the setting's), made with it.
    pub(crate) fn make_tow(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if !self.tow.on || !self.junk.made {
            return Ok(());
        }
        self.tow.roads = Roads::whole(&self.city, TOP);
        // (its rear axle, which follows the driver's line, this far behind its middle)
        let stop_short = vehicle::load(&self.root.join(vehicle::model_path(MODEL)))
            .map_or(2.0, |f| f.wheels.wheelbase / 2.0 - f.wheels.offset);
        let homes: Vec<usize> = (0..self.city.homes.len())
            .filter(|&i| self.city.homes[i].kind == city::HomeKind::Tow)
            .collect();
        for (n, &i) in homes.iter().enumerate() {
            let mut driver =
                Driver::whole(Goal::Halt, CRUISE, TOP, KEEP_RIGHT, CORNER, 31 + n as u32);
            driver.back = 1.5;
            driver.stop_short = stop_short;
            driver.gap = Some(GAP);
            driver.pass_far = Some(PASS_FAR);
            // (over the dead lying in the road, as the cabs drive (D-148's addition): it has no
            // business with them, and stopped for one by the court house it turned round into the
            // limo at the kerb)
            driver.through_dead = true;
            self.tow.trucks.push(Truck {
                home: i,
                slot: None,
                driver,
                job: Job::Leave,
                since: 0,
                manned: false,
                bad: None,
                target: None,
                hook: None,
                pulls: VecDeque::new(),
                pressed: None,
                drop: None,
                heading_to: None,
                backed: Vec::new(),
                towed: 0,
                fresh: 0,
                home_after: 0,
            });
        }
        for n in 0..self.tow_wanted() {
            self.make_tow_truck(n)?;
        }
        Ok(())
    }

    /// Truck `n` made at its home (in its slot if it had one), running, in first, setting out.
    pub(crate) fn make_tow_truck(&mut self, n: usize) -> Result<(), Box<dyn std::error::Error>> {
        self.unhook(n);
        let h = self.city.homes[self.tow.trucks[n].home].clone();
        let slot = self.tow.trucks[n].slot.unwrap_or(self.vehs.len());
        if slot < self.vehs.len() && self.standing(slot) {
            self.despawn_vehicle(slot);
        }
        let slot = self.lot_vehicle(&h.bay(), slot)?;
        self.tow_ready(n, slot);
        if self.tow.roam {
            self.tow.trucks[n].job = Job::Leave;
            self.leave_yard(n, slot);
        } else {
            // (at home until there is a car to take, D-168)
            self.tow_wait(n, slot);
        }
        // (for pictures, `PLAY_TOW_HOLD=1`: it waits at home)
        if std::env::var_os("PLAY_TOW_HOLD").is_some() {
            self.tow.trucks[n].job = Job::Told;
            self.tow.trucks[n].driver.set(Goal::Halt);
        }
        println!(
            "play: a tow truck at its home in the junk yard at ({:.0}, {:.0}), slot {slot}",
            h.at[0], h.at[2]
        );
        Ok(())
    }

    /// Truck `n` set down at `at` facing `heading` (for a scene or a test): its slot.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn place_tow(
        &mut self,
        n: usize,
        at: Vec3,
        heading: f32,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        self.unhook(n);
        let slot = self.tow.trucks[n].slot.unwrap_or(self.vehs.len());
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
        self.tow_ready(n, slot);
        Ok(slot)
    }

    fn tow_ready(&mut self, n: usize, slot: usize) {
        // (a robot at its wheel, D-154)
        self.give_robot(slot);
        let v = &mut self.vehs[slot];
        v.ign.run = ignition::Run::On;
        v.ign.parked = false;
        self.set_gear(slot, 1);
        self.rouse(slot);
        let tick = self.tick;
        let t = &mut self.tow.trucks[n];
        t.slot = Some(slot);
        t.job = Job::Patrol;
        t.since = tick;
        t.bad = None;
        t.manned = false;
        t.target = None;
        t.heading_to = None;
        t.driver.set(Goal::Patrol);
        t.driver.replan();
        self.tow_pace(n, false);
        if let Some(a) = self.vehs[slot].built.powered(LIFT) {
            a.aim(0.0);
        }
    }

    /// Truck `n` sent out of the yard by its west gate onto the street west.
    fn leave_yard(&mut self, n: usize, slot: usize) {
        let Some((p, _)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        let mut pts = vec![p.with_y(0.0)];
        if p.x < junk::GATE_OUT - 3.0 {
            // (from home along the west fence)
            pts.push(Vec3::new(174.8, 0.0, 150.0));
            pts.push(Vec3::new(176.0, 0.0, 143.0));
        } else {
            pts.push(Vec3::new(186.0, 0.0, junk::LANE));
        }
        pts.extend([
            Vec3::new(junk::GATE_OUT, 0.0, 139.0),
            Vec3::new(junk::GATE_OUT, 0.0, 131.0),
            Vec3::new(174.0, 0.0, 121.0),
            // (ending short of the junction with the east street, so its way on may turn there:
            // past it, a car to the south-east was a loop round the whole town away)
            Vec3::new(160.0, 0.0, 120.0),
            Vec3::new(142.0, 0.0, 120.0),
        ]);
        let tick = self.tick;
        let leaves = self.yard_gate_leaves();
        let t = &mut self.tow.trucks[n];
        t.job = Job::Leave;
        t.since = tick;
        t.driver.ignore = leaves;
        t.driver.cruise = CRUISE * 0.6;
        t.driver.set(Goal::Follow {
            points: pts,
            reverse: false,
        });
    }

    /// Each tick: the setting's trucks made or let go, each truck's job and its driver's inputs.
    pub(crate) fn tow_tick(&mut self) {
        if !self.tow.on || self.tow.trucks.is_empty() {
            return;
        }
        if self.tick % 60 == 0 {
            self.tow_count();
        }
        self.tow_trace();
        if (self.tick - self.tow.last_look) as f32 * DT >= LOOK_EVERY {
            self.tow.last_look = self.tick;
            self.tow_clocks();
        }
        for n in 0..self.tow.trucks.len() {
            let Some(slot) = self.tow.trucks[n].slot else {
                continue;
            };
            if !self.standing(slot) || !is_tow(self.vehs[slot].model) {
                self.unhook(n);
                self.tow_gone(n);
                continue;
            }
            // (taken over by a robot in termination, D-191: driven by `police.rs` meanwhile)
            if self.police.hijacked(slot) {
                continue;
            }
            self.hook_judged(n);
            // the towed car, rolling free behind
            if let Some((_, car)) = self.tow.trucks[n].hook
                && car < self.vehs.len()
                && self.vehs[car].driver.is_none()
            {
                self.vehs[car].ign.parked = false;
                // (an electric has no neutral, D-167: on the lift its motor lets go of its
                // wheels instead, `drive_electric`'s `free`)
                if self.vehs[car].gear != 0 && !self.vehs[car].file.engine.electric {
                    self.set_gear(car, 0);
                }
                self.auto.insert(car, Input::default());
            }
            if self.wrecked(slot) || self.vehs[slot].burning {
                self.tow_bad(n, slot);
                continue;
            }
            if self.vehs[slot].driver.is_some() {
                let t = &mut self.tow.trucks[n];
                t.manned = true;
                t.bad = None;
                continue;
            }
            if self.tow.trucks[n].manned {
                // handed back: on from where it stands
                self.tow.trucks[n].manned = false;
                self.vehs[slot].ign.parked = false;
                let p = self.body_at(self.vehs[slot].built.chassis);
                match self.tow.trucks[n].hook {
                    Some((_, car)) => {
                        self.tow.trucks[n].target = Some(car);
                        self.tow_to_yard(n, car);
                    }
                    None if junk::in_yard(p, 0.0) => self.leave_yard(n, slot),
                    None => self.tow_patrol(n),
                }
            }
            self.tow_job(n, slot);
            if self.tow.trucks[n].driver.stuck > STUCK {
                self.tow_bad(n, slot);
            } else {
                self.tow.trucks[n].bad = None;
            }
        }
    }

    /// For finding where the trucks are held (`PLAY_TOW_TRACE=1`): every 10 s each truck's place,
    /// job, how long it has been held, and what holds it (a vehicle's model and slot).
    fn tow_trace(&self) {
        if self.tick % 600 != 0 || std::env::var_os("PLAY_TOW_TRACE").is_none() {
            return;
        }
        for (n, t) in self.tow.trucks.iter().enumerate() {
            let Some(slot) = t.slot else { continue };
            let p = self.body_at(self.vehs[slot].built.chassis);
            let what = t.driver.ahead.map(|a| {
                let veh = (0..self.vehs.len()).find(|&s| {
                    s != slot
                        && pose(&self.world, self.vehs[s].built.chassis)
                            .is_some_and(|(q, _)| q.with_y(0.0).distance(a.at.with_y(0.0)) < 3.0)
                });
                format!(
                    "{:?} {:.1} m at ({:.0}, {:.0}){}",
                    a.what,
                    a.dist,
                    a.at.x,
                    a.at.z,
                    veh.map_or(String::new(), |s| format!(
                        " the {} (slot {s})",
                        self.vehs[s].model
                    ))
                )
            });
            let job = format!("{:?}", t.job);
            println!(
                "play: tow truck {n} at ({:.0}, {:.0}) {} held {:.0} s, stuck {:.0} s{}",
                p.x,
                p.z,
                &job[..job.len().min(12)],
                t.driver.blocked(),
                t.driver.stuck,
                what.map_or(String::new(), |w| format!(", ahead: {w}"))
            );
        }
    }

    /// Back to looking round the streets.
    fn tow_patrol(&mut self, n: usize) {
        let tick = self.tick;
        let t = &mut self.tow.trucks[n];
        t.job = Job::Patrol;
        t.since = tick;
        t.target = None;
        t.heading_to = None;
        t.pressed = None;
        t.driver.ignore.clear();
        t.driver.set(Goal::Patrol);
        t.driver.replan();
        self.tow_pace(n, false);
    }

    /// Truck `n`'s driver's pace: looking, or towing (slower, its corners wide and slower, never
    /// backing out of a blocked street).
    fn tow_pace(&mut self, n: usize, towing: bool) {
        let d = &mut self.tow.trucks[n].driver;
        d.back = 1.5;
        // (never backing out of a blocked street, towing or not: from a junction it turned round
        // where it stood, and a truck this long turned round off the road into a block; it waits
        // longer for a way past instead)
        d.back_out = false;
        if towing {
            (d.cruise, d.top, d.corner) = (TOWING, TOWING_TOP, TOW_CORNER);
            d.wide = Some(WIDE);
        } else {
            (d.cruise, d.top, d.corner) = (CRUISE, TOP, CORNER);
            d.wide = None;
        }
    }

    /// The hook's pull judged: past its rating it lets go.
    fn hook_judged(&mut self, n: usize) {
        let Some((j, _)) = self.tow.trucks[n].hook else {
            return;
        };
        let pull = self
            .world
            .constraint(j)
            .map_or(0.0, |c| Vec3::from(c.total_lambda_position()).length() / DT);
        let t = &mut self.tow.trucks[n];
        t.pulls.push_back(pull);
        if t.pulls.len() > HOLD_TICKS {
            t.pulls.pop_front();
        }
        let mean = t.pulls.iter().sum::<f32>() / t.pulls.len() as f32;
        if t.pulls.len() == HOLD_TICKS && mean > HOOK_HOLDS {
            println!(
                "play: a tow truck's wheel-lift let go its car ({:.0} kN)",
                mean / 1000.0
            );
            self.unhook(n);
        }
    }

    /// Truck `n` lets go of what it holds (its car left parked, braked).
    pub(crate) fn unhook(&mut self, n: usize) {
        let Some(t) = self.tow.trucks.get_mut(n) else {
            return;
        };
        if let Some((j, car)) = t.hook.take() {
            let _ = self.world.remove_constraint(j);
            t.pulls.clear();
            if car < self.vehs.len() && self.standing(car) && self.vehs[car].driver.is_none() {
                let v = &mut self.vehs[car];
                v.ign.parked = true;
                v.built.set_input(
                    &mut self.world,
                    DriverInput {
                        hand_brake: 1.0,
                        ..DriverInput::default()
                    },
                );
                self.wake_vehicle(car);
            }
        }
    }

    /// Whether vehicle `s` hangs on a tow truck's lift.
    pub(crate) fn tow_hooked(&self, s: usize) -> bool {
        self.tow
            .trucks
            .iter()
            .any(|t| t.hook.is_some_and(|(_, c)| c == s))
    }

    /// The crossbar's middle on truck `slot` (its top), its way along the truck, if it hangs.
    fn crossbar(&self, slot: usize) -> Option<(Vec3, Quat, BodyId)> {
        let p = self.vehs[slot]
            .built
            .panels
            .iter()
            .find(|p| p.id == CROSSBAR && p.weld.is_some())?;
        let (at, r) = pose(&self.world, p.body)?;
        Some((at + r * Vec3::Y * 0.05, r, p.body))
    }

    /// Truck `n` takes hold of car `car` at its crossbar, and lifts.
    pub(crate) fn hook_on(&mut self, n: usize, slot: usize, car: usize) -> bool {
        let Some((at, _, bar)) = self.crossbar(slot) else {
            return false;
        };
        let chassis = self.vehs[car].built.chassis;
        let Ok(j) =
            self.world
                .create_constraint(bar, chassis, &PointConstraintSettings::new(v3(at)))
        else {
            return false;
        };
        self.tow.trucks[n].hook = Some((j, car));
        self.tow.trucks[n].pulls.clear();
        self.tow.trucks[n].pressed = None;
        if let Some(a) = self.vehs[slot].built.powered(LIFT) {
            a.aim(LIFT_UP.to_radians());
        }
        self.wake_vehicle(slot);
        self.wake_vehicle(car);
        // (the car rolls free behind: its hand brake off, out of gear; an electric, which has
        // no neutral, its motor let go of its wheels while it hangs here, D-167)
        self.vehs[car].ign.parked = false;
        if !self.vehs[car].file.engine.electric {
            self.set_gear(car, 0);
        }
        self.rouse(car);
        self.event("knock", at, json!({"m": "metal"}));
        println!(
            "play: a tow truck hooked a {} (slot {car}) at ({:.0}, {:.0})",
            self.vehs[car].model, at.x, at.z
        );
        true
    }

    /// The car whose underside is over truck `slot`'s crossbar, near an end, if any: its slot.
    fn car_over_crossbar(&self, slot: usize) -> Option<usize> {
        let (bar, r, _) = self.crossbar(slot)?;
        let back = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
        (0..self.vehs.len())
            .filter(|&s| s != slot && self.standing(s) && self.towable(s))
            .find(|&s| {
                let Some((p, cr)) = pose(&self.world, self.vehs[s].built.chassis) else {
                    return false;
                };
                let u = (cr * Vec3::Z).with_y(0.0).normalize_or_zero();
                let hook = self.hook_place(s, p, u, (p - bar).dot(u) < 0.0);
                let d = (bar - hook).with_y(0.0);
                d.dot(back).abs() < HOOK_ALONG + 0.3 && d.length() < 1.0
            })
    }

    /// The hook's place under car `s` at `p` with axis `u`: under its front end or its rear.
    fn hook_place(&self, s: usize, p: Vec3, u: Vec3, front: bool) -> Vec3 {
        let w = &self.vehs[s].file.wheels;
        let along = w.wheelbase / 2.0 + HOOK_PAST_AXLE;
        let mid = w.offset;
        p.with_y(0.0) + u * (mid + if front { along } else { -along })
    }

    /// Whether vehicle `s` is one a tow truck takes at all: a car on four wheels, not a truck of
    /// the town's own.
    fn towable(&self, s: usize) -> bool {
        let v = &self.vehs[s];
        !NOT_TOWED.contains(&v.model) && v.file.wheel_count() == 4 && v.file.tracked().is_none()
    }

    /// L at the wheel of tow truck `slot` (player `k`): the lift down, or up taking hold of a car
    /// over it; with a car on it, down and let go.
    pub(crate) fn tow_key(&mut self, k: usize, slot: usize) {
        let n = self.tow.trucks.iter().position(|t| t.slot == Some(slot));
        let hooked = n.is_some_and(|n| self.tow.trucks[n].hook.is_some());
        let down = self.vehs[slot]
            .built
            .powered(LIFT)
            .and_then(|a| a.target())
            .is_some_and(|t| t < 0.02);
        let what;
        if hooked {
            if let Some(a) = self.vehs[slot].built.powered(LIFT) {
                a.aim(0.0);
            }
            if let Some(n) = n {
                self.unhook(n);
            }
            what = "set down and let go of a car";
        } else if down {
            let car = self.car_over_crossbar(slot);
            match (car, n) {
                (Some(car), Some(n)) => {
                    self.hook_on(n, slot, car);
                    what = "hooked a car";
                }
                _ => {
                    if let Some(a) = self.vehs[slot].built.powered(LIFT) {
                        a.aim(LIFT_UP.to_radians());
                    }
                    what = "raised its wheel-lift";
                }
            }
        } else {
            if let Some(a) = self.vehs[slot].built.powered(LIFT) {
                a.aim(0.0);
            }
            what = "lowered its wheel-lift";
        }
        self.wake_vehicle(slot);
        println!("play: player {} {what} (a tow truck)", self.players[k].id);
    }

    /// Every look: each vehicle's clocks (nobody near; wrecked) and its first place.
    fn tow_clocks(&mut self) {
        let n = self.vehs.len();
        let tick = self.tick;
        self.tow.first.resize(n, None);
        self.tow.alone.resize(n, None);
        self.tow.broke.resize(n, None);
        let people: Vec<Vec3> = (0..self.players.len())
            .filter_map(|k| self.player_where(k))
            .collect();
        for s in 0..n {
            if !self.standing(s) {
                self.tow.first[s] = None;
                self.tow.alone[s] = None;
                self.tow.broke[s] = None;
                continue;
            }
            let Some((p, _)) = pose(&self.world, self.vehs[s].built.chassis) else {
                continue;
            };
            if self.tow.first[s].is_none() {
                self.tow.first[s] = Some(p);
            }
            let near = people.iter().any(|q| q.distance(p) < NEAR) || self.occupied(s);
            if near {
                self.tow.alone[s] = None;
            } else if self.tow.alone[s].is_none() {
                self.tow.alone[s] = Some(tick);
            }
            if self.wrecked(s) {
                self.tow.broke[s].get_or_insert(tick);
            } else {
                self.tow.broke[s] = None;
            }
        }
    }

    /// Where player `k` is (on foot or in a vehicle), none dead.
    fn player_where(&self, k: usize) -> Option<Vec3> {
        let p = &self.players[k];
        match p.mode {
            Mode::Drive { veh } => {
                pose(&self.world, self.vehs.get(veh)?.built.chassis).map(|q| q.0)
            }
            Mode::Dead { .. } => None,
            _ => p
                .character
                .and_then(|c| self.world.character(c).ok())
                .map(|c| Vec3::from(c.position())),
        }
    }

    /// Whether vehicle `s` is for a tow truck now: broken or abandoned (see the module's note),
    /// on a street, still, not in the yard, nobody's, and not given up on.
    pub(crate) fn wants_tow(&self, s: usize) -> bool {
        self.wants_tow_after(s, WRECK_WAIT)
    }

    /// `wants_tow`, a wreck counted once it has lain `wait` s (not the usual `WRECK_WAIT`: one
    /// standing in the truck's own way is taken now).
    fn wants_tow_after(&self, s: usize, wait: f32) -> bool {
        if s >= self.vehs.len() || !self.standing(s) || !self.towable(s) || self.occupied(s) {
            return false;
        }
        if self.tow.given_up.contains(&s)
            || self.junk.held.contains(&s)
            || self.junk.dropped.contains(&s)
            || self.tow_hooked(s)
            || self.gone.iter().any(|g| g.slot == s)
        {
            return false;
        }
        let Some((p, _)) = pose(&self.world, self.vehs[s].built.chassis) else {
            return false;
        };
        if junk::in_yard(p, -2.0) || self.tow.roads.on_road(p).is_none() {
            return false;
        }
        let moving = self
            .world
            .body(self.vehs[s].built.chassis)
            .is_ok_and(|b| Vec3::from(b.linear_velocity()).length() > 0.5);
        if moving {
            return false;
        }
        let secs = |t: Option<u64>| t.map_or(0.0, |t| (self.tick - t) as f32 * DT);
        if self.wrecked(s) {
            let clear = (0..self.players.len())
                .filter_map(|k| self.player_where(k))
                .all(|q| q.distance(p) > WRECK_CLEAR);
            return clear && secs(self.tow.broke.get(s).copied().flatten()) >= wait;
        }
        let moved = self
            .tow
            .first
            .get(s)
            .copied()
            .flatten()
            .is_some_and(|f| f.distance(p) > MOVED);
        let after = self.settings.get(settings::K::AbandonedAfter) * 60.0;
        moved && secs(self.tow.alone.get(s).copied().flatten()) >= after
    }

    /// The car truck `n` should go for: the nearest wanted that no other truck is after and that
    /// lies along its street.
    fn tow_seek(&mut self, n: usize, slot: usize) -> Option<usize> {
        let at = self.body_at(self.vehs[slot].built.chassis);
        let taken: Vec<usize> = self
            .tow
            .trucks
            .iter()
            .enumerate()
            .filter(|(k, _)| *k != n)
            .filter_map(|(_, t)| t.target)
            .collect();
        let mut best: Option<(f32, usize)> = None;
        for s in 0..self.vehs.len() {
            if taken.contains(&s) || !self.wants_tow(s) {
                continue;
            }
            let Some((p, r)) = pose(&self.world, self.vehs[s].built.chassis) else {
                continue;
            };
            let Some((e, _, _)) = self.tow.roads.on_road(p) else {
                continue;
            };
            let [a, b] = self.tow.roads.edges[e];
            let d = (self.tow.roads.nodes[b] - self.tow.roads.nodes[a])
                .with_y(0.0)
                .normalize_or_zero();
            let u = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
            if u.dot(d).abs() < ALONG {
                // (across the street: left to the tidying, D-130)
                println!(
                    "play: a tow truck leaves a {} across the street at ({:.0}, {:.0})",
                    self.vehs[s].model, p.x, p.z
                );
                self.tow.given_up.push(s);
                continue;
            }
            let dist = p.distance(at);
            if best.is_none_or(|(b, _)| dist < b) {
                best = Some((dist, s));
            }
        }
        best.map(|b| b.1)
    }

    /// How a truck going along the street the way `w` lines up with car `car` (see `Approach`).
    fn approach(&self, car: usize, w: Vec3) -> Option<Approach> {
        let (cp, cr) = pose(&self.world, self.vehs[car].built.chassis)?;
        let u = (cr * Vec3::Z).with_y(0.0).normalize_or_zero();
        // (its near end beyond it: the end facing the way it goes)
        let front = u.dot(w) > 0.0;
        let hook = self.hook_place(car, cp, u, front);
        let end = hook + w * CROSS_BEHIND_AXLE;
        let stop = end + w * STOP_PAST;
        Some(Approach {
            car,
            w,
            hook,
            stop,
            end,
        })
    }

    /// The street car `car` stands on: its edge's way (unit, first node to second), its two
    /// nodes' places, and how far right of its middle the car stands.
    fn car_street(&self, car: usize) -> Option<(Vec3, [Vec3; 2], f32)> {
        let cp = self.body_at(self.vehs[car].built.chassis);
        let (e, _, across) = self.tow.roads.on_road(cp)?;
        let [a, b] = self.tow.roads.edges[e];
        let (na, nb) = (self.tow.roads.nodes[a], self.tow.roads.nodes[b]);
        Some(((nb - na).with_y(0.0).normalize_or_zero(), [na, nb], across))
    }

    /// Truck `n` sets off along car `car`'s line from where it is: past it on the side toward the
    /// street's middle, onto its line beyond it.
    fn tow_line(&mut self, n: usize, car: usize, pos: Vec3, f: Vec3, w: Vec3) -> bool {
        let Some(a) = self.approach(car, w) else {
            return false;
        };
        let Some((d, _, across)) = self.car_street(car) else {
            return false;
        };
        let cp = self.body_at(self.vehs[car].built.chassis);
        let side = autodrive::right_of(w);
        let c_w = across * w.dot(d).signum();
        let q = if c_w > 0.0 { -PASS_BY } else { PASS_BY };
        let line = cp.with_y(0.0);
        let mut pts = vec![pos.with_y(0.0) + f * (-2.0)];
        if (line - pos).with_y(0.0).dot(w) > 14.0 {
            pts.push(line - w * 12.0 + side * q);
        }
        // (back onto its line well before it stops: pulled in within 7 m, from right behind a car it
        // stopped 1.2 m off the car's line and backed past its nose)
        pts.extend([line + side * q, line + w * 10.0 + side * (q * 0.3), a.stop]);
        let mut ignore = vec![self.vehs[car].built.chassis];
        ignore.extend(self.vehs[car].built.panels.iter().map(|p| p.body));
        let t = &mut self.tow.trucks[n];
        t.driver.ignore = ignore;
        t.driver.cruise = CRUISE * 0.5;
        t.driver.wide = None;
        t.driver.set(Goal::Follow {
            points: pts,
            reverse: false,
        });
        t.job = Job::Line(a);
        true
    }

    /// Truck `n`'s job each tick, and its driver's inputs.
    fn tow_job(&mut self, n: usize, slot: usize) {
        let tick = self.tick;
        let secs = (tick - self.tow.trucks[n].since) as f32 * DT;
        let Some((pos, rot)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        let f = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
        let job = self.tow.trucks[n].job.clone();
        // (a job running far too long is given up: the car left for the tidying)
        if !matches!(
            job,
            Job::Patrol | Job::Told | Job::Leave | Job::Home | Job::BackIn(_) | Job::Wait
        ) && self.tow.trucks[n].hook.is_none()
            && secs > JOB_MOST
        {
            if let Some(car) = self.tow.trucks[n].target {
                println!("play: a tow truck gives up on a car (slot {car}) after {secs:.0} s");
                if self.tow.trucks[n].hook.is_none() {
                    self.tow.given_up.push(car);
                }
            }
            self.unhook(n);
            if let Some(a) = self.vehs[slot].built.powered(LIFT) {
                a.aim(0.0);
            }
            self.tow_patrol(n);
            return self.tow_drive(n, slot);
        }
        match job {
            Job::Told => {}
            Job::Patrol => {
                // (round another way after a street it found blocked: there, on round the streets)
                let d = &self.tow.trucks[n].driver;
                if matches!(d.goal, Goal::Stop { .. }) && (d.arrived || d.stuck > STUCK * 0.5) {
                    self.tow.trucks[n].driver.set(Goal::Patrol);
                }
                if tick % 60 == (n as u64 * 30) % 60
                    && let Some(car) = self.tow_seek(n, slot)
                {
                    let cp = self.body_at(self.vehs[car].built.chassis);
                    println!(
                        "play: a tow truck goes for a {} (slot {car}) at ({:.0}, {:.0}){}",
                        self.vehs[car].model,
                        cp.x,
                        cp.z,
                        if self.wrecked(car) {
                            ", a wreck"
                        } else {
                            ", abandoned"
                        }
                    );
                    let t = &mut self.tow.trucks[n];
                    t.target = Some(car);
                    t.job = Job::Go(car);
                    t.since = tick;
                    t.heading_to = None;
                    self.tow_pace(n, false);
                    self.tow.trucks[n].driver.wide = Some(WIDE);
                } else if tick % 60 == (n as u64 * 30) % 60
                    && !self.tow.roam
                    && self.tow.trucks[n].driver.goal == Goal::Patrol
                    && tick >= self.tow.trucks[n].home_after
                {
                    // (nothing to tow, D-168: home)
                    self.tow_home(n, slot);
                }
            }
            Job::Home => {
                // a car to take after all; else there, in the street past the gate: back in
                if tick % 60 == (n as u64 * 30) % 60 && self.tow_seek(n, slot).is_some() {
                    self.tow_patrol(n);
                    return self.tow_drive(n, slot);
                }
                let d = &self.tow.trucks[n].driver;
                let held = d.blocked() > 30.0 || d.stuck > 30.0;
                if d.arrived {
                    self.tow_back_in(n, slot);
                } else if held || secs > JOB_MOST {
                    self.tow_no_home(n);
                }
            }
            Job::BackIn(t0) => {
                if tick % 60 == (n as u64 * 30) % 60 && self.tow_seek(n, slot).is_some() {
                    if junk::in_yard(pos, 0.0) {
                        self.leave_yard(n, slot);
                    } else {
                        self.tow_patrol(n);
                    }
                    return self.tow_drive(n, slot);
                }
                let d = &self.tow.trucks[n].driver;
                let held = d.blocked() > BACK_IN_HELD || d.stuck > BACK_IN_HELD;
                let long = (tick - t0) as f32 * DT > BACK_IN_MOST;
                if d.arrived || ((held || long) && self.tow_at_home(n, slot)) {
                    self.tow_wait(n, slot);
                    return;
                } else if held || long {
                    // (held on the way in: inside, out again by the gate; in the street, on round)
                    if junk::in_yard(pos, 0.0) {
                        self.leave_yard(n, slot);
                    }
                    self.tow_no_home(n);
                }
            }
            Job::Wait => {
                if tick % 60 == (n as u64 * 30) % 60 && self.tow_seek(n, slot).is_some() {
                    println!("play: a tow truck leaves the yard: a car to take");
                    self.vehs[slot].ign.parked = false;
                    if junk::in_yard(pos, 0.0) {
                        self.leave_yard(n, slot);
                    } else {
                        self.tow_patrol(n);
                    }
                }
                if self.tow.trucks[n].job == Job::Wait {
                    return;
                }
            }
            Job::Go(car) => {
                // (gone for, how long a wreck has lain no longer matters: that is for choosing one;
                // a wreck in its way taken before its `WRECK_WAIT`, it gave it up again each tick)
                if !self.wants_tow_after(car, 0.0) {
                    self.tow_patrol(n);
                    return self.tow_drive(n, slot);
                }
                let Some((d, [na, nb], _)) = self.car_street(car) else {
                    self.tow.given_up.push(car);
                    self.tow_patrol(n);
                    return self.tow_drive(n, slot);
                };
                let cp = self.body_at(self.vehs[car].built.chassis);
                // (it hooks a car by its nose, going the way the car faces: hooked by its tail, a
                // pickup's front wheels rolling behind held the rig's turn so wide at a junction
                // that it ran 26 m on past the street it was turning into)
                let u = pose(&self.world, self.vehs[car].built.chassis)
                    .map_or(d, |(_, r)| (r * Vec3::Z).with_y(0.0).normalize_or_zero());
                let fw = d * if u.dot(d) >= 0.0 { 1.0 } else { -1.0 };
                let ahead = (cp - pos).with_y(0.0).dot(f);
                let on_it =
                    self.tow.roads.on_road(pos).is_some_and(|(e, _, _)| {
                        Some(e) == self.tow.roads.on_road(cp).map(|r| r.0)
                    });
                if on_it && f.dot(fw) > 0.8 && ahead > -2.0 && ahead <= 6.0 {
                    // (right behind it, too near to pull out past it: back off first)
                    let t = &mut self.tow.trucks[n];
                    if !matches!(t.driver.goal, Goal::Follow { reverse: true, .. }) {
                        t.driver.set(Goal::Follow {
                            points: vec![pos.with_y(0.0) + f * 2.0, pos.with_y(0.0) - f * 9.0],
                            reverse: true,
                        });
                        t.heading_to = None;
                    }
                } else if on_it && f.dot(fw) > 0.8 && ahead > 6.0 && ahead < 120.0 {
                    if !self.tow_line(n, car, pos, f, fw) {
                        self.tow.given_up.push(car);
                        self.tow_patrol(n);
                    }
                } else {
                    // else by road to its street, coming along it the way the car faces, to a stop
                    // in its lane short of it (the whole-town driver's kerb stop: round another way
                    // if a street is blocked, never down the street to turn back at its far end
                    // if there is another way), then past it from there
                    let from = if fw.dot(d) > 0.0 { na } else { nb };
                    if self.tow.trucks[n].heading_to.is_none() {
                        let along = (cp - from).with_y(0.0).dot(fw);
                        // (a car near its street's start: the stop on the street before it, the
                        // way straight on across the junction; at the junction itself the line
                        // turned back on itself and the truck ended facing up the cross street)
                        let side = autodrive::right_of(fw) * KEEP_RIGHT;
                        let before = (from + fw * (along - ENTRY) + side).with_y(0.0);
                        let at = if along - ENTRY >= START_ROOM
                            || self.tow.roads.beside(before, fw).is_some()
                        {
                            before
                        } else {
                            (from + fw * START_ROOM + side).with_y(0.0)
                        };
                        let t = &mut self.tow.trucks[n];
                        t.heading_to = Some(at);
                        t.driver.set(Goal::Stop { at, way: fw });
                    }
                    let t = &self.tow.trucks[n];
                    if t.driver.arrived && matches!(t.driver.goal, Goal::Stop { .. }) {
                        self.tow.trucks[n].heading_to = None;
                        if f.dot(fw) < 0.5 || !self.tow_line(n, car, pos, f, fw) {
                            println!(
                                "play: a tow truck at a {} (slot {car}) could not line up with it",
                                self.vehs[car].model
                            );
                            self.tow.given_up.push(car);
                            self.tow_patrol(n);
                        }
                    }
                }
            }
            Job::Line(a) => {
                if !self.standing(a.car) || self.occupied(a.car) {
                    self.tow_patrol(n);
                    return self.tow_drive(n, slot);
                }
                if self.tow.trucks[n].driver.arrived {
                    // (its line from the car as it stands now: brushed passing it, a car moved a
                    // metre and the truck backed past its nose beside it)
                    let a = self.approach(a.car, a.w).unwrap_or(a);
                    let t = &mut self.tow.trucks[n];
                    t.driver.set(Goal::Follow {
                        points: vec![a.stop, a.end - a.w * 0.6],
                        reverse: true,
                    });
                    t.driver.back = 1.2;
                    t.job = Job::Back(a);
                }
            }
            Job::Back(a) => {
                if !self.standing(a.car) || self.occupied(a.car) {
                    self.tow_patrol(n);
                    return self.tow_drive(n, slot);
                }
                // the hook's place as the car stands now
                let (cp, cr) = pose(&self.world, self.vehs[a.car].built.chassis)
                    .unwrap_or((a.hook, Quat::IDENTITY));
                let u = (cr * Vec3::Z).with_y(0.0).normalize_or_zero();
                let hook = self.hook_place(a.car, cp, u, u.dot(a.w) > 0.0);
                if let Some((bar, _, _)) = self.crossbar(slot) {
                    let d = (bar - hook).with_y(0.0);
                    let along = d.dot(a.w);
                    let across = d.dot(autodrive::right_of(a.w)).abs();
                    let speed = self
                        .world
                        .body(self.vehs[slot].built.chassis)
                        .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
                    // (or pressed home: its lift against the car's end and the car going back
                    // with it, a little short of the hook's place, D-202's addition: a sprung
                    // bumper holds where a crushing one gave the last few centimetres, and the
                    // truck backed a sedan along the street 80 m)
                    let car_going = self
                        .world
                        .body(self.vehs[a.car].built.chassis)
                        .is_ok_and(|b| Vec3::from(b.linear_velocity()).dot(-a.w) > PRESSED_GOING);
                    if along < HOOK_ALONG + PRESSED && car_going {
                        self.tow.trucks[n].pressed = Some(a.car);
                    }
                    let pressed = self.tow.trucks[n].pressed == Some(a.car);
                    let home = along < HOOK_ALONG || (along < HOOK_ALONG + PRESSED && pressed);
                    if home && across < HOOK_ACROSS && f.dot(a.w) > 0.9 {
                        // there: stop, take hold, lift
                        let t = &mut self.tow.trucks[n];
                        t.driver.set(Goal::Halt);
                        if speed < 0.4 {
                            if self.hook_on(n, slot, a.car) {
                                let t = &mut self.tow.trucks[n];
                                t.job = Job::Lift(a.car, tick);
                            } else {
                                self.tow.given_up.push(a.car);
                                self.tow_patrol(n);
                            }
                        }
                    } else if self.tow.trucks[n].driver.arrived
                        && along > HOOK_ALONG
                        && along < 2.5
                        && across < HOOK_ACROSS
                        && f.dot(a.w) > 0.9
                    {
                        // (stopped a little short on its line: back the rest of the way)
                        let r_axle = pos.with_y(0.0) - f * 2.0;
                        let t = &mut self.tow.trucks[n];
                        t.driver.set(Goal::Follow {
                            points: vec![r_axle + a.w * 2.0, r_axle - a.w * (along + 0.3)],
                            reverse: true,
                        });
                    } else if along < -0.8
                        || (self.tow.trucks[n].driver.arrived && along > HOOK_ALONG)
                    {
                        // (past it, or stopped short and off: once more from the line)
                        let lift = self.vehs[slot]
                            .built
                            .powered(LIFT)
                            .and_then(|l| l.angle(&self.world))
                            .map_or(f32::NAN, |x| x.to_degrees());
                        println!(
                            "play: a tow truck backing under a car is off: {along:.2} m along, {across:.2} m across, heading {:.3}, arrived {}, left {:.2}; its crossbar {:.2} m behind its middle and {:.2} m up, its lift at {lift:.1} degrees, the hook's place ({:.2}, {:.2}), the car's middle {:.2} m from it",
                            f.dot(a.w),
                            self.tow.trucks[n].driver.arrived,
                            self.tow.trucks[n].driver.left,
                            (pos - bar).with_y(0.0).dot(f),
                            bar.y,
                            hook.x,
                            hook.z,
                            (cp - hook).with_y(0.0).length()
                        );
                        let w = &self.vehs[slot].file.wheels;
                        let rear = pos + f * (-w.wheelbase / 2.0 + w.offset);
                        println!(
                            "play: (its line {:?}, its rear axle ({:.2}, {:.2}), the line's end ({:.2}, {:.2}), the car's tyres {:?}, its own {:?})",
                            self.tow.trucks[n]
                                .driver
                                .path()
                                .iter()
                                .map(|q| [q.x.round(), q.z.round()])
                                .collect::<Vec<_>>(),
                            rear.x,
                            rear.z,
                            (a.end - a.w * 0.6).x,
                            (a.end - a.w * 0.6).z,
                            self.vehs[a.car].built.tyres,
                            self.vehs[slot].built.tyres
                        );
                        for q in self.vehs[a.car]
                            .built
                            .panels
                            .iter()
                            .filter(|q| q.weld.is_none())
                        {
                            if let Some((qp, _)) = pose(&self.world, q.body) {
                                println!(
                                    "play: (the car's loose {} at ({:.2}, {:.2}, {:.2}), {:.2} m from the crossbar)",
                                    q.id,
                                    qp.x,
                                    qp.y,
                                    qp.z,
                                    (qp - bar).length()
                                );
                            }
                        }
                        let tries = self
                            .tow
                            .given_up
                            .iter()
                            .filter(|&&g| g == usize::MAX - a.car)
                            .count();
                        if tries >= 2 || across > 1.5 {
                            println!(
                                "play: a tow truck could not get under a {} (slot {}): {along:.2} m along, {across:.2} m across",
                                self.vehs[a.car].model, a.car
                            );
                            self.tow.given_up.push(a.car);
                            self.tow_patrol(n);
                        } else {
                            self.tow.given_up.push(usize::MAX - a.car);
                            let a = self.approach(a.car, a.w).unwrap_or(a);
                            let t = &mut self.tow.trucks[n];
                            t.driver.set(Goal::Follow {
                                points: vec![pos.with_y(0.0), a.stop + a.w * 10.0],
                                reverse: false,
                            });
                            t.job = Job::Line(a);
                        }
                    }
                }
            }
            Job::Lift(car, t0) => {
                let up = self.vehs[slot].built.powered(LIFT).is_some_and(|a| {
                    a.angle(&self.world)
                        .is_some_and(|x| x > (LIFT_UP - 1.5).to_radians())
                });
                if up || (tick - t0) as f32 * DT > 6.0 {
                    if self.tow.trucks[n].hook.is_none() {
                        self.tow_patrol(n);
                    } else {
                        self.tow_to_yard(n, car);
                    }
                }
            }
            Job::Tow(car) => {
                if self.tow.trucks[n].hook.is_none() {
                    self.tow_patrol(n);
                    return self.tow_drive(n, slot);
                }
                if self.tow.trucks[n].driver.arrived {
                    // (wait in the street while both drops are taken)
                    if let Some(k) = self.free_drop(n) {
                        let [dx, dz] = junk::DROPS[k];
                        let cross = CROSS_BEHIND_AXLE + self.hook_reach(car);
                        let end = Vec3::new(dx - cross, 0.0, dz);
                        // (the turn in begun well short of the gate, its leaves not minded: the
                        // whole-town driver's wider look took the open east leaf beside the
                        // opening for something in its way)
                        // (coming west, across the street into the gate)
                        let turn = if f.x < 0.0 {
                            [
                                Vec3::new(junk::GATE_IN + 7.0, 0.0, 120.5),
                                Vec3::new(junk::GATE_IN + 1.5, 0.0, 127.5),
                            ]
                        } else {
                            [
                                Vec3::new(junk::GATE_IN - 7.0, 0.0, 126.5),
                                Vec3::new(junk::GATE_IN - 2.0, 0.0, 130.5),
                            ]
                        };
                        let pts = vec![
                            pos.with_y(0.0),
                            turn[0],
                            turn[1],
                            Vec3::new(junk::GATE_IN, 0.0, 134.5),
                            Vec3::new(junk::GATE_IN, 0.0, 138.0),
                            Vec3::new(junk::GATE_IN - 4.0, 0.0, junk::LANE),
                            Vec3::new(dx + 2.0, 0.0, dz),
                            end,
                        ];
                        let leaves = self.yard_gate_leaves();
                        let t = &mut self.tow.trucks[n];
                        t.drop = Some(k);
                        t.driver.ignore = leaves;
                        t.driver.cruise = TOWING * 0.4;
                        t.driver.set(Goal::Follow {
                            points: pts,
                            reverse: false,
                        });
                        t.job = Job::Enter(car);
                    }
                }
            }
            Job::Enter(car) => {
                if self.tow.trucks[n].hook.is_none() {
                    self.leave_yard(n, slot);
                    return self.tow_drive(n, slot);
                }
                // (there, or held short by the fence beside the lane or a stack: set down where it
                // stands, inside the yard under the crane's reach, the crane takes it from there)
                let d = &self.tow.trucks[n].driver;
                let held = |secs: f32| d.blocked() > secs || d.stuck > secs;
                // (held outside the yard, the gate missed: round by road to the gate again)
                if pos.z < junk::YARD[1] - 1.0 && held(10.0) {
                    println!(
                        "play: a tow truck missed the yard's gate at ({:.0}, {:.0}): round again",
                        pos.x, pos.z
                    );
                    self.tow_to_yard(n, car);
                    return self.tow_drive(n, slot);
                }
                let short = (pos.z > junk::YARD[1] && d.left < 6.0 && held(4.0))
                    || (pos.z > junk::YARD[1] + 3.0
                        && pos.x > junk::GANTRY_X[0]
                        && pos.x < junk::GANTRY_X[1]
                        && held(8.0));
                if d.arrived || short {
                    if let Some(a) = self.vehs[slot].built.powered(LIFT) {
                        a.aim(0.0);
                    }
                    self.wake_vehicle(slot);
                    let t = &mut self.tow.trucks[n];
                    t.job = Job::Lower(car, tick);
                    t.driver.set(Goal::Halt);
                }
            }
            Job::Lower(car, t0) => {
                let down = self.vehs[slot].built.powered(LIFT).is_some_and(|a| {
                    a.angle(&self.world)
                        .is_some_and(|x| x < 0.5f32.to_radians())
                });
                if down || (tick - t0) as f32 * DT > 6.0 {
                    self.unhook(n);
                    if !self.junk.dropped.contains(&car) {
                        self.junk.dropped.push(car);
                    }
                    self.tow.trucks[n].towed += 1;
                    self.tow.trucks[n].target = None;
                    println!(
                        "play: a tow truck dropped a {} (slot {car}) at the junk yard",
                        self.vehs[car].model
                    );
                    // (another to take: out by the west gate and on; none, D-168: out by it and
                    // back in to its place)
                    if self.tow.roam || self.tow_seek(n, slot).is_some() {
                        self.leave_yard(n, slot);
                    } else {
                        self.tow_home(n, slot);
                    }
                }
            }
            Job::Leave => {
                // (there, or held on the way out: outside the yard, round the streets from where
                // it is; inside, out by the gate again from where it is)
                let d = &self.tow.trucks[n].driver;
                let held = d.blocked() > 10.0 || d.stuck > 10.0;
                if d.arrived || (held && !junk::in_yard(pos, 0.0)) {
                    self.tow_patrol(n);
                } else if held {
                    self.leave_yard(n, slot);
                }
            }
        }
        self.tow_drive(n, slot);
    }

    /// Whether truck `n` stands at its place in the yard as it was made.
    fn tow_at_home(&self, n: usize, slot: usize) -> bool {
        let h = &self.city.homes[self.tow.trucks[n].home];
        let Some((p, r)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return false;
        };
        let way = Quat::from_rotation_y(h.heading.to_radians()) * Vec3::Z;
        (p - Vec3::from(h.at)).with_y(0.0).length() < HOME_NEAR
            && (r * Vec3::Z).with_y(0.0).normalize_or_zero().dot(way) > HOME_FACING
    }

    /// Truck `n` parked where it stands (D-168; the owner: "tire trucks and trash trucks should
    /// sleep until needed"): halted, its engine off, its hand brake on, its lift down, not driven
    /// until there is a car to take; at rest it sleeps as every parked vehicle does (`sleep`),
    /// its robot still at its wheel.
    fn tow_wait(&mut self, n: usize, slot: usize) {
        let tick = self.tick;
        let home = self.tow_at_home(n, slot);
        let t = &mut self.tow.trucks[n];
        t.job = Job::Wait;
        t.since = tick;
        t.bad = None;
        t.target = None;
        t.heading_to = None;
        t.driver.ignore.clear();
        t.driver.set(Goal::Halt);
        t.driver.stuck = 0.0;
        if self.vehs[slot].ign.run != ignition::Run::Off {
            self.switch_off(seats::Car::Jolt(slot), None);
        }
        let v = &mut self.vehs[slot];
        v.ign.parked = true;
        v.built.set_input(
            &mut self.world,
            DriverInput {
                hand_brake: 1.0,
                ..DriverInput::default()
            },
        );
        self.park_gearbox(slot);
        self.robot_steer(slot, 0.0);
        let at = self.body_at(self.vehs[slot].built.chassis);
        println!(
            "play: a tow truck parked at ({:.0}, {:.0}), {}: nothing to tow",
            at.x,
            at.z,
            if home {
                "at its place in the yard"
            } else {
                "short of its place"
            }
        );
    }

    /// Truck `n` sets off home with nothing to tow (D-168): at its place already, it parks; in
    /// the yard (from the drop), out by the west gate into the street west and a little past the
    /// gate; from the streets, by road to that same spot going west. From there it backs in
    /// (`tow_back_in`).
    fn tow_home(&mut self, n: usize, slot: usize) {
        let tick = self.tick;
        if self.tow_at_home(n, slot) {
            return self.tow_wait(n, slot);
        }
        let Some((p, _)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        let spot = Vec3::new(HOME_STREET[0], 0.0, HOME_STREET[1]);
        let leaves = self.yard_gate_leaves();
        self.tow_pace(n, false);
        let t = &mut self.tow.trucks[n];
        t.job = Job::Home;
        t.since = tick;
        t.target = None;
        t.heading_to = None;
        if junk::in_yard(p, 0.0) {
            let mut pts = vec![p.with_y(0.0)];
            if p.x >= junk::GATE_OUT - 3.0 {
                pts.push(Vec3::new(186.0, 0.0, junk::LANE));
            }
            pts.extend([
                Vec3::new(junk::GATE_OUT, 0.0, 139.0),
                Vec3::new(junk::GATE_OUT, 0.0, 131.0),
                Vec3::new(174.0, 0.0, 121.0),
                spot,
            ]);
            t.driver.ignore = leaves;
            t.driver.cruise = CRUISE * 0.6;
            t.driver.set(Goal::Follow {
                points: pts,
                reverse: false,
            });
        } else {
            t.driver.ignore.clear();
            t.driver.set(Goal::Stop {
                at: spot,
                way: -Vec3::X,
            });
            t.driver.replan();
        }
        println!("play: a tow truck heads home: nothing to tow");
    }

    /// Truck `n`, stopped in the street past the west gate, backs in through it along the way it
    /// leaves by, to its place by the fence, facing as it was made.
    fn tow_back_in(&mut self, n: usize, slot: usize) {
        let tick = self.tick;
        let Some((p, r)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        let f = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
        let w = &self.vehs[slot].file.wheels;
        let rear_z = -w.wheelbase / 2.0 + w.offset;
        let h = self.city.homes[self.tow.trucks[n].home].clone();
        let home = Vec3::from(h.at).with_y(0.0);
        let way = Quat::from_rotation_y(h.heading.to_radians()) * Vec3::Z;
        let pts = vec![
            (p + f * rear_z).with_y(0.0),
            Vec3::new(172.0, 0.0, 122.0),
            Vec3::new(178.0, 0.0, 127.0),
            Vec3::new(junk::GATE_OUT, 0.0, 133.0),
            Vec3::new(junk::GATE_OUT, 0.0, 139.0),
            Vec3::new(176.0, 0.0, 143.0),
            Vec3::new(home.x, 0.0, 150.0),
            home + way * rear_z,
        ];
        let leaves = self.yard_gate_leaves();
        let t = &mut self.tow.trucks[n];
        t.job = Job::BackIn(tick);
        t.since = tick;
        t.driver.ignore = leaves;
        t.driver.back = 1.5;
        t.driver.set(Goal::Follow {
            points: pts,
            reverse: true,
        });
    }

    /// Truck `n` could not get home: round the streets a while, then it tries again.
    fn tow_no_home(&mut self, n: usize) {
        let tick = self.tick;
        println!("play: a tow truck could not get home: round the streets a while");
        self.tow.trucks[n].home_after = tick + (HOME_AGAIN / DT) as u64;
        if self.tow.trucks[n].job != Job::Leave {
            self.tow_patrol(n);
        }
    }

    /// The bodies of the yard's gates' leaves (not minded going in and out by them).
    fn yard_gate_leaves(&self) -> Vec<BodyId> {
        self.junk
            .gates
            .iter()
            .filter_map(|&i| self.gates.get(i))
            .flat_map(|g| g.leaves.iter().map(|l| l.body))
            .collect()
    }

    /// How far car `car`'s hook place is from its middle along it (m).
    fn hook_reach(&self, car: usize) -> f32 {
        let w = &self.vehs[car].file.wheels;
        w.wheelbase / 2.0 + HOOK_PAST_AXLE
    }

    /// The first of the yard's drops clear of any vehicle and not another truck's: its index.
    fn free_drop(&self, n: usize) -> Option<usize> {
        (0..junk::DROPS.len()).find(|&k| {
            let [dx, dz] = junk::DROPS[k];
            let d = Vec3::new(dx, 0.0, dz);
            let clear = self.vehs.iter().enumerate().all(|(s, v)| {
                self.tow.trucks.get(n).is_some_and(|t| t.slot == Some(s))
                    || pose(&self.world, v.built.chassis)
                        .is_none_or(|(p, _)| p.with_y(0.0).distance(d) > 4.5)
            });
            let taken = self.tow.trucks.iter().enumerate().any(|(m, t)| {
                m != n && t.drop == Some(k) && matches!(t.job, Job::Enter(_) | Job::Lower(..))
            });
            clear && !taken
        })
    }

    /// Truck `n` sets off towing car `car` to the yard: by road to the street before its east gate,
    /// coming east (a kerb stop in its lane).
    pub(crate) fn tow_to_yard(&mut self, n: usize, car: usize) {
        let tick = self.tick;
        let east = Goal::Stop {
            at: Vec3::new(GATE_STREET[0], 0.0, GATE_STREET[1]),
            way: Vec3::X,
        };
        let west = Goal::Stop {
            at: Vec3::new(GATE_STREET_WEST[0], 0.0, GATE_STREET_WEST[1]),
            way: -Vec3::X,
        };
        let goal = match self.tow.trucks[n]
            .slot
            .and_then(|s| pose(&self.world, self.vehs[s].built.chassis).map(|q| (s, q)))
        {
            Some((s, (p, r))) => {
                let f = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
                let w = &self.vehs[s].file.wheels;
                let rear = p + f * (-w.wheelbase / 2.0 + w.offset);
                let d = &self.tow.trucks[n].driver;
                let (le, lw) = (
                    d.line_len(&self.tow.roads, east.clone(), rear, f),
                    d.line_len(&self.tow.roads, west.clone(), rear, f),
                );
                if lw < le { west } else { east }
            }
            None => east,
        };
        // (the car on its lift not minded: it is behind it, and it backs off with it)
        let mut ignore = vec![self.vehs[car].built.chassis];
        ignore.extend(self.vehs[car].built.panels.iter().map(|p| p.body));
        let t = &mut self.tow.trucks[n];
        t.job = Job::Tow(car);
        t.since = tick;
        t.heading_to = None;
        t.driver.ignore = ignore;
        t.driver.set(goal);
        t.driver.replan();
        self.tow_pace(n, true);
    }

    /// Truck `n` round another way: the street it is on left alone a while, to a far street by
    /// road (turning round if it must), then on looking (`Job::Patrol` sees it there).
    fn tow_round(&mut self, n: usize, slot: usize) {
        let tick = self.tick;
        let Some((p, _)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        let roads = &self.tow.roads;
        let far: Vec<usize> = (0..roads.patrolled)
            .filter(|&k| roads.nodes[k].with_y(0.0).distance(p.with_y(0.0)) > 120.0)
            .collect();
        let (Some((e, _, _)), false) = (roads.on_road(p), far.is_empty()) else {
            return;
        };
        let at = roads.nodes[far[(tick as usize / 60 + n) % far.len()]];
        println!(
            "play: a tow truck held at ({:.0}, {:.0}) goes round another way",
            p.x, p.z
        );
        let t = &mut self.tow.trucks[n];
        t.driver.stop_backing();
        t.driver.avoid.push((e, tick + (PATROL_AVOID / DT) as u64));
        t.driver.set(Goal::Stop {
            at: at.with_y(0.0),
            way: Vec3::ZERO,
        });
    }

    /// Truck `n`'s driver's inputs this tick: the whole-town driver's on the whole town's roads,
    /// which passes what stays in its lane and goes round a blocked street another way (D-148).
    fn tow_drive(&mut self, n: usize, slot: usize) {
        let tick = self.tick;
        let job = self.tow.trucks[n].job.clone();
        let towing = self.tow.trucks[n].hook.is_some();
        // (what blocks it a car it would take: that one now)
        let d = &self.tow.trucks[n].driver;
        if matches!(job, Job::Patrol | Job::Go(_))
            && d.blocked() > 1.0
            && let Some(o) = d.ahead.filter(|a| a.what == autodrive::What::Vehicle)
        {
            let taken: Vec<usize> = (0..self.tow.trucks.len())
                .filter_map(|m| self.tow.trucks[m].target)
                .collect();
            if let Some(c) = (0..self.vehs.len()).find(|&c| {
                c != slot
                    && !taken.contains(&c)
                    // (a wreck in its way taken however long it has lain: passed by because it had
                    // lain only 29 s, the wagon's torn-out engine, clipped as it went by, lay under
                    // its nose when the truck came back for it, and the crossbar pushed the car
                    // away three times; nobody within `WRECK_CLEAR` m still)
                    && self.wants_tow_after(c, 0.0)
                    && pose(&self.world, self.vehs[c].built.chassis)
                        .is_some_and(|(q, _)| q.with_y(0.0).distance(o.at.with_y(0.0)) < 3.5)
            }) {
                println!(
                    "play: a tow truck blocked by a {} it would take: that one now",
                    self.vehs[c].model
                );
                let t = &mut self.tow.trucks[n];
                t.target = Some(c);
                t.job = Job::Go(c);
                t.since = tick;
                t.heading_to = None;
                t.driver.set(Goal::Halt);
            }
        }
        // stopped right against what stays: backed off a few metres first, then on, round another
        // way if need be (the cabs' way, D-148); never with a car on its lift
        let t = &mut self.tow.trucks[n];
        if !towing
            && t.driver.blocked() > BACK_OFF
            && matches!(t.driver.goal, Goal::Stop { .. } | Goal::Patrol)
            && t.driver.ahead.is_some_and(|a| a.dist < BACK_NEAR)
        {
            let (p, r) = pose(&self.world, self.vehs[slot].built.chassis).unwrap_or_default();
            let f = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
            let w = &self.vehs[slot].file.wheels;
            let rear = p + f * (-w.wheelbase / 2.0 + w.offset);
            let t = &mut self.tow.trucks[n];
            t.backed.push(tick);
            t.driver.back_off(vec![rear, rear - f * BACK_BY]);
        }
        // looking round the streets and held a long while behind what stays with no way past (a
        // car abandoned in its lane by a corner, the police beyond it): round another way
        let t = &self.tow.trucks[n];
        if matches!(job, Job::Patrol)
            && t.driver.goal == Goal::Patrol
            && t.driver.blocked() > PATROL_HELD
        {
            self.tow_round(n, slot);
        }
        // backing off again and again in one place (it drives back into what it backed off from):
        // looking, round another way; going for a car, that car left to the tidying and round
        let tick = self.tick;
        let t = &mut self.tow.trucks[n];
        t.backed.retain(|&b| tick - b < (BACKED_FOR / DT) as u64);
        if t.backed.len() >= BACKED_MOST && !t.driver.backing() {
            t.backed.clear();
            match job {
                Job::Patrol => self.tow_round(n, slot),
                Job::Go(car) => {
                    println!(
                        "play: a tow truck keeps backing off on its way to a {} (slot {car}): left to the tidying",
                        self.vehs[car].model
                    );
                    self.tow.given_up.push(car);
                    self.tow_patrol(n);
                    self.tow_round(n, slot);
                }
                _ => {}
            }
        }
        // stuck with nothing seen in its way: backed off, then on its way again
        let t = &mut self.tow.trucks[n];
        if t.driver.stuck > UNSTICK
            && !t.driver.backing()
            && matches!(
                t.driver.goal,
                Goal::Stop { .. } | Goal::Patrol | Goal::To(_)
            )
        {
            let (p, r) = pose(&self.world, self.vehs[slot].built.chassis).unwrap_or_default();
            let f = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
            let w = &self.vehs[slot].file.wheels;
            let rear = p + f * (-w.wheelbase / 2.0 + w.offset);
            let by = if towing { UNSTICK_TOWING } else { BACK_BY };
            println!(
                "play: a tow truck stuck at ({:.0}, {:.0}) backs off {by:.0} m",
                p.x, p.z
            );
            let t = &mut self.tow.trucks[n];
            t.driver.stuck = 0.0;
            t.backed.push(tick);
            t.driver.back_off(vec![rear, rear - f * by]);
        }
        let t = &mut self.tow.trucks[n];
        if t.driver.backing() && t.driver.blocked() > BACK_OFF {
            t.driver.stop_backing();
        }
        // (in and out of the yard, along points given past its stacks and gates: the plain driver's
        // nearer look, D-143; the whole-town driver's 9 m gap stopped it by a stack beside the lane)
        let yard = matches!(
            job,
            Job::Enter(_) | Job::Lower(..) | Job::Leave | Job::BackIn(_)
        ) || (job == Job::Home
            && matches!(self.tow.trucks[n].driver.goal, Goal::Follow { .. }));
        let d = &mut self.tow.trucks[n].driver;
        d.whole = !yard;
        d.look_most = if yard { 30.0 } else { 60.0 };
        let roads = std::mem::take(&mut self.tow.roads);
        let mut d = std::mem::replace(
            &mut self.tow.trucks[n].driver,
            Driver::new(Goal::Halt, 0.0, 0.0, 1),
        );
        let c = self.auto_drive(slot, &mut d, &roads);
        self.tow.trucks[n].driver = d;
        self.tow.roads = roads;
        self.auto_command(slot, c);
    }

    /// The setting's number of trucks: one made at its home when wanted, the last let go when not.
    fn tow_count(&mut self) {
        let want = self.tow_wanted();
        for n in 0..self.tow.trucks.len() {
            let out = self.tow.trucks[n].slot.is_some_and(|s| self.standing(s));
            if n < want && !out && self.tow.trucks[n].bad.is_none() {
                if self.tow_home_clear(n)
                    && let Err(e) = self.make_tow_truck(n)
                {
                    eprintln!("play: a tow truck: {e}");
                }
            } else if n >= want
                && out
                && let Some(s) = self.tow.trucks[n].slot
                && !self.occupied(s)
                && !self.near_any_player(s, comeback::NEAR)
            {
                self.unhook(n);
                self.despawn_vehicle(s);
                println!("play: a tow truck taken off the streets (tow_trucks {want})");
            }
        }
    }

    fn tow_home_clear(&self, n: usize) -> bool {
        let at = Vec3::from(self.city.homes[self.tow.trucks[n].home].at);
        self.vehs.iter().enumerate().all(|(k, v)| {
            Some(k) == self.tow.trucks[n].slot
                || pose(&self.world, v.built.chassis)
                    .is_none_or(|(p, _)| (p - at).with_y(0.0).length() > 6.0)
        })
    }

    fn near_any_player(&self, slot: usize, r: f32) -> bool {
        let at = self.body_at(self.vehs[slot].built.chassis);
        (0..self.players.len())
            .filter_map(|k| self.player_where(k))
            .any(|p| p.distance(at) < r)
    }

    /// Truck `n` wrecked or stuck: `AGAIN` s on, with nobody in it or near it, a fresh one at home.
    fn tow_bad(&mut self, n: usize, slot: usize) {
        let tick = self.tick;
        let since = *self.tow.trucks[n].bad.get_or_insert(tick);
        if (tick - since) as f32 * DT < AGAIN
            || self.occupied(slot)
            || self.near_any_player(slot, comeback::NEAR)
            || !self.tow_home_clear(n)
        {
            return;
        }
        println!("play: a tow truck wrecked or stuck: a fresh one at its home in the junk yard");
        self.tow.trucks[n].fresh += 1;
        if let Some(car) = self.tow.trucks[n].target.take()
            && self.tow.trucks[n].hook.is_none()
        {
            let _ = car;
        }
        if let Err(e) = self.make_tow_truck(n) {
            eprintln!("play: a fresh tow truck: {e}");
        }
    }

    /// Truck `n`'s vehicle gone (cleared, erased): a fresh one at home when its place is clear.
    fn tow_gone(&mut self, n: usize) {
        let Some(slot) = self.tow.trucks[n].slot else {
            return;
        };
        if self.gone.iter().any(|g| g.slot == slot) || n >= self.tow_wanted() {
            return;
        }
        if self.tow_home_clear(n) {
            self.tow.trucks[n].fresh += 1;
            if let Err(e) = self.make_tow_truck(n) {
                eprintln!("play: a fresh tow truck: {e}");
            }
        }
    }
}
