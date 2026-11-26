//! The spider's climb onto a wall, learned (D-187's addition; the owner, 2026-11-15: "i can imagine
//! spider going from floor to wall would be tricky, i guess learning could work, or scripted
//! programming"; 2026-11-16: "go ahead and train at any time").
//!
//! The town's spider (`Build::town`) on a floor, a wall 2 to 6 m tall a few metres ahead
//! (`LAB_CLIMB_HEIGHTS`, `LAB_CLIMB_AHEAD`), in half the episodes a deck over the far side (the
//! wall the face of a block whose top it can climb out onto; `LAB_CLIMB_DECK`), else a wall half a
//! metre thick. Its feet stick (`spider_climb::stick_feet`) and the hand-written climb drives it,
//! as the game's would: the climbing walk at the wall (`climbing_angles`, D-182), at its foot the
//! scripted mount on the poise (`mount_begin`, `mount_tick`, D-187: front feet up on the face, its
//! body pitched up, the other feet following), once on the climbing walk again, up the face and
//! over its top. That is the reference (`LAB_CLIMB_MOUNT` of the episodes have the mount; the rest
//! rear up by the climbing walk alone, D-182's way). A policy corrects it: every hinge's angle the
//! reference sets plus `share` of the decision times the hinge's half travel (`Build::half`), as
//! `spider::drive` corrects a squeeze, held for the decision's ticks. Nothing is put anywhere: the
//! legs' motors and the forces at its stuck feet move it.
//!
//! Paid each decision for the cephalothorax's climb up the face (its height gained, and a little for
//! the height held) and its back's up toward the face's way out once it is up off the floor (toward
//! the sky over a deck), each as far as the wall holds it (its feet stuck to the face or the deck's
//! top, four all of it: rearing propped on the floor earns little), for being up on a deck, for
//! nearness to the reference's angles, and charged for effort and jerk. An episode ends when its body lies on the
//! floor (on its back, or its middle under 0.2 m), or after `EPISODE_SECS`.
//!
//! The observation is the walk's (`spider::observation`, the command the way it climbs, and
//! `Gait::extend`) and `CLIMB_OBS` more, worked out by `climb_observation` the same way the game can
//! (`spider_climb`'s state, a ray ahead): each foot stuck or not and the way out of what it holds in
//! the body's frame, the face last seen ahead and how far, the reference's phase and how long in it.

use glam::{Quat, Vec3};
use oxijolt::{BodyId, BodySettings, PhysicsWorld, QueryFilter, RVec3, Shape};

use crate::env::Step;
use crate::policy::{Mode, Policy};
use crate::spider::{self as sp, Build, Spider};
use crate::spider_climb::{self as sc, Climb, Crest, Mount, Mounted, Poise, StickKnobs};
use crate::spider_gait::Gait;
use crate::world::{DT, env_world, floor};

/// The extra numbers a climbing policy reads (`climb_observation`).
pub const CLIMB_OBS: usize = 8 + 8 + 4 + 6;
pub const OBS_LEN: usize = sp::TRACK_OBS_LEN + CLIMB_OBS;
/// An episode's length (s).
pub const EPISODE_SECS: f32 = 20.0;
/// Told at the wall at this share of its top speed (as `spiders3_floor_to_wall` tells it), up it at
/// this.
const AT_SPEED: f32 = 0.4;
const UP_SPEED: f32 = 0.5;
/// A leg pressing on something standing pulls its legs in (`spider.rs`'s squeeze, D-182): looked at
/// every `PRESS_EVERY` ticks, a face no flatter than `PRESS_STEEP`, `PRESS_OVER` m over the floor,
/// for `PRESS_HOLD` s; after a poise the climbing walk takes its legs back over `UNPOISE` s; the
/// mount tried again `RETRY` s after it gave up.
const PRESS_EVERY: u64 = 6;
const PRESS_STEEP: f32 = 0.5;
const PRESS_OVER: f32 = 0.3;
const PRESS_HOLD: f32 = 2.0;
const UNPOISE: f32 = 0.5;
const RETRY: f32 = 1.0;
/// The pay: for each m/s its middle climbs (stuck), for the share of the wall's height held, for
/// its back's up toward the face's way out, on a deck, for nearness to the reference
/// (`exp(-POSE_K × mean squared error)`, radians), and a falling's charge.
const CLIMB_PAY: f32 = 1.0;
const HELD_PAY: f32 = 0.5;
const FACE_PAY: f32 = 0.3;
const DECK_PAY: f32 = 1.0;
const POSE_PAY: f32 = 0.3;
const POSE_K: f32 = 40.0;
const FALL: f32 = 1.0;
/// The second night's pay (D-187's second addition, `LAB_CLIMB_PAY=sustain`; the owner on the first
/// pick filmed in the town, 2026-11-17: "that video of the spider climbing looks like a failure to
/// me! it started strong, fell and crumbled on the ground"): the whole body's height held up the
/// face (the lower of its two parts' middles, `body_low`, from standing to the wall's top, as far
/// as its feet stuck to the face hold it) paid `SUSTAIN_PAY` a decision; `CRUMPLE` charged a
/// decision while that lower part is under `CRUMPLE_LOW` m (sagged onto the floor, propped and
/// rearing at the wall's foot); once it has had its whole body `OFF_FROM` m up, coming `OFF_DROP` m
/// below the most it held with no more than one foot on the face is falling off: `FALL_OFF`
/// charged and the episode over. Its episodes `SUSTAIN_SECS` long.
const SUSTAIN_PAY: f32 = 1.0;
const CRUMPLE: f32 = 0.5;
const CRUMPLE_LOW: f32 = 0.45;
const OFF_FROM: f32 = 1.2;
const OFF_DROP: f32 = 1.0;
const FALL_OFF: f32 = 5.0;
const SUSTAIN_SECS: f32 = 25.0;
/// The front pair's pay (`LAB_CLIMB_PAY=front`: the sustain pay and this; the owner, 2026-11-17:
/// "1.5 times the spider weight is too much per leg, 0.8 is better, it should be incentivized to
/// use two front legs to pull itself up"): each front foot stuck to the face over its
/// cephalothorax's middle paid `FRONT_HIGH` a decision, and `FRONT_PULL` times the whole body's
/// climb (m/s) while it is; a front foot taking a new hold on the face higher than its last paid
/// `REPLANT` a metre of the height gained (at most a metre).
const FRONT_HIGH: f32 = 0.15;
const FRONT_PULL: f32 = 1.0;
const REPLANT: f32 = 1.0;
/// The honest measure (D-187's second addition): the whole body up is its lower part's middle at
/// least `HIGH_UP` m over the floor; down at the end, under `DOWN_AT` m.
pub const HIGH_UP: f32 = 1.5;
pub const DOWN_AT: f32 = 1.0;

