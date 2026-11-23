//! The black robots' walk (D-183): a hand-written controller, no learning. Every tick it picks
//! each part's orientation in the world and aims the joint motors at the rotations between them
//! (`control::drive`), as the standing controller does; what moves the body is those motors,
//! the ground and gravity (D-03: a controller that picks joint targets is physics).
//!
//! The owner (2026-11-14): "zero flailing, controlled, still physical (lifts a leg to get onto a
//! step)", "slow, diligent, tough and stable, 'opposite of the zombies'", "robots never run".
//!
//! How it walks:
//! - **Steps on a clock.** Each step lasts `Style::step` seconds: both feet down for the first
//!   `Style::double` of it while the weight goes over to the new stance foot, then the other foot
//!   swings. A step ends when the swinging foot is down (its sole within 2 cm of the ground under
//!   it, no longer falling) after half its swing, or a little after its time.
//! - **Where the foot goes** (Raibert's rule forward, the capture point sideways): ahead of where
//!   the centre of mass will be at touchdown by half a step at the speed asked, plus a share of
//!   any speed it has over or under that; out to the side by half the stance width plus what its
//!   sideways speed would carry it. A foot never lands across a kerb's edge: the spot is moved
//!   along until heel and toe stand on one level (`settle`).
//! - **How the foot gets there.** The ankle follows a path from where it lifted to the spot,
//!   flat-footed, its yaw turning with it; it rises first by `Style::lift` over the highest ground
//!   on the way (a kerb, a bar), and comes down last, so it steps up onto a kerb and over a low
//!   obstacle rather than into it. On gentle ground (`GENTLE`, a hill) the foot is pitched and
//!   rolled flat to it, swinging and standing. The leg's hip, knee and abduction come from the ankle's place
//!   by the two-segment leg's geometry, aimed against the pelvis as it actually is, so the foot
//!   lands where it was sent whatever the trunk is doing.
//! - **What holds it up.** The pelvis is asked to be level, facing between the feet, its hips at
//!   `Style::height` over the stance ankle, and pushed along by a share of the speed it lacks; the
//!   standing leg's joints are aimed at the shape that puts the pelvis there over the foot as it
//!   stands, so the stance hip rights the trunk, the knee holds the height and the ankle pushes. A
//!   foot whose ankle would bend past its range rises on its toes. Standing, the pelvis is moved to
//!   keep the centre of mass over the middle of the feet (the ankle strategy).
//! - **The rest is held**: the trunk at a set lean, the head level (or scanning), the arms where
//!   the style puts them, swinging only as far as it says.

use glam::{Quat, Vec3};
use oxijolt::*;

use crate::control::{self, Leg};
use crate::humanoid::{self as h, Body, State};

/// How a robot walks: one set of these is one of the walks the owner chooses between.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub name: &'static str,
    /// Its pace on the flat, m/s.
    pub speed: f32,
    /// Seconds a step.
    pub step: f32,
    /// The share of a step with both feet down.
    pub double: f32,
    /// How high the swinging foot clears its way, m.
    pub lift: f32,
    /// The swing's shape: 2 an arc, higher a lift, carry and drop.
    pub boxy: f32,
    /// The hip joints over the stance ankle, m (the legs are 0.94 m straight).
    pub height: f32,
    /// Half the feet's spacing, m.
    pub width: f32,
    /// The trunk's forward lean, rad.
    pub lean: f32,
    /// The arms: their swing each way, their rest forward (negative: behind), how far they hang
    /// from the T (pi/2 straight down) and the elbows' bend, rad.
    pub arm_swing: f32,
    pub arm_fwd: f32,
    pub arm_hang: f32,
    pub elbow: f32,
    /// The head: its scan each way, the scan's period (s), its pitch down, rad.
    pub scan: f32,
    pub scan_period: f32,
    pub head_pitch: f32,
    /// How far the feet may turn a step, rad.
    pub turn_step: f32,
    /// The pelvis's own forward pitch, rad (the walks' 0: held level; the run leans its hips into
    /// it too, so the balance assist does not hold the whole body back, D-197's addition, robotrun).
    pub pitch: f32,
    /// Turning, its pace cut to this share of the command's with the way 1 rad or more off its
    /// feet (1: never; the walks'), and on rough ground ahead (a kerb, a step, a bar within
    /// `ROUGH_AHEAD` m along the way) to `rough_pace` m/s at most (0: never; the walks'). The run
    /// slows into turns and to kerbs as a machine would (D-197's addition, robotrun).
    pub turn_slow: f32,
    pub rough_pace: f32,
}

impl Style {
    /// The walks to choose from (D-183).
    pub const ALL: [Style; 5] = [
        Style::MARCH,
        Style::GLIDE,
        Style::STOMP,
        Style::CAUTIOUS,
        Style::PATROL,
    ];

    /// Upright, knees lifted in a box step, arms swinging a little and stiffly.
    pub const MARCH: Style = Style {
        name: "march",
        speed: 1.2,
        step: 0.5,
        double: 0.2,
        lift: 0.11,
        boxy: 5.0,
        height: 0.86,
        width: 0.07,
        lean: 0.03,
        arm_swing: 0.18,
        arm_fwd: 0.0,
        arm_hang: 1.42,
        elbow: 0.3,
        scan: 0.0,
        scan_period: 1.0,
        head_pitch: 0.04,
        turn_step: 0.45,
        pitch: 0.0,
        turn_slow: 1.0,
        rough_pace: 0.0,
    };

    /// Knees bent, the feet skimming the ground, the arms still at its sides: the pelvis runs level.
    pub const GLIDE: Style = Style {
        name: "glide",
        speed: 1.3,
        step: 0.46,
        double: 0.18,
        lift: 0.05,
        boxy: 2.0,
        height: 0.83,
        width: 0.07,
        lean: 0.06,
        arm_swing: 0.0,
        arm_fwd: 0.05,
        arm_hang: 1.45,
        elbow: 0.15,
        scan: 0.0,
        scan_period: 1.0,
        head_pitch: 0.0,
        turn_step: 0.45,
        pitch: 0.0,
        turn_slow: 1.0,
        rough_pace: 0.0,
    };

    /// Slow, long and heavy: each foot lifted high and put down flat, the arms bent forward.
    pub const STOMP: Style = Style {
        name: "stomp",
        speed: 1.0,
        step: 0.62,
        double: 0.24,
        lift: 0.15,
        boxy: 8.0,
        height: 0.85,
        width: 0.08,
        lean: 0.08,
        arm_swing: 0.06,
        arm_fwd: 0.15,
        arm_hang: 1.3,
        elbow: 0.7,
        scan: 0.0,
        scan_period: 1.0,
        head_pitch: 0.08,
        turn_step: 0.4,
        pitch: 0.0,
        turn_slow: 1.0,
        rough_pace: 0.0,
    };

    /// Short careful steps, long on both feet, looking down and about, the arms a little out.
    pub const CAUTIOUS: Style = Style {
        name: "cautious",
        speed: 1.0,
        step: 0.5,
        double: 0.3,
        lift: 0.09,
        boxy: 3.0,
        height: 0.85,
        width: 0.075,
        lean: 0.04,
        arm_swing: 0.0,
        arm_fwd: 0.2,
        arm_hang: 1.2,
        elbow: 0.55,
        scan: 0.35,
        scan_period: 3.0,
        head_pitch: 0.28,
        turn_step: 0.35,
        pitch: 0.0,
        turn_slow: 1.0,
        rough_pace: 0.0,
    };

    /// A steady patrol: the hands behind its back, the head turning slowly side to side.
    pub const PATROL: Style = Style {
        name: "patrol",
        speed: 1.3,
        step: 0.52,
        double: 0.18,
        lift: 0.08,
        boxy: 3.0,
        height: 0.86,
        width: 0.07,
        lean: 0.0,
        arm_swing: 0.0,
        arm_fwd: -0.45,
        arm_hang: 1.5,
        elbow: 1.3,
        scan: 0.7,
        scan_period: 6.0,
        head_pitch: 0.05,
        turn_step: 0.45,
        pitch: 0.0,
        turn_slow: 1.0,
        rough_pace: 0.0,
    };

    /// A run (D-189's addition, termination only): march's body with shorter, quicker steps, little
    /// time on both feet, the trunk leaning into it and the arms pumping. Its constants are march's
    /// tune's; tried, not searched.
    pub const RUN: Style = Style {
        name: "run",
        speed: 2.5,
        step: 0.30,
        double: 0.08,
        lift: 0.12,
        boxy: 3.0,
        height: 0.80,
        width: 0.07,
        lean: 0.25,
        arm_swing: 0.45,
        arm_fwd: 0.05,
        arm_hang: 1.35,
        elbow: 1.1,
        scan: 0.0,
        scan_period: 1.0,
        head_pitch: 0.02,
        turn_step: 0.35,
        pitch: 0.2,
        turn_slow: 0.25,
        rough_pace: 1.0,
    };

    pub fn named(name: &str) -> Option<Style> {
        Style::ALL
            .iter()
            .chain(std::iter::once(&Style::RUN))
            .copied()
            .find(|s| s.name == name)
    }

    /// This style with `tune`'s scales applied (its step, its time on both feet, its height and
    /// its lean), as `Walker::set_tune` applies them.
    pub fn tuned(mut self, tune: &Tune) -> Style {
        self.step *= tune.step;
        self.double = (self.double * tune.double).clamp(0.05, 0.6);
        self.height += tune.height;
        self.lean += tune.lean;
        self
    }
}

/// What it is told: the speed it should walk at (0 to stand) and the way it should face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Command {
    pub speed: f32,
    pub heading: f32,
}

/// The controller's own constants, apart from a walk's style: found by `search` (a random search
/// over them on the lab's course, D-183), not felt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tune {
    /// The capture point's pace offset and stance offset, as shares of the pendulum's.
    pub kb: f32,
    pub kc: f32,
    /// The swinging ankle's target moved back by this many seconds of its speed over its path's.
    pub swing_damp: f32,
    /// The plan of the next foot is redone until this share of the swing, and eased toward a
    /// new one by this share a tick.
    pub replan: f32,
    pub ease: f32,
    /// The feet never closer across than this, m.
    pub gap: f32,
    /// The centre of mass's speed as the plan reads it, smoothed over this many seconds.
    pub vel_lag: f32,
    /// The standing ankle on one foot: 0 free (no torque of its own), 1 holding the foot flat.
    pub ankle: f32,
    /// The foot set back by this many seconds of the speed it lacks (the pace's loop).
    pub kv: f32,
    /// More forward lean of the trunk, rad.
    pub lean: f32,
    /// How much of the motors' damping the standing leg's targets lead out (`LEAD`).
    pub lead: f32,
    /// 1: the next foot from the capture point as the body has it (the plan follows the body, no
    /// tracking); 0: the plan's footsteps, the body tracking the plan's centre of mass.
    pub consistent: f32,
    /// How fast the pace follows the command, m/s each second.
    pub ramp: f32,
    /// The planned centre of mass drawn toward the body over this many seconds.
    pub sync: f32,
    /// The pelvis's target at most this far from where tracking the plan puts it, m.
    pub track_max: f32,
    /// Standing: the pelvis moved by this much of the centre of mass's distance from over the
    /// feet, and this many seconds of its speed, at most this far (m).
    pub stand_kp: f32,
    pub stand_kd: f32,
    pub stand_max: f32,
    /// The style's step time, double share and hip height scaled or moved by these.
    pub step: f32,
    pub double: f32,
    pub height: f32,
    /// A step down: the body lowered by this share of the drop before the foot comes down, the
    /// standing knee bending over the swing.
    pub drop: f32,
    /// Slower than the pace (after a kerb's landing): the pelvis sent on ahead by this many m per
    /// m/s lacking, at most `PUSH_MAX`, so the standing leg pushes the body over the foot.
    pub push: f32,
    /// The next foot moved on by this many seconds of the speed it has over its pace (back when
    /// slower), as Raibert's: what holds the run at its pace (0 in the walks; with the capture
    /// point's offset alone a run fast enough ran away and fell, D-197's addition, robotrun).
    pub pace_k: f32,
}

impl Default for Tune {
    /// The best of `lab march-search march 1500` with 6 rounds (D-183): judged by its worst of the
    /// pace, 1 m/s, a 60 N·s shove from the side and from behind, a turned start.
    fn default() -> Self {
        Tune {
            kb: 1.3241562,
            kc: 1.6036128,
            swing_damp: 0.10211787,
            replan: 0.5701316,
            ease: 0.55715925,
            gap: 0.117105015,
            vel_lag: 0.06492017,
            ankle: 0.69883806,
            kv: 0.9969932,
            lean: 0.0817022,
            lead: 0.0,
            consistent: 1.0,
            ramp: 0.6939966,
            sync: 1.3082736,
            track_max: 0.076825835,
            stand_kp: 0.8,
            stand_kd: 0.15,
            stand_max: 0.06,
            step: 0.8008755,
            double: 0.9757215,
            height: -0.036141355,
            drop: 0.0,
            push: 0.0,
            pace_k: 0.0,
        }
    }
}

/// The legs' measures, read from the body's file.
#[derive(Clone, Copy, Debug)]
struct Geometry {
    /// Each hip joint in the pelvis's own frame (left, right).
    hip: [Vec3; 2],
    /// Hip to knee, knee to ankle, m.
    l1: f32,
    l2: f32,
    /// Each ankle joint in its foot's own frame.
    ankle: [Vec3; 2],
    /// The ankle over the sole, m; how far the sole reaches ahead of the ankle and behind it.
    sole: f32,
    toe: f32,
    heel: f32,
    /// Half the sole's width, m.
    half_w: f32,
    /// The ankle's dorsiflexion and the hip's extension, the body's own (`Spec::ankle_up`).
    ankle_up: f32,
    hip_back: f32,
}

