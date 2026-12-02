//! The beam cars in the game, the v3 jeep (D-39) and the v4 (D-46): cars of points and beams
//! (`gmat::beam`), stepped by their own solver before Jolt's step each tick, drawn on the page
//! as one mesh whose points go with each snapshot (as a sheet's do, D-32), their wheels and the
//! seat the camera rides posed by hand.

use glam::{Quat, Vec3};
use gmat::beam::{self, BeamBody, Controls};
use gmat::vehicle::{self, LIMITER_BAND};
use oxijolt::{BodySettings, Shape};
use serde_json::{Value, json};

use crate::{
    CAR_BOOM, DT, ENGINE_DRAG, Game, HEIGHT, Input, Mode, PLAYER_MASS, RADIUS, REAR_BRAKE,
    REAR_GRIP, REVERSE_BELOW, STEER_FADE, STEER_TIME, Vis, presses, shift_by_hand, strained, v3,
};

/// A crash sounds when its frame's speed changes by more than this in a tick (m/s), and not
/// again for `BANG_COOL` ticks (as the other cars' do).
const BANG: f32 = 1.2;
const BANG_COOL: u32 = 20;
/// Its seats as drawn, in its frame from each seat's point: the cushion and the back (middle,
/// half sizes).
const CUSHION: (Vec3, Vec3) = (Vec3::new(0.0, -0.15, 0.0), Vec3::new(0.22, 0.05, 0.22));
const SEAT_BACK: (Vec3, Vec3) = (Vec3::new(0.0, 0.14, -0.22), Vec3::new(0.22, 0.26, 0.04));

/// Where the seat's anchor (the camera's, and your hips') stands above the left seat's point:
/// as the jeep's seat body stands, its middle 0.35 m over the cushion.
pub(crate) const ANCHOR: Vec3 = Vec3::new(0.0, 0.25, 0.0);

pub(crate) struct BeamCar {
    pub body: BeamBody,
    pub model: &'static str,
    /// Its mesh, its wheels and the seat's anchor (objects).
    pub obj: usize,
    pub wheels: Vec<usize>,
    pub seat: usize,
    pub driver: Option<u32>,
    pub steer: f32,
    /// Its seats drawn (an object each, posed on its seat's point), and the points.
    pub seats: Vec<(usize, u32)>,
    /// The frame's velocity last tick and the ticks until a crash sounds again.
    pub last_vel: Vec3,
    pub bang_cool: u32,
    /// Sent off by a demo: nobody in it, its brakes stay off until this tick.
    pub coast_until: u64,
    /// The gear its driver's paddles ask for (D-22), and the gear it fell out of in a missed
    /// shift, out of gear until a paddle off the gas (D-93).
    pub want: i32,
    pub missed: Option<i32>,
    /// Its fuse (D-47): `FUSE` and more once a gear dropped far past its red line has lit it.
    pub strain: f32,
    /// Its engine's heat (D-188's fourth addition, `overheat`).
    pub heat: crate::overheat::Heat,
    /// Its engine: off, running, stalled or on its starter (D-96).
    pub ign: crate::ignition::Ignition,
    /// Cleared away as a wreck (D-130's addition): out of the world, parked at `PARKED`, not
    /// stepped and not drawn, until the lot or the dealership makes it new (`reset_beam`); and
    /// how many times it has been made new, which its wreck's clock goes by.
    pub gone: bool,
    pub life: u32,
    /// Its paint, a colour of its own ("#rrggbb", D-156) on its olive body, or none: its own
    /// olive.
    pub paint: Option<String>,
    /// Its rest, and asleep: not stepped (D-168's additions).
    pub rest: BeamRest,
}

/// A beam car's sleep (D-168's additions; the owner, 2026-11-14: "a sleep of their own for the
/// beam jeeps, im not ready to get rid of them completely yet"). Its own solver stepped the two
/// parked jeeps every tick for nothing (1.27 ms a step of the idle town's 8.4). At rest and with
/// nobody in it, it is not stepped (`asleep`): nobody in it or on it and nothing holding it for
/// `sleep::WAIT` s, and no point of it gone `sleep::STAYED` m in the last `sleep::CALM` s (its points
/// tremble in place at up to 0.17 m/s, so it is where they go that counts, not how fast), its points
/// are stopped where they are. Anything that would move it wakes it before it acts, as a Jolt
/// vehicle's sleep does (`sleep.rs`): a push on a point (a round, a blast, a wheel's press, the
/// grapple: a point moving again), the wand's hold, a beam torn, someone getting in or onto it,
/// a player walking within `sleep::ON_FOOT` m, an awake body within `sleep::NEAR` m of its box
/// and a quarter second of its own speed, another beam car under way near it, and the ground
/// under a wheel gone or moved. Asleep it is not part of the beam cars' step: nothing meets it
/// and it meets nothing, which is why all of that wakes it first.
#[derive(Default)]
pub struct BeamRest {
    pub asleep: bool,
    /// Ticks with nobody in it and nothing holding it.
    still: u32,
    /// Its points as they were at a tick: none has gone further since.
    anchor: Option<(Vec<Vec3>, u64)>,
    /// As it fell asleep: its box (low, high), its beams torn, each wheel's ground (what it
    /// stood on, how far down) and the next tick that is looked at again.
    lo: Vec3,
    hi: Vec3,
    broken: u32,
    ground: Vec<Option<(oxijolt::BodyId, f32)>>,
    look: u64,
    /// For a measure: times put to sleep and woken.
    pub put: u32,
    pub woke: u32,
}

/// A sleeping beam car's wheels' ground is looked at every this many ticks; a wheel's ground this
/// much nearer or farther (m) has moved.
const BEAM_GROUND_EVERY: u64 = 15;
const BEAM_GROUND_MOVED: f32 = 0.002;

