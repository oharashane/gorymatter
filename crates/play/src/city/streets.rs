//! Streets that are not always at right angles (D-180; the owner, 2026-11-15: "i like the 'not
//! perfect grid' idea too, some squares are fine, but it shouldn't be always only right angles").
//!
//! - **What moves.** The town's streets are a 4 × 4 lattice of crossings (`City::streets` both
//!   ways); the crossings stay where they were, so every street still meets the highway, the north
//!   district and Dock Road where it did, and the main streets (the second and third each way, the
//!   middle block's and the court house's block's sides) stay straight. The outer ring's segments,
//!   between one crossing and the next along the town's edge, may bend inward off their straight
//!   line (`Bend`): a single bend (the street pushed in to a point and back out), or a jog (in,
//!   along, and back out), from the town's seed; some stay straight, and the court house's block's
//!   side never bends. A bend leaves its crossings at an angle, so those crossings are not square.
//! - **What follows.** A street's whole width moves with its line: the block beside it loses what
//!   the street took (`Gen::block_poly`: the block a polygon, its sidewalk, kerb slopes and corners
//!   laid along each of its edges, `sidewalk_poly`), the open ground beyond the town's edge comes in
//!   behind it as dirt, and the street's lane marks, crossings, parked cars and lamps go along it.
//!   A block's lots stand on the biggest square-cornered rect inside it (`inner`), as before; the
//!   wedge between that and a bent street is a green strip with trees.
//! - **Who reads it.** `City::street_bends` is every bent segment's centre line (its crossings and
//!   its bends), the drivers' road graph takes it (`autodrive::Roads::town`), and so does anything
//!   placed along a street by its coordinates (`City::on_street`).
//!
//! Nothing here draws from the town's random numbers: the bends come from their own.

use super::*;

/// How far a bend pushes a street in, at most and at least (m), and a jog.
const BEND_MOST: f32 = 15.0;
const BEND_LEAST: f32 = 6.0;
const JOG_MOST: f32 = 11.0;
const JOG_LEAST: f32 = 5.0;
/// Of the bendable segments, at least this many bend.
const BENT_LEAST: usize = 6;

/// A street segment's bend: its shape along the segment (`t` from its first crossing, 0, to its
/// second, 1): in to `d` m by `a`, held to `b`, back out by 1 (a single bend has `a == b`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    pub a: f32,
    pub b: f32,
    pub d: f32,
}

impl Bend {
    /// How far in the street is at `t` along its segment (m).
    pub fn at(&self, t: f32) -> f32 {
        if t <= 0.0 || t >= 1.0 {
            0.0
        } else if t < self.a {
            self.d * t / self.a
        } else if t <= self.b {
            self.d
        } else {
            self.d * (1.0 - t) / (1.0 - self.b)
        }
    }
}

/// A bent street segment: which street (`along_x`: a street running along x, at `streets[line]`
/// in z; else one along z), which of its three segments, its bend, and which way is in (toward the
/// town's middle, along the other axis).
#[derive(Clone, Copy, Debug)]
pub struct StreetBend {
    pub along_x: bool,
    pub line: usize,
    pub seg: usize,
    pub bend: Bend,
    pub inward: f32,
}

impl StreetBend {
    /// Its centre line: its first crossing, its bends, its second crossing (y 0).
    pub fn line_points(&self, streets: &[f32]) -> Vec<Vec3> {
        let (s0, s1) = (streets[self.seg], streets[self.seg + 1]);
        let c = streets[self.line];
        let mut ts = vec![0.0, self.bend.a];
        if self.bend.b > self.bend.a + 1e-4 {
            ts.push(self.bend.b);
        }
        ts.push(1.0);
        ts.iter()
            .map(|&t| {
                let v = s0 + (s1 - s0) * t;
                let off = self.inward * self.bend.at(t);
                if self.along_x {
                    Vec3::new(v, 0.0, c + off)
                } else {
                    Vec3::new(c + off, 0.0, v)
                }
            })
            .collect()
    }
}

