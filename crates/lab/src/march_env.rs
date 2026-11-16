//! The black robots' walk with a learned correction (D-183's overnight plan, the owner's "yes
//! train walking"): each tick `march::Walker` chooses every joint's target as it does alone, and a
//! policy turns each joint further by `share` of its range at most (`learn::desired_on`), as the
//! spider's walk is corrected (D-48). The walker still places the feet and paces the steps; the
//! policy steadies them where the hand-written walk falls: the town's kerbs and the hills.
//!
//! **Episodes** (20 s): flat ground; a hill, the floor tilted up to 4.5% (D-186's steepest; the
//! hills on dev rise about half that) any way; or the town's kerb across its way, its slopes
//! (0.15 m up over 0.4 m, `city::KERB_SLOPE`'s shape) or a square step, 0.10 to 0.18 m high, come at
//! up to 0.6 rad aslant. Told to walk at about its style's pace, sometimes to stop, sometimes to
//! turn; now and then shoved at the chest.
//!
//! **Observation**: `learn::observe` (the body, its feet, the ground's height ahead) and the
//! walker's own: walking or standing, which foot stands, how far through its swing, where the
//! swinging foot is headed against the pelvis, the command; and the last correction.
//!
//! **Reward**: up and walking at the pace asked, facing the way, the head level and the chest
//! upright; less for a bigger or jerkier correction; a fall ends it.

use glam::{Quat, Vec3};
use oxijolt::*;

use crate::control;
use crate::env::Step;
use crate::humanoid::{self as h, Body, State};
use crate::learn::{self, ACT_LEN, OBS_LEN};
use crate::march::{self, Command, Style, Tune, Walker};
use crate::world::{DT, env_world};

/// The walker's numbers after `learn::observe`'s: walking, the standing foot, the swing's share,
/// the swinging foot's target against the pelvis (3), the command's way against the pelvis's
/// facing (sin, cos) and its speed as a share of the style's pace.
pub const WALKER_OBS: usize = 9;
/// What the policy sees: `learn::observe`, the walker's, its last correction.
pub const TROOPER_OBS_LEN: usize = OBS_LEN + WALKER_OBS + ACT_LEN;
/// Decisions an episode (20 s at two ticks a decision).
const EPISODE: u32 = 600;

/// The walk the policy corrects (`LAB_ROBOT_STYLE`, march by default).
pub fn style_from_env() -> Style {
    std::env::var("LAB_ROBOT_STYLE")
        .ok()
        .and_then(|n| Style::named(&n))
        .unwrap_or(Style::MARCH)
}

/// The robots' body (`LAB_BODY`; every look has the same physics, `bodies/trooper.gmbd`).
pub fn spec_from_env() -> std::sync::Arc<h::Spec> {
    let name = std::env::var("LAB_BODY").unwrap_or_else(|_| "bodies/trooper.gmbd".into());
    h::Spec::from_name(&name).expect("the robots' body")
}

/// The walker's numbers for the observation (`WALKER_OBS`).
pub fn walker_obs(w: &Walker, s: &State, cmd: &Command) -> [f32; WALKER_OBS] {
    let facing = march::yaw_of(s.rot[h::PELVIS]);
    let to_pelvis = Quat::from_rotation_y(-facing);
    let d = to_pelvis * (w.hold - s.pos[h::PELVIS]);
    let off = march::angle_diff(cmd.heading, facing);
    [
        if w.mode == march::Mode::Walk {
            1.0
        } else {
            0.0
        },
        if w.stance == 0 { 1.0 } else { -1.0 },
        w.swing_share(),
        d.x.clamp(-1.5, 1.5),
        d.y.clamp(-1.5, 1.5),
        d.z.clamp(-1.5, 1.5),
        off.sin(),
        off.cos(),
        cmd.speed / w.style.speed.max(0.1),
    ]
}

/// The whole observation (`TROOPER_OBS_LEN`).
pub fn observe(
    world: &PhysicsWorld,
    body: &Body,
    s: &State,
    ground: &[BodyId],
    w: &Walker,
    cmd: &Command,
    last: &[f32],
) -> Vec<f32> {
    let wish = Vec3::new(cmd.heading.sin(), 0.0, cmd.heading.cos()) * cmd.speed;
    let mut o = learn::observe(world, body, s, ground, wish);
    o.extend(walker_obs(w, s, cmd));
    o.extend(last.iter().copied());
    o.resize(TROOPER_OBS_LEN, 0.0);
    for x in o.iter_mut() {
        if !x.is_finite() {
            *x = 0.0;
        }
    }
    o
}

/// One tick of the corrected walk: the walker's targets turned by `act` (`share` of each joint's
/// range at most), on the motors.
pub fn drive(
    world: &mut PhysicsWorld,
    body: &Body,
    s: &State,
    w: &mut Walker,
    cmd: &Command,
    act: &[f32],
    share: f32,
) {
    let base = w.decide(world, s, cmd, DT);
    let desired = if share > 0.0 {
        learn::desired_on(s, act, &base, share)
    } else {
        base
    };
    let _ = control::drive(world, body, s, &desired);
}

