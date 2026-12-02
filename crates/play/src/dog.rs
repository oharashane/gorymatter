//! The robots' fire dog (D-207). The owner, 2026-11-27, of a remote-controlled quadruped robot
//! carrying a flame thrower on its back: "robot faction certainly"; "we've done some fire already,
//! let's do the robot dog first, see how that fire goes, and then we unlock fire spells". Our own
//! machine, no make and no name of anyone's: black, as the police robots and the attack
//! helicopter are. His design the same day, through the coordinator: it patrols the perimeter
//! outside the robots' base; it attacks zombies, and players only when provoked; unlimited fuel;
//! "the blast on the tank should be significant"; "if it can't move for a while it should self
//! destruct".
//!
//! - **The body** (`Game::spawn_dog`): a rigid torso, a fuel tank fixed on its back, and four legs
//!   of three bodies each (a hip block, a thigh, a shin ending in a round foot) on three hinges
//!   with position motors (the hip's swing out about the body's length, the hip's pitch, the
//!   knee), every knee bent back. About 0.56 m at the back, `MASS` kg with its tank. Nothing moves
//!   it but its motors and what its feet meet (D-03).
//! - **The walk** (`Game::dog_drive`): a hand-written trot, the diagonals together. Each foot has
//!   a place in the body's level frame (its heading, the world's up); a foot on the ground is
//!   drawn back under the body at the speed asked and round the turn asked, a foot in the air
//!   swings along a path (leaving and landing at the ground's own speed) to where the next stride
//!   starts, further the way the body goes faster than asked (Raibert's foot placement), and the
//!   hinges are aimed at those places by the leg's own geometry (`leg_angles`). The places are
//!   worked out for a body `LEVEL` of the way to level, so a body that tips pushes itself back
//!   with its legs. Standing, all four feet are down; it starts stepping when told to go or when
//!   a shove moves it. Told to go or turn, it holds the heading it should have by now.
//! - **The assist** is the robots' (D-197, `lab::march::tilt_torque`): a capped torque on the
//!   torso toward level, let go at a knock (`ASSIST_GATE`) so a real shove still floors it.
//! - **Down** (`Life::Down`, `Game::dog_rise`, D-207's third addition): it gets itself up. By its
//!   roll it lies on its back, a side or its belly. On its back (it rests on its tank and a hip)
//!   the legs on its low side are swung in against its belly and the high ones thrown over toward
//!   the low side once a second, drawn back up slowly and thrown fast, so their weight and their
//!   swing roll it off its tank onto that side; on a side its under legs are tucked and the upper
//!   ones held straight out before it, so their weight tips it onto its belly; on its belly its
//!   feet go under its hips and it stands from a crouch along a path. The robots' assist helps
//!   while it is down (`Rise::assist`; without it the rock rarely got it off its back, measured).
//!   A get-up getting somewhere restarts the self-destruct's clock, never past `DOWN_MOST` s.
//! - **Unable to move** `SELF_DESTRUCT` s (down and getting nowhere, two legs or fewer, or told
//!   to go and getting nowhere), it blows itself up as a round in its tank does.
//! - **The flame thrower**: a tank on its back that never runs dry, a nozzle over its shoulders
//!   pitched `NOZZLE_UP` up. Flaming, `FLOW` L/s leaves as burning blobs at `SPEED` m/s
//!   (`Blob`): each flies as a round does (D-198: gravity, drag, a ray along each tick's way) and
//!   what it meets catches as D-188's fire has it (`fire_touch`: a thing, a zombie, a spider, a
//!   vehicle's nearest part that burns; a player), and what lands on what does not burn burns on
//!   the ground under it as a pool of fuel (`fire_splash`).
//! - **Hurt** (`dog_struck`): what a round counts is D-30's (a rifle round 3, a pistol round 1).
//!   Into its tank, `TANK_TAKES` (one rifle round): it blows up (`dog_blows`: `Game::explode`
//!   with a reach of `BLAST`, its `TANK` litres thrown out burning). Into a leg, `LEG_TAKES`: the
//!   leg comes off at the joint above. Into its body, `BODY_TAKES`: it is dead, limp.
//! - **Its work** (`Brain`): a robot of the base. It walks a round outside the north yard's fence
//!   (`perimeter`), by the zombies' walk grid (`smart::plan`). A zombie or a spider it sees within
//!   `SEE` it goes after and burns from `FLAME_FROM` in bursts. A player it leaves alone unless
//!   they provoked it (a round or a fist on it, or a provocation of the robots within `ALERT` of
//!   it, or being inside the base's north yard: forgotten `COOL` s after it last saw them), or the
//!   robots are after them, wanted or targeted for termination (the owner, 2026-11-28: "robot dog
//!   should be engaged when robots are after you"; the day before, termination alone was nothing
//!   to it).
//!   Nothing further than `LEASH` off its round. With no player within `REST_FAR` it rests, as
//!   the base's robots do. A fresh one comes `FRESH` s after one is lost.
//! - **Driven by an `Input`** (ahead, sideways, a turn, the flame): the brain writes one each
//!   think, and nothing else reaches the walk or the nozzle, so a player's keys could write it
//!   instead (`Brain::held` leaves it to whoever does).

use super::*;
use crate::smart;
use oxijolt::{
    GroupFilterTableBuilder, HingeConstraint, HingeConstraintSettings, MotorSettings, MotorState,
    SpringSettings,
};

/// The torso's half sizes (m: across, up, along), and its mass (kg).
pub(crate) const TORSO: Vec3 = Vec3::new(0.13, 0.08, 0.36);
const TORSO_KG: f32 = 9.0;
/// The tank on its back: its radius and half length (along the body), where its middle is in the
/// torso's frame, its mass with its fuel (kg; held the same as the fuel goes, a departure).
const TANK_R: f32 = 0.075;
const TANK_HALF: f32 = 0.2;
const TANK_AT: Vec3 = Vec3::new(0.0, TORSO.y + TANK_R + 0.01, -0.06);
const TANK_KG: f32 = 4.2;
/// A leg: the hip's swing hinge on the torso's side, the pitch hinge `HIP_OUT` further out, the
/// thigh and the shin (m), the foot's radius; and the three parts' masses (kg).
const HIP_X: f32 = 0.13;
const HIP_Y: f32 = -0.04;
const HIP_Z: f32 = 0.27;
const HIP_OUT: f32 = 0.07;
const THIGH: f32 = 0.25;
const SHIN: f32 = 0.25;
const FOOT_R: f32 = 0.03;
const LEG_KG: [f32; 3] = [0.9, 1.5, 0.8];
/// All of it (kg).
pub(crate) const MASS: f32 = TORSO_KG + TANK_KG + 4.0 * (LEG_KG[0] + LEG_KG[1] + LEG_KG[2]);
/// The pose it is built in: the thigh back by `REST_HIP`, the knee folded `REST_KNEE` (rad).
const REST_HIP: f32 = 0.6;
const REST_KNEE: f32 = -1.2;
pub(crate) const REST: (f32, f32) = (REST_HIP, REST_KNEE);
pub(crate) const SHIN_LEN: f32 = SHIN;
/// Each hinge's travel from that pose (rad: the swing, the pitch, the knee).
const TRAVEL: [(f32, f32); 3] = [(-1.35, 1.35), (-1.6, 1.3), (-1.4, 1.05)];
/// Each hinge's motor: its spring (N·m/rad), its damping (N·m·s/rad), its most torque (N·m).
const STIFF: [f32; 3] = [500.0, 600.0, 600.0];
const DAMP: [f32; 3] = [25.0, 30.0, 30.0];
const TORQUE: [f32; 3] = [70.0, 90.0, 90.0];
/// The hinges' solver iterations on their island (velocity, position): light legs under a heavy
/// body, as the spider's (AGENTS.md).
const STEPS: (u32, u32) = (40, 8);
/// The torso's middle over its feet's middles, standing (m).
pub(crate) const STAND: f32 = 0.4527;
/// Its feet stand this far out from under its hips (m).
const SPLAY: f32 = 0.02;

/// The trot: a cycle (s), the share of it a foot is down, how high a foot swings (m).
const CYCLE: f32 = 0.36;
const DUTY: f32 = 0.55;
const LIFT: f32 = 0.13;
/// Each leg's place in the cycle: front left, front right, rear left, rear right (the diagonals
/// together).
const OFFSET: [f32; 4] = [0.0, 0.5, 0.5, 0.0];
/// Its trot's pace (m/s), its most sideways and backward, its most turn (rad/s); how fast what it
/// is told changes (m/s², rad/s²).
pub(crate) const TROT: f32 = 1.4;
const SIDE_MOST: f32 = 0.5;
const BACK_MOST: f32 = 0.7;
pub(crate) const TURN_MOST: f32 = 1.6;
const ACCEL: f32 = 3.0;
const TURN_ACCEL: f32 = 8.0;
/// Raibert's gain: a foot lands this far further for each m/s the body goes faster than asked
/// (s), and no further from its place than `REACH` (m).
const PLACE: f32 = 0.16;
const REACH: f32 = 0.2;
/// How much of its tilt its legs take out (1: aimed for a level body; measured: at 1 it pitched
/// onto its nose at a trot, at 0.5 it does not).
const LEVEL: f32 = 0.5;
/// Standing, its motors' springs are this share of the walk's.
const STAND_SOFT: f32 = 0.5;
/// Not told to go, it steps to catch itself no longer than this at a time (s).
const RECOVER: f32 = 1.5;
/// The assist (D-197's, scaled to it): its spring (N·m/rad), damping, cap (N·m); tipped past
/// `ASSIST_GATE` (rad) it is off `ASSIST_OFF` s.
const ASSIST: (f32, f32) = (140.0, 14.0);
pub(crate) const ASSIST_CAP: f32 = 25.0;
const ASSIST_GATE: f32 = 0.6;
const ASSIST_OFF: f32 = 2.0;
/// Down: its back's up under `DOWN_UP` for `DOWN_TICKS`; up again past `UP_AGAIN`.
const DOWN_UP: f32 = 0.5;
const DOWN_TICKS: u32 = 20;
const UP_AGAIN: f32 = 0.8;
/// Down, its back come this much further up than ever since it fell is a get-up getting
/// somewhere: the self-destruct's clock starts again from then, but never past `DOWN_MOST` s from
/// the fall (D-207's third addition).
const BETTER: f32 = 0.25;
pub(crate) const DOWN_MOST: f32 = 60.0;

/// What its tank holds when it blows (L; it never runs dry: the owner, "unlimited fuel"), what
/// leaves the nozzle (L/s) and how fast (m/s), the nozzle's pitch up (rad) and where it is in the
/// torso's frame; a blob every `EVERY` ticks.
pub(crate) const TANK: f32 = 6.0;
pub(crate) const FLOW: f32 = 0.3;
pub(crate) const SPEED: f32 = 12.0;
const NOZZLE_UP: f32 = 0.175;
const NOZZLE: Vec3 = Vec3::new(0.0, TANK_AT.y + 0.02, TORSO.z + 0.06);
const EVERY: u64 = 3;
/// A blob slows by this share of its speed a second, flies at most `BLOB_SECS`, and spreads up to
/// `SPREAD` (rad) off the nozzle's line.
const BLOB_DRAG: f32 = 0.5;
const BLOB_SECS: f32 = 2.5;
const SPREAD: f32 = 0.035;
/// What a round must count into its tank, a leg, its body (D-30's counts).
pub(crate) const TANK_TAKES: u32 = 3;
pub(crate) const LEG_TAKES: u32 = 3;
pub(crate) const BODY_TAKES: u32 = 15;
/// Its tank's blast (m, `Game::explode`'s reach: deadly to players within `BOOM_DEADLY` of it,
/// zombies apart within `BOOM_GIBS` of it, everything loose kicked outward), and how many burning
/// blobs its fuel is thrown out as, how fast at most (m/s).
pub(crate) const BLAST: f32 = 8.0;
const BLAST_BLOBS: usize = 36;
const BLAST_THROW: f32 = 9.0;
/// Unable to move this long (down and not up again, two legs or fewer, or told to go and not
/// getting anywhere), it blows itself up (s).
pub(crate) const SELF_DESTRUCT: f32 = 25.0;
/// A fresh one is set down at the start of the round this long after the last was lost (s), with
/// no player within `REST_FAR` of there.
pub(crate) const FRESH: f32 = 180.0;

