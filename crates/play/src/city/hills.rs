//! Gentle hills (D-186, a proof of concept; the owner, 2026-11-15: "part of the city regen work i
//! want to consider slight hills and elevation changes, nothing huge, just some general unevenness,
//! but careful with self driving cars and zombies, so consider it a poc"). Behind the world's
//! `hills` setting, off unless set.
//!
//! - **The ground** (`Hills::height`): five broad swells and hollows over the town inside the ring
//!   (each a bell 50 to 90 m across its middle), from the town's seed, faded to nothing at the
//!   town's edge so the highway, the outskirts and every road out of town meet it level as they
//!   always did; scaled so its highest or lowest is 2 m from level (`HIGHEST`), unless that would
//!   make it steeper than 4.5% (`STEEPEST`).
//! - **What sits on it** (`Gen::drape`): everything the town made, set on the ground where it
//!   stands. A thin flat (the asphalt, a street's paint, a paving, a sidewalk's slab, a kerb's
//!   slope, a round corner, a bus stop's platform) is laid over the ground as a surface in cells
//!   (`CELL`), its top following it and as solid as it was (hulls a cell each); a building is set
//!   down whole at the ground under its footprint's middle, the boxes it stands on reaching down to
//!   the lowest ground under them (a plinth where the ground falls away); the town's places each
//!   whole on their footprints, their records with them; a thing (a lamp, a signal, a bench, a
//!   tree) is set down whole at the ground under where it stands; anything else at the ground under
//!   its own middle. Lights, glows, signs, hulls, homes, cars and the rest go up and down with what
//!   they light or stand on. Beyond the hills nothing is touched. A plot re-made is laid in its own
//!   frame before it is turned into place (`Gen::drape_plot`, `Hills::framed`).
//!
//! - **Doors meet the street** (D-186's addition; the owner, 2026-11-16: "does need to meet
//!   street, so either level or create foot steps/porches"). A building one walks into (a `Room`:
//!   the shops, the corner building, the burger place, the court house) is set down whole at the
//!   height of the street before its highest door, or higher if the ground under it rises more
//!   (its floor is never under the block's top), and its floor is made level and solid over its
//!   whole footprint (a hull from under the ground up to its floor). A door whose street is lower
//!   than its floor by more than `LEVEL_WITHIN` gets steps out over the street, each riser at most
//!   `RISER_MOST` (D-89's smart zombies walk a step of 0.2 m; anyone does), solid and colliding,
//!   drawn with the floor they lead to.
//!
//! Nothing here draws from the town's random numbers: the swells come from numbers of their own.

use super::*;
use std::collections::BTreeMap;

/// The town's ground (D-186): its swells and hollows, each (x, z, height, spread).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hills {
    pub bumps: Vec<[f32; 4]>,
    /// The frame points are given in (a layout's plot built square before it is turned into place,
    /// D-180): its origin and turn; none, the world's.
    pub frame: Option<([f32; 3], f32)>,
    /// The buildings one walks into are set down level with the street at their doors, steps up
    /// where not (D-186's addition); off (`PLAY_HILLS_DOORS=0`, for a comparison), as D-186 laid
    /// them.
    pub doors: bool,
}

/// The height the owner asked to try (2026-11-16: "let's try 1m for now"): what the tests and the
/// measures mean by hills on.
#[cfg_attr(not(test), allow(dead_code))]
pub const ON: f32 = 1.0;

/// A door whose street is within this of its floor meets it level (m): no step.
pub const LEVEL_WITHIN: f32 = 0.05;
/// A step's riser at most (m): built to this, so the ground's own fall under a step keeps it under
/// 0.2 m (D-89: the smart zombies' map walks a step up to 0.2 m).
pub const RISER_MOST: f32 = 0.19;
/// The top step before a door (its landing) and each tread below it, how far out (m), and how far
/// past the door's sides the steps reach.
const LANDING: f32 = 0.6;
const TREAD: f32 = 0.32;
const STEP_SIDE: f32 = 0.3;
/// A part within this of a room's walls all round is the room's, set down with it (m: its trims
/// and its roof's band stand proud of its walls).
const ROOM_PAD: f32 = 0.4;
/// What hangs on a room's walls (more than a metre up, this far out at most: an awning, a sign, a
/// light) goes up and down with it.
const ROOM_REACH: f32 = 1.3;
/// The floors' colour slots, where a door's steps are drawn with the floor they lead to.
const FLOOR_SLOTS: [&str; 5] = ["tile", "shopfloor", "lino", "terrazzo", "marble"];

/// A door into a room (D-186's addition).
#[derive(Clone, Debug)]
pub struct Doorway {
    /// Its threshold's middle, on the wall's outer face, at the floor (as built on the level).
    pub at: Vec3,
    /// Out of the building, level.
    pub out: Vec3,
    /// How wide it is (m).
    pub wide: f32,
    /// How far out from the threshold the building meets the street on the level (m): 0 for a door
    /// in a wall on the street, the court house's portico and steps for its doors.
    pub reach: f32,
    /// On hills: the risers of the steps built before it (none: it meets the street level), and
    /// whether they are drawn (with the floor behind it).
    pub steps: Vec<f32>,
    pub drawn: bool,
}

impl Doorway {
    pub fn new(at: Vec3, out: Vec3, wide: f32, reach: f32) -> Doorway {
        Doorway {
            at,
            out,
            wide,
            reach,
            steps: Vec::new(),
            drawn: false,
        }
    }

    /// The way along it (its left, looking out).
    pub fn along(&self) -> Vec3 {
        Vec3::new(self.out.z, 0.0, -self.out.x)
    }
}

/// A building one walks into (D-186's addition): what is set down whole with it, its floor, its
/// doors.
#[derive(Clone, Debug)]
pub struct Room {
    /// Its walls' outside (x0, z0, x1, z1), in its frame.
    pub rect: [f32; 4],
    /// Its ground floor's top over the town's ground, as built on the level (the block's top for a
    /// shop; the court house's podium).
    pub floor: f32,
    /// The part of it one walks in (x0, z0, x1, z1), where its floor must stand over the ground:
    /// a shop's front, not its back rooms, shut and solid; none, all of it.
    pub open: Option<[f32; 4]>,
    pub doors: Vec<Doorway>,
    /// The lot it was built on, if any (a plot re-made takes it away).
    pub owner: Option<Owner>,
    /// On hills, how far it was set down up (m over where it was built).
    pub up: Option<f32>,
    /// The frame its rect is in (a layout's plot turned into place: its origin and turn); none, the
    /// world's.
    pub frame: Option<(Vec3, f32)>,
}

impl Room {
    /// Its rect's point (x, z) in the world (y 0).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn world(&self, x: f32, z: f32) -> Vec3 {
        match self.frame {
            None => Vec3::new(x, 0.0, z),
            Some((o, turn)) => o + Quat::from_rotation_y(-turn) * Vec3::new(x, 0.0, z),
        }
    }
}

/// How far out from the town's middle the ground rises and falls at all (m): at the town's edge it
/// is level again.
pub const REACH: f32 = 134.0;
/// The ground's highest or lowest from level (m), and its steepest slope at most (rise over run).
pub const HIGHEST: f32 = 2.0;
pub const STEEPEST: f32 = 0.045;
/// The cells what is laid over the ground is cut into (m): its gentlest bend (a swell 50 m across
/// its middle, 2 m high) stands a laid cell's middle under 2.5 cm off it.
const CELL: f32 = 8.0;

