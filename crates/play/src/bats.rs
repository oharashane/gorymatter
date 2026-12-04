//! Bats (D-181; the owner, 2026-11-14: "Bats: small simple black bats hiding in dark places and
//! abandoned cars, flying at night." Bats are harmless; spiders will spin webs to catch and eat
//! them, later).
//!
//! - **The bat** is one light body (`flight::MASS`): a capsule for its body and a thin plate for its
//!   wings spread, folded in to a small box while it hangs. It flies by the forces its two flapping
//!   wings make on it (`flight`: lift and drag of each wing worked out every tick from the air past
//!   it, the beat's own speed counted), never along a path set for it, so it meets what it meets.
//!   A knock that changes its speed by more than `KILL_DV` in a tick that its wings did not, and
//!   leaves it faster than they would have (a car, a punch, a round's push, a thrown thing), kills
//!   it, as does the sword's blade passing through it (`blade_on_bats`); flying into a wall or the
//!   ground kills only past `KILL_DV_BUMP`. Dead, it stops beating and falls where it is.
//! - **Where they live** (`make_bats`, the end of the first step): colonies hanging by their feet
//!   (a ball joint to what they hang from) under the north straight's bridge and on the walls of
//!   the dark alleys, each spot on ground the light map calls dark (`dark::DARK`), and a few to a
//!   hulk in the junk yard and to some of the town's abandoned cars, inside, out of sight (no body
//!   until they come out). Hanging still, Jolt puts them to sleep. A player near a colony, a shot
//!   or a crash within earshot, a lit blade or a car's lamps on it, or one of them struck, sends
//!   the colony out in a burst (`disturb`); those whose turn it is not circle and go back when it
//!   is quiet.
//! - **Out all night** (`bats_share`; the owner, 2026-11-15: "bats should be out all night, maybe
//!   most active during darkest part of the night, and go away during sun"): the game's night is
//!   for ever (D-15) and its moon's round sets how many are out, a third while it is up and all of
//!   them once it is down, each bat its own turn; the sun switch's sun (D-125) sends them all home
//!   and keeps them there, and as it sets they pour out at once. Out, each colony flies as a loose
//!   group from lamp to lamp (`Goal::Lamp`), circling each, its bats spread round it at their own
//!   radius and height, dipping now and then; they keep off walls by a ray ahead, off the ground,
//!   off each other and off players. Home again they come in low under the spot, swoop up into it
//!   and take hold; a hulk's bats go back in over its roof. Only colonies with a player within
//!   `OUT_NEAR` go out.
//! - **Abandoned cars** (`car_bats`): a car that holds bats lets them out when a door of it opens
//!   (by a hand, a crash, a door torn off); they burst out over the door and go to the nearest
//!   colony with room. The day's change (D-176, 4 am) puts some back in cars nobody is near.
//! - **The day's plots** (D-176): a colony on a plot re-made flies off and finds room elsewhere.
//!
//! A server makes them; a test's game makes none unless it sets `bats.on` before the first step.

use super::*;
use oxijolt::{PointConstraint, PointConstraintSettings};

pub(crate) mod flight;
use flight::{Pilot, State as Flying};

/// A colony's bats: under the bridge, on an alley's wall, in a hulk (each hulk that holds any), in a
/// car (each car that holds any).
const BRIDGE_COLONIES: usize = 4;
const BRIDGE_EACH: usize = 7;
const ALLEY_EACH: usize = 5;
const HULKS: usize = 8;
const HULK_EACH: [usize; 2] = [2, 4];
/// One town car in this many holds bats, two to four.
const CAR_ONE_IN: u64 = 4;
const CAR_EACH: [usize; 2] = [2, 4];
/// Bats hang this far apart in a colony (m) and colonies under the bridge at least this far apart.
const SPACING: f32 = 0.32;
const COLONY_APART: f32 = 18.0;
/// The body's half length (m: its capsule along it) and its feet, behind its middle.
const BODY_HALF: f32 = 0.05;
const BODY_R: f32 = 0.032;
const FEET: f32 = BODY_HALF + BODY_R;
/// Its folded wings while it hangs: a box this big round its body (half sizes).
const FOLDED: [f32; 3] = [0.045, 0.03, 0.075];
/// How fast it flies (m/s, each bat a little either side) and how much faster fleeing.
const SPEED: f32 = 6.0;
const FLEE: f32 = 7.5;
/// Coming home: the point under and before its spot it comes in by (m below, m out), the speed
/// it swoops up into the spot at, and how near its feet must come to take hold (m).
const COME_UNDER: f32 = 2.0;
/// In an alley it comes in along the wall this far off it (m).
const ALLEY_OFF: f32 = 1.5;
/// On a wall, it comes in this far below its spot (m): an alley's floor is near.
const COME_UNDER_WALL: f32 = 1.0;
/// A spot on a wall stands this far off its face (m): the body hangs clear of it.
const WALL_OFF: f32 = 0.06;
const COME_OUT: f32 = 6.0;
const SWOOP: f32 = 4.5;
const GRAB_REACH: f32 = 0.7;
/// By a wall it crawls to its spot from this near (m) when slower than `CRAWL_UNDER` (m/s).
const CRAWL_REACH: f32 = 4.5;
const CRAWL_UNDER: f32 = 3.0;
/// A hulk's bat goes back in within this of the point over its roof it comes in by, or passing it
/// within twice as far (m).
const HULK_IN: f32 = 2.0;
/// Its claws pulling it to the spot: the pull (1/s²), its speed taken off (1/s), at most this
/// many times its weight, and how long it tries before it goes round again (ticks).
const CLAW_PULL: f32 = 60.0;
const CLAW_DAMP: f32 = 8.0;
const CLAW_MOST: f32 = 4.0;
const CLAW_TICKS: u64 = 90;
/// A knock that changes its velocity this much in a tick beyond what its wings did kills it (m/s);
/// hanging or holding on, where the joint's own pull is not counted, this much.
pub(crate) const KILL_DV: f32 = 7.5;
const KILL_DV_HANGING: f32 = 6.0;
/// A knock that leaves it slower than its wings would have (it flew into something: a wall, the
/// ground) kills only past this (m/s), faster than it flies: it is struck by what moves at it, not
/// by what it bumps.
const KILL_DV_BUMP: f32 = 12.0;
/// The most a knock (a round's push, a fist) changes a bat's speed by (m/s): the rest goes on
/// through it.
const KNOCK_MOST: f32 = 15.0;
/// Dead, it lies this long (s), then is gone; it is back home a while later (looked at every
/// `BACK_EVERY` ticks) when nobody is within `BACK_CLEAR` m of it.
const DEAD_LIES: f32 = 60.0;
const BACK_CLEAR: f32 = 40.0;
const BACK_EVERY: u64 = 3600;
/// A bat hanging awake is put to sleep when it moves slower than this (m/s; turns four times as
/// many radians a second), looked at every `SLEEP_EVERY` ticks.
const HANG_STILL: f32 = 0.5;
const SLEEP_EVERY: u64 = 60;
/// What disturbs a colony: a player within this (m), a light (a lit blade within `BLADE_NEAR`, a
/// driven car's nose within `LAMPS_NEAR` pointing at it), a spider within `SPIDER_NEAR`, a sound
/// (its kind's reach in m).
const NEAR: f32 = 6.0;
const BLADE_NEAR: f32 = 8.0;
/// A spider within this of a colony bursts it (m).
const SPIDER_NEAR: f32 = 12.0;
const LAMPS_NEAR: f32 = 18.0;
const LAMPS_CONE: f32 = 0.85;
/// A shot, a blast and a crash disturb a colony this far off (m); a body coming apart 12, a knock 6.
const HEAR_SHOT: f32 = 35.0;
const HEAR_BLAST: f32 = 60.0;
const HEAR_CRASH: f32 = 20.0;
/// The bats of a colony within this of one disturbed go with it (m).
const BURST: f32 = 6.0;
/// Out at night only with a player within this of the colony (m), at most `MOST_OUT` in the air at
/// once (the colonies nearest players first); home when none is within `HOME_FAR` m of a bat for
/// `LONELY` s. The owner, on what they cost (2026-11-15): "keep the bats for now, but let's keep a
/// close eye on impact".
const OUT_NEAR: f32 = 120.0;
pub(crate) const MOST_OUT: usize = 20;
const HOME_FAR: f32 = 160.0;
const LONELY: f32 = 15.0;
/// Out, they circle lamps within this of a player (m), if there are any.
const LAMP_NEAR_PLAYER: f32 = 70.0;
/// The moon's share of its round it sets at (D-15's moon is up below it; the billboard's "MOON UP").
pub(crate) const MOON_SETS: f64 = 0.6;
/// The share of the bats out while the moon is up, and how long the change to all of them takes
/// after it sets and before it rises (s).
pub(crate) const UNDER_MOON: f32 = 0.35;
const MOON_RAMP: f32 = 12.0;
/// Going out, a colony leaves up to this many seconds after its turn comes (when the sun sets, at
/// once: they pour out), its bats this far apart (s).
const OUT_SPREAD: f32 = 6.0;
const POUR_SPREAD: f32 = 1.0;
const LEAVE_SPREAD: f32 = 1.2;
/// A lamp's ring: radius (m) and height about the lamp (m), each bat its own within these; a lamp
/// is circled for `LAMP_SECS` (s), then the colony goes to another within `LAMP_HOP` (m).
const RING: [f32; 2] = [2.5, 5.5];
const RING_UP: [f32; 2] = [-1.2, 1.4];
const LAMP_SECS: [f32; 2] = [8.0, 20.0];
const LAMP_HOP: [f32; 2] = [15.0, 70.0];
/// Lamps higher than this (m) are not circled: the highway's, on its bridge.
const LAMP_HIGH: f32 = 11.0;
/// Nor lamps within this of a dark alley's middle line (m).
const ALLEY_CLEAR: f32 = 15.0;
/// How far it dips after a moth now and then circling a lamp (m).
const DIP: f32 = 1.5;
/// By day, disturbed: it flees this long (s), circles near home this long (s), then goes home.
const FLEE_SECS: f32 = 4.0;
const LOITER_SECS: [f32; 2] = [20.0, 40.0];
/// Circling by day: round a point this far out past where it comes in and this far up (m), at a
/// radius between these (m).
const LOITER_OUT: f32 = 6.0;
const LOITER_UP: f32 = 4.0;
const LOITER_RING: [f32; 2] = [5.0, 7.0];
/// The way ahead is looked at every this many ticks (every other while something is near), a ray
/// `LOOK_S` s of its speed long and a little; the ground below every `GROUND_EVERY` (every fourth
/// while near it), and it keeps `CLEAR_ABOVE` m over it.
const LOOK_EVERY: u64 = 5;
const LOOK_S: f32 = 0.9;
const GROUND_EVERY: u64 = 15;
const CLEAR_ABOVE: f32 = 2.5;
/// It keeps this far off its flock (m) and off a player (m).
const APART: f32 = 1.2;
const SHY: f32 = 2.5;
/// On the ground and slower than `SPRING_UNDER` (m/s) it springs up (its wrists and feet: m/s up,
/// m/s on), once in this long (ticks).
const SPRING: [f32; 2] = [5.0, 2.0];
const SPRING_EVERY: u64 = 90;
const SPRING_UNDER: f32 = 3.0;
/// Stuck (not `STUCK_M` m in `STUCK_S` s on the wing) it scrambles out (`UNSTICK_S`).
const STUCK_M: f32 = 1.0;
/// Going home this long without getting there (s), it takes the nearest spot with room instead.
const HOME_GIVE_UP: f32 = 45.0;
/// Stuck, it scrambles up and away this long (s), then goes on where it was going.
const UNSTICK_S: f32 = 1.5;
const STUCK_S: f32 = 4.0;
/// The sword's blade kills a bat whose middle it passes within this of (m).
const BLADE_MEETS: f32 = 0.15;
/// A bat on the wing farther than this from every player is not sent to the pages (m): at that
/// distance it is less than a pixel.
const SEND_FAR: f32 = 120.0;

/// Where a bat lives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Home {
    /// A spot it hangs at (`Bats::spots`).
    Spot(usize),
    /// Inside a hulk of the junk yard (`junk.hulks`).
    Hulk(usize),
    /// Inside a car (its slot), until it is let out.
    Car(usize),
}

