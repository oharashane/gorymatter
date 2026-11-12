//! A driver for a vehicle nobody sits in (D-143): it gives the inputs a player gives, the throttle,
//! the brake, the steering and the gears, from a road-following driver, and the vehicle drives on
//! them as it would for a player (`Game::engines_before` hands them to `drive_with`). Nothing moves
//! the vehicle but its wheels (D-03).
//!
//! - **The roads** (`Roads`): the town's streets as junctions and the straight carriageways
//!   between them, and spurs out to places (the trash trucks' depot). A driver keeps to the right
//!   half, `keep` m right of a street's middle, and turns at a junction on the lines the two
//!   lanes cross at.
//! - **Where it goes** (`Goal`): round the streets at random, never back the way it came
//!   (`Patrol`); to a point by the shortest way along the streets, stopping there (`To`); or along
//!   points given, forward or backing up (`Follow`); or nowhere (`Halt`).
//! - **Steering**: pure pursuit, the rear axle aimed along an arc at a point a little on along the
//!   line, the vehicle's own wheelbase and lock (`[wheels] steer`); backing up, the same with the
//!   rear axle leading. Speed: its `cruise` on a straight, slower into a corner, braking to stop
//!   at the end of a line and short of what is in its way.
//! - **What is in its way** (`Ahead`), looked for every `LOOK_EVERY` ticks in a box along its way
//!   as long as it needs to stop and more: players on foot, creatures, the dead, other vehicles,
//!   and anything solid in the world's static layer or heavier than `HEAVY` kg. It stops short of
//!   it; something that stays (not a player) it passes, a lane's width to the side and back.
//! - **Gears** by hand as a player shifts them: up past the engine's `shift[0]` revs, down under
//!   its `shift[1]`, first to pull away, reverse at a standstill; a stalled engine is started
//!   again at a stop in first.
//!
//! It reads every number from the vehicle's file (wheelbase, lock, shift points) and its box, so
//! any car can be driven by it. What it does not know: the highway, its ramps, the race track and
//! its gates, the footbridge, and anything off the roads it is given.

use super::*;

/// The obstacles are looked for every this many ticks (a tenth of a second).
pub(crate) const LOOK_EVERY: u64 = 6;
/// A dynamic body heavier than this (kg) that is in the way stops it (a car, a crate of a tonne);
/// lighter things it pushes (a carton, a bin).
pub(crate) const HEAVY: f32 = 150.0;
/// Braking it plans with (m/s²): to stop short of something, and into a corner.
const BRAKE: f32 = 2.5;
const EASE: f32 = 1.5;
/// It stops this far short of a player or a creature, and of anything else (m): far enough to
/// steer round what stays.
const GAP_FLESH: f32 = 4.0;
const GAP: f32 = 6.0;
/// Into a corner of more than these (degrees) it slows to these (m/s).
const CORNER: [(f32, f32); 2] = [(35.0, 3.5), (12.0, 6.0)];
/// It passes what stands in its way after waiting this long (s): a creature, a vehicle standing,
/// anything else; never a player.
const PASS_CREATURE: f32 = 5.0;
const PASS_VEHICLE: f32 = 3.0;
const PASS_THING: f32 = 1.0;
/// Stopped this long with nothing in the way, it counts as stuck (s).
const STUCK_AFTER: f32 = 6.0;

/// The roads a driver knows: junctions and the straight carriageways between them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Roads {
    pub(crate) nodes: Vec<Vec3>,
    pub(crate) edges: Vec<[usize; 2]>,
    /// Each edge's half width, its middle to its kerb (m).
    pub(crate) half: Vec<f32>,
    /// The nodes a patrol goes round (those before it; a spur's are after): a patrol leaves them
    /// only where nothing else is on.
    pub(crate) patrolled: usize,
}

impl Roads {
    /// The town's streets (`city.streets` both ways, `city::STREET` wide): a junction where each
    /// two cross, a carriageway between each two junctions in a line. Node `i * n + j` is where
    /// street `i` along x meets street `j` along z.
    pub(crate) fn town(c: &city::City) -> Roads {
        let n = c.streets.len();
        let mut r = Roads::default();
        for &x in &c.streets {
            for &z in &c.streets {
                r.nodes.push(Vec3::new(x, 0.0, z));
            }
        }
        for i in 0..n {
            for j in 0..n {
                if i + 1 < n {
                    r.join(i * n + j, (i + 1) * n + j, city::STREET / 2.0);
                }
                if j + 1 < n {
                    r.join(i * n + j, i * n + j + 1, city::STREET / 2.0);
                }
            }
        }
        r.patrolled = r.nodes.len();
        r
    }

    /// A carriageway from node `a` to node `b`, `half` m either side of its middle.
    pub(crate) fn join(&mut self, a: usize, b: usize, half: f32) {
        self.edges.push([a, b]);
        self.half.push(half);
    }

