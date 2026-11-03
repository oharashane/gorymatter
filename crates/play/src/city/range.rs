//! The shooting range (D-66), in the outskirts' east band between the two streets that run out
//! north of the off-road ground (D-54 left it open). The owner, 2026-11-03: "we need a shooting
//! range"; then "the shooting range should have short range indoor and long range outdoor,
//! both well lit".
//!
//! Outdoors, a covered firing line with five lanes shooting east, steel at 10, 25, 50 and 100 m
//! and paper at 25 and 50 m, earth berms along both sides and a high one behind; the gun rack
//! at the line. Indoors, a lit building north of it with four lanes, paper at 5, 10, 15 and
//! 25 m and steel at 23 m before an angled backstop. A board by the street.
//!
//! Everything here is fixed: nothing draws from the town's random numbers. The steel that
//! moves and the guns on the rack are made by the game (`crate::range`) from `layout`.

use super::*;

/// The outdoor lanes' middles (z), 6 m apart, and where a shooter stands (x); the distances
/// are measured from there.
pub const LANES: [f32; 5] = [61.0, 67.0, 73.0, 79.0, 85.0];
pub const LINE: f32 = 146.5;
/// The indoor lanes' middles (z) and where a shooter stands in the booths (x).
pub const BOOTHS: [f32; 4] = [98.125, 101.375, 104.625, 107.875];
pub const BOOTH_LINE: f32 = 146.3;
/// The indoor range's walls (x0, z0, x1, z1), their height and the ceiling's.
pub const HALL: [f32; 4] = [140.0, 96.0, 178.0, 110.0];
const HALL_WALL: f32 = 0.5;
const HALL_TOP: f32 = 4.0;
const HALL_CEILING: f32 = 3.6;
/// The berms: the sides' crest height, the one behind's; its foot (x).
const SIDE_BERM: f32 = 2.5;
const BACK_BERM: f32 = 6.0;
const BACK_FOOT: f32 = 252.0;

/// A steel plate: its middle, half sizes (x its thickness, y up, z across), the point it turns
/// about on its hinge (across the lane, z), whether it hangs from there (a gong that swings) or
/// stands on it (a popper that falls back and is raised again), and its mass.
#[derive(Clone, Debug)]
pub struct Plate {
    pub at: Vec3,
    pub half: [f32; 3],
    pub hinge: Vec3,
    pub hangs: bool,
    pub mass: f32,
}

/// A paper target: its face's middle (it faces -x, the shooters) and half sizes (z, y).
#[derive(Clone, Debug)]
pub struct Paper {
    pub at: Vec3,
    pub half: [f32; 2],
}

/// The range for the game: the steel, the paper, the rack's guns (where, which), where a
/// shooter stands outdoors and in.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct Layout {
    pub plates: Vec<Plate>,
    pub papers: Vec<Paper>,
    pub rack: Vec<(Vec3, &'static str)>,
    pub line: Vec3,
    pub booth: Vec3,
}

/// Steel's density, kg/m3.
const STEEL: f32 = 7850.0;

fn plate(at: Vec3, half: [f32; 3], hangs: bool) -> Plate {
    let hinge = if hangs {
        at + Vec3::Y * half[1]
    } else {
        at - Vec3::Y * half[1]
    };
    Plate {
        at,
        half,
        hinge,
        hangs,
        mass: 8.0 * half[0] * half[1] * half[2] * STEEL,
    }
}

/// A gong frame's two plates at `x` in the lane at `z`: each `w` wide and `h` tall, `t` thick,
/// hung `gap` m apart from a crossbar at `bar`.
fn gongs(x: f32, z: f32, w: f32, h: f32, t: f32, bar: f32) -> [Plate; 2] {
    let y = bar - 0.012 - h / 2.0;
    let off = w / 2.0 + 0.2;
    [-off, off].map(|o| plate(Vec3::new(x, y, z + o), [t / 2.0, h / 2.0, w / 2.0], true))
}

/// A popper standing on a base `base` m high at `x`, `z`: `w` by `h`, 10 mm.
fn popper(x: f32, z: f32, w: f32, h: f32, base: f32) -> Plate {
    plate(
        Vec3::new(x, base + 0.012 + h / 2.0, z),
        [0.005, h / 2.0, w / 2.0],
        false,
    )
}