impl Geometry {
    fn of(spec: &h::Spec) -> Geometry {
        let p = |i: usize| &spec.parts[i];
        let hip = |t: usize| p(t).joint - p(h::PELVIS).centre;
        let foot = |f: usize| p(f).joint - p(f).centre;
        let half = match p(h::FOOT_L).geometry {
            h::Geometry::Box(b) => b,
            h::Geometry::Capsule { radius, .. } => Vec3::new(radius, radius, radius),
        };
        let a = foot(h::FOOT_L);
        Geometry {
            hip: [hip(h::THIGH_L), hip(h::THIGH_R)],
            l1: (p(h::SHIN_L).joint - p(h::THIGH_L).joint).length(),
            l2: (p(h::FOOT_L).joint - p(h::SHIN_L).joint).length(),
            ankle: [a, foot(h::FOOT_R)],
            sole: a.y + half.y,
            toe: half.z - a.z,
            heel: half.z + a.z,
            half_w: half.x,
            ankle_up: spec.ankle_up,
            hip_back: spec.hip_back,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Stand,
    Walk,
}

/// Side `k` (0 left, 1 right) as the humanoid's sign: +1 left.
fn sign(k: usize) -> f32 {
    if k == 0 { 1.0 } else { -1.0 }
}

/// The legs' motors' damping over their stiffness, s (`humanoid::muscle`: 100 over 3000 at the
/// hip and knee, 60 over 2000 at the ankle).
const LEAD: f32 = 1.0 / 30.0;

fn lead_parts() -> [f32; 3] {
    let get = |k: &str, d: f32| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    [
        get("LEAD_HIP", 1.0),
        get("LEAD_KNEE", 1.0),
        get("LEAD_ANKLE", 1.0),
    ]
}

/// The pelvis's height target moves at most this fast, m/s (one 15 cm kerb over a step and a half).
const RISE_RATE: f32 = 0.35;
/// The most the pelvis is sent on ahead when slower than the pace (`Tune::push`), m.
const PUSH_MAX: f32 = 0.1;
/// The steepest ground a foot is put down on with `MARCH_SLOPES` (rad): the town's kerb slopes are
/// 0.36 (0.15 m up over 0.4 m), D-183.
const SLOPE_MAX: f32 = 0.45;
/// Ground this gentle (rad, about 10%) a foot always stands on, pitched and rolled flat to it: the
/// hills (D-186) rise 4.5% at most. Held level on a 2% slope, a foot stood on one edge and one walk
/// of five fell; at 3%, all five (the hills' measure, D-183).
const GENTLE: f32 = 0.1;
/// The tick the height's path assumes (the game's and the lab's 60 a second).
const DT_GUESS: f32 = 1.0 / 60.0;

/// How far along its way the run looks for rough ground (m), and the rise between two looks 0.1 m
/// apart that is rough (m: the hills' steepest, 4.5%, rises 0.0045; a kerb's slope, 0.15 m over
/// 0.4 m, 0.0375).
const ROUGH_AHEAD: f32 = 3.0;
const ROUGH_RISE: f32 = 0.02;
/// The run looks for rough ground ahead this often (s).
const ROUGH_EVERY: f32 = 0.1;
/// The run's pace drops this many times as fast as it rises (`Tune::ramp`).
const RUN_BRAKE: f32 = 3.0;

/// Standing, a capture point this far from the middle of the feet (m) sets it stepping to catch
/// itself (the feet reach 0.18 m ahead of their ankles, 0.08 behind, 0.075 to each side).
const CATCH: f32 = 0.12;

const THIGH: [usize; 2] = [h::THIGH_L, h::THIGH_R];
const SHIN: [usize; 2] = [h::SHIN_L, h::SHIN_R];
const FOOT: [usize; 2] = [h::FOOT_L, h::FOOT_R];

/// The way a yaw faces, and its left.
fn forward(yaw: f32) -> Vec3 {
    Vec3::new(yaw.sin(), 0.0, yaw.cos())
}
fn left(yaw: f32) -> Vec3 {
    Vec3::new(yaw.cos(), 0.0, -yaw.sin())
}

/// The yaw a rotation faces, flattened.
pub fn yaw_of(q: Quat) -> f32 {
    let f = q * Vec3::Z;
    f.x.atan2(f.z)
}

/// `a - b` wrapped into (-pi, pi].
pub fn angle_diff(a: f32, b: f32) -> f32 {
    let mut d = (a - b) % std::f32::consts::TAU;
    if d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    } else if d <= -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    d
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The leg's hip, knee and abduction that put its ankle at `d` from its hip (the leg's frame:
/// x its side's left, y up, z its forward) for side `k`; the foot pitch is left at 0.
fn ik(g: &Geometry, d: Vec3, k: usize) -> Leg {
    let out = d.x * sign(k);
    let down = (-d.y).max(0.05);
    let abduct = out.atan2(down).clamp(-0.3, 0.6);
    let dv = (out * out + down * down).sqrt();
    let reach = g.l1 + g.l2;
    let dd = (d.z * d.z + dv * dv)
        .sqrt()
        .clamp(0.35 * reach, 0.999 * reach);
    let (l1, l2) = (g.l1, g.l2);
    let knee_in = ((l1 * l1 + l2 * l2 - dd * dd) / (2.0 * l1 * l2)).clamp(-1.0, 1.0);
    let knee = std::f32::consts::PI - knee_in.acos();
    let alpha = d.z.atan2(dv);
    let beta = ((l1 * l1 + dd * dd - l2 * l2) / (2.0 * l1 * dd))
        .clamp(-1.0, 1.0)
        .acos();
    Leg {
        hip: (alpha + beta).clamp(-g.hip_back, h::HIP_FLEXION),
        knee: knee.clamp(0.0, 2.3),
        foot: 0.0,
        abduct,
    }
}

/// The ground's height under `p` (the static world), looked for from `top` down 3 m.
pub fn ground(world: &PhysicsWorld, p: Vec3, top: f32) -> Option<f32> {
    let statics = [ObjectLayer::NON_MOVING];
    let filter = QueryFilter::new().object_layers(&statics);
    let ray = RayCast::new(
        RVec3::new(p.x, top, p.z),
        oxijolt::Vec3::new(0.0, -3.0, 0.0),
    );
    world
        .cast_ray(&ray, &filter)
        .ok()
        .flatten()
        .map(|hit| top - hit.distance)
}

/// A robot's walk: its style and where it is in its steps.
#[derive(Clone, Debug)]
pub struct Walker {
    /// A test (`lab march-test`): standing, this foot held up 15 cm.
    pub lift: Option<usize>,
    pub style: Style,
    pub tune: Tune,
    /// The centre of mass's speed, smoothed (`Tune::vel_lag`).
    vel: Vec3,
    geo: Geometry,
    pub mode: Mode,
    /// The foot standing (0 left, 1 right) and the seconds into this step.
    pub stance: usize,
    t: f32,
    /// The swinging ankle where it lifted, and its yaw; where and at what yaw it will come down.
    from: Vec3,
    from_yaw: f32,
    pub hold: Vec3,
    hold_yaw: f32,
    /// The ground under each foot when it last came down, and its yaw then.
    planted: [f32; 2],
    feet_yaw: [f32; 2],
    /// The ground's pitch up under each foot as it came down (rad, up ahead positive: a kerb's
    /// slope), and under where the swinging foot will come down.
    pitch: [f32; 2],
    hold_pitch: f32,
    /// The same across the foot (rad, its left side up positive: a hill walked along).
    roll: [f32; 2],
    hold_roll: f32,
    /// The speed it is walking at now (ramped toward the command's) and seconds walked.
    pace: f32,
    clock: f32,
    /// Steps taken; ticks since it last changed mode.
    pub steps: u32,
    first: bool,
    /// The highest ground on the swinging foot's way, and the spot it was found for.
    path_top: f32,
    path_for: Vec3,
    /// Where the centre of mass should be along the way (flat; the plan runs at the pace and is
    /// held within reach of where it is).
    com_ref: Vec3,
    /// What the swinging ankle was sent to last tick (for a trace).
    pub swing_target: std::cell::Cell<Vec3>,
    /// The pelvis's target last tick (for a trace).
    pub pelvis_target: std::cell::Cell<Vec3>,
    /// The pelvis's height as the path has it (0 before the first tick).
    y_ref: std::cell::Cell<f32>,
    /// A gait to change to as the next step starts (`switch_to`), its tune's scales applied.
    next_gait: Option<(Style, Tune)>,
    /// When it next looks for rough ground ahead (its clock, s), and whether it found any.
    rough: (f32, bool),
}

impl Walker {
    /// A walker for `body` standing where it is.
    pub fn new(world: &PhysicsWorld, body: &Body, style: Style) -> Walker {
        let geo = Geometry::of(&body.spec);
        let s = State::read(world, body);
        let mut w = Walker {
            lift: None,
            style,
            tune: Tune::default(),
            vel: Vec3::ZERO,
            geo,
            mode: Mode::Stand,
            stance: 1,
            t: 0.0,
            from: Vec3::ZERO,
            from_yaw: 0.0,
            hold: Vec3::ZERO,
            hold_yaw: 0.0,
            planted: [0.0; 2],
            feet_yaw: [0.0; 2],
            pitch: [0.0; 2],
            hold_pitch: 0.0,
            roll: [0.0; 2],
            hold_roll: 0.0,
            pace: 0.0,
            clock: 0.0,
            steps: 0,
            first: true,
            path_top: 0.0,
            path_for: Vec3::ZERO,
            com_ref: Vec3::ZERO,
            swing_target: std::cell::Cell::new(Vec3::ZERO),
            pelvis_target: std::cell::Cell::new(Vec3::ZERO),
            y_ref: std::cell::Cell::new(0.0),
            next_gait: None,
            rough: (0.0, false),
        };
        for k in 0..2 {
            let a = w.ankle(&s, k);
            w.planted[k] = ground(world, a, a.y + 0.3).unwrap_or(a.y - geo.sole);
            w.feet_yaw[k] = yaw_of(s.rot[FOOT[k]]);
            w.pitch[k] = w
                .slope_at(world, a, forward(w.feet_yaw[k]), a.y + 0.3)
                .unwrap_or(0.0);
            w.roll[k] = w.roll_at(world, a, left(w.feet_yaw[k]), a.y + 0.3);
        }
        w
    }

    /// Standing up from where its pelvis is now (a crouch, after a get-up's keys): the pelvis's
    /// height rises along its path at `RISE_RATE` rather than straight to standing.
    pub fn rise_from_here(&mut self, s: &State) {
        self.y_ref.set(s.pos[h::PELVIS].y.max(0.01));
    }

    /// Takes `tune`, its scales applied to the style.
    pub fn set_tune(&mut self, tune: Tune) {
        self.style = self.style.tuned(&tune);
        self.tune = tune;
    }

    /// Changes to walking `style` with `tune` (the run in termination and back, D-197's addition, robotrun):
    /// at once standing, else as its next step starts, so no step changes its clock or its shape
    /// part way. Where it stands, its pace and its feet are kept.
    pub fn switch_to(&mut self, style: Style, tune: Tune) {
        let st = style.tuned(&tune);
        if self.mode == Mode::Stand {
            self.style = st;
            self.tune = tune;
            self.next_gait = None;
        } else {
            self.next_gait = Some((st, tune));
        }
    }

    /// The gait it is changing to at its next step, if any (its name).
    pub fn switching_to(&self) -> Option<&'static str> {
        self.next_gait.map(|g| g.0.name)
    }

    /// Ankle `k` in the world.
    pub fn ankle(&self, s: &State, k: usize) -> Vec3 {
        s.pos[FOOT[k]] + s.rot[FOOT[k]] * self.geo.ankle[k]
    }

    /// Hip joint `k` in the world.
    fn hip(&self, s: &State, k: usize) -> Vec3 {
        s.pos[h::PELVIS] + s.rot[h::PELVIS] * self.geo.hip[k]
    }

    /// The seconds into the current step.
    pub fn step_time(&self) -> f32 {
        self.t
    }

    /// How far through its swing the swinging foot is (0 on both feet or standing, 1 at its
    /// time, up to 1.3 late).
    pub fn swing_share(&self) -> f32 {
        let ds = self.double_time();
        if self.mode != Mode::Walk || self.t < ds {
            return 0.0;
        }
        ((self.t - ds) / (self.style.step - ds).max(1e-3)).clamp(0.0, 1.3)
    }

    /// Plans the step that starts now: the swinging foot's yaw at touchdown.
    fn begin_step(&mut self, s: &State, cmd: &Command) {
        if let Some((st, tune)) = self.next_gait.take() {
            self.style = st;
            self.tune = tune;
        }
        let sw = 1 - self.stance;
        self.t = 0.0;
        self.from = self.ankle(s, sw);
        self.from_yaw = self.feet_yaw[sw];
        let base = self.feet_yaw[self.stance];
        // (a step's turn smaller the faster it walks: at its pace, two fifths of what it turns on
        // the spot)
        let most = self.style.turn_step
            * (1.0 - 0.6 * (self.pace / self.style.speed.max(0.1)).clamp(0.0, 1.0));
        let turn = angle_diff(cmd.heading, base).clamp(-most, most);
        self.hold_yaw = base + turn;
        self.hold = self.from;
        self.path_top = f32::MIN;
    }

    /// The pendulum's rate: `sqrt(g / height)` with the centre of mass's height over the ground.
    fn omega(&self, com: Vec3) -> f32 {
        (9.81 / (com.y - self.planted[self.stance]).max(0.5)).sqrt()
    }

    /// The plan's footsteps from now (flat: where each zero-moment point sits, the foot's middle):
    /// the standing foot, the next and the one after, and the capture point the plan has at the
    /// end of this step (planned backwards from the one after the next as steady walking has it).
    fn plan_points(&self, s: &State, com: Vec3) -> ([Vec3; 3], Vec3) {
        let st = &self.style;
        let flat = |x: Vec3| Vec3::new(x.x, 0.0, x.z);
        let f = forward(self.hold_yaw);
        let l = left(self.hold_yaw);
        let mid =
            |a: Vec3, yaw: f32| flat(a) + forward(yaw) * (0.5 * (self.geo.toe - self.geo.heel));
        let p0 = mid(self.ankle(s, self.stance), self.feet_yaw[self.stance]);
        let p1 = mid(self.hold, self.hold_yaw);
        let len = self.pace * st.step;
        let sw = 1 - self.stance;
        // (the foot after next, on the standing foot's side, and the steady capture point after it)
        let p2 = p1 + f * len + l * (sign(self.stance) * 2.0 * st.width);
        let omega = self.omega(com);
        let grow = (omega * st.step).exp();
        let b0 = self.tune.kb * len / (grow - 1.0);
        let c0 = self.tune.kc * 2.0 * st.width / (grow + 1.0);
        let p3 = p2 + f * len + l * (sign(sw) * 2.0 * st.width);
        let xi_end2 = p3 + f * b0 - l * (sign(sw) * c0);
        let back = (-omega * st.step).exp();
        let xi_end1 = p2 + (xi_end2 - p2) * back;
        let xi_end0 = p1 + (xi_end1 - p1) * back;
        ([p0, p1, p2], xi_end0)
    }

    /// The capture point the plan has now, and how fast the planned centre of mass moves.
    fn plan_xi(&self, s: &State, com: Vec3) -> Vec3 {
        let ([p0, _, _], xi_end0) = self.plan_points(s, com);
        let left_in = (self.style.step - self.t).max(0.0);
        p0 + (xi_end0 - p0) * (-self.omega(com) * left_in).exp()
    }

    /// Where the swinging foot should come down: a step of the pace's length ahead and the stance
    /// width across, moved by the capture point's error from the plan's as it will have grown by
    /// the end of the step (`e^(omega t)`), so a push is caught by the step.
    fn plan_hold(&mut self, world: &PhysicsWorld, s: &State, com: Vec3, v: Vec3) {
        let st = &self.style;
        let sw = 1 - self.stance;
        let left_in = (st.step - self.t).max(0.0);
        let f = forward(self.hold_yaw);
        let l = left(self.hold_yaw);
        let flat = |x: Vec3| Vec3::new(x.x, 0.0, x.z);
        let stance_at = flat(self.ankle(s, self.stance));
        let omega = self.omega(com);
        let xi = flat(com) + flat(v) / omega;
        let spot = if self.tune.consistent > 0.5 {
            // (the capture point carried to the end of the step about the standing foot, less the
            // steady offset the next step starts with: the plan follows the body)
            let p0 = stance_at
                + forward(self.feet_yaw[self.stance]) * (0.5 * (self.geo.toe - self.geo.heel));
            let xi_end = p0 + (xi - p0) * (omega * left_in).exp();
            let grow = (omega * st.step).exp();
            let b0 = self.tune.kb * self.pace * st.step / (grow - 1.0);
            let c0 = self.tune.kc * 2.0 * st.width / (grow + 1.0);
            // (the pace held: the foot on ahead by the speed it has over the pace, back by what it
            // lacks)
            let over = flat(v).dot(f) - self.pace;
            xi_end - f * b0 + l * (sign(sw) * c0) + f * (self.tune.pace_k * over).clamp(-0.3, 0.3)
                - forward(self.hold_yaw) * (0.5 * (self.geo.toe - self.geo.heel))
        } else {
            let xi_plan = self.plan_xi(s, com);
            let err = (xi - xi_plan) * ((omega * left_in).exp() * self.tune.kv);
            let err = err.clamp_length_max(0.35);
            stance_at + f * (self.pace * st.step) + l * (sign(sw) * 2.0 * st.width) + err
        };
        // (never across the standing foot, nor too near it, nor beyond the leg's reach from where
        // its hip will be: a foot sent out of reach hangs in the air and the walk stalls)
        let mut along = (spot - stance_at).dot(f);
        let mut lat = (spot - stance_at).dot(l) * sign(sw);
        let hip_then = flat(self.hip(s, sw)) + flat(v) * left_in;
        let reach = (self.geo.l1 + self.geo.l2) * 0.97;
        let span = (reach * reach - st.height * st.height).max(0.01).sqrt();
        let hip_along = (hip_then - stance_at).dot(f);
        along = along
            .clamp(hip_along - span, hip_along + span)
            .clamp(-0.3, 0.75);
        lat = lat.clamp(self.tune.gap, 0.42);
        let spot = stance_at + f * along + l * (lat * sign(sw));
        let spot = self.settle(world, spot, f);
        self.hold_pitch = self
            .slope_at(world, spot, f, self.from.y + 0.8)
            .unwrap_or(0.0);
        self.hold_roll = self.roll_at(world, spot, l, self.from.y + 0.8);
        let g = ground(world, spot + f * 0.05, self.from.y + 0.8).unwrap_or(self.planted[sw]);
        let to = Vec3::new(spot.x, g + self.geo.sole, spot.z);
        // (eased toward a new plan, so the swinging foot is not whipped about)
        self.hold = if self.hold == self.from {
            to
        } else {
            self.hold + (to - self.hold) * self.tune.ease
        };
        // (the highest ground on the way, the foot's length either side of its line; looked for
        // again only once the spot has moved 5 cm)
        if self.path_top > f32::MIN && self.hold.distance(self.path_for) < 0.05 {
            return;
        }
        self.path_for = self.hold;
        let mut top = self.planted[sw].max(g);
        let a = flat(self.from);
        let b = flat(self.hold);
        for i in 0..=12 {
            let p = a + (b - a) * (i as f32 / 12.0);
            for dz in [-self.geo.heel, 0.0, self.geo.toe] {
                if let Some(y) = ground(world, p + f * dz, self.from.y + 0.8) {
                    top = top.max(y);
                }
            }
        }
        self.path_top = top;
    }

    /// The ground's pitch up along `f` under a sole at `spot` (rad), if the sole stands on one
    /// plane there gentle enough to stand on (`SLOPE_MAX`): level ground, or a kerb's slope; none
    /// across an edge. Heights every 5 cm heel to toe, each within 1.5 cm of the line between
    /// the ends.
    fn slope_at(&self, world: &PhysicsWorld, spot: Vec3, f: Vec3, top: f32) -> Option<f32> {
        let len = self.geo.heel + self.geo.toe;
        let n = (len / 0.05).ceil() as usize;
        let ys: Vec<f32> = (0..=n)
            .map(|i| -self.geo.heel + len * i as f32 / n as f32)
            .filter_map(|dz| ground(world, spot + f * dz, top))
            .collect();
        if ys.len() < n + 1 {
            return None;
        }
        let (y0, y1) = (ys[0], ys[n]);
        let off = (0..=n)
            .map(|i| (ys[i] - (y0 + (y1 - y0) * i as f32 / n as f32)).abs())
            .fold(0.0f32, f32::max);
        let pitch = ((y1 - y0) / len).atan();
        // (`MARCH_SLOPES`: which slopes a foot goes down on: "both", "up" or "down"; the level
        // always)
        let ok = match slopes() {
            Some("both") => pitch.abs() <= SLOPE_MAX,
            Some("up") => pitch.abs() < 0.03 || (pitch > 0.0 && pitch <= SLOPE_MAX),
            Some("down") => pitch.abs() < 0.03 || (pitch < 0.0 && pitch >= -SLOPE_MAX),
            _ => false,
        } || pitch.abs() <= GENTLE;
        (off < 0.015 && ok).then_some(pitch)
    }

    /// The ground's tilt across a sole at `spot` (rad, up toward `side` positive), if gentle
    /// (`GENTLE`), else none: its height either edge of the sole's middle.
    fn roll_at(&self, world: &PhysicsWorld, spot: Vec3, side: Vec3, top: f32) -> f32 {
        let w = self.geo.half_w - 0.01;
        match (
            ground(world, spot + side * w, top),
            ground(world, spot - side * w, top),
        ) {
            (Some(a), Some(b)) => {
                let r = ((a - b) / (2.0 * w)).atan();
                if r.abs() <= GENTLE { r } else { 0.0 }
            }
            _ => 0.0,
        }
    }

    /// Moves a foot's spot along `f` until heel and toe stand on one plane (a kerb's edge never
    /// under the foot; its slope may be), the nearest way, up to 0.3 m.
    fn settle(&self, world: &PhysicsWorld, spot: Vec3, f: Vec3) -> Vec3 {
        let top = self.from.y + 0.8;
        // (the sole's length every 5 cm: a bar 10 cm deep must not hide between two looks; heel
        // to toe within 3 cm, which takes ground up to 11% too, or a kerb's slope with
        // `MARCH_SLOPES`)
        let n = ((self.geo.heel + self.geo.toe) / 0.05).ceil() as usize;
        let level = |p: Vec3| -> bool {
            let ys: Vec<f32> = (0..=n)
                .map(|i| -self.geo.heel + (self.geo.heel + self.geo.toe) * i as f32 / n as f32)
                .filter_map(|dz| ground(world, p + f * dz, top))
                .collect();
            if ys.len() < n + 1 {
                return false;
            }
            let hi = ys.iter().copied().fold(f32::MIN, f32::max);
            let lo = ys.iter().copied().fold(f32::MAX, f32::min);
            hi - lo < 0.03 || (slopes().is_some() && self.slope_at(world, p, f, top).is_some())
        };
        if level(spot) {
            return spot;
        }
        for i in 1..=15 {
            let d = i as f32 * 0.02;
            if level(spot + f * d) {
                return spot + f * d;
            }
            if level(spot - f * d) {
                return spot - f * d;
            }
        }
        spot
    }

    /// Whether the ground along `heading` from its feet out to `ROUGH_AHEAD` m is uneven: heights
    /// every 0.1 m on its line and either side by its feet's spacing differing by more than
    /// `ROUGH_RISE` m from one look to the next (a kerb's face or slope, a step, a bar), or
    /// nothing under it to stand on.
    pub fn rough_ahead(&self, world: &PhysicsWorld, s: &State, heading: f32) -> bool {
        let f = forward(heading);
        let l = left(heading);
        let base = (self.ankle(s, 0) + self.ankle(s, 1)) * 0.5;
        let top = self.planted[0].max(self.planted[1]) + 0.8;
        let n = (ROUGH_AHEAD / 0.1) as usize;
        for side in [-0.15f32, 0.0, 0.15] {
            let mut was: Option<f32> = None;
            for i in 0..=n {
                let p = base + f * (0.1 * i as f32) + l * side;
                let Some(y) = ground(world, p, top) else {
                    return true;
                };
                if was.is_some_and(|w| (y - w).abs() > ROUGH_RISE) {
                    return true;
                }
                was = Some(y);
            }
        }
        false
    }

    /// The way its feet face, between the two (rad): what it counts itself turned to.
    pub fn feet_facing(&self) -> f32 {
        self.feet_yaw[0] + 0.5 * angle_diff(self.feet_yaw[1], self.feet_yaw[0])
    }

    /// The swinging ankle's place on its way at swing share `x` (0 at lift, 1 at touchdown).
    fn swing_at(&self, x: f32) -> Vec3 {
        let st = &self.style;
        let a = (0.06 + 0.012 * (st.boxy - 2.0)).min(0.2);
        let ease = smooth((x - a) / (1.0 - 2.0 * a));
        let flat = self.from + (self.hold - self.from) * ease;
        let (y0, y1) = (self.from.y, self.hold.y);
        let base = if y1 > y0 {
            y0 + (y1 - y0) * smooth(x / 0.5)
        } else {
            y0 + (y1 - y0) * smooth((x - 0.5) / 0.5)
        };
        let clear = st.lift + (self.path_top + self.geo.sole - y0.max(y1)).max(0.0);
        let bump = clear * (1.0 - (2.0 * x - 1.0).abs().powf(st.boxy));
        Vec3::new(flat.x, base + bump, flat.z)
    }

    /// One tick: read the body, decide, drive its motors.
    pub fn tick(
        &mut self,
        world: &mut PhysicsWorld,
        body: &Body,
        cmd: &Command,
        dt: f32,
    ) -> Result<(), RagdollError> {
        let s = State::read(world, body);
        let desired = self.decide(world, &s, cmd, dt);
        control::drive(world, body, &s, &desired)
    }

    /// Every part's orientation in the world for this tick.
    pub fn decide(&mut self, world: &PhysicsWorld, s: &State, cmd: &Command, dt: f32) -> Vec<Quat> {
        let st = self.style;
        self.clock += dt;
        let com = s.centre_of_mass();
        let v = s.com_velocity();
        let flat = |x: Vec3| Vec3::new(x.x, 0.0, x.z);
        let k = if self.tune.vel_lag > dt {
            dt / self.tune.vel_lag
        } else {
            1.0
        };
        self.vel += (v - self.vel) * k;
        // (the pace follows the command at most 1.5 m/s each second; the run slower turning and
        // with rough ground ahead)
        let target = cmd.speed.clamp(0.0, st.speed.max(cmd.speed));
        let target = if st.turn_slow < 1.0 {
            let off = angle_diff(cmd.heading, self.feet_facing()).abs().min(1.0);
            target * (1.0 - (1.0 - st.turn_slow) * off)
        } else {
            target
        };
        // (looked for every `ROUGH_EVERY` s: 93 rays a look)
        if st.rough_pace > 0.0 && self.clock >= self.rough.0 {
            self.rough = (
                self.clock + ROUGH_EVERY,
                self.rough_ahead(world, s, cmd.heading),
            );
        }
        let target = if st.rough_pace > 0.0 && self.rough.1 {
            target.min(st.rough_pace)
        } else {
            target
        };
        // (the run brakes `RUN_BRAKE` times as fast as it speeds up: into a turn or to a kerb it
        // must be slow by the time it gets there)
        let brake = if st.turn_slow < 1.0 { RUN_BRAKE } else { 1.0 };
        let dv = (target - self.pace).clamp(-self.tune.ramp * brake * dt, self.tune.ramp * dt);
        self.pace += dv;
        let feet_yaw = self.feet_yaw[0] + 0.5 * angle_diff(self.feet_yaw[1], self.feet_yaw[0]);
        let turning = angle_diff(cmd.heading, feet_yaw).abs() > 0.12;
        match self.mode {
            Mode::Stand => {
                // (shoved standing: its capture point past the feet, it steps to catch itself, the
                // foot on the side it is going stepping, and stands again once still)
                let ankles = [self.ankle(s, 0), self.ankle(s, 1)];
                let mid = flat(ankles[0] + ankles[1]) * 0.5
                    + forward(feet_yaw) * (0.5 * (self.geo.toe - self.geo.heel));
                let omega = self.omega(com);
                let xi = flat(com) + flat(v) / omega;
                let off = xi - mid;
                let caught = off.length() > CATCH;
                if cmd.speed > 0.05 || turning || caught {
                    self.mode = Mode::Walk;
                    self.first = !caught;
                    // (the first foot out: the one on the side it turns to or falls to, else the
                    // left)
                    let d = angle_diff(cmd.heading, feet_yaw);
                    self.stance = if caught {
                        if off.dot(left(feet_yaw)) > 0.0 { 1 } else { 0 }
                    } else if turning && d < 0.0 {
                        0
                    } else {
                        1
                    };
                    self.com_ref = flat(com);
                    self.begin_step(s, cmd);
                    if caught {
                        // (no time on both feet: the step goes at once)
                        self.t = self.double_time();
                    }
                }
            }
            Mode::Walk => {
                self.t += dt;
                // (the planned centre of mass follows the plan's capture point, `x' = -omega (x -
                // xi)`, and is drawn a little toward the body so the two never part for long)
                let xi_plan = self.plan_xi(s, com);
                let omega = self.omega(com);
                self.com_ref += (xi_plan - self.com_ref) * (omega * dt).min(1.0);
                let sync = (dt / self.tune.sync.max(dt)).min(1.0);
                self.com_ref += (flat(com) - self.com_ref) * sync;
                let ds = self.double_time();
                let sw = 1 - self.stance;
                let x = ((self.t - ds) / (st.step - ds)).clamp(0.0, 1.5);
                if self.t >= ds && x < self.tune.replan {
                    self.plan_hold(world, s, com, self.vel);
                }
                // touchdown: down and no longer falling after half its swing, or late
                let a = self.ankle(s, sw);
                let sole = a.y - self.geo.sole;
                let g = ground(world, a + forward(self.feet_yaw[sw]) * 0.05, a.y + 0.5)
                    .unwrap_or(self.hold.y - self.geo.sole);
                let down = x > 0.5 && sole - g < 0.02 && s.vel[FOOT[sw]].y < 0.1;
                if down || x >= 1.3 {
                    self.planted[sw] = g;
                    self.feet_yaw[sw] = self.hold_yaw;
                    self.pitch[sw] = self.hold_pitch;
                    self.roll[sw] = self.hold_roll;
                    self.stance = sw;
                    self.steps += 1;
                    self.first = false;
                    let side = (self.ankle(s, 0) - self.ankle(s, 1))
                        .dot(forward(feet_yaw))
                        .abs();
                    let still = flat(v).length() < 0.3 && side < 0.12;
                    if cmd.speed <= 0.05 && self.pace < 0.1 && !turning && still {
                        self.mode = Mode::Stand;
                    } else {
                        self.begin_step(s, cmd);
                    }
                }
            }
        }
        self.pose(world, s, cmd, com, v)
    }

    fn double_time(&self) -> f32 {
        let share = if self.first {
            self.style.double.max(0.5)
        } else {
            self.style.double
        };
        self.style.step * share
    }

    fn pose(
        &self,
        world: &PhysicsWorld,
        s: &State,
        cmd: &Command,
        com: Vec3,
        v: Vec3,
    ) -> Vec<Quat> {
        let _ = world;
        let st = &self.style;
        let g = &self.geo;
        let flat = |x: Vec3| Vec3::new(x.x, 0.0, x.z);
        let ankles = [self.ankle(s, 0), self.ankle(s, 1)];
        let pelvis = s.pos[h::PELVIS];
        let ds = self.double_time();
        let walking = self.mode == Mode::Walk;
        let single = walking && self.t >= ds;
        let sw = 1 - self.stance;
        let x = if single {
            ((self.t - ds) / (st.step - ds)).clamp(0.0, 1.3)
        } else {
            0.0
        };
        // the swinging foot's place and yaw now
        let swing_at = if single {
            self.swing_at(x.min(1.0))
        } else {
            ankles[sw]
        };
        let swing_at = if single && x > 1.0 {
            swing_at - Vec3::Y * (0.3 * (x - 1.0))
        } else {
            swing_at
        };
        // (damped against the path: aimed back by how much faster than the path the foot goes,
        // or the leg's swing carries the foot past its spot; the hips' motors ring otherwise)
        let swing_at = if single {
            let dx = 0.02;
            let x0 = x.min(1.0);
            let path_v = (self.swing_at((x0 + dx).min(1.0)) - self.swing_at((x0 - dx).max(0.0)))
                / ((x0 + dx).min(1.0) - (x0 - dx).max(0.0)).max(1e-3)
                / (st.step - ds).max(1e-3);
            let foot_v = s.vel[FOOT[sw]];
            swing_at - (foot_v - path_v) * self.tune.swing_damp
        } else {
            swing_at
        };
        let a = (0.06 + 0.012 * (st.boxy - 2.0)).min(0.2);
        let swing_yaw = if single {
            self.from_yaw
                + angle_diff(self.hold_yaw, self.from_yaw) * smooth((x - a) / (1.0 - 2.0 * a))
        } else {
            self.feet_yaw[sw]
        };
        // the pelvis: facing between the feet, a little toward the way asked
        let yaw_sw_now = if single { swing_yaw } else { self.feet_yaw[sw] };
        let mid_yaw =
            self.feet_yaw[self.stance] + 0.5 * angle_diff(yaw_sw_now, self.feet_yaw[self.stance]);
        let yaw_p = mid_yaw + (angle_diff(cmd.heading, mid_yaw) * 0.3).clamp(-0.12, 0.12);
        // (pitched forward by the style's `pitch` as it goes at its pace, level standing)
        let r_p = Quat::from_rotation_y(yaw_p)
            * Quat::from_rotation_x(st.pitch * (self.pace / st.speed.max(0.1)).clamp(0.0, 1.0));
        // where the pelvis should be: its height over the stance foot's ground, pushed along by
        // the speed it lacks; standing (and on both feet), the centre of mass over the feet
        let up_from = |k: usize| self.planted[k] + g.sole + st.height - g.hip[k].y;
        let mut want = flat(pelvis);
        let push;
        let y_want;
        if walking {
            // (the pelvis where the planned centre of mass puts it: the stiff legs carry the body
            // along the plan, which keeps the zero-moment point on the standing foot)
            push = if self.tune.consistent > 0.5 {
                Vec3::ZERO
            } else {
                (self.com_ref - flat(com)).clamp_length_max(self.tune.track_max)
            } + {
                // (slower than its pace, as after a kerb's landing: the pelvis sent on ahead of
                // where it is, so the standing leg pushes the body over the foot)
                let lack = self.pace - flat(v).dot(forward(yaw_p));
                forward(yaw_p) * (self.tune.push * lack).clamp(0.0, PUSH_MAX)
            };
            if self.t < ds {
                let w = smooth(self.t / ds.max(1e-3));
                y_want = up_from(sw) + (up_from(self.stance) - up_from(sw)) * w;
            } else {
                // (a step down: the standing knee bends over the swing, lowering the body by
                // `Tune::drop` of the drop before the foot comes down, so the body is let down
                // onto the lower foot rather than dropped on it)
                let drop = (self.hold.y - g.sole - self.planted[self.stance]).min(0.0);
                y_want = up_from(self.stance) + drop * self.tune.drop * smooth(x);
            }
        } else {
            let mid = match self.lift {
                Some(k) => flat(ankles[1 - k]),
                None => flat(ankles[0] + ankles[1]) * 0.5,
            } + forward(yaw_p) * (0.5 * (g.toe - g.heel));
            push = ((mid - flat(com)) * self.tune.stand_kp - flat(v) * self.tune.stand_kd)
                .clamp_length_max(self.tune.stand_max);
            y_want = match self.lift {
                Some(k) => up_from(1 - k),
                None => up_from(0)
                    .max(up_from(1))
                    .min(0.5 * (up_from(0) + up_from(1)) + 0.03),
            };
        }
        want += push;
        // (the height moves along a path, never in a jump: a leg straightened at once launches the
        // body, AGENTS.md; up a kerb it rises over the step)
        let was = self.y_ref.get();
        let y_want = if was == 0.0 {
            y_want
        } else {
            was + (y_want - was).clamp(-RISE_RATE * DT_GUESS, RISE_RATE * DT_GUESS)
        };
        self.y_ref.set(y_want);
        let p_want = Vec3::new(want.x, y_want, want.z);
        self.pelvis_target.set(p_want);
        let mut out = vec![Quat::IDENTITY; h::PART_COUNT];
        out[h::PELVIS] = r_p;
        let trunk = Quat::from_rotation_y(yaw_p) * Quat::from_rotation_x(st.lean);
        out[h::ABDOMEN] = trunk;
        out[h::CHEST] = trunk;
        // the legs
        for k in 0..2 {
            let lifted = !walking && self.lift == Some(k);
            let swinging = (single && k == sw) || lifted;
            let (swing_at, swing_yaw) = if lifted {
                // (up only once the weight is over the other foot)
                let over = flat(com)
                    .distance(flat(ankles[1 - k]) + forward(yaw_p) * (0.5 * (g.toe - g.heel)));
                let up = 0.15 * ((0.07 - over) / 0.04).clamp(0.0, 1.0);
                let a = Vec3::new(ankles[k].x, self.planted[k] + g.sole + up, ankles[k].z);
                (a, self.feet_yaw[k])
            } else {
                (swing_at, swing_yaw)
            };
            if swinging {
                self.swing_target.set(swing_at);
                let hip = self.hip(s, k);
                let d = Quat::from_rotation_y(-swing_yaw) * (swing_at - hip);
                let leg = ik(g, d, k);
                let turn = Quat::from_rotation_y(swing_yaw);
                let (th, sh, _) = control::leg_rotations(leg, sign(k));
                // (aimed against the pelvis as it is: the foot goes where it is sent)
                let fix = r_p * s.rot[h::PELVIS].inverse();
                out[THIGH[k]] = fix * turn * th;
                out[SHIN[k]] = fix * turn * sh;
                // (pitched to the ground it will come down on over the swing's second half)
                let tilt = if lifted {
                    0.0
                } else {
                    self.hold_pitch * smooth((x - 0.5) / 0.5)
                };
                let lean = if lifted {
                    0.0
                } else {
                    self.hold_roll * smooth((x - 0.5) / 0.5)
                };
                out[FOOT[k]] =
                    fix * turn * Quat::from_rotation_z(lean) * Quat::from_rotation_x(-tilt);
            } else {
                let yaw = self.feet_yaw[k];
                let hip = p_want + r_p * g.hip[k];
                // (the ankle where the foot stands, at its ground's height: a foot that lifts is
                // pushed back down, not followed)
                let foot_at = Vec3::new(ankles[k].x, self.planted[k] + g.sole, ankles[k].z);
                let d = Quat::from_rotation_y(-yaw) * (foot_at - hip);
                let mut leg = ik(g, d, k);
                // (up on its toes rather than past the ankle's range)
                let shin = leg.hip - leg.knee;
                leg.foot = (-shin + self.pitch[k] - (g.ankle_up - 0.05)).max(0.0);
                let turn = Quat::from_rotation_y(yaw);
                let (th, sh, ft) = control::leg_rotations(leg, sign(k));
                out[THIGH[k]] = turn * th;
                out[SHIN[k]] = turn * sh;
                // (flat on its ground: a kerb's slope pitches it)
                out[FOOT[k]] = turn
                    * Quat::from_rotation_z(self.roll[k])
                    * Quat::from_rotation_x(-self.pitch[k])
                    * ft;
                // (walking on one foot, the ankle as it is: no torque of its own, the foot a
                // point the body vaults over, as SIMBICON's; `MARCH_ANKLE=1` the flat foot's)
                if single && self.tune.ankle < 1.0 {
                    let rel = s.rot[SHIN[k]].inverse() * s.rot[FOOT[k]];
                    let flat_rel = out[SHIN[k]].inverse() * out[FOOT[k]];
                    out[FOOT[k]] = out[SHIN[k]] * rel.slerp(flat_rel, self.tune.ankle);
                }
                // (walking, the standing leg's targets lead by its joints' own spin times the
                // motors' damping over stiffness: Jolt's motor has no target speed, so its damping
                // would brake the body's vault over the leg as hard as a strong hand)
                if walking && self.tune.lead > 0.0 {
                    let leads = lead_parts();
                    for (j, p) in [THIGH[k], SHIN[k], FOOT[k]].into_iter().enumerate() {
                        let parent = if j == 0 {
                            h::PELVIS
                        } else {
                            [THIGH[k], SHIN[k]][j - 1]
                        };
                        let spin = (s.ang[p] - s.ang[parent]) * (self.tune.lead * LEAD * leads[j]);
                        // (the part's lead relative to its parent's target)
                        let rel = out[parent].inverse() * out[p];
                        out[p] = out[parent]
                            * Quat::from_scaled_axis(out[parent].inverse() * spin)
                            * rel;
                    }
                }
            }
        }
        // the head: level, scanning if the style says
        let scan = if st.scan > 0.0 {
            st.scan * (std::f32::consts::TAU * self.clock / st.scan_period).sin()
        } else {
            0.0
        };
        // (aimed against the chest as it is, not as it should be: the head holds level in the world
        // whatever the trunk does)
        let head_world = Quat::from_rotation_y(yaw_p + scan) * Quat::from_rotation_x(st.head_pitch);
        out[h::HEAD] = out[h::CHEST] * s.rot[h::CHEST].inverse() * head_world;
        // the arms: against the leg of the other side, as far as the style swings them
        let phase = if single {
            smooth((x - a) / (1.0 - 2.0 * a)) * 2.0 - 1.0
        } else if walking {
            -1.0
        } else {
            0.0
        };
        // (the arm on the stance foot's side comes forward as the other leg does)
        let fwd_of = |k: usize| -> f32 {
            let toward = if k == self.stance { 1.0 } else { -1.0 };
            st.arm_fwd + st.arm_swing * phase * toward
        };
        let _ = com;
        for (k, (up, fore)) in [
            (h::UPPER_ARM_L, h::FOREARM_L),
            (h::UPPER_ARM_R, h::FOREARM_R),
        ]
        .into_iter()
        .enumerate()
        {
            let side = sign(k);
            let hang = Quat::from_rotation_z(-side * st.arm_hang);
            let swing = Quat::from_rotation_x(-fwd_of(k));
            let elbow = Quat::from_axis_angle(Vec3::new(0.0, -side, 0.0), st.elbow);
            let arm = trunk * swing * hang;
            out[up] = arm * h::bind_rotation(up);
            out[fore] = arm * elbow * h::bind_rotation(fore);
        }
        out
    }
}

/// The robots' self-balancing assist (D-197), as the game has it (play's `balance.rs` uses these and
/// `tilt_torque`): a torque on the pelvis and on the chest toward the tilt the walk wants each at, a
/// spring of `ASSIST_K` N·m a radian and damping of `ASSIST_D` N·m a radian a second, capped at
/// `ASSIST_CAP` N·m a part; a knock (the trunk jolted past `ASSIST_GATE_JOLT` m/s in a tick, or the
/// chest tipped past `ASSIST_GATE_TILT` rad) lets it go for `ASSIST_GATE_SECS` s.
pub const ASSIST_K: f32 = 1500.0;
pub const ASSIST_D: f32 = 150.0;
pub const ASSIST_CAP: f32 = 900.0;
pub const ASSIST_GATE_JOLT: f32 = 2.5;
pub const ASSIST_GATE_TILT: f32 = 0.6;
pub const ASSIST_GATE_SECS: f32 = 3.0;

/// The assist's torque on a part at `rot` (spinning at `ang`) toward the tilt of `want`, not its
/// yaw, less its steady tilt off it (`bias`, followed over `secs` and at most `most`; `secs` 0 none):
/// nothing within `dead` (rad), past that a spring of `k` on the excess and damping `d` of its
/// tipping, capped at `cap` (D-197; moved here from play so the lab's courses can have it).
#[allow(clippy::too_many_arguments)]
pub fn tilt_torque(
    rot: Quat,
    want: Quat,
    ang: Vec3,
    cap: f32,
    dead: f32,
    bias: &mut Vec3,
    secs: f32,
    most: f32,
    (k, d): (f32, f32),
    dt: f32,
) -> Vec3 {
    let up = rot * Vec3::Y;
    let up_want = want * Vec3::Y;
    let axis = up.cross(up_want);
    let angle = axis.length().atan2(up.dot(up_want));
    let e = axis.normalize_or_zero() * angle;
    if secs > 0.0 {
        *bias += (e - *bias) * (dt / secs).min(1.0);
        if bias.length() > most {
            *bias = bias.normalize() * most;
        }
    }
    let e = e - *bias;
    let over = (e.length() - dead).max(0.0);
    if over <= 0.0 {
        return Vec3::ZERO;
    }
    let e = e.normalize_or_zero() * over;
    let ease = if dead > 0.0 {
        (over / dead).min(1.0)
    } else {
        1.0
    };
    let spin = ang - Vec3::Y * ang.y;
    let tau = e * k - spin * (d * ease);
    let n = tau.length();
    if n > cap { tau * (cap / n) } else { tau }
}

/// The game's assist on a lab course (`MARCH_ASSIST=1`, or `course_assisted`): its `Strong`, with no
/// bias (march's and the run's in the game).
#[derive(Clone, Debug, Default)]
pub struct Assist {
    /// The trunk's speeds last tick, for the jolt.
    last: Vec<Vec3>,
    /// Seconds it stays let go (a knock).
    off_for: f32,
    bias: [Vec3; 2],
    /// Its torques last tick, pelvis and chest (for a trace; N·m, world frame).
    pub torque: [Vec3; 2],
}

impl Assist {
    /// This tick's torques on `body`'s pelvis and chest, read `s`, the walk wanting `desired`.
    pub fn apply(
        &mut self,
        world: &mut PhysicsWorld,
        body: &Body,
        s: &State,
        desired: &[Quat],
        dt: f32,
    ) {
        let trunk = [h::PELVIS, h::ABDOMEN, h::CHEST];
        let now: Vec<Vec3> = trunk.iter().map(|&i| s.vel[i]).collect();
        let jolt = if self.last.len() == now.len() {
            now.iter()
                .zip(&self.last)
                .map(|(a, b)| (*a - *b - Vec3::new(0.0, -9.81 * dt, 0.0)).length())
                .fold(0.0f32, f32::max)
        } else {
            0.0
        };
        self.last = now;
        let tilt = (s.rot[h::CHEST] * Vec3::Y).y.clamp(-1.0, 1.0).acos();
        if jolt > ASSIST_GATE_JOLT || tilt > ASSIST_GATE_TILT {
            self.off_for = ASSIST_GATE_SECS;
            self.bias = [Vec3::ZERO; 2];
        }
        if self.off_for > 0.0 {
            self.off_for -= dt;
            return;
        }
        for (k, i) in [h::PELVIS, h::CHEST].into_iter().enumerate() {
            let tau = tilt_torque(
                s.rot[i],
                desired[i],
                s.ang[i],
                ASSIST_CAP,
                0.0,
                &mut self.bias[k],
                assist_bias(),
                0.15,
                (ASSIST_K, ASSIST_D),
                dt,
            );
            self.torque[k] = tau;
            if tau != Vec3::ZERO
                && let Ok(mut b) = world.body_mut(body.parts[i])
            {
                let _ = b.add_torque(tau.into());
            }
        }
    }
}

/// The assist's bias on a lab course (s, `MARCH_ASSIST_BIAS`; 0, none, the game's for march and the
/// run), at most 0.15 rad as the game's.
fn assist_bias() -> f32 {
    static ONCE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *ONCE.get_or_init(|| {
        std::env::var("MARCH_ASSIST_BIAS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0)
    })
}

/// Whether the lab's courses have the game's assist (`MARCH_ASSIST=1`).
fn assisted() -> bool {
    static ONCE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ONCE.get_or_init(|| std::env::var("MARCH_ASSIST").is_ok_and(|v| v.trim() == "1"))
}

/// What a walk did on the lab's course (`course`).
#[derive(Clone, Debug, Default)]
pub struct Course {
    /// Seconds before it fell (none: it never did), and where.
    pub fell: Option<(f32, Vec3)>,
    /// Its speed on the flat before the kerb, m/s.
    pub flat_speed: f32,
    /// The pelvis's height on the flat: its range, m.
    pub bob: f32,
    /// The head's pitch and roll on the flat, their spread (standard deviation), rad.
    pub head_pitch_sd: f32,
    pub head_roll_sd: f32,
    /// The arms' mean speed against the chest on the flat, rad/s (a flail metric).
    pub arm_speed: f32,
    /// Up onto the kerb and down off it, over the bar: both feet past each.
    pub kerb_up: bool,
    pub kerb_down: bool,
    pub bar: bool,
    /// From the stop's command to standing still (seconds), and how far it went meanwhile (m).
    pub stop_secs: f32,
    pub stop_m: f32,
    /// Standing still: the centre of mass's sway (its largest distance from its mean), m.
    pub sway: f32,
    /// The quarter turn on the spot: seconds to face within 0.1 rad, and how far it wandered.
    pub turn_secs: f32,
    pub turn_drift: f32,
    pub steps: u32,
}

/// A variation of the course: the flat floor alone for 16 s (no kerb, bar, stop or turn), a
/// speed other than the style's, a shove at the chest at a time, the walk's heading.
#[derive(Clone, Copy, Debug, Default)]
pub struct Trial {
    pub flat: bool,
    pub speed: Option<f32>,
    pub push: Option<(f32, Vec3)>,
    pub yaw: f32,
    /// On the flat: the heading turned by this much (rad) at 7 s, walking on.
    pub turn: f32,
    /// The town's course instead (not `flat`): its own kerb, 0.15 m up a 0.4 m slope at 6 m
    /// and down one at 10 m, then a square step 0.15 m high and 2 m deep from 13 m, as the
    /// pictures' (D-183).
    pub town: bool,
    /// The town's kerb's height, m (0: 0.15).
    pub kerb: f32,
    /// On the flat: the floor rising this much a metre along +z (0.045: the hills' steepest,
    /// D-186; negative falls), the walk going up it, down it or, turned, across.
    pub slope: f32,
}

/// The lab's course for a robot (D-183): stand 1.5 s; walk straight down a 200 m floor; a kerb
/// 0.15 m high from 6 to 10 m (up, then down); a bar 0.15 m high and 0.1 deep at 13 m; stop at
/// 16 m; stand 3 s; a quarter turn left on the spot; stand 3 s. `frame` sees every tick.
pub fn course(
    spec: std::sync::Arc<h::Spec>,
    style: Style,
    tune: Tune,
    trial: Trial,
    frame: impl FnMut(&PhysicsWorld, &Body, f32),
) -> Result<Course, Box<dyn std::error::Error>> {
    course_with(spec, style, tune, trial, None, frame)
}

/// `course` with the walk corrected by a policy (`march_env`, the overnight training's).
pub fn course_with(
    spec: std::sync::Arc<h::Spec>,
    style: Style,
    tune: Tune,
    trial: Trial,
    policy: Option<&crate::policy::Policy>,
    mut frame: impl FnMut(&PhysicsWorld, &Body, f32),
) -> Result<Course, Box<dyn std::error::Error>> {
    use crate::world::{DT, floor, new_world};
    let mut world = new_world(1)?;
    // (the static bodies a foot may stand on, for a policy's observation)
    let mut ground: Vec<BodyId> = Vec::new();
    if trial.slope != 0.0 && trial.flat {
        // (a floor tilted about x through the start, its top there at 0)
        let q = glam::Quat::from_rotation_x(-trial.slope.atan());
        let c = q * glam::Vec3::new(0.0, -0.5, 0.0);
        let shape = Shape::new_box(glam::Vec3::new(100.0, 0.5, 100.0).into()).expect("a box");
        ground.push(
            world.create_body(
                &shape,
                &BodySettings::new_static()
                    .position(RVec3::new(c.x, c.y, c.z))
                    .rotation(q.into())
                    .friction(0.9),
            )?,
        );
    } else {
        ground.push(floor(&mut world)?);
    }
    let slab =
        |world: &mut PhysicsWorld, z0: f32, z1: f32, hgt: f32| -> Result<BodyId, BodyError> {
            let half = glam::Vec3::new(3.0, hgt / 2.0, (z1 - z0) / 2.0);
            let shape = Shape::new_box(half.into()).expect("a box");
            world.create_body(
                &shape,
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, hgt / 2.0, (z0 + z1) / 2.0))
                    .friction(0.9),
            )
        };
    let flat_only = trial.flat;
    if trial.town && !flat_only {
        // (the town's kerb: a flat top from the slopes' tops, each slope a box tilted as the
        // town's sidewalk edges are, `city::KERB_SLOPE` wide)
        let (h, w) = (if trial.kerb > 0.0 { trial.kerb } else { 0.15 }, 0.4f32);
        ground.push(slab(&mut world, 6.0 + w, 10.0 - w, h)?);
        for (z0, dir) in [(6.0f32, 1.0f32), (10.0, -1.0)] {
            let theta = h.atan2(w);
            let t = 0.1;
            let len = (w * w + h * h).sqrt();
            // (the slope's surface from (z0, 0) to (z0 + dir w, h); the box under it)
            let mid_z = z0 + dir * w / 2.0 + dir * t * theta.sin();
            let mid_y = h / 2.0 - t * theta.cos();
            let shape = Shape::new_box(glam::Vec3::new(3.0, t, len / 2.0).into()).expect("a box");
            ground.push(
                world.create_body(
                    &shape,
                    &BodySettings::new_static()
                        .position(RVec3::new(0.0, mid_y, mid_z))
                        .rotation(glam::Quat::from_rotation_x(-dir * theta).into())
                        .friction(0.9),
                )?,
            );
        }
        ground.push(slab(&mut world, 13.0, 15.0, 0.15)?);
    } else if !flat_only {
        ground.push(slab(&mut world, 6.0, 10.0, 0.15)?);
        ground.push(slab(&mut world, 13.0, 13.1, 0.15)?);
    }
    let mut act = vec![0.0f32; crate::learn::ACT_LEN];
    let mut ticks = 0u32;
    let settings = h::settings_for(&spec, 1.0, true);
    let body = h::spawn_with(&mut world, spec, &settings, Vec3::ZERO, trial.yaw)?;
    let mut w = Walker::new(&world, &body, style);
    w.set_tune(tune);
    let ahead = forward(trial.yaw);
    let speed = trial.speed.unwrap_or(style.speed);
    let mut pushed = false;
    let mut path_at = Vec3::ZERO;
    let mut path_len = 0.0f32;
    let mut out = Course::default();
    let mut t = 0.0f32;
    let mut cmd = Command {
        speed: 0.0,
        heading: trial.yaw,
    };
    let (mut flat_from, mut flat_to) = (None, None);
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    let mut heads: Vec<(f32, f32)> = Vec::new();
    let mut arm_sum = 0.0;
    let mut arm_n = 0;
    let mut stop_at: Option<(f32, Vec3)> = None;
    let mut stood: Option<f32> = None;
    let mut sway: Vec<Vec3> = Vec::new();
    let mut turn_at: Option<(f32, Vec3)> = None;
    let mut assist = Assist::default();
    while t < 40.0 {
        let s = State::read(&world, &body);
        let pelvis = s.pos[h::PELVIS];
        let com = s.centre_of_mass();
        if s.upright() < 0.6 || s.pos[h::HEAD].y < 1.2 {
            out.fell = Some((t, pelvis));
            break;
        }
        let feet = [w.ankle(&s, 0), w.ankle(&s, 1)];
        if feet.iter().all(|a| a.z > 6.3 && a.y > 0.15 + 0.04) {
            out.kerb_up = true;
        }
        if out.kerb_up && feet.iter().all(|a| a.z > 10.3 && a.y < 0.15) {
            out.kerb_down = true;
        }
        if (!trial.town && feet.iter().all(|a| a.z > 13.3))
            || (trial.town && feet.iter().all(|a| a.z > 15.3 && a.y < 0.15))
        {
            out.bar = true;
        }
        // the flat: 1.5 to 5 m (on the flat course, the speed from 6 to 16 s)
        if flat_only {
            if t >= 6.0 && flat_from.is_none() {
                flat_from = Some(t);
                out.flat_speed = -pelvis.dot(ahead);
                path_at = Vec3::new(pelvis.x, 0.0, pelvis.z);
            }
            if flat_from.is_some() && flat_to.is_none() && trial.turn != 0.0 {
                let here = Vec3::new(pelvis.x, 0.0, pelvis.z);
                path_len += here.distance(path_at);
                path_at = here;
            }
            if t >= 16.0 && flat_to.is_none() {
                flat_to = Some(t);
                out.flat_speed += pelvis.dot(ahead);
                out.flat_speed /= 10.0;
                if trial.turn != 0.0 {
                    out.flat_speed = path_len / 10.0;
                }
                break;
            }
            if let Some((tp, impulse)) = trial.push
                && t >= tp
                && !pushed
            {
                pushed = true;
                world
                    .body_mut(body.parts[h::CHEST])?
                    .add_impulse(impulse.into())?;
            }
        } else {
            if pelvis.z > 1.5 && flat_from.is_none() {
                flat_from = Some(t);
            }
            if pelvis.z > 5.0 && flat_to.is_none() {
                flat_to = Some(t);
            }
        }
        if flat_from.is_some() && flat_to.is_none() {
            lo = lo.min(pelvis.y);
            hi = hi.max(pelvis.y);
            let hq = s.rot[h::HEAD];
            let fwd = hq * Vec3::Z;
            let side = hq * Vec3::X;
            heads.push((fwd.y.asin(), side.y.asin()));
            for (p, c) in [
                (h::UPPER_ARM_L, h::CHEST),
                (h::UPPER_ARM_R, h::CHEST),
                (h::FOREARM_L, h::UPPER_ARM_L),
                (h::FOREARM_R, h::UPPER_ARM_R),
            ] {
                arm_sum += (s.ang[p] - s.ang[c]).length();
                arm_n += 1;
            }
        }
        // the script
        if flat_only {
            cmd.speed = if t < 1.5 { 0.0 } else { speed };
            if trial.turn != 0.0 && t >= 7.0 {
                cmd.heading = trial.yaw + trial.turn;
            }
        } else if t < 1.5 {
            cmd.speed = 0.0;
        } else if stop_at.is_none() && pelvis.z < 16.0 {
            cmd.speed = speed;
        } else if stop_at.is_none() {
            cmd.speed = 0.0;
            stop_at = Some((t, pelvis));
        }
        if !flat_only
            && let Some((t0, p0)) = stop_at
            && stood.is_none()
            && w.mode == Mode::Stand
            && s.com_velocity().length() < 0.1
        {
            stood = Some(t);
            out.stop_secs = t - t0;
            out.stop_m = Vec3::new(pelvis.x - p0.x, 0.0, pelvis.z - p0.z).length();
        }
        if let Some(t1) = stood {
            if t - t1 < 3.0 {
                sway.push(Vec3::new(com.x, 0.0, com.z));
            } else if turn_at.is_none() {
                turn_at = Some((t, pelvis));
                cmd.heading = std::f32::consts::FRAC_PI_2;
            }
        }
        if let Some((t2, p2)) = turn_at {
            let facing = yaw_of(s.rot[h::PELVIS]);
            if out.turn_secs == 0.0
                && angle_diff(facing, cmd.heading).abs() < 0.1
                && w.mode == Mode::Stand
            {
                out.turn_secs = t - t2;
                out.turn_drift = Vec3::new(pelvis.x - p2.x, 0.0, pelvis.z - p2.z).length();
            }
            if t - t2 > 8.0 {
                break;
            }
        }
        if trace() && (t * 60.0).round() as i64 % trace_every() == 0 {
            let fa = [w.ankle(&s, 0), w.ankle(&s, 1)];
            if assisted() {
                let side = left(yaw_of(s.rot[h::PELVIS]));
                println!(
                    "assist pitch torque pelvis {:.0} chest {:.0} N·m",
                    assist.torque[0].dot(side),
                    assist.torque[1].dot(side)
                );
            }
            println!(
                "t {t:5.2} {:?} st {} pelvis {:.2} {:.2} {:.2} com {:.2} {:.2} v {:.2} {:.2} up {:.2} feet L {:.2} {:.2} {:.2} R {:.2} {:.2} {:.2} hold {:.2} {:.2} {:.2} tgt {:.2} {:.2} {:.2} P* {:.2} {:.2} {:.2} rollL {:.3} rollR {:.3} pelroll {:.3}",
                w.mode,
                w.stance,
                pelvis.x,
                pelvis.y,
                pelvis.z,
                com.x,
                com.z,
                s.com_velocity().x,
                s.com_velocity().z,
                s.upright(),
                fa[0].x,
                fa[0].y,
                fa[0].z,
                fa[1].x,
                fa[1].y,
                fa[1].z,
                w.hold.x,
                w.hold.y,
                w.hold.z,
                w.swing_target.get().x,
                w.swing_target.get().y,
                w.swing_target.get().z,
                w.pelvis_target.get().x,
                w.pelvis_target.get().y,
                w.pelvis_target.get().z,
                (s.rot[h::FOOT_L] * Vec3::X).y,
                (s.rot[h::FOOT_R] * Vec3::X).y,
                (s.rot[h::PELVIS] * Vec3::X).y
            );
        }
        match policy {
            Some(p) => {
                // (a decision every `repeat` ticks, held between, as it trained)
                if ticks % p.repeat.max(1) == 0 {
                    let obs = crate::march_env::observe(&world, &body, &s, &ground, &w, &cmd, &act);
                    act = p.act(&obs);
                }
                crate::march_env::drive(&mut world, &body, &s, &mut w, &cmd, &act, p.share);
            }
            None => {
                let desired = w.decide(&world, &s, &cmd, DT);
                control::drive(&mut world, &body, &s, &desired)?;
                if assisted() {
                    assist.apply(&mut world, &body, &s, &desired, DT);
                }
            }
        }
        ticks += 1;
        let _ = world.step(DT)?;
        t += DT;
        frame(&world, &body, t);
    }
    if let (Some(a), Some(b)) = (flat_from, flat_to)
        && !flat_only
    {
        out.flat_speed = 3.5 / (b - a);
    }
    out.bob = if hi > lo { hi - lo } else { 0.0 };
    let sd = |xs: Vec<f32>| -> f32 {
        if xs.is_empty() {
            return 0.0;
        }
        let m = xs.iter().sum::<f32>() / xs.len() as f32;
        (xs.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / xs.len() as f32).sqrt()
    };
    out.head_pitch_sd = sd(heads.iter().map(|h| h.0).collect());
    out.head_roll_sd = sd(heads.iter().map(|h| h.1).collect());
    out.arm_speed = if arm_n > 0 {
        arm_sum / arm_n as f32
    } else {
        0.0
    };
    if !sway.is_empty() {
        let m = sway.iter().copied().sum::<Vec3>() / sway.len() as f32;
        out.sway = sway.iter().map(|p| (*p - m).length()).fold(0.0, f32::max);
    }
    out.steps = w.steps;
    Ok(out)
}

