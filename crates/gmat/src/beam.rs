//! Node-and-beam bodies (D-38; the owner, 2026-11-02: "the goal isn't a full beamng car, but
//! maybe a simplified 10-20% of one, right now we're are 0-1%"). A car built the way BeamNG
//! builds one: points with mass joined by beams, each a stiff spring that bends past a force and
//! stays bent, and tears past another. The whole car is the structure: its frame rails, its tub,
//! its bonnet, its axles and their links. A crash bends what it reaches, the front wheels
//! pushed back with the rails they hang from.
//!
//! Jolt does not step it: a beam this stiff on points this light wants a step of under a
//! millisecond, and its soft bodies cannot hold a wheel or keep a bend. Its own solver steps it
//! [`SUBSTEPS`] times a tick (semi-implicit Euler, as BeamNG's 2 kHz). It meets the world
//! through Jolt's queries: once a tick each point that collides asks what it is near (a sphere
//! of its radius, reaching as far as it may move in the tick), and the surface found stands as
//! a plane it cannot pass for the tick's substeps, moving with its body. What it gives a body
//! that moves is given back to that body at the tick's end, at the point it touched.
//!
//! Its wheels are not points: each hangs between two points of its axle (inner and outer),
//! finds the ground with a ray once a tick, and presses on it with a tyre's spring; its grip a
//! curve of slip, its spin turned by the engine, the brakes and the road.

use std::collections::{HashMap, HashSet};

use glam::{Mat3, Quat, Vec3};
use oxijolt::{
    BodyId, CollideShape, MotionType, ObjectLayer, PhysicsWorld, QueryFilter, RVec3, RayCast, Shape,
};

const G: Vec3 = Vec3::new(0.0, -9.81, 0.0);
/// Substeps a tick: at 60 Hz, 2.4 kHz.
pub const SUBSTEPS: u32 = 40;
/// A tyre's spring (N/m) and its damping (N·s/m), against the ground.
const TYRE_K: f32 = 2.4e5;
const TYRE_C: f32 = 2500.0;
/// A suspension spring's stops, N/m past them.
const STOP_K: f32 = 4.0e5;
/// Air: half the air's density times drag times frontal area, kg/m.
const AIR: f32 = 0.55;
/// A beam is no shorter than this share of its length as made (crushed flat, it stands).
const SHORTEST: f32 = 0.3;
/// The most a point may ring in a substep, ω·h (stable under 2).
const STEADY: f32 = 1.2;
/// Work hardening: a beam's give rises by this share for each length it bends.
const HARDEN: f32 = 0.5;

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub x: Vec3,
    pub v: Vec3,
    pub m: f32,
    /// Its radius against the world; 0, it does not collide.
    pub r: f32,
    pub mu: f32,
    f: Vec3,
}

/// What a beam is made of.
#[derive(Clone, Copy, Debug)]
pub struct Stuff {
    /// Spring, N/m.
    pub k: f32,
    /// Damping along it, N·s/m.
    pub c: f32,
    /// The force past which it bends and stays bent, N.
    pub deform: f32,
    /// The force past which it breaks, N.
    pub breaks: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Give {
    /// Metal: bends past `deform` and keeps the bend; breaks past `breaks`.
    Metal,
    /// A suspension spring and its damper, stopped at `lo` and `hi` metres long.
    Spring { lo: f32, hi: f32 },
}

#[derive(Clone, Copy, Debug)]
pub struct Beam {
    pub a: u32,
    pub b: u32,
    pub rest: f32,
    pub rest0: f32,
    pub k: f32,
    pub c: f32,
    pub deform: f32,
    pub breaks: f32,
    pub give: Give,
    pub broken: bool,
}

/// A drawn triangle and its colour (an index into [`BeamBody::colours`]).
#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub n: [u32; 3],
    pub colour: u8,
}

/// A drawn rod between two points (a roll bar, an axle, a link): radius and colour.
#[derive(Clone, Copy, Debug)]
pub struct Rod {
    pub a: u32,
    pub b: u32,
    pub r: f32,
    pub colour: u8,
}

/// Where a wheel or a point found the world this tick: the surface's point and outward normal,
/// the body's velocity there, and whether that body moves when pushed.
#[derive(Clone, Copy, Debug)]
struct Surface {
    body: BodyId,
    p: Vec3,
    n: Vec3,
    vb: Vec3,
    dynamic: bool,
}

struct Touch {
    node: u32,
    at: Surface,
    imp: Vec3,
}

#[derive(Clone, Debug)]
pub struct Wheel {
    pub inner: u32,
    pub outer: u32,
    pub radius: f32,
    pub width: f32,
    pub steers: bool,
    pub driven: bool,
    /// Its spin (rad/s, rolling forward positive) and how far it has turned (rad).
    pub spin: f32,
    pub turned: f32,
    pub inertia: f32,
    pub grip: f32,
    /// The ground's push on it in the last substep (N) and its slip (m/s).
    pub load: f32,
    pub slip: f32,
    ground: Option<Surface>,
    imp: Vec3,
}

/// The engine, its gearbox and the brakes.
#[derive(Clone, Debug)]
pub struct Drivetrain {
    /// Most torque, N·m; idle and the limiter, rpm.
    pub torque: f32,
    pub idle: f32,
    pub redline: f32,
    pub ratios: Vec<f32>,
    pub reverse: f32,
    pub final_drive: f32,
    /// Shifts up and down at, rpm.
    pub shift: [f32; 2],
    /// Brake and hand brake torque on each wheel, N·m.
    pub brake: f32,
    pub hand_brake: f32,
    /// The front wheels' most steer, radians.
    pub steer: f32,
}

/// The driver's asks: throttle 0..1, brake 0..1, hand brake 0..1, steer -1 (right)..1 (left).
#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    pub throttle: f32,
    pub brake: f32,
    pub hand: f32,
    pub steer: f32,
    /// Wants to go backwards (a reverse gear).
    pub reverse: bool,
}

pub struct BeamBody {
    pub nodes: Vec<Node>,
    pub beams: Vec<Beam>,
    pub faces: Vec<Face>,
    pub rods: Vec<Rod>,
    pub colours: Vec<String>,
    /// Names given to points when built.
    pub names: HashMap<String, u32>,
    pub wheels: Vec<Wheel>,
    /// The points its frame is taken from: front left, front right, back left, back right.
    pub frame_nodes: [u32; 4],
    /// Its points as built, in its frame.
    pub shape: Vec<Vec3>,
    pub drive: Drivetrain,
    pub controls: Controls,
    /// The gear in (-1 reverse, 0 neutral, 1.. forward) and the engine's speed, rpm.
    pub gear: i32,
    pub rpm: f32,
    /// The steer the front wheels are at, radians (left positive).
    pub steered: f32,
    touches: Vec<Touch>,
    spheres: HashMap<u32, Shape>,
    /// Bodies its points do not meet (its riders' own, say).
    pub ignore: Vec<BodyId>,
    /// Layers its points meet (all if empty).
    pub layers: Vec<ObjectLayer>,
    /// The frame's velocity last tick and the hardest it stopped since asked, in g.
    last_vel: Vec3,
    pub peak_g: f32,
    /// Beams broken since built.
    pub broken: u32,
    /// Solid blocks of it the rest of it cannot pass into (the engine): eight points each, the
    /// i-th at side i / 4 (+x first), height (i / 2) % 2 (low first), length i % 2 (back first).
    pub solids: Vec<[u32; 8]>,
}

/// Builds a [`BeamBody`] by name.
pub struct Builder {
    nodes: Vec<Node>,
    beams: Vec<Beam>,
    faces: Vec<Face>,
    rods: Vec<Rod>,
    colours: Vec<String>,
    names: HashMap<String, u32>,
    pairs: HashSet<(u32, u32)>,
    wheels: Vec<Wheel>,
    solids: Vec<[u32; 8]>,
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}

