//! Random road pieces for learned driving (D-201, phase 1): short stretches of road, each made for
//! one manoeuvre and drawn afresh from a seed, so a driver trained or measured on them meets no
//! fixed town and no recorded path.
//!
//! A piece is data only: the roads' middles as a graph (junctions and bends as nodes, each edge's
//! half width), the route a driver is to take through it, the lane line along that route, the
//! kerbs' lines, the ground's heights (a height field: level, or gentle swells and hollows scaled
//! to a steepest grade), the cars parked at its kerbs, what stands in the road, where a driver
//! starts (and how fast and how far sideways it is going, for a slide) and the line it finishes
//! at. Play builds it in a world (`tests::learndrive`) and gives its graph to the road driver as
//! its `Roads`; a training environment will do the same.
//!
//! The pieces (`Kind`): a lane through a bend of any radius and angle, over hills or level
//! (`Lane`); a turn left or right at a junction whose arms meet at any angle, not only square
//! (`Turn`); something standing in the lane to go round, the other lane clear (`Round`); the road
//! closed across, to stop short of (`Stop`); a gap in a row of cars parked at the kerb, to pull
//! into and stop (`Kerb`); a dead end, to turn round in and come back (`UTurn`); and a car already
//! sliding, its nose turned off the way it is going, to bring back into its lane (`Slide`).
//!
//! Conventions as play's: +Y up, a heading in degrees about +Y with 0 facing +Z, and the right of
//! a way `u` along the ground `(-u.z, 0, u.x)` (+X is a vehicle's left facing +Z). The piece is
//! built round the origin; whoever lays it moves it where they like.

use glam::{Quat, Vec2, Vec3};
use serde_json::{Value, json};

/// The ground's sample spacing (m).
pub const CELL: f32 = 1.0;
/// Bare ground round the roads (m).
pub const MARGIN: f32 = 25.0;
/// The kerb's height (m) and width (m): the town's slabs are 15 cm.
pub const KERB_HIGH: f32 = 0.15;
pub const KERB_WIDE: f32 = 0.5;
/// A bend is drawn in turns of at most this (degrees), as the highway's corners are.
pub const BEND_STEP: f32 = 7.5;

/// What a piece is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Lane,
    Turn,
    Round,
    Stop,
    Kerb,
    UTurn,
    Slide,
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Kind::Lane,
        Kind::Turn,
        Kind::Round,
        Kind::Stop,
        Kind::Kerb,
        Kind::UTurn,
        Kind::Slide,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Lane => "lane",
            Kind::Turn => "turn",
            Kind::Round => "round",
            Kind::Stop => "stop",
            Kind::Kerb => "kerb",
            Kind::UTurn => "uturn",
            Kind::Slide => "slide",
        }
    }

    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == s)
    }
}

/// The ground under a piece: `n` × `n` heights `CELL` m apart from `origin` (x, z), row by row
/// along +Z (`heights[zi * n + xi]`), as Jolt's height field takes them.
#[derive(Clone, Debug)]
pub struct Ground {
    pub origin: Vec2,
    pub n: usize,
    pub heights: Vec<f32>,
}

impl Ground {
    /// The height at `(x, z)`, between the samples (0 off the field).
    pub fn at(&self, x: f32, z: f32) -> f32 {
        let fx = (x - self.origin.x) / CELL;
        let fz = (z - self.origin.y) / CELL;
        if fx < 0.0 || fz < 0.0 {
            return 0.0;
        }
        let (ix, iz) = (fx.floor() as usize, fz.floor() as usize);
        if ix + 1 >= self.n || iz + 1 >= self.n {
            return 0.0;
        }
        let (tx, tz) = (fx - ix as f32, fz - iz as f32);
        let h = |i: usize, k: usize| self.heights[k * self.n + i];
        let a = h(ix, iz) + (h(ix + 1, iz) - h(ix, iz)) * tx;
        let b = h(ix, iz + 1) + (h(ix + 1, iz + 1) - h(ix, iz + 1)) * tx;
        a + (b - a) * tz
    }

    /// Its steepest grade between neighbouring samples (rise over run).
    pub fn steepest(&self) -> f32 {
        let mut most: f32 = 0.0;
        for k in 0..self.n {
            for i in 0..self.n {
                let h = self.heights[k * self.n + i];
                if i + 1 < self.n {
                    most = most.max((self.heights[k * self.n + i + 1] - h).abs() / CELL);
                }
                if k + 1 < self.n {
                    most = most.max((self.heights[(k + 1) * self.n + i] - h).abs() / CELL);
                }
            }
        }
        most
    }

    /// Its lowest and highest.
    pub fn range(&self) -> (f32, f32) {
        self.heights
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), &h| {
                (lo.min(h), hi.max(h))
            })
    }
}

/// What stands in the road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Block {
    /// A car (play makes a real one, its engine off and its hand brake on).
    Car,
    /// A solid box (a wreck's or a barrier's stand-in, static): its half extents (m), across,
    /// up and along its heading.
    Solid(Vec3),
}

