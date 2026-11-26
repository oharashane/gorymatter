//! The learned body: the lab humanoid with its joint targets set from outside each decision,
//! by a policy or by the trainer through `env`, from what the body can feel. The body still
//! moves only by the torque its motors may use (`humanoid::muscle`) and the contact its feet
//! make: a bad policy is a bad stander and never a launch.
//!
//! **Observation** (`OBS_LEN` numbers), everything in the pelvis's heading frame — yaw only,
//! so tilt is felt as tilt — and nothing a world position, so a policy trained on the field
//! works anywhere: the pelvis's up vector, linear and angular velocity, and height over the
//! ground under it; per joint the child's rotation against its parent as a scaled axis (zero
//! in the bind pose) and their relative spin in the parent's frame; per foot whether the sole
//! touches the ground and how high it is over it; the ground's height under `PROBES` points
//! ahead; the task's wish.
//!
//! **Action** (`ACT_LEN` numbers in [-1, 1]): a target per joint axis, scaled to the joint's
//! bounds (`humanoid::joint_kind`) and handed to the motors as a relative rotation between
//! the parts, chained from the pelvis as `control::drive` expects. A hinge takes one number;
//! a free joint takes three, one per local axis. Zero is the bind pose on every axis, and
//! each sign runs to that side's bound, so a fresh policy starts out standing, not crouched.

use glam::{Quat, Vec3};
use oxijolt::*;

use crate::control;
use crate::humanoid::{self as h, Body, JointKind, State};
use crate::motion::Tracker;
use crate::policy::{Mode, Policy};
use crate::replay::Recorder;
use crate::stand;
use crate::world::DT;

pub const JOINTS: usize = h::PART_COUNT - 1;
/// Distances ahead of the pelvis, metres, where the ground is probed.
pub const PROBES: [f32; 4] = [0.25, 0.5, 0.75, 1.0];
/// The pelvis's ten numbers, six per joint, two per foot, the probes, the wish.
pub const OBS_LEN: usize = 10 + 6 * JOINTS + 2 * 2 + PROBES.len() + 2;
/// Three per free joint, one per hinge.
pub const ACT_LEN: usize = 9 * 3 + 4;
/// In `Mode::Residual`, the share of each joint's range a correction may reach.
pub const RESIDUAL_SHARE: f32 = 0.5;
/// How far down the ground is looked for, metres; a probe that finds none reads this deep.
const LOOK_DOWN: f32 = 3.0;

/// The y of the ground under (x, z), looking down from `from_y`: the nearest static body.
pub fn ground_height(world: &PhysicsWorld, x: f32, z: f32, from_y: f32) -> f32 {
    let ray = RayCast::new(
        RVec3::new(x, from_y, z),
        oxijolt::Vec3::new(0.0, -LOOK_DOWN, 0.0),
    );
    let filter = QueryFilter::new().object_layers(&[ObjectLayer::NON_MOVING]);
    match world.cast_ray(&ray, &filter) {
        Ok(Some(hit)) => from_y - hit.distance,
        _ => from_y - LOOK_DOWN,
    }
}

/// The bind-pose rotation of `part` against its parent.
fn bind_rel(part: usize) -> Quat {
    let parent = h::PARTS[part].parent.expect("a part with a parent") as usize;
    h::bind_rotation(parent).inverse() * h::bind_rotation(part)
}

/// What the body feels. `ground` is the static bodies a foot may stand on.
pub fn observe(
    world: &PhysicsWorld,
    body: &Body,
    state: &State,
    ground: &[BodyId],
    wish: Vec3,
) -> Vec<f32> {
    let heading = control::heading(state);
    let to_heading = heading.inverse();
    let pelvis = state.pos[h::PELVIS];
    let mut obs = Vec::with_capacity(OBS_LEN);
    let up = to_heading * (state.rot[h::PELVIS] * Vec3::Y);
    let lin = to_heading * state.vel[h::PELVIS];
    let ang = to_heading * state.ang[h::PELVIS];
    obs.extend_from_slice(&[up.x, up.y, up.z, lin.x, lin.y, lin.z, ang.x, ang.y, ang.z]);
    obs.push(pelvis.y - ground_height(world, pelvis.x, pelvis.z, pelvis.y));
    for i in 1..h::PART_COUNT {
        let p = h::PARTS[i].parent.expect("a part with a parent") as usize;
        let rel = state.rot[p].inverse() * state.rot[i] * bind_rel(i).inverse();
        let axis = rel.to_scaled_axis();
        let spin = state.rot[p].inverse() * (state.ang[i] - state.ang[p]);
        obs.extend_from_slice(&[axis.x, axis.y, axis.z, spin.x, spin.y, spin.z]);
    }
    for foot in [h::FOOT_L, h::FOOT_R] {
        let id = body.parts[foot];
        let touching = ground
            .iter()
            .any(|g| world.were_bodies_in_contact(id, *g).unwrap_or(false));
        let half = match body.spec.parts[foot].geometry {
            h::Geometry::Box(half) => half,
            h::Geometry::Capsule { .. } => Vec3::ZERO,
        };
        let sole = state.pos[foot] + state.rot[foot] * Vec3::new(0.0, -half.y, 0.0);
        let height = sole.y - ground_height(world, sole.x, sole.z, sole.y + 0.1);
        obs.push(if touching { 1.0 } else { 0.0 });
        obs.push(height.clamp(-0.1, LOOK_DOWN));
    }
    for d in PROBES {
        let at = pelvis + heading * Vec3::new(0.0, 0.0, d);
        obs.push(pelvis.y - ground_height(world, at.x, at.z, pelvis.y));
    }
    let w = to_heading * wish;
    obs.extend_from_slice(&[w.x, w.z]);
    debug_assert_eq!(obs.len(), OBS_LEN);
    obs
}

