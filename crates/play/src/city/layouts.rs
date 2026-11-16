//! A family of town layouts (D-180; the owner, 2026-11-15, on three sketches of towns that are not a
//! grid: "i like all three city layouts, let's have those (and maybe others eventually) as part of
//! the occasional rotation").
//!
//! - **A layout is a street plan** (`plan`): the streets' centre lines inside the town's square, each
//!   with its half width. Every plan keeps the grid's streets where they run out of the town (the
//!   edge streets and the middle band), so the highway's ramps, the race track's approaches, the
//!   north district with the spawn and the hospital, and the places on the court house's block and
//!   the middle block stay where they are, and the drivers' whole town graph joins the plan where it
//!   always joined the grid.
//! - **The blocks are the plan's faces** (`graph`, `faces`, `inset`): the streets cut where they
//!   meet, the loops they close, each inset by the streets' half widths along it. A face too small
//!   for a block is an island, kerbed and paved.
//! - **A block's plots** (`frontage_plots`): along each of its streets, square to that side, each in
//!   a frame of its own (`daily::Plot`): its town is made square in that frame and turned into place
//!   (`daily::turn_city`). What they leave is trees.
//! - The grid (`Layout::Grid`) is the town as the generator has always made it, to the bit; the others
//!   build on it (`generate_layout`): its places' blocks, its highway, its outskirts and its district,
//!   only its generated blocks and its street marks drawn from the plan.

use super::*;
use serde::Deserialize;

/// The layouts, in the order a full regeneration takes them (`Layout::next`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    /// The grid the generator has always made.
    #[default]
    Grid,
    /// A: a diagonal boulevard across the north, the south a grid shifted off the main streets.
    Avenue,
}

impl Layout {
    /// Every layout, in the rotation's order.
    pub const ALL: [Layout; 2] = [Layout::Grid, Layout::Avenue];

    /// The layout after this one in the rotation.
    pub fn next(self) -> Layout {
        let i = Layout::ALL.iter().position(|l| *l == self).unwrap_or(0);
        Layout::ALL[(i + 1) % Layout::ALL.len()]
    }

    /// Its name (`PLAY_TOWN_LAYOUT`, the log).
    pub fn name(self) -> &'static str {
        match self {
            Layout::Grid => "grid",
            Layout::Avenue => "avenue",
        }
    }

    /// The layout of that name, if one.
    pub fn named(name: &str) -> Option<Layout> {
        Layout::ALL
            .iter()
            .copied()
            .find(|l| l.name() == name.trim())
    }
}

/// A street of a plan: its centre line (y 0) and its half width, kerb to middle (m).
#[derive(Clone, Debug)]
pub struct Street {
    pub pts: Vec<Vec3>,
    pub half: f32,
}

/// Layout `layout`'s streets for the town of `seed` (`st`: the grid's four lines each way, which every
/// plan keeps where the streets run out of the town).
pub fn plan(layout: Layout, seed: u32, st: &[f32]) -> Vec<Street> {
    let half = STREET / 2.0;
    let s = |pts: &[(f32, f32)], half: f32| Street {
        pts: pts.iter().map(|&(x, z)| Vec3::new(x, 0.0, z)).collect(),
        half,
    };
    let (a, b, c, d) = (st[0], st[1], st[2], st[3]);
    match layout {
        Layout::Grid => {
            let mut out = Vec::new();
            for &v in st {
                out.push(s(&[(v, a), (v, d)], half));
                out.push(s(&[(a, v), (d, v)], half));
            }
            out
        }
        Layout::Avenue => {
            let mut r = Rng(seed ^ 0xa7e9_0e01);
            // (each on the half metre, so its blocks' square sides stand on the smart zombies' map's
            // grid, as the raised places on them must)
            let mut j = |m: f32| ((((r.next() as f32) * 2.0 - 1.0) * m) * 2.0).round() / 2.0;
            let (sw1, sw2) = (-62.0 + j(6.0), 24.0 + j(6.0));
            let cross = -82.0 + j(5.0);
            let east = 18.0 + j(8.0);
            let se = -84.0 + j(6.0);
            let nw = -84.0 + j(6.0);
            vec![
                // the town's edge streets
                s(&[(a, a), (a, d)], half),
                s(&[(d, a), (d, d)], half),
                s(&[(a, a), (d, a)], half),
                s(&[(a, d), (d, d)], half),
                // the middle band round the court house's block and the middle block, kept
                s(&[(a, b), (d, b)], half),
                s(&[(a, c), (d, c)], half),
                s(&[(b, b), (b, d)], half),
                s(&[(c, b), (c, d)], half),
                // the boulevard: from the west street at z 41 to the north-east corner
                s(&[(a, c), (d, d)], half + 2.0),
                // north-west, a street down to the boulevard
                s(&[(nw, d), (nw, c + (nw - a) * (d - c) / (d - a))], half),
                // the south: a grid off the main streets, its streets meeting theirs in T-junctions
                s(&[(sw1, a), (sw1, b)], half),
                s(&[(sw2, a), (sw2, b)], half),
                // (a lane, its blocks deep enough for plots either side)
                s(&[(a, cross), (sw2, cross)], LANE),
                // the south-east: a street across it from the corner to the band
                s(&[(d, se), (sw2 + 40.0, b)], half),
                // the east band: a street from the middle block's south-east corner up to the east street
                s(&[(c, b), (d, east)], half),
            ]
        }
    }
}

