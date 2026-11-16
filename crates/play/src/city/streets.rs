//! A layout's streets' pieces (D-180): what a block that is not a square rect needs. Its outline a
//! polygon (anticlockwise), its sidewalk, kerb slopes and round corners laid along each of its
//! edges (`Gen::sidewalk_poly`), a point along one of its sides (`face_at`), a crossing's stripes
//! across an arm leaving it at any angle (`Gen::crosswalk_across`), and a polygon's area, inside and
//! triangles.
//!
//! Nothing here draws from the town's random numbers.

use super::*;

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
            // corner `i` (between edge i - 1 and edge i) turns out (convex) when the edges turn left,
            // by 8 degrees or more (less, a curved street's piece, its strips mitred: a round corner
            // that turns so little is no hull)
            let (_, _, u0, _) = edges[(i + n - 1) % n];
            let (_, _, u1, _) = edges[i];
            u0.x * u1.z - u0.z * u1.x > 8f32.to_radians().sin()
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
        }
        // (the polygon's hulls: its pieces in each 8 m square, so none is a long sliver, which a
        // curved street's outline cut into triangles makes, and a hull cannot be made of)
        let (x0, z0, x1, z1) = poly
            .iter()
            .fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |m, p| {
                (m.0.min(p[0]), m.1.min(p[1]), m.2.max(p[0]), m.3.max(p[1]))
            });
        let cell = 8.0;
        let mut cz = (z0 / cell).floor() * cell;
        while cz < z1 {
            let mut cx = (x0 / cell).floor() * cell;
            while cx < x1 {
                let piece = clip_to(poly, [cx, cz, cx + cell, cz + cell]);
                if piece.len() >= 3 && area(&piece).abs() > 0.05 {
                    self.c.solids.push(
                        piece
                            .iter()
                            .flat_map(|p| [[p[0], -0.05, p[1]], [p[0], h, p[1]]])
                            .collect(),
                    );
                }
                cx += cell;
            }
            cz += cell;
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
            if (q[1] - q[0]).cross(q[3] - q[0]).length() > 0.05
                || (q[2] - q[1]).cross(q[3] - q[1]).length() > 0.05
            {
                self.c.solids.push(
                    q.iter()
                        .flat_map(|p| [[p.x, -0.05, p.z], [p.x, h, p.z]])
                        .collect(),
                );
            }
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

/// Outline `poly` cut to the rect `r` (x0, z0, x1, z1): what of it lies inside, by each side's line
/// in turn.
pub(super) fn clip_to(poly: &[[f32; 2]], r: [f32; 4]) -> Vec<[f32; 2]> {
    let mut out: Vec<[f32; 2]> = poly.to_vec();
    // (each side: which coordinate, the line, and which way is in)
    for (axis, line, keep_above) in [
        (0, r[0], true),
        (0, r[2], false),
        (1, r[1], true),
        (1, r[3], false),
    ] {
        let inside = |p: [f32; 2]| {
            if keep_above {
                p[axis] >= line
            } else {
                p[axis] <= line
            }
        };
        let m = out.len();
        let mut next = Vec::with_capacity(m + 2);
        for k in 0..m {
            let (p, q) = (out[k], out[(k + 1) % m]);
            if inside(p) {
                next.push(p);
            }
            if inside(p) != inside(q) {
                let t = (line - p[axis]) / (q[axis] - p[axis]);
                next.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
            }
        }
        out = next;
        if out.len() < 3 {
            return Vec::new();
        }
    }
    out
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
    /// A crossing's stripes across an arm leaving it at `node` along `way`: seven bars along the
    /// arm, 2.2 m long and 0.6 m wide, 1.1 m apart across it, from `STREET / 2 + 0.4` m out and
    /// further the more the arm turns off its axis.
    pub(super) fn crosswalk_across(&mut self, node: Vec3, way: Vec3) {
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
}