/// Whether the rect from (x0, z0) to (x1, z1) reaches into the hills: beyond them nothing is
/// touched.
fn near(x0: f32, z0: f32, x1: f32, z1: f32) -> bool {
    x0 < REACH && x1 > -REACH && z0 < REACH && z1 > -REACH
}

/// A point to the millimetre (the town's file a third the size, every laid point written in full).
fn mm(p: [f32; 3]) -> [f32; 3] {
    p.map(|c| (c * 1000.0).round() / 1000.0)
}

/// What points cover seen from above (x0, z0, x1, z1); none if there are none.
fn bounds_of(v: &[[f32; 3]]) -> Option<[f32; 4]> {
    v.iter().fold(None, |acc: Option<[f32; 4]>, p| {
        Some(acc.map_or([p[0], p[2], p[0], p[2]], |a| {
            [
                a[0].min(p[0]),
                a[1].min(p[2]),
                a[2].max(p[0]),
                a[3].max(p[2]),
            ]
        }))
    })
}

/// What a part covers seen from above (x0, z0, x1, z1); none if it is nothing.
fn bounds(part: &Part) -> Option<[f32; 4]> {
    let pts = |it: &mut dyn Iterator<Item = [f32; 2]>| {
        it.fold(None, |acc: Option<[f32; 4]>, p| {
            Some(acc.map_or([p[0], p[1], p[0], p[1]], |a| {
                [
                    a[0].min(p[0]),
                    a[1].min(p[1]),
                    a[2].max(p[0]),
                    a[3].max(p[1]),
                ]
            }))
        })
    };
    match part {
        Part::Box { b, .. } => Some([b[0], b[2], b[3], b[5]]),
        Part::Rbox { c, h, .. } => {
            let r = (h[0] * h[0] + h[1] * h[1] + h[2] * h[2]).sqrt();
            Some([c[0] - r, c[2] - r, c[0] + r, c[2] + r])
        }
        Part::Quad { p0, u, v, .. } => pts(&mut [
            [p0[0], p0[2]],
            [p0[0] + u[0], p0[2] + u[2]],
            [p0[0] + v[0], p0[2] + v[2]],
            [p0[0] + u[0] + v[0], p0[2] + u[2] + v[2]],
        ]
        .into_iter()),
        Part::Cyl { x, z, r, .. } | Part::Cone { x, z, r, .. } => {
            Some([x - r, z - r, x + r, z + r])
        }
        Part::Corner { x, z, r, .. } => Some([x - r, z - r, x + r, z + r]),
        Part::Surface { v, .. } => pts(&mut v.iter().map(|p| [p[0], p[2]])),
        Part::Gone => None,
    }
}

impl Hills {
    /// The ground of the town of `seed`: five swells and hollows, each up to 2 m high or low and 50
    /// to 90 m across its middle, their middles within 100 m of the town's.
    pub fn of(seed: u32) -> Hills {
        let mut r = Rng(seed ^ 0x4811_15e5);
        let mut f = |a: f32, b: f32| a + (b - a) * r.next() as f32;
        let bumps = (0..5)
            .map(|k| {
                let up = if k % 2 == 0 { 1.0 } else { -1.0 };
                [
                    f(-100.0, 100.0),
                    f(-100.0, 100.0),
                    up * f(1.0, 2.0),
                    f(50.0, 90.0),
                ]
            })
            .collect();
        let mut hills = Hills {
            bumps,
            frame: None,
            doors: std::env::var("PLAY_HILLS_DOORS").map_or(true, |v| v.trim() != "0"),
        };
        // (every town's as uneven: its highest or lowest 2 m from level, unless that would make it
        // steeper than 4.5%)
        let (mut most, mut steep) = (0.0f32, 0.0f32);
        let mut x = -REACH;
        while x <= REACH {
            let mut z = -REACH;
            while z <= REACH {
                most = most.max(hills.height(x, z).abs());
                steep = steep.max(hills.slope(x, z));
                z += 4.0;
            }
            x += 4.0;
        }
        let scale = (HIGHEST / most.max(1e-3)).min(STEEPEST / steep.max(1e-6));
        for b in hills.bumps.iter_mut() {
            b[2] *= scale;
        }
        hills
    }

    /// The ground of the town of `seed` `high` m high (D-186's addition): `of`'s, at most 2 m and
    /// 4.5%, scaled to `high` (1 m: at most a metre up or down, its steepest under 2.3%).
    pub fn of_height(seed: u32, high: f32) -> Hills {
        let mut hills = Hills::of(seed);
        for b in hills.bumps.iter_mut() {
            b[2] *= high / HIGHEST;
        }
        hills
    }

    /// The same ground with points given in the frame at `origin` turned by `turn` (as a plot's
    /// is, `daily::Plot::world`).
    pub fn framed(&self, origin: Vec3, turn: f32) -> Hills {
        Hills {
            bumps: self.bumps.clone(),
            frame: Some((origin.into(), turn)),
            doors: self.doors,
        }
    }

    /// Whether the rect from (x0, z0) to (x1, z1) reaches into the hills: beyond them nothing is
    /// touched (in a plot's frame, everything does: a plot stands in the town).
    fn near(&self, x0: f32, z0: f32, x1: f32, z1: f32) -> bool {
        self.frame.is_some() || near(x0, z0, x1, z1)
    }

    /// The ground's height at (x, z) (m, 0 the town's ground as it always was).
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let (x, z) = match self.frame {
            None => (x, z),
            Some((o, turn)) => {
                let (c, s) = (turn.cos(), turn.sin());
                (o[0] + x * c - z * s, o[2] + x * s + z * c)
            }
        };
        let fade = |t: f32| {
            if t.abs() >= REACH {
                0.0
            } else {
                let c = (std::f32::consts::FRAC_PI_2 * t / REACH).cos();
                c * c
            }
        };
        let w = fade(x) * fade(z);
        if w == 0.0 {
            return 0.0;
        }
        let sum: f32 = self
            .bumps
            .iter()
            .map(|b| {
                let d2 = (x - b[0]).powi(2) + (z - b[1]).powi(2);
                b[2] * (-d2 / (2.0 * b[3] * b[3])).exp()
            })
            .sum();
        w * sum
    }

    /// The ground's slope at (x, z) (rise over run, its steepest way).
    pub fn slope(&self, x: f32, z: f32) -> f32 {
        let e = 0.5;
        let gx = (self.height(x + e, z) - self.height(x - e, z)) / (2.0 * e);
        let gz = (self.height(x, z + e) - self.height(x, z - e)) / (2.0 * e);
        gx.hypot(gz)
    }

    /// The lowest and the highest ground under rect (x0, z0, x1, z1), sampled every 2 m.
    pub fn range(&self, r: [f32; 4]) -> (f32, f32) {
        self.range_by(r, 2.0)
    }

    /// The lowest and the highest ground under rect (x0, z0, x1, z1), sampled every `step` m.
    pub fn range_by(&self, r: [f32; 4], step: f32) -> (f32, f32) {
        let nx = ((r[2] - r[0]) / step).ceil().max(1.0) as usize;
        let nz = ((r[3] - r[1]) / step).ceil().max(1.0) as usize;
        let mut lo = f32::MAX;
        let mut hi = f32::MIN;
        for i in 0..=nx {
            for k in 0..=nz {
                let x = r[0] + (r[2] - r[0]) * i as f32 / nx as f32;
                let z = r[1] + (r[3] - r[1]) * k as f32 / nz as f32;
                let h = self.height(x, z);
                lo = lo.min(h);
                hi = hi.max(h);
            }
        }
        (lo, hi)
    }
}