/// The mount's lie handed to the climbing walk early (D-187's second addition, `LAB_CLIMB_LIE_UP=S`):
/// once it has been on the face (`WallEnv::on_face`) `S` s running while the mount lies it on, it
/// is on, as if the mount had said so. Without it the mount waits for five feet on the face and its
/// back within 0.85 of the face's way out, and measured in the game and the lab the spider held
/// its whole body about 1.3 m up for 7 to 10 s in that phase, then the mount gave up at
/// `spider_climb::WALL_MOST` s and let it drop to the floor. None: as the first night trained.
pub fn lie_up() -> Option<f32> {
    static S: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("LAB_CLIMB_LIE_UP")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|s| *s > 0.0)
    })
}

/// Over the top (D-187's fourth addition, `LAB_CLIMB_CREST=1`): once up a face whose top is a
/// deck, the hand-written climb goes over its edge onto it (`spider_climb::crest_begin`), looked
/// for every `CREST_EVERY` ticks and tried again `CREST_RETRY` s after it gave up. Off: as the
/// first three nights trained, the climbing walk alone at the top.
pub fn crest_on() -> bool {
    static C: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *C.get_or_init(|| std::env::var("LAB_CLIMB_CREST").is_ok_and(|v| v.trim() == "1"))
}
/// With `LAB_CLIMB_CREST_BARE=1` a policy's correction is not put on the crest (a measure's knob).
pub fn crest_bare() -> bool {
    std::env::var("LAB_CLIMB_CREST_BARE").is_ok_and(|v| v.trim() == "1")
}
pub const CREST_EVERY: u64 = 6;

/// Held at the top (D-187's fourth addition, `LAB_CLIMB_TOP_HOLD=1`): up a face to where it runs out
/// (`spider_climb::at_top`, looked at every `CREST_EVERY` ticks), it is told to stand there on the
/// face, not up into nothing. Off: told up all the way, as the first three nights trained.
pub fn top_hold() -> bool {
    static C: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *C.get_or_init(|| std::env::var("LAB_CLIMB_TOP_HOLD").is_ok_and(|v| v.trim() == "1"))
}
pub const CREST_RETRY: f32 = 2.0;

/// The fourth night's pay (`LAB_CLIMB_PAY=deck`): the sustain pay with feet stuck to the deck's
/// top counted as the face's, `OVER_PAY` a decision for how far its middle is in over the deck
/// (to `OVER_IN` m, its body up there), and `DECK_MORE` a decision more on the deck. Measured on
/// the third night's pick, lying on a deck paid about what hanging under its edge did.
const OVER_PAY: f32 = 1.0;
const OVER_IN: f32 = 1.5;
const DECK_MORE: f32 = 1.0;

/// A policy that also chooses which feet hold (D-187's second addition, `LAB_CLIMB_CHOOSE=1`; the
/// owner, 2026-11-17: "would it help if the spider feet were stickier? i really like the idea of
/// some voluntary attachment the spider can turn on and off at will per leg to pull itself up"):
/// `sp::LEGS` more outputs, one a foot, over `CHOOSE_ON` it holds (stuck wherever it touches
/// something), under minus that it lets go, between them as the hand-written climb says.
pub const CHOOSE_ON: f32 = 0.33;
pub fn choose() -> bool {
    std::env::var("LAB_CLIMB_CHOOSE").is_ok_and(|v| v.trim() == "1")
}

/// The climb's decision's width: the hinges' corrections, and with `choose` each foot's choice.
pub fn act_len() -> usize {
    sp::ACT_LEN + if choose() { sp::LEGS } else { 0 }
}

/// The sticky feet's numbers for the climb (`LAB_CLIMB_STICK`, `LAB_CLIMB_SHEAR`: shares of its
/// weight a stuck foot is pulled into its surface by and held against sliding with; D-182's 0.8 and
/// 0.6 unless given). Physical either way: the pull and the hold are forces at the foot, and the
/// same pulled back on what it holds where that moves.
pub fn stick_knobs() -> StickKnobs {
    let get = |k: &str, d: f32| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .unwrap_or(d)
    };
    StickKnobs {
        stick: get("LAB_CLIMB_STICK", sc::STICK),
        shear: get("LAB_CLIMB_SHEAR", sc::SHEAR),
        grip: get("LAB_CLIMB_GRIP", sc::GRIP),
        ..StickKnobs::default()
    }
}

/// The lower of the spider's two parts' middles (its cephalothorax's and its abdomen's), m over
/// y = 0: how high its whole body is. Rearing at a wall's foot lifts the front alone and counts
/// for little; lying on the face counts it all.
pub fn body_low(world: &PhysicsWorld, spider: &Spider) -> f32 {
    let y = |b: BodyId| world.body(b).map_or(0.0, |b| b.position().y as f32);
    y(spider.torso).min(y(spider.abdomen))
}

/// The most of `trace` (a height a second) held for `secs` whole seconds running.
pub fn held_for(trace: &[f32], secs: usize) -> f32 {
    if trace.len() < secs || secs == 0 {
        return 0.0;
    }
    trace
        .windows(secs)
        .map(|w| w.iter().copied().fold(f32::INFINITY, f32::min))
        .fold(0.0, f32::max)
}

/// What the hand-written climb is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// The climbing walk, at the wall.
    Walk,
    /// The mount's three steps (`spider_climb::MountPhase`).
    Plant,
    Mid,
    Lie,
    /// On: the climbing walk, up the face and over.
    Up,
    /// Over the top (`spider_climb::CrestPhase`, `crest_on`): read by a policy as the mount's three.
    Rise,
    Pitch,
    Over,
}

impl Phase {
    fn index(self) -> usize {
        match self {
            Phase::Walk => 0,
            Phase::Plant | Phase::Rise => 1,
            Phase::Mid | Phase::Pitch => 2,
            Phase::Lie | Phase::Over => 3,
            Phase::Up => 4,
        }
    }
}

/// The climb's own numbers for a policy (`CLIMB_OBS` of them): each foot stuck (1) or not, the way
/// out of what each stuck foot holds in the body's frame (its up, 0 for one not stuck), the face
/// (its way out in the body's frame, how far its middle is from it, 0 to 5 m; zeros and 5 with
/// none), the reference's phase (one of five) and the seconds in it (a fifth, at most 1).
pub fn climb_observation(
    world: &PhysicsWorld,
    spider: &Spider,
    climb: &Climb,
    face: Option<(Vec3, Vec3)>,
    phase: Phase,
    secs: f32,
) -> Vec<f32> {
    let (pos, rot, _, _) = spider.torso_state(world);
    let inv = rot.inverse();
    let mut o = Vec::with_capacity(CLIMB_OBS);
    o.extend(climb.feet.iter().map(|f| f.map_or(0.0, |_| 1.0)));
    o.extend(climb.feet.iter().map(|f| f.map_or(0.0, |f| (inv * f.1).y)));
    match face {
        Some((at, n)) => {
            o.extend((inv * n).to_array());
            o.push((pos - at).dot(n).clamp(0.0, 5.0));
        }
        None => o.extend([0.0, 0.0, 0.0, 5.0]),
    }
    for k in 0..5 {
        o.push(if phase.index() == k { 1.0 } else { 0.0 });
    }
    o.push((secs / 5.0).clamp(0.0, 1.0));
    for x in o.iter_mut() {
        if !x.is_finite() {
            *x = 0.0;
        }
    }
    o
}

