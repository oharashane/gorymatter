//! The spider (D-29; the owner, 2026-11-01: "time to train the spider as well for
//! introduction back into the game"). D-19 designs it: a car-sized hunter that climbs anything,
//! hates light and strings webs. This is its body for Jolt and the environment that teaches
//! it to walk, from scratch, the way MuJoCo's Ant learns: no capture to follow, a command (a
//! direction and a speed) to keep to, upright, for little effort.
//!
//! The body takes gmgof's spider for its proportions (`defs/bodies/spider.json`: a foot's reach
//! of about 4.3 m across, a cephalothorax and an abdomen, eight legs held out sideways) and
//! builds it of Jolt bodies: the two body masses welded together, and each leg three capsules
//! (coxa, femur, tibia) on three motorised hinges: the hip turning about the vertical (the
//! leg swinging forward and back), the hip lifting the femur, the knee folding the tibia. A
//! policy sets every hinge's target angle each decision, as the humanoid's does.
//!
//! The legs, front to back on each side: their hips along the cephalothorax's sides, splayed
//! 55, 20, -15 and -45 degrees from straight out; the femur rising 35 degrees, the tibia
//! coming down 61 degrees to the ground, so the body stands 0.69 m up with its feet 1.85 m
//! out from the hips.

use glam::{Quat, Vec3};
use oxijolt::{
    BodyId, BodySettings, CollisionGroup, ConstraintId, FixedConstraintSettings,
    GroupFilterTableBuilder, HingeConstraint, HingeConstraintSettings, MotorSettings, MotorState,
    PhysicsWorld, RVec3, Shape, SpringSettings,
};

use crate::env::Step;
use crate::policy::Policy;
use crate::replay::{Kind, Recorder, colour};
use crate::world::{DT, block, env_world, floor};

pub const LEGS: usize = 8;
pub const JOINTS: usize = LEGS * 3;
pub const ACT_LEN: usize = JOINTS;
/// Height; gravity in the body's frame; velocity and spin in it; each joint's angle (as a
/// share of its limit) and speed; the command in the body's frame and its speed; each foot's
/// height; the last decision.
pub const OBS_LEN: usize = 1 + 3 + 3 + 3 + JOINTS + JOINTS + 3 + LEGS + JOINTS;

pub const CEPH_HALF: Vec3 = Vec3::new(0.33, 0.16, 0.38);
const CEPH_MASS: f32 = 40.0;
const ABD_HALF: Vec3 = Vec3::new(0.38, 0.28, 0.48);
const ABD_AT: Vec3 = Vec3::new(0.0, 0.08, -0.86);
const ABD_MASS: f32 = 40.0;
const HIP_X: f32 = 0.33;
const HIP_Z: [f32; 4] = [0.30, 0.12, -0.06, -0.24];
const SPLAY: [f32; 4] = [55.0, 20.0, -15.0, -45.0];
/// Each segment: length, radius, mass. (The body light and the legs heavy for a spider, 80
/// kg against 160: Jolt's solver goes soft carrying a heavy body on light links, and at 115
/// kg on 80 the legs bent at their hinges' held axes until the body sat at half its height.)
const COXA: (f32, f32, f32) = (0.25, 0.07, 6.0);
const FEMUR: (f32, f32, f32) = (1.1, 0.065, 9.0);
const TIBIA: (f32, f32, f32) = (1.45, 0.05, 5.0);
const FEMUR_UP: f32 = 35.0;
const TIBIA_DOWN: f32 = 61.0;
/// The body's height with its feet on the ground at rest.
pub const REST_HEIGHT: f32 = 0.69;
/// Each hinge turns this far either way from rest (degrees), with this much torque (N·m):
/// the hip's swing, the hip's lift, the knee.
const LIMITS: [f32; 3] = [40.0, 45.0, 50.0];
const TORQUES: [f32; 3] = [500.0, 1500.0, 1200.0];
/// The joints' position motors: springs this stiff (N·m/rad) and damped (N·m·s/rad), as the
/// humanoid's muscles are (a spring given in Hz is scaled by a leg's own light inertia, not
/// the body it carries: at 6 Hz the body sank to 0.18 m). The hip's lift carries about
/// 450 N·m standing: 9 kN·m/rad gives about 0.05 rad.
const STIFF: [f32; 3] = [3000.0, 9000.0, 6000.0];
const DAMP: [f32; 3] = [250.0, 700.0, 450.0];
/// The command's speed at 1, m/s.
pub const TOP_SPEED: f32 = 3.0;
/// An episode's length in decisions, and a command's hold in ticks (give or take).
const EPISODE: u32 = 600;
const HOLD: u32 = 180;
const HOLD_JITTER: u32 = 120;

