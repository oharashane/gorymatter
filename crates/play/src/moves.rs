//! A spider's physical moves (D-209; the owner, 2026-11-28: "let's add some more spider behavior.
//! if there is debris in its way when hunting, it should move it away with its front legs, grabbing
//! it and flinging to the side. normally spiders and zombies should get along, but if a zombie is in
//! its way, especially when berserk, it should tear a zombie apart alien movie style, stab the zombie
//! with both front legs and rip apart in half, fling halves in opposite directions. actually that
//! would be a cool kill method against players too. there should be a few options for berserk
//! spiders to choose from against zombies and players: normal bite, rip apart, throw the body upward
//! (and let gravity kill them), pick up and body slam on the ground beating them until gibbed, or
//! maybe pick up a nearby car and smash on top of them, throw a car at them, pick up zombies by the
//! leg like a lasso and throw them at other zombies or players. use ripped off doors or car parts and
//! swipe and fling as weapons. sometimes using many of those in a row"; on the rip, "the stabs
//! should be one above the other and rip top and bottom halves from each other"; on lifting, "yes use
//! real forces, but if it can use its grip to remain stationary while picking things up with its
//! strength").
//!
//! Every move is the poise (D-187): its body held by its legs, every foot it stands on gripping
//! what it stands on (D-187's gripping feet, `GRIP` times its weight each: the anchor the owner
//! asked for), and one or both front feet moved along paths in its own frame by their hinges'
//! motors (`poise_raise`). A foot takes hold of what it meets (`Hold`): of a rigid body by a ball
//! joint at the foot, as a gripping foot holds a wall; of a ragdoll's part (a zombie, a body), which
//! takes no joint (gmat's ropes), by impulses at the foot each step that hold the two points
//! together, at most what the joint would carry. Either lets go past `GRIP` times its weight.
//! Nothing is moved but by the legs' motors through those holds, and a thing let go flies on as it
//! was moving.
//!
//! - **Debris** (`Kind::Clear`): hunting, a loose thing in its way (a crate, a barrel, a bin, a
//!   car's part, a body) is taken by the front foot on its side, lifted and flung out to that side.
//!   One that does not rise (too heavy for the leg) is let go and walked into (pushed), and its
//!   way is found round it as before (D-182's backing out).
//! - **Rip** (`Kind::Rip`): its front feet stab one above the other, the chest and the pelvis, take
//!   hold there and pull apart, the top up and the bottom down; the body gives when what the pull
//!   carries between them reaches what D-21's gib jolt (`GIB_DV` in a tick) puts on the top half
//!   (`tear_rating`): a zombie is cut through at its abdomen by D-199's rules (`slice_zombie`: it
//!   writhes and bleeds out), a player's body (killed by the stab, as a bite kills) parts at the
//!   joint between its pelvis and its abdomen. The halves are flung out opposite ways.
//! - **Throw** (`Kind::Throw`): taken at the chest (a player is knocked down by the foot as a punch
//!   knocks you down, a body of their own), swung up and let go; the fall is D-175's.
//! - **Slam** (`Kind::Slam`): lifted and brought down on the ground again and again; each landing
//!   judged by D-21's and D-88's rules with the slammed body as the thing that meets it.
//! - **Lasso** (`Kind::Lasso`): a zombie taken by a leg, swung round and let go at someone.
//! - **Swipe** (`Kind::Swipe`): a loose door or car part taken, swung across the one it is after
//!   and flung at them.
//! - **Car** (`Kind::Smash`, `Kind::Hurl`): a car taken from above by both front feet over its
//!   centre of mass, lifted, carried over the one it is after and brought down or thrown (measured:
//!   `tests::spidermoves`; off, D-209's second addition).
//! - **Car flip** (`Kind::Flip`, D-209's third addition): an empty car someone stands beside, gripped
//!   from below at its near sill between its wheels and rolled over its far wheels onto its side
//!   toward them; coming down on someone's head or shoulders it crushes them (`Game::crushes`, the
//!   world's rule for anything heavy). On in the menu since the owner's "keep and enable the flip
//!   even if it doesn't work all the time" (2026-11-29); `PLAY_SPIDER_CAR_FLIP=0` off.
//! - **Bite** (`Kind::Bite`): its head at them, as before (`spider_bites`).
//!
//! Behind the den's `moves` (`PLAY_SPIDER_MOVES=0` off).

use super::*;
use lab::spider as sp;

/// A foot takes hold within this of a thing's surface (m: the foot's probe is its tibia's radius and
/// this).
pub(crate) const FRONT: [usize; 2] = [0, 4];
/// Seen in its way: within this of its walk's line (m), from `WAY_NEAR` to `WAY_FAR` m ahead of its
/// middle, looked for every `LOOK_EVERY` ticks.
const WAY_WIDE: f32 = 1.1;
const WAY_NEAR: f32 = 0.8;
const WAY_FAR: f32 = 3.2;
const LOOK_EVERY: u64 = 6;
/// What it tries to lift (kg): heavier is not debris, lighter it walks through.
const THING_MOST: f32 = 3000.0;
const THING_LEAST: f32 = 8.0;
/// Where it stands to work: within `STAND_NEAR` m of where the prey stands where its legs reach
/// (`stand_spot`); it walks there at `GO_SPEED` of its top speed, `GO_MOST` s at most.
const STAND_NEAR: f32 = 0.45;
const GO_SPEED: f32 = 0.5;
const GO_MOST: f32 = 6.0;
/// A front foot made ready: up and in over `READY_TIME` s; then struck at the thing over
/// `STRIKE_TIME` s, aimed `THROUGH` m past the point; not holding `STRIKE_WAIT` s after, it tries
/// again, `STRIKES` times.
const READY: Vec3 = Vec3::new(0.55, 0.85, 1.0);
const READY_SECOND: Vec3 = Vec3::new(1.3, 0.85, 0.5);
/// Where the prey stands in its own frame (m, +x the side of the legs it uses): for one front foot
/// (`ONE_AT`), for the first and second feet of one side together (`PAIR_AT`, D-208's quartering
/// stand), for a car's side (`CAR_AT`, both front feet).
const ONE_AT: Vec3 = Vec3::new(0.95, 0.0, 2.05);
const PAIR_AT: Vec3 = Vec3::new(1.65, 0.0, 1.0);
const CAR_AT: Vec3 = Vec3::new(0.0, 0.0, 2.35);
/// For the front pair together, their hips let in (`FRONT_IN`): on its middle line ahead.
const MID_AT: Vec3 = Vec3::new(0.0, 0.0, 1.9);
/// How far the front pair's hips swing in past their travel for a move with both (degrees): a foot
/// on its middle line 1.7 m ahead of its hip needs the hip's swing at 52 degrees in, the travel is
/// 25 (`lab::spider::SQUEEZE_FOLD`). The walk and the climb never ask for it; it is set back when
/// the move ends.
pub(crate) const FRONT_IN: f32 = 55.0;
/// The toss: its front pair's lift and knee damping at this share of the build's while they throw
/// (`TOSS_DAMP`, 1 the build's), measured (`spidermoves_toss`: lower made it less even, not faster).
const TOSS_DAMP: f32 = 1.0;
/// The toss's swing (the owner, 2026-11-28: "make the legs stronger, or use two legs to toss"):
/// from the wind-up (`THROW_LOW`) both front legs are aimed at once at a point `TOSS_UP` degrees
/// over the level of their hips along the throw's line, far past their reach, so their lift and knee
/// motors drive at their most torque toward their stops the whole swing instead of following a path
/// their damping holds back (`TOSS_PATH` 0 the eased path to `THROW_HIGH`, let go at its end); the
/// thing is let go the step its speed up stops growing (the swing's fastest), `TOSS_MOST` s at
/// most. While they throw their torque is at most `TOSS_TORQUE` of the build's, and its body lunges
/// up `TOSS_LUNGE` m on its other legs at `TOSS_LUNGE_SPEED` m/s, reared `TOSS_REAR` degrees.
const TOSS_PATH: f32 = 1.0;
const TOSS_UP: f32 = 80.0;
const TOSS_MOST: f32 = 0.6;
const TOSS_TORQUE: f32 = 1.0;
const TOSS_LUNGE: f32 = 0.4;
const TOSS_LUNGE_SPEED: f32 = 3.0;
const TOSS_REAR: f32 = 15.0;
/// The toss lets go once its speed up has fallen this far from its most (m/s), that most over
/// `TOSS_LEAST` m/s.
const TOSS_PAST: f32 = 0.3;
const TOSS_LEAST: f32 = 2.0;
const TOSS_ONE_LEAST: f32 = 0.25;
/// The car from above: lifted with its body reared `CAR_REAR` m; clear of the ground at
/// `CAR_CLEAR` m risen; smashed down `CAR_SMASH_TIME` s; thrown over `CAR_HURL_TIME` s.
const CAR_REAR: f32 = 0.45;
const CAR_READY: Vec3 = Vec3::new(0.35, 1.25, 1.6);
/// The car's approach: it walks to stand `CAR_GO_AT` m from the car's middle square to its side
/// (the side away from the one it is after, round the car's end if it must), raises its front feet
/// up over the roof drawn in `CAR_DRAW` of the way toward their hips first (a foot raised straight
/// from under the sill lifts the car's side and rolls it away), and only then moves in on its other
/// legs until the car's middle is `CAR_AT` ahead, `CAR_READY_MOST` s at most.
const CAR_GO_AT: f32 = 3.0;
/// Round the car to it no nearer the car's plan than `ROUND_CLEAR` m (its legs reach about 2.4 m out:
/// nearer, they caught the car and turned it as it went round).
const ROUND_CLEAR: f32 = 3.0;
/// Its walk to that stand (round the car if it must) given up after `CAR_GO_MOST` s.
const CAR_GO_MOST: f32 = 15.0;
const CAR_DRAW: f32 = 0.7;
const CAR_READY_MOST: f32 = 4.0;
/// Its feet come down on the car's top straight over its centre of mass, `CAR_SPREAD` m either way
/// along the car, so it hangs level from them.
const CAR_SPREAD: f32 = 0.4;
/// Lifted clear, carried over the one it is after: its body moved on its other legs until the car's
/// middle is within `CARRY_NEAR` m of them across the ground, `CARRY_MOST` s at most.
const CARRY_NEAR: f32 = 0.6;
const CARRY_MOST: f32 = 8.0;
/// A hold on a roof torn off its seam (or lost with the roof gone): the roof let go and the car
/// taken again by its body through the opening, `REGRIPS` times at most.
const REGRIPS: u32 = 2;
/// While it lifts and carries the car its body is pitched nose up `CAR_PITCH` degrees on its other
/// legs (its feet are no more than 1.2 m over its hips: pitched, those 2.3 m ahead of it rise with
/// the turn); the car moves have `CAR_MOVE_MOST` s in all.
const CAR_PITCH: f32 = 0.0;
const CAR_MOVE_MOST: f32 = 30.0;
const CAR_CLEAR: f32 = 0.5;
const CAR_SMASH_TIME: f32 = 0.8;
const CAR_HURL_TIME: f32 = 0.35;
const READY_TIME: f32 = 0.45;
/// Its body moved by its legs at most this long to bring the prey into its feet's reach (s).
const READY_MOST: f32 = 2.5;
const STRIKE_TIME: f32 = 0.35;
const THROUGH: f32 = 0.2;
const STRIKE_WAIT: f32 = 0.4;
const STRIKES: u32 = 3;
/// A thing that rose less than this (m) in `LIFT_TIME` s did not lift: it is let go and pushed for
/// `PUSH_FOR` s, and left alone `LEAVE_FOR` s.
const LIFTED: f32 = 0.15;
const LIFT_TIME: f32 = 1.0;
const PUSH_FOR: f32 = 3.0;
const LEAVE_FOR: f32 = 30.0;
/// The fling: from the lift out to its side over `FLING_TIME` s, let go at the end.
const LIFT_TO: Vec3 = Vec3::new(1.05, 0.45, 2.0);
const FLING_TO: Vec3 = Vec3::new(2.4, 0.6, 0.5);
const FLING_TIME: f32 = 0.3;
/// The rip: the high foot drawn to `RIP_HIGH`, the low to `RIP_LOW` over `RIP_RAMP` s; held
/// `RIP_MOST` s at most a try, `RIP_TRIES` tries; the tear judged on the pull averaged over
/// `TEAR_WINDOW` ticks; the halves flung to `HALF_HIGH` and `HALF_LOW` over `FLING_TIME`.
const RIP_HIGH: Vec3 = Vec3::new(1.5, 1.75, 1.3);
const RIP_LOW: Vec3 = Vec3::new(1.8, -0.95, 0.7);
const RIP_RAMP: f32 = 0.8;
/// While it pulls, its body reared this far up and back away from the prey (m).
const RIP_REAR: f32 = 0.35;
const RIP_BACK: f32 = 0.3;
const RIP_MOST: f32 = 3.0;
const RIP_TRIES: u32 = 2;
const TEAR_WINDOW: usize = 6;
const HALF_HIGH: Vec3 = Vec3::new(1.6, 1.1, 2.3);
const HALF_LOW: Vec3 = Vec3::new(2.0, -0.2, -0.6);
/// The throw: drawn down and in to `THROW_LOW`, then up to `THROW_HIGH` over `THROW_TIME` s, let
/// go at the end.
const THROW_LOW: Vec3 = Vec3::new(0.25, -0.1, 1.6);
const THROW_HIGH: Vec3 = Vec3::new(0.25, 2.2, 1.2);
const THROW_TIME: f32 = 0.25;
/// The slam: up to `SLAM_UP` over `SLAM_RISE` s, down to `SLAM_DOWN` over `SLAM_FALL` s, `SLAMS` at
/// most.
const SLAM_UP: Vec3 = Vec3::new(0.9, 1.9, 1.4);
const SLAM_DOWN: Vec3 = Vec3::new(1.0, -1.0, 2.2);
const SLAM_RISE: f32 = 0.6;
const SLAM_FALL: f32 = 0.18;
const SLAMS: u32 = 8;
/// A slam after a drag (`Act::clear_of`): before the first stroke its body backs out along the way
/// out of the car on its other legs until the body it holds is `SLAM_CLEAR` m past the car's hull
/// (`SLAM_CLEAR_HELD` m past it held, `SLAM_CLEAR_MOST` s at most, `SLAM_BACK_SPEED` m/s); each down stroke's foot is aimed at the
/// one of `SLAM_DOWNS` (its own frame, the holding side's x) that lands furthest from the hull.
const SLAM_CLEAR: f32 = 2.5;
const SLAM_CLEAR_MOST: f32 = 4.0;
const SLAM_CLEAR_HELD: f32 = 2.0;
const SLAM_BACK_SPEED: f32 = 0.6;
/// (and turned on its legs until its facing is square to the way out, along the car, no more than
/// `SLAM_TURN_MOST` rad: its strokes come down ahead of it, so they land along the car, not at it)
const SLAM_TURN_MOST: f32 = 1.2;
const SLAM_DOWNS: [Vec3; 4] = [
    SLAM_DOWN,
    Vec3::new(1.5, -1.0, 1.7),
    Vec3::new(0.5, -1.0, 2.3),
    Vec3::new(1.3, -1.0, 1.2),
];
/// The lasso: lifted to `LASSO_UP`, wound back and thrown along the way to its mark over
/// `LASSO_TIME` s.
const LASSO_UP: Vec3 = Vec3::new(0.9, 1.4, 1.5);
const LASSO_TIME: f32 = 0.3;
/// The car: lifted `CAR_LIFT` m over `CAR_TIME` s, held `CAR_HOLD` s.
const CAR_LIFT: f32 = 1.0;
const CAR_TIME: f32 = 1.5;
const CAR_HOLD: f32 = 1.5;
/// Its feet back down after a move over `DOWN_TIME` s.
const DOWN_TIME: f32 = 0.5;
/// Berserk, a move is chosen at someone within `ENGAGE` m; after a move another follows straight
/// on with a chance of `COMBO_P` (a combo, `COMBO_MOST` moves at most), else none for `GAP` s.
const ENGAGE: f32 = 4.0;
const COMBO_P: f32 = 0.5;
const COMBO_MOST: u32 = 3;
const GAP: f32 = 4.0;
/// A move given up after this long all told (s).
const MOVE_MOST: f32 = 20.0;
/// What the menu weighs each move at (bite, rip, throw, slam, lasso, swipe, car smash, car throw,
/// car flip).
pub(crate) const WEIGHTS: [f32; 9] = [3.0, 3.0, 2.0, 2.0, 2.0, 2.0, 1.0, 1.0, 1.0];
/// The car flipped onto them (`Kind::Flip`, D-209's third addition): it stands square to the car's
/// side away from the one it is after, its middle `FLIP_GAP` m from that side, its front feet low and
/// drawn in (`FLIP_READY`), and strikes them into the near sill `FLIP_SPREAD` of the car's floor's
/// length either way of its centre of mass. Held, each foot is led round the line the far wheels
/// stand on, `FLIP_LEAD` degrees ahead of where the car has rolled, its body lunging `FLIP_LUNGE` m
/// toward it; let go once the car has rolled `FLIP_LET` degrees or after `FLIP_MOST` s, the car's
/// own weight taking it over. Chosen only with them within `FLIP_REACH` m of the car's other side
/// and no further along it than its ends.
const FLIP_GAP: f32 = 1.7;
const FLIP_READY: Vec3 = Vec3::new(0.75, -0.35, 1.25);
const FLIP_SPREAD: f32 = 0.3;
const FLIP_LEAD: f32 = 30.0;
const FLIP_LUNGE: f32 = 0.0;
/// ... reared `FLIP_REAR` m and pitched nose up `FLIP_PITCH` degrees on its other legs as it lifts.
const FLIP_REAR: f32 = 0.3;
const FLIP_PITCH: f32 = 15.0;
const FLIP_LET: f32 = 80.0;
const FLIP_MOST: f32 = 5.0;
/// Its front legs' lift and knee motors at most `FLIP_TORQUE` of their torque for each tonne of the car
/// while it heaves (1: as built).
const FLIP_TORQUE: f32 = 0.4;
/// Let go once its centre of mass is within `FLIP_PAST` m of over the far wheels' line.
const FLIP_PAST: f32 = 0.0;
/// Over, it shoves on `FLIP_SHOVE` s, each foot aimed `FLIP_SHOVE_OUT` m on toward them as well.
const FLIP_SHOVE: f32 = 0.0;
const FLIP_SHOVE_OUT: f32 = 2.0;
/// Rolled past `FLIP_LATE` degrees and not yet over, each foot aimed `FLIP_LATE_OUT` m on toward them
/// as well.
const FLIP_LATE: f32 = 55.0;
const FLIP_LATE_OUT: f32 = 0.0;
const FLIP_REACH: f32 = 1.4;
/// Held, each foot is aimed `FLIP_UP` m straight over where it is and `FLIP_OUT` m on toward the car
/// (0: led round the far wheels' line, `FLIP_LEAD`).
const FLIP_UP: f32 = 3.0;
const FLIP_OUT: f32 = 0.0;
/// The feet strike up under the car's floor `FLIP_IN` m in from its edge.
const FLIP_IN: f32 = 0.2;
/// ... at `FLIP_LOW` m over the floor's underside (just under it: its doors' bottom edges are level
/// with it, and a foot that meets a door first does not hold and shoves the car away), driven in level
/// `FLIP_THROUGH` m past that point (not down into the ground; harder, a hold broke on the blow).
const FLIP_LOW: f32 = -0.05;
const FLIP_THROUGH: f32 = 0.1;
/// Near enough to use (m): a zombie for the lasso, a loose part for a weapon, a car.
const USE_NEAR: f32 = 6.0;

