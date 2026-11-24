//! Planned manoeuvres for the road driver (D-201, phase 3): the two no driver could do on the road
//! pieces, planned and then driven, never scripted (the vehicle moves on its own wheels, given the
//! wheel, the pedal and the gear as a player gives them).
//!
//! - **Turning round in the road** (`Goal::Round`): a three-point turn, or as many points as the
//!   road's width needs, Reeds–Shepp-style: forward on full left lock until a corner of the
//!   vehicle comes within `MARGIN` of the far kerb, back on full right lock until a corner comes
//!   within it of the near one, again until it faces back along the road, then on along its lane
//!   (`then`). A road wide enough takes it in one sweep.
//! - **A kerb stop between parked cars** (`Goal::Park`): the gap at the spot found from the cars
//!   standing at that kerb; the vehicle drawn up in its lane (clear of the parked row) beside the
//!   car ahead of the gap, then its moves into the middle of the gap searched for (`park_search`:
//!   hybrid A* over moves of 1 m forward or back at five curvatures, its footprint kept clear of
//!   the parked cars and both kerbs), and followed: pure pursuit of the rear axle along the planned
//!   poses, backing where the plan backs, stopping where it changes way. Not where it was to stand
//!   at the end, it searches again from where it stands, up to four times.
//!
//! The plan is a list of segments (`Seg`: forward or back, a curvature, a length) on a bicycle
//! model of the vehicle: its wheelbase, its lock (taken at `LOCK_USED` of the file's, as the wheel
//! gives a little less moving), its box. A turn round's segments are driven by holding the wheel
//! at a crawl (`CRAWL`) until the length is gone by, measured along the vehicle's own way, or a
//! corner comes within half the margin of a kerb in the way it goes, or it is held up 1.5 s; then
//! it stops, and the rest is planned again from where it stands.

use super::*;
use crate::autodrive::{Command, Driver, Goal, Roads, right_of};
use glam::Vec2;

/// From a kerb's line, or a parked car, this far its corners keep (m) when planned.
pub(crate) const MARGIN: f32 = 0.45;
/// The share of the file's lock planned with.
const LOCK_USED: f32 = 0.88;
/// Speed it moves at while manoeuvring (m/s).
const CRAWL: f32 = 1.2;
/// Speed a turn round's moves go at (m/s): it slows to stop at each move's end as a kerb stop's do.
/// (At `CRAWL` a turn round in the town took 11 to 21 s.)
const ROUND_CRAWL: f32 = 2.2;
/// A turn round is done once it faces back within this (radians: 12 degrees).
const FACING: f32 = 0.21;
/// The most segments a turn round takes.
const MOST_SEGS: usize = 9;

/// A stretch of a plan: backing or not, its curvature (1/m, + to the left of the vehicle's own
/// way), its length (m).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Seg {
    pub(crate) back: bool,
    pub(crate) curv: f32,
    pub(crate) len: f32,
}

/// The vehicle as a plan sees it: its wheelbase, its tightest curvature, and its box's corners
/// from its rear axle (x to its left, z forward).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shape {
    pub(crate) base: f32,
    pub(crate) lock: f32,
    pub(crate) most_curv: f32,
    pub(crate) lo: Vec2,
    pub(crate) hi: Vec2,
}

/// A pose on the ground: the rear axle's middle and the heading (radians, + toward +X from +Z).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pose {
    pub(crate) p: Vec2,
    pub(crate) h: f32,
}

fn way(h: f32) -> Vec2 {
    Vec2::new(h.sin(), h.cos())
}

/// Left of a way on the ground (+X is left facing +Z).
fn left(u: Vec2) -> Vec2 {
    Vec2::new(u.y, -u.x)
}

fn wrap(a: f32) -> f32 {
    let mut a = a % std::f32::consts::TAU;
    if a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    if a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

impl Shape {
    /// Vehicle `slot`'s.
    pub(crate) fn of(g: &Game, slot: usize) -> Shape {
        let v = &g.vehs[slot];
        let w = &v.file.wheels;
        let base = w.wheelbase.max(0.5);
        let rear = -base / 2.0 + w.offset;
        let lock = w.steer.to_radians().max(0.05);
        let (lo, hi) = v.bounds;
        Shape {
            base,
            lock,
            most_curv: (lock * LOCK_USED).tan() / base,
            lo: Vec2::new(lo.x, lo.z - rear),
            hi: Vec2::new(hi.x, hi.z - rear),
        }
    }

    /// Its corners at pose `q`: front left, front right, back right, back left.
    pub(crate) fn corners(&self, q: Pose) -> [Vec2; 4] {
        let f = way(q.h);
        let l = left(f);
        let at = |x: f32, z: f32| q.p + l * x + f * z;
        [
            at(self.hi.x, self.hi.y),
            at(self.lo.x, self.hi.y),
            at(self.lo.x, self.lo.y),
            at(self.hi.x, self.lo.y),
        ]
    }
}

/// `q` moved `ds` m along its way (negative backing) on curvature `k`.
pub(crate) fn advance(q: Pose, k: f32, ds: f32) -> Pose {
    if k.abs() < 1e-5 {
        return Pose {
            p: q.p + way(q.h) * ds,
            h: q.h,
        };
    }
    let h2 = q.h + k * ds;
    // (the chord of the arc: from the centre of turning, left of the way by 1/k)
    let c = q.p + left(way(q.h)) * (1.0 / k);
    let r = q.p - c;
    let a = k * ds;
    // (turning left is +heading; a point on the circle turns the other way in this frame)
    let (s, co) = (-a).sin_cos();
    let r2 = Vec2::new(r.x * co - r.y * s, r.x * s + r.y * co);
    Pose { p: c + r2, h: h2 }
}

/// A straight road as a plan sees it: a point on its middle, its way, its half width, a kerb either
/// side (the right one only, `left_open`, where the left is not a kerb).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Road {
    pub(crate) mid: Vec2,
    pub(crate) u: Vec2,
    pub(crate) half: f32,
}