/// A point of the plan's graph, and its streets' half widths by the segment.
#[derive(Clone, Debug)]
pub struct Graph {
    pub nodes: Vec<Vec3>,
    pub edges: Vec<([usize; 2], f32)>,
}

/// The plan's graph: every street cut where it meets another (crossing it, or ending on it), points
/// within a few centimetres one, each piece an edge with its street's half width.
pub fn graph(streets: &[Street]) -> Graph {
    // every straight piece
    let mut segs: Vec<(Vec3, Vec3, f32)> = Vec::new();
    for s in streets {
        for w in s.pts.windows(2) {
            segs.push((w[0], w[1], s.half));
        }
    }
    // where each piece is cut, as shares along it
    let mut cuts: Vec<Vec<f32>> = segs.iter().map(|_| vec![0.0, 1.0]).collect();
    let n = segs.len();
    for i in 0..n {
        for k in i + 1..n {
            let (p, q, _) = segs[i];
            let (r, s, _) = segs[k];
            let (d1, d2) = (q - p, s - r);
            let den = d1.x * d2.z - d1.z * d2.x;
            if den.abs() > 1e-6 {
                let t = ((r.x - p.x) * d2.z - (r.z - p.z) * d2.x) / den;
                let u = ((r.x - p.x) * d1.z - (r.z - p.z) * d1.x) / den;
                let e1 = 0.05 / d1.length();
                let e2 = 0.05 / d2.length();
                if t > -e1 && t < 1.0 + e1 && u > -e2 && u < 1.0 + e2 {
                    cuts[i].push(t.clamp(0.0, 1.0));
                    cuts[k].push(u.clamp(0.0, 1.0));
                }
            }
        }
    }
    let mut g = Graph {
        nodes: Vec::new(),
        edges: Vec::new(),
    };
    let node = |g: &mut Graph, p: Vec3| -> usize {
        if let Some(i) = g.nodes.iter().position(|q| q.distance(p) < 0.1) {
            return i;
        }
        g.nodes.push(p);
        g.nodes.len() - 1
    };
    for (i, (p, q, half)) in segs.iter().enumerate() {
        let mut ts = cuts[i].clone();
        ts.sort_by(f32::total_cmp);
        ts.dedup_by(|a, b| (*a - *b).abs() * (*q - *p).length() < 0.1);
        for w in ts.windows(2) {
            let (a, b) = (
                node(&mut g, *p + (*q - *p) * w[0]),
                node(&mut g, *p + (*q - *p) * w[1]),
            );
            if a != b
                && !g
                    .edges
                    .iter()
                    .any(|(e, _)| (e[0] == a && e[1] == b) || (e[0] == b && e[1] == a))
            {
                g.edges.push(([a, b], *half));
            }
        }
    }
    g
}