/// A draw of `LAB_<name>=LOW,HIGH` (or one number), else `d`.
fn range(name: &str, d: (f32, f32)) -> (f32, f32) {
    std::env::var(format!("LAB_{name}"))
        .ok()
        .and_then(|s| {
            let mut it = s.split(',').map(|v| v.trim().parse::<f32>());
            let lo = it.next()?.ok()?;
            let hi = it.next().and_then(|v| v.ok()).unwrap_or(lo);
            Some((lo.min(hi), lo.max(hi)))
        })
        .unwrap_or(d)
}

fn share_of(name: &str, d: f32) -> f32 {
    std::env::var(format!("LAB_{name}"))
        .ok()
        .and_then(|s| s.trim().parse::<f32>().ok())
        .unwrap_or(d)
        .clamp(0.0, 1.0)
}

fn unit(rng: &mut u64) -> f32 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    (*rng >> 40) as f32 / (1u64 << 24) as f32
}

/// One episode's wall: its height, how far its face is ahead of the spider's middle (along +z),
/// whether a deck lies over its far side, whether the reference mounts it, the spider's turn off
/// square (rad).
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub high: f32,
    pub ahead: f32,
    pub deck: bool,
    pub mount: bool,
    pub turn: f32,
}

impl Wall {
    /// A wall drawn from `rng` under the knobs.
    fn draw(rng: &mut u64) -> Wall {
        let (hl, hh) = range("CLIMB_HEIGHTS", (2.0, 6.0));
        let (al, ah) = range("CLIMB_AHEAD", (2.4, 3.6));
        let high = hl + (hh - hl) * unit(rng);
        let ahead = al + (ah - al) * unit(rng);
        let deck = unit(rng) < share_of("CLIMB_DECK", 0.5);
        let mount = unit(rng) < share_of("CLIMB_MOUNT", 1.0);
        let turn = (unit(rng) - 0.5) * 0.6;
        Wall {
            high,
            ahead,
            deck,
            mount,
            turn,
        }
    }
}

/// The spider's climb environment (above).
pub struct WallEnv {
    world: PhysicsWorld,
    spider: Spider,
    ground: BodyId,
    wall: Wall,
    repeat: u32,
    rng: u64,
    decisions: u32,
    last: Vec<f32>,
    mode: Mode,
    share: f32,
    gait: Gait,
    climb: Climb,
    probe: Shape,
    legs: [Shape; 3],
    poise: Option<Poise>,
    mount: Option<Mount>,
    crest: Option<Crest>,
    crest_retry: u64,
    crest_on: bool,
    deck_pay: bool,
    crest_pay: bool,
    /// At the top, told to stand (`top_hold`).
    at_top: bool,
    unpoise: Option<([f32; sp::JOINTS], f32)>,
    phase: Phase,
    since: u64,
    retry: u64,
    tick: u64,
    pressed: u64,
    face: Option<(Vec3, Vec3)>,
    /// Settling on its feet before the episode (told to stand), the tick the episode began, and the
    /// reference's angles this tick before the correction.
    settling: bool,
    t0: u64,
    ref_q: [f32; sp::JOINTS],
    /// Its middle's height when last paid, the most it has been, and what the episode came to.
    height: f32,
    pub most: f32,
    pub on_at: Option<f32>,
    pub deck_at: Option<f32>,
    pub up_at: Option<f32>,
    pub fell: bool,
    /// The honest measure: its whole body's height (`body_low`) each second, the seconds it was
    /// `HIGH_UP` m or more, the most of it so far; the second night's pay (`sustain`), and whether
    /// it fell off the face (that pay's end).
    pub trace: Vec<f32>,
    pub high_secs: f32,
    low_most: f32,
    sustain: bool,
    front: bool,
    /// The whole body's height when last paid, and each front foot's hold on the face (its
    /// height) now and the last it had.
    low_was: f32,
    front_now: [Option<f32>; 2],
    front_last: [Option<f32>; 2],
    pub fell_off: bool,
    /// Ticks running it has been on the face while the mount lies it on (`lie_up`).
    lie_on: u64,
    /// Whether its decisions choose which feet hold (`choose`), and its sticky feet's numbers.
    pub choosing: bool,
    knobs: StickKnobs,
    /// The angles last set (held to the hinges' travel), for a trace of the legs giving way.
    set_q: [f32; sp::JOINTS],
}

impl WallEnv {
    /// The climb on the town's spider (`LAB_SPIDER_BODY` names another build), its decisions read
    /// as `mode` says (`Track`: corrections of `share` on the hand-written climb; anything else: the
    /// reference alone, the decision ignored).
    pub fn with(seed: u64, repeat: u32, mode: Mode, share: f32) -> Self {
        let build = std::env::var("LAB_SPIDER_BODY")
            .ok()
            .and_then(|n| Build::from_name(n.trim()))
            .filter(|b| b.name != "spider")
            .unwrap_or_else(Build::town);
        let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let wall = Wall::draw(&mut rng);
        let (world, spider, ground) = Self::build(&wall, &build).expect("a climb's world");
        let capsule = |(len, radius, _): (f32, f32, f32)| {
            Shape::new_capsule(len / 2.0, radius).expect("a leg's shape")
        };
        let mut e = Self {
            world,
            spider,
            ground,
            wall,
            repeat: repeat.max(1),
            rng,
            decisions: 0,
            last: vec![0.0; sp::ACT_LEN],
            mode,
            share: share.clamp(0.0, 1.0),
            gait: Gait::new(&build),
            climb: Climb::default(),
            probe: sc::foot_probe(&build).expect("a foot's probe"),
            legs: [
                capsule(build.coxa),
                capsule(build.femur),
                capsule(build.tibia),
            ],
            poise: None,
            mount: None,
            crest: None,
            crest_retry: 0,
            crest_on: crest_on(),
            at_top: false,
            deck_pay: std::env::var("LAB_CLIMB_PAY")
                .is_ok_and(|v| v.trim() == "deck" || v.trim() == "crest"),
            crest_pay: std::env::var("LAB_CLIMB_PAY").is_ok_and(|v| v.trim() == "crest"),
            unpoise: None,
            phase: Phase::Walk,
            since: 0,
            retry: 0,
            tick: 0,
            pressed: 0,
            face: None,
            settling: true,
            t0: 0,
            ref_q: [0.0; sp::JOINTS],
            height: 0.0,
            most: 0.0,
            on_at: None,
            deck_at: None,
            up_at: None,
            fell: false,
            trace: Vec::new(),
            high_secs: 0.0,
            low_most: 0.0,
            sustain: std::env::var("LAB_CLIMB_PAY")
                .is_ok_and(|v| matches!(v.trim(), "sustain" | "front" | "deck" | "crest")),
            front: std::env::var("LAB_CLIMB_PAY").is_ok_and(|v| v.trim() == "front"),
            low_was: 0.0,
            front_now: [None; 2],
            front_last: [None; 2],
            fell_off: false,
            lie_on: 0,
            choosing: choose(),
            knobs: stick_knobs(),
            set_q: [0.0; sp::JOINTS],
        };
        e.start();
        e
    }

