//! The pits at the race track's north gate (D-136; the owner, 2026-11-08: "if we make the north
//! gate the start line, let's add some more there (outside the loop?) like a fake audience
//! stadium, tower, and garage and pit stop (that actually repairs vehicles) and some kind of walk
//! bridge over the track to access from inside the loop by foot").
//!
//! - **A bay in the closing wall.** Behind the north straight's middle the closing wall opens
//!   `BAY_HALF` m either way and the world goes `BAY_DEEP` m further out there, walled round as
//!   the closing wall is, the unseen fence over its walls (`track::bay_cut` takes the wall, its
//!   fence, the barrier, the gravel and the masts out of its span). A bay and not the ground past
//!   the wall: what stands beyond a 6 m wall is seen by nobody on the track, and nothing past the
//!   world's edge can be walked to; in a bay the pits face the straight and are reached by car and
//!   on foot.
//! - **The pit lane**: the gravel in the bay's span paved, a pit wall along the track's edge with
//!   the bay's ends open (in at the east, out at the west, the race's way), three pit boxes before
//!   the garage. A worn vehicle stopped in a box is made new, as in the auto shop's repair bay
//!   (`play::shop`'s `repair_bay`, D-36, D-44).
//! - **The garage**: three bays open to the pit lane under one roof; in the middle one a terminal
//!   like the dealership's builds a car on the pad in the pit lane, facing down it (`Pits::pad`).
//! - **Race control**: a tower by the start line, its glass cab on top; the timing tower
//!   (`city/laps.rs`) stands beside it, its screen to the track.
//! - **The stand**: seven tiers of concrete under a roof, west of race control to the bay's west
//!   wall, in two parts either side of the footbridge's stair, its crowd quads
//!   drawn on the tiers and never bodies (a body and a head, each a quad to the track and its twin
//!   behind: eight triangles a spectator): cheap to draw, as the owner's family's iMacs need.
//! - **The footbridge**: from the grass inside the north straight, up a stair, over the track and
//!   the pit lane's west end, and down a stair into the bay beside the stand.
//!
//! Its parts are the race track's (`City::track_parts`), made at the first step with it. Nothing
//! here draws from the town's random numbers: the crowd's gaps and colours are a hash of where
//! each stands.

use super::track::{BAY_DEEP, BAY_HALF, EDGE_IN, TRACK_OUT, WALL_OUT};
use super::*;

