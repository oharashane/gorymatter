//! Raised places to step up onto (D-116). Shown that the town had nothing 0.25 to 0.6 m high to
//! step up onto (D-108's addition: sidewalks 0.15 m, the loading dock 1.2 m), the owner: "yes
//! give the town some things to climb".
//!
//! - **What**: stoops at the buildings' fronts (one sharp step, 0.3 to 0.5 m, a door over it),
//!   porches (a sharp step of 0.26 to 0.3 m onto a tread a metre deep, then 0.19 m more to the
//!   door), planters on the sidewalks (0.35 to 0.5 m, concrete, soil a little proud of the rim),
//!   raised beds behind low brick walls along the parks' fronts (0.3 to 0.4 m, a gap to walk in
//!   by), bus stops on the main streets (a platform out to the road's edge, 0.3 m over the
//!   sidewalk and 0.45 m over the road) and steps up the warehouse's loading dock at its west end
//!   (two of 0.4 m, then the dock's last 0.4 m).
//! - **Where a smart zombie's map sees them** (D-89, `smart::CLIMB`): every face that is to be
//!   stepped up stands on the map's 0.5 m grid and every top is a metre deep or more, so a cell
//!   before it and a cell past it lie level, as the map's climb asks.
//! - **Where they stand**: only on the sidewalks, the buildings' metre in front of their walls and
//!   the parks' edges, never in the roadway; not on the auto shop's block nor the middle block
//!   (the car lot, the hospital, the open spot the tests build on), and clear of everything the
//!   town stands there (posts, booths, barrels, benches, trees, rubble with room for it to settle,
//!   crates, cars, glows) and of where you start.
//! - **What they are**: concrete and brick, static as the town's buildings: a car that meets one
//!   meets something heavy and solid (the owner on what moves, D-102, named lamps, posts, signs,
//!   what sticks out of a wall and the rubble; a stoop or a planter is none of those).
//!
//! Their parts are the town's last (after the alleys' walls); the game makes them solid at the
//! first step after the alleys' walls (`Game::make_raised`), so every body is made as it was.
//! Nothing here draws from the town's random numbers.

use super::*;

/// What a raised place is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RaisedKind {
    Stoop,
    Porch,
    Planter,
    Bed,
    BusStop,
    DockSteps,
}

impl RaisedKind {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn name(self) -> &'static str {
        match self {
            RaisedKind::Stoop => "stoop",
            RaisedKind::Porch => "porch",
            RaisedKind::Planter => "planter",
            RaisedKind::Bed => "raised bed",
            RaisedKind::BusStop => "bus stop",
            RaisedKind::DockSteps => "dock steps",
        }
    }
}

/// A raised place as made: what, its footprint, the ground before its face and each rise up it
/// from there, the middle of its first face and the way out of it (toward where one steps up
/// from), and how wide the face is.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct RaisedMark {
    pub kind: RaisedKind,
    pub rect: [f32; 4],
    pub ground: f32,
    pub rises: Vec<f32>,
    pub face: Vec3,
    pub out: Vec3,
    pub width: f32,
}

impl RaisedMark {
    /// Its top over the ground before its first face (m).
    pub fn height(&self) -> f32 {
        self.rises.iter().sum()
    }

    /// Where one stands on its highest top: its middle along the face, as far in from its first
    /// face as its top is deep there (clear of the wall behind a stoop).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn stand(&self) -> Vec3 {
        let back = match self.kind {
            RaisedKind::Stoop => 0.6,
            RaisedKind::Porch => 1.6,
            RaisedKind::Planter | RaisedKind::Bed => 0.5,
            RaisedKind::BusStop => 1.5,
            RaisedKind::DockSteps => 5.5,
        };
        self.face - self.out * back + Vec3::Y * self.height()
    }
}

/// The smart zombies' grid (`smart::CELL`): faces stand on it.
const GRID: f32 = 0.5;
/// Room kept clear round a place (m), round rubble (which settles before the town starts), and
/// between two places.
const CLEAR: f32 = 0.4;
const RUBBLE_CLEAR: f32 = 1.5;
const APART: f32 = 1.0;
/// Kept this far from where players start (m).
const FROM_START: f32 = 10.0;
/// What stands this little over the ground is ground (paint, a lot's paving, a kerb).
const OVER: f32 = 0.06;
/// Only what reaches lower than this over the ground is in the way (m).
const UNDER: f32 = 2.6;
/// Chances: a building's front gets a stoop or a porch; a block's side a planter; a stoop is a
/// porch.
const FRONT_CHANCE: f64 = 0.5;
const PLANTER_CHANCE: f64 = 0.5;
const PORCH_SHARE: f64 = 0.4;
/// How many bus stops a town has.
const BUS_STOPS: usize = 3;
/// The loading dock's steps (`DOCK`, its outside platform along the factory's south wall from 4 m
/// along it, its face 4.5 m out; the factory's since D-140): x0, x1 along the wall from its west
/// end, the face of the lower step, the face of the upper, the dock's face, out from the wall.
const DOCK_STEPS: [f32; 5] = [4.5, 7.0, 8.5, 6.5, 4.5];

