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
    /// B: a curved high street sweeping round the south-west, five streets meeting a plaza where the
    /// middle block stood, the court house's block north of it and the middle block east.
    Crescent,
    /// C: an old town: a ring street round the middle block, streets running out across it to the
    /// town's edge, wedge-shaped blocks.
    OldTown,
    /// D: the diagonal: two families of streets crossing the town about 45 degrees off its edges,
    /// one of them a boulevard, ending in T-junctions on the edge streets and round the places;
    /// diamond and triangle blocks, everything on them turned (D-180's stage 4 addition).
    Diagonal,
    /// E: the quarter: the court house's block and the middle block side by side along the north
    /// edge with a square block of the grid's beside them, the rest a patchwork of crooked streets meeting in threes, each block the ground
    /// nearest one of a scatter of points (a Voronoi diagram), built low and close: houses and
    /// terraces (D-180's stage 4 addition).
    Quarter,
}

impl Layout {
    /// Every layout, in the rotation's order.
    pub const ALL: [Layout; 6] = [
        Layout::Grid,
        Layout::Avenue,
        Layout::Crescent,
        Layout::OldTown,
        Layout::Diagonal,
        Layout::Quarter,
    ];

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
            Layout::Crescent => "crescent",
            Layout::OldTown => "old-town",
            Layout::Diagonal => "diagonal",
            Layout::Quarter => "quarter",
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
        Layout::Crescent => {
            // (as the owner's sketch has it, D-180's stage 4: the court house's block moved north
            // of the middle, onto the grid's block between the north district's two streets, and
            // the middle block east, onto the grid's block across its east street; `sites`)
            let mut r = Rng(seed ^ 0xc7e5_ce17);
            let mut j = |m: f32| ((((r.next() as f32) * 2.0 - 1.0) * m) * 2.0).round() / 2.0;
            // the plaza in the middle, where the middle block stood: a ring of lanes round a paved
            // island, its five corners off a regular pentagon's
            let (px, pz) = (j(3.0), j(3.0));
            let rad = 16.0 + j(1.5);
            let turn = j(10.0).to_radians();
            let ring: Vec<(f32, f32)> = (0..5)
                .map(|k| {
                    let a = turn + (90.0 + 72.0 * k as f32 + j(9.0)).to_radians();
                    let rr = rad + j(2.5);
                    (px + rr * a.cos(), pz + rr * a.sin())
                })
                .collect();
            // (its corners from the north round anticlockwise: north, north-west, south-west,
            // south-east, north-east)
            let (nw, sw, se, ne) = (ring[1], ring[2], ring[3], ring[4]);
            let mut ring_line = ring.clone();
            ring_line.push(ring[0]);
            // the crescent: from the west mouth at z 41 round the south-west to the south mouth at
            // x 41, bowed 26 to 34 m toward the south-west corner off its chord
            let bow = 30.0 + j(4.0);
            let (ax, az, bx, bz) = (a, c, c, a);
            let (mx, mz) = ((ax + bx) / 2.0, (az + bz) / 2.0);
            let (dx, dz) = (bx - ax, bz - az);
            let chord = (dx * dx + dz * dz).sqrt();
            let rr = (chord * chord / 4.0 + bow * bow) / (2.0 * bow);
            let (nx, nz) = (-dz / chord, dx / chord);
            let (nx, nz) = if nx + nz > 0.0 { (nx, nz) } else { (-nx, -nz) };
            let (cx, cz) = (mx + nx * (rr - bow), mz + nz * (rr - bow));
            let (a0, a1) = ((az - cz).atan2(ax - cx), (bz - cz).atan2(bx - cx));
            let mut sweep = a1 - a0;
            while sweep > std::f32::consts::PI {
                sweep -= std::f32::consts::TAU;
            }
            while sweep < -std::f32::consts::PI {
                sweep += std::f32::consts::TAU;
            }
            let crescent: Vec<(f32, f32)> = (0..=18)
                .map(|k| {
                    let t = a0 + sweep * k as f32 / 18.0;
                    if k == 0 {
                        (ax, az)
                    } else if k == 18 {
                        (bx, bz)
                    } else {
                        (cx + rr * t.cos(), cz + rr * t.sin())
                    }
                })
                .collect();
            let (west_in, east_in) = (-36.0 + j(4.0), -10.0 + j(6.0));
            let (se_band, se_edge) = (82.0 + j(6.0), -95.0 + j(6.0));
            let line = |pts: &[(f32, f32)]| Street {
                pts: pts.iter().map(|&(x, z)| Vec3::new(x, 0.0, z)).collect(),
                half,
            };
            vec![
                // the town's edge streets
                s(&[(a, a), (a, d)], half),
                s(&[(d, a), (d, d)], half),
                s(&[(a, a), (d, a)], half),
                s(&[(a, d), (d, d)], half),
                // round the court house's block (north of the middle) and the middle block (east)
                s(&[(b, c), (b, d)], half),
                s(&[(c, a), (c, d)], half),
                s(&[(b, c), (d, c)], half),
                s(&[(c, b), (d, b)], half),
                // the plaza's ring and its five streets: two bending in from the north district's
                // streets at the court house's block's corners, one in from the west mouth at
                // z -41, one up from the middle block's south-west corner, one in from its west street
                Street {
                    pts: ring_line
                        .iter()
                        .map(|&(x, z)| Vec3::new(x, 0.0, z))
                        .collect(),
                    half: LANE,
                },
                s(&[(b, c), nw], half),
                s(&[(c, c), ne], half),
                line(&[(a, b), (-60.0, west_in), sw]),
                s(&[(c, b), se], half),
                s(
                    &[(c, east_in), ((ne.0 + se.0) / 2.0, (ne.1 + se.1) / 2.0)],
                    half,
                ),
                // the crescent
                line(&crescent),
                // the south-east: a street across its corner from the middle block's south street to
                // the east street
                s(&[(se_band, b), (d, se_edge)], half),
            ]
        }
        Layout::OldTown => {
            let mut r = Rng(seed ^ 0x01d7_0e7a);
            let mut j = |m: f32| ((((r.next() as f32) * 2.0 - 1.0) * m) * 2.0).round() / 2.0;
            // the ring: round the middle block 82 m out, halfway between its streets and the town's
            // edge, a little off round (three swells of 2 to 4 m, turned from the seed), from the
            // street at x -41 north of the court house's block round by the east to it south of the
            // block; the court house's block and the middle block inside it as they stand
            let (swell, phase) = (3.0 + j(1.0), j(60.0).to_radians());
            let rad = |t: f32| 82.0 + j0(swell, phase, t);
            let full: Vec<(f32, f32)> = (0..=72)
                .map(|k| {
                    let t = std::f32::consts::FRAC_PI_2 - std::f32::consts::TAU * k as f32 / 72.0;
                    let rr = rad(t);
                    (rr * t.cos(), rr * t.sin())
                })
                .collect();
            // (from where it leaves the street at x -41 going clockwise, by the north, to where it
            // meets it again in the south)
            let mut ring: Vec<(f32, f32)> = Vec::new();
            for w in full.windows(2) {
                let ((x0, z0), (x1, z1)) = (w[0], w[1]);
                let (in0, in1) = (x0 > b, x1 > b);
                if in0 != in1 {
                    let t = (b - x0) / (x1 - x0);
                    ring.push((b, z0 + (z1 - z0) * t));
                }
                if in1 {
                    ring.push((x1, z1));
                }
            }
            // (it starts at the north crossing: the points before it, west of the street, dropped)
            let start = ring
                .iter()
                .position(|p| (p.0 - b).abs() < 1e-3 && p.1 > 0.0)
                .unwrap_or(0);
            ring.rotate_left(start);
            let end = ring
                .iter()
                .position(|p| (p.0 - b).abs() < 1e-3 && p.1 < 0.0)
                .map_or(ring.len(), |k| k + 1);
            ring.truncate(end);
            // the streets running out to the edge, each at its own angle: three from the ring (a few
            // metres inside it, so they cross it), two from the middle block's east corners
            let from_ring = |deg: f32| {
                let t = deg.to_radians();
                let rr = rad(t) - 3.0;
                (rr * t.cos(), rr * t.sin())
            };
            let (n0, nx1) = (from_ring(90.0 + j(12.0)), j(14.0));
            let (e0, ez1) = (from_ring(j(12.0)), j(14.0));
            let (s0, sx1) = (from_ring(-90.0 + j(12.0)), j(14.0));
            let ne = 96.0 + j(8.0);
            let se = 96.0 + j(8.0);
            let nw = 96.0 + j(8.0);
            let sw = 96.0 + j(8.0);
            vec![
                // the town's edge streets
                s(&[(a, a), (a, d)], half),
                s(&[(d, a), (d, d)], half),
                s(&[(a, a), (d, a)], half),
                s(&[(a, d), (d, d)], half),
                // round the court house's block and the middle block, kept
                s(&[(a, b), (c, b)], half),
                s(&[(a, c), (c, c)], half),
                s(&[(b, a), (b, d)], half),
                s(&[(c, b), (c, c)], half),
                // the ring
                Street {
                    pts: ring.iter().map(|&(x, z)| Vec3::new(x, 0.0, z)).collect(),
                    half,
                },
                // out from the ring and the middle block's corners to the edge
                s(&[n0, (nx1, d)], half),
                s(&[e0, (d, ez1)], half),
                s(&[s0, (sx1, a)], half),
                s(&[(c, c), (ne, d)], half),
                s(&[(c, b), (se, a)], half),
                // and from the court house's block's corners across the west's blocks
                s(&[(b, c), (a, nw)], half),
                s(&[(b, b), (a, -sw)], half),
            ]
        }
        Layout::Diagonal => diagonal(seed, st),
        Layout::Quarter => quarter(seed, st),
    }
}