/// Where a beam car cleared away is kept, out of everything's reach (m).
const PARKED: Vec3 = Vec3::new(0.0, -2000.0, 0.0);

/// The beam cars' models, by the name the lot, the shop and the page know them by.
pub(crate) const BEAM_MODELS: [&str; 2] = ["jeep3", "jeep4"];

/// A beam car of `model` at `at` facing `heading` (radians), shifted by hand as the other cars
/// are (the v3 jeep for a name it does not know), and set up as every car in the game is
/// (D-26, D-60): its rear tyres gripping across `REAR_GRIP` times its front ones and its rear
/// brakes `REAR_BRAKE` of its front ones, so a turn ends in the front running wide. Without
/// them its axles were matched (each tyre's grip a share of its load, the same curve front and
/// rear): lifting off or braking in a turn at 100 km/h spun the v4 jeep.
pub(crate) fn build_beam(model: &str, at: Vec3, heading: f32) -> BeamBody {
    let mut body = match model {
        "jeep4" => beam::jeep4(at, heading),
        _ => beam::jeep3(at, heading),
    };
    body.manual = true;
    // (its wheels stand on everything but flesh, which a tyre presses softly instead, D-93)
    body.wheel_layers = vec![
        oxijolt::ObjectLayer::NON_MOVING,
        oxijolt::ObjectLayer::MOVING,
        vehicle::PANEL,
        vehicle::CABIN,
    ];
    if !beam::old_handling() {
        for w in body.wheels.iter_mut().filter(|w| !w.steers) {
            w.across = REAR_GRIP;
        }
        body.drive.rear_brake = REAR_BRAKE;
    }
    body
}

/// What a beam car's colour `name` is drawn in, in `paint` (a colour of its own, D-156) if it has
/// one: its body, the olive, takes it.
fn painted(name: &str, paint: Option<&str>) -> Value {
    match (name, paint) {
        ("olive", Some(h)) => json!({ "hex": h }),
        _ => colour_of(name),
    }
}

pub(crate) fn colour_of(name: &str) -> Value {
    match name {
        "glass" => json!({"p": vehicle::colour("glass"), "glass": true}),
        // (its lamps, D-64: lit while it is driven; the page knows whose by the object)
        "lamp_head" => json!({"lamp": "head"}),
        "lamp_tail" => json!({"lamp": "tail"}),
        n => json!({"p": vehicle::colour(n)}),
    }
}

impl Game {
    /// Its tyres' grip shared between along and across, as a beam car's always has been, unless
    /// the world's shared grip is at none (D-110's 2026-11-06 addition).
    fn beam_tyres(&self, body: &mut BeamBody) {
        let shared = self.settings.get(crate::settings::K::SharedGrip) >= 1.0;
        for w in body.wheels.iter_mut() {
            w.shared = shared;
        }
    }

    pub(crate) fn spawn_beam(&mut self, model: &'static str, at: Vec3, heading: f32) -> usize {
        self.spawn_beam_painted(model, at, heading, None)
    }

    /// `spawn_beam` in `paint` (D-156: a colour of its own, as the terminals build a car in; none,
    /// its own olive).
    pub(crate) fn spawn_beam_painted(
        &mut self,
        model: &'static str,
        at: Vec3,
        heading: f32,
        paint: Option<String>,
    ) -> usize {
        let paint = paint.as_deref().and_then(crate::shop::clean_paint);
        // (left in neutral)
        let mut body = build_beam(model, at, heading);
        self.beam_tyres(&mut body);
        // (its own points and its lamps' after them, D-64)
        let drawn = body.drawn(&body.shape);
        let pts: Vec<f32> = drawn
            .iter()
            .flat_map(|p| [p.x, p.y, p.z])
            .map(|x| (x * 1000.0).round() / 1000.0)
            .collect();
        // one drawn part for each colour: its triangles, over the points they share
        let mut parts = Vec::new();
        for (c, name) in body.colours.iter().enumerate() {
            let idx: Vec<u32> = body
                .faces
                .iter()
                .chain(&body.decals)
                .filter(|f| f.colour as usize == c)
                .flat_map(|f| f.n)
                .collect();
            let rods: Vec<Value> = body
                .rods
                .iter()
                .filter(|r| r.colour as usize == c)
                .map(|r| json!([r.a, r.b, r.r]))
                .collect();
            if !idx.is_empty() {
                let mut colour = painted(name, paint.as_deref());
                colour["pts"] = json!(pts);
                colour["idx"] = json!(idx);
                parts.push(Vis {
                    kind: "beam",
                    dims: [drawn.len() as f32, 0.0, 0.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                });
            }
            if !rods.is_empty() {
                let mut colour = painted(name, paint.as_deref());
                colour["pts"] = json!(pts);
                colour["rods"] = json!(rods);
                parts.push(Vis {
                    kind: "rods",
                    dims: [drawn.len() as f32, 0.0, 0.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                });
            }
        }
        let car = self.beams.len();
        let obj = self.add_obj(None, None, parts);
        self.objs[obj].mesh = Some(car);
        self.objs[obj].fixed = Some(body.frame());
        let wheels = (0..body.wheels.len())
            .map(|i| {
                let w = &body.wheels[i];
                let id = self.add_obj(
                    None,
                    None,
                    vec![Vis {
                        kind: "cyl",
                        dims: [w.width / 2.0, w.radius, 0.0],
                        at: Vec3::ZERO,
                        rot: Quat::IDENTITY,
                        colour: json!({"p": 6}),
                    }],
                );
                self.objs[id].fixed = Some(body.wheel_pose(i));
                id
            })
            .collect();
        let seat = self.add_obj(
            None,
            None,
            vec![Vis {
                kind: "box",
                dims: [0.2, 0.35, 0.15],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"p": 11, "hidden": true}),
            }],
        );
        let mut seats = Vec::new();
        for name in ["seatl", "seatr"] {
            let Some(&node) = body.names.get(name) else {
                continue;
            };
            let parts = [CUSHION, SEAT_BACK]
                .iter()
                .map(|&(at, half)| Vis {
                    kind: "box",
                    dims: half.into(),
                    at,
                    rot: Quat::IDENTITY,
                    colour: colour_of("dark"),
                })
                .collect();
            let id = self.add_obj(None, None, parts);
            seats.push((id, node));
        }
        let last_vel = body.velocity();
        self.beams.push(BeamCar {
            body,
            model,
            obj,
            wheels,
            seat,
            driver: None,
            steer: 0.0,
            seats,
            last_vel,
            bang_cool: 0,
            coast_until: 0,
            want: 1,
            missed: None,
            strain: 0.0,
            heat: crate::overheat::Heat::default(),
            // (parked in first with its engine off and its brakes on, D-96)
            ign: crate::ignition::Ignition::parked(),
            gone: false,
            life: 0,
            paint,
            rest: BeamRest::default(),
        });
        self.beams[car].body.set_gear(1);
        self.pose_beam(car);
        car
    }