/// The outdoor gong frames' crossbars, by lane: (x, bar height).
const GONG_BARS: [(usize, f32, f32); 3] = [
    (1, LINE + 25.0, 2.1),
    (2, LINE + 50.0, 2.1),
    (3, LINE + 100.0, 2.5),
];
/// The plate rack at 10 m in the first lane: its beam's top, its plates' size.
const RACK_TOP: f32 = 1.0;
const RACK_PLATE: f32 = 0.18;

/// Where everything that moves at the range is.
pub fn layout() -> Layout {
    let mut plates = Vec::new();
    // lane 1, 10 m: a plate rack, five plates on a beam, each falling back off it
    for i in 0..5 {
        let z = LANES[0] - 1.1 + 0.55 * i as f32;
        plates.push(popper(LINE + 10.0, z, RACK_PLATE, RACK_PLATE, RACK_TOP));
    }
    // lanes 2 and 3, 25 and 50 m: two gongs each and a popper in front; lane 4, 100 m: two
    // big gongs
    for &(lane, x, bar) in &GONG_BARS {
        let z = LANES[lane];
        let (w, h, t) = match lane {
            1 => (0.4, 0.6, 0.02),
            2 => (0.45, 0.6, 0.02),
            _ => (0.6, 0.6, 0.016),
        };
        plates.extend(gongs(x, z, w, h, t, bar));
        if lane < 3 {
            plates.push(popper(x - 0.7, z, 0.3, 0.45, 0.12));
        }
    }
    // indoors, 23 m: a popper in each of the first three lanes
    for &z in &BOOTHS[..3] {
        plates.push(popper(BOOTH_LINE + 23.0, z, 0.2, 0.3, 0.12));
    }
    let mut papers = Vec::new();
    // lane 5, 25 and 50 m: paper on wooden stands, the far one aside of the near (a round
    // goes through paper)
    for (d, side) in [(25.0, -1.2), (50.0, 1.2)] {
        papers.push(Paper {
            at: Vec3::new(LINE + d - 0.03, 1.35, LANES[4] + side),
            half: [0.3, 0.45],
        });
    }
    // indoors: paper hung at 5, 10, 15 and 25 m, a lane each
    for (i, d) in [5.0f32, 10.0, 15.0, 25.0].iter().enumerate() {
        papers.push(Paper {
            at: Vec3::new(BOOTH_LINE + d, 1.45, BOOTHS[i]),
            half: [0.225, 0.3],
        });
    }
    Layout {
        plates,
        papers,
        rack: vec![
            (Vec3::new(140.72, RACK_GUNS, 85.6), "rifle"),
            (Vec3::new(141.12, RACK_GUNS, 85.6), "shotgun"),
            (Vec3::new(140.9, RACK_GUNS, 86.75), "pistol"),
        ],
        line: Vec3::new(LINE - 0.4, 0.1, LANES[2]),
        booth: Vec3::new(BOOTH_LINE, 0.0, BOOTHS[1]),
    }
}

/// The gun rack's top, where the guns lie.
const RACK_GUNS: f32 = 0.92;

