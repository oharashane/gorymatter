//! The town's drawn surfaces (D-94): every face the page draws of the city, the pairs of them
//! that share a plane (they fight for the same pixels, "like two panels are in the same
//! place"), and the faces that would vanish if seen from behind.
//!
//! The page draws the town one-sided (`FrontSide`): a face shows only from the side its
//! winding faces. So a part that can be seen from below needs a face looking down: a box
//! standing on nothing gets its bottom (`close_undersides`), and every face of the town must
//! be one a camera can only see from its front.

use super::{City, Part};
use std::collections::HashMap;

/// How far a bottom may be from what it stands on and still be covered by it, metres.
const RESTS: f32 = 0.001;

/// The tops things stand on: each box's top and each floor laid flat facing up (rectangles:
/// height, x0, z0, x1, z1), each capped cylinder's cap (discs: height, x, z, r), by where
/// they are.
pub struct Tops {
    rects: Vec<[f32; 5]>,
    discs: Vec<[f32; 4]>,
    grid: HashMap<(i32, i32), Vec<(bool, usize)>>,
}

impl Tops {
    pub fn of(parts: &[Part]) -> Tops {
        let mut t = Tops {
            rects: Vec::new(),
            discs: Vec::new(),
            grid: HashMap::new(),
        };
        let put = |grid: &mut HashMap<(i32, i32), Vec<(bool, usize)>>, d, i, r: [f32; 4]| {
            let (a, b) = (cell(r[0], r[1]), cell(r[2], r[3]));
            for gx in a.0..=b.0 {
                for gz in a.1..=b.1 {
                    grid.entry((gx, gz)).or_default().push((d, i));
                }
            }
        };
        for p in parts {
            match p {
                Part::Box { b, .. } => {
                    let r = [
                        b[0].min(b[3]),
                        b[2].min(b[5]),
                        b[0].max(b[3]),
                        b[2].max(b[5]),
                    ];
                    put(&mut t.grid, false, t.rects.len(), r);
                    t.rects.push([b[4].max(b[1]), r[0], r[1], r[2], r[3]]);
                }
                Part::Quad { p0, u, v, n, .. } if n[1] > 0.999 && u[1] == 0.0 && v[1] == 0.0 => {
                    let (a, c) = ([p0[0], p0[2]], [p0[0] + u[0] + v[0], p0[2] + u[2] + v[2]]);
                    let r = [
                        a[0].min(c[0]),
                        a[1].min(c[1]),
                        a[0].max(c[0]),
                        a[1].max(c[1]),
                    ];
                    put(&mut t.grid, false, t.rects.len(), r);
                    t.rects.push([p0[1], r[0], r[1], r[2], r[3]]);
                }
                Part::Cyl {
                    x,
                    y,
                    z,
                    r,
                    h,
                    cap: true,
                    ..
                } => {
                    put(
                        &mut t.grid,
                        true,
                        t.discs.len(),
                        [x - r, z - r, x + r, z + r],
                    );
                    t.discs.push([y + h, *x, *z, *r]);
                }
                _ => {}
            }
        }
        t
    }

    fn near(&self, x: f32, z: f32) -> &[(bool, usize)] {
        self.grid
            .get(&cell(x, z))
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    /// Whether a bottom at `y` over `r` (x0, z0, x1, z1) is covered by the ground or by one
    /// top under the whole of it.
    pub fn hold_rect(&self, y: f32, r: [f32; 4]) -> bool {
        y <= RESTS
            || self.near(r[0], r[1]).iter().any(|&(disc, i)| {
                if disc {
                    let [h, x, z, rr] = self.discs[i];
                    (h - y).abs() <= RESTS
                        && [(r[0], r[1]), (r[2], r[1]), (r[0], r[3]), (r[2], r[3])]
                            .iter()
                            .all(|&(a, b)| (a - x).hypot(b - z) <= rr + RESTS)
                } else {
                    let t = self.rects[i];
                    (t[0] - y).abs() <= RESTS
                        && t[1] <= r[0] + RESTS
                        && t[2] <= r[1] + RESTS
                        && t[3] >= r[2] - RESTS
                        && t[4] >= r[3] - RESTS
                }
            })
    }

    /// Whether a round bottom at `y`, radius `r` about (x, z), is covered.
    pub fn hold_disc(&self, y: f32, x: f32, z: f32, r: f32) -> bool {
        y <= RESTS
            || self.hold_rect(y, [x - r, z - r, x + r, z + r])
            || self.near(x, z).iter().any(|&(disc, i)| {
                let [h, cx, cz, rr] = if disc { self.discs[i] } else { [f32::MAX; 4] };
                disc && (h - y).abs() <= RESTS && (x - cx).hypot(z - cz) + r <= rr + RESTS
            })
    }
}

/// Gives every box, cylinder and cone that stands on nothing its underside, so the page can
/// draw the town one-sided: from under a canopy, an awning or a water tank you see its
/// underside, not the inside of its top.
pub fn close_undersides(c: &mut City) {
    let t = Tops::of(&c.parts);
    for p in c.parts.iter_mut() {
        match p {
            Part::Box { b, bottom, .. } => {
                let r = [
                    b[0].min(b[3]),
                    b[2].min(b[5]),
                    b[0].max(b[3]),
                    b[2].max(b[5]),
                ];
                *bottom = *bottom || !t.hold_rect(b[1].min(b[4]), r);
            }
            Part::Cyl {
                x, y, z, r, bottom, ..
            } => *bottom = *bottom || !t.hold_disc(*y, *x, *z, *r),
            Part::Cone {
                x, y, z, r, base, ..
            } => *base = *base || !t.hold_disc(*y, *x, *z, *r),
            _ => {}
        }
    }
}

/// The grid both lookups use: 8 m squares.
fn cell(x: f32, z: f32) -> (i32, i32) {
    ((x / 8.0).floor() as i32, (z / 8.0).floor() as i32)
}

/// The check (D-94): every face the page draws of the town, the pairs of them in one plane, the
/// closed solids, the faces seen from behind.
#[cfg(test)]
mod check {
    use super::*;
    use glam::{Quat, Vec2, Vec3};

