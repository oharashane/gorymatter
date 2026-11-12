//! The race track round the outside of the ring highway (D-129; the owner, 2026-11-07, asked
//! what the sandbox plan's first new place should be: "race track, outside around the highway
//! loop with gated entrances NSWE").
//!
//! - **Where**: right round the highway beyond its sound wall, on the same rounded square (its
//!   corners about the highway's corner points, `HW_CORNER`): grass from the sound wall to the
//!   track (`GRASS`), the racing surface (`TRACK_WIDTH`), gravel beyond it (`RUNOFF`), and the
//!   closing wall that is now the world's edge, with the unseen fence over it that nothing
//!   thrown gets over (the highway's sound wall keeps its height, its fence gone).
//! - **The corners** are banked as the highway's are (the city's `bank`, 12 degrees), the track
//!   rising outward from its inner edge, which stays on the ground, and the gravel beyond it
//!   rising on at the same slant to the closing wall, solid all the way down (level beyond the
//!   track's edge, as the highway's shelf is, a car run off the top of the banking at 100 km/h
//!   left the crest flying, over the blocks into the wall); the slant comes in over the last
//!   `HW_EASE` m of each straight and the first `HW_EASE_IN` m round its inner edge
//!   (`bank_round` at `TRACK_RADIUS`). Raised kerbs, red and white, on the corners' insides;
//!   blocks in red and white along the corners' outsides in front of the closing wall, a concrete
//!   barrier along the straights'.
//! - **The gates**: one at the middle of each side, in the sound wall (D-136; D-129 had them a
//!   little off it, so no highway lamp moved: the lamp that stood there is gone and a brighter
//!   gate lamp stands either side of the opening, `Gen::highway`), an opening `GATE_MOUTH` m wide
//!   through the barrier and `GATE_WIDE` m through the wall, a road across the grass to the
//!   track, and two steel leaves the game hangs in the opening (`crate::track`), shut until E
//!   opens them.
//! - **The start**: a chequered line across the north straight just past the pits' footbridge
//!   (D-136's second addition: the pit lane's way out runs onto the grid behind it), the race
//!   running west over it, and a grid of six boxes behind it
//!   (`Track::line`, `Track::grid`). Lap timing (D-135, `play::laps`) hangs on `Track::crossed`
//!   and on a checkpoint at the middle of each corner (`Track::checkpoints`), passed in the
//!   race's order.
//! - **The pits** (D-136, `city/pits.rs`): the closing wall opens behind the north straight's
//!   middle into a bay (`BAY_HALF`, `BAY_DEEP`) where the pit lane, the garage, the race control
//!   tower and the stand are; the gravel there is paved, its barrier and masts left out.
//! - **Lit** by floodlights on masts outside the closing wall, their arms over the gravel.
//!
//! Made last of all: its parts are the town's very last (`City::track_parts`), and the game
//! makes them at the first step after the dealership's (`Game::make_track`). The highway's
//! parts the gates cut are made as they stood until then (`City::uncut`), and the fence over the
//! sound wall too (`City::old_fences`), so every body made before keeps its number. Nothing here
//! draws from the town's random numbers.

use super::*;

/// From the highway's inner edge out (m): the sound wall's outer face, and where its banked
/// corners' shelf ends beyond it.
pub const WALL_OUT: f32 = HW_WIDTH + HW_BARRIER.0 + HW_WALL_GAP + 0.4;
const SHELF_OUT: f32 = HW_WIDTH + HW_BARRIER.0 + HW_WALL_GAP + 0.2 + 0.6;
/// The grass between the sound wall and the track, the racing surface, the gravel beyond it (m).
const GRASS: f32 = 12.0;
pub const TRACK_WIDTH: f32 = 16.0;
const RUNOFF: f32 = 12.0;
/// The track's inner and outer edges and the closing wall's inner face, from the highway's inner
/// edge (m); the wall's thickness, and where the level shelf under it ends past it.
pub const TRACK_IN: f32 = WALL_OUT + GRASS;
pub const TRACK_OUT: f32 = TRACK_IN + TRACK_WIDTH;
pub const EDGE_IN: f32 = TRACK_OUT + RUNOFF;
pub const EDGE_THICK: f32 = 0.4;
/// The unseen fence over the closing wall reaches this high (m): over the highway's sound wall
/// it stood to `HW_FENCE`, just beyond the outer lane, and a high throw from that lane now has the
/// grass, the track and the gravel to rise over before the closing wall (with the fence 40 m high
/// there, a crate thrown from that lane up at 40 m/s and out at 10 came down 14.85 m past the
/// closing wall's face): three times as high.
pub const EDGE_FENCE: f32 = 120.0;
const EDGE_MID: f32 = EDGE_IN + EDGE_THICK / 2.0;
const EDGE_SHELF: f32 = EDGE_MID + 0.6;
/// The ground drawn past the closing wall (m), and how far past the town's edge the server lays
/// its ground, each way: past all of it.
const BEYOND: f32 = 14.0;
pub const TRACK_GROUND: f32 = HW_VERGE + EDGE_SHELF + 30.0;
/// The track's inner edge's radius round a corner (m).
pub const TRACK_RADIUS: f32 = HW_RADIUS + TRACK_IN;
/// The run-offs' grass and gravel lie a hair over the ground, so a wheel meets them first (as the
/// off-road ground does, D-54), and grip as it does: `grip("grass")`, `grip("gravel")`.
const LIP: f32 = 0.03;
/// A kerb: how wide, how high its flat top stands, and how wide each slope up to it is (m).
const KERB_W: f32 = 1.2;
const KERB_UP: f32 = 0.05;
const KERB_SLOPE: f32 = 0.25;
const KERB_STRIPE: f32 = 2.6;
/// The blocks along the corners' outsides: long, high and deep (m); the barrier along the
/// straights': thick and high (m).
const BLOCK: [f32; 3] = [2.0, 1.0, 0.8];
const BARRIER: [f32; 2] = [0.6, 1.0];
/// The floodlights' masts: about this far apart along the ring, this far out past the closing
/// wall's middle, this high, their arms reaching this far in (m); their light.
const MAST_EVERY: f32 = 45.0;
const MAST_OUT: f32 = 2.6;
const MAST_HIGH: f32 = 13.5;
const MAST_ARM: f32 = 7.5;
const FLOOD: (&str, f32, f32) = ("#e4ecff", 2.4, 30.0);
/// The gates: along each side from its middle, the ring's way (m: at the middle, D-136), the
/// opening through the sound wall and the wider one through the barrier, and a leaf of the two
/// hung in the wall's opening (long, high, thick).
pub const GATE_ALONG: f32 = 0.0;
pub const GATE_WIDE: f32 = 10.0;
pub const GATE_MOUTH: f32 = 14.0;
pub const GATE_LEAF: [f32; 3] = [GATE_WIDE / 2.0 - 0.06, 2.0, 0.1];
/// The start line: on the north side (`side(1)`), this far along it the ring's way from its
/// middle (west, past the pits' footbridge and the bay's west end, short of where the corner's
/// slant begins at 103 m: D-136's second addition; the owner: "let's move the starting line to be
/// after the walk over, so that coming out of the pit takes you to the line up for starting");
/// the grid's boxes behind it, two abreast, the outer ones where the pit lane's way out meets
/// the track.
const START_SIDE: usize = 1;
pub const START_ALONG: f32 = 100.0;
/// The pits (D-136, inside the loop since D-140): how far either way along the north straight from
/// its middle they reach (m: the pit lane's ways in and out end there), and how far in from the
/// sound wall's outer face their ground goes (under the highway's bridge and a little past it).
pub const PITS_HALF: f32 = 96.0;
pub const PITS_DEEP: f32 = 30.0;
/// The stand's bay outside the north straight (D-136's, back since D-140's third addition; the owner, 2026-11-11:
/// "i lost track of the track updates, did the audience and the tower get moved back outside the
/// track loop? i'd like that please"): where the closing wall opens along the straight (from, to,
/// along it the ring's way from its middle, m: race control and the timing tower by its east end,
/// the stand west of them either side of the footbridge's stair down into it; within the level
/// stretch, 103 m either way), and how far out past the wall's inner face the world goes there.
pub const BAY: [f32; 2] = [-12.0, 100.0];
pub const BAY_DEEP: f32 = 30.0;
/// The way in on foot from the track to the stand's bay since the footbridge went (D-140's fourth
/// addition; the owner, 2026-11-12: "the race track over walk isn't needed anymore"): a gap in the
/// barrier before the bay (from, to along the straight the ring's way, m), 1.5 m wide, a person's
/// width and less than a car's, into the aisle between the stand's two parts.
pub const BAY_GAP: [f32; 2] = [84.25, 85.75];
const GRID: usize = 6;
/// The corners in the race's order from the start line (D-135): north-west, south-west,
/// south-east, north-east (corner `k` runs from side `k` into side `k + 1`).
const RACE_CORNERS: [usize; 4] = [1, 2, 3, 0];