/// The part on the other side of the body: left for right and right for left; a part in the
/// middle is its own.
pub fn other_side(part: usize) -> usize {
    match part {
        h::UPPER_ARM_L => h::UPPER_ARM_R,
        h::UPPER_ARM_R => h::UPPER_ARM_L,
        h::FOREARM_L => h::FOREARM_R,
        h::FOREARM_R => h::FOREARM_L,
        h::THIGH_L => h::THIGH_R,
        h::THIGH_R => h::THIGH_L,
        h::SHIN_L => h::SHIN_R,
        h::SHIN_R => h::SHIN_L,
        h::FOOT_L => h::FOOT_R,
        h::FOOT_R => h::FOOT_L,
        p => p,
    }
}

/// What `observe` would read of the body's mirror image, left for right (D-55: a policy
/// trained on a body cut on one side drives the body cut on the other, reading the mirror of
/// what it feels and acting the mirror of what it decides). Across the body's YZ plane a
/// position or a velocity turns its X; a rotation or a spin keeps its X and turns its Y
/// and Z; a joint whose parent is an arm reads in that arm's frame, and both arms' frames
/// turn the same way (`bind_rotation`), so the other arm's is this one's mirror turned half
/// round about Z: X and Z turn. The base observation only (`OBS_LEN`), as a targets-mode
/// policy reads it.
pub fn mirror_observation(obs: &[f32]) -> Vec<f32> {
    fn polar(v: &mut [f32]) {
        v[0] = -v[0];
    }
    fn axial(v: &mut [f32]) {
        v[1] = -v[1];
        v[2] = -v[2];
    }
    fn in_arm(v: &mut [f32]) {
        v[0] = -v[0];
        v[2] = -v[2];
    }
    let mut out = obs.to_vec();
    polar(&mut out[0..3]);
    polar(&mut out[3..6]);
    axial(&mut out[6..9]);
    for i in 1..h::PART_COUNT {
        let to = 10 + 6 * (i - 1);
        let from = 10 + 6 * (other_side(i) - 1);
        out[to..to + 6].copy_from_slice(&obs[from..from + 6]);
        let parent = h::PARTS[i].parent.expect("a part with a parent") as usize;
        let turn = if h::PARTS[parent].along_x {
            in_arm
        } else {
            axial
        };
        turn(&mut out[to..to + 3]);
        turn(&mut out[to + 3..to + 6]);
    }
    // the feet, touching and how high, left then right
    let feet = 10 + 6 * JOINTS;
    out[feet..feet + 2].copy_from_slice(&obs[feet + 2..feet + 4]);
    out[feet + 2..feet + 4].copy_from_slice(&obs[feet..feet + 2]);
    // (the probes ahead read the same) and the wish across
    let wish = feet + 4 + PROBES.len();
    out[wish] = -obs[wish];
    out
}

/// The mirror of an action, left for right (`mirror_observation`): each joint's targets
/// are its other side's, a free joint's turns about Y and Z reversed (the two sides'
/// bounds are each other's reversed, so the action's units turn with them), a hinge's as
/// they are.
pub fn mirror_action(action: &[f32]) -> Vec<f32> {
    let mut out = action.to_vec();
    for i in 1..h::PART_COUNT {
        let (to, kind) = crate::motion::slot(i);
        let (from, _) = crate::motion::slot(other_side(i));
        match kind {
            JointKind::Hinge { .. } => out[to] = action[from],
            JointKind::Free { .. } => {
                out[to] = action[from];
                out[to + 1] = -action[from + 1];
                out[to + 2] = -action[from + 2];
            }
        }
    }
    out
}

/// The desired world rotation of every part for `action`: the pelvis as it is, each child
/// its parent's turned by the target the action asks of its joint.
pub fn desired(state: &State, action: &[f32]) -> Vec<Quat> {
    desired_about(state, action, None, 1.0)
}

/// `desired` in `Mode::Residual`: the hand-written standing controller's targets for this
/// state, each joint's turned further by the policy's correction, bounded to
/// `RESIDUAL_SHARE` of the joint's range. The balancer stands; the policy stabilises.
pub fn desired_residual(state: &State, action: &[f32]) -> Vec<Quat> {
    let mut target = control::Target::standing(control::feet_centre(state, true, true));
    target.kp = 3.0;
    target.kd = 1.2;
    let base = control::desired(state, &target);
    desired_about(state, action, Some(&base), RESIDUAL_SHARE)
}

/// The desired rotations for `action` by `mode`. In `Track` the action is already the
/// reference and the correction combined (`motion::Tracker::combine`), so it reads as
/// targets.
pub fn desired_for(mode: Mode, state: &State, action: &[f32]) -> Vec<Quat> {
    match mode {
        Mode::Targets | Mode::Track => desired(state, action),
        Mode::Residual => desired_residual(state, action),
    }
}

