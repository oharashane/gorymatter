//! The spider in the town (D-38; the owner, 2026-11-02: "let's keep pushing forward on the
//! spider"). Its walk drives its body here as it did in training: every decision the policy
//! sees what it saw there. Since D-48 the walk is gmgof's tetrapod (`lab::spider_gait`) on the
//! build made for it, a learned correction of at most 0.12 of each joint's travel on top
//! (`policies/spider/tetrapod.gmpl`): every tick the walk is steered toward the way it is
//! told and its pose plus the correction set as every joint's target, as `lab::spider::drive`
//! does in training. `PLAY_SPIDER_WALK` picks another walker: a policy file under the repo
//! (`policies/spider/walk.gmpl` is spider3's scramble, D-38, every joint's target outright),
//! or `gait` for the walk alone, nothing learned.
//!
//! What it is told is the only new thing: the way to the nearest player within `HUNT_RANGE`,
//! at its top speed from `FULL_FROM` out, easing to `CLOSE_SPEED` close; with nobody near it
//! is told to stand. A player on foot its cephalothorax touches, or who is within
//! `BITE_REACH` of its front, is bitten (killed, as a zombie's bite kills).
//!
//! Killed by a car (D-51; the owner, 2026-11-03: "the spider needs to be killable with a car at
//! high speed i think but shrugs off bullets and crates. and should damage the car
//! significantly"). It is its build `HEAVY` times as heavy with motors as many times as strong
//! (`Build::heavier`, so it walks as trained): what hits it meets that mass, and the cars' own
//! crash damage does the rest. A vehicle meeting any part of it closing at `KILL_KMH` or faster
//! kills it: its motors go off and it lies where it fell for `AGAIN_AFTER` s, then a new one
//! stands on open ground away from every player. It hunts whoever drives a beam car too.
//!
//! Legs (D-57; the owner, 2026-11-03: "for the spider, i don't think clipping a leg with the car
//! should kill it, just the main body ... i'm wondering if the sword should be able to take off
//! a leg though"). Only a vehicle meeting its body (the cephalothorax or the abdomen) at
//! `KILL_KMH` kills it; one meeting a leg that fast takes the leg off (`CAR_TAKES_LEGS`), and
//! slower the leg is only knocked about. The sword takes off the leg it passes through, at the
//! part it meets, as it cuts a zombie's; it never kills it. A leg off is loose: it lies where it
//! fell until the spider is gone, and the new one stands on all eight (the same bodies, the
//! hinges made again). A spider short of legs walks on what it has, its policy as trained, told
//! of each missing joint what `STAND_IN` says.
//!
//! Its wits since D-100 (`prowl`): routes on the smart zombies' walk grid, the dark, the alleys it
//! starts in, flanking, cutting off and backing off; rifle rounds and pellets take a leg at its red
//! joints (`rounds_on_spider_joints`). Not yet: webs, climbing.

use super::*;
use lab::spider::{self as sp, Build, Spider};
use std::sync::{Mutex, OnceLock};

/// The walker the town's spiders use unless `PLAY_SPIDER_WALK` says otherwise.
const DEFAULT_WALK: &str = "policies/spider/tetrapod.gmpl";

/// Spiders' collision groups from here (a vehicle's is its slot plus one): a spider's own parts
/// never collide with each other, as in training.
const GROUP: u32 = 1000;
/// It hunts the nearest player within this far (m), at full speed from `FULL_FROM` m out,
/// slowing to `CLOSE_SPEED` (a share of its top speed) as it reaches them.
const HUNT_RANGE: f32 = 50.0;
/// Going to a sound it heard (or where it lost someone), this share of its top speed (spawnzs2).
const HEARD_SPEED: f32 = 0.7;
pub(crate) const FULL_FROM: f32 = 10.0;
pub(crate) const CLOSE_SPEED: f32 = 0.4;
/// How fast it walks away from the hospital when someone it would be after is in its refuge (a
/// share of its top speed, D-86).
const LEAVE_SPEED: f32 = 0.5;
/// Its bite reaches this far beyond the front of its cephalothorax (m); its cephalothorax
/// touching you (within `TOUCH` m) bites too.
const BITE_REACH: f32 = 0.6;
const TOUCH: f32 = 0.05;
/// In a closed car its bite is its head or fangs touching them, within this (m, D-182).
const HEAD_TOUCH: f32 = 0.02;
/// Upside down or on its side (its back's up under `UPRIGHT`) this long (ticks), or fallen
/// below the world, it is stood up again where it lay.
const UPRIGHT: f32 = 0.2;
const DOWN_FOR: u32 = 300;
/// Where it is placed: open ground (a disk this wide with nothing standing on it) between
/// these distances from where players start.
const CLEAR: f32 = 3.5;
pub(crate) const PLACE_FROM: f32 = 60.0;
const PLACE_TO: f32 = 80.0;
/// The town's spider is its build this many times as heavy, its motors as many times as strong
/// (`Build::heavier`: it walks as trained; `Walker::town_build`).
const HEAVY: f32 = 10.0;
/// A vehicle meeting any part of it (within `STRUCK` m) closing at this or faster kills it
/// (km/h): its velocity less the spider's along the line between their middles, the most of
/// the last `CLOSING_TICKS` (what it meets first slows it). A vehicle is judged once its
/// middle is within its own half length and `NEAR` m of the spider's.
pub(crate) const KILL_KMH: f32 = 50.0;
const STRUCK: f32 = 0.15;
const CLOSING_TICKS: u64 = 8;
const NEAR: f32 = 3.0;
const JOLT: f32 = 0.5;
/// How far a beam car reaches from its frame's middle (m; the v4 jeep's nose is 2.4 m ahead).
const BEAM_REACH: f32 = 3.0;
/// Dead, its motors are off (its legs fold under its weight) and it lies so for `AGAIN_AFTER`
/// s; then it is gone and a new one stands on open ground at least `PLACE_FROM` m from every
/// player (tried again every `RETRY` s while there is none).
pub(crate) const AGAIN_AFTER: f32 = 60.0;
const RETRY: f32 = 5.0;
/// A vehicle meeting a leg (not its body) closing at `KILL_KMH` or faster takes that leg off at
/// the joint above the part it met (D-57). `false`: a car never takes a leg off, it only knocks
/// it about.
pub(crate) const CAR_TAKES_LEGS: bool = true;
/// Squeezing (D-182): with fewer than `ROOM_FULL` rings of room (the walk grid's, `smart::Nav::room`)
/// at its middle or `SQUEEZE_AHEAD` m along the way it goes, it pulls its legs in, all the way
/// at `ROOM_TUCKED` rings; and all the way while a leg pressed on something standing (higher
/// than `PRESS_OVER` m over its ground, a face no flatter than `PRESS_STEEP`) in the last
/// `PRESS_HOLD` s, looked at every `PRESS_EVERY` ticks. It backs out at `BACK_OUT_SPEED` of its
/// top speed.
const ROOM_FULL: f32 = 5.0;
const ROOM_TUCKED: f32 = 3.0;
const SQUEEZE_AHEAD: [f32; 3] = [0.0, 1.5, 3.0];
const PRESS_OVER: f32 = 0.3;
const PRESS_STEEP: f32 = 0.5;
const PRESS_HOLD: f32 = 2.0;
const PRESS_EVERY: u64 = 6;
const BACK_OUT_SPEED: f32 = 0.5;
/// How fast its policy's correction fades out and back (a share a second).
const SHARE_EASE: f32 = 2.5;

pub(crate) use lab::spider_climb::WALL_STEEP;
/// Sticky feet and the climbing walk (D-182): `lab::spider_climb`'s numbers (D-187's addition: shared
/// with the climb's training environment). Striking at a window (berserk, D-182): each of the front
/// pair once every `1 / STRIKE_HZ` s, half a stroke apart, its foot thrown `STRIKE_THROUGH` m on
/// through the glass; eased in and out over `STRIKE_EASE` s.
use lab::spider_climb::{CLIMB_PRESS, SHEAR, SHEAR_C, SHEAR_K, STICK, STICK_GAP, STICK_KEEP};
const STRIKE_HZ: f32 = 1.3;
const STRIKE_THROUGH: f32 = 0.35;
const STRIKE_EASE: f32 = 0.4;

/// A climbing number, or the test's own (`S2K_<NAME>`, tests only: the climbing measures try
/// several in one build).
/// Feet that grip (D-187's fourth addition, `StickKnobs::grip`): `lab::spider_climb::GRIP` times
/// its weight a foot, `PLAY_SPIDER_GRIP=k` another, 0 as before.
pub(crate) fn grip_now() -> f32 {
    grip_knob()
}

fn grip_knob() -> f32 {
    static G: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *G.get_or_init(|| {
        std::env::var("PLAY_SPIDER_GRIP")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(lab::spider_climb::GRIP)
    })
}

fn knob(name: &str, d: f32) -> f32 {
    if cfg!(test) {
        std::env::var(format!("S2K_{name}"))
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    } else {
        d
    }
}

/// What its policy reads for a leg it has lost (`lab::spider::StandIn`, D-57).
pub(crate) const STAND_IN: sp::StandIn = sp::StandIn::Walk;

/// The most `who` closed on it over the closing speeds noted (m/s).
fn fastest_of(closing: &VecDeque<(u64, Car, f32)>, who: Car) -> f32 {
    closing
        .iter()
        .filter(|e| e.1 == who)
        .map(|e| e.2)
        .fold(0.0, f32::max)
}

/// What took a spider's leg off: the sword (its player's id), a vehicle, or a round of a rifle or
/// a shotgun at its red joint (the shooter's id, D-100).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Severed {
    Sword(u32),
    Car(Car),
    Shot(u32),
}

/// A spider climbing (D-182): `lab::spider_climb`'s, shared with the climb's training environment
/// (D-187's addition).
pub(crate) use lab::spider_climb::Climb;

/// A spider's part touching something: which part, what, where and which way that thing's face
/// looks there.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Touch {
    pub(crate) part: BodyId,
    pub(crate) other: BodyId,
    pub(crate) normal: Vec3,
    pub(crate) point: Vec3,
}

/// A vehicle, of Jolt's (its slot) or a beam car.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Car {
    Jolt(usize),
    Beam(usize),
}

/// What walks a spider: a policy (spider3's targets outright, or a correction on gmgof's
/// walk; its file says which, its share and its build), or the walk alone on its build.
#[derive(Clone, Copy)]
pub(crate) enum Walker {
    Policy(&'static Policy),
    Gait(Build),
}

/// The town's build with its hips lowering a femur to `lab::spider::REACH_LIFT` (D-187's fourth
/// addition, `Build::reaching`; the owner, 2026-11-24: "more bend is fine, and wider knee fine"), or
/// as before with `PLAY_SPIDER_REACH=0`.
fn reach(b: Build) -> Build {
    if std::env::var("PLAY_SPIDER_REACH").is_ok_and(|v| v.trim() == "0") {
        b
    } else {
        b.reaching()
    }
}

impl Walker {
    /// A walker by name: `gait`, or a policy file under the repo (loaded once and kept).
    pub(crate) fn named(name: &str) -> Result<Self, Box<dyn std::error::Error>> {
        if name == "gait" {
            return Ok(Walker::Gait(Build::GAIT));
        }
        static LOADED: OnceLock<Mutex<HashMap<String, &'static Policy>>> = OnceLock::new();
        let map = LOADED.get_or_init(|| Mutex::new(HashMap::new()));
        let mut map = map.lock().map_err(|_| "spider walkers poisoned")?;
        if let Some(p) = map.get(name) {
            return Ok(Walker::Policy(p));
        }
        let policy: &'static Policy = Box::leak(Box::new(Policy::load(&repo_root().join(name))?));
        if policy.act_len != sp::ACT_LEN {
            return Err(format!("{name}: {} outputs, not a spider's", policy.act_len).into());
        }
        map.insert(name.to_string(), policy);
        Ok(Walker::Policy(policy))
    }

    /// The town's: `PLAY_SPIDER_WALK`, or `DEFAULT_WALK`.
    pub(crate) fn town() -> Result<Self, Box<dyn std::error::Error>> {
        let name = std::env::var("PLAY_SPIDER_WALK").unwrap_or_else(|_| DEFAULT_WALK.into());
        Self::named(name.trim())
    }

    /// The build it walks in the town: `HEAVY` times as heavy (D-51), but for spider3's,
    /// kept for comparison at its own weight (D-38; at ten times it came within 2.0 m of a
    /// player and did not bite in 40 s).
    pub(crate) fn town_build(&self) -> Build {
        let b = self.build();
        if b == Build::SPIDER3 {
            b
        } else {
            // (its legs free to pull in, D-182; `PLAY_SPIDER_FOLD=0` the hinges as before, for a
            // measure of the spider before)
            if std::env::var("PLAY_SPIDER_FOLD").is_ok_and(|v| v.trim() == "0") {
                b.heavier(HEAVY)
            } else {
                // (and its fangs solid, D-182; its hips lowering a femur further, to reach over a
                // roof's edge, D-187's fourth addition: `PLAY_SPIDER_REACH=0` as before)
                reach(b.heavier(HEAVY).squeezing().fanged())
            }
        }
    }

    /// The build it walks.
    pub(crate) fn build(&self) -> Build {
        match self {
            Walker::Policy(p) => Build::from_name(&p.body).unwrap_or(Build::SPIDER3),
            Walker::Gait(b) => *b,
        }
    }

    /// Whether it walks gmgof's walk (a correction on it, or the walk alone).
    fn tracks(&self) -> bool {
        match self {
            Walker::Policy(p) => p.mode == lab::policy::Mode::Track,
            Walker::Gait(_) => true,
        }
    }

    /// How far its correction reaches (`lab::spider::combine`).
    fn share(&self) -> f32 {
        match self {
            Walker::Policy(p) => p.share,
            Walker::Gait(_) => 0.0,
        }
    }

    /// Physics ticks a decision is held for.
    fn repeat(&self) -> u32 {
        match self {
            Walker::Policy(p) => p.repeat.max(1),
            Walker::Gait(_) => 1,
        }
    }
}

pub(crate) struct Hunter {
    pub(crate) spider: Spider,
    pub(crate) walker: Walker,
    /// gmgof's walk in progress (for a walker that tracks it), and whether the world has stepped
    /// since it was last set (it advances then).
    pub(crate) gait: lab::spider_gait::Gait,
    stepped: bool,
    /// Every body of it, and where it sits against the cephalothorax standing at rest (to stand
    /// it up again).
    rest: Vec<(BodyId, Vec3, Quat)>,
    /// Its last decision (targets, or the correction on the walk), the way it is told to go and
    /// how fast (a share of its top speed), and the ticks until it next decides.
    last: Vec<f32>,
    pub(crate) dir: Vec3,
    pub(crate) speed: f32,
    /// A command held instead of hunting (the way and the speed), for a scene or a test.
    pub(crate) told: Option<(Vec3, f32)>,
    wait: u32,
    /// Ticks it has lain upside down; where it was put.
    down: u32,
    home: Vec3,
    /// How many it has bitten, and how many times it was stood up again.
    pub(crate) bitten: u32,
    pub(crate) righted: u32,
    /// The tick it was killed, while it lies dead (`AGAIN_AFTER`), and how many times it was.
    pub(crate) dead: Option<u64>,
    pub(crate) deaths: u32,
    /// Its parts' shapes (the cephalothorax's box, the abdomen's, a coxa's, a femur's and a
    /// tibia's capsule) and each of its bodies with its shape, for what meets them; the closing
    /// speed of each vehicle near over the last `CLOSING_TICKS` (the tick, the vehicle, m/s).
    shapes: Vec<Shape>,
    parts: Vec<(BodyId, usize)>,
    closing: VecDeque<(u64, Car, f32)>,
    /// Each part's velocity last tick, while a vehicle is near.
    last_v: Vec<Vec3>,
    /// What its policy is told of a leg it has lost (`STAND_IN`), and the legs it has lost
    /// all told (to the sword, to cars).
    pub(crate) stand_in: sp::StandIn,
    pub(crate) legs_lost: u32,
    /// Walking away from the hospital until this tick, someone it would be after being in its
    /// refuge (D-86); 0: not.
    leave: u64,
    /// Its wits (D-100), and whether it is after someone (a player in its reach, or a command to
    /// move): the stuck rule's clock runs only then (D-61).
    pub(crate) wits: crate::prowl::Wits,
    pub(crate) hunting: bool,
    /// Squeezing (D-182): the last tick a leg pressed on something standing (a wall, a car, a
    /// post), the share of its policy's correction it walks with now (none while its legs are
    /// pulled in or it backs out: the walk alone, as nothing trained there), and a tuck a test
    /// holds instead.
    pressed: u64,
    looked: u64,
    share_now: f32,
    pub(crate) tuck_held: Option<f32>,
    /// Climbing, and the shape its feet feel for a surface with (D-182).
    pub(crate) climb: Climb,
    foot_probe: Shape,
    /// Berserk at a car with people in it (D-182, `rage`).
    pub(crate) rage: crate::rage::Rage,
    /// Spinning silk (D-182, for the webs to come): none.
    pub(crate) spin: Option<Spin>,
    /// Moving its body by its legs with its feet held (D-187, `poise`), and the angles a poise last
    /// set with how much of them its walk still takes (eased out over `UNPOISE` s).
    pub(crate) poise: Option<crate::poise::Poise>,
    pub(crate) unpoise: Option<([f32; sp::JOINTS], f32)>,
    /// Getting from what it stands on onto a wall ahead (D-187, `wall`), how often it got on and
    /// how often it gave up.
    pub(crate) mount: Option<crate::wall::Mount>,
    pub(crate) mounted: u32,
    pub(crate) mount_failed: u32,
    /// Climbing onto a wall the learned way (D-187's second addition, `wall::Learn`).
    pub(crate) learn: Option<crate::wall::Learn>,
    /// Not to set out on a learned climb again before this tick (after one ended).
    pub(crate) learn_after: u64,
    /// How many learned climbs it set out on, and how many of them got it up onto the top.
    pub(crate) learn_tries: u32,
    pub(crate) learn_tops: u32,
    /// Its number, never another's (`Game::spiders_made` when it was made): what a spell keeps of
    /// it (D-177's addition).
    pub(crate) serial: u32,
    /// Made by the spawn spell (D-177's addition): from this tick it is berserk, after the nearest
    /// player wherever they are, and dead it is taken away rather than standing again; none for
    /// the town's own.
    pub(crate) berserk_at: Option<u64>,
    /// Its physical moves (D-209, `moves`): the one under way and what each came to.
    pub(crate) moves: crate::moves::Moves,
}

/// After a poise its walk takes its legs back from the poise's angles over this long (s, D-187):
/// leg targets move along paths, never in steps.
pub(crate) const UNPOISE: f32 = 0.5;

/// Where its silk comes from (D-182, ready for the webs, the next item): the tip of its abdomen,
/// in the abdomen's own frame (its rear end, a little under its middle).
pub(crate) const SPINNERET: Vec3 = Vec3::new(0.0, -0.06, -sp::ABD_HALF.z);

/// Spinning (D-182, ready for the webs): since when, and where the silk is anchored (the first
/// point it was stuck to). While it spins it holds still where it is, its feet stuck if it is
/// climbing. Nothing sets it yet.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spin {
    pub(crate) since: u64,
    pub(crate) anchor: Vec3,
}