/// The race track (D-129), as made: its gates, its start line and its grid.
#[derive(Clone, Debug)]
pub struct Track {
    pub gates: Vec<Gate>,
    /// The start and finish line: its two ends on the track (at its edges), and the way the race
    /// runs over it.
    pub line: [Vec3; 2],
    pub forward: Vec3,
    /// The grid's boxes behind the line: each one's middle on the track and the way it faces.
    #[cfg_attr(not(test), allow(dead_code))]
    pub grid: Vec<(Vec3, Vec3)>,
    /// A checkpoint at the middle of each corner, in the race's order from the line (D-135): a
    /// lap counts only past every one of them in turn.
    pub checkpoints: Vec<Checkpoint>,
    /// A lap on the track's middle line, m.
    pub lap: f32,
    /// The timing line: the start line run on out across the pits' lane (D-136's addition), so a
    /// car through the pits crosses it as one on the track does.
    pub timing: [Vec3; 2],
}

/// A checkpoint (D-135): a line straight out across the ring at a corner's middle, from the
/// sound wall's outer face to the closing wall's inner face (everything a car on the track's
/// side of the sound wall can be on), and the way the race runs over it.
#[derive(Clone, Debug)]
pub struct Checkpoint {
    /// Which corner (`k`: from side `k` into side `k + 1`).
    #[cfg_attr(not(test), allow(dead_code))]
    pub corner: usize,
    pub line: [Vec3; 2],
    pub forward: Vec3,
}

/// Whether a move from `a` to `b` crossed `line` (two ends on the ground) between its ends,
/// `forward` the way that counts: forward (true) or back (false), and where it crossed (on the
/// move, at its height there).
pub fn crossing(line: [Vec3; 2], forward: Vec3, a: Vec3, b: Vec3) -> Option<(bool, Vec3)> {
    let [p, q] = line;
    let f = forward;
    let (da, db) = ((a - p).dot(f), (b - p).dot(f));
    if (da < 0.0) == (db < 0.0) || da == db {
        return None;
    }
    let at = a + (b - a) * (da / (da - db));
    let across = q - p;
    let u = (at - p).with_y(0.0).dot(across.with_y(0.0)) / across.with_y(0.0).length_squared();
    (0.0..=1.0).contains(&u).then_some((db > da, at))
}

/// A gate in the sound wall (D-129): which side, its name, the opening's middle on the ground
/// in the wall's line, the way through it out to the track, and along the wall (the ring's way).
#[derive(Clone, Debug)]
pub struct Gate {
    #[cfg_attr(not(test), allow(dead_code))]
    pub side: usize,
    pub name: &'static str,
    pub mid: Vec3,
    pub out: Vec3,
    pub along: Vec3,
    /// The opening's width, a leaf's size (long, high, thick), its mass (kg), and its posts' half
    /// sizes (D-140: the factory's doors are hung as the gates are, `Gen::factory_doors`).
    pub wide: f32,
    pub leaf: [f32; 3],
    pub mass: f32,
    pub post: [f32; 3],
}

/// A gate's leaf's mass (kg: steel tube, a rail top, middle and bottom, a stile each end and bars
/// between) and its posts' half sizes (m), standing either side of the opening in the wall's line.
pub const GATE_MASS: f32 = 180.0;
pub const GATE_POST: [f32; 3] = [0.2, 1.3, 0.3];

impl Track {
    /// Whether a move from `a` to `b` crossed the start line between its ends: forward (the
    /// race's way) true, backward false. Lap timing hangs on it (D-135, `play::laps`): a
    /// vehicle's middle each tick, before and after, tells when it crossed.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn crossed(&self, a: Vec3, b: Vec3) -> Option<bool> {
        self.crossed_at(a, b).map(|(fwd, _)| fwd)
    }

    /// `crossed`, and where on the move it crossed.
    pub fn crossed_at(&self, a: Vec3, b: Vec3) -> Option<(bool, Vec3)> {
        crossing(self.timing, self.forward, a, b)
    }
}

/// The start line's two ends on the track (at its edges) and the way the race runs over it,
/// the highway's inner edge `h0` m from the middle (D-129: on the north straight, `START_ALONG`
/// m along it the ring's way).
pub fn start_line(h0: f32) -> ([Vec3; 2], Vec3) {
    let (n, t) = side(START_SIDE);
    let at = |d: f32| n * (h0 + d) + t * START_ALONG;
    ([at(TRACK_IN), at(TRACK_OUT)], t)
}

/// The start line's side of the ring: its outward direction and the way the race runs along it.
pub fn start_side() -> (Vec3, Vec3) {
    side(START_SIDE)
}

/// The checkpoints at the corners' middles, in the race's order (D-135).
fn checkpoints(h0: f32) -> Vec<Checkpoint> {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
    let r_in = h0 - HW_CORNER;
    RACE_CORNERS
        .iter()
        .map(|&k| {
            let (n, t) = side(k);
            let centre = (n + t) * HW_CORNER;
            let b = k as f32 * FRAC_PI_2 + FRAC_PI_4;
            let o = Vec3::new(b.cos(), 0.0, b.sin());
            Checkpoint {
                corner: k,
                line: [
                    centre + o * (r_in + WALL_OUT),
                    centre + o * (r_in + EDGE_IN),
                ],
                forward: Vec3::new(-o.z, 0.0, o.x),
            }
        })
        .collect()
}

/// Where a piece `a`-`b` along the start's straight, out past the track, crosses the stand's bay
/// (D-136, D-140's third addition): what is left of it either side; none if it crosses no bay.
pub fn bay_cut(a: Vec3, b: Vec3) -> Option<Vec<(Vec3, Vec3)>> {
    span_cut(a, b, BAY)
}

