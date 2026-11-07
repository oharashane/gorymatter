//! Reference motion for the learned body: where the joints want to be, as a person's would,
//! for a policy to balance around. The owner (2026-10-24): standing, walking and stepping
//! need "human-like influence"; "some animation around this is okay", but "fully physical is
//! paramount". So a clip is a pose per moment in the body's own action space, nothing more:
//! the motors are aimed at it (or near it, by a policy's correction), and the body moves
//! only as torque and contact let it. No root is moved, no foot is planted by hand; a clip
//! that the body cannot follow is a body on the floor.
//!
//! Two clips are procedural: a stand (arms hanging, otherwise the bind pose) and a walk, a
//! gait cycle of hip swing, knee flexion in the swing, push-off at the ankle, a counter-swing
//! of the arms and a slight forward lean, with human amplitudes. A recorded clip
//! (`DataClip`, a GMCL file written by `train/retarget.py` from motion capture) slots in
//! behind the same `Clip::pose`: frames of radians per action axis, turned into the
//! action's units with the body's own bounds here, so a pose the body cannot reach is
//! clamped to what it can. `LAB_CLIP=path` makes a recorded clip the walk's reference for
//! the process (training, measuring); `Env::set_clip` sets one explicitly.
//!
//! `Tracker` carries a clip through time for one body: the phase, the warm-up from standing
//! (the first `WARMUP` seconds scale the gait in from nothing, so an episode may start at
//! any phase), the policy's last correction, and the combination of the two.

use std::f32::consts::TAU;
use std::sync::{Arc, OnceLock};

use glam::Quat;

use crate::humanoid::{self as h, JointKind};
use crate::learn::{ACT_LEN, OBS_LEN};

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Clip {
    #[default]
    Stand,
    Walk,
    Data(Arc<DataClip>),
}

/// A recorded clip: frames in the action's units at `rate` a second. Cyclic clips loop (a
/// gait); the rest play once and hold their last frame.
#[derive(Debug)]
pub struct DataClip {
    pub name: String,
    pub frames: Vec<Vec<f32>>,
    pub rate: f32,
    pub speed: f32,
    pub cyclic: bool,
    /// How the pelvis lies in the world as the clip starts (a get-up from the floor: face
    /// down, on a side), for an episode to start the body in; none for a clip that starts
    /// upright. The heading in it is the capture's and means nothing.
    pub lie: Option<Quat>,
    /// Where the capture's pelvis was, frame by frame: its height as a share of the
    /// clip's last frame (a get-up ends standing) and how far its up points up (the up
    /// vector's world Y). A get-up pays for matching them; the joints alone cannot say
    /// whether the body knelt or stood.
    pub root: Option<Vec<[f32; 2]>>,
    /// How the capture's pelvis was turned in the world, frame by frame (`root 2`), for
    /// training to start an episode anywhere in the rise posed as the capture was then.
    pub turn: Option<Vec<Quat>>,
    /// Where the capture's pelvis went over the floor, metres (x, z) from its first frame
    /// (`root 3`), in the same world as `turn`: a crawl's travel, for a preview.
    pub travel: Option<Vec<[f32; 2]>>,
    /// Scaled in over the tracker's first `WARMUP` seconds (`warm 0` in the header: no, the
    /// clip is tracked at full amplitude from its first frame; D-108's step up starts from a
    /// stand, and scaled in its step would come at nine tenths of its height).
    pub warm: bool,
}

impl PartialEq for DataClip {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.frames.len() == other.frames.len()
    }
}