/// Which kerb slopes a foot is put down on, pitched to them (`MARCH_SLOPES`: "both", "up",
/// "down"); none, the default: a foot goes down only on ground within `GENTLE` (measured on the
/// town's course, D-183: with "both" only march went further, glide and cautious fell at the
/// slope's foot).
fn slopes() -> Option<&'static str> {
    static ONCE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| std::env::var("MARCH_SLOPES").ok())
        .as_deref()
}

fn trace_every() -> i64 {
    std::env::var("MARCH_TRACE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(6)
}

fn trace() -> bool {
    std::env::var_os("MARCH_TRACE").is_some()
}

/// `lab march [STYLE] [BODY]`: each walk (or the one named) on the course, its numbers.
pub fn run(style: Option<&str>, body: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    let spec = h::Spec::from_name(body.unwrap_or("bodies/trooper.gmbd"))?;
    let styles: Vec<Style> = match style {
        Some(n) => vec![Style::named(n).ok_or(format!("no walk {n}"))?],
        None => Style::ALL.to_vec(),
    };
    for st in styles {
        // (`MARCH_TOWN=1`: the town's course, its sloped kerb and the pictures' step)
        let town = std::env::var_os("MARCH_TOWN").is_some();
        // (`MARCH_SPEED`: a pace other than the style's, m/s)
        let speed = std::env::var("MARCH_SPEED")
            .ok()
            .and_then(|v| v.parse().ok());
        // (`MARCH_SLOPE=0.045`: 16 s on a floor sloping that much, `MARCH_YAW` the way across)
        let num = |k: &str| -> f32 {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.0)
        };
        let slope = num("MARCH_SLOPE");
        let st = style_from_env(st);
        let trial = Trial {
            town,
            speed,
            slope,
            flat: slope != 0.0 || num("MARCH_TURN") != 0.0,
            yaw: num("MARCH_YAW"),
            turn: num("MARCH_TURN"),
            ..Trial::default()
        };
        let tune = tune_from_env(Tune::for_style(st.name))?;
        let c = course(spec.clone(), st, tune, trial, |_, _, _| {})?;
        println!(
            "{:<9} fell {:<16} flat {:.2} m/s  bob {:.3} m  head pitch sd {:.3} roll sd {:.3}  arms {:.2} rad/s  kerb up {} down {}  bar {}  stop {:.2} s {:.2} m  sway {:.3} m  turn {:.2} s drift {:.2} m  steps {}",
            st.name,
            c.fell
                .map(|(t, p)| format!("{t:.1}s z{:.1}", p.z))
                .unwrap_or("no".into()),
            c.flat_speed,
            c.bob,
            c.head_pitch_sd,
            c.head_roll_sd,
            c.arm_speed,
            c.kerb_up,
            c.kerb_down,
            c.bar,
            c.stop_secs,
            c.stop_m,
            c.sway,
            c.turn_secs,
            c.turn_drift,
            c.steps
        );
    }
    Ok(())
}

