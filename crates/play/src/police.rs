//! The robots' traffic (D-191; the owner, 2026-11-14 and after: "Always a steady walk, but
//! excellent drivers", "Trump robots stay in the city trucks, black robots in police cars", "they
//! love motorbikes"; and 2026-11-17: "while the robots are clearly in charge, i don't want any kinds
//! of rules or infractions. outside of the robot compound, it should be chaos. robots can drive
//! around, but they aren't patrolling").
//!
//! The owner again, 2026-11-17 (Q185, on whether attacks on the robots stay punishable): "keep,
//! because interfering with the robots or attacking them is still punishable, stealing their car,
//! or throwing things at them is considered an attack".
//!
//! - **Made** at the end of the first step after the base (`make_police`): `CARS` police cars and
//!   `BIKES` police motorbikes on the town's streets, each driven by a black robot: in a car drawn
//!   at its wheel as D-154's driver is (`robot::Role::Police`, black, `kind` 3 in the snapshot), on
//!   a bike the bike's own rider panels in black and gunmetal. A car is now and then the rare police
//!   roadster or the police cyber truck (`RARE` each, drawn from the tick and the unit, never the
//!   game's dice). A test's game makes none unless it sets `g.police.on` before its first step.
//! - **About their own business** (`Job::Business`): each drives the whole town's roads
//!   (`autodrive`, `Roads::whole`) to a place drawn far across town, then another (`Goal::To`),
//!   never round a patrol. They watch nobody, police nothing, stop for nobody.
//! - **Through or round** (D-173's addition, the owner's rule for the robot racer: "if the robot
//!   feels it will slow them down by hitting a person then fine they can steer around, but if they
//!   think it won't affect them much, then right through they should go"): a player on foot or a
//!   zombie ahead in its way (`way_ahead`) costs a hit the closing speed shared by the two masses as
//!   bodies meeting without a bounce, and a swerve `SWERVE_COST` (or, with no room to pass, the
//!   whole closing speed). Cheaper to hit, and lighter than `THROUGH_MOST` of its own mass, it goes
//!   straight through; else round, or with no room it brakes. A police car (about 1.5 t) goes
//!   through a person (80 kg) below about 30 m/s of closing; a motorbike (about 250 kg) never.
//! - **What they answer** (D-189's provocations, anywhere in town): a robot attacked (struck, shot,
//!   a thing thrown at it, its car or bike rammed), a robot's car or bike taken, a robot pulled out.
//!   Whoever did it is wanted (`base.wanted`) and every unit about its business goes after them
//!   (`Job::Chase`): far off or out of sight by the roads (`Goal::To`, planned again as they move),
//!   near and seen straight at them (`pursue`: pure pursuit at where they will be, the second unit
//!   blocking ahead, the third beside; a hit taken when cheap by D-173's cost, else their speed held
//!   beside them). A unit that sees them keeps them wanted (60 s out of sight cools it, D-189).
//! - **Caught**: stopped in a car (`STILL_UNDER` for `STILL_FOR` s) near a police car, its robot
//!   gets out (a trooper, D-183, `Duty::Police`), opens their door (D-172), pulls them out, takes
//!   hold (D-189's hold), walks them to its car and seats them; it drives them to the base and walks
//!   them to a cell (D-189's escort). On foot, a car's robot gets out after them.
//! - **Bikes**: riding past a wanted player on foot or on a bike within `GRAB_REACH`, its robot
//!   takes them across its bike (`carry`: a body of theirs welded on behind it, posed as a thrown
//!   body, D-171) and rides them to the base. E mashed (`STRUGGLE_N` in `STRUGGLE_SECS` s) breaks the
//!   weld: they fall and roll at the bike's speed. In a police car's seat the same struggle gets them
//!   out.
//! - **Bailing out**: chasing, lined up on them and fast, a car's robot may jump out (`bail`), a
//!   trooper thrown at the car's speed; the car carries on, its gas held and its wheel where it was
//!   (`BAIL_RUN` s), a weapon; the robot walks on after them.
//! - **Termination** (D-189's `doom`): units ram whatever it costs them, and robots take over the
//!   nearest cybercabs and city trucks (the trash and tow trucks, `HIJACKS` a target) and drive them
//!   at whoever is targeted until they die.
//! - **Pulled out** in town: a car's robot or a bike's rider comes out a trooper after whoever
//!   pulled it out; done with them, it walks home to the base, and once no player is within
//!   `base::REST_FAR` of it it is gone home; the unit is made again `GONE_FOR` s after, out of every
//!   player's sight.

use super::*;
use crate::autodrive::{Command, Driver, Goal, Roads};
use crate::base::{Brain, Duty, Task};
use crate::seats::Car;
use crate::trooper::Life;
use lab::march::Style;

/// How many police cars and motorbikes drive about (`PLAY_POLICE=cars,bikes` for another number).
pub(crate) const CARS: usize = 2;
pub(crate) const BIKES: usize = 2;
/// The share of police cars made the rare police roadster, and the share made the police cyber
/// truck.
pub(crate) const RARE: f32 = 0.12;
/// The police cyber truck's model.
pub(crate) const CYBER: &str = "cybercop";
/// Their speeds (m/s): on the streets, the most where the roads allow it (the highway), into a
/// corner of more than 35 and 12 degrees.
pub(crate) const CRUISE: f32 = 14.0;
pub(crate) const TOP: f32 = 27.0;
pub(crate) const CORNER: [(f32, f32); 2] = [(35.0, 6.0), (12.0, 9.0)];
/// A bike's: slower into corners, which it must lean into (taken at a car's 6 m/s and opened up
/// out of them, the first bikes fell at the corner's end, 47 degrees over).
pub(crate) const BIKE_CRUISE: f32 = 10.0;
/// (D-191: 3.5 into the sharp ones, from 4: at the corner at (126, 116) three bikes in 240 s came in
/// at 5.9 m/s, ran 6 m wide at their most lean and met the block's wall at x 111, their robots
/// thrown off)
pub(crate) const BIKE_CORNER: [(f32, f32); 2] = [(35.0, 3.5), (12.0, 6.5)];
/// Leaning past this (rad), a bike's robot holds its throttle under `BIKE_LEAN_GAS`.
const BIKE_LEAN_EASE: f32 = 0.2;
const BIKE_LEAN_GAS: f32 = 0.0;
/// Over past this (rad) and faster than `BIKE_TURN_FAST` (m/s), it brakes a little: the whole of
/// a turn at 12 m/s needs more lean than it has, and it ran wide into the kerb and was thrown.
const BIKE_LEAN_SLOW: f32 = 0.3;
const BIKE_TURN_FAST: f32 = 5.0;
/// Over past this (rad), a bike's robot brakes no harder than this.
const BIKE_LEAN_BRAKE: f32 = 0.25;
const BIKE_BRAKE_LEANING: f32 = 0.2;
/// An electric police car's most throttle about its business.
const ELECTRIC_GAS: f32 = 0.45;
/// A bike down this long (s), its robot stands it up and rides on (the one shortcut, D-16's, as a
/// player getting on a fallen bike); a motor that will not start this long (s), the unit is lost.
const BIKE_DOWN: f32 = 3.0;
const DEAD_MOTOR: f32 = 15.0;
/// Stopped this long (s) with the gas on and nowhere to go, it backs off this far (m) and goes on.
const STUCK_BACK: f32 = 4.0;
const BACK_BY: f32 = 6.0;
/// A bike stuck is walked back this far (m) and turned to its way.
const BIKE_BACK: f32 = 1.5;
/// How far right of a street's middle it keeps (m), as the cabs.
const KEEP: f32 = 3.0;
/// A place it drives to is at least this far (m) from where it sets out.
const FAR_OFF: f32 = 150.0;
/// Through or round: the swerve's cost (m/s, D-173's), the most a thing it goes through may weigh
/// against it, how far ahead it looks (m, and s of its speed) and how far past its side (m), how
/// wide it passes (m past its side), how often it looks (ticks).
pub(crate) const SWERVE_COST: f32 = 1.5;
pub(crate) const THROUGH_MOST: f32 = 0.15;
const LOOK_MIN: f32 = 8.0;
const LOOK_SECS: f32 = 2.5;
const LOOK_SIDE: f32 = 0.5;
const PASS_GAP: f32 = 1.2;
const LOOK_EVERY: u64 = 3;
/// A robot's bike leans at most this share of its rider's most (a player's bike at 60% held at 45
/// km/h, full over laid it down at 74, D-27's note in play's `BIKE_TOP_KMH`).
const BIKE_LEAN_MOST: f32 = 0.5;
const BIKE_LEAN_GAIN: f32 = 0.5;
/// A unit whose vehicle is wrecked or gone is made again this long after (s), out of every
/// player's sight and at least `MAKE_AWAY` m from them.
pub(crate) const GONE_FOR: f32 = 60.0;
const MAKE_AWAY: f32 = 90.0;
const SEE_FAR: f32 = 150.0;
/// Its robot steps out this far (m) past the vehicle's side, and is back at the wheel from within
/// `BOARD` m of its door.
const DOOR_OUT: f32 = 0.9;
pub(crate) const BOARD: f32 = 1.4;
/// Chasing by the roads: on the streets, the most, into corners (m/s).
pub(crate) const CHASE_CRUISE: f32 = 22.0;
const CHASE_TOP: f32 = 42.0;
const CHASE_CORNER: [(f32, f32); 2] = [(35.0, 8.0), (12.0, 13.0)];
/// Nearer than this (m) and seen, it drives straight at them, not by the roads.
pub(crate) const DIRECT: f32 = 55.0;
/// By the roads, it plans again once they are this far (m) from where it planned to.
const REPLAN: f32 = 12.0;
/// A hit costing it less than this (m/s of its own speed, D-173's rule) it drives into them.
pub(crate) const RAM_COST: f32 = 3.0;
/// Its most speed when straight at them (m/s), and the braking it plans with (m/s²).
const PURSUE_TOP: f32 = 38.0;
const PURSUE_BRAKE: f32 = 5.0;
/// Blocking: the point ahead of them it makes for (m, and s of their speed).
const BLOCK_AHEAD: f32 = 10.0;
const BLOCK_SECS: f32 = 1.0;
/// A player stopped (slower than this, m/s, this long, s) in a car with a unit within
/// `ARREST_NEAR` m is caught; on foot, a car's robot gets out within `ON_FOOT_NEAR` m.
pub(crate) const STILL_UNDER: f32 = 1.5;
pub(crate) const STILL_FOR: f32 = 2.0;
pub(crate) const ARREST_NEAR: f32 = 16.0;
pub(crate) const ON_FOOT_NEAR: f32 = 10.0;
/// A bike's robot takes a player within this (m) of its side, passing no faster than this (m/s)
/// past them; riding at someone on foot it passes this far (m) to its right of their middle.
pub(crate) const GRAB_REACH: f32 = 1.5;
pub(crate) const GRAB_REL: f32 = 9.0;
const PASS_BESIDE: f32 = 0.9;
/// The room (m) a bike looks for beside them to pass on that side.
const BESIDE_ROOM: f32 = 2.0;
/// Held across a bike or in a police car's seat: E pressed this many times within this long (s)
/// breaks free.
pub(crate) const STRUGGLE_N: usize = 10;
pub(crate) const STRUGGLE_SECS: f32 = 4.0;
/// The body held across a bike: its mass (kg), where it lies (the bike's chassis's frame).
const CARRIED_KG: f32 = 80.0;
pub(crate) const CARRY_AT: Vec3 = Vec3::new(0.0, 0.78, -0.62);
/// Bailing out: within this far (m) and no nearer, at least this fast (m/s), lined up within
/// this (rad), once in a chase at most and with this chance; the gas held this long after (s).
pub(crate) const BAIL_NEAR: f32 = 10.0;
pub(crate) const BAIL_FAR: f32 = 32.0;
pub(crate) const BAIL_FROM: f32 = 8.0;
/// and no faster than this (m/s): jumping out at 15 m/s wrecked it on the road (its head's jolt
/// past `trooper::HEAD_KILL`), so a car that means to bail slows to it as it closes.
pub(crate) const BAIL_MOST: f32 = 11.0;
pub(crate) const BAIL_AIM: f32 = 0.12;
pub(crate) const BAIL_CHANCE: f32 = 0.5;
pub(crate) const BAIL_RUN: f32 = 2.5;
/// Taking a prisoner to the base, its most speed (m/s).
const TRANSPORT_CRUISE: f32 = 11.0;
/// and into corners (m/s): at its own 6 m/s round a left turn, opened up out of it, it met a post
/// at 42 km/h and the prisoner died.
const TRANSPORT_CORNER: [(f32, f32); 2] = [(35.0, 4.5), (12.0, 7.0)];
/// At the base: where a prisoner is let out (m inside the north yard's gate).
const DROP_IN: f32 = 12.0;
/// and the drop, this far (m) out from the first cell's front into the yard.
const DROP_OUT: f32 = 6.0;
/// Held still this long (s) within this of the drop (m), it lets its prisoner out where it is.
const DROP_HELD: f32 = 2.0;
/// Its wheel in the yard: this share of its lock a radian off the way to the drop.
const YARD_STEER: f32 = 2.0;
const DROP_NEAR: f32 = 12.0;
/// Termination: the most cabs and city trucks taken over for one target, and how far off (m).
pub(crate) const HIJACKS: usize = 2;
pub(crate) const HIJACK_FAR: f32 = 250.0;
/// A thing thrown by a player counts against a robot it comes within this (m) of, this long (s)
/// after it was thrown, moving at least this fast (m/s).
const THROWN_NEAR: f32 = 0.6;
const THROWN_SECS: f32 = 3.0;
const THROWN_FAST: f32 = 3.0;
/// How often a unit looks for whom it can see (ticks).
const SEE_EVERY: u64 = 6;

/// What a unit is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Job {
    /// About its own business: to a place across town.
    Business,
    /// After a wanted player.
    Chase { who: u32 },
    /// Its robot out on foot (a trooper of `Duty::Police { unit }`).
    Out,
    /// Taking a prisoner to the base: in its passenger seat, or held across its bike.
    Transport { who: u32 },
    /// Its robot jumped out at speed (since the tick): its gas held and its wheel where it was for
    /// `BAIL_RUN` s, then let go.
    Bailed { since: u64, steer: f32 },
}

/// A player held across a bike: who, the body welded on, its object, the weld.
pub(crate) struct Carry {
    pub(crate) who: u32,
    pub(crate) body: BodyId,
    pub(crate) obj: usize,
    pub(crate) weld: Option<ConstraintId<FixedConstraint>>,
    pub(crate) since: u64,
}

/// A cybercab or a city truck driven at a target in termination.
pub(crate) struct Hijack {
    pub(crate) slot: usize,
    pub(crate) who: u32,
    pub(crate) since: u64,
    driver: Driver,
    planned_to: Option<Vec3>,
}

/// A police car or a police motorbike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Car,
    Bike,
}

/// What a unit does about something in its way (`way_ahead`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Way {
    /// Straight through: cheaper than going round.
    Through,
    /// Round on its side (+1 its left, −1 its right), passing `at`.
    Round { side: f32, at: Vec3 },
    /// No room to pass and too dear to hit: braked to follow.
    Brake,
}

