//! A 14-part humanoid ragdoll: the 12 capsules of oxijolt's test humanoid (pelvis, abdomen,
//! chest, head, two-part arms and legs) plus two box feet on swing-twist ankles. Every joint
//! carries a position motor with a torque limit, so the body is driven the way a muscle drives
//! it: a spring toward a target angle that can only pull so hard.
//!
//! Bind pose: standing along +Y, facing +Z, arms out in a T, pelvis at the origin, soles 0.92 m
//! below it.
//!
//! The parts' roles, joints, ranges and muscles are the humanoid; their sizes, masses, places
//! and looks are a `Spec`, data (`bodies/*.gmbd`, rule 3). The capsule man above is the
//! built-in `Spec::capsule`; a body cut from a model (`train/body.py`) carries a mesh per part
//! and sits in the same bind pose, so every clip and every joint convention carries over.

use std::sync::Arc;

use glam::{Quat, Vec3};
use oxijolt::*;

/// Total mass of the twelve original parts, kg; the feet add 1.5 % each.
pub const MASS: f32 = 80.0;
pub const PART_COUNT: usize = 14;
/// Height of the pelvis origin over the soles, metres.
pub const PELVIS_HEIGHT: f32 = 0.92;
/// Friction torque on every joint while no motor drives it, N·m.
const JOINT_FRICTION: f32 = 1.0;

pub const PELVIS: usize = 0;
pub const ABDOMEN: usize = 1;
pub const CHEST: usize = 2;
pub const HEAD: usize = 3;
pub const UPPER_ARM_L: usize = 4;
pub const FOREARM_L: usize = 5;
pub const UPPER_ARM_R: usize = 6;
pub const FOREARM_R: usize = 7;
pub const THIGH_L: usize = 8;
pub const SHIN_L: usize = 9;
pub const THIGH_R: usize = 10;
pub const SHIN_R: usize = 11;
pub const FOOT_L: usize = 12;
pub const FOOT_R: usize = 13;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Geometry {
    /// A capsule along the part's Y axis.
    Capsule { half_height: f32, radius: f32 },
    /// A box with these half extents.
    Box(Vec3),
}

pub struct Part {
    pub name: &'static str,
    pub parent: Option<u32>,
    pub mass_fraction: f32,
    pub geometry: Geometry,
    pub centre: Vec3,
    /// The capsule lies along X (the arms) rather than Y.
    pub along_x: bool,
}

const fn capsule(
    name: &'static str,
    parent: Option<u32>,
    mass_fraction: f32,
    half_height: f32,
    radius: f32,
    centre: [f32; 3],
    along_x: bool,
) -> Part {
    Part {
        name,
        parent,
        mass_fraction,
        geometry: Geometry::Capsule {
            half_height,
            radius,
        },
        centre: Vec3::new(centre[0], centre[1], centre[2]),
        along_x,
    }
}

const fn foot(name: &'static str, parent: u32, x: f32) -> Part {
    Part {
        name,
        parent: Some(parent),
        mass_fraction: 0.015,
        geometry: Geometry::Box(Vec3::new(0.045, 0.03, 0.11)),
        centre: Vec3::new(x, -0.89, 0.04),
        along_x: false,
    }
}

/// Parts in skeleton order; parents precede children.
pub const PARTS: [Part; PART_COUNT] = [
    capsule("pelvis", None, 0.142, 0.04, 0.12, [0.0, 0.0, 0.0], false),
    capsule(
        "abdomen",
        Some(0),
        0.139,
        0.04,
        0.10,
        [0.0, 0.26, 0.0],
        false,
    ),
    capsule("chest", Some(1), 0.216, 0.07, 0.13, [0.0, 0.54, 0.0], false),
    capsule("head", Some(2), 0.081, 0.04, 0.10, [0.0, 0.86, 0.0], false),
    capsule(
        "upper_arm_l",
        Some(2),
        0.028,
        0.10,
        0.045,
        [0.255, 0.60, 0.0],
        true,
    ),
    capsule(
        "forearm_l",
        Some(4),
        0.022,
        0.11,
        0.04,
        [0.53, 0.60, 0.0],
        true,
    ),
    capsule(
        "upper_arm_r",
        Some(2),
        0.028,
        0.10,
        0.045,
        [-0.255, 0.60, 0.0],
        true,
    ),
    capsule(
        "forearm_r",
        Some(6),
        0.022,
        0.11,
        0.04,
        [-0.53, 0.60, 0.0],
        true,
    ),
    capsule(
        "thigh_l",
        Some(0),
        0.100,
        0.14,
        0.065,
        [0.09, -0.305, 0.0],
        false,
    ),
    capsule(
        "shin_l",
        Some(8),
        0.061,
        0.15,
        0.05,
        [0.09, -0.69, 0.0],
        false,
    ),
    capsule(
        "thigh_r",
        Some(0),
        0.100,
        0.14,
        0.065,
        [-0.09, -0.305, 0.0],
        false,
    ),
    capsule(
        "shin_r",
        Some(10),
        0.061,
        0.15,
        0.05,
        [-0.09, -0.69, 0.0],
        false,
    ),
    foot("foot_l", 9, 0.09),
    foot("foot_r", 11, -0.09),
];

/// The strength of a joint: the motor spring's stiffness (N·m/rad) and damping (N·m·s/rad)
/// toward its target, and the most torque it may use, N·m. Stiffness is given outright, not as
/// a frequency: Jolt's frequency mode scales the spring with the part's own inertia, not with
/// the body the part carries, which left a 5 Hz knee far too soft to stand on.
#[derive(Clone, Copy)]
pub struct Muscle {
    pub stiffness: f32,
    pub damping: f32,
    pub torque: f32,
}

/// Muscles per joint, by the child part. Roughly human: strong hips and knees, weaker ankles,
/// a stiff trunk, light arms and neck.
pub fn muscle(part: usize) -> Muscle {
    let m = |stiffness, damping, torque| Muscle {
        stiffness,
        damping,
        torque,
    };
    match part {
        ABDOMEN | CHEST => m(3000.0, 100.0, 200.0),
        HEAD => m(300.0, 10.0, 25.0),
        UPPER_ARM_L | UPPER_ARM_R => m(400.0, 15.0, 60.0),
        FOREARM_L | FOREARM_R => m(200.0, 8.0, 40.0),
        THIGH_L | THIGH_R => m(3000.0, 100.0, 300.0),
        SHIN_L | SHIN_R => m(3000.0, 100.0, 250.0),
        FOOT_L | FOOT_R => m(2000.0, 60.0, 140.0),
        _ => m(0.0, 0.0, 0.0),
    }
}

/// A scale on every muscle's stiffness (its damping by the square root, so the damping
/// ratio holds), from `LAB_STIFF`, for measuring softer springs against the table above: at
/// 3000 N·m/rad a hip saturates its 300 N·m within 0.1 rad of its target, which is a
/// hydraulic ram's response, not a muscle's. 1 when unset.
pub fn stiffness_scale() -> f32 {
    static SCALE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *SCALE.get_or_init(|| {
        std::env::var("LAB_STIFF")
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .filter(|k: &f32| *k > 0.0 && k.is_finite())
            .unwrap_or(1.0)
    })
}

/// The motor of `part`'s joint: the muscle table scaled by `LAB_STIFF` and by the body's
/// mass against the capsule man's, so a lighter body is a lighter person, not a weaker one.
fn motor(spec: &Spec, part: usize, scale: f32) -> MotorSettings {
    let muscle = muscle(part);
    let scale = scale * spec.parts[part].strength;
    let k = stiffness_scale();
    let m = spec.mass / MASS * if spec.parts[part].cut { CUT_SHARE } else { 1.0 };
    MotorSettings::default()
        .spring(SpringSettings::StiffnessAndDamping {
            stiffness: muscle.stiffness * k * m,
            damping: muscle.damping * k.sqrt() * m,
        })
        .torque_limits(-muscle.torque * scale * m, muscle.torque * scale * m)
}