/// The street-side offsets (m out from the block's edge, toward the road) of each kind.
const PLANTER_O: [f32; 2] = [0.5, 1.5];
const BUS_O: [f32; 2] = [0.5, 3.0];

fn snap(v: f32) -> f32 {
    (v / GRID).round() * GRID
}

/// An axis-aligned box over the ground: x0, y0, z0, x1, y1, z1.
pub(super) type Aabb = [f32; 6];

pub(super) fn aabb(p: &Part) -> Option<Aabb> {
    let from_pts = |pts: &mut dyn Iterator<Item = Vec3>| {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for q in pts {
            lo = lo.min(q);
            hi = hi.max(q);
        }
        (lo.x <= hi.x).then_some([lo.x, lo.y, lo.z, hi.x, hi.y, hi.z])
    };
    match p {
        Part::Box { b, .. } => Some(*b),
        Part::Rbox { c, h, q, .. } => {
            let q = Quat::from_xyzw(q[0], q[1], q[2], q[3]);
            let m = glam::Mat3::from_quat(q);
            let h = Vec3::from(*h);
            let e = Vec3::new(
                m.x_axis.x.abs() * h.x + m.y_axis.x.abs() * h.y + m.z_axis.x.abs() * h.z,
                m.x_axis.y.abs() * h.x + m.y_axis.y.abs() * h.y + m.z_axis.y.abs() * h.z,
                m.x_axis.z.abs() * h.x + m.y_axis.z.abs() * h.y + m.z_axis.z.abs() * h.z,
            );
            let c = Vec3::from(*c);
            Some([
                c.x - e.x,
                c.y - e.y,
                c.z - e.z,
                c.x + e.x,
                c.y + e.y,
                c.z + e.z,
            ])
        }
        Part::Quad { p0, u, v, .. } => {
            let (p, u, v) = (Vec3::from(*p0), Vec3::from(*u), Vec3::from(*v));
            from_pts(&mut [p, p + u, p + v, p + u + v].into_iter())
        }
        Part::Cyl { x, y, z, r, h, .. } | Part::Cone { x, y, z, r, h, .. } => {
            Some([x - r, *y, z - r, x + r, y + h, z + r])
        }
        Part::Surface { v, lift, .. } => {
            from_pts(&mut v.iter().map(|p| Vec3::from(*p) + Vec3::Y * *lift))
        }
        Part::Corner { x, z, r, h, .. } => Some([x - r, 0.0, z - r, x + r, *h, z + r]),
        Part::Gone => None,
    }
}

/// What a place must stand clear of: boxes, each with the room kept round it.
pub(super) struct InTheWay {
    boxes: Vec<(Aabb, f32)>,
}

impl InTheWay {
    pub(super) fn of(c: &City) -> InTheWay {
        let mut boxes: Vec<(Aabb, f32)> = Vec::new();
        // (one for each part, in order: a part is named by its index)
        for p in &c.parts {
            let b = aabb(p).unwrap_or([0.0, -1e9, 0.0, 0.0, -1e9, 0.0]);
            let room = match p {
                Part::Rbox { s, .. } if s == "rubble" => RUBBLE_CLEAR,
                _ => CLEAR,
            };
            boxes.push((b, room));
        }
        for g in &c.glow_boxes {
            boxes.push((*g, CLEAR));
        }
        // (the lit windows and whatever else glows: each triangle's corners)
        for e in &c.emis {
            for t in e.p.chunks(9) {
                let pts = [
                    Vec3::new(t[0], t[1], t[2]),
                    Vec3::new(t[3], t[4], t[5]),
                    Vec3::new(t[6], t[7], t[8]),
                ];
                let lo = pts[0].min(pts[1]).min(pts[2]);
                let hi = pts[0].max(pts[1]).max(pts[2]);
                boxes.push(([lo.x, lo.y, lo.z, hi.x, hi.y, hi.z], CLEAR));
            }
        }
        for l in &c.lights {
            boxes.push(([l.x, l.y, l.z, l.x, l.y, l.z], CLEAR));
        }
        let round =
            |at: Vec3, r: f32, h: f32| [at.x - r, at.y, at.z - r, at.x + r, at.y + h, at.z + r];
        for k in &c.crates {
            boxes.push((
                [
                    k.x - 0.5,
                    k.y - 0.5,
                    k.z - 0.5,
                    k.x + 0.5,
                    k.y + 0.5,
                    k.z + 0.5,
                ],
                CLEAR,
            ));
        }
        for p in &c.parked {
            boxes.push((round(p.at, 3.0, 2.0), CLEAR));
        }
        for k in &c.cars {
            boxes.push((round(k.at, 2.8, 2.0), CLEAR));
        }
        for (w, _) in &c.wrecks {
            boxes.push((round(*w, 2.8, 2.0), CLEAR));
        }
        for l in &c.loose {
            // (its half sizes from its file, D-127; a drum's as the loose list first gave them,
            // its half height first, then its radius, so the places stay where they were)
            let half = loose_half(l);
            let r = half[0].max(half[2]) * 1.5;
            boxes.push((round(l.at - Vec3::Y * half[1], r, 2.0 * half[1]), CLEAR));
        }
        if let Some(m) = c.crystal {
            // (the spell circle on the ground under it)
            boxes.push((round(Vec3::new(m[0], 0.0, m[2]), 3.2, 3.0), CLEAR));
        }
        let s = Vec3::from(c.spawn);
        boxes.push((round(s, FROM_START, 2.0), 0.0));
        InTheWay { boxes }
    }