/// One police car or motorbike and its robot.
pub(crate) struct Unit {
    pub(crate) kind: Kind,
    pub(crate) model: &'static str,
    pub(crate) slot: Option<usize>,
    pub(crate) chassis: Option<BodyId>,
    /// Its drawn robot's id (a car's), while at the wheel.
    pub(crate) robot: Option<u16>,
    pub(crate) driver: Driver,
    /// Its vehicle wrecked, taken or gone since the tick (made again after `GONE_FOR` s).
    pub(crate) gone: Option<u64>,
    /// Where it is driving to.
    pub(crate) to: Option<Vec3>,
    pub(crate) job: Job,
    /// Chasing by the roads: where it planned to.
    planned_to: Option<Vec3>,
    /// The player it holds (in its seat, or across its bike), and one held across its bike.
    pub(crate) custody: Option<u32>,
    pub(crate) carry: Option<Carry>,
    /// Its prisoner's E presses (the struggle).
    pub(crate) presses: Vec<u64>,
    /// Its target seen stopped since the tick; when it last saw its target.
    still_since: Option<u64>,
    pub(crate) seen_at: u64,
    /// Whether it may bail out in this chase (drawn at the chase's start).
    pub(crate) may_bail: bool,
    /// Its chassis's velocity last tick (a hit on it), and stopped at the base's drop.
    vel_was: Vec3,
    dropped: bool,
    /// Its bike lying since the tick; its motor not running since the tick.
    down_since: Option<u64>,
    dead_since: Option<u64>,
    /// What it does about what is in its way, until the tick it looks again.
    pub(crate) way: Option<(Way, u64)>,
    /// For the measures: how far it has driven (m), places reached, and what it met in its way:
    /// gone through, gone round, braked for.
    pub(crate) driven: f32,
    pub(crate) reached: u32,
    pub(crate) throughs: u32,
    pub(crate) rounds: u32,
    pub(crate) brakes: u32,
    /// Times its bike was stood up again after a fall, and walked back from where it was stuck.
    pub(crate) bike_ups: u32,
    pub(crate) bike_backs: u32,
    /// Its robot drawn at its controls (`police_pose`): the base robots' own body's objects, posed.
    pub(crate) shown: Vec<usize>,
    /// Straight at its target and held still with the gas on since the tick.
    pushing_since: Option<u64>,
}

/// What the robots' traffic keeps.
#[derive(Default)]
pub(crate) struct Police {
    /// Whether the game makes them: a server does; a test's game only if it sets this.
    pub(crate) on: bool,
    pub(crate) made: bool,
    pub(crate) units: Vec<Unit>,
    pub(crate) roads: Roads,
    /// Robots pulled out, and gone home.
    pub(crate) pulled: u32,
    pub(crate) home: u32,
    pub(crate) hijacks: Vec<Hijack>,
    /// Things players threw lately (the body, who, the tick), to count as an attack on a robot.
    pub(crate) thrown: Vec<(BodyId, u32, u64)>,
    /// What happened (the tick, who, what), for the tests and the log.
    pub(crate) log: Vec<(u64, u32, String)>,
    /// Counted: caught in a car, seated, bike grabs, struggles free, bail-outs, rams on a police
    /// vehicle, things thrown at a robot, cabs and trucks taken over.
    pub(crate) arrests: u32,
    pub(crate) seated: u32,
    pub(crate) grabs: u32,
    pub(crate) freed: u32,
    pub(crate) bails: u32,
    pub(crate) rammed: u32,
    pub(crate) pelted: u32,
    pub(crate) hijacked: u32,
    /// For tests: no unit bails out, or every unit bails when it may; units chase only (no catch by
    /// car, no grab).
    pub(crate) no_bail: bool,
    pub(crate) always_bail: bool,
    pub(crate) chase_only: bool,
    /// For a test: how many cars and bikes (else `PLAY_POLICE`, else `CARS` and `BIKES`).
    pub(crate) want: Option<(usize, usize)>,
    /// For pictures: the scene (`PLAY_POLICE_DEMO`), when its clock started, whether done.
    pub(crate) demo: Option<String>,
    pub(crate) demo_join: Option<u64>,
    pub(crate) demo_done: bool,
}

impl Police {
    fn note(&mut self, tick: u64, who: u32, what: impl Into<String>) {
        let what = what.into();
        println!(
            "play: police t={:.1}: player {who}: {what}",
            tick as f32 * DT
        );
        self.log.push((tick, who, what));
    }

    /// Whether `slot` is a cab or a truck taken over in termination.
    pub(crate) fn hijacked(&self, slot: usize) -> bool {
        self.hijacks.iter().any(|h| h.slot == slot)
    }

    /// The unit whose vehicle is in `slot`.
    pub(crate) fn unit_of(&self, slot: usize) -> Option<usize> {
        self.units
            .iter()
            .position(|u| u.slot == Some(slot) && u.gone.is_none())
    }
}

/// A number from 0 to 1 for unit `n` at `tick` (`salt` for each thing it picks): the same each run.
fn roll(tick: u64, n: usize, salt: u64) -> f32 {
    crate::cab::roll(tick, n as u64 + 1000, salt)
}

/// Whether `model` is the police's (its light bar, its siren on L): the police car, the police
/// roadster, the police cyber truck.
pub(crate) fn is_police_model(model: &str) -> bool {
    model == "police" || model == crate::roadster::POLICE || model == CYBER
}