impl Builder {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            beams: Vec::new(),
            faces: Vec::new(),
            rods: Vec::new(),
            colours: Vec::new(),
            names: HashMap::new(),
            pairs: HashSet::new(),
            wheels: Vec::new(),
            solids: Vec::new(),
        }
    }

    pub fn node(&mut self, name: &str, x: [f32; 3], m: f32, r: f32) -> u32 {
        let i = self.nodes.len() as u32;
        self.nodes.push(Node {
            x: Vec3::from(x),
            v: Vec3::ZERO,
            m,
            r,
            mu: 0.6,
            f: Vec3::ZERO,
        });
        self.names.insert(name.to_string(), i);
        i
    }

    pub fn n(&self, name: &str) -> u32 {
        *self
            .names
            .get(name)
            .unwrap_or_else(|| panic!("no point named {name}"))
    }

    /// A beam of `s` from `a` to `b` (one only between two points: the first made stands).
    pub fn beam(&mut self, a: u32, b: u32, s: Stuff) {
        self.beam_give(a, b, s, Give::Metal);
    }

    fn beam_give(&mut self, a: u32, b: u32, s: Stuff, give: Give) {
        if a == b || !self.pairs.insert((a.min(b), a.max(b))) {
            return;
        }
        let rest = self.nodes[a as usize].x.distance(self.nodes[b as usize].x);
        self.beams.push(Beam {
            a,
            b,
            rest,
            rest0: rest,
            k: s.k,
            c: s.c,
            deform: s.deform,
            breaks: s.breaks,
            give,
            broken: false,
        });
    }

    /// A suspension spring from `a` to `b`, pushing `load` newtons apart where it is made,
    /// travelling `bump` shorter and `droop` longer before its stops.
    pub fn spring(&mut self, a: u32, b: u32, k: f32, c: f32, load: f32, bump: f32, droop: f32) {
        let len = self.nodes[a as usize].x.distance(self.nodes[b as usize].x);
        let n = self.beams.len();
        self.beam_give(
            a,
            b,
            Stuff {
                k,
                c,
                deform: f32::INFINITY,
                breaks: f32::INFINITY,
            },
            Give::Spring {
                lo: len - bump,
                hi: len + droop,
            },
        );
        if let Some(bm) = self.beams.get_mut(n) {
            bm.rest = len + load / k;
            bm.rest0 = bm.rest;
        }
    }

    /// The four sides of a quad (in order round it) and both its diagonals.
    pub fn braced(&mut self, q: [u32; 4], s: Stuff) {
        for i in 0..4 {
            self.beam(q[i], q[(i + 1) % 4], s);
        }
        self.beam(q[0], q[2], s);
        self.beam(q[1], q[3], s);
    }

    /// Every pair among `ids`: a block that does not bend.
    pub fn block(&mut self, ids: &[u32], s: Stuff) {
        for (i, &a) in ids.iter().enumerate() {
            for &b in &ids[i + 1..] {
                self.beam(a, b, s);
            }
        }
    }

    pub fn colour(&mut self, name: &str) -> u8 {
        if let Some(i) = self.colours.iter().position(|c| c == name) {
            return i as u8;
        }
        self.colours.push(name.to_string());
        (self.colours.len() - 1) as u8
    }

    /// A drawn quad (two triangles), in order round it.
    pub fn quad(&mut self, q: [u32; 4], colour: &str) {
        let c = self.colour(colour);
        self.faces.push(Face {
            n: [q[0], q[1], q[2]],
            colour: c,
        });
        self.faces.push(Face {
            n: [q[0], q[2], q[3]],
            colour: c,
        });
    }

    pub fn rod(&mut self, a: u32, b: u32, r: f32, colour: &str) {
        let c = self.colour(colour);
        self.rods.push(Rod { a, b, r, colour: c });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn wheel(
        &mut self,
        inner: u32,
        outer: u32,
        radius: f32,
        width: f32,
        steers: bool,
        driven: bool,
        grip: f32,
    ) {
        self.wheels.push(Wheel {
            inner,
            outer,
            radius,
            width,
            steers,
            driven,
            spin: 0.0,
            turned: 0.0,
            inertia: 1.4,
            grip,
            load: 0.0,
            slip: 0.0,
            ground: None,
            imp: Vec3::ZERO,
        });
    }

    /// Eight points (ordered as [`BeamBody::solids`]) the rest of the body cannot pass into.
    pub fn solid(&mut self, ids: [u32; 8]) {
        self.solids.push(ids);
    }

    pub fn set_mu(&mut self, id: u32, mu: f32) {
        self.nodes[id as usize].mu = mu;
    }

    /// The body, its frame taken from four points (front left, front right, back left, back
    /// right), its points as given placed against `at`, turned `heading` radians about the
    /// vertical.
    pub fn build(self, frame: [&str; 4], drive: Drivetrain, at: Vec3, heading: f32) -> BeamBody {
        let frame_nodes = frame.map(|n| self.n(n));
        let mut body = BeamBody {
            nodes: self.nodes,
            beams: self.beams,
            faces: self.faces,
            rods: self.rods,
            colours: self.colours,
            names: self.names,
            wheels: self.wheels,
            frame_nodes,
            shape: Vec::new(),
            drive,
            controls: Controls::default(),
            gear: 0,
            rpm: 0.0,
            steered: 0.0,
            touches: Vec::new(),
            spheres: HashMap::new(),
            ignore: Vec::new(),
            layers: Vec::new(),
            last_vel: Vec3::ZERO,
            peak_g: 0.0,
            broken: 0,
            solids: self.solids,
        };
        body.govern(1.0 / 60.0);
        let place = Quat::from_rotation_y(heading);
        for n in &mut body.nodes {
            n.x = at + place * n.x;
        }
        body.shape = body.local_points();
        body.gear = 1;
        body.rpm = body.drive.idle;
        body
    }
}

fn g(r: RVec3) -> Vec3 {
    Vec3::new(r.x as f32, r.y as f32, r.z as f32)
}

fn rv(v: Vec3) -> RVec3 {
    RVec3::new(v.x.into(), v.y.into(), v.z.into())
}

/// A body's velocity at a point, and whether it is moved by what pushes it.
fn body_at(world: &PhysicsWorld, body: BodyId, p: Vec3) -> (Vec3, bool) {
    world.body(body).map_or((Vec3::ZERO, false), |b| {
        let v = Vec3::from(b.linear_velocity());
        let w = Vec3::from(b.angular_velocity());
        let c = g(b.position());
        (v + w.cross(p - c), b.motion_type() == MotionType::Dynamic)
    })
}

impl BeamBody {
    /// Where it is: the middle of its four frame points, turned as they lie.
    pub fn frame(&self) -> (Vec3, Quat) {
        let [fl, fr, bl, br] = self.frame_nodes.map(|i| self.nodes[i as usize].x);
        let o = (fl + fr + bl + br) * 0.25;
        let z = ((fl + fr) - (bl + br)).normalize_or(Vec3::Z);
        let x0 = (fl + bl) - (fr + br);
        let x = (x0 - z * x0.dot(z)).normalize_or(Vec3::X);
        let y = z.cross(x);
        (o, Quat::from_mat3(&Mat3::from_cols(x, y, z)).normalize())
    }

    /// The frame's velocity: its four points' mean.
    pub fn velocity(&self) -> Vec3 {
        self.frame_nodes
            .iter()
            .map(|&i| self.nodes[i as usize].v)
            .sum::<Vec3>()
            * 0.25
    }

    pub fn mass(&self) -> f32 {
        self.nodes.iter().map(|n| n.m).sum()
    }

    /// Its points in its frame.
    pub fn local_points(&self) -> Vec<Vec3> {
        let (o, r) = self.frame();
        let inv = r.inverse();
        self.nodes.iter().map(|n| inv * (n.x - o)).collect()
    }

    /// A point by its name, where it is now.
    pub fn at(&self, name: &str) -> Vec3 {
        self.names
            .get(name)
            .map_or(Vec3::NAN, |&i| self.nodes[i as usize].x)
    }

    /// How far its beams have been bent from their lengths as made, summed, m.
    pub fn bent(&self) -> f32 {
        self.beams
            .iter()
            .filter(|b| b.give == Give::Metal)
            .map(|b| (b.rest - b.rest0).abs())
            .sum()
    }

    /// The fastest a point of it stands to wobble in a substep: the largest of each point's
    /// beams' stiffness against its mass, as ω·h (the step is stable under 2).
    pub fn stiffest(&self, dt: f32) -> f32 {
        let mut k = vec![0.0f32; self.nodes.len()];
        for b in &self.beams {
            let (ma, mb) = (self.nodes[b.a as usize].m, self.nodes[b.b as usize].m);
            let w = b.k * (1.0 / ma + 1.0 / mb);
            k[b.a as usize] += w;
            k[b.b as usize] += w;
        }
        k.iter().fold(0.0f32, |a, &w| a.max(w.sqrt())) * dt / SUBSTEPS as f32
    }

    /// Softens any beam too stiff for its points' masses to be stepped at a tick of `dt`
    /// (each point's ω·h kept to [`STEADY`]; past 2 the step runs away: short beams on light
    /// points rang at 44 m/s). Returns how many were softened.
    pub fn govern(&mut self, dt: f32) -> usize {
        let h = dt / SUBSTEPS as f32;
        let mut w = vec![0.0f32; self.nodes.len()];
        for b in &self.beams {
            let k = b.k * (1.0 / self.nodes[b.a as usize].m + 1.0 / self.nodes[b.b as usize].m);
            w[b.a as usize] += k;
            w[b.b as usize] += k;
        }
        let scale: Vec<f32> = w
            .iter()
            .map(|&w| (STEADY * STEADY / (w * h * h)).min(1.0))
            .collect();
        let mut n = 0;
        for b in &mut self.beams {
            let f = scale[b.a as usize].min(scale[b.b as usize]);
            if f < 1.0 {
                b.k *= f;
                b.c *= f.sqrt();
                n += 1;
            }
        }
        n
    }