impl Gen {
    /// The range's fixed parts: its ground, the firing shed, the berms, the steel's frames, the
    /// paper, the hall, the lights and the board.
    pub(super) fn range(&mut self) {
        let lay = layout();
        let (z0, z1) = (LANES[0] - 3.0, LANES[4] + 3.0);
        // the forecourt off the street, the path to the hall's door, the shed's slab
        self.flat(134.5, 52.0, 148.0, z0, 0.04, "lot", 3.0);
        self.flat(134.5, z0, 140.0, HALL[1], 0.04, "lot", 3.0);
        self.bx(140.0, 0.0, z0, 148.0, 0.1, z1, "concrete", 3.0);
        // the firing shed's roof on posts at its ends and between the lanes (never in front of
        // a shooter), a table at each lane, the line painted before it
        let mut posts = vec![z0 + 0.3, z1 - 0.3];
        posts.extend(LANES.windows(2).map(|w| (w[0] + w[1]) / 2.0));
        for x in [140.3, 147.7] {
            for &z in &posts {
                self.bx(
                    x - 0.08,
                    0.1,
                    z - 0.08,
                    x + 0.08,
                    3.0,
                    z + 0.08,
                    "metal",
                    3.0,
                );
            }
        }
        self.bx(139.6, 3.0, z0 - 0.4, 148.6, 3.15, z1 + 0.4, "roof", 3.0);
        self.underside(139.6, z0 - 0.4, 148.6, z1 + 0.4, 3.0, "ceiling");
        for &z in &LANES {
            self.bx(
                LINE + 0.5,
                0.1,
                z - 0.8,
                LINE + 1.3,
                0.95,
                z + 0.8,
                "counter",
                3.0,
            );
        }
        self.flat(148.2, z0, 148.35, z1, 0.04, "stripe", 9.0);
        // a line across the lanes at each distance
        for d in [10.0, 25.0, 50.0, 100.0] {
            self.flat(LINE + d - 2.0, z0, LINE + d - 1.85, z1, 0.04, "stripe", 9.0);
        }
        // the gun rack, at the shed's north end
        self.bx(140.4, 0.1, 84.1, 141.4, RACK_GUNS, 87.4, "counter", 3.0);
        // the shed's lights
        for z in [LANES[1], LANES[3]] {
            self.e_box(STEADY, 143.6, 2.92, z - 0.6, 144.4, 3.0, z + 0.6, "#f2f6ff");
            self.light(
                144.0,
                2.85,
                z,
                "#eef4ff",
                1.1,
                14.0,
                STEADY,
                Lo {
                    dir: Some([0.0, -1.0, 0.0]),
                    co: 0.1,
                    ci: 0.6,
                    halo: Some(2.0),
                    ..Lo::default()
                },
            );
        }
        // the berms: along each side, and the high one behind
        let (s0, s1) = (z0 - 5.8, z0 - 0.2);
        let (n0, n1) = (z1 + 0.2, z1 + 5.8);
        self.berm(150.0, BACK_FOOT + 2.0, s0, s1, SIDE_BERM, true);
        self.berm(150.0, BACK_FOOT + 2.0, n0, n1, SIDE_BERM, true);
        self.berm(BACK_FOOT, BACK_FOOT + 14.0, s0, n1, BACK_BERM, false);
        // floodlights on the side berms' crests at each line of targets, at the targets
        for d in [10.0, 25.0, 50.0, 100.0] {
            let x = LINE + d - 4.0;
            for (zc, aim) in [((s0 + s1) / 2.0, LANES[1]), ((n0 + n1) / 2.0, LANES[3])] {
                let at = Vec3::new(x, SIDE_BERM + 2.8, zc);
                self.bx(
                    x - 0.06,
                    SIDE_BERM - 0.2,
                    zc - 0.06,
                    x + 0.06,
                    at.y,
                    zc + 0.06,
                    "metal",
                    3.0,
                );
                self.e_box(
                    STEADY,
                    x - 0.25,
                    at.y,
                    zc - 0.25,
                    x + 0.25,
                    at.y + 0.12,
                    zc + 0.25,
                    "#ffe9c8",
                );
                let dir = (Vec3::new(x + 4.0, 1.0, aim) - at).normalize();
                self.light(
                    at.x,
                    at.y - 0.1,
                    at.z,
                    "#fff0d8",
                    2.2,
                    30.0,
                    STEADY,
                    Lo {
                        dir: Some(dir.into()),
                        co: 0.45,
                        ci: 0.8,
                        halo: Some(3.0),
                        ..Lo::default()
                    },
                );
            }
        }
        // the plate rack's beam and legs (lane 1, 10 m)
        let rx = LINE + 10.0;
        let (ra, rb) = (LANES[0] - 1.45, LANES[0] + 1.45);
        self.bx(
            rx - 0.08,
            RACK_TOP - 0.08,
            ra,
            rx + 0.08,
            RACK_TOP,
            rb,
            "metal",
            3.0,
        );
        for z in [ra, rb - 0.08] {
            self.bx(
                rx - 0.05,
                0.0,
                z,
                rx + 0.05,
                RACK_TOP - 0.08,
                z + 0.08,
                "metal",
                3.0,
            );
            self.bx(rx - 0.4, 0.0, z, rx + 0.4, 0.06, z + 0.08, "metal", 3.0);
        }
        // the gong frames, and the poppers' bases
        for &(lane, x, bar) in &GONG_BARS {
            let z = LANES[lane];
            let reach = if lane == 3 { 1.25 } else { 1.0 };
            for side in [-1.0f32, 1.0] {
                let pz = z + side * reach;
                self.bx(
                    x - 0.06,
                    0.0,
                    pz - 0.06,
                    x + 0.06,
                    bar + 0.08,
                    pz + 0.06,
                    "metal",
                    3.0,
                );
                self.bx(
                    x - 0.5,
                    0.0,
                    pz - 0.06,
                    x + 0.5,
                    0.08,
                    pz + 0.06,
                    "metal",
                    3.0,
                );
            }
            // (the plates hang on hooks just under it)
            self.bx(
                x - 0.05,
                bar,
                z - reach - 0.06,
                x + 0.05,
                bar + 0.08,
                z + reach + 0.06,
                "metal",
                3.0,
            );
        }
        for p in lay.plates.iter().filter(|p| !p.hangs && p.hinge.y < 0.5) {
            let (x, y, z) = (p.hinge.x, p.hinge.y - 0.012, p.hinge.z);
            self.bx(
                x - 0.15,
                0.0,
                z - p.half[2] - 0.03,
                x + 0.15,
                y,
                z + p.half[2] + 0.03,
                "metal",
                3.0,
            );
        }
        // the paper: outdoors on two wooden posts, indoors hung from the ceiling on a rod
        for (i, p) in lay.papers.iter().enumerate() {
            let x = p.at.x + 0.03;
            let top = p.at.y + p.half[1];
            if i < 2 {
                for side in [-1.0f32, 1.0] {
                    let z = p.at.z + side * (p.half[0] + 0.05);
                    self.bx(
                        x,
                        0.0,
                        z - 0.03,
                        x + 0.06,
                        top + 0.1,
                        z + 0.03,
                        "pallet",
                        3.0,
                    );
                }
            } else {
                self.bx(
                    x,
                    top,
                    p.at.z - 0.01,
                    x + 0.02,
                    HALL_CEILING,
                    p.at.z + 0.01,
                    "metal",
                    3.0,
                );
                self.bx(
                    x - 0.01,
                    top - 0.02,
                    p.at.z - p.half[0],
                    x + 0.02,
                    top + 0.02,
                    p.at.z + p.half[0],
                    "metal",
                    3.0,
                );
            }
            self.target_face(p);
        }
        self.hall();
        // the board by the street, on two posts
        let (bx0, bz) = (141.0, 53.2);
        for x in [bx0 + 0.3, bx0 + 5.7] {
            self.bx(
                x - 0.07,
                0.0,
                bz - 0.07,
                x + 0.07,
                2.4,
                bz + 0.07,
                "metal",
                3.0,
            );
        }
        self.c.signs.push(Sign {
            x: bx0 + 3.0,
            y: 3.2,
            z: bz - 0.09,
            nx: 0.0,
            nz: -1.0,
            w: 6.0,
            h: 1.6,
            text: "EAST END RANGE".into(),
            color: "#d8a82a".into(),
            state: "board".into(),
            ch: STEADY,
            sub: "indoor 5 to 25 m · outdoor 10 to 100 m".into(),
        });
    }