/// How often it thinks (ticks).
const THINK: u64 = 6;
/// It sees a zombie or a spider within this (m, a clear line from its nozzle), and goes after
/// nothing further than `LEASH` from its round's nearest corner; a player who provoked it is
/// forgotten `COOL` s after it last saw them (the robots' minute, D-189).
pub(crate) const SEE: f32 = 25.0;
pub(crate) const LEASH: f32 = 60.0;
const COOL: f32 = crate::base::COOL;
/// A provocation within this of it is its own (m, the robots' `ALERT`).
const ALERT: f32 = crate::base::ALERT;
/// Its round's pace (m/s), and how far off the base's fence its round runs (m).
pub(crate) const PATROL: f32 = 1.0;
const OFF_FENCE: f32 = 5.0;
/// It flames from within this (m, across the ground) with a clear line, closes to `CLOSE_TO`, and
/// backs off inside `TOO_NEAR`; its nozzle within `AIM` (rad) of them.
pub(crate) const FLAME_FROM: f32 = 6.0;
const CLOSE_TO: f32 = 4.5;
const TOO_NEAR: f32 = 2.5;
const AIM: f32 = 0.14;
/// A burst and the pause after it (s).
const BURST: f32 = 1.5;
const PAUSE: f32 = 1.0;
/// It plans its way again this often (s), and steers at a point this far along it (m).
const REPLAN: f32 = 1.5;
const AHEAD: f32 = 1.2;
/// With no player within this of it, it rests (m, the robots' `REST_FAR`).
const REST_FAR: f32 = crate::base::REST_FAR;
/// Stuck: not `STUCK_GO` m in `STUCK_SECS` while told to go; it backs off `BACK_SECS`.
const STUCK_SECS: f32 = 3.0;
const STUCK_GO: f32 = 0.3;
const BACK_SECS: f32 = 1.2;

/// The dogs' collision groups: one each, never reused.
const GROUP: u32 = 0x7ffe_0000;
const BLACK: &str = "#101012";
const DARK: &str = "#2a2c30";
const RED: &str = "#ff2a12";

/// What drives a dog: the brain's, or one day a player's keys.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Input {
    /// Ahead (m/s; back when negative), to its left (m/s), a turn to its left (rad/s).
    pub(crate) ahead: f32,
    pub(crate) left: f32,
    pub(crate) turn: f32,
    /// The flame thrower's trigger.
    pub(crate) flame: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Life {
    Up,
    /// Down since this tick.
    Down(u64),
    /// Dead since this tick: its motors off.
    Dead(u64),
}

/// What a dog goes after.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Prey {
    /// A player who provoked it or is targeted for termination, by id.
    Player(u32),
    /// A zombie, by its serial.
    Zombie(u64),
    /// A spider, by its serial.
    Spider(u32),
    /// A hacked unit of the robots' network the robots know of (D-212's 2nd addition).
    Unit(crate::hack::Unit),
}

/// What it is about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Job {
    /// Walking its round (or standing where it was set down, with no round).
    Patrol,
    /// After something.
    Hunt(Prey),
}

/// A dog's mind.
#[derive(Clone, Debug)]
pub(crate) struct Brain {
    pub(crate) job: Job,
    /// Its round's corners (none: it stands where it is), and the one it walks to.
    pub(crate) round: Vec<Vec3>,
    pub(crate) next: usize,
    /// Players who provoked it: their id and when it last saw them (or was provoked).
    pub(crate) angry: Vec<(u32, u64)>,
    /// Held: it does nothing of its own (a test's or a scene's `Input` stands).
    pub(crate) held: bool,
    route: Option<smart::Route>,
    leg: usize,
    plan_at: u64,
    goal: Vec3,
    /// Flaming until this tick, then pausing until the next.
    burst_until: u64,
    pause_until: u64,
    /// Where it was when its progress was last looked at, and when; backing off until.
    was: (Vec3, u64),
    back_until: u64,
    /// Where and when it last got anywhere while told to go (for the self-destruct).
    got: (Vec3, u64),
    /// Asleep on its round with nobody near.
    pub(crate) resting: bool,
    /// Hacked by a player (D-212): its orders drive it, nothing of its own.
    pub(crate) hack: Option<crate::hack::Hacked>,
}

impl Brain {
    fn new() -> Brain {
        Brain {
            job: Job::Patrol,
            round: Vec::new(),
            next: 0,
            angry: Vec::new(),
            held: false,
            route: None,
            leg: 0,
            plan_at: 0,
            goal: Vec3::ZERO,
            burst_until: 0,
            pause_until: 0,
            was: (Vec3::ZERO, 0),
            back_until: 0,
            got: (Vec3::ZERO, 0),
            resting: false,
            hack: None,
        }
    }
}

/// A leg's bodies and hinges, from the body out.
#[derive(Clone, Debug)]
pub(crate) struct Leg {
    pub(crate) parts: [BodyId; 3],
    hinges: [ConstraintId<HingeConstraint>; 3],
    /// Shot off at this joint (0 the hip's swing, 1 its pitch, 2 the knee).
    pub(crate) off: Option<usize>,
    /// What rounds have counted into it.
    shots: u32,
    /// Its foot's place in the level frame (x left, z ahead of the torso's middle), where its
    /// swing began, and whether it was down last tick.
    at: Vec3,
    from: Vec3,
    down: bool,
}

/// A fire dog.
pub(crate) struct Dog {
    pub(crate) serial: u32,
    pub(crate) torso: BodyId,
    pub(crate) tank: BodyId,
    tank_weld: Option<ConstraintId<FixedConstraint>>,
    pub(crate) legs: [Leg; 4],
    /// Its drawn parts: the torso's first, then the tank's, then the legs'.
    pub(crate) objs: Vec<usize>,
    pub(crate) life: Life,
    pub(crate) input: Input,
    /// What it is told, eased: ahead and left (m/s), the turn (rad/s).
    go: Vec3,
    turn: f32,
    /// The trot: stepping, and where in the cycle.
    stepping: bool,
    phase: f32,
    /// Its heading (rad, 0 is +z), kept while its nose points up or down; and the heading it
    /// should have by what it was told.
    yaw: f32,
    heading: f32,
    /// Its speed in its level frame, smoothed.
    sway: Vec3,
    /// When it was last told to go, or stood (for `RECOVER`).
    untold: u64,
    /// Its motors' springs are at their standing softness.
    soft: bool,
    /// How high it holds its middle over its feet (m): it rises from a crouch after a get-up.
    height: f32,
    /// Ticks its back has been off level; the assist off until.
    tipped: u32,
    assist_off: u64,
    /// Its tank's and its body's shots, whether its tank has gone.
    tank_shots: u32,
    body_shots: u32,
    pub(crate) blown: bool,
    /// Who last shot it (a player's id) and when.
    shot_by: Option<(u32, u64)>,
    pub(crate) brain: Brain,
    /// Unable to move since (for the self-destruct).
    pub(crate) helpless: Option<u64>,
    /// Its get-up (D-207's third addition): what it is doing down and how far it has got.
    pub(crate) rising: Rising,
    /// Its numbers, for the measures: blobs thrown, falls, get-ups.
    pub(crate) thrown: u32,
    pub(crate) falls: u32,
    pub(crate) rose: u32,
}

/// Burning fuel in the air.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Blob {
    pub(crate) at: Vec3,
    vel: Vec3,
    born: u64,
    litres: f32,
    dog: u32,
}

/// The walk's numbers, as the constants unless a measure turns them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tune {
    pub(crate) cycle: f32,
    pub(crate) duty: f32,
    pub(crate) lift: f32,
    pub(crate) place: f32,
    /// How much of its tilt its legs take out (1: aimed for a level body).
    pub(crate) level: f32,
    /// How hard it holds the heading (rad/s a rad) and the speed (a share) it is told.
    pub(crate) hold: (f32, f32),
    pub(crate) assist: (f32, f32),
    pub(crate) cap: f32,
    /// The motors' springs, damping and torques, times these.
    pub(crate) stiff: f32,
    pub(crate) damp: f32,
    pub(crate) torque: f32,
    /// The hinges' solver iterations (velocity, position).
    pub(crate) steps: (u32, u32),
}

impl Default for Tune {
    fn default() -> Tune {
        Tune {
            cycle: CYCLE,
            duty: DUTY,
            lift: LIFT,
            place: PLACE,
            level: LEVEL,
            hold: (2.5, 0.0),
            assist: ASSIST,
            cap: ASSIST_CAP,
            stiff: 1.0,
            damp: 1.0,
            torque: 1.0,
            steps: STEPS,
        }
    }
}

/// Where a dog down is (D-207's third addition): by its roll about its length.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Lying {
    #[default]
    Belly,
    Side,
    Back,
}

/// A dog's get-up as it goes.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Rising {
    /// Where it lies now, since when (tick).
    pub(crate) lying: Lying,
    pub(crate) since: u64,
    /// The most upright it has been since it went down (its back's up, world y), and when it last
    /// got further (tick): the self-destruct's clock restarts from then.
    pub(crate) best: f32,
    pub(crate) better_at: u64,
    /// Held as built until this tick (a test's start from rest).
    pub(crate) still_until: u64,
    /// It has started (settled after its fall).
    pub(crate) going: bool,
    /// What the assist gave it while down: N·m·s in all, and its most (N·m).
    pub(crate) assist_nms: f32,
    pub(crate) assist_most: f32,
}

/// The get-up's numbers (D-207's third addition), as the constants unless a measure turns them
/// (play's `dog_rise_probe` reads them from `RISE_*`). Swings are toward the side it lies on
/// (positive) or away from it; pitch and knee absolute (as built is `REST`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rise {
    /// Down and spinning faster than `settle` rad/s, it waits (`wait` s at most) before it starts.
    pub(crate) wait: f32,
    pub(crate) settle: f32,
    /// The robots' assist (D-197, its cap as standing) while it is down.
    pub(crate) assist: bool,
    /// Rolled past `back` (rad) it is on its back; under `belly`, on its belly.
    pub(crate) back: f32,
    pub(crate) belly: f32,
    /// A leg held straight: its pitch and knee.
    pub(crate) straight: (f32, f32),
    /// On a side: the upper legs' swing (held straight), the under legs' swing, pitch and knee.
    pub(crate) side_up: f32,
    pub(crate) side_under: f32,
    pub(crate) side_under_leg: (f32, f32),
    /// On its back: the low legs' swing, pitch and knee; the high legs' swing (held straight),
    /// thrown there every `rock` s (0: held) after being drawn up to `rock_top` away from the low
    /// side over `rock_rise` of the rock.
    pub(crate) back_low: f32,
    pub(crate) back_low_leg: (f32, f32),
    pub(crate) back_high: f32,
    pub(crate) rock: f32,
    pub(crate) rock_top: f32,
    pub(crate) rock_rise: f32,
    /// On its belly: its feet this far under its middle (m) as it comes down onto them.
    pub(crate) crouch: f32,
}

impl Default for Rise {
    fn default() -> Rise {
        Rise {
            wait: 1.0,
            settle: 1.0,
            // (measured: without it 4 of 72 starts on its back rose in a sweep of the rock's
            // numbers; with it 24 of 24 from either side and its back, and 24 of 24 capped at 10)
            assist: true,
            back: 2.0,
            // (0.7: it lay propped on its four straight legs at a roll of 0.76 to 0.83, measured)
            belly: 0.85,
            straight: (0.15, -0.3),
            side_up: 0.0,
            side_under: -0.3,
            side_under_leg: (1.25, -2.5),
            // (0.4, straight: 0 of 3 with the assist; 1.2, into the ground: none, it pushed
            // itself back over its tank)
            back_low: -0.6,
            back_low_leg: (0.15, -0.3),
            back_high: 1.35,
            // (held, no rock: 0 of 3 with the assist)
            rock: 1.0,
            rock_top: 1.0,
            rock_rise: 0.6,
            crouch: 0.22,
        }
    }
}

