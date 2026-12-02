//! The robots' base at work (D-189; the owner's design of 2026-11-14 and after): "slow, diligent,
//! tough and stable, 'opposite of the zombies'. Neutral unless you interfere with their work".
//!
//! - **Made** at the end of the first step (`make_base`), after every other body: the compound's
//!   solids (`city::base`, the town's parts drawn by the page), its doors (the cells' and the
//!   tower's, each a leaf on a hinge with a motor and a latch), the row of black motorbikes at the
//!   gate, the Trump robot behind the console at the top of the tower (D-154's robot, drawn) and the
//!   black robots (D-183's troopers, march) at their duties: two guards at the gate, one at the
//!   tower's door, one at the range's gate, a patrol round the north yard and one up the range's
//!   path. A test's game makes none of it unless it sets `g.base.on` before its first step.
//! - **Their work** (`base_tick`, every `THINK` ticks): a guard stands at its post facing out, a
//!   patrol walks its round, always the walk (D-183: "robots never run"). Zombies are an annoyance:
//!   a zombie inside the walls or near a gate is gone after by the nearest robot free to, and
//!   struck; one in a walking robot's way is struck too. Zombies ignore robots (they go after
//!   players only, as they always have).
//! - **A blow** (`Strike`) is its arm's joints aimed up and back, then through the target: its
//!   motors swing it (D-03); what it meets is what physics did. A zombie's part jolted past
//!   `gore::CAR_LIMB_DV` by it comes off, the head too (D-88's rule for a vehicle's jolt); a player's
//!   head or chest met by its fist faster than `BLOW_KILLS` kills, an arm or a leg injures (D-84,
//!   the sword's 5 m/s line of D-83).
//! - **Provoked** (`provoke`): hit or shot, a police car taken, a robot driver pulled out, the tower
//!   entered, a base motorbike taken. Robots within `ALERT` go after you on foot; one that sees you
//!   within `SEE` joins. Out of every robot's sight `COOL` s, it is over.
//! - **Caught**: a robot's fist reaching you makes an electric bubble round you (D-194,
//!   `bubble.rs`): frozen in it, E and running do nothing. It walks the bubble alongside to a free
//!   cell, opens its door, floats it in, shuts the door; once it latches with you inside your guns
//!   are taken, your wand is laid on the table before the first cell, and the bubble fades. E on a
//!   cell's door from outside opens it (a friend); from inside, force it (its latch gives past
//!   `LATCH_HOLDS`).
//! - **Termination**: killing a black robot (wrecking it) or getting out of a cell makes you a
//!   target until you die: a robot-skull on your screen (`skull`), their eyes red, and they come to
//!   kill with their blows.
//! - **Resting**: with no player within `REST_FAR`, a robot standing at its work stops thinking and
//!   its body sleeps until someone comes.

use super::*;
use crate::city::base::Door as DoorSpec;
use crate::trooper::{Life, Mood};
use lab::march::{self, Style};
use oxijolt::{
    ConstraintId, HingeConstraint, HingeConstraintSettings, MotorSettings, MotorState, RagdollId,
};
use std::collections::{BTreeMap, BTreeSet};

/// Someone who stays inside the fence provokes the robots again this often (s, D-207's addition).
const INTRUDER_AGAIN: f32 = 5.0;
/// How often a robot of the base thinks (ticks).
const THINK: u64 = 6;
/// With no player within this (m) a robot at its work rests. (120 m first: the yard's patrol stayed
/// awake for players where they start, 98 m off, and for the multiplayer check's whole run round the
/// hospital and the dealership, which failed its drive two runs in three on the coordinator's
/// staging; 60 m keeps every robot asleep there.)
pub(crate) const REST_FAR: f32 = 60.0;
/// Robots within this of a provocation go after the one who did it (m); a robot sees a player
/// within `SEE` (a ray from its head to their chest, nothing in the way); out of every robot's sight
/// `COOL` s, the chase is over (the owner: "60 s out of sight cools it").
pub(crate) const ALERT: f32 = 40.0;
pub(crate) const SEE: f32 = 40.0;
pub(crate) const COOL: f32 = 60.0;
/// A zombie inside the walls, or within `GATE_NEAR` of a gate, is gone after by the nearest robot
/// free within `CLEAR_NEAR` (m).
const GATE_NEAR: f32 = 8.0;
const CLEAR_NEAR: f32 = 30.0;
/// It walks to meet a zombie where it will be: as far along its way as the zombie's distance over
/// this pace (m/s, a little over its own), at most `LEAD_MOST` s on.
const LEAD_PACE: f32 = 0.8;
const LEAD_MOST: f32 = 3.0;
/// A guard goes after a zombie only within this of its post (m).
const GUARD_CLEAR: f32 = 12.0;
/// A guard steps no further than this off its post after a zombie (m).
/// (D-191, measured: `gate_fight_measured`, four guards and a horde of eight: at 1.5 m 2, 1 and 2
/// of the eight dead in 60 s, at 3 m 3, 3 and 4, at 5 m 3, 1 and 3; but at 3 m the single zombie of
/// `the_gate_guards_smash_a_zombie` was killed in 1 run of 3, the guards stepping out past it, at
/// 1.5 m in all 3. Kept at 1.5.)
const GUARD_STEP: f32 = 1.5;
/// A walking robot strikes a zombie this near ahead of it (m, its pelvis to the zombie's).
const IN_THE_WAY: f32 = 1.4;
/// It strikes what it goes after from this near (m, across the ground, its pelvis to the target's
/// middle), and stops to there.
pub(crate) const STRIKE_FROM: f32 = 0.85;
/// A blow: the arm up and back, then swung through, then let fall back to the walk's (s).
pub(crate) const WIND: f32 = 0.3;
pub(crate) const SWING: f32 = 0.35;
const RECOVER: f32 = 0.5;
/// The robots' arm (`bodies/trooper-cyborg.gmbd`): its upper arm's middle from its shoulder, the
/// shoulder to the elbow, the elbow to the fist's end (m); a blow drives the fist this far past
/// what it is aimed at.
const UPPER: f32 = 0.135;
const ARM_A: f32 = 0.27;
const ARM_B: f32 = 0.435;
const OVERSHOOT: f32 = 0.25;
/// It strikes at what is within this of its right shoulder (m): the fist driven past it.
pub(crate) const STRIKE_REACH: f32 = 0.78;
/// What comes this near (m, its pelvis to the target's middle, across the ground) it swings at
/// whatever its shoulder's reach says: it is being pressed.
const PRESSED: f32 = 0.7;
/// It holds its arm wound up for what it goes after within this (m, across the ground).
const ARM_FROM: f32 = 1.8;
/// The base's robots' arms may use this many times the torque their body file gives (D-183's 2.5
/// times a person's, for a 200 kg body): their blows (the owner: "worthy opponents", "big blows").
pub(crate) const ARMS: f32 = 3.0;
/// A blow has met what is beside its forearm (within `MET` of its axis, m: the forearm's radius
/// and a head's) when its fist gives up this much momentum in a tick (N·s).
const MET: f32 = 0.2;
/// A blow giving a zombie's head this much takes it (N·s): a shotgun pellet's push, the least of
/// the rounds that take a head (D-88: "any round or the blade takes it").
const HEAD_TAKES: f32 = guns::SHOTGUN.push;
const BLOW_MEETS: f32 = 12.0;
/// A zombie's head this far or more under a robot's shoulder (m) is below its blow's sweep
/// (`swing_check`'s 0.5 of height, and a little): the robot walks over it instead, aimed
/// `TREAD_PAST` m beyond it, and its weight on a foot that stands on the zombie's head or trunk
/// crushes it as a tyre's does (D-93's `roadkill::CRUSH`). Measured (`gate_fight_measured`): a
/// horde at the gate is on the ground most of the time, fallen over one another (18 to 21 falls
/// in 60 s among eight, one to four of them with a robot within a metre), and guards that went
/// after the nearest stood over one lying there, their swings passing above it: 3, 1 and 1 heads
/// off in 60 s with two guards, 3, 2 and 1 with four.
const TREAD_LOW: f32 = 0.6;
const TREAD_PAST: f32 = 0.6;
/// Its fist meeting a player's head or chest faster than this kills (m/s; the sword's line, D-83).
pub(crate) const BLOW_KILLS: f32 = 5.0;
/// A robot's fist within this of a player it goes after takes hold of them (m, the fist to their
/// capsule's surface), and only while it is within `HOLD_FROM` of them (its pelvis to their feet).
const GRAB_REACH: f32 = 0.35;
const HOLD_FROM: f32 = 1.6;
/// It stands this far to the side of the doorway (along the cells' fronts) to float someone in in
/// its bubble (D-194): clear of the bubble before the doorway (1.8 m when it threw them in).
const BESIDE: f32 = 2.4;
/// A door: its leaf's mass (kg), how far it swings open (degrees), its motor (N·m, rad/s), and its
/// latch: it gives past `LATCH_HOLDS` N·m held against opening, averaged over `LATCH_TICKS`; a
/// given latch is mended `MEND` s later, its door shut.
const LEAF_KG: f32 = 60.0;
const DOOR_SWING: f32 = 95.0;
const DOOR_TORQUE: f32 = 600.0;
const DOOR_SPEED: f32 = 1.4;
pub(crate) const LATCH_HOLDS: f32 = 300.0;
const LATCH_TICKS: usize = 15;
const MEND: f32 = 120.0;
const LATCH: f32 = 0.002;
const LATCHES: f32 = 0.02;
/// A cell's door torn off its hinge (D-194's jailbreak; the owner, 2026-11-18: "i think the player
/// can blast or bend the cell door or window bars out with it"): its hinge gives once what holds
/// the leaf on it, averaged over `LATCH_TICKS`, passes `HINGE_FORCE` N pulling it off its pins or
/// `HINGE_TORQUE` N·m wrenching it across its axis (the leaf's own weight is about 590 N and 340 N·m; both hands
/// pulling it gave at most 1,512 N and 569 N·m, the wand's grab pulling it 2,092 to 3,039 N·m,
/// `tests::base::jailbreak_measured`). Hung again, shut and latched, `MEND` s after, once nobody stands in its doorway.
pub(crate) const HINGE_FORCE: f32 = 6000.0;
pub(crate) const HINGE_TORQUE: f32 = 1500.0;
/// Blasts bend it: whatever of a wrench past `HINGE_YIELD` N·m (averaged so) adds to its bend, and
/// past `BEND_MOST` N·m·s of bend it tears (a few of the wand's taps on it from inside).
pub(crate) const HINGE_YIELD: f32 = 600.0;
/// A jolt on its stop (the leaf struck outward from inside, in one tick) past this (N·m) bends it
/// too, by what passes it; walking into it or leaning on it never comes near.
pub(crate) const STOP_YIELD: f32 = 3000.0;
pub(crate) const BEND_MOST: f32 = 150.0;
/// A cell window's bars (D-194's addition): `WINDOW_BARS` steel bars across it, each 3 cm square
/// (13 kg), welded into the wall at its sill and its head. A weld gives once what it carries,
/// averaged over `LATCH_TICKS`, passes `BAR_HOLDS` N (a pull), or once blows have bent it past
/// `BAR_BEND` N·s (whatever of a tick's load passes `BAR_YIELD` N: a blast's jolt, never a pull
/// by hand): its bar hangs from the other, bent out; both gone, it falls. Three of the four out
/// leaves room to step through. Set again `MEND` s after one went, once nobody is at the window.
pub(crate) const WINDOW_BARS: usize = 4;
pub(crate) const BAR_HOLDS: f32 = 16000.0;
pub(crate) const BAR_YIELD: f32 = 20000.0;
pub(crate) const BAR_BEND: f32 = 150.0;
const BAR_KG: f32 = 13.0;
const BAR_HALF: f32 = 0.015;
/// A window's bars as hung (in the window's frame: across it from its middle, m).
const BAR_AT: [f32; WINDOW_BARS] = [-0.3, -0.1, 0.1, 0.3];

/// A bar of a cell's window: its body and object, its two welds (sill, head) and what each has
/// carried lately and been bent by.
pub(crate) struct WindowBar {
    pub(crate) cell: usize,
    pub(crate) body: BodyId,
    pub(crate) obj: usize,
    pub(crate) welds: [Option<ConstraintId<FixedConstraint>>; 2],
    load: [VecDeque<f32>; 2],
    pub(crate) bend: [f32; 2],
    /// The most each weld carried, averaged (N), and in one tick, for the tests.
    pub(crate) peak: f32,
    pub(crate) raw_peak: f32,
    anchor: BodyId,
}

/// The doors' collision groups (a leaf never meets its hinge post).
const GROUP: u32 = 0x7fff_0400;

/// A door of the base: its leaf, its hinge, its latch and what it carried.
pub(crate) struct BaseDoor {
    pub(crate) spec: DoorSpec,
    pub(crate) body: BodyId,
    pub(crate) obj: usize,
    pub(crate) hinge: Option<ConstraintId<HingeConstraint>>,
    pub(crate) open: bool,
    pub(crate) latched: bool,
    /// The tick its latch gave, if it is given and not mended.
    pub(crate) given: Option<u64>,
    carried: VecDeque<f32>,
    /// The most its latch carried, averaged so (N·m), for the tests' measures.
    pub(crate) peak: f32,
    /// What its hinge carried lately (N pulling, N·m wrenching), the most of each averaged so,
    /// and since when it is torn off (D-194).
    hinge_load: VecDeque<(f32, f32)>,
    pub(crate) hinge_peak: (f32, f32),
    pub(crate) bend: f32,
    pub(crate) torn: Option<u64>,
    /// A cell's (only from outside does E open it), or the tower's.
    pub(crate) cell: bool,
}

/// A robot's standing work.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Duty {
    Guard {
        at: Vec3,
        facing: f32,
    },
    Patrol {
        round: usize,
    },
    /// A police vehicle's robot out on foot (D-191, `police.rs`): its unit's index. Its home is
    /// its vehicle's door while that waits for it, else the base.
    Police {
        unit: usize,
    },
}

/// What a robot is doing about something now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Task {
    /// About its duty.
    Duty,
    /// Going after a zombie last seen at this place.
    Clear { at: Vec3 },
    /// Going after a provoker (by id) to take them.
    Chase { who: u32 },
    /// Taking someone it holds to cell `cell`; since the tick it got there (0 on the way).
    Escort { who: u32, cell: usize, at: u64 },
    /// Going after someone to kill them.
    Terminate { who: u32 },
    /// A police robot taking someone out of their car `slot` (D-191): to their door, opened (since
    /// the tick, 0 not yet), they pulled out and taken hold of.
    Fetch { who: u32, slot: usize, at: u64 },
    /// A police robot taking someone it holds to its car's passenger seat (D-191).
    Load { who: u32 },
    /// Back to its post or its round.
    Back,
    /// Hacked (D-212): it does what its hacker orders (`Brain::hack`), nothing of its own.
    Hacked,
    /// After a hacked unit of the network (D-212): to strike it and take it back.
    Purge { unit: crate::hack::Unit },
}

/// What a blow is aimed at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Aim {
    Zombie,
    Player(u32),
    /// Not a blow: the arm reached out straight at someone to take hold of them.
    Reach,
    /// A robot or the fire dog (D-212: a hacked one, or one a hacked robot is sent at).
    Unit(crate::hack::Unit),
}

/// A blow under way: when it began, where it is aimed (the world), at what, and what it has done.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Strike {
    pub(crate) from: u64,
    pub(crate) target: Vec3,
    pub(crate) aim: Aim,
    pub(crate) landed: bool,
    /// The fist's fastest speed in the swing (m/s), and the hardest jolt it gave a zombie's head or
    /// limb near it (m/s in a tick), for the tests.
    pub(crate) fastest: f32,
    pub(crate) jolt: f32,
    /// Held wound up, waiting for what it is aimed at to come within reach.
    pub(crate) armed: bool,
    /// Its left arm's (else its right's): the arm on the side what it is aimed at stands.
    pub(crate) left: bool,
}

/// A base robot's mind (`Trooper::brain`).
pub(crate) struct Brain {
    pub(crate) duty: Duty,
    pub(crate) task: Task,
    pub(crate) strike: Option<Strike>,
    /// Who it holds in its bubble (a player's id, D-194).
    pub(crate) holding: Option<u32>,
    pub(crate) resting: bool,
    /// Who last hit it and when (a wreck within `BLAME` s is theirs).
    pub(crate) last_hit: Option<(u32, u64)>,
    /// Its fist last tick (for the blow's sweep) and how fast it moved then.
    fist_was: Option<Vec3>,
    fist_speed: f32,
    /// The robot's index on the round it walks to next.
    leg: usize,
    /// Down and lying, another made in its place.
    pub(crate) replaced: bool,
    /// When it last zapped (D-189's addition), whether it last looked for a place and found none,
    /// and where it was and since when it has been trying to walk (for being stuck).
    pub(crate) zapped: Option<u64>,
    pub(crate) no_place: bool,
    track: Option<(u64, Vec3)>,
    walking: u32,
    /// How many times it has zapped, for the tests; until when it is in a zap's transfer.
    pub(crate) zaps: u32,
    pub(crate) zap_busy: u64,
    /// When and where it last zapped from fallen (a second fall soon after, near by, zaps as a
    /// stuck one: see `ZAP_AGAIN`).
    fell_zap: Option<(u64, Vec3)>,
    /// Its walk's name, for the one made in its place.
    pub(crate) walk: &'static str,
    /// Hacked by a player (D-212): who, since when, its orders, the network's purge.
    pub(crate) hack: Option<crate::hack::Hacked>,
}

/// A robot's right shoulder: its upper arm's end toward its chest.
pub(crate) fn shoulder_of(s: &h::State) -> Vec3 {
    shoulder_on(s, false)
}

/// A robot's arm's parts: its upper arm and forearm, the left's or the right's.
pub(crate) fn arm(left: bool) -> (usize, usize) {
    if left {
        (h::UPPER_ARM_L, h::FOREARM_L)
    } else {
        (h::UPPER_ARM_R, h::FOREARM_R)
    }
}

/// A robot's shoulder, the left's or the right's.
pub(crate) fn shoulder_on(s: &h::State, left: bool) -> Vec3 {
    let (up, _) = arm(left);
    let (ua, ur) = (s.pos[up], s.rot[up]);
    let (e0, e1) = (ua + ur * Vec3::Y * UPPER, ua - ur * Vec3::Y * UPPER);
    let chest = s.pos[h::CHEST];
    if e0.distance(chest) < e1.distance(chest) {
        e0
    } else {
        e1
    }
}