/// `st` with the knobs `MARCH_HEIGHT`, `MARCH_STEP`, `MARCH_DOUBLE`, `MARCH_LEAN`, `MARCH_PITCH`,
/// `MARCH_TURN_SLOW`, `MARCH_ROUGH_PACE` and `MARCH_SPEED_STYLE` set in place of its own, to try a
/// style (`lab march`, `lab march-search`).
pub fn style_from_env(mut st: Style) -> Style {
    for (k, v) in [
        ("MARCH_HEIGHT", &mut st.height),
        ("MARCH_STEP", &mut st.step),
        ("MARCH_DOUBLE", &mut st.double),
        ("MARCH_LEAN", &mut st.lean),
        ("MARCH_PITCH", &mut st.pitch),
        ("MARCH_TURN_SLOW", &mut st.turn_slow),
        ("MARCH_ROUGH_PACE", &mut st.rough_pace),
        ("MARCH_SPEED_STYLE", &mut st.speed),
    ] {
        if let Some(x) = std::env::var(k).ok().and_then(|x| x.parse().ok()) {
            *v = x;
        }
    }
    st
}

/// `tune` with the knobs `MARCH_TUNE=knob=x,knob=x` names changed, to try one (`lab march`, and the
/// first of `lab march-search`'s pool).
pub fn tune_from_env(mut tune: Tune) -> Result<Tune, Box<dyn std::error::Error>> {
    for kv in std::env::var("MARCH_TUNE").unwrap_or_default().split(',') {
        let Some((k, v)) = kv.split_once('=') else {
            continue;
        };
        let v: f32 = v.trim().parse()?;
        match k.trim() {
            "kb" => tune.kb = v,
            "kc" => tune.kc = v,
            "lead" => tune.lead = v,
            "push" => tune.push = v,
            "ramp" => tune.ramp = v,
            "consistent" => tune.consistent = v,
            "track_max" => tune.track_max = v,
            "kv" => tune.kv = v,
            "ankle" => tune.ankle = v,
            "step" => tune.step = v,
            "double" => tune.double = v,
            "height" => tune.height = v,
            "sync" => tune.sync = v,
            "swing_damp" => tune.swing_damp = v,
            "gap" => tune.gap = v,
            "lean" => tune.lean = v,
            "pace_k" => tune.pace_k = v,
            "replan" => tune.replan = v,
            "ease" => tune.ease = v,
            "vel_lag" => tune.vel_lag = v,
            "drop" => tune.drop = v,
            other => return Err(format!("no knob {other}").into()),
        }
    }
    Ok(tune)
}