/// Where the joints are, radians per action axis: for a free joint the scaled axis of the
/// child's rotation against its parent (bind zero), for a hinge its angle about the axis.
/// The same numbers `desired` scales an action to, read back from the body.
pub fn joint_angles(state: &State) -> Vec<f32> {
    let mut out = Vec::with_capacity(ACT_LEN);
    for i in 1..h::PART_COUNT {
        let p = h::PARTS[i].parent.expect("a part with a parent") as usize;
        let rel = state.rot[p].inverse() * state.rot[i] * bind_rel(i).inverse();
        let v = rel.to_scaled_axis();
        match h::joint_kind(i).expect("a jointed part") {
            JointKind::Hinge { axis, .. } => {
                let local = (h::bind_rotation(p).inverse() * axis).normalize();
                out.push(v.dot(local));
            }
            JointKind::Free { .. } => out.extend_from_slice(&[v.x, v.y, v.z]),
        }
    }
    out
}

/// What an action asks of each axis, radians: `desired`'s scaling without the chaining.
pub fn reference_angles(action: &[f32]) -> Vec<f32> {
    let span = |a: f32, (lo, hi): (f32, f32)| if a >= 0.0 { a * hi } else { -a * lo };
    let mut out = Vec::with_capacity(ACT_LEN);
    let mut at = 0usize;
    let get = |k: usize| action.get(k).copied().unwrap_or(0.0).clamp(-1.0, 1.0);
    for i in 1..h::PART_COUNT {
        match h::joint_kind(i).expect("a jointed part") {
            JointKind::Hinge { min, max, .. } => {
                out.push(span(get(at), (min, max)));
                at += 1;
            }
            JointKind::Free { bounds } => {
                for (k, b) in bounds.iter().enumerate() {
                    out.push(span(get(at + k), *b));
                }
                at += 3;
            }
        }
    }
    out
}

/// How far the body is from a reference pose: the mean squared difference over the action's
/// axes, radians squared.
pub fn pose_error(state: &State, reference: &[f32]) -> f32 {
    let have = joint_angles(state);
    let want = reference_angles(reference);
    have.iter()
        .zip(&want)
        .map(|(a, b)| (a - b) * (a - b))
        .sum::<f32>()
        / ACT_LEN as f32
}

/// Chains the action's relative rotations from the pelvis, each about the matching relative
/// rotation of `base` (the bind pose when `None`), the action scaled by `share` of the
/// joint's range.
/// `base` (every part's orientation in the world, a controller's targets) with each joint turned
/// further by `action`, `share` of its range at most: a learned correction on a hand-written
/// controller (the black robots' walk, `march_env`).
pub fn desired_on(state: &State, action: &[f32], base: &[Quat], share: f32) -> Vec<Quat> {
    desired_about(state, action, Some(base), share)
}

fn desired_about(state: &State, action: &[f32], base: Option<&[Quat]>, share: f32) -> Vec<Quat> {
    chain(state.rot[h::PELVIS], action, base, share)
}

/// The body posed by `action` (the clip's units, the bind pose at zero) with its pelvis
/// origin at `root` turned by `root_rot`, as a pose to build a ragdoll in: a get-up
/// episode starts lying as its capture does. Each part's orientation is the chain's, its
/// centre reached from its parent's through the joint between them.
pub fn posed(spec: &h::Spec, root: Vec3, root_rot: Quat, action: &[f32]) -> SkeletonPose {
    let (centre, rot) = placed(spec, root, root_rot, action);
    SkeletonPose {
        root_offset: root.into(),
        joints: (0..h::PART_COUNT)
            .map(|i| JointTransform {
                translation: (centre[i] - root).into(),
                rotation: rot[i].into(),
            })
            .collect(),
    }
}

/// `posed` with the body lifted so its lowest part is `clearance` over the floor at y = 0,
/// whichever way it lies, the pelvis over the origin.
pub fn laid(spec: &h::Spec, root_rot: Quat, action: &[f32], clearance: f32) -> SkeletonPose {
    grounded(spec, Vec3::new(0.0, clearance, 0.0), root_rot, action)
}

/// `posed` with the root over `at`'s x and z and the body's lowest part `at.y` over the
/// floor at y = 0.
pub fn grounded(spec: &h::Spec, at: Vec3, root_rot: Quat, action: &[f32]) -> SkeletonPose {
    let (centre, _) = placed(spec, Vec3::ZERO, root_rot, action);
    let low = (0..h::PART_COUNT)
        .map(|i| centre[i].y - part_reach(spec, i))
        .fold(f32::INFINITY, f32::min);
    posed(spec, Vec3::new(at.x, at.y - low, at.z), root_rot, action)
}

/// Every part's centre and orientation for `posed`.
fn placed(spec: &h::Spec, root: Vec3, root_rot: Quat, action: &[f32]) -> (Vec<Vec3>, Vec<Quat>) {
    let rot = chain(root_rot, action, None, 1.0);
    let mut centre = vec![Vec3::ZERO; h::PART_COUNT];
    centre[h::PELVIS] = root + root_rot * spec.parts[h::PELVIS].centre;
    for i in 1..h::PART_COUNT {
        let p = h::PARTS[i].parent.expect("a part with a parent") as usize;
        let joint = centre[p]
            + rot[p]
                * (h::bind_rotation(p).inverse() * (spec.parts[i].joint - spec.parts[p].centre));
        centre[i] = joint
            + rot[i]
                * (h::bind_rotation(i).inverse() * (spec.parts[i].centre - spec.parts[i].joint));
    }
    (centre, rot)
}

/// How far from its centre a part reaches at most, whichever way it lies.
pub fn part_reach(spec: &h::Spec, part: usize) -> f32 {
    match spec.parts[part].geometry {
        h::Geometry::Capsule {
            half_height,
            radius,
        } => half_height + radius,
        h::Geometry::Box(half) => half.length(),
    }
}