/// What a bat is doing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Doing {
    /// Inside its hulk or car: no body.
    Inside,
    /// Hanging by its feet at its spot.
    Hang,
    /// Its claws pulling it the last of the way to its spot (since the tick).
    Grab(u64),
    /// On the wing.
    Fly,
    /// Dead since the tick: lying where it fell.
    Dead(u64),
    /// Dead and gone: back at a dusk.
    Gone,
}

/// Where a bat on the wing is going.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Goal {
    /// Its flock's lamp (`Flock`).
    Lamp,
    /// Away from what disturbed it, until the tick.
    Flee(Vec3, u64),
    /// Round near home by day, until the tick.
    Loiter(u64),
    /// Home.
    Home,
}

/// A spot a bat hangs at: the point it hangs from, the static body that is, the point it comes in
/// by, its colony, and whether a plot re-made took it.
pub(crate) struct Spot {
    pub(crate) at: Vec3,
    pub(crate) body: BodyId,
    pub(crate) come: Vec3,
    pub(crate) colony: usize,
    pub(crate) gone: bool,
    /// On a wall (it can crawl to it), not under a ceiling.
    pub(crate) wall: bool,
}

/// A colony: where it is, what kind of place, its flock in the air.
pub(crate) struct Colony {
    pub(crate) at: Vec3,
    pub(crate) place: &'static str,
}

/// A flock in the air: the lamp it circles, until when, which way round.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Flock {
    pub(crate) lamp: Option<Vec3>,
    pub(crate) until: u64,
    pub(crate) turn: f32,
    pub(crate) hops: u32,
}

/// One bat.
pub(crate) struct Bat {
    pub(crate) obj: usize,
    pub(crate) body: Option<BodyId>,
    pub(crate) joint: Option<ConstraintId<PointConstraint>>,
    pub(crate) doing: Doing,
    pub(crate) home: Home,
    pub(crate) goal: Goal,
    /// Its flock in the air (`Bats::flocks`' key).
    pub(crate) flock: u32,
    pub(crate) pilot: Pilot,
    pub(crate) seed: u64,
    /// When it lets go of its spot or comes out (the tick).
    pub(crate) out_at: Option<u64>,
    /// Its velocity after the last step, and what it put on itself before it (N).
    pub(crate) vel: Vec3,
    pub(crate) push: Vec3,
    /// What the ray ahead and the ground below last said to keep off (m/s).
    pub(crate) avoid: Vec3,
    pub(crate) low: f32,
    /// Where it was and when, for the stuck rule; when it last sprang off the ground; when it was
    /// last within `HOME_FAR` of a player.
    pub(crate) made_way: (Vec3, u64),
    pub(crate) sprang: u64,
    pub(crate) seen: u64,
    /// Coming home: swooping up into its spot; when it set off home.
    pub(crate) swoop: bool,
    pub(crate) home_since: u64,
    /// Stuck: the way it scrambles out, until the tick.
    pub(crate) unstick: Option<(Vec3, u64)>,
}

/// The town's bats.
#[derive(Default)]
pub(crate) struct Bats {
    /// Made at the first step (a server's; a test's game only if set before it).
    pub(crate) on: bool,
    pub(crate) made: bool,
    pub(crate) list: Vec<Bat>,
    pub(crate) spots: Vec<Spot>,
    pub(crate) colonies: Vec<Colony>,
    pub(crate) flocks: std::collections::BTreeMap<u32, Flock>,
    pub(crate) next_flock: u32,
    /// The lamps they circle (posts' lights not out), and when last looked at.
    pub(crate) lamps: Vec<Vec3>,
    pub(crate) lamps_at: Option<u64>,
    /// The share of them out last tick (`bats_share`), and each colony's flock out now.
    pub(crate) last_share: f32,
    pub(crate) colony_flock: std::collections::BTreeMap<(u8, usize), u32>,
    /// The cars that hold bats and their doors (panel indices).
    pub(crate) cars: Vec<(usize, Vec<usize>)>,
    /// For the measures: the CPU time the bats took (ns) over the ticks counted, and the most in one.
    pub(crate) spent: u64,
    pub(crate) most: u64,
    pub(crate) most_at: u64,
    pub(crate) ticks: u64,
    /// The bats' shares of the town's colonies, hulks and cars (1 as set; a measure's knob).
    pub(crate) scale: f32,
    /// What happened, for the tests and the log: deaths, bursts, homecomings, cars opened.
    pub(crate) deaths: u32,
    pub(crate) bursts: u32,
    pub(crate) home_again: u32,
    pub(crate) cars_opened: u32,
    /// For a test: every bat out whatever the hour (and nobody needed near).
    pub(crate) all_out: bool,
    /// Each player's blade last tick (by id): the tick and its points.
    pub(crate) blades: HashMap<u32, (u64, Vec<Vec3>)>,
    /// Whether each lamp has room round it to circle (by its place, a decimetre's grid).
    pub(crate) lamp_open: HashMap<(i32, i32, i32), bool>,
    /// For the measures: each tick's time on the bats (ns), when kept.
    #[cfg(test)]
    pub(crate) samples: Option<Vec<u32>>,
    #[cfg(test)]
    pub(crate) cpu: Vec<u32>,
    /// The sounds since last tick (where, what kind), from `Game::sound`.
    pub(crate) heard: Vec<(Vec3, &'static str, f32)>,
    /// For pictures (`PLAY_BATS_DEMO`): when it began, whether it is set up, the lamp every flock
    /// circles, and a car's door to open (the tick, its slot, the door).
    pub(crate) demo_from: Option<u64>,
    pub(crate) demo_done: bool,
    pub(crate) demo_lamp: Option<Vec3>,
    pub(crate) demo_door: Option<(u64, usize, usize)>,
    pub(crate) demo_sunset: Option<u64>,
    pub(crate) demo_burst: Option<(u64, Vec3)>,
}

fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// A share in [0, 1) from a seed and a salt.
fn share(seed: u64, salt: u64) -> f32 {
    (mix(seed ^ salt.wrapping_mul(0x2545_f491_4f6c_dd1d)) >> 40) as f32 / (1u64 << 24) as f32
}

fn lerp(r: [f32; 2], t: f32) -> f32 {
    r[0] + (r[1] - r[0]) * t
}

/// How Jolt moves a bat's body: swept (`LinearCast`), so a fast one does not pass through a thin
/// thing between ticks; a measure's knob (`BATS_DISCRETE=1`) for the cost of it.
fn bat_motion() -> MotionQuality {
    #[cfg(test)]
    if std::env::var_os("BATS_DISCRETE").is_some() {
        return MotionQuality::Discrete;
    }
    MotionQuality::LinearCast
}

/// The body spread for flight: its capsule along z and its wings' plate across.
pub(crate) fn spread_shape() -> Result<Shape, Box<dyn std::error::Error>> {
    let cap = Shape::new_capsule(BODY_HALF, BODY_R)?;
    let plate = Shape::new_box(oxijolt::Vec3::new(
        flight::SHOULDER + flight::WING,
        0.006,
        flight::CHORD / 2.0,
    ))?;
    Ok(Shape::new_compound(&[
        oxijolt::CompoundChild {
            shape: &cap,
            position: Vec3::ZERO.into(),
            rotation: Quat::from_rotation_x(std::f32::consts::FRAC_PI_2).into(),
            user_data: 0,
        },
        oxijolt::CompoundChild {
            shape: &plate,
            position: Vec3::ZERO.into(),
            rotation: Quat::IDENTITY.into(),
            user_data: 0,
        },
    ])?)
}

/// The body hanging: its capsule and its wings folded round it.
fn folded_shape() -> Result<Shape, Box<dyn std::error::Error>> {
    let cap = Shape::new_capsule(BODY_HALF, BODY_R)?;
    let wings = Shape::new_box(Vec3::from(FOLDED).into())?;
    Ok(Shape::new_compound(&[
        oxijolt::CompoundChild {
            shape: &cap,
            position: Vec3::ZERO.into(),
            rotation: Quat::from_rotation_x(std::f32::consts::FRAC_PI_2).into(),
            user_data: 0,
        },
        oxijolt::CompoundChild {
            shape: &wings,
            position: Vec3::ZERO.into(),
            rotation: Quat::IDENTITY.into(),
            user_data: 0,
        },
    ])?)
}

/// The bat as the page draws it: one part the page builds (its body, head, ears and two wings that
/// beat while it flies), dead or alive.
pub(crate) fn vis(dead: bool) -> Vec<Vis> {
    let mut c = json!({"bat": 1});
    if dead {
        c["dead"] = json!(1);
    }
    vec![Vis {
        kind: "bat",
        dims: [
            flight::SHOULDER + flight::WING,
            flight::CHORD,
            BODY_HALF + BODY_R,
        ],
        at: Vec3::ZERO,
        rot: Quat::IDENTITY,
        colour: c,
    }]
}

impl Game {
    /// The share of the bats out now (the owner: "bats should be out all night, maybe most active
    /// during darkest part of the night, and go away during sun"): none while the sun is up; all
    /// while the moon is down, the darkest of the night; `UNDER_MOON` of them while it is up; from
    /// one to the other over `MOON_RAMP` s after it sets and before it rises.
    pub(crate) fn bats_share(&self) -> f32 {
        if self.bats.all_out {
            return 1.0;
        }
        if self.sun_left() > 0.0 {
            return 0.0;
        }
        let moon = self.settings.moon;
        if moon < MOON_SETS {
            return UNDER_MOON;
        }
        let secs = self.settings.get(settings::K::NightSecs).max(1.0);
        let since = (moon - MOON_SETS) as f32 * secs;
        let until = (1.0 - moon) as f32 * secs;
        let dark = (since.min(until) / MOON_RAMP).clamp(0.0, 1.0);
        UNDER_MOON + (1.0 - UNDER_MOON) * dark
    }

    /// Whether bat `i` is one of those out at share `out` (each its own turn, the same every night).
    fn wants_out(&self, i: usize, out: f32) -> bool {
        share(self.bats.list[i].seed, 31) < out
    }

    /// The bats and their colonies, at the end of the first step (a server's; a test's game if it set
    /// `bats.on`). `PLAY_BATS=0` makes none.
    pub(crate) fn make_bats(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.bats.made || !self.bats.on {
            return Ok(());
        }
        self.bats.made = true;
        // (or the world's `bats` off, triage, D-214)
        if std::env::var("PLAY_BATS").is_ok_and(|v| v == "0")
            || !self.settings.on(settings::K::Bats)
        {
            return Ok(());
        }
        if self.bats.scale <= 0.0 {
            self.bats.scale = std::env::var("PLAY_BATS_SCALE")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1.0);
        }
        let scale = self.bats.scale;
        let n = |k: usize| ((k as f32 * scale).round() as usize).max(1);
        // under the bridge: the darkest places along its town side, colonies apart
        let found = self.bridge_colonies(n(BRIDGE_COLONIES), BRIDGE_EACH);
        // on the dark alleys' walls
        let alleys = self.alley_colonies(ALLEY_EACH);
        let mut made = 0;
        for (place, spots) in found.into_iter().chain(alleys) {
            if spots.is_empty() {
                continue;
            }
            let c = self.bats.colonies.len();
            let at = spots.iter().map(|s| s.0).sum::<Vec3>() / spots.len() as f32;
            self.bats.colonies.push(Colony { at, place });
            for (p, body, come) in spots {
                let k = self.bats.spots.len();
                self.bats.spots.push(Spot {
                    at: p,
                    body,
                    come,
                    colony: c,
                    gone: false,
                    wall: place != "under the bridge",
                });
                self.new_bat(Home::Spot(k))?;
                made += 1;
            }
        }
        // in some of the junk yard's hulks
        // (those with nothing stood on them: their bats come and go over the roof)
        let hulks: Vec<usize> = (0..self.junk.hulks.len())
            .filter(|&h| !self.junk.hulks[h].gone && self.hulk_open(h))
            .collect();
        let want = (HULKS as f32 * scale).round() as usize;
        let mut picked = Vec::new();
        for (j, &h) in hulks.iter().enumerate() {
            if picked.len() >= want {
                break;
            }
            // (spread through the yard: every so many)
            if hulks.len() <= want || j % (hulks.len() / want.max(1)).max(1) == 0 {
                picked.push(h);
            }
        }
        for h in picked {
            let k =
                HULK_EACH[0] + (mix(h as u64 ^ 0xb47) as usize % (HULK_EACH[1] - HULK_EACH[0] + 1));
            for _ in 0..k {
                self.new_bat(Home::Hulk(h))?;
                made += 1;
            }
        }
        // in some of the town's abandoned cars
        made += self.car_bats(0)?;
        println!(
            "play: {made} bats: {} colonies ({}), {} in hulks, {} in {} cars",
            self.bats.colonies.len(),
            self.bats
                .colonies
                .iter()
                .map(|c| c.place)
                .collect::<Vec<_>>()
                .join(", "),
            self.bats
                .list
                .iter()
                .filter(|b| matches!(b.home, Home::Hulk(_)))
                .count(),
            self.bats
                .list
                .iter()
                .filter(|b| matches!(b.home, Home::Car(_)))
                .count(),
            self.bats.cars.len()
        );
        Ok(())
    }