    /// Wheel `i`'s middle, its axle (pointing left) and its rolling direction (steered).
    pub fn wheel_axes(&self, i: usize) -> (Vec3, Vec3, Vec3) {
        let w = &self.wheels[i];
        let (xi, xo) = (
            self.nodes[w.inner as usize].x,
            self.nodes[w.outer as usize].x,
        );
        let (_, r) = self.frame();
        let left = r * Vec3::X;
        let mut axle = (xo - xi).normalize_or(left);
        if axle.dot(left) < 0.0 {
            axle = -axle;
        }
        let up0 = r * Vec3::Y;
        let up = (up0 - axle * up0.dot(axle)).normalize_or(up0);
        let turn = if w.steers {
            Quat::from_axis_angle(up, self.steered)
        } else {
            Quat::IDENTITY
        };
        let axle = turn * axle;
        let fwd = axle.cross(up).normalize_or(r * Vec3::Z);
        ((xi + xo) * 0.5, axle, fwd)
    }

    /// Wheel `i` for drawing: where it is and turned (a cylinder along its y, spun).
    pub fn wheel_pose(&self, i: usize) -> (Vec3, Quat) {
        let (c, axle, fwd) = self.wheel_axes(i);
        let up = fwd.cross(axle);
        // y along the axle, its spin about it
        let base = Quat::from_mat3(&Mat3::from_cols(-up, axle, fwd)).normalize();
        (c, base * Quat::from_rotation_y(self.wheels[i].turned))
    }

    /// Speed along its frame's forward, m/s.
    pub fn forward_speed(&self) -> f32 {
        let (_, r) = self.frame();
        self.velocity().dot(r * Vec3::Z)
    }

    /// Sets the driver's asks; the gearbox goes to reverse or first when stopped.
    pub fn set_controls(&mut self, c: Controls) {
        self.controls = c;
        let v = self.forward_speed();
        if c.reverse && self.gear > 0 && v < 0.5 {
            self.gear = -1;
        } else if !c.reverse && self.gear < 0 && v > -0.5 {
            self.gear = 1;
        } else if self.gear == 0 {
            self.gear = 1;
        }
    }

    fn sphere(&mut self, r: f32) -> Option<&Shape> {
        let key = (r * 1000.0).round() as u32;
        if !self.spheres.contains_key(&key) {
            let s = Shape::new_sphere(key as f32 / 1000.0).ok()?;
            self.spheres.insert(key, s);
        }
        self.spheres.get(&key)
    }

    /// What each point that collides is near, and the ground under each wheel.
    fn find(&mut self, world: &PhysicsWorld, dt: f32) {
        self.touches.clear();
        let layers = self.layers.clone();
        let ignore = self.ignore.clone();
        let mut found = Vec::new();
        for i in 0..self.nodes.len() {
            let n = self.nodes[i];
            if n.r <= 0.0 || !n.x.is_finite() {
                continue;
            }
            let reach = (n.v.length() * dt * 1.5 + 0.03).min(3.0);
            let Some(shape) = self.sphere(n.r) else {
                continue;
            };
            let q = CollideShape::new(shape, rv(n.x), Quat::IDENTITY.into())
                .max_separation_distance(reach);
            let filter = if layers.is_empty() {
                QueryFilter::new()
            } else {
                QueryFilter::new().object_layers(&layers)
            };
            let Ok(mut hits) = world.collide_shape(&q, &filter) else {
                continue;
            };
            hits.retain(|h| !ignore.contains(&h.body) && Vec3::from(h.normal).length() > 0.5);
            hits.sort_by(|a, b| b.penetration_depth.total_cmp(&a.penetration_depth));
            for h in hits.into_iter().take(2) {
                let p = g(h.point_on_body);
                let (vb, dynamic) = body_at(world, h.body, p);
                found.push(Touch {
                    node: i as u32,
                    at: Surface {
                        body: h.body,
                        p,
                        n: Vec3::from(h.normal).normalize(),
                        vb,
                        dynamic,
                    },
                    imp: Vec3::ZERO,
                });
            }
        }
        self.touches = found;
        let (_, r) = self.frame();
        let down = r * Vec3::NEG_Y;
        for i in 0..self.wheels.len() {
            let (c, _, _) = self.wheel_axes(i);
            let reach = self.wheels[i].radius + 0.35;
            let filter = if layers.is_empty() {
                QueryFilter::new()
            } else {
                QueryFilter::new().object_layers(&layers)
            };
            let ray = RayCast::new(rv(c), (down * reach).into());
            self.wheels[i].ground = match world.cast_ray(&ray, &filter) {
                Ok(Some(h)) if !ignore.contains(&h.body) => {
                    let p = c + down * reach * h.fraction;
                    let (vb, dynamic) = body_at(world, h.body, p);
                    Some(Surface {
                        body: h.body,
                        p,
                        n: Vec3::from(h.normal).normalize_or(Vec3::Y),
                        vb,
                        dynamic,
                    })
                }
                _ => None,
            };
            self.wheels[i].imp = Vec3::ZERO;
        }
    }

    /// One tick of `dt`: what it touches found, then [`SUBSTEPS`] substeps, then what it
    /// pushed given back.
    pub fn step(&mut self, world: &mut PhysicsWorld, dt: f32) {
        self.find(world, dt);
        // steering eases to the ask in about a fifth of a second
        let want = self.controls.steer.clamp(-1.0, 1.0) * self.drive.steer;
        let ease = (dt / 0.2).min(1.0);
        self.steered += (want - self.steered) * ease;
        self.shift();
        let h = dt / SUBSTEPS as f32;
        let axes: Vec<(Vec3, Vec3, Vec3)> =
            (0..self.wheels.len()).map(|i| self.wheel_axes(i)).collect();
        for s in 0..SUBSTEPS {
            self.substep(h, (s + 1) as f32 * h, &axes);
        }
        for t in &self.touches {
            if t.at.dynamic && t.imp.length_squared() > 0.0 {
                if let Ok(mut b) = world.body_mut(t.at.body) {
                    let _ = b.add_impulse_at_point((-t.imp).into(), rv(t.at.p));
                }
            }
        }
        for w in &self.wheels {
            if let Some(gr) = w.ground.filter(|gr| gr.dynamic) {
                if let Ok(mut b) = world.body_mut(gr.body) {
                    let _ = b.add_impulse_at_point((-w.imp).into(), rv(gr.p));
                }
            }
        }
        for w in &mut self.wheels {
            w.turned = (w.turned + w.spin * dt).rem_euclid(std::f32::consts::TAU);
        }
        let v = self.velocity();
        let gs = (v - self.last_vel).length() / dt / 9.81;
        if gs.is_finite() {
            self.peak_g = self.peak_g.max(gs);
        }
        self.last_vel = v;
    }

    /// The gearbox: the engine's speed from the driven wheels', and a shift past its points.
    fn shift(&mut self) {
        let driven: Vec<f32> = self
            .wheels
            .iter()
            .filter(|w| w.driven)
            .map(|w| w.spin)
            .collect();
        let spin = driven.iter().sum::<f32>() / driven.len().max(1) as f32;
        let ratio = self.ratio();
        let rpm = (spin * ratio).abs() * 60.0 / std::f32::consts::TAU;
        self.rpm = rpm.max(self.drive.idle);
        let top = self.drive.ratios.len() as i32;
        if self.gear > 0 {
            if rpm > self.drive.shift[0] && self.gear < top {
                self.gear += 1;
            } else if rpm < self.drive.shift[1] && self.gear > 1 {
                self.gear -= 1;
            }
        }
    }

    fn ratio(&self) -> f32 {
        let g = match self.gear {
            n if n > 0 => self.drive.ratios[(n - 1) as usize],
            n if n < 0 => self.drive.reverse,
            _ => 0.0,
        };
        g * self.drive.final_drive
    }

    /// The engine's torque at its speed, at full throttle, N·m.
    fn torque(&self) -> f32 {
        let d = &self.drive;
        if self.rpm >= d.redline {
            return 0.0;
        }
        let t = ((self.rpm - d.idle) / (d.redline - d.idle)).clamp(0.0, 1.0);
        d.torque * (0.75 + 0.25 * (t * std::f32::consts::PI).sin())
    }