    /// Beam car `car` made again, new, at `at` facing `heading` (radians): the same model, so
    /// the same points and beams, and the page's mesh of it stays as it is and takes the new
    /// points with the next snapshot. Not while someone drives it (the caller sees to that).
    pub(crate) fn reset_beam(&mut self, car: usize, at: Vec3, heading: f32) {
        // (its passengers out first, D-82)
        self.riders_out(crate::seats::Car::Beam(car));
        // (one cleared away as a wreck comes back into the world and onto the pages, D-130's
        // addition: its objects as they were made, its points sent whole)
        if self.beams[car].gone {
            self.beams[car].gone = false;
            for o in self.beam_objs(car) {
                self.objs[o].alive = true;
                self.added.push(o);
                self.sheets_sent.remove(&o);
            }
        }
        self.beams[car].life += 1;
        let mut body = build_beam(self.beams[car].model, at, heading);
        self.beam_tyres(&mut body);
        self.beams[car].body = body;
        self.beams[car].rest = BeamRest::default();
        // (a new one, parked: in first, off, its brakes on, D-96)
        self.beams[car].body.set_gear(1);
        self.beams[car].want = 1;
        self.beams[car].ign = crate::ignition::Ignition::parked();
        self.beams[car].missed = None;
        self.beams[car].strain = 0.0;
        self.beams[car].heat = crate::overheat::Heat::default();
        self.beams[car].steer = 0.0;
        // (its jump to the bay is not a crash)
        self.beams[car].last_vel = self.beams[car].body.velocity();
        self.beams[car].coast_until = 0;
        self.beams[car].bang_cool = BANG_COOL;
        self.pose_beam(car);
        // (a wand's hold on the old one goes with it, D-43)
        for p in &mut self.players {
            if p.grip.as_ref().is_some_and(|g| g.0 == car) {
                p.grip = None;
            }
            if p.let_go.is_some_and(|g| g.0 == car) {
                p.let_go = None;
            }
        }
    }

    /// Beam car `car`'s body in `paint` (D-156: a colour of its own; none, its own olive), its
    /// mesh sent to the pages again in it.
    pub(crate) fn repaint_beam(&mut self, car: usize, paint: Option<String>) {
        let paint = paint.as_deref().and_then(crate::shop::clean_paint);
        let old = self.beams[car].paint.clone();
        if old == paint {
            return;
        }
        let olive = json!(vehicle::colour("olive"));
        let obj = self.beams[car].obj;
        for p in self.objs[obj].parts.iter_mut() {
            let body = (p.colour["p"] == olive && p.colour.get("glass").is_none())
                || old.as_deref().is_some_and(|h| p.colour["hex"] == h);
            let Some(c) = p.colour.as_object_mut().filter(|_| body) else {
                continue;
            };
            match &paint {
                Some(h) => {
                    c.remove("p");
                    c.insert("hex".into(), json!(h));
                }
                None => {
                    c.remove("hex");
                    c.insert("p".into(), olive.clone());
                }
            }
        }
        self.beams[car].paint = paint;
        if !self.beams[car].gone {
            self.added.push(obj);
            self.sheets_sent.remove(&obj);
        }
    }

    /// Every object beam car `car` is drawn with: its mesh, its wheels, the seat's anchor, its
    /// seats.
    fn beam_objs(&self, car: usize) -> Vec<usize> {
        let c = &self.beams[car];
        std::iter::once(c.obj)
            .chain(c.wheels.iter().copied())
            .chain(std::iter::once(c.seat))
            .chain(c.seats.iter().map(|s| s.0))
            .collect()
    }

    /// Beam car `car` cleared away as a wreck (D-130's addition, the owner: "wrecked beam jeeps
    /// should get cleaned up like the others"): nobody is in it or holds it (the tidying's look
    /// saw to that); it leaves the world and the pages as a Jolt wreck does, its slot kept for
    /// the lot's bay or the dealership to make it new.
    pub(crate) fn clear_beam(&mut self, car: usize) {
        self.riders_out(crate::seats::Car::Beam(car));
        let mut body = build_beam(self.beams[car].model, PARKED, 0.0);
        self.beam_tyres(&mut body);
        let c = &mut self.beams[car];
        c.body = body;
        c.body.set_gear(1);
        c.want = 1;
        c.ign = crate::ignition::Ignition::parked();
        c.missed = None;
        c.strain = 0.0;
        c.heat = crate::overheat::Heat::default();
        c.steer = 0.0;
        c.last_vel = Vec3::ZERO;
        c.gone = true;
        c.rest = BeamRest::default();
        for o in self.beam_objs(car) {
            self.sheets_sent.remove(&o);
            if self.objs[o].alive {
                self.objs[o].alive = false;
                self.removed.push(o);
            }
        }
        for p in &mut self.players {
            if p.grip.as_ref().is_some_and(|g| g.0 == car) {
                p.grip = None;
            }
            if p.let_go.is_some_and(|g| g.0 == car) {
                p.let_go = None;
            }
        }
    }

