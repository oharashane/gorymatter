//! A 14-part humanoid ragdoll: the 12 capsules of oxijolt's test humanoid (pelvis, abdomen,
//! chest, head, two-part arms and legs) plus two box feet on swing-twist ankles. Every joint
//! carries a position motor with a torque limit, so the body is driven the way a muscle drives
//! it: a spring toward a target angle that can only pull so hard.
//!
//! Bind pose: standing along +Y, facing +Z, arms out in a T, pelvis at the origin, soles 0.92 m
//! below it.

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

fn motor(part: usize, scale: f32) -> MotorSettings {
    let muscle = muscle(part);
    let k = stiffness_scale();
    MotorSettings::default()
        .spring(SpringSettings::StiffnessAndDamping {
            stiffness: muscle.stiffness * k,
            damping: muscle.damping * k.sqrt(),
        })
        .torque_limits(-muscle.torque * scale, muscle.torque * scale)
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
    joint_with(part, strength, ANKLE_CONE)
}

/// `joint` with the ankle cone given, for the climb's measurements.
pub fn joint_with(part: usize, strength: f32, ankle_cone: f32) -> Option<RagdollJoint> {
    let cone = |p: [f32; 3], twist_axis, plane_axis, half: f32, twist: f32| {
        RagdollJoint::SwingTwist(
            SwingTwistConstraintSettings::new(at(p), twist_axis, plane_axis)
                .half_cone_angles(half, half)
                .twist_limits(-twist, twist)
                .max_friction_torque(JOINT_FRICTION)
                .swing_motor(motor(part, strength))
                .twist_motor(motor(part, strength)),
        )
    };
    let hinge = |p: [f32; 3], axis, normal, min: f32, max: f32| {
        RagdollJoint::Hinge(
            HingeConstraintSettings::new(at(p), axis, normal)
                .limits(min, max)
                .max_friction_torque(JOINT_FRICTION)
                .motor(motor(part, strength)),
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
                .motor(axis, motor(part, strength));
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
            (-HIP_FLEXION, HIP_EXTENSION)
        } else {
            (-HIP_EXTENSION, HIP_FLEXION)
        };
        pyramid(
            [0.09 * side, -0.11, 0.0],
            neg(Y),
            plane,
            (-HIP_TWIST, HIP_TWIST),
            flexion,
            (-HIP_ADDUCTION, HIP_ABDUCTION),
        )
    };
    // The ankle: the shin is the twist axis (up), the plane axis X, so about it toes down
    // is the positive turn; roll is about the cross axis (Z).
    let ankle = |side: f32| {
        pyramid(
            [0.09 * side, -0.86, 0.0],
            Y,
            X,
            (-ANKLE_TWIST, ANKLE_TWIST),
            (-ANKLE_UP, ANKLE_DOWN),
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
            [0.12 * side, 0.60, 0.0],
            if side > 0.0 { X } else { neg(X) },
            Y,
            (-SHOULDER_TWIST, SHOULDER_TWIST),
            swing,
            (-SHOULDER_UP_DOWN, SHOULDER_UP_DOWN),
        )
    };
    Some(match part {
        ABDOMEN => cone([0.0, 0.14, 0.0], Y, X, 0.4, 0.26),
        CHEST => cone([0.0, 0.37, 0.0], Y, X, 0.3, 0.35),
        HEAD => cone([0.0, 0.73, 0.0], Y, X, 0.6, 0.8),
        UPPER_ARM_L => shoulder(1.0),
        UPPER_ARM_R => shoulder(-1.0),
        FOREARM_L => hinge([0.39, 0.60, 0.0], neg(Y), X, 0.0, 2.45),
        FOREARM_R => hinge([-0.39, 0.60, 0.0], Y, neg(X), 0.0, 2.45),
        SHIN_L => hinge([0.09, -0.50, 0.0], neg(X), neg(Y), -2.45, 0.0),
        SHIN_R => hinge([-0.09, -0.50, 0.0], neg(X), neg(Y), -2.45, 0.0),
        THIGH_L => hip(1.0),
        THIGH_R => hip(-1.0),
        FOOT_L => ankle(1.0),
        FOOT_R => ankle(-1.0),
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

pub fn shapes() -> Vec<Shape> {
    PARTS
        .iter()
        .map(|part| match part.geometry {
            Geometry::Capsule {
                half_height,
                radius,
            } => Shape::new_capsule(half_height, radius).unwrap(),
            Geometry::Box(half) => Shape::new_box(half.into()).unwrap(),
        })
        .collect()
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

/// Ragdoll settings with motors scaled by `strength`, feet and shins swept when `sweep_legs`.
pub fn settings(strength: f32, sweep_legs: bool) -> RagdollSettings {
    settings_with(strength, sweep_legs, ANKLE_CONE)
}

/// `settings` with the ankle cone given.
pub fn settings_with(strength: f32, sweep_legs: bool, ankle_cone: f32) -> RagdollSettings {
    let shapes = shapes();
    let parts: Vec<RagdollPart<'_>> = (0..PART_COUNT)
        .map(|i| {
            let part = &PARTS[i];
            let swept = sweep_legs && matches!(i, SHIN_L | SHIN_R | FOOT_L | FOOT_R);
            let body = BodySettings::new_dynamic()
                .position(part.centre.into())
                .rotation(bind_rotation(i).into())
                .mass(MASS * part.mass_fraction)
                .friction(0.9)
                .linear_damping(0.1)
                .angular_damping(0.2)
                .motion_quality(if swept {
                    MotionQuality::LinearCast
                } else {
                    MotionQuality::Discrete
                });
            RagdollPart {
                shape: &shapes[i],
                body,
                joint: joint_with(i, strength, ankle_cone),
            }
        })
        .collect();
    RagdollSettings::new(&skeleton(), &parts).unwrap()
}

/// The bind pose with the pelvis at `root`.
pub fn bind_pose(root: Vec3, yaw: f32) -> SkeletonPose {
    let turn = Quat::from_rotation_y(yaw);
    SkeletonPose {
        root_offset: root.into(),
        joints: (0..PART_COUNT)
            .map(|i| JointTransform {
                translation: (turn * PARTS[i].centre).into(),
                rotation: (turn * bind_rotation(i)).into(),
            })
            .collect(),
    }
}

/// A standing humanoid at `foot_point` (where the soles touch), facing +Z turned by `yaw`.
pub fn spawn(
    world: &mut PhysicsWorld,
    settings: &RagdollSettings,
    foot_point: Vec3,
    yaw: f32,
) -> Result<Body, RagdollError> {
    let root = foot_point + Vec3::new(0.0, PELVIS_HEIGHT + 0.005, 0.0);
    let id = world.create_ragdoll(settings, Some(&bind_pose(root, yaw)), Activation::Activate)?;
    let parts = world.ragdoll(id)?.body_ids().to_vec();
    Ok(Body { id, parts })
}

pub struct Body {
    pub id: RagdollId,
    pub parts: Vec<BodyId>,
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
    pub fn read(world: &PhysicsWorld, body: &Body) -> Self {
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