struct Joint {
    id: ConstraintId<HingeConstraint>,
    parent: BodyId,
    child: BodyId,
    /// The hinge's axis in the parent's frame, and its limit (radians).
    axis: Vec3,
    limit: f32,
}

pub struct Spider {
    pub torso: BodyId,
    pub abdomen: BodyId,
    /// Per leg: coxa, femur, tibia.
    pub segments: Vec<BodyId>,
    joints: Vec<Joint>,
}

fn v3(v: Vec3) -> RVec3 {
    RVec3::new(v.x, v.y, v.z)
}

impl Spider {
    /// A spider standing at `at` (its feet on the ground there), facing `yaw` (0 is +z).
    pub fn spawn(
        world: &mut PhysicsWorld,
        at: Vec3,
        yaw: f32,
        group: u32,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let table = GroupFilterTableBuilder::new(1)?.build();
        let collision = CollisionGroup::new(&table, group, 0)?;
        let turn = Quat::from_rotation_y(yaw);
        let centre = at + Vec3::Y * REST_HEIGHT;
        let place = |local: Vec3| centre + turn * local;
        let body = |world: &mut PhysicsWorld,
                    shape: &Shape,
                    pos: Vec3,
                    rot: Quat,
                    mass: f32|
         -> Result<BodyId, Box<dyn std::error::Error>> {
            Ok(world.create_body(
                shape,
                &BodySettings::new_dynamic()
                    .position(v3(pos))
                    .rotation(rot.into())
                    .mass(mass)
                    .friction(1.0)
                    .allow_sleeping(false)
                    .collision_group(collision.clone()),
            )?)
        };
        let torso = body(
            world,
            &Shape::new_box(CEPH_HALF.into())?,
            centre,
            turn,
            CEPH_MASS,
        )?;
        let abdomen = body(
            world,
            &Shape::new_box(ABD_HALF.into())?,
            place(ABD_AT),
            turn,
            ABD_MASS,
        )?;
        let weld = place(Vec3::new(0.0, 0.04, -CEPH_HALF.z));
        world.create_constraint(
            torso,
            abdomen,
            &FixedConstraintSettings::new(
                v3(weld),
                (turn * Vec3::X).normalize().into(),
                (turn * Vec3::Y).normalize().into(),
            ),
        )?;
        let mut segments = Vec::with_capacity(JOINTS);
        let mut joints = Vec::with_capacity(JOINTS);
        for leg in 0..LEGS {
            let side = if leg < 4 { 1.0 } else { -1.0 };
            let k = leg % 4;
            let splay = SPLAY[k].to_radians();
            // the leg's way out, in the body's frame
            let out = Vec3::new(side * splay.cos(), 0.0, splay.sin());
            let across = Vec3::Y.cross(out).normalize();
            let hip = Vec3::new(side * HIP_X, 0.0, HIP_Z[k]);
            let up = FEMUR_UP.to_radians();
            let down = TIBIA_DOWN.to_radians();
            let dirs = [
                out,
                out * up.cos() + Vec3::Y * up.sin(),
                out * down.cos() - Vec3::Y * down.sin(),
            ];
            let segs = [COXA, FEMUR, TIBIA];
            let mut from = hip;
            let mut parent = torso;
            for (j, ((len, radius, mass), dir)) in segs.iter().zip(dirs).enumerate() {
                let mid = from + dir * (len / 2.0);
                let rot = turn * Quat::from_rotation_arc(Vec3::Y, dir);
                let seg = body(
                    world,
                    &Shape::new_capsule(len / 2.0, *radius)?,
                    place(mid),
                    rot,
                    *mass,
                )?;
                // the hip's swing about the vertical, then the lift and the knee about the
                // leg's across
                let axis_body = if j == 0 { Vec3::Y } else { across };
                // (normalised: turned by a random heading in f32 an axis came out a hair off
                // unit for some seeds, and Jolt refused the joint, ending a training run)
                let axis = (turn * axis_body).normalize();
                let normal = (turn * out).normalize();
                let normal = (normal - axis * normal.dot(axis)).normalize();
                let limit = LIMITS[j].to_radians();
                let id = world.create_constraint(
                    parent,
                    seg,
                    &HingeConstraintSettings::new(v3(place(from)), axis.into(), normal.into())
                        .limits(-limit, limit)
                        .motor(
                            MotorSettings::default()
                                .spring(SpringSettings::StiffnessAndDamping {
                                    stiffness: STIFF[j],
                                    damping: DAMP[j],
                                })
                                .torque_limits(-TORQUES[j], TORQUES[j]),
                        ),
                )?;
                if let Ok(mut c) = world.constraint_mut(id) {
                    c.set_motor_state(MotorState::Position);
                    let _ = c.set_target_angle(0.0);
                }
                // its axis in the parent's own frame, for the joint's speed later
                let parent_rot = world
                    .body(parent)
                    .map(|b| Quat::from(b.rotation()))
                    .unwrap_or(Quat::IDENTITY);
                joints.push(Joint {
                    id,
                    parent,
                    child: seg,
                    axis: parent_rot.inverse() * axis,
                    limit,
                });
                segments.push(seg);
                from += dir * *len;
                parent = seg;
            }
        }
        Ok(Self {
            torso,
            abdomen,
            segments,
            joints,
        })
    }

