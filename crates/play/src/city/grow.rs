//! The outskirts (D-54). Asked whether to copy the town four times or keep it as downtown and
//! add different areas round it, the owner, 2026-11-03: "town: let's grow not copy. not sure
//! about interiors yet, but create one big warehouse with an open interior".
//!
//! The ring highway's straights are 200 m longer and its corners as they were (`HW_CORNER`,
//! `HW_VERGE`), so a band 100 m wider opens between the town and the road. On its south side,
//! across Dock Road from the end of the street you start in, a fenced freight yard: one big
//! warehouse, open inside (60 by 40 m, its roof 11 m up on steel trusses, roll-up doors to
//! drive through, a loading dock with a ramp, pallet racks, skylights, lamps), containers
//! and two sheds. On its south-east and east sides, rough ground: hills, a mesa with one face
//! too steep for a car driving only its rear wheels, a creek with two fords, a mud hole, rocks,
//! and a dirt track round it all. The north and west sides are open ground for now.
//!
//! Nothing here draws from the town's random numbers: the props, the rocks and the ground's
//! roughness draw from their own.

use super::*;

/// Dock Road: its middle (z) and its width.
pub const DOCK_ROAD: (f32, f32) = (-158.0, 14.0);
/// The freight yard's fence (x0, z0, x1, z1).
pub const YARD: [f32; 4] = [-106.0, -266.0, 24.0, -170.0];
/// Where the warehouse stood in the freight yard until D-140 (x0, z0, x1, z1): its ground is the
/// yard's paving now, and the yard's loose things by its dock and court stand where they did.
const WAREHOUSE: [f32; 4] = [-100.0, -226.0, -40.0, -186.0];
/// The factory (D-140; the owner, 2026-11-10: "move the factory, warehouse, car lot dealership and
/// auto shop all that same area / the factory needs to be big and used for building other
/// contraptions"): the Kessler Freight warehouse moved from the freight yard to the north district,
/// east of the street that runs north from the town's east main street, and grown from 60 by 40 m
/// to `FACTORY` (its outer walls, x0, z0, x1, z1), the same building made longer and deeper, its
/// racks at its west end and the rest of its floor clear; its walls' thickness.
pub const FACTORY: [f32; 4] = [62.0, 195.0, 162.0, 243.0];
const WH_WALL: f32 = 0.5;
/// Its big doors' height (the warehouse's were 5.5 m), and the doors' openings: two to the north,
/// one east and one south to drive through (along the wall from its x0 or z0, from and to).
const DOOR_HIGH: f32 = 6.0;
const DOORS_N: [[f32; 2]; 2] = [[28.0, 38.0], [62.0, 72.0]];
const DOOR_E: f32 = 8.0;
const DOOR_S: [f32; 2] = [50.0, 58.0];
/// The loading dock along its south wall (from and to along it) and its three doors' middles: a
/// truck backs up to it across the court south of it, between the court's lines.
const DOCK_RUN: [f32; 2] = [4.0, 32.0];
const DOCK_DOORS: [f32; 3] = [10.0, 18.0, 26.0];
/// The court before the dock: how deep (m), its lines (from and to along the wall, every so far).
const COURT: f32 = 26.0;
/// The walls' top, the roof deck's underside; the trusses' bottom chords' underside.
pub const DECK: f32 = 11.0;
pub const TRUSS_FOOT: f32 = 8.6;
/// The loading dock's platform height.
pub const DOCK: f32 = 1.2;
/// The off-road ground: two rectangles (x0, z0, x1, z1), cut round by the highway's corner.
pub const OFFROAD: [[f32; 4]; 2] = [[60.0, -266.0, 266.0, -150.0], [150.0, -150.0, 266.0, 30.0]];
/// How far inside the highway's corner (its inner edge) the off-road ground keeps.
const CORNER_KEEP: f32 = 6.0;
/// The off-road ground's cells, metres.
const CELL: f32 = 2.0;
/// Its level away from the hills and the edges (it rises from the town's ground over
/// `EDGE` m), so the creek can be cut down into it.
const BASE: f32 = 1.6;
const EDGE: f32 = 14.0;
/// Where the off-road ground meets the flat: a hair over it.
const LIP: f32 = 0.03;

/// The off-road ground's surfaces and their grip: the friction of the ground's body, which
/// Jolt combines with a tyre's own as the square root of the two (the town's ground is 0.9,
/// its kerbs and buildings 0.8). Packed earth, dry grass, the track's loose dirt, mud; and the
/// race track's gravel beyond its outer edge, as loose as that dirt (D-129: its grass is the
/// dry grass).
pub const GRIPS: [(&str, f32); 5] = [
    ("earth", 0.7),
    ("grass", 0.55),
    ("loose", 0.45),
    ("mud", 0.12),
    ("gravel", 0.45),
];

/// The grip of an off-road surface named `slot`, if it is one.
pub fn grip(slot: &str) -> Option<f32> {
    GRIPS.iter().find(|g| g.0 == slot).map(|g| g.1)
}

/// The mesa: its flat top (x0, z0, x1, z1), how far it stands over the ground's level, and
/// the slope of each side (rise over run: north, south, west, east). The north face is the
/// steep climb (27 degrees); the track runs over it, up the south side and down the face.
const MESA: [f32; 4] = [215.0, -110.0, 250.0, -70.0];
const MESA_UP: f32 = 8.5;
const MESA_SLOPES: [f32; 4] = [0.51, 0.25, 0.25, 0.7];
/// The hills: middle (x, z), height, radius (a smooth bump: its steepest 1.875 h / r).
const HILLS: [(f32, f32, f32, f32); 6] = [
    (110.0, -240.0, 7.0, 40.0),
    (200.0, -215.0, 10.0, 45.0),
    (232.0, 2.0, 6.0, 35.0),
    (140.0, -170.0, 3.0, 15.0),
    (88.0, -172.0, 2.5, 12.0),
    (255.0, -150.0, 3.0, 12.0),
];
/// The creek: its middle line, its bed's half width and height, its banks' slope (gentler at
/// the fords, within `FORD_REACH` m of one).
const CREEK: [[f32; 2]; 8] = [
    [176.0, 30.0],
    [174.0, -40.0],
    [180.0, -100.0],
    [178.0, -140.0],
    [150.0, -185.0],
    [110.0, -200.0],
    [75.0, -205.0],
    [58.0, -206.0],
];
const CREEK_HALF: f32 = 3.0;
const CREEK_BED: f32 = 0.25;
const CREEK_BANK: f32 = 0.5;
const FORD_BANK: f32 = 0.18;
const FORD_REACH: f32 = 9.0;
/// The water's top over the bed.
const WATER: f32 = 0.3;
/// The fords: the first's bed is mud, the second's gravel.
const FORDS: [[f32; 2]; 2] = [[106.0, -201.5], [175.5, 13.0]];
/// The mud hole on the track: middle, flat bottom's radius, depth under the ground's level,
/// its sides' slope.
const WALLOW: ([f32; 2], f32, f32, f32) = ([167.0, -250.0], 3.0, 1.4, 0.3);
/// The track: a loop through the trailheads (the town's streets end at its edge), 6 m wide.
const TRACK: [[f32; 2]; 21] = [
    [123.0, -150.0],
    [130.0, -172.0],
    [112.0, -192.0],
    [100.0, -215.0],
    [112.0, -245.0],
    [150.0, -255.0],
    [185.0, -248.0],
    [215.0, -232.0],
    [238.0, -195.0],
    [240.0, -160.0],
    [232.0, -125.0],
    [232.0, -95.0],
    [232.0, -62.0],
    [228.0, -30.0],
    [215.0, 5.0],
    [190.0, 18.0],
    [160.0, 8.0],
    [158.0, -41.0],
    [160.0, -123.0],
    [158.0, -156.0],
    [135.0, -160.0],
];
const TRACK_HALF: f32 = 3.0;
/// The rock garden on the track below the mesa's steep face: rocks in the way, low enough
/// for a jeep to cross, not a low car.
const ROCK_GARDEN: ([f32; 2], [f32; 2]) = ([231.0, -48.0], [226.0, -22.0]);

/// A door a car drives through: its middle on the floor, the way through it (outward), its
/// width and height.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct Door {
    pub at: Vec3,
    pub out: Vec3,
    pub wide: f32,
    pub high: f32,
}

/// The off-road ground's heights on its grid, for the game and the tests: `h[j * (nx + 1) +
/// i]` at (x0 + i cell, z0 + j cell); a cell is ground where `cells[j * nx + i]`.
#[derive(Clone, Debug, Default)]
pub struct Ground {
    pub x0: f32,
    pub z0: f32,
    pub cell: f32,
    pub nx: usize,
    pub nz: usize,
    pub h: Vec<f32>,
    pub cells: Vec<bool>,
}

impl Ground {
    /// The ground's height at (x, z) as it collides (its triangles), if it is off-road ground.
    pub fn height(&self, x: f32, z: f32) -> Option<f32> {
        let (fx, fz) = ((x - self.x0) / self.cell, (z - self.z0) / self.cell);
        if fx < 0.0 || fz < 0.0 {
            return None;
        }
        let (i, j) = (fx.floor() as usize, fz.floor() as usize);
        if i >= self.nx || j >= self.nz || !self.cells[j * self.nx + i] {
            return None;
        }
        let (u, w) = (fx - i as f32, fz - j as f32);
        let at = |a: usize, b: usize| self.h[(j + b) * (self.nx + 1) + i + a];
        // (split along (i, j)-(i+1, j+1), as drawn)
        Some(if w >= u {
            at(0, 0) + (at(0, 1) - at(0, 0)) * w + (at(1, 1) - at(0, 1)) * u
        } else {
            at(0, 0) + (at(1, 0) - at(0, 0)) * u + (at(1, 1) - at(1, 0)) * w
        })
    }
}

