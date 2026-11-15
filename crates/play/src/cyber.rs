//! The cyber truck's look (D-52): the angular stainless-steel wedge of a pickup, drawn as flat
//! faces over the outline its file's hull has. Flat brushed-steel panels; a straight line up
//! the bonnet and the windscreen to the peak over the front seats and a straight one down the
//! roof and the covered bed to the tail; a light bar across the nose and one across the tail;
//! black flares round the wheel arches; flat covers on big wheels. No badge, no name on it.
//!
//! Heights are above the ground as it stands (its frame's centre is on the ground, as its file
//! puts it), x is its left, z its nose. Everything here rides on its one body; nothing of it is
//! physics but the outline the file gives Jolt.

use super::*;

/// Its body's half width (the hull's).
const W: f32 = 1.0;
/// Its front doorways (its file's `doorways`, D-172's addition): along (z) and up (y).
const DOORWAY_Z: [f32; 2] = [0.06, 1.20];
const DOORWAY_Y: [f32; 2] = [0.50, 1.45];
/// How deep the doorways' frames are drawn, in from the side (m).
const FRAME: f32 = 0.06;
/// The nose's top edge, where the light bar runs, and the peak over the front seats (z, up).
const NOSE: [f32; 2] = [2.84, 1.06];
const PEAK: [f32; 2] = [0.55, 1.79];
/// The tail's top edge.
const TAIL: [f32; 2] = [-2.84, 1.22];
/// The nose's and the tail's feet (z, up), and the underside's height.
const NOSE_FOOT: [f32; 2] = [2.70, 0.50];
const TAIL_FOOT: [f32; 2] = [-2.80, 0.60];
const UNDER: f32 = 0.42;
/// The body's sides come down to here between the wheels.
const SILL: f32 = 0.45;
/// Each wheel arch (along from the axle, its foot's and its top's half lengths; its top's
/// height).
const ARCH_FOOT: f32 = 0.60;
const ARCH_TOP: f32 = 0.38;
const ARCH_UP: f32 = 1.0;

/// A point on the side's bevel at `z`, `up` of the way from the beltline to the top.
fn bevel_at(z: f32, up: f32) -> Vec3 {
    let s = STATIONS
        .windows(2)
        .find(|w| z <= w[0].0 && z >= w[1].0)
        .map(|w| {
            let k = (w[0].0 - z) / (w[0].0 - w[1].0);
            w[0].1 + (w[1].1 - w[0].1) * k
        })
        .unwrap_or(W);
    let (b, t) = (belt(z), top(z));
    Vec3::new(W + (s - W) * up, b + (t - b) * up, z)
}

/// How far up the bevel (0 the beltline, 1 the top) the front doorways' head is at `z`.
fn head_up(z: f32) -> f32 {
    let (b, t) = (belt(z), top(z));
    ((DOORWAY_Y[1] - b) / (t - b)).clamp(0.0, 1.0)
}

/// How high the top is at `z`: the line up the bonnet and the windscreen to the peak, the line
/// down the roof and the bed behind it.
pub(crate) fn top(z: f32) -> f32 {
    if z >= PEAK[0] {
        NOSE[1] + (NOSE[0] - z) * (PEAK[1] - NOSE[1]) / (NOSE[0] - PEAK[0])
    } else {
        PEAK[1] - (PEAK[0] - z) * (PEAK[1] - TAIL[1]) / (PEAK[0] - TAIL[0])
    }
}

/// What a face is drawn as.
#[derive(Clone, Copy, PartialEq)]
enum Face {
    Steel,
    Glass,
    Tinted,
    Black,
}
/// The stations nose to tail: (z, the top's half width, the beltline's height, what the top
/// is from here to the next, what the sides above the beltline are).
const STATIONS: [(f32, f32, f32, Face, Face); 8] = [
    // the bonnet, its sides bevelled down to the body's
    (2.84, 1.00, 1.06, Face::Steel, Face::Steel),
    // the windscreen, the side windows
    (1.70, 0.92, 1.09, Face::Glass, Face::Tinted),
    // the roof's black strip over the peak
    (0.66, 0.74, 1.11, Face::Black, Face::Tinted),
    (0.55, 0.72, 1.11, Face::Black, Face::Tinted),
    // the rear window
    (0.42, 0.73, 1.12, Face::Glass, Face::Tinted),
    // the roof behind it, the pillars
    (-0.60, 0.84, 1.13, Face::Steel, Face::Steel),
    // the covered bed between its sails
    (-0.95, 0.90, 1.14, Face::Steel, Face::Steel),
    (-2.84, 1.00, 1.22, Face::Steel, Face::Steel),
];