    /// Whether `rect` (x0, z0, x1, z1) on ground `y` is clear, but of the boxes `but`.
    fn clear(&self, rect: [f32; 4], y: f32, but: &[usize]) -> bool {
        self.boxes.iter().enumerate().all(|(i, (b, room))| {
            if but.contains(&i) {
                return true;
            }
            // (only what stands over the ground and under a head)
            if b[4] <= y + OVER || b[1] >= y + UNDER {
                return true;
            }
            rect[0] - room >= b[3]
                || rect[2] + room <= b[0]
                || rect[1] - room >= b[5]
                || rect[3] + room <= b[2]
        })
    }

    fn add(&mut self, rect: [f32; 4], y0: f32, y1: f32) {
        self.boxes
            .push(([rect[0], y0, rect[1], rect[2], y1, rect[3]], APART));
    }

    /// Whether the box `b` is clear of everything standing over `ground` (the slabs at or under
    /// it, the sidewalk and the paving, are what it stands on), each by its room (the
    /// billboard, D-126).
    pub(super) fn clear_box(&self, b: Aabb, ground: f32) -> bool {
        self.boxes.iter().all(|(o, room)| {
            if o[4] <= ground + OVER {
                return true;
            }
            b[0] - room >= o[3]
                || b[3] + room <= o[0]
                || b[1] - room >= o[4]
                || b[4] + room <= o[1]
                || b[2] - room >= o[5]
                || b[5] + room <= o[2]
        })
    }
}

/// A side of a block: where along it, which way it faces out, how long.
#[derive(Clone, Copy)]
struct Side {
    /// The block's corner it starts at, the way along it, the way out of the block.
    start: Vec3,
    along: Vec3,
    out: Vec3,
    len: f32,
    /// Which street it fronts (0 to 3).
    street: usize,
}

fn sides_of(b: [f32; 4], bi: usize, bj: usize) -> [Side; 4] {
    let [x0, z0, x1, z1] = b;
    [
        Side {
            start: Vec3::new(x0, 0.0, z0),
            along: Vec3::X,
            out: -Vec3::Z,
            len: x1 - x0,
            street: bj,
        },
        Side {
            start: Vec3::new(x0, 0.0, z1),
            along: Vec3::X,
            out: Vec3::Z,
            len: x1 - x0,
            street: bj + 1,
        },
        Side {
            start: Vec3::new(x0, 0.0, z0),
            along: Vec3::Z,
            out: -Vec3::X,
            len: z1 - z0,
            street: bi,
        },
        Side {
            start: Vec3::new(x1, 0.0, z0),
            along: Vec3::Z,
            out: Vec3::X,
            len: z1 - z0,
            street: bi + 1,
        },
    ]
}