impl DataClip {
    /// Reads a GMCL file: a header line `gmcl 1 name N frames F rate R speed S cyclic C`
    /// and F lines of `ACT_LEN` radians in `learn::joint_angles`' order.
    pub fn load(path: impl AsRef<std::path::Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut clip = Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        // Named by its path under the repo when it is there, so a policy can find it again.
        if let Ok(rel) = path.canonicalize().and_then(|p| {
            Ok(p.strip_prefix(repo_root().canonicalize()?)
                .map(|r| r.to_path_buf()))
        }) {
            if let Ok(rel) = rel {
                clip.name = rel.to_string_lossy().replace('\\', "/");
            }
        }
        Ok(clip)
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        let header = lines.next().ok_or("empty")?;
        let words: Vec<&str> = header.split_whitespace().collect();
        if words.first() != Some(&"gmcl") || words.get(1) != Some(&"1") {
            return Err("not a gmcl 1 file".into());
        }
        let field = |key: &str| -> Result<&str, String> {
            words
                .iter()
                .position(|w| *w == key)
                .and_then(|i| words.get(i + 1).copied())
                .ok_or_else(|| format!("header lacks {key}"))
        };
        let num = |key: &str| -> Result<f32, String> {
            field(key)?.parse::<f32>().map_err(|_| format!("bad {key}"))
        };
        let name = field("name")?.to_string();
        let count = num("frames")? as usize;
        let rate = num("rate")?;
        let speed = num("speed")?;
        let cyclic = num("cyclic")? != 0.0;
        let warm = field("warm").map_or(true, |w| w != "0");
        let lie = match words.iter().position(|w| *w == "lie") {
            Some(i) => {
                let q: Vec<f32> = words[i + 1..]
                    .iter()
                    .take(4)
                    .map(|w| w.parse::<f32>().map_err(|_| "bad lie".to_string()))
                    .collect::<Result<_, _>>()?;
                if q.len() != 4 {
                    return Err("lie wants four numbers".into());
                }
                Some(Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize())
            }
            None => None,
        };
        // `root 1`: two numbers more a frame, the pelvis's height and up; `root 2`: those
        // and its rotation's quaternion; `root 3`: those and its travel, x and z.
        let extra = match field("root") {
            Ok("1") => 2,
            Ok("2") => 6,
            Ok("3") => 8,
            Ok(_) => return Err("root is 1, 2 or 3".into()),
            Err(_) => 0,
        };
        let has_root = extra > 0;
        let width = ACT_LEN + extra;
        let mut root = Vec::new();
        let mut turn = Vec::new();
        let mut travel = Vec::new();
        let bounds = axis_bounds();
        let mut frames = Vec::with_capacity(count);
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            let radians: Vec<f32> = line
                .split_whitespace()
                .map(|w| w.parse::<f32>().map_err(|_| format!("bad number {w}")))
                .collect::<Result<_, _>>()?;
            if radians.len() != width {
                return Err(format!("a frame of {} numbers, not {width}", radians.len()));
            }
            if has_root {
                root.push([radians[ACT_LEN], radians[ACT_LEN + 1]]);
            }
            if extra >= 6 {
                let q = &radians[ACT_LEN + 2..ACT_LEN + 6];
                turn.push(Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize());
            }
            if extra == 8 {
                travel.push([radians[ACT_LEN + 6], radians[ACT_LEN + 7]]);
            }
            frames.push(
                radians[..ACT_LEN]
                    .iter()
                    .zip(&bounds)
                    .map(|(r, b)| unspan(*r, *b))
                    .collect(),
            );
        }
        if frames.len() != count || frames.is_empty() {
            return Err(format!("{} frames, header says {count}", frames.len()));
        }
        if rate <= 0.0 {
            return Err("rate must be positive".into());
        }
        Ok(Self {
            name,
            frames,
            rate,
            speed,
            cyclic,
            lie,
            root: has_root.then_some(root),
            turn: (extra >= 6).then_some(turn),
            travel: (extra == 8).then_some(travel),
            warm,
        })
    }

    /// Seconds the clip lasts (one cycle, for a cyclic clip).
    pub fn duration(&self) -> f32 {
        self.frames.len() as f32 / self.rate
    }

    /// The capture's pelvis at `phase`: its height against the clip's end and its up's Y.
    pub fn root_at(&self, phase: f32) -> Option<[f32; 2]> {
        let root = self.root.as_ref()?;
        let (i, j, f) = self.span(phase);
        Some([
            root[i][0] + (root[j][0] - root[i][0]) * f,
            root[i][1] + (root[j][1] - root[i][1]) * f,
        ])
    }

    /// How the capture's pelvis was turned at `phase`.
    pub fn turn_at(&self, phase: f32) -> Option<Quat> {
        let turn = self.turn.as_ref()?;
        let (i, j, f) = self.span(phase);
        Some(turn[i].slerp(turn[j], f))
    }

    /// Where the capture's pelvis had gone over the floor at `phase`, metres (x, z).
    pub fn travel_at(&self, phase: f32) -> Option<[f32; 2]> {
        let travel = self.travel.as_ref()?;
        let (i, j, f) = self.span(phase);
        Some([
            travel[i][0] + (travel[j][0] - travel[i][0]) * f,
            travel[i][1] + (travel[j][1] - travel[i][1]) * f,
        ])
    }

    /// The two frames either side of `phase` and how far between them.
    fn span(&self, phase: f32) -> (usize, usize, f32) {
        let n = self.frames.len();
        let (t, wrap) = if self.cyclic {
            (phase.rem_euclid(1.0) * n as f32, true)
        } else {
            (phase.clamp(0.0, 1.0) * (n - 1) as f32, false)
        };
        let i = (t.floor() as usize).min(n - 1);
        let f = t - i as f32;
        let j = if wrap {
            (i + 1) % n
        } else {
            (i + 1).min(n - 1)
        };
        (i, j, f)
    }

    /// The frame at `phase` (cycles), interpolated.
    fn at(&self, phase: f32) -> Vec<f32> {
        let n = self.frames.len();
        let (t, wrap) = if self.cyclic {
            (phase.rem_euclid(1.0) * n as f32, true)
        } else {
            (phase.clamp(0.0, 1.0) * (n - 1) as f32, false)
        };
        let i = (t.floor() as usize).min(n - 1);
        let f = t - i as f32;
        let j = if wrap {
            (i + 1) % n
        } else {
            (i + 1).min(n - 1)
        };
        self.frames[i]
            .iter()
            .zip(&self.frames[j])
            .map(|(a, b)| a + (b - a) * f)
            .collect()
    }
}

