//! Two dark alleys for the spiders (D-100; the owner, 2026-11-04: "spiders should spawn in a
//! couple dark alleys, and mostly prefer darkness").
//!
//! The town has none a spider fits: its feet stand 4.5 m apart, and the town's buildings stand
//! 2 m apart (each a metre inside its lot). So two are made, each a brick wall built `ALLEY_WIDE`
//! m off the long back or side wall of a building, its ends open: the alley is the way between
//! the building and the wall. Where: off a wall at least `LEN_LEAST` m long, on a lot's open
//! ground (nothing standing there, no prop, inside the block's sidewalk, not in the car lot or
//! the hospital's grounds), where it is dark with the new wall there (the town's lights as the
//! page bakes them, `dark::LightMap`): the darkest first, the second `APART` m from it, both
//! `FROM_START` m from where players start. Where no building's wall serves, a wall on both
//! sides. Its parts are the town's last (after the range's), made solid last by the game, so
//! every body is made as it was.

use super::*;

/// The alley wall to wall (m): a spider's feet 4.5 m apart and a metre either side.
pub const ALLEY_WIDE: f32 = 6.5;
/// The wall: how thick and tall (m), and its length (m, the alley's).
const WALL_THICK: f32 = 0.8;
const WALL_HIGH: f32 = 4.4;
const LEN_MOST: f32 = 30.0;
const LEN_LEAST: f32 = 16.0;
/// A wall to build off: a box this tall at least (m) standing on the ground.
const WALL_TALL: f32 = 3.0;
/// Room kept clear about the alley and its walls (m), and from the block's sidewalk.
const CLEAR: f32 = 0.4;
const KERB_CLEAR: f32 = 0.5;
/// Its middle's light at most (the mean along it, from `END_IN` m in from each end) and
/// anywhere along it (`dark::DARK` times this).
const END_IN: f32 = 3.0;
const MOST_OVER: f32 = 2.0;
/// The two alleys this far apart at least (m), and this far from where players start.
const APART: f32 = 60.0;
const FROM_START: f32 = 40.0;

/// A made alley: its two ends' middles on the ground, and its walls' boxes.
#[derive(Clone, Debug)]
pub struct AlleyMark {
    pub ends: [Vec3; 2],
    pub walls: Vec<[f32; 6]>,
}

impl AlleyMark {
    /// Its middle on the ground.
    pub fn middle(&self) -> Vec3 {
        (self.ends[0] + self.ends[1]) * 0.5
    }
}

/// A place an alley could go: its ends' middles, its walls, how lit it is along its middle, how
/// long, and whether it has a wall on both sides.
struct Place {
    ends: [Vec3; 2],
    walls_of: Vec<[f32; 6]>,
    light: f32,
    length: f32,
    pair: bool,
}

fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
}