const X: oxijolt::Vec3 = oxijolt::Vec3::new(1.0, 0.0, 0.0);
const Y: oxijolt::Vec3 = oxijolt::Vec3::new(0.0, 1.0, 0.0);

fn neg(v: oxijolt::Vec3) -> oxijolt::Vec3 {
    oxijolt::Vec3::new(-v.x, -v.y, -v.z)
}

fn at(p: [f32; 3]) -> RVec3 {
    RVec3::new(p[0], p[1], p[2])
}

/// The ankle's roll (and the climb's older measurements' cone), radians: how far the sole
/// may tilt sideways. Pitch is asymmetric (`ANKLE_UP`, `ANKLE_DOWN`): toes up less than down.
pub const ANKLE_CONE: f32 = 0.35;
/// Dorsiflexion, toes up, radians (20 degrees).
pub const ANKLE_UP: f32 = 0.35;
/// Plantarflexion, toes down, radians (45 degrees).
pub const ANKLE_DOWN: f32 = 0.8;
/// Twist about the shin, radians (15 degrees).
pub const ANKLE_TWIST: f32 = 0.26;
/// The hip, radians: flexion 110 degrees, extension 15, abduction 40, adduction 20, twist 25.
pub const HIP_FLEXION: f32 = 1.92;
pub const HIP_EXTENSION: f32 = 0.26;
pub const HIP_ABDUCTION: f32 = 0.7;
pub const HIP_ADDUCTION: f32 = 0.35;
pub const HIP_TWIST: f32 = 0.44;
/// The shoulder from the T-pose, radians: forward 120 degrees, back 80, up or down 95 (the
/// arm hangs at 90), twist 45. A pyramid, so the arm cannot go far behind the back.
pub const SHOULDER_FORWARD: f32 = 2.1;
pub const SHOULDER_BACK: f32 = 1.4;
pub const SHOULDER_UP_DOWN: f32 = 1.66;
pub const SHOULDER_TWIST: f32 = 0.79;

/// What a joint's motor may be asked, in the parent part's frame. A hinge turns about one
/// axis (given in the bind pose's world frame) between two angles. A free joint — swing-twist,
/// or the hips' six-DOF pyramid — takes a target rotation whose scaled-axis components stay
/// within a bound per local axis. These are the limits `joint_with` builds, written once more
/// so a learned body (`learn`) can scale its targets to them; the two must agree, so change
/// them together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum JointKind {
    Hinge { axis: Vec3, min: f32, max: f32 },
    Free { bounds: [(f32, f32); 3] },
}

pub fn joint_kind(part: usize) -> Option<JointKind> {
    joint_kind_with(part, ANKLE_CONE)
}

/// `joint_kind` with the ankle cone given.
pub fn joint_kind_with(part: usize, ankle_cone: f32) -> Option<JointKind> {
    let sym = |x: f32, y: f32, z: f32| JointKind::Free {
        bounds: [(-x, x), (-y, y), (-z, z)],
    };
    let hinge = |axis, min, max| JointKind::Hinge { axis, min, max };
    Some(match part {
        ABDOMEN => sym(0.4, 0.26, 0.4),
        CHEST => sym(0.3, 0.35, 0.3),
        HEAD => sym(0.6, 0.8, 0.6),
        // Twist about the arm (X); about Y the arm swings forward (the negative turn on the
        // left, positive on the right) and back; about Z up and down.
        UPPER_ARM_L => JointKind::Free {
            bounds: [
                (-SHOULDER_TWIST, SHOULDER_TWIST),
                (-SHOULDER_FORWARD, SHOULDER_BACK),
                (-SHOULDER_UP_DOWN, SHOULDER_UP_DOWN),
            ],
        },
        UPPER_ARM_R => JointKind::Free {
            bounds: [
                (-SHOULDER_TWIST, SHOULDER_TWIST),
                (-SHOULDER_BACK, SHOULDER_FORWARD),
                (-SHOULDER_UP_DOWN, SHOULDER_UP_DOWN),
            ],
        },
        FOREARM_L => hinge(-Vec3::Y, 0.0, 2.45),
        FOREARM_R => hinge(Vec3::Y, 0.0, 2.45),
        SHIN_L | SHIN_R => hinge(-Vec3::X, -2.45, 0.0),
        // Flexion forward is a negative turn about X; abduction outward is +Z on the left
        // and -Z on the right; twist about the thigh is Y.
        THIGH_L => JointKind::Free {
            bounds: [
                (-HIP_FLEXION, HIP_EXTENSION),
                (-HIP_TWIST, HIP_TWIST),
                (-HIP_ADDUCTION, HIP_ABDUCTION),
            ],
        },
        THIGH_R => JointKind::Free {
            bounds: [
                (-HIP_FLEXION, HIP_EXTENSION),
                (-HIP_TWIST, HIP_TWIST),
                (-HIP_ABDUCTION, HIP_ADDUCTION),
            ],
        },
        // Pitch about X: toes down is positive; roll about Z; twist about the shin (Y).
        FOOT_L | FOOT_R => JointKind::Free {
            bounds: [
                (-ANKLE_UP, ANKLE_DOWN),
                (-ANKLE_TWIST, ANKLE_TWIST),
                (-ankle_cone, ankle_cone),
            ],
        },
        _ => return None,
    })
}

/// The joint of `part` to its parent, in the bind pose; `None` for the pelvis. `strength`
/// scales every torque limit (1 is the table above, 0 makes a passive ragdoll).
pub fn joint(part: usize, strength: f32) -> Option<RagdollJoint> {
    joint_with(&default_spec(), part, strength, ANKLE_CONE)
}