    /// Its world for `wall`: the floor, the wall (and its deck) and the spider at the origin facing
    /// the wall, turned `wall.turn` off square.
    fn build(
        wall: &Wall,
        build: &Build,
    ) -> Result<(PhysicsWorld, Spider, BodyId), Box<dyn std::error::Error>> {
        let mut world = env_world()?;
        let ground = floor(&mut world)?;
        let deep = if wall.deck { 8.0 } else { 0.5 };
        world.create_body(
            &Shape::new_box(oxijolt::Vec3::new(7.0, wall.high / 2.0, deep / 2.0))?,
            &BodySettings::new_static()
                .position(RVec3::new(0.0, wall.high / 2.0, wall.ahead + deep / 2.0))
                .friction(0.9),
        )?;
        let spider = Spider::spawn(&mut world, Vec3::ZERO, wall.turn, 1, build)?;
        Ok((world, spider, ground))
    }

    /// A fresh episode's state (its world made already).
    fn start(&mut self) {
        let build = self.spider.build;
        self.decisions = 0;
        self.last = vec![0.0; sp::ACT_LEN];
        self.gait = Gait::new(&build);
        self.climb = Climb {
            sticky: true,
            ..Climb::default()
        };
        self.poise = None;
        self.mount = None;
        self.crest = None;
        self.crest_retry = 0;
        self.at_top = false;
        self.unpoise = None;
        self.phase = Phase::Walk;
        self.since = 0;
        self.retry = 0;
        self.tick = 0;
        self.pressed = 0;
        self.face = None;
        self.most = 0.0;
        self.on_at = None;
        self.deck_at = None;
        self.up_at = None;
        self.fell = false;
        self.trace.clear();
        self.high_secs = 0.0;
        self.low_most = 0.0;
        self.fell_off = false;
        self.lie_on = 0;
        self.front_now = [None; 2];
        self.front_last = [None; 2];
        // (it settles a moment on its feet first, told to stand)
        self.settling = true;
        for _ in 0..30 {
            self.reference_tick(&[0.0; sp::ACT_LEN], 0.0);
        }
        self.settling = false;
        // (a warm start, `LAB_CLIMB_WARM`: a climbing policy takes it up the face to where the move
        // over the top begins, and the episode starts there)
        if let Some(w) = warm_policy()
            && self.wall.deck
            && unit(&mut self.rng) < warm_share()
        {
            let limit = self.tick + (WARM_MOST / DT) as u64;
            while self.tick < limit
                && !matches!(self.phase, Phase::Rise | Phase::Pitch | Phase::Over)
                && !(self.phase == Phase::Up && sc::at_top(&self.world, &self.spider, Vec3::NEG_Z))
            {
                let obs = self.observe();
                let act = w.act(&obs);
                for _ in 0..w.repeat.max(1) {
                    self.reference_tick(&act, w.share);
                }
                self.last = act[..act.len().min(sp::ACT_LEN)].to_vec();
            }
            self.trace.clear();
            self.high_secs = 0.0;
            self.low_most = 0.0;
        }
        self.t0 = self.tick;
        self.since = self.tick;
        let (pos, _, _, _) = self.spider.torso_state(&self.world);
        self.height = pos.y;
        self.low_was = body_low(&self.world, &self.spider);
    }

    pub fn reset(&mut self, seed: u64) -> Vec<f32> {
        let build = self.spider.build;
        let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let wall = Wall::draw(&mut rng);
        let (world, spider, ground) = Self::build(&wall, &build).expect("a climb's world");
        self.world = world;
        self.spider = spider;
        self.ground = ground;
        self.wall = wall;
        self.rng = rng;
        self.start();
        self.observe()
    }

    pub fn world(&self) -> &PhysicsWorld {
        &self.world
    }

    pub fn spider(&self) -> &Spider {
        &self.spider
    }

