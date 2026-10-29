//! Running a checked scenario: the world built, settled, stepped with its timed actions,
//! every expectation watched every tick, the whole run recorded as a replay with captions
//! from what happened (the actions, falls, and checks that failed).

use std::sync::Arc;

use glam::{Quat, Vec3};
use oxijolt::{BodyId, BodySettings, PhysicsWorld, RVec3, Shape};

use lab::control::{self, Target};
use lab::env::Task;
use lab::humanoid::{self as h, Body, State};
use lab::learn::{self, ACT_LEN, Pilot};
use lab::motion::repo_root;
use lab::policy::Policy;
use lab::replay::{Kind, Recorder, colour};
use lab::world::{DT, floor, new_world};

use crate::expr::{Expr, Measure, When};
use crate::scenario::{Checked, model_path, policy_path};

/// Ticks under the hand-written standing controller before time 0, as the crowd and the
/// training environment settle a spawned body.
const SETTLE_TICKS: usize = 30;
/// Every second tick is recorded: 30 frames a second.
const STRIDE: usize = 2;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Verdict {
    Pass,
    Fail,
    Review,
}

impl Verdict {
    pub fn word(self) -> &'static str {
        match self {
            Verdict::Pass => "pass",
            Verdict::Fail => "fail",
            Verdict::Review => "review",
        }
    }
}

/// One expectation's outcome: held or not, and the measured values that decided it.
pub struct Judged {
    pub that: String,
    pub when: When,
    pub held: bool,
    /// The decisive moment and what was read then.
    pub at: f32,
    pub values: String,
}

pub struct Outcome {
    pub verdict: Verdict,
    pub judged: Vec<Judged>,
    pub recorder: Recorder,
    /// The camera: the scenario's, else one that frames everything at the start.
    pub camera: ([f32; 3], f32, f32, bool),
    /// The step's cost, milliseconds per tick (mean).
    pub step_ms: f32,
}

enum Drive {
    Limp,
    Stand(Target),
    Walk { pilot: usize, wish: Vec3 },
}

struct Actor {
    id: String,
    body: Body,
    drive: Drive,
    start: Vec3,
    head_up: f32,
    was_standing: bool,
}

struct Prop {
    id: String,
    body: BodyId,
    start: Vec3,
    start_rot: Quat,
}

struct World<'a> {
    world: &'a PhysicsWorld,
    actors: &'a [Actor],
    props: &'a [Prop],
    time: f32,
}

impl World<'_> {
    fn point(&self, id: &str) -> Vec3 {
        if let Some(a) = self.actors.iter().find(|a| a.id == id) {
            return State::read(self.world, &a.body).pos[h::PELVIS];
        }
        if let Some(p) = self.props.iter().find(|p| p.id == id) {
            return self
                .world
                .body(p.body)
                .map(|b| Vec3::from(b.position()))
                .unwrap_or(Vec3::NAN);
        }
        Vec3::NAN
    }
}

fn standing(state: &State, head_up: f32) -> bool {
    state.upright() > 0.85 && state.pos[h::HEAD].y > 0.8 * head_up
}

impl Measure for World<'_> {
    fn time(&self) -> f32 {
        self.time
    }

    fn get(&self, id: &str, q: &str) -> f32 {
        if let Some(a) = self.actors.iter().find(|a| a.id == id) {
            let s = State::read(self.world, &a.body);
            let p = s.pos[h::PELVIS];
            return match q {
                "x" => p.x,
                "y" => p.y,
                "z" => p.z,
                "height" => p.y / a.body.spec.pelvis_height,
                "upright" => s.upright(),
                "head" => s.pos[h::HEAD].y,
                "speed" => s.vel[h::PELVIS].length(),
                "travelled" => (p - a.start).with_y(0.0).length(),
                "standing" => standing(&s, a.head_up) as u8 as f32,
                _ => f32::NAN,
            };
        }
        if let Some(pr) = self.props.iter().find(|p| p.id == id) {
            let Ok(b) = self.world.body(pr.body) else {
                return f32::NAN;
            };
            let p = Vec3::from(b.position());
            let rot = Quat::from(b.rotation());
            return match q {
                "x" => p.x,
                "y" => p.y,
                "z" => p.z,
                "speed" => Vec3::from(b.linear_velocity()).length(),
                "travelled" => (p - pr.start).with_y(0.0).length(),
                "up" => (rot * Vec3::Y).y,
                "turned" => rot.angle_between(pr.start_rot).to_degrees(),
                _ => f32::NAN,
            };
        }
        f32::NAN
    }

    fn dist(&self, a: &str, b: &str) -> f32 {
        self.point(a).distance(self.point(b))
    }
}

