//! Driving a humanoid through its motors. Every part has a desired orientation in the world,
//! built in the body's heading frame; each joint's motor is aimed at the relative rotation
//! between its two parts' desired orientations, so an error at either part pulls both back.
//! The balance term leans the legs and trunk against the feet, which stay flat: the ankle
//! strategy, a torque at the ankles against the centre of mass drifting off the feet.
//!
//! An earlier version aimed each joint from the parent's actual orientation, so that every
//! part chased the world on its own. That never rights the pelvis, which no joint owns, and the
//! body toppled in two seconds; the relative form below stands.

use glam::{Quat, Vec3};
use oxijolt::*;

use crate::humanoid::{self as h, Body, State};

/// A leg's pose: hip flexion (forward positive), knee flexion, foot pitch in the world, and hip
/// abduction (outward positive), radians.
#[derive(Clone, Copy, Debug, Default)]
pub struct Leg {
    pub hip: f32,
    pub knee: f32,
    pub foot: f32,
    pub abduct: f32,
}

impl Leg {
    pub fn lerp(self, to: Leg, t: f32) -> Leg {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Leg {
            hip: l(self.hip, to.hip),
            knee: l(self.knee, to.knee),
            foot: l(self.foot, to.foot),
            abduct: l(self.abduct, to.abduct),
        }
    }
}

/// The whole-body target of one tick.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub left: Leg,
    pub right: Leg,
    /// Forward lean of the trunk, radians, positive toward +Z.
    pub trunk_pitch: f32,
    /// Sideways lean of the trunk, radians, positive tilting its top toward -X (the body's
    /// right): the hip strategy in the frontal plane, where the feet are too narrow for
    /// the ankles to do much.
    pub trunk_roll: f32,
    /// The hip strategy: how much the trunk bends forward per metre the centre of mass is
    /// ahead of the support (and per metre per second it drifts, through `kd / kp`). Bending
    /// the trunk forward pushes the hips back. 0 leaves the ankles to do all the work.
    pub hip_gain: f32,
    /// Where the centre of mass should be, in the world's XZ: over the stance.
    pub support: Vec3,
    /// Balance gains: tilt per metre of error and per metre per second of drift.
    pub kp: f32,
    pub kd: f32,
    pub max_tilt: f32,
}

impl Target {
    pub fn standing(support: Vec3) -> Self {
        Target {
            left: Leg::default(),
            right: Leg::default(),
            trunk_pitch: 0.0,
            trunk_roll: 0.0,
            hip_gain: 0.0,
            support,
            kp: 5.0,
            kd: 1.2,
            max_tilt: 0.35,
        }
    }
}

/// Rotations of a leg's parts in the world for `leg` on `side` (+1 left, -1 right).
pub fn leg_rotations(leg: Leg, side: f32) -> (Quat, Quat, Quat) {
    let abduct = Quat::from_rotation_z(leg.abduct * side);
    let thigh = abduct * Quat::from_rotation_x(-leg.hip);
    let shin = abduct * Quat::from_rotation_x(-leg.hip + leg.knee);
    let foot = Quat::from_rotation_x(leg.foot);
    (thigh, shin, foot)
}

/// The balance error: where the centre of mass is against the support, plus where it is
/// going, in metres of the world's XZ plane.
fn balance_error(state: &State, target: &Target) -> Vec3 {
    let com = state.centre_of_mass();
    let vel = state.com_velocity();
    let error = Vec3::new(com.x - target.support.x, 0.0, com.z - target.support.z);
    let drift = Vec3::new(vel.x, 0.0, vel.z);
    error + drift * (target.kd / target.kp.max(1e-6))
}

/// The lean that moves the centre of mass back over the support: a tilt of the up axis away
/// from the error, bounded.
pub fn lean(state: &State, target: &Target) -> Quat {
    let tilt = -balance_error(state, target) * target.kp;
    let angle = tilt.length().min(target.max_tilt);
    if angle < 1e-4 {
        return Quat::IDENTITY;
    }
    let axis = Vec3::Y.cross(tilt / tilt.length()).normalize();
    Quat::from_axis_angle(axis, angle)
}