pub struct TrooperEnv {
    world: PhysicsWorld,
    body: Body,
    ground: Vec<BodyId>,
    walker: Walker,
    style: Style,
    cmd: Command,
    pace: f32,
    repeat: u32,
    share: f32,
    rng: u64,
    decisions: u32,
    last: Vec<f32>,
    /// When it is told to stop, to turn, and is shoved (decisions), and the shove.
    stop_at: Option<(u32, u32)>,
    turn_at: Option<(u32, f32)>,
    shove_at: Option<(u32, Vec3)>,
    spec: std::sync::Arc<h::Spec>,
}

fn unit(rng: &mut u64) -> f32 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    (*rng >> 40) as f32 / (1u64 << 24) as f32
}

/// A static box, its centre and rotation given.
fn slab(
    world: &mut PhysicsWorld,
    half: Vec3,
    at: Vec3,
    rot: Quat,
) -> Result<BodyId, Box<dyn std::error::Error>> {
    let shape = Shape::new_box(half.into()).map_err(|e| format!("{e:?}"))?;
    Ok(world.create_body(
        &shape,
        &BodySettings::new_static()
            .position(RVec3::new(at.x, at.y, at.z))
            .rotation(rot.into())
            .friction(0.9),
    )?)
}

/// The episode's ground, drawn: the floor (flat or a hill) and any kerb, and the way it walks.
fn terrain(
    world: &mut PhysicsWorld,
    rng: &mut u64,
) -> Result<(Vec<BodyId>, f32), Box<dyn std::error::Error>> {
    let mut ground = Vec::new();
    let kind = unit(rng);
    if kind < 0.35 {
        // a hill: the floor through the start tilted up to 4.5% about a level axis any way
        let slope = 0.005 + 0.04 * unit(rng);
        let axis_yaw = unit(rng) * std::f32::consts::TAU;
        let axis = Vec3::new(axis_yaw.cos(), 0.0, -axis_yaw.sin());
        let q = Quat::from_axis_angle(axis, slope.atan());
        let c = q * Vec3::new(0.0, -0.5, 0.0);
        ground.push(slab(world, Vec3::new(60.0, 0.5, 60.0), c, q)?);
        let yaw = unit(rng) * std::f32::consts::TAU;
        return Ok((ground, yaw));
    }
    ground.push(slab(
        world,
        Vec3::new(60.0, 0.5, 60.0),
        Vec3::new(0.0, -0.5, 0.0),
        Quat::IDENTITY,
    )?);
    let yaw = (unit(rng) - 0.5) * 1.2;
    if kind < 0.85 {
        // the town's kerb across its way: up at 2.5 to 4.5 m, a top 1.5 to 4 m deep, down again
        let h = 0.10 + 0.08 * unit(rng);
        let z0 = 2.5 + 2.0 * unit(rng);
        let top = 1.5 + 2.5 * unit(rng);
        let square = unit(rng) < 0.3;
        let w = if square { 0.0 } else { 0.4 };
        let z1 = z0 + w + top + w;
        ground.push(slab(
            world,
            Vec3::new(10.0, h / 2.0, top / 2.0),
            Vec3::new(0.0, h / 2.0, z0 + w + top / 2.0),
            Quat::IDENTITY,
        )?);
        if !square {
            for (z, dir) in [(z0, 1.0f32), (z1, -1.0)] {
                let theta = h.atan2(w);
                let t = 0.1;
                let len = (w * w + h * h).sqrt();
                let mid = Vec3::new(
                    0.0,
                    h / 2.0 - t * theta.cos(),
                    z + dir * w / 2.0 + dir * t * theta.sin(),
                );
                ground.push(slab(
                    world,
                    Vec3::new(10.0, t, len / 2.0),
                    mid,
                    Quat::from_rotation_x(-dir * theta),
                )?);
            }
        }
    }
    Ok((ground, yaw))
}

impl TrooperEnv {
    pub fn new(seed: u64, repeat: u32, share: f32) -> Self {
        let spec = spec_from_env();
        let style = style_from_env();
        let (world, body, ground, walker, rng, yaw) =
            Self::build(seed, &spec, style).expect("a robot's world");
        let mut e = Self {
            world,
            body,
            ground,
            walker,
            style,
            cmd: Command {
                speed: 0.0,
                heading: yaw,
            },
            pace: style.speed,
            repeat: repeat.max(1),
            share: share.clamp(0.0, 1.0),
            rng,
            decisions: 0,
            last: vec![0.0; ACT_LEN],
            stop_at: None,
            turn_at: None,
            shove_at: None,
            spec,
        };
        e.plan();
        e
    }