/// Where a piece `a`-`b` along the start's straight, out past the track, crosses the span `[lo,
/// hi]` along it: what is left of it either side; none if it crosses none.
pub fn span_cut(a: Vec3, b: Vec3, [lo_s, hi_s]: [f32; 2]) -> Option<Vec<(Vec3, Vec3)>> {
    let (n, t) = side(START_SIDE);
    let (oa, ob) = (a.dot(n), b.dot(n));
    let (sa, sb) = (a.dot(t), b.dot(t));
    if (oa - ob).abs() > 1e-3 || oa <= HW_CORNER || (sa - sb).abs() < 1e-6 {
        return None;
    }
    let (u0, u1) = ((lo_s - sa) / (sb - sa), (hi_s - sa) / (sb - sa));
    let (lo, hi) = (u0.min(u1), u0.max(u1));
    if hi <= 0.0 || lo >= 1.0 {
        return None;
    }
    let mut rest = Vec::new();
    if lo > 0.0 && (b - a).length() * lo > 0.05 {
        rest.push((a, a.lerp(b, lo)));
    }
    if hi < 1.0 && (b - a).length() * (1.0 - hi) > 0.05 {
        rest.push((a.lerp(b, hi), b));
    }
    Some(rest)
}

/// Whether `p` stands within the stand's bay's span along the start's straight (`more` m past
/// either end), out past the track.
pub fn in_bay(p: Vec3, more: f32) -> bool {
    let (n, t) = side(START_SIDE);
    let s = p.dot(t);
    p.dot(n) > HW_CORNER && s > BAY[0] - more && s < BAY[1] + more
}

/// The gates: each one's side of the ring (0 east, 2 west, 3 south) and its place along it from
/// the side's middle, the ring's way. The north side has none since D-140: its highway is a
/// bridge, and the way through to the track is under it, open.
pub fn gates() -> [(usize, f32); 3] {
    [0, 2, 3].map(|k| (k, GATE_ALONG))
}

/// Where a piece `a`-`b` along the ring (on a straight, parallel to it) crosses a gate's opening
/// `half` m either side of the gate: what is left of it either side (none of it, or one or two
/// pieces); none if it crosses no gate.
pub fn gate_cut(a: Vec3, b: Vec3, half: f32) -> Option<Vec<(Vec3, Vec3)>> {
    for (k, s) in gates() {
        let (n, t) = side(k);
        let (oa, ob) = (a.dot(n), b.dot(n));
        let (sa, sb) = (a.dot(t), b.dot(t));
        if (oa - ob).abs() > 1e-3 || oa <= HW_CORNER || (sa - sb).abs() < 1e-6 {
            continue;
        }
        let (u0, u1) = ((s - half - sa) / (sb - sa), (s + half - sa) / (sb - sa));
        let (lo, hi) = (u0.min(u1), u0.max(u1));
        if hi <= 0.0 || lo >= 1.0 {
            continue;
        }
        let mut rest = Vec::new();
        if lo > 0.0 && (b - a).length() * lo > 0.05 {
            rest.push((a, a.lerp(b, lo)));
        }
        if hi < 1.0 && (b - a).length() * (1.0 - hi) > 0.05 {
            rest.push((a.lerp(b, hi), b));
        }
        return Some(rest);
    }
    None
}

/// Whether `p` stands within a gate's opening `half` m either side of it, out on its straight.
pub fn in_gate(p: Vec3, half: f32) -> bool {
    gates().into_iter().any(|(k, s)| {
        let (n, t) = side(k);
        p.dot(n) > HW_CORNER && (p.dot(t) - s).abs() < half
    })
}

/// The name of side `k`'s gate.
fn gate_name(k: usize) -> &'static str {
    ["east", "north", "west", "south"][k % 4]
}

/// How high the track stands at `d` m out from the highway's inner edge, slanted `th` radians:
/// the ground inside its inner edge, rising across it and on across the gravel to the closing
/// wall's shelf's end.
fn height(d: f32, th: f32) -> f32 {
    (d - TRACK_IN).clamp(0.0, EDGE_SHELF - TRACK_IN) * th.tan()
}

impl City {
    /// The track's surface's height at `p` (x and z), its banked corners' shelf beyond its outer
    /// edge out past the closing wall: 0 inside its inner edge and on its straights (D-129).
    pub fn track_y(&self, p: Vec3) -> f32 {
        let d = out_of(p, self.half + HW_VERGE);
        height(d, bank_round(p, self.bank, TRACK_RADIUS))
    }
}

/// A row across the ring: a point on the highway's inner edge, the way out, the track's slant.
type Row = (Vec3, Vec3, f32);

impl Gen {
    /// The race track (see the module's note), last of all.
    pub(super) fn track(&mut self) {
        let h0 = self.c.half + HW_VERGE;
        for k in 0..4 {
            self.track_straight(k, h0);
        }
        for k in 0..4 {
            self.track_corner(k, h0);
        }
        self.track_lines(h0);
        self.gate_roads(h0);
        self.edge_wall(h0);
        self.masts(h0);
        // (the pits inside the north straight, under the highway's bridge, D-140)
        self.pits(h0);
        let (line, forward, grid) = self.start(h0);
        let lap = ring(h0, TRACK_IN + TRACK_WIDTH / 2.0, 1.0, 1.0)
            .iter()
            .map(|(a, b, _)| a.distance(*b))
            .sum();
        let gates = gates()
            .into_iter()
            .map(|(k, s)| {
                let (n, t) = side(k);
                Gate {
                    side: k,
                    name: gate_name(k),
                    mid: n * (h0 + HW_WIDTH + HW_BARRIER.0 + HW_WALL_GAP + 0.2) + t * s,
                    out: n,
                    along: t,
                    wide: GATE_WIDE,
                    leaf: GATE_LEAF,
                    mass: GATE_MASS,
                    post: GATE_POST,
                }
            })
            .chain(super::pits::NORTH_GATES.iter().map(|&(x, name, opens)| {
                // (the north side's: in the fence under the bridge's inner edge where a street or
                // the garage's way runs under it, D-140's addition; made as the others are, the
                // leaves as long as the opening asks and as heavy for their size, opening the way
                // `NORTH_GATES` says)
                let wide = super::pits::NORTH_GATE_WIDE;
                let [gl, gh, gt] = GATE_LEAF;
                let leaf = [wide / 2.0 - 0.06, gh, gt];
                Gate {
                    side: 1,
                    name,
                    mid: Vec3::new(x, 0.0, h0 - 0.2),
                    out: Vec3::Z * opens,
                    along: Vec3::X,
                    wide,
                    leaf,
                    mass: GATE_MASS * leaf[0] / gl,
                    post: GATE_POST,
                }
            }))
            .collect();
        self.c.track = Some(Track {
            gates,
            line,
            forward,
            grid,
            checkpoints: checkpoints(h0),
            lap,
            // (run on in across the grass to the sound wall's face, the side the pits are on
            // since D-140, as it ran out across their lane in the bay)
            timing: [
                line[0] - side(START_SIDE).0 * (TRACK_IN - WALL_OUT),
                line[1],
            ],
        });
    }

    /// A surface across `rows` at `ds` m out, each point `y(d, th)` up, drawn and colliding as
    /// it lies, its triangles facing up (rows the ring's way, `ds` outward).
    fn ring_surface(&mut self, rows: &[Row], ds: &[f32], y: impl Fn(f32, f32) -> f32, s: &str) {
        let w = ds.len() as u32;
        let v: Vec<[f32; 3]> = rows
            .iter()
            .flat_map(|(p, o, th)| {
                let y = &y;
                ds.iter()
                    .map(move |&d| mm(*p + *o * d + Vec3::Y * y(d, *th)))
            })
            .collect();
        let mut t = Vec::new();
        for i in 0..rows.len() as u32 - 1 {
            for j in 0..w - 1 {
                let (p00, p10) = (i * w + j, (i + 1) * w + j);
                t.push([p00, p10, p10 + 1]);
                t.push([p00, p10 + 1, p00 + 1]);
            }
        }
        self.c.parts.push(Part::Surface {
            v,
            t,
            lift: 0.0,
            s: s.into(),
        });
    }