/// `lab march-policy FILE [STYLE]`: a robot walk with the learned correction in FILE (`""`: the
/// walk alone, for comparison; STYLE: the walk, else the policy's own) on the courses the training
/// aims at, each a line, then one line to pick snapshots by: how many it finished (on its feet to
/// the end) and how far it got in all. The courses: the lab's (kerb, bar, stop, turn), the town's
/// (its sloped kerb and the square step), the town's kerb 0.12 m high and come at aslant, the hills
/// (D-186: 2.3% as dev has them and 4.5%, each up, down and across), and the flat with a shove.
pub fn policy_courses(path: &str, style: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    let policy = if path.is_empty() {
        None
    } else {
        Some(crate::policy::Policy::load(std::path::Path::new(path))?)
    };
    let name = style
        .map(str::to_string)
        .or_else(|| policy.as_ref().map(|p| p.body.clone()))
        .unwrap_or_else(|| "march".into());
    let st = Style::named(&name).ok_or(format!("no walk {name}"))?;
    let spec = h::Spec::from_name("bodies/trooper.gmbd")?;
    let mut trials: Vec<(&str, Trial)> = vec![
        ("lab course", Trial::default()),
        (
            "town course",
            Trial {
                town: true,
                ..Trial::default()
            },
        ),
        (
            "town kerb 0.12 m",
            Trial {
                town: true,
                kerb: 0.12,
                ..Trial::default()
            },
        ),
        (
            "town aslant 0.3 rad",
            Trial {
                town: true,
                yaw: 0.3,
                ..Trial::default()
            },
        ),
    ];
    for (label, slope, yaw) in [
        ("hill 2.3% up", 0.023f32, 0.0f32),
        ("hill 2.3% down", -0.023, 0.0),
        ("hill 2.3% across", 0.023, 1.2),
        ("hill 4.5% up", 0.045, 0.0),
        ("hill 4.5% down", -0.045, 0.0),
        ("hill 4.5% across", 0.045, 1.2),
    ] {
        trials.push((
            label,
            Trial {
                flat: true,
                slope,
                yaw,
                ..Trial::default()
            },
        ));
    }
    trials.push((
        "flat, shoved 60 N s from the side",
        Trial {
            flat: true,
            push: Some((8.0, Vec3::new(60.0, 0.0, 0.0))),
            ..Trial::default()
        },
    ));
    let (mut finished, mut far_all) = (0, 0.0f32);
    for (label, tr) in &trials {
        let c = course_with(
            spec.clone(),
            st,
            Tune::for_style(st.name),
            *tr,
            policy.as_ref(),
            |_, _, _| {},
        )?;
        // (how far: down the course to where it fell, or all of it; on the flat, its seconds up
        // at its pace)
        let far = match c.fell {
            Some((_, p)) if !tr.flat => p.z.clamp(0.0, 16.0),
            None if !tr.flat => 16.0,
            Some((t, _)) => (t - 1.5).max(0.0) * st.speed,
            None => 14.5 * st.speed,
        };
        if c.fell.is_none() {
            finished += 1;
        }
        far_all += far;
        println!(
            "{label:<34} fell {:<14} far {far:5.1} m  speed {:.2} m/s{}",
            c.fell
                .map(|(t, p)| format!("{t:.1}s z{:.1}", p.z))
                .unwrap_or("no".into()),
            c.flat_speed,
            if tr.flat {
                String::new()
            } else {
                format!(
                    "  kerb up {} down {}  bar {}",
                    c.kerb_up, c.kerb_down, c.bar
                )
            }
        );
    }
    println!(
        "march-policy {}: {} {finished} of {} finished, {far_all:.1} m in all",
        if path.is_empty() {
            "(the walk alone)"
        } else {
            path
        },
        st.name,
        trials.len()
    );
    Ok(())
}