/// `joint` on `spec`'s anchors with the ankle cone given, for the climb's measurements.
pub fn joint_with(
    spec: &Spec,
    part: usize,
    strength: f32,
    ankle_cone: f32,
) -> Option<RagdollJoint> {
    let p = spec.parts[part].joint.to_array();
    let cone = |p: [f32; 3], twist_axis, plane_axis, half: f32, twist: f32| {
        RagdollJoint::SwingTwist(
            SwingTwistConstraintSettings::new(at(p), twist_axis, plane_axis)
                .half_cone_angles(half, half)
                .twist_limits(-twist, twist)
                .max_friction_torque(JOINT_FRICTION)
                .swing_motor(motor(spec, part, strength))
                .twist_motor(motor(spec, part, strength)),
        )
    };
    let hinge = |p: [f32; 3], axis, normal, min: f32, max: f32| {
        RagdollJoint::Hinge(
            HingeConstraintSettings::new(at(p), axis, normal)
                .limits(min, max)
                .max_friction_torque(JOINT_FRICTION)
                .motor(motor(spec, part, strength)),
        )
    };
    // A six-DOF pyramid: a twist axis, a plane axis, and a limit per rotation axis in the
    // constraint's frame (X the twist axis, Y the plane axis, Z their cross), for the joints
    // whose ranges are not symmetric: the hips and the ankles.
    let pyramid = |p: [f32; 3],
                   twist_axis: oxijolt::Vec3,
                   plane_axis: oxijolt::Vec3,
                   twist: (f32, f32),
                   about_plane: (f32, f32),
                   about_cross: (f32, f32)| {
        let limited = |(min, max): (f32, f32)| SixDofAxis::Limited { min, max };
        let mut s = SixDofConstraintSettings::new(at(p), twist_axis, plane_axis)
            .swing_type(SwingType::Pyramid)
            .axis(SixDofConstraintAxis::RotationX, limited(twist))
            .axis(SixDofConstraintAxis::RotationY, limited(about_plane))
            .axis(SixDofConstraintAxis::RotationZ, limited(about_cross));
        for axis in [
            SixDofConstraintAxis::TranslationX,
            SixDofConstraintAxis::TranslationY,
            SixDofConstraintAxis::TranslationZ,
        ] {
            s = s.axis(axis, SixDofAxis::Fixed);
        }
        for axis in [
            SixDofConstraintAxis::RotationX,
            SixDofConstraintAxis::RotationY,
            SixDofConstraintAxis::RotationZ,
        ] {
            s = s
                .max_friction(axis, JOINT_FRICTION)
                .motor(axis, motor(spec, part, strength));
        }
        RagdollJoint::SixDof(s)
    };
    // The thigh is the twist axis (down); the plane axis points out of the body's left on
    // the left hip and right on the right, so about it flexion forward is the negative turn
    // on the left and positive on the right, and the cross axis (Z on the left, -Z on the
    // right) carries abduction as the positive turn on both.
    let hip = |side: f32| {
        let plane = if side > 0.0 { X } else { neg(X) };
        let flexion = if side > 0.0 {
            (-HIP_FLEXION, spec.hip_back)
        } else {
            (-spec.hip_back, HIP_FLEXION)
        };
        pyramid(
            p,
            neg(Y),
            plane,
            (-HIP_TWIST, HIP_TWIST),
            flexion,
            (-HIP_ADDUCTION, HIP_ABDUCTION),
        )
    };
    // The ankle: the shin is the twist axis (up), the plane axis X, so about it toes down
    // is the positive turn; roll is about the cross axis (Z).
    let ankle = || {
        pyramid(
            p,
            Y,
            X,
            (-ANKLE_TWIST, ANKLE_TWIST),
            (-spec.ankle_up, ANKLE_DOWN),
            (-ankle_cone, ankle_cone),
        )
    };
    // The shoulder: the arm is the twist axis, up the plane axis, so about it the arm swings
    // back (the positive turn on the left, where the arm points +X) or forward; about the
    // cross axis it goes up (positive on both sides) or down. A pyramid: the arm may not go
    // far behind the back.
    let shoulder = |side: f32| {
        let swing = if side > 0.0 {
            (-SHOULDER_FORWARD, SHOULDER_BACK)
        } else {
            (-SHOULDER_BACK, SHOULDER_FORWARD)
        };
        pyramid(
            p,
            if side > 0.0 { X } else { neg(X) },
            Y,
            (-SHOULDER_TWIST, SHOULDER_TWIST),
            swing,
            (-SHOULDER_UP_DOWN, SHOULDER_UP_DOWN),
        )
    };
    Some(match part {
        ABDOMEN => cone(p, Y, X, 0.4, 0.26),
        CHEST => cone(p, Y, X, 0.3, 0.35),
        HEAD => cone(p, Y, X, 0.6, 0.8),
        UPPER_ARM_L => shoulder(1.0),
        UPPER_ARM_R => shoulder(-1.0),
        FOREARM_L => hinge(p, neg(Y), X, 0.0, 2.45),
        FOREARM_R => hinge(p, Y, neg(X), 0.0, 2.45),
        SHIN_L => hinge(p, neg(X), neg(Y), -2.45, 0.0),
        SHIN_R => hinge(p, neg(X), neg(Y), -2.45, 0.0),
        THIGH_L => hip(1.0),
        THIGH_R => hip(-1.0),
        FOOT_L | FOOT_R => ankle(),
        _ => return None,
    })
}

/// The bind rotation of a part: a quarter turn about Z for the arms, identity otherwise.
pub fn bind_rotation(part: usize) -> Quat {
    if PARTS[part].along_x {
        Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2)
    } else {
        Quat::IDENTITY
    }
}

pub fn shapes(spec: &Spec) -> Vec<Shape> {
    spec.parts.iter().map(PartSpec::shape).collect()
}

pub fn skeleton() -> Skeleton {
    let joints: Vec<SkeletonJoint<'_>> = PARTS
        .iter()
        .map(|part| SkeletonJoint {
            name: part.name,
            parent: part.parent,
        })
        .collect();
    Skeleton::new(&joints).unwrap()
}

/// Ragdoll settings for the default body (`default_spec`) with motors scaled by `strength`,
/// feet and shins swept when `sweep_legs`.
pub fn settings(strength: f32, sweep_legs: bool) -> RagdollSettings {
    settings_for(&default_spec(), strength, sweep_legs)
}

/// `settings` with the ankle cone given.
pub fn settings_with(strength: f32, sweep_legs: bool, ankle_cone: f32) -> RagdollSettings {
    settings_for_with(&default_spec(), strength, sweep_legs, ankle_cone)
}

/// Ragdoll settings for `spec`.
pub fn settings_for(spec: &Spec, strength: f32, sweep_legs: bool) -> RagdollSettings {
    settings_for_with(spec, strength, sweep_legs, ANKLE_CONE)
}

/// `settings_for` with the ankle cone given.
pub fn settings_for_with(
    spec: &Spec,
    strength: f32,
    sweep_legs: bool,
    ankle_cone: f32,
) -> RagdollSettings {
    settings_layered(spec, strength, sweep_legs, ankle_cone, None)
}

/// `settings_for` with every part on object layer `layer`, which must be in the world it is
/// made in (D-93: the game's flesh, which its cars' wheels do not stand on).
pub fn settings_on_layer(
    spec: &Spec,
    strength: f32,
    sweep_legs: bool,
    layer: ObjectLayer,
) -> RagdollSettings {
    settings_layered(spec, strength, sweep_legs, ANKLE_CONE, Some(layer))
}

fn settings_layered(
    spec: &Spec,
    strength: f32,
    sweep_legs: bool,
    ankle_cone: f32,
    layer: Option<ObjectLayer>,
) -> RagdollSettings {
    let shapes = shapes(spec);
    let parts: Vec<RagdollPart<'_>> = (0..PART_COUNT)
        .map(|i| {
            let part = &spec.parts[i];
            // A sensor collides with nothing; Jolt sweeps no sensor.
            let swept = sweep_legs && matches!(i, SHIN_L | SHIN_R | FOOT_L | FOOT_R) && !part.cut;
            let body = BodySettings::new_dynamic()
                .sensor(part.cut)
                .position(part.centre.into())
                .rotation(bind_rotation(i).into())
                .mass(spec.mass * part.mass_fraction)
                .friction(0.9)
                .linear_damping(0.1)
                .angular_damping(0.2)
                .motion_quality(if swept {
                    MotionQuality::LinearCast
                } else {
                    MotionQuality::Discrete
                });
            let body = match layer {
                Some(l) => body.object_layer(l),
                None => body,
            };
            RagdollPart {
                shape: &shapes[i],
                body,
                joint: joint_with(spec, i, strength, ankle_cone),
            }
        })
        .collect();
    RagdollSettings::new(&skeleton(), &parts).unwrap()
}

/// The bind pose of `spec` with the pelvis at `root`.
pub fn bind_pose(spec: &Spec, root: Vec3, yaw: f32) -> SkeletonPose {
    let turn = Quat::from_rotation_y(yaw);
    SkeletonPose {
        root_offset: root.into(),
        joints: (0..PART_COUNT)
            .map(|i| JointTransform {
                translation: (turn * spec.parts[i].centre).into(),
                rotation: (turn * bind_rotation(i)).into(),
            })
            .collect(),
    }
}

/// A standing default-body humanoid at `foot_point` (where the soles touch), facing +Z
/// turned by `yaw`.
pub fn spawn(
    world: &mut PhysicsWorld,
    settings: &RagdollSettings,
    foot_point: Vec3,
    yaw: f32,
) -> Result<Body, RagdollError> {
    spawn_with(world, default_spec(), settings, foot_point, yaw)
}

/// A standing humanoid built to `spec` (whose `settings` these must be) at `foot_point`.
pub fn spawn_with(
    world: &mut PhysicsWorld,
    spec: Arc<Spec>,
    settings: &RagdollSettings,
    foot_point: Vec3,
    yaw: f32,
) -> Result<Body, RagdollError> {
    let root = foot_point + Vec3::new(0.0, spec.pelvis_height + 0.005, 0.0);
    let id = world.create_ragdoll(
        settings,
        Some(&bind_pose(&spec, root, yaw)),
        Activation::Activate,
    )?;
    let parts = world.ragdoll(id)?.body_ids().to_vec();
    Ok(Body { id, parts, spec })
}