/// A layout's blocks' square sides (D-180): each side of an outline that runs along x or z, whose
/// line stands on the map's grid, from its first point on the grid along it; which of the grid's
/// streets it fronts, if one (else 4).
fn layout_sides(c: &City) -> Vec<Side> {
    let mut out = Vec::new();
    let on_grid = |v: f32| ((v / GRID) - (v / GRID).round()).abs() < 0.01;
    for poly in &c.layout_blocks {
        let n = poly.len();
        for i in 0..n {
            let a = Vec3::new(poly[i][0], 0.0, poly[i][1]);
            let b = Vec3::new(poly[(i + 1) % n][0], 0.0, poly[(i + 1) % n][1]);
            let d = b - a;
            let len = d.length();
            if len < 16.0 {
                continue;
            }
            let u = d / len;
            if u.x.abs().max(u.z.abs()) < 0.9999 {
                continue;
            }
            let along = Vec3::new(u.x.round(), 0.0, u.z.round());
            // (outward: to the right of an anticlockwise outline)
            let out_way = Vec3::new(along.z, 0.0, -along.x);
            let line = if along.x != 0.0 { a.z } else { a.x };
            // (both its ends on the line: a side a hair off square, one end on the grid, would
            // set its places off it; the quarter's streets ended on a crossing, D-180's stage 4)
            let line_b = if along.x != 0.0 { b.z } else { b.x };
            if !on_grid(line) || (line - line_b).abs() > 1e-3 {
                continue;
            }
            // (its corners in order along +x or +z, the first on the grid)
            let (lo, hi) = if along.x + along.z > 0.0 {
                (a, b)
            } else {
                (b, a)
            };
            let way = along.abs();
            let s0 = (lo.dot(way) / GRID).ceil() * GRID;
            let s1 = hi.dot(way);
            let start = lo + way * (s0 - lo.dot(way));
            let street_at =
                line + if along.x != 0.0 { out_way.z } else { out_way.x } * STREET / 2.0;
            let street = c
                .streets
                .iter()
                .position(|s| (s - street_at).abs() < 0.5)
                .unwrap_or(4);
            out.push(Side {
                start,
                along: way,
                out: out_way,
                len: s1 - s0,
                street,
            });
        }
    }
    out
}

/// The rectangle (x0, z0, x1, z1) on `side` from `a0` to `a1` along it and `o0` to `o1` out from
/// the block's edge.
fn rect_on(side: &Side, a0: f32, a1: f32, o0: f32, o1: f32) -> [f32; 4] {
    let p = side.start + side.along * a0 + side.out * o0;
    let q = side.start + side.along * a1 + side.out * o1;
    [p.x.min(q.x), p.z.min(q.z), p.x.max(q.x), p.z.max(q.z)]
}

impl Gen {
    /// A solid box of the town from `y0` to `y1` over `r` (x0, z0, x1, z1).
    fn slab(&mut self, r: [f32; 4], y0: f32, y1: f32, s: &str) {
        self.bx(r[0], y0, r[1], r[2], y1, r[3], s, 3.0);
    }