    fn substep(&mut self, h: f32, since: f32, axes: &[(Vec3, Vec3, Vec3)]) {
        let total: f32 = self.mass();
        let torque = self.torque() * self.controls.throttle.clamp(0.0, 1.0);
        let ratio = self.ratio();
        let driven = self.wheels.iter().filter(|w| w.driven).count().max(1) as f32;
        let brake = self.controls.brake.clamp(0.0, 1.0) * self.drive.brake;
        let hand = self.controls.hand.clamp(0.0, 1.0) * self.drive.hand_brake;
        for n in &mut self.nodes {
            n.f = G * n.m - n.v * n.v.length() * AIR * (n.m / total);
        }
        let nodes = &mut self.nodes;
        let mut broke = 0;
        for b in &mut self.beams {
            if b.broken {
                continue;
            }
            let (ia, ib) = (b.a as usize, b.b as usize);
            let d = nodes[ib].x - nodes[ia].x;
            let len = d.length();
            if len < 1e-6 || !len.is_finite() {
                continue;
            }
            let u = d / len;
            // stretched positive
            let mut fs = b.k * (len - b.rest);
            match b.give {
                Give::Metal => {
                    if fs.abs() > b.breaks {
                        b.broken = true;
                        broke += 1;
                        continue;
                    }
                    if fs.abs() > b.deform {
                        let over = (fs.abs() - b.deform) / b.k;
                        let rest = (b.rest + over * fs.signum()).max(b.rest0 * SHORTEST);
                        b.deform *= 1.0 + HARDEN * (rest - b.rest).abs() / b.rest0;
                        b.rest = rest;
                        fs = b.k * (len - b.rest);
                    }
                }
                Give::Spring { lo, hi } => {
                    if len < lo {
                        fs -= STOP_K * (lo - len);
                    } else if len > hi {
                        fs += STOP_K * (len - hi);
                    }
                }
            }
            let fd = b.c * (nodes[ib].v - nodes[ia].v).dot(u);
            let f = u * (fs + fd);
            nodes[ia].f += f;
            nodes[ib].f -= f;
        }
        self.broken += broke;
        // the wheels on the ground
        for (i, w) in self.wheels.iter_mut().enumerate() {
            let (_, _, fwd) = axes[i];
            let (ia, io) = (w.inner as usize, w.outer as usize);
            let c = (nodes[ia].x + nodes[io].x) * 0.5;
            let vc = (nodes[ia].v + nodes[io].v) * 0.5;
            let drive = if w.driven {
                torque * ratio * 0.9 / driven
            } else {
                0.0
            };
            let mut road = 0.0;
            w.load = 0.0;
            w.slip = 0.0;
            if let Some(gr) = w.ground {
                let p = gr.p + gr.vb * since;
                let dist = (c - p).dot(gr.n);
                let squash = w.radius - dist;
                if squash > 0.0 {
                    let rel = vc - gr.vb;
                    let vn = rel.dot(gr.n);
                    let load = (TYRE_K * squash - TYRE_C * vn).max(0.0);
                    let along = (fwd - gr.n * fwd.dot(gr.n)).normalize_or(fwd);
                    let side = gr.n.cross(along);
                    let v_long = rel.dot(along);
                    let v_lat = rel.dot(side);
                    let slip = v_long - w.spin * w.radius;
                    let sl = (0.1 * v_long.abs()).max(0.4);
                    let st = (0.12 * v_long.abs()).max(0.4);
                    let sat = |x: f32| x / (1.0 + x * x).sqrt();
                    let (mut fx, mut fy) = (-sat(slip / sl), -sat(v_lat / st));
                    let both = (fx * fx + fy * fy).sqrt();
                    if both > 1.0 {
                        fx /= both;
                        fy /= both;
                    }
                    let mu = w.grip * load;
                    let force = gr.n * load + along * (fx * mu) + side * (fy * mu);
                    nodes[ia].f += force * 0.5;
                    nodes[io].f += force * 0.5;
                    w.imp += force * h;
                    road = fx * mu;
                    w.load = load;
                    w.slip = slip;
                }
            }
            w.spin += (drive - road * w.radius) / w.inertia * h;
            let held = brake + if w.steers { 0.0 } else { hand };
            let stop = held / w.inertia * h;
            w.spin = if w.spin.abs() <= stop {
                0.0
            } else {
                w.spin - stop * w.spin.signum()
            };
        }
        for n in nodes.iter_mut() {
            n.v += n.f / n.m * h;
            n.x += n.v * h;
        }
        // what they touch: a plane each, moving with its body
        for t in &mut self.touches {
            let n = &mut nodes[t.node as usize];
            let p = t.at.p + t.at.vb * since;
            let s = (n.x - p).dot(t.at.n) - n.r;
            if s >= 0.0 {
                continue;
            }
            n.x += t.at.n * -s;
            let rel = n.v - t.at.vb;
            let un = rel.dot(t.at.n);
            if un >= 0.0 {
                continue;
            }
            let ut = rel - t.at.n * un;
            let utl = ut.length();
            let dvt = (n.mu * -un).min(utl);
            let dv = t.at.n * -un
                - if utl > 1e-6 {
                    ut / utl * dvt
                } else {
                    Vec3::ZERO
                };
            n.v += dv;
            t.imp += dv * n.m;
        }
        self.solid_push();
    }

    /// The block (its middle, its three axes as unit vectors, its half sizes).
    fn block(&self, ids: &[u32; 8]) -> (Vec3, [Vec3; 3], [f32; 3]) {
        let x = |i: usize| self.nodes[ids[i] as usize].x;
        let c = (0..8).map(x).sum::<Vec3>() / 8.0;
        let mean =
            |pick: &dyn Fn(usize) -> bool| (0..8).filter(|&i| pick(i)).map(x).sum::<Vec3>() / 4.0;
        let ax = mean(&|i| i < 4) - mean(&|i| i >= 4);
        let ay = mean(&|i| (i / 2) % 2 == 1) - mean(&|i| (i / 2) % 2 == 0);
        let az = mean(&|i| i % 2 == 1) - mean(&|i| i % 2 == 0);
        let ux = ax.normalize_or(Vec3::X);
        let uy = (ay - ux * ay.dot(ux)).normalize_or(Vec3::Y);
        let uz = ux.cross(uy) * az.dot(ux.cross(uy)).signum();
        (
            c,
            [ux, uy, uz],
            [ax.length() * 0.5, ay.length() * 0.5, az.length() * 0.5],
        )
    }

    /// Points of the body inside one of its solids pushed out of it the shortest way, the
    /// solid pushed back as much (momentum kept); what closes on it stopped.
    fn solid_push(&mut self) {
        for s in 0..self.solids.len() {
            let ids = self.solids[s];
            let (c, axes, half) = self.block(&ids);
            let mb: f32 = ids.iter().map(|&i| self.nodes[i as usize].m).sum();
            let vb = ids
                .iter()
                .map(|&i| self.nodes[i as usize].v * self.nodes[i as usize].m)
                .sum::<Vec3>()
                / mb;
            for i in 0..self.nodes.len() {
                if ids.contains(&(i as u32)) {
                    continue;
                }
                let d = self.nodes[i].x - c;
                let mut best = (f32::INFINITY, Vec3::ZERO);
                let mut inside = true;
                for k in 0..3 {
                    let along = d.dot(axes[k]);
                    let pen = half[k] - along.abs();
                    if pen <= 0.0 {
                        inside = false;
                        break;
                    }
                    if pen < best.0 {
                        best = (pen, axes[k] * along.signum());
                    }
                }
                if !inside {
                    continue;
                }
                let (pen, n) = best;
                let mn = self.nodes[i].m;
                let share = mb / (mn + mb);
                self.nodes[i].x += n * pen * share;
                for &j in &ids {
                    self.nodes[j as usize].x -= n * pen * (1.0 - share);
                }
                let vn = (self.nodes[i].v - vb).dot(n);
                if vn < 0.0 {
                    let j = -vn / (1.0 / mn + 1.0 / mb);
                    self.nodes[i].v += n * (j / mn);
                    for &k in &ids {
                        self.nodes[k as usize].v -= n * (j / mb);
                    }
                }
            }
        }
    }
}

/// The materials of the v3 jeep, by part.
pub mod stuff {
    use super::Stuff;
    const fn s(k: f32, c: f32, deform: f32, breaks: f32) -> Stuff {
        Stuff {
            k,
            c,
            deform,
            breaks,
        }
    }
    /// The frame rails ahead of the front axle and behind the rear: where a crash is taken up.
    pub const RAIL_FRONT: Stuff = s(3.0e6, 500.0, 18.0e3, 400.0e3);
    pub const RAIL: Stuff = s(4.0e6, 500.0, 140.0e3, 600.0e3);
    pub const RAIL_REAR: Stuff = s(3.0e6, 500.0, 45.0e3, 400.0e3);
    pub const CROSS: Stuff = s(2.0e6, 1200.0, 45.0e3, 300.0e3);
    pub const MOUNT: Stuff = s(1.5e6, 400.0, 30.0e3, 120.0e3);
    pub const TUB: Stuff = s(1.5e6, 300.0, 22.0e3, 150.0e3);
    pub const SKIN: Stuff = s(4.0e5, 150.0, 5.0e3, 40.0e3);
    pub const GRILLE: Stuff = s(1.0e6, 250.0, 12.0e3, 60.0e3);
    pub const BUMPER: Stuff = s(3.0e6, 400.0, 40.0e3, 250.0e3);
    pub const ENGINE: Stuff = s(6.0e6, 2500.0, f32::INFINITY, f32::INFINITY);
    pub const ENGINE_MOUNT: Stuff = s(2.0e6, 500.0, 50.0e3, 160.0e3);
    pub const AXLE: Stuff = s(6.0e6, 2500.0, 250.0e3, f32::INFINITY);
    pub const LINK: Stuff = s(4.0e6, 2000.0, 70.0e3, 220.0e3);
    pub const CAGE: Stuff = s(3.0e6, 400.0, 60.0e3, 300.0e3);
    pub const POST: Stuff = s(1.0e6, 250.0, 12.0e3, 40.0e3);
    pub const GLASS: Stuff = s(2.0e5, 80.0, 3.0e3, 8.0e3);
}