impl Course {
    /// One number for the search: seconds on its feet, metres made down the course, each part of
    /// the course done, less the pace missed.
    pub fn score(&self, style: &Style, trial: &Trial) -> f32 {
        if trial.flat {
            let t = self.fell.map_or(16.0, |f| f.0);
            let speed = if self.fell.is_none() {
                self.flat_speed
            } else {
                0.0
            };
            return t - 20.0 * (speed - trial.speed.unwrap_or(style.speed)).abs();
        }
        // (on a course with kerbs: how far down it got, half a point a metre (all of it, 16 m, if
        // it never fell), each part done 1.5, its seconds up a fifth each; its pace is the flat
        // trials' to judge, as here the ramp up to it is in the measure)
        let far = self.fell.map_or(16.0, |f| f.1.z.clamp(0.0, 16.0));
        let t = self.fell.map_or(40.0, |f| f.0) * 0.2;
        let parts = [self.kerb_up, self.kerb_down, self.bar]
            .iter()
            .filter(|&&b| b)
            .count() as f32;
        let stopped = if self.stop_secs > 0.0 { 1.0 } else { 0.0 };
        let turned = if self.turn_secs > 0.0 { 1.0 } else { 0.0 };
        0.5 * far + t + 1.5 * (parts + stopped + turned)
    }
}

/// `lab march-search STYLE N [BODY]`: N random tunes (a seeded stream, so a run repeats) on the
/// course, the best ten printed with their numbers.
pub fn search(style: &str, n: usize, body: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    let spec = h::Spec::from_name(body.unwrap_or("bodies/trooper.gmbd"))?;
    let st = style_from_env(Style::named(style).ok_or(format!("no walk {style}"))?);
    // (the run, D-197's addition, robotrun: its standing leg's lead and the pelvis's push searched too, the
    // knobs a faster gait needs, which the walks' searches held at 0)
    let run = st.name == "run";
    let mut rng = 0x9e37_79b9u32 ^ (n as u32);
    let mut draw = move || {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        (rng as f32) / (u32::MAX as f32)
    };
    // (each tune judged by its worst over these: the style's pace, a slower one, a shove from the
    // side and one from behind mid-walk, a turned start)
    let trials = |full: bool| -> Vec<Trial> {
        let mut v = vec![
            Trial {
                flat: true,
                ..Trial::default()
            },
            Trial {
                flat: true,
                // (the run's slower trial: three fifths of its pace, as it slows into a turn)
                speed: Some(if run { 0.6 * st.speed } else { 1.0 }),
                ..Trial::default()
            },
            Trial {
                flat: true,
                push: Some((8.0, Vec3::new(60.0, 0.0, 0.0))),
                ..Trial::default()
            },
            Trial {
                flat: true,
                push: Some((9.0, Vec3::new(0.0, 0.0, 60.0))),
                ..Trial::default()
            },
            Trial {
                flat: true,
                yaw: 0.6,
                ..Trial::default()
            },
            Trial {
                flat: true,
                turn: 1.57,
                ..Trial::default()
            },
            Trial {
                flat: true,
                turn: -1.57,
                ..Trial::default()
            },
            // (margins: the other side's shove, the pace a tenth either way, turned the other way)
            Trial {
                flat: true,
                push: Some((8.5, Vec3::new(-60.0, 0.0, 0.0))),
                ..Trial::default()
            },
            Trial {
                flat: true,
                speed: Some(st.speed * 1.1),
                ..Trial::default()
            },
            Trial {
                flat: true,
                speed: Some(st.speed * 0.9),
                turn: 0.8,
                ..Trial::default()
            },
            Trial {
                flat: true,
                yaw: -0.6,
                push: Some((10.0, Vec3::new(30.0, 0.0, -40.0))),
                ..Trial::default()
            },
        ];
        if full {
            v.push(Trial::default());
            v.push(Trial {
                town: true,
                ..Trial::default()
            });
            // (`MARCH_HILLS=1`: the hills' steepest, 4.5%, up, down and across)
            if std::env::var_os("MARCH_HILLS").is_some() {
                // (the run on the town's hills as dev has them, 1 m: 2.3% at the steepest)
                let g = if run { 0.023 } else { 0.045 };
                for (slope, yaw) in [(g, 0.0f32), (-g, 0.0), (g, 1.2)] {
                    v.push(Trial {
                        flat: true,
                        slope,
                        yaw,
                        ..Trial::default()
                    });
                }
            }
            // (`MARCH_TOWN3=1`: the town's kerb lower, and come at aslant, too)
            if std::env::var_os("MARCH_TOWN3").is_some() {
                v.push(Trial {
                    town: true,
                    kerb: 0.12,
                    ..Trial::default()
                });
                v.push(Trial {
                    town: true,
                    yaw: 0.3,
                    ..Trial::default()
                });
            }
        }
        v
    };
    let judge = |tune: &Tune| -> (f32, Vec<Course>) {
        let mut worst = f32::MAX;
        let mut all = Vec::new();
        // (the run: every trial it stays up on first, then its speed: 12 points a fall, 4 a m/s of
        // its mean speed on the straight flat trials it finished; judged by its worst trial, as the
        // walks are, a run took the slowest that never fell, 0.93 m/s)
        let (mut falls, mut speeds) = (0u32, Vec::new());
        for tr in trials(std::env::var("MARCH_FULL").is_ok()) {
            match course(spec.clone(), st, *tune, tr, |_, _, _| {}) {
                Ok(c) => {
                    worst = worst.min(c.score(&st, &tr));
                    if c.fell.is_some() {
                        falls += 1;
                    } else if tr.flat && tr.turn == 0.0 && tr.slope == 0.0 {
                        speeds.push(c.flat_speed);
                    }
                    all.push(c);
                }
                Err(_) => worst = f32::MIN,
            }
        }
        if run && worst > f32::MIN {
            let mean = speeds.iter().sum::<f32>() / speeds.len().max(1) as f32;
            worst = 4.0 * mean - 12.0 * falls as f32;
        }
        (worst, all)
    };
    let r = |lo: f32, hi: f32, x: f32| lo + (hi - lo) * x;
    let random = |draw: &mut dyn FnMut() -> f32| Tune {
        kb: r(0.8, 2.5, draw()),
        kc: r(0.8, 3.0, draw()),
        swing_damp: r(0.03, 0.1, draw()),
        replan: r(0.4, 0.9, draw()),
        ease: r(0.1, 1.0, draw()),
        gap: r(0.1, 0.16, draw()),
        vel_lag: r(0.0, 0.08, draw()),
        ankle: if draw() < 0.5 {
            1.0
        } else {
            r(0.0, 1.0, draw())
        },
        kv: r(0.0, 1.5, draw()),
        lead: 0.0,
        consistent: if draw() < 0.7 { 1.0 } else { 0.0 },
        ramp: r(0.2, 1.2, draw()),
        sync: r(0.5, 3.0, draw()),
        track_max: r(0.05, 0.25, draw()),
        stand_kp: 0.8,
        stand_kd: 0.15,
        stand_max: 0.06,
        lean: r(-0.05, 0.1, draw()),
        step: r(0.75, 1.1, draw()),
        double: r(0.6, 1.6, draw()),
        height: r(-0.03, 0.03, draw()),
        drop: 0.0,
        push: 0.0,
        pace_k: 0.0,
    };
    let random = |draw: &mut dyn FnMut() -> f32| {
        let mut t = random(draw);
        if run {
            t.lead = if draw() < 0.5 {
                0.0
            } else {
                r(0.0, 1.0, draw())
            };
            t.push = if draw() < 0.5 {
                0.0
            } else {
                r(0.0, 0.3, draw())
            };
            t.step = r(0.8, 1.3, draw());
            t.kb = r(1.0, 2.2, draw());
            t.pace_k = if draw() < 0.3 {
                0.0
            } else {
                r(0.0, 0.3, draw())
            };
            t.height = r(-0.08, 0.04, draw());
            t.lean = r(-0.1, 0.1, draw());
            t.double = r(0.6, 2.0, draw());
        }
        t
    };
    // (a random start, then rounds that nudge the best ten)
    let rounds: usize = std::env::var("MARCH_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4);
    let mut pool: Vec<Tune> = vec![tune_from_env(Tune::for_style(style))?, Tune::default()];
    for _ in 1..n {
        pool.push(random(&mut draw));
    }
    let mut ranked: Vec<(f32, Tune, Vec<Course>)> = Vec::new();
    for round in 0..=rounds {
        let results = std::sync::Mutex::new(Vec::new());
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..6 {
                scope.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= pool.len() {
                            break;
                        }
                        let (score, all) = judge(&pool[i]);
                        results.lock().expect("results").push((score, pool[i], all));
                    }
                });
            }
        });
        ranked.extend(results.into_inner().expect("results"));
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        ranked.truncate(10);
        println!("round {round}: best {:.1}", ranked[0].0);
        if round == rounds {
            break;
        }
        // nudges: each of the best ten, 6 times, every knob moved by up to a tenth of its range
        pool.clear();
        for (_, t, _) in ranked.iter() {
            for _ in 0..6 {
                let mut x = *t;
                let mut j = |v: &mut f32, lo: f32, hi: f32| {
                    *v = (*v + (draw() - 0.5) * 0.2 * (hi - lo)).clamp(lo, hi);
                };
                j(&mut x.kb, 0.5, 3.0);
                j(&mut x.kc, 0.5, 3.5);
                j(&mut x.swing_damp, 0.0, 0.15);
                j(&mut x.replan, 0.3, 0.95);
                j(&mut x.ease, 0.05, 1.0);
                j(&mut x.gap, 0.09, 0.17);
                j(&mut x.vel_lag, 0.0, 0.1);
                j(&mut x.ankle, 0.0, 1.0);
                j(&mut x.kv, 0.0, 2.0);
                j(&mut x.ramp, 0.2, 1.5);
                j(&mut x.sync, 0.3, 3.5);
                j(&mut x.track_max, 0.03, 0.3);
                j(&mut x.lean, -0.08, 0.15);
                j(&mut x.step, 0.7, 1.2);
                j(&mut x.double, 0.5, 1.8);
                if run {
                    j(&mut x.height, -0.1, 0.05);
                } else {
                    j(&mut x.height, -0.04, 0.04);
                }
                j(&mut x.drop, 0.0, 1.0);
                j(&mut x.push, 0.0, 0.3);
                if run {
                    j(&mut x.lead, 0.0, 1.0);
                    j(&mut x.pace_k, 0.0, 0.4);
                }
                pool.push(x);
            }
        }
    }
    for (score, tune, all) in ranked.iter() {
        println!("{score:6.1}  {tune:?}");
        for c in all {
            println!(
                "        fell {:?} flat {:.2} kerb {} {} bar {} stop {:.1}s turn {:.1}s",
                c.fell.map(|f| (f.0, f.1.z)),
                c.flat_speed,
                c.kerb_up,
                c.kerb_down,
                c.bar,
                c.stop_secs,
                c.turn_secs
            );
        }
    }
    Ok(())
}

/// `lab march-test lift`: standing 2 s, then on the right foot with the left held up 15 cm for 5 s;
/// the centre of mass's distance from the standing foot, the pelvis's roll, each half second.
pub fn test(what: &str) -> Result<(), Box<dyn std::error::Error>> {
    use crate::world::{DT, floor, new_world};
    if what == "rise-starts" {
        for st in rise_starts() {
            let (ok, sc, spin) = try_rise(st, &found_keys(), &found_roll())?;
            println!("{st:?}: stood {ok} score {sc:.2} spin {spin:.1} rad/s");
        }
        return Ok(());
    }
    if let Some(n) = what.strip_prefix("rise-search2") {
        rise_search2(n.trim_start_matches('-').parse().unwrap_or(20))?;
        return Ok(());
    }
    if let Some(how) = what.strip_prefix("rise") {
        rise_test(how.trim_start_matches('-'))?;
        return Ok(());
    }
    if what == "shove" {
        for style in Style::ALL {
            let mut row = Vec::new();
            for n in [40.0f32, 80.0, 120.0, 160.0, 200.0] {
                for dir in [Vec3::Z, -Vec3::Z, Vec3::X] {
                    row.push(if shove_test(style, dir * n)? {
                        '.'
                    } else {
                        'X'
                    });
                }
            }
            println!(
                "{:<9} shoves 40..200 N·s (front, back, side each): {}",
                style.name,
                row.iter().collect::<String>()
            );
        }
        return Ok(());
    }
    let spec = h::Spec::from_name("bodies/trooper.gmbd")?;
    let mut world = new_world(1)?;
    floor(&mut world)?;
    let settings = h::settings_for(&spec, 1.0, true);
    let body = h::spawn_with(&mut world, spec, &settings, Vec3::ZERO, 0.0)?;
    let mut w = Walker::new(&world, &body, Style::MARCH);
    let get = |k: &str, d: f32| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    w.tune.stand_kp = get("KP", 0.8);
    w.tune.stand_kd = get("KD", 0.15);
    w.tune.stand_max = get("MAX", 0.06);
    let cmd = Command {
        speed: 0.0,
        heading: 0.0,
    };
    for i in 0..(7.0 / DT) as usize {
        let t = i as f32 * DT;
        if what == "lift" && t > 2.0 {
            w.lift = Some(0);
        }
        let s = State::read(&world, &body);
        if i % 6 == 0 && t > 1.9 && t < 3.0 {
            let com = s.centre_of_mass();
            println!(
                "    t {t:.1} pelvis x {:+.3} P* x {:+.3} com x {:+.3} vcom {:+.3} ankles {:+.3} {:+.3}",
                s.pos[h::PELVIS].x,
                w.pelvis_target.get().x,
                com.x,
                s.com_velocity().x,
                w.ankle(&s, 0).x,
                w.ankle(&s, 1).x
            );
        }
        if i % 30 == 0 {
            let com = s.centre_of_mass();
            let a = w.ankle(&s, 1);
            println!(
                "t {t:.1} com-ankleR x {:+.3} z {:+.3}  pelvis roll {:+.3} pitch {:+.3}  footL y {:.3}  up {:.2}",
                com.x - a.x,
                com.z - a.z,
                (s.rot[h::PELVIS] * Vec3::X).y,
                (s.rot[h::PELVIS] * Vec3::Z).y,
                w.ankle(&s, 0).y,
                s.upright()
            );
        }
        w.tick(&mut world, &body, &cmd, DT)?;
        let _ = world.step(DT)?;
    }
    Ok(())
}

