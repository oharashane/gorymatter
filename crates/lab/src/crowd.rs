//! A crowd: many bodies in one world, each walking its own way on one of the learned
//! walkers trained on it alone, from a random phase of its clip, facing a random way. What
//! the walkers do among each other, which nothing trained them for.

use std::sync::Arc;

use glam::Vec3;
use oxijolt::*;

use crate::control::{self, Target};
use crate::env::Task;
use crate::humanoid::{self as h, Body, State};
use crate::learn::{self, ACT_LEN, Pilot};
use crate::motion::Tracker;
use crate::policy::{Mode, Policy};
use crate::replay::{Recorder, colour};
use crate::report::Rng;
use crate::world::{DT, floor, new_world};

/// A body and the walkers trained on it.
pub struct Cast {
    pub spec: Arc<h::Spec>,
    pub policies: Vec<Policy>,
}

pub struct Outcome {
    pub count: usize,
    /// On their feet at the end.
    pub up: usize,
    /// Mean speed along each walker's own way, m/s.
    pub speed: f32,
}

/// Ticks under the hand-written standing controller before the policies take over, as the
/// training environment does it.
const SETTLE_TICKS: usize = 30;
/// Metres between neighbours on the grid.
const SPACING: f32 = 2.2;

/// `count` walkers on a grid, the i-th from `cast[i % cast.len()]` on one of its policies
/// drawn at random, for `ticks`; recorded every `stride` ticks when a recorder is given.
pub fn scene(
    cast: &[Cast],
    count: usize,
    seed: u64,
    ticks: usize,
    mut record: Option<(&mut Recorder, usize)>,
) -> Result<Outcome, Box<dyn std::error::Error>> {
    if cast.is_empty() || cast.iter().any(|c| c.policies.is_empty()) {
        return Err("a crowd needs a body with at least one walker".into());
    }
    let mut world = new_world(4)?;
    let ground = vec![floor(&mut world)?];
    let mut rng = Rng::new(seed);
    let side = (count as f32).sqrt().ceil() as usize;
    let settings: Vec<RagdollSettings> = cast
        .iter()
        .map(|c| h::settings_for(&c.spec, 1.0, true))
        .collect();
    let mut bodies: Vec<Body> = Vec::with_capacity(count);
    let mut pilots: Vec<Pilot<'_>> = Vec::with_capacity(count);
    let mut wishes: Vec<Vec3> = Vec::with_capacity(count);
    let mut stands: Vec<Target> = Vec::with_capacity(count);
    for i in 0..count {
        let g = i % cast.len();
        let x = (i % side) as f32 * SPACING - (side - 1) as f32 * SPACING / 2.0;
        let z = (i / side) as f32 * SPACING - (side - 1) as f32 * SPACING / 2.0;
        let yaw = rng.range(0.0, std::f32::consts::TAU);
        let body = h::spawn_with(
            &mut world,
            cast[g].spec.clone(),
            &settings[g],
            Vec3::new(x, 0.0, z),
            yaw,
        )?;
        let n = cast[g].policies.len();
        let k = ((rng.unit() * n as f32) as usize).min(n - 1);
        let policy = &cast[g].policies[k];
        let clip = policy.clip_handle()?.unwrap_or_else(|| Task::Walk.clip());
        let mut pilot = Pilot::for_task(policy, 1.0, Task::Walk);
        pilot.tracker = Some(Tracker::new(clip, rng.unit()).with_share(policy.share));
        if let Some((rec, _)) = record.as_mut() {
            rec.humanoid(&body, colour::JACKET);
        }
        let mut stand = Target::standing(Vec3::new(x, 0.0, z));
        stand.kp = 3.0;
        stand.kd = 1.2;
        wishes.push(Vec3::new(yaw.sin(), 0.0, yaw.cos()));
        stands.push(stand);
        bodies.push(body);
        pilots.push(pilot);
    }
    for _ in 0..SETTLE_TICKS {
        for (body, target) in bodies.iter().zip(stands.iter_mut()) {
            let state = control::tick(&mut world, body, target);
            target.support = control::feet_centre(&state, true, true);
        }
        assert!(world.step(DT)?.is_complete());
    }
    let starts: Vec<Vec3> = bodies
        .iter()
        .map(|b| State::read(&world, b).pos[h::PELVIS])
        .collect();
    let mut held: Vec<Vec<f32>> = vec![vec![0.0; ACT_LEN]; count];
    for tick in 0..ticks {
        for i in 0..count {
            let state = State::read(&world, &bodies[i]);
            let repeat = pilots[i].policy.repeat.max(1) as usize;
            if tick.is_multiple_of(repeat) {
                let obs = learn::observe(&world, &bodies[i], &state, &ground, wishes[i]);
                held[i] = pilots[i].decide(&obs).to_vec();
            }
            learn::act(Mode::Track, &mut world, &bodies[i], &state, &held[i])?;
        }
        if let Some((rec, stride)) = record.as_mut() {
            if tick.is_multiple_of(*stride) {
                rec.capture(&world);
            }
        }
        assert!(world.step(DT)?.is_complete());
    }
    let mut up = 0;
    let mut along = 0.0f32;
    for (i, body) in bodies.iter().enumerate() {
        let state = State::read(&world, body);
        let spec = &body.spec;
        let head_up = spec.parts[h::HEAD].centre.y + spec.pelvis_height;
        if state.upright() > 0.85 && state.pos[h::HEAD].y > 0.8 * head_up {
            up += 1;
        }
        along += (state.pos[h::PELVIS] - starts[i]).dot(wishes[i]);
    }
    Ok(Outcome {
        count,
        up,
        speed: along / count as f32 / (ticks as f32 * DT),
    })
}