    /// How near two parallel faces count as one plane, metres.
    pub const SAME_PLANE: f32 = 0.0005;

    /// What a face is of.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Of {
        /// Part `i`'s face `k` (a box's: +x, −x, +z, −z, top, bottom).
        Part(usize, usize),
        /// A glowing triangle: its channel and its index there.
        Glow(usize, usize),
        /// A sign or a board.
        Sign(usize),
    }

    /// A flat piece the page draws: a convex polygon, the side its winding faces, and whether it
    /// shows from both sides (the glow and the signs are drawn so; the town is not).
    #[derive(Clone, Debug)]
    pub struct Face {
        pub pts: Vec<Vec3>,
        pub n: Vec3,
        pub of: Of,
        pub two: bool,
        pub slot: String,
    }

    impl Face {
        fn new(pts: Vec<Vec3>, of: Of, two: bool, slot: &str) -> Option<Face> {
            let mut n = Vec3::ZERO;
            for i in 1..pts.len() - 1 {
                n += (pts[i] - pts[0]).cross(pts[i + 1] - pts[0]);
            }
            let area = n.length() / 2.0;
            (area > 1e-7).then(|| Face {
                n: n.normalize(),
                pts,
                of,
                two,
                slot: slot.to_string(),
            })
        }
        pub fn centre(&self) -> Vec3 {
            self.pts.iter().copied().sum::<Vec3>() / self.pts.len() as f32
        }
    }

    /// A turned box as drawn, its `skin` on (sides, top, bottom): its half sizes and middle.
    fn drawn(h: Vec3, c: Vec3, q: Quat, skin: [f32; 3]) -> (Vec3, Vec3) {
        let [side, top, bottom] = skin;
        (
            h + Vec3::new(0.0, (top + bottom) / 2.0, side),
            c + q * Vec3::new(0.0, (top - bottom) / 2.0, 0.0),
        )
    }

    /// The page's six faces of a box (`emitStatic`'s `boxFaces`): corner from the middle, u, v.
    fn box_faces(h: Vec3) -> [(Vec3, Vec3, Vec3); 6] {
        let (x, y, z) = (h.x, h.y, h.z);
        [
            (
                Vec3::new(x, -y, z),
                Vec3::new(0.0, 0.0, -2.0 * z),
                Vec3::new(0.0, 2.0 * y, 0.0),
            ),
            (
                Vec3::new(-x, -y, -z),
                Vec3::new(0.0, 0.0, 2.0 * z),
                Vec3::new(0.0, 2.0 * y, 0.0),
            ),
            (
                Vec3::new(-x, -y, z),
                Vec3::new(2.0 * x, 0.0, 0.0),
                Vec3::new(0.0, 2.0 * y, 0.0),
            ),
            (
                Vec3::new(x, -y, -z),
                Vec3::new(-2.0 * x, 0.0, 0.0),
                Vec3::new(0.0, 2.0 * y, 0.0),
            ),
            (
                Vec3::new(-x, y, -z),
                Vec3::new(0.0, 0.0, 2.0 * z),
                Vec3::new(2.0 * x, 0.0, 0.0),
            ),
            (
                Vec3::new(-x, -y, -z),
                Vec3::new(2.0 * x, 0.0, 0.0),
                Vec3::new(0.0, 0.0, 2.0 * z),
            ),
        ]
    }

    fn quad(p: Vec3, u: Vec3, v: Vec3) -> Vec<Vec3> {
        vec![p, p + u, p + u + v, p + v]
    }