/// The beltline's height at `z`, between the stations.
fn belt(z: f32) -> f32 {
    for w in STATIONS.windows(2) {
        let (a, b) = (w[0], w[1]);
        if z <= a.0 && z >= b.0 {
            return a.2 + (b.2 - a.2) * (a.0 - z) / (a.0 - b.0);
        }
    }
    if z > STATIONS[0].0 {
        STATIONS[0].2
    } else {
        STATIONS[7].2
    }
}

/// Flat faces of one colour, drawn as the page draws a beam car's (`poly`).
#[derive(Default)]
pub(crate) struct Faces {
    pub(crate) pts: Vec<Vec3>,
    pub(crate) idx: Vec<u32>,
}

impl Faces {
    pub(crate) fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3) {
        let n = self.pts.len() as u32;
        self.pts.extend([a, b, c]);
        self.idx.extend([n, n + 1, n + 2]);
    }
    pub(crate) fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }
    /// A face on the left side (x > 0) and its mirror on the right.
    fn both(&mut self, pts: &[Vec3]) {
        for s in [1.0, -1.0] {
            let p: Vec<Vec3> = pts.iter().map(|q| Vec3::new(q.x * s, q.y, q.z)).collect();
            for k in 1..p.len() - 1 {
                self.tri(p[0], p[k], p[k + 1]);
            }
        }
    }
    pub(crate) fn vis(self, mut colour: Value) -> Option<Vis> {
        if self.idx.is_empty() {
            return None;
        }
        let r = |x: f32| (x * 1000.0).round() / 1000.0;
        colour["pts"] = json!(
            self.pts
                .iter()
                .flat_map(|p| [r(p.x), r(p.y), r(p.z)])
                .collect::<Vec<_>>()
        );
        colour["idx"] = json!(self.idx);
        Some(Vis {
            kind: "poly",
            dims: [self.pts.len() as f32, 0.0, 0.0],
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            colour,
        })
    }
}

/// The stainless steel's colour, and a paint of one's own instead (the shop's, D-36).
pub(crate) const STEEL: &str = "stainless";

/// What the truck is drawn with on its body (`part` "chassis") and on each wheel ("wheel"),
/// as `dress` gives the other vehicles; `veh` its slot (its lamps light while it is driven).
pub(crate) fn dress(part: &str, veh: usize) -> Vec<Vis> {
    match part {
        "chassis" => body(veh),
        "wheel" => wheel(),
        // (its front doors, D-172's addition: brushed steel slabs over the body's sides, a black
        // handle slot near the back edge of each)
        "door_l" | "door_r" => door(if part == "door_l" { 1.0 } else { -1.0 }),
        // (its seats, seen through an open doorway: dark)
        "seat_l" | "seat_r" => vec![Vis {
            kind: "box",
            dims: [0.25, 0.06, 0.25],
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            colour: json!({ "p": 6 }),
        }],
        "seatback_l" | "seatback_r" => vec![Vis {
            kind: "box",
            dims: [0.25, 0.25, 0.04],
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            colour: json!({ "p": 6 }),
        }],
        // (and its window, tinted as the body's side windows)
        "window_l" | "window_r" => vec![Vis {
            kind: "box",
            dims: [0.012, 0.19, 0.57],
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            colour: json!({ "p": 9, "glass": "tinted" }),
        }],
        _ => Vec::new(),
    }
}