/// The town's bent segments from `seed` (`streets` the lattice's lines both ways, four of them).
/// Only the outer ring's segments bend, inward; the court house's block's outer side (the street
/// along z at the first line, its second segment) never does.
pub fn layout(seed: u32, streets: &[f32]) -> Vec<StreetBend> {
    let n = streets.len();
    if n != 4 {
        return Vec::new();
    }
    let mut r = Rng(seed ^ 0x5eed_b3d5);
    let mut cand: Vec<(bool, usize, usize, f32)> = Vec::new();
    for seg in 0..n - 1 {
        cand.push((true, 0, seg, 1.0));
        cand.push((true, n - 1, seg, -1.0));
        if seg != 1 {
            cand.push((false, 0, seg, 1.0));
        }
        cand.push((false, n - 1, seg, -1.0));
    }
    let mut out = Vec::new();
    let mut kinds: Vec<u32> = cand
        .iter()
        .map(|_| {
            let x = r.next();
            if x < 0.3 {
                0
            } else if x < 0.72 {
                1
            } else {
                2
            }
        })
        .collect();
    // (at least `BENT_LEAST` bend: the straight ones in turn made single bends)
    let mut i = 0;
    while kinds.iter().filter(|&&k| k > 0).count() < BENT_LEAST && i < kinds.len() {
        if kinds[i] == 0 {
            kinds[i] = 1;
        }
        i += 1;
    }
    for ((along_x, line, seg, inward), kind) in cand.into_iter().zip(kinds) {
        let bend = match kind {
            0 => {
                // (its numbers drawn all the same, so each segment's are its own whatever its kind)
                r.next();
                r.next();
                r.next();
                continue;
            }
            1 => {
                let a = 0.35 + 0.3 * r.next() as f32;
                let d = BEND_LEAST + (BEND_MOST - BEND_LEAST) * r.next() as f32;
                r.next();
                Bend { a, b: a, d }
            }
            _ => {
                let a = 0.2 + 0.15 * r.next() as f32;
                let b = 0.65 + 0.15 * r.next() as f32;
                let d = JOG_LEAST + (JOG_MOST - JOG_LEAST) * r.next() as f32;
                Bend { a, b, d }
            }
        };
        out.push(StreetBend {
            along_x,
            line,
            seg,
            bend,
            inward,
        });
    }
    out
}

/// The bend of the street at line `line` along x (`along_x`) or z, over coordinate `v` along it,
/// if that stretch bends: its bend, its segment's two ends and its way in.
pub fn bend_over(
    bends: &[StreetBend],
    streets: &[f32],
    along_x: bool,
    line: usize,
    v: f32,
) -> Option<(Bend, f32, f32, f32)> {
    bends
        .iter()
        .find(|b| {
            b.along_x == along_x && b.line == line && v > streets[b.seg] && v < streets[b.seg + 1]
        })
        .map(|b| (b.bend, streets[b.seg], streets[b.seg + 1], b.inward))
}

/// The point on street `line` (along x if `along_x`, else along z) at coordinate `v` along it,
/// moved `across` m off its middle (toward +z for a street along x, +x along z), and the street's
/// way there (a unit vector along it, toward increasing `v`).
pub fn street_point(
    bends: &[StreetBend],
    streets: &[f32],
    along_x: bool,
    line: usize,
    v: f32,
    across: f32,
) -> (Vec3, Vec3) {
    let c = streets[line];
    let (off, slope) = match bend_over(bends, streets, along_x, line, v) {
        Some((b, s0, s1, inward)) => {
            let len = s1 - s0;
            let t = (v - s0) / len;
            let eps = 1e-3;
            let d = (b.at(t + eps) - b.at(t - eps)) / (2.0 * eps * len);
            (inward * b.at(t), inward * d)
        }
        None => (0.0, 0.0),
    };
    if along_x {
        let way = Vec3::new(1.0, 0.0, slope).normalize();
        let side = Vec3::new(-way.z, 0.0, way.x);
        (Vec3::new(v, 0.0, c + off) + side * across, way)
    } else {
        let way = Vec3::new(slope, 0.0, 1.0).normalize();
        let side = Vec3::new(way.z, 0.0, -way.x);
        (Vec3::new(c + off, 0.0, v) + side * across, way)
    }
}

/// A polygon's signed area (x, z; positive turning from +x toward +z).
pub fn area(poly: &[[f32; 2]]) -> f32 {
    let mut s = 0.0;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        s += a[0] * b[1] - b[0] * a[1];
    }
    s / 2.0
}

/// Whether `p` is inside polygon `poly`.
pub fn in_poly(poly: &[[f32; 2]], p: [f32; 2]) -> bool {
    let mut c = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            c = !c;
        }
        j = i;
    }
    c
}