impl Tune {
    /// The tune `search` found for each walk (D-183: `lab march-search WALK 400`, 8 rounds from the
    /// last search's best, each tune judged by its worst of twelve trials: the whole course, the
    /// pace and a tenth either way, shoves from either side and from behind, starts turned either
    /// way, walking quarter turns either way), the default for any other.
    pub fn for_style(name: &str) -> Tune {
        match name {
            "march" => Tune {
                kb: 1.0270228,
                kc: 2.881884,
                swing_damp: 0.068156324,
                replan: 0.7400629,
                ease: 0.21821009,
                gap: 0.095017515,
                vel_lag: 0.03371361,
                ankle: 1.0,
                kv: 2.0,
                lean: 0.05525683,
                lead: 0.0,
                consistent: 0.0,
                ramp: 0.83469385,
                sync: 1.8526872,
                track_max: 0.26156393,
                stand_kp: 0.8,
                stand_kd: 0.15,
                stand_max: 0.06,
                step: 1.0224419,
                double: 1.3633999,
                height: 0.03401282,
                drop: 0.0,
                push: 0.0,
                pace_k: 0.0,
            },
            "glide" => Tune {
                kb: 1.2226219,
                kc: 2.0444622,
                swing_damp: 0.046614584,
                replan: 0.5959353,
                ease: 0.8997058,
                gap: 0.10757251,
                vel_lag: 0.056108557,
                ankle: 0.8969208,
                kv: 0.44021815,
                lean: 0.071328126,
                lead: 0.0,
                consistent: 1.0,
                ramp: 0.9735599,
                sync: 0.6486213,
                track_max: 0.056252167,
                stand_kp: 0.8,
                stand_kd: 0.15,
                stand_max: 0.06,
                step: 0.8832392,
                double: 0.76026857,
                height: -0.003886742,
                drop: 0.0,
                push: 0.0,
                pace_k: 0.0,
            },
            "stomp" => Tune {
                kb: 1.6623071,
                kc: 1.7109365,
                swing_damp: 0.051975586,
                replan: 0.86309016,
                ease: 0.39430225,
                gap: 0.13245109,
                vel_lag: 0.08341859,
                ankle: 0.33590096,
                kv: 0.73773843,
                lean: -0.03742474,
                lead: 0.0,
                consistent: 1.0,
                ramp: 0.9978239,
                sync: 0.7764035,
                track_max: 0.03,
                stand_kp: 0.8,
                stand_kd: 0.15,
                stand_max: 0.06,
                step: 0.7,
                double: 1.465068,
                height: 0.021700965,
                drop: 0.08638823,
                push: 0.01885495,
                pace_k: 0.0,
            },
            "cautious" => Tune {
                kb: 1.2589742,
                kc: 3.0875568,
                swing_damp: 0.07041537,
                replan: 0.82367843,
                ease: 0.376761,
                gap: 0.11358579,
                vel_lag: 0.024151396,
                ankle: 0.6211025,
                kv: 1.2770005,
                lean: -0.0096044615,
                lead: 0.0,
                consistent: 1.0,
                ramp: 0.8772676,
                sync: 2.1334567,
                track_max: 0.1788961,
                stand_kp: 0.8,
                stand_kd: 0.15,
                stand_max: 0.06,
                step: 0.8882614,
                double: 1.567217,
                height: -0.031250954,
                drop: 0.0,
                push: 0.0,
                pace_k: 0.0,
            },
            "patrol" => Tune {
                kb: 0.97806346,
                kc: 1.853261,
                swing_damp: 0.016877575,
                replan: 0.4064203,
                ease: 0.7777936,
                gap: 0.11873134,
                vel_lag: 0.000721517,
                ankle: 0.7778059,
                kv: 0.65727973,
                lean: 0.062409405,
                lead: 0.0,
                consistent: 1.0,
                ramp: 0.78069234,
                sync: 0.4108468,
                track_max: 0.20968786,
                stand_kp: 0.8,
                stand_kd: 0.15,
                stand_max: 0.06,
                step: 0.7251252,
                double: 1.5935198,
                height: 0.0020837623,
                drop: 0.0,
                push: 0.0,
                pace_k: 0.0,
            },
            // (the run, D-197's addition, robotrun: the best of `MARCH_ASSIST=1 MARCH_FULL=1 MARCH_HILLS=1
            // MARCH_ROUNDS=6 lab march-search run 300 bodies/trooper-cyborg.gmbd`, judged first by
            // every trial on its feet, then its speed on the straight flat ones)
            "run" => Tune {
                kb: 0.9862623,
                kc: 2.696391,
                swing_damp: 0.06992099,
                replan: 0.73171073,
                ease: 0.76655835,
                gap: 0.12076484,
                vel_lag: 0.07080484,
                ankle: 0.91556317,
                kv: 1.4140147,
                lean: -0.08,
                lead: 0.0,
                consistent: 0.0,
                ramp: 0.3885864,
                sync: 2.4239,
                track_max: 0.251932,
                stand_kp: 0.8,
                stand_kd: 0.15,
                stand_max: 0.06,
                step: 1.016152,
                double: 1.2965928,
                height: 0.05,
                drop: 0.0,
                push: 0.22812338,
                pace_k: 0.030032402,
            },
            _ => Tune::default(),
        }
    }
}

/// One pose of a get-up, in the body's own frame (`Rise`): each leg's hip flexion, knee bend,
/// foot pitch against the pelvis and abduction (left, right); the trunk's bend forward at the
/// waist, its twist, the neck's bend; each arm's swing forward, its hang from the T and its elbow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub hip: [f32; 2],
    pub knee: [f32; 2],
    pub foot: [f32; 2],
    pub abd: [f32; 2],
    pub bend: f32,
    pub twist: f32,
    pub neck: f32,
    pub arm_fwd: [f32; 2],
    pub hang: [f32; 2],
    pub elbow: [f32; 2],
}

impl Pose {
    fn lerp(&self, o: &Pose, t: f32) -> Pose {
        let l = |a: f32, b: f32| a + (b - a) * t;
        let l2 = |a: [f32; 2], b: [f32; 2]| [l(a[0], b[0]), l(a[1], b[1])];
        Pose {
            hip: l2(self.hip, o.hip),
            knee: l2(self.knee, o.knee),
            foot: l2(self.foot, o.foot),
            abd: l2(self.abd, o.abd),
            bend: l(self.bend, o.bend),
            twist: l(self.twist, o.twist),
            neck: l(self.neck, o.neck),
            arm_fwd: l2(self.arm_fwd, o.arm_fwd),
            hang: l2(self.hang, o.hang),
            elbow: l2(self.elbow, o.elbow),
        }
    }

    /// Every part's orientation in the world with the pelvis turned `pelvis`.
    pub fn orientations(&self, pelvis: Quat) -> Vec<Quat> {
        let mut out = vec![Quat::IDENTITY; h::PART_COUNT];
        out[h::PELVIS] = pelvis;
        let trunk_twist = Quat::from_rotation_y(self.twist);
        out[h::ABDOMEN] = pelvis * trunk_twist * Quat::from_rotation_x(self.bend * 0.5);
        out[h::CHEST] = pelvis * trunk_twist * Quat::from_rotation_x(self.bend);
        out[h::HEAD] = out[h::CHEST] * Quat::from_rotation_x(self.neck);
        for k in 0..2 {
            let leg = Leg {
                hip: self.hip[k],
                knee: self.knee[k],
                foot: 0.0,
                abduct: self.abd[k],
            };
            let (th, sh, _) = control::leg_rotations(leg, sign(k));
            out[THIGH[k]] = pelvis * th;
            out[SHIN[k]] = pelvis * sh;
            // (the foot's pitch against the shin's: flat to the shin at 0)
            out[FOOT[k]] = pelvis * sh * Quat::from_rotation_x(self.foot[k]);
        }
        let chest = out[h::CHEST];
        for (k, (up, fore)) in [
            (h::UPPER_ARM_L, h::FOREARM_L),
            (h::UPPER_ARM_R, h::FOREARM_R),
        ]
        .into_iter()
        .enumerate()
        {
            let side = sign(k);
            let arm = chest
                * Quat::from_rotation_x(-self.arm_fwd[k])
                * Quat::from_rotation_z(-side * self.hang[k]);
            let elbow = Quat::from_axis_angle(Vec3::new(0.0, -side, 0.0), self.elbow[k]);
            out[up] = arm * h::bind_rotation(up);
            out[fore] = arm * elbow * h::bind_rotation(fore);
        }
        out
    }
}

/// A pose with both sides alike.
#[allow(clippy::too_many_arguments)]
const fn both(
    hip: f32,
    knee: f32,
    foot: f32,
    abd: f32,
    bend: f32,
    neck: f32,
    arm_fwd: f32,
    hang: f32,
    elbow: f32,
) -> Pose {
    Pose {
        hip: [hip, hip],
        knee: [knee, knee],
        foot: [foot, foot],
        abd: [abd, abd],
        bend,
        twist: 0.0,
        neck,
        arm_fwd: [arm_fwd, arm_fwd],
        hang: [hang, hang],
        elbow: [elbow, elbow],
    }
}

/// The get-up from lying face down, keyframe by keyframe (pose, seconds to reach it, seconds to
/// hold it): hands under the shoulders, push up, knees under the hips, the hips back over the
/// feet into a squat, and up.
pub const PRONE_RISE: [(Pose, f32, f32); 5] = [
    (both(0.1, 0.1, 0.0, 0.1, 0.0, 0.0, 1.2, 1.5, 1.7), 0.6, 0.3),
    (
        both(0.3, 0.2, 0.0, 0.1, 0.0, -0.3, 1.45, 1.5, 0.1),
        0.8,
        0.3,
    ),
    (
        both(1.6, 1.9, 0.3, 0.15, 0.0, -0.3, 1.45, 1.5, 0.1),
        0.9,
        0.4,
    ),
    (
        both(1.85, 2.3, -0.5, 0.2, 0.4, 0.0, 1.0, 1.5, 0.1),
        1.0,
        0.6,
    ),
    (
        both(0.2, 0.4, -0.2, 0.05, 0.1, 0.0, 0.3, 1.4, 0.3),
        1.6,
        0.4,
    ),
];

/// The roll from lying face up onto the front: the left leg bent and across, the left arm across
/// the chest, the trunk twisting the same way.
pub const ROLL: Pose = Pose {
    hip: [1.2, 0.1],
    knee: [1.5, 0.1],
    foot: [0.0, 0.0],
    abd: [-0.3, 0.1],
    bend: 0.3,
    twist: -0.25,
    neck: 0.3,
    arm_fwd: [1.6, 0.2],
    hang: [0.4, 1.4],
    elbow: [0.4, 0.2],
};

/// Getting up off the ground by the motors (D-183): lying face up, it rolls onto its front (`ROLL`);
/// face down, it plays the get-up's keys (`found_keys`), the pelvis left to the ground and the
/// joints aimed at each key's pose in turn, eased from one to the next. Once it is up, or crouched
/// with both feet flat under it (`crouched`), it is done: the walk's standing balance rises it from
/// there (`Walker::rise_from_here`). One that has not got there by its last key gives up, lies, and
/// tries again (`failed`).
#[derive(Clone, Debug, Default)]
pub struct Rise {
    t: f32,
    /// Which key it is easing toward, and the pose it eased from.
    key: usize,
    from: Option<Pose>,
    started: bool,
    rolling: bool,
    gave_up: bool,
    /// The keys and the roll it plays (a search's; none: `found_keys` and `ROLL`).
    keys: Option<Keys>,
    roll: Option<Pose>,
}

/// The shortest ease to a get-up key, s. A slower get-up searched for (eases of 0.6 s at least, the
/// centre of mass's rise past 0.8 m/s penalised) never stood in 28 rounds of 24, D-183.
pub const RISE_EASE_MIN: f32 = 0.2;
/// Each get-up key held after its ease, s.
const RISE_HOLD: f32 = 0.3;

impl Rise {
    /// A get-up playing `keys` and rolling by `roll` (a search's candidate).
    pub fn with(keys: Keys, roll: Pose) -> Rise {
        Rise {
            keys: Some(keys),
            roll: Some(roll),
            ..Rise::default()
        }
    }

    /// One tick: every part's orientation, and whether it is up (or crouched) for the walk's
    /// balance to take over.
    pub fn tick(&mut self, s: &State, _spec: &h::Spec, dt: f32) -> (Vec<Quat>, bool) {
        self.t += dt;
        let chest_fwd = (s.rot[h::CHEST] * Vec3::Z).y;
        let pelvis = s.rot[h::PELVIS];
        let lie = both(0.0, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0, 1.4, 0.2);
        // (face up: the roll first, chosen once at the start)
        if !self.started {
            self.started = true;
            self.rolling = chest_fwd > 0.3;
        }
        let roll = self.roll.unwrap_or(found_roll());
        if self.rolling {
            if chest_fwd < -0.5 {
                self.rolling = false;
                self.t = 0.0;
                self.from = Some(roll);
            } else if self.t > 3.0 {
                self.gave_up = true;
            }
            let k = smooth(self.t / 1.2);
            return (lie.lerp(&roll, k).orientations(pelvis), false);
        }
        let from = self.from.unwrap_or(lie);
        if s.upright() > 0.85 && s.pos[h::HEAD].y > 1.5 || crouched(s) {
            return (from.orientations(pelvis), true);
        }
        let n = self.keys.as_ref().map_or(5, |k| k.len());
        let k = match &self.keys {
            Some(keys) => keys[self.key.min(n - 1)],
            None => found_keys()[self.key.min(n - 1)],
        };
        let keys_len = n;
        let to = key_pose(&k);
        let ease = k[9].max(RISE_EASE_MIN);
        let now = from.lerp(&to, smooth(self.t / ease));
        if self.t >= ease + RISE_HOLD - dt * 0.5 {
            if self.key + 1 < keys_len {
                self.key += 1;
                self.t = 0.0;
                self.from = Some(to);
            } else {
                self.gave_up = true;
            }
        }
        (now.orientations(pelvis), false)
    }

    /// Whether it gave up (lies, to try again).
    pub fn failed(&self) -> bool {
        self.gave_up
    }

    /// The key it is at (for a trace).
    pub fn key(&self) -> usize {
        self.key
    }
}