/// The bounds of every action axis in order (`learn::reference_angles`' scaling).
pub fn axis_bounds() -> Vec<(f32, f32)> {
    let mut out = Vec::with_capacity(ACT_LEN);
    for i in 1..h::PART_COUNT {
        match h::joint_kind(i).expect("a jointed part") {
            JointKind::Hinge { min, max, .. } => out.push((min, max)),
            JointKind::Free { bounds } => out.extend_from_slice(&bounds),
        }
    }
    out
}

/// The clip given to this process, if any: the one `LAB_CLIP` names. Read once; a file
/// that will not load is reported on stderr and counts as none given.
pub fn given_clip() -> Option<Clip> {
    static CLIP: OnceLock<Option<Arc<DataClip>>> = OnceLock::new();
    CLIP.get_or_init(|| {
        let path = std::env::var("LAB_CLIP").ok()?;
        match DataClip::load(&path) {
            Ok(c) => Some(Arc::new(c)),
            Err(e) => {
                eprintln!("LAB_CLIP: {e}; using the task's own clip");
                None
            }
        }
    })
    .clone()
    .map(Clip::Data)
}

/// The walk's reference for this process: the clip given, or the procedural walk.
pub fn default_walk() -> Clip {
    given_clip().unwrap_or(Clip::Walk)
}

/// How far from the reference a correction may reach, as a share of each joint's range in
/// the action's units: the default; a tracker carries its own (`Tracker::share`, a policy's
/// `share`, `LAB_SHARE` for a training process).
pub const SHARE: f32 = 0.5;

/// The share for this process: `LAB_SHARE`, or `SHARE`.
pub fn default_share() -> f32 {
    static S: OnceLock<f32> = OnceLock::new();
    *S.get_or_init(|| {
        std::env::var("LAB_SHARE")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .filter(|k: &f32| (0.0..=1.0).contains(k))
            .unwrap_or(SHARE)
    })
}

