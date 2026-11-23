//! The training environment: one learned body in a small headless world, stepped by a
//! trainer outside. `reset` gives the first observation; `step` takes the trainer's targets,
//! holds them for `repeat` ticks, and gives the next observation, the reward and whether the
//! episode is over. Deterministic by seed, like every world (rule 4).
//!
//! Tasks: *stand* is upright and tall through random shoves; *climb* is a step 0.30 m ahead,
//! the lab's 0.25 m one when measured and, in training, a height drawn per episode between
//! 0.05 and 0.25 m so the first steps are small ones. The climb's reward before the body is
//! up is progress — forward speed and the pelvis's rise — with little for merely staying up,
//! because a standing reward alone taught the first run to stand still at the foot of the
//! step; on the step it is the standing reward plus stillness. The hand-written controllers
//! are the baselines a policy has to beat (`stand::survive`, `climb::attempt`).

use glam::{Quat, Vec3};
use oxijolt::*;

use crate::control::{self, Target};
use crate::humanoid::{self as h, Body, State};
use crate::learn::{self, ACT_LEN};
use crate::motion::{self, Clip, Tracker};
use crate::policy::Mode;
use crate::step::{STEP_FRONT, STEP_HEIGHT};
use crate::world::{DT, block, env_world, floor};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Stand,
    Climb,
    /// Forward along the world's +Z on the flat at the walk clip's speed, no shoves.
    Walk,
    /// The steerable walk: a command (a direction and a speed, the task's wish) the
    /// policy sees and follows, redrawn every few seconds; the clip's phase runs at the
    /// commanded speed and its pose fades to the stand as the speed goes to zero.
    Steer,
    /// Getting up: the episode starts with the body toppled, motors off, lying however it
    /// fell; rising pays by the pelvis's height and the chest's uprightness, standing pays
    /// as standing does with a bonus the first time, and a fall after that ends it.
    GetUp,
    /// Getting along the floor toward the world's +Z with no capture to follow (the owner,
    /// 2026-10-29: "giving them goals and parameters ... and just see what it comes up
    /// with"): the episode starts toppled as the get-up's does, the reward is the body's
    /// speed toward +Z up to `crawl_speed` less what sideways speed, effort and jerk cost
    /// (and the head over `crawl_low`, when set), and nothing ends it early. How it goes is the policy's own; on a cut body
    /// (`Spec::cut`) it has only what is left.
    Crawl,
    /// D-185's bite: the steerable walk told toward a player (`bite::Scene`: standing, in an
    /// open jeep, on an e-bike, behind a sedan's broken window, lying down), the command's way
    /// theirs and its speed falling to nothing as it arrives; paid for its head on their body,
    /// the game's contact, and for each bite (the head on them through the game's hold).
    Bite,
}

/// A steering command: where to go and how fast, as a share of the clip's own speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Command {
    /// A unit vector on the ground plane, in the world.
    pub dir: Vec3,
    /// 0 (stand still) to 1 (the clip's speed).
    pub speed: f32,
}

impl Command {
    pub fn new(yaw: f32, speed: f32) -> Self {
        Self {
            dir: Vec3::new(yaw.sin(), 0.0, yaw.cos()),
            speed: speed.clamp(0.0, 1.0),
        }
    }

    pub fn yaw(&self) -> f32 {
        self.dir.x.atan2(self.dir.z)
    }
}

/// A steering command holds this long, in ticks, give or take `COMMAND_JITTER`.
const COMMAND_HOLD: u32 = 150;
const COMMAND_JITTER: u32 = 90;
/// What facing away from the command costs the steer task's facing term.
const FACING_SHARE: f32 = 0.25;

impl Task {
    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Task::Stand),
            1 => Some(Task::Climb),
            2 => Some(Task::Walk),
            3 => Some(Task::Steer),
            4 => Some(Task::GetUp),
            5 => Some(Task::Crawl),
            11 => Some(Task::Bite),
            _ => None,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "stand" => Some(Task::Stand),
            "climb" => Some(Task::Climb),
            "walk" => Some(Task::Walk),
            "steer" => Some(Task::Steer),
            "getup" => Some(Task::GetUp),
            "crawl" => Some(Task::Crawl),
            "bite" => Some(Task::Bite),
            _ => None,
        }
    }

    /// The reference motion a tracking policy corrects on this task.
    pub fn clip(self) -> Clip {
        match self {
            Task::Walk | Task::Steer | Task::Bite => motion::default_walk(),
            // A clip given to the process (an idle, a get-up) is the reference here too;
            // the stand otherwise. Before 2026-10-28 these tasks tracked the stand whatever
            // `LAB_CLIP` said: two idle standers trained one night were the same run twice.
            Task::Stand | Task::Climb | Task::GetUp | Task::Crawl => {
                motion::given_clip().unwrap_or(Clip::Stand)
            }
        }
    }
}

pub struct Step {
    pub obs: Vec<f32>,
    pub reward: f32,
    pub done: bool,
}

/// Ticks an episode runs at most: ten seconds.
pub const EPISODE_TICKS: u32 = 600;
/// Ticks under the hand-written standing controller before the policy takes over: the body
/// bounces after a spawn, and this is the body settling, not the task.
const SETTLE_TICKS: u32 = 30;
/// Standing: a shove every two seconds from the first, between these sizes, N·s.
const SHOVE_EVERY: u32 = 120;
const SHOVE_MIN: f32 = 20.0;
const SHOVE_MAX: f32 = 120.0;
/// A nudge at hand-over, so no two episodes start alike, N·s.
const NUDGE_MIN: f32 = 5.0;
const NUDGE_MAX: f32 = 20.0;
/// Getting up: the topple that starts an episode (an impulse at the chest, N·s, with the
/// motors off), the ticks it is given to come to rest, what counts as on their feet (the
/// pelvis's share of its standing height and the chest's uprightness), and the bonus for
/// getting there the first time.
const TOPPLE_MIN: f32 = 150.0;
const TOPPLE_MAX: f32 = 300.0;
const TOPPLE_TICKS: u32 = 150;
/// How far over the floor a laid-down body starts, metres: a short drop, not a throw.
const LIE_CLEARANCE: f32 = 0.03;
const STOOD_HEIGHT: f32 = 0.85;
const STOOD_UP: f32 = 0.9;
const STOOD: f32 = 20.0;
/// A get-up tracking a capture's rise: the pelvis term is `exp(-ROOT_K × off²)` in shares
/// of standing height times the same in the up vector's Y, so a fifth off in one is worth
/// 0.73 and half off 0.14.
const ROOT_K: f32 = 8.0;
/// A get-up on a floor clip runs the clip's length and this long after it, seconds, to be
/// seen standing.
const GETUP_AFTER: f32 = 4.0;
/// Training a get-up started mid-capture: an episode ends when the pelvis is this far
/// below the capture's (shares of standing height), so sitting while the capture rises
/// is a dead end rather than ten seconds of pose reward.
const GETUP_BEHIND: f32 = 0.4;
/// And when the pelvis's up is this much less upright than the capture's (its world Y).
const GETUP_TILTED: f32 = 0.6;
/// Over: the pelvis below this share of its standing height over the ground, or the chest
/// leaning past this.
const FALLEN_HEIGHT: f32 = 0.5;
const FALLEN_UP: f32 = 0.3;
/// What each tick of effort costs, on the sum of squared targets.
const EFFORT: f32 = 0.002;
/// The wiggle's price, standing (the owner, 2026-10-23: "we need to tackle that wiggle while
/// standing"): per tick, the mean squared change of the targets since the last decision, the
/// joints' mean speed, and the pelvis's speed. Sized so a twitching stander (targets moving
/// 0.7 per axis per decision, joints at 4.5 rad/s, pelvis at 0.55 m/s) loses about two thirds
/// of the standing reward and a calm one little. At half these (run stand-c) the joints went
/// from 4.7 to 1.55 rad/s with the ladder and the fresh episodes held.
const RATE: f32 = 0.6;
const SPEED: f32 = 0.1;
const DRIFT: f32 = 0.4;
/// What pushing a joint past its stop costs: per tick, per joint axis, the radians beyond the
/// limit (D-09: "it shouldn't be able to bend joints backwards"). A straight knee sits on its
/// limit by design, so being near one costs nothing.
const LIMIT: f32 = 2.0;
/// The climb's one-off bonus for standing on the step, and what a tick of merely being up
/// is worth before that.
const CLIMBED: f32 = 20.0;
const ALIVE: f32 = 0.05;
/// What a fall costs when it ends the episode: the climb's bonus mirrored. Without it, three
/// tracking standers held their pose and died at the first shove, because the only cost of
/// dying was the ticks not lived, and the pose term made every catch look worse than the fall.
const FALL: f32 = 20.0;
/// The lowest step training draws; the highest is the lab's `STEP_HEIGHT`.
const STEP_MIN: f32 = 0.05;
/// Tracking a clip (`Mode::Track`): the pose term is `exp(-POSE_K × mean squared radians
/// off the reference)`, so a mean error of 0.2 rad is worth 0.45 and 0.1 rad 0.82, and it
/// shares the tick with the task's own term `POSE_SHARE` to the rest. The walk pays for
/// forward speed as `exp(-VEL_K × (v - wanted)²)`, 0.37 at half a metre a second off, and
/// charges for sideways speed.
const POSE_K: f32 = 20.0;
/// Standing tracks more loosely: the first tracking stander, at 20, fell under the training
/// shoves and on its own (0 of 20, 2.7 s), the pose costing more than the catch was worth;
/// the walker at 20 stayed up 20 of 20.
const STAND_POSE_K: f32 = 8.0;
const POSE_SHARE: f32 = 0.5;
const VEL_K: f32 = 4.0;
const SIDEWAYS: f32 = 0.2;
/// The bite task (D-185): a bite's lump of pay (a tick's is at most about 1.9; the rest of its
/// terms are `bite::close_k`, `touch_pay` and `pose_share`).
const BITE_BONUS: f32 = 20.0;

/// How far the joints are past their limits, radians summed over every joint axis
/// (`humanoid::joint_kind`, the child against its parent, bind zero).
pub fn limit_press(state: &State) -> f32 {
    limit_press_of(state, None)
}

/// `limit_press` on `spec`'s live parts only: a cut part (`Spec::cut`) hangs on its stops
/// with next to no muscle, which no policy can help (on the legless city zombie its legs
/// cost 0.3 a tick against 0.01 on the whole one, 2026-10-29).
pub fn limit_press_of(state: &State, spec: Option<&h::Spec>) -> f32 {
    let mut sum = 0.0;
    for i in 1..h::PART_COUNT {
        if spec.is_some_and(|s| s.parts[i].cut) {
            continue;
        }
        let p = h::PARTS[i].parent.expect("a part with a parent") as usize;
        let bind = h::bind_rotation(p).inverse() * h::bind_rotation(i);
        let rel = state.rot[p].inverse() * state.rot[i] * bind.inverse();
        let v = rel.to_scaled_axis();
        let press = |x: f32, (lo, hi): (f32, f32)| (x - hi).max(0.0) + (lo - x).max(0.0);
        match h::joint_kind(i).expect("a jointed part") {
            h::JointKind::Hinge { axis, min, max } => {
                let local = (h::bind_rotation(p).inverse() * axis).normalize();
                sum += press(v.dot(local), (min, max));
            }
            h::JointKind::Free { bounds } => {
                sum += press(v.x, bounds[0]) + press(v.y, bounds[1]) + press(v.z, bounds[2]);
            }
        }
    }
    sum
}