    /// A road out from node `from` through `points` (each a node, joined in turn), `half` m
    /// either side of its middle: its last node.
    pub(crate) fn spur(&mut self, from: usize, points: &[Vec3], half: f32) -> usize {
        let mut at = from;
        for &p in points {
            self.nodes.push(p.with_y(0.0));
            let n = self.nodes.len() - 1;
            self.join(at, n, half);
            at = n;
        }
        at
    }

    /// The nodes joined to node `n`.
    pub(crate) fn next_to(&self, n: usize) -> Vec<usize> {
        self.edges
            .iter()
            .filter_map(|e| match *e {
                [a, b] if a == n => Some(b),
                [a, b] if b == n => Some(a),
                _ => None,
            })
            .collect()
    }

    /// The shortest way from node `from` to node `to` along the edges, both ends in it.
    pub(crate) fn route(&self, from: usize, to: usize) -> Option<Vec<usize>> {
        let n = self.nodes.len();
        let mut dist = vec![f32::INFINITY; n];
        let mut prev = vec![usize::MAX; n];
        let mut done = vec![false; n];
        dist[from] = 0.0;
        loop {
            let Some(u) = (0..n)
                .filter(|&i| !done[i] && dist[i].is_finite())
                .min_by(|&a, &b| dist[a].total_cmp(&dist[b]))
            else {
                break;
            };
            if u == to {
                break;
            }
            done[u] = true;
            for w in self.next_to(u) {
                let d = dist[u] + self.nodes[u].distance(self.nodes[w]);
                if d < dist[w] {
                    dist[w] = d;
                    prev[w] = u;
                }
            }
        }
        if !dist[to].is_finite() {
            return None;
        }
        let mut way = vec![to];
        while *way.last().unwrap() != from {
            way.push(prev[*way.last().unwrap()]);
        }
        way.reverse();
        Some(way)
    }

    /// The edge whose carriageway `p` stands on (the nearest middle if on more than one, as at a
    /// junction): the edge, how far along it from its first node (m) and how far right of its
    /// middle, looking from its first node to its second.
    pub(crate) fn on_road(&self, p: Vec3) -> Option<(usize, f32, f32)> {
        let mut best: Option<(usize, f32, f32)> = None;
        for (e, &[a, b]) in self.edges.iter().enumerate() {
            let (pa, pb) = (self.nodes[a], self.nodes[b]);
            let d = (pb - pa).with_y(0.0);
            let len = d.length();
            let u = d / len;
            let rel = (p - pa).with_y(0.0);
            let along = rel.dot(u);
            let across = rel.dot(right_of(u));
            let h = self.half[e];
            if along >= -h && along <= len + h && across.abs() <= h {
                let inside = along >= 0.0 && along <= len;
                if best.is_none_or(|(_, _, c)| inside && across.abs() < c.abs()) {
                    best = Some((e, along, across));
                }
            }
        }
        best
    }

    /// The node to start a route from for a vehicle at `p` heading `f`: of the nearest edge's two
    /// ends, the one ahead of it (the nearer, if neither).
    pub(crate) fn start(&self, p: Vec3, f: Vec3) -> usize {
        let mut best = (f32::INFINITY, 0usize);
        for (e, &[a, b]) in self.edges.iter().enumerate() {
            let (pa, pb) = (self.nodes[a], self.nodes[b]);
            let d = (pb - pa).with_y(0.0);
            let t = ((p - pa).with_y(0.0).dot(d) / d.length_squared()).clamp(0.0, 1.0);
            let q = pa + d * t;
            let dist = q.with_y(0.0).distance(p.with_y(0.0));
            if dist < best.0 {
                best = (dist, e);
            }
        }
        let [a, b] = self.edges[best.1];
        let ahead = |n: usize| (self.nodes[n] - p).with_y(0.0).dot(f);
        match (ahead(a) > 0.0, ahead(b) > 0.0) {
            (true, false) => a,
            (false, true) => b,
            _ => {
                if self.nodes[a].distance(p) < self.nodes[b].distance(p) {
                    a
                } else {
                    b
                }
            }
        }
    }

    /// The nearest node to `p`.
    pub(crate) fn nearest(&self, p: Vec3) -> usize {
        (0..self.nodes.len())
            .min_by(|&a, &b| {
                let d = |n: usize| self.nodes[n].with_y(0.0).distance(p.with_y(0.0));
                d(a).total_cmp(&d(b))
            })
            .unwrap_or(0)
    }

