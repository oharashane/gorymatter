//! Scene 4: a hundred driven humanoids, shoved so that about half fall and pile, stepped
//! headless with the cost of the step and of the controller measured apart. Also the
//! determinism check: the same scene twice, on different thread counts, must agree bit for bit.

use glam::Vec3;
use oxijolt::*;

use crate::control::{self, Target};
use crate::humanoid::{self as h, Body};
use crate::replay::{Recorder, colour};
use crate::report::{Rng, Stats, pose_digest, timed};
use crate::world::{DT, floor, new_world};

pub struct Outcome {
    pub step: Stats,
    pub control: Stats,
    pub standing: usize,
    pub digest: u64,
    pub bodies: usize,
}

/// `count` humanoids on a grid, `strength` 1 driven or 0 passive, for `ticks`; recorded every
/// `stride` ticks when a recorder is given.
pub fn scene(
    count: usize,
    strength: f32,
    workers: u32,
    ticks: usize,
    seed: u64,
    mut record: Option<(&mut Recorder, usize)>,
) -> Outcome {
    let mut world = new_world(workers).expect("a world");
    floor(&mut world).expect("a floor");
    let settings = h::settings(strength, false);
    let side = (count as f32).sqrt().ceil() as usize;
    let mut rng = Rng::new(seed);
    let mut bodies: Vec<Body> = Vec::new();
    let mut targets: Vec<Target> = Vec::new();
    for i in 0..count {
        let x = (i % side) as f32 * 1.5 - side as f32 * 0.75;
        let z = (i / side) as f32 * 1.5 - side as f32 * 0.75;
        let yaw = rng.range(-0.3, 0.3);
        let body = h::spawn(&mut world, &settings, Vec3::new(x, 0.0, z), yaw).expect("a spawn");
        if let Some((rec, _)) = record.as_mut() {
            rec.humanoid(
                &body,
                colour::JACKETS + (i % colour::JACKET_VARIANTS as usize) as u8,
            );
        }
        targets.push(Target::standing(Vec3::new(x, 0.0, z)));
        bodies.push(body);
    }
    let all: Vec<BodyId> = bodies
        .iter()
        .flat_map(|b| b.parts.iter().copied())
        .collect();
    let driven = strength > 0.0;

    let mut step_ms = Vec::with_capacity(ticks);
    let mut control_ms = Vec::with_capacity(ticks);
    for tick in 0..ticks {
        if driven {
            let (_, ms) = timed(|| {
                for (body, target) in bodies.iter().zip(targets.iter_mut()) {
                    let state = control::tick(&mut world, body, target);
                    target.support = control::feet_centre(&state, true, true);
                }
            });
            control_ms.push(ms);
        }
        // At one second, shove everyone; sizes from 0 to 300 N·s, so about half go down.
        if tick == 60 {
            for body in &bodies {
                let angle = rng.range(0.0, std::f32::consts::TAU);
                let size = rng.range(0.0, 300.0);
                let impulse = Vec3::new(angle.cos(), 0.0, angle.sin()) * size;
                world
                    .body_mut(body.parts[h::CHEST])
                    .expect("a chest")
                    .add_impulse(impulse.into())
                    .expect("an impulse");
            }
        }
        if let Some((rec, stride)) = record.as_mut() {
            if tick % *stride == 0 {
                rec.capture(&world);
            }
        }
        let (report, ms) = timed(|| world.step(DT).expect("a step"));
        assert!(report.is_complete(), "the step dropped work at tick {tick}");
        step_ms.push(ms);
    }
    let standing = bodies
        .iter()
        .filter(|b| {
            let s = h::State::read(&world, b);
            s.upright() > 0.85 && s.pos[h::HEAD].y > 1.5
        })
        .count();
    Outcome {
        step: Stats::of(&step_ms),
        control: Stats::of(if driven { &control_ms } else { &[0.0] }),
        standing,
        digest: pose_digest(&world, &all),
        bodies: all.len(),
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4) as u32;
    println!("{cores} logical cores");
    for (count, strength) in [(100, 1.0), (100, 0.0), (50, 1.0), (200, 1.0)] {
        for workers in [1u32, 4, cores - 1] {
            let out = scene(count, strength, workers, 600, 7, None);
            println!(
                "{count:>3} {} ({} bodies), {workers:>2} workers: step {} | controller mean {:.3} ms | {} standing at the end",
                if strength > 0.0 { "driven " } else { "passive" },
                out.bodies,
                out.step.line(),
                out.control.mean_ms,
                out.standing
            );
        }
    }
    Ok(())
}

pub fn determinism() -> Result<(), Box<dyn std::error::Error>> {
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4) as u32;
    let a = scene(60, 1.0, 1, 600, 11, None);
    let b = scene(60, 1.0, 1, 600, 11, None);
    let c = scene(60, 1.0, cores - 1, 600, 11, None);
    let d = scene(60, 1.0, 1, 600, 12, None);
    println!("60 driven humanoids, 600 ticks:");
    println!(
        "  1 worker, twice:        {:016x} {:016x} {}",
        a.digest,
        b.digest,
        if a.digest == b.digest {
            "SAME"
        } else {
            "DIFFERENT"
        }
    );
    println!(
        "  1 vs {} workers:        {:016x} {:016x} {}",
        cores - 1,
        a.digest,
        c.digest,
        if a.digest == c.digest {
            "SAME"
        } else {
            "DIFFERENT"
        }
    );
    println!(
        "  another seed:           {:016x} {:016x} {}",
        a.digest,
        d.digest,
        if a.digest == d.digest {
            "same (suspicious)"
        } else {
            "different, as it should be"
        }
    );
    Ok(())
}