/// The pits as made, for the game and the page: the bay (x0, z0, x1, z1), the pit boxes (x0, z0,
/// x1, z1) where a worn vehicle stopped is made new, the pad the terminal builds on and the way a
/// car built there faces (degrees, 0 along +z, 90 along +x), the terminal's screen's middle (it
/// faces -z, as the dealership's), and the footbridge's deck (x0, z0, x1, z1) and its top.
#[derive(Serialize, Clone, Debug)]
pub struct Pits {
    pub bay: [f32; 4],
    pub boxes: Vec<[f32; 4]>,
    pub pad: [f32; 3],
    pub heading: f32,
    pub kiosk: [f32; 3],
    pub bridge: [f32; 4],
    pub deck: f32,
    /// The car park at the footbridge's town end (x0, z0, x1, z1) and its cars: a model, where it
    /// stands (its middle on the ground) and which way it faces (degrees, 0 along +z).
    pub park: [f32; 4],
    pub parked: Vec<(&'static str, [f32; 3], f32)>,
    /// Race control's base (x0, z0, x1, z1), for the switch on its wall (D-136).
    pub control: [f32; 4],
    /// The garage's bays' floors (x0, z0, x1, z1), where the clear switch sets players down.
    pub garage: Vec<[f32; 4]>,
}

/// The pit wall: how far out of the track's outer edge it starts, its thickness and height, and
/// how far either way along the straight it runs (the bay's ends past it are the way in and out).
const PIT_WALL: [f32; 4] = [2.0, 0.6, 1.0, PIT_WALL_RUN];
/// How far either way the pit wall runs (m; D-136's addition: 70 m left the lane's ends 26 m to
/// leave the racing line in, now they are 56 m long, a taper painted in each).
pub const PIT_WALL_RUN: f32 = 40.0;
/// The pit boxes' front and back past the closing wall's old inner face (m).
const BOXES: [f32; 2] = [3.2, 8.7];
/// The garage: from x0 to x1, its depth and height, its walls' thickness, the opening's height.
const GARAGE: [f32; 2] = [8.0, 64.0];
const GARAGE_DEEP: f32 = 12.0;
const GARAGE_HIGH: f32 = 6.0;
const WALL: f32 = 0.5;
const OPEN_HIGH: f32 = 4.6;
/// Race control: x0, x1; its base's height, its cab's height.
const CONTROL: [f32; 2] = [-6.0, 4.0];
const CONTROL_BASE: f32 = 10.0;
const CONTROL_CAB: f32 = 3.0;
/// The stand: x0, x1 of each of its two parts, either side of the footbridge's stair down into
/// the bay, the western one to the bay's west wall (D-136's second addition: it ran -76 to -16;
/// the owner: "extend the audience stadium to accommodate", the start moved west past the
/// footbridge); its tiers (how many, each one's depth and rise, the first's height), its roof's
/// height; a spectator's spacing along a tier.
/// An aisle 2.3 m wide or more either side of the stair between the parts' side walls and it, so a
/// walker gets from the stair's foot behind the stand to the pit lane before it (D-136's
/// addition; the owner: "make sure people can get through the walk over past the audience
/// stands"; the parts ran to -86.6 and from -81.6, leaving 0.9 m and 1.1 m).
const STANDS: [[f32; 2]; 2] = [[-95.0, -88.2], [-80.0, -16.0]];
const TIERS: usize = 7;
const TIER: [f32; 3] = [1.4, 0.5, 0.6];
const STAND_ROOF: f32 = 7.4;
const SEAT: f32 = 0.6;
/// The footbridge: its deck's x0 and x1, its top's height; a step's rise and tread (the corner
/// building's stair's, D-131).
const BRIDGE: [f32; 2] = [-85.3, -82.7];
/// (7.4 m since D-136's addition: over the highway's sound wall and its cap too)
const DECK: f32 = 7.4;
/// The car park inside the highway at the footbridge's town end (D-136's addition): x0, z0, x1,
/// z1 (z out of the highway's inner edge, negative toward the town); its bays' width and depth; the
/// cars standing in it, each its row (north or not), its bay's number in the row and its model.
const PARK: [f32; 4] = [-112.0, -59.0, -60.0, -21.0];
const PARK_BAY: [f32; 2] = [3.0, 6.0];
const PARKED: [(bool, usize, &str); 6] = [
    (true, 2, "sedan"),
    (true, 5, "hatch"),
    (true, 10, "wagon"),
    (false, 1, "mini"),
    (false, 7, "pickup"),
    (false, 13, "van"),
];
const RISE: f32 = 0.18;
const TREAD: f32 = 0.28;
/// The crowd's shirts and faces: colour slots the page has.
const SHIRTS: [&str; 12] = [
    "cont0", "cont1", "cont2", "cont4", "mcred", "mcyellow", "phone", "hazard", "awning1", "booth",
    "copwhite", "pump",
];
const FACES: [&str; 3] = ["counter", "carton", "pallet"];
/// The floodlights' colour, as the masts' (`track::FLOOD`).
const FLOOD: &str = "#e4ecff";

/// A small hash of two counts, for the crowd's gaps and colours.
fn hash(a: usize, b: usize) -> u32 {
    ((a as u32).wrapping_mul(73_856_093) ^ (b as u32).wrapping_mul(19_349_663))
        .wrapping_mul(2_654_435_761)
        >> 13
}

impl Gen {
    /// The pits (see the module's note), on the north straight behind its middle.
    pub(super) fn pits(&mut self, h0: f32) {
        let e = h0 + EDGE_IN;
        let to = h0 + TRACK_OUT;
        let back = e + BAY_DEEP;
        let bay = [-BAY_HALF, to, BAY_HALF, back];
        // ---- the bay: its floor, its walls and the fence over them
        self.flat(-BAY_HALF, to, BAY_HALF, back, 0.012, "lot", 3.0);
        let t = EDGE_THICK;
        // (the side walls start a centimetre behind the closing wall's back face and their caps
        // a centimetre past its cap, and stop short of the back wall's, so no two faces share a
        // place where they meet; the back wall runs across their ends)
        let walls = [
            (
                [-BAY_HALF - t, e + t + 0.01],
                [-BAY_HALF, back],
                [-0.1, 0.1, 0.11, -0.11],
            ),
            (
                [BAY_HALF, e + t + 0.01],
                [BAY_HALF + t, back],
                [-0.1, 0.1, 0.11, -0.11],
            ),
            (
                [-BAY_HALF - t, back],
                [BAY_HALF + t, back + t],
                [-0.1, 0.1, -0.1, 0.1],
            ),
        ];
        for ([x0, z0], [x1, z1], [cx0, cx1, cz0, cz1]) in walls {
            self.bx(x0, -0.15, z0, x1, HW_WALL_HEIGHT, z1, "concrete", 3.0);
            self.bx(
                x0 + cx0,
                HW_WALL_HEIGHT,
                z0 + cz0,
                x1 + cx1,
                HW_WALL_HEIGHT + 0.15,
                z1 + cz1,
                "concrete",
                3.0,
            );
            let mid = Vec3::new(
                (x0 + x1) / 2.0,
                (HW_WALL_HEIGHT + track::EDGE_FENCE) / 2.0,
                (z0 + z1) / 2.0,
            );
            self.c.fences.push((
                mid.into(),
                [
                    (x1 - x0) / 2.0 + 0.06,
                    (track::EDGE_FENCE - HW_WALL_HEIGHT) / 2.0,
                    (z1 - z0) / 2.0 + 0.06,
                ],
                [0.0, 0.0, 0.0, 1.0],
            ));
        }
        // ---- the pit lane: the wall along the track, the line before the boxes, the boxes
        let [off, thick, high, run] = PIT_WALL;
        self.bx(
            -run,
            0.0,
            to + off,
            run,
            high,
            to + off + thick,
            "concrete",
            3.0,
        );
        // the tapers: a line from the track's edge at the bay's ends in to the pit wall's ends, where
        // a car leaves the racing line for the lane and comes back to it (D-136's addition)
        for side in [-1.0f32, 1.0] {
            let a = Vec3::new(side * BAY_HALF, 0.024, to + 0.3);
            let b = Vec3::new(side * run, 0.024, to + off + thick / 2.0);
            let along = b - a;
            let across = Vec3::new(-along.z, 0.0, along.x).normalize() * 0.15;
            self.facing(
                (a - across * 0.5).into(),
                along.into(),
                across.into(),
                [0.0, 1.0, 0.0],
                "stripe",
                9.0,
            );
        }
        self.flat(
            -run,
            e + BOXES[0] - 0.6,
            run,
            e + BOXES[0] - 0.45,
            0.022,
            "stripe",
            9.0,
        );
        let bays = self.garage_bays();
        let mut boxes = Vec::new();
        for &(x0, x1) in &bays {
            let r = [x0 + 1.0, e + BOXES[0], x1 - 1.0, e + BOXES[1] - 0.3];
            self.outline(r, 0.15, 0.025, "stripe");
            boxes.push(r);
        }
        // ---- the garage
        self.garage(e, &bays);
        // the terminal in the middle bay, by its back wall, facing the pit lane
        let (mx0, mx1) = bays[1];
        let kiosk = self.pit_kiosk(mx1 - 3.0, e + BOXES[1] + GARAGE_DEEP - 2.0);
        // the pad, in the pit lane before the middle box, facing down the lane (west)
        let pad = [(mx0 + mx1) / 2.0 - 6.0, 0.0, to + off + thick + 6.0];
        self.outline(
            [pad[0] - 2.8, pad[2] - 1.5, pad[0] + 2.8, pad[2] + 1.5],
            0.12,
            0.025,
            "hazard",
        );
        // ---- race control, and the stand
        self.race_control(e);
        for part in STANDS {
            self.stand(e, part);
        }
        // ---- the footbridge
        let deck = self.footbridge(h0, e);
        let (park, parked) = self.car_park(h0);
        self.c.pits = Some(Pits {
            bay,
            boxes,
            pad,
            heading: 270.0,
            kiosk,
            bridge: deck,
            deck: DECK,
            park,
            parked,
            control: [
                CONTROL[0],
                e + BOXES[1] + 0.3,
                CONTROL[1],
                e + BOXES[1] + 10.3,
            ],
            garage: bays
                .iter()
                .map(|&(a, b)| [a, e + BOXES[1], b, e + BOXES[1] + GARAGE_DEEP - WALL])
                .collect(),
        });
    }