    /// The lane along `nodes`, `keep` m right of the streets' middles: a point by the first node,
    /// one at each turn where the two lanes cross, and one by the last.
    pub(crate) fn lane(&self, nodes: &[usize], keep: f32) -> Vec<Vec3> {
        let mut out = Vec::new();
        if nodes.len() < 2 {
            return nodes.iter().map(|&n| self.nodes[n]).collect();
        }
        let way = |a: usize, b: usize| (self.nodes[b] - self.nodes[a]).with_y(0.0).normalize();
        let first = way(nodes[0], nodes[1]);
        out.push(self.nodes[nodes[0]] + right_of(first) * keep);
        for k in 1..nodes.len() - 1 {
            let (d1, d2) = (way(nodes[k - 1], nodes[k]), way(nodes[k], nodes[k + 1]));
            let p = self.nodes[nodes[k]];
            if d1.dot(d2) < -0.9 {
                // (a turn back: out along the one lane, back along the other)
                out.push(p + right_of(d1) * keep + d1 * keep);
                out.push(p + right_of(d2) * keep + d1 * keep);
            } else if d1.dot(d2) > 0.999 {
                out.push(p + right_of(d1) * keep);
            } else {
                out.push(p + right_of(d1) * keep + right_of(d2) * keep);
            }
        }
        let n = nodes.len();
        let last = way(nodes[n - 2], nodes[n - 1]);
        out.push(self.nodes[nodes[n - 1]] + right_of(last) * keep);
        out
    }
}

/// The way to the right of `u` on the ground (+X is a vehicle's left facing +Z).
pub(crate) fn right_of(u: Vec3) -> Vec3 {
    Vec3::new(-u.z, 0.0, u.x)
}

/// Where a driver is going.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Goal {
    /// Nowhere: it stops and holds.
    #[default]
    Halt,
    /// Round the roads at random, never straight back.
    Patrol,
    /// To a point by the shortest way along the roads, stopping there (a taxi's, a delivery's;
    /// the trash trucks' tests drive by it).
    #[cfg_attr(not(test), allow(dead_code))]
    To(Vec3),
    /// Along these points, backing up if `reverse`, stopping at the last.
    Follow { points: Vec<Vec3>, reverse: bool },
}

/// What is in a driver's way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum What {
    Player,
    Creature,
    Dead,
    Vehicle,
    Thing,
}

/// The nearest thing in the way: how far beyond the bumper (m), what, whether it moves, where.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ahead {
    pub(crate) dist: f32,
    pub(crate) what: What,
    pub(crate) moving: bool,
    pub(crate) at: Vec3,
}

/// The inputs for one tick, as a player's keys give them: `f` the gas (+) or the brake (−), `s`
/// the wheel (+ right), the hand brake; a gear to put it in, and the key turned to start it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Command {
    pub(crate) f: f32,
    pub(crate) s: f32,
    pub(crate) hb: bool,
    pub(crate) gear: Option<i32>,
    pub(crate) crank: bool,
}

/// One vehicle's driver.
#[derive(Clone, Debug)]
pub(crate) struct Driver {
    pub(crate) goal: Goal,
    /// Its speed on a straight, and backing up (m/s).
    pub(crate) cruise: f32,
    pub(crate) back: f32,
    /// How far right of a street's middle it keeps (m).
    pub(crate) keep: f32,
    /// What it does not stop for (the dead it is going to pick up), and whether it stops for the
    /// dead at all (not while it backs a scoop into them).
    pub(crate) ignore: Vec<BodyId>,
    pub(crate) through_dead: bool,
    /// Edges a patrol turns onto when it can (where there is work), by index.
    pub(crate) prefer: Vec<usize>,
    /// The route's nodes (the first the one it set out from) and the line it follows.
    nodes: Vec<usize>,
    path: Vec<Vec3>,
    planned: Option<Goal>,
    seg: usize,
    rng: u32,
    /// Passing: how far right of its line (m), up to where along it, and what it passes (not
    /// looked at again while it does).
    offset: f32,
    pass_to: f32,
    passing: Option<Vec3>,
    pub(crate) ahead: Option<Ahead>,
    looked: Option<(u64, Vec3)>,
    blocked: f32,
    stopped: f32,
    /// Seconds it has been stuck (wanting to go, not going, nothing in the way), and whether it
    /// has reached the end of a `To` or a `Follow`.
    pub(crate) stuck: f32,
    pub(crate) arrived: bool,
    /// Its line's length left (m).
    pub(crate) left: f32,
    /// How far its chassis's middle stands over the road (m): what it looks for in its way is
    /// looked for from 0.45 m over the road under it (D-149: a car's chassis stands 0.4 m up, a
    /// trash truck's 1.2, the default).
    pub(crate) rise: f32,
}

