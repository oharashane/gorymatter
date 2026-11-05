//! The car lot (the owner, 2026-11-02: "let's have a jeep car lot that has all of the models
//! clearly marked for inspecting and trying"): the south half of the middle block, across the
//! street from the auto shop. One of each model stands in its own bay (the v3 and v4 jeeps
//! side by side, to crash one into the other; the cyber truck beside the motorbike, D-52), a
//! placard lit from inside beside each saying what it is; F at a placard brings a fresh one
//! into its bay. At the back, a crash yard: a concrete wall to drive into square or half on,
//! and a row of poles of four thicknesses.
//!
//! Nothing here draws from the town's random numbers.

use super::*;

/// A bay: what stands in it, what its placard says, where.
#[derive(Serialize, Clone, Debug)]
pub struct Bay {
    pub model: &'static str,
    /// What the hint calls it ("F · a fresh jeep v3").
    pub name: &'static str,
    /// Where its car stands (its middle on the ground) and which way it faces (degrees, 0
    /// along +Z, 90 along +X).
    pub at: [f32; 3],
    pub heading: f32,
    /// The foot of the placard's post: F within `PLACARD_REACH` of it brings a fresh one.
    pub placard: [f32; 3],
}

#[derive(Serialize, Clone, Debug)]
pub struct CarLot {
    pub bays: Vec<Bay>,
    /// The ground it covers: the lots of the block thrown away for it (x0, z0, x1, z1 each).
    pub ground: Vec<[f32; 4]>,
    /// The crash yard's wall (x0, z0, x1, z1) and poles (x, z, radius).
    pub wall: [f32; 4],
    pub poles: Vec<[f32; 3]>,
}

/// Each bay: the model, the hint's name, the placard's two lines, its colour.
const BAYS: [(&str, &str, &str, &str, &str); 8] = [
    (
        "jeep",
        "jeep v1",
        "JEEP v1",
        "one rigid body: its nose crushes, panels tear off",
        "#9bc45a",
    ),
    (
        "jeep2",
        "jeep v2",
        "JEEP v2",
        "a frame that bends, a sheet bonnet that folds",
        "#ffa24a",
    ),
    (
        "jeep3",
        "jeep v3",
        "JEEP v3",
        "points and beams: it bends and stays bent",
        "#4fd8ff",
    ),
    (
        "jeep4",
        "jeep v4",
        "JEEP v4",
        "a ladder frame: its nose crumples, it drives off",
        "#c99bff",
    ),
    (
        "sedan",
        "sedan",
        "SEDAN",
        "crumple zones front and back, doors that swing",
        "#e8e8f0",
    ),
    (
        "police",
        "police car",
        "POLICE CAR",
        "the sedan, faster and tougher; L: its siren",
        "#6aa8ff",
    ),
    (
        "motorbike",
        "motorbike",
        "MOTORBIKE",
        "you lean it into turns; a crash throws you off",
        "#ff6a5a",
    ),
    // (D-52: the north row's fourth, beside the motorbike)
    (
        "cyber",
        "cyber truck",
        "CYBER TRUCK",
        "one steel body; electric, all four wheels",
        "#5affc8",
    ),
];

/// How far apart the bays are, how deep, and how far in from the street the first begins.
const PITCH: f32 = 6.0;
const DEPTH: f32 = 7.0;
const FRONT: f32 = 3.0;