/// xorshift64*: enough for a shove's direction or a step's height.
fn xorshift(rng: &mut u64) -> f32 {
    let mut x = *rng;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *rng = x;
    ((x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32) / (1u64 << 24) as f32
}

pub struct Env {
    pub world: PhysicsWorld,
    pub body: Body,
    pub task: Task,
    pub repeat: u32,
    /// How the trainer's numbers are read (`learn::act`); `Targets` unless `set_mode`.
    mode: Mode,
    /// The clip in `Mode::Track`.
    tracker: Option<Tracker>,
    /// A clip given outright (`set_clip`), kept across resets; else the task's own.
    clip: Option<Clip>,
    /// A correction share given outright (`set_share`), kept across resets.
    share: Option<f32>,
    /// The body's build (`humanoid::Spec`), `LAB_BODY` or the capsule man unless
    /// `set_body`; kept across resets.
    spec: std::sync::Arc<h::Spec>,
    ground: Vec<BodyId>,
    tick: u32,
    /// The seed this episode's world was built on.
    seed: u64,
    rng: u64,
    /// The climb done: both feet on the step, upright; in a walk with a kerb's slab across
    /// the way, both feet up on the slab, upright (counted only, paid nothing).
    climbed: bool,
    /// This walking episode's kerb, if it has one.
    kerb: Option<Kerb>,
    /// This walking episode's slope, if it has one (D-186's addition).
    slope: Option<Slope>,
    /// The targets of the last decision, for the rate penalty.
    last_action: Vec<f32>,
    /// This episode's step height (0 when standing).
    step_height: f32,
    /// How far ahead of the start the climb's step's near face is (m).
    step_front: f32,
    /// A height every episode uses, for measuring; `None` draws one per episode.
    fixed_step: Option<f32>,
    /// Episodes this env has run before the current one, for `shove_ramp`.
    episodes: u32,
    /// The steer task's command now, and the tick it is redrawn at (0: never, when given
    /// outright by `set_command`).
    command: Command,
    command_until: u32,
    /// The steer task's running errors: the sum of |speed along the command − wanted| and
    /// of the facing angle off the command (ticks with a speed), and the ticks counted.
    steer_speed_err: f32,
    steer_turn_err: f32,
    steer_ticks: u32,
    steer_turn_ticks: u32,
    /// Getting up: whether the body has reached its feet this episode, and the tick it did.
    got_up: bool,
    got_up_at: u32,
    /// Ticks an episode may run: `EPISODE_TICKS`, or a floor get-up's clip and then some.
    episode_ticks: u32,
    /// Where in a once-through clip the tracker starts: 0, or a floor get-up's drawn start.
    start_phase: f32,
    /// The pelvis's Z when the policy took over: where the crawl's distance counts from.
    start_z: f32,
    /// The crawl's way, world +Z unless `LAB_CRAWL_AIM` draws one per episode, and where the
    /// pelvis was when the policy took over.
    aim: Vec3,
    start: Vec3,
    /// A get-up from across an edge (`edge_share`): its step's height and the height the body
    /// stood at before it fell (0 before the face, the step's on it).
    edge: Option<(f32, f32)>,
    /// The bite task's target (D-185), and whether the last tick bit.
    bite: Option<crate::bite::Scene>,
}

/// What the rate penalty is multiplied by (`LAB_RATE`, 1 when unset): a heavier, slower
/// body (the owner on the cyborg, 2026-10-27: "zero flailing, just perfect swivels") is
/// trained with its targets' changes costing more, so the policy moves the joints
/// deliberately or not at all. Written into no policy: it shapes the training only.
pub fn rate_weight() -> f32 {
    static W: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *W.get_or_init(|| {
        std::env::var("LAB_RATE")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(1.0)
    })
}

/// The crawl's way drawn any way round each episode (`LAB_CRAWL_AIM=1`), its wish that way and
/// its speed paid along it, instead of world +Z (D-199's addition: a top half must turn toward a
/// target behind its head or beside it). Written into no policy.
pub fn crawl_aim() -> bool {
    static S: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *S.get_or_init(|| std::env::var("LAB_CRAWL_AIM").is_ok_and(|s| s.trim() == "1"))
}

/// What the crawl pays a tick for its trunk's line (pelvis to head, across the ground) pointing
/// along its way (`LAB_CRAWL_TOWARD`, none when unset): turning toward it first. Written into no
/// policy.
pub fn crawl_toward() -> f32 {
    static S: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *S.get_or_init(|| crawl_knob("LAB_CRAWL_TOWARD").unwrap_or(0.0))
}

/// Several bodies to train one skill on (`LAB_BODIES`, GMBD paths, comma-separated): each
/// episode builds one of them, drawn by its seed (D-199's addition: top halves cut at many
/// heights and slants, for a crawl that drives any of them). Unset, the one body as before.
fn lab_bodies() -> Option<&'static Vec<std::sync::Arc<h::Spec>>> {
    static S: std::sync::OnceLock<Option<Vec<std::sync::Arc<h::Spec>>>> =
        std::sync::OnceLock::new();
    S.get_or_init(|| {
        let v = std::env::var("LAB_BODIES").ok()?;
        let list: Vec<_> = v
            .split(',')
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(|n| h::Spec::from_name(n).unwrap_or_else(|e| panic!("LAB_BODIES: {e}")))
            .collect();
        (!list.is_empty()).then_some(list)
    })
    .as_ref()
}

/// The body an episode on `seed` starts with: one of `LAB_BODIES` drawn by the seed, else the
/// default (`LAB_BODY`, the capsule man).
fn body_for(seed: u64) -> std::sync::Arc<h::Spec> {
    match lab_bodies() {
        Some(list) => {
            list[(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 33) as usize % list.len()].clone()
        }
        None => h::default_spec(),
    }
}

/// The crawl's speed toward +Z worth the whole reward, m/s (`LAB_CRAWL_SPEED`, 0.5 when
/// unset): faster earns less, nothing at twice it (with faster only unpaid, crawlers asked
/// for 0.3 went 0.6 to 0.8, 2026-10-29). Written into no policy: it shapes the training
/// only.
pub fn crawl_speed() -> f32 {
    static S: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("LAB_CRAWL_SPEED")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .filter(|v: &f32| *v > 0.0)
            .unwrap_or(0.5)
    })
}

/// The crawl's ceiling, metres (`LAB_CRAWL_LOW`, none when unset): every metre the head is
/// over it costs `LOW_COST` a tick, so a body that could stand and walk keeps down (on all
/// fours, on its belly) and finds another way. Written into no policy.
pub fn crawl_low() -> Option<f32> {
    static S: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("LAB_CRAWL_LOW")
            .ok()
            .and_then(|s| s.trim().parse().ok())
    })
}

/// The crawl's price on jerk, against `RATE` standing: at `RATE` a policy exploring at its
/// first spread (0.6) paid 0.8 a tick for it against at most 1 for speed, and lying still
/// paid 0; at a tenth the speed is most of the signal (2026-10-29).
const CRAWL_RATE: f32 = 0.06;

/// What a metre of head over the crawl's ceiling costs a tick: twice the most speed pays.
const LOW_COST: f32 = 2.0;

/// A crawl knob read from the environment, none when unset.
fn crawl_knob(name: &str) -> Option<f32> {
    std::env::var(name).ok().and_then(|s| s.trim().parse().ok())
}

/// The crawl face down (`LAB_CRAWL_FACE=down`): speed pays only as far as the chest faces
/// the floor, and lying face up costs up to `FACE_COST` a tick, so a body that lands on its
/// back turns over first. The owner's call for the legless crawler (2026-10-29): on its
/// stomach, crawling with its arms. Written into no policy.
pub fn crawl_face_down() -> bool {
    static S: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *S.get_or_init(|| std::env::var("LAB_CRAWL_FACE").is_ok_and(|s| s.trim() == "down"))
}

/// The share of crawl episodes toppled from behind, so they start on the front
/// (`LAB_CRAWL_PRONE`, none when unset): toppled any way, the legless body mostly landed on
/// its back and in an hour face down had not learned to turn over (2026-10-30), so never
/// learned what crawling face down was worth. Written into no policy.
pub fn crawl_prone() -> f32 {
    static S: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *S.get_or_init(|| crawl_knob("LAB_CRAWL_PRONE").unwrap_or(0.0))
}

/// The share of crawl episodes toppled from the front, so they start on the back
/// (`LAB_CRAWL_SUPINE`, none when unset), drawn after `crawl_prone`'s: with the face-down
/// crawl learned from the prone starts, the back starts are where turning over is learned
/// (toppled any way, the legless body still lay on its back, 2026-10-30). Written into no
/// policy.
pub fn crawl_supine() -> f32 {
    static S: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *S.get_or_init(|| crawl_knob("LAB_CRAWL_SUPINE").unwrap_or(0.0))
}

/// Turning over in place of crawling (`LAB_CRAWL_TURN=1`): the crawl's reward is how far
/// the chest faces the floor, -1 face up to 1 face down, less the crawl's costs other than
/// the waist's, with no pay for going anywhere. A skill to hand over to the crawl from the
/// back: the legless crawler, paid for crawling face down, settled on its back or half
/// turned on its side and stayed (2026-10-30). Written into no policy.
pub fn crawl_turn() -> bool {
    static S: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *S.get_or_init(|| std::env::var("LAB_CRAWL_TURN").is_ok_and(|s| s.trim() == "1"))
}

/// The crawl head first (`LAB_CRAWL_HEAD=first`): speed pays only as far as the body
/// points along +Z, the head ahead of the pelvis on the floor's plane. Paid for speed alone,
/// most crawlers went feet first (the owner, 2026-10-30: "it's moving backwards"; the head
/// behind the pelvis in 3 of 5 starts for the whole body and in 14 of 15 for one leg, one
/// arm and no arms). Written into no policy.
pub fn crawl_head_first() -> bool {
    static S: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *S.get_or_init(|| std::env::var("LAB_CRAWL_HEAD").is_ok_and(|s| s.trim() == "first"))
}

/// What lying face up costs a tick in a face-down crawl: half the most speed pays.
const FACE_COST: f32 = 0.5;

/// The crawl's price a tick on each rad/s of the joints' mean speed, each part against its
/// parent, a cut part's left out (`LAB_CRAWL_CALM`, none when unset): a calm crawl, not
/// limbs flailing (the first legless crawler's averaged 12.5 rad/s, 2026-10-29). Written
/// into no policy.
pub fn crawl_calm() -> f32 {
    static S: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *S.get_or_init(|| crawl_knob("LAB_CRAWL_CALM").unwrap_or(0.0))
}

/// The crawl's price a tick on each rad/s the waist turns, abdomen on pelvis and chest on
/// abdomen (`LAB_CRAWL_WAIST`, none when unset): the arms do the work, not the trunk. In a
/// face-down crawl it is charged only as far as the chest faces the floor, so turning over
/// from the back, which needs the trunk, is free of it (with it charged throughout, the
/// legless body lay still on its back in 9 of 10 starts, 2026-10-30). Written into no policy.
pub fn crawl_waist() -> f32 {
    static S: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *S.get_or_init(|| crawl_knob("LAB_CRAWL_WAIST").unwrap_or(0.0))
}

