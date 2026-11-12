//! The pits of the race track (D-136; the owner, 2026-11-08: "if we make the north gate the start
//! line, let's add some more there (outside the loop?) like a fake audience stadium, tower, and
//! garage and pit stop (that actually repairs vehicles) and some kind of walk bridge over the
//! track to access from inside the loop by foot"). Inside the loop since D-140 (the owner,
//! 2026-11-10: "race track bldgs inside the loop, turn the north part of the highway into a bridge
//! so that you can access the bldgs under the highway"): they stood in a bay cut out of the
//! closing wall behind the north straight's middle; they are its mirror now, across the track on
//! its inside, under and before the highway's bridge (`bridge.rs`); the stand and race control are
//! back outside the track in a bay of the closing wall since D-140's third addition.
//!
//! - **The pit lane**: the grass inside the north straight paved over the pits' span
//!   (`track::PITS_HALF` either way), a pit wall along the track's inner edge with the lane's ends
//!   open (in at the east, out at the west, the race's way, so the way out runs onto the grid), three
//!   pit boxes before the garage. A worn vehicle stopped in a box is made new, as in the auto shop's
//!   repair bay (`play::shop`'s `repair_bay`, D-36, D-44).
//! - **The garage**: by the factory since D-140's addition (the owner, 2026-11-10: "i mainly want
//!   the pit stop and garages closer to the factory that creates cars", then "well the pit stop
//!   needs to be right along the track, so maybe that can still exist under the bridge? or in a
//!   gap between race track and bridge?"): three bays south of the bridge, open to the north, 8 m
//!   off the factory's north wall, a wide door in each bay's back, the third's before the
//!   factory's north-west door; in the middle one a terminal like the dealership's builds a car on
//!   the pad before it, facing north (`Pits::pad`). From the factory a car drives through a bay,
//!   out of its front and north through the pit garage's gate under the deck's inner edge, across
//!   the band under the deck, to the pit lane. The pit boxes stay along the lane.
//! - **The fence**: along the deck's inner edge under the bridge, between the north district and
//!   the track, with a gate where each main street runs on under the deck and one on the garage's
//!   way (`NORTH_GATES`), hung as the closing wall's gates (`play::track`).
//! - **Race control**: in the stand's bay outside the track (D-136's, back since D-140's third
//!   addition; the owner, 2026-11-11: "i lost track of the track updates, did the audience and the
//!   tower get moved back outside the track loop? i'd like that please"; under the bridge's deck,
//!   low, between): a concrete base 10 m high and its glass cab on it by the start's straight, the
//!   timing tower and the photo board beside it (`city/laps.rs`).
//! - **The stand**: seven tiers of concrete under a roof in the bay, west of race control, its
//!   crowd quads drawn on the tiers and never bodies (a body and a head, each a quad to the track
//!   and its twin behind: eight triangles a spectator): cheap to draw, as the owner's family's
//!   iMacs need.
//! - **The bay** (`track::BAY`, `BAY_DEEP`): behind the north straight the closing wall opens and
//!   the world goes 30 m further out there, walled round as the closing wall is, the unseen fence
//!   over its walls; the barrier along the track's gravel stands between the track and the bay.
//! - **The footbridge**: from inside the north straight by the pits' ground's west end, up a
//!   stair, over the track and its run-off, and down a stair into the bay beside the stand.
//!
//! Its parts are the race track's (`City::track_parts`), made at the first step with it. Nothing
//! here draws from the town's random numbers: the crowd's gaps and colours are a hash of where
//! each stands.

use super::track::{BAY, BAY_DEEP, EDGE_IN, PITS_DEEP, PITS_HALF, TRACK_IN, TRACK_OUT, WALL_OUT};
use super::*;