    #[allow(clippy::type_complexity)]
    fn build(
        seed: u64,
        spec: &std::sync::Arc<h::Spec>,
        style: Style,
    ) -> Result<(PhysicsWorld, Body, Vec<BodyId>, Walker, u64, f32), Box<dyn std::error::Error>>
    {
        let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut world = env_world()?;
        let (ground, yaw) = terrain(&mut world, &mut rng)?;
        let settings = h::settings_for(spec, 1.0, true);
        let body = h::spawn_with(&mut world, spec.clone(), &settings, Vec3::ZERO, yaw)?;
        let mut walker = Walker::new(&world, &body, style);
        walker.set_tune(Tune::for_style(style.name));
        Ok((world, body, ground, walker, rng, yaw))
    }

    /// The episode's script: its pace, and whether and when it stops, turns and is shoved.
    fn plan(&mut self) {
        let r = &mut self.rng;
        self.pace = self.style.speed * (0.85 + 0.25 * unit(r));
        self.stop_at = (unit(r) < 0.15).then(|| (90 + (unit(r) * 300.0) as u32, 60));
        self.turn_at =
            (unit(r) < 0.3).then(|| (60 + (unit(r) * 400.0) as u32, (unit(r) - 0.5) * 1.6));
        self.shove_at = (unit(r) < 0.2).then(|| {
            let a = unit(r) * std::f32::consts::TAU;
            let n = 30.0 + 50.0 * unit(r);
            (
                60 + (unit(r) * 450.0) as u32,
                Vec3::new(a.sin(), 0.0, a.cos()) * n,
            )
        });
    }

    pub fn reset(&mut self, seed: u64) -> Vec<f32> {
        let (world, body, ground, walker, rng, yaw) =
            Self::build(seed, &self.spec, self.style).expect("a robot's world");
        self.world = world;
        self.body = body;
        self.ground = ground;
        self.walker = walker;
        self.rng = rng;
        self.cmd = Command {
            speed: 0.0,
            heading: yaw,
        };
        self.decisions = 0;
        self.last = vec![0.0; ACT_LEN];
        self.plan();
        self.observe()
    }

    pub fn observe(&self) -> Vec<f32> {
        let s = State::read(&self.world, &self.body);
        observe(
            &self.world,
            &self.body,
            &s,
            &self.ground,
            &self.walker,
            &self.cmd,
            &self.last,
        )
    }

    pub fn step(&mut self, act: &[f32]) -> Step {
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
        let d = self.decisions;
        // the script: standing a second, then the pace; a stop, a turn, a shove as planned
        self.cmd.speed = if d < 30 { 0.0 } else { self.pace };
        if let Some((at, len)) = self.stop_at
            && d >= at
            && d < at + len
        {
            self.cmd.speed = 0.0;
        }
        if let Some((at, by)) = self.turn_at
            && d == at
        {
            self.cmd.heading += by;
        }
        if let Some((at, push)) = self.shove_at
            && d == at
            && let Ok(mut b) = self.world.body_mut(self.body.parts[h::CHEST])
        {
            let _ = b.add_impulse(push.into());
        }
        for _ in 0..self.repeat {
            let s = State::read(&self.world, &self.body);
            drive(
                &mut self.world,
                &self.body,
                &s,
                &mut self.walker,
                &self.cmd,
                &act,
                self.share,
            );
            let _ = self.world.step(DT);
        }
        self.decisions += 1;
        let s = State::read(&self.world, &self.body);
        let v = s.com_velocity();
        let flat = Vec3::new(v.x, 0.0, v.z);
        let dir = Vec3::new(self.cmd.heading.sin(), 0.0, self.cmd.heading.cos());
        let along = flat.dot(dir);
        let side = (flat - dir * along).length();
        let target = self.cmd.speed;
        let pace = if target > 0.1 {
            (along / target).clamp(-0.5, 1.0)
        } else {
            -flat.length().min(1.0)
        };
        let up = s.upright();
        let hq = s.rot[h::HEAD];
        let (pitch, roll) = ((hq * Vec3::Z).y.asin(), (hq * Vec3::X).y.asin());
        let level = (-(pitch * pitch + roll * roll) / (0.12 * 0.12)).exp();
        let facing = march::yaw_of(s.rot[h::PELVIS]);
        let face = if target > 0.1 {
            march::angle_diff(self.cmd.heading, facing).cos()
        } else {
            0.0
        };
        let n = ACT_LEN as f32;
        let effort = act.iter().map(|a| a * a).sum::<f32>() / n;
        let jerk = act
            .iter()
            .zip(&self.last)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>()
            / n;
        let pelvis = s.pos[h::PELVIS];
        let under = learn::ground_height(&self.world, pelvis.x, pelvis.z, pelvis.y);
        let fallen = !pelvis.y.is_finite() || up < 0.6 || s.pos[h::HEAD].y - under < 1.2;
        let mut reward = 0.3 + pace + 0.3 * level + 0.2 * up + 0.15 * face
            - 0.2 * side.min(1.0)
            - 0.1 * effort
            - 0.05 * jerk;
        if fallen {
            reward -= 2.0;
        }
        self.last = act;
        let done = fallen || self.decisions >= EPISODE;
        Step {
            obs: self.observe(),
            reward: if reward.is_finite() { reward } else { -1.0 },
            done,
        }
    }
}