/// The share of a floor get-up's training episodes that start partway through the capture
/// (`LAB_RSI`, 0 when unset): the body posed and turned as the capture is at a phase drawn
/// for the episode, the tracker starting there (DeepMimic's reference state initialisation;
/// from the floor alone the policy never meets the rise's second half and learns to sit up,
/// 2026-10-28). With it on, an episode also ends once the pelvis falls `GETUP_BEHIND` below
/// the capture's. Written into no policy: every policy is measured from the floor, with no
/// such ending.
pub fn rsi_share() -> f32 {
    static S: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("LAB_RSI")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0.0)
    })
}

/// The share of get-up episodes, from a clip that starts on the floor, that start instead
/// from a real fall: standing, motors off, toppled by a shove and left to come to rest
/// however it lands (`LAB_TOPPLE`, 0 to 1; none by default). A brain hands its get-up a
/// body that fell, not one laid down in the capture's first frame.
pub fn topple_share() -> f32 {
    static S: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("LAB_TOPPLE")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0.0)
    })
}

/// Of the get-up episodes that start from a real fall (`topple_share`), and of the gaits' floor
/// hand-overs (`floor_policies`), the share shoved from behind, within 30° of straight, so they land
/// on the front (`LAB_TOPPLE_FRONT`, 0 to 1; none by default: shoved any way): a brain hands its
/// front get-up only a body face down (D-179's addition, the front get-up's night).
pub fn topple_front() -> f32 {
    static S: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("LAB_TOPPLE_FRONT")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0.0)
    })
}

/// Get-ups from a drop (D-186's addition: a zombie the gravity wand held limp by its chest and let
/// go lands square on its side, as it hung): the share of the get-up episodes that start from a
/// real fall (`topple_share`) that are dropped instead of shoved (`LAB_DROP`, 0 to 1; none by
/// default): standing, the motors off, lifted `drop_heights` clear (1.0 to 1.4 m), drifting up to
/// 0.4 m/s any way and turning up to 0.5 rad/s about the upright, let fall and left to come to
/// rest. With `LAB_DROP_LIE` (back, front or side) and `LAB_DROP_LIES` (the three get-ups'
/// starting lies, eighteen numbers, back's six then front's then side's, as `gmat`'s
/// `starting_lie` reads them), dropped again, up to eight times, until it lies as a brain would
/// hand that get-up (the nearest of the three starting lies the side's, else face down the
/// front, else the back).
pub fn drop_share() -> f32 {
    static S: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("LAB_DROP")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0.0)
    })
}

/// Drops as the gravity wand's grab makes them (`LAB_DROP_HANG=1`, D-186's third addition): instead
/// of lifting the whole body, its chest is pulled up `drop_heights` over half a second toward a point
/// that rises as the grab's view does (8 times the gap a second, at most 25 m/s, as the game's beam
/// pulls what it holds), held there another half second with the rest hanging from it, motors off,
/// then let go.
pub fn drop_hang() -> bool {
    static S: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *S.get_or_init(|| std::env::var("LAB_DROP_HANG").is_ok_and(|s| s.trim() == "1"))
}

/// How high a drop starts (`LAB_DROP_HEIGHTS=LOW,HIGH`, m clear; 1.0 to 1.4 when unset), as its
/// lowest and its span.
pub fn drop_heights() -> (f32, f32) {
    static S: std::sync::OnceLock<(f32, f32)> = std::sync::OnceLock::new();
    *S.get_or_init(|| range_knob("LAB_DROP_HEIGHTS").unwrap_or((1.0, 0.4)))
}

/// The way a drop must lie (`LAB_DROP_LIE`: 0 back, 1 front, 2 side) and the three starting lies
/// it is judged by (`LAB_DROP_LIES`), when both are given.
pub fn drop_lie() -> Option<(usize, [[f32; 6]; 3])> {
    static S: std::sync::OnceLock<Option<(usize, [[f32; 6]; 3])>> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        let want = match std::env::var("LAB_DROP_LIE").ok()?.trim() {
            "back" => 0,
            "front" => 1,
            "side" => 2,
            _ => return None,
        };
        let v: Vec<f32> = std::env::var("LAB_DROP_LIES")
            .ok()?
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        if v.len() != 18 {
            return None;
        }
        let mut lies = [[0.0; 6]; 3];
        for (k, x) in v.into_iter().enumerate() {
            lies[k / 6][k % 6] = x;
        }
        Some((want, lies))
    })
}

/// Which way a body lies as a brain with a side get-up judges it (`gmat::brain::Brain::lie`):
/// 0 back, 1 front, 2 side.
pub fn lie_kind(state: &State, lies: &[[f32; 6]; 3]) -> usize {
    let now = state.lie();
    let far = |l: &[f32; 6]| -> f32 { l.iter().zip(now).map(|(a, b)| (a - b).powi(2)).sum() };
    if far(&lies[2]) < far(&lies[0]).min(far(&lies[1])) {
        2
    } else if (state.rot[h::CHEST] * Vec3::Z).y < 0.0 {
        1
    } else {
        0
    }
}

/// Get-ups from across an edge (D-116's addition): the share of get-up episodes (`LAB_EDGE`, 0 to
/// 1; none by default) that start with the body fallen across the edge of a step `edge_heights`
/// high, 6 m across and 10 m deep, as a zombie falls that walks into a step it does not step up:
/// standing 0.35 to 0.75 m before its face, facing it within 20°, its motors off and shoved toward
/// it, left to come to rest (its hips on the top or at the face, its legs hanging); with
/// `LAB_EDGE_BACK=1`, standing on the step 0.15 to 0.45 m in from its edge, its back to it, shoved
/// back off it (as a step-up goes over backwards). The step is ground to its feet; on its feet on
/// the floor or on the step is up.
pub fn edge_share() -> f32 {
    static S: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("LAB_EDGE")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0.0)
    })
}

/// The heights an edge's step is drawn between (`LAB_EDGE_HEIGHTS=LOW,HIGH`; the town's raised
/// places', 0.3 to 0.5 m, when unset), as its lowest and its span.
pub fn edge_heights() -> (f32, f32) {
    static S: std::sync::OnceLock<(f32, f32)> = std::sync::OnceLock::new();
    *S.get_or_init(|| range_knob("LAB_EDGE_HEIGHTS").unwrap_or((0.3, 0.2)))
}

/// Edges fallen off backwards instead (`LAB_EDGE_BACK=1`).
pub fn edge_back() -> bool {
    static S: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *S.get_or_init(|| std::env::var("LAB_EDGE_BACK").is_ok_and(|s| s.trim() == "1"))
}

/// Kerbs (D-22: zombies stalled at the sidewalk's step, which made a 4-inch step too
/// safe): in a share of walking episodes (`LAB_KERBS`, 0 by default) a slab like a sidewalk
/// lies across the way, its near edge 0.6 to 2.5 m ahead, 0.05 to 0.18 m high
/// (`kerb_heights`) and 1.5 to 4 m deep, to be stepped up onto and walked off.
pub fn kerb_share() -> f32 {
    static S: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("LAB_KERBS")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0.0)
    })
}

/// The heights a kerb's slab is drawn between, metres, as its lowest and its span
/// (`LAB_KERB_HEIGHTS=LOW,HIGH`; D-22's 0.05 to 0.18 when unset, kept as the same two
/// numbers so a run without it is drawn as before). D-98's step-up rounds draw 0.05 to 0.5:
/// a sharp step of 0.25 m stopped 7 of 10 city zombies and 0.4 m all 10 (D-89). `LOW,LOW`
/// gives every slab one height, for measuring. Written into no policy.
pub fn kerb_heights() -> (f32, f32) {
    static S: std::sync::OnceLock<(f32, f32)> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("LAB_KERB_HEIGHTS")
            .ok()
            .and_then(|s| {
                let (a, b) = s.split_once(',')?;
                let (a, b): (f32, f32) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
                (a >= 0.0 && b >= a).then_some((a, b - a))
            })
            .unwrap_or((0.05, 0.13))
    })
}

/// Slopes (D-186's addition, the owner, 2026-11-16: "train on slopes"): in a share of walking
/// episodes (`LAB_SLOPES`, 0 by default) the floor is tilted, its grade drawn from `slope_grades`
/// (now and then steeper, `slope_steep`) and its way uphill any way round the walk (straight up
/// the way it walks, down, across, or between); a kerb's slab (`LAB_KERBS`) stands on it as it
/// stands on the level. A town on 1 m hills is at most 2.25% steep; on 2 m, 4.5%.
pub fn slope_share() -> f32 {
    static S: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("LAB_SLOPES")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0.0)
    })
}

/// The grades a slope is drawn between, rise over run (`LAB_SLOPE_GRADES=LOW,HIGH`; 0 to 0.023
/// when unset: the 1 m hills), as the lowest and the span.
pub fn slope_grades() -> (f32, f32) {
    static S: std::sync::OnceLock<(f32, f32)> = std::sync::OnceLock::new();
    *S.get_or_init(|| range_knob("LAB_SLOPE_GRADES").unwrap_or((0.0, 0.023)))
}

/// A share of slopes drawn steeper, from `slope_grades`' highest to a top
/// (`LAB_SLOPE_STEEP=SHARE,TOP`; a quarter of them up to 0.045, the 2 m hills, when unset).
pub fn slope_steep() -> (f32, f32) {
    static S: std::sync::OnceLock<(f32, f32)> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("LAB_SLOPE_STEEP")
            .ok()
            .and_then(|s| {
                let (a, b) = s.split_once(',')?;
                Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
            })
            .unwrap_or((0.25, 0.045))
    })
}

/// A walking episode's slope: its grade (rise over run) and the way uphill (radians about the
/// vertical from +Z, the way the walk goes, toward +X).
#[derive(Clone, Copy, Debug)]
pub struct Slope {
    pub grade: f32,
    pub way: f32,
}

impl Slope {
    /// The turn that tilts the level floor into it, about the origin.
    pub fn turn(&self) -> Quat {
        let up = Vec3::new(self.way.sin(), 0.0, self.way.cos());
        let n = (Vec3::Y - up * self.grade).normalize();
        Quat::from_rotation_arc(Vec3::Y, n)
    }
}

/// The step up (D-108): the heights the climb task's step is drawn between, metres, as its
/// lowest and its span (`LAB_STEP_HEIGHTS=LOW,HIGH`; none when unset: the lab's 0.05 to 0.25,
/// drawn as before). `LOW,LOW` gives every episode one height, and `lab policy FILE climb`
/// measures at `LOW` (the lab's `STEP_HEIGHT` when unset). Written into no policy.
pub fn step_heights() -> Option<(f32, f32)> {
    static S: std::sync::OnceLock<Option<(f32, f32)>> = std::sync::OnceLock::new();
    *S.get_or_init(|| range_knob("LAB_STEP_HEIGHTS"))
}

/// How far ahead of the pelvis the climb task's step's near face is, metres, drawn between
/// (`LAB_STEP_FRONT=LOW,HIGH`; the lab's `STEP_FRONT` when unset): a step-up clip that walks up
/// to its step (88_02's starts about 1.5 m from it) needs the step that far off.
pub fn step_fronts() -> Option<(f32, f32)> {
    static S: std::sync::OnceLock<Option<(f32, f32)>> = std::sync::OnceLock::new();
    *S.get_or_init(|| range_knob("LAB_STEP_FRONT"))
}

/// `LOW,HIGH` from the environment as (low, span), when it is set and makes sense.
fn range_knob(key: &str) -> Option<(f32, f32)> {
    let s = std::env::var(key).ok()?;
    let (a, b) = s.split_once(',')?;
    let (a, b): (f32, f32) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
    (a >= 0.0 && b >= a).then_some((a, b - a))
}