impl Driver {
    pub(crate) fn new(goal: Goal, cruise: f32, keep: f32, seed: u32) -> Driver {
        Driver {
            goal,
            cruise,
            back: 1.5,
            keep,
            ignore: Vec::new(),
            through_dead: false,
            prefer: Vec::new(),
            nodes: Vec::new(),
            path: Vec::new(),
            planned: None,
            seg: 0,
            rng: seed.wrapping_mul(2_654_435_761).max(1),
            offset: 0.0,
            pass_to: 0.0,
            passing: None,
            ahead: None,
            looked: None,
            blocked: 0.0,
            stopped: 0.0,
            stuck: 0.0,
            arrived: false,
            left: 0.0,
            rise: 1.2,
        }
    }

    /// A new goal, planned afresh from where it stands.
    pub(crate) fn set(&mut self, goal: Goal) {
        if self.goal != goal {
            self.goal = goal;
            self.planned = None;
            self.arrived = false;
            self.stuck = 0.0;
            self.offset = 0.0;
        }
    }

    /// Planned afresh at the next tick (the vehicle was driven by someone, or moved).
    pub(crate) fn replan(&mut self) {
        self.planned = None;
        self.arrived = false;
        self.offset = 0.0;
        self.looked = None;
    }

    /// The line it follows now.
    pub(crate) fn path(&self) -> &[Vec3] {
        &self.path
    }