/// The pits as made, for the game and the page: their ground (x0, z0, x1, z1), the pit boxes (x0,
/// z0, x1, z1) where a worn vehicle stopped is made new, the pad the terminal builds on and the way
/// a car built there faces (degrees, 0 along +z, 90 along +x), the terminal's screen's middle (it
/// faces +z, to the pit lane).
#[derive(Serialize, Clone, Debug)]
pub struct Pits {
    pub ground: [f32; 4],
    pub boxes: Vec<[f32; 4]>,
    pub pad: [f32; 3],
    pub heading: f32,
    pub kiosk: [f32; 3],
    /// The car park at the north district's west end (D-136's addition; x0, z0, x1, z1) and its
    /// cars: a model, where it stands (its middle on the ground) and which way it faces (degrees,
    /// 0 along +z).
    pub park: [f32; 4],
    pub parked: Vec<(&'static str, [f32; 3], f32)>,
    /// The stand's bay outside the track (x0, z0, x1, z1), and the footbridge's deck (x0, z0, x1,
    /// z1) and its top (D-140's third addition).
    pub bay: [f32; 4],
    pub bridge: [f32; 4],
    pub deck: f32,
    /// Race control's base (x0, z0, x1, z1), for the switch on its wall (D-136).
    pub control: [f32; 4],
    /// The garage's bays' floors (x0, z0, x1, z1), where the clear switch sets players down, and
    /// the line behind the stand and the garage (z) where it sets the rest.
    pub garage: Vec<[f32; 4]>,
    pub behind: f32,
}

/// The pit wall: how far in from the track's inner edge it stands, its thickness and height, and
/// how far either way along the straight it runs (the lane's ends past it are the way in and out).
const PIT_WALL: [f32; 4] = [2.0, 0.6, 1.0, PIT_WALL_RUN];
/// How far either way the pit wall runs (m; D-136's addition: 70 m left the lane's ends 26 m to
/// leave the racing line in, now they are 56 m long, a taper painted in each).
pub const PIT_WALL_RUN: f32 = 40.0;
/// The pit boxes' front and back in from the sound wall's outer face (m; they stood as far out past
/// the closing wall's face in the bay).
const BOXES: [f32; 2] = [3.2, 8.7];
/// The garage: from x0 to x1, between the two streets that run on under the bridge (their kerbs at
/// x ±33), its depth and height (under the bridge's deck, all the way up there: its underside 6.2
/// m up), its walls' thickness, the opening's height, the door in its middle bay's back wall
/// (wide, high).
const GARAGE: [f32; 2] = [55.0, 103.0];
const GARAGE_DEEP: f32 = 12.0;
const GARAGE_HIGH: f32 = 5.2;
const WALL: f32 = 0.5;
const OPEN_HIGH: f32 = 4.6;
const BACK_DOOR: [f32; 2] = [8.0, 4.6];
/// The garage's front (its open side, to the bridge and the pit lane beyond it) and its depth
/// from there back toward the factory's north wall (D-140's addition; the owner: "i mainly want
/// the pit stop and garages closer to the factory that creates cars"; then "the pit stop needs to
/// be right along the track"): its back 8 m from the factory's north wall, its third bay's back
/// door before the factory's north-west door, so a car drives out of the factory, through a bay
/// and out of its front, and on north under the bridge to the pit lane.
const GARAGE_FRONT: f32 = 263.0;
/// The pit boxes along the lane under the bridge's deck (x0, x1 of each): where the garage's
/// bays' boxes stood before the garage moved.
const BOX_X: [[f32; 2]; 3] = [[-26.5, -10.5], [-8.0, 8.0], [10.5, 26.5]];
/// The fence between the north district and the track under the bridge (D-140's addition; the
/// owner: "we're still need gates protecting the track"): along the deck's inner edge from one
/// ramp's end to the other, 2.6 m high, a gate where each street runs under it to the pits and
/// one on the way from the garage (each opening's middle, x; all `NORTH_GATE_WIDE` m wide; which
/// way along z its leaves swing open: the streets' south into the district, so that open they do
/// not stand across the way under the deck along the fence, the garage's north, so that they do
/// not swing into what stands on its pad 5.8 m before the fence).
pub const NORTH_GATES: [(f32, &str, f32); 3] = [
    (-41.0, "north-west street", -1.0),
    (41.0, "north-east street", -1.0),
    (79.0, "pit garage", 1.0),
];
pub const NORTH_GATE_WIDE: f32 = 16.0;
const FENCE: [f32; 2] = [0.4, 2.6];
/// Race control, in the stand's bay outside the track since D-140's third addition (as it stood
/// in D-136's bay; under the bridge's deck before, a base 3.2 m and a cab 2.2 m): x0, x1; its
/// base's height, its cab's height.
const CONTROL: [f32; 2] = [-6.0, 4.0];
const CONTROL_BASE: f32 = 10.0;
const CONTROL_CAB: f32 = 3.0;
/// The stand in its bay outside the track (D-140's third addition; the owner: "i'd like that
/// please"): x0, x1 of each of its two parts, either side of the footbridge's stair down into the
/// bay with an aisle 2.3 m wide or more between, west of race control and the timing tower (as
/// D-136's stand, 79 m in two parts; its west part to the bay's west wall); its tiers (how many,
/// each one's depth and rise, the first's height), its roof's height; a spectator's spacing along
/// a tier.
const STANDS: [[f32; 2]; 2] = [[-99.4, -88.2], [-80.0, -24.0]];
const TIERS: usize = 7;
const TIER: [f32; 3] = [1.4, 0.5, 0.6];
const STAND_ROOF: f32 = 7.4;
/// How far past the closing wall's inner face the stand's and race control's fronts stand in the
/// bay (m, as in D-136's, where the pit boxes stood before them).
const BAY_FRONT: f32 = 9.0;
/// The footbridge over the track to the bay (D-140's third addition, where D-136's stood): its
/// deck's x0 and x1, toward the pits' ground's west end, its stair down inside the track to the
/// west, clear of the pit lane's way out by the track's edge; its top's height (over the gravel's barrier and anything
/// driven on the track); a step's rise and tread (the corner building's stair's, D-131).
const BRIDGE: [f32; 2] = [-85.3, -82.7];
const DECK: f32 = 7.4;
const RISE: f32 = 0.18;
const TREAD: f32 = 0.28;
const SEAT: f32 = 0.6;
/// The car park in the north district by the dealership (D-136's addition, at the footbridge's
/// town end then): x0, z0, x1, z1 (z out of the highway's inner edge, negative toward the town);
/// its bays' width and depth; the cars standing in it, each its row (north or not), its bay's
/// number in the row and its model (its sedan moved to the fountain where players start, D-140:
/// "let's move one jeep, one bike, one ebike, one sedan next to a spawn point").
const PARK: [f32; 4] = [-112.0, -59.0, -60.0, -21.0];
const PARK_BAY: [f32; 2] = [3.0, 6.0];
const PARKED: [(bool, usize, &str); 5] = [
    (true, 5, "hatch"),
    (true, 10, "wagon"),
    (false, 1, "mini"),
    (false, 7, "pickup"),
    (false, 13, "van"),
];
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
    /// The pits (see the module's note), inside the north straight before its middle.
    pub(super) fn pits(&mut self, h0: f32) {
        let ed = h0 + TRACK_IN;
        let w = h0 + WALL_OUT;
        let ground = [-PITS_HALF, w - PITS_DEEP, PITS_HALF, ed];
        // ---- their ground, paved from the band under the bridge to the track's edge
        self.flat(
            ground[0], ground[1], ground[2], ground[3], 0.012, "lot", 3.0,
        );
        // ---- the pit lane: the wall along the track, the line before the boxes, the boxes
        let [off, thick, high, run] = PIT_WALL;
        self.bx(
            -run,
            0.0,
            ed - off - thick,
            run,
            high,
            ed - off,
            "concrete",
            3.0,
        );
        // the tapers: a line from the track's edge at the pits' ends in to the pit wall's ends,
        // where a car leaves the racing line for the lane and comes back to it (D-136's addition)
        for side in [-1.0f32, 1.0] {
            // (from 20 cm inside the pits' ends: the grass beyond them is 3 cm up)
            let a = Vec3::new(side * (PITS_HALF - 0.2), 0.024, ed - 0.3);
            let b = Vec3::new(side * run, 0.024, ed - off - thick / 2.0);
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
            w - BOXES[0] + 0.45,
            run,
            w - BOXES[0] + 0.6,
            0.022,
            "stripe",
            9.0,
        );
        let bays = self.garage_bays();
        let mut boxes = Vec::new();
        for [x0, x1] in BOX_X {
            let r = [x0, w - BOXES[1] + 0.3, x1, w - BOXES[0]];
            self.outline(r, 0.15, 0.025, "stripe");
            boxes.push(r);
        }
        let front = w - BOXES[1];
        // ---- the garage, by the factory south of the bridge, and its paving
        let gf = GARAGE_FRONT;
        let [gx0, gx1] = GARAGE;
        // (from the factory's own paving's edge, 6 m out of its north wall)
        self.flat(
            gx0 - 2.0,
            grow::FACTORY[3] + 6.0,
            gx1 + 2.0,
            h0 - 4.7,
            lot::PAVE,
            "lot",
            3.0,
        );
        self.garage(gf, &bays);
        // the terminal in the middle bay, by its side wall near the back, facing the front
        let (mx0, mx1) = bays[1];
        let kiosk = self.pit_kiosk(mx0 + 1.5, gf - GARAGE_DEEP + 2.0);
        // the pad, before the middle bay, facing north toward the bridge and the pit lane
        let pad = [(mx0 + mx1) / 2.0, 0.0, gf + 4.0];
        // ---- the fence under the bridge's inner edge and its gates' openings
        let fz = h0 - 0.2;
        let half = NORTH_GATE_WIDE / 2.0 + 0.4;
        let mut cuts = vec![-BRIDGE_OPEN];
        for (x, _, _) in NORTH_GATES {
            cuts.push(x - half);
            cuts.push(x + half);
        }
        cuts.push(BRIDGE_OPEN);
        for pair in cuts.chunks(2) {
            self.bx(
                pair[0],
                0.0,
                fz - FENCE[0],
                pair[1],
                FENCE[1],
                fz,
                "concrete",
                3.0,
            );
        }
        self.outline(
            [pad[0] - 2.8, pad[2] - 1.5, pad[0] + 2.8, pad[2] + 1.5],
            0.12,
            // (over the garage's paving)
            lot::PAVE + 0.01,
            "hazard",
        );
        // ---- the stand's bay outside the track: its walls, race control, the stand, the footbridge
        let e = h0 + EDGE_IN;
        let bay = self.stand_bay(h0);
        self.race_control(e + BAY_FRONT);
        for part in STANDS {
            self.stand(e + BAY_FRONT, part);
        }
        let bridge = self.footbridge(h0, e);
        let (park, parked) = self.car_park(h0);
        self.c.pits = Some(Pits {
            ground,
            boxes,
            pad,
            heading: 0.0,
            kiosk,
            park,
            parked,
            bay,
            bridge,
            deck: DECK,
            control: [
                CONTROL[0],
                e + BAY_FRONT + 0.3,
                CONTROL[1],
                e + BAY_FRONT + 10.3,
            ],
            garage: bays
                .iter()
                .map(|&(a, b)| [a, gf - GARAGE_DEEP + WALL, b, gf])
                .collect(),
            behind: front - 10.3 - 1.8,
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

    /// The garage behind the pit boxes, its open front at `zf` and its back toward the town: its
    /// back and side walls (a door in the middle bay's back), the walls between its bays, the
    /// fascia over the openings, the roof; its lights inside, its floods out over the boxes, its
    /// sign.
    fn garage(&mut self, zf: f32, bays: &[(f32, f32)]) {
        let [x0, x1] = GARAGE;
        let (z0, z1) = (zf - GARAGE_DEEP, zf);
        let h = GARAGE_HIGH;
        // (its back wall a door in every bay, wide enough to drive through, D-140's addition)
        let [dw, dh] = BACK_DOOR;
        let mut from = x0;
        for &(a, b) in bays {
            let m = (a + b) / 2.0;
            self.bx(from, 0.0, z0, m - dw / 2.0, h, z0 + WALL, "cladding", 3.0);
            self.bx(
                m - dw / 2.0,
                dh,
                z0,
                m + dw / 2.0,
                h,
                z0 + WALL,
                "cladding",
                3.0,
            );
            from = m + dw / 2.0;
        }
        self.bx(from, 0.0, z0, x1, h, z0 + WALL, "cladding", 3.0);
        for (a, b) in [(x0, x0 + WALL)]
            .into_iter()
            .chain(bays.windows(2).map(|w| (w[0].1, w[1].0)))
            .chain([(x1 - WALL, x1)])
        {
            self.bx(a, 0.0, z0 + WALL, b, h, z1, "cladding", 3.0);
        }
        // (the fascia a centimetre proud of the walls' fronts and sides, so their faces never
        // share a place)
        self.bx(
            x0 - 0.01,
            OPEN_HIGH,
            z1 - WALL,
            x1 + 0.01,
            h,
            z1 + 0.01,
            "cladding",
            3.0,
        );
        self.bx(
            x0 - 0.2,
            h,
            z0 - 0.2,
            x1 + 0.2,
            h + 0.3,
            z1 + 0.4,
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
                z1 + 0.6,
                FLOOD,
                1.6,
                16.0,
                STEADY,
                Lo {
                    dir: Some((Vec3::new(0.0, -0.8, 0.6)).normalize().into()),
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
            z1 + 0.03,
            0.0,
            1.0,
            6.0,
            0.55,
            "PITS",
            "#ffd23a",
        );
    }

    /// The garage's terminal at (x, z) facing +z, the pit lane, drawn as the dealership's (a post, a
    /// sloped head, a lit screen): its screen's middle.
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
        let tilt = Quat::from_rotation_y(std::f32::consts::PI) * Quat::from_rotation_x(0.35);
        let head = Vec3::new(kx, 1.07, kz);
        self.rbox(head, [0.34, 0.24, 0.06], tilt, "metal");
        let up = tilt * Vec3::Y;
        let out = tilt * Vec3::NEG_Z;
        let c = head + out * 0.07;
        self.e_quad(
            STEADY,
            c.into(),
            [-0.29, 0.0, 0.0],
            (up * 0.2).into(),
            "#4fc8ff",
        );
        self.light(
            kx,
            1.15,
            kz + 0.6,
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

    /// The stand's bay (D-136's, back since D-140's third addition): the closing wall opens behind
    /// the north straight over `track::BAY` and the world goes `BAY_DEEP` m further out there, its
    /// floor paved from the track's edge, walled round as the closing wall is, the unseen fence over
    /// its walls (`track::bay_cut` takes the wall and its fence, the gravel and the masts out of its
    /// span; the barrier along the track's gravel stays, between the track and the bay). Its
    /// (x0, z0, x1, z1).
    fn stand_bay(&mut self, h0: f32) -> [f32; 4] {
        let e = h0 + EDGE_IN;
        let to = h0 + TRACK_OUT;
        let back = e + BAY_DEEP;
        // (along the ring's way, -x on the north straight)
        let (x0, x1) = (-BAY[1], -BAY[0]);
        self.flat(x0, to, x1, back, 0.012, "lot", 3.0);
        let t = EDGE_THICK;
        // (the side walls start a centimetre behind the closing wall's back face and their caps
        // a centimetre past its cap, and stop short of the back wall's, so no two faces share a
        // place where they meet; the back wall runs across their ends)
        let walls = [
            ([x0 - t, e + t + 0.01], [x0, back], [-0.1, 0.1, 0.11, -0.11]),
            ([x1, e + t + 0.01], [x1 + t, back], [-0.1, 0.1, 0.11, -0.11]),
            ([x0 - t, back], [x1 + t, back + t], [-0.1, 0.1, -0.1, 0.1]),
        ];
        for ([a0, b0], [a1, b1], [cx0, cx1, cz0, cz1]) in walls {
            self.bx(a0, -0.15, b0, a1, HW_WALL_HEIGHT, b1, "concrete", 3.0);
            self.bx(
                a0 + cx0,
                HW_WALL_HEIGHT,
                b0 + cz0,
                a1 + cx1,
                HW_WALL_HEIGHT + 0.15,
                b1 + cz1,
                "concrete",
                3.0,
            );
            let mid = Vec3::new(
                (a0 + a1) / 2.0,
                (HW_WALL_HEIGHT + track::EDGE_FENCE) / 2.0,
                (b0 + b1) / 2.0,
            );
            self.c.fences.push((
                mid.into(),
                [
                    (a1 - a0) / 2.0 + 0.06,
                    (track::EDGE_FENCE - HW_WALL_HEIGHT) / 2.0,
                    (b1 - b0) / 2.0 + 0.06,
                ],
                [0.0, 0.0, 0.0, 1.0],
            ));
        }
        [x0, to, x1, back]
    }

    /// A floodlight out over the track from `at`, to -z (drawn as its lamp's glow).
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

    /// Race control in the bay by the start's straight, its front at `zf` facing the track (as
    /// D-136's): a concrete base, a glass cab on it, a roof; its sign to the track, a flood from
    /// its roof.
    fn race_control(&mut self, zf: f32) {
        let [x0, x1] = CONTROL;
        let (z0, z1) = (zf + 0.3, zf + 10.3);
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

    /// The stand's part from `x0` to `x1` in the bay, its front at `zf`, rising away from the track
    /// (as D-136's): its tiers, its walls, its roof, its lights, and its crowd.
    fn stand(&mut self, zf: f32, [x0, x1]: [f32; 2]) {
        let z0 = zf + 0.3;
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
        // (a lamp under its roof every 20 m or so)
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
            let zr = z0 + deep * i as f32 + 0.45;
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
                        [x - 0.22 + lean, y + 0.1, zr],
                        [0.44, 0.0, 0.0],
                        [0.0, 0.7, 0.0],
                        n,
                        shirt,
                        3.0,
                    );
                    self.facing(
                        [x - 0.11 + lean, y + 0.86, zr],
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

    /// The footbridge over the track (D-136's, back since D-140's third addition): a landing on the
    /// grass inside the north straight toward the pits' ground's west end, its stair down to the west; a
    /// deck over the track, its gravel and barrier; a landing in the bay with its stair down into
    /// it; railings along the deck; a lamp under it over the track. Its deck (x0, z0, x1, z1).
    fn footbridge(&mut self, h0: f32, e: f32) -> [f32; 4] {
        let [x0, x1] = BRIDGE;
        let (za, zb) = (h0 + WALL_OUT + 3.2, h0 + WALL_OUT + 6.2);
        let (zc, zd) = (e + BAY_FRONT - 1.0, e + BAY_FRONT + 2.0);
        // the landings, solid to the ground
        self.bx(x0, 0.0, za, x1, DECK, zb, "concrete", 3.0);
        self.bx(x0, 0.0, zc, x1, DECK, zd, "concrete", 3.0);
        // the stairs: each step solid to the ground, so nothing is under them
        let steps = (DECK / RISE).floor() as usize;
        for k in 0..steps {
            let y = DECK - RISE * (k + 1) as f32;
            let xa = x0 - TREAD * (k + 1) as f32;
            self.bx(xa, 0.0, za + 0.2, xa + TREAD, y, zb - 0.2, "concrete", 3.0);
            let zs = zd + TREAD * k as f32;
            self.bx(x0 + 0.2, 0.0, zs, x1 - 0.2, y, zs + TREAD, "concrete", 3.0);
        }
        // the deck between the landings, and the railings: the east side all along, the west side
        // but where the inner stair leaves
        self.bx(x0, DECK - 0.3, zb, x1, DECK, zc, "concrete", 3.0);
        let rail = DECK + 1.1;
        self.bx(x1 - 0.1, DECK, za, x1, rail, zd, "steel", 3.0);
        self.bx(x0, DECK, zb - 0.1, x0 + 0.1, rail, zd, "steel", 3.0);
        // a lamp under the deck over the track
        let m = h0 + TRACK_IN + track::TRACK_WIDTH / 2.0;
        self.light(
            (x0 + x1) / 2.0,
            DECK - 0.5,
            m,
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
        [x0, zb, x1, zc]
    }

    /// The car park in the north district by the dealership (D-136's addition): paving,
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

    /// In the three towns the track's test builds: the pits inside the north straight before its
    /// middle (D-140), their boxes along the lane; the garage by the factory, its terminal in its
    /// middle bay and its pad before it, in line with the pit garage's gate under the deck; what
    /// stands under the highway's bridge lower than its deck's underside; race control and the
    /// stand in the bay outside the track and the footbridge over the track to it (D-140's third
    /// addition); nothing of the pits on the track's side of its inner edge; a gate at the middle of the
    /// east, west and south sides with a gate lamp either side of it, the same distance off, and
    /// no lamp in its mouth.
    #[test]
    fn the_pits_stand_inside_the_track_under_the_bridge() {
        for seed in [1987, 7, 42] {
            let c = generate(seed);
            let h0 = c.half + HW_VERGE;
            let p = c.pits.as_ref().expect("the pits");
            let (w, ed) = (h0 + WALL_OUT, h0 + TRACK_IN);
            assert_eq!(p.ground, [-PITS_HALF, w - PITS_DEEP, PITS_HALF, ed]);
            let inside = |r: [f32; 4], x: f32, z: f32| x > r[0] && x < r[2] && z > r[1] && z < r[3];
            let lane = ed - PIT_WALL[0] - PIT_WALL[1];
            assert_eq!(p.boxes.len(), 3);
            for b in &p.boxes {
                assert!(inside(p.ground, b[0], b[1]) && inside(p.ground, b[2], b[3]));
                assert!(b[3] < lane, "a box on the pit wall's track side");
            }
            // the garage by the factory south of the bridge: the terminal in its middle bay, the
            // pad before it facing north, a clear drive from it to the pit garage's gate under the
            // deck's inner edge and on to the lane
            let [gx0, gx1] = GARAGE;
            let (gz0, gz1) = (GARAGE_FRONT - GARAGE_DEEP, GARAGE_FRONT);
            assert!(
                p.kiosk[0] > gx0 && p.kiosk[0] < gx1 && p.kiosk[2] > gz0 && p.kiosk[2] < gz1,
                "seed {seed}: the terminal {:?}",
                p.kiosk
            );
            assert!(gz0 > grow::FACTORY[3] && p.garage.iter().all(|b| b[1] > gz0 && b[3] <= gz1));
            assert!(
                p.pad[0] > gx0
                    && p.pad[0] < gx1
                    && p.pad[2] > gz1
                    && p.pad[2] < h0
                    && p.heading == 0.0,
                "seed {seed}: the pad {:?}",
                p.pad
            );
            let gate = NORTH_GATES.iter().find(|g| g.1 == "pit garage").unwrap().0;
            assert!((p.pad[0] - gate).abs() < NORTH_GATE_WIDE / 2.0 - 3.0);
            // under the deck, everything of the pits' buildings lower than its underside there
            let pits = c.track_parts;
            let under = |x: f32| bridge_lift(Vec3::new(x, 0.0, h0 + 1.0)) - BRIDGE_DECK;
            let mut tops = 0;
            for part in &c.parts[c.parts.len() - pits..] {
                let Part::Box { b, .. } = part else {
                    continue;
                };
                if b[2] >= h0 && b[5] <= w && b[0] > -PITS_HALF && b[3] < PITS_HALF {
                    assert!(
                        b[4] < under(b[0]) - 0.2 && b[4] < under(b[3]) - 0.2,
                        "seed {seed}: a box of the pits {b:?} up into the deck"
                    );
                    tops += 1;
                }
            }
            // (none since the garage left the deck for the factory, D-140's addition, and the stand
            // and race control for the bay outside the track, D-140's third addition: what stands
            // under it is the fence along its edge and the streets' gates)
            let _ = tops;
            // the stand's bay outside the track behind the closing wall's line, race control and
            // the stand in it, their fronts past the wall's line; the footbridge's deck from the
            // grass inside the track over the track and its run-off into the bay, over anything
            // on the track
            let e = h0 + EDGE_IN;
            assert_eq!(p.bay, [-BAY[1], h0 + TRACK_OUT, -BAY[0], e + BAY_DEEP]);
            let in_bay = |x: f32, z: f32| x > p.bay[0] && x < p.bay[2] && z > e && z < p.bay[3];
            assert!(in_bay(p.control[0], p.control[1]) && in_bay(p.control[2], p.control[3]));
            for [x0, x1] in STANDS {
                assert!(in_bay(x0, e + BAY_FRONT + 0.3) && in_bay(x1, e + BAY_FRONT + 12.0));
            }
            let [fx0, fz0, fx1, fz1] = p.bridge;
            assert!(
                fz0 < h0 + TRACK_IN && fz1 > e && fx0 > p.bay[0] && fx1 < p.bay[2] && p.deck > 7.0,
                "seed {seed}: the footbridge {:?} at {}",
                p.bridge,
                p.deck
            );
            // a gate at every side's middle but the north's, a gate lamp either side of it, no lamp
            // in its mouth; on the north side the fence's three under the deck (`track`'s test)
            let tr = c.track.as_ref().unwrap();
            assert_eq!(tr.gates.len(), 6);
            for g in tr.gates.iter().filter(|g| g.side != 1) {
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
                "PITS seed {seed}: their ground {:?}; boxes {:?}; the pad ({:.1}, {:.1}) facing {}; the terminal ({:.1}, {:.1}); race control {:?}; {} gate lamps",
                p.ground,
                p.boxes,
                p.pad[0],
                p.pad[2],
                p.heading,
                p.kiosk[0],
                p.kiosk[2],
                p.control,
                c.posts.iter().filter(|q| q.file == "gate-lamp").count()
            );
        }
    }
}