/// The world's fire dogs.
#[derive(Default)]
pub(crate) struct Dogs {
    /// A test's game makes the base's dog only with this set before its first step (and
    /// `base.on`); a server by the world's `firedog` setting.
    pub(crate) on: bool,
    pub(crate) made: bool,
    pub(crate) list: Vec<Dog>,
    made_ever: u32,
    pub(crate) blobs: Vec<Blob>,
    rng: u32,
    pub(crate) tune: Tune,
    /// The get-up's numbers.
    pub(crate) rise: Rise,
    /// The assist off, for a measure.
    pub(crate) no_assist: bool,
    /// What its blobs did: lit something, landed as burning fuel, went out in the air.
    pub(crate) lit: u32,
    pub(crate) splashed: u32,
    pub(crate) spent: u32,
    /// Where the furthest blob landed from where it left (m, across the ground).
    pub(crate) far: f32,
    /// Its cost: all the ticks' time in `dogs_tick` (µs) and how many.
    pub(crate) cost: (f64, u64),
    /// A dog with nobody near rests (off in a test's game unless it asks; on in the town's).
    pub(crate) rest: bool,
    /// Every dog walks straight at what it goes for, no way planned (a measure's bare floor).
    pub(crate) straight: bool,
    /// The base keeps a dog: a fresh one for one lost.
    keeps: bool,
    /// When the base's dog was lost (a fresh one after `FRESH`).
    lost_at: Option<u64>,
    /// The blasts: how many, and the hardest kick one gave a loose body (m/s) and how far the
    /// furthest body it moved was (m), for the measure.
    pub(crate) blasts: u32,
    /// For pictures: the scene and whether each step of it has been done.
    demo_done: [bool; 4],
    demo_join: Option<u64>,
}

/// A leg's side: 1 the left (+x), −1 the right.
fn side(leg: usize) -> f32 {
    if leg % 2 == 0 { 1.0 } else { -1.0 }
}

/// A leg's swing hinge in the torso's frame.
fn hip(leg: usize) -> Vec3 {
    Vec3::new(
        side(leg) * HIP_X,
        HIP_Y,
        if leg < 2 { HIP_Z } else { -HIP_Z },
    )
}

/// Where a leg's foot stands in the level frame, of the torso's middle (its height left 0).
fn stand_at(leg: usize) -> Vec3 {
    let h = hip(leg);
    Vec3::new(h.x + side(leg) * (HIP_OUT + SPLAY), 0.0, h.z)
}

/// The three hinges' angles (the swing, the pitch, the knee: as built is `REST_*`) that put leg
/// `leg`'s foot at `foot` in the torso's frame; held to what the leg reaches.
pub(crate) fn leg_angles(leg: usize, foot: Vec3) -> [f32; 3] {
    let rel = foot - hip(leg);
    let e = side(leg) * HIP_OUT;
    let (x, y) = (rel.x, -rel.y);
    let d = (x * x + y * y - e * e).max(0.01).sqrt();
    let mut a = (-y).atan2(x) - (-d).atan2(e);
    if a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    } else if a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    let r = (d * d + rel.z * rel.z)
        .sqrt()
        .clamp(0.14, THIGH + SHIN - 0.004);
    let phi = (-rel.z).atan2(d);
    let alpha = ((THIGH * THIGH + r * r - SHIN * SHIN) / (2.0 * THIGH * r))
        .clamp(-1.0, 1.0)
        .acos();
    let beta = ((THIGH * THIGH + SHIN * SHIN - r * r) / (2.0 * THIGH * SHIN))
        .clamp(-1.0, 1.0)
        .acos();
    [a, phi + alpha, beta - std::f32::consts::PI]
}

/// The dog's drawn parts: the torso's, the tank's, and a leg's three.
fn looks_torso() -> Vec<Vis> {
    let gloss = || json!({"hex": BLACK, "metal": "gloss"});
    let dark = || json!({"hex": DARK, "metal": "gloss"});
    let part = |kind, dims: [f32; 3], at, rot, colour| Vis {
        kind,
        dims,
        at,
        rot,
        colour,
    };
    let along = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let t = TORSO;
    vec![
        // the body: a slab, its shoulders and haunches broader
        part(
            "box",
            [t.x * 0.85, t.y, t.z * 0.62],
            Vec3::ZERO,
            Quat::IDENTITY,
            gloss(),
        ),
        part(
            "box",
            [t.x, t.y * 0.9, 0.08],
            Vec3::new(0.0, 0.0, HIP_Z),
            Quat::IDENTITY,
            dark(),
        ),
        part(
            "box",
            [t.x, t.y * 0.9, 0.08],
            Vec3::new(0.0, 0.0, -HIP_Z),
            Quat::IDENTITY,
            dark(),
        ),
        // its head: a wedge of a sensor block, a red band of an eye across it
        part(
            "box",
            [t.x * 0.6, t.y * 0.7, 0.05],
            Vec3::new(0.0, 0.01, t.z - 0.03),
            Quat::IDENTITY,
            gloss(),
        ),
        part(
            "box",
            [t.x * 0.5, 0.012, 0.006],
            Vec3::new(0.0, 0.03, t.z + 0.021),
            Quat::IDENTITY,
            json!({"glow": RED}),
        ),
        // the nozzle: a pipe from the tank over its shoulders, a wider shroud at its mouth
        part(
            "cyl",
            [0.11, 0.016, 0.0],
            Vec3::new(0.0, NOZZLE.y, NOZZLE.z - 0.13),
            along,
            dark(),
        ),
        part(
            "cyl",
            [0.035, 0.028, 0.0],
            Vec3::new(0.0, NOZZLE.y, NOZZLE.z - 0.035),
            along,
            gloss(),
        ),
        // (its pilot light)
        part(
            "box",
            [0.008, 0.008, 0.004],
            Vec3::new(0.0, NOZZLE.y - 0.036, NOZZLE.z),
            Quat::IDENTITY,
            json!({"glow": "#ff8a20"}),
        ),
    ]
}

fn looks_tank() -> Vec<Vis> {
    // (the tank's body lies along the dog: its own Y is the dog's length, its -Z the dog's up)
    let band = |y: f32| Vis {
        kind: "cyl",
        dims: [0.015, TANK_R + 0.006, 0.0],
        at: Vec3::new(0.0, y, 0.0),
        rot: Quat::IDENTITY,
        colour: json!({"hex": BLACK, "metal": "gloss"}),
    };
    vec![
        Vis {
            kind: "cyl",
            dims: [TANK_HALF, TANK_R, 0.0],
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            colour: json!({"hex": "#5a1512", "metal": "gloss"}),
        },
        band(0.12),
        band(-0.12),
        // (its filler cap, on top)
        Vis {
            kind: "cyl",
            dims: [0.02, 0.025, 0.0],
            at: Vec3::new(0.0, -0.05, -(TANK_R + 0.012)),
            rot: Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            colour: json!({"hex": DARK, "metal": "gloss"}),
        },
    ]
}

fn looks_leg(part: usize) -> Vec<Vis> {
    let gloss = || json!({"hex": BLACK, "metal": "gloss"});
    match part {
        0 => vec![Vis {
            kind: "cyl",
            dims: [0.05, 0.045, 0.0],
            at: Vec3::ZERO,
            rot: Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            colour: json!({"hex": DARK, "metal": "gloss"}),
        }],
        1 => vec![
            Vis {
                kind: "box",
                dims: [0.022, THIGH / 2.0 + 0.02, 0.04],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: gloss(),
            },
            // (its knee's motor)
            Vis {
                kind: "cyl",
                dims: [0.03, 0.04, 0.0],
                at: Vec3::new(0.0, -THIGH / 2.0, 0.0),
                rot: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                colour: json!({"hex": DARK, "metal": "gloss"}),
            },
        ],
        _ => vec![
            Vis {
                kind: "cap",
                dims: [SHIN / 2.0 - 0.01, 0.02, 0.0],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: gloss(),
            },
            // (its foot's rubber ball)
            Vis {
                kind: "cap",
                dims: [0.004, FOOT_R, 0.0],
                at: Vec3::new(0.0, -SHIN / 2.0, 0.0),
                rot: Quat::IDENTITY,
                colour: json!({"hex": "#18181a"}),
            },
        ],
    }
}

impl Dog {
    /// Every body of it still on it.
    pub(crate) fn bodies(&self) -> Vec<BodyId> {
        let mut out = vec![self.torso];
        if !self.blown {
            out.push(self.tank);
        }
        for l in &self.legs {
            let n = l.off.unwrap_or(3);
            out.extend_from_slice(&l.parts[..n]);
        }
        out
    }

    /// Every body it was made of.
    fn all_bodies(&self) -> Vec<BodyId> {
        let mut out = vec![self.torso, self.tank];
        for l in &self.legs {
            out.extend_from_slice(&l.parts);
        }
        out
    }

    pub(crate) fn stepping(&self) -> bool {
        self.stepping
    }

    pub(crate) fn up(&self) -> bool {
        self.life == Life::Up
    }

    pub(crate) fn dead(&self) -> bool {
        matches!(self.life, Life::Dead(_))
    }

    /// Legs still whole.
    pub(crate) fn legs_on(&self) -> usize {
        self.legs.iter().filter(|l| l.off.is_none()).count()
    }
}

impl Game {
    /// A fire dog standing at `feet` facing `yaw` (0 is +z), with no round: it stands where
    /// it is until something to burn comes. Its index.
    pub(crate) fn spawn_dog(
        &mut self,
        feet: Vec3,
        yaw: f32,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let feet = self.not_under_hills(feet);
        self.spawn_dog_turned(
            feet + Vec3::Y * (FOOT_R + STAND),
            Quat::from_rotation_y(yaw),
        )
    }