/// A box's top face as a surface laid over the ground, cut into cells about `cell` m (its corners
/// each at its height over the ground where it stands).
fn draped_top(hills: &Hills, b: [f32; 6], cell: f32) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let nx = ((b[3] - b[0]) / cell).ceil().max(1.0) as usize;
    let nz = ((b[5] - b[2]) / cell).ceil().max(1.0) as usize;
    let mut v = Vec::with_capacity((nx + 1) * (nz + 1));
    for k in 0..=nz {
        for i in 0..=nx {
            let x = b[0] + (b[3] - b[0]) * i as f32 / nx as f32;
            let z = b[2] + (b[5] - b[2]) * k as f32 / nz as f32;
            v.push([x, b[4] + hills.height(x, z), z]);
        }
    }
    let w = (nx + 1) as u32;
    let mut t = Vec::with_capacity(nx * nz * 2);
    for k in 0..nz as u32 {
        for i in 0..nx as u32 {
            let (a, b, c, d) = (
                k * w + i,
                k * w + i + 1,
                (k + 1) * w + i + 1,
                (k + 1) * w + i,
            );
            // (each facing up: anticlockwise seen from above, x toward z)
            t.push([a, c, b]);
            t.push([a, d, c]);
        }
    }
    (v, t)
}

/// A parallelogram from `p0` along `u` and `v` laid over the ground as a surface, cut into cells
/// about `cell` m, each point at its own height (`p0`'s, and as `u` and `v` climb: a kerb's slope)
/// over the ground where it stands; every triangle facing up.
fn draped_grid(
    hills: &Hills,
    p0: Vec3,
    u: Vec3,
    v: Vec3,
    cell: f32,
) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let nu = (u.length() / cell).ceil().max(1.0) as usize;
    let nv = (v.length() / cell).ceil().max(1.0) as usize;
    let mut pts = Vec::with_capacity((nu + 1) * (nv + 1));
    for k in 0..=nv {
        for i in 0..=nu {
            let p = p0 + u * (i as f32 / nu as f32) + v * (k as f32 / nv as f32);
            pts.push([p.x, p.y + hills.height(p.x, p.z), p.z]);
        }
    }
    let w = (nu + 1) as u32;
    let mut t = Vec::with_capacity(nu * nv * 2);
    let up = |a: u32, b: u32, c: u32| {
        let (p, q, r) = (
            Vec3::from(pts[a as usize]),
            Vec3::from(pts[b as usize]),
            Vec3::from(pts[c as usize]),
        );
        if (q - p).cross(r - p).y >= 0.0 {
            [a, b, c]
        } else {
            [a, c, b]
        }
    };
    for k in 0..nv as u32 {
        for i in 0..nu as u32 {
            let (a, b, c, d) = (
                k * w + i,
                k * w + i + 1,
                (k + 1) * w + i + 1,
                (k + 1) * w + i,
            );
            t.push(up(a, b, c));
            t.push(up(a, c, d));
        }
    }
    (pts, t)
}

/// The hulls under a laid surface's cells (`v` and `t` as `draped_grid` makes them, its triangles in
/// pairs a cell): each cell's four points and the same `deep` m lower, so it is as solid as the box
/// it was.
fn cell_hulls(v: &[[f32; 3]], t: &[[u32; 3]], deep: f32) -> Vec<Vec<[f32; 3]>> {
    t.chunks(2)
        .map(|pair| {
            let mut idx: Vec<u32> = pair.iter().flatten().copied().collect();
            idx.sort();
            idx.dedup();
            idx.iter()
                .flat_map(|&i| {
                    let p = v[i as usize];
                    [p, [p[0], p[1] - deep, p[2]]]
                })
                .collect()
        })
        .collect()
}

/// A surface's triangles cut so no side is longer than about `most` m (each into n² by its longest
/// side): laid over the ground point by point, a triangle 100 m across stood off its curve.
fn finer(
    hills: &Hills,
    v: &[[f32; 3]],
    t: &[[u32; 3]],
    most: f32,
) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let mut nv = v.to_vec();
    let mut nt = Vec::with_capacity(t.len());
    for tri in t {
        let [a, b, c] = tri.map(|i| Vec3::from(v[i as usize]));
        let long = (b - a).length().max((c - b).length()).max((a - c).length());
        let n = (long / most).ceil().max(1.0) as u32;
        let (lo, hi) = (a.min(b).min(c), a.max(b).max(c));
        if n == 1 || !hills.near(lo.x, lo.z, hi.x, hi.z) {
            nt.push(*tri);
            continue;
        }
        // (the points a + (b - a) i/n + (c - a) j/n, i + j <= n, row by row)
        let base = nv.len() as u32;
        let mut row = Vec::with_capacity(n as usize + 1);
        for j in 0..=n {
            row.push(nv.len() as u32 - base);
            for i in 0..=(n - j) {
                let p = a + (b - a) * (i as f32 / n as f32) + (c - a) * (j as f32 / n as f32);
                nv.push(p.into());
            }
        }
        let at = |i: u32, j: u32| base + row[j as usize] + i;
        for j in 0..n {
            for i in 0..(n - j) {
                nt.push([at(i, j), at(i + 1, j), at(i, j + 1)]);
                if i + 1 < n - j {
                    nt.push([at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
                }
            }
        }
    }
    (nv, nt)
}

/// A solid that is an outline stood between two heights (a sidewalk's slab, an island's), wider
/// than `cell` m, cut into hulls a `cell` m square each, each set on the ground where it stands; any
/// other solid set on the ground point by point. None of it within the hills' reach is left as it
/// was.
fn draped_solid(hills: &Hills, pts: &[[f32; 3]], cell: f32) -> Vec<Vec<[f32; 3]>> {
    let lift = |p: &[f32; 3]| [p[0], p[1] + hills.height(p[0], p[2]), p[2]];
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in pts {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let two = pts
        .iter()
        .all(|p| (p[1] - lo[1]).abs() < 1e-3 || (p[1] - hi[1]).abs() < 1e-3);
    let wide = (hi[0] - lo[0]).max(hi[2] - lo[2]) > cell * 1.5;
    if !(two && wide && hills.near(lo[0], lo[2], hi[0], hi[2])) {
        return vec![pts.iter().map(lift).collect()];
    }
    // its outline: the hull of its points seen from above (monotone chain), anticlockwise
    let mut flat: Vec<[f32; 2]> = pts.iter().map(|p| [p[0], p[2]]).collect();
    flat.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    flat.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4);
    let cross = |o: [f32; 2], a: [f32; 2], b: [f32; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut ring: Vec<[f32; 2]> = Vec::new();
    for pass in 0..2 {
        let start = ring.len();
        let order: Vec<[f32; 2]> = if pass == 0 {
            flat.clone()
        } else {
            flat.iter().rev().copied().collect()
        };
        for p in order {
            while ring.len() >= start + 2
                && cross(ring[ring.len() - 2], ring[ring.len() - 1], p) <= 0.0
            {
                ring.pop();
            }
            ring.push(p);
        }
        ring.pop();
    }
    if ring.len() < 3 {
        return vec![pts.iter().map(lift).collect()];
    }
    let (top, bottom) = (hi[1], lo[1]);
    let mut out = Vec::new();
    let mut x = (lo[0] / cell).floor() * cell;
    while x < hi[0] {
        let mut z = (lo[2] / cell).floor() * cell;
        while z < hi[2] {
            let mut piece = super::streets::clip_to(&ring, [x, z, x + cell, z + cell]);
            // (its points a millimetre apart at least, and not a sliver: Jolt makes no hull of
            // points all but in a plane)
            piece.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3);
            if piece.len() > 3
                && (piece[0][0] - piece[piece.len() - 1][0]).abs() < 1e-3
                && (piece[0][1] - piece[piece.len() - 1][1]).abs() < 1e-3
            {
                piece.pop();
            }
            let area = (0..piece.len())
                .map(|k| {
                    let (p, q) = (piece[k], piece[(k + 1) % piece.len()]);
                    p[0] * q[1] - q[0] * p[1]
                })
                .sum::<f32>()
                .abs()
                / 2.0;
            let (mut w0, mut w1) = ([f32::MAX; 2], [f32::MIN; 2]);
            for q in &piece {
                for k in 0..2 {
                    w0[k] = w0[k].min(q[k]);
                    w1[k] = w1[k].max(q[k]);
                }
            }
            let thin = area / (w1[0] - w0[0]).max(w1[1] - w0[1]).max(1e-3) < 0.02;
            if piece.len() >= 3 && area > 0.01 && !thin {
                out.push(
                    piece
                        .iter()
                        .flat_map(|q| {
                            let g = hills.height(q[0], q[1]);
                            [mm([q[0], top + g, q[1]]), mm([q[0], bottom + g, q[1]])]
                        })
                        .collect(),
                );
            }
            z += cell;
        }
        x += cell;
    }
    out
}

/// A box's four sides laid over the ground as its top is (`draped_top`), added to the surface `v`,
/// `t`: each cut into pieces about `cell` m, from its top down to its bottom, facing out.
fn draped_sides(
    hills: &Hills,
    b: [f32; 6],
    cell: f32,
    v: &mut Vec<[f32; 3]>,
    t: &mut Vec<[u32; 3]>,
) {
    let mid = Vec3::new((b[0] + b[3]) / 2.0, 0.0, (b[2] + b[5]) / 2.0);
    let corners = [[b[0], b[2]], [b[3], b[2]], [b[3], b[5]], [b[0], b[5]]];
    for k in 0..4 {
        let (p, q) = (corners[k], corners[(k + 1) % 4]);
        let len = ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)).sqrt();
        let n = (len / cell).ceil().max(1.0) as usize;
        let edge_mid = Vec3::new((p[0] + q[0]) / 2.0, 0.0, (p[1] + q[1]) / 2.0);
        let out = (edge_mid - mid).normalize_or_zero();
        for i in 0..n {
            let at = |f: f32| [p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f];
            let (a, c) = (at(i as f32 / n as f32), at((i + 1) as f32 / n as f32));
            let (ga, gc) = (hills.height(a[0], a[1]), hills.height(c[0], c[1]));
            let base = v.len() as u32;
            v.extend([
                [a[0], b[4] + ga, a[1]],
                [c[0], b[4] + gc, c[1]],
                [c[0], b[1] + gc, c[1]],
                [a[0], b[1] + ga, a[1]],
            ]);
            let (pa, pb, pc) = (
                Vec3::from(v[base as usize]),
                Vec3::from(v[base as usize + 1]),
                Vec3::from(v[base as usize + 2]),
            );
            if (pb - pa).cross(pc - pa).dot(out) >= 0.0 {
                t.push([base, base + 1, base + 2]);
                t.push([base, base + 2, base + 3]);
            } else {
                t.push([base, base + 2, base + 1]);
                t.push([base, base + 3, base + 2]);
            }
        }
    }
}