    fn next_rand(&mut self) -> u32 {
        // (xorshift: the same each run, D-04)
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    fn reverse(&self) -> bool {
        matches!(self.goal, Goal::Follow { reverse: true, .. })
    }

    /// Plans its line from `p` heading `f` for its goal.
    fn plan(&mut self, roads: &Roads, p: Vec3, f: Vec3) {
        self.seg = 0;
        self.offset = 0.0;
        self.arrived = false;
        match self.goal.clone() {
            Goal::Halt => {
                self.nodes.clear();
                self.path.clear();
            }
            Goal::Patrol => {
                let s = roads.start(p, f);
                // (the node behind it first, so the line starts where it is)
                let behind = roads
                    .next_to(s)
                    .into_iter()
                    .min_by(|&a, &b| {
                        let d = |n: usize| (roads.nodes[n] - p).with_y(0.0).dot(f);
                        d(a).total_cmp(&d(b))
                    })
                    .unwrap_or(s);
                self.nodes = vec![behind, s];
                self.extend(roads, 4);
                self.path = roads.lane(&self.nodes, self.keep);
            }
            Goal::To(at) => {
                let s = roads.start(p, f);
                let end = roads.nearest(at);
                let mut way = roads.route(s, end).unwrap_or(vec![s]);
                // (the edge it is on, behind it, so it does not turn back to the node)
                let behind = roads
                    .next_to(s)
                    .into_iter()
                    .min_by(|&a, &b| {
                        let d = |n: usize| (roads.nodes[n] - p).with_y(0.0).dot(f);
                        d(a).total_cmp(&d(b))
                    })
                    .unwrap_or(s);
                if way.get(1) != Some(&behind) {
                    way.insert(0, behind);
                }
                // (the last node only if the point lies beyond it, not short of it)
                if way.len() >= 2 {
                    let n = way.len();
                    let (a, b) = (roads.nodes[way[n - 2]], roads.nodes[way[n - 1]]);
                    if (at - b).with_y(0.0).dot(b - a) < 0.0 {
                        way.pop();
                    }
                }
                self.nodes = way;
                let mut path = roads.lane(&self.nodes, self.keep);
                path.push(at.with_y(0.0));
                self.path = path;
            }
            Goal::Follow { points, .. } => {
                self.nodes.clear();
                self.path = points.iter().map(|q| q.with_y(0.0)).collect();
            }
        }
        self.planned = Some(self.goal.clone());
    }

    /// The patrol's nodes made up to `n` ahead: from each, any road on but the one it came by
    /// (that too at a dead end).
    fn extend(&mut self, roads: &Roads, n: usize) {
        while self.nodes.len() < n + 1 {
            let k = self.nodes.len();
            let (prev, at) = (self.nodes[k - 2], self.nodes[k - 1]);
            let mut next: Vec<usize> = roads
                .next_to(at)
                .into_iter()
                .filter(|&w| w != prev)
                .collect();
            if next.is_empty() {
                next.push(prev);
            }
            // (round the town, out along a spur only from its own end)
            let round: Vec<usize> = next
                .iter()
                .copied()
                .filter(|&w| w < roads.patrolled)
                .collect();
            if !round.is_empty() {
                next = round;
            }
            // (onto a road with work on it, if one is on)
            let edge = |w: usize| {
                roads
                    .edges
                    .iter()
                    .position(|e| *e == [at, w] || *e == [w, at])
            };
            let work: Vec<usize> = next
                .iter()
                .copied()
                .filter(|&w| edge(w).is_some_and(|e| self.prefer.contains(&e)))
                .collect();
            if !work.is_empty() {
                next = work;
            }
            let pick = next[self.next_rand() as usize % next.len()];
            self.nodes.push(pick);
        }
    }
}

impl Game {
    /// One tick of driver `d` driving vehicle `slot` on `roads`: the inputs a player would give.
    /// Nothing if its chassis is gone.
    pub(crate) fn auto_drive(&mut self, slot: usize, d: &mut Driver, roads: &Roads) -> Command {
        let Some((pos, rot)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return Command::default();
        };
        let v = &self.vehs[slot];
        let vel = self
            .world
            .body(v.built.chassis)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        let f = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
        let speed = vel.dot(f);
        let w = &v.file.wheels;
        let base = w.wheelbase.max(0.5);
        let rear_axle = -base / 2.0 + w.offset;
        let lock = w.steer.to_radians().max(0.05);
        let (lo, hi) = v.bounds;
        let half_w = lo.x.abs().max(hi.x.abs());
        let reverse = d.reverse();
        let r_axle = pos + f * rear_axle;
        // its plan, when the goal changed or the patrol needs more road
        if d.planned.as_ref() != Some(&d.goal) {
            d.plan(roads, r_axle, f);
        }
        if d.goal == Goal::Halt || d.path.len() < 2 {
            d.ahead = None;
            return self.hold(slot, speed);
        }
        // where it is along its line: the nearest point from the segment it was on, a few on;
        // on patrol, the road made on as it goes and the nodes behind let go
        let (mut best, mut seg, mut at_t);
        loop {
            (best, seg, at_t) = (f32::INFINITY, d.seg, 0.0);
            for k in d.seg..(d.seg + 3).min(d.path.len() - 1) {
                let (a, b) = (d.path[k], d.path[k + 1]);
                let ab = (b - a).with_y(0.0);
                let t = ((r_axle - a).with_y(0.0).dot(ab) / ab.length_squared().max(1e-6))
                    .clamp(0.0, 1.0);
                let dist = (a + ab * t - r_axle).with_y(0.0).length();
                if dist < best {
                    (best, seg, at_t) = (dist, k, t);
                }
            }
            // (each node past is a corner past: the path's point k is node k's)
            if d.goal == Goal::Patrol && seg >= 2 && d.nodes.len() > 3 {
                let drop = seg - 1;
                d.pass_to -= d.path_dist(drop, 0.0);
                d.nodes.drain(..drop);
                d.extend(roads, 4);
                d.path = roads.lane(&d.nodes, d.keep);
                d.seg = 1;
                continue;
            }
            break;
        }
        // (far off its line, a driver taken over by someone and left, or pushed: planned again)
        if best > 25.0 && !reverse {
            d.plan(roads, r_axle, f);
            return self.hold(slot, speed);
        }
        d.seg = seg;
        let seg_len = |k: usize| (d.path[k + 1] - d.path[k]).with_y(0.0).length();
        let mut left = seg_len(seg) * (1.0 - at_t);
        for k in seg + 1..d.path.len() - 1 {
            left += seg_len(k);
        }
        d.left = left;
        let finite = !matches!(d.goal, Goal::Patrol);
        // the point it steers at, a little on along the line (beyond its end, on along the last
        // stretch); passing, shifted right by the offset
        let reach = if reverse {
            4.0
        } else {
            (5.0 + 0.7 * speed.abs()).clamp(6.0, 16.0)
        };
        let along_at = |d: &Driver, mut s: f32| -> (Vec3, Vec3) {
            let mut k = seg;
            let mut t0 = at_t * seg_len(seg);
            loop {
                let l = seg_len(k);
                let u = (d.path[k + 1] - d.path[k]).with_y(0.0).normalize_or_zero();
                if t0 + s <= l || k + 2 >= d.path.len() {
                    return (d.path[k] + u * (t0 + s), u);
                }
                s -= l - t0;
                t0 = 0.0;
                k += 1;
            }
        };
        let (mut aim, u_aim) = along_at(d, reach);
        let done_dist = d.path_dist(seg, at_t);
        if d.offset != 0.0 && done_dist > d.pass_to {
            d.offset = 0.0;
            d.passing = None;
        }
        aim += right_of(u_aim) * d.offset;
        let way = if reverse { -f } else { f };
        let to = (aim - r_axle).with_y(0.0).normalize_or_zero();
        let sin_a = way.cross(to).y;
        let cos_a = way.dot(to);
        let alpha = sin_a.atan2(cos_a);
        let kappa = 2.0 * alpha.sin() / reach;
        // (backing up, the arc's side as it goes is the vehicle's other side: the wheel the other
        // way, as a driver looking back turns it)
        let delta = (kappa * base).atan().clamp(-lock, lock) * if reverse { -1.0 } else { 1.0 };
        // (the wheel turns less the faster it goes, as `drive_with` has it: asked for more)
        let s_in = (-(delta / lock) * (1.0 + speed.abs() / STEER_FADE)).clamp(-1.0, 1.0);
        // its speed: its cruise, slower into the next corner, stopping at the end of a line
        let mut want = if reverse { d.back } else { d.cruise };
        if !reverse {
            let mut s = 0.0;
            let mut k = seg;
            let mut from_t = at_t;
            while k + 2 < d.path.len() && s < 40.0 {
                s += seg_len(k) * (1.0 - from_t);
                from_t = 0.0;
                let u1 = (d.path[k + 1] - d.path[k]).with_y(0.0).normalize_or_zero();
                let u2 = (d.path[k + 2] - d.path[k + 1])
                    .with_y(0.0)
                    .normalize_or_zero();
                let turn = u1.dot(u2).clamp(-1.0, 1.0).acos().to_degrees();
                for (deg, most) in CORNER {
                    if turn > deg {
                        want = want.min((most * most + 2.0 * EASE * s).sqrt());
                        break;
                    }
                }
                k += 1;
            }
        }
        if finite {
            want = want.min((2.0 * EASE * (left - 0.3).max(0.0)).sqrt());
        }
        // what is in its way, from its bumper (its back, backing up), looked for every so often
        // (at the height a trash truck's chassis stands, 1.2 m over the road, whatever its own)
        let bumper = pos + way * if reverse { -lo.z } else { hi.z } + Vec3::Y * (1.2 - d.rise);
        let len = (speed * speed / (2.0 * BRAKE) + 10.0).clamp(8.0, 30.0);
        let fresh = d.looked.is_none_or(|(t, _)| self.tick >= t + LOOK_EVERY);
        if fresh {
            // (along the line it follows when it is given one, so merging onto a line beside a
            // kerb it does not look across the kerb; round the streets toward where it steers)
            let look_way = if matches!(d.goal, Goal::Follow { .. }) && u_aim.length_squared() > 0.5
            {
                u_aim
            } else if to.length_squared() > 0.5 {
                to
            } else {
                way
            };
            d.ahead = self.look_ahead(
                slot,
                bumper,
                look_way,
                len,
                half_w + 0.4,
                &d.ignore,
                !d.through_dead,
                d.passing,
            );
            d.looked = Some((self.tick, pos));
        } else if let (Some(a), Some((_, from))) = (d.ahead.as_mut(), d.looked) {
            a.dist -= (pos - from).with_y(0.0).length();
            d.looked = Some((d.looked.unwrap().0, pos));
        }
        if let Some(a) = d.ahead {
            let gap = if matches!(a.what, What::Player | What::Creature) {
                GAP_FLESH
            } else {
                GAP
            };
            let room = (a.dist - gap).max(0.0);
            want = want.min((2.0 * BRAKE * room).sqrt());
            if room < 0.5 {
                want = 0.0;
            }
        }
        // waiting behind something that stays: past it a lane's width to the side
        let dt = DT;
        if want < 0.3 && d.ahead.is_some() {
            d.blocked += dt;
        } else {
            d.blocked = 0.0;
        }
        if let Some(a) = d.ahead
            && !reverse
            && d.offset == 0.0
        {
            let wait = match (a.what, a.moving) {
                (What::Player, _) => f32::INFINITY,
                (What::Creature, _) => PASS_CREATURE,
                (What::Vehicle, true) => f32::INFINITY,
                (What::Vehicle, false) => PASS_VEHICLE,
                (What::Thing | What::Dead, _) => PASS_THING,
            };
            if d.blocked >= wait
                && let Some(off) = self.way_past(slot, d, roads, a, half_w, f, pos)
            {
                d.offset = off;
                d.pass_to = done_dist + a.dist + (hi.z - lo.z) + 6.0;
                d.passing = Some(a.at);
                d.blocked = 0.0;
                d.looked = None;
            }
        }
        // stuck: wanting to go, not going, nothing in its way
        if want > 1.0 && speed.abs() < 0.2 && d.ahead.is_none() {
            d.stuck += dt;
        } else if speed.abs() > 0.5 {
            d.stuck = 0.0;
        }
        if finite && left < 0.6 && speed.abs() < 0.3 {
            d.arrived = true;
        }
        let _ = STUCK_AFTER;
        self.pedals(slot, d, want, speed, reverse, s_in)
    }

