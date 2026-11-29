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
//!   as long as it needs to stop and more: other vehicles, anything solid in the world's static
//!   layer or heavier than `HEAVY` kg (a wreck, a heavy crate, a big torn panel), and the dead lying
//!   in the road unless told not to (`through_dead`). Not players on foot and not creatures, since
//!   D-148's addition: it drives through them. It stops short of what is in its way; something that
//!   stays it passes, a lane's width to the side and back.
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
/// It stops this far short of a player or a creature (no longer looked for, D-148's addition), and
/// of anything else (m): far enough to steer round what stays; the whole-town driver further back
/// (a cab passing a car parked across its lane from 6 m clipped its end).
const GAP_FLESH: f32 = 4.0;
const GAP: f32 = 6.0;
const GAP_WHOLE: f32 = 9.0;
/// Into a corner of more than these (degrees) it slows to these (m/s).
const CORNER: [(f32, f32); 2] = [(35.0, 3.5), (12.0, 6.0)];
/// It passes what stands in its way after waiting this long (s): a creature, a vehicle standing,
/// anything else; never a player.
const PASS_CREATURE: f32 = 5.0;
const PASS_VEHICLE: f32 = 3.0;
const PASS_THING: f32 = 1.0;
/// A working truck whose turn a still thing blocks, with no way past it to the side: how far
/// straight on it tries before turning (m, in steps of `PULL_STEP`), and how fast it pulls on
/// (m/s) (D-202's addition: a trash truck stopped past a junction beside a car parked on its
/// corner, its turn across the car's end, stood there for good; a driver pulls forward, then
/// turns).
const PULL_MOST: f32 = 5.0;
const PULL_STEP: f32 = 0.5;
const PULL_SPEED: f32 = 1.5;
/// A working truck turning more than this (°) off the way it faces, slower than this (m/s),
/// minds its own sweep: its pursuit of its line followed in steps of `SWEEP_STEP` m for
/// `SWEEP_LEN` m (aiming `PULL_AIM` m on, no tighter than its lock), its footprint `SWEEP_MARGIN`
/// m wider each side, against the other vehicles standing still; what it pulled on past its look
/// looks past for `PULL_PAST` m.
const PULL_TURN: f32 = 15.0;
const PULL_SLOW: f32 = 3.0;
const PULL_AIM: f32 = 6.0;
const SWEEP_STEP: f32 = 0.5;
const SWEEP_LEN: f32 = 16.0;
const SWEEP_MARGIN: f32 = 0.3;
const PULL_PAST: f32 = 30.0;

/// Whose drivers pull on so: the town's working trucks, the trash trucks and the tow truck,
/// whatever they are sent to (the cars' and the whole-town driver as they were).
fn pulls_on(model: &str) -> bool {
    crate::trash::is_truck(model) || model == crate::tow::MODEL
}
/// Stopped this long with nothing in the way, it counts as stuck (s).
const STUCK_AFTER: f32 = 6.0;
/// On hilly roads, a point this far over or under a road (m) is not on it: the bridge's deck is
/// 7 m over the ground, a car's middle under 1.5 m over its road.
const LEVEL: f32 = 3.5;
/// The north district's cross street's middle (z) and where its main streets end short of the
/// fence under the bridge (z): its gates are the race track's (D-140's addition).
pub(crate) const NORTH_END: f32 = 262.0;
/// The whole-town driver looks this far on along its line for a slower stretch or a corner (m),
/// takes a long bend as fast as this pull across it lets it (m/s²), and on hilly roads minds only
/// what is within this of its own level (m).
const LOOK_FAR: f32 = 170.0;
const BEND_PULL: f32 = 2.5;
/// A route that turns back at a junction counts this much longer when choosing which way along a
/// street to come to a stop (m).
const U_TURN: f32 = 150.0;
/// The whole-town driver stopped this long (s) behind what stays with no way past goes round
/// another way, leaving that street alone this long (s).
const REROUTE: f32 = 8.0;
/// Passing, the whole-town driver goes back into its lane once it is clear this far on (m), or
/// this much past where it meant to (m) whatever.
const LANE_CLEAR: f32 = 12.0;
/// A kerb stop's line begins where the vehicle stands when its first stretch is further off than
/// this (m).
const START_FAR: f32 = 8.0;
/// A planning driver whose line turns back at a node this far ahead or more (m) turns round where
/// it stands instead (D-201's addition): there and back again is longer than a three-point turn
/// takes.
const TURN_BACK_FAR: f32 = 60.0;
/// What a turn round costs, as way driven (m): about 10 s of it, at a town street's speed.
const ROUND_COST: f32 = 120.0;
/// Backing out of a blocked street, it stops this far short of the junction behind it (m).
const BACK_CLEAR: f32 = 9.0;
const PASS_MOST: f32 = 40.0;
/// The whole-town driver passing holds its passing line until its tail is this far past the end
/// of what it passes (m), then turns back toward its line (D-201's addition, cabpass): drawn back
/// early by a kerb stop just beyond, a cab crossed out at 13 to 19 degrees and brushed the end of
/// a sedan parked across its lane.
const HOLD_CLEAR: f32 = 1.0;
/// Its way past is judged on the path it will drive (`Game::pass_swept`): its footprint this much
/// wider each side and longer each end (m) must meet nothing standing, out to its passing line,
/// along it, and this far on once the hold ends (m) as it turns back toward its line.
const PASS_MARGIN: f32 = 0.3;
const PASS_TURN_IN: f32 = 8.0;
/// A long rig passing (`Driver::wide`) is back in its lane once a corner is this near (m).
const CORNER_NEAR: f32 = 25.0;
/// The whole-town driver minds what is in its look only within this of its own width either side
/// of its line ahead (m).
const OFF_LINE: f32 = 0.6;
const AVOID_FOR: f32 = 90.0;
/// What stands more than this over or under the road under its bumper is on another level, not in
/// its way (m): under the bridge it crosses, on the bridge over the street, the helicopter on the
/// dealership's roof over the showroom's pad (D-148 with D-152).
const LEVEL_OFF: f32 = 4.0;
/// A kerb stop backed into a gap begins this far short of the spot (m), on its street.
const PARK_NEAR: f32 = 40.0;

/// On hilly roads the look ahead is made in stretches this long (m), each from over the road's
/// known height there, and a static hit nearer than this over the road's known height at its own
/// place is the road itself (m, D-201's fix).
const LOOK_STRETCH: f32 = 6.0;
const ROAD_NEAR: f32 = 0.3;

/// A height field laid outside the town (a road piece's ground, D-201) whose height the road
/// driver should know: `n` × `n` heights `cell` m apart from `origin` (x, z), row by row along +Z,
/// lifted by `y`.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct LaidGround {
    pub(crate) origin: glam::Vec2,
    pub(crate) cell: f32,
    pub(crate) n: usize,
    pub(crate) heights: Vec<f32>,
    pub(crate) y: f32,
}

impl LaidGround {
    /// Its height at `(x, z)`, between its samples; none off it.
    pub(crate) fn height(&self, x: f32, z: f32) -> Option<f32> {
        let fx = (x - self.origin.x) / self.cell;
        let fz = (z - self.origin.y) / self.cell;
        if fx < 0.0 || fz < 0.0 {
            return None;
        }
        let (ix, iz) = (fx.floor() as usize, fz.floor() as usize);
        if ix + 1 >= self.n || iz + 1 >= self.n {
            return None;
        }
        let (tx, tz) = (fx - ix as f32, fz - iz as f32);
        let h = |i: usize, k: usize| self.heights[k * self.n + i];
        let a = h(ix, iz) + (h(ix + 1, iz) - h(ix, iz)) * tx;
        let b = h(ix, iz + 1) + (h(ix + 1, iz + 1) - h(ix, iz + 1)) * tx;
        Some(self.y + a + (b - a) * tz)
    }
}

/// Whether a part of the planner is on for planning drivers: `round` (turning round where it is
/// worth it) by default; `park` (backing into a gap at the kerb) only when named, as the owner
/// found the cabs' stops in the lane fine (D-201's eighth addition). `PLAY_PLAN_PARTS` names the
/// parts on (`park,round` both, `park` alone, or neither with `none`).
fn plan_part(part: &str) -> bool {
    match std::env::var("PLAY_PLAN_PARTS") {
        Ok(v) => v.split(',').any(|p| p.trim() == part),
        Err(_) => part == "round",
    }
}