fn wrap(mut a: f32) -> f32 {
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

/// Its rider panels black and its head gunmetal: a black robot on a police bike.
fn robot_rider(file: &mut VehicleFile) {
    for p in file.panels.iter_mut() {
        if matches!(p.id.as_str(), "rider" | "rider_legs" | "rider_head") {
            p.colour = RIDER_UNSEEN.into();
        }
    }
}

/// A police bike's rider panels' colour: never drawn, the robot's own body drawn astride over them
/// (`police_pose`; the owner, 2026-11-18: "we should always see the real player, and what the
/// player is doing").
pub(crate) const RIDER_UNSEEN: &str = "unseen";

/// A robot astride a police motorbike posed `bike` (its chassis's centre and turn): `seated`'s pose
/// with the thighs forward round the tank, the knees bent back to the pegs and the trunk leaned to
/// the bars, its hips over the saddle; the robot's own skeleton (`spec`). The numbers are the
/// motorbike's rider's in D-192's `astride` (branch riders), not yet in this one.
fn robot_astride(spec: &h::Spec, stand: &[f32], bike: (Vec3, Quat)) -> Vec<(Vec3, Quat)> {
    let (c, r) = bike;
    let mut pose = seated(stand);
    for (thigh, shin, out) in [
        (h::THIGH_L, h::SHIN_L, 1.0f32),
        (h::THIGH_R, h::SHIN_R, -1.0),
    ] {
        set_joint(&mut pose, thigh, 0, ASTRIDE_THIGH);
        set_joint(&mut pose, thigh, 2, out * ASTRIDE_SPREAD);
        set_joint(&mut pose, shin, 0, ASTRIDE_KNEE);
    }
    set_joint(&mut pose, h::ABDOMEN, 0, ASTRIDE_LEAN * 0.6);
    set_joint(&mut pose, h::CHEST, 0, ASTRIDE_LEAN * 0.4);
    let root = c + r * ASTRIDE_HIPS - r * spec.parts[h::PELVIS].centre;
    puppet_pose(spec, root, r, &pose, false)
}
/// A robot at a car's wheel seated `seat` (`seats::seated_body`'s sitting for a `model`), its
/// elbows in: its shoulders are wider than a player's, and the seated pose's arms put its hand
/// through the door.
fn robot_seated(
    spec: &h::Spec,
    stand: &[f32],
    seat: (Vec3, Quat),
    model: &str,
) -> Vec<(Vec3, Quat)> {
    let (c, r) = seat;
    let s = seats::sit(model);
    let mut pose = seats::seated_as(stand, s);
    set_joint(&mut pose, h::UPPER_ARM_L, 2, ROBOT_ELBOWS_IN);
    set_joint(&mut pose, h::UPPER_ARM_R, 2, -ROBOT_ELBOWS_IN);
    let hips = c + r * Vec3::new(0.0, 0.12 - DRIVER_HALF[1] - s.drop, s.ahead);
    let facing = r * Quat::from_rotation_x(-s.recline);
    puppet_pose(spec, hips, facing, &pose, false)
}
const ROBOT_ELBOWS_IN: f32 = 0.15;
const ASTRIDE_HIPS: Vec3 = Vec3::new(0.0, 0.40, -0.18);
const ASTRIDE_THIGH: f32 = -1.15;
const ASTRIDE_SPREAD: f32 = 0.22;
const ASTRIDE_KNEE: f32 = -1.9;
const ASTRIDE_LEAN: f32 = 0.7;

/// A joint axis of `pose` set to `radians`, within its bounds.
fn set_joint(pose: &mut [f32], part: usize, axis: usize, radians: f32) {
    use lab::motion::{slot, unspan};
    let (at, kind) = slot(part);
    let bounds = match kind {
        h::JointKind::Hinge { min, max, .. } => (min, max),
        h::JointKind::Free { bounds } => bounds[axis],
    };
    if let Some(v) = pose.get_mut(at + axis) {
        *v = unspan(radians.clamp(bounds.0, bounds.1), bounds);
    }
}

/// A player held across a police bike posed `bike` (D-191's addition, the owner's rule of
/// 2026-11-18): their own body face down over the bike behind its robot, the hips on top, the
/// trunk and arms hanging down its left side and the legs its right (`DRAPE` below the level each);
/// struggling (E pressed within `STRUGGLE_SHOW` s), the legs kick, the arms flail and the trunk
/// heaves up, at `t` s.
fn draped_body(
    spec: &h::Spec,
    stand: &[f32],
    bike: (Vec3, Quat),
    struggling: bool,
    t: f32,
) -> Vec<(Vec3, Quat)> {
    let (c, r) = bike;
    let mut pose = stand.to_vec();
    let w = if struggling { 1.0 } else { 0.0 };
    for (n, (thigh, shin)) in [(h::THIGH_L, h::SHIN_L), (h::THIGH_R, h::SHIN_R)]
        .into_iter()
        .enumerate()
    {
        let ph = t * KICK_RATE + n as f32 * std::f32::consts::PI;
        set_joint(&mut pose, thigh, 0, -2.0 * DRAPE + w * 0.35 * ph.sin());
        set_joint(
            &mut pose,
            shin,
            0,
            -0.35 - w * 0.6 * (0.5 + 0.5 * (ph * 1.3).sin()),
        );
    }
    let ph = t * KICK_RATE * 0.8;
    set_joint(
        &mut pose,
        h::UPPER_ARM_L,
        1,
        -0.2 - w * 0.9 * (0.5 + 0.5 * ph.sin()),
    );
    set_joint(
        &mut pose,
        h::UPPER_ARM_R,
        1,
        0.2 + w * 0.9 * (0.5 + 0.5 * (ph + 1.7).sin()),
    );
    set_joint(
        &mut pose,
        h::FOREARM_L,
        0,
        -0.3 - w * 0.7 * (0.5 + 0.5 * (ph * 1.4).sin()),
    );
    set_joint(
        &mut pose,
        h::FOREARM_R,
        0,
        -0.3 - w * 0.7 * (0.5 + 0.5 * (ph * 1.4 + 1.0).sin()),
    );
    set_joint(
        &mut pose,
        h::ABDOMEN,
        0,
        -w * 0.35 * (0.5 + 0.5 * (ph * 1.1).sin()),
    );
    // (its frame: up its trunk down the bike's left at `DRAPE` below level, its face to the road)
    let side = r * Vec3::X;
    let up = r * Vec3::Y;
    let trunk = (side * DRAPE.cos() - up * DRAPE.sin()).normalize();
    let face = (-side * DRAPE.sin() - up * DRAPE.cos()).normalize();
    let across = trunk.cross(face).normalize();
    let turn = Quat::from_mat3(&glam::Mat3::from_cols(across, trunk, face));
    let mut posed = puppet_pose(spec, c, turn, &pose, false);
    if posed.len() <= h::PELVIS {
        return posed;
    }
    // (its hips over the saddle behind the robot)
    let hips = c + r * (CARRY_AT + Vec3::Y * 0.12);
    let off = hips - posed[h::PELVIS].0;
    for p in &mut posed {
        p.0 += off;
    }
    posed
}
/// How far below level its trunk and its legs hang either side (rad), how fast a struggle kicks
/// (rad/s), and how long after an E press it is seen struggling (s).
const DRAPE: f32 = 0.7;
const KICK_RATE: f32 = 14.0;
pub(crate) const STRUGGLE_SHOW: f32 = 0.45;

/// The police bikes' paint.
pub(crate) const BIKE_PAINT: &str = "#202020";

impl Game {
    /// How many police cars and bikes the game makes (`PLAY_POLICE=cars,bikes`).
    pub(crate) fn police_wanted(&self) -> (usize, usize) {
        if let Some(w) = self.police.want {
            return w;
        }
        if let Ok(s) = std::env::var("PLAY_POLICE") {
            let mut it = s.split(',').map(|x| x.trim().parse::<usize>().unwrap_or(0));
            return (it.next().unwrap_or(0), it.next().unwrap_or(0));
        }
        (CARS, BIKES)
    }

    /// The robots' cars and bikes, at the end of the first step after the base (D-191): every body
    /// made before is made as it was.
    pub(crate) fn make_police(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.police.made || !self.police.on || std::env::var_os("PLAY_NO_POLICE").is_some() {
            return Ok(());
        }
        self.police.made = true;
        self.police.demo = std::env::var("PLAY_POLICE_DEMO").ok();
        self.police.roads = Roads::whole(&self.city, crate::cab::HIGHWAY);
        let (cars, bikes) = self.police_wanted();
        for n in 0..cars + bikes {
            let kind = if n < cars { Kind::Car } else { Kind::Bike };
            let mut driver = Driver::whole(Goal::Halt, CRUISE, TOP, KEEP, CORNER, 71 + n as u32);
            // (the dead in the road driven over, as the cabs drive over them, D-148's addition)
            driver.through_dead = true;
            self.police.units.push(Unit {
                kind,
                model: "police",
                slot: None,
                chassis: None,
                robot: None,
                driver,
                gone: None,
                to: None,
                job: Job::Business,
                planned_to: None,
                custody: None,
                carry: None,
                presses: Vec::new(),
                still_since: None,
                seen_at: 0,
                may_bail: false,
                vel_was: Vec3::ZERO,
                dropped: false,
                down_since: None,
                dead_since: None,
                way: None,
                driven: 0.0,
                reached: 0,
                throughs: 0,
                rounds: 0,
                brakes: 0,
                bike_ups: 0,
                bike_backs: 0,
                shown: Vec::new(),
                pushing_since: None,
            });
            let (at, heading) = self.police_start(n, false);
            self.make_unit(n, at, heading)?;
        }
        println!("play: the robots' traffic: {cars} police cars and {bikes} police motorbikes");
        Ok(())
    }

    /// Where unit `n` is made: on a street's lane in the town (the roads' town part, no highway), at
    /// a stretch drawn from `n` (and from the tick when `away`, then out of every player's sight
    /// and `MAKE_AWAY` m from them, clear of every vehicle); the place and its heading (degrees).
    pub(crate) fn police_start(&self, n: usize, away: bool) -> (Vec3, f32) {
        let r = &self.police.roads;
        let edges: Vec<usize> = (0..r.edges.len())
            .filter(|&e| r.edges[e][0] < r.patrolled && r.edges[e][1] < r.patrolled)
            .filter(|&e| r.speed.get(e).is_none_or(|s| s.is_none()))
            .filter(|&e| r.nodes[r.edges[e][0]].distance(r.nodes[r.edges[e][1]]) > 40.0)
            .collect();
        if edges.is_empty() {
            return (Vec3::from(self.city.spawn), 0.0);
        }
        let players: Vec<Vec3> = (0..self.players.len())
            .filter_map(|k| self.base_player_at(k))
            .collect();
        let salt = if away { self.tick } else { 0 };
        let place = |e: usize| -> Option<(Vec3, Vec3)> {
            let [a, b] = r.edges[e];
            let lane = r.lane(&[a, b], KEEP);
            let (p0, p1) = (*lane.first()?, *lane.last()?);
            Some((
                p0 + (p1 - p0) * 0.45,
                (p1 - p0).with_y(0.0).normalize_or_zero(),
            ))
        };
        for tries in 0..60u64 {
            let k = roll(salt + tries * 7919, n, 3);
            let e = edges[((k * edges.len() as f32) as usize).min(edges.len() - 1)];
            let Some((at, way)) = place(e) else {
                continue;
            };
            let clear = self.vehs.iter().all(|v| {
                self.world.body(v.built.chassis).is_err()
                    || self
                        .body_at(v.built.chassis)
                        .with_y(0.0)
                        .distance(at.with_y(0.0))
                        > 9.0
            });
            if !clear {
                continue;
            }
            if away
                && players.iter().any(|p| {
                    p.distance(at) < MAKE_AWAY
                        || (p.distance(at) < SEE_FAR
                            && self.clear_line(*p + Vec3::Y * 1.5, at + Vec3::Y * 1.2))
                })
            {
                continue;
            }
            return (at, way.x.atan2(way.z).to_degrees());
        }
        let (at, way) =
            place(edges[n % edges.len()]).unwrap_or((Vec3::from(self.city.spawn), Vec3::Z));
        (at, way.x.atan2(way.z).to_degrees())
    }

    /// Whether nothing static stands between `a` and `b`.
    pub(crate) fn clear_line(&self, a: Vec3, b: Vec3) -> bool {
        let d = b - a;
        if d.length() < 0.01 {
            return true;
        }
        let statics = [oxijolt::ObjectLayer::NON_MOVING];
        let ray = oxijolt::RayCast::new(v3(a), d.into());
        self.world
            .cast_ray(&ray, &QueryFilter::new().object_layers(&statics))
            .ok()
            .flatten()
            .is_none()
    }

    /// Unit `n`'s vehicle made at `at` facing `heading` (degrees), running, in first, its robot at
    /// the wheel (a car's drawn, a bike's its rider panels), off to a place across town.
    pub(crate) fn make_unit(
        &mut self,
        n: usize,
        at: Vec3,
        heading: f32,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let kind = self.police.units[n].kind;
        let model: &'static str = match kind {
            Kind::Bike => "motorbike",
            Kind::Car => match std::env::var("PLAY_POLICE_MODEL") {
                // (for pictures: every police car this model)
                Ok(m) if m == "roadcop" => crate::roadster::POLICE,
                Ok(m) if m == CYBER => CYBER,
                _ => {
                    let k = roll(self.tick, n, 1);
                    if k < RARE {
                        crate::roadster::POLICE
                    } else if k < 2.0 * RARE {
                        CYBER
                    } else {
                        "police"
                    }
                }
            },
        };
        let mut file =
            vehicle::load(&self.root.join(vehicle::model_path(model))).map_err(|e| e.join("; "))?;
        tune(&mut file);
        let paint = match kind {
            Kind::Bike => {
                robot_rider(&mut file);
                Some(BIKE_PAINT.to_string())
            }
            Kind::Car => crate::fastcars::paint_of(model),
        };
        let slot = self.police.units[n].slot.unwrap_or(self.vehs.len());
        if slot < self.vehs.len() && self.standing(slot) {
            self.despawn_vehicle(slot);
        }
        let floor = self.floor_at(at.x, at.z, at.y + 3.0);
        let slot = self.spawn_vehicle(
            model,
            file,
            slot as u32 + 1,
            at.with_y(floor),
            heading,
            kind == Kind::Bike,
            paint,
        )?;
        let v = &mut self.vehs[slot];
        v.ign.run = ignition::Run::On;
        v.ign.parked = false;
        self.set_gear(slot, 1);
        let chassis = self.vehs[slot].built.chassis;
        let robot = (kind == Kind::Car).then(|| self.police_robot_in(slot));
        let u = &mut self.police.units[n];
        u.model = model;
        u.slot = Some(slot);
        u.chassis = Some(chassis);
        u.robot = robot;
        u.gone = None;
        u.to = None;
        u.way = None;
        u.down_since = None;
        u.dead_since = None;
        u.job = Job::Business;
        u.custody = None;
        u.carry = None;
        u.presses.clear();
        u.still_since = None;
        u.dropped = false;
        u.planned_to = None;
        u.driver.cruise = if kind == Kind::Bike {
            BIKE_CRUISE
        } else {
            CRUISE
        };
        u.driver.top = TOP;
        u.driver.corner = if kind == Kind::Bike {
            BIKE_CORNER
        } else {
            CORNER
        };
        u.driver.set(Goal::Halt);
        u.driver.replan();
        println!(
            "play: robots' traffic {n}: a {model} at ({:.0}, {:.0}), slot {slot}",
            at.x, at.z
        );
        Ok(slot)
    }

    /// A black robot drawn at vehicle `slot`'s wheel (D-191, `Role::Police`): its id.
    fn police_robot_in(&mut self, slot: usize) -> u16 {
        let chassis = self.vehs[slot].built.chassis;
        if let Some(i) = self.robots.in_seat(slot) {
            self.robots.list.remove(i);
        }
        let tick = self.tick;
        let i = self.robots.add(
            robot::Mount::Seat { slot, chassis },
            robot::Role::Police,
            tick,
        );
        self.robots.list[i].id
    }

    /// Every tick before the engines are driven: each unit's vehicle still its, where it drives,
    /// what it does about what is in its way, and robots on foot gone home.
    pub(crate) fn police_tick(&mut self) {
        if !self.police.made {
            return;
        }
        if self.police.demo.is_some() {
            self.police_demo();
        }
        let tick = self.tick;
        for u in 0..self.police.units.len() {
            if self.police.units[u].gone.is_none() {
                let ok = self.police.units[u].slot.is_some_and(|s| {
                    s < self.vehs.len()
                        && self.standing(s)
                        && Some(self.vehs[s].built.chassis) == self.police.units[u].chassis
                        && !self.wrecked(s)
                        && !self.vehs[s].burning
                });
                if !ok {
                    self.unit_lost(u, "wrecked or gone");
                }
            }
            if let Some(since) = self.police.units[u].gone
                && (tick - since) as f32 * DT >= GONE_FOR
                && self.police_trooper(u).is_none()
            {
                // (its old vehicle, if a player has it or someone may see it go, stays: a new
                // slot; else it goes as the new one is made)
                if let Some(s) = self.police.units[u].slot
                    && s < self.vehs.len()
                    && self.standing(s)
                {
                    let at = self.body_at(self.vehs[s].built.chassis);
                    let seen = (0..self.players.len())
                        .filter_map(|k| self.base_player_at(k))
                        .any(|p| {
                            p.distance(at) < MAKE_AWAY
                                || (p.distance(at) < SEE_FAR
                                    && self.clear_line(p + Vec3::Y * 1.5, at + Vec3::Y * 1.2))
                        });
                    if self.vehs[s].driver.is_some() || seen {
                        self.police.units[u].slot = None;
                    }
                }
                let (at, heading) = self.police_start(u, true);
                if let Err(e) = self.make_unit(u, at, heading) {
                    eprintln!("play: robots' traffic {u}: {e}");
                    self.police.units[u].gone = Some(tick);
                }
            }
        }
        // ---- what is done to them: a police vehicle rammed, a thing thrown at a robot
        self.police_rams();
        self.police_pelted();
        // ---- whom they answer: every unit about its business after the nearest wanted player;
        // one that sees its target keeps them wanted
        self.police_assign();
        // ---- termination: cabs and city trucks taken over
        self.hijack_tick();
        for u in 0..self.police.units.len() {
            self.unit_tick(u);
        }
        // robots pulled out, walking home: gone home once nobody is near
        if tick % 30 == 0 {
            let mut t = self.troopers.list.len();
            while t > 0 {
                t -= 1;
                let Some((Duty::Police { unit }, task)) = self.troopers.list[t]
                    .brain
                    .as_deref()
                    .map(|b| (b.duty, b.task))
                else {
                    continue;
                };
                // (its unit's vehicle still waiting for it: not gone home)
                if self
                    .police
                    .units
                    .get(unit)
                    .is_some_and(|x| x.job == Job::Out && x.gone.is_none())
                    || !matches!(task, Task::Duty | Task::Back)
                {
                    continue;
                }
                let at = self.body_at(self.troopers.list[t].body.parts[h::PELVIS]);
                let near = (0..self.players.len())
                    .filter_map(|k| self.base_player_at(k))
                    .any(|p| p.distance(at) < crate::base::REST_FAR);
                if !near {
                    let tr = self.troopers.list.remove(t);
                    let _ = self.world.remove_ragdoll(tr.body.id);
                    for o in tr.objs {
                        self.remove_obj(o);
                    }
                    self.police.home += 1;
                    println!("play: robots' traffic: a robot gone home, nobody near");
                }
            }
        }
    }

    /// After the step, each unit's robot drawn at its controls (D-191's addition; the owner,
    /// 2026-11-18: "we should always see the real player, and what the player is doing (steering,
    /// looking around, holding whatever in their hands, etc)"): the base robots' own body (D-183's
    /// trooper meshes, no physics of their own), seated at a car's wheel as a driver is
    /// (`seats::seated_body`) or astride a bike (`robot_astride`), made as it takes the controls
    /// and gone as it leaves them.
    pub(crate) fn police_pose(&mut self) {
        if !self.police.made {
            return;
        }
        let Ok(spec) = self.trooper_spec(crate::trooper::Kind::Trooper) else {
            return;
        };
        let stand = lab::motion::Clip::Stand.pose(0.0, 0.0);
        for u in 0..self.police.units.len() {
            let un = &self.police.units[u];
            let slot = un.slot.filter(|&s| s < self.vehs.len());
            let posed = match (un.gone, slot, un.kind) {
                (None, Some(s), Kind::Car) if un.robot.is_some() => self
                    .seat_place(s, None)
                    .map(|cr| robot_seated(&spec, &stand, cr, self.vehs[s].model)),
                (None, Some(s), Kind::Bike)
                    if un.job != Job::Out
                        && self.vehs[s].driver.is_none()
                        && self.vehs[s].built.ridden() =>
                {
                    pose(&self.world, self.vehs[s].built.chassis)
                        .map(|cr| robot_astride(&spec, &stand, cr))
                }
                _ => None,
            };
            match posed {
                Some(posed) => {
                    if self.police.units[u].shown.is_empty() {
                        let objs = self.posed_robot_objs(&spec);
                        self.police.units[u].shown = objs;
                    }
                    for (&o, p) in self.police.units[u].shown.iter().zip(posed) {
                        if let Some(ob) = self.objs.get_mut(o) {
                            ob.fixed = Some(p);
                        }
                    }
                }
                None => {
                    for o in std::mem::take(&mut self.police.units[u].shown) {
                        self.remove_obj(o);
                    }
                }
            }
        }
    }

    /// The objects of a robot drawn posed (`police_pose`): each part of the base robots' skeleton
    /// (`spec`) in its own mesh and metal, its eyes dark, no body.
    fn posed_robot_objs(&mut self, spec: &h::Spec) -> Vec<usize> {
        let eyes: Vec<[f32; 3]> = crate::trooper::eye_points(spec)
            .iter()
            .map(|e| e.to_array())
            .collect();
        let mut objs = Vec::with_capacity(spec.parts.len());
        for i in 0..spec.parts.len() {
            let mut colour = json!({"p": spec.parts[i].colour, "part": h::PARTS[i].name, "robot": "police", "kind": "trooper"});
            if i == h::HEAD && !eyes.is_empty() {
                colour["eyes"] = json!(eyes);
                colour["lit"] = json!(false);
            }
            let vis = match self.zrec.mesh_index(spec, i) {
                Some(m) => Vis {
                    kind: "mesh",
                    dims: [m as f32, 0.0, 0.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                },
                None => Vis {
                    kind: "box",
                    dims: [0.05, 0.05, 0.05],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour: {
                        let mut c = colour;
                        c["p"] = json!(6);
                        c
                    },
                },
            };
            let o = self.add_obj(None, None, vec![vis]);
            self.objs[o].mat = "metal";
            objs.push(o);
        }
        objs
    }

    /// Player `k` held across a police bike drawn as their own body draped over it, struggling
    /// while they press E (`draped_body`); none if not so held.
    pub(crate) fn carried_body(
        &self,
        spec: &h::Spec,
        stand: &[f32],
        k: usize,
    ) -> Option<Vec<(Vec3, Quat)>> {
        let id = self.players.get(k)?.id;
        let un = self
            .police
            .units
            .iter()
            .find(|u| u.carry.as_ref().is_some_and(|c| c.who == id))?;
        let slot = un.slot?;
        let cr = pose(&self.world, self.vehs.get(slot)?.built.chassis)?;
        let tick = self.tick;
        let struggling = un
            .presses
            .last()
            .is_some_and(|&p| (tick.saturating_sub(p)) as f32 * DT < STRUGGLE_SHOW);
        Some(draped_body(spec, stand, cr, struggling, tick as f32 * DT))
    }

    /// Unit `u`'s robot out on foot (pulled out), if it is still about.
    pub(crate) fn police_trooper(&self, u: usize) -> Option<usize> {
        self.troopers.list.iter().position(|t| {
            t.brain
                .as_deref()
                .is_some_and(|b| b.duty == Duty::Police { unit: u })
        })
    }

    /// Unit `u` lost its vehicle (`why`): its drawn robot gone with it; made again later.
    fn unit_lost(&mut self, u: usize, why: &str) {
        let tick = self.tick;
        if let Some(id) = self.police.units[u].robot.take()
            && let Some(i) = self.robots.list.iter().position(|r| r.id == id)
        {
            self.robots.list.remove(i);
        }
        self.police.units[u].gone = Some(tick);
        for o in std::mem::take(&mut self.police.units[u].shown) {
            self.remove_obj(o);
        }
        println!("play: robots' traffic {u}: its vehicle {why}");
    }

    /// Unit `u` this tick: its job, and its driver's inputs.
    fn unit_tick(&mut self, u: usize) {
        let tick = self.tick;
        if self.police.units[u].gone.is_some() {
            return;
        }
        let Some(slot) = self.police.units[u].slot else {
            return;
        };
        // (a player at its wheel: theirs; the unit was lost as they took it)
        if self.vehs[slot].driver.is_some() {
            return;
        }
        self.vehs[slot].ign.parked = false;
        let speed = self
            .world
            .body(self.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        self.police.units[u].driven += speed * DT;
        // a prisoner held across its bike: still held
        self.carry_tick(u);
        // its bike down a while: stood up again with its robot on it; its motor dead: lost
        let tick = self.tick;
        if self.police.units[u].kind == Kind::Bike
            && self.police.units[u].job != Job::Out
            && self.vehs[slot].built.ridden()
        {
            let lean = self.vehs[slot].built.lean(&self.world).0;
            if lean.abs() > 0.9 {
                if self.police.units[u].down_since.is_none() {
                    let p = self.body_at(self.vehs[slot].built.chassis);
                    println!(
                        "play: robots' traffic {u}: its bike down at ({:.1}, {:.1}) at {:.1} s, {speed:.1} m/s",
                        p.x,
                        p.z,
                        tick as f32 * DT
                    );
                }
                let since = *self.police.units[u].down_since.get_or_insert(tick);
                if (tick - since) as f32 * DT > BIKE_DOWN && self.police.units[u].carry.is_none() {
                    self.police.units[u].down_since = None;
                    self.police.units[u].bike_ups += 1;
                    if let Err(e) = self.remount_bike(u, slot) {
                        eprintln!("play: robots' traffic {u}: up again: {e}");
                    }
                    return;
                }
            } else {
                self.police.units[u].down_since = None;
            }
        }
        // its bike's robot thrown off it by a crash (its rider's weld gone): the unit lost
        if self.police.units[u].kind == Kind::Bike
            && self.police.units[u].job != Job::Out
            && self.police.units[u].carry.is_none()
            && !self.vehs[slot].built.ridden()
            && self.vehs[slot].built.rider.is_some()
        {
            let p = self.body_at(self.vehs[slot].built.chassis);
            let lean = self.vehs[slot].built.lean(&self.world).0;
            println!(
                "play: robots' traffic {u}: its bike's robot thrown off at ({:.1}, {:.1}), {speed:.1} m/s, leaning {lean:.2}, {:?}",
                p.x, p.z, self.police.units[u].job
            );
            // (it comes off as itself, D-191's addition: the robot on foot where it fell, moving as
            // its rider's panels were, back to its bike to ride on; drawn as its body, not panels)
            let vel = self.vehs[slot]
                .built
                .panels
                .iter()
                .find(|p| p.id == "rider")
                .and_then(|p| self.world.body(p.body).ok())
                .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
            match self.police_out(u, Task::Back, 0.0) {
                Some(t) => {
                    for b in self.troopers.list[t].body.parts.clone() {
                        if let Ok(mut body) = self.world.body_mut(b) {
                            body.set_linear_velocity(vel.into());
                        }
                    }
                }
                None => self.unit_lost(u, "its robot thrown off"),
            }
            return;
        }
        if !self.vehs[slot].ign.running()
            && !matches!(self.vehs[slot].ign.run, ignition::Run::Cranking { .. })
        {
            let since = *self.police.units[u].dead_since.get_or_insert(tick);
            if (tick - since) as f32 * DT > DEAD_MOTOR {
                self.unit_lost(u, "its motor would not start");
                return;
            }
        } else if self.vehs[slot].ign.running() {
            self.police.units[u].dead_since = None;
        }
        match self.police.units[u].job {
            Job::Business => self.unit_business(u, slot),
            Job::Chase { who } => self.unit_chasing(u, slot, who),
            Job::Out => {
                // its robot on foot: the vehicle held; its robot back within reach of its door
                let c = Command {
                    f: -0.6,
                    hb: speed < 0.3,
                    ..Command::default()
                };
                self.unit_command(u, slot, c);
                let Some(t) = self.police_trooper(u) else {
                    // (its robot gone, wrecked on foot or gone home: the vehicle left)
                    self.unit_lost(u, "left without its robot");
                    return;
                };
                let task = self.troopers.list[t].brain.as_deref().map(|b| b.task);
                let up = self.troopers.list[t].life == Life::Up;
                let near = self.police_door(u).is_some_and(|d| {
                    self.body_at(self.troopers.list[t].body.parts[h::PELVIS])
                        .with_y(0.0)
                        .distance(d.with_y(0.0))
                        < BOARD
                });
                if up && near && matches!(task, Some(Task::Duty) | Some(Task::Back)) {
                    self.police_in(u);
                    match self.police.units[u].custody {
                        Some(who) => {
                            self.police.units[u].job = Job::Transport { who };
                            self.police.units[u].dropped = false;
                            self.police.units[u].planned_to = None;
                        }
                        None => self.unit_about(u),
                    }
                }
            }
            Job::Transport { who } => self.unit_transport(u, slot, who),
            Job::Bailed { since, steer } => {
                let secs = (tick - since) as f32 * DT;
                let c = if secs < BAIL_RUN {
                    Command {
                        f: 1.0,
                        s: steer,
                        ..Command::default()
                    }
                } else {
                    Command::default()
                };
                self.auto_command(slot, c);
                if secs >= BAIL_RUN && speed < 0.5 {
                    self.police.units[u].job = Job::Out;
                }
            }
        }
    }

    /// Unit `u` about its own business: to a place far across town, another once there (or stuck
    /// long), by the roads.
    fn unit_business(&mut self, u: usize, slot: usize) {
        let Some(p) = self
            .world
            .body(self.vehs[slot].built.chassis)
            .ok()
            .map(|b| Vec3::from(b.position()))
        else {
            return;
        };
        let un = &self.police.units[u];
        if un.to.is_none() || un.driver.arrived || un.driver.stuck > 20.0 {
            if un.driver.arrived {
                self.police.units[u].reached += 1;
            }
            let to = self.police_place(u, p);
            let un = &mut self.police.units[u];
            un.to = Some(to);
            un.driver.set(Goal::To(to));
        }
        let c = self.road_command(u, slot);
        // held where it stands with nowhere to go (off its roads after a knock, its way planned
        // from nowhere): backed off a little and another place picked
        let tick = self.tick;
        let speed = self
            .world
            .body(self.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        if speed < 0.3 && c.f < 0.0 && !self.police.units[u].driver.backing() {
            let since = *self.police.units[u].still_since.get_or_insert(tick);
            if (tick - since) as f32 * DT > 5.0 {
                self.police_back_off(u, slot);
                let un = &mut self.police.units[u];
                un.to = None;
                un.still_since = None;
            }
        } else {
            self.police.units[u].still_since = None;
        }
        self.unit_command(u, slot, c);
    }

    /// Unit `u` backs `BACK_BY` m straight back from where it stands (its rear axle's line), then
    /// goes on to where it was going.
    fn police_back_off(&mut self, u: usize, slot: usize) {
        let Some((p, r)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        // (a bike has no reverse: its robot walks it back a step and turns it to its way, as a
        // rider's feet walk a bike back, D-85; here done at once)
        if self.police.units[u].kind == Kind::Bike {
            let f = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
            let back = p - f * BIKE_BACK;
            let to = self.police.units[u]
                .driver
                .path()
                .iter()
                .find(|q| q.with_y(0.0).distance(back.with_y(0.0)) > 6.0)
                .copied();
            let face = to.map(|q| (q - back).with_y(0.0).normalize_or(f));
            if let Err(e) = self.remount_bike_at(u, slot, Some((back, face.unwrap_or(f)))) {
                eprintln!("play: robots' traffic {u}: walked back: {e}");
            }
            self.police.units[u].bike_backs += 1;
            return;
        }
        let f = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
        let w = &self.vehs[slot].file.wheels;
        let rear = p + f * (-w.wheelbase / 2.0 + w.offset);
        self.police.units[u]
            .driver
            .back_off(vec![rear, rear - f * BACK_BY]);
    }

    /// Unit `u` back about its business, its siren off.
    fn unit_about(&mut self, u: usize) {
        let un = &mut self.police.units[u];
        un.job = Job::Business;
        un.planned_to = None;
        un.still_since = None;
        un.dropped = false;
        un.to = None;
        let bike = un.kind == Kind::Bike;
        un.driver.cruise = if bike { BIKE_CRUISE } else { CRUISE };
        un.driver.top = TOP;
        un.driver.corner = if bike { BIKE_CORNER } else { CORNER };
        if let Some(slot) = un.slot
            && let Some(v) = self.vehs.get_mut(slot)
        {
            v.siren = false;
        }
    }

    /// Unit `u`'s inputs `c` handed over (a bike's wheel as the lean its rider asks for).
    fn unit_command(&mut self, u: usize, slot: usize, mut c: Command) {
        if self.police.units[u].kind == Kind::Bike {
            c.s = self.bike_lean(slot, c.s);
            // (over in a turn, off the gas: opened up it runs wide and falls)
            let lean = self.vehs[slot].built.lean(&self.world).0;
            if lean.abs() > BIKE_LEAN_EASE {
                c.f = c.f.min(BIKE_LEAN_GAS);
            }
            // (and off the brake: braked hard over in a slow turn it went down, 0.76 rad over at
            // 1.1 m/s)
            if lean.abs() > BIKE_LEAN_BRAKE {
                c.f = c.f.max(-BIKE_BRAKE_LEANING);
            }
            let speed = self
                .world
                .body(self.vehs[slot].built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
            if lean.abs() > BIKE_LEAN_SLOW && speed > BIKE_TURN_FAST {
                c.f = c.f.min(-BIKE_BRAKE_LEANING);
            }
        } else if self.vehs[slot].file.engine.electric {
            // (an electric's whole torque at once: the police roadster's 1,000 kW, opened up out of
            // a corner at 7 m/s, ran it wide into a lamp's post; about its business it drives as a
            // car does)
            c.f = c.f.min(ELECTRIC_GAS);
        }
        // (its robot's pedals and wheel move it without a contact: woken if it slept at rest, D-168;
        // on a server a police bike made before anyone came stood asleep where it was made, its
        // gas on, through a whole chase)
        if (c.f != 0.0 || c.s != 0.0)
            && self
                .world
                .body(self.vehs[slot].built.chassis)
                .is_ok_and(|b| !b.is_active())
        {
            self.wake_whole(slot);
        }
        if self.tick % 30 == 0 && std::env::var_os("POLICE_TRACE").is_some() {
            let v = &self.vehs[slot];
            let (p, up, speed) =
                self.world
                    .body(v.built.chassis)
                    .map_or((Vec3::ZERO, 0.0, 0.0), |b| {
                        (
                            Vec3::from(b.position()),
                            (Quat::from(b.rotation()) * Vec3::Y).y,
                            Vec3::from(b.linear_velocity()).length(),
                        )
                    });
            let lean = if v.file.kind == "bike" {
                v.built.lean(&self.world).0
            } else {
                0.0
            };
            println!(
                "POLICE TRACE t={:.1} unit {u} {:?} at ({:.1}, {:.1}) {speed:.1} m/s up {up:.2} lean {lean:.2} f {:.2} s {:.2} gear {} goal {:?} stuck {:.1} ahead {:?}",
                self.tick as f32 * DT,
                self.police.units[u].job,
                p.x,
                p.z,
                c.f,
                c.s,
                v.gear,
                self.police.units[u].driver.goal,
                self.police.units[u].driver.stuck,
                self.police.units[u].driver.ahead.map(|a| (a.what, a.dist))
            );
        }
        self.auto_command(slot, c);
    }

    /// Unit `u` driven by the roads to its driver's goal, through or round what is in its way.
    fn road_command(&mut self, u: usize, slot: usize) -> Command {
        let tick = self.tick;
        let Some((p, rot, vel)) = self
            .world
            .body(self.vehs[slot].built.chassis)
            .ok()
            .map(|b| {
                (
                    Vec3::from(b.position()),
                    Quat::from(b.rotation()),
                    Vec3::from(b.linear_velocity()),
                )
            })
        else {
            return Command::default();
        };
        // stopped against something with the gas on: backed off a little, then on (a corner cut
        // into a post, a car's nose against a wall)
        if self.police.units[u].driver.stuck > STUCK_BACK && !self.police.units[u].driver.backing()
        {
            self.police_back_off(u, slot);
            self.police.units[u].driver.stuck = 0.0;
        }
        // (backing, and blocked or stuck behind too: on from where it is)
        if self.police.units[u].driver.backing()
            && (self.police.units[u].driver.blocked() > STUCK_BACK
                || self.police.units[u].driver.stuck > STUCK_BACK)
        {
            self.police.units[u].driver.stop_backing();
            self.police.units[u].driver.stuck = 0.0;
        }
        let roads = std::mem::take(&mut self.police.roads);
        let mut d = std::mem::replace(
            &mut self.police.units[u].driver,
            Driver::new(Goal::Halt, 1.0, 1.0, 1),
        );
        let mut c = self.auto_drive(slot, &mut d, &roads);
        self.police.units[u].driver = d;
        self.police.roads = roads;
        // through or round
        if tick % LOOK_EVERY == u as u64 % LOOK_EVERY {
            let way = self.way_ahead(slot, p, rot, vel);
            let was = self.police.units[u].way.map(|w| w.0);
            match way {
                Some(Way::Through) if !matches!(was, Some(Way::Through)) => {
                    self.police.units[u].throughs += 1
                }
                Some(Way::Round { .. }) if !matches!(was, Some(Way::Round { .. })) => {
                    self.police.units[u].rounds += 1
                }
                Some(Way::Brake) if !matches!(was, Some(Way::Brake)) => {
                    self.police.units[u].brakes += 1
                }
                _ => {}
            }
            self.police.units[u].way = way.map(|w| (w, tick + LOOK_EVERY));
        }
        match self.police.units[u].way.map(|w| w.0) {
            Some(Way::Round { side, at }) => {
                // steered at a point past their side, the pedals as the road has them
                let v = &self.vehs[slot];
                let w = &v.file.wheels;
                let base = w.wheelbase.max(0.5);
                let lock = w.steer.to_radians().max(0.05);
                let (lo, hi) = v.bounds;
                let half = lo.x.abs().max(hi.x.abs());
                let fwd = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
                let left = Vec3::new(fwd.z, 0.0, -fwd.x);
                let aim = at + left * side * (half + PASS_GAP);
                let rear = p - fwd * (base / 2.0 - w.offset);
                let to = (aim - rear).with_y(0.0);
                let ld = to.length().max(3.0);
                let alpha = wrap(to.x.atan2(to.z) - fwd.x.atan2(fwd.z));
                let kappa = 2.0 * alpha.sin() / ld;
                c.s = -((base * kappa).atan() / lock).clamp(-1.0, 1.0);
            }
            Some(Way::Brake) => {
                c.f = -1.0;
            }
            _ => {}
        }
        c
    }

    /// A place across town for unit `u` to drive to from `p`: a junction of the town's roads at
    /// least `FAR_OFF` m off, drawn from the tick and the unit.
    fn police_place(&self, u: usize, p: Vec3) -> Vec3 {
        let r = &self.police.roads;
        let n = r.patrolled.min(r.nodes.len()).max(1);
        // (ahead of it where it can: a place behind turned a bike round in the street, wide over
        // the kerb)
        let fwd = self.police.units[u]
            .slot
            .and_then(|s| pose(&self.world, self.vehs[s].built.chassis))
            .map_or(Vec3::Z, |(_, r)| {
                (r * Vec3::Z).with_y(0.0).normalize_or_zero()
            });
        for tries in 0..60u64 {
            let k = roll(self.tick + tries * 104_729, u, 5);
            let i = ((k * n as f32) as usize).min(n - 1);
            let d = (r.nodes[i] - p).with_y(0.0);
            if d.length() >= FAR_OFF && (tries >= 40 || d.normalize_or_zero().dot(fwd) > 0.3) {
                return r.nodes[i];
            }
        }
        r.nodes[(u * 7 + self.tick as usize) % n]
    }

    /// What is in vehicle `slot`'s way (at `p`, turned `rot`, moving `vel`): the nearest player on
    /// foot or standing zombie ahead within its stopping look and its width, and what it does about
    /// them (the module's note); none if nobody.
    pub(crate) fn way_ahead(&self, slot: usize, p: Vec3, rot: Quat, vel: Vec3) -> Option<Way> {
        let v = &self.vehs[slot];
        let fwd = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
        let left = Vec3::new(fwd.z, 0.0, -fwd.x);
        let speed = vel.dot(fwd);
        if speed < 1.0 {
            return None;
        }
        let (lo, hi) = v.bounds;
        let half = lo.x.abs().max(hi.x.abs());
        let nose = hi.z.max(-lo.z);
        let look = nose + (LOOK_MIN).max(speed * LOOK_SECS);
        // (who is ahead: each one's place, its velocity and its mass)
        let mut them: Vec<(Vec3, Vec3, f32)> = Vec::new();
        for k in 0..self.players.len() {
            if self.players[k].mode != Mode::Walk {
                continue;
            }
            if let Some(at) = self.base_player_at(k) {
                them.push((at, self.players[k].vel, PLAYER_MASS));
            }
        }
        for z in &self.zombies {
            if z.gibbed || z.body.parts.is_empty() {
                continue;
            }
            let Ok(b) = self.world.body(z.body.parts[h::PELVIS]) else {
                continue;
            };
            let at = Vec3::from(b.position());
            // (lying, the dead and the downed are driven over as the road's dead are)
            if at.y - self.floor_at(at.x, at.z, at.y + 1.0) < 0.6 {
                continue;
            }
            them.push((at, Vec3::from(b.linear_velocity()), z.body.spec.mass));
        }
        let mut best: Option<(f32, f32, Vec3, Vec3, f32)> = None;
        for (at, tv, m) in them {
            let d = (at - p).with_y(0.0);
            let along = d.dot(fwd);
            let across = d.dot(left);
            if along < 0.0 || along > look || across.abs() > half + LOOK_SIDE {
                continue;
            }
            if (at.y - p.y).abs() > 4.0 {
                continue;
            }
            if best.is_none_or(|b| along < b.0) {
                best = Some((along, across, at, tv, m));
            }
        }
        let (_, across, at, tv, m) = best?;
        let own = self.veh_mass(slot).max(50.0);
        let closing = (speed - tv.dot(fwd)).max(0.0);
        let hit = closing * m / (m + own);
        // room to go round: on the side away from them, nothing static or a vehicle there
        let side = if across > 0.0 { -1.0 } else { 1.0 };
        let room = |side: f32| -> bool {
            let from = p + Vec3::Y * 0.8;
            let out = left * side * (2.0 * half + PASS_GAP);
            let to = at.with_y(from.y) + out;
            let movers = [
                oxijolt::ObjectLayer::NON_MOVING,
                oxijolt::ObjectLayer::MOVING,
            ];
            let own_bodies: Vec<BodyId> = v
                .built
                .panels
                .iter()
                .map(|q| q.body)
                .chain([v.built.chassis])
                .collect();
            let ray = oxijolt::RayCast::new(v3(from), (to - from).into());
            self.world
                .cast_ray(
                    &ray,
                    &QueryFilter::new()
                        .object_layers(&movers)
                        .exclude_bodies(&own_bodies),
                )
                .ok()
                .flatten()
                .is_none()
        };
        let (room_at, side) = if room(side) {
            (true, side)
        } else if room(-side) {
            (true, -side)
        } else {
            (false, side)
        };
        let swerve = if room_at { SWERVE_COST } else { closing };
        if hit < swerve && m < THROUGH_MOST * own {
            Some(Way::Through)
        } else if room_at {
            Some(Way::Round { side, at })
        } else {
            Some(Way::Brake)
        }
    }

    /// A car's wheel `s` (a share of its lock) as a bike's lean (a share of its rider's most): the
    /// lean that holds the turn the wheel would make at its speed (`tan lean = v² κ / g`); at a
    /// walk, with its feet down, the bars as the wheel.
    fn bike_lean(&self, slot: usize, s: f32) -> f32 {
        let v = &self.vehs[slot];
        let speed = self
            .world
            .body(v.built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        let lock = v.file.wheels.steer.to_radians().max(0.05);
        let base = v.file.wheels.wheelbase.max(0.5);
        // (the wheel as a car's turns it: less lock the faster, half at 25 m/s, D-22)
        let k = (s.clamp(-1.0, 1.0) * lock / (1.0 + speed / 25.0)).tan() / base;
        // (the steady lean for that turn, taken in part: the bike turns only once it leans, so
        // the whole of it, asked late, weaved it ±0.45 rad down a straight at 12 m/s)
        let lean = (BIKE_LEAN_GAIN * speed * speed * k / 9.81).atan();
        let most = v
            .file
            .rider
            .as_ref()
            .map_or(40.0, |r| r.max_lean)
            .to_radians();
        let leaning = (lean / most).clamp(-BIKE_LEAN_MOST, BIKE_LEAN_MOST);
        // (its feet as the bike's own rider has them down, D-85's `feet_down`: blended from 1.5 to
        // 3.5 m/s here while the bike took the wish as a lean from 2 m/s, the bars at 1.8 m/s were
        // read as a lean and it fell, 11 times in 240 s among four bikes, each at 1.7 to 2.0 m/s
        // in a corner)
        let feet = vehicle::feet_down(speed);
        leaning * (1.0 - feet) + s * feet
    }

    /// A police vehicle in `slot` taken by player `by` (E at its door, or getting on its bike): its
    /// robot comes out, a trooper (D-183) after whoever pulled it out (D-189: a provocation,
    /// anywhere); done with them it walks home. Whether it was one of theirs.
    pub(crate) fn police_robot_pulled(&mut self, slot: usize, by: Option<u32>) -> bool {
        let Some(u) = self.police.unit_of(slot) else {
            return false;
        };
        // (whoever it held in its seat or across its bike is let go)
        self.police.units[u].custody = None;
        if let Some(c) = self.police.units[u].carry.take() {
            self.carry_free(c, true);
        }
        let task = match by {
            Some(id) if self.base.doomed.contains(&id) => Task::Terminate { who: id },
            Some(id) => Task::Chase { who: id },
            None => Task::Back,
        };
        let t = self.police_out(u, task, 1.5);
        self.police.pulled += 1;
        let at = t.map_or(Vec3::ZERO, |t| {
            self.body_at(self.troopers.list[t].body.parts[h::PELVIS])
        });
        self.event("robot_pulled", at + Vec3::Y, json!({"by": by}));
        println!("play: robots' traffic {u}: its robot pulled out by {by:?}");
        // the vehicle is the player's: the unit is made again later, in another slot
        let tick = self.tick;
        self.police.units[u].gone = Some(tick);
        self.police.units[u].job = Job::Business;
        self.police.units[u].slot = None;
        self.police.units[u].chassis = None;
        if let Some(id) = by {
            let model = self.police.units[u].model;
            self.police.note(
                tick,
                id,
                format!("pulled out the robot of police unit {u} and took its {model}"),
            );
            self.provoke(id, "pulled a robot out and took its vehicle", at);
        }
        true
    }

    /// The vehicle in `slot`'s mass (kg): its chassis's and its panels' as its file has them.
    pub(crate) fn veh_mass(&self, slot: usize) -> f32 {
        let f = &self.vehs[slot].file;
        f.chassis.mass + f.panels.iter().map(|p| p.mass).sum::<f32>()
    }

    /// Unit `u`'s drawn robot's index, while at the wheel.
    fn unit_robot(&self, u: usize) -> Option<usize> {
        let id = self.police.units[u].robot?;
        self.robots.list.iter().position(|r| r.id == id)
    }

    /// Where unit `u`'s robot gets in and out: beside its driver's door (its left) on the ground,
    /// or beside a bike.
    pub(crate) fn police_door(&self, u: usize) -> Option<Vec3> {
        let slot = self.police.units[u].slot?;
        let v = self.vehs.get(slot)?;
        let (p, r) = pose(&self.world, v.built.chassis)?;
        let (lo, hi) = v.bounds;
        let half = lo.x.abs().max(hi.x.abs());
        let along = match self.police.units[u].kind {
            Kind::Car => crate::robot::robot_eye(v).z,
            Kind::Bike => 0.0,
        };
        let at = p + r * Vec3::new(half + DOOR_OUT, 0.0, along);
        Some(at.with_y(self.floor_at(at.x, at.z, p.y + 1.0)))
    }

    /// Unit `u`'s robot out of its vehicle on foot (a trooper with `Duty::Police`), beside its door,
    /// moving as its vehicle moves and `push` m/s out to its side (bailing out at speed it is
    /// thrown), set to `task`. A car's drawn robot leaves its seat; a bike's rider panels come off.
    /// Its index.
    pub(crate) fn police_out(&mut self, u: usize, task: Task, push: f32) -> Option<usize> {
        if let Some(t) = self.police_trooper(u) {
            self.trooper_task(t, task);
            return Some(t);
        }
        let slot = self.police.units[u].slot?;
        let door = self.police_door(u)?;
        let (vel, rot) = {
            let b = self.world.body(self.vehs[slot].built.chassis).ok()?;
            (Vec3::from(b.linear_velocity()), Quat::from(b.rotation()))
        };
        let fwd = rot * Vec3::Z;
        match self.police.units[u].kind {
            Kind::Car => {
                if let Some(i) = self.unit_robot(u) {
                    self.robots.list.remove(i);
                }
                self.police.units[u].robot = None;
            }
            Kind::Bike => self.unseat(slot),
        }
        let t = match self.spawn_trooper_with(
            door + Vec3::Y * 0.02,
            fwd.x.atan2(fwd.z),
            Style::MARCH,
            crate::trooper::Kind::Trooper,
            crate::base::ARMS,
        ) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("play: police: a robot out: {e}");
                return None;
            }
        };
        let out = vel + rot * Vec3::X * push;
        if out.length() > 0.3 {
            for b in self.troopers.list[t].body.parts.clone() {
                if let Ok(mut body) = self.world.body_mut(b) {
                    body.set_linear_velocity(out.into());
                }
            }
        }
        let mut brain = Brain::new(Duty::Police { unit: u });
        brain.task = task;
        self.troopers.list[t].brain = Some(Box::new(brain));
        if !matches!(self.police.units[u].job, Job::Bailed { .. }) {
            self.police.units[u].job = Job::Out;
        }
        let at = self.body_at(self.troopers.list[t].body.parts[h::PELVIS]);
        self.event("police_out", at, json!({"unit": u}));
        Some(t)
    }

    /// Unit `u`'s robot back at its wheel from on foot (its trooper gone into the seat, or onto its
    /// bike).
    fn police_in(&mut self, u: usize) {
        let Some(t) = self.police_trooper(u) else {
            return;
        };
        let Some(slot) = self.police.units[u].slot else {
            return;
        };
        let tr = self.troopers.list.remove(t);
        let _ = self.world.remove_ragdoll(tr.body.id);
        for o in tr.objs {
            self.remove_obj(o);
        }
        match self.police.units[u].kind {
            Kind::Car => {
                let id = self.police_robot_in(slot);
                self.police.units[u].robot = Some(id);
            }
            Kind::Bike => {
                if let Err(e) = self.remount_bike(u, slot) {
                    eprintln!("play: police: back on its bike: {e}");
                }
            }
        }
        if let Some(slot) = self.police.units[u].slot {
            let v = &mut self.vehs[slot];
            v.ign.run = ignition::Run::On;
            v.ign.parked = false;
        }
    }

    /// Unit `u`'s bike in `slot` stood up with its robot on it where it lies (as a player gets on,
    /// the one shortcut D-16 has).
    fn remount_bike(&mut self, u: usize, slot: usize) -> Result<(), Box<dyn std::error::Error>> {
        self.remount_bike_at(u, slot, None)
    }

    /// `remount_bike`, at `at` facing `way` when given.
    fn remount_bike_at(
        &mut self,
        u: usize,
        slot: usize,
        at: Option<(Vec3, Vec3)>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (p, r) = pose(&self.world, self.vehs[slot].built.chassis).ok_or("no bike")?;
        let (p, fwd) = at.unwrap_or((p, r * Vec3::Z));
        let heading = fwd.x.atan2(fwd.z).to_degrees();
        let mut file = vehicle::load(&self.root.join(vehicle::model_path("motorbike")))
            .map_err(|e| e.join("; "))?;
        tune(&mut file);
        robot_rider(&mut file);
        self.despawn_vehicle(slot);
        let floor = self.floor_at(p.x, p.z, p.y + 1.5);
        let slot = self.spawn_vehicle(
            "motorbike",
            file,
            slot as u32 + 1,
            Vec3::new(p.x, floor, p.z),
            heading,
            true,
            Some(BIKE_PAINT.into()),
        )?;
        self.vehs[slot].ign.run = ignition::Run::On;
        self.set_gear(slot, 1);
        self.police.units[u].chassis = Some(self.vehs[slot].built.chassis);
        self.police.units[u].driver.replan();
        Ok(())
    }

    /// Robot `t`'s task set.
    fn trooper_task(&mut self, t: usize, task: Task) {
        if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
            b.task = task;
        }
    }

    /// A police vehicle hit hard by a player's vehicle against it: an attack on the robots (D-189's
    /// provocation, the owner: "attacking them is still punishable").
    fn police_rams(&mut self) {
        for u in 0..self.police.units.len() {
            if self.police.units[u].gone.is_some() {
                continue;
            }
            let Some(slot) = self.police.units[u].slot else {
                continue;
            };
            let Some((p, v)) = self
                .world
                .body(self.vehs[slot].built.chassis)
                .ok()
                .map(|b| (Vec3::from(b.position()), Vec3::from(b.linear_velocity())))
            else {
                continue;
            };
            let was = std::mem::replace(&mut self.police.units[u].vel_was, v);
            if (v - was).length() < 1.2 {
                continue;
            }
            let reach = self.vehs[slot].bounds.1.length();
            let mut by = None;
            for k in 0..self.players.len() {
                let Mode::Drive { veh } = self.players[k].mode else {
                    continue;
                };
                if veh == slot {
                    continue;
                }
                let Ok(b) = self.world.body(self.vehs[veh].built.chassis) else {
                    continue;
                };
                let q = Vec3::from(b.position());
                if q.distance(p) < reach + self.vehs[veh].bounds.1.length() + 0.5 {
                    by = Some(self.players[k].id);
                }
            }
            if let Some(id) = by {
                self.police.rammed += 1;
                let tick = self.tick;
                self.police
                    .note(tick, id, format!("rammed police unit {u}"));
                self.provoke(id, "rammed a robot's vehicle", p);
            }
        }
    }

    /// Player `by` threw `body` (by hand or with the wand): watched a while, to count against a robot
    /// it meets.
    pub(crate) fn police_thrown(&mut self, body: BodyId, by: u32) {
        let tick = self.tick;
        self.police.thrown.retain(|t| t.0 != body);
        self.police.thrown.push((body, by, tick));
    }

    /// A thing a player threw meeting a robot (a black robot on foot, at a police car's wheel or on a
    /// police bike) still moving fast: an attack (the owner: "throwing things at them is considered
    /// an attack").
    fn police_pelted(&mut self) {
        let tick = self.tick;
        self.police
            .thrown
            .retain(|t| ((tick - t.2) as f32 * DT) <= THROWN_SECS);
        if self.police.thrown.is_empty() || tick % 2 != 0 {
            return;
        }
        // the robots' spots: every part of each black robot on foot, each seated robot's eyes, each
        // police bike's rider
        let mut spots: Vec<(Vec3, f32)> = Vec::new();
        for tr in &self.troopers.list {
            for &b in &tr.body.parts {
                spots.push((self.body_at(b), 0.25));
            }
        }
        for u in 0..self.police.units.len() {
            if self.police.units[u].gone.is_some() {
                continue;
            }
            match self.police.units[u].kind {
                Kind::Car => {
                    if let Some(i) = self.unit_robot(u)
                        && let Some((eye, rot)) = self.robot_frame(i)
                    {
                        spots.push((eye + rot * crate::robot::HEAD_AT, crate::robot::HEAD_R));
                        spots.push((eye + rot * crate::robot::TORSO[1], crate::robot::TORSO_R));
                    }
                }
                Kind::Bike => {
                    if let Some(slot) = self.police.units[u].slot
                        && let Some(o) = self.panel_obj(slot, "rider")
                        && let Some(b) = self.objs[o].body
                    {
                        spots.push((self.body_at(b), 0.3));
                    }
                }
            }
        }
        let mut hits = Vec::new();
        for &(body, by, _) in &self.police.thrown {
            let Ok(b) = self.world.body(body) else {
                continue;
            };
            let (at, v) = (Vec3::from(b.position()), Vec3::from(b.linear_velocity()));
            if v.length() < THROWN_FAST {
                continue;
            }
            if spots.iter().any(|(s, r)| s.distance(at) < r + THROWN_NEAR) {
                hits.push((body, by, at));
            }
        }
        for (body, by, at) in hits {
            self.police.thrown.retain(|t| t.0 != body);
            self.police.pelted += 1;
            self.police.note(tick, by, "threw a thing at a robot");
            self.provoke(by, "threw a thing at a robot", at);
        }
    }

    /// The players the robots want (D-189's provocations), and those targeted: every unit about its
    /// business goes after the nearest; a unit that sees its target keeps them wanted.
    fn police_assign(&mut self) {
        let tick = self.tick;
        let mut wanted: Vec<u32> = self.base.wanted.keys().copied().collect();
        for id in self.base.doomed.iter() {
            if !wanted.contains(id) {
                wanted.push(*id);
            }
        }
        wanted.retain(|id| !self.base.jailed.contains_key(id));
        for u in 0..self.police.units.len() {
            if let Job::Chase { who } = self.police.units[u].job
                && !wanted.contains(&who)
            {
                self.unit_about(u);
            }
        }
        if wanted.is_empty() || tick % SEE_EVERY != 0 {
            return;
        }
        let spots: Vec<(u32, Vec3)> = wanted
            .iter()
            .filter_map(|&id| {
                let k = self.players.iter().position(|p| p.id == id)?;
                if self.police_holds(id) {
                    return None;
                }
                Some((id, self.base_player_at(k)?))
            })
            .collect();
        for u in 0..self.police.units.len() {
            if self.police.units[u].gone.is_some() {
                continue;
            }
            let Some(slot) = self.police.units[u].slot else {
                continue;
            };
            let Some(at) = self
                .world
                .body(self.vehs[slot].built.chassis)
                .ok()
                .map(|b| Vec3::from(b.position()))
            else {
                continue;
            };
            // seen by it: still wanted (D-189's 60 s out of sight)
            let eye = at + Vec3::Y * 1.3;
            for &(id, p) in &spots {
                if p.distance(at) < SEE_FAR
                    && self.clear_line(eye, p + Vec3::Y * 1.3)
                    && let Some(w) = self.base.wanted.get_mut(&id)
                {
                    w.seen = tick;
                    w.at = p;
                }
            }
            if self.police.units[u].job != Job::Business || self.vehs[slot].driver.is_some() {
                continue;
            }
            let Some(&(id, _)) = spots.iter().min_by(|a, b| {
                a.1.distance(at)
                    .partial_cmp(&b.1.distance(at))
                    .unwrap_or(std::cmp::Ordering::Equal)
            }) else {
                continue;
            };
            self.unit_chase(u, id);
        }
    }

    /// Whether player `id` is held by the police (in a unit's seat or across its bike).
    pub(crate) fn police_holds(&self, id: u32) -> bool {
        self.police
            .units
            .iter()
            .any(|u| u.custody == Some(id) || u.carry.as_ref().is_some_and(|c| c.who == id))
    }

    /// Unit `u` after player `who`: its siren on, its driver at a chase's pace.
    fn unit_chase(&mut self, u: usize, who: u32) {
        let tick = self.tick;
        let may_bail = self.police.units[u].kind == Kind::Car
            && !self.police.no_bail
            && (self.police.always_bail || roll(tick, u, 9) < BAIL_CHANCE);
        let un = &mut self.police.units[u];
        un.job = Job::Chase { who };
        un.seen_at = tick;
        un.still_since = None;
        un.planned_to = None;
        un.may_bail = may_bail;
        un.driver.cruise = CHASE_CRUISE;
        un.driver.top = CHASE_TOP;
        un.driver.corner = CHASE_CORNER;
        if let Some(slot) = un.slot {
            self.vehs[slot].siren = true;
            let at = self.body_at(self.vehs[slot].built.chassis);
            self.event("police_chase", at, json!({"unit": u}));
        }
        self.police
            .note(tick, who, format!("gone after by police unit {u}"));
    }

    /// Where player `who` is: their index, place, velocity (their vehicle's), their vehicle's slot,
    /// and the mass a hit meets (their vehicle's, or a person's).
    pub(crate) fn target_of(&self, who: u32) -> Option<(usize, Vec3, Vec3, Option<usize>, f32)> {
        let k = self.players.iter().position(|p| p.id == who)?;
        let at = self.base_player_at(k)?;
        let (vel, veh, mass) = match self.players[k].mode {
            Mode::Drive { veh }
            | Mode::Ride {
                car: Car::Jolt(veh),
            } => {
                let b = self.world.body(self.vehs[veh].built.chassis).ok()?;
                (
                    Vec3::from(b.linear_velocity()),
                    Some(veh),
                    self.veh_mass(veh).max(100.0),
                )
            }
            Mode::Walk => (self.players[k].vel, None, PLAYER_MASS),
            _ => (Vec3::ZERO, None, PLAYER_MASS),
        };
        Some((k, at, vel, veh, mass))
    }

    /// Unit `u` after `who`: by the roads, or straight at them; caught, grabbed or bailed out on
    /// when it comes to that.
    fn unit_chasing(&mut self, u: usize, slot: usize, who: u32) {
        let tick = self.tick;
        let Some((k, at, tvel, tveh, tmass)) = self.target_of(who) else {
            self.unit_about(u);
            return;
        };
        let Some((p, rot, vel)) = self
            .world
            .body(self.vehs[slot].built.chassis)
            .ok()
            .map(|b| {
                (
                    Vec3::from(b.position()),
                    Quat::from(b.rotation()),
                    Vec3::from(b.linear_velocity()),
                )
            })
        else {
            return;
        };
        let dist = at.with_y(0.0).distance(p.with_y(0.0));
        let seen = dist < SEE_FAR && self.clear_line(p + Vec3::Y * 1.3, at + Vec3::Y * 1.3);
        if seen {
            self.police.units[u].seen_at = tick;
        }
        let doomed = self.base.doomed.contains(&who);
        let kind = self.police.units[u].kind;
        let mode = self.players[k].mode;
        let tspeed = tvel.length();
        let in_car = tveh.is_some_and(|v| self.vehs[v].file.kind != "bike")
            && matches!(mode, Mode::Drive { .. });
        // ---- caught: stopped near it
        if tspeed < STILL_UNDER && dist < ARREST_NEAR {
            let since = *self.police.units[u].still_since.get_or_insert(tick);
            let still = (tick - since) as f32 * DT >= STILL_FOR;
            if still && !doomed && !self.police.chase_only && kind == Kind::Car && in_car {
                if let Some(tv) = tveh {
                    self.police.arrests += 1;
                    self.police.note(
                        tick,
                        who,
                        format!("stopped by police unit {u}: its robot gets out"),
                    );
                    self.police_out(
                        u,
                        Task::Fetch {
                            who,
                            slot: tv,
                            at: 0,
                        },
                        0.0,
                    );
                    return;
                }
            }
            // on foot, near and slow: its robot out after them (a bike's rides by to take them)
            if still
                && kind == Kind::Car
                && mode == Mode::Walk
                && dist < ON_FOOT_NEAR
                && !self.police.chase_only
            {
                self.police.note(
                    tick,
                    who,
                    format!("police unit {u}'s robot gets out after them"),
                );
                let task = if doomed {
                    Task::Terminate { who }
                } else {
                    Task::Chase { who }
                };
                self.police_out(u, task, 0.0);
                return;
            }
        } else {
            self.police.units[u].still_since = None;
        }
        // ---- a bike's grab, riding past them on foot or on a bike
        if kind == Kind::Bike
            && !doomed
            && !self.police.chase_only
            && self.police.units[u].carry.is_none()
        {
            let on_bike = tveh.is_some_and(|v| self.vehs[v].file.kind == "bike")
                && matches!(mode, Mode::Drive { .. });
            if (mode == Mode::Walk || on_bike) && self.try_bike_grab(u, slot, who, k) {
                return;
            }
        }
        // ---- a bail-out: lined up on them, fast
        let fwd = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
        let speed = vel.dot(fwd);
        if kind == Kind::Car && self.police.units[u].may_bail && seen {
            let lead = at + tvel.with_y(0.0) * (dist / speed.max(1.0)).min(1.5);
            let to = (lead - p).with_y(0.0);
            let off = wrap(to.x.atan2(to.z) - fwd.x.atan2(fwd.z)).abs();
            if (BAIL_NEAR..=BAIL_FAR).contains(&dist)
                && (BAIL_FROM..=BAIL_MOST).contains(&speed)
                && off < BAIL_AIM
            {
                self.police_bail(u, slot, who);
                return;
            }
        }
        // ---- the driving: by the roads, or straight at them
        let c = if dist > DIRECT || !seen {
            let moved = self.police.units[u]
                .planned_to
                .is_none_or(|q| q.distance(at) > REPLAN);
            if moved || self.police.units[u].driver.arrived {
                self.police.units[u].planned_to = Some(at);
                self.police.units[u].driver.set(Goal::To(at));
            }
            self.road_command(u, slot)
        } else {
            // its place among the units after them: the first rams or holds behind, the second
            // blocks ahead, the third comes beside
            let rank = (0..u)
                .filter(|&o| self.police.units[o].job == (Job::Chase { who }))
                .count();
            let own = self.veh_mass(slot).max(100.0);
            let bike_foot = kind == Kind::Bike && mode == Mode::Walk;
            self.pursue(slot, at, tvel, tmass, own, rank, doomed, bike_foot)
        };
        // (straight at them and held still with the gas on, against a parked bus or a wall: backed
        // off and turned, as about its business, D-191's addition; a bike rode into a school bus
        // and stood there the rest of the chase)
        let mut c = c;
        if dist <= DIRECT && seen && c.f > 0.2 && speed < 0.5 {
            let since = *self.police.units[u].pushing_since.get_or_insert(tick);
            if (tick - since) as f32 * DT > STUCK_BACK {
                self.police.units[u].pushing_since = None;
                self.police_back_off(u, slot);
                // (and by the roads a while, round what held it)
                self.police.units[u].planned_to = Some(at);
                self.police.units[u].driver.set(Goal::To(at));
            }
        } else if speed > 1.0 {
            self.police.units[u].pushing_since = None;
        }
        // (meaning to bail out, it comes down to a speed it can jump out at as it closes)
        if kind == Kind::Car
            && self.police.units[u].may_bail
            && seen
            && dist < BAIL_FAR + 25.0
            && speed > BAIL_MOST - 1.0
        {
            c.f = c.f.min(-0.4);
        }
        self.unit_command(u, slot, c);
    }

    /// Vehicle `slot` (`own` kg) straight at a target at `at` moving at `tvel` (`tmass` kg): pure
    /// pursuit at where they will be (`rank` 1 a point ahead of them, 2 beside), the pedals for
    /// the speed that meets them, a hit taken when cheap (D-173's cost) or always when `ram`; a
    /// bike at someone on foot (`beside`) passing at their side.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn pursue(
        &mut self,
        slot: usize,
        at: Vec3,
        tvel: Vec3,
        tmass: f32,
        own: f32,
        rank: usize,
        ram: bool,
        beside: bool,
    ) -> Command {
        let Some((p, rot, vel)) = self
            .world
            .body(self.vehs[slot].built.chassis)
            .ok()
            .map(|b| {
                (
                    Vec3::from(b.position()),
                    Quat::from(b.rotation()),
                    Vec3::from(b.linear_velocity()),
                )
            })
        else {
            return Command::default();
        };
        let v = &self.vehs[slot];
        let w = &v.file.wheels;
        let base = w.wheelbase.max(0.5);
        let lock = w.steer.to_radians().max(0.05);
        let fwd = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
        let left = Vec3::new(fwd.z, 0.0, -fwd.x);
        let speed = vel.dot(fwd);
        let tv = tvel.with_y(0.0);
        let tspeed = tv.length();
        let tdir = if tspeed > 1.0 {
            tv / tspeed
        } else {
            (at - p).with_y(0.0).normalize_or(fwd)
        };
        let dist = (at - p).with_y(0.0).length();
        let close = (vel - tvel)
            .with_y(0.0)
            .dot((at - p).with_y(0.0).normalize_or_zero());
        let t = (dist / close.max(2.0)).min(2.0);
        let mut aim = at + tv * t;
        match rank {
            0 => {}
            1 if tspeed > 3.0 => aim += tdir * (BLOCK_AHEAD + tspeed * BLOCK_SECS),
            _ if tspeed > 3.0 => aim += left * 3.0 + tdir * 3.0,
            _ => {}
        }
        if beside {
            // (its side at them: they pass at the arm that takes them; on their side with room, as
            // the side toward a wall took a bike up the pavement into a lamp's post)
            let up = Vec3::Y * 0.8;
            let side = if self.clear_line(at + up, at + left * BESIDE_ROOM + up) {
                left
            } else {
                -left
            };
            aim += side * PASS_BESIDE;
        }
        let rear = p - fwd * (base / 2.0 - w.offset);
        let to = (aim - rear).with_y(0.0);
        let ld = to.length().max(3.0);
        let alpha = wrap(to.x.atan2(to.z) - fwd.x.atan2(fwd.z));
        let kappa = 2.0 * alpha.sin() / ld;
        // (+X its left: a positive angle about y turns it left; the wheel's + is right)
        let mut s = -((base * kappa).atan() / lock).clamp(-1.0, 1.0);
        if alpha.abs() > 1.6 {
            s = -alpha.signum();
        }
        let cost = close.max(0.0) * tmass / (tmass + own);
        let cheap = ram || cost < RAM_COST || beside;
        let mut want = if beside {
            (tspeed + 4.0).clamp(5.0, PURSUE_TOP)
        } else if cheap {
            PURSUE_TOP
        } else {
            let room = (dist - if rank == 0 { 6.0 } else { 8.0 }).max(0.0);
            (tspeed + (2.0 * PURSUE_BRAKE * room).sqrt()).min(PURSUE_TOP)
        };
        // round a tight turn no faster than its grip (about 0.7 g)
        want = want.min((7.0 / kappa.abs().max(1e-4)).sqrt().max(6.0));
        if !cheap && tspeed < 1.0 {
            want = (2.0 * PURSUE_BRAKE * (dist - 7.0).max(0.0))
                .sqrt()
                .min(PURSUE_TOP);
        }
        let mut d = Driver::new(Goal::Halt, 1.0, 1.0, 1);
        let mut c = self.pedals(slot, &mut d, want, speed, false, s);
        // (excellent drivers: the whole throttle and the whole brake, as asked)
        let err = want - speed;
        if err > 0.5 && c.gear.is_none() && speed > -0.3 {
            c.f = (0.3 + 0.25 * err).clamp(0.0, 1.0);
        } else if err < -1.0 {
            c.f = -(0.3 + 0.2 * (-err)).clamp(0.3, 1.0);
        }
        c.hb = false;
        c
    }

    /// Unit `u`'s bike passing `who` (player `k`): within `GRAB_REACH` of its side, passing them
    /// slower than `GRAB_REL`, its robot takes them across the bike. Whether it did.
    fn try_bike_grab(&mut self, u: usize, slot: usize, who: u32, k: usize) -> bool {
        let Some((p, rot, vel)) = self
            .world
            .body(self.vehs[slot].built.chassis)
            .ok()
            .map(|b| {
                (
                    Vec3::from(b.position()),
                    Quat::from(b.rotation()),
                    Vec3::from(b.linear_velocity()),
                )
            })
        else {
            return false;
        };
        let Some((_, at, tvel, tveh, _)) = self.target_of(who) else {
            return false;
        };
        let local = rot.inverse() * (at - p);
        if local.z.abs() > 0.9 || local.x.abs() > GRAB_REACH + 0.3 || local.x.abs() < 0.2 {
            return false;
        }
        if (vel - tvel).length() > GRAB_REL {
            return false;
        }
        self.police_carry(u, slot, who, k, tveh)
    }

    /// Player `who` (`k`) taken across unit `u`'s bike in `slot`: off their own bike if they ride one
    /// (it falls), their body welded across behind its robot, a thrown body (D-171) posed curled
    /// on it, that comes loose when they struggle free.
    fn police_carry(
        &mut self,
        u: usize,
        slot: usize,
        who: u32,
        k: usize,
        own_bike: Option<usize>,
    ) -> bool {
        let Some((cp, cr)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return false;
        };
        let at = cp + cr * CARRY_AT;
        let rot = cr * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let group = self.vehs[slot].group;
        let Ok(table) = GroupFilterTableBuilder::new(1).map(|b| b.build()) else {
            return false;
        };
        let Ok(collision) = CollisionGroup::new(&table, group, 0) else {
            return false;
        };
        let Ok(shape) = Shape::new_box(Vec3::from(DRIVER_HALF).into()) else {
            return false;
        };
        let vel = self
            .world
            .body(self.vehs[slot].built.chassis)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        let Ok(body) = self.world.create_body(
            &shape,
            &BodySettings::new_dynamic()
                .position(v3(at))
                .rotation(rot.into())
                .linear_velocity(vel.into())
                .mass(CARRIED_KG)
                .friction(0.6)
                .allow_sleeping(false)
                .collision_group(collision),
        ) else {
            return false;
        };
        // off their own bike, out of their own body
        if let (Some(b), Mode::Drive { .. }) = (own_bike, self.players[k].mode) {
            self.unseat(b);
            self.vehs[b].driver = None;
        }
        if let Some(c) = self.players[k].character.take() {
            let _ = self.world.remove_character(c);
        }
        let weld = self
            .world
            .create_constraint(
                self.vehs[slot].built.chassis,
                body,
                &FixedConstraintSettings::new(
                    v3(at),
                    (rot * Vec3::X).into(),
                    (rot * Vec3::Y).into(),
                ),
            )
            .ok();
        let obj = self.add_obj(
            Some(body),
            None,
            vec![Vis {
                kind: "box",
                dims: DRIVER_HALF,
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                // (not drawn: their body is posed on it, curled, D-171's thrown pose)
                colour: json!({"p": 11 + (who % 6) as u8, "hidden": true}),
            }],
        );
        self.objs[obj].mat = "flesh";
        let tick = self.tick;
        let p = &mut self.players[k];
        p.held = None;
        p.grip = None;
        p.line = None;
        p.robot_hold = None;
        p.thrown_from = None;
        p.bailed = false;
        p.mode = Mode::Thrown {
            obj,
            body,
            still: 0.0,
            t: 0.0,
        };
        p.eye = Some(obj);
        let un = &mut self.police.units[u];
        un.carry = Some(Carry {
            who,
            body,
            obj,
            weld,
            since: tick,
        });
        un.custody = Some(who);
        un.presses.clear();
        un.job = Job::Transport { who };
        un.dropped = false;
        un.planned_to = None;
        self.police.grabs += 1;
        self.base.running.remove(&who);
        self.police
            .note(tick, who, format!("taken across police unit {u}'s bike"));
        self.event("police_grab", at, json!({"player": who, "unit": u}));
        true
    }

    /// Whether player `k` is held across a police bike (their thrown body is not let up while so).
    pub(crate) fn police_carried(&self, k: usize) -> bool {
        let id = self.players[k].id;
        self.police.units.iter().any(|u| {
            u.carry
                .as_ref()
                .is_some_and(|c| c.who == id && c.weld.is_some())
        })
    }

    /// Player `k` pressed E: held by the police (across a bike, or in a unit's seat), a struggle.
    /// Whether it was one.
    pub(crate) fn police_struggle(&mut self, k: usize) -> bool {
        let id = self.players[k].id;
        let tick = self.tick;
        let Some(u) = self.police.units.iter().position(|u| u.custody == Some(id)) else {
            return false;
        };
        let at = self.base_player_at(k).unwrap_or(Vec3::ZERO);
        let n = {
            let list = &mut self.police.units[u].presses;
            list.push(tick);
            list.retain(|&t| (tick - t) as f32 * DT <= STRUGGLE_SECS);
            list.len()
        };
        self.event("police_struggle", at, json!({"player": id, "n": n}));
        if n >= STRUGGLE_N {
            self.police.freed += 1;
            self.police
                .note(tick, id, format!("struggled free of police unit {u}"));
            self.police.units[u].custody = None;
            self.police.units[u].presses.clear();
            if let Some(c) = self.police.units[u].carry.take() {
                self.carry_free(c, true);
            } else if matches!(self.players[k].mode, Mode::Ride { .. }) && !self.bail(k) {
                self.leave_shotgun(k);
            }
            self.event("police_free", at, json!({"player": id}));
            // (still wanted: after them again)
            if let Job::Transport { .. } = self.police.units[u].job {
                self.unit_chase(u, id);
            }
            let me = self.base_player_at(k).unwrap_or(at);
            self.provoke(id, "struggled free of a robot", me);
        }
        true
    }

    /// A carried player let go: the weld gone, their body moving on as the bike moved (`thrown`:
    /// with a shove off its side as they wrench free, to fall and roll, D-171).
    fn carry_free(&mut self, c: Carry, thrown: bool) {
        if let Some(w) = c.weld {
            let _ = self.world.remove_constraint(w);
        }
        if let Ok(mut b) = self.world.body_mut(c.body) {
            b.activate();
            if thrown {
                let r = Quat::from(b.rotation());
                let v = Vec3::from(b.linear_velocity());
                b.set_linear_velocity((v + r * Vec3::Y * 1.0 + Vec3::Y * 1.0).into());
            }
        }
    }

    /// Unit `u`'s carried player each tick: no longer thrown on its body (gone, dead), let go.
    fn carry_tick(&mut self, u: usize) {
        // (held in its seat: still there, or gone, killed in a crash, out)
        if self.police.units[u].carry.is_none()
            && let (Some(who), Some(slot)) =
                (self.police.units[u].custody, self.police.units[u].slot)
        {
            let seated = self.players.iter().find(|p| p.id == who).is_some_and(|p| {
                matches!(p.mode, Mode::Ride { car: Car::Jolt(s) } if s == slot)
                    || matches!(p.mode, Mode::Thrown { .. })
            });
            if !seated {
                self.police.units[u].custody = None;
            }
        }
        let Some(c) = self.police.units[u].carry.as_ref() else {
            return;
        };
        let (who, body) = (c.who, c.body);
        let held = self
            .players
            .iter()
            .find(|p| p.id == who)
            .is_some_and(|p| matches!(p.mode, Mode::Thrown { body: b, .. } if b == body));
        if !held {
            if let Some(c) = self.police.units[u].carry.take() {
                self.carry_free(c, false);
            }
            self.police.units[u].custody = None;
        }
    }

    /// Unit `u`'s robot jumps out of its car at speed, aimed at `who`: thrown as a trooper at the
    /// car's speed, the car carrying on with its gas held.
    fn police_bail(&mut self, u: usize, slot: usize, who: u32) {
        let tick = self.tick;
        let steer = self
            .unit_robot(u)
            .map_or(0.0, |i| self.robots.list[i].steer);
        let doomed = self.base.doomed.contains(&who);
        let task = if doomed {
            Task::Terminate { who }
        } else {
            Task::Chase { who }
        };
        self.police.units[u].may_bail = false;
        self.police.units[u].job = Job::Bailed { since: tick, steer };
        if self.police_out(u, task, 2.0).is_none() {
            self.police.units[u].job = Job::Chase { who };
            return;
        }
        self.police.bails += 1;
        self.police.note(
            tick,
            who,
            format!("police unit {u}'s robot bailed out, its car aimed at them"),
        );
        let at = self.body_at(self.vehs[slot].built.chassis);
        self.event("police_bail", at, json!({"unit": u}));
    }

    /// Unit `u` taking `who` to the base: by the roads to the north yard's gate, in through it to the
    /// drop, there its robot out with them held and on to a cell (D-189's escort).
    fn unit_transport(&mut self, u: usize, slot: usize, who: u32) {
        let tick = self.tick;
        let Some(base) = self.city.base.clone() else {
            return;
        };
        if self.police.units[u].custody != Some(who) {
            self.unit_about(u);
            return;
        }
        let (gate, out, _) = base.gates[0];
        let inside = gate - out * DROP_IN;
        let mouth = gate + out * 14.0;
        // (and on across the yard to before the cells: walked from the gate, 50 m, the hold broke
        // again and again on the way)
        let drop = base
            .cells
            .first()
            .map(|c| {
                let mid = Vec3::new(
                    (c.inside[0] + c.inside[2]) / 2.0,
                    0.0,
                    (c.inside[1] + c.inside[3]) / 2.0,
                );
                let way = (c.front - mid).with_y(0.0).normalize_or_zero();
                c.front + way * DROP_OUT
            })
            .unwrap_or(inside);
        let Some((p, vel)) = self
            .world
            .body(self.vehs[slot].built.chassis)
            .ok()
            .map(|b| (Vec3::from(b.position()), Vec3::from(b.linear_velocity())))
        else {
            return;
        };
        let speed = vel.length();
        if self.police.units[u].dropped {
            return;
        }
        let to_drop = p.with_y(0.0).distance(drop.with_y(0.0));
        let in_yard = base.inside(p) && p.with_y(0.0).distance(inside.with_y(0.0)) < 4.0
            || self.police.units[u].planned_to == Some(drop);
        if p.with_y(0.0).distance(mouth.with_y(0.0)) > 18.0 && !base.inside(p) && to_drop > 20.0 {
            // by the roads to the gate's mouth
            if self.police.units[u].planned_to != Some(mouth) {
                let un = &mut self.police.units[u];
                un.planned_to = Some(mouth);
                // (with a prisoner aboard, steadily: at the highway's speed one crashed and killed
                // the prisoner on the way)
                un.driver.cruise = TRANSPORT_CRUISE;
                un.driver.top = TRANSPORT_CRUISE;
                un.driver.corner = TRANSPORT_CORNER;
                un.driver.set(Goal::To(mouth));
            }
            let c = self.road_command(u, slot);
            self.unit_command(u, slot, c);
            return;
        }
        // (held short of the drop in the yard, against the cells' block or a wall, it stops there:
        // its nose against the cell block 4 m short, the gas on, it stood 175 s)
        let held = in_yard && to_drop < DROP_NEAR && speed < 0.3 && {
            let since = *self.police.units[u].still_since.get_or_insert(tick);
            (tick - since) as f32 * DT > DROP_HELD
        };
        if !(in_yard && speed < 0.3) {
            self.police.units[u].still_since = None;
        }
        if to_drop > 2.0 && !held {
            // in through the gate, then across the yard to the drop, slowly
            if in_yard {
                self.police.units[u].planned_to = Some(drop);
            }
            let to = if in_yard { drop } else { inside };
            let own = self.veh_mass(slot);
            let mut c = self.pursue(slot, to, Vec3::ZERO, 1.0e6, own, 0, false, false);
            // (turned straight to it, as hard as it needs at a walk: pursuit's arc through the drop
            // from the gate ran 30 m round the yard and into the cell block's far end, 20 m off)
            if in_yard && let Some((_, rot)) = pose(&self.world, self.vehs[slot].built.chassis) {
                let fwd = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
                let d = (to - p).with_y(0.0);
                let alpha = wrap(d.x.atan2(d.z) - fwd.x.atan2(fwd.z));
                c.s = -(alpha * YARD_STEER).clamp(-1.0, 1.0);
            }
            let want = (to_drop * 0.5).clamp(1.5, 5.0);
            c.f = if speed > want { -0.5 } else { c.f.min(0.4) };
            self.unit_command(u, slot, c);
            return;
        }
        let c = Command {
            f: -1.0,
            hb: speed < 0.3,
            ..Command::default()
        };
        self.unit_command(u, slot, c);
        if speed > 0.4 {
            return;
        }
        self.police.units[u].dropped = true;
        let Some(k) = self.players.iter().position(|q| q.id == who) else {
            return;
        };
        let Some(t) = self.police_out(u, Task::Back, 0.0) else {
            return;
        };
        if let Some(c) = self.police.units[u].carry.take() {
            // (off the bike: stood up beside it)
            if let Some(w) = c.weld {
                let _ = self.world.remove_constraint(w);
            }
            let at = self.body_at(c.body);
            self.remove_obj(c.obj);
            let _ = self.world.remove_body(c.body);
            let feet = Vec3::new(at.x, self.floor_at(at.x, at.z, at.y + 1.0), at.z);
            self.players[k].character = self.make_character(feet);
            self.players[k].mode = Mode::Walk;
            self.players[k].eye = None;
            self.players[k].vel = Vec3::ZERO;
        } else if matches!(self.players[k].mode, Mode::Ride { .. }) {
            self.leave_shotgun(k);
        }
        self.police.units[u].custody = None;
        let cell = (0..base.cells.len()).find(|&c| {
            !self.base.jailed.values().any(|&j| j == c)
                && self
                    .base
                    .doors
                    .get(c)
                    .is_some_and(|d| d.given.is_none() && d.hinge.is_some())
        });
        let feet = self.base_player_at(k).unwrap_or(drop);
        if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
            b.holding = Some(who);
            b.task = match cell {
                Some(cell) => Task::Escort { who, cell, at: 0 },
                None => Task::Chase { who },
            };
        }
        self.players[k].robot_hold = Some(feet);
        self.police
            .note(tick, who, format!("brought to the base by police unit {u}"));
        self.police.units[u].job = Job::Out;
    }

    /// Robot `t` of unit `u` fetching `who` from their car `slot` (`Task::Fetch`): to their door,
    /// opened, they pulled out (D-172), taken hold of as they stand.
    pub(crate) fn police_fetch(&mut self, t: usize, u: usize, who: u32, slot: usize, at: u64) {
        let tick = self.tick;
        let Some(k) = self.players.iter().position(|p| p.id == who) else {
            self.trooper_task(t, Task::Back);
            return;
        };
        let pelvis = self.body_at(self.troopers.list[t].body.parts[h::PELVIS]);
        match self.players[k].mode {
            Mode::Drive { veh } if veh == slot => {
                let Some((cp, cr)) = pose(&self.world, self.vehs[slot].built.chassis) else {
                    return;
                };
                let speed = self
                    .world
                    .body(self.vehs[slot].built.chassis)
                    .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
                if speed > 3.0 {
                    // (driven off before it got there: after them, by car)
                    self.trooper_task(t, Task::Back);
                    return;
                }
                let (lo, hi) = self.vehs[slot].bounds;
                let half = lo.x.abs().max(hi.x.abs());
                let eye = crate::robot::robot_eye(&self.vehs[slot]);
                let door = cp + cr * Vec3::new(half + 0.6, 0.0, eye.z);
                if pelvis.with_y(0.0).distance(door.with_y(0.0)) > 0.9 {
                    self.trooper_walk(t, door, 0.3);
                    return;
                }
                if at == 0 {
                    if let Some(i) = self.seat_door(slot, None) {
                        self.open_door(slot, i, None);
                    }
                    self.trooper_task(
                        t,
                        Task::Fetch {
                            who,
                            slot,
                            at: tick,
                        },
                    );
                    return;
                }
                if ((tick - at) as f32 * DT) < 0.8 {
                    return;
                }
                if let Some(body) = self.pull_out_of_seat(Car::Jolt(slot), None, None) {
                    let way = (pelvis - cp).with_y(0.0).normalize_or_zero();
                    if let Ok(mut b) = self.world.body_mut(body) {
                        b.set_linear_velocity((way * 2.5 + Vec3::Y * 1.5).into());
                    }
                    self.police.note(
                        tick,
                        who,
                        format!("pulled out of their car by police unit {u}'s robot"),
                    );
                }
            }
            Mode::Walk => {
                let Some(feet) = self.base_player_at(k) else {
                    return;
                };
                if pelvis.with_y(0.0).distance(feet.with_y(0.0)) > 2.5 {
                    self.trooper_task(t, Task::Chase { who });
                    return;
                }
                if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                    b.holding = Some(who);
                    b.task = Task::Load { who };
                }
                self.players[k].robot_hold = Some(feet);
                self.event("robot_grab", feet + Vec3::Y * 1.2, json!({"player": who}));
                self.police
                    .note(tick, who, format!("held by police unit {u}'s robot"));
            }
            Mode::Thrown { .. } => {}
            _ => self.trooper_task(t, Task::Back),
        }
    }

    /// Robot `t` of unit `u` taking `who` (held) to its car (`Task::Load`): to its passenger door,
    /// them seated there, and it back to its own door.
    pub(crate) fn police_load(&mut self, t: usize, u: usize, who: u32) {
        let tick = self.tick;
        let Some(k) = self.players.iter().position(|p| p.id == who) else {
            self.trooper_task(t, Task::Back);
            return;
        };
        let holding = self.troopers.list[t]
            .brain
            .as_deref()
            .and_then(|b| b.holding);
        if holding != Some(who) {
            self.trooper_task(t, Task::Chase { who });
            return;
        }
        let Some(slot) = self.police.units[u]
            .slot
            .filter(|_| self.police.units[u].gone.is_none())
        else {
            // (its vehicle gone: to a cell on foot, as the base's robots take you)
            self.trooper_task(t, Task::Chase { who });
            return;
        };
        if self.police.units[u].kind == Kind::Bike {
            self.trooper_task(t, Task::Chase { who });
            return;
        }
        let Some((cp, cr)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        let (lo, hi) = self.vehs[slot].bounds;
        let half = lo.x.abs().max(hi.x.abs());
        // (put in from its own side, behind its door: led round to the far side, they were dragged
        // against the car and its hold broke, eleven times in four minutes)
        let eye = crate::robot::robot_eye(&self.vehs[slot]);
        let door = cp + cr * Vec3::new(half + 1.0, 0.0, eye.z - 1.2);
        let pelvis = self.body_at(self.troopers.list[t].body.parts[h::PELVIS]);
        let feet = self.base_player_at(k).unwrap_or(pelvis);
        if feet.with_y(0.0).distance(door.with_y(0.0)) > 1.6
            && pelvis.with_y(0.0).distance(door.with_y(0.0)) > 1.2
        {
            self.trooper_walk(t, door, 0.3);
            return;
        }
        if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
            b.holding = None;
            b.task = Task::Back;
        }
        self.players[k].robot_hold = None;
        self.base.running.remove(&who);
        if self.players[k].mode == Mode::Walk && self.ride_shotgun(k, Car::Jolt(slot)).is_ok() {
            self.police.units[u].custody = Some(who);
            self.police.units[u].presses.clear();
            self.police.seated += 1;
            self.police
                .note(tick, who, format!("seated in police unit {u}'s car"));
        }
    }

    /// Termination (D-189's doom): for each targeted player, up to `HIJACKS` cybercabs and city
    /// trucks within `HIJACK_FAR` m taken over and driven at them, ramming whatever it costs; let
    /// go once they are no longer targeted.
    fn hijack_tick(&mut self) {
        let tick = self.tick;
        let doomed: Vec<u32> = self.base.doomed.iter().copied().collect();
        let mut i = 0;
        while i < self.police.hijacks.len() {
            let h = &self.police.hijacks[i];
            let slot = h.slot;
            let ok = doomed.contains(&h.who)
                && slot < self.vehs.len()
                && self.standing(slot)
                && self.vehs[slot].driver.is_none()
                && !self.wrecked(slot);
            if !ok {
                let h = self.police.hijacks.remove(i);
                println!("play: police: slot {} let go of (player {})", h.slot, h.who);
                if let Some(n) = self.cabs.cabs.iter().position(|c| c.slot == Some(h.slot)) {
                    self.cabs.cabs[n].driver.replan();
                }
                continue;
            }
            i += 1;
        }
        if tick % 30 == 0 {
            for &who in &doomed {
                let have = self.police.hijacks.iter().filter(|h| h.who == who).count();
                if have >= HIJACKS {
                    continue;
                }
                let Some((_, at, _, _, _)) = self.target_of(who) else {
                    continue;
                };
                let mut best: Option<(usize, f32)> = None;
                for slot in self.city_truck_slots() {
                    if self.police.hijacked(slot)
                        || self.police.unit_of(slot).is_some()
                        || slot >= self.vehs.len()
                        || !self.standing(slot)
                        || self.vehs[slot].driver.is_some()
                        || self.wrecked(slot)
                    {
                        continue;
                    }
                    let d = self.body_at(self.vehs[slot].built.chassis).distance(at);
                    if d < HIJACK_FAR && best.is_none_or(|b| d < b.1) {
                        best = Some((slot, d));
                    }
                }
                let Some((slot, _)) = best else {
                    continue;
                };
                let mut driver = Driver::whole(
                    Goal::Halt,
                    CHASE_CRUISE,
                    CHASE_TOP,
                    KEEP,
                    CHASE_CORNER,
                    91 + slot as u32,
                );
                driver.through_dead = true;
                self.police.hijacks.push(Hijack {
                    slot,
                    who,
                    since: tick,
                    driver,
                    planned_to: None,
                });
                self.police.hijacked += 1;
                let v = &mut self.vehs[slot];
                v.ign.run = ignition::Run::On;
                v.ign.parked = false;
                self.rouse(slot);
                let model = self.vehs[slot].model;
                self.police.note(
                    tick,
                    who,
                    format!("a {model} (slot {slot}) taken over to run them down"),
                );
                let p = self.body_at(self.vehs[slot].built.chassis);
                self.event("police_hijack", p, json!({"slot": slot}));
            }
        }
        for i in 0..self.police.hijacks.len() {
            let (slot, who) = (self.police.hijacks[i].slot, self.police.hijacks[i].who);
            let Some((_, at, tvel, _, tmass)) = self.target_of(who) else {
                continue;
            };
            let p = self.body_at(self.vehs[slot].built.chassis);
            let dist = p.with_y(0.0).distance(at.with_y(0.0));
            self.vehs[slot].ign.parked = false;
            let c = if dist > DIRECT || !self.clear_line(p + Vec3::Y * 1.3, at + Vec3::Y * 1.3) {
                let moved = self.police.hijacks[i]
                    .planned_to
                    .is_none_or(|q| q.distance(at) > REPLAN);
                if moved || self.police.hijacks[i].driver.arrived {
                    self.police.hijacks[i].planned_to = Some(at);
                    self.police.hijacks[i].driver.set(Goal::To(at));
                }
                let roads = std::mem::take(&mut self.police.roads);
                let mut d = std::mem::replace(
                    &mut self.police.hijacks[i].driver,
                    Driver::new(Goal::Halt, 1.0, 1.0, 1),
                );
                let c = self.auto_drive(slot, &mut d, &roads);
                self.police.hijacks[i].driver = d;
                self.police.roads = roads;
                c
            } else {
                let own = self.veh_mass(slot).max(100.0);
                self.pursue(slot, at, tvel, tmass, own, 0, true, false)
            };
            self.auto_command(slot, c);
        }
    }

    /// The self-driving vehicles termination takes over: the cybercabs and the city trucks (the
    /// trash trucks, the front loader, the tow trucks).
    fn city_truck_slots(&self) -> Vec<usize> {
        let mut out: Vec<usize> = self.cabs.cabs.iter().filter_map(|c| c.slot).collect();
        for (slot, v) in self.vehs.iter().enumerate() {
            if matches!(v.model, "trash" | "loader" | "tow") && !out.contains(&slot) {
                out.push(slot);
            }
        }
        out
    }
}

