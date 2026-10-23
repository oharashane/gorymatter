//! Scene 1: one humanoid stands on its motors, and is shoved harder and harder until it falls.
//! Nothing holds it up but joint torque, ground contact and the balance lean.

use glam::Vec3;

use crate::control::{self, Target};
use crate::humanoid::{self as h, State};
use crate::world::{DT, floor, new_world};

/// Shoves in N·s at the chest, each followed by three seconds to recover.
pub const SHOVES: [f32; 7] = [30.0, 60.0, 90.0, 120.0, 160.0, 200.0, 240.0];

/// The direction of the `n`th shove of the ladder: forward, backward, sideways, in turn.
pub fn shove_direction(n: usize) -> Vec3 {
    match n % 3 {
        0 => Vec3::Z,
        1 => Vec3::NEG_Z,
        _ => Vec3::X,
    }
}

/// Up and tall: what the ladder calls standing.
pub fn standing(state: &State) -> bool {
    state.upright() > 0.85 && state.pos[h::HEAD].y > 1.5
}

/// Stands with these gains and shoves until it falls; the largest shove survived, N·s.
pub fn survive(
    kp: f32,
    kd: f32,
    max_tilt: f32,
    hip_gain: f32,
    verbose: bool,
) -> Result<f32, Box<dyn std::error::Error>> {
    let mut world = new_world(1)?;
    floor(&mut world)?;
    let settings = h::settings(1.0, true);
    let body = h::spawn(&mut world, &settings, Vec3::ZERO, 0.0)?;

    // Settle for three seconds: standing still is the first test.
    let mut target = Target::standing(Vec3::ZERO);
    target.kp = kp;
    target.kd = kd;
    target.max_tilt = max_tilt;
    target.hip_gain = hip_gain;
    let mut head_min = f32::MAX;
    for _ in 0..180 {
        let state = control::tick(&mut world, &body, &target);
        target.support = control::feet_centre(&state, true, true);
        head_min = head_min.min(state.pos[h::HEAD].y);
        assert!(world.step(DT)?.is_complete());
    }
    let state = State::read(&world, &body);
    if verbose {
        println!(
            "settled: head {:.2} m (min {:.2}), upright {:.2}, com {:.3?}",
            state.pos[h::HEAD].y,
            head_min,
            state.upright(),
            state.centre_of_mass()
        );
    }
    if !(state.upright() > 0.85 && state.pos[h::HEAD].y > 1.5) {
        return Ok(-1.0);
    }

    let mut survived = 0.0;
    for (n, &impulse) in SHOVES.iter().enumerate() {
        let dir = shove_direction(n);
        world
            .body_mut(body.parts[h::CHEST])?
            .add_impulse((dir * impulse).into())?;
        let mut worst_upright = 1.0f32;
        let mut max_com_speed = 0.0f32;
        for _ in 0..180 {
            let state = control::tick(&mut world, &body, &target);
            target.support = control::feet_centre(&state, true, true);
            worst_upright = worst_upright.min(state.upright());
            max_com_speed = max_com_speed.max(state.com_velocity().length());
            assert!(world.step(DT)?.is_complete());
        }
        let state = State::read(&world, &body);
        let standing = state.upright() > 0.85 && state.pos[h::HEAD].y > 1.5;
        if verbose {
            println!(
                "shove {impulse:>5.0} N·s {:<8}: {} (head {:.2} m, upright {:.2}, worst {:.2}, com peak {:.2} m/s)",
                format!("{dir:?}").trim_start_matches("Vec3"),
                if standing { "STANDS" } else { "falls" },
                state.pos[h::HEAD].y,
                state.upright(),
                worst_upright,
                max_com_speed
            );
        }
        if !standing {
            break;
        }
        survived = impulse;
    }
    Ok(survived)
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut best = (-1.0f32, (0.0, 0.0, 0.0, 0.0));
    println!("gain sweep (largest shove survived, N·s; -1 = fell on its own):");
    for hip_gain in [0.0f32, 1.5, 3.0] {
        for max_tilt in [0.15f32, 0.35] {
            for kp in [3.0f32, 5.0, 8.0] {
                for kd in [0.6f32, 1.2, 2.0] {
                    let survived = survive(kp, kd, max_tilt, hip_gain, false)?;
                    println!(
                        "  kp {kp:<3} kd {kd:<3} tilt {max_tilt:<4} hip {hip_gain:<3}: {survived:>4.0}"
                    );
                    if survived > best.0 {
                        best = (survived, (kp, kd, max_tilt, hip_gain));
                    }
                }
            }
        }
    }
    let (kp, kd, max_tilt, hip_gain) = best.1;
    println!(
        "best: kp {kp} kd {kd} tilt {max_tilt} hip {hip_gain} survives {} N·s; in detail:",
        best.0
    );
    survive(kp, kd, max_tilt, hip_gain, true)?;
    Ok(())
}