fn chain(root_rot: Quat, action: &[f32], base: Option<&[Quat]>, share: f32) -> Vec<Quat> {
    let mut out = vec![Quat::IDENTITY; h::PART_COUNT];
    out[h::PELVIS] = root_rot;
    let mut at = 0usize;
    let get = |k: usize| action.get(k).copied().unwrap_or(0.0).clamp(-1.0, 1.0) * share;
    let span = |a: f32, (lo, hi): (f32, f32)| if a >= 0.0 { a * hi } else { -a * lo };
    for i in 1..h::PART_COUNT {
        let p = h::PARTS[i].parent.expect("a part with a parent") as usize;
        let q = match h::joint_kind(i).expect("a jointed part") {
            JointKind::Hinge { axis, min, max } => {
                let angle = span(get(at), (min, max));
                at += 1;
                let local = h::bind_rotation(p).inverse() * axis;
                Quat::from_axis_angle(local.normalize(), angle)
            }
            JointKind::Free { bounds } => {
                let v = Vec3::new(
                    span(get(at), bounds[0]),
                    span(get(at + 1), bounds[1]),
                    span(get(at + 2), bounds[2]),
                );
                at += 3;
                Quat::from_scaled_axis(v)
            }
        };
        let about = match base {
            Some(b) => b[p].inverse() * b[i],
            None => bind_rel(i),
        };
        out[i] = out[p] * (q * about);
    }
    debug_assert_eq!(at, ACT_LEN);
    out
}

/// Aim the motors at `action`, read by `mode`.
pub fn act(
    mode: Mode,
    world: &mut PhysicsWorld,
    body: &Body,
    state: &State,
    action: &[f32],
) -> Result<(), RagdollError> {
    let desired = desired_for(mode, state, action);
    control::drive(world, body, state, &desired)
}

/// A policy at the controls, with an optional first-order low-pass on its targets: each
/// decision moves the held targets `smooth` of the way to the new ones (1 is no filter). The
/// cheap answer to a twitchy policy, measured against training the twitch away.
pub struct Pilot<'a> {
    pub policy: &'a Policy,
    pub smooth: f32,
    /// In `Mode::Track`, the clip the policy corrects.
    pub tracker: Option<Tracker>,
    held: Vec<f32>,
    started: bool,
}

impl<'a> Pilot<'a> {
    /// A pilot for the standing clip, when the policy tracks one.
    pub fn new(policy: &'a Policy, smooth: f32) -> Self {
        Self::for_task(policy, smooth, crate::env::Task::Stand)
    }

    /// A pilot with the task's clip, when the policy tracks one: for a body in a world of
    /// its own (the ladder, the stillness test).
    pub fn for_task(policy: &'a Policy, smooth: f32, task: crate::env::Task) -> Self {
        let tracker = match policy.mode {
            Mode::Track => {
                let clip = policy
                    .clip_handle()
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| task.clip());
                Some(Tracker::new(clip, 0.0).with_share(policy.share))
            }
            _ => None,
        };
        Self::with_tracker(policy, smooth, tracker)
    }

    /// A pilot for a body inside an `Env`, which carries the clip itself: the observation
    /// already has the tracker's numbers and the step takes the correction, so this pilot
    /// passes the policy's answer through.
    pub fn for_env(policy: &'a Policy, smooth: f32) -> Self {
        Self::with_tracker(policy, smooth, None)
    }

    fn with_tracker(policy: &'a Policy, smooth: f32, tracker: Option<Tracker>) -> Self {
        Self {
            policy,
            smooth: smooth.clamp(0.01, 1.0),
            tracker,
            held: vec![0.0; policy.act_len],
            started: false,
        }
    }

    /// The targets to hold until the next decision, from the body's base observation
    /// (`observe`); a tracking pilot adds its own numbers and combines the answer with the
    /// clip.
    pub fn decide(&mut self, obs: &[f32]) -> &[f32] {
        self.decide_with(obs, &[])
    }

    /// `decide`, with `extra` after the tracker's numbers: what a task observes past the
    /// walk's (D-185's bite: `bite::TARGET_OBS` numbers for its target).
    pub fn decide_with(&mut self, obs: &[f32], extra: &[f32]) -> &[f32] {
        let next = match self.tracker.as_mut() {
            None => {
                let mut full = obs.to_vec();
                full.extend_from_slice(extra);
                self.policy.act(&full)
            }
            Some(t) => {
                let mut full = obs.to_vec();
                t.extend(&mut full);
                full.extend_from_slice(extra);
                let delta = self.policy.act(&full);
                let out = t.combine(&delta);
                t.advance(self.policy.repeat as f32 * DT);
                out
            }
        };
        if !self.started || self.smooth >= 1.0 {
            self.held = next;
            self.started = true;
        } else {
            for (h, n) in self.held.iter_mut().zip(next) {
                *h += (n - *h) * self.smooth;
            }
        }
        &self.held
    }
}

/// How still a stander is when nothing touches it: from one second to four of five
/// unshoved, the mean joint speed (`State::joint_speed`, rad/s), the mean speed of the
/// pelvis (m/s) and, for a policy, the mean change of its targets between decisions (the
/// root of the sum of squares). The owner's word for what these measure is the wiggle.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stillness {
    pub joint_speed: f32,
    pub pelvis_speed: f32,
    pub action_rate: f32,
    /// Whether it was still standing at the end.
    pub standing: bool,
}