/// The upper arm's and the forearm's ways for a fist at `goal` from a shoulder at `shoulder` (two
/// links, `ARM_A` and `ARM_B`; out of reach, straight at it), the elbow bent toward `pole`.
fn reach(shoulder: Vec3, goal: Vec3, pole: Vec3) -> (Vec3, Vec3) {
    let d = goal - shoulder;
    let len = d.length().max(1e-3);
    let u = d / len;
    let len = len.clamp((ARM_B - ARM_A) + 0.02, ARM_A + ARM_B - 0.005);
    let cos_a =
        ((ARM_A * ARM_A + len * len - ARM_B * ARM_B) / (2.0 * ARM_A * len)).clamp(-1.0, 1.0);
    let sin_a = (1.0 - cos_a * cos_a).sqrt();
    let v = (pole - u * pole.dot(u)).normalize_or(Vec3::NEG_Y);
    let elbow = shoulder + (u * cos_a + v * sin_a) * ARM_A;
    let fist = shoulder + u * len;
    (
        (elbow - shoulder).normalize_or(u),
        (fist - elbow).normalize_or(u),
    )
}

/// Each robot's walk by its duty, in the order the base gives them (`city::base::Base::posts`, then
/// `rounds`): the gate's two guards, the tower's, the range's gate's, the yard's patrol, the range's.
/// (Measured, `base_walks_measured` and `the_gate_guards_smash_a_zombie`: on stomp the gate's west
/// guard fell going after the zombie at the gate in all three gate runs, 15.8, 17.5 and 17.6 s into
/// them, the east one in two, and both in the walks' 120 s, at 19.9 and 39.4 s; the tower's on
/// cautious fell walking toward the gate every time, 8.6 to 12.2 s in, 9.9 s in the walks'; so those
/// march, the robots' default.)
/// The range's patrol on patrol fell on its own path 59.6 s into the walks' 120 s, the same in two
/// runs, nothing near it; on march it never fell there. So every robot marches for now.
pub(crate) const WALKS: [&str; 6] = ["march", "march", "march", "march", "march", "march"];

/// A base robot down this long (s) has another made in its place at the factory's door; the fallen
/// one lies this long before it goes (D-183's wrecks' ten minutes).
const REPLACE: f32 = 60.0;
const LIES: f32 = 600.0;

/// The zap (D-189's addition; the owner: "maybe they have simple short range teleportation, a quick
/// zap to a near by spot back to upright posture, even different elevation"): a robot fallen and
/// lying `ZAP_DOWN` s, or trying to walk most of `STUCK_SECS` s and making less than `STUCK_GO` m of
/// way, zaps to a standing place within `ZAP_REACH` m (a kerb's top or a ledge among them, up to
/// `ZAP_UP` m over or under it; one out of its sight only toward where it was going, `ZAP_GAIN`),
/// the nearest such place toward where it was going; at most once in `ZAP_GAP` s, so it never flickers. Only a whole robot zaps (one
/// missing a limb lies as before). The owner, 2026-11-17: "the teleport zap should zap from the
/// source to the destination, simulating the transfer of energy, star trek effects / and 50ft
/// travel, and only once every five seconds": so 15 m and 5 s, and the page draws the transfer
/// (`robot_zap`).
const ZAP_DOWN: f32 = 2.0;
const STUCK_SECS: f32 = 4.0;
const STUCK_GO: f32 = 0.3;
const ZAP_REACH: f32 = 15.0;
/// The rings it looks for a place on, nearest first (m); round each, a place every `ZAP_STEP` m at
/// most (16 at least).
const ZAP_RINGS: [f32; 7] = [1.5, 2.5, 4.0, 6.0, 9.0, 12.0, ZAP_REACH];
const ZAP_STEP: f32 = 1.5;
/// How it goes (the owner, 2026-11-17: "the zap should follow the ground, i'm envisioning a robot
/// disappearing by sinking down into an electric puddle, the puddle shooting over on the ground,
/// then the robot rising out of the puddle, as if the puddle was liquid metal, reforming into the
/// robot"; then "it should always use the puddle process but the puddle should fade as it moves,
/// and so essentially also disappears and reappears fades back in as it arrives to the destination
/// / that gives the motion effect i'm looking for while still solving for obstacles / maybe if the
/// destination is close enough and direct though, it can keep a continuous motion without
/// fading"): always by the puddle. It sinks `ZAP_SINK` s, the puddle runs to where it lands at
/// `ZAP_RUN` m/s (`ZAP_RUN_MIN` s at least), it rises `ZAP_RISE` s. Close and direct (within
/// `ZAP_CLOSE` m, the ground between running on with no step (see `zap_ground`) and nothing across
/// it), the puddle is seen the whole way; else it fades out as it leaves and in as it arrives, each
/// within the stretch of direct ground at its end (`ZAP_FADE` m at most), so a step, a ledge or a
/// wall between is never seen crossed. Its old body lies there while it sinks; it stands still,
/// minding nothing, until it has risen (and `ZAP_SETTLE` after).
const ZAP_SINK: f32 = 0.5;
const ZAP_RUN: f32 = 18.0;
const ZAP_RUN_MIN: f32 = 0.25;
const ZAP_RISE: f32 = 0.6;
const ZAP_CLOSE: f32 = 6.0;
const ZAP_FADE: f32 = 2.5;
/// The ground between, looked at every `ZAP_PROBE` m (`zap_ground`): direct while each step rises or
/// falls no more than `ZAP_SLOPE` of its length and `ZAP_ROUGH` m (a 31 degree ramp, not a 0.15 m
/// kerb), and a ray `ZAP_SHIN` m over it meets nothing (a wall, a car, a body).
const ZAP_PROBE: f32 = 0.1;
const ZAP_SLOPE: f32 = 0.6;
const ZAP_ROUGH: f32 = 0.02;
const ZAP_SHIN: f32 = 0.25;
/// Fallen again within `ZAP_AGAIN` s and `ZAP_AGAIN_NEAR` m of where it last zapped from fallen
/// (falling against a ledge it cannot step up, zapping the shortest way to just short of it,
/// walking into it and falling again), it zaps as a stuck one does: to the place nearest where it
/// was going, up to `ZAP_REACH`.
const ZAP_AGAIN: f32 = 15.0;
const ZAP_AGAIN_NEAR: f32 = 2.0;
const ZAP_UP: f32 = 2.5;
pub(crate) const ZAP_GAP: f32 = 5.0;
/// After a zap it stands this long before it walks (s), and lands no nearer another robot than
/// `ZAP_APART` (m).
const ZAP_SETTLE: f32 = 0.6;
const ZAP_APART: f32 = 1.2;
/// A place out of its sight (the owner, 2026-11-17: "i like the idea of zapping anywhere, even out
/// of sight"), only to get on toward where it was going (`zap_onward`): `ZAP_GAIN` m nearer it at
/// least; within `ZAP_LEVEL` m of its own height or the goal's ground; open at a chest's height for
/// `ZAP_OPEN` m at least one way of `ZAP_LOOKS` round it.
const ZAP_GAIN: f32 = 2.0;
const ZAP_LEVEL: f32 = 0.5;
const ZAP_OPEN: f32 = 4.0;
const ZAP_LOOKS: usize = 16;
/// After someone to kill it walks at this pace (m/s asked, D-189's addition: march's walk at 1.6 goes
/// 0.75 m/s against 0.66 at its own 1.2; the run fell from 1.6; at 2.0, 0.81 m/s, it held 20 m
/// but a third of robots walking the yard's legs and 90 m straight fell within two minutes, at 1.6
/// none).
pub(crate) const TERMINATE_PACE: f32 = 1.6;