    /// The throttle, brake and gear for a wanted speed (m/s, along its way), and the wheel.
    fn pedals(
        &mut self,
        slot: usize,
        d: &mut Driver,
        want: f32,
        speed: f32,
        reverse: bool,
        s_in: f32,
    ) -> Command {
        let dt = DT;
        let v = &self.vehs[slot];
        let gear = v.gear;
        let running = v.ign.running();
        let cranking = matches!(v.ign.run, ignition::Run::Cranking { .. });
        let along = if reverse { -speed } else { speed };
        let mut c = Command {
            s: s_in,
            ..Command::default()
        };
        if want < 0.05 {
            d.stopped += dt;
        } else {
            d.stopped = 0.0;
        }
        // the gear: reverse or first at a standstill, up and down with the revs
        let wrong_way = along < -0.3;
        let top = v.file.gearbox.ratios.len() as i32;
        let [up, down] = v.file.engine.shift;
        if reverse {
            if gear != -1 && speed.abs() < 0.5 {
                c.gear = Some(-1);
            }
        } else if gear <= 0 {
            if speed.abs() < 0.5 {
                c.gear = Some(1);
            }
        } else {
            let revs = self.turned_revs(seats::Car::Jolt(slot), gear);
            if gear < top && revs > up {
                c.gear = Some(gear + 1);
            } else if gear > 1 && revs < down {
                c.gear = Some(gear - 1);
            } else if want < 0.05 && speed.abs() < 1.0 && gear != 1 {
                c.gear = Some(1);
            }
        }
        // a stalled or switched-off engine started at a standstill in first or reverse
        if !running && !cranking && speed.abs() < 0.5 && matches!(gear, 1 | -1) {
            c.crank = true;
        }
        let in_gear = (reverse && gear == -1) || (!reverse && gear >= 1);
        if want < 0.05 {
            c.f = -0.6;
            c.hb = d.stopped > 1.0 && speed.abs() < 0.3;
        } else if wrong_way || !in_gear {
            c.f = -0.5;
        } else {
            let err = want - along;
            c.f = if err > 0.2 {
                (0.25 + 0.15 * err).clamp(0.0, 0.8)
            } else if err < -0.3 {
                -(0.2 + 0.3 * (-err)).clamp(0.2, 1.0)
            } else {
                0.0
            };
        }
        c
    }