/// Where the repo's files are, for clip names that are paths.
pub fn repo_root() -> std::path::PathBuf {
    // (a release runs from its own copy of the files it reads: `GORYMATTER_ROOT`, D-33)
    match std::env::var_os("GORYMATTER_ROOT") {
        Some(root) if !root.is_empty() => std::path::PathBuf::from(root),
        _ => std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
    }
}
/// Seconds over which a gait scales in from standing.
pub const WARMUP: f32 = 1.0;
/// What the tracker adds to the observation: the phase as sine and cosine, the gait's
/// amplitude, and the last correction.
pub const EXTRA: usize = 3 + ACT_LEN;
pub const TRACK_OBS_LEN: usize = OBS_LEN + EXTRA;

/// The walk's numbers: cycles a second, hip swing, knee flexion in the swing, push-off and
/// toe clearance at the ankle, arm swing, lean, radians.
const WALK_HZ: f32 = 0.9;
const WALK_SPEED: f32 = 1.0;
const HIP_SWING: f32 = 0.35;
const HIP_BIAS: f32 = 0.1;
const KNEE_SWING: f32 = 1.0;
const KNEE_REST: f32 = 0.08;
const PUSH_OFF: f32 = 0.35;
const TOE_CLEAR: f32 = 0.15;
const ARM_SWING: f32 = 0.35;
const LEAN: f32 = 0.1;
/// Arms hanging: how far down from the T-pose, and the elbow's rest bend.
const ARM_HANG: f32 = 1.4;
const ELBOW_REST: f32 = 0.35;