impl Road {
    /// How far left of the middle `q` is (m).
    fn across(&self, q: Vec2) -> f32 {
        (q - self.mid).dot(left(self.u))
    }

    fn along(&self, q: Vec2) -> f32 {
        (q - self.mid).dot(self.u)
    }

    /// The least room any corner of `shape` at `q` has to a kerb (m).
    fn room(&self, shape: &Shape, q: Pose) -> f32 {
        shape
            .corners(q)
            .iter()
            .map(|c| self.half - self.across(*c).abs())
            .fold(f32::INFINITY, f32::min)
    }
}

/// A rectangle in the way (a parked car's footprint, grown): its corners.
pub(crate) type Block = [Vec2; 4];

fn seg_cross(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let o = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
    let (d1, d2, d3, d4) = (o(c, d, a), o(c, d, b), o(a, b, c), o(a, b, d));
    (d1 > 0.0) != (d2 > 0.0) && (d3 > 0.0) != (d4 > 0.0)
}

fn inside(p: Vec2, r: &Block) -> bool {
    let mut sign = 0.0f32;
    for k in 0..4 {
        let (a, b) = (r[k], r[(k + 1) % 4]);
        let s = (b - a).perp_dot(p - a);
        if s.abs() < 1e-6 {
            continue;
        }
        if sign == 0.0 {
            sign = s.signum();
        } else if s.signum() != sign {
            return false;
        }
    }
    true
}

/// Whether two rectangles meet.
fn meets(a: &Block, b: &Block) -> bool {
    for i in 0..4 {
        for j in 0..4 {
            if seg_cross(a[i], a[(i + 1) % 4], b[j], b[(j + 1) % 4]) {
                return true;
            }
        }
    }
    inside(a[0], b) || inside(b[0], a)
}

/// `r` grown `by` m all round (about its middle).
fn grown(r: &Block, by: f32) -> Block {
    let c = (r[0] + r[1] + r[2] + r[3]) / 4.0;
    r.map(|p| p + (p - c).normalize_or_zero() * by * std::f32::consts::SQRT_2)
}

/// A turn round from `q` on `road` to face `back` (radians): its segments, alternately forward on
/// full left lock and back on full right lock, each as long as the road's width lets the vehicle go
/// (to within `MARGIN` of a kerb, or of a car in `blocks`: the parked, and the moving where they
/// will be) or until it faces back. Empty if it cannot move at all.
pub(crate) fn turn_round(
    shape: &Shape,
    road: &Road,
    q: Pose,
    back: f32,
    blocks: &[Block],
) -> Vec<Seg> {
    let mut out = Vec::new();
    let mut q = q;
    let step = 0.05;
    let k = shape.most_curv;
    // (a car: never nearer than the margin, unless it starts nearer, when it may close to a
    // hair, as at a kerb)
    let near: Vec<Block> = blocks.iter().map(|b| grown(b, MARGIN)).collect();
    let touch: Vec<Block> = blocks.iter().map(|b| grown(b, 0.08)).collect();
    let hits = |q: Pose, set: &[Block]| {
        let me = shape.corners(q);
        set.iter().any(|b| meets(&me, b))
    };
    for n in 0..MOST_SEGS {
        if wrap(back - q.h).abs() < FACING {
            break;
        }
        let back_up = n % 2 == 1;
        let (curv, dir) = if back_up { (-k, -1.0) } else { (k, 1.0) };
        let mut len = 0.0;
        // (no nearer a kerb than the margin; one standing nearer, at a kerb, may come to 60% of
        // the room it has, so it can swing out from there)
        let floor = MARGIN.min(road.room(shape, q) * 0.6).max(0.08);
        loop {
            let next = advance(q, curv, dir * step);
            let (now_room, next_room) = (road.room(shape, q), road.room(shape, next));
            if (next_room < floor && next_room <= now_room) || len > 40.0 {
                break;
            }
            if hits(next, &touch) || (hits(next, &near) && !hits(q, &near)) {
                break;
            }
            q = next;
            len += step;
            if wrap(back - q.h).abs() < FACING {
                break;
            }
        }
        if len < 0.1 {
            if out.is_empty() && !back_up {
                // (no room forward at all: back first)
                continue;
            }
            break;
        }
        out.push(Seg {
            back: back_up,
            curv,
            len,
        });
    }
    out
}

/// Whether segments `segs` from `q` end facing `back` within `within` (radians).
pub(crate) fn faces_back(q: Pose, segs: &[Seg], back: f32, within: f32) -> bool {
    let mut q = q;
    for s in segs {
        q = advance(q, s.curv, if s.back { -s.len } else { s.len });
    }
    wrap(back - q.h).abs() < within
}

/// The most points a town's turn round may take (a three-point turn is three): more, and it goes
/// round the block instead.
pub(crate) const MOST_POINTS: usize = 5;
/// A turn round planned is good enough within this of facing back (radians: 20 degrees); the
/// road driver straightens it.
const GOOD_ENOUGH: f32 = 0.35;