    /// The raised places (see the module's note), on the town's `blocks` (`sw` the sidewalks'
    /// width), from numbers of their own.
    pub(super) fn raised(&mut self, blocks: &[[f32; 4]], sw: f32) {
        let mut r = Rng(self.c.seed ^ 0x51ed_270b);
        let mut way = InTheWay::of(&self.c);
        let ground = KERB_HEIGHT;
        let n = (blocks.len() as f64).sqrt().round() as usize;
        // (a layout's blocks but the places' two are its plan's, D-180: their square sides below)
        let layout = !self.c.layout_blocks.is_empty();
        // (the places' blocks where their sites set them, the town's turn with them, D-180's
        // stage 4: `blocks` are the grid's places, and what stood on block k stands where its site
        // took it)
        let (court, middle) = (self.c.sites.court, self.c.sites.middle);
        let same = |a: [f32; 4], b: [f32; 4]| (0..4).all(|i| (a[i] - b[i]).abs() < 0.01);
        let kept = [court.rect(blocks[1]), middle.rect(blocks[n + 1])];
        let gone = move |b: &[f32; 4]| layout && !kept.iter().any(|k| same(*k, *b));
        let skip = |_k: usize, b: &[f32; 4]| {
            if gone(b) {
                return true;
            }
            let inside = |q: [f32; 4]| q[0] >= b[0] && q[2] <= b[2] && q[1] >= b[1] && q[3] <= b[3];
            inside(court.rect(PLACES_BLOCK))
                || inside(middle.rect(CAR_LOT))
                || inside(middle.rect(HOSPITAL))
        };
        let mut marks: Vec<RaisedMark> = Vec::new();

        // ---- the buildings' fronts: a stoop or a porch, a door over it
        // (a building's front: its first box, standing on the block, a metre in from the block's
        // edge, as `building` makes it)
        let mut fronts: Vec<(usize, Side, f32, f32, String)> = Vec::new();
        for (k, b) in blocks.iter().enumerate() {
            if skip(k, b) {
                continue;
            }
            let sides = sides_of(*b, k / n, k % n);
            for (i, p) in self.c.parts.iter().enumerate() {
                let Part::Box { b: f, s, .. } = p else {
                    continue;
                };
                if !s.starts_with("facade")
                    || (f[1] - ground).abs() > 0.01
                    || f[4] - f[1] < 3.0
                    || f[3] - f[0] < 5.5
                    || f[5] - f[2] < 5.5
                    || f[0] < b[0]
                    || f[3] > b[2]
                    || f[2] < b[1]
                    || f[5] > b[3]
                {
                    continue;
                }
                for side in &sides {
                    // (its wall's line, out from the block's edge: -1 is a front)
                    let wall = match (side.out.x as i32, side.out.z as i32) {
                        (0, -1) => side.start.z - f[2],
                        (0, 1) => f[5] - side.start.z,
                        (-1, 0) => side.start.x - f[0],
                        _ => f[3] - side.start.x,
                    };
                    if (wall + 1.0).abs() > 0.01 {
                        continue;
                    }
                    let (a0, a1) = if side.along == Vec3::X {
                        (f[0] - side.start.x, f[3] - side.start.x)
                    } else {
                        (f[2] - side.start.z, f[5] - side.start.z)
                    };
                    fronts.push((i, *side, a0, a1, s.clone()));
                }
            }
        }
        for (i, side, a0, a1, s) in fronts {
            if r.next() >= FRONT_CHANCE {
                continue;
            }
            let porch = r.next() < PORCH_SHARE;
            let wide = if porch {
                [3.0, 3.5, 4.0][(r.next() * 3.0) as usize]
            } else {
                [2.0, 2.5, 3.0][(r.next() * 3.0) as usize]
            };
            let rises = if porch {
                vec![[0.26, 0.28, 0.3][(r.next() * 3.0) as usize], 0.19]
            } else {
                vec![[0.3, 0.35, 0.4, 0.45, 0.5][(r.next() * 5.0) as usize]]
            };
            // (where along its wall: a few tries, clear of what stands there)
            let mut done = false;
            for _ in 0..6 {
                if done {
                    break;
                }
                let lo = a0 + 1.5;
                let hi = a1 - 1.5 - wide;
                if hi < lo {
                    break;
                }
                let s0 = snap(lo + r.next() as f32 * (hi - lo));
                let s1 = s0 + wide;
                let out_to = if porch { 1.0 } else { 0.0 };
                // (clear in front of the wall: the stoop's own room, the building aside)
                let foot = rect_on(&side, s0, s1, -0.95, out_to);
                if !way.clear(foot, ground, &[i]) {
                    continue;
                }
                let into = rect_on(&side, s0, s1, -1.05, out_to);
                let h1 = ground + rises[0];
                self.slab(into, ground, h1, "concrete");
                let top = if porch {
                    let back = rect_on(&side, s0, s1, -1.05, 0.0);
                    let h2 = h1 + rises[1];
                    self.slab(back, h1, h2, "concrete");
                    h2
                } else {
                    h1
                };
                // the door: a dark panel on the wall over the step, 2 cm proud of it
                let mid = (s0 + s1) / 2.0;
                let d = side.start + side.along * (mid - 0.55) + side.out * (-1.0 + 0.02);
                let trim = s.replace("facade", "trim");
                self.facing(
                    [d.x, top + 0.02, d.z],
                    (side.along * 1.1).into(),
                    [0.0, 2.1, 0.0],
                    side.out.into(),
                    &trim,
                    3.0,
                );
                way.add(foot, ground, top);
                let face_o = out_to;
                let face = side.start + side.along * mid + side.out * face_o + Vec3::Y * ground;
                marks.push(RaisedMark {
                    kind: if porch {
                        RaisedKind::Porch
                    } else {
                        RaisedKind::Stoop
                    },
                    rect: into,
                    ground,
                    rises: rises.clone(),
                    face,
                    out: side.out,
                    width: wide,
                });
                done = true;
            }
        }

        // ---- the parks' fronts: a raised bed behind a low brick wall, a gap to walk in by
        // (a park's ground: dirt laid flat half a metre in from its lot)
        let parks: Vec<[f32; 4]> = self
            .c
            .parts
            .iter()
            .filter_map(|p| match p {
                Part::Quad { p0, u, v, s, .. }
                    if s == "dirt"
                        && (p0[1] - 0.17).abs() < 0.001
                        && u[1] == 0.0
                        && v[1] == 0.0 =>
                {
                    let (a, b) = (
                        Vec3::from(*p0),
                        Vec3::from(*p0) + Vec3::from(*u) + Vec3::from(*v),
                    );
                    Some([
                        a.x.min(b.x) - 0.5,
                        a.z.min(b.z) - 0.5,
                        a.x.max(b.x) + 0.5,
                        a.z.max(b.z) + 0.5,
                    ])
                }
                _ => None,
            })
            .collect();
        for (k, b) in blocks.iter().enumerate() {
            if skip(k, b) {
                continue;
            }
            for lot in parks.iter().filter(|l| {
                l[0] >= b[0] - 0.01
                    && l[2] <= b[2] + 0.01
                    && l[1] >= b[1] - 0.01
                    && l[3] <= b[3] + 0.01
            }) {
                // (one of its fronts, the first the numbers pick)
                let pick = (r.next() * 4.0) as usize;
                let mut sides = sides_of(*b, k / n, k % n);
                sides.rotate_left(pick);
                let mut walled = false;
                for side in sides {
                    if walled {
                        break;
                    }
                    // (a front of the park: its lot's edge on the block's)
                    let (edge, a0, a1) = match (side.out.x as i32, side.out.z as i32) {
                        (0, -1) => (lot[1] - b[1], lot[0] - b[0], lot[2] - b[0]),
                        (0, 1) => (b[3] - lot[3], lot[0] - b[0], lot[2] - b[0]),
                        (-1, 0) => (lot[0] - b[0], lot[1] - b[1], lot[3] - b[1]),
                        _ => (b[2] - lot[2], lot[1] - b[1], lot[3] - b[1]),
                    };
                    if edge.abs() > 0.01 || a1 - a0 < 12.0 {
                        continue;
                    }
                    let rise = [0.3, 0.35, 0.4][(r.next() * 3.0) as usize];
                    let (s0, s1) = (snap(a0 + 2.0), snap(a1 - 2.0));
                    let mid = snap((s0 + s1) / 2.0);
                    for (p, q) in [(s0, mid - 1.5), (mid + 1.5, s1)] {
                        if q - p < 3.0 {
                            continue;
                        }
                        let foot = rect_on(&side, p, q, -1.0, 0.0);
                        if !way.clear(foot, ground, &[]) {
                            continue;
                        }
                        self.bed(foot, ground, rise, "brick");
                        way.add(foot, ground, ground + rise);
                        walled = true;
                        marks.push(RaisedMark {
                            kind: RaisedKind::Bed,
                            rect: foot,
                            ground,
                            rises: vec![rise],
                            face: side.start + side.along * ((p + q) / 2.0) + Vec3::Y * ground,
                            out: side.out,
                            width: q - p,
                        });
                    }
                }
            }
        }

        // ---- planters along the sidewalks
        for (k, b) in blocks.iter().enumerate() {
            if skip(k, b) {
                continue;
            }
            for side in sides_of(*b, k / n, k % n) {
                if r.next() >= PLANTER_CHANCE {
                    continue;
                }
                let long = [2.0, 2.5, 3.0][(r.next() * 3.0) as usize];
                let rise = [0.3, 0.35, 0.4, 0.45][(r.next() * 4.0) as usize];
                for _ in 0..8 {
                    let a = snap(6.0 + r.next() as f32 * (side.len - 12.0 - long));
                    let foot = rect_on(&side, a, a + long, PLANTER_O[0], PLANTER_O[1]);
                    if !way.clear(foot, ground, &[]) {
                        continue;
                    }
                    self.bed(foot, ground, rise, "concrete");
                    way.add(foot, ground, ground + rise);
                    marks.push(RaisedMark {
                        kind: RaisedKind::Planter,
                        rect: foot,
                        ground,
                        rises: vec![rise],
                        face: side.start
                            + side.along * (a + long / 2.0)
                            + side.out * PLANTER_O[1]
                            + Vec3::Y * ground,
                        out: side.out,
                        width: long,
                    });
                    break;
                }
            }
        }

        // (and along a layout's blocks' square sides, D-180: a chance of one every 25 m of side, its
        // blocks having no fronts of buildings to step up to as it is made)
        // (the quarter's patchwork has few square sides, only its square block's and the places':
        // a planter tried on every 18 m of them, D-180's stage 4b addition)
        let few = self.c.layout == super::layouts::Layout::Quarter;
        let (every, chance) = if few {
            (18.0, 1.0)
        } else {
            (25.0, PLANTER_CHANCE)
        };
        for whole in layout_sides(&self.c) {
            let pieces = (whole.len / every).floor().max(1.0) as usize;
            for k in 0..pieces {
                let piece = whole.len / pieces as f32;
                let side = Side {
                    start: whole.start + whole.along * snap(k as f32 * piece),
                    len: piece,
                    ..whole
                };
                if r.next() >= chance || side.len < 16.0 {
                    continue;
                }
                let long = [2.0, 2.5, 3.0][(r.next() * 3.0) as usize];
                let rise = [0.3, 0.35, 0.4, 0.45][(r.next() * 4.0) as usize];
                for _ in 0..8 {
                    let a = snap(6.0 + r.next() as f32 * (side.len - 12.0 - long));
                    let foot = rect_on(&side, a, a + long, PLANTER_O[0], PLANTER_O[1]);
                    if !way.clear(foot, ground, &[]) {
                        continue;
                    }
                    self.bed(foot, ground, rise, "concrete");
                    way.add(foot, ground, ground + rise);
                    marks.push(RaisedMark {
                        kind: RaisedKind::Planter,
                        rect: foot,
                        ground,
                        rises: vec![rise],
                        face: side.start
                            + side.along * (a + long / 2.0)
                            + side.out * PLANTER_O[1]
                            + Vec3::Y * ground,
                        out: side.out,
                        width: long,
                    });
                    break;
                }
            }
        }

        // ---- bus stops on the main streets: a platform out to the road's edge
        let mut sides: Vec<Side> = Vec::new();
        for (k, b) in blocks.iter().enumerate() {
            if skip(k, b) {
                continue;
            }
            for side in sides_of(*b, k / n, k % n) {
                if side.street == 1 || side.street == 2 {
                    sides.push(side);
                }
            }
        }
        sides.extend(
            layout_sides(&self.c)
                .into_iter()
                .filter(|s| (s.street == 1 || s.street == 2) && s.len >= 24.0),
        );
        let mut stops = 0;
        let mut used: Vec<usize> = Vec::new();
        let mut tries = 0;
        while stops < BUS_STOPS && tries < 40 && !sides.is_empty() {
            tries += 1;
            let k = (r.next() * sides.len() as f64) as usize % sides.len();
            if used.contains(&k) {
                continue;
            }
            let side = sides[k];
            let long = 5.0;
            let a = snap(8.0 + r.next() as f32 * (side.len - 16.0 - long));
            let foot = rect_on(&side, a, a + long, BUS_O[0], BUS_O[1]);
            if !way.clear(foot, ground, &[]) {
                continue;
            }
            used.push(k);
            let rise = 0.3;
            let top = ground + rise;
            self.slab(foot, 0.0, top, "concrete");
            // (a yellow line along its edge at the road)
            let stripe = rect_on(&side, a + 0.1, a + long - 0.1, sw - 0.45, sw - 0.15);
            self.flat(
                stripe[0],
                stripe[1],
                stripe[2],
                stripe[3],
                top + 0.01,
                "hazard",
                9.0,
            );
            way.add(foot, 0.0, top);
            marks.push(RaisedMark {
                kind: RaisedKind::BusStop,
                rect: foot,
                ground: 0.0,
                rises: vec![top],
                face: side.start + side.along * (a + long / 2.0) + side.out * BUS_O[1],
                out: side.out,
                width: long,
            });
            stops += 1;
        }

        // ---- the loading dock's steps, at its west end
        if self.c.outskirts.is_some() {
            let [fx, fz] = [grow::FACTORY[0], grow::FACTORY[1]];
            let [x0, x1, z_low, z_high, z_dock] = DOCK_STEPS;
            let (x0, x1) = (fx + x0, fx + x1);
            let (z_low, z_high, z_dock) = (fz - z_low, fz - z_high, fz - z_dock);
            let foot = [x0, z_low, x1, z_dock];
            if way.clear([x0, z_low, x1, z_dock - 0.5], 0.0, &[]) {
                // (each 5 cm into the dock's face, which would meet theirs)
                let lower = [x0, z_low, x1, z_dock + 0.05];
                let upper = [x0, z_high, x1, z_dock + 0.05];
                self.slab(lower, 0.0, 0.4, "concrete");
                self.slab(upper, 0.4, 0.8, "concrete");
                for (z, y) in [(z_low, 0.4), (z_high, 0.8)] {
                    self.flat(
                        x0 + 0.1,
                        z + 0.1,
                        x1 - 0.1,
                        z + 0.25,
                        y + 0.01,
                        "hazard",
                        9.0,
                    );
                }
                way.add(foot, 0.0, DOCK);
                marks.push(RaisedMark {
                    kind: RaisedKind::DockSteps,
                    rect: foot,
                    ground: 0.0,
                    rises: vec![0.4, 0.4, DOCK - 0.8],
                    face: Vec3::new((x0 + x1) / 2.0, 0.0, z_low),
                    out: -Vec3::Z,
                    width: x1 - x0,
                });
            }
        }
        self.c.raised = marks;
    }