    fn seat_pose(&self, car: usize) -> (Vec3, Quat) {
        let b = &self.beams[car].body;
        let (_, r) = b.frame();
        (b.at("seatl") + r * ANCHOR, r)
    }

    fn pose_beam(&mut self, car: usize) {
        let frame = self.beams[car].body.frame();
        let obj = self.beams[car].obj;
        self.objs[obj].fixed = Some(frame);
        for i in 0..self.beams[car].wheels.len() {
            let w = self.beams[car].wheels[i];
            self.objs[w].fixed = Some(self.beams[car].body.wheel_pose(i));
        }
        let seat = self.beams[car].seat;
        self.objs[seat].fixed = Some(self.seat_pose(car));
        let (_, r) = frame;
        for k in 0..self.beams[car].seats.len() {
            let (id, node) = self.beams[car].seats[k];
            let at = self.beams[car].body.nodes[node as usize].x;
            self.objs[id].fixed = Some((at, r));
        }
    }

    /// Every beam car's tick together, before Jolt's (so they crumple into each other):
    /// parked ones with their brakes on (unless a demo has just sent them off). A crash sounds; players on foot are pushed out of
    /// them, and thrown by one that hits them.
    pub(crate) fn step_beams(&mut self) {
        if self.beams.is_empty() {
            return;
        }
        let tick = self.tick;
        for c in &mut self.beams {
            // (parked by the world; one somebody has driven is driven as nobody pressing
            // anything drives it, `engines_before`, D-96)
            if c.driver.is_none() && c.ign.parked {
                c.body.set_controls(if tick >= c.coast_until {
                    Controls {
                        brake: 1.0,
                        hand: 1.0,
                        ..Default::default()
                    }
                } else {
                    Controls::default()
                });
            }
        }
        // (the sleeping woken by what would move them, D-168's additions; none awake, none
        // stepped)
        self.beams_wake();
        if self.beams.iter().all(|c| c.gone || c.rest.asleep) {
            self.shove_walkers();
            return;
        }
        // what meets a beam car as a wall for the tick though it moves (D-71): every part of a
        // Jolt car (the rest of the car holds it) and a post held to the ground; anything
        // else loose answers with its own mass
        let mut held: std::collections::HashSet<oxijolt::BodyId> = self
            .vehs
            .iter()
            .flat_map(|v| {
                std::iter::once(v.built.chassis)
                    .chain(v.built.panels.iter().map(|p| p.body))
                    .chain(v.seat.as_ref().map(|s| s.body))
            })
            .collect();
        held.extend(
            self.posts
                .iter()
                .filter(|p| p.weld.is_some())
                .map(|p| p.body),
        );
        for c in &mut self.beams {
            c.body.held = held.clone();
        }
        {
            // (one cleared away is not stepped, D-130's addition; nor one asleep)
            let mut bodies: Vec<&mut BeamBody> = self
                .beams
                .iter_mut()
                .filter(|c| !c.gone && !c.rest.asleep)
                .map(|c| &mut c.body)
                .collect();
            if !bodies.is_empty() {
                beam::step_all(&mut bodies, &mut self.world, DT);
            }
        }
        for car in 0..self.beams.len() {
            if self.beams[car].gone || self.beams[car].rest.asleep {
                continue;
            }
            if self.beams[car].coast_until == self.tick {
                let b = &self.beams[car].body;
                println!(
                    "play: the beam demo's {} (car {car}) after 4 s: bent {:.2} m, {} beams torn, its engine at {:.0}%",
                    self.beams[car].model,
                    b.bent(),
                    b.broken,
                    b.engine() * 100.0
                );
            }
            self.pose_beam(car);
            let c = &mut self.beams[car];
            let v = c.body.velocity();
            let dv = (v - c.last_vel).length();
            c.last_vel = v;
            c.bang_cool = c.bang_cool.saturating_sub(1);
            if dv > BANG && dv.is_finite() && c.bang_cool == 0 {
                c.bang_cool = BANG_COOL;
                let at = c.body.frame().0;
                self.event("crash", at, json!({"dv": dv}));
            }
        }
        // (and those come to rest put to sleep, D-168's additions)
        self.beams_rest();
        self.shove_walkers();
    }

    /// Whether anyone is in beam car `car` or holds it: its driver, a rider, a wand's hold, or a
    /// demo's send-off.
    fn beam_used(&self, car: usize) -> bool {
        let c = &self.beams[car];
        c.driver.is_some()
            || !c.body.pulls.is_empty()
            || c.coast_until > self.tick
            || self
                .riders
                .iter()
                .any(|r| r.car == crate::seats::Car::Beam(car))
            || self
                .players
                .iter()
                .any(|p| p.grip.as_ref().is_some_and(|g| g.0 == car))
    }

    /// What each of beam car `car`'s wheels stands on now: the body, and how far down its centre
    /// (as its own look casts, its radius and 0.35 m below it).
    fn beam_ground(&self, car: usize) -> Vec<Option<(oxijolt::BodyId, f32)>> {
        let b = &self.beams[car].body;
        let (_, r) = b.frame();
        let down = r * Vec3::NEG_Y;
        let layers = &b.wheel_layers;
        (0..b.wheels.len())
            .map(|i| {
                let (c, _, _) = b.wheel_axes(i);
                let reach = b.wheels[i].radius + 0.35;
                let ray = oxijolt::RayCast::new(
                    oxijolt::RVec3::new(c.x, c.y, c.z),
                    (down * reach).into(),
                );
                self.world
                    .cast_ray(&ray, &oxijolt::QueryFilter::new().object_layers(layers))
                    .ok()
                    .flatten()
                    .map(|h| (h.body, h.fraction * reach))
            })
            .collect()
    }