/// Whether a box is a thin flat on the ground (a street's paint, a paving, a slab): laid over the
/// ground rather than set down whole.
fn is_flat(b: &[f32; 6]) -> bool {
    let (w, h, d) = (b[3] - b[0], b[4] - b[1], b[5] - b[2]);
    h <= 0.35 && b[1] <= 0.3 && w.max(d) >= 1.5
}

impl Gen {
    /// Everything the town made set on the ground of `hills` (see the module's note).
    pub(super) fn drape(&mut self, hills: &Hills) {
        self.drape_with(hills, true);
    }

    /// A plot's town set on the ground (in its own frame, `hills` framed so, before it is turned
    /// into place): as `drape`, but with no places of the town's on it.
    pub(super) fn drape_plot(&mut self, hills: &Hills) {
        self.drape_with(hills, false);
    }

    fn drape_with(&mut self, hills: &Hills, places_here: bool) {
        let h = |x: f32, z: f32| hills.height(x, z);
        let n = self.c.parts.len();
        // the rooms (D-186's addition), each set down level with the street at its doors: their
        // footprints, where each is set down and the lowest ground under it (none with the doors
        // off: as D-186 laid them)
        let rooms: Vec<([f32; 4], f32, f32)> = if hills.doors {
            self.room_levels(hills)
        } else {
            Vec::new()
        };
        // a room's (up, lo) for what lies within its walls, its trims and its roof's band
        let room_of = |r: Option<[f32; 4]>| {
            let r = r?;
            rooms
                .iter()
                .find(|(f, _, _)| {
                    r[0] >= f[0] - ROOM_PAD
                        && r[2] <= f[2] + ROOM_PAD
                        && r[1] >= f[1] - ROOM_PAD
                        && r[3] <= f[3] + ROOM_PAD
                })
                .map(|&(_, up, lo)| (up, lo))
        };
        // and for what stands in one or hangs on its walls, at (x, y, z) as built
        let room_at = |x: f32, y: f32, z: f32| {
            rooms
                .iter()
                .find(|(f, _, _)| {
                    let pad = if y > 1.0 { ROOM_REACH } else { 0.05 };
                    x >= f[0] - pad && x <= f[2] + pad && z >= f[1] - pad && z <= f[3] + pad
                })
                .map(|&(_, up, _)| up)
        };
        // which parts are a thing's (set down whole at its anchor's ground, or with the room it
        // stands in or hangs on)
        let mut of_thing: Vec<Option<f32>> = vec![None; n];
        let thing_up: Vec<Option<f32>> = self
            .c
            .things
            .iter()
            .map(|t| {
                t.anchor
                    .map(|a| room_at(a.x, a.y, a.z).unwrap_or_else(|| h(a.x, a.z)))
            })
            .collect();
        for (t, up) in self.c.things.iter().zip(&thing_up) {
            let Some(up) = *up else {
                continue;
            };
            for i in t.made.parts.0..t.made.parts.1.min(n) {
                of_thing[i] = Some(up);
            }
        }
        // the buildings' footprints, each set down whole at its middle's ground: the generated
        // ones', and the places' in the town (the court house, the burger place, the corner
        // building, the billboard: where their sites set them down); with the doors, the rooms
        // first (the court house, the burger place and the corner building among them)
        let (court, middle) = (self.c.sites.court, self.c.sites.middle);
        let mut places = Vec::new();
        if places_here {
            if !hills.doors {
                places.extend([
                    court.rect(north::COURT_HOUSE),
                    court.rect([PLACES_BLOCK[0], 0.0, PLACES_BLOCK[2], PLACES_BLOCK[3]]),
                    middle.rect(corner::CORNER),
                ]);
            }
            if let Some(b) = &self.c.billboard {
                places.push(b.rect);
            }
        }
        let foot: Vec<([f32; 4], f32, f32)> = rooms
            .iter()
            .copied()
            .chain(self.c.foot.iter().chain(places.iter()).map(|f| {
                let (lo, _) = hills.range(*f);
                (*f, h((f[0] + f[2]) / 2.0, (f[1] + f[3]) / 2.0), lo)
            }))
            .collect();
        let foot_of = |x: f32, z: f32| {
            foot.iter()
                .find(|(f, _, _)| {
                    x >= f[0] - 0.05 && x <= f[2] + 0.05 && z >= f[1] - 0.05 && z <= f[3] + 0.05
                })
                .map(|&(_, up, lo)| (up, lo))
        };
        // (and the bus stops' platforms, laid over the ground as the sidewalk they stand out from
        // is: set down whole, a 5 m platform's uphill end stood 0.19 m over it, a step anyone
        // takes without climbing)
        let laid: Vec<[f32; 4]> = self
            .c
            .raised
            .iter()
            .filter(|m| matches!(m.kind, raised::RaisedKind::BusStop))
            .map(|m| m.rect)
            .collect();
        let in_laid = |x0: f32, z0: f32, x1: f32, z1: f32| {
            laid.iter().any(|r| {
                x0 >= r[0] - 0.05 && x1 <= r[2] + 0.05 && z0 >= r[1] - 0.05 && z1 <= r[3] + 0.05
            })
        };
        let mut hulls: Vec<Vec<[f32; 3]>> = Vec::new();
        for i in 0..n {
            // (beyond the hills, as it was)
            if bounds(&self.c.parts[i]).is_none_or(|r| !hills.near(r[0], r[1], r[2], r[3])) {
                continue;
            }
            let part = std::mem::replace(&mut self.c.parts[i], Part::Gone);
            // (a room's part, with the doors: set down with it, never laid)
            let in_room = room_of(bounds(&part));
            self.c.parts[i] = match part {
                Part::Box { b, s, .. }
                    if of_thing[i].is_none()
                        && in_room.is_none()
                        && (is_flat(&b)
                            || (b[1] <= 0.3 && b[4] <= 0.6 && in_laid(b[0], b[2], b[3], b[5]))) =>
                {
                    // laid over the ground: its top a surface, solid down to under the ground as
                    // the box was (hulls a cell each), its sides gone under it
                    let (mut v, mut t) = draped_top(hills, b, CELL);
                    hulls.extend(cell_hulls(&v, &t, b[4] - b[1] + 0.3));
                    // (a bus stop's platform, standing out of the sidewalk: its sides too)
                    if !is_flat(&b) {
                        draped_sides(hills, b, CELL, &mut v, &mut t);
                    }
                    Part::Surface { v, t, lift: 0.0, s }
                }
                Part::Box {
                    mut b,
                    s,
                    cell,
                    bottom,
                } => {
                    let (cx, cz) = ((b[0] + b[3]) / 2.0, (b[2] + b[5]) / 2.0);
                    let (up, lo) = match of_thing[i] {
                        Some(up) => (up, None),
                        None => match in_room.or_else(|| foot_of(cx, cz)) {
                            Some((up, lo)) => (up, Some(lo)),
                            None => (h(cx, cz), Some(hills.range([b[0], b[2], b[3], b[5]]).0)),
                        },
                    };
                    let on_ground = b[1] <= 0.3;
                    b[1] += up;
                    b[4] += up;
                    // (one standing on the ground reaches down to the lowest ground under it)
                    if on_ground && let Some(lo) = lo {
                        b[1] = b[1].min(lo - 0.2);
                    }
                    Part::Box { b, s, cell, bottom }
                }
                Part::Rbox {
                    c,
                    h: hh,
                    q,
                    s,
                    skin,
                } => {
                    // (a kerb's slope: a thin plank by the ground, laid over it as a surface)
                    let rot = Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize();
                    let thin = hh[0].min(hh[1]).min(hh[2]) <= 0.15 && c[1] <= 0.4;
                    if thin && of_thing[i].is_none() && in_room.is_none() {
                        // its four corners on the face that looks most up
                        let axes = [rot * Vec3::X, rot * Vec3::Y, rot * Vec3::Z];
                        let k = (0..3)
                            .max_by(|&a, &b| axes[a].y.abs().total_cmp(&axes[b].y.abs()))
                            .unwrap_or(1);
                        let up_axis = if axes[k].y >= 0.0 { axes[k] } else { -axes[k] };
                        let (ia, ib) = match k {
                            0 => (1, 2),
                            1 => (0, 2),
                            _ => (0, 1),
                        };
                        let centre = Vec3::from(c) + up_axis * hh[k];
                        let (ea, eb) = (axes[ia] * hh[ia], axes[ib] * hh[ib]);
                        // (cut into cells along it: one straight plank 60 m long stood off the
                        // ground's curve by 0.13 m in its middle)
                        let (v, t) = draped_grid(hills, centre - ea - eb, ea * 2.0, eb * 2.0, CELL);
                        // (solid as the plank was)
                        hulls.extend(cell_hulls(&v, &t, 2.0 * hh[k] + 0.2));
                        Part::Surface { v, t, lift: 0.0, s }
                    } else {
                        let up = of_thing[i]
                            .or_else(|| in_room.map(|f| f.0))
                            .or_else(|| foot_of(c[0], c[2]).map(|f| f.0))
                            .unwrap_or_else(|| h(c[0], c[2]));
                        Part::Rbox {
                            c: [c[0], c[1] + up, c[2]],
                            h: hh,
                            q,
                            s,
                            skin,
                        }
                    }
                }
                Part::Quad {
                    p0, u, v, n: nn, s, ..
                } if of_thing[i].is_none()
                    && in_room.is_none()
                    && nn[1] > 0.99
                    && u[1].abs() < 1e-3
                    && v[1].abs() < 1e-3
                    && (p0[1] <= 0.3
                        || (p0[1] <= 0.6 && {
                            let (a, b) = (p0[0] + u[0] + v[0], p0[2] + u[2] + v[2]);
                            in_laid(p0[0].min(a), p0[2].min(b), p0[0].max(a), p0[2].max(b))
                        }))
                    && foot_of(p0[0] + (u[0] + v[0]) / 2.0, p0[2] + (u[2] + v[2]) / 2.0)
                        .is_none() =>
                {
                    // a flat on the ground (the town's asphalt, a street's paint, a paving): laid
                    // over it (the asphalt solid as the ground, as a surface of it is)
                    let (v, t) =
                        draped_grid(hills, Vec3::from(p0), Vec3::from(u), Vec3::from(v), CELL);
                    // (and with the doors, D-186's addition, solid under it a metre deep, a hull a
                    // cell: the surface alone has no inside, and a severed piece made one body
                    // half in it, or a torn panel, fell through to the ground 3 m under the town,
                    // where the trash trucks lost it)
                    if hills.doors && (s == "asphalt" || s == "dirt") {
                        hulls.extend(cell_hulls(&v, &t, 1.0).into_iter().filter(|h| {
                            bounds_of(h).is_some_and(|r| near(r[0], r[1], r[2], r[3]))
                        }));
                        // (the hulls alone are what collides there, the surface only drawn: the
                        // two at one height, every cell's seam twice over, tripped zombies)
                        self.c.mesh_off.push(i);
                    }
                    Part::Surface { v, t, lift: 0.0, s }
                }
                Part::Quad {
                    p0,
                    u,
                    v,
                    n: nn,
                    s,
                    cell,
                } => {
                    let m = Vec3::from(p0) + (Vec3::from(u) + Vec3::from(v)) * 0.5;
                    let up = of_thing[i]
                        .or_else(|| in_room.map(|f| f.0))
                        .or_else(|| foot_of(m.x, m.z).map(|f| f.0))
                        .unwrap_or_else(|| h(m.x, m.z));
                    Part::Quad {
                        p0: [p0[0], p0[1] + up, p0[2]],
                        u,
                        v,
                        n: nn,
                        s,
                        cell,
                    }
                }
                Part::Cyl {
                    x,
                    y,
                    z,
                    r,
                    h: hh,
                    sides,
                    s,
                    cap,
                    bottom,
                } => {
                    let up = of_thing[i]
                        .or_else(|| in_room.map(|f| f.0))
                        .or_else(|| foot_of(x, z).map(|f| f.0))
                        .unwrap_or_else(|| h(x, z));
                    Part::Cyl {
                        x,
                        y: y + up,
                        z,
                        r,
                        h: hh,
                        sides,
                        s,
                        cap,
                        bottom,
                    }
                }
                Part::Cone {
                    x,
                    y,
                    z,
                    r,
                    h: hh,
                    sides,
                    s,
                    base,
                } => {
                    let up = of_thing[i]
                        .or_else(|| in_room.map(|f| f.0))
                        .or_else(|| foot_of(x, z).map(|f| f.0))
                        .unwrap_or_else(|| h(x, z));
                    Part::Cone {
                        x,
                        y: y + up,
                        z,
                        r,
                        h: hh,
                        sides,
                        s,
                        base,
                    }
                }
                Part::Surface { v, t, lift, s } if in_room.is_some() => {
                    // (a room's, set down with it)
                    let up = in_room.map_or(0.0, |f| f.0);
                    Part::Surface {
                        v: v.iter().map(|p| [p[0], p[1] + up, p[2]]).collect(),
                        t,
                        lift,
                        s,
                    }
                }
                Part::Surface { v, t, lift, s } => {
                    // (cut fine first, so it follows the ground between its points)
                    let (v, t) = finer(hills, &v, &t, CELL);
                    Part::Surface {
                        v: v.iter()
                            .map(|p| [p[0], p[1] + h(p[0], p[2]), p[2]])
                            .collect(),
                        t,
                        lift,
                        s,
                    }
                }
                Part::Corner {
                    x,
                    z,
                    r,
                    w,
                    h: hh,
                    a0,
                    sides,
                    s,
                    span,
                } => {
                    // (a round corner laid over the ground as a surface: its flat in rings and its
                    // slope, as the page draws one)
                    let pt = |a: f32, rr: f32, y: f32| {
                        let (px, pz) = (x + a.cos() * rr, z + a.sin() * rr);
                        [px, y + h(px, pz), pz]
                    };
                    let ri = r - w;
                    let mut v: Vec<[f32; 3]> = Vec::new();
                    let mut t: Vec<[u32; 3]> = Vec::new();
                    let mut tri = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| {
                        let k = v.len() as u32;
                        v.extend([a, b, c]);
                        let up = (Vec3::from(b) - Vec3::from(a))
                            .cross(Vec3::from(c) - Vec3::from(a))
                            .y
                            > 0.0;
                        t.push(if up {
                            [k, k + 1, k + 2]
                        } else {
                            [k, k + 2, k + 1]
                        });
                    };
                    for k in 0..sides {
                        let a0k = a0 + k as f32 / sides as f32 * span;
                        let a1k = a0 + (k + 1) as f32 / sides as f32 * span;
                        tri([x, hh + h(x, z), z], pt(a1k, ri, hh), pt(a0k, ri, hh));
                        let (o1, o0, i0, i1) = (
                            pt(a1k, r, 0.0),
                            pt(a0k, r, 0.0),
                            pt(a0k, ri, hh),
                            pt(a1k, ri, hh),
                        );
                        tri(o1, o0, i0);
                        tri(o1, i0, i1);
                    }
                    // (solid as the corner was: the hull of its points and under them)
                    hulls.push(
                        v.iter()
                            .flat_map(|p| [*p, [p[0], p[1] - hh - 0.3, p[2]]])
                            .collect(),
                    );
                    Part::Surface { v, t, lift: 0.0, s }
                }
                Part::Gone => Part::Gone,
            };
        }
        // the rooms' floors and the steps up to their doors (D-186's addition)
        if hills.doors {
            self.room_steps(hills, &rooms, places_here, &mut hulls);
        }
        // (every laid point to the millimetre)
        for part in self.c.parts.iter_mut() {
            if let Part::Surface { v, .. } = part
                && bounds_of(v).is_some_and(|r| hills.near(r[0], r[1], r[2], r[3]))
            {
                for p in v.iter_mut() {
                    *p = mm(*p);
                }
            }
        }
        for hull in hulls.iter_mut() {
            for p in hull.iter_mut() {
                *p = mm(*p);
            }
        }
        // what lights, glows and stands with the parts (with a room it hangs on)
        let up_of = |x: f32, y: f32, z: f32| {
            room_at(x, y, z)
                .or_else(|| foot_of(x, z).map(|f| f.0))
                .unwrap_or_else(|| h(x, z))
        };
        for l in self.c.lights.iter_mut() {
            l.y += up_of(l.x, l.y, l.z);
        }
        for e in self.c.emis.iter_mut() {
            for p in e.p.chunks_mut(3) {
                p[1] += up_of(p[0], p[1], p[2]);
            }
        }
        for g in self.c.halos.iter_mut() {
            for p in g.p.chunks_mut(3) {
                p[1] += up_of(p[0], p[1], p[2]);
            }
        }
        for s in self.c.signs.iter_mut() {
            s.y += up_of(s.x, s.y, s.z);
        }
        for g in self.c.glow_boxes.iter_mut() {
            let up = up_of((g[0] + g[3]) / 2.0, g[4], (g[2] + g[5]) / 2.0);
            g[1] += up;
            g[4] += up;
        }
        for (t, up) in self.c.things.iter_mut().zip(&thing_up) {
            t.anchor = t.anchor.map(|a| a + Vec3::Y * up.unwrap_or(0.0));
        }
        for p in self.c.posts.iter_mut() {
            let up = h(p.base.x, p.base.z);
            p.base.y += up;
            p.head.y += up;
            if let Some(h2) = p.head2.as_mut() {
                h2.y += up;
            }
        }
        for b in self.c.barrels.iter_mut() {
            b.at.y += h(b.at.x, b.at.z);
        }
        for k in self.c.cars.iter_mut() {
            k.at.y += h(k.at.x, k.at.z);
        }
        for k in self.c.crates.iter_mut() {
            k.y += h(k.x, k.z);
        }
        // (the solids: one stood between two heights cut into cells and each set on the ground,
        // as its surface was cut; the ramps', last, set on it point by point)
        let ramps = self.c.solids.len().saturating_sub(self.c.ramps.len());
        let solids = std::mem::take(&mut self.c.solids);
        for (k, s) in solids.into_iter().enumerate() {
            if k < ramps {
                self.c.solids.extend(draped_solid(hills, &s, CELL));
            } else {
                self.c.solids.push(
                    s.iter()
                        .map(|p| [p[0], p[1] + h(p[0], p[2]), p[2]])
                        .collect(),
                );
            }
        }
        // (and the hulls of what was laid over the ground, already on it: before the ramps', which
        // stay last)
        let at = self.c.solids.len().saturating_sub(self.c.ramps.len());
        self.c.solids.splice(at..at, hulls);
        for o in self.c.homes.iter_mut() {
            o.at[1] += h(o.at[0], o.at[2]);
        }
        for p in self.c.parked.iter_mut() {
            p.at.y += h(p.at.x, p.at.z);
        }
        for w in self.c.wrecks.iter_mut() {
            w.0.y += h(w.0.x, w.0.z);
        }
        for c in self.c.cops.iter_mut() {
            c.at.y += h(c.at.x, c.at.z);
        }
        for a in self.c.alleys.iter_mut() {
            for e in a.ends.iter_mut() {
                e.y += h(e.x, e.z);
            }
            for w in a.walls.iter_mut() {
                let up = h((w[0] + w[3]) / 2.0, (w[2] + w[5]) / 2.0);
                w[1] += up;
                w[4] += up;
            }
        }
        for r in self.c.raised.iter_mut() {
            let up = h(r.face.x, r.face.z);
            r.face.y += up;
            r.ground += up;
        }
        // the places' records, as their buildings went
        let up_at = |x: f32, z: f32| foot_of(x, z).map_or_else(|| h(x, z), |f| f.0);
        if let Some(c) = self.c.court.as_mut() {
            let up = up_at((c.hall[0] + c.hall[2]) / 2.0, (c.hall[1] + c.hall[3]) / 2.0);
            for k in c.kiosks.iter_mut() {
                k.screen[1] += up;
            }
            c.switch.y += up;
            c.floor += up;
            for d in c.doors.iter_mut() {
                d.y += up;
            }
        }
        if let Some(d) = self.c.diner.as_mut() {
            let up = up_at(d.window[0], d.window[2]);
            d.window[1] += up;
            d.worker[1] += up;
        }
        if let Some(b) = self.c.billboard.as_mut() {
            let up = up_at((b.rect[0] + b.rect[2]) / 2.0, (b.rect[1] + b.rect[3]) / 2.0);
            for x in b.boxes.iter_mut() {
                x[1] += up;
                x[4] += up;
            }
            b.screen.y += up;
            b.anchor.y += up;
        }
        // and the rest of what has a place in the town: the helipads on their roofs, the
        // chargers, the auto shop's kiosk, where players start, the loose things
        for p in self.c.helipads.iter_mut() {
            p.at[1] += up_at(p.at[0], p.at[2]);
        }
        for k in self.c.chargers.iter_mut() {
            let up = up_at(k.at[0], k.at[2]);
            k.at[1] += up;
            k.plug[1] += up;
        }
        if let Some(sh) = self.c.shop.as_mut() {
            sh.kiosk[1] += up_at(sh.kiosk[0], sh.kiosk[2]);
        }
        for p in [&mut self.c.spawn, &mut self.c.start] {
            p[1] += h(p[0], p[2]);
        }
        if let Some(p) = self.c.crystal.as_mut() {
            p[1] += up_at(p[0], p[2]);
        }
        for (_, p, _) in self.c.start_cars.iter_mut() {
            p[1] += h(p[0], p[2]);
        }
        for l in self.c.loose.iter_mut() {
            l.at.y += h(l.at.x, l.at.z);
        }
    }