    /// Whether hulk `h` has nothing over its roof for 4 m.
    fn hulk_open(&self, h: usize) -> bool {
        let hk = &self.junk.hulks[h];
        let Some((p, q)) = pose(&self.world, hk.body) else {
            return false;
        };
        let from = p + q * Vec3::Y * (hk.high + 0.1);
        let ray = oxijolt::RayCast::new(v3(from), (Vec3::Y * 4.0).into());
        self.world
            .cast_ray(&ray, &QueryFilter::new().exclude_body(hk.body))
            .ok()
            .flatten()
            .is_none()
    }

    /// A bat at `home`: hanging there (its body made, asleep) or inside (none).
    fn new_bat(&mut self, home: Home) -> Result<usize, Box<dyn std::error::Error>> {
        let i = self.bats.list.len();
        let seed = mix(0xba75 ^ (i as u64) << 8);
        let obj = self.add_obj(None, None, vis(false));
        self.objs[obj].mat = "flesh";
        self.objs[obj].half = true;
        self.bat_hide(obj);
        self.bats.list.push(Bat {
            obj,
            body: None,
            joint: None,
            doing: Doing::Inside,
            home,
            goal: Goal::Home,
            flock: 0,
            pilot: Pilot::new(share(seed, 1)),
            seed,
            out_at: None,
            vel: Vec3::ZERO,
            push: Vec3::ZERO,
            avoid: Vec3::ZERO,
            low: 0.0,
            made_way: (Vec3::ZERO, 0),
            sprang: 0,
            seen: self.tick,
            swoop: false,
            home_since: 0,
            unstick: None,
        });
        if let Home::Spot(k) = home {
            self.hang_at(i, k)?;
        }
        Ok(i)
    }

    /// Bat `i` hanging at spot `k`: its body made folded under the spot, its feet joined to it, asleep.
    fn hang_at(&mut self, i: usize, k: usize) -> Result<(), Box<dyn std::error::Error>> {
        let (at, holds) = (self.bats.spots[k].at, self.bats.spots[k].body);
        // nose down, its back to where it comes in from
        let face = (self.bats.spots[k].come - at)
            .with_y(0.0)
            .normalize_or(Vec3::X);
        let rot = flight::facing(Vec3::NEG_Y, face);
        let middle = at - rot * (Vec3::Z * -FEET);
        let body = self.world.create_body(
            &folded_shape()?,
            &BodySettings::new_dynamic()
                .position(v3(middle))
                .rotation(rot.into())
                .mass(flight::MASS)
                .friction(0.5)
                .linear_damping(0.0)
                .angular_damping(0.05)
                .motion_quality(bat_motion())
                .activation(oxijolt::Activation::DontActivate),
        )?;
        let joint =
            self.world
                .create_constraint(body, holds, &PointConstraintSettings::new(v3(at)))?;
        let b = &mut self.bats.list[i];
        b.body = Some(body);
        b.joint = Some(joint);
        b.doing = Doing::Hang;
        b.vel = Vec3::ZERO;
        let obj = b.obj;
        self.objs[obj].body = Some(body);
        self.objs[obj].fixed = None;
        self.bat_show(obj);
        Ok(())
    }