/// The v3 jeep (D-38): the open-top 4x4 again, every part of it points and beams. Its points
/// are placed against the ground under its middle (y up, z forward, x to its left), standing
/// at its ride height.
pub fn jeep3(at: Vec3, heading: f32) -> BeamBody {
    use stuff::*;
    let mut b = Builder::new();
    let sides = [("l", 1.0f32), ("r", -1.0f32)];
    // --- the frame: two rails, each a truss of a top and a bottom line ---
    let st = [1.72, 1.40, 1.05, 0.70, 0.25, -0.25, -0.70, -1.05, -1.45];
    for (s, sx) in sides {
        for (i, &z) in st.iter().enumerate() {
            b.node(&format!("rb{s}{i}"), [sx * 0.42, 0.40, z], 6.0, 0.05);
            b.node(&format!("rt{s}{i}"), [sx * 0.42, 0.54, z], 6.0, 0.05);
        }
    }
    let rail = |z: f32| {
        if z > 0.85 {
            RAIL_FRONT
        } else if z < -0.85 {
            RAIL_REAR
        } else {
            RAIL
        }
    };
    for (s, _) in sides {
        for i in 0..st.len() {
            let (bi, ti) = (b.n(&format!("rb{s}{i}")), b.n(&format!("rt{s}{i}")));
            b.beam(bi, ti, rail(st[i]));
            if i + 1 < st.len() {
                let m = rail((st[i] + st[i + 1]) * 0.5);
                let (bj, tj) = (
                    b.n(&format!("rb{s}{}", i + 1)),
                    b.n(&format!("rt{s}{}", i + 1)),
                );
                b.braced([bi, bj, tj, ti], m);
            }
        }
    }
    // cross members, and the frame braced across between them (weaker ahead of the axle)
    for i in 0..st.len() {
        let (bl, tl, br, tr) = (
            b.n(&format!("rbl{i}")),
            b.n(&format!("rtl{i}")),
            b.n(&format!("rbr{i}")),
            b.n(&format!("rtr{i}")),
        );
        if [0, 2, 4, 6, 8].contains(&i) {
            b.braced([bl, br, tr, tl], CROSS);
        }
        if i + 1 < st.len() {
            let m = if st[i] > 0.85 || st[i + 1] < -0.85 {
                RAIL_FRONT
            } else {
                CROSS
            };
            let (bl2, br2) = (b.n(&format!("rbl{}", i + 1)), b.n(&format!("rbr{}", i + 1)));
            b.beam(bl, br2, m);
            b.beam(br, bl2, m);
        }
    }
    // the middle of the frame at the axles' upper links
    for (name, i) in [("xf", 3usize), ("xr", 6usize)] {
        let z = st[i];
        let x = b.node(name, [0.0, 0.54, z], 4.0, 0.0);
        for s in ["l", "r"] {
            let (t, bo) = (b.n(&format!("rt{s}{i}")), b.n(&format!("rb{s}{i}")));
            b.beam(x, t, CROSS);
            b.beam(x, bo, CROSS);
            let tn = b.n(&format!("rt{s}{}", if name == "xf" { 2 } else { 7 }));
            b.beam(x, tn, CROSS);
        }
    }
    // --- the bumpers ---
    // (each a box two rows deep: a lattice in one plane folds out of it)
    for (j, x) in [0.80f32, 0.42, -0.42, -0.80].iter().enumerate() {
        b.node(&format!("bf{j}lo"), [*x, 0.42, 1.90], 3.0, 0.05);
        b.node(&format!("bf{j}hi"), [*x, 0.58, 1.90], 3.0, 0.05);
        b.node(&format!("bf{j}lb"), [*x, 0.42, 1.81], 3.0, 0.05);
        b.node(&format!("bf{j}hb"), [*x, 0.58, 1.81], 3.0, 0.05);
        b.node(&format!("bb{j}lo"), [*x * 0.9, 0.44, -1.62], 3.0, 0.05);
        b.node(&format!("bb{j}hi"), [*x * 0.9, 0.58, -1.62], 3.0, 0.05);
        b.node(&format!("bb{j}lb"), [*x * 0.9, 0.44, -1.54], 3.0, 0.05);
        b.node(&format!("bb{j}hb"), [*x * 0.9, 0.58, -1.54], 3.0, 0.05);
    }
    for p in ["bf", "bb"] {
        for j in 0..4 {
            let q = [
                b.n(&format!("{p}{j}lo")),
                b.n(&format!("{p}{j}lb")),
                b.n(&format!("{p}{j}hb")),
                b.n(&format!("{p}{j}hi")),
            ];
            b.braced(q, BUMPER);
        }
        for j in 0..3 {
            let q = [
                b.n(&format!("{p}{j}lo")),
                b.n(&format!("{p}{}lo", j + 1)),
                b.n(&format!("{p}{}hi", j + 1)),
                b.n(&format!("{p}{j}hi")),
            ];
            b.braced(q, BUMPER);
            b.quad(q, "steel");
            let back = [
                b.n(&format!("{p}{j}lb")),
                b.n(&format!("{p}{}lb", j + 1)),
                b.n(&format!("{p}{}hb", j + 1)),
                b.n(&format!("{p}{j}hb")),
            ];
            b.braced(back, BUMPER);
            let top = [
                b.n(&format!("{p}{j}hi")),
                b.n(&format!("{p}{}hi", j + 1)),
                b.n(&format!("{p}{}hb", j + 1)),
                b.n(&format!("{p}{j}hb")),
            ];
            b.braced(top, BUMPER);
            b.quad(top, "steel");
            let bottom = [
                b.n(&format!("{p}{j}lo")),
                b.n(&format!("{p}{}lo", j + 1)),
                b.n(&format!("{p}{}lb", j + 1)),
                b.n(&format!("{p}{j}lb")),
            ];
            b.braced(bottom, BUMPER);
        }
        let end = if p == "bf" { 0 } else { st.len() - 1 };
        for (j, s) in [(1, "l"), (2, "r")] {
            let (lo, hi) = (b.n(&format!("{p}{j}lb")), b.n(&format!("{p}{j}hb")));
            let (rb, rt) = (b.n(&format!("rb{s}{end}")), b.n(&format!("rt{s}{end}")));
            b.braced([lo, rb, rt, hi], BUMPER);
            let (flo, fhi) = (b.n(&format!("{p}{j}lo")), b.n(&format!("{p}{j}hi")));
            b.beam(flo, rb, BUMPER);
            b.beam(fhi, rt, BUMPER);
            // and out to its ends, braced back to the rail
            let o = if j == 1 { 0 } else { 3 };
            let (olo, ohi) = (b.n(&format!("{p}{o}lb")), b.n(&format!("{p}{o}hb")));
            b.beam(olo, rb, BUMPER);
            b.beam(ohi, rt, BUMPER);
            b.beam(olo, rt, BUMPER);
        }
    }
    // --- the tub ---
    let tz = [0.78, 0.25, -0.25, -0.70, -1.45];
    for (s, sx) in sides {
        for (i, &z) in tz.iter().enumerate() {
            b.node(&format!("tf{s}{i}"), [sx * 0.78, 0.60, z], 14.0, 0.05);
            b.node(&format!("tt{s}{i}"), [sx * 0.78, 1.08, z], 6.0, 0.05);
        }
    }
    for (s, _) in sides {
        for i in 0..tz.len() - 1 {
            let q = [
                b.n(&format!("tf{s}{i}")),
                b.n(&format!("tf{s}{}", i + 1)),
                b.n(&format!("tt{s}{}", i + 1)),
                b.n(&format!("tt{s}{i}")),
            ];
            b.braced(q, TUB);
            b.quad(q, "olive");
        }
    }
    for i in 0..tz.len() {
        let (fl, fr, tl, tr) = (
            b.n(&format!("tfl{i}")),
            b.n(&format!("tfr{i}")),
            b.n(&format!("ttl{i}")),
            b.n(&format!("ttr{i}")),
        );
        b.beam(fl, fr, TUB);
        b.beam(fl, tr, TUB);
        b.beam(fr, tl, TUB);
        if i == 0 || i == tz.len() - 1 {
            // the firewall and the tailgate
            b.braced([fl, fr, tr, tl], TUB);
            b.quad([fl, fr, tr, tl], "olive");
        }
        if i + 1 < tz.len() {
            let (fl2, fr2) = (b.n(&format!("tfl{}", i + 1)), b.n(&format!("tfr{}", i + 1)));
            b.beam(fl, fr2, TUB);
            b.beam(fr, fl2, TUB);
            b.quad([fl, fr, fr2, fl2], "dark");
        }
    }
    // the tub on the frame: each floor point to the rail's nearest stations
    for (s, _) in sides {
        for (i, &z) in tz.iter().enumerate() {
            let f = b.n(&format!("tf{s}{i}"));
            let mut near: Vec<(f32, usize)> = st
                .iter()
                .enumerate()
                .map(|(j, &zz)| ((zz - z).abs(), j))
                .collect();
            near.sort_by(|a, c| a.0.total_cmp(&c.0));
            for &(_, j) in near.iter().take(2) {
                let t = b.n(&format!("rt{s}{j}"));
                let bo = b.n(&format!("rb{s}{j}"));
                b.beam(f, t, MOUNT);
                b.beam(f, bo, MOUNT);
            }
        }
    }
    // --- the windscreen's frame and the roll bar ---
    for (s, sx) in sides {
        b.node(&format!("ws{s}"), [sx * 0.72, 1.55, 0.66], 3.0, 0.04);
        b.node(&format!("rb{s}"), [sx * 0.72, 1.62, -0.62], 4.0, 0.05);
    }
    let (wsl, wsr) = (b.n("wsl"), b.n("wsr"));
    let (cl, cr) = (b.n("ttl0"), b.n("ttr0"));
    b.beam(wsl, cl, POST);
    b.beam(wsr, cr, POST);
    b.beam(wsl, wsr, POST);
    b.beam(wsl, cr, GLASS);
    b.beam(wsr, cl, GLASS);
    b.beam(wsl, b.n("ttl1"), POST);
    b.beam(wsr, b.n("ttr1"), POST);
    b.quad([cl, cr, wsr, wsl], "glass");
    b.rod(wsl, cl, 0.03, "dark");
    b.rod(wsr, cr, 0.03, "dark");
    b.rod(wsl, wsr, 0.03, "dark");
    let (rbl, rbr) = (b.n("rbl"), b.n("rbr"));
    for (s, top) in [("l", rbl), ("r", rbr)] {
        let (a, c, d) = (
            b.n(&format!("tt{s}3")),
            b.n(&format!("tt{s}4")),
            b.n(&format!("tt{s}2")),
        );
        b.beam(top, a, CAGE);
        b.beam(top, c, CAGE);
        b.beam(top, d, CAGE);
        b.rod(top, a, 0.035, "dark");
        b.rod(top, c, 0.03, "dark");
    }
    b.beam(rbl, rbr, CAGE);
    b.beam(rbl, b.n("ttr3"), CAGE);
    b.beam(rbr, b.n("ttl3"), CAGE);
    b.rod(rbl, rbr, 0.035, "dark");
    // --- the nose: grille, bonnet, fenders ---
    for (s, sx) in sides {
        b.node(&format!("gl{s}"), [sx * 0.46, 0.60, 1.74], 3.0, 0.04);
        b.node(&format!("gh{s}"), [sx * 0.46, 1.00, 1.74], 3.0, 0.04);
    }
    let (gll, glr, ghl, ghr) = (b.n("gll"), b.n("glr"), b.n("ghl"), b.n("ghr"));
    b.braced([gll, glr, ghr, ghl], GRILLE);
    b.quad([gll, glr, ghr, ghl], "dark");
    for (s, lo, hi) in [("l", gll, ghl), ("r", glr, ghr)] {
        let (t0, t1) = (b.n(&format!("rt{s}0")), b.n(&format!("rt{s}1")));
        b.beam(lo, t0, MOUNT);
        b.beam(lo, t1, MOUNT);
        b.beam(hi, t0, GRILLE);
    }
    let hx = [0.56f32, 0.0, -0.56];
    let hz = [0.82f32, 1.25, 1.66];
    for (i, &z) in hz.iter().enumerate() {
        for (j, &x) in hx.iter().enumerate() {
            let y = if j == 1 { 1.09 } else { 1.06 } - if i == 2 { 0.04 } else { 0.0 };
            b.node(&format!("h{i}{j}"), [x, y, z], 2.5, 0.04);
        }
    }
    // (and under it its inner frame, 5 cm down: a flat lattice of beams sags under its own
    // weight, a plate two layers deep does not)
    for (i, &z) in hz.iter().enumerate() {
        for (j, &x) in hx.iter().enumerate() {
            let y = if j == 1 { 1.04 } else { 1.01 } - if i == 2 { 0.04 } else { 0.0 };
            b.node(&format!("u{i}{j}"), [x * 0.95, y, z], 1.0, 0.0);
        }
    }
    for i in 0..3 {
        for j in 0..3 {
            let (h, u) = (b.n(&format!("h{i}{j}")), b.n(&format!("u{i}{j}")));
            b.beam(h, u, SKIN);
            for (di, dj) in [(1usize, 0usize), (0, 1)] {
                if i + di < 3 && j + dj < 3 {
                    let (h2, u2) = (
                        b.n(&format!("h{}{}", i + di, j + dj)),
                        b.n(&format!("u{}{}", i + di, j + dj)),
                    );
                    b.braced([h, h2, u2, u], SKIN);
                }
            }
        }
    }
    for i in 0..2 {
        for j in 0..2 {
            let q = [
                b.n(&format!("h{i}{j}")),
                b.n(&format!("h{i}{}", j + 1)),
                b.n(&format!("h{}{}", i + 1, j + 1)),
                b.n(&format!("h{}{j}", i + 1)),
            ];
            b.braced(q, SKIN);
            b.quad(q, "olive");
            let u = [
                b.n(&format!("u{i}{j}")),
                b.n(&format!("u{i}{}", j + 1)),
                b.n(&format!("u{}{}", i + 1, j + 1)),
                b.n(&format!("u{}{j}", i + 1)),
            ];
            b.braced(u, SKIN);
        }
    }
    // the bonnet's back edge on the cowl, its front on the grille
    let (h00, h01, h02) = (b.n("h00"), b.n("h01"), b.n("h02"));
    for (k, h) in [h00, h01, h02].into_iter().enumerate() {
        b.beam(h, cl, SKIN);
        b.beam(h, cr, SKIN);
        let u = b.n(&format!("u0{k}"));
        b.beam(u, cl, SKIN);
        b.beam(u, cr, SKIN);
        b.beam(u, b.n("tfl0"), SKIN);
        b.beam(u, b.n("tfr0"), SKIN);
    }
    let (h20, h21, h22) = (b.n("h20"), b.n("h21"), b.n("h22"));
    b.beam(h20, ghl, GRILLE);
    b.beam(h21, ghl, GRILLE);
    b.beam(h21, ghr, GRILLE);
    b.beam(h22, ghr, GRILLE);
    for (s, sx) in sides {
        for (i, &z) in hz.iter().enumerate() {
            b.node(&format!("fi{s}{i}"), [sx * 0.55, 0.88, z], 2.0, 0.04);
            b.node(&format!("fo{s}{i}"), [sx * 0.88, 0.88, z], 2.0, 0.04);
        }
    }
    for (s, _) in sides {
        let side = if s == "l" { 0 } else { 2 };
        for i in 0..hz.len() {
            let (fi, fo, hh) = (
                b.n(&format!("fi{s}{i}")),
                b.n(&format!("fo{s}{i}")),
                b.n(&format!("h{i}{side}")),
            );
            b.beam(fi, fo, SKIN);
            b.beam(fi, hh, SKIN);
            if i + 1 < hz.len() {
                let (fi2, fo2, hh2) = (
                    b.n(&format!("fi{s}{}", i + 1)),
                    b.n(&format!("fo{s}{}", i + 1)),
                    b.n(&format!("h{}{side}", i + 1)),
                );
                b.braced([fi, fi2, fo2, fo], SKIN);
                b.quad([fi, fi2, fo2, fo], "olive");
                b.braced([fi, fi2, hh2, hh], SKIN);
                b.quad([fi, fi2, hh2, hh], "olive");
            }
            // held up off the rails
            let rt = b.n(&format!("rt{s}{}", [3usize, 2, 1][i]));
            b.beam(fi, rt, SKIN);
            b.beam(fo, rt, SKIN);
        }
        // the fenders' backs on the tub, their fronts on the grille
        let (fi0, fo0) = (b.n(&format!("fi{s}0")), b.n(&format!("fo{s}0")));
        let (tt0, tf0) = (b.n(&format!("tt{s}0")), b.n(&format!("tf{s}0")));
        b.beam(fo0, tt0, MOUNT);
        b.beam(fo0, tf0, MOUNT);
        b.beam(fi0, tt0, MOUNT);
        let (fi2, fo2) = (b.n(&format!("fi{s}2")), b.n(&format!("fo{s}2")));
        let (gl, gh) = (b.n(&format!("gl{s}")), b.n(&format!("gh{s}")));
        b.beam(fi2, gl, SKIN);
        b.beam(fi2, gh, SKIN);
        b.beam(fo2, gl, SKIN);
    }
    // --- the engine: a block on four mounts ---
    let mut eng = Vec::new();
    for (k, x) in [0.28f32, -0.28].iter().enumerate() {
        for (m, y) in [0.58f32, 0.98].iter().enumerate() {
            for (n, z) in [0.92f32, 1.48].iter().enumerate() {
                eng.push(b.node(&format!("e{k}{m}{n}"), [*x, *y, *z], 24.0, 0.06));
            }
        }
    }
    b.block(&eng, ENGINE);
    // (and solid: the bonnet folded down through it, the engine standing up out of the fold)
    b.solid([
        eng[0], eng[1], eng[2], eng[3], eng[4], eng[5], eng[6], eng[7],
    ]);
    let e = |k: usize, m: usize, n: usize| eng[k * 4 + m * 2 + n];
    for (k, s, o) in [(0usize, "l", "r"), (1, "r", "l")] {
        for (n, i) in [(0usize, 2usize), (1, 1)] {
            let (t, to) = (b.n(&format!("rt{s}{i}")), b.n(&format!("rt{o}{i}")));
            let (bo, boo) = (b.n(&format!("rb{s}{i}")), b.n(&format!("rb{o}{i}")));
            b.beam(e(k, 0, n), t, ENGINE_MOUNT);
            b.beam(e(k, 0, n), to, ENGINE_MOUNT);
            b.beam(e(k, 0, n), bo, ENGINE_MOUNT);
            b.beam(e(k, 0, n), boo, ENGINE_MOUNT);
        }
    }
    for q in [
        [e(0, 0, 0), e(0, 0, 1), e(0, 1, 1), e(0, 1, 0)],
        [e(1, 0, 0), e(1, 0, 1), e(1, 1, 1), e(1, 1, 0)],
        [e(0, 1, 0), e(0, 1, 1), e(1, 1, 1), e(1, 1, 0)],
        [e(0, 0, 1), e(1, 0, 1), e(1, 1, 1), e(0, 1, 1)],
    ] {
        b.quad(q, "dark");
    }
    // --- seats and the spare at the back ---
    for (s, sx) in sides {
        let seat = b.node(&format!("seat{s}"), [sx * 0.38, 0.95, -0.15], 45.0, 0.0);
        for n in [
            format!("tf{s}1"),
            format!("tf{s}2"),
            format!("rt{s}4"),
            format!("rt{s}5"),
        ] {
            let t = b.n(&n);
            b.beam(seat, t, MOUNT);
        }
    }
    let spare = b.node("spare", [0.0, 0.98, -1.62], 22.0, 0.3);
    for n in ["ttl4", "ttr4", "tfl4", "tfr4"] {
        let t = b.n(n);
        b.beam(spare, t, MOUNT);
    }
    // --- the axles: solid, each on two trailing links, an upper link and a cross rod ---
    for (a, z, link_st, mid) in [("f", 1.05f32, 3usize, "xf"), ("r", -1.05, 6, "xr")] {
        let toward = if a == "f" { 1.0 } else { -1.0 };
        let mut hubs = Vec::new();
        for (s, sx) in sides {
            let o = b.node(&format!("ho{a}{s}"), [sx * 0.80, 0.36, z], 20.0, 0.30);
            let i = b.node(&format!("hi{a}{s}"), [sx * 0.54, 0.36, z], 15.0, 0.0);
            hubs.push((s, o, i));
        }
        let da = b.node(
            &format!("da{a}"),
            [0.0, 0.24, z + 0.10 * toward],
            16.0,
            0.06,
        );
        let db = b.node(&format!("db{a}"), [0.0, 0.48, z - 0.10 * toward], 5.0, 0.0);
        let ids: Vec<u32> = hubs
            .iter()
            .flat_map(|&(_, o, i)| [o, i])
            .chain([da, db])
            .collect();
        b.block(&ids, AXLE);
        let (_, ol, il) = hubs[0];
        let (_, or, ir) = hubs[1];
        b.rod(ol, or, 0.05, "dark");
        // the links
        // (each from a bracket below its rail: from the rail itself, level with the hub or
        // above it, an axle rising on the outside of a turn swung its wheel into the turn, and
        // the car wound itself round, 80° in 10 s of a straight line)
        for &(s, _, i) in &hubs {
            let sx = if s == "l" { 1.0 } else { -1.0 };
            let o = if s == "l" { "r" } else { "l" };
            let p = b.node(
                &format!("lp{a}{s}"),
                [sx * 0.46, 0.25, st[link_st]],
                3.0,
                0.04,
            );
            for n in [
                format!("rb{s}{link_st}"),
                format!("rt{s}{link_st}"),
                format!("rb{s}{}", link_st - 1),
                format!("rb{s}{}", link_st + 1),
                format!("rb{o}{link_st}"),
            ] {
                let t = b.n(&n);
                b.beam(p, t, CROSS);
            }
            b.beam(i, p, LINK);
            b.rod(i, p, 0.025, "dark");
        }
        // two upper links in a V from the axle's top to the rails, holding it square across
        // (a single rod across from one side twisted it 0.1° standing, and it drove a curve)
        let _ = (mid, il, ir);
        let axle_st = if a == "f" { 2 } else { 7 };
        for s in ["l", "r"] {
            let t = b.n(&format!("rt{s}{link_st}"));
            b.beam(db, t, LINK);
            b.rod(db, t, 0.02, "dark");
        }
        // the springs, from each inner hub up to a perch on the frame
        for &(s, _, i) in &hubs {
            let sx = if s == "l" { 1.0 } else { -1.0 };
            let perch = b.node(&format!("perch{a}{s}"), [sx * 0.54, 0.82, z], 2.0, 0.0);
            // (braced to its rail and across to the other: held only to points in one plane it
            // folded through it)
            let o = if s == "l" { "r" } else { "l" };
            for n in [
                format!("rt{s}{axle_st}"),
                format!("rt{s}{}", axle_st - 1),
                format!("rt{s}{}", axle_st + 1),
                format!("rb{s}{axle_st}"),
                format!("rt{o}{axle_st}"),
                format!("rb{o}{axle_st}"),
            ] {
                let t = b.n(&n);
                b.beam(perch, t, CROSS);
            }
            b.rod(i, perch, 0.04, "steel");
        }
    }
    // the springs' loads: what each axle carries, from where the mass lies
    let mass: f32 = b.nodes.iter().map(|n| n.m).sum();
    let zc = b.nodes.iter().map(|n| n.m * n.x.z).sum::<f32>() / mass;
    let front_share = ((zc + 1.05) / 2.10).clamp(0.2, 0.8);
    let unsprung = |b: &Builder, a: &str| -> f32 {
        ["hol", "hor", "hil", "hir"]
            .iter()
            .map(|n| format!("{}{}{}", &n[..2], a, &n[2..]))
            .chain([format!("da{a}"), format!("db{a}")])
            .map(|n| b.nodes[b.n(&n) as usize].m)
            .sum()
    };
    for (a, share) in [("f", front_share), ("r", 1.0 - front_share)] {
        let load = ((mass * share - unsprung(&b, a)) * 9.81 / 2.0).max(0.0);
        for s in ["l", "r"] {
            let (i, p) = (b.n(&format!("hi{a}{s}")), b.n(&format!("perch{a}{s}")));
            b.spring(p, i, 32000.0, 2200.0, load, 0.10, 0.12);
        }
        for s in ["l", "r"] {
            let (o, i) = (b.n(&format!("ho{a}{s}")), b.n(&format!("hi{a}{s}")));
            b.wheel(i, o, 0.36, 0.26, a == "f", true, 1.0);
        }
    }
    for n in 0..b.nodes.len() as u32 {
        b.set_mu(n, 0.5);
    }
    let drive = Drivetrain {
        torque: 190.0,
        idle: 750.0,
        redline: 4800.0,
        ratios: vec![3.6, 2.1, 1.45, 1.05, 0.82],
        reverse: -3.6,
        final_drive: 4.9,
        shift: [4000.0, 1900.0],
        brake: 1500.0,
        hand_brake: 3000.0,
        steer: 32f32.to_radians(),
    };
    b.build(["tfl1", "tfr1", "tfl3", "tfr3"], drive, at, heading)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle::new_world;
    use oxijolt::BodySettings;
    use std::time::Instant;

    const DT: f32 = 1.0 / 60.0;

    fn world() -> PhysicsWorld {
        let mut w = new_world(2).expect("a world");
        let ground = Shape::new_box(oxijolt::Vec3::new(300.0, 1.0, 300.0)).expect("a box");
        w.create_body(
            &ground,
            &BodySettings::new_static()
                .position(RVec3::new(0.0, -1.0, 0.0))
                .friction(0.9),
        )
        .expect("the ground");
        w
    }

    fn wall(w: &mut PhysicsWorld, z: f32) {
        let s = Shape::new_box(oxijolt::Vec3::new(3.0, 1.5, 0.5)).expect("a box");
        w.create_body(
            &s,
            &BodySettings::new_static().position(RVec3::new(0.0, 1.5, (z + 0.5).into())),
        )
        .expect("a wall");
    }

    /// A point of it in its frame now, against where it was built.
    fn moved(j: &BeamBody, name: &str) -> Vec3 {
        let i = j.names[name] as usize;
        j.local_points()[i] - j.shape[i]
    }

    fn local(j: &BeamBody, name: &str) -> Vec3 {
        j.local_points()[j.names[name] as usize]
    }

    #[test]
    fn jeep3_stands() {
        let mut w = world();
        let mut j = jeep3(Vec3::ZERO, 0.0);
        // (parked: its brakes on. Free, its wheels and axles rocked 2.5 mm at 3 Hz)
        j.set_controls(Controls {
            brake: 1.0,
            hand: 1.0,
            ..Default::default()
        });
        println!(
            "JEEP3 {} points, {} beams, {:.0} kg, stiffest ωh {:.2}",
            j.nodes.len(),
            j.beams.len(),
            j.mass(),
            j.stiffest(DT)
        );
        let t0 = Instant::now();
        for _ in 0..600 {
            j.step(&mut w, DT);
            let _ = w.step(DT).expect("a step");
        }
        let ms = t0.elapsed().as_secs_f32() * 1000.0 / 600.0;
        let fastest = j.nodes.iter().map(|n| n.v.length()).fold(0.0, f32::max);
        let (o, r) = j.frame();
        println!(
            "JEEP3 stood 10 s: frame at {:.3} m (built 0.60), tilted {:.2}°, fastest point {:.4} m/s, bent {:.4} m, {} broken, wheels' loads {:?} N, {ms:.3} ms a tick",
            o.y,
            (r * Vec3::Y).angle_between(Vec3::Y).to_degrees(),
            fastest,
            j.bent(),
            j.broken,
            j.wheels.iter().map(|w| w.load.round()).collect::<Vec<_>>(),
        );
        assert!(o.y > 0.45 && o.y < 0.75);
        assert!(j.stiffest(DT) < 1.5);
        assert!(fastest < 0.05);
        assert!(j.bent() < 0.01);
    }

    #[test]
    fn jeep3_drives() {
        let mut w = world();
        let mut j = jeep3(Vec3::ZERO, 0.0);
        for _ in 0..60 {
            j.step(&mut w, DT);
            let _ = w.step(DT).expect("a step");
        }
        j.set_controls(Controls {
            throttle: 1.0,
            ..Default::default()
        });
        let mut at = Vec::new();
        for t in 0..600 {
            j.step(&mut w, DT);
            let _ = w.step(DT).expect("a step");
            if t % 60 == 59 {
                at.push((j.forward_speed() * 3.6).round());
                let (o, r) = j.frame();
                let yaw = (r * Vec3::Z).x.atan2((r * Vec3::Z).z).to_degrees();
                let ayaw = |a: &str| {
                    let d = r.inverse() * (j.at(&format!("ho{a}l")) - j.at(&format!("ho{a}r")));
                    d.z.atan2(d.x).to_degrees()
                };
                println!(
                    "JEEP3 drive t {:.0}: x {:+.2} yaw {yaw:+.2}° axles {:+.2}° {:+.2}° slips {:?} loads {:?}",
                    (t + 1) as f32 / 60.0,
                    o.x,
                    ayaw("f"),
                    ayaw("r"),
                    j.wheels
                        .iter()
                        .map(|w| (w.slip * 100.0).round() / 100.0)
                        .collect::<Vec<_>>(),
                    j.wheels.iter().map(|w| w.load.round()).collect::<Vec<_>>()
                );
            }
        }
        let (o, _) = j.frame();
        println!(
            "JEEP3 full throttle 10 s: km/h each second {at:?}, gear {}, {:.0} rpm, {:.2} m off its line, bent {:.4} m",
            j.gear,
            j.rpm,
            o.x,
            j.bent()
        );
        // slowed to 30 km/h, then full left
        j.set_controls(Controls {
            brake: 0.6,
            ..Default::default()
        });
        for _ in 0..600 {
            j.step(&mut w, DT);
            let _ = w.step(DT).expect("a step");
            if j.forward_speed() < 30.0 / 3.6 {
                break;
            }
        }
        j.set_controls(Controls {
            steer: 1.0,
            throttle: 0.15,
            ..Default::default()
        });
        let (_, r0) = j.frame();
        for _ in 0..180 {
            j.step(&mut w, DT);
            let _ = w.step(DT).expect("a step");
        }
        let (_, r1) = j.frame();
        let turned = (r0 * Vec3::Z)
            .with_y(0.0)
            .angle_between((r1 * Vec3::Z).with_y(0.0))
            .to_degrees();
        println!(
            "JEEP3 steered full left 3 s: turned {turned:.0}°, at {:.0} km/h",
            j.forward_speed() * 3.6
        );
        assert!(at.last().copied().unwrap_or(0.0) > 40.0);
        assert!(turned > 30.0);
    }

    fn crash(kmh: f32) {
        let mut w = world();
        let mut j = jeep3(Vec3::ZERO, 0.0);
        for _ in 0..60 {
            j.step(&mut w, DT);
            let _ = w.step(DT).expect("a step");
        }
        wall(&mut w, 4.5);
        let v = kmh / 3.6;
        for n in &mut j.nodes {
            n.v += Vec3::Z * v;
        }
        for wh in &mut j.wheels {
            wh.spin = v / wh.radius;
        }
        j.peak_g = 0.0;
        let bumper0 = (local(&j, "bf1lo") + local(&j, "bf2lo")) * 0.5;
        let wb =
            |j: &BeamBody, s: &str| j.at(&format!("hof{s}")).distance(j.at(&format!("hor{s}")));
        let (wbl, wbr) = (wb(&j, "l"), wb(&j, "r"));
        let mut stopped = None;
        let mut t = 0.0;
        let t0 = Instant::now();
        for _ in 0..240 {
            j.step(&mut w, DT);
            let _ = w.step(DT).expect("a step");
            t += DT;
            if stopped.is_none() && j.forward_speed() < 0.5 {
                stopped = Some(t);
            }
        }
        let ms = t0.elapsed().as_secs_f32() * 1000.0 / 240.0;
        let bumper = (local(&j, "bf1lo") + local(&j, "bf2lo")) * 0.5;
        let axle = j.at("hofl") - j.at("hofr");
        let (_, r) = j.frame();
        let toe = (r.inverse() * axle)
            .with_y(0.0)
            .angle_between(Vec3::X)
            .to_degrees();
        let engine = ["e000", "e001", "e100", "e101"]
            .iter()
            .map(|n| moved(&j, n))
            .sum::<Vec3>()
            / 4.0;
        let gap0 = 4.5 - 1.90;
        let stop = stopped.map_or(f32::NAN, |s| s - gap0 / v);
        println!(
            "JEEP3 into a wall at {kmh} km/h: the nose {:.2} m shorter, the engine {:.2} m back, wheelbase left {:+.3} right {:+.3} m, front axle turned {toe:.1}°, rails' front ends {:+.3} m up, stopped {:.3} s after touching (mean {:.0} g), peak {:.0} g a tick, bent {:.2} m in all, {} beams broken, {ms:.3} ms a tick",
            bumper0.z - bumper.z,
            -engine.z,
            wb(&j, "l") - wbl,
            wb(&j, "r") - wbr,
            moved(&j, "rtl0").y,
            stop,
            v / stop / 9.81,
            j.peak_g,
            j.bent(),
            j.broken,
        );
        assert!(j.nodes.iter().all(|n| n.x.is_finite()));
    }

    #[test]
    fn jeep3_into_a_wall_at_30() {
        crash(30.0);
    }

    #[test]
    fn jeep3_into_a_wall_at_50() {
        crash(50.0);
    }
}