    /// A face standing up along `rows` at `d` m out, from the ground to `top(th)`, facing out
    /// (the side of a raised shelf seen from beyond it).
    fn ring_face(&mut self, rows: &[Row], d: f32, top: impl Fn(&Row) -> f32, s: &str) {
        let mut v = Vec::new();
        for r in rows {
            let p = r.0 + r.1 * d;
            v.push(mm(p));
            v.push(mm(p + Vec3::Y * top(r)));
        }
        let mut t = Vec::new();
        for i in 0..rows.len() as u32 - 1 {
            let (b0, t0, b1, t1) = (2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 3);
            // (facing out: the ring's way, then up, turned outward)
            t.push([b0, t0, b1]);
            t.push([b1, t0, t1]);
        }
        self.c.parts.push(Part::Surface {
            v,
            t,
            lift: 0.0,
            s: s.into(),
        });
    }

    /// Side `k`'s level stretch, between where its corners' slant begins: the grass (but for the
    /// gate's road), the track on the ground, the gravel, the ground past the closing wall.
    fn track_straight(&mut self, k: usize, h0: f32) {
        let (n, t) = side(k);
        let l = HW_CORNER - HW_EASE;
        let rows = |a: f32, b: f32| -> Vec<Row> {
            let m = ((b - a) / 4.5).ceil().max(1.0) as usize;
            (0..=m)
                .map(|i| (n * h0 + t * (a + (b - a) * i as f32 / m as f32), n, 0.0))
                .collect()
        };
        let grass = across(SHELF_OUT, TRACK_IN, 2);
        let mut cuts = vec![-l];
        for (_, s) in gates().into_iter().filter(|g| g.0 == k) {
            cuts.push(s - GATE_WIDE / 2.0);
            cuts.push(s + GATE_WIDE / 2.0);
        }
        // (and the pits' paving over their span inside the start's straight, D-140)
        if k == START_SIDE {
            cuts.push(-PITS_HALF);
            cuts.push(PITS_HALF);
        }
        cuts.push(l);
        for pair in cuts.chunks(2) {
            self.ring_surface(&rows(pair[0], pair[1]), &grass, |_, _| LIP, "grass");
        }
        let flat = |g: &mut Gen, d0: f32, d1: f32, y: f32, s: &str, cell: f32| {
            let (p, q) = (n * (h0 + d0) + t * -l, n * (h0 + d1) + t * l);
            g.flat(
                p.x.min(q.x),
                p.z.min(q.z),
                p.x.max(q.x),
                p.z.max(q.z),
                y,
                s,
                cell,
            );
        };
        flat(self, TRACK_IN, TRACK_OUT, 0.004, "track", 3.0);
        // (beyond the track, the gravel and the ground past the wall; on the start's side not
        // across the stand's bay, which is paved, D-136, D-140's third addition)
        let spans: Vec<(f32, f32)> = if k == START_SIDE {
            vec![(-l, BAY[0]), (BAY[1], l)]
        } else {
            vec![(-l, l)]
        };
        for (a, b) in spans {
            self.ring_surface(
                &rows(a, b),
                &across(TRACK_OUT, EDGE_SHELF, 3),
                |_, _| LIP,
                "gravel",
            );
            let (p, q) = (
                n * (h0 + EDGE_SHELF) + t * a,
                n * (h0 + EDGE_SHELF + BEYOND) + t * b,
            );
            self.flat(
                p.x.min(q.x),
                p.z.min(q.z),
                p.x.max(q.x),
                p.z.max(q.z),
                0.01,
                "earth",
                9.0,
            );
        }
    }

    /// The rows of corner `k`'s banked stretch (the end of side `k`, the corner, the start of the
    /// next side, as the highway's `banked_corner` has them), the track's slant at each, and
    /// where the corner's own rows begin and end among them.
    fn corner_rows(&self, k: usize, h0: f32) -> (Vec<Row>, usize, usize, Vec<usize>) {
        use std::f32::consts::FRAC_PI_2;
        let (c, bank) = (HW_CORNER, self.c.bank);
        let r_in = h0 - c;
        let ((n0, t0), (n1, t1)) = (side(k), side(k + 1));
        let steps = HW_EASE.ceil() as usize;
        let slant = |p: Vec3| bank_round(p, bank, TRACK_RADIUS);
        let mut rows: Vec<Row> = (0..steps)
            .map(|i| {
                let p = n0 * h0 + t0 * (c - HW_EASE + HW_EASE * i as f32 / steps as f32);
                (p, n0, slant(p))
            })
            .collect();
        let centre = (n0 + t0) * c;
        let a0 = k as f32 * FRAC_PI_2;
        let m = (r_in * FRAC_PI_2).ceil() as usize;
        let first = rows.len();
        rows.extend((0..=m).map(|i| {
            let b = a0 + FRAC_PI_2 * i as f32 / m as f32;
            let o = Vec3::new(b.cos(), 0.0, b.sin());
            // (the slant from the middle of the track, off the corner's exact ends)
            (
                centre + o * r_in,
                o,
                slant(centre + o * (r_in + TRACK_IN + 0.5 * TRACK_WIDTH)),
            )
        }));
        let last = rows.len() - 1;
        rows.extend((1..=steps).map(|i| {
            let p = n1 * h0 + t1 * (-c + HW_EASE * i as f32 / steps as f32);
            (p, n1, slant(p))
        }));
        // (every other one where the slant is its whole, each part's ends kept: rows a metre
        // apart all along the highway's inner edge made the track's corners half the city sent to
        // a page, 2.3 MB)
        let slants: Vec<f32> = rows.iter().map(|r| r.2).collect();
        let keep = thinned(&slants, bank, steps, m);
        let first = keep
            .iter()
            .position(|&i| i == first)
            .expect("the corner's first row");
        let last = keep
            .iter()
            .position(|&i| i == last)
            .expect("the corner's last row");
        (keep.iter().map(|&i| rows[i]).collect(), first, last, keep)
    }