    /// The garage's three bays (x0, x1 inside the walls between them).
    fn garage_bays(&self) -> Vec<(f32, f32)> {
        let [x0, x1] = GARAGE;
        let inner = (x1 - x0 - 2.0 * WALL - 2.0 * WALL) / 3.0;
        (0..3)
            .map(|k| {
                let a = x0 + WALL + k as f32 * (inner + WALL);
                (a, a + inner)
            })
            .collect()
    }

    /// A rectangle's outline painted on the ground (x0, z0, x1, z1), `w` m wide, `y` m up.
    fn outline(&mut self, r: [f32; 4], w: f32, y: f32, s: &str) {
        let [x0, z0, x1, z1] = r;
        self.flat(x0, z0, x1, z0 + w, y, s, 9.0);
        self.flat(x0, z1 - w, x1, z1, y, s, 9.0);
        self.flat(x0, z0 + w, x0 + w, z1 - w, y, s, 9.0);
        self.flat(x1 - w, z0 + w, x1, z1 - w, y, s, 9.0);
    }

    /// The garage behind the pit boxes: its back and side walls, the walls between its bays, the
    /// fascia over the openings, the roof; its lights inside, its floods out over the boxes, its
    /// sign.
    fn garage(&mut self, e: f32, bays: &[(f32, f32)]) {
        let [x0, x1] = GARAGE;
        let (z0, z1) = (e + BOXES[1], e + BOXES[1] + GARAGE_DEEP);
        let h = GARAGE_HIGH;
        self.bx(x0, 0.0, z1 - WALL, x1, h, z1, "cladding", 3.0);
        for (a, b) in [(x0, x0 + WALL)]
            .into_iter()
            .chain(bays.windows(2).map(|w| (w[0].1, w[1].0)))
            .chain([(x1 - WALL, x1)])
        {
            self.bx(a, 0.0, z0, b, h, z1 - WALL, "cladding", 3.0);
        }
        // (the fascia a centimetre proud of the walls' fronts and sides, so their faces never
        // share a place)
        self.bx(
            x0 - 0.01,
            OPEN_HIGH,
            z0 - 0.01,
            x1 + 0.01,
            h,
            z0 + WALL,
            "cladding",
            3.0,
        );
        self.bx(
            x0 - 0.2,
            h,
            z0 - 0.4,
            x1 + 0.2,
            h + 0.3,
            z1 + 0.2,
            "roof",
            3.0,
        );
        for &(a, b) in bays {
            let m = (a + b) / 2.0;
            self.ceiling_light(m, h, (z0 + z1) / 2.0, true, 6.0, "#f2f6ff", 1.0, 14.0);
            // a flood under the fascia, out and down over its box
            self.light(
                m,
                OPEN_HIGH - 0.2,
                z0 - 0.6,
                FLOOD,
                1.6,
                16.0,
                STEADY,
                Lo {
                    dir: Some((Vec3::new(0.0, -0.8, -0.6)).normalize().into()),
                    co: 0.25,
                    ci: 0.7,
                    halo: Some(1.5),
                    ..Lo::default()
                },
            );
        }
        self.named(
            (x0 + x1) / 2.0,
            (OPEN_HIGH + h) / 2.0,
            z0 - 0.03,
            0.0,
            -1.0,
            6.0,
            1.1,
            "PITS",
            "#ffd23a",
        );
        // floods on the roof's front edge, out over the pit lane to the track
        for x in [x0 + 12.0, x1 - 12.0] {
            self.flood(Vec3::new(x, h + 1.0, z0 - 0.2));
        }
    }