    /// The sleeping beam cars woken by what would move them (`BeamRest`), before the step.
    fn beams_wake(&mut self) {
        use crate::sleep::{NEAR, ON_FOOT, REST_UNDER};
        let tick = self.tick;
        for car in 0..self.beams.len() {
            if self.beams[car].gone || !self.beams[car].rest.asleep {
                continue;
            }
            let (lo, hi) = (self.beams[car].rest.lo, self.beams[car].rest.hi);
            let gap = |p: Vec3| (lo - p).max(p - hi).max(Vec3::ZERO).length();
            let gap_box = |a: Vec3, b: Vec3| (lo - b).max(a - hi).max(Vec3::ZERO).length();
            let c = &self.beams[car];
            // (someone in it or holding it; a point pushed, or a beam torn)
            let mut why = self.beam_used(car)
                || c.body.broken != c.rest.broken
                || c.body.nodes.iter().any(|n| n.v != Vec3::ZERO);
            // (a player walking near it, or standing on it)
            why = why
                || self.players.iter().any(|p| {
                    p.mode == Mode::Walk
                        && p.character
                            .and_then(|ch| self.world.character(ch).ok())
                            .is_some_and(|ch| {
                                let feet = Vec3::from(ch.position());
                                let moving = Vec3::from(ch.linear_velocity()).length() > REST_UNDER;
                                (moving && gap(feet).min(gap(feet + Vec3::Y)) < ON_FOOT)
                                    || gap(feet) < 0.3
                            })
                });
            // (an awake body near it, or coming at it)
            if !why {
                let m = Vec3::splat(crate::sleep::GATE);
                let near = self.world.movable_bounds_in(
                    oxijolt::RVec3::new(lo.x - m.x, lo.y - m.y, lo.z - m.z),
                    oxijolt::RVec3::new(hi.x + m.x, hi.y + m.y, hi.z + m.z),
                );
                why = near.iter().any(|(id, a, b)| {
                    self.world.body(*id).is_ok_and(|x| {
                        let speed = Vec3::from(x.linear_velocity()).length();
                        x.is_active()
                            && !x.is_sensor()
                            && gap_box(
                                Vec3::new(a.x as f32, a.y as f32, a.z as f32),
                                Vec3::new(b.x as f32, b.y as f32, b.z as f32),
                            ) < NEAR + speed * crate::sleep::LOOK
                    })
                });
            }
            // (another beam car under way coming near)
            if !why {
                why = (0..self.beams.len()).any(|o| {
                    let d = &self.beams[o];
                    if o == car || d.gone || d.rest.asleep {
                        return false;
                    }
                    let v = d.body.velocity();
                    let (a, b) = d.body.bounds(0.0);
                    let on = v * crate::sleep::CAR_LOOK;
                    gap_box(a.min(a + on), b.max(b + on)) < crate::sleep::CAR_NEAR
                });
            }
            // (the ground under a wheel gone or moved)
            if !why && tick >= self.beams[car].rest.look {
                let now = self.beam_ground(car);
                let r = &mut self.beams[car].rest;
                r.look = tick + BEAM_GROUND_EVERY;
                why = r.ground.len() != now.len()
                    || r.ground.iter().zip(&now).any(|(a, b)| match (a, b) {
                        (Some(a), Some(b)) => a.0 != b.0 || (a.1 - b.1).abs() > BEAM_GROUND_MOVED,
                        (None, None) => false,
                        _ => true,
                    });
            }
            if why {
                let r = &mut self.beams[car].rest;
                r.asleep = false;
                r.still = 0;
                r.anchor = None;
                r.woke += 1;
            }
        }
    }

    /// Each awake beam car's rest after its step: nobody in it, nothing holding it, at rest the
    /// whole `sleep::WAIT` and no point gone anywhere in the last `sleep::CALM`: asleep, its points
    /// stopped where they are (`BeamRest`).
    fn beams_rest(&mut self) {
        #[cfg(test)]
        if self.sleep.beams_off {
            return;
        }
        use crate::sleep::{CALM, STAYED, WAIT};
        let tick = self.tick;
        let wait = (WAIT / DT) as u32;
        for car in 0..self.beams.len() {
            if self.beams[car].gone || self.beams[car].rest.asleep {
                continue;
            }
            // (at rest is going nowhere: a parked jeep's points tremble at up to 0.17 m/s and its
            // frame at up to 0.09, `beam_rest_probe`, while none goes a millimetre in a second)
            let used = self.beam_used(car);
            let c = &mut self.beams[car];
            if used {
                c.rest.still = 0;
                c.rest.anchor = None;
                continue;
            }
            c.rest.still += 1;
            let strayed = c.rest.anchor.as_ref().is_none_or(|(at, _)| {
                at.len() != c.body.nodes.len()
                    || at
                        .iter()
                        .zip(&c.body.nodes)
                        .any(|(a, n)| a.distance(n.x) > STAYED)
            });
            if strayed {
                c.rest.anchor = Some((c.body.nodes.iter().map(|n| n.x).collect(), tick));
                continue;
            }
            let since = c.rest.anchor.as_ref().map_or(tick, |a| a.1);
            if c.rest.still < wait || ((tick - since) as f32 * DT) < CALM {
                continue;
            }
            // asleep: its points stopped where they are, its wheels still
            for n in c.body.nodes.iter_mut() {
                n.v = Vec3::ZERO;
            }
            for w in c.body.wheels.iter_mut() {
                w.spin = 0.0;
            }
            let (lo, hi) = c.body.bounds(0.0);
            let broken = c.body.broken;
            let ground = self.beam_ground(car);
            let r = &mut self.beams[car].rest;
            r.asleep = true;
            r.lo = lo;
            r.hi = hi;
            r.broken = broken;
            r.ground = ground;
            r.look = tick + BEAM_GROUND_EVERY;
            r.put += 1;
        }
    }

