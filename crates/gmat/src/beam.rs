//! Node-and-beam bodies (D-39; the owner, 2026-11-02: "the goal isn't a full beamng car, but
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
//! curve of slip, less on ground that grips less (`ground_grip`), its spin turned by the
//! engine, the brakes and the road.

use std::collections::{HashMap, HashSet};

use glam::{Mat3, Quat, Vec3};
use oxijolt::{
    BodyId, CollideShape, MotionType, ObjectLayer, PhysicsWorld, QueryFilter, RVec3, RayCast, Shape,
};

/// The v4 jeep, built round a ladder frame (its own file).
pub mod jeep4;
pub use jeep4::jeep4;
/// Lamps drawn on the skin, carried by its points (their own file).
mod marks;
pub use marks::Mark;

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
/// The engine runs whole until shoved this far in its frame (m), and dies at the second.
const ENGINE_OK: f32 = 0.03;
/// How long a free engine (in neutral) takes to run most of the way to what the throttle
/// asks, s.
const REV_TIME: f32 = 0.35;
const ENGINE_DEAD: f32 = 0.20;
/// A metal beam pulled out past this many times its length as made tears (D-71): bent past its
/// force it yields and keeps the bend, and its give hardens only slowly as it goes; a whole
/// beam was found pulled out to 5.1 times its length (the v4 into a pole at 120 km/h).
const TEAR_STRETCH: f32 = 2.0;
/// No point moves faster than this against its body's middle, m/s (D-71): squeezed between a
/// plow and the road, points of the v4 were thrown at 59 m/s and its beams tore round them.
const FASTEST_POINT: f32 = 100.0;
/// A point every beam of which has torn (debris) meets the world with at least this radius, m:
/// one inside the car meets nothing, and torn free would fall through the ground (D-71).
const LOOSE_RADIUS: f32 = 0.03;
/// The most a person on foot pushes a body, N.
const PERSON_PUSH: f32 = 400.0;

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

/// How a solid axle's hubs are braced off its line ([`Builder::brace_axle`], D-60).
#[derive(Clone, Copy, Debug)]
pub struct Brace {
    pub ahead: f32,
    pub under: f32,
    pub mass: f32,
    pub outer: Stuff,
    pub inner: Stuff,
    pub tie: Stuff,
    pub shift: f32,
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
    /// What it takes off a wheel's grip (`ground_grip`); 1 but for a wheel's ground.
    grip: f32,
    /// Its body's place in [`BeamBody::movers`] (a point's or an edge's touch of a body that
    /// moves when pushed), `NO_MOVER` for the rest.
    mover: usize,
}

const NO_MOVER: usize = usize::MAX;

/// A body of the world that moves when pushed, met by a point or an edge this tick (D-71): its
/// inverse mass, and the velocity and the way its surfaces have gained within the tick from
/// what the points pushed. It was a wall for the tick, moving as it had been: a beam car met a
/// zombie's leg as a wall, and the whole tick's push went to it at the tick's end, more than
/// Jolt takes for a light part.
#[derive(Clone, Copy, Debug)]
struct Mover {
    body: BodyId,
    inv_mass: f32,
    dv: Vec3,
    dx: Vec3,
    /// The share of their inverse mass the car's points meet it with: 1, or `soft_scale` for
    /// one the game calls soft (D-93: flesh, which the car feels as if it were heavier).
    scale: f32,
}

/// The beam cars as they were before D-71 (`GMAT_OLD_BEAMS=1`, read as each is built): the
/// bodies they meet walls for the tick, a push Jolt refuses dropped, and none of the fail-safes
/// (a beam torn by its stretch, a point held to `FASTEST_POINT`, debris meeting the world, a
/// point not finite put back).
pub fn old_beams() -> bool {
    std::env::var("GMAT_OLD_BEAMS").is_ok_and(|v| v == "1")
}

/// How far a tyre slips across, as a share of its speed along, for 0.71 of its grip across
/// (`Wheel::corner`): its cornering stiffness is its grip over this, 16.7 of its load a
/// radian. It was 0.12, 8.3 of its load a radian, half a road tyre's: a turn held at 100 km/h
/// slid the v4 jeep 9.4° where 0.06 slides it 4.0° (D-60).
pub const CORNER: f32 = 0.06;
/// What it was before D-60.
const CORNER_WAS: f32 = 0.12;

/// The beam cars as they handled before D-60 (`GMAT_OLD_HANDLING=1`, read as each is built):
/// their hubs not braced off their axles' lines (toed 5° by their own load), their tyres
/// slipping across twice as far, and in the game neither D-26's rear grip nor its rear
/// brakes.
pub fn old_handling() -> bool {
    std::env::var("GMAT_OLD_HANDLING").is_ok_and(|v| v == "1")
}

/// The friction of ground a wheel grips fully on: the town's (its ground 0.9, its kerbs and
/// buildings 0.8).
pub const FULL_GRIP: f32 = 0.8;

/// A wheel's grip on `body`, as a share of its own: on ground (a static body) whose friction
/// is under `FULL_GRIP`, the square root of the two's ratio, as Jolt's wheels
/// combine a tyre's friction with the ground's (mud at 0.12 leaves 0.39 of it, D-54); on the
/// town's ground and on anything that moves, all of it, as before.
fn ground_grip(world: &PhysicsWorld, body: BodyId) -> f32 {
    world.body(body).map_or(1.0, |b| {
        if b.motion_type() == MotionType::Static {
            (b.friction().clamp(0.0, FULL_GRIP) / FULL_GRIP).sqrt()
        } else {
            1.0
        }
    })
}

/// A point, or a point along one of its faces' edges (`t` of the way from `a` to `b`), on a
/// surface of the world for the tick; `r` kept off it.
struct Touch {
    a: u32,
    b: u32,
    t: f32,
    r: f32,
    mu: f32,
    at: Surface,
    imp: Vec3,
}

/// A point of one body near a triangle of another, or of its own, found once a tick: kept
/// `gap` off the side of it it was on (`side`) for the tick's substeps.
struct Pinch {
    pa: usize,
    node: u32,
    pb: usize,
    tri: [u32; 3],
    side: f32,
    gap: f32,
    mu: f32,
}

/// What [`BeamBody::shove`] did to a capsule (a player on foot): how far it was pushed out
/// of the body, its velocity after, and how fast the body itself closed on it.
#[derive(Clone, Copy, Debug)]
pub struct Shove {
    pub push: Vec3,
    pub vel: Vec3,
    pub closing: f32,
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
    /// Its grip across as a share of `grip` (1 as built; the game's rear wheels grip more
    /// across, D-26, D-60): a friction ellipse.
    pub across: f32,
    /// How far it slips across, as a share of its speed along, for 0.71 of its grip across
    /// ([`CORNER`]).
    pub corner: f32,
    /// Its grip shared between along and across (true as built, as it always was: what it asks
    /// of both together held to one grip, the friction ellipse above); false holds each to its
    /// own whatever the other does, as Jolt's tyre does (play's `shared_grip` setting at none,
    /// D-110's 2026-11-06 addition).
    pub shared: bool,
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
    /// The rear brakes as a share of the front ones (1 as built; the game's 0.5, D-26, D-60).
    pub rear_brake: f32,
    /// The front wheels' most steer, radians.
    pub steer: f32,
}

/// How a car's engine is hurt, by car: what of its engine's points [`BeamBody::engine`] reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EngineHurt {
    /// Shoved back toward the firewall in its frame: whole until `ok` m, dead at `dead`
    /// (the v3 jeep, D-40).
    Shove { ok: f32, dead: f32 },
    /// Shoved back, it falls from whole at `ok` m to `limp` of its power at `limp_at` and runs
    /// on there; only its block crushed kills it: whole until one of the block's beams is
    /// bent `crush_ok` of its length shorter, dead at `crush_dead` (the v4 jeep).
    Limp {
        ok: f32,
        limp_at: f32,
        limp: f32,
        crush_ok: f32,
        crush_dead: f32,
    },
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
    /// Shifted by hand (`set_gear`): the gearbox neither shifts itself nor goes to reverse
    /// or first for the driver's asks.
    pub manual: bool,
    /// The steer the front wheels are at, radians (left positive).
    pub steered: f32,
    touches: Vec<Touch>,
    movers: Vec<Mover>,
    /// Bodies of the world that meet it as walls for the tick though they move (a car's, a
    /// post held to the ground): what holds them is heavier than they are (D-71). The game
    /// sets them each tick.
    pub held: HashSet<BodyId>,
    /// Its points' mean velocity this tick, and the fail-safes' counts since built (D-71):
    /// points held to `FASTEST_POINT`, points put back for not being finite.
    mean_v: Vec3,
    pub clamped: u32,
    pub rescued: u32,
    loose_at: u32,
    /// Whether it meets the world as D-71 has it: a body it meets answering with its own mass
    /// within the tick, a refused push split, the fail-safes (`old_beams`).
    pushes_back: bool,
    /// Pushes Jolt refused at their point since built (handed on at the body's middle, with
    /// as much of their turn as it takes), and what of them never reached a body, N·s.
    pub refused: u32,
    pub lost: f32,
    spheres: HashMap<u32, Shape>,
    /// Bodies its points do not meet (its riders' own, say).
    pub ignore: Vec<BodyId>,
    /// If set, of what moves its points meet only these (D-202 step two, a cabin cage: other
    /// vehicles' parts, the static world always; the rest meets the cabin's panels).
    pub only: Option<std::sync::Arc<HashSet<BodyId>>>,
    /// Whether it looks once round all its points first and, finding nothing it may meet there,
    /// looks no further this tick (D-202 step two, a cabin cage; off as built).
    pub look_first: bool,
    /// Layers its points meet (all if empty).
    pub layers: Vec<ObjectLayer>,
    /// Layers its wheels stand on (all if empty; the game leaves out flesh, which a tyre
    /// presses softly instead, D-93).
    pub wheel_layers: Vec<ObjectLayer>,
    /// Bodies its points meet with `soft_scale` of their own inverse mass, as if the car were
    /// that many times heavier (D-93: the game's flesh, which bumps the car less); 1 as built.
    pub soft: HashSet<BodyId>,
    pub soft_scale: f32,
    /// The frame's velocity last tick and the hardest it stopped since asked, in g.
    last_vel: Vec3,
    pub peak_g: f32,
    /// Beams broken since built.
    pub broken: u32,
    /// Solid blocks of it the rest of it cannot pass into (the engine): eight points each, the
    /// i-th at side i / 4 (+x first), height (i / 2) % 2 (low first), length i % 2 (back first).
    pub solids: Vec<[u32; 8]>,
    /// The edges of its faces that meet the world as capsules, so a pole cannot pass between
    /// two points.
    pub edges: Vec<(u32, u32)>,
    capsules: HashMap<(u32, u32), Shape>,
    /// Its faces as triangles; what each point is beamed to; the pairs of a point and a
    /// triangle of its own that touch as built (never pushed apart).
    tris: Vec<[u32; 3]>,
    links: Vec<Vec<u32>>,
    rest_near: HashSet<(u32, u32)>,
    /// The engine's points: how far they are shoved from where they were built is the
    /// engine's damage.
    pub engine_nodes: Vec<u32>,
    /// Forces from outside on its points through the next tick's substeps, N (the gravity
    /// wand's hold, `BeamBody::pull`); let go of when the tick ends.
    pub pulls: Vec<(u32, Vec3)>,
    /// How that damage is read.
    pub engine_hurt: EngineHurt,
    /// Its engine blew (turned too far past its redline, D-47): it runs no more.
    pub blown: bool,
    /// Points drawn but not simulated (its lamps' corners, [`Mark`]), after its own in
    /// [`BeamBody::drawn`]; and the triangles drawn over them (indices into those points),
    /// which nothing meets.
    pub marks: Vec<Mark>,
    pub decals: Vec<Face>,
    /// Points held to a rigid body that moves them, and that body this tick (softcar lab, D-202);
    /// what the beams pushed on those points through the tick (N·s) and its turn about the body's
    /// place (N·m·s), for the game to hand that body.
    pub anchors: Vec<Anchor>,
    pub host: Option<Host>,
    pub anchor_imp: Vec3,
    pub anchor_turn: Vec3,
    /// That turn about where the host was at the tick's start, `Host::p` (N·m·s).
    pub anchor_turn_p: Vec3,
    /// What a held point weighs against what it touches (kg; 0, its own mass): the host's, so
    /// another car meets a held point as it would the host, and what the touch pushes on it goes
    /// to the host with what the beams push (D-202 step two, round nine: a cage's points along
    /// its sills).
    pub held_mass: f32,
    /// No air on its points (softcar lab, D-202: a frame inside a car's shell, which the rigid
    /// car's own air does not push either).
    pub still_air: bool,
    /// Its points and edges rub on a Jolt body as two Jolt bodies rub: their friction and the
    /// body's combined as Jolt combines them (the square root of the product), not their own
    /// alone (a car's cabin cage, which stands in for the panels' skin where it meets another
    /// vehicle: at its own 0.6 it gripped a plow's polished blade, friction 0.1, that a panel
    /// slides along at 0.24, and a car caught on the blade, softcar2-on, D-202).
    pub rub_as_jolt: bool,
    /// Jolt's linear damping on its points instead (per second; 0 as built): a frame standing in
    /// for a car's panels slows as their bodies did (Jolt's 0.05 on 137 kg of the sedan's shell
    /// held its top at 90.6 mph; without it 99.4).
    pub damping: f32,
    /// Its substeps a tick ([`SUBSTEPS`] unless set; D-202's addition: the softcar lab's mesh
    /// sedan, its beams governed to what fewer substeps hold).
    pub substeps: u32,
    /// Whether `govern` softens a beam's bending and breaking forces as it softens its spring, so
    /// it yields at the same stretch (D-202's addition, the mesh sedan: softened 100 times and
    /// yielding at its old force, a panel was jelly that never kept a dent).
    pub govern_yield: bool,
}

