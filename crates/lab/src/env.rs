//! The training environment: one learned body in a small headless world, stepped by a
//! trainer outside. `reset` gives the first observation; `step` takes the trainer's targets,
//! holds them for `repeat` ticks, and gives the next observation, the reward and whether the
//! episode is over. Deterministic by seed, like every world (rule 4).
//!
//! Tasks: *stand* is upright and tall through random shoves; *climb* is the lab's step
//! (`step::step_block`), 0.30 m ahead and 0.25 m high, and the reward is going up it and
//! standing there. The hand-written controllers are the baselines a policy has to beat
//! (`stand::survive`, `climb::attempt`).

use glam::Vec3;
use oxijolt::*;

use crate::control::{self, Target};
use crate::humanoid::{self as h, Body, State};
use crate::learn::{self, ACT_LEN, OBS_LEN};
use crate::step::{STEP_FRONT, STEP_HEIGHT, step_block};
use crate::world::{DT, env_world, floor};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Stand,
    Climb,
}

impl Task {
    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Task::Stand),
            1 => Some(Task::Climb),
            _ => None,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "stand" => Some(Task::Stand),
            "climb" => Some(Task::Climb),
            _ => None,
        }
    }
}

pub struct Step {
    pub obs: Vec<f32>,
    pub reward: f32,
    pub done: bool,
}

/// Ticks an episode runs at most: ten seconds.
pub const EPISODE_TICKS: u32 = 600;
/// Ticks under the hand-written standing controller before the policy takes over: the body
/// bounces after a spawn, and this is the body settling, not the task.
const SETTLE_TICKS: u32 = 30;
/// Standing: a shove every two seconds from the first, between these sizes, N·s.
const SHOVE_EVERY: u32 = 120;
const SHOVE_MIN: f32 = 20.0;
const SHOVE_MAX: f32 = 120.0;
/// A nudge at hand-over, so no two episodes start alike, N·s.
const NUDGE_MIN: f32 = 5.0;
const NUDGE_MAX: f32 = 20.0;
/// Over: the pelvis below this share of its standing height over the ground, or the chest
/// leaning past this.
const FALLEN_HEIGHT: f32 = 0.5;
const FALLEN_UP: f32 = 0.3;
/// What each tick of effort costs, on the sum of squared targets.
const EFFORT: f32 = 0.002;
/// The climb's one-off bonus for standing on the step.
const CLIMBED: f32 = 5.0;

pub struct Env {
    pub world: PhysicsWorld,
    pub body: Body,
    pub task: Task,
    pub repeat: u32,
    ground: Vec<BodyId>,
    tick: u32,
    rng: u64,
    climbed: bool,
}

impl Env {
    pub fn new(seed: u64, task: Task, repeat: u32) -> Self {
        let mut world = env_world().expect("a world");
        let mut ground = vec![floor(&mut world).expect("a floor")];
        if task == Task::Climb {
            ground.push(step_block(&mut world).expect("a step"));
        }
        let settings = h::settings(1.0, true);
        let body = h::spawn(&mut world, &settings, Vec3::ZERO, 0.0).expect("a body");
        let mut env = Self {
            world,
            body,
            task,
            repeat: repeat.max(1),
            ground,
            tick: 0,
            rng: seed ^ 0x9E37_79B9_7F4A_7C15,
            climbed: false,
        };
        // Settle under the standing controller, then a nudge the policy must absorb.
        let mut target = Target::standing(Vec3::ZERO);
        target.kp = 3.0;
        target.kd = 1.2;
        for _ in 0..SETTLE_TICKS {
            let state = control::tick(&mut env.world, &env.body, &target);
            target.support = control::feet_centre(&state, true, true);
            let _ = env.world.step(DT).expect("a step");
        }
        let a = env.next_f32() * std::f32::consts::TAU;
        let n = NUDGE_MIN + env.next_f32() * (NUDGE_MAX - NUDGE_MIN);
        env.shove(Vec3::new(a.cos(), 0.0, a.sin()) * n);
        env
    }