impl Hunter {
    /// Whether it is berserk at the nearest player at tick `tick`: spawned by a spell and its
    /// moment come (D-177's addition).
    pub(crate) fn berserk(&self, tick: u64) -> bool {
        self.dead.is_none() && self.berserk_at.is_some_and(|t| tick >= t)
    }

    /// Where its silk comes from now, in the world (`SPINNERET` on its abdomen).
    pub(crate) fn spinneret(&self, world: &PhysicsWorld) -> Option<Vec3> {
        pose(world, self.spider.abdomen).map(|(p, q)| p + q * SPINNERET)
    }

    /// How far its legs are pulled in now (0 to 1, D-182).
    pub(crate) fn tuck(&self) -> f32 {
        self.gait.tuck
    }

    /// Whether its walk has leg `leg` planted now, and how much of the walk shows (D-182).
    #[cfg(test)]
    pub(crate) fn gait_planted(&self, leg: usize) -> bool {
        self.gait.planted(leg)
    }
    #[cfg(test)]
    pub(crate) fn gait_amp(&self) -> f32 {
        self.gait.amp
    }
}

/// How many spiders the town has: `PLAY_SPIDERS`, else the world's setting (`set`, D-75; none
/// in tests unless a test puts one).
fn wanted(set: u32) -> usize {
    std::env::var("PLAY_SPIDERS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(if cfg!(test) { 0 } else { set as usize })
}

/// The black widow's look (D-182; the owner, 2026-11-14: "sharper pointed legs and a red line
/// for eyes like old gmgof, black-widow look"; on the first films, 2026-11-15: "let's remove the red
/// hourglass on the spider", "i love the shiny pointy legs but im not sure about the orange joints,
/// i like the idea of highlighting the weak points, but it takes away from the scariness of the
/// spider. maybe you should get a faint orange glow on the joints only in range close enough for a
/// sword", "the eyes should glow in the dark too"): glossy black all over, the red line of eyes
/// across the front of its cephalothorax as gmgof drew it (its third way of doing eyes, the one its
/// game used: one bright strip that reads furthest in the dark), unlit so it glows at night, with a
/// faint halo about it; each tibia a spike tapering to a point at the foot; its fangs under the eyes
/// (`lab::spider::fangs`, solid in the town's build). The hips, the weak points a rifle round takes a
/// leg at (D-100), are black, and the page lights them a faint orange only for a player within a
/// sword's reach of them (`joint`).
pub(crate) const BLACK: &str = "#0a0a0d";
pub(crate) const EYE_RED: &str = "#ff2a1f";
/// A tibia's point (m, the spike's radius at the foot).
const POINT: f32 = 0.006;

/// Each body of `spider` and what is drawn on it.
pub(crate) fn looks(spider: &Spider) -> Vec<(BodyId, Vec<Vis>)> {
    let gloss = || json!({"hex": BLACK, "metal": "gloss"});
    let plain = |kind, dims, at, rot, colour| Vis {
        kind,
        dims,
        at,
        rot,
        colour,
    };
    let c = sp::CEPH_HALF;
    let a = sp::ABD_HALF;
    // the eyes: a band across the front, a little proud of it, high on the face; and its halo
    let eye_at = Vec3::new(0.0, c.y * 0.45, c.z + 0.008);
    let mut head = vec![
        plain("box", c.into(), Vec3::ZERO, Quat::IDENTITY, gloss()),
        plain(
            "box",
            [c.x * 0.8, 0.045, 0.035],
            eye_at,
            Quat::IDENTITY,
            json!({"glow": EYE_RED, "eyes": true}),
        ),
        plain(
            "box",
            [c.x * 0.8 + 0.05, 0.09, 0.06],
            eye_at,
            Quat::IDENTITY,
            json!({"glow": EYE_RED, "halo": true, "eyes": true}),
        ),
    ];
    // its fangs, as solid as drawn
    for (root, tip) in sp::fangs() {
        let d = tip - root;
        head.push(plain(
            "cone",
            [d.length() / 2.0, sp::FANG_RADIUS, 0.004],
            (root + tip) / 2.0,
            Quat::from_rotation_arc(Vec3::Y, d.normalize()),
            gloss(),
        ));
    }
    let belly = vec![plain("box", a.into(), Vec3::ZERO, Quat::IDENTITY, gloss())];
    let b = &spider.build;
    let mut out = vec![(spider.torso, head), (spider.abdomen, belly)];
    for (j, &seg) in spider.segments.iter().enumerate() {
        let (len, radius, _) = [b.coxa, b.femur, b.tibia][j % 3];
        let v = match j % 3 {
            // (a hip: black, lit faint orange by the page within a sword's reach)
            0 => plain(
                "cap",
                [len / 2.0, radius, 0.0],
                Vec3::ZERO,
                Quat::IDENTITY,
                json!({"hex": BLACK, "joint": true}),
            ),
            1 => plain(
                "cap",
                [len / 2.0, radius, 0.0],
                Vec3::ZERO,
                Quat::IDENTITY,
                gloss(),
            ),
            // (its axis Y, the foot at +Y: broad at the knee, a point at the foot)
            _ => plain(
                "cone",
                [len / 2.0 + radius, radius * 1.25, POINT],
                Vec3::ZERO,
                Quat::IDENTITY,
                gloss(),
            ),
        };
        out.push((seg, vec![v]));
    }
    out
}

impl Game {
    /// The town's spiders, each in a dark alley (D-100), along it; with no alley left (or the
    /// alleys off, for a test), on open ground `PLACE_FROM`..`PLACE_TO` m from the start, facing
    /// it.
    pub(crate) fn make_spiders(&mut self) {
        self.make_n_spiders(wanted(self.settings.n(crate::settings::K::Spiders)));
    }

    /// `n` spiders, as `make_spiders` makes them (a test asks for its own number).
    pub(crate) fn make_n_spiders(&mut self, n: usize) {
        let start = Vec3::from(self.city.spawn);
        let mut taken: Vec<Vec3> = Vec::new();
        for _ in 0..n {
            let (at, yaw) = match self.lair_for(&taken, &[]) {
                Some(l) => l,
                None => {
                    let Some(at) = self.spider_spot(start, &taken, &[]) else {
                        eprintln!("play: no open ground for a spider");
                        break;
                    };
                    let to = (start - at).with_y(0.0);
                    (at, to.x.atan2(to.z))
                }
            };
            let to = (start - at).with_y(0.0);
            match self.spawn_spider(at, yaw) {
                Ok(()) => {
                    println!(
                        "play: a spider at ({:.1}, {:.2}, {:.1}), {:.1} m from the start",
                        at.x,
                        at.y,
                        at.z,
                        to.length()
                    );
                    taken.push(at);
                    // (`PLAY_SPIDER_LEGS_OFF`, legs by number, 0..3 its left side front to
                    // back and 4..7 its right: it starts without them, for a scene)
                    let i = self.spiders.len() - 1;
                    for leg in std::env::var("PLAY_SPIDER_LEGS_OFF")
                        .unwrap_or_default()
                        .split(',')
                        .filter_map(|l| l.trim().parse::<usize>().ok())
                    {
                        self.sever_leg(i, leg, 0, Vec3::ZERO, None);
                    }
                }
                Err(e) => {
                    eprintln!("play: a spider: {e}");
                    break;
                }
            }
        }
    }

    /// Open ground for a spider: off the road if it can be (paved at kerb height, a car park),
    /// nothing standing within `CLEAR` m, no vehicle within 6 m nor zombie within 5, nor
    /// another spider within 12, not in the car lot; `PLACE_FROM`..`PLACE_TO` m from `start`
    /// and at least `PLACE_FROM` from each of `away` (then out to twice `PLACE_TO`).
    fn spider_spot(&self, start: Vec3, taken: &[Vec3], away: &[Vec3]) -> Option<Vec3> {
        let cars: Vec<Vec3> = self
            .vehs
            .iter()
            .filter_map(|v| pose(&self.world, v.built.chassis).map(|p| p.0))
            .chain(self.city.wrecks.iter().map(|w| w.0))
            .collect();
        let zombies: Vec<Vec3> = self
            .zombies
            .iter()
            .map(|z| State::read(&self.world, &z.body).pos[h::PELVIS])
            .collect();
        let floor = |x: f32, z: f32| self.floor_at(x, z, 14.0);
        // (not in the car lot, paved and open as it is: people stand there looking at cars)
        let lot: Vec<[f32; 4]> = self
            .city
            .lot
            .as_ref()
            .map_or(Vec::new(), |l| l.ground.clone());
        // (nor in the hospital's refuge, D-86)
        let lot: Vec<[f32; 4]> = lot.into_iter().chain(self.refuge_rects()).collect();
        let open = |c: Vec3, lo: f32, hi: f32| {
            let mut ok = (lo..=hi).contains(&floor(c.x, c.z))
                && !lot.iter().any(|r| {
                    c.x > r[0] - CLEAR
                        && c.x < r[2] + CLEAR
                        && c.z > r[1] - CLEAR
                        && c.z < r[3] + CLEAR
                });
            for ring in [CLEAR * 0.5, CLEAR] {
                for i in 0..12 {
                    let a = i as f32 * std::f32::consts::TAU / 12.0;
                    let (x, z) = (c.x + ring * a.cos(), c.z + ring * a.sin());
                    ok &= (lo..=hi).contains(&floor(x, z));
                }
            }
            ok && cars.iter().all(|p| (*p - c).with_y(0.0).length() > 6.0)
                && zombies.iter().all(|p| (*p - c).with_y(0.0).length() > 5.0)
                && taken.iter().all(|p| (*p - c).with_y(0.0).length() > 12.0)
                && away
                    .iter()
                    .all(|p| (*p - c).with_y(0.0).length() >= PLACE_FROM)
        };
        // off the road first (a car park, a plaza: paved, kerb height), then anywhere flat;
        // further out if every place in reach is too near someone
        for (from, to) in [(PLACE_FROM, PLACE_TO), (PLACE_TO + 2.5, PLACE_TO * 2.0)] {
            let steps = ((to - from) / 2.5) as usize;
            for (lo, hi) in [(0.1, 0.3), (-0.01, 0.3)] {
                for s in 0..=steps {
                    let r = from + s as f32 * 2.5;
                    for i in 0..48 {
                        let a = i as f32 * std::f32::consts::TAU / 48.0;
                        let c = start + Vec3::new(r * a.sin(), 0.0, r * a.cos());
                        if open(c, lo, hi) {
                            return Some(c.with_y(floor(c.x, c.z)));
                        }
                    }
                }
            }
            if away.is_empty() {
                break;
            }
        }
        None
    }

    /// Where every player is: on foot, or the car they drive.
    pub(crate) fn player_spots(&self) -> Vec<Vec3> {
        (0..self.players.len())
            .filter_map(|k| self.player_spot(k))
            .collect()
    }

    /// Where player `k` is: on foot, or the car they drive.
    pub(crate) fn player_spot(&self, k: usize) -> Option<Vec3> {
        let p = &self.players[k];
        match (p.character, &p.mode) {
            (Some(c), _) => self
                .world
                .character(c)
                .ok()
                .map(|c| Vec3::from(c.position())),
            (None, Mode::Drive { veh }) => self
                .vehs
                .get(*veh)
                .and_then(|v| pose(&self.world, v.built.chassis))
                .map(|p| p.0),
            (None, Mode::Beam { car }) => self.beams.get(*car).map(|c| c.body.frame().0),
            (None, Mode::Ride { car }) => self.car_pose(*car).map(|p| p.0),
            _ => None,
        }
    }

    /// A spider standing at `feet`, facing `yaw` (0 is +z), drawn as its bodies, walked by the
    /// town's walker.
    pub(crate) fn spawn_spider(
        &mut self,
        feet: Vec3,
        yaw: f32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.spawn_spider_walked(feet, yaw, Walker::town()?)
    }

    /// A spider standing at `feet`, facing `yaw`, walked by `walker`.
    pub(crate) fn spawn_spider_walked(
        &mut self,
        feet: Vec3,
        yaw: f32,
        walker: Walker,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.spawn_spider_as(feet, yaw, walker, walker.town_build())
    }

    /// A spider of `build` standing at `feet`, facing `yaw`, walked by `walker`.
    pub(crate) fn spawn_spider_as(
        &mut self,
        feet: Vec3,
        yaw: f32,
        walker: Walker,
        build: Build,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // (each its own group, never one a spider taken away had, D-177's addition: as many as
        // were ever made, which was the list's length while none was ever taken away)
        let serial = self.spiders_made;
        let group = GROUP + serial;
        // (never under the town's ground where it has hills, D-186)
        let feet = self.not_under_hills(feet);
        // (the town's light map worked out whole with the first spider, D-100)
        if self.spiders.is_empty() {
            let h = self.city.half + 50.0;
            self.den
                .light
                .warm(Vec3::new(-h, 0.0, -h), Vec3::new(h, 0.0, h));
        }
        let spider = Spider::spawn(&mut self.world, feet, yaw, group, &build)?;
        for (body, parts) in looks(&spider) {
            let id = self.add_obj(Some(body), None, parts);
            self.objs[id].mat = "flesh";
        }
        let (c, r) = pose(&self.world, spider.torso).ok_or("a spider without a body")?;
        let inv = r.inverse();
        let rest = [spider.torso, spider.abdomen]
            .into_iter()
            .chain(spider.segments.iter().copied())
            .filter_map(|b| pose(&self.world, b).map(|(p, q)| (b, inv * (p - c), inv * q)))
            .collect();
        let capsule = |(len, radius, _): (f32, f32, f32)| Shape::new_capsule(len / 2.0, radius);
        let shapes = vec![
            sp::torso_shape(&build)?,
            Shape::new_box(sp::ABD_HALF.into())?,
            capsule(build.coxa)?,
            capsule(build.femur)?,
            capsule(build.tibia)?,
        ];
        let parts = Self::spider_parts(&spider);
        self.spiders.push(Hunter {
            spider,
            walker,
            gait: lab::spider_gait::Gait::new(&build),
            stepped: false,
            rest,
            last: vec![0.0; sp::ACT_LEN],
            dir: Quat::from_rotation_y(yaw) * Vec3::Z,
            speed: 0.0,
            told: None,
            wait: 0,
            down: 0,
            home: feet,
            bitten: 0,
            righted: 0,
            dead: None,
            deaths: 0,
            shapes,
            parts,
            closing: VecDeque::new(),
            last_v: Vec::new(),
            stand_in: STAND_IN,
            legs_lost: 0,
            leave: 0,
            wits: crate::prowl::Wits::at(feet),
            hunting: false,
            pressed: 0,
            looked: 0,
            share_now: walker.share(),
            tuck_held: None,
            climb: Climb::default(),
            rage: crate::rage::Rage::default(),
            spin: None,
            poise: None,
            unpoise: None,
            mount: None,
            mounted: 0,
            mount_failed: 0,
            learn: None,
            learn_after: 0,
            learn_tries: 0,
            learn_tops: 0,
            foot_probe: Shape::new_sphere(build.tibia.1 + STICK_GAP)?,
            serial,
            berserk_at: None,
            moves: Default::default(),
        });
        self.spiders_made += 1;
        Ok(())
    }

    /// A spider's bodies with their shapes (`Hunter::shapes`) that a vehicle can meet: the
    /// cephalothorax, the abdomen and every leg part still on.
    fn spider_parts(spider: &Spider) -> Vec<(BodyId, usize)> {
        [(spider.torso, 0), (spider.abdomen, 1)]
            .into_iter()
            .chain(
                spider
                    .segments
                    .iter()
                    .enumerate()
                    .filter(|&(j, _)| spider.has_joint(j))
                    .map(|(j, &b)| (b, 2 + j % 3)),
            )
            .collect()
    }

    /// Spider `i`'s leg `leg` off at joint `at` (0 the hip, 1 the femur's root, 2 the knee),
    /// struck along `dir` by `by` (the sword's player, or a vehicle): what came off is loose. The
    /// page hears and sees it ("sever": its shell cracking, a spurt of ichor). Whether anything
    /// came off.
    pub(crate) fn sever_leg(
        &mut self,
        i: usize,
        leg: usize,
        at: usize,
        dir: Vec3,
        by: Option<Severed>,
    ) -> bool {
        let s = &mut self.spiders[i];
        let off = s.spider.sever(&mut self.world, leg, at);
        if off.is_empty() {
            return false;
        }
        s.legs_lost += 1;
        s.parts.retain(|p| !off.contains(&p.0));
        // (taken by someone: the sword's, or a car's driver; D-77)
        if let Some(by) = &by {
            let who = match *by {
                Severed::Sword(p) | Severed::Shot(p) => Some(p),
                Severed::Car(Car::Jolt(slot)) => self.vehs[slot].driver,
                Severed::Car(Car::Beam(b)) => self.beams[b].driver,
            };
            self.tally(who, "spider_legs", 1.0);
        }
        let s = &mut self.spiders[i];
        s.last_v.clear();
        // where it let go: the root of the part that came off
        let root = self
            .world
            .body(off[0])
            .map(|b| {
                let half = [
                    s.spider.build.coxa,
                    s.spider.build.femur,
                    s.spider.build.tibia,
                ][at]
                    .0
                    / 2.0;
                Vec3::from(b.position()) - Quat::from(b.rotation()) * Vec3::Y * half
            })
            .unwrap_or(Vec3::ZERO);
        let part = ["coxa", "femur", "tibia"][at];
        let shot = matches!(by, Some(Severed::Shot(_)));
        let (who, car) = match by {
            Some(Severed::Sword(p) | Severed::Shot(p)) => (json!(p), Value::Null),
            Some(Severed::Car(c)) => {
                let (driver, model) = match c {
                    Car::Jolt(slot) => (self.vehs[slot].driver, self.vehs[slot].model),
                    Car::Beam(b) => (self.beams[b].driver, self.beams[b].model),
                };
                (json!(driver), json!(model))
            }
            None => (Value::Null, Value::Null),
        };
        println!(
            "play: a spider lost leg {leg} at its {part}{}",
            match car.as_str() {
                Some(m) => format!(" to a {m}"),
                None if who.is_null() => String::new(),
                None if shot => " to a shot".into(),
                None => " to the sword".into(),
            }
        );
        self.event(
            "sever",
            root,
            json!({"leg": leg, "part": part, "dir": [dir.x, dir.y, dir.z], "by": who, "car": car}),
        );
        true
    }

    /// A shot's rounds arriving (`hits`: the body struck, where, along what) from player `by`'s
    /// gun of `kind`: a rifle round or a shotgun pellet striking a living spider's red joint (a
    /// coxa, the rust-coloured knuckle at each hip) takes that leg off at the hip, as the sword or
    /// a car does (D-57); a pistol round does not (D-100; the owner, 2026-11-04: "i think shooting
    /// at a spiders red leg joints should break the leg off, with rifle and shotgun, maybe not
    /// pistol"). Anywhere else rounds do what they did (D-51). The legs taken.
    pub(crate) fn rounds_on_spider_joints(
        &mut self,
        hits: &[(BodyId, Vec3, Vec3)],
        by: u32,
        kind: crate::guns::Kind,
    ) -> u32 {
        if kind == crate::guns::Kind::Pistol {
            return 0;
        }
        let mut taken = 0;
        for &(body, _, dir) in hits {
            let joint = self.spiders.iter().enumerate().find_map(|(i, s)| {
                (s.dead.is_none() && !s.spider.is_off(body))
                    .then(|| {
                        s.spider
                            .segments
                            .iter()
                            .position(|&b| b == body)
                            .filter(|j| j % 3 == 0)
                            .map(|j| (i, j / 3))
                    })
                    .flatten()
            });
            if let Some((i, leg)) = joint {
                if self.sever_leg(i, leg, 0, dir, Some(Severed::Shot(by))) {
                    taken += 1;
                }
            }
        }
        taken
    }

    /// The sword's blade passing through `body` (D-57): a leg of a spider is cut through at
    /// that part, as a zombie's limb is. Whether it was a leg's (cut, or already off and loose);
    /// its body, or anything else, is the blade's to knock as before.
    pub(crate) fn blade_on_spider(&mut self, body: BodyId, along: Vec3, by: u32) -> bool {
        let Some((i, j)) = self.spiders.iter().enumerate().find_map(|(i, s)| {
            s.spider
                .segments
                .iter()
                .position(|&b| b == body)
                .map(|j| (i, j))
        }) else {
            return false;
        };
        if self.spiders[i].spider.is_off(body) {
            return false;
        }
        self.sever_leg(i, j / 3, j % 3, along, Some(Severed::Sword(by)))
    }

    /// Before the step: each spider, at each decision, told the way to the nearest player
    /// and walked by its policy; one lying upside down too long stood up again; one dead
    /// `AGAIN_AFTER` s gone, and a new one away from everyone.
    pub(crate) fn spiders(&mut self) {
        if self.spiders.is_empty() {
            return;
        }
        #[cfg(test)]
        let cpu0 = crate::smart::cpu_ns();
        // (the lights a fallen post or a moved barrel put out are out of the light map too)
        self.den.light.sync(&self.dead_lights);
        let prey = self.prey();
        let targets: Vec<Vec3> = prey.iter().map(|p| p.at).collect();
        // what each sees, feels and hears (spawnzs2: by sight and sound, not by knowing)
        self.spider_senses(&prey);
        // who each is after (whoever it sees or feels; before, the nearest player in its reach, not
        // in the hospital's refuge), and each one's side when two or more are after one player
        // (D-100)
        let mut after: Vec<Option<usize>> = vec![None; self.spiders.len()];
        let mut at: Vec<Vec3> = vec![Vec3::ZERO; self.spiders.len()];
        for (i, s) in self.spiders.iter().enumerate() {
            if s.dead.is_some() || s.told.is_some() {
                continue;
            }
            let pos = s.spider.torso_state(&self.world).0;
            at[i] = pos;
            after[i] = s
                .wits
                .sensed
                .and_then(|k| prey.iter().position(|p| p.k == k));
        }
        let mut side: Vec<Option<(f32, Vec3)>> = vec![None; self.spiders.len()];
        for k in 0..prey.len() {
            let pack: Vec<usize> = (0..self.spiders.len())
                .filter(|&i| after[i] == Some(k))
                .collect();
            if pack.len() < 2 {
                continue;
            }
            let t = prey[k].at;
            // (already coming from sides a right angle apart or more, and not flanking, it leaves
            // them be: from two alleys either side of a player, flanking turned them toward each
            // other; once flanking, they go on to their sides, D-107)
            let widest = pack
                .iter()
                .flat_map(|&i| pack.iter().map(move |&j| (i, j)))
                .map(|(i, j)| {
                    (at[i] - t)
                        .with_y(0.0)
                        .angle_between((at[j] - t).with_y(0.0))
                })
                .filter(|a| a.is_finite())
                .fold(0.0f32, f32::max);
            let flanking = pack
                .iter()
                .any(|&i| matches!(self.spiders[i].wits.mode, crate::prowl::Mode::Flank(_)));
            if widest >= std::f32::consts::FRAC_PI_2 && !flanking {
                continue;
            }
            let mid = pack.iter().map(|&i| at[i]).sum::<Vec3>() / pack.len() as f32;
            let way = (mid - t).with_y(0.0).normalize_or_zero();
            let mut by: Vec<(f32, usize)> =
                pack.iter().map(|&i| (way.cross(at[i] - t).y, i)).collect();
            by.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let n = by.len();
            for (r, &(_, i)) in by.iter().enumerate() {
                let sign = if n == 2 {
                    if r == 0 { -1.0 } else { 1.0 }
                } else {
                    -1.0 + 2.0 * r as f32 / (n - 1) as f32
                };
                side[i] = Some((sign.round(), mid));
            }
        }
        // (spawned ones dead their while: taken away after the rest, D-177's addition)
        let mut gone: Vec<usize> = Vec::new();
        for i in 0..self.spiders.len() {
            if let Some(t) = self.spiders[i].dead {
                if self.tick >= t + self.settings.ticks(crate::settings::K::SpiderAgain) {
                    if self.spiders[i].berserk_at.is_some() {
                        gone.push(i);
                    } else {
                        self.spider_again(i, &targets);
                    }
                }
                continue;
            }
            // the walk's clock runs with the world: once a step, before anything reads it
            let s = &mut self.spiders[i];
            if s.stepped && s.walker.tracks() {
                s.gait.advance(DT);
            }
            s.stepped = true;
            let (pos, rot, _, _) = self.spiders[i].spider.torso_state(&self.world);
            let up = (rot * Vec3::Y).y;
            let lost = !pos.is_finite() || pos.y < -5.0;
            let s = &mut self.spiders[i];
            // (on a wall or a ceiling by its own feet it is where it means to be, D-182)
            s.down = if up < UPRIGHT && !(s.climb.on() && s.climb.stuck >= 2) {
                s.down + 1
            } else {
                0
            };
            if lost || s.down >= DOWN_FOR {
                let at = if pos.is_finite() { pos } else { s.home };
                let ahead = (rot * Vec3::Z).with_y(0.0);
                let yaw = if ahead.length() > 0.1 {
                    ahead.x.atan2(ahead.z)
                } else {
                    0.0
                };
                self.right_spider(i, at, yaw);
                continue;
            }
            // (its legs pulled in or not, every tick, D-182)
            let ground = self.floor_at(pos.x, pos.z, pos.y);
            self.squeeze_spider(i, pos, ground);
            self.stick_feet(i);
            // (someone up out of its reach: it climbs to them the learned way, D-187's second
            // addition; climbing onto a wall so: its own decisions)
            if self.den.tune.climb_up
                && self.spiders[i].told.is_none()
                && self.spiders[i].rage.car.is_none()
                && self.spiders[i].moves.act.is_none()
            {
                let p = after[i].map(|k| prey[k]);
                self.learn_brain(i, pos, ground, p);
            }
            if self.spiders[i].learn.is_some() {
                self.learn_tick(i, ground);
                continue;
            }
            // (what its feet hold in a move, every step, D-209; and in a drag, D-208's sixth
            // addition)
            self.moves_hold(i);
            self.drag_hold(i);
            self.persist_hold(i);
            if self.spiders[i].wait > 0 {
                self.spiders[i].wait -= 1;
                self.walk_spider(i);
                continue;
            }
            // told: the way to the nearest player in range (not in the hospital's refuge,
            // D-86), or to stand
            let refuge = self.refuge();
            // (its quarry dead or lost: let go, D-208's sixth addition)
            self.quarry_tick(i, after[i].map(|j| prey[j].k));
            // (spawned and berserk, D-177's addition: its eyes hot from its moment on; or relentless
            // after its quarry, D-208's sixth addition)
            let berserk =
                self.spiders[i].berserk(self.tick) || self.spiders[i].rage.quarry.is_some();
            if berserk {
                self.berserk_eyes(i);
            }
            // whoever it sees or feels (spawnzs2; before, the nearest within `HUNT_RANGE`, the
            // berserk one's however far), else a sound it heard or where it last saw someone
            let near = after[i].map(|j| (prey[j].at - pos).with_y(0.0));
            let heard = self.spiders[i]
                .wits
                .heard
                .map(|h| h.0)
                .or_else(|| self.search_point(i));
            // someone in range is in the refuge and nobody else is: it walks away from the
            // hospital to `LEAVE_TO` m from it (`LEAVE_FOR` s at most), then stands (D-86)
            let hid = near.is_none()
                && targets.iter().any(|t| {
                    refuge.is_some_and(|r| r.has(*t))
                        && (*t - pos).with_y(0.0).length() < HUNT_RANGE
                });
            let tick = self.tick;
            let wits = self.den.tune.wits;
            // (berserk at a car with people in it, before anything else it would do, D-182)
            let rage = if self.spiders[i].told.is_none()
                && self.spiders[i].berserk_at.is_none_or(|t| tick >= t)
            {
                self.rage_way(i, pos)
            } else {
                None
            };
            // (its moves, D-209: debris in its way cleared, a zombie in its way torn apart, berserk a
            // move chosen at whoever it is after; a car's rage first, which ends any move)
            if self.spiders[i].rage.car.is_some()
                && let Some(act) = self.spiders[i].moves.act.take()
            {
                self.move_end(i, act);
            }
            let moved = if rage.is_none()
                && self.spiders[i].rage.car.is_none()
                && self.spiders[i].told.is_none()
                && self.spiders[i].berserk_at.is_none_or(|t| tick >= t)
            {
                let k = after[i].map(|j| prey[j].k);
                self.moves_way(i, pos, k, berserk)
            } else {
                None
            };
            let rage = rage.or(moved);
            // (its webs, after nobody: spinning one, or called by one shaking, D-184)
            let web = if self.spiders[i].told.is_none()
                && rage.is_none()
                && near.is_none()
                && heard.is_none()
            {
                self.spider_webs(i, pos)
            } else {
                // (called off its spinning: what it spun stays, and it comes back to it)
                self.spiders[i].spin = None;
                None
            };
            let s = &mut self.spiders[i];
            if !hid {
                s.leave = 0;
            } else if s.leave == 0 {
                s.leave = tick + (crate::refuge::LEAVE_FOR / DT).round() as u64;
            }
            let leaving = hid
                && tick < s.leave
                && refuge.is_some_and(|r| r.off(pos) < crate::refuge::LEAVE_TO);
            // (spawned, before its moment it stands where it was set down, D-177's addition)
            let waits = s.berserk_at.is_some_and(|t| tick < t);
            s.hunting = !waits
                && (s
                    .told
                    .map_or(near.is_some() || heard.is_some(), |t| t.1 > 0.0)
                    || rage.is_some());
            match (s.told, near) {
                (Some((dir, speed)), _) => (s.dir, s.speed) = (dir, speed),
                (None, _) if waits => s.speed = 0.0,
                (None, _) if rage.is_some() => {
                    if let Some((dir, speed)) = rage {
                        if dir.length() > 0.5 {
                            s.dir = dir;
                        }
                        s.speed = speed;
                    }
                }
                // (a spawned one berserk at someone on foot: at them along a route, past the lamps,
                // its eyes hot, D-177's addition)
                (None, Some(d)) if berserk => {
                    let goal = pos + d;
                    let (dir, speed) = self.berserk_way(i, pos, goal);
                    let s = &mut self.spiders[i];
                    if dir.length() > 0.5 {
                        s.dir = dir;
                    }
                    s.speed = speed;
                }
                // (its wits: a route, the dark, its side, D-100)
                (None, Some(_)) if wits => {
                    let p = after[i].map(|k| prey[k]);
                    let (dir, speed) = self.prowl(i, pos, p, side[i]);
                    let s = &mut self.spiders[i];
                    if dir.length() > 0.5 {
                        s.dir = dir;
                    }
                    s.speed = speed;
                }
                (None, Some(d)) if d.length() > 0.05 => {
                    s.dir = d.normalize();
                    s.speed = CLOSE_SPEED + (1.0 - CLOSE_SPEED) * (d.length() / FULL_FROM).min(1.0);
                }
                // (to a sound it heard, or where it last saw someone: along its route, hating the
                // light as it does hunting; berserk, at its top speed, spawnzs2)
                (None, None) if heard.is_some() => {
                    let goal = heard.unwrap_or(pos);
                    let w = if berserk {
                        0.0
                    } else {
                        self.den.tune.light_hunt
                    };
                    let dir = self.seek_way(i, pos, goal, w);
                    let s = &mut self.spiders[i];
                    if dir.length() > 0.5 {
                        s.dir = dir;
                    }
                    s.speed = if berserk { 1.0 } else { HEARD_SPEED };
                }
                (None, None) if web.is_some() => {
                    if let Some((dir, speed)) = web {
                        if dir.length() > 0.5 {
                            s.dir = dir;
                        }
                        s.speed = speed;
                    }
                }
                (None, None) if leaving => {
                    if let Some(r) = refuge {
                        s.dir = r.away(pos);
                        s.speed = LEAVE_SPEED;
                    }
                }
                (None, None) if wits => {
                    let (dir, speed) = self.prowl(i, pos, None, None);
                    let s = &mut self.spiders[i];
                    if dir.length() > 0.5 {
                        s.dir = dir;
                    }
                    s.speed = speed;
                }
                _ => s.speed = 0.0,
            }
            let s = &mut self.spiders[i];
            // (spinning, it holds still where it is, D-182)
            if s.spin.is_some() {
                s.speed = 0.0;
            }
            // (out of the refuge on its own legs, and not into it: turned along its edge or
            // stopped there, D-86)
            if let Some(r) = refuge {
                match r.steer(pos, s.dir * s.speed) {
                    crate::refuge::Steer::Way(w) => {
                        s.dir = w;
                        if r.has(pos) {
                            s.speed = s.speed.max(CLOSE_SPEED);
                        }
                    }
                    crate::refuge::Steer::Stop => s.speed = 0.0,
                    crate::refuge::Steer::Go => {}
                }
            }
            let s = &self.spiders[i];
            let act: Vec<f32> = match s.walker {
                Walker::Policy(policy) => {
                    let mut obs =
                        sp::observation(&self.world, &s.spider, s.dir, s.speed, &s.last, ground);
                    if s.walker.tracks() {
                        s.gait.extend(&mut obs);
                    }
                    let gait = s.walker.tracks().then_some(&s.gait);
                    s.spider
                        .stand_in(&self.world, &mut obs, s.stand_in, gait, ground);
                    policy
                        .act(&obs)
                        .into_iter()
                        .map(|a| {
                            if a.is_finite() {
                                a.clamp(-1.0, 1.0)
                            } else {
                                0.0
                            }
                        })
                        .collect()
                }
                Walker::Gait(_) => vec![0.0; sp::ACT_LEN],
            };
            let s = &mut self.spiders[i];
            s.last = act;
            s.wait = s.walker.repeat() - 1;
            self.walk_spider(i);
        }
        for &i in gone.iter().rev() {
            self.forget_spider(i);
        }
        #[cfg(test)]
        crate::prowl::cost(crate::smart::cpu_ns().saturating_sub(cpu0) as f64 / 1000.0);
    }

    /// Spider `i`'s targets this tick: its last decision outright (spider3's), or gmgof's walk
    /// steered the way it is told with its last correction on it (`lab::spider::drive`).
    fn walk_spider(&mut self, i: usize) {
        // (getting onto a wall, D-187)
        if self.spiders[i].mount.is_some() {
            self.mount_tick(i);
        }
        // (poised: its body moved by its legs, its feet held, D-187)
        if self.spiders[i].poise.is_some() {
            self.poise_tick(i);
            return;
        }
        if self.spiders[i].climb.on() && self.spiders[i].walker.tracks() {
            self.walk_climbing(i);
            return;
        }
        let s = &mut self.spiders[i];
        if s.walker.tracks() {
            let share = s.share_now;
            sp::drive(
                &mut self.world,
                &s.spider,
                &mut s.gait,
                s.dir,
                s.speed,
                &s.last,
                share,
            );
            // (just out of a poise: from its angles to the walk's, along a path, D-187)
            if s.unpoise.is_some() {
                let q = s.gait.angles(&s.spider.build);
                let q = Self::unpoised(s, q);
                s.spider.set_angles(&mut self.world, &q);
            }
        } else {
            s.spider.set_targets(&mut self.world, &s.last);
        }
    }

    /// The walk's angles `q` with what is left of the last poise's (D-187), that share easing out.
    pub(crate) fn unpoised(s: &mut Hunter, mut q: [f32; sp::JOINTS]) -> [f32; sp::JOINTS] {
        if let Some((from, k)) = s.unpoise {
            for j in 0..sp::JOINTS {
                q[j] += (from[j] - q[j]) * k;
            }
            let k = k - DT / UNPOISE;
            s.unpoise = (k > 0.0).then_some((from, k));
        }
        q
    }

    /// What spider `i`'s foot `leg` touches now (each body, and where the foot is), its own bodies
    /// passed over: its probe (its tibia's radius and `STICK_GAP`) at the foot (D-209's holds).
    pub(crate) fn foot_touches(&self, i: usize, leg: usize) -> Vec<(BodyId, Vec3)> {
        let s = &self.spiders[i];
        let foot = s.spider.feet(&self.world)[leg];
        if !foot.is_finite() || !s.spider.has_joint(leg * 3 + 2) {
            return Vec::new();
        }
        let mine = lab::spider_climb::mine(&s.spider);
        let q = oxijolt::CollideShape::new(
            &s.foot_probe,
            RVec3::new(foot.x, foot.y, foot.z),
            Quat::IDENTITY.into(),
        )
        .max_separation_distance(0.0);
        self.world
            .collide_shape(&q, &QueryFilter::new().exclude_bodies(&mine))
            .map_or(Vec::new(), |hits| {
                hits.iter().map(|h| (h.body, foot)).collect()
            })
    }

    /// Spider `i`'s planted feet stuck to what they stand on while it chooses to stick (D-182):
    /// each pulled into its surface by `STICK` of its weight, the surface pulled back where it moves;
    /// how many stuck and the mean way up of what they stand on noted (`lab::spider_climb::stick_feet`).
    fn stick_feet(&mut self, i: usize) {
        let s = &mut self.spiders[i];
        if !s.climb.on() || s.dead.is_some() {
            lab::spider_climb::release_grips(&mut self.world, &mut s.climb);
            s.climb.clear();
            return;
        }
        let k = lab::spider_climb::StickKnobs {
            stick: knob("STICK", STICK),
            keep: knob("KEEP", STICK_KEEP as f32),
            shear: knob("SHEAR", SHEAR),
            shear_k: knob("SHEAR_K", SHEAR_K),
            shear_c: knob("SHEAR_C", SHEAR_C),
            // (feet that grip, D-187's fourth addition: `PLAY_SPIDER_GRIP=0` as before; while it
            // climbs the learned way or is poised: on its climbing walk alone, gripping, it made no
            // way up a wall, `sticky_feet_hold_it_on_a_wall_and_under_a_ceiling`)
            grip: if s.learn.is_some() || s.poise.is_some() {
                grip_knob()
            } else {
                0.0
            },
        };
        let striking = s.rage.strike_in > 0.0;
        lab::spider_climb::stick_feet(
            &mut self.world,
            &s.spider,
            &s.gait,
            s.poise.as_ref(),
            striking,
            &s.foot_probe,
            &mut s.climb,
            &k,
        );
    }

    /// Spider `i` walking with its feet stuck (D-182): steered in the plane of what it stands on,
    /// leaned toward the way up it wants (a wall ahead, or what its feet stand on), the walk alone
    /// (`lab::spider_climb::climbing_angles`); berserk, its front pair strike at a window.
    fn walk_climbing(&mut self, i: usize) {
        let tick = self.tick;
        let s = &mut self.spiders[i];
        let (pos, rot, _, _) = s.spider.torso_state(&self.world);
        let fwd = rot * Vec3::Z;
        let mut q = lab::spider_climb::climbing_angles(
            &self.world,
            &s.spider,
            &mut s.gait,
            &mut s.climb,
            s.dir,
            s.speed,
            s.rage.reach,
            tick,
            knob("PRESS", CLIMB_PRESS),
        );
        // (berserk at a car: its front pair strike at the window nearest whoever sits in it, eased
        // into and out of, along a path, D-182)
        s.rage.strike_in = if s.rage.strike.is_some() {
            (s.rage.strike_in + DT / STRIKE_EASE).min(1.0)
        } else {
            (s.rage.strike_in - DT / STRIKE_EASE).max(0.0)
        };
        if s.rage.strike_in > 0.0 {
            s.rage.strike_t += DT;
            let target = s.rage.strike.unwrap_or(pos + fwd * 2.0);
            let b = &s.spider.build;
            let local = rot.inverse() * (target - pos);
            for (n, leg) in [0usize, 4].into_iter().enumerate() {
                let hip = b.hip(leg);
                let toward = (local - hip).normalize_or(Vec3::Z);
                let through = local + toward * STRIKE_THROUGH;
                let drawn = hip + toward * 1.0 + Vec3::Y * 0.7;
                let u = (s.rage.strike_t * STRIKE_HZ + 0.5 * n as f32).fract();
                let foot = if u < 0.6 {
                    let k = u / 0.6;
                    through.lerp(drawn, k * k * (3.0 - 2.0 * k))
                } else {
                    let k = (u - 0.6) / 0.4;
                    drawn.lerp(through, k * k)
                };
                let hit = lab::spider_gait::foot_angles(b, leg, foot);
                for k in 0..3 {
                    let j = leg * 3 + k;
                    q[j] += (hit[k] - q[j]) * s.rage.strike_in;
                }
            }
        }
        // (just out of a poise, D-187)
        let q = Self::unpoised(s, q);
        s.spider.set_angles(&mut self.world, &q);
    }

    /// Spider `i` at `pos` over `ground` deciding how far to pull its legs in and whether to back
    /// out (D-182; the owner, 2026-11-14: "get stuck too easily — must squeeze through/by (pull
    /// legs in)"): by the room about it and ahead on the walk grid, by a leg pressing on something
    /// standing, and backing out a while after its route stalled (`prowl::BACK_OUT`). Its policy's
    /// correction fades out while it squeezes or backs (the walk alone: it never trained there).
    fn squeeze_spider(&mut self, i: usize, pos: Vec3, ground: f32) {
        let tick = self.tick;
        let on = self.den.tune.squeeze;
        if on && tick >= self.spiders[i].looked + PRESS_EVERY {
            self.spiders[i].looked = tick;
            let s = &self.spiders[i];
            let mine = [s.spider.torso, s.spider.abdomen];
            // (on a wall by its own feet, what it stands on is not pressing on it)
            let below = s.climb.on().then_some(s.climb.below);
            let pressed = self.spider_contacts(i, 0.03).iter().any(|t| {
                !mine.contains(&t.part)
                    && t.other != self.ground
                    && t.normal.y.abs() < PRESS_STEEP
                    && t.point.y - ground > PRESS_OVER
                    && below.is_none_or(|b| t.normal.dot(b) < 0.7)
            });
            if pressed {
                self.spiders[i].pressed = tick;
            }
        }
        let s = &self.spiders[i];
        let way = s.dir.with_y(0.0).normalize_or_zero();
        // (the walk grid is the ground's: not for one on a wall or under a ceiling)
        let room = if on && s.speed > 0.0 && !s.climb.on() {
            SQUEEZE_AHEAD
                .iter()
                .filter_map(|d| self.nav.room_known(crate::smart::cell_of(pos + way * *d)))
                .fold(crate::smart::ROOM_MOST, u8::min) as f32
        } else {
            crate::smart::ROOM_MOST as f32
        };
        let by_room = ((ROOM_FULL - room) / (ROOM_FULL - ROOM_TUCKED)).clamp(0.0, 1.0);
        let by_touch = if on && s.pressed > 0 && tick < s.pressed + (PRESS_HOLD / DT) as u64 {
            1.0
        } else {
            0.0
        };
        let backing = (on && tick < s.wits.back_out) || s.rage.backing;
        // (on a wall it hugs it, its legs pulled in: spread out there, its feet came off and it fell
        // in 3 of 3 tries, and pulled in it climbed, D-182)
        let on_wall = s.climb.on() && s.climb.stuck > 0 && s.climb.below.y.abs() < WALL_STEEP;
        let by_wall = if on_wall { 1.0 } else { 0.0 };
        let tuck = s.tuck_held.unwrap_or(by_room.max(by_touch).max(by_wall));
        let share = s.walker.share();
        let s = &mut self.spiders[i];
        if backing {
            s.speed = 0.0;
        }
        s.gait
            .squeeze(tuck, if backing { BACK_OUT_SPEED } else { 0.0 });
        let want = if s.gait.tuck_want > 0.0 || s.gait.tuck > 0.0 || backing || s.climb.on() {
            0.0
        } else {
            share
        };
        let step = SHARE_EASE * share * DT;
        s.share_now += (want - s.share_now).clamp(-step, step);
    }

    /// Spider `i` stood up where it lay: every body put back in its standing pose about
    /// `at` (on the ground there), facing `yaw`, still.
    fn right_spider(&mut self, i: usize, at: Vec3, yaw: f32) {
        self.place_spider(i, at, yaw, false);
        self.spiders[i].righted += 1;
        println!(
            "play: a spider stood up again at ({:.1}, {:.1})",
            at.x, at.z
        );
    }

    /// Spider `i` dead long enough: gone, and a new one standing in a dark alley away from every
    /// player (`away`), along it (D-100), or else on open ground away from them, facing the start
    /// (its bodies, put back in their standing pose there, motors on again). With nowhere open,
    /// tried again in `RETRY` s.
    pub(crate) fn spider_again(&mut self, i: usize, away: &[Vec3]) {
        let start = Vec3::from(self.city.spawn);
        let taken: Vec<Vec3> = (0..self.spiders.len())
            .filter(|&j| j != i && self.spiders[j].dead.is_none())
            .map(|j| self.spiders[j].spider.torso_state(&self.world).0)
            .collect();
        // (in a dark alley away from everyone, D-100; else on open ground away from them)
        let spot = self.lair_for(&taken, away).or_else(|| {
            self.spider_spot(start, &taken, away).map(|at| {
                let to = (start - at).with_y(0.0);
                (at, to.x.atan2(to.z))
            })
        });
        let Some((at, yaw)) = spot else {
            let again = self.settings.get(crate::settings::K::SpiderAgain);
            let wait = ((again - RETRY).max(0.0) / DT).round() as u64;
            self.spiders[i].dead = Some(self.tick.saturating_sub(wait));
            return;
        };
        // its legs off come back with it, whole (let go first by whoever holds one)
        let off: Vec<BodyId> = self.spiders[i]
            .spider
            .segments
            .iter()
            .copied()
            .filter(|&b| self.spiders[i].spider.is_off(b))
            .collect();
        for p in self.players.iter_mut() {
            if p.held.is_some_and(|b| off.contains(&b)) {
                p.held = None;
            }
            p.selected.retain(|b| !off.contains(b));
        }
        self.place_spider(i, at, yaw, true);
        let s = &mut self.spiders[i];
        s.wits = crate::prowl::Wits::at(at);
        if let Err(e) = s.spider.mend(&mut self.world) {
            eprintln!("play: a spider's legs back on: {e}");
        }
        s.parts = Self::spider_parts(&s.spider);
        s.spider.wake(&mut self.world);
        s.dead = None;
        s.closing.clear();
        s.last_v.clear();
        s.home = at;
        let near = away
            .iter()
            .map(|p| (*p - at).with_y(0.0).length())
            .fold(f32::INFINITY, f32::min);
        println!(
            "play: a new spider at ({:.1}, {:.1}), the nearest player {near:.0} m off",
            at.x, at.z
        );
    }

    /// One of the town's spiders made again after a spell took it away (spawnzs2): in a dark alley
    /// away from every player, else on open ground away from them, as `spider_again` stands one
    /// after a death. Whether it stood one.
    pub(crate) fn town_spider_anew(&mut self) -> bool {
        let start = Vec3::from(self.city.spawn);
        let away = self.player_spots();
        let taken: Vec<Vec3> = self
            .spiders
            .iter()
            .filter(|h| h.dead.is_none())
            .map(|h| h.spider.torso_state(&self.world).0)
            .collect();
        let spot = self.lair_for(&taken, &away).or_else(|| {
            self.spider_spot(start, &taken, &away).map(|at| {
                let to = (start - at).with_y(0.0);
                (at, to.x.atan2(to.z))
            })
        });
        let Some((at, yaw)) = spot else {
            return false;
        };
        match self.spawn_spider(at, yaw) {
            Ok(()) => {
                println!(
                    "play: a new spider at ({:.1}, {:.1}) after one was despawned",
                    at.x, at.z
                );
                true
            }
            Err(e) => {
                eprintln!("play: a spider anew: {e}");
                false
            }
        }
    }

    /// Spider `i` taken out of the world and the list for good (a spawned one despawned, or dead its
    /// while, D-177's addition): whatever holds a part of it let go, its hinges and its bodies gone,
    /// off every page, its webs with it; whatever keeps a spider by its place in the list (the
    /// webs, the fires, the stuck rule's clocks, the wand's current) told the spiders after it moved
    /// up one.
    pub(crate) fn forget_spider(&mut self, i: usize) {
        if i >= self.spiders.len() {
            return;
        }
        let sp = &self.spiders[i].spider;
        let bodies: Vec<BodyId> = [sp.torso, sp.abdomen]
            .into_iter()
            .chain(sp.segments.iter().copied())
            .collect();
        for p in self.players.iter_mut() {
            if p.held.is_some_and(|b| bodies.contains(&b)) {
                p.held = None;
                p.rigid = false;
            }
            p.selected.retain(|b| !bodies.contains(b));
            match p.hand.shock.map(|s| s.on) {
                Some(crate::shock::Target::Spider(j)) if j == i => p.hand.shock = None,
                Some(crate::shock::Target::Spider(j)) if j > i => {
                    if let Some(s) = p.hand.shock.as_mut() {
                        s.on = crate::shock::Target::Spider(j - 1);
                    }
                }
                _ => {}
            }
        }
        // (its hinges and its weld first, and whatever else holds one of its bodies: a body a
        // constraint holds cannot be taken out)
        let mut held: Vec<oxijolt::AnyConstraintId> = Vec::new();
        for &b in &bodies {
            for c in self.world.constraints_of_body(b) {
                if !held.contains(&c) {
                    held.push(c);
                }
            }
        }
        for c in held {
            if let Err(e) = self.world.remove_constraint(c) {
                eprintln!("play: a spider's joint out: {e}");
            }
        }
        let objs: Vec<usize> = (0..self.objs.len())
            .filter(|&o| {
                self.objs[o].alive && self.objs[o].body.is_some_and(|b| bodies.contains(&b))
            })
            .collect();
        for o in objs {
            self.remove_obj(o);
        }
        for &b in &bodies {
            if self.world.body(b).is_ok() {
                let _ = self.world.remove_body(b);
            }
        }
        // (its webs go with it; the others' keep their spider)
        while let Some(w) = self.webs.list.iter().position(|w| w.spider == i) {
            self.drop_web(w);
        }
        for w in self.webs.list.iter_mut() {
            if w.spider > i {
                w.spider -= 1;
            }
        }
        self.fire_spider_gone(i);
        self.watch.spider_gone(i);
        let s = self.spiders.remove(i);
        println!("play: spider {} taken away", s.serial);
    }

    /// Every body of spider `i` put in its standing pose turned by `rot` about its middle at
    /// `centre`, still, its walk begun again (a test sets one on a wall or under a ceiling, D-182).
    pub(crate) fn pose_spider(&mut self, i: usize, centre: Vec3, rot: Quat) {
        let s = &mut self.spiders[i];
        for &(b, p, q) in &s.rest {
            if let Ok(mut body) = self.world.body_mut(b) {
                let _ = body.set_position_and_rotation(
                    v3(centre + rot * p),
                    (rot * q).into(),
                    oxijolt::Activation::Activate,
                );
                let _ = body.set_linear_velocity(oxijolt::Vec3::ZERO);
                let _ = body.set_angular_velocity(oxijolt::Vec3::ZERO);
            }
        }
        s.gait = lab::spider_gait::Gait::new(&s.spider.build);
        s.last = vec![0.0; sp::ACT_LEN];
        let rest = s.spider.build.rest_pose();
        s.spider.set_targets(&mut self.world, &rest);
        s.down = 0;
        s.wait = 0;
        // (no move of its legs carried over, D-187)
        if s.poise.take().is_some() {
            s.climb.held = None;
        }
        s.unpoise = None;
        s.mount = None;
        s.learn = None;
    }

    /// Every body of spider `i` put in its standing pose about `at` (on the ground there),
    /// facing `yaw`, still, its walk begun again; its legs that came off too if `all`.
    pub(crate) fn place_spider(&mut self, i: usize, at: Vec3, yaw: f32, all: bool) {
        let ground = self.floor_at(at.x, at.z, at.y.max(0.0) + 3.0);
        let centre = Vec3::new(
            at.x,
            ground + self.spiders[i].spider.build.rest_height + 0.05,
            at.z,
        );
        let turn = Quat::from_rotation_y(yaw);
        // (its feet's grips let go first: set down elsewhere, a held foot would drag it back)
        lab::spider_climb::release_grips(&mut self.world, &mut self.spiders[i].climb);
        let s = &mut self.spiders[i];
        for &(b, p, q) in &s.rest {
            if !all && s.spider.is_off(b) {
                continue;
            }
            if let Ok(mut body) = self.world.body_mut(b) {
                let _ = body.set_position_and_rotation(
                    v3(centre + turn * p),
                    (turn * q).into(),
                    oxijolt::Activation::Activate,
                );
                let _ = body.set_linear_velocity(oxijolt::Vec3::ZERO);
                let _ = body.set_angular_velocity(oxijolt::Vec3::ZERO);
            }
        }
        s.gait = lab::spider_gait::Gait::new(&s.spider.build);
        s.last = vec![0.0; sp::ACT_LEN];
        let rest = s.spider.build.rest_pose();
        s.spider.set_targets(&mut self.world, &rest);
        s.down = 0;
        s.wait = 0;
        // (no move of its legs carried over, D-187)
        if s.poise.take().is_some() {
            s.climb.held = None;
        }
        s.unpoise = None;
        s.mount = None;
        s.learn = None;
    }

    /// After the step: a player on foot (or in an open vehicle, D-86) its cephalothorax touches,
    /// or within `BITE_REACH` of its front, is bitten.
    pub(crate) fn spider_bites(&mut self) {
        if self.spiders.is_empty() {
            return;
        }
        let jaws: Vec<(usize, Vec3, Quat)> = self
            .spiders
            .iter()
            .enumerate()
            .filter(|(_, s)| s.dead.is_none())
            // (in a move other than the bite its jaws bite nobody by touch, D-209)
            .filter(|(i, _)| !self.moving_not_biting(*i))
            .filter_map(|(i, s)| pose(&self.world, s.spider.torso).map(|(p, q)| (i, p, q)))
            .collect();
        let half = sp::CEPH_HALF;
        let mut bitten = Vec::new();
        for (k, p) in self.players.iter().enumerate() {
            // (on foot, a line from your shins to your head; in an open vehicle, your body as it
            // is drawn there, D-86)
            // (in a closed car: only through a gap in it, a broken window or an open door, its
            // jaws reaching a point of them with nothing of the car between, D-182)
            let closed = match self.aboard(k) {
                Some(crate::seats::Car::Jolt(slot))
                    if p.character.is_none() && !self.open_seat(k) && self.closed_car(slot) =>
                {
                    Some(slot)
                }
                _ => None,
            };
            let points: Vec<Vec3> = match p.character.and_then(|c| self.world.character(c).ok()) {
                Some(c) => {
                    let feet = Vec3::from(c.position());
                    (0..6)
                        .map(|n| feet.with_y(feet.y + 0.3 + (HEIGHT - 0.4) * n as f32 / 5.0))
                        .collect()
                }
                None if self.open_seat(k) || closed.is_some() => self.body_points(k),
                None => {
                    // (down, their body touched by the jaws of a spider whose quarry they are,
                    // D-208's sixth addition)
                    if let Mode::Thrown { body, .. } = p.mode
                        && let Some(&(i, _, _)) = jaws.iter().find(|&&(i, _, _)| {
                            self.spiders[i].rage.quarry == Some(p.id) && self.head_touches(i, body)
                        })
                    {
                        bitten.push((k, i));
                    }
                    continue;
                }
            };
            if closed.is_some() {
                // (its head and fangs, come in through a broken window or an open door, touching the
                // body that stands for them on their seat, D-171; nothing else bites in there)
                let seat = self
                    .seat_of_player(k)
                    .and_then(|(car, n)| self.seat_body(car, n));
                if let Some(sb) = seat {
                    if let Some(&(i, _, _)) =
                        jaws.iter().find(|&&(i, _, _)| self.head_touches(i, sb))
                    {
                        bitten.push((k, i));
                    }
                }
                continue;
            }
            for &(i, at, rot) in &jaws {
                let inv = rot.inverse();
                // the nearest of you to its cephalothorax
                let hit = points.iter().any(|&q| {
                    let local = inv * (q - at);
                    let near = local.clamp(-half, half);
                    let d = local.distance(near);
                    d < RADIUS + TOUCH || (d < RADIUS + BITE_REACH && near.z >= half.z - 1e-3)
                });
                if hit {
                    bitten.push((k, i));
                    break;
                }
            }
        }
        for (k, i) in bitten {
            self.spiders[i].bitten += 1;
            println!("play: a spider bit player {}", self.players[k].id);
            self.kill_aboard(k, Cause::Creature);
        }
    }

    /// After the step: a vehicle that met a living spider's body closing at `KILL_KMH` or
    /// faster kills it (D-51), and one that met a leg that fast takes the leg off (D-57). Each
    /// tick every vehicle near it has its closing speed noted; only one near and fast enough,
    /// on a tick some part of it jolted (its speed changing by more than `JOLT` m/s), has its
    /// parts asked what they touch (a query costs up to 0.1 ms); a beam car's presses are read
    /// every tick it is near and fast enough.
    pub(crate) fn spider_hits(&mut self) {
        #[cfg(test)]
        let t0 = Instant::now();
        // (the world's settings, D-75)
        let kill_kmh = self.settings.get(crate::settings::K::KillKmh);
        let takes_legs = self.settings.on(crate::settings::K::CarTakesLegs);
        if self.spiders.iter().all(|s| s.dead.is_some()) {
            return;
        }
        // every vehicle: its middle, its velocity and how far it reaches from its middle
        let mut cars: Vec<(Vec3, Vec3, f32, Car)> = Vec::new();
        for (slot, v) in self.vehs.iter().enumerate() {
            let Ok(b) = self.world.body(v.built.chassis) else {
                continue;
            };
            // (the nose and the tail stand beyond the floor pan)
            let reach = Vec3::from(v.file.chassis.size).length() * 0.5 + 0.8;
            cars.push((
                Vec3::from(b.position()),
                Vec3::from(b.linear_velocity()),
                reach,
                Car::Jolt(slot),
            ));
        }
        for (c, car) in self.beams.iter().enumerate() {
            cars.push((
                car.body.frame().0,
                car.body.velocity(),
                BEAM_REACH,
                Car::Beam(c),
            ));
        }
        let tick = self.tick;
        for i in 0..self.spiders.len() {
            if self.spiders[i].dead.is_some() {
                continue;
            }
            let (pos, _, vel, _) = self.spiders[i].spider.torso_state(&self.world);
            let s = &mut self.spiders[i];
            s.closing.retain(|e| e.0 + CLOSING_TICKS > tick);
            let mut near = Vec::new();
            for &(c, v, reach, who) in &cars {
                let d = (pos - c).with_y(0.0);
                let dist = d.length();
                if dist > reach + NEAR || dist < 1e-3 {
                    continue;
                }
                s.closing.push_back((tick, who, (v - vel).dot(d / dist)));
                near.push((who, c, reach));
            }
            if near.is_empty() {
                s.last_v.clear();
                continue;
            }
            let now: Vec<Vec3> = s
                .parts
                .iter()
                .map(|p| {
                    self.world
                        .body(p.0)
                        .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()))
                })
                .collect();
            let jolted = s.last_v.len() == now.len()
                && now
                    .iter()
                    .zip(&s.last_v)
                    .any(|(a, b)| (*a - *b).length() > JOLT);
            s.last_v = now;
            near.retain(|n| fastest_of(&s.closing, n.0) * 3.6 >= kill_kmh);
            // (Jolt's cars are asked only on a tick a part jolted; what a beam car pressed on
            // costs nothing to read, and Jolt refuses most of its presses on a leg, so a leg it
            // presses need not jolt: D-57)
            if !jolted {
                near.retain(|n| matches!(n.0, Car::Beam(_)));
            }
            if near.is_empty() {
                continue;
            }
            let touched = self.spider_struck(i, &near);
            let sp = &self.spiders[i].spider;
            let body = touched
                .iter()
                .find(|t| t.1 == sp.torso || t.1 == sp.abdomen)
                .map(|t| t.0);
            // each leg met that fast: off at the joint above the part met nearest its root
            let mut legs: Vec<(usize, usize, Car)> = Vec::new();
            for &(who, b) in &touched {
                let Some(j) = sp.segments.iter().position(|&x| x == b) else {
                    continue;
                };
                match legs.iter_mut().find(|l| l.0 == j / 3) {
                    Some(l) if j % 3 < l.1 => *l = (j / 3, j % 3, who),
                    Some(_) => {}
                    None => legs.push((j / 3, j % 3, who)),
                }
            }
            if takes_legs {
                for (leg, at, who) in legs {
                    let along = cars
                        .iter()
                        .find(|c| c.3 == who)
                        .map_or(Vec3::ZERO, |c| c.1.normalize_or_zero());
                    self.sever_leg(i, leg, at, along, Some(Severed::Car(who)));
                }
            }
            // only its body kills it
            if let Some(who) = body {
                let closing = fastest_of(&self.spiders[i].closing, who);
                self.kill_spider(i, closing, who);
            }
        }
        #[cfg(test)]
        tests::cost(t0.elapsed().as_secs_f64() * 1e6);
    }

    /// What of spider `i` the vehicles `near` (each with its middle and reach) touch, each
    /// (vehicle, part) once (its parts within their reach, within `STRUCK` m): a beam car by
    /// what its points pushed this tick, one of Jolt's by its chassis, a panel still on it or
    /// its driver.
    fn spider_struck(&self, i: usize, near: &[(Car, Vec3, f32)]) -> Vec<(Car, BodyId)> {
        let s = &self.spiders[i];
        let mut touched: Vec<(Car, BodyId)> = Vec::new();
        for &(c, _, _) in near {
            if let Car::Beam(b) = c {
                for (id, _) in self.beams[b].body.pushed() {
                    if s.parts.iter().any(|p| p.0 == id) && !touched.contains(&(c, id)) {
                        touched.push((c, id));
                    }
                }
            }
        }
        let ours = |slot: usize, b: BodyId| {
            let v = &self.vehs[slot];
            b == v.built.chassis
                || v.seat.as_ref().is_some_and(|s| s.body == b)
                || v.built
                    .panels
                    .iter()
                    .any(|p| p.body == b && p.weld.is_some())
        };
        let jolt: Vec<(usize, Vec3, f32)> = near
            .iter()
            .filter_map(|&(c, at, reach)| match c {
                Car::Jolt(slot) => Some((slot, at, reach)),
                Car::Beam(_) => None,
            })
            .collect();
        if jolt.is_empty() {
            return touched;
        }
        // (moving things only: a leg on the ground costs more to ask)
        let layers = [oxijolt::ObjectLayer::MOVING, vehicle::PANEL, vehicle::CABIN];
        for &(b, k) in &s.parts {
            let Some((p, q)) = pose(&self.world, b) else {
                continue;
            };
            // (a part beyond every car's reach is not asked: a leg is 1.45 m at most)
            if jolt.iter().all(|j| p.distance(j.1) > j.2 + 1.0) {
                continue;
            }
            let query = oxijolt::CollideShape::new(&s.shapes[k], v3(p), q.into())
                .max_separation_distance(STRUCK);
            let filter = QueryFilter::new().object_layers(&layers);
            let Ok(hits) = self.world.collide_shape(&query, &filter) else {
                continue;
            };
            for slot in jolt.iter().map(|j| j.0) {
                if hits.iter().any(|h| ours(slot, h.body))
                    && !touched.contains(&(Car::Jolt(slot), b))
                {
                    touched.push((Car::Jolt(slot), b));
                }
            }
        }
        touched
    }

    /// Whether spider `i`'s cephalothorax, its fangs with it (`sp::torso_shape`), touches `body`
    /// (within `HEAD_TOUCH` m).
    pub(crate) fn head_touches(&self, i: usize, body: BodyId) -> bool {
        let s = &self.spiders[i];
        let Some((p, q)) = pose(&self.world, s.spider.torso) else {
            return false;
        };
        let query = oxijolt::CollideShape::new(&s.shapes[0], v3(p), q.into())
            .max_separation_distance(HEAD_TOUCH);
        self.world
            .collide_shape(&query, &QueryFilter::new())
            .is_ok_and(|hits| hits.iter().any(|h| h.body == body))
    }

    /// Whether spider `i`'s cephalothorax, its fangs with it, is within `gap` m of `body` (D-184:
    /// eating what is stuck in its web).
    pub(crate) fn head_near(&self, i: usize, body: BodyId, gap: f32) -> bool {
        let s = &self.spiders[i];
        let Some((p, q)) = pose(&self.world, s.spider.torso) else {
            return false;
        };
        let query =
            oxijolt::CollideShape::new(&s.shapes[0], v3(p), q.into()).max_separation_distance(gap);
        self.world
            .collide_shape(&query, &QueryFilter::new())
            .is_ok_and(|hits| hits.iter().any(|h| h.body == body))
    }

    /// What spider `i`'s parts touch (within `gap` m): each part against each body near it, where
    /// and which way that body's face looks; the world but its own bodies.
    pub(crate) fn spider_contacts(&self, i: usize, gap: f32) -> Vec<Touch> {
        let s = &self.spiders[i];
        let mine: Vec<BodyId> = s
            .spider
            .segments
            .iter()
            .copied()
            .chain([s.spider.torso, s.spider.abdomen])
            .collect();
        let filter = QueryFilter::new().exclude_bodies(&mine);
        let mut out = Vec::new();
        for &(b, k) in &s.parts {
            let Some((p, q)) = pose(&self.world, b) else {
                continue;
            };
            let query = oxijolt::CollideShape::new(&s.shapes[k], v3(p), q.into())
                .max_separation_distance(gap);
            let Ok(hits) = self.world.collide_shape(&query, &filter) else {
                continue;
            };
            for h in hits {
                out.push(Touch {
                    part: b,
                    other: h.body,
                    normal: Vec3::from(h.normal),
                    point: Vec3::new(
                        h.point_on_body.x as f32,
                        h.point_on_body.y as f32,
                        h.point_on_body.z as f32,
                    ),
                });
            }
        }
        out
    }

    /// What spider `i`'s parts touch (within `gap` m), each (its part, the other body) once.
    pub(crate) fn spider_touching(&self, i: usize, gap: f32) -> Vec<(BodyId, BodyId)> {
        let mut out = Vec::new();
        for t in self.spider_contacts(i, gap) {
            if !out.contains(&(t.part, t.other)) {
                out.push((t.part, t.other));
            }
        }
        out
    }

    /// Spider `i` killed by `who` closing at `closing` m/s: its motors off, it lies where it
    /// falls; the page hears and sees it ("splat").
    fn kill_spider(&mut self, i: usize, closing: f32, who: Car) {
        let (driver, vel) = match who {
            Car::Jolt(slot) => (
                self.vehs[slot].driver,
                self.world
                    .body(self.vehs[slot].built.chassis)
                    .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity())),
            ),
            Car::Beam(c) => (self.beams[c].driver, self.beams[c].body.velocity()),
        };
        let along = vel.with_y(0.0).normalize_or_zero();
        let model = match who {
            Car::Jolt(slot) => self.vehs[slot].model,
            Car::Beam(c) => self.beams[c].model,
        };
        println!(
            "play: a spider was run down by a {model} closing at {:.0} km/h",
            closing * 3.6
        );
        self.spider_dies(i, along, closing * 3.6, json!(driver));
    }

    /// Spider `i` dies (D-51; a car's doing at `kmh` along `along` by `by`, or the stuck rule's,
    /// D-61, at 0 km/h by nobody): its motors off, it lies where it falls for `AGAIN_AFTER` s;
    /// the page hears and sees it ("splat").
    pub(crate) fn spider_dies(&mut self, i: usize, along: Vec3, kmh: f32, by: Value) {
        self.tally(by.as_u64().map(|b| b as u32), "spiders_killed", 1.0);
        let s = &mut self.spiders[i];
        s.dead = Some(self.tick);
        s.deaths += 1;
        s.closing.clear();
        // (no longer poised or berserk: its eyes calm again, D-187)
        s.poise = None;
        s.mount = None;
        s.learn = None;
        s.unpoise = None;
        s.climb.held = None;
        if s.rage.car.take().is_some() {
            s.rage.strike = None;
            s.rage.reach = None;
            self.tell_eyes(i, false);
        }
        let s = &mut self.spiders[i];
        // (limp, or its legs curled as it lies, D-182)
        s.spider.curl(&mut self.world);
        let at = s.spider.torso_state(&self.world).0;
        self.event(
            "splat",
            at,
            json!({"dir": [along.x, along.y, along.z], "kmh": kmh.round(), "by": by}),
        );
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        /// `spider_hits`'s time on this thread: the most in one tick and the ticks counted (µs).
        static COST: Cell<(f64, f64, u32)> = const { Cell::new((0.0, 0.0, 0)) };
    }

    pub(crate) fn cost(us: f64) {
        COST.with(|c| {
            let (most, all, n) = c.get();
            c.set((most.max(us), all + us, n + 1));
        });
    }

    /// The most and the mean `spider_hits` took a tick since last asked (µs), and starts again.
    fn cost_taken() -> (f64, f64) {
        COST.with(|c| {
            let (most, all, n) = c.replace((0.0, 0.0, 0));
            (most, all / n.max(1) as f64)
        })
    }

    /// Where a crash is set: on a floor 800 m across far east of the town (its top at 0), so
    /// nothing of the town is met.
    pub(crate) const AT: Vec3 = Vec3::new(1000.0, 0.0, -300.0);

    /// A game with one player and the far floor.
    pub(crate) fn far_game() -> Game {
        far_game_seeded(1987)
    }

    /// As `far_game`, the town made from `seed` (1987 the tests' town).
    pub(crate) fn far_game_seeded(seed: u32) -> Game {
        let mut g = Game::new(seed, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        drop(rx);
        g.join(tx);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(AT.x, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        g
    }

    /// The town's spider standing at `AT`, facing `yaw`, told to stand (not to hunt), settled
    /// a second.
    fn spider_at(g: &mut Game, yaw: f32, k: f32) {
        let w = Walker::town().expect("the town's walker");
        // (as the town's: its legs free to pull in, its fangs solid, D-182; `PLAY_SPIDER_FOLD=0` as
        // before)
        let b = w.build().heavier(k);
        let b = if std::env::var("PLAY_SPIDER_FOLD").is_ok_and(|v| v.trim() == "0") {
            b
        } else {
            let b = reach(b.squeezing());
            if std::env::var("PLAY_SPIDER_FANGS").is_ok_and(|v| v.trim() == "0") {
                b
            } else {
                b.fanged()
            }
        };
        g.spawn_spider_as(AT, yaw, w, b).expect("a spider");
        let i = g.spiders.len() - 1;
        g.spiders[i].told = Some((Quat::from_rotation_y(yaw) * Vec3::Z, 0.0));
        for _ in 0..60 {
            g.step();
        }
    }

    /// The spider's middle, how upright it is (its back's up, 1 standing) and its body's speed.
    fn how(g: &Game) -> (Vec3, f32, f32) {
        let (p, r, v, _) = g.spiders[0].spider.torso_state(&g.world);
        (p, (r * Vec3::Y).y, v.length())
    }

    /// What a car is driven into: the town's spider (`k` times its build's weight; facing the
    /// car, or broadside), or a pole 0.24 m across (the crash yard's and `gmat`'s).
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Into {
        Spider(f32),
        Side(f32),
        Pole,
    }

    /// What a crash did, to the car and to what it hit.
    #[derive(Debug)]
    #[allow(dead_code)]
    struct Crash {
        /// Its speed at the hit and 1 s after it began (km/h, along its way).
        before: f32,
        after: f32,
        /// Its engine (0..1), the pieces it lost, how far its nose crushed (m: the most any
        /// crush mount gave, or a beam car's nose shorter) and beams torn.
        engine: f32,
        lost: Vec<String>,
        crush: f32,
        torn: u32,
        burning: bool,
        /// What became of the one driving: "in", "thrown", "dead" (and bitten by it).
        driver: &'static str,
        bitten: u32,
        /// The spider: killed, the "splat"s heard, its body's fastest after the hit (km/h),
        /// righted, and where it lies 3 s on: its middle's height, its back's up; the legs it
        /// lost (leg, the joint it let go at: 0 the hip, 1 the femur's root, 2 the knee) and the
        /// "sever"s heard.
        dead: bool,
        splats: usize,
        flung: f32,
        righted: u32,
        height: f32,
        up: f32,
        legs: Vec<(usize, usize)>,
        severs: usize,
    }

    /// `model` (as the game tunes it, someone driving it in neutral) sent at `kmh` square into
    /// `into`, its middle on the spider's (or the pole's) line; 3 s. The game is handed back
    /// for more.
    fn crash_in(model: &'static str, kmh: f32, into: Into) -> (Game, Crash) {
        crash_off(model, kmh, into, 0.0)
    }

    /// As `crash_in`, its line `off` m to the side (+x) of the spider's middle.
    fn crash_off(model: &'static str, kmh: f32, into: Into, off: f32) -> (Game, Crash) {
        let mut g = far_game();
        match into {
            Into::Spider(k) => spider_at(&mut g, std::f32::consts::PI, k),
            Into::Side(k) => spider_at(&mut g, std::f32::consts::FRAC_PI_2, k),
            Into::Pole => {
                g.world
                    .create_body(
                        &Shape::new_cylinder(2.0, 0.12).unwrap(),
                        &BodySettings::new_static().position(v3(AT + Vec3::Y * 2.0)),
                    )
                    .unwrap();
                for _ in 0..60 {
                    g.step();
                }
            }
        }
        let v = kmh / 3.6;
        let beam = model.starts_with("jeep3") || model.starts_with("jeep4");
        // its nose 0.6 s short of the spider's front feet (1.9 m ahead of its middle): 2.4 m
        // ahead of its own middle (D-51's cars), or as far as its file reaches (the cyber
        // truck's, the dually's plow)
        let nose = if beam {
            2.4
        } else {
            let f = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
            f.panels
                .iter()
                .map(|p| p.at[2] + p.size[2] * 0.5)
                .chain(f.chassis.hull.iter().flatten().map(|h| h[0]))
                .fold(f.chassis.size[2] * 0.5, f32::max)
                .max(2.4)
        };
        let start = AT - Vec3::Z * (1.9 + nose + 0.6 * v) + Vec3::X * off;
        let mut slot = 0;
        let mut car = 0;
        if beam {
            car = g
                .beams
                .iter()
                .position(|c| c.model == model)
                .expect("the beam car");
            g.reset_beam(car, start, 0.0);
            g.enter_beam_running(0, car);
            g.beams[car].body.set_gear(0);
            g.beams[car].want = 0;
        } else {
            slot = g
                .vehs
                .iter()
                .position(|v| v.model == model)
                .expect("the car");
            let group = g.vehs[slot].group;
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
            tune(&mut file);
            g.despawn_vehicle(slot);
            g.spawn_vehicle(model, file, group, start, 0.0, false, None)
                .unwrap();
            g.enter_running(0, slot).expect("in");
            g.set_gear(slot, 0);
        }
        for _ in 0..20 {
            g.step();
        }
        let held: Vec<String> = if beam {
            Vec::new()
        } else {
            g.vehs[slot]
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .map(|p| p.id.clone())
                .collect()
        };
        // sent off at the speed, and again a quarter second later, once Jolt's wheels have
        // spun up to it (they skid it down 3 km/h at first)
        for again in 0..2 {
            if beam {
                for n in &mut g.beams[car].body.nodes {
                    n.v.z = v;
                }
                for w in &mut g.beams[car].body.wheels {
                    w.spin = v / w.radius;
                }
            } else {
                let mut bodies: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
                    .chain(g.vehs[slot].built.panels.iter().map(|p| p.body))
                    .collect();
                if let Some(s) = &g.vehs[slot].seat {
                    bodies.push(s.body);
                }
                for b in bodies {
                    if let Ok(mut b) = g.world.body_mut(b) {
                        b.activate();
                        let mut vel = Vec3::from(b.linear_velocity());
                        vel.z = v;
                        let _ = b.set_linear_velocity(vel.into());
                    }
                }
            }
            if again == 0 {
                for _ in 0..15 {
                    g.step();
                }
            }
        }
        g.events.clear();
        let nose = |b: &gmat::beam::BeamBody| {
            let i = |n: &str| b.names[n] as usize;
            let pts = b.local_points();
            ((b.shape[i("bf1lo")] + b.shape[i("bf2lo")]) - (pts[i("bf1lo")] + pts[i("bf2lo")])).z
                * 0.5
        };
        let speed = |g: &Game| {
            if beam {
                g.beams[car].body.velocity().z
            } else {
                g.world
                    .body(g.vehs[slot].built.chassis)
                    .map_or(0.0, |b| Vec3::from(b.linear_velocity()).z)
            }
        };
        let spider = !g.spiders.is_empty();
        let (mut hit, mut before, mut after) = (None, 0.0, 0.0);
        let (mut crush, mut flung) = (0.0f32, 0.0f32);
        let mut last = speed(&g);
        let (mut height, mut up) = (0.0, 0.0);
        let mut died = None;
        for t in 0..300 {
            g.step();
            let s = speed(&g);
            let body = if spider { how(&g).2 } else { 0.0 };
            if hit.is_none() && (last - s > 0.3 || body > 0.6) {
                hit = Some(t);
                before = last * 3.6;
            }
            if hit.is_some_and(|h| t == h + 60) {
                after = s * 3.6;
            }
            last = s;
            if hit.is_some() {
                flung = flung.max(body * 3.6);
            }
            if !beam {
                for p in &g.vehs[slot].built.panels {
                    crush = crush.max(p.crushed(&g.world));
                }
            }
            if spider && died.is_none() && g.spiders[0].dead.is_some() {
                died = Some(t);
            }
            if spider && hit.is_some_and(|h| t == died.unwrap_or(h) + 180) {
                let (p, u, _) = how(&g);
                (height, up) = (p.y - g.floor_at(p.x, p.z, p.y + 1.0), u);
            }
        }
        let driver = match g.players[0].mode {
            Mode::Drive { .. } | Mode::Beam { .. } | Mode::Ride { .. } => "in",
            Mode::Thrown { .. } => "thrown",
            Mode::Bubble { .. } => "bubble",
            Mode::Dead { .. } => "dead",
            Mode::Walk => "walking",
        };
        let (engine, lost, torn, burning) = if beam {
            let b = &g.beams[car].body;
            crush = nose(b);
            (b.engine(), Vec::new(), b.broken, b.blown)
        } else {
            let v = &g.vehs[slot];
            let lost = held
                .iter()
                .filter(|id| {
                    v.built
                        .panels
                        .iter()
                        .any(|p| &p.id == *id && p.weld.is_none())
                })
                .cloned()
                .collect();
            (v.engine, lost, 0, v.burning)
        };
        let (dead, righted, bitten) = g
            .spiders
            .first()
            .map_or((false, 0, 0), |s| (s.dead.is_some(), s.righted, s.bitten));
        let splats = g.events.iter().filter(|e| e["k"] == "splat").count();
        let severs = g.events.iter().filter(|e| e["k"] == "sever").count();
        let legs = g
            .spiders
            .first()
            .map_or(Vec::new(), |s| s.spider.legs_off());
        let c = Crash {
            before,
            after,
            engine,
            lost,
            crush,
            torn,
            burning,
            driver,
            bitten,
            dead,
            splats,
            flung,
            righted,
            height,
            up,
            legs,
            severs,
        };
        (g, c)
    }

    fn crash(model: &'static str, kmh: f32, into: Into) -> Crash {
        crash_in(model, kmh, into).1
    }

    #[test]
    fn a_car_at_speed_kills_the_spider() {
        // "the spider needs to be killable with a car at high speed" (D-51): square on, a
        // sedan and the v4 jeep at 60 km/h; a sedan into its side at 60
        for (model, into) in [
            ("sedan", Into::Spider(HEAVY)),
            ("sedan", Into::Side(HEAVY)),
            ("jeep4", Into::Spider(HEAVY)),
        ] {
            let (g, c) = crash_in(model, 60.0, into);
            eprintln!(
                "KILLED: a {model} at {:.1} km/h into {into:?}: dead {}, {} splat, legs off {:?}, \
                 its body flung at {:.1} km/h, lying 3 s on at {:.2} m, up {:.2}; the {model} \
                 left at {:.1} km/h",
                c.before, c.dead, c.splats, c.legs, c.flung, c.height, c.up, c.after
            );
            assert!(c.dead && c.splats == 1, "{model} into {into:?}: not killed");
            assert!(g.spiders[0].deaths == 1);
        }
    }

    #[test]
    fn a_slow_knock_does_not_kill_it_and_it_stands_again() {
        // below the line it is knocked about and stays alive: a sedan, the bike and the v4
        // jeep at 40 km/h square on, a sedan into its side at 45; then told to walk, it walks
        for (model, kmh, into) in [
            ("sedan", 40.0, Into::Spider(HEAVY)),
            ("motorbike", 40.0, Into::Spider(HEAVY)),
            ("jeep4", 40.0, Into::Spider(HEAVY)),
            ("sedan", 45.0, Into::Side(HEAVY)),
        ] {
            let (mut g, c) = crash_in(model, kmh, into);
            let from = how(&g).0;
            let ahead = (g.spiders[0].spider.torso_state(&g.world).1 * Vec3::Z).with_y(0.0);
            g.spiders[0].told = Some((ahead.normalize_or(Vec3::Z), 0.5));
            for _ in 0..180 {
                g.step();
            }
            let (to, up, _) = how(&g);
            let walked = (to - from).with_y(0.0).length();
            eprintln!(
                "KNOCKED: a {model} at {:.1} km/h into {into:?}: dead {}, legs off {:?}, its \
                 body flung at {:.1} km/h, righted {}; told to walk, 3 s later {walked:.1} m on, \
                 up {up:.2}",
                c.before, c.dead, c.legs, c.flung, g.spiders[0].righted
            );
            assert!(!c.dead && c.splats == 0, "{model} at {kmh} killed it");
            assert!(
                c.legs.is_empty() && c.severs == 0,
                "{model} at {kmh} took a leg"
            );
            assert!(c.flung > 1.0, "{model} at {kmh} did not move it");
            assert!(up > 0.9 && walked > 1.0, "it did not walk on after {model}");
        }
        // knocked over (shoved up at one side of its body, 1.5 m/s of its weight a tick for
        // four ticks: Jolt refuses more at once, too fast a spin), it stands up again where it
        // lies
        let mut g = far_game();
        spider_at(&mut g, 0.0, HEAVY);
        let (torso, m) = (g.spiders[0].spider.torso, g.spiders[0].spider.build.mass());
        for _ in 0..4 {
            let (p, r, _, _) = g.spiders[0].spider.torso_state(&g.world);
            let side = p + r * Vec3::X * sp::CEPH_HALF.x;
            if let Ok(mut b) = g.world.body_mut(torso) {
                b.add_impulse_at_point((Vec3::Y * m * 1.5).into(), v3(side))
                    .expect("a shove Jolt takes");
            }
            g.step();
        }
        let mut lowest = 1.0f32;
        for _ in 0..600 {
            g.step();
            lowest = lowest.min(how(&g).1);
        }
        let (_, up, _) = how(&g);
        eprintln!(
            "ROLLED: its back's up at least {lowest:.2}; righted {}; 10 s on, up {up:.2}",
            g.spiders[0].righted
        );
        assert!(lowest < UPRIGHT && g.spiders[0].righted >= 1 && up > 0.9);
        assert!(g.spiders[0].dead.is_none());
    }

    #[test]
    fn the_spider_shrugs_off_bullets_and_crates() {
        // "shrugs off bullets and crates": a magazine into its front, a crate flung at the
        // wand's full charge into it, one yeeted, one dropped from 8 m onto its back; and what
        // the sword does to it (the blade left as it is). Each against the spider before
        // D-51 (its build's own weight) for scale.
        for k in [HEAVY, 1.0] {
            let mut g = far_game();
            spider_at(&mut g, std::f32::consts::PI, k);
            let torso = g.spiders[0].spider.torso;
            let start = how(&g).0;
            let mut fastest = 0.0f32;
            let mut watch = |g: &mut Game, ticks: u32, fastest: &mut f32| {
                for _ in 0..ticks {
                    g.step();
                    *fastest = fastest.max(how(g).2);
                }
            };
            // (D-51's magazine: the pistol's twelve then; it holds seven since D-91)
            const ROUNDS: u32 = 12;
            for _ in 0..ROUNDS {
                let at = how(&g).0 + Vec3::new(0.0, 0.05, -sp::CEPH_HALF.z);
                g.shot_hit(torso, at, Vec3::Z, 1);
                watch(&mut g, FIRE_TICKS as u32, &mut fastest);
            }
            let shot = (how(&g).0 - start).with_y(0.0).length();
            let shot_fastest = fastest;
            // crates: 30 kg, 1 m across
            let crate_body = g
                .objs
                .iter()
                .find(|o| o.alive && o.mat == "wood")
                .and_then(|o| o.body)
                .expect("a crate");
            let mut throw = |g: &mut Game, from: Vec3, vel: Vec3| {
                if let Ok(mut b) = g.world.body_mut(crate_body) {
                    let _ = b.set_position(v3(from), oxijolt::Activation::Activate);
                    let _ = b.set_rotation(Quat::IDENTITY.into(), oxijolt::Activation::Activate);
                    let _ = b.set_linear_velocity(vel.into());
                    let _ = b.set_angular_velocity(oxijolt::Vec3::ZERO);
                }
                let before = how(g).0;
                let mut most = 0.0f32;
                for _ in 0..90 {
                    g.step();
                    most = most.max(how(g).2);
                }
                ((how(g).0 - before).with_y(0.0).length(), most)
            };
            let ahead = |g: &Game| how(g).0 + Vec3::new(0.0, 0.1, -2.2);
            let a = ahead(&g);
            let flung = throw(&mut g, a, Vec3::Z * FLING);
            let a = ahead(&g);
            let yeeted = throw(&mut g, a, Vec3::Z * YEET);
            let above = how(&g).0 + Vec3::new(0.0, 8.0, -0.5);
            let dropped = throw(&mut g, above, Vec3::ZERO);
            // the sword: five strikes across its cephalothorax
            let before = how(&g).0;
            let mut struck = 0.0f32;
            for _ in 0..5 {
                g.strike(torso, Vec3::X, 1);
                watch(&mut g, STRIKE_AGAIN as u32, &mut struck);
            }
            let swept = (how(&g).0 - before).with_y(0.0).length();
            let (_, up, _) = how(&g);
            let s = &g.spiders[0];
            eprintln!(
                "SHRUGS (x{k}, {:.0} kg): {ROUNDS} rounds moved it {shot:.2} m, its body at \
                 most {shot_fastest:.2} m/s; a crate at {FLING} m/s {:.2} m, {:.2} m/s; at \
                 {YEET} m/s {:.2} m, {:.2} m/s; dropped from 8 m {:.2} m, {:.2} m/s; five \
                 sword strikes {swept:.2} m, {struck:.2} m/s; dead {}, up {up:.2}",
                s.spider.build.mass(),
                flung.0,
                flung.1,
                yeeted.0,
                yeeted.1,
                dropped.0,
                dropped.1,
                s.dead.is_some()
            );
            assert!(s.dead.is_none() && s.deaths == 0);
            if k == HEAVY {
                assert!(shot < 0.2 && shot_fastest < 0.3, "the bullets moved it");
                assert!(flung.1 < 1.5 && yeeted.1 < 1.5, "a crate moved it");
                assert!(up > 0.9);
            }
        }
    }

    #[test]
    fn hitting_the_spider_hurts_the_car() {
        // "and should damage the car significantly": a sedan at 60 km/h into it, against the
        // same into a pole 0.24 m across
        let spider = crash("sedan", 60.0, Into::Spider(HEAVY));
        let pole = crash("sedan", 60.0, Into::Pole);
        eprintln!(
            "HURTS: a sedan at {:.1} km/h into the spider: engine {:.0}%, crushed {:.2} m, lost \
             {:?}, left at {:.1} km/h, its driver {}; into a pole: engine {:.0}%, crushed {:.2} \
             m, lost {:?}, left at {:.1} km/h, its driver {}",
            spider.before,
            spider.engine * 100.0,
            spider.crush,
            spider.lost,
            spider.after,
            spider.driver,
            pole.engine * 100.0,
            pole.crush,
            pole.lost,
            pole.after,
            pole.driver
        );
        assert!(spider.engine < 0.5, "its engine came off too well");
        assert!(spider.engine < pole.engine + 0.25);
        assert!(spider.after < spider.before * 0.4, "it was hardly slowed");
        assert!(spider.lost.len() >= 2);
    }

    #[test]
    fn a_dead_spider_lies_then_a_new_one_comes_away_from_players() {
        // "easy to die, easy to respawn": run down (a sedan into its side: square on, its body
        // comes to rest on the car's nose), it lies limp where it fell; `AGAIN_AFTER` s on it
        // is gone and a new one stands on open ground away from every player (the player
        // waiting where the first spider in town would have stood)
        let (mut g, c) = crash_in("sedan", 60.0, Into::Side(HEAVY));
        assert!(c.dead);
        let died = g.spiders[0].dead.unwrap();
        let car = g.vehs.iter().position(|v| v.model == "sedan").unwrap();
        g.set_gear(car, 0);
        // (the engine off, then out by the door, D-96)
        g.out_by_door(0);
        // (and the sedan taken out of the world: what is judged is the dead spider lying on the
        // ground, not draped on a car. The 1.10 sedan with its cage left one of its legs across the
        // bonnet propping its body 0.58 m up, against 0.54 plain and a standing one's 0.66 to 0.67,
        // softcar2-on, D-202)
        g.despawn_vehicle(car);
        let start = Vec3::from(g.city.spawn);
        let first = g.spider_spot(start, &[], &[]).expect("open ground");
        if let Some(cid) = g.players[0].character {
            let floor = g.floor_at(first.x, first.z, first.y + 2.0);
            let _ = g
                .world
                .character_mut(cid)
                .unwrap()
                .set_position(v3(first.with_y(floor + 0.05)));
        }
        // (its height over whatever is under it, a ray down past its own bodies: dead on a car's
        // bonnet it lies there, D-182)
        let lying = |g: &Game| {
            let (p, u, v) = how(g);
            let s = &g.spiders[0].spider;
            let mine: Vec<BodyId> = s
                .segments
                .iter()
                .copied()
                .chain([s.torso, s.abdomen])
                .collect();
            let ray = oxijolt::RayCast::new(v3(p), oxijolt::Vec3::new(0.0, -5.0, 0.0));
            let under = g
                .world
                .cast_ray(&ray, &QueryFilter::new().exclude_bodies(&mine))
                .ok()
                .flatten()
                .map_or(g.floor_at(p.x, p.z, p.y + 1.0), |h| p.y - h.distance);
            (p.y - under, u, v)
        };
        while g.tick < died + 600 {
            g.step();
        }
        let (h10, _, v10) = lying(&g);
        let corpse = how(&g).0;
        // (`DEAD_TRACE=1`: where the corpse lies against the sedan, and what is under it)
        if std::env::var_os("DEAD_TRACE").is_some() {
            let car = g.vehs.iter().position(|v| v.model == "sedan").unwrap_or(0);
            let (cp, cr) =
                pose(&g.world, g.vehs[car].built.chassis).unwrap_or((Vec3::ZERO, Quat::IDENTITY));
            let s = &g.spiders[0].spider;
            let mine: Vec<BodyId> = s
                .segments
                .iter()
                .copied()
                .chain([s.torso, s.abdomen])
                .collect();
            let ray = oxijolt::RayCast::new(v3(corpse), oxijolt::Vec3::new(0.0, -5.0, 0.0));
            let hit = g
                .world
                .cast_ray(&ray, &QueryFilter::new().exclude_bodies(&mine))
                .ok()
                .flatten();
            let what = hit.map(|h| {
                let name = g.vehs[car]
                    .built
                    .panels
                    .iter()
                    .find(|p| p.body == h.body)
                    .map(|p| p.id.clone())
                    .or_else(|| (g.vehs[car].built.chassis == h.body).then(|| "chassis".into()))
                    .unwrap_or(format!("{:?}", h.body));
                (name, h.distance)
            });
            println!(
                "DEADTRACE the corpse at {:.2?} in the car's frame, the car's chassis at y {:.3}; under it {what:?}; caged {}",
                cr.inverse() * (corpse - cp),
                cp.y,
                g.cage_of(car).is_some()
            );
            for (k, b) in mine.iter().enumerate() {
                if let Some((x, _)) = pose(&g.world, *b) {
                    println!(
                        "DEADTRACE part {k} at {:.2?} in the car's frame",
                        cr.inverse() * (x - cp)
                    );
                }
            }
        }
        let again = died + (AGAIN_AFTER / DT).round() as u64;
        while g.tick < again - 1 {
            g.step();
        }
        let still = g.spiders[0].dead.is_some() && how(&g).0.distance(corpse) < 0.5;
        g.step();
        g.step();
        let back = g.spiders[0].dead.is_none();
        let at = how(&g).0;
        let you = g.player_spots()[0];
        let off = (at - you).with_y(0.0).length();
        g.spiders[0].told = None;
        for _ in 0..120 {
            g.step();
        }
        let (stand, up, _) = lying(&g);
        eprintln!(
            "AGAIN: 10 s dead its body {h10:.2} m off the ground, moving {v10:.2} m/s; still \
             there at {:.0} s {still}; a new one at {:.0} s {back}, at ({:.1}, {:.1}), {off:.1} m \
             from the player (the first spot {:.1} m from them); 2 s on its body {stand:.2} m up, \
             its back's up {up:.2}",
            AGAIN_AFTER - DT,
            AGAIN_AFTER + DT,
            at.x,
            at.z,
            (first - you).with_y(0.0).length()
        );
        // (lying is lower than standing: its body came to rest 0.20 to 0.48 m up over 29 runs,
        // on the car's nose or its own legs as the world's bodies fell, against 0.66 m up for
        // a standing one; a fixed 0.4 m flipped with every body added after the town, D-80)
        assert!(
            h10 < stand - 0.1 && v10 < 0.1,
            "the corpse does not lie still and low ({h10:.2} m up, a standing one {stand:.2})"
        );
        assert!(still, "it went before its time");
        assert!(back, "no new spider");
        assert!(
            off >= PLACE_FROM - 0.5,
            "the new one is {off:.1} m from the player"
        );
        assert!(stand > 0.5 && up > 0.9, "the new one does not stand");
    }

    /// Player 0 looking at `at` (the yaw and pitch its input sends).
    fn look_at(g: &mut Game, at: Vec3) {
        let eye = g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()) + Vec3::Y * (HEIGHT - 0.18))
            .expect("the player stands");
        let d = at - eye;
        g.players[0].input.yaw = (-d.x).atan2(-d.z);
        g.players[0].input.pitch = d.y.atan2(d.with_y(0.0).length());
    }

    /// A wave of the sword, as the game's own tests wave it: lit, swept `half` rad either side
    /// of where you look over `ticks`, then let go.
    fn swing(g: &mut Game, half: f32, ticks: u32) {
        let yaw = g.players[0].input.yaw;
        g.players[0].input.grab = true;
        g.players[0].input.yaw = yaw - half;
        for _ in 0..10 {
            g.step();
        }
        for i in 0..=ticks {
            g.players[0].input.yaw = yaw - half + 2.0 * half * i as f32 / ticks as f32;
            g.step();
        }
        g.players[0].input.grab = false;
        g.players[0].input.yaw = yaw;
        for _ in 0..8 {
            g.step();
        }
    }

    /// Player 0, holding the sword, stood 2.6 m out from leg `leg`'s hip along the way it
    /// points (0.75 m past its foot), looking at its part `part`'s middle; waved at it `half`
    /// rad either side until it comes off, `most` waves at the most. The waves it took (None:
    /// it did not come off), the legs that came off in them (each leg and the joint it let go
    /// at) and the "sever"s heard.
    fn wave_at_leg(
        g: &mut Game,
        leg: usize,
        part: usize,
        half: f32,
        most: u32,
    ) -> (Option<u32>, Vec<(usize, usize)>, usize) {
        g.give_wand(0, crate::Tool::Sword);
        let s = &g.spiders[0].spider;
        let (c, r, _, _) = s.torso_state(&g.world);
        let hip = c + r * s.build.hip(leg);
        let out = (r * (s.build.rest_foot(leg) - s.build.hip(leg)))
            .with_y(0.0)
            .normalize();
        let stand = hip + out * 2.6;
        let target = s.segments[leg * 3 + part];
        let floor = g.floor_at(stand.x, stand.z, stand.y + 1.5);
        let cid = g.players[0].character.expect("the player stands");
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(stand.with_y(floor + 0.05)))
            .unwrap();
        for _ in 0..20 {
            g.step();
        }
        let severs = |g: &Game| g.events.iter().filter(|e| e["k"] == "sever").count();
        let (heard, had) = (severs(g), g.spiders[0].spider.legs_off());
        for n in 1..=most {
            let at = pose(&g.world, target).map_or(hip, |p| p.0);
            look_at(g, at);
            swing(g, half, 20);
            for _ in 0..12 {
                g.step();
            }
            if g.spiders[0].spider.cut[leg].is_some() {
                let now = g.spiders[0].spider.legs_off();
                let new = now.into_iter().filter(|l| !had.contains(l)).collect();
                return (Some(n), new, severs(g) - heard);
            }
        }
        (None, Vec::new(), severs(g) - heard)
    }

    #[test]
    fn the_sword_takes_off_a_leg() {
        // "i'm wondering if the sword should be able to take off a leg though" (D-57): waved at
        // a leg's femur, then another's tibia, from beyond its foot, it comes off at the part met
        // and lies loose; the spider is not killed, and its body is not moved by it. A short
        // wave (0.3 rad either way) at each of four legs in turn, then a full one (0.8, the
        // game's tests' wave) at a fifth.
        let mut g = far_game();
        spider_at(&mut g, std::f32::consts::PI, HEAVY);
        let start = how(&g).0;
        let mut took = Vec::new();
        for (leg, part, half) in [
            (0, 1, 0.3),
            (5, 2, 0.3),
            (2, 1, 0.3),
            (7, 2, 0.3),
            (1, 2, 0.8),
        ] {
            let (waves, came, heard) = wave_at_leg(&mut g, leg, part, half, 6);
            let off = g.spiders[0].spider.segments[leg * 3 + part];
            let lies = pose(&g.world, off).map_or(0.0, |p| p.0.y);
            let (p, up, _) = how(&g);
            eprintln!(
                "SWORD ({half} rad either way) at leg {leg}'s {}: off after {waves:?} wave(s); \
                 came off then {came:?}, {heard} sever(s) heard; the part lies {lies:.2} m up; \
                 the spider {:.2} m from where it stood, {:.2} m up, its back's up {up:.2}, dead {}",
                ["coxa", "femur", "tibia"][part],
                (p - start).with_y(0.0).length(),
                p.y,
                g.spiders[0].dead.is_some()
            );
            assert_eq!(
                g.spiders[0].spider.cut[leg],
                Some(part),
                "leg {leg} not cut at its {part}"
            );
            assert_eq!(heard, came.len());
            took.push(waves.unwrap());
        }
        let s = &g.spiders[0];
        assert!(s.dead.is_none() && s.deaths == 0, "the sword killed it");
        assert!(g.events.iter().all(|e| e["k"] != "splat"));
        assert!(
            (how(&g).0 - start).with_y(0.0).length() < 0.5,
            "the sword moved it"
        );
        eprintln!(
            "SWORD: waves to take each off {took:?}; legs off {:?}; {} parts left for a car",
            s.spider.legs_off(),
            s.parts.len()
        );
    }

    #[test]
    fn a_spider_short_of_legs_hunts_on() {
        // D-57: its first left leg off at the hip it still walks up to you and bites; one off
        // each side at the front, too (its policy as trained, told the walk's own targets for
        // the joints it lost)
        for off in [vec![(0, 0)], vec![(0, 0), (4, 0)]] {
            let h = maimed_hunt(&off, STAND_IN);
            eprintln!(
                "MAIMED off {off:?}: gap each second {:.1?} m; bitten at {:?} s; righted {}; body \
                 {:.2} m up on average",
                h.gaps, h.bitten_at, h.righted, h.height
            );
            assert!(h.bitten_at.is_some(), "{off:?} off, it never bit");
        }
    }

    /// How a hunt went (`maimed_hunt`): the gap each second (m), when it bit (s), how often it
    /// was stood up again, its body's height over the ground (mean and least, m) and its
    /// back's up at the least, while it hunted.
    #[derive(Debug)]
    pub(crate) struct Hunt {
        pub(crate) gaps: Vec<f32>,
        pub(crate) bitten_at: Option<f32>,
        pub(crate) righted: u32,
        pub(crate) height: f32,
        pub(crate) lowest: f32,
        pub(crate) least_up: f32,
    }

    /// The town (seed 1987) with one player and a spider standing 20 m from them on a clear
    /// way, facing them, its legs `off` taken off (each leg and the joint it lets go at), told
    /// of them `how`; 300 ticks stepped before it was put down, as D-38's hunt. The game, and
    /// where the player stands.
    pub(crate) fn hunt_set(off: &[(usize, usize)], how: sp::StandIn) -> (Game, Vec3) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        drop(rx);
        g.join(tx);
        // (in the street where players started, D-140)
        g.to_the_street(0);
        let feet = g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .expect("the player stands");
        // a clear 20 m from them: flat, nothing standing or lying within 4 m of the way
        let clear = |g: &Game, to: Vec3| {
            (0..=40).all(|i| {
                let p = feet + (to - feet) * (i as f32 / 40.0);
                [-3.0f32, 0.0, 3.0].iter().all(|&dx| {
                    let side = (to - feet).cross(Vec3::Y).normalize() * dx;
                    g.floor_at(p.x + side.x, p.z + side.z, 3.0)
                        < g.ground_at(p.x + side.x, p.z + side.z) + 0.005
                }) && g.objs.iter().all(|o| {
                    !o.alive
                        || o.body
                            .and_then(|b| pose(&g.world, b))
                            .is_none_or(|(q, _)| (q - p).with_y(0.0).length() > 4.0)
                })
            })
        };
        let at = (0..32)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 32.0;
                feet.with_y(0.0) + Vec3::new(a.sin(), 0.0, a.cos()) * 20.0
            })
            .find(|to| clear(&g, *to))
            .expect("a clear way to the player");
        let to = feet - at;
        for _ in 0..300 {
            g.step();
        }
        g.spawn_spider(at, to.x.atan2(to.z)).expect("a spider");
        let i = g.spiders.len() - 1;
        g.spiders[i].stand_in = how;
        for &(leg, at) in off {
            assert!(g.sever_leg(i, leg, at, Vec3::ZERO, None));
        }
        (g, feet)
    }

    /// The hunt D-38 and D-51 measure (`the_spider_walks_up_to_you_and_bites`: the town, seed
    /// 1987, a player standing still 20 m from it on a clear way, 40 s at most), with the
    /// spider's legs `off` taken off (each leg and the joint it lets go at: 0 the hip) as it
    /// stands there first, and what its policy reads for them `how`.
    pub(crate) fn maimed_hunt(off: &[(usize, usize)], how: sp::StandIn) -> Hunt {
        let (mut g, feet) = hunt_set(off, how);
        let gap = |g: &Game| {
            let (p, _, _, _) = g.spiders[0].spider.torso_state(&g.world);
            (p - feet).with_y(0.0).length()
        };
        let mut gaps = vec![gap(&g)];
        let mut bitten_at = None;
        let (mut sum, mut n, mut lowest, mut least_up) = (0.0, 0, f32::MAX, 1.0f32);
        for t in 1..=60 * 40 {
            g.step();
            if t % 60 == 0 && bitten_at.is_none() {
                gaps.push(gap(&g));
            }
            let (p, r, _, _) = g.spiders[0].spider.torso_state(&g.world);
            if t > 60 {
                let h = p.y - g.floor_at(p.x, p.z, p.y + 1.0);
                sum += h;
                n += 1;
                lowest = lowest.min(h);
                least_up = least_up.min((r * Vec3::Y).y);
            }
            if bitten_at.is_none() && g.spiders[0].bitten > 0 {
                bitten_at = Some(t as f32 / 60.0);
                break;
            }
        }
        Hunt {
            gaps,
            bitten_at,
            righted: g.spiders[0].righted,
            height: sum / n.max(1) as f32,
            lowest,
            least_up,
        }
    }

    /// The hunt short of legs (`cargo test --release -p play maimed_hunt_table -- --ignored
    /// --nocapture`; `SPIDER_STAND_IN` zeros, walk or last, all three unless set;
    /// `SPIDER_OFF` sets of legs, `;` between sets, `,` between legs; `SPIDER_AT` the joint
    /// they come off at, 0 the hip unless set): whole, and with one to four legs off, on one
    /// side and on both.
    #[test]
    #[ignore]
    fn maimed_hunt_table() {
        let sets: Vec<Vec<usize>> = std::env::var("SPIDER_OFF")
            .map(|s| {
                s.split(';')
                    .map(|l| l.split(',').filter_map(|x| x.trim().parse().ok()).collect())
                    .collect()
            })
            .unwrap_or(vec![
                vec![],
                vec![0],
                vec![6],
                vec![0, 1],
                vec![0, 4],
                vec![0, 1, 2],
                vec![0, 1, 4],
                vec![0, 1, 2, 3],
                vec![0, 1, 4, 5],
                vec![0, 2, 5, 7],
            ]);
        let hows: Vec<sp::StandIn> = match std::env::var("SPIDER_STAND_IN").as_deref() {
            Ok("zeros") => vec![sp::StandIn::Zeros],
            Ok("walk") => vec![sp::StandIn::Walk],
            Ok("last") => vec![sp::StandIn::Last],
            _ => vec![sp::StandIn::Walk, sp::StandIn::Zeros, sp::StandIn::Last],
        };
        let at: usize = std::env::var("SPIDER_AT")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        for off in &sets {
            let off: Vec<(usize, usize)> = off.iter().map(|&l| (l, at)).collect();
            for &how in &hows {
                let h = maimed_hunt(&off, how);
                eprintln!(
                    "HUNT off {off:?} {how:?}: gap each second {:.1?} m; bitten at {:?} s; \
                     righted {}; body {:.2} m up on average, {:.2} at the least; its back's up \
                     at the least {:.2}",
                    h.gaps, h.bitten_at, h.righted, h.height, h.lowest, h.least_up
                );
            }
        }
    }

    #[test]
    fn a_maimed_spider_comes_back_whole() {
        // D-57: run down into its side at 60 km/h (what the car met of its legs off with it),
        // then two more legs cut from the corpse with the sword; 60 s on the new one stands on
        // all eight, the same bodies, every hinge holding, and walks when told
        let (mut g, c) = crash_in("sedan", 60.0, Into::Side(HEAVY));
        assert!(c.dead);
        let bodies: Vec<BodyId> = g.spiders[0].spider.segments.clone();
        let died = g.spiders[0].dead.unwrap();
        for (leg, part) in [(5, 1), (6, 2)] {
            let b = g.spiders[0].spider.segments[leg * 3 + part];
            assert!(
                g.blade_on_spider(b, Vec3::X, 1),
                "the corpse's leg {leg} not cut"
            );
        }
        let off = g.spiders[0].spider.legs_off();
        let parts_dead = g.spiders[0].parts.len();
        let again = died + (AGAIN_AFTER / DT).round() as u64;
        while g.tick < again + 2 {
            g.step();
        }
        let s = &g.spiders[0];
        assert!(s.dead.is_none(), "no new spider");
        assert!(
            s.spider.legs_off().is_empty(),
            "it came back short: {:?}",
            s.spider.legs_off()
        );
        assert_eq!(s.spider.segments, bodies, "not the same bodies");
        assert_eq!(s.parts.len(), 26);
        g.spiders[0].told = Some((Vec3::Z, 0.0));
        for _ in 0..120 {
            g.step();
        }
        let (stood, up, _) = how(&g);
        let ground = g.floor_at(stood.x, stood.z, stood.y + 1.0);
        let bend = g.spiders[0].spider.bend(&g.world);
        let (c0, r0, _, _) = g.spiders[0].spider.torso_state(&g.world);
        let feet: Vec<f32> = g.spiders[0]
            .spider
            .feet(&g.world)
            .iter()
            .enumerate()
            .map(|(k, f)| {
                (r0.inverse() * (*f - c0) - g.spiders[0].spider.build.rest_foot(k)).length()
            })
            .collect();
        let worst = feet.iter().copied().fold(0.0, f32::max);
        let ahead = (r0 * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
        g.spiders[0].told = Some((ahead, 0.5));
        for _ in 0..180 {
            g.step();
        }
        let walked = (how(&g).0 - stood).with_y(0.0).length();
        eprintln!(
            "WHOLE AGAIN: dead with legs off {off:?} ({parts_dead} parts a car could meet); 60 s \
             on a new one, 2 s later {:.2} m up, its back's up {up:.2}, bent {bend:.1} degrees \
             at most, each foot within {worst:.3} m of its rest place; told to walk, {walked:.1} \
             m in 3 s",
            stood.y - ground
        );
        assert!(stood.y - ground > 0.5 && up > 0.9 && bend < 10.0 && worst < 0.2);
        assert!(walked > 1.0, "the new one does not walk");
    }

    /// What `spider_hits` costs a tick (`cargo test --release -p play spider_hits_cost --
    /// --ignored --nocapture`): hunting with nothing near, a car parked against its legs, and a
    /// sedan into it at 60 km/h; and a step with it hunting and dead.
    #[test]
    #[ignore]
    fn spider_hits_cost() {
        let mut g = far_game();
        spider_at(&mut g, std::f32::consts::PI, HEAVY);
        cost_taken();
        for _ in 0..600 {
            g.step();
        }
        let far = cost_taken();
        let slot = g.vehs.iter().position(|v| v.model == "sedan").unwrap();
        let group = g.vehs[slot].group;
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle("sedan", file, group, AT - Vec3::Z * 3.9, 0.0, false, None)
            .unwrap();
        for _ in 0..60 {
            g.step();
        }
        cost_taken();
        for _ in 0..600 {
            g.step();
        }
        let parked = cost_taken();
        cost_taken();
        let (_, c) = crash_in("sedan", 60.0, Into::Spider(HEAVY));
        let hit = cost_taken();
        assert!(c.dead);
        eprintln!(
            "COST: spider_hits a tick, most and mean (µs): nothing near {:.1}, {:.1}; a car parked \
             against it {:.1}, {:.1}; a sedan into it at 60 km/h (its run from launch, 5 s) {:.1}, {:.1}",
            far.0, far.1, parked.0, parked.1, hit.0, hit.1
        );
    }

    /// The table (`cargo test --release -p play spider_crash_table -- --ignored --nocapture`;
    /// `SPIDER_K`, `SPIDER_CARS`, `SPIDER_KMH`, `SPIDER_POLE`, `SPIDER_SIDE` (into its side
    /// only), `SPIDER_BOTH` (square on, then into its side), `SPIDER_OFF` (its line that far
    /// to the side, m) to vary it): each car at 40, 60 and 80 km/h into the spider.
    #[test]
    #[ignore]
    fn spider_crash_table() {
        let k: f32 = std::env::var("SPIDER_K")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(HEAVY);
        let models: Vec<String> = std::env::var("SPIDER_CARS")
            .map(|s| s.split(',').map(String::from).collect())
            .unwrap_or(vec![
                "sedan".into(),
                "police".into(),
                "motorbike".into(),
                "jeep4".into(),
            ]);
        let speeds: Vec<f32> = std::env::var("SPIDER_KMH")
            .map(|s| s.split(',').filter_map(|x| x.parse().ok()).collect())
            .unwrap_or(vec![40.0, 60.0, 80.0]);
        let off: f32 = std::env::var("SPIDER_OFF")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0);
        let intos = if std::env::var("SPIDER_BOTH").is_ok() {
            vec![Into::Spider(k), Into::Side(k)]
        } else if std::env::var("SPIDER_SIDE").is_ok() {
            vec![Into::Side(k)]
        } else {
            vec![Into::Spider(k)]
        };
        for m in &models {
            let m: &'static str = Box::leak(m.clone().into_boxed_str());
            for &into in &intos {
                for &kmh in &speeds {
                    let c = crash_off(m, kmh, into, off).1;
                    eprintln!("CRASH {m} {kmh} into {into:?} off {off}: {c:?}");
                    eprintln!(
                        "ROW | {m} | {into:?} | {kmh} ({:.1}) | {} | {:?} | {:.0}% | {:.2} m | \
                         {:?} | torn {} | {:.1} km/h | {} | flung {:.0} |",
                        c.before,
                        if c.dead { "dead" } else { "lives" },
                        c.legs,
                        c.engine * 100.0,
                        c.crush,
                        c.lost,
                        c.torn,
                        c.after,
                        c.driver,
                        c.flung
                    );
                }
            }
            if std::env::var("SPIDER_POLE").is_ok() {
                for &kmh in &speeds {
                    let c = crash(m, kmh, Into::Pole);
                    eprintln!("CRASH {m} {kmh} into a pole: {c:?}");
                }
            }
        }
    }

    /// Square on at 60 km/h, the car's line across the spider (`cargo test --release -p play
    /// spider_reach_table -- --ignored --nocapture`; `SPIDER_CARS`, `SPIDER_KMH`): from 2.5 m
    /// to its left to 2.5 m to its right by quarter metres, whether the car met its body (and
    /// killed it), only its legs (which), or nothing.
    #[test]
    #[ignore]
    fn spider_reach_table() {
        let models: Vec<String> = std::env::var("SPIDER_CARS")
            .map(|s| s.split(',').map(String::from).collect())
            .unwrap_or(vec!["sedan".into()]);
        let kmh: f32 = std::env::var("SPIDER_KMH")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(60.0);
        for m in &models {
            let m: &'static str = Box::leak(m.clone().into_boxed_str());
            let (mut body, mut legs, mut none) = (0, 0, 0);
            for i in -10..=10 {
                let off = i as f32 * 0.25;
                let c = crash_off(m, kmh, Into::Spider(HEAVY), off).1;
                if c.dead {
                    body += 1;
                } else if !c.legs.is_empty() {
                    legs += 1;
                } else {
                    none += 1;
                }
                eprintln!(
                    "REACH {m} {kmh} off {off:+.2} m: dead {}, legs {:?}, at the hit {:.1} km/h, \
                     1 s on {:.1}, engine {:.0}%, flung {:.0} km/h",
                    c.dead,
                    c.legs,
                    c.before,
                    c.after,
                    c.engine * 100.0,
                    c.flung
                );
            }
            eprintln!(
                "REACH {m} at {kmh} square on, 21 lines 2.5 m either side: its body met (dead) \
                 {body}, only legs {legs}, nothing {none}"
            );
        }
    }
}