    /// The face under a roof or a ceiling at `y` over x0..x1 by z0..z1, looking down (a box's
    /// underside is not drawn).
    fn underside(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, s: &str) {
        self.c.parts.push(Part::Quad {
            p0: [x0, y - 0.002, z0],
            u: [x1 - x0, 0.0, 0.0],
            v: [0.0, 0.0, z1 - z0],
            n: [0.0, -1.0, 0.0],
            s: s.into(),
            cell: 3.0,
        });
    }

    /// A paper target's face: the paper, and on it a black square, a white one in that and a
    /// black middle, each a hair proud of the last.
    fn target_face(&mut self, p: &Paper) {
        let rings = [
            (p.half[0], p.half[1], "paper"),
            (0.11, 0.11, "char"),
            (0.06, 0.06, "paper"),
            (0.02, 0.02, "char"),
        ];
        for (k, (hz, hy, s)) in rings.iter().enumerate() {
            let x = p.at.x - 0.001 * k as f32;
            self.c.parts.push(Part::Quad {
                p0: [x, p.at.y - hy, p.at.z - hz],
                u: [0.0, 0.0, 2.0 * hz],
                v: [0.0, 2.0 * hy, 0.0],
                n: [-1.0, 0.0, 0.0],
                s: (*s).into(),
                cell: 9.0,
            });
        }
    }