impl Clip {
    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Clip::Stand),
            1 => Some(Clip::Walk),
            _ => None,
        }
    }

    /// Cycles a second: a gait's cadence, or a once-through clip's 1 over its length.
    pub fn frequency(&self) -> f32 {
        match self {
            Clip::Stand => 0.0,
            Clip::Walk => WALK_HZ,
            Clip::Data(d) => 1.0 / d.duration(),
        }
    }

    /// Whether the phase wraps (a gait) or holds at 1 (a clip played once).
    pub fn cyclic(&self) -> bool {
        match self {
            Clip::Stand | Clip::Walk => true,
            Clip::Data(d) => d.cyclic,
        }
    }

    /// The forward speed the clip is meant to make, m/s.
    pub fn speed(&self) -> f32 {
        match self {
            Clip::Stand => 0.0,
            Clip::Walk => WALK_SPEED,
            Clip::Data(d) => d.speed,
        }
    }

    /// How the pelvis lies as the clip starts, for a clip that starts on the floor.
    /// Whether the tracker scales this clip in over `WARMUP` (all but a `warm 0` clip).
    pub fn warms(&self) -> bool {
        match self {
            Clip::Data(d) => d.warm,
            _ => true,
        }
    }

    pub fn lie(&self) -> Option<Quat> {
        match self {
            Clip::Data(d) => d.lie,
            _ => None,
        }
    }

    /// How the pelvis was turned at `phase`, for a clip that carries it.
    pub fn turn_at(&self, phase: f32) -> Option<Quat> {
        match self {
            Clip::Data(d) => d.turn_at(phase),
            _ => None,
        }
    }

    /// Where the pelvis had gone over the floor at `phase`, for a clip that carries it.
    pub fn travel_at(&self, phase: f32) -> Option<[f32; 2]> {
        match self {
            Clip::Data(d) => d.travel_at(phase),
            _ => None,
        }
    }

    /// How long the clip plays once, seconds (one cycle of a gait; none for the built-ins).
    pub fn seconds(&self) -> Option<f32> {
        match self {
            Clip::Data(d) => Some(d.duration()),
            _ => None,
        }
    }

    /// A clip by the name a policy file carries: empty for none (the task's own),
    /// `procedural` for the procedural walk, `stand`, or a GMCL path under the repo.
    pub fn from_name(name: &str) -> Result<Option<Self>, String> {
        Ok(match name {
            "" => None,
            "procedural" => Some(Clip::Walk),
            "stand" => Some(Clip::Stand),
            path => Some(Clip::Data(Arc::new(DataClip::load(
                repo_root().join(path),
            )?))),
        })
    }

    /// The name a policy file carries for this clip.
    pub fn file_name(&self) -> String {
        match self {
            Clip::Stand => "stand".into(),
            Clip::Walk => "procedural".into(),
            Clip::Data(d) => d.name.clone(),
        }
    }

    /// What to call it in a report.
    pub fn name(&self) -> String {
        match self {
            Clip::Stand => "stand".into(),
            Clip::Walk => "walk (procedural)".into(),
            Clip::Data(d) => format!(
                "{} ({} frames, {:.2} s, {:.2} m/s)",
                d.name,
                d.frames.len(),
                d.duration(),
                d.speed
            ),
        }
    }

    /// The pose at `phase` (cycles, any real) with the gait at `amp` of its amplitude, in
    /// the action's units: `ACT_LEN` numbers in [-1, 1], zero the bind pose. A recorded
    /// clip at `amp` is that far from the stand toward its frame.
    pub fn pose(&self, phase: f32, amp: f32) -> Vec<f32> {
        if let Clip::Data(d) = self {
            let amp = amp.clamp(0.0, 1.0);
            let stand = Clip::Stand.pose(0.0, 0.0);
            return d
                .at(phase)
                .iter()
                .zip(&stand)
                .map(|(f, s)| (s + amp * (f - s)).clamp(-1.0, 1.0))
                .collect();
        }
        let amp = match self {
            Clip::Stand => 0.0,
            _ => amp.clamp(0.0, 1.0),
        };
        let mut pose = vec![0.0f32; ACT_LEN];
        let mut set = |part: usize, axis: usize, radians: f32| {
            let (at, kind) = slot(part);
            let bounds = match kind {
                JointKind::Hinge { min, max, .. } => (min, max),
                JointKind::Free { bounds } => bounds[axis],
            };
            pose[at + axis] = unspan(radians, bounds);
        };
        // Arms hang; the left's down is a negative turn about the chest's Z, the right's
        // positive (`learn::desired` turns each joint in its parent's frame).
        set(h::UPPER_ARM_L, 2, -ARM_HANG);
        set(h::UPPER_ARM_R, 2, ARM_HANG);
        set(h::FOREARM_L, 0, ELBOW_REST);
        set(h::FOREARM_R, 0, ELBOW_REST);
        if amp <= 0.0 {
            return pose;
        }
        let s = (TAU * phase).sin();
        // Flexion forward is a negative turn about the pelvis's X on both hips; the right
        // leg is half a cycle behind the left.
        let swing = |p: f32| (TAU * p).sin();
        let bump = |p: f32| swing(p).max(0.0).powi(2);
        for (thigh, shin, foot, offset) in [
            (h::THIGH_L, h::SHIN_L, h::FOOT_L, 0.0),
            (h::THIGH_R, h::SHIN_R, h::FOOT_R, 0.5),
        ] {
            let p = phase + offset;
            set(thigh, 0, -amp * (HIP_BIAS + HIP_SWING * swing(p)));
            // The knee bends most mid-swing, a quarter cycle after the hip is furthest back.
            set(shin, 0, -amp * (KNEE_REST + KNEE_SWING * bump(p + 0.25)));
            // Toes down at push-off, up a little through the swing.
            set(
                foot,
                0,
                amp * (PUSH_OFF * bump(p + 0.55) - TOE_CLEAR * bump(p + 0.25)),
            );
        }
        // Each arm swings with the opposite leg: forward is a negative turn about Y on the
        // left and positive on the right, which makes the same number on both.
        set(h::UPPER_ARM_L, 1, amp * ARM_SWING * s);
        set(h::UPPER_ARM_R, 1, amp * ARM_SWING * s);
        // A slight lean into the walk: forward is a positive turn about X for the trunk.
        set(h::ABDOMEN, 0, amp * LEAN);
        pose
    }
}