/// A simple polygon's triangles (ear clipping), its corners' indices, each wound as the polygon is.
pub fn triangulate(poly: &[[f32; 2]]) -> Vec<[usize; 3]> {
    let n = poly.len();
    let sign = area(poly).signum();
    let mut idx: Vec<usize> = (0..n).collect();
    let mut out = Vec::new();
    let cross = |o: [f32; 2], a: [f32; 2], b: [f32; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut guard = 0;
    while idx.len() > 3 && guard < 10_000 {
        guard += 1;
        let m = idx.len();
        let mut cut = None;
        for k in 0..m {
            let (ia, ib, ic) = (idx[(k + m - 1) % m], idx[k], idx[(k + 1) % m]);
            let (a, b, c) = (poly[ia], poly[ib], poly[ic]);
            if cross(a, b, c) * sign <= 1e-6 {
                continue;
            }
            let ear = idx.iter().all(|&j| {
                if j == ia || j == ib || j == ic {
                    return true;
                }
                let p = poly[j];
                let (d1, d2, d3) = (cross(a, b, p), cross(b, c, p), cross(c, a, p));
                !(d1 * sign >= 0.0 && d2 * sign >= 0.0 && d3 * sign >= 0.0)
            });
            if ear {
                cut = Some(k);
                out.push([ia, ib, ic]);
                break;
            }
        }
        match cut {
            Some(k) => {
                idx.remove(k);
            }
            None => break,
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

/// An outline without its repeated points (within a centimetre, round its ends too) and the points
/// that lie on a straight line between their neighbours: what is left makes no sliver triangle.
pub fn tidy(poly: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut out: Vec<[f32; 2]> = Vec::new();
    for &p in poly {
        if out
            .last()
            .is_none_or(|q| (q[0] - p[0]).hypot(q[1] - p[1]) > 0.01)
        {
            out.push(p);
        }
    }
    while out.len() > 1 && {
        let (a, b) = (out[0], out[out.len() - 1]);
        (a[0] - b[0]).hypot(a[1] - b[1]) <= 0.01
    } {
        out.pop();
    }
    let mut changed = true;
    while changed && out.len() > 3 {
        changed = false;
        let n = out.len();
        for i in 0..n {
            let (a, b, c) = (out[(i + n - 1) % n], out[i], out[(i + 1) % n]);
            let cross = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            let len = (c[0] - a[0]).hypot(c[1] - a[1]).max(1e-3);
            if (cross / len).abs() < 0.005 {
                out.remove(i);
                changed = true;
                break;
            }
        }
    }
    out
}

/// Where the lines through `p` along `u` and through `q` along `v` meet, if they do.
fn meet(p: Vec3, u: Vec3, q: Vec3, v: Vec3) -> Option<Vec3> {
    let den = u.x * v.z - u.z * v.x;
    if den.abs() < 1e-6 {
        return None;
    }
    let t = ((q.x - p.x) * v.z - (q.z - p.z) * v.x) / den;
    Some(p + u * t)
}

impl Gen {
    /// Block `rect`'s outline (anticlockwise from its south-west corner, x and z) with the town's
    /// bent streets along it pushed into it, the rect inside it its lots stand on, and the
    /// outline's indices of its four corners (south-west, south-east, north-east, north-west).
    pub(super) fn block_poly(
        &self,
        rect: [f32; 4],
        bi: usize,
        bj: usize,
        bends: &[StreetBend],
    ) -> (Vec<[f32; 2]>, [f32; 4], [usize; 4]) {
        let st = &self.c.streets;
        let p = st[1] - st[0];
        let half = STREET / 2.0;
        // each side's bend: south (the street along x at line bj), east (along z at bi + 1),
        // north (along x at bj + 1), west (along z at bi)
        let find = |along_x: bool, line: usize, seg: usize| {
            bends
                .iter()
                .find(|b| b.along_x == along_x && b.line == line && b.seg == seg)
                .copied()
        };
        let south = find(true, bj, bi);
        let north = find(true, bj + 1, bi);
        let west = find(false, bi, bj);
        let east = find(false, bi + 1, bj);
        let off = |b: Option<StreetBend>, v: f32| {
            b.map_or(0.0, |b| b.inward * b.bend.at((v - st[b.seg]) / p))
        };
        let [x0, z0, x1, z1] = rect;
        // each side's line: z (or x) at a point along it
        let sz = |x: f32| z0 + off(south, x);
        let nz = |x: f32| z1 + off(north, x);
        let wx = |z: f32| x0 + off(west, z);
        let ex = |z: f32| x1 + off(east, z);
        // a corner: where its two sides meet (a few rounds: each side moves little along the other)
        let corner = |fx: &dyn Fn(f32) -> f32, fz: &dyn Fn(f32) -> f32, x: f32, z: f32| {
            let (mut x, mut z) = (x, z);
            for _ in 0..6 {
                x = fx(z);
                z = fz(x);
            }
            [x, z]
        };
        let sw = corner(&wx, &sz, x0, z0);
        let se = corner(&ex, &sz, x1, z0);
        let ne = corner(&ex, &nz, x1, z1);
        let nw = corner(&wx, &nz, x0, z1);
        // the bends between, where each side's own bend turns (its segment's `a` and `b`)
        let turns = |b: Option<StreetBend>| -> Vec<f32> {
            b.map_or(Vec::new(), |b| {
                let s0 = st[b.seg];
                let mut v = vec![s0 + p * b.bend.a];
                if b.bend.b > b.bend.a + 1e-4 {
                    v.push(s0 + p * b.bend.b);
                }
                v
            })
        };
        let mut poly = vec![sw];
        for x in turns(south) {
            if x > sw[0] && x < se[0] {
                poly.push([x, sz(x)]);
            }
        }
        let i_se = poly.len();
        poly.push(se);
        for z in turns(east) {
            if z > se[1] && z < ne[1] {
                poly.push([ex(z), z]);
            }
        }
        let i_ne = poly.len();
        poly.push(ne);
        let mut v = turns(north);
        v.reverse();
        for x in v {
            if x < ne[0] && x > nw[0] {
                poly.push([x, nz(x)]);
            }
        }
        let i_nw = poly.len();
        poly.push(nw);
        let mut v = turns(west);
        v.reverse();
        for z in v {
            if z < nw[1] && z > sw[1] {
                poly.push([wx(z), z]);
            }
        }
        let _ = half;
        // the rect inside: each bent side in by the most it bends over the block
        let most = |side: &dyn Fn(f32) -> f32, a: f32, b: f32, base: f32| {
            let mut m: f32 = 0.0;
            let k = 24;
            for i in 0..=k {
                let v = a + (b - a) * i as f32 / k as f32;
                m = m.max((side(v) - base).abs());
            }
            m
        };
        let inner = [
            x0 + most(&wx, z0, z1, x0),
            z0 + most(&sz, x0, x1, z0),
            x1 - most(&ex, z0, z1, x1),
            z1 - most(&nz, x0, x1, z1),
        ];
        (poly, inner, [0, i_se, i_ne, i_nw])
    }

    /// A block's sidewalk laid along `poly` (anticlockwise): its flat top 15 cm up over the block
    /// and `sw` m out from each edge less its slope, a slope `KERB_SLOPE` wide down to the road
    /// along each edge, and a round corner at each corner that turns out (`Part::Corner`, its turn
    /// the corner's). The top is drawn as one surface and collides as hulls (`City::solids`).
    pub(super) fn sidewalk_poly(&mut self, poly: &[[f32; 2]], sw: f32) {
        let (h, w) = (KERB_HEIGHT, KERB_SLOPE);
        let s = "sidewalk";
        let n = poly.len();
        let at = |i: usize| Vec3::new(poly[i % n][0], 0.0, poly[i % n][1]);
        // each edge's way along and out (the polygon anticlockwise from +x toward +z: out is the
        // way to its right)
        let edges: Vec<(Vec3, Vec3, Vec3, Vec3)> = (0..n)
            .map(|i| {
                let (a, b) = (at(i), at(i + 1));
                let u = (b - a).normalize();
                let out = Vec3::new(u.z, 0.0, -u.x);
                (a, b, u, out)
            })
            .collect();
        let turns_out = |i: usize| {
            // corner `i` (between edge i - 1 and edge i) turns out (convex) when the edges turn left
            let (_, _, u0, _) = edges[(i + n - 1) % n];
            let (_, _, u1, _) = edges[i];
            u0.x * u1.z - u0.z * u1.x > 1e-4
        };
        let flat = sw - w;
        // each edge's strip, its outer corners: square at a corner that turns out, mitred at one
        // that turns in
        let mut strips: Vec<[Vec3; 4]> = Vec::new();
        for i in 0..n {
            let (a, b, u, out) = edges[i];
            let (oa, ob) = (a + out * flat, b + out * flat);
            let start = if turns_out(i) {
                oa
            } else {
                let (pa, _, pu, pout) = edges[(i + n - 1) % n];
                meet(pa + pout * flat, pu, oa, u).unwrap_or(oa)
            };
            let end = if turns_out((i + 1) % n) {
                ob
            } else {
                let (na, _, nu, nout) = edges[(i + 1) % n];
                meet(ob, u, na + nout * flat, nu).unwrap_or(ob)
            };
            strips.push([a, b, end, start]);
        }
        // the top: the polygon and the strips, drawn as one surface and each piece a hull
        let mut v: Vec<[f32; 3]> = Vec::new();
        let mut t: Vec<[u32; 3]> = Vec::new();
        let tris = triangulate(poly);
        let base = v.len() as u32;
        for p in poly {
            v.push([p[0], h, p[1]]);
        }
        let up = |a: Vec3, b: Vec3, c: Vec3| (b - a).cross(c - a).y > 0.0;
        for tri in &tris {
            let (a, b, c) = (at(tri[0]), at(tri[1]), at(tri[2]));
            let ix = [
                tri[0] as u32 + base,
                tri[1] as u32 + base,
                tri[2] as u32 + base,
            ];
            t.push(if up(a, b, c) {
                ix
            } else {
                [ix[0], ix[2], ix[1]]
            });
            self.c.solids.push(
                [a, b, c]
                    .iter()
                    .flat_map(|p| [[p.x, -0.05, p.z], [p.x, h, p.z]])
                    .collect(),
            );
        }
        for q in &strips {
            let k = v.len() as u32;
            for p in q {
                v.push([p.x, h, p.z]);
            }
            let (a, b, c) = (q[0], q[1], q[2]);
            if up(a, b, c) {
                t.push([k, k + 1, k + 2]);
                t.push([k, k + 2, k + 3]);
            } else {
                t.push([k, k + 2, k + 1]);
                t.push([k, k + 3, k + 2]);
            }
            self.c.solids.push(
                q.iter()
                    .flat_map(|p| [[p.x, -0.05, p.z], [p.x, h, p.z]])
                    .collect(),
            );
        }
        self.c.parts.push(Part::Surface {
            v,
            t,
            lift: 0.0,
            s: s.into(),
        });
        // each edge's slope, along its strip's outer edge
        for q in &strips {
            let (a, b) = (q[3], q[2]);
            let len = (b - a).length();
            if len < 0.05 {
                continue;
            }
            let along = (b - a) / len;
            let nrm = Vec3::new(along.z, 0.0, -along.x);
            let theta = h.atan2(w);
            let rise = -nrm * theta.cos() + Vec3::Y * theta.sin();
            let normal = Vec3::Y * theta.cos() + nrm * theta.sin();
            let edge = rise.cross(normal);
            let q = Quat::from_mat3(&glam::Mat3::from_cols(rise, normal, edge));
            let th = 0.1;
            let foot = (a + b) / 2.0 + nrm * w;
            let mid = foot - nrm * (w / 2.0) + Vec3::Y * (h / 2.0) - normal * th;
            self.rbox(mid, [w.hypot(h) / 2.0, th, len / 2.0], q, s);
        }
        // the round corners that turn out
        for i in 0..n {
            if !turns_out(i) {
                continue;
            }
            let (_, _, _, o0) = edges[(i + n - 1) % n];
            let (_, _, _, o1) = edges[i];
            let a0 = o0.z.atan2(o0.x);
            let mut span = o1.z.atan2(o1.x) - a0;
            while span <= 0.0 {
                span += std::f32::consts::TAU;
            }
            let p = at(i);
            let sides = ((span / std::f32::consts::FRAC_PI_2) * 8.0)
                .round()
                .max(2.0) as u32;
            self.c.parts.push(Part::Corner {
                x: p.x,
                z: p.z,
                r: sw,
                w,
                h,
                a0,
                sides,
                s: s.into(),
                span,
            });
        }
    }
}

/// The chain of a block's outline along one of its sides (`side` as `face_of` names them, each run
/// the way the outline goes: "-z" south-west to south-east, "+x" south-east to north-east, "+z"
/// north-east to north-west, "-x" north-west to south-west), from `corners` (the outline's indices
/// of its south-west, south-east, north-east and north-west corners).
pub(super) fn side_chain(poly: &[[f32; 2]], corners: &[usize; 4], side: &str) -> Vec<Vec3> {
    let (a, b) = match side {
        "-z" => (corners[0], corners[1]),
        "+x" => (corners[1], corners[2]),
        "+z" => (corners[2], corners[3]),
        _ => (corners[3], corners[0] + poly.len()),
    };
    (a..=b)
        .map(|i| {
            let p = poly[i % poly.len()];
            Vec3::new(p[0], 0.0, p[1])
        })
        .collect()
}

/// A chain's length (m).
pub(super) fn chain_len(chain: &[Vec3]) -> f32 {
    chain.windows(2).map(|w| (w[1] - w[0]).length()).sum()
}

/// The side's face where `a` m along its chain falls: its piece's way along and out, placed so
/// that `at(face, a, off)` is the point `a` m along the chain, `off` m out from it.
pub(super) fn face_at(chain: &[Vec3], a: f32) -> Face {
    let mut s = 0.0;
    let last = chain.len().saturating_sub(2);
    for (k, w) in chain.windows(2).enumerate() {
        let l = (w[1] - w[0]).length();
        if a <= s + l || k == last {
            let u = (w[1] - w[0]) / l.max(1e-6);
            return Face {
                sx: w[0].x - u.x * s,
                sz: w[0].z - u.z * s,
                ux: u.x,
                uz: u.z,
                nx: u.z,
                nz: -u.x,
                len: chain_len(chain),
            };
        }
        s += l;
    }
    Face {
        sx: 0.0,
        sz: 0.0,
        ux: 1.0,
        uz: 0.0,
        nx: 0.0,
        nz: -1.0,
        len: 0.0,
    }
}

impl Gen {
    /// The green strips a bent street leaves a block between its lots (`inner`) and its outline:
    /// grass a little over the slab, and a tree or a bench now and then along it (things), from the
    /// strip's own numbers.
    pub(super) fn wedges(&mut self, poly: &[[f32; 2]], inner: [f32; 4], seed: u32) {
        let mut r = Rng(seed ^ 0x3e7d_9a11);
        let in_inner = |p: [f32; 2]| {
            p[0] > inner[0] - 0.01
                && p[0] < inner[2] + 0.01
                && p[1] > inner[1] - 0.01
                && p[1] < inner[3] + 0.01
        };
        // the outline cut down to what lies outside the inner rect, each piece a strip: the
        // outline's points from where it leaves the rect's side to where it comes back, closed
        // along that side
        let sides: [(usize, f32, bool); 4] = [
            (1, inner[1], false),
            (0, inner[2], true),
            (1, inner[3], true),
            (0, inner[0], false),
        ];
        for (axis, line, above) in sides {
            // the outline's points beyond the line (on the far side from the rect's middle)
            let beyond = |p: [f32; 2]| {
                if above {
                    p[axis] > line + 0.05
                } else {
                    p[axis] < line - 0.05
                }
            };
            let other = 1 - axis;
            let (lo, hi) = if other == 0 {
                (inner[0], inner[2])
            } else {
                (inner[1], inner[3])
            };
            let pts: Vec<[f32; 2]> = poly
                .iter()
                .copied()
                .filter(|p| beyond(*p) && p[other] > lo - 0.01 && p[other] < hi + 0.01)
                .collect();
            if pts.is_empty() {
                continue;
            }
            let _ = in_inner;
            // a strip: the side's two ends on the line, the outline's points between, in order
            // along the side
            let mut strip: Vec<[f32; 2]> = pts.clone();
            strip.sort_by(|a, b| a[other].total_cmp(&b[other]));
            let mk = |o: f32| {
                let mut p = [0.0; 2];
                p[axis] = line;
                p[other] = o;
                p
            };
            // (the outline where it crosses the rect's ends: between its nearest points)
            let edge_at = |o: f32| -> f32 {
                let n = poly.len();
                let mut best = line;
                for i in 0..n {
                    let (a, b) = (poly[i], poly[(i + 1) % n]);
                    let (oa, ob) = (a[other], b[other]);
                    if (oa - o) * (ob - o) <= 0.0 && (oa - ob).abs() > 1e-4 {
                        let t = (o - oa) / (ob - oa);
                        let v = a[axis] + (b[axis] - a[axis]) * t;
                        if if above { v > best } else { v < best } {
                            best = v;
                        }
                    }
                }
                best
            };
            let mut outline = vec![mk(lo)];
            let mut e = [0.0; 2];
            e[axis] = edge_at(lo + 0.01);
            e[other] = lo;
            outline.push(e);
            outline.extend(strip);
            let mut e = [0.0; 2];
            e[axis] = edge_at(hi - 0.01);
            e[other] = hi;
            outline.push(e);
            outline.push(mk(hi));
            let mut outline = tidy(&outline);
            // (wound as the city's flats are: anticlockwise)
            if area(&outline) < 0.0 {
                outline.reverse();
            }
            if area(&outline).abs() < 2.0 {
                continue;
            }
            let tris = triangulate(&outline);
            if tris.is_empty() {
                continue;
            }
            let v: Vec<[f32; 3]> = outline.iter().map(|p| [p[0], 0.17, p[1]]).collect();
            let t: Vec<[u32; 3]> = tris
                .iter()
                .map(|tr| {
                    let (a, b, c) = (outline[tr[0]], outline[tr[1]], outline[tr[2]]);
                    let up = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                    // (facing up: its normal's y is the 2D cross of x and z turned)
                    if up < 0.0 {
                        [tr[0] as u32, tr[1] as u32, tr[2] as u32]
                    } else {
                        [tr[0] as u32, tr[2] as u32, tr[1] as u32]
                    }
                })
                .collect();
            self.c.parts.push(Part::Surface {
                v,
                t,
                lift: 0.0,
                s: "grass".into(),
            });
            // trees and benches along it, where it is deep enough
            let len = hi - lo;
            let mut s = 4.0 + 6.0 * r.next() as f32;
            while s < len - 3.0 {
                let o = lo + s;
                let deep = (edge_at(o) - line).abs();
                if deep > 3.4 {
                    let mid = line + (edge_at(o) - line) * 0.5;
                    let mut p = [0.0; 2];
                    p[axis] = mid;
                    p[other] = o;
                    let tree = r.next() < 0.7;
                    if tree {
                        self.tree(p[0], p[1]);
                    } else {
                        let start = self.mark();
                        let rot = if axis == 1 {
                            Quat::IDENTITY
                        } else {
                            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)
                        };
                        self.place(
                            "bench",
                            Vec3::new(p[0], KERB_HEIGHT, p[1]),
                            rot,
                            &[],
                            None,
                            None,
                        );
                        self.thing(start, Thing::Bench, None);
                    }
                }
                s += 7.0 + 6.0 * r.next() as f32;
            }
        }
    }

    /// Lane marks along a bent street's centre line, short of its crossings: a 3 m dash every 6 m.
    pub(super) fn bent_dashes(&mut self, line: &[Vec3]) {
        let total = chain_len(line);
        // (short of the crossings' stripes, which stand further out on a bent arm)
        let keep = STREET / 2.0 + 5.5;
        let mut s = 0.0;
        while s + 3.0 < total {
            let (a, b) = (s, s + 3.0);
            s += 6.0;
            if a < keep || b > total - keep {
                continue;
            }
            let f = face_at(line, (a + b) / 2.0);
            let mid = at(&f, (a + b) / 2.0, 0.0);
            let u = Vec3::new(f.ux, 0.0, f.uz);
            let n = Vec3::new(f.nx, 0.0, f.nz);
            let p0 = Vec3::new(mid[0], 0.03, mid[1]) - u * 1.5 - n * 0.08;
            self.facing(
                p0.into(),
                (u * 3.0).into(),
                (n * 0.16).into(),
                [0.0, 1.0, 0.0],
                "paint",
                9.0,
            );
        }
    }

    /// A crossing's stripes across a bent arm leaving it at `node` along `way`: seven bars along the
    /// arm, 2.2 m long and 0.6 m wide, 1.1 m apart across it, from `STREET / 2 + 0.4` m out and
    /// further the more the arm turns off its axis.
    pub(super) fn bent_crosswalk(&mut self, node: Vec3, way: Vec3) {
        let side = Vec3::new(-way.z, 0.0, way.x);
        // (the more it turns off its axis, the further out: two arms turned toward each other at a
        // corner meet otherwise)
        let off_axis = way.x.abs().min(way.z.abs());
        let out = STREET / 2.0 + 1.5 + 3.6 * off_axis;
        for k in -3..=3 {
            let c = node + way * out + side * (k as f32 * 1.1);
            let p0 = c.with_y(0.03) - way * 1.1 - side * 0.3;
            self.facing(
                p0.into(),
                (way * 2.2).into(),
                (side * 0.6).into(),
                [0.0, 1.0, 0.0],
                "stripe",
                9.0,
            );
        }
    }

    /// The dirt that comes in behind an outer street bent inward, from the town's edge to the
    /// street's outer kerb.
    pub(super) fn bent_verge(&mut self, b: &StreetBend, half: f32) {
        let st = &self.c.streets;
        let (s0, s1) = (st[b.seg], st[b.seg + 1]);
        let len = s1 - s0;
        let edge = -b.inward * half;
        // (from a street's width and a metre past each crossing: a street that runs on out of the
        // town there keeps its road)
        let t0 = (STREET / 2.0 + 1.0) / len;
        let mut ts = vec![t0];
        for t in [b.bend.a, b.bend.b] {
            if t > t0 && t < 1.0 - t0 && ts.last().is_none_or(|l| (t - l).abs() > 1e-4) {
                ts.push(t);
            }
        }
        ts.push(1.0 - t0);
        // (the outer kerb: the centre line `STREET / 2` out toward the edge)
        let line = |t: f32| {
            let v = s0 + len * t;
            let off = b.inward * b.bend.at(t) - b.inward * STREET / 2.0 + st[b.line];
            if b.along_x { [v, off] } else { [off, v] }
        };
        let at_edge = |t: f32| {
            let v = s0 + len * t;
            if b.along_x { [v, edge] } else { [edge, v] }
        };
        let mut outline: Vec<[f32; 2]> = ts.iter().map(|&t| line(t)).collect();
        outline.push(at_edge(1.0 - t0));
        outline.push(at_edge(t0));
        let mut outline = tidy(&outline);
        if area(&outline) < 0.0 {
            outline.reverse();
        }
        if area(&outline).abs() < 1.0 {
            return;
        }
        let tris = triangulate(&outline);
        if tris.is_empty() {
            return;
        }
        let v: Vec<[f32; 3]> = outline.iter().map(|p| [p[0], 0.02, p[1]]).collect();
        let t: Vec<[u32; 3]> = tris
            .iter()
            .map(|tr| {
                let (a, b, c) = (outline[tr[0]], outline[tr[1]], outline[tr[2]]);
                let up = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                if up < 0.0 {
                    [tr[0] as u32, tr[1] as u32, tr[2] as u32]
                } else {
                    [tr[0] as u32, tr[2] as u32, tr[1] as u32]
                }
            })
            .collect();
        self.c.parts.push(Part::Surface {
            v,
            t,
            lift: 0.0,
            s: "dirt".into(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D-180: in six towns the outer ring's stretches bend (six at least), inward, the main streets
    /// and the court house's block's side never; the crossings stay where they were; each bent
    /// stretch leaves a crossing off square; every block is a simple outline anticlockwise, the
    /// rect its lots stand on inside it, the court house's block and the middle block their rects.
    #[test]
    fn the_outer_streets_bend_and_the_main_streets_stay_straight() {
        for seed in [1987u32, 7, 1, 2, 3, 42] {
            let c = generate(seed);
            let b = &c.street_bends;
            assert!(b.len() >= BENT_LEAST, "seed {seed}: {} bends", b.len());
            let mut most_off: f32 = 0.0;
            for s in b {
                assert!(
                    s.line == 0 || s.line == 3,
                    "seed {seed}: a main street bent"
                );
                assert!(
                    !(!s.along_x && s.line == 0 && s.seg == 1),
                    "the court house's side bent"
                );
                let pts = s.line_points(&c.streets);
                // (its ends the crossings, where they were)
                let (a, z) = (pts[0], pts[pts.len() - 1]);
                for p in [a, z] {
                    assert!(c.streets.iter().any(|v| (v - p.x).abs() < 1e-3));
                    assert!(c.streets.iter().any(|v| (v - p.z).abs() < 1e-3));
                }
                // (inward: toward the town's middle)
                let mid = pts[1];
                let line = c.streets[s.line];
                let inward = if s.along_x {
                    mid.z - line
                } else {
                    mid.x - line
                };
                assert!(inward * line < 0.0, "seed {seed}: a bend outward");
                let way = (pts[1] - pts[0]).normalize();
                most_off = most_off.max(way.x.abs().min(way.z.abs()).asin().to_degrees());
            }
            assert!(
                most_off > 10.0,
                "seed {seed}: no crossing off square ({most_off:.1}°)"
            );
            assert_eq!(c.block_polys.len(), 9);
            for (k, poly) in c.block_polys.iter().enumerate() {
                assert!(
                    area(poly) > 0.0,
                    "seed {seed}: block {k} wound the wrong way"
                );
                // simple: no two edges cross
                let n = poly.len();
                for i in 0..n {
                    for j in i + 2..n {
                        if (j + 1) % n == i {
                            continue;
                        }
                        let (p, q) = (poly[i], poly[(i + 1) % n]);
                        let (r, s) = (poly[j], poly[(j + 1) % n]);
                        let cross = |o: [f32; 2], a: [f32; 2], b: [f32; 2]| {
                            (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
                        };
                        let hit = cross(p, q, r) * cross(p, q, s) < 0.0
                            && cross(r, s, p) * cross(r, s, q) < 0.0;
                        assert!(!hit, "seed {seed}: block {k}'s outline crosses itself");
                    }
                }
                let (rect, bent) = c.block_bent[k];
                if k == 1 || k == 4 {
                    assert!(!bent.iter().any(|b| *b), "a place's block bent");
                    assert_eq!(poly.len(), 4);
                }
                if bent.iter().any(|b| *b) {
                    let inner = c.gen_blocks.iter().find(|g| {
                        g[0] >= rect[0] - 0.01
                            && g[2] <= rect[2] + 0.01
                            && g[1] >= rect[1] - 0.01
                            && g[3] <= rect[3] + 0.01
                    });
                    let inner = inner.expect("its lots' rect");
                    for p in [
                        [inner[0] + 0.01, inner[1] + 0.01],
                        [inner[2] - 0.01, inner[1] + 0.01],
                        [inner[2] - 0.01, inner[3] - 0.01],
                        [inner[0] + 0.01, inner[3] - 0.01],
                    ] {
                        assert!(in_poly(poly, p), "seed {seed}: block {k}'s lots out of it");
                    }
                }
            }
            println!(
                "STREETS seed {seed}: {} bent stretches ({} jogs), the most a crossing is off square {most_off:.1}°",
                b.len(),
                b.iter().filter(|s| s.bend.b > s.bend.a + 1e-4).count()
            );
        }
    }
}