/// A handed-over climb (D-108): with `LAB_FROM` set, that share (`LAB_FROM_SHARE`) of climb
/// episodes put the step this much farther off and have one of those walks bring the body up
/// to it, handing over once the pelvis is as far from the step as a fresh episode starts,
/// as a brain's walk would hand over to its step-up when it sees a step ahead.
const WALK_IN_MIN: f32 = 1.5;
const WALK_IN_MAX: f32 = 3.5;
/// The longest a walk may take bringing the body up to the step before it hands over anyway.
const WALK_IN_MOST: f32 = 8.0;

/// A kerb's slab across the way: where its near edge is along +Z, how high, how deep (m).
#[derive(Clone, Copy, Debug)]
pub struct Kerb {
    pub near: f32,
    pub height: f32,
    pub depth: f32,
}

/// Hand-overs: policies (`LAB_FROM`, comma-separated paths under the repo, on the same
/// body) one of which drives a share of episodes (`LAB_FROM_SHARE`, 0.5 by default) for
/// `HANDOVER_MIN` to `HANDOVER_MAX` seconds before the policy in training takes over: a
/// gait learns to start from another's stride, as a brain switching skills hands it one.
pub fn handover_policies() -> &'static [crate::policy::Policy] {
    static P: std::sync::OnceLock<Vec<crate::policy::Policy>> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let Ok(list) = std::env::var("LAB_FROM") else {
            return Vec::new();
        };
        list.split(',')
            .filter(|s| !s.trim().is_empty())
            .map(|s| {
                let path = motion::repo_root().join(s.trim());
                crate::policy::Policy::load(&path)
                    .unwrap_or_else(|e| panic!("LAB_FROM {}: {e}", path.display()))
            })
            .collect()
    })
}

pub fn handover_share() -> f32 {
    static S: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("LAB_FROM_SHARE")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0.5)
    })
}

const HANDOVER_MIN: f32 = 1.0;
const HANDOVER_MAX: f32 = 4.0;

/// Hand-overs from the floor: get-up policies on the same body (`LAB_FROM_FLOOR`, the
/// get-up from the back then, optionally, from the front, comma-separated paths under the
/// repo) that, for a share of episodes (`LAB_FROM_FLOOR_SHARE`, 0.5 by default), raise a
/// body toppled as a brain's falls are before the policy in training takes over: a gait
/// learns to start from the end of a get-up, as a brain hands it one. The get-up is chosen
/// as the brain chooses (the front's when the chest faces the floor), and hands over once
/// the body has stood `RISEN_FOR` seconds; one that has not stood in `RISE_MOST` seconds
/// hands over where it is.
pub fn floor_policies() -> &'static [crate::policy::Policy] {
    static P: std::sync::OnceLock<Vec<crate::policy::Policy>> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let Ok(list) = std::env::var("LAB_FROM_FLOOR") else {
            return Vec::new();
        };
        list.split(',')
            .filter(|s| !s.trim().is_empty())
            .map(|s| {
                let path = motion::repo_root().join(s.trim());
                crate::policy::Policy::load(&path)
                    .unwrap_or_else(|e| panic!("LAB_FROM_FLOOR {}: {e}", path.display()))
            })
            .collect()
    })
}

pub fn floor_share() -> f32 {
    static S: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("LAB_FROM_FLOOR_SHARE")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0.5)
    })
}

const RISEN_FOR: f32 = 0.5;
const RISE_MOST: f32 = 12.0;

/// Training shoves grow to full size over this many episodes per env (`LAB_SHOVE_RAMP`),
/// so a policy that cannot yet take 20 N·s is pushed with something it can and learns the
/// catch by degrees. 0 when unset: full size from the first episode, which is how every
/// policy is measured.
pub fn shove_ramp() -> u32 {
    static RAMP: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *RAMP.get_or_init(|| {
        std::env::var("LAB_SHOVE_RAMP")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0)
    })
}

impl Env {
    pub fn new(seed: u64, task: Task, repeat: u32) -> Self {
        Self::build(seed, task, repeat, None, body_for(seed), None)
    }

    /// The climb with the step this high every episode, for measuring.
    pub fn with_step(seed: u64, repeat: u32, height: f32) -> Self {
        Self::build(
            seed,
            Task::Climb,
            repeat,
            Some(height),
            body_for(seed),
            None,
        )
    }

    /// The episode built again on `seed`, keeping the body, the clip, the share and the
    /// mode; the count of episodes is the caller's.
    fn rebuild(&mut self, seed: u64) {
        let mode = self.mode;
        let episodes = self.episodes;
        let clip = self.clip.take();
        let share = self.share;
        // (one of `LAB_BODIES` for this episode, by its seed)
        let spec = match lab_bodies() {
            Some(_) => body_for(seed),
            None => self.spec.clone(),
        };
        *self = Self::build(
            seed,
            self.task,
            self.repeat,
            self.fixed_step,
            spec,
            clip.as_ref(),
        );
        self.episodes = episodes;
        self.clip = clip;
        self.share = share;
        self.set_mode(mode);
    }