impl Gen {
    /// The two alleys (`blocks`: each block's x0, z0, x1, z1; `sw` its sidewalk's width).
    pub(super) fn alleys(&mut self, blocks: &[[f32; 4]], sw: f32) {
        // what stands on the ground, as rects (x0, z0, x1, z1): every part over a quarter metre
        // tall, every prop, the car lot, the hospital's grounds, the jump ramps
        let mut taken: Vec<[f32; 4]> = Vec::new();
        let mut walls: Vec<[f32; 6]> = Vec::new();
        for p in &self.c.parts {
            match p {
                Part::Box { b, .. } => {
                    if b[4] > 0.25 && b[1] < 3.0 {
                        taken.push([b[0], b[2], b[3], b[5]]);
                    }
                    if b[1] <= 0.3
                        && b[4] - b[1] >= WALL_TALL
                        && (b[3] - b[0]).min(b[5] - b[2]) >= 0.2
                    {
                        walls.push(*b);
                    }
                }
                Part::Rbox { c, h, q, .. } => {
                    // (its corners turned: its bounds)
                    let rot = Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize();
                    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
                    for k in 0..8 {
                        let corner = Vec3::new(
                            if k & 1 == 0 { -h[0] } else { h[0] },
                            if k & 2 == 0 { -h[1] } else { h[1] },
                            if k & 4 == 0 { -h[2] } else { h[2] },
                        );
                        let p = Vec3::from(*c) + rot * corner;
                        lo = lo.min(p);
                        hi = hi.max(p);
                    }
                    if lo.y < 3.0 && hi.y > 0.25 {
                        taken.push([lo.x, lo.z, hi.x, hi.z]);
                    }
                }
                Part::Cyl { x, z, r, y, h, .. } | Part::Cone { x, z, r, y, h, .. } => {
                    if y + h > 0.25 && *y < 3.0 {
                        taken.push([x - r, z - r, x + r, z + r]);
                    }
                }
                Part::Quad { p0, u, v, .. } => {
                    let ys = [p0[1], p0[1] + u[1], p0[1] + v[1], p0[1] + u[1] + v[1]];
                    if ys.iter().any(|y| *y > 0.25) {
                        let xs = [p0[0], p0[0] + u[0], p0[0] + v[0], p0[0] + u[0] + v[0]];
                        let zs = [p0[2], p0[2] + u[2], p0[2] + v[2], p0[2] + u[2] + v[2]];
                        taken.push([
                            xs.iter().copied().fold(f32::MAX, f32::min),
                            zs.iter().copied().fold(f32::MAX, f32::min),
                            xs.iter().copied().fold(f32::MIN, f32::max),
                            zs.iter().copied().fold(f32::MIN, f32::max),
                        ]);
                    }
                }
                Part::Surface { v, .. } => {
                    if v.iter().any(|q| q[1] > 0.25) {
                        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
                        for q in v {
                            lo = [lo[0].min(q[0]), lo[1].min(q[2])];
                            hi = [hi[0].max(q[0]), hi[1].max(q[2])];
                        }
                        taken.push([lo[0], lo[1], hi[0], hi[1]]);
                    }
                }
                _ => {}
            }
        }
        let around = |p: Vec3, r: f32| [p.x - r, p.z - r, p.x + r, p.z + r];
        taken.extend(self.c.cars.iter().map(|c| around(c.at, 3.0)));
        taken.extend(self.c.wrecks.iter().map(|w| around(w.0, 3.0)));
        taken.extend(self.c.parked.iter().map(|p| around(p.at, 3.0)));
        taken.extend(self.c.crates.iter().map(|c| around(*c, 1.0)));
        taken.extend(self.c.ramps.iter().map(|r| around(r.0, 6.0)));
        taken.extend(
            self.c
                .chargers
                .iter()
                .map(|c| around(Vec3::from(c.at), 1.5)),
        );
        if let Some(l) = &self.c.lot {
            taken.extend(l.ground.iter().copied());
        }
        if let Some(h) = &self.c.hospital {
            taken.extend(h.ground.iter().copied());
            taken.push(h.apron);
            taken.push(h.lobby);
        }
        // (and the plot kept for the court house, built on after the alleys: a layout's darker
        // corners could send one there, D-180)
        if self.insides {
            taken.push(self.c.sites.court.rect(north::COURT_HOUSE));
        }
        let start = Vec3::from(self.c.spawn).with_y(0.0);
        let mut light = crate::dark::LightMap::new(&self.c);
        // an alley from `a` to `b` along one side (`a` to `b` on the wall's face, or the near
        // wall's back), `out` the way across it; `pair`: a wall on both sides
        // (a second search a little less dark if the first found fewer than two: the quarter's
        // lit square block, D-180's stage 4 addition; a town that found two is as it was)
        let mut chosen: Vec<Place> = Vec::new();
        // (the grid's town as it always was, its prints standing: one search)
        let layout = !self.c.layout_blocks.is_empty();
        for (pass, dark) in [crate::dark::DARK, crate::dark::DARK * 1.6]
            .into_iter()
            .enumerate()
        {
            if chosen.len() == 2 || (pass > 0 && !layout) {
                break;
            }
            let mut place = |a: Vec3, b: Vec3, out: Vec3, pair: bool| -> Option<Place> {
                let along = (b - a).normalize();
                let len = a.distance(b);
                let rect =
                    |p: Vec3, q: Vec3| [p.x.min(q.x), p.z.min(q.z), p.x.max(q.x), p.z.max(q.z)];
                let back = if pair { -WALL_THICK } else { 0.05 };
                let reach = ALLEY_WIDE + WALL_THICK + CLEAR;
                let strip = rect(a + out * back, b + out * reach);
                // (inside a block, clear of its sidewalk)
                let inside = blocks.iter().any(|k| {
                    let e = sw + KERB_CLEAR;
                    strip[0] >= k[0] + e
                        && strip[2] <= k[2] - e
                        && strip[1] >= k[1] + e
                        && strip[3] <= k[3] - e
                });
                if !inside {
                    return None;
                }
                // (nothing there, with room about it but on a wall's side)
                let lo = if pair { back - CLEAR } else { back };
                let wide = rect(
                    a - along * CLEAR + out * lo,
                    b + along * CLEAR + out * reach,
                );
                if taken.iter().any(|t| overlaps(*t, wide)) {
                    return None;
                }
                let ends = [a + out * (ALLEY_WIDE / 2.0), b + out * (ALLEY_WIDE / 2.0)];
                if ends.iter().any(|e| e.distance(start) < FROM_START) {
                    return None;
                }
                let box_of = |d0: f32, d1: f32| {
                    let r = rect(a + out * d0, b + out * d1);
                    [r[0], 0.0, r[1], r[2], WALL_HIGH, r[3]]
                };
                let mut walls_of = vec![box_of(ALLEY_WIDE, ALLEY_WIDE + WALL_THICK)];
                if pair {
                    walls_of.push(box_of(-WALL_THICK, 0.0));
                }
                // how dark it is with the walls there
                let n = 8;
                let lights: Vec<f32> = (0..=n)
                    .map(|k| {
                        let t = END_IN + (len - 2.0 * END_IN) * k as f32 / n as f32;
                        light.at_with(ends[0] + along * t, &walls_of)
                    })
                    .collect();
                let mean = lights.iter().sum::<f32>() / lights.len() as f32;
                let most = lights.iter().copied().fold(0.0, f32::max);
                (mean < dark && most < dark * MOST_OVER).then_some(Place {
                    ends,
                    walls_of,
                    light: mean,
                    length: len,
                    pair,
                })
            };
            // off every long wall's faces, a metre at a time along it from its middle
            let mut places: Vec<Place> = Vec::new();
            for w in &walls {
                let faces = [
                    (Vec3::new(w[3], 0.0, w[2]), Vec3::Z, w[5] - w[2], Vec3::X),
                    (Vec3::new(w[0], 0.0, w[2]), Vec3::Z, w[5] - w[2], -Vec3::X),
                    (Vec3::new(w[0], 0.0, w[5]), Vec3::X, w[3] - w[0], Vec3::Z),
                    (Vec3::new(w[0], 0.0, w[2]), Vec3::X, w[3] - w[0], -Vec3::Z),
                ];
                for (o, along, flen, out) in faces {
                    'face: for len in [LEN_MOST, (LEN_MOST + LEN_LEAST) / 2.0, LEN_LEAST] {
                        let len = len.min(flen - 2.0);
                        if len < LEN_LEAST {
                            continue;
                        }
                        let steps = (flen - len).floor() as i32;
                        let mut offs: Vec<f32> =
                            (0..=steps).map(|k| k as f32 - steps as f32 / 2.0).collect();
                        offs.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
                        for off in offs {
                            let m = o + along * (flen / 2.0 + off);
                            let (a, b) = (m - along * (len / 2.0), m + along * (len / 2.0));
                            if let Some(p) = place(a, b, out, false) {
                                places.push(p);
                                break 'face;
                            }
                        }
                    }
                }
            }
            // and where no wall serves, a wall on both sides, on open ground in a block, every 2 m
            // (or where those found all stand within `APART` of the first: the quarter's, D-180's
            // stage 4 addition)
            let apart = places.iter().any(|p| {
                let m = (p.ends[0] + p.ends[1]) * 0.5;
                places
                    .iter()
                    .any(|q| ((q.ends[0] + q.ends[1]) * 0.5).distance(m) >= APART)
            });
            if places.len() < 2 || (!apart && layout) {
                for k in blocks {
                    for along in [Vec3::X, Vec3::Z] {
                        let out = Vec3::new(along.z, 0.0, along.x);
                        let mut x = k[0];
                        while x < k[2] {
                            let mut z = k[1];
                            while z < k[3] {
                                let a = Vec3::new(x, 0.0, z);
                                for len in [LEN_MOST, (LEN_MOST + LEN_LEAST) / 2.0, LEN_LEAST] {
                                    if let Some(p) = place(a, a + along * len, out, true) {
                                        places.push(p);
                                        break;
                                    }
                                }
                                z += 2.0;
                            }
                            x += 2.0;
                        }
                    }
                }
            }
            // off a wall first, the darkest, then the longest; the second far from the first
            places.sort_by(|a, b| {
                a.pair
                    .cmp(&b.pair)
                    .then(a.light.total_cmp(&b.light))
                    .then(b.length.total_cmp(&a.length))
            });
            chosen.clear();
            for p in places {
                let mid = (p.ends[0] + p.ends[1]) * 0.5;
                if chosen
                    .iter()
                    .all(|c| ((c.ends[0] + c.ends[1]) * 0.5).distance(mid) >= APART)
                {
                    chosen.push(p);
                }
                if chosen.len() == 2 {
                    break;
                }
            }
        }
        for p in chosen {
            for g in &p.walls_of {
                self.solid(g[0], g[1], g[2], g[3], g[4], g[5], "brick", true);
            }
            self.c.alleys.push(AlleyMark {
                ends: p.ends,
                walls: p.walls_of,
            });
        }
    }
}
