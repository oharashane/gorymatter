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
use lab::world::{DT, floor};

use crate::brain::{self, Brain, Mode, standing};
use crate::expr::{Expr, Measure, When};
use crate::rope::{Anchor, Rope};
use crate::scenario::{Checked, model_path, policy_path};
use crate::vehicle;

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

enum Drive<'a> {
    Limp,
    Stand(Target),
    Walk { pilot: usize, wish: Vec3 },
    Brain(Box<Brain<'a>>),
}

struct Actor<'a> {
    id: String,
    body: Body,
    drive: Drive<'a>,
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
    actors: &'a [Actor<'a>],
    props: &'a [Prop],
    vehicles: &'a [(String, vehicle::Built)],
    ropes: &'a [Rope],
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
        if let Some((_, v)) = self.vehicles.iter().find(|(v, _)| v == id) {
            return self
                .world
                .body(v.chassis)
                .map(|b| Vec3::from(b.position()))
                .unwrap_or(Vec3::NAN);
        }
        Vec3::NAN
    }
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
                "belly" => (s.rot[h::CHEST] * Vec3::Z).y,
                "side" => (s.rot[h::PELVIS] * Vec3::X).y,
                "head" => s.pos[h::HEAD].y,
                "speed" => s.vel[h::PELVIS].length(),
                "travelled" => (p - a.start).with_y(0.0).length(),
                "standing" => standing(&s, a.head_up) as u8 as f32,
                "mode" | "falls" | "ups" | "lay" => match &a.drive {
                    Drive::Brain(b) => match q {
                        "mode" => b.code(),
                        "falls" => b.falls as f32,
                        // Back 0, front 1, side 2; none before its first get-up.
                        "lay" => b.lay.map_or(f32::NAN, |l| l as u8 as f32),
                        _ => b.ups as f32,
                    },
                    _ => f32::NAN,
                },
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
        if let Some((_, v)) = self.vehicles.iter().find(|(v, _)| v == id) {
            return v.get(self.world, q);
        }
        if let Some(r) = self.ropes.iter().find(|r| r.id == id) {
            return r.get(self.world, q);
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

/// What `--trace` prints while a scenario runs: the quantities (an expression whose leaves
/// are them) every so many seconds.
pub struct Trace {
    pub of: Expr,
    pub every: f32,
}

pub fn run(
    checked: &Checked,
    trace: Option<&Trace>,
) -> Result<Outcome, Box<dyn std::error::Error>> {
    let sc = &checked.scenario;
    let root = repo_root();
    let mut world = vehicle::new_world(2)?;
    let mut rec = Recorder::new(DT * STRIDE as f32, 0.002);
    let mut ground = Vec::new();
    if sc.floor {
        ground.push(floor(&mut world)?);
    }
    // Vehicles, each its own collision group so its panels and chassis ignore each other.
    let mut vehicles: Vec<(String, vehicle::Built)> = Vec::new();
    for (i, v) in sc.vehicles.iter().enumerate() {
        let file =
            vehicle::load(&root.join(vehicle::model_path(&v.model))).map_err(|e| e.join("; "))?;
        let built = vehicle::spawn(
            &mut world,
            &mut rec,
            &file,
            1 + i as u32,
            Vec3::from(v.at),
            v.heading,
            v.rider,
        )?;
        rec.caption(0.0, format!("{}: {}", v.id, file.name));
        vehicles.push((v.id.clone(), built));
    }
    // Policies first, so the pilots can borrow them for the run.
    let mut policies: Vec<Policy> = Vec::new();
    for b in &sc.bodies {
        if b.drive != "limp" && b.drive != "stand" && b.drive != "brain" {
            policies.push(Policy::load(&root.join(policy_path(&b.model, &b.drive)))?);
        }
    }
    // A brain's skills, each policy file loaded once however many bodies share it.
    let mut skill_files: Vec<std::path::PathBuf> = Vec::new();
    let mut skill_policies: Vec<Policy> = Vec::new();
    // The bodies' brains in order, then the brain each cut of a brain's body takes up.
    let mut brain_skills: Vec<brain::Skills<usize>> = Vec::new();
    let brained = |id: &str| sc.bodies.iter().any(|b| b.id == id && b.drive == "brain");
    let models = sc
        .bodies
        .iter()
        .filter(|b| b.drive == "brain")
        .map(|b| b.model.as_str())
        .chain(sc.actions.iter().filter_map(|a| match (&a.cut, &a.into) {
            (Some(id), Some(into)) if brained(id) => Some(into.as_str()),
            _ => None,
        }));
    for model in models {
        let (_, paths) = brain::load(&root, model)?;
        brain_skills.push(paths.map(|p| {
            skill_files.iter().position(|f| *f == p).unwrap_or_else(|| {
                skill_files.push(p);
                skill_files.len() - 1
            })
        }));
    }
    for f in &skill_files {
        skill_policies.push(Policy::load(f)?);
    }
    let sides: Vec<Option<brain::Side<'_>>> = brain_skills
        .iter()
        .map(|k| {
            k.side
                .zip(k.feet)
                .map(|(s, f)| {
                    brain::Side::new(
                        &skill_policies[s],
                        &skill_policies[f[3]],
                        &skill_policies[f[4]],
                    )
                })
                .transpose()
        })
        .collect::<Result<_, _>>()?;
    let mut next_brain = 0;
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
            "brain" => {
                let w = b.walk.unwrap_or(b.heading).to_radians();
                let skills = brain_skills[next_brain].map(|k| &skill_policies[k]);
                let mode = b
                    .mode
                    .as_deref()
                    .and_then(Mode::parse)
                    .unwrap_or(skills.first());
                let side = sides[next_brain].as_ref();
                next_brain += 1;
                rec.caption(0.0, format!("{}: {}", b.id, mode.word()));
                Drive::Brain(Box::new(Brain::new(
                    skills,
                    side,
                    mode,
                    Vec3::new(w.sin(), 0.0, w.cos()),
                )))
            }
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
    // Props after the vehicles and bodies: the page's camera follows the first thing
    // recorded.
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
    // Limp, and a brain that starts crawling: it starts on the floor, motors off.
    let lying = |d: &Drive| match d {
        Drive::Limp => true,
        Drive::Brain(b) => b.want == Mode::Crawl,
        _ => false,
    };
    for a in &actors {
        if lying(&a.drive) {
            if let Ok(mut r) = world.ragdoll_mut(a.body.id) {
                r.stop_motors();
            }
        }
    }
    for _ in 0..SETTLE_TICKS {
        for (a, t) in actors.iter().zip(stands.iter_mut()) {
            if !lying(&a.drive) {
                let state = control::tick(&mut world, &a.body, t);
                t.support = control::feet_centre(&state, true, true);
            }
        }
        assert!(world.step(DT)?.is_complete());
    }
    for a in actors.iter_mut() {
        a.start = State::read(&world, &a.body).pos[h::PELVIS];
    }
    // Ropes, tied now that everything has settled.
    let mut ropes: Vec<Rope> = Vec::new();
    for r in &sc.ropes {
        let anchor = |name: &str, at: [f32; 3]| -> Anchor {
            let at = Vec3::from(at);
            if name == "world" {
                return Anchor::World(at);
            }
            if let Some(a) = actors.iter().find(|a| a.id == name) {
                return Anchor::On(a.body.parts[h::CHEST], at);
            }
            if let Some((_, v)) = vehicles.iter().find(|(v, _)| v == name) {
                return Anchor::On(v.chassis, at);
            }
            let p = props
                .iter()
                .find(|p| p.id == name)
                .expect("a checked rope end");
            Anchor::On(p.body, at)
        };
        let ends = [anchor(&r.from, r.from_at), anchor(&r.to, r.to_at)];
        ropes.push(Rope::tie(
            &mut world, &mut rec, &r.id, ends, r.length, r.breaks, r.pull,
        )?);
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
    // Parts cut off, fallen free.
    let mut pieces: Vec<Body> = Vec::new();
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
                    .or_else(|| props.iter().find(|p| &p.id == id).map(|p| p.body))
                    .or_else(|| {
                        vehicles
                            .iter()
                            .find(|(v, _)| v == id)
                            .map(|(_, v)| v.chassis)
                    });
                if let Some(b) = target {
                    if let Ok(mut b) = world.body_mut(b) {
                        let _ = match a.point {
                            None => b.add_impulse(Vec3::from(imp).into()),
                            Some(local) => {
                                let p = Vec3::from(b.position())
                                    + Quat::from(b.rotation()) * Vec3::from(local);
                                b.add_impulse_at_point(
                                    Vec3::from(imp).into(),
                                    RVec3::new(p.x, p.y, p.z),
                                )
                            }
                        };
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
                    let w = heading.to_radians();
                    match &mut x.drive {
                        Drive::Walk { wish, .. } => *wish = Vec3::new(w.sin(), 0.0, w.cos()),
                        Drive::Brain(b) => b.wish = Vec3::new(w.sin(), 0.0, w.cos()),
                        _ => {}
                    }
                }
                rec.caption(t, format!("{id} turns to {heading:.0}°"));
            }
            if let (Some(id), Some(into)) = (&a.cut, &a.into) {
                let model = &sc
                    .bodies
                    .iter()
                    .find(|b| &b.id == id)
                    .expect("a checked cut")
                    .model;
                let lost = crate::scenario::cut_into(&root, model, into)?;
                let x = actors
                    .iter_mut()
                    .find(|x| &x.id == id)
                    .expect("a checked cut");
                let (body, fallen) = cut(&mut world, &mut rec, &x.body, into, &lost)?;
                pieces.extend(fallen);
                x.body = body;
                match &mut x.drive {
                    Drive::Brain(b) => {
                        let skills = brain_skills[next_brain].map(|k| &skill_policies[k]);
                        let side = sides[next_brain].as_ref();
                        next_brain += 1;
                        let want = if skills.has(b.want) {
                            b.want
                        } else {
                            skills.first()
                        };
                        let mut next = Brain::new(skills, side, want, b.wish);
                        next.falls = b.falls;
                        next.ups = b.ups;
                        next.down();
                        **b = next;
                    }
                    d => *d = Drive::Limp,
                }
                let names: Vec<&str> = lost
                    .iter()
                    .filter(|&&i| {
                        h::PARTS[i]
                            .parent
                            .is_none_or(|p| !lost.contains(&(p as usize)))
                    })
                    .map(|&i| h::PARTS[i].name)
                    .collect();
                rec.caption(t, format!("{id} loses its {}", names.join(" and ")));
            }
            if let (Some(id), Some(mode)) = (&a.switch, a.to.as_deref().and_then(Mode::parse)) {
                let mut taken = true;
                if let Some(x) = actors.iter_mut().find(|x| &x.id == id) {
                    if let Drive::Brain(b) = &mut x.drive {
                        taken = b.ask(mode);
                    }
                }
                rec.caption(
                    t,
                    if taken {
                        format!("{id}: asked to {}", mode.word())
                    } else {
                        format!("{id}: asked to {}, cannot", mode.word())
                    },
                );
            }
            if let Some(id) = &a.drive {
                if let Some((_, v)) = vehicles.iter_mut().find(|(v, _)| v == id) {
                    let mut input = v.input;
                    if a.throttle.is_some() || a.brake.is_some() {
                        v.cruise = None;
                    }
                    if let Some(k) = a.kmh {
                        v.cruise = Some(k / 3.6);
                    }
                    input.forward = a.throttle.unwrap_or(input.forward);
                    input.right = a.steer.unwrap_or(input.right);
                    input.brake = a.brake.unwrap_or(input.brake);
                    input.hand_brake = a.hand_brake.unwrap_or(input.hand_brake);
                    v.set_input(&mut world, input);
                    let mut said = Vec::new();
                    if let Some(k) = a.kmh {
                        said.push(format!("holds {k:.0} km/h"));
                    } else if input.forward != 0.0 {
                        said.push(format!("throttle {:.0}%", input.forward * 100.0));
                    }
                    if input.right != 0.0 {
                        said.push(format!(
                            "{} {:.0}% {}",
                            if v.rider.is_some() { "lean" } else { "steer" },
                            input.right.abs() * 100.0,
                            if input.right > 0.0 { "right" } else { "left" }
                        ));
                    }
                    if input.brake > 0.0 {
                        said.push(format!("brake {:.0}%", input.brake * 100.0));
                    }
                    if input.hand_brake > 0.0 {
                        said.push("hand brake".into());
                    }
                    if said.is_empty() {
                        said.push("off the pedals".into());
                    }
                    rec.caption(t, format!("{id}: {}", said.join(", ")));
                }
            }
            if let (Some(id), Some(speed)) = (&a.winch, a.speed) {
                if let Some(r) = ropes.iter_mut().find(|r| &r.id == id) {
                    r.speed = speed;
                }
                rec.caption(
                    t,
                    match speed {
                        s if s < 0.0 => format!("{id}: winch reels in at {:.2} m/s", -s),
                        s if s > 0.0 => format!("{id}: winch pays out at {s:.2} m/s"),
                        _ => format!("{id}: winch stops"),
                    },
                );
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
                vehicles: &vehicles,
                ropes: &ropes,
                time: t,
            };
            if let Some(tr) = trace {
                let every = (tr.every / DT).round().max(1.0) as usize;
                if tick.is_multiple_of(every) {
                    println!("    {t:6.2} s  {}", tr.of.values(&m));
                }
            }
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
            for (_, v) in &vehicles {
                v.pose_wheels(&world, &mut rec);
            }
            for r in &ropes {
                r.pose(&world, &mut rec);
            }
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
                Drive::Brain(b) => {
                    if let Some(said) = b.tick(&mut world, &a.body, &state, &ground, a.head_up)? {
                        rec.caption(t, format!("{}: {said}", a.id));
                    }
                }
            }
        }
        for r in ropes.iter_mut() {
            r.before_step(&mut world);
        }
        for (_, v) in vehicles.iter_mut() {
            v.ride(&mut world);
            // (a hinge with a motor turned toward its angle, D-133)
            v.tend_motors(&mut world);
        }
        // Speeds before the step, for a crash's caption: after it the vehicle has stopped.
        let speeds: Vec<f32> = vehicles.iter().map(|(_, v)| v.get(&world, "kmh")).collect();
        let s0 = std::time::Instant::now();
        assert!(world.step(DT)?.is_complete());
        stepping += s0.elapsed();
        for r in ropes.iter_mut() {
            if let Some(tension) = r.after_step(&mut world) {
                rec.caption(
                    t + DT,
                    format!("{}: snaps at {:.1} kN", r.id, tension / 1000.0),
                );
            }
        }
        for ((id, v), speed) in vehicles.iter_mut().zip(&speeds) {
            for (panel, why) in v.break_welds(&mut world) {
                rec.caption(
                    t + DT,
                    format!("{id}: {panel} torn off ({why}, at {speed:.0} km/h)"),
                );
            }
        }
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
                .chain(vehicles.iter().map(|(_, v)| v.start))
                .collect();
            let n = points.len().max(1) as f32;
            let mid = points.iter().copied().sum::<Vec3>() / n;
            let spread = points
                .iter()
                .map(|p| p.distance(mid))
                .fold(0.0f32, f32::max);
            // One thing that moves: followed, from close by, wherever it goes.
            let mover = actors
                .first()
                .map(|a| a.start)
                .or(vehicles.first().map(|(_, v)| v.start));
            match mover {
                Some(m) if actors.len() + vehicles.len() == 1 => ([m.x, 0.9, m.z], 7.0, 2.5, true),
                _ => ([mid.x, 0.9, mid.z], (spread * 2.2).max(5.0), 2.0, false),
            }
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

/// A body cut into the model `into` (`lost` its newly cut parts): rebuilt in the pose it is
/// in, moving as it moved, motors off; each piece cut off (a lost part whose parent stays,
/// with the lost parts below it) falls free as a ragdoll of its own, the rest of its skeleton
/// there but cut as a cut part is (no mesh, colliding with nothing, a hundredth the mass), so
/// a leg keeps its knee. The recording carries on with the new bodies.
pub fn cut(
    world: &mut PhysicsWorld,
    rec: &mut Recorder,
    old: &Body,
    into: &str,
    lost: &[usize],
) -> Result<(Body, Vec<Body>), Box<dyn std::error::Error>> {
    let pose = world.ragdoll(old.id)?.pose();
    let mut moving = Vec::with_capacity(old.parts.len());
    for &p in &old.parts {
        let b = world.body(p)?;
        moving.push((
            Vec3::from(b.linear_velocity()),
            Vec3::from(b.angular_velocity()),
        ));
    }
    world.remove_ragdoll(old.id)?;
    let set_moving = |world: &mut PhysicsWorld, body: &Body| {
        for (&p, (v, w)) in body.parts.iter().zip(&moving) {
            if let Ok(mut b) = world.body_mut(p) {
                let _ = b.set_linear_velocity((*v).into());
                let _ = b.set_angular_velocity((*w).into());
            }
        }
    };
    let spec = h::Spec::from_name(&model_path(into))?;
    let settings = h::settings_for(&spec, 1.0, true);
    let body = h::spawn_posed(world, spec, &settings, &pose)?;
    set_moving(world, &body);
    let parent = |i: usize| h::PARTS[i].parent.map(|p| p as usize);
    let below = |mut i: usize, top: usize| loop {
        if i == top {
            return true;
        }
        match parent(i) {
            Some(p) => i = p,
            None => return false,
        }
    };
    let mut fallen = Vec::new();
    for &top in lost
        .iter()
        .filter(|&&i| parent(i).is_none_or(|p| !lost.contains(&p)))
    {
        let piece: Vec<usize> = lost.iter().copied().filter(|&i| below(i, top)).collect();
        let mut rest = (*old.spec).clone();
        for (i, p) in rest.parts.iter_mut().enumerate() {
            if !piece.contains(&i) && !p.cut {
                p.cut = true;
                p.mesh = None;
                p.mass_fraction *= h::CUT_SHARE;
                p.strength *= h::CUT_SHARE;
            }
        }
        let settings = h::settings_for(&rest, 1.0, true);
        let b = h::spawn_posed(world, Arc::new(rest), &settings, &pose)?;
        set_moving(world, &b);
        for &i in &piece {
            rec.rebind(old.parts[i], b.parts[i]);
        }
        fallen.push(b);
    }
    for (i, (&from, &to)) in old.parts.iter().zip(&body.parts).enumerate() {
        if !lost.contains(&i) {
            rec.rebind(from, to);
        }
    }
    Ok((body, fallen))
}