/// The pace after someone to kill: `TERMINATE_PACE`, or `PLAY_TERMINATE_PACE` for a measure.
pub(crate) fn terminate_pace() -> f32 {
    static ONCE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *ONCE.get_or_init(|| {
        std::env::var("PLAY_TERMINATE_PACE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(TERMINATE_PACE)
    })
}

/// A robot running after someone to kill walks once they are within `RUN_NEAR` m, and runs again
/// once they are further than `RUN_FAR` m (robotrun).
pub(crate) const RUN_NEAR: f32 = 5.0;
pub(crate) const RUN_FAR: f32 = 7.0;
/// ... only if they are slower than this, m/s (else it runs all the way).
pub(crate) const RUN_SLOW: f32 = 0.7;

/// Whether robots after someone to kill run (robotrun): yes unless `PLAY_ROBOT_RUN=0`.
pub(crate) fn robots_run() -> bool {
    static ONCE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ONCE.get_or_init(|| std::env::var("PLAY_ROBOT_RUN").map_or(true, |v| v.trim() != "0"))
}

/// The run's pace asked (m/s): the run's own (`Style::RUN`), or `PLAY_RUN_PACE` for a measure.
pub(crate) fn run_pace() -> f32 {
    static ONCE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *ONCE.get_or_init(|| {
        std::env::var("PLAY_RUN_PACE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(Style::RUN.speed)
    })
}

/// `GUARD_STEP`, or `GUARD_STEP=` for a measure's comparison.
fn guard_step() -> f32 {
    static ONCE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *ONCE.get_or_init(|| {
        std::env::var("GUARD_STEP")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(GUARD_STEP)
    })
}

/// The main gate's outer guards (D-191): this far (m) either side of its middle, on its two
/// guards' line (`city::base::Base::posts`, 2.5 m either side), so that the four cover its 14 m
/// (`GATE_FLANKS=0` leaves them out: the measure's comparison). Measured (`gate_fight_measured`):
/// with two, a horde of eight let in on a player standing among them lost 3, 1 and 1 heads in
/// 60 s and the player died at 31 s each run.
const GATE_FLANK: f32 = 6.0;

/// The main gate's outer guards' posts and facings (`GATE_FLANK`).
pub(crate) fn gate_flanks(b: &city::base::Base) -> Vec<(Vec3, f32)> {
    if std::env::var("GATE_FLANKS").is_ok_and(|v| v == "0") {
        return Vec::new();
    }
    let (Some(&(w, facing)), Some(&(e, _))) = (b.posts.first(), b.posts.get(1)) else {
        return Vec::new();
    };
    let mid = (w + e) / 2.0;
    let along = (e - w).with_y(0.0).normalize_or(Vec3::X);
    vec![
        (mid - along * GATE_FLANK, facing),
        (mid + along * GATE_FLANK, facing),
    ]
}

/// Fighting the robot taking you (D-194's addition; the owner: "if you really try resist or escape,
/// termination mode should be triggered"): `FIGHT_HITS` blows landed on a robot that is after you
/// within `FIGHT_SECS` s target you for termination. One may be a slip; two is a fight.
pub(crate) const FIGHT_HITS: usize = 2;
pub(crate) const FIGHT_SECS: f32 = 10.0;
/// A wreck this soon after a player hit it is theirs (s).
const BLAME: f32 = 10.0;

impl Brain {
    pub(crate) fn new(duty: Duty) -> Brain {
        Brain {
            duty,
            task: Task::Duty,
            strike: None,
            holding: None,
            resting: false,
            last_hit: None,
            fist_was: None,
            fist_speed: 0.0,
            leg: 0,
            replaced: false,
            walk: "march",
            zapped: None,
            no_place: false,
            track: None,
            walking: 0,
            zaps: 0,
            zap_busy: 0,
            fell_zap: None,
            hack: None,
        }
    }

    /// The arm's targets for a blow under way, laid over the walk's (`desired`, world orientations
    /// by part): the right arm straight out to its side and back, then swung round across its front
    /// at the target's height (a backhand through whatever stands within its reach there).
    pub(crate) fn pose_arms(&self, tick: u64, s: &h::State, desired: &mut [Quat]) {
        let Some(st) = self.strike else {
            return;
        };
        let t = (tick.saturating_sub(st.from)) as f32 * DT;
        if t > WIND + SWING && !st.armed {
            return;
        }
        let yaw = march::yaw_of(s.rot[h::PELVIS]);
        let trunk = Quat::from_rotation_y(yaw);
        let fwd = trunk * Vec3::Z;
        let side = if st.left { 1.0 } else { -1.0 };
        let (up, fore) = arm(st.left);
        let out = trunk * Vec3::new(side, 0.0, 0.0);
        let shoulder = shoulder_on(s, st.left);
        let t_dir = trunk * Vec3::new(side, 0.0, 0.0);
        if st.aim == Aim::Reach {
            let dir = (st.target - shoulder).normalize_or(fwd);
            let r = Quat::from_rotation_arc(t_dir, dir) * trunk;
            desired[up] = r * h::bind_rotation(up);
            desired[fore] = r * h::bind_rotation(fore);
            return;
        }
        // (the height the arm sweeps at: level with the target, within limits)
        let d = st.target - shoulder;
        let lift = d.y.atan2(d.with_y(0.0).length().max(0.2)).clamp(-0.45, 0.6);
        let flat = if t < WIND || st.armed {
            (out * 0.75 - fwd * 0.65).normalize()
        } else {
            (-out * 0.85 + fwd * 0.5).normalize()
        };
        let dir = (flat * lift.cos() + Vec3::Y * lift.sin()).normalize();
        let r = Quat::from_rotation_arc(t_dir, dir) * trunk;
        desired[up] = r * h::bind_rotation(up);
        desired[fore] = r * h::bind_rotation(fore);
    }

    /// Whether a blow is under way (winding or swinging), and whether it is swinging.
    fn striking(&self, tick: u64) -> (bool, bool) {
        let Some(st) = self.strike else {
            return (false, false);
        };
        if st.armed {
            return (true, false);
        }
        let t = (tick.saturating_sub(st.from)) as f32 * DT;
        (t <= WIND + SWING + RECOVER, t >= WIND && t <= WIND + SWING)
    }
}

/// A player wanted by the base: since when, when last seen by a robot, and where.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wanted {
    pub(crate) since: u64,
    pub(crate) seen: u64,
    pub(crate) at: Vec3,
}

/// The base's state in the game.
#[derive(Default)]
pub(crate) struct BaseState {
    /// Made at the first step (a test's game only when it sets this before its first step).
    pub(crate) on: bool,
    pub(crate) made: bool,
    /// For pictures: when the first player joined, and whether the demo has been done.
    pub(crate) demo_join: Option<u64>,
    pub(crate) demo_done: bool,
    /// A demo of two steps: the step it is at.
    pub(crate) demo_stage: u32,
    /// The cells' doors in order, then the tower's.
    pub(crate) doors: Vec<BaseDoor>,
    /// The cells' windows' bars (D-194's addition), and when each cell's last went.
    pub(crate) bars: Vec<WindowBar>,
    pub(crate) bars_gone: BTreeMap<usize, u64>,
    /// The motorbikes' vehicle slots.
    pub(crate) bikes: Vec<usize>,
    /// The Trump robot at the top of the tower (D-154's robot's index).
    pub(crate) leader: Option<usize>,
    pub(crate) wanted: BTreeMap<u32, Wanted>,
    /// Those targeted for termination (by id).
    pub(crate) doomed: BTreeSet<u32>,
    /// Those in a cell (by id) and which, since its door latched on them.
    pub(crate) jailed: BTreeMap<u32, usize>,
    /// Those inside the tower now, and what each drove last tick (for "taken").
    pub(crate) in_tower: BTreeSet<u32>,
    /// Those inside the fence, and when the robots were last told (D-207's addition).
    pub(crate) in_yard: BTreeMap<u32, u64>,
    pub(crate) driving: BTreeMap<u32, usize>,
    /// Running from the robot that holds them: since when (by id).
    pub(crate) running: BTreeMap<u32, u64>,
    /// Each player's landed blows on a robot that was after them, lately (ticks): fighting the
    /// robot taking them (D-194's addition).
    pub(crate) fights: BTreeMap<u32, Vec<u64>>,
    /// What happened, for the tests and the log: (tick, player id, what).
    pub(crate) log: Vec<(u64, u32, String)>,
    /// Zombies' parts the robots' blows took off (heads among them), and blows that met a player.
    pub(crate) zombie_parts: u32,
    pub(crate) zombie_heads: u32,
    pub(crate) blows: u32,
    pub(crate) kills: u32,
    /// Players met by a blow aimed at a zombie (D-191).
    pub(crate) collateral: u32,
    /// Blows at zombies swung, and those that met one short of taking anything (D-191's gate
    /// measure).
    pub(crate) zombie_swings: u32,
    pub(crate) zombie_short: u32,
    /// Zombies crushed under a robot's foot (`robots_tread`).
    pub(crate) trodden: u32,
    /// Robots after someone to kill walk at their walk's own pace (a measure's switch).
    pub(crate) no_run: bool,
    /// Old bodies a zap left sinking into its puddle: when each goes, its ragdoll, its objects.
    pub(crate) sinking: Vec<(u64, RagdollId, Vec<usize>)>,
    /// Robots a spell took away (spawnzs2): another walks out of the factory for each, its duty
    /// and walk, at the tick given.
    pub(crate) anew: Vec<(Duty, &'static str, u64)>,
}

impl BaseState {
    fn note(&mut self, tick: u64, who: u32, what: impl Into<String>) {
        let what = what.into();
        println!("play: the base: player {who}: {what}");
        self.log.push((tick, who, what));
    }
}

impl Game {
    // ------------------------------------------------------------ making it
    /// The base's solids, doors, motorbikes, the Trump robot and the robots (see the module's note),
    /// at the end of the first step, after every other body. `PLAY_NO_BASE=1` leaves it out.
    pub(crate) fn make_base(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.base.made || !self.base.on || std::env::var_os("PLAY_NO_BASE").is_some() {
            return Ok(());
        }
        let Some(b) = self.city.base.clone() else {
            return Ok(());
        };
        self.base.made = true;
        // the solids: its parts, the last of the range's, as static compounds by place
        let end = self.city.parts.len()
            - self.city.track_parts
            - self.city.last_parts
            - self.city.raised_parts
            - self.city.alley_parts;
        let mut solids = Vec::new();
        for p in &self.city.parts[end - self.city.base_parts..end] {
            match p {
                city::Part::Box { b, .. } => {
                    let half = Vec3::new(b[3] - b[0], b[4] - b[1], b[5] - b[2]) / 2.0;
                    let c = Vec3::new(b[0] + b[3], b[1] + b[4], b[2] + b[5]) / 2.0;
                    solids.push((
                        Shape::new_box(half.max(Vec3::splat(0.02)).into())?,
                        c,
                        Quat::IDENTITY,
                    ));
                }
                city::Part::Rbox { c, h, q, .. } => solids.push((
                    Shape::new_box(Vec3::from(*h).max(Vec3::splat(0.02)).into())?,
                    Vec3::from(*c),
                    Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize(),
                )),
                _ => {}
            }
        }
        let n = solids.len();
        self.compounds(solids)?;
        // the doors: the cells', then the tower's
        for (i, c) in b.cells.iter().enumerate() {
            self.hang_base_door(i, c.door.clone(), true)?;
        }
        self.hang_base_door(b.cells.len(), b.tower_door.clone(), false)?;
        // each cell's window's bars (D-194's addition)
        for c in 0..b.cells.len() {
            self.set_window_bars(c, &b)?;
        }
        // the motorbikes at the gate, black
        for &(at, heading) in &b.bikes {
            let mut file = vehicle::load(&self.root.join(vehicle::model_path("motorbike")))
                .map_err(|e| e.join("; "))?;
            tune(&mut file);
            let group = self.vehs.len() as u32 + 1;
            let slot = self.spawn_vehicle(
                "motorbike",
                file,
                group,
                at + Vec3::Y * 0.05,
                heading,
                false,
                Some("#202020".into()),
            )?;
            self.base.bikes.push(slot);
        }
        // the Trump robot behind the console at the top of the tower (D-154, drawn)
        self.base.leader = Some(self.window_robot(b.top.0, b.top.1));
        // the robots at their work
        let mut duties: Vec<Duty> = b
            .posts
            .iter()
            .map(|&(at, facing)| Duty::Guard { at, facing })
            .collect();
        duties.extend((0..b.rounds.len()).map(|round| Duty::Patrol { round }));
        // (and the main gate's outer two, D-191, after every other: its 14 m held by four)
        duties.extend(
            gate_flanks(&b)
                .into_iter()
                .map(|(at, facing)| Duty::Guard { at, facing }),
        );
        // (walks by role, the owner, 2026-11-16: "i think the robots can have different walks";
        // each kept only where it stays up, `WALKS`: march, the default, for all of them now)
        let mut made = 0;
        for (n, duty) in duties.into_iter().enumerate() {
            let style =
                Style::named(WALKS.get(n).copied().unwrap_or("march")).unwrap_or(Style::ALL[0]);
            let (feet, yaw) = match duty {
                Duty::Guard { at, facing } => (at, facing),
                Duty::Patrol { round } => {
                    let r = &b.rounds[round];
                    let d = r[1 % r.len()] - r[0];
                    (r[0], d.x.atan2(d.z))
                }
                Duty::Police { .. } => continue,
            };
            let feet = Vec3::new(feet.x, self.floor_at(feet.x, feet.z, 2.0), feet.z);
            let t =
                self.spawn_trooper_with(feet, yaw, style, crate::trooper::Kind::Trooper, ARMS)?;
            let mut brain = Brain::new(duty);
            brain.walk = style.name;
            self.troopers.list[t].brain = Some(Box::new(brain));
            made += 1;
        }
        println!(
            "play: the robots' base: {n} solid parts, {} doors, {} motorbikes, {made} robots and the leader",
            self.base.doors.len(),
            self.base.bikes.len()
        );
        Ok(())
    }

    /// A door of the base (`spec`): a barred leaf from its hinge along `spec.along`, on a hinge at a
    /// post with a motor holding it shut and latched; `cell` for a cell's.
    fn hang_base_door(
        &mut self,
        i: usize,
        spec: DoorSpec,
        cell: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let table = oxijolt::GroupFilterTableBuilder::new(1)?.build();
        let group = oxijolt::CollisionGroup::new(&table, GROUP + i as u32, 0)?;
        let (along, out) = (spec.along, spec.out);
        let long = spec.wide - 0.03;
        let high = spec.high;
        let thick = 0.06;
        let hinge_at = spec.hinge + Vec3::Y * (0.04 + high / 2.0);
        // the hinge post: a thin static body in the frame's line (drawn by the town's stile)
        let post = self.world.create_body(
            &Shape::new_box(Vec3::new(0.02, high / 2.0, 0.02).into())?,
            &BodySettings::new_static()
                .position(v3(hinge_at - along * 0.03))
                .collision_group(group.clone()),
        )?;
        let mid = hinge_at + along * (long / 2.0 + 0.01);
        let rot = Quat::from_mat3(&glam::Mat3::from_cols(along, Vec3::Y, along.cross(Vec3::Y)));
        // the leaf as bars a ray passes between: stiles, rails and bars, one body
        let (hl, hh, ht) = (long / 2.0, high / 2.0, thick / 2.0);
        let mut pieces: Vec<(Vec3, Vec3)> = vec![
            (Vec3::new(-hl + 0.03, 0.0, 0.0), Vec3::new(0.03, hh, ht)),
            (Vec3::new(hl - 0.03, 0.0, 0.0), Vec3::new(0.03, hh, ht)),
            (Vec3::new(0.0, hh - 0.04, 0.0), Vec3::new(hl, 0.04, ht)),
            (Vec3::new(0.0, -hh + 0.04, 0.0), Vec3::new(hl, 0.04, ht)),
            (Vec3::new(0.0, 0.0, 0.0), Vec3::new(hl, 0.03, ht * 0.8)),
        ];
        let bars = ((long - 0.12) / 0.16).floor() as i32;
        for k in 1..bars {
            let x = -hl + 0.06 + k as f32 * (long - 0.12) / bars as f32;
            pieces.push((Vec3::new(x, 0.0, 0.0), Vec3::new(0.02, hh - 0.06, 0.02)));
        }
        let shapes: Vec<Shape> = pieces
            .iter()
            .map(|(_, h)| Shape::new_box((*h).into()))
            .collect::<Result<_, _>>()?;
        let children: Vec<oxijolt::CompoundChild> = pieces
            .iter()
            .zip(&shapes)
            .map(|((at, _), shape)| oxijolt::CompoundChild {
                shape,
                position: (*at).into(),
                rotation: Quat::IDENTITY.into(),
                user_data: 0,
            })
            .collect();
        let body = self.world.create_body(
            &Shape::new_compound(&children)?,
            &BodySettings::new_dynamic()
                .position(v3(mid))
                .rotation(rot.into())
                .mass(LEAF_KG)
                .friction(0.5)
                .collision_group(group),
        )?;
        let vis = pieces
            .iter()
            .map(|(at, h)| Vis {
                kind: "box",
                dims: h.to_array(),
                at: *at,
                rot: Quat::IDENTITY,
                colour: json!({"s": "basetrim"}),
            })
            .collect();
        let obj = self.add_obj(Some(body), None, vis);
        self.objs[obj].mat = "metal";
        // opening: the free end out (a turn about `axis` takes `along` to `out`)
        let axis = along.cross(out);
        let hinge = self.world.create_constraint(
            post,
            body,
            &HingeConstraintSettings::new(v3(hinge_at), axis.into(), along.into())
                .limits(0.0, LATCH),
        )?;
        if let Ok(mut h) = self.world.constraint_mut(hinge) {
            let _ = h.set_motor_settings(
                MotorSettings::default().torque_limits(-DOOR_TORQUE, DOOR_TORQUE),
            );
            let _ = h.set_target_angular_velocity(-DOOR_SPEED);
            // (made latched: the latch alone holds it)
            h.set_motor_state(MotorState::Off);
        }
        self.base.doors.push(BaseDoor {
            spec,
            body,
            obj,
            hinge: Some(hinge),
            open: false,
            latched: true,
            given: None,
            carried: VecDeque::new(),
            peak: 0.0,
            hinge_load: VecDeque::new(),
            hinge_peak: (0.0, 0.0),
            bend: 0.0,
            torn: None,
            cell,
        });
        let n = self.base.doors.len() - 1;
        if n != i {
            // (hung again in its place, D-194)
            let d = self.base.doors.pop().expect("the door just hung");
            self.base.doors[i] = d;
        }
        Ok(())
    }

    // ------------------------------------------------------------ the windows' bars
    /// Cell `c`'s window's bars set in it (D-194's addition): each a dynamic steel bar welded at
    /// its sill and its head to a static anchor in the wall.
    fn set_window_bars(
        &mut self,
        c: usize,
        b: &city::base::Base,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let Some(cell) = b.cells.get(c) else {
            return Ok(());
        };
        let [y0, y1] = city::base::WINDOW_Y;
        let high = y1 - y0;
        // (in the wall's middle, across its thickness)
        let mid = cell.window + Vec3::new(-cell.window_deep / 2.0, y0 + high / 2.0, 0.0);
        // (the anchor a thin static body in the wall over the window's head, out of its opening)
        let anchor = self.world.create_body(
            &Shape::new_box(Vec3::new(0.05, 0.05, city::base::WINDOW_W / 2.0).into())?,
            &BodySettings::new_static()
                .position(v3(mid + Vec3::Y * (high / 2.0 + 0.15)))
                .collision_group(oxijolt::CollisionGroup::new(
                    &oxijolt::GroupFilterTableBuilder::new(1)?.build(),
                    GROUP + 64 + c as u32,
                    0,
                )?),
        )?;
        let table = oxijolt::GroupFilterTableBuilder::new(1)?.build();
        for &dz in &BAR_AT {
            let at = mid + Vec3::Z * dz;
            let body = self.world.create_body(
                &Shape::new_box(Vec3::new(BAR_HALF, high / 2.0 - 0.005, BAR_HALF).into())?,
                &BodySettings::new_dynamic()
                    .position(v3(at))
                    .mass(BAR_KG)
                    .friction(0.5)
                    .collision_group(oxijolt::CollisionGroup::new(
                        &table,
                        GROUP + 64 + c as u32,
                        0,
                    )?),
            )?;
            let mut welds = [None, None];
            for (e, w) in welds.iter_mut().enumerate() {
                let end = at + Vec3::Y * if e == 0 { -high / 2.0 } else { high / 2.0 };
                *w = self
                    .world
                    .create_constraint(
                        anchor,
                        body,
                        &FixedConstraintSettings::new(v3(end), Vec3::X.into(), Vec3::Y.into()),
                    )
                    .ok();
            }
            let obj = self.add_obj(
                Some(body),
                None,
                vec![Vis {
                    kind: "box",
                    dims: [BAR_HALF, high / 2.0 - 0.005, BAR_HALF],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour: json!({"s": "basetrim"}),
                }],
            );
            self.objs[obj].mat = "metal";
            self.base.bars.push(WindowBar {
                cell: c,
                body,
                obj,
                welds,
                load: [VecDeque::new(), VecDeque::new()],
                bend: [0.0, 0.0],
                peak: 0.0,
                raw_peak: 0.0,
                anchor,
            });
        }
        Ok(())
    }

    /// The windows' bars each tick: each weld's load, a weld past its strength or bent past its
    /// bend gone (its bar swinging from the other, bent out; both gone, free); a cell's bars set
    /// again `MEND` s after one went, once nobody stands at its window.
    fn tend_window_bars(&mut self) {
        let tick = self.tick;
        let mut gave = Vec::new();
        for (i, bar) in self.base.bars.iter_mut().enumerate() {
            for e in 0..2 {
                let Some(w) = bar.welds[e] else {
                    continue;
                };
                let Ok(c) = self.world.constraint(w) else {
                    continue;
                };
                let f = (Vec3::from(c.total_lambda_position()).length()
                    + Vec3::from(c.total_lambda_rotation()).length() / 0.1)
                    / DT;
                bar.load[e].push_back(f);
                if bar.load[e].len() > LATCH_TICKS {
                    bar.load[e].pop_front();
                }
                bar.raw_peak = bar.raw_peak.max(f);
                bar.bend[e] += (f - BAR_YIELD).max(0.0) * DT;
                let mean = bar.load[e].iter().sum::<f32>() / bar.load[e].len() as f32;
                if bar.load[e].len() == LATCH_TICKS {
                    bar.peak = bar.peak.max(mean);
                }
                if mean > BAR_HOLDS || bar.bend[e] > BAR_BEND {
                    gave.push((i, e, mean, bar.bend[e]));
                }
            }
        }
        for (i, e, mean, bend) in gave {
            let Some(w) = self.base.bars[i].welds[e].take() else {
                continue;
            };
            let _ = self.world.remove_constraint(w);
            let (body, obj, cell) = (
                self.base.bars[i].body,
                self.base.bars[i].obj,
                self.base.bars[i].cell,
            );
            if let Ok(mut b) = self.world.body_mut(body) {
                b.activate();
            }
            let free = self.base.bars[i].welds.iter().all(Option::is_none);
            self.base.bars_gone.entry(cell).or_insert(tick);
            let at = self.body_at(body);
            println!(
                "play: cell {cell}'s window: a bar's {} weld gave ({mean:.0} N, bent {bend:.0} N·s){}",
                if e == 0 { "sill" } else { "head" },
                if free { ", the bar out" } else { "" }
            );
            self.event(
                "bar_torn",
                at,
                json!({"cell": cell, "obj": obj, "free": free}),
            );
        }
        // set again once a while has passed and nobody is at the window
        let mend: Vec<usize> = self
            .base
            .bars_gone
            .iter()
            .filter(|&(_, &t)| (tick - t) as f32 * DT > MEND)
            .map(|(&c, _)| c)
            .collect();
        for c in mend {
            let Some(b) = self.city.base.clone() else {
                return;
            };
            let w = b.cells[c].window;
            let near = (0..self.players.len())
                .filter_map(|k| self.base_player_at(k))
                .any(|p| p.with_y(0.0).distance(w.with_y(0.0)) < 2.0);
            if near {
                continue;
            }
            let mut k = 0;
            while k < self.base.bars.len() {
                if self.base.bars[k].cell == c {
                    let bar = self.base.bars.remove(k);
                    for w in bar.welds.into_iter().flatten() {
                        let _ = self.world.remove_constraint(w);
                    }
                    self.remove_obj(bar.obj);
                    let _ = self.world.remove_body(bar.anchor);
                } else {
                    k += 1;
                }
            }
            self.base.bars_gone.remove(&c);
            if let Err(e) = self.set_window_bars(c, &b) {
                eprintln!("play: cell {c}'s window's bars: {e}");
            } else {
                println!("play: cell {c}'s window's bars set again");
            }
        }
    }

    // ------------------------------------------------------------ the doors
    /// Door `i` swung open (its latch lifted) or shut.
    pub(crate) fn set_base_door(&mut self, i: usize, open: bool) {
        let Some(d) = self.base.doors.get_mut(i) else {
            return;
        };
        let Some(h) = d.hinge else {
            return;
        };
        d.open = open;
        if let Ok(mut c) = self.world.constraint_mut(h) {
            if open {
                d.latched = false;
                let _ = c.set_limits(0.0, DOOR_SWING.to_radians());
            }
            c.set_motor_state(MotorState::Velocity);
            let _ = c.set_target_angular_velocity(if open { DOOR_SPEED } else { -DOOR_SPEED });
        }
        let body = d.body;
        if let Ok(mut b) = self.world.body_mut(body) {
            b.activate();
        }
        let at = self.body_at(body);
        self.event("gate", at, json!({"open": open, "name": "base"}));
    }

    /// How far door `i` stands open (degrees).
    pub(crate) fn base_door_angle(&self, i: usize) -> Option<f32> {
        let h = self.base.doors.get(i)?.hinge?;
        self.world
            .constraint(h)
            .ok()
            .map(|c| c.current_angle().to_degrees())
    }

    /// E looking at door `i`'s leaf (`usable`) by player `k`: a cell's only from outside it (its bolt
    /// is on the outside), the tower's from anywhere; it swings open, or shut.
    pub(crate) fn base_door_use(&mut self, k: usize, i: usize) {
        let Some(d) = self.base.doors.get(i) else {
            return;
        };
        if let Some(bolt) = d.spec.bolt {
            let Some(eye) = self.eye_of(k) else {
                return;
            };
            if (eye - d.spec.hinge).dot(bolt) < 0.0 {
                println!(
                    "play: player {} tried a cell's door from inside",
                    self.players[k].id
                );
                return;
            }
        }
        let open = !d.open;
        self.set_base_door(i, open);
        let id = self.players[k].id;
        println!(
            "play: player {id} {} the base's door {i}",
            if open { "opened" } else { "shut" }
        );
    }

    /// Player `k`'s eyes, on foot.
    fn eye_of(&self, k: usize) -> Option<Vec3> {
        let c = self.players[k].character?;
        let feet = Vec3::from(self.world.character(c).ok()?.position());
        Some(feet + Vec3::Y * (HEIGHT - 0.18))
    }

    /// Each tick, each door: coming shut it latches; latched, it gives past `LATCH_HOLDS` held
    /// against opening (averaged over `LATCH_TICKS`); a given latch is mended `MEND` s on, shut.
    fn tend_base_doors(&mut self) {
        let tick = self.tick;
        let mut said = Vec::new();
        let mut torn = Vec::new();
        for (i, d) in self.base.doors.iter_mut().enumerate() {
            let Some(h) = d.hinge else {
                continue;
            };
            let Ok(c) = self.world.constraint(h) else {
                continue;
            };
            let angle = c.current_angle();
            // its hinge: torn off when what holds the leaf on it passes its strength (D-194)
            // (wrenching: across its axis; and a jolt about it against its stop, the leaf struck out
            // past shut, bends it: a blast from inside; leaning on it does not)
            let [r0, r1] = c.total_lambda_rotation();
            let stop = if angle < LATCH / 2.0 {
                c.total_lambda_rotation_limits().abs() / DT
            } else {
                0.0
            };
            d.bend += (stop - STOP_YIELD).max(0.0) * DT;
            let load = (
                Vec3::from(c.total_lambda_position()).length() / DT,
                (r0 * r0 + r1 * r1).sqrt() / DT,
            );
            d.hinge_load.push_back(load);
            if d.hinge_load.len() > LATCH_TICKS {
                d.hinge_load.pop_front();
            }
            if d.hinge_load.len() == LATCH_TICKS && d.cell {
                let n = LATCH_TICKS as f32;
                let f = d.hinge_load.iter().map(|l| l.0).sum::<f32>() / n;
                let m = d.hinge_load.iter().map(|l| l.1).sum::<f32>() / n;
                d.hinge_peak = (d.hinge_peak.0.max(f), d.hinge_peak.1.max(m));
                d.bend += (m - HINGE_YIELD).max(0.0) * DT;
                if f > HINGE_FORCE || m > HINGE_TORQUE || d.bend > BEND_MOST {
                    torn.push((i, f, m));
                    continue;
                }
            }
            let held = if d.latched && angle > LATCH / 2.0 {
                c.total_lambda_rotation_limits().abs() / DT
            } else {
                0.0
            };
            d.carried.push_back(held);
            if d.carried.len() > LATCH_TICKS {
                d.carried.pop_front();
            }
            let full = d.carried.len() == LATCH_TICKS;
            let mean = d.carried.iter().sum::<f32>() / d.carried.len() as f32;
            if full {
                d.peak = d.peak.max(mean);
            }
            if full && d.latched && mean > LATCH_HOLDS {
                d.latched = false;
                d.given = Some(tick);
                d.carried.clear();
                if let Ok(mut c) = self.world.constraint_mut(h) {
                    let _ = c.set_limits(0.0, DOOR_SWING.to_radians());
                }
                said.push((i, mean));
                continue;
            }
            if let Some(at) = d.given
                && (tick - at) as f32 * DT > MEND
                && !d.open
            {
                d.given = None;
            }
            if !d.open && !d.latched && d.given.is_none() && angle < LATCHES {
                d.latched = true;
                // (latched, the latch alone holds it: its motor rests)
                if let Ok(mut c) = self.world.constraint_mut(h) {
                    let _ = c.set_limits(0.0, LATCH);
                    c.set_motor_state(MotorState::Off);
                }
            }
        }
        for (i, n) in said {
            let at = self.body_at(self.base.doors[i].body);
            println!("play: the base's door {i} was forced ({n:.0} N·m)");
            self.event("crash", at, json!({"v": 6.0}));
        }
        for (i, f, m) in torn {
            if let Some(h) = self.base.doors[i].hinge.take() {
                let _ = self.world.remove_constraint(h);
            }
            let d = &mut self.base.doors[i];
            d.torn = Some(tick);
            d.latched = false;
            d.open = true;
            d.given = Some(tick);
            d.hinge_load.clear();
            let (body, obj) = (d.body, d.obj);
            if let Ok(mut b) = self.world.body_mut(body) {
                b.activate();
            }
            let at = self.body_at(body);
            println!("play: the base's door {i} was torn off its hinge ({f:.0} N, {m:.0} N·m)");
            self.event("door_torn", at, json!({"door": i, "obj": obj}));
        }
        // a torn door hung again, shut and latched, once nobody stands in its doorway
        for i in 0..self.base.doors.len() {
            let Some(at) = self.base.doors[i].torn else {
                continue;
            };
            if ((tick - at) as f32 * DT) < MEND {
                continue;
            }
            let spec = self.base.doors[i].spec.clone();
            let mid = spec.hinge + spec.along * (spec.wide / 2.0);
            let near = (0..self.players.len())
                .filter_map(|k| self.base_player_at(k))
                .any(|p| p.with_y(0.0).distance(mid.with_y(0.0)) < 1.5);
            if near {
                continue;
            }
            let old = self.base.doors[i].obj;
            self.remove_obj(old);
            let cell = self.base.doors[i].cell;
            if let Err(e) = self.hang_base_door(i, spec, cell) {
                eprintln!("play: the base's door {i} hung again: {e}");
            } else {
                println!("play: the base's door {i} hung again");
            }
        }
    }

    // ------------------------------------------------------------ the players
    /// Where player `k` is now: on foot their feet, in a vehicle its chassis; none while dead.
    pub(crate) fn base_player_at(&self, k: usize) -> Option<Vec3> {
        let p = &self.players[k];
        match p.mode {
            Mode::Walk => {
                let c = p.character?;
                Some(Vec3::from(self.world.character(c).ok()?.position()))
            }
            Mode::Drive { veh } => self
                .vehs
                .get(veh)
                .and_then(|v| pose(&self.world, v.built.chassis))
                .map(|p| p.0),
            Mode::Beam { car } => self.beams.get(car).map(|c| c.body.frame().0),
            Mode::Ride { .. } | Mode::Thrown { .. } => p
                .character
                .and_then(|c| self.world.character(c).ok())
                .map(|c| Vec3::from(c.position())),
            // (in a robot's bubble: its bottom, D-194)
            Mode::Bubble { body, .. } => pose(&self.world, body).map(|p| p.0 - Vec3::Y * bubble::R),
            Mode::Dead { .. } => None,
        }
    }

    fn player_index(&self, id: u32) -> Option<usize> {
        self.players.iter().position(|p| p.id == id)
    }

    /// Player `id` interfered with the robots' work (`why`), at `at` (where it happened): wanted,
    /// and every robot within `ALERT` of it or of them goes after them. In a cell already, or
    /// targeted for termination, nothing more.
    pub(crate) fn provoke(&mut self, id: u32, why: &str, at: Vec3) {
        // (a fire dog near it is provoked too, D-207)
        self.dog_provoked(id, at, None);
        if !self.base.made || self.base.jailed.contains_key(&id) {
            return;
        }
        let Some(k) = self.player_index(id) else {
            return;
        };
        let Some(me) = self.base_player_at(k) else {
            return;
        };
        let tick = self.tick;
        let fresh = !self.base.wanted.contains_key(&id);
        let w = self.base.wanted.entry(id).or_insert(Wanted {
            since: tick,
            seen: tick,
            at: me,
        });
        w.seen = tick;
        w.at = me;
        if fresh {
            self.base
                .note(tick, id, format!("provoked the robots: {why}"));
        }
        if self.base.doomed.contains(&id) {
            return;
        }
        for t in 0..self.troopers.list.len() {
            let tr = &self.troopers.list[t];
            if tr.life != Life::Up {
                continue;
            }
            let pelvis = self.body_at(tr.body.parts[h::PELVIS]);
            let near = pelvis.distance(at).min(pelvis.distance(me));
            let Some(b) = self.troopers.list[t].brain.as_deref_mut() else {
                continue;
            };
            if near <= ALERT && matches!(b.task, Task::Duty | Task::Clear { .. } | Task::Back) {
                b.task = Task::Chase { who: id };
                b.resting = false;
            }
        }
    }

    /// Robot `t` struck by player `by` (a round, a fist, the sword, the wand): it remembers who, and
    /// they have provoked it. Its bubble holds (D-194: a robot's bubble is not broken).
    pub(crate) fn robot_struck_by(&mut self, t: usize, by: u32, why: &str) {
        let tick = self.tick;
        let Some(tr) = self.troopers.list.get_mut(t) else {
            return;
        };
        let at = tr.body.parts[h::CHEST];
        let Some(b) = tr.brain.as_deref_mut() else {
            return;
        };
        b.last_hit = Some((by, tick));
        // (it was after them: fighting it off, D-194's addition)
        let after_them = matches!(b.task, Task::Chase { who } | Task::Fetch { who, .. } | Task::Load { who } | Task::Escort { who, .. } if who == by);
        let at = self.body_at(at);
        self.provoke(by, why, at);
        if after_them {
            let n = {
                let list = self.base.fights.entry(by).or_default();
                list.push(tick);
                list.retain(|&t| (tick - t) as f32 * DT <= FIGHT_SECS);
                list.len()
            };
            self.base
                .note(tick, by, format!("struck the robot after them ({n})"));
            if n >= FIGHT_HITS {
                self.base.fights.remove(&by);
                self.doom(by, "fought the robot taking them");
            }
        }
    }

    /// Player `id` no longer held by any robot (`why`): its bubble lets them go (D-194).
    fn robot_lets_go(&mut self, id: u32, why: &str) {
        self.bubble_release(id, why);
        self.base.running.remove(&id);
    }

    /// Robot `t` wrecked (`trooper_wreck`): whoever hit it within `BLAME` s, or drove into it, killed
    /// a black robot: termination.
    pub(crate) fn base_robot_wrecked(&mut self, t: usize) {
        let tick = self.tick;
        let Some(tr) = self.troopers.list.get(t) else {
            return;
        };
        let Some(b) = tr.brain.as_deref() else {
            return;
        };
        let holding = b.holding;
        let by = b
            .last_hit
            .filter(|&(_, at)| (tick - at) as f32 * DT <= BLAME)
            .map(|(id, _)| id);
        if let Some(who) = holding {
            self.robot_lets_go(who, "its robot wrecked");
        }
        if let Some(id) = by {
            self.doom(id, "killed a black robot");
        }
    }

    /// Player `id` targeted for termination: the skull on their screen; every robot that sees them
    /// comes to kill.
    pub(crate) fn doom(&mut self, id: u32, why: &str) {
        if !self.base.doomed.insert(id) {
            return;
        }
        let tick = self.tick;
        self.base
            .note(tick, id, format!("targeted for termination: {why}"));
        self.base.jailed.remove(&id);
        let at = self
            .player_index(id)
            .and_then(|k| self.base_player_at(k))
            .unwrap_or(Vec3::ZERO);
        let w = self.base.wanted.entry(id).or_insert(Wanted {
            since: tick,
            seen: tick,
            at,
        });
        w.seen = tick;
        w.at = at;
        if let Some(k) = self.player_index(id) {
            let msg = json!({"t": "skull", "on": true});
            let _ = self.players[k].tx.send(Out::Text(msg.to_string()));
        }
        for t in 0..self.troopers.list.len() {
            if let Some(b) = self.troopers.list[t].brain.as_deref_mut()
                && matches!(b.task, Task::Chase { who } | Task::Escort { who, .. } | Task::Fetch { who, .. } | Task::Load { who } if who == id)
            {
                b.task = Task::Terminate { who: id };
                if b.holding == Some(id) {
                    b.holding = None;
                }
            }
        }
        self.robot_lets_go(id, "targeted for termination");
    }

    /// Player `id` is no longer wanted, nor targeted (dead, or gone).
    fn forgive(&mut self, id: u32, why: &str) {
        let had = self.base.wanted.remove(&id).is_some();
        let doomed = self.base.doomed.remove(&id);
        self.base.jailed.remove(&id);
        self.robot_lets_go(id, why);
        if doomed && let Some(k) = self.player_index(id) {
            let msg = json!({"t": "skull", "on": false});
            let _ = self.players[k].tx.send(Out::Text(msg.to_string()));
        }
        if had || doomed {
            let tick = self.tick;
            self.base.note(tick, id, format!("no longer wanted: {why}"));
        }
        for tr in self.troopers.list.iter_mut() {
            if let Some(b) = tr.brain.as_deref_mut() {
                match b.task {
                    Task::Chase { who }
                    | Task::Terminate { who }
                    | Task::Escort { who, .. }
                    | Task::Fetch { who, .. }
                    | Task::Load { who }
                        if who == id =>
                    {
                        b.task = Task::Back;
                        if b.holding == Some(id) {
                            b.holding = None;
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// Whether robot `t` sees `at` (a ray from its head, nothing but itself and what is at `at`
    /// within `SEE`).
    fn robot_sees(&self, t: usize, at: Vec3) -> bool {
        let tr = &self.troopers.list[t];
        let head = self.body_at(tr.body.parts[h::HEAD]);
        let d = at - head;
        if d.length() > SEE || d.length() < 0.01 {
            return d.length() < 0.01;
        }
        let ray = oxijolt::RayCast::new(v3(head), d.into());
        // (seen if nothing stands in the way short of their body round the point looked at)
        let len = d.length();
        match self
            .world
            .cast_ray(&ray, &QueryFilter::new().exclude_bodies(&tr.body.parts))
        {
            Ok(Some(hit)) => hit.fraction * len >= len - 0.6,
            _ => true,
        }
    }

    /// Each tick, before the robots walk: the provocations seen (the tower entered, a police car or
    /// a base motorbike taken), who is seen, who is cooled or dead, and every base robot's mind.
    pub(crate) fn base_tick(&mut self) {
        if !self.base.made {
            return;
        }
        let tick = self.tick;
        self.tend_base_doors();
        self.tend_window_bars();
        // ---- old bodies sunk into a zap's puddle: gone
        let (due, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.base.sinking)
            .into_iter()
            .partition(|s| s.0 <= tick);
        self.base.sinking = keep;
        for (_, id, objs) in due {
            let _ = self.world.remove_ragdoll(id);
            for o in objs {
                self.remove_obj(o);
            }
        }
        // ---- the players: dead or gone, provocations by what they do, holds, the jail
        let ids: Vec<u32> = self.players.iter().map(|p| p.id).collect();
        let tracked: Vec<u32> = self
            .base
            .wanted
            .keys()
            .chain(self.base.doomed.iter())
            .chain(self.base.jailed.keys())
            .copied()
            .collect();
        for id in tracked {
            match self.player_index(id) {
                None => self.forgive(id, "gone"),
                Some(k) if matches!(self.players[k].mode, Mode::Dead { .. }) => {
                    self.forgive(id, "dead")
                }
                _ => {}
            }
        }
        let Some(b) = self.city.base.clone() else {
            return;
        };
        for id in ids {
            let Some(k) = self.player_index(id) else {
                continue;
            };
            let Some(at) = self.base_player_at(k) else {
                continue;
            };
            // the tower entered
            let inside = self.players[k].mode == Mode::Walk && b.in_tower(at);
            if inside && self.base.in_tower.insert(id) {
                self.provoke(id, "entered the command tower", at);
            } else if !inside {
                self.base.in_tower.remove(&id);
            }
            // inside the fence (D-207's addition; the owner: "yes attacking dog triggers robots, or
            // sneaking onto base"): with the fire dog kept, anyone on foot or at a wheel inside
            // the north yard, not in a cell nor in a robot's bubble, has provoked the robots (wanted,
            // D-189's chase) and the dog; told again every `INTRUDER_AGAIN` s they stay
            // (the base proper only, the north yard: the owner, 2026-11-28, "using shooting range
            // should not be trespassing on robot base")
            let yard = crate::city::base::YARD;
            let in_yard = at.x >= yard[0] && at.x <= yard[2] && at.z >= yard[1] && at.z <= yard[3];
            let within = self.base_has_dog()
                && in_yard
                && matches!(
                    self.players[k].mode,
                    Mode::Walk | Mode::Drive { .. } | Mode::Beam { .. } | Mode::Ride { .. }
                )
                && !self.base.jailed.contains_key(&id)
                && b.cell_at(at).is_none();
            if within {
                let due = self
                    .base
                    .in_yard
                    .get(&id)
                    .is_none_or(|&t| (tick - t) as f32 * DT >= INTRUDER_AGAIN);
                if due {
                    self.base.in_yard.insert(id, tick);
                    self.provoke(id, "entered the base", at);
                    self.dog_intruder(id);
                }
            } else {
                self.base.in_yard.remove(&id);
            }
            // a police car or a base motorbike taken
            let driving = match self.players[k].mode {
                Mode::Drive { veh } => Some(veh),
                _ => None,
            };
            match driving {
                Some(veh) if self.base.driving.get(&id) != Some(&veh) => {
                    self.base.driving.insert(id, veh);
                    if self.base.bikes.contains(&veh) {
                        self.provoke(id, "took a base motorbike", at);
                    } else if self
                        .vehs
                        .get(veh)
                        .is_some_and(|v| crate::police::is_police_model(v.model))
                    {
                        // (a robot's car, any police car, anywhere: D-191's addition, Q185)
                        self.provoke(id, "took a police car", at);
                    }
                }
                None => {
                    self.base.driving.remove(&id);
                }
                _ => {}
            }
            // out of a cell: escaped
            if let Some(&cell) = self.base.jailed.get(&id)
                && b.cell_at(at) != Some(cell)
            {
                self.base.jailed.remove(&id);
                self.doom(id, "escaped a cell");
            }
        }
        // ---- seen by a robot: still wanted; out of sight long enough, cooled
        let wanted: Vec<(u32, Wanted)> = self.base.wanted.iter().map(|(k, v)| (*k, *v)).collect();
        if tick % THINK == 0 {
            for (id, w) in wanted {
                let Some(k) = self.player_index(id) else {
                    continue;
                };
                let Some(at) = self.base_player_at(k) else {
                    continue;
                };
                let chest = at + Vec3::Y * 1.3;
                // (seen by one keeps them wanted, D-189; every robot within `SEE` joins, seen or
                // not: robots know where everyone is and tell each other, spawnzs2, the owner's
                // "robots can cheat and know everything, and communicate their own positions to each
                // other")
                let mut seen_by = Vec::new();
                let mut near_by = Vec::new();
                for t in 0..self.troopers.list.len() {
                    let tr = &self.troopers.list[t];
                    if tr.brain.is_none() || tr.life != Life::Up {
                        continue;
                    }
                    let pelvis = self.body_at(tr.body.parts[h::PELVIS]);
                    if pelvis.distance(at) <= SEE {
                        near_by.push(t);
                        if self.robot_sees(t, chest) {
                            seen_by.push(t);
                        }
                    }
                }
                // (in a robot's bubble they are in its hands, seen or not, D-194)
                let held = self.bubble_holder(id).is_some();
                if held || !seen_by.is_empty() {
                    if let Some(w) = self.base.wanted.get_mut(&id) {
                        w.seen = tick;
                        w.at = at;
                    }
                }
                let seen_now = !seen_by.is_empty();
                // (the chase gives up `COOL` s after any robot last saw them, though they know where
                // they are: the owner, 2026-11-25, "keep robot chase give up at 60s"; a robot seeing
                // them again, or a fresh provocation, starts the clock again; a sound does not)
                let cooled = !seen_now && (tick - w.seen) as f32 * DT > COOL;
                if held {
                } else if cooled && !self.base.doomed.contains(&id) {
                    self.forgive(id, "out of sight for a minute");
                } else if cooled {
                    // (the doomed stay doomed; the robots go back to their work)
                    for tr in self.troopers.list.iter_mut() {
                        if let Some(b) = tr.brain.as_deref_mut()
                            && b.task == (Task::Terminate { who: id })
                        {
                            b.task = Task::Back;
                        }
                    }
                } else if !near_by.is_empty() {
                    let doomed = self.base.doomed.contains(&id);
                    for t in near_by {
                        if let Some(b) = self.troopers.list[t].brain.as_deref_mut()
                            && matches!(b.task, Task::Duty | Task::Back | Task::Clear { .. })
                        {
                            b.task = if doomed {
                                Task::Terminate { who: id }
                            } else {
                                Task::Chase { who: id }
                            };
                            b.resting = false;
                        }
                    }
                }
            }
        }
        // ---- the fallen: another made in each one's place at the factory's door after a while (the
        // get-up is off, D-183), the fallen lying their while and going
        self.replace_fallen(&b);
        // ---- every base robot's mind
        let players: Vec<Vec3> = (0..self.players.len())
            .filter_map(|k| self.base_player_at(k))
            .collect();
        for t in 0..self.troopers.list.len() {
            if self.troopers.list[t].brain.is_none() {
                continue;
            }
            self.robot_mind(t, &b, &players);
        }
    }

    /// A base robot down `REPLACE` s has another of its duty made at the factory's south door, who
    /// walks out to its work; one down `LIES` s goes, as a wreck's parts do.
    fn replace_fallen(&mut self, base: &city::base::Base) {
        if self.tick % 60 != 0 {
            return;
        }
        let tick = self.tick;
        let mut make = Vec::new();
        let mut gone = Vec::new();
        for (t, tr) in self.troopers.list.iter_mut().enumerate() {
            let Some(b) = tr.brain.as_deref_mut() else {
                continue;
            };
            let Life::Down(since) = tr.life else {
                continue;
            };
            // (a legless one's `since` is far off: it counts from when it was first seen down)
            if since > tick {
                tr.life = Life::Down(tick);
                continue;
            }
            let down = (tick - since) as f32 * DT;
            let whole = !tr.body.spec.parts.iter().any(|p| p.cut);
            if !b.replaced
                && down >= REPLACE
                && (b.no_place || !whole)
                && !matches!(b.duty, Duty::Police { .. })
            {
                b.replaced = true;
                make.push((b.duty, b.walk));
            }
            if b.replaced && down >= LIES {
                gone.push(t);
            }
        }
        for t in gone.into_iter().rev() {
            let tr = self.troopers.list.remove(t);
            let _ = self.world.remove_ragdoll(tr.body.id);
            for o in tr.objs {
                self.remove_obj(o);
            }
            println!("play: the base: a fallen robot cleared away");
        }
        // (and one for each robot a spell took away, its while past, spawnzs2)
        let due: Vec<usize> = (0..self.base.anew.len())
            .filter(|&i| self.base.anew[i].2 <= tick)
            .collect();
        for &i in due.iter().rev() {
            let (duty, walk, _) = self.base.anew.remove(i);
            make.push((duty, walk));
        }
        let door = base.factory_door;
        for (duty, walk) in make {
            let feet = Vec3::new(door.x, self.floor_at(door.x, door.z, 2.0), door.z);
            let style = Style::named(walk).unwrap_or(Style::ALL[0]);
            match self.spawn_trooper_with(
                feet,
                std::f32::consts::PI,
                style,
                crate::trooper::Kind::Trooper,
                ARMS,
            ) {
                Ok(t) => {
                    let mut brain = Brain::new(duty);
                    brain.walk = style.name;
                    brain.task = Task::Back;
                    self.troopers.list[t].brain = Some(Box::new(brain));
                    println!(
                        "play: the base: a robot walks out of the factory to replace a fallen one"
                    );
                }
                Err(e) => eprintln!("play: the base: a new robot: {e}"),
            }
        }
    }

    /// Robot `t` taken out of the world by a spell (despawn, spawnzs2: the owner, 2026-11-23,
    /// "despawn should remove anything including town zombies"): whoever it holds in its bubble let
    /// go, its body and drawing gone; a base robot's place taken by another out of the factory
    /// `REPLACE` s on, a police robot's unit made again as when it loses its vehicle.
    pub(crate) fn robot_despawned(&mut self, t: usize) {
        if t >= self.troopers.list.len() {
            return;
        }
        let (duty, walk, holding) = self.troopers.list[t]
            .brain
            .as_deref()
            .map_or((None, "", None), |b| (Some(b.duty), b.walk, b.holding));
        if let Some(who) = holding {
            self.bubble_release(who, "its robot despawned");
        }
        let tr = self.troopers.list.remove(t);
        let _ = self.world.remove_ragdoll(tr.body.id);
        for o in tr.objs {
            self.remove_obj(o);
        }
        let tick = self.tick;
        match duty {
            Some(Duty::Police { unit }) => self.police_robot_despawned(unit),
            Some(d) => self
                .base
                .anew
                .push((d, walk, tick + (REPLACE / DT).round() as u64)),
            None => {}
        }
        println!("play: a robot despawned");
    }

    /// Robot `t` fallen, or stuck, and due a zap (see `ZAP_DOWN`): zapped to a standing place near by,
    /// upright. Whether it zapped.
    fn zap_check(&mut self, t: usize, base: &city::base::Base) -> bool {
        let tick = self.tick;
        let (life, pelvis, walking, whole, goal) = {
            let tr = &self.troopers.list[t];
            (
                tr.life,
                self.body_at(tr.body.parts[h::PELVIS]),
                // (turning on the spot toward its way is trying too, D-197: held up by its balance
                // it no longer falls against a ledge, but turns and walks along it)
                tr.next < tr.route.len() && (tr.cmd.speed > 0.0 || tr.spot_turning),
                !tr.body.spec.parts.iter().any(|p| p.cut),
                tr.route.get(tr.next).copied(),
            )
        };
        let was = self.troopers.list[t].watch.goal;
        let mut watch_goal = None;
        let Some(b) = self.troopers.list[t].brain.as_deref_mut() else {
            return false;
        };
        if !whole || b.resting {
            return false;
        }
        if b.zapped.is_some_and(|z| ((tick - z) as f32) * DT < ZAP_GAP) {
            b.track = None;
            return false;
        }
        let due = match life {
            Life::Down(since) => since <= tick && ((tick - since) as f32) * DT >= ZAP_DOWN,
            Life::Rising(_) => false,
            Life::Up => {
                // (stuck: trying to walk most of the while, little way made)
                if walking {
                    b.walking += 1;
                }
                match b.track {
                    None => {
                        b.track = Some((tick, pelvis));
                        b.walking = 0;
                        watch_goal = Some(goal);
                        false
                    }
                    Some((at, from)) if ((tick - at) as f32) * DT >= STUCK_SECS => {
                        let tried = b.walking as f32 * DT >= 0.8 * STUCK_SECS;
                        // (or no nearer the same point of its way, D-197)
                        let flat = |v: Vec3| v.with_y(0.0);
                        let nearer = match (was, goal) {
                            (Some(g0), Some(g)) if flat(g0).distance(flat(g)) < 1.0 => {
                                flat(from).distance(flat(g0)) - flat(pelvis).distance(flat(g0))
                            }
                            _ => f32::MAX,
                        };
                        let stuck = tried
                            && (flat(pelvis).distance(flat(from)) < STUCK_GO || nearer < STUCK_GO);
                        b.track = Some((tick, pelvis));
                        b.walking = 0;
                        watch_goal = Some(goal);
                        stuck
                    }
                    _ => false,
                }
            }
        };
        if let Some(g) = watch_goal {
            self.troopers.list[t].watch.goal = g;
        }
        if !due {
            return false;
        }
        // toward where it was going: its route's next point, else its post or round
        let toward = {
            let tr = &self.troopers.list[t];
            tr.route.get(tr.next).copied()
        }
        .unwrap_or_else(|| self.duty_home(t, base));
        let fallen = life != Life::Up;
        let again = fallen
            && self.troopers.list[t]
                .brain
                .as_deref()
                .and_then(|b| b.fell_zap)
                .is_some_and(|(at, p)| {
                    ((tick - at) as f32) * DT < ZAP_AGAIN
                        && p.with_y(0.0).distance(pelvis.with_y(0.0)) < ZAP_AGAIN_NEAR
                });
        if fallen && let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
            b.fell_zap = Some((tick, pelvis));
        }
        match self.zap_place(t, pelvis, toward, fallen && !again) {
            Some(spot) => {
                let why = if again {
                    "fallen again near by, as if stuck"
                } else if fallen {
                    "fallen"
                } else {
                    "stuck"
                };
                self.zap_trooper(t, spot, toward, why);
                true
            }
            None => {
                if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                    b.no_place = true;
                    b.zapped = Some(tick);
                }
                false
            }
        }
    }

    /// A standing place within `ZAP_REACH` of robot `t` at `at` for it to zap to: fallen, the nearest
    /// to where it lies first (then toward `toward`), so the zap is short and no faster than walking;
    /// stuck, the nearest to `toward` first, to get past what stopped it. Ground or a top within `ZAP_UP` over or under its feet, head room over it and
    /// nothing within its body's width round it (rays across at a shin's and a chest's height).
    pub(crate) fn zap_place(&self, t: usize, at: Vec3, toward: Vec3, fallen: bool) -> Option<Vec3> {
        let own = &self.troopers.list[t].body.parts;
        let feet = self.floor_at(at.x, at.z, at.y + 0.5);
        let filter = QueryFilter::new().exclude_bodies(own);
        let hits = |from: Vec3, d: Vec3| -> bool {
            let ray = oxijolt::RayCast::new(v3(from), d.into());
            self.world.cast_ray(&ray, &filter).ok().flatten().is_some()
        };
        let mut spots = Vec::new();
        for (ring, r) in ZAP_RINGS.into_iter().enumerate() {
            let n = ((std::f32::consts::TAU * r / ZAP_STEP).ceil() as usize).max(16);
            for k in 0..n {
                let a = k as f32 * std::f32::consts::TAU / n as f32;
                let x = at.x + r * a.sin();
                let z = at.z + r * a.cos();
                spots.push((ring, Vec3::new(x, 0.0, z)));
            }
        }
        let goal = toward.with_y(0.0);
        let goal_now = at.with_y(0.0).distance(goal);
        let goal_floor = self.floor_at(toward.x, toward.z, toward.y.max(feet) + 0.5);
        spots.sort_by(|(rp, p), (rq, q)| {
            let by = p.distance(goal).total_cmp(&q.distance(goal));
            if fallen { rp.cmp(rq).then(by) } else { by }
        });
        let others: Vec<Vec3> = (0..self.troopers.list.len())
            .filter(|&o| o != t)
            .map(|o| {
                self.body_at(self.troopers.list[o].body.parts[h::PELVIS])
                    .with_y(0.0)
            })
            .collect();
        for (_, p) in spots {
            if others.iter().any(|o| o.distance(p) < ZAP_APART) {
                continue;
            }
            let top = self.floor_at(p.x, p.z, feet + ZAP_UP + 0.5);
            if (top - feet).abs() > ZAP_UP || top < -5.0 {
                continue;
            }
            let base = Vec3::new(p.x, top, p.z);
            // (out of its sight, through a wall or round a corner, only to get on toward where it
            // was going: see `ZAP_GAIN`)
            let chest = Vec3::new(at.x, feet + 1.2, at.z);
            if hits(chest, base + Vec3::Y * 1.2 - chest)
                && !self.zap_onward(base, feet, toward, goal_now, goal_floor)
            {
                continue;
            }
            // (head room, and not inside anything: a ray up from just over the top meets nothing)
            if hits(base + Vec3::Y * 0.05, Vec3::Y * 2.1) {
                continue;
            }
            let clear = [0.35f32, 1.2].iter().all(|&y| {
                (0..8).all(|k| {
                    let a = k as f32 * std::f32::consts::TAU / 8.0;
                    !hits(base + Vec3::Y * y, Vec3::new(a.sin(), 0.0, a.cos()) * 0.5)
                })
            });
            if clear {
                return Some(base);
            }
        }
        None
    }

    /// Whether a place out of a robot's sight, `top` (its feet there) for one standing at `feet`
    /// high, gets it on toward `toward` (`goal_now` m from it now, its ground `goal_floor` high):
    /// `ZAP_GAIN` m nearer it, on its own level or the goal's (not up on a roof or down in a hole
    /// it cannot leave), not in a cell, and not shut in (at a chest's height, `ZAP_OPEN` m round
    /// it open at least one way in `ZAP_LOOKS`) unless the goal is in there with it (the ground
    /// from it to the goal direct, `zap_ground`).
    pub(crate) fn zap_onward(
        &self,
        top: Vec3,
        feet: f32,
        toward: Vec3,
        goal_now: f32,
        goal_floor: f32,
    ) -> bool {
        if top.with_y(0.0).distance(toward.with_y(0.0)) > goal_now - ZAP_GAIN {
            return false;
        }
        if (top.y - feet).abs() > ZAP_LEVEL && (top.y - goal_floor).abs() > ZAP_LEVEL {
            return false;
        }
        if self
            .city
            .base
            .as_ref()
            .is_some_and(|b| b.cell_at(top).is_some())
        {
            return false;
        }
        let goal = toward.with_y(goal_floor);
        let to_goal = top.with_y(0.0).distance(goal.with_y(0.0));
        if to_goal <= ZAP_REACH && self.zap_ground(top, goal, &[]).0 >= to_goal - 1e-3 {
            return true;
        }
        let layers = [oxijolt::ObjectLayer::NON_MOVING];
        let filter = QueryFilter::new().object_layers(&layers);
        let chest = top + Vec3::Y * 1.2;
        (0..ZAP_LOOKS).any(|k| {
            let a = k as f32 * std::f32::consts::TAU / ZAP_LOOKS as f32;
            let ray = oxijolt::RayCast::new(
                v3(chest),
                (Vec3::new(a.sin(), 0.0, a.cos()) * ZAP_OPEN).into(),
            );
            self.world.cast_ray(&ray, &filter).ok().flatten().is_none()
        })
    }

    /// The ground from `a` (its height `a.y`) toward `b` over the level, looked at every
    /// `ZAP_PROBE` m (see `ZAP_SLOPE`): how far it runs direct from `a`, and its heights at each
    /// look up to there (`a.y` first). `skip`'s bodies (the robot's own) are not in the way.
    fn zap_ground(&self, a: Vec3, b: Vec3, skip: &[oxijolt::BodyId]) -> (f32, Vec<f32>) {
        let flat = (b - a).with_y(0.0);
        let far = flat.length();
        let mut heights = vec![a.y];
        if far < 1e-3 {
            return (far, heights);
        }
        let n = (far / ZAP_PROBE).ceil() as usize;
        let step = far / n as f32;
        let filter = QueryFilter::new().exclude_bodies(skip);
        let (mut was, mut h) = (a.with_y(0.0), a.y);
        for i in 1..=n {
            let p = a.with_y(0.0) + flat * (i as f32 / n as f32);
            // (from just over where it is: a wall's foot reads as a step up to the ray's start)
            let next = self.floor_at(p.x, p.z, h + 0.5);
            if (next - h).abs() > ZAP_SLOPE * step + ZAP_ROUGH {
                return (step * (i - 1) as f32, heights);
            }
            let from = was.with_y(h + ZAP_SHIN);
            let ray = oxijolt::RayCast::new(v3(from), (p.with_y(next + ZAP_SHIN) - from).into());
            if self.world.cast_ray(&ray, &filter).ok().flatten().is_some() {
                return (step * (i - 1) as f32, heights);
            }
            heights.push(next);
            (was, h) = (p, next);
        }
        (far, heights)
    }

    /// Robot `t` zapped to `spot` (its feet), upright there facing `toward`: the same robot, its mind
    /// and walk kept, its body made again standing; a flash and a crack where it was and where it is,
    /// heard as the page plays it (`robot_zap`).
    fn zap_trooper(&mut self, t: usize, spot: Vec3, toward: Vec3, why: &str) {
        let tick = self.tick;
        let (kind, walk, from, pace, running) = {
            let tr = &self.troopers.list[t];
            (
                tr.kind,
                tr.walk,
                self.body_at(tr.body.parts[h::PELVIS]),
                tr.pace,
                tr.running,
            )
        };
        // (`PLAY_TUNE_TWICE=1`, for a measure: as before the robotrun fix, the walker it stood in
        // with its tune's scales put on it a second time)
        let (style_name, tune) = if crate::trooper::tune_twice() {
            let w = &self.troopers.list[t].walker;
            (w.style.name, w.tune)
        } else {
            (walk.0.name, walk.1)
        };
        let d = (toward - spot).with_y(0.0);
        let yaw = if d.length() > 0.1 {
            d.x.atan2(d.z)
        } else {
            0.0
        };
        let style = if style_name == "run" {
            Style::RUN
        } else {
            Style::named(style_name).unwrap_or(Style::MARCH)
        };
        // (always by the puddle; seen the whole way when close and direct, else fading out as it
        // leaves and in as it arrives: see `ZAP_CLOSE`)
        let foot = self.floor_at(from.x, from.z, from.y + 0.5);
        let far = (spot - from).with_y(0.0).length();
        let start = Vec3::new(from.x, foot, from.z);
        let skip = self.troopers.list[t].body.parts.clone();
        let (out, ahead) = self.zap_ground(start, spot, &skip);
        let direct = far <= ZAP_CLOSE
            && out >= far - 1e-3
            && ahead.last().is_some_and(|&y| (y - spot.y).abs() <= 0.15);
        let (back, behind) = if direct {
            (far, Vec::new())
        } else {
            self.zap_ground(spot, start, &skip)
        };
        // (the fades, m from each end: within its direct ground, the running puddle's half length
        // (the page's: 0.42 m round, drawn 1.6 to 3 times as long) and a little short of where that
        // ends, and not over half the way)
        let reach = 0.42 * (1.6 + (0.1 * far).min(1.4)) + 0.1;
        let fade = |clear: f32| {
            (clear - reach)
                .min(ZAP_FADE)
                .min(0.45 * far)
                .max(0.3_f32.min(0.45 * far))
        };
        let fades = (!direct).then(|| (fade(out), fade(back)));
        // (the ground's heights along the way, every half metre or so, for the page to lay it on: from
        // each end over its direct ground, straight across between)
        let at_probe = |hs: &[f32], s: f32| -> Option<f32> {
            let k = (s / far * ((far / ZAP_PROBE).ceil())).round() as usize;
            hs.get(k).copied()
        };
        let pts = ((far / 0.5).ceil() as usize).clamp(1, 32);
        let ground: Vec<f32> = (0..=pts)
            .map(|i| {
                let s = far * i as f32 / pts as f32;
                if direct {
                    return at_probe(&ahead, s).unwrap_or(spot.y);
                }
                match (at_probe(&ahead, s), at_probe(&behind, far - s)) {
                    (Some(y), _) if s <= out => y,
                    (_, Some(y)) if far - s <= back => y,
                    _ => foot + (spot.y - foot) * s / far.max(1e-3),
                }
            })
            .collect();
        let run = (far / ZAP_RUN).max(ZAP_RUN_MIN);
        let dur = ZAP_SINK + run + ZAP_RISE;
        let Ok(nt) = self.spawn_trooper_with(spot, yaw, style, kind, ARMS) else {
            return;
        };
        let mut fresh = self.troopers.list.remove(nt);
        if crate::trooper::tune_twice() {
            fresh.walker.set_tune(tune);
        } else {
            // (its walk's tune on its walk as made: the walker it was spawned with has its kind's
            // tune on it already, and `set_tune` on that put the scales on twice, its hips 0.928 m
            // up on legs of 0.94 rather than 0.894; a run it goes back to as its next step starts)
            let mut w = lab::march::Walker::new(&self.world, &fresh.body, walk.0);
            w.set_tune(tune);
            fresh.walker = w;
        }
        fresh.walk = walk;
        fresh.running = running;
        // (it stands still until it is made again, and a moment after before it walks on: from a
        // standstill straight into a stride it fell)
        fresh.start_at = fresh.start_at.max(tick + ((dur + ZAP_SETTLE) / DT) as u64);
        fresh.pace = pace;
        fresh.mood = self.troopers.list[t].mood;
        let mut old = std::mem::replace(&mut self.troopers.list[t], fresh);
        // (the same robot: its serial kept, D-212)
        self.troopers.list[t].serial = old.serial;
        if let Some(mut b) = old.brain.take() {
            b.zapped = Some(tick);
            b.no_place = false;
            b.track = None;
            b.strike = None;
            b.fist_was = None;
            b.zaps += 1;
            b.zap_busy = tick + (dur / DT) as u64;
            // (whoever is in its bubble stays in it: it holds it from where it lands, D-194)
            self.troopers.list[t].brain = Some(b);
        }
        // (its old body lies there while it sinks into the puddle)
        let old_objs = old.objs.clone();
        self.base.sinking.push((
            tick + (ZAP_SINK / DT) as u64,
            old.body.id,
            std::mem::take(&mut old.objs),
        ));
        if self.troopers.list[t].mood == Mood::Berserk {
            // (its eyes as they were: the head's object is new)
            self.troopers.list[t].mood = Mood::Calm;
            self.set_trooper_mood(t, Mood::Berserk);
        }
        // (for the measures: whether it saw where it went, and where that is)
        let seen = {
            let chest = Vec3::new(from.x, foot + 1.2, from.z);
            let ray = oxijolt::RayCast::new(v3(chest), (spot + Vec3::Y * 1.2 - chest).into());
            let mut skip = self.troopers.list[t].body.parts.clone();
            skip.extend(old.body.parts.iter().copied());
            self.world
                .cast_ray(&ray, &QueryFilter::new().exclude_bodies(&skip))
                .ok()
                .flatten()
                .is_none()
        };
        let place = match self.city.base.as_ref() {
            Some(b) if b.cell_at(spot).is_some() => "in a cell",
            Some(b) if b.in_tower(spot) => "in the tower",
            Some(b) if b.inside(spot) => "in the yards",
            _ => "outside the base",
        };
        println!(
            "play: the base: robot {t} zapped ({why}) at {:.1} s from ({:.1}, {:.1}, {:.1}) to ({:.1}, {:.1}, {:.1}), {:.1} m, {}, {} {place}, {:.1} m up",
            tick as f32 * DT,
            from.x,
            from.y,
            from.z,
            spot.x,
            spot.y,
            spot.z,
            far,
            match fades {
                None => "seen the whole way".to_string(),
                Some((o, i)) => format!(
                    "fading out over {o:.1} m and in over {i:.1} m (direct {out:.1} m from it, {back:.1} m to it)"
                ),
            },
            if seen { "in sight" } else { "out of sight" },
            spot.y - foot
        );
        // (for the page to draw it: the floor under where it was, its old body's parts and its new
        // one's, the ground between, the fades and its times)
        let objs = self.troopers.list[t].objs.clone();
        self.event(
            "robot_zap",
            from,
            json!({
                "to": [spot.x, spot.y, spot.z],
                "foot": foot,
                "objs": objs,
                "old": old_objs,
                "mode": if direct { "puddle" } else { "fade" },
                "ground": ground,
                "fade": fades.map(|(o, i)| [o, i]),
                "sink": ZAP_SINK,
                "run": run,
                "rise": ZAP_RISE,
                "dur": dur,
            }),
        );
    }

    /// Robot `t`'s mind this tick (see the module's note).
    fn robot_mind(&mut self, t: usize, base: &city::base::Base, players: &[Vec3]) {
        let tick = self.tick;
        let (pelvis, life) = {
            let tr = &self.troopers.list[t];
            (self.body_at(tr.body.parts[h::PELVIS]), tr.life)
        };
        let here = pelvis.with_y(0.0);
        // fallen or stuck: a zap to a standing place near by (D-189's addition)
        if self.zap_check(t, base) {
            return;
        }
        // (in a zap's transfer: it minds nothing until made again)
        if self.troopers.list[t]
            .brain
            .as_deref()
            .is_some_and(|b| tick < b.zap_busy)
        {
            let tr = &mut self.troopers.list[t];
            tr.route.clear();
            tr.next = 0;
            return;
        }
        if life != Life::Up {
            // (down, its bubble held where it is till it is up, D-194)
            return;
        }
        // rest with nobody near and nothing to do
        let near = players.iter().any(|p| p.distance(pelvis) < REST_FAR)
            || matches!(
                self.troopers.list[t].brain.as_deref().map(|b| b.duty),
                Some(Duty::Police { .. })
            );
        {
            let tr = &mut self.troopers.list[t];
            let b = tr.brain.as_deref_mut().expect("a brain");
            let idle = b.task == Task::Duty && b.strike.is_none() && b.holding.is_none();
            if !near && idle {
                if !b.resting {
                    b.resting = true;
                    tr.route.clear();
                    tr.next = 0;
                    tr.cmd.speed = 0.0;
                    for &p in &tr.body.parts {
                        if let Ok(mut body) = self.world.body_mut(p) {
                            let _ = body.deactivate();
                        }
                    }
                }
                return;
            }
            if b.resting {
                b.resting = false;
                if let Ok(mut r) = self.world.ragdoll_mut(tr.body.id) {
                    r.activate();
                }
            }
        }
        // the hold: its bubble still there, its arm reaching for it
        self.hold_tick(t);
        // its blow under way: done
        {
            let b = self.troopers.list[t].brain.as_deref_mut().expect("a brain");
            if let Some(st) = b.strike
                && !st.armed
                && (tick - st.from) as f32 * DT > WIND + SWING + RECOVER
            {
                if st.aim == Aim::Zombie {
                    self.base.zombie_swings += 1;
                }
                b.strike = None;
            }
        }
        // (wound up: it swings the tick what it is aimed at comes within its reach)
        self.swing_check(t);
        if tick % THINK != 0 {
            return;
        }
        // hacked, or after a hacked one (D-212): its orders, nothing of its own
        match self.troopers.list[t].brain.as_deref().map(|b| b.task) {
            Some(Task::Hacked) => {
                self.hacked_mind(t);
                return;
            }
            Some(Task::Purge { unit }) => {
                self.purge_mind(t, unit);
                return;
            }
            _ => {}
        }
        // a zombie in its way, or in the base, is struck
        let task = self.troopers.list[t]
            .brain
            .as_deref()
            .expect("a brain")
            .task;
        let busy = matches!(
            task,
            Task::Escort { .. } | Task::Fetch { .. } | Task::Load { .. }
        );
        if !busy {
            if let Some(z) = self.zombie_to_clear(t, base) {
                if let Some(b) = self.troopers.list[t].brain.as_deref_mut()
                    && matches!(b.task, Task::Duty | Task::Back | Task::Clear { .. })
                {
                    b.task = Task::Clear { at: z };
                }
            }
        }
        let task = self.troopers.list[t]
            .brain
            .as_deref()
            .expect("a brain")
            .task;
        match task {
            Task::Duty => self.do_duty(t, base),
            Task::Back => {
                let home = self.duty_home(t, base);
                if here.distance(home.with_y(0.0)) < 0.8 {
                    if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                        b.task = Task::Duty;
                    }
                } else {
                    self.walk_to(t, home, 0.5);
                }
            }
            Task::Clear { at } => {
                // the nearest whole zombie near where it was seen, else back
                let Some((z, zat)) = self.nearest_zombie(at, 3.0) else {
                    if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                        b.task = Task::Back;
                    }
                    return;
                };
                if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                    b.task = Task::Clear { at: zat };
                }
                let zv = self
                    .world
                    .body(self.zombies[z].body.parts[h::PELVIS])
                    .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
                // (it walks to where the zombie will be, into its way, as the spiders meet a player
                // where they will be, D-100: it cannot catch a zombie walking off)
                let pelvis = self.body_at(self.troopers.list[t].body.parts[h::PELVIS]);
                let mut lead =
                    zat + zv.with_y(0.0) * (zat.distance(pelvis) / LEAD_PACE).min(LEAD_MOST);
                // (a guard holds its post, a step or two off it at most: walking out after zombies
                // the guards fell, 8 and 11 s into the gate's run, nothing near them)
                if let Some(Duty::Guard { at: post, .. }) =
                    self.troopers.list[t].brain.as_deref().map(|b| b.duty)
                {
                    let off = (lead - post).with_y(0.0);
                    if off.length() > guard_step() {
                        lead = post + off.normalize_or_zero() * guard_step();
                    }
                }
                self.close_and_strike(t, lead, self.zombie_head(z), zv, Aim::Zombie);
            }
            Task::Chase { who } => {
                let Some(k) = self.player_index(who) else {
                    if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                        b.task = Task::Back;
                    }
                    return;
                };
                let Some(w) = self.base.wanted.get(&who).copied() else {
                    if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                        b.task = Task::Back;
                    }
                    return;
                };
                // (on foot it can take them; in a vehicle it walks after it; where they are, seen
                // or not: robots know, spawnzs2; before, where it last saw them)
                let at = self.base_player_at(k).unwrap_or(w.at);
                let held = self.troopers.list[t]
                    .brain
                    .as_deref()
                    .and_then(|b| b.holding);
                if held == Some(who) {
                    // (a police robot with its car or bike waiting takes them to it, D-191, to tow
                    // their bubble, D-194; at the base, to a cell)
                    if let Some(Duty::Police { unit }) =
                        self.troopers.list[t].brain.as_deref().map(|b| b.duty)
                        && !base.inside(pelvis)
                        && self
                            .police
                            .units
                            .get(unit)
                            .is_some_and(|u| u.gone.is_none() && u.slot.is_some())
                    {
                        if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                            b.task = Task::Load { who };
                        }
                        return;
                    }
                    let cell = self.free_cell(base);
                    if let (Some(cell), Some(b)) =
                        (cell, self.troopers.list[t].brain.as_deref_mut())
                    {
                        b.task = Task::Escort { who, cell, at: 0 };
                    }
                    return;
                }
                self.walk_to(t, at, STRIKE_FROM * 0.8);
                if self.players[k].mode == Mode::Walk {
                    self.try_grab(t, k);
                }
            }
            Task::Escort { who, cell, at } => self.escort(t, who, cell, at, base),
            Task::Hacked | Task::Purge { .. } => {}
            Task::Fetch { who, slot, at } => {
                if let Some(Duty::Police { unit }) =
                    self.troopers.list[t].brain.as_deref().map(|b| b.duty)
                {
                    self.police_fetch(t, unit, who, slot, at);
                }
            }
            Task::Load { who } => {
                if let Some(Duty::Police { unit }) =
                    self.troopers.list[t].brain.as_deref().map(|b| b.duty)
                {
                    self.police_load(t, unit, who);
                }
            }
            Task::Terminate { who } => {
                let Some(k) = self.player_index(who) else {
                    if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                        b.task = Task::Back;
                    }
                    return;
                };
                let w = self.base.wanted.get(&who).copied();
                // (where they are, seen or not: robots know, spawnzs2)
                let Some(target) = self.base_player_at(k).or(w.map(|w| w.at)) else {
                    return;
                };
                let head = target + Vec3::Y * (HEIGHT - 0.15);
                let pv = if self.players[k].mode == Mode::Walk {
                    self.players[k].vel
                } else {
                    Vec3::ZERO
                };
                self.close_and_strike(t, target, head, pv, Aim::Player(who));
            }
        }
    }

    /// Where robot `t`'s duty is: its post, or its round's next point.
    fn duty_home(&self, t: usize, base: &city::base::Base) -> Vec3 {
        let b = self.troopers.list[t].brain.as_deref().expect("a brain");
        match b.duty {
            Duty::Guard { at, .. } => at,
            Duty::Patrol { round } => {
                let r = &base.rounds[round];
                r[b.leg % r.len()]
            }
            Duty::Police { unit } => {
                let waits = self
                    .police
                    .units
                    .get(unit)
                    .is_some_and(|u| u.gone.is_none() && u.job == crate::police::Job::Out);
                if waits {
                    self.police_door(unit).unwrap_or(base.factory_door)
                } else {
                    base.factory_door
                }
            }
        }
    }

    /// Robot `t` about its duty: at its post facing out, or on to its round's next point.
    fn do_duty(&mut self, t: usize, base: &city::base::Base) {
        let pelvis = self.body_at(self.troopers.list[t].body.parts[h::PELVIS]);
        let duty = self.troopers.list[t]
            .brain
            .as_deref()
            .expect("a brain")
            .duty;
        match duty {
            Duty::Guard { at, facing } => {
                if pelvis.with_y(0.0).distance(at.with_y(0.0)) > 0.8 {
                    self.walk_to(t, at, 0.5);
                } else {
                    let tr = &mut self.troopers.list[t];
                    tr.route.clear();
                    tr.next = 0;
                    tr.cmd.heading = facing;
                }
            }
            Duty::Patrol { round } => {
                let r = &base.rounds[round];
                let b = self.troopers.list[t].brain.as_deref_mut().expect("a brain");
                let to = r[b.leg % r.len()];
                if pelvis.with_y(0.0).distance(to.with_y(0.0)) < 0.8 {
                    b.leg = (b.leg + 1) % r.len();
                }
                let to = r[b.leg % r.len()];
                self.walk_to(t, to, 0.5);
            }
            Duty::Police { .. } => {
                let home = self.duty_home(t, base);
                self.walk_to(t, home, 0.3);
            }
        }
    }

    /// Robot `t` walks toward `to`, stopping `short` m before it (for `police.rs`).
    pub(crate) fn trooper_walk(&mut self, t: usize, to: Vec3, short: f32) {
        self.walk_to(t, to, short);
    }

    /// Robot `t` walks toward `to`, stopping `short` m before it; with someone in its bubble that
    /// falls behind, it waits for it, or goes back to it (D-194).
    pub(crate) fn walk_to(&mut self, t: usize, to: Vec3, short: f32) {
        let (to, short) = match self.bubble_holds_back(t) {
            Some(p) => (p, bubble::ALONGSIDE),
            None => (to, short),
        };
        let tr = &mut self.troopers.list[t];
        let pelvis = self.world.body(tr.body.parts[h::PELVIS]).ok();
        let here = pelvis.map_or(Vec3::ZERO, |b| Vec3::from(b.position()));
        let d = (to - here).with_y(0.0);
        let goal = if d.length() > short {
            to - d.normalize_or_zero() * short
        } else {
            here
        };
        tr.route = vec![goal.with_y(0.0)];
        tr.next = 0;
        tr.lap = false;
        // (a robot just zapped keeps its moment on the spot, `ZAP_SETTLE`)
        if tr.start_at <= self.tick {
            tr.start_at = 0;
        }
        // (it turns as it walks to what it goes after, and on the spot only when far round)
        tr.spot_turn = 1.2;
        if d.length() > 0.01 {
            tr.cmd.heading = d.x.atan2(d.z);
        }
    }

    /// Robot `t` closes on `at` (across the ground); within `ARM_FROM` of it, it holds its arm
    /// wound up, and with `target` within its reach of its right shoulder it swings. What comes
    /// toward it, it stands and waits for.
    pub(crate) fn close_and_strike(
        &mut self,
        t: usize,
        at: Vec3,
        target: Vec3,
        tv: Vec3,
        aim: Aim,
    ) {
        let tick = self.tick;
        let (pelvis, facing, state) = {
            let tr = &self.troopers.list[t];
            let s = h::State::read(&self.world, &tr.body);
            (s.pos[h::PELVIS], march::yaw_of(s.rot[h::PELVIS]), s)
        };
        // (where it walks to, `at`, may lead what it goes after; how near that is, by the target)
        let walk = (at - pelvis).with_y(0.0);
        let d = (target - pelvis).with_y(0.0);
        let strike = self.troopers.list[t]
            .brain
            .as_deref()
            .and_then(|b| b.strike);
        let fwd = Vec3::new(facing.sin(), 0.0, facing.cos());
        // (the arm on its side: its left if it stands to its left)
        let left_way = Vec3::new(facing.cos(), 0.0, -facing.sin());
        let lateral = (target - pelvis).with_y(0.0).dot(left_way);
        let left = match strike {
            Some(st) if st.armed && lateral.abs() < 0.25 => st.left,
            _ => lateral > 0.0,
        };
        let shoulder = shoulder_on(&state, left);
        let f = (target - shoulder).with_y(0.0);
        let pressed = d.length() < PRESSED;
        let in_reach = pressed
            || (f.length() <= STRIKE_REACH
                && f.dot(fwd) > -0.1
                && (target.y - shoulder.y).abs() < 0.5);
        let coming = tv.with_y(0.0).dot(-d.normalize_or_zero()) > 0.3;
        let swinging = strike.is_some_and(|st| !st.armed);
        // (one lying or crawling: walked over, its weight on it)
        if aim == Aim::Zombie && !swinging && target.y < shoulder.y - TREAD_LOW {
            let past = target + d.normalize_or(fwd) * TREAD_PAST;
            if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                b.strike = None;
            }
            self.walk_to(t, past, 0.0);
            return;
        }
        let tr = &mut self.troopers.list[t];
        if swinging {
            // (the swing under way: stand)
            tr.route.clear();
            tr.next = 0;
            return;
        }
        if d.length() <= ARM_FROM {
            // near: wound up, square to it; in reach, the swing
            tr.route.clear();
            tr.next = 0;
            tr.cmd.heading = d.x.atan2(d.z);
            let Some(b) = tr.brain.as_deref_mut() else {
                return;
            };
            let off = march::angle_diff(f.x.atan2(f.z), facing).abs();
            let armed_here = strike.is_some_and(|st| st.armed && st.left == left);
            if in_reach && (off < 0.9 || pressed) && armed_here {
                b.strike = Some(Strike {
                    from: tick.saturating_sub((WIND / DT) as u64),
                    target,
                    aim,
                    landed: false,
                    fastest: 0.0,
                    jolt: 0.0,
                    armed: false,
                    left,
                });
            } else if strike.is_none() || (strike.is_some_and(|st| st.armed) && !armed_here) {
                // (wound up on the side it stands, or the other arm now it has crossed over)
                b.strike = Some(Strike {
                    from: tick,
                    target,
                    aim,
                    landed: false,
                    fastest: 0.0,
                    jolt: 0.0,
                    armed: true,
                    left,
                });
            } else if let Some(st) = b.strike.as_mut() {
                st.target = target;
            }
            // (what is not coming to it, it steps in on)
            if !coming && !in_reach && walk.length() > 0.5 {
                self.walk_to(t, at, 0.0);
            }
        } else if (coming && d.length() < 3.5) || walk.length() < 0.5 {
            // (it comes to it, or it is where it should be: it stands square to it and waits)
            tr.route.clear();
            tr.next = 0;
            tr.cmd.heading = d.x.atan2(d.z);
        } else {
            // (on toward it: the walk stops within half a metre of where it is sent, so it is sent
            // to the target itself and stopped above when in reach)
            if let Some(b) = tr.brain.as_deref_mut()
                && b.strike.is_some_and(|st| st.armed)
            {
                b.strike = None;
            }
            self.walk_to(t, at, 0.0);
        }
    }

    /// Robot `t` wound up (its blow armed): swung, if what it is aimed at (its target kept fresh: a
    /// zombie's head near it, or the player's) is within its reach of its right shoulder.
    fn swing_check(&mut self, t: usize) {
        let tick = self.tick;
        let Some(st) = self.troopers.list[t]
            .brain
            .as_deref()
            .and_then(|b| b.strike)
        else {
            return;
        };
        if !st.armed {
            return;
        }
        let target = match st.aim {
            Aim::Player(id) => self
                .player_index(id)
                .and_then(|k| self.base_player_at(k))
                .map(|f| f + Vec3::Y * (HEIGHT - 0.15)),
            Aim::Unit(u) => self.unit_aim(u).map(|a| a.1),
            _ => self
                .nearest_zombie(st.target, 1.0)
                .map(|(z, _)| self.zombie_head(z)),
        };
        let Some(target) = target else {
            return;
        };
        let (shoulder, facing, pelvis) = {
            let s = h::State::read(&self.world, &self.troopers.list[t].body);
            (
                shoulder_on(&s, st.left),
                march::yaw_of(s.rot[h::PELVIS]),
                s.pos[h::PELVIS],
            )
        };
        let fwd = Vec3::new(facing.sin(), 0.0, facing.cos());
        let f = (target - shoulder).with_y(0.0);
        let reach = (target - pelvis).with_y(0.0).length() < PRESSED
            || (f.length() <= STRIKE_REACH
                && f.dot(fwd) > 0.0
                && (target.y - shoulder.y).abs() < 0.5);
        if let Some(b) = self.troopers.list[t].brain.as_deref_mut()
            && let Some(s) = b.strike.as_mut()
        {
            s.target = target;
            if reach {
                s.armed = false;
                s.from = tick.saturating_sub((WIND / DT) as u64);
            }
        }
    }

    /// The zombie robot `t` should go after now: inside the walls or near a gate within
    /// `CLEAR_NEAR` of it, or in its way; where it is.
    fn zombie_to_clear(&self, t: usize, base: &city::base::Base) -> Option<Vec3> {
        let tr = &self.troopers.list[t];
        let pelvis = self.body_at(tr.body.parts[h::PELVIS]);
        let facing = march::yaw_of(
            self.world
                .body(tr.body.parts[h::PELVIS])
                .map_or(Quat::IDENTITY, |b| Quat::from(b.rotation())),
        );
        let ahead = Vec3::new(facing.sin(), 0.0, facing.cos());
        let walking = tr.cmd.speed > 0.0;
        let mut best: Option<(f32, Vec3)> = None;
        for z in 0..self.zombies.len() {
            if !self.zombie_alive(z) {
                continue;
            }
            let at = self.body_at(self.zombies[z].body.parts[h::PELVIS]);
            let d = (at - pelvis).with_y(0.0);
            let dist = d.length();
            if dist > CLEAR_NEAR {
                continue;
            }
            let in_base = base.inside(at)
                || base
                    .gates
                    .iter()
                    .any(|g| g.0.with_y(0.0).distance(at.with_y(0.0)) < GATE_NEAR);
            let in_way = walking && dist < IN_THE_WAY && d.dot(ahead) > 0.3 * dist;
            // (a guard goes after what comes near its post, and leaves the rest to the others)
            let near_post = match tr.brain.as_deref().map(|b| b.duty) {
                Some(Duty::Guard { at: post, .. }) => {
                    post.with_y(0.0).distance(at.with_y(0.0)) < GUARD_CLEAR
                }
                _ => true,
            };
            if ((in_base && near_post) || in_way) && best.is_none_or(|b| dist < b.0) {
                best = Some((dist, at));
            }
        }
        best.map(|b| b.1)
    }

    /// The nearest zombie alive within `within` of `at`: its index and its pelvis.
    pub(crate) fn nearest_zombie(&self, at: Vec3, within: f32) -> Option<(usize, Vec3)> {
        let mut best: Option<(f32, usize, Vec3)> = None;
        for z in 0..self.zombies.len() {
            if !self.zombie_alive(z) {
                continue;
            }
            let p = self.body_at(self.zombies[z].body.parts[h::PELVIS]);
            let d = p.with_y(0.0).distance(at.with_y(0.0));
            if d <= within && best.is_none_or(|b| d < b.0) {
                best = Some((d, z, p));
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// Each base robot standing on a zombie (D-191, `TREAD_LOW`): a foot of a robot up that touched
    /// a zombie's head or trunk in the last step from above it bears its share of the robot's weight
    /// (all of it with the other foot higher, else half) on it; more than `roadkill::CRUSH` crushes
    /// it as a tyre does: its head popped, or dead where it lies.
    fn robots_tread(&mut self) {
        const TRUNK: [usize; 4] = [h::PELVIS, h::ABDOMEN, h::CHEST, h::HEAD];
        let mut crushed: Vec<(usize, usize, f32)> = Vec::new();
        for tr in &self.troopers.list {
            if tr.brain.is_none() || tr.life != Life::Up {
                continue;
            }
            let feet = [tr.body.parts[h::FOOT_L], tr.body.parts[h::FOOT_R]];
            let fy = [self.body_at(feet[0]).y, self.body_at(feet[1]).y];
            let weight = tr.body.spec.mass * 9.81;
            let near = self.body_at(tr.body.parts[h::PELVIS]);
            for z in 0..self.zombies.len() {
                if !self.zombie_alive(z) || crushed.iter().any(|c| c.0 == z) {
                    continue;
                }
                let zb = &self.zombies[z];
                if self.body_at(zb.body.parts[h::PELVIS]).distance(near) > 2.5 {
                    continue;
                }
                'parts: for &p in &TRUNK {
                    if zb.body.spec.parts[p].cut {
                        continue;
                    }
                    let part = zb.body.parts[p];
                    let py = self.body_at(part).y;
                    for k in 0..2 {
                        if fy[k] <= py
                            || !self
                                .world
                                .were_bodies_in_contact(feet[k], part)
                                .unwrap_or(false)
                        {
                            continue;
                        }
                        let n = if fy[1 - k] > fy[k] + 0.05 {
                            weight
                        } else {
                            weight / 2.0
                        };
                        if n > crate::roadkill::CRUSH {
                            crushed.push((z, p, n));
                            break 'parts;
                        }
                    }
                }
            }
        }
        for (z, part, n) in crushed {
            let Some((at, _)) = pose(&self.world, self.zombies[z].body.parts[part]) else {
                continue;
            };
            let was = self.zombie_alive(z);
            println!(
                "play: a robot stood on a zombie's {} and crushed it ({n:.0} N)",
                h::PARTS[part].name
            );
            if part == h::HEAD {
                let e = self.cut_news(&self.zombies[z].body, part, at, Vec3::NEG_Y, None);
                self.event("cut", at, e);
                if let Err(e) = self.cut_zombie(z, part) {
                    eprintln!("play: a robot's tread: {e}");
                }
                self.base.zombie_heads += 1;
            } else {
                if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[z].body.id) {
                    r.stop_motors();
                }
                self.zombies[z].brain = None;
                let floor = self.floor_under(at);
                self.event(
                    "crush",
                    at,
                    json!({"part": h::PARTS[part].name, "floor": floor}),
                );
            }
            self.base.zombie_parts += 1;
            self.base.trodden += 1;
            self.tally_zombie(z, was, "zombies_other", None);
        }
    }

    /// Zombie `z`'s head (its chest if its head is off).
    pub(crate) fn zombie_head(&self, z: usize) -> Vec3 {
        let zb = &self.zombies[z];
        let part = if zb.body.spec.parts[h::HEAD].cut {
            h::CHEST
        } else {
            h::HEAD
        };
        self.body_at(zb.body.parts[part])
    }

    /// Robot `t`'s right fist: the end of its forearm away from its elbow.
    pub(crate) fn robot_fist(&self, t: usize) -> Option<Vec3> {
        let left = self
            .troopers
            .list
            .get(t)?
            .brain
            .as_deref()
            .and_then(|b| b.strike)
            .is_some_and(|st| st.left);
        self.robot_fist_on(t, left)
    }

    /// Robot `t`'s fist on its left arm or its right: the end of that forearm away from its elbow.
    pub(crate) fn robot_fist_on(&self, t: usize, left: bool) -> Option<Vec3> {
        let tr = self.troopers.list.get(t)?;
        let (up, fore) = arm(left);
        if tr.body.spec.parts[fore].cut {
            return None;
        }
        let (at, rot) = pose(&self.world, tr.body.parts[fore])?;
        let half = match tr.body.spec.parts[fore].geometry {
            h::Geometry::Capsule {
                half_height,
                radius,
            } => half_height + radius,
            h::Geometry::Box(b) => b.y,
        };
        let elbow = self.body_at(tr.body.parts[up]);
        let a = at + rot * Vec3::Y * half;
        let b = at - rot * Vec3::Y * half;
        Some(if a.distance(elbow) > b.distance(elbow) {
            a
        } else {
            b
        })
    }

    /// A cell whose door is whole and nobody in it, the first.
    fn free_cell(&self, base: &city::base::Base) -> Option<usize> {
        (0..base.cells.len()).find(|&c| {
            !self.base.jailed.values().any(|&j| j == c)
                && self
                    .base
                    .doors
                    .get(c)
                    .is_some_and(|d| d.given.is_none() && d.hinge.is_some())
        })
    }

    /// Robot `t` going after player `k`: its fist within `GRAB_REACH` of them, it takes hold.
    fn try_grab(&mut self, t: usize, k: usize) {
        let Some(fist) = self.robot_fist(t) else {
            return;
        };
        let Some(feet) = self.base_player_at(k) else {
            return;
        };
        let pelvis = self.body_at(self.troopers.list[t].body.parts[h::PELVIS]);
        if pelvis.with_y(0.0).distance(feet.with_y(0.0)) > HOLD_FROM {
            return;
        }
        // (the fist to the capsule's surface: the gap from its axis less its radius)
        let y = fist.y.clamp(feet.y + RADIUS, feet.y + HEIGHT - RADIUS);
        let gap = fist.distance(Vec3::new(feet.x, y, feet.z)) - RADIUS;
        if gap > GRAB_REACH {
            // (it reaches for them: the arm out toward their chest)
            let tick = self.tick;
            if let Some(b) = self.troopers.list[t].brain.as_deref_mut()
                && b.strike.is_none()
            {
                b.strike = Some(Strike {
                    from: tick.saturating_sub((WIND / DT) as u64),
                    target: feet + Vec3::Y * 1.2,
                    aim: Aim::Reach,
                    landed: true,
                    fastest: 0.0,
                    jolt: 0.0,
                    armed: false,
                    left: false,
                });
            }
            return;
        }
        let id = self.players[k].id;
        // (a police robot's bubble keeps off its own vehicle, which it forms beside)
        let group = match self.troopers.list[t].brain.as_deref().map(|b| b.duty) {
            Some(Duty::Police { unit }) => self
                .police
                .units
                .get(unit)
                .and_then(|u| u.slot)
                .and_then(|s| self.vehs.get(s))
                .map(|v| v.group),
            _ => None,
        };
        if !self.bubble_make(k, group) {
            return;
        }
        if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
            b.holding = Some(id);
            b.strike = None;
        }
        let tick = self.tick;
        self.base.note(tick, id, "caught in a robot's bubble");
        let _ = fist;
    }

    /// Robot `t`'s hold on whoever is in its bubble this tick (D-194): gone (let go, faded), it
    /// holds nobody. (Its arm does not reach for it: reaching out to its side as it walked, the
    /// robot taking a bubble to the cells fell every 6 s.)
    fn hold_tick(&mut self, t: usize) {
        let Some(who) = self.troopers.list[t]
            .brain
            .as_deref()
            .and_then(|b| b.holding)
        else {
            return;
        };
        let held = self
            .bubble_of(who)
            .is_some_and(|i| self.bubbles.list[i].fading.is_none());
        if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
            if !held {
                b.holding = None;
            }
            if b.strike.is_some_and(|s| s.aim == Aim::Reach) {
                b.strike = None;
            }
        }
    }

    /// Robot `t` taking `who` (in its bubble) to cell `cell` (D-194): beside its doorway, its door
    /// opened, the bubble floated in and set down, the door shut on them; latched with them inside,
    /// jailed and let go (`bubble_cell`).
    fn escort(&mut self, t: usize, who: u32, cell: usize, at: u64, base: &city::base::Base) {
        let tick = self.tick;
        let Some(c) = base.cells.get(cell) else {
            return;
        };
        let pelvis = self.body_at(self.troopers.list[t].body.parts[h::PELVIS]);
        let holding = self.troopers.list[t]
            .brain
            .as_deref()
            .and_then(|b| b.holding);
        if holding != Some(who) {
            // (let go on the way: after them again)
            if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                b.task = if self.base.jailed.contains_key(&who) {
                    Task::Back
                } else {
                    Task::Chase { who }
                };
            }
            return;
        }
        if at == 0 {
            // (it stands to the side of the doorway, clear of the bubble brought before it)
            let side = c.front + c.door.along * BESIDE;
            if pelvis.with_y(0.0).distance(side.with_y(0.0)) > 0.9 {
                self.walk_to(t, side, 0.3);
                return;
            }
            // there: face the doorway, open the door
            let tr = &mut self.troopers.list[t];
            tr.route.clear();
            tr.next = 0;
            let door_mid = c.door.hinge + c.door.along * (c.door.wide / 2.0);
            let to = (door_mid - side).with_y(0.0);
            tr.cmd.heading = to.x.atan2(to.z);
            if let Some(b) = tr.brain.as_deref_mut() {
                b.task = Task::Escort {
                    who,
                    cell,
                    at: tick,
                };
            }
            self.set_base_door(cell, true);
            return;
        }
        if self.bubble_cell(t, who, cell, at, base) {
            if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                b.task = Task::Back;
            }
        }
    }

    /// Player `k` shut in cell `cell`: jailed, no longer wanted; their guns taken, their wand laid on
    /// the table before the first cell (the owner: "guns are taken; the wand is taken but left on a
    /// table within reach of the cell, so you can get it back").
    pub(crate) fn jail(&mut self, k: usize, cell: usize, base: &city::base::Base) {
        let id = self.players[k].id;
        let tick = self.tick;
        self.base.jailed.insert(id, cell);
        self.base.wanted.remove(&id);
        let p = &mut self.players[k];
        let guns = p.gun.take().is_some() as u32 + p.arms.slung.take().is_some() as u32;
        p.arms.pump_at = 0;
        p.arms.loading = false;
        let had_wand = p.has_wand && !p.sword_away;
        let feet = self.base_player_at(k).unwrap_or(base.table);
        let news = self.gun_news(k);
        self.event("gun", feet, news);
        if had_wand {
            self.lose_wand(k);
            self.lay_wand(
                base.table + Vec3::Y * 0.05,
                Quat::from_rotation_y(0.3),
                Vec3::ZERO,
                Vec3::ZERO,
                Some(id),
                "jail",
                None,
            );
        }
        self.base.note(
            tick,
            id,
            format!(
                "jailed in cell {cell}: {guns} gun(s) taken{}",
                if had_wand {
                    ", the wand on the table"
                } else {
                    ""
                }
            ),
        );
        // (the robots that were after them go back to their work)
        for tr in self.troopers.list.iter_mut() {
            if let Some(b) = tr.brain.as_deref_mut()
                && matches!(b.task, Task::Chase { who } if who == id)
            {
                b.task = Task::Back;
            }
        }
    }

    /// After the step: each base robot's blow (what its fist met: a zombie's part jolted, a player's
    /// head or chest), its fist kept for the next.
    pub(crate) fn base_after(&mut self) {
        if !self.base.made {
            return;
        }
        let tick = self.tick;
        for t in 0..self.troopers.list.len() {
            let Some(b) = self.troopers.list[t].brain.as_deref() else {
                continue;
            };
            let (_, swinging) = b.striking(tick);
            let strike = b.strike;
            let was = b.fist_was;
            let fist = self.robot_fist(t);
            if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                b.fist_was = fist;
            }
            let (Some(st), Some(fist), Some(was)) = (strike, fist, was) else {
                continue;
            };
            if !swinging || st.landed {
                continue;
            }
            let speed = fist.distance(was) / DT;
            let speed_was = self.troopers.list[t]
                .brain
                .as_deref()
                .map_or(0.0, |b| b.fist_speed);
            if let Some(b) = self.troopers.list[t].brain.as_deref_mut() {
                b.fist_speed = speed;
            }
            // (what its forearm gave up this tick, N·s: its own mass times the speed its fist lost)
            let forearm = {
                let spec = &self.troopers.list[t].body.spec;
                spec.mass * spec.parts[arm(st.left).1].mass_fraction
            };
            let gave = forearm * (speed_was - speed).max(0.0);
            if let Some(b) = self.troopers.list[t].brain.as_deref_mut()
                && let Some(s) = b.strike.as_mut()
            {
                s.fastest = s.fastest.max(speed);
            }
            // a zombie's parts near the forearm jolted past the rule's: off
            let elbow = self.troopers.list[t]
                .body
                .parts
                .get(arm(st.left).1)
                .map(|&b| self.body_at(b))
                .map_or(fist, |mid| mid * 2.0 - fist);
            let near_arm = |p: Vec3| -> f32 {
                let ab = fist - elbow;
                let k = ((p - elbow).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                p.distance(elbow + ab * k)
            };
            let mut took = None;
            let trace = std::env::var_os("BASE_TRACE").is_some();
            for z in 0..self.zombies.len() {
                let zb = &self.zombies[z];
                if zb.gibbed || zb.last.len() != zb.body.parts.len() {
                    continue;
                }
                for i in 0..zb.body.parts.len() {
                    if zb.body.spec.parts[i].cut {
                        continue;
                    }
                    let Some((at, _)) = pose(&self.world, zb.body.parts[i]) else {
                        continue;
                    };
                    if trace && i == h::HEAD {
                        let now = self
                            .world
                            .body(zb.body.parts[i])
                            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
                        let j = (now - zb.last[i] - Vec3::new(0.0, -9.81 * DT, 0.0)).length();
                        println!(
                            "BASE TRACE tick {tick}: fist {speed:.1} m/s at {:.2},{:.2},{:.2}, elbow {:.2},{:.2},{:.2}; head {:.2},{:.2},{:.2}, {:.2} m off the forearm, jolt {j:.1}",
                            fist.x,
                            fist.y,
                            fist.z,
                            elbow.x,
                            elbow.y,
                            elbow.z,
                            at.x,
                            at.y,
                            at.z,
                            near_arm(at)
                        );
                    }
                    let off = near_arm(at);
                    if off > MET {
                        continue;
                    }
                    if (i == h::HEAD || gore::limb(i))
                        && took.is_none_or(|(_, i0, o, _): (usize, usize, f32, Vec3)| {
                            (i == h::HEAD && i0 != h::HEAD) || off < o
                        })
                    {
                        took = Some((z, i, off, at));
                    }
                }
            }
            // (met: the fist stopped against it this tick)
            let met = took.filter(|_| gave >= BLOW_MEETS);
            if let Some(b) = self.troopers.list[t].brain.as_deref_mut()
                && let Some(s) = b.strike.as_mut()
                && met.is_some()
            {
                s.jolt = s.jolt.max(gave);
            }
            // the head off at a shotgun pellet's push or more (D-88: any round takes it, the
            // pellet the least of them); a limb as rounds wear it (`wears_off`)
            let off = met.filter(|&(z, part, _, _)| {
                let b = self.zombies[z].body.parts[part];
                if part == h::HEAD {
                    gave >= HEAD_TAKES
                } else {
                    self.wears_off(b, part, gave)
                }
            });
            if let Some((z, part, _, at)) = met
                && off.is_none()
            {
                // (short of it: a knock along the swing, what physics did already)
                let _ = (z, part, at);
                self.base.zombie_short += 1;
                if let Some(b) = self.troopers.list[t].brain.as_deref_mut()
                    && let Some(s) = b.strike.as_mut()
                {
                    s.landed = true;
                }
                println!(
                    "play: a robot's blow met a zombie's {} ({gave:.0} N·s, its fist at {speed_was:.1} m/s)",
                    h::PARTS[part].name
                );
                continue;
            }
            if let Some((z, part, _, at)) = off {
                let along = (fist - was).normalize_or_zero();
                println!(
                    "play: a robot's blow took a zombie's {} off ({gave:.0} N·s, its fist at {speed_was:.1} m/s)",
                    h::PARTS[part].name
                );
                let e = self.cut_news(&self.zombies[z].body, part, at, along, None);
                self.event("cut", at, e);
                let was_alive = self.zombie_alive(z);
                if let Err(e) = self.cut_zombie(z, part) {
                    eprintln!("play: a robot's blow: {e}");
                }
                self.tally_zombie(z, was_alive, "zombies_other", None);
                self.base.zombie_parts += 1;
                if part == h::HEAD {
                    self.base.zombie_heads += 1;
                }
                if let Some(b) = self.troopers.list[t].brain.as_deref_mut()
                    && let Some(s) = b.strike.as_mut()
                {
                    s.landed = true;
                }
                continue;
            }
            // a robot or a dog met (D-212): a hacked one, or one a hacked robot is sent at
            if let Aim::Unit(u) = st.aim {
                if self.unit_blow(t, u, was, fist, speed) {
                    if let Some(b) = self.troopers.list[t].brain.as_deref_mut()
                        && let Some(s) = b.strike.as_mut()
                    {
                        s.landed = true;
                    }
                }
                continue;
            }
            // a player's body met by the fist's sweep, fast enough: whoever it is aimed at, and
            // whoever stands in the way of a blow at a zombie (the owner, 2026-11-17: players
            // "neutral, not targeted, but not really care if they accidentally kill then either")
            let in_reach: Vec<u32> = match st.aim {
                Aim::Player(id) => vec![id],
                Aim::Zombie => self
                    .players
                    .iter()
                    .filter(|p| p.mode == Mode::Walk)
                    .map(|p| p.id)
                    .collect(),
                Aim::Reach | Aim::Unit(_) => Vec::new(),
            };
            for id in in_reach {
                if speed >= BLOW_KILLS
                    && let Some(j) = self.player_index(id)
                    && self.struck_able(j)
                {
                    let body = self.body_of(j, None);
                    if let Some((_, at, zone)) = wounds::segment_worst(&body, was, fist) {
                        let along = (fist - was).normalize_or_zero();
                        println!(
                            "play: a robot's blow met player {id} in the {} at {speed:.1} m/s",
                            zone.word()
                        );
                        self.base.blows += 1;
                        let died = self.wound(
                            j,
                            zone,
                            at,
                            along * 2.0,
                            None,
                            Cause::Other,
                            wounds::Hit::Round,
                        );
                        if died {
                            self.base.kills += 1;
                            self.base.note(tick, id, "killed by a robot's blow");
                        }
                        if st.aim == Aim::Zombie {
                            self.base.collateral += 1;
                            self.base
                                .note(tick, id, "met by a robot's blow at a zombie");
                        }
                        if let Some(b) = self.troopers.list[t].brain.as_deref_mut()
                            && let Some(s) = b.strike.as_mut()
                        {
                            s.landed = true;
                        }
                        break;
                    }
                }
            }
        }
        // a robot's weight on a zombie's head or trunk
        self.robots_tread();
        // the eyes: red on those after someone to kill
        for t in 0..self.troopers.list.len() {
            let Some(b) = self.troopers.list[t].brain.as_deref() else {
                continue;
            };
            let mood = if matches!(b.task, Task::Terminate { .. } | Task::Purge { .. }) {
                Mood::Berserk
            } else {
                Mood::Calm
            };
            // (how far off whoever it is after is, flat, m, if they are slower than `RUN_SLOW`)
            let off = match b.task {
                Task::Terminate { who } => self.player_index(who).and_then(|k| {
                    let p = self.base_player_at(k)?;
                    let me = self.body_at(self.troopers.list[t].body.parts[h::PELVIS]);
                    (self.players[k].vel.with_y(0.0).length() < RUN_SLOW)
                        .then(|| (p - me).with_y(0.0).length())
                }),
                // (after a hacked unit, D-212: as after someone standing still, by its speed)
                Task::Purge { unit } => self.unit_aim(unit).and_then(|(p, _, v)| {
                    let me = self.body_at(self.troopers.list[t].body.parts[h::PELVIS]);
                    (v.with_y(0.0).length() < RUN_SLOW).then(|| (p - me).with_y(0.0).length())
                }),
                _ => None,
            };
            if self.troopers.list[t].mood != mood {
                self.set_trooper_mood(t, mood);
            }
            // (after someone to kill it runs, D-197's addition (robotrun); `PLAY_ROBOT_RUN=0` its
            // fastest walk that holds, as D-189's addition had it, for a measure)
            // (it runs to close in and walks the last few metres to one standing still or nearly,
            // to strike: arriving at a run it was going too fast to stop and swing, and one robot
            // 4 m from a player standing still killed them 30.8 s on against 6.0 walking;
            // `RUN_NEAR`, `RUN_FAR`, `RUN_SLOW`; after one getting away it keeps running)
            let hunting = mood == Mood::Berserk && !self.base.no_run;
            let was = self.troopers.list[t].running;
            let far = off.is_none_or(|d| d > if was { RUN_NEAR } else { RUN_FAR });
            let run = hunting && robots_run() && far;
            let tr = &mut self.troopers.list[t];
            tr.running = run;
            tr.pace = if run {
                Some(run_pace())
            } else {
                hunting.then_some(terminate_pace())
            };
        }
    }
}

