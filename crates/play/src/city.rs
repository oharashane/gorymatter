//! The night block: a generated ruined city of the late 80s, three blocks by three, ported
//! from the look prototype (`demo/prototypes/moonset-block.html`) call for call, so a seed
//! gives the same block there and here. It says what the city is made of (boxes and slabs,
//! the lights and what glows) for the client to draw and light, and what the physics needs:
//! the solid parts, the abandoned cars that can be pushed, the crates, and where the jeeps,
//! the motorbikes and the player start.

use glam::{EulerRot, Quat, Vec3};
use gmat::thing;
use serde::Serialize;

mod alleys;
pub mod base;
mod billboard;
mod bridge;
mod charger;
mod corner;
mod court;
pub mod daily;
mod dealer;
mod grow;
mod helipads;
pub mod hills;
mod homes;
mod hospital;
mod laps;
pub mod layouts;
mod lot;
mod north;
mod pits;
mod places;
mod raised;
mod range;
pub mod sites;
mod smallcars;
mod sportbays;
pub mod streets;
mod surfaces;
mod track;
pub use alleys::AlleyMark;
pub use billboard::BillboardMark;
pub use charger::Charger;
#[cfg_attr(not(test), allow(unused_imports))]
pub use corner::CORNER;
#[cfg_attr(not(test), allow(unused_imports))]
pub use court::{COURT, Court, KIOSKS};
pub use daily::{Frag, LotMark, Owner, Plan};
#[cfg_attr(not(test), allow(unused_imports))]
pub use dealer::{
    DEALER, Dealer, ROOF_PAD as DEALER_ROOF_PAD, ROOF_TOP as DEALER_ROOF_TOP, SHOWROOM,
};
#[cfg_attr(not(test), allow(unused_imports))]
pub use grow::{DOCK, DOCK_ROAD, FACTORY, Loose, Outskirts, TRUSS_FOOT, YARD, grip};
pub use helipads::Helipad;
#[cfg_attr(not(test), allow(unused_imports))]
pub use homes::{Home, HomeKind, WORKS, WORKS_LAMP_UP, WORKS_LAMPS, WORKS_YARD};
#[cfg_attr(not(test), allow(unused_imports))]
pub use hospital::{HOSPITAL, Hospital};
pub use laps::LapBoard;
#[cfg_attr(not(test), allow(unused_imports))]
pub use lot::DEALER_LOT;
pub use lot::{Bay, CarLot};
#[cfg_attr(not(test), allow(unused_imports))]
pub use north::{
    BAY_W, COURT_HOUSE, CROSS as NORTH_CROSS, FOUNTAIN, HOSPITAL_BLOCK, HOSPITAL_GROUND, JUNK_YARD,
    PARK as HOSPITAL_PARK, START_BIKE, START_JEEP,
};
pub use pits::{CHARGE_WALL, PIT_WALL_RUN, Pits};
pub use places::{AutoShop, Diner};
#[cfg_attr(not(test), allow(unused_imports))]
pub use raised::{RaisedKind, RaisedMark};
#[cfg_attr(not(test), allow(unused_imports))]
pub use range::{
    Form, HALL as RANGE_HALL, Lane, Mount, Paper, Plate, RangeView, layout as range_layout,
};
#[cfg_attr(not(test), allow(unused_imports))]
pub use track::{
    BAY_DEEP as STAND_BAY_DEEP, Checkpoint, EDGE_IN, EDGE_THICK, GATE_LEAF, GATE_WIDE, Gate,
    PITS_HALF, TRACK_GROUND, TRACK_IN, TRACK_OUT, TRACK_RADIUS, TRACK_WIDTH, Track, WALL_OUT,
    crossing, in_bay as in_stand_bay, start_side,
};

/// Light channels, scaled every frame by the client: fires flicker, sirens alternate, broken
/// neon buzzes.
pub const STEADY: u8 = 0;
pub const FIRE_A: u8 = 1;
pub const FIRE_B: u8 = 2;
pub const BUZZ: u8 = 3;
pub const SIREN_R: u8 = 4;
pub const SIREN_B: u8 = 5;
pub const MAGIC: u8 = 6;
pub const BLINK: u8 = 7;
pub const CHANNELS: usize = 8;

/// The prototype's generator (mulberry32), bit for bit.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        ((t ^ (t >> 14)) as f64) / 4_294_967_296.0
    }
}

/// The ring highway round the town (the owner, 2026-11-01: close the boundary, "a small
/// highway loop that goes around the town and then maybe a concrete barrier around that"): a
/// verge `HW_VERGE` m wide beyond the town's outer streets, then the road, `HW_WIDTH` m (a
/// 2 m shoulder, two 3.5 m lanes, a 1 m median painted double yellow, two lanes, a 2.5 m
/// shoulder), its corners round about points `HW_CORNER` m out along each diagonal (110 m at
/// its inner edge, the owner 2026-11-01: "more, and longer, and still rounder turns"; 75 m
/// before, with a 28 m verge, and 38 m with a 14 m verge before that), a plain concrete
/// barrier on its outer edge (a Jersey barrier's foot launched cars), and `HW_WALL_GAP` m
/// beyond that a
/// concrete sound wall `HW_WALL_HEIGHT` m high that closes the world; above the wall, unseen,
/// a fence up to `HW_FENCE` m that nothing thrown gets over. The corners are banked
/// `HW_BANK` degrees, the outer edge higher ("like race car tracks"): the road rises outward
/// from its inner edge, which stays on the ground, and beyond its outer edge stays level out
/// past the wall, solid all the way down (nothing gets under it); the slant comes in from
/// flat over the last `HW_EASE` m of the straight and the first `HW_EASE_IN` m round the
/// corner (at its inner edge, radius `HW_RADIUS`), and goes the same way out. The server
/// lays its ground `GROUND_PAST` m past the town's edge each way.
///
/// The world grown (the owner, 2026-11-03: "town: let's grow not copy"): the verge 100 m
/// wider (39 m before) and each straight 200 m longer (the corners' centres 63 m out before),
/// the corners as they were, so the ring encloses a band round the town: the outskirts on
/// its south and east sides (`grow.rs`), open ground on the others.
pub const HW_VERGE: f32 = 139.0;
pub const HW_WIDTH: f32 = 19.5;
pub const HW_CORNER: f32 = 163.0;
pub const HW_BANK: f32 = 12.0;
pub const HW_EASE: f32 = 60.0;
pub const HW_EASE_IN: f32 = 40.0;
pub const HW_RADIUS: f32 = 110.0;
pub const GROUND_PAST: f32 = 195.0;
/// How far past the town's edge its own ground body reaches, as it did before the world grew:
/// the band's ground beyond is four boxes round it (`grow.rs`), for one ground body the size
/// of the grown world shifted the town's every contact with it (spider3's hunt lost its prey).
pub const TOWN_GROUND: f32 = 95.0;
pub const HW_WALL_GAP: f32 = 5.0;
pub const HW_WALL_HEIGHT: f32 = 6.0;
pub const HW_FENCE: f32 = 40.0;
/// The barrier: a plain concrete wall, (width, height), metres, its road side straight up
/// (the owner, 2026-11-01: the Jersey barrier's first step was "too easy to hit that and go
/// flying").
pub const HW_BARRIER: (f32, f32) = (0.4, 1.0);
/// The jump ramps in the town (the owner, 2026-11-01: "a couple ramps in the middle of the
/// city to intentionally go flying"): length, width and the height of the lip, metres.
pub const RAMP: [f32; 3] = [7.0, 4.0, 1.3];
/// How wide the jump ramps are since D-140's addition (m; the owner: "let's make the ramps
/// wider"), where `RAMP` says 4.
pub const RAMP_WIDE: f32 = 8.0;
/// How far under the banked road's surface its solid fill's top is, metres.
pub const SOLID_UNDER: f32 = 0.04;
/// A street's width kerb line to kerb line, and the sidewalk's width along each block's side
/// (the generator's `ST` and `SW`; `streets` are the streets' middles).
pub const STREET: f32 = 22.0;
pub const SIDEWALK: f32 = 3.0;

/// The north straight a bridge (D-140; the owner: "turn the north part of the highway into a
/// bridge so that you can access the bldgs under the highway"): its road's top this high where it
/// is all the way up (m), its deck this thick, and its ramps this long from where each corner ends
/// (its rise a half cosine over them, so a car feels no crest: at its steepest a tenth, and bent no
/// tighter than 350 m over its top). Where the corners' slant comes in, the last `HW_EASE` m of
/// the straight each end, it is filled solid to the ground; between, it stands on piers, open
/// under, from the band north of the town through to the race track's inside edge.
pub const BRIDGE_UP: f32 = 7.0;
pub const BRIDGE_DECK: f32 = 0.8;
pub const BRIDGE_RAMP: f32 = 110.0;
/// How far either way of the north straight's middle the bridge stands open (m): where the
/// corners' slant begins, the end of the solid ramps.
pub const BRIDGE_OPEN: f32 = HW_CORNER - HW_EASE;

/// How far the highway is lifted at `p` (x and z) by the north straight's bridge (D-140): 0 off
/// the north straight, rising from each corner's end to `BRIDGE_UP` `BRIDGE_RAMP` m along.
pub fn bridge_lift(p: Vec3) -> f32 {
    if p.z <= HW_CORNER || p.x.abs() > HW_CORNER {
        return 0.0;
    }
    let s = (HW_CORNER - p.x.abs()).min(BRIDGE_RAMP);
    if s >= BRIDGE_RAMP {
        return BRIDGE_UP;
    }
    BRIDGE_UP * (1.0 - (std::f32::consts::PI * s / BRIDGE_RAMP).cos()) / 2.0
}

/// Whether the ring runs level between `p` and `q` (on the ground or all the way up the bridge):
/// a straight's pieces there are joined into one.
fn even(p: Vec3, q: Vec3, bank: f32) -> bool {
    bank_at(p, bank) == 0.0 && bank_at(q, bank) == 0.0 && {
        let (a, b) = (bridge_lift(p), bridge_lift(q));
        a == b && (a == 0.0 || a == BRIDGE_UP)
    }
}

/// The ring `d` m out from the highway's inner edge (`h0` m from the middle), round
/// anticlockwise seen from above from the +x side: each side's straight, then the corner
/// after it, in pieces of about `straight` m and `arc` m. Each piece: its two ends and the
/// outward direction at its middle.
pub fn ring(h0: f32, d: f32, straight: f32, arc: f32) -> Vec<(Vec3, Vec3, Vec3)> {
    use std::f32::consts::FRAC_PI_2;
    let (c, l) = (HW_CORNER, h0 + d);
    let r = l - c;
    let mut out = Vec::new();
    for k in 0..4 {
        let (n, t) = side(k);
        let m = ((2.0 * c) / straight).ceil().max(1.0) as usize;
        for i in 0..m {
            let s0 = -c + 2.0 * c * i as f32 / m as f32;
            let s1 = -c + 2.0 * c * (i + 1) as f32 / m as f32;
            out.push((n * l + t * s0, n * l + t * s1, n));
        }
        let centre = (n + t) * c;
        let a0 = k as f32 * FRAC_PI_2;
        let m = ((r * FRAC_PI_2) / arc).ceil().max(1.0) as usize;
        let at = |b: f32| centre + Vec3::new(b.cos(), 0.0, b.sin()) * r;
        for i in 0..m {
            let b0 = a0 + FRAC_PI_2 * i as f32 / m as f32;
            let b1 = a0 + FRAC_PI_2 * (i + 1) as f32 / m as f32;
            let bm = (b0 + b1) / 2.0;
            out.push((at(b0), at(b1), Vec3::new(bm.cos(), 0.0, bm.sin())));
        }
    }
    out
}

/// How far out of the highway's inner edge (`h0` m from the middle) `p` is, along the ring's
/// rounded square (straight out on a side, from the corner's centre on a corner).
pub fn out_of(p: Vec3, h0: f32) -> f32 {
    let c = HW_CORNER;
    let (x, z) = (p.x.abs(), p.z.abs());
    let r = if x > c && z > c {
        c + ((x - c).powi(2) + (z - c).powi(2)).sqrt()
    } else {
        x.max(z)
    };
    r - h0
}

/// The highway's slant at `p`, radians, for corners banked `bank` radians: all of it round
/// the middle of a corner, coming in from flat over the last `HW_EASE` m of each straight
/// and the first `HW_EASE_IN` m round, smoothly (a smootherstep, its rise and its bending
/// starting and ending at nothing: a straight-line ease over 35 m made the outer lanes rise
/// at a steady pitch and stop rising at the corner, a crest that jolted a car 42 m/s² at
/// 100 km/h; 40 m on the straight alone, 12.9 m/s² at 120 km/h as a snapshot sees it).
pub fn bank_at(p: Vec3, bank: f32) -> f32 {
    bank_round(p, bank, HW_RADIUS)
}

/// The slant at `p` of a ring about the highway's corners whose inner edge goes round them at
/// `radius` m (the highway's `HW_RADIUS`, the race track's `track::TRACK_RADIUS`, D-129), eased
/// in as `bank_at` says: over the last `HW_EASE` m of each straight and the first `HW_EASE_IN` m
/// round its own inner edge.
pub fn bank_round(p: Vec3, bank: f32, radius: f32) -> f32 {
    use std::f32::consts::FRAC_PI_2;
    let c = HW_CORNER;
    let (x, z) = (p.x.abs(), p.z.abs());
    // how far round the corner from its nearer end (negative: short of it, on a straight)
    let past = if x > c && z > c {
        let b = (z - c).atan2(x - c);
        b.min(FRAC_PI_2 - b) * radius
    } else {
        x.min(z) - c
    };
    let u = ((past + HW_EASE) / (HW_EASE + HW_EASE_IN)).clamp(0.0, 1.0);
    bank * u * u * u * (u * (6.0 * u - 15.0) + 10.0)
}

/// Side `k` of the ring (0: +x, then anticlockwise): its outward direction and the way along
/// it the ring runs, exactly.
fn side(k: usize) -> (Vec3, Vec3) {
    match k % 4 {
        0 => (Vec3::X, Vec3::Z),
        1 => (Vec3::Z, -Vec3::X),
        2 => (-Vec3::X, -Vec3::Z),
        _ => (-Vec3::Z, Vec3::X),
    }
}

/// The world's axis along side `k` of the ring (+z along the sides facing ±x, +x along the
/// others): where a street meets a side is its place on this axis.
fn axis(k: usize) -> Vec3 {
    if k % 2 == 0 { Vec3::Z } else { Vec3::X }
}

/// The frame of an upright box along `a`-`b`: along it, its rotation, and its up (square to
/// it, in the vertical plane through it).
fn upright(a: Vec3, b: Vec3) -> (Vec3, Quat, Vec3) {
    let x = (b - a).normalize_or_zero();
    let up = (Vec3::Y - x * x.dot(Vec3::Y)).normalize_or_zero();
    let z = x.cross(up);
    (x, Quat::from_mat3(&glam::Mat3::from_cols(x, up, z)), up)
}

fn is_quarter(v: &f32) -> bool {
    (*v - std::f32::consts::FRAC_PI_2).abs() < 1e-6
}

fn is_zero(v: &[f32; 3]) -> bool {
    *v == [0.0; 3]
}

/// The sidewalk's height above the road, and the width of the slope its edge is.
pub const KERB_HEIGHT: f32 = 0.15;
/// The race track's gate lamps (D-136): how far either side of a gate's middle along the road,
/// how far their arms reach in toward it, and their light (intensity and reach; the road's
/// sodium lamps' are 2.3 and 26).
pub const GATE_LAMP_OUT: f32 = 8.5;
/// The highway lamps' second arm, out over the sound wall toward the race track (m, D-136's
/// addition): a metre past the wall's cap.
pub const HW_LAMP_REACH2: f32 = 5.5;
/// A help point on the race track's side of the sound wall (D-136's addition): its box (width,
/// height, depth, m) and how far up its bottom is.
pub const HELP_BOX: [f32; 3] = [0.24, 0.34, 0.1];
pub const HELP_UP: f32 = 1.0;
const GATE_LAMP_REACH: f32 = 2.2;
const GATE_LAMP_LIGHT: (f32, f32) = (2.7, 30.0);
pub const KERB_SLOPE: f32 = 0.4;

/// A solid part of the city, as the client draws it; `s` names its colour slot.
#[derive(Serialize, Clone)]
#[serde(tag = "k", rename_all = "lowercase")]
pub enum Part {
    Box {
        b: [f32; 6],
        s: String,
        cell: f32,
        bottom: bool,
    },
    Rbox {
        c: [f32; 3],
        h: [f32; 3],
        q: [f32; 4],
        s: String,
        /// Drawn this much proud of where it collides: on its two sides (its own ±z), over its
        /// top, under its bottom. Every other piece of the highway's barrier and walls is, so
        /// where two pieces overlap one face shows (D-94).
        #[serde(skip_serializing_if = "is_zero")]
        skin: [f32; 3],
    },
    Quad {
        p0: [f32; 3],
        u: [f32; 3],
        v: [f32; 3],
        n: [f32; 3],
        s: String,
        cell: f32,
    },
    Cyl {
        x: f32,
        y: f32,
        z: f32,
        r: f32,
        h: f32,
        sides: u32,
        s: String,
        cap: bool,
        /// Its bottom drawn: it stands on nothing that covers it (D-94).
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        bottom: bool,
    },
    Cone {
        x: f32,
        y: f32,
        z: f32,
        r: f32,
        h: f32,
        sides: u32,
        s: String,
        /// Its base drawn: it stands on nothing that covers it (D-94).
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        base: bool,
    },
    /// A surface of triangles (`t`, indices into `v`), drawn `lift` m above where it collides
    /// (the banked highway's corners, which come down to the ground).
    Surface {
        v: Vec<[f32; 3]>,
        t: Vec<[u32; 3]>,
        lift: f32,
        s: String,
    },
    /// A sidewalk's round corner: a quarter of a disc of radius `r - w` at height `h` about
    /// (x, z), sloping down to the road at radius `r`, from angle `a0` (from +x toward +z)
    /// a quarter turn on, in `sides` straight pieces.
    Corner {
        x: f32,
        z: f32,
        r: f32,
        w: f32,
        h: f32,
        a0: f32,
        sides: u32,
        s: String,
        /// How far round it turns (radians): a quarter turn at a square corner, another where the
        /// block's corner is not square (a layout's, D-180).
        #[serde(skip_serializing_if = "is_quarter")]
        span: f32,
    },
    /// What stood here is gone (D-176): a plot re-made took it away. Kept in its place so no
    /// index into the town's parts moves while the world runs; nothing is drawn or made of it.
    Gone,
}

#[derive(Serialize, Clone)]
pub struct Light {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub color: String,
    pub i: f32,
    pub r: f32,
    pub ch: u8,
    pub dir: Option<[f32; 3]>,
    pub co: f32,
    pub ci: f32,
}

/// Unlit triangles of one channel: positions, colours, and how much each vertex wobbles
/// (a flame's tip).
#[derive(Serialize, Clone, Default)]
pub struct Glow {
    pub p: Vec<f32>,
    pub c: Vec<f32>,
    pub w: Vec<f32>,
}