    /// Standing: in first, braked, the hand brake on once stopped.
    fn hold(&mut self, slot: usize, speed: f32) -> Command {
        Command {
            f: -0.6,
            s: 0.0,
            hb: speed.abs() < 0.3,
            gear: (self.vehs[slot].gear != 1 && speed.abs() < 0.5).then_some(1),
            crank: false,
        }
    }

    /// The nearest thing in a box `len` m long and `half` m either side, from `from` along `way`:
    /// players on foot, creatures, the dead (but `ignore`'s), other vehicles, and solids (static,
    /// or heavier than `HEAVY`) from its knees to above its roof.
    pub(crate) fn look_ahead(
        &self,
        slot: usize,
        from: Vec3,
        way: Vec3,
        len: f32,
        half: f32,
        ignore: &[BodyId],
        dead: bool,
        skip: Option<Vec3>,
    ) -> Option<Ahead> {
        let side = right_of(way);
        let ground = from.y - 1.2;
        let mut best: Option<Ahead> = None;
        let mut consider = |p: Vec3, r: f32, what: What, moving: bool| {
            if !moving && skip.is_some_and(|s| s.with_y(0.0).distance(p.with_y(0.0)) < 2.5) {
                return;
            }
            let rel = (p - from).with_y(0.0);
            let along = rel.dot(way);
            let across = rel.dot(side);
            if along > -1.0
                && along < len
                && across.abs() < half + r
                && best.is_none_or(|b| along < b.dist)
            {
                best = Some(Ahead {
                    dist: along.max(0.0),
                    what,
                    moving,
                    at: p,
                });
            }
        };
        for p in &self.players {
            if !matches!(p.mode, Mode::Walk) {
                continue;
            }
            if let Some(c) = p.character
                && let Ok(ch) = self.world.character(c)
            {
                let at = Vec3::from(ch.position());
                consider(at, 0.4, What::Player, p.vel.length() > 0.5);
            }
        }
        for z in &self.zombies {
            let at = self.body_at(z.body.parts[h::PELVIS]);
            if at.y < ground - 1.0 || at.y > ground + 3.0 {
                continue;
            }
            if z.brain.is_some() {
                consider(at, 0.4, What::Creature, true);
            } else if dead && !z.body.parts.iter().any(|b| ignore.contains(b)) {
                consider(at, 0.3, What::Dead, false);
            }
        }
        for s in &self.spiders {
            if s.dead.is_none() {
                consider(self.body_at(s.spider.torso), 0.8, What::Creature, true);
            }
        }
        for b in self.pieces.iter().chain(self.corpses.iter()) {
            if !dead || b.parts.iter().any(|p| ignore.contains(p)) {
                continue;
            }
            if let Some(&first) = b.parts.first() {
                let at = self.body_at(first);
                if at.y < ground + 1.0 {
                    consider(at, 0.3, What::Dead, false);
                }
            }
        }
        for (k, o) in self.vehs.iter().enumerate() {
            if k == slot || ignore.contains(&o.built.chassis) {
                continue;
            }
            let Some((p, r)) = pose(&self.world, o.built.chassis) else {
                continue;
            };
            // (not one on another level over or under it: the helicopter on the dealership's
            // roof over the showroom's pad, D-152)
            if (p.y - ground).abs() > 3.0 {
                continue;
            }
            let (a, b) = o.bounds;
            let moving = self
                .world
                .body(o.built.chassis)
                .is_ok_and(|bd| Vec3::from(bd.linear_velocity()).length() > 1.0);
            for c in [
                Vec3::new((a.x + b.x) / 2.0, 0.0, (a.z + b.z) / 2.0),
                Vec3::new(a.x, 0.0, a.z),
                Vec3::new(b.x, 0.0, a.z),
                Vec3::new(a.x, 0.0, b.z),
                Vec3::new(b.x, 0.0, b.z),
                Vec3::new((a.x + b.x) / 2.0, 0.0, a.z),
                Vec3::new((a.x + b.x) / 2.0, 0.0, b.z),
            ] {
                consider(p + r * c, 0.0, What::Vehicle, moving);
            }
        }
        // solids from 0.45 m over the ground to 2.6 m: a kerb, a body lying or a ramp's foot not,
        // a wall, a wreck, a ramp's lip, a post, a heavy crate yes
        // (its own bodies, and what it is going to pick up, are not in its way)
        let mine: Vec<BodyId> = std::iter::once(self.vehs[slot].built.chassis)
            .chain(self.vehs[slot].built.panels.iter().map(|p| p.body))
            .chain(ignore.iter().copied())
            .collect();
        if let Ok(shape) = Shape::new_box(oxijolt::Vec3::new(half, 1.075, len / 2.0)) {
            let mid = from.with_y(ground + 0.45 + 1.075) + way * (len / 2.0);
            let turn = Quat::from_rotation_arc(Vec3::Z, way);
            let q = oxijolt::CollideShape::new(&shape, v3(mid), turn.into());
            let layers = [
                oxijolt::ObjectLayer::NON_MOVING,
                oxijolt::ObjectLayer::MOVING,
            ];
            let filter = QueryFilter::new()
                .object_layers(&layers)
                .exclude_bodies(&mine);
            for hit in self.world.collide_shape(&q, &filter).unwrap_or_default() {
                let Ok(b) = self.world.body(hit.body) else {
                    continue;
                };
                let solid =
                    b.motion_type() == MotionType::Static || b.mass().is_some_and(|m| m > HEAVY);
                if solid {
                    if std::env::var_os("TRASH_TRACE_THINGS").is_some() {
                        println!(
                            "play: in its way: {:?} {:?} {:.0} kg at {:?}",
                            hit.body,
                            b.motion_type(),
                            b.mass().unwrap_or(0.0),
                            Vec3::from(hit.point_on_body)
                        );
                    }
                    consider(Vec3::from(hit.point_on_body), 0.0, What::Thing, false);
                }
            }
        }
        best
    }

