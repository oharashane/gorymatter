//! The shooting range (D-66; plain targets, lane boards and moving targets, D-70), in the
//! outskirts' east band between the two streets that run out north of the off-road ground
//! (D-54 left it open). The owner, 2026-11-03: "we need a shooting range"; then "the shooting
//! range should have short range indoor and long range outdoor, both well lit"; then
//! "shooting range has ornate targets that i don't understand / i think there needs to be a
//! better hit and accuracy measuring system / also needs some moving targets".
//!
//! Outdoors, a covered firing line with six lanes shooting east: steel at 10, 25, 50 and
//! 100 m, a target sliding on a rail at 25 and 50 m, paper at 25 m; earth berms along both
//! sides and a high one behind; the gun rack at the line. Indoors, a lit hall north of it with
//! four booths, paper at 5, 10, 15 and 25 m, steel at 23 m and a target popping up at 12 m,
//! before an angled backstop. Over each lane's table a board shows its shooting. A board by
//! the street names the place.
//!
//! The steel is plain painted shapes: round plates and a man's outline. The paper is a round
//! bullseye with its rings numbered (the page draws it, `RangeView`).
//!
//! Everything here is fixed: nothing draws from the town's random numbers. The steel that
//! moves and the guns on the rack are made by the game (`crate::range`) from `layout`.

use super::*;

/// The outdoor lanes' middles (z), 5 m apart, and where a shooter stands (x); the distances
/// are measured from there.
pub const LANES: [f32; 6] = [60.5, 65.5, 70.5, 75.5, 80.5, 85.5];
const LANE_HALF: f32 = 2.5;
pub const LINE: f32 = 146.5;
/// The indoor lanes' middles (z) and where a shooter stands in the booths (x).
pub const BOOTHS: [f32; 4] = [98.125, 101.375, 104.625, 107.875];
const BOOTH_HALF: f32 = 1.625;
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

/// A steel target's shape: a round plate, or a man's outline (a body and a head).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    Round,
    Man,
}

/// How a steel target is held: hung from a crossbar on a hinge along its top (it swings),
/// standing on a hinge along its foot (it falls back and is raised again), riding a carriage
/// along a rail across its lane `travel` m either way at `speed` m/s, or on a hinge along its
/// foot that a motor raises and lays down by turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mount {
    Hangs,
    Stands,
    Slides { travel: f32, speed: f32 },
    PopsUp,
}

/// A steel target: its form's middle as it stands, its width (z) and height (y), its
/// thickness, the point it turns about (its top or its foot) or rides from (the carriage's
/// middle), how it is held, its mass, its lane (`Layout::lanes`).
#[derive(Clone, Debug)]
pub struct Plate {
    pub at: Vec3,
    pub size: [f32; 2],
    pub thick: f32,
    pub form: Form,
    pub hinge: Vec3,
    pub mount: Mount,
    pub mass: f32,
    pub lane: usize,
}

impl Plate {
    /// Its parts as boxes or a disc about `at` (its middle): (middle, half sizes); a disc's
    /// half sizes are (half thickness, radius, radius).
    pub fn parts(&self) -> Vec<(Vec3, [f32; 3])> {
        let (w, h, t) = (self.size[0], self.size[1], self.thick / 2.0);
        match self.form {
            Form::Round => vec![(Vec3::ZERO, [t, h / 2.0, w / 2.0])],
            // (the body three quarters of the height, the head the rest, a third as wide)
            Form::Man => vec![
                (Vec3::Y * (-h / 2.0 + 0.375 * h), [t, 0.375 * h, w / 2.0]),
                (Vec3::Y * (h / 2.0 - 0.125 * h), [t, 0.125 * h, w / 6.0]),
            ],
        }
    }
}

/// A paper target: its face's middle (it faces -x, the shooters), half sizes (z, y), its
/// bullseye's outer ring's radius, its lane.
#[derive(Clone, Debug)]
pub struct Paper {
    pub at: Vec3,
    pub half: [f32; 2],
    pub rings: f32,
    pub lane: usize,
}