/// The soft glow drawn around lights of one channel: positions, colours, sizes.
#[derive(Serialize, Clone, Default)]
pub struct Halos {
    pub p: Vec<f32>,
    pub c: Vec<f32>,
    pub s: Vec<f32>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Sign {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub nx: f32,
    pub nz: f32,
    pub w: f32,
    pub h: f32,
    pub text: String,
    pub color: String,
    pub state: String,
    pub ch: u8,
    /// A second, smaller line under the text (the shooting range's board, lit from inside,
    /// `state` "board", not neon).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sub: String,
    /// A screen (`state` "screen", D-126): which of the game's screens the page draws on it
    /// from the rows the server sends (`play::screen`), its `text` unused.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen: Option<usize>,
}

#[derive(Serialize, Clone)]
pub struct Tour {
    pub a: f32,
    pub c: [f32; 2],
}

/// An abandoned car that can be pushed: where it stands, which way it faces, its paint.
#[derive(Clone)]
pub struct CarProp {
    pub at: Vec3,
    pub yaw: f32,
    pub slot: String,
    /// The lot or the re-made plot that parked it there (D-176), none on the street.
    pub owner: Option<Owner>,
}

/// A vehicle to drive, parked: its file, where it stands, its heading in degrees.
#[derive(Clone)]
pub struct Parked {
    pub model: &'static str,
    pub at: Vec3,
    pub heading: f32,
}

/// What the client draws (`Serialize`), and what only the server needs (skipped).
#[derive(Serialize, Clone, Default)]
pub struct City {
    pub seed: u32,
    pub half: f32,
    pub streets: Vec<f32>,
    pub parts: Vec<Part>,
    pub lights: Vec<Light>,
    pub emis: Vec<Glow>,
    pub halos: Vec<Halos>,
    pub signs: Vec<Sign>,
    pub crystal: Option<[f32; 3]>,
    pub tour: Option<Tour>,
    /// Where players started until D-140, on the street that runs north up the town's middle:
    /// what the town's places keep clear of (the raised places, the alleys, the homes) and where
    /// tests and scenes build.
    pub spawn: [f32; 3],
    /// Where players start (D-140): beside the fountain before the hospital in the north district.
    pub start: [f32; 3],
    /// The car parked there with the jeep and the motorbike (D-140, the car park's sedan): a model,
    /// where it stands, which way it faces (degrees, 0 along +z); made with the car park's cars.
    #[serde(skip)]
    pub start_cars: Vec<(&'static str, [f32; 3], f32)>,
    /// The auto shop and the burger place (D-36).
    pub shop: Option<AutoShop>,
    pub diner: Option<Diner>,
    /// The car lot (the owner, 2026-11-02), at the dealership since D-128.
    pub lot: Option<CarLot>,
    /// The car dealership on the outskirts (D-128): its showroom, the pad and the terminal that
    /// builds a car.
    pub dealer: Option<Dealer>,
    /// The race track's pits at its north gate (D-136): the bay, the pit boxes that repair, the
    /// garage's terminal and its pad, the footbridge.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pits: Option<Pits>,
    /// Where the vehicles that left the car lot stand (D-131): the showroom's two, the bus, the
    /// plow and the police round a building.
    #[serde(skip)]
    pub homes: Vec<Home>,
    /// The helipads (D-138): the helicopter's, and the two roofs' (`helipads.rs`).
    #[serde(skip)]
    pub helipads: Vec<Helipad>,
    /// The charging posts for the cyber truck's battery (D-74).
    pub chargers: Vec<Charger>,
    /// The outskirts (D-54): the freight yard's warehouse and the off-road ground, for the
    /// game and its tests.
    #[serde(skip)]
    pub outskirts: Option<Outskirts>,
    /// Loose things the game makes that move, asleep until touched (pallets, crates, cartons,
    /// drums in the freight yard).
    #[serde(skip)]
    pub loose: Vec<Loose>,
    #[serde(skip)]
    pub foot: Vec<[f32; 4]>,
    #[serde(skip)]
    pub cars: Vec<CarProp>,
    #[serde(skip)]
    pub crates: Vec<Vec3>,
    #[serde(skip)]
    pub parked: Vec<Parked>,
    /// The burnt-out and police cars, which stay put: where each stands and its yaw.
    #[serde(skip)]
    pub wrecks: Vec<(Vec3, f32)>,
    /// How many of `parts` and of `lights` are the town's (0: all of them); the rest are
    /// the highway and the walls around it.
    #[serde(skip)]
    pub town_parts: usize,
    #[serde(skip)]
    pub town_lights: usize,
    /// Boxes that only collide, never drawn: the fence above the closing wall beyond the race
    /// track (centre, half sizes, rotation), made at the first step with the track (D-129).
    #[serde(skip)]
    pub fences: Vec<([f32; 3], [f32; 3], [f32; 4])>,
    /// The fence as it stood above the highway's sound wall until the race track moved the
    /// world's edge out (D-129): the game makes it where it always made the fence, so every body
    /// made after it is made as it was, and takes it away at the first step.
    #[serde(skip)]
    pub old_fences: Vec<([f32; 3], [f32; 3], [f32; 4])>,
    /// Where the race track's gates cut the highway's barrier, its sound wall and its posts
    /// (D-129): the parts as they stood (`Uncut::was`) are made in their place, so every body
    /// keeps its number, and the cut ones replace them at the first step.
    #[serde(skip)]
    pub uncut: Vec<Uncut>,
    /// Solids that collide as drawn elsewhere (by `Surface`s): convex hulls of points in the
    /// world, the banked road and its shelf filled down to below the ground, and the ramps.
    #[serde(skip)]
    pub solids: Vec<Vec<[f32; 3]>>,
    /// The jump ramps: each one's middle on the ground and the way up it.
    #[serde(skip)]
    pub ramps: Vec<(Vec3, Vec3)>,
    /// The highway's corners' slant, radians (`HW_BANK`).
    #[serde(skip)]
    pub bank: f32,
    /// What the fire barrels, the street lamps' posts and the police car were built of
    /// (D-29), for `take_props` to lift out of the city and the game to make things that
    /// move. Recording them changes nothing generated.
    #[serde(skip)]
    pub barrels: Vec<BarrelMark>,
    #[serde(skip)]
    pub posts: Vec<PostMark>,
    #[serde(skip)]
    pub cops: Vec<CopMark>,
    /// Where the town's random numbers ended: the same with or without the shops' insides and
    /// the auto shop's block (D-36, D-37), which draw none of them.
    #[serde(skip)]
    pub rng_end: u32,
    /// How many of `parts` are the shooting range's (the last of them; `take_props` takes none
    /// of those), and the hulls its berms collide as (D-66). The game makes their solids after
    /// everything else's, so the town's bodies are made as they were before it.
    #[serde(skip)]
    pub range_parts: usize,
    /// How many parts just before the range's are the charging posts' (D-74), made solid by
    /// the game after everything else.
    #[serde(skip)]
    pub charger_parts: usize,
    #[serde(skip)]
    pub range_solids: Vec<Vec<[f32; 3]>>,
    /// The robots' base round the factory and the range (D-189), and how many of `parts` are its:
    /// the last of the range's (counted in `range_parts` too). The game makes their solids at the
    /// end of the first step (`play::base`), not with the range's.
    #[serde(skip)]
    pub base: Option<base::Base>,
    #[serde(skip)]
    pub base_parts: usize,
    /// The range's paper faces and lanes' boards, which the page draws itself (D-70).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range_view: Option<RangeView>,
    /// The hospital, where the dead start again (D-80), and how many of `parts` are its (those
    /// just before the range's): the game makes their solids after everything else's, as the
    /// range's, so the town's bodies are made as they were before it.
    #[serde(skip)]
    pub hospital: Option<Hospital>,
    #[serde(skip)]
    pub hospital_parts: usize,
    /// The glowing boxes (`e_box`), each closed: what is inside one is not seen (the town's
    /// surfaces test, D-94).
    #[serde(skip)]
    pub glow_boxes: Vec<[f32; 6]>,
    /// Each glowing box's channel and colour (D-102: lifted with the thing it is on).
    #[serde(skip)]
    pub glow_of: Vec<(u8, [f32; 3])>,
    /// What else in the town moves and breaks (D-102): the parking lots' floodlights, the
    /// corners' signals, the phone booths, the shops' boards and awnings, the tall signs on the
    /// buildings' fronts, the parks' benches and trees, the petrol pumps, the masts and boxes on
    /// the roofs and the blocks of rubble; for `take_props` to lift
    /// out of the city and the game to make things that move. Recording them changes nothing
    /// generated.
    #[serde(skip)]
    pub things: Vec<ThingMark>,
    /// The two dark alleys made for the spiders (D-100), and how many of `parts` are theirs (the
    /// last of them, after the range's): the game makes their solids after everything else's.
    #[serde(skip)]
    pub alleys: Vec<AlleyMark>,
    #[serde(skip)]
    pub alley_parts: usize,
    /// The raised places to step up onto (D-116), and how many of `parts` are theirs (the last of
    /// them, after the alleys' walls): the game makes their solids at the first step, after the
    /// alleys' walls.
    #[serde(skip)]
    pub raised: Vec<RaisedMark>,
    #[serde(skip)]
    pub raised_parts: usize,
    /// The billboard downtown (D-126), a thing among `things`, made after the raised places and
    /// lifted out with the other things.
    #[serde(skip)]
    pub billboard: Option<BillboardMark>,
    /// How many of `parts` are the places made last of all, after the raised places: the
    /// dealership's (D-128) and the corner building's (D-131); the game makes their solids at the
    /// first step after everything else (`Game::make_last`).
    #[serde(skip)]
    pub last_parts: usize,
    /// How many of those are the corner building's, the last of them but the court house's
    /// (D-131).
    #[serde(skip)]
    pub corner_parts: usize,
    /// The court house (D-146) and how many of `parts` are its, the last of the places made last;
    /// the game makes them at the very end of the first step (`Game::make_court`).
    #[serde(skip)]
    pub court: Option<Court>,
    #[serde(skip)]
    pub court_parts: usize,
    /// The race track round the outside of the highway (D-129): its gates, its start line and
    /// its grid; how many of `parts` are its (the very last, after the dealership's) and the
    /// hulls its banked corners collide as. The game makes them at the first step after the
    /// dealership's (`Game::make_track`).
    #[serde(skip)]
    pub track: Option<Track>,
    #[serde(skip)]
    pub track_parts: usize,
    /// How many of `parts` are the pit stop's two charging bays' and their posts' (D-167): the
    /// last of the race track's, the very last of all. The game makes them after everything else
    /// at its first step (`Game::make_pit_charger`), never with the track.
    #[serde(skip)]
    pub pit_charger_parts: usize,
    /// The race track's leaderboard and timing tower by its start line (D-135): things among
    /// `things`, generated with the dealership's and made at the first step after everything else.
    #[serde(skip)]
    pub lap_boards: Vec<LapBoard>,
    /// The race's screens (D-136): the start lights' gantry's, then the photo finish board's two.
    #[serde(skip)]
    pub race_boards: Vec<LapBoard>,
    /// The lap records' small board behind the start switch, its face to it (D-157), generated
    /// after the race's and made at the first step after everything else, its screen the last.
    #[serde(skip)]
    pub record_board: Option<LapBoard>,
    /// The help points on the race track's side of the sound wall, one under each highway lamp's
    /// track-side head (D-136's addition; the owner: "add a little 911/help thing under the lamps
    /// along the track along the wall but not too obtrusive, click the help button and be
    /// teleported back to the pit"): each its button's middle and the way it faces (to the track).
    #[serde(skip)]
    pub help: Vec<(Vec3, Vec3)>,
    #[serde(skip)]
    pub track_solids: Vec<Vec<[f32; 3]>>,
    /// The generated blocks (D-176: all but the auto shop's old block and the middle block), and
    /// each of their lots as generated: what a plot re-made takes away.
    #[serde(skip)]
    pub gen_blocks: Vec<[f32; 4]>,
    #[serde(skip)]
    pub lots: Vec<LotMark>,
    /// Each re-made plot's town (D-176), drawn after the town's own parts: its parts, glowing
    /// triangles, halos and signs (its lights are on the ends of `lights`). Empty for a plot as
    /// generated.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub plots: Vec<Frag>,
    /// What a plot's own town is (`daily::kind_name`), in a city made by `plot_town`.
    #[serde(skip)]
    pub plot_kind: Option<usize>,
    /// Each block's outline (the nine in the generator's order, anticlockwise from its south-west
    /// corner; D-180).
    #[serde(skip)]
    pub block_polys: Vec<Vec<[f32; 2]>>,
    /// The layout it was made as (D-180), its blocks' outlines (each a plan's face inset) and plots
    /// in their frames, and its streets' graph; empty for the grid.
    #[serde(skip)]
    pub layout: layouts::Layout,
    #[serde(skip)]
    pub layout_blocks: Vec<Vec<[f32; 2]>>,
    #[serde(skip)]
    pub layout_plots: Vec<daily::Plot>,
    /// A layout's islands: faces of its streets too small for a block, paved a metre in from the
    /// road's edge (their outlines, the paving's inner edge).
    #[serde(skip)]
    pub layout_islands: Vec<Vec<[f32; 2]>>,
    #[serde(skip)]
    pub layout_graph: Option<layouts::Graph>,
    /// Where the places that may move stand (D-180's stage 4): each at home in the grid.
    #[serde(skip)]
    pub sites: sites::Sites,
    /// The town's ground when it has hills (D-186), everything set on it.
    #[serde(skip)]
    pub hills: Option<hills::Hills>,
    /// The buildings one walks into and their doors (D-186's addition): what the hills set down
    /// level with the street at their doors, steps up where not.
    #[serde(skip)]
    pub rooms: Vec<hills::Room>,
    /// The hulls under a lot's rooms and their steps on hills (D-186's addition), each list with
    /// the index of a part of that lot's that has no body of its own, so the hulls' body goes with
    /// the lot when a plot is re-made over it.
    #[serde(skip)]
    pub room_solids: Vec<(usize, Vec<Vec<[f32; 3]>>)>,
    /// The laid asphalt's surfaces on hills (D-186's addition), drawn only: the hulls under them
    /// are what collides (by their parts' indices, remapped in `take_props`).
    #[serde(skip)]
    pub mesh_off: Vec<usize>,
}

/// Parts of the highway as they stood before the race track's gates were cut through them
/// (D-129): `was` stood where `parts[at..at + now]` stand now.
#[derive(Clone)]
pub struct Uncut {
    pub at: usize,
    pub was: Vec<Part>,
    pub now: usize,
}

/// The pieces of the city one prop added: its parts, each channel's emissive triangles and
/// halos, and its lights (start and end of each).
#[derive(Clone, Default, Debug)]
pub struct Made {
    pub parts: (usize, usize),
    pub emis: Vec<(usize, usize)>,
    pub halos: Vec<(usize, usize)>,
    pub lights: (usize, usize),
    /// Its glowing boxes (`City::glow_boxes`) and its signs (D-102).
    pub glows: (usize, usize),
    pub signs: (usize, usize),
}

#[derive(Clone, Debug)]
pub struct BarrelMark {
    /// Its foot's middle.
    pub at: Vec3,
    pub ch: u8,
    pub made: Made,
    /// The lot or the re-made plot it stands on (D-176).
    pub owner: Option<Owner>,
}

#[derive(Clone, Debug)]
pub struct PostMark {
    /// Its thing file (D-127): `lamp-post`, `highway-lamp`, `lot-lamp` or `yard-lamp`.
    pub file: &'static str,
    /// Its foot's middle on the sidewalk, and its lamp's middle (the head's underside).
    pub base: Vec3,
    pub head: Vec3,
    /// Its light's channel, if its lamp works.
    pub lit: Option<u8>,
    /// A second lamp's middle (the highway's lamps' toward the race track, D-136's addition).
    pub head2: Option<Vec3>,
    pub made: Made,
}

#[derive(Clone, Debug)]
pub struct CopMark {
    pub at: Vec3,
    pub yaw: f32,
    pub made: Made,
}

/// A kind of thing in the town that moves and breaks (D-102).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Thing {
    /// A parking lot's floodlight: a 9 m pole and its lamp, lit or long dead.
    Floodlight,
    /// A corner's signal: its pole, its head and its amber lamp.
    Signal,
    /// A phone booth on the sidewalk, its lit band round the top.
    Booth,
    /// A shop's sign board over its window, its neon words on it.
    Board,
    /// A tall sign standing out from a building's front on a bracket, its neon tubes.
    Blade,
    /// An awning over a shop's window.
    Awning,
    /// A bench in a park.
    Bench,
    /// A petrol pump.
    Pump,
    /// A tree in a park.
    Tree,
    /// A mast on a tower's roof, its red lamp blinking.
    Mast,
    /// A box on a roof (a vent, the plant).
    RoofBox,
    /// A block of rubble from a building that fell.
    Debris,
    /// The billboard downtown (D-126): two posts, its frame and its screen, one body.
    Billboard,
    /// A flag on its pole at the dealership (D-128).
    Flag,
    /// The sign on a pylon on the dealership's corner (D-128), its neon words on both faces.
    Pylon,
    /// The corner building's furniture (D-131): a shop's shelf of goods, a table, a chair, a bed,
    /// a sofa.
    Shelf,
    Table,
    Chair,
    Bed,
    Sofa,
    /// The race track's leaderboard by the start line (D-135): two posts, a frame and its screen,
    /// one body, as the billboard downtown.
    LapBoard,
    /// The race track's timing tower across from it (D-135): a column and its screen.
    TimingTower,
    /// The start lights' gantry over the line (D-136): two posts, a beam and its board.
    StartGantry,
    /// The photo finish's board before race control (D-136): two posts and a frame with two screens.
    PhotoBoard,
    /// The lap records' small board behind the start switch, its face to it (D-157): two posts, a
    /// frame and its screen, one body.
    RecordBoard,
    /// The robots' broadcast (D-178), made by the game at the first step, not by the town: a
    /// screen on two short legs on a roof (the court house's), a screen on a wall (the hospital's
    /// front), a gantry over the ring highway with a screen each way.
    BroadcastRoof,
    BroadcastWall,
    HighwayGantry,
}

impl Thing {
    /// Every kind, in order.
    #[cfg_attr(not(test), allow(dead_code))]
    pub const ALL: [Thing; 28] = [
        Thing::Floodlight,
        Thing::Signal,
        Thing::Booth,
        Thing::Board,
        Thing::Blade,
        Thing::Awning,
        Thing::Bench,
        Thing::Pump,
        Thing::Tree,
        Thing::Mast,
        Thing::RoofBox,
        Thing::Debris,
        Thing::Billboard,
        Thing::Flag,
        Thing::Pylon,
        Thing::Shelf,
        Thing::Table,
        Thing::Chair,
        Thing::Bed,
        Thing::Sofa,
        Thing::LapBoard,
        Thing::TimingTower,
        Thing::StartGantry,
        Thing::PhotoBoard,
        Thing::RecordBoard,
        Thing::BroadcastRoof,
        Thing::BroadcastWall,
        Thing::HighwayGantry,
    ];
    /// Its file, `things/<file>.toml` (D-127): what it is made of, how heavy, how held.
    pub fn file(self) -> &'static str {
        match self {
            Thing::Floodlight => "floodlight",
            Thing::Signal => "signal",
            Thing::Booth => "booth",
            Thing::Board => "board",
            Thing::Blade => "blade",
            Thing::Awning => "awning",
            Thing::Bench => "bench",
            Thing::Pump => "pump",
            Thing::Tree => "tree",
            Thing::Mast => "mast",
            Thing::RoofBox => "roof-box",
            Thing::Debris => "debris",
            Thing::Billboard => "billboard",
            Thing::Flag => "flag-pole",
            Thing::Pylon => "pylon-sign",
            Thing::Shelf => "shelf",
            Thing::Table => "table",
            Thing::Chair => "chair",
            Thing::Bed => "bed",
            Thing::Sofa => "sofa",
            Thing::LapBoard => "leaderboard",
            Thing::TimingTower => "timing-tower",
            Thing::StartGantry => "start-gantry",
            Thing::PhotoBoard => "photo-board",
            Thing::RecordBoard => "record-board",
            Thing::BroadcastRoof => "broadcast-roof",
            Thing::BroadcastWall => "broadcast-wall",
            Thing::HighwayGantry => "highway-gantry",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Thing::Floodlight => "floodlight",
            Thing::Signal => "signal",
            Thing::Booth => "booth",
            Thing::Board => "board",
            Thing::Blade => "blade",
            Thing::Awning => "awning",
            Thing::Bench => "bench",
            Thing::Pump => "pump",
            Thing::Tree => "tree",
            Thing::Mast => "mast",
            Thing::RoofBox => "roof box",
            Thing::Debris => "debris",
            Thing::Billboard => "billboard",
            Thing::Flag => "flag",
            Thing::Pylon => "pylon sign",
            Thing::Shelf => "shelf",
            Thing::Table => "table",
            Thing::Chair => "chair",
            Thing::Bed => "bed",
            Thing::Sofa => "sofa",
            Thing::LapBoard => "leaderboard",
            Thing::TimingTower => "timing tower",
            Thing::StartGantry => "start gantry",
            Thing::PhotoBoard => "photo board",
            Thing::RecordBoard => "record board",
            Thing::BroadcastRoof => "broadcast screen on a roof",
            Thing::BroadcastWall => "broadcast screen on a wall",
            Thing::HighwayGantry => "highway gantry",
        }
    }
}

/// A thing that moves and breaks (D-102): its kind, what it added to the city, and where it is
/// held to the world (its foot on the ground, its back on a wall), or none: free.
#[derive(Clone, Debug)]
pub struct ThingMark {
    pub kind: Thing,
    pub made: Made,
    pub anchor: Option<Vec3>,
    /// Made at the first step after everything else (the dealership's and the corner building's,
    /// D-128, D-131: what stands on what is made then).
    pub last: bool,
    /// The lot or the re-made plot it belongs to (D-176): it goes when its plot is re-made.
    pub owner: Option<Owner>,
}

/// The props lifted out of the city (D-29): where each is and which of the city's lights
/// (indices after the lifting) it carries.
#[derive(Clone, Debug, Default)]
pub struct Props {
    pub barrels: Vec<Barrel>,
    pub posts: Vec<Post>,
    /// The police car: where it stood and its yaw (as the abandoned cars' are given).
    pub cops: Vec<(Vec3, f32)>,
    /// What else moves and breaks (D-102).
    pub things: Vec<ThingProp>,
}

/// A thing lifted out of the city (D-102): its kind, where it is held (or free), its shapes as
/// drawn, its glowing boxes, its halos, its lights (indices after the lifting: baked in the
/// city until it breaks away) and its signs.
#[derive(Clone, Debug)]
pub struct ThingProp {
    pub kind: Thing,
    pub anchor: Option<Vec3>,
    /// Made at the first step after everything else (`ThingMark::last`).
    pub last: bool,
    pub shapes: Vec<Shaped>,
    /// Each glowing box (x0, y0, z0, x1, y1, z1), its channel and colour.
    pub glows: Vec<([f32; 6], u8, [f32; 3])>,
    /// Each halo: its middle, colour, size and channel.
    pub halos: Vec<(Vec3, [f32; 3], f32, u8)>,
    pub lights: Vec<usize>,
    pub signs: Vec<Sign>,
    /// The lot or the re-made plot it belongs to (D-176).
    pub owner: Option<Owner>,
}

/// A box or an upright cylinder as the city drew it: its middle, half sizes (a cylinder's
/// radius, half height, radius) and turn, and its colour slot.
#[derive(Clone, Debug)]
pub struct Shaped {
    pub centre: Vec3,
    pub half: Vec3,
    pub rot: Quat,
    pub cyl: bool,
    pub slot: String,
}