/// A kerb stop searched for (hybrid A*, Reeds–Shepp-style moves): from `start` to `goal` in
/// moves of 1 m forward or back at five curvatures (full lock either way, half lock, straight),
/// never a corner within `CLEAR` of a car in `blocks` or of either kerb of `road`. Ends within
/// 0.3 m along, 0.15 m across and 4 degrees of the goal. Its segments, moves of one kind merged.
pub(crate) fn park_search(
    shape: &Shape,
    road: &Road,
    start: Pose,
    goal: Pose,
    blocks: &[Block],
) -> Option<Vec<Seg>> {
    use std::collections::{BinaryHeap, HashMap};
    const STEP: f32 = 1.0;
    const CLEAR: f32 = 0.2;
    let k = shape.most_curv;
    let curvs = [-k, -k * 0.5, 0.0, k * 0.5, k];
    let free = |q: Pose| -> bool {
        let c = shape.corners(q);
        if c.iter().any(|p| road.across(*p).abs() > road.half - CLEAR) {
            return false;
        }
        let mine = grown(&c, CLEAR);
        !blocks.iter().any(|b| meets(&mine, b))
    };
    let key = |q: Pose| -> (i32, i32, i32) {
        (
            (q.p.x / 0.25).floor() as i32,
            (q.p.y / 0.25).floor() as i32,
            (wrap(q.h) / 5f32.to_radians()).floor() as i32,
        )
    };
    let h = |q: Pose| -> f32 { q.p.distance(goal.p) + 3.0 * wrap(goal.h - q.h).abs() };
    let at_goal = |q: Pose| -> bool {
        let d = q.p - goal.p;
        let f = way(goal.h);
        d.dot(f).abs() < 0.3
            && d.dot(left(f)).abs() < 0.15
            && wrap(goal.h - q.h).abs() < 4f32.to_radians()
    };
    #[derive(Clone, Copy)]
    struct Node {
        q: Pose,
        g: f32,
        parent: usize,
        mv: (bool, f32),
    }
    #[derive(PartialEq)]
    struct Open(f32, usize);
    impl Eq for Open {}
    impl PartialOrd for Open {
        fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
            Some(self.cmp(o))
        }
    }
    impl Ord for Open {
        fn cmp(&self, o: &Self) -> std::cmp::Ordering {
            o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
        }
    }
    let mut nodes = vec![Node {
        q: start,
        g: 0.0,
        parent: usize::MAX,
        mv: (false, 0.0),
    }];
    let mut open = BinaryHeap::new();
    open.push(Open(h(start), 0));
    let mut closed: HashMap<(i32, i32, i32), f32> = HashMap::new();
    let mut found = None;
    let mut expanded = 0;
    while let Some(Open(_, i)) = open.pop() {
        let n = nodes[i];
        if at_goal(n.q) {
            found = Some(i);
            break;
        }
        expanded += 1;
        if expanded > 40_000 {
            break;
        }
        let kk = key(n.q);
        if closed.get(&kk).is_some_and(|&g| g <= n.g) {
            continue;
        }
        closed.insert(kk, n.g);
        for back in [false, true] {
            for &c in &curvs {
                let mut q = n.q;
                let mut ok = true;
                let sub = 5;
                for _ in 0..sub {
                    q = advance(q, c, if back { -STEP } else { STEP } / sub as f32);
                    if !free(q) {
                        ok = false;
                        break;
                    }
                }
                if !ok {
                    continue;
                }
                let mut cost = STEP * if back { 1.2 } else { 1.0 };
                if i != 0 && n.mv.0 != back {
                    cost += 3.0;
                }
                cost += 0.3 * (c - n.mv.1).abs() / k.max(1e-3);
                let g = n.g + cost;
                if closed.get(&key(q)).is_some_and(|&cg| cg <= g) {
                    continue;
                }
                nodes.push(Node {
                    q,
                    g,
                    parent: i,
                    mv: (back, c),
                });
                open.push(Open(g + h(q), nodes.len() - 1));
            }
        }
    }
    let mut i = found?;
    let mut moves = Vec::new();
    while nodes[i].parent != usize::MAX {
        moves.push(nodes[i].mv);
        i = nodes[i].parent;
    }
    moves.reverse();
    let mut segs: Vec<Seg> = Vec::new();
    for (back, c) in moves {
        match segs.last_mut() {
            Some(s) if s.back == back && (s.curv - c).abs() < 1e-4 => s.len += STEP,
            _ => segs.push(Seg {
                back,
                curv: c,
                len: STEP,
            }),
        }
    }
    Some(segs)
}

/// A manoeuvre under way: its segments, which one, how far along it, and the line in to its start.
#[derive(Clone, Debug, Default)]
pub(crate) struct Run {
    pub(crate) segs: Vec<Seg>,
    pub(crate) k: usize,
    gone: f32,
    last: Option<Vec2>,
    stopping: bool,
    /// A kerb stop: drawn up at its start yet, and its goal pose.
    at_start: bool,
    started: bool,
    goal: Option<Pose>,
    planned: bool,
    search: bool,
    tries: u32,
    stall: f32,
    stall_from: f32,
    /// A turn round's wait for a car in its way (s).
    wait: f32,
    /// A kerb stop's plan as stretches of poses, which one, how far along it.
    stretch: Vec<(bool, Vec<Pose>)>,
    si: usize,
    idx: usize,
    /// The planned path's points (for pictures and for the learned driver's line).
    pub(crate) path: Vec<(Vec2, bool)>,
}