/// Something set down on the piece: where (on the ground), its heading (degrees), what.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub at: Vec3,
    pub heading: f32,
    pub what: Block,
}

/// A kerb stop (`Kind::Kerb`): the point on the road's middle level with the stop, the way along
/// the road it is come to, and the road's half width there (the kerb is that far right of the
/// middle). The driver's middle stops its own half width and a little in from the kerb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KerbStop {
    pub mid: Vec3,
    pub way: Vec3,
    pub half: f32,
    /// The gap's length between the parked cars' ends (m).
    pub gap: f32,
}

/// One random road piece.
#[derive(Clone, Debug)]
pub struct Piece {
    pub kind: Kind,
    pub seed: u64,
    /// What was drawn, for reports: name and value.
    pub drawn: Vec<(&'static str, f32)>,
    /// The roads' middles: junctions and bends as nodes (on the ground), edges between them, each
    /// edge's half width (middle to kerb, m).
    pub nodes: Vec<Vec3>,
    pub edges: Vec<[usize; 2]>,
    pub half: Vec<f32>,
    /// The nodes a driver goes through, first to last.
    pub route: Vec<usize>,
    /// How far right of the middle its lane's middle is, for this piece's roads (m): half the
    /// narrowest route edge's half width.
    pub keep: f32,
    /// The kerbs' lines (on the ground).
    pub kerbs: Vec<Vec<Vec3>>,
    pub ground: Ground,
    pub parked: Vec<Placed>,
    pub blocks: Vec<Placed>,
    /// Where a driver starts (its middle, on the ground), its heading (degrees), its speed along
    /// the road (m/s) and how far its nose is turned off that way (degrees, + left).
    pub start: Vec3,
    pub heading: f32,
    pub start_speed: f32,
    pub start_yaw: f32,
    /// The finish: a line through `finish` square to `finish_way`; crossed once the middle is past
    /// it. `Stop` is finished by stopping short of its block instead, `Kerb` by stopping at its
    /// stop.
    pub finish: Vec3,
    pub finish_way: Vec3,
    pub kerb_stop: Option<KerbStop>,
}

/// The right of a way along the ground.
pub fn right_of(u: Vec3) -> Vec3 {
    Vec3::new(-u.z, 0.0, u.x)
}

/// The way of a heading (radians, + toward +X from +Z, a turn to the left).
pub fn way_of(a: f32) -> Vec3 {
    Vec3::new(a.sin(), 0.0, a.cos())
}

/// The heading of a way (radians).
pub fn heading_of(u: Vec3) -> f32 {
    u.x.atan2(u.z)
}

fn rot(v: Vec3, a: f32) -> Vec3 {
    Quat::from_rotation_y(a) * v
}

/// The random numbers of a piece: splitmix64, its own stream from its seed (no shared state).
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// In [0, 1).
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    /// Spread evenly over the logarithm: radii from tight to wide alike.
    pub fn log_range(&mut self, lo: f32, hi: f32) -> f32 {
        (lo.ln() + (hi.ln() - lo.ln()) * self.unit()).exp()
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }

    pub fn sign(&mut self) -> f32 {
        if self.chance(0.5) { 1.0 } else { -1.0 }
    }

    /// On the half metre, as the town's streets are.
    pub fn half_metre(&mut self, lo: f32, hi: f32) -> f32 {
        (self.range(lo, hi) * 2.0).round() / 2.0
    }
}

/// A line `side` m right of the polyline `pts` (left if negative), mitred at its bends.
pub fn offset(pts: &[Vec3], side: f32) -> Vec<Vec3> {
    let n = pts.len();
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let d_in = (k > 0).then(|| (pts[k] - pts[k - 1]).with_y(0.0).normalize_or_zero());
        let d_out = (k + 1 < n).then(|| (pts[k + 1] - pts[k]).with_y(0.0).normalize_or_zero());
        let p = match (d_in, d_out) {
            (Some(a), Some(b)) => {
                let m = right_of(a) + right_of(b);
                let c = 1.0 + a.dot(b);
                if c < 0.2 {
                    pts[k] + right_of(a) * side
                } else {
                    pts[k] + m * (side / c)
                }
            }
            (Some(a), None) => pts[k] + right_of(a) * side,
            (None, Some(b)) => pts[k] + right_of(b) * side,
            (None, None) => pts[k],
        };
        out.push(p);
    }
    out
}

