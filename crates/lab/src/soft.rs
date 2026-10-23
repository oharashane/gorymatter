//! Scene 3: a node-and-beam cube, the shape of a BeamNG body, as a Jolt soft body. A lattice
//! of vertices joined by edges along the axes and both diagonals, with the surface as faces so
//! rigid bodies can land on it. Dropped on the edge of a slab, then hit by a rigid block.

use glam::Vec3;
use oxijolt::*;

use crate::report::{Stats, timed};
use crate::world::{DT, block, floor, new_world};

/// Vertices per side and the cube's size, metres.
pub const N: usize = 5;
const SIZE: f32 = 1.0;
const MASS: f32 = 100.0;

/// Beams in a cube: every lattice neighbour within one cell, each pair once.
pub fn beam_count() -> usize {
    beams().len()
}

fn beams() -> Vec<[u32; 2]> {
    let mut out = Vec::new();
    for x in 0..N {
        for y in 0..N {
            for z in 0..N {
                for dx in 0..=1usize {
                    for dy in -1i32..=1 {
                        for dz in -1i32..=1 {
                            if dx == 0 && dy <= 0 && (dy < 0 || dz <= 0) {
                                continue;
                            }
                            let (nx, ny, nz) = (x + dx, y as i32 + dy, z as i32 + dz);
                            if nx >= N || ny < 0 || ny >= N as i32 || nz < 0 || nz >= N as i32 {
                                continue;
                            }
                            out.push([index(x, y, z), index(nx, ny as usize, nz as usize)]);
                        }
                    }
                }
            }
        }
    }
    out
}

fn index(x: usize, y: usize, z: usize) -> u32 {
    (x * N * N + y * N + z) as u32
}

/// The lattice with every neighbour, face diagonal and body diagonal as an edge of
/// `compliance` m/N, and its surface faces.
pub fn cube(compliance: f32) -> Result<(SoftBodySharedSettings, Vec<[u32; 3]>), SoftBodyError> {
    let step = SIZE / (N - 1) as f32;
    let half = SIZE / 2.0;
    let per_vertex = MASS / (N * N * N) as f32;
    let mut vertices = Vec::new();
    for x in 0..N {
        for y in 0..N {
            for z in 0..N {
                let p = Vec3::new(
                    x as f32 * step - half,
                    y as f32 * step - half,
                    z as f32 * step - half,
                );
                vertices.push(SoftBodyVertex {
                    inverse_mass: 1.0 / per_vertex,
                    ..SoftBodyVertex::new(p.into())
                });
            }
        }
    }
    // Surface faces, counter-clockwise seen from outside.
    let mut faces: Vec<[u32; 3]> = Vec::new();
    let mut quad = |a: u32, b: u32, c: u32, d: u32| {
        faces.push([a, b, c]);
        faces.push([a, c, d]);
    };
    let last = N - 1;
    for i in 0..last {
        for j in 0..last {
            // -X and +X
            quad(
                index(0, i, j),
                index(0, i, j + 1),
                index(0, i + 1, j + 1),
                index(0, i + 1, j),
            );
            quad(
                index(last, i, j),
                index(last, i + 1, j),
                index(last, i + 1, j + 1),
                index(last, i, j + 1),
            );
            // -Y and +Y
            quad(
                index(i, 0, j),
                index(i + 1, 0, j),
                index(i + 1, 0, j + 1),
                index(i, 0, j + 1),
            );
            quad(
                index(i, last, j),
                index(i, last, j + 1),
                index(i + 1, last, j + 1),
                index(i + 1, last, j),
            );
            // -Z and +Z
            quad(
                index(i, j, 0),
                index(i, j + 1, 0),
                index(i + 1, j + 1, 0),
                index(i + 1, j, 0),
            );
            quad(
                index(i, j, last),
                index(i + 1, j, last),
                index(i + 1, j + 1, last),
                index(i, j + 1, last),
            );
        }
    }
    let mut builder = SoftBodySharedSettings::builder(vertices, faces.clone());
    let beams = beams();
    for pair in &beams {
        builder = builder.edge(SoftBodyEdge {
            vertices: *pair,
            compliance,
        });
    }
    println!(
        "cube: {} nodes, {} beams, compliance {compliance:e} m/N",
        N * N * N,
        beams.len()
    );
    Ok((builder.build()?, faces))
}