/// A point held to a rigid body (softcar lab, D-202): a beam frame inside a Jolt car's shell, its
/// feet on the chassis. `local` is where on the body, in its frame.
#[derive(Clone, Copy, Debug)]
pub struct Anchor {
    pub node: u32,
    pub local: Vec3,
}

/// The rigid body anchored points follow through a tick (softcar lab, D-202): its place,
/// rotation, velocity and spin at the tick's start.
#[derive(Clone, Copy, Debug)]
pub struct Host {
    pub p: Vec3,
    pub r: Quat,
    pub v: Vec3,
    pub w: Vec3,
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
    engine: Vec<u32>,
    marks: Vec<Mark>,
    decals: Vec<Face>,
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
            engine: Vec::new(),
            marks: Vec::new(),
            decals: Vec::new(),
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

    /// Braces a solid axle's hubs off its line (D-60). Its four hub points (each side's outer
    /// and inner, `hubs`: side, outer, inner) lie on one line, and only its middle's two (`da`
    /// low and ahead, `db` high and behind) stand off it, near the middle: an outer hub point
    /// hung on beams nearly along their length, and its tyre's load lifted it and swung it
    /// along the car (on the v4 jeep standing, 26 mm up and 22 to 26 mm along: its front wheels
    /// toed in 5.4°, its rear out 4.8°). Each hub gets two points beside the middle of its
    /// own two, `b.ahead` m along the car (behind, negative) and `b.under` m below, beamed to
    /// its outer point (`b.outer`), its inner (`b.inner`) and each other (`b.outer`): with its
    /// two points, a block. The axle's points off its line, the middle's two and the hubs'
    /// four, are tied as a block of their own (`b.tie`): the middle's two alone, nearly
    /// opposite across the line, could swing about it. The new points weigh `b.mass` each,
    /// taken from the outer hub point, and `b.shift` kg goes from `da` to `db` (whose beams
    /// the solver otherwise softens), so the axle weighs what it did. The new points are
    /// `kh{axle}{side}` (along) and `kv{axle}{side}` (below).
    pub fn brace_axle(
        &mut self,
        axle: &str,
        hubs: [(&str, u32, u32); 2],
        da: u32,
        db: u32,
        b: Brace,
    ) {
        let mut off = vec![da, db];
        for (side, outer, inner) in hubs {
            let mid = (self.nodes[outer as usize].x + self.nodes[inner as usize].x) * 0.5;
            self.nodes[outer as usize].m -= 2.0 * b.mass;
            let h = self.node(
                &format!("kh{axle}{side}"),
                (mid + Vec3::Z * b.ahead).into(),
                b.mass,
                0.0,
            );
            let v = self.node(
                &format!("kv{axle}{side}"),
                (mid - Vec3::Y * b.under).into(),
                b.mass,
                0.0,
            );
            for k in [h, v] {
                self.beam(k, outer, b.outer);
                self.beam(k, inner, b.inner);
            }
            self.beam(h, v, b.outer);
            off.extend([h, v]);
        }
        self.block(&off, b.tie);
        self.nodes[da as usize].m -= b.shift;
        self.nodes[db as usize].m += b.shift;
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
            across: 1.0,
            corner: if old_handling() { CORNER_WAS } else { CORNER },
            shared: true,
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

    /// The engine's points (its damage is how far they are shoved).
    pub fn engine(&mut self, ids: &[u32]) {
        self.engine = ids.to_vec();
    }

    pub fn set_mu(&mut self, id: u32, mu: f32) {
        self.nodes[id as usize].mu = mu;
    }

    /// Point `id`'s sphere against the world (m; 0, it meets nothing).
    pub fn set_radius(&mut self, id: u32, r: f32) {
        self.nodes[id as usize].r = r;
    }

    /// The body, its frame taken from four points (front left, front right, back left, back
    /// right), its points as given placed against `at`, turned `heading` radians about the
    /// vertical.
    pub fn build(self, frame: [&str; 4], drive: Drivetrain, at: Vec3, heading: f32) -> BeamBody {
        let frame_nodes = frame.map(|n| self.n(n));
        let own = self.nodes.len() as u32;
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
            manual: false,
            rpm: 0.0,
            steered: 0.0,
            touches: Vec::new(),
            movers: Vec::new(),
            held: HashSet::new(),
            mean_v: Vec3::ZERO,
            clamped: 0,
            rescued: 0,
            loose_at: 0,
            pushes_back: !old_beams(),
            refused: 0,
            lost: 0.0,
            spheres: HashMap::new(),
            ignore: Vec::new(),
            only: None,
            look_first: false,
            layers: Vec::new(),
            wheel_layers: Vec::new(),
            soft: HashSet::new(),
            soft_scale: 1.0,
            last_vel: Vec3::ZERO,
            peak_g: 0.0,
            broken: 0,
            solids: self.solids,
            edges: Vec::new(),
            capsules: HashMap::new(),
            tris: Vec::new(),
            links: Vec::new(),
            rest_near: HashSet::new(),
            engine_nodes: self.engine,
            pulls: Vec::new(),
            engine_hurt: EngineHurt::Shove {
                ok: ENGINE_OK,
                dead: ENGINE_DEAD,
            },
            blown: false,
            decals: self
                .decals
                .iter()
                .map(|f| Face {
                    n: f.n.map(|k| k + own),
                    colour: f.colour,
                })
                .collect(),
            marks: self.marks,
            anchors: Vec::new(),
            host: None,
            anchor_imp: Vec3::ZERO,
            anchor_turn: Vec3::ZERO,
            anchor_turn_p: Vec3::ZERO,
            held_mass: 0.0,
            still_air: false,
            rub_as_jolt: false,
            damping: 0.0,
            substeps: SUBSTEPS,
            govern_yield: false,
        };
        body.govern(1.0 / 60.0);
        body.tris = body.faces.iter().map(|f| f.n).collect();
        body.links = vec![Vec::new(); body.nodes.len()];
        for b in &body.beams {
            body.links[b.a as usize].push(b.b);
            body.links[b.b as usize].push(b.a);
        }
        // the edges: each once, between two points that collide, longer than their spheres
        // reach across
        let mut seen = HashSet::new();
        for t in &body.tris {
            for k in 0..3 {
                let (a, c) = (t[k], t[(k + 1) % 3]);
                let key = (a.min(c), a.max(c));
                let (na, nc) = (body.nodes[a as usize], body.nodes[c as usize]);
                if na.r <= 0.0 || nc.r <= 0.0 || !seen.insert(key) {
                    continue;
                }
                if na.x.distance(nc.x) > (na.r + nc.r) * 1.2 {
                    body.edges.push(key);
                }
            }
        }
        // a point already against a triangle of its own as built is left be with it
        for i in 0..body.nodes.len() {
            let n = body.nodes[i];
            if n.r <= 0.0 {
                continue;
            }
            for (k, t) in body.tris.iter().enumerate() {
                if let Some((d, _, _)) = tri_near(n.x, t.map(|j| body.nodes[j as usize].x))
                    && d.abs() < n.r + 0.01
                {
                    body.rest_near.insert((i as u32, k as u32));
                }
            }
        }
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

/// How far `p` stands off triangle `t` along its normal ((b - a) × (c - a), unit), and where
/// it falls on it (barycentric), if it falls within it (a little past its edges allowed).
fn tri_near(p: Vec3, t: [Vec3; 3]) -> Option<(f32, [f32; 3], Vec3)> {
    let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
    let nrm = e1.cross(e2);
    let area = nrm.length();
    if area < 1e-8 || !area.is_finite() {
        return None;
    }
    let n = nrm / area;
    let d = p - t[0];
    let dist = d.dot(n);
    let q = d - n * dist;
    let (d00, d01, d11) = (e1.dot(e1), e1.dot(e2), e2.dot(e2));
    let (d20, d21) = (q.dot(e1), q.dot(e2));
    let den = d00 * d11 - d01 * d01;
    if den.abs() < 1e-12 {
        return None;
    }
    let v = (d11 * d20 - d01 * d21) / den;
    let w = (d00 * d21 - d01 * d20) / den;
    let u = 1.0 - v - w;
    const PAST: f32 = 0.02;
    if u < -PAST || v < -PAST || w < -PAST {
        return None;
    }
    let (u, v, w) = (u.max(0.0), v.max(0.0), w.max(0.0));
    let sum = u + v + w;
    Some((dist, [u / sum, v / sum, w / sum], n))
}

/// The point of triangle `t` nearest `p` (Ericson's), and its barycentric weights.
fn tri_closest(p: Vec3, t: [Vec3; 3]) -> (Vec3, [f32; 3]) {
    let (a, b, c) = (t[0], t[1], t[2]);
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return (a, [1.0, 0.0, 0.0]);
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return (b, [0.0, 1.0, 0.0]);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return (a + ab * v, [1.0 - v, v, 0.0]);
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return (c, [0.0, 0.0, 1.0]);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return (a + ac * w, [1.0 - w, 0.0, w]);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (b + (c - b) * w, [0.0, 1.0 - w, w]);
    }
    let den = 1.0 / (va + vb + vc);
    let (v, w) = (vb * den, vc * den);
    (a + ab * v + ac * w, [1.0 - v - w, v, w])
}

/// A body's velocity at a point, and whether it is moved by what pushes it.
/// A point's or an edge's friction `mu` against Jolt body `b`: its own, or with `rub` the two
/// combined as Jolt combines two bodies' (`BeamBody::rub_as_jolt`).
fn rubbed(rub: bool, mu: f32, world: &PhysicsWorld, b: BodyId) -> f32 {
    if !rub {
        return mu;
    }
    world
        .body(b)
        .map_or(mu, |b| (mu * b.friction().max(0.0)).sqrt())
}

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
        k.iter().fold(0.0f32, |a, &w| a.max(w.sqrt())) * dt / self.substeps.max(1) as f32
    }

    /// Softens any beam too stiff for its points' masses to be stepped at a tick of `dt`
    /// (each point's ω·h kept to [`STEADY`]; past 2 the step runs away: short beams on light
    /// points rang at 44 m/s). Returns how many were softened.
    /// Its own triangles kept from nothing of its own (D-202's addition: the softcar lab's mesh
    /// sedan, whose thousands of points against its own thousands of triangles were most of its
    /// step); other bodies' points still kept off them... none, it keeps none.
    pub fn no_self_pinch(&mut self) {
        self.tris.clear();
        self.rest_near.clear();
    }

    pub fn govern(&mut self, dt: f32) -> usize {
        let h = dt / self.substeps.max(1) as f32;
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
                if self.govern_yield {
                    b.deform *= f;
                    b.breaks *= f;
                }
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

    /// Sets the driver's asks; the gearbox goes to reverse or first when stopped (unless it
    /// is shifted by hand).
    pub fn set_controls(&mut self, c: Controls) {
        self.controls = c;
        if self.manual {
            return;
        }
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
        let only = self.only.clone();
        let rub = self.rub_as_jolt;
        let mut found = Vec::new();
        // (a body that looks first (`look_first`): one box round its points that collide, as far as
        // the fastest of them goes in a tick and a half; nothing it may meet in it, no point or edge
        // is looked at. D-202 step two: a cabin cage in the town, its sixty queries a tick most of
        // what it cost)
        if self.look_first {
            let mut lo = Vec3::splat(f32::INFINITY);
            let mut hi = Vec3::splat(f32::NEG_INFINITY);
            let mut fastest = 0.0f32;
            for n in self.nodes.iter().filter(|n| n.r > 0.0 && n.x.is_finite()) {
                lo = lo.min(n.x - Vec3::splat(n.r));
                hi = hi.max(n.x + Vec3::splat(n.r));
                fastest = fastest.max(n.v.length());
            }
            if lo.x.is_finite() {
                let pad = (fastest * dt * 1.5 + 0.03).min(3.0);
                let half = (hi - lo) / 2.0 + Vec3::splat(pad);
                let mid = (hi + lo) / 2.0;
                let near = Shape::new_box(half.max(Vec3::splat(0.05)).into())
                    .ok()
                    .and_then(|b| {
                        let q = CollideShape::new(&b, rv(mid), Quat::IDENTITY.into());
                        let filter = if layers.is_empty() {
                            QueryFilter::new()
                        } else {
                            QueryFilter::new().object_layers(&layers)
                        };
                        world.collide_shape(&q, &filter).ok()
                    })
                    .is_none_or(|hits| {
                        hits.iter().any(|h| {
                            !ignore.contains(&h.body)
                                && only.as_ref().is_none_or(|o| {
                                    o.contains(&h.body)
                                        || world
                                            .body(h.body)
                                            .is_ok_and(|b| b.motion_type() == MotionType::Static)
                                })
                        })
                    });
                if !near {
                    self.touches.clear();
                    return;
                }
            }
        }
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
            hits.retain(|h| {
                !ignore.contains(&h.body)
                    && Vec3::from(h.normal).length() > 0.5
                    && only.as_ref().is_none_or(|o| {
                        o.contains(&h.body)
                            || world
                                .body(h.body)
                                .is_ok_and(|b| b.motion_type() == MotionType::Static)
                    })
            });
            hits.sort_by(|a, b| b.penetration_depth.total_cmp(&a.penetration_depth));
            for h in hits.into_iter().take(2) {
                let p = g(h.point_on_body);
                let (vb, dynamic) = body_at(world, h.body, p);
                let mu = rubbed(rub, n.mu, world, h.body);
                found.push(Touch {
                    a: i as u32,
                    b: i as u32,
                    t: 0.0,
                    r: n.r,
                    mu,
                    at: Surface {
                        body: h.body,
                        p,
                        n: Vec3::from(h.normal).normalize(),
                        vb,
                        dynamic,
                        grip: 1.0,
                        mover: NO_MOVER,
                    },
                    imp: Vec3::ZERO,
                });
            }
        }
        // the faces' edges, each a capsule: what lies between their points (a pole), the
        // touch shared between the two by how near each it is
        for k in 0..self.edges.len() {
            let (ia, ib) = self.edges[k];
            let (na, nb) = (self.nodes[ia as usize], self.nodes[ib as usize]);
            let d = nb.x - na.x;
            let len = d.length();
            if len < 1e-3 || !len.is_finite() {
                continue;
            }
            let u = d / len;
            let r = na.r.min(nb.r);
            let half = ((len * 0.5 * 50.0).round() / 50.0).max(0.02);
            let key = ((half * 1000.0) as u32, (r * 1000.0).round() as u32);
            if !self.capsules.contains_key(&key) {
                let Ok(c) = Shape::new_capsule(half, r) else {
                    continue;
                };
                self.capsules.insert(key, c);
            }
            let Some(shape) = self.capsules.get(&key) else {
                continue;
            };
            let reach = (na.v.length().max(nb.v.length()) * dt * 1.5 + 0.03).min(3.0);
            let q = CollideShape::new(
                shape,
                rv((na.x + nb.x) * 0.5),
                Quat::from_rotation_arc(Vec3::Y, u).into(),
            )
            .max_separation_distance(reach);
            let filter = if layers.is_empty() {
                QueryFilter::new()
            } else {
                QueryFilter::new().object_layers(&layers)
            };
            let Ok(mut hits) = world.collide_shape(&q, &filter) else {
                continue;
            };
            hits.retain(|h| {
                !ignore.contains(&h.body)
                    && Vec3::from(h.normal).length() > 0.5
                    && only.as_ref().is_none_or(|o| {
                        o.contains(&h.body)
                            || world
                                .body(h.body)
                                .is_ok_and(|b| b.motion_type() == MotionType::Static)
                    })
            });
            hits.sort_by(|a, b| b.penetration_depth.total_cmp(&a.penetration_depth));
            for h in hits.into_iter().take(2) {
                let p = g(h.point_on_body);
                let t = ((p - na.x).dot(u) / len).clamp(0.0, 1.0);
                // (at its ends its points' own spheres have it)
                if t * len < r || (1.0 - t) * len < r {
                    continue;
                }
                let (vb, dynamic) = body_at(world, h.body, p);
                let mu = rubbed(rub, na.mu.min(nb.mu), world, h.body);
                found.push(Touch {
                    a: ia,
                    b: ib,
                    t,
                    r,
                    mu,
                    at: Surface {
                        body: h.body,
                        p,
                        n: Vec3::from(h.normal).normalize(),
                        vb,
                        dynamic,
                        grip: 1.0,
                        mover: NO_MOVER,
                    },
                    imp: Vec3::ZERO,
                });
            }
        }
        // each body that moves, once, with its mass (a wall still, as before D-71, when
        // `old_beams`, or one the game says is held)
        self.movers.clear();
        for t in &mut found {
            if !t.at.dynamic || !self.pushes_back || self.held.contains(&t.at.body) {
                continue;
            }
            let k = match self.movers.iter().position(|m| m.body == t.at.body) {
                Some(k) => k,
                None => {
                    let Some(m) = world.body(t.at.body).ok().and_then(|b| b.mass()) else {
                        continue;
                    };
                    if !(m > 0.0) {
                        continue;
                    }
                    self.movers.push(Mover {
                        body: t.at.body,
                        inv_mass: 1.0 / m,
                        dv: Vec3::ZERO,
                        dx: Vec3::ZERO,
                        scale: if self.soft.contains(&t.at.body) {
                            self.soft_scale
                        } else {
                            1.0
                        },
                    });
                    self.movers.len() - 1
                }
            };
            t.at.mover = k;
        }
        self.touches = found;
        let (_, r) = self.frame();
        let down = r * Vec3::NEG_Y;
        for i in 0..self.wheels.len() {
            let (c, _, _) = self.wheel_axes(i);
            let reach = self.wheels[i].radius + 0.35;
            let filter = if !self.wheel_layers.is_empty() {
                QueryFilter::new().object_layers(&self.wheel_layers)
            } else if layers.is_empty() {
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
                        grip: ground_grip(world, h.body),
                        mover: NO_MOVER,
                    })
                }
                _ => None,
            };
            self.wheels[i].imp = Vec3::ZERO;
        }
    }

    /// One tick of `dt` of this body alone (see [`step_all`]).
    pub fn step(&mut self, world: &mut PhysicsWorld, dt: f32) {
        step_all(&mut [self], world, dt);
    }

    /// The tick's start: what it touches found, the wheel eased, the gear chosen; the
    /// wheels' axes for the substeps.
    fn begin(&mut self, world: &PhysicsWorld, dt: f32) -> Vec<(Vec3, Vec3, Vec3)> {
        self.rescue();
        let m = self.mass();
        self.mean_v = if m > 0.0 {
            self.nodes
                .iter()
                .filter(|n| n.v.is_finite())
                .map(|n| n.v * n.m)
                .sum::<Vec3>()
                / m
        } else {
            Vec3::ZERO
        };
        if !self.mean_v.is_finite() {
            self.mean_v = Vec3::ZERO;
        }
        self.find(world, dt);
        // steering eases to the ask in about a fifth of a second
        let want = self.controls.steer.clamp(-1.0, 1.0) * self.drive.steer;
        let ease = (dt / 0.2).min(1.0);
        self.steered += (want - self.steered) * ease;
        self.shift(dt);
        (0..self.wheels.len()).map(|i| self.wheel_axes(i)).collect()
    }

    /// The tick's end: what it pushed given back to the world's bodies.
    fn end(&mut self, world: &mut PhysicsWorld, dt: f32) {
        self.pulls.clear();
        if !self.pushes_back {
            // (as before D-71: each push at its point, a refused one dropped)
            for t in &self.touches {
                if t.at.dynamic && t.imp.length_squared() > 0.0 {
                    if let Ok(mut b) = world.body_mut(t.at.body) {
                        if b.add_impulse_at_point((-t.imp).into(), rv(t.at.p)).is_err() {
                            self.refused += 1;
                            self.lost += t.imp.length();
                        }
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
        } else {
            // what each body was pushed, all told: pushes from either side of a light part
            // cancel in it, where each alone would be more than Jolt takes
            let mut per: Vec<(BodyId, Vec3, Vec3, Vec3, u32)> = Vec::new();
            // (a wheel's press on a loose thing under it, at its point: what Jolt refuses, the
            // ground under the thing takes)
            for w in &self.wheels {
                if let Some(gr) = w.ground.filter(|gr| gr.dynamic) {
                    if let Ok(mut b) = world.body_mut(gr.body) {
                        let _ = b.add_impulse_at_point((-w.imp).into(), rv(gr.p));
                    }
                }
            }
            let pushes = self
                .touches
                .iter()
                .filter(|t| t.at.dynamic)
                .map(|t| (t.at.body, -t.imp, t.at.p));
            for (body, imp, at) in pushes {
                if imp.length_squared() == 0.0 {
                    continue;
                }
                let k = match per.iter().position(|e| e.0 == body) {
                    Some(k) => k,
                    None => {
                        let Some(c) = world.body(body).ok().map(|b| g(b.position())) else {
                            continue;
                        };
                        per.push((body, Vec3::ZERO, Vec3::ZERO, c, 0));
                        per.len() - 1
                    }
                };
                let e = &mut per[k];
                e.1 += imp;
                e.2 += (at - e.3).cross(imp);
                e.4 += 1;
            }
            for (body, imp, turn, c, _) in per {
                // at the point that gives the same turn about its middle, where there is one;
                // else the push at its middle and its turn (`push::push_turning`)
                let along = imp.length_squared();
                let at = c + imp.cross(turn) / along.max(1e-12);
                let one = along > 0.0
                    && at.is_finite()
                    && (at - c).cross(imp).distance(turn) <= 1e-3 * turn.length().max(1.0);
                let how = if one {
                    crate::push::push_at(world, body, imp, at)
                } else {
                    crate::push::push_turning(world, body, imp, turn)
                };
                match how {
                    crate::push::Pushed::Whole => {}
                    crate::push::Pushed::Split => self.refused += 1,
                    crate::push::Pushed::Lost => {
                        self.refused += 1;
                        self.lost += imp.length();
                    }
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

    /// The bodies of the world its points and edges pressed on in the last tick (static ones
    /// too) and the impulse each press handed back to that body (N·s; once for each place it
    /// was pressed). One Jolt refuses at its point (it would spin a light body past its
    /// fastest, D-51) goes to the body's middle with as much of its turn as Jolt takes (D-71).
    pub fn pushed(&self) -> impl Iterator<Item = (BodyId, Vec3)> + '_ {
        self.touches
            .iter()
            .filter(|t| t.imp.length_squared() > 0.0)
            .map(|t| (t.at.body, -t.imp))
    }

    /// What its points and edges touched in the last tick: the two points (the same twice for a
    /// point's own sphere), the body, where on it, and the impulse handed back to that body (N·s).
    pub fn touched(&self) -> impl Iterator<Item = (u32, u32, BodyId, Vec3, Vec3)> + '_ {
        self.touches
            .iter()
            .map(|t| (t.a, t.b, t.at.body, t.at.p, -t.imp))
    }

    /// An impulse on wheel `i`'s hub (N·s), shared by its two points (D-93: a tyre's press on
    /// the flesh under it, which its wheels do not stand on).
    pub fn push_wheel(&mut self, i: usize, imp: Vec3) {
        let Some(w) = self.wheels.get(i) else {
            return;
        };
        for k in [w.inner as usize, w.outer as usize] {
            let m = self.nodes[k].m;
            if m > 0.0 && imp.is_finite() {
                self.nodes[k].v += imp * 0.5 / m;
            }
        }
    }

    /// What each wheel stood on in the last tick that moves when pushed (a loose thing, a
    /// zombie's part) and the impulse its press handed that body (N·s), as `pushed` does for
    /// the points and edges (D-93: the car's weight on what it runs over).
    pub fn wheels_pressed(&self) -> impl Iterator<Item = (BodyId, Vec3)> + '_ {
        self.wheels.iter().filter_map(|w| {
            w.ground
                .filter(|g| g.dynamic && w.imp.length_squared() > 0.0)
                .map(|g| (g.body, -w.imp))
        })
    }

    /// Fail safe (D-71): a point that is not finite is put back at its body's middle, moving
    /// with it, its beams torn; a point every beam of which has torn meets the world, with at
    /// least `LOOSE_RADIUS`, as debris does.
    fn rescue(&mut self) {
        if !self.pushes_back {
            return;
        }
        let bad: Vec<usize> = (0..self.nodes.len())
            .filter(|&i| !(self.nodes[i].x.is_finite() && self.nodes[i].v.is_finite()))
            .collect();
        if !bad.is_empty() {
            let good: Vec<&Node> = self
                .nodes
                .iter()
                .filter(|n| n.x.is_finite() && n.v.is_finite())
                .collect();
            let m: f32 = good.iter().map(|n| n.m).sum();
            let (x, v) = if m > 0.0 {
                (
                    good.iter().map(|n| n.x * n.m).sum::<Vec3>() / m,
                    good.iter().map(|n| n.v * n.m).sum::<Vec3>() / m,
                )
            } else {
                (Vec3::ZERO, Vec3::ZERO)
            };
            for &i in &bad {
                self.nodes[i].x = x;
                self.nodes[i].v = v;
                self.rescued += 1;
            }
            for b in &mut self.beams {
                if !b.broken && (bad.contains(&(b.a as usize)) || bad.contains(&(b.b as usize))) {
                    b.broken = true;
                    self.broken += 1;
                }
            }
        }
        if self.broken != self.loose_at {
            self.loose_at = self.broken;
            let mut whole = vec![false; self.nodes.len()];
            for b in self.beams.iter().filter(|b| !b.broken) {
                whole[b.a as usize] = true;
                whole[b.b as usize] = true;
            }
            for (i, n) in self.nodes.iter_mut().enumerate() {
                if !whole[i] && n.r < LOOSE_RADIUS {
                    n.r = LOOSE_RADIUS;
                }
            }
        }
    }

    /// How far from whole it is, for finding a blow-up (D-71): its fastest point against its
    /// middle's velocity (m/s), the most any beam still whole is stretched past its length as
    /// made (a share), the farthest any point stands from where it was built in its frame (m),
    /// and how many points are not finite.
    pub fn worst(&self) -> (f32, f32, f32, usize) {
        let v = self.velocity();
        let fastest = self
            .nodes
            .iter()
            .filter(|n| n.v.is_finite())
            .map(|n| (n.v - v).length())
            .fold(0.0f32, f32::max);
        let stretch = self
            .beams
            .iter()
            .filter(|b| !b.broken && b.rest0 > 0.0)
            .map(|b| {
                let (xa, xb) = (self.nodes[b.a as usize].x, self.nodes[b.b as usize].x);
                xa.distance(xb) / b.rest0 - 1.0
            })
            .filter(|s| s.is_finite())
            .fold(0.0f32, f32::max);
        let now = self.local_points();
        let farthest = now
            .iter()
            .zip(&self.shape)
            .map(|(a, b)| a.distance(*b))
            .filter(|d| d.is_finite())
            .fold(0.0f32, f32::max);
        let bad = self.nodes.iter().filter(|n| !n.x.is_finite()).count();
        (fastest, stretch, farthest, bad)
    }

    /// How well its engine runs, 0..1, as its [`EngineHurt`] reads it: the v3 jeep's whole
    /// until it is shoved `ENGINE_OK` m back from where it was built in its frame, dead at
    /// `ENGINE_DEAD` (shoved into the firewall).
    pub fn engine(&self) -> f32 {
        if self.blown {
            return 0.0;
        }
        if self.engine_nodes.is_empty() {
            return 1.0;
        }
        let smooth = |x: f32, a: f32, b: f32| {
            let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let shoved = self.engine_shoved();
        match self.engine_hurt {
            EngineHurt::Shove { ok, dead } => 1.0 - smooth(shoved, ok, dead),
            EngineHurt::Limp {
                ok,
                limp_at,
                limp,
                crush_ok,
                crush_dead,
            } => {
                let run = 1.0 - (1.0 - limp) * smooth(shoved, ok, limp_at);
                run * (1.0 - smooth(self.engine_crushed(), crush_ok, crush_dead))
            }
        }
    }

    /// How far its engine's points are shoved back from where they were built in its frame,
    /// on average, m (back toward the firewall only: dropped with its rails bent down, it
    /// still runs).
    pub fn engine_shoved(&self) -> f32 {
        if self.engine_nodes.is_empty() {
            return 0.0;
        }
        let pts = self.local_points();
        let n = self.engine_nodes.len() as f32;
        let now: Vec3 = self
            .engine_nodes
            .iter()
            .map(|&i| pts[i as usize])
            .sum::<Vec3>()
            / n;
        let built: Vec3 = self
            .engine_nodes
            .iter()
            .map(|&i| self.shape[i as usize])
            .sum::<Vec3>()
            / n;
        (built.z - now.z).max(0.0)
    }

    /// How crushed its engine's block is: the most any beam between two of its points is bent
    /// shorter than it was made, as a share of its length.
    pub fn engine_crushed(&self) -> f32 {
        self.beams
            .iter()
            .filter(|b| self.engine_nodes.contains(&b.a) && self.engine_nodes.contains(&b.b))
            .map(|b| ((b.rest0 - b.rest) / b.rest0).max(0.0))
            .fold(0.0, f32::max)
    }

    /// Its points' box (low and high corners), grown by `pad`.
    pub fn bounds(&self, pad: f32) -> (Vec3, Vec3) {
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        for n in &self.nodes {
            if n.x.is_finite() {
                lo = lo.min(n.x - Vec3::splat(n.r));
                hi = hi.max(n.x + Vec3::splat(n.r));
            }
        }
        (lo - Vec3::splat(pad), hi + Vec3::splat(pad))
    }

    /// A capsule from `a` to `b`, radius `r` (a player on foot, of mass `m`, moving at `v`),
    /// pushed out of its faces; what it closed on it with given to it, and as much given
    /// back to the body's points. None if it does not touch.
    pub fn shove(&mut self, a: Vec3, b: Vec3, r: f32, m: f32, v: Vec3, dt: f32) -> Option<Shove> {
        let (lo, hi) = self.bounds(r);
        let (clo, chi) = (a.min(b), a.max(b));
        if chi.cmplt(lo).any() || clo.cmpgt(hi).any() {
            return None;
        }
        let len = a.distance(b);
        let samples = ((len / (r * 0.75)).ceil() as usize).max(1);
        let mut push = Vec3::ZERO;
        let mut deepest: Option<(f32, Vec3, usize, [f32; 3])> = None;
        // a few passes: pushed out of one face into another, out of that too
        for _ in 0..3 {
            let mut moved = false;
            for (k, t) in self.tris.iter().enumerate() {
                let x = t.map(|j| self.nodes[j as usize].x);
                for s in 0..=samples {
                    let p = a + push + (b - a) * (s as f32 / samples as f32);
                    let (q, w) = tri_closest(p, x);
                    let d = p - q;
                    let dist = d.length();
                    if dist >= r {
                        continue;
                    }
                    let n = if dist > 1e-4 {
                        d / dist
                    } else {
                        let f = (x[1] - x[0]).cross(x[2] - x[0]).normalize_or(Vec3::Y);
                        let mid = (a + b) * 0.5 + push;
                        f * (mid - q).dot(f).signum()
                    };
                    let pen = r - dist;
                    push += n * pen;
                    moved = true;
                    if deepest.is_none_or(|(dp, ..)| pen > dp) {
                        deepest = Some((pen, n, k, w));
                    }
                }
            }
            if !moved {
                break;
            }
        }
        let (_, n, k, w) = deepest?;
        let t = self.tris[k];
        let vs: Vec3 = (0..3).map(|i| self.nodes[t[i] as usize].v * w[i]).sum();
        let closing = (vs - v).dot(n);
        let mut vel = v;
        if closing > 0.0 {
            // the body's points and the capsule share the push as their masses do; what the
            // capsule brings by its own walking given the body as a person can push (no more
            // than `PERSON_PUSH` N), what the body brings taken whole
            let ms: f32 = 1.0
                / (0..3)
                    .map(|i| w[i] * w[i] / self.nodes[t[i] as usize].m)
                    .sum::<f32>();
            let share = (m * ms) / (m + ms);
            let j = closing * share;
            vel += n * (j / m);
            let by_body = vs.dot(n).clamp(0.0, closing) * share;
            let by_capsule = (j - by_body).min(PERSON_PUSH * dt);
            let jb = by_body + by_capsule;
            for i in 0..3 {
                let node = &mut self.nodes[t[i] as usize];
                node.v -= n * (jb * w[i] / node.m);
            }
        }
        Some(Shove {
            push,
            vel,
            // (what the body brings: walking into it is not being hit by it)
            closing: (vs.dot(n) - v.dot(n).max(0.0)).clamp(0.0, closing.max(0.0)),
        })
    }

    /// Puts it in `gear` (-1 reverse, 0 neutral, 1.. forward), as far as it has gears.
    pub fn set_gear(&mut self, gear: i32) {
        self.gear = gear.clamp(-1, self.drive.ratios.len() as i32);
    }

    /// How fast the engine would turn in `gear` at the driven wheels' speed now, rpm.
    pub fn rpm_in(&self, gear: i32) -> f32 {
        (self.spin() * self.ratio_of(gear)).abs() * 60.0 / std::f32::consts::TAU
    }

    /// The revs its driven wheels turn the engine at through `gear`, rpm: negative while they
    /// turn it backwards (rolling back in a forward gear), 0 in neutral.
    pub fn revs_from_wheels(&self, gear: i32) -> f32 {
        self.spin() * self.ratio_of(gear) * 60.0 / std::f32::consts::TAU
    }

    /// The revs gear `gear` turns its engine at from its speed over the ground (its driven
    /// wheels rolling, not spinning), rpm.
    pub fn road_rpm(&self, gear: i32) -> f32 {
        let radii: Vec<f32> = self
            .wheels
            .iter()
            .filter(|w| w.driven)
            .map(|w| w.radius)
            .collect();
        let r = radii.iter().sum::<f32>() / radii.len().max(1) as f32;
        if r <= 0.0 {
            return 0.0;
        }
        (self.forward_speed() / r * self.ratio_of(gear)).abs() * 60.0 / std::f32::consts::TAU
    }

    /// The driven wheels' mean spin, radians a second.
    fn spin(&self) -> f32 {
        let driven: Vec<f32> = self
            .wheels
            .iter()
            .filter(|w| w.driven)
            .map(|w| w.spin)
            .collect();
        driven.iter().sum::<f32>() / driven.len().max(1) as f32
    }

    /// The gearbox: the engine's speed from the driven wheels', and a shift past its points.
    /// In neutral the engine turns free: the throttle runs it up toward its redline over
    /// `REV_TIME`, and shut it falls back to idle as fast.
    fn shift(&mut self, dt: f32) {
        let rpm = self.rpm_in(self.gear);
        if self.gear == 0 {
            let d = &self.drive;
            let want = d.idle + self.controls.throttle.clamp(0.0, 1.0) * (d.redline - d.idle);
            self.rpm += (want - self.rpm) * (dt / REV_TIME).min(1.0);
            return;
        }
        self.rpm = rpm.max(self.drive.idle);
        let top = self.drive.ratios.len() as i32;
        if self.gear > 0 && !self.manual {
            if rpm > self.drive.shift[0] && self.gear < top {
                self.gear += 1;
            } else if rpm < self.drive.shift[1] && self.gear > 1 {
                self.gear -= 1;
            }
        }
    }

    fn ratio(&self) -> f32 {
        self.ratio_of(self.gear)
    }

    /// Gear `gear`'s ratio through to the wheels (0 in neutral).
    pub fn ratio_of(&self, gear: i32) -> f32 {
        let g = match gear {
            n if n > 0 => self
                .drive
                .ratios
                .get((n - 1) as usize)
                .copied()
                .unwrap_or(0.0),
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

    fn substep(&mut self, h: f32, since: f32, axes: &[(Vec3, Vec3, Vec3)], engine: f32) {
        let total: f32 = self.mass();
        let torque = self.torque() * self.controls.throttle.clamp(0.0, 1.0) * engine;
        let ratio = self.ratio();
        let driven = self.wheels.iter().filter(|w| w.driven).count().max(1) as f32;
        let brake = self.controls.brake.clamp(0.0, 1.0) * self.drive.brake;
        let hand = self.controls.hand.clamp(0.0, 1.0) * self.drive.hand_brake;
        let air = if self.still_air { 0.0 } else { AIR };
        let damping = self.damping;
        for n in &mut self.nodes {
            n.f = G * n.m - n.v * n.v.length() * air * (n.m / total) - n.v * (n.m * damping);
        }
        for &(i, f) in &self.pulls {
            if let Some(n) = self.nodes.get_mut(i as usize) {
                n.f += f;
            }
        }
        let nodes = &mut self.nodes;
        let mut broke = 0;
        let d71 = self.pushes_back;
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
                    if fs.abs() > b.breaks || (d71 && len > TEAR_STRETCH * b.rest0) {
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
                    let st = (w.corner * v_long.abs()).max(0.4);
                    let sat = |x: f32| x / (1.0 + x * x).sqrt();
                    let (mut fx, mut fy) = (-sat(slip / sl), -sat(v_lat / st));
                    let both = (fx * fx + fy * fy).sqrt();
                    if w.shared && both > 1.0 {
                        fx /= both;
                        fy /= both;
                    }
                    let mu = w.grip * gr.grip * load;
                    let force = gr.n * load + along * (fx * mu) + side * (fy * mu * w.across);
                    nodes[ia].f += force * 0.5;
                    nodes[io].f += force * 0.5;
                    w.imp += force * h;
                    road = fx * mu;
                    w.load = load;
                    w.slip = slip;
                }
            }
            w.spin += (drive - road * w.radius) / w.inertia * h;
            let held = if w.steers {
                brake
            } else {
                brake * self.drive.rear_brake + hand
            };
            let stop = held / w.inertia * h;
            w.spin = if w.spin.abs() <= stop {
                0.0
            } else {
                w.spin - stop * w.spin.signum()
            };
        }
        // (points held to a rigid body: what the beams push on them goes to that body)
        if let Some(hst) = self.host {
            let at = hst.p + hst.v * (since - h);
            for a in &self.anchors {
                let n = &nodes[a.node as usize];
                let f = n.f - G * n.m;
                self.anchor_imp += f * h;
                self.anchor_turn += (n.x - at).cross(f) * h;
                self.anchor_turn_p += (n.x - hst.p).cross(f) * h;
            }
        }
        let (mean, fastest) = (self.mean_v, FASTEST_POINT);
        for n in nodes.iter_mut() {
            n.v += n.f / n.m * h;
            // (no faster than `FASTEST_POINT` against its body's middle, D-71)
            let rel = n.v - mean;
            if d71 && rel.length_squared() > fastest * fastest {
                n.v = mean + rel.normalize_or_zero() * fastest;
                self.clamped += 1;
            }
            n.x += n.v * h;
        }
        if let Some(hst) = self.host {
            for a in &self.anchors {
                let rr = hst.r * a.local;
                let n = &mut nodes[a.node as usize];
                n.v = hst.v + hst.w.cross(rr);
                n.x = hst.p + hst.v * since + rr + hst.w.cross(rr) * since;
            }
        }
        // what they touch: a plane each, moving with its body; a body that moves when pushed
        // takes its share of each push by its mass, and its surface moves on with what it has
        // gained this tick (D-71)
        let movers = &mut self.movers;
        for m in movers.iter_mut() {
            m.dx += m.dv * h;
        }
        // (the held points, when a touch on them weighs as their host)
        let held_mass = self.held_mass;
        let mut held = vec![false; if held_mass > 0.0 { nodes.len() } else { 0 }];
        for a in &self.anchors {
            if let Some(x) = held.get_mut(a.node as usize) {
                *x = true;
            }
        }
        let is_held = |i: usize| held.get(i).copied().unwrap_or(false);
        let host_at = self.host.map(|hst| (hst.p, hst.p + hst.v * since));
        let (mut held_imp, mut held_turn, mut held_turn_p) = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
        for t in &mut self.touches {
            let (ia, ib) = (t.a as usize, t.b as usize);
            let (wa, wb) = if ia == ib {
                (1.0, 0.0)
            } else {
                (1.0 - t.t, t.t)
            };
            let weigh = |i: usize| if is_held(i) { held_mass } else { nodes[i].m };
            let (ma, mb) = (weigh(ia), weigh(ib));
            let x = nodes[ia].x * wa + nodes[ib].x * wb;
            let mover = movers.get_mut(t.at.mover);
            let (dv, dx, inv, sc) = mover
                .as_ref()
                .map_or((Vec3::ZERO, Vec3::ZERO, 0.0, 1.0), |m| {
                    (m.dv, m.dx, m.inv_mass, m.scale)
                });
            let (ma, mb) = (ma / sc, mb / sc);
            let p = t.at.p + t.at.vb * since + dx;
            let n = t.at.n;
            let s = (x - p).dot(n) - t.r;
            if s >= 0.0 {
                continue;
            }
            // (the share each point takes of it: what a push at that place moves it; the
            // body's, by its mass)
            let kp = wa * wa / ma + if ia == ib { 0.0 } else { wb * wb / mb };
            let k = kp + inv;
            let lam = -s / k;
            nodes[ia].x += n * (lam * wa / ma);
            if ia != ib {
                nodes[ib].x += n * (lam * wb / mb);
            }
            let v = nodes[ia].v * wa + nodes[ib].v * wb;
            let rel = v - (t.at.vb + dv);
            let un = rel.dot(n);
            if let Some(m) = mover {
                m.dx -= n * (lam * inv);
                if un >= 0.0 {
                    continue;
                }
                let j = -un / k;
                let ut = rel - n * un;
                let utl = ut.length();
                let jt = (t.mu * j).min(utl / k);
                let imp = n * j
                    - if utl > 1e-6 {
                        ut / utl * jt
                    } else {
                        Vec3::ZERO
                    };
                nodes[ia].v += imp * (wa / ma);
                if ia != ib {
                    nodes[ib].v += imp * (wb / mb);
                }
                m.dv -= imp * inv;
                t.imp += imp;
                if let Some((p0, at)) = host_at {
                    for (i, w) in [(ia, wa), (ib, if ia == ib { 0.0 } else { wb })] {
                        if w > 0.0 && is_held(i) {
                            let j = imp * w;
                            held_imp += j;
                            held_turn += (nodes[i].x - at).cross(j);
                            held_turn_p += (nodes[i].x - p0).cross(j);
                        }
                    }
                }
                continue;
            }
            if un >= 0.0 {
                continue;
            }
            let j = -un / k;
            let ut = rel - n * un;
            let utl = ut.length();
            let jt = (t.mu * j).min(utl / k);
            let imp = n * j
                - if utl > 1e-6 {
                    ut / utl * jt
                } else {
                    Vec3::ZERO
                };
            nodes[ia].v += imp * (wa / ma);
            if ia != ib {
                nodes[ib].v += imp * (wb / mb);
            }
            t.imp += imp;
            if let Some((p0, at)) = host_at {
                for (i, w) in [(ia, wa), (ib, if ia == ib { 0.0 } else { wb })] {
                    if w > 0.0 && is_held(i) {
                        let j = imp * w;
                        held_imp += j;
                        held_turn += (nodes[i].x - at).cross(j);
                        held_turn_p += (nodes[i].x - p0).cross(j);
                    }
                }
            }
        }
        self.anchor_imp += held_imp;
        self.anchor_turn += held_turn;
        self.anchor_turn_p += held_turn_p;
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

/// One tick of `dt` for every beam body together: each finds what of the world it touches,
/// then each point near a triangle of another body, or of its own, is found; then
/// [`SUBSTEPS`] substeps, each body's own, then those points kept off those triangles; then
/// what each pushed given back to the world.
pub fn step_all(bodies: &mut [&mut BeamBody], world: &mut PhysicsWorld, dt: f32) {
    let axes: Vec<Vec<(Vec3, Vec3, Vec3)>> =
        bodies.iter_mut().map(|b| b.begin(world, dt)).collect();
    let engines: Vec<f32> = bodies.iter().map(|b| b.engine()).collect();
    let pinches = pinches(bodies, dt);
    let n = bodies
        .iter()
        .map(|b| b.substeps)
        .max()
        .unwrap_or(SUBSTEPS)
        .max(1);
    let h = dt / n as f32;
    for s in 0..n {
        for (i, b) in bodies.iter_mut().enumerate() {
            b.substep(h, (s + 1) as f32 * h, &axes[i], engines[i]);
        }
        for p in &pinches {
            pinch(bodies, p);
        }
    }
    for b in bodies.iter_mut() {
        b.end(world, dt);
    }
}

/// Every point near a triangle it may not pass: of another body, or of its own not beamed
/// to it nor touching it as built.
fn pinches(bodies: &[&mut BeamBody], dt: f32) -> Vec<Pinch> {
    let mut out = Vec::new();
    let boxes: Vec<(Vec3, Vec3)> = bodies.iter().map(|b| b.bounds(0.5)).collect();
    for pb in 0..bodies.len() {
        let tb = &bodies[pb];
        // each triangle's box this tick, and its points' mean velocity
        let tris: Vec<([Vec3; 3], Vec3, Vec3, Vec3)> = tb
            .tris
            .iter()
            .map(|t| {
                let x = t.map(|j| tb.nodes[j as usize].x);
                let v = t.iter().map(|&j| tb.nodes[j as usize].v).sum::<Vec3>() / 3.0;
                (x, x[0].min(x[1]).min(x[2]), x[0].max(x[1]).max(x[2]), v)
            })
            .collect();
        for pa in 0..bodies.len() {
            let (alo, ahi) = boxes[pa];
            let (blo, bhi) = boxes[pb];
            if pa != pb && (ahi.cmplt(blo).any() || alo.cmpgt(bhi).any()) {
                continue;
            }
            let na = &bodies[pa];
            for i in 0..na.nodes.len() {
                let n = na.nodes[i];
                if n.r <= 0.0 || !n.x.is_finite() {
                    continue;
                }
                for (k, &(x, lo, hi, vt)) in tris.iter().enumerate() {
                    let reach = n.r + (n.v - vt).length() * dt * 1.5 + 0.02;
                    if (n.x + Vec3::splat(reach)).cmplt(lo).any()
                        || (n.x - Vec3::splat(reach)).cmpgt(hi).any()
                    {
                        continue;
                    }
                    let t = tb.tris[k];
                    if pa == pb {
                        let iu = i as u32;
                        if t.contains(&iu)
                            || t.iter().any(|j| na.links[i].contains(j))
                            || na.rest_near.contains(&(iu, k as u32))
                        {
                            continue;
                        }
                    }
                    let Some((d, _, nrm)) = tri_near(n.x, x) else {
                        continue;
                    };
                    if d.abs() > reach {
                        continue;
                    }
                    let side = if d.abs() > 1e-4 {
                        d.signum()
                    } else {
                        -(n.v - vt).dot(nrm).signum()
                    };
                    out.push(Pinch {
                        pa,
                        node: i as u32,
                        pb,
                        tri: t,
                        side,
                        gap: n.r,
                        mu: n.mu,
                    });
                }
            }
        }
    }
    out
}

/// A point kept `gap` off its triangle's side, the push shared between it and the
/// triangle's three points as their masses and where it touches say.
fn pinch(bodies: &mut [&mut BeamBody], p: &Pinch) -> bool {
    let get = |b: &BeamBody, i: u32| {
        let n = &b.nodes[i as usize];
        (n.x, n.v, n.m)
    };
    let (xp, vp, mp) = get(bodies[p.pa], p.node);
    let tv: [(Vec3, Vec3, f32); 3] = p.tri.map(|j| get(bodies[p.pb], j));
    let Some((d, w, nrm)) = tri_near(xp, tv.map(|t| t.0)) else {
        return false;
    };
    let n = nrm * p.side;
    let dist = d * p.side;
    // (through it by more than its gap and more: it is lost, not yanked back)
    if dist >= p.gap || dist < -(p.gap + 0.15) {
        return false;
    }
    let k = 1.0 / mp + (0..3).map(|i| w[i] * w[i] / tv[i].2).sum::<f32>();
    let lam = (p.gap - dist) / k;
    let mut dx = [Vec3::ZERO; 4];
    let mut dv = [Vec3::ZERO; 4];
    dx[0] = n * (lam / mp);
    for i in 0..3 {
        dx[i + 1] = -n * (lam * w[i] / tv[i].2);
    }
    let vt: Vec3 = (0..3).map(|i| tv[i].1 * w[i]).sum();
    let rel = vp - vt;
    let un = rel.dot(n);
    if un < 0.0 {
        let j = -un / k;
        let ut = rel - n * un;
        let utl = ut.length();
        let jt = (p.mu * j).min(utl / k);
        let imp = n * j
            - if utl > 1e-6 {
                ut / utl * jt
            } else {
                Vec3::ZERO
            };
        dv[0] = imp / mp;
        for i in 0..3 {
            dv[i + 1] = -imp * (w[i] / tv[i].2);
        }
    }
    let mut apply = |b: usize, i: u32, k: usize| {
        let node = &mut bodies[b].nodes[i as usize];
        node.x += dx[k];
        node.v += dv[k];
    };
    apply(p.pa, p.node, 0);
    for i in 0..3 {
        apply(p.pb, p.tri[i], i + 1);
    }
    true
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
    /// (half what they were once the nose's parts stacked against each other instead of
    /// passing through: the engine stood its ground and the nose crushed 0.28 m at 50 km/h)
    pub const ENGINE_MOUNT: Stuff = s(2.0e6, 500.0, 25.0e3, 80.0e3);
    pub const AXLE: Stuff = s(6.0e6, 2500.0, 250.0e3, f32::INFINITY);
    /// What braces a hub's inner point and ties an axle's points off its line (D-60): softer
    /// than the axle's own beams, which on these points' masses the solver would soften.
    pub const HUB_BRACE: Stuff = s(2.0e6, 800.0, 250.0e3, f32::INFINITY);
    pub const LINK: Stuff = s(4.0e6, 2000.0, 70.0e3, 220.0e3);
    pub const CAGE: Stuff = s(3.0e6, 400.0, 60.0e3, 300.0e3);
    pub const POST: Stuff = s(1.0e6, 250.0, 12.0e3, 40.0e3);
    pub const GLASS: Stuff = s(2.0e5, 80.0, 3.0e3, 8.0e3);
}

/// The v3 jeep (D-39): the open-top 4x4 again, every part of it points and beams. Its points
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
    // its tail lamps on the tailgate's top corners (D-64)
    let last = tz.len() - 1;
    let gate = ["tfl", "tfr", "ttr", "ttl"].map(|p| b.n(&format!("{p}{last}")));
    for sx in [1.0f32, -1.0] {
        let at = [sx * 0.64, 0.90, tz[last]];
        b.lamp(gate, at, [0.06, 0.075], 4, [0.0, 0.0, -1.0], "lamp_tail");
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
    // (the frame's top is not drawn, D-153: the driver's eyes are above it, and drawn it was a
    // bar across the road ahead; its beam is as it was, the glass up to it)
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
    // its headlamps, round, at the grille's ends, drawn on it (D-64): they go where it goes
    for sx in [1.0f32, -1.0] {
        let at = [sx * 0.32, 0.84, 1.74];
        b.lamp(
            [gll, glr, ghr, ghl],
            at,
            [0.085, 0.085],
            8,
            [0.0, 0.0, 1.0],
            "lamp_head",
        );
    }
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
    b.engine(&eng);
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
        // each hub braced off the axle's line, as the v4's (D-60)
        if !old_handling() {
            b.brace_axle(
                a,
                [hubs[0], hubs[1]],
                da,
                db,
                Brace {
                    ahead: 0.16 * toward,
                    under: 0.14,
                    mass: 4.0,
                    outer: AXLE,
                    inner: stuff::HUB_BRACE,
                    tie: stuff::HUB_BRACE,
                    shift: 5.0,
                },
            );
        }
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
        ["hol", "hor", "hil", "hir", "khl", "khr", "kvl", "kvr"]
            .iter()
            .map(|n| format!("{}{}{}", &n[..2], a, &n[2..]))
            .chain([format!("da{a}"), format!("db{a}")])
            .filter_map(|n| b.names.get(&n).map(|&i| b.nodes[i as usize].m))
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
        rear_brake: 1.0,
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
    fn jeep3_reverses() {
        let mut w = world();
        let mut j = jeep3(Vec3::ZERO, 0.0);
        for _ in 0..60 {
            j.step(&mut w, DT);
            let _ = w.step(DT).expect("a step");
        }
        let mut at = Vec::new();
        for t in 0..300 {
            // as the game asks it: every tick
            j.set_controls(Controls {
                throttle: 1.0,
                reverse: true,
                ..Default::default()
            });
            j.step(&mut w, DT);
            let _ = w.step(DT).expect("a step");
            if t % 60 == 59 {
                at.push((
                    (j.forward_speed() * 3.6 * 10.0).round() / 10.0,
                    j.gear,
                    j.rpm.round(),
                ));
            }
        }
        let (o, _) = j.frame();
        println!(
            "JEEP3 reverse 5 s: (km/h, gear, rpm) each second {at:?}, at z {:+.2}",
            o.z
        );
        assert!(
            j.forward_speed() < -2.0,
            "it went {:.2} m/s",
            j.forward_speed()
        );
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
        let zs: Vec<String> = [
            "bf1lo", "bf1lb", "gll", "ghl", "e001", "e000", "tfl0", "rtl0", "rtl1", "rtl2", "rtl3",
            "hofl", "h21",
        ]
        .iter()
        .map(|n| {
            format!(
                "{n} {:.2}/{:.2}",
                local(&j, n).z,
                j.shape[j.names[*n] as usize].z
            )
        })
        .collect();
        println!(
            "JEEP3 {kmh} km/h, z now/built: {}; engine runs {:.2}",
            zs.join(", "),
            j.engine()
        );
        assert!(j.nodes.iter().all(|n| n.x.is_finite()));
    }

    /// A jeep3 stood a second, then sent at `kmh` along its forward.
    fn settled(w: &mut PhysicsWorld, at: Vec3, heading: f32) -> BeamBody {
        let mut j = jeep3(at, heading);
        j.set_controls(Controls {
            brake: 1.0,
            hand: 1.0,
            ..Default::default()
        });
        for _ in 0..60 {
            j.step(w, DT);
            let _ = w.step(DT).expect("a step");
        }
        j.set_controls(Controls::default());
        j
    }

    fn send(j: &mut BeamBody, kmh: f32) {
        let (_, r) = j.frame();
        let v = (r * Vec3::Z).with_y(0.0).normalize() * kmh / 3.6;
        for n in &mut j.nodes {
            n.v += v;
        }
        for wh in &mut j.wheels {
            wh.spin = kmh / 3.6 / wh.radius;
        }
        j.peak_g = 0.0;
    }

    fn pole(w: &mut PhysicsWorld, x: f32, z: f32, r: f32) {
        let s = Shape::new_cylinder(2.0, r).expect("a cylinder");
        w.create_body(
            &s,
            &BodySettings::new_static().position(RVec3::new(x.into(), 2.0, z.into())),
        )
        .expect("a pole");
    }

    /// After a crash into a wall, can it be driven off? Backed out for 3 s in reverse, then
    /// 3 s forward on full lock: how far each took it, its engine, its wheels' loads and
    /// spins, and its points scraping the ground (`cargo test --release -p gmat
    /// jeep3_after -- --nocapture`).
    #[test]
    fn jeep3_after_a_crash_drives_off() {
        for kmh in [30.0, 50.0, 70.0] {
            let mut w = world();
            let mut j = settled(&mut w, Vec3::ZERO, 0.0);
            j.manual = true;
            wall(&mut w, 4.5);
            send(&mut j, kmh);
            for _ in 0..180 {
                j.step(&mut w, DT);
                let _ = w.step(DT).expect("a step");
            }
            let mut drive = |j: &mut BeamBody, gear: i32, steer: f32| {
                j.set_gear(gear);
                let from = j.frame().0;
                let mut most = 0.0f32;
                for _ in 0..180 {
                    j.set_controls(Controls {
                        throttle: 1.0,
                        steer,
                        reverse: gear < 0,
                        ..Default::default()
                    });
                    j.step(&mut w, DT);
                    let _ = w.step(DT).expect("a step");
                    most = most.max(j.forward_speed().abs());
                }
                (j.frame().0.distance(from), most * 3.6)
            };
            let (back, back_kmh) = drive(&mut j, -1, 0.0);
            let loads: Vec<f32> = j.wheels.iter().map(|w| w.load.round()).collect();
            let slips: Vec<f32> = j
                .wheels
                .iter()
                .map(|w| (w.slip * 100.0).round() / 100.0)
                .collect();
            let scraping = j
                .nodes
                .iter()
                .filter(|n| n.r > 0.0 && n.x.y < n.r + 0.03)
                .count();
            let (fwd, fwd_kmh) = drive(&mut j, 1, 1.0);
            println!(
                "JEEP3 AFTER {kmh} km/h into the wall: bent {:.2} m, {} torn, engine {:.0}%; reversed 3 s: {back:.1} m, {back_kmh:.0} km/h at most, wheels' loads {loads:?} N, slips {slips:?}, {scraping} points on the ground; then 3 s forward on full lock: {fwd:.1} m, {fwd_kmh:.0} km/h",
                j.bent(),
                j.broken,
                j.engine() * 100.0
            );
            assert!(j.nodes.iter().all(|n| n.x.is_finite()));
        }
    }

    /// Small knocks (the owner, 2026-11-02: "jeep3 stuck after a small crash"): into a wall at
    /// 20 km/h at 30 degrees, glancing it at 60, a pole 0.5 m off its middle at 20; then
    /// backed 3 s and driven 3 s on full lock, as `jeep3_after_a_crash_drives_off`.
    #[test]
    fn jeep3_small_knocks_then_drives_off() {
        for (what, heading, pole_x) in [
            ("wall at 30 degrees", 30.0f32, None),
            ("wall glanced at 60 degrees", 60.0, None),
            ("pole 0.5 m off its middle", 0.0, Some(0.5f32)),
        ] {
            let mut w = world();
            let mut j = settled(&mut w, Vec3::new(0.0, 0.0, -1.0), heading.to_radians());
            j.manual = true;
            match pole_x {
                Some(x) => pole(&mut w, x, 4.0, 0.12),
                // (40 m long, so a slanted run meets it)
                None => {
                    let s = Shape::new_box(oxijolt::Vec3::new(20.0, 1.5, 0.5)).expect("a box");
                    w.create_body(
                        &s,
                        &BodySettings::new_static().position(RVec3::new(0.0, 1.5, 5.0)),
                    )
                    .expect("a wall");
                }
            }
            send(&mut j, 20.0);
            for _ in 0..120 {
                j.step(&mut w, DT);
                let _ = w.step(DT).expect("a step");
            }
            let mut drive = |j: &mut BeamBody, gear: i32, steer: f32| {
                j.set_gear(gear);
                let from = j.frame().0;
                for _ in 0..180 {
                    j.set_controls(Controls {
                        throttle: 1.0,
                        steer,
                        reverse: gear < 0,
                        ..Default::default()
                    });
                    j.step(&mut w, DT);
                    let _ = w.step(DT).expect("a step");
                }
                j.frame().0.distance(from)
            };
            let bent = j.bent();
            let touching = j.frame().0;
            let back = drive(&mut j, -1, 0.0);
            let loads: Vec<f32> = j.wheels.iter().map(|w| w.load.round()).collect();
            let fwd = drive(&mut j, 1, 1.0);
            println!(
                "JEEP3 KNOCK {what} at 20 km/h: stopped at z {:.2}, bent {bent:.2} m, {} torn, engine {:.0}%; backed 3 s {back:.1} m (wheels' loads {loads:?} N), then 3 s on full lock {fwd:.1} m",
                touching.z,
                j.broken,
                j.engine() * 100.0
            );
            assert!(back > 3.0, "{what}: it backed only {back:.2} m");
        }
    }

    /// Into a lamppost 0.12 m across its radius, dead in the middle of its nose, where its
    /// bumper's points stand 0.84 m apart; and the same with its faces' edges left out.
    #[test]
    fn jeep3_into_a_pole() {
        for (kmh, edges) in [(30.0, true), (30.0, false), (50.0, true)] {
            let mut w = world();
            let mut j = settled(&mut w, Vec3::ZERO, 0.0);
            if !edges {
                j.edges.clear();
            }
            pole(&mut w, 0.0, 4.5, 0.12);
            let bumper0 = (local(&j, "bf1lo") + local(&j, "bf2lo")) * 0.5;
            send(&mut j, kmh);
            let mut stopped = None;
            let mut deepest = f32::MIN;
            for t in 0..240 {
                j.step(&mut w, DT);
                let _ = w.step(DT).expect("a step");
                if stopped.is_none() && j.forward_speed() < 0.5 {
                    stopped = Some(t as f32 * DT);
                }
                // the pole in its frame: how far behind where its bumper was built
                let (o, r) = j.frame();
                let pole_in = r.inverse() * (Vec3::new(0.0, 0.5, 4.5) - o);
                deepest = deepest.max(bumper0.z - pole_in.z + 0.12);
            }
            println!(
                "JEEP3 into a pole at {kmh} km/h, edges {edges}: the pole's face {:.2} m into it at most (from the bumper's front as built; the engine's front is {:.2} m in, the front axle {:.2}), {:.1} km/h after, stopped {}, engine runs {:.2}, bent {:.2} m, {} beams broken",
                deepest,
                bumper0.z - j.shape[j.names["e001"] as usize].z,
                bumper0.z - j.shape[j.names["daf"] as usize].z,
                j.forward_speed() * 3.6,
                stopped.map_or("no".to_string(), |s| format!("{s:.2} s in")),
                j.engine(),
                j.bent(),
                j.broken
            );
            assert!(j.nodes.iter().all(|n| n.x.is_finite()));
            if edges {
                assert!(j.forward_speed() < 2.0, "it went through the pole");
            }
        }
    }

    /// Into a wall that meets only its left 40% at 50 km/h.
    #[test]
    fn jeep3_offset_into_a_wall_at_50() {
        let mut w = world();
        let mut j = settled(&mut w, Vec3::ZERO, 0.0);
        let s = Shape::new_box(oxijolt::Vec3::new(1.5, 1.5, 0.5)).expect("a box");
        // (its left side is +x, 0.88 m out: 40% of its 1.76 m)
        w.create_body(
            &s,
            &BodySettings::new_static().position(RVec3::new(0.18 + 1.5, 1.5, 5.0)),
        )
        .expect("a wall");
        let (_, r0) = j.frame();
        send(&mut j, 50.0);
        for _ in 0..240 {
            j.step(&mut w, DT);
            let _ = w.step(DT).expect("a step");
        }
        let (_, r) = j.frame();
        let yaw = (r0 * Vec3::Z)
            .with_y(0.0)
            .angle_between((r * Vec3::Z).with_y(0.0))
            .to_degrees();
        let wb = |s: &str| j.at(&format!("hof{s}")).distance(j.at(&format!("hor{s}")));
        let toe = (r.inverse() * (j.at("hofl") - j.at("hofr")))
            .with_y(0.0)
            .angle_between(Vec3::X)
            .to_degrees();
        println!(
            "JEEP3 offset 40% into a wall at 50 km/h: left nose {:.2} m back, right {:.2} m, turned {yaw:.0}°, wheelbase left {:.3} right {:.3} m (2.10 built), front axle turned {toe:.1}°, engine runs {:.2}, bent {:.2} m, {} beams broken",
            -moved(&j, "bf0lo").z,
            -moved(&j, "bf3lo").z,
            wb("l"),
            wb("r"),
            j.engine(),
            j.bent(),
            j.broken
        );
        assert!(j.nodes.iter().all(|n| n.x.is_finite()));
    }

    /// Two of them head on, each at `kmh`.
    #[test]
    fn two_jeep3s_head_on() {
        for kmh in [30.0f32, 50.0] {
            let mut w = world();
            let mut a = settled(&mut w, Vec3::ZERO, 0.0);
            let mut b = settled(&mut w, Vec3::new(0.0, 0.0, 8.0), std::f32::consts::PI);
            let (na, nb) = (
                (local(&a, "bf1lo") + local(&a, "bf2lo")) * 0.5,
                (local(&b, "bf1lo") + local(&b, "bf2lo")) * 0.5,
            );
            send(&mut a, kmh);
            send(&mut b, kmh);
            let t0 = Instant::now();
            let mut deepest = 0.0f32;
            for _ in 0..240 {
                step_all(&mut [&mut a, &mut b], &mut w, DT);
                let _ = w.step(DT).expect("a step");
                // how far a's frontmost point is past b's frontmost, along the road
                let fa = a.nodes.iter().map(|n| n.x.z).fold(f32::MIN, f32::max);
                let fb = b.nodes.iter().map(|n| n.x.z).fold(f32::MAX, f32::min);
                deepest = deepest.max(fa - fb);
            }
            let ms = t0.elapsed().as_secs_f32() * 1000.0 / 240.0;
            let crush =
                |j: &BeamBody, n0: Vec3| n0.z - ((local(j, "bf1lo") + local(j, "bf2lo")) * 0.5).z;
            println!(
                "JEEP3 x2 head on, each at {kmh} km/h: noses {:.2} and {:.2} m shorter, engines run {:.2} {:.2}, speeds after {:.1} {:.1} km/h, fronts overlapped {deepest:.2} m at most, peak {:.0} {:.0} g, bent {:.2} {:.2} m, {} {} broken, {ms:.3} ms a tick for both",
                crush(&a, na),
                crush(&b, nb),
                a.engine(),
                b.engine(),
                a.forward_speed() * 3.6,
                b.forward_speed() * 3.6,
                a.peak_g,
                b.peak_g,
                a.bent(),
                b.bent(),
                a.broken,
                b.broken
            );
            assert!(a.nodes.iter().chain(&b.nodes).all(|n| n.x.is_finite()));
            assert!(deepest < 1.0, "one went through the other");
        }
    }

    /// One at 40 km/h into the other's side, standing broadside.
    #[test]
    fn jeep3_t_bone() {
        let mut w = world();
        let mut a = settled(&mut w, Vec3::ZERO, 0.0);
        // b's middle 5 m ahead, facing +x: its right side toward a
        let mut b = settled(
            &mut w,
            Vec3::new(0.0, 0.0, 5.0),
            std::f32::consts::FRAC_PI_2,
        );
        // (facing +x, b's left, +x in its frame, is toward a)
        let side0: Vec<f32> = ["tfl1", "tfl2", "ttl1", "ttl2"]
            .iter()
            .map(|n| local(&b, n).x)
            .collect();
        send(&mut a, 40.0);
        let mut through = false;
        for t in 0..240 {
            step_all(&mut [&mut a, &mut b], &mut w, DT);
            let _ = w.step(DT).expect("a step");
            // a's nose past b's right (far) side
            let (ob, rb) = b.frame();
            let far = a.nodes.iter().any(|n| (rb.inverse() * (n.x - ob)).x < -0.9);
            through |= far;
            if t % 6 == 0 && t < 60 {
                println!(
                    "TBONE t {t}: a {:.1} km/h at z {:.2}, b {:.1} km/h, a's front z {:.2}",
                    a.forward_speed() * 3.6,
                    a.frame().0.z,
                    b.velocity().length() * 3.6,
                    a.nodes.iter().map(|n| n.x.z).fold(f32::MIN, f32::max)
                );
            }
        }
        let intrusion: Vec<String> = ["tfl1", "tfl2", "ttl1", "ttl2"]
            .iter()
            .zip(&side0)
            .map(|(n, x0)| format!("{n} {:.2}", x0 - local(&b, n).x))
            .collect();
        let vb = b.velocity();
        println!(
            "JEEP3 T-bone at 40 km/h: the struck side in by {} m, the striker's nose {:.2} m shorter, the struck one moving {:.1} km/h after, through it {through}, bent {:.2} / {:.2} m",
            intrusion.join(", "),
            -moved(&a, "bf1lo").z,
            vb.length() * 3.6,
            a.bent(),
            b.bent()
        );
        assert!(!through);
    }

    /// A player on foot (a capsule 1.8 m tall, 0.3 m round, 75 kg) stood in its way at 20
    /// km/h; then one walking into it parked.
    #[test]
    fn jeep3_shoves_a_player() {
        let mut w = world();
        let mut j = settled(&mut w, Vec3::ZERO, 0.0);
        let (r, h, m) = (0.3f32, 1.8f32, 75.0f32);
        let mut feet = Vec3::new(0.0, 0.0, 4.0);
        let mut v = Vec3::ZERO;
        send(&mut j, 20.0);
        let mut hit = 0.0f32;
        let mut inside = 0.0f32;
        for _ in 0..120 {
            j.step(&mut w, DT);
            let _ = w.step(DT).expect("a step");
            feet += v * DT;
            v.y = 0.0;
            let (a, b) = (feet + Vec3::Y * r, feet + Vec3::Y * (h - r));
            if let Some(s) = j.shove(a, b, r, m, v, DT) {
                hit = hit.max(s.closing);
                feet += s.push;
                v = s.vel;
                inside = inside.max(s.push.length());
            }
        }
        println!(
            "JEEP3 hit a player at 20 km/h: closing {hit:.1} m/s, the player going {:.1} km/h after, the jeep {:.1} km/h, deepest push out {inside:.2} m in a tick",
            v.length() * 3.6,
            j.forward_speed() * 3.6
        );
        assert!(hit > 4.0);
        assert!(v.z * 3.6 > 15.0);
        // walking into it parked, at 1.5 m/s for 3 s from beside its door
        let mut w = world();
        let mut j = settled(&mut w, Vec3::ZERO, 0.0);
        let (o, _) = j.frame();
        let mut feet = Vec3::new(o.x + 2.0, 0.0, o.z);
        let mut closest = f32::MAX;
        for _ in 0..180 {
            j.step(&mut w, DT);
            let _ = w.step(DT).expect("a step");
            let v = Vec3::new(-1.5, 0.0, 0.0);
            feet += v * DT;
            let (a, b) = (feet + Vec3::Y * r, feet + Vec3::Y * (h - r));
            if let Some(s) = j.shove(a, b, r, m, v, DT) {
                feet += s.push;
            }
            closest = closest.min(feet.x - o.x);
        }
        let (o2, _) = j.frame();
        println!(
            "JEEP3 walked into parked: the player's middle came within {closest:.2} m of its middle (its side 0.78 out), it moved {:.3} m",
            o2.distance(o)
        );
        assert!(closest > 0.78);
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