/// An impulse hold closes this share of its gap each step.
const PULL_CLOSE: f32 = 1.0;
/// The gap an impulse hold closes in one step is taken as no more than this (m): a hold taken
/// again on a new body after a cut does not jerk it.
const PULL_GAP_MOST: f32 = 0.5;
const HALF_CLOSE: f32 = 0.2;

/// A move's number, or a test's own (`MOVEK_<NAME>`, tests only).
pub(crate) fn knob(name: &str, d: f32) -> f32 {
    if cfg!(test) {
        std::env::var(format!("MOVEK_{name}"))
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    } else {
        d
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Clear,
    Bite,
    Rip,
    Throw,
    Slam,
    Lasso,
    Swipe,
    Smash,
    Hurl,
    Flip,
}

impl Kind {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Kind::Clear => "clear",
            Kind::Bite => "bite",
            Kind::Rip => "rip",
            Kind::Throw => "throw",
            Kind::Slam => "slam",
            Kind::Lasso => "lasso",
            Kind::Swipe => "swipe",
            Kind::Smash => "car smash",
            Kind::Hurl => "car throw",
            Kind::Flip => "car flip",
        }
    }
}

/// What a move is at: a loose thing, a zombie (its serial), a player (their id), a dead player's
/// body (its pelvis when it was made, then whatever part it holds), a car (its slot).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Prey {
    Thing(BodyId),
    Zombie(u64),
    Player(u32),
    Corpse(BodyId),
    Car(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Phase {
    Go,
    Ready,
    Strike,
    Work,
    Push,
    Down,
}

/// How a foot holds: a ball joint (a rigid body), or impulses (a ragdoll's part) between the foot's
/// point on its tibia and `at` on the thing (its frame).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Link {
    Joint(ConstraintId<oxijolt::PointConstraint>),
    Pull(Vec3),
}

/// A foot holding something: the leg, the thing's body, which part of a ragdoll (to take hold again
/// on the same part after a cut makes new bodies), the link, what it carried last step (N) and the
/// way it pulled the thing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hold {
    pub(crate) leg: usize,
    pub(crate) body: BodyId,
    pub(crate) part: Option<usize>,
    pub(crate) link: Link,
    pub(crate) force: f32,
    pub(crate) way: Vec3,
    /// The share of its gap an impulse hold closes a step (`PULL_CLOSE`; a torn half's `HALF_CLOSE`,
    /// so a light half follows the foot without being jerked past it).
    pub(crate) close: f32,
}

/// What a move came to, for a measure and the log.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Done {
    pub(crate) kind: Kind,
    pub(crate) secs: f32,
    /// Took hold, did it (lifted and flung, torn, thrown, slammed to pieces, killed), how hard the
    /// holds pulled at most (N), the most the pull between the rip's feet carried averaged (N) and
    /// what tears it (N), how fast the thing left the foot (m/s), how high it rose (m), slams.
    pub(crate) held: bool,
    pub(crate) did: bool,
    pub(crate) force: f32,
    pub(crate) tension: f32,
    pub(crate) rating: f32,
    pub(crate) out: f32,
    pub(crate) rose: f32,
    pub(crate) slams: u32,
    pub(crate) pushed: bool,
    /// How fast it was going up as it left the foot (m/s).
    pub(crate) up: f32,
    /// The car: times taken again after its roof tore away, and how near its middle came over the
    /// one it was after across the ground (m) before it came down or was thrown.
    pub(crate) regrips: u32,
    pub(crate) over: f32,
    /// The car flipped: how far it had rolled when let go (degrees, toward the one it is after).
    pub(crate) roll: f32,
}

impl Done {
    pub(crate) fn new(kind: Kind) -> Done {
        Done {
            kind,
            secs: 0.0,
            held: false,
            did: false,
            force: 0.0,
            tension: 0.0,
            rating: 0.0,
            out: 0.0,
            rose: 0.0,
            slams: 0,
            pushed: false,
            up: 0.0,
            regrips: 0,
            over: f32::INFINITY,
            roll: 0.0,
        }
    }
}

/// A move under way.
#[derive(Clone, Debug)]
pub(crate) struct Act {
    pub(crate) kind: Kind,
    pub(crate) prey: Prey,
    /// The one it is after (for a lasso or a weapon: who it throws or swings at).
    pub(crate) mark: Option<Prey>,
    pub(crate) phase: Phase,
    pub(crate) since: u64,
    pub(crate) began: u64,
    /// The legs it uses (the first strikes high, the second low), and which part each goes for.
    pub(crate) legs: Vec<usize>,
    pub(crate) parts: Vec<Option<usize>>,
    pub(crate) holds: Vec<Hold>,
    pub(crate) strikes: u32,
    pub(crate) step: u32,
    pub(crate) from_y: f32,
    pub(crate) pulls: VecDeque<f32>,
    pub(crate) last_v: Vec<Vec3>,
    /// Where each strike began (its foot in its own frame), and where a foot that took hold is held
    /// while the other strikes.
    pub(crate) from: Vec<Vec3>,
    pub(crate) keep: Vec<Option<Vec3>>,
    /// A phase or step just begun (its paths not yet given), and a hold lost since last looked.
    pub(crate) fresh: bool,
    pub(crate) lost: bool,
    pub(crate) note: Done,
    pub(crate) combo: u32,
    /// The car flipped: the way it rolls (level, from the spider across the car) and the line it
    /// rolls over (the far wheels' feet, in the car's frame).
    pub(crate) car_way: Vec3,
    pub(crate) pivot: Vec3,
    /// A slam after a drag (D-208's sixth addition, its owner's word 2026-11-29): the car they were
    /// dragged out of and the way out of it (level), so its body backs clear and every stroke comes
    /// down away from the car (`slam_clear`).
    pub(crate) clear_of: Option<(usize, Vec3)>,
    /// (and whether it has backed clear yet)
    pub(crate) cleared: bool,
}

/// What a spider keeps of its moves: the one under way, what each came to, when it may choose
/// again, things it left alone (body, until), when it last looked.
#[derive(Default)]
pub(crate) struct Moves {
    pub(crate) act: Option<Act>,
    pub(crate) done: Vec<Done>,
    pub(crate) after: u64,
    pub(crate) left: Vec<(BodyId, u64)>,
    pub(crate) looked: u64,
    pub(crate) combo: u32,
    /// A test's or a scene's move instead of the menu's roll.
    pub(crate) only: Option<Kind>,
}