    /// Corner `k`'s banked stretch: the grass (behind the kerb round the corner itself), the
    /// kerb, the track, the gravel shelf out past the closing wall, the ground past it; the
    /// highway's shelf's face and the track's, seen from beside them; solid under the track and
    /// its shelf all the way down.
    fn track_corner(&mut self, k: usize, h0: f32) {
        let (rows, first, last, keep) = self.corner_rows(k, h0);
        let grass = across(SHELF_OUT, TRACK_IN, 2);
        self.ring_surface(&rows[..=first], &grass, |_, _| LIP, "grass");
        self.ring_surface(
            &rows[first..=last],
            &across(SHELF_OUT, TRACK_IN - KERB_W, 2),
            |_, _| LIP,
            "grass",
        );
        self.ring_surface(&rows[last..], &grass, |_, _| LIP, "grass");
        // the kerb round the corner: up from the grass, a flat top, down to the track's edge, in
        // red and white a row apart
        let kerb = [
            TRACK_IN - KERB_W,
            TRACK_IN - KERB_W + KERB_SLOPE,
            TRACK_IN - KERB_SLOPE,
            TRACK_IN,
        ];
        let kerb_y = |d: f32, _: f32| {
            if d <= TRACK_IN - KERB_W + 1e-4 {
                LIP
            } else if d >= TRACK_IN - 1e-4 {
                0.0
            } else {
                KERB_UP
            }
        };
        // (red or white by how far round the corner a stretch's middle is, a stripe every
        // `KERB_STRIPE` m along the track's edge, whatever the rows' spacing)
        let a0 = k as f32 * std::f32::consts::FRAC_PI_2;
        let stripe = |pair: &[Row]| {
            let o = (pair[0].1 + pair[1].1).normalize();
            let b = (o.z.atan2(o.x) - a0).rem_euclid(std::f32::consts::TAU);
            ((b * TRACK_RADIUS / KERB_STRIPE).floor() as i64 % 2) as usize
        };
        for (colour, s) in [(0, "kerbred"), (1, "kerbwhite")] {
            let (mut v, mut t) = (Vec::new(), Vec::new());
            for pair in rows[first..=last]
                .windows(2)
                .filter(|pair| stripe(pair) == colour)
            {
                let base = v.len() as u32;
                for (p, o, th) in pair {
                    v.extend(
                        kerb.iter()
                            .map(|&d| mm(*p + *o * d + Vec3::Y * kerb_y(d, *th))),
                    );
                }
                let w = kerb.len() as u32;
                for j in 0..w - 1 {
                    let (p00, p10) = (base + j, base + w + j);
                    t.push([p00, p10, p10 + 1]);
                    t.push([p00, p10 + 1, p00 + 1]);
                }
            }
            self.c.parts.push(Part::Surface {
                v,
                t,
                lift: 0.0,
                s: s.into(),
            });
        }
        // the track, rising outward from its inner edge
        // (six strips across, 2.7 m: four, 4 m, made each strip between rows that slant
        // differently fold more along its diagonal, and a car round the corner at 140 km/h was
        // jolted 13.0 m/s² as a snapshot sees it, against 7.6 with six)
        self.ring_surface(&rows, &across(TRACK_IN, TRACK_OUT, 6), height, "track");
        // the gravel beyond it, rising on at its slant out past the closing wall
        self.ring_surface(
            &rows,
            &across(TRACK_OUT, EDGE_SHELF, 3),
            |d, th| height(d, th) + LIP,
            "gravel",
        );
        // the ground past the closing wall (drawn only: the ground's body is under it)
        self.ring_surface(
            &rows,
            &[EDGE_SHELF, EDGE_SHELF + BEYOND],
            |_, _| 0.01,
            "earth",
        );
        // the faces of the two shelves, from the ground up: the highway's (its slant as its
        // `banked_corner` has it) beyond its sound wall, and the track's beyond the closing wall
        if self.c.bank > 0.0 {
            let hw = self.highway_slants(k, h0, &keep);
            let hw_rows: Vec<Row> = rows
                .iter()
                .zip(&hw)
                .map(|(r, th)| (r.0, r.1, *th))
                .collect();
            // (up the north straight's bridge's ramps as they rise, D-140)
            self.ring_face(
                &hw_rows,
                SHELF_OUT,
                |r| HW_WIDTH * r.2.tan() + bridge_lift(r.0),
                "concrete",
            );
        }
        self.ring_face(
            &rows,
            EDGE_SHELF,
            |r| height(EDGE_SHELF, r.2) + LIP,
            "concrete",
        );
        // solid under the track and under its shelf, down to below the ground, its top
        // `SOLID_UNDER` m under the surface (as the highway's, `banked_grid`)
        let at = |r: &Row, d: f32, lip: f32| {
            r.0 + r.1 * d + Vec3::Y * (height(d, r.2) + lip - SOLID_UNDER)
        };
        let below = Vec3::Y * -8.0;
        for pair in rows.windows(2) {
            let (r0, r1) = (&pair[0], &pair[1]);
            for (d0, d1, lip) in [(TRACK_IN, TRACK_OUT, 0.0), (TRACK_OUT, EDGE_SHELF, LIP)] {
                let tops = [
                    at(r0, d0, lip),
                    at(r0, d1, lip),
                    at(r1, d0, lip),
                    at(r1, d1, lip),
                ];
                let mut pts: Vec<[f32; 3]> = tops.iter().map(|t| (*t).into()).collect();
                pts.extend(
                    tops.iter()
                        .map(|t| -> [f32; 3] { (t.with_y(0.0) + below).into() }),
                );
                self.c.track_solids.push(pts);
            }
        }
    }

    /// The highway's slant at each row of corner `k`'s banked stretch, as its `banked_corner`
    /// takes it (from the middle of the road round the corner).
    fn highway_slants(&self, k: usize, h0: f32, keep: &[usize]) -> Vec<f32> {
        use std::f32::consts::FRAC_PI_2;
        let (c, bank) = (HW_CORNER, self.c.bank);
        let r_in = h0 - c;
        let ((n0, t0), (n1, t1)) = (side(k), side(k + 1));
        let steps = HW_EASE.ceil() as usize;
        let mut out: Vec<f32> = (0..steps)
            .map(|i| {
                bank_at(
                    n0 * h0 + t0 * (c - HW_EASE + HW_EASE * i as f32 / steps as f32),
                    bank,
                )
            })
            .collect();
        let centre = (n0 + t0) * c;
        let a0 = k as f32 * FRAC_PI_2;
        let m = (r_in * FRAC_PI_2).ceil() as usize;
        out.extend((0..=m).map(|i| {
            let b = a0 + FRAC_PI_2 * i as f32 / m as f32;
            let o = Vec3::new(b.cos(), 0.0, b.sin());
            bank_at(centre + o * (r_in + 0.5 * HW_WIDTH), bank)
        }));
        out.extend((1..=steps).map(|i| {
            bank_at(
                n1 * h0 + t1 * (-c + HW_EASE * i as f32 / steps as f32),
                bank,
            )
        }));
        keep.iter().map(|&i| out[i]).collect()
    }

    /// The track's white edge lines, a little in from each edge, all the way round: one piece
    /// along each straight's level stretch, a strip round each banked stretch.
    fn track_lines(&mut self, h0: f32) {
        let w = 0.2;
        for d in [TRACK_IN + 0.3, TRACK_OUT - 0.3] {
            for k in 0..4 {
                let (n, t) = side(k);
                let l = HW_CORNER - HW_EASE;
                let (p, q) = (
                    n * (h0 + d - w / 2.0) + t * -l,
                    n * (h0 + d + w / 2.0) + t * l,
                );
                self.flat(
                    p.x.min(q.x),
                    p.z.min(q.z),
                    p.x.max(q.x),
                    p.z.max(q.z),
                    0.03,
                    "stripe",
                    9.0,
                );
                // (round the banked stretch one strip lying 2 cm over the track, row to row)
                let (rows, _, _, _) = self.corner_rows(k, h0);
                self.ring_surface(
                    &rows,
                    &[d - w / 2.0, d + w / 2.0],
                    |dd, th| height(dd, th) + 0.02,
                    "stripe",
                );
            }
        }
    }

    /// Each gate's road: through the barrier's opening and the gravel behind it, `GATE_MOUTH` m
    /// wide, then through the sound wall's and across the grass to the track, `GATE_WIDE` m.
    fn gate_roads(&mut self, h0: f32) {
        for (k, s) in gates() {
            let (n, t) = side(k);
            for (d0, d1, half) in [
                (HW_WIDTH + HW_BARRIER.0, SHELF_OUT, GATE_MOUTH / 2.0),
                (SHELF_OUT, TRACK_IN, GATE_WIDE / 2.0),
            ] {
                let (p, q) = (
                    n * (h0 + d0) + t * (s - half),
                    n * (h0 + d1) + t * (s + half),
                );
                self.flat(
                    p.x.min(q.x),
                    p.z.min(q.z),
                    p.x.max(q.x),
                    p.z.max(q.z),
                    0.006,
                    "asphalt",
                    3.0,
                );
            }
        }
    }