/// A humanoid built to `spec` in `pose` (`learn::posed`: lying as a get-up's capture
/// starts, for one), with its motors off until asked.
pub fn spawn_posed(
    world: &mut PhysicsWorld,
    spec: Arc<Spec>,
    settings: &RagdollSettings,
    pose: &SkeletonPose,
) -> Result<Body, RagdollError> {
    let id = world.create_ragdoll(settings, Some(pose), Activation::Activate)?;
    let parts = world.ragdoll(id)?.body_ids().to_vec();
    world.ragdoll_mut(id)?.stop_motors();
    Ok(Body { id, parts, spec })
}

pub struct Body {
    pub id: RagdollId,
    pub parts: Vec<BodyId>,
    /// What the body was built to.
    pub spec: Arc<Spec>,
}

/// A triangle mesh in a part's own frame (metres; the capsule's axis is Y), flat shaded:
/// every face owns its three vertices, each with a colour.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Mesh {
    pub vertices: Vec<(Vec3, [u8; 3])>,
    pub faces: Vec<[u32; 3]>,
}

impl Mesh {
    /// A coarser copy for the page's low-poly view (2026-10-28, "i'd like to see the
    /// lower poly version as a toggle"): the vertices snapped to a grid and merged, the
    /// faces that collapse or repeat dropped, the cell grown by a quarter at a time until
    /// the faces are at or under `target`. A mesh already under it comes back as it is.
    /// The look is the model's with its detail planed off, not a resculpt; flat colours
    /// stay, every surviving face keeping its own colour on its three merged corners.
    /// Only the drawing changes: the collision shapes, the joints and so the learning are
    /// the body's, not the mesh's.
    pub fn simplified(&self, target: usize) -> Mesh {
        if self.faces.len() <= target {
            return self.clone();
        }
        let mut cell = 0.01f32;
        loop {
            let out = self.clustered(cell);
            if out.faces.len() <= target || cell > 1.0 {
                return out;
            }
            cell *= 1.25;
        }
    }

    fn clustered(&self, cell: f32) -> Mesh {
        use std::collections::{HashMap, HashSet};
        let key = |v: Vec3| {
            [
                (v.x / cell).floor() as i32,
                (v.y / cell).floor() as i32,
                (v.z / cell).floor() as i32,
            ]
        };
        let mut cells: HashMap<[i32; 3], (Vec3, u32)> = HashMap::new();
        for (v, _) in &self.vertices {
            let e = cells.entry(key(*v)).or_insert((Vec3::ZERO, 0));
            e.0 += *v;
            e.1 += 1;
        }
        let mut seen: HashSet<[[i32; 3]; 3]> = HashSet::new();
        let mut out = Mesh::default();
        for f in &self.faces {
            let k = [
                key(self.vertices[f[0] as usize].0),
                key(self.vertices[f[1] as usize].0),
                key(self.vertices[f[2] as usize].0),
            ];
            if k[0] == k[1] || k[1] == k[2] || k[0] == k[2] {
                continue;
            }
            let mut sorted = k;
            sorted.sort();
            if !seen.insert(sorted) {
                continue;
            }
            let colour = self.vertices[f[0] as usize].1;
            let base = out.vertices.len() as u32;
            for kk in k {
                let (sum, n) = cells[&kk];
                out.vertices.push((sum / n as f32, colour));
            }
            out.faces.push([base, base + 1, base + 2]);
        }
        out
    }
}

#[cfg(test)]
mod simplify_tests {
    use super::*;

    /// A 40 by 40 grid over a metre square, two faces a cell, every face its own colour.
    fn dense() -> Mesh {
        let mut m = Mesh::default();
        let n = 40;
        for i in 0..n {
            for j in 0..n {
                let at = |a: usize, b: usize| {
                    Vec3::new(
                        a as f32 / n as f32,
                        (a * b % 7) as f32 * 0.001,
                        b as f32 / n as f32,
                    )
                };
                let colour = [(i * 6) as u8, (j * 6) as u8, 128];
                for tri in [
                    [(i, j), (i + 1, j), (i, j + 1)],
                    [(i + 1, j), (i + 1, j + 1), (i, j + 1)],
                ] {
                    let base = m.vertices.len() as u32;
                    for (a, b) in tri {
                        m.vertices.push((at(a, b), colour));
                    }
                    m.faces.push([base, base + 1, base + 2]);
                }
            }
        }
        m
    }

    #[test]
    fn planes_a_dense_mesh_down_to_the_target_and_keeps_flat_colours() {
        let full = dense();
        assert_eq!(full.faces.len(), 3200);
        let low = full.simplified(220);
        assert!(low.faces.len() <= 220, "{} faces", low.faces.len());
        assert!(
            low.faces.len() >= 40,
            "{} faces: planed to nothing",
            low.faces.len()
        );
        assert_eq!(
            low.vertices.len(),
            low.faces.len() * 3,
            "every face owns its corners"
        );
        for f in &low.faces {
            let c = low.vertices[f[0] as usize].1;
            assert_eq!(low.vertices[f[1] as usize].1, c);
            assert_eq!(low.vertices[f[2] as usize].1, c);
            let (a, b, d) = (
                low.vertices[f[0] as usize].0,
                low.vertices[f[1] as usize].0,
                low.vertices[f[2] as usize].0,
            );
            assert!((b - a).cross(d - a).length() > 1e-6, "a face with no area");
        }
        let bounds = |m: &Mesh| {
            m.vertices
                .iter()
                .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), (v, _)| {
                    (lo.min(*v), hi.max(*v))
                })
        };
        let (lo, hi) = bounds(&low);
        assert!(
            lo.x >= 0.0 && hi.x <= 1.0 && lo.z >= 0.0 && hi.z <= 1.0,
            "stays inside the original"
        );
    }

    /// The bodies in the repo, planed to the recorder's budget: prints each body's faces full
    /// and low (`cargo test -p lab the_bodies_planed -- --nocapture`), checks the budget.
    #[test]
    fn the_bodies_planed_to_the_page_budget() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bodies");
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("gmbd") {
                continue;
            }
            let spec = Spec::load(&path).expect("a body file reads");
            let (mut full, mut low) = (0, 0);
            for part in &spec.parts {
                if let Some(m) = &part.mesh {
                    let l = m.simplified(220);
                    assert!(l.faces.len() <= 220.max(m.faces.len()));
                    full += m.faces.len();
                    low += l.faces.len();
                }
            }
            println!("{}: {} faces, {} low", spec.name, full, low);
            assert!(low <= full);
        }
    }

    #[test]
    fn a_small_mesh_is_left_as_it_is() {
        let mut m = Mesh::default();
        m.vertices = vec![
            (Vec3::ZERO, [1, 2, 3]),
            (Vec3::X, [1, 2, 3]),
            (Vec3::Y, [1, 2, 3]),
        ];
        m.faces = vec![[0, 1, 2]];
        assert_eq!(m.simplified(220), m);
    }
}

/// One part's build: its collision shape and where it sits in the bind pose, its share of
/// the body's mass, the anchor of its joint to its parent (bind world frame; unused on the
/// pelvis), the palette colour the player paints a shape with, and the mesh the player draws
/// instead when the part came from a model.
#[derive(Clone, Debug, PartialEq)]
pub struct PartSpec {
    pub geometry: Geometry,
    pub centre: Vec3,
    pub mass_fraction: f32,
    pub joint: Vec3,
    pub colour: u8,
    pub mesh: Option<Mesh>,
    /// A scale on the torque of the joint this part hangs from (its muscle in `muscle`):
    /// 1 for the muscle table as it is; a stronger body's arms say more.
    pub strength: f32,
    /// Cut off (`Spec::cut`): the part is still in the skeleton, so every policy sees and
    /// drives the same fourteen, but it touches nothing, weighs next to nothing, has next to
    /// no muscle and is not drawn.
    pub cut: bool,
    /// Cut through where a blade passed (the sword's plane): each plane in the part's own frame
    /// (its axis Y, as its mesh), `[nx, ny, nz, d]`, keeping the side where `n·x <= d`. The part
    /// collides as the stretch of its axis every plane keeps (`span`), its mesh is drawn cut
    /// there and capped (the page cuts its own copy), and its mass and muscle are its share of
    /// the length it keeps.
    /// The game's alone: a body file never says it.
    pub trim: Vec<[f32; 4]>,
}