/// The outskirts, for the game and its tests.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct Outskirts {
    /// The factory's outer walls (D-140: the warehouse moved and grown), its doorways and the
    /// doors hung in them, which hold for the building (D-124's eleventh answer; the owner: "doors
    /// should hold for the actual building, not necessarily factory grounds"): each a gate's two
    /// leaves (`play::track`), shut until E opens them.
    pub factory: [f32; 4],
    pub doors: Vec<Door>,
    pub gates: Vec<Gate>,
    /// The track (x, z), a loop: up the mesa's gentle south side, down its steep north face
    /// (the other way round, the face is the climb).
    pub track: Vec<[f32; 2]>,
    /// The steep climb up the mesa's north face, and the gentle one up its south side: each
    /// one's foot and top, on the ground.
    pub climb: (Vec3, Vec3),
    pub gentle: (Vec3, Vec3),
    /// The mud hole's middle.
    pub wallow: [f32; 2],
    /// The trailhead the jeep parks at.
    pub trailhead: Vec3,
    pub ground: Ground,
}

/// A loose thing to make that moves, asleep until touched (D-127: a thing file by name, its
/// origin at `at`, turned `yaw` about the vertical, `dims` set over the file's).
#[derive(Clone, Debug)]
pub struct Loose {
    pub file: &'static str,
    pub at: Vec3,
    pub yaw: f32,
    pub dims: Vec<(&'static str, f32)>,
}

fn smoother(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * u * (u * (6.0 * u - 15.0) + 10.0)
}

/// How far (x, z) is from the line through `pts` (closed into a loop if `ring`).
fn line_dist(pts: &[[f32; 2]], ring: bool, x: f32, z: f32) -> f32 {
    let n = pts.len();
    let segs = if ring { n } else { n - 1 };
    (0..segs)
        .map(|k| {
            let (a, b) = (pts[k], pts[(k + 1) % n]);
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let l2 = dx * dx + dz * dz;
            let t = (((x - a[0]) * dx + (z - a[1]) * dz) / l2).clamp(0.0, 1.0);
            ((x - a[0] - t * dx).powi(2) + (z - a[1] - t * dz).powi(2)).sqrt()
        })
        .fold(f32::MAX, f32::min)
}

/// Smooth noise in [-1, 1] at (x, z), `scale` m across a bump, from `seed`.
fn noise(seed: u32, x: f32, z: f32, scale: f32) -> f32 {
    let (fx, fz) = (x / scale, z / scale);
    let (ix, iz) = (fx.floor(), fz.floor());
    let hash = |a: f32, b: f32| -> f32 {
        let mut h = (a as i32 as u32).wrapping_mul(0x8DA6_B343)
            ^ (b as i32 as u32).wrapping_mul(0xD816_3841)
            ^ seed.wrapping_mul(0x9E37_79B9);
        h ^= h >> 13;
        h = h.wrapping_mul(0x5BD1_E995);
        h ^= h >> 15;
        h as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (sx, sz) = (s(fx - ix), s(fz - iz));
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    lerp(
        lerp(hash(ix, iz), hash(ix + 1.0, iz), sx),
        lerp(hash(ix, iz + 1.0), hash(ix + 1.0, iz + 1.0), sx),
        sz,
    )
}

/// How far inside the off-road ground (x, z) is (negative: outside), `corner` the highway's
/// south-east corner's middle and `r_in` its inner edge's radius: from the outline of its two
/// rectangles together (an L; the seam between them is no edge).
fn inside(x: f32, z: f32, corner: [f32; 2], r_in: f32) -> f32 {
    let [a, b] = OFFROAD;
    let outline = [
        [a[0], a[1]],
        [a[2], a[1]],
        [b[2], b[3]],
        [b[0], b[3]],
        [b[0], a[3]],
        [a[0], a[3]],
    ];
    let edge = line_dist(&outline, true, x, z);
    let within = |r: &[f32; 4]| x >= r[0] && x <= r[2] && z >= r[1] && z <= r[3];
    let d = if within(&a) || within(&b) {
        edge
    } else {
        -edge
    };
    if x > corner[0] && z < corner[1] {
        let r = ((x - corner[0]).powi(2) + (z - corner[1]).powi(2)).sqrt();
        d.min(r_in - CORNER_KEEP - r)
    } else {
        d
    }
}

/// The off-road ground's height at (x, z), before its edge comes down to the flat: its level,
/// the hills and the mesa, rough off the track, the creek and the mud hole cut down into it.
fn shape(seed: u32, x: f32, z: f32) -> f32 {
    let mut h = BASE;
    for &(hx, hz, up, r) in &HILLS {
        let d = ((x - hx).powi(2) + (z - hz).powi(2)).sqrt();
        h += up * smoother(1.0 - d / r);
    }
    // the mesa: its top, and each side falling away at its own slope
    let [mx0, mz0, mx1, mz1] = MESA;
    let [sn, ss, sw, se] = MESA_SLOPES;
    let fall = (sn * (z - mz1).max(0.0))
        .max(ss * (mz0 - z).max(0.0))
        .max(sw * (mx0 - x).max(0.0))
        .max(se * (x - mx1).max(0.0));
    let on_mesa = fall < MESA_UP;
    h = h.max(BASE + MESA_UP - fall);
    // rough, but smooth on the track and on the mesa's faces (their slopes are measured)
    let track = line_dist(&TRACK, true, x, z);
    let smooth_way = smoother((track - TRACK_HALF) / 4.0);
    let rough = 0.32 * noise(seed, x, z, 7.0) + 0.12 * noise(seed ^ 0x55, x, z, 2.6);
    let ruts = 0.05 * noise(seed ^ 0x77, x, z, 1.8);
    h += if on_mesa {
        ruts
    } else {
        ruts + rough.max(-0.2) * smooth_way
    };
    // the creek cut down into it, and the mud hole
    let dc = line_dist(&CREEK, false, x, z);
    let ford = FORDS
        .iter()
        .map(|f| ((x - f[0]).powi(2) + (z - f[1]).powi(2)).sqrt())
        .fold(f32::MAX, f32::min);
    let bank = FORD_BANK + (CREEK_BANK - FORD_BANK) * smoother((ford - FORD_REACH) / 6.0);
    h = h.min(CREEK_BED + (dc - CREEK_HALF).max(0.0) * bank);
    let (wc, wr, wd, ws) = WALLOW;
    let dw = ((x - wc[0]).powi(2) + (z - wc[1]).powi(2)).sqrt();
    h = h.min(BASE - wd + (dw - wr).max(0.0) * ws);
    h
}

impl Gen {
    /// Where the town's streets run on out to the highway: (side, place along its axis). The
    /// outskirts stop some: on the south side the first and third run on (the second ends at
    /// Dock Road, the fourth at the off-road ground), on the east the two north of it.
    pub(super) fn mouths(&self, streets: &[f32]) -> Vec<(usize, f32)> {
        let mut out = Vec::new();
        for k in 0..4 {
            for (i, &sv) in streets.iter().enumerate() {
                let runs = !self.insides
                    || match k {
                        0 => i >= 2,
                        // (the north side's two main streets run on under the highway's bridge
                        // to the pits; the outer two end at the north district, D-140)
                        1 => i == 1 || i == 2,
                        3 => i == 0 || i == 2,
                        _ => true,
                    };
                if runs {
                    out.push((k, sv));
                }
            }
        }
        out
    }

    /// Whether side `k` of the band round the town is the outskirts' (which lay their own
    /// ground there).
    pub(super) fn outskirts_side(&self, k: usize) -> bool {
        self.insides && (k == 0 || k == 3)
    }

    /// Flat ground `s` at `y` over the rectangle `r` (x0, z0, x1, z1) but for the `holes`.
    pub(super) fn flat_but(&mut self, r: [f32; 4], holes: &[[f32; 4]], y: f32, s: &str) {
        let mut xs = vec![r[0], r[2]];
        let mut zs = vec![r[1], r[3]];
        for h in holes {
            for x in [h[0], h[2]] {
                if x > r[0] && x < r[2] {
                    xs.push(x);
                }
            }
            for z in [h[1], h[3]] {
                if z > r[1] && z < r[3] {
                    zs.push(z);
                }
            }
        }
        xs.sort_by(f32::total_cmp);
        zs.sort_by(f32::total_cmp);
        xs.dedup();
        zs.dedup();
        for zw in zs.windows(2) {
            // a row's open cells, joined along x
            let mut run: Option<(f32, f32)> = None;
            for xw in xs.windows(2) {
                let (cx, cz) = ((xw[0] + xw[1]) / 2.0, (zw[0] + zw[1]) / 2.0);
                let open = !holes
                    .iter()
                    .any(|h| cx > h[0] && cx < h[2] && cz > h[1] && cz < h[3]);
                run = match (run, open) {
                    (Some((a, _)), true) => Some((a, xw[1])),
                    (None, true) => Some((xw[0], xw[1])),
                    (Some((a, b)), false) => {
                        self.flat(a, zw[0], b, zw[1], y, s, 3.0);
                        None
                    }
                    (None, false) => None,
                };
            }
            if let Some((a, b)) = run {
                self.flat(a, zw[0], b, zw[1], y, s, 3.0);
            }
        }
    }

    /// Dashes down the middle of a road from `a` to `b` (on the ground), and edge lines
    /// `half` m out either side.
    fn road_lines(&mut self, a: Vec3, b: Vec3, half: f32) {
        let u = (b - a).normalize_or_zero();
        let len = (b - a).length();
        let side = Vec3::new(-u.z, 0.0, u.x);
        let mut s = 2.0;
        while s + 3.0 < len - 2.0 {
            let p = a + u * s;
            let q = a + u * (s + 3.0);
            let (lo, hi) = (p.min(q) - side.abs() * 0.08, p.max(q) + side.abs() * 0.08);
            self.flat(lo.x, lo.z, hi.x, hi.z, 0.03, "paint", 9.0);
            s += 6.0;
        }
        for o in [-half, half] {
            let (p, q) = (a + side * o, b + side * o);
            let (lo, hi) = (p.min(q) - side.abs() * 0.07, p.max(q) + side.abs() * 0.07);
            self.flat(lo.x, lo.z, hi.x, hi.z, 0.03, "stripe", 9.0);
        }
    }

    /// The outskirts, round a town `half` m from its middle to its outer streets' far edge
    /// (`streets`, `st` m wide), inside a highway whose inner edge is `h0` m out.
    pub(super) fn outskirts(&mut self, half: f32, streets: &[f32], st: f32, h0: f32) {
        let town = half + 50.0;
        let sv = |i: usize| streets[i];
        let road = |x: f32| [x - st / 2.0, -h0, x + st / 2.0, -half];
        let (dz, dw) = DOCK_ROAD;
        let dock_road = [
            sv(0) - st / 2.0,
            dz - dw / 2.0,
            sv(2) + st / 2.0,
            dz + dw / 2.0,
        ];
        // the band's ground on the outskirts' sides: dirt where nothing else is laid
        let zones = [
            OFFROAD[0],
            OFFROAD[1],
            YARD,
            dock_road,
            road(sv(0)),
            road(sv(2)),
            // (the second street to Dock Road, the fourth to the off-road ground)
            [sv(1) - st / 2.0, dz, sv(1) + st / 2.0, -half],
            [sv(3) - st / 2.0, OFFROAD[0][3], sv(3) + st / 2.0, -half],
            // the east side's streets, to the off-road ground and on to the highway
            [half, sv(0) - st / 2.0, OFFROAD[1][0], sv(0) + st / 2.0],
            [half, sv(1) - st / 2.0, OFFROAD[1][0], sv(1) + st / 2.0],
            [half, sv(2) - st / 2.0, h0, sv(2) + st / 2.0],
            [half, sv(3) - st / 2.0, h0, sv(3) + st / 2.0],
        ];
        self.flat_but([-half, -town, town, -half], &zones, 0.02, "dirt");
        self.flat_but([half, -half, town, half], &zones, 0.02, "dirt");
        // Dock Road, from the first street to the third
        self.flat(
            dock_road[0],
            dock_road[1],
            dock_road[2],
            dock_road[3],
            0.02,
            "asphalt",
            3.0,
        );
        self.road_lines(
            Vec3::new(sv(0) + st / 2.0, 0.0, dz),
            Vec3::new(sv(2) - st / 2.0, 0.0, dz),
            dw / 2.0 - 1.0,
        );
        // the second street's last stretch to it, a line where it stops
        self.flat(
            sv(1) - st / 2.0 + 1.0,
            dz + dw / 2.0 + 0.5,
            sv(1) + st / 2.0 - 1.0,
            dz + dw / 2.0 + 1.0,
            0.03,
            "stripe",
            9.0,
        );
        self.freight_yard();
        self.offroad(streets, st);
    }

    // ------------------------------------------------------------ the freight yard
    /// A chain-link fence from `a` to `b` (on the ground, along x or z), with `gaps` (from,
    /// to along it) left open: posts every 3 m, top and bottom rails, wires between. Its posts
    /// at `a` and `b` stand a centimetre inside another fence's there when it `meets` one
    /// (two posts in one place fight for their faces, D-94).
    fn fence(&mut self, a: Vec3, b: Vec3, gaps: &[[f32; 2]], meets: bool) {
        let along_x = (b.x - a.x).abs() > (b.z - a.z).abs();
        let (s0, s1) = if along_x { (a.x, b.x) } else { (a.z, b.z) };
        let c = if along_x { a.z } else { a.x };
        let (lo, hi) = (s0.min(s1), s0.max(s1));
        let mut runs = vec![lo];
        for g in gaps {
            runs.push(g[0]);
            runs.push(g[1]);
        }
        runs.push(hi);
        let put = |g: &mut Gen, p0: f32, p1: f32, y0: f32, y1: f32, w: f32, s: &str| {
            if along_x {
                g.bx(p0, y0, c - w, p1, y1, c + w, s, 3.0);
            } else {
                g.bx(c - w, y0, p0, c + w, y1, p1, s, 3.0);
            }
        };
        for run in runs.chunks(2) {
            let (p0, p1) = (run[0], run[1]);
            if p1 - p0 < 0.5 {
                continue;
            }
            let n = ((p1 - p0) / 3.0).ceil().max(1.0) as usize;
            for i in 0..=n {
                let p = p0 + (p1 - p0) * i as f32 / n as f32;
                let w = if i == 0 || i == n { 0.07 } else { 0.035 };
                let corner = meets && ((i == 0 && p0 == lo) || (i == n && p1 == hi));
                if corner {
                    put(
                        self,
                        p - w + 0.01,
                        p + w - 0.01,
                        0.0,
                        2.19,
                        w - 0.01,
                        "metal",
                    );
                } else {
                    put(self, p - w, p + w, 0.0, 2.2, w, "metal");
                }
            }
            put(self, p0, p1, 2.08, 2.14, 0.025, "metal");
            put(self, p0, p1, 0.06, 0.1, 0.02, "metal");
            for k in 1..6 {
                let y = 0.1 + k as f32 * 0.33;
                put(self, p0, p1, y, y + 0.015, 0.008, "metal");
            }
        }
    }

    /// A shipping container, `long` m long (12.19 or 6.06), along x or z, standing on `y`.
    fn container(&mut self, x: f32, z: f32, y: f32, long: f32, along_x: bool, s: &str) {
        let (hl, hw, h) = (long / 2.0, 1.22, 2.59);
        let (hx, hz) = if along_x { (hl, hw) } else { (hw, hl) };
        self.bx(x - hx, y, z - hz, x + hx, y + h, z + hz, s, 3.0);
        // its ribs down each long side (drawn only), and its doors' frame at one end
        let ribs = long as usize;
        for i in 1..ribs {
            let a = -hl + long * i as f32 / ribs as f32;
            for side in [-1.0f32, 1.0] {
                let (p0, u, n) = if along_x {
                    (
                        [x + a - 0.05, y + 0.12, z + side * (hw + 0.02)],
                        [0.1, 0.0, 0.0],
                        [0.0, 0.0, side],
                    )
                } else {
                    (
                        [x + side * (hw + 0.02), y + 0.12, z + a - 0.05],
                        [0.0, 0.0, 0.1],
                        [side, 0.0, 0.0],
                    )
                };
                self.facing(p0, u, [0.0, h - 0.24, 0.0], n, "metal", 3.0);
            }
        }
        let (ex, ez) = if along_x { (x + hl, z) } else { (x, z + hl) };
        let (u, n) = if along_x {
            ([0.0, 0.0, hw - 0.1], [1.0, 0.0, 0.0])
        } else {
            ([-(hw - 0.1), 0.0, 0.0], [0.0, 0.0, 1.0])
        };
        self.facing(
            [ex + n[0] * 0.02 - u[0], y + 0.15, ez + n[2] * 0.02 - u[2]],
            [u[0] * 2.0, 0.0, u[2] * 2.0],
            [0.0, h - 0.3, 0.0],
            n,
            "metal",
            3.0,
        );
    }

    /// A small shed (x0, z0, x1, z1), solid, `h` m to its eaves, its ridge along x, a door on
    /// its north side.
    fn shed(&mut self, r: [f32; 4], h: f32) {
        let [x0, z0, x1, z1] = r;
        self.solid(x0, 0.0, z0, x1, h, z1, "shopwall", false);
        let zm = (z0 + z1) / 2.0;
        let rise = 1.0f32;
        let run = (z1 - z0) / 2.0 + 0.3;
        let pitch = rise.atan2(run);
        for (side, zc) in [(-1.0f32, zm - run / 2.0), (1.0, zm + run / 2.0)] {
            let q = Quat::from_rotation_x(side * pitch);
            // (the north one a centimetre shorter each end: where the two meet at the ridge
            // their ends lay in one plane, D-94)
            let over = if side > 0.0 { 0.29 } else { 0.3 };
            self.rbox(
                Vec3::new((x0 + x1) / 2.0, h + rise / 2.0, zc),
                [(x1 - x0) / 2.0 + over, 0.06, run.hypot(rise) / 2.0],
                q,
                "roof",
            );
        }
        // the gables, drawn from both sides (the page draws one side of each face: from
        // outside the east one was not there, D-94)
        for x in [x0 + 0.05, x1 - 0.05] {
            self.c.parts.push(Part::Surface {
                v: vec![[x, h, z0], [x, h, z1], [x, h + rise, zm]],
                t: vec![[0, 1, 2], [0, 2, 1]],
                lift: 0.0,
                s: "shopwall".into(),
            });
        }
        self.c.parts.push(Part::Quad {
            p0: [(x0 + x1) / 2.0 - 0.6, 0.02, z1 + 0.02],
            u: [1.2, 0.0, 0.0],
            v: [0.0, 2.1, 0.0],
            n: [0.0, 0.0, 1.0],
            s: "metal".into(),
            cell: 3.0,
        });
    }

    /// A lamp on a pole, `y` m up, lighting down; a post a car knocks down, as the town's
    /// street lamps' (D-29; the owner, 2026-11-03: "it seems like some lamp posts arent
    /// breakable by cars, i think they all should be").
    fn pole_lamp(&mut self, x: f32, z: f32, y: f32, color: &str, i: f32, r: f32) {
        let start = self.mark();
        self.place(
            "yard-lamp",
            Vec3::new(x, 0.0, z),
            Quat::IDENTITY,
            &[("height", y)],
            None,
            Some((STEADY, "#ffe4b8")),
        );
        self.light(
            x,
            y - 0.2,
            z,
            color,
            i,
            r,
            STEADY,
            Lo {
                dir: Some([0.0, -1.0, 0.0]),
                co: 0.2,
                ci: 0.7,
                halo: Some(5.0),
                ..Lo::default()
            },
        );
        let made = self.marked(start);
        self.c.posts.push(PostMark {
            file: "yard-lamp",
            base: Vec3::new(x, 0.0, z),
            head: Vec3::new(x, y, z),
            lit: Some(STEADY),
            head2: None,
            made,
        });
    }

    /// A wedge, solid as drawn: its foot's middle `foot` on the ground, rising `rise` m over
    /// `len` m along `way` to its top, `wide` m across; concrete.
    fn wedge(&mut self, foot: Vec3, way: Vec3, len: f32, wide: f32, rise: f32, y0: f32) {
        let side = Vec3::new(-way.z, 0.0, way.x) * (wide / 2.0);
        let base = Vec3::Y * y0;
        let top = foot + way * len;
        let up = Vec3::Y * (y0 + rise);
        let (fl, fr) = (foot - side + base, foot + side + base);
        let (tl, tr) = (top - side + up, top + side + up);
        let (bl, br) = (top - side + base, top + side + base);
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
        let mid = (fl + fr + tl + tr + bl + br) / 6.0;
        let out = |a: Vec3, b: Vec3, c: Vec3| {
            if (b - a).cross(c - a).dot(a - mid) < 0.0 {
                [a, c, b]
            } else {
                [a, b, c]
            }
        };
        let tris = [
            out(fl, fr, tr),
            out(fl, tr, tl),
            out(fl, tl, bl),
            out(fr, br, tr),
            out(bl, tl, tr),
            out(bl, tr, br),
        ];
        let v: Vec<[f32; 3]> = tris.iter().flatten().map(|p| (*p).into()).collect();
        let t: Vec<[u32; 3]> = (0..tris.len() as u32)
            .map(|i| [3 * i, 3 * i + 1, 3 * i + 2])
            .collect();
        self.c.parts.push(Part::Surface {
            v,
            t,
            lift: 0.0,
            s: "concrete".into(),
        });
    }

    /// The freight yard: the fence round it with its two gates, its paving, the warehouse,
    /// containers, two sheds, lamps, and pallets, crates, cartons and drums about.
    fn freight_yard(&mut self) {
        let [yx0, yz0, yx1, yz1] = YARD;
        let [_, wz0, _, _] = WAREHOUSE;
        let mut r = Rng(self.c.seed ^ 0x0F12_E1A7);
        // the paving, where the warehouse stood too (it moved north as the factory, D-140)
        self.flat(yx0, yz0, yx1, yz1, 0.02, "lot", 3.0);
        // the fence: the north gate faces the end of the street you start in, the east gate
        // opens onto the third street by the truck court
        let gate_n = [-50.0, -32.0];
        let gate_e = [-252.0, -236.0];
        self.fence(
            Vec3::new(yx0, 0.0, yz1),
            Vec3::new(yx1, 0.0, yz1),
            &[gate_n],
            false,
        );
        self.fence(
            Vec3::new(yx0, 0.0, yz0),
            Vec3::new(yx1, 0.0, yz0),
            &[],
            false,
        );
        self.fence(
            Vec3::new(yx0, 0.0, yz0),
            Vec3::new(yx0, 0.0, yz1),
            &[],
            true,
        );
        self.fence(
            Vec3::new(yx1, 0.0, yz0),
            Vec3::new(yx1, 0.0, yz1),
            &[gate_e],
            true,
        );
        // the gates' lines on the ground
        self.flat(
            gate_n[0],
            yz1 - 0.3,
            gate_n[1],
            yz1 + 0.3,
            0.03,
            "hazard",
            9.0,
        );
        self.flat(
            yx1 - 0.3,
            gate_e[0],
            yx1 + 0.3,
            gate_e[1],
            0.03,
            "hazard",
            9.0,
        );
        // (the warehouse, moved north and grown into the factory, made here in the town's list as
        // it was, D-140)
        self.factory();
        // containers, east of the warehouse: three rows along z, some stacked
        let colours = ["cont0", "cont1", "cont2", "cont3", "cont4"];
        for (row, x) in [-24.0f32, -8.0, 9.0].into_iter().enumerate() {
            let mut z = yz0 + 9.0;
            while z < yz1 - 30.0 {
                let long = if r.next() < 0.7 { 12.19 } else { 6.06 };
                let zc = z + long / 2.0;
                let s = colours[(r.next() * 5.0) as usize % 5];
                self.container(x, zc, 0.0, long, false, s);
                if r.next() < 0.45 {
                    let s2 = colours[(r.next() * 5.0) as usize % 5];
                    self.container(x, zc, 2.59, long, false, s2);
                    if row == 1 && r.next() < 0.4 {
                        let s3 = colours[(r.next() * 5.0) as usize % 5];
                        self.container(x, zc, 5.18, long, false, s3);
                    }
                }
                z += long + 1.2 + (r.next() as f32) * 3.0;
            }
        }
        // two sheds by the north gate, and drums
        self.shed([4.0, yz1 - 16.0, 18.0, yz1 - 6.0], 4.2);
        self.shed([-20.0, yz1 - 14.0, -10.0, yz1 - 6.0], 3.6);
        // lamps over the court, the containers and the gate
        self.pole_lamp(-70.0, wz0 - 26.0, 10.0, "#ffb060", 2.0, 30.0);
        self.pole_lamp(-1.0, -214.0, 10.0, "#ffb060", 1.8, 28.0);
        self.pole_lamp(-28.0, yz1 - 8.0, 9.0, "#ffd0a0", 1.6, 24.0);
        // drums by the dock's ramp, a few crates and pallets about the court
        for k in 0..6 {
            let (x, z) = (
                -56.0 + (k % 3) as f32 * 0.7,
                wz0 - 6.5 - (k / 3) as f32 * 0.7,
            );
            self.c.loose.push(Loose {
                file: "drum",
                at: Vec3::new(x, 0.45, z),
                yaw: 0.0,
                dims: Vec::new(),
            });
        }
        for k in 0..5 {
            let x = -30.0 - (r.next() as f32) * 30.0;
            let z = wz0 - 12.0 - (r.next() as f32) * 20.0;
            let yaw = (r.next() as f32) * 6.28;
            self.pallet_load(Vec3::new(x, 0.0, z), yaw, k % 2, &mut r);
        }
    }

    /// A pallet on the floor or a shelf at `at` (its underside's middle), turned `yaw`, with
    /// a load: 0 none, 1 a crate, 2 cartons.
    fn pallet_load(&mut self, at: Vec3, yaw: f32, load: u32, r: &mut Rng) {
        // (the pallet's half thickness, `things/pallet.toml`)
        let ph = 0.072;
        self.c.loose.push(Loose {
            file: "pallet",
            at: at + Vec3::Y * (ph + 0.002),
            yaw,
            dims: Vec::new(),
        });
        let top = at.y + 2.0 * ph + 0.004;
        match load {
            1 => {
                let h = 0.35 + (r.next() as f32) * 0.15;
                self.c.loose.push(Loose {
                    file: "yard-crate",
                    at: Vec3::new(at.x, top + h + 0.002, at.z),
                    yaw,
                    dims: vec![("height", 2.0 * h)],
                });
            }
            2 => {
                // (a bundle of cartons, wrapped together)
                self.c.loose.push(Loose {
                    file: "carton",
                    at: Vec3::new(at.x, top + 0.45 + 0.002, at.z),
                    yaw,
                    dims: Vec::new(),
                });
            }
            _ => {}
        }
    }

    /// The factory (D-140), the Kessler Freight warehouse moved and grown: walls half a metre
    /// thick to the roof deck (concrete to 3 m, cladding over), big doors (two north, one east, one
    /// south to drive through) and the loading dock's three, each hung with two steel leaves that
    /// hold shut (`factory_door`), a loading dock along the south wall (outside and in, with a ramp
    /// each) before a court a truck backs across, trusses every 7.5 m, purlins, skylights, columns,
    /// pallet racks along the west wall and the rest of the floor clear, lamps, a name over the
    /// north doors. Everything is placed from its walls (the warehouse's numbers were written
    /// where it stood: the same building, its walls set further apart).
    fn factory(&mut self) {
        let [x0, z0, x1, z1] = FACTORY;
        let w = WH_WALL;
        let mut r = Rng(self.c.seed ^ 0x3A4E_0D11);
        let door_h = DOOR_HIGH;
        let doors_n = DOORS_N.map(|[a, b]| [x0 + a, x0 + b]);
        let zm = (z0 + z1) / 2.0;
        let door_e = [zm - DOOR_E / 2.0, zm + DOOR_E / 2.0];
        let door_s = [x0 + DOOR_S[0], x0 + DOOR_S[1]];
        let dock = [x0 + DOCK_RUN[0], x0 + DOCK_RUN[1]];
        let dock_doors = DOCK_DOORS.map(|d| x0 + d);
        let dd = [DOCK, DOCK + 3.2];
        // its ground: paved round it, the court before the dock to the town's last street (where
        // the street that ran north on its west side now turns in), out to the junk yard's plot
        // (as the dealership's, a centimetre over the band's verge, `lot::PAVE`)
        let court = z0 - COURT;
        self.flat_but(
            // (from past the crossing at the town's last street's corner)
            [x0 - 6.0, self.c.half + 3.0, x1 + 6.0, z1 + 6.0],
            &[[x0, z0, x1, z1]],
            lot::PAVE,
            "lot",
        );
        // the court's lines: bays backing onto the dock
        for k in 0..4 {
            let x = dock[0] + 2.0 + k as f32 * 8.0;
            self.flat(
                x - 0.07,
                court + 4.0,
                x + 0.07,
                z0 - 5.0,
                lot::PAVE + 0.01,
                "stripe",
                9.0,
            );
        }
        let wall = |g: &mut Gen, along_x: bool, a: [f32; 2], c: [f32; 2], holes: &[[f32; 4]]| {
            let hs: Vec<([f32; 4], bool)> = holes.iter().map(|h| (*h, false)).collect();
            g.wall(along_x, a, c, [0.0, 3.0], &hs, "concrete");
            g.wall(along_x, a, c, [3.0, DECK], &hs, "cladding");
        };
        // (the warehouse's two doors for people are gone: every way in shuts, D-124's eleventh
        // answer)
        let north: Vec<[f32; 4]> = doors_n.iter().map(|d| [d[0], d[1], 0.0, door_h]).collect();
        wall(self, true, [x0, x1], [z1 - w, z1], &north);
        let mut south: Vec<[f32; 4]> = dock_doors
            .iter()
            .map(|&x| [x - 1.5, x + 1.5, dd[0], dd[1]])
            .collect();
        south.push([door_s[0], door_s[1], 0.0, door_h]);
        wall(self, true, [x0, x1], [z0, z0 + w], &south);
        wall(
            self,
            false,
            [z0 + w, z1 - w],
            [x1 - w, x1],
            &[[door_e[0], door_e[1], 0.0, door_h]],
        );
        wall(self, false, [z0 + w, z1 - w], [x0, x0 + w], &[]);
        // the roof deck with two rows of skylights between the trusses
        let n_tr = ((x1 - x0) / 7.5).ceil() as usize - 1;
        let trusses: Vec<f32> = (1..=n_tr).map(|k| x0 + 7.5 * k as f32).collect();
        let lights_x: Vec<f32> = (1..n_tr).map(|k| x0 + 7.5 * k as f32 + 3.75).collect();
        // (south to north: the other way round, the deck's strips overlapped, one stood inside
        // out and the south row of skylights was under the deck, D-94)
        let rows = [[z0 + 10.0, z0 + 14.0], [z1 - 16.0, z1 - 12.0]];
        let (d0, d1) = (DECK, DECK + 0.25);
        let o = 0.3;
        let mut zcuts = vec![z0 - o];
        for rw in &rows {
            zcuts.push(rw[0]);
            zcuts.push(rw[1]);
        }
        zcuts.push(z1 + o);
        for (k, zw) in zcuts.windows(2).enumerate() {
            if k % 2 == 0 {
                self.bx(x0 - o, d0, zw[0], x1 + o, d1, zw[1], "ceiling", 3.0);
            } else {
                let mut from = x0 - o;
                for &lx in &lights_x {
                    self.bx(from, d0, zw[0], lx - 1.25, d1, zw[1], "ceiling", 3.0);
                    self.bx(
                        lx - 1.25,
                        d0 + 0.05,
                        zw[0],
                        lx + 1.25,
                        d0 + 0.1,
                        zw[1],
                        "glass",
                        3.0,
                    );
                    // the skylight's curb
                    self.bx(
                        lx - 1.3,
                        d1,
                        zw[0],
                        lx + 1.3,
                        d1 + 0.3,
                        zw[0] + 0.1,
                        "metal",
                        3.0,
                    );
                    self.bx(
                        lx - 1.3,
                        d1,
                        zw[1] - 0.1,
                        lx + 1.3,
                        d1 + 0.3,
                        zw[1],
                        "metal",
                        3.0,
                    );
                    from = lx + 1.25;
                }
                self.bx(from, d0, zw[0], x1 + o, d1, zw[1], "ceiling", 3.0);
            }
        }
        // a parapet round the roof
        self.bx(
            x0 - o,
            d1,
            z0 - o,
            x1 + o,
            d1 + 0.6,
            z0 - o + 0.25,
            "concrete",
            3.0,
        );
        self.bx(
            x0 - o,
            d1,
            z1 + o - 0.25,
            x1 + o,
            d1 + 0.6,
            z1 + o,
            "concrete",
            3.0,
        );
        // (the ends between the sides: over the corners, their faces fought, D-94)
        self.bx(
            x0 - o,
            d1,
            z0 - o + 0.25,
            x0 - o + 0.25,
            d1 + 0.6,
            z1 + o - 0.25,
            "concrete",
            3.0,
        );
        self.bx(
            x1 + o - 0.25,
            d1,
            z0 - o + 0.25,
            x1 + o,
            d1 + 0.6,
            z1 + o - 0.25,
            "concrete",
            3.0,
        );
        // purlins under the deck, along x, resting on the trusses
        let (iz0, iz1) = (z0 + w, z1 - w);
        let mut z = iz0 + 1.75;
        while z < iz1 - 1.0 {
            self.bx(
                x0 + w,
                DECK - 0.22,
                z - 0.08,
                x1 - w,
                DECK,
                z + 0.08,
                "steel",
                3.0,
            );
            z += 3.5;
        }
        // the trusses across, z0 to z1: top and bottom chords, posts and diagonals between
        let (top, foot) = (DECK - 0.22, TRUSS_FOOT);
        let ch = 0.24;
        let panels = 10;
        for &tx in &trusses {
            self.bx(tx - 0.12, top - ch, iz0, tx + 0.12, top, iz1, "steel", 3.0);
            self.bx(
                tx - 0.12,
                foot,
                iz0,
                tx + 0.12,
                foot + ch,
                iz1,
                "steel",
                3.0,
            );
            let step = (iz1 - iz0) / panels as f32;
            for i in 0..=panels {
                let z = iz0 + step * i as f32;
                let (za, zb) = ((z - 0.07).max(iz0), (z + 0.07).min(iz1));
                self.bx(
                    tx - 0.07,
                    foot + ch,
                    za,
                    tx + 0.07,
                    top - ch,
                    zb,
                    "steel",
                    3.0,
                );
                if i < panels {
                    // (sloping toward the middle from each end, as a Pratt truss's do)
                    let (a, b) = if i < panels / 2 {
                        (
                            Vec3::new(tx, top - ch, z),
                            Vec3::new(tx, foot + ch, z + step),
                        )
                    } else {
                        (
                            Vec3::new(tx, foot + ch, z),
                            Vec3::new(tx, top - ch, z + step),
                        )
                    };
                    let u = b - a;
                    let q = Quat::from_rotation_x(-(u.y).atan2(u.z));
                    self.rbox((a + b) / 2.0, [0.05, 0.05, u.length() / 2.0], q, "steel");
                }
            }
            // its columns at the long walls, up to the top chord's foot (to its top, the two
            // tops fought, D-94); none in a doorway (the factory's wider doors, D-140: a truss
            // over one spans it)
            let in_door =
                |doors: &[[f32; 2]]| doors.iter().any(|d| tx > d[0] - 0.6 && tx < d[1] + 0.6);
            let south: Vec<[f32; 2]> = std::iter::once(door_s)
                .chain(dock_doors.iter().map(|&x| [x - 1.5, x + 1.5]))
                .collect();
            for (zc, doors) in [(iz0 + 0.25, &south[..]), (iz1 - 0.25, &doors_n[..])] {
                if in_door(doors) {
                    continue;
                }
                self.bx(
                    tx - 0.18,
                    0.0,
                    zc - 0.18,
                    tx + 0.18,
                    top - ch,
                    zc + 0.18,
                    "steel",
                    3.0,
                );
            }
        }
        // columns along the end walls
        let ends: Vec<f32> = (1..)
            .map(|k| z0 + 10.0 * k as f32)
            .take_while(|z| *z < z1 - 5.0)
            .collect();
        for &zc in &ends {
            for xc in [x0 + w + 0.25, x1 - w - 0.25] {
                // (none in the east door, D-140)
                if xc > (x0 + x1) / 2.0 && zc > door_e[0] - 0.6 && zc < door_e[1] + 0.6 {
                    continue;
                }
                self.bx(
                    xc - 0.18,
                    0.0,
                    zc - 0.18,
                    xc + 0.18,
                    top,
                    zc + 0.18,
                    "steel",
                    3.0,
                );
            }
        }
        // the floor, its lines, and the doors' frames and drums
        self.flat(x0 + w, iz0, x1 - w, iz1, 0.02, "shopfloor", 2.0);
        // (a centimetre over the floor: at 5 mm they fought it, D-94)
        self.flat(
            x0 + 18.0,
            iz0 + 7.0,
            x0 + 18.15,
            iz1 - 2.0,
            0.03,
            "hazard",
            9.0,
        );
        self.flat(
            x0 + 19.0,
            iz0 + 6.2,
            x1 - w - 1.0,
            iz0 + 6.35,
            0.03,
            "hazard",
            9.0,
        );
        let frame = |g: &mut Gen, along_x: bool, d: [f32; 2], c: f32, inward: f32| {
            for e in [d[0], d[1]] {
                let (a0, a1) = (e - 0.12, e + 0.12);
                // (2 cm proud of the wall: flush, its face and the wall's fought, D-94)
                let (o, i) = (c - inward * 0.02, c + inward * 0.15);
                let (c0, c1) = (o.min(i), o.max(i));
                if along_x {
                    g.bx(a0, 0.0, c0, a1, door_h, c1, "hazard", 3.0);
                } else {
                    g.bx(c0, 0.0, a0, c1, door_h, a1, "hazard", 3.0);
                }
            }
            // the rolled-up door in its drum over the opening, inside
            let (c0, c1) = (
                (c + inward * w).min(c + inward * (w + 0.7)),
                (c + inward * w).max(c + inward * (w + 0.7)),
            );
            if along_x {
                g.bx(
                    d[0] - 0.2,
                    door_h + 0.1,
                    c0,
                    d[1] + 0.2,
                    door_h + 0.8,
                    c1,
                    "metal",
                    3.0,
                );
            } else {
                g.bx(
                    c0,
                    door_h + 0.1,
                    d[0] - 0.2,
                    c1,
                    door_h + 0.8,
                    d[1] + 0.2,
                    "metal",
                    3.0,
                );
            }
        };
        for d in doors_n {
            frame(self, true, d, z1, -1.0);
        }
        frame(self, true, door_s, z0, 1.0);
        frame(self, false, door_e, x1, -1.0);
        let mut doors = Vec::new();
        for d in doors_n {
            doors.push(Door {
                at: Vec3::new((d[0] + d[1]) / 2.0, 0.0, z1),
                out: Vec3::Z,
                wide: d[1] - d[0],
                high: door_h,
            });
        }
        doors.push(Door {
            at: Vec3::new(x1, 0.0, (door_e[0] + door_e[1]) / 2.0),
            out: Vec3::X,
            wide: door_e[1] - door_e[0],
            high: door_h,
        });
        doors.push(Door {
            at: Vec3::new((door_s[0] + door_s[1]) / 2.0, 0.0, z0),
            out: -Vec3::Z,
            wide: door_s[1] - door_s[0],
            high: door_h,
        });
        // the loading dock: a platform along the south wall outside, with its bumpers and a
        // ramp down to the court at its east end; inside, the same platform behind the dock
        // doors with a ramp down to the floor
        let out_d = 4.5;
        self.bx(dock[0], 0.0, z0 - out_d, dock[1], DOCK, z0, "concrete", 3.0);
        self.flat(
            dock[0],
            z0 - out_d + 0.1,
            dock[1],
            z0 - out_d + 0.25,
            DOCK + 0.01,
            "hazard",
            9.0,
        );
        for &x in &dock_doors {
            for e in [-1.9f32, 1.9] {
                self.bx(
                    x + e - 0.2,
                    0.25,
                    z0 - out_d - 0.15,
                    x + e + 0.2,
                    1.05,
                    z0 - out_d,
                    "tyre",
                    3.0,
                );
            }
            // the dock door's frame
            for e in [-1.5f32, 1.5] {
                self.bx(
                    x + e - 0.1,
                    dd[0],
                    z0 - 0.1,
                    x + e + 0.1,
                    dd[1],
                    z0,
                    "hazard",
                    3.0,
                );
            }
        }
        self.wedge(
            Vec3::new(dock[1] + 10.0, 0.0, z0 - out_d / 2.0),
            -Vec3::X,
            10.0,
            out_d,
            DOCK,
            0.0,
        );
        let in_d = 6.0;
        self.bx(
            dock[0],
            0.0,
            iz0,
            dock[1],
            DOCK,
            iz0 + in_d,
            "concrete",
            3.0,
        );
        self.flat(
            dock[0],
            iz0 + in_d - 0.25,
            dock[1] - 0.2,
            iz0 + in_d - 0.1,
            DOCK + 0.01,
            "hazard",
            9.0,
        );
        self.wedge(
            Vec3::new(dock[1] + 10.0, 0.0, iz0 + in_d / 2.0),
            -Vec3::X,
            10.0,
            in_d,
            DOCK,
            0.0,
        );
        // a rail along the inside platform's open edge, but at its ramp
        self.bx(
            dock[0] + 0.3,
            DOCK,
            iz0 + in_d - 0.08,
            dock[1] - 0.3,
            DOCK + 1.05,
            iz0 + in_d - 0.02,
            "hazard",
            3.0,
        );
        // pallet racks along the west wall: one against it, two double rows, each 8 bays of
        // 2.7 m, beams at 1.7 and 3.4 m; blue uprights, orange beams
        let (rz0, bays, bay) = (z0 + 13.0, 8, 2.7f32);
        let rz1 = rz0 + bays as f32 * bay;
        let deep = 1.1;
        let racks: [f32; 5] = [x0 + w + 0.25, x0 + 6.8, x0 + 8.05, x0 + 14.85, x0 + 16.05];
        let levels = [1.7f32, 3.4];
        for &rx in &racks {
            let (fx0, fx1) = (rx, rx + deep);
            for i in 0..=bays {
                let z = rz0 + bay * i as f32;
                for x in [fx0 + 0.05, fx1 - 0.05] {
                    self.bx(
                        x - 0.05,
                        0.0,
                        z - 0.05,
                        x + 0.05,
                        4.6,
                        z + 0.05,
                        "rackpost",
                        3.0,
                    );
                }
            }
            for &y in &levels {
                for x in [fx0 + 0.05, fx1 - 0.05] {
                    // (a centimetre inside the posts' faces: flush, they fought, D-94)
                    self.bx(x - 0.04, y - 0.12, rz0, x + 0.04, y, rz1, "rackbeam", 3.0);
                }
            }
            // what is on it: some bays' places full, from the floor up
            for i in 0..bays {
                for slot in 0..2 {
                    let z = rz0 + bay * i as f32 + 0.82 + 1.06 * slot as f32;
                    for (lv, y) in [0.0f32, levels[0], levels[1]].into_iter().enumerate() {
                        let full = r.next() < [0.25, 0.16, 0.1][lv];
                        if !full {
                            continue;
                        }
                        let load = (r.next() * 3.0) as u32 % 3;
                        let load = if load == 0 && lv > 0 { 1 } else { load };
                        let at = Vec3::new(rx + deep / 2.0, if lv == 0 { 0.0 } else { y }, z);
                        // (turned so its long side spans the rack's depth)
                        self.pallet_load(at, std::f32::consts::FRAC_PI_2, load, &mut r);
                    }
                }
            }
        }
        // stacks of empty pallets and a few crates by the racks, the floor east of them clear
        for (k, (x, z)) in [
            (x0 + 21.0, z1 - 6.0),
            (x0 + 23.5, z1 - 6.0),
            (x0 + 21.0, z1 - 9.0),
        ]
        .into_iter()
        .enumerate()
        {
            let n = 4 + k as u32;
            for j in 0..n {
                self.c.loose.push(Loose {
                    file: "pallet",
                    at: Vec3::new(x, 0.074 + j as f32 * 0.146, z),
                    yaw: 0.0,
                    dims: Vec::new(),
                });
            }
        }
        for k in 0..4 {
            let (x, z) = (
                x0 + 3.0 + (k % 2) as f32 * 1.4,
                z1 - 6.0 - (k / 2) as f32 * 1.3,
            );
            self.pallet_load(Vec3::new(x, 0.0, z), 0.0, 1 + k % 2, &mut r);
        }
        // high-bay lamps hung from the trusses' bottom chords; some dark, one buzzing
        let mut buzzing = false;
        let lamps_x: Vec<f32> = (0..)
            .map(|k| x0 + 7.5 + 15.0 * k as f32)
            .take_while(|x| *x < x1 - 5.0)
            .collect();
        for (k, &lx) in lamps_x.iter().enumerate() {
            for &lz in &[z0 + 10.0, zm, z1 - 10.0] {
                let y = TRUSS_FOOT - 0.5;
                self.bx(
                    lx - 0.04,
                    y + 0.2,
                    lz - 0.04,
                    lx + 0.04,
                    TRUSS_FOOT,
                    lz + 0.04,
                    "metal",
                    3.0,
                );
                self.bx(
                    lx - 0.3,
                    y,
                    lz - 0.3,
                    lx + 0.3,
                    y + 0.2,
                    lz + 0.3,
                    "metal",
                    3.0,
                );
                let roll = r.next();
                if roll < 0.18 {
                    continue;
                }
                // (the first lit one over the open floor buzzes)
                let ch = if !buzzing && k == 2 {
                    buzzing = true;
                    BUZZ
                } else {
                    STEADY
                };
                self.e_box(
                    ch,
                    lx - 0.26,
                    y - 0.04,
                    lz - 0.26,
                    lx + 0.26,
                    y,
                    lz + 0.26,
                    "#eef4ff",
                );
                self.light(
                    lx,
                    y - 0.3,
                    lz,
                    "#dfe8ff",
                    1.5,
                    20.0,
                    ch,
                    Lo {
                        dir: Some([0.0, -1.0, 0.0]),
                        co: 0.15,
                        ci: 0.6,
                        halo: Some(2.5),
                        ..Lo::default()
                    },
                );
            }
        }
        // lamps on the walls outside, over the doors
        let lamp = |g: &mut Gen, x: f32, z: f32, nx: f32, nz: f32| {
            let y = 6.6;
            g.bx(
                x - 0.25 + nx * 0.2,
                y,
                z - 0.25 + nz * 0.2,
                x + 0.25 + nx * 0.2,
                y + 0.3,
                z + 0.25 + nz * 0.2,
                "metal",
                3.0,
            );
            g.e_box(
                STEADY,
                x - 0.2 + nx * 0.2,
                y - 0.03,
                z - 0.2 + nz * 0.2,
                x + 0.2 + nx * 0.2,
                y,
                z + 0.2 + nz * 0.2,
                "#ffd9a0",
            );
            let d = Vec3::new(nx * 0.45, -0.9, nz * 0.45).normalize();
            g.light(
                x + nx * 0.8,
                y - 0.2,
                z + nz * 0.8,
                "#ff9a45",
                1.3,
                16.0,
                STEADY,
                Lo {
                    dir: Some(d.into()),
                    co: 0.1,
                    ci: 0.6,
                    halo: Some(2.0),
                    ..Lo::default()
                },
            );
        };
        for d in doors_n {
            lamp(self, (d[0] + d[1]) / 2.0, z1, 0.0, 1.0);
        }
        lamp(self, x1, (door_e[0] + door_e[1]) / 2.0, 1.0, 0.0);
        lamp(self, (door_s[0] + door_s[1]) / 2.0, z0, 0.0, -1.0);
        lamp(self, x0 + 14.0, z0, 0.0, -1.0);
        lamp(self, x0 + 22.0, z0, 0.0, -1.0);
        // its name over the north doors, long dead but for a flicker
        self.c.signs.push(Sign {
            x: (doors_n[0][1] + doors_n[1][0]) / 2.0,
            y: 8.2,
            z: z1 + 0.05,
            nx: 0.0,
            nz: 1.0,
            w: 16.0,
            h: 1.6,
            text: "KESSLER FREIGHT".into(),
            color: "#9ad0ff".into(),
            state: "dead".into(),
            ch: BUZZ,
            sub: String::new(),
            screen: None,
        });
        // the doors that hold, one for each way in: the four big doors and the dock's three
        let mut gates = Vec::new();
        let names = ["factory's north-west", "factory's north-east"];
        for (d, name) in doors_n.iter().zip(names) {
            gates.push(factory_door(
                name,
                Vec3::new((d[0] + d[1]) / 2.0, 0.0, z1),
                Vec3::Z,
                d[1] - d[0],
                door_h,
            ));
        }
        gates.push(factory_door(
            "factory's east",
            Vec3::new(x1, 0.0, zm),
            Vec3::X,
            DOOR_E,
            door_h,
        ));
        gates.push(factory_door(
            "factory's south",
            Vec3::new((door_s[0] + door_s[1]) / 2.0, 0.0, z0),
            -Vec3::Z,
            door_s[1] - door_s[0],
            door_h,
        ));
        for (&x, name) in
            dock_doors
                .iter()
                .zip(["factory's dock 1", "factory's dock 2", "factory's dock 3"])
        {
            gates.push(factory_door(
                name,
                Vec3::new(x, DOCK, z0),
                -Vec3::Z,
                3.0,
                3.2,
            ));
        }
        let o = self.c.outskirts.get_or_insert_with(|| empty_outskirts());
        o.doors = doors;
        o.gates = gates;
    }

    /// The factory's line and its build bay lit (D-149; "light it"): a high-bay lamp hung over each
    /// of the line's four stations and the paint booth's lit inside, and six over the build bay in
    /// two rows, cool white down onto the floor, on the ends of the town's lists after the works
    /// yard's (no body: their housings are the town's glowing boxes). `PLAY_NO_FACTORY_LIGHTS=1`
    /// leaves them out, for comparing the page's cost.
    pub(super) fn factory_lights(&mut self) {
        if self.c.outskirts.is_none() || std::env::var_os("PLAY_NO_FACTORY_LIGHTS").is_some() {
            return;
        }
        // (their hangers up to the trusses are the game's, drawn with the line: a part here would
        // come after the race track's, which the slices of the town's parts count from the end)
        let at = crate::factory::lamps();
        for (lx, y, lz, reach, strength) in at {
            self.e_box(
                STEADY,
                lx - 0.5,
                y,
                lz - 0.2,
                lx + 0.5,
                y + 0.12,
                lz + 0.2,
                "#f2f6ff",
            );
            self.light(
                lx,
                y - 0.2,
                lz,
                "#e8eeff",
                strength,
                reach,
                STEADY,
                Lo {
                    dir: Some([0.0, -1.0, 0.0]),
                    co: 0.2,
                    ci: 0.7,
                    halo: Some(2.5),
                    ..Lo::default()
                },
            );
        }
    }

    // ------------------------------------------------------------ the off-road ground
    /// The rough ground south-east and east of the town: its surface (earth, grass, the
    /// track's loose dirt, mud), solid under it, the creek's water, rocks, the trailheads.
    fn offroad(&mut self, streets: &[f32], st: f32) {
        let seed = self.c.seed;
        let h0 = self.c.half + HW_VERGE;
        let corner = [HW_CORNER, -HW_CORNER];
        let r_in = h0 - HW_CORNER;
        let x0 = OFFROAD[0][0];
        let z0 = OFFROAD[0][1];
        let x1 = OFFROAD[0][2];
        let z1 = OFFROAD[1][3];
        let nx = ((x1 - x0) / CELL).round() as usize;
        let nz = ((z1 - z0) / CELL).round() as usize;
        let at = |i: usize, j: usize| (x0 + i as f32 * CELL, z0 + j as f32 * CELL);
        let height = |x: f32, z: f32| {
            let d = inside(x, z, corner, r_in);
            let f = smoother(d / EDGE);
            LIP + f * (shape(seed, x, z) - LIP).max(0.0)
        };
        let round = |v: f32| (v * 100.0).round() / 100.0;
        let mut h = Vec::with_capacity((nx + 1) * (nz + 1));
        for j in 0..=nz {
            for i in 0..=nx {
                let (x, z) = at(i, j);
                h.push(round(height(x, z)));
            }
        }
        let mut cells = vec![false; nx * nz];
        for j in 0..nz {
            for i in 0..nx {
                let (x, z) = at(i, j);
                cells[j * nx + i] = [(0.0, 0.0), (CELL, 0.0), (0.0, CELL), (CELL, CELL)]
                    .iter()
                    .all(|(dx, dz)| inside(x + dx, z + dz, corner, r_in) >= 0.0);
            }
        }
        // each triangle to its surface, by its middle
        let slot_at = |x: f32, z: f32| -> usize {
            let dc = line_dist(&CREEK, false, x, z);
            let ford2 = ((x - FORDS[1][0]).powi(2) + (z - FORDS[1][1]).powi(2)).sqrt();
            let (wc, wr, wd, ws) = WALLOW;
            let dw = ((x - wc[0]).powi(2) + (z - wc[1]).powi(2)).sqrt();
            let track = line_dist(&TRACK, true, x, z);
            if dc < CREEK_HALF + 0.4 && ford2 > FORD_REACH || dw < wr + wd / ws {
                3
            } else if track < TRACK_HALF + 0.3 || dc < CREEK_HALF + 0.4 {
                2
            } else if noise(seed ^ 0x3C, x, z, 16.0) > 0.05 {
                1
            } else {
                0
            }
        };
        let mut built: Vec<(Vec<[f32; 3]>, Vec<[u32; 3]>, Vec<u32>)> = (0..4)
            .map(|_| (Vec::new(), Vec::new(), vec![u32::MAX; (nx + 1) * (nz + 1)]))
            .collect();
        for j in 0..nz {
            for i in 0..nx {
                if !cells[j * nx + i] {
                    continue;
                }
                let tris = [
                    [(i, j), (i, j + 1), (i + 1, j + 1)],
                    [(i, j), (i + 1, j + 1), (i + 1, j)],
                ];
                for tri in tris {
                    let (mx, mz) = tri.iter().fold((0.0, 0.0), |(a, b), &(ii, jj)| {
                        let (x, z) = at(ii, jj);
                        (a + x / 3.0, b + z / 3.0)
                    });
                    let s = slot_at(mx, mz);
                    let b = &mut built[s];
                    let idx = tri.map(|(ii, jj)| {
                        let k = jj * (nx + 1) + ii;
                        if b.2[k] == u32::MAX {
                            b.2[k] = b.0.len() as u32;
                            let (x, z) = at(ii, jj);
                            b.0.push([x, h[k], z]);
                        }
                        b.2[k]
                    });
                    b.1.push(idx);
                }
            }
        }
        for (s, (v, t, _)) in GRIPS.iter().map(|g| g.0).zip(built) {
            if !t.is_empty() {
                self.c.parts.push(Part::Surface {
                    v,
                    t,
                    lift: 0.0,
                    s: s.into(),
                });
            }
        }
        // solid under it, so nothing that goes through the surface stays under it: prisms on
        // cells two by two, each triangle's top under every point of the surface over it
        for jj in (0..nz - 1).step_by(2) {
            for ii in (0..nx - 1).step_by(2) {
                let all = (0..2).all(|a| (0..2).all(|b| cells[(jj + b) * nx + ii + a]));
                if !all {
                    continue;
                }
                let hv = |a: usize, b: usize| h[(jj + b) * (nx + 1) + ii + a];
                let (c00, c01, c11, c10) = (hv(0, 0), hv(0, 2), hv(2, 2), hv(2, 0));
                // (fine points (a, b) in each triangle: b >= a in the first, b <= a in the second)
                let p1 = |a: usize, b: usize| {
                    c00 + (c01 - c00) * b as f32 / 2.0 + (c11 - c01) * a as f32 / 2.0
                };
                let p2 = |a: usize, b: usize| {
                    c00 + (c10 - c00) * a as f32 / 2.0 + (c11 - c10) * b as f32 / 2.0
                };
                let mut s1 = 0.0f32;
                let mut s2 = 0.0f32;
                for a in 0..=2 {
                    for b in 0..=2 {
                        if b >= a {
                            s1 = s1.max(p1(a, b) - hv(a, b));
                        }
                        if b <= a {
                            s2 = s2.max(p2(a, b) - hv(a, b));
                        }
                    }
                }
                let (xa, za) = at(ii, jj);
                let (xb, zb) = (xa + 2.0 * CELL, za + 2.0 * CELL);
                for (corners, slack) in [
                    ([(xa, za, c00), (xa, zb, c01), (xb, zb, c11)], s1),
                    ([(xa, za, c00), (xb, zb, c11), (xb, za, c10)], s2),
                ] {
                    let tops: Vec<Vec3> = corners
                        .iter()
                        .map(|&(x, z, y)| Vec3::new(x, y - slack - SOLID_UNDER, z))
                        .collect();
                    let most = tops.iter().fold(0.0f32, |m, p| m.max(p.y));
                    let bottom = -2.0 - most;
                    let mut pts: Vec<[f32; 3]> = tops.iter().map(|p| (*p).into()).collect();
                    pts.extend(tops.iter().map(|p| -> [f32; 3] { [p.x, bottom, p.z] }));
                    self.c.solids.push(pts);
                }
            }
        }
        let ground = Ground {
            x0,
            z0,
            cell: CELL,
            nx,
            nz,
            h,
            cells,
        };
        // the creek's water over its bed, but near the ground's edges
        let mut k = 0;
        let mut pieces = 0;
        while k + 1 < CREEK.len() {
            let (a, b) = (
                Vec3::new(CREEK[k][0], 0.0, CREEK[k][1]),
                Vec3::new(CREEK[k + 1][0], 0.0, CREEK[k + 1][1]),
            );
            let len = (b - a).length();
            let n = (len / 5.0).ceil() as usize;
            let u = (b - a) / len;
            let side = Vec3::new(-u.z, 0.0, u.x) * (CREEK_HALF + 1.7);
            for s in 0..n {
                let p = a + u * (len * s as f32 / n as f32);
                let q = a + u * (len * (s + 1) as f32 / n as f32 + 0.6).min(len);
                let m = (p + q) / 2.0;
                if inside(m.x, m.z, corner, r_in) < EDGE + 2.0 {
                    continue;
                }
                // (each piece runs on over the next: every other one 2 cm higher, so where they
                // overlap one shows, D-94)
                let y = CREEK_BED + WATER + if pieces % 2 == 1 { 0.02 } else { 0.0 };
                pieces += 1;
                self.facing(
                    (p - side + Vec3::Y * y).into(),
                    (q - p).into(),
                    (side * 2.0).into(),
                    [0.0, 1.0, 0.0],
                    "water",
                    9.0,
                );
            }
            k += 1;
        }
        // rocks: the garden on the track, boulders about off it
        let mut r = Rng(seed ^ 0x0B0C_4D3E);
        let (ga, gb) = ROCK_GARDEN;
        let mut placed = 0;
        while placed < 14 {
            let t = r.next() as f32;
            let off = (r.next() as f32 * 2.0 - 1.0) * (TRACK_HALF - 0.3);
            let (dx, dz) = (gb[0] - ga[0], gb[1] - ga[1]);
            let l = (dx * dx + dz * dz).sqrt();
            let (x, z) = (ga[0] + dx * t - dz / l * off, ga[1] + dz * t + dx / l * off);
            let up = 0.22 + r.next() as f32 * 0.2;
            self.rock(x, z, ground.height(x, z).unwrap_or(BASE), up, &mut r);
            placed += 1;
        }
        let mut tries = 0;
        let mut boulders = 0;
        while boulders < 34 && tries < 2000 {
            tries += 1;
            let x = x0 + r.next() as f32 * (x1 - x0);
            let z = z0 + r.next() as f32 * (z1 - z0);
            let track = line_dist(&TRACK, true, x, z);
            if inside(x, z, corner, r_in) < EDGE
                || track < 9.0
                || line_dist(&CREEK, false, x, z) < 8.0
            {
                continue;
            }
            let Some(y) = ground.height(x, z) else {
                continue;
            };
            let up = 0.6 + r.next() as f32 * 1.4;
            self.rock(x, z, y, up, &mut r);
            boulders += 1;
        }
        // the trailheads: where the streets end, a post with a lamp at the first
        let th = Vec3::new(streets[3], 0.0, OFFROAD[0][3] + 4.0);
        self.pole_lamp(
            streets[3] + st / 2.0 - 1.5,
            OFFROAD[0][3] + 2.0,
            7.0,
            "#ffb060",
            1.4,
            20.0,
        );
        for (x0t, z0t, x1t, z1t) in [
            (
                streets[3] - st / 2.0 + 1.0,
                OFFROAD[0][3] + 0.3,
                streets[3] + st / 2.0 - 1.0,
                OFFROAD[0][3] + 0.8,
            ),
            (
                OFFROAD[1][0] - 0.8,
                streets[0] - st / 2.0 + 1.0,
                OFFROAD[1][0] - 0.3,
                streets[0] + st / 2.0 - 1.0,
            ),
            (
                OFFROAD[1][0] - 0.8,
                streets[1] - st / 2.0 + 1.0,
                OFFROAD[1][0] - 0.3,
                streets[1] + st / 2.0 - 1.0,
            ),
        ] {
            self.flat(x0t, z0t, x1t, z1t, 0.03, "hazard", 9.0);
        }
        // the climbs up the mesa
        let [_, mz0, _, mz1] = MESA;
        let xm = TRACK[11][0];
        let foot_n = mz1 + MESA_UP / MESA_SLOPES[0];
        let foot_s = mz0 - MESA_UP / MESA_SLOPES[1];
        let on = |x: f32, z: f32| Vec3::new(x, ground.height(x, z).unwrap_or(0.0), z);
        let o = self.c.outskirts.get_or_insert_with(empty_outskirts);
        o.track = TRACK.to_vec();
        o.climb = (on(xm, foot_n), on(xm, mz1));
        o.gentle = (on(xm, foot_s), on(xm, mz0));
        o.wallow = WALLOW.0;
        o.trailhead = th;
        o.ground = ground;
        // a jeep (all four wheels driven) parked at the first trailhead, facing in
        self.c.parked.push(Parked {
            model: "jeep",
            at: Vec3::new(streets[3] - 3.5, 0.0, OFFROAD[0][3] + 6.0),
            heading: 180.0,
        });
    }

    /// A rock: a rough octahedron standing `up` m out of the ground at (x, z) (its foot `y`),
    /// turned at random; solid as drawn.
    fn rock(&mut self, x: f32, z: f32, y: f32, up: f32, r: &mut Rng) {
        let mut f = || 0.8 + r.next() as f32 * 0.5;
        let (a, b, c, d, e, g) = (up * f(), up * f(), up, up * 0.7, up * f(), up * f());
        let yaw = r.next() as f32 * std::f32::consts::TAU;
        let tilt = (r.next() as f32 - 0.5) * 0.4;
        let q = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(tilt);
        let o = Vec3::new(x, y, z);
        let p = [
            Vec3::X * a,
            -Vec3::X * b,
            Vec3::Y * c,
            -Vec3::Y * d,
            Vec3::Z * e,
            -Vec3::Z * g,
        ]
        .map(|v| o + q * v);
        self.c.solids.push(p.iter().map(|v| (*v).into()).collect());
        let mut tris = Vec::new();
        for (xi, sx) in [(0usize, 1.0f32), (1, -1.0)] {
            for (yi, sy) in [(2usize, 1.0f32), (3, -1.0)] {
                for (zi, sz) in [(4usize, 1.0f32), (5, -1.0)] {
                    let (pa, pb, pc) = (p[xi], p[yi], p[zi]);
                    let out = q * Vec3::new(sx, sy, sz);
                    if (pb - pa).cross(pc - pa).dot(out) < 0.0 {
                        tris.push([pa, pc, pb]);
                    } else {
                        tris.push([pa, pb, pc]);
                    }
                }
            }
        }
        let v: Vec<[f32; 3]> = tris.iter().flatten().map(|p| (*p).into()).collect();
        let t: Vec<[u32; 3]> = (0..tris.len() as u32)
            .map(|i| [3 * i, 3 * i + 1, 3 * i + 2])
            .collect();
        self.c.parts.push(Part::Surface {
            v,
            t,
            lift: 0.0,
            s: "rock".into(),
        });
    }
}

/// A door of the factory's that holds (D-140, D-124's eleventh answer): the doorway's middle on its
/// sill in the wall's outer face, the way out through it, its width and height; hung as the race
/// track's gates are, two steel leaves on posts at its sides swinging out, latched shut, the
/// leaves sized to the doorway and as heavy for their size as a gate's.
fn factory_door(name: &'static str, mid: Vec3, out: Vec3, wide: f32, high: f32) -> Gate {
    let leaf = [wide / 2.0 - 0.06, high - 0.1, 0.1];
    let [gl, gh, _] = GATE_LEAF;
    Gate {
        side: usize::MAX,
        name,
        mid,
        out,
        along: Vec3::new(out.z, 0.0, -out.x),
        wide,
        leaf,
        mass: track::GATE_MASS * (leaf[0] * leaf[1]) / (gl * gh),
        post: [0.2, high / 2.0, 0.3],
    }
}

fn empty_outskirts() -> Outskirts {
    Outskirts {
        factory: FACTORY,
        doors: Vec::new(),
        gates: Vec::new(),
        track: Vec::new(),
        climb: (Vec3::ZERO, Vec3::ZERO),
        gentle: (Vec3::ZERO, Vec3::ZERO),
        wallow: [0.0; 2],
        trailhead: Vec3::ZERO,
        ground: Ground::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_outskirts_lie_inside_the_ring_and_outside_the_town() {
        let c = generate(1987);
        let o = c.outskirts.as_ref().expect("the outskirts");
        let h0 = c.half + HW_VERGE;
        let g = &o.ground;
        // every cell of the off-road ground inside the highway's inner edge, and none in the
        // town
        let mut cells = 0;
        for j in 0..g.nz {
            for i in 0..g.nx {
                if !g.cells[j * g.nx + i] {
                    continue;
                }
                cells += 1;
                for (dx, dz) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                    let p = Vec3::new(
                        g.x0 + (i as f32 + dx) * g.cell,
                        0.0,
                        g.z0 + (j as f32 + dz) * g.cell,
                    );
                    assert!(out_of(p, h0) < -5.0, "a cell at {p} is on the highway");
                    assert!(
                        p.x.abs() > c.half || p.z.abs() > c.half,
                        "a cell at {p} in the town"
                    );
                }
            }
        }
        // the factory's doors to drive through: four, each 8 m wide or more and 6 m high, facing
        // out; a door that holds hung in each, and in each of the dock's three (D-140)
        let [wx0, wz0, wx1, wz1] = o.factory;
        let mid = Vec3::new((wx0 + wx1) / 2.0, 0.0, (wz0 + wz1) / 2.0);
        assert_eq!(o.doors.len(), 4);
        for d in &o.doors {
            assert!(d.wide >= 8.0 && d.high >= 6.0 && (d.at - mid).dot(d.out) > 0.0);
        }
        assert_eq!(o.gates.len(), 7);
        for g in &o.gates {
            assert!((g.mid - mid).with_y(0.0).dot(g.out) > 0.0);
            assert!(g.leaf[0] * 2.0 < g.wide && g.leaf[1] < g.post[1] * 2.0);
        }
        // the yard in the south of the band, the factory in the north (D-140), both inside the
        // highway
        for (r, south) in [(YARD, true), (o.factory, false)] {
            for p in [Vec3::new(r[0], 0.0, r[1]), Vec3::new(r[2], 0.0, r[3])] {
                assert!(out_of(p, h0) < -5.0, "{p}");
                assert!(if south { p.z < -c.half } else { p.z > c.half }, "{p}");
            }
        }
        let parts = c.parts.len() - c.town_parts;
        let rocks = c
            .parts
            .iter()
            .filter(|p| matches!(p, Part::Surface { s, .. } if s == "rock"))
            .count();
        let containers = c
            .parts
            .iter()
            .filter(|p| matches!(p, Part::Box { s, .. } if s.starts_with("cont")))
            .count();
        let lamps = c
            .lights
            .iter()
            .filter(|l| l.x > wx0 && l.x < wx1 && l.z > wz0 && l.z < wz1 && l.y > TRUSS_FOOT - 1.5)
            .count();
        eprintln!(
            "OUTSKIRTS: {rocks} rocks, {containers} containers, {lamps} high-bay lamps lit in the factory"
        );
        eprintln!(
            "OUTSKIRTS: {cells} cells of off-road ground ({:.0} m2), {} loose things, {} solids (the off-road ground's fill, rocks, ramps), {parts} parts and {} lights past the town's",
            cells as f32 * g.cell * g.cell,
            c.loose.len(),
            c.solids.len(),
            c.lights.len() - c.town_lights
        );
    }

    /// The steepest slope along the ground from `a` to `b` (degrees, over 1 m steps, between
    /// points `span` m apart), and the rise from one to the other.
    fn steepest(g: &Ground, a: Vec3, b: Vec3, span: f32) -> (f32, f32) {
        let len = (b - a).with_y(0.0).length();
        let u = (b - a).with_y(0.0) / len;
        let h = |s: f32| {
            let p = a + u * s;
            g.height(p.x, p.z)
        };
        let mut most = 0.0f32;
        let mut s = 0.0;
        while s + span <= len {
            if let (Some(h0), Some(h1)) = (h(s), h(s + span)) {
                most = most.max(((h1 - h0) / span).atan().to_degrees().abs());
            }
            s += 1.0;
        }
        (most, h(len).unwrap_or(0.0) - h(0.0).unwrap_or(0.0))
    }

    #[test]
    fn the_mesa_has_a_steep_face_and_a_gentle_side() {
        let c = generate(1987);
        let o = c.outskirts.as_ref().expect("the outskirts");
        let (face, face_up) = steepest(&o.ground, o.climb.0, o.climb.1, 2.0);
        let (side, side_up) = steepest(&o.ground, o.gentle.0, o.gentle.1, 2.0);
        // the track's steepest, round the loop (but up the face) and the way round it
        let mut track = 0.0f32;
        let n = o.track.len();
        for k in 0..n {
            let (a, b) = (o.track[k], o.track[(k + 1) % n]);
            // (the face, from the mesa's top to past its foot)
            if k == 11 || k == 12 {
                continue;
            }
            let (s, _) = steepest(
                &o.ground,
                Vec3::new(a[0], 0.0, a[1]),
                Vec3::new(b[0], 0.0, b[1]),
                4.0,
            );
            track = track.max(s);
        }
        eprintln!(
            "MESA: the north face {face:.1} degrees at its steepest, {face_up:.1} m up over {:.1} m; the south side {side:.1} degrees, {side_up:.1} m up over {:.1} m; the track elsewhere at most {track:.1} degrees over 4 m",
            (o.climb.1 - o.climb.0).with_y(0.0).length(),
            (o.gentle.1 - o.gentle.0).with_y(0.0).length(),
        );
        assert!((24.0..30.0).contains(&face) && face_up > 7.0);
        assert!(side < 17.0 && side_up > 7.0);
    }
}