impl Paper {
    /// The ring a round through `at` on its face scores: 10 in the middle out to 1 at
    /// `rings`, 0 off them.
    pub fn ring(&self, at: Vec3) -> u32 {
        let d = Vec3::new(0.0, at.y - self.at.y, at.z - self.at.z).length();
        if d > self.rings {
            0
        } else {
            (10.0 - (d / self.rings * 10.0).floor()).clamp(1.0, 10.0) as u32
        }
    }
}

/// A lane: its name, what it holds and how far, where a shooter stands on it (x0, z0, x1,
/// z1), and its board's middle and size (it faces -x, over the lane's table: E within reach of
/// its foot clears it).
#[derive(Clone, Debug)]
pub struct Lane {
    pub name: String,
    pub what: String,
    pub dist: f32,
    pub stand: [f32; 4],
    pub board: Vec3,
    pub size: [f32; 2],
}

/// What the page draws of the range besides the city's parts: the paper's faces (middle, half
/// sizes, the rings' radius) and the lanes' boards (name, what it holds, how far, the board's
/// middle and size).
#[derive(Clone, Debug, Serialize)]
pub struct RangeView {
    pub papers: Vec<([f32; 3], [f32; 2], f32)>,
    pub lanes: Vec<(String, String, f32, [f32; 3], [f32; 2])>,
}

/// The range for the game: the steel, the paper, the lanes, the rack's guns (where, which),
/// where a shooter stands outdoors and in.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct Layout {
    pub plates: Vec<Plate>,
    pub papers: Vec<Paper>,
    pub lanes: Vec<Lane>,
    pub rack: Vec<(Vec3, &'static str)>,
    pub line: Vec3,
    pub booth: Vec3,
}

/// Steel's density, kg/m3.
const STEEL: f32 = 7850.0;

fn plate(at: Vec3, size: [f32; 2], thick: f32, form: Form, mount: Mount, lane: usize) -> Plate {
    let mut p = Plate {
        at,
        size,
        thick,
        form,
        hinge: at,
        mount,
        mass: 0.0,
        lane,
    };
    p.hinge = match mount {
        Mount::Hangs => at + Vec3::Y * size[1] / 2.0,
        Mount::Stands | Mount::PopsUp => at - Vec3::Y * size[1] / 2.0,
        Mount::Slides { .. } => at,
    };
    p.mass = p
        .parts()
        .iter()
        .map(|(_, h)| {
            if form == Form::Round {
                std::f32::consts::PI * h[1] * h[1] * 2.0 * h[0]
            } else {
                8.0 * h[0] * h[1] * h[2]
            }
        })
        .sum::<f32>()
        * STEEL;
    p
}

/// A gong frame's two round plates at `x` in the lane at `z`: each `d` across, `t` thick, hung
/// from a crossbar at `bar`.
fn gongs(x: f32, z: f32, d: f32, t: f32, bar: f32, lane: usize) -> [Plate; 2] {
    let y = bar - 0.012 - d / 2.0;
    let off = d / 2.0 + 0.15;
    [-off, off].map(|o| {
        plate(
            Vec3::new(x, y, z + o),
            [d, d],
            t,
            Form::Round,
            Mount::Hangs,
            lane,
        )
    })
}

/// A popper standing on a base `base` m high at `x`, `z`: 10 mm.
fn popper(x: f32, z: f32, size: [f32; 2], form: Form, base: f32, lane: usize) -> Plate {
    plate(
        Vec3::new(x, base + 0.012 + size[1] / 2.0, z),
        size,
        0.01,
        form,
        Mount::Stands,
        lane,
    )
}