/// The streets kept round the places at home (the court house's block between the west edge street
/// and the street at x `b`, the middle block between `b` and `c`), and the town's four edge streets.
fn kept_core(a: f32, b: f32, c: f32, d: f32, half: f32) -> Vec<Street> {
    let s = |p: [(f32, f32); 2]| Street {
        pts: p.iter().map(|&(x, z)| Vec3::new(x, 0.0, z)).collect(),
        half,
    };
    vec![
        s([(a, a), (a, d)]),
        s([(d, a), (d, d)]),
        s([(a, a), (d, a)]),
        s([(a, d), (d, d)]),
        s([(a, b), (c, b)]),
        s([(a, c), (c, c)]),
        s([(b, b), (b, c)]),
        s([(c, b), (c, c)]),
    ]
}

/// The piece of the line through `p` along `u` inside the rect (x0, z0, x1, z1), if any (its two
/// ends' shares of `u` from `p`).
fn clip_line(p: Vec3, u: Vec3, r: [f32; 4]) -> Option<(f32, f32)> {
    let (mut t0, mut t1) = (-1e4f32, 1e4f32);
    for (o, d, lo, hi) in [(p.x, u.x, r[0], r[2]), (p.z, u.z, r[1], r[3])] {
        if d.abs() < 1e-6 {
            if o < lo || o > hi {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo - o) / d, (hi - o) / d);
        t0 = t0.max(a.min(b));
        t1 = t1.min(a.max(b));
    }
    (t1 > t0).then_some((t0, t1))
}