/// The graph's faces (anticlockwise outlines, x and z), each edge's half width beside it, the outer
/// one left out; what hangs off the loops (a street to nowhere) is no face's side.
pub fn faces(g: &Graph) -> Vec<(Vec<[f32; 2]>, Vec<f32>)> {
    let n = g.nodes.len();
    // what hangs off: nodes with one edge, taken off until none is left
    let mut alive: Vec<bool> = vec![true; g.edges.len()];
    loop {
        let mut deg = vec![0usize; n];
        for (e, ok) in g.edges.iter().zip(&alive) {
            if *ok {
                deg[e.0[0]] += 1;
                deg[e.0[1]] += 1;
            }
        }
        let mut changed = false;
        for (k, e) in g.edges.iter().enumerate() {
            if alive[k] && (deg[e.0[0]] < 2 || deg[e.0[1]] < 2) {
                alive[k] = false;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    // each node's edges by their angle
    let mut around: Vec<Vec<(f32, usize, usize)>> = vec![Vec::new(); n];
    for (k, (e, _)) in g.edges.iter().enumerate() {
        if !alive[k] {
            continue;
        }
        for (a, b) in [(e[0], e[1]), (e[1], e[0])] {
            let d = g.nodes[b] - g.nodes[a];
            around[a].push((d.z.atan2(d.x), b, k));
        }
    }
    for v in around.iter_mut() {
        v.sort_by(|x, y| x.0.total_cmp(&y.0));
    }
    let mut used = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (k, (e, _)) in g.edges.iter().enumerate() {
        if !alive[k] {
            continue;
        }
        for (a0, b0) in [(e[0], e[1]), (e[1], e[0])] {
            if used.contains(&(a0, b0)) {
                continue;
            }
            let mut pts = Vec::new();
            let mut halves = Vec::new();
            let (mut a, mut b) = (a0, b0);
            let mut guard = 0;
            loop {
                used.insert((a, b));
                pts.push([g.nodes[a].x, g.nodes[a].z]);
                let k = around[a].iter().find(|x| x.1 == b).map_or(0, |x| x.2);
                halves.push(g.edges[k].1);
                // at b, the next edge: the first turning clockwise from the way back to a (so the
                // face keeps to the left: anticlockwise)
                let list = &around[b];
                let back = list.iter().position(|x| x.1 == a).unwrap_or(0);
                let next = list[(back + list.len() - 1) % list.len()];
                a = b;
                b = next.1;
                guard += 1;
                if (a, b) == (a0, b0) || guard > 10_000 {
                    break;
                }
            }
            if streets::area(&pts) > 1.0 {
                out.push((pts, halves));
            }
        }
    }
    out
}

/// A face's outline inset by each side's street half width: the block's outline, if it keeps its shape
/// (every side the way it ran, an area of at least 150 m²). A face that turns only one way loses
/// the sides the streets close over (the ground left between its other streets); one that turns
/// both ways must keep every side.
pub fn inset(face: &[[f32; 2]], halves: &[f32]) -> Option<Vec<[f32; 2]>> {
    inset_by(face, halves, 0.0, 150.0)
}

/// `inset`, every side `less` short of its street's half width, at least `least` m² left.
pub fn inset_by(face: &[[f32; 2]], halves: &[f32], less: f32, least: f32) -> Option<Vec<[f32; 2]>> {
    let halves: Vec<f32> = halves.iter().map(|h| h - less).collect();
    let out = if convex(face) {
        inset_clip(face, &halves)
    } else {
        inset_mitre(face, &halves)
    }?;
    (out.len() >= 3 && streets::area(&out) >= least).then_some(out)
}

/// Whether outline `poly` (anticlockwise) only ever turns left.
fn convex(poly: &[[f32; 2]]) -> bool {
    let n = poly.len();
    (0..n).all(|i| {
        let (p, c, nx) = (poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]);
        let cross = (c[0] - p[0]) * (nx[1] - c[1]) - (c[1] - p[1]) * (nx[0] - c[0]);
        let len = (c[0] - p[0]).hypot(c[1] - p[1]) * (nx[0] - c[0]).hypot(nx[1] - c[1]);
        cross >= -0.01 * len.max(1e-6)
    })
}

/// A convex outline inset: the ground on the inner side of every side's line moved in by its
/// street's half width (each half plane in turn, the outline cut by it), its points between two
/// sides on one line dropped.
fn inset_clip(face: &[[f32; 2]], halves: &[f32]) -> Option<Vec<[f32; 2]>> {
    let n = face.len();
    let mut poly: Vec<[f32; 2]> = face.to_vec();
    for i in 0..n {
        let (a, b) = (face[i], face[(i + 1) % n]);
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        if len < 1e-3 {
            continue;
        }
        let inward = [-(b[1] - a[1]) / len, (b[0] - a[0]) / len];
        let o = [a[0] + inward[0] * halves[i], a[1] + inward[1] * halves[i]];
        let side = |p: [f32; 2]| (p[0] - o[0]) * inward[0] + (p[1] - o[1]) * inward[1];
        let m = poly.len();
        let mut next = Vec::with_capacity(m + 1);
        for k in 0..m {
            let (p, q) = (poly[k], poly[(k + 1) % m]);
            let (sp, sq) = (side(p), side(q));
            if sp >= 0.0 {
                next.push(p);
            }
            if (sp >= 0.0) != (sq >= 0.0) {
                let t = sp / (sp - sq);
                next.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
            }
        }
        poly = next;
        if poly.len() < 3 {
            return None;
        }
    }
    // (points a few centimetres apart one; a point between two sides on one line no corner)
    let mut out: Vec<[f32; 2]> = Vec::new();
    for p in poly {
        if out
            .last()
            .is_none_or(|l: &[f32; 2]| (l[0] - p[0]).hypot(l[1] - p[1]) > 0.05)
        {
            out.push(p);
        }
    }
    while out.len() > 1
        && (out[0][0] - out[out.len() - 1][0]).hypot(out[0][1] - out[out.len() - 1][1]) <= 0.05
    {
        out.pop();
    }
    loop {
        let n = out.len();
        if n < 3 {
            return None;
        }
        let flat = (0..n).find(|&i| {
            let (p, c, nx) = (out[(i + n - 1) % n], out[i], out[(i + 1) % n]);
            let cross = (c[0] - p[0]) * (nx[1] - p[1]) - (c[1] - p[1]) * (nx[0] - p[0]);
            (cross / (nx[0] - p[0]).hypot(nx[1] - p[1]).max(1e-3)).abs() < 0.05
        });
        match flat {
            Some(i) => {
                out.remove(i);
            }
            None => break,
        }
    }
    Some(out)
}

/// An outline inset side by side, each corner where its two sides' moved lines meet; none if a side
/// turns round.
fn inset_mitre(face: &[[f32; 2]], halves: &[f32]) -> Option<Vec<[f32; 2]>> {
    // (a point between two sides on one line is no corner)
    let mut pts: Vec<[f32; 2]> = Vec::new();
    let mut hs: Vec<f32> = Vec::new();
    let n = face.len();
    for i in 0..n {
        let (p, c, nx) = (face[(i + n - 1) % n], face[i], face[(i + 1) % n]);
        let cross = (c[0] - p[0]) * (nx[1] - p[1]) - (c[1] - p[1]) * (nx[0] - p[0]);
        let len = (nx[0] - p[0]).hypot(nx[1] - p[1]).max(1e-3);
        if (cross / len).abs() < 0.05 && halves[(i + n - 1) % n] == halves[i] {
            continue;
        }
        pts.push(c);
        hs.push(halves[i]);
    }
    let n = pts.len();
    if n < 3 {
        return None;
    }
    let line = |i: usize| {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let u = Vec3::new(b[0] - a[0], 0.0, b[1] - a[1]).normalize();
        let inward = Vec3::new(-u.z, 0.0, u.x);
        (Vec3::new(a[0], 0.0, a[1]) + inward * hs[i], u)
    };
    let mut out = Vec::new();
    for i in 0..n {
        let (p, u) = line((i + n - 1) % n);
        let (q, v) = line(i);
        let den = u.x * v.z - u.z * v.x;
        if den.abs() < 1e-6 {
            return None;
        }
        let t = ((q.x - p.x) * v.z - (q.z - p.z) * v.x) / den;
        let m = p + u * t;
        out.push([m.x, m.z]);
    }
    // every side the way it ran
    for i in 0..n {
        let (a, b) = (out[i], out[(i + 1) % n]);
        let (c, d) = (pts[i], pts[(i + 1) % n]);
        if (b[0] - a[0]) * (d[0] - c[0]) + (b[1] - a[1]) * (d[1] - c[1]) <= 0.0 {
            return None;
        }
    }
    Some(out)
}

/// A lane's half width, kerb to middle (m): a lane each way of 4 m and its sidewalks.
pub const LANE: f32 = 7.0;

/// A plot this deep at least (m): a plot's town needs it (a building a metre in from each side).
pub const PLOT_DEEP: f32 = 20.0;

/// The middle of a polygon's outline (its corners' mean).
fn middle(poly: &[[f32; 2]]) -> [f32; 2] {
    let n = poly.len() as f32;
    let s = poly
        .iter()
        .fold([0.0, 0.0], |m, p| [m[0] + p[0], m[1] + p[1]]);
    [s[0] / n, s[1] / n]
}

/// Plots this deep at most (m), and about this wide along their street (m).
const PLOT_MOST: f32 = 30.0;
const PLOT_WIDE: f32 = 26.0;

/// Block `poly`'s plots (D-180): along each of its sides 22 m long or more, the longest first, in
/// that side's frame (x along it, z in from it), about 26 m wide each, as deep as fits up to 30 m and
/// at least 20 m, cut back at a slanting corner until they lie inside it and clear of the plots
/// made already. A plot's ends front a street only where its block's corner is square.
pub fn frontage_plots(poly: &[[f32; 2]], outline: usize) -> Vec<daily::Plot> {
    let n = poly.len();
    let v = |i: usize| Vec3::new(poly[i % n][0], 0.0, poly[i % n][1]);
    let len = |i: usize| v(i).distance(v(i + 1));
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| len(b).total_cmp(&len(a)).then(a.cmp(&b)));
    let mut out: Vec<daily::Plot> = Vec::new();
    for i in order {
        let (a, b) = (v(i), v(i + 1));
        let l = len(i);
        if l < 22.0 {
            continue;
        }
        let u = (b - a) / l;
        let square = |w: Vec3| w.normalize_or_zero().dot(u).abs() < 0.1;
        let block = [
            if square(a - v(i + n - 1)) { 0.0 } else { -1e3 },
            0.0,
            if square(v(i + 2) - b) { l } else { l + 1e3 },
            1e3,
        ];
        let slots = (l / PLOT_WIDE).floor().max(1.0) as usize;
        let w = l / slots as f32;
        for c in 0..slots {
            let (x0, x1) = (c as f32 * w, (c + 1) as f32 * w);
            'fit: for d in [PLOT_MOST, 26.0, 23.0, PLOT_DEEP] {
                for t in 0..=6 {
                    // (cut back from either end, or both, 3 m at a time)
                    for (t0, t1) in [(t, 0), (0, t), (t, t)] {
                        let rect = [x0 + 3.0 * t0 as f32, 0.0, x1 - 3.0 * t1 as f32, d];
                        if rect[2] - rect[0] < 16.0 {
                            continue;
                        }
                        let p = daily::Plot {
                            rect,
                            block,
                            origin: a,
                            turn: u.z.atan2(u.x),
                            outline: Some(outline),
                        };
                        if plot_inside(poly, &p) && out.iter().all(|q| plots_apart(q, &p)) {
                            out.push(p);
                            break 'fit;
                        }
                    }
                }
            }
        }
    }
    out
}