/// Watches one expectation through the run.
struct Watch {
    expr: Expr,
    when: When,
    that: String,
    /// Settled: held or not, when, and the values then.
    done: Option<(bool, f32, String)>,
}

impl Watch {
    /// Looks at the world at `t` (the last tick when `last`).
    fn see(&mut self, m: &World, t: f32, last: bool) {
        if self.done.is_some() {
            return;
        }
        let held = || self.expr.eval(m);
        let settle = |h: bool| Some((h, t, self.expr.values(m)));
        self.done = match self.when {
            When::End if last => settle(held()),
            When::Always if !held() => settle(false),
            When::Always if last => settle(true),
            When::Ever if held() => settle(true),
            When::Ever if last => settle(false),
            When::At(at) if t + 1e-4 >= at => settle(held()),
            When::By(by) if t <= by + 1e-4 && held() => settle(true),
            When::By(by) if t > by + 1e-4 => settle(false),
            When::From(from) if t + 1e-4 >= from && !held() => settle(false),
            When::From(_) if last => settle(true),
            _ => None,
        };
    }
}

fn shape_box(size: [f32; 3]) -> Shape {
    Shape::new_box(oxijolt::Vec3::new(
        size[0] / 2.0,
        size[1] / 2.0,
        size[2] / 2.0,
    ))
    .expect("a box")
}