    /// An earth berm over x0..x1 by z0..z1, `h` m high, its slopes one in one (along its
    /// length on the sides, `along_x`: its ends slope too); collides as its hull.
    fn berm(&mut self, x0: f32, x1: f32, z0: f32, z1: f32, h: f32, along_x: bool) {
        let (ix0, ix1, iz0, iz1) = if along_x {
            let w = ((z1 - z0) / 2.0 - h).max(0.3);
            (x0 + h, x1, (z0 + z1) / 2.0 - w, (z0 + z1) / 2.0 + w)
        } else {
            let w = ((x1 - x0) / 2.0 - h).max(0.5);
            ((x0 + x1) / 2.0 - w, (x0 + x1) / 2.0 + w, z0 + h, z1 - h)
        };
        let foot = [[x0, 0.0, z0], [x1, 0.0, z0], [x1, 0.0, z1], [x0, 0.0, z1]];
        let top = [[ix0, h, iz0], [ix1, h, iz0], [ix1, h, iz1], [ix0, h, iz1]];
        let mut v: Vec<[f32; 3]> = foot.to_vec();
        v.extend(top);
        // the top, and the four slopes from the foot up to it (outward, counter-clockwise)
        let t: Vec<[u32; 3]> = vec![
            [4, 6, 5],
            [4, 7, 6],
            [0, 5, 1],
            [0, 4, 5],
            [1, 6, 2],
            [1, 5, 6],
            [2, 7, 3],
            [2, 6, 7],
            [3, 4, 0],
            [3, 7, 4],
        ];
        self.c.parts.push(Part::Surface {
            v: v.clone(),
            t,
            lift: 0.0,
            s: "berm".into(),
        });
        let mut hull: Vec<[f32; 3]> = v.iter().map(|p| [p[0], p[1] - 0.04, p[2]]).collect();
        hull.extend(foot.iter().map(|p| [p[0], -0.3, p[2]]));
        self.c.range_solids.push(hull);
    }

    /// The indoor range: walls with a door at the west end of the south side, the ceiling under
    /// the roof, a floor, booths with shelves, an angled steel backstop, the lights.
    fn hall(&mut self) {
        let [x0, z0, x1, z1] = HALL;
        let w = HALL_WALL;
        let y = [0.0, HALL_TOP];
        self.wall(
            true,
            [x0, x1],
            [z0, z0 + w],
            y,
            &[([x0 + 1.2, x0 + 3.4, 0.0, 2.4], false)],
            "brick",
        );
        self.wall(true, [x0, x1], [z1 - w, z1], y, &[], "brick");
        self.wall(false, [z0 + w, z1 - w], [x0, x0 + w], y, &[], "brick");
        self.wall(false, [z0 + w, z1 - w], [x1 - w, x1], y, &[], "brick");
        self.bx(
            x0 + w,
            HALL_CEILING,
            z0 + w,
            x1 - w,
            HALL_CEILING + 0.05,
            z1 - w,
            "ceiling",
            3.0,
        );
        self.underside(x0 + w, z0 + w, x1 - w, z1 - w, HALL_CEILING, "ceiling");
        self.bx(
            x0 - 0.2,
            HALL_TOP,
            z0 - 0.2,
            x1 + 0.2,
            HALL_TOP + 0.2,
            z1 + 0.2,
            "roof",
            3.0,
        );
        self.flat(x0 + w, z0 + w, x1 - w, z1 - w, 0.04, "shopfloor", 3.0);
        // the booths: partitions between the lanes, a shelf at each
        for k in 0..BOOTHS.len() - 1 {
            let z = (BOOTHS[k] + BOOTHS[k + 1]) / 2.0;
            self.bx(
                BOOTH_LINE - 1.3,
                0.0,
                z - 0.03,
                BOOTH_LINE + 1.0,
                2.2,
                z + 0.03,
                "shopwall",
                3.0,
            );
            self.flat(
                BOOTH_LINE + 1.0,
                z - 0.04,
                x1 - 4.0,
                z + 0.04,
                0.05,
                "stripe",
                9.0,
            );
        }
        for &z in &BOOTHS {
            self.bx(
                BOOTH_LINE + 0.7,
                0.95,
                z - 1.4,
                BOOTH_LINE + 1.1,
                1.0,
                z + 1.4,
                "counter",
                3.0,
            );
        }
        // the backstop: steel leaning back from the floor to the ceiling
        let q = Quat::from_rotation_z(-0.45);
        self.rbox(
            Vec3::new(x1 - 2.2, HALL_CEILING / 2.0, (z0 + z1) / 2.0),
            [0.03, HALL_CEILING / 2.0 / 0.9, (z1 - z0) / 2.0 - w],
            q,
            "steel",
        );
        // four strip lights along the lanes
        for x in [
            x0 + 3.5,
            BOOTH_LINE + 6.0,
            BOOTH_LINE + 15.0,
            BOOTH_LINE + 24.0,
        ] {
            self.ceiling_light(
                x,
                HALL_CEILING,
                (z0 + z1) / 2.0,
                false,
                10.0,
                "#eef4ff",
                1.0,
                13.0,
            );
        }
    }
}