/// Smooth 0 to 1.
fn ease(s: f32) -> f32 {
    let s = s.clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

impl Game {
    /// Whether spider `i`'s moves are on (the den's `moves`).
    pub(crate) fn moves_on(&self) -> bool {
        self.den.tune.moves
    }

    /// A number from 0 to 1 for spider `i` this tick (the same every run).
    pub(crate) fn move_roll(&self, i: usize, salt: u32) -> f32 {
        let mut s = (self.tick as u32)
            .wrapping_mul(0x9e37_79b9)
            .wrapping_add(self.spiders[i].serial.wrapping_mul(0x85eb_ca6b))
            .wrapping_add(salt.wrapping_mul(0xc2b2_ae35))
            | 1;
        for _ in 0..3 {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
        }
        (s % 10_000) as f32 / 10_000.0
    }

    /// A zombie's index by its serial, alive or not, while it is in the world.
    pub(crate) fn zombie_by_serial(&self, serial: u64) -> Option<usize> {
        self.zombies.iter().position(|z| z.serial == serial)
    }

    /// A player's index by their id.
    fn move_player(&self, id: u32) -> Option<usize> {
        self.players.iter().position(|p| p.id == id)
    }

    /// The ragdoll a prey is now (a zombie's body or a dead player's), if it is one.
    fn prey_body(&self, prey: Prey) -> Option<&h::Body> {
        match prey {
            Prey::Zombie(s) => self.zombie_by_serial(s).map(|z| &self.zombies[z].body),
            Prey::Corpse(b) => self.corpses.iter().find(|c| c.parts.contains(&b)),
            _ => None,
        }
    }

    /// Where a prey is now (its middle) and its mass (kg).
    pub(crate) fn prey_at(&self, prey: Prey) -> Option<(Vec3, f32)> {
        match prey {
            Prey::Thing(b) => {
                let body = self.world.body(b).ok()?;
                Some((Vec3::from(body.position()), body.mass().unwrap_or(0.0)))
            }
            Prey::Zombie(_) | Prey::Corpse(_) => {
                let body = self.prey_body(prey)?;
                let s = State::read(&self.world, body);
                let m: f32 = body
                    .parts
                    .iter()
                    .filter_map(|&p| self.world.body(p).ok().and_then(|b| b.mass()))
                    .sum();
                Some((s.pos[h::PELVIS], m))
            }
            Prey::Player(id) => {
                let k = self.move_player(id)?;
                match self.players[k].mode {
                    Mode::Thrown { body, .. } => {
                        pose(&self.world, body).map(|p| (p.0, DRIVER_MASS))
                    }
                    Mode::Walk => self.players[k]
                        .character
                        .and_then(|c| self.world.character(c).ok())
                        .map(|c| (Vec3::from(c.position()) + Vec3::Y * 0.9, DRIVER_MASS)),
                    _ => None,
                }
            }
            Prey::Car(slot) => {
                let v = self.vehs.get(slot)?;
                let b = self.world.body(v.built.chassis).ok()?;
                let m = b.mass().unwrap_or(0.0)
                    + v.built
                        .panels
                        .iter()
                        .filter(|p| p.weld.is_some())
                        .filter_map(|p| self.world.body(p.body).ok().and_then(|b| b.mass()))
                        .sum::<f32>();
                Some((Vec3::from(b.position()), m))
            }
        }
    }

    /// The point a foot goes for on a prey: a ragdoll's `part`'s middle (or a thing's middle, a
    /// player's chest), and the body it is.
    fn prey_point(&self, prey: Prey, part: Option<usize>) -> Option<(Vec3, Option<BodyId>)> {
        match prey {
            Prey::Zombie(_) | Prey::Corpse(_) => {
                let body = self.prey_body(prey)?;
                let p = part.unwrap_or(h::CHEST);
                let b = *body.parts.get(p)?;
                pose(&self.world, b).map(|(c, _)| (c, Some(b)))
            }
            Prey::Player(id) => {
                let k = self.move_player(id)?;
                match self.players[k].mode {
                    Mode::Thrown { body, .. } => pose(&self.world, body).map(|p| (p.0, Some(body))),
                    Mode::Walk => {
                        let c = self.world.character(self.players[k].character?).ok()?;
                        let feet = Vec3::from(c.position());
                        let y = match part {
                            Some(h::PELVIS) => 0.95,
                            _ => 1.35,
                        };
                        Some((feet + Vec3::Y * y, None))
                    }
                    _ => None,
                }
            }
            Prey::Thing(b) => pose(&self.world, b).map(|p| (p.0, Some(b))),
            Prey::Car(slot) => {
                let v = self.vehs.get(slot)?;
                pose(&self.world, v.built.chassis).map(|p| (p.0, Some(v.built.chassis)))
            }
        }
    }

    /// Spider `i`'s foot `leg` touching one of `bodies` now: which, and where the foot is.
    pub(crate) fn foot_on(
        &self,
        i: usize,
        leg: usize,
        bodies: &[BodyId],
    ) -> Option<(BodyId, Vec3)> {
        self.foot_touches(i, leg)
            .into_iter()
            .find(|(b, _)| bodies.contains(b))
    }

    /// What a hold on ragdoll part `body` moves with it (each body and its mass): the part and what
    /// hangs from it, on its side of the body: the chest with the head and the arms, the abdomen with
    /// all that, the pelvis with the legs, a limb's part with the rest of the limb.
    fn ragdoll_set(&self, body: BodyId) -> Vec<(BodyId, f32)> {
        let mass = |b: BodyId| {
            self.world
                .body(b)
                .ok()
                .and_then(|x| x.mass())
                .unwrap_or(0.0)
        };
        let found = self
            .zombies
            .iter()
            .map(|z| &z.body)
            .chain(self.corpses.iter())
            .chain(self.pieces.iter())
            .find_map(|r| r.parts.iter().position(|&p| p == body).map(|i| (r, i)));
        let Some((r, part)) = found else {
            return vec![(body, mass(body))];
        };
        let under = |mut i: usize, top: usize| loop {
            if i == top {
                return true;
            }
            match h::PARTS[i].parent {
                Some(p) => i = p as usize,
                None => return false,
            }
        };
        let legs = [h::THIGH_L, h::THIGH_R];
        (0..r.parts.len().min(h::PART_COUNT))
            .filter(|&i| !r.spec.parts[i].cut)
            .filter(|&i| {
                if part == h::PELVIS {
                    i == h::PELVIS || legs.iter().any(|&l| under(i, l))
                } else {
                    under(i, part)
                }
            })
            .map(|i| (r.parts[i], mass(r.parts[i])))
            .collect()
    }

    /// Spider `i`'s foot `leg` takes hold of `body` where the foot is: a ball joint on a rigid body,
    /// impulses on a ragdoll's part (`part`).
    pub(crate) fn take_hold(
        &mut self,
        i: usize,
        leg: usize,
        body: BodyId,
        part: Option<usize>,
    ) -> Option<Hold> {
        let s = &self.spiders[i];
        let tibia = s.spider.segments[leg * 3 + 2];
        let foot = s.spider.feet(&self.world)[leg];
        let link = if self.world.ragdoll_of_body(body).is_some() {
            let (p, q) = pose(&self.world, body)?;
            Link::Pull(q.inverse() * (foot - p))
        } else {
            let j = self
                .world
                .create_constraint(
                    tibia,
                    body,
                    &oxijolt::PointConstraintSettings::new(RVec3::new(foot.x, foot.y, foot.z)),
                )
                .ok()?;
            Link::Joint(j)
        };
        if let Ok(mut b) = self.world.body_mut(body) {
            b.activate();
        }
        Some(Hold {
            leg,
            body,
            part,
            link,
            force: 0.0,
            way: Vec3::ZERO,
            close: knob("PULL_CLOSE", PULL_CLOSE),
        })
    }

    /// A hold's point taken again where spider `i`'s foot is now on its body (after a cut gave it a
    /// new body: no jump in what it holds).
    fn reanchor(&self, i: usize, h: &mut Hold) {
        if let Link::Pull(_) = h.link
            && let Some((p, q)) = pose(&self.world, h.body)
        {
            let foot = self.spiders[i].spider.feet(&self.world)[h.leg];
            h.link = Link::Pull(q.inverse() * (foot - p));
        }
    }

    /// A hold let go.
    pub(crate) fn hold_let_go(&mut self, h: &Hold) {
        if let Link::Joint(j) = h.link {
            let _ = self.world.remove_constraint(j);
        }
    }

    /// Spider `i`'s holds this step (before the world steps): an impulse link pulls its two points
    /// together (the speed at which they part taken out and a fifth of the gap, at most `GRIP` times
    /// the spider's weight for a step); a joint's force read. A hold whose thing is gone, or that
    /// carried more than it holds, lets go. Whether every hold is still on.
    pub(crate) fn holds_tick(&mut self, i: usize, holds: &mut Vec<Hold>) -> bool {
        let s = &self.spiders[i];
        let most = crate::spider::grip_now() * s.spider.build.mass() * 9.81;
        let feet = s.spider.feet_motion(&self.world);
        let tibias: Vec<BodyId> = (0..sp::LEGS)
            .map(|l| s.spider.segments[l * 3 + 2])
            .collect();
        let mut all = true;
        let mut keep = Vec::new();
        for mut h in holds.drain(..) {
            let alive = self.world.body(h.body).is_ok();
            let carried = match h.link {
                Link::Joint(j) => self
                    .world
                    .constraint(j)
                    .map_or(0.0, |c| Vec3::from(c.total_lambda_position()).length() / DT),
                Link::Pull(at) => {
                    let Some(b) = self.world.body(h.body).ok() else {
                        all = false;
                        continue;
                    };
                    let (p, q) = (Vec3::from(b.position()), Quat::from(b.rotation()));
                    let point = p + q * at;
                    let v = Vec3::from(b.linear_velocity())
                        + Vec3::from(b.angular_velocity()).cross(point - p);
                    // (what a hold on a ragdoll's part moves with it: the part and what hangs from
                    // it on its side of the body, `ragdoll_set`; its impulse shared among them by
                    // their masses, as the part's own joints would share it a moment later)
                    let set = self.ragdoll_set(h.body);
                    let m: f32 = set.iter().map(|x| x.1).sum::<f32>().max(1.0);
                    let (foot, fv) = feet[h.leg];
                    let mt = self
                        .world
                        .body(tibias[h.leg])
                        .ok()
                        .and_then(|b| b.mass())
                        .unwrap_or(25.0);
                    // (the impulse that brings the thing's point to move with the foot, closing
                    // `PULL_CLOSE` of the gap this step)
                    let want =
                        (fv - v) + (foot - point).clamp_length_max(PULL_GAP_MOST) * (h.close / DT);
                    let j = want / (1.0 / m + 1.0 / mt);
                    let j = j.clamp_length_max(most * DT);
                    for (body, mb) in &set {
                        let share = j * (mb / m);
                        if let Ok(mut b) = self.world.body_mut(*body) {
                            if *body == h.body {
                                let _ = b.add_impulse_at_point(
                                    share.into(),
                                    RVec3::new(point.x, point.y, point.z),
                                );
                            } else {
                                let _ = b.add_impulse(share.into());
                            }
                        }
                    }
                    if let Ok(mut b) = self.world.body_mut(tibias[h.leg]) {
                        let _ =
                            b.add_impulse_at_point((-j).into(), RVec3::new(foot.x, foot.y, foot.z));
                    }
                    h.way = j.normalize_or_zero();
                    j.length() / DT
                }
            };
            if let Link::Joint(j) = h.link
                && let Ok(c) = self.world.constraint(j)
            {
                h.way = -Vec3::from(c.total_lambda_position()).normalize_or_zero();
            }
            h.force = carried;
            if !alive || carried > most * 1.0001 {
                self.hold_let_go(&h);
                all = false;
                continue;
            }
            keep.push(h);
        }
        *holds = keep;
        all
    }

    /// Spider `i`'s move's feet striking: each foot not yet holding takes hold of what it meets of
    /// the prey (looked at every step: a light thing knocked away by the foot is gone the next).
    fn strike_holds(&mut self, i: usize, act: &mut Act) {
        // (each foot not yet holding takes hold of what it meets of the prey)
        let bodies = self.prey_bodies(act.prey);
        if cfg!(test) && std::env::var_os("MOVES_SAY").is_some() && self.tick % 3 == 0 {
            let feet = self.spiders[i].spider.feet(&self.world);
            let (pos, rot, _, _) = self.spiders[i].spider.torso_state(&self.world);
            for (n, &leg) in act.legs.iter().enumerate() {
                let f = feet[leg];
                let t = self
                    .prey_point(act.prey, act.parts[n])
                    .map_or(Vec3::ZERO, |p| p.0);
                let pull = self.spiders[i].poise.as_ref().and_then(|p| p.pull[leg]);
                println!(
                    "moves: strike leg {leg} foot local {:.2?} pull {:.2?} target local {:.2?}, gap {:.2}, touches {:?}",
                    rot.inverse() * (f - pos),
                    pull,
                    rot.inverse() * (t - pos),
                    f.distance(t),
                    self.foot_touches(i, leg)
                        .iter()
                        .map(|x| self
                            .vehs
                            .iter()
                            .find_map(|v| if v.built.chassis == x.0 {
                                Some("chassis".to_string())
                            } else {
                                v.built
                                    .panels
                                    .iter()
                                    .find(|p| p.body == x.0)
                                    .map(|p| p.id.clone())
                            })
                            .unwrap_or_else(|| format!("{:?}", x.0)))
                        .collect::<Vec<_>>()
                );
            }
        }
        for n in 0..act.legs.len() {
            let leg = act.legs[n];
            if act.holds.iter().any(|h| h.leg == leg) {
                continue;
            }
            // (a player on foot: the stab meets their body, which kills (as a bite does) or
            // knocks them down, and the foot takes hold of what they are then)
            if let Prey::Player(id) = act.prey {
                self.stab_player(i, leg, id, act);
                continue;
            }
            let want = act.parts[n];
            // (a car flipped: only what of it is rigid, its floor and the panels welded fast to it)
            let rigid: Vec<BodyId> = match act.prey {
                Prey::Car(slot) if act.kind == Kind::Flip => bodies
                    .iter()
                    .copied()
                    .filter(|&b| self.car_rigid(slot, b))
                    .collect(),
                _ => Vec::new(),
            };
            let bodies_now = if act.kind == Kind::Flip {
                &rigid
            } else {
                &bodies
            };
            if let Some((b, _)) = self.foot_on(i, leg, bodies_now) {
                let part = self
                    .prey_body(act.prey)
                    .and_then(|body| body.parts.iter().position(|&p| p == b));
                // (the rip's feet each on their own part: the high one above the waist, the
                // low one at it or under)
                let fits = match (act.kind, want, part) {
                    (Kind::Rip, Some(h::CHEST), Some(p)) => {
                        matches!(p, h::CHEST | h::ABDOMEN)
                    }
                    (Kind::Rip, Some(h::PELVIS), Some(p)) => {
                        matches!(p, h::PELVIS | h::THIGH_L | h::THIGH_R)
                    }
                    // (a car from above: its roof while it is on, else its body)
                    (Kind::Smash | Kind::Hurl, _, _) => match act.prey {
                        Prey::Car(slot) => self.car_hold_body(slot) == Some(b),
                        _ => true,
                    },
                    _ => true,
                };
                if fits && let Some(hd) = self.take_hold(i, leg, b, part) {
                    act.holds.push(hd);
                    if n < act.keep.len() {
                        act.keep[n] = Some(self.foot_local(i, leg));
                    }
                }
            }
        }
    }

    /// Whether any spider's foot holds `body` now (a thrown player's body is not at rest while held).
    pub(crate) fn spider_holds(&self, body: BodyId) -> bool {
        self.spiders.iter().any(|s| {
            s.moves
                .act
                .as_ref()
                .is_some_and(|a| a.holds.iter().any(|h| h.body == body))
                // (or drags out of a car, D-208's sixth addition)
                || s.rage
                    .drag
                    .as_ref()
                    .is_some_and(|d| d.hold.is_some_and(|h| h.body == body))
        })
    }

    /// Spider `i`'s holds this step, every step (`holds_tick`), whatever its brain does this tick.
    pub(crate) fn moves_hold(&mut self, i: usize) {
        let Some(mut act) = self.spiders[i].moves.act.take() else {
            return;
        };
        let had = act.holds.len();
        let mut holds = std::mem::take(&mut act.holds);
        self.holds_tick(i, &mut holds);
        for h in &holds {
            act.note.force = act.note.force.max(h.force);
        }
        act.lost |= holds.len() < had;
        act.holds = holds;
        if act.phase == Phase::Strike {
            self.strike_holds(i, &mut act);
        }
        if act.kind == Kind::Throw && act.phase == Phase::Work && act.step == 1 && !act.fresh {
            self.toss_hold(i, &mut act);
        }
        self.spiders[i].moves.act = Some(act);
    }

    /// Spider `i`'s moves this tick (before the world steps), when it is hunting or berserk at
    /// whoever it is after (`after`, their index, `near` the way to them): the way it walks and how
    /// fast while a move is under way; none and it goes on as before.
    pub(crate) fn moves_way(
        &mut self,
        i: usize,
        pos: Vec3,
        after: Option<usize>,
        berserk: bool,
    ) -> Option<(Vec3, f32)> {
        if !self.moves_on() || self.spiders[i].dead.is_some() || self.spiders[i].told.is_some() {
            return None;
        }
        if self.spiders[i].moves.act.is_none() {
            let tick = self.tick;
            self.spiders[i].moves.left.retain(|l| l.1 > tick);
            self.choose_move(i, pos, after, berserk);
        }
        let mut act = self.spiders[i].moves.act.take()?;
        let way = self.move_tick(i, pos, &mut act);
        match way {
            Some(w) => {
                self.spiders[i].moves.act = Some(act);
                Some(w)
            }
            None => {
                self.move_end(i, act);
                None
            }
        }
    }

    /// What spider `i` chooses to do now, if anything: berserk at someone within `ENGAGE` m, a move
    /// from the menu by the situation and a weighted roll; hunting, a zombie in its way torn apart
    /// (berserk, any move at it) and a loose thing in its way cleared.
    fn choose_move(&mut self, i: usize, pos: Vec3, after: Option<usize>, berserk: bool) {
        let tick = self.tick;
        let hunting = self.spiders[i].hunting && self.spiders[i].speed > 0.15;
        let combo = self.spiders[i].moves.combo;
        if tick < self.spiders[i].moves.after && combo == 0 {
            return;
        }
        // (the one it is after, on foot, near: berserk, the menu)
        if berserk && let Some(k) = after {
            // (on foot, or down where its quarry lies: D-208's sixth addition)
            let walking = self.players[k].mode == Mode::Walk
                || (matches!(self.players[k].mode, Mode::Thrown { .. })
                    && self.spiders[i].rage.quarry == Some(self.players[k].id));
            if walking
                && let Some(at) = self
                    .player_spot(k)
                    .or_else(|| self.prey_at(Prey::Player(self.players[k].id)).map(|p| p.0))
                && (at - pos).with_y(0.0).length() < ENGAGE
            {
                let id = self.players[k].id;
                if let Some(kind) = self.menu(i, pos, Some(Prey::Player(id)), true) {
                    self.begin_move(i, kind, Prey::Player(id), Some(Prey::Player(id)));
                }
                return;
            }
        }
        if !(hunting || berserk) || tick < self.spiders[i].moves.looked + LOOK_EVERY {
            return;
        }
        self.spiders[i].moves.looked = tick;
        let dir = self.spiders[i].dir.with_y(0.0).normalize_or_zero();
        if dir.length() < 0.5 {
            return;
        }
        // (a zombie standing in its way: torn apart, or berserk any move at it)
        if let Some(serial) = self.zombie_in_way(pos, dir) {
            let kind = if berserk {
                self.menu(i, pos, Some(Prey::Zombie(serial)), false)
                    .unwrap_or(Kind::Rip)
            } else {
                Kind::Rip
            };
            let mark = after.map(|k| Prey::Player(self.players[k].id));
            self.begin_move(i, kind, Prey::Zombie(serial), mark);
            return;
        }
        // (a loose thing in its way: cleared)
        if let Some(b) = self.thing_in_way(i, pos, dir) {
            self.begin_move(i, Kind::Clear, Prey::Thing(b), None);
        }
    }

    /// A living zombie standing in the way along `dir` from `pos` (its serial).
    fn zombie_in_way(&self, pos: Vec3, dir: Vec3) -> Option<u64> {
        self.zombies
            .iter()
            .filter(|z| z.brain.is_some() && !z.gibbed && !z.writhes && z.bleeds.is_none())
            .filter_map(|z| {
                let p = State::read(&self.world, &z.body).pos[h::PELVIS];
                let d = (p - pos).with_y(0.0);
                let along = d.dot(dir);
                let off = (d - dir * along).length();
                (along > WAY_NEAR && along < WAY_FAR && off < WAY_WIDE && p.y > pos.y - 0.2)
                    .then_some((z.serial, along))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|z| z.0)
    }

    /// A loose thing in spider `i`'s way along `dir`: a moving body (not a vehicle's chassis or a
    /// panel still on it, not a living zombie's part, not a player's) lighter than `THING_MOST`,
    /// in a box ahead of it from `WAY_NEAR` to `WAY_FAR` m.
    fn thing_in_way(&self, i: usize, pos: Vec3, dir: Vec3) -> Option<BodyId> {
        let mine = lab::spider_climb::mine(&self.spiders[i].spider);
        let ground = self.floor_at(pos.x, pos.z, pos.y);
        let mid = (WAY_NEAR + WAY_FAR) / 2.0;
        let centre = (pos + dir * mid).with_y(ground + 0.7);
        let rot = Quat::from_rotation_y(dir.x.atan2(dir.z));
        let shape = Shape::new_box(oxijolt::Vec3::new(
            WAY_WIDE,
            0.6,
            (WAY_FAR - WAY_NEAR) / 2.0,
        ))
        .ok()?;
        let q = oxijolt::CollideShape::new(
            &shape,
            RVec3::new(centre.x, centre.y, centre.z),
            rot.into(),
        );
        let hits = self
            .world
            .collide_shape(&q, &QueryFilter::new().exclude_bodies(&mine))
            .ok()?;
        let left = &self.spiders[i].moves.left;
        let mut best: Option<(BodyId, f32)> = None;
        for h in hits {
            let b = h.body;
            if left.iter().any(|l| l.0 == b) || !self.loose(b) {
                continue;
            }
            let Some((p, _)) = pose(&self.world, b) else {
                continue;
            };
            let d = (p - pos).with_y(0.0).length();
            if best.is_none_or(|x| d < x.1) {
                best = Some((b, d));
            }
        }
        best.map(|b| b.0)
    }

    /// Whether body `b` is a loose thing a spider may take up: moving, not a sensor, lighter than
    /// `THING_MOST`, not a vehicle's chassis or a panel still welded on, not a living zombie's,
    /// not a player's, not a spider's.
    pub(crate) fn loose(&self, b: BodyId) -> bool {
        let Ok(body) = self.world.body(b) else {
            return false;
        };
        if body.motion_type() != MotionType::Dynamic
            || body.is_sensor()
            || body
                .mass()
                .is_none_or(|m| !(THING_LEAST..=THING_MOST).contains(&m))
        {
            return false;
        }
        if self.vehs.iter().any(|v| {
            v.built.chassis == b
                || v.built
                    .panels
                    .iter()
                    .any(|p| p.body == b && p.weld.is_some())
        }) {
            return false;
        }
        // (nor the body that stands for someone in a seat, D-171)
        if self
            .vehs
            .iter()
            .any(|v| v.seat.as_ref().is_some_and(|s| s.body == b))
            || self
                .riders
                .iter()
                .any(|r| r.seat.as_ref().is_some_and(|s| s.body == b))
        {
            return false;
        }
        if self
            .zombies
            .iter()
            .any(|z| z.brain.is_some() && z.body.parts.contains(&b))
        {
            return false;
        }
        if self
            .spiders
            .iter()
            .any(|s| s.spider.torso == b || s.spider.abdomen == b || s.spider.segments.contains(&b))
        {
            return false;
        }
        if self.players.iter().any(|p| match p.mode {
            Mode::Thrown { body, .. } => body == b,
            _ => false,
        }) {
            return false;
        }
        true
    }

    /// The menu (D-209): which move spider `i` makes at `prey` (a player when `player`), by what is
    /// about (a zombie to throw, a loose part to swing, a car near) and a weighted roll.
    fn menu(&self, i: usize, pos: Vec3, prey: Option<Prey>, player: bool) -> Option<Kind> {
        let prey = prey?;
        if let Some(k) = self.spiders[i].moves.only {
            return Some(k);
        }
        let (at, _) = self.prey_at(prey)?;
        let lasso = self.zombie_near(
            pos,
            USE_NEAR,
            match prey {
                Prey::Zombie(s) => Some(s),
                _ => None,
            },
        );
        let weapon = self.part_near(i, pos, USE_NEAR);
        let car = self.car_near(at, USE_NEAR);
        let flip = self.flip_car_near(at);
        let kinds = [
            Kind::Bite,
            Kind::Rip,
            Kind::Throw,
            Kind::Slam,
            Kind::Lasso,
            Kind::Swipe,
            Kind::Smash,
            Kind::Hurl,
            Kind::Flip,
        ];
        let open = [
            player,
            true,
            true,
            true,
            lasso.is_some(),
            weapon.is_some(),
            car.is_some() && self.den.tune.car_moves,
            car.is_some() && self.den.tune.car_moves,
            flip.is_some() && self.den.tune.car_flip,
        ];
        let weights: Vec<f32> = (0..kinds.len())
            .map(|k| {
                if open[k] {
                    knob(&format!("W_{}", k), WEIGHTS[k])
                } else {
                    0.0
                }
            })
            .collect();
        let all: f32 = weights.iter().sum();
        if all <= 0.0 {
            return None;
        }
        let mut r = self.move_roll(i, 7) * all;
        for k in 0..kinds.len() {
            if r < weights[k] {
                return Some(kinds[k]);
            }
            r -= weights[k];
        }
        None
    }

    /// A living zombie within `within` m of `pos` other than `not` (its serial).
    fn zombie_near(&self, pos: Vec3, within: f32, not: Option<u64>) -> Option<u64> {
        self.zombies
            .iter()
            .filter(|z| z.brain.is_some() && !z.gibbed && Some(z.serial) != not)
            .filter_map(|z| {
                let p = State::read(&self.world, &z.body).pos[h::PELVIS];
                let d = (p - pos).with_y(0.0).length();
                (d < within).then_some((z.serial, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|z| z.0)
    }

    /// A loose car part (a panel torn off: a door, a bonnet, a boot lid, a roof) within `within` m.
    fn part_near(&self, i: usize, pos: Vec3, within: f32) -> Option<BodyId> {
        let left = &self.spiders[i].moves.left;
        self.vehs
            .iter()
            .flat_map(|v| v.built.panels.iter())
            .filter(|p| p.weld.is_none() && !p.id.contains("glass") && !p.id.contains("window"))
            .filter(|p| !left.iter().any(|l| l.0 == p.body))
            .filter_map(|p| {
                let (c, _) = pose(&self.world, p.body)?;
                let d = (c - pos).with_y(0.0).length();
                (d < within && self.loose(p.body)).then_some((p.body, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|p| p.0)
    }

    /// A car with nobody in it within `within` m of `at` (its slot).
    fn car_near(&self, at: Vec3, within: f32) -> Option<usize> {
        (0..self.vehs.len())
            .filter(|&s| !self.peopled(s) && self.vehs[s].file.chassis.hull.is_none())
            .filter_map(|s| {
                let (c, _) = pose(&self.world, self.vehs[s].built.chassis)?;
                let d = (c - at).with_y(0.0).length();
                (d < within).then_some((s, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|c| c.0)
    }

    /// Spider `i` begins `kind` at `prey` (`mark`: who a thrown or swung thing goes at).
    pub(crate) fn begin_move(&mut self, i: usize, kind: Kind, prey: Prey, mark: Option<Prey>) {
        let tick = self.tick;
        let pos = self.spiders[i].spider.torso_state(&self.world).0;
        // (what it takes up for a lasso or a weapon is the zombie or the part, thrown at the prey)
        let (kind, prey, mark) = match kind {
            Kind::Lasso => match self.zombie_near(
                pos,
                USE_NEAR,
                match prey {
                    Prey::Zombie(s) => Some(s),
                    _ => None,
                },
            ) {
                Some(z) => (kind, Prey::Zombie(z), Some(prey)),
                None => (Kind::Rip, prey, mark),
            },
            Kind::Swipe => match self.part_near(i, pos, USE_NEAR) {
                Some(b) => (kind, Prey::Thing(b), Some(prey)),
                None => (Kind::Rip, prey, mark),
            },
            // (a car given outright, as the measure gives it: that car, at nobody)
            Kind::Smash | Kind::Hurl | Kind::Flip if matches!(prey, Prey::Car(_)) => {
                (kind, prey, None)
            }
            // (a car flipped: one they stand beside)
            Kind::Flip => match self
                .prey_at(prey)
                .and_then(|(at, _)| self.flip_car_near(at))
            {
                Some(c) => (kind, Prey::Car(c), Some(prey)),
                None => (Kind::Rip, prey, mark),
            },
            Kind::Smash | Kind::Hurl => match self
                .prey_at(prey)
                .and_then(|(at, _)| self.car_near(at, USE_NEAR))
            {
                Some(c) => (kind, Prey::Car(c), Some(prey)),
                None => (Kind::Rip, prey, mark),
            },
            _ => (kind, prey, mark),
        };
        // (the legs: both front ones for a rip or a car, else the one on the side it is on)
        let (legs, parts) = match kind {
            // (the owner, 2026-11-28: "i would prefer both front legs, one on each side": the front
            // pair, high and low, their hips let in to meet on the middle line, `FRONT_IN`)
            Kind::Rip => (FRONT.to_vec(), vec![Some(h::CHEST), Some(h::PELVIS)]),
            Kind::Smash | Kind::Hurl | Kind::Flip => (FRONT.to_vec(), vec![None, None]),
            Kind::Lasso => (vec![self.side_leg(i, prey)], vec![Some(h::SHIN_L)]),
            // ("or use two legs to toss": both front feet under it, swung together)
            Kind::Throw => (FRONT.to_vec(), vec![Some(h::CHEST), Some(h::CHEST)]),
            Kind::Slam => (vec![self.side_leg(i, prey)], vec![Some(h::CHEST)]),
            _ => (vec![self.side_leg(i, prey)], vec![None]),
        };
        let combo = self.spiders[i].moves.combo;
        println!(
            "play: a spider began a {} at {}",
            kind.word(),
            match prey {
                Prey::Thing(_) => "a thing".to_string(),
                Prey::Zombie(_) => "a zombie".to_string(),
                Prey::Player(id) => format!("player {id}"),
                Prey::Corpse(_) => "a body".to_string(),
                Prey::Car(s) => format!("a {}", self.vehs[s].model),
            }
        );
        if self.spiders[i].poise.is_some() {
            self.poise_end(i);
        }
        self.spiders[i].moves.act = Some(Act {
            kind,
            prey,
            mark,
            phase: if kind == Kind::Bite {
                Phase::Work
            } else {
                Phase::Go
            },
            since: tick,
            began: tick,
            legs,
            parts,
            holds: Vec::new(),
            strikes: 0,
            step: 0,
            from_y: 0.0,
            pulls: VecDeque::new(),
            last_v: Vec::new(),
            from: Vec::new(),
            keep: Vec::new(),
            fresh: true,
            lost: false,
            note: Done::new(kind),
            combo,
            car_way: Vec3::ZERO,
            pivot: Vec3::ZERO,
            clear_of: None,
            cleared: false,
        });
    }

    /// Spider `i`'s front leg on the side `prey` is on.
    fn side_leg(&self, i: usize, prey: Prey) -> usize {
        let (pos, rot, _, _) = self.spiders[i].spider.torso_state(&self.world);
        let at = self.prey_at(prey).map_or(pos, |p| p.0);
        if (rot.inverse() * (at - pos)).x >= 0.0 {
            FRONT[0]
        } else {
            FRONT[1]
        }
    }

    /// Where act's prey should stand in spider `i`'s frame (`ONE_AT`, `PAIR_AT`, `CAR_AT`).
    fn stand_spot(&self, act: &Act) -> Vec3 {
        let s = Self::leg_side(act.legs[0]);
        let k = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
        match (act.prey, act.legs.len()) {
            (Prey::Car(slot), _) if act.kind == Kind::Flip => Vec3::new(
                0.0,
                0.0,
                self.car_half_width(slot) + knob("FLIP_GAP", FLIP_GAP),
            ),
            (Prey::Car(_), _) => CAR_AT,
            (_, 1) => k(ONE_AT),
            _ => MID_AT,
        }
    }

    /// The side (+1 the +x legs') a leg is on.
    pub(crate) fn leg_side(leg: usize) -> f32 {
        if leg < 4 { 1.0 } else { -1.0 }
    }

    /// A move phase from now.
    fn phase(&self, act: &mut Act, ph: Phase) {
        act.phase = ph;
        act.since = self.tick;
        act.fresh = true;
    }

    /// One tick of spider `i`'s move: the way it walks and how fast; none when it is over.
    fn move_tick(&mut self, i: usize, pos: Vec3, act: &mut Act) -> Option<(Vec3, f32)> {
        let tick = self.tick;
        let elapsed = (tick - act.since) as f32 * DT;
        let all = (tick - act.began) as f32 * DT;
        let most = if matches!(act.prey, Prey::Car(_)) {
            knob("CAR_MOVE_MOST", CAR_MOVE_MOST)
        } else {
            MOVE_MOST
        };
        if all > most {
            return None;
        }
        // (a player turned body: what it holds or goes for is their body now)
        if let Prey::Player(id) = act.prey
            && let Some(k) = self.move_player(id)
            && matches!(self.players[k].mode, Mode::Dead { .. })
            && act.kind != Kind::Bite
            && act.kind != Kind::Rip
        {
            if let Some(c) = self.corpses.last() {
                act.prey = Prey::Corpse(c.parts[h::PELVIS]);
                for h in act.holds.drain(..).collect::<Vec<_>>() {
                    self.hold_let_go(&h);
                }
                if act.kind == Kind::Throw && act.step == 1 {
                    self.toss_end(i, act);
                    act.step = 0;
                }
                self.phase(act, Phase::Ready);
                if self.spiders[i].poise.is_none() {
                    self.poise_begin(i);
                }
            } else {
                return None;
            }
        }
        // (a hold lost since last looked)
        let lost = std::mem::take(&mut act.lost);
        let (prey_at, mass) = self.prey_at(act.prey)?;
        match act.phase {
            Phase::Go => {
                // (where the prey should be in its own frame for the legs it uses: a front foot
                // reaches about 0.95 m out to its side 2 m ahead and no nearer its middle line (its
                // hip's swing), so the prey is put there; the rip's two feet of one side, its first
                // and second, both reach a place `PAIR_AT` off its front quarter)
                let (stand, facing_want, there) = match act.prey {
                    Prey::Car(slot) => self.car_stand(slot, act.mark, pos)?,
                    _ => {
                        let spot = self.stand_spot(act);
                        let to = (prey_at - pos).with_y(0.0);
                        let bearing = spot.x.atan2(spot.z);
                        let facing_want = (Quat::from_rotation_y(-bearing)
                            * to.normalize_or_zero())
                        .normalize_or_zero();
                        let yaw = facing_want.x.atan2(facing_want.z);
                        let stand =
                            prey_at.with_y(pos.y) - Quat::from_rotation_y(yaw) * spot.with_y(0.0);
                        (stand, facing_want, true)
                    }
                };
                let off = (stand - pos).with_y(0.0);
                // (round a car to its far side takes longer than `GO_MOST`: given up there, it was
                // poised wherever it had got to, turned away, D-209's third addition)
                let go_most = if matches!(act.prey, Prey::Car(_)) {
                    knob("CAR_GO_MOST", CAR_GO_MOST)
                } else {
                    GO_MOST
                };
                // (a car's stand, once reached, is left only for 1.2 m while it turns there: turning
                // in place it drifted past `STAND_NEAR` and walked back, facing the way it walked,
                // until its time ran out, D-209's third addition)
                let car = matches!(act.prey, Prey::Car(_));
                if car && there && off.length() <= STAND_NEAR {
                    act.step = 1;
                }
                let near = if car && act.step == 1 {
                    1.2
                } else {
                    STAND_NEAR
                };
                if (!there || off.length() > near) && elapsed < go_most {
                    let speed = if off.length() > 3.0 { 1.0 } else { GO_SPEED };
                    // (not through the prey: round it while it is nearer than the stand)
                    return Some((off.normalize_or_zero(), speed));
                }
                // (turned to the stand's heading, by its walk)
                let facing = (self.spiders[i].spider.torso_state(&self.world).1 * Vec3::Z)
                    .with_y(0.0)
                    .normalize_or_zero();
                if facing.dot(facing_want) < 0.99 && elapsed < go_most {
                    return Some((facing_want, 0.12));
                }
                act.step = 0;
                self.move_poise(i, act);
                self.phase(act, Phase::Ready);
                Some((facing_want, 0.0))
            }
            Phase::Ready => {
                if self.spiders[i].poise.is_none() {
                    self.move_poise(i, act);
                }
                if std::mem::take(&mut act.fresh) {
                    for &leg in &act.legs {
                        let s = Self::leg_side(leg);
                        let ready = if act.kind == Kind::Flip {
                            // (low before the near sill, drawn in)
                            Vec3::new(FLIP_READY.x * s, FLIP_READY.y, FLIP_READY.z)
                        } else if matches!(act.prey, Prey::Car(_)) {
                            // (over the car's side, to come down on its roof)
                            Vec3::new(CAR_READY.x * s, CAR_READY.y, CAR_READY.z)
                        } else if leg % 4 == 0 {
                            Vec3::new(READY.x * s, READY.y, READY.z)
                        } else {
                            Vec3::new(READY_SECOND.x * s, READY_SECOND.y, READY_SECOND.z)
                        };
                        let draw = if matches!(act.prey, Prey::Car(_)) && act.kind != Kind::Flip {
                            knob("CAR_DRAW", CAR_DRAW)
                        } else {
                            0.3
                        };
                        self.poise_raise(i, leg, ready, READY_TIME, draw);
                    }
                }
                let car = matches!(act.prey, Prey::Car(_));
                // (its body moved by its legs until the prey is where its feet reach: D-208's way
                // at a door)
                let spot = self.stand_spot(act);
                let mut err = 0.0;
                let moving = !car || elapsed >= READY_TIME;
                // (a car flipped: turned square to its side as well, on its legs, so both feet meet
                // its sill between its wheels)
                let square = match act.prey {
                    Prey::Car(slot) if act.kind == Kind::Flip => self
                        .car_stand(slot, act.mark, pos)
                        .map(|(_, f, _)| Quat::from_rotation_y(f.x.atan2(f.z))),
                    _ => None,
                };
                if let Some(p) = self.spiders[i].poise.as_mut() {
                    let local = p.rot.inverse() * (prey_at - p.at);
                    let gap = (local - spot).with_y(0.0);
                    err = gap.length();
                    let turn = square.map_or(0.0, |q| (q * Vec3::Z).angle_between(p.rot * Vec3::Z));
                    if cfg!(test) && std::env::var_os("MOVES_READY_SAY").is_some() && tick % 15 == 0
                    {
                        println!(
                            "ready: aim facing {:.2?}, square {:.2?}, gap {gap:.2?}, turn {turn:.2}",
                            p.rot * Vec3::Z,
                            square.map(|q| q * Vec3::Z)
                        );
                    }
                    err += turn;
                    if (err > 0.1 || turn > 0.03) && moving {
                        p.goal = (
                            p.at + p.rot * gap.clamp_length_max(0.3),
                            square.unwrap_or(p.rot),
                        );
                        if square.is_some() {
                            p.turn = 0.3;
                        }
                    }
                }
                let most = if car {
                    knob("CAR_READY_MOST", CAR_READY_MOST)
                } else {
                    READY_MOST
                };
                if elapsed >= READY_TIME && (err < knob("SPOT_OK", 0.2) || elapsed > most) {
                    act.from.clear();
                    self.phase(act, Phase::Strike);
                }
                Some((Vec3::ZERO, 0.0))
            }
            Phase::Strike => {
                self.move_strike(i, act, elapsed);
                // (its feet take hold every step, `moves_hold`)
                if act.holds.len() == act.legs.len() {
                    self.strike_over(i, act);
                    act.note.held = true;
                    act.from_y = prey_at.y;
                    act.step = 0;
                    self.phase(act, Phase::Work);
                    return Some((Vec3::ZERO, 0.0));
                }
                if elapsed > STRIKE_TIME + STRIKE_WAIT {
                    self.strike_over(i, act);
                    act.strikes += 1;
                    for h in act.holds.drain(..).collect::<Vec<_>>() {
                        self.hold_let_go(&h);
                    }
                    if act.strikes >= STRIKES {
                        return self.move_give_up(i, act);
                    }
                    // (again, from where it stands now: closer if it fell short)
                    if (prey_at - pos).with_y(0.0).length() > self.stand_spot(act).length() + 0.8 {
                        self.poise_end(i);
                        self.phase(act, Phase::Go);
                    } else {
                        self.phase(act, Phase::Ready);
                    }
                }
                Some((Vec3::ZERO, 0.0))
            }
            Phase::Work => self.work(i, act, elapsed, lost, prey_at, mass),
            Phase::Push => {
                if elapsed > PUSH_FOR {
                    return None;
                }
                let to = (prey_at - pos).with_y(0.0).normalize_or_zero();
                Some((to, 0.6))
            }
            Phase::Down => {
                if elapsed > DOWN_TIME {
                    return None;
                }
                Some((Vec3::ZERO, 0.0))
            }
        }
    }

    /// Every body a prey is made of now.
    fn prey_bodies(&self, prey: Prey) -> Vec<BodyId> {
        match prey {
            Prey::Thing(b) => vec![b],
            Prey::Zombie(_) | Prey::Corpse(_) => {
                self.prey_body(prey).map_or(Vec::new(), |b| b.parts.clone())
            }
            Prey::Player(id) => self
                .move_player(id)
                .and_then(|k| match self.players[k].mode {
                    Mode::Thrown { body, .. } => Some(vec![body]),
                    _ => None,
                })
                .unwrap_or_default(),
            Prey::Car(slot) => self.vehs.get(slot).map_or(Vec::new(), |v| {
                std::iter::once(v.built.chassis)
                    .chain(
                        v.built
                            .panels
                            .iter()
                            .filter(|p| p.weld.is_some())
                            .map(|p| p.body),
                    )
                    .collect()
            }),
        }
    }

    /// Spider `i` poised for a move: its feet gripping what they stand on, its body where it is,
    /// the move's legs kept from re-planting.
    fn move_poise(&mut self, i: usize, act: &Act) {
        self.poise_begin(i);
        if act.legs.len() == 2 && act.legs.contains(&FRONT[0]) && act.legs.contains(&FRONT[1]) {
            let s = &mut self.spiders[i];
            s.spider
                .set_front_in(&mut self.world, knob("FRONT_IN", FRONT_IN));
        }
        let mut keep = [false; sp::LEGS];
        for &l in &act.legs {
            keep[l] = true;
        }
        if let Some(p) = self.spiders[i].poise.as_mut() {
            p.speed = 0.4;
            p.restep = Some(crate::poise::Restep {
                far: 0.5,
                out: 0.85,
                keep,
                lost: Some(0.25),
                level: None,
                land: false,
                back: 0.0,
            });
        }
    }

    /// Spider `i`'s move's feet struck at the prey: each from where it is ready (`from`) to
    /// `THROUGH` m past the point it goes for, that point followed as it moves, over `STRIKE_TIME`
    /// s (`Poise::pull`, a point of its own frame each tick); a foot that took hold kept where it
    /// took it.
    fn move_strike(&mut self, i: usize, act: &mut Act, elapsed: f32) {
        let Some(p) = self.spiders[i].poise.as_ref() else {
            return;
        };
        let (at, rot) = (p.at, p.rot);
        if act.from.len() != act.legs.len() {
            act.from = act.legs.iter().map(|&l| self.foot_local(i, l)).collect();
            act.keep = vec![None; act.legs.len()];
        }
        let k = ease(elapsed / knob("STRIKE_TIME", STRIKE_TIME));
        let mut pulls = Vec::new();
        for (n, &leg) in act.legs.iter().enumerate() {
            if let Some(kept) = act.keep[n] {
                pulls.push((leg, kept));
                continue;
            }
            let part = act.parts[n];
            let Some((pt, _)) = self.prey_point(act.prey, part) else {
                continue;
            };
            // (a car: the side of its body toward the spider, at its middle's height)
            let pt = match act.prey {
                // (the owner: "maybe it can grab/grip the car from the top to lift it all the way
                // up": each foot on the roof's top, either side of its middle along the car)
                Prey::Car(slot) if act.kind == Kind::Flip => {
                    let s = Self::leg_side(leg);
                    match self.flip_grip_points(slot, at, rot) {
                        Some(g) => {
                            if s > 0.0 {
                                g[0]
                            } else {
                                g[1]
                            }
                        }
                        None => pt,
                    }
                }
                Prey::Car(slot) => {
                    let s = Self::leg_side(leg);
                    match self.car_grip_points(slot, rot) {
                        Some(g) => {
                            if s > 0.0 {
                                g[0]
                            } else {
                                g[1]
                            }
                        }
                        None => pt + Vec3::Y * 0.7,
                    }
                }
                // (a thing: its near side a little over its middle; one lying flat (a door, a
                // panel), its middle, the foot coming down on it)
                Prey::Thing(_) => {
                    if pt.y - self.floor_under(pt) > 0.2 {
                        pt - (pt - at).with_y(0.0).normalize_or_zero() * 0.1 + Vec3::Y * 0.1
                    } else {
                        pt
                    }
                }
                _ => pt,
            };
            let hip = rot * self.spiders[i].spider.build.hip(leg) + at;
            let mut through = (pt - hip).normalize_or_zero() * knob("THROUGH", THROUGH);
            if act.kind == Kind::Flip {
                through =
                    through.with_y(0.0).normalize_or_zero() * knob("FLIP_THROUGH", FLIP_THROUGH);
            }
            let local = rot.inverse() * (pt + through - at);
            if cfg!(test) && std::env::var_os("MOVES_SAY").is_some() && self.tick % 6 == 0 {
                let car = match act.prey {
                    Prey::Car(slot) => format!(
                        ", the car's middle at {:.2?}, its top at {:.2?}, roof {:?}",
                        self.prey_at(act.prey).map(|c| rot.inverse() * (c.0 - at)),
                        self.car_top(slot).map(|c| rot.inverse() * (c - at)),
                        pose(&self.world, self.vehs[slot].built.chassis)
                            .and_then(|(c, _)| self.car_roof(slot, c))
                            .map(|k| self.vehs[slot].built.panels[k].id.clone())
                    ),
                    _ => String::new(),
                };
                println!(
                    "moves: aim leg {leg} at {:.2?} (its own frame), the foot at {:.2?}{car}",
                    local,
                    self.foot_local(i, leg)
                );
            }
            pulls.push((leg, act.from[n].lerp(local, k)));
        }
        if let Some(p) = self.spiders[i].poise.as_mut() {
            for (leg, l) in pulls {
                p.pull[leg] = Some(l);
            }
        }
    }

    /// The strike over: each foot's pull let go, its foot held up where it is now (the work's
    /// paths start there).
    fn strike_over(&mut self, i: usize, act: &mut Act) {
        let legs = act.legs.clone();
        for leg in legs {
            let here = self.foot_local(i, leg);
            if let Some(p) = self.spiders[i].poise.as_mut() {
                p.pull[leg] = None;
            }
            self.poise_raise(i, leg, here, DT, 0.0);
        }
        act.from.clear();
        act.keep.clear();
    }

    /// Spider `i`'s foot `leg` struck at player `id` on foot: within reach of their body it meets
    /// them. The rip's stab kills them (as a bite kills: the spider's leg through them) and the foot
    /// takes hold of their body; any other move knocks them down (a body of their own, as a punch
    /// or a fall throws you, D-171) and the foot takes hold of that.
    fn stab_player(&mut self, i: usize, leg: usize, id: u32, act: &mut Act) {
        let Some(k) = self.move_player(id) else {
            return;
        };
        let foot = self.spiders[i].spider.feet(&self.world)[leg];
        match self.players[k].mode {
            Mode::Walk => {
                let Some(c) = self.players[k]
                    .character
                    .and_then(|c| self.world.character(c).ok())
                else {
                    return;
                };
                let feet = Vec3::from(c.position());
                let y = (foot.y - feet.y).clamp(0.2, HEIGHT - 0.2);
                if foot.distance(feet + Vec3::Y * y) > RADIUS + 0.12 {
                    return;
                }
                if act.kind == Kind::Rip {
                    println!("play: a spider's leg stabbed player {id}");
                    if let Err(e) = self.kill(k, Cause::Creature) {
                        eprintln!("play: a stab: {e}");
                        return;
                    }
                    self.spiders[i].bitten += 1;
                    if let Some(c) = self.corpses.last() {
                        act.prey = Prey::Corpse(c.parts[h::PELVIS]);
                    }
                } else {
                    let v = self.spiders[i].spider.feet_motion(&self.world)[leg].1;
                    self.knock_down(k, v.with_y(0.0) * 0.3);
                }
            }
            Mode::Thrown { body, .. } => {
                // (the rip's stab through someone down kills them as through someone standing, and
                // its feet take hold of the body they leave, D-208's sixth addition)
                if act.kind == Kind::Rip && self.foot_on(i, leg, &[body]).is_some() {
                    println!("play: a spider's leg stabbed player {id} where they lay");
                    self.kill_aboard(k, Cause::Creature);
                    if matches!(self.players[k].mode, Mode::Dead { .. }) {
                        self.spiders[i].bitten += 1;
                        if let Some(c) = self.corpses.last() {
                            act.prey = Prey::Corpse(c.parts[h::PELVIS]);
                        }
                    }
                    return;
                }
                if let Some((b, _)) = self.foot_on(i, leg, &[body])
                    && let Some(hd) = self.take_hold(i, leg, b, None)
                {
                    act.holds.push(hd);
                }
            }
            _ => {}
        }
    }

    /// Player `k` knocked down by a spider's foot: a body of their own where they stand (the seat
    /// body's size, 75 kg, as a fall's roll makes, D-175), going `vel`; on their feet again when it
    /// comes to rest, dead if it comes down as hard as a fall that kills (`thrown_landings`).
    pub(crate) fn knock_down(&mut self, k: usize, vel: Vec3) {
        let Some(cid) = self.players[k].character else {
            return;
        };
        let Ok(c) = self.world.character(cid) else {
            return;
        };
        let feet = Vec3::from(c.position());
        let yaw = self.players[k].input.yaw;
        let facing = Quat::from_rotation_y(yaw + std::f32::consts::PI);
        let half = Vec3::from(DRIVER_HALF);
        let at = feet + Vec3::Y * (half.y + 0.05);
        let Ok(shape) = Shape::new_box(half.into()) else {
            return;
        };
        let Ok(body) = self.world.create_body(
            &shape,
            &BodySettings::new_dynamic()
                .position(RVec3::new(at.x, at.y, at.z))
                .rotation(facing.into())
                .linear_velocity(vel.into())
                .mass(DRIVER_MASS)
                .friction(0.6)
                .allow_sleeping(false)
                .motion_quality(MotionQuality::LinearCast),
        ) else {
            return;
        };
        let _ = self.world.remove_character(cid);
        let id = self.players[k].id;
        let obj = self.add_obj(
            Some(body),
            None,
            vec![Vis {
                kind: "box",
                dims: DRIVER_HALF,
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"p": 11 + (id % 6) as u8, "hidden": true}),
            }],
        );
        self.objs[obj].mat = "flesh";
        println!("play: a spider knocked player {id} down");
        self.event("thrown", at, json!({}));
        let p = &mut self.players[k];
        p.character = None;
        p.held = None;
        p.grip = None;
        p.line = None;
        p.eye = Some(obj);
        p.thrown_from = None;
        p.bailed = true;
        p.flying = false;
        p.mode = Mode::Thrown {
            obj,
            body,
            still: 0.0,
            t: 0.0,
        };
    }

    /// The work of a move once its feet hold (`Phase::Work`).
    fn work(
        &mut self,
        i: usize,
        act: &mut Act,
        elapsed: f32,
        lost: bool,
        prey_at: Vec3,
        mass: f32,
    ) -> Option<(Vec3, f32)> {
        let still = Some((Vec3::ZERO, 0.0));
        let first = act.legs[0];
        let s = Self::leg_side(first);
        let first_side = s;
        let side = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
        let tick_one = act.fresh;
        match act.kind {
            Kind::Bite => {
                // (at them head first, as before: `spider_bites` bites what its jaws touch)
                let Prey::Player(id) = act.prey else {
                    return None;
                };
                let k = self.move_player(id)?;
                // (or down, its quarry: its jaws on their body, `spider_bites`, D-208's sixth
                // addition)
                let down = matches!(self.players[k].mode, Mode::Thrown { .. })
                    && self.spiders[i].rage.quarry == Some(id);
                if !(matches!(self.players[k].mode, Mode::Walk) || down) || elapsed > 6.0 {
                    act.note.did = matches!(self.players[k].mode, Mode::Dead { .. });
                    return None;
                }
                let pos = self.spiders[i].spider.torso_state(&self.world).0;
                Some(((prey_at - pos).with_y(0.0).normalize_or_zero(), 1.0))
            }
            Kind::Clear | Kind::Swipe | Kind::Throw | Kind::Lasso => {
                if lost && act.holds.is_empty() {
                    return self.done_work(i, act);
                }
                match act.step {
                    // (lifted)
                    0 => {
                        let to = match act.kind {
                            Kind::Throw => side(Vec3::new(
                                THROW_LOW.x,
                                knob("TOSS_LOW_Y", THROW_LOW.y),
                                knob("TOSS_LOW_Z", THROW_LOW.z),
                            )),
                            Kind::Lasso => side(LASSO_UP),
                            _ => side(LIFT_TO),
                        };
                        if tick_one {
                            act.fresh = false;
                            for &leg in &act.legs.clone() {
                                let s = Self::leg_side(leg);
                                let to = Vec3::new(to.x * s * first_side, to.y, to.z);
                                self.poise_raise(i, leg, to, LIFT_TIME, 0.0);
                            }
                        }
                        let rose = prey_at.y - act.from_y;
                        act.note.rose = act.note.rose.max(rose);
                        if cfg!(test) && std::env::var_os("MOVES_SAY").is_some() {
                            let f = self.foot_local(i, first);
                            println!(
                                "moves: lift {elapsed:.2} s foot ({:.2}, {:.2}, {:.2}) to ({:.2}, {:.2}, {:.2}), rose {rose:.2}, holds {:?}",
                                f.x,
                                f.y,
                                f.z,
                                to.x,
                                to.y,
                                to.z,
                                act.holds
                                    .iter()
                                    .map(|h| (h.leg, h.force.round()))
                                    .collect::<Vec<_>>()
                            );
                        }
                        if elapsed >= LIFT_TIME {
                            if !matches!(act.kind, Kind::Throw | Kind::Lasso)
                                && act.note.rose < knob("LIFTED", LIFTED)
                            {
                                // (too heavy for the leg: let go, pushed, and left alone a while)
                                println!(
                                    "play: a spider could not lift a {:.0} kg thing (it rose {:.2} m, its hold carried {:.1} kN at most): it pushes",
                                    mass,
                                    act.note.rose,
                                    act.note.force / 1000.0
                                );
                                for h in act.holds.drain(..).collect::<Vec<_>>() {
                                    self.hold_let_go(&h);
                                }
                                if let Prey::Thing(b) = act.prey {
                                    self.spiders[i]
                                        .moves
                                        .left
                                        .push((b, self.tick + (LEAVE_FOR / DT) as u64));
                                }
                                act.note.pushed = true;
                                self.poise_end(i);
                                self.phase(act, Phase::Push);
                                return still;
                            }
                            act.step = 1;
                            act.since = self.tick;
                            act.fresh = true;
                        }
                        still
                    }
                    // (the toss: both front legs driven at their stops, let go at the swing's
                    // fastest, `toss_hold`)
                    1 if act.kind == Kind::Throw && knob("TOSS_PATH", TOSS_PATH) > 0.5 => {
                        if tick_one {
                            act.fresh = false;
                            act.pulls.clear();
                            self.toss_begin(i, act, first_side);
                        }
                        still
                    }
                    // (the fling, the throw, the swing)
                    1 => {
                        let (to, dur) = match act.kind {
                            Kind::Throw => (side(THROW_HIGH), knob("THROW_TIME", THROW_TIME)),
                            Kind::Lasso | Kind::Swipe => {
                                let aim = self.mark_way(i, act).unwrap_or(Vec3::Z);
                                (
                                    Vec3::new(aim.x * 2.2, 1.0, (aim.z * 2.2).max(0.6)),
                                    LASSO_TIME,
                                )
                            }
                            _ => (side(FLING_TO), knob("FLING_TIME", FLING_TIME)),
                        };
                        if tick_one {
                            act.fresh = false;
                            for &leg in &act.legs.clone() {
                                let s = Self::leg_side(leg);
                                let to = Vec3::new(to.x * s * first_side, to.y, to.z);
                                self.poise_raise(i, leg, to, dur, 0.0);
                                if act.kind == Kind::Throw {
                                    let sp = &self.spiders[i];
                                    sp.spider.set_leg_damping(
                                        &mut self.world,
                                        leg,
                                        knob("TOSS_DAMP", TOSS_DAMP),
                                    );
                                }
                            }
                        }
                        if elapsed >= dur {
                            act.note.out = self.prey_speed(act.prey);
                            act.note.up = self.prey_velocity(act.prey).y;
                            act.note.did = true;
                            println!(
                                "play: a spider's {} let go of a {:.0} kg {} at {:.1} m/s, {:.2} m up from where it took it",
                                act.kind.word(),
                                mass,
                                match act.prey {
                                    Prey::Zombie(_) => "zombie",
                                    Prey::Player(_) => "player",
                                    Prey::Corpse(_) => "body",
                                    _ => "thing",
                                },
                                act.note.out,
                                prey_at.y - act.from_y
                            );
                            return self.done_work(i, act);
                        }
                        still
                    }
                    _ => self.done_work(i, act),
                }
            }
            Kind::Slam => self.slam(i, act, elapsed, prey_at),
            Kind::Rip => self.rip_apart(i, act, elapsed),
            Kind::Smash | Kind::Hurl => self.car_work(i, act, elapsed, lost, prey_at, mass),
            Kind::Flip => self.flip_work(i, act, elapsed, lost, mass),
        }
    }

    /// The toss begun (`TOSS_PATH`): both front feet aimed `TOSS_UP` degrees over their hips' level
    /// along the throw's line, far past their reach (their motors at their most torque toward their
    /// stops), their lift and knee motors let loose and strained for the swing (`TOSS_DAMP`,
    /// `TOSS_TORQUE`), its body lunging up and rearing (`TOSS_LUNGE`, `TOSS_REAR`).
    fn toss_begin(&mut self, i: usize, act: &mut Act, first_side: f32) {
        let up = knob("TOSS_UP", TOSS_UP).to_radians();
        let damp = knob("TOSS_DAMP", TOSS_DAMP);
        let torque = knob("TOSS_TORQUE", TOSS_TORQUE);
        let b = self.spiders[i].spider.build;
        let mut pulls = Vec::new();
        for &leg in &act.legs {
            let s = Self::leg_side(leg);
            let high = Vec3::new(THROW_HIGH.x * s * first_side, 0.0, THROW_HIGH.z);
            let hip = b.hip(leg);
            let flat = (high - hip).with_y(0.0).normalize_or(Vec3::Z);
            pulls.push((leg, hip + (flat * up.cos() + Vec3::Y * up.sin()) * 10.0));
            let sp = &self.spiders[i];
            sp.spider.set_leg_motors(&mut self.world, leg, damp, torque);
        }
        let lunge = knob("TOSS_LUNGE", TOSS_LUNGE);
        let rear = knob("TOSS_REAR", TOSS_REAR).to_radians();
        if let Some(p) = self.spiders[i].poise.as_mut() {
            for (leg, at) in pulls {
                p.pull[leg] = Some(at);
            }
            if lunge > 0.0 || rear > 0.0 {
                // (nose up: about its own right, +x)
                let pitch = Quat::from_axis_angle(p.rot * Vec3::X, -rear);
                p.goal = (p.at + Vec3::Y * lunge, pitch * p.rot);
                p.speed = knob("TOSS_LUNGE_SPEED", TOSS_LUNGE_SPEED);
                p.turn = p.speed;
            }
        }
    }

    /// The toss each step while it swings: let go the step the thing's speed up stops growing (the
    /// swing's fastest, `TOSS_PAST`), or at `TOSS_MOST` s; its front legs' motors back as built.
    fn toss_hold(&mut self, i: usize, act: &mut Act) {
        let elapsed = (self.tick - act.since) as f32 * DT;
        let vy = self.prey_velocity(act.prey).y;
        let most = act.pulls.iter().copied().fold(f32::MIN, f32::max);
        act.pulls.push_back(vy);
        if cfg!(test) && std::env::var_os("MOVES_SAY").is_some() {
            let q = self.spiders[i].spider.joints(&self.world);
            println!(
                "moves: toss {elapsed:.3} s, up {vy:.2} m/s, foot {:.2?}, lift/knee {:.0}/{:.0} and {:.0}/{:.0} degrees, holds {:?}",
                self.foot_local(i, act.legs[0]),
                q[act.legs[0] * 3 + 1].0.to_degrees(),
                q[act.legs[0] * 3 + 2].0.to_degrees(),
                q[act.legs[1 % act.legs.len()] * 3 + 1].0.to_degrees(),
                q[act.legs[1 % act.legs.len()] * 3 + 2].0.to_degrees(),
                act.holds
                    .iter()
                    .map(|h| (h.leg, h.force.round()))
                    .collect::<Vec<_>>()
            );
        }
        // (held by one foot, as a body dragged out of a car is (D-208's sixth addition), its speed
        // up jerks: not let go before `TOSS_ONE_LEAST` s of the swing; let go at the first dip it
        // left at 6 to 12 m/s 0.15 to 0.23 s in, half the tosses, and nobody died of those falls)
        let one = act.holds.len() == 1 && elapsed < knob("TOSS_ONE_LEAST", TOSS_ONE_LEAST);
        let past = !one
            && most > knob("TOSS_LEAST", TOSS_LEAST)
            && vy < most - knob("TOSS_PAST", TOSS_PAST);
        if !(past || elapsed >= knob("TOSS_MOST", TOSS_MOST) || act.holds.is_empty()) {
            return;
        }
        act.note.out = self.prey_speed(act.prey);
        act.note.up = vy;
        act.note.did = !act.holds.is_empty();
        let mass = self.prey_at(act.prey).map_or(0.0, |p| p.1);
        let rose = self.prey_at(act.prey).map_or(0.0, |p| p.0.y - act.from_y);
        println!(
            "play: a spider's toss let go of a {:.0} kg {} at {:.1} m/s ({:.1} up), {:.2} m up from where it took it, {:.2} s into the swing",
            mass,
            match act.prey {
                Prey::Zombie(_) => "zombie",
                Prey::Player(_) => "player",
                Prey::Corpse(_) => "body",
                _ => "thing",
            },
            act.note.out,
            vy,
            rose,
            elapsed
        );
        for h in act.holds.drain(..).collect::<Vec<_>>() {
            self.hold_let_go(&h);
        }
        self.toss_end(i, act);
        act.step = 2;
    }

    /// The toss's swing over: its front legs' pulls let go and their motors as built, its body's
    /// lunge and rear eased back.
    fn toss_end(&mut self, i: usize, act: &Act) {
        let legs = act.legs.clone();
        let s = &mut self.spiders[i];
        for &leg in &legs {
            s.spider.set_leg_motors(&mut self.world, leg, 1.0, 1.0);
        }
        if let Some(p) = s.poise.as_mut() {
            for &leg in &legs {
                p.pull[leg] = None;
            }
            let lunge = knob("TOSS_LUNGE", TOSS_LUNGE);
            let rear = knob("TOSS_REAR", TOSS_REAR).to_radians();
            if lunge > 0.0 || rear > 0.0 {
                let level = Quat::from_axis_angle(p.rot * Vec3::X, rear);
                p.goal = (p.goal.0 - Vec3::Y * lunge, level * p.goal.1);
                p.speed = 0.4;
                p.turn = 0.6;
            }
        }
    }

    /// The car from above (`Kind::Smash`, `Kind::Hurl`): both front feet gripping its roof (or
    /// whatever of its top they met), lifted with its body reared on its gripping feet; clear of the
    /// ground (risen `CAR_CLEAR`), brought down on the one it is after or thrown at them.
    fn car_work(
        &mut self,
        i: usize,
        act: &mut Act,
        elapsed: f32,
        lost: bool,
        prey_at: Vec3,
        mass: f32,
    ) -> Option<(Vec3, f32)> {
        let still = Some((Vec3::ZERO, 0.0));
        let Prey::Car(slot) = act.prey else {
            return None;
        };
        let rose = prey_at.y - act.from_y;
        act.note.rose = act.note.rose.max(rose);
        // (its roof torn off its seam under the lift, held dangling, or a hold lost with the roof
        // gone: the roof let go, the car taken again by its body through the opening)
        let roof_gone = pose(&self.world, self.vehs[slot].built.chassis)
            .is_none_or(|(c, _)| self.car_roof(slot, c).is_none());
        let torn = act.holds.iter().any(|h| self.car_loose_panel(slot, h.body));
        if act.step < 2
            && (torn || (lost && roof_gone))
            && act.note.regrips < knob("REGRIPS", REGRIPS as f32) as u32
        {
            println!(
                "play: a spider's hold on a {:.0} kg car's roof gave (its seam torn, the car risen {:.2} m, the holds {:.1} kN at most): it takes the car again by its body",
                mass,
                act.note.rose,
                act.note.force / 1000.0
            );
            for h in act.holds.drain(..).collect::<Vec<_>>() {
                self.hold_let_go(&h);
            }
            act.note.regrips += 1;
            act.strikes = 0;
            act.step = 0;
            let pitch = knob("CAR_PITCH", CAR_PITCH).to_radians();
            if let Some(p) = self.spiders[i].poise.as_mut() {
                let level = Quat::from_axis_angle(p.goal.1 * Vec3::X, pitch);
                p.goal = (
                    p.goal.0 - Vec3::Y * knob("CAR_REAR", CAR_REAR),
                    level * p.goal.1,
                );
                p.speed = 0.4;
            }
            self.phase(act, Phase::Ready);
            return still;
        }
        if lost && act.holds.is_empty() {
            println!(
                "play: a spider's grip on a {:.0} kg car let go at {:.1} kN; it rose {:.2} m",
                mass,
                act.note.force / 1000.0,
                act.note.rose
            );
            return self.done_work(i, act);
        }
        let fresh = std::mem::take(&mut act.fresh);
        let over = act
            .mark
            .and_then(|m| self.prey_at(m))
            .map(|(m, _)| (m - prey_at).with_y(0.0));
        if let Some(o) = over {
            act.note.over = act.note.over.min(o.length());
        }
        match act.step {
            // (lifted: its feet raised, its body reared on its gripping feet)
            0 => {
                if fresh {
                    for &leg in &act.legs.clone() {
                        let mut local =
                            self.foot_local(i, leg) + Vec3::Y * knob("CAR_LIFT", CAR_LIFT);
                        local.y = local.y.min(1.25);
                        self.poise_raise(i, leg, local, knob("CAR_TIME", CAR_TIME), 0.0);
                    }
                    let pitch = knob("CAR_PITCH", CAR_PITCH).to_radians();
                    if let Some(p) = self.spiders[i].poise.as_mut() {
                        let up = Quat::from_axis_angle(p.rot * Vec3::X, -pitch);
                        p.goal = (p.at + Vec3::Y * knob("CAR_REAR", CAR_REAR), up * p.rot);
                        p.speed = 0.3;
                        p.turn = 0.3;
                    }
                }
                if cfg!(test) && std::env::var_os("MOVES_SAY").is_some() && self.tick % 12 == 0 {
                    let tilt = pose(&self.world, self.vehs[slot].built.chassis)
                        .map_or(0.0, |(_, r)| {
                            (r * Vec3::Y).angle_between(Vec3::Y).to_degrees()
                        });
                    println!(
                        "moves: car lift {elapsed:.2} s, risen {rose:.2} m, tilted {tilt:.0} degrees, holds {:?}",
                        act.holds
                            .iter()
                            .map(|h| (h.leg, h.force.round()))
                            .collect::<Vec<_>>()
                    );
                }
                if elapsed > knob("CAR_TIME", CAR_TIME) + CAR_HOLD {
                    let clear = act.note.rose >= CAR_CLEAR;
                    println!(
                        "play: a spider lifted a {:.0} kg car {:.2} m at most from above, its holds carrying {:.1} kN at most: {}",
                        mass,
                        act.note.rose,
                        act.note.force / 1000.0,
                        if clear { "clear" } else { "not clear" }
                    );
                    if !clear || act.mark.is_none() {
                        return self.done_work(i, act);
                    }
                    act.step = 1;
                    act.since = self.tick;
                    act.fresh = true;
                }
                still
            }
            // (carried over the one it is after on its other legs)
            1 => {
                let near = over.is_none_or(|o| o.length() < knob("CARRY_NEAR", CARRY_NEAR));
                if near || elapsed > knob("CARRY_MOST", CARRY_MOST) || act.kind == Kind::Hurl {
                    act.step = 2;
                    act.since = self.tick;
                    act.fresh = true;
                    return still;
                }
                if cfg!(test) && std::env::var_os("MOVES_SAY").is_some() && self.tick % 12 == 0 {
                    let body = self.spiders[i].spider.torso_state(&self.world).0;
                    let bottom = self.car_bottom(slot);
                    println!(
                        "moves: carry {elapsed:.2} s, over {:.2?}, car middle {:.2} up, bottom {bottom:.2}, body {:.2?} aim {:.2?}",
                        over.map(|o| o.length()),
                        prey_at.y,
                        body,
                        self.spiders[i].poise.as_ref().map(|p| p.at)
                    );
                }
                if let (Some(o), Some(p)) = (over, self.spiders[i].poise.as_mut()) {
                    p.goal = (p.at.with_y(p.goal.0.y) + o.clamp_length_max(0.3), p.goal.1);
                    p.speed = 0.4;
                }
                still
            }
            _ => {
                let aim = self.mark_way(i, act).unwrap_or(Vec3::Z);
                let dur = if act.kind == Kind::Smash {
                    CAR_SMASH_TIME
                } else {
                    CAR_HURL_TIME
                };
                if fresh {
                    for &leg in &act.legs.clone() {
                        let s = Self::leg_side(leg);
                        let here = self.foot_local(i, leg);
                        if act.kind == Kind::Smash {
                            // (brought straight down on them as hard as its legs drive: aimed far
                            // under the ground, its body levelled and dropped with it)
                            let down = here.with_y(here.y - 4.0);
                            if let Some(p) = self.spiders[i].poise.as_mut() {
                                p.pull[leg] = Some(down);
                            }
                        } else {
                            // (swung at them, up and out)
                            let to = Vec3::new(aim.x * 2.0 + s * 0.35, 1.2, (aim.z * 2.2).max(1.4));
                            self.poise_raise(i, leg, to, dur, 0.0);
                        }
                    }
                    let pitch = knob("CAR_PITCH", CAR_PITCH).to_radians();
                    if act.kind == Kind::Smash
                        && let Some(p) = self.spiders[i].poise.as_mut()
                    {
                        let level = Quat::from_axis_angle(p.goal.1 * Vec3::X, pitch);
                        p.goal = (
                            p.goal.0 - Vec3::Y * knob("CAR_REAR", CAR_REAR),
                            level * p.goal.1,
                        );
                        p.speed = 2.0;
                        p.turn = 2.0;
                    }
                }
                // (the car's fall stopped (it met them or the ground): let go there)
                let vy = self.prey_velocity(act.prey).y;
                act.note.up = act.note.up.min(vy);
                let stopped =
                    act.kind == Kind::Smash && act.note.up < -2.0 && vy > act.note.up * 0.5;
                if elapsed >= dur || stopped {
                    if let Some(p) = self.spiders[i].poise.as_mut() {
                        for &leg in &act.legs {
                            p.pull[leg] = None;
                        }
                    }
                    act.note.out = self.prey_speed(act.prey);
                    act.note.did = true;
                    println!(
                        "play: a spider's {} let go of a {:.0} kg car at {:.1} m/s (down at {:.1} at most), its middle {:.2} m from the one it is after",
                        act.kind.word(),
                        mass,
                        act.note.out,
                        -act.note.up,
                        over.map_or(f32::NAN, |o| o.length())
                    );
                    return self.done_work(i, act);
                }
                still
            }
        }
    }

    /// Where spider `i` stands for car `slot` (`mark` the one it is after) and the way it faces: square
    /// to the car's side away from them (the side it is on, with nobody), `CAR_GO_AT` from its
    /// middle. From the car's other side it goes round wide (`ROUND_CLEAR` m clear of the car's plan,
    /// its chassis and every panel as built, the tear's way round, D-208): out from the car's side
    /// first if it is close, then along past the nearer end, then round to the stand's side.
    fn car_stand(&self, slot: usize, mark: Option<Prey>, pos: Vec3) -> Option<(Vec3, Vec3, bool)> {
        let v = self.vehs.get(slot)?;
        let (c, r) = pose(&self.world, v.built.chassis)?;
        let side = (r * Vec3::X).with_y(0.0).normalize_or(Vec3::X);
        let along = (r * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
        let s = match mark.and_then(|m| self.prey_at(m)) {
            Some((m, _)) if (m - c).dot(side) > 0.0 => -1.0,
            Some(_) => 1.0,
            None if (pos - c).dot(side) >= 0.0 => 1.0,
            None => -1.0,
        };
        let facing = -side * s;
        let stand = (c + side * s * knob("CAR_GO_AT", CAR_GO_AT)).with_y(pos.y);
        // (the car's plan, half its width and length)
        let mut half = Vec3::from(v.file.chassis.size) / 2.0;
        for p in &v.file.panels {
            half = half.max(Vec3::from(p.at).abs() + Vec3::from(p.size) / 2.0);
        }
        let clear = knob("ROUND_CLEAR", ROUND_CLEAR);
        let (w, l) = (half.x + clear, half.z + clear);
        let d = (pos - c).with_y(0.0);
        let (x, z) = (d.dot(side), d.dot(along));
        // (on the stand's side, or as good as: straight there)
        if x * s > half.x + 0.5 {
            return Some((stand, facing, true));
        }
        let e = if z >= 0.0 { 1.0 } else { -1.0 };
        let at = |x: f32, z: f32| (c + side * x + along * z).with_y(pos.y);
        let way = if z.abs() < l - 0.3 {
            if x.abs() < w - 0.3 {
                // (close beside it: out from its side first)
                at(x.signum() * w, z)
            } else {
                // (out beside it: along past its nearer end)
                at(x.signum() * w, e * l)
            }
        } else {
            // (past its end: round to the stand's side)
            at(s * w, e * l)
        };
        Some((way, facing, false))
    }

    /// Whether `b` is a rigid part of car `slot`: its floor, or a panel welded fast to it (no hinge,
    /// pin, slide or spring, not glass or a lamp).
    fn car_rigid(&self, slot: usize, b: BodyId) -> bool {
        let Some(v) = self.vehs.get(slot) else {
            return false;
        };
        if v.built.chassis == b {
            return true;
        }
        v.built.panels.iter().any(|p| {
            p.body == b
                && p.weld.is_some()
                && !p.id.contains("glass")
                && !p.id.contains("window")
                && !p.id.contains("light")
                && v.file
                    .panels
                    .iter()
                    .find(|s| s.id == p.id)
                    .is_some_and(|s| {
                        s.hinge.is_none()
                            && s.pin.is_none()
                            && s.slide.is_none()
                            && s.sprung.is_none()
                            && s.on.is_none()
                    })
        })
    }

    /// Car `slot`'s half width across its sides (m: its floor's and its sides' panels).
    fn car_half_width(&self, slot: usize) -> f32 {
        self.vehs.get(slot).map_or(0.8, |v| {
            v.file
                .panels
                .iter()
                .filter(|p| p.id.starts_with("side") || p.id.starts_with("door"))
                .map(|p| p.at[0].abs() + p.size[0] / 2.0)
                .fold(v.file.chassis.size[0] / 2.0, f32::max)
        })
    }

    /// Car `slot`'s roll now (degrees) toward `way` (level): how far its up leans that way.
    fn car_roll(&self, slot: usize, way: Vec3) -> Option<f32> {
        let (_, r) = pose(&self.world, self.vehs.get(slot)?.built.chassis)?;
        let up = r * Vec3::Y;
        Some(up.dot(way).atan2(up.y).to_degrees())
    }

    /// Whether someone at `at` stands where car `slot` flipped over its side would come down on them:
    /// within `FLIP_REACH` m of its side, no further along it than its ends, the car on its wheels.
    fn flip_fits(&self, slot: usize, at: Vec3) -> bool {
        let Some(v) = self.vehs.get(slot) else {
            return false;
        };
        let Some((c, r)) = pose(&self.world, v.built.chassis) else {
            return false;
        };
        if (r * Vec3::Y).y < 0.85 {
            return false;
        }
        let side = (r * Vec3::X).with_y(0.0).normalize_or(Vec3::X);
        let along = (r * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
        let d = at - c;
        let off = d.dot(side).abs() - self.car_half_width(slot);
        let long = v.file.chassis.size[2] / 2.0 + 0.6;
        off > -0.3 && off < knob("FLIP_REACH", FLIP_REACH) && d.dot(along).abs() < long
    }

    /// An empty car someone at `at` stands beside, that flipped would come down on them (its slot).
    fn flip_car_near(&self, at: Vec3) -> Option<usize> {
        (0..self.vehs.len())
            .filter(|&s| !self.peopled(s) && self.vehs[s].file.chassis.hull.is_none())
            .filter(|&s| self.flip_fits(s, at))
            .filter_map(|s| {
                let (c, _) = pose(&self.world, self.vehs[s].built.chassis)?;
                Some((s, (c - at).with_y(0.0).length()))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|c| c.0)
    }

    /// Where spider `i`'s front feet strike car `slot` to flip it (its body at `at` turned `rot`): the
    /// car's near side at its sill, `FLIP_SPREAD` of its floor's length either way of its centre of
    /// mass and no nearer its wheels than 0.15 m; the first for the foot on its +x side.
    fn flip_grip_points(&self, slot: usize, at: Vec3, rot: Quat) -> Option<[Vec3; 2]> {
        let v = self.vehs.get(slot)?;
        let (c, r) = pose(&self.world, v.built.chassis)?;
        let com = self.car_com(slot)?;
        let side = r * Vec3::X;
        let near = if (at - c).dot(side) >= 0.0 {
            side
        } else {
            -side
        };
        // (under its floor's edge, in from the side: its doors hang on hinges and swing open, so the
        // feet go for the floor itself)
        let sill = c + near * (v.file.chassis.size[0] / 2.0 - knob("FLIP_IN", FLIP_IN))
            - r * Vec3::Y * (v.file.chassis.size[1] / 2.0 - knob("FLIP_LOW", FLIP_LOW));
        let mut along = r * Vec3::Z;
        if along.dot(rot * Vec3::X) < 0.0 {
            along = -along;
        }
        // (between its wheels: a foot struck at a wheel shoves the car away and holds nothing)
        let m = (com - c).dot(along);
        let k = knob("FLIP_SPREAD", FLIP_SPREAD) * v.file.chassis.size[2];
        let w = &v.file.wheels;
        let most = (w.wheelbase / 2.0 - w.radius - 0.15).max(0.2);
        Some([
            sill + along * (m + k).clamp(-most, most),
            sill + along * (m - k).clamp(-most, most),
        ])
    }

    /// The car flipped (`Kind::Flip`) once its feet hold its near sill: each held foot led round the
    /// line its far wheels stand on `FLIP_LEAD` degrees ahead of where it is, its body lunging after
    /// it, until the car has rolled `FLIP_LET` degrees; then let go, its weight taking it over.
    fn flip_work(
        &mut self,
        i: usize,
        act: &mut Act,
        elapsed: f32,
        lost: bool,
        mass: f32,
    ) -> Option<(Vec3, f32)> {
        let still = Some((Vec3::ZERO, 0.0));
        let Prey::Car(slot) = act.prey else {
            return None;
        };
        let (c, r) = pose(&self.world, self.vehs.get(slot)?.built.chassis)?;
        if std::mem::take(&mut act.fresh) {
            // (the way it rolls, from its body across the car, and the line it rolls over)
            let at = self.spiders[i].poise.as_ref().map_or(c, |p| p.at);
            let side = (r * Vec3::X).with_y(0.0).normalize_or(Vec3::X);
            let away = if (c - at).dot(side) >= 0.0 {
                side
            } else {
                -side
            };
            let w = &self.vehs[slot].file.wheels;
            let pivot = (c + away * (w.track / 2.0 + w.width / 2.0)).with_y(self.floor_under(c));
            act.car_way = away;
            act.pivot = r.inverse() * (pivot - c);
            // (its front legs' lift and knee no stronger than lifting that car's side needs: at their
            // full torque they hoisted the whole car off its far wheels and over onto itself)
            let torque = (knob("FLIP_TORQUE", FLIP_TORQUE) * mass / 1000.0).clamp(0.05, 1.0);
            for &leg in &act.legs {
                let sp = &self.spiders[i];
                sp.spider.set_leg_motors(&mut self.world, leg, 1.0, torque);
            }
            // (its body lunging after the car, reared and pitched nose up on its other legs: the
            // feet 2 m ahead of it rise with the turn, as the toss's do)
            if let Some(p) = self.spiders[i].poise.as_mut() {
                let up = Quat::from_axis_angle(
                    p.rot * Vec3::X,
                    -knob("FLIP_PITCH", FLIP_PITCH).to_radians(),
                );
                p.goal = (
                    p.at + p.rot * Vec3::Z * knob("FLIP_LUNGE", FLIP_LUNGE)
                        + Vec3::Y * knob("FLIP_REAR", FLIP_REAR),
                    up * p.rot,
                );
                p.speed = 0.5;
                p.turn = 0.5;
            }
        }
        let away = act.car_way;
        let roll = self.car_roll(slot, away).unwrap_or(0.0);
        act.note.roll = act.note.roll.max(roll);
        act.note.rose = act.note.rose.max(roll);
        if lost && act.holds.is_empty() {
            println!(
                "play: a spider's grip on a {:.0} kg car let go at {:.1} kN; it had rolled {:.0} degrees",
                mass,
                act.note.force / 1000.0,
                act.note.roll
            );
            return self.done_work(i, act);
        }
        let pivot = c + r * act.pivot;
        let axis = Vec3::Y.cross(away).normalize_or_zero();
        let turn = Quat::from_axis_angle(axis, knob("FLIP_LEAD", FLIP_LEAD).to_radians());
        let feet = self.spiders[i].spider.feet(&self.world);
        if cfg!(test) && std::env::var_os("MOVES_FLIP_SAY").is_some() && self.tick % 6 == 0 {
            let p = self.spiders[i].poise.as_ref();
            let body = self.spiders[i].spider.torso_state(&self.world).0;
            let over = self.car_com(slot).map_or(0.0, |m| (m - pivot).dot(away));
            println!(
                "flip {elapsed:.2} s: rolled {roll:.0}, com to pivot {over:.2}, body {:.2?} sank {:.2}, feet {:?}, pulls {:?}, holds {:?}",
                p.map(|p| p.rot.inverse() * (body - p.at)),
                p.map_or(0.0, |p| p.at.y - body.y),
                act.legs
                    .iter()
                    .map(|&l| (self.foot_local(i, l) * 100.0).round() / 100.0)
                    .collect::<Vec<_>>(),
                p.map(|p| act
                    .legs
                    .iter()
                    .map(|&l| p.pull[l].map(|x| (x * 100.0).round() / 100.0))
                    .collect::<Vec<_>>()),
                act.holds
                    .iter()
                    .map(|h| (h.leg, (h.force / 100.0).round() / 10.0))
                    .collect::<Vec<_>>()
            );
        }
        if cfg!(test) && std::env::var_os("MOVES_SAY").is_some() && self.tick % 3 == 0 {
            let p = self.spiders[i].poise.as_ref();
            let body = self.spiders[i].spider.torso_state(&self.world).0;
            println!(
                "moves: flip {elapsed:.2} s, rolled {roll:.0} degrees, car at {c:.2?} pivot {pivot:.2?}, body {body:.2?} aim {:.2?}, holds {:?}, feet {:?}, pulls {:?}",
                p.map(|p| p.at),
                act.holds
                    .iter()
                    .map(|h| (
                        h.leg,
                        h.force.round(),
                        (h.way * 100.0).round() / 100.0,
                        self.vehs[slot]
                            .built
                            .panels
                            .iter()
                            .find(|x| x.body == h.body)
                            .map_or("body", |x| x.id.as_str())
                    ))
                    .collect::<Vec<_>>(),
                act.legs.iter().map(|&l| feet[l]).collect::<Vec<_>>(),
                p.map(|p| act
                    .legs
                    .iter()
                    .map(|&l| p.pull[l].map(|x| p.at + p.rot * x))
                    .collect::<Vec<_>>())
            );
        }
        // (its centre of mass over the line it rolls over: its own weight takes it on from there)
        let over = self
            .car_com(slot)
            .map_or(f32::NEG_INFINITY, |m| (m - pivot).dot(away));
        let tipped = over > -knob("FLIP_PAST", FLIP_PAST);
        // (over, shoved on `FLIP_SHOVE` s more, its feet driven up and on toward them)
        if tipped && act.step == 0 {
            act.step = 1;
            act.since = self.tick;
        }
        let shoved =
            act.step == 1 && (self.tick - act.since) as f32 * DT >= knob("FLIP_SHOVE", FLIP_SHOVE);
        if shoved
            || (act.step == 0 && roll >= knob("FLIP_LET", FLIP_LET))
            || elapsed > knob("FLIP_MOST", FLIP_MOST)
        {
            let tipped = tipped || act.step == 1;
            if let Some(p) = self.spiders[i].poise.as_mut() {
                for &leg in &act.legs {
                    p.pull[leg] = None;
                }
            }
            act.note.did = tipped || roll >= knob("FLIP_LET", FLIP_LET);
            act.note.out = self.prey_speed(act.prey);
            println!(
                "play: a spider's car flip let go of a {:.0} kg car rolled {:.0} degrees ({}) after {:.2} s, the holds {:.1} kN at most",
                mass,
                roll,
                if tipped {
                    "over its far wheels"
                } else {
                    "not over"
                },
                elapsed,
                act.note.force / 1000.0
            );
            return self.done_work(i, act);
        }
        // (high in its roll and not yet over, shoved on toward them as well as up: a sedan held at
        // about 70 degrees fell back)
        let (up, out) = if act.step == 1 {
            (
                knob("FLIP_UP", FLIP_UP),
                knob("FLIP_SHOVE_OUT", FLIP_SHOVE_OUT),
            )
        } else if roll > knob("FLIP_LATE", FLIP_LATE) {
            (
                knob("FLIP_UP", FLIP_UP),
                knob("FLIP_LATE_OUT", FLIP_LATE_OUT),
            )
        } else {
            (knob("FLIP_UP", FLIP_UP), knob("FLIP_OUT", FLIP_OUT))
        };
        if let Some(p) = self.spiders[i].poise.as_mut() {
            for h in &act.holds {
                let f = feet[h.leg];
                // (straight up from where the foot is, the car free to take it round its far
                // wheels: led round that line instead it was shoved sideways off its wheels)
                let to = if up > 0.0 {
                    f + Vec3::Y * up + away * out
                } else {
                    pivot + turn * (f - pivot)
                };
                // (in the frame its legs aim from, the body's lag included, so the foot aims at
                // that point of the world and not one dragged with its trim)
                let aim_rot = Quat::from_scaled_axis(p.trim_turn) * p.rot;
                p.pull[h.leg] = Some(aim_rot.inverse() * (to - (p.at + p.trim)));
            }
        }
        still
    }

    /// The lowest point of car `slot`'s body's box (m, for the measure's lines).
    fn car_bottom(&self, slot: usize) -> f32 {
        let Some(v) = self.vehs.get(slot) else {
            return f32::NAN;
        };
        let Some((c, r)) = pose(&self.world, v.built.chassis) else {
            return f32::NAN;
        };
        let h = Vec3::from(v.file.chassis.size) / 2.0;
        let mut low = f32::INFINITY;
        for k in 0..8 {
            let corner = Vec3::new(
                if k & 1 == 0 { -h.x } else { h.x },
                if k & 2 == 0 { -h.y } else { h.y },
                if k & 4 == 0 { -h.z } else { h.z },
            );
            low = low.min((c + r * corner).y);
        }
        low
    }

    /// Whether `body` is one of car `slot`'s panels come off it (a roof torn from its seam).
    fn car_loose_panel(&self, slot: usize, body: BodyId) -> bool {
        self.vehs.get(slot).is_some_and(|v| {
            v.built
                .panels
                .iter()
                .any(|p| p.body == body && p.weld.is_none())
        })
    }

    /// Car `slot`'s centre of mass (its body's and every panel's still on it).
    fn car_com(&self, slot: usize) -> Option<Vec3> {
        let v = self.vehs.get(slot)?;
        let mut sum = Vec3::ZERO;
        let mut m = 0.0;
        for b in std::iter::once(v.built.chassis).chain(
            v.built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .map(|p| p.body),
        ) {
            if let Ok(x) = self.world.body(b) {
                let mb = x.mass().unwrap_or(0.0);
                let c = x.center_of_mass();
                sum += Vec3::new(c.x as f32, c.y as f32, c.z as f32) * mb;
                m += mb;
            }
        }
        (m > 0.0).then(|| sum / m)
    }

    /// Where spider `i`'s front feet take car `slot` from above (its frame turned `rot`): on its top
    /// (`car_top`: its roof while it is on, else its body) straight over its centre of mass,
    /// `CAR_SPREAD` m either way along the car; the first for the foot on its +x side.
    fn car_grip_points(&self, slot: usize, rot: Quat) -> Option<[Vec3; 2]> {
        let v = self.vehs.get(slot)?;
        let (_, r) = pose(&self.world, v.built.chassis)?;
        let top = self.car_top(slot)?;
        let com = self.car_com(slot)?;
        let up = r * Vec3::Y;
        let over = com + up * (top - com).dot(up);
        let mut along = r * Vec3::Z;
        if along.dot(rot * Vec3::X) < 0.0 {
            along = -along;
        }
        let k = knob("CAR_SPREAD", CAR_SPREAD);
        // (`MOVEK_CAR_ACROSS`, a measure's: one foot over its near side, the other over its far
        // side, the line between its holds along the spider's own way, so the lift's pull toward it
        // does not swing the car about that line)
        let across = knob("CAR_ACROSS", 0.0);
        if across > 0.0 {
            let mut side = r * Vec3::X;
            if side.dot(rot * Vec3::Z) < 0.0 {
                side = -side;
            }
            return Some([over - side * across, over + side * across]);
        }
        Some([over + along * k, over - along * k])
    }

    /// What of car `slot` a foot from above takes hold of: its roof while it is on, else its body.
    fn car_hold_body(&self, slot: usize) -> Option<BodyId> {
        let v = self.vehs.get(slot)?;
        let (c, _) = pose(&self.world, v.built.chassis)?;
        Some(match self.car_roof(slot, c) {
            Some(k) => v.built.panels[k].body,
            None => v.built.chassis,
        })
    }

    /// Car `slot`'s top: its roof panel's top middle while it is on, else its body's top.
    fn car_top(&self, slot: usize) -> Option<Vec3> {
        let v = self.vehs.get(slot)?;
        let (c, r) = pose(&self.world, v.built.chassis)?;
        if let Some(k) = self.car_roof(slot, c) {
            let p = &v.built.panels[k];
            let spec = v.file.panels.iter().find(|s| s.id == p.id)?;
            let (rp, rr) = pose(&self.world, p.body)?;
            return Some(rp + rr * Vec3::Y * (spec.size[1] / 2.0));
        }
        Some(c + r * Vec3::Y * (v.file.chassis.size[1] / 2.0))
    }

    /// The way (its own frame, across the ground) to what a thrown or swung thing goes at.
    fn mark_way(&self, i: usize, act: &Act) -> Option<Vec3> {
        let (at, _) = self.prey_at(act.mark?)?;
        let p = self.spiders[i].poise.as_ref()?;
        Some(
            (p.rot.inverse() * (at - p.at))
                .with_y(0.0)
                .normalize_or_zero(),
        )
    }

    /// A prey's velocity now (its middle).
    fn prey_velocity(&self, prey: Prey) -> Vec3 {
        let b = match prey {
            Prey::Thing(b) => Some(b),
            Prey::Zombie(_) | Prey::Corpse(_) => self.prey_body(prey).map(|b| b.parts[h::PELVIS]),
            Prey::Player(id) => self
                .move_player(id)
                .and_then(|k| match self.players[k].mode {
                    Mode::Thrown { body, .. } => Some(body),
                    _ => None,
                }),
            Prey::Car(s) => self.vehs.get(s).map(|v| v.built.chassis),
        };
        b.and_then(|b| self.world.body(b).ok())
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()))
    }

    /// How fast a prey moves now (its middle, m/s).
    fn prey_speed(&self, prey: Prey) -> f32 {
        let b = match prey {
            Prey::Thing(b) => Some(b),
            Prey::Zombie(_) | Prey::Corpse(_) => self.prey_body(prey).map(|b| b.parts[h::PELVIS]),
            Prey::Player(id) => self
                .move_player(id)
                .and_then(|k| match self.players[k].mode {
                    Mode::Thrown { body, .. } => Some(body),
                    _ => None,
                }),
            Prey::Car(s) => self.vehs.get(s).map(|v| v.built.chassis),
        };
        b.and_then(|b| self.world.body(b).ok())
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length())
    }

    /// The work over: holds let go, its feet down.
    fn done_work(&mut self, i: usize, act: &mut Act) -> Option<(Vec3, f32)> {
        for h in act.holds.drain(..).collect::<Vec<_>>() {
            self.hold_let_go(&h);
        }
        let b = self.spiders[i].spider.build;
        for &leg in &act.legs {
            let to = b.rest_foot(leg) + Vec3::Y * 0.4;
            self.poise_raise(i, leg, to, DOWN_TIME, 0.0);
        }
        self.phase(act, Phase::Down);
        Some((Vec3::ZERO, 0.0))
    }

    /// The move given up.
    fn move_give_up(&mut self, i: usize, act: &mut Act) -> Option<(Vec3, f32)> {
        println!(
            "play: a spider gave up its {} after {} strikes",
            act.kind.word(),
            act.strikes
        );
        if let Prey::Thing(b) = act.prey {
            self.spiders[i]
                .moves
                .left
                .push((b, self.tick + (LEAVE_FOR / DT) as u64));
        }
        None
    }

    /// The rip (`Kind::Rip`): the high foot drawn up, the low one down, until the body gives; then
    /// each half flung out its own way.
    fn rip_apart(&mut self, i: usize, act: &mut Act, elapsed: f32) -> Option<(Vec3, f32)> {
        let still = Some((Vec3::ZERO, 0.0));
        let tick_one = std::mem::take(&mut act.fresh);
        let (hi, lo) = (act.legs[0], act.legs[1]);
        match act.step {
            0 => {
                if act.holds.len() < 2 {
                    // (a foot torn off its hold: again, or done)
                    act.strikes += 1;
                    for h in act.holds.drain(..).collect::<Vec<_>>() {
                        self.hold_let_go(&h);
                    }
                    if act.strikes >= RIP_TRIES + STRIKES {
                        return None;
                    }
                    self.phase(act, Phase::Ready);
                    return still;
                }
                if tick_one {
                    let sh = Self::leg_side(hi);
                    let sl = Self::leg_side(lo);
                    self.poise_raise(
                        i,
                        hi,
                        Vec3::new(RIP_HIGH.x * sh, RIP_HIGH.y, RIP_HIGH.z),
                        knob("RIP_RAMP", RIP_RAMP),
                        0.0,
                    );
                    self.poise_raise(
                        i,
                        lo,
                        Vec3::new(RIP_LOW.x * sl, RIP_LOW.y, RIP_LOW.z),
                        knob("RIP_RAMP", RIP_RAMP),
                        0.0,
                    );
                    // (and its body reared up and back from the prey on its other feet, the high
                    // foot's pull the stronger for it, the low foot pressing the bottom half down)
                    if let Some(p) = self.spiders[i].poise.as_mut() {
                        let away = p.rot * Vec3::new(-sh, 0.0, 0.0);
                        p.goal = (
                            p.at + Vec3::Y * knob("RIP_REAR", RIP_REAR)
                                + away * knob("RIP_BACK", RIP_BACK),
                            p.rot,
                        );
                        p.speed = 0.4;
                    }
                }
                // (what passes through the waist: the high hold's pull along the line from the
                // low hold to it, less the top half's own weight, while the low foot holds the
                // bottom half down; the ground under it bears what the low foot does not)
                let (Some(&a), Some(&b)) = (
                    act.holds.iter().find(|h| h.leg == hi),
                    act.holds.iter().find(|h| h.leg == lo),
                ) else {
                    return still;
                };
                let (pa, pb) = (
                    pose(&self.world, a.body).map_or(Vec3::ZERO, |p| p.0),
                    pose(&self.world, b.body).map_or(Vec3::ZERO, |p| p.0),
                );
                let line = (pa - pb).normalize_or_zero();
                let top = self.tear_rating(act.prey) * DT / GIB_DV;
                let pull = (a.force * a.way.dot(line) - top * 9.81 * line.y.max(0.0)).max(0.0);
                act.pulls.push_back(pull);
                if act.pulls.len() > TEAR_WINDOW {
                    act.pulls.pop_front();
                }
                let mean = act.pulls.iter().sum::<f32>() / act.pulls.len() as f32;
                if cfg!(test) && std::env::var_os("MOVES_SAY").is_some() && self.tick % 6 == 0 {
                    let feet = self.spiders[i].spider.feet(&self.world);
                    println!(
                        "moves: rip {elapsed:.2} s parts {:?} {:?}, forces {:.0} {:.0} N, way·line {:.2} {:.2}, feet to holds {:.2} {:.2} m, chest-pelvis {:.2} m, pull {pull:.0} mean {mean:.0} N",
                        a.part,
                        b.part,
                        a.force,
                        b.force,
                        a.way.dot(line),
                        b.way.dot(-line),
                        feet[a.leg].distance(pa),
                        feet[b.leg].distance(pb),
                        pa.distance(pb)
                    );
                }
                act.note.tension = act.note.tension.max(mean);
                let rating = self.tear_rating(act.prey);
                act.note.rating = rating;
                if act.pulls.len() == TEAR_WINDOW && mean >= rating {
                    println!(
                        "play: a spider's pull carried {:.1} kN between its feet ({:.1} kN tears it): torn in two",
                        mean / 1000.0,
                        rating / 1000.0
                    );
                    if self.tear_in_two(i, act).is_some() {
                        act.note.did = true;
                        act.step = 1;
                        act.since = self.tick;
                        act.fresh = true;
                        return still;
                    }
                }
                if elapsed > RIP_MOST {
                    act.strikes += 1;
                    println!(
                        "play: a spider's rip held: its pull carried {:.1} kN at most of the {:.1} kN that tears it",
                        act.note.tension / 1000.0,
                        rating / 1000.0
                    );
                    if act.strikes >= RIP_TRIES {
                        return self.done_work(i, act);
                    }
                    act.since = self.tick;
                    act.fresh = true;
                }
                still
            }
            1 => {
                if tick_one {
                    let sh = Self::leg_side(hi);
                    let sl = Self::leg_side(lo);
                    self.poise_raise(
                        i,
                        hi,
                        Vec3::new(HALF_HIGH.x * sh, HALF_HIGH.y, HALF_HIGH.z),
                        FLING_TIME,
                        0.0,
                    );
                    self.poise_raise(
                        i,
                        lo,
                        Vec3::new(HALF_LOW.x * sl, HALF_LOW.y, HALF_LOW.z),
                        FLING_TIME,
                        0.0,
                    );
                }
                if elapsed >= FLING_TIME {
                    let outs: Vec<f32> = act
                        .holds
                        .iter()
                        .map(|h| {
                            self.world
                                .body(h.body)
                                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length())
                        })
                        .collect();
                    act.note.out = outs.iter().copied().fold(0.0, f32::max);
                    println!("play: a spider flung the halves at {outs:.1?} m/s");
                    return self.done_work(i, act);
                }
                still
            }
            _ => self.done_work(i, act),
        }
    }

    /// What tears a body in two at its waist (N): the force D-21's gib jolt puts on the half the
    /// pull takes away, `GIB_DV` m/s in one tick on the mass from the abdomen up.
    pub(crate) fn tear_rating(&self, prey: Prey) -> f32 {
        let Some(body) = self.prey_body(prey) else {
            return f32::INFINITY;
        };
        let top = [
            h::ABDOMEN,
            h::CHEST,
            h::HEAD,
            h::UPPER_ARM_L,
            h::FOREARM_L,
            h::UPPER_ARM_R,
            h::FOREARM_R,
        ];
        let m: f32 = top
            .iter()
            .filter(|&&p| p < body.parts.len() && !body.spec.parts[p].cut)
            .filter_map(|&p| self.world.body(body.parts[p]).ok().and_then(|b| b.mass()))
            .sum();
        m * GIB_DV / DT
    }

    /// The prey's body torn in two at the waist: a zombie cut through its abdomen by D-199's rules,
    /// a dead player's body parted at the joint between its pelvis and its abdomen. The holds taken
    /// again on the new bodies (each on its own half).
    fn tear_in_two(&mut self, i: usize, act: &mut Act) -> Option<()> {
        let parts: Vec<Option<usize>> = act.holds.iter().map(|h| h.part).collect();
        match act.prey {
            Prey::Zombie(serial) => {
                let z = self.zombie_by_serial(serial)?;
                let (c, r) = pose(&self.world, self.zombies[z].body.parts[h::ABDOMEN])?;
                let blade = crate::slice::Blade {
                    at: c,
                    normal: Some((r * Vec3::Y).normalize_or_zero()),
                };
                let up = r * Vec3::Y;
                let e = self.cut_news(&self.zombies[z].body, h::ABDOMEN, c, up, None);
                if !self.slice_zombie(z, h::ABDOMEN, blade, up, None).ok()? {
                    return None;
                }
                self.event("cut", c, e);
                self.zombies[z].writhes = true;
            }
            Prey::Corpse(_) => {
                let c = self
                    .corpses
                    .iter()
                    .position(|b| act.holds.iter().any(|h| b.parts.contains(&h.body)))?;
                let at = pose(&self.world, self.corpses[c].parts[h::ABDOMEN])?.0;
                let e = self.cut_news(&self.corpses[c], h::ABDOMEN, at, Vec3::Y, None);
                self.part_corpse_at_waist(c).ok()?;
                self.event("cut", at, e);
            }
            _ => return None,
        }
        // (the holds onto the new bodies: each on its part again, at the same point of it)
        let mut holds = Vec::new();
        for (h, part) in act
            .holds
            .drain(..)
            .collect::<Vec<_>>()
            .into_iter()
            .zip(parts)
        {
            let Some(part) = part else {
                continue;
            };
            let body = match act.prey {
                Prey::Zombie(s) => self.zombie_by_serial(s).and_then(|z| {
                    let zb = &self.zombies[z].body;
                    (!zb.spec.parts[part].cut).then(|| zb.parts[part])
                }),
                _ => None,
            }
            .or_else(|| {
                self.pieces
                    .iter()
                    .chain(self.corpses.iter())
                    .rev()
                    .find(|b| !b.spec.parts[part].cut && self.world.body(b.parts[part]).is_ok())
                    .map(|b| b.parts[part])
            });
            if let Some(b) = body {
                let mut h = h;
                h.body = b;
                h.close = HALF_CLOSE;
                self.reanchor(i, &mut h);
                holds.push(h);
            }
        }
        act.holds = holds;
        Some(())
    }

    /// Dead player's body `c` parted at its waist (the joint between its pelvis and its abdomen):
    /// its top half (the abdomen and all above it) falls as a piece, the pelvis and legs stay.
    fn part_corpse_at_waist(&mut self, c: usize) -> Result<(), Box<dyn std::error::Error>> {
        let old_spec = self.corpses[c].spec.clone();
        let above = |mut i: usize| loop {
            if i == h::ABDOMEN {
                return true;
            }
            match h::PARTS[i].parent {
                Some(p) => i = p as usize,
                None => return false,
            }
        };
        let lost: Vec<usize> = (0..h::PART_COUNT)
            .filter(|&i| above(i) && !old_spec.parts[i].cut)
            .collect();
        let mut spec = (*old_spec).clone();
        let names: Vec<&str> = lost.iter().map(|&i| h::PARTS[i].name).collect();
        spec.cut(&names)?;
        let old_parts = self.corpses[c].parts.clone();
        let (body, fallen) = cut_body(&mut self.world, &self.corpses[c], Arc::new(spec), &lost)?;
        for (i, &from) in old_parts.iter().enumerate() {
            let to = if lost.contains(&i) {
                fallen
                    .iter()
                    .find(|f| !f.spec.parts[i].cut)
                    .map(|f| f.parts[i])
            } else {
                Some(body.parts[i])
            };
            if let (Some(to), Some(o)) = (
                to,
                self.objs
                    .iter_mut()
                    .find(|o| o.alive && o.body == Some(from)),
            ) {
                o.body = Some(to);
            }
        }
        self.gore.rebuilt(&old_parts, &body.parts);
        self.corpses[c] = body;
        self.pieces.extend(fallen);
        Ok(())
    }

    /// The slam (`Kind::Slam`): up and down on the ground again and again; each landing judged by
    /// the gore's rules with the slammed body as what meets it: a part jolted more than `GIB_DV` in
    /// a tick with the body coming down faster than `GIB_THROWN_SPEED` (D-21's thrown thing) and it
    /// comes apart; slower, faster than D-88's `CAR_LIMB_KMH`, the limb jolted more than
    /// `CAR_LIMB_DV` comes off. A player's thrown body dies of a hard landing as a fall's
    /// (`thrown_landings`), and its body is slammed on.
    fn slam(
        &mut self,
        i: usize,
        act: &mut Act,
        elapsed: f32,
        prey_at: Vec3,
    ) -> Option<(Vec3, f32)> {
        let still = Some((Vec3::ZERO, 0.0));
        let first = act.legs[0];
        let s = Self::leg_side(first);
        let side = |v: Vec3| Vec3::new(v.x * s, v.y, v.z);
        if act.holds.is_empty() {
            return self.done_work(i, act);
        }
        // (each landing, judged)
        self.slam_landing(act);
        if act.note.did {
            return self.done_work(i, act);
        }
        // (after a drag: first backed clear of the car on its other legs, its holding foot kept
        // where it is, turned along the car)
        if let Some((car, out)) = act.clear_of
            && !act.cleared
        {
            if std::mem::take(&mut act.fresh) {
                let here = self.foot_local(i, first);
                self.poise_raise(i, first, here, 0.1, 0.0);
                let mut keep = [false; lab::spider::LEGS];
                keep[first] = true;
                if let Some(p) = self.spiders[i].poise.as_mut() {
                    let facing = (p.rot * Vec3::Z).with_y(0.0).normalize_or_zero();
                    // (square to the way out, the nearer of its two ways)
                    let along = Vec3::new(-out.z, 0.0, out.x);
                    let along = if facing.dot(along) >= 0.0 {
                        along
                    } else {
                        -along
                    };
                    let turn = (facing.x * along.z - facing.z * along.x)
                        .atan2(facing.dot(along))
                        .clamp(-SLAM_TURN_MOST, SLAM_TURN_MOST);
                    p.speed = knob("SLAM_BACK_SPEED", SLAM_BACK_SPEED);
                    p.goal = (
                        p.at + out * knob("SLAM_CLEAR", SLAM_CLEAR),
                        Quat::from_rotation_y(-turn * knob("SLAM_TURN", 1.0)) * p.rot,
                    );
                    p.restep = Some(crate::poise::Restep {
                        far: 0.5,
                        out: 0.85,
                        keep,
                        lost: Some(0.25),
                        level: None,
                        land: true,
                        back: 0.0,
                    });
                }
            }
            let past = self.past_hull(car, prey_at);
            if cfg!(test) && std::env::var_os("MOVES_SAY").is_some() {
                let me = self.spiders[i].spider.torso_state(&self.world).0;
                println!(
                    "moves: slam clearing {elapsed:.2} s, the body {past:.2} m past the hull, its torso {:.2}",
                    self.past_hull(car, me)
                );
            }
            if past >= knob("SLAM_CLEAR_HELD", SLAM_CLEAR_HELD)
                || elapsed >= knob("SLAM_CLEAR_MOST", SLAM_CLEAR_MOST)
            {
                act.cleared = true;
                act.since = self.tick;
                act.fresh = true;
                if let Some(p) = self.spiders[i].poise.as_mut() {
                    p.goal = (p.at, p.rot);
                }
            }
            return still;
        }
        let up = act.step % 2 == 0;
        let dur = if up {
            SLAM_RISE
        } else {
            knob("SLAM_FALL", SLAM_FALL)
        };
        if std::mem::take(&mut act.fresh) {
            let to = if up {
                side(SLAM_UP)
            } else if let Some((car, _)) = act.clear_of
                && let Some(p) = self.spiders[i].poise.as_ref()
            {
                // (after a drag: down where it lands furthest from the car's hull)
                let (at, rot) = (p.at, p.rot);
                SLAM_DOWNS
                    .iter()
                    .map(|&v| side(v))
                    .max_by(|a, b| {
                        self.past_hull(car, at + rot * *a)
                            .total_cmp(&self.past_hull(car, at + rot * *b))
                    })
                    .unwrap_or(side(SLAM_DOWN))
            } else {
                side(SLAM_DOWN)
            };
            self.poise_raise(i, first, to, dur, 0.0);
        }
        act.note.rose = act.note.rose.max(prey_at.y - act.from_y);
        if cfg!(test) && std::env::var_os("MOVES_SAY").is_some() && act.clear_of.is_some() {
            let (car, _) = act.clear_of.unwrap();
            let me = self.spiders[i].spider.torso_state(&self.world).0;
            let (pa, pg) = self.spiders[i]
                .poise
                .as_ref()
                .map_or((Vec3::ZERO, Vec3::ZERO), |p| (p.at, p.goal.0));
            println!(
                "moves: slam step {} {elapsed:.2} s, the body {:.2} m past the hull, {:.2} up; its torso {:.2} past, poise at {:.2} goal {:.2} off, foot {:.2?}",
                act.step,
                self.past_hull(car, prey_at),
                prey_at.y - act.from_y,
                self.past_hull(car, me),
                self.past_hull(car, pa),
                (pg - pa).length(),
                self.foot_local(i, first)
            );
        }
        if elapsed >= dur + if up { 0.0 } else { 0.15 } {
            // (a slam counted as each down stroke begins)
            if up {
                act.note.slams += 1;
            }
            act.step += 1;
            act.since = self.tick;
            act.fresh = true;
            if act.note.slams >= SLAMS {
                return self.done_work(i, act);
            }
        }
        still
    }

    /// A slam's landing this tick, by the gore's rules (`slam`).
    fn slam_landing(&mut self, act: &mut Act) {
        let Some(body) = self.prey_body(act.prey) else {
            act.last_v.clear();
            return;
        };
        let now: Vec<Vec3> = body
            .parts
            .iter()
            .map(|&p| {
                self.world
                    .body(p)
                    .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()))
            })
            .collect();
        let cut: Vec<bool> = body.spec.parts.iter().map(|p| p.cut).collect();
        let last = std::mem::replace(&mut act.last_v, now.clone());
        if last.len() != now.len() {
            return;
        }
        let down = -last[h::PELVIS].y.min(last[h::CHEST].y);
        let jolts: Vec<(usize, f32)> = (0..now.len())
            .filter(|&p| !cut[p])
            .map(|p| (p, (now[p] - last[p]).length()))
            .collect();
        let at = |g: &Game, p: usize| {
            g.prey_body(act.prey)
                .and_then(|b| pose(&g.world, b.parts[p]))
                .map_or(Vec3::ZERO, |x| x.0)
        };
        if down > GIB_THROWN_SPEED && jolts.iter().any(|j| j.1 > GIB_DV) {
            println!("play: a spider slammed a body down at {down:.1} m/s and it came apart");
            match act.prey {
                Prey::Zombie(serial) => {
                    if let Some(z) = self.zombie_by_serial(serial) {
                        let was = self.zombie_alive(z);
                        let _ = self.gib_zombie(z, Vec3::NEG_Y * down, None);
                        self.tally_zombie(z, was, "zombies_other", None);
                    }
                }
                Prey::Corpse(_) => {
                    if let Some(c) = self
                        .corpses
                        .iter()
                        .position(|b| body_part(act).is_some_and(|x| b.parts.contains(&x)))
                    {
                        for part in [
                            h::HEAD,
                            h::UPPER_ARM_L,
                            h::UPPER_ARM_R,
                            h::THIGH_L,
                            h::THIGH_R,
                        ] {
                            if c < self.corpses.len() && !self.corpses[c].spec.parts[part].cut {
                                let p = State::read(&self.world, &self.corpses[c]).pos[part];
                                self.corpse_loses(c, part, p, Vec3::Y, None);
                            }
                        }
                    }
                }
                _ => {}
            }
            act.note.did = true;
            return;
        }
        if down > gore::CAR_LIMB_KMH / 3.6
            && let Some(&(part, dv)) = jolts
                .iter()
                .filter(|j| gore::limb(j.0) && j.1 > gore::CAR_LIMB_DV)
                .max_by(|a, b| a.1.total_cmp(&b.1))
        {
            // (not the part it holds by)
            if act.holds.iter().any(|h| h.part == Some(part)) {
                return;
            }
            let p = at(self, part);
            println!(
                "play: a spider slammed a body down at {down:.1} m/s: its {} came off (jolted {dv:.1} m/s)",
                h::PARTS[part].name
            );
            match act.prey {
                Prey::Zombie(serial) => {
                    if let Some(z) = self.zombie_by_serial(serial) {
                        let e = self.cut_news(&self.zombies[z].body, part, p, Vec3::NEG_Y, None);
                        self.event("cut", p, e);
                        let _ = self.cut_zombie(z, part);
                    }
                }
                Prey::Corpse(_) => {
                    if let Some(c) = self
                        .corpses
                        .iter()
                        .position(|b| body_part(act).is_some_and(|x| b.parts.contains(&x)))
                    {
                        self.corpse_loses(c, part, p, Vec3::NEG_Y, None);
                    }
                }
                _ => {}
            }
            // (the hold on the new body's same part)
            self.rehold(act);
            act.last_v.clear();
            if self.prey_body(act.prey).is_some_and(|b| {
                [
                    h::UPPER_ARM_L,
                    h::UPPER_ARM_R,
                    h::THIGH_L,
                    h::THIGH_R,
                    h::HEAD,
                ]
                .iter()
                .all(|&p| b.spec.parts[p].cut)
            }) {
                act.note.did = true;
            }
        }
    }

    /// After a cut made new bodies, each hold taken again on its part of the prey's body.
    fn rehold(&mut self, act: &mut Act) {
        let Some(body) = self.prey_body_any(act) else {
            return;
        };
        let parts = body.parts.clone();
        for h in act.holds.iter_mut() {
            if let Some(p) = h.part
                && let Some(&b) = parts.get(p)
            {
                h.body = b;
            }
        }
        if let Prey::Corpse(_) = act.prey {
            act.prey = Prey::Corpse(parts[h::PELVIS]);
        }
    }

    /// The prey's ragdoll found again after a cut: a zombie by its serial, a body by any part a
    /// hold names.
    fn prey_body_any(&self, act: &Act) -> Option<&h::Body> {
        match act.prey {
            Prey::Zombie(_) => self.prey_body(act.prey),
            Prey::Corpse(b) => self.corpses.iter().find(|c| {
                c.parts.contains(&b) || act.holds.iter().any(|h| c.parts.contains(&h.body))
            }),
            _ => None,
        }
    }

    /// Spider `i`'s move over: noted, its poise let go; another straight on (a combo) by the roll,
    /// else a gap.
    pub(crate) fn move_end(&mut self, i: usize, mut act: Act) {
        for h in act.holds.drain(..).collect::<Vec<_>>() {
            self.hold_let_go(&h);
        }
        // (its front hips back to their travel, its legs' damping as built)
        {
            let s = &mut self.spiders[i];
            s.spider.set_front_in(&mut self.world, 0.0);
            if s.dead.is_none() {
                for leg in FRONT {
                    s.spider.set_leg_motors(&mut self.world, leg, 1.0, 1.0);
                }
            }
        }
        if self.spiders[i].poise.is_some() {
            self.poise_end(i);
        }
        act.note.secs = (self.tick - act.began) as f32 * DT;
        println!(
            "play: a spider's {} ended after {:.1} s: held {}, did {}",
            act.kind.word(),
            act.note.secs,
            act.note.held,
            act.note.did
        );
        let berserk = self.spiders[i].berserk(self.tick);
        self.spiders[i].moves.done.push(act.note);
        let r = self.move_roll(i, 13);
        let m = &mut self.spiders[i].moves;
        if berserk
            && act.kind != Kind::Clear
            && m.combo + 1 < COMBO_MOST
            && r < knob("COMBO_P", COMBO_P)
        {
            m.combo += 1;
            m.after = 0;
        } else {
            m.combo = 0;
            m.after = self.tick + (knob("GAP", GAP) / DT) as u64;
        }
    }

    /// Whether spider `i` is in a move at someone that is not the bite (its jaws then bite nobody by
    /// touch, from the moment it chose the move: the move is how it kills).
    pub(crate) fn moving_not_biting(&self, i: usize) -> bool {
        self.spiders[i]
            .moves
            .act
            .as_ref()
            .is_some_and(|a| a.kind != Kind::Bite && a.kind != Kind::Clear)
    }
}

/// A part of the body a slam holds (for finding which dead body it is).
fn body_part(act: &Act) -> Option<BodyId> {
    act.holds.first().map(|h| h.body).or(match act.prey {
        Prey::Corpse(b) => Some(b),
        _ => None,
    })
}