/// Whether plot `p` lies inside outline `poly` (its corners a few centimetres in; no corner of the
/// outline inside it).
fn plot_inside(poly: &[[f32; 2]], p: &daily::Plot) -> bool {
    let r = p.rect;
    let e = 0.05;
    let corners = [
        (r[0] + e, r[1] + e),
        (r[2] - e, r[1] + e),
        (r[2] - e, r[3] - e),
        (r[0] + e, r[3] - e),
    ];
    corners.iter().all(|&(x, z)| {
        let w = p.world(x, z);
        streets::in_poly(poly, [w.x, w.z])
    }) && poly.iter().all(|q| {
        let l = p.local(Vec3::new(q[0], 0.0, q[1]));
        !(l[0] > r[0] + e && l[0] < r[2] - e && l[1] > r[1] + e && l[1] < r[3] - e)
    })
}

/// Whether two plots lie apart (they may touch): no axis of either on which they overlap more than
/// a few centimetres.
fn plots_apart(a: &daily::Plot, b: &daily::Plot) -> bool {
    let corners = |p: &daily::Plot| -> Vec<Vec3> {
        let r = p.rect;
        [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])]
            .iter()
            .map(|&(x, z)| p.world(x, z))
            .collect()
    };
    let (ca, cb) = (corners(a), corners(b));
    let axes = [
        (ca[1] - ca[0]).normalize(),
        (ca[3] - ca[0]).normalize(),
        (cb[1] - cb[0]).normalize(),
        (cb[3] - cb[0]).normalize(),
    ];
    axes.iter().any(|ax| {
        let span = |c: &[Vec3]| {
            c.iter()
                .map(|p| p.dot(*ax))
                .fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d), m.1.max(d)))
        };
        let (sa, sb) = (span(&ca), span(&cb));
        sa.1 <= sb.0 + 0.05 || sb.1 <= sa.0 + 0.05
    })
}