    /// Players on foot pushed out of the beam cars; one a car closes on fast thrown, as the
    /// other cars throw you.
    fn shove_walkers(&mut self) {
        // (closing faster than `run_over_kills`, D-77: run down)
        let mut run_down = Vec::new();
        for k in 0..self.players.len() {
            if self.players[k].mode != Mode::Walk {
                continue;
            }
            let Some(cid) = self.players[k].character else {
                continue;
            };
            let Ok(c) = self.world.character(cid) else {
                continue;
            };
            let feet = Vec3::from(c.position());
            let mut push = Vec3::ZERO;
            let mut vel = self.players[k].vel;
            let mut thrown = false;
            let mut closing = 0.0f32;
            for car in self.beams.iter_mut().filter(|c| !c.gone) {
                let (a, b) = (
                    feet + push + Vec3::Y * RADIUS,
                    feet + push + Vec3::Y * (HEIGHT - RADIUS),
                );
                if let Some(s) = car.body.shove(a, b, RADIUS, PLAYER_MASS, vel, DT) {
                    push += s.push;
                    vel = s.vel;
                    thrown |= s.closing > 3.0;
                    closing = closing.max(s.closing);
                }
            }
            if closing > self.run_over_kills() {
                run_down.push((k, closing));
            }
            if push == Vec3::ZERO {
                continue;
            }
            if thrown {
                vel = vel * 1.1 + Vec3::Y * (2.0 + 0.15 * vel.length());
                self.players[k].flying = true;
            }
            self.players[k].vel = vel;
            self.players[k].ride_vel = Vec3::ZERO;
            self.players[k].aboard = None;
            self.players[k].floor = None;
            if let Ok(mut cm) = self.world.character_mut(cid) {
                let _ = cm.set_position(v3(feet + push));
                let _ = cm.set_linear_velocity(vel.into());
            }
        }
        for (k, closing) in run_down {
            println!(
                "play: player {} run down at {:.0} km/h",
                self.players[k].id,
                closing * 3.6
            );
            if let Err(e) = self.kill(k, crate::stats::Cause::Car) {
                eprintln!("play: run down: {e}");
            }
        }
    }

    /// How well a beam car's engine runs, for the page (its smoke).
    pub(crate) fn beam_engine(&self, car: usize) -> f32 {
        (self.beams[car].body.engine() * 100.0).round() / 100.0
    }

    /// The objects its body is drawn with, its wheels left out (for its engine's rumble on the
    /// page, D-96): its mesh, its seats and the seat the camera rides.
    pub(crate) fn beam_body_objs(&self, car: usize) -> Vec<usize> {
        let c = &self.beams[car];
        std::iter::once(c.obj)
            .chain(c.seats.iter().map(|s| s.0))
            .chain(std::iter::once(c.seat))
            .collect()
    }

    pub(crate) fn enter_beam(&mut self, k: usize, car: usize) {
        if let Some(c) = self.players[k].character.take() {
            let _ = self.world.remove_character(c);
        }
        let id = self.players[k].id;
        self.beams[car].driver = Some(id);
        self.beams[car].steer = 0.0;
        // in the gear it was left in, its engine as it was, as the other cars (D-96)
        self.beams[car].want = self.beams[car].body.gear;
        self.beams[car].missed = None;
        self.beams[car].ign.parked = false;
        self.players[k].held = None;
        self.players[k].grip = None;
        self.players[k].eye = Some(self.beams[car].seat);
        self.players[k].mode = Mode::Beam { car };
    }

    /// Out on your feet beside it, on its left.
    pub(crate) fn exit_beam(&mut self, k: usize) {
        self.exit_beam_at(k, None);
    }

    /// Out on your feet at `feet` (where a path out stood you, D-193), or beside it on its left.
    pub(crate) fn exit_beam_at(&mut self, k: usize, feet: Option<Vec3>) {
        let Mode::Beam { car } = self.players[k].mode else {
            return;
        };
        let (p, r) = self.beams[car].body.frame();
        let b = p + r * Vec3::new(1.5, 0.0, 0.0);
        let feet = feet.unwrap_or_else(|| b.with_y(self.floor_at(b.x, b.z, b.y + 1.5) + 0.2));
        // (left as it is, its engine running or not, in its gear, D-96)
        self.beams[car].driver = None;
        self.beams[car].ign.parked = false;
        self.players[k].character = self.make_character(feet);
        self.players[k].vel = Vec3::ZERO;
        self.players[k].ride_vel = Vec3::ZERO;
        self.players[k].aboard = None;
        self.players[k].floor = None;
        self.players[k].mode = Mode::Walk;
        self.players[k].eye = None;
        self.hold_hop(k);
    }

    /// The driver's keys, as the other cars': W the gas and S the brake, the paddles the gear
    /// (neutral revs, reverse backs); the wheel turns over `STEER_TIME`, less the faster it
    /// goes (D-22).
    pub(crate) fn drive_beam(&mut self, k: usize, car: usize) {
        let input: Input = self.players[k].input;
        self.drive_beam_with(Some(k), car, input);
    }