/// `lab march-test rise [front|back|side]`: the robot shoved over from standing, left to lie 2 s,
/// then getting up: each keyframe's time and the chest's uprightness, and whether it stood.
pub fn rise_test(how: &str) -> Result<bool, Box<dyn std::error::Error>> {
    use crate::world::{DT, floor, new_world};
    let spec = h::Spec::from_name("bodies/trooper.gmbd")?;
    let mut world = new_world(1)?;
    floor(&mut world)?;
    let settings = h::settings_for(&spec, 1.0, true);
    // (`prone`/`supine`: laid face down or up from the start, 0.2 m clear of the floor; else
    // shoved over from standing)
    let laid = match how {
        "prone" => Some(std::f32::consts::FRAC_PI_2),
        "supine" => Some(-std::f32::consts::FRAC_PI_2),
        _ => None,
    };
    let body = match laid {
        Some(a) => {
            let mut pose = h::bind_pose(&spec, Vec3::new(0.0, 0.2, 0.0), 0.0);
            let turn = Quat::from_rotation_x(a);
            pose.root_offset = (turn * Vec3::from(pose.root_offset)).into();
            for j in pose.joints.iter_mut() {
                let tr: Vec3 = j.translation.into();
                let rot: Quat = j.rotation.into();
                j.translation = (turn * tr).into();
                j.rotation = (turn * rot).into();
            }
            h::spawn_posed(&mut world, spec.clone(), &settings, &pose)?
        }
        None => {
            let b = h::spawn_with(&mut world, spec.clone(), &settings, Vec3::ZERO, 0.0)?;
            world.ragdoll_mut(b.id)?.stop_motors();
            let shove = match how {
                "back" => Vec3::new(0.0, 0.0, -250.0),
                "side" => Vec3::new(250.0, 0.0, 0.0),
                _ => Vec3::new(0.0, 0.0, 250.0),
            };
            world
                .body_mut(b.parts[h::CHEST])?
                .add_impulse(shove.into())?;
            b
        }
    };
    for _ in 0..(2.5 / DT) as usize {
        let _ = world.step(DT)?;
    }
    let mut r = Rise::default();
    let mut stood = false;
    let mut last_key = 99;
    for i in 0..(14.0 / DT) as usize {
        let s = State::read(&world, &body);
        if r.key() != last_key || i % 30 == 0 {
            last_key = r.key();
            println!(
                "t {:.1} key {} up {:.2} chest-fwd {:+.2} head y {:.2} pelvis y {:.2}",
                i as f32 * DT,
                r.key(),
                s.upright(),
                (s.rot[h::CHEST] * Vec3::Z).y,
                s.pos[h::HEAD].y,
                s.pos[h::PELVIS].y
            );
        }
        let (desired, up) = r.tick(&s, &spec, DT);
        if up {
            println!("crouched or up at {:.1} s", i as f32 * DT);
            // (the walk's balance rises it and stands it 3.5 s)
            let mut w = Walker::new(&world, &body, Style::MARCH);
            w.set_tune(Tune::for_style("march"));
            w.rise_from_here(&s);
            let cmd = Command {
                speed: 0.0,
                heading: yaw_of(s.rot[h::PELVIS]),
            };
            for _ in 0..(3.5 / DT) as usize {
                w.tick(&mut world, &body, &cmd, DT)?;
                let _ = world.step(DT)?;
            }
            let s = State::read(&world, &body);
            stood = s.upright() > 0.8 && s.pos[h::HEAD].y > 1.5;
            println!(
                "after 3.5 s standing: up {:.2} head y {:.2} stood {stood}",
                s.upright(),
                s.pos[h::HEAD].y
            );
            break;
        }
        if r.failed() {
            println!("gave up at {:.1} s", i as f32 * DT);
            break;
        }
        control::drive(&mut world, &body, &s, &desired)?;
        let _ = world.step(DT)?;
    }
    Ok(stood)
}

/// A robot of `style` standing 2 s, shoved at the chest by `impulse`, left 5 s: whether it is still
/// up (`lab march-test shove`).
pub fn shove_test(style: Style, impulse: Vec3) -> Result<bool, Box<dyn std::error::Error>> {
    use crate::world::{DT, floor, new_world};
    let spec = h::Spec::from_name("bodies/trooper.gmbd")?;
    let mut world = new_world(1)?;
    floor(&mut world)?;
    let settings = h::settings_for(&spec, 1.0, true);
    let body = h::spawn_with(&mut world, spec, &settings, Vec3::ZERO, 0.0)?;
    let mut w = Walker::new(&world, &body, style);
    w.set_tune(Tune::for_style(style.name));
    let cmd = Command {
        speed: 0.0,
        heading: 0.0,
    };
    for i in 0..(7.0 / DT) as usize {
        if i == (2.0 / DT) as usize {
            world
                .body_mut(body.parts[h::CHEST])?
                .add_impulse(impulse.into())?;
        }
        let s = State::read(&world, &body);
        if s.upright() < 0.6 || s.pos[h::HEAD].y < 1.2 {
            return Ok(false);
        }
        w.tick(&mut world, &body, &cmd, DT)?;
        let _ = world.step(DT)?;
    }
    Ok(true)
}

/// A get-up's keyframes as searched (`rise_search2`): each key's hip, knee, foot, abduction, trunk
/// bend, neck, arm swing, arm hang and elbow (both sides alike), and seconds to ease to it.
pub type Keys = Vec<[f32; 10]>;

/// The prone get-up's keys a search found (D-183): hill-climbed from `PRONE_RISE`, judged first by
/// the worst of three faces down (40 rounds of 24), then with the crouch's hand-over and the
/// trunk's spin counted against it (30, and 40 with the spin past 3 rad/s costing 2 a rad/s), then
/// by `rise_search2` over `rise_starts`, limp (40): it stands from 3 of the 9, popping up off the
/// floor.
pub fn found_keys() -> Keys {
    vec![
        [
            0.08269608,
            -0.33299515,
            -0.8759354,
            -0.0054212995,
            -0.7584621,
            0.875828,
            1.2670817,
            1.4204887,
            2.4856768,
            1.0513996,
        ],
        [
            0.316572, 0.8270578, -1.0918468, 0.84436196, 0.6972579, -1.1220944, 1.1811249,
            1.0321631, -0.9430275, 0.34504318,
        ],
        [
            1.0286635,
            1.1487018,
            0.34770557,
            -1.1479009,
            -0.26075673,
            -0.9988706,
            1.1717924,
            -0.3243761,
            -1.179749,
            0.47166,
        ],
        [
            1.4805743,
            1.1799562,
            -0.76298374,
            1.1290473,
            0.85968316,
            -0.3587737,
            0.07627395,
            1.4346303,
            -0.7897331,
            0.6962491,
        ],
        [
            0.28694063,
            -0.515655,
            0.5152428,
            -0.30786097,
            -0.46478713,
            -0.5081212,
            0.66052055,
            0.6547622,
            0.93831646,
            0.5746114,
        ],
    ]
}

/// Crouched for the standing balance to take over: both feet flat on the ground and the centre
/// of mass over the middle of them, the chest more up than down.
pub fn crouched(s: &State) -> bool {
    let flat = [h::FOOT_L, h::FOOT_R]
        .iter()
        .all(|&f| (s.rot[f] * Vec3::Y).y > 0.85 && s.pos[f].y < 0.15);
    let mid = (s.pos[h::FOOT_L] + s.pos[h::FOOT_R]) * 0.5;
    let com = s.centre_of_mass();
    let over = Vec3::new(com.x - mid.x, 0.0, com.z - mid.z).length() < 0.1;
    flat && over && s.upright() > 0.5 && s.com_velocity().length() < 0.5
}

fn key_pose(k: &[f32; 10]) -> Pose {
    both(k[0], k[1], k[2], k[3], k[4], k[5], k[6], k[7], k[8])
}

/// Where a get-up starts (`try_rise`): laid on the floor face down (`a` = pi/2) or up (-pi/2)
/// turned `yaw`, or shoved over from standing by `push` at the chest; limp, left to settle.
#[derive(Clone, Copy, Debug)]
pub enum Start {
    Laid { a: f32, yaw: f32 },
    Shoved { push: Vec3, yaw: f32 },
}

/// The roll's pose as 18 numbers (each side's hip, knee, foot and abduction; bend, twist, neck;
/// each arm's swing, hang and elbow), and back.
pub fn roll_numbers(p: &Pose) -> [f32; 18] {
    [
        p.hip[0],
        p.hip[1],
        p.knee[0],
        p.knee[1],
        p.foot[0],
        p.foot[1],
        p.abd[0],
        p.abd[1],
        p.bend,
        p.twist,
        p.neck,
        p.arm_fwd[0],
        p.arm_fwd[1],
        p.hang[0],
        p.hang[1],
        p.elbow[0],
        p.elbow[1],
        0.0,
    ]
}

pub fn roll_pose(n: &[f32; 18]) -> Pose {
    Pose {
        hip: [n[0], n[1]],
        knee: [n[2], n[3]],
        foot: [n[4], n[5]],
        abd: [n[6], n[7]],
        bend: n[8],
        twist: n[9],
        neck: n[10],
        arm_fwd: [n[11], n[12]],
        hang: [n[13], n[14]],
        elbow: [n[15], n[16]],
    }
}

/// The roll a search found (`rise-search2`), else `ROLL`.
pub fn found_roll() -> Pose {
    ROLL
}

/// A get-up tried from `start`: the robot lying limp, `Rise` with `keys` and `roll` until it is
/// crouched or up, then the walk's balance rising and standing it 3.5 s. Whether it stood at the
/// end; a score of how high its head and chest got, 3 more if it stood, less its trunk's fastest
/// spin past `MARCH_SPIN_FREE` (2.5 rad/s) at `MARCH_SPIN_W` (0.5) a rad/s; the spin.
pub fn try_rise(
    start: Start,
    keys: &Keys,
    roll: &Pose,
) -> Result<(bool, f32, f32), Box<dyn std::error::Error>> {
    use crate::world::{DT, floor, new_world};
    let spec = h::Spec::from_name("bodies/trooper.gmbd")?;
    let mut world = new_world(1)?;
    // (`MARCH_RISE_SLOPE=0.023`: on a floor sloping that much along z, a hill's, D-186)
    let slope: f32 = std::env::var("MARCH_RISE_SLOPE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    if slope != 0.0 {
        let q = Quat::from_rotation_x(-slope.atan());
        let c = q * Vec3::new(0.0, -0.5, 0.0);
        let shape = Shape::new_box(Vec3::new(100.0, 0.5, 100.0).into()).expect("a box");
        world.create_body(
            &shape,
            &BodySettings::new_static()
                .position(RVec3::new(c.x, c.y, c.z))
                .rotation(q.into())
                .friction(0.9),
        )?;
    } else {
        floor(&mut world)?;
    }
    let settings = h::settings_for(&spec, 1.0, true);
    let body = match start {
        Start::Laid { a, yaw } => {
            let mut pose = h::bind_pose(&spec, Vec3::new(0.0, 0.2, 0.0), yaw);
            let turn =
                Quat::from_rotation_y(yaw) * Quat::from_rotation_x(a) * Quat::from_rotation_y(-yaw);
            pose.root_offset = (turn * Vec3::from(pose.root_offset)).into();
            for j in pose.joints.iter_mut() {
                let tr: Vec3 = j.translation.into();
                let rot: Quat = j.rotation.into();
                j.translation = (turn * tr).into();
                j.rotation = (turn * rot).into();
            }
            h::spawn_posed(&mut world, spec.clone(), &settings, &pose)?
        }
        Start::Shoved { push, yaw } => {
            let b = h::spawn_with(&mut world, spec.clone(), &settings, Vec3::ZERO, yaw)?;
            world
                .body_mut(b.parts[h::CHEST])?
                .add_impulse(push.into())?;
            b
        }
    };
    world.ragdoll_mut(body.id)?.stop_motors();
    for _ in 0..(2.5 / DT) as usize {
        let _ = world.step(DT)?;
    }
    let mut r = Rise::with(keys.clone(), *roll);
    let mut best = 0.0f32;
    let mut spin = 0.0f32;
    let mut handed = false;
    for _ in 0..(12.0 / DT) as usize {
        let s = State::read(&world, &body);
        best = best.max(s.pos[h::HEAD].y + 0.5 * s.upright());
        spin = spin
            .max(s.ang[h::CHEST].length())
            .max(s.ang[h::PELVIS].length());
        let (desired, up) = r.tick(&s, &spec, DT);
        if up {
            handed = true;
            let mut w = Walker::new(&world, &body, Style::MARCH);
            w.set_tune(Tune::for_style("march"));
            w.rise_from_here(&s);
            let cmd = Command {
                speed: 0.0,
                heading: yaw_of(s.rot[h::PELVIS]),
            };
            for _ in 0..(3.5 / DT) as usize {
                let s = State::read(&world, &body);
                best = best.max(s.pos[h::HEAD].y + 0.5 * s.upright());
                spin = spin
                    .max(s.ang[h::CHEST].length())
                    .max(s.ang[h::PELVIS].length());
                w.tick(&mut world, &body, &cmd, DT)?;
                let _ = world.step(DT)?;
            }
            break;
        }
        if r.failed() {
            break;
        }
        control::drive(&mut world, &body, &s, &desired)?;
        let _ = world.step(DT)?;
    }
    let s = State::read(&world, &body);
    let stood = handed && s.upright() > 0.8 && s.pos[h::HEAD].y > 1.5;
    let num = |k: &str, d: f32| -> f32 {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let cost = num("MARCH_SPIN_W", 0.5) * (spin - num("MARCH_SPIN_FREE", 2.5)).max(0.0);
    Ok((stood, best + if stood { 3.0 } else { 0.0 } - cost, spin))
}

/// The starts `rise-search2` judges a get-up by: laid face down three ways, face up two ways,
/// shoved over forward, back, to the side and forward-left from standing.
pub fn rise_starts() -> Vec<Start> {
    use std::f32::consts::FRAC_PI_2;
    vec![
        Start::Laid {
            a: FRAC_PI_2,
            yaw: 0.0,
        },
        Start::Laid {
            a: FRAC_PI_2,
            yaw: 1.3,
        },
        Start::Laid {
            a: FRAC_PI_2,
            yaw: -2.2,
        },
        Start::Laid {
            a: -FRAC_PI_2,
            yaw: 0.4,
        },
        Start::Laid {
            a: -FRAC_PI_2,
            yaw: -1.9,
        },
        Start::Shoved {
            push: Vec3::new(0.0, 0.0, 250.0),
            yaw: 0.0,
        },
        Start::Shoved {
            push: Vec3::new(0.0, 0.0, -250.0),
            yaw: 0.0,
        },
        Start::Shoved {
            push: Vec3::new(250.0, 0.0, 0.0),
            yaw: 0.0,
        },
        Start::Shoved {
            push: Vec3::new(150.0, 0.0, 200.0),
            yaw: 0.7,
        },
    ]
}

/// `lab march-test rise-search2-N`: the get-up's keys and its roll hill-climbed together from
/// `found_keys` and `found_roll`, N rounds of 24, each judged over `rise_starts`: first by how many
/// of them it stood from, then by its worst score; the best printed as code.
pub fn rise_search2(rounds: usize) -> Result<(), Box<dyn std::error::Error>> {
    let starts = rise_starts();
    let judge = |keys: &Keys, roll: &Pose| -> (u32, f32) {
        let mut stood = 0;
        let mut worst = f32::MAX;
        for st in &starts {
            match try_rise(*st, keys, roll) {
                Ok((ok, sc, _)) => {
                    stood += ok as u32;
                    worst = worst.min(sc);
                }
                Err(_) => worst = f32::MIN,
            }
        }
        (stood, worst)
    };
    let step: f32 = std::env::var("MARCH_RISE_STEP")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.3);
    let threads: usize = std::env::var("MARCH_THREADS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let mut best = (found_keys(), roll_numbers(&found_roll()));
    let mut best_score = judge(&best.0, &roll_pose(&best.1));
    println!("start: stood {} worst {:.2}", best_score.0, best_score.1);
    let mut rng = 0x2468_ace1u32;
    let mut draw = move || {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        (rng as f32) / (u32::MAX as f32) - 0.5
    };
    for round in 0..rounds {
        let cands: Vec<(Keys, [f32; 18])> = (0..24)
            .map(|i| {
                let mut k = best.0.clone();
                let mut r = best.1;
                // (half the candidates move the keys, half the roll, a few both)
                if i % 2 == 0 || i % 5 == 0 {
                    for key in k.iter_mut() {
                        for v in key.iter_mut().take(9) {
                            *v += draw() * step;
                        }
                        key[9] = (key[9] * (1.0 + draw() * 0.6)).clamp(0.3, 2.0);
                    }
                }
                if i % 2 == 1 || i % 5 == 0 {
                    for v in r.iter_mut().take(17) {
                        *v += draw() * step * 1.5;
                    }
                }
                (k, r)
            })
            .collect();
        let results = std::sync::Mutex::new(Vec::new());
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= cands.len() {
                            break;
                        }
                        let r = judge(&cands[i].0, &roll_pose(&cands[i].1));
                        results.lock().expect("results").push((r, i));
                    }
                });
            }
        });
        for (r, i) in results.into_inner().expect("results") {
            if (r.0, r.1) > (best_score.0, best_score.1) {
                best_score = r;
                best = cands[i].clone();
            }
        }
        println!(
            "round {round}: stood {} worst {:.2}",
            best_score.0, best_score.1
        );
    }
    println!("best keys: {:?}", best.0);
    println!("best roll: {:?}", best.1);
    Ok(())
}
