//! What the owner sees: the joints' motion over the demo's shove ladder, by body region and
//! by second, and how far each joint goes against its own bounds, for the shipped standing
//! policy and for the hand-written stander on the same ladder. `lab wiggle [file.gmpl]`.
//!
//! The owner, 2026-10-24: "the wiggle i'd definitely not trained away ... i think the model
//! needs more human like joints like it shouldn't be able to bend joints backwards." The
//! unshoved stillness number (`learn::stillness`) was 0.31 rad/s; this looks at the rest of
//! the scene.

use glam::{Quat, Vec3};

use crate::control::{self, Target};
use crate::humanoid::{self as h, Body, JointKind, State};
use crate::learn::{self, Pilot};
use crate::policy::Policy;
use crate::stand;
use crate::world::{DT, env_world, floor};

const ARMS: [usize; 4] = [h::UPPER_ARM_L, h::FOREARM_L, h::UPPER_ARM_R, h::FOREARM_R];
const LEGS: [usize; 6] = [
    h::THIGH_L,
    h::SHIN_L,
    h::FOOT_L,
    h::THIGH_R,
    h::SHIN_R,
    h::FOOT_R,
];
const TRUNK: [usize; 3] = [h::ABDOMEN, h::CHEST, h::HEAD];

/// Per joint: the least and greatest of each scaled-axis component of the child's rotation
/// against its parent (bind pose zero), over a run.
#[derive(Clone, Copy)]
struct Extreme {
    min: Vec3,
    max: Vec3,
}

struct Tally {
    /// Joint speed by region, per second of the scene.
    arms: Vec<f32>,
    legs: Vec<f32>,
    trunk: Vec<f32>,
    counts: Vec<u32>,
    extremes: Vec<Extreme>,
}

impl Tally {
    fn new() -> Self {
        Self {
            arms: Vec::new(),
            legs: Vec::new(),
            trunk: Vec::new(),
            counts: Vec::new(),
            extremes: vec![
                Extreme {
                    min: Vec3::splat(f32::MAX),
                    max: Vec3::splat(f32::MIN),
                };
                h::PART_COUNT
            ],
        }
    }

    fn add(&mut self, state: &State, second: usize) {
        while self.arms.len() <= second {
            self.arms.push(0.0);
            self.legs.push(0.0);
            self.trunk.push(0.0);
            self.counts.push(0);
        }
        let speed = |parts: &[usize]| -> f32 {
            parts
                .iter()
                .map(|&i| {
                    let p = h::PARTS[i].parent.unwrap() as usize;
                    (state.ang[i] - state.ang[p]).length()
                })
                .sum::<f32>()
                / parts.len() as f32
        };
        self.arms[second] += speed(&ARMS);
        self.legs[second] += speed(&LEGS);
        self.trunk[second] += speed(&TRUNK);
        self.counts[second] += 1;
        for i in 1..h::PART_COUNT {
            let p = h::PARTS[i].parent.unwrap() as usize;
            let bind = h::bind_rotation(p).inverse() * h::bind_rotation(i);
            let rel: Quat = state.rot[p].inverse() * state.rot[i] * bind.inverse();
            let v = rel.to_scaled_axis();
            self.extremes[i].min = self.extremes[i].min.min(v);
            self.extremes[i].max = self.extremes[i].max.max(v);
        }
    }