pub fn extent(world: &PhysicsWorld, id: BodyId) -> (f32, f32, Vec3) {
    let vertices = world.soft_body(id).expect("a soft body").vertices();
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    let mut centre = Vec3::ZERO;
    for v in &vertices {
        let p: Vec3 = v.position.into();
        lo = lo.min(p);
        hi = hi.max(p);
        centre += p;
    }
    (lo.y, hi.y, centre / vertices.len() as f32)
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    for compliance in [1.0e-4f32, 1.0e-5, 1.0e-6] {
        let mut world = new_world(1)?;
        floor(&mut world)?;
        // A slab whose edge the cube lands on.
        block(&mut world, Vec3::new(1.0, 0.15, 1.0), 1.2, 0.0)?;
        let (shared, _) = cube(compliance)?;
        let id = world.create_soft_body(
            &shared,
            &SoftBodySettings::default()
                .position(RVec3::new(0.0, 2.5, 0.0))
                .num_iterations(8)
                .friction(0.6),
        )?;
        let mut samples = Vec::new();
        let mut min_bottom = f32::MAX;
        let mut min_height = f32::MAX;
        for tick in 0..240 {
            let (_, ms) = timed(|| world.step(DT).expect("a step"));
            samples.push(ms);
            let (bottom, top, _) = extent(&world, id);
            min_bottom = min_bottom.min(bottom);
            min_height = min_height.min(top - bottom);
            if tick % 60 == 59 {
                println!(
                    "  t {:.1}: bottom {bottom:.3} m, height {:.3} m",
                    (tick + 1) as f32 * DT,
                    top - bottom
                );
            }
        }
        let (bottom, top, centre) = extent(&world, id);
        println!(
            "  landed: bottom {bottom:.3} m (lowest {min_bottom:.3}), height {:.3} (squashed to {min_height:.3}), centre {:.2?}",
            top - bottom,
            centre
        );
        // A 40 kg rigid block dropped onto it, gently and then from 2 m: does the cube carry
        // it, or does it pass between the nodes?
        let shape = Shape::new_box(oxijolt::Vec3::new(0.3, 0.3, 0.3))?;
        for drop in [0.2f32, 2.0] {
            let brick = world.create_body(
                &shape,
                &BodySettings::new_dynamic()
                    .position(RVec3::new(centre.x, top + 0.3 + drop, centre.z))
                    .mass(40.0)
                    .motion_quality(MotionQuality::LinearCast),
            )?;
            let mut brick_min = f32::MAX;
            let mut height_under_brick = f32::MAX;
            for _ in 0..180 {
                let (_, ms) = timed(|| world.step(DT).expect("a step"));
                samples.push(ms);
                let y = world.body(brick)?.position().y;
                brick_min = brick_min.min(y);
                let (b, t, _) = extent(&world, id);
                height_under_brick = height_under_brick.min(t - b);
            }
            let (b, t, _) = extent(&world, id);
            let rest = world.body(brick)?.position().y;
            println!(
                "  brick from {drop} m: rests at {rest:.3} m (lowest {brick_min:.3}) => {}; cube height now {:.3} (min {height_under_brick:.3})",
                if rest > t - 0.05 {
                    "CARRIED on top"
                } else if rest < 0.35 {
                    "FELL THROUGH to the floor"
                } else {
                    "inside the cube"
                },
                t - b
            );
            world.remove_body(brick)?;
        }
        println!("  step: {}", Stats::of(&samples).line());
    }

    // Many cubes at once: the cost of a soft body per step.
    for count in [10usize, 40] {
        let mut world = new_world(4)?;
        floor(&mut world)?;
        let (shared, _) = cube(1.0e-5)?;
        let mut ids = Vec::new();
        for i in 0..count {
            let x = (i % 8) as f32 * 1.6 - 5.6;
            let z = (i / 8) as f32 * 1.6;
            ids.push(
                world.create_soft_body(
                    &shared,
                    &SoftBodySettings::default()
                        .position(RVec3::new(x, 1.5 + (i % 3) as f32 * 0.4, z))
                        .num_iterations(8),
                )?,
            );
        }
        let mut samples = Vec::new();
        for _ in 0..240 {
            let (report, ms) = timed(|| world.step(DT).expect("a step"));
            assert!(report.is_complete());
            samples.push(ms);
        }
        println!("{count} cubes, 4 workers: {}", Stats::of(&samples).line());
    }
    Ok(())
}