/// The pieces of `p`-`q` outside the rects `holes` (x0, z0, x1, z1).
fn cut_out(p: Vec3, q: Vec3, holes: &[[f32; 4]]) -> Vec<(Vec3, Vec3)> {
    let mut out = vec![(p, q)];
    for h in holes {
        let mut next = Vec::new();
        for (a, b) in out {
            let d = b - a;
            let len = d.length();
            match clip_line(a, d / len, *h) {
                Some((t0, t1)) if t1 > 0.0 && t0 < len => {
                    if t0 > 0.0 {
                        next.push((a, a + d / len * t0));
                    }
                    if t1 < len {
                        next.push((a + d / len * t1, b));
                    }
                }
                _ => next.push((a, b)),
            }
        }
        out = next;
    }
    out
}

/// A street's end moved onto the nearest of `snaps` within `reach` m (a crossing of the edge streets
/// or round the places, so no street ends a few metres from another's crossing).
fn snap(p: Vec3, snaps: &[Vec3], reach: f32) -> Vec3 {
    snaps
        .iter()
        .filter(|s| s.distance(p) < reach)
        .min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
        .copied()
        .unwrap_or(p)
}

/// The diagonal's streets (D): two families of straight streets about 45 degrees off the town's
/// edges, `spacing` apart, clipped to the edge streets and kept out of the places' blocks.
fn diagonal(seed: u32, st: &[f32]) -> Vec<Street> {
    let half = STREET / 2.0;
    let (a, b, c, d) = (st[0], st[1], st[2], st[3]);
    let mut r = Rng(seed ^ 0xd1a6_0a17);
    let mut j = |m: f32| ((((r.next() as f32) * 2.0 - 1.0) * m) * 2.0).round() / 2.0;
    let mut out = kept_core(a, b, c, d, half);
    // the places' blocks with their streets: nothing crosses them
    let core = [a, b, c, c];
    let mut snaps = Vec::new();
    for &x in st {
        for &z in st {
            if x.abs() > 100.0 || z.abs() > 100.0 || (z.abs() < 50.0 && x < 50.0) {
                snaps.push(Vec3::new(x, 0.0, z));
            }
        }
    }
    // (each family turned its own way off 45 degrees, its own spacing and phase: the second never
    // quite square to the first)
    let fam = [
        (45.0 + j(6.0), 74.0 + j(5.0), j(30.0)),
        (-45.0 + j(6.0), 78.0 + j(5.0), j(30.0)),
    ];
    // (the boulevard: one street of the first family, the one nearest the town's middle line)
    for (f, &(deg, gap, phase)) in fam.iter().enumerate() {
        let t = (deg as f32).to_radians();
        let u = Vec3::new(t.cos(), 0.0, t.sin());
        let n = Vec3::new(-u.z, 0.0, u.x);
        for k in -5..=5 {
            let o = phase + k as f32 * gap;
            let p = n * o;
            let Some((t0, t1)) = clip_line(p, u, [a, a, d, d]) else {
                continue;
            };
            let wide = f == 0 && k == 0;
            for (e0, e1) in cut_out(p + u * t0, p + u * t1, &[core]) {
                let (e0, e1) = (snap(e0, &snaps, 14.0), snap(e1, &snaps, 14.0));
                if e0.distance(e1) < 30.0 {
                    continue;
                }
                out.push(Street {
                    pts: vec![e0, e1],
                    half: if wide { half + 2.0 } else { half },
                });
            }
        }
    }
    out
}