impl Game {
    /// For pictures (D-189), `PLAY_BASE_DEMO=zombie|caught|breakout|doom`, `PLAY_BASE_AT=secs` after
    /// the first player joins (6 unless given): a zombie let in at the main gate, coming for the
    /// first player (who stands inside, `PLAY_START`); the first player provoking the robots; the
    /// first player jailed in the first cell, the wand on the table; the first player targeted for
    /// termination. The zombies find players by telepathy for it (D-179's switch).
    pub(crate) fn base_demo(&mut self) {
        let Ok(what) = std::env::var("PLAY_BASE_DEMO") else {
            return;
        };
        // (`PLAY_BASE_WHO=2`: the clock starts once a second page, the camera's, has joined)
        let need: usize = std::env::var("PLAY_BASE_WHO")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1);
        if !self.base.made || self.players.len() < need.max(1) || self.base.demo_done {
            return;
        }
        let secs: f32 = std::env::var("PLAY_BASE_AT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(6.0);
        let joined = *self.base.demo_join.get_or_insert(self.tick);
        if ((self.tick - joined) as f32 * DT) < secs {
            return;
        }
        self.base.demo_done = true;
        self.smart_tune.telepathy = true;
        let id = self.players[0].id;
        let Some(b) = self.city.base.clone() else {
            return;
        };
        match what.as_str() {
            "zombie" => {
                // (in line with the gate's west guard, coming in through the gate for the player
                // behind it)
                let post = b.posts[0].0;
                let at = Vec3::new(post.x, 0.0, b.gates[0].0.z + b.gates[0].1.z * 7.0);
                let feet = Vec3::new(at.x, self.floor_at(at.x, at.z, 2.0), at.z);
                match self.spawn_zombie_of(0, feet, 0.0) {
                    Ok(()) => println!("play: the base's demo: a zombie at the gate"),
                    Err(e) => eprintln!("play: the base's demo: {e}"),
                }
            }
            "caught" => {
                if let Some(at) = self.base_player_at(0) {
                    self.provoke(id, "the base's demo", at);
                }
            }
            "breakout" => {
                // (at its bars by the table, between two bars, so the wand can be reached)
                let c = &b.cells[0];
                let mid = Vec3::new(c.inside[2] - 0.42, 0.0, b.table.z - 0.04);
                if let Some(cid) = self.players[0].character
                    && let Ok(mut ch) = self.world.character_mut(cid)
                {
                    let _ = ch.set_position(v3(mid + Vec3::Y * 0.05));
                }
                self.players[0].vel = Vec3::ZERO;
                self.set_base_door(0, false);
                if let Some(d) = self.base.doors.get_mut(0) {
                    d.latched = true;
                    d.open = false;
                }
                self.jail(0, 0, &b);
            }
            "doom" => self.doom(id, "the base's demo"),
            // (robotrun: a base robot made `PLAY_RUN_FROM=dx,dz` m from the first player (0,22 unless
            // given), facing them, guarding there; the player targeted `PLAY_RUN_AFTER` s on (4
            // unless given, no more than `PLAY_BASE_AT`): it runs at them)
            "run" => {
                let num = |k: &str, d: f32| -> f32 {
                    std::env::var(k)
                        .ok()
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(d)
                };
                if self.base.demo_stage == 0 {
                    let me = self.base_player_at(0).unwrap_or(Vec3::ZERO);
                    let off: Vec<f32> = std::env::var("PLAY_RUN_FROM")
                        .unwrap_or_default()
                        .split(',')
                        .filter_map(|x| x.trim().parse().ok())
                        .collect();
                    let off = match off[..] {
                        [dx, dz] => Vec3::new(dx, 0.0, dz),
                        _ => Vec3::Z * 22.0,
                    };
                    let at = me + off;
                    let at = at.with_y(self.floor_at(at.x, at.z, me.y + 3.0));
                    let yaw = (-off.x).atan2(-off.z);
                    match self.spawn_trooper_with(
                        at,
                        yaw,
                        Style::MARCH,
                        crate::trooper::Kind::Trooper,
                        ARMS,
                    ) {
                        Ok(t) => {
                            self.troopers.list[t].brain =
                                Some(Box::new(Brain::new(Duty::Guard { at, facing: yaw })));
                            println!(
                                "play: the base's demo: a robot at {:.1}, {:.1}, {:.1} to run at the player",
                                at.x, at.y, at.z
                            );
                        }
                        Err(e) => eprintln!("play: the base's demo: {e}"),
                    }
                    self.base.demo_stage = 1;
                    self.base.demo_done = false;
                    let wait = (secs - num("PLAY_RUN_AFTER", 4.0)).max(0.0);
                    self.base.demo_join = Some(self.tick.saturating_sub((wait / DT) as u64));
                } else {
                    self.doom(id, "the base's demo");
                }
            }
            // (a zap up onto a ledge, the factory's loading dock 1.2 m high: first the base robot
            // nearest the first player brought to the yard before the dock, out of the picture;
            // 5 s on, zapped as a stuck one would be toward the dock's top, the puddle fading out and
            // in)
            "zapledge" => {
                let me = self.base_player_at(0).unwrap_or(Vec3::ZERO);
                let near = (0..self.troopers.list.len())
                    .filter(|&t| self.troopers.list[t].brain.is_some())
                    .min_by(|&a, &b| {
                        let pa = self.body_at(self.troopers.list[a].body.parts[h::PELVIS]);
                        let pb = self.body_at(self.troopers.list[b].body.parts[h::PELVIS]);
                        pa.distance(me).total_cmp(&pb.distance(me))
                    });
                if let Some(t) = near {
                    if self.base.demo_stage == 0 {
                        let below = Vec3::new(80.0, 0.0, 184.0);
                        let below = below.with_y(self.floor_at(below.x, below.z, 1.0));
                        if let Some(br) = self.troopers.list[t].brain.as_deref_mut() {
                            br.duty = Duty::Guard {
                                at: below,
                                facing: 0.0,
                            };
                        }
                        self.zap_trooper(
                            t,
                            below,
                            below + Vec3::Z * 5.0,
                            "the base's demo, out of the picture",
                        );
                        self.base.demo_stage = 1;
                        self.base.demo_done = false;
                        self.base.demo_join = Some(self.tick - ((secs - 5.0).max(0.0) / DT) as u64);
                    } else {
                        let at = self.body_at(self.troopers.list[t].body.parts[h::PELVIS]);
                        let toward = Vec3::new(80.0, 1.2, 195.0);
                        if let Some(spot) = self.zap_place(t, at, toward, false) {
                            if let Some(br) = self.troopers.list[t].brain.as_deref_mut() {
                                br.duty = Duty::Guard {
                                    at: spot,
                                    facing: 0.0,
                                };
                            }
                            self.zap_trooper(t, spot, toward, "the base's demo");
                        }
                    }
                }
            }
            // (a zap across a wall: the base robot nearest the first player brought to the street
            // outside the north yard's south wall, out of the picture; 5 s on, zapped straight to
            // the yard just inside it, 6 m, the puddle fading out on the street and in in the yard.
            // Made so for the picture: in play a place must be in sight from its chest, so a wall
            // crossed is under about 1.2 m)
            "zapwall" => {
                let me = self.base_player_at(0).unwrap_or(Vec3::ZERO);
                let near = (0..self.troopers.list.len())
                    .filter(|&t| self.troopers.list[t].brain.is_some())
                    .min_by(|&a, &b| {
                        let pa = self.body_at(self.troopers.list[a].body.parts[h::PELVIS]);
                        let pb = self.body_at(self.troopers.list[b].body.parts[h::PELVIS]);
                        pa.distance(me).total_cmp(&pb.distance(me))
                    });
                let wall = crate::city::base::YARD[1];
                let ground = |g: &Self, x: f32, z: f32| Vec3::new(x, g.floor_at(x, z, 1.0), z);
                if let Some(t) = near {
                    if self.base.demo_stage == 0 {
                        let out = ground(self, 90.0, wall - 3.5);
                        if let Some(br) = self.troopers.list[t].brain.as_deref_mut() {
                            br.duty = Duty::Guard {
                                at: out,
                                facing: 0.0,
                            };
                        }
                        self.zap_trooper(
                            t,
                            out,
                            out + Vec3::Z * 5.0,
                            "the base's demo, out of the picture",
                        );
                        self.base.demo_stage = 1;
                        self.base.demo_done = false;
                        self.base.demo_join = Some(self.tick - ((secs - 5.0).max(0.0) / DT) as u64);
                    } else {
                        let inside = ground(self, 90.0, wall + 2.5);
                        if let Some(br) = self.troopers.list[t].brain.as_deref_mut() {
                            br.duty = Duty::Guard {
                                at: inside,
                                facing: 0.0,
                            };
                        }
                        self.zap_trooper(t, inside, inside + Vec3::Z * 5.0, "the base's demo");
                    }
                }
            }
            // (the base robot nearest the first player zapped as a stuck one would be, toward a
            // point 30 m past it from the player: as far as it may, up to 15 m; `zapnear`, 5 m, as a
            // close one is seen the whole way)
            "zapfar" | "zapnear" => {
                let me = self.base_player_at(0).unwrap_or(Vec3::ZERO);
                let near = (0..self.troopers.list.len())
                    .filter(|&t| self.troopers.list[t].brain.is_some())
                    .min_by(|&a, &b| {
                        let pa = self.body_at(self.troopers.list[a].body.parts[h::PELVIS]);
                        let pb = self.body_at(self.troopers.list[b].body.parts[h::PELVIS]);
                        pa.distance(me).total_cmp(&pb.distance(me))
                    });
                if let Some(t) = near {
                    let at = self.body_at(self.troopers.list[t].body.parts[h::PELVIS]);
                    let side = Vec3::new(-(at - me).z, 0.0, (at - me).x).normalize_or(Vec3::X);
                    let toward = at + side * if what == "zapfar" { 30.0 } else { 5.0 };
                    if let Some(spot) = self.zap_place(t, at, toward, false) {
                        self.zap_trooper(t, spot, toward, "the base's demo");
                    }
                }
            }
            // (the base robot nearest the first player shoved over at its chest: it lies, then zaps)
            "zap" => {
                let me = self.base_player_at(0).unwrap_or(Vec3::ZERO);
                let near = (0..self.troopers.list.len())
                    .filter(|&t| self.troopers.list[t].brain.is_some())
                    .min_by(|&a, &b| {
                        let pa = self.body_at(self.troopers.list[a].body.parts[h::PELVIS]);
                        let pb = self.body_at(self.troopers.list[b].body.parts[h::PELVIS]);
                        pa.distance(me).total_cmp(&pb.distance(me))
                    });
                if let Some(t) = near {
                    let chest = self.troopers.list[t].body.parts[h::CHEST];
                    let at = self.body_at(chest);
                    let way = (at - me).with_y(0.0).normalize_or(Vec3::Z);
                    self.knock(chest, at, way * 400.0);
                    println!("play: the base's demo: robot {t} shoved over");
                }
            }
            _ => eprintln!(
                "play: PLAY_BASE_DEMO is zombie, caught, breakout, doom, run, zap, zapnear, zapfar, zapwall or zapledge"
            ),
        }
    }
}