    /// A building one walks into and its doors (D-186's addition), on the lot or plot being built.
    pub(super) fn room(&mut self, rect: [f32; 4], floor: f32, doors: Vec<Doorway>) {
        self.c.rooms.push(Room {
            rect,
            floor,
            open: None,
            doors,
            owner: self.owner,
            up: None,
            frame: None,
        });
    }

    /// Each room's footprint, where it is set down and the lowest ground under it (D-186's
    /// addition): level with the street before its highest door, or over the ground under it
    /// where that rises higher, so its floor is never under the block's top; beyond the hills,
    /// where it was built. Kept in the room (`Room::up`).
    fn room_levels(&mut self, hills: &Hills) -> Vec<([f32; 4], f32, f32)> {
        self.c
            .rooms
            .iter_mut()
            .map(|r| {
                let f = r.rect;
                if !hills.near(f[0], f[1], f[2], f[3]) {
                    r.up = Some(0.0);
                    return (f, 0.0, 0.0);
                }
                let (lo, _) = hills.range_by(f, 0.5);
                let (_, hi) = hills.range_by(r.open.unwrap_or(f), 0.5);
                let street = r
                    .doors
                    .iter()
                    .map(|d| {
                        let p = d.at + d.out * (d.reach + 0.3);
                        hills.height(p.x, p.z)
                    })
                    .fold(f32::MIN, f32::max);
                let over = hi - (r.floor - KERB_HEIGHT).max(0.0);
                let up = (street.max(over) * 1000.0).round() / 1000.0;
                r.up = Some(up);
                (f, up, lo)
            })
            .collect()
    }