    /// A fire dog built in its standing pose with its torso's middle at `centre`, turned `turn`
    /// (a test's or a scene's: on its side or its back, to fall from there). Its index.
    pub(crate) fn spawn_dog_turned(
        &mut self,
        centre: Vec3,
        turn: Quat,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let serial = self.dogs.made_ever;
        self.dogs.made_ever += 1;
        let tune = self.dogs.tune;
        let table = GroupFilterTableBuilder::new(1)?.build();
        let group = CollisionGroup::new(&table, GROUP + serial, 0)?;
        let nose = (turn * Vec3::Z).with_y(0.0);
        let yaw = if nose.length() > 0.1 {
            nose.x.atan2(nose.z)
        } else {
            0.0
        };
        let place = |local: Vec3| centre + turn * local;
        let world = &mut self.world;
        let mut body = |shape: &Shape,
                        at: Vec3,
                        rot: Quat,
                        mass: f32,
                        friction: f32|
         -> Result<BodyId, Box<dyn std::error::Error>> {
            Ok(world.create_body(
                shape,
                &BodySettings::new_dynamic()
                    .position(v3(at))
                    .rotation(rot.into())
                    .mass(mass)
                    .friction(friction)
                    .collision_group(group.clone()),
            )?)
        };
        let torso = body(&Shape::new_box(TORSO.into())?, centre, turn, TORSO_KG, 0.6)?;
        let along = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let tank = body(
            &Shape::new_cylinder(TANK_HALF, TANK_R)?,
            place(TANK_AT),
            turn * along,
            TANK_KG,
            0.5,
        )?;
        let mut made: Vec<[BodyId; 3]> = Vec::new();
        let hip_rot = Quat::from_rotation_x(REST_HIP);
        let shin_rot = Quat::from_rotation_x(REST_HIP + REST_KNEE);
        for leg in 0..4 {
            let a = hip(leg);
            let p = a + Vec3::X * side(leg) * HIP_OUT;
            let knee = p + hip_rot * Vec3::NEG_Y * THIGH;
            let block = body(
                &Shape::new_box(oxijolt::Vec3::new(HIP_OUT / 2.0, 0.04, 0.05))?,
                place((a + p) / 2.0),
                turn,
                LEG_KG[0],
                0.6,
            )?;
            let thigh = body(
                &Shape::new_capsule(THIGH / 2.0, 0.035)?,
                place(p + hip_rot * Vec3::NEG_Y * (THIGH / 2.0)),
                turn * hip_rot,
                LEG_KG[1],
                0.6,
            )?;
            let shin = body(
                &Shape::new_capsule(SHIN / 2.0, FOOT_R)?,
                place(knee + shin_rot * Vec3::NEG_Y * (SHIN / 2.0)),
                turn * shin_rot,
                LEG_KG[2],
                1.3,
            )?;
            made.push([block, thigh, shin]);
        }
        let weld = self.world.create_constraint(
            torso,
            tank,
            &FixedConstraintSettings::new(
                v3(place(TANK_AT)),
                (turn * Vec3::X).normalize().into(),
                (turn * Vec3::Y).normalize().into(),
            ),
        )?;
        let mut legs: Vec<Leg> = Vec::new();
        for (leg, parts) in made.into_iter().enumerate() {
            let a = hip(leg);
            let p = a + Vec3::X * side(leg) * HIP_OUT;
            let knee = p + hip_rot * Vec3::NEG_Y * THIGH;
            let z = (turn * Vec3::Z).normalize();
            let x = (turn * Vec3::X).normalize();
            let y = (turn * Vec3::Y).normalize();
            let joints = [
                (torso, parts[0], place(a), z, x),
                (parts[0], parts[1], place(p), x, y),
                (parts[1], parts[2], place(knee), x, y),
            ];
            let mut hinges = Vec::new();
            for (k, (parent, child, at, axis, normal)) in joints.into_iter().enumerate() {
                let id = self.world.create_constraint(
                    parent,
                    child,
                    &HingeConstraintSettings::new(v3(at), axis.into(), normal.into())
                        .limits(TRAVEL[k].0, TRAVEL[k].1)
                        .solver_steps(tune.steps.0, tune.steps.1)
                        .motor(
                            MotorSettings::default()
                                .spring(SpringSettings::StiffnessAndDamping {
                                    stiffness: STIFF[k] * tune.stiff,
                                    damping: DAMP[k] * tune.damp,
                                })
                                .torque_limits(-TORQUE[k] * tune.torque, TORQUE[k] * tune.torque),
                        ),
                )?;
                if let Ok(mut c) = self.world.constraint_mut(id) {
                    c.set_motor_state(MotorState::Position);
                    let _ = c.set_target_angle(0.0);
                }
                hinges.push(id);
            }
            legs.push(Leg {
                parts,
                hinges: [hinges[0], hinges[1], hinges[2]],
                off: None,
                shots: 0,
                at: stand_at(leg),
                from: stand_at(leg),
                down: true,
            });
        }
        let mut objs = vec![
            self.add_obj(Some(torso), None, looks_torso()),
            self.add_obj(Some(tank), None, looks_tank()),
        ];
        for l in &legs {
            for (k, &b) in l.parts.iter().enumerate() {
                objs.push(self.add_obj(Some(b), None, looks_leg(k)));
            }
        }
        let legs: [Leg; 4] = legs.try_into().map_err(|_| "a dog has four legs")?;
        self.dogs.list.push(Dog {
            serial,
            torso,
            tank,
            tank_weld: Some(weld),
            legs,
            objs,
            life: Life::Up,
            input: Input::default(),
            go: Vec3::ZERO,
            turn: 0.0,
            stepping: false,
            phase: 0.0,
            yaw,
            heading: yaw,
            sway: Vec3::ZERO,
            untold: 0,
            soft: false,
            height: STAND,
            tipped: 0,
            assist_off: 0,
            tank_shots: 0,
            body_shots: 0,
            blown: false,
            shot_by: None,
            brain: Brain::new(),
            helpless: None,
            rising: Rising::default(),
            thrown: 0,
            falls: 0,
            rose: 0,
        });
        Ok(self.dogs.list.len() - 1)
    }

    /// The base's dog on its round outside the north yard's fence, at the end of the first step
    /// after the robots' traffic: with the world's `firedog` setting on (or `PLAY_FIREDOG=1`), and
    /// the base made; a test's game only with `dogs.on` (and `base.on`).
    pub(crate) fn make_dogs(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.dogs.made {
            return Ok(());
        }
        self.dogs.made = true;
        self.dogs.rest = true;
        let env = std::env::var("PLAY_FIREDOG").ok();
        let on = match env.as_deref() {
            Some("0") => false,
            Some(_) => true,
            None => self.dogs.on || (!cfg!(test) && self.settings.on(crate::settings::K::Firedog)),
        };
        let Some(b) = self.city.base.clone() else {
            return Ok(());
        };
        if !on || !self.base.made {
            return Ok(());
        }
        self.dogs.keeps = true;
        // (for pictures it does not rest)
        if std::env::var_os("PLAY_FIREDOG_DEMO").is_some() {
            self.dogs.rest = false;
        }
        self.dog_on_round(perimeter(&b))?;
        Ok(())
    }

    /// Which dog `body` is part of, and which part: 0 its torso, 1 its tank, 2 + 3·leg + joint
    /// a leg's.
    pub(crate) fn dog_of(&self, body: BodyId) -> Option<(usize, usize)> {
        self.dogs.list.iter().enumerate().find_map(|(d, dog)| {
            if dog.torso == body {
                return Some((d, 0));
            }
            if dog.tank == body {
                return Some((d, 1));
            }
            dog.legs.iter().enumerate().find_map(|(l, leg)| {
                leg.parts
                    .iter()
                    .position(|&p| p == body)
                    .map(|k| (d, 2 + 3 * l + k))
            })
        })
    }

    /// Dog `d`'s torso: where, how turned, how fast, how fast turning.
    pub(crate) fn dog_state(&self, d: usize) -> Option<(Vec3, Quat, Vec3, Vec3)> {
        let b = self.world.body(self.dogs.list[d].torso).ok()?;
        Some((
            Vec3::from(b.position()),
            Quat::from(b.rotation()),
            Vec3::from(b.linear_velocity()),
            Vec3::from(b.angular_velocity()),
        ))
    }

    /// Its nozzle's mouth and the way it points.
    pub(crate) fn dog_nozzle(&self, d: usize) -> Option<(Vec3, Vec3)> {
        let (p, q, _, _) = self.dog_state(d)?;
        let dir = q * Vec3::new(0.0, NOZZLE_UP.sin(), NOZZLE_UP.cos());
        Some((p + q * NOZZLE, dir))
    }

    /// Before the step: every dog's mind (each `THINK` ticks), its walk, its flame; and the
    /// burning fuel in the air.
    pub(crate) fn dogs_tick(&mut self) {
        if self.dogs.list.is_empty() && self.dogs.blobs.is_empty() && !self.dogs.keeps {
            return;
        }
        let from = Instant::now();
        self.dogs_fresh();
        for d in 0..self.dogs.list.len() {
            if self.dog_state(d).is_none() {
                // (taken away by a spell: nothing of it is left to drive)
                if !self.dogs.list[d].dead() {
                    self.dogs.list[d].life = Life::Dead(self.tick);
                }
                continue;
            }
            if (self.tick + d as u64) % THINK == 0 {
                self.dog_think(d);
            }
            if self.dogs.list[d].brain.resting {
                continue;
            }
            self.dog_drive(d);
            self.dog_flame(d);
        }
        self.blobs_tick();
        self.dogs.cost.0 += from.elapsed().as_secs_f64() * 1e6;
        self.dogs.cost.1 += 1;
    }