    /// One tick of beam car `car` driven by player `k`'s keys, or with nobody in it (`None`:
    /// nothing pressed, D-96) once someone has driven it.
    pub(crate) fn drive_beam_with(&mut self, k: Option<usize>, car: usize, input: Input) {
        let (ups, downs) = match k {
            Some(k) => presses(&mut self.players[k], input),
            None => (0, 0),
        };
        let (stall_share, _, second_from) = self.stall_settings();
        let wheel_revs = self.turned_revs(crate::seats::Car::Beam(car), self.beams[car].body.gear);
        let speed = self.beams[car].body.forward_speed();
        let downhill = self.downhill(crate::seats::Car::Beam(car), speed);
        let c = &mut self.beams[car];
        let running = c.ign.running();
        let f = input.f.clamp(-1.0, 1.0);
        // (with the engine off W does nothing, D-96)
        let (throttle, brake) = (if running { f.max(0.0) } else { 0.0 }, (-f).max(0.0));
        let was = c.body.gear;
        let top = c.body.drive.ratios.len() as i32;
        let redline = c.body.drive.redline;
        // (a gear down goes in whatever the revs, D-47, as in the other cars; and only off the
        // gas, or it grinds, D-85, and drops out into neutral until a paddle off it, D-93)
        let (gear, grind) = shift_by_hand(
            &mut c.want,
            &mut c.missed,
            was,
            ups,
            downs,
            throttle > 0.0,
            top,
            -1,
            |n| n >= 0 || speed.abs() < REVERSE_BELOW,
        );
        c.body.set_gear(gear);
        let reverse = gear < 0;
        let target = input.s.clamp(-1.0, 1.0) / (1.0 + speed.abs() / STEER_FADE);
        let most = DT / STEER_TIME;
        c.steer += (target - c.steer).clamp(-most, most);
        let hand = if input.hb { 1.0 } else { 0.0 };
        if !running {
            // The engine off, stalled or on its starter (D-96): nothing drives; in gear the
            // dead engine holds it, its compression through the gear braking all four wheels
            // evenly (D-26), in neutral it rolls free. On its starter in a high gear the
            // starter turns the wheels through the gear, as the engine would at its idle.
            let d = &c.body.drive;
            let lurching = c.ign.lurching();
            let held = if gear != 0 && !lurching {
                crate::ignition::hold(
                    d.torque,
                    wheel_revs,
                    redline,
                    c.body.ratio_of(gear),
                    4.0,
                    d.brake,
                )
            } else {
                0.0
            };
            // (its engine gives three quarters of its most at its idle, `BeamBody::torque`)
            let starter = if lurching {
                crate::ignition::STARTER / 0.75
            } else {
                0.0
            };
            c.body.set_controls(Controls {
                throttle: starter,
                brake: brake.max(held),
                hand,
                steer: -c.steer,
                reverse,
            });
            // (a lit fuse still burns down, D-47, otherwise the strain cools; with nobody in it
            // `burn_fuses` has it)
            if k.is_some() && strained(&mut c.strain, 0.0, None, redline) {
                self.blow_up_beam(k, car);
                return;
            }
        } else {
            // the engine's speed in the gear it is in now (it turns with the wheels, past its
            // redline too); in neutral as it revs free
            let rpm = if gear == 0 {
                c.body.rpm
            } else {
                c.body.rpm_in(gear).max(c.body.drive.idle)
            };
            // the limiter (D-47): the gas eased shut over the last `LIMITER_BAND` of the
            // redline, as the other cars' (its driven wheels still spin past it and back, tick
            // by tick, pulling away in first: up to 9% over, every other tick)
            let throttle = throttle * ((redline - rpm) / (LIMITER_BAND * redline)).clamp(0.0, 1.0);
            // the engine's own drag with the gas shut (or cut, past the redline), more the
            // faster it turns, times the gear's ratio: braking all four wheels evenly, as the
            // other cars' does (D-26; the owner, 2026-11-02: a gear down "should basically
            // engine brake") (and stopped, while its driven wheels still turn the engine over:
            // spinning in the air or torn loose, nothing else slowed them, and the needle
            // stayed on the red line, D-85)
            let brake = if gear != 0
                && (throttle == 0.0 || rpm > redline)
                && (speed.abs() > 1.0 || rpm > crate::ENGINE_FREE * c.body.drive.idle)
            {
                let d = &c.body.drive;
                let drag = ENGINE_DRAG * d.torque * rpm / redline;
                brake.max((drag * c.body.ratio_of(gear).abs() / (4.0 * d.brake)).min(1.0))
            } else {
                brake
            };
            c.body.set_controls(Controls {
                throttle,
                brake,
                hand,
                // (the page's right is the beam car's left negative)
                steer: -c.steer,
                reverse,
            });
            // worked near its red line it heats (D-188's fourth addition, `overheat`: in place of
            // D-49's seven seconds there): by the pedal and its needle or its speed over the
            // ground through the gear, whichever is more (pulling away in first its driven wheels
            // spin past the red line and back, tick by tick); far past it (D-47) a fuse is lit.
            // (No robot drives a beam car: with nobody at it nothing is pressed.)
            let road = (gear != 0).then(|| c.body.road_rpm(gear));
            c.heat.load += crate::overheat::load(f.max(0.0), rpm.max(road.unwrap_or(0.0)), redline)
                * crate::DT;
            let blown =
                k.is_some() && strained(&mut c.strain, rpm.max(road.unwrap_or(0.0)), road, redline);
            // dragged below its stall revs by the wheels, in a gear whose clutch holds, it
            // stalls (D-96); a beam car has no clutch of its own, so the rule is the whole of it
            let idle = c.body.drive.idle;
            // (rolling downhill as the clutch went in, not pushed there while it lugs)
            let launch = crate::ignition::launches(
                gear,
                crate::ignition::PULLS_AWAY,
                c.body.drive.torque >= second_from,
                downhill && c.ign.lug == 0.0,
            );
            let lugged = crate::ignition::lugged(
                gear,
                crate::ignition::PULLS_AWAY,
                throttle > 0.0,
                wheel_revs,
                idle,
                launch,
                stall_share,
            );
            if blown {
                self.blow_up_beam(k, car);
                return;
            }
            self.lug_tick(crate::seats::Car::Beam(car), lugged);
        }
        let Some(k) = k else {
            return;
        };
        if gear != was && !grind {
            let at = self.beams[car].body.frame().0;
            let id = self.players[k].id;
            self.event(
                "shift",
                at,
                json!({"by": id, "gear": gear, "up": gear > was}),
            );
        }
        if grind {
            let at = self.beams[car].body.frame().0;
            let id = self.players[k].id;
            self.event("grind", at, json!({"by": id}));
        }
    }