/// Where `part`'s joint starts in the action, and what kind it is.
pub fn slot(part: usize) -> (usize, JointKind) {
    let mut at = 0;
    for i in 1..h::PART_COUNT {
        let kind = h::joint_kind(i).expect("a jointed part");
        if i == part {
            return (at, kind);
        }
        at += match kind {
            JointKind::Hinge { .. } => 1,
            JointKind::Free { .. } => 3,
        };
    }
    panic!("part {part} has no joint")
}

/// Radians to the action's units on a joint axis with these bounds: the inverse of
/// `learn::desired`'s scaling, clamped to the range.
pub fn unspan(radians: f32, (lo, hi): (f32, f32)) -> f32 {
    let a = if radians >= 0.0 {
        if hi > 0.0 { radians / hi } else { 0.0 }
    } else if lo < 0.0 {
        -(radians / lo)
    } else {
        0.0
    };
    a.clamp(-1.0, 1.0)
}

/// A clip in motion on one body.
#[derive(Clone, Debug)]
pub struct Tracker {
    pub clip: Clip,
    /// Cycles, in [0, 1).
    pub phase: f32,
    /// Seconds since the start, for the warm-up.
    pub time: f32,
    /// The last correction given, in the action's units.
    pub last: Vec<f32>,
    /// How far a correction may reach, as a share of each joint's range.
    pub share: f32,
    /// How fast the phase runs, as a share of the clip's own rate (the steer task's
    /// commanded speed); 1 unless steered.
    pub rate: f32,
    /// How much of the clip's pose shows against the stand's: 1 the clip, 0 the stand; a
    /// steered walker fades to standing as its speed goes to zero.
    pub mix: f32,
}

impl Tracker {
    pub fn new(clip: Clip, phase: f32) -> Self {
        Self {
            clip,
            phase: phase.rem_euclid(1.0),
            time: 0.0,
            last: vec![0.0; ACT_LEN],
            share: default_share(),
            rate: 1.0,
            mix: 1.0,
        }
    }

    pub fn with_share(mut self, share: f32) -> Self {
        self.share = share.clamp(0.0, 1.0);
        self
    }

    /// The gait's amplitude now: scaled in over `WARMUP`, except for a clip that starts on
    /// the floor, whose body is laid down in its first frame and tracks it from the start.
    pub fn amp(&self) -> f32 {
        match self.clip {
            Clip::Stand => 0.0,
            _ if self.clip.lie().is_some() || !self.clip.warms() => 1.0,
            _ => (self.time / WARMUP).min(1.0),
        }
    }

    /// Where the capture's pelvis is now, for a clip that says (`DataClip::root`).
    pub fn root_reference(&self) -> Option<[f32; 2]> {
        match &self.clip {
            Clip::Data(d) => d.root_at(self.phase),
            _ => None,
        }
    }

    /// The reference pose now: the clip's, faded toward the stand by `mix`.
    pub fn reference(&self) -> Vec<f32> {
        let pose = self.clip.pose(self.phase, self.amp());
        if self.mix >= 1.0 {
            return pose;
        }
        let stand = Clip::Stand.pose(0.0, 0.0);
        pose.iter()
            .zip(&stand)
            .map(|(p, s)| s + (p - s) * self.mix.clamp(0.0, 1.0))
            .collect()
    }

    /// Adds the tracker's numbers to a base observation (`learn::observe`).
    pub fn extend(&self, obs: &mut Vec<f32>) {
        let a = TAU * self.phase;
        obs.push(a.sin());
        obs.push(a.cos());
        obs.push(self.amp());
        obs.extend_from_slice(&self.last);
    }

    /// The targets for the motors: the reference turned by `SHARE` of `delta`, and `delta`
    /// remembered for the next observation.
    pub fn combine(&mut self, delta: &[f32]) -> Vec<f32> {
        self.last.clear();
        self.last
            .extend(delta.iter().take(ACT_LEN).map(|d| d.clamp(-1.0, 1.0)));
        self.last.resize(ACT_LEN, 0.0);
        self.reference()
            .iter()
            .zip(&self.last)
            .map(|(r, d)| (r + self.share * d).clamp(-1.0, 1.0))
            .collect()
    }