    /// A floodlight out over the pit lane and the track from `at` (drawn as its lamp's glow).
    fn flood(&mut self, at: Vec3) {
        self.e_box(
            STEADY,
            at.x - 0.4,
            at.y - 0.06,
            at.z - 0.4,
            at.x + 0.4,
            at.y,
            at.z + 0.4,
            FLOOD,
        );
        self.light(
            at.x,
            at.y - 0.2,
            at.z - 0.6,
            FLOOD,
            2.4,
            30.0,
            STEADY,
            Lo {
                dir: Some(Vec3::new(0.0, -0.6, -0.8).normalize().into()),
                co: 0.3,
                ci: 0.75,
                halo: Some(3.0),
                ..Lo::default()
            },
        );
    }

    /// The garage's terminal at (x, z) facing -z, drawn as the dealership's (a post, a sloped head,
    /// a lit screen): its screen's middle.
    fn pit_kiosk(&mut self, kx: f32, kz: f32) -> [f32; 3] {
        self.bx(
            kx - 0.22,
            0.0,
            kz - 0.16,
            kx + 0.22,
            0.85,
            kz + 0.16,
            "metal",
            3.0,
        );
        let tilt = Quat::from_rotation_x(0.35);
        let head = Vec3::new(kx, 1.07, kz);
        self.rbox(head, [0.34, 0.24, 0.06], tilt, "metal");
        let up = tilt * Vec3::Y;
        let out = tilt * Vec3::NEG_Z;
        let c = head + out * 0.07;
        self.e_quad(
            STEADY,
            c.into(),
            [0.29, 0.0, 0.0],
            (up * 0.2).into(),
            "#4fc8ff",
        );
        self.light(
            kx,
            1.15,
            kz - 0.6,
            "#5fd0ff",
            0.7,
            5.0,
            STEADY,
            Lo {
                halo: Some(0.8),
                ..Lo::default()
            },
        );
        [kx, 1.07, kz]
    }