    /// Every face the page draws of `c`, as `emitStatic` builds them (and the glow and the
    /// signs, which are drawn from both sides), with each one's winding.
    pub fn faces(c: &City) -> Vec<Face> {
        use std::f32::consts::{FRAC_PI_2, TAU};
        let mut out = Vec::new();
        let mut put = |f: Option<Face>| out.extend(f);
        for (i, p) in c.parts.iter().enumerate() {
            match p {
                Part::Box { b, s, bottom, .. } => {
                    let c0 = Vec3::new(b[0] + b[3], b[1] + b[4], b[2] + b[5]) / 2.0;
                    let h = Vec3::new(b[3] - b[0], b[4] - b[1], b[5] - b[2]) / 2.0;
                    for (k, (o, u, v)) in box_faces(h).into_iter().enumerate() {
                        if k == 5 && !bottom {
                            continue;
                        }
                        put(Face::new(quad(c0 + o, u, v), Of::Part(i, k), false, s));
                    }
                }
                Part::Rbox {
                    c: cc,
                    h,
                    q,
                    s,
                    skin,
                } => {
                    let q = Quat::from_xyzw(q[0], q[1], q[2], q[3]);
                    let c0 = Vec3::from(*cc);
                    let (h, c0) = drawn(Vec3::from(*h), c0, q, *skin);
                    for (k, (o, u, v)) in box_faces(h).into_iter().enumerate() {
                        put(Face::new(
                            quad(c0 + q * o, q * u, q * v),
                            Of::Part(i, k),
                            false,
                            s,
                        ));
                    }
                }
                Part::Quad { p0, u, v, s, .. } => {
                    let pts = quad(Vec3::from(*p0), Vec3::from(*u), Vec3::from(*v));
                    put(Face::new(pts, Of::Part(i, 0), false, s));
                }
                Part::Surface { v, t, lift, s } => {
                    let at = |k: u32| Vec3::from(v[k as usize]) + Vec3::Y * *lift;
                    for (k, tri) in t.iter().enumerate() {
                        let pts = vec![at(tri[0]), at(tri[1]), at(tri[2])];
                        put(Face::new(pts, Of::Part(i, k), false, s));
                    }
                }
                Part::Corner {
                    x,
                    z,
                    r,
                    w,
                    h,
                    a0,
                    sides,
                    s,
                    span,
                } => {
                    let pt =
                        |a: f32, r: f32, y: f32| Vec3::new(x + a.cos() * r, y, z + a.sin() * r);
                    let ri = r - w;
                    let n = *sides as usize;
                    let ang = |k: usize| a0 + k as f32 / n as f32 * *span;
                    // the flat: the quarter disc, wound to face up (as its fan is)
                    let mut top = vec![Vec3::new(*x, *h, *z)];
                    top.extend((0..=n).rev().map(|k| pt(ang(k), ri, *h)));
                    put(Face::new(top, Of::Part(i, 0), false, s));
                    for k in 0..n {
                        let (b0, b1) = (ang(k), ang(k + 1));
                        let pts = vec![
                            pt(b1, *r, 0.0),
                            pt(b0, *r, 0.0),
                            pt(b0, ri, *h),
                            pt(b1, ri, *h),
                        ];
                        put(Face::new(pts, Of::Part(i, 1 + k), false, s));
                    }
                }
                Part::Gone => {}
                Part::Cyl {
                    x,
                    y,
                    z,
                    r,
                    h,
                    sides,
                    s,
                    cap,
                    bottom,
                } => {
                    let pt = |a: f32, y: f32| Vec3::new(x + a.cos() * r, y, z + a.sin() * r);
                    let n = *sides as usize;
                    let ang = |k: usize| k as f32 / n as f32 * TAU;
                    for k in 0..n {
                        let (b0, b1) = (pt(ang(k), *y), pt(ang(k + 1), *y));
                        let pts = quad(b1, b0 - b1, Vec3::Y * *h);
                        put(Face::new(pts, Of::Part(i, k), false, s));
                    }
                    if *cap {
                        let top: Vec<Vec3> = (0..n).rev().map(|k| pt(ang(k), y + h)).collect();
                        put(Face::new(top, Of::Part(i, n), false, s));
                    }
                    if *bottom {
                        let under: Vec<Vec3> = (0..n).map(|k| pt(ang(k), *y)).collect();
                        put(Face::new(under, Of::Part(i, n + 1), false, s));
                    }
                }
                Part::Cone {
                    x,
                    y,
                    z,
                    r,
                    h,
                    sides,
                    s,
                    base,
                } => {
                    let pt = |a: f32| Vec3::new(x + a.cos() * r, *y, z + a.sin() * r);
                    let apex = Vec3::new(*x, y + h, *z);
                    let n = *sides as usize;
                    let ang = |k: usize| k as f32 / n as f32 * TAU;
                    for k in 0..n {
                        put(Face::new(
                            vec![pt(ang(k + 1)), pt(ang(k)), apex],
                            Of::Part(i, k),
                            false,
                            s,
                        ));
                    }
                    if *base {
                        let under: Vec<Vec3> = (0..n).map(|k| pt(ang(k))).collect();
                        put(Face::new(under, Of::Part(i, n), false, s));
                    }
                }
            }
        }
        for (ch, g) in c.emis.iter().enumerate() {
            for (k, t) in g.p.chunks_exact(9).enumerate() {
                let pts = vec![
                    Vec3::new(t[0], t[1], t[2]),
                    Vec3::new(t[3], t[4], t[5]),
                    Vec3::new(t[6], t[7], t[8]),
                ];
                // (a flame's tip wobbles: it is never flat against anything)
                if g.w[k * 3..k * 3 + 3].iter().any(|&w| w != 0.0) {
                    continue;
                }
                let c = &g.c[k * 9..k * 9 + 3];
                let slot = format!("glow {ch} {:.3} {:.3} {:.3}", c[0], c[1], c[2]);
                put(Face::new(pts, Of::Glow(ch, k), true, &slot));
            }
        }
        for (i, s) in c.signs.iter().enumerate() {
            let n = Vec3::new(s.nx, 0.0, s.nz).normalize_or_zero();
            let right = Vec3::new(n.z, 0.0, -n.x);
            let (hw, hh) = (right * s.w / 2.0, Vec3::Y * s.h / 2.0);
            let m = Vec3::new(s.x, s.y, s.z);
            let pts = vec![m - hw - hh, m + hw - hh, m + hw + hh, m - hw + hh];
            put(Face::new(pts, Of::Sign(i), true, "sign"));
        }
        out
    }

    /// Two faces in one plane (or within `sep` m of it), overlapping by `area` m².
    #[derive(Clone, Debug)]
    pub struct Pair {
        pub a: usize,
        pub b: usize,
        /// How far apart their planes are, metres.
        pub sep: f32,
        pub area: f32,
        /// The overlap's width (twice its area over its perimeter): a sliver along an edge is
        /// thinner than a pixel.
        pub width: f32,
        /// Both facing the same way.
        pub same: bool,
        /// The overlap's middle, and a few points in it.
        pub at: Vec<Vec3>,
    }