    pub fn reset(&mut self, seed: u64) -> Vec<f32> {
        *self = Self::new(seed, self.task, self.repeat);
        self.observe()
    }

    fn wish(&self) -> Vec3 {
        match self.task {
            Task::Stand => Vec3::ZERO,
            Task::Climb if self.climbed => Vec3::ZERO,
            Task::Climb => Vec3::Z,
        }
    }

    pub fn observe(&self) -> Vec<f32> {
        let state = State::read(&self.world, &self.body);
        learn::observe(&self.world, &self.body, &state, &self.ground, self.wish())
    }

    fn next_f32(&mut self) -> f32 {
        // xorshift64*: enough for a shove's direction.
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        ((x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32) / (1u64 << 24) as f32
    }

    /// An impulse at the chest, N·s.
    pub fn shove(&mut self, impulse: Vec3) {
        let chest = self.body.parts[h::CHEST];
        if let Ok(mut b) = self.world.body_mut(chest) {
            let _ = b.add_impulse(impulse.into());
        }
    }

    /// The pelvis's height over the ground under it as a share of standing, and how upright
    /// the chest is.
    fn posture(&self, state: &State) -> (f32, f32) {
        let p = state.pos[h::PELVIS];
        let ground = learn::ground_height(&self.world, p.x, p.z, p.y);
        let tall = ((p.y - ground) / h::PELVIS_HEIGHT).clamp(0.0, 1.2);
        (tall, state.upright())
    }

    /// One tick's reward for `state` after `action`.
    fn reward(&mut self, state: &State, action: &[f32]) -> f32 {
        let (tall, up) = self.posture(state);
        let effort: f32 = action.iter().map(|a| a * a).sum::<f32>() * EFFORT;
        let mut r = 0.6 * up.max(0.0) + 0.4 * tall.min(1.0) - effort;
        if self.task == Task::Climb {
            let pelvis = state.pos[h::PELVIS];
            let on_step =
                |foot: usize| state.pos[foot].z > STEP_FRONT && state.pos[foot].y > STEP_HEIGHT;
            if !self.climbed {
                // Forward, and up: the pelvis's progress toward the step's height.
                r += 0.5 * state.vel[h::PELVIS].z.clamp(-1.0, 1.0);
                r += 0.5 * ((pelvis.y - h::PELVIS_HEIGHT) / STEP_HEIGHT).clamp(0.0, 1.0);
                if on_step(h::FOOT_L) && on_step(h::FOOT_R) && up > 0.8 {
                    self.climbed = true;
                    r += CLIMBED;
                }
            } else {
                // Up there: stay, and stay still.
                r += 0.5 - 0.5 * state.vel[h::PELVIS].length().min(1.0);
            }
        }
        r
    }

    /// The trainer's targets in, `repeat` ticks, the next observation out. The reward is the
    /// mean over the ticks, so a different repeat keeps the same scale.
    pub fn step(&mut self, action: &[f32]) -> Step {
        self.step_with(action, None)
    }

    fn step_with(&mut self, action: &[f32], mut rec: Option<&mut crate::replay::Recorder>) -> Step {
        let mut reward = 0.0;
        let mut done = false;
        let mut ticks = 0;
        for _ in 0..self.repeat {
            let state = State::read(&self.world, &self.body);
            learn::act(&mut self.world, &self.body, &state, action).expect("a live body");
            if let Some(r) = rec.as_deref_mut() {
                r.capture(&self.world);
            }
            let _ = self.world.step(DT).expect("a step");
            self.tick += 1;
            ticks += 1;
            if self.task == Task::Stand && self.tick >= 60 && self.tick.is_multiple_of(SHOVE_EVERY)
            {
                let a = self.next_f32() * std::f32::consts::TAU;
                let n = SHOVE_MIN + self.next_f32() * (SHOVE_MAX - SHOVE_MIN);
                self.shove(Vec3::new(a.cos(), 0.0, a.sin()) * n);
            }
            let state = State::read(&self.world, &self.body);
            reward += self.reward(&state, action);
            let (tall, up) = self.posture(&state);
            let fallen = tall < FALLEN_HEIGHT || up < FALLEN_UP;
            if fallen || self.tick >= EPISODE_TICKS {
                done = true;
                break;
            }
        }
        Step {
            obs: self.observe(),
            reward: reward / ticks as f32,
            done,
        }
    }

    /// Whether the climb task has been done this episode.
    pub fn climbed(&self) -> bool {
        self.climbed
    }

    /// The static bodies: the floor first, then the step if there is one.
    pub fn ground(&self) -> &[BodyId] {
        &self.ground
    }

    /// `step`, capturing every physics tick into `rec`.
    pub fn step_recording(&mut self, action: &[f32], rec: &mut crate::replay::Recorder) -> Step {
        self.step_with(action, Some(rec))
    }

    pub const fn obs_len(&self) -> usize {
        OBS_LEN
    }

    pub const fn act_len(&self) -> usize {
        ACT_LEN
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_env_is_the_same_world_twice() {
        let mut a = Env::new(7, Task::Stand, 2);
        let mut b = Env::new(7, Task::Stand, 2);
        let obs = a.reset(7);
        assert_eq!(obs.len(), OBS_LEN);
        assert_eq!(obs, b.reset(7));
        let act: Vec<f32> = (0..ACT_LEN)
            .map(|i| ((i * 7) % 5) as f32 / 5.0 - 0.4)
            .collect();
        for _ in 0..60 {
            let sa = a.step(&act);
            let sb = b.step(&act);
            assert_eq!(sa.obs, sb.obs);
            assert_eq!(sa.reward, sb.reward);
            assert!(sa.obs.iter().all(|v| v.is_finite()));
        }
    }

    /// With the zero action (the bind pose for the trunk, mid-range hips and knees) the body
    /// is up for a while at least, and the feet report the floor.
    #[test]
    fn at_rest_the_body_stands_a_while() {
        let mut env = Env::new(3, Task::Stand, 2);
        let obs = env.observe();
        let feet = &obs[10 + 6 * learn::JOINTS..10 + 6 * learn::JOINTS + 4];
        assert!(feet[0] > 0.5 && feet[2] > 0.5, "soles touching {feet:?}");
        assert!(feet[1] < 0.02 && feet[3] < 0.02, "sole heights {feet:?}");
        let probes = &obs[OBS_LEN - 2 - 4..OBS_LEN - 2];
        assert!(
            probes.iter().all(|p| (p - h::PELVIS_HEIGHT).abs() < 0.05),
            "probes {probes:?}"
        );
        // The bind pose is not a balanced one, so the zero action falls eventually; a
        // standing-height crouch under it holds a second.
        let zero = vec![0.0; ACT_LEN];
        let mut sum = 0.0;
        for _ in 0..15 {
            let s = env.step(&zero);
            assert!(!s.done, "fell inside half a second");
            sum += s.reward;
        }
        assert!(sum > 10.0, "reward over half a second {sum}");
    }

    #[test]
    fn the_climb_sees_the_step() {
        let env = Env::new(1, Task::Climb, 2);
        let obs = env.observe();
        let probes = &obs[OBS_LEN - 2 - 4..OBS_LEN - 2];
        // 0.25 m ahead is the floor, from 0.5 m the step.
        assert!((probes[0] - h::PELVIS_HEIGHT).abs() < 0.05, "{probes:?}");
        assert!(
            (probes[1] - (h::PELVIS_HEIGHT - STEP_HEIGHT)).abs() < 0.05,
            "{probes:?}"
        );
        // The wish is forward in the heading frame, give or take the nudge's yaw.
        let wish = &obs[OBS_LEN - 2..];
        assert!(
            wish[0].abs() < 0.1 && (wish[1] - 1.0).abs() < 0.05,
            "{wish:?}"
        );
    }
}