    // ------------------------------------------------------------ the walk
    /// Dog `d`'s legs for this tick: fallen or not, its trot's feet, the hinges aimed, the assist.
    fn dog_drive(&mut self, d: usize) {
        let tick = self.tick;
        let Some((pos, rot, vel, ang)) = self.dog_state(d) else {
            return;
        };
        let up = rot * Vec3::Y;
        let no_assist = self.dogs.no_assist;
        let tune = self.dogs.tune;
        let dog = &mut self.dogs.list[d];
        let nose = (rot * Vec3::Z).with_y(0.0);
        if nose.length() > 0.3 {
            dog.yaw = nose.x.atan2(nose.z);
        }
        match dog.life {
            Life::Dead(_) => return,
            Life::Up => {
                dog.tipped = if up.y < DOWN_UP { dog.tipped + 1 } else { 0 };
                if dog.tipped >= DOWN_TICKS {
                    dog.life = Life::Down(tick);
                    dog.falls += 1;
                    dog.stepping = false;
                    dog.rising = Rising {
                        since: tick,
                        best: up.y,
                        better_at: tick,
                        ..Rising::default()
                    };
                    println!(
                        "play: the fire dog {} t={:.1}: down at ({:.1}, {:.1})",
                        dog.serial,
                        tick as f32 * DT,
                        pos.x,
                        pos.z
                    );
                }
            }
            Life::Down(since) => {
                dog.tipped = if up.y > UP_AGAIN && ang.length() < 2.0 {
                    dog.tipped + 1
                } else {
                    0
                };
                if dog.tipped >= 10 {
                    dog.life = Life::Up;
                    dog.rose += 1;
                    dog.tipped = 0;
                    // (from a crouch, its feet under its hips, rising along a path)
                    dog.height = 0.2;
                    dog.go = Vec3::ZERO;
                    dog.turn = 0.0;
                    dog.heading = dog.yaw;
                    for (l, leg) in dog.legs.iter_mut().enumerate() {
                        leg.at = stand_at(l);
                        leg.from = leg.at;
                        leg.down = true;
                    }
                    println!(
                        "play: the fire dog {} t={:.1}: on its belly again after {:.1} s",
                        dog.serial,
                        tick as f32 * DT,
                        (tick - since) as f32 * DT
                    );
                } else {
                    self.dog_rise(d, since, rot, ang);
                    return;
                }
            }
        }
        let dog = &mut self.dogs.list[d];
        // ---- what it is told, eased
        let i = dog.input;
        let want = Vec3::new(
            i.left.clamp(-SIDE_MOST, SIDE_MOST),
            0.0,
            i.ahead.clamp(-BACK_MOST, TROT),
        );
        let dv = want - dog.go;
        dog.go += dv.clamp_length_max(ACCEL * DT);
        let dw = i.turn.clamp(-TURN_MOST, TURN_MOST) - dog.turn;
        dog.turn += dw.clamp(-TURN_ACCEL * DT, TURN_ACCEL * DT);
        dog.height = (dog.height + 0.35 * DT).min(STAND);
        // ---- the level frame: its heading, the world's up
        let level = Quat::from_rotation_y(dog.yaw);
        let tilt = level.inverse() * rot;
        // (its speed over the ground, smoothed over its steps' own sway)
        let now = (level.inverse() * vel).with_y(0.0);
        dog.sway += (now - dog.sway) * (DT / 0.12);
        let v = dog.sway;
        // (held to what it is told: the heading it should have by now, and the speed)
        dog.heading = turn_to(0.0, dog.heading + dog.turn * DT);
        let behind = turn_to(dog.yaw, dog.heading).clamp(-0.5, 0.5);
        dog.heading = turn_to(0.0, dog.yaw + behind);
        // (only while it is told to go or to turn: standing, it stands)
        let told = dog.go.length() > 0.03 || dog.turn.abs() > 0.05;
        if !told {
            dog.heading = dog.yaw;
        }
        let w = dog.turn
            + if told {
                (behind * tune.hold.0).clamp(-1.0, 1.0)
            } else {
                0.0
            };
        let go = dog.go + ((dog.go - v) * tune.hold.1).clamp_length_max(0.4);
        let off = dog
            .legs
            .iter()
            .enumerate()
            .filter(|(_, l)| l.off.is_none())
            .map(|(l, leg)| (leg.at - stand_at(l)).length())
            .fold(0.0f32, f32::max);
        // (told to go, it steps; not told, only while a shove carries it, and no longer than
        // `RECOVER` s at a time: stepping on the spot has its own sway, measured, and would keep
        // itself going)
        let told_go = dog.go.length() > 0.03 || dog.turn.abs() > 0.05;
        let carried = (v - dog.go).length() > if dog.stepping { 0.4 } else { 0.6 } || off > 0.15;
        if told_go || !dog.stepping {
            dog.untold = tick;
        }
        let moving = told_go || (carried && (tick - dog.untold) as f32 * DT < RECOVER);
        if !dog.stepping && moving {
            dog.stepping = true;
            dog.phase = 0.0;
        }
        if dog.stepping {
            dog.phase = (dog.phase + DT / tune.cycle).fract();
        }
        let mut all_down = true;
        let mut landed: Vec<usize> = Vec::new();
        let stride = tune.duty * tune.cycle;
        for (l, leg) in dog.legs.iter_mut().enumerate() {
            let ph = (dog.phase + OFFSET[l]).fract();
            let down = !dog.stepping || ph < tune.duty;
            let mut lift = 0.0;
            if down {
                if !leg.down {
                    landed.push(l);
                }
                // (drawn back under the body at the speed asked, round the turn asked)
                if dog.stepping {
                    leg.at.x -= (go.x + w * leg.at.z) * DT;
                    leg.at.z -= (go.z - w * leg.at.x) * DT;
                }
            } else {
                all_down = false;
                if leg.down {
                    leg.from = leg.at;
                }
                let s = (ph - tune.duty) / (1.0 - tune.duty);
                let n = stand_at(l);
                let round = Vec3::new(w * n.z, 0.0, -w * n.x);
                let mut step = (go + round) * (stride / 2.0) + (v - go) * tune.place;
                step = step.clamp_length_max(REACH);
                let e = s * s * (3.0 - 2.0 * s);
                // (over the ground it leaves and lands still: against the body it starts and
                // ends going back as the ground does, so it neither scuffs nor brakes)
                let back = Vec3::new(go.x + w * n.z, 0.0, go.z - w * n.x)
                    * ((1.0 - tune.duty) * tune.cycle);
                leg.at = leg.from.lerp(n + step + back, e) - back * s;
                // (up quickly, down gently)
                lift = tune.lift * (std::f32::consts::PI * s.powf(0.7)).sin();
            }
            leg.down = down;
            if leg.off.is_some() {
                continue;
            }
            let foot_level = Vec3::new(leg.at.x, -dog.height + lift, leg.at.z);
            // (aimed for a level body: tipped, its legs push it back; not past a real tip)
            let foot = if up.y > 0.7 {
                Quat::IDENTITY.slerp(tilt, tune.level).inverse() * foot_level
            } else {
                foot_level
            };
            let q = leg_angles(l, foot);
            aim_leg(
                &mut self.world,
                leg,
                [q[0], q[1] - REST_HIP, q[2] - REST_KNEE],
            );
        }
        if dog.stepping && !moving && all_down {
            dog.stepping = false;
        }
        // (standing, its motors' springs at `STAND_SOFT` of the walk's: at the walk's own its
        // light legs twitch on the ground and it creeps, measured; back to the walk's as it steps)
        let soft = !dog.stepping;
        if soft != dog.soft {
            dog.soft = soft;
            let k = if soft { STAND_SOFT } else { 1.0 };
            for leg in dog.legs.iter() {
                for j in 0..leg.off.unwrap_or(3) {
                    if let Ok(mut c) = self.world.constraint_mut(leg.hinges[j]) {
                        let _ = c.set_motor_settings(
                            MotorSettings::default()
                                .spring(SpringSettings::StiffnessAndDamping {
                                    stiffness: STIFF[j] * tune.stiff * k,
                                    damping: DAMP[j] * tune.damp,
                                })
                                .torque_limits(-TORQUE[j] * tune.torque, TORQUE[j] * tune.torque),
                        );
                    }
                }
            }
        }
        // ---- the assist (D-197's): toward level, never its heading; off at a knock
        let tip = up.y.clamp(-1.0, 1.0).acos();
        if tip > ASSIST_GATE {
            dog.assist_off = tick + (ASSIST_OFF / DT) as u64;
        }
        let assisted = !no_assist && tick >= dog.assist_off;
        let torso = dog.torso;
        let serial = dog.serial;
        if assisted {
            let mut bias = Vec3::ZERO;
            let tau = lab::march::tilt_torque(
                rot,
                level,
                ang,
                tune.cap,
                0.0,
                &mut bias,
                0.0,
                0.0,
                tune.assist,
                DT,
            );
            if tau.length() > 1e-4
                && let Ok(mut b) = self.world.body_mut(torso)
            {
                let _ = b.add_torque(tau.into());
            }
        }
        // ---- a foot set down: its servo and its rubber on the ground, heard
        for l in landed {
            if l < 2 {
                let at = pos + rot * (hip(l) - Vec3::Y * STAND);
                if self.someone_within(at, 45.0) {
                    self.event("dog_step", at, json!({"dog": serial}));
                }
            }
        }
    }

    /// Dog `d` down since `since`, turned `rot`, spinning `ang`: its get-up for this tick (D-207's
    /// third addition). By its roll about its length it lies on its back, a side or its belly:
    /// on its back the legs on its low side are swung in against its belly and the high ones
    /// thrown over toward the low side every `Rise::rock` s (drawn back up slowly, thrown fast), so
    /// their weight and their swing roll it off its tank onto that side; on a side the legs under
    /// it are tucked and the upper ones held straight out before it, so their weight tips it onto
    /// its belly; on its belly its feet go under its hips and it stands. The robots' assist (D-197,
    /// its cap as standing) helps while it is down. Settled after its fall first (`Rise::settle`).
    fn dog_rise(&mut self, d: usize, since: u64, rot: Quat, ang: Vec3) {
        let tick = self.tick;
        let r = self.dogs.rise;
        let tune = self.dogs.tune;
        let no_assist = self.dogs.no_assist;
        let dog = &mut self.dogs.list[d];
        let up = rot * Vec3::Y;
        let roll = (-(rot * Vec3::X).y).atan2(up.y);
        // (the side it lies toward: 1 its left, -1 its right)
        let s = if roll >= 0.0 { 1.0 } else { -1.0 };
        let a = roll.abs();
        if up.y > dog.rising.best + BETTER {
            dog.rising.best = up.y;
            dog.rising.better_at = tick;
        }
        let down_for = tick.saturating_sub(since) as f32 * DT;
        let still = tick < dog.rising.still_until
            || (!dog.rising.going && ang.length() > r.settle && down_for < r.wait);
        if !still {
            dog.rising.going = true;
        }
        // (each a little past where it is entered before it is left)
        let was = dog.rising.lying;
        let lying = if a > r.back + if was == Lying::Back { -0.15 } else { 0.0 } {
            Lying::Back
        } else if a > r.belly + if was == Lying::Belly { 0.3 } else { 0.0 } {
            Lying::Side
        } else {
            Lying::Belly
        };
        if lying != dog.rising.lying {
            dog.rising.lying = lying;
            dog.rising.since = tick;
        }
        // (still: its legs held for where it lies, nothing thrown, no assist)
        let t = if still {
            0.0
        } else {
            tick.saturating_sub(dog.rising.since) as f32 * DT
        };
        let st = (r.straight.0 - REST_HIP, r.straight.1 - REST_KNEE);
        for (l, leg) in dog.legs.iter().enumerate() {
            let low = side(l) == s;
            let q = match lying {
                Lying::Side if low => [
                    s * r.side_under,
                    r.side_under_leg.0 - REST_HIP,
                    r.side_under_leg.1 - REST_KNEE,
                ],
                Lying::Side => [s * r.side_up, st.0, st.1],
                Lying::Back if low => [
                    s * r.back_low,
                    r.back_low_leg.0 - REST_HIP,
                    r.back_low_leg.1 - REST_KNEE,
                ],
                Lying::Back => {
                    // (drawn up slowly over `rock_rise` of each rock to `rock_top` away from the
                    // low side, then thrown back over to `back_high` toward it)
                    let mut sw = r.back_high;
                    if r.rock > 0.0 {
                        let ph = (t % r.rock) / r.rock;
                        if ph < r.rock_rise {
                            let e = ph / r.rock_rise;
                            sw += (-r.rock_top - r.back_high) * e * e * (3.0 - 2.0 * e);
                        }
                    }
                    [s * sw, st.0, st.1]
                }
                Lying::Belly => {
                    let q = leg_angles(l, stand_at(l) - Vec3::Y * r.crouch);
                    [q[0], q[1] - REST_HIP, q[2] - REST_KNEE]
                }
            };
            aim_leg(&mut self.world, leg, q);
        }
        // (the robots' assist, capped as standing)
        if r.assist && !no_assist && !still {
            let level = Quat::from_rotation_y(dog.yaw);
            let mut bias = Vec3::ZERO;
            let tau = lab::march::tilt_torque(
                rot,
                level,
                ang,
                tune.cap,
                0.0,
                &mut bias,
                0.0,
                0.0,
                tune.assist,
                DT,
            );
            let torso = dog.torso;
            dog.rising.assist_nms += tau.length() * DT;
            dog.rising.assist_most = dog.rising.assist_most.max(tau.length());
            if tau.length() > 1e-4
                && let Ok(mut b) = self.world.body_mut(torso)
            {
                let _ = b.add_torque(tau.into());
            }
        }
    }

    /// Whether any player is within `far` m of `at`.
    fn someone_within(&self, at: Vec3, far: f32) -> bool {
        (0..self.players.len())
            .filter_map(|k| self.base_player_at(k))
            .any(|p| p.distance(at) <= far)
    }