    fn build(
        seed: u64,
        task: Task,
        repeat: u32,
        fixed_step: Option<f32>,
        spec: std::sync::Arc<h::Spec>,
        clip: Option<&Clip>,
    ) -> Self {
        let mut rng = seed ^ 0x9E37_79B9_7F4A_7C15;
        let mut world = env_world().expect("a world");
        // a slope, in a share of walking episodes (no draw without the knob, so runs from before
        // are drawn the same, D-186's addition)
        let slopes = slope_share();
        let mut slope = None;
        if task == Task::Walk && slopes > 0.0 && xorshift(&mut rng) < slopes {
            let (low, span) = slope_grades();
            let (steep, top) = slope_steep();
            let grade = if xorshift(&mut rng) < steep {
                low + span + xorshift(&mut rng) * (top - low - span).max(0.0)
            } else {
                low + xorshift(&mut rng) * span
            };
            let way = xorshift(&mut rng) * std::f32::consts::TAU;
            slope = Some(Slope { grade, way });
        }
        let turn = slope.map_or(Quat::IDENTITY, |s| s.turn());
        let mut ground = vec![if slope.is_some() {
            crate::world::floor_turned(&mut world, turn).expect("a floor")
        } else {
            floor(&mut world).expect("a floor")
        }];
        let step_height = match (task, fixed_step) {
            (
                Task::Stand | Task::Walk | Task::Steer | Task::GetUp | Task::Crawl | Task::Bite,
                _,
            ) => 0.0,
            (Task::Climb, Some(height)) => height,
            (Task::Climb, None) => match step_heights() {
                Some((low, span)) => low + xorshift(&mut rng) * span,
                None => STEP_MIN + xorshift(&mut rng) * (STEP_HEIGHT - STEP_MIN),
            },
        };
        // a sidewalk across the way, in a share of walking episodes (no draw without it, so
        // runs from before are drawn the same)
        let kerbs = kerb_share();
        let mut kerb = None;
        if task == Task::Walk && kerbs > 0.0 && xorshift(&mut rng) < kerbs {
            let (low, span) = kerb_heights();
            let near = 0.6 + xorshift(&mut rng) * 1.9;
            let height = low + xorshift(&mut rng) * span;
            let depth = 1.5 + xorshift(&mut rng) * 2.5;
            kerb = Some(Kerb {
                near,
                height,
                depth,
            });
            ground.push(
                crate::world::block_turned(
                    &mut world,
                    Vec3::new(3.0, height / 2.0, depth / 2.0),
                    0.0,
                    near + depth / 2.0,
                    turn,
                )
                .expect("a kerb"),
            );
        }
        // (no draws without the knobs, so runs from before are drawn the same)
        let mut step_front = STEP_FRONT;
        let mut walk_in = None;
        if task == Task::Climb {
            if let Some((low, span)) = step_fronts() {
                step_front = low + xorshift(&mut rng) * span;
            }
            if !handover_policies().is_empty() && xorshift(&mut rng) < handover_share() {
                walk_in = Some(step_front);
                step_front += WALK_IN_MIN + xorshift(&mut rng) * (WALK_IN_MAX - WALK_IN_MIN);
            }
            // (the lab's step is 2 m across and 1 m deep; D-108's, with `LAB_STEP_FRONT` set,
            // is 6 m across and 10 m deep, a step that stays up as D-89's did, so a walk that
            // gets up it can walk on and a step-up can stand on it)
            let (half_x, half_z) = if step_fronts().is_some() {
                (3.0, 5.0)
            } else {
                (1.0, 0.5)
            };
            ground.push(
                block(
                    &mut world,
                    Vec3::new(half_x, step_height / 2.0, half_z),
                    0.0,
                    step_front + half_z,
                )
                .expect("a step"),
            );
        }
        // a get-up from across an edge (no draws without the knob, so runs from before are drawn
        // the same): the step, and where the body stands to fall across it
        let mut edge: Option<(f32, f32)> = None;
        let edge_on = edge_share();
        if task == Task::GetUp && edge_on > 0.0 && xorshift(&mut rng) < edge_on {
            let (low, span) = edge_heights();
            let height = low + xorshift(&mut rng) * span;
            let (face, stand_y) = if edge_back() {
                // (on it, its edge behind: the step runs from there forward)
                (-(0.15 + xorshift(&mut rng) * 0.3), height)
            } else {
                (0.35 + xorshift(&mut rng) * 0.4, 0.0)
            };
            ground.push(
                block(
                    &mut world,
                    Vec3::new(3.0, height / 2.0, 5.0),
                    0.0,
                    face + 5.0,
                )
                .expect("an edge's step"),
            );
            edge = Some((height, stand_y));
        }
        let settings = h::settings_for(&spec, 1.0, true);
        // A get-up whose clip starts on the floor starts the body as the capture does:
        // laid down in its first frame, any way round, just clear of the floor, motors off.
        // The clip given, or the process's own (`LAB_CLIP`, what the trainer's env server
        // runs on: it never calls `set_clip`, and until 2026-10-28 evening a floor clip
        // laid the body down only in the lab's evaluations, never in training).
        let own = (task == Task::GetUp).then(|| task.clip());
        let clip = clip.or(own.as_ref());
        // In training, a share of them start anywhere in the capture instead (`rsi_share`).
        let mut start_phase = 0.0;
        let topple = topple_share();
        let toppled = task == Task::GetUp
            && (edge.is_some() || (topple > 0.0 && xorshift(&mut rng) < topple));
        let laid = match (task, clip) {
            (Task::GetUp, Some(c)) if !toppled => c.lie().map(|lie| {
                let yaw = Quat::from_rotation_y(xorshift(&mut rng) * std::f32::consts::TAU);
                let share = rsi_share();
                if share > 0.0 && xorshift(&mut rng) < share {
                    start_phase = xorshift(&mut rng);
                }
                let turn = c.turn_at(start_phase).filter(|_| start_phase > 0.0);
                learn::laid(
                    &spec,
                    yaw * turn.unwrap_or(lie),
                    &c.pose(start_phase, 1.0),
                    LIE_CLEARANCE,
                )
            }),
            _ => None,
        };
        // A capture without its turns starts on the floor regardless.
        if clip.and_then(|c| c.turn_at(0.0)).is_none() {
            start_phase = 0.0;
        }
        let body = match &laid {
            Some(pose) => {
                h::spawn_posed(&mut world, spec.clone(), &settings, pose).expect("a body")
            }
            None => {
                // (before an edge's face, facing it within 20°, or on it with its back to it)
                let (feet, yaw) = match edge {
                    Some((_, y)) => (
                        Vec3::new(0.0, y, 0.0),
                        (xorshift(&mut rng) - 0.5) * 40f32.to_radians(),
                    ),
                    None => (Vec3::ZERO, 0.0),
                };
                h::spawn_with(&mut world, spec.clone(), &settings, feet, yaw).expect("a body")
            }
        };
        let mut env = Self {
            world,
            body,
            spec,
            task,
            repeat: repeat.max(1),
            mode: Mode::default(),
            tracker: None,
            ground,
            tick: 0,
            seed,
            rng,
            climbed: false,
            kerb,
            slope,
            last_action: vec![0.0; ACT_LEN],
            step_height,
            step_front,
            fixed_step,
            episodes: 0,
            clip: None,
            share: None,
            command: Command::new(0.0, 1.0),
            command_until: 0,
            steer_speed_err: 0.0,
            steer_turn_err: 0.0,
            steer_ticks: 0,
            steer_turn_ticks: 0,
            got_up: false,
            got_up_at: 0,
            episode_ticks: EPISODE_TICKS,
            start_phase,
            start_z: 0.0,
            aim: Vec3::Z,
            start: Vec3::ZERO,
            edge,
            bite: None,
        };
        if task == Task::Bite {
            let r = [
                env.next_f32(),
                env.next_f32(),
                env.next_f32(),
                env.next_f32(),
                env.next_f32(),
            ];
            let scene = crate::bite::Scene::build(&mut env.world, &mut env.ground, r);
            let (dir, speed) = scene.command(Vec3::ZERO);
            env.command = Command { dir, speed };
            env.command_until = 0;
            env.bite = Some(scene);
        }
        if task == Task::Steer {
            // The first command faces the body's own way, give or take, so the policy
            // meets the turn after it has its feet; the speed is any of the three.
            let yaw = (env.next_f32() - 0.5) * std::f32::consts::FRAC_PI_2;
            env.command = Command::new(yaw, Self::draw_speed(&mut env.rng));
            env.command_until = COMMAND_HOLD + (env.next_f32() * COMMAND_JITTER as f32) as u32;
        }
        if laid.is_some() {
            if let Some(secs) = clip.and_then(Clip::seconds) {
                let left = secs * (1.0 - start_phase);
                env.episode_ticks = EPISODE_TICKS.max(((left + GETUP_AFTER) / DT).ceil() as u32);
            }
            if start_phase > 0.0 {
                // Started mid-rise, posed and still: the policy's first drive holds it or
                // not, with no settling first. Already on its feet counts as got up, so
                // the bonus is for getting there and a fall from there ends it.
                let (tall, up) = env.posture(&State::read(&env.world, &env.body));
                env.got_up = tall >= STOOD_HEIGHT && up >= STOOD_UP;
                return env;
            }
            // Left to settle onto the floor as it lies; the policy's first drive turns the
            // motors on and the capture's rise begins.
            for _ in 0..TOPPLE_TICKS {
                let _ = env.world.step(DT).expect("a step");
            }
            return env;
        }
        // Settle under the standing controller, then a nudge the policy must absorb.
        let mut target = Target::standing(Vec3::ZERO);
        target.kp = 3.0;
        target.kd = 1.2;
        for _ in 0..SETTLE_TICKS {
            let state = control::tick(&mut env.world, &env.body, &target);
            target.support = control::feet_centre(&state, true, true);
            let _ = env.world.step(DT).expect("a step");
        }
        let a = env.next_f32() * std::f32::consts::TAU;
        let n = NUDGE_MIN + env.next_f32() * (NUDGE_MAX - NUDGE_MIN);
        env.shove(Vec3::new(a.cos(), 0.0, a.sin()) * n);
        if matches!(task, Task::Stand | Task::Walk) && !env.rise_first() {
            env.hand_over();
        }
        if let Some(near) = walk_in {
            env.walk_in(near);
        }
        if matches!(task, Task::GetUp | Task::Crawl) {
            // Toppled: the motors off and a shove any way, then left to come to rest. The
            // policy's first drive turns the motors back on, from wherever it lies.
            let a = env.next_f32() * std::f32::consts::TAU;
            let n = TOPPLE_MIN + env.next_f32() * (TOPPLE_MAX - TOPPLE_MIN);
            if let Ok(mut r) = env.world.ragdoll_mut(env.body.id) {
                r.stop_motors();
            }
            // A share of crawls are shoved from behind, onto the front (`crawl_prone`), and
            // a share from the front, onto the back (`crawl_supine`).
            let held = task == Task::Crawl && crawl_prone() + crawl_supine() > 0.0;
            let r = if held { env.next_f32() } else { 1.0 };
            let way = if r < crawl_prone() {
                Vec3::Z
            } else if r < crawl_prone() + crawl_supine() {
                -Vec3::Z
            } else if env.edge.is_some() {
                // across the edge: toward its face, or back off it, within 20°
                let b = (a / std::f32::consts::TAU - 0.5) * 40f32.to_radians();
                let toward = Vec3::new(b.sin(), 0.0, b.cos());
                if edge_back() { -toward } else { toward }
            } else if task == Task::GetUp && topple_front() > 0.0 && env.next_f32() < topple_front()
            {
                // from behind, within 30°: onto the front (`topple_front`)
                let b = (a / std::f32::consts::TAU - 0.5) * 60f32.to_radians();
                Vec3::new(b.sin(), 0.0, b.cos())
            } else {
                Vec3::new(a.cos(), 0.0, a.sin())
            };
            let dropped = task == Task::GetUp
                && env.edge.is_none()
                && drop_share() > 0.0
                && env.next_f32() < drop_share();
            if dropped {
                env.drop_until_it_lies();
            } else {
                env.shove((way + Vec3::new(0.0, 0.2, 0.0)) * n);
                for _ in 0..TOPPLE_TICKS {
                    let _ = env.world.step(DT).expect("a step");
                }
            }
            if let Some(secs) = clip.filter(|_| task == Task::GetUp).and_then(Clip::seconds) {
                env.episode_ticks = EPISODE_TICKS.max(((secs + GETUP_AFTER) / DT).ceil() as u32);
            }
        }
        env.start_z = env.pelvis().z;
        env.start = env.pelvis();
        // (the crawl's way drawn any way round, the last thing drawn, D-199's addition)
        if task == Task::Crawl && crawl_aim() {
            let a = env.next_f32() * std::f32::consts::TAU;
            env.aim = Vec3::new(a.sin(), 0.0, a.cos());
        }
        env
    }

    /// A drop (`drop_share`): the body as it stands now, its motors off, lifted clear and let
    /// fall, left to come to rest; with `drop_lie`, again from the same stand until it lies the
    /// way asked (eight tries at most, the last kept however it lies).
    fn drop_until_it_lies(&mut self) {
        let stand: Vec<(BodyId, RVec3, Quat)> = self
            .body
            .parts
            .iter()
            .filter_map(|&id| {
                let b = self.world.body(id).ok()?;
                Some((id, b.position(), b.rotation().into()))
            })
            .collect();
        if let Ok(mut r) = self.world.ragdoll_mut(self.body.id) {
            r.stop_motors();
        }
        for _ in 0..8 {
            let (low, span) = drop_heights();
            let lift = low + self.next_f32() * span;
            let a = self.next_f32() * std::f32::consts::TAU;
            let drift = Vec3::new(a.cos(), 0.0, a.sin()) * (self.next_f32() * 0.4);
            let spin = (self.next_f32() - 0.5) * 1.0;
            let centre = Vec3::from(stand[0].1);
            if drop_hang() {
                // (from the stand, still; the chest pulled up and held, then let go)
                for &(id, p, q) in &stand {
                    if let Ok(mut b) = self.world.body_mut(id) {
                        let _ = b.set_position_and_rotation(p, q.into(), Activation::Activate);
                        let _ = b.set_linear_velocity(oxijolt::Vec3::ZERO);
                        let _ = b.set_angular_velocity(oxijolt::Vec3::ZERO);
                    }
                }
                let chest = self.body.parts[h::CHEST];
                let from = self
                    .world
                    .body(chest)
                    .map_or(centre, |b| Vec3::from(b.position()));
                for t in 0..60u32 {
                    let rise = (t as f32 / 30.0).min(1.0);
                    let target = from + Vec3::Y * (lift * rise) + drift * (t as f32 * DT);
                    if let Ok(mut b) = self.world.body_mut(chest) {
                        let at = Vec3::from(b.position());
                        let v = ((target - at) * 8.0).clamp_length_max(25.0);
                        let _ = b.set_linear_velocity(v.into());
                    }
                    let _ = self.world.step(DT).expect("a step");
                }
                for _ in 0..TOPPLE_TICKS {
                    let _ = self.world.step(DT).expect("a step");
                }
                let Some((want, lies)) = drop_lie() else {
                    return;
                };
                if lie_kind(&State::read(&self.world, &self.body), &lies) == want {
                    return;
                }
                continue;
            }
            for &(id, p, q) in &stand {
                let p = Vec3::from(p);
                let v = drift + Vec3::Y.cross(p - centre) * spin;
                if let Ok(mut b) = self.world.body_mut(id) {
                    let _ = b.set_position_and_rotation(
                        RVec3::new(p.x, p.y + lift, p.z),
                        q.into(),
                        Activation::Activate,
                    );
                    let _ = b.set_linear_velocity(v.into());
                    let _ = b.set_angular_velocity(oxijolt::Vec3::new(0.0, spin, 0.0));
                }
            }
            for _ in 0..TOPPLE_TICKS {
                let _ = self.world.step(DT).expect("a step");
            }
            let Some((want, lies)) = drop_lie() else {
                return;
            };
            if lie_kind(&State::read(&self.world, &self.body), &lies) == want {
                return;
            }
        }
    }

    /// For a share of episodes, another policy drives first (`handover_policies`), walking
    /// along +Z as the walk task does; the policy in training takes over from its stride.
    fn hand_over(&mut self) {
        let from = handover_policies();
        if from.is_empty() || self.next_f32() >= handover_share() {
            return;
        }
        let k = ((self.next_f32() * from.len() as f32) as usize).min(from.len() - 1);
        let policy = &from[k];
        let secs = HANDOVER_MIN + self.next_f32() * (HANDOVER_MAX - HANDOVER_MIN);
        let mut pilot = learn::Pilot::for_task(policy, 1.0, Task::Walk);
        let repeat = policy.repeat.max(1);
        let mut held = vec![0.0; policy.act_len];
        for tick in 0..(secs / DT).round() as u32 {
            let state = State::read(&self.world, &self.body);
            if tick % repeat == 0 {
                let obs = learn::observe(&self.world, &self.body, &state, &self.ground, Vec3::Z);
                held = pilot.decide(&obs).to_vec();
            }
            let _ = learn::act(policy.mode, &mut self.world, &self.body, &state, &held);
            let _ = self.world.step(DT).expect("a step");
        }
    }