/// The stretches of a plan from `q`: each a run of moves the same way (backing or not) as poses
/// of the rear axle every 0.25 m, the first pose where the stretch begins.
pub(crate) fn stretches(q: Pose, segs: &[Seg]) -> Vec<(bool, Vec<Pose>)> {
    let mut out: Vec<(bool, Vec<Pose>)> = Vec::new();
    let mut at = q;
    for s in segs {
        if out.last().is_none_or(|l| l.0 != s.back) {
            out.push((s.back, vec![at]));
        }
        let n = (s.len / 0.25).ceil().max(1.0) as usize;
        for _ in 0..n {
            at = advance(
                at,
                s.curv,
                (s.len / n as f32) * if s.back { -1.0 } else { 1.0 },
            );
            out.last_mut().unwrap().1.push(at);
        }
    }
    out
}

/// The poses along `segs` from `q`, every 0.5 m, each marked backing or not.
pub(crate) fn trace(q: Pose, segs: &[Seg]) -> Vec<(Vec2, bool)> {
    let mut out = vec![(q.p, segs.first().is_some_and(|s| s.back))];
    let mut at = q;
    for s in segs {
        let n = (s.len / 0.5).ceil().max(1.0) as usize;
        for _ in 0..n {
            at = advance(
                at,
                s.curv,
                (s.len / n as f32) * if s.back { -1.0 } else { 1.0 },
            );
            out.push((at.p, s.back));
        }
    }
    out
}

impl Game {
    /// The rear axle's pose of vehicle `slot`.
    fn axle_pose(&self, slot: usize) -> Option<Pose> {
        let (pos, rot) = pose(&self.world, self.vehs[slot].built.chassis)?;
        let f = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
        let w = &self.vehs[slot].file.wheels;
        let rear = -w.wheelbase.max(0.5) / 2.0 + w.offset;
        let p = pos + f * rear;
        Some(Pose {
            p: Vec2::new(p.x, p.z),
            h: f.x.atan2(f.z),
        })
    }

    /// The straight road under vehicle `slot` (the edge it stands on), from `roads`.
    fn road_under(&self, roads: &Roads, at: Vec3) -> Option<Road> {
        let (e, _, _) = roads.on_road(at)?;
        let [a, b] = roads.edges[e];
        let (pa, pb) = (roads.nodes[a], roads.nodes[b]);
        let u = (pb - pa).with_y(0.0).normalize_or_zero();
        Some(Road {
            mid: Vec2::new(pa.x, pa.z),
            u: Vec2::new(u.x, u.z),
            half: roads.half[e],
        })
    }

    /// The footprints of the vehicles near `at` (within `reach` m), but `slot`'s.
    fn cars_near(&self, slot: usize, at: Vec2, reach: f32) -> Vec<Block> {
        let mut out = Vec::new();
        for (k, v) in self.vehs.iter().enumerate() {
            if k == slot {
                continue;
            }
            let Some((pos, rot)) = pose(&self.world, v.built.chassis) else {
                continue;
            };
            if Vec2::new(pos.x, pos.z).distance(at) > reach {
                continue;
            }
            let (lo, hi) = v.bounds;
            let f = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
            let l = -right_of(f);
            let c = |x: f32, z: f32| {
                let p = pos + l * x + f * z;
                Vec2::new(p.x, p.z)
            };
            out.push([c(hi.x, hi.z), c(lo.x, hi.z), c(lo.x, lo.z), c(hi.x, lo.z)]);
        }
        out
    }

    /// `cars_near`, a moving one also where it will be over the next `secs` s (its footprint at
    /// each second on its way).
    fn cars_swept(&self, slot: usize, at: Vec2, reach: f32, secs: f32) -> Vec<Block> {
        let mut out = Vec::new();
        for (k, v) in self.vehs.iter().enumerate() {
            if k == slot {
                continue;
            }
            let Some((pos, _)) = pose(&self.world, v.built.chassis) else {
                continue;
            };
            if Vec2::new(pos.x, pos.z).distance(at) > reach + 20.0 {
                continue;
            }
            let vel = self
                .world
                .body(v.built.chassis)
                .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
            let vel = Vec2::new(vel.x, vel.z);
            let Some(now) = self
                .cars_near(slot, Vec2::new(pos.x, pos.z), 0.01)
                .into_iter()
                .find(|b| {
                    let c = (b[0] + b[1] + b[2] + b[3]) / 4.0;
                    c.distance(Vec2::new(pos.x, pos.z)) < 6.0
                })
            else {
                continue;
            };
            let moving = vel.length() > 0.5;
            let n = if moving { secs.ceil() as usize } else { 0 };
            for t in 0..=n {
                let b = now.map(|p| p + vel * t as f32);
                let c = (b[0] + b[1] + b[2] + b[3]) / 4.0;
                if c.distance(at) <= reach {
                    out.push(b);
                }
            }
        }
        out
    }

    /// Whether vehicle `slot` can turn round where it stands (D-201's addition): a turn round of at
    /// most `MOST_POINTS` points, clear of the kerbs and the cars about it, facing back along the
    /// road it is on at the end.
    pub(crate) fn can_turn_round(&self, slot: usize, roads: &Roads) -> bool {
        let Some(q) = self.axle_pose(slot) else {
            return false;
        };
        let Some((pos, _)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return false;
        };
        let Some(road) = self.road_under(roads, pos) else {
            return false;
        };
        let back_h = Self::round_heading(&road, q);
        let shape = Shape::of(self, slot);
        let cars = self.cars_swept(slot, q.p, 25.0, 3.0);
        let segs = turn_round(&shape, &road, q, back_h, &cars);
        !segs.is_empty() && segs.len() <= MOST_POINTS && faces_back(q, &segs, back_h, GOOD_ENOUGH)
    }