    /// Time passes.
    pub fn advance(&mut self, dt: f32) {
        let phase = self.phase + self.clip.frequency() * dt * self.rate;
        self.phase = if self.clip.cyclic() {
            phase.rem_euclid(1.0)
        } else {
            phase.min(1.0)
        };
        self.time += dt;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poses_stay_in_range_and_the_stand_is_still() {
        for clip in [Clip::Stand, Clip::Walk] {
            for k in 0..50 {
                let p = clip.pose(k as f32 / 50.0, 1.0);
                assert_eq!(p.len(), ACT_LEN);
                assert!(p.iter().all(|a| (-1.0..=1.0).contains(a) && a.is_finite()));
            }
        }
        assert_eq!(Clip::Stand.pose(0.3, 1.0), Clip::Stand.pose(0.7, 0.2));
        // The walk at zero amplitude is the stand.
        assert_eq!(Clip::Walk.pose(0.3, 0.0), Clip::Stand.pose(0.0, 0.0));
        // Half a cycle apart, the legs swap: the left thigh at phase p is the right's at p + 0.5.
        let a = Clip::Walk.pose(0.1, 1.0);
        let b = Clip::Walk.pose(0.6, 1.0);
        let (l, _) = slot(h::THIGH_L);
        let (r, _) = slot(h::THIGH_R);
        assert!((a[l] - b[r]).abs() < 1e-5 && (a[r] - b[l]).abs() < 1e-5);
    }

    /// D-108: a `warm 0` clip (the step up) is tracked at full amplitude from its first
    /// frame; every other clip is scaled in over `WARMUP`.
    #[test]
    fn a_warm_0_clip_starts_at_full_amplitude() {
        let frame = vec!["0.1"; ACT_LEN].join(" ");
        let text = |warm: &str| {
            format!("gmcl 1 name x frames 2 rate 10 speed 0 cyclic 0{warm}\n{frame}\n{frame}\n")
        };
        let cold = Clip::Data(std::sync::Arc::new(
            DataClip::parse(&text(" warm 0")).unwrap(),
        ));
        let warm = Clip::Data(std::sync::Arc::new(DataClip::parse(&text("")).unwrap()));
        let (a, b) = (
            Tracker::new(cold.clone(), 0.0).amp(),
            Tracker::new(warm.clone(), 0.0).amp(),
        );
        println!("amplitude at the first tick: warm 0 {a}, the rest {b}");
        assert_eq!(a, 1.0);
        assert_eq!(b, 0.0);
        assert!(!cold.warms() && warm.warms());
    }

    #[test]
    fn a_recorded_clip_parses_interpolates_and_holds_or_wraps() {
        let bounds = axis_bounds();
        let mut text = String::from("gmcl 1 name test frames 3 rate 3 speed 1.5 cyclic 1\n");
        for k in 0..3 {
            let row: Vec<String> = bounds
                .iter()
                .map(|(lo, hi)| format!("{}", if k == 1 { *hi } else { *lo * 0.5 }))
                .collect();
            text.push_str(&row.join(" "));
            text.push('\n');
        }
        let clip = DataClip::parse(&text).expect("a clip");
        assert_eq!(clip.frames.len(), 3);
        assert!((clip.duration() - 1.0).abs() < 1e-6);
        // Frame 1 is every axis at its high bound, frames 0 and 2 half way to the low one,
        // in the action's units (a knee's high bound is 0, an elbow's low one).
        for (k, b) in bounds.iter().enumerate() {
            assert!((clip.frames[1][k] - unspan(b.1, *b)).abs() < 1e-6);
            assert!((clip.frames[0][k] - unspan(b.0 * 0.5, *b)).abs() < 1e-6);
        }
        let (f0, f1) = (clip.frames[0].clone(), clip.frames[1].clone());
        let c = Clip::Data(std::sync::Arc::new(clip));
        assert!((c.frequency() - 1.0).abs() < 1e-6 && (c.speed() - 1.5).abs() < 1e-6);
        // Half way from frame 0 to frame 1 at full amplitude.
        let mid = c.pose(1.0 / 6.0, 1.0);
        let stand = Clip::Stand.pose(0.0, 0.0);
        for (k, m) in mid.iter().enumerate() {
            let want = ((f0[k] + f1[k]) / 2.0).clamp(-1.0, 1.0);
            assert!((m - want).abs() < 1e-5, "axis {k}: {m} against {want}");
        }
        // Zero amplitude is the stand.
        assert_eq!(c.pose(0.3, 0.0), stand);
        // Cyclic wraps; a once-through clip holds its last frame.
        let mut t = Tracker::new(c.clone(), 0.9);
        t.advance(0.5);
        assert!((t.phase - 0.4).abs() < 1e-5);
        let once = match &c {
            Clip::Data(d) => Clip::Data(std::sync::Arc::new(DataClip {
                name: "once".into(),
                frames: d.frames.clone(),
                rate: d.rate,
                speed: 0.0,
                cyclic: false,
                lie: None,
                root: None,
                turn: None,
                travel: None,
                warm: true,
            })),
            _ => unreachable!(),
        };
        let mut t = Tracker::new(once.clone(), 0.9);
        t.advance(0.5);
        assert_eq!(t.phase, 1.0);
        assert_eq!(once.pose(1.0, 1.0), once.pose(7.0, 1.0));
        assert!(DataClip::parse("gmpl 1").is_err());
        // A floor clip's pelvis columns: read, interpolated, and not taken for joints.
        let zeros = vec!["0"; ACT_LEN].join(" ");
        let text = format!(
            "gmcl 1 name up frames 2 rate 1 speed 0 cyclic 0 lie 0 0 0 1 root 1\n{zeros} 0.2 0.0\n{zeros} 1.0 1.0\n"
        );
        let up = DataClip::parse(&text).expect("a floor clip");
        assert_eq!(up.frames[0].len(), ACT_LEN);
        let mid = up.root_at(0.5).expect("pelvis columns");
        assert!((mid[0] - 0.6).abs() < 1e-5 && (mid[1] - 0.5).abs() < 1e-5);
        assert!(DataClip::parse(&text.replace(" 1.0 1.0", " 1.0")).is_err());
        assert!(up.turn.is_none());
        // `root 2` adds the pelvis's rotation, interpolated the short way.
        let text = format!(
            "gmcl 1 name up frames 2 rate 1 speed 0 cyclic 0 lie 0 0 0 1 root 2\n{zeros} 0.2 0.0 0 0 0 1\n{zeros} 1.0 1.0 0 0 0.7071 0.7071\n"
        );
        let up = DataClip::parse(&text).expect("a floor clip with turns");
        let mid = up.turn_at(0.5).expect("turn columns");
        assert!(mid.angle_between(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)) < 1e-3);
    }