    /// A handed-over climb: one of `handover_policies` walks the body toward the step until
    /// its pelvis is `near` from the step's face (or `WALK_IN_MOST` seconds pass, or it falls),
    /// and the policy in training takes over from its stride.
    fn walk_in(&mut self, near: f32) {
        let from = handover_policies();
        let k = ((self.next_f32() * from.len() as f32) as usize).min(from.len() - 1);
        let policy = &from[k];
        let mut pilot = learn::Pilot::for_task(policy, 1.0, Task::Walk);
        let repeat = policy.repeat.max(1);
        let mut held = vec![0.0; policy.act_len];
        for tick in 0..(WALK_IN_MOST / DT).round() as u32 {
            let state = State::read(&self.world, &self.body);
            let (tall, up) = self.posture(&state);
            if state.pos[h::PELVIS].z >= self.step_front - near
                || tall < FALLEN_HEIGHT
                || up < FALLEN_UP
            {
                break;
            }
            if tick % repeat == 0 {
                let obs = learn::observe(&self.world, &self.body, &state, &self.ground, Vec3::Z);
                held = pilot.decide(&obs).to_vec();
            }
            let _ = learn::act(policy.mode, &mut self.world, &self.body, &state, &held);
            let _ = self.world.step(DT).expect("a step");
        }
    }

    /// For a share of episodes (`floor_share`), the body is toppled and a get-up policy
    /// raises it (`floor_policies`); the policy in training takes over once it stands.
    /// Whether it did.
    fn rise_first(&mut self) -> bool {
        let from = floor_policies();
        if from.is_empty() || self.next_f32() >= floor_share() {
            return false;
        }
        if let Ok(mut r) = self.world.ragdoll_mut(self.body.id) {
            r.stop_motors();
        }
        let a = self.next_f32() * std::f32::consts::TAU;
        let n = TOPPLE_MIN + self.next_f32() * (TOPPLE_MAX - TOPPLE_MIN);
        // (from behind within 30°, onto the front, for a share: `topple_front`, so a gait is
        // measured taking over from the front get-up)
        let way = if topple_front() > 0.0 && self.next_f32() < topple_front() {
            let b = (a / std::f32::consts::TAU - 0.5) * 60f32.to_radians();
            Vec3::new(b.sin(), 0.0, b.cos())
        } else {
            Vec3::new(a.cos(), 0.0, a.sin())
        };
        self.shove((way + Vec3::new(0.0, 0.2, 0.0)) * n);
        for _ in 0..TOPPLE_TICKS {
            let _ = self.world.step(DT).expect("a step");
        }
        let state = State::read(&self.world, &self.body);
        let front = (state.rot[h::CHEST] * Vec3::Z).y < 0.0;
        let policy = &from[if front && from.len() > 1 { 1 } else { 0 }];
        let mut pilot = learn::Pilot::for_task(policy, 1.0, Task::GetUp);
        let repeat = policy.repeat.max(1);
        let mut held = vec![0.0; policy.act_len];
        let mut stood = 0.0;
        for tick in 0..(RISE_MOST / DT).round() as u32 {
            let state = State::read(&self.world, &self.body);
            let (tall, up) = self.posture(&state);
            if tall >= STOOD_HEIGHT && up >= STOOD_UP {
                stood += DT;
                if stood >= RISEN_FOR {
                    break;
                }
            } else {
                stood = 0.0;
            }
            if tick % repeat == 0 {
                let obs = learn::observe(&self.world, &self.body, &state, &self.ground, Vec3::ZERO);
                held = pilot.decide(&obs).to_vec();
            }
            let _ = learn::act(policy.mode, &mut self.world, &self.body, &state, &held);
            let _ = self.world.step(DT).expect("a step");
        }
        true
    }

    /// Getting up: the seconds it took to reach its feet this episode, if it has.
    pub fn got_up(&self) -> Option<f32> {
        self.got_up.then(|| self.got_up_at as f32 * DT)
    }

    pub fn reset(&mut self, seed: u64) -> Vec<f32> {
        self.rebuild(seed);
        self.episodes += 1;
        self.observe()
    }