/// The quarter's streets (E): round the places' blocks moved side by side along the north edge
/// (`sites`), and elsewhere the edges of the Voronoi diagram of a scatter of points: each block
/// the ground nearer its own point than any other, its streets meeting in threes at all angles.
fn quarter(seed: u32, st: &[f32]) -> Vec<Street> {
    let half = STREET / 2.0;
    let (a, b, c, d) = (st[0], st[1], st[2], st[3]);
    let s = |p: [(f32, f32); 2]| Street {
        pts: p.iter().map(|&(x, z)| Vec3::new(x, 0.0, z)).collect(),
        half,
    };
    let mut out = vec![
        // the town's edge streets
        s([(a, a), (a, d)]),
        s([(d, a), (d, d)]),
        s([(a, a), (d, a)]),
        s([(a, d), (d, d)]),
        // round the places' blocks, moved 82 m north onto the band along the north edge, and a
        // square block of the grid's beside them in the north-east corner (the spiders' alleys
        // want square ground: the patchwork's blocks have little)
        s([(a, c), (d, c)]),
        s([(b, c), (b, d)]),
        s([(c, c), (c, d)]),
    ];
    let core = [a, c, d, d];
    let mut snaps = Vec::new();
    for &x in st {
        for &z in st {
            if x.abs() > 100.0 || z.abs() > 100.0 || z > 0.0 {
                snaps.push(Vec3::new(x, 0.0, z));
            }
        }
    }
    // the points: a scatter over the open ground (the town but the places' band), each at least
    // `apart` from the others, from numbers of their own
    let mut r = Rng(seed ^ 0x9a27_7e12);
    let mut pts: Vec<Vec3> = Vec::new();
    let apart = 52.0;
    for _ in 0..600 {
        let p = Vec3::new(
            a + 18.0 + (r.next() as f32) * (d - a - 36.0),
            0.0,
            a + 18.0 + (r.next() as f32) * (d - a - 36.0),
        );
        let in_core = p.z > c - 22.0;
        if in_core || pts.iter().any(|q| q.distance(p) < apart) {
            continue;
        }
        pts.push(p);
    }
    // each pair's bisector, clipped to the town and by every other point's nearer half
    let mut segs: Vec<(Vec3, Vec3)> = Vec::new();
    for i in 0..pts.len() {
        for k in i + 1..pts.len() {
            let (pi, pk) = (pts[i], pts[k]);
            let m = (pi + pk) * 0.5;
            let w = (pk - pi).normalize();
            let u = Vec3::new(-w.z, 0.0, w.x);
            let Some((mut t0, mut t1)) = clip_line(m, u, [a, a, d, d]) else {
                continue;
            };
            for (l, &pl) in pts.iter().enumerate() {
                if l == i || l == k {
                    continue;
                }
                // (nearer pi than pl: (x - pi).(pl - pi) <= (|pl|^2 - |pi|^2) / 2, x = m + u t)
                let nrm = pl - pi;
                let lim = (pl.length_squared() - pi.length_squared()) / 2.0;
                let (base, rate) = (m.dot(nrm), u.dot(nrm));
                if rate.abs() < 1e-6 {
                    if base > lim {
                        t1 = t0 - 1.0;
                    }
                    continue;
                }
                let tl = (lim - base) / rate;
                if rate > 0.0 {
                    t1 = t1.min(tl);
                } else {
                    t0 = t0.max(tl);
                }
            }
            // (every piece, however short: the short ones are drawn together below, or two
            // corners of the diagram a hand apart would stand as two crossings)
            if t1 - t0 > 1e-3 {
                segs.push((m + u * t0, m + u * t1));
            }
        }
    }
    // short pieces (a crossing of four nearly) drawn to their middles: one crossing
    loop {
        let Some(i) = segs.iter().position(|(p, q)| p.distance(*q) < 14.0) else {
            break;
        };
        let (p, q) = segs.remove(i);
        let m = (p + q) * 0.5;
        for (e0, e1) in segs.iter_mut() {
            for e in [e0, e1] {
                if e.distance(p) < 0.2 || e.distance(q) < 0.2 {
                    *e = m;
                }
            }
        }
    }
    for (p, q) in segs {
        for (e0, e1) in cut_out(p, q, &[core]) {
            let (e0, e1) = (snap(e0, &snaps, 12.0), snap(e1, &snaps, 12.0));
            if e0.distance(e1) < 14.0 {
                continue;
            }
            out.push(Street {
                pts: vec![e0, e1],
                half,
            });
        }
    }
    out
}

/// The old town's ring's swell at angle `t`: three swells of `swell` m round, turned by `phase`.
fn j0(swell: f32, phase: f32, t: f32) -> f32 {
    swell * (3.0 * t + phase).sin()
}