    /// Back along `road` the way a vehicle at `q` came from (radians).
    fn round_heading(road: &Road, q: Pose) -> f32 {
        let u = road.u;
        let back_way = if way(q.h).dot(u) > 0.0 { -u } else { u };
        back_way.x.atan2(back_way.y)
    }

    /// One tick of a planned manoeuvre (`Goal::Round`, `Goal::Park`) by driver `d`.
    pub(crate) fn manoeuvre(&mut self, slot: usize, d: &mut Driver, roads: &Roads) -> Command {
        let shape = Shape::of(self, slot);
        let Some(q) = self.axle_pose(slot) else {
            return Command::default();
        };
        let Some((pos, rot)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return Command::default();
        };
        let fwd = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
        let speed = self
            .world
            .body(self.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).dot(fwd));
        let goal = d.goal.clone();
        let mut run = std::mem::take(&mut d.man);
        // the road it is on
        let Some(road) = self.road_under(roads, pos) else {
            // (off the roads it knows: a turn round is given up, on to its goal from here)
            if let Goal::Round { .. } = goal {
                d.end_round();
            } else {
                d.man = run;
            }
            return self.pedals(slot, d, 0.0, speed, false, 0.0);
        };
        // (planned when it starts, and again from where it stands after each segment)
        if !run.planned {
            run.planned = true;
            match &goal {
                Goal::Round { .. } => {
                    // (back along the road the way it came from)
                    let back_h = Self::round_heading(&road, q);
                    d.round_back = Some(back_h);
                    let cars = self.cars_swept(slot, q.p, 25.0, 3.0);
                    run.segs = turn_round(&shape, &road, q, back_h, &cars);
                    // (no room to turn round here, among the kerbs and the cars: on to its goal
                    // the road driver's way, round the block)
                    if run.segs.is_empty()
                        || run.segs.len() > MOST_POINTS
                        || !faces_back(q, &run.segs, back_h, GOOD_ENOUGH)
                    {
                        d.end_round();
                        return self.pedals(slot, d, 0.0, speed, false, 0.0);
                    }
                    run.path = trace(q, &run.segs);
                    run.started = true;
                }
                Goal::Park { at, way: w } => {
                    let wv = Vec2::new(w.x, w.z).normalize_or_zero();
                    let road = Road {
                        u: if wv.dot(road.u) >= 0.0 {
                            road.u
                        } else {
                            -road.u
                        },
                        ..road
                    };
                    let spot = Vec2::new(at.x, at.z);
                    // the gap: the cars at that kerb either side of the spot
                    let cars = self.cars_near(slot, spot, 20.0);
                    let mut ahead = f32::INFINITY;
                    let mut behind = f32::NEG_INFINITY;
                    for c in &cars {
                        let across: Vec<f32> = c.iter().map(|p| road.across(*p)).collect();
                        if across.iter().cloned().fold(f32::INFINITY, f32::min)
                            > road.across(spot) + 2.0
                        {
                            continue;
                        }
                        let along: Vec<f32> = c
                            .iter()
                            .map(|p| road.along(*p) - road.along(spot))
                            .collect();
                        let (lo, hi) = along
                            .iter()
                            .fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), v| {
                                (l.min(*v), h.max(*v))
                            });
                        if lo > 0.0 {
                            ahead = ahead.min(lo);
                        } else if hi < 0.0 {
                            behind = behind.max(hi);
                        }
                    }
                    // (the middle of the gap, or the spot if the gap is open that way)
                    let len = shape.hi.y - shape.lo.y;
                    let room_ahead = ahead.min(12.0);
                    let room_behind = behind.max(-12.0);
                    let mid_along = ((room_ahead + room_behind) / 2.0).clamp(-6.0, 6.0);
                    let mid = spot + road.u * mid_along;
                    // (its rear axle where its middle is the gap's middle)
                    let mid_z = (shape.hi.y + shape.lo.y) / 2.0;
                    let goal_h = road.u.x.atan2(road.u.y);
                    let goal_q = Pose {
                        p: mid - road.u * mid_z,
                        h: goal_h,
                    };
                    let lane_across = road
                        .across(Vec2::new(pos.x, pos.z))
                        .max(road.across(mid) + 1.0);
                    let lane_across = if (lane_across - road.across(mid)).abs() < 1.0 {
                        road.across(mid) + 2.5
                    } else {
                        lane_across
                    };
                    let _ = len;
                    // (clear of the parked row as it draws up: on a narrow road its lane runs
                    // over their sides)
                    let row = self.cars_near(slot, spot, 50.0);
                    let inner = row
                        .iter()
                        .map(|c| {
                            c.iter()
                                .map(|p| road.across(*p))
                                .fold(f32::NEG_INFINITY, f32::max)
                        })
                        .filter(|&a| a < road.across(spot) + 2.0)
                        .fold(f32::NEG_INFINITY, f32::max);
                    let half_w = shape.hi.x.max(-shape.lo.x);
                    let lane_across = if inner.is_finite() {
                        lane_across.max(inner + half_w + 1.0)
                    } else {
                        lane_across
                    };
                    // (drawn up in its lane beside the car ahead of the gap, its rear axle 1.5 m
                    // past that car's back, then the moves searched for from where it stands)
                    let start_along = road.along(spot) + room_ahead.max(2.0) + 1.5;
                    let start_p = road.mid + road.u * start_along + left(road.u) * lane_across;
                    run.goal = Some(goal_q);
                    run.search = true;
                    let s3 = |p: Vec2| Vec3::new(p.x, pos.y, p.y);
                    let from = Vec2::new(q.p.x, q.p.y);
                    let pre = start_p - road.u * 6.0;
                    let mut pts = vec![s3(from)];
                    if road.along(pre) > road.along(from) + 1.0 {
                        pts.push(s3(pre));
                    }
                    pts.push(s3(start_p));
                    d.approach = Some(pts);
                    d.park_road = Some(road);
                }
                _ => {}
            }
        }
        // a kerb stop's drawing up: along its lane to the start, as the road driver follows points
        if let Some(pts) = d.approach.clone() {
            if !run.at_start {
                let mut f = Driver::new(
                    Goal::Follow {
                        points: pts,
                        reverse: false,
                    },
                    3.0,
                    0.0,
                    1,
                );
                f.stop_short = 0.0;
                let c = self.auto_drive(slot, &mut f, roads);
                if f.arrived || (f.left < 0.4 && speed.abs() < 0.2) {
                    run.at_start = true;
                    run.started = true;
                    run.last = Some(q.p);
                    run.segs.clear();
                    run.k = 0;
                    if let (Some(goal_q), Some(road)) = (run.goal, d.park_road) {
                        let cars = self.cars_near(slot, goal_q.p, 20.0);
                        run.segs = park_search(&shape, &road, q, goal_q, &cars).unwrap_or_default();
                        run.stretch = stretches(q, &run.segs);
                        run.si = 0;
                        run.idx = 0;
                        run.path = trace(q, &run.segs);
                    }
                }
                d.man = run;
                return c;
            }
        }
        // a kerb stop: each stretch of its plan followed (pure pursuit of the rear axle along the
        // planned poses, 2 m on, backing as it goes), stopping at each stretch's end; at the end,
        // searched again from where it stands if it is not where it was to stand
        if run.search && run.at_start {
            return self.park_tick(slot, d, run, &shape, q, speed);
        }
        // the segments, one at a time
        let done = run.k >= run.segs.len();
        if done {
            match goal {
                Goal::Round { .. } => {
                    // (not yet facing back within 35 degrees, a move cut short against something:
                    // another round of moves from here, up to three times)
                    let back_h = d.round_back.unwrap_or(q.h);
                    if speed.abs() < 0.2 && wrap(back_h - q.h).abs() > 0.6 && run.tries < 3 {
                        run.tries += 1;
                        let last_back = run.segs.last().is_some_and(|s| s.back);
                        let cars = self.cars_swept(slot, q.p, 25.0, 3.0);
                        let mut more = turn_round(&shape, &road, q, back_h, &cars);
                        if more.first().is_some_and(|m| m.back == last_back) && more.len() > 1 {
                            more.remove(0);
                        }
                        if !more.is_empty() {
                            run.segs = more;
                            run.k = 0;
                            run.gone = 0.0;
                            run.last = Some(q.p);
                            d.man = run;
                            return self.pedals(slot, d, 0.0, speed, false, 0.0);
                        }
                    }
                    d.man = run;
                    if speed.abs() < 0.2 {
                        d.man = Run::default();
                        // (its turns round counted on: one per goal)
                        d.end_round();
                        d.after_round = true;
                    }
                    return self.pedals(slot, d, 0.0, speed, false, 0.0);
                }
                _ => {
                    // (a kerb stop not yet where it was to stand: searched again from here, a few
                    // times)
                    if run.search
                        && run.at_start
                        && speed.abs() < 0.08
                        && run.tries < 4
                        && let (Some(goal_q), Some(road)) = (run.goal, d.park_road)
                    {
                        let off = q.p - goal_q.p;
                        let f = way(goal_q.h);
                        if off.dot(f).abs() > 0.3 || off.dot(left(f)).abs() > 0.15 {
                            run.tries += 1;
                            let cars = self.cars_near(slot, goal_q.p, 20.0);
                            if let Some(segs) = park_search(&shape, &road, q, goal_q, &cars) {
                                run.segs = segs;
                                run.k = 0;
                                run.gone = 0.0;
                                run.last = Some(q.p);
                                d.man = run;
                                return self.pedals(slot, d, 0.0, speed, false, 0.0);
                            }
                        }
                    }
                    d.arrived = speed.abs() < 0.2 && run.at_start;
                    d.man = run;
                    return self.pedals(slot, d, 0.0, speed, false, 0.0);
                }
            }
        }
        let s = run.segs[run.k];
        if let Some(l) = run.last {
            let moved = q.p - l;
            run.gone += moved.dot(way(q.h)).abs().min(moved.length());
        }
        run.last = Some(q.p);
        // (the rest of the way before it must stop: this segment and the next ones going the same
        // way, which it runs straight on into)
        let mut to_turn = s.len - run.gone;
        for t in &run.segs[run.k + 1..] {
            if t.back != s.back {
                break;
            }
            to_turn += t.len;
        }
        // (a corner near a kerb in the way it goes: it stops)
        let ahead_q = advance(q, s.curv, if s.back { -0.5 } else { 0.5 });
        let tight = road.room(&shape, ahead_q) < MARGIN * 0.5
            && road.room(&shape, ahead_q) < road.room(&shape, q);
        // (a turn round: a car coming into the way it goes, now or in the next second, it waits
        // for; held 4 s, the rest planned again from here)
        let car_in_way = matches!(goal, Goal::Round { .. }) && {
            let far_q = advance(q, s.curv, if s.back { -0.8 } else { 0.8 });
            let cars = self.cars_swept(slot, q.p, 12.0, 1.0);
            let near_now: Vec<Block> = cars.iter().map(|b| grown(b, 0.15)).collect();
            let me_now = shape.corners(q);
            let me = shape.corners(far_q);
            near_now.iter().any(|b| meets(&me, b) && !meets(&me_now, b))
        };
        if car_in_way && !run.stopping {
            run.wait += DT;
            if run.wait < 4.0 {
                d.man = run;
                return self.manoeuvre_wheel(slot, d, &shape, speed, 0.0);
            }
        }
        if !car_in_way {
            run.wait = 0.0;
        }
        let tight = tight || (car_in_way && run.wait >= 4.0);
        if run.gone >= s.len && !run.stopping {
            // (this segment gone by: straight on into the next if it goes the same way)
            if run.segs.get(run.k + 1).is_some_and(|t| t.back == s.back) {
                run.k += 1;
                run.gone = 0.0;
                d.man = run;
                return self.manoeuvre_wheel(
                    slot,
                    d,
                    &shape,
                    speed,
                    ROUND_CRAWL.min((2.0 * to_turn.max(0.0)).sqrt()).max(0.3),
                );
            }
        }
        // (held up: wanting to go, not going, 1.5 s: against a kerb or a car, this move is over)
        // (or creeping: less than 0.3 m gone in the last 3 s, pushing against something)
        if !run.stopping && run.gone > 0.0 {
            run.stall += DT;
            if run.gone - run.stall_from > 0.3 {
                run.stall = 0.0;
                run.stall_from = run.gone;
            }
        }
        let want = if run.stopping || to_turn < 0.15 || tight || run.stall >= 3.0 {
            run.stopping = true;
            run.stall = 0.0;
            run.stall_from = 0.0;
            0.0
        } else {
            ROUND_CRAWL.min((2.0 * 1.0 * to_turn).sqrt()).max(0.3)
        };
        if run.stopping && speed.abs() < 0.08 {
            // (the next segment, the other way; planned again from here)
            run.k += 1;
            run.gone = 0.0;
            run.stall_from = 0.0;
            run.stopping = false;
            if matches!(goal, Goal::Round { .. }) && run.k < run.segs.len() {
                // (the rest planned again from where it stands, to the heading first planned,
                // keeping the alternation: the next goes the other way to the last one taken)
                let back_h = d.round_back.unwrap_or(q.h + std::f32::consts::PI);
                let last_back = run.segs[run.k - 1].back;
                let cars = self.cars_swept(slot, q.p, 25.0, 3.0);
                let mut rest = turn_round(&shape, &road, q, back_h, &cars);
                if rest.first().is_some_and(|r| r.back == last_back) {
                    rest.remove(0);
                }
                run.segs.truncate(run.k);
                run.segs.extend(rest);
            } else if run.search
                && run.k < run.segs.len()
                && let (Some(goal_q), Some(road)) = (run.goal, d.park_road)
            {
                let cars = self.cars_near(slot, goal_q.p, 20.0);
                if let Some(segs) = park_search(&shape, &road, q, goal_q, &cars) {
                    run.segs = segs;
                    run.k = 0;
                }
            }
        }
        d.man = run;
        self.manoeuvre_wheel(slot, d, &shape, speed, want)
    }

    /// The wheel for the segment under way's curvature (more as it moves: the game's wheel gives
    /// less lock with speed) and the pedals for `want` (m/s) the way it goes.
    fn manoeuvre_wheel(
        &mut self,
        slot: usize,
        d: &mut Driver,
        shape: &Shape,
        speed: f32,
        want: f32,
    ) -> Command {
        let Some(s) = d.man.segs.get(d.man.k).copied() else {
            return self.pedals(slot, d, 0.0, speed, false, 0.0);
        };
        let delta = (s.curv * shape.base).atan().clamp(-shape.lock, shape.lock);
        let s_in = (-(delta / shape.lock) * (1.0 + speed.abs() / STEER_FADE)).clamp(-1.0, 1.0);
        self.pedals(slot, d, want, speed, s.back, s_in)
    }
}