    /// The rooms' floors made level and solid, and steps built before every door whose street is
    /// lower than its floor by more than `LEVEL_WITHIN` (D-186's addition): their hulls with the
    /// lot's part a room stands on (`City::room_solids`, a lot's room in the town) or with the
    /// town's (`hulls`), their faces drawn with the floor behind the door.
    fn room_steps(
        &mut self,
        hills: &Hills,
        levels: &[([f32; 4], f32, f32)],
        places_here: bool,
        hulls: &mut Vec<Vec<[f32; 3]>>,
    ) {
        let h = |p: Vec3| hills.height(p.x, p.z);
        // each door's floor behind it, found before any is drawn over
        let mut floors: Vec<Vec<Option<usize>>> = Vec::new();
        for (r, &(_, up, _)) in self.c.rooms.iter().zip(levels) {
            floors.push(
                r.doors
                    .iter()
                    .map(|d| self.floor_part(d.at - d.out * 0.5, up + r.floor))
                    .collect(),
            );
        }
        let mut drawn: BTreeMap<usize, (Vec<[f32; 3]>, Vec<[u32; 3]>)> = BTreeMap::new();
        for ri in 0..self.c.rooms.len() {
            let (f, up, lo) = levels[ri];
            if !hills.near(f[0], f[1], f[2], f[3]) {
                continue;
            }
            let room = self.c.rooms[ri].clone();
            let mut mine: Vec<Vec<[f32; 3]>> = Vec::new();
            // its floor, level and solid from under the ground to the block's top where it stood
            if room.floor <= KERB_HEIGHT + 0.01 {
                let c = [[f[0], f[1]], [f[2], f[1]], [f[2], f[3]], [f[0], f[3]]];
                mine.push(
                    c.iter()
                        .flat_map(|q| [[q[0], lo - 0.3, q[1]], [q[0], up + KERB_HEIGHT, q[1]]])
                        .collect(),
                );
            }
            for (di, d) in room.doors.iter().enumerate() {
                let along = d.along();
                let half = d.wide / 2.0 + STEP_SIDE;
                let foot = d.at.with_y(0.0);
                let at = |o: f32, s: f32| foot + d.out * (d.reach + o) + along * s;
                // the street's lowest across the steps' width, `o` out from where it meets it
                let low = |o: f32| {
                    let n = (2.0 * half / 0.25).ceil() as usize;
                    (0..=n)
                        .map(|k| h(at(o, -half + 2.0 * half * k as f32 / n as f32)))
                        .fold(f32::MAX, f32::min)
                };
                if up - low(0.3) <= LEVEL_WITHIN {
                    continue;
                }
                // as many risers as keep each at most `RISER_MOST` where the bottom step meets the
                // street at its lowest
                let mut n = 1usize;
                let rise = loop {
                    let worst = up - low(LANDING + (n - 1) as f32 * TREAD);
                    if worst / n as f32 <= RISER_MOST || n >= 12 {
                        break worst / n as f32;
                    }
                    n += 1;
                };
                let (v, t) = drawn
                    .entry(floors[ri][di].unwrap_or(usize::MAX))
                    .or_default();
                let mut quad = |a: Vec3, b: Vec3, c: Vec3, e: Vec3, facing: Vec3| {
                    let k = v.len() as u32;
                    v.extend([a, b, c, e].map(|p| mm(p.into())));
                    if (b - a).cross(c - a).dot(facing) >= 0.0 {
                        t.extend([[k, k + 1, k + 2], [k, k + 2, k + 3]]);
                    } else {
                        t.extend([[k, k + 2, k + 1], [k, k + 3, k + 2]]);
                    }
                };
                for i in 0..n {
                    let top = up + KERB_HEIGHT - i as f32 * rise;
                    let (o0, o1) = (0.0, LANDING + i as f32 * TREAD);
                    let ground = [
                        at(o0, -half),
                        at(o1, -half),
                        at(o1, half),
                        at(o0, half),
                        at((o0 + o1) / 2.0, 0.0),
                    ]
                    .iter()
                    .map(|&p| h(p))
                    .fold(f32::MAX, f32::min);
                    let bottom = ground + KERB_HEIGHT - 0.4;
                    let corners = [at(o0, -half), at(o1, -half), at(o1, half), at(o0, half)];
                    mine.push(
                        corners
                            .iter()
                            .flat_map(|p| [mm(p.with_y(bottom).into()), mm(p.with_y(top).into())])
                            .collect(),
                    );
                    // drawn: its tread (out from the step over it), its riser, its sides
                    let t0 = if i == 0 {
                        o0
                    } else {
                        LANDING + (i - 1) as f32 * TREAD
                    };
                    let y = |p: Vec3, y: f32| p.with_y(y);
                    quad(
                        y(at(t0, -half), top),
                        y(at(o1, -half), top),
                        y(at(o1, half), top),
                        y(at(t0, half), top),
                        Vec3::Y,
                    );
                    quad(
                        y(at(o1, -half), bottom),
                        y(at(o1, half), bottom),
                        y(at(o1, half), top),
                        y(at(o1, -half), top),
                        d.out,
                    );
                    for side in [-1.0f32, 1.0] {
                        quad(
                            y(at(o0, side * half), bottom),
                            y(at(o1, side * half), bottom),
                            y(at(o1, side * half), top),
                            y(at(o0, side * half), top),
                            along * side,
                        );
                    }
                }
                self.c.rooms[ri].doors[di].steps = vec![rise; n];
                self.c.rooms[ri].doors[di].drawn = floors[ri][di].is_some();
            }
            // its hulls: with a part of its lot's in the town, so they go with it, else the town's
            let key = floors[ri].iter().flatten().next().copied();
            match (places_here, room.owner, key) {
                (true, Some(Owner::Lot(_)), Some(k)) => self.c.room_solids.push((k, mine)),
                _ => hulls.extend(mine),
            }
        }
        // the steps drawn with the floor behind their door: the floor's flat made a surface of its
        // own cells (as the page cuts a lit flat) with the steps' faces after it
        for (k, (sv, st)) in drawn {
            let Some(part) = self.c.parts.get_mut(k) else {
                continue;
            };
            let (mut v, mut t, s) = match part {
                Part::Quad {
                    p0, u, v, s, cell, ..
                } => {
                    let (a, b) = quad_cells(Vec3::from(*p0), Vec3::from(*u), Vec3::from(*v), *cell);
                    (a, b, s.clone())
                }
                _ => continue,
            };
            let base = v.len() as u32;
            v.extend(sv);
            t.extend(st.iter().map(|q| q.map(|i| i + base)));
            *part = Part::Surface { v, t, lift: 0.0, s };
        }
    }