    pub fn wall(&self) -> Wall {
        self.wall
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn climb(&self) -> &Climb {
        &self.climb
    }

    /// The way it is told: at the wall (+z) walking, up it once on (and over: up and on).
    fn told(&self) -> (Vec3, f32) {
        match self.phase {
            _ if self.settling => (Vec3::Z, 0.0),
            Phase::Up if self.at_top => ((Vec3::Y + Vec3::Z).normalize(), 0.0),
            Phase::Up | Phase::Rise | Phase::Pitch | Phase::Over => {
                ((Vec3::Y + Vec3::Z).normalize(), UP_SPEED)
            }
            _ => (Vec3::Z, AT_SPEED),
        }
    }

    pub fn observe(&self) -> Vec<f32> {
        let (dir, speed) = self.told();
        let mut o = sp::observation(&self.world, &self.spider, dir, speed, &self.last, 0.0);
        self.gait.extend(&mut o);
        o.extend(climb_observation(
            &self.world,
            &self.spider,
            &self.climb,
            self.face,
            self.phase,
            (self.tick - self.since) as f32 * DT,
        ));
        o
    }

    /// Whether a leg presses on something standing (`spider.rs`'s squeeze): any leg part within
    /// 3 cm of a face no flatter than `PRESS_STEEP`, `PRESS_OVER` m over the floor, not the floor
    /// and not a face its stuck feet stand on.
    fn pressed_now(&self) -> bool {
        let mine = sc::mine(&self.spider);
        let filter = QueryFilter::new().exclude_bodies(&mine);
        let below = self.climb.on().then_some(self.climb.below);
        for (j, &b) in self.spider.segments.iter().enumerate() {
            if !self.spider.has_joint(j) {
                continue;
            }
            let Ok(body) = self.world.body(b) else {
                continue;
            };
            let (p, q) = (Vec3::from(body.position()), Quat::from(body.rotation()));
            let query =
                oxijolt::CollideShape::new(&self.legs[j % 3], RVec3::new(p.x, p.y, p.z), q.into())
                    .max_separation_distance(0.03);
            let Ok(hits) = self.world.collide_shape(&query, &filter) else {
                continue;
            };
            if hits.iter().any(|h| {
                let n = Vec3::from(h.normal);
                h.body != self.ground
                    && n.y.abs() < PRESS_STEEP
                    && (h.point_on_body.y as f32) > PRESS_OVER
                    && below.is_none_or(|b| n.dot(b) < 0.7)
            }) {
                return true;
            }
        }
        false
    }

    /// The poise over: the climbing walk takes the legs back from its angles over `UNPOISE` s.
    fn unpoised(&mut self) {
        if let Some(p) = self.poise.take() {
            self.unpoise = Some((p.q, 1.0));
        }
        self.mount = None;
        self.crest = None;
    }

    /// Whether it is going over the top (`crest_on`).
    pub fn cresting(&self) -> bool {
        self.crest.is_some()
    }

    /// One tick of the hand-written climb with the correction `act` (`share` of each hinge's half
    /// travel) on its angles, the world stepped and the walk's clock run.
    fn reference_tick(&mut self, act: &[f32], share: f32) {
        // (its legs pulled in on a wall, or pressing on one, as the game's are, D-182)
        if self.tick.is_multiple_of(PRESS_EVERY) && self.pressed_now() {
            self.pressed = self.tick.max(1);
        }
        let on_wall =
            self.climb.on() && self.climb.stuck > 0 && self.climb.below.y.abs() < sc::WALL_STEEP;
        let by_touch = self.pressed > 0 && self.tick < self.pressed + (PRESS_HOLD / DT) as u64;
        self.gait
            .squeeze(if on_wall || by_touch { 1.0 } else { 0.0 }, 0.0);
        // (each foot's own choice, where it makes one)
        self.climb.choose = (self.choosing && share > 0.0).then(|| {
            std::array::from_fn(|leg| {
                let a = act.get(sp::ACT_LEN + leg).copied().unwrap_or(0.0);
                if a > CHOOSE_ON {
                    Some(true)
                } else if a < -CHOOSE_ON {
                    Some(false)
                } else {
                    None
                }
            })
        });
        sc::stick_feet(
            &mut self.world,
            &self.spider,
            &self.gait,
            self.poise.as_ref(),
            false,
            &self.probe,
            &mut self.climb,
            &self.knobs,
        );
        let found = sc::face_ahead(&self.world, &self.spider, &self.climb, 4.0);
        if found.is_some() {
            self.face = found;
        }
        // the reference's phase
        if self.phase == Phase::Walk && self.wall.mount && !self.settling && self.tick >= self.retry
        {
            if let Some((at, n)) =
                sc::face_ahead(&self.world, &self.spider, &self.climb, sc::FOOT_FROM)
            {
                let (m, p) =
                    sc::mount_begin(&self.world, &self.spider, &self.climb, at, n, self.tick);
                self.climb.held = Some(true);
                self.mount = Some(m);
                self.poise = Some(p);
                self.phase = Phase::Plant;
                self.since = self.tick;
            }
        }
        if let (Some(m), Some(p)) = (self.mount.as_mut(), self.poise.as_mut()) {
            let was = m.phase;
            match sc::mount_tick(&self.world, &self.spider, &self.climb, m, p, self.tick) {
                Mounted::Going => {
                    if m.phase != was {
                        self.since = self.tick;
                    }
                    self.phase = match m.phase {
                        sc::MountPhase::Plant => Phase::Plant,
                        sc::MountPhase::Mid => Phase::Mid,
                        sc::MountPhase::Lie => Phase::Lie,
                    };
                }
                Mounted::On { .. } => {
                    let n = m.n;
                    self.climb.seen = Some((n, self.tick));
                    self.unpoised();
                    self.climb.held = Some(true);
                    self.phase = Phase::Up;
                    self.since = self.tick;
                }
                Mounted::GaveUp => {
                    self.unpoised();
                    self.climb.held = None;
                    self.phase = Phase::Walk;
                    self.since = self.tick;
                    self.retry = self.tick + (RETRY / DT) as u64;
                }
            }
        }
        // (on the face a while as the mount lies it on: on, `lie_up`)
        if let Some(need) = lie_up() {
            self.lie_on = if self.phase == Phase::Lie && self.on_face() {
                self.lie_on + 1
            } else {
                0
            };
            if let Some(m) = self.mount
                && self.lie_on as f32 * DT >= need
            {
                self.climb.seen = Some((m.n, self.tick));
                self.unpoised();
                self.climb.held = Some(true);
                self.phase = Phase::Up;
                self.since = self.tick;
                self.lie_on = 0;
            }
        }
        // (at the top: told to stand there, `top_hold`)
        if top_hold() && self.tick.is_multiple_of(CREST_EVERY) {
            self.at_top =
                self.phase == Phase::Up && sc::at_top(&self.world, &self.spider, Vec3::NEG_Z);
        }
        // (up the face, its top a deck within reach: over it, `crest_on`)
        if self.crest_on
            && self.phase == Phase::Up
            && self.poise.is_none()
            && self.tick >= self.crest_retry
            && self.tick.is_multiple_of(CREST_EVERY)
            && let Some((edge, top)) =
                sc::crest_ahead(&self.world, &self.spider, &self.climb, Vec3::NEG_Z)
        {
            let (c, p) = sc::crest_begin(
                &self.world,
                &self.spider,
                &self.climb,
                edge,
                Vec3::NEG_Z,
                top,
                self.tick,
            );
            self.climb.held = Some(true);
            self.crest = Some(c);
            self.poise = Some(p);
            self.phase = Phase::Rise;
            self.since = self.tick;
        }
        if let (Some(c), Some(p)) = (self.crest.as_mut(), self.poise.as_mut()) {
            let was = c.phase;
            match sc::crest_tick(&self.world, &self.spider, &self.climb, c, p, self.tick) {
                Mounted::Going => {
                    if c.phase != was {
                        self.since = self.tick;
                    }
                    self.phase = match c.phase {
                        sc::CrestPhase::Rise => Phase::Rise,
                        sc::CrestPhase::Hook | sc::CrestPhase::Pitch => Phase::Pitch,
                        sc::CrestPhase::Lie => Phase::Over,
                    };
                }
                Mounted::On { .. } => {
                    let top = c.top;
                    self.climb.seen = Some((top, self.tick));
                    self.unpoised();
                    self.climb.held = Some(true);
                    self.phase = Phase::Up;
                    self.since = self.tick;
                    self.crest_retry = u64::MAX;
                }
                Mounted::GaveUp => {
                    self.unpoised();
                    self.climb.held = Some(true);
                    self.phase = Phase::Up;
                    self.since = self.tick;
                    self.crest_retry = self.tick + (CREST_RETRY / DT) as u64;
                }
            }
        }
        // (not mounting: up by the climbing walk once its feet hold it on the face; fallen back onto
        // the floor from it, at the wall again)
        if self.phase == Phase::Walk && self.on_face() {
            self.phase = Phase::Up;
            self.since = self.tick;
        } else if self.phase == Phase::Up
            && self.holding() == 0
            && self.spider.torso_state(&self.world).0.y < self.spider.build.rest_height + 0.3
        {
            self.phase = Phase::Walk;
            self.since = self.tick;
            self.retry = self.tick + (RETRY / DT) as u64;
        }
        let mut q = match self.poise.as_mut() {
            Some(p) => sc::poise_tick(&self.world, &self.spider, p),
            None => {
                let (dir, speed) = self.told();
                let q = sc::climbing_angles(
                    &self.world,
                    &self.spider,
                    &mut self.gait,
                    &mut self.climb,
                    dir,
                    speed,
                    None,
                    self.tick,
                    sc::CLIMB_PRESS,
                );
                let mut q = q;
                if let Some((from, k)) = self.unpoise {
                    for j in 0..sp::JOINTS {
                        q[j] += (from[j] - q[j]) * k;
                    }
                    let k = k - DT / UNPOISE;
                    self.unpoise = (k > 0.0).then_some((from, k));
                }
                q
            }
        };
        self.ref_q = q;
        // (going over the top the hand-written way alone, `LAB_CLIMB_CREST_BARE=1`)
        let share = if self.crest.is_some() && crest_bare() {
            0.0
        } else {
            share
        };
        let b = self.spider.build;
        for (j, a) in q.iter_mut().enumerate() {
            let d = act.get(j).copied().filter(|d| d.is_finite()).unwrap_or(0.0);
            *a += share * d.clamp(-1.0, 1.0) * b.half(j % 3);
        }
        self.spider.set_angles(&mut self.world, &q);
        for (j, a) in q.iter().enumerate() {
            let (lo, hi) = b.fold[j % 3];
            self.set_q[j] = a.clamp(lo.to_radians(), hi.to_radians());
        }
        let _ = self.world.step(DT);
        self.gait.advance(DT);
        self.tick += 1;
    }

    /// Whether it is on the face: its back within 0.7 of the face's way out and three feet or more
    /// stuck to it.
    pub fn on_face(&self) -> bool {
        let n = Vec3::NEG_Z;
        let (_, rot, _, _) = self.spider.torso_state(&self.world);
        (rot * Vec3::Y).dot(n) > 0.7 && self.climb.stuck_on(n) >= 3
    }

    /// How many of its feet the wall or the deck holds (stuck to the face, or to the deck's top over
    /// the floor).
    pub fn holding(&self) -> u32 {
        self.climb
            .feet
            .iter()
            .flatten()
            .filter(|f| f.1.dot(Vec3::NEG_Z) > 0.8 || (f.1.y > 0.8 && f.0.y > 0.5))
            .count() as u32
    }

    /// Whether it is up on the deck: its middle over the deck's top, its back up, three feet or more
    /// stuck to the top.
    pub fn on_deck(&self) -> bool {
        if !self.wall.deck {
            return false;
        }
        let (pos, rot, _, _) = self.spider.torso_state(&self.world);
        pos.z > self.wall.ahead + 0.3
            && pos.y > self.wall.high
            && (rot * Vec3::Y).y > 0.7
            && self.climb.stuck_on(Vec3::Y) >= 3
    }

    pub fn step(&mut self, act: &[f32]) -> Step {
        let act: Vec<f32> = act
            .iter()
            .map(|a| {
                if a.is_finite() {
                    a.clamp(-1.0, 1.0)
                } else {
                    0.0
                }
            })
            .collect();
        let share = if self.mode == Mode::Track {
            self.share
        } else {
            0.0
        };
        for _ in 0..self.repeat {
            self.reference_tick(&act, share);
        }
        self.decisions += 1;
        let secs = (self.tick - self.t0) as f32 * DT;
        let (pos, rot, _, _) = self.spider.torso_state(&self.world);
        let up = rot * Vec3::Y;
        let h = pos.y;
        let dt = self.repeat as f32 * DT;
        let stuck = self.climb.stuck;
        // (how far the wall or the deck holds it: its feet stuck there, not on the floor, four or more
        // all of it; propped up from the floor, rearing, earns little)
        let holding = (self.holding() as f32 / 4.0).min(1.0);
        let climbed = ((h - self.height) / dt).clamp(-1.0, 1.0) * holding;
        self.height = h;
        let rest = self.spider.build.rest_height;
        let top = self.wall.high + rest;
        let held = ((h - rest) / (top - rest)).clamp(0.0, 1.0) * holding;
        let over = self.wall.deck && pos.z > self.wall.ahead + 0.3 && h > self.wall.high;
        let facing = holding
            * if over {
                up.y
            } else if h > rest + 0.5 {
                up.dot(Vec3::NEG_Z)
            } else {
                0.0
            };
        let deck = if self.on_deck() { 1.0 } else { 0.0 };
        let q = self.spider.angles(&self.world);
        let r = self.ref_q;
        let err = (q
            .iter()
            .zip(r.iter())
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>()
            / sp::JOINTS as f32)
            .sqrt();
        let pose = (-POSE_K * err * err).exp();
        // (the whole body's height, for the honest measure and the second night's pay)
        let low = body_low(&self.world, &self.spider);
        if low >= HIGH_UP {
            self.high_secs += dt;
        }
        while (self.trace.len() as f32) < secs.floor() {
            self.trace.push(low);
        }
        self.low_most = self.low_most.max(low);
        let on_face_feet = self.climb.stuck_on(Vec3::NEG_Z)
            + if self.deck_pay {
                self.climb
                    .feet
                    .iter()
                    .flatten()
                    .filter(|f| f.1.y > 0.8 && f.0.y > 0.5)
                    .count() as u32
            } else {
                0
            };
        let fell_off = self.sustain
            && self.low_most >= OFF_FROM
            && low < self.low_most - OFF_DROP
            && on_face_feet <= 1;
        // (effort and jerk on the hinges' corrections: a foot's choice costs nothing)
        let hinges = &act[..act.len().min(sp::ACT_LEN)];
        let n = hinges.len().max(1) as f32;
        let effort = hinges.iter().map(|a| a * a).sum::<f32>() / n;
        let jerk = hinges
            .iter()
            .zip(&self.last)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>()
            / n;
        // (on its back or side on the floor, or its middle down on it: fallen)
        let fallen = !h.is_finite() || h < 0.2 || (up.y < 0.2 && stuck < 2 && h < 1.2);
        let mut reward = CLIMB_PAY * climbed
            + HELD_PAY * held
            + FACE_PAY * facing.max(0.0)
            + DECK_PAY * deck
            + POSE_PAY * pose
            + 0.1
            - 0.05 * effort
            - 0.05 * jerk;
        if fallen {
            reward -= FALL;
            self.fell = true;
        }
        if self.sustain {
            // (the second night's: the whole body held up the face, never sagged or fallen off)
            let face = (on_face_feet as f32 / 4.0).min(1.0);
            let up = ((low - rest) / (top - rest)).clamp(0.0, 1.0) * face;
            reward += SUSTAIN_PAY * up;
            if low < CRUMPLE_LOW {
                reward -= CRUMPLE;
            }
            if fell_off {
                reward -= FALL_OFF;
                self.fell_off = true;
            }
        }
        if self.crest_pay
            && self.wall.deck
            && pos.y > self.wall.high - TURN_NEAR
            && self.holding() >= 2
        {
            // (its back turned over toward the deck's top)
            reward += TURN_PAY * up.y.clamp(0.0, 1.0);
        }
        if self.deck_pay && over {
            // (in over the deck, its body up there, and on it)
            reward += OVER_PAY * ((pos.z - self.wall.ahead) / OVER_IN).clamp(0.0, 1.0);
            reward += DECK_MORE * deck;
        }
        if self.front {
            // (the front pair stuck high on the face pulling it up, and re-planted higher)
            let rise = ((low - self.low_was) / dt).clamp(0.0, 1.0);
            for (k, leg) in [0usize, 4].into_iter().enumerate() {
                let hold = self.climb.feet[leg]
                    .filter(|f| f.1.dot(Vec3::NEG_Z) > 0.8)
                    .map(|f| f.0.y);
                if let Some(h) = hold {
                    if h > pos.y {
                        reward += FRONT_HIGH + FRONT_PULL * rise;
                    }
                    if self.front_now[k].is_none() {
                        if let Some(was) = self.front_last[k] {
                            reward += REPLANT * (h - was).clamp(0.0, 1.0);
                        }
                        self.front_last[k] = Some(h);
                    }
                }
                self.front_now[k] = hold;
            }
        }
        self.low_was = low;
        // (what it came to, for a measure)
        self.most = self.most.max(h - rest);
        if self.on_at.is_none() && self.on_face() {
            self.on_at = Some(secs);
        }
        if self.up_at.is_none() && h - rest > 1.5 && stuck >= 3 {
            self.up_at = Some(secs);
        }
        if self.deck_at.is_none() && deck > 0.0 {
            self.deck_at = Some(secs);
        }
        self.last = act[..act.len().min(sp::ACT_LEN)].to_vec();
        let long = episode_secs().unwrap_or(if self.sustain {
            SUSTAIN_SECS
        } else {
            EPISODE_SECS
        });
        let done = fallen || fell_off || secs >= long;
        Step {
            obs: self.observe(),
            reward: if reward.is_finite() { reward } else { -1.0 },
            done,
        }
    }
}

/// How often a trace line is written while it goes over the top (decisions; `LAB_CLIMB_TRACE_EVERY`).
fn trace_every() -> u32 {
    std::env::var("LAB_CLIMB_TRACE_EVERY")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(30u32)
        .max(1)
}

/// An episode's length given (`LAB_CLIMB_SECS`, s; D-187's fourth addition: the climb takes about
/// 10 s to a wall's top and the move over it more than the 20 s measure leaves), else as the pay says.
pub fn episode_secs() -> Option<f32> {
    static S: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("LAB_CLIMB_SECS")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|s| *s > 0.0)
    })
}

