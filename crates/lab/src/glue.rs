//! Scene 5: a wall of concrete slabs held by welds that break under force, hit by a cannonball.
//! The building model the design wants: slabs that crack where they are hit, with physics
//! deciding what falls. The welds' force readouts come from the solver; nothing is scripted.

use oxijolt::*;

use crate::replay::{Kind, Recorder, colour};
use crate::report::{Stats, timed};
use crate::world::{DT, floor, new_world};

/// Slabs across and up; half extents, metres; concrete at 2300 kg/m³.
const ACROSS: usize = 6;
const UP: usize = 4;
const HALF: [f32; 3] = [0.5, 0.25, 0.1];
pub const SLAB_MASS: f32 = 2300.0 * 1.0 * 0.5 * 0.2;
/// A weld breaks over this force (N) or torque (N·m). The bottom welds carry four slabs,
/// 9 kN, at rest; a hit must clear that with room.
pub const BREAK_FORCE: f32 = 30_000.0;
pub const BREAK_TORQUE: f32 = 8_000.0;
/// The cannonball: a car's worth of momentum.
const BALL_MASS: f32 = 300.0;
const BALL_SPEED: f32 = 30.0;
const BALL_RADIUS: f32 = 0.3;

pub struct Outcome {
    pub slabs: usize,
    pub welds: usize,
    pub broken: usize,
    pub fallen: usize,
    pub rest_force: f32,
    pub peak: (f32, f32),
    pub step: Stats,
    pub readout_ms: f64,
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let out = scene(None, true)?;
    println!(
        "{} welds broke, {} slabs fell or tipped, peak weld load {:.0} N / {:.0} N·m; step {}; readout mean {:.3} ms",
        out.broken,
        out.fallen,
        out.peak.0,
        out.peak.1,
        out.step.line(),
        out.readout_ms
    );
    Ok(())
}