/// The lane along the nodes `route` of `nodes`, `keep` m right of their middles: mitred where two
/// stretches meet, out along one lane and back along the other at a turn back (the road driver's
/// `Roads::lane`, to the digit).
pub fn lane_line(nodes: &[Vec3], route: &[usize], keep: f32) -> Vec<Vec3> {
    let mut out = Vec::new();
    if route.len() < 2 {
        return route.iter().map(|&n| nodes[n]).collect();
    }
    let way = |a: usize, b: usize| (nodes[b] - nodes[a]).with_y(0.0).normalize();
    out.push(nodes[route[0]] + right_of(way(route[0], route[1])) * keep);
    for k in 1..route.len() - 1 {
        let (d1, d2) = (way(route[k - 1], route[k]), way(route[k], route[k + 1]));
        let p = nodes[route[k]];
        if d1.dot(d2) < -0.9 {
            out.push(p + right_of(d1) * keep + d1 * keep);
            out.push(p + right_of(d2) * keep + d1 * keep);
        } else if d1.dot(d2) > 0.999 {
            out.push(p + right_of(d1) * keep);
        } else if d1.dot(d2).abs() > 1e-3 {
            out.push(p + (right_of(d1) + right_of(d2)) * (keep / (1.0 + d1.dot(d2))));
        } else {
            out.push(p + right_of(d1) * keep + right_of(d2) * keep);
        }
    }
    let n = route.len();
    out.push(nodes[route[n - 1]] + right_of(way(route[n - 2], route[n - 1])) * keep);
    out
}

/// The nearest point of a polyline to `p` along the ground: its distance (m), how far along the
/// line (m) and on which side (+ right of the line).
pub fn nearest_on(line: &[Vec3], p: Vec3) -> (f32, f32, f32) {
    let mut best = (f32::INFINITY, 0.0, 0.0);
    let mut run = 0.0;
    let q = p.with_y(0.0);
    for w in line.windows(2) {
        let (a, b) = (w[0].with_y(0.0), w[1].with_y(0.0));
        let ab = b - a;
        let len = ab.length();
        if len < 1e-6 {
            continue;
        }
        let t = ((q - a).dot(ab) / (len * len)).clamp(0.0, 1.0);
        let c = a + ab * t;
        let d = c.distance(q);
        if d < best.0 {
            let side = (q - c).dot(right_of(ab / len)).signum();
            best = (d, run + t * len, side * d);
        }
        run += len;
    }
    best
}

/// A polyline's length along the ground.
pub fn length(line: &[Vec3]) -> f32 {
    line.windows(2)
        .map(|w| (w[1] - w[0]).with_y(0.0).length())
        .sum()
}

/// The point `s` m along a polyline (its last past the end) and the way there.
pub fn along(line: &[Vec3], mut s: f32) -> (Vec3, Vec3) {
    for w in line.windows(2) {
        let d = (w[1] - w[0]).with_y(0.0);
        let len = d.length();
        if len < 1e-6 {
            continue;
        }
        if s <= len {
            return (w[0] + (w[1] - w[0]) * (s / len), d / len);
        }
        s -= len;
    }
    let n = line.len();
    let u = (line[n - 1] - line[n - 2]).with_y(0.0).normalize_or_zero();
    (line[n - 1] + u * s, u)
}

/// Where two lines along the ground meet (`a + da t`, `b + db s`): `t`, `s`; none if parallel.
fn meet(a: Vec3, da: Vec3, b: Vec3, db: Vec3) -> Option<(f32, f32)> {
    let den = da.x * db.z - da.z * db.x;
    if den.abs() < 1e-6 {
        return None;
    }
    let (rx, rz) = (b.x - a.x, b.z - a.z);
    let t = (rx * db.z - rz * db.x) / den;
    let s = (rx * da.z - rz * da.x) / den;
    Some((t, s))
}

/// A road being drawn: its graph, kerbs and what stands on it, before the ground is laid.
#[derive(Default)]
struct Draft {
    nodes: Vec<Vec3>,
    edges: Vec<[usize; 2]>,
    half: Vec<f32>,
    route: Vec<usize>,
    kerbs: Vec<Vec<Vec3>>,
    parked: Vec<Placed>,
    blocks: Vec<Placed>,
    drawn: Vec<(&'static str, f32)>,
    kerb_stop: Option<KerbStop>,
}

impl Draft {
    fn node(&mut self, p: Vec3) -> usize {
        self.nodes.push(p);
        self.nodes.len() - 1
    }

    /// A road along `pts` (each a node, joined in turn), `half` m either side, its kerbs both
    /// sides; its nodes.
    fn road(&mut self, pts: &[Vec3], half: f32) -> Vec<usize> {
        let ids: Vec<usize> = pts.iter().map(|&p| self.node(p)).collect();
        for w in ids.windows(2) {
            self.edges.push([w[0], w[1]]);
            self.half.push(half);
        }
        self.kerbs.push(offset(pts, half));
        self.kerbs.push(offset(pts, -half));
        ids
    }