    /// A way to one side to pass `a`, if its way is clear there and stays on the road: the offset
    /// right of its line (m), clearing `a` by the vehicle's half width and more, on the side away
    /// from it first.
    fn way_past(
        &self,
        slot: usize,
        d: &Driver,
        roads: &Roads,
        a: Ahead,
        half_w: f32,
        f: Vec3,
        pos: Vec3,
    ) -> Option<f32> {
        let side = right_of(f);
        let half_road = roads.half.iter().copied().fold(0.0, f32::max);
        // (how far right of its line it lies, and how wide it is about there)
        let across = (a.at - pos).with_y(0.0).dot(side);
        let clear = half_w + 1.6;
        let away = if across > 0.0 { -1.0 } else { 1.0 };
        for off in [
            across + away * clear,
            across + away * (clear + 1.5),
            across - away * clear,
            across - away * (clear + 1.5),
        ] {
            // (on the carriageway: the lane it keeps plus the offset, its side short of the kerb)
            if (d.keep + off).abs() + half_w > half_road - 0.4 {
                continue;
            }
            let from = pos + side * off + Vec3::Y * (1.2 - d.rise);
            let len = a.dist + 14.0;
            if self
                .look_ahead(slot, from, f, len, half_w + 0.3, &d.ignore, true, None)
                .is_none_or(|b| b.dist > len - 1.0)
            {
                return Some(off);
            }
        }
        None
    }
}

impl Driver {
    /// How far along its line (m) the point at segment `seg`, share `t`, lies.
    fn path_dist(&self, seg: usize, t: f32) -> f32 {
        let mut s = 0.0;
        for k in 0..seg.min(self.path.len().saturating_sub(1)) {
            s += (self.path[k + 1] - self.path[k]).with_y(0.0).length();
        }
        if seg + 1 < self.path.len() {
            s += (self.path[seg + 1] - self.path[seg]).with_y(0.0).length() * t;
        }
        s
    }
}