    /// Race control by the start line: a concrete base, a glass cab on it, a roof; its sign to the
    /// track, a flood from its roof.
    fn race_control(&mut self, e: f32) {
        let [x0, x1] = CONTROL;
        let (z0, z1) = (e + BOXES[1] + 0.3, e + BOXES[1] + 10.3);
        let b = CONTROL_BASE;
        self.bx(x0, 0.0, z0, x1, b, z1, "concrete", 3.0);
        self.bx(
            x0 - 0.3,
            b,
            z0 - 0.3,
            x1 + 0.3,
            b + CONTROL_CAB,
            z1 + 0.3,
            "glass",
            3.0,
        );
        self.bx(
            x0 - 0.5,
            b + CONTROL_CAB,
            z0 - 0.5,
            x1 + 0.5,
            b + CONTROL_CAB + 0.4,
            z1 + 0.5,
            "roof",
            3.0,
        );
        self.named(
            (x0 + x1) / 2.0,
            b - 1.4,
            z0 - 0.03,
            0.0,
            -1.0,
            8.0,
            1.1,
            "RACE CONTROL",
            "#7ad8ff",
        );
        self.flood(Vec3::new((x0 + x1) / 2.0, b + CONTROL_CAB + 0.9, z0 - 0.5));
    }

    /// The stand's part from `x0` to `x1`: its tiers, its walls, its roof, its lights, and its
    /// crowd.
    fn stand(&mut self, e: f32, [x0, x1]: [f32; 2]) {
        let z0 = e + BOXES[1] + 0.3;
        let [deep, rise, first] = TIER;
        let top = |i: usize| first + rise * i as f32;
        let zb = z0 + deep * TIERS as f32;
        // the front wall, the tiers, the back and side walls, the roof
        self.bx(x0, 0.0, z0 - 0.4, x1, 1.1, z0, "concrete", 3.0);
        for i in 0..TIERS {
            let za = z0 + deep * i as f32;
            self.bx(x0, 0.0, za, x1, top(i), za + deep, "concrete", 3.0);
        }
        self.bx(x0, 0.0, zb, x1, STAND_ROOF, zb + 0.4, "concrete", 3.0);
        for (a, b) in [(x0 - 0.4, x0), (x1, x1 + 0.4)] {
            self.bx(
                a,
                0.0,
                z0 - 0.4,
                b,
                top(TIERS - 1) + 1.2,
                zb + 0.4,
                "concrete",
                3.0,
            );
        }
        let rz0 = z0 + deep * 2.0;
        self.bx(
            x0 - 0.4,
            STAND_ROOF,
            rz0,
            x1 + 0.4,
            STAND_ROOF + 0.3,
            zb + 0.4,
            "roof",
            3.0,
        );
        // (a lamp under its roof every 20 m or so: three over the long part, one over the short)
        let lamps = ((x1 - x0) / 20.0).round().max(1.0) as usize;
        for k in 0..lamps {
            let x = x0 + (x1 - x0) * (k as f32 + 0.5) / lamps as f32;
            self.light(
                x,
                STAND_ROOF - 0.3,
                rz0 + 0.5,
                "#f2f6ff",
                1.2,
                16.0,
                STEADY,
                Lo {
                    dir: Some(Vec3::new(0.0, -0.8, -0.6).normalize().into()),
                    co: 0.25,
                    ci: 0.7,
                    halo: Some(1.5),
                    ..Lo::default()
                },
            );
        }
        // the crowd: on each tier a row standing a little in from its front, facing the track; a
        // body and a head each, quads only; one place in five empty
        let n = ((x1 - x0 - SEAT) / SEAT) as usize;
        for i in 0..TIERS {
            let zf = z0 + deep * i as f32 + 0.45;
            let y = top(i);
            for j in 0..n {
                let h = hash(i, j);
                if h % 5 == 0 {
                    continue;
                }
                let x = x0 + SEAT * (j as f32 + 1.0);
                let lean = ((h >> 4) % 7) as f32 * 0.02 - 0.06;
                let shirt = SHIRTS[(h >> 7) as usize % SHIRTS.len()];
                let face = FACES[(h >> 11) as usize % FACES.len()];
                // (each a quad to the track and its twin behind it, so seen from the back of the
                // stand they stand there too and no face is seen from behind)
                for n in [[0.0, 0.0, -1.0], [0.0, 0.0, 1.0]] {
                    self.facing(
                        [x - 0.22 + lean, y + 0.1, zf],
                        [0.44, 0.0, 0.0],
                        [0.0, 0.7, 0.0],
                        n,
                        shirt,
                        3.0,
                    );
                    self.facing(
                        [x - 0.11 + lean, y + 0.86, zf],
                        [0.22, 0.0, 0.0],
                        [0.0, 0.24, 0.0],
                        n,
                        face,
                        3.0,
                    );
                }
            }
        }
    }