impl Gen {
    /// The car lot in `lot` (x0, z0, x1, z1), the street on its -x side, on `ground`: the
    /// lots thrown away for it, each paved (they take in `lot`, and maybe more of the block).
    pub(super) fn car_lot(&mut self, lot: [f32; 4], ground: Vec<[f32; 4]>) {
        let [x0, z0, x1, z1] = lot;
        let y = 0.171;
        for r in &ground {
            self.flat(
                r[0] + 0.5,
                r[1] + 0.5,
                r[2] - 0.5,
                r[3] - 0.5,
                y,
                "lot",
                3.0,
            );
        }
        // the two rows of bays: the jeeps along the south edge facing north across the aisle,
        // the others along the north edge facing south
        let south = (z0 + 0.5, 0.0f32);
        let north = (z1 - 0.5, 180.0f32);
        let mut bays = Vec::new();
        for (k, (model, name, title, sub, colour)) in BAYS.iter().enumerate() {
            let (row, i) = if k < 4 { (south, k) } else { (north, k - 4) };
            let (back, heading) = row;
            let into = if heading == 0.0 { 1.0 } else { -1.0 };
            let cx = x0 + FRONT + PITCH * (i as f32 + 0.5);
            let cz = back + into * DEPTH / 2.0;
            let front = back + into * DEPTH;
            // its lines: either side (the bay before drew the one it shares with it: two lines
            // in one place fought, D-94)
            let line = y + 0.01;
            let sides = [cx - PITCH / 2.0, cx + PITCH / 2.0];
            for &sx in &sides[if i == 0 { 0 } else { 1 }..] {
                self.flat(
                    sx - 0.07,
                    back.min(front),
                    sx + 0.07,
                    back.max(front),
                    line,
                    "stripe",
                    9.0,
                );
            }
            // a stop for its wheels at the back
            let stop = back + into * 0.9;
            self.bx(
                cx - 0.9,
                0.15,
                stop - 0.1,
                cx + 0.9,
                0.27,
                stop + 0.1,
                "concrete",
                3.0,
            );
            // the placard: a post at the bay's front corner on the street's side, its board
            // facing the aisle
            let (px, pz) = (cx - PITCH / 2.0 + 0.9, front - into * 0.35);
            self.bx(
                px - 0.05,
                0.15,
                pz - 0.05,
                px + 0.05,
                1.1,
                pz + 0.05,
                "steel",
                3.0,
            );
            self.bx(
                px - 0.85,
                1.05,
                pz - 0.04 * into - 0.02,
                px + 0.85,
                1.95,
                pz - 0.04 * into + 0.02,
                "signboard",
                3.0,
            );
            self.c.signs.push(Sign {
                x: px,
                y: 1.5,
                z: pz + into * 0.01,
                nx: 0.0,
                nz: into,
                w: 1.6,
                h: 0.8,
                text: (*title).into(),
                color: (*colour).into(),
                state: "board".into(),
                ch: STEADY,
                sub: (*sub).into(),
            });
            bays.push(Bay {
                model,
                name,
                at: [cx, 0.15, cz],
                heading,
                placard: [px, 0.15, pz],
            });
        }
        // (and the dually's, D-53, a bay of its own past the others)
        bays.push(self.truck_bay(lot, y));
        // the cyber truck's charging post (D-74): at the back of its bay, on the side away
        // from its placard, facing the aisle
        if let Some(b) = bays.iter().find(|b| b.model == "cyber") {
            let into = if b.heading == 0.0 { 1.0 } else { -1.0 };
            let back = b.at[2] - into * DEPTH / 2.0;
            let (px, pz) = (b.at[0] + PITCH / 2.0 - 0.6, back + into * 0.6);
            self.charger(px, pz, 0.15, 0.0, into);
        }
        // the aisle's mouth on the street: two posts with the sign over the lot's front corner
        let (sx, sz) = (x0 + 1.2, z0 + 5.0);
        self.bx(
            sx - 0.18,
            0.15,
            sz - 0.18,
            sx + 0.18,
            5.3,
            sz + 0.18,
            "steel",
            3.0,
        );
        self.bx(
            sx - 0.25,
            5.2,
            sz - 3.2,
            sx + 0.25,
            7.6,
            sz + 3.2,
            "signboard",
            3.0,
        );
        for nx in [-1.0f32, 1.0] {
            self.named(
                sx + nx * 0.27,
                6.4,
                sz,
                nx,
                0.0,
                6.0,
                2.0,
                "CAR LOT",
                "#4fd8ff",
            );
        }
        // the lights: tall poles along both edges, between the bays and over the yard; posts a
        // car knocks down, as the town's (D-29; the owner, 2026-11-03: "some of the lamps by
        // the car lot weren't breakable either")
        for (lx, lz, dz) in [
            (x0 + FRONT + PITCH * 2.0, z0 + 0.4, 1.0f32),
            (x0 + FRONT + PITCH * 4.5, z0 + 0.4, 1.0),
            (x1 - 12.0, z0 + 0.4, 1.0),
            (x0 + FRONT + PITCH, z1 - 0.9, -1.0),
            (x1 - 26.0, z1 - 0.9, -1.0),
            (x1 - 14.0, z1 - 0.9, -1.0),
        ] {
            let start = self.mark();
            self.bx(
                lx - 0.1,
                0.15,
                lz - 0.1,
                lx + 0.1,
                7.2,
                lz + 0.1,
                "steel",
                3.0,
            );
            let hz = lz + dz * 1.2;
            self.bx(
                lx - 0.06,
                7.0,
                lz.min(hz),
                lx + 0.06,
                7.12,
                lz.max(hz),
                "steel",
                3.0,
            );
            self.e_box(
                STEADY,
                lx - 0.35,
                6.86,
                hz - 0.2,
                lx + 0.35,
                7.0,
                hz + 0.2,
                "#f2f6ff",
            );
            self.light(
                lx,
                6.7,
                hz,
                "#e6eeff",
                2.2,
                24.0,
                STEADY,
                Lo {
                    dir: Some([0.0, -1.0, 0.0]),
                    co: 0.2,
                    ci: 0.7,
                    halo: Some(2.0),
                    ..Lo::default()
                },
            );
            let made = self.marked(start);
            self.c.posts.push(PostMark {
                base: Vec3::new(lx, 0.15, lz),
                head: Vec3::new(lx, 6.86, hz),
                lit: Some(STEADY),
                made,
            });
        }
        // the crash yard at the back: a start line across the aisle, the wall (12 m across
        // the aisle's south half), the poles beside it, a board over each
        let yard = x1 - 30.0;
        let (a0, a1) = (z0 + 0.5 + DEPTH, z1 - 0.5 - DEPTH);
        self.flat(yard, a0, yard + 0.3, a1, y + 0.01, "hazard", 9.0);
        let wall = [x1 - 3.2, z0 + 3.0, x1 - 2.0, z0 + 15.0];
        self.bx(
            wall[0], 0.15, wall[1], wall[2], 1.6, wall[3], "concrete", 3.0,
        );
        self.bx(
            wall[0] - 0.01,
            1.6,
            wall[1],
            wall[2] + 0.01,
            1.75,
            wall[3],
            "hazard",
            3.0,
        );
        let poles: Vec<[f32; 3]> = [0.05f32, 0.1, 0.15, 0.25]
            .iter()
            .enumerate()
            .map(|(k, r)| [x1 - 4.0, z0 + 17.5 + k as f32 * 3.5, *r])
            .collect();
        for p in &poles {
            self.cyl(p[0], 0.15, p[1], p[2], 2.4, 14, "hazard", true);
        }
        for (z, title, sub) in [
            (
                (wall[1] + wall[3]) / 2.0,
                "WALL",
                "drive in square, or half on at its end",
            ),
            (
                (poles[0][1] + poles[3][1]) / 2.0,
                "POLES",
                "10, 20, 30 and 50 cm across",
            ),
        ] {
            let bx = x1 - 1.2;
            self.bx(
                bx - 0.05,
                0.15,
                z - 0.05,
                bx + 0.05,
                2.05,
                z + 0.05,
                "steel",
                3.0,
            );
            self.bx(
                bx + 0.02,
                2.05,
                z - 1.25,
                bx + 0.06,
                3.15,
                z + 1.25,
                "signboard",
                3.0,
            );
            self.c.signs.push(Sign {
                x: bx,
                y: 2.6,
                z,
                nx: -1.0,
                nz: 0.0,
                w: 2.4,
                h: 1.0,
                text: title.into(),
                color: "#ffb020".into(),
                state: "board".into(),
                ch: STEADY,
                sub: sub.into(),
            });
        }
        self.c.lot = Some(CarLot {
            bays,
            ground,
            wall,
            poles,
        });
    }
}