/// A front door, its `side` (1 the left): a steel slab its panel's size, a handle slot on its
/// outer face by its back edge.
fn door(side: f32) -> Vec<Vis> {
    vec![
        Vis {
            kind: "box",
            dims: [0.022, 0.31, 0.61],
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            colour: json!({ "s": STEEL, "metal": "steel" }),
        },
        Vis {
            kind: "box",
            dims: [0.004, 0.02, 0.09],
            at: Vec3::new(side * 0.022, 0.2, -0.48),
            rot: Quat::IDENTITY,
            colour: json!({ "p": 6 }),
        },
    ]
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn body(veh: usize) -> Vec<Vis> {
    let (mut steel, mut black, mut glass, mut tinted) = (
        Faces::default(),
        Faces::default(),
        Faces::default(),
        Faces::default(),
    );
    // the top and the bevels down to the beltline, station to station
    for w in STATIONS.windows(2) {
        let ((za, wa, ba, face, side), (zb, wb, bb, _, _)) = (w[0], w[1]);
        let (ta, tb) = (top(za), top(zb));
        let t = match face {
            Face::Steel => &mut steel,
            Face::Glass => &mut glass,
            Face::Tinted => &mut tinted,
            Face::Black => &mut black,
        };
        t.quad(v(wa, ta, za), v(-wa, ta, za), v(-wb, tb, zb), v(wb, tb, zb));
        let s = match side {
            Face::Steel => &mut steel,
            Face::Glass => &mut glass,
            Face::Tinted => &mut tinted,
            Face::Black => &mut black,
        };
        // (over the front doorways only above their heads: the window on each door is drawn on
        // the door, D-172's addition)
        let [dz0, dz1] = DOORWAY_Z;
        let cuts = [za, za.min(dz1).max(zb), za.min(dz0).max(zb), zb];
        for k in 0..3 {
            let (z1, z2) = (cuts[k], cuts[k + 1]);
            if z1 - z2 < 1e-4 {
                continue;
            }
            if k == 1 {
                let (u1, u2) = (head_up(z1), head_up(z2));
                s.both(&[
                    bevel_at(z1, u1),
                    bevel_at(z1, 1.0),
                    bevel_at(z2, 1.0),
                    bevel_at(z2, u2),
                ]);
            } else {
                s.both(&[
                    bevel_at(z1, 0.0),
                    bevel_at(z1, 1.0),
                    bevel_at(z2, 1.0),
                    bevel_at(z2, 0.0),
                ]);
            }
        }
        let _ = (wa, wb, ba, bb, ta, tb);
    }
    // the pillars between the side windows and at the windscreen's edges, black over the glass
    let bevel = |z: f32, up: f32| {
        // a point on the bevel at `z`, `up` of the way from the beltline to the top
        let s = STATIONS
            .windows(2)
            .find(|w| z <= w[0].0 && z >= w[1].0)
            .map(|w| {
                let k = (w[0].0 - z) / (w[0].0 - w[1].0);
                w[0].1 + (w[1].1 - w[0].1) * k
            })
            .unwrap_or(W);
        let (b, t) = (belt(z), top(z));
        v(W + (s - W) * up, b + (t - b) * up, z)
    };
    let lift = |p: Vec3, by: f32| p + Vec3::new(by, by * 0.3, 0.0);
    for (z0, z1) in [(0.06, -0.02), (1.70, 1.62)] {
        black.both(&[
            lift(bevel(z0, 0.0), 0.004),
            lift(bevel(z0, 1.0), 0.004),
            lift(bevel(z1, 1.0), 0.004),
            lift(bevel(z1, 0.0), 0.004),
        ]);
    }
    // (and up the windscreen's sides to the roof)
    black.both(&[
        lift(bevel(1.70, 0.88), 0.004),
        lift(bevel(1.70, 1.0), 0.004),
        lift(bevel(0.66, 1.0), 0.004),
        lift(bevel(0.66, 0.88), 0.004),
    ]);
    // the sides, flat, with the wheel arches cut out of them
    let arch = |axle: f32, s: f32| {
        // its outline from the end nearer the nose (s 1) or the tail (s -1) round to the other
        [
            [axle + s * ARCH_FOOT, SILL],
            [axle + s * ARCH_TOP, ARCH_UP],
            [axle - s * ARCH_TOP, ARCH_UP],
            [axle - s * ARCH_FOOT, SILL],
        ]
    };
    // (the axles, as its file has them: its wheelbase 3.81 m)
    let axle = 3.81 / 2.0;
    let front = arch(axle, 1.0);
    let rear = arch(-axle, 1.0);
    let side = |z: f32, y: f32| v(W, y, z);
    // the nose's end, from its slanted front edge back to the arch
    steel.both(&[
        side(NOSE[0], NOSE[1]),
        side(NOSE_FOOT[0], NOSE_FOOT[1]),
        side(front[0][0], front[0][1]),
        side(front[0][0], belt(front[0][0])),
    ]);
    // over each arch
    for a in [front, rear] {
        for k in 0..3 {
            let (p, q) = (a[k], a[k + 1]);
            steel.both(&[
                side(p[0], p[1]),
                side(q[0], q[1]),
                side(q[0], belt(q[0])),
                side(p[0], belt(p[0])),
            ]);
        }
    }
    // the doors between them, round the front doorway (D-172's addition: its door slab closes it,
    // drawn on its own), and the doorway's frame
    let [dz0, dz1] = DOORWAY_Z;
    let dy0 = DOORWAY_Y[0];
    steel.both(&[
        side(front[3][0], SILL),
        side(dz1, SILL),
        side(dz1, belt(dz1)),
        side(front[3][0], belt(front[3][0])),
    ]);
    steel.both(&[
        side(dz0, SILL),
        side(rear[0][0], SILL),
        side(rear[0][0], belt(rear[0][0])),
        side(dz0, belt(dz0)),
    ]);
    steel.both(&[
        side(dz1, SILL),
        side(dz0, SILL),
        side(dz0, dy0),
        side(dz1, dy0),
    ]);
    // (the opening's edges, dark and `FRAME` deep, as a door frame's: its sill, its head under the
    // roof's bevel, its jambs ahead and behind up the side and the bevel; inside them the cabin,
    // its seats and its dash, open to the eye as to a hand)
    let (h0, h1) = (bevel_at(dz0, head_up(dz0)), bevel_at(dz1, head_up(dz1)));
    let (b0, b1) = (v(W, belt(dz0), dz0), v(W, belt(dz1), dz1));
    let deep = |p: Vec3| p - Vec3::X * FRAME;
    let (s0, s1) = (v(W, dy0, dz0), v(W, dy0, dz1));
    black.both(&[s1, s0, deep(s0), deep(s1)]);
    black.both(&[h0, h1, deep(h1), deep(h0)]);
    for (a, b, c) in [(s1, b1, h1), (s0, b0, h0)] {
        black.both(&[a, b, deep(b), deep(a)]);
        black.both(&[b, c, deep(c), deep(b)]);
    }
    // the tail's end
    steel.both(&[
        side(rear[3][0], rear[3][1]),
        side(TAIL_FOOT[0], TAIL_FOOT[1]),
        side(TAIL[0], TAIL[1]),
        side(rear[3][0], belt(rear[3][0])),
    ]);
    // the black round the arches and along the sills, standing a little proud of the steel
    let out = |z: f32, y: f32| v(W + 0.008, y, z);
    for a in [front, rear] {
        for k in 0..3 {
            let (p, q) = (a[k], a[k + 1]);
            let up = |r: [f32; 2], k: usize| {
                // out from the arch by 7 cm: up over its top, along over its slanted ends
                let along = match k {
                    0 => 0.07,
                    3 => -0.07,
                    _ => 0.0,
                };
                [r[0] + along * 0.6, r[1] + 0.07]
            };
            let (pu, qu) = (up(p, k), up(q, k + 1));
            black.both(&[
                out(p[0], p[1]),
                out(q[0], q[1]),
                out(qu[0], qu[1]),
                out(pu[0], pu[1]),
            ]);
        }
    }
    black.both(&[
        out(front[3][0], SILL),
        out(rear[0][0], SILL),
        out(rear[0][0], SILL + 0.11),
        out(front[3][0], SILL + 0.11),
    ]);
    // the doors' seams: thin black lines from the sill to the beltline
    for z in [1.24, 0.02, -1.24] {
        black.both(&[
            out(z + 0.006, SILL + 0.11),
            out(z - 0.006, SILL + 0.11),
            out(z - 0.006, belt(z) - 0.01),
            out(z + 0.006, belt(z) - 0.01),
        ]);
    }
    // the nose: a black valance at its foot, steel above it to the light bar
    let nose_at = |y: f32| {
        NOSE_FOOT[0] + (y - NOSE_FOOT[1]) * (NOSE[0] - NOSE_FOOT[0]) / (NOSE[1] - NOSE_FOOT[1])
    };
    let valance = 0.64;
    black.quad(
        v(W, NOSE_FOOT[1], NOSE_FOOT[0]),
        v(-W, NOSE_FOOT[1], NOSE_FOOT[0]),
        v(-W, valance, nose_at(valance)),
        v(W, valance, nose_at(valance)),
    );
    steel.quad(
        v(W, valance, nose_at(valance)),
        v(-W, valance, nose_at(valance)),
        v(-W, NOSE[1], NOSE[0]),
        v(W, NOSE[1], NOSE[0]),
    );
    // the tail: black at its foot, the tailgate's steel above
    let tail_at = |y: f32| {
        TAIL_FOOT[0] + (y - TAIL_FOOT[1]) * (TAIL[0] - TAIL_FOOT[0]) / (TAIL[1] - TAIL_FOOT[1])
    };
    let bumper = 0.72;
    black.quad(
        v(W, TAIL_FOOT[1], TAIL_FOOT[0]),
        v(-W, TAIL_FOOT[1], TAIL_FOOT[0]),
        v(-W, bumper, tail_at(bumper)),
        v(W, bumper, tail_at(bumper)),
    );
    steel.quad(
        v(W, bumper, tail_at(bumper)),
        v(-W, bumper, tail_at(bumper)),
        v(-W, TAIL[1], TAIL[0]),
        v(W, TAIL[1], TAIL[0]),
    );
    // the underside, closed (black), up to the nose's and the tail's feet; narrower over the
    // wheels, each in a well
    let (uf, ur) = (front[0][0], rear[3][0]);
    let well = 0.66;
    let spans = [
        (uf, front[3][0], well),
        (front[3][0], rear[0][0], W),
        (rear[0][0], ur, well),
    ];
    for (z0, z1, x) in spans {
        black.quad(
            v(x, UNDER, z0),
            v(-x, UNDER, z0),
            v(-x, UNDER, z1),
            v(x, UNDER, z1),
        );
    }
    for a in [front, rear] {
        let (z0, z1) = (a[0][0], a[3][0]);
        // its inner wall, its roof, its ends following the arch's slanted ones
        black.both(&[
            v(well, UNDER, z0),
            v(well, UNDER, z1),
            v(well, ARCH_UP, z1),
            v(well, ARCH_UP, z0),
        ]);
        black.both(&[
            v(well, ARCH_UP, a[1][0]),
            v(well, ARCH_UP, a[2][0]),
            v(W, ARCH_UP, a[2][0]),
            v(W, ARCH_UP, a[1][0]),
        ]);
        for (p, q) in [(a[0], a[1]), (a[3], a[2])] {
            black.both(&[
                v(well, UNDER, p[0]),
                v(W, p[1], p[0]),
                v(W, q[1], q[0]),
                v(well, q[1], q[0]),
            ]);
        }
    }
    black.quad(
        v(W, UNDER, uf),
        v(-W, UNDER, uf),
        v(-W, NOSE_FOOT[1], NOSE_FOOT[0]),
        v(W, NOSE_FOOT[1], NOSE_FOOT[0]),
    );
    black.quad(
        v(W, UNDER, ur),
        v(-W, UNDER, ur),
        v(-W, TAIL_FOOT[1], TAIL_FOOT[0]),
        v(W, TAIL_FOOT[1], TAIL_FOOT[0]),
    );
    // the gaps under the doors between the underside and the sills, black
    black.both(&[
        v(W, UNDER, front[3][0]),
        v(W, UNDER, rear[0][0]),
        v(W, SILL, rear[0][0]),
        v(W, SILL, front[3][0]),
    ]);
    // the cab's back wall, behind the rear seats (what the rear window shows)
    let back = -0.95;
    black.quad(
        v(0.98, UNDER, back),
        v(-0.98, UNDER, back),
        v(-0.9, top(back), back),
        v(0.9, top(back), back),
    );
    // the bed's cover: a few seams across it
    for z in [-1.40, -1.85, -2.30] {
        let (y, half) = (top(z) + 0.004, 0.97);
        black.quad(
            v(half, y, z + 0.008),
            v(-half, y, z + 0.008),
            v(-half, y, z - 0.008),
            v(half, y, z - 0.008),
        );
    }
    let mut out = Vec::new();
    // (brushed stainless, drawn as metal where the page can afford it, D-164)
    out.extend(steel.vis(json!({ "s": STEEL, "metal": "steel" })));
    out.extend(black.vis(json!({ "p": 6 })));
    out.extend(glass.vis(json!({ "p": 9, "glass": true })));
    out.extend(tinted.vis(json!({ "p": 9, "glass": "tinted" })));
    let piece = |at: Vec3, half: [f32; 3], rot: Quat, colour: Value| Vis {
        kind: "box",
        dims: half,
        at,
        rot,
        colour,
    };
    // the light bars: one across the nose's top edge, one across the tail's
    let lean = (NOSE[0] - NOSE_FOOT[0]).atan2(NOSE[1] - NOSE_FOOT[1]);
    out.push(piece(
        v(0.0, NOSE[1] - 0.03, nose_at(NOSE[1] - 0.03) + 0.012),
        [W - 0.06, 0.014, 0.012],
        Quat::from_rotation_x(lean),
        json!({"lamp": "head", "veh": veh}),
    ));
    let lean = (TAIL[0] - TAIL_FOOT[0]).atan2(TAIL[1] - TAIL_FOOT[1]);
    out.push(piece(
        v(0.0, TAIL[1] - 0.035, tail_at(TAIL[1] - 0.035) - 0.012),
        [W - 0.06, 0.016, 0.012],
        Quat::from_rotation_x(lean),
        json!({"lamp": "tail", "veh": veh}),
    ));
    // the mirrors, small and black, at the windscreen's foot
    for s in [1.0, -1.0] {
        out.push(piece(
            v(s * (W + 0.07), 1.20, 1.55),
            [0.06, 0.045, 0.09],
            Quat::IDENTITY,
            json!({"p": 6}),
        ));
    }
    // the dashboard under the windscreen, seen from the seat
    out.push(piece(
        v(0.0, 1.25, 1.45),
        [0.85, 0.08, 0.25],
        Quat::IDENTITY,
        json!({"p": 6}),
    ));
    out
}

/// A wheel's flat covers, one on each face (the wheel's axle is its drawn cylinder's own up).
fn wheel() -> Vec<Vis> {
    [1.0f32, -1.0]
        .iter()
        .map(|s| Vis {
            kind: "cyl",
            dims: [0.006, 0.36, 0.0],
            at: Vec3::new(0.0, s * (0.29 / 2.0 + 0.004), 0.0),
            rot: Quat::IDENTITY,
            colour: json!({"hex": "#3a3c40"}),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lot's cyber truck's slot, in a game with one player.
    fn game() -> (Game, usize, Receiver<Out>) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        g.join(tx);
        let slot = g
            .lot_slots()
            .into_iter()
            .find(|&s| g.vehs[s].model == "cyber")
            .expect("the lot's cyber truck");
        (g, slot, rx)
    }

    /// Drawn whole over its one body: the body's box itself not drawn, its faces' corners all
    /// within the hull its file gives Jolt (and the mirrors and the lamps on it), nothing that
    /// dents, both light bars, a flat cover on each face of each wheel.
    #[test]
    fn the_cyber_truck_is_drawn_whole() {
        let (g, slot, _rx) = game();
        let v = &g.vehs[slot];
        let hull = v.file.chassis.hull.clone().expect("a hull");
        let body = *v.by_body.get(&v.built.chassis).expect("its body drawn");
        let parts = &g.objs[body].parts;
        assert_eq!(parts[0].colour["hidden"], json!(true), "the box drawn");
        let (mut faces, mut lamps, mut lo, mut hi) = (0, Vec::new(), Vec3::MAX, Vec3::MIN);
        for p in parts {
            assert!(
                p.colour.get("dent").is_none(),
                "a steel unibody does not dent"
            );
            if let Some(l) = p.colour["lamp"].as_str() {
                lamps.push(l.to_string());
            }
            if p.kind != "poly" {
                continue;
            }
            let pts: Vec<f32> = serde_json::from_value(p.colour["pts"].clone()).unwrap();
            let idx: Vec<u32> = serde_json::from_value(p.colour["idx"].clone()).unwrap();
            assert_eq!(pts.len(), 3 * p.dims[0] as usize);
            assert!(idx.len() % 3 == 0 && idx.iter().all(|&i| (i as usize) < pts.len() / 3));
            faces += idx.len() / 3;
            for c in pts.chunks(3) {
                lo = lo.min(Vec3::new(c[0], c[1], c[2]));
                hi = hi.max(Vec3::new(c[0], c[1], c[2]));
            }
        }
        let (zs, ys): (Vec<f32>, Vec<f32>) = hull.iter().map(|p| (p[0], p[1])).unzip();
        let span = |v: &[f32]| {
            (
                v.iter().copied().fold(f32::MAX, f32::min),
                v.iter().copied().fold(f32::MIN, f32::max),
            )
        };
        let ((z0, z1), (y0, y1)) = (span(&zs), span(&ys));
        let half = v.file.chassis.size[0] / 2.0;
        let wheels: Vec<usize> = v
            .objs
            .iter()
            .copied()
            .filter(|&o| g.objs[o].body.is_none() && g.objs[o].sheet.is_none())
            .collect();
        let covers: Vec<usize> = wheels.iter().map(|&o| g.objs[o].parts.len() - 1).collect();
        println!(
            "LOOK: {faces} faces from {lo:.2} to {hi:.2} (its hull: z {z0} to {z1}, up {y0} to {y1}, {half} m each way); lamps {lamps:?}; covers on each wheel {covers:?}"
        );
        assert!(faces > 100);
        assert!(lo.z >= z0 - 0.01 && hi.z <= z1 + 0.01 && lo.y >= y0 - 0.01 && hi.y <= y1 + 0.01);
        assert!(lo.x >= -half - 0.01 && hi.x <= half + 0.01);
        lamps.sort();
        assert_eq!(lamps, ["head", "tail"]);
        assert_eq!(covers, [2, 2, 2, 2]);
    }

    /// For pictures (`CYBER_LOOK=path`): what its body is drawn with, and its wheels' places
    /// and covers in its frame, as JSON.
    #[test]
    #[ignore]
    fn look_dump() {
        let (mut g, slot, _rx) = game();
        for _ in 0..60 {
            g.step();
        }
        let v = &g.vehs[slot];
        let (cp, cr) = pose(&g.world, v.built.chassis).unwrap();
        let body = v.by_body[&v.built.chassis];
        let part = |p: &Vis| json!({"k": p.kind, "d": p.dims, "at": [p.at.x, p.at.y, p.at.z], "q": [p.rot.x, p.rot.y, p.rot.z, p.rot.w], "c": p.colour});
        let mut wheels = Vec::new();
        if let Ride::Car(id) = v.built.vehicle {
            let c = g.world.vehicle(id).unwrap();
            for k in 0..4 {
                let (p, q) = c.wheel_world_transform(k).unwrap();
                let p = cr.inverse() * (Vec3::new(p.x as f32, p.y as f32, p.z as f32) - cp);
                let q = cr.inverse() * Quat::from(q);
                wheels.push(json!({"at": [p.x, p.y, p.z], "q": [q.x, q.y, q.z, q.w], "r": v.file.wheels.radius, "w": v.file.wheels.width}));
            }
        }
        let out = json!({
            "body": g.objs[body].parts.iter().map(part).collect::<Vec<_>>(),
            "wheels": wheels,
            "panels": v.built.panels.iter().map(|p| {
                let (pp, pq) = pose(&g.world, p.body).unwrap();
                let (a, q) = (cr.inverse() * (pp - cp), cr.inverse() * pq);
                json!({"id": p.id, "at": [a.x, a.y, a.z], "q": [q.x, q.y, q.z, q.w], "half": [p.half.x, p.half.y, p.half.z]})
            }).collect::<Vec<_>>(),
        });
        if let Ok(path) = std::env::var("CYBER_LOOK") {
            std::fs::write(path, out.to_string()).unwrap();
        }
    }

    /// Its bay in the car lot (D-41): it stands in it; driven off, E at its spot brings a
    /// fresh one, the one driven off gone; painted at the shop, its steel takes the paint; and
    /// the terminal builds one on the pad.
    #[test]
    fn the_cyber_truck_in_the_lot_and_at_the_shop() {
        let (mut g, slot, rx) = game();
        let lot = g.city.lot.clone().unwrap();
        let bay = lot.bays.iter().position(|b| b.model == "cyber").unwrap();
        let b = lot.bays[bay].clone();
        for _ in 0..120 {
            g.step();
        }
        let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let off = (p - Vec3::from(b.at)).with_y(0.0).length();
        let f = r * Vec3::Z;
        let facing = f.x.atan2(f.z).to_degrees();
        let old = g.vehs[slot].built.chassis;
        g.enter_running(0, slot).unwrap();
        g.players[0].input.f = 1.0;
        for _ in 0..60 {
            g.step();
        }
        g.players[0].input.f = -1.0;
        for _ in 0..120 {
            g.step();
        }
        let away = (g.body_at(old) - Vec3::from(b.at)).with_y(0.0).length();
        g.players[0].input.f = 0.0;
        // (the engine off, then out by the door, D-96)
        g.out_by_door(0);
        let cid = g.players[0].character.unwrap();
        let toward = if b.heading == 0.0 { 1.0 } else { -1.0 };
        let stand = Vec3::from(b.spot) + Vec3::Z * toward * 0.6;
        let floor = g.floor_at(stand.x, stand.z, 1.5);
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(stand.with_y(floor + 0.05)))
            .unwrap();
        for _ in 0..10 {
            g.step();
        }
        // (looking at its spot, D-115)
        g.look_at(0, Vec3::from(b.spot));
        g.players[0].input.act += 1;
        g.step();
        for _ in 0..60 {
            g.step();
        }
        let gone = g.world.body(old).is_err();
        let home = (g.body_at(g.vehs[slot].built.chassis) - Vec3::from(b.at))
            .with_y(0.0)
            .length();
        let told = std::iter::from_fn(|| rx.try_recv().ok()).any(|m| match m {
            Out::Text(t) => t.contains("A fresh cyber truck"),
            _ => false,
        });
        println!(
            "LOT: the cyber truck {off:.2} m from its bay's middle, facing {facing:.1} (the bay {:.0}); driven {away:.1} m off; E at its spot: the old one gone {gone}, a {} {home:.2} m from the bay's middle, told {told}",
            b.heading, g.vehs[slot].model
        );
        assert!(off < 0.6 && ((facing - b.heading + 540.0) % 360.0 - 180.0).abs() < 5.0);
        assert!(away > 4.0 && gone && home < 0.6 && told && g.vehs[slot].model == "cyber");
        // painted: its steel faces in the paint, its glass and black as they were
        g.rebuild_vehicle(slot, Some("#c0392b".into())).unwrap();
        let body = g.vehs[slot].by_body[&g.vehs[slot].built.chassis];
        let painted = g.objs[body]
            .parts
            .iter()
            .filter(|p| p.kind == "poly" && p.colour["hex"] == "#c0392b")
            .count();
        let steel = g.objs[body]
            .parts
            .iter()
            .filter(|p| p.colour["s"] == STEEL)
            .count();
        // the terminal (the dealership's since D-128)
        let dealer = g.city.dealer.clone().unwrap();
        let near = Vec3::new(dealer.kiosk[0], 0.2, dealer.kiosk[2] - 1.0);
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(near))
            .unwrap();
        g.step();
        let n = g.vehs.len();
        g.order(
            g.players[0].id,
            shop::Order {
                order: "build".into(),
                model: Some("cyber".into()),
                paint: None,
            },
        );
        for _ in 0..120 {
            g.step();
        }
        let built = (n..g.vehs.len()).find(|&s| g.vehs[s].model == "cyber");
        let (on_pad, still, up) = built
            .and_then(|s| {
                let (p, r) = pose(&g.world, g.vehs[s].built.chassis)?;
                let v = Vec3::from(
                    g.world
                        .body(g.vehs[s].built.chassis)
                        .ok()?
                        .linear_velocity(),
                );
                Some((
                    (p - Vec3::from(dealer.pad)).with_y(0.0).length(),
                    v.length(),
                    (r * Vec3::Y).y,
                ))
            })
            .unwrap_or((f32::NAN, f32::NAN, f32::NAN));
        println!(
            "SHOP: painted, {painted} steel faces in the paint ({steel} left stainless); the terminal's cyber truck {on_pad:.2} m from the pad, moving {still:.3} m/s, upright {up:.4}"
        );
        assert!(painted == 1 && steel == 0);
        assert!(on_pad < 0.8 && still < 0.1 && up > 0.99);
    }
}