    /// The closing wall beyond the gravel, the world's edge now (as the highway's sound wall was:
    /// concrete, `HW_WALL_HEIGHT` m, capped), standing on the gravel's slope round the corners
    /// (its foot a little into it, so no gap shows under its lower side); the fence over it that
    /// nothing thrown gets over; the blocks along the corners' outsides in front of it, and a
    /// concrete barrier along the straights'.
    fn edge_wall(&mut self, h0: f32) {
        let raised = |p: Vec3, c: &City| p + Vec3::Y * c.track_y(p);
        // (the stand's bay opens the wall behind the north straight, D-136, D-140's third addition: its own walls
        // round it, `pits.rs`; the barrier before it stays)
        let walls: Vec<(Vec3, Vec3)> = ring_pieces(&self.c, EDGE_MID, 4.0)
            .into_iter()
            .flat_map(|(a, b)| bay_cut(a, b).unwrap_or_else(|| vec![(a, b)]))
            .collect();
        for (i, (a, b)) in walls.into_iter().enumerate() {
            let (a, b) = (raised(a, &self.c), raised(b, &self.c));
            let (wall, cap) = if i % 2 == 1 {
                ([0.01, 0.0, 0.0], [0.0; 3])
            } else {
                ([0.0; 3], [0.01; 3])
            };
            // (the cap a centimetre past the wall at its ends: where a piece pitched up the
            // gravel meets the corner's first, the two ends shared a place)
            self.along3(
                a,
                b,
                EDGE_THICK,
                -0.15,
                HW_WALL_HEIGHT,
                0.06,
                "concrete",
                wall,
            );
            self.along3(
                a,
                b,
                EDGE_THICK + 0.2,
                HW_WALL_HEIGHT,
                HW_WALL_HEIGHT + 0.15,
                0.07,
                "concrete",
                cap,
            );
            let (_, q, up) = upright(a, b);
            let mid = (a + b) / 2.0 + up * ((HW_WALL_HEIGHT + EDGE_FENCE) / 2.0);
            self.c.fences.push((
                mid.into(),
                [
                    (b - a).length() / 2.0 + 0.06,
                    (EDGE_FENCE - HW_WALL_HEIGHT) / 2.0,
                    0.2,
                ],
                [q.x, q.y, q.z, q.w],
            ));
        }
        // the blocks round each corner itself, on the gravel, a few centimetres apart
        use std::f32::consts::FRAC_PI_2;
        let d = EDGE_IN - 0.05 - BLOCK[2] / 2.0;
        let r = h0 - HW_CORNER + d;
        let m = ((r * FRAC_PI_2) / BLOCK[0]).round() as usize;
        for k in 0..4 {
            let (n0, t0) = side(k);
            let centre = (n0 + t0) * HW_CORNER;
            let a0 = k as f32 * FRAC_PI_2;
            let at = |i: usize| {
                let b = a0 + FRAC_PI_2 * i as f32 / m as f32;
                centre + Vec3::new(b.cos(), 0.0, b.sin()) * r
            };
            for i in 0..m {
                let (a, b) = (raised(at(i), &self.c), raised(at(i + 1), &self.c));
                let s = if i % 2 == 0 { "kerbred" } else { "kerbwhite" };
                self.along3(a, b, BLOCK[2], -0.15, LIP + BLOCK[1], -0.02, s, [0.0; 3]);
            }
        }
        // the barrier along each straight, the ease into its corners too: a plain concrete wall
        // as the highway's barrier, its road side straight up
        let d = EDGE_IN - 0.05 - BARRIER[0] / 2.0;
        let on_straight = |p: Vec3| {
            (0..4).any(|k| {
                let (n, t) = side(k);
                p.dot(n) > HW_CORNER && p.dot(t).abs() <= HW_CORNER + 1e-3
            })
        };
        // (cut for the way in on foot to the stand's bay, D-140's fourth addition)
        let pieces: Vec<(Vec3, Vec3)> = ring_pieces(&self.c, d, 4.0)
            .into_iter()
            .filter(|(a, b)| on_straight(*a) && on_straight(*b))
            .flat_map(|(a, b)| span_cut(a, b, BAY_GAP).unwrap_or_else(|| vec![(a, b)]))
            .collect();
        for (i, (a, b)) in pieces.into_iter().enumerate() {
            let (a, b) = (raised(a, &self.c), raised(b, &self.c));
            let skin = if i % 2 == 1 {
                [0.01, 0.01, 0.0]
            } else {
                [0.0; 3]
            };
            self.along3(
                a,
                b,
                BARRIER[0],
                -0.15,
                LIP + BARRIER[1],
                0.04,
                "concrete",
                skin,
            );
        }
    }

    /// The floodlights: a mast outside the closing wall every `MAST_EVERY` m or so round the ring,
    /// its arm in over the wall and the gravel, its lamp shining down on the track.
    fn masts(&mut self, h0: f32) {
        let (colour, i, range) = FLOOD;
        for (a, _, n) in ring(h0, EDGE_MID + MAST_OUT, MAST_EVERY, MAST_EVERY) {
            // (none in the stand's bay, D-136, D-140's third addition: its buildings carry its lights)
            if in_bay(a, 2.0) {
                continue;
            }
            let top = Vec3::new(a.x, MAST_HIGH, a.z);
            self.bx(
                a.x - 0.2,
                0.0,
                a.z - 0.2,
                a.x + 0.2,
                MAST_HIGH + 0.2,
                a.z + 0.2,
                "metal",
                3.0,
            );
            let head = top - n * MAST_ARM;
            self.along3(top, head + n * 0.4, 0.2, -0.1, 0.1, 0.0, "metal", [0.0; 3]);
            // the lamp: a dark housing, its glass lit underneath
            let (hx, hz) = (head.x, head.z);
            self.bx(
                hx - 0.5,
                MAST_HIGH - 0.25,
                hz - 0.5,
                hx + 0.5,
                MAST_HIGH + 0.15,
                hz + 0.5,
                "metal",
                3.0,
            );
            self.e_box(
                STEADY,
                hx - 0.42,
                MAST_HIGH - 0.32,
                hz - 0.42,
                hx + 0.42,
                MAST_HIGH - 0.26,
                hz + 0.42,
                colour,
            );
            self.light(
                hx,
                MAST_HIGH - 0.45,
                hz,
                colour,
                i,
                range,
                STEADY,
                Lo {
                    dir: Some([0.0, -1.0, 0.0]),
                    co: 0.3,
                    ci: 0.75,
                    halo: Some(4.0),
                    ..Lo::default()
                },
            );
        }
    }