impl Game {
    /// One tick of a kerb stop's plan (`Run::stretch`).
    fn park_tick(
        &mut self,
        slot: usize,
        d: &mut Driver,
        mut run: Run,
        shape: &Shape,
        q: Pose,
        speed: f32,
    ) -> Command {
        const LOOK: f32 = 2.0;
        let Some((back, pts)) = run.stretch.get(run.si).cloned() else {
            // (all done: where it was to stand, or searched again a few times)
            if speed.abs() < 0.08
                && let (Some(goal_q), Some(road)) = (run.goal, d.park_road)
            {
                let off = q.p - goal_q.p;
                let f = way(goal_q.h);
                let near = off.dot(f).abs() < 0.3
                    && off.dot(left(f)).abs() < 0.15
                    && wrap(goal_q.h - q.h).abs() < 4f32.to_radians();
                if !near && run.tries < 4 {
                    run.tries += 1;
                    let cars = self.cars_near(slot, goal_q.p, 20.0);
                    if let Some(segs) = park_search(shape, &road, q, goal_q, &cars) {
                        run.stretch = stretches(q, &segs);
                        run.segs = segs;
                        run.si = 0;
                        run.idx = 0;
                        d.man = run;
                        return self.pedals(slot, d, 0.0, speed, false, 0.0);
                    }
                }
                d.arrived = true;
            }
            d.man = run;
            return self.pedals(slot, d, 0.0, speed, false, 0.0);
        };
        // where it is along the stretch: the nearest pose from where it was, a few on
        let mut best = (f32::INFINITY, run.idx);
        for k in run.idx..(run.idx + 12).min(pts.len()) {
            let dd = pts[k].p.distance(q.p);
            if dd < best.0 {
                best = (dd, k);
            }
        }
        run.idx = best.1;
        let step = 0.25;
        let to_go = (pts.len() - 1 - run.idx) as f32 * step;
        let aim = pts[(run.idx + (LOOK / step) as usize).min(pts.len() - 1)];
        // (beyond its end, on along the end's way, so the aim never sits under it)
        let aim_p = if run.idx + (LOOK / step) as usize >= pts.len() - 1 {
            let last = pts[pts.len() - 1];
            let over = LOOK - to_go;
            last.p + way(last.h) * if back { -over } else { over }
        } else {
            aim.p
        };
        let dir = if back { -1.0 } else { 1.0 };
        let t = way(q.h) * dir;
        let to = (aim_p - q.p).normalize_or_zero();
        let alpha = t.perp_dot(to).atan2(t.dot(to));
        // (turning left of the way it goes, + ; for the wheel, as the heading turns: backing, the
        // other way)
        let c_t = -2.0 * alpha.sin() / LOOK;
        let curv = dir * c_t;
        if !run.stopping && speed.abs() < 0.05 && to_go > 0.3 {
            run.stall += DT;
        } else if speed.abs() > 0.1 {
            run.stall = 0.0;
        }
        let want = if run.stopping || to_go < 0.15 || run.stall > 1.5 {
            run.stopping = true;
            run.stall = 0.0;
            0.0
        } else {
            CRAWL.min((2.0 * to_go).sqrt()).max(0.3)
        };
        if run.stopping && speed.abs() < 0.08 {
            run.si += 1;
            run.idx = 0;
            run.stopping = false;
        }
        let delta = (curv * shape.base).atan().clamp(-shape.lock, shape.lock);
        let s_in = (-(delta / shape.lock) * (1.0 + speed.abs() / STEER_FADE)).clamp(-1.0, 1.0);
        d.man = run;
        self.pedals(slot, d, want, speed, back, s_in)
    }
}