impl std::fmt::Display for Stillness {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "joints {:.2} rad/s, pelvis {:.3} m/s, targets {:.3} per decision{}",
            self.joint_speed,
            self.pelvis_speed,
            self.action_rate,
            if self.standing { "" } else { " (fell)" }
        )
    }
}

/// `Stillness` under a policy, on the floor, unshoved.
pub fn stillness(policy: &Policy, smooth: f32) -> Result<Stillness, Box<dyn std::error::Error>> {
    let mut world = crate::world::env_world()?;
    let floor = crate::world::floor(&mut world)?;
    let settings = h::settings(1.0, true);
    let body = h::spawn(&mut world, &settings, Vec3::ZERO, 0.0)?;
    let ground = [floor];
    let mut pilot = Pilot::new(policy, smooth);
    let mut action = vec![0.0f32; ACT_LEN];
    let mut sum = Stillness::default();
    let mut n = 0u32;
    let mut decisions = 0u32;
    let mut rate_sum = 0.0;
    for tick in 0..300u32 {
        let state = State::read(&world, &body);
        if tick % policy.repeat == 0 {
            let next = pilot
                .decide(&observe(&world, &body, &state, &ground, Vec3::ZERO))
                .to_vec();
            if (60..240).contains(&tick) {
                let d: f32 = next
                    .iter()
                    .zip(&action)
                    .map(|(a, b)| (a - b) * (a - b))
                    .sum::<f32>()
                    .sqrt();
                rate_sum += d;
                decisions += 1;
            }
            action = next;
        }
        act(policy.mode, &mut world, &body, &state, &action)?;
        let _ = world.step(DT)?;
        if (60..240).contains(&tick) {
            sum.joint_speed += state.joint_speed();
            sum.pelvis_speed += state.vel[h::PELVIS].length();
            n += 1;
        }
    }
    let state = State::read(&world, &body);
    Ok(Stillness {
        joint_speed: sum.joint_speed / n as f32,
        pelvis_speed: sum.pelvis_speed / n as f32,
        action_rate: rate_sum / decisions.max(1) as f32,
        standing: stand::standing(&state),
    })
}

/// `Stillness` under the hand-written standing controller with the demo's gains.
pub fn stillness_by_hand() -> Result<Stillness, Box<dyn std::error::Error>> {
    let mut world = crate::world::new_world(1)?;
    crate::world::floor(&mut world)?;
    let settings = h::settings(1.0, true);
    let body = h::spawn(&mut world, &settings, Vec3::ZERO, 0.0)?;
    let mut target = control::Target::standing(Vec3::ZERO);
    target.kp = 3.0;
    target.kd = 1.2;
    let mut sum = Stillness::default();
    let mut n = 0u32;
    for tick in 0..300u32 {
        let state = control::tick(&mut world, &body, &target);
        target.support = control::feet_centre(&state, true, true);
        let _ = world.step(DT)?;
        if (60..240).contains(&tick) {
            sum.joint_speed += state.joint_speed();
            sum.pelvis_speed += state.vel[h::PELVIS].length();
            n += 1;
        }
    }
    let state = State::read(&world, &body);
    Ok(Stillness {
        joint_speed: sum.joint_speed / n as f32,
        pelvis_speed: sum.pelvis_speed / n as f32,
        action_rate: 0.0,
        standing: stand::standing(&state),
    })
}

/// The shove ladder of `stand::survive`, under a policy: settle three seconds, then the
/// shoves in order with three seconds after each, until one puts him down. The largest shove
/// survived in N·s, or -1 if he fell on his own. The same test the hand-written controller
/// takes, so the two numbers compare. Records to `rec` if given.
pub fn ladder(
    policy: &Policy,
    smooth: f32,
    verbose: bool,
    mut rec: Option<&mut Recorder>,
) -> Result<f32, Box<dyn std::error::Error>> {
    if policy.obs_len != policy.mode.obs_len() || policy.act_len != ACT_LEN {
        return Err(format!(
            "the policy reads {} and gives {}; this body in {:?} is {} and {ACT_LEN}",
            policy.obs_len,
            policy.act_len,
            policy.mode,
            policy.mode.obs_len()
        )
        .into());
    }
    let mut world = crate::world::env_world()?;
    let floor = crate::world::floor(&mut world)?;
    let settings = h::settings(1.0, true);
    let body = h::spawn(&mut world, &settings, Vec3::ZERO, 0.0)?;
    if let Some(r) = rec.as_deref_mut() {
        r.humanoid(&body, crate::replay::colour::JACKET);
    }
    let ground = [floor];
    let mut pilot = Pilot::new(policy, smooth);
    let mut action = vec![0.0f32; ACT_LEN];
    let tick = std::cell::Cell::new(0u32);
    let mut run = |world: &mut PhysicsWorld,
                   ticks: u32,
                   rec: &mut Option<&mut Recorder>|
     -> Result<(State, f32, f32), Box<dyn std::error::Error>> {
        let mut worst_upright = 1.0f32;
        let mut max_speed = 0.0f32;
        for _ in 0..ticks {
            let state = State::read(world, &body);
            if tick.get() % policy.repeat == 0 {
                action = pilot
                    .decide(&observe(world, &body, &state, &ground, Vec3::ZERO))
                    .to_vec();
            }
            act(policy.mode, world, &body, &state, &action)?;
            if let Some(r) = rec.as_deref_mut() {
                r.capture(world);
            }
            assert!(world.step(DT)?.is_complete());
            tick.set(tick.get() + 1);
            worst_upright = worst_upright.min(state.upright());
            max_speed = max_speed.max(state.com_velocity().length());
        }
        Ok((State::read(world, &body), worst_upright, max_speed))
    };
    let (state, _, _) = run(&mut world, 180, &mut rec)?;
    if verbose {
        println!(
            "settled: head {:.2} m, upright {:.2}",
            state.pos[h::HEAD].y,
            state.upright()
        );
    }
    if !stand::standing(&state) {
        return Ok(-1.0);
    }
    let mut survived = 0.0;
    for (n, &impulse) in stand::SHOVES.iter().enumerate() {
        let dir = stand::shove_direction(n);
        world
            .body_mut(body.parts[h::CHEST])?
            .add_impulse((dir * impulse).into())?;
        if let Some(r) = rec.as_deref_mut() {
            let name = match n % 3 {
                0 => "the front",
                1 => "behind",
                _ => "the side",
            };
            r.caption(
                tick.get() as f32 * DT,
                format!("{impulse:.0} N·s from {name}."),
            );
        }
        let (state, worst, speed) = run(&mut world, 180, &mut rec)?;
        let up = stand::standing(&state);
        if let Some(r) = rec.as_deref_mut() {
            r.caption(
                tick.get() as f32 * DT,
                if up { "Still standing." } else { "Down." },
            );
        }
        if verbose {
            println!(
                "shove {impulse:>5.0} N·s {:<8}: {} (head {:.2} m, upright {:.2}, worst {:.2}, com peak {:.2} m/s)",
                format!("{dir:?}").trim_start_matches("Vec3"),
                if up { "STANDS" } else { "falls" },
                state.pos[h::HEAD].y,
                state.upright(),
                worst,
                speed
            );
        }
        if !up {
            break;
        }
        survived = impulse;
    }
    Ok(survived)
}