/// Where layout `layout`'s places stand (D-180's stage 4): at home but where its plan moves them.
pub fn sites(layout: Layout, seed: u32) -> sites::Sites {
    let _ = seed;
    match layout {
        // (B as the owner's sketch has it: the court house's block north of the middle, the
        // middle block east of it, the plaza where it stood)
        Layout::Crescent => sites::Sites {
            court: sites::Site::shifted(82.0, 82.0),
            middle: sites::Site::shifted(82.0, 0.0),
            town: 0,
            hospital: sites::Site::HOME,
        },
        // (the quarter's two places side by side along the north edge, D-180's stage 4 addition)
        Layout::Quarter => sites::Sites {
            court: sites::Site::shifted(0.0, 82.0),
            middle: sites::Site::shifted(0.0, 82.0),
            town: 0,
            hospital: sites::Site::HOME,
        },
        _ => sites::Sites::default(),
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

/// An outline inset side by side, each corner where its two sides' moved lines meet. A side the
/// streets close over (it turns round) is given up and its neighbours meet instead, the shortest
/// first, until none turns round (as the streets' ground would close over it); none if what is left
/// crosses itself.
fn inset_mitre(face: &[[f32; 2]], halves: &[f32]) -> Option<Vec<[f32; 2]>> {
    // each side: a point on it, its way along, its length, its street's half width (a point between
    // two sides on one line is no corner)
    let n = face.len();
    let mut sides: Vec<(Vec3, Vec3, f32, f32)> = Vec::new();
    for i in 0..n {
        let (a, b) = (face[i], face[(i + 1) % n]);
        let d = Vec3::new(b[0] - a[0], 0.0, b[1] - a[1]);
        let len = d.length();
        if len < 1e-3 {
            continue;
        }
        let u = d / len;
        if let Some(last) = sides.last_mut()
            && last.1.dot(u) > 0.9999
            && last.3 == halves[i]
        {
            last.2 += len;
            continue;
        }
        // (two streets of different widths meeting nearly in line, a lane's ring and a street run
        // into it: one side, their chord, at the wider's half width; their moved lines would meet
        // far off)
        if let Some(last) = sides.last_mut()
            && last.1.dot(u) > 12f32.to_radians().cos()
            && last.3 != halves[i]
        {
            let end = Vec3::new(b[0], 0.0, b[1]);
            let chord = end - last.0;
            *last = (
                last.0,
                chord.normalize(),
                chord.length(),
                last.3.max(halves[i]),
            );
            continue;
        }
        sides.push((Vec3::new(a[0], 0.0, a[1]), u, len, halves[i]));
    }
    if sides.len() > 1 {
        let (f, l) = (sides[0], sides[sides.len() - 1]);
        if f.1.dot(l.1) > 0.9999 && f.3 == l.3 {
            sides[0] = (l.0, f.1, f.2 + l.2, f.3);
            sides.pop();
        } else if f.1.dot(l.1) > 12f32.to_radians().cos() && f.3 != l.3 {
            let end = f.0 + f.1 * f.2;
            let chord = end - l.0;
            sides[0] = (l.0, chord.normalize(), chord.length(), f.3.max(l.3));
            sides.pop();
        }
    }
    let corners = |sides: &[(Vec3, Vec3, f32, f32)]| -> Option<Vec<[f32; 2]>> {
        let n = sides.len();
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let (pa, u, _, ha) = sides[(i + n - 1) % n];
            let (pb, v, _, hb) = sides[i];
            let (p, q) = (
                pa + Vec3::new(-u.z, 0.0, u.x) * ha,
                pb + Vec3::new(-v.z, 0.0, v.x) * hb,
            );
            let den = u.x * v.z - u.z * v.x;
            if den.abs() < 1e-6 {
                return None;
            }
            let t = ((q.x - p.x) * v.z - (q.z - p.z) * v.x) / den;
            let m = p + u * t;
            out.push([m.x, m.z]);
        }
        Some(out)
    };
    for _ in 0..n {
        if sides.len() < 3 {
            return None;
        }
        let out = corners(&sides)?;
        let m = sides.len();
        // the sides that turned round, the shortest given up
        let flipped = (0..m)
            .filter(|&i| {
                let (a, b) = (out[i], out[(i + 1) % m]);
                (b[0] - a[0]) * sides[i].1.x + (b[1] - a[1]) * sides[i].1.z <= 0.0
            })
            .min_by(|&x, &y| sides[x].2.total_cmp(&sides[y].2));
        match flipped {
            Some(i) => {
                sides.remove(i);
            }
            None => {
                return (simple(&out) && streets::area(&out) > 0.0).then_some(out);
            }
        }
    }
    None
}

/// Whether an outline crosses itself nowhere (no two of its sides that are not neighbours meet).
fn simple(poly: &[[f32; 2]]) -> bool {
    let n = poly.len();
    let cross = |o: [f32; 2], a: [f32; 2], b: [f32; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    for i in 0..n {
        for k in i + 1..n {
            if k == i + 1 || (i == 0 && k == n - 1) {
                continue;
            }
            let (p, q) = (poly[i], poly[(i + 1) % n]);
            let (r, t) = (poly[k], poly[(k + 1) % n]);
            let (d1, d2) = (cross(p, q, r), cross(p, q, t));
            let (d3, d4) = (cross(r, t, p), cross(r, t, q));
            if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
                return false;
            }
        }
    }
    true
}

/// A lane's half width, kerb to middle (m): a lane each way of 4 m and its sidewalks.
pub const LANE: f32 = 7.0;

/// A plot this deep at least (m), and this wide: its town's buildings fit themselves to it (a building
/// a metre in from each side, a tower that does not fit left out for its forecourt).
pub const PLOT_DEEP: f32 = 15.0;
const PLOT_NARROW: f32 = 14.0;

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
const PLOT_WIDE: f32 = 22.0;

/// A run of a block's outline: sides each turning less than `RUN_TURN` off the last, together less
/// than `RUN_MOST` (a curved street's pieces one run): where it starts, its way along its chord, the
/// chord's length, how far its sides bow in over the chord (m, 0 if they bow out), and whether its
/// ends' corners are square.
struct Run {
    a: Vec3,
    u: Vec3,
    len: f32,
    bow: f32,
    square: [bool; 2],
}

/// The most a run's next side may turn off the last, and its sides altogether (degrees).
const RUN_TURN: f32 = 20.0;
const RUN_MOST: f32 = 40.0;

/// Outline `poly`'s runs (anticlockwise, from a corner that turns more than a run's side may).
fn runs(poly: &[[f32; 2]]) -> Vec<Run> {
    let n = poly.len();
    let v = |i: usize| Vec3::new(poly[i % n][0], 0.0, poly[i % n][1]);
    let way = |i: usize| (v(i + 1) - v(i)).normalize_or_zero();
    let turn = |i: usize| {
        way(i + n - 1)
            .dot(way(i))
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees()
    };
    let start = (0..n).find(|&i| turn(i) >= RUN_TURN).unwrap_or(0);
    let mut out = Vec::new();
    let mut i = start;
    while i < start + n {
        let mut k = i + 1;
        let mut total = 0.0;
        while k < start + n && turn(k) < RUN_TURN && total + turn(k) < RUN_MOST {
            total += turn(k);
            k += 1;
        }
        let (a, b) = (v(i), v(k));
        let len = a.distance(b);
        if len > 1e-3 {
            let u = (b - a) / len;
            let inward = Vec3::new(-u.z, 0.0, u.x);
            let bow = (i + 1..k)
                .map(|m| (v(m) - a).dot(inward))
                .fold(0.0f32, f32::max);
            let square = |w: Vec3| w.normalize_or_zero().dot(u).abs() < 0.1;
            out.push(Run {
                a,
                u,
                len,
                bow,
                square: [square(a - v(i + n - 1)), square(v(k + 1) - b)],
            });
        }
        i = k;
    }
    out
}

/// Block `poly`'s plots (D-180): along each run of its outline (a curved street's pieces one run,
/// its chord the plots' street side, moved in where the street bows in), the longest first, in that
/// run's frame (x along it, z in from it): along it 2 m at a time, the widest plot that fits there
/// (22 m down to 14) as deep as fits (30 m down to 15), inside the block and clear of the plots made
/// already, then on past it; then a second row behind them where the block is deep enough. A plot's
/// ends front a street only where its block's corner is square; a second row's plot fronts none.
pub fn frontage_plots(poly: &[[f32; 2]], outline: usize) -> Vec<daily::Plot> {
    frontage_plots_sized(poly, outline, false)
}

/// `frontage_plots`, `dense` for a layout built up close (the diagonal's tower district, D-180's
/// stage 4 addition): plots tried every metre along a street, and what the rows leave filled in from
/// the inside.
pub fn frontage_plots_sized(poly: &[[f32; 2]], outline: usize, dense: bool) -> Vec<daily::Plot> {
    let (deeps, wides, step): (&[f32], &[f32], f32) = if dense {
        (
            &[PLOT_MOST, 26.0, 23.0, 20.0, 17.5, PLOT_DEEP],
            &[PLOT_WIDE, 20.0, 18.0, 16.0, PLOT_NARROW],
            1.0,
        )
    } else {
        (
            &[PLOT_MOST, 26.0, 23.0, 20.0, 17.5, PLOT_DEEP],
            &[PLOT_WIDE, 20.0, 18.0, 16.0, PLOT_NARROW],
            2.0,
        )
    };
    let mut rs = runs(poly);
    rs.sort_by(|x, y| y.len.total_cmp(&x.len));
    let mut out: Vec<daily::Plot> = Vec::new();
    for row in 0..2 {
        for r in rs.iter().filter(|r| r.len >= PLOT_NARROW) {
            let block = [
                if r.square[0] { 0.0 } else { -1e3 },
                if row == 0 { r.bow } else { -1e3 },
                if r.square[1] { r.len } else { r.len + 1e3 },
                1e3,
            ];
            // (the first row on the street; the second from just behind the first's least depth to
            // as far in as a block runs)
            let backs: Vec<f32> = if row == 0 {
                vec![r.bow]
            } else {
                (0..=20)
                    .map(|k| r.bow + PLOT_DEEP + 2.0 * k as f32)
                    .collect()
            };
            // along the run 2 m at a time: the widest plot that fits there, as deep as fits, then on
            // past it
            let mut x0 = 0.0;
            while x0 + PLOT_NARROW <= r.len + 1e-3 {
                let mut placed = None;
                'fit: for &z0 in &backs {
                    for &d in deeps {
                        for &w in wides {
                            if x0 + w > r.len + 1e-3 {
                                continue;
                            }
                            let p = daily::Plot {
                                rect: [x0, z0, x0 + w, z0 + d],
                                block,
                                origin: r.a,
                                turn: r.u.z.atan2(r.u.x),
                                outline: Some(outline),
                            };
                            if plot_inside(poly, &p) && out.iter().all(|q| plots_apart(q, &p)) {
                                out.push(p);
                                placed = Some(w);
                                break 'fit;
                            }
                        }
                    }
                }
                x0 += placed.unwrap_or(step);
            }
        }
    }
    // (built up close: what the rows leave filled in from the inside, in the frame of each of the
    // block's two longest runs, every 2 m across it, the biggest plot that fits there first; such a
    // plot fronts no street)
    if dense {
        for r in rs.iter().take(2) {
            let block = [-1e3, -1e3, 1e3, 1e3];
            let mut z0 = r.bow;
            while z0 < r.bow + 90.0 {
                let mut x0 = -60.0;
                while x0 < r.len + 60.0 {
                    let mut placed = None;
                    'fill: for &d in deeps {
                        for &w in wides {
                            let p = daily::Plot {
                                rect: [x0, z0, x0 + w, z0 + d],
                                block,
                                origin: r.a,
                                turn: r.u.z.atan2(r.u.x),
                                outline: Some(outline),
                            };
                            if plot_inside(poly, &p) && out.iter().all(|q| plots_apart(q, &p)) {
                                out.push(p);
                                placed = Some(w);
                                break 'fill;
                            }
                        }
                    }
                    x0 += placed.unwrap_or(2.0);
                }
                z0 += 2.0;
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

/// The biggest rect square to the town inside outline `poly` (x0, z0, x1, z1), to the metre: the
/// outline cut into rows a metre high, each row's widest run inside it, the rows together whose
/// common run makes the biggest rect; none under 100 m².
fn square_inside(poly: &[[f32; 2]]) -> Option<[f32; 4]> {
    let (z0, z1) = poly
        .iter()
        .fold((f32::MAX, f32::MIN), |m, p| (m.0.min(p[1]), m.1.max(p[1])));
    let n = poly.len();
    // each row's widest run inside the outline, at its top and its bottom
    let run_at = |z: f32| -> Option<(f32, f32)> {
        let mut xs: Vec<f32> = (0..n)
            .filter_map(|i| {
                let (a, b) = (poly[i], poly[(i + 1) % n]);
                ((a[1] <= z) != (b[1] <= z))
                    .then(|| a[0] + (z - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
            })
            .collect();
        xs.sort_by(|a, b| a.total_cmp(b));
        xs.chunks(2)
            .filter(|c| c.len() == 2)
            .map(|c| (c[0], c[1]))
            .max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))
    };
    let rows: Vec<(f32, Option<(f32, f32)>)> = {
        let mut z = z0.ceil();
        let mut out = Vec::new();
        while z <= z1.floor() {
            out.push((z, run_at(z)));
            z += 1.0;
        }
        out
    };
    let mut best: Option<([f32; 4], f32)> = None;
    for i in 0..rows.len() {
        let mut span: Option<(f32, f32)> = None;
        for k in i..rows.len() {
            let Some(run) = rows[k].1 else {
                break;
            };
            span = Some(match span {
                None => run,
                Some(s) => (s.0.max(run.0), s.1.min(run.1)),
            });
            let s = span.unwrap();
            if s.1 <= s.0 {
                break;
            }
            let area = (s.1 - s.0) * (rows[k].0 - rows[i].0);
            if best.is_none_or(|b| area > b.1) {
                best = Some(([s.0, rows[i].0, s.1, rows[k].0], area));
            }
        }
    }
    best.filter(|b| b.1 >= 100.0).map(|b| b.0)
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
    /// Low buildings on what `plots` leave of block `poly` (the diagonal's, D-180's stage 4
    /// addition): squares 9 to 14 m a side in the frame of its longest street, every 3 m across it,
    /// each a metre in from the block's outline, a metre clear of every plot and of each other, two
    /// to six storeys.
    fn corner_buildings(&mut self, poly: &[[f32; 2]], plots: &[daily::Plot], r: &mut Rng) {
        let Some(run) = runs(poly)
            .into_iter()
            .max_by(|a, b| a.len.total_cmp(&b.len))
        else {
            return;
        };
        let (u, v) = (run.u, Vec3::new(-run.u.z, 0.0, run.u.x));
        let yaw = -run.u.z.atan2(run.u.x);
        let mut built: Vec<[Vec3; 4]> = Vec::new();
        let mut z = 2.0;
        while z < 90.0 {
            let mut x = -60.0;
            while x < run.len + 60.0 {
                let c = run.a + u * x + v * z;
                for h in [7.0f32, 6.0, 5.0, 4.5] {
                    let pts = [
                        c + u * h + v * h,
                        c - u * h + v * h,
                        c - u * h - v * h,
                        c + u * h - v * h,
                    ];
                    let fits = pts.iter().all(|p| {
                        let q = [p.x, p.z];
                        streets::in_poly(poly, q) && from_outline(poly, q) >= 1.0
                    });
                    if !fits {
                        continue;
                    }
                    // (clear of the plots, a metre round: its corners and middle outside each)
                    let near_plot = plots.iter().any(|q| {
                        let rr = q.rect;
                        pts.iter().chain(std::iter::once(&c)).any(|p| {
                            let l = q.local(*p);
                            l[0] > rr[0] - 1.0
                                && l[0] < rr[2] + 1.0
                                && l[1] > rr[1] - 1.0
                                && l[1] < rr[3] + 1.0
                        }) || {
                            // (or a plot's corner inside it)
                            [
                                (rr[0], rr[1]),
                                (rr[2], rr[1]),
                                (rr[2], rr[3]),
                                (rr[0], rr[3]),
                            ]
                            .iter()
                            .any(|&(a, b)| {
                                let w = q.world(a, b) - c;
                                w.dot(u).abs() < h + 1.0 && w.dot(v).abs() < h + 1.0
                            })
                        }
                    });
                    let near_built = built.iter().any(|o| {
                        let m = (o[0] + o[2]) * 0.5;
                        let ho = (o[0] - o[1]).length() / 2.0;
                        let w = m - c;
                        w.dot(u).abs() < h + ho + 1.0 && w.dot(v).abs() < h + ho + 1.0
                    });
                    if near_plot || near_built {
                        continue;
                    }
                    let floors = 2 + (r.next() * 5.0) as i32;
                    self.turned(c.x, c.z, h, h, yaw, floors, false);
                    built.push(pts);
                    break;
                }
                x += 3.0;
            }
            z += 3.0;
        }
    }

    /// Layout `layout`'s blocks from its plan (but the places' two, the court house's and the middle
    /// block, made by the grid's loop where they always stood): each face of its streets inset to a
    /// block's outline, its sidewalk along it, lamps along each side every 20 m, a booth or a barrel
    /// now and then; its plots in their frames along its inner rect; trees where its outline leaves
    /// ground beyond them.
    pub(super) fn layout_blocks(&mut self, layout: Layout, seed: u32) {
        let plan = plan(layout, seed, &self.c.streets);
        let g = graph(&plan);
        let places = [
            self.c.sites.court.rect(PLACES_BLOCK),
            self.c.sites.middle.rect([-30.0, -30.0, 30.0, 30.0]),
        ];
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
            let dense = layout == Layout::Diagonal;
            let plots = frontage_plots_sized(&poly, k, dense);
            // (built up close: what the plots leave of a block, its triangles' corners among it,
            // built on with low buildings turned with its longest street, D-180's stage 4 addition;
            // the block's own, never re-made)
            if dense {
                self.corner_buildings(&poly, &plots, &mut r);
            }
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

    /// The biggest rect square to the town inside each of a layout's blocks (x0, z0, x1, z1), for the
    /// alleys.
    pub(super) fn layout_inners(&self) -> Vec<[f32; 4]> {
        self.c
            .layout_blocks
            .iter()
            .filter_map(|poly| square_inside(poly))
            .collect()
    }

    /// Every layout plot an alley's walls stand on cut back off them (a metre's room kept): the
    /// bigger piece of it kept if a plot's least size or more, else the plot given up to the alley.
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
                        .filter(|q| q[2] - q[0] >= PLOT_NARROW && q[3] - q[1] >= PLOT_DEEP)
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
    /// nor the places' two blocks (kept as they stand); 25 plots or more, each inside its block's
    /// outline, none over another, some turned off square; the spiders' two alleys, no plot over
    /// either; 12 raised places or more, on the smart zombies' map's grid, out of the roadway.
    #[test]
    fn the_avenue_builds() {
        builds(Layout::Avenue, 25, 10, 12);
    }

    /// D-180's stage 2: the crescent builds in six towns, as the avenue does.
    #[test]
    fn the_crescent_builds() {
        builds(Layout::Crescent, 24, 5, 8);
    }

    /// D-180's stage 3: the old town builds in six towns, as the avenue does.
    #[test]
    fn the_old_town_builds() {
        builds(Layout::OldTown, 20, 12, 12);
    }

    /// D-180's stage 4 addition: the diagonal builds in six towns, as the avenue does.
    #[test]
    fn the_diagonal_builds() {
        builds(Layout::Diagonal, 15, 10, 6);
    }

    /// D-180's stage 4 addition: the quarter builds in six towns, as the avenue does.
    #[test]
    fn the_quarter_builds() {
        builds(Layout::Quarter, 26, 9, 11);
    }

    fn builds(layout: Layout, least: usize, blocks_least: usize, raised_least: usize) {
        let name = layout.name().to_uppercase();
        for seed in [1987u32, 7, 1, 2, 3, 42] {
            let c = generate_layout(seed, layout);
            assert_eq!(c.layout, layout);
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
                    // (the middle block's crossings too, while it stands at home)
                    let edge = x.abs() > 100.0
                        || z.abs() > 100.0
                        || (x.abs() < 50.0 && z.abs() < 50.0 && c.sites.middle.is_home());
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
            assert!(
                blocks.len() >= blocks_least,
                "seed {seed}: {} blocks",
                blocks.len()
            );
            let mut turned = 0;
            let mut plotted = 0;
            for (k, poly) in blocks.iter().enumerate() {
                let m = middle(poly);
                assert!(
                    !daily::inside(c.sites.court.rect(PLACES_BLOCK), m[0], m[1])
                        && !daily::inside(
                            c.sites.middle.rect([-30.0, -30.0, 30.0, 30.0]),
                            m[0],
                            m[1]
                        ),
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
                    assert!(r[2] - r[0] >= PLOT_NARROW - 1e-3 && r[3] - r[1] >= PLOT_DEEP - 1e-3);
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
            assert!(plotted >= least, "seed {seed}: {plotted} plots");
            // (how much of its blocks its plots cover)
            let block_area: f32 = blocks.iter().map(|b| streets::area(b)).sum();
            let plot_area: f32 = c
                .layout_plots
                .iter()
                .map(|p| (p.rect[2] - p.rect[0]) * (p.rect[3] - p.rect[1]))
                .sum();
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
                c.raised.len() >= raised_least,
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
                "{name} seed {seed}: {} alleys, {} raised places, {} islands (the largest {:.0} m²), {} cars, {} lights",
                c.alleys.len(),
                c.raised.len(),
                c.layout_islands.len(),
                c.layout_islands
                    .iter()
                    .map(|i| streets::area(i))
                    .fold(0.0f32, f32::max),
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
                "{name} seed {seed}: {} streets' pieces, {} blocks of {block_area:.0} m², {plotted} plots ({turned} turned off square) of {plot_area:.0} m², {:.0}% of them",
                g.edges.len(),
                blocks.len(),
                100.0 * plot_area / block_area
            );
        }
    }
}