/// Builds the wall, settles it, fires the ball, breaks welds over their limits for five
/// seconds. Recorded from the settle onward when a recorder is given.
pub fn scene(
    mut rec: Option<&mut Recorder>,
    verbose: bool,
) -> Result<Outcome, Box<dyn std::error::Error>> {
    let mut world = new_world(1)?;
    let ground = floor(&mut world)?;
    let shape = Shape::new_box(Vec3::new(HALF[0], HALF[1], HALF[2]))?;
    let mut slabs = vec![vec![None; ACROSS]; UP];
    for row in 0..UP {
        for col in 0..ACROSS {
            let x = col as f32 * 2.0 * HALF[0] - (ACROSS as f32 - 1.0) * HALF[0];
            let y = HALF[1] + row as f32 * 2.0 * HALF[1];
            let id = world.create_body(
                &shape,
                &BodySettings::new_dynamic()
                    .position(RVec3::new(x, y, 0.0))
                    .mass(SLAB_MASS)
                    .friction(0.7),
            )?;
            if let Some(rec) = rec.as_deref_mut() {
                rec.rigid(id, Kind::Box, HALF, colour::CONCRETE);
            }
            slabs[row][col] = Some(id);
        }
    }
    let x_axis = Vec3::new(1.0, 0.0, 0.0);
    let y_axis = Vec3::new(0.0, 1.0, 0.0);
    let mut welds: Vec<(ConstraintId<FixedConstraint>, String)> = Vec::new();
    for row in 0..UP {
        for col in 0..ACROSS {
            let id = slabs[row][col].unwrap();
            let p: glam::Vec3 = world.body(id)?.position().into();
            // To the slab on the left.
            if col > 0 {
                let left = slabs[row][col - 1].unwrap();
                let at = RVec3::new(p.x - HALF[0], p.y, p.z);
                let weld = world.create_constraint(
                    left,
                    id,
                    &FixedConstraintSettings::new(at, x_axis, y_axis),
                )?;
                welds.push((weld, format!("r{row}c{col}-left")));
            }
            // To the slab below, or the ground.
            let at = RVec3::new(p.x, p.y - HALF[1], p.z);
            let under = if row > 0 {
                slabs[row - 1][col].unwrap()
            } else {
                ground
            };
            let weld = world.create_constraint(
                under,
                id,
                &FixedConstraintSettings::new(at, x_axis, y_axis),
            )?;
            welds.push((weld, format!("r{row}c{col}-down")));
        }
    }
    if verbose {
        println!(
            "wall: {} slabs of {SLAB_MASS:.0} kg, {} welds",
            ACROSS * UP,
            welds.len()
        );
    }

    // Settle for a second, reading the welds at rest, then fire the ball at the second row.
    let mut rest_force = 0.0f32;
    for _ in 0..60 {
        if let Some(rec) = rec.as_deref_mut() {
            rec.capture(&world);
        }
        assert!(world.step(DT)?.is_complete());
    }
    for (weld, _) in &welds {
        let p = world.constraint(*weld)?.total_lambda_position();
        rest_force = rest_force.max((p.x * p.x + p.y * p.y + p.z * p.z).sqrt() / DT);
    }
    if verbose {
        println!("at rest the most loaded weld carries {rest_force:.0} N");
    }
    let ball_shape = Shape::new_sphere(BALL_RADIUS)?;
    let ball = world.create_body(
        &ball_shape,
        &BodySettings::new_dynamic()
            .position(RVec3::new(0.3, 2.0 * HALF[1] * 1.5, -6.0))
            .linear_velocity(Vec3::new(0.0, 0.0, BALL_SPEED))
            .mass(BALL_MASS)
            .motion_quality(MotionQuality::LinearCast),
    )?;
    if let Some(rec) = rec.as_deref_mut() {
        rec.rigid(ball, Kind::Sphere, [BALL_RADIUS, 0.0, 0.0], colour::RUST);
    }

    let mut broken = Vec::new();
    let mut samples = Vec::new();
    let mut readout_ms = Vec::new();
    let mut peak = (0.0f32, 0.0f32);
    for tick in 0..300 {
        if let Some(rec) = rec.as_deref_mut() {
            rec.capture(&world);
        }
        let (report, ms) = timed(|| world.step(DT).expect("a step"));
        assert!(report.is_complete());
        samples.push(ms);
        let (newly, rms) = timed(|| {
            let mut newly = Vec::new();
            for (weld, name) in &welds {
                let bond = world.constraint(*weld).expect("a weld");
                if !bond.is_enabled() {
                    continue;
                }
                let p = bond.total_lambda_position();
                let r = bond.total_lambda_rotation();
                let force = (p.x * p.x + p.y * p.y + p.z * p.z).sqrt() / DT;
                let torque = (r.x * r.x + r.y * r.y + r.z * r.z).sqrt() / DT;
                peak = (peak.0.max(force), peak.1.max(torque));
                if force > BREAK_FORCE || torque > BREAK_TORQUE {
                    newly.push((*weld, name.clone(), force, torque));
                }
            }
            newly
        });
        readout_ms.push(rms);
        for (weld, name, force, torque) in newly {
            world.constraint_mut(weld)?.set_enabled(false);
            if verbose {
                println!("  tick {tick}: {name} broke at {force:.0} N, {torque:.0} N·m");
            }
            broken.push(name);
        }
    }
    let fallen = slabs
        .iter()
        .flatten()
        .flatten()
        .filter(|&&id| {
            let p = world.body(id).unwrap().position();
            let r: glam::Quat = world.body(id).unwrap().rotation().into();
            p.y < HALF[1] * 0.9 || (r * glam::Vec3::Y).y < 0.7
        })
        .count();
    Ok(Outcome {
        slabs: ACROSS * UP,
        welds: welds.len(),
        broken: broken.len(),
        fallen,
        rest_force,
        peak,
        step: Stats::of(&samples),
        readout_ms: Stats::of(&readout_ms).mean_ms,
    })
}