    /// Every joint's target, from a decision in [-1, 1] (a share of each joint's limit).
    pub fn set_targets(&self, world: &mut PhysicsWorld, act: &[f32]) {
        for (j, a) in self.joints.iter().zip(act) {
            let a = if a.is_finite() {
                a.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            if let Ok(mut c) = world.constraint_mut(j.id) {
                let _ = c.set_target_angle(a * j.limit);
            }
        }
    }

    /// Each joint's angle as a share of its limit, and its speed (rad/s).
    pub fn joints(&self, world: &PhysicsWorld) -> Vec<(f32, f32)> {
        self.joints
            .iter()
            .map(|j| {
                let angle = world.constraint(j.id).map_or(0.0, |c| c.current_angle());
                let spin = |b: BodyId| {
                    world.body(b).map_or((Vec3::ZERO, Quat::IDENTITY), |b| {
                        (Vec3::from(b.angular_velocity()), Quat::from(b.rotation()))
                    })
                };
                let (wp, rp) = spin(j.parent);
                let (wc, _) = spin(j.child);
                (angle / j.limit, (wc - wp).dot(rp * j.axis))
            })
            .collect()
    }

    /// Each foot's point (the tibia's far end), in the world.
    pub fn feet(&self, world: &PhysicsWorld) -> Vec<Vec3> {
        (0..LEGS)
            .map(|leg| {
                let tibia = self.segments[leg * 3 + 2];
                world.body(tibia).map_or(Vec3::NAN, |b| {
                    Vec3::from(b.position()) + Quat::from(b.rotation()) * Vec3::Y * (TIBIA.0 / 2.0)
                })
            })
            .collect()
    }

    /// The body's centre, rotation, velocity and spin.
    pub fn torso_state(&self, world: &PhysicsWorld) -> (Vec3, Quat, Vec3, Vec3) {
        world
            .body(self.torso)
            .map_or((Vec3::NAN, Quat::IDENTITY, Vec3::ZERO, Vec3::ZERO), |b| {
                (
                    Vec3::from(b.position()),
                    Quat::from(b.rotation()),
                    Vec3::from(b.linear_velocity()),
                    Vec3::from(b.angular_velocity()),
                )
            })
    }

    /// Its parts into a recorder, near-black with red in the joints, as gmgof's was.
    pub fn record(&self, rec: &mut Recorder) {
        rec.rigid(self.torso, Kind::Box, CEPH_HALF.into(), colour::BOOTS);
        rec.rigid(self.abdomen, Kind::Box, ABD_HALF.into(), colour::BOOTS);
        for (i, &seg) in self.segments.iter().enumerate() {
            let (len, radius, _) = [COXA, FEMUR, TIBIA][i % 3];
            let c = if i % 3 == 0 {
                colour::RUST
            } else {
                colour::BOOTS
            };
            rec.rigid(seg, Kind::Capsule, [len / 2.0, radius, 0.0], c);
        }
    }
}

/// The spider's training environment: a spider on a floor (some episodes with low bumps
/// scattered, `LAB_SPIDER_BUMPS` of them), told a direction and a speed (up to `TOP_SPEED`)
/// that change every few seconds; paid for keeping to them, upright, facing its way, for
/// little effort; an episode ends when it rolls over or its body hits the ground, or after
/// `EPISODE` decisions.
pub struct SpiderEnv {
    world: PhysicsWorld,
    spider: Spider,
    repeat: u32,
    rng: u64,
    decisions: u32,
    dir: Vec3,
    speed: f32,
    hold: u32,
    last: Vec<f32>,
}

/// The share of episodes with bumps on the floor (`LAB_SPIDER_BUMPS`, 0 by default).
pub fn bump_share() -> f32 {
    std::env::var("LAB_SPIDER_BUMPS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0f32)
        .clamp(0.0, 1.0)
}

impl SpiderEnv {
    pub fn new(seed: u64, repeat: u32) -> Self {
        let (world, spider, rng) = Self::build(seed).expect("a spider's world");
        let mut e = Self {
            world,
            spider,
            repeat: repeat.max(1),
            rng,
            decisions: 0,
            dir: Vec3::Z,
            speed: 0.0,
            hold: 0,
            last: vec![0.0; ACT_LEN],
        };
        e.command();
        e
    }

    fn build(seed: u64) -> Result<(PhysicsWorld, Spider, u64), Box<dyn std::error::Error>> {
        let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut world = env_world()?;
        floor(&mut world)?;
        if unit(&mut rng) < bump_share() {
            for _ in 0..14 {
                let half = Vec3::new(
                    0.3 + 0.9 * unit(&mut rng),
                    0.03 + 0.09 * unit(&mut rng),
                    0.3 + 0.9 * unit(&mut rng),
                );
                let (x, z) = ((unit(&mut rng) - 0.5) * 24.0, (unit(&mut rng) - 0.5) * 24.0);
                if x.hypot(z) > 2.5 {
                    block(&mut world, half, x, z)?;
                }
            }
        }
        let yaw = (unit(&mut rng) - 0.5) * std::f32::consts::TAU;
        let spider = Spider::spawn(&mut world, Vec3::ZERO, yaw, 1)?;
        Ok((world, spider, rng))
    }

    fn command(&mut self) {
        let yaw = (unit(&mut self.rng) - 0.5) * std::f32::consts::TAU;
        self.dir = Vec3::new(yaw.sin(), 0.0, yaw.cos());
        self.speed = if unit(&mut self.rng) < 0.15 {
            0.0
        } else {
            0.2 + 0.8 * unit(&mut self.rng)
        };
        self.hold = HOLD + (unit(&mut self.rng) * HOLD_JITTER as f32) as u32;
    }

    pub fn reset(&mut self, seed: u64) -> Vec<f32> {
        let (world, spider, rng) = Self::build(seed).expect("a spider's world");
        self.world = world;
        self.spider = spider;
        self.rng = rng;
        self.decisions = 0;
        self.last = vec![0.0; ACT_LEN];
        self.command();
        self.observe()
    }

    /// The command, for a scene that drives it.
    pub fn set_command(&mut self, dir: Vec3, speed: f32) {
        self.dir = dir.with_y(0.0).normalize_or(Vec3::Z);
        self.speed = speed.clamp(0.0, 1.0);
        self.hold = u32::MAX;
    }

    pub fn world(&self) -> &PhysicsWorld {
        &self.world
    }

    pub fn spider(&self) -> &Spider {
        &self.spider
    }

    pub fn observe(&self) -> Vec<f32> {
        observation(
            &self.world,
            &self.spider,
            self.dir,
            self.speed,
            &self.last,
            0.0,
        )
    }

    pub fn step(&mut self, act: &[f32]) -> Step {
        self.spider.set_targets(&mut self.world, act);
        for _ in 0..self.repeat {
            let _ = self.world.step(DT);
        }
        self.decisions += 1;
        self.hold = self.hold.saturating_sub(self.repeat);
        if self.hold == 0 {
            self.command();
        }
        let (pos, rot, vel, spin) = self.spider.torso_state(&self.world);
        let want = self.dir * self.speed * TOP_SPEED;
        let flat = vel.with_y(0.0);
        let track = (-(flat - want).length_squared() / 1.5).exp();
        // progress the way it was told, paid in a straight line up to the speed asked (the
        // bell above alone gave standing nearly what trying did, and spider2 learned to stand)
        let target = self.speed * TOP_SPEED;
        let along = flat.dot(self.dir);
        let side = (flat - self.dir * along).length();
        let pace = if target > 0.1 {
            (along / target).clamp(-0.5, 1.0)
        } else {
            -flat.length().min(1.0)
        };
        let up = (rot * Vec3::Y).y;
        let face = if self.speed > 0.15 {
            (rot * Vec3::Z)
                .with_y(0.0)
                .normalize_or_zero()
                .dot(self.dir)
        } else {
            0.0
        };
        let act: Vec<f32> = act
            .iter()
            .map(|a| {
                if a.is_finite() {
                    a.clamp(-1.0, 1.0)
                } else {
                    0.0
                }
            })
            .collect();
        let n = act.len().max(1) as f32;
        let effort = act.iter().map(|a| a * a).sum::<f32>() / n;
        let jerk = act
            .iter()
            .zip(&self.last)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>()
            / n;
        let wobble = spin.x * spin.x + spin.z * spin.z;
        let low = if pos.y < 0.35 { 0.3 } else { 0.0 };
        let reward = track + 0.8 * pace - 0.2 * side.min(2.0) + 0.25 * up + 0.15 * face + 0.1
            - 0.02 * effort
            - 0.05 * jerk
            - 0.01 * wobble
            - low;
        self.last = act;
        let fallen = !pos.y.is_finite() || up < 0.2 || pos.y < 0.12;
        let done = fallen || self.decisions >= EPISODE;
        Step {
            obs: self.observe(),
            reward: if reward.is_finite() { reward } else { -1.0 },
            done,
        }
    }
}

/// What a spider's policy sees: its height, gravity, velocity and spin in its frame, each
/// joint's angle and speed, the command (`dir` in its frame, `speed` a share of `TOP_SPEED`),
/// each foot's height and its last decision. Heights are over `ground` (0 in its training
/// world, whose floor is at 0; in the game, the ground under it).
pub fn observation(
    world: &PhysicsWorld,
    spider: &Spider,
    dir: Vec3,
    speed: f32,
    last: &[f32],
    ground: f32,
) -> Vec<f32> {
    let (pos, rot, vel, spin) = spider.torso_state(world);
    let inv = rot.inverse();
    let mut o = Vec::with_capacity(OBS_LEN);
    o.push(pos.y - ground);
    o.extend((inv * Vec3::NEG_Y).to_array());
    o.extend((inv * vel).to_array());
    o.extend((inv * spin * 0.25).to_array());
    let joints = spider.joints(world);
    o.extend(joints.iter().map(|j| j.0));
    o.extend(joints.iter().map(|j| (j.1 * 0.1).clamp(-5.0, 5.0)));
    let d = inv * dir;
    o.push(d.x);
    o.push(d.z);
    o.push(speed);
    o.extend(
        spider
            .feet(world)
            .iter()
            .map(|f| (f.y - ground).clamp(-0.5, 1.5)),
    );
    o.extend(last.iter().copied());
    for x in o.iter_mut() {
        if !x.is_finite() {
            *x = 0.0;
        }
    }
    o
}

fn unit(rng: &mut u64) -> f32 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    (*rng >> 40) as f32 / (1u64 << 24) as f32
}

/// A learned spider walking a set course, recorded: straight ahead at three speeds, turning
/// back, standing, walking off sideways. Returns the recorder and how far it went.
pub fn replay(policy: &Policy, seed: u64) -> (Recorder, f32) {
    let mut env = SpiderEnv::new(seed, policy.repeat.max(1));
    let mut rec = Recorder::new(DT * env.repeat as f32, 0.002);
    env.spider.record(&mut rec);
    let course: [(f32, f32, f32, &str); 6] = [
        (0.0, 0.5, 4.0, "walking at 1.5 m/s"),
        (0.0, 1.0, 4.0, "at its top, 3 m/s"),
        (std::f32::consts::FRAC_PI_2, 0.7, 4.0, "told to go left"),
        (std::f32::consts::PI, 0.7, 4.0, "and back"),
        (0.0, 0.0, 3.0, "told to stand"),
        (
            -std::f32::consts::FRAC_PI_2,
            1.0,
            4.0,
            "and off to the right at its top",
        ),
    ];
    let start = env.spider.torso_state(&env.world).0;
    let (_, rot0, _, _) = env.spider.torso_state(&env.world);
    let facing = (rot0 * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
    let mut t = 0.0;
    let mut obs = env.observe();
    rec.capture(&env.world);
    for (turn, speed, secs, text) in course {
        rec.caption(t, text);
        env.set_command(Quat::from_rotation_y(turn) * facing, speed);
        let steps = (secs / (DT * env.repeat as f32)) as usize;
        let from = env.spider.torso_state(&env.world).0;
        let leg_t = t;
        for _ in 0..steps {
            let act = policy.act(&obs);
            let s = env.step(&act);
            obs = s.obs;
            rec.capture(&env.world);
            t += DT * env.repeat as f32;
            if s.done && env.decisions < EPISODE {
                rec.caption(t, "it fell");
                let end = env.spider.torso_state(&env.world).0;
                return (rec, (end - start).with_y(0.0).length());
            }
            if env.decisions >= EPISODE {
                env.decisions = 0;
            }
        }
        // how fast it went the way it was told, for each leg of the course
        let moved = (env.spider.torso_state(&env.world).0 - from).with_y(0.0);
        let dir = (Quat::from_rotation_y(turn) * facing)
            .with_y(0.0)
            .normalize_or(Vec3::Z);
        let secs = (t - leg_t).max(1e-3);
        println!(
            "spider-leg: {text:<34} asked {:.2} m/s, went {:.2} m/s its way, {:.2} across",
            speed * TOP_SPEED,
            moved.dot(dir) / secs,
            (moved - dir * moved.dot(dir)).length() / secs
        );
    }
    let end = env.spider.torso_state(&env.world).0;
    (rec, (end - start).with_y(0.0).length())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spider_stands_on_its_motors() {
        // its joints held at rest for 5 s: it stays up, level, where it was
        let mut env = SpiderEnv::new(7, 2);
        let start = env.spider.torso_state(&env.world).0;
        let zero = vec![0.0; ACT_LEN];
        for _ in 0..150 {
            env.step(&zero);
        }
        let (pos, rot, _, _) = env.spider.torso_state(&env.world);
        let up = (rot * Vec3::Y).y;
        let drift = (pos - start).with_y(0.0).length();
        let feet = env.spider.feet(&env.world);
        let js = env.spider.joints(&env.world);
        eprintln!(
            "  joints (share of limit): {:?}",
            js.iter()
                .take(6)
                .map(|j| (j.0 * 100.0).round() / 100.0)
                .collect::<Vec<_>>()
        );
        let low = feet.iter().map(|f| f.y).fold(f32::MAX, f32::min);
        let high = feet.iter().map(|f| f.y).fold(f32::MIN, f32::max);
        eprintln!(
            "SPIDER standing 5 s: body at {:.2} m (rest {REST_HEIGHT}), up {up:.3}, drifted {drift:.2} m, feet {low:.2} to {high:.2} m; obs {OBS_LEN}, act {ACT_LEN}",
            pos.y
        );
        assert!(pos.y > 0.45 && up > 0.95 && drift < 0.3);
    }

    #[test]
    fn a_random_spider_runs() {
        // random decisions for 20 s of episodes: the environment keeps answering
        let mut env = SpiderEnv::new(3, 2);
        let mut rng = 99u64;
        let (mut episodes, mut total) = (0, 0.0);
        for _ in 0..600 {
            let act: Vec<f32> = (0..ACT_LEN).map(|_| unit(&mut rng) * 2.0 - 1.0).collect();
            let s = env.step(&act);
            assert_eq!(s.obs.len(), OBS_LEN);
            assert!(s.reward.is_finite());
            total += s.reward;
            if s.done {
                episodes += 1;
                env.reset(episodes as u64 + 11);
            }
        }
        eprintln!(
            "SPIDER random: 600 decisions, {episodes} episodes ended, mean reward {:.3}",
            total / 600.0
        );
    }
}