impl Game {
    /// For pictures (D-191), `PLAY_POLICE_DEMO=arrest|grab|bail|doom|gate`, `PLAY_POLICE_AT=secs`
    /// after `PLAY_POLICE_WHO` players (2 unless given: the subject's page, then the camera's) have
    /// joined (6 unless given), done to the first player: set at the wheel of a sedan 45 m ahead of
    /// the first police car on its lane and wanted (`arrest`); on foot 45 m ahead of the first
    /// police bike, wanted (`grab`); on foot 70 m ahead of the first police car, wanted, every car
    /// bailing when it may (`bail`); targeted for termination (`doom`); a horde of `PLAY_HORDE_N`
    /// (8) zombies let in at the main gate, coming for the first player standing among the gate's
    /// guards (`gate`).
    fn police_demo(&mut self) {
        let need: usize = std::env::var("PLAY_POLICE_WHO")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(2);
        if self.police.demo_done || self.players.len() < need.max(1) {
            return;
        }
        let secs: f32 = std::env::var("PLAY_POLICE_AT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(6.0);
        let joined = *self.police.demo_join.get_or_insert(self.tick);
        if ((self.tick - joined) as f32 * DT) < secs {
            return;
        }
        self.police.demo_done = true;
        let what = self.police.demo.clone().unwrap_or_default();
        let id = self.players[0].id;
        let first = |g: &Game, kind: Kind| {
            g.police
                .units
                .iter()
                .position(|u| u.kind == kind && u.gone.is_none())
        };
        let ahead_of = |g: &Game, u: usize, m: f32| -> Option<(Vec3, Vec3)> {
            let slot = g.police.units[u].slot?;
            let (p, q) = pose(&g.world, g.vehs[slot].built.chassis)?;
            let f = (q * Vec3::Z).with_y(0.0).normalize_or_zero();
            Some((p + f * m, f))
        };
        let stand = |g: &mut Game, at: Vec3| {
            let y = g.floor_at(at.x, at.z, at.y + 2.0);
            if let Some(cid) = g.players[0].character
                && let Ok(mut ch) = g.world.character_mut(cid)
            {
                let _ = ch.set_position(v3(Vec3::new(at.x, y + 0.05, at.z)));
            }
            g.players[0].vel = Vec3::ZERO;
        };
        match what.as_str() {
            "arrest" => {
                let Some(u) = first(self, Kind::Car) else {
                    return;
                };
                self.police.no_bail = true;
                let Some((at, f)) = ahead_of(self, u, 45.0) else {
                    return;
                };
                let Ok(mut file) = vehicle::load(&self.root.join(vehicle::model_path("sedan")))
                else {
                    return;
                };
                tune(&mut file);
                let floor = self.floor_at(at.x, at.z, at.y + 2.0);
                let group = self.vehs.len() as u32 + 1;
                match self.spawn_vehicle(
                    "sedan",
                    file,
                    group,
                    at.with_y(floor),
                    f.x.atan2(f.z).to_degrees(),
                    false,
                    None,
                ) {
                    Ok(slot) => {
                        let _ = self.enter_vehicle(0, slot);
                        self.provoke(id, "the police's demo", at);
                        println!("play: the police's demo: player {id} wanted, stopped in a sedan");
                    }
                    Err(e) => eprintln!("play: the police's demo: {e}"),
                }
            }
            "grab" | "bail" => {
                let kind = if what == "grab" {
                    Kind::Bike
                } else {
                    Kind::Car
                };
                let Some(u) = first(self, kind) else {
                    return;
                };
                if what == "bail" {
                    self.police.always_bail = true;
                }
                let m = if what == "grab" { 45.0 } else { 70.0 };
                let Some((at, _)) = ahead_of(self, u, m) else {
                    return;
                };
                stand(self, at);
                self.provoke(id, "the police's demo", at);
                println!("play: the police's demo: player {id} wanted on foot ({what})");
            }
            "doom" => {
                // (stood on the street 40 m ahead of the first cab, for the camera)
                let cab = self.cabs.cabs.iter().find_map(|c| c.slot);
                if let Some(slot) = cab
                    && let Some((p, q)) = pose(&self.world, self.vehs[slot].built.chassis)
                {
                    let f = (q * Vec3::Z).with_y(0.0).normalize_or_zero();
                    stand(self, p + f * 40.0);
                }
                self.doom(id, "the police's demo");
            }
            "gate" => {
                let Some(b) = self.city.base.clone() else {
                    return;
                };
                let (gate, out, _) = b.gates[0];
                let me = b.posts[0].0 + (b.posts[1].0 - b.posts[0].0) * 0.4 + out * 0.8;
                stand(self, me);
                self.smart_tune.telepathy = true;
                let n: usize = std::env::var("PLAY_HORDE_N")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(8);
                let across = Vec3::new(-out.z, 0.0, out.x);
                for i in 0..n {
                    let at = gate
                        + out * (9.0 + (i / 4) as f32 * 1.5)
                        + across * ((i % 4) as f32 - 1.5) * 1.6;
                    let feet = Vec3::new(at.x, self.floor_at(at.x, at.z, 2.0), at.z);
                    let yaw = (-out).x.atan2(-out.z);
                    if let Err(e) = self.spawn_zombie_of(0, feet, yaw) {
                        eprintln!("play: the police's demo: {e}");
                    }
                }
                println!("play: the police's demo: a horde of {n} at the gate");
            }
            _ => eprintln!("play: PLAY_POLICE_DEMO is arrest, grab, bail, doom or gate"),
        }
    }
}