/// A warm start (D-187's fourth addition, `LAB_CLIMB_WARM=FILE`): on a wall with a deck, the policy in
/// FILE drives the climb (its correction on the hand-written climb) from the floor to where the move
/// over the top begins, or to the top where there is none (`spider_climb::at_top`), `WARM_MOST` s at most, and the episode starts from there: training spends its
/// episodes at the edge. None: from the floor.
const WARM_MOST: f32 = 25.0;
/// The share of deck episodes started warm (`LAB_CLIMB_WARM_SHARE`, all unless given; D-187's sixth
/// addition: picks trained warm every time climbed the town's walls worse from the floor).
fn warm_share() -> f32 {
    static S: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("LAB_CLIMB_WARM_SHARE")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(1.0)
    })
}
fn warm_policy() -> Option<&'static Policy> {
    static P: std::sync::OnceLock<Option<Policy>> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let f = std::env::var("LAB_CLIMB_WARM").ok()?;
        Policy::load(std::path::Path::new(f.trim())).ok()
    })
    .as_ref()
}

/// The pay for turning over the top (`LAB_CLIMB_PAY=crest`: the deck pay and this): its back's way up
/// (toward the deck's top) times `TURN_PAY` a decision while its middle is within `TURN_NEAR` m under
/// the deck's top or over it and two feet or more hold on to the face or the top.
const TURN_PAY: f32 = 1.0;
const TURN_NEAR: f32 = 1.5;