    /// The floor's flat at `p` (x, z) nearest the height `y`, by its index among the parts: an
    /// upward flat in a floor's colour within half a metre of it.
    fn floor_part(&self, p: Vec3, y: f32) -> Option<usize> {
        self.c
            .parts
            .iter()
            .enumerate()
            .filter_map(|(i, part)| match part {
                Part::Quad { p0, u, v, n, s, .. }
                    if n[1] > 0.99 && FLOOR_SLOTS.contains(&s.as_str()) =>
                {
                    let (o, u, v) = (Vec3::from(*p0), Vec3::from(*u), Vec3::from(*v));
                    // (p − o = a u + b v, seen from above)
                    let det = u.x * v.z - u.z * v.x;
                    if det.abs() < 1e-6 {
                        return None;
                    }
                    let (dx, dz) = (p.x - o.x, p.z - o.z);
                    let a = (dx * v.z - dz * v.x) / det;
                    let b = (u.x * dz - u.z * dx) / det;
                    let off = (o.y - y).abs();
                    ((0.0..=1.0).contains(&a) && (0.0..=1.0).contains(&b) && off < 0.5)
                        .then_some((i, off))
                }
                _ => None,
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
}

/// A flat (`p0` along `u` and `v`) as a surface of cells about `cell` m, each facing the way it did.
fn quad_cells(p0: Vec3, u: Vec3, v: Vec3, cell: f32) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let nu = (u.length() / cell.max(0.1)).ceil().max(1.0) as u32;
    let nv = (v.length() / cell.max(0.1)).ceil().max(1.0) as u32;
    let mut pts = Vec::with_capacity(((nu + 1) * (nv + 1)) as usize);
    for j in 0..=nv {
        for i in 0..=nu {
            pts.push(mm((p0
                + u * (i as f32 / nu as f32)
                + v * (j as f32 / nv as f32))
                .into()));
        }
    }
    let w = nu + 1;
    let mut t = Vec::with_capacity((nu * nv * 2) as usize);
    for j in 0..nv {
        for i in 0..nu {
            let (c00, c10, c11, c01) = (
                j * w + i,
                j * w + i + 1,
                (j + 1) * w + i + 1,
                (j + 1) * w + i,
            );
            t.push([c00, c10, c11]);
            t.push([c00, c11, c01]);
        }
    }
    (pts, t)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D-186: the ground of six towns: no higher or lower than 2 m anywhere, level at the town's
    /// edge, and its steepest slope (sampled every 2 m) under 5%.
    #[test]
    fn the_hills_are_gentle() {
        for seed in [1987u32, 7, 1, 2, 3, 42] {
            let hills = Hills::of(seed);
            let (mut lo, mut hi, mut steep) = (f32::MAX, f32::MIN, 0.0f32);
            let mut x = -REACH;
            while x <= REACH {
                let mut z = -REACH;
                while z <= REACH {
                    let y = hills.height(x, z);
                    lo = lo.min(y);
                    hi = hi.max(y);
                    steep = steep.max(hills.slope(x, z));
                    z += 2.0;
                }
                x += 2.0;
            }
            for t in [-REACH, REACH] {
                for s in [-100.0, 0.0, 100.0] {
                    assert!(hills.height(t, s).abs() < 1e-3 && hills.height(s, t).abs() < 1e-3);
                }
            }
            println!(
                "HILLS seed {seed}: from {lo:.2} to {hi:.2} m, the steepest {:.1}%",
                steep * 100.0
            );
            assert!(lo > -2.05 && hi < 2.05, "seed {seed}: {lo} to {hi}");
            assert!(steep < 0.05, "seed {seed}: {:.1}%", steep * 100.0);
        }
    }
}