/// The most a cut plane leans from square across a part's axis (radians, about 60 degrees): a
/// blade along a limb cuts it on this slant, as its capsule can only be shortened.
pub const TRIM_LEAN: f32 = 1.05;
/// The least either side of a cut keeps of a part's axis, metres.
pub const TRIM_MARGIN: f32 = 0.02;

impl PartSpec {
    /// The stretch of the part's own Y axis it fills whole, ends and all: a capsule's from cap
    /// to cap, a box's from face to face.
    pub fn full_span(&self) -> (f32, f32) {
        let h = match self.geometry {
            Geometry::Capsule {
                half_height,
                radius,
            } => half_height + radius,
            Geometry::Box(b) => b.y,
        };
        (-h, h)
    }

    /// The stretch of its axis it keeps, every `trim` plane's kept side.
    pub fn span(&self) -> (f32, f32) {
        let (mut lo, mut hi) = self.full_span();
        for t in &self.trim {
            let (ny, d) = (t[1], t[3]);
            if ny > 1e-4 {
                hi = hi.min(d / ny);
            } else if ny < -1e-4 {
                lo = lo.max(d / ny);
            }
        }
        (lo, hi.max(lo + 1e-3))
    }

    /// Whether the part is lost to a body as a limb is (a crawl's rules): cut off, or cut
    /// through anywhere.
    pub fn lost(&self) -> bool {
        self.cut || !self.trim.is_empty()
    }

    /// Its collision shape: its geometry, or what is left of it after `trim` (a capsule as
    /// round as it was, as long as the stretch kept, set along its axis where that is).
    pub fn shape(&self) -> Shape {
        let whole = |g: Geometry| match g {
            Geometry::Capsule {
                half_height,
                radius,
            } => Shape::new_capsule(half_height, radius).unwrap(),
            Geometry::Box(half) => Shape::new_box(half.into()).unwrap(),
        };
        if self.trim.is_empty() {
            return whole(self.geometry);
        }
        let (lo, hi) = self.span();
        let (len, mid) = (hi - lo, (hi + lo) * 0.5);
        let piece = match self.geometry {
            Geometry::Capsule { radius, .. } => {
                let r = radius.min(len * 0.5).max(0.005);
                Shape::new_capsule(((len - 2.0 * r) * 0.5).max(0.002), r).unwrap()
            }
            Geometry::Box(half) => {
                Shape::new_box(Vec3::new(half.x, (len * 0.5).max(0.005), half.z).into()).unwrap()
            }
        };
        Shape::new_compound(&[CompoundChild {
            shape: &piece,
            position: Vec3::new(0.0, mid, 0.0).into(),
            rotation: Quat::IDENTITY.into(),
            user_data: 0,
        }])
        .unwrap()
    }

    /// Cut through by the plane `[n, d]` (own frame) keeping the side where `n·x <= d`: the
    /// plane leant no more than `TRIM_LEAN` from square to the axis and moved so either side
    /// keeps `TRIM_MARGIN` of what it had; its mass and muscle by the share of length kept, its
    /// mesh as it was (whoever draws it cuts its own copy by `trim`). The plane used, or none for
    /// a part that cannot be cut so.
    pub fn trimmed(&mut self, plane: [f32; 4]) -> Option<[f32; 4]> {
        let plane = self.fit_plane(plane)?;
        self.trim_by(plane);
        Some(plane)
    }

    /// Cut through by `plane` as it is (`trimmed` without fitting it): its mass and muscle by
    /// the share of length kept. The two sides of one cut (`[n, d]` and `[-n, -d]`) share the
    /// part's mass and muscle between them.
    pub fn trim_by(&mut self, plane: [f32; 4]) {
        let (lo, hi) = self.span();
        self.trim.push(plane);
        let (nlo, nhi) = self.span();
        let share = ((nhi - nlo) / (hi - lo)).clamp(0.0, 1.0);
        self.mass_fraction *= share;
        self.strength *= share;
    }

    /// `plane` as `trimmed` would use it: leant at most `TRIM_LEAN` from square, crossing the
    /// axis inside what is kept now, `TRIM_MARGIN` from either end. None if what is kept now is
    /// too short to cut again.
    pub fn fit_plane(&self, plane: [f32; 4]) -> Option<[f32; 4]> {
        let (lo, hi) = self.span();
        if hi - lo < 3.0 * TRIM_MARGIN {
            return None;
        }
        let mut n = Vec3::new(plane[0], plane[1], plane[2]).normalize_or_zero();
        if n == Vec3::ZERO {
            return None;
        }
        // where the plane crosses the axis (the point nearest the axis's middle if it misses)
        let mid = Vec3::new(0.0, (lo + hi) * 0.5, 0.0);
        let on = mid + n * (plane[3] - n.dot(mid));
        let least = TRIM_LEAN.cos();
        if n.y.abs() < least {
            // (leant too far: tipped toward square, keeping its way round the axis)
            let side = Vec3::new(n.x, 0.0, n.z).normalize_or_zero();
            let up = if n.y < 0.0 { -1.0 } else { 1.0 };
            n = side * (1.0 - least * least).sqrt() + Vec3::Y * least * up;
        }
        // the plane through `on`, crossing the axis at y
        let y = (n.dot(on) / n.y).clamp(lo + TRIM_MARGIN, hi - TRIM_MARGIN);
        Some([n.x, n.y, n.z, n.y * y])
    }

    /// How thick the bone in its middle is drawn on a cut, metres: a third of its girth.
    pub fn bone_radius(&self) -> f32 {
        match self.geometry {
            Geometry::Capsule { radius, .. } => radius * 0.33,
            Geometry::Box(b) => b.x.min(b.z) * 0.33,
        }
    }
}

/// What is left of a cut part: this share of its mass and of its muscle (so its motor's
/// spring, sized for the whole limb, does not ring on the stub).
pub const CUT_SHARE: f32 = 0.01;

/// A body's build: `PART_COUNT` parts in role order (`PARTS`), the whole mass in kg, and
/// the pelvis origin's height over the soles. The file form is GMBD text:
///
/// ```text
/// gmbd 1 name NAME mass KG pelvis_height M
/// part ROLE capsule HALF_HEIGHT RADIUS | box HX HY HZ  centre X Y Z  joint X Y Z  mass FRACTION  colour C  [strength S]  vertices NV faces NF
/// v X Y Z R G B      (NV lines)
/// f A B C            (NF lines)
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    /// The file's path under the repo, or `capsule` for the built-in body.
    pub name: String,
    pub mass: f32,
    pub pelvis_height: f32,
    pub parts: Vec<PartSpec>,
    /// The ankle's dorsiflexion (toes up) and the hip's extension (the thigh back), radians:
    /// the humanoid's `ANKLE_UP` and `HIP_EXTENSION` unless the file says (`ankle_up`,
    /// `hip_back` in its header; D-183: the robots' machine joints bend further, so a robot
    /// stands and walks with its knees bent and its feet flat).
    pub ankle_up: f32,
    pub hip_back: f32,
}