/// What one episode of the climb came to (`measure`).
#[derive(Clone, Debug)]
pub struct Climbed {
    pub wall: Wall,
    pub on_at: Option<f32>,
    pub up_at: Option<f32>,
    pub deck_at: Option<f32>,
    pub most: f32,
    pub fell: bool,
    pub ret: f32,
    /// The honest measure: its whole body's height (`body_low`) each second, the seconds it was
    /// `HIGH_UP` m or more, whether it was under `DOWN_AT` m at the end, whether it fell off the
    /// face (the second night's pay only).
    pub trace: Vec<f32>,
    pub high_secs: f32,
    pub down: bool,
    pub fell_off: bool,
}

/// `n` episodes of the climb from seeds `seed..`, driven by `policy` (a correction on the reference)
/// or the reference alone; each its own world, `EPISODE_SECS` long or until it falls. With `trace`,
/// a line a second to stderr of what it is doing.
pub fn measure(policy: Option<&Policy>, seed: u64, n: usize, trace: bool) -> Vec<Climbed> {
    (0..n as u64)
        .map(|k| {
            let (mode, share, repeat) = match policy {
                Some(p) => (p.mode, p.share, p.repeat.max(1)),
                None => (Mode::Targets, 0.0, 2),
            };
            let mut e = WallEnv::with(seed + k, repeat, mode, share);
            // (a policy that chooses its feet is measured choosing them)
            e.choosing = policy.is_some_and(|p| p.act_len > sp::ACT_LEN);
            let mut obs = e.observe();
            let mut ret = 0.0;
            // (the falls traced: the last 1.5 s of each foot before its whole body first drops a
            // metre below the most it held, once that was 1.2 m or more; `LAB_CLIMB_TRACE_FEET=1`)
            let feet_trace = std::env::var("LAB_CLIMB_TRACE_FEET").is_ok_and(|v| v.trim() == "1");
            let mut ring: std::collections::VecDeque<String> = std::collections::VecDeque::new();
            let mut most_low = 0.0f32;
            let mut told_fall = false;
            loop {
                let act = match policy {
                    Some(p) => p.act(&obs),
                    None => vec![0.0; sp::ACT_LEN + if e.choosing { sp::LEGS } else { 0 }],
                };
                let s = e.step(&act);
                ret += s.reward;
                obs = s.obs;
                if feet_trace && !told_fall {
                    let low = body_low(&e.world, &e.spider);
                    let q = e.spider.angles(&e.world);
                    let legs: Vec<String> = (0..sp::LEGS)
                        .map(|l| {
                            let how = match e.poise.as_ref().map(|p| p.feet[l]) {
                                Some(sc::Foot::Held { .. }) => 'h',
                                Some(sc::Foot::Swing { .. }) => 'w',
                                Some(sc::Foot::Up { .. }) => 'u',
                                None if e.gait.planted(l) => 'P',
                                None => 'l',
                            };
                            let st = if e.climb.torn[l] {
                                "X".to_string()
                            } else if e.climb.feet[l].is_none() {
                                ".".to_string()
                            } else if e.climb.need[l] >= 1.0 {
                                "!".to_string()
                            } else {
                                format!("{}", (e.climb.need[l] * 10.0) as u32)
                            };
                            let give = (0..3)
                                .map(|k| (q[l * 3 + k] - e.set_q[l * 3 + k]).abs())
                                .fold(0.0f32, f32::max)
                                .to_degrees();
                            format!("{how}{st}{:02.0}", give.min(99.0))
                        })
                        .collect();
                    ring.push_back(format!(
                        "{:5.2} s {:?} whole body {:.2} m, stuck {}: {}",
                        (e.tick - e.t0) as f32 * DT,
                        e.phase,
                        low,
                        e.climb.stuck,
                        legs.join(" ")
                    ));
                    if ring.len() > 45 {
                        ring.pop_front();
                    }
                    most_low = most_low.max(low);
                    if most_low >= 1.2 && low < most_low - 1.0 {
                        told_fall = true;
                        eprintln!(
                            "  {k} FELL from {most_low:.2} m (each foot: how it is moved [P planted, l lifting, h held, w swung, u raised], its stick [. none, 0-9 tenths of its hold's cap, ! capped, X torn], its legs' joints off their aim, degrees):"
                        );
                        for line in &ring {
                            eprintln!("    {line}");
                        }
                    }
                }
                let every = if e.crest.is_some() { trace_every() } else { 30 };
                if trace && e.decisions % every == 0 {
                    let (pos, rot, _, _) = e.spider.torso_state(&e.world);
                    let up = rot * Vec3::Y;
                    eprintln!(
                        "  {k} {:4.1} s: {:?}, middle {:.2} m up {:.2} m from the face, its back's up ({:.2}, {:.2}, {:.2}), feet stuck {} ({} on the face, {} on top), pressed {}",
                        (e.tick - e.t0) as f32 * DT,
                        e.phase,
                        pos.y,
                        e.wall.ahead - pos.z,
                        up.x,
                        up.y,
                        up.z,
                        e.climb.stuck,
                        e.climb.stuck_on(Vec3::NEG_Z),
                        e.climb.stuck_on(Vec3::Y),
                        e.pressed > 0 && e.tick < e.pressed + (PRESS_HOLD / DT) as u64
                    );
                    if e.crest.is_some() {
                        let f = e.spider.feet(&e.world);
                        let q = e.spider.angles(&e.world);
                        eprintln!(
                            "      over the top {:?}: front feet over the wall's top ({:.2}, {:.2}) m, past the face ({:.2}, {:.2}) m, held {} {}; aim {:.2} rad off the body, {:.2} m; front legs' hinges ({:.2} {:.2} {:.2}) ({:.2} {:.2} {:.2}); feet {}",
                            e.crest.map(|c| (c.phase, c.hooked)),
                            f[0].y - e.wall.high,
                            f[4].y - e.wall.high,
                            f[0].z - e.wall.ahead,
                            f[4].z - e.wall.ahead,
                            e.poise.as_ref().is_some_and(|p| p.holds(0)),
                            e.poise.as_ref().is_some_and(|p| p.holds(4)),
                            e.poise.as_ref().map_or(0.0, |p| p.rot.angle_between(rot)),
                            e.poise.as_ref().map_or(0.0, |p| (p.at - pos).length()),
                            q[0], q[1], q[2], q[12], q[13], q[14],
                            (0..sp::LEGS)
                                .map(|l| {
                                    let st = match e.poise.as_ref().map(|p| p.feet[l]) {
                                        Some(sc::Foot::Held { .. }) => 'H',
                                        Some(sc::Foot::Swing { .. }) => 'S',
                                        Some(sc::Foot::Up { .. }) => 'U',
                                        None => '-',
                                    };
                                    let k = match e.climb.feet[l] {
                                        Some(f) if f.1.dot(Vec3::NEG_Z) > 0.8 => 'f',
                                        Some(f) if f.1.y > 0.8 => 't',
                                        Some(_) => 'o',
                                        None => '.',
                                    };
                                    format!("{st}{k}")
                                })
                                .collect::<Vec<_>>()
                                .join(" ")
                        );
                        if let (Some(c), Some(p)) = (e.crest.as_ref(), e.poise.as_ref()) {
                            eprintln!(
                                "      turned: the body {:.2} rad from lying on the face, its goal {:.2}, its aim {:.2}; the body {:.2} from the goal",
                                c.on_face.angle_between(rot),
                                c.on_face.angle_between(p.goal.1),
                                c.on_face.angle_between(p.rot),
                                rot.angle_between(p.goal.1)
                            );
                        }
                        if let Some(p) = e.poise.as_ref() {
                            let f = e.spider.feet(&e.world);
                            eprintln!(
                                "      feet from their holds (m): {}; held again where stuck {} times",
                                (0..sp::LEGS)
                                    .map(|l| match p.feet[l] {
                                        sc::Foot::Held { on, at } => format!(
                                            "{:.2}",
                                            (sc::point_of(&e.world, on, at) - f[l]).length()
                                        ),
                                        _ => "-".into(),
                                    })
                                    .collect::<Vec<_>>()
                                    .join(" "),
                                e.crest.map_or(0, |c| c.reheld)
                            );
                        }
                        if std::env::var("LAB_CLIMB_TRACE_ANGLES").is_ok() {
                            let want = e.poise.as_ref().map(|p| p.q).unwrap_or([0.0; sp::JOINTS]);
                            eprintln!(
                                "      hinges (swing lift knee, set / now): {}",
                                (0..sp::LEGS)
                                    .map(|l| format!(
                                        "{}: {:.2} {:.2} {:.2} / {:.2} {:.2} {:.2}",
                                        l,
                                        want[l * 3],
                                        want[l * 3 + 1],
                                        want[l * 3 + 2],
                                        q[l * 3],
                                        q[l * 3 + 1],
                                        q[l * 3 + 2]
                                    ))
                                    .collect::<Vec<_>>()
                                    .join(" | ")
                            );
                        }
                    }
                }
                if s.done {
                    break;
                }
            }
            Climbed {
                wall: e.wall,
                on_at: e.on_at,
                up_at: e.up_at,
                deck_at: e.deck_at,
                most: e.most,
                fell: e.fell,
                ret,
                down: body_low(&e.world, &e.spider) < DOWN_AT,
                trace: e.trace.clone(),
                high_secs: e.high_secs,
                fell_off: e.fell_off,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The climb's environment runs, observes what it says it does and pays something finite.
    #[test]
    fn the_climb_environment_runs() {
        let mut e = WallEnv::with(3, 2, Mode::Track, 0.25);
        let obs = e.observe();
        assert_eq!(obs.len(), OBS_LEN);
        let mut total = 0.0;
        for k in 0..60 {
            let act: Vec<f32> = (0..sp::ACT_LEN)
                .map(|j| ((k * 7 + j * 3) % 11) as f32 / 11.0 - 0.5)
                .collect();
            let s = e.step(&act);
            assert_eq!(s.obs.len(), OBS_LEN);
            assert!(s.reward.is_finite());
            total += s.reward;
            if s.done {
                break;
            }
        }
        assert!(total.is_finite());
    }
}