    /// A planter or a raised bed on `r`: its rim of `s`, soil 2 cm proud of it inside (so the
    /// two tops never lie in one plane, D-94), `rise` m over `ground`.
    fn bed(&mut self, r: [f32; 4], ground: f32, rise: f32, s: &str) {
        let top = ground + rise;
        self.slab(r, ground, top, s);
        let t = 0.1;
        self.slab(
            [r[0] + t, r[1] + t, r[2] - t, r[3] - t],
            top - 0.1,
            top + 0.02,
            "dirt",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every seed the play tests build a town of.
    const SEEDS: [u32; 9] = [1987, 7, 1, 2, 3, 42, 777, 2024, 2026];

    /// Each town's raised places: how many of each kind and at what heights, every face on the
    /// smart zombies' grid, every top a metre deep or more across its face, none in the roadway
    /// (inside a block or on its sidewalk, or the dock's steps), none 0.25 m or less nor over 0.5 m
    /// at its first face but the dock's (0.4 a step), no two touching.
    #[test]
    fn the_town_has_raised_places() {
        for seed in SEEDS {
            let c = generate(seed);
            let mut by: std::collections::BTreeMap<&str, Vec<String>> = Default::default();
            for m in &c.raised {
                by.entry(m.kind.name()).or_default().push(
                    m.rises
                        .iter()
                        .map(|r| format!("{r:.2}"))
                        .collect::<Vec<_>>()
                        .join("+"),
                );
            }
            eprintln!(
                "RAISED seed {seed}: {} places, {} parts: {}",
                c.raised.len(),
                c.raised_parts,
                by.iter()
                    .map(|(k, v)| format!("{} {k} ({})", v.len(), v.join(", ")))
                    .collect::<Vec<_>>()
                    .join("; ")
            );
            if std::env::var("RAISED_LIST").is_ok_and(|v| v == seed.to_string()) {
                eprintln!("RAISED the spell circle at {:?}", c.crystal);
                for (k, m) in c.raised.iter().enumerate() {
                    eprintln!(
                        "RAISED {k}: {} {:?} m, face at ({:.1}, {:.1}) facing ({:.0}, {:.0}), {:.1} m wide; stand at ({:.1}, {:.2}, {:.1})",
                        m.kind.name(),
                        m.rises,
                        m.face.x,
                        m.face.z,
                        m.out.x,
                        m.out.z,
                        m.width,
                        m.stand().x,
                        m.stand().y,
                        m.stand().z
                    );
                }
            }
            assert!(
                c.raised.len() >= 12,
                "seed {seed}: {} places",
                c.raised.len()
            );
            for m in &c.raised {
                let on = |v: f32| ((v / GRID).round() * GRID - v).abs() < 1e-3;
                // (the face's line and the footprint's sides along it on the grid)
                let line = if m.out.x != 0.0 { m.face.x } else { m.face.z };
                assert!(on(line), "seed {seed}: {m:?} off the grid");
                let first = m.rises[0];
                match m.kind {
                    RaisedKind::DockSteps => assert!((first - 0.4).abs() < 1e-3),
                    RaisedKind::BusStop => assert!((0.25..=0.5).contains(&(first - KERB_HEIGHT))),
                    _ => assert!((0.25..=0.5).contains(&first), "seed {seed}: {m:?}"),
                }
                assert!(m.height() <= 0.5 + 1e-3 || m.kind == RaisedKind::DockSteps);
                let deep = if m.out.x != 0.0 {
                    m.rect[2] - m.rect[0]
                } else {
                    m.rect[3] - m.rect[1]
                };
                assert!(deep >= 1.0 - 1e-3, "seed {seed}: {m:?} {deep} deep");
                // (out of the roadway: within a block or on its sidewalk, 3 m round it)
                let in_a_block = c.streets.windows(2).any(|w| {
                    let (a, b) = (w[0] + 11.0 - 3.0 - 0.001, w[1] - 11.0 + 3.0 + 0.001);
                    c.streets.windows(2).any(|v| {
                        let (p, q) = (v[0] + 11.0 - 3.0 - 0.001, v[1] - 11.0 + 3.0 + 0.001);
                        m.rect[0] >= a && m.rect[2] <= b && m.rect[1] >= p && m.rect[3] <= q
                    })
                });
                assert!(
                    in_a_block || m.kind == RaisedKind::DockSteps,
                    "seed {seed}: {m:?} in the roadway"
                );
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
        }
    }
}

/// A loose thing's half sizes as the clearances were first written from the loose list: a box's
/// half extents; a cylinder's half height, then its radius, then nothing (D-127).
fn loose_half(l: &Loose) -> [f32; 3] {
    let file = gmat::thing::library()
        .get(l.file)
        .unwrap_or_else(|e| panic!("the town cannot place a {}:\n{e}", l.file));
    let built = file
        .build(&l.dims)
        .unwrap_or_else(|e| panic!("the town cannot place a {}: {e}", l.file));
    match built.first() {
        Some(b) if b.cyl => [b.half.y, b.half.x, 0.0],
        Some(b) => b.half.into(),
        None => [0.0; 3],
    }
}