    /// Cars parked at the right kerb of the polyline `pts` (`half` m right of its middle) from
    /// `from` to `to` m along it, nose to tail with gaps, now and then a space; leaving out any
    /// that would stand within `clear` of a point of `keep_clear`.
    fn park_along(
        &mut self,
        rng: &mut Rng,
        pts: &[Vec3],
        half: f32,
        from: f32,
        to: f32,
        keep_clear: &[(Vec3, f32)],
    ) {
        let mut s = from;
        while s + 4.6 < to {
            let (p, u) = along(pts, s + 2.3);
            if !rng.chance(0.25) {
                let at = p + right_of(u) * (half - 1.15);
                if keep_clear
                    .iter()
                    .all(|(q, r)| at.with_y(0.0).distance(q.with_y(0.0)) > *r)
                {
                    self.parked.push(Placed {
                        at,
                        heading: heading_of(u).to_degrees(),
                        what: Block::Car,
                    });
                }
            }
            s += 4.6 + rng.range(1.0, 3.0);
        }
    }
}

/// A road's half width, as the town's: its lane-a-way streets 5 to 6 m, the grid's 11 m.
fn draw_half(rng: &mut Rng) -> f32 {
    rng.half_metre(5.0, 11.0)
}

/// A straight run-up `run` m long along +Z to the origin, then a bend of `radius` m through
/// `angle` (radians, + left), then `out` m straight on: the middle's points.
fn bend(run: f32, radius: f32, angle: f32, out: f32) -> Vec<Vec3> {
    let mut pts = vec![Vec3::new(0.0, 0.0, -run), Vec3::ZERO];
    if angle.abs() > 1e-3 {
        let side = angle.signum();
        let c = Vec3::new(side * radius, 0.0, 0.0);
        let steps = (angle.abs().to_degrees() / BEND_STEP).ceil().max(1.0) as usize;
        for k in 1..=steps {
            let a = angle * k as f32 / steps as f32;
            pts.push(c + rot(-c, a));
        }
    }
    let last = *pts.last().unwrap();
    pts.push(last + way_of(angle) * out);
    pts
}

/// A junction at the origin: arms out along `dirs` (each a way, `len` m, `half` m either side),
/// their kerbs meeting at its corners on fillets of `fillet` m where two arms are less than a
/// half turn apart, mitred where more; the arms' ends' nodes, in `dirs`' order.
fn junction(d: &mut Draft, arms: &[(Vec3, f32, f32)], fillet: f32) -> Vec<usize> {
    let c = d.node(Vec3::ZERO);
    let mut ends = Vec::new();
    for &(u, len, half) in arms {
        let e = d.node(u * len);
        d.edges.push([c, e]);
        d.half.push(half);
        ends.push(e);
    }
    // (round the junction by heading: each arm's left edge meets the next arm's right edge)
    let mut order: Vec<usize> = (0..arms.len()).collect();
    order.sort_by(|&a, &b| heading_of(arms[a].0).total_cmp(&heading_of(arms[b].0)));
    for k in 0..order.len() {
        let (i, j) = (order[k], order[(k + 1) % order.len()]);
        let (ui, li, hi) = arms[i];
        let (uj, lj, hj) = arms[j];
        let mut gap = heading_of(uj) - heading_of(ui);
        if gap <= 0.0 {
            gap += std::f32::consts::TAU;
        }
        let left_i = -right_of(ui);
        let right_j = right_of(uj);
        let far_i = ui * li + left_i * hi;
        let far_j = uj * lj + right_j * hj;
        let (ei, ej) = (left_i * hi, right_j * hj);
        let mut line = vec![far_i];
        if (gap - std::f32::consts::PI).abs() < 0.03 {
            line.push(ei);
            line.push(ej);
        } else if let Some((t, s)) = meet(ei, ui, ej, uj) {
            let k_pt = ei + ui * t;
            if gap < std::f32::consts::PI && fillet > 0.0 {
                // (a fillet tangent to both edges, as far from the corner as its radius allows,
                // never past an arm's half length)
                let half_gap = gap / 2.0;
                let mut r = fillet;
                let mut tl = r / half_gap.tan();
                let room = (li.min(lj) * 0.5).min(t.min(s) + li.min(lj) * 0.5);
                if tl > room {
                    tl = room.max(0.5);
                    r = tl * half_gap.tan();
                }
                let ti = k_pt + ui * tl;
                let tj = k_pt + uj * tl;
                let bis = (ui + uj).normalize_or_zero();
                let o = k_pt + bis * (r / half_gap.sin());
                let (a0, a1) = (heading_of(ti - o), heading_of(tj - o));
                let mut da = a1 - a0;
                while da > std::f32::consts::PI {
                    da -= std::f32::consts::TAU;
                }
                while da < -std::f32::consts::PI {
                    da += std::f32::consts::TAU;
                }
                let steps = (da.abs().to_degrees() / 10.0).ceil().max(1.0) as usize;
                line.push(ti);
                for m in 1..steps {
                    let a = a0 + da * m as f32 / steps as f32;
                    line.push(o + way_of(a) * r);
                }
                line.push(tj);
            } else {
                line.push(k_pt);
            }
        } else {
            line.push(ei);
            line.push(ej);
        }
        line.push(far_j);
        d.kerbs.push(line);
    }
    ends
}

impl Piece {
    /// A piece of `kind` drawn from `seed`.
    pub fn random(kind: Kind, seed: u64) -> Piece {
        let mut rng = Rng::new(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ kind as u64);
        let mut d = Draft::default();
        let mut start_speed = 0.0;
        let mut start_yaw = 0.0;
        let mut hills = 0.0;
        let mut finish_back = 15.0;
        match kind {
            Kind::Lane | Kind::Slide => {
                let half = draw_half(&mut rng);
                let (radius, angle) = if kind == Kind::Lane {
                    (
                        rng.log_range(12.0, 150.0),
                        rng.range(25.0, 160.0).to_radians() * rng.sign(),
                    )
                } else {
                    (
                        rng.log_range(60.0, 250.0),
                        rng.range(0.0, 40.0).to_radians() * rng.sign(),
                    )
                };
                let run = if kind == Kind::Slide { 40.0 } else { 70.0 };
                let pts = bend(run, radius, angle, 60.0);
                let ids = d.road(&pts, half);
                d.route = ids;
                d.drawn.extend([
                    ("half", half),
                    ("radius", radius),
                    ("angle", angle.to_degrees()),
                ]);
                if kind == Kind::Lane {
                    if rng.chance(0.5) {
                        hills = rng.range(0.02, 0.07);
                    }
                    if half >= 7.0 && rng.chance(0.5) {
                        let total = length(&pts);
                        let mut r2 = rng.clone();
                        d.park_along(&mut r2, &pts, half, 10.0, 60.0, &[]);
                        d.park_along(&mut r2, &pts, half, total - 55.0, total - 20.0, &[]);
                        rng = r2;
                    }
                } else {
                    // (already going 40 to 60 km/h, the nose 15 to 35 degrees off the way)
                    start_speed = rng.range(40.0, 60.0) / 3.6;
                    start_yaw = rng.range(15.0, 35.0) * rng.sign();
                    d.drawn.extend([("speed", start_speed), ("yaw", start_yaw)]);
                }
            }
            Kind::Turn => {
                let main = draw_half(&mut rng);
                let side = rng.half_metre(4.5, main.max(5.0));
                let dev = rng.range(50.0, 130.0).to_radians() * rng.sign();
                let fillet = rng.range(3.0, 9.0);
                let mut arms = vec![(-Vec3::Z, 70.0, main), (way_of(dev), 60.0, side)];
                // (now and then the road goes on, a little off straight; now and then a fourth
                // arm the other side: never within 40 degrees of another)
                let mut extra = Vec::new();
                if rng.chance(0.6) {
                    extra.push((way_of(rng.range(-15.0, 15.0).to_radians()), 40.0, main));
                }
                if rng.chance(0.5) {
                    extra.push((
                        way_of(-dev.signum() * rng.range(50.0, 130.0).to_radians()),
                        40.0,
                        side,
                    ));
                }
                for a in extra {
                    if arms.iter().all(|b| b.0.dot(a.0) < 40f32.to_radians().cos()) {
                        arms.push(a);
                    }
                }
                let ends = junction(&mut d, &arms, fillet);
                d.route = vec![ends[0], 0, ends[1]];
                if rng.chance(0.3) {
                    hills = rng.range(0.015, 0.04);
                }
                if side >= 7.0 && rng.chance(0.4) {
                    let pts = [Vec3::ZERO, way_of(dev) * 60.0];
                    let mut r2 = rng.clone();
                    d.park_along(&mut r2, &pts, side, 16.0, 50.0, &[]);
                    rng = r2;
                }
                d.drawn.extend([
                    ("half", main),
                    ("side half", side),
                    ("turn", dev.to_degrees()),
                    ("fillet", fillet),
                    ("arms", arms.len() as f32),
                ]);
            }
            Kind::Round | Kind::Stop => {
                let half = draw_half(&mut rng);
                let (radius, angle) = (
                    rng.log_range(60.0, 250.0),
                    if rng.chance(0.5) {
                        rng.range(10.0, 45.0).to_radians() * rng.sign()
                    } else {
                        0.0
                    },
                );
                let pts = bend(90.0, radius, angle, 70.0);
                let ids = d.road(&pts, half);
                d.route = ids;
                let at = rng.range(65.0, 95.0);
                let (p, u) = along(&pts, at);
                let keep = (half / 2.0).min(3.0);
                if kind == Kind::Round {
                    let car = rng.chance(0.5);
                    // (in the lane, a little off its middle either way)
                    let off = keep + rng.range(-0.6, 0.6);
                    d.blocks.push(Placed {
                        at: p + right_of(u) * off,
                        heading: heading_of(u).to_degrees() + rng.range(-10.0, 10.0),
                        what: if car {
                            Block::Car
                        } else {
                            Block::Solid(Vec3::new(1.0, 0.8, 2.3))
                        },
                    });
                    d.drawn.push(("car", if car { 1.0 } else { 0.0 }));
                } else {
                    // (a barrier across the whole road, kerb to kerb)
                    d.blocks.push(Placed {
                        at: p,
                        heading: heading_of(u).to_degrees(),
                        what: Block::Solid(Vec3::new(half, 0.6, 0.3)),
                    });
                }
                d.drawn.extend([
                    ("half", half),
                    ("radius", radius),
                    ("angle", angle.to_degrees()),
                    ("at", at),
                ]);
                if rng.chance(0.3) {
                    hills = rng.range(0.015, 0.05);
                }
            }
            Kind::Kerb => {
                let half = draw_half(&mut rng);
                let pts = bend(110.0, 100.0, 0.0, 60.0);
                d.road(&pts, half);
                d.route = vec![0, 1, 2];
                let gap = rng.range(7.5, 14.0);
                let at = rng.range(70.0, 100.0);
                let (p, u) = along(&pts, at);
                d.kerb_stop = Some(KerbStop {
                    mid: p,
                    way: u,
                    half,
                    gap,
                });
                let mut r2 = rng.clone();
                let keep_clear = [(p + right_of(u) * (half - 1.15), gap / 2.0 + 2.3 + 4.9)];
                d.park_along(&mut r2, &pts, half, at - 45.0, at + 40.0, &keep_clear);
                rng = r2;
                // (a car either end of the gap: the row keeps a car's length and more clear of them)
                for s in [-1.0f32, 1.0] {
                    let q = p + u * (s * (gap / 2.0 + 2.3)) + right_of(u) * (half - 1.15);
                    d.parked.push(Placed {
                        at: q,
                        heading: heading_of(u).to_degrees(),
                        what: Block::Car,
                    });
                }
                d.drawn.extend([("half", half), ("gap", gap), ("at", at)]);
                if rng.chance(0.3) {
                    hills = rng.range(0.015, 0.04);
                }
            }
            Kind::UTurn => {
                // (a dead end: in along it, round, and back out past where it started; the
                // driver starts 40 m in, both ends closed by a kerb across, so there is no turning
                // round off the road's open end behind it)
                let half = rng.half_metre(4.5, 9.0);
                let pts = bend(110.0, 100.0, 0.0, 30.0);
                d.road(&pts, half);
                for end in [pts[0], pts[2]] {
                    d.kerbs.push(vec![
                        end + Vec3::new(half, 0.0, 0.0),
                        end + Vec3::new(-half, 0.0, 0.0),
                    ]);
                }
                d.route = vec![0, 1, 2, 1, 0];
                d.drawn.push(("half", half));
                finish_back = 30.0;
            }
        }
        let keep = d
            .route
            .windows(2)
            .filter_map(|w| {
                d.edges
                    .iter()
                    .position(|e| *e == [w[0], w[1]] || *e == [w[1], w[0]])
                    .map(|e| d.half[e])
            })
            .fold(f32::INFINITY, f32::min);
        let keep = (keep / 2.0).min(3.0);
        let ground = lay_ground(&mut rng, &d, hills);
        if hills > 0.0 {
            d.drawn.push(("grade", hills));
        }
        // everything onto the ground
        let on = |p: Vec3| p.with_y(ground.at(p.x, p.z));
        let nodes: Vec<Vec3> = d.nodes.iter().map(|&p| on(p)).collect();
        let kerbs: Vec<Vec<Vec3>> = d
            .kerbs
            .iter()
            .map(|k| densify(k, 2.0).into_iter().map(on).collect())
            .collect();
        let place = |c: &Placed| Placed { at: on(c.at), ..*c };
        let parked = d.parked.iter().map(place).collect();
        let blocks = d.blocks.iter().map(place).collect();
        let lane = lane_line(&nodes, &d.route, keep);
        let (start, u0) = along(&lane, if kind == Kind::UTurn { 40.0 } else { 0.5 });
        let total = length(&lane);
        let (finish, finish_way) = along(&lane, total - finish_back);
        let kerb_stop = d.kerb_stop.map(|k| KerbStop {
            mid: on(k.mid),
            ..k
        });
        let (start, finish) = (on(start), on(finish));
        Piece {
            kind,
            seed,
            drawn: d.drawn,
            nodes,
            edges: d.edges,
            half: d.half,
            route: d.route,
            keep,
            kerbs,
            ground,
            parked,
            blocks,
            start,
            heading: heading_of(u0).to_degrees(),
            start_speed,
            start_yaw,
            finish,
            finish_way,
            kerb_stop,
        }
    }