    /// Up to `count` colonies of `each` under the north straight's bridge, along its town side,
    /// where the ground under it is dark: (place, [(spot, what it hangs from, where it comes in)]).
    #[allow(clippy::type_complexity)]
    fn bridge_colonies(
        &mut self,
        count: usize,
        each: usize,
    ) -> Vec<(&'static str, Vec<(Vec3, BodyId, Vec3)>)> {
        let h0 = self.city.half + city::HW_VERGE;
        let open = city::BRIDGE_OPEN - 8.0;
        // the places under the deck near its town edge, darkest first
        let mut cand: Vec<(f32, Vec3, BodyId)> = Vec::new();
        let mut x = -open;
        while x <= open {
            for dz in [1.5f32, 3.0] {
                let p = Vec3::new(x, 0.0, h0 + dz);
                if let Some((top, body)) = self.ceiling(p, 4.5, 9.0) {
                    let light = self.den.light.at(p);
                    if light < dark::DARK {
                        cand.push((light, top, body));
                    }
                }
            }
            x += 2.0;
        }
        cand.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.x.total_cmp(&b.1.x)));
        let mut out = Vec::new();
        let mut centres: Vec<Vec3> = Vec::new();
        for (_, top, _) in cand {
            if out.len() >= count {
                break;
            }
            if centres.iter().any(|c| c.distance(top) < COLONY_APART) {
                continue;
            }
            // the bats in a row along the deck, each spot under the same underside
            let come_dir = Vec3::NEG_Z;
            let mut spots = Vec::new();
            for j in 0..each {
                let off = (j as f32 - (each as f32 - 1.0) / 2.0) * SPACING;
                let p = Vec3::new(top.x + off, 0.0, top.z);
                if let Some((t, b)) = self.ceiling(p, 4.5, 9.0)
                    && (t.y - top.y).abs() < 0.3
                {
                    let come = t + come_dir * COME_OUT - Vec3::Y * COME_UNDER;
                    spots.push((t, b, come));
                }
            }
            if spots.len() >= each / 2 {
                centres.push(top);
                out.push(("under the bridge", spots));
            }
        }
        out
    }

    /// A colony of `each` on the wall of each dark alley, near its top, at its darker end.
    #[allow(clippy::type_complexity)]
    fn alley_colonies(&mut self, each: usize) -> Vec<(&'static str, Vec<(Vec3, BodyId, Vec3)>)> {
        let alleys: Vec<city::AlleyMark> = self.city.alleys.clone();
        let mut out = Vec::new();
        for a in alleys {
            let mid = a.middle();
            let along = (a.ends[1] - a.ends[0]).with_y(0.0).normalize_or(Vec3::X);
            // its darker end
            let (e0, e1) = (a.ends[0] + along * 3.0, a.ends[1] - along * 3.0);
            let end = if self.den.light.at(e0) <= self.den.light.at(e1) {
                e0
            } else {
                e1
            };
            let side = Vec3::Y.cross(along);
            let mut spots = Vec::new();
            for j in 0..each {
                let off = (j as f32 - (each as f32 - 1.0) / 2.0) * SPACING * 1.6;
                let base = end + (mid - end).normalize_or(along) * 2.0 + along * off;
                // the wall on either side, near its top
                let mut best: Option<(Vec3, BodyId, Vec3)> = None;
                for s in [side, -side] {
                    let from = base.with_y(3.9);
                    let ray = oxijolt::RayCast::new(v3(from), (s * 8.0).into());
                    if let Ok(Some(h)) = self.world.cast_ray(&ray, &QueryFilter::new())
                        && self
                            .world
                            .body(h.body)
                            .is_ok_and(|b| b.motion_type() == MotionType::Static)
                        && h.normal.y.abs() < 0.3
                    {
                        let at = from + s * 8.0 * h.fraction;
                        if best
                            .as_ref()
                            .is_none_or(|b| b.0.distance(from) > at.distance(from))
                        {
                            // (it comes in along the alley from its middle, off the wall)
                            let n = Vec3::from(h.normal).with_y(0.0).normalize_or(-s);
                            let inward = (mid - end).with_y(0.0).normalize_or(along);
                            let come =
                                at + n * ALLEY_OFF + inward * COME_OUT - Vec3::Y * COME_UNDER_WALL;
                            best = Some((at + n * WALL_OFF, h.body, come));
                        }
                    }
                }
                if let Some(b) = best
                    && self.den.light.at(b.0) < dark::DARK
                {
                    spots.push(b);
                }
            }
            if spots.len() >= 2 {
                out.push(("in a dark alley", spots));
            }
        }
        out
    }

    /// The underside of what stands over `p` between `lo` and `hi` m up, if it is static: the point
    /// and the body.
    fn ceiling(&self, p: Vec3, lo: f32, hi: f32) -> Option<(Vec3, BodyId)> {
        let from = p.with_y(1.0);
        let ray = oxijolt::RayCast::new(v3(from), (Vec3::Y * (hi - 1.0)).into());
        let h = self
            .world
            .cast_ray(&ray, &QueryFilter::new())
            .ok()
            .flatten()?;
        let at = from + Vec3::Y * (hi - 1.0) * h.fraction;
        (at.y >= lo
            && h.normal.y < -0.7
            && self
                .world
                .body(h.body)
                .is_ok_and(|b| b.motion_type() == MotionType::Static))
        .then_some((at - Vec3::Y * 0.01, h.body))
    }

    /// Bats put in the town's abandoned cars as they stand, one car in `CAR_ONE_IN` (by the day
    /// `day`), each car nobody is near with its doors shut and none in it already: how many.
    pub(crate) fn car_bats(&mut self, day: u64) -> Result<usize, Box<dyn std::error::Error>> {
        let scale = self.bats.scale;
        let mut made = 0;
        let cars = self.city.cars.clone();
        for (ci, car) in cars.iter().enumerate() {
            if mix(ci as u64 ^ day.wrapping_mul(0x51) ^ 0xca75) % CAR_ONE_IN != 0
                || share(ci as u64, 77) > scale
            {
                continue;
            }
            // the car standing where the town left it
            let Some(slot) = (0..self.vehs.len()).find(|&s| {
                matches!(self.vehs[s].model, "sedan" | "wagon" | "hatch")
                    && pose(&self.world, self.vehs[s].built.chassis)
                        .is_some_and(|(p, _)| p.with_y(0.0).distance(car.at.with_y(0.0)) < 1.0)
            }) else {
                continue;
            };
            if self.bats.cars.iter().any(|c| c.0 == slot) {
                continue;
            }
            let doors: Vec<usize> = (0..self.vehs[slot].built.panels.len())
                .filter(|&i| self.vehs[slot].built.panels[i].id.starts_with("door"))
                .collect();
            if doors.is_empty() || doors.iter().any(|&i| !self.door_shut(slot, i)) {
                continue;
            }
            let at = car.at;
            if self.players.iter().enumerate().any(|(k, _)| {
                self.player_at(k)
                    .is_some_and(|p| p.distance(at) < BACK_CLEAR)
            }) {
                continue;
            }
            let k =
                CAR_EACH[0] + (mix(ci as u64 ^ 0xc4) as usize % (CAR_EACH[1] - CAR_EACH[0] + 1));
            // (bats whose car is gone or who were let out go back in first, then new ones)
            let mut put = 0;
            for b in 0..self.bats.list.len() {
                if put >= k {
                    break;
                }
                let bat = &self.bats.list[b];
                let free = bat.doing == Doing::Gone
                    || (bat.doing == Doing::Hang
                        && matches!(bat.home, Home::Spot(_))
                        && bat.seed % 3 == 0
                        && day > 0
                        && self.bat_alone(b));
                if day > 0 && free {
                    self.bat_inside(b, Home::Car(slot));
                    put += 1;
                }
            }
            while put < k && day == 0 {
                self.new_bat(Home::Car(slot))?;
                put += 1;
                made += 1;
            }
            self.bats.cars.push((slot, doors));
        }
        Ok(made)
    }

    /// Whether nobody is within `BACK_CLEAR` of bat `i`.
    fn bat_alone(&self, i: usize) -> bool {
        let Some(at) = self.bat_at(i) else {
            return true;
        };
        (0..self.players.len()).all(|k| {
            self.player_at(k)
                .is_none_or(|p| p.distance(at) > BACK_CLEAR)
        })
    }

    /// Where bat `i` is (its body, else its home).
    pub(crate) fn bat_at(&self, i: usize) -> Option<Vec3> {
        let b = &self.bats.list[i];
        if let Some((p, _)) = b.body.and_then(|body| pose(&self.world, body)) {
            return Some(p);
        }
        match b.home {
            Home::Spot(k) => Some(self.bats.spots[k].at),
            Home::Hulk(h) => self
                .junk
                .hulks
                .get(h)
                .and_then(|h| pose(&self.world, h.body))
                .map(|p| p.0),
            Home::Car(s) => self
                .vehs
                .get(s)
                .and_then(|v| pose(&self.world, v.built.chassis))
                .map(|p| p.0),
        }
    }

    /// Bat `i` put inside `home` (a hulk or a car): its body gone, hidden.
    fn bat_inside(&mut self, i: usize, home: Home) {
        self.bat_body_off(i);
        let b = &mut self.bats.list[i];
        b.home = home;
        b.doing = Doing::Inside;
        b.out_at = None;
    }

    /// Bat `i`'s body and joint taken away, its object hidden.
    fn bat_body_off(&mut self, i: usize) {
        let b = &mut self.bats.list[i];
        if let Some(j) = b.joint.take() {
            let _ = self.world.remove_constraint(j);
        }
        if let Some(body) = b.body.take() {
            let _ = self.world.remove_body(body);
        }
        let obj = b.obj;
        self.objs[obj].body = None;
        self.objs[obj].fixed = None;
        self.bat_hide(obj);
    }

    /// A bat's object out of the pages (a bat inside, or dead and gone): not alive, so no snapshot
    /// carries it and the pages take it away.
    fn bat_hide(&mut self, obj: usize) {
        if self.objs[obj].alive {
            self.objs[obj].alive = false;
            self.removed.push(obj);
        }
    }

    /// A bat's object back on the pages.
    fn bat_show(&mut self, obj: usize) {
        if !self.objs[obj].alive {
            self.objs[obj].alive = true;
            self.added.push(obj);
        }
    }

    /// Bat `i` made a body at `at` turned `rot`, going `vel`, its wings spread, on the wing.
    fn bat_out(
        &mut self,
        i: usize,
        at: Vec3,
        rot: Quat,
        vel: Vec3,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.bat_body_off(i);
        let body = self.world.create_body(
            &spread_shape()?,
            &BodySettings::new_dynamic()
                .position(v3(at))
                .rotation(rot.into())
                .linear_velocity(vel.into())
                .mass(flight::MASS)
                .friction(0.5)
                .linear_damping(0.0)
                .angular_damping(0.05)
                .motion_quality(bat_motion()),
        )?;
        let tick = self.tick;
        let b = &mut self.bats.list[i];
        b.body = Some(body);
        b.doing = Doing::Fly;
        b.vel = vel;
        b.push = Vec3::ZERO;
        b.made_way = (at, tick);
        b.swoop = false;
        let obj = b.obj;
        self.objs[obj].body = Some(body);
        self.objs[obj].fixed = None;
        self.bat_show(obj);
        Ok(())
    }

    /// Bat `i` on the wing at `at`, going `vel` and facing that way, going home (a test's or a
    /// picture's: a bat into a web, D-184).
    pub(crate) fn bat_flung(&mut self, i: usize, at: Vec3, vel: Vec3) {
        let rot = Quat::from_rotation_y(vel.x.atan2(vel.z));
        let _ = self.bat_out(i, at, rot, vel);
        self.bats.list[i].goal = Goal::Home;
    }

    /// Bat `i` on the wing at `at`, still, going home (a test's).
    #[cfg(test)]
    pub(crate) fn bat_out_for_test(&mut self, i: usize, at: Vec3) {
        let _ = self.bat_out(i, at, Quat::IDENTITY, Vec3::ZERO);
        self.bats.list[i].goal = Goal::Home;
    }

    /// Bat `i` lets go of its spot: its joint gone, its wings spread, on the wing.
    fn bat_let_go(&mut self, i: usize) {
        let b = &mut self.bats.list[i];
        if let Some(j) = b.joint.take() {
            let _ = self.world.remove_constraint(j);
        }
        let Some(body) = b.body else {
            return;
        };
        b.doing = Doing::Fly;
        b.swoop = false;
        b.made_way = (Vec3::ZERO, self.tick);
        if let Ok(shape) = spread_shape()
            && let Ok(mut bb) = self.world.body_mut(body)
        {
            let _ = bb.set_shape(&shape, Some(flight::MASS), oxijolt::Activation::Activate);
            bb.activate();
        }
    }

    /// Bat `i` comes out of its hulk or car (on the wing, away from it).
    fn come_out(&mut self, i: usize) {
        let home = self.bats.list[i].home;
        let s = self.bats.list[i].seed;
        let (at, way) = match home {
            Home::Hulk(h) => {
                let Some(hk) = self.junk.hulks.get(h) else {
                    return;
                };
                let Some((p, q)) = pose(&self.world, hk.body) else {
                    return;
                };
                // out over its roof through a gone window, each its own way
                let a = share(s, 5) * std::f32::consts::TAU;
                let way = Vec3::new(a.cos(), 0.0, a.sin());
                (
                    p + q * Vec3::Y * (hk.high + 0.35)
                        + q * Vec3::X * ((share(s, 6) - 0.5) * hk.half[0]),
                    (way + Vec3::Y * 1.5).normalize(),
                )
            }
            Home::Car(slot) => {
                let door = self.open_door_of_any(slot);
                let Some((c, _)) = pose(&self.world, self.vehs[slot].built.chassis) else {
                    return;
                };
                let out = (door - c).with_y(0.0).normalize_or(Vec3::X);
                (
                    door + out * 0.5 + Vec3::Y * 0.6,
                    (out + Vec3::Y).normalize(),
                )
            }
            Home::Spot(_) => return,
        };
        let vel = way * 3.0;
        let rot = flight::facing(way, Vec3::Y);
        if let Err(e) = self.bat_out(i, at, rot, vel) {
            eprintln!("play: a bat not let out: {e}");
        }
    }

    /// A new flock id.
    fn new_flock(&mut self) -> u32 {
        self.bats.next_flock += 1;
        let id = self.bats.next_flock;
        self.bats.flocks.insert(
            id,
            Flock {
                lamp: None,
                until: 0,
                turn: if mix(id as u64) % 2 == 0 { 1.0 } else { -1.0 },
                hops: 0,
            },
        );
        id
    }

    /// The bats near `at` (within `reach`) that hang or sit inside let go, staggered, fleeing it by
    /// day (a burst), or out for the night.
    pub(crate) fn disturb(&mut self, at: Vec3, reach: f32, why: &str) {
        if !self.bats.made {
            return;
        }
        let tick = self.tick;
        // (what is heard is muffled by the town's structure between, spawnzs2: D-179's walls)
        let muffled = why == "a player near" || why == "a sound";
        let walls = self.settings.get(settings::K::HearWalls);
        let mut hit: Vec<usize> = Vec::new();
        for i in 0..self.bats.list.len() {
            let b = &self.bats.list[i];
            if !matches!(b.doing, Doing::Hang) || b.out_at.is_some() {
                continue;
            }
            if self.bat_at(i).is_some_and(|p| {
                // (from just off what it hangs from: from its feet the ray met the deck it hangs
                // under)
                let d = p.distance(at);
                d < reach
                    && (!muffled
                        || d < reach * walls
                        || self.clear_sight(p + (at - p).normalize_or_zero() * 0.3, at))
            }) {
                hit.push(i);
            }
        }
        if hit.is_empty() {
            return;
        }
        // and the rest of their colonies near them
        let colonies: Vec<usize> = hit
            .iter()
            .filter_map(|&i| match self.bats.list[i].home {
                Home::Spot(k) => Some(self.bats.spots[k].colony),
                _ => None,
            })
            .collect();
        for i in 0..self.bats.list.len() {
            if hit.contains(&i) {
                continue;
            }
            let b = &self.bats.list[i];
            if b.doing != Doing::Hang || b.out_at.is_some() {
                continue;
            }
            if let Home::Spot(k) = b.home
                && colonies.contains(&self.bats.spots[k].colony)
                && hit.iter().any(|&j| {
                    self.bat_at(j)
                        .zip(self.bat_at(i))
                        .is_some_and(|(a, c)| a.distance(c) < BURST)
                })
            {
                hit.push(i);
            }
        }
        let flock = self.new_flock();
        let out = self.bats_share();
        let n = hit.len();
        for &i in &hit {
            let d = self.bat_at(i).map_or(0.0, |p| p.distance(at));
            let wants = self.wants_out(i, out);
            let b = &mut self.bats.list[i];
            b.out_at = Some(tick + (d * 4.0) as u64 + (share(b.seed, tick) * 20.0) as u64);
            b.flock = flock;
            // (scattered from what disturbed them, then out with the rest, or round and home)
            b.goal = if wants {
                Goal::Lamp
            } else {
                Goal::Flee(at, tick + ((FLEE_SECS + 1.0) / DT) as u64)
            };
        }
        self.bats.bursts += 1;
        let c = hit
            .iter()
            .map(|&i| self.bat_at(i).unwrap_or(at))
            .sum::<Vec3>()
            / n as f32;
        println!(
            "play: {n} bats burst out at ({:.1}, {:.1}, {:.1}): {why}",
            c.x, c.y, c.z
        );
        // (their squeaks and wings: a sound the zombies hear, louder the more of them, D-179;
        // where they drop to as they let go, under what they hung from)
        self.event("bats", c - Vec3::Y * 0.8, json!({"n": n}));
    }

    /// Once a tick before the world's step: the night, what disturbs them, each bat flown.
    pub(crate) fn bats_tick(&mut self) {
        if !self.bats.made || self.bats.list.is_empty() {
            return;
        }
        #[cfg(test)]
        let t0 = Instant::now();
        #[cfg(test)]
        let c0 = if self.bats.samples.is_some() {
            smart::cpu_ns()
        } else {
            0
        };
        let tick = self.tick;
        // the lamps, now and then
        if self.bats.lamps_at.is_none_or(|t| tick >= t + 600) {
            self.bats.lamps_at = Some(tick);
            let dead: HashSet<usize> = self.dead_lights.iter().copied().collect();
            self.bats.lamps = self
                .posts
                .iter()
                .flat_map(|p| p.lights.iter())
                .filter(|l| !dead.contains(l))
                .filter_map(|&l| self.city.lights.get(l))
                .map(|l| Vec3::new(l.x, l.y, l.z))
                // (the town's and the junk yard's, not the highway's up on its bridge)
                .filter(|p| p.y < LAMP_HIGH && (self.in_town(*p) || junk::in_yard(*p, 2.0)))
                // (and none by the dark alleys: circling there they fly into the alley)
                .filter(|p| {
                    self.city.alleys.iter().all(|a| {
                        let (e0, e1) = (a.ends[0].with_y(0.0), a.ends[1].with_y(0.0));
                        let d = e1 - e0;
                        let t = ((p.with_y(0.0) - e0).dot(d) / d.length_squared().max(1e-6))
                            .clamp(0.0, 1.0);
                        (e0 + d * t).distance(p.with_y(0.0)) > ALLEY_CLEAR
                    })
                })
                .collect();
        }
        // who is out: each in its turn as the share rises, home as it falls (`bats_share`); the sun
        // set, all their turns come at once and they pour out
        let out = self.bats_share();
        let pour = out > self.bats.last_share + 0.3;
        if pour || out > self.bats.last_share + 1e-3 || tick % 30 == 0 {
            self.outings(tick, out, pour);
        }
        self.bats.last_share = out;
        if tick % 15 == 0 {
            self.bats_disturbed();
        }
        // (flocks nobody is in any more forgotten)
        if tick % 600 == 0 {
            let used: HashSet<u32> = self
                .bats
                .list
                .iter()
                .filter(|b| b.doing == Doing::Fly || b.out_at.is_some())
                .map(|b| b.flock)
                .collect();
            self.bats.flocks.retain(|k, _| used.contains(k));
        }
        self.bats_heard();
        // the cars' doors
        if tick % 10 == 0 {
            self.car_doors();
        }
        let people: Vec<Vec3> = (0..self.players.len())
            .filter_map(|k| self.player_at(k))
            .collect();
        // (one on the wing farther than `SEND_FAR` from everyone is not sent to the pages: drawn
        // where it was, too far to be seen; near again, it is)
        if tick % 15 == 0 {
            for i in 0..self.bats.list.len() {
                let b = &self.bats.list[i];
                let Some((p, q)) = b.body.and_then(|x| pose(&self.world, x)) else {
                    continue;
                };
                let obj = b.obj;
                // (hanging, it lies still and is sent once where it hangs)
                let far = matches!(b.doing, Doing::Fly | Doing::Grab(_) | Doing::Dead(_))
                    && people.iter().all(|h| h.distance(p) > SEND_FAR);
                match (far, self.objs[obj].fixed.is_some()) {
                    (true, false) => self.objs[obj].fixed = Some((p, q)),
                    (false, true) => self.objs[obj].fixed = None,
                    _ => {}
                }
            }
        }
        let flying: Vec<(u32, Vec3)> = self
            .bats
            .list
            .iter()
            .filter(|b| b.doing == Doing::Fly)
            .filter_map(|b| {
                b.body
                    .and_then(|body| pose(&self.world, body))
                    .map(|p| (b.flock, p.0))
            })
            .collect();
        for i in 0..self.bats.list.len() {
            let doing = self.bats.list[i].doing;
            match doing {
                Doing::Hang | Doing::Inside => {
                    // (hanging, swinging on its feet a while: put to sleep once it is about still,
                    // as the parked cars are, D-168; anything that touches it wakes it)
                    if doing == Doing::Hang
                        && (tick + self.bats.list[i].seed) % SLEEP_EVERY == 0
                        && let Some(body) = self.bats.list[i].body
                        && let Ok(b) = self.world.body(body)
                        && b.is_active()
                        && Vec3::from(b.linear_velocity()).length() < HANG_STILL
                        && Vec3::from(b.angular_velocity()).length() < HANG_STILL * 4.0
                        && let Ok(mut bb) = self.world.body_mut(body)
                    {
                        let _ = bb.deactivate();
                    }
                    // (its turn gone before it left: it stays)
                    if self.bats.list[i].out_at.is_some()
                        && self.bats.list[i].goal == Goal::Lamp
                        && !self.wants_out(i, out)
                    {
                        self.bats.list[i].out_at = None;
                    }
                    if self.bats.list[i].out_at.is_some_and(|t| tick >= t) {
                        self.bats.list[i].out_at = None;
                        self.bats.list[i].seen = tick;
                        if doing == Doing::Hang {
                            self.bat_let_go(i);
                        } else {
                            self.come_out(i);
                        }
                    }
                }
                Doing::Fly => self.fly_bat(i, out, &people, &flying),
                Doing::Grab(since) => self.claw(i, since),
                Doing::Dead(since) => {
                    if (tick - since) as f32 * DT > DEAD_LIES {
                        self.bat_body_off(i);
                        self.bats.list[i].doing = Doing::Gone;
                    }
                }
                Doing::Gone => {
                    // back home in a while, when nobody is near it
                    if (tick + self.bats.list[i].seed) % BACK_EVERY == 0 {
                        self.bat_back(i);
                    }
                }
            }
        }
        #[cfg(test)]
        {
            let ns = t0.elapsed().as_nanos() as u64;
            self.bats.spent += ns;
            if self.bats.samples.is_some() {
                let cpu = smart::cpu_ns().saturating_sub(c0);
                if let Some(v) = self.bats.samples.as_mut() {
                    v.push(ns.min(u32::MAX as u64) as u32);
                }
                self.bats.cpu.push(cpu.min(u32::MAX as u64) as u32);
            }
            if ns > self.bats.most {
                self.bats.most = ns;
                self.bats.most_at = tick;
            }
            self.bats.ticks += 1;
        }
    }

    /// Who goes out now: each bat at home whose turn the share `out` gives it, with a player within
    /// `OUT_NEAR` of its colony, goes with its colony's flock (staggered: at once when `pour`).
    fn outings(&mut self, tick: u64, out: f32, pour: bool) {
        let people: Vec<Vec3> = (0..self.players.len())
            .filter_map(|k| self.player_at(k))
            .collect();
        let all = self.bats.all_out;
        // a key per colony: its colony, a hulk (a car's stay in until a door opens)
        let mut groups: std::collections::BTreeMap<(u8, usize), Vec<usize>> = Default::default();
        for i in 0..self.bats.list.len() {
            let b = &self.bats.list[i];
            if !matches!(b.doing, Doing::Hang | Doing::Inside) || b.out_at.is_some() {
                continue;
            }
            if !self.wants_out(i, out) {
                continue;
            }
            let key = match b.home {
                Home::Spot(k) => (0, self.bats.spots[k].colony),
                Home::Hulk(h) => (1, h),
                Home::Car(_) => continue,
            };
            groups.entry(key).or_default().push(i);
        }
        // (the flocks with nobody in them any more forgotten)
        let flying: HashSet<u32> = self
            .bats
            .list
            .iter()
            .filter(|b| b.doing == Doing::Fly || b.out_at.is_some())
            .map(|b| b.flock)
            .collect();
        self.bats.colony_flock.retain(|_, f| flying.contains(f));
        // (the colonies nearest a player first, while there is room in the air)
        let mut groups: Vec<((u8, usize), Vec<usize>, f32)> = groups
            .into_iter()
            .map(|(key, members)| {
                let at = self.bat_at(members[0]).unwrap_or(Vec3::ZERO);
                let near = people
                    .iter()
                    .map(|p| p.distance(at))
                    .fold(f32::MAX, f32::min);
                (key, members, near)
            })
            .collect();
        groups.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)));
        let mut room = if all {
            usize::MAX
        } else {
            MOST_OUT.saturating_sub(
                self.bats
                    .list
                    .iter()
                    .filter(|b| {
                        matches!(b.doing, Doing::Fly | Doing::Grab(_)) || b.out_at.is_some()
                    })
                    .count(),
            )
        };
        for (key, mut members, near) in groups {
            if !all && near > OUT_NEAR {
                continue;
            }
            if room == 0 {
                break;
            }
            members.truncate(room);
            room -= members.len();
            let flock = match self.bats.colony_flock.get(&key) {
                Some(&f) => f,
                None => {
                    let f = self.new_flock();
                    self.bats.colony_flock.insert(key, f);
                    f
                }
            };
            let spread = if pour { POUR_SPREAD } else { OUT_SPREAD };
            let wait = share(mix(key.1 as u64 ^ ((key.0 as u64) << 20)), tick) * spread;
            for (j, &i) in members.iter().enumerate() {
                let b = &mut self.bats.list[i];
                let more = share(b.seed, 3) * LEAVE_SPREAD + j as f32 * 0.2;
                b.out_at = Some(tick + ((wait + more) / DT) as u64);
                b.flock = flock;
                b.goal = Goal::Lamp;
            }
        }
    }

    /// What disturbs the hanging: players near, a lit blade, a driven car's lamps.
    fn bats_disturbed(&mut self) {
        let mut at: Vec<(Vec3, f32, &'static str)> = Vec::new();
        for k in 0..self.players.len() {
            let Some(p) = self.player_at(k) else {
                continue;
            };
            // (heard and echoed, spawnzs2: through the town's structure only within `hear_walls`
            // of it, as D-179's hearing is muffled; before, within `NEAR` through anything)
            at.push((p + Vec3::Y * 1.0, NEAR, "a player near"));
            if self.players[k].blade.is_some() {
                at.push((p + Vec3::Y * 1.2, BLADE_NEAR, "a lit blade"));
            }
        }
        // a spider passing near (bats keep clear of what eats them)
        for h in &self.spiders {
            if h.dead.is_none()
                && let Some((p, _)) = pose(&self.world, h.spider.torso)
            {
                at.push((p, SPIDER_NEAR, "a spider"));
            }
        }
        // a car driven (by someone or itself) whose lamps are on them
        let mut lamps: Vec<(Vec3, Vec3)> = Vec::new();
        for k in 0..self.players.len() {
            if let Mode::Drive { veh } = self.players[k].mode
                && let Some((p, q)) = pose(&self.world, self.vehs[veh].built.chassis)
            {
                lamps.push((p, q * Vec3::Z));
            }
        }
        for (p, why) in at.iter().map(|a| ((a.0, a.1), a.2)) {
            self.disturb(p.0, p.1, why);
        }
        if !lamps.is_empty() {
            let hang: Vec<(usize, Vec3)> = (0..self.bats.list.len())
                .filter(|&i| self.bats.list[i].doing == Doing::Hang)
                .filter_map(|i| self.bat_at(i).map(|p| (i, p)))
                .collect();
            for (p, fwd) in lamps {
                if let Some(&(_, b)) = hang.iter().find(|(_, b)| {
                    let d = *b - p;
                    d.length() < LAMPS_NEAR && d.normalize_or_zero().dot(fwd) > LAMPS_CONE
                }) {
                    self.disturb(b, 1.0, "a car's lamps");
                }
            }
        }
    }

    /// The sounds made since last tick (`Game::sound` keeps them for the bats too): a shot, a
    /// blast, a crash, a knock, each within its reach of a colony disturbing it.
    fn bats_heard(&mut self) {
        let heard = std::mem::take(&mut self.bats.heard);
        for (at, what, reach) in heard {
            let r = match what {
                // (a player's footsteps and thuds as far as they carry, spawnzs2)
                "step" | "thud" => reach,
                "pistol" | "rifle" | "shotgun" => HEAR_SHOT,
                "blast" => HEAR_BLAST,
                "crash" => HEAR_CRASH,
                "gore" => 12.0,
                _ => 6.0,
            };
            self.disturb(at, r, "a sound");
        }
    }

    /// The cars that hold bats: a door of one open (or gone) lets them out.
    fn car_doors(&mut self) {
        let mut opened = Vec::new();
        let mut keep = Vec::new();
        for (slot, doors) in std::mem::take(&mut self.bats.cars) {
            let gone = self
                .vehs
                .get(slot)
                .is_none_or(|v| v.built.panels.is_empty());
            let open = doors.iter().any(|&i| !self.door_shut(slot, i));
            if open && !gone {
                opened.push(slot);
            }
            if !(open || gone) {
                keep.push((slot, doors));
            }
        }
        self.bats.cars = keep;
        for slot in opened {
            let tick = self.tick;
            let flock = self.new_flock();
            let night = self.bats_share() > 0.0;
            let door = self.open_door_of_any(slot);
            let mut n = 0;
            for i in 0..self.bats.list.len() {
                let b = &mut self.bats.list[i];
                if b.home == Home::Car(slot) && b.doing == Doing::Inside {
                    b.out_at = Some(tick + 4 + n * 9);
                    b.flock = flock;
                    b.goal = if night {
                        Goal::Lamp
                    } else {
                        Goal::Flee(door, tick + ((FLEE_SECS + 1.0) / DT) as u64)
                    };
                    n += 1;
                }
            }
            if n > 0 {
                self.bats.cars_opened += 1;
                println!(
                    "play: {n} bats out of the {} (slot {slot}) as its door opened",
                    self.vehs[slot].model
                );
                self.event("bats", door, json!({"n": n}));
            }
        }
        // a car's bats come out through the door it was let out by: their home is the car until out
        // (then a colony with room)
    }

    /// A door of car `slot` (its middle; the car's if none).
    fn open_door_of_any(&self, slot: usize) -> Vec3 {
        let v = &self.vehs[slot];
        v.built
            .panels
            .iter()
            .enumerate()
            .filter(|(_, p)| p.id.starts_with("door"))
            .find(|(i, _)| !self.door_shut(slot, *i))
            .and_then(|(_, p)| pose(&self.world, p.body).map(|q| q.0))
            .or_else(|| pose(&self.world, v.built.chassis).map(|q| q.0))
            .unwrap_or(Vec3::ZERO)
    }

    /// The nearest spot with nobody at it, not gone, to `at`.
    fn free_spot(&self, at: Vec3) -> Option<usize> {
        let taken: HashSet<usize> = self
            .bats
            .list
            .iter()
            .filter(|b| b.doing != Doing::Gone)
            .filter_map(|b| match b.home {
                Home::Spot(k) => Some(k),
                _ => None,
            })
            .collect();
        (0..self.bats.spots.len())
            .filter(|k| !taken.contains(k) && !self.bats.spots[*k].gone)
            .min_by(|&a, &b| {
                self.bats.spots[a]
                    .at
                    .distance(at)
                    .total_cmp(&self.bats.spots[b].at.distance(at))
            })
    }

    /// Bat `i`, gone, back home if nobody is near it (a spot with room, its hulk).
    fn bat_back(&mut self, i: usize) {
        let home = self.bats.list[i].home;
        let at = match home {
            Home::Spot(k) if !self.bats.spots[k].gone => self.bats.spots[k].at,
            Home::Hulk(h) if self.junk.hulks.get(h).is_some_and(|h| !h.gone) => {
                self.bat_at(i).unwrap_or(Vec3::ZERO)
            }
            _ => {
                let Some(k) = self.free_spot(Vec3::ZERO) else {
                    return;
                };
                self.bats.list[i].home = Home::Spot(k);
                self.bats.spots[k].at
            }
        };
        if !(0..self.players.len()).all(|k| {
            self.player_at(k)
                .is_none_or(|p| p.distance(at) > BACK_CLEAR)
        }) {
            return;
        }
        match self.bats.list[i].home {
            Home::Spot(k) => {
                if let Err(e) = self.hang_at(i, k) {
                    eprintln!("play: a bat not back: {e}");
                    return;
                }
            }
            h => self.bat_inside(i, h),
        }
        let obj = self.bats.list[i].obj;
        self.objs[obj].parts = vis(false);
        self.added.push(obj);
    }

    /// Bat `i`'s state for flying.
    fn bat_state(&self, i: usize) -> Option<Flying> {
        let b = self.world.body(self.bats.list[i].body?).ok()?;
        Some(Flying {
            p: Vec3::from(b.position()),
            v: Vec3::from(b.linear_velocity()),
            q: Quat::from(b.rotation()),
            w: Vec3::from(b.angular_velocity()),
        })
    }

    /// Where bat `i` comes home to: the point it comes in by and its spot, or its hulk's window.
    fn home_point(&self, i: usize) -> Option<(Vec3, Option<Vec3>)> {
        match self.bats.list[i].home {
            Home::Spot(k) => {
                let s = &self.bats.spots[k];
                (!s.gone).then_some((s.come, Some(s.at)))
            }
            Home::Hulk(h) => {
                let hk = self.junk.hulks.get(h).filter(|h| !h.gone)?;
                let (p, q) = pose(&self.world, hk.body)?;
                Some((p + q * Vec3::Y * (hk.high + 0.6), None))
            }
            Home::Car(_) => None,
        }
    }

    /// One tick of bat `i` on the wing: where it wants to go, its wings' forces on its body; home, it
    /// takes hold of its spot or goes into its hulk.
    fn fly_bat(&mut self, i: usize, out: f32, people: &[Vec3], flying: &[(u32, Vec3)]) {
        let tick = self.tick;
        let Some(s) = self.bat_state(i) else {
            return;
        };
        let Some(body) = self.bats.list[i].body else {
            return;
        };
        let seed = self.bats.list[i].seed;
        let speed = SPEED * (0.9 + 0.2 * share(seed, 9));
        // someone near it keeps it out
        if people.iter().any(|p| p.distance(s.p) < HOME_FAR) {
            self.bats.list[i].seen = tick;
        }
        // a car's bat out: its home is now a colony with room
        if let Home::Car(_) = self.bats.list[i].home
            && let Some(k) = self.free_spot(s.p)
        {
            self.bats.list[i].home = Home::Spot(k);
        }
        // when to go home: its turn over (the moon up, the sun), nobody near
        let lonely = (tick - self.bats.list[i].seen) as f32 * DT > LONELY;
        let home = self.home_point(i);
        let wants = self.wants_out(i, out);
        let goal = self.bats.list[i].goal;
        let goal = match goal {
            Goal::Lamp if !wants || lonely => Goal::Home,
            Goal::Flee(_, until) if tick >= until => {
                if wants {
                    Goal::Lamp
                } else {
                    Goal::Loiter(tick + (lerp(LOITER_SECS, share(seed, tick)) / DT) as u64)
                }
            }
            Goal::Loiter(until) if tick >= until || wants => {
                if wants {
                    Goal::Lamp
                } else {
                    Goal::Home
                }
            }
            g => g,
        };
        if goal == Goal::Home && self.bats.list[i].goal != Goal::Home {
            self.bats.list[i].home_since = tick;
        }
        self.bats.list[i].goal = goal;
        // (home too long without getting there: the nearest colony with room is home now)
        if goal == Goal::Home && (tick - self.bats.list[i].home_since) as f32 * DT > HOME_GIVE_UP {
            self.bats.list[i].home_since = tick;
            self.bats.list[i].swoop = false;
            if let Some(k) = self.free_spot(s.p) {
                self.bats.list[i].home = Home::Spot(k);
            }
        }
        let flock = self.bats.list[i].flock;
        let mut wish = match goal {
            Goal::Lamp => self.lamp_wish(i, &s, speed),
            Goal::Flee(from, _) => {
                let away = (s.p - from).with_y(0.0).normalize_or(s.q * Vec3::Z);
                (away + Vec3::Y * 0.35).normalize() * FLEE
            }
            Goal::Loiter(_) => {
                // (round over the way it comes in, clear of what it hangs under)
                let c = match home {
                    Some((come, Some(spot))) => {
                        come + (come - spot).with_y(0.0).normalize_or_zero() * LOITER_OUT
                            + Vec3::Y * LOITER_UP
                    }
                    Some((come, None)) => come + Vec3::Y * LOITER_UP,
                    None => s.p,
                };
                ring(
                    &s,
                    c,
                    lerp(LOITER_RING, share(seed, 4)),
                    c.y,
                    if seed % 2 == 0 { 1.0 } else { -1.0 },
                    speed,
                )
            }
            Goal::Home => match home {
                None => {
                    // (nowhere to go home to: a colony with room)
                    if let Some(k) = self.free_spot(s.p) {
                        self.bats.list[i].home = Home::Spot(k);
                    }
                    self.lamp_wish(i, &s, speed)
                }
                Some((come, spot)) => {
                    // (its feet at its spot however it got there: it takes hold; by a wall, slow and
                    // near, it crawls the last of the way up it)
                    let wall =
                        matches!(self.bats.list[i].home, Home::Spot(k) if self.bats.spots[k].wall);
                    let feet = s.p + s.q * (Vec3::Z * -FEET);
                    if let Some(spot) = spot
                        && (feet.distance(spot) < GRAB_REACH
                            || (wall
                                && feet.distance(spot) < CRAWL_REACH
                                && s.v.length() < CRAWL_UNDER))
                    {
                        self.bat_grabs(i);
                        return;
                    }
                    let swoop = self.bats.list[i].swoop;
                    let near = s.p.distance(come);
                    let passing = near < 4.0 && s.v.dot(come - s.p) < 0.0;
                    if let Some(spot) = spot
                        && (swoop || near < 2.5 || passing)
                    {
                        self.bats.list[i].swoop = true;
                        // its feet into the spot
                        let feet = s.p + s.q * (Vec3::Z * -FEET);
                        if feet.distance(spot) < GRAB_REACH {
                            self.bat_grabs(i);
                            return;
                        }
                        // overshot or too fast: round again
                        if s.p.y > spot.y + 0.3 || s.p.distance(spot) > COME_OUT * 2.0 {
                            self.bats.list[i].swoop = false;
                        }
                        (spot - s.p).normalize_or_zero() * SWOOP
                    } else if spot.is_none()
                        && (near < HULK_IN || (near < HULK_IN * 2.0 && s.v.dot(come - s.p) < 0.0))
                    {
                        // into its hulk
                        let h = self.bats.list[i].home;
                        self.bat_inside(i, h);
                        self.bats.home_again += 1;
                        return;
                    } else {
                        // far off, at its height over the town; near, down to where it comes in,
                        // lined up on its way in (from the far side of the point, away from the spot)
                        let d = (come - s.p).with_y(0.0);
                        let y = if d.length() > 25.0 {
                            come.y.max(7.0)
                        } else {
                            come.y
                        };
                        let lead = spot
                            .map_or(Vec3::ZERO, |sp| (come - sp).with_y(0.0).normalize_or_zero());
                        let aim = if d.length() > 8.0 && d.length() < 25.0 {
                            come + lead * 4.0
                        } else {
                            come
                        };
                        let to = aim.with_y(y) - s.p;
                        let sp = if spot.is_none() && d.length() < 6.0 {
                            SWOOP
                        } else {
                            speed
                        };
                        to.normalize_or_zero() * sp
                    }
                }
            },
        };
        let swooping = self.bats.list[i].swoop && goal == Goal::Home;
        // (stuck a moment ago: up and away from what holds it, whatever it was doing)
        if let Some((away, until)) = self.bats.list[i].unstick {
            if tick < until {
                wish = away * speed;
            } else {
                self.bats.list[i].unstick = None;
            }
        }
        // keep off the flock, off players
        for &(f, p) in flying {
            let d = s.p - p;
            let l = d.length();
            if f == flock && l > 1e-3 && l < APART {
                wish += d / l * (APART - l) * 4.0;
            }
        }
        for p in people {
            let head = *p + Vec3::Y * 1.2;
            let d = s.p - head;
            let l = d.length();
            if l < SHY && l > 1e-3 {
                wish += d / l * (SHY - l) * 4.0;
            }
        }
        // what is ahead, and the ground
        if !swooping {
            // (more often while something is near)
            let look = if self.bats.list[i].avoid == Vec3::ZERO {
                LOOK_EVERY
            } else {
                2
            };
            let ground = if self.bats.list[i].low == 0.0 {
                GROUND_EVERY
            } else {
                4
            };
            if (tick + seed) % look == 0 {
                let ahead = s.v.normalize_or(s.q * Vec3::Z);
                let len = s.v.length() * LOOK_S + 1.2;
                let ray = oxijolt::RayCast::new(v3(s.p), (ahead * len).into());
                let hit = self
                    .world
                    .cast_ray(&ray, &QueryFilter::new().exclude_body(body))
                    .ok()
                    .flatten();
                let avoid = hit.map_or(Vec3::ZERO, |h| {
                    Vec3::from(h.normal) * (1.0 - h.fraction) * 9.0
                });
                self.bats.list[i].avoid = avoid;
            }
            if (tick + seed) % ground == 0 {
                let ray =
                    oxijolt::RayCast::new(v3(s.p), (Vec3::NEG_Y * (CLEAR_ABOVE + 1.0)).into());
                let hit = self
                    .world
                    .cast_ray(&ray, &QueryFilter::new().exclude_body(body))
                    .ok()
                    .flatten();
                self.bats.list[i].low = hit.map_or(0.0, |h| {
                    (CLEAR_ABOVE - (CLEAR_ABOVE + 1.0) * h.fraction).max(0.0)
                });
            }
            wish += self.bats.list[i].avoid + Vec3::Y * self.bats.list[i].low * 2.5;
        }
        let wish = wish.clamp_length_max(FLEE + 1.0);
        // on the ground and slow: it springs up
        if s.v.length() < SPRING_UNDER && tick >= self.bats.list[i].sprang + SPRING_EVERY {
            let ray = oxijolt::RayCast::new(v3(s.p), (Vec3::NEG_Y * 0.6).into());
            if let Ok(Some(_)) = self
                .world
                .cast_ray(&ray, &QueryFilter::new().exclude_body(body))
            {
                self.bats.list[i].sprang = tick;
                // (away from a wall it leans on, else the way it wants to go)
                let off = self.bats.list[i].avoid.with_y(0.0);
                let fwd = if off.length() > 0.1 {
                    off.normalize()
                } else {
                    wish.with_y(0.0).normalize_or(s.q * Vec3::Z)
                };
                let kick = (Vec3::Y * SPRING[0] + fwd * SPRING[1]) * flight::MASS;
                if let Ok(mut bb) = self.world.body_mut(body) {
                    let _ = bb.add_impulse(kick.into());
                }
                self.bats.list[i].push += kick / DT;
            }
        }
        // the stuck rule: no way made, it gives up where it was going
        let (was, when) = self.bats.list[i].made_way;
        if s.p.distance(was) > STUCK_M {
            self.bats.list[i].made_way = (s.p, tick);
        } else if (tick - when) as f32 * DT > STUCK_S {
            self.bats.list[i].made_way = (s.p, tick);
            self.bats.list[i].swoop = false;
            let away = (self.bats.list[i].avoid.normalize_or(Vec3::ZERO) + Vec3::Y).normalize();
            self.bats.list[i].unstick = Some((away, tick + (UNSTICK_S / DT) as u64));
        }
        let out = self.bats.list[i].pilot.fly(&s, wish, DT);
        if let Ok(mut bb) = self.world.body_mut(body) {
            for (f, at) in out.forces {
                let _ = bb.add_force_at_point(f.into(), v3(at));
            }
            let _ = bb.add_force(out.drag.into());
            let _ = bb.add_torque(out.torque.into());
        }
        self.bats.list[i].push += out.total();
    }

    /// The velocity bat `i` wants circling its flock's lamp, or going to the next.
    fn lamp_wish(&mut self, i: usize, s: &Flying, speed: f32) -> Vec3 {
        let tick = self.tick;
        let fid = self.bats.list[i].flock;
        let seed = self.bats.list[i].seed;
        let home = self.home_point(i).map_or(s.p, |h| h.0);
        let mut f = self.bats.flocks.get(&fid).copied().unwrap_or(Flock {
            lamp: None,
            until: 0,
            turn: 1.0,
            hops: 0,
        });
        if let Some(l) = self.bats.demo_lamp {
            f.lamp = Some(l);
            f.until = u64::MAX;
            self.bats.flocks.insert(fid, f);
        }
        if f.lamp.is_none() || tick >= f.until {
            // the next lamp: within a hop of the last (of home, at first), near a player rather
            let from = f.lamp.unwrap_or(home);
            let people: Vec<Vec3> = (0..self.players.len())
                .filter_map(|k| self.player_at(k))
                .collect();
            let mut best: Option<(f32, Vec3)> = None;
            let lamps = self.bats.lamps.clone();
            // (in sight of where it is, flying from lamp to lamp along the streets, not into walls)
            let from_eye = f.lamp.map_or(s.p, |l| l - Vec3::Y * 0.8);
            let any_near = lamps.iter().any(|l| {
                l.distance(from) <= LAMP_HOP[1] * 2.0
                    && people.iter().any(|p| p.distance(*l) < LAMP_NEAR_PLAYER)
            });
            for (j, l) in lamps.iter().enumerate() {
                let d = l.distance(from);
                let first = f.lamp.is_none();
                if (!first && d < LAMP_HOP[0]) || d > LAMP_HOP[1] * if first { 2.0 } else { 1.0 } {
                    continue;
                }
                // (near a player, as long as some lamp is)
                let near = people.iter().any(|p| p.distance(*l) < LAMP_NEAR_PLAYER);
                if (any_near && !near)
                    || !self.lamp_open(*l)
                    || !self.clear_way(from_eye, *l - Vec3::Y * 0.8)
                {
                    continue;
                }
                let w = share(fid as u64 ^ (f.hops as u64) << 32, j as u64)
                    * if near { 3.0 } else { 1.0 };
                if best.is_none_or(|b| w > b.0) {
                    best = Some((w, *l));
                }
            }
            let next = best.map_or(home + Vec3::Y * 3.0, |b| b.1);
            // (circled that long once there: the way there at its speed counted on top)
            let way = next.distance(s.p) / speed;
            f.lamp = Some(next);
            f.until =
                tick + ((way + lerp(LAMP_SECS, share(fid as u64, f.hops as u64 + 11))) / DT) as u64;
            f.hops += 1;
            self.bats.flocks.insert(fid, f);
        }
        let c = f.lamp.unwrap_or(home);
        let r = lerp(RING, share(seed, 21));
        // (rising and falling round it, and now and then a dip after a moth)
        let t = tick as f32 * DT;
        let bob = (t * 0.9 + share(seed, 22) * 6.3).sin() * 0.8;
        let dip = (t * 1.7 + share(seed, 24) * 6.3).sin().max(0.0).powi(6) * DIP;
        let y = c.y + lerp(RING_UP, share(seed, 23)) + bob - dip;
        ring(s, c, r, y, f.turn, speed)
    }

    /// Whether nothing solid stands between `a` and `b`.
    fn clear_way(&self, a: Vec3, b: Vec3) -> bool {
        let ray = oxijolt::RayCast::new(v3(a), (b - a).into());
        self.world
            .cast_ray(&ray, &QueryFilter::new())
            .ok()
            .flatten()
            .is_none_or(|h| {
                h.fraction > 0.97
                    || self
                        .world
                        .body(h.body)
                        .is_ok_and(|b| b.motion_type() != MotionType::Static)
            })
    }

    /// Whether there is room to circle lamp `l`: of eight ways out from just under it, at most one
    /// meets something within `RING`'s outer radius (looked at once a lamp, then kept).
    fn lamp_open(&mut self, l: Vec3) -> bool {
        let key = (
            (l.x * 10.0) as i32,
            (l.y * 10.0) as i32,
            (l.z * 10.0) as i32,
        );
        if let Some(&open) = self.bats.lamp_open.get(&key) {
            return open;
        }
        let from = l - Vec3::Y * 0.6;
        let hits = (0..8)
            .filter(|k| {
                let a = *k as f32 * std::f32::consts::FRAC_PI_4;
                let way = Vec3::new(a.cos(), 0.0, a.sin()) * RING[1];
                let ray = oxijolt::RayCast::new(v3(from), way.into());
                self.world
                    .cast_ray(&ray, &QueryFilter::new())
                    .ok()
                    .flatten()
                    .is_some()
            })
            .count();
        let open = hits <= 1;
        self.bats.lamp_open.insert(key, open);
        open
    }

    /// Bat `i` reaches for its spot: its wings folded in, its claws pulling (`claw`).
    fn bat_grabs(&mut self, i: usize) {
        let tick = self.tick;
        self.bats.list[i].doing = Doing::Grab(tick);
        if let Some(body) = self.bats.list[i].body
            && let Ok(shape) = folded_shape()
            && let Ok(mut bb) = self.world.body_mut(body)
        {
            let _ = bb.set_shape(&shape, Some(flight::MASS), oxijolt::Activation::Activate);
        }
        self.claw(i, tick);
    }

    /// Bat `i`'s claws pulling it the last of the way to its spot; there, it hangs (folded, joined);
    /// too long and it goes round again.
    fn claw(&mut self, i: usize, since: u64) {
        let Home::Spot(k) = self.bats.list[i].home else {
            self.bats.list[i].doing = Doing::Fly;
            return;
        };
        let Some(s) = self.bat_state(i) else {
            return;
        };
        let Some(body) = self.bats.list[i].body else {
            return;
        };
        let (spot, holds) = (self.bats.spots[k].at, self.bats.spots[k].body);
        let feet = s.p + s.q * (Vec3::Z * -FEET);
        let d = spot - feet;
        if d.length() < 0.06 {
            let joint = self.world.create_constraint(
                body,
                holds,
                &PointConstraintSettings::new(v3(spot)).point1(v3(feet)),
            );
            match joint {
                Ok(j) => {
                    self.bats.list[i].joint = Some(j);
                    self.bats.list[i].doing = Doing::Hang;
                    self.bats.list[i].goal = Goal::Home;
                    self.bats.home_again += 1;
                    if let Ok(shape) = folded_shape()
                        && let Ok(mut bb) = self.world.body_mut(body)
                    {
                        let _ =
                            bb.set_shape(&shape, Some(flight::MASS), oxijolt::Activation::Activate);
                    }
                }
                Err(e) => {
                    eprintln!("play: a bat could not take hold: {e}");
                    self.bats.list[i].doing = Doing::Fly;
                }
            }
            return;
        }
        let wall = self.bats.spots[k].wall;
        let (ticks, reach) = if wall {
            (CLAW_TICKS * 3, CRAWL_REACH * 1.2)
        } else {
            (CLAW_TICKS, GRAB_REACH * 1.5)
        };
        if self.tick > since + ticks || d.length() > reach {
            self.bats.list[i].doing = Doing::Fly;
            self.bats.list[i].swoop = false;
            self.bats.list[i].unstick = Some((Vec3::NEG_Y, self.tick + 20));
            if let Ok(shape) = spread_shape()
                && let Ok(mut bb) = self.world.body_mut(body)
            {
                let _ = bb.set_shape(&shape, Some(flight::MASS), oxijolt::Activation::Activate);
            }
            return;
        }
        let w = flight::MASS * flight::G;
        let f = ((d * CLAW_PULL - s.v * CLAW_DAMP) * flight::MASS + Vec3::Y * w)
            .clamp_length_max(CLAW_MOST * w);
        let t = flight::turn_to(&s, flight::facing(Vec3::NEG_Y, s.q * Vec3::Y)) * 0.3;
        if let Ok(mut bb) = self.world.body_mut(body) {
            let _ = bb.add_force_at_point(f.into(), v3(feet));
            let _ = bb.add_torque(t.into());
        }
        self.bats.list[i].push = f;
    }

    /// After the world's step: a knock past what its wings did kills a bat.
    pub(crate) fn bats_after(&mut self) {
        if !self.bats.made {
            return;
        }
        let g = Vec3::Y * -9.81;
        for i in 0..self.bats.list.len() {
            let doing = self.bats.list[i].doing;
            let Some(body) = self.bats.list[i].body else {
                continue;
            };
            if matches!(doing, Doing::Dead(_) | Doing::Inside | Doing::Gone) {
                continue;
            }
            let Ok(b) = self.world.body(body) else {
                continue;
            };
            if !b.is_active() {
                self.bats.list[i].vel = Vec3::ZERO;
                self.bats.list[i].push = Vec3::ZERO;
                continue;
            }
            let v = Vec3::from(b.linear_velocity());
            let bat = &self.bats.list[i];
            let (dv, bar) = match doing {
                Doing::Fly => {
                    let expect = bat.vel + (bat.push / flight::MASS + g) * DT;
                    let bar = if v.length() < expect.length() {
                        KILL_DV_BUMP
                    } else {
                        KILL_DV
                    };
                    ((v - expect).length(), bar)
                }
                _ => ((v - bat.vel).length(), KILL_DV_HANGING),
            };
            self.bats.list[i].vel = v;
            self.bats.list[i].push = Vec3::ZERO;
            if dv > bar {
                self.bat_dies(i, &format!("struck ({dv:.1} m/s in a tick)"));
            }
        }
    }

    /// Bat `i` dies: it lets go of anything, stops beating, its wings spread, and falls; the rest of
    /// its colony, if it hung, burst out.
    pub(crate) fn bat_dies(&mut self, i: usize, why: &str) {
        let tick = self.tick;
        let was = self.bats.list[i].doing;
        if matches!(was, Doing::Dead(_) | Doing::Gone | Doing::Inside) {
            return;
        }
        let at = self.bat_at(i).unwrap_or(Vec3::ZERO);
        if let Some(j) = self.bats.list[i].joint.take() {
            let _ = self.world.remove_constraint(j);
        }
        if let Some(body) = self.bats.list[i].body
            && let Ok(shape) = spread_shape()
            && let Ok(mut bb) = self.world.body_mut(body)
        {
            let _ = bb.set_shape(&shape, Some(flight::MASS), oxijolt::Activation::Activate);
        }
        self.bats.list[i].doing = Doing::Dead(tick);
        self.bats.deaths += 1;
        let obj = self.bats.list[i].obj;
        self.objs[obj].parts = vis(true);
        self.added.push(obj);
        println!(
            "play: a bat died at ({:.1}, {:.1}, {:.1}): {why}",
            at.x, at.y, at.z
        );
        self.event("bat_dies", at, json!({}));
        if was == Doing::Hang {
            self.disturb(at, BURST, "one of them struck");
        }
    }

    /// Player `k`'s lit blade through bats: swept from where it was last tick to where it is (its
    /// points and the ways between them), a bat within `BLADE_MEETS` of it dies.
    pub(crate) fn blade_on_bats(&mut self, k: usize) {
        if !self.bats.made {
            return;
        }
        let id = self.players[k].id;
        let Some(now) = self.players[k].blade.clone() else {
            self.bats.blades.remove(&id);
            return;
        };
        let was = self
            .bats
            .blades
            .insert(id, (self.tick, now.clone()))
            .filter(|w| w.0 + 1 == self.tick && w.1.len() == now.len())
            .map(|w| w.1)
            .unwrap_or_else(|| now.clone());
        // the blade at five places between last tick and this, each a line through its points
        let lines: Vec<Vec<Vec3>> = (0..=4)
            .map(|t| {
                let t = t as f32 / 4.0;
                was.iter().zip(&now).map(|(a, b)| a.lerp(*b, t)).collect()
            })
            .collect();
        for i in 0..self.bats.list.len() {
            if !matches!(
                self.bats.list[i].doing,
                Doing::Fly | Doing::Hang | Doing::Grab(_)
            ) {
                continue;
            }
            let Some(p) = self.bat_at(i) else {
                continue;
            };
            let near = lines.iter().any(|pts| {
                pts.windows(2).any(|w| {
                    let (a, b) = (w[0], w[1]);
                    let ab = b - a;
                    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                    (a + ab * t).distance(p) < BLADE_MEETS
                })
            });
            if near {
                self.bat_dies(i, "the sword");
            }
        }
    }

    /// The bat whose body `b` is, if any.
    pub(crate) fn bat_of_body(&self, b: BodyId) -> Option<usize> {
        if !self.bats.made {
            return None;
        }
        self.bats.list.iter().position(|x| x.body == Some(b))
    }

    /// An impulse on body `b` as it reaches it: on a bat, at most what changes its speed by
    /// `KNOCK_MOST` (a round goes through so small a body, a fist sends it off).
    pub(crate) fn bat_knock(&self, b: BodyId, impulse: Vec3) -> Vec3 {
        if self.bat_of_body(b).is_some() {
            impulse.clamp_length_max(flight::MASS * KNOCK_MOST)
        } else {
            impulse
        }
    }

    /// A plot re-made takes the spots on it: their bats fly off (D-176), a car's bats go with it.
    pub(crate) fn bats_plot_gone(&mut self, area: &[Vec<[f32; 2]>]) {
        if !self.bats.made {
            return;
        }
        // (a re-made plot is outlines since D-180's layouts, each a polygon)
        let inside = |p: Vec3| area.iter().any(|a| city::streets::in_poly(a, [p.x, p.z]));
        for k in 0..self.bats.spots.len() {
            if inside(self.bats.spots[k].at) {
                self.bats.spots[k].gone = true;
            }
        }
        let tick = self.tick;
        for i in 0..self.bats.list.len() {
            let b = &self.bats.list[i];
            if let (Home::Spot(k), Doing::Hang) = (b.home, b.doing)
                && self.bats.spots[k].gone
            {
                let at = self.bats.spots[k].at;
                self.bat_let_go(i);
                self.bats.list[i].goal = Goal::Flee(at - Vec3::Y, tick + (FLEE_SECS / DT) as u64);
            }
        }
    }

    /// After the day's plots are made: the new alleys' walls looked at for colonies.
    pub(crate) fn bats_town_settled(&mut self) {
        if !self.bats.made {
            return;
        }
        let have: Vec<Vec3> = self.bats.colonies.iter().map(|c| c.at).collect();
        for (place, spots) in self.alley_colonies(ALLEY_EACH) {
            let at = spots.iter().map(|s| s.0).sum::<Vec3>() / spots.len() as f32;
            if have.iter().any(|c| c.distance(at) < 3.0) {
                continue;
            }
            let c = self.bats.colonies.len();
            self.bats.colonies.push(Colony { at, place });
            for (p, body, come) in spots {
                self.bats.spots.push(Spot {
                    at: p,
                    body,
                    come,
                    colony: c,
                    gone: false,
                    wall: place != "under the bridge",
                });
            }
        }
        // (and some back into cars, by the new day)
        let day = self.town.plan.day as u64;
        if let Err(e) = self.car_bats(day.max(1)) {
            eprintln!("play: bats into cars: {e}");
        }
    }

    /// How many bats are doing what: (hanging, inside, on the wing, holding on, dead, gone).
    pub(crate) fn bats_count(&self) -> [usize; 6] {
        let mut n = [0; 6];
        for b in &self.bats.list {
            n[match b.doing {
                Doing::Hang => 0,
                Doing::Inside => 1,
                Doing::Fly => 2,
                Doing::Grab(_) => 3,
                Doing::Dead(_) => 4,
                Doing::Gone => 5,
            }] += 1;
        }
        n
    }
}