/// How far `p` is from outline `poly`'s nearest side (m).
fn from_outline(poly: &[[f32; 2]], p: [f32; 2]) -> f32 {
    let n = poly.len();
    (0..n)
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let (ab, ap) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
            let t = ((ap[0] * ab[0] + ap[1] * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-9))
                .clamp(0.0, 1.0);
            (p[0] - (a[0] + ab[0] * t)).hypot(p[1] - (a[1] + ab[1] * t))
        })
        .fold(f32::MAX, f32::min)
}

impl Gen {
    /// Layout `layout`'s blocks from its plan (but the places' two, the court house's and the middle
    /// block, made by the grid's loop where they always stood): each face of its streets inset to a
    /// block's outline, its sidewalk along it, lamps along each side every 20 m, a booth or a barrel
    /// now and then; its plots in their frames along its inner rect; trees where its outline leaves
    /// ground beyond them.
    pub(super) fn layout_blocks(&mut self, layout: Layout, seed: u32) {
        let plan = plan(layout, seed, &self.c.streets);
        let g = graph(&plan);
        let places = [PLACES_BLOCK, [-30.0, -30.0, 30.0, 30.0]];
        let mut r = Rng(seed ^ 0x6c61_7974);
        for (face, halves) in faces(&g) {
            let Some(poly) = inset(&face, &halves) else {
                // (too small a face for a block: an island, kerbed and paved, a metre in from the
                // road's edge, a tree on it if it has room)
                if let Some(island) = inset_by(&face, &halves, SIDEWALK - 1.0, 12.0) {
                    self.sidewalk_poly(&island, 1.0);
                    if streets::area(&island) > 60.0 {
                        let m = middle(&island);
                        if from_outline(&island, m) > 1.5 {
                            self.tree(m[0], m[1]);
                        }
                    }
                    self.c.layout_islands.push(island);
                }
                continue;
            };
            let m = middle(&poly);
            if places.iter().any(|p| daily::inside(*p, m[0], m[1])) {
                continue;
            }
            let k = self.c.layout_blocks.len();
            self.sidewalk_poly(&poly, SIDEWALK);
            let n = poly.len();
            for i in 0..n {
                let chain = vec![
                    Vec3::new(poly[i][0], 0.0, poly[i][1]),
                    Vec3::new(poly[(i + 1) % n][0], 0.0, poly[(i + 1) % n][1]),
                ];
                let len = streets::chain_len(&chain);
                let mut a = 10.0;
                while a < len - 4.0 {
                    let f = streets::face_at(&chain, a);
                    let (pp, hd) = (at(&f, a, SIDEWALK - 0.6), at(&f, a, SIDEWALK + 0.9));
                    let lit =
                        (r.next() < 0.75).then_some(if r.next() < 0.8 { STEADY } else { BUZZ });
                    let start = self.mark();
                    self.place(
                        "lamp-post",
                        Vec3::new(pp[0], 0.15, pp[1]),
                        facing_out(&f),
                        &[("reach", 1.5)],
                        None,
                        lit.map(|ch| (ch, "#ffd9a0")),
                    );
                    if let Some(ch) = lit {
                        self.light(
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
                    }
                    let made = self.marked(start);
                    self.c.posts.push(PostMark {
                        file: "lamp-post",
                        base: Vec3::new(pp[0], 0.15, pp[1]),
                        head: Vec3::new(hd[0], 6.86, hd[1]),
                        lit,
                        head2: None,
                        made,
                    });
                    a += 20.0;
                }
                if len > 14.0 && r.next() < 0.2 {
                    let a = 5.0 + (len - 10.0) * r.next() as f32;
                    let f = streets::face_at(&chain, a);
                    let pp = at(&f, a, SIDEWALK - 1.6);
                    self.barrel(pp[0], pp[1], 0.15);
                }
            }
            // its plots along its streets, square to each side, the longest sides first
            let plots = frontage_plots(&poly, k);
            // trees on what its plots leave of it
            let (x0, z0, x1, z1) = poly
                .iter()
                .fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |m, p| {
                    (m.0.min(p[0]), m.1.min(p[1]), m.2.max(p[0]), m.3.max(p[1]))
                });
            let mut z = z0 + 4.0;
            while z < z1 - 3.0 {
                let mut x = x0 + 4.0;
                while x < x1 - 3.0 {
                    let p = [
                        x + (r.next() as f32 - 0.5) * 3.0,
                        z + (r.next() as f32 - 0.5) * 3.0,
                    ];
                    let on_plot = plots.iter().any(|q| {
                        let l = q.local(Vec3::new(p[0], 0.0, p[1]));
                        let r = q.rect;
                        l[0] > r[0] - 1.0
                            && l[0] < r[2] + 1.0
                            && l[1] > r[1] - 1.0
                            && l[1] < r[3] + 1.0
                    });
                    if streets::in_poly(&poly, p)
                        && from_outline(&poly, p) > 2.5
                        && !on_plot
                        && r.next() < 0.6
                    {
                        self.tree(p[0], p[1]);
                    }
                    x += 9.0;
                }
                z += 9.0;
            }
            self.c.layout_plots.extend(plots);
            self.c.layout_blocks.push(poly);
        }
        self.c.layout_graph = Some(g);
    }