    /// The engine of beam car `car`, driven by player `k`, blows from turning too long on its
    /// red line (D-47, D-49; the owner: "maybe if you red line for too long, it explodes"): as
    /// another car's blowing up does, it kills its driver and blows up where its engine is,
    /// and it runs no more.
    pub(crate) fn blow_up_beam(&mut self, k: Option<usize>, car: usize) {
        let id = k.map(|k| self.players[k].id);
        let b = &mut self.beams[car].body;
        b.blown = true;
        let at = if b.engine_nodes.is_empty() {
            b.frame().0
        } else {
            b.engine_nodes
                .iter()
                .map(|&i| b.nodes[i as usize].x)
                .sum::<Vec3>()
                / b.engine_nodes.len() as f32
        };
        println!(
            "play: a {}'s engine blew, over-revved",
            self.beams[car].model
        );
        let fuse = self.beams[car].strain >= crate::FUSE;
        self.event("blown", at, json!({"by": id, "fuse": fuse}));
        self.tally(id, "engines_blown", 1.0);
        self.tally(id, "cars_wrecked", 1.0);
        if let Some(k) = k {
            self.kill_aboard(k, crate::stats::Cause::Car);
        }
        // (and whoever rides in it, D-82)
        self.riders_die(crate::seats::Car::Beam(car));
        self.explode(at, CAR_BOOM, id, crate::stats::Cause::Car);
    }

    /// For the snapshot: the speed, engine and wheel of the beam car player `k` drives.
    pub(crate) fn beam_dials(&self, car: usize) -> (f32, f32, i32, f32) {
        let c = &self.beams[car];
        // (its needle at nothing with the engine off, on its starter's turning, D-96)
        let rpm = match c.ign.run {
            crate::ignition::Run::On => c.body.rpm,
            crate::ignition::Run::Cranking { .. } => crate::ignition::CRANK_RPM,
            _ => 0.0,
        };
        (c.body.velocity().length() * 3.6, rpm, c.body.gear, c.steer)
    }

    /// The seated pose of a beam car's driver: hips on its seat.
    pub(crate) fn beam_seat(&self, car: usize) -> (Vec3, Quat) {
        self.seat_pose(car)
    }

    /// For pictures, `PLAY_BEAM_DEMO=<km/h>`: ten seconds in (`PLAY_BEAM_DEMO_AT`), a wall
    /// stands 9 m ahead of the v3 jeep and it is sent into it at that speed.
    pub(crate) fn beam_demo(&mut self) {
        let Some(kmh) = std::env::var("PLAY_BEAM_DEMO")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
        else {
            return;
        };
        let at = std::env::var("PLAY_BEAM_DEMO_AT")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(10.0);
        if self.beams.is_empty() || self.tick != (at * 60.0) as u64 {
            return;
        }
        // `PLAY_BEAM_DEMO_MODE=headon`: the lot's two v3 jeeps lined up in its aisle 14 m
        // apart, facing each other, each sent at that speed
        if std::env::var("PLAY_BEAM_DEMO_MODE").is_ok_and(|m| m == "headon")
            && self.beams.len() >= 2
        {
            let Some(bay) = self
                .city
                .lot
                .as_ref()
                .and_then(|l| l.bays.iter().find(|b| b.model == "jeep3").cloned())
            else {
                return;
            };
            let fwd = Quat::from_rotation_y(bay.heading.to_radians()) * Vec3::Z;
            let c = Vec3::from(bay.at) + fwd * 7.5;
            let side = Vec3::Y.cross(fwd);
            for (car, d) in [(0usize, -side), (1, side)] {
                let at = c - d * 7.0;
                let floor = self.floor_at(at.x, at.z, at.y + 1.5);
                self.reset_beam(car, at.with_y(floor + 0.02), d.x.atan2(d.z));
                let b = &mut self.beams[car].body;
                for n in &mut b.nodes {
                    n.v += d * kmh / 3.6;
                }
                for w in &mut b.wheels {
                    w.spin = kmh / 3.6 / w.radius;
                }
                self.beams[car].coast_until = self.tick + 240;
            }
            // (since D-46 the lot's second beam car is its v4 jeep)
            println!(
                "play: the beam demo: the lot's {} and {} head on, each at {kmh} km/h",
                self.beams[0].model, self.beams[1].model
            );
            return;
        }
        let (p, r) = self.beams[0].body.frame();
        let fwd = (r * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
        let wall = p + fwd * 9.0 + Vec3::Y * 0.9;
        if let Ok(shape) = Shape::new_box(oxijolt::Vec3::new(3.0, 1.5, 0.5)) {
            if let Ok(body) = self.world.create_body(
                &shape,
                &BodySettings::new_static()
                    .position(v3(wall))
                    .rotation(Quat::from_rotation_arc(Vec3::Z, fwd).into()),
            ) {
                let vis = Vis {
                    kind: "box",
                    dims: [3.0, 1.5, 0.5],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour: json!({"p": 1}),
                };
                self.add_obj(Some(body), None, vec![vis]);
            }
        }
        let v = fwd * kmh / 3.6;
        let b = &mut self.beams[0].body;
        for n in &mut b.nodes {
            n.v += v;
        }
        for w in &mut b.wheels {
            w.spin = kmh / 3.6 / w.radius;
        }
        self.beams[0].coast_until = self.tick + 240;
        println!("play: the beam demo: the v3 jeep at {kmh} km/h into a wall 9 m ahead");
    }
}