#[cfg(test)]
mod look {
    use super::*;
    use oxijolt::BodySettings;

    #[test]
    #[ignore]
    fn jeep3_look_standing() {
        let mut w = crate::vehicle::new_world(2).expect("a world");
        let ground = Shape::new_box(oxijolt::Vec3::new(300.0, 1.0, 300.0)).expect("a box");
        w.create_body(
            &ground,
            &BodySettings::new_static().position(RVec3::new(0.0, -1.0, 0.0)),
        )
        .expect("ground");
        let mut j = jeep3(Vec3::ZERO, 0.0);
        if std::env::var("LOOK_BRAKE").is_ok() {
            j.set_controls(Controls {
                brake: 1.0,
                ..Default::default()
            });
        }
        let secs: f32 = std::env::var("LOOK_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(10.0);
        for t in 0..(secs * 60.0) as u32 {
            j.step(&mut w, 1.0 / 60.0);
            let _ = w.step(1.0 / 60.0).expect("step");
            if t % 30 == 0 {
                let (o, _) = j.frame();
                print!("{:.3} ", o.y);
            }
        }
        println!();
        let dar = j.names["dar"] as usize;
        let x0 = j.nodes[dar].x;
        for _ in 0..12 {
            j.step(&mut w, 1.0 / 60.0);
            let _ = w.step(1.0 / 60.0).expect("step");
            let n = j.nodes[dar];
            print!(
                "[{:+.3} {:+.2}mm hub {:+.3} frame {:+.3} vz {:+.3}] ",
                n.v.y,
                (n.x - x0).y * 1000.0,
                j.nodes[j.names["horl"] as usize].v.y,
                j.nodes[j.names["tfl3"] as usize].v.y,
                j.velocity().z
            );
        }
        println!();
        for b in &j.beams {
            if let Give::Spring { lo, hi } = b.give {
                let len = j.nodes[b.a as usize].x.distance(j.nodes[b.b as usize].x);
                println!(
                    "spring len {len:.3} lo {lo:.3} hi {hi:.3} rest {:.3}",
                    b.rest
                );
            }
        }
        let pts = j.local_points();
        let mut by_name: Vec<(&String, &u32)> = j.names.iter().collect();
        by_name.sort_by(|a, b| {
            j.nodes[*b.1 as usize]
                .v
                .length()
                .total_cmp(&j.nodes[*a.1 as usize].v.length())
        });
        by_name.truncate(8);
        for (name, &i) in by_name {
            let d = pts[i as usize] - j.shape[i as usize];
            let v = j.nodes[i as usize].v.length();
            if d.length() > 0.03 || v > 0.05 {
                println!(
                    "{name:8} moved {:+.3} {:+.3} {:+.3}  speed {v:.3}",
                    d.x, d.y, d.z
                );
            }
        }
        println!("mass {:.0}", j.mass());
    }
}