    /// A layout's blocks that are rects square to the town (x0, z0, x1, z1), for the alleys.
    pub(super) fn layout_inners(&self) -> Vec<[f32; 4]> {
        self.c
            .layout_blocks
            .iter()
            .filter(|poly| {
                let n = poly.len();
                n == 4
                    && (0..n).all(|i| {
                        let (a, b) = (poly[i], poly[(i + 1) % n]);
                        (a[0] - b[0]).abs() < 1e-3 || (a[1] - b[1]).abs() < 1e-3
                    })
            })
            .map(|poly| {
                poly.iter()
                    .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |m, p| {
                        [
                            m[0].min(p[0]),
                            m[1].min(p[1]),
                            m[2].max(p[0]),
                            m[3].max(p[1]),
                        ]
                    })
            })
            .collect()
    }

    /// Every layout plot an alley's walls stand on cut back off them (a metre's room kept): the
    /// bigger piece of it kept if 12 m or more each way, else the plot given up to the alley.
    pub(super) fn cut_plots_off_alleys(&mut self) {
        let rooms: Vec<[f32; 4]> = self
            .c
            .alleys
            .iter()
            .map(|a| {
                a.walls
                    .iter()
                    .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |m, w| {
                        [
                            m[0].min(w[0] - 1.0),
                            m[1].min(w[2] - 1.0),
                            m[2].max(w[3] + 1.0),
                            m[3].max(w[5] + 1.0),
                        ]
                    })
            })
            .collect();
        let mut plots = std::mem::take(&mut self.c.layout_plots);
        for room in &rooms {
            plots = plots
                .into_iter()
                .filter_map(|mut p| {
                    // (the alley's room in the plot's frame)
                    let ls: Vec<[f32; 2]> = [
                        (room[0], room[1]),
                        (room[2], room[1]),
                        (room[2], room[3]),
                        (room[0], room[3]),
                    ]
                    .iter()
                    .map(|&(x, z)| p.local(Vec3::new(x, 0.0, z)))
                    .collect();
                    let a = ls
                        .iter()
                        .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |m, q| {
                            [
                                m[0].min(q[0]),
                                m[1].min(q[1]),
                                m[2].max(q[0]),
                                m[3].max(q[1]),
                            ]
                        });
                    let r = p.rect;
                    if a[2] <= r[0] || a[0] >= r[2] || a[3] <= r[1] || a[1] >= r[3] {
                        return Some(p);
                    }
                    let pieces = [
                        [r[0], r[1], a[0].min(r[2]), r[3]],
                        [a[2].max(r[0]), r[1], r[2], r[3]],
                        [r[0], r[1], r[2], a[1].min(r[3])],
                        [r[0], a[3].max(r[1]), r[2], r[3]],
                    ];
                    let best = pieces
                        .iter()
                        .filter(|q| q[2] - q[0] >= 12.0 && q[3] - q[1] >= 12.0)
                        .max_by(|x, y| {
                            ((x[2] - x[0]) * (x[3] - x[1]))
                                .total_cmp(&((y[2] - y[0]) * (y[3] - y[1])))
                        })?;
                    p.rect = *best;
                    Some(p)
                })
                .collect();
        }
        self.c.layout_plots = plots;
    }

    /// A layout's street marks and parked cars along its plan (D-180): lane dashes along every
    /// street short of its crossings, a crossing's stripes across each arm square to it, a signal on a
    /// corner at most crossings, and a car or two along the longer streets, parked at a kerb or left
    /// in a lane.
    pub(super) fn layout_marks_and_cars(&mut self) {
        let Some(g) = self.c.layout_graph.clone() else {
            return;
        };
        let n = g.nodes.len();
        let mut deg = vec![0usize; n];
        for (e, _) in &g.edges {
            deg[e[0]] += 1;
            deg[e[1]] += 1;
        }
        for (e, half) in &g.edges {
            let (a, b) = (g.nodes[e[0]], g.nodes[e[1]]);
            let len = a.distance(b);
            let u = (b - a) / len.max(1e-6);
            let side = Vec3::new(-u.z, 0.0, u.x);
            let keep = |k: usize| if deg[k] >= 3 { half + 5.5 } else { 2.0 };
            let (ka, kb) = (keep(e[0]), keep(e[1]));
            let mut s = ka;
            while s + 3.0 < len - kb {
                let p0 = (a + u * s).with_y(0.03) - side * 0.08;
                self.facing(
                    p0.into(),
                    (u * 3.0).into(),
                    (side * 0.16).into(),
                    [0.0, 1.0, 0.0],
                    "paint",
                    9.0,
                );
                s += 6.0;
            }
            // cars along it as many to the metre as along the grid's streets (a stretch of 60 m
            // has an even chance of a slot, a slot up to two), parked at a kerb or left in a lane
            if len > 2.0 * (ka.max(kb) + 4.0) {
                let slots = len / 120.0;
                let n = slots.floor() as usize + usize::from(self.chance(slots.fract() as f64));
                for _ in 0..n {
                    for _ in 0..self.ri(0, 2) {
                        let along = self.rf(ka + 4.0, len - kb - 4.0);
                        let parked = self.chance(0.45);
                        let lane = if parked { half - 4.1 } else { 3.6 }
                            * if self.chance(0.5) { 1.0 } else { -1.0 };
                        let burnt = self.chance(0.12);
                        let lights = !burnt && self.chance(0.18);
                        let jitter = if parked {
                            self.rf(-0.05, 0.05)
                        } else {
                            self.rf(-0.5, 0.5)
                        };
                        let at = a + u * along + side * lane;
                        let fwd = if lane > 0.0 { -u } else { u };
                        let yaw = (-fwd.z).atan2(fwd.x) + jitter;
                        self.car(at.x, at.z, yaw, burnt, lights, false, 0.0, None);
                    }
                }
            }
        }
        // each crossing's stripes and its signal
        let blocks = self.c.layout_blocks.clone();
        for k in 0..n {
            if deg[k] < 3 {
                continue;
            }
            let node = g.nodes[k];
            // (an arm within 40 degrees of another runs on with it a long way: no stripes across
            // either, which would lie over each other)
            let ways: Vec<Vec3> = g
                .edges
                .iter()
                .filter_map(|(e, _)| match (e[0] == k, e[1] == k) {
                    (true, _) => Some(e[1]),
                    (_, true) => Some(e[0]),
                    _ => None,
                })
                .map(|o| (g.nodes[o] - node).normalize())
                .collect();
            for (i, way) in ways.iter().enumerate() {
                let narrow = ways
                    .iter()
                    .enumerate()
                    .any(|(j, w)| j != i && way.dot(*w) > 40f32.to_radians().cos());
                if !narrow {
                    self.crosswalk_across(node, *way);
                }
            }
            if self.chance(0.7) {
                // (on the nearest block's corner, a little in from it)
                let mut best: Option<(f32, [f32; 2], [f32; 2])> = None;
                for poly in &blocks {
                    let m = middle(poly);
                    for p in poly {
                        let d = (p[0] - node.x).hypot(p[1] - node.z);
                        if d < 20.0 && best.is_none_or(|b| d < b.0) {
                            best = Some((d, *p, m));
                        }
                    }
                }
                if let Some((_, p, m)) = best {
                    let to = Vec3::new(m[0] - p[0], 0.0, m[1] - p[1]).normalize_or_zero();
                    let at = Vec3::new(p[0], 0.15, p[1]) + to * 1.7;
                    let start = self.mark();
                    self.place("signal", at, Quat::IDENTITY, &[], None, None);
                    self.thing(start, Thing::Signal, Some(at));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D-180: the avenue builds in six towns: its plan one piece holding every crossing of the grid
    /// the streets run out of the town from; its blocks outlines that overlap neither each other
    /// nor the places' two blocks (kept as they stand); 14 plots or more, each inside its block's
    /// outline, none over another, some turned off square; the spiders' two alleys, no plot over
    /// either; 12 raised places or more, on the smart zombies' map's grid, out of the roadway.
    #[test]
    fn the_avenue_builds() {
        for seed in [1987u32, 7, 1, 2, 3, 42] {
            let c = generate_layout(seed, Layout::Avenue);
            assert_eq!(c.layout, Layout::Avenue);
            let g = c.layout_graph.as_ref().expect("its streets' graph");
            // one piece
            let mut seen = vec![false; g.nodes.len()];
            let mut todo = vec![0usize];
            seen[0] = true;
            while let Some(k) = todo.pop() {
                for (e, _) in &g.edges {
                    for (a, b) in [(e[0], e[1]), (e[1], e[0])] {
                        if a == k && !seen[b] {
                            seen[b] = true;
                            todo.push(b);
                        }
                    }
                }
            }
            assert!(seen.iter().all(|s| *s), "seed {seed}: the plan in pieces");
            // the grid's edge crossings on its streets
            for &x in &c.streets {
                for &z in &c.streets {
                    let edge =
                        x.abs() > 100.0 || z.abs() > 100.0 || (x.abs() < 50.0 && z.abs() < 50.0);
                    if !edge {
                        continue;
                    }
                    let p = Vec3::new(x, 0.0, z);
                    let on = g.edges.iter().any(|(e, _)| {
                        let (a, b) = (g.nodes[e[0]], g.nodes[e[1]]);
                        let d = b - a;
                        let t = ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0);
                        (a + d * t).distance(p) < 0.1
                    });
                    assert!(on, "seed {seed}: no street through ({x}, {z})");
                }
            }
            let blocks = &c.layout_blocks;
            assert!(blocks.len() >= 10, "seed {seed}: {} blocks", blocks.len());
            let mut turned = 0;
            let mut plotted = 0;
            for (k, poly) in blocks.iter().enumerate() {
                let m = middle(poly);
                assert!(
                    !daily::inside(PLACES_BLOCK, m[0], m[1])
                        && !daily::inside([-30.0, -30.0, 30.0, 30.0], m[0], m[1]),
                    "seed {seed}: block {k} on a place's"
                );
                for (j, other) in blocks.iter().enumerate() {
                    if j != k {
                        assert!(
                            !streets::in_poly(other, m),
                            "seed {seed}: blocks {k} and {j} overlap"
                        );
                    }
                }
                let plots: Vec<&daily::Plot> = c
                    .layout_plots
                    .iter()
                    .filter(|p| p.outline == Some(k))
                    .collect();
                for (i, a) in plots.iter().enumerate() {
                    for b in &plots[i + 1..] {
                        assert!(plots_apart(a, b), "seed {seed}: block {k}'s plots overlap");
                    }
                    let r = a.rect;
                    assert!(r[2] - r[0] >= 16.0 - 1e-3 && r[3] - r[1] >= PLOT_DEEP - 1e-3);
                }
                for p in &plots {
                    for q in p.outline() {
                        assert!(
                            streets::in_poly(poly, q) || from_outline(poly, q) < 0.6,
                            "seed {seed}: a plot of block {k} out of it at ({:.1}, {:.1})",
                            q[0],
                            q[1]
                        );
                    }
                    if (p.turn.rem_euclid(std::f32::consts::FRAC_PI_2)).min(
                        std::f32::consts::FRAC_PI_2
                            - p.turn.rem_euclid(std::f32::consts::FRAC_PI_2),
                    ) > 0.05
                    {
                        turned += 1;
                    }
                }
                plotted += plots.len();
            }
            assert!(turned > 0, "seed {seed}: every plot square");
            assert!(plotted >= 14, "seed {seed}: {plotted} plots");
            // the spiders' two alleys, no plot over either
            assert_eq!(c.alleys.len(), 2, "seed {seed}: the spiders' alleys");
            for a in &c.alleys {
                for w in &a.walls {
                    for p in &c.layout_plots {
                        let l = [
                            p.local(Vec3::new(w[0], 0.0, w[2])),
                            p.local(Vec3::new(w[3], 0.0, w[5])),
                        ];
                        let (x0, x1) = (l[0][0].min(l[1][0]), l[0][0].max(l[1][0]));
                        let (z0, z1) = (l[0][1].min(l[1][1]), l[0][1].max(l[1][1]));
                        let r = p.rect;
                        assert!(
                            x1 <= r[0] || x0 >= r[2] || z1 <= r[1] || z0 >= r[3],
                            "seed {seed}: a plot over an alley's wall"
                        );
                    }
                }
            }
            // things to climb as the grid has (D-116): on the smart zombies' map's grid, out of the
            // roadway (on a block or its sidewalk), none touching another
            assert!(
                c.raised.len() >= 12,
                "seed {seed}: {} raised places",
                c.raised.len()
            );
            let outlines = c.outlines();
            for m in &c.raised {
                let on = |v: f32| ((v / 0.5).round() * 0.5 - v).abs() < 1e-3;
                let line = if m.out.x != 0.0 { m.face.x } else { m.face.z };
                assert!(on(line), "seed {seed}: {m:?} off the grid");
                if m.kind == crate::city::RaisedKind::DockSteps {
                    continue;
                }
                for q in [
                    [m.rect[0], m.rect[1]],
                    [m.rect[2], m.rect[1]],
                    [m.rect[2], m.rect[3]],
                    [m.rect[0], m.rect[3]],
                ] {
                    let off = outlines
                        .iter()
                        .map(|o| {
                            if streets::in_poly(o, q) {
                                0.0
                            } else {
                                from_outline(o, q)
                            }
                        })
                        .fold(f32::MAX, f32::min);
                    assert!(off <= SIDEWALK + 0.01, "seed {seed}: {m:?} in the roadway");
                }
            }
            for (i, a) in c.raised.iter().enumerate() {
                for b in &c.raised[i + 1..] {
                    let apart = a.rect[0] >= b.rect[2]
                        || b.rect[0] >= a.rect[2]
                        || a.rect[1] >= b.rect[3]
                        || b.rect[1] >= a.rect[3];
                    assert!(apart, "seed {seed}: {a:?} and {b:?} touch");
                }
            }
            println!(
                "AVENUE seed {seed}: {} alleys, {} raised places, {} islands, {} cars, {} lights",
                c.alleys.len(),
                c.raised.len(),
                c.layout_islands.len(),
                c.cars.len(),
                c.lights.len()
            );
            if seed == 1987 {
                let grid = crate::city::generate(seed);
                println!(
                    "GRID seed {seed}: {} alleys, {} raised places, {} cars, {} lights",
                    grid.alleys.len(),
                    grid.raised.len(),
                    grid.cars.len(),
                    grid.lights.len()
                );
            }
            println!(
                "AVENUE seed {seed}: {} streets' pieces, {} blocks, {plotted} plots ({turned} turned off square)",
                g.edges.len(),
                blocks.len()
            );
        }
    }
}