    // ------------------------------------------------------------ the flame
    /// Dog `d`'s flame thrower this tick: with its trigger held, fuel in its tank and its back
    /// up, a blob of burning fuel out of its nozzle every `EVERY` ticks, the nozzle's push back on
    /// its torso; the page told each fifth of a second it flames.
    fn dog_flame(&mut self, d: usize) {
        let tick = self.tick;
        let dog = &self.dogs.list[d];
        if !dog.input.flame || !dog.up() || dog.blown {
            return;
        }
        let Some((mouth, dir)) = self.dog_nozzle(d) else {
            return;
        };
        let Some((_, _, vel, _)) = self.dog_state(d) else {
            return;
        };
        let serial = dog.serial;
        let torso = dog.torso;
        let obj = dog.objs[0];
        if tick % 12 == 0 {
            self.event(
                "dog_flame",
                mouth,
                json!({
                    "dog": serial,
                    "o": obj,
                    "noz": [NOZZLE.x, NOZZLE.y, NOZZLE.z],
                    "up": NOZZLE_UP,
                    "v": SPEED,
                    "dur": 0.25,
                }),
            );
        }
        if tick % EVERY != 0 {
            return;
        }
        let litres = FLOW * EVERY as f32 * DT;
        self.dogs.list[d].thrown += 1;
        // (a little off the line each, from the dogs' own stream)
        let mut draw = || {
            let r = &mut self.dogs.rng;
            *r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (*r >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
        };
        let (a, b) = (draw() * SPREAD, draw() * SPREAD);
        let side = dir.cross(Vec3::Y).normalize_or_zero();
        let over = side.cross(dir).normalize_or_zero();
        let way = (dir + side * a + over * b).normalize();
        let v = way * SPEED + vel;
        self.dogs.blobs.push(Blob {
            at: mouth,
            vel: v,
            born: tick,
            litres,
            dog: serial,
        });
        // (the nozzle's push back: the fuel's mass at its speed)
        if let Ok(mut b) = self.world.body_mut(torso) {
            let _ = b.add_impulse_at_point((-way * (litres * 0.74 * SPEED)).into(), v3(mouth));
        }
    }

    /// The burning fuel in the air: each blob a tick further along its fall, and what it meets.
    fn blobs_tick(&mut self) {
        if self.dogs.blobs.is_empty() {
            return;
        }
        let tick = self.tick;
        let blobs = std::mem::take(&mut self.dogs.blobs);
        let mut keep = Vec::with_capacity(blobs.len());
        let mut mapped = false;
        for mut b in blobs {
            if (tick - b.born) as f32 * DT > BLOB_SECS {
                self.dogs.spent += 1;
                continue;
            }
            let seg = b.vel * DT;
            let own: Vec<BodyId> = self
                .dogs
                .list
                .iter()
                .find(|g| g.serial == b.dog)
                .map_or(Vec::new(), Dog::all_bodies);
            let cast = oxijolt::RayCast::new(v3(b.at), seg.into());
            let hit = self
                .world
                .cast_ray(&cast, &seats::tool_filter(&own))
                .ok()
                .flatten();
            let upto = hit.map_or(1.0, |h| h.fraction);
            if let Some((j, s, _, _)) = self.round_meets_player_by(None, b.at, seg, upto) {
                // a player: alight (D-188: seconds to roll it out)
                let who = self.players[j].id;
                let at = b.at + seg * s;
                let was = self
                    .fire
                    .get(fire::Key::Player(who))
                    .is_some_and(|e| e.burning());
                if !was && self.ignite(fire::Key::Player(who), None) {
                    self.dogs.lit += 1;
                    println!(
                        "play: the fire dog {} t={:.1}: its flame lit player {who}",
                        b.dog,
                        tick as f32 * DT
                    );
                    self.event("ignite", at, json!({"dog": b.dog}));
                }
                continue;
            }
            let Some(h) = hit else {
                b.at += seg;
                b.vel += Vec3::NEG_Y * 9.81 * DT;
                b.vel *= 1.0 - BLOB_DRAG * DT;
                keep.push(b);
                continue;
            };
            let at = b.at + seg * h.fraction;
            if !mapped {
                self.fire_bodies();
                mapped = true;
            }
            let from = self
                .dogs
                .list
                .iter()
                .find(|g| g.serial == b.dog)
                .and_then(|g| pose(&self.world, g.torso))
                .map(|p| p.0);
            if let Some(f) = from {
                self.dogs.far = self.dogs.far.max((at - f).with_y(0.0).length());
            }
            // (a bat in the stream drops, burnt, as the spell's)
            if let Some(bat) = self.bat_of_body(h.body) {
                self.bat_dies(bat, "burnt");
                continue;
            }
            // (its little push)
            if let Ok(mut body) = self.world.body_mut(h.body)
                && body.motion_type() == MotionType::Dynamic
            {
                let _ = body.add_impulse_at_point((b.vel * (b.litres * 0.74)).into(), v3(at));
            }
            if self.fire_touch(h.body, at, None) {
                self.dogs.lit += 1;
            } else {
                // (what does not burn: the fuel runs off it and burns on the ground under)
                self.fire_splash(at, b.litres, None);
                self.dogs.splashed += 1;
            }
        }
        self.dogs.blobs = keep;
    }

    // ------------------------------------------------------------ hurt
    /// Player `id` provoked the robots at `at` (D-189's `provoke`), or struck dog `own` itself:
    /// every dog within `ALERT` of it, and the one struck, is after them.
    pub(crate) fn dog_provoked(&mut self, id: u32, at: Vec3, own: Option<usize>) {
        let tick = self.tick;
        for d in 0..self.dogs.list.len() {
            if self.dogs.list[d].dead() {
                continue;
            }
            let near = self.dog_state(d).is_some_and(|s| s.0.distance(at) <= ALERT);
            if !(near || own == Some(d)) {
                continue;
            }
            let b = &mut self.dogs.list[d].brain;
            match b.angry.iter_mut().find(|a| a.0 == id) {
                Some(a) => a.1 = tick,
                None => {
                    b.angry.push((id, tick));
                    println!(
                        "play: the fire dog {} t={:.1}: provoked by player {id}",
                        self.dogs.list[d].serial,
                        tick as f32 * DT
                    );
                }
            }
            self.dog_wake(d);
        }
    }

    /// Player `id` is inside the base's fence (D-207's addition; the owner: "or sneaking onto
    /// base"): every living dog of the base is after them, wherever it is on its round.
    pub(crate) fn dog_intruder(&mut self, id: u32) {
        let tick = self.tick;
        for d in 0..self.dogs.list.len() {
            let dog = &mut self.dogs.list[d];
            if dog.dead() || dog.brain.round.is_empty() {
                continue;
            }
            match dog.brain.angry.iter_mut().find(|a| a.0 == id) {
                Some(a) => a.1 = tick,
                None => {
                    dog.brain.angry.push((id, tick));
                    println!(
                        "play: the fire dog {} t={:.1}: player {id} is inside the base",
                        dog.serial,
                        tick as f32 * DT
                    );
                }
            }
            self.dog_wake(d);
        }
    }

    /// Whether the base keeps a dog (the `firedog` setting on, and the base made).
    pub(crate) fn base_has_dog(&self) -> bool {
        self.dogs.keeps
    }

    /// Dog `d` struck by player `by`'s fist or blade at `at`: provoked.
    pub(crate) fn dog_hit_by(&mut self, d: usize, by: u32, at: Vec3) {
        self.dogs.list[d].shot_by = Some((by, self.tick));
        self.dog_provoked(by, at, Some(d));
        self.provoke(by, "struck the fire dog", at);
    }

    /// A round that counts `counts` (D-30) struck `body` at `at`, fired by the player with id
    /// `by`: a dog's tank blows at `TANK_TAKES`, a leg comes off at `LEG_TAKES`, its body is dead
    /// at `BODY_TAKES`. Whether it was a dog's.
    pub(crate) fn dog_struck(&mut self, body: BodyId, at: Vec3, counts: u32, by: u32) -> bool {
        let Some((d, part)) = self.dog_of(body) else {
            return false;
        };
        let tick = self.tick;
        self.dogs.list[d].shot_by = Some((by, tick));
        // (shot at, it and the robots are provoked, D-191's Q185)
        self.dog_provoked(by, at, Some(d));
        self.provoke(by, "shot the fire dog", at);
        self.event("dog_hit", at, json!({"dog": self.dogs.list[d].serial}));
        let dog = &mut self.dogs.list[d];
        match part {
            0 => {
                dog.body_shots += counts;
                if dog.body_shots >= BODY_TAKES && !dog.dead() {
                    self.dog_dies(d, "shot through");
                }
            }
            1 => {
                dog.tank_shots += counts;
                if dog.tank_shots >= TANK_TAKES && !dog.blown {
                    self.dog_blows(d, Some(by), "its tank shot through");
                }
            }
            p => {
                let (l, k) = ((p - 2) / 3, (p - 2) % 3);
                let leg = &mut dog.legs[l];
                if leg.off.is_some_and(|o| o <= k) {
                    return true;
                }
                leg.shots += counts;
                if leg.shots >= LEG_TAKES {
                    self.dog_leg_off(d, l, k);
                }
            }
        }
        true
    }

    /// Dog `d`'s leg `l` off at joint `k` (0 the hip's swing, 1 its pitch, 2 the knee): that
    /// hinge is gone, what hung from it loose, its own motors off.
    pub(crate) fn dog_leg_off(&mut self, d: usize, l: usize, k: usize) {
        let leg = &mut self.dogs.list[d].legs[l];
        if leg.off.is_some_and(|o| o <= k) {
            return;
        }
        let _ = self.world.remove_constraint(leg.hinges[k]);
        for j in k + 1..leg.off.unwrap_or(3) {
            if let Ok(mut c) = self.world.constraint_mut(leg.hinges[j]) {
                c.set_motor_state(MotorState::Off);
            }
        }
        leg.off = Some(k);
        leg.shots = 0;
        let part = leg.parts[k];
        let at = self.body_at(part);
        let serial = self.dogs.list[d].serial;
        println!(
            "play: the fire dog {serial} t={:.1}: leg {l} off at joint {k}",
            self.tick as f32 * DT
        );
        self.event("dog_leg", at, json!({"dog": serial}));
    }

    /// Dog `d` dead (`why`): every motor off, its flame out.
    pub(crate) fn dog_dies(&mut self, d: usize, why: &str) {
        let tick = self.tick;
        let dog = &mut self.dogs.list[d];
        if dog.dead() {
            return;
        }
        dog.life = Life::Dead(tick);
        dog.input = Input::default();
        dog.brain.resting = false;
        for leg in &dog.legs {
            for (k, &h) in leg.hinges.iter().enumerate() {
                if leg.off.is_some_and(|o| o == k) {
                    continue;
                }
                if let Ok(mut c) = self.world.constraint_mut(h) {
                    c.set_motor_state(MotorState::Off);
                }
            }
        }
        for b in dog.all_bodies() {
            if let Ok(mut body) = self.world.body_mut(b) {
                body.activate();
            }
        }
        let serial = dog.serial;
        let by = dog
            .shot_by
            .filter(|&(_, at)| (tick - at) as f32 * DT <= 30.0)
            .map(|(id, _)| id);
        let at = self.body_at(self.dogs.list[d].torso);
        println!(
            "play: the fire dog {serial} t={:.1}: dead ({why})",
            tick as f32 * DT
        );
        self.event("dog_dead", at, json!({"dog": serial}));
        // (whoever killed a robot of the base is targeted, D-189)
        if let Some(id) = by
            && self.base.made
        {
            self.doom(id, "killed the fire dog");
        }
    }

    /// Dog `d`'s tank goes (`why`: shot through by `by`, or its own doing): a blast of `BLAST`
    /// about it (`Game::explode`: the barrels' and the cars', D-30), its tank torn off its back,
    /// its `TANK` litres thrown out burning in every direction and what is left of them alight
    /// under it; and it is dead.
    pub(crate) fn dog_blows(&mut self, d: usize, by: Option<u32>, why: &str) {
        let tick = self.tick;
        let dog = &mut self.dogs.list[d];
        if dog.blown {
            return;
        }
        dog.blown = true;
        let serial = dog.serial;
        let tank = dog.tank;
        if let Some(w) = dog.tank_weld.take() {
            let _ = self.world.remove_constraint(w);
        }
        let at = self.body_at(tank);
        println!(
            "play: the fire dog {serial} t={:.1}: {why}, it blows up at ({:.1}, {:.1}), {TANK} L alight",
            tick as f32 * DT,
            at.x,
            at.z
        );
        self.dog_dies(d, why);
        self.dogs.blasts += 1;
        self.explode(at, BLAST, by, Cause::Other);
        // its fuel: two thirds thrown out burning, the rest alight where it stood
        let each = TANK * (2.0 / 3.0) / BLAST_BLOBS as f32;
        for n in 0..BLAST_BLOBS {
            let mut draw = || {
                let r = &mut self.dogs.rng;
                *r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (*r >> 8) as f32 / (1u32 << 24) as f32
            };
            let round = (n as f32 + draw()) / BLAST_BLOBS as f32 * std::f32::consts::TAU;
            let rise = 0.2 + draw() * 1.0;
            let speed = BLAST_THROW * (0.35 + 0.65 * draw());
            let way = Vec3::new(
                round.sin() * rise.cos(),
                rise.sin(),
                round.cos() * rise.cos(),
            );
            self.dogs.blobs.push(Blob {
                at: at + Vec3::Y * 0.1 + way * 0.25,
                vel: way * speed,
                born: tick,
                litres: each,
                dog: serial,
            });
        }
        self.fire_bodies();
        self.fire_splash(at, TANK / 3.0, by);
    }

    /// Dog `d` woken: its bodies active, its rest over.
    pub(crate) fn dog_wake(&mut self, d: usize) {
        let dog = &mut self.dogs.list[d];
        if !dog.brain.resting {
            return;
        }
        dog.brain.resting = false;
        for b in dog.bodies() {
            if let Ok(mut body) = self.world.body_mut(b) {
                body.activate();
            }
        }
    }

    // ------------------------------------------------------------ its mind
    /// How far `p` is from dog `d`'s round (m, across the ground; from the dog with no round).
    fn dog_off_round(&self, d: usize, p: Vec3, pos: Vec3) -> f32 {
        let r = &self.dogs.list[d].brain.round;
        if r.is_empty() {
            return (p - pos).with_y(0.0).length();
        }
        (0..r.len())
            .map(|i| {
                let (a, b) = (r[i].with_y(0.0), r[(i + 1) % r.len()].with_y(0.0));
                let ab = b - a;
                let t = if ab.length_squared() > 1e-6 {
                    ((p.with_y(0.0) - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (p.with_y(0.0) - (a + ab * t)).length()
            })
            .fold(f32::MAX, f32::min)
    }

    /// What dog `d` (its torso at `pos`, its nozzle at `mouth`) goes after now, and where to aim
    /// at it: a player who provoked it or whom the robots are after (the robots know where
    /// players are, D-177's second addition; a provocation is forgotten `COOL` s after it last
    /// saw them, the robots' chase by D-189's own rules), else the nearest
    /// zombie or spider it sees within `SEE`; nothing further than `LEASH` off its round.
    fn dog_prey(&mut self, d: usize, pos: Vec3, mouth: Vec3) -> Option<(Prey, Vec3)> {
        let tick = self.tick;
        // ---- players
        let angry: Vec<(u32, u64)> = self.dogs.list[d].brain.angry.clone();
        let mut kept = Vec::new();
        let mut best: Option<(f32, Prey, Vec3)> = None;
        // (those who provoked it, and whoever the robots are after, wanted or targeted for
        // termination: the owner, 2026-11-28, "robot dog should be engaged when robots are after
        // you"; before, 2026-11-27, termination alone was nothing to it)
        let ids: Vec<u32> = angry
            .iter()
            .map(|a| a.0)
            .chain(self.base.wanted.keys().copied())
            .chain(self.base.doomed.iter().copied())
            .collect();
        let mut done: Vec<u32> = Vec::new();
        for id in ids {
            if done.contains(&id) {
                continue;
            }
            done.push(id);
            let Some(k) = self.players.iter().position(|p| p.id == id) else {
                continue;
            };
            if matches!(
                self.players[k].mode,
                Mode::Bubble { .. } | Mode::Dead { .. }
            ) || self.base.jailed.contains_key(&id)
            {
                continue;
            }
            let Some(at) = self.base_player_at(k) else {
                continue;
            };
            let chest = at + Vec3::Y * 1.0;
            if let Some(&(_, last)) = angry.iter().find(|a| a.0 == id) {
                let seen = chest.distance(mouth) <= ALERT && self.dog_sees(d, mouth, chest);
                let last = if seen { tick } else { last };
                if (tick - last) as f32 * DT <= COOL {
                    if !kept.iter().any(|a: &(u32, u64)| a.0 == id) {
                        kept.push((id, last));
                    }
                } else {
                    println!(
                        "play: the fire dog {} t={:.1}: player {id} forgotten",
                        self.dogs.list[d].serial,
                        tick as f32 * DT
                    );
                    if !self.base.wanted.contains_key(&id) && !self.base.doomed.contains(&id) {
                        continue;
                    }
                }
            }
            if self.dog_off_round(d, at, pos) > LEASH {
                continue;
            }
            let far = at.distance(pos);
            if best.is_none_or(|b| far < b.0) {
                best = Some((far, Prey::Player(id), chest));
            }
        }
        self.dogs.list[d].brain.angry = kept;
        if let Some((_, prey, at)) = best {
            return Some((prey, at));
        }
        // ---- a hacked unit the robots know of (D-212's 2nd addition): before any creature, as the
        // robots on foot drop their zombie for it
        if let Some((u, p)) = self.dog_purge_prey(d, pos)
            && self.dog_off_round(d, p, pos) <= LEASH
        {
            return Some((Prey::Unit(u), p));
        }
        // ---- creatures: the nearest few looked at, the first it sees
        let mut near: Vec<(f32, Prey, Vec3)> = Vec::new();
        for z in 0..self.zombies.len() {
            if !self.zombie_alive(z) {
                continue;
            }
            let p = self.body_at(self.zombies[z].body.parts[h::PELVIS]);
            let far = p.distance(pos);
            if far <= SEE {
                near.push((far, Prey::Zombie(self.zombies[z].serial), p));
            }
        }
        for s in self.spiders.iter().filter(|s| s.dead.is_none()) {
            let p = self.body_at(s.spider.torso);
            let far = p.distance(pos);
            if far <= SEE {
                near.push((far, Prey::Spider(s.serial), p));
            }
        }
        // (the one it is after already counts 3 m nearer: it does not turn from one to another
        // and back as they shuffle)
        if let Job::Hunt(now) = self.dogs.list[d].brain.job {
            for n in near.iter_mut().filter(|n| n.1 == now) {
                n.0 -= 3.0;
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.into_iter()
            .take(4)
            .find(|&(_, _, p)| self.dog_off_round(d, p, pos) <= LEASH && self.dog_sees(d, mouth, p))
            .map(|(_, prey, p)| (prey, p))
    }

    /// Dog `d` thinks: whether it can move at all (else its self-destruct's clock), its job, and
    /// from it this think's `Input`.
    fn dog_think(&mut self, d: usize) {
        let tick = self.tick;
        let Some((pos, rot, _, _)) = self.dog_state(d) else {
            return;
        };
        if self.dogs.list[d].dead() {
            return;
        }
        // ---- unable to move: down, two legs or fewer, or told to go and getting nowhere
        {
            let dog = &mut self.dogs.list[d];
            let going = dog.input.ahead.abs() > 0.05 || dog.input.left.abs() > 0.05;
            if !going || (pos - dog.brain.got.0).with_y(0.0).length() > 0.5 {
                dog.brain.got = (pos, tick);
            }
            let stuck = (tick - dog.brain.got.1) as f32 * DT > 5.0;
            let cannot = !dog.up() || dog.legs_on() <= 2 || stuck;
            if !cannot {
                dog.helpless = None;
            } else {
                let mut since = match dog.helpless {
                    Some(s) => s,
                    None => {
                        // (the clock from when it stopped getting anywhere)
                        let s = if stuck { dog.brain.got.1 } else { tick };
                        dog.helpless = Some(s);
                        s
                    }
                };
                // (down on three legs or four, a get-up getting somewhere starts it again, but
                // no more than `DOWN_MOST` s from the fall)
                let mut too_long = false;
                if let Life::Down(at) = dog.life
                    && dog.legs_on() > 2
                {
                    since = since.max(dog.rising.better_at);
                    too_long = tick.saturating_sub(at) as f32 * DT >= DOWN_MOST;
                }
                if tick.saturating_sub(since) as f32 * DT >= SELF_DESTRUCT || too_long {
                    self.dog_blows(d, None, "unable to move, it destroys itself");
                    return;
                }
            }
        }
        // hacked (D-212): its hacker's orders, through its `Input` as the brain's would be
        if self.dogs.list[d].brain.hack.is_some() {
            self.dog_wake(d);
            let input = if self.dogs.list[d].up() {
                self.hacked_dog(d, pos, rot)
            } else {
                Input::default()
            };
            self.dogs.list[d].input = input;
            return;
        }
        if !self.dogs.list[d].up() || self.dogs.list[d].brain.held {
            if !self.dogs.list[d].brain.held {
                self.dogs.list[d].input = Input::default();
            }
            return;
        }
        // ---- at rest on its round with nobody near, as the robots at their work (D-189)
        let near = self.someone_within(pos, REST_FAR);
        // (knocked over as it rests, by a zombie walking over it, it wakes to get up)
        let fallen = (rot * Vec3::Y).y < DOWN_UP;
        if !near
            && !fallen
            && self.dogs.list[d].brain.angry.is_empty()
            && self.dogs.rest
            && self.dog_purge_prey(d, pos).is_none()
        {
            let dog = &mut self.dogs.list[d];
            dog.input = Input::default();
            dog.brain.job = Job::Patrol;
            if !dog.stepping && !dog.brain.resting {
                dog.brain.resting = true;
                for b in dog.bodies() {
                    if let Ok(mut body) = self.world.body_mut(b) {
                        let _ = body.deactivate();
                    }
                }
            }
            return;
        }
        self.dog_wake(d);
        let (mouth, _) = self.dog_nozzle(d).unwrap_or((pos, Vec3::Z));
        let prey = self.dog_prey(d, pos, mouth);
        let job = match prey {
            Some((p, _)) => Job::Hunt(p),
            None => Job::Patrol,
        };
        if job != self.dogs.list[d].brain.job {
            let serial = self.dogs.list[d].serial;
            println!(
                "play: the fire dog {serial} t={:.1}: {}",
                tick as f32 * DT,
                match job {
                    Job::Hunt(Prey::Player(id)) => format!("after player {id}"),
                    Job::Hunt(Prey::Zombie(z)) => format!("after zombie {z}"),
                    Job::Hunt(Prey::Spider(s)) => format!("after spider {s}"),
                    Job::Hunt(Prey::Unit(u)) => format!("after hacked {}", u.key()),
                    Job::Patrol => "back to its round".into(),
                }
            );
            if matches!(job, Job::Hunt(_)) && self.dogs.list[d].brain.job == Job::Patrol {
                self.event("dog_alert", pos, json!({"dog": serial}));
            }
            let b = &mut self.dogs.list[d].brain;
            b.job = job;
            b.route = None;
            b.plan_at = 0;
            b.was = (pos, tick);
        }
        let mut input = Input::default();
        match prey {
            None => {
                let b = &mut self.dogs.list[d].brain;
                if !b.round.is_empty() {
                    let n = b.round.len();
                    let mut to = b.round[b.next % n];
                    if (to - pos).with_y(0.0).length() < 2.0 {
                        b.next = (b.next + 1) % n;
                        b.route = None;
                        to = b.round[b.next];
                    }
                    input = self.dog_go(d, pos, rot, to, 0.0, PATROL);
                }
            }
            Some((_, aim)) => input = self.dog_flame_at(d, pos, aim),
        }
        self.dogs.list[d].input = input;
    }

    /// The `Input` that takes dog `d` (at `pos`) at `aim`: within its flame's range with a clear
    /// line, it faces it, holds its range and flames in bursts; else it trots toward it (D-207; a
    /// hacked dog's attack order the same, D-212).
    pub(crate) fn dog_flame_at(&mut self, d: usize, pos: Vec3, aim: Vec3) -> Input {
        let tick = self.tick;
        let mut input = Input::default();
        let rot = self.dog_state(d).map_or(Quat::IDENTITY, |s| s.1);
        let (mouth, _) = self.dog_nozzle(d).unwrap_or((pos, Vec3::Z));
        let flat = (aim - pos).with_y(0.0);
        let far = flat.length();
        let clear = far <= FLAME_FROM + 1.0 && self.dog_sees(d, mouth, aim);
        if far <= FLAME_FROM && clear && (aim.y - pos.y).abs() < 2.5 {
            // face it, hold its range, flame in bursts
            let err = turn_to(self.dogs.list[d].yaw, flat.x.atan2(flat.z));
            input.turn = (err * 3.0).clamp(-TURN_MOST, TURN_MOST);
            input.ahead = if far > CLOSE_TO {
                0.8
            } else if far < TOO_NEAR {
                -BACK_MOST
            } else {
                0.0
            };
            let b = &mut self.dogs.list[d].brain;
            b.was = (pos, tick);
            b.got = (pos, tick);
            if err.abs() < AIM {
                if tick >= b.pause_until {
                    b.burst_until = tick + (BURST / DT) as u64;
                    b.pause_until = b.burst_until + (PAUSE / DT) as u64;
                }
                input.flame = tick < b.burst_until;
            }
        } else {
            input = self.dog_go(d, pos, rot, aim.with_y(pos.y - STAND), 0.0, TROT);
        }
        input
    }

    /// Whether dog `d` has a clear line from `from` to `to` (nothing but itself within 0.7 m of
    /// the end).
    pub(crate) fn dog_sees(&self, d: usize, from: Vec3, to: Vec3) -> bool {
        let own = self.dogs.list[d].all_bodies();
        let way = to - from;
        let len = way.length();
        if len < 0.01 {
            return true;
        }
        let ray = oxijolt::RayCast::new(v3(from), way.into());
        match self
            .world
            .cast_ray(&ray, &QueryFilter::new().exclude_bodies(&own))
        {
            Ok(Some(hit)) => hit.fraction * len >= len - 0.7,
            _ => true,
        }
    }

    /// The `Input` that takes dog `d` (at `pos`, turned `rot`) toward `to` at `pace`, stopping
    /// `short` m before it: along a way planned on the zombies' walk grid, straight while none is
    /// made; backing off a moment when it has not moved.
    pub(crate) fn dog_go(
        &mut self,
        d: usize,
        pos: Vec3,
        rot: Quat,
        to: Vec3,
        short: f32,
        pace: f32,
    ) -> Input {
        let tick = self.tick;
        let mut input = Input::default();
        let flat = (to - pos).with_y(0.0);
        if flat.length() <= short {
            return input;
        }
        // ---- its way
        let due = {
            let b = &self.dogs.list[d].brain;
            tick >= b.plan_at || (to - b.goal).with_y(0.0).length() > 3.0 || b.route.is_none()
        };
        if due && !self.dogs.straight {
            let half = Vec3::splat(smart::WINDOW_MOST / 2.0);
            let lo = (pos.min(to) - Vec3::splat(8.0)).max(pos - half);
            let hi = (pos.max(to) + Vec3::splat(8.0)).min(pos + half);
            let things = self.things_in(lo, hi);
            let ground = Vec3::new(pos.x, pos.y - STAND, pos.z);
            if let Some(route) = smart::plan(
                &mut self.nav,
                &self.world,
                tick,
                ground,
                to,
                &things,
                &[],
                None,
                6_000,
                &[],
            ) {
                let b = &mut self.dogs.list[d].brain;
                b.route = Some(route);
                b.leg = 0;
                b.goal = to;
                b.plan_at = tick + (REPLAN / DT) as u64;
            }
        }
        let b = &mut self.dogs.list[d].brain;
        let wish = match b.route.as_ref() {
            Some(r) if !r.points.is_empty() => smart::follow(r, &mut b.leg, pos, AHEAD),
            _ => to,
        };
        // ---- stuck: back off and turn a moment
        if (pos - b.was.0).with_y(0.0).length() > STUCK_GO {
            b.was = (pos, tick);
        } else if (tick - b.was.1) as f32 * DT > STUCK_SECS {
            b.was = (pos, tick);
            b.back_until = tick + (BACK_SECS / DT) as u64;
            b.plan_at = 0;
        }
        let way = (wish - pos).with_y(0.0);
        let nose = (rot * Vec3::Z).with_y(0.0);
        let err = turn_to(nose.x.atan2(nose.z), way.x.atan2(way.z));
        if tick < b.back_until {
            input.ahead = -BACK_MOST;
            input.turn = 0.8 * if d % 2 == 0 { 1.0 } else { -1.0 };
            return input;
        }
        input.turn = (err * 2.5).clamp(-TURN_MOST, TURN_MOST);
        // (slower into a turn, and the last of its way)
        let go = pace * err.cos().max(0.0).powi(2);
        input.ahead = go.min(0.4 + (flat.length() - short) * 1.5);
        input
    }

    /// The base's dog lost: a fresh one at the start of its round `FRESH` s after, with no player
    /// within `REST_FAR` of there; the old one's parts taken away then.
    fn dogs_fresh(&mut self) {
        if !self.dogs.made || !self.dogs.keeps || self.tick % 60 != 0 {
            return;
        }
        let tick = self.tick;
        let alive = self
            .dogs
            .list
            .iter()
            .any(|g| !g.dead() && !g.brain.round.is_empty());
        if alive {
            self.dogs.lost_at = None;
            return;
        }
        let since = *self.dogs.lost_at.get_or_insert(tick);
        if (tick - since) as f32 * DT < FRESH {
            return;
        }
        let Some(b) = self.city.base.clone() else {
            return;
        };
        let round = perimeter(&b);
        if self.someone_within(round[0], REST_FAR) {
            return;
        }
        let old: Vec<usize> = self
            .dogs
            .list
            .iter_mut()
            .filter(|g| g.dead() && !g.brain.round.is_empty())
            .flat_map(|g| std::mem::take(&mut g.objs))
            .collect();
        for o in old {
            self.remove_obj(o);
        }
        self.dogs.lost_at = None;
        if let Err(e) = self.dog_on_round(round) {
            eprintln!("play: the fire dog: {e}");
        }
    }

    /// A dog set down at the first corner of `round`, facing the second, to walk it.
    fn dog_on_round(&mut self, round: Vec<Vec3>) -> Result<usize, Box<dyn std::error::Error>> {
        let at = round[0];
        let way = round[1 % round.len()] - at;
        let feet = Vec3::new(at.x, self.floor_at(at.x, at.z, 2.0), at.z);
        let d = self.spawn_dog(feet, way.x.atan2(way.z))?;
        self.dogs.list[d].brain.round = round;
        self.dogs.list[d].brain.next = 1;
        println!(
            "play: the fire dog {} t={:.1}: on its round outside the base at ({:.1}, {:.1}), {MASS:.1} kg, object {}",
            self.dogs.list[d].serial,
            self.tick as f32 * DT,
            feet.x,
            feet.z,
            self.dogs.list[d].objs[0]
        );
        Ok(d)
    }

    // ------------------------------------------------------------ pictures
    /// For a picture: a shove of 120 N·s across dog `d`'s torso from its right (`side` 1) or its
    /// left (-1), as a glancing blow would give it; it floors it (as in
    /// `a_shove_it_rides_out_and_a_hard_one_floors_it`).
    fn dog_knock(&mut self, d: usize, side: f32) {
        let Some((_, rot, _, _)) = self.dog_state(d) else {
            return;
        };
        let across = (rot * Vec3::X).with_y(0.0).normalize_or_zero() * side * 120.0;
        println!(
            "play: the fire dog demo t={:.1}: knocked over",
            self.tick as f32 * DT
        );
        self.dog_wake(d);
        if let Ok(mut b) = self.world.body_mut(self.dogs.list[d].torso) {
            let _ = b.add_impulse(across.into());
        }
    }

    /// For pictures (`PLAY_FIREDOG_DEMO=zombies|player|tank|legs|walk`, with `PLAY_FIREDOG=1`),
    /// all timed from when a second player (the camera's page) joined: `zombies`, four zombies set down 14 m along its
    /// round from it at `PLAY_FIREDOG_AT` s (8); `player`, the first player provokes it then (as a
    /// shot at it would); `tank`, the same, and a second and a half after its first flame a rifle
    /// round goes into its tank; `legs`, two of its legs come off then (so it cannot move, and
    /// destroys itself); `knock`, it is knocked over then, and again from its other side 12 s and
    /// 24 s on (`dog_knock`), and gets up each time; `walk`, nothing: it walks its round.
    pub(crate) fn dogs_demo(&mut self) {
        let Ok(scene) = std::env::var("PLAY_FIREDOG_DEMO") else {
            return;
        };
        let Some(p) = self.players.first() else {
            return;
        };
        let id = p.id;
        // (the clock from when the second page, the camera's, joined)
        if self.players.len() < 2 {
            return;
        }
        let joined = *self.dogs.demo_join.get_or_insert(self.tick);
        let secs = (self.tick - joined) as f32 * DT;
        let at: f32 = std::env::var("PLAY_FIREDOG_AT")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(8.0);
        let Some(d) = self.dogs.list.iter().position(|g| !g.dead()) else {
            return;
        };
        let Some((pos, rot, _, _)) = self.dog_state(d) else {
            return;
        };
        if !self.dogs.demo_done[0] && secs >= at {
            self.dogs.demo_done[0] = true;
            match scene.as_str() {
                "zombies" => {
                    let nose = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
                    let left = Vec3::Y.cross(nose);
                    for n in 0..4 {
                        let p = pos
                            + nose * (14.0 + 1.5 * (n / 2) as f32)
                            + left * (if n % 2 == 0 { -1.2 } else { 1.2 });
                        let feet = Vec3::new(p.x, self.floor_at(p.x, p.z, 2.0), p.z);
                        if let Err(e) = self.spawn_zombie_of(0, feet, (-nose.x).atan2(-nose.z)) {
                            eprintln!("play: the fire dog demo: {e}");
                        }
                    }
                    println!("play: the fire dog demo: four zombies ahead of it");
                }
                "player" | "tank" => {
                    println!("play: the fire dog demo: player {id} provokes it");
                    self.dog_provoked(id, pos, Some(d));
                }
                "knock" => self.dog_knock(d, 1.0),
                "legs" => {
                    println!("play: the fire dog demo: two legs off");
                    self.dog_leg_off(d, 0, 1);
                    self.dog_leg_off(d, 3, 1);
                }
                _ => {}
            }
        }
        // (`knock`: knocked over again from its other side 12 s and 24 s on)
        for (k, after) in [(1usize, 12.0f32), (2, 24.0)] {
            if scene == "knock" && !self.dogs.demo_done[k] && secs >= at + after {
                self.dogs.demo_done[k] = true;
                self.dog_knock(d, if k == 1 { -1.0 } else { 1.0 });
            }
        }
        if scene == "tank" && !self.dogs.demo_done[1] {
            let dog = &self.dogs.list[d];
            if dog.thrown >= (1.5 / (EVERY as f32 * DT)) as u32 && !dog.blown {
                self.dogs.demo_done[1] = true;
                let tank = dog.tank;
                let at = self.body_at(tank);
                println!(
                    "play: the fire dog demo t={:.1}: a rifle round into its tank",
                    self.tick as f32 * DT
                );
                self.dog_struck(tank, at, guns::RIFLE.counts, id);
            }
        }
    }
}

/// Its round: a loop round the outside of the north yard's fence, `OFF_FENCE` off it, from
/// before the main gate's west pylon, west along the south wall first.
pub(crate) fn perimeter(_b: &crate::city::base::Base) -> Vec<Vec3> {
    use crate::city::base::{GATE, YARD};
    let o = OFF_FENCE;
    let [x0, z0, x1, z1] = YARD;
    vec![
        Vec3::new(GATE[0] - 4.0, 0.0, z0 - o),
        Vec3::new(x0 - o, 0.0, z0 - o),
        Vec3::new(x0 - o, 0.0, z1 + o),
        Vec3::new(x1 + o, 0.0, z1 + o),
        Vec3::new(x1 + o, 0.0, z0 - o),
    ]
}

/// The turn from heading `from` to heading `to` (rad, the short way).
fn turn_to(from: f32, to: f32) -> f32 {
    let mut e = to - from;
    while e > std::f32::consts::PI {
        e -= std::f32::consts::TAU;
    }
    while e < -std::f32::consts::PI {
        e += std::f32::consts::TAU;
    }
    e
}

/// A leg's hinges aimed at `q` (from the pose as built), held to their travel.
pub(crate) fn aim_leg(world: &mut PhysicsWorld, leg: &Leg, q: [f32; 3]) {
    for k in 0..leg.off.unwrap_or(3) {
        if let Ok(mut c) = world.constraint_mut(leg.hinges[k]) {
            let a = if q[k].is_finite() { q[k] } else { 0.0 };
            let _ = c.set_target_angle(a.clamp(TRAVEL[k].0, TRAVEL[k].1));
        }
    }
}