    /// The footbridge (see the module's note): a landing on the grass inside the north straight
    /// with its stair down to the east, a deck over the track and the pit lane's west end, a
    /// landing in the bay with its stair down to the north; railings along the deck; a lamp over
    /// the track. Its deck (x0, z0, x1, z1).
    fn footbridge(&mut self, h0: f32, e: f32) -> [f32; 4] {
        let [x0, x1] = BRIDGE;
        let (za, zb) = (h0 + WALL_OUT + 3.2, h0 + WALL_OUT + 6.2);
        let (zc, zd) = (e + BOXES[1] - 0.7, e + BOXES[1] + 2.3);
        // (and on over the highway to its town side, D-136's addition: a landing there, a stair
        // down toward the car park)
        let (zt0, zt1) = (h0 - 5.0, h0 - 2.0);
        // the landings, solid to the ground
        self.bx(x0, 0.0, za, x1, DECK, zb, "concrete", 3.0);
        self.bx(x0, 0.0, zc, x1, DECK, zd, "concrete", 3.0);
        self.bx(x0, 0.0, zt0, x1, DECK, zt1, "concrete", 3.0);
        // the stairs: each step solid to the ground, so nothing is under them
        let steps = (DECK / RISE).floor() as usize;
        for k in 0..steps {
            let y = DECK - RISE * (k + 1) as f32;
            let xa = x1 + TREAD * k as f32;
            self.bx(xa, 0.0, za + 0.2, xa + TREAD, y, zb - 0.2, "concrete", 3.0);
            let zs = zd + TREAD * k as f32;
            self.bx(x0 + 0.2, 0.0, zs, x1 - 0.2, y, zs + TREAD, "concrete", 3.0);
            let zt = zt0 - TREAD * (k + 1) as f32;
            self.bx(x0 + 0.2, 0.0, zt, x1 - 0.2, y, zt + TREAD, "concrete", 3.0);
        }
        // the deck between the landings, and the railings: the west side all along, the east side
        // but where the inner stair leaves
        self.bx(x0, DECK - 0.3, zt1, x1, DECK, za, "concrete", 3.0);
        self.bx(x0, DECK - 0.3, zb, x1, DECK, zc, "concrete", 3.0);
        let rail = DECK + 1.1;
        self.bx(x0, DECK, zt0, x0 + 0.1, rail, zd, "steel", 3.0);
        self.bx(x1 - 0.1, DECK, zt0, x1, rail, za + 0.1, "steel", 3.0);
        self.bx(x1 - 0.1, DECK, zb - 0.1, x1, rail, zd, "steel", 3.0);
        // a lamp under the deck over the track, and one over the highway
        let m = h0 + track::TRACK_IN + track::TRACK_WIDTH / 2.0;
        for z in [m, h0 + HW_WIDTH / 2.0] {
            self.light(
                (x0 + x1) / 2.0,
                DECK - 0.5,
                z,
                "#f2f6ff",
                1.4,
                14.0,
                STEADY,
                Lo {
                    dir: Some([0.0, -1.0, 0.0]),
                    co: 0.3,
                    ci: 0.75,
                    halo: Some(1.0),
                    ..Lo::default()
                },
            );
        }
        [x0, zt1, x1, zc]
    }

