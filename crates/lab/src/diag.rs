//! Diagnosis: does a humanoid hold a pose at all, and which joints give? Drives the bind pose
//! two ways (Jolt's relative drive and this spike's world-frame drive) at two strengths and
//! prints the head height and the worst joint errors.

use glam::{Quat, Vec3};

use crate::control;
use crate::humanoid::{self as h, State};
use crate::world::{DT, floor, new_world};

fn angle(a: Quat, b: Quat) -> f32 {
    (a.inverse() * b).normalize().angle_between(Quat::IDENTITY)
}

fn report(label: &str, state: &State, desired: &[Quat]) {
    let mut errors: Vec<(f32, usize)> = (1..h::PART_COUNT)
        .map(|i| (angle(state.rot[i], desired[i]).to_degrees(), i))
        .collect();
    errors.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    let worst: Vec<String> = errors
        .iter()
        .take(4)
        .map(|(e, i)| format!("{} {e:.0}°", h::PARTS[*i].name))
        .collect();
    println!(
        "  {label}: head {:.2} m, pelvis {:.2} m, upright {:.2}, worst {}",
        state.pos[h::HEAD].y,
        state.pos[h::PELVIS].y,
        state.upright(),
        worst.join(", ")
    );
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    for (strength, world_frame, balance, kp, kd) in [
        (1.0, false, false, 0.0, 0.0),
        (1.0, true, false, 0.0, 0.0),
        (1.0, true, true, 1.0, 0.3),
        (1.0, true, true, 2.5, 0.6),
        (1.0, true, true, 5.0, 1.2),
        (1.0, true, true, 5.0, 0.3),
    ] {
        println!(
            "strength {strength}, {} drive, balance {balance} (kp {kp}, kd {kd}):",
            if world_frame {
                "world-frame"
            } else {
                "relative"
            }
        );
        let mut world = new_world(1)?;
        floor(&mut world)?;
        let settings = h::settings(strength, true);
        let body = h::spawn(&mut world, &settings, Vec3::ZERO, 0.0)?;
        let bind: Vec<Quat> = (0..h::PART_COUNT).map(h::bind_rotation).collect();
        for tick in 0..300 {
            let state = State::read(&world, &body);
            if world_frame {
                let desired = if balance {
                    let mut target =
                        control::Target::standing(control::feet_centre(&state, true, true));
                    target.kp = kp;
                    target.kd = kd;
                    control::desired(&state, &target)
                } else {
                    bind.clone()
                };
                control::drive(&mut world, &body, &state, &desired)?;
            } else {
                let pose = h::bind_pose(&body.spec, state.pos[0], 0.0);
                world
                    .ragdoll_mut(body.id)?
                    .drive_to_pose_using_motors(&pose)?;
            }
            assert!(world.step(DT)?.is_complete());
            if tick % 60 == 59 {
                let s = State::read(&world, &body);
                report(&format!("t {:.1}", (tick + 1) as f32 * DT), &s, &bind);
            }
        }
    }
    Ok(())
}