    /// The polygon `p` clipped to the convex `clip` (both counter-clockwise).
    fn clip(p: &[Vec2], clip: &[Vec2]) -> Vec<Vec2> {
        let mut out = p.to_vec();
        for i in 0..clip.len() {
            if out.is_empty() {
                break;
            }
            let (a, b) = (clip[i], clip[(i + 1) % clip.len()]);
            let inside = |q: Vec2| (b - a).perp_dot(q - a) >= 0.0;
            let input = std::mem::take(&mut out);
            for j in 0..input.len() {
                let (cur, prev) = (input[j], input[(j + input.len() - 1) % input.len()]);
                let (ci, pi) = (inside(cur), inside(prev));
                if ci != pi {
                    let (d1, d2) = ((b - a).perp_dot(prev - a), (b - a).perp_dot(cur - a));
                    let t = d1 / (d1 - d2);
                    out.push(prev + (cur - prev) * t);
                }
                if ci {
                    out.push(cur);
                }
            }
        }
        out
    }

    fn area2(p: &[Vec2]) -> f32 {
        (0..p.len())
            .map(|i| p[i].perp_dot(p[(i + 1) % p.len()]))
            .sum::<f32>()
            / 2.0
    }

    /// Every pair of faces whose planes are within `tol` m of each other, parallel, and overlap
    /// by more than `min_area` m².
    pub fn pairs(f: &[Face], tol: f32, min_area: f32) -> Vec<Pair> {
        // each face's plane, its normal turned so its largest part is positive
        let canon = |n: Vec3| {
            let a = n.abs();
            let big = if a.x >= a.y && a.x >= a.z {
                n.x
            } else if a.y >= a.z {
                n.y
            } else {
                n.z
            };
            if big < 0.0 { -n } else { n }
        };
        const NB: f32 = 64.0;
        let mut bins: HashMap<(i32, i32, i32, i64), Vec<usize>> = HashMap::new();
        let key = |n: Vec3, d: f32| {
            (
                (n.x * NB).round() as i32,
                (n.y * NB).round() as i32,
                (n.z * NB).round() as i32,
                (d / tol.max(1e-4)).floor() as i64,
            )
        };
        let planes: Vec<(Vec3, f32)> = f
            .iter()
            .map(|x| {
                let n = canon(x.n);
                (n, n.dot(x.pts[0]))
            })
            .collect();
        let lo_hi: Vec<(Vec3, Vec3)> = f
            .iter()
            .map(|x| {
                let lo = x.pts.iter().copied().fold(Vec3::splat(f32::MAX), Vec3::min);
                let hi = x.pts.iter().copied().fold(Vec3::splat(f32::MIN), Vec3::max);
                (lo, hi)
            })
            .collect();
        for (i, &(n, d)) in planes.iter().enumerate() {
            bins.entry(key(n, d)).or_default().push(i);
        }
        let mut out = Vec::new();
        for (i, &(n, d)) in planes.iter().enumerate() {
            let k = key(n, d);
            let mut cands: Vec<usize> = Vec::new();
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        for dd in -1..=1 {
                            if let Some(v) = bins.get(&(k.0 + dx, k.1 + dy, k.2 + dz, k.3 + dd)) {
                                cands.extend(v.iter().copied().filter(|&j| j > i));
                            }
                        }
                    }
                }
            }
            cands.sort_unstable();
            cands.dedup();
            let (lo, hi) = lo_hi[i];
            for j in cands {
                let (n2, _) = planes[j];
                if n.dot(n2) < 1.0 - 1e-5 {
                    continue;
                }
                let (lo2, hi2) = lo_hi[j];
                let g = Vec3::splat(tol + 1e-4);
                if (lo - g).cmpgt(hi2).any() || (lo2 - g).cmpgt(hi).any() {
                    continue;
                }
                let sep = f[j]
                    .pts
                    .iter()
                    .map(|p| (n.dot(*p) - d).abs())
                    .fold(0.0, f32::max);
                if sep > tol {
                    continue;
                }
                let (e1, e2) = n.any_orthonormal_pair();
                let flat = |pts: &[Vec3]| {
                    let mut q: Vec<Vec2> = pts
                        .iter()
                        .map(|p| Vec2::new(e1.dot(*p), e2.dot(*p)))
                        .collect();
                    if area2(&q) < 0.0 {
                        q.reverse();
                    }
                    q
                };
                let (pa, pb) = (flat(&f[i].pts), flat(&f[j].pts));
                let o = clip(&pa, &pb);
                if o.len() < 3 {
                    continue;
                }
                let area = area2(&o).abs();
                if area <= min_area {
                    continue;
                }
                let per: f32 = (0..o.len())
                    .map(|k| (o[(k + 1) % o.len()] - o[k]).length())
                    .sum();
                let mid = o.iter().copied().sum::<Vec2>() / o.len() as f32;
                let back = |q: Vec2| e1 * q.x + e2 * q.y + n * d;
                let mut at = vec![back(mid)];
                at.extend(o.iter().map(|&q| back(q + (mid - q) * 0.1)));
                out.push(Pair {
                    a: i,
                    b: j,
                    sep,
                    area,
                    width: 2.0 * area / per.max(1e-9),
                    same: f[i].n.dot(f[j].n) > 0.0,
                    at,
                });
            }
        }
        out
    }

    /// The closed solids of the town: a point inside one cannot be seen from outside it.
    pub struct Solids {
        boxes: Vec<[f32; 6]>,
        rboxes: Vec<(Vec3, Vec3, Quat)>,
        /// Cylinders and cones: x, y, z, r, h, their sides, and whether it narrows to a point (a
        /// cone).
        rounds: Vec<([f32; 5], u32, bool)>,
        /// The sidewalks' round corners (x, z, r, w, h, a0, span): closed by the road under them.
        corners: Vec<[f32; 7]>,
        /// The ground's own surfaces facing up (the banked road, the rough ground, the berms,
        /// the rocks, the ramps): under one is solid, all the way down.
        ground: Vec<[Vec3; 3]>,
        grid: HashMap<(i32, i32), Vec<(u8, usize)>>,
    }

    impl Solids {
        /// The closed ones of `c`'s parts: boxes, cylinders and cones with their undersides drawn
        /// or standing on something, cylinders capped or with a cone over them, turned boxes, the
        /// sidewalks' corners, the glowing boxes, and the ground under its surfaces.
        pub fn of(c: &City) -> Solids {
            let t = Tops::of(&c.parts);
            let mut s = Solids {
                boxes: Vec::new(),
                rboxes: Vec::new(),
                rounds: Vec::new(),
                corners: Vec::new(),
                ground: Vec::new(),
                grid: HashMap::new(),
            };
            let mut xz: Vec<(u8, usize, [f32; 4])> = Vec::new();
            // (the cones standing on each cylinder's open top close it)
            let lids: Vec<[f32; 4]> = c
                .parts
                .iter()
                .filter_map(|p| match p {
                    Part::Cone { x, y, z, r, .. } => Some([*x, *y, *z, *r]),
                    _ => None,
                })
                .collect();
            for p in &c.parts {
                match p {
                    Part::Box { b, bottom, .. } => {
                        let r = [b[0], b[2], b[3], b[5]];
                        if *bottom || t.hold_rect(b[1], r) {
                            xz.push((0, s.boxes.len(), r));
                            s.boxes.push(*b);
                        }
                    }
                    Part::Rbox {
                        c: cc, h, q, skin, ..
                    } => {
                        let q = Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize();
                        let (h, cc) = drawn(Vec3::from(*h), Vec3::from(*cc), q, *skin);
                        let r = h.length();
                        xz.push((1, s.rboxes.len(), [cc.x - r, cc.z - r, cc.x + r, cc.z + r]));
                        s.rboxes.push((cc, h, q));
                    }
                    Part::Cyl {
                        x,
                        y,
                        z,
                        r,
                        h,
                        cap,
                        bottom,
                        sides,
                        ..
                    } => {
                        let lid = *cap
                            || lids.iter().any(|l| {
                                (l[1] - (y + h)).abs() <= RESTS
                                    && (l[0] - x).hypot(l[2] - z) + r <= l[3] + RESTS
                            });
                        if lid && (*bottom || t.hold_disc(*y, *x, *z, *r)) {
                            xz.push((2, s.rounds.len(), [x - r, z - r, x + r, z + r]));
                            s.rounds.push(([*x, *y, *z, *r, *h], *sides, false));
                        }
                    }
                    Part::Cone {
                        x,
                        y,
                        z,
                        r,
                        h,
                        base,
                        sides,
                        ..
                    } => {
                        if *base || t.hold_disc(*y, *x, *z, *r) {
                            xz.push((2, s.rounds.len(), [x - r, z - r, x + r, z + r]));
                            s.rounds.push(([*x, *y, *z, *r, *h], *sides, true));
                        }
                    }
                    Part::Corner {
                        x,
                        z,
                        r,
                        w,
                        h,
                        a0,
                        span,
                        ..
                    } => {
                        xz.push((3, s.corners.len(), [x - r, z - r, x + r, z + r]));
                        s.corners.push([*x, *z, *r, *w, *h, *a0, *span]);
                    }
                    Part::Surface { v, t, lift, .. } => {
                        for tri in t {
                            let p = tri.map(|k| Vec3::from(v[k as usize]) + Vec3::Y * *lift);
                            let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                            if n.y >= 0.3 {
                                let lo = p[0].min(p[1]).min(p[2]);
                                let hi = p[0].max(p[1]).max(p[2]);
                                xz.push((4, s.ground.len(), [lo.x, lo.z, hi.x, hi.z]));
                                s.ground.push(p);
                            }
                        }
                    }
                    _ => {}
                }
            }
            for b in &c.glow_boxes {
                xz.push((0, s.boxes.len(), [b[0], b[2], b[3], b[5]]));
                s.boxes.push(*b);
            }
            for (kind, i, r) in xz {
                let (a, b) = (cell(r[0], r[1]), cell(r[2], r[3]));
                for gx in a.0..=b.0 {
                    for gz in a.1..=b.1 {
                        s.grid.entry((gx, gz)).or_default().push((kind, i));
                    }
                }
            }
            s
        }

        /// Whether `p` is inside a closed solid (or under the ground).
        pub fn inside(&self, p: Vec3) -> bool {
            if p.y < 0.0 {
                return true;
            }
            let Some(list) = self.grid.get(&cell(p.x, p.z)) else {
                return false;
            };
            list.iter().any(|&(kind, i)| match kind {
                0 => {
                    let b = &self.boxes[i];
                    p.x > b[0] && p.x < b[3] && p.y > b[1] && p.y < b[4] && p.z > b[2] && p.z < b[5]
                }
                1 => {
                    let (c, h, q) = self.rboxes[i];
                    let l = q.inverse() * (p - c);
                    l.abs().cmplt(h).all()
                }
                2 => {
                    // (inside the polygon the page draws: within its side's apothem)
                    let ([x, y, z, r, h], n, cone) = self.rounds[i];
                    let r = if cone { r * (1.0 - (p.y - y) / h) } else { r };
                    let (dx, dz) = (p.x - x, p.z - z);
                    let step = std::f32::consts::TAU / n as f32;
                    let mid = ((dz.atan2(dx).rem_euclid(std::f32::consts::TAU) / step).floor()
                        + 0.5)
                        * step;
                    p.y > y
                        && p.y < y + h
                        && dx * mid.cos() + dz * mid.sin() < r * (step / 2.0).cos()
                }
                3 => {
                    let [x, z, r, w, h, a0, span] = self.corners[i];
                    let (dx, dz) = (p.x - x, p.z - z);
                    let a = (dz.atan2(dx) - a0).rem_euclid(std::f32::consts::TAU);
                    let d = dx.hypot(dz);
                    let top = if d <= r - w { h } else { h * (r - d) / w };
                    a < span && d < r && p.y < top
                }
                _ => {
                    // under a surface of the ground: the point's height under the triangle's
                    let [a, b, c] = self.ground[i];
                    let (v0, v1, q) = (b - a, c - a, p - a);
                    let d = v0.x * v1.z - v1.x * v0.z;
                    if d.abs() < 1e-9 {
                        return false;
                    }
                    let u = (q.x * v1.z - v1.x * q.z) / d;
                    let v = (v0.x * q.z - q.x * v0.z) / d;
                    u >= 0.0 && v >= 0.0 && u + v <= 1.0 && p.y < a.y + u * v0.y + v * v1.y
                }
            })
        }
    }

    /// Whether the face can be seen from behind: a point just behind it (its middle, and near
    /// each corner) not inside a closed solid. Drawn one-sided, such a face vanishes from there.
    pub fn seen_from_behind(f: &Face, s: &Solids) -> Option<Vec3> {
        let m = f.centre();
        std::iter::once(m)
            .chain(f.pts.iter().map(|&p| p + (m - p) * 0.1))
            .find(|&p| open_behind(p, f.n, s))
            .map(|p| p - f.n * 0.01)
    }

    /// Whether there is room behind `p` (on a face looking along `n`) to see it from: nothing
    /// solid (nor the ground) within half a metre behind it, room for an eye (the camera stands
    /// 1.6 m up on a body, its near plane 0.25 m out). A floor's line a few millimetres over the
    /// floor is seen from above only, the water from above its bed, a ceiling's face from under
    /// the roof it hangs from.
    fn open_behind(p: Vec3, n: Vec3, s: &Solids) -> bool {
        [0.01, 0.03, 0.1, 0.2, 0.3, 0.5]
            .iter()
            .all(|&d| !s.inside(p - n * d))
    }

    mod tests {
        use super::*;
        use crate::city::{generate, take_props};

        /// Every seed the play tests build a town of.
        const SEEDS: [u32; 9] = [1987, 7, 1, 2, 3, 42, 777, 2024, 2026];
        /// An overlap thinner than this is two faces meeting along an edge (the arithmetic's
        /// last digits), not a panel: metres.
        const SLIVER: f32 = 0.001;
        /// How near two faces facing the same way may be where both are seen, metres: a
        /// centimetre (less a little for the arithmetic). The depth buffer's step (24 bits, the
        /// camera's near plane at 0.25 m) grows with the square of the distance; at 4 mm a line
        /// on a floor fought the floor from a few tens of metres.
        const APART: f32 = 0.009;

        /// The town as the page gets it: the props lifted out (D-29).
        fn town(seed: u32) -> City {
            let mut c = generate(seed);
            take_props(&mut c);
            c
        }

        fn name(c: &City, f: &Face) -> String {
            let r = |v: f32| (v * 100.0).round() / 100.0;
            match f.of {
                Of::Part(i, k) => {
                    let what = match &c.parts[i] {
                        Part::Box { b, .. } => format!("box {:?}", b.map(r)),
                        Part::Rbox { c, .. } => format!("rbox at {:?}", c.map(r)),
                        Part::Quad { p0, .. } => format!("quad at {:?}", p0.map(r)),
                        Part::Cyl { x, y, z, .. } => format!("cyl at ({x:.2}, {y:.2}, {z:.2})"),
                        Part::Cone { x, y, z, .. } => format!("cone at ({x:.2}, {y:.2}, {z:.2})"),
                        Part::Surface { .. } => "surface".into(),
                        Part::Corner { x, z, .. } => format!("corner at ({x:.2}, {z:.2})"),
                        Part::Gone => "gone".into(),
                    };
                    format!("{} {what} face {k}", f.slot)
                }
                Of::Glow(ch, k) => format!("glow ch {ch} triangle {k} ({})", f.slot),
                Of::Sign(i) => format!("sign {i} {:?}", c.signs[i].text),
            }
        }

        /// What the town can show of faces in one place, and of faces seen from behind.
        #[derive(Default)]
        struct Survey {
            faces: usize,
            /// Two faces of the town in one plane facing the same way, where they can be seen:
            /// they fight whichever sides are drawn.
            same: Vec<String>,
            /// Facing each other, where they can be seen: they fight only drawn from both sides.
            opposite: Vec<String>,
            /// A glowing face or a sign (drawn from both sides) on a face of the town, or two
            /// glowing faces of different colours, where they can be seen.
            glow: Vec<String>,
            /// Faces of the town that can be seen from behind: drawn one-sided, they vanish there.
            behind: Vec<String>,
            inside_out: Vec<String>,
            /// Quads wound against the normal they are lit by: drawn one-sided, they show only
            /// from behind.
            wound: Vec<String>,
        }

        fn survey(c: &City, tol: f32) -> Survey {
            let f = faces(c);
            let s = Solids::of(c);
            let ps = pairs(&f, tol, 1e-4);
            let mut out = Survey {
                faces: f.len(),
                ..Survey::default()
            };
            // (a face backed by one facing the other way in the same place is drawn both sides)
            let mut twin = vec![false; f.len()];
            let area = |x: &Face| {
                let mut n = Vec3::ZERO;
                for i in 1..x.pts.len() - 1 {
                    n += (x.pts[i] - x.pts[0]).cross(x.pts[i + 1] - x.pts[0]);
                }
                n.length() / 2.0
            };
            for p in &ps {
                let (a, b) = (&f[p.a], &f[p.b]);
                let open = |x: &Face| p.at.iter().any(|&q| !s.inside(q + x.n * 0.004));
                let line = || {
                    format!(
                        "{} | {} | {:.4} m apart, {:.4} m² over each other at {:.2}",
                        name(c, a),
                        name(c, b),
                        p.sep,
                        p.area,
                        p.at[0]
                    )
                };
                if !p.same && !a.two && !b.two && p.sep < SAME_PLANE {
                    if p.area >= 0.99 * area(a) {
                        twin[p.a] = true;
                    }
                    if p.area >= 0.99 * area(b) {
                        twin[p.b] = true;
                    }
                }
                if p.width < SLIVER || !(open(a) || open(b)) {
                    continue;
                }
                if a.two || b.two {
                    if a.slot != b.slot {
                        out.glow.push(line());
                    }
                } else if p.same {
                    out.same.push(line());
                } else {
                    out.opposite.push(line());
                }
            }
            for (i, x) in f.iter().enumerate() {
                if x.two || twin[i] {
                    continue;
                }
                if let Some(at) = seen_from_behind(x, &s) {
                    out.behind
                        .push(format!("{} seen from behind at {:.2}", name(c, x), at));
                }
                if let Of::Part(k, _) = x.of {
                    if let Part::Quad { n, .. } = &c.parts[k] {
                        if x.n.dot(Vec3::from(*n)) < 0.99 {
                            out.wound.push(name(c, x));
                        }
                    }
                }
            }
            for p in &c.parts {
                if let Part::Box { b, s, .. } = p {
                    if b[0] > b[3] || b[1] > b[4] || b[2] > b[5] {
                        out.inside_out.push(format!("{s} {b:?}"));
                    }
                }
            }
            out
        }

        fn show(what: &str, v: &[String]) {
            println!("    {what}: {}", v.len());
            for l in v
                .iter()
                .take(std::env::var("EX").map(|s| s.parse().unwrap()).unwrap_or(3))
            {
                println!("      {l}");
            }
        }

        /// The town's faces in one place, for every seed the tests use: none the page can show
        /// (D-94). Two faces in one plane facing the same way fight whichever sides are drawn;
        /// facing each other they fight only drawn from both sides, so the page draws the town
        /// one-sided, and every face that can be seen from behind (an underside) has a face of
        /// its own looking that way.
        #[test]
        fn no_two_faces_of_the_town_in_one_place() {
            let page = std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("web/index.html"),
            )
            .unwrap();
            let lit = page
                .lines()
                .find(|l| l.starts_with("const litMat = "))
                .expect("the town's material");
            assert!(
                lit.contains("side: T.FrontSide"),
                "the town drawn one-sided: {lit}"
            );
            for seed in SEEDS {
                let c = town(seed);
                let s = survey(&c, APART);
                println!(
                    "seed {seed}: {} faces; within {APART} m of one plane and seen: {} facing the \
                     same way, {} facing each other (one-sided, never drawn together), {} glowing \
                     on the town; {} seen from behind, {} boxes inside out, {} quads wound against \
                     their normal",
                    s.faces,
                    s.same.len(),
                    s.opposite.len(),
                    s.glow.len(),
                    s.behind.len(),
                    s.inside_out.len(),
                    s.wound.len()
                );
                for (what, v) in [
                    ("same", &s.same),
                    ("glow", &s.glow),
                    ("behind", &s.behind),
                    ("inside out", &s.inside_out),
                    ("wound", &s.wound),
                ] {
                    if !v.is_empty() {
                        show(what, v);
                    }
                }
                assert!(s.same.is_empty(), "seed {seed}: faces in one place");
                assert!(s.glow.is_empty(), "seed {seed}: glow on the town's faces");
                assert!(s.behind.is_empty(), "seed {seed}: faces seen from behind");
                assert!(s.inside_out.is_empty(), "seed {seed}: boxes inside out");
                assert!(s.wound.is_empty(), "seed {seed}: quads wound backwards");
            }
        }

        /// How far a glow's middle (a halo: a sprite the page tests at its middle's depth) must
        /// stand in front of any face of the town, metres; less, and as the view moves the sprite
        /// pops in and out where the face's depth and its middle's fight (D-94's "not yet").
        const HALO_CLEAR: f32 = 0.05;

        /// Every halo of the town, and of the things lifted out of it to move (D-102, `things`),
        /// whose middle sits within `HALO_CLEAR` of a face it is over, in front or behind, the
        /// town's or (a thing's) its own: each one's channel, middle and what it is at. (A middle
        /// deeper inside a solid is hidden by it, steadily: the glow shows round it.)
        fn halos_at_faces(c: &City, things: &[crate::city::ThingProp]) -> Vec<String> {
            let f = faces(c);
            let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
            for (i, x) in f.iter().enumerate() {
                if !matches!(x.of, Of::Part(..)) {
                    continue;
                }
                let lo = x.pts.iter().fold(Vec3::splat(f32::MAX), |a, p| a.min(*p));
                let hi = x.pts.iter().fold(Vec3::splat(f32::MIN), |a, p| a.max(*p));
                let (a, b) = (
                    cell(lo.x - HALO_CLEAR, lo.z - HALO_CLEAR),
                    cell(hi.x + HALO_CLEAR, hi.z + HALO_CLEAR),
                );
                // (a face over a few hundred cells is the ground: no glow sits on it)
                if (b.0 - a.0 + 1) * (b.1 - a.1 + 1) > 400 {
                    continue;
                }
                for gx in a.0..=b.0 {
                    for gz in a.1..=b.1 {
                        grid.entry((gx, gz)).or_default().push(i);
                    }
                }
            }
            // (over a face: on the inner side of every edge)
            let over = |x: &Face, p: Vec3, d: f32| {
                let q = p - x.n * d;
                let n = x.pts.len();
                (0..n).all(|e| {
                    let (a, b) = (x.pts[e], x.pts[(e + 1) % n]);
                    (b - a).cross(q - a).dot(x.n) >= -1e-5
                })
            };
            let mut halos: Vec<(usize, Vec3, Option<usize>)> = Vec::new();
            for (ch, h) in c.halos.iter().enumerate() {
                for k in 0..h.s.len() {
                    halos.push((
                        ch,
                        Vec3::new(h.p[k * 3], h.p[k * 3 + 1], h.p[k * 3 + 2]),
                        None,
                    ));
                }
            }
            for (t, th) in things.iter().enumerate() {
                for h in &th.halos {
                    halos.push((h.3 as usize, h.0, Some(t)));
                }
            }
            let mut out = Vec::new();
            for (ch, p, of) in halos {
                let whose = of.map_or(String::new(), |t| {
                    format!(" (a {}'s)", things[t].kind.name())
                });
                let town = grid
                    .get(&cell(p.x, p.z))
                    .into_iter()
                    .flatten()
                    .find_map(|&i| {
                        let x = &f[i];
                        let d = (p - x.pts[0]).dot(x.n);
                        (d.abs() < HALO_CLEAR && over(x, p, d)).then(|| (d, name(c, x)))
                    });
                // (a thing's own faces as the page draws its boxes)
                let own = of.and_then(|t| {
                    things[t].shapes.iter().filter(|sh| !sh.cyl).find_map(|sh| {
                        box_faces(sh.half).iter().find_map(|(c0, u, v)| {
                            let pts: Vec<Vec3> = quad(*c0, *u, *v)
                                .into_iter()
                                .map(|q| sh.centre + sh.rot * q)
                                .collect();
                            let x = Face::new(pts, Of::Sign(0), false, &sh.slot)?;
                            let d = (p - x.pts[0]).dot(x.n);
                            (d.abs() < HALO_CLEAR && over(&x, p, d))
                                .then(|| (d, format!("its own {} box", sh.slot)))
                        })
                    })
                });
                if let Some((d, what)) = town.or(own) {
                    out.push(format!(
                        "ch {ch} halo{whose} at {p:.2?}: {:.3} m {} {what}",
                        d.abs(),
                        if d >= 0.0 { "in front of" } else { "behind" },
                    ));
                }
            }
            out
        }

        /// No glow's middle sits in or at a face of the town (D-102: a lamp's glow popped in and
        /// out where its middle sat at a wall's face, D-94).
        #[test]
        fn no_glow_sits_at_a_face() {
            for seed in SEEDS {
                let mut c = generate(seed);
                let props = take_props(&mut c);
                let at = halos_at_faces(&c, &props.things);
                let halos: usize = c.halos.iter().map(|h| h.s.len()).sum::<usize>()
                    + props.things.iter().map(|t| t.halos.len()).sum::<usize>();
                println!(
                    "seed {seed}: {halos} halos, {} within {HALO_CLEAR} m of a face",
                    at.len()
                );
                for l in at.iter().take(20) {
                    println!("      {l}");
                }
                assert!(at.is_empty(), "seed {seed}: glows at faces");
            }
        }

        /// The report (`SEEDS=1987,7 TOL=0.01 EX=20`): every kind, with examples.
        #[test]
        #[ignore]
        fn surfaces_report() {
            let seeds: Vec<u32> = std::env::var("SEEDS")
                .map(|s| s.split(',').map(|x| x.parse().unwrap()).collect())
                .unwrap_or(SEEDS.to_vec());
            let tol: f32 = std::env::var("TOL")
                .map(|s| s.parse().unwrap())
                .unwrap_or(SAME_PLANE);
            for seed in seeds {
                let c = town(seed);
                let s = survey(&c, tol);
                println!("seed {seed}: {} faces, within {tol} m:", s.faces);
                show("same", &s.same);
                show("opposite", &s.opposite);
                show("glow", &s.glow);
                show("behind", &s.behind);
                show("inside out", &s.inside_out);
                show("wound", &s.wound);
            }
        }
    }
}