    #[test]
    fn unspan_inverts_the_span() {
        let bounds = (-1.92f32, 0.26f32);
        for x in [-1.5f32, -0.2, 0.0, 0.1, 0.26] {
            let a = unspan(x, bounds);
            let back = if a >= 0.0 {
                a * bounds.1
            } else {
                -a * bounds.0
            };
            assert!((back - x).abs() < 1e-5, "{x} -> {a} -> {back}");
        }
        assert_eq!(unspan(5.0, bounds), 1.0);
        assert_eq!(unspan(-5.0, bounds), -1.0);
    }

    #[test]
    fn the_tracker_walks_the_phase_and_warms_up() {
        let mut t = Tracker::new(Clip::Walk, 0.9);
        assert_eq!(t.amp(), 0.0);
        t.advance(0.5);
        assert!((t.amp() - 0.5).abs() < 1e-6);
        assert!((t.phase - (0.9f32 + 0.45).rem_euclid(1.0)).abs() < 1e-5);
        let out = t.combine(&vec![1.0; ACT_LEN]);
        let r = t.reference();
        for (o, r) in out.iter().zip(&r) {
            assert!((o - (r + SHARE).min(1.0)).abs() < 1e-6);
        }
        let mut obs = vec![0.0; OBS_LEN];
        t.extend(&mut obs);
        assert_eq!(obs.len(), TRACK_OBS_LEN);
    }
}