    /// Its name for files and reports: the kind and the seed.
    pub fn name(&self) -> String {
        format!("{}-{}", self.kind.name(), self.seed)
    }

    /// The lane along its route, `keep` m right of the middle (on the ground).
    pub fn lane(&self, keep: f32) -> Vec<Vec3> {
        lane_line(&self.nodes, &self.route, keep)
            .into_iter()
            .map(|p| p.with_y(self.ground.at(p.x, p.z)))
            .collect()
    }

    /// Its bounds along the ground: the least and most x and z of its roads and kerbs.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        let mut lo = Vec2::splat(f32::INFINITY);
        let mut hi = Vec2::splat(f32::NEG_INFINITY);
        for p in self.nodes.iter().chain(self.kerbs.iter().flatten()) {
            lo = lo.min(Vec2::new(p.x, p.z));
            hi = hi.max(Vec2::new(p.x, p.z));
        }
        (lo, hi)
    }

    /// The edge between two nodes, either way.
    pub fn edge(&self, a: usize, b: usize) -> Option<usize> {
        self.edges.iter().position(|e| *e == [a, b] || *e == [b, a])
    }

    /// The piece as JSON, moved by `shift` (for the contact sheets: `train/runs/learndrive`).
    pub fn to_json(&self, shift: Vec3) -> Value {
        let p = |v: Vec3| {
            let v = v + shift;
            json!([round(v.x), round(v.y), round(v.z)])
        };
        let placed = |c: &Placed| {
            let (kind, half) = match c.what {
                Block::Car => ("car", Vec3::new(0.95, 0.75, 2.3)),
                Block::Solid(h) => ("solid", h),
            };
            json!({"at": p(c.at), "heading": round(c.heading), "kind": kind,
                   "half": [round(half.x), round(half.y), round(half.z)]})
        };
        json!({
            "name": self.name(),
            "kind": self.kind.name(),
            "seed": self.seed,
            "drawn": self.drawn.iter().map(|(k, v)| json!([k, round(*v)])).collect::<Vec<_>>(),
            "nodes": self.nodes.iter().map(|&v| p(v)).collect::<Vec<_>>(),
            "edges": self.edges,
            "half": self.half.iter().map(|&h| round(h)).collect::<Vec<_>>(),
            "route": self.route,
            "keep": self.keep,
            "kerbs": self.kerbs.iter().map(|k| k.iter().map(|&v| p(v)).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "parked": self.parked.iter().map(placed).collect::<Vec<_>>(),
            "blocks": self.blocks.iter().map(placed).collect::<Vec<_>>(),
            "start": p(self.start),
            "heading": round(self.heading),
            "finish": p(self.finish),
            "finish_way": [round(self.finish_way.x), round(self.finish_way.z)],
            "kerb_stop": self.kerb_stop.map(|k| json!({"mid": p(k.mid), "way": [round(k.way.x), round(k.way.z)], "half": k.half, "gap": round(k.gap)})),
            "ground": {"origin": [round(self.ground.origin.x + shift.x), round(self.ground.origin.y + shift.z)],
                       "n": self.ground.n, "cell": CELL, "range": [round(self.ground.range().0), round(self.ground.range().1)]},
        })
    }
}

fn round(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}

/// The polyline with points added so no stretch is longer than `most` m.
pub fn densify(line: &[Vec3], most: f32) -> Vec<Vec3> {
    let mut out = Vec::new();
    for w in line.windows(2) {
        let n = ((w[1] - w[0]).with_y(0.0).length() / most).ceil().max(1.0) as usize;
        for k in 0..n {
            out.push(w[0] + (w[1] - w[0]) * (k as f32 / n as f32));
        }
    }
    if let Some(&l) = line.last() {
        out.push(l);
    }
    out
}

/// The ground under a draft: level, or (`grade` > 0) two to four broad swells and hollows near
/// its route, scaled so its steepest is `grade`.
fn lay_ground(rng: &mut Rng, d: &Draft, grade: f32) -> Ground {
    let mut lo = Vec2::splat(f32::INFINITY);
    let mut hi = Vec2::splat(f32::NEG_INFINITY);
    for p in d.nodes.iter().chain(d.kerbs.iter().flatten()) {
        lo = lo.min(Vec2::new(p.x, p.z));
        hi = hi.max(Vec2::new(p.x, p.z));
    }
    let size = (hi - lo).max_element() + 2.0 * MARGIN;
    let n = ((size / CELL).ceil() as usize + 1).max(3);
    let mid = (lo + hi) / 2.0;
    let origin = (mid - Vec2::splat((n - 1) as f32 * CELL / 2.0)).floor();
    let mut heights = vec![0.0; n * n];
    if grade > 0.0 {
        let route: Vec<Vec3> = d.route.iter().map(|&k| d.nodes[k]).collect();
        let route = densify(&route, 5.0);
        let count = 2 + (rng.unit() * 3.0) as usize;
        let mut bumps = Vec::new();
        for _ in 0..count {
            let c = route[(rng.unit() * route.len() as f32) as usize % route.len()];
            let c = Vec2::new(c.x, c.z) + Vec2::new(rng.range(-15.0, 15.0), rng.range(-15.0, 15.0));
            bumps.push((c, rng.range(18.0, 40.0), rng.sign() * rng.range(0.5, 1.0)));
        }
        for k in 0..n {
            for i in 0..n {
                let q = origin + Vec2::new(i as f32, k as f32) * CELL;
                heights[k * n + i] = bumps
                    .iter()
                    .map(|(c, s, a)| a * (-(q - *c).length_squared() / (2.0 * s * s)).exp())
                    .sum();
            }
        }
        let g = Ground {
            origin,
            n,
            heights: heights.clone(),
        };
        let steep = g.steepest().max(1e-6);
        for h in &mut heights {
            *h *= grade / steep;
        }
    }
    Ground { origin, n, heights }
}

/// The pieces of a set, as the measure and a training run draw them: `per` of each kind in
/// `kinds`, seeds from `first` on.
pub fn set(kinds: &[Kind], per: usize, first: u64) -> Vec<Piece> {
    let mut out = Vec::new();
    for &k in kinds {
        for i in 0..per as u64 {
            out.push(Piece::random(k, first + i));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same seed draws the same piece, to the bit; another seed another.
    #[test]
    fn a_piece_is_its_seed() {
        for k in Kind::ALL {
            let a = Piece::random(k, 7);
            let b = Piece::random(k, 7);
            let c = Piece::random(k, 8);
            assert_eq!(a.to_json(Vec3::ZERO), b.to_json(Vec3::ZERO), "{k:?}");
            assert_ne!(a.to_json(Vec3::ZERO), c.to_json(Vec3::ZERO), "{k:?}");
        }
    }

    /// The draws stay in their ranges over many seeds: bends from 12 to 150 m round, junctions
    /// meeting at angles other than square, hills no steeper than drawn, every lane on its road.
    #[test]
    fn pieces_draw_what_they_say() {
        let mut turns = Vec::new();
        let mut radii = Vec::new();
        for seed in 0..200 {
            for k in Kind::ALL {
                let p = Piece::random(k, seed);
                assert!(p.route.len() >= 2, "{}", p.name());
                for w in p.route.windows(2) {
                    assert!(p.edge(w[0], w[1]).is_some(), "{}: no edge {w:?}", p.name());
                }
                let grade = p.drawn.iter().find(|d| d.0 == "grade").map_or(0.0, |d| d.1);
                assert!(
                    p.ground.steepest() <= grade + 1e-3,
                    "{}: {} steeper than {grade}",
                    p.name(),
                    p.ground.steepest()
                );
                // (the lane within its road: its middle the lane's keep off the road's middle)
                let lane = p.lane(p.keep);
                let mids: Vec<Vec3> = p.route.iter().map(|&n| p.nodes[n]).collect();
                for q in densify(&lane, 1.0) {
                    let (dist, _, _) = nearest_on(&mids, q);
                    assert!(dist <= p.keep * 2.6 + 0.01, "{}: lane {dist} off", p.name());
                }
                if k == Kind::Turn {
                    turns.push(p.drawn.iter().find(|d| d.0 == "turn").unwrap().1);
                }
                if k == Kind::Lane {
                    radii.push(p.drawn.iter().find(|d| d.0 == "radius").unwrap().1);
                }
            }
        }
        let off_square = turns
            .iter()
            .filter(|t| (t.abs() - 90.0).abs() > 10.0)
            .count();
        assert!(
            off_square > turns.len() / 2,
            "{off_square} of {}",
            turns.len()
        );
        assert!(turns.iter().any(|&t| t > 0.0) && turns.iter().any(|&t| t < 0.0));
        assert!(radii.iter().all(|&r| (12.0..=150.0).contains(&r)));
        assert!(radii.iter().any(|&r| r < 25.0) && radii.iter().any(|&r| r > 100.0));
    }

    /// No two cars are set down overlapping (nose to tail at least 4.6 m apart).
    #[test]
    fn parked_cars_never_overlap() {
        for seed in 0..200 {
            for k in Kind::ALL {
                let p = Piece::random(k, seed);
                let cars: Vec<&Placed> = p.parked.iter().chain(&p.blocks).collect();
                for (i, a) in cars.iter().enumerate() {
                    for b in &cars[i + 1..] {
                        let d = a.at.with_y(0.0).distance(b.at.with_y(0.0));
                        assert!(d > 4.6, "{}: two cars {d:.2} m apart", p.name());
                    }
                }
            }
        }
    }

    /// A junction's kerbs never cross the route's lane: a driver keeping to it meets no kerb.
    #[test]
    fn no_kerb_crosses_the_lane() {
        for seed in 0..100 {
            for k in [Kind::Turn, Kind::Lane, Kind::Round, Kind::Kerb] {
                let p = Piece::random(k, seed);
                let lane = densify(&p.lane(p.keep), 1.0);
                for kerb in &p.kerbs {
                    for q in &lane {
                        let (d, _, _) = nearest_on(kerb, *q);
                        assert!(d > 0.5, "{}: lane {d:.2} m from a kerb at {q}", p.name());
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod sheet {
    use super::*;

    /// The pieces of a set written for a still contact sheet (`train/runs/learndrive/sheet.py`):
    /// `ROADGEN_OUT=path ROADGEN_PER=n cargo test -p lab --release roadgen_pieces -- --ignored`.
    #[test]
    #[ignore = "pictures: ROADGEN_OUT=path cargo test -p lab --release roadgen_pieces -- --ignored"]
    fn roadgen_pieces() {
        let out = std::env::var("ROADGEN_OUT").unwrap_or("roadgen-pieces.json".into());
        let per = std::env::var("ROADGEN_PER")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(4);
        let pieces: Vec<Value> = set(&Kind::ALL, per, 1)
            .iter()
            .map(|p| p.to_json(Vec3::ZERO))
            .collect();
        std::fs::write(&out, json!({"pieces": pieces, "runs": []}).to_string()).unwrap();
        println!("roadgen: {} pieces to {out}", pieces.len());
    }
}