/// What `episodes` measured.
#[derive(Clone, Copy, Debug, Default)]
pub struct Episodes {
    /// How many ran the full ten seconds.
    pub full: u32,
    /// Mean length, seconds.
    pub mean_secs: f32,
    /// How many did the climb task (both feet on the step, upright); in a walk, how many
    /// got both feet up on a kerb's slab across the way, upright.
    pub climbed: u32,
    /// In a walk, how many had a kerb's slab across the way (`env::kerb_share`).
    pub kerbs: u32,
    /// In a walk, how many were on a slope (`env::slope_share`, D-186's addition), and of those
    /// how many stayed up the full ten seconds and how far they went on average (m, along +Z).
    pub slopes: u32,
    pub slopes_full: u32,
    pub slopes_distance: f32,
    /// How many climbed and were still up at the end of the ten seconds (D-108).
    pub climbed_up: u32,
    /// Mean distance the pelvis made along the world's +Z, metres.
    pub distance: f32,
    /// Mean of the mean squared pose error against the reference, radians squared, in
    /// `Mode::Track` (0 otherwise).
    pub pose_error: f32,
    /// The steer task's mean |speed along the command − wanted|, m/s (0 otherwise).
    pub steer_speed_error: f32,
    /// The steer task's mean facing angle off the command while it had a speed, radians.
    pub steer_turn_error: f32,
    /// Getting up: how many reached their feet, and their mean seconds to do it.
    pub stood: u32,
    pub stood_secs: f32,
    /// The task's reward a decision, on average: what the training was paid, under the
    /// process's `LAB_*` knobs.
    pub pay: f32,
    /// The bite task (D-185): episodes whose zombie's head touched the target, that bit at
    /// least once, their mean seconds to the first bite, and the bites in all.
    pub touched: u32,
    pub bitten: u32,
    pub bite_secs: f32,
    pub bites: u32,
}

/// Who decides in `episodes`: a policy, or nobody (the zero action: the clip alone in
/// `Mode::Track`, the bind pose otherwise).
#[derive(Clone, Copy)]
pub enum Driver<'a> {
    Policy(&'a Policy),
    Nobody { mode: Mode, repeat: u32 },
}

/// The training task itself as a test: `n` ten-second episodes on fresh seeds, with the
/// environment's own shoves, or the lab's full-height step, under the policy's mean action.
pub fn episodes(policy: &Policy, smooth: f32, task: crate::env::Task, n: u32) -> Episodes {
    episodes_under(Driver::Policy(policy), smooth, task, n)
}

/// `episodes` under `driver`, on the policy's own body and clip.
pub fn episodes_under(driver: Driver, smooth: f32, task: crate::env::Task, n: u32) -> Episodes {
    let (clip, share, body) = match driver {
        Driver::Policy(p) => (
            p.clip_handle().ok().flatten(),
            Some(p.share),
            p.body_handle().ok(),
        ),
        Driver::Nobody { .. } => (None, None, None),
    };
    episodes_with(driver, smooth, task, n, clip, share, body)
}