/// The joint anchors of the capsule man, bind world frame, by part.
const CAPSULE_JOINTS: [[f32; 3]; PART_COUNT] = [
    [0.0, 0.0, 0.0],
    [0.0, 0.14, 0.0],
    [0.0, 0.37, 0.0],
    [0.0, 0.73, 0.0],
    [0.12, 0.60, 0.0],
    [0.39, 0.60, 0.0],
    [-0.12, 0.60, 0.0],
    [-0.39, 0.60, 0.0],
    [0.09, -0.11, 0.0],
    [0.09, -0.50, 0.0],
    [-0.09, -0.11, 0.0],
    [-0.09, -0.50, 0.0],
    [0.09, -0.86, 0.0],
    [-0.09, -0.86, 0.0],
];

impl Spec {
    /// The capsule man: `PARTS` as they are, dressed by the player's palette.
    pub fn capsule() -> Spec {
        use crate::replay::colour;
        Spec {
            name: "capsule".into(),
            mass: MASS,
            pelvis_height: PELVIS_HEIGHT,
            ankle_up: ANKLE_UP,
            hip_back: HIP_EXTENSION,
            parts: (0..PART_COUNT)
                .map(|i| PartSpec {
                    geometry: PARTS[i].geometry,
                    centre: PARTS[i].centre,
                    mass_fraction: PARTS[i].mass_fraction,
                    joint: Vec3::from_array(CAPSULE_JOINTS[i]),
                    colour: match i {
                        HEAD | FOREARM_L | FOREARM_R => colour::SKIN,
                        PELVIS | THIGH_L | THIGH_R | SHIN_L | SHIN_R => colour::TROUSERS,
                        FOOT_L | FOOT_R => colour::BOOTS,
                        _ => colour::JACKET,
                    },
                    mesh: None,
                    strength: 1.0,
                    cut: false,
                    trim: Vec::new(),
                })
                .collect(),
        }
    }

    /// A body by name: empty or `capsule` for the built-in one, else a GMBD path, absolute
    /// or under the repo.
    pub fn from_name(name: &str) -> Result<Arc<Spec>, Box<dyn std::error::Error>> {
        if name.is_empty() || name == "capsule" {
            return Ok(Arc::new(Spec::capsule()));
        }
        let path = std::path::Path::new(name);
        let full = if path.is_absolute() {
            path.to_path_buf()
        } else {
            crate::motion::repo_root().join(path)
        };
        Ok(Arc::new(Spec::load(&full)?))
    }

