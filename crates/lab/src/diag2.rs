//! Diagnosis 2: does a motor hold an arm against gravity at all? A direct two-body constraint
//! and a two-part ragdoll, each with three motor settings.

use glam::Quat;
use oxijolt::*;

use crate::world::{DT, floor, new_world};

fn droop(world: &PhysicsWorld, arm: BodyId) -> f32 {
    let r: Quat = world.body(arm).unwrap().rotation().into();
    let bind = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
    (bind.inverse() * r)
        .angle_between(Quat::IDENTITY)
        .to_degrees()
}

fn motors() -> Vec<(&'static str, MotorSettings)> {
    vec![
        ("default 2 Hz, no limit", MotorSettings::default()),
        (
            "5 Hz, 60 N·m",
            MotorSettings::default()
                .spring(SpringSettings::FrequencyAndDamping {
                    frequency: 5.0,
                    damping: 1.0,
                })
                .torque_limits(-60.0, 60.0),
        ),
        (
            "stiffness 300 N·m/rad, damping 10",
            MotorSettings::default()
                .spring(SpringSettings::StiffnessAndDamping {
                    stiffness: 300.0,
                    damping: 10.0,
                })
                .torque_limits(-60.0, 60.0),
        ),
        (
            "20 Hz, 1000 N·m",
            MotorSettings::default()
                .spring(SpringSettings::FrequencyAndDamping {
                    frequency: 20.0,
                    damping: 1.0,
                })
                .torque_limits(-1000.0, 1000.0),
        ),
    ]
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let arm_shape = Shape::new_capsule(0.10, 0.045)?;
    let anchor_shape = Shape::new_box(oxijolt::Vec3::new(0.1, 0.1, 0.1))?;
    let bind = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
    for (name, motor) in motors() {
        // Direct constraint: anchor at the origin, arm along +X, shoulder at x = 0.12.
        let mut world = new_world(1)?;
        floor(&mut world)?;
        let anchor = world.create_body(
            &anchor_shape,
            &BodySettings::new_static().position(RVec3::new(0.0, 1.5, 0.0)),
        )?;
        let arm = world.create_body(
            &arm_shape,
            &BodySettings::new_dynamic()
                .position(RVec3::new(0.255, 1.5, 0.0))
                .rotation(bind.into())
                .mass(2.2),
        )?;
        let settings = SwingTwistConstraintSettings::new(
            RVec3::new(0.12, 1.5, 0.0),
            oxijolt::Vec3::new(1.0, 0.0, 0.0),
            oxijolt::Vec3::new(0.0, 1.0, 0.0),
        )
        .half_cone_angles(1.3, 1.3)
        .twist_limits(-0.5, 0.5)
        .max_friction_torque(1.0)
        .swing_motor(motor)
        .twist_motor(motor);
        let joint = world.create_constraint(anchor, arm, &settings)?;
        {
            let mut c = world.constraint_mut(joint)?;
            c.set_swing_motor_state(MotorState::Position);
            c.set_twist_motor_state(MotorState::Position);
            c.set_target_orientation_cs(Quat::IDENTITY.into())?;
        }
        let mut line = String::new();
        for tick in 0..120 {
            assert!(world.step(DT)?.is_complete());
            if tick % 30 == 29 {
                line.push_str(&format!(" {:.1}°", droop(&world, arm)));
            }
        }
        let lam = world.constraint(joint)?.total_lambda_motor();
        println!(
            "direct   [{name}]: droop at 0.5 s steps:{line}; motor lambda {:?}",
            lam
        );

        // Ragdoll: a kinematic root box and the arm as its child part.
        let mut world = new_world(1)?;
        floor(&mut world)?;
        let skeleton = Skeleton::new(&[
            SkeletonJoint {
                name: "root",
                parent: None,
            },
            SkeletonJoint {
                name: "arm",
                parent: Some(0),
            },
        ])?;
        let parts = [
            RagdollPart {
                shape: &anchor_shape,
                body: BodySettings::new_kinematic().position(RVec3::new(0.0, 1.5, 0.0)),
                joint: None,
            },
            RagdollPart {
                shape: &arm_shape,
                body: BodySettings::new_dynamic()
                    .position(RVec3::new(0.255, 1.5, 0.0))
                    .rotation(bind.into())
                    .mass(2.2),
                joint: Some(RagdollJoint::SwingTwist(settings.clone())),
            },
        ];
        let rs = RagdollSettings::new(&skeleton, &parts)?;
        let id = world.create_ragdoll(&rs, None, Activation::Activate)?;
        let arm = world.ragdoll(id)?.body_ids()[1];
        let pose = SkeletonPose {
            root_offset: RVec3::new(0.0, 1.5, 0.0),
            joints: vec![
                JointTransform {
                    translation: oxijolt::Vec3::ZERO,
                    rotation: Quat::IDENTITY.into(),
                },
                JointTransform {
                    translation: oxijolt::Vec3::new(0.255, 0.0, 0.0),
                    rotation: bind.into(),
                },
            ],
        };
        let mut line = String::new();
        for tick in 0..120 {
            world.ragdoll_mut(id)?.drive_to_pose_using_motors(&pose)?;
            assert!(world.step(DT)?.is_complete());
            if tick % 30 == 29 {
                line.push_str(&format!(" {:.1}°", droop(&world, arm)));
            }
        }
        println!(
            "ragdoll  [{name}]: droop at 0.5 s steps:{line}; motors on {:?}",
            world.ragdoll(id)?.joint_motors_on(1)
        );
    }
    Ok(())
}