/// `episodes_under` tracking `clip` with correction share `share` on `body`, where given,
/// instead of the policy's own or the task's and the default body.
pub fn episodes_with(
    driver: Driver,
    smooth: f32,
    task: crate::env::Task,
    n: u32,
    clip: Option<crate::motion::Clip>,
    share: Option<f32>,
    body: Option<std::sync::Arc<h::Spec>>,
) -> Episodes {
    let (mode, repeat) = match driver {
        Driver::Policy(p) => (p.mode, p.repeat),
        Driver::Nobody { mode, repeat } => (mode, repeat),
    };
    let mut full = 0;
    let mut climbed = 0;
    let mut kerbs = 0;
    let (mut slopes, mut slopes_full, mut slopes_distance) = (0, 0, 0.0);
    let mut climbed_up = 0;
    let mut total = 0.0;
    let mut distance = 0.0;
    let mut pose = 0.0;
    let mut steer_speed = 0.0;
    let mut steer_turn = 0.0;
    let mut stood = 0;
    let mut stood_secs = 0.0;
    let mut pay = 0.0;
    let (mut touched, mut bitten, mut bite_secs, mut bites) = (0u32, 0u32, 0.0f32, 0u32);
    for i in 0..n {
        let seed = 10_000 + i as u64;
        let mut env = match task {
            // (at `LAB_STEP_HEIGHTS`'s lowest when it is set, D-108)
            crate::env::Task::Climb => crate::env::Env::with_step(
                seed,
                repeat,
                crate::env::step_heights().map_or(crate::step::STEP_HEIGHT, |(low, _)| low),
            ),
            _ => crate::env::Env::new(seed, task, repeat),
        };
        if let Some(b) = body.clone() {
            env.set_body(b);
        }
        env.set_mode(mode);
        if let Some(c) = clip.clone() {
            env.set_clip(c);
        }
        if let Some(s) = share {
            env.set_share(s);
        }
        let mut pilot = match driver {
            Driver::Policy(p) => Some(Pilot::for_env(p, smooth)),
            Driver::Nobody { .. } => None,
        };
        let zero = vec![0.0f32; ACT_LEN];
        let mut obs = env.observe();
        let mut decisions = 0u32;
        let mut err = 0.0;
        let (mut top_tall, mut top_up) = (0.0f32, -1.0f32);
        // The two at once: the highest pelvis with the chest 0.9 upright, and the most
        // upright chest with the pelvis 0.85 high (a get-up's feet are both together).
        let (mut tall_upright, mut up_tall) = (0.0f32, -1.0f32);
        let mut end: (f32, f32);
        let mut paid = 0.0;
        loop {
            let action = match pilot.as_mut() {
                Some(p) => p.decide(&obs).to_vec(),
                None => zero.clone(),
            };
            let s = env.step(&action);
            decisions += 1;
            paid += s.reward;
            err += env.pose_error();
            let (tall, up) = env.posture_now();
            top_tall = top_tall.max(tall);
            top_up = top_up.max(up);
            if up >= 0.9 {
                tall_upright = tall_upright.max(tall);
            }
            if tall >= 0.85 {
                up_tall = up_tall.max(up);
            }
            end = (tall, up);
            if s.done {
                break;
            }
            obs = s.obs;
        }
        let secs = decisions as f32 * repeat as f32 * DT;
        // A crawl starts wherever the topple left it.
        let went = if task == crate::env::Task::Crawl {
            env.went()
        } else {
            env.pelvis().z
        };
        if std::env::var_os("LAB_TRACE").is_some() {
            eprintln!(
                "episode {i} (seed {seed}): {secs:.1} s, {went:.2} m, highest {top_tall:.2} of standing, most upright {top_up:.2}; highest while upright {tall_upright:.2}, most upright while high {up_tall:.2}; at the end {:.2} and {:.2}{}",
                end.0,
                end.1,
                if env.climbed() { ", climbed" } else { "" }
            );
        }
        total += secs;
        distance += went;
        pose += err / decisions.max(1) as f32;
        pay += paid / decisions.max(1) as f32;
        let (se, te) = env.steer_errors();
        steer_speed += se;
        steer_turn += te;
        let stayed = decisions * repeat >= crate::env::EPISODE_TICKS;
        if stayed {
            full += 1;
        }
        if stayed && env.climbed() {
            climbed_up += 1;
        }
        if env.climbed() {
            climbed += 1;
        }
        if env.kerb().is_some() {
            kerbs += 1;
        }
        if env.slope().is_some() {
            slopes += 1;
            slopes_distance += went;
            if stayed {
                slopes_full += 1;
            }
        }
        if let Some(secs) = env.got_up() {
            stood += 1;
            stood_secs += secs;
        }
        if let Some(b) = env.bite_scene() {
            if std::env::var_os("LAB_TRACE").is_some() {
                eprintln!(
                    "bite episode {i}: {}, its head {:.2} m off them at the nearest, touched {:?} s, first bite {:?} s, {} bites, its head on them {:.1} s, {:.1} s up",
                    b.kind.name(),
                    b.least,
                    b.first_touch.map(|t| t as f32 * DT),
                    b.first_bite.map(|t| t as f32 * DT),
                    b.bites,
                    b.touched as f32 * DT,
                    secs
                );
            }
            touched += u32::from(b.first_touch.is_some());
            if let Some(t) = b.first_bite {
                bitten += 1;
                bite_secs += t as f32 * DT;
            }
            bites += b.bites;
        }
    }
    Episodes {
        full,
        mean_secs: total / n as f32,
        climbed,
        kerbs,
        slopes,
        slopes_full,
        slopes_distance: slopes_distance / slopes.max(1) as f32,
        climbed_up,
        distance: distance / n as f32,
        pose_error: pose / n as f32,
        steer_speed_error: steer_speed / n as f32,
        steer_turn_error: steer_turn / n as f32,
        stood,
        touched,
        bitten,
        bite_secs: bite_secs / bitten.max(1) as f32,
        bites,
        stood_secs: stood_secs / stood.max(1) as f32,
        pay: pay / n as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Posed by the zero action with the pelvis upright, every part sits where the bind
    /// pose puts it; turned onto its side, the body is as wide as it was tall and `laid`
    /// rests it just over the floor.
    #[test]
    fn the_zero_pose_is_the_bind_pose_and_laid_lies_on_the_floor() {
        let spec = h::default_spec();
        let root = Vec3::new(1.0, 2.0, 3.0);
        let pose = posed(&spec, root, Quat::IDENTITY, &vec![0.0; ACT_LEN]);
        let bind = h::bind_pose(&spec, root, 0.0);
        for i in 0..h::PART_COUNT {
            let want: Vec3 = bind.joints[i].translation.into();
            let got: Vec3 = pose.joints[i].translation.into();
            assert!(
                (want - got).length() < 1e-4,
                "{}: {got} not {want}",
                h::PARTS[i].name
            );
            let r: Quat = pose.joints[i].rotation.into();
            assert!(
                r.angle_between(h::bind_rotation(i)) < 1e-2,
                "{}",
                h::PARTS[i].name
            );
        }
        let side = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let laid = laid(&spec, side, &vec![0.0; ACT_LEN], 0.03);
        let root: Vec3 = laid.root_offset.into();
        let lows: Vec<f32> = (0..h::PART_COUNT)
            .map(|i| {
                let c: Vec3 = laid.joints[i].translation.into();
                root.y + c.y - part_reach(&spec, i)
            })
            .collect();
        let low = lows.iter().copied().fold(f32::INFINITY, f32::min);
        assert!((low - 0.03).abs() < 1e-4, "lowest reach {low}");
        let head: Vec3 = laid.joints[h::HEAD].translation.into();
        assert!(
            head.x.abs() > 0.5 && head.y.abs() < 0.2,
            "the head out to the side: {head}"
        );
    }

    /// D-55: the mirror of a body posed by an action reads as the mirror of its observation,
    /// and mirroring twice changes nothing.
    #[test]
    fn a_mirrored_pose_reads_as_the_mirrored_observation() {
        let spec = h::default_spec();
        // an asymmetric pose, every axis of every joint somewhere off its middle
        let action: Vec<f32> = (0..ACT_LEN)
            .map(|k| ((k as f32 * 0.37 + 0.11).sin() * 0.8).clamp(-0.9, 0.9))
            .collect();
        let mirrored = mirror_action(&action);
        assert_eq!(mirror_action(&mirrored), action);
        let read = |action: &[f32]| {
            let mut world = crate::world::env_world().expect("a world");
            let ground = crate::world::floor(&mut world).expect("a floor");
            let settings = h::settings_for(&spec, 1.0, true);
            let pose = grounded(&spec, Vec3::new(0.0, 0.05, 0.0), Quat::IDENTITY, action);
            let body = h::spawn_posed(&mut world, spec.clone(), &settings, &pose).expect("a body");
            let state = State::read(&world, &body);
            observe(&world, &body, &state, &[ground], Vec3::new(0.6, 0.0, 0.8))
        };
        let a = read(&action);
        let mut b = read(&mirrored);
        // (the wish is the world's, not the body's: mirror it as the other body would see it)
        let wish = 10 + 6 * JOINTS + 4 + PROBES.len();
        b[wish] = -b[wish];
        let m = mirror_observation(&a);
        assert_eq!(mirror_observation(&m), a);
        for (k, (x, y)) in m.iter().zip(&b).enumerate() {
            assert!(
                (x - y).abs() < 2e-3,
                "observation {k}: {x} mirrored, {y} read"
            );
        }
    }

    /// The zero action is the bind pose at every joint; the extremes are the bounds.
    #[test]
    fn zero_action_is_the_bind_pose() {
        let mut state = State {
            pos: vec![Vec3::ZERO; h::PART_COUNT],
            rot: vec![Quat::IDENTITY; h::PART_COUNT],
            vel: vec![Vec3::ZERO; h::PART_COUNT],
            ang: vec![Vec3::ZERO; h::PART_COUNT],
            mass: vec![1.0; h::PART_COUNT],
        };
        for i in 0..h::PART_COUNT {
            state.rot[i] = h::bind_rotation(i);
        }
        let d = desired(&state, &vec![0.0; ACT_LEN]);
        for i in 1..h::PART_COUNT {
            let p = h::PARTS[i].parent.unwrap() as usize;
            let rel = d[p].inverse() * d[i] * bind_rel(i).inverse();
            let off = rel.to_scaled_axis().length();
            assert!(off < 1e-4, "part {i} off bind by {off}");
        }
        // The pelvis is left as it is.
        assert_eq!(d[h::PELVIS], state.rot[h::PELVIS]);
        // A knee at -1 is bent to its limit, 2.4 rad; at +1 it is straight.
        let mut bent = vec![0.0; ACT_LEN];
        let knee_at = 3 * 3 + 3 + 1 + 3 + 1 + 3; // after abdomen, chest, head, arm, elbow, arm, elbow, thigh
        bent[knee_at] = -1.0;
        let d = desired(&state, &bent);
        let rel = d[h::THIGH_L].inverse() * d[h::SHIN_L];
        let JointKind::Hinge { min, .. } = h::joint_kind(h::SHIN_L).unwrap() else {
            panic!("a knee is a hinge")
        };
        assert!(
            (rel.to_scaled_axis().length() + min).abs() < 1e-3,
            "{rel:?} against {min}"
        );
    }

    #[test]
    fn widths_agree() {
        let kinds: usize = (1..h::PART_COUNT)
            .map(|i| match h::joint_kind(i).unwrap() {
                JointKind::Hinge { .. } => 1,
                JointKind::Free { .. } => 3,
            })
            .sum();
        assert_eq!(kinds, ACT_LEN);
    }
}