    /// The start and finish line across the north straight, chequered, and the grid's boxes
    /// behind it: the line's ends, the way the race runs, the boxes.
    #[allow(clippy::type_complexity)]
    fn start(&mut self, h0: f32) -> ([Vec3; 2], Vec3, Vec<(Vec3, Vec3)>) {
        let (n, t) = side(START_SIDE);
        let at = |along: f32, d: f32| n * (h0 + d) + t * along;
        // the line: a metre's squares across the track, two rows of them, a centimetre over the
        // edge lines it crosses
        let cells = TRACK_WIDTH.round() as usize;
        for row in 0..2 {
            for j in 0..cells {
                let d0 = TRACK_IN + TRACK_WIDTH * j as f32 / cells as f32;
                let d1 = TRACK_IN + TRACK_WIDTH * (j + 1) as f32 / cells as f32;
                let (a0, a1) = (START_ALONG + row as f32 - 1.0, START_ALONG + row as f32);
                let (p, q) = (at(a0, d0), at(a1, d1));
                let s = if (row + j) % 2 == 0 { "stripe" } else { "char" };
                self.flat(
                    p.x.min(q.x),
                    p.z.min(q.z),
                    p.x.max(q.x),
                    p.z.max(q.z),
                    0.04,
                    s,
                    9.0,
                );
            }
        }
        // the grid: two abreast, the outside one 4 m further back, 8 m between rows; each box a
        // bar across its front and two lines down its sides
        let mut grid = Vec::new();
        for g in 0..GRID {
            let lane = if g % 2 == 0 { -1.0 } else { 1.0 };
            let back = 6.0 + 4.0 * g as f32;
            let d = TRACK_IN + TRACK_WIDTH / 2.0 + lane * 4.0;
            let front = START_ALONG - 1.0 - back;
            let mut line = |a0: f32, a1: f32, d0: f32, d1: f32| {
                let (p, q) = (at(a0, d0), at(a1, d1));
                self.flat(
                    p.x.min(q.x),
                    p.z.min(q.z),
                    p.x.max(q.x),
                    p.z.max(q.z),
                    0.03,
                    "stripe",
                    9.0,
                );
            };
            line(front - 0.2, front, d - 1.4, d + 1.4);
            line(front - 3.5, front - 0.2, d - 1.4, d - 1.25);
            line(front - 3.5, front - 0.2, d + 1.25, d + 1.4);
            grid.push((at(front - 1.85, d), t));
        }
        let (ends, way) = start_line(h0);
        (ends, way, grid)
    }
}

/// `n` strips from `a` to `b`: their `n + 1` edges.
fn across(a: f32, b: f32, n: usize) -> Vec<f32> {
    (0..=n).map(|j| a + (b - a) * j as f32 / n as f32).collect()
}

/// Which of a banked stretch's rows (`steps` along each straight's ease, `m + 1` round the
/// corner, as `banked_corner` lays them, slanted `slants`) the track keeps: every one where the
/// slant comes in or goes (it or a neighbour short of the whole `bank`), every other one where it
/// is whole, each part's ends.
fn thinned(slants: &[f32], bank: f32, steps: usize, m: usize) -> Vec<usize> {
    let parts = [
        (0, steps - 1),
        (steps, steps + m),
        (steps + m + 1, 2 * steps + m),
    ];
    let easing = |i: usize| {
        let lo = i.saturating_sub(1);
        let hi = (i + 1).min(slants.len() - 1);
        slants[lo..=hi].iter().any(|&th| th < bank)
    };
    let mut keep = Vec::new();
    for (a, b) in parts {
        for i in a..=b {
            if i == a || i == b || easing(i) || (i - a) % 2 == 0 {
                keep.push(i);
            }
        }
    }
    keep
}