impl Game {
    /// For pictures, `PLAY_BATS_DEMO=what[,secs]`, `secs` (3) after the first player joins: `dusk` the sun (up
    /// since the start, every bat at home) setting five seconds on with the moon down (they pour
    /// out); `lamps` the moon down, every flock to the lamp nearest the player; `car` the car
    /// holding bats nearest the player, its driver's door opened three seconds on. Each says where
    /// in the log.
    pub(crate) fn bats_demo(&mut self) {
        let Ok(spec) = std::env::var("PLAY_BATS_DEMO") else {
            return;
        };
        let (what, after) = match spec.split_once(',') {
            Some((w, a)) => (w.to_string(), a.parse().unwrap_or(3.0)),
            None => (spec.clone(), 3.0f32),
        };
        // (the dusk's sun set on its tick, as the switch's time running out sets it)
        if let Some(t) = self.bats.demo_sunset
            && self.tick >= t
        {
            self.bats.demo_sunset = None;
            let at = self.sun.as_ref().map_or(Vec3::ZERO, |s| s.pivot());
            if let Some(sw) = self.sun.as_mut() {
                sw.on_at = None;
            }
            self.settings.sky_due = true;
            self.event("sun", at, json!({"on": false, "set": true}));
            println!("bats demo: the sun set");
        }
        // (the burst's colony disturbed on its tick)
        if let Some((t, at)) = self.bats.demo_burst
            && self.tick >= t
        {
            self.bats.demo_burst = None;
            self.disturb(at, 1.0, "the demo");
        }
        if let Some((t, slot, door)) = self.bats.demo_door
            && self.tick >= t
        {
            self.bats.demo_door = None;
            let ok = self.open_door(slot, door, None);
            println!("bats demo: the door opened ({ok})");
        }
        // (the dusk's and the burst's sun up from the start: every bat at home)
        if (what == "dusk" || what == "burst")
            && self.bats.made
            && self.bats.demo_from.is_none()
            && let Some(sw) = self.sun.as_mut()
            && sw.on_at.is_none()
        {
            sw.on_at = Some(self.tick);
            self.settings.sky_due = true;
        }
        if let Some(l) = self.bats.demo_lamp
            && self.tick % 300 == 0
        {
            let n = self.bats_count();
            let near = self
                .bats
                .list
                .iter()
                .filter(|b| b.doing == Doing::Fly)
                .filter_map(|b| b.body.and_then(|x| pose(&self.world, x)))
                .filter(|p| p.0.distance(l) < 15.0)
                .count();
            println!(
                "bats demo: {} on the wing, {near} within 15 m of the lamp",
                n[2]
            );
        }
        if !self.bats.made || self.players.is_empty() || self.bats.demo_done {
            return;
        }
        let since = *self.bats.demo_from.get_or_insert(self.tick);
        if ((self.tick - since) as f32) * DT < after {
            return;
        }
        self.bats.demo_done = true;
        let me = self.player_at(0).unwrap_or(Vec3::ZERO);
        match what.as_str() {
            "dusk" => {
                // (the sun up since the start, setting 5 s from now with the moon down: they pour out)
                self.settings.moon = 0.7;
                self.bats.demo_sunset = Some(self.tick + (5.0 / DT) as u64);
                let c = self
                    .bats
                    .colonies
                    .iter()
                    .filter(|c| c.place == "under the bridge")
                    .min_by(|a, b| a.at.distance(me).total_cmp(&b.at.distance(me)));
                if let Some(c) = c {
                    let come = self
                        .bats
                        .spots
                        .iter()
                        .find(|s| s.at.distance(c.at) < 3.0)
                        .map_or(c.at, |s| s.come);
                    println!(
                        "bats demo: dusk, the sun sets in 5 s; the colony at ({:.1}, {:.2}, {:.1}) comes in by ({:.1}, {:.2}, {:.1})",
                        c.at.x, c.at.y, c.at.z, come.x, come.y, come.z
                    );
                }
            }
            "burst" => {
                // (the colony under the bridge nearest the player, burst 4 s on, in the sun)
                let c = self
                    .bats
                    .colonies
                    .iter()
                    .filter(|c| c.place == "under the bridge")
                    .map(|c| c.at)
                    .min_by(|a, b| a.distance(me).total_cmp(&b.distance(me)));
                if let Some(at) = c {
                    let come = self
                        .bats
                        .spots
                        .iter()
                        .find(|s| s.at.distance(at) < 3.0)
                        .map_or(at, |s| s.come);
                    self.bats.demo_burst = Some((self.tick + (4.0 / DT) as u64, at));
                    println!(
                        "bats demo: burst in 4 s, the colony at ({:.1}, {:.2}, {:.1}) comes in by ({:.1}, {:.2}, {:.1})",
                        at.x, at.y, at.z, come.x, come.y, come.z
                    );
                }
            }
            "lamps" => {
                self.settings.moon = 0.7;
                // (the nearest the player with room round it, and the way most open from it)
                // (the colony under the bridge nearest the player, and the open lamp nearest where it
                // comes in that it can see)
                let come = self
                    .bats
                    .spots
                    .iter()
                    .filter(|s| self.bats.colonies[s.colony].place == "under the bridge")
                    .map(|s| s.come)
                    .min_by(|a, b| a.distance(me).total_cmp(&b.distance(me)))
                    .unwrap_or(me);
                let mut lamps = self.bats.lamps.clone();
                lamps.sort_by(|a, b| a.distance(come).total_cmp(&b.distance(come)));
                let lamp = lamps
                    .into_iter()
                    .find(|l| self.lamp_open(*l) && self.clear_way(come, *l - Vec3::Y * 0.8));
                self.bats.demo_lamp = lamp;
                if let Some(l) = lamp {
                    let from = l - Vec3::Y * 0.6;
                    let way = (0..16)
                        .map(|k| {
                            let a = k as f32 * std::f32::consts::TAU / 16.0;
                            let w = Vec3::new(a.cos(), 0.0, a.sin());
                            let ray = oxijolt::RayCast::new(v3(from), (w * 30.0).into());
                            let f = self
                                .world
                                .cast_ray(&ray, &QueryFilter::new())
                                .ok()
                                .flatten()
                                .map_or(1.0, |h| h.fraction);
                            (f, w)
                        })
                        .fold((0.0f32, Vec3::X), |b, x| if x.0 > b.0 { x } else { b })
                        .1;
                    // (the player halfway between the colony and the lamp: near enough to both for
                    // the colony to go out and the bats to be sent)
                    let mid = (come + l) * 0.5;
                    let floor = self.floor_at(mid.x, mid.z, mid.y + 10.0);
                    if let Some(cid) = self.players.first().and_then(|p| p.character)
                        && let Ok(mut c) = self.world.character_mut(cid)
                    {
                        let _ = c.set_position(v3(mid.with_y(floor + 0.05)));
                    }
                    println!(
                        "bats demo: lamps, every flock to the lamp at ({:.1}, {:.2}, {:.1}), open toward ({:.2}, {:.2})",
                        l.x, l.y, l.z, way.x, way.z
                    );
                }
            }
            "car" => {
                // (the best lit of them, under a street lamp)
                let cars: Vec<(usize, Vec<usize>, Vec3, Quat)> = self
                    .bats
                    .cars
                    .iter()
                    .filter_map(|(slot, doors)| {
                        pose(&self.world, self.vehs[*slot].built.chassis)
                            .map(|(p, q)| (*slot, doors.clone(), p, q))
                    })
                    .collect();
                let best = cars
                    .into_iter()
                    .map(|c| (self.den.light.at(c.2), c))
                    .max_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|x| x.1);
                if let Some((slot, doors, p, q)) = best {
                    let door = self.seat_door(slot, None).unwrap_or(doors[0]);
                    let d = pose(&self.world, self.vehs[slot].built.panels[door].body)
                        .map_or(p, |x| x.0);
                    let fwd = q * Vec3::Z;
                    println!(
                        "bats demo: car, the {} at ({:.1}, {:.2}, {:.1}) facing ({:.2}, {:.2}), its door at ({:.1}, {:.2}, {:.1}) opens in 3 s",
                        self.vehs[slot].model, p.x, p.y, p.z, fwd.x, fwd.z, d.x, d.y, d.z
                    );
                    self.bats.demo_door = Some((self.tick + (3.0 / DT) as u64, slot, door));
                }
            }
            _ => {}
        }
    }
}

/// The velocity that takes a body at `s` round a ring about `c` of radius `r` at height `y`, `turn`
/// +1 anticlockwise seen from above, at `speed`; from afar, toward it.
fn ring(s: &Flying, c: Vec3, r: f32, y: f32, turn: f32, speed: f32) -> Vec3 {
    let d = (s.p - c).with_y(0.0);
    let dist = d.length();
    let up = Vec3::Y * ((y - s.p.y) * 1.2).clamp(-3.0, 3.0);
    if dist > r + 8.0 {
        return (c.with_y(y) - s.p).normalize_or_zero() * speed + up * 0.5;
    }
    let out = d / dist.max(0.1);
    let tang = Vec3::Y.cross(out) * turn;
    (tang * speed + out * (r - dist) * 1.2).clamp_length_max(speed * 1.2) + up
}