    /// How the trainer's numbers are read. `Track` starts the task's clip, at a phase drawn
    /// for the episode when it walks (DeepMimic's reference state initialisation: every part
    /// of the cycle is a start, so none is a dead end) and at zero otherwise.
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.tracker = match mode {
            Mode::Track => {
                let clip = self.clip.clone().unwrap_or_else(|| self.task.clip());
                let phase = if clip != Clip::Stand && clip.cyclic() {
                    self.next_f32()
                } else {
                    self.start_phase
                };
                let t = Tracker::new(clip, phase);
                Some(match self.share {
                    Some(s) => t.with_share(s),
                    None => t,
                })
            }
            _ => None,
        };
        self.apply_command();
    }

    /// The correction share to use instead of the process default, from now and after
    /// every reset.
    pub fn set_share(&mut self, share: f32) {
        self.share = Some(share);
        if self.mode == Mode::Track {
            self.set_mode(Mode::Track);
        }
    }

    /// The clip to track instead of the task's own, from now and after every reset
    /// (`Mode::Track` only; the tracker is rebuilt now if that is the mode).
    pub fn set_clip(&mut self, clip: Clip) {
        // A get-up's clip says how the episode starts, so this one starts again.
        let relaid =
            self.task == Task::GetUp && clip.lie() != self.clip.as_ref().and_then(Clip::lie);
        self.clip = Some(clip);
        if relaid {
            self.rebuild(self.seed);
        } else if self.mode == Mode::Track {
            self.set_mode(Mode::Track);
        }
    }

    /// The body to build from now on: this episode is rebuilt to it at once, on the same
    /// seed's world as a fresh env would be.
    pub fn set_body(&mut self, spec: std::sync::Arc<h::Spec>) {
        // (`LAB_BODIES` given, each episode's body is one of them, whatever is set)
        if self.spec == spec || lab_bodies().is_some() {
            return;
        }
        self.spec = spec;
        self.rebuild(self.seed);
    }

    /// The body's build.
    pub fn spec(&self) -> &h::Spec {
        &self.spec
    }

    /// The clip being tracked, if any.
    pub fn clip(&self) -> Option<&Clip> {
        self.tracker.as_ref().map(|t| &t.clip)
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The pelvis's position in the world.
    pub fn pelvis(&self) -> Vec3 {
        State::read(&self.world, &self.body).pos[h::PELVIS]
    }

    /// How far the pelvis has gone toward +Z since the policy took over, metres (a crawl
    /// drawn its own way, `LAB_CRAWL_AIM`: along that way).
    pub fn went(&self) -> f32 {
        if self.aim == Vec3::Z {
            self.pelvis().z - self.start_z
        } else {
            (self.pelvis() - self.start).with_y(0.0).dot(self.aim)
        }
    }

    /// The crawl's way this episode.
    pub fn aim(&self) -> Vec3 {
        self.aim
    }

    /// The mean squared pose error against the clip now, radians squared; 0 when no clip.
    pub fn pose_error(&self) -> f32 {
        match &self.tracker {
            Some(t) => {
                let state = State::read(&self.world, &self.body);
                learn::pose_error(&state, &t.reference())
            }
            None => 0.0,
        }
    }

    /// This episode's step height, metres (0 when standing).
    pub fn step_height(&self) -> f32 {
        self.step_height
    }

    /// How far ahead of the start this episode's step's near face is, metres.
    pub fn step_front(&self) -> f32 {
        self.step_front
    }

    fn wish(&self) -> Vec3 {
        match self.task {
            Task::Stand | Task::GetUp => Vec3::ZERO,
            Task::Climb if self.climbed => Vec3::ZERO,
            Task::Climb | Task::Walk => Vec3::Z,
            Task::Crawl => self.aim,
            Task::Steer | Task::Bite => self.command.dir * self.command.speed,
        }
    }

    /// The steer task's command now.
    pub fn command(&self) -> Command {
        self.command
    }

    /// Gives the steer task its command outright, held until the next call: a demo's or a
    /// game's steering. The clip runs at the commanded speed from here.
    pub fn set_command(&mut self, command: Command) {
        self.command = command;
        self.command_until = 0;
        self.apply_command();
    }

    /// The clip's phase runs at the commanded speed and its pose fades to the stand with it.
    fn apply_command(&mut self) {
        if !matches!(self.task, Task::Steer | Task::Bite) {
            return;
        }
        if let Some(t) = self.tracker.as_mut() {
            t.rate = self.command.speed;
            t.mix = self.command.speed;
        }
    }

    /// Stand still a quarter of the time, walk at the clip's speed half of it, and at half
    /// its speed the rest.
    fn draw_speed(rng: &mut u64) -> f32 {
        let r = xorshift(rng);
        if r < 0.25 {
            0.0
        } else if r < 0.5 {
            0.5
        } else {
            1.0
        }
    }

    /// A new command: a turn of up to 150 degrees either way from the last, and a speed.
    fn redraw_command(&mut self) {
        let turn = (self.next_f32() - 0.5) * 2.0 * (150.0f32).to_radians();
        let yaw = self.command.yaw() + turn;
        let speed = Self::draw_speed(&mut self.rng);
        self.command = Command::new(yaw, speed);
        self.command_until =
            self.tick + COMMAND_HOLD + (self.next_f32() * COMMAND_JITTER as f32) as u32;
        self.apply_command();
    }

    /// The steer task's mean errors over the episode so far: |speed along the command −
    /// wanted| in m/s, and the facing angle off the command in radians (ticks with a speed).
    pub fn steer_errors(&self) -> (f32, f32) {
        (
            self.steer_speed_err / self.steer_ticks.max(1) as f32,
            self.steer_turn_err / self.steer_turn_ticks.max(1) as f32,
        )
    }

    pub fn observe(&self) -> Vec<f32> {
        let state = State::read(&self.world, &self.body);
        let mut obs = learn::observe(&self.world, &self.body, &state, &self.ground, self.wish());
        if let Some(t) = &self.tracker {
            t.extend(&mut obs);
        }
        if let Some(b) = &self.bite {
            b.extend(&mut obs, &state, control::heading(&state).inverse());
        }
        obs
    }

    fn next_f32(&mut self) -> f32 {
        xorshift(&mut self.rng)
    }

    /// An impulse at the chest, N·s.
    pub fn shove(&mut self, impulse: Vec3) {
        let chest = self.body.parts[h::CHEST];
        if let Ok(mut b) = self.world.body_mut(chest) {
            let _ = b.add_impulse(impulse.into());
        }
    }

    /// The pelvis's height over the ground under it as a share of standing, and how upright
    /// the chest is.
    /// How tall (the pelvis over the ground against standing) and how upright (the chest's
    /// up against the world's) the body is now.
    pub fn posture_now(&self) -> (f32, f32) {
        self.posture(&State::read(&self.world, &self.body))
    }

    fn posture(&self, state: &State) -> (f32, f32) {
        let p = state.pos[h::PELVIS];
        let ground = learn::ground_height(&self.world, p.x, p.z, p.y);
        let tall = ((p.y - ground) / self.spec.pelvis_height).clamp(0.0, 1.2);
        (tall, state.upright())
    }

    /// One tick's reward for `state` after `action` (the trainer's numbers: targets, or in
    /// `Track` the correction).
    fn reward(&mut self, state: &State, action: &[f32]) -> f32 {
        let (tall, up) = self.posture(state);
        let effort: f32 = action.iter().map(|a| a * a).sum::<f32>() * EFFORT;
        let press = LIMIT * limit_press_of(state, Some(&self.spec));
        let rate: f32 = action
            .iter()
            .zip(&self.last_action)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>()
            / ACT_LEN as f32
            * rate_weight();
        // Tracking: the task's term shares the tick with staying near the reference.
        let k = if matches!(self.task, Task::Stand | Task::GetUp) {
            STAND_POSE_K
        } else {
            POSE_K
        };
        let pose = self
            .tracker
            .as_ref()
            .map(|t| (-k * learn::pose_error(state, &t.reference())).exp());
        let with_pose = |task: f32| match pose {
            Some(p) => POSE_SHARE * p + (1.0 - POSE_SHARE) * task,
            None => task,
        };
        let standing = with_pose(0.6 * up.max(0.0) + 0.4 * tall.min(1.0)) - effort - press;
        if self.task == Task::GetUp {
            // Rising: the pelvis's height and the chest's uprightness, half each, pay
            // every tick, so every inch up is worth something; on their feet, standing
            // and standing still pay as the climb's top does, with a bonus the first time.
            if let Some([h_ref, up_ref]) = self.tracker.as_ref().and_then(|t| t.root_reference()) {
                // Tracking a capture's rise: the pelvis where the capture's was, as high
                // and as upright, every tick; the joints alone pay as well for kneeling
                // in the right shape as for standing (2026-10-28, three runs that sat up
                // and never stood).
                let pelvis_up = (state.rot[h::PELVIS] * Vec3::Y).y;
                // The two multiplied, not added: added, the height alone paid 0.6, and one
                // run lifted its hips to 0.93 of standing head down, the chest pointing at
                // the floor (2026-10-28 evening).
                let root = (-ROOT_K * (tall - h_ref) * (tall - h_ref)).exp()
                    * (-ROOT_K * (pelvis_up - up_ref) * (pelvis_up - up_ref)).exp();
                if tall >= STOOD_HEIGHT && up >= STOOD_UP && !self.got_up {
                    self.got_up = true;
                    self.got_up_at = self.tick;
                    return with_pose(root) - effort - press - RATE * rate + STOOD;
                }
                return with_pose(root) - effort - press - RATE * rate;
            }
            if tall >= STOOD_HEIGHT && up >= STOOD_UP {
                let bonus = if self.got_up {
                    0.0
                } else {
                    self.got_up = true;
                    self.got_up_at = self.tick;
                    STOOD
                };
                return standing + 0.5 - 0.5 * state.vel[h::PELVIS].length().min(1.0) + bonus
                    - RATE * rate;
            }
            return with_pose(0.5 * tall.min(1.0) + 0.5 * up.max(0.0))
                - effort
                - press
                - RATE * rate;
        }
        if self.task == Task::Stand {
            return standing
                - RATE * rate
                - SPEED * state.joint_speed()
                - DRIFT * state.vel[h::PELVIS].length();
        }
        if self.task == Task::Walk {
            let v = state.com_velocity();
            let wanted = self
                .tracker
                .as_ref()
                .map(|t| t.clip.speed())
                .unwrap_or(Clip::Walk.speed());
            let speed = (-VEL_K * (v.z - wanted) * (v.z - wanted)).exp();
            let task = 0.8 * speed + 0.2 * up.max(0.0);
            return with_pose(task) - SIDEWAYS * v.x.abs() - effort - press - RATE * rate;
        }
        if self.task == Task::Crawl {
            // Toward +Z, however it gets there.
            let v = state.com_velocity();
            let s = crawl_speed();
            let over = crawl_low().map_or(0.0, |low| (state.pos[h::HEAD].y - low).max(0.0));
            let belly = (state.rot[h::CHEST] * Vec3::Z).y;
            let (down, face) = if crawl_face_down() {
                ((-belly).clamp(0.0, 1.0), FACE_COST * (1.0 + belly) / 2.0)
            } else {
                (1.0, 0.0)
            };
            let paid = if crawl_head_first() {
                let along = state.pos[h::HEAD] - state.pos[h::PELVIS];
                let flat = Vec3::new(along.x, 0.0, along.z).normalize_or_zero();
                down * flat.z.max(0.0)
            } else {
                down
            };
            let waist = (state.ang[h::ABDOMEN] - state.ang[h::PELVIS]).length()
                + (state.ang[h::CHEST] - state.ang[h::ABDOMEN]).length();
            let (mut moving, mut joints) = (0.0, 0.0);
            for (i, part) in self.spec.parts.iter().enumerate().skip(1) {
                if !part.cut {
                    let parent = h::PARTS[i].parent.expect("a part with a parent") as usize;
                    moving += (state.ang[i] - state.ang[parent]).length();
                    joints += 1.0;
                }
            }
            if crawl_turn() {
                return -belly
                    - crawl_calm() * moving / joints
                    - effort
                    - press
                    - CRAWL_RATE * rate;
            }
            // (along its way and across it: +Z and X unless drawn, D-199's addition)
            let (along, across) = if self.aim == Vec3::Z {
                (v.z, v.x.abs())
            } else {
                let a = v.with_y(0.0).dot(self.aim);
                (a, (v.with_y(0.0) - self.aim * a).length())
            };
            let toward = if along > s {
                (2.0 * s - along).max(0.0)
            } else {
                along.max(-s)
            };
            // (and, `LAB_CRAWL_TOWARD`, for its trunk's line, pelvis to head, laid toward its
            // way: turning toward it first)
            let facing = if crawl_toward() > 0.0 {
                let line = (state.pos[h::HEAD] - state.pos[h::PELVIS]).with_y(0.0);
                crawl_toward() * line.normalize_or_zero().dot(self.aim).max(0.0)
            } else {
                0.0
            };
            return paid * toward / s + facing
                - face
                - crawl_calm() * moving / joints
                - crawl_waist() * waist * if crawl_face_down() { down } else { 1.0 }
                - SIDEWAYS * across
                - LOW_COST * over
                - effort
                - press
                - CRAWL_RATE * rate;
        }
        if let Some(b) = self.bite.as_ref() {
            // (D-185: toward them at the command's speed, the head nearer their body, and
            // most for its head on them; nearness to the walk a smaller share than the walk's)
            let v = state.com_velocity();
            let clip_speed = self
                .tracker
                .as_ref()
                .map(|t| t.clip.speed())
                .unwrap_or(Clip::Walk.speed());
            let wanted = clip_speed * self.command.speed;
            let along = v.dot(self.command.dir);
            let speed = (-VEL_K * (along - wanted) * (along - wanted)).exp();
            let close = (-crate::bite::close_k() * b.gap.max(0.0)).exp();
            let touch = if b.gap <= crate::bite::CONTACT {
                crate::bite::touch_pay()
            } else {
                0.0
            };
            let task = 0.25 * speed + 0.5 * close + touch + 0.15 * up.max(0.0);
            let share = crate::bite::pose_share();
            let blended = match pose {
                Some(p) => share * p + (1.0 - share) * task,
                None => task,
            };
            return blended - effort - press - RATE * rate;
        }
        if self.task == Task::Steer {
            // The walk's terms turned to the command: speed along it, nothing across it,
            // and the body facing it when it has somewhere to go.
            let v = state.com_velocity();
            let clip_speed = self
                .tracker
                .as_ref()
                .map(|t| t.clip.speed())
                .unwrap_or(Clip::Walk.speed());
            let wanted = clip_speed * self.command.speed;
            let along = v.dot(self.command.dir);
            let across = (v - self.command.dir * along).length();
            let speed = (-VEL_K * (along - wanted) * (along - wanted)).exp();
            let forward = control::heading(state) * Vec3::Z;
            let facing = 0.5 * (1.0 + forward.dot(self.command.dir));
            self.steer_speed_err += (along - wanted).abs();
            self.steer_ticks += 1;
            let task = if self.command.speed > 0.0 {
                self.steer_turn_err += forward.dot(self.command.dir).clamp(-1.0, 1.0).acos();
                self.steer_turn_ticks += 1;
                (0.8 - FACING_SHARE) * speed + FACING_SHARE * facing + 0.2 * up.max(0.0)
            } else {
                0.8 * speed + 0.2 * up.max(0.0)
            };
            return with_pose(task) - SIDEWAYS * across - effort - press - RATE * rate;
        }
        if self.climbed {
            // Up there: stand, and stand still.
            return standing + 0.5 - 0.5 * state.vel[h::PELVIS].length().min(1.0);
        }
        let step = self.step_height;
        let front = self.step_front;
        let on_step = |foot: usize| state.pos[foot].z > front && state.pos[foot].y > step;
        if on_step(h::FOOT_L) && on_step(h::FOOT_R) && up > 0.8 {
            self.climbed = true;
            return standing + CLIMBED;
        }
        // Before: being up is worth little, so standing still is not the answer. Forward
        // speed toward the step (up to 0.5 m/s) and the pelvis's rise toward the step's
        // height pay; leaning costs. Tracking a clip (D-108's step up), they share the tick
        // with nearness to it, as the walk's do; without one, as before.
        let pelvis = state.pos[h::PELVIS];
        with_pose(
            ALIVE
                + 3.0 * state.vel[h::PELVIS].z.clamp(-0.5, 0.5)
                + 2.0 * ((pelvis.y - self.spec.pelvis_height) / step.max(0.01)).clamp(0.0, 1.0)
                - 0.5 * (1.0 - up.max(0.0)),
        ) - effort
    }

    /// The trainer's targets in, `repeat` ticks, the next observation out. The reward is the
    /// mean over the ticks, so a different repeat keeps the same scale.
    pub fn step(&mut self, action: &[f32]) -> Step {
        self.step_with(action, None)
    }

    fn step_with(&mut self, action: &[f32], mut rec: Option<&mut crate::replay::Recorder>) -> Step {
        let mut reward = 0.0;
        let mut done = false;
        let mut ticks = 0;
        // In `Track` the motors get the clip's pose turned by the correction.
        let targets = match self.tracker.as_mut() {
            Some(t) => t.combine(action),
            None => action.to_vec(),
        };
        for _ in 0..self.repeat {
            let state = State::read(&self.world, &self.body);
            learn::act(self.mode, &mut self.world, &self.body, &state, &targets)
                .expect("a live body");
            if let Some(r) = rec.as_deref_mut() {
                r.capture(&self.world);
            }
            if let Some(b) = self.bite.as_mut() {
                b.before_tick(&mut self.world, &self.body);
            }
            let _ = self.world.step(DT).expect("a step");
            self.tick += 1;
            ticks += 1;
            // (the bite's gap and hold, a bite paid, and the command turned to the target)
            if let Some(b) = self.bite.as_mut() {
                if b.after_tick(&self.world, &self.body, self.tick) {
                    reward += BITE_BONUS;
                }
                let pelvis = State::read(&self.world, &self.body).pos[h::PELVIS];
                let (dir, speed) = b.command(pelvis);
                self.command = Command { dir, speed };
            }
            if self.bite.is_some() {
                self.apply_command();
            }
            if self.task == Task::Steer && self.command_until > 0 && self.tick >= self.command_until
            {
                self.redraw_command();
            }
            if self.task == Task::Stand && self.tick >= 60 && self.tick.is_multiple_of(SHOVE_EVERY)
            {
                let a = self.next_f32() * std::f32::consts::TAU;
                let n = SHOVE_MIN + self.next_f32() * (SHOVE_MAX - SHOVE_MIN);
                let ramp = shove_ramp();
                let scale = if ramp == 0 {
                    1.0
                } else {
                    (self.episodes as f32 / ramp as f32).min(1.0)
                };
                self.shove(Vec3::new(a.cos(), 0.0, a.sin()) * n * scale);
            }
            let state = State::read(&self.world, &self.body);
            reward += self.reward(&state, action);
            let (tall, up) = self.posture(&state);
            if let Some(k) = self
                .kerb
                .filter(|_| !self.climbed && self.task == Task::Walk)
            {
                // (in the floor's own frame: on a slope, along it and over it)
                let back = self.slope.map_or(Quat::IDENTITY, |s| s.turn().inverse());
                let on = |foot: usize| {
                    let p = back * state.pos[foot];
                    p.z > k.near && p.z < k.near + k.depth && p.y > k.height
                };
                self.climbed = on(h::FOOT_L) && on(h::FOOT_R) && up > 0.8;
            }
            // Getting up starts fallen: only a fall after reaching the feet is one.
            let fallen = match &self.bite {
                Some(b) => b.fallen(tall, up, FALLEN_HEIGHT, FALLEN_UP),
                None => tall < FALLEN_HEIGHT || up < FALLEN_UP,
            } && self.task != Task::Crawl
                && (self.task != Task::GetUp || (self.got_up && self.tick > self.got_up_at + 30));
            if fallen {
                reward -= FALL;
            }
            // Training a get-up mid-capture: fallen behind the capture's pelvis is the end.
            let behind = self.task == Task::GetUp
                && rsi_share() > 0.0
                && self
                    .tracker
                    .as_ref()
                    .and_then(|t| t.root_reference())
                    .is_some_and(|[h_ref, up_ref]| {
                        let pelvis_up = (state.rot[h::PELVIS] * Vec3::Y).y;
                        tall < h_ref - GETUP_BEHIND || pelvis_up < up_ref - GETUP_TILTED
                    });
            if fallen || behind || self.tick >= self.episode_ticks {
                done = true;
                break;
            }
        }
        if let Some(t) = self.tracker.as_mut() {
            t.advance(ticks as f32 * DT);
        }
        self.last_action.clear();
        self.last_action
            .extend(action.iter().take(ACT_LEN).map(|a| a.clamp(-1.0, 1.0)));
        self.last_action.resize(ACT_LEN, 0.0);
        Step {
            obs: self.observe(),
            reward: reward / ticks as f32,
            done,
        }
    }

    /// Whether the climb task has been done this episode; in a walk with a kerb's slab,
    /// whether both feet have been up on it, upright.
    pub fn climbed(&self) -> bool {
        self.climbed
    }

    /// This walking episode's kerb's slab, if it has one.
    pub fn kerb(&self) -> Option<Kerb> {
        self.kerb
    }

    /// This walking episode's slope, if it has one (D-186's addition).
    pub fn slope(&self) -> Option<Slope> {
        self.slope
    }

    /// The static bodies: the floor first, then the step if there is one.
    pub fn ground(&self) -> &[BodyId] {
        &self.ground
    }

    /// `step`, capturing every physics tick into `rec`.
    pub fn step_recording(&mut self, action: &[f32], rec: &mut crate::replay::Recorder) -> Step {
        self.step_with(action, Some(rec))
    }

    pub fn obs_len(&self) -> usize {
        self.mode.obs_len()
            + if self.task == Task::Bite {
                crate::bite::TARGET_OBS
            } else {
                0
            }
    }

    /// The bite task's target this episode (D-185).
    pub fn bite_scene(&self) -> Option<&crate::bite::Scene> {
        self.bite.as_ref()
    }

    pub const fn act_len(&self) -> usize {
        ACT_LEN
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A crawl on a body with no legs: it starts on the floor, lying still on what is left
    /// (the cut legs touch nothing, so nothing holds the hips up), and lying there is no
    /// fall: the episode runs its ten seconds.
    #[test]
    fn a_legless_crawl_lies_on_what_is_left_and_runs_its_time() {
        let mut spec = h::Spec::capsule();
        spec.cut(&["thigh_l", "shin_l", "foot_l", "thigh_r", "shin_r", "foot_r"])
            .unwrap();
        let mut env = Env::new(3, Task::Crawl, 2);
        env.set_body(std::sync::Arc::new(spec));
        let zero = vec![0.0; ACT_LEN];
        let mut ticks = 0;
        loop {
            let s = env.step(&zero);
            ticks += 2;
            assert!(s.reward.is_finite());
            if s.done {
                break;
            }
        }
        assert_eq!(ticks, EPISODE_TICKS);
        let state = State::read(&env.world, &env.body);
        let pelvis = state.pos[h::PELVIS];
        assert!(pelvis.is_finite());
        // The pelvis capsule's radius is 0.12: resting on it, or on the torso beside it.
        assert!(pelvis.y < 0.3, "pelvis at {pelvis}");
        assert!(
            env.went().abs() < 0.5,
            "slid {} m doing nothing",
            env.went()
        );
    }

    /// Getting up starts toppled: the pelvis low or the chest over, and nothing counted as
    /// on their feet; a fall there does not end the episode.
    #[test]
    fn getting_up_starts_fallen() {
        let mut env = Env::new(11, Task::GetUp, 2);
        let state = State::read(&env.world, &env.body);
        let (tall, up) = env.posture(&state);
        assert!(
            tall < FALLEN_HEIGHT || up < FALLEN_UP,
            "toppled: tall {tall:.2}, up {up:.2}"
        );
        assert!(env.got_up().is_none());
        let s = env.step(&vec![0.0; ACT_LEN]);
        assert!(!s.done, "a fallen start is not the end");
    }

    /// A get-up whose clip starts on the floor starts the body laid as the clip is: on its
    /// side here, resting on the floor, every part above it, and the same twice on a seed.
    #[test]
    fn a_floor_clip_lays_the_body_down() {
        let clip = Clip::Data(std::sync::Arc::new(crate::motion::DataClip {
            name: "side".into(),
            // The stand's pose, arms down: a T-pose on its side props itself on an arm.
            frames: vec![Clip::Stand.pose(0.0, 0.0); 2],
            rate: 1.0,
            speed: 0.0,
            cyclic: false,
            lie: Some(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
            root: None,
            turn: None,
            travel: None,
            warm: true,
        }));
        let mut env = Env::new(11, Task::GetUp, 2);
        env.set_mode(Mode::Track);
        env.set_clip(clip.clone());
        let state = State::read(&env.world, &env.body);
        let (tall, up) = env.posture(&state);
        assert!(up < FALLEN_UP, "on its side: up {up:.2}");
        assert!(tall < FALLEN_HEIGHT, "on the floor: tall {tall:.2}");
        let lowest = state.pos.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        assert!(
            lowest > 0.0 && lowest < 0.3,
            "resting on the floor: lowest centre {lowest:.2}"
        );
        let speed = state.vel.iter().map(|v| v.length()).fold(0.0, f32::max);
        assert!(speed < 0.5, "at rest: {speed:.2} m/s");
        let mut again = Env::new(11, Task::GetUp, 2);
        again.set_mode(Mode::Track);
        again.set_clip(clip);
        assert_eq!(env.observe(), again.observe());
        let s = env.step(&vec![0.0; ACT_LEN]);
        assert!(!s.done);
    }
    use crate::learn::OBS_LEN;

    #[test]
    fn the_env_is_the_same_world_twice() {
        let mut a = Env::new(7, Task::Stand, 2);
        let mut b = Env::new(7, Task::Stand, 2);
        let obs = a.reset(7);
        assert_eq!(obs.len(), OBS_LEN);
        assert_eq!(obs, b.reset(7));
        let act: Vec<f32> = (0..ACT_LEN)
            .map(|i| ((i * 7) % 5) as f32 / 5.0 - 0.4)
            .collect();
        for _ in 0..60 {
            let sa = a.step(&act);
            let sb = b.step(&act);
            assert_eq!(sa.obs, sb.obs);
            assert_eq!(sa.reward, sb.reward);
            assert!(sa.obs.iter().all(|v| v.is_finite()));
        }
    }

    /// With the zero action (the bind pose for the trunk, mid-range hips and knees) the body
    /// is up for a while at least, and the feet report the floor.
    #[test]
    fn at_rest_the_body_stands_a_while() {
        let mut env = Env::new(3, Task::Stand, 2);
        let obs = env.observe();
        let feet = &obs[10 + 6 * learn::JOINTS..10 + 6 * learn::JOINTS + 4];
        assert!(feet[0] > 0.5 && feet[2] > 0.5, "soles touching {feet:?}");
        assert!(feet[1] < 0.02 && feet[3] < 0.02, "sole heights {feet:?}");
        let probes = &obs[OBS_LEN - 2 - 4..OBS_LEN - 2];
        assert!(
            probes.iter().all(|p| (p - h::PELVIS_HEIGHT).abs() < 0.05),
            "probes {probes:?}"
        );
        // The bind pose is not a balanced one, so the zero action falls eventually; a
        // standing-height crouch under it holds a second.
        let zero = vec![0.0; ACT_LEN];
        let mut sum = 0.0;
        for _ in 0..15 {
            let s = env.step(&zero);
            assert!(!s.done, "fell inside half a second");
            sum += s.reward;
        }
        assert!(sum > 10.0, "reward over half a second {sum}");
    }

    /// Tracking: the observation grows by the tracker's numbers, the zero correction is the
    /// clip itself, and the walk's phase moves.
    #[test]
    fn tracking_follows_the_clip() {
        let mut env = Env::new(5, Task::Walk, 2);
        env.set_mode(Mode::Track);
        let obs = env.observe();
        assert_eq!(obs.len(), crate::motion::TRACK_OBS_LEN);
        assert_eq!(env.obs_len(), obs.len());
        let phase0 = obs[OBS_LEN].atan2(obs[OBS_LEN + 1]);
        let zero = vec![0.0; ACT_LEN];
        let s = env.step(&zero);
        let phase1 = s.obs[OBS_LEN].atan2(s.obs[OBS_LEN + 1]);
        assert!((phase1 - phase0).abs() > 1e-4, "the phase did not move");
        // The last correction is reported back.
        let mut d = zero.clone();
        d[3] = 0.7;
        let s = env.step(&d);
        assert!((s.obs[OBS_LEN + 3 + 3] - 0.7).abs() < 1e-6);
        // Standing under the stand clip with no correction holds a while and tracks closely.
        let mut env = Env::new(5, Task::Stand, 2);
        env.set_mode(Mode::Track);
        for _ in 0..30 {
            let s = env.step(&zero);
            assert!(!s.done);
        }
        assert!(env.pose_error() < 0.05, "pose error {}", env.pose_error());
        // A reset keeps the mode.
        env.reset(6);
        assert_eq!(env.mode(), Mode::Track);
        assert_eq!(env.observe().len(), crate::motion::TRACK_OBS_LEN);
    }

    #[test]
    fn the_climb_sees_the_step() {
        let env = Env::with_step(1, 2, STEP_HEIGHT);
        assert_eq!(env.step_height(), STEP_HEIGHT);
        let drawn = Env::new(1, Task::Climb, 2).step_height();
        assert!((STEP_MIN..=STEP_HEIGHT).contains(&drawn), "{drawn}");
        let obs = env.observe();
        let probes = &obs[OBS_LEN - 2 - 4..OBS_LEN - 2];
        // 0.25 m ahead is the floor, from 0.5 m the step.
        assert!((probes[0] - h::PELVIS_HEIGHT).abs() < 0.05, "{probes:?}");
        assert!(
            (probes[1] - (h::PELVIS_HEIGHT - STEP_HEIGHT)).abs() < 0.05,
            "{probes:?}"
        );
        // The wish is forward in the heading frame, give or take the nudge's yaw.
        let wish = &obs[OBS_LEN - 2..];
        assert!(
            wish[0].abs() < 0.1 && (wish[1] - 1.0).abs() < 0.05,
            "{wish:?}"
        );
    }
}