    /// Reads a GMBD file; the spec's name is the path under the repo (or the path given).
    pub fn load(path: &std::path::Path) -> Result<Spec, Box<dyn std::error::Error>> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("reading body {}: {e}", path.display()))?;
        let mut spec = match text.strip_prefix("gmbd-cut 1 ") {
            // Another body with parts cut off: `gmbd-cut 1 base FILE without PART PART ...`,
            // the base beside this file.
            Some(rest) => {
                let words: Vec<&str> = rest.split_whitespace().collect();
                let (Some(&"base"), Some(base), Some(&"without")) =
                    (words.first(), words.get(1), words.get(2))
                else {
                    return Err(format!(
                        "body {}: not `gmbd-cut 1 base FILE without PART ...`",
                        path.display()
                    )
                    .into());
                };
                let dir = path.parent().unwrap_or(std::path::Path::new("."));
                let mut spec = Spec::load(&dir.join(base))?;
                // (`trim PART NX NY NZ D` after the parts cut: that part cut through, keeping
                // the side where n·x <= d in its own frame, the sword's plane; `pelvis` among
                // the parts cut only beside a trunk part trimmed: a top half)
                let end = words
                    .iter()
                    .position(|w| *w == "trim")
                    .unwrap_or(words.len());
                let names = &words[3..end];
                let mut trims = Vec::new();
                let mut rest = &words[end..];
                while let [_, part, a, b, c, d, more @ ..] = rest {
                    let n = |w: &str| {
                        w.parse::<f32>()
                            .map_err(|_| format!("body {}: trim {part}: {w}", path.display()))
                    };
                    let i = PARTS
                        .iter()
                        .position(|p| p.name == *part)
                        .ok_or_else(|| format!("body {}: no part {part}", path.display()))?;
                    trims.push((i, [n(a)?, n(b)?, n(c)?, n(d)?]));
                    rest = more;
                }
                if !rest.is_empty() {
                    return Err(format!("body {}: `trim PART NX NY NZ D`", path.display()).into());
                }
                let top = trims
                    .iter()
                    .any(|t| matches!(t.0, PELVIS | ABDOMEN | CHEST));
                let others: Vec<&str> = names.iter().copied().filter(|n| *n != "pelvis").collect();
                spec.cut(&others)
                    .map_err(|e| format!("body {}: {e}", path.display()))?;
                if others.len() < names.len() {
                    if !top {
                        return Err(format!(
                            "body {}: the pelvis cut off with no trunk part trimmed",
                            path.display()
                        )
                        .into());
                    }
                    let p = &mut spec.parts[PELVIS];
                    p.cut = true;
                    p.mesh = None;
                    p.mass_fraction *= CUT_SHARE;
                    p.strength *= CUT_SHARE;
                }
                for (i, plane) in trims {
                    spec.parts[i].trim_by(plane);
                }
                spec
            }
            None => Spec::parse(&text).map_err(|e| format!("body {}: {e}", path.display()))?,
        };
        let root = crate::motion::repo_root();
        spec.name = match path.canonicalize().ok().and_then(|p| {
            p.strip_prefix(root.canonicalize().ok()?)
                .ok()
                .map(|r| r.to_string_lossy().into_owned())
        }) {
            Some(rel) => rel,
            None => path.to_string_lossy().into_owned(),
        };
        Ok(spec)
    }

    /// Cuts off the parts named (`PARTS` names): an amputee. A cut part keeps its place in
    /// the skeleton but loses its mesh, collides with nothing, and keeps `CUT_SHARE` of its
    /// mass and muscle; the body is that much lighter.
    pub fn cut(&mut self, names: &[&str]) -> Result<(), String> {
        for name in names {
            let i = PARTS
                .iter()
                .position(|p| p.name == *name)
                .ok_or_else(|| format!("no part {name}"))?;
            if i == PELVIS {
                return Err("the pelvis cannot be cut off".into());
            }
            let part = &mut self.parts[i];
            if !part.cut {
                part.cut = true;
                part.mesh = None;
                part.mass_fraction *= CUT_SHARE;
                part.strength *= CUT_SHARE;
            }
        }
        Ok(())
    }

    /// The body `s` times as tall, wide and deep (D-87, the horde's sizes): every shape,
    /// place, joint anchor, mesh and the pelvis's height scaled by `s`, its mass by `s³`. The
    /// muscles go with the mass (`motor`), so a smaller body is a little stronger for its
    /// size and a bigger one a little weaker. The name stays, so a recorder's mesh table
    /// keeps one copy of each part (whoever draws it scales that by `s`).
    pub fn scaled(&self, s: f32) -> Spec {
        let mut out = self.clone();
        out.mass = self.mass * s * s * s;
        out.pelvis_height = self.pelvis_height * s;
        for p in &mut out.parts {
            p.geometry = match p.geometry {
                Geometry::Capsule {
                    half_height,
                    radius,
                } => Geometry::Capsule {
                    half_height: half_height * s,
                    radius: radius * s,
                },
                Geometry::Box(half) => Geometry::Box(half * s),
            };
            p.centre *= s;
            p.joint *= s;
            for t in &mut p.trim {
                t[3] *= s;
            }
            if let Some(m) = p.mesh.as_mut() {
                for (v, _) in &mut m.vertices {
                    *v *= s;
                }
            }
        }
        out
    }

    /// The file's text.
    pub fn to_text(&self) -> String {
        let mut out = format!(
            "gmbd 1 name {} mass {} pelvis_height {}",
            self.name, self.mass, self.pelvis_height
        );
        if self.ankle_up != ANKLE_UP {
            out += &format!(" ankle_up {}", self.ankle_up);
        }
        if self.hip_back != HIP_EXTENSION {
            out += &format!(" hip_back {}", self.hip_back);
        }
        out += "\n";
        for (i, p) in self.parts.iter().enumerate() {
            let shape = match p.geometry {
                Geometry::Capsule {
                    half_height,
                    radius,
                } => format!("capsule {half_height} {radius}"),
                Geometry::Box(h) => format!("box {} {} {}", h.x, h.y, h.z),
            };
            let (nv, nf) = p
                .mesh
                .as_ref()
                .map_or((0, 0), |m| (m.vertices.len(), m.faces.len()));
            let strength = if p.strength != 1.0 {
                format!(" strength {}", p.strength)
            } else {
                String::new()
            };
            let cut = if p.cut { " cut" } else { "" };
            out += &format!(
                "part {} {shape} centre {} {} {} joint {} {} {} mass {} colour {}{strength}{cut} vertices {nv} faces {nf}\n",
                PARTS[i].name,
                p.centre.x,
                p.centre.y,
                p.centre.z,
                p.joint.x,
                p.joint.y,
                p.joint.z,
                p.mass_fraction,
                p.colour
            );
            if let Some(m) = &p.mesh {
                for (v, c) in &m.vertices {
                    out += &format!("v {} {} {} {} {} {}\n", v.x, v.y, v.z, c[0], c[1], c[2]);
                }
                for f in &m.faces {
                    out += &format!("f {} {} {}\n", f[0], f[1], f[2]);
                }
            }
        }
        out
    }

    pub fn parse(text: &str) -> Result<Spec, String> {
        let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
        let head: Vec<&str> = lines.next().ok_or("empty")?.split_whitespace().collect();
        if head.len() < 8 || head[0] != "gmbd" || head[1] != "1" {
            return Err("not a gmbd 1 header".into());
        }
        let field = |key: &str, words: &[&str]| -> Result<String, String> {
            words
                .iter()
                .position(|w| *w == key)
                .and_then(|i| words.get(i + 1))
                .map(|s| s.to_string())
                .ok_or_else(|| format!("missing {key}"))
        };
        let num = |key: &str, words: &[&str]| -> Result<f32, String> {
            field(key, words)?
                .parse::<f32>()
                .map_err(|_| format!("bad {key}"))
        };
        let mut spec = Spec {
            name: field("name", &head)?,
            mass: num("mass", &head)?,
            pelvis_height: num("pelvis_height", &head)?,
            ankle_up: num("ankle_up", &head).unwrap_or(ANKLE_UP),
            hip_back: num("hip_back", &head).unwrap_or(HIP_EXTENSION),
            parts: Vec::with_capacity(PART_COUNT),
        };
        if !(0.1..=1.2).contains(&spec.ankle_up) || !(0.1..=1.0).contains(&spec.hip_back) {
            return Err("ankle_up or hip_back out of range".into());
        }
        for i in 0..PART_COUNT {
            let line: Vec<&str> = lines
                .next()
                .ok_or_else(|| format!("part {} missing", PARTS[i].name))?
                .split_whitespace()
                .collect();
            if line.first() != Some(&"part") || line.get(1) != Some(&PARTS[i].name) {
                return Err(format!(
                    "expected part {} in role order, got {:?}",
                    PARTS[i].name,
                    line.get(1)
                ));
            }
            let nums_after = |key: &str, n: usize| -> Result<Vec<f32>, String> {
                let at = line
                    .iter()
                    .position(|w| *w == key)
                    .ok_or_else(|| format!("part {}: missing {key}", PARTS[i].name))?;
                (1..=n)
                    .map(|k| {
                        line.get(at + k)
                            .and_then(|s| s.parse::<f32>().ok())
                            .ok_or_else(|| format!("part {}: bad {key}", PARTS[i].name))
                    })
                    .collect()
            };
            let geometry = match line.get(2) {
                Some(&"capsule") => {
                    let c = nums_after("capsule", 2)?;
                    Geometry::Capsule {
                        half_height: c[0],
                        radius: c[1],
                    }
                }
                Some(&"box") => {
                    let b = nums_after("box", 3)?;
                    Geometry::Box(Vec3::new(b[0], b[1], b[2]))
                }
                _ => return Err(format!("part {}: no shape", PARTS[i].name)),
            };
            let vec = |key: &str| -> Result<Vec3, String> {
                let v = nums_after(key, 3)?;
                Ok(Vec3::new(v[0], v[1], v[2]))
            };
            let nv = nums_after("vertices", 1)?[0] as usize;
            let nf = nums_after("faces", 1)?[0] as usize;
            let mesh = if nf > 0 {
                let mut m = Mesh {
                    vertices: Vec::with_capacity(nv),
                    faces: Vec::with_capacity(nf),
                };
                for _ in 0..nv {
                    let w: Vec<&str> = lines
                        .next()
                        .ok_or("vertex missing")?
                        .split_whitespace()
                        .collect();
                    if w.len() < 7 || w[0] != "v" {
                        return Err("bad vertex line".into());
                    }
                    let p = |k: usize| w[k].parse::<f32>().map_err(|_| "bad vertex".to_string());
                    let c = |k: usize| w[k].parse::<u8>().map_err(|_| "bad colour".to_string());
                    m.vertices
                        .push((Vec3::new(p(1)?, p(2)?, p(3)?), [c(4)?, c(5)?, c(6)?]));
                }
                for _ in 0..nf {
                    let w: Vec<&str> = lines
                        .next()
                        .ok_or("face missing")?
                        .split_whitespace()
                        .collect();
                    if w.len() < 4 || w[0] != "f" {
                        return Err("bad face line".into());
                    }
                    let ix = |k: usize| -> Result<u32, String> {
                        let v: u32 = w[k].parse().map_err(|_| "bad face")?;
                        if v as usize >= nv {
                            return Err("face past the vertices".into());
                        }
                        Ok(v)
                    };
                    m.faces.push([ix(1)?, ix(2)?, ix(3)?]);
                }
                Some(m)
            } else {
                None
            };
            spec.parts.push(PartSpec {
                geometry,
                centre: vec("centre")?,
                mass_fraction: nums_after("mass", 1)?[0],
                joint: vec("joint")?,
                colour: nums_after("colour", 1)?[0] as u8,
                mesh,
                strength: if line.contains(&"strength") {
                    let s = nums_after("strength", 1)?[0];
                    if !(s > 0.0) {
                        return Err(format!("part {}: strength must be positive", PARTS[i].name));
                    }
                    s
                } else {
                    1.0
                },
                cut: line.contains(&"cut"),
                trim: Vec::new(),
            });
        }
        if !(spec.mass > 0.0 && spec.pelvis_height > 0.0) {
            return Err("mass and pelvis_height must be positive".into());
        }
        Ok(spec)
    }

    /// How far below the pelvis origin the soles reach, from the feet's shapes: a check on
    /// `pelvis_height`.
    pub fn sole_depth(&self) -> f32 {
        [FOOT_L, FOOT_R]
            .iter()
            .map(|&i| match self.parts[i].geometry {
                Geometry::Box(h) => -(self.parts[i].centre.y - h.y),
                Geometry::Capsule {
                    half_height,
                    radius,
                } => -(self.parts[i].centre.y - half_height - radius),
            })
            .fold(0.0, f32::max)
    }

    /// Head top over the soles, metres, from the head's shape.
    pub fn height(&self) -> f32 {
        let top = match self.parts[HEAD].geometry {
            Geometry::Capsule {
                half_height,
                radius,
            } => self.parts[HEAD].centre.y + half_height + radius,
            Geometry::Box(h) => self.parts[HEAD].centre.y + h.y,
        };
        top + self.pelvis_height
    }
}

/// The body every scene builds unless told otherwise: `LAB_BODY` (a GMBD path), else the
/// capsule man.
pub fn default_spec() -> Arc<Spec> {
    static SPEC: std::sync::OnceLock<Arc<Spec>> = std::sync::OnceLock::new();
    SPEC.get_or_init(|| {
        let name = std::env::var("LAB_BODY").unwrap_or_default();
        Spec::from_name(name.trim()).unwrap_or_else(|e| panic!("LAB_BODY: {e}"))
    })
    .clone()
}