pub fn run(checked: &Checked) -> Result<Outcome, Box<dyn std::error::Error>> {
    let sc = &checked.scenario;
    let root = repo_root();
    let mut world = new_world(2)?;
    let mut rec = Recorder::new(DT * STRIDE as f32, 0.002);
    let mut ground = Vec::new();
    if sc.floor {
        ground.push(floor(&mut world)?);
    }
    let mut props = Vec::new();
    for b in &sc.boxes {
        let rot = Quat::from_rotation_y(b.turn.to_radians());
        let pos = RVec3::new(b.at[0], b.at[1], b.at[2]);
        let half = [b.size[0] / 2.0, b.size[1] / 2.0, b.size[2] / 2.0];
        let settings = if b.mass > 0.0 {
            BodySettings::new_dynamic()
                .mass(b.mass)
                .linear_velocity(Vec3::from(b.velocity).into())
        } else {
            BodySettings::new_static()
        };
        let id = world.create_body(
            &shape_box(b.size),
            &settings.position(pos).rotation(rot.into()).friction(0.8),
        )?;
        if b.mass > 0.0 {
            rec.rigid(id, Kind::Box, half, colour::BLOCK);
        } else {
            rec.fixed(&world, id, Kind::Box, half, colour::CONCRETE);
            ground.push(id);
        }
        props.push(Prop {
            id: b.id.clone(),
            body: id,
            start: Vec3::from(b.at),
            start_rot: rot,
        });
    }
    for b in &sc.balls {
        let pos = RVec3::new(b.at[0], b.at[1], b.at[2]);
        let settings = if b.mass > 0.0 {
            BodySettings::new_dynamic()
                .mass(b.mass)
                .linear_velocity(Vec3::from(b.velocity).into())
        } else {
            BodySettings::new_static()
        };
        let id = world.create_body(
            &Shape::new_sphere(b.radius)?,
            &settings.position(pos).friction(0.8),
        )?;
        let dims = [b.radius, 0.0, 0.0];
        if b.mass > 0.0 {
            rec.rigid(id, Kind::Sphere, dims, colour::RUST);
        } else {
            rec.fixed(&world, id, Kind::Sphere, dims, colour::RUST);
        }
        props.push(Prop {
            id: b.id.clone(),
            body: id,
            start: Vec3::from(b.at),
            start_rot: Quat::IDENTITY,
        });
    }
    // Policies first, so the pilots can borrow them for the run.
    let mut policies: Vec<Policy> = Vec::new();
    for b in &sc.bodies {
        if b.drive != "limp" && b.drive != "stand" {
            policies.push(Policy::load(&root.join(policy_path(&b.model, &b.drive)))?);
        }
    }
    let mut pilots: Vec<Pilot<'_>> = policies
        .iter()
        .map(|p| Pilot::for_task(p, 1.0, Task::Walk))
        .collect();
    let mut actors = Vec::new();
    let mut next_pilot = 0;
    for (i, b) in sc.bodies.iter().enumerate() {
        let spec: Arc<h::Spec> = h::Spec::from_name(&model_path(&b.model))?;
        let settings = h::settings_for(&spec, 1.0, true);
        let yaw = b.heading.to_radians();
        let at = Vec3::from(b.at);
        let body = h::spawn_with(&mut world, spec.clone(), &settings, at, yaw)?;
        let jacket = colour::JACKETS + (i as u8 % colour::JACKET_VARIANTS);
        rec.humanoid(&body, jacket);
        let mut stand = Target::standing(at);
        stand.kp = 3.0;
        stand.kd = 1.2;
        let drive = match b.drive.as_str() {
            "limp" => Drive::Limp,
            "stand" => Drive::Stand(stand),
            _ => {
                let w = b.walk.unwrap_or(b.heading).to_radians();
                next_pilot += 1;
                Drive::Walk {
                    pilot: next_pilot - 1,
                    wish: Vec3::new(w.sin(), 0.0, w.cos()),
                }
            }
        };
        let head_up = spec.parts[h::HEAD].centre.y + spec.pelvis_height;
        actors.push(Actor {
            id: b.id.clone(),
            body,
            drive,
            start: at,
            head_up,
            was_standing: true,
        });
    }
    // Settle: every body but the limp ones on the standing controller, then time 0.
    let mut stands: Vec<Target> = actors
        .iter()
        .map(|a| {
            let mut t = Target::standing(a.start);
            t.kp = 3.0;
            t.kd = 1.2;
            t
        })
        .collect();
    for a in &actors {
        if matches!(a.drive, Drive::Limp) {
            if let Ok(mut r) = world.ragdoll_mut(a.body.id) {
                r.stop_motors();
            }
        }
    }
    for _ in 0..SETTLE_TICKS {
        for (a, t) in actors.iter().zip(stands.iter_mut()) {
            if !matches!(a.drive, Drive::Limp) {
                let state = control::tick(&mut world, &a.body, t);
                t.support = control::feet_centre(&state, true, true);
            }
        }
        assert!(world.step(DT)?.is_complete());
    }
    for a in actors.iter_mut() {
        a.start = State::read(&world, &a.body).pos[h::PELVIS];
    }
    if !sc.about.is_empty() {
        rec.caption(0.0, sc.about.clone());
    }
    let mut watches: Vec<Watch> = checked
        .expects
        .iter()
        .zip(&sc.expects)
        .map(|((expr, when), e)| Watch {
            expr: expr.clone(),
            when: *when,
            that: e.that.clone(),
            done: None,
        })
        .collect();
    let mut done_actions = vec![false; sc.actions.len()];
    let mut held: Vec<Vec<f32>> = vec![vec![0.0; ACT_LEN]; pilots.len()];
    let ticks = (sc.seconds / DT).round() as usize;
    let started = std::time::Instant::now();
    let mut stepping = std::time::Duration::ZERO;
    for tick in 0..=ticks {
        let t = tick as f32 * DT;
        for (k, a) in sc.actions.iter().enumerate() {
            if done_actions[k] || a.at > t + 1e-4 {
                continue;
            }
            done_actions[k] = true;
            if let (Some(id), Some(imp)) = (&a.shove, a.impulse) {
                let target = actors
                    .iter()
                    .find(|x| &x.id == id)
                    .map(|x| x.body.parts[h::CHEST])
                    .or_else(|| props.iter().find(|p| &p.id == id).map(|p| p.body));
                if let Some(b) = target {
                    if let Ok(mut b) = world.body_mut(b) {
                        let _ = b.add_impulse(Vec3::from(imp).into());
                    }
                }
                rec.caption(
                    t,
                    format!("{id} shoved, {:.0} N·s", Vec3::from(imp).length()),
                );
            }
            if let Some(id) = &a.limp {
                if let Some(x) = actors.iter_mut().find(|x| &x.id == id) {
                    x.drive = Drive::Limp;
                    if let Ok(mut r) = world.ragdoll_mut(x.body.id) {
                        r.stop_motors();
                    }
                }
                rec.caption(t, format!("{id} goes limp"));
            }
            if let (Some(id), Some(heading)) = (&a.turn, a.heading) {
                if let Some(x) = actors.iter_mut().find(|x| &x.id == id) {
                    if let Drive::Walk { wish, .. } = &mut x.drive {
                        let w = heading.to_radians();
                        *wish = Vec3::new(w.sin(), 0.0, w.cos());
                    }
                }
                rec.caption(t, format!("{id} turns to {heading:.0}°"));
            }
            if let Some(text) = &a.caption {
                rec.caption(t, text.clone());
            }
        }
        // What has happened so far, judged before the world moves on.
        {
            let m = World {
                world: &world,
                actors: &actors,
                props: &props,
                time: t,
            };
            for w in watches.iter_mut() {
                let before = w.done.is_some();
                w.see(&m, t, tick == ticks);
                if !before {
                    if let Some((false, at, values)) = &w.done {
                        rec.caption(*at, format!("✗ {} ({values})", w.that));
                    }
                }
            }
        }
        for a in actors.iter_mut() {
            let s = State::read(&world, &a.body);
            let now = standing(&s, a.head_up);
            if a.was_standing && !now {
                rec.caption(t, format!("{} is down", a.id));
            }
            a.was_standing = now;
        }
        if tick.is_multiple_of(STRIDE) {
            rec.capture(&world);
        }
        if tick == ticks {
            break;
        }
        for a in actors.iter_mut() {
            let state = State::read(&world, &a.body);
            match &mut a.drive {
                Drive::Limp => {}
                Drive::Stand(target) => {
                    let s = control::tick(&mut world, &a.body, target);
                    target.support = control::feet_centre(&s, true, true);
                }
                Drive::Walk { pilot, wish } => {
                    let p = &mut pilots[*pilot];
                    let repeat = p.policy.repeat.max(1) as usize;
                    if tick.is_multiple_of(repeat) {
                        let obs = learn::observe(&world, &a.body, &state, &ground, *wish);
                        held[*pilot] = p.decide(&obs).to_vec();
                    }
                    learn::act(p.policy.mode, &mut world, &a.body, &state, &held[*pilot])?;
                }
            }
        }
        let s0 = std::time::Instant::now();
        assert!(world.step(DT)?.is_complete());
        stepping += s0.elapsed();
    }
    let _ = started;
    let judged: Vec<Judged> = watches
        .into_iter()
        .map(|w| {
            let (held, at, values) = w.done.unwrap_or((false, sc.seconds, String::new()));
            Judged {
                that: w.that,
                when: w.when,
                held,
                at,
                values,
            }
        })
        .collect();
    let verdict = if judged.iter().any(|j| !j.held) {
        Verdict::Fail
    } else if sc.review.is_some() {
        Verdict::Review
    } else {
        Verdict::Pass
    };
    let camera = match &sc.camera {
        Some(c) => (c.target, c.distance, c.height, c.follow),
        None => {
            // Everything that moves or stands, framed from its middle.
            let points: Vec<Vec3> = actors
                .iter()
                .map(|a| a.start)
                .chain(props.iter().map(|p| p.start))
                .collect();
            let n = points.len().max(1) as f32;
            let mid = points.iter().copied().sum::<Vec3>() / n;
            let spread = points
                .iter()
                .map(|p| p.distance(mid))
                .fold(0.0f32, f32::max);
            let follow = actors.len() == 1 && props.is_empty();
            ([mid.x, 0.9, mid.z], (spread * 2.2).max(5.0), 2.0, follow)
        }
    };
    Ok(Outcome {
        verdict,
        judged,
        recorder: rec,
        camera,
        step_ms: stepping.as_secs_f32() * 1000.0 / ticks.max(1) as f32,
    })
}