/// The outdoor gong frames' crossbars: (lane, x, the bar's height, the plates across).
const GONG_BARS: [(usize, f32, f32, f32); 3] = [
    (1, LINE + 25.0, 2.1, 0.4),
    (3, LINE + 50.0, 2.1, 0.45),
    (5, LINE + 100.0, 2.5, 0.6),
];
/// The 100 m gongs stand to one side of their lane's paper (a round goes through paper).
const FAR_ASIDE: f32 = 1.0;
/// The plate rack at 10 m in the first lane: its beam's top, its plates' size.
const RACK_TOP: f32 = 1.0;
const RACK_PLATE: f32 = 0.2;
/// The movers' rails: (lane, x, how far either way, m/s); the carriage's middle over the
/// ground, and the outline on it.
const RAILS: [(usize, f32, f32, f32); 2] = [(2, LINE + 25.0, 1.8, 1.2), (4, LINE + 50.0, 1.8, 1.6)];
const CARRIAGE: f32 = 0.35;
const RIDER: [f32; 2] = [0.45, 0.8];
/// Indoors, the target that pops up: the booth, how far, its size.
const POP: (usize, f32) = (3, 12.0);
const POP_SIZE: [f32; 2] = [0.3, 0.6];

/// Where everything that moves at the range is.
pub fn layout() -> Layout {
    let mut plates = Vec::new();
    let mut lanes = Vec::new();
    let outdoor = |i: usize, what: &str, dist: f32| Lane {
        name: format!("lane {}", i + 1),
        what: what.into(),
        dist,
        stand: [
            LINE - 3.0,
            LANES[i] - LANE_HALF,
            LINE + 0.4,
            LANES[i] + LANE_HALF,
        ],
        board: Vec3::new(LINE + 1.2, 2.55, LANES[i]),
        size: [1.3, 0.65],
    };
    lanes.push(outdoor(0, "steel plates, a rack of five", 10.0));
    lanes.push(outdoor(1, "steel: two gongs and a popper", 25.0));
    lanes.push(outdoor(2, "steel, moving", 25.0));
    lanes.push(outdoor(3, "steel: two gongs and a popper", 50.0));
    lanes.push(outdoor(4, "steel, moving", 50.0));
    lanes.push(outdoor(5, "paper 25 m, steel 100 m", 100.0));
    let indoor_what = [
        "paper",
        "paper",
        "paper, steel at 23 m",
        "paper, steel popping up at 12 m",
    ];
    for (i, d) in [5.0f32, 10.0, 15.0, 25.0].iter().enumerate() {
        lanes.push(Lane {
            name: format!("booth {}", i + 1),
            what: indoor_what[i].into(),
            dist: *d,
            stand: [
                BOOTH_LINE - 1.5,
                BOOTHS[i] - BOOTH_HALF,
                BOOTH_LINE + 0.6,
                BOOTHS[i] + BOOTH_HALF,
            ],
            board: Vec3::new(BOOTH_LINE + 1.0, 2.65, BOOTHS[i]),
            size: [1.1, 0.55],
        });
    }
    // lane 1, 10 m: a plate rack, five round plates on a beam, each falling back off it
    for i in 0..5 {
        let z = LANES[0] - 1.1 + 0.55 * i as f32;
        plates.push(popper(
            LINE + 10.0,
            z,
            [RACK_PLATE, RACK_PLATE],
            Form::Round,
            RACK_TOP,
            0,
        ));
    }
    // lanes 2 and 4, 25 and 50 m: two gongs each and a man's outline in front that falls;
    // lane 6, 100 m: two big gongs
    for &(lane, x, bar, d) in &GONG_BARS {
        let z = LANES[lane] + if lane == 5 { FAR_ASIDE } else { 0.0 };
        let t = if lane == 5 { 0.016 } else { 0.02 };
        plates.extend(gongs(x, z, d, t, bar, lane));
        if lane < 5 {
            plates.push(popper(x - 0.7, z, [0.3, 0.6], Form::Man, 0.12, lane));
        }
    }
    // lanes 3 and 5: a man's outline on a carriage sliding across the lane
    for &(lane, x, travel, speed) in &RAILS {
        let at = Vec3::new(x, CARRIAGE + 0.1 + RIDER[1] / 2.0, LANES[lane]);
        let mut p = plate(
            at,
            RIDER,
            0.012,
            Form::Man,
            Mount::Slides { travel, speed },
            lane,
        );
        p.hinge = Vec3::new(x, CARRIAGE, LANES[lane]);
        plates.push(p);
    }
    // indoors, 23 m: a man's outline in each of the first three booths; at 12 m in the fourth,
    // one popping up
    for (i, &z) in BOOTHS[..3].iter().enumerate() {
        plates.push(popper(
            BOOTH_LINE + 23.0,
            z,
            [0.2, 0.4],
            Form::Man,
            0.12,
            6 + i,
        ));
    }
    let pop = popper(
        BOOTH_LINE + POP.1,
        BOOTHS[POP.0],
        POP_SIZE,
        Form::Man,
        0.12,
        6 + POP.0,
    );
    plates.push(Plate {
        mount: Mount::PopsUp,
        ..pop
    });
    let mut papers = Vec::new();
    // lane 6, 25 m: paper on wooden posts, aside of the 100 m gongs' line
    papers.push(Paper {
        at: Vec3::new(LINE + 25.0 - 0.03, 1.35, LANES[5] - FAR_ASIDE),
        half: [0.3, 0.3],
        rings: 0.28,
        lane: 5,
    });
    // indoors: paper hung at 5, 10, 15 and 25 m, a booth each
    for (i, d) in [5.0f32, 10.0, 15.0, 25.0].iter().enumerate() {
        papers.push(Paper {
            at: Vec3::new(BOOTH_LINE + d, 1.45, BOOTHS[i]),
            half: [0.25, 0.25],
            rings: 0.235,
            lane: 6 + i,
        });
    }
    Layout {
        plates,
        papers,
        lanes,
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
    /// The range's fixed parts: its ground, the firing shed, the berms, the steel's frames and
    /// rails, the paper's stands, the boards' hangers, the hall, the lights and the board by the
    /// street.
    pub(super) fn range(&mut self) {
        let lay = layout();
        let (z0, z1) = (LANES[0] - LANE_HALF, LANES[5] + LANE_HALF);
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
        // each lane's board hung over its table from the roof on two rods (the page draws its
        // face, `RangeView`); indoors from the ceiling
        for l in &lay.lanes {
            let top = if l.stand[1] > HALL[1] {
                HALL_CEILING
            } else {
                3.0
            };
            let y = l.board.y + l.size[1] / 2.0;
            for side in [-1.0f32, 1.0] {
                let z = l.board.z + side * (l.size[0] / 2.0 - 0.1);
                self.bx(
                    l.board.x + 0.01,
                    y,
                    z - 0.01,
                    l.board.x + 0.03,
                    top,
                    z + 0.01,
                    "metal",
                    3.0,
                );
            }
            self.bx(
                l.board.x + 0.01,
                l.board.y - l.size[1] / 2.0,
                l.board.z - l.size[0] / 2.0,
                l.board.x + 0.05,
                y,
                l.board.z + l.size[0] / 2.0,
                "metal",
                3.0,
            );
        }
        self.c.range_view = Some(RangeView {
            papers: lay
                .papers
                .iter()
                .map(|p| (p.at.into(), p.half, p.rings))
                .collect(),
            lanes: lay
                .lanes
                .iter()
                .map(|l| {
                    (
                        l.name.clone(),
                        l.what.clone(),
                        l.dist,
                        l.board.into(),
                        l.size,
                    )
                })
                .collect(),
        });
        // the gun rack, at the shed's north end
        self.bx(140.4, 0.1, 84.1, 141.4, RACK_GUNS, 87.4, "counter", 3.0);
        // the shed's lights
        for z in [LANES[1], LANES[4]] {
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
        // (0.3 m wider each side than the side berms it meets: from their feet, their slopes
        // and its lay in one plane, D-94)
        self.berm(
            BACK_FOOT,
            BACK_FOOT + 14.0,
            s0 - 0.3,
            n1 + 0.3,
            BACK_BERM,
            false,
        );
        // floodlights on the side berms' crests at each line of targets, at the targets
        for d in [10.0, 25.0, 50.0, 100.0] {
            let x = LINE + d - 4.0;
            for (zc, aim) in [((s0 + s1) / 2.0, LANES[1]), ((n0 + n1) / 2.0, LANES[4])] {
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
                        // (its glow's middle out of its pole, along its beam, D-102)
                        hoff: (dir * 0.3).into(),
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
            // (each post from its foot up: from the ground, its sides lay on the foot's, D-94)
            self.bx(
                rx - 0.05,
                0.06,
                z,
                rx + 0.05,
                RACK_TOP - 0.08,
                z + 0.08,
                "metal",
                3.0,
            );
            self.bx(rx - 0.4, 0.0, z, rx + 0.4, 0.06, z + 0.08, "metal", 3.0);
        }
        // the gong frames
        for &(lane, x, bar, d) in &GONG_BARS {
            let z = LANES[lane] + if lane == 5 { FAR_ASIDE } else { 0.0 };
            let reach = d + 0.4;
            for side in [-1.0f32, 1.0] {
                let pz = z + side * reach;
                // (a centimetre over the bar, which ends in it: the bar's ends and top lay on
                // its faces, D-94)
                self.bx(
                    x - 0.06,
                    0.08,
                    pz - 0.06,
                    x + 0.06,
                    bar + 0.09,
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
                z - reach,
                x + 0.05,
                bar + 0.08,
                z + reach,
                "metal",
                3.0,
            );
        }
        // the poppers' bases (those on the ground)
        for p in lay
            .plates
            .iter()
            .filter(|p| matches!(p.mount, Mount::Stands | Mount::PopsUp) && p.hinge.y < 0.5)
        {
            let (x, y, z) = (p.hinge.x, p.hinge.y - 0.012, p.hinge.z);
            let w = p.size[0] / 2.0 + 0.03;
            self.bx(x - 0.15, 0.0, z - w, x + 0.15, y, z + w, "metal", 3.0);
        }
        // the movers' rails: a beam across the lane on two stands, the carriage riding over it
        for &(lane, x, travel, _) in &RAILS {
            let z = LANES[lane];
            let reach = travel + 0.5;
            self.bx(
                x - 0.1,
                CARRIAGE - 0.24,
                z - reach,
                x + 0.1,
                CARRIAGE - 0.16,
                z + reach,
                "metal",
                3.0,
            );
            for side in [-1.0f32, 1.0] {
                let pz = z + side * reach;
                // (from its foot to the beam's underside: from the ground to the beam's top,
                // its faces lay on the foot's and its top on the beam's, D-94)
                self.bx(
                    x - 0.06,
                    0.06,
                    pz - 0.06,
                    x + 0.06,
                    CARRIAGE - 0.24,
                    pz + 0.06,
                    "metal",
                    3.0,
                );
                self.bx(
                    x - 0.4,
                    0.0,
                    pz - 0.06,
                    x + 0.4,
                    0.06,
                    pz + 0.06,
                    "metal",
                    3.0,
                );
            }
        }
        // the paper: outdoors on two wooden posts, indoors hung from the ceiling on a rod (its
        // face the page's)
        for p in &lay.papers {
            let x = p.at.x + 0.03;
            let top = p.at.y + p.half[1];
            if p.lane < 6 {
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
                // (a centimetre past the rod it hangs from: level with it, their faces fought)
                self.bx(
                    x - 0.01,
                    top - 0.02,
                    p.at.z - p.half[0],
                    x + 0.03,
                    top + 0.02,
                    p.at.z + p.half[0],
                    "metal",
                    3.0,
                );
            }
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
            screen: None,
        });
    }

    /// The face under a roof or a ceiling at `y` over x0..x1 by z0..z1, looking down, in its
    /// own colour: a centimetre under the box's own underside (2 mm under it, the two fought
    /// once boxes standing on nothing drew theirs, D-94).
    pub(super) fn underside(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, s: &str) {
        self.c.parts.push(Part::Quad {
            p0: [x0, y - 0.01, z0],
            u: [x1 - x0, 0.0, 0.0],
            v: [0.0, 0.0, z1 - z0],
            n: [0.0, -1.0, 0.0],
            s: s.into(),
            cell: 3.0,
        });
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