/// What a tick reads of a body before it decides anything.
pub struct State {
    pub pos: Vec<Vec3>,
    pub rot: Vec<Quat>,
    pub vel: Vec<Vec3>,
    /// Angular velocity, world frame, radians a second.
    pub ang: Vec<Vec3>,
    pub mass: Vec<f32>,
}

impl State {
    /// The body as it is, every part where its body is; but a body cut through above its hips
    /// (its pelvis cut away, a sensor, with its abdomen or its chest kept: a top half) read by
    /// the lowest part of its trunk it kept, as `by_trunk` has it, so a skill steering by the
    /// pelvis steers by that.
    pub fn read(world: &PhysicsWorld, body: &Body) -> Self {
        let mut s = Self::read_hips(world, body);
        s.by_trunk(&body.spec);
        s
    }

    /// A top half (see `read`) read as if the lowest part of its trunk it kept were its pelvis:
    /// that part's turn and motion, its place carried down to where the pelvis sits under it in
    /// the bind pose, and a cut abdomen between likewise. A trained skill reads the pelvis for
    /// which way it faces and how it moves; a pelvis that is a weightless sensor swinging on the
    /// waist tells it nothing. Nothing is moved: only what is read. Any other body as it is.
    pub fn by_trunk(&mut self, spec: &Spec) {
        if self.pos.len() < PART_COUNT || !spec.parts[PELVIS].cut {
            return;
        }
        let Some(k) = [ABDOMEN, CHEST].into_iter().find(|&i| !spec.parts[i].cut) else {
            return;
        };
        let (rot, pos, vel, ang) = (self.rot[k], self.pos[k], self.vel[k], self.ang[k]);
        for i in [PELVIS, ABDOMEN] {
            if i == k || !spec.parts[i].cut {
                continue;
            }
            self.rot[i] = rot;
            self.pos[i] = pos - rot * (spec.parts[k].centre - spec.parts[i].centre);
            self.vel[i] = vel;
            self.ang[i] = ang;
        }
    }

    /// The body as it is, every part where its body is, a top half's sensor pelvis too.
    pub fn read_hips(world: &PhysicsWorld, body: &Body) -> Self {
        let n = body.parts.len();
        let mut s = State {
            pos: Vec::with_capacity(n),
            rot: Vec::with_capacity(n),
            vel: Vec::with_capacity(n),
            ang: Vec::with_capacity(n),
            mass: Vec::with_capacity(n),
        };
        for &id in &body.parts {
            let b = world.body(id).expect("a ragdoll part");
            s.pos.push(b.position().into());
            s.rot.push(b.rotation().into());
            s.vel.push(b.linear_velocity().into());
            s.ang.push(b.angular_velocity().into());
            s.mass.push(b.mass().unwrap_or(0.0));
        }
        s
    }

    pub fn centre_of_mass(&self) -> Vec3 {
        let total: f32 = self.mass.iter().sum();
        self.pos
            .iter()
            .zip(&self.mass)
            .map(|(p, m)| *p * *m)
            .sum::<Vec3>()
            / total
    }

    pub fn com_velocity(&self) -> Vec3 {
        let total: f32 = self.mass.iter().sum();
        self.vel
            .iter()
            .zip(&self.mass)
            .map(|(v, m)| *v * *m)
            .sum::<Vec3>()
            / total
    }

    /// How upright the chest is: 1 standing, 0 lying.
    pub fn upright(&self) -> f32 {
        (self.rot[CHEST] * Vec3::Y).y
    }

    /// Which way the body lies: how far up each axis of the chest, then of the pelvis,
    /// points (sideways, up, forward).
    pub fn lie(&self) -> [f32; 6] {
        let up = |p: usize, v: Vec3| (self.rot[p] * v).y;
        [
            up(CHEST, Vec3::X),
            up(CHEST, Vec3::Y),
            up(CHEST, Vec3::Z),
            up(PELVIS, Vec3::X),
            up(PELVIS, Vec3::Y),
            up(PELVIS, Vec3::Z),
        ]
    }

    /// How much the joints are moving: the mean over the thirteen joints of the angular
    /// speed of the child against its parent, radians a second. Zero is a statue.
    pub fn joint_speed(&self) -> f32 {
        let mut sum = 0.0;
        for i in 1..PART_COUNT {
            let p = PARTS[i].parent.expect("a part with a parent") as usize;
            sum += (self.ang[i] - self.ang[p]).length();
        }
        sum / (PART_COUNT - 1) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_capsule_man_round_trips_through_its_file_form() {
        let mut spec = Spec::capsule();
        spec.parts[HEAD].mesh = Some(Mesh {
            vertices: vec![
                (Vec3::new(0.0, 0.1, 0.0), [200, 150, 100]),
                (Vec3::new(0.1, 0.0, 0.0), [200, 150, 100]),
                (Vec3::new(0.0, 0.0, 0.1), [200, 150, 100]),
            ],
            faces: vec![[0, 1, 2]],
        });
        let text = spec.to_text();
        let back = Spec::parse(&text).expect("a parse");
        assert_eq!(back, spec);
        // Cut parts round trip too, lighter and weaker; the pelvis and unknown parts refuse.
        let mut cut = spec.clone();
        cut.cut(&["forearm_r", "head"]).unwrap();
        assert!(cut.parts[HEAD].cut && cut.parts[HEAD].mesh.is_none());
        assert!((cut.parts[FOREARM_R].strength - CUT_SHARE).abs() < 1e-6);
        assert_eq!(Spec::parse(&cut.to_text()).expect("a parse"), cut);
        assert!(cut.cut(&["pelvis"]).is_err() && cut.cut(&["tail"]).is_err());
        assert!(
            (spec.sole_depth() - PELVIS_HEIGHT).abs() < 1e-6,
            "{}",
            spec.sole_depth()
        );
        assert!((spec.height() - 1.92).abs() < 0.01, "{}", spec.height());
        assert!(Spec::parse("gmbd 2 name x mass 1 pelvis_height 1").is_err());
        assert!(Spec::parse(&text.replace("part abdomen", "part chest")).is_err());
    }

    /// D-87: a body scaled is as much taller, its soles as far under its pelvis, its mass by
    /// the cube; its name, colours and strengths as they were.
    #[test]
    fn a_body_scales_by_its_size() {
        let spec = Spec::capsule();
        let big = spec.scaled(1.05);
        assert!((big.height() - 1.05 * spec.height()).abs() < 1e-4);
        assert!((big.sole_depth() - 1.05 * spec.sole_depth()).abs() < 1e-4);
        assert!((big.mass - spec.mass * 1.05f32.powi(3)).abs() < 1e-3);
        assert_eq!(big.name, spec.name);
        for (a, b) in spec.parts.iter().zip(&big.parts) {
            assert_eq!((a.colour, a.strength, a.cut), (b.colour, b.strength, b.cut));
            assert!((b.joint - a.joint * 1.05).length() < 1e-5);
        }
        assert_eq!(spec.scaled(1.0), spec);
    }

    #[test]
    fn the_capsule_man_builds_as_before_from_its_spec() {
        let spec = Spec::capsule();
        for i in 0..PART_COUNT {
            assert_eq!(spec.parts[i].centre, PARTS[i].centre);
            assert_eq!(spec.parts[i].geometry, PARTS[i].geometry);
        }
        // The anchors sit between the parts they join.
        for i in 1..PART_COUNT {
            let p = PARTS[i].parent.unwrap() as usize;
            let a = spec.parts[i].joint;
            let lo = spec.parts[i].centre.min(spec.parts[p].centre) - Vec3::splat(0.16);
            let hi = spec.parts[i].centre.max(spec.parts[p].centre) + Vec3::splat(0.16);
            assert!(
                a.cmpge(lo).all() && a.cmple(hi).all(),
                "{} at {a}",
                PARTS[i].name
            );
        }
    }
}