/// A point to the millimetre, as the page is sent it (a shorter number to send).
fn mm(p: Vec3) -> [f32; 3] {
    let r = |v: f32| (v * 1000.0).round() / 1000.0;
    [r(p.x), r(p.y), r(p.z)]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far out from the middle `p` is, along the ring's rounded square.
    fn ring_r(p: Vec3) -> f32 {
        let (x, z) = (p.x.abs(), p.z.abs());
        if x > HW_CORNER && z > HW_CORNER {
            HW_CORNER + Vec3::new(x - HW_CORNER, 0.0, z - HW_CORNER).length()
        } else {
            x.max(z)
        }
    }

    /// A box part's middle (x, z), or a turned box's.
    fn middle(p: &Part) -> Option<Vec3> {
        match p {
            Part::Box { b, .. } => Some(Vec3::new((b[0] + b[3]) / 2.0, 0.0, (b[2] + b[5]) / 2.0)),
            Part::Rbox { c, .. } => Some(Vec3::new(c[0], 0.0, c[2])),
            _ => None,
        }
    }

    #[test]
    fn the_track_rings_the_highway_through_its_gates() {
        // "race track, outside around the highway loop with gated entrances NSWE" (D-124, item 8);
        // the north one gone since the north straight is a bridge, the way through open under it
        // (D-140)
        for seed in [1987, 7, 42] {
            let c = generate(seed);
            let h0 = c.half + HW_VERGE;
            let tr = c.track.as_ref().expect("the race track");
            // its parts the town's very last
            assert!(c.track_parts > 0 && c.track_parts < c.parts.len());
            // three gates in the closing wall, one on each side but the north, and three in the
            // fence under the bridge's inner edge on the north side (D-140's addition), each where
            // its decision says
            assert_eq!(tr.gates.len(), 6);
            let mut sides: Vec<usize> = tr.gates.iter().map(|g| g.side).collect();
            sides.sort();
            assert_eq!(sides, [0, 1, 1, 1, 2, 3], "seed {seed}");
            let north: Vec<&Gate> = tr.gates.iter().filter(|g| g.side == 1).collect();
            for (g, (x, name, opens)) in north.iter().zip(pits::NORTH_GATES) {
                assert!(
                    g.name == name
                        && (g.mid - Vec3::new(x, 0.0, h0 - 0.2)).length() < 1e-3
                        && g.out == Vec3::Z * opens
                        && g.wide == pits::NORTH_GATE_WIDE,
                    "seed {seed}: the {} gate",
                    g.name
                );
            }
            for g in tr.gates.iter().filter(|g| g.side != 1) {
                let wall = h0 + HW_WIDTH + HW_BARRIER.0 + HW_WALL_GAP + 0.2;
                assert!(
                    (g.mid.dot(g.out) - wall).abs() < 1e-3,
                    "seed {seed}: {}",
                    g.name
                );
                // (at its side's middle, D-136)
                assert!(g.mid.dot(g.along).abs() < 1e-3, "seed {seed}: {}", g.name);
                // nothing of the highway's barrier, wall, cap or posts stands in its opening
                for p in &c.parts[..c.parts.len() - c.track_parts] {
                    let Some(m) = middle(p) else {
                        continue;
                    };
                    let (out, along) = (m.dot(g.out) - h0, (m - g.mid).dot(g.along));
                    let in_mouth = (HW_WIDTH..WALL_OUT).contains(&out) && along.abs() < 4.9;
                    assert!(
                        !in_mouth,
                        "seed {seed}: a part at {m} in the {} gate",
                        g.name
                    );
                }
            }
            // the gates cut the barrier and the wall with its cap on each straight, and a post
            // in each opening: the parts as they stood are kept for the game
            let cut: usize = c.uncut.iter().map(|u| u.was.len()).sum();
            assert_eq!(c.uncut.len(), 9, "seed {seed}");
            assert_eq!(cut, 12, "seed {seed}");
            // the closing wall's inner face beyond the gravel all the way round, the fence over
            // it everywhere it is, and the ground past it
            let face = ring(h0, EDGE_IN, 1.0, 1.0);
            assert!(
                face.iter()
                    .all(|(a, _, _)| (ring_r(*a) - (h0 + EDGE_IN)).abs() < 0.01)
            );
            // (the stand's bay takes the closing wall out of its span and walls itself round with
            // three walls of its own, D-136, again since D-140's third addition)
            let walls: usize = ring_pieces(&c, EDGE_MID, 4.0)
                .into_iter()
                .map(|(a, b)| bay_cut(a, b).map_or(1, |r| r.len()))
                .sum();
            assert_eq!(c.fences.len(), walls + 3);
            assert!(c.half + TRACK_GROUND > h0 + EDGE_SHELF + 20.0);
            // the corners banked as the highway's: the outer edge up round the middle of a
            // corner, the inner edge on the ground, level mid-straight; the gravel rising on at
            // the slant to the closing wall
            let d = std::f32::consts::FRAC_1_SQRT_2;
            let corner = Vec3::new(HW_CORNER, 0.0, HW_CORNER);
            let r_in = h0 - HW_CORNER;
            let outer = c.track_y(corner + Vec3::new(d, 0.0, d) * (r_in + TRACK_OUT));
            let shelf = c.track_y(corner + Vec3::new(d, 0.0, d) * (r_in + EDGE_IN));
            let up_to = (EDGE_IN - TRACK_IN) * HW_BANK.to_radians().tan();
            let inner = c.track_y(corner + Vec3::new(d, 0.0, d) * (r_in + TRACK_IN));
            let straight = c.track_y(Vec3::new(h0 + TRACK_OUT, 0.0, 0.0));
            let want = TRACK_WIDTH * HW_BANK.to_radians().tan();
            assert!(
                (outer - want).abs() < 0.01 && (shelf - up_to).abs() < 0.01,
                "{outer} {shelf}"
            );
            assert!(inner.abs() < 1e-3 && straight == 0.0);
            // its drawn surfaces face up, and the track's corners' rows lie on its slant
            for p in &c.parts[c.parts.len() - c.track_parts..] {
                if let Part::Surface { v, t, s, .. } = p {
                    if s == "concrete" {
                        continue;
                    }
                    for tri in t {
                        let [a, b, cc] = tri.map(|i| Vec3::from(v[i as usize]));
                        assert!((b - a).cross(cc - a).y > 0.0, "seed {seed}: a {s} triangle");
                    }
                }
            }
            // the start line across the north straight, between its edges, and the grid's six
            // boxes on the track behind it
            let [p, q] = tr.line;
            assert!(p.z > h0 && q.z > h0 && (p.x - q.x).abs() < 1e-3, "{p} {q}");
            assert!(((q - p).length() - TRACK_WIDTH).abs() < 1e-3);
            assert_eq!(tr.grid.len(), 6);
            for (at, way) in &tr.grid {
                let d = at.z - h0;
                assert!((TRACK_IN..TRACK_OUT).contains(&d), "{at}");
                assert!((*at - p).dot(tr.forward) < 0.0 && *way == tr.forward);
            }
            // a lap along the track's middle
            let lap: f32 = ring(h0, TRACK_IN + TRACK_WIDTH / 2.0, 1.0, 1.0)
                .iter()
                .map(|(a, b, _)| a.distance(*b))
                .sum();
            // the dealership inside the highway (D-128)
            if let Some(dl) = &c.dealer {
                assert!(dl.ground[3] < h0, "seed {seed}");
            }
            println!(
                "TRACK seed {seed}: {} parts, {} hulls, {} fence boxes; the gates at {:?}; the track {:.1} to {:.1} m out of the highway's inner edge, the closing wall's face {:.1} m from the middle; a lap on its middle {lap:.0} m; the outer edge {outer:.2} m up round a corner; the start line from ({:.1}, {:.1}) to ({:.1}, {:.1})",
                c.track_parts,
                c.track_solids.len(),
                c.fences.len(),
                tr.gates
                    .iter()
                    .map(|g| (g.name, g.mid.x, g.mid.z))
                    .collect::<Vec<_>>(),
                TRACK_IN,
                TRACK_OUT,
                h0 + EDGE_IN,
                p.x,
                p.z,
                q.x,
                q.z
            );
        }
    }

    #[test]
    fn the_start_line_says_which_way_it_was_crossed() {
        let c = generate(1987);
        let tr = c.track.as_ref().unwrap();
        let [p, q] = tr.line;
        let mid = (p + q) / 2.0;
        let f = tr.forward;
        assert_eq!(tr.crossed(mid - f * 2.0, mid + f * 2.0), Some(true));
        assert_eq!(tr.crossed(mid + f * 2.0, mid - f * 2.0), Some(false));
        assert_eq!(tr.crossed(mid - f * 2.0, mid - f * 0.5), None);
        // (beside the track on its gravel it is not the line; inside its inner edge on the grass
        // it is, the timing line run on across it to the sound wall's face, the side the pits are
        // on since D-140 as it ran out across their lane in the bay, D-136's addition; past the
        // wall's face, not)
        let off = (q - p).normalize() * (TRACK_WIDTH / 2.0 + 3.0);
        assert_eq!(tr.crossed(mid + off - f, mid + off + f), None);
        assert_eq!(tr.crossed(mid - off - f, mid - off + f), Some(true));
        let past = (q - p).normalize() * (TRACK_WIDTH / 2.0 + (TRACK_IN - WALL_OUT) + 1.0);
        assert_eq!(tr.crossed(mid - past - f, mid - past + f), None);
        // the checkpoints (D-135): one at each corner's middle in the race's order, across the
        // whole ring there from the sound wall's outer face to the closing wall's inner face,
        // the race's way over each the way round the corner
        let h0 = c.half + HW_VERGE;
        let r_in = h0 - HW_CORNER;
        let corners: Vec<usize> = tr.checkpoints.iter().map(|cp| cp.corner).collect();
        assert_eq!(corners, [1, 2, 3, 0]);
        for cp in &tr.checkpoints {
            let (n, t) = side(cp.corner);
            let centre = (n + t) * HW_CORNER;
            let [a, b] = cp.line;
            assert!(((a - centre).length() - (r_in + WALL_OUT)).abs() < 1e-3);
            assert!(((b - centre).length() - (r_in + EDGE_IN)).abs() < 1e-3);
            let o = (a - centre).normalize();
            assert!(
                (o.dot((n + t).normalize()) - 1.0).abs() < 1e-5,
                "its corner's middle"
            );
            assert!(cp.forward.dot(o).abs() < 1e-5 && cp.forward.dot(t + -n) > 0.0);
            let m = (a + b) / 2.0;
            assert!(
                crossing(cp.line, cp.forward, m - cp.forward, m + cp.forward) == Some((true, m))
            );
        }
        assert!((tr.lap - 2279.8).abs() < 0.5, "{}", tr.lap);
    }
}

#[cfg(test)]
mod sizes {
    use super::*;

    /// What the track adds to the city a page is sent (seed 1987's town, its JSON, the props not
    /// yet lifted out), by kind and slot: `cargo test -p play --release track_json_sizes --
    /// --ignored --nocapture`.
    #[test]
    #[ignore = "a measure: cargo test track_json_sizes -- --ignored --nocapture"]
    fn track_json_sizes() {
        let c = generate(1987);
        let mut by: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
        for p in &c.parts[c.parts.len() - c.track_parts..] {
            let j = serde_json::to_string(p).unwrap().len();
            let k = match p {
                Part::Surface { s, .. } => format!("surface:{s}"),
                Part::Quad { s, .. } => format!("quad:{s}"),
                Part::Rbox { s, .. } => format!("rbox:{s}"),
                Part::Box { s, .. } => format!("box:{s}"),
                _ => "other".into(),
            };
            let e = by.entry(k).or_default();
            e.0 += 1;
            e.1 += j;
        }
        for (k, (n, b)) in &by {
            println!("SIZE {k}: {n} parts, {b} bytes");
        }
        println!(
            "SIZE all {} kB; the city {} kB",
            by.values().map(|v| v.1).sum::<usize>() / 1000,
            serde_json::to_string(&c).unwrap().len() / 1000
        );
    }
}