/// The stretch of driver `d`'s manoeuvre under way, from rear-axle pose `q` on (backing or not, the
/// rear axle's poses every 0.25 m): what it is driving to now. A kerb stop drawing up: its line in;
/// a turn round: what is left of its plan, the move under way and the next ones the same way. None
/// when there is none (done, or not a manoeuvre).
pub(crate) fn live_stretch(d: &Driver, q: Pose) -> Option<(bool, Vec<Pose>)> {
    let run = &d.man;
    match d.goal {
        Goal::Park { .. } if !run.at_start => {
            let pts = d.approach.as_ref()?;
            let mut out = Vec::new();
            for w in pts.windows(2) {
                let (a, b) = (Vec2::new(w[0].x, w[0].z), Vec2::new(w[1].x, w[1].z));
                let u = (b - a).normalize_or_zero();
                let h = u.x.atan2(u.y);
                let n = ((b - a).length() / 0.25).ceil().max(1.0) as usize;
                for i in 0..=n {
                    out.push(Pose {
                        p: a + (b - a) * (i as f32 / n as f32),
                        h,
                    });
                }
            }
            (out.len() >= 2).then_some((false, out))
        }
        Goal::Park { .. } => {
            let (back, pts) = run.stretch.get(run.si)?;
            let from = run.idx.min(pts.len().saturating_sub(2));
            Some((*back, pts[from..].to_vec()))
        }
        Goal::Round { .. } => {
            let mut rest: Vec<Seg> = run.segs.get(run.k..)?.to_vec();
            let first = rest.first_mut()?;
            first.len = (first.len - run.gone).max(0.25);
            stretches(q, &rest).into_iter().next()
        }
        _ => None,
    }
}

impl Game {
    /// Vehicle `slot`'s rear-axle pose (for `live_stretch`).
    pub(crate) fn rear_axle_pose(&self, slot: usize) -> Option<Pose> {
        self.axle_pose(slot)
    }
}

impl Game {
    /// Whether cars stand at the kerb about a kerb stop's spot `at` (coming the way `way`): their
    /// middles within 12 m of it along the road (a 14 m gap's ends) and on its side of the road,
    /// but `slot`'s.
    pub(crate) fn kerb_has_cars(&self, slot: usize, at: Vec3, way: Vec3) -> bool {
        let u = Vec2::new(way.x, way.z).normalize_or_zero();
        let spot = Vec2::new(at.x, at.z);
        let l = left(u);
        self.cars_near(slot, spot, 15.0).iter().any(|c| {
            let mid = (c[0] + c[1] + c[2] + c[3]) / 4.0;
            let d = mid - spot;
            d.dot(u).abs() < 12.0 && d.dot(l) < 1.8
        })
    }
}