    fn report(&self, name: &str) {
        println!("{name}: joint speed by second (rad/s), arms / legs / trunk:");
        let mut line = String::new();
        for s in 0..self.counts.len() {
            let n = self.counts[s].max(1) as f32;
            line.push_str(&format!(
                " {s:>2}s {:.1}/{:.1}/{:.1}",
                self.arms[s] / n,
                self.legs[s] / n,
                self.trunk[s] / n
            ));
            if s % 6 == 5 {
                println!(" {line}");
                line.clear();
            }
        }
        if !line.is_empty() {
            println!(" {line}");
        }
        println!("{name}: joint extremes (degrees) against the bounds; ! marks beyond them:");
        for i in 1..h::PART_COUNT {
            let e = self.extremes[i];
            let d = |r: f32| r.to_degrees();
            let bounds = match h::joint_kind(i).unwrap() {
                JointKind::Hinge { axis, min, max } => {
                    // Report the turn about the hinge's axis, in the parent's frame.
                    let p = h::PARTS[i].parent.unwrap() as usize;
                    let local = (h::bind_rotation(p).inverse() * axis).normalize();
                    let lo = e.min.dot(local).min(e.max.dot(local));
                    let hi = e.min.dot(local).max(e.max.dot(local));
                    let flag = |v: f32| {
                        if v < min - 0.02 || v > max + 0.02 {
                            "!"
                        } else {
                            " "
                        }
                    };
                    format!(
                        "hinge {:>6.1}{} .. {:>6.1}{}  (limits {:.0} .. {:.0})",
                        d(lo),
                        flag(lo),
                        d(hi),
                        flag(hi),
                        d(min),
                        d(max)
                    )
                }
                JointKind::Free { bounds } => {
                    let axis = |k: usize, lo: f32, hi: f32| {
                        let (bl, bh) = bounds[k];
                        let fl = if lo < bl - 0.02 { "!" } else { " " };
                        let fh = if hi > bh + 0.02 { "!" } else { " " };
                        format!(
                            "{:>6.1}{fl}..{:>5.1}{fh} [{:.0},{:.0}]",
                            d(lo),
                            d(hi),
                            d(bl),
                            d(bh)
                        )
                    };
                    format!(
                        "x {}  y {}  z {}",
                        axis(0, e.min.x, e.max.x),
                        axis(1, e.min.y, e.max.y),
                        axis(2, e.min.z, e.max.z)
                    )
                }
            };
            println!("  {:<12} {bounds}", h::PARTS[i].name);
        }
    }
}

/// The ladder under a policy, tallied.
fn policy_ladder(policy: &Policy) -> Result<Tally, Box<dyn std::error::Error>> {
    let mut world = env_world()?;
    let floor = floor(&mut world)?;
    let settings = h::settings(1.0, true);
    let body = h::spawn(&mut world, &settings, Vec3::ZERO, 0.0)?;
    let ground = [floor];
    let mut pilot = Pilot::new(policy, 1.0);
    let mut action = vec![0.0f32; learn::ACT_LEN];
    let mut tally = Tally::new();
    let mut tick = 0u32;
    let mut shove = 0usize;
    let mut next_shove = 180u32;
    while tick < 180 + 180 * stand::SHOVES.len() as u32 {
        if tick == next_shove && shove < stand::SHOVES.len() {
            let state = State::read(&world, &body);
            if !stand::standing(&state) {
                break;
            }
            world
                .body_mut(body.parts[h::CHEST])?
                .add_impulse((stand::shove_direction(shove) * stand::SHOVES[shove]).into())?;
            shove += 1;
            next_shove += 180;
        }
        let state = State::read(&world, &body);
        if tick % policy.repeat == 0 {
            action = pilot
                .decide(&learn::observe(&world, &body, &state, &ground, Vec3::ZERO))
                .to_vec();
        }
        learn::act(policy.mode, &mut world, &body, &state, &action)?;
        tally.add(&state, (tick as f32 * DT) as usize);
        let _ = world.step(DT)?;
        tick += 1;
    }
    Ok(tally)
}

/// The ladder under the hand-written stander, tallied.
fn hand_ladder() -> Result<Tally, Box<dyn std::error::Error>> {
    let mut world = env_world()?;
    floor(&mut world)?;
    let settings = h::settings(1.0, true);
    let body: Body = h::spawn(&mut world, &settings, Vec3::ZERO, 0.0)?;
    let mut target = Target::standing(Vec3::ZERO);
    target.kp = 3.0;
    target.kd = 1.2;
    let mut tally = Tally::new();
    let mut tick = 0u32;
    let mut shove = 0usize;
    let mut next_shove = 180u32;
    while tick < 180 + 180 * stand::SHOVES.len() as u32 {
        if tick == next_shove && shove < stand::SHOVES.len() {
            let state = State::read(&world, &body);
            if !stand::standing(&state) {
                break;
            }
            world
                .body_mut(body.parts[h::CHEST])?
                .add_impulse((stand::shove_direction(shove) * stand::SHOVES[shove]).into())?;
            shove += 1;
            next_shove += 180;
        }
        let state = control::tick(&mut world, &body, &target);
        target.support = control::feet_centre(&state, true, true);
        tally.add(&state, (tick as f32 * DT) as usize);
        let _ = world.step(DT)?;
        tick += 1;
    }
    Ok(tally)
}

pub fn run(policy_path: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    let path = policy_path
        .map(std::path::PathBuf::from)
        .unwrap_or_else(crate::demo::stand_policy_path);
    let policy = Policy::load(&path)?;
    policy_ladder(&policy)?.report("learned");
    println!();
    hand_ladder()?.report("by hand");
    Ok(())
}