    /// The car park inside the highway at the footbridge's town end (D-136's addition): paving,
    /// two rows of painted bays facing an aisle, two lamps on posts in the aisle (static), and the
    /// cars that stand in it (made by the game, parked, their hand brakes on).
    #[allow(clippy::type_complexity)]
    fn car_park(&mut self, h0: f32) -> ([f32; 4], Vec<(&'static str, [f32; 3], f32)>) {
        let [x0, dz0, x1, dz1] = PARK;
        let (z0, z1) = (h0 + dz0, h0 + dz1);
        self.flat(x0, z0, x1, z1, 0.012, "lot", 3.0);
        let [w, deep] = PARK_BAY;
        let n = ((x1 - x0 - 2.0) / w) as usize;
        let mut parked = Vec::new();
        for (north, zr) in [(true, z1 - 1.0 - deep), (false, z0 + 1.0)] {
            for k in 0..=n {
                let x = x0 + 1.0 + w * k as f32;
                self.flat(x - 0.06, zr, x + 0.06, zr + deep, 0.022, "stripe", 9.0);
            }
            for &(_, bay, model) in PARKED.iter().filter(|p| p.0 == north) {
                let x = x0 + 1.0 + w * (bay as f32 + 0.5);
                // (nosed in: the north row facing north, the south row south)
                let heading = if north { 0.0 } else { 180.0 };
                parked.push((model, [x, 0.0, zr + deep / 2.0], heading));
            }
        }
        for x in [x0 + (x1 - x0) / 3.0, x0 + 2.0 * (x1 - x0) / 3.0] {
            let z = (z0 + z1) / 2.0;
            self.bx(
                x - 0.12,
                0.0,
                z - 0.12,
                x + 0.12,
                8.0,
                z + 0.12,
                "metal",
                3.0,
            );
            self.e_box(
                STEADY,
                x - 0.3,
                7.88,
                z - 0.3,
                x + 0.3,
                7.99,
                z + 0.3,
                "#ffd9a0",
            );
            self.bx(
                x - 0.32,
                8.0,
                z - 0.32,
                x + 0.32,
                8.12,
                z + 0.32,
                "metal",
                3.0,
            );
            self.light(
                x,
                7.7,
                z,
                "#ff9a3c",
                1.8,
                20.0,
                STEADY,
                Lo {
                    dir: Some([0.0, -1.0, 0.0]),
                    co: 0.25,
                    ci: 0.7,
                    halo: Some(3.0),
                    ..Lo::default()
                },
            );
        }
        ([x0, z0, x1, z1], parked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In the three towns the track's test builds: the pits in their bay behind the north
    /// straight's middle, its boxes, pad and terminal where they belong, the footbridge from the
    /// grass inside the track over it into the bay, high enough for anything that drives; a gate
    /// at every side's middle with a gate lamp either side of it, the same distance off, and no
    /// lamp in its mouth.
    #[test]
    fn the_pits_stand_in_a_bay_at_the_north_gate() {
        for seed in [1987, 7, 42] {
            let c = generate(seed);
            let h0 = c.half + HW_VERGE;
            let p = c.pits.as_ref().expect("the pits");
            let (e, to) = (h0 + EDGE_IN, h0 + TRACK_OUT);
            assert_eq!(p.bay, [-BAY_HALF, to, BAY_HALF, e + BAY_DEEP]);
            let inside = |r: [f32; 4], x: f32, z: f32| x > r[0] && x < r[2] && z > r[1] && z < r[3];
            let lane = to + PIT_WALL[0] + PIT_WALL[1];
            assert_eq!(p.boxes.len(), 3);
            for b in &p.boxes {
                assert!(inside(p.bay, b[0], b[1]) && inside(p.bay, b[2], b[3]));
                assert!(b[1] > lane, "a box on the pit wall's track side");
            }
            assert!(inside(p.bay, p.pad[0], p.pad[2]) && p.pad[2] > lane + 2.0);
            let [gx0, gx1] = GARAGE;
            assert!(p.kiosk[0] > gx0 && p.kiosk[0] < gx1 && p.kiosk[2] > e + BOXES[1]);
            // the footbridge: its deck from the grass inside the track to past the pit lane
            let d = p.bridge;
            // (from the town's side of the highway, D-136's addition)
            assert!(d[1] < h0 && d[1] > h0 - 5.0);
            assert!(d[3] > p.boxes[0][1] - 1.0 && d[3] < e + BAY_DEEP);
            assert!(p.deck - 0.3 > 5.0, "under the deck {} m", p.deck - 0.3);
            // a gate at every side's middle, a gate lamp either side of it, no lamp in its mouth
            let tr = c.track.as_ref().unwrap();
            for g in &tr.gates {
                let mut off: Vec<f32> = c
                    .posts
                    .iter()
                    .filter(|q| q.file == "gate-lamp" && q.base.distance(g.mid) < 25.0)
                    .map(|q| (q.base - g.mid).dot(g.along))
                    .collect();
                off.sort_by(f32::total_cmp);
                assert_eq!(
                    off.len(),
                    2,
                    "seed {seed}: the {} gate's lamps {off:?}",
                    g.name
                );
                assert!(
                    (off[0] + off[1]).abs() < 1e-3 && (off[1] - GATE_LAMP_OUT).abs() < 1e-3,
                    "seed {seed}: the {} gate's lamps {off:?}",
                    g.name
                );
                assert!(
                    c.posts
                        .iter()
                        .filter(|q| q.file == "highway-lamp")
                        .all(
                            |q| (q.base - g.mid).dot(g.along).abs() > track::GATE_MOUTH / 2.0
                                || (q.base - g.mid).dot(g.out).abs() > 30.0
                        ),
                    "seed {seed}: a highway lamp in the {} gate's mouth",
                    g.name
                );
            }
            println!(
                "PITS seed {seed}: the bay {:?}; boxes {:?}; the pad ({:.1}, {:.1}) facing {}; the terminal ({:.1}, {:.1}); the bridge's deck {:?}, {:.1} m up; {} gate lamps",
                p.bay,
                p.boxes,
                p.pad[0],
                p.pad[2],
                p.heading,
                p.kiosk[0],
                p.kiosk[2],
                p.bridge,
                p.deck,
                c.posts.iter().filter(|q| q.file == "gate-lamp").count()
            );
        }
    }
}