/// Whether the whole-town driver holds its passing line and judges its way past on the path it will
/// drive (D-201's addition, cabpass); `PLAY_PASS_HOLD=0` passes as before, a measure.
fn pass_held() -> bool {
    std::env::var("PLAY_PASS_HOLD").map_or(true, |v| v != "0")
}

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
    /// Each edge's own speed (m/s; none: the driver's `cruise`), the highway's (D-148).
    pub(crate) speed: Vec<Option<f32>>,
    /// Its roads go up and down (the highway's banked corners and its bridge, D-148): a road is
    /// told from one over or under it by its height, and what stands ahead is judged against the
    /// ground under it, not the vehicle's own level.
    pub(crate) hilly: bool,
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
        // (a layout's streets, D-180: its plan's graph, the grid's crossings first, numbered as the
        // grid's, wherever its streets pass them, so the whole town's roads join where they did)
        if let Some(g) = &c.layout_graph {
            let lattice = r.nodes.len();
            let mut map: Vec<usize> = Vec::with_capacity(g.nodes.len());
            for p in &g.nodes {
                match (0..lattice).find(|&k| r.nodes[k].distance(*p) < 0.1) {
                    Some(k) => map.push(k),
                    None => {
                        r.nodes.push(*p);
                        map.push(r.nodes.len() - 1);
                    }
                }
            }
            for ([a, b], half) in &g.edges {
                let (a, b) = (map[*a], map[*b]);
                let (pa, pb) = (r.nodes[a], r.nodes[b]);
                // (a crossing of the grid's this street runs through: a node on it there)
                let mut on: Vec<(f32, usize)> = (0..lattice)
                    .filter(|&k| k != a && k != b)
                    .filter_map(|k| {
                        let d = pb - pa;
                        let t = (r.nodes[k] - pa).dot(d) / d.length_squared().max(1e-9);
                        ((0.0..1.0).contains(&t) && (pa + d * t).distance(r.nodes[k]) < 0.1)
                            .then_some((t, k))
                    })
                    .collect();
                on.sort_by(|x, y| x.0.total_cmp(&y.0));
                let mut prev = a;
                for (_, k) in on {
                    r.join(prev, k, *half);
                    prev = k;
                }
                r.join(prev, b, *half);
            }
            // (a crossing of the grid's that no street of the plan passes, where a place's block
            // stood before its site moved it, D-180's stage 4: it stands in at the plan's nearest
            // point, joined to it, so the whole town's joins by the grid's numbers still hold)
            for k in 0..lattice {
                if r.edges.iter().any(|e| e[0] == k || e[1] == k) {
                    continue;
                }
                let p = r.nodes[k];
                let near = (lattice..r.nodes.len())
                    .chain((0..lattice).filter(|&j| j != k))
                    .filter(|&j| r.edges.iter().any(|e| e[0] == j || e[1] == j))
                    .min_by(|&a, &b| r.nodes[a].distance(p).total_cmp(&r.nodes[b].distance(p)));
                if let Some(j) = near {
                    // (a metre off the plan's point toward where it was, so its join has a way)
                    let q = r.nodes[j];
                    r.nodes[k] = q + (p - q).normalize_or(Vec3::X) * 1.0;
                    r.join(k, j, city::STREET / 2.0);
                }
            }
            r.patrolled = r.nodes.len();
            return r;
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

    /// The whole town's roads (D-148): the town's streets (`town`, its nodes first, numbered as
    /// there), and on from them the streets' runs out to the highway where they meet it, the
    /// highway itself all round (its middle line, its banked corners and the north straight's
    /// bridge at their heights, `highway` m/s on it), Dock Road and the second street's run down
    /// to it, and the north district's two main streets up to the fence under the bridge with the
    /// cross street between them. Never the race track: its gates are not roads.
    pub(crate) fn whole(c: &city::City, highway: f32) -> Roads {
        use city::{HW_CORNER, HW_VERGE, HW_WIDTH, STREET};
        let mut r = Roads::town(c);
        // (the town's own: its crossings and its bent stretches' bends, D-180)
        let town_nodes = r.nodes.len();
        let town_edges = r.edges.len();
        r.hilly = true;
        let st = &c.streets;
        let n = st.len();
        if n != 4 {
            return r;
        }
        let at = |i: usize, j: usize| i * n + j;
        let half = STREET / 2.0;
        // the highway's middle line, round anticlockwise from the +x side as `city::ring` goes:
        // each side's straight (a node every 15 m or less, and where a street meets it), then its
        // corner in 7.5 degree steps; each node at the road's height there
        let h0 = c.half + HW_VERGE;
        let l = h0 + HW_WIDTH / 2.0;
        let sides = [
            (Vec3::X, Vec3::Z),
            (Vec3::Z, -Vec3::X),
            (-Vec3::X, -Vec3::Z),
            (-Vec3::Z, Vec3::X),
        ];
        // (where the streets meet each side: (side, place along it, the town's node))
        let mut joins: Vec<(usize, f32, usize)> = Vec::new();
        for (j, &z) in st.iter().enumerate() {
            // (the west side: all four; the east: the two north of the off-road ground)
            joins.push((2, -z, at(0, j)));
            if j >= 2 {
                joins.push((0, z, at(3, j)));
            }
        }
        // (the south side: the first and the third, past Dock Road)
        let dock = city::DOCK_ROAD.0;
        let mut dock_nodes = Vec::new();
        for i in [0usize, 1, 2] {
            let d = r.node(Vec3::new(st[i], 0.0, dock));
            r.join(at(i, 0), d, half);
            dock_nodes.push(d);
        }
        r.join(dock_nodes[0], dock_nodes[1], city::DOCK_ROAD.1 / 2.0);
        r.join(dock_nodes[1], dock_nodes[2], city::DOCK_ROAD.1 / 2.0);
        joins.push((3, st[0], dock_nodes[0]));
        joins.push((3, st[2], dock_nodes[2]));
        let ring_at = |p: Vec3| p.with_y(c.road_y(p));
        let mut ring: Vec<usize> = Vec::new();
        for (k, &(nrm, t)) in sides.iter().enumerate() {
            let mut stations: Vec<f32> = vec![-HW_CORNER];
            let mine: Vec<(f32, usize)> = joins
                .iter()
                .filter(|j| j.0 == k)
                .map(|j| (j.1, j.2))
                .collect();
            let mut marks: Vec<f32> = mine.iter().map(|m| m.0).collect();
            marks.push(HW_CORNER);
            marks.sort_by(f32::total_cmp);
            for &m in &marks {
                let from = *stations.last().unwrap();
                let parts = ((m - from) / 15.0).ceil().max(1.0) as usize;
                for q in 1..=parts {
                    stations.push(from + (m - from) * q as f32 / parts as f32);
                }
            }
            for &sv in &stations {
                let node = r.node(ring_at(nrm * l + t * sv));
                ring.push(node);
                if let Some(&(_, town)) = mine.iter().find(|m| (m.0 - sv).abs() < 1e-3) {
                    r.join(town, node, half);
                }
            }
            // its corner
            let centre = (nrm + t) * HW_CORNER;
            let rad = l - HW_CORNER;
            let a0 = k as f32 * std::f32::consts::FRAC_PI_2;
            for q in 1..12 {
                let b = a0 + std::f32::consts::FRAC_PI_2 * q as f32 / 12.0;
                ring.push(r.node(ring_at(centre + Vec3::new(b.cos(), 0.0, b.sin()) * rad)));
            }
        }
        for q in 0..ring.len() {
            let (a, b) = (ring[q], ring[(q + 1) % ring.len()]);
            r.join(a, b, HW_WIDTH / 2.0);
            *r.speed.last_mut().unwrap() = Some(highway);
        }
        // the north district: the two main streets on north to the fence under the bridge, the
        // cross street between them
        let cross = city::NORTH_CROSS;
        let mut cross_nodes = Vec::new();
        for i in [1usize, 2] {
            let m = r.node(Vec3::new(st[i], 0.0, cross));
            r.join(at(i, 3), m, half);
            let end = r.node(Vec3::new(st[i], 0.0, NORTH_END));
            r.join(m, end, half);
            cross_nodes.push(m);
        }
        r.join(cross_nodes[0], cross_nodes[1], half);
        // (a street's road is its middle 16 m: the sidewalks are the rest of its 22 m, raised; its
        // runs out of town and Dock Road keep their own)
        let road = STREET / 2.0 - city::SIDEWALK;
        for e in 0..r.edges.len() {
            let [a, b] = r.edges[e];
            let town = |k: usize| k < town_nodes || r.nodes[k].z > 0.0 && r.nodes[k].x.abs() < 50.0;
            // (a layout's wider street, its boulevard, or narrower, its lane, D-180: its road its
            // width less the sidewalks)
            if r.speed[e].is_none() && (r.half[e] >= half || e < town_edges) && town(a) && town(b) {
                r.half[e] = if r.half[e] == half {
                    road
                } else {
                    r.half[e] - city::SIDEWALK
                };
            }
        }
        r.patrolled = town_nodes;
        r
    }

    /// A carriageway from node `a` to node `b`, `half` m either side of its middle.
    pub(crate) fn join(&mut self, a: usize, b: usize, half: f32) {
        self.edges.push([a, b]);
        self.half.push(half);
        self.speed.push(None);
    }

    /// A node at `p` (its height the road's there): its index.
    pub(crate) fn node(&mut self, p: Vec3) -> usize {
        self.nodes.push(p);
        self.nodes.len() - 1
    }

    /// Whether `p` (a point on or over a road, a vehicle's middle) is at the height of edge `e`
    /// where it stands: always on roads that do not go up and down.
    fn level_with(&self, e: usize, p: Vec3) -> bool {
        if !self.hilly {
            return true;
        }
        let [a, b] = self.edges[e];
        let (pa, pb) = (self.nodes[a], self.nodes[b]);
        let d = (pb - pa).with_y(0.0);
        let t = ((p - pa).with_y(0.0).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let y = pa.y + (pb.y - pa.y) * t;
        (p.y - y).abs() < LEVEL
    }

    /// A road out from node `from` through `points` (each a node, joined in turn), `half` m
    /// either side of its middle: its last node.
    pub(crate) fn spur(&mut self, from: usize, points: &[Vec3], half: f32) -> usize {
        let mut at = from;
        for &p in points {
            // (at the height given: the trash trucks' are on the ground)
            self.nodes.push(p);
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
        self.route_not(from, to, &[])
    }

    /// `route`, never along an edge of `not` (from its first node to its second): a way that
    /// does not turn straight back to the node behind, nor come down the street a kerb stop is on
    /// to turn back at its far end (D-148).
    pub(crate) fn route_not(
        &self,
        from: usize,
        to: usize,
        not: &[[usize; 2]],
    ) -> Option<Vec<usize>> {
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
                if not.contains(&[u, w]) {
                    continue;
                }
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
            if along >= -h && along <= len + h && across.abs() <= h && self.level_with(e, p) {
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
            if !self.level_with(e, p) {
                continue;
            }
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

    /// The street a kerb stop at `at` stands beside, coming along it the way `way` points: its
    /// two ends, the one it comes from first (the nearest such middle, level with it).
    pub(crate) fn beside(&self, at: Vec3, way: Vec3) -> Option<(usize, usize)> {
        let way = way.with_y(0.0).normalize_or_zero();
        let mut best: Option<(f32, usize, usize)> = None;
        for (e, &[a, b]) in self.edges.iter().enumerate() {
            let (pa, pb) = (self.nodes[a], self.nodes[b]);
            let d = (pb - pa).with_y(0.0);
            let len = d.length();
            let u = d / len.max(1e-3);
            let any = way.length_squared() < 0.01;
            if (!any && u.dot(way).abs() < 0.9) || !self.level_with(e, at + Vec3::Y * 0.8) {
                continue;
            }
            let rel = (at - pa).with_y(0.0);
            let (along, across) = (rel.dot(u), rel.dot(right_of(u)).abs());
            if along < 0.0 || along > len || across > self.half[e] {
                continue;
            }
            let (a, b) = if any || u.dot(way) > 0.0 {
                (a, b)
            } else {
                (b, a)
            };
            if best.is_none_or(|(c, _, _)| across < c) {
                best = Some((across, a, b));
            }
        }
        best.map(|(_, a, b)| (a, b))
    }

    /// The nearest node to `p`.
    pub(crate) fn nearest(&self, p: Vec3) -> usize {
        (0..self.nodes.len())
            .min_by(|&a, &b| {
                // (on hilly roads a node over or under it counts far off)
                let d = |n: usize| {
                    let up = if self.hilly && (self.nodes[n].y - p.y).abs() >= LEVEL {
                        1000.0
                    } else {
                        0.0
                    };
                    self.nodes[n].with_y(0.0).distance(p.with_y(0.0)) + up
                };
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
            } else if d1.dot(d2).abs() > 1e-3 {
                // (a turn not square, the highway's bends: where the two lanes cross, the mitre;
                // square, as below to the digit)
                out.push(p + (right_of(d1) + right_of(d2)) * (keep / (1.0 + d1.dot(d2))));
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

/// A line for a long rig (a tow truck with a car on its lift, D-147) at its corners of more than 30
/// degrees with room on both sides, begun early on the chord: a turn toward the kerb (right,
/// keeping right) from its lane `into` m short of where the lanes cross onto the new street's lane
/// `into` m along it; a turn across the street half as far again each way, onto the new street
/// `out` m left of its lane. Turned on the lanes' crossing, the rig cut a corner's kerb and the post
/// on it with its car, ran on over the far kerb, and with its nose swung out met the cars parked at
/// the new street's kerb; swung over the new street's middle on a turn toward the kerb, it met
/// those parked on its far side.
pub(crate) fn widen(points: &[Vec3], out: f32, into: f32) -> Vec<Vec3> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut line = vec![points[0]];
    for k in 1..points.len() - 1 {
        let (a, c, b) = (points[k - 1], points[k], points[k + 1]);
        let d1 = (c - a).with_y(0.0).normalize_or_zero();
        let d2 = (b - c).with_y(0.0).normalize_or_zero();
        let room = (c - a)
            .with_y(0.0)
            .length()
            .min((b - c).with_y(0.0).length());
        if d1.dot(d2) > 0.866 || room < into * 3.0 {
            line.push(c);
            continue;
        }
        // (a turn toward the kerb `into` m each way onto its lane, one across the street half as
        // far again and `out` m left of the lane: each lands where the rig swinging wide ends up
        // in the lane)
        let (r, off) = if d2.dot(right_of(d1)) > 0.0 {
            (into, 0.0)
        } else {
            (into * 1.5, out)
        };
        line.push(c - d1 * r);
        line.push(c + d2 * r - right_of(d2) * off);
    }
    line.push(points[points.len() - 1]);
    line
}

/// The way to the right of `u` on the ground (+X is a vehicle's left facing +Z).
pub(crate) fn right_of(u: Vec3) -> Vec3 {
    Vec3::new(-u.z, 0.0, u.x)
}

/// The point `reach` m on along `path` from the nearest to `q` of its segments from `seg` a few on
/// (D-202's addition: a truck's sweep's aim, as its pursuit's).
fn line_ahead(path: &[Vec3], seg: usize, q: Vec3, reach: f32) -> Vec3 {
    if path.len() < 2 {
        return q;
    }
    let last = path.len() - 1;
    let first = seg.min(last - 1);
    let (mut best, mut k, mut t) = (f32::INFINITY, first, 0.0);
    for j in first..(seg + 6).min(last) {
        let (a, b) = (path[j].with_y(0.0), path[j + 1].with_y(0.0));
        let ab = b - a;
        let tt = ((q - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let dd = (a + ab * tt).distance(q);
        if dd < best {
            (best, k, t) = (dd, j, tt * ab.length());
        }
    }
    let mut s = reach;
    loop {
        let (a, b) = (path[k].with_y(0.0), path[k + 1].with_y(0.0));
        let l = (b - a).length();
        if t + s <= l || k + 1 >= last {
            return a + (b - a).normalize_or_zero() * (t + s);
        }
        s -= l - t;
        t = 0.0;
        k += 1;
    }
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
    /// To a kerb: along the roads to the street `at` stands beside, coming along it the way
    /// `way` points (so its kerb is on the right), out of its lane to the kerb and stopping at
    /// `at` (a cab's stops and ranks, D-148).
    Stop { at: Vec3, way: Vec3 },
    /// Turn round in the road where it stands, as many points as the road's width needs, then
    /// on to `then` (D-201, phase 3: `manoeuvre.rs`).
    Round { then: Box<Goal> },
    /// Stop at the kerb at `at`, coming the way `way` points, backing in between the cars parked
    /// there (D-201, phase 3: `manoeuvre.rs`).
    Park { at: Vec3, way: Vec3 },
}

/// What is in a driver's way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum What {
    /// (never seen since D-148's addition: it drives through players and creatures)
    #[allow(dead_code)]
    Player,
    #[allow(dead_code)]
    Creature,
    Dead,
    Vehicle,
    Thing,
}

/// How a planning driver's line goes back the way it came (`Driver::turns_back_here`): its goal
/// behind it, a turn back at a node well ahead, or at a dead end ahead (the street's half width).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TurnBack {
    Behind,
    Ahead,
    DeadEnd(f32),
}

/// The nearest thing in the way: how far beyond the bumper (m), what, whether it moves, where.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ahead {
    pub(crate) dist: f32,
    pub(crate) what: What,
    pub(crate) moving: bool,
    pub(crate) at: Vec3,
    /// The body it is (a vehicle's chassis, a solid, the dead's part), when known: what a working
    /// truck pulls on past (D-202's addition).
    pub(crate) body: Option<BodyId>,
}

/// The whole-town driver's passing line, held while it passes (D-201's addition, cabpass): a point
/// on it and the way along it, the side of it away from what it passes (+1 right, −1 left), and
/// how far along that way what it passes ends (m, a dot with `u` from the origin).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hold {
    at: Vec3,
    u: Vec3,
    away: f32,
    end: f32,
}

impl Hold {
    /// `p` (an aim) moved out onto the passing line if it lies nearer what it passes than the line.
    fn clamp(&self, p: Vec3) -> Vec3 {
        let side = right_of(self.u);
        let lat = (p - self.at).with_y(0.0).dot(side);
        if lat * self.away < 0.0 {
            p - side * lat
        } else {
            p
        }
    }

    /// How far (m) `q` lies off the passing line, across it.
    fn off(&self, q: Vec3) -> f32 {
        (q - self.at).with_y(0.0).dot(right_of(self.u)).abs()
    }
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
    pass_limit: f32,
    passing: Option<Vec3>,
    /// The whole-town driver's passing line, held until its tail is past what it passes (D-201's
    /// addition, cabpass).
    hold: Option<Hold>,
    /// A working truck pulling straight on before its turn (D-202's addition): from where, along
    /// what, how far (m).
    pull_on: Option<(Vec3, Vec3, f32)>,
    /// What it pulled on past and where along its line it was then: its sweep found its turn clear
    /// of it, so its look looks past it until `PULL_PAST` m on; and whether what blocks it now is
    /// what its sweep met (no way past to the side tried: it pulls on).
    pull_past: Vec<(BodyId, f32)>,
    swept_block: bool,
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
    /// The whole-town driver's ways (D-148), all off for the trash trucks': the speed its
    /// `Roads` give each edge (up to `top`, m/s), slowing for a long bend as for a corner, its own
    /// corner speeds, looking up to `look_most` m ahead, and on hilly roads judging what is ahead
    /// against the ground under it.
    pub(crate) whole: bool,
    pub(crate) top: f32,
    pub(crate) corner: [(f32, f32); 2],
    pub(crate) look_most: f32,
    /// Each stretch of its line's speed (m/s), as its roads have it (empty: its cruise).
    seg_speed: Vec<f32>,
    /// Stopping at a kerb either way along a street, how far in from the kerb its middle stops
    /// (m).
    pub(crate) kerb_in: f32,
    /// How far short of a kerb stop its line ends (m): its rear axle, which follows the line, is
    /// that far behind its middle, less where it stops short of its line's end.
    pub(crate) stop_short: f32,
    /// Streets it found blocked (an edge, and the tick it may try it again): the whole-town
    /// driver, stopped behind what stays and finding no way past, goes round another way.
    pub(crate) avoid: Vec<(usize, u64)>,
    /// Backing out of a blocked street to the junction behind it: the goal it goes on to then.
    after_back: Option<Goal>,
    /// Whether the whole-town driver backs out of a street it finds blocked (a tow truck with a
    /// car on its lift does not: it waits five times as long for a way past, then turns round where
    /// it stands, D-147).
    pub(crate) back_out: bool,
    /// Corners of its kerb stops' and points' lines taken late and wide, for a long rig (`widen`'s
    /// out and in, m; a tow truck's, D-147).
    pub(crate) wide: Option<(f32, f32)>,
    /// How far short of what stays it stops (m), and how far on past it the way past must be clear
    /// (m), when not the driver's own (a tow truck's, D-147: the whole-town driver's 9 and 25 m held
    /// it behind cars parked at the far kerb and by corners for minutes).
    pub(crate) gap: Option<f32>,
    pub(crate) pass_far: Option<f32>,
    /// The tick it planned at (avoided streets lapse by it).
    pub(crate) now: u64,
    /// A planned manoeuvre under way (`Goal::Round`, `Goal::Park`, D-201's phase 3), the line in
    /// to a kerb stop's start, the heading a turn round turns to, and whether it has turned round.
    pub(crate) man: crate::manoeuvre::Run,
    pub(crate) approach: Option<Vec<Vec3>>,
    pub(crate) round_back: Option<f32>,
    pub(crate) after_round: bool,
    pub(crate) park_road: Option<crate::manoeuvre::Road>,
    /// The planner in the game's driving (D-201's phase 3, the cabs'): a kerb stop with cars at
    /// the kerb backed into its gap, turning round where it must turn back, where it is stuck, and
    /// where its lane is blocked with no way past. Off, it drives as before.
    pub(crate) plans: bool,
    /// A kerb stop (`Goal::Park`): whether there are cars about its spot to back in between (none:
    /// it drives in as to a `Goal::Stop`); decided as it starts.
    pub(crate) park_gap: Option<bool>,
    /// A kerb stop backed into a gap: begun once it is on the spot's street within `PARK_NEAR` m
    /// short of it (till then it drives there as to any kerb stop).
    pub(crate) park_close: bool,
    /// Turns round taken since its goal was set (one is enough: then it drives as before), and
    /// the goal it last turned round for (never twice for the same one).
    pub(crate) rounds: u32,
    pub(crate) rounded: Option<Goal>,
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
            pass_limit: 0.0,
            passing: None,
            hold: None,
            pull_on: None,
            pull_past: Vec::new(),
            swept_block: false,
            ahead: None,
            looked: None,
            blocked: 0.0,
            stopped: 0.0,
            stuck: 0.0,
            arrived: false,
            left: 0.0,
            whole: false,
            top: cruise,
            corner: CORNER,
            look_most: 30.0,
            seg_speed: Vec::new(),
            kerb_in: 1.5,
            stop_short: 0.0,
            avoid: Vec::new(),
            after_back: None,
            back_out: true,
            wide: None,
            gap: None,
            pass_far: None,
            now: 0,
            man: Default::default(),
            approach: None,
            round_back: None,
            after_round: false,
            park_road: None,
            plans: false,
            park_gap: None,
            park_close: false,
            rounds: 0,
            rounded: None,
        }
    }

    /// A driver for the whole town (D-148): `cruise` on the streets, up to `top` where its roads
    /// allow more (the highway), `corner` its corner speeds.
    pub(crate) fn whole(
        goal: Goal,
        cruise: f32,
        top: f32,
        keep: f32,
        corner: [(f32, f32); 2],
        seed: u32,
    ) -> Driver {
        Driver {
            whole: true,
            top,
            corner,
            look_most: 60.0,
            back: 2.5,
            ..Driver::new(goal, cruise, keep, seed)
        }
    }

    /// A new goal, planned afresh from where it stands.
    pub(crate) fn set(&mut self, goal: Goal) {
        // (turning round to go on to this very goal: it goes on turning)
        if let Goal::Round { then } = &self.goal
            && **then == goal
        {
            return;
        }
        if goal != self.goal {
            self.man = Default::default();
            self.approach = None;
            self.park_gap = None;
            self.park_close = false;
            // (a goal of its own, not the one it turns round to go on to)
            if !matches!(goal, Goal::Round { .. }) {
                self.rounds = 0;
            }
        }
        // (backing out of a blocked street: the goal it goes on to once out is kept; another
        // goal ends the backing)
        if let Some(after) = &self.after_back {
            if *after == goal {
                return;
            }
            self.after_back = None;
        }
        if self.goal != goal {
            self.goal = goal;
            self.planned = None;
            self.arrived = false;
            self.stuck = 0.0;
            self.offset = 0.0;
            self.hold = None;
            self.pull_on = None;
            self.pull_past.clear();
        }
    }

    /// A turn round over (done, or given up): on to the goal it turned round for, its turns round
    /// counted on. (`set` itself keeps a turn round when given that goal, as a cab gives its goal
    /// again every tick, so it never ended one: the cab stood in `Goal::Round` with no moves.)
    pub(crate) fn end_round(&mut self) {
        if let Goal::Round { then } = self.goal.clone() {
            let rounds = self.rounds;
            self.goal = Goal::Halt;
            self.set(*then);
            self.rounds = rounds;
        }
    }

    /// Planned afresh at the next tick (the vehicle was driven by someone, or moved).
    /// How far it would drive to `goal` from `p` facing `f` (m, along the lane it would plan, as
    /// it plans: a kerb stop come at with the kerb on its right, never turning back short), its
    /// own plan left as it is (D-168's additions: which dozing cab is nearest by road).
    pub(crate) fn way_to(&self, roads: &Roads, p: Vec3, f: Vec3, goal: Goal) -> f32 {
        let mut d = self.clone();
        d.goal = goal;
        d.plan(roads, p, f);
        let mut at = p.with_y(0.0);
        let mut all = 0.0;
        for q in &d.path {
            all += q.with_y(0.0).distance(at);
            at = q.with_y(0.0);
        }
        all
    }

    pub(crate) fn replan(&mut self) {
        self.planned = None;
        self.arrived = false;
        self.offset = 0.0;
        self.looked = None;
    }

    /// Backs along `points` first, then goes on to the goal it has (nothing if it is already
    /// backing out of somewhere).
    pub(crate) fn back_off(&mut self, points: Vec<Vec3>) {
        if self.after_back.is_some() {
            return;
        }
        self.after_back = Some(self.goal.clone());
        self.goal = Goal::Follow {
            points,
            reverse: true,
        };
        self.planned = None;
        self.arrived = false;
    }

    /// Whether it is backing out of somewhere (`back_off`, or a blocked street).
    pub(crate) fn backing(&self) -> bool {
        self.after_back.is_some()
    }

    /// Gives up backing (blocked behind it too): on to its goal from where it is.
    pub(crate) fn stop_backing(&mut self) {
        if let Some(goal) = self.after_back.take() {
            self.goal = goal;
            self.planned = None;
            self.blocked = 0.0;
        }
    }

    /// How long it has waited behind what is in its way (s).
    pub(crate) fn blocked(&self) -> f32 {
        self.blocked
    }

    /// How far right of its line it is passing something (m; 0 not passing), and the streets it
    /// leaves alone now (for a trace).
    pub(crate) fn passing(&self) -> (f32, usize) {
        (self.offset, self.avoid.len())
    }

    /// The line it follows now.
    pub(crate) fn path(&self) -> &[Vec3] {
        &self.path
    }

    /// How long its line would be for `goal` from its rear axle at `p` heading `f` (m), planned
    /// on a copy (to choose between two goals, D-147).
    pub(crate) fn line_len(&self, roads: &Roads, goal: Goal, p: Vec3, f: Vec3) -> f32 {
        let mut d = self.clone();
        d.after_back = None;
        d.goal = goal;
        d.plan(roads, p, f);
        d.path
            .windows(2)
            .map(|w| (w[1] - w[0]).with_y(0.0).length())
            .sum()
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

    /// Whether its line (from `pos`, facing `f`) goes back the way it came where turning round
    /// here is better: it runs back the way it faces from the start (the goal behind it, as in a
    /// dead end), or turns straight back at a node `TURN_BACK_FAR` or more ahead (the road
    /// driver's loop round it there). A loop round a block (right, right: back up the next street)
    /// is not a turn back, nor a line whose first stretch runs back to the node behind and then on
    /// (as a kerb stop's next ride begins), nor a turn back at the next junction near by, where the
    /// loop is quicker than turning round in the street, unless that node is a dead end (no
    /// loop round it there at all).
    pub(crate) fn turns_back_here(&self, roads: &Roads, pos: Vec3, f: Vec3) -> Option<TurnBack> {
        let n = self.path.len();
        let way = |k: usize| {
            (self.path[k + 1] - self.path[k])
                .with_y(0.0)
                .normalize_or_zero()
        };
        let first = self.seg;
        if first + 1 >= n {
            return None;
        }
        let u0 = way(first);
        if let Some(h) = self.dead_end_ahead(roads, pos, f) {
            return Some(TurnBack::DeadEnd(h));
        }
        // (its line starts back the way it faces and goes on back: the goal is behind it)
        if u0.dot(f) < -0.3 {
            // (the next stretch of any length: a line's last points can stand on each other)
            let next = ((first + 1)..(n - 1))
                .find(|&k| (self.path[k + 1] - self.path[k]).with_y(0.0).length() > 1.0);
            return next
                .is_none_or(|k| way(k).dot(f) < -0.3)
                .then_some(TurnBack::Behind);
        }
        // (the stretch it is on against the next three: a turn back is out a little, across, back,
        // all within a road's width or two of its line)
        let o = self.path[first].with_y(0.0);
        let side = right_of(u0);
        ((first + 1)..(first + 4).min(n - 1))
            .any(|k| {
                let at = self.path[k].with_y(0.0);
                u0.dot(way(k)) < -0.5
                    && (at - o).dot(side).abs() < 15.0
                    && (at - pos.with_y(0.0)).dot(u0) >= TURN_BACK_FAR
            })
            .then_some(TurnBack::Ahead)
    }

    /// Where its route turns back at a dead end ahead of it within 80 m: the half width of the
    /// street into it (m).
    pub(crate) fn dead_end_ahead(&self, roads: &Roads, pos: Vec3, f: Vec3) -> Option<f32> {
        self.nodes.windows(3).find_map(|w| {
            let ahead = (roads.nodes[w[1]] - pos).with_y(0.0);
            let into = roads
                .edges
                .iter()
                .position(|e| *e == [w[0], w[1]] || *e == [w[1], w[0]])?;
            (w[0] == w[2]
                && roads.next_to(w[1]).len() <= 1
                && ahead.dot(f) > 0.0
                && ahead.length() < 80.0)
                .then_some(roads.half[into])
        })
    }

    /// Plans its line from `p` heading `f` for its goal.
    fn plan(&mut self, roads: &Roads, p: Vec3, f: Vec3) {
        self.seg = 0;
        self.offset = 0.0;
        self.arrived = false;
        // (a kerb stop with nobody parked about its spot: driven in as a `Goal::Stop`)
        let goal = match self.goal.clone() {
            Goal::Park { at, way } if !(self.park_gap == Some(true) && self.park_close) => {
                Goal::Stop { at, way }
            }
            g => g,
        };
        match goal {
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
            // (planned by `manoeuvre.rs` when it starts, not as a line)
            Goal::Round { .. } | Goal::Park { .. } => {
                self.nodes.clear();
                self.path.clear();
            }
            Goal::Stop { at, way } => {
                let s = roads.start(p, f);
                let behind = roads
                    .next_to(s)
                    .into_iter()
                    .min_by(|&a, &b| {
                        let d = |n: usize| (roads.nodes[n] - p).with_y(0.0).dot(f);
                        d(a).total_cmp(&d(b))
                    })
                    .unwrap_or(s);
                // (streets found blocked, both ways: and on one, turned back along it)
                let now = self.now;
                self.avoid.retain(|&(_, until)| until > now);
                let mut banned: Vec<[usize; 2]> = Vec::new();
                for &(e, _) in &self.avoid {
                    let [a, b] = roads.edges[e];
                    banned.push([a, b]);
                    banned.push([b, a]);
                }
                let back = banned.contains(&[behind, s]);
                let (s, behind) = if back { (behind, s) } else { (s, behind) };
                // (either way along the street when no way is given: the shorter, its kerb on
                // the right as it comes)
                let ways: Vec<Vec3> = if way.length_squared() > 0.01 {
                    vec![way]
                } else {
                    let Some((a, b)) = roads.beside(at, Vec3::ZERO) else {
                        self.nodes.clear();
                        self.path.clear();
                        self.planned = Some(self.goal.clone());
                        return;
                    };
                    let u = (roads.nodes[b] - roads.nodes[a]).with_y(0.0);
                    vec![u, -u]
                };
                let mut best: Option<(f32, usize, usize, Vec<usize>, Vec3)> = None;
                for w in ways {
                    let Some((a, b)) = roads.beside(at, w) else {
                        continue;
                    };
                    let (pa, pb) = (roads.nodes[a], roads.nodes[b]);
                    let u = (pb - pa).with_y(0.0).normalize_or_zero();
                    let along = (at - pa).with_y(0.0).dot(u);
                    let here = roads.on_road(p).map(|(e, _, _)| roads.edges[e]);
                    let mine = here == Some([a, b]) || here == Some([b, a]);
                    let short = (p - pa).with_y(0.0).dot(u) < along - 12.0;
                    let (cost, nodes) = if mine && short && f.dot(u) > 0.5 {
                        (along - (p - pa).with_y(0.0).dot(u), vec![a, b])
                    } else {
                        // (not down the street itself to turn back at its far end, if there is
                        // another way)
                        // (nor straight back the way it came, if there is another way)
                        let with = |extra: &[[usize; 2]]| {
                            let mut v = banned.clone();
                            v.extend_from_slice(extra);
                            v
                        };
                        let mut n = roads
                            .route_not(s, a, &with(&[[b, a], [s, behind]]))
                            .or_else(|| roads.route_not(s, a, &with(&[[s, behind]])))
                            .or_else(|| roads.route_not(s, a, &with(&[[b, a]])))
                            .or_else(|| roads.route_not(s, a, &banned))
                            .or_else(|| roads.route(s, a))
                            .unwrap_or(vec![s]);
                        if !back && behind != s && n.first() == Some(&s) {
                            n.insert(0, behind);
                        }
                        let mut c = (roads.nodes[n[0]] - p).with_y(0.0).length() + along;
                        for k in 1..n.len() {
                            c += roads.nodes[n[k - 1]].distance(roads.nodes[n[k]]);
                        }
                        // (a turn back costs as much as going round a block)
                        for k in 1..n.len().saturating_sub(1) {
                            if n[k - 1] == n[k + 1] {
                                c += U_TURN;
                            }
                        }
                        n.push(b);
                        (c, n)
                    };
                    if best.as_ref().is_none_or(|bb| cost < bb.0) {
                        best = Some((cost, a, b, nodes, u));
                    }
                }
                let Some((_, a, b, nodes, u)) = best else {
                    self.nodes.clear();
                    self.path.clear();
                    self.planned = Some(self.goal.clone());
                    return;
                };
                let (pa, pb) = (roads.nodes[a], roads.nodes[b]);
                let along = (at - pa).with_y(0.0).dot(u);
                let e = roads
                    .edges
                    .iter()
                    .position(|x| *x == [a, b] || *x == [b, a])
                    .unwrap_or(0);
                let kerb = if way.length_squared() > 0.01 {
                    (at - pa).with_y(0.0).dot(right_of(u))
                } else {
                    roads.half[e] - self.kerb_in
                };
                let on = |t: f32, off: f32| {
                    let y = pa.y + (pb.y - pa.y) * (t / pa.distance(pb).max(1e-3)).clamp(0.0, 1.0);
                    (pa + u * t + right_of(u) * off).with_y(y)
                };
                let mut path = if nodes.len() == 2 {
                    vec![on(0.0, self.keep)]
                } else {
                    let mut l = roads.lane(&nodes, self.keep);
                    l.pop();
                    l
                };
                self.nodes = nodes;
                // (out of its lane to the kerb over the last stretch, along the kerb to the stop)
                if along - 26.0 > 2.0 {
                    path.push(on(along - 26.0, self.keep));
                }
                path.push(on((along - 8.0).max(0.5), kerb));
                // (its rear axle follows the line: it ends that far short, the middle at the stop)
                path.push(on(along - self.stop_short, kerb));
                // (from where it stands when its line's first stretch is far off, as it is turned
                // back in a blocked street: far off its line it would only plan again)
                let off_line = path.len() >= 2 && {
                    let (a0, b0) = (path[0].with_y(0.0), path[1].with_y(0.0));
                    let ab = b0 - a0;
                    let t = ((p.with_y(0.0) - a0).dot(ab) / ab.length_squared().max(1e-6))
                        .clamp(0.0, 1.0);
                    (a0 + ab * t).distance(p.with_y(0.0)) > START_FAR
                };
                if off_line {
                    let y = path[0].y;
                    path.insert(0, p.with_y(y));
                }
                self.path = path;
            }
        }
        if let Some((out, into)) = self.wide
            && matches!(
                self.goal,
                Goal::To(_) | Goal::Stop { .. } | Goal::Park { .. }
            )
        {
            self.path = widen(&self.path, out, into);
        }
        if self.whole {
            self.seg_speed = self.speeds(roads);
        }
        self.planned = Some(self.goal.clone());
    }

    /// Each stretch of its line's speed: its road's (up to `top`), else its cruise.
    fn speeds(&self, roads: &Roads) -> Vec<f32> {
        (0..self.path.len().saturating_sub(1))
            .map(|k| {
                let mid = (self.path[k] + self.path[k + 1]) / 2.0 + Vec3::Y * 0.8;
                roads
                    .on_road(mid)
                    .and_then(|(e, _, _)| roads.speed[e])
                    .map_or(self.cruise, |v| v.min(self.top))
            })
            .collect()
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
        // (a planned manoeuvre drives itself, D-201's phase 3)
        if let Goal::Park { at, way } = d.goal.clone()
            && d.park_gap.is_none()
        {
            // (a driver that does not plan drives every kerb stop in, as before)
            d.park_gap = Some(d.plans && plan_part("park") && self.kerb_has_cars(slot, at, way));
        }
        // (backed into its gap only once close, on the spot's street and short of it)
        if let Goal::Park { at, way } = d.goal.clone()
            && d.park_gap == Some(true)
            && !d.park_close
            && let Some((pos, _)) = pose(&self.world, self.vehs[slot].built.chassis)
        {
            let to = (at - pos).with_y(0.0);
            let u = way.with_y(0.0).normalize_or_zero();
            let same =
                roads.on_road(pos).map(|(e, _, _)| e) == roads.on_road(at).map(|(e, _, _)| e);
            if same && to.dot(u) > 0.0 && to.dot(u) < PARK_NEAR && to.length() < PARK_NEAR + 5.0 {
                d.park_close = true;
            }
        }
        if matches!(d.goal, Goal::Round { .. })
            || (matches!(d.goal, Goal::Park { .. }) && d.park_gap == Some(true) && d.park_close)
        {
            d.now = self.tick;
            return self.manoeuvre(slot, d, roads);
        }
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
        d.now = self.tick;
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
                if d.whole {
                    d.seg_speed = d.speeds(roads);
                }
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
        // (a long rig, its corners laid out for it, back into its lane before a corner once its
        // middle is past what it passed: passing still, it took the corner from the other lane, its offset carried round onto the new
        // street's other side, and met what stood there)
        if d.wide.is_some()
            && d.offset != 0.0
            && d.passing
                .is_some_and(|q| (pos - q).with_y(0.0).dot(f) > (hi.z - lo.z) * 0.5)
        {
            let mut s = seg_len(seg) * (1.0 - at_t);
            let mut k = seg;
            while k + 2 < d.path.len() && s < CORNER_NEAR {
                let u1 = (d.path[k + 1] - d.path[k]).with_y(0.0).normalize_or_zero();
                let u2 = (d.path[k + 2] - d.path[k + 1])
                    .with_y(0.0)
                    .normalize_or_zero();
                if u1.dot(u2) < 0.866 {
                    d.offset = 0.0;
                    d.passing = None;
                    d.hold = None;
                    break;
                }
                k += 1;
                s += seg_len(k);
            }
        }
        // (the whole-town driver holds its passing line till its tail is past the end of what it
        // passes, D-201's addition: a kerb stop just beyond drew its line back toward its kerb, and
        // its aim with it, before it was by)
        let tail = |u: Vec3| {
            [lo.x, hi.x]
                .iter()
                .map(|&x| (pos + rot * Vec3::new(x, 0.0, lo.z)).with_y(0.0).dot(u))
                .fold(f32::MAX, f32::min)
        };
        let held = d.offset != 0.0 && d.hold.is_some_and(|h| tail(h.u) < h.end + HOLD_CLEAR);
        if !held {
            d.hold = None;
        }
        if d.offset != 0.0 && done_dist > d.pass_to && !held {
            // (the whole-town driver back into its lane only once it is clear a little way on: a
            // row of cars parked in it is passed as one)
            let lane_from = pos + f * hi.z - right_of(u_aim) * d.offset;
            let blocked_on = if d.whole {
                self.look_ahead_on(
                    slot,
                    lane_from,
                    u_aim,
                    LANE_CLEAR,
                    half_w + 0.3,
                    &d.ignore,
                    true,
                    None,
                    roads.hilly,
                    hi.y,
                )
                .filter(|b| !b.moving)
            } else {
                None
            };
            if let Some(b) = blocked_on
                && done_dist < d.pass_limit
            {
                d.pass_to = done_dist + 2.0;
                // (its passing line held past the end of the next one too)
                d.hold = pass_held().then(|| Hold {
                    at: lane_from + right_of(u_aim) * d.offset,
                    u: u_aim,
                    away: d.offset.signum(),
                    end: self.far_end(b, u_aim),
                });
            } else {
                d.offset = 0.0;
                d.passing = None;
                d.hold = None;
            }
        }
        aim += right_of(u_aim) * d.offset;
        if d.offset != 0.0
            && let Some(h) = d.hold
        {
            aim = h.clamp(aim);
        }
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
        // (the whole-town driver: each stretch at its road's speed, slowing ahead of a slower one)
        if d.whole && !reverse && !d.seg_speed.is_empty() {
            want = d.seg_speed.get(seg).copied().unwrap_or(d.cruise);
            let mut s = seg_len(seg) * (1.0 - at_t);
            for k in seg + 1..d.seg_speed.len().min(d.path.len() - 1) {
                want = want.min((d.seg_speed[k].powi(2) + 2.0 * EASE * s).sqrt());
                s += seg_len(k);
                if s > LOOK_FAR {
                    break;
                }
            }
        }
        if !reverse {
            let mut s = 0.0;
            let mut k = seg;
            let mut from_t = at_t;
            let far = if d.whole { LOOK_FAR } else { 40.0 };
            while k + 2 < d.path.len() && s < far {
                s += seg_len(k) * (1.0 - from_t);
                from_t = 0.0;
                let u1 = (d.path[k + 1] - d.path[k]).with_y(0.0).normalize_or_zero();
                let u2 = (d.path[k + 2] - d.path[k + 1])
                    .with_y(0.0)
                    .normalize_or_zero();
                let turn = u1.dot(u2).clamp(-1.0, 1.0).acos().to_degrees();
                for (deg, most) in d.corner {
                    if turn > deg {
                        want = want.min((most * most + 2.0 * EASE * s).sqrt());
                        break;
                    }
                }
                // (a long bend in short turns, the highway's corners: as fast as its radius lets it)
                if d.whole && turn > 1.0 && turn <= d.corner[1].0 {
                    let l1 = seg_len(k);
                    let l2 = seg_len(k + 1);
                    let r = 0.5 * (l1 + l2) / turn.to_radians();
                    let most = (BEND_PULL * r).sqrt();
                    want = want.min((most * most + 2.0 * EASE * s).sqrt());
                }
                k += 1;
            }
        }
        if finite {
            want = want.min((2.0 * EASE * (left - 0.3).max(0.0)).sqrt());
        }
        // what is in its way, from its bumper (its back, backing up), looked for every so often
        let bumper = pos + way * if reverse { -lo.z } else { hi.z };
        let len = (speed * speed / (2.0 * BRAKE) + 10.0).clamp(8.0, d.look_most);
        let fresh = d.looked.is_none_or(|(t, _)| self.tick >= t + LOOK_EVERY);
        if fresh {
            // (along the line it follows when it is given one, so merging onto a line beside a
            // kerb it does not look across the kerb; round the streets toward where it steers)
            // (a long rig on its own corners too: across its chord over a junction it looked at the
            // cars parked on the new street's far side)
            let look_way = if (matches!(d.goal, Goal::Follow { .. }) || d.wide.is_some())
                && u_aim.length_squared() > 0.5
            {
                u_aim
            } else if to.length_squared() > 0.5 {
                to
            } else {
                way
            };
            let mut past = d.ignore.clone();
            past.extend(d.pull_past.iter().map(|p| p.0));
            d.ahead = self.look_ahead_on(
                slot,
                bumper,
                look_way,
                len,
                half_w + 0.4,
                &past,
                !d.through_dead,
                d.passing,
                d.whole && roads.hilly,
                hi.y,
            );
            // (a working truck turning hard and slow minds what its own sweep through the turn
            // meets, D-202's addition: from beside a car parked on the corner its inner side cut in
            // over the car, its back swung out over it, short of where its look from the bumper
            // begins)
            d.swept_block = false;
            if d.ahead.is_none_or(|a| a.dist > 0.0)
                && !reverse
                && !d.whole
                && pulls_on(self.vehs[slot].model)
                && speed.abs() < PULL_SLOW
                && look_way.dot(way) < PULL_TURN.to_radians().cos()
                && let Err((b, at)) = self.swept(slot, d, seg, r_axle, way, 0.0, &past)
            {
                d.ahead = Some(Ahead {
                    dist: 0.0,
                    what: What::Vehicle,
                    moving: false,
                    at,
                    body: Some(b),
                });
                d.swept_block = true;
            }
            // (the whole-town driver minds only what stands on its line ahead, as wide as it is:
            // just round a corner, its nose still out over the street's middle, a tow truck's look
            // fell on a car abandoned in the other lane, and it stood behind it for good)
            if d.whole
                && let Some(a) = d.ahead
                && a.what != What::Player
            {
                let q = a.at.with_y(0.0);
                let mut near = f32::INFINITY;
                for k in seg..(seg + 6).min(d.path.len().saturating_sub(1)) {
                    let (p0, p1) = (d.path[k].with_y(0.0), d.path[k + 1].with_y(0.0));
                    let ab = p1 - p0;
                    let u = ab.normalize_or_zero();
                    let t = ((q - p0).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                    let on = p0 + ab * t + right_of(u) * d.offset;
                    near = near.min(on.distance(q));
                }
                // (and its passing line, while it holds it)
                if d.offset != 0.0
                    && let Some(h) = d.hold
                {
                    near = near.min(h.off(q));
                }
                if near > half_w + OFF_LINE {
                    d.ahead = None;
                }
            }
            d.looked = Some((self.tick, pos));
        } else if let (Some(a), Some((_, from))) = (d.ahead.as_mut(), d.looked) {
            a.dist -= (pos - from).with_y(0.0).length();
            d.looked = Some((d.looked.unwrap().0, pos));
        }
        if let Some(a) = d.ahead {
            // (the whole-town driver further back, room to steer round what stays)
            let gap = if matches!(a.what, What::Player | What::Creature) {
                GAP_FLESH
            } else if let Some(g) = d.gap {
                g
            } else if d.whole {
                GAP_WHOLE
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
            // (the whole-town driver judges its way past from its line, not its heading: just
            // round a corner, still turning, a tow truck looked along its nose at the car it was to
            // pass, found every way past blocked and stood there)
            let (pass_f, pass_at) = if d.whole && seg + 1 < d.path.len() {
                let (a0, b0) = (d.path[seg], d.path[seg + 1]);
                let u = (b0 - a0).with_y(0.0).normalize_or_zero();
                let on = a0 + (b0 - a0) * at_t + u * (pos - r_axle).with_y(0.0).length();
                (u, on.with_y(pos.y))
            } else {
                (f, pos)
            };
            if d.blocked >= wait
                && !d.swept_block
                && let Some((off, hold)) = self.way_past(
                    slot,
                    d,
                    roads,
                    a,
                    half_w,
                    pass_f,
                    pass_at,
                    hi.y,
                    (seg, r_axle, f, speed),
                )
            {
                #[cfg(test)]
                if std::env::var("CAB_TRACE").is_ok_and(|v| v == "1") {
                    println!(
                        "CABPASS {} off {off:.2} keep {:.2} dist {:.2} at {:.2?} pos {:.2?} half_w {half_w:.2} long {:.2}",
                        self.vehs[slot].model,
                        d.keep,
                        a.dist,
                        a.at,
                        pos,
                        hi.z - lo.z
                    );
                }
                d.offset = off;
                d.hold = hold;
                d.pass_to = done_dist + a.dist + (hi.z - lo.z) + 6.0;
                d.pass_limit = d.pass_to + PASS_MOST;
                d.passing = Some(a.at);
                d.blocked = 0.0;
                d.looked = None;
            } else if d.blocked >= wait.min(PASS_THING)
                && !d.whole
                && !a.moving
                && d.pull_on.is_none()
                && pulls_on(self.vehs[slot].model)
                && let Some(go) = self.pull_on_past(slot, d, seg, f, bumper, r_axle, half_w, hi.y)
            {
                d.pull_on = Some((pos.with_y(0.0), f.with_y(0.0).normalize_or_zero(), go));
                if let Some(b) = a.body {
                    d.pull_past.push((b, done_dist));
                }
                d.blocked = 0.0;
                d.looked = None;
            }
        }
        // (the whole-town driver with no way past, passing or not: round another way, this street
        // left alone a while)
        if let Some(a) = d.ahead
            && d.whole
            && !reverse
            && d.blocked >= if d.back_out { REROUTE } else { REROUTE * 5.0 }
            && a.what != What::Player
            && matches!(d.goal, Goal::Stop { .. } | Goal::Park { .. })
            && let Some((e, _, _)) = roads.on_road(pos)
        {
            d.avoid.push((e, self.tick + (AVOID_FOR / DT) as u64));
            d.blocked = 0.0;
            d.offset = 0.0;
            d.passing = None;
            d.hold = None;
            // (a planning driver turns round where it stands and goes another way, D-201's
            // phase 3, rather than backing to the junction behind)
            // (only where it has room among the kerbs and the cars: else it backs out as before)
            if d.plans && plan_part("round") && d.rounded.as_ref() != Some(&d.goal) && {
                d.rounded = Some(d.goal.clone());
                self.can_turn_round(slot, roads)
            } {
                d.rounds += 1;
                let then = Box::new(d.goal.clone());
                d.set(Goal::Round { then });
                d.planned = None;
                return self.hold(slot, speed);
            }
            // (backing down its lane to just short of the junction behind it first: turning
            // round in the street by what blocks it, it meets it again)
            let [ea, eb] = roads.edges[e];
            let ue = (roads.nodes[eb] - roads.nodes[ea])
                .with_y(0.0)
                .normalize_or_zero();
            let (from, u) = if ue.dot(f) > 0.0 {
                (roads.nodes[ea], ue)
            } else {
                (roads.nodes[eb], -ue)
            };
            let to = (from + u * BACK_CLEAR + right_of(u) * d.keep).with_y(r_axle.y);
            if d.back_out && (r_axle - to).with_y(0.0).dot(u) > 2.0 && d.after_back.is_none() {
                d.after_back = Some(d.goal.clone());
                d.goal = Goal::Follow {
                    points: vec![r_axle, to],
                    reverse: true,
                };
                d.arrived = false;
            }
            d.planned = None;
        }
        // stuck: wanting to go, not going, nothing in its way
        if want > 1.0 && speed.abs() < 0.2 && d.ahead.is_none() {
            d.stuck += dt;
        } else if speed.abs() > 0.5 {
            d.stuck = 0.0;
        }
        // (a planning driver stuck this long, or whose line turns straight back where it stands:
        // it turns round there, once, and goes on to its goal, D-201's phase 3)
        let back = if d.plans && plan_part("round") && d.rounded.as_ref() != Some(&d.goal) {
            d.turns_back_here(roads, pos, f)
        } else {
            None
        };
        if d.plans
            && plan_part("round")
            && d.rounded.as_ref() != Some(&d.goal)
            && !reverse
            && matches!(d.goal, Goal::To(_) | Goal::Stop { .. } | Goal::Park { .. })
            && (d.stuck > STUCK_AFTER || back.is_some())
            && {
                // (once a goal, tried or not: where it has no room it goes round the block)
                d.rounded = Some(d.goal.clone());
                // (worth it: stuck; a dead end too narrow for its loop round; else its way to
                // the goal turned round, and what a turn round costs, shorter than on)
                let narrow = |h: f32| {
                    let shape = crate::manoeuvre::Shape::of(self, slot);
                    2.0 * h < 2.0 / shape.most_curv + (shape.hi.x - shape.lo.x)
                };
                let worth = d.stuck > STUCK_AFTER
                    || match back {
                        Some(TurnBack::Behind) => true,
                        Some(TurnBack::DeadEnd(h)) => narrow(h),
                        _ => false,
                    }
                    || {
                        let goal = d.goal.clone();
                        let on = d.way_to(roads, pos, f, goal.clone());
                        let turned = d.way_to(roads, pos, -f, goal);
                        turned + ROUND_COST < on
                    };
                worth && self.can_turn_round(slot, roads)
            }
        {
            d.rounds += 1;
            d.stuck = 0.0;
            let then = Box::new(d.goal.clone());
            d.set(Goal::Round { then });
            return self.hold(slot, speed);
        }
        if finite && left < 0.6 && speed.abs() < 0.3 {
            // (backed out of a blocked street: not there, but on to its goal from here)
            if let Some(goal) = d.after_back.take() {
                d.goal = goal;
                d.planned = None;
            } else {
                d.arrived = true;
            }
        }
        // (pulling straight on before its turn: the wheel straight along the way it faced, slowly,
        // stopping for anything that comes into that way; there, it looks and turns afresh)
        // (what it pulled on past is looked past again once it is well round)
        d.pull_past.retain(|&(_, at)| done_dist < at + PULL_PAST);
        let (want, s_in) = match d.pull_on {
            Some((from, u, go)) if !reverse => {
                let gone = (pos.with_y(0.0) - from).dot(u);
                if gone >= go {
                    d.pull_on = None;
                    d.looked = None;
                    d.blocked = 0.0;
                    (want, s_in)
                } else {
                    let clear = self
                        .look_ahead_on(
                            slot,
                            bumper,
                            u,
                            go - gone + 0.5,
                            half_w + 0.3,
                            &d.ignore,
                            !d.through_dead,
                            None,
                            false,
                            hi.y,
                        )
                        .is_none();
                    d.blocked = 0.0;
                    let off = f.cross(u).y.atan2(f.dot(u));
                    let steer = (-(off / lock) * 2.0).clamp(-1.0, 1.0);
                    (if clear { PULL_SPEED } else { 0.0 }, steer)
                }
            }
            _ => (want, s_in),
        };
        self.pedals(slot, d, want, speed, reverse, s_in)
    }

    /// The throttle, brake and gear for a wanted speed (m/s, along its way), and the wheel.
    pub(crate) fn pedals(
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
    /// the dead when `dead` (but `ignore`'s), other vehicles, and solids (static, or heavier than
    /// `HEAVY`) from its knees to above its roof; never players on foot or creatures (D-148).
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
        self.look_ahead_on(slot, from, way, len, half, ignore, dead, skip, false, 0.0)
    }

    /// `look_ahead`, minding only what is within `LEVEL_OFF` of the road under its bumper (every
    /// driver); and on hilly roads (`hills`, D-148) a solid only where it stands up off the ground
    /// under it (the road rising ahead up a ramp is not in its way), and
    /// up to its own roof (`roof_up` m over `from`) and a little more, not 2.6 m.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn look_ahead_on(
        &self,
        slot: usize,
        from: Vec3,
        way: Vec3,
        len: f32,
        half: f32,
        ignore: &[BodyId],
        dead: bool,
        skip: Option<Vec3>,
        hills: bool,
        roof_up: f32,
    ) -> Option<Ahead> {
        let side = right_of(way);
        // (the road under its bumper, found by a ray down, whatever the vehicle: a low car's
        // middle is nearer the road than a trash truck's, a hill's road higher or lower ahead;
        // what it minds is looked for from 0.45 m over it, D-148 with D-149's low cars)
        let ground = self.floor_at(from.x, from.z, from.y + 0.5);
        let mut best: Option<Ahead> = None;
        let mut consider = |p: Vec3, r: f32, what: What, moving: bool, body: Option<BodyId>| {
            if !moving && skip.is_some_and(|s| s.with_y(0.0).distance(p.with_y(0.0)) < 2.5) {
                return;
            }
            if (p.y - ground).abs() > LEVEL_OFF {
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
                    body,
                });
            }
        };
        // (not players on foot, not creatures, the owner, 2026-11-11: "i think the self driving
        // cars should watch for cars and other big debris but not players, and certainly not
        // zombies, that sounds fun": it drives through them, its body meeting theirs; the dead
        // lying in the road only when asked, as the trash trucks do)
        for z in &self.zombies {
            let at = self.body_at(z.body.parts[h::PELVIS]);
            if at.y < ground - 1.0 || at.y > ground + 3.0 {
                continue;
            }
            if z.brain.is_none() && dead && !z.body.parts.iter().any(|b| ignore.contains(b)) {
                consider(at, 0.3, What::Dead, false, Some(z.body.parts[h::PELVIS]));
            }
        }
        for b in self.pieces.iter().chain(self.corpses.iter()) {
            if !dead || b.parts.iter().any(|p| ignore.contains(p)) {
                continue;
            }
            if let Some(&first) = b.parts.first() {
                let at = self.body_at(first);
                if at.y < ground + 1.0 {
                    consider(at, 0.3, What::Dead, false, Some(first));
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
                // (on hilly roads, the whole-town driver's, a margin round a car's points: between
                // them its body reaches out to its sides)
                consider(
                    p + r * c,
                    if hills { 0.6 } else { 0.0 },
                    What::Vehicle,
                    moving,
                    Some(o.built.chassis),
                );
            }
        }
        // solids from 0.45 m over the ground to 2.6 m: a kerb, a body lying or a ramp's foot not,
        // a wall, a wreck, a ramp's lip, a post, a heavy crate yes
        // (its own bodies, and what it is going to pick up, are not in its way)
        let mine: Vec<BodyId> = std::iter::once(self.vehs[slot].built.chassis)
            .chain(self.vehs[slot].built.panels.iter().map(|p| p.body))
            .chain(ignore.iter().copied())
            .collect();
        // (on hilly roads, to its own roof and a little more: an awning over the road it passes
        // under is not in its way)
        let tall = if hills {
            ((from.y + roof_up) - ground + 0.3).clamp(1.2, 2.15) / 2.0
        } else {
            1.075
        };
        let layers = [
            oxijolt::ObjectLayer::NON_MOVING,
            oxijolt::ObjectLayer::MOVING,
        ];
        let filter = QueryFilter::new()
            .object_layers(&layers)
            .exclude_bodies(&mine);
        let turn = Quat::from_rotation_arc(Vec3::Z, way);
        // (on hilly roads, D-201's fix: the box in stretches of `LOOK_STRETCH` m, each from
        // 0.45 m over the road where it is, the road's height known from what the town was built
        // from (`road_level`: its hills, the highway's banks and bridge), never from where a ray
        // lands; a road rising ahead stays under them, and a static hit within `ROAD_NEAR` of the
        // road's known height at its own place is that road. Before, a hit no higher than 0.4 m
        // off the floor a ray found under it was the road: on a low block's top that floor is the
        // top, and the whole-town driver drove into blocks and closed roads, on the level too.)
        let stretches: Vec<(f32, f32, f32)> = if hills {
            let n = (len / LOOK_STRETCH).ceil().max(1.0) as usize;
            let mut level = ground;
            (0..n)
                .map(|k| {
                    let s0 = k as f32 * LOOK_STRETCH;
                    let l = (len - s0).min(LOOK_STRETCH);
                    let at = from + way * (s0 + l / 2.0);
                    level = self.road_level(at, level);
                    (s0, l, level)
                })
                .collect()
        } else {
            vec![(0.0, len, ground)]
        };
        for (s0, l, level) in stretches {
            let Ok(shape) = Shape::new_box(oxijolt::Vec3::new(half, tall, l / 2.0)) else {
                continue;
            };
            let mid = from.with_y(level + 0.45 + tall) + way * (s0 + l / 2.0);
            let q = oxijolt::CollideShape::new(&shape, v3(mid), turn.into());
            for hit in self.world.collide_shape(&q, &filter).unwrap_or_default() {
                let Ok(b) = self.world.body(hit.body) else {
                    continue;
                };
                let solid =
                    b.motion_type() == MotionType::Static || b.mass().is_some_and(|m| m > HEAVY);
                let solid = solid
                    && !(hills && b.motion_type() == MotionType::Static && {
                        let at = Vec3::from(hit.point_on_body);
                        at.y - self.road_level(at, level) < ROAD_NEAR
                    });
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
                    consider(
                        Vec3::from(hit.point_on_body),
                        0.0,
                        What::Thing,
                        false,
                        Some(hit.body),
                    );
                }
            }
        }
        best
    }

    /// The road's height at `p` (x and z) by what the town was built from: its hills
    /// (`ground_at`, D-186) and the highway's banks and bridge (`City::road_y`, D-148); of the
    /// levels there (the street under the bridge, the deck over it) the one nearest `near` (m).
    pub(crate) fn road_level(&self, p: Vec3, near: f32) -> f32 {
        // (ground laid outside the town, a road piece's, D-201: its own height where it lies)
        if let Some(h) = self.laid_grounds.iter().find_map(|l| l.height(p.x, p.z)) {
            return h;
        }
        let ground = self.ground_at(p.x, p.z);
        let raised = ground + self.city.road_y(p);
        if (raised - near).abs() < (ground - near).abs() {
            raised
        } else {
            ground
        }
    }

    /// A way to one side to pass `a`, if its way is clear there and stays on the road: the offset
    /// right of its line (m), clearing `a` by the vehicle's half width and more, on the side away
    /// from it first.
    /// A working truck's way past a still thing across its turn (D-202's addition): straight on
    /// 0 to `PULL_MOST` m first, in steps of `PULL_STEP`, then round its turn as its pursuit takes
    /// it (`swept`), the way straight on looked along with its look's box. The first distance
    /// whose sweep is clear and the next step's too, and a step more; none if no distance is.
    #[allow(clippy::too_many_arguments)]
    fn pull_on_past(
        &self,
        slot: usize,
        d: &Driver,
        seg: usize,
        f: Vec3,
        bumper: Vec3,
        r_axle: Vec3,
        half_w: f32,
        roof_up: f32,
    ) -> Option<f32> {
        let u = f.with_y(0.0).normalize_or_zero();
        let past: Vec<BodyId> = d
            .ignore
            .iter()
            .copied()
            .chain(d.pull_past.iter().map(|p| p.0))
            .collect();
        let clear = |s: f32| self.swept(slot, d, seg, r_axle, u, s, &past).is_ok();
        let steps = (PULL_MOST / PULL_STEP).round() as usize;
        let s = (0..=steps)
            .map(|k| k as f32 * PULL_STEP)
            .find(|&s| clear(s) && clear(s + PULL_STEP))?;
        let go = s + 2.0 * PULL_STEP;
        // (and the way straight on clear that far)
        self.look_ahead_on(
            slot,
            bumper,
            u,
            go + 0.5,
            half_w + 0.3,
            &past,
            !d.through_dead,
            None,
            false,
            roof_up,
        )
        .is_none()
        .then_some(go)
    }

    /// Where vehicle `slot` would sweep (D-202's addition): from its rear axle at `r_axle` facing
    /// `f`, straight on `straight` m, then its pursuit of its line (aiming `PULL_AIM` m on, no
    /// tighter than its lock) for `SWEEP_LEN` m, in steps of `SWEEP_STEP`; its footprint at each,
    /// `SWEEP_MARGIN` m wider each side and from 0.45 m over the ground up, against the bodies of
    /// the other vehicles standing still. The first it meets and where.
    #[allow(clippy::too_many_arguments)]
    fn swept(
        &self,
        slot: usize,
        d: &Driver,
        seg: usize,
        r_axle: Vec3,
        f: Vec3,
        straight: f32,
        ignore: &[BodyId],
    ) -> Result<(), (BodyId, Vec3)> {
        let v = &self.vehs[slot];
        let w = &v.file.wheels;
        let base = w.wheelbase.max(0.5);
        let rear_axle = -base / 2.0 + w.offset;
        let most = w.steer.to_radians().max(0.05).tan() / base;
        let (lo, hi) = v.bounds;
        let half_w = lo.x.abs().max(hi.x.abs()) + SWEEP_MARGIN;
        let half_l = (hi.z - lo.z) / 2.0 + SWEEP_MARGIN;
        let mid = (hi.z + lo.z) / 2.0 - rear_axle;
        let ground = self.floor_at(r_axle.x, r_axle.z, r_axle.y + 1.0);
        let tall = (hi.y + 0.3).clamp(1.2, 2.15) / 2.0;
        let mine: Vec<BodyId> = std::iter::once(v.built.chassis)
            .chain(v.built.panels.iter().map(|p| p.body))
            .chain(ignore.iter().copied())
            .collect();
        let layers = [oxijolt::ObjectLayer::MOVING];
        let filter = QueryFilter::new()
            .object_layers(&layers)
            .exclude_bodies(&mine);
        let Ok(shape) = Shape::new_box(oxijolt::Vec3::new(half_w, tall, half_l)) else {
            return Ok(());
        };
        let theirs = |b: BodyId| {
            self.vehs.iter().enumerate().any(|(k, o)| {
                k != slot && (o.built.chassis == b || o.built.panels.iter().any(|p| p.body == b))
            })
        };
        let (mut p, mut h) = (r_axle.with_y(0.0), f.with_y(0.0).normalize_or_zero());
        let n = ((straight + SWEEP_LEN) / SWEEP_STEP).ceil() as usize;
        for i in 1..=n {
            if i as f32 * SWEEP_STEP > straight {
                let aim = line_ahead(&d.path, seg, p, PULL_AIM);
                let to = (aim - p).with_y(0.0).normalize_or_zero();
                let alpha = h.cross(to).y.atan2(h.dot(to));
                let kappa = (2.0 * alpha.sin() / PULL_AIM).clamp(-most, most);
                h = Quat::from_rotation_y(kappa * SWEEP_STEP) * h;
            }
            p += h * SWEEP_STEP;
            let c = p + h * mid;
            let q = oxijolt::CollideShape::new(
                &shape,
                v3(c.with_y(ground + 0.45 + tall)),
                Quat::from_rotation_arc(Vec3::Z, h).into(),
            );
            for hit in self.world.collide_shape(&q, &filter).unwrap_or_default() {
                let still = self
                    .world
                    .body(hit.body)
                    .is_ok_and(|b| Vec3::from(b.linear_velocity()).length() < 0.5);
                if still && theirs(hit.body) {
                    return Err((hit.body, Vec3::from(hit.point_on_body)));
                }
            }
        }
        Ok(())
    }

    /// The way past `a` (its offset right of the line, m) and, for the whole-town driver, the
    /// passing line it holds; `stands` is where it stands (its line's stretch, its rear axle, its
    /// heading, its speed), for the path it will drive.
    #[allow(clippy::too_many_arguments)]
    fn way_past(
        &self,
        slot: usize,
        d: &Driver,
        roads: &Roads,
        a: Ahead,
        half_w: f32,
        f: Vec3,
        pos: Vec3,
        roof_up: f32,
        stands: (usize, Vec3, Vec3, f32),
    ) -> Option<(f32, Option<Hold>)> {
        let side = right_of(f);
        let half_road = roads.half.iter().copied().fold(0.0, f32::max);
        // (the whole-town driver: its own road's width, the other lane's middle too, and a longer
        // look along the way past)
        let (half_road, other, far) = if d.whole {
            let h = roads
                .on_road(pos)
                .map_or(half_road, |(e, _, _)| roads.half[e]);
            let o = -2.0 * d.keep;
            (h, vec![o, o - 1.2, o + 1.2], d.pass_far.unwrap_or(25.0))
        } else {
            (half_road, Vec::new(), 14.0)
        };
        // (how far right of its line it lies, and how wide it is about there)
        let across = (a.at - pos).with_y(0.0).dot(side);
        let clear = half_w + 1.6;
        let away = if across > 0.0 { -1.0 } else { 1.0 };
        // (the whole-town driver tries the other lane first: from a stop it steers out diagonally,
        // and the nearest way past clipped the end of a car parked across its lane)
        let near = [
            across + away * clear,
            across + away * (clear + 1.5),
            across - away * clear,
            across - away * (clear + 1.5),
        ];
        let tries: Vec<f32> = if d.whole {
            other.into_iter().chain(near).collect()
        } else {
            near.into_iter().collect()
        };
        for off in tries {
            // (on the carriageway: the lane it keeps plus the offset, its side short of the kerb)
            if (d.keep + off).abs() + half_w > half_road - 0.4 {
                continue;
            }
            let from = pos + side * off;
            let len = a.dist + far;
            let hills = d.whole && roads.hilly;
            let seen = self.look_ahead_on(
                slot,
                from,
                f,
                len,
                half_w + 0.3,
                &d.ignore,
                true,
                None,
                hills,
                roof_up,
            );
            #[cfg(test)]
            if std::env::var("CAB_TRACE").is_ok_and(|v| v == "1") {
                println!(
                    "CABTRY off {off:.2} from {from:.2?} f {f:.2?} len {len:.2} seen {:?}",
                    seen.map(|b| (b.dist, b.at))
                );
            }
            if seen.is_none_or(|b| b.dist > len - 1.0) {
                if !d.whole || !pass_held() {
                    return Some((off, None));
                }
                // (the whole-town driver: judged too on the path it will drive, out to the passing
                // line, along it held till its tail is past `a`'s end, and turning back toward its
                // line, its footprint swept and its tail swinging as it turns, D-201's addition)
                let hold = Hold {
                    at: pos + side * off,
                    u: f,
                    away: if off > across { 1.0 } else { -1.0 },
                    end: self.far_end(a, f),
                };
                let swept = self.pass_swept(slot, d, stands, off, hold);
                #[cfg(test)]
                if std::env::var("CAB_TRACE").is_ok_and(|v| v == "1") {
                    println!("CABSWEEP off {off:.2} end {:.2} met {swept:?}", hold.end);
                }
                if swept.is_none() {
                    return Some((off, Some(hold)));
                }
            }
        }
        None
    }

    /// How far along `u` (a dot with it, m) what `a` met ends: the far side of a vehicle's
    /// footprint, of another body's bounds, else where it was met.
    fn far_end(&self, a: Ahead, u: Vec3) -> f32 {
        let u = u.with_y(0.0).normalize_or_zero();
        let mut end = a.at.with_y(0.0).dot(u);
        let Some(b) = a.body else {
            return end;
        };
        if let Some(o) = self
            .vehs
            .iter()
            .find(|o| o.built.chassis == b || o.built.panels.iter().any(|p| p.body == b))
            && let Some((p, r)) = pose(&self.world, o.built.chassis)
        {
            let (lo, hi) = o.bounds;
            for (x, z) in [(lo.x, lo.z), (hi.x, lo.z), (lo.x, hi.z), (hi.x, hi.z)] {
                end = end.max((p + r * Vec3::new(x, 0.0, z)).with_y(0.0).dot(u));
            }
        } else if let Some((mn, mx)) = self.world.body_bounds(b) {
            let (mn, mx) = (Vec3::from(mn), Vec3::from(mx));
            for (x, z) in [(mn.x, mn.z), (mx.x, mn.z), (mn.x, mx.z), (mx.x, mx.z)] {
                end = end.max(Vec3::new(x, 0.0, z).dot(u));
            }
        }
        end
    }

    /// The path vehicle `slot` will drive passing on `off` m right of `d`'s line, holding `hold`
    /// (D-201's addition, cabpass): its pursuit as `auto_drive` steers it (the rear axle aimed
    /// `reach` m on along the line plus the offset, held out on the passing line till its tail
    /// is `HOLD_CLEAR` m past what it passes, no tighter than its lock, `reach` growing with its
    /// speed as it pulls away at `EASE`), from where it stands (`from`: its line's stretch, its rear
    /// axle, its heading, its speed) in steps of `SWEEP_STEP`, until `PASS_TURN_IN` m past the
    /// hold's end or its line's end. Its footprint at each, `PASS_MARGIN` m larger all round, from
    /// 0.45 m over the ground, against every other vehicle and heavy body standing still: the first
    /// it meets and where.
    fn pass_swept(
        &self,
        slot: usize,
        d: &Driver,
        from: (usize, Vec3, Vec3, f32),
        off: f32,
        hold: Hold,
    ) -> Option<(BodyId, Vec3)> {
        let (seg, r_axle, f, speed) = from;
        let v = &self.vehs[slot];
        let w = &v.file.wheels;
        let base = w.wheelbase.max(0.5);
        let rear_axle = -base / 2.0 + w.offset;
        let most = w.steer.to_radians().max(0.05).tan() / base;
        let (lo, hi) = v.bounds;
        let half_w = lo.x.abs().max(hi.x.abs()) + PASS_MARGIN;
        let half_l = (hi.z - lo.z) / 2.0 + PASS_MARGIN;
        let mid = (hi.z + lo.z) / 2.0 - rear_axle;
        let ground = self.floor_at(r_axle.x, r_axle.z, r_axle.y + 1.0);
        let tall = (hi.y + 0.3).clamp(1.2, 2.15) / 2.0;
        let mine: Vec<BodyId> = std::iter::once(v.built.chassis)
            .chain(v.built.panels.iter().map(|p| p.body))
            .chain(d.ignore.iter().copied())
            .collect();
        let layers = [oxijolt::ObjectLayer::MOVING];
        let filter = QueryFilter::new()
            .object_layers(&layers)
            .exclude_bodies(&mine);
        let Ok(shape) = Shape::new_box(oxijolt::Vec3::new(half_w, tall, half_l)) else {
            return None;
        };
        let theirs = |b: BodyId| {
            self.vehs.iter().enumerate().any(|(k, o)| {
                k != slot && (o.built.chassis == b || o.built.panels.iter().any(|p| p.body == b))
            })
        };
        let (mut p, mut h) = (r_axle.with_y(0.0), f.with_y(0.0).normalize_or_zero());
        let (mut gone, mut released) = (0.0f32, None::<f32>);
        let most_len = d.left.min(80.0);
        while gone < most_len {
            // (its tail, from its rear axle: held till it is past what it passes)
            let side = right_of(h);
            let tail = [-1.0f32, 1.0]
                .iter()
                .map(|&k| {
                    (p + h * (lo.z - rear_axle) + side * k * (half_w - PASS_MARGIN)).dot(hold.u)
                })
                .fold(f32::MAX, f32::min);
            let held = tail < hold.end + HOLD_CLEAR;
            if !held && released.is_none() {
                released = Some(gone);
            }
            if released.is_some_and(|r| gone > r + PASS_TURN_IN) {
                break;
            }
            let v_now = (speed.max(0.0).powi(2) + 2.0 * EASE * gone)
                .sqrt()
                .min(d.cruise);
            let reach = (5.0 + 0.7 * v_now).clamp(6.0, 16.0);
            let a0 = line_ahead(&d.path, seg, p, reach);
            let a1 = line_ahead(&d.path, seg, p, reach + 0.5);
            let u = (a1 - a0).with_y(0.0).normalize_or_zero();
            let mut aim = a0 + right_of(u) * off;
            if held {
                aim = hold.clamp(aim);
            }
            let to = (aim - p).with_y(0.0).normalize_or_zero();
            let alpha = h.cross(to).y.atan2(h.dot(to));
            let kappa = (2.0 * alpha.sin() / reach).clamp(-most, most);
            h = Quat::from_rotation_y(kappa * SWEEP_STEP) * h;
            p += h * SWEEP_STEP;
            gone += SWEEP_STEP;
            let c = p + h * mid;
            let q = oxijolt::CollideShape::new(
                &shape,
                v3(c.with_y(ground + 0.45 + tall)),
                Quat::from_rotation_arc(Vec3::Z, h).into(),
            );
            for hit in self.world.collide_shape(&q, &filter).unwrap_or_default() {
                let Ok(b) = self.world.body(hit.body) else {
                    continue;
                };
                let still = Vec3::from(b.linear_velocity()).length() < 0.5;
                if still && (theirs(hit.body) || b.mass().is_some_and(|m| m > HEAVY)) {
                    return Some((hit.body, Vec3::from(hit.point_on_body)));
                }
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

/// Seated self-drive (D-148): whether a vehicle has a driver of its own that drives it with someone
/// in its seat. `None`: no driver of its own (every vehicle as it is made). `Off`: it has one, and
/// whoever sits at its controls drives (T hands it back). `On`: its own driver drives it with them
/// sitting there, until they touch its steering, throttle or brake (where it has them).
///
/// The hook is small and general (`Game::allow_self_drive`, `self_driving`, `may_auto_drive`): the
/// module that owns a vehicle's `Driver` gives it the hook, and each tick, while `may_auto_drive`
/// says so, works out its `Command` (`Game::auto_drive`) and hands it in by `auto_command`, as for a
/// vehicle nobody sits in; `engines_before` drives it with those inputs whether its seat is empty
/// or `On`. The cybercabs (`cab.rs`) are always `On` and have no controls to touch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AutoSeat {
    #[default]
    None,
    Off,
    On,
}

/// What a rider touches to take over (the throttle or brake, the wheel, the hand brake).
const TOUCH: f32 = 0.05;

impl Game {
    /// Gives vehicle `slot` a driver of its own that drives it with someone in its seat (`on`), or
    /// leaves the seat's player at its controls (`!on`, until T hands it back).
    pub(crate) fn allow_self_drive(&mut self, slot: usize, on: bool) {
        if let Some(v) = self.vehs.get_mut(slot) {
            v.auto_seat = if on { AutoSeat::On } else { AutoSeat::Off };
        }
    }

    /// Takes vehicle `slot`'s own driver away: whoever sits at its controls drives it, as any.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn drop_self_drive(&mut self, slot: usize) {
        if let Some(v) = self.vehs.get_mut(slot) {
            v.auto_seat = AutoSeat::None;
        }
    }

    /// Whether vehicle `slot` drives itself with someone in its seat now.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn self_driving(&self, slot: usize) -> bool {
        self.vehs
            .get(slot)
            .is_some_and(|v| v.auto_seat == AutoSeat::On)
    }

    /// Whether vehicle `slot`'s own driver may drive it this tick: nobody at its controls, or
    /// driving itself with them seated.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn may_auto_drive(&self, slot: usize) -> bool {
        self.vehs
            .get(slot)
            .is_some_and(|v| v.driver.is_none() || v.auto_seat == AutoSeat::On)
    }

    /// Whether vehicle `slot` has a steering wheel and pedals to touch (the cybercab has none).
    pub(crate) fn has_controls(&self, slot: usize) -> bool {
        self.vehs
            .get(slot)
            .is_some_and(|v| v.model != crate::cab::MODEL)
    }

    /// Player `k` seated at vehicle `slot`'s controls this tick (from `drive`): true while it
    /// drives itself (their keys left alone, `engines_before` drives it on its own driver's
    /// inputs); they take over the moment they touch its controls, and T hands it back (in a
    /// vehicle wearing no bolt-on kit: T is a kit's key, D-158).
    pub(crate) fn seated_auto(&mut self, k: usize, slot: usize) -> bool {
        let input = self.players[k].input;
        let seat = self.vehs[slot].auto_seat;
        let t = input.autos != self.players[k].autos;
        self.players[k].autos = input.autos;
        let id = self.players[k].id;
        let at = self.body_at(self.vehs[slot].built.chassis);
        if seat == AutoSeat::None {
            return false;
        }
        if seat == AutoSeat::Off {
            // (T is a bolt-on kit's key in a vehicle wearing one, D-158: there it hands nothing
            // back)
            if t && self.vehs[slot].kits.is_empty() {
                self.vehs[slot].auto_seat = AutoSeat::On;
                println!(
                    "play: player {id} handed a {} back to itself",
                    self.vehs[slot].model
                );
                self.event("autodrive", at, json!({"veh": slot, "on": true, "by": id}));
                return true;
            }
            return false;
        }
        let touched = input.f.abs() > TOUCH || input.s.abs() > TOUCH || input.hb;
        if touched && self.has_controls(slot) {
            self.vehs[slot].auto_seat = AutoSeat::Off;
            println!("play: player {id} took a {} over", self.vehs[slot].model);
            self.event("autodrive", at, json!({"veh": slot, "on": false, "by": id}));
            return false;
        }
        // (its paddles' presses spent, so none are kept for when they take over)
        let p = &mut self.players[k];
        let _ = presses(p, input);
        true
    }
}