/// The body's heading: the pelvis's facing turned flat, as a rotation about Y. Targets are
/// given in this frame, so the controller corrects pitch and roll against the world and never
/// asks the hips and ankles to twist against their limits as the body turns.
pub fn heading(state: &State) -> Quat {
    let forward = state.rot[h::PELVIS] * Vec3::Z;
    let flat = Vec3::new(forward.x, 0.0, forward.z);
    if flat.length_squared() < 1e-6 {
        return Quat::IDENTITY;
    }
    Quat::from_rotation_y(flat.x.atan2(flat.z))
}

/// Desired world rotation of every part for `target`, with the balance lean folded in.
pub fn desired(state: &State, target: &Target) -> Vec<Quat> {
    let lean = lean(state, target);
    let heading = heading(state);
    // The hip strategy bends the trunk forward when the mass is ahead of the feet.
    let ahead = (heading.inverse() * balance_error(state, target)).z;
    let pitch = (target.trunk_pitch + target.hip_gain * ahead).clamp(-0.6, 0.6);
    let trunk =
        lean * heading * Quat::from_rotation_z(target.trunk_roll) * Quat::from_rotation_x(pitch);
    let (thigh_l, shin_l, foot_l) = leg_rotations(target.left, 1.0);
    let (thigh_r, shin_r, foot_r) = leg_rotations(target.right, -1.0);
    // Arms droop 60 degrees from the T-pose; the shoulder cone is 74.
    let droop = 60f32.to_radians();
    let arm_l = trunk * Quat::from_rotation_z(-droop) * h::bind_rotation(h::UPPER_ARM_L);
    let arm_r = trunk * Quat::from_rotation_z(droop) * h::bind_rotation(h::UPPER_ARM_R);
    let mut out = vec![Quat::IDENTITY; h::PART_COUNT];
    out[h::PELVIS] = lean * heading;
    out[h::ABDOMEN] = trunk;
    out[h::CHEST] = trunk;
    out[h::HEAD] = trunk;
    out[h::UPPER_ARM_L] = arm_l;
    out[h::FOREARM_L] = arm_l;
    out[h::UPPER_ARM_R] = arm_r;
    out[h::FOREARM_R] = arm_r;
    out[h::THIGH_L] = lean * heading * thigh_l;
    out[h::SHIN_L] = lean * heading * shin_l;
    out[h::FOOT_L] = heading * foot_l;
    out[h::THIGH_R] = lean * heading * thigh_r;
    out[h::SHIN_R] = lean * heading * shin_r;
    out[h::FOOT_R] = heading * foot_r;
    out
}

/// Aims every joint motor at the rotation between its parts' `desired` orientations, then
/// wakes the ragdoll. Translations are not driven; the current ones are passed through.
pub fn drive(
    world: &mut PhysicsWorld,
    body: &Body,
    state: &State,
    desired: &[Quat],
) -> Result<(), RagdollError> {
    let n = h::PART_COUNT;
    let pose = SkeletonPose {
        root_offset: state.pos[0].into(),
        joints: (0..n)
            .map(|i| JointTransform {
                translation: (state.pos[i] - state.pos[0]).into(),
                rotation: desired[i].normalize().into(),
            })
            .collect(),
    };
    world
        .ragdoll_mut(body.id)?
        .drive_to_pose_using_motors(&pose)
}

/// One controller tick: read, decide, drive. Returns the state it read.
pub fn tick(world: &mut PhysicsWorld, body: &Body, target: &Target) -> State {
    let state = State::read(world, body);
    let desired = desired(&state, target);
    drive(world, body, &state, &desired).expect("a live ragdoll");
    state
}

/// The point between the soles of both feet, or under one, in the world.
pub fn feet_centre(state: &State, left: bool, right: bool) -> Vec3 {
    let l = state.pos[h::FOOT_L];
    let r = state.pos[h::FOOT_R];
    match (left, right) {
        (true, true) => (l + r) * 0.5,
        (true, false) => l,
        (false, true) => r,
        (false, false) => (l + r) * 0.5,
    }
}