impl Shaped {
    /// The shape of part `p`, if it is a box, a turned box or a cylinder.
    pub fn of(p: &Part) -> Option<Shaped> {
        match p {
            Part::Box { b, s, .. } => Some(Shaped {
                centre: Vec3::new(b[0] + b[3], b[1] + b[4], b[2] + b[5]) / 2.0,
                half: Vec3::new(b[3] - b[0], b[4] - b[1], b[5] - b[2]).abs() / 2.0,
                rot: Quat::IDENTITY,
                cyl: false,
                slot: s.clone(),
            }),
            Part::Rbox { c, h, q, s, .. } => Some(Shaped {
                centre: Vec3::from(*c),
                half: Vec3::from(*h),
                rot: Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize(),
                cyl: false,
                slot: s.clone(),
            }),
            Part::Cyl {
                x, y, z, r, h, s, ..
            } => Some(Shaped {
                centre: Vec3::new(*x, y + h / 2.0, *z),
                half: Vec3::new(*r, h / 2.0, *r),
                rot: Quat::IDENTITY,
                cyl: true,
                slot: s.clone(),
            }),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Barrel {
    pub at: Vec3,
    pub ch: u8,
    /// Its fire's light, baked in the city until the barrel moves.
    pub light: Option<usize>,
    /// The lot or the re-made plot it stands on (D-176).
    pub owner: Option<Owner>,
}

#[derive(Clone, Debug)]
pub struct Post {
    /// Its thing file (D-127), which the game reads for its mass and its hold.
    pub file: &'static str,
    pub base: Vec3,
    #[allow(dead_code)] // (its light's place is checked against it)
    pub head: Vec3,
    pub lit: Option<u8>,
    /// How many lit heads are last among its boxes (two: the highway's, D-136's addition).
    pub heads: usize,
    /// Its boxes as drawn (their middles, half sizes and turns; the highway's arms turn with
    /// its corners), the lamp's head last.
    pub boxes: Vec<(Vec3, Vec3, Quat)>,
    /// Its lights, baked in the city until it falls.
    pub lights: Vec<usize>,
}

/// Lifts the props out of the city (D-29): the barrels' drums and fires, the posts' poles,
/// arms and lamps (their glow and halos with them; their lights stay baked, to be put out
/// when they move), and the police car whole, its lights too (they ride on it now). The
/// game makes each a thing that moves.
pub fn take_props(c: &mut City) -> Props {
    let mut gone_parts = vec![false; c.parts.len()];
    let mut gone_tris: Vec<Vec<bool>> = c.emis.iter().map(|e| vec![false; e.w.len() / 3]).collect();
    let mut gone_halos: Vec<Vec<bool>> = c.halos.iter().map(|h| vec![false; h.s.len()]).collect();
    let mut gone_lights = vec![false; c.lights.len()];
    let mut gone_glows = vec![false; c.glow_boxes.len()];
    let mut gone_signs = vec![false; c.signs.len()];
    let mut drop = |m: &Made, lights: bool| {
        for i in m.glows.0..m.glows.1 {
            gone_glows[i] = true;
        }
        for i in m.signs.0..m.signs.1 {
            gone_signs[i] = true;
        }
        for i in m.parts.0..m.parts.1 {
            gone_parts[i] = true;
        }
        for (ch, &(a, b)) in m.emis.iter().enumerate() {
            for i in a..b {
                gone_tris[ch][i] = true;
            }
        }
        for (ch, &(a, b)) in m.halos.iter().enumerate() {
            for i in a..b {
                gone_halos[ch][i] = true;
            }
        }
        if lights {
            for i in m.lights.0..m.lights.1 {
                gone_lights[i] = true;
            }
        }
    };
    let mut posts_boxes = Vec::new();
    for p in &c.posts {
        let aligned = |b: [f32; 6]| {
            (
                Vec3::new(b[0] + b[3], b[1] + b[4], b[2] + b[5]) / 2.0,
                Vec3::new(b[3] - b[0], b[4] - b[1], b[5] - b[2]) / 2.0,
                Quat::IDENTITY,
            )
        };
        let boxes: Vec<(Vec3, Vec3, Quat)> = (p.made.parts.0..p.made.parts.1)
            .filter_map(|i| match &c.parts[i] {
                Part::Box { b, .. } => Some(aligned(*b)),
                Part::Rbox { c, h, q, .. } => Some((
                    Vec3::from(*c),
                    Vec3::from(*h),
                    Quat::from_xyzw(q[0], q[1], q[2], q[3]),
                )),
                _ => None,
            })
            .chain(p.head2.filter(|_| p.lit.is_some()).map(|h| {
                aligned([
                    h.x - 0.28,
                    h.y,
                    h.z - 0.28,
                    h.x + 0.28,
                    h.y + 0.14,
                    h.z + 0.28,
                ])
            }))
            .chain(p.lit.map(|_| {
                aligned([
                    p.head.x - 0.28,
                    p.head.y,
                    p.head.z - 0.28,
                    p.head.x + 0.28,
                    p.head.y + 0.14,
                    p.head.z + 0.28,
                ])
            }))
            .collect();
        posts_boxes.push(boxes);
        drop(&p.made, false);
    }
    for b in &c.barrels {
        drop(&b.made, false);
    }
    for k in &c.cops {
        drop(&k.made, true);
    }
    // what else moves (D-102): its shapes, glow and halos as drawn, its signs, read before
    // they go
    let mut things_drawn = Vec::new();
    for t in &c.things {
        let m = &t.made;
        let shapes: Vec<Shaped> = (m.parts.0..m.parts.1)
            .filter_map(|i| Shaped::of(&c.parts[i]))
            .collect();
        let glows = (m.glows.0..m.glows.1)
            .map(|i| (c.glow_boxes[i], c.glow_of[i].0, c.glow_of[i].1))
            .collect();
        let mut halos = Vec::new();
        for (ch, &(a, b)) in m.halos.iter().enumerate() {
            for k in a..b {
                let h = &c.halos[ch];
                halos.push((
                    Vec3::new(h.p[k * 3], h.p[k * 3 + 1], h.p[k * 3 + 2]),
                    [h.c[k * 3], h.c[k * 3 + 1], h.c[k * 3 + 2]],
                    h.s[k],
                    ch as u8,
                ));
            }
        }
        let signs = c.signs[m.signs.0..m.signs.1].to_vec();
        things_drawn.push((shapes, glows, halos, signs));
        drop(m, false);
    }
    // the lights' new places
    let mut map = vec![None; c.lights.len()];
    let mut n = 0;
    for (i, g) in gone_lights.iter().enumerate() {
        if !g {
            map[i] = Some(n);
            n += 1;
        }
    }
    let town_parts = gone_parts.iter().take(c.town_parts).filter(|g| **g).count();
    // (and those of the places made last, D-66, D-74, D-80, D-100, D-116: the hospital's, the
    // charging posts', the range's, the alleys' walls, the raised places, at the end in that
    // order)
    let n = c.parts.len();
    let gone_in = |a: usize, b: usize| gone_parts[a..b].iter().filter(|g| **g).count();
    // (and the race track's after them all, D-129, the dealership's before it, D-128)
    let track0 = n - c.track_parts;
    let track_gone = gone_in(track0, n);
    let n = track0;
    let dealer0 = n - c.last_parts;
    let dealer_gone = gone_in(dealer0, n);
    let n = dealer0;
    let raised0 = n - c.raised_parts;
    let alley0 = raised0 - c.alley_parts;
    let range0 = alley0 - c.range_parts;
    let charger0 = range0 - c.charger_parts;
    let hospital0 = charger0 - c.hospital_parts;
    let (raised_gone, alley_gone, range_gone, charger_gone, hospital_gone) = (
        gone_in(raised0, n),
        gone_in(alley0, raised0),
        gone_in(range0, alley0),
        gone_in(charger0, range0),
        gone_in(hospital0, charger0),
    );
    c.track_parts -= track_gone;
    c.last_parts -= dealer_gone;
    c.raised_parts -= raised_gone;
    // (the highway's parts the gates cut, D-129: where they stand after those lifted out before
    // them)
    for u in c.uncut.iter_mut() {
        u.at -= gone_parts[..u.at].iter().filter(|g| **g).count();
    }
    c.alley_parts -= alley_gone;
    c.range_parts -= range_gone;
    c.charger_parts -= charger_gone;
    c.hospital_parts -= hospital_gone;
    // (each lot's marks where they stand once what was lifted out is gone, D-176: still one run
    // each, what was lifted out of it taken from its ends and middle)
    {
        let kept_before = |gone: &[bool], i: usize| i - gone[..i].iter().filter(|g| **g).count();
        // (and the lots' rooms' hulls kept with a part of theirs, D-186's addition)
        for (k, _) in c.room_solids.iter_mut() {
            *k = kept_before(&gone_parts, *k);
        }
        for k in c.mesh_off.iter_mut() {
            *k = kept_before(&gone_parts, *k);
        }
        for l in c.lots.iter_mut() {
            let m = &mut l.made;
            m.parts = (
                kept_before(&gone_parts, m.parts.0),
                kept_before(&gone_parts, m.parts.1),
            );
            m.lights = (
                kept_before(&gone_lights, m.lights.0),
                kept_before(&gone_lights, m.lights.1),
            );
            m.glows = (
                kept_before(&gone_glows, m.glows.0),
                kept_before(&gone_glows, m.glows.1),
            );
            m.signs = (
                kept_before(&gone_signs, m.signs.0),
                kept_before(&gone_signs, m.signs.1),
            );
            for (ch, r) in m.emis.iter_mut().enumerate() {
                *r = (
                    kept_before(&gone_tris[ch], r.0),
                    kept_before(&gone_tris[ch], r.1),
                );
            }
            for (ch, r) in m.halos.iter_mut().enumerate() {
                *r = (
                    kept_before(&gone_halos[ch], r.0),
                    kept_before(&gone_halos[ch], r.1),
                );
            }
        }
    }
    let mut i = 0;
    c.glow_boxes.retain(|_| {
        i += 1;
        !gone_glows[i - 1]
    });
    let mut i = 0;
    c.glow_of.retain(|_| {
        i += 1;
        !gone_glows[i - 1]
    });
    let mut i = 0;
    c.signs.retain(|_| {
        i += 1;
        !gone_signs[i - 1]
    });
    let town_lights = gone_lights
        .iter()
        .take(c.town_lights)
        .filter(|g| **g)
        .count();
    let mut i = 0;
    c.parts.retain(|_| {
        i += 1;
        !gone_parts[i - 1]
    });
    let mut i = 0;
    c.lights.retain(|_| {
        i += 1;
        !gone_lights[i - 1]
    });
    if c.town_parts > 0 {
        c.town_parts -= town_parts;
    }
    if c.town_lights > 0 {
        c.town_lights -= town_lights;
    }
    for (ch, e) in c.emis.iter_mut().enumerate() {
        let keep = |t: usize| !gone_tris[ch][t];
        let (mut p, mut col, mut w) = (Vec::new(), Vec::new(), Vec::new());
        for t in 0..e.w.len() / 3 {
            if keep(t) {
                p.extend_from_slice(&e.p[t * 9..t * 9 + 9]);
                col.extend_from_slice(&e.c[t * 9..t * 9 + 9]);
                w.extend_from_slice(&e.w[t * 3..t * 3 + 3]);
            }
        }
        (e.p, e.c, e.w) = (p, col, w);
    }
    for (ch, h) in c.halos.iter_mut().enumerate() {
        let (mut p, mut col, mut sz) = (Vec::new(), Vec::new(), Vec::new());
        for k in 0..h.s.len() {
            if !gone_halos[ch][k] {
                p.extend_from_slice(&h.p[k * 3..k * 3 + 3]);
                col.extend_from_slice(&h.c[k * 3..k * 3 + 3]);
                sz.push(h.s[k]);
            }
        }
        (h.p, h.c, h.s) = (p, col, sz);
    }
    let lights_of =
        |m: &Made| -> Vec<usize> { (m.lights.0..m.lights.1).filter_map(|i| map[i]).collect() };
    let props = Props {
        barrels: c
            .barrels
            .iter()
            .map(|b| Barrel {
                at: b.at,
                ch: b.ch,
                light: lights_of(&b.made).first().copied(),
                owner: b.owner,
            })
            .collect(),
        posts: c
            .posts
            .iter()
            .zip(posts_boxes)
            .map(|(p, boxes)| Post {
                file: p.file,
                base: p.base,
                head: p.head,
                lit: p.lit,
                heads: 1 + usize::from(p.head2.is_some()),
                boxes,
                lights: lights_of(&p.made),
            })
            .collect(),
        cops: c.cops.iter().map(|k| (k.at, k.yaw)).collect(),
        things: c
            .things
            .iter()
            .zip(things_drawn)
            .map(|(t, (shapes, glows, halos, signs))| ThingProp {
                kind: t.kind,
                anchor: t.anchor,
                last: t.last,
                shapes,
                glows,
                halos,
                lights: lights_of(&t.made),
                signs,
                owner: t.owner,
            })
            .collect(),
    };
    // (the police car is not a wreck that stays put any more)
    let cops: Vec<Vec3> = c.cops.iter().map(|k| k.at).collect();
    c.wrecks
        .retain(|w| !cops.iter().any(|k| k.distance(w.0) < 0.01));
    c.barrels.clear();
    c.posts.clear();
    c.cops.clear();
    c.things.clear();
    props
}

impl City {
    /// The ground's height at `p` (x and z): the banked highway's surface where it is
    /// raised (out to the wall), else 0.
    pub fn road_y(&self, p: Vec3) -> f32 {
        let h0 = self.half + HW_VERGE;
        out_of(p, h0).clamp(0.0, HW_WIDTH) * bank_at(p, self.bank).tan() + bridge_lift(p)
    }
}

/// The pieces of the ring `d` m out from the highway's inner edge, about `len` m long, a
/// straight's level pieces joined into one: each piece's two ends on the ground (x, z).
pub fn ring_pieces(c: &City, d: f32, len: f32) -> Vec<(Vec3, Vec3)> {
    let h0 = c.half + HW_VERGE;
    let mut out: Vec<(Vec3, Vec3)> = Vec::new();
    let mut last_n = Vec3::ZERO;
    for (a, b, n) in ring(h0, d, len, len) {
        match out.last_mut() {
            Some((p, q)) if q.distance(a) < 1e-3 && n == last_n && even(*p, b, c.bank) => {
                *q = b;
            }
            _ => out.push((a, b)),
        }
        last_n = n;
    }
    out
}

/// Whether two cars' footprints overlap: rectangles 4.8 by 2 m (a car with a little room),
/// long along the car's own x turned by its yaw, as the generator draws them.
pub fn cars_touch(a: Vec3, a_yaw: f32, b: Vec3, b_yaw: f32) -> bool {
    let axes = |yaw: f32| {
        let (s, c) = yaw.sin_cos();
        [Vec3::new(c, 0.0, -s), Vec3::new(s, 0.0, c)]
    };
    let (aa, ba) = (axes(a_yaw), axes(b_yaw));
    let half = [2.4, 1.0];
    let d = (b - a).with_y(0.0);
    aa.iter().chain(ba.iter()).all(|n| {
        let r = |ax: &[Vec3; 2]| half[0] * ax[0].dot(*n).abs() + half[1] * ax[1].dot(*n).abs();
        d.dot(*n).abs() < r(&aa) + r(&ba)
    })
}

fn rgb(hex: &str) -> [f32; 3] {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0xffffff);
    [
        ((v >> 16) & 255) as f32 / 255.0,
        ((v >> 8) & 255) as f32 / 255.0,
        (v & 255) as f32 / 255.0,
    ]
}

const NEON: [&str; 8] = [
    "#ff3fa4", "#38f2ff", "#55ff6a", "#ff3a3a", "#b45cff", "#ffe14a", "#ff8a2a", "#cfe8ff",
];
const WORDS: [&str; 24] = [
    "MOTEL", "LIQUOR", "PAWN", "VIDEO", "DINER", "ARCADE", "BAR", "HOTEL", "GUNS", "DRUGS",
    "LAUNDRY", "TATTOO", "PIZZA", "DONUTS", "RADIO", "TV + VCR", "CAFE", "BOWL", "DISCO", "CHECKS",
    "OPEN 24", "KARAOKE", "GARAGE", "RECORDS",
];

/// A face of a footprint, for things along a wall: start point, along-wall unit, outward unit.
#[derive(Clone, Copy)]
struct Face {
    sx: f32,
    sz: f32,
    ux: f32,
    uz: f32,
    nx: f32,
    nz: f32,
    len: f32,
}

fn face_of(x0: f32, z0: f32, x1: f32, z1: f32, side: &str) -> Face {
    match side {
        "-z" => Face {
            sx: x0,
            sz: z0,
            ux: 1.0,
            uz: 0.0,
            nx: 0.0,
            nz: -1.0,
            len: x1 - x0,
        },
        "+z" => Face {
            sx: x1,
            sz: z1,
            ux: -1.0,
            uz: 0.0,
            nx: 0.0,
            nz: 1.0,
            len: x1 - x0,
        },
        "-x" => Face {
            sx: x0,
            sz: z1,
            ux: 0.0,
            uz: -1.0,
            nx: -1.0,
            nz: 0.0,
            len: z1 - z0,
        },
        _ => Face {
            sx: x1,
            sz: z0,
            ux: 0.0,
            uz: 1.0,
            nx: 1.0,
            nz: 0.0,
            len: z1 - z0,
        },
    }
}

fn at(f: &Face, a: f32, off: f32) -> [f32; 2] {
    [f.sx + f.ux * a + f.nx * off, f.sz + f.uz * a + f.nz * off]
}

/// The turn that faces a thing out from face `f`: its +z along the face's normal (D-127).
fn facing_out(f: &Face) -> Quat {
    Quat::from_rotation_y(f.nx.atan2(f.nz))
}

/// How a light is drawn besides its light: a halo (none for `Some(0)`, 3 m when unset),
/// offset from it, and a spot's direction and cone.
#[derive(Default, Clone, Copy)]
struct Lo {
    halo: Option<f32>,
    hoff: [f32; 3],
    dir: Option<[f32; 3]>,
    co: f32,
    ci: f32,
}

struct Gen {
    r: Rng,
    c: City,
    windows: u32,
    gas: bool,
    mech: bool,
    tvs: u32,
    park: Option<[f32; 2]>,
    /// The auto shop and the burger place (D-36), and the shops' insides (D-37); without
    /// them, the town as it was before.
    insides: bool,
    /// The things marked now are made at the first step after everything else (`ThingMark::last`:
    /// the dealership's and the corner building's, D-128, D-131).
    last: bool,
    /// The lot or the plot being built now (D-176): what is placed is marked with it.
    owner: Option<Owner>,
}

impl Gen {
    fn rnd(&mut self) -> f64 {
        self.r.next()
    }
    fn rr(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.rnd()
    }
    fn rf(&mut self, a: f32, b: f32) -> f32 {
        self.rr(a as f64, b as f64) as f32
    }
    fn ri(&mut self, a: i32, b: i32) -> i32 {
        self.rr(a as f64, (b + 1) as f64).floor() as i32
    }
    fn chance(&mut self, p: f64) -> bool {
        self.rnd() < p
    }
    fn pick<'a>(&mut self, a: &[&'a str]) -> &'a str {
        let k = (self.rnd() * a.len() as f64).floor() as usize % a.len();
        a[k]
    }

    // ------------------------------------------------------------ parts
    #[allow(clippy::too_many_arguments)]
    fn bx(&mut self, x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32, s: &str, cell: f32) {
        self.c.parts.push(Part::Box {
            b: [x0, y0, z0, x1, y1, z1],
            s: s.into(),
            cell,
            bottom: false,
        });
    }
    /// A box that blocks light (a building), and maybe the walker too.
    #[allow(clippy::too_many_arguments)]
    fn solid(&mut self, x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32, s: &str, foot: bool) {
        self.bx(x0, y0, z0, x1, y1, z1, s, 3.0);
        if foot {
            self.c.foot.push([x0, z0, x1, z1]);
        }
    }
    fn rbox(&mut self, c: Vec3, h: [f32; 3], q: Quat, s: &str) {
        self.c.parts.push(Part::Rbox {
            c: c.into(),
            h,
            q: [q.x, q.y, q.z, q.w],
            s: s.into(),
            skin: [0.0; 3],
        });
    }
    fn flat(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, s: &str, cell: f32) {
        self.c.parts.push(Part::Quad {
            p0: [x0, y, z0],
            u: [0.0, 0.0, z1 - z0],
            v: [x1 - x0, 0.0, 0.0],
            n: [0.0, 1.0, 0.0],
            s: s.into(),
            cell,
        });
    }
    /// A quad facing `n`: its corners taken in the order that faces it, for the page draws
    /// the town one-sided (D-94).
    #[allow(clippy::too_many_arguments)]
    fn facing(&mut self, p0: [f32; 3], u: [f32; 3], v: [f32; 3], n: [f32; 3], s: &str, cell: f32) {
        let (a, b) = (Vec3::from(u), Vec3::from(v));
        let (u, v) = if a.cross(b).dot(Vec3::from(n)) < 0.0 {
            (v, u)
        } else {
            (u, v)
        };
        self.c.parts.push(Part::Quad {
            p0,
            u,
            v,
            n,
            s: s.into(),
            cell,
        });
    }
    /// A block's sidewalk, `sw` m wide around (x0, z0)–(x1, z1): 15 cm up, its edge a slope
    /// `KERB_SLOPE` m wide rather than a step, and its corners round about the block's own
    /// (the owner, 2026-11-01: a kerb grazed should not be so brutal, its corners not so
    /// square). The flat top is three boxes that do not overlap (a cross), the slopes boxes
    /// tilted along each side, the corners `Corner`s.
    fn sidewalk(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, sw: f32) {
        let (h, w) = (KERB_HEIGHT, KERB_SLOPE);
        let s = "sidewalk";
        self.bx(x0 - sw + w, 0.0, z0, x1 + sw - w, h, z1, s, 3.0);
        self.bx(x0, 0.0, z0 - sw + w, x1, h, z0, s, 3.0);
        self.bx(x0, 0.0, z1, x1, h, z1 + sw - w, s, 3.0);
        // each side's slope: its foot along the road from `a` to `b`, rising toward `n`
        let mut ramp = |a: Vec3, b: Vec3, n: Vec3| {
            let up = Vec3::Y;
            let theta = h.atan2(w);
            let along = n * theta.cos() + up * theta.sin();
            let normal = up * theta.cos() - n * theta.sin();
            let edge = along.cross(normal);
            let q = Quat::from_mat3(&glam::Mat3::from_cols(along, normal, edge));
            let t = 0.1;
            let mid = (a + b) / 2.0 + n * (w / 2.0) + up * (h / 2.0) - normal * t;
            let half = [w.hypot(h) / 2.0, t, (b - a).length() / 2.0];
            self.rbox(mid, half, q, s);
        };
        ramp(
            Vec3::new(x0 - sw, 0.0, z0),
            Vec3::new(x0 - sw, 0.0, z1),
            Vec3::X,
        );
        ramp(
            Vec3::new(x1 + sw, 0.0, z0),
            Vec3::new(x1 + sw, 0.0, z1),
            -Vec3::X,
        );
        ramp(
            Vec3::new(x0, 0.0, z0 - sw),
            Vec3::new(x1, 0.0, z0 - sw),
            Vec3::Z,
        );
        ramp(
            Vec3::new(x0, 0.0, z1 + sw),
            Vec3::new(x1, 0.0, z1 + sw),
            -Vec3::Z,
        );
        use std::f32::consts::PI;
        for (x, z, a0) in [
            (x0, z0, PI),
            (x1, z0, 1.5 * PI),
            (x1, z1, 0.0),
            (x0, z1, 0.5 * PI),
        ] {
            self.c.parts.push(Part::Corner {
                x,
                z,
                r: sw,
                w,
                h,
                a0,
                sides: 8,
                s: s.into(),
                span: std::f32::consts::FRAC_PI_2,
            });
        }
    }
    /// A box along `a`-`b` (points with heights: on a banked corner's raised edge, or rising
    /// with it), `width` m across, from `y0` to `y1` above them, its ends `over` m past the
    /// piece's; upright, pitched as the piece is.
    ///
    /// Pieces in a line overlap by their `over`s, and where they do their faces lie in one
    /// plane: every other piece is drawn proud (`skin`: on its sides, over its top, under its
    /// bottom), so one face shows there (D-94); what collides is as it was.
    #[allow(clippy::too_many_arguments)]
    fn along3(
        &mut self,
        a: Vec3,
        b: Vec3,
        width: f32,
        y0: f32,
        y1: f32,
        over: f32,
        s: &str,
        skin: [f32; 3],
    ) {
        let (_, q, up) = upright(a, b);
        let mid = (a + b) / 2.0 + up * ((y0 + y1) / 2.0);
        self.rbox(
            mid,
            [(b - a).length() / 2.0 + over, (y1 - y0) / 2.0, width / 2.0],
            q,
            s,
        );
        if let Some(Part::Rbox { skin: k, .. }) = self.c.parts.last_mut() {
            *k = skin;
        }
    }
    /// A painted line `w` m wide on the road along a piece `a`-`b` (on the ground), lying on
    /// the road as it is there, banked or level.
    fn line(&mut self, a: Vec3, b: Vec3, w: f32, s: &str) {
        let u = b - a;
        let v = Vec3::new(u.z, 0.0, -u.x).normalize_or_zero() * w;
        // (a banked stretch is drawn a little above where it collides: the paint above that,
        // on any piece reaching it, D-94: by its middle, a piece ending just on it lay 5 mm
        // over it)
        let lift = if bank_at(a, self.c.bank) > 0.0
            || bank_at(b, self.c.bank) > 0.0
            || bridge_lift(a) > 0.0
            || bridge_lift(b) > 0.0
        {
            0.055
        } else {
            0.03
        };
        let on = |p: Vec3, c: &City| p + Vec3::Y * (c.road_y(p) + lift);
        let p0 = on(a - v / 2.0, &self.c);
        let pu = on(b - v / 2.0, &self.c) - p0;
        let pv = on(a + v / 2.0, &self.c) - p0;
        self.c.parts.push(Part::Quad {
            p0: p0.into(),
            u: pu.into(),
            v: pv.into(),
            n: pu.cross(pv).normalize_or_zero().into(),
            s: s.into(),
            cell: 9.0,
        });
    }
    /// The banked surface of corner `k` (after side `k`) of the ring, from the inner edge
    /// `h0` m out: the end of side `k` where the slant comes in, the corner, the start of
    /// the next side where it goes; across, the road rising outward in eight strips, then
    /// level out to `shelf` m (past the wall); a row about every metre along the inner edge
    /// (where the slant changes, every row bends the rise a little, and a car feels it).
    fn banked_corner(&mut self, k: usize, h0: f32, shelf: f32) {
        use std::f32::consts::FRAC_PI_2;
        let (c, bank) = (HW_CORNER, self.c.bank);
        let r_in = h0 - c;
        let ((n0, t0), (n1, t1)) = (side(k), side(k + 1));
        let steps = HW_EASE.ceil() as usize;
        let mut rows: Vec<(Vec3, Vec3, f32)> = (0..steps)
            .map(|i| {
                let p = n0 * h0 + t0 * (c - HW_EASE + HW_EASE * i as f32 / steps as f32);
                (p, n0, bank_at(p, bank))
            })
            .collect();
        let centre = (n0 + t0) * c;
        let a0 = k as f32 * FRAC_PI_2;
        let m = (r_in * FRAC_PI_2).ceil() as usize;
        rows.extend((0..=m).map(|i| {
            let b = a0 + FRAC_PI_2 * i as f32 / m as f32;
            let o = Vec3::new(b.cos(), 0.0, b.sin());
            // (the slant from the middle of the road, off the corner's exact ends)
            (
                centre + o * r_in,
                o,
                bank_at(centre + o * (r_in + 0.5 * HW_WIDTH), bank),
            )
        }));
        rows.extend((1..=steps).map(|i| {
            let p = n1 * h0 + t1 * (-c + HW_EASE * i as f32 / steps as f32);
            (p, n1, bank_at(p, bank))
        }));
        let ds: Vec<f32> = (0..=8).map(|j| HW_WIDTH * j as f32 / 8.0).collect();
        self.banked_grid(&rows, &ds, shelf);
    }

    /// A banked stretch's surface: rows `along` (a point on the inner edge, outward, the slant
    /// there), across at `ds` m out to the road's outer edge (asphalt), then level out to
    /// `shelf` m (gravel).
    fn banked_grid(&mut self, along: &[(Vec3, Vec3, f32)], ds: &[f32], shelf: f32) {
        let mut ds = ds.to_vec();
        ds.dedup();
        let road = ds.len() as u32 - 1;
        ds.push(shelf);
        let w = ds.len() as u32;
        let v: Vec<[f32; 3]> = along
            .iter()
            .flat_map(|(p, o, th)| {
                // (lifted up the north straight's bridge where it ramps up through the slant,
                // D-140)
                let up = bridge_lift(*p);
                ds.iter().map(move |&d| {
                    (*p + *o * d + Vec3::Y * (d.min(HW_WIDTH) * th.tan() + up)).into()
                })
            })
            .collect();
        let strips = |from: u32, to: u32| {
            let mut t = Vec::new();
            for i in 0..along.len() as u32 - 1 {
                for j in from..to {
                    let (p00, p10) = (i * w + j, (i + 1) * w + j);
                    t.push([p00, p10, p10 + 1]);
                    t.push([p00, p10 + 1, p00 + 1]);
                }
            }
            t
        };
        // solid down to below the ground under the surface (which is what is driven on): a
        // hull across the road and one across the shelf for every row, its top `SOLID_UNDER`
        // m under the surface (a hull's flat top over a stretch where the slant changes
        // stands above the surface's bend in places: under it, the wheels never meet it),
        // so anything that goes through the surface is put back on top, never under
        let at = |i: usize, d: f32| {
            let (p, o, th) = along[i];
            p + o * d + Vec3::Y * (d.min(HW_WIDTH) * th.tan() + bridge_lift(p) - SOLID_UNDER)
        };
        // (down to 8 m below: a body that finds itself inside, even at the ground, is nearer
        // the top than the bottom, so it is put out on top)
        let below = Vec3::Y * -8.0;
        for i in 0..along.len() - 1 {
            for (d0, d1) in [(0.0, HW_WIDTH), (HW_WIDTH, shelf)] {
                let tops = [at(i, d0), at(i, d1), at(i + 1, d0), at(i + 1, d1)];
                let mut pts: Vec<[f32; 3]> = tops.iter().map(|t| (*t).into()).collect();
                pts.extend(
                    tops.iter()
                        .map(|t| -> [f32; 3] { (t.with_y(0.0) + below).into() }),
                );
                self.c.solids.push(pts);
            }
        }
        self.c.parts.push(Part::Surface {
            v: v.clone(),
            t: strips(0, road),
            lift: 0.025,
            s: "asphalt".into(),
        });
        self.c.parts.push(Part::Surface {
            v,
            t: strips(road, road + 1),
            lift: 0.025,
            s: "dirt".into(),
        });
    }
    /// A solid line `d` m out from the highway's inner edge, `w` wide; with `breaks`, left
    /// out where a street comes in. A straight's pieces are joined into one.
    #[allow(clippy::too_many_arguments)]
    fn ring_line(
        &mut self,
        h0: f32,
        d: f32,
        w: f32,
        s: &str,
        breaks: Option<(f32, &[(usize, f32)], f32)>,
    ) {
        let mouth = |m: Vec3| {
            breaks.is_some_and(|(half, mouths, st)| {
                mouths.iter().any(|&(k, sv)| {
                    m.dot(side(k).0) > half && (m.dot(axis(k)) - sv).abs() < st / 2.0
                })
            })
        };
        let bank = self.c.bank;
        let mut run: Option<(Vec3, Vec3, Vec3)> = None;
        for (a, b, n) in ring(h0, d, 3.0, 3.0) {
            if mouth((a + b) / 2.0) {
                if let Some((p, q, _)) = run.take() {
                    self.line(p, q, w, s);
                }
                continue;
            }
            run = match run {
                Some((p, q, rn)) if q.distance(a) < 1e-3 && rn == n && even(p, b, bank) => {
                    Some((p, b, n))
                }
                Some((p, q, _)) => {
                    self.line(p, q, w, s);
                    Some((a, b, n))
                }
                None => Some((a, b, n)),
            };
        }
        if let Some((p, q, _)) = run {
            self.line(p, q, w, s);
        }
    }
    /// The ring highway, its barrier, the sound wall and the fence above it (see `HW_WIDTH`),
    /// round a town `half` m from its middle to the outer edge of its outer streets, which
    /// (`streets`, `st` m wide) run on out to it as flat junctions. Built last, after the town,
    /// so the town is as it was.
    /// The jump ramps (`RAMP`), after the highway (so the town's own parts stay as they were): on
    /// the open band west of the town behind the dealership since D-140's addition (they stood
    /// mid-block in the middle of the main streets, D-26, then on the junk yard's plot; the owner,
    /// 2026-11-10: "might need to move the ramps to a new area to make way for the self driving
    /// cars", then "make them point into an area with lots of room to go and recover"), rising
    /// west, each with a straight run-up from the showroom's back wall and the band's bare ground
    /// to the highway beyond it to land on (`north::RAMPS`). Each a wedge, solid as drawn: hazard
    /// stripes up its slope, concrete sides and back.
    fn ramps(&mut self) {
        for [x, z] in north::RAMPS {
            self.ramp(Vec3::new(x, 0.0, z), north::RAMP_WAY);
        }
    }

    /// A ramp centred at `at`, rising along `way`.
    fn ramp(&mut self, at: Vec3, way: Vec3) {
        let [len, _, lip] = RAMP;
        let wide = RAMP_WIDE;
        let side = Vec3::new(-way.z, 0.0, way.x) * (wide / 2.0);
        let (foot, top) = (at - way * (len / 2.0), at + way * (len / 2.0));
        let up = Vec3::Y * lip;
        let (fl, fr) = (foot - side, foot + side);
        let (tl, tr) = (top - side + up, top + side + up);
        let (bl, br) = (top - side, top + side);
        let below = Vec3::Y * -0.3;
        self.c.solids.push(
            [
                fl,
                fr,
                tl,
                tr,
                bl + below,
                br + below,
                fl + below,
                fr + below,
            ]
            .iter()
            .map(|p| (*p).into())
            .collect(),
        );
        self.c.ramps.push((at, way));
        let mid = (fl + fr + tl + tr + bl + br) / 6.0;
        // a triangle facing out of the wedge, whichever way its points come
        let out = |a: Vec3, b: Vec3, c: Vec3| {
            if (b - a).cross(c - a).dot(a - mid) < 0.0 {
                [a, c, b]
            } else {
                [a, b, c]
            }
        };
        let mut surface = |tris: Vec<[Vec3; 3]>, s: &str| {
            let v: Vec<[f32; 3]> = tris.iter().flatten().map(|p| (*p).into()).collect();
            let t: Vec<[u32; 3]> = (0..tris.len() as u32)
                .map(|i| [3 * i, 3 * i + 1, 3 * i + 2])
                .collect();
            self.c.parts.push(Part::Surface {
                v,
                t,
                lift: 0.0,
                s: s.into(),
            });
        };
        // up the slope: stripes across, hazard and black in turn
        let n = 8;
        let (mut hazard, mut black) = (Vec::new(), Vec::new());
        for k in 0..n {
            let (a, b) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
            let l0 = fl.lerp(tl, a) + Vec3::Y * 0.01;
            let r0 = fr.lerp(tr, a) + Vec3::Y * 0.01;
            let l1 = fl.lerp(tl, b) + Vec3::Y * 0.01;
            let r1 = fr.lerp(tr, b) + Vec3::Y * 0.01;
            let pair = vec![out(l0, r0, r1), out(l0, r1, l1)];
            if k % 2 == 0 {
                hazard.extend(pair);
            } else {
                black.extend(pair);
            }
        }
        surface(hazard, "hazard");
        surface(black, "char");
        surface(
            vec![
                out(fl, tl, bl),
                out(fr, br, tr),
                out(bl, tl, tr),
                out(bl, tr, br),
            ],
            "concrete",
        );
    }

    fn highway(&mut self, half: f32, streets: &[f32], st: f32) {
        self.c.town_parts = self.c.parts.len();
        self.c.town_lights = self.c.lights.len();
        let h0 = half + HW_VERGE;
        let c = HW_CORNER;
        let r_in = h0 - c;
        let mouths = self.mouths(streets);
        // the ground of the band between the town and the highway, where the town's own stops
        // (it is laid 50 m past its edge), out to the road's inner edge
        let town = half + 50.0;
        self.flat(town, -h0, h0, h0, 0.0, "dirt", 3.0);
        self.flat(-h0, -h0, -town, h0, 0.0, "dirt", 3.0);
        self.flat(-town, town, town, h0, 0.0, "dirt", 3.0);
        self.flat(-town, -h0, town, -town, 0.0, "dirt", 3.0);
        // the verge, dirt, over the town's ground beside each side of it (and at its corners),
        // but for where the streets cross it; on the sides the outskirts take (`grow.rs`),
        // they lay their own
        for k in 0..4 {
            if self.outskirts_side(k) {
                continue;
            }
            let (n, t) = (side(k).0, axis(k));
            let mut cuts: Vec<f32> = vec![-half];
            for &(_, sv) in mouths.iter().filter(|m| m.0 == k) {
                cuts.push(sv - st / 2.0);
                cuts.push(sv + st / 2.0);
            }
            cuts.push(half);
            for pair in cuts.chunks(2) {
                let (p, q) = (n * half + t * pair[0], n * town + t * pair[1]);
                self.flat(
                    p.x.min(q.x),
                    p.z.min(q.z),
                    p.x.max(q.x),
                    p.z.max(q.z),
                    0.02,
                    "dirt",
                    3.0,
                );
            }
        }
        for (sx, sz) in [(1.0f32, 1.0f32), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
            // (the corner between the outskirts' sides is theirs)
            if self.outskirts_side(0) && self.outskirts_side(3) && (sx, sz) == (1.0, -1.0) {
                continue;
            }
            let (a, b) = (
                Vec3::new(sx * half, 0.0, sz * half),
                Vec3::new(sx * town, 0.0, sz * town),
            );
            self.flat(
                a.x.min(b.x),
                a.z.min(b.z),
                a.x.max(b.x),
                a.z.max(b.z),
                0.02,
                "dirt",
                3.0,
            );
        }
        // the streets run on out to it: their middle's dashes, and a line where they meet it
        for &(k, sv) in &mouths {
            let (n, t) = (side(k).0, axis(k));
            // (the north side's run on under the bridge to the pits' paving, D-140)
            let reach = if k == 1 {
                h0 + track::WALL_OUT - track::PITS_DEEP
            } else if sv.abs() <= c {
                h0
            } else {
                c + (r_in * r_in - (sv.abs() - c).powi(2)).max(0.0).sqrt()
            };
            let mut v = half;
            let mark = |g: &mut Gen, d0: f32, d1: f32, w: f32, s: &str| {
                let (p, q) = (n * d0 + t * (sv - w), n * d1 + t * (sv + w));
                g.flat(
                    p.x.min(q.x),
                    p.z.min(q.z),
                    p.x.max(q.x),
                    p.z.max(q.z),
                    0.03,
                    s,
                    9.0,
                );
            };
            // (paved on past the town's own ground)
            let (p, q) = (
                n * town + t * (sv - st / 2.0),
                n * reach + t * (sv + st / 2.0),
            );
            self.flat(
                p.x.min(q.x),
                p.z.min(q.z),
                p.x.max(q.x),
                p.z.max(q.z),
                0.02,
                "asphalt",
                3.0,
            );
            // (from past the town's last crosswalk, which the first dash ran over, D-94)
            v += 2.7;
            while v + 3.0 < reach - 2.0 {
                mark(self, v, v + 3.0, 0.08, "paint");
                v += 6.0;
            }
            if k != 1 {
                mark(self, reach - 1.2, reach - 0.7, st / 2.0 - 1.0, "stripe");
            }
        }
        // gravel behind the barrier, along each straight out to where the banked corners' shelf
        // ends past the wall, but for the race track's gate roads (D-129: the ground beyond is
        // the track's, `track.rs`; round the corners the shelf covers it)
        let foot = HW_BARRIER.0;
        let wall_d = HW_WIDTH + foot + HW_WALL_GAP + 0.2;
        let (near, far) = (h0 + HW_WIDTH + foot, h0 + wall_d + 0.6);
        for k in 0..4 {
            // (the north straight a bridge, D-140: its deck carries its own)
            if k == 1 {
                continue;
            }
            let (n, t) = side(k);
            let mut cuts = vec![-c];
            for (_, s) in track::gates().into_iter().filter(|g| g.0 == k) {
                cuts.push(s - track::GATE_MOUTH / 2.0);
                cuts.push(s + track::GATE_MOUTH / 2.0);
            }
            cuts.push(c);
            for pair in cuts.chunks(2) {
                let (p, q) = (n * near + t * pair[0], n * far + t * pair[1]);
                self.flat(
                    p.x.min(q.x),
                    p.z.min(q.z),
                    p.x.max(q.x),
                    p.z.max(q.z),
                    0.01,
                    "dirt",
                    3.0,
                );
            }
        }
        // the road along each straight, on the ground (round the corners and where the slant
        // comes in, the banked surface covers it; the town's ground stops short of it)
        for k in 0..4 {
            // (but the north straight's, a bridge, D-140)
            if k == 1 {
                continue;
            }
            let (n, t) = side(k);
            let (p, q) = (n * h0 + t * -c, n * (h0 + HW_WIDTH + foot) + t * c);
            self.flat(
                p.x.min(q.x),
                p.z.min(q.z),
                p.x.max(q.x),
                p.z.max(q.z),
                0.004,
                "asphalt",
                3.0,
            );
        }
        // the banked corners
        if self.c.bank > 0.0 {
            for k in 0..4 {
                self.banked_corner(k, h0, wall_d + 0.6);
            }
        }
        // the north straight's bridge (D-140)
        self.bridge(h0, wall_d + 0.6);
        // the lines: the edges (the inner one broken where streets come in), the median's
        // double yellow, and dashes between the lanes
        // (no street comes in on the north straight, a bridge, D-140: they run on under it)
        let joins: Vec<(usize, f32)> = mouths.iter().copied().filter(|m| m.0 != 1).collect();
        self.ring_line(h0, 2.0, 0.15, "stripe", Some((half, &joins, st)));
        self.ring_line(h0, HW_WIDTH - 2.5, 0.15, "stripe", None);
        self.ring_line(h0, 9.15, 0.12, "paint", None);
        self.ring_line(h0, 9.85, 0.12, "paint", None);
        for d in [5.5, 13.5] {
            for (i, (a, b, _)) in ring(h0, d, 3.0, 3.0).into_iter().enumerate() {
                if i % 4 == 0 {
                    self.line(a, b, 0.13, "stripe");
                }
            }
        }
        // the barrier on the outer edge, standing on it (raised round the corners): a plain
        // wall, its road side straight up
        // (where a gate of the race track goes through (D-129), the barrier, the wall, its cap
        // and its posts are cut: the parts as they stood are kept in `uncut`, and the game makes
        // them in their place, so every body keeps its number, and the cut ones at the first step)
        let raised = |p: Vec3, c: &City| p + Vec3::Y * c.road_y(p);
        for (i, (a, b)) in ring_pieces(&self.c, HW_WIDTH + foot / 2.0, 3.5)
            .into_iter()
            .enumerate()
        {
            let (a, b) = (raised(a, &self.c), raised(b, &self.c));
            // (every other piece a centimetre proud on its sides and its top)
            let skin = if i % 2 == 1 {
                [0.01, 0.01, 0.0]
            } else {
                [0.0; 3]
            };
            let at = self.c.parts.len();
            self.along3(a, b, foot, -0.2, HW_BARRIER.1, 0.04, "concrete", skin);
            if let Some(rest) = track::gate_cut(a, b, track::GATE_MOUTH / 2.0) {
                let was = self.c.parts.split_off(at);
                for (p, q) in &rest {
                    self.along3(*p, *q, foot, -0.2, HW_BARRIER.1, 0.04, "concrete", skin);
                }
                let now = self.c.parts.len() - at;
                self.c.uncut.push(Uncut { at, was, now });
            }
        }
        // the sound wall beyond it, capped, on posts; and the fence that stood above it until
        // the race track's closing wall took the world's edge out past the track (D-129)
        for (i, (a, b)) in ring_pieces(&self.c, wall_d, 4.0).into_iter().enumerate() {
            let (a, b) = (raised(a, &self.c), raised(b, &self.c));
            // (every other wall a centimetre proud on its sides, and the cap on each of the
            // others proud all round: so the wall's ends and the cap's never share a place)
            let (wall, cap) = if i % 2 == 1 {
                ([0.01, 0.0, 0.0], [0.0; 3])
            } else {
                ([0.0; 3], [0.01; 3])
            };
            let at = self.c.parts.len();
            let pieces = track::gate_cut(a, b, track::GATE_WIDE / 2.0);
            // (a cut piece's cap a centimetre past its wall at both ends, so the two ends never
            // share a place where the gate leaves them open)
            let whole = std::iter::once((a, b, 0.06));
            let cut = pieces
                .clone()
                .unwrap_or_default()
                .into_iter()
                .map(|(p, q)| (p, q, 0.07));
            for (p, q, over) in whole.chain(cut) {
                self.along3(p, q, 0.4, 0.0, HW_WALL_HEIGHT, 0.06, "concrete", wall);
                self.along3(
                    p,
                    q,
                    0.6,
                    HW_WALL_HEIGHT,
                    HW_WALL_HEIGHT + 0.15,
                    over,
                    "concrete",
                    cap,
                );
            }
            if pieces.is_some() {
                let mut now = self.c.parts.split_off(at);
                let was = now.drain(..2).collect();
                let n = now.len();
                self.c.parts.extend(now);
                self.c.uncut.push(Uncut { at, was, now: n });
            }
            let (_, q, up) = upright(a, b);
            let mid = (a + b) / 2.0 + up * ((HW_WALL_HEIGHT + HW_FENCE) / 2.0);
            self.c.old_fences.push((
                mid.into(),
                [
                    (b - a).length() / 2.0 + 0.06,
                    (HW_FENCE - HW_WALL_HEIGHT) / 2.0,
                    0.2,
                ],
                [q.x, q.y, q.z, q.w],
            ));
        }
        for (a, _, _) in ring(h0, wall_d - 0.25, 12.0, 12.0) {
            let y = self.c.road_y(a);
            let at = self.c.parts.len();
            self.bx(
                a.x - 0.25,
                y,
                a.z - 0.25,
                a.x + 0.25,
                y + HW_WALL_HEIGHT + 0.3,
                a.z + 0.25,
                "metal",
                3.0,
            );
            if track::in_gate(a, track::GATE_WIDE / 2.0 + 0.25) {
                let was = self.c.parts.split_off(at);
                self.c.uncut.push(Uncut { at, was, now: 0 });
            }
        }
        // sodium lamps behind the barrier, their arms out over the road; posts a car knocks
        // down, as the town's (D-29)
        for (a, _, n) in ring(h0, HW_WIDTH + foot + 1.0, 44.0, 44.0) {
            // (where a race track's gate is, at a side's middle, D-136: no lamp in its mouth, a
            // brighter gate lamp either side of it instead)
            if track::in_gate(a, 1.0) {
                self.gate_lamps(a, n);
                continue;
            }
            let y = self.c.road_y(a);
            let start = self.mark();
            let head = a - n * 2.8;
            // (its arm out over the road: the file's yaw, degrees about the vertical)
            let yaw = (-n.x).atan2(-n.z).to_degrees();
            self.place(
                "highway-lamp",
                Vec3::new(a.x, y, a.z),
                Quat::IDENTITY,
                &[("reach", 2.8), ("yaw", yaw), ("reach2", HW_LAMP_REACH2)],
                None,
                Some((STEADY, "#ffd9a0")),
            );
            self.light(
                head.x,
                y + 9.45,
                head.z,
                "#ff9a3c",
                2.3,
                26.0,
                STEADY,
                Lo {
                    dir: Some([0.0, -1.0, 0.0]),
                    co: 0.22,
                    ci: 0.72,
                    halo: Some(5.0),
                    ..Lo::default()
                },
            );
            // (and its second lamp out over the sound wall toward the race track, D-136's addition;
            // the owner: "i think the race track needs more lighting from the inside, maybe the same
            // lamps on the high way point toward track as well"), aimed out and down
            // (cool white as the gate lamps, the owner after: "track lamps should be cool white")
            let head2 = a + n * HW_LAMP_REACH2;
            self.light(
                head2.x,
                y + 9.45,
                head2.z,
                "#eef4ff",
                2.3,
                26.0,
                STEADY,
                Lo {
                    dir: Some((n * 0.5 - Vec3::Y).normalize().into()),
                    co: 0.22,
                    ci: 0.72,
                    halo: Some(5.0),
                    ..Lo::default()
                },
            );
            let made = self.marked(start);
            // (its help point on the sound wall's track side under that head, a small box, its
            // button glowing red, D-136's addition; a static part, never a post's; none where the
            // north straight's bridge stands open over the pits, D-140)
            if !(bridge_lift(a) > 0.0 && a.x.abs() < BRIDGE_OPEN) {
                self.help_point(a + n * (track::WALL_OUT - (HW_WIDTH + foot + 1.0)), n);
            }
            self.c.posts.push(PostMark {
                file: "highway-lamp",
                base: Vec3::new(a.x, y, a.z),
                head: Vec3::new(head.x, y + 9.56, head.z),
                lit: Some(STEADY),
                head2: Some(Vec3::new(head2.x, y + 9.56, head2.z)),
                made,
            });
        }
    }
    /// A help point on the sound wall's face `at` (on the ground), facing `n` (D-136's addition):
    /// a box `HELP_BOX` (width, height, depth) with its bottom `HELP_UP` m up, a red button on its
    /// face glowing faintly; E on it sends you to the pits (`play::race`).
    fn help_point(&mut self, at: Vec3, n: Vec3) {
        let [w, h, d] = HELP_BOX;
        // (on the grass inside the track's inner edge, level all round, D-129: a little over 0)
        let y = 0.03;
        let q = Quat::from_rotation_y(n.x.atan2(n.z));
        let c = at + n * (d / 2.0) + Vec3::Y * (y + HELP_UP + h / 2.0);
        self.rbox(c, [w / 2.0, h / 2.0, d / 2.0], q, "metal");
        let side = q * Vec3::X;
        let button = c + n * (d / 2.0 + 0.012) + Vec3::Y * 0.05;
        self.e_quad(
            STEADY,
            button.into(),
            (side * 0.05).into(),
            [0.0, 0.05, 0.0],
            "#ff3a30",
        );
        self.c.help.push((button, n));
    }

    /// The two gate lamps at a race track's gate (D-136; the owner: "a new brighter lamp on each
    /// side of the gate, marking the entrance and keeping things symmetrical"): on the lamps' line
    /// behind the barrier, `GATE_LAMP_OUT` m either side of the gate's middle `a`, their arms in
    /// toward the opening, cool white and brighter than the sodium lamps along the road.
    fn gate_lamps(&mut self, a: Vec3, n: Vec3) {
        let along = Vec3::new(-n.z, 0.0, n.x);
        for side in [-1.0f32, 1.0] {
            let p = a + along * (side * GATE_LAMP_OUT);
            let y = self.c.road_y(p);
            let inward = -along * side;
            let head = p + inward * GATE_LAMP_REACH;
            let start = self.mark();
            let yaw = inward.x.atan2(inward.z).to_degrees();
            self.place(
                "gate-lamp",
                Vec3::new(p.x, y, p.z),
                Quat::IDENTITY,
                &[("reach", GATE_LAMP_REACH), ("yaw", yaw)],
                None,
                Some((STEADY, "#eef4ff")),
            );
            self.light(
                head.x,
                y + 11.4,
                head.z,
                "#eef4ff",
                GATE_LAMP_LIGHT.0,
                GATE_LAMP_LIGHT.1,
                STEADY,
                Lo {
                    dir: Some([0.0, -1.0, 0.0]),
                    co: 0.25,
                    ci: 0.75,
                    halo: Some(6.5),
                    ..Lo::default()
                },
            );
            let made = self.marked(start);
            self.c.posts.push(PostMark {
                file: "gate-lamp",
                base: Vec3::new(p.x, y, p.z),
                head: Vec3::new(head.x, y + 11.5, head.z),
                lit: Some(STEADY),
                head2: None,
                made,
            });
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn cyl(&mut self, x: f32, y: f32, z: f32, r: f32, h: f32, sides: u32, s: &str, cap: bool) {
        self.c.parts.push(Part::Cyl {
            x,
            y,
            z,
            r,
            h,
            sides,
            s: s.into(),
            cap,
            bottom: false,
        });
    }
    #[allow(clippy::too_many_arguments)]
    fn cone(&mut self, x: f32, y: f32, z: f32, r: f32, h: f32, sides: u32, s: &str) {
        self.c.parts.push(Part::Cone {
            x,
            y,
            z,
            r,
            h,
            sides,
            s: s.into(),
            base: false,
        });
    }

    // ------------------------------------------------------------ light
    fn halo(&mut self, x: f32, y: f32, z: f32, c: [f32; 3], size: f32, ch: u8) {
        let h = &mut self.c.halos[ch as usize];
        h.p.extend([x, y, z]);
        h.c.extend(c);
        h.s.push(size);
    }
    #[allow(clippy::too_many_arguments)]
    fn light(&mut self, x: f32, y: f32, z: f32, color: &str, i: f32, r: f32, ch: u8, o: Lo) {
        self.c.lights.push(Light {
            x,
            y,
            z,
            color: color.into(),
            i,
            r,
            ch,
            dir: o.dir,
            co: o.co,
            ci: o.ci,
        });
        let size = o.halo.unwrap_or(3.0);
        if size != 0.0 {
            self.halo(
                x + o.hoff[0],
                y + o.hoff[1],
                z + o.hoff[2],
                rgb(color),
                size,
                ch,
            );
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn e_tri(
        &mut self,
        ch: u8,
        a: [f32; 3],
        b: [f32; 3],
        c: [f32; 3],
        ca: [f32; 3],
        cb: [f32; 3],
        cc: [f32; 3],
        w: [f32; 3],
    ) {
        let e = &mut self.c.emis[ch as usize];
        e.p.extend(a);
        e.p.extend(b);
        e.p.extend(c);
        e.c.extend(ca);
        e.c.extend(cb);
        e.c.extend(cc);
        e.w.extend(w);
    }
    fn e_quad(&mut self, ch: u8, ctr: [f32; 3], u: [f32; 3], v: [f32; 3], color: &str) {
        let c = rgb(color);
        let p = |su: f32, sv: f32| {
            [
                ctr[0] + u[0] * su + v[0] * sv,
                ctr[1] + u[1] * su + v[1] * sv,
                ctr[2] + u[2] * su + v[2] * sv,
            ]
        };
        let (a, b, cc, d) = (p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0));
        self.e_tri(ch, a, b, cc, c, c, c, [0.0; 3]);
        self.e_tri(ch, a, cc, d, c, c, c, [0.0; 3]);
    }
    #[allow(clippy::too_many_arguments)]
    fn e_box(&mut self, ch: u8, x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32, color: &str) {
        let (cx, cy, cz) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0);
        let (hx, hy, hz) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0, (z1 - z0) / 2.0);
        self.c.glow_boxes.push([x0, y0, z0, x1, y1, z1]);
        self.c.glow_of.push((ch, rgb(color)));
        self.e_quad(ch, [cx + hx, cy, cz], [0.0, 0.0, hz], [0.0, hy, 0.0], color);
        self.e_quad(ch, [cx - hx, cy, cz], [0.0, 0.0, hz], [0.0, hy, 0.0], color);
        self.e_quad(ch, [cx, cy, cz + hz], [hx, 0.0, 0.0], [0.0, hy, 0.0], color);
        self.e_quad(ch, [cx, cy, cz - hz], [hx, 0.0, 0.0], [0.0, hy, 0.0], color);
        self.e_quad(ch, [cx, cy + hy, cz], [hx, 0.0, 0.0], [0.0, 0.0, hz], color);
        self.e_quad(ch, [cx, cy - hy, cz], [hx, 0.0, 0.0], [0.0, 0.0, hz], color);
    }
    fn e_flame(&mut self, ch: u8, x: f32, y: f32, z: f32, r: f32, h: f32) {
        let (base, tip, mid) = (rgb("#ff4410"), rgb("#ffd27a"), rgb("#ff8a20"));
        let a0 = (self.rnd() * std::f64::consts::PI) as f32;
        for (rs, hs, cb) in [(1.0, 1.0, base), (0.55, 0.7, mid)] {
            let pts: Vec<[f32; 3]> = (0..4)
                .map(|k| {
                    let a = a0 + k as f32 * std::f32::consts::FRAC_PI_2;
                    [x + a.cos() * r * rs, y, z + a.sin() * r * rs]
                })
                .collect();
            let apex = [x, y + h * hs, z];
            for k in 0..4 {
                self.e_tri(
                    ch,
                    pts[k],
                    pts[(k + 1) % 4],
                    apex,
                    cb,
                    cb,
                    tip,
                    [0.25, 0.25, 1.0],
                );
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn e_ring(&mut self, ch: u8, x: f32, y: f32, z: f32, r0: f32, r1: f32, seg: u32, color: &str) {
        let c = rgb(color);
        for k in 0..seg {
            let a0 = k as f32 / seg as f32 * std::f32::consts::TAU;
            let a1 = (k + 1) as f32 / seg as f32 * std::f32::consts::TAU;
            let p = |r: f32, a: f32| [x + a.cos() * r, y, z + a.sin() * r];
            self.e_tri(ch, p(r0, a0), p(r1, a0), p(r1, a1), c, c, c, [0.0; 3]);
            self.e_tri(ch, p(r0, a0), p(r1, a1), p(r0, a1), c, c, c, [0.0; 3]);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn fbox(&mut self, f: &Face, a0: f32, a1: f32, o0: f32, o1: f32, y0: f32, y1: f32, s: &str) {
        let (p, q) = (at(f, a0, o0), at(f, a1, o1));
        self.bx(
            p[0].min(q[0]),
            y0,
            p[1].min(q[1]),
            p[0].max(q[0]),
            y1,
            p[1].max(q[1]),
            s,
            3.0,
        );
    }
    #[allow(clippy::too_many_arguments)]
    fn fe_quad(
        &mut self,
        ch: u8,
        f: &Face,
        a: f32,
        y: f32,
        off: f32,
        wa: f32,
        hy: f32,
        color: &str,
    ) {
        let p = at(f, a, off);
        self.e_quad(
            ch,
            [p[0], y, p[1]],
            [f.ux * wa, 0.0, f.uz * wa],
            [0.0, hy, 0.0],
            color,
        );
    }

    // ------------------------------------------------------------ props
    /// Where the city's pieces stand now, to mark what a prop adds (D-29).
    fn mark(&self) -> Made {
        Made {
            parts: (self.c.parts.len(), 0),
            emis: self.c.emis.iter().map(|e| (e.w.len() / 3, 0)).collect(),
            halos: self.c.halos.iter().map(|h| (h.s.len(), 0)).collect(),
            lights: (self.c.lights.len(), 0),
            glows: (self.c.glow_boxes.len(), 0),
            signs: (self.c.signs.len(), 0),
        }
    }
    fn marked(&self, mut m: Made) -> Made {
        m.parts.1 = self.c.parts.len();
        for (e, r) in self.c.emis.iter().zip(m.emis.iter_mut()) {
            r.1 = e.w.len() / 3;
        }
        for (h, r) in self.c.halos.iter().zip(m.halos.iter_mut()) {
            r.1 = h.s.len();
        }
        m.lights.1 = self.c.lights.len();
        m.glows.1 = self.c.glow_boxes.len();
        m.signs.1 = self.c.signs.len();
        m
    }
    /// Everything added since `start` moved by `by` (D-140: the hospital, made as it was drawn
    /// downtown, set down in the north district): its parts, lights, glowing triangles and boxes,
    /// halos and signs.
    fn shift(&mut self, start: &Made, by: Vec3) {
        let m = self.marked(start.clone());
        let mv = |p: &mut [f32; 3]| {
            p[0] += by.x;
            p[1] += by.y;
            p[2] += by.z;
        };
        for part in &mut self.c.parts[m.parts.0..m.parts.1] {
            match part {
                Part::Box { b, .. } => {
                    for k in 0..6 {
                        b[k] += by[k % 3];
                    }
                }
                Part::Rbox { c, .. } => mv(c),
                Part::Quad { p0, .. } => mv(p0),
                Part::Cyl { x, y, z, .. } | Part::Cone { x, y, z, .. } => {
                    *x += by.x;
                    *y += by.y;
                    *z += by.z;
                }
                Part::Surface { v, .. } => v.iter_mut().for_each(mv),
                Part::Corner { x, z, .. } => {
                    *x += by.x;
                    *z += by.z;
                }
                Part::Gone => {}
            }
        }
        for (ch, &(a, b)) in m.emis.iter().enumerate() {
            for p in self.c.emis[ch].p[a * 9..b * 9].chunks_mut(3) {
                for k in 0..3 {
                    p[k] += by[k];
                }
            }
        }
        for (ch, &(a, b)) in m.halos.iter().enumerate() {
            for p in self.c.halos[ch].p[a * 3..b * 3].chunks_mut(3) {
                for k in 0..3 {
                    p[k] += by[k];
                }
            }
        }
        for l in &mut self.c.lights[m.lights.0..m.lights.1] {
            l.x += by.x;
            l.y += by.y;
            l.z += by.z;
        }
        for g in &mut self.c.glow_boxes[m.glows.0..m.glows.1] {
            for k in 0..6 {
                g[k] += by[k % 3];
            }
        }
        for s in &mut self.c.signs[m.signs.0..m.signs.1] {
            s.x += by.x;
            s.y += by.y;
            s.z += by.z;
        }
    }
    /// Whether `p` is inside one of the town's boxes 3 m tall or more (a building, a wall), of
    /// its first `n` parts.
    fn in_a_building(&self, p: Vec3, n: usize) -> bool {
        self.c.parts[..n].iter().any(|q| match q {
            Part::Box { b, .. } => {
                b[4] - b[1] >= 3.0
                    && p.x > b[0]
                    && p.x < b[3]
                    && p.y > b[1]
                    && p.y < b[4]
                    && p.z > b[2]
                    && p.z < b[5]
            }
            _ => false,
        })
    }
    /// What was added since `start` is a thing that moves and breaks (D-102), held at
    /// `anchor` (or free). It changes nothing generated.
    fn thing(&mut self, start: Made, kind: Thing, anchor: Option<Vec3>) {
        let made = self.marked(start);
        self.c.things.push(ThingMark {
            kind,
            made,
            anchor,
            last: self.last,
            owner: self.owner,
        });
    }
    /// Places a thing from its file (D-127, `things/<name>.toml`): its parts drawn with their
    /// middles at `origin` turned `rot`, `dims` set over the file's own, every part painted
    /// `paint` if given. The part the file's lamp names is drawn as its glow when `lit` (the
    /// channel and colour), an upright box its own size about its middle, and not as a part.
    /// A part turned a right angle or none is an aligned box, as the generator drew it by
    /// hand; a cylinder stands upright; anything else is a turned box. A file with a problem
    /// stops the town: nothing is drawn from a guess.
    fn place(
        &mut self,
        name: &str,
        origin: Vec3,
        rot: Quat,
        dims: &[(&str, f32)],
        paint: Option<&str>,
        lit: Option<(u8, &str)>,
    ) {
        self.place_with(name, origin, rot, dims, paint, &[], lit);
    }
    /// `place`, and a part whose file's colour slot is the first of a pair in `swap` painted the
    /// second (a flag's colour, D-128).
    #[allow(clippy::too_many_arguments)]
    fn place_with(
        &mut self,
        name: &str,
        origin: Vec3,
        rot: Quat,
        dims: &[(&str, f32)],
        paint: Option<&str>,
        swap: &[(&str, &str)],
        lit: Option<(u8, &str)>,
    ) {
        let file = thing::library()
            .get(name)
            .unwrap_or_else(|e| panic!("the town cannot place a {name}:\n{e}"));
        let built = file
            .build(dims)
            .unwrap_or_else(|e| panic!("the town cannot place a {name}: {e}"));
        let lamp = lit.and_then(|_| file.lamp().flatten());
        for b in &built {
            let c = origin + rot * b.centre;
            let q = rot * b.rot;
            let slot = paint.unwrap_or_else(|| {
                swap.iter()
                    .find(|(from, _)| *from == b.colour)
                    .map_or(b.colour.as_str(), |(_, to)| *to)
            });
            if let (Some(lamp), Some((ch, colour))) = (lamp, lit) {
                if b.id == lamp {
                    let (lo, hi) = (
                        origin + (rot * b.centre - b.half),
                        origin + (rot * b.centre + b.half),
                    );
                    self.e_box(ch, lo.x, lo.y, lo.z, hi.x, hi.y, hi.z, colour);
                    continue;
                }
            }
            if b.cyl {
                let foot = origin + (rot * b.centre - Vec3::Y * b.half.y);
                self.cyl(
                    foot.x,
                    foot.y,
                    foot.z,
                    b.half.x,
                    2.0 * b.half.y,
                    b.sides,
                    slot,
                    true,
                );
                continue;
            }
            let m = glam::Mat3::from_quat(q);
            let aligned = [m.x_axis, m.y_axis, m.z_axis]
                .iter()
                .all(|a| a.abs().max_element() > 1.0 - 1e-5);
            if aligned {
                // (its corners as offsets from the origin, as the generator wrote them by hand:
                // a foot on the ground lands on the ground's own number)
                let h = m.x_axis.abs() * b.half.x
                    + m.y_axis.abs() * b.half.y
                    + m.z_axis.abs() * b.half.z;
                let (lo, hi) = (origin + (rot * b.centre - h), origin + (rot * b.centre + h));
                self.bx(lo.x, lo.y, lo.z, hi.x, hi.y, hi.z, slot, 3.0);
            } else {
                self.rbox(c, b.half.into(), q, slot);
            }
        }
    }
    fn rubble(&mut self, cx: f32, cz: f32, spread: f32, n: i32, big: f32) {
        for _ in 0..n {
            let hx = self.rf(0.3, 1.3) * big;
            let hy = self.rf(0.2, 0.7) * big;
            let hz = self.rf(0.3, 1.1) * big;
            let (ex, ey, ez) = (
                self.rf(-0.6, 0.6),
                self.rf(0.0, std::f32::consts::PI),
                self.rf(-0.6, 0.6),
            );
            let q = Quat::from_euler(EulerRot::XYZ, ex, ey, ez);
            let x = cx + self.rf(-spread, spread);
            let y = 0.1 + hy * 0.7 + self.rf(0.0, 0.6) * big;
            let z = cz + self.rf(-spread, spread);
            let start = self.mark();
            self.place(
                "debris",
                Vec3::new(x, y, z),
                q,
                &[
                    ("width", 2.0 * hx),
                    ("height", 2.0 * hy),
                    ("depth", 2.0 * hz),
                ],
                None,
                None,
            );
            self.thing(start, Thing::Debris, None);
        }
    }
    fn barrel(&mut self, x: f32, z: f32, y: f32) {
        let start = self.mark();
        self.barrel_made(x, z, y);
        let made = self.marked(start);
        let ch = self.c.lights.last().map_or(FIRE_A, |l| l.ch);
        self.c.barrels.push(BarrelMark {
            at: Vec3::new(x, y, z),
            ch,
            made,
            owner: self.owner,
        });
    }
    fn barrel_made(&mut self, x: f32, z: f32, y: f32) {
        self.place(
            "barrel",
            Vec3::new(x, y, z),
            Quat::IDENTITY,
            &[],
            None,
            None,
        );
        let ch = if self.chance(0.5) { FIRE_A } else { FIRE_B };
        let h = self.rf(0.8, 1.2);
        self.e_flame(ch, x, y + 0.9, z, 0.32, h);
        self.light(
            x,
            y + 1.5,
            z,
            "#ff7424",
            2.0,
            15.0,
            ch,
            Lo {
                halo: Some(4.5),
                ..Lo::default()
            },
        );
    }
    /// A car on the street or a lot. Any but a burnt-out or police one is a drivable car (the
    /// game makes it a sedan); those stay where they are, a police car's lights baked in, a
    /// burnt-out one charred and cold (fire2).
    fn car(
        &mut self,
        x: f32,
        z: f32,
        yaw: f32,
        burnt: bool,
        lights: bool,
        cop: bool,
        y: f32,
        slot: Option<&str>,
    ) {
        let start = self.mark();
        let q = Quat::from_rotation_y(yaw);
        let w = |v: [f32; 3]| {
            let r = q * Vec3::from(v);
            [x + r.x, y + r.y, z + r.z]
        };
        let s: String = if burnt {
            "char".into()
        } else if let Some(s) = slot {
            s.into()
        } else {
            format!("car{}", self.ri(0, 4))
        };
        if !burnt && !cop {
            self.c.cars.push(CarProp {
                at: Vec3::new(x, y, z),
                yaw,
                slot: s,
                owner: self.owner,
            });
            return;
        }
        self.c.wrecks.push((Vec3::new(x, y, z), yaw));
        self.rbox(Vec3::from(w([0.0, 0.66, 0.0])), [2.2, 0.32, 0.9], q, &s);
        let cabin = if cop {
            "copwhite"
        } else if burnt {
            "char"
        } else {
            "glass"
        };
        self.rbox(
            Vec3::from(w([-0.25, 1.24, 0.0])),
            [1.15, 0.27, 0.82],
            q,
            cabin,
        );
        for (wx, wz) in [(1.4, 0.82), (1.4, -0.82), (-1.4, 0.82), (-1.4, -0.82)] {
            self.rbox(Vec3::from(w([wx, 0.32, wz])), [0.34, 0.32, 0.17], q, "tyre");
        }
        if burnt {
            // a charred wreck, burnt out long ago: no baked flames and no light any more (fire2; the
            // owner: "there was a static/fixed burning car in the old city, let's replace that with
            // a real crashed car on fire, or remove it entirely"). Its flames' draws are still
            // drawn, so everything the generator makes after it is made as it was.
            for _ in 0..3 {
                let _ = (self.rf(-1.6, 1.6), self.rf(-0.5, 0.5));
                let _ = (self.rf(0.4, 0.7), self.rf(1.2, 2.2));
                // (the flame's own turn)
                let _ = self.rnd();
            }
            return;
        }
        for tz in [0.62, -0.62] {
            let p = w([-2.21, 0.76, tz]);
            let u = q * Vec3::new(0.0, 0.0, 0.14);
            self.e_quad(STEADY, p, u.into(), [0.0, 0.08, 0.0], "#7a1210");
        }
        if lights {
            for hz in [0.6, -0.6] {
                let p = w([2.21, 0.74, hz]);
                let u = q * Vec3::new(0.0, 0.0, 0.16);
                self.e_quad(STEADY, p, u.into(), [0.0, 0.09, 0.0], "#fff3d0");
            }
            let p = w([2.6, 0.8, 0.0]);
            let d = (q * Vec3::new(1.0, -0.09, 0.0)).normalize();
            self.light(
                p[0],
                p[1],
                p[2],
                "#fff0c8",
                2.4,
                27.0,
                STEADY,
                Lo {
                    dir: Some(d.into()),
                    co: 0.9,
                    ci: 0.975,
                    halo: Some(2.4),
                    ..Lo::default()
                },
            );
        }
        if cop {
            let (pr, pb) = (w([-0.25, 1.6, 0.36]), w([-0.25, 1.6, -0.36]));
            self.e_box(
                SIREN_R,
                pr[0] - 0.2,
                1.52,
                pr[2] - 0.15,
                pr[0] + 0.2,
                1.68,
                pr[2] + 0.15,
                "#ff2424",
            );
            self.e_box(
                SIREN_B,
                pb[0] - 0.2,
                1.52,
                pb[2] - 0.15,
                pb[0] + 0.2,
                1.68,
                pb[2] + 0.15,
                "#2a5aff",
            );
            self.light(
                pr[0],
                2.0,
                pr[2],
                "#ff2a2a",
                2.0,
                17.0,
                SIREN_R,
                Lo {
                    halo: Some(3.5),
                    ..Lo::default()
                },
            );
            self.light(
                pb[0],
                2.0,
                pb[2],
                "#3060ff",
                2.2,
                17.0,
                SIREN_B,
                Lo {
                    halo: Some(3.5),
                    ..Lo::default()
                },
            );
            let made = self.marked(start);
            self.c.cops.push(CopMark {
                at: Vec3::new(x, y, z),
                yaw,
                made,
            });
        }
    }
    fn tree(&mut self, x: f32, z: f32) {
        let h = self.rf(3.0, 5.5);
        let start = self.mark();
        // (the branches' numbers drawn as they were: each one's length, the way it points, its
        // tilt, then how far up the trunk it grows)
        let mut dims: Vec<(&str, f32)> = vec![("height", h)];
        const NAMES: [[&str; 4]; 3] = [
            ["len1", "yaw1", "tilt1", "rise1"],
            ["len2", "yaw2", "tilt2", "rise2"],
            ["len3", "yaw3", "tilt3", "rise3"],
        ];
        for names in NAMES {
            let (len, a, tilt) = (
                self.rf(1.0, 2.0),
                self.rf(0.0, std::f32::consts::TAU),
                self.rf(0.5, 1.0),
            );
            let rise = h * self.rf(0.55, 0.95);
            dims.push((names[0], len));
            dims.push((names[1], a.to_degrees()));
            dims.push((names[2], tilt.to_degrees()));
            dims.push((names[3], rise));
        }
        self.place(
            "tree",
            Vec3::new(x, 0.15, z),
            Quat::IDENTITY,
            &dims,
            None,
            None,
        );
        self.thing(start, Thing::Tree, Some(Vec3::new(x, 0.15, z)));
    }
    fn mech(&mut self, x: f32, z: f32, yaw: f32) {
        let q = Quat::from_rotation_y(yaw);
        let w = |v: [f32; 3]| {
            let r = q * Vec3::from(v);
            Vec3::new(x + r.x, 0.15 + r.y, z + r.z)
        };
        for side in [1.15, -1.15] {
            self.rbox(w([0.35, 0.25, side]), [0.95, 0.25, 0.5], q, "mech");
            self.rbox(w([0.0, 1.3, side]), [0.36, 0.8, 0.36], q, "mech");
            // (a centimetre forward: at 0.12 its faces lay on the shin's and the hips', D-94)
            self.rbox(w([0.13, 2.75, side]), [0.48, 0.7, 0.46], q, "mech");
            self.rbox(w([0.7, 4.35, side * 1.7]), [1.7, 0.24, 0.24], q, "metal");
            self.rbox(w([-0.25, 5.55, side * 1.05]), [0.6, 0.34, 0.4], q, "mech");
        }
        self.rbox(w([0.0, 3.55, 0.0]), [0.6, 0.35, 1.3], q, "mech");
        self.rbox(w([0.1, 4.6, 0.0]), [1.2, 0.9, 1.4], q, "mech");
        self.rbox(w([0.55, 5.7, 0.0]), [0.42, 0.24, 0.5], q, "mech");
        let cp = w([1.32, 4.75, 0.0]);
        let u = q * Vec3::new(0.0, 0.0, 0.75);
        self.e_quad(STEADY, cp.into(), u.into(), [0.0, 0.32, 0.0], "#2bd4e6");
        let l = w([2.0, 4.7, 0.0]);
        self.light(
            l.x,
            l.y,
            l.z,
            "#38f2ff",
            0.8,
            8.0,
            STEADY,
            Lo {
                halo: Some(2.0),
                ..Lo::default()
            },
        );
        let ep = w([0.98, 5.72, 0.0]);
        let ue = q * Vec3::new(0.0, 0.0, 0.22);
        self.e_quad(STEADY, ep.into(), ue.into(), [0.0, 0.07, 0.0], "#ff2020");
        let l = w([1.5, 5.7, 0.0]);
        self.light(
            l.x,
            l.y,
            l.z,
            "#ff2a2a",
            0.9,
            9.0,
            STEADY,
            Lo {
                halo: Some(1.6),
                ..Lo::default()
            },
        );
        self.c.foot.push([x - 2.2, z - 2.2, x + 2.2, z + 2.2]);
    }
    fn lit_windows(&mut self, f: &Face, base: f32, floors: i32, count: i32) {
        let mut k = 0;
        while k < count && self.windows < 46 {
            if f.len < 4.0 || floors < 2 {
                return;
            }
            let a = self.rf(1.5, f.len - 1.5);
            let fl = self.ri(0, floors - 1);
            let y = base + fl as f32 * 3.2 + 1.7;
            let r = self.rnd();
            let (color, ch, i) = if r < 0.6 {
                ("#ffbd6a", STEADY, 0.8)
            } else if r < 0.85 {
                ("#7fb4ff", BUZZ, 0.7)
            } else {
                ("#d6ffe6", STEADY, 0.7)
            };
            // (each a centimetre further out than the one before on this face: two can fall
            // on one place, and two colours there fought, D-94)
            self.fe_quad(ch, f, a, y, 0.05 + 0.01 * k as f32, 0.6, 0.7, color);
            let p = at(f, a, 0.7);
            self.light(
                p[0],
                y,
                p[1],
                color,
                i,
                9.0,
                ch,
                Lo {
                    halo: Some(1.8),
                    ..Lo::default()
                },
            );
            self.windows += 1;
            k += 1;
        }
    }
    fn sign(&mut self, f: &Face, a: f32, y: f32, color: &str, state: &str) {
        let p = at(f, a, 0.29);
        let ch = if state == "buzz" { BUZZ } else { STEADY };
        let text = self.pick(&WORDS).to_string();
        self.c.signs.push(Sign {
            x: p[0],
            y,
            z: p[1],
            nx: f.nx,
            nz: f.nz,
            w: 5.0,
            h: 1.25,
            text,
            color: color.into(),
            state: state.into(),
            ch,
            sub: String::new(),
            screen: None,
        });
        if state != "dead" {
            let l = at(f, a, 1.2);
            self.light(
                l[0],
                y,
                l[1],
                color,
                1.6,
                15.0,
                ch,
                Lo {
                    halo: Some(0.0),
                    ..Lo::default()
                },
            );
            // (its glow's middle a quarter metre out from the board: at its face, as the view
            // moved the glow popped in and out where the two depths fought, D-102)
            let g = at(f, a, 0.5);
            self.halo(g[0], y, g[1], rgb(color), 6.5, ch);
        }
    }

    // ------------------------------------------------------------ lots
    fn split(&mut self, r: [f32; 4], depth: u32) -> Vec<[f32; 4]> {
        let (w, d) = (r[2] - r[0], r[3] - r[1]);
        if (w < 26.0 && d < 26.0) || depth >= 3 || (depth >= 1 && self.chance(0.22)) {
            return vec![r];
        }
        if w >= d {
            let sx = r[0] + w * self.rf(0.36, 0.64);
            let mut a = self.split([r[0], r[1], sx, r[3]], depth + 1);
            a.extend(self.split([sx, r[1], r[2], r[3]], depth + 1));
            return a;
        }
        let sz = r[1] + d * self.rf(0.36, 0.64);
        let mut a = self.split([r[0], r[1], r[2], sz], depth + 1);
        a.extend(self.split([r[0], sz, r[2], r[3]], depth + 1));
        a
    }
    #[allow(clippy::too_many_arguments)]
    fn ruin_top(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, cut: f32, top: f32, s: &str) {
        let cols = 3;
        let w = (x1 - x0) / cols as f32;
        for k in 0..cols {
            if self.chance(0.3) {
                continue;
            }
            let h = cut + self.rf(1.5, ((top - cut) * 0.7).max(2.0));
            let (a0, a1) = (x0 + k as f32 * w, x0 + (k + 1) as f32 * w);
            if self.chance(0.5) {
                self.solid(a0, cut, z0, a1, h, z0 + 0.6, s, false);
                // (never under the cut: on a tall tower 92% of the front's height was, and
                // the wall stood inside out, D-94)
                let back = (h * 0.92).max(cut + 0.5 * (h - cut));
                self.solid(a0, cut, z1 - 0.6, a1, back, z1, s, false);
            } else {
                self.solid(a0, cut, z0, a1, h, z1, s, false);
            }
        }
    }
    fn roof_stuff(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, tall: bool) {
        let n = self.ri(1, 3);
        for _ in 0..n {
            let (cx, cz) = (self.rf(x0 + 2.0, x1 - 2.0), self.rf(z0 + 2.0, z1 - 2.0));
            let h = self.rf(0.8, 1.4);
            let start = self.mark();
            self.place(
                "roof-box",
                Vec3::new(cx, y, cz),
                Quat::IDENTITY,
                &[("height", h)],
                None,
                None,
            );
            self.thing(start, Thing::RoofBox, None);
        }
        if tall {
            let (cx, cz, h) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0, self.rf(5.0, 9.0));
            let start = self.mark();
            self.place(
                "mast",
                Vec3::new(cx, y, cz),
                Quat::IDENTITY,
                &[("height", h)],
                None,
                None,
            );
            self.e_box(
                BLINK,
                cx - 0.22,
                y + h,
                cz - 0.22,
                cx + 0.22,
                y + h + 0.36,
                cz + 0.22,
                "#ff2020",
            );
            self.light(
                cx,
                y + h + 0.6,
                cz,
                "#ff2020",
                0.9,
                12.0,
                BLINK,
                Lo {
                    halo: Some(3.2),
                    ..Lo::default()
                },
            );
            self.thing(start, Thing::Mast, Some(Vec3::new(cx, y, cz)));
        } else if self.chance(0.4) {
            let (cx, cz) = (self.rf(x0 + 3.0, x1 - 3.0), self.rf(z0 + 3.0, z1 - 3.0));
            for (lx, lz) in [(-1.2, -1.2), (1.2, -1.2), (-1.2, 1.2), (1.2, 1.2)] {
                self.bx(
                    cx + lx - 0.1,
                    y,
                    cz + lz - 0.1,
                    cx + lx + 0.1,
                    y + 2.4,
                    cz + lz + 0.1,
                    "metal",
                    3.0,
                );
            }
            self.cyl(cx, y + 2.4, cz, 1.9, 3.0, 8, "rust", false);
            self.cone(cx, y + 5.4, cz, 2.1, 1.2, 8, "rust");
        }
    }
    fn building(&mut self, lot: [f32; 4], fr: &[&'static str], lo: i32, hi: i32, tower: bool) {
        let ins = 1.0;
        let (x0, z0, x1, z1) = (lot[0] + ins, lot[1] + ins, lot[2] - ins, lot[3] - ins);
        if x1 - x0 < 6.0 || z1 - z0 < 6.0 {
            return;
        }
        let floors = self.ri(lo, hi);
        let hh = 0.15 + floors as f32 * 3.2;
        let fi = self.ri(0, 7);
        let (fs, ts) = (format!("facade{fi}"), format!("trim{fi}"));
        let ruined = self.chance(if tower { 0.3 } else { 0.22 });
        let cut = if ruined {
            let f = (floors as f32 * self.rf(0.3, 0.6)).floor().max(2.0);
            0.15 + f * 3.2
        } else {
            hh
        };
        let mut segs: Vec<[f32; 6]> = Vec::new();
        if tower {
            let h1 = 0.15 + (floors as f32 * self.rf(0.35, 0.5)).floor() * 3.2;
            let h2 = 0.15 + (floors as f32 * self.rf(0.65, 0.82)).floor() * 3.2;
            segs.push([x0, z0, x1, z1, 0.15, h1]);
            if x1 - x0 > 12.0 && z1 - z0 > 12.0 {
                segs.push([x0 + 2.0, z0 + 2.0, x1 - 2.0, z1 - 2.0, h1, h2]);
                segs.push([x0 + 4.0, z0 + 4.0, x1 - 4.0, z1 - 4.0, h2, hh]);
            } else {
                segs.push([x0, z0, x1, z1, h1, hh]);
            }
        } else {
            segs.push([x0, z0, x1, z1, 0.15, hh]);
        }
        let mut top = segs[0];
        for (i, g) in segs.iter().enumerate() {
            if g[4] >= cut {
                continue;
            }
            let ytop = g[5].min(cut);
            self.solid(g[0], g[4], g[1], g[2], ytop, g[3], &fs, i == 0);
            let every = if tower { 2 } else { 1 };
            let mut f = every;
            loop {
                let y = 0.15 + f as f32 * 3.2;
                f += every;
                if y <= g[4] + 0.5 {
                    continue;
                }
                if y >= ytop - 0.4 {
                    break;
                }
                self.bx(
                    g[0] - 0.14,
                    y - 0.15,
                    g[1] - 0.14,
                    g[2] + 0.14,
                    y + 0.15,
                    g[3] + 0.14,
                    &ts,
                    3.0,
                );
            }
            top = [g[0], g[1], g[2], g[3], g[4], ytop];
        }
        if ruined {
            self.ruin_top(top[0], top[1], top[2], top[3], cut, hh, &fs);
            let side = if fr.is_empty() {
                self.pick(&["-z"])
            } else {
                self.pick(fr)
            };
            let f = face_of(x0, z0, x1, z1, side);
            let a = f.len * self.rf(0.3, 0.7);
            let p = at(&f, a, 3.5);
            let n = self.ri(14, 24);
            self.rubble(p[0], p[1], 4.0, n, 1.2);
        } else {
            self.roof_stuff(top[0], top[1], top[2], top[3], top[5], tower);
        }
        for side in fr {
            let f = face_of(x0, z0, x1, z1, side);
            let floors_lit = ((cut.min(segs[0][5]) - 0.15) / 3.2).floor() as i32;
            let n = self.ri(0, if tower { 3 } else { 2 });
            self.lit_windows(&f, 0.15, floors_lit, n);
        }
        if !tower && !ruined && !fr.is_empty() && self.chance(0.3) {
            let f = face_of(x0, z0, x1, z1, fr[0]);
            let p = at(&f, 0.4, 0.5);
            let color = self.pick(&NEON);
            let hgt = (hh - 1.0).min(9.0);
            if hgt > 4.0 {
                let start = self.mark();
                // (held on its bracket to the wall, halfway up, 0.15 m out: its origin)
                let back = at(&f, 0.4, 0.15);
                let anchor = Vec3::new(back[0], 3.2 + (hgt - 2.0) / 2.0, back[1]);
                self.place(
                    "blade",
                    anchor,
                    facing_out(&f),
                    &[("height", hgt - 2.0)],
                    None,
                    None,
                );
                let st = if self.chance(0.6) {
                    "lit"
                } else if self.chance(0.5) {
                    "buzz"
                } else {
                    "dead"
                };
                if st != "dead" {
                    let ch = if st == "buzz" { BUZZ } else { STEADY };
                    for (ox, oz) in [(0.36, 0.0), (-0.36, 0.0), (0.0, 0.36), (0.0, -0.36)] {
                        // (their tops a centimetre under the board's, which they cut into)
                        self.e_box(
                            ch,
                            p[0] + ox - 0.04,
                            3.4,
                            p[1] + oz - 0.04,
                            p[0] + ox + 0.04,
                            1.19 + hgt,
                            p[1] + oz + 0.04,
                            color,
                        );
                    }
                    self.light(
                        p[0] + f.nx * 1.2,
                        3.2 + hgt / 2.0,
                        p[1] + f.nz * 1.2,
                        color,
                        1.5,
                        15.0,
                        ch,
                        Lo {
                            halo: Some(5.0),
                            ..Lo::default()
                        },
                    );
                }
                self.thing(start, Thing::Blade, Some(anchor));
            }
        }
    }
    fn shops(&mut self, lot: [f32; 4], fr: &[&'static str]) {
        let ins = 1.0;
        let (x0, z0, x1, z1) = (lot[0] + ins, lot[1] + ins, lot[2] - ins, lot[3] - ins);
        if x1 - x0 < 6.0 || z1 - z0 < 6.0 {
            return;
        }
        let hh = self.rf(4.8, 7.5);
        let fi = self.ri(0, 7);
        if !self.insides {
            self.solid(x0, 0.15, z0, x1, hh, z1, &format!("facade{fi}"), true);
        }
        // (its top 2 cm under the roof's, which it is round: level with it, the two fought for
        // the whole roof, D-94)
        self.bx(
            x0 - 0.12,
            hh - 0.4,
            z0 - 0.12,
            x1 + 0.12,
            hh - 0.02,
            z1 + 0.12,
            &format!("trim{fi}"),
            3.0,
        );
        if self.chance(0.5) {
            self.roof_stuff(x0, z0, x1, z1, hh, false);
        }
        let f = face_of(x0, z0, x1, z1, fr[0]);
        let n = ((f.len / 9.0).floor() as i32).clamp(1, 3);
        let sw = f.len / n as f32;
        if self.insides {
            self.shop_insides([x0, z0, x1, z1], hh, &format!("facade{fi}"), &f, n, sw);
        }
        for k in 0..n {
            let (a0, a1) = (k as f32 * sw + 0.6, (k + 1) as f32 * sw - 0.6);
            let mid = (a0 + a1) / 2.0;
            if !self.insides {
                self.fbox(&f, a0, a1, 0.0, 0.07, 0.6, 3.0, "glass");
            }
            let awn = if self.chance(0.5) {
                "awning0"
            } else {
                "awning1"
            };
            if self.chance(0.75) {
                let cr = f.uz * f.nx - f.ux * f.nz;
                let sgn = if cr == 0.0 { 1.0 } else { cr.signum() };
                let q = Quat::from_axis_angle(Vec3::new(f.ux, 0.0, f.uz), -sgn * 0.38);
                let c = at(&f, mid, 0.85);
                let half = [
                    f.ux.abs() * (a1 - a0) / 2.0 + f.nx.abs() * 0.9,
                    0.05,
                    f.uz.abs() * (a1 - a0) / 2.0 + f.nz.abs() * 0.9,
                ];
                let _ = half;
                let mid3 = Vec3::new(c[0], 3.35, c[1]);
                // (held along its edge at the wall: its origin, sloping down from there)
                let edge = mid3 + q * Vec3::new(-f.nx * 0.9, 0.0, -f.nz * 0.9);
                let start = self.mark();
                self.place(
                    "awning",
                    edge,
                    facing_out(&f),
                    &[("length", a1 - a0)],
                    Some(awn),
                    None,
                );
                self.thing(start, Thing::Awning, Some(edge));
            }
            // (its top a centimetre under the trim's where the two come within one: the
            // two tops fought, D-94)
            let top = if (hh - 0.02 - 5.15).abs() < 0.01 {
                hh - 0.03
            } else {
                5.15
            };
            let start = self.mark();
            // (held by its back on the wall: its origin, the back's middle)
            let back = at(&f, mid, 0.0);
            let anchor = Vec3::new(back[0], (3.85 + top) / 2.0, back[1]);
            self.place(
                "board",
                anchor,
                facing_out(&f),
                &[("height", top - 3.85)],
                None,
                None,
            );
            let r = self.rnd();
            let color = self.pick(&NEON);
            let state = if r < 0.55 {
                "lit"
            } else if r < 0.72 {
                "buzz"
            } else {
                "dead"
            };
            self.sign(&f, mid, 4.5, color, state);
            self.thing(start, Thing::Board, Some(anchor));
            if self.tvs < 2 && self.chance(0.25) {
                self.tvs += 1;
                // (behind the glass, with the shops' insides)
                let tv = if self.insides { -0.45 } else { 0.09 };
                for t in 0..3 {
                    self.fe_quad(
                        BUZZ,
                        &f,
                        a0 + 1.0 + t as f32 * 1.1,
                        1.6 + (t % 2) as f32 * 0.5,
                        tv,
                        0.4,
                        0.3,
                        "#a9ccff",
                    );
                }
                let l = at(&f, a0 + 2.1, if self.insides { -1.2 } else { 0.9 });
                self.light(
                    l[0],
                    1.6,
                    l[1],
                    "#7fb4ff",
                    1.0,
                    9.0,
                    BUZZ,
                    Lo {
                        halo: Some(2.5),
                        ..Lo::default()
                    },
                );
            }
        }
    }
    fn parking(&mut self, lot: [f32; 4]) {
        let (x0, z0, x1, z1) = (lot[0] + 0.5, lot[1] + 0.5, lot[2] - 0.5, lot[3] - 0.5);
        self.flat(x0, z0, x1, z1, 0.17, "lot", 3.0);
        let along_x = x1 - x0 > z1 - z0;
        let len = if along_x { x1 - x0 } else { z1 - z0 };
        let mut s = 2.0;
        while s < len - 2.0 {
            if along_x {
                self.flat(
                    x0 + s,
                    z0 + 0.6,
                    x0 + s + 0.12,
                    z0 + 5.4,
                    0.19,
                    "stripe",
                    9.0,
                );
            } else {
                self.flat(
                    x0 + 0.6,
                    z0 + s,
                    x0 + 5.4,
                    z0 + s + 0.12,
                    0.19,
                    "stripe",
                    9.0,
                );
            }
            s += 3.0;
        }
        let cars = self.ri(1, 4);
        for _ in 0..cars {
            let s = self.rf(3.0, len - 3.0);
            let lights = |g: &mut Gen| g.chance(0.12);
            if along_x {
                let yaw = std::f32::consts::FRAC_PI_2
                    + self.rf(-0.15, 0.15)
                    + if self.chance(0.5) {
                        std::f32::consts::PI
                    } else {
                        0.0
                    };
                let l = lights(self);
                self.car(x0 + s, z0 + 3.0, yaw, false, l, false, 0.17, None);
            } else {
                let yaw = self.rf(-0.15, 0.15)
                    + if self.chance(0.5) {
                        std::f32::consts::PI
                    } else {
                        0.0
                    };
                let l = lights(self);
                self.car(x0 + 3.0, z0 + s, yaw, false, l, false, 0.17, None);
            }
        }
        let (cx, cz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
        if !self.mech && (x1 - x0).min(z1 - z0) > 12.0 {
            self.mech = true;
            let mx = cx + self.rf(-2.0, 2.0);
            let mz = cz + self.rf(-2.0, 2.0) + if along_x { 3.0 } else { 0.0 };
            let yaw = self.rf(0.0, std::f32::consts::TAU);
            self.mech(mx, mz, yaw);
        } else if self.chance(0.5) {
            let (bx, bz) = (cx + self.rf(-3.0, 3.0), cz + self.rf(-3.0, 3.0));
            self.barrel(bx, bz, 0.17);
        }
        if self.chance(0.6) {
            let (lx, lz) = (x1 - 1.0, z1 - 1.0);
            let start = self.mark();
            self.place(
                "floodlight",
                Vec3::new(lx, 0.15, lz),
                Quat::IDENTITY,
                &[],
                None,
                None,
            );
            if self.chance(0.6) {
                self.e_box(
                    STEADY,
                    lx - 0.5,
                    8.8,
                    lz - 0.3,
                    lx + 0.5,
                    9.05,
                    lz + 0.3,
                    "#ffcf8a",
                );
                self.light(
                    lx,
                    8.6,
                    lz,
                    "#ff9a45",
                    2.0,
                    24.0,
                    STEADY,
                    Lo {
                        dir: Some([0.0, -1.0, 0.0]),
                        co: 0.2,
                        ci: 0.7,
                        halo: Some(5.0),
                        ..Lo::default()
                    },
                );
            }
            self.thing(start, Thing::Floodlight, Some(Vec3::new(lx, 0.15, lz)));
        }
    }
    fn collapsed(&mut self, lot: [f32; 4]) {
        let (x0, z0, x1, z1) = (lot[0] + 1.0, lot[1] + 1.0, lot[2] - 1.0, lot[3] - 1.0);
        let (cx, cz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
        let sp = (x1 - x0).min(z1 - z0) / 2.4;
        let n = self.ri(30, 46);
        self.rubble(cx, cz, sp, n, 1.7);
        let n = self.ri(10, 16);
        self.rubble(cx, cz, sp * 0.5, n, 2.4);
        let s = format!("facade{}", self.ri(0, 7));
        let h = self.rf(6.0, 14.0);
        let a = self.rf(5.0, 9.0);
        self.solid(x0, 0.15, z0, x0 + a, h, z0 + 0.7, &s, false);
        let (hb, b) = (self.rf(0.6, 1.0), self.rf(5.0, 9.0));
        // (from the first wall's back: both over the corner, their faces fought there, D-94)
        self.solid(x0, 0.15, z0 + 0.7, x0 + 0.7, h * hb, z0 + b, &s, false);
        if self.chance(0.6) {
            let (bx, bz) = (cx + self.rf(-4.0, 4.0), cz + self.rf(-4.0, 4.0));
            self.barrel(bx, bz, 0.15);
        }
    }
    fn park(&mut self, lot: [f32; 4]) {
        let (x0, z0, x1, z1) = (lot[0] + 0.5, lot[1] + 0.5, lot[2] - 0.5, lot[3] - 0.5);
        self.flat(x0, z0, x1, z1, 0.17, "dirt", 3.0);
        let n = self.ri(3, 6);
        for _ in 0..n {
            let (tx, tz) = (self.rf(x0 + 2.0, x1 - 2.0), self.rf(z0 + 2.0, z1 - 2.0));
            self.tree(tx, tz);
        }
        let (cx, cz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
        self.park = Some([cx, cz]);
        for k in 0..2 {
            let k = k as f32;
            let start = self.mark();
            self.place(
                "bench",
                Vec3::new(cx + 3.2 + k * 0.6, 0.15, cz),
                Quat::IDENTITY,
                &[],
                None,
                None,
            );
            self.thing(start, Thing::Bench, None);
        }
    }
    fn gas(&mut self, lot: [f32; 4]) {
        self.gas = true;
        let (x0, z0, x1, z1) = (lot[0] + 1.0, lot[1] + 1.0, lot[2] - 1.0, lot[3] - 1.0);
        self.flat(x0, z0, x1, z1, 0.17, "lot", 3.0);
        let (cx, cz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
        let hw = 8f32.min((x1 - x0) / 2.0 - 1.0);
        let hd = 5f32.min((z1 - z0) / 2.0 - 1.0);
        self.bx(cx - hw, 5.2, cz - hd, cx + hw, 5.7, cz + hd, "pump", 3.0);
        for (px, pz) in [
            (-hw + 0.5, -hd + 0.5),
            (hw - 0.5, -hd + 0.5),
            (-hw + 0.5, hd - 0.5),
            (hw - 0.5, hd - 0.5),
        ] {
            self.bx(
                cx + px - 0.2,
                0.15,
                cz + pz - 0.2,
                cx + px + 0.2,
                5.2,
                cz + pz + 0.2,
                "metal",
                3.0,
            );
        }
        for k in -1..=1 {
            let k = k as f32;
            let start = self.mark();
            self.place(
                "pump",
                Vec3::new(cx + k * 4.0, 0.15, cz),
                Quat::IDENTITY,
                &[],
                None,
                None,
            );
            self.thing(start, Thing::Pump, Some(Vec3::new(cx + k * 4.0, 0.15, cz)));
        }
        for lx in [-hw / 2.0, hw / 2.0] {
            self.e_quad(
                STEADY,
                [cx + lx, 5.18, cz],
                [1.6, 0.0, 0.0],
                [0.0, 0.0, 0.25],
                "#e6fbff",
            );
            let ch = if lx < 0.0 { STEADY } else { BUZZ };
            self.light(
                cx + lx,
                4.9,
                cz,
                "#d8f2ff",
                1.6,
                15.0,
                ch,
                Lo {
                    halo: Some(3.0),
                    ..Lo::default()
                },
            );
        }
        if self.chance(0.6) {
            let ox = self.rf(-hw, hw) * 0.6;
            let oz = if self.chance(0.5) { -1.0 } else { 1.0 } * (hd + 2.6);
            let yaw = self.rf(0.0, std::f32::consts::TAU);
            self.car(cx + ox, cz + oz, yaw, true, false, false, 0.17, None);
        }
    }
    fn build_lot(&mut self, lot: [f32; 4], blk: [f32; 4]) {
        let mut fr: Vec<&'static str> = Vec::new();
        if (lot[1] - blk[1]).abs() < 0.01 {
            fr.push("-z");
        }
        if (lot[3] - blk[3]).abs() < 0.01 {
            fr.push("+z");
        }
        if (lot[0] - blk[0]).abs() < 0.01 {
            fr.push("-x");
        }
        if (lot[2] - blk[2]).abs() < 0.01 {
            fr.push("+x");
        }
        let min_dim = (lot[2] - lot[0]).min(lot[3] - lot[1]);
        let r = self.rnd();
        if fr.is_empty() {
            if r < 0.45 && min_dim > 14.0 {
                self.building(lot, &fr, 12, 22, true);
            } else if r < 0.75 {
                self.parking(lot);
            } else {
                self.collapsed(lot);
            }
            return;
        }
        if min_dim >= 17.0 && r < 0.2 {
            self.building(lot, &fr, 11, 22, true);
        } else if r < 0.46 {
            self.building(lot, &fr, 4, 8, false);
        } else if r < 0.7 {
            self.shops(lot, &fr);
        } else if r < 0.8 {
            self.parking(lot);
        } else if r < 0.88 {
            self.collapsed(lot);
        } else if r < 0.94 || self.gas {
            self.park(lot);
        } else {
            self.gas(lot);
        }
    }
}

/// Generates the block for `seed`.
pub fn generate(seed: u32) -> City {
    generate_banked(seed, HW_BANK)
}

/// The city of `seed` with the highway's corners banked `bank` degrees (0: level).
pub fn generate_banked(seed: u32, bank: f32) -> City {
    generate_with(seed, bank, true)
}

/// The block the auto shop and the burger place stand on (D-36): x0, z0, x1, z1.
#[cfg_attr(not(test), allow(dead_code))]
pub const PLACES_BLOCK: [f32; 4] = [-112.0, -30.0, -52.0, 30.0];

/// Where the car lot stood until D-128 (the owner, 2026-11-02): the south half of the middle
/// block, across the street from the auto shop: x0, z0, x1, z1. The lots of the block it touches
/// are still thrown away and paved, open ground now (`CarLot::ground`); the lot itself is at the
/// dealership (`DEALER_LOT`).
pub const CAR_LOT: [f32; 4] = [-30.0, -30.0, 30.0, 0.0];

impl City {
    /// The town's blocks as they stand (each outline the lots' edge, its sidewalk a band outside
    /// it): the grid's every block; a layout's the places' two and its own (D-180).
    pub fn outlines(&self) -> Vec<Vec<[f32; 2]>> {
        if self.layout == layouts::Layout::Grid {
            return self.block_polys.clone();
        }
        // (the court house's block (0, 1) and the middle block (1, 1), numbered as the grid's)
        let n = self.streets.len().saturating_sub(1);
        [(1, self.sites.court), (n + 1, self.sites.middle)]
            .iter()
            .filter_map(|&(k, site)| {
                self.block_polys.get(k).map(|poly| {
                    poly.iter()
                        .map(|p| {
                            let w = site.point(Vec3::new(p[0], 0.0, p[1]));
                            [w.x, w.z]
                        })
                        .collect()
                })
            })
            .chain(self.layout_blocks.iter().cloned())
            .collect()
    }

    /// The nearest point to `p` on a layout's streets' middle lines and the way along that street
    /// there (D-180), none for the grid.
    pub fn on_street(&self, p: Vec3) -> Option<(Vec3, Vec3)> {
        let g = self.layout_graph.as_ref()?;
        let mut best: Option<(f32, Vec3, Vec3)> = None;
        for (e, _) in &g.edges {
            let (a, b) = (g.nodes[e[0]].with_y(0.0), g.nodes[e[1]].with_y(0.0));
            let d = b - a;
            let t = ((p.with_y(0.0) - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let q = a + d * t;
            let dist = q.distance(p.with_y(0.0));
            if best.is_none_or(|x| dist < x.0) {
                best = Some((dist, q, d.normalize_or_zero()));
            }
        }
        best.map(|b| (b.1, b.2))
    }
}

/// The city of `seed`, its highway banked `bank` degrees, with the auto shop and the burger
/// place, the shops' insides, the car lot, the hospital and the outskirts (`places`), or as it
/// was before them.
pub fn generate_with(seed: u32, bank: f32, places: bool) -> City {
    generate_layout_with(seed, bank, places, layouts::Layout::Grid)
}

/// The town of `seed` as `layout` (D-180): the grid as it always was; another layout the grid's
/// places, highway, outskirts and district, its generated blocks and street marks the plan's.
pub fn generate_layout(seed: u32, layout: layouts::Layout) -> City {
    generate_layout_with(seed, HW_BANK, true, layout)
}

/// `generate_with` as `layout`.
pub fn generate_layout_with(seed: u32, bank: f32, places: bool, layout: layouts::Layout) -> City {
    generate_layout_turned(seed, bank, places, layout, 0)
}

/// `generate_layout_turned`, the hospital's block on its site numbered `hospital`
/// (`sites::HOSPITAL_SITES`, D-180's stage 4b addition; 0 at home).
pub fn generate_layout_placed(
    seed: u32,
    bank: f32,
    places: bool,
    layout: layouts::Layout,
    turn: u8,
    hospital: u8,
) -> City {
    generate_layout_all(
        seed,
        bank,
        places,
        layout,
        turn,
        sites::hospital_site(hospital),
    )
}

/// `generate_layout_with`, the town turned `turn` quarter turns inside the ring (D-180's stage
/// 4b): the town made as it always is, then turned whole about the world's origin before the
/// highway is made; the highway, the race track, the north district, the factory, the dealership
/// and the outskirts stand where they always stood. Turn 0 is the town as it was, to the bit.
pub fn generate_layout_turned(
    seed: u32,
    bank: f32,
    places: bool,
    layout: layouts::Layout,
    turn: u8,
) -> City {
    generate_layout_all(seed, bank, places, layout, turn, sites::Site::HOME)
}

/// The town as `layout`, turned `turn`, the hospital's block on `hospital`.
fn generate_layout_all(
    seed: u32,
    bank: f32,
    places: bool,
    layout: layouts::Layout,
    turn: u8,
    hospital: sites::Site,
) -> City {
    let grid = layout == layouts::Layout::Grid;
    // (where the places that may move stand: at home in the grid, D-180's stage 4; `at_home` the
    // layout's own, as the town is made, `sites` with the town's turn, from the highway on)
    let at_home = if grid {
        sites::Sites::default()
    } else {
        layouts::sites(layout, seed)
    };
    let town = sites::Site::turned(turn);
    let sites = sites::Sites {
        court: at_home.court.then(town),
        middle: at_home.middle.then(town),
        town: turn % 4,
        hospital,
    };
    let mut g = Gen {
        r: Rng(seed),
        c: City {
            seed,
            bank: bank.to_radians(),
            emis: vec![Glow::default(); CHANNELS],
            halos: vec![Halos::default(); CHANNELS],
            ..City::default()
        },
        windows: 0,
        gas: false,
        mech: false,
        tvs: 0,
        park: None,
        insides: places,
        last: false,
        owner: None,
    };
    const N: i32 = 3;
    const B: f32 = 60.0;
    const ST: f32 = STREET;
    const SW: f32 = SIDEWALK;
    let p = B + ST;
    let total = N as f32 * B + (N + 1) as f32 * ST;
    let half = total / 2.0;
    g.c.half = half;
    let streets: Vec<f32> = (0..=N).map(|i| -half + ST / 2.0 + i as f32 * p).collect();
    g.c.streets = streets.clone();
    let mut hospital_ground = Vec::new();
    g.c.sites = at_home;
    let town_since = g.since();
    let mut blocks = Vec::new();

    g.flat(
        -half - 50.0,
        -half - 50.0,
        half + 50.0,
        half + 50.0,
        0.0,
        "asphalt",
        3.0,
    );
    for bi in 0..N {
        for bj in 0..N {
            let bx0 = -half + ST + bi as f32 * p;
            let bz0 = -half + ST + bj as f32 * p;
            let (bx1, bz1) = (bx0 + B, bz0 + B);
            blocks.push([bx0, bz0, bx1, bz1]);
            g.c.block_polys
                .push(vec![[bx0, bz0], [bx1, bz0], [bx1, bz1], [bx0, bz1]]);
            // (a layout's generated block is the plan's, made after this loop, D-180: nothing of it
            // here, and nothing the grid would place on it)
            if !grid && (bi, bj) != (0, 1) && (bi, bj) != (1, 1) {
                continue;
            }
            // (a place's block made at home, then set down on its site with what stands on it and
            // its sidewalk, D-180's stage 4)
            let block_since = g.since();
            g.sidewalk(bx0, bz0, bx1, bz1, SW);
            for side in ["-z", "+z", "-x", "+x"] {
                let f = face_of(bx0, bz0, bx1, bz1, side);
                // The street this side fronts: the two in the middle are the main roads, lit
                // (the owner, 2026-10-31: the main road needs light, dark alleys can stay).
                let street = match side {
                    "-z" => bj,
                    "+z" => bj + 1,
                    "-x" => bi,
                    _ => bi + 1,
                };
                let main = street == 1 || street == 2;
                let (works, steady) = if main { (0.9, 0.82) } else { (0.4, 0.3) };
                let mut a = 10.0;
                while a < B {
                    let r = g.rnd();
                    let (pp, hd) = (at(&f, a, SW - 0.6), at(&f, a, SW + 0.9));
                    let start = g.mark();
                    // (its lamp lit, buzzing, or dead and drawn as metal, D-127: the file's
                    // head part)
                    let lit = (r < works).then(|| if r < steady { STEADY } else { BUZZ });
                    g.place(
                        "lamp-post",
                        Vec3::new(pp[0], 0.15, pp[1]),
                        facing_out(&f),
                        &[("reach", 1.5)],
                        None,
                        lit.map(|ch| (ch, "#ffd9a0")),
                    );
                    if let Some(ch) = lit {
                        g.light(
                            hd[0],
                            6.7,
                            hd[1],
                            "#ff9a45",
                            2.0,
                            22.0,
                            ch,
                            Lo {
                                dir: Some([0.0, -1.0, 0.0]),
                                co: 0.22,
                                ci: 0.72,
                                halo: Some(4.5),
                                ..Lo::default()
                            },
                        );
                        if main {
                            // a faint glow that carries far down the road
                            g.light(
                                hd[0],
                                6.0,
                                hd[1],
                                "#ff9a45",
                                0.22,
                                46.0,
                                ch,
                                Lo {
                                    halo: Some(0.0),
                                    ..Lo::default()
                                },
                            );
                        }
                    }
                    let made = g.marked(start);
                    g.c.posts.push(PostMark {
                        file: "lamp-post",
                        base: Vec3::new(pp[0], 0.15, pp[1]),
                        head: Vec3::new(hd[0], 6.86, hd[1]),
                        lit,
                        head2: None,
                        made,
                    });
                    a += 20.0;
                }
                if g.chance(0.25) {
                    let a = g.rf(5.0, B - 5.0);
                    let pp = at(&f, a, SW - 1.4);
                    let start = g.mark();
                    g.place(
                        "booth",
                        Vec3::new(pp[0], 0.15, pp[1]),
                        Quat::IDENTITY,
                        &[],
                        None,
                        None,
                    );
                    let ch = if g.chance(0.5) { BUZZ } else { STEADY };
                    g.e_box(
                        ch,
                        pp[0] - 0.47,
                        2.0,
                        pp[1] - 0.47,
                        pp[0] + 0.47,
                        2.15,
                        pp[1] + 0.47,
                        "#e2fff0",
                    );
                    g.light(
                        pp[0] + f.nx * 0.9,
                        2.2,
                        pp[1] + f.nz * 0.9,
                        "#d8ffe8",
                        0.9,
                        7.0,
                        ch,
                        Lo {
                            halo: Some(1.8),
                            ..Lo::default()
                        },
                    );
                    g.thing(start, Thing::Booth, Some(Vec3::new(pp[0], 0.15, pp[1])));
                }
                if g.chance(0.3) {
                    let a = g.rf(6.0, B - 6.0);
                    let pp = at(&f, a, SW - 1.6);
                    g.barrel(pp[0], pp[1], 0.15);
                }
            }
            let lots = g.split([bx0, bz0, bx1, bz1], 0);
            if places && (bi, bj) == (0, 1) {
                // the auto shop and the burger place (D-36), west across the street from
                // where you start: the block's lots are still made, into a city thrown away,
                // so the town's random numbers run on as they did and every other block is
                // as it was
                let kept = std::mem::replace(
                    &mut g.c,
                    City {
                        emis: vec![Glow::default(); CHANNELS],
                        halos: vec![Halos::default(); CHANNELS],
                        ..City::default()
                    },
                );
                for lot in lots {
                    g.build_lot(lot, [bx0, bz0, bx1, bz1]);
                }
                g.c = kept;
                let zm = (bz0 + bz1) / 2.0;
                // (the auto shop in the north district since D-140, made here in the town's list
                // as it was; its half of the block paved and kept clear for a court house)
                g.auto_shop(north::SHOP_LOT);
                g.flat(bx0, bz0, bx1, zm - 2.0, 0.171, "lot", 3.0);
                g.diner([bx0, zm, bx1, bz1]);
            } else if places && (bi, bj) == (1, 1) {
                // the car lot's ground (the owner, 2026-11-02), across the street from the auto
                // shop: the lots it covers are made into a city thrown away, as the auto shop's
                // block's are, the rest for real; a park thrown away is not where the spell circle
                // goes. The lot itself is made here, in the town's order, at the dealership on the
                // outskirts (D-128); this ground is left paved and open.
                let touch = |l: &[f32; 4], r: &[f32; 4]| {
                    l[0] < r[2] && l[2] > r[0] && l[1] < r[3] && l[3] > r[1]
                };
                let thrown = |l: &[f32; 4]| touch(l, &CAR_LOT);
                let mut ground = Vec::new();
                for lot in lots {
                    // (and so are those the hospital stands on, D-80)
                    let sick = touch(&lot, &HOSPITAL);
                    if thrown(&lot) || sick {
                        let kept = std::mem::replace(
                            &mut g.c,
                            City {
                                emis: vec![Glow::default(); CHANNELS],
                                halos: vec![Halos::default(); CHANNELS],
                                ..City::default()
                            },
                        );
                        let park = g.park;
                        g.build_lot(lot, [bx0, bz0, bx1, bz1]);
                        g.park = park;
                        g.c = kept;
                        if sick {
                            hospital_ground.push(lot);
                        }
                        if thrown(&lot) {
                            ground.push(lot);
                        }
                    } else {
                        g.build_lot(lot, [bx0, bz0, bx1, bz1]);
                    }
                }
                g.car_lot(DEALER_LOT, ground);
            } else {
                // (each lot marked, and what it places marked with it, so a plot re-made takes
                // it away, D-176: nothing drawn from the town's random numbers)
                g.c.gen_blocks.push([bx0, bz0, bx1, bz1]);
                for lot in lots {
                    let k = g.c.lots.len();
                    let start = g.mark();
                    g.owner = Some(Owner::Lot(k as u16));
                    g.build_lot(lot, [bx0, bz0, bx1, bz1]);
                    g.owner = None;
                    let made = g.marked(start);
                    g.c.lots.push(LotMark {
                        rect: lot,
                        block: [bx0, bz0, bx1, bz1],
                        made,
                        gone: false,
                    });
                }
            }
            // (the places' blocks on their sites: what stands on the block and its sidewalk, not the
            // auto shop or the car lot made here in the town's order in their own places)
            let near = [
                bx0 - SW - 1.5,
                bz0 - SW - 1.5,
                bx1 + SW + 1.5,
                bz1 + SW + 1.5,
            ];
            if (bi, bj) == (0, 1) {
                g.move_since(&block_since, Some(near), at_home.court);
                if let Some(d) = g.c.diner.as_mut() {
                    d.moved(at_home.court);
                }
            } else if (bi, bj) == (1, 1) {
                g.move_since(&block_since, Some(near), at_home.middle);
            }
        }
    }
    // a layout's blocks, their sidewalks, lamps and plots, from its plan (D-180)
    if !grid {
        g.c.layout = layout;
        g.layout_blocks(layout, seed);
    }
    // lane dashes (short of the crosswalks, which they ran over and fought, D-94), crosswalks
    // and traffic signals (a layout's along its plan's streets, D-180)
    let in_x = |v: f32| streets.iter().any(|s| (v - s).abs() < ST / 2.0 + 2.7);
    for &sc in streets.iter().filter(|_| grid) {
        let mut v = -half;
        while v < half {
            if !in_x(v) && !in_x(v + 3.0) {
                g.flat(v, sc - 0.08, v + 3.0, sc + 0.08, 0.03, "paint", 9.0);
                g.flat(sc - 0.08, v, sc + 0.08, v + 3.0, 0.03, "paint", 9.0);
            }
            v += 6.0;
        }
        for &sx in &streets {
            for k in -3..=3 {
                let k = k as f32;
                g.flat(
                    sx + ST / 2.0 + 0.4,
                    sc + k * 1.1 - 0.3,
                    sx + ST / 2.0 + 2.6,
                    sc + k * 1.1 + 0.3,
                    0.03,
                    "stripe",
                    9.0,
                );
                g.flat(
                    sx - ST / 2.0 - 2.6,
                    sc + k * 1.1 - 0.3,
                    sx - ST / 2.0 - 0.4,
                    sc + k * 1.1 + 0.3,
                    0.03,
                    "stripe",
                    9.0,
                );
                g.flat(
                    sc + k * 1.1 - 0.3,
                    sx + ST / 2.0 + 0.4,
                    sc + k * 1.1 + 0.3,
                    sx + ST / 2.0 + 2.6,
                    0.03,
                    "stripe",
                    9.0,
                );
                g.flat(
                    sc + k * 1.1 - 0.3,
                    sx - ST / 2.0 - 2.6,
                    sc + k * 1.1 + 0.3,
                    sx - ST / 2.0 - 0.4,
                    0.03,
                    "stripe",
                    9.0,
                );
            }
            if g.chance(0.7) {
                let (cx, cz) = (sx + ST / 2.0 + 1.2, sc + ST / 2.0 + 1.2);
                let start = g.mark();
                g.place(
                    "signal",
                    Vec3::new(cx, 0.15, cz),
                    Quat::IDENTITY,
                    &[],
                    None,
                    None,
                );
                if g.chance(0.65) {
                    g.e_box(
                        BLINK,
                        cx - 0.24,
                        4.45,
                        cz - 0.24,
                        cx + 0.24,
                        4.68,
                        cz + 0.24,
                        "#ffb020",
                    );
                    g.light(
                        cx,
                        4.55,
                        cz - 1.0,
                        "#ffae1a",
                        1.1,
                        11.0,
                        BLINK,
                        Lo {
                            halo: Some(2.6),
                            hoff: [0.0, 0.0, 1.0],
                            ..Lo::default()
                        },
                    );
                }
                // (one standing in a building's corner stays as it was: its head and pole
                // inside the wall, made a thing it would be shoved out of it as it fell)
                if !g.in_a_building(Vec3::new(cx, 4.55, cz), start.parts.0) {
                    g.thing(start, Thing::Signal, Some(Vec3::new(cx, 0.15, cz)));
                }
            }
        }
    }
    // cars along the streets (a layout's along its plan's, D-180)
    if !grid {
        g.layout_marks_and_cars();
    }
    for &sc in streets.iter().filter(|_| grid) {
        for k in 0..N {
            let m = -half + ST + k as f32 * p + B / 2.0;
            let n = g.ri(0, 2);
            for _ in 0..n {
                let along = m + g.rf(-B / 2.0 + 4.0, B / 2.0 - 4.0);
                let parked = g.chance(0.45);
                let lane = if parked {
                    if g.chance(0.5) { 6.9 } else { -6.9 }
                } else if g.chance(0.5) {
                    3.6
                } else {
                    -3.6
                };
                let burnt = g.chance(0.12);
                let lights = !burnt && g.chance(0.18);
                let jitter = if parked {
                    g.rf(-0.05, 0.05)
                } else {
                    g.rf(-0.5, 0.5)
                };
                if g.chance(0.5) {
                    let yaw = if lane > 0.0 {
                        std::f32::consts::PI
                    } else {
                        0.0
                    } + jitter;
                    g.car(along, sc + lane, yaw, burnt, lights, false, 0.0, None);
                } else {
                    let yaw = if lane > 0.0 {
                        std::f32::consts::FRAC_PI_2
                    } else {
                        -std::f32::consts::FRAC_PI_2
                    } + jitter;
                    g.car(sc + lane, along, yaw, burnt, lights, false, 0.0, None);
                }
            }
        }
    }
    // the police car at an intersection, sirens still turning
    g.car(
        streets[1] + 2.0,
        streets[1] - 1.0,
        0.55,
        false,
        true,
        true,
        0.0,
        Some("copblack"),
    );
    g.barrel(
        streets[2] - ST / 2.0 - 1.6,
        streets[1] - ST / 2.0 - 1.6,
        0.15,
    );
    // a spell circle, burning purple
    // (a layout's on the plot nearest the middle block's north-east corner, D-180)
    let mc = match g.c.layout_plots.iter().min_by(|a, b| {
        let at = Vec3::new(streets[2], 0.0, streets[2]);
        a.middle().distance(at).total_cmp(&b.middle().distance(at))
    }) {
        Some(p) if !grid => {
            let m = p.middle();
            [m.x, m.z]
        }
        _ => g.park.unwrap_or([streets[2], streets[2]]),
    };
    g.e_ring(MAGIC, mc[0], 0.2, mc[1], 2.6, 3.0, 32, "#c06aff");
    g.e_ring(MAGIC, mc[0], 0.2, mc[1], 1.35, 1.55, 24, "#c06aff");
    for k in 0..6 {
        let a = k as f32 * std::f32::consts::PI / 3.0;
        let (ca, sa) = (a.cos(), a.sin());
        g.e_quad(
            MAGIC,
            [mc[0] + ca * 2.05, 0.2, mc[1] + sa * 2.05],
            [ca * 0.55, 0.0, sa * 0.55],
            [-sa * 0.07, 0.0, ca * 0.07],
            "#c06aff",
        );
    }
    g.light(
        mc[0],
        0.8,
        mc[1],
        "#b45cff",
        2.4,
        19.0,
        MAGIC,
        Lo {
            halo: Some(8.0),
            ..Lo::default()
        },
    );
    g.light(
        mc[0],
        2.6,
        mc[1],
        "#c890ff",
        1.2,
        12.0,
        MAGIC,
        Lo {
            halo: Some(3.0),
            ..Lo::default()
        },
    );
    g.c.crystal = Some([mc[0], 2.6, mc[1]]);
    g.c.tour = Some(Tour {
        a: streets[2] - streets[1],
        c: [
            (streets[1] + streets[2]) / 2.0,
            (streets[1] + streets[2]) / 2.0,
        ],
    });

    // The play: the player in the road north of the middle block's south-west intersection,
    // facing up the street (+Z); two jeeps and two motorbikes at its east kerb; a stack of
    // crates on the sidewalk beside them and loose ones in the road further up.
    let (sx, sz) = (streets[1], streets[1]);
    let curb = sx + ST / 2.0 - SW;
    g.c.spawn = [sx + 2.0, 0.0, sz + ST / 2.0 + 4.0];
    // (where players start, until the north district says otherwise, D-140)
    g.c.start = g.c.spawn;
    let kerb = curb - 1.6;
    g.c.parked = vec![
        Parked {
            model: "jeep",
            at: Vec3::new(kerb, 0.0, sz + ST / 2.0 + 10.0),
            heading: 0.0,
        },
        Parked {
            model: "jeep",
            at: Vec3::new(kerb, 0.0, sz + ST / 2.0 + 18.0),
            heading: 0.0,
        },
        Parked {
            model: "motorbike",
            at: Vec3::new(kerb - 1.2, 0.0, sz + ST / 2.0 + 25.0),
            heading: 0.0,
        },
        Parked {
            model: "motorbike",
            at: Vec3::new(kerb - 4.2, 0.0, sz + ST / 2.0 + 25.0),
            heading: 0.0,
        },
    ];
    let mut crates = Vec::new();
    let (cx, cz) = (curb + 1.5, sz + ST / 2.0 + 14.0);
    for (layer, n) in [4, 3, 2, 1].into_iter().enumerate() {
        for k in 0..n {
            let off = k as f32 - (n as f32 - 1.0) / 2.0;
            crates.push(Vec3::new(
                cx,
                0.15 + 0.5 + layer as f32 * 1.0,
                cz + off * 1.02,
            ));
        }
    }
    let mut r2 = Rng(seed ^ 0x9E37_79B9);
    for _ in 0..14 {
        let along = (r2.next() * 50.0 - 25.0) as f32;
        // on the far half of the road, so the kerb lane the vehicles start in is clear
        let across = (r2.next() * 5.0 - 6.0) as f32;
        crates.push(Vec3::new(sx + across, 0.5, sz + ST / 2.0 + 40.0 + along));
    }
    g.c.crates = crates;
    // Abandoned cars where the vehicles park, or on the crates, would start inside them.
    let clear = |at: Vec3| {
        let near_parked =
            g.c.parked
                .iter()
                .any(|p| (p.at - at).with_y(0.0).length() < 4.0);
        let near_crates =
            g.c.crates
                .iter()
                .any(|c| (*c - at).with_y(0.0).length() < 3.5);
        !near_parked && !near_crates
    };
    // One city car by the start, behind the bikes, facing up the street.
    let car1 = CarProp {
        at: Vec3::new(kerb - 2.5, 0.0, sz + ST / 2.0 + 34.0),
        yaw: -std::f32::consts::FRAC_PI_2,
        slot: "car1".into(),
        owner: None,
    };
    // The prototype drew its cars where they fell, two sometimes in one place; as bodies they
    // would start inside each other and burst apart, so the later of two is left out.
    let mut cars: Vec<CarProp> = Vec::new();
    for c in &g.c.cars {
        let touches = |o: &CarProp| cars_touch(c.at, c.yaw, o.at, o.yaw);
        let on_wreck =
            g.c.wrecks
                .iter()
                .any(|(w, y)| cars_touch(c.at, c.yaw, *w, *y));
        if clear(c.at) && !touches(&car1) && !on_wreck && !cars.iter().any(touches) {
            cars.push(c.clone());
        }
    }
    cars.push(car1);
    g.c.cars = cars;
    // the town turned inside the ring (D-180's stage 4b), and its places' sites with it
    if !town.is_home() {
        g.turn_town(&town_since, town);
    }
    g.c.sites = sites;
    g.highway(half, &streets, ST);
    // (before the ramps, whose solids stay last)
    if places {
        g.outskirts(half, &streets, ST, half + HW_VERGE);
        // (the rally car's place at the trailhead, a bay of the car lot's, D-117)
        g.rally_bay();
    }
    g.ramps();
    // the billboard downtown (D-126): a thing, lifted out with the others, so its parts stand
    // among the town's, before the places made last (whose parts are counted from the end)
    if places {
        g.billboard(blocks[N as usize + 1], sites.middle, SW);
        // (and the dealership's pylon and flags, things too, D-128, and the corner building's
        // furniture, D-131: made at the first step, after what they stand on)
        g.last = true;
        g.dealer_things();
        let corner_since = g.since();
        g.corner_things();
        g.move_since(&corner_since, None, sites.middle);
        // (the north district's plaza's benches and trees, D-140's addition, on the hospital's
        // site, D-180's stage 4b addition)
        let plaza_since = g.since();
        g.plaza_things();
        g.move_since(&plaza_since, Some(north::HOSPITAL_GROUND), sites.hospital);
        g.last = false;
        // (and the race track's leaderboard and timing tower by its start line, D-135: made at
        // the first step after everything else, the helicopter included)
        g.lap_boards();
    }
    // the hospital (D-80), on the middle block's lots thrown away for it, after everything but
    // the charging posts and the range
    if places {
        let before = g.c.parts.len();
        let paving_since = g.since();
        let middle = blocks[N as usize + 1];
        g.hospital(hospital_ground);
        // (the paving where it stood downtown goes with the middle block, D-180's stage 4)
        g.move_since(
            &paving_since,
            Some([
                middle[0] - 1.0,
                middle[1] - 1.0,
                middle[2] + 1.0,
                middle[3] + 1.0,
            ]),
            sites.middle,
        );
        // (and the north district's blocks round it, its plaza and fountain, D-140)
        g.north_blocks();
        // (the hospital's block, its plaza, fountain and start, on its site, D-180's stage 4b
        // addition: what stands on its ground, not the auto shop's block or the cross street)
        g.move_since(&paving_since, Some(north::HOSPITAL_GROUND), sites.hospital);
        g.hospital_moved(sites.hospital);
        g.c.hospital_parts = g.c.parts.len() - before;
        // (the ground thrown away downtown for the car lot and the hospital, turned with the
        // town: the hospital paved what the lot had not, as made)
        if !town.is_home() {
            if let Some(l) = g.c.lot.as_mut() {
                l.ground = l.ground.iter().map(|r| town.rect(*r)).collect();
            }
            if let Some(h) = g.c.hospital.as_mut() {
                h.ground = h.ground.iter().map(|r| town.rect(*r)).collect();
            }
        }
    }
    // the charging posts (D-74), after everything but the range, so the town's parts are where
    // they were
    g.charger_posts();
    // the shooting range, in the east band, after everything (D-66)
    if places {
        let before = g.c.parts.len();
        g.range();
        // (and the robots' base round it and the factory, the last of its parts, D-189)
        let base0 = g.c.parts.len();
        // (`PLAY_NO_BASE=1` leaves it out, for comparing what it costs)
        // (or the world's `robot_base` off as the server started, triage, D-214)
        if std::env::var_os("PLAY_NO_BASE").is_none()
            && crate::settings::at_start(crate::settings::K::RobotBase) >= 0.5
        {
            g.base();
        }
        g.c.base_parts = g.c.parts.len() - base0;
        g.c.range_parts = g.c.parts.len() - before;
    }
    // two dark alleys for the spiders, after everything (D-100)
    if places {
        let before = g.c.parts.len();
        // (a layout's on the places' two blocks and its own square blocks' ground, its plots then
        // cut back off them, D-180)
        if grid {
            g.alleys(&blocks, SW);
        } else {
            // (the places' two blocks where their sites set them down)
            let mut ground = vec![
                sites.court.rect(blocks[1]),
                sites.middle.rect(blocks[N as usize + 1]),
            ];
            ground.extend(g.layout_inners());
            g.alleys(&ground, SW);
            g.cut_plots_off_alleys();
        }
        g.c.alley_parts = g.c.parts.len() - before;
    }
    // the raised places to step up onto, after everything (D-116)
    if places {
        let before = g.c.parts.len();
        g.raised(&blocks, SW);
        g.c.raised_parts = g.c.parts.len() - before;
    }
    // the car dealership round the lot, on the outskirts, and the corner building on the ground
    // the lot left, after everything (D-128, D-131)
    if places {
        let before = g.c.parts.len();
        g.dealership();
        let corner = g.c.parts.len();
        let corner_since = g.since();
        g.corner_building();
        g.move_since(&corner_since, None, sites.middle);
        g.c.corner_parts = g.c.parts.len() - corner;
        // (and the court house on the plot D-140 kept for it, the last of them, D-146)
        let court = g.c.parts.len();
        let court_since = g.since();
        g.court_house();
        g.move_since(&court_since, None, sites.court);
        if let Some(c) = g.c.court.as_mut() {
            c.moved(sites.court);
        }
        g.c.court_parts = g.c.parts.len() - court;
        g.c.last_parts = g.c.parts.len() - before;
        // (and where the vehicles that left the lot stand, D-131: places, no parts)
        g.homes(&blocks);
    }
    // the race track round the outside of the highway, through its four gates, after everything
    // (D-129)
    let before = g.c.parts.len();
    g.track();
    // (and the pit stop's two charging posts, the last of its parts and of the town's, D-167)
    let post = g.c.parts.len();
    g.pit_chargers();
    g.c.pit_charger_parts = g.c.parts.len() - post;
    g.c.track_parts = g.c.parts.len() - before;
    // the helipads' lights (D-138), after everything: no bodies, on the ends of their lists
    if places {
        g.helipads();
        // (what moved to the north district and out of the street you started in, D-140)
        g.north_moves();
        // and the works yard's lamps' lights after them (D-142's addition)
        g.works_lights();
        // and the factory's line's and build bay's after them (D-149)
        g.factory_lights();
        // and the junk yard's after them (D-147)
        g.junk_lights();
    }
    g.c.rng_end = g.r.0;
    // whatever stands on nothing gets its underside, for the page draws the town one-sided
    // (D-94)
    surfaces::close_undersides(&mut g.c);
    g.c
}

/// The town of `seed` as `layout`, on gentle hills `high` m high (D-186 and its addition; 0, level):
/// everything made as on level ground, then set on the ground where it stands (`Gen::drape`).
pub fn generate_town(seed: u32, layout: layouts::Layout, high: f32) -> City {
    generate_town_turned(seed, layout, 0, high)
}

/// `generate_town`, the town turned `turn` quarter turns inside the ring (D-180's stage 4b).
pub fn generate_town_turned(seed: u32, layout: layouts::Layout, turn: u8, high: f32) -> City {
    generate_town_placed(seed, layout, turn, 0, high)
}

/// `generate_town_turned`, the hospital's block on its site numbered `hospital` (D-180's stage 4b
/// addition).
pub fn generate_town_placed(
    seed: u32,
    layout: layouts::Layout,
    turn: u8,
    hospital: u8,
    high: f32,
) -> City {
    let c = generate_layout_placed(seed, HW_BANK, true, layout, turn, hospital);
    if high <= 0.0 {
        return c;
    }
    let mut ground = hills::Hills::of_height(seed, high);
    // (`PLAY_HILLS_HIGH=m`, a measure's: the same ground scaled to `m` m at its highest whatever
    // the height asked; 0, the town laid as on hills but level)
    if let Some(m) = std::env::var("PLAY_HILLS_HIGH")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
    {
        ground = hills::Hills::of_height(seed, m.max(0.0));
    }
    let mut g = Gen {
        r: Rng(seed),
        c,
        windows: 0,
        gas: false,
        mech: false,
        tvs: 0,
        park: None,
        insides: true,
        last: false,
        owner: None,
    };
    g.drape(&ground);
    g.c.hills = Some(ground);
    g.c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rng_matches_the_prototype() {
        // mulberry32(1987), the prototype's first three draws.
        let mut r = Rng(1987);
        let a: Vec<f64> = (0..3).map(|_| r.next()).collect();
        let mut s = Rng(1987);
        assert_eq!(a, (0..3).map(|_| s.next()).collect::<Vec<_>>());
        assert!(a.iter().all(|v| (0.0..1.0).contains(v)));
    }

    #[test]
    fn no_car_starts_inside_another() {
        for seed in [1987, 1, 2, 3, 42, 777, 2024] {
            let c = generate(seed);
            for (i, a) in c.cars.iter().enumerate() {
                for b in &c.cars[i + 1..] {
                    assert!(
                        !cars_touch(a.at, a.yaw, b.at, b.yaw),
                        "seed {seed}: cars at {} and {}",
                        a.at,
                        b.at
                    );
                }
                for (w, y) in &c.wrecks {
                    assert!(
                        !cars_touch(a.at, a.yaw, *w, *y),
                        "seed {seed}: car at {} on a wreck at {w}",
                        a.at
                    );
                }
            }
        }
    }

    /// A fingerprint of the town: its parts and lights (those before the highway), cars,
    /// wrecks, crates, parked vehicles and spawn, FNV-1a over their JSON and debug text.
    fn town_print(c: &City) -> u64 {
        let np = if c.town_parts == 0 {
            c.parts.len()
        } else {
            c.town_parts
        };
        let nl = if c.town_lights == 0 {
            c.lights.len()
        } else {
            c.town_lights
        };
        let text = format!(
            "{}{}{:?}{:?}{:?}{:?}{:?}",
            serde_json::to_string(&c.parts[..np]).unwrap(),
            serde_json::to_string(&c.lights[..nl]).unwrap(),
            c.cars
                .iter()
                .map(|k| (k.at, k.yaw, &k.slot))
                .collect::<Vec<_>>(),
            c.wrecks,
            c.crates,
            c.parked
                .iter()
                .map(|p| (p.model, p.at, p.heading))
                .collect::<Vec<_>>(),
            c.spawn,
        );
        text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
        })
    }

    #[test]
    fn the_props_lift_out() {
        // what the barrels, posts and police car were made of goes, and nothing else
        let mut c = generate(1987);
        let (parts, lights) = (c.parts.len(), c.lights.len());
        let tris: usize = c.emis.iter().map(|e| e.w.len() / 3).sum();
        let halos: usize = c.halos.iter().map(|h| h.s.len()).sum();
        let lit = c.posts.iter().filter(|p| p.lit.is_some()).count();
        let props = take_props(&mut c);
        let tris_after: usize = c.emis.iter().map(|e| e.w.len() / 3).sum();
        let halos_after: usize = c.halos.iter().map(|h| h.s.len()).sum();
        eprintln!(
            "PROPS: {} barrels, {} posts ({lit} lit), {} police cars; parts {parts} -> {}, lights {lights} -> {}, glow triangles {tris} -> {tris_after}, halos {halos} -> {halos_after}",
            props.barrels.len(),
            props.posts.len(),
            props.cops.len(),
            c.parts.len(),
            c.lights.len()
        );
        assert_eq!(props.cops.len(), 1);
        assert!(props.barrels.iter().all(|b| b.light.is_some()));
        // (a town's post: pole, arm and head; the highway's the same; a lamp on a pole in the
        // outskirts, pole and head)
        assert!(props.posts.iter().all(|p| p.boxes.len() >= 2));
        // every barrel and lit post still lights the city until it moves: its light's
        // place is where it stood
        for b in &props.barrels {
            let l = &c.lights[b.light.unwrap()];
            assert!((Vec3::new(l.x, 0.0, l.z) - b.at.with_y(0.0)).length() < 0.01);
        }
        for p in props.posts.iter().filter(|p| p.lit.is_some()) {
            let l = &c.lights[p.lights[0]];
            assert!((Vec3::new(l.x, 0.0, l.z) - p.head.with_y(0.0)).length() < 0.01);
        }
    }

    #[test]
    fn the_town_is_as_it_was() {
        // the prints of seeds 1987 and 7 before the highway was built round the town: made
        // without the auto shop and the burger place, exactly; with them, every block but
        // theirs (D-36). Since D-94 the town's drawn surfaces are in them (the undersides of
        // what stands on nothing, the shops' trim under their roofs, faces a centimetre apart);
        // the town's numbers and everything placed are as they were. Since D-127 the props are
        // drawn from their files (a box's corner is its origin plus the file's offset, where
        // the code wrote the corner outright; an awning's turned box is written the other way
        // round), so the prints are new to the bit and the same to 2 mm, which
        // `tests::print::the_props_come_out_as_they_were` holds against the prints from before.
        // Since fire2 seed 1987's burnt-out car has no baked flames or light (its draws kept: the
        // same file with only that car's flames and light put back gives the old print, seed 7
        // has none and is as it was).
        for (seed, was) in [(1987, 0x6ff6_71c0_19c5_ba05u64), (7, 0x82c8_5a78_5581_5a50)] {
            let plain = generate_with(seed, HW_BANK, false);
            assert!(plain.town_parts > 0 && plain.parts.len() > plain.town_parts);
            assert_eq!(town_print(&plain), was, "seed {seed}");
            let c = generate(seed);
            assert!(c.shop.is_some() && c.diner.is_some());
            // (the shops' insides and the shop's block draw none of the town's numbers: the
            // lots, cars and lights everywhere are made from the same ones)
            assert_eq!(
                c.rng_end, plain.rng_end,
                "seed {seed}: the town's numbers ran on differently"
            );
            // and everything placed in it where it was (the cars, the wrecks, the crates, the
            // vehicles parked, where you start), but on the shop's block and 2 m round it (the
            // lights of the old block's signs hung 1.2 m out over its sidewalk), on the car lot
            // and 2 m round it, and on the hospital's ground and 2 m round it (D-80)
            let [x0, z0, x1, z1] = PLACES_BLOCK;
            let round = [x0 - 2.0, z0 - 2.0, x1 + 2.0, z1 + 2.0];
            let mut away = vec![round];
            for [x0, z0, x1, z1] in &c.lot.as_ref().expect("the car lot").ground {
                away.push([x0 - 2.0, z0 - 2.0, x1 + 2.0, z1 + 2.0]);
            }
            for [x0, z0, x1, z1] in &c.hospital.as_ref().expect("the hospital").ground {
                away.push([x0 - 2.0, z0 - 2.0, x1 + 2.0, z1 + 2.0]);
            }
            // and the street you started in from its crossing there to the next north, cleared of
            // its crates and of the cars in its lanes, the jeep and the motorbike gone from its
            // kerb to the fountain (D-140)
            let sx = c.streets[1];
            away.push([
                sx - STREET / 2.0 - 2.0,
                c.streets[1] - STREET / 2.0,
                sx + STREET / 2.0 + 2.0,
                c.streets[2] + STREET / 2.0,
            ]);
            // and the outskirts (D-54), all of them past the town's edge
            let out = c.half + 0.01;
            away.extend([
                [-1e4, -1e4, 1e4, -out],
                [out, -1e4, 1e4, 1e4],
                [-1e4, out, 1e4, 1e4],
                [-1e4, -1e4, -out, 1e4],
            ]);
            assert_eq!(
                placed_print_outside(&c, &away),
                placed_print_outside(&plain, &away),
                "seed {seed}: something placed outside the shop's block, the car lot, the hospital and the outskirts moved"
            );
        }
    }

    /// What is placed in the town (cars, wrecks, crates, vehicles parked, the start), leaving
    /// out whatever stands inside any of `rs` (x0, z0, x1, z1), as a print.
    fn placed_print_outside(c: &City, rs: &[[f32; 4]]) -> u64 {
        let out = |x: f32, z: f32| {
            !rs.iter()
                .any(|r| x > r[0] && x < r[2] && z > r[1] && z < r[3])
        };
        let text = format!(
            "{:?}{:?}{:?}{:?}{:?}",
            c.cars
                .iter()
                .filter(|k| out(k.at.x, k.at.z))
                .map(|k| (k.at, k.yaw, &k.slot))
                .collect::<Vec<_>>(),
            c.wrecks
                .iter()
                .filter(|w| out(w.0.x, w.0.z))
                .collect::<Vec<_>>(),
            c.crates
                .iter()
                .filter(|k| out(k.x, k.z))
                .collect::<Vec<_>>(),
            c.parked
                .iter()
                .filter(|p| out(p.at.x, p.at.z))
                .map(|p| (p.model, p.at, p.heading))
                .collect::<Vec<_>>(),
            c.spawn,
        );
        text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
        })
    }

    #[test]
    fn the_highway_rings_the_town_and_the_wall_closes_it() {
        let c = generate(1987);
        let h0 = c.half + HW_VERGE;
        // the wall's inner face all the way round, never nearer the middle than the
        // barrier's outer face, and the fence above it everywhere the wall is
        let wall = ring(h0, HW_WIDTH + HW_BARRIER.0 + HW_WALL_GAP, 1.0, 1.0);
        let r = |p: Vec3| {
            // distance out from the rounded square through `p`'s side (or corner)
            let (x, z) = (p.x.abs(), p.z.abs());
            if x > HW_CORNER && z > HW_CORNER {
                HW_CORNER + Vec3::new(x - HW_CORNER, 0.0, z - HW_CORNER).length()
            } else {
                x.max(z)
            }
        };
        let want = h0 + HW_WIDTH + HW_BARRIER.0 + HW_WALL_GAP;
        eprintln!(
            "HIGHWAY: {} parts ({} the town's), {} lights ({} the town's), {} fence boxes; the wall's inner face {want:.2} m out",
            c.parts.len(),
            c.town_parts,
            c.lights.len(),
            c.town_lights,
            c.fences.len()
        );
        assert!(wall.iter().all(|(a, _, _)| (r(*a) - want).abs() < 0.01));
        let wall_d = HW_WIDTH + HW_BARRIER.0 + HW_WALL_GAP + 0.2;
        // (the fence stood over it until the race track took the world's edge out past the
        // track, D-129: the game makes it as it stood and takes it away at the first step; the
        // fence over the track's closing wall and the ground past it are `track.rs`'s test's)
        assert_eq!(c.old_fences.len(), ring_pieces(&c, wall_d, 4.0).len());
        // the ground the server laid reaches past the wall
        assert!(c.half + GROUND_PAST > want + 0.4 + 10.0);
    }

    #[test]
    fn the_corners_are_round_and_banked() {
        let c = generate(1987);
        let h0 = c.half + HW_VERGE;
        // the inner edge's corner radius, and how far it keeps from the town's corner
        let r_in = h0 - HW_CORNER;
        let clear =
            r_in - (Vec3::new(c.half, 0.0, c.half) - Vec3::new(HW_CORNER, 0.0, HW_CORNER)).length();
        // the slant round a corner, at its outer edge; level mid-straight; halfway in
        let d = std::f32::consts::FRAC_1_SQRT_2;
        let mid_corner =
            Vec3::new(HW_CORNER, 0.0, HW_CORNER) + Vec3::new(d, 0.0, d) * (r_in + HW_WIDTH);
        let edge = c.road_y(mid_corner);
        let straight = c.road_y(Vec3::new(h0 + HW_WIDTH, 0.0, 0.0));
        let half_in = c.road_y(Vec3::new(h0 + HW_WIDTH, 0.0, HW_CORNER));
        let inner = c.road_y(Vec3::new(HW_CORNER, 0.0, HW_CORNER) + Vec3::new(d, 0.0, d) * r_in);
        eprintln!(
            "BANK: inner corner radius {r_in:.1} m, {clear:.1} m clear of the town's corner; the outer edge {edge:.2} m up round a corner, {half_in:.2} m where the corner begins, {straight:.2} m mid-straight; the inner edge {inner:.2} m"
        );
        assert!((r_in - HW_RADIUS).abs() < 1e-3 && clear >= 8.0);
        assert!((edge - HW_WIDTH * HW_BANK.to_radians().tan()).abs() < 0.01);
        assert!(
            straight == 0.0 && inner.abs() < 1e-3 && half_in > 0.2 * edge && half_in < 0.8 * edge
        );
        // the banked road's drawn triangles face up (the ramps' sides do not)
        let banked = |s: &str| s == "asphalt" || s == "dirt";
        for p in &c.parts {
            if let Part::Surface { v, t, s, .. } = p {
                if !banked(s) {
                    continue;
                }
                for tri in t {
                    let [a, b, cc] = tri.map(|i| Vec3::from(v[i as usize]));
                    assert!((b - a).cross(cc - a).y > 0.0);
                }
            }
        }
        // level, the same city has no banked surface: only the north straight's bridge's deck and
        // ramps (D-140), all of them over the north straight
        let flat = generate_banked(1987, 0.0);
        assert!(flat.parts.iter().all(|p| {
            match p {
                Part::Surface { s, v, .. } if banked(s) => v
                    .iter()
                    .all(|q| q[2] > HW_CORNER && q[0].abs() <= HW_CORNER + 0.01),
                _ => true,
            }
        }));
        assert_eq!(flat.road_y(mid_corner), 0.0);
    }

    #[test]
    fn the_car_lot_has_one_of_each_and_nothing_of_the_town() {
        // "a jeep car lot that has all of the models clearly marked for inspecting and trying"
        for seed in [1987, 7, 42] {
            let c = generate(seed);
            let lot = c.lot.as_ref().expect("the car lot");
            // (only cars a dealership would have, D-131: the bus, the plow, the police car, the
            // muscle car and the saloon have homes of their own, `homes.rs`)
            for gone in ["bus", "dually", "police", "muscle", "saloon"] {
                assert!(
                    !lot.bays.iter().any(|b| b.model == gone),
                    "seed {seed}: the {gone} in the lot"
                );
                assert!(
                    c.homes.iter().any(|h| h.model == gone),
                    "seed {seed}: no home for the {gone}"
                );
            }
            let models: Vec<&str> = lot.bays.iter().map(|b| b.model).collect();
            assert_eq!(
                models,
                [
                    "jeep",
                    "jeep2",
                    "jeep3",
                    "jeep4",
                    "sedan",
                    "motorbike",
                    "cyber",
                    // (D-118, the north row closed up since D-131)
                    "van",
                    "pickup",
                    // (D-109)
                    "wagon",
                    "hatch",
                    "mini",
                    "tuktuk",
                    // (D-117: the rally car's place at the trailhead)
                    "rally"
                ]
            );
            let inside = |x: f32, z: f32| {
                lot.ground
                    .iter()
                    .any(|r| x > r[0] && x < r[2] && z > r[1] && z < r[3])
            };
            // no signs in it, nor their boards (D-93): only the charging post's own lit board
            // (in the lot itself, from the street to the crash yard's wall and its two rows'
            // backs: the hospital stands on ground the lot's block gave up, D-80)
            // (the bus's bay, D-111, out in the lot's north half, is not counted in its extent)
            // (nor the rally car's at the trailhead, D-117)
            let rows = || {
                lot.bays
                    .iter()
                    .filter(|b| b.model != "bus" && b.model != "rally")
            };
            let xs = rows().map(|b| b.at[0]);
            let zs = rows().map(|b| b.at[2]);
            let (lx0, lz0) = (
                xs.clone().fold(f32::MAX, f32::min) - 6.5,
                zs.clone().fold(f32::MAX, f32::min) - 4.5,
            );
            let (lx1, lz1) = (lot.wall[2] + 2.0, zs.fold(f32::MIN, f32::max) + 4.5);
            let in_lot = |x: f32, z: f32| x > lx0 && x < lx1 && z > lz0 && z < lz1;
            let signs: Vec<&str> = c
                .signs
                .iter()
                .filter(|s| in_lot(s.x, s.z) && s.text != "CHARGE")
                .map(|s| s.text.as_str())
                .collect();
            assert!(signs.is_empty(), "seed {seed}: signs in the lot {signs:?}");
            let boards = c
                .parts
                .iter()
                .filter(|p| {
                    matches!(p, Part::Box { b, s, .. } if s == "signboard"
                        && in_lot((b[0] + b[3]) / 2.0, (b[2] + b[5]) / 2.0))
                })
                .count();
            assert!(boards <= 1, "seed {seed}: {boards} signboards in the lot");
            // a square painted at each bay's front corner, where E brings a fresh one
            for b in &lot.bays {
                assert!(
                    c.parts
                        .iter()
                        .any(|p| matches!(p, Part::Quad { p0, s, .. } if s == "hazard"
                        && (p0[0] + 0.45 - b.spot[0]).abs() < 0.01
                        && (p0[2] + 0.45 - b.spot[2]).abs() < 0.01)),
                    "seed {seed}: the {} bay's spot",
                    b.model
                );
            }
            // every bay at the dealership but the rally car's (at the trailhead, D-117), its
            // lines and its square on the dealership's ground (D-128)
            let d = c.dealer.as_ref().expect("the dealership").ground;
            let on_d = |x: f32, z: f32| x > d[0] && x < d[2] && z > d[1] && z < d[3];
            for b in lot.bays.iter().filter(|b| b.model != "rally") {
                let l = b.lines.expect("its lines");
                assert!(
                    on_d(b.at[0], b.at[2])
                        && on_d(b.spot[0], b.spot[2])
                        && on_d(l[0], l[1])
                        && on_d(l[2], l[3]),
                    "seed {seed}: the {} bay off the dealership's ground",
                    b.model
                );
            }
            assert!(
                on_d(lot.wall[0], lot.wall[1]) && on_d(lot.wall[2], lot.wall[3]),
                "seed {seed}: the crash yard's wall"
            );
            assert!(lot.poles.iter().all(|p| on_d(p[0], p[1])), "seed {seed}");
            // the ground it stood on in the middle of town (D-128): open paving, no bays, no
            // squares, no lines, nothing standing; none of the town's cars, wrecks, buildings,
            // trees or rubble in it; but the corner building on its south half since D-131 (its
            // parts among the places made last, its things among the town's)
            // (what stands wholly on it: a quad's or a box's corners, a cylinder's middle; not
            // the town's things, the corners' signals among them, a metre inside the block)
            let things: std::collections::HashSet<usize> = c
                .things
                .iter()
                .flat_map(|t| t.made.parts.0..t.made.parts.1)
                .collect();
            // (the places made last of all, before the race track's, D-129)
            let last = c.parts.len() - c.track_parts - c.last_parts;
            for (i, p) in c.parts.iter().enumerate() {
                if things.contains(&i) || i >= last {
                    continue;
                }
                let (x, z, s) = match p {
                    Part::Quad { p0, u, v, s, .. }
                        if inside(p0[0] + u[0] + v[0], p0[2] + u[2] + v[2]) =>
                    {
                        (p0[0], p0[2], s.as_str())
                    }
                    Part::Box { b, s, .. } if inside(b[3], b[5]) => (b[0], b[2], s.as_str()),
                    Part::Cyl { x, z, s, .. } => (*x, *z, s.as_str()),
                    _ => continue,
                };
                // (its paving; the block's own slab under it; the hospital's ground, which some of
                // the same lots gave, D-80)
                let ours = (matches!(p, Part::Quad { .. }) && s == "lot") || s == "sidewalk";
                let sick = c.hospital.as_ref().is_some_and(|h| {
                    h.ground
                        .iter()
                        .any(|r| x > r[0] && x < r[2] && z > r[1] && z < r[3])
                });
                assert!(
                    !inside(x, z) || ours || sick,
                    "seed {seed}: a {s} part at ({x:.1}, {z:.1}) on the ground the lot left"
                );
            }
            assert!(
                c.posts.iter().all(|p| !inside(p.base.x, p.base.z)),
                "seed {seed}: a lamp on the ground the lot left"
            );
            let cars: Vec<Vec3> = c
                .cars
                .iter()
                .filter(|k| inside(k.at.x, k.at.z))
                .map(|k| k.at)
                .collect();
            assert!(cars.is_empty(), "seed {seed}: cars {cars:?}");
            assert!(
                !c.wrecks.iter().any(|w| inside(w.0.x, w.0.z)),
                "seed {seed}"
            );
            let town = [
                "facade", "roof", "rubble", "tree", "dirt", "char", "mech", "trim",
            ];
            // (but the corner building's, D-131: its parts made last and its things)
            let late: std::collections::HashSet<usize> = c
                .things
                .iter()
                .filter(|t| t.last)
                .flat_map(|t| t.made.parts.0..t.made.parts.1)
                .chain(last..c.parts.len() - c.track_parts)
                .collect();
            for (i, p) in c.parts.iter().enumerate() {
                if late.contains(&i) {
                    continue;
                }
                if let Part::Box { b, s, .. } = p {
                    let (x, z) = ((b[0] + b[3]) / 2.0, (b[2] + b[5]) / 2.0);
                    assert!(
                        !(inside(x, z) && town.contains(&s.as_str())),
                        "seed {seed}: a {s} box at ({x:.1}, {z:.1}) in the car lot"
                    );
                }
            }
            // the spell circle burns somewhere else
            let magic = &c.emis[MAGIC as usize].p;
            assert!(
                !magic.chunks(3).any(|p| inside(p[0], p[2])),
                "seed {seed}: the spell circle in the car lot"
            );
            println!(
                "CAR LOT seed {seed}: at the dealership {d:?}, {} bays, {} poles; the ground it left {:?}",
                lot.bays.len(),
                lot.poles.len(),
                lot.ground,
            );
        }
    }

    #[test]
    fn the_dealership_stands_on_the_outskirts() {
        // "let's move the car lot selection to a car dealership on outskirts ... dealership can
        // create on demand though" (D-128)
        for seed in [1987, 7, 42] {
            let c = generate(seed);
            let d = c.dealer.as_ref().expect("the dealership");
            let lot = c.lot.as_ref().expect("the car lot");
            let g = d.ground;
            let h0 = c.half + HW_VERGE;
            // on the band north of the town, inside the highway, between the town's westmost
            // street and the street you start in, clear of the side's middle where the race
            // track's gate road will cross the band (D-124, item 8)
            let (sw, se) = (c.streets[0] + 11.0, c.streets[1] - 11.0);
            assert!(g[1] >= c.half && g[3] < h0, "seed {seed}: {g:?}");
            assert!(g[0] >= sw - 0.01 && g[2] <= se + 0.01, "seed {seed}: {g:?}");
            assert!(g[2] < -30.0, "seed {seed}: near the north side's middle");
            // the showroom on it, clear of every bay's lines, the bus's and the crash yard's
            let sr = d.showroom;
            let within = |r: [f32; 4], o: [f32; 4]| {
                r[0] >= o[0] && r[1] >= o[1] && r[2] <= o[2] && r[3] <= o[3]
            };
            let meets =
                |a: [f32; 4], b: [f32; 4]| a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1];
            assert!(within(sr, g), "seed {seed}: the showroom off its ground");
            for b in lot.bays.iter().filter(|b| b.model != "rally") {
                let l = b.lines.expect("its lines");
                assert!(
                    !meets(sr, l),
                    "seed {seed}: the showroom on the {} bay",
                    b.model
                );
            }
            assert!(!meets(sr, lot.wall), "seed {seed}");
            // the pad and the terminal inside it, the pad facing out of its door (its front, +x)
            let inside = |p: [f32; 3]| p[0] > sr[0] && p[0] < sr[2] && p[2] > sr[1] && p[2] < sr[3];
            assert!(inside(d.pad) && inside(d.kiosk), "seed {seed}");
            assert!(
                (d.heading - 90.0).abs() < 0.01 && d.kiosk[0] > d.pad[0],
                "seed {seed}"
            );
            // its parts the town's last but the race track's (D-129), all of them on its ground or
            // the corner building's (D-131); its pylon and flags among the things, held there (the
            // court house's after them, D-146, are on its own plot: `north`'s kept plots' test)
            let end = c.parts.len() - c.track_parts;
            let n = end - c.last_parts;
            assert!(c.last_parts > 0, "seed {seed}");
            let k = CORNER;
            for p in &c.parts[n..end - c.court_parts] {
                let (x, z) = match p {
                    Part::Box { b, .. } => ((b[0] + b[3]) / 2.0, (b[2] + b[5]) / 2.0),
                    Part::Quad { p0, u, v, .. } => {
                        (p0[0] + (u[0] + v[0]) / 2.0, p0[2] + (u[2] + v[2]) / 2.0)
                    }
                    Part::Cyl { x, z, .. } | Part::Cone { x, z, .. } => (*x, *z),
                    Part::Rbox { c, .. } => (c[0], c[2]),
                    _ => continue,
                };
                // (or the corner building's, made last with it since D-131)
                let corner =
                    x >= k[0] - 1.0 && x <= k[2] + 1.0 && z >= k[1] - 1.0 && z <= k[3] + 1.0;
                assert!(
                    (x >= g[0] && x <= g[2] && z >= g[1] && z <= g[3]) || corner,
                    "seed {seed}: a part of the dealership's off its ground at ({x:.1}, {z:.1})"
                );
            }
            let held = |k: Thing| {
                c.things
                    .iter()
                    .filter(|t| t.kind == k)
                    .filter(|t| {
                        t.anchor.is_some_and(|a| {
                            a.x >= g[0] && a.x <= g[2] && a.z >= g[1] && a.z <= g[3]
                        })
                    })
                    .count()
            };
            let (pylons, flags) = (held(Thing::Pylon), held(Thing::Flag));
            assert!(
                pylons == 1 && flags >= 6,
                "seed {seed}: {pylons} pylons, {flags} flags"
            );
            // how far it is from where you start
            let start = Vec3::from(c.spawn).with_y(0.0);
            let door = Vec3::new(sr[2], 0.0, (sr[1] + sr[3]) / 2.0);
            let near = Vec3::new(start.x.clamp(g[0], g[2]), 0.0, start.z.clamp(g[1], g[3]));
            println!(
                "DEALERSHIP seed {seed}: its ground {g:?}, the showroom {sr:?}; from the start ({:.1}, {:.1}): its nearest corner {:.1} m, the showroom's door {:.1} m, the lot's middle {:.1} m; {} parts of its own, {pylons} pylon, {flags} flags",
                start.x,
                start.z,
                start.distance(near),
                start.distance(door),
                start.distance(Vec3::new(
                    (DEALER_LOT[0] + DEALER_LOT[2]) / 2.0,
                    0.0,
                    (DEALER_LOT[1] + DEALER_LOT[3]) / 2.0
                )),
                c.last_parts
            );
        }
    }

    #[test]
    fn the_vehicles_that_left_the_lot_have_homes() {
        // "let's move the school bus and plow and police car out of the dealership lot ... one
        // bus, one plow, some police cars surrounding a bldg / ... the beamer and the challenger
        // in the show room" (D-131); and the corner building where the lot stood
        for seed in [1987, 7, 42, 1, 2, 3, 777, 2024] {
            let c = generate(seed);
            let start = Vec3::from(c.spawn).with_y(0.0);
            let of =
                |k: HomeKind| -> Vec<&Home> { c.homes.iter().filter(|h| h.kind == k).collect() };
            let (show, bus, plow, police) = (
                of(HomeKind::Showroom),
                of(HomeKind::Bus),
                of(HomeKind::Plow),
                of(HomeKind::Police),
            );
            let sr = SHOWROOM;
            assert!(
                show.len() == 2
                    && show.iter().all(|h| h.at[0] > sr[0]
                        && h.at[0] < sr[2]
                        && h.at[2] > sr[1]
                        && h.at[2] < sr[3]),
                "seed {seed}"
            );
            assert_eq!(bus.len(), 1, "seed {seed}");
            assert_eq!(plow.len(), 1, "seed {seed}");
            let y = grow::YARD;
            assert!(
                plow[0].at[0] > y[0]
                    && plow[0].at[0] < y[2]
                    && plow[0].at[2] > y[1]
                    && plow[0].at[2] < y[3],
                "seed {seed}: the plow out of the yard"
            );
            assert!(police.len() >= 3, "seed {seed}: {} police", police.len());
            assert_eq!(police.iter().filter(|h| !h.late).count(), 1, "seed {seed}");
            // the bus at a stop's kerb: its door side to it
            let stop = c
                .raised
                .iter()
                .filter(|r| r.kind == RaisedKind::BusStop)
                .find(|r| (Vec3::from(bus[0].at).with_y(0.0) - r.face.with_y(0.0)).length() < 4.0);
            let d = |h: &Home| Vec3::from(h.at).with_y(0.0).distance(start);
            let k = CORNER;
            let door = Vec3::new(k[0], 0.0, -24.6);
            println!(
                "HOMES seed {seed}: the bus {:.1} m from the start{}, the plow {:.1} m, the police {:?} m, the showroom's two {:.1} and {:.1} m; the corner store's door {:.1} m",
                d(bus[0]),
                if stop.is_some() {
                    " at a bus stop"
                } else {
                    ", no stop clear"
                },
                d(plow[0]),
                police
                    .iter()
                    .map(|h| (d(h) * 10.0).round() / 10.0)
                    .collect::<Vec<_>>(),
                d(show[0]),
                d(show[1]),
                door.distance(start)
            );
        }
    }

    /// What in the town moves and breaks (D-102), counted for every seed the tests build: each
    /// kind, the posts and barrels that already did (D-29), what is left fixed by colour slot,
    /// and the blocks of rubble's sizes. Lifting them takes all they were made of out of the
    /// city and leaves everything else.
    #[test]
    fn things_in_the_town() {
        use std::collections::BTreeMap;
        for seed in [1987, 7, 1, 2, 3, 42, 777, 2024, 2026] {
            let mut c = generate(seed);
            let (parts, signs, glows) = (c.parts.len(), c.signs.len(), c.glow_boxes.len());
            let posts = c.posts.len();
            let lit_posts = c.posts.iter().filter(|p| p.lit.is_some()).count();
            let barrels = c.barrels.len();
            let made: usize = c
                .things
                .iter()
                .map(|t| t.made.parts.1 - t.made.parts.0)
                .sum();
            let props = take_props(&mut c);
            let mut by: BTreeMap<Thing, (usize, usize, usize)> = BTreeMap::new();
            for t in &props.things {
                let e = by.entry(t.kind).or_default();
                e.0 += 1;
                e.1 += usize::from(!t.lights.is_empty());
                e.2 += t.signs.len();
            }
            let line: Vec<String> = Thing::ALL
                .iter()
                .map(|k| {
                    let (n, lit, sg) = by.get(k).copied().unwrap_or_default();
                    let mut w = format!("{} {n}", k.name());
                    if lit > 0 {
                        w += &format!(" ({lit} lit)");
                    }
                    if sg > 0 {
                        w += &format!(" ({sg} signs)");
                    }
                    w
                })
                .collect();
            println!(
                "THINGS seed {seed}: {}; {} things of {made} parts; already moving: {posts} lamp \
                 posts ({lit_posts} lit), {barrels} barrels; parts {parts} -> {}, signs {signs} \
                 -> {}, glowing boxes {glows} -> {}",
                line.join(", "),
                props.things.len(),
                c.parts.len(),
                c.signs.len(),
                c.glow_boxes.len()
            );
            // every part of each is out of the city, and only those
            let shapes: usize = props.things.iter().map(|t| t.shapes.len()).sum();
            assert_eq!(shapes, made, "seed {seed}: a thing of something not a box");
            assert!(c.parts.len() <= parts - made);
            for k in [Thing::Board, Thing::Awning, Thing::Debris] {
                assert!(by.contains_key(&k), "seed {seed}: no {}", k.name());
            }
            if seed == 1987 {
                // what is left fixed, by colour slot
                let mut slots: BTreeMap<String, usize> = BTreeMap::new();
                for p in &c.parts {
                    let s = match p {
                        Part::Box { s, .. }
                        | Part::Rbox { s, .. }
                        | Part::Quad { s, .. }
                        | Part::Cyl { s, .. }
                        | Part::Cone { s, .. }
                        | Part::Surface { s, .. }
                        | Part::Corner { s, .. } => s,
                        Part::Gone => continue,
                    };
                    *slots.entry(s.clone()).or_default() += 1;
                }
                let mut v: Vec<_> = slots.into_iter().collect();
                v.sort_by(|a, b| b.1.cmp(&a.1));
                println!(
                    "FIXED seed {seed}: {} wrecks; parts by slot: {}",
                    c.wrecks.len(),
                    v.iter()
                        .map(|(s, n)| format!("{s} {n}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                // the rubble's blocks: their volumes
                let mut vols: Vec<f32> = props
                    .things
                    .iter()
                    .filter(|t| t.kind == Thing::Debris)
                    .map(|t| {
                        t.shapes
                            .iter()
                            .map(|s| 8.0 * s.half.x * s.half.y * s.half.z)
                            .sum()
                    })
                    .collect();
                vols.sort_by(f32::total_cmp);
                let q = |f: f32| vols[((vols.len() - 1) as f32 * f) as usize];
                println!(
                    "DEBRIS seed {seed}: {} blocks, m3: least {:.2}, quarter {:.2}, half {:.2}, \
                     three quarters {:.2}, nine tenths {:.2}, most {:.2}; all {:.0}",
                    vols.len(),
                    q(0.0),
                    q(0.25),
                    q(0.5),
                    q(0.75),
                    q(0.9),
                    q(1.0),
                    vols.iter().sum::<f32>()
                );
            }
        }
    }

    #[test]
    fn a_seed_gives_the_same_block() {
        let (a, b) = (generate(1987), generate(1987));
        assert_eq!(a.parts.len(), b.parts.len());
        assert_eq!(a.lights.len(), b.lights.len());
        // (the four by the start, and the jeep at the off-road ground's trailhead, D-54)
        assert!(a.lights.len() > 100 && !a.cars.is_empty() && a.parked.len() == 5);
    }
}
