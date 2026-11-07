//! The car lot (the owner, 2026-11-02: "let's have a jeep car lot that has all of the models
//! clearly marked for inspecting and trying"): the south half of the middle block, across the
//! street from the auto shop. One of each model stands in its own bay (the v3 and v4 jeeps
//! side by side, to crash one into the other; the cyber truck beside the motorbike, D-52), a
//! square painted at each bay's front corner where E brings a fresh one into the bay. At the
//! back, a crash yard: a concrete wall to drive into square or half on, and a row of poles of
//! four thicknesses. No signs (the owner, 2026-11-04: "we need to remove the signs in the car
//! lot, they arent destructible and get in the way", D-93).
//!
//! Nothing here draws from the town's random numbers.

use super::*;

/// A bay: what stands in it and where.
#[derive(Serialize, Clone, Debug)]
pub struct Bay {
    pub model: &'static str,
    /// What the hint calls it ("E · a fresh jeep v3 in this bay").
    pub name: &'static str,
    /// Where its car stands (its middle on the ground) and which way it faces (degrees, 0
    /// along +Z, 90 along +X).
    pub at: [f32; 3],
    pub heading: f32,
    /// The middle of the square painted at its front corner: E looking at it brings a fresh
    /// one (D-115).
    pub spot: [f32; 3],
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

/// Each bay: the model and the hint's name.
const BAYS: [(&str, &str); 9] = [
    ("jeep", "jeep v1"),
    ("jeep2", "jeep v2"),
    ("jeep3", "jeep v3"),
    ("jeep4", "jeep v4"),
    ("sedan", "sedan"),
    ("police", "police car"),
    ("motorbike", "motorbike"),
    // (D-52: the north row's fourth, beside the motorbike)
    ("cyber", "cyber truck"),
    // (D-110: the north row's fifth, beside the cyber truck)
    ("muscle", "muscle car"),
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
        for (k, (model, name)) in BAYS.iter().enumerate() {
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
            // a stop for its wheels at the back (not the muscle car's, D-110: a solid made in the
            // middle of the town moves every body made after it along)
            let stop = back + into * 0.9;
            if k < 8 {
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
            }
            // where E brings a fresh one: a square painted at the bay's front corner on the
            // street's side
            let (px, pz) = (cx - PITCH / 2.0 + 0.9, front - into * 0.35);
            self.flat(
                px - 0.45,
                pz - 0.45,
                px + 0.45,
                pz + 0.45,
                line,
                "hazard",
                9.0,
            );
            bays.push(Bay {
                model,
                name,
                at: [cx, 0.15, cz],
                heading,
                spot: [px, 0.15, pz],
            });
        }
        // (and the dually's, D-53, a bay of its own past the others)
        bays.push(self.truck_bay(lot, y));
        // (and the small cars', D-109, along the south row past the jeeps)
        bays.extend(self.small_bays(lot, y));
        // (and the school bus's, D-111, in the lot's north half, where it has one)
        bays.extend(self.bus_bay(&ground, y));
        // (and the sports saloon's, D-117, in the north row past the truck bay)
        bays.push(self.saloon_bay(lot, y));
        // (and the work trucks', D-118, in the north row's gaps either side of the truck bay)
        bays.extend(self.work_bays(lot, y));
        // the cyber truck's charging post (D-74): at the back of its bay, on the side away
        // from its painted spot, facing the aisle
        if let Some(b) = bays.iter().find(|b| b.model == "cyber") {
            let into = if b.heading == 0.0 { 1.0 } else { -1.0 };
            let back = b.at[2] - into * DEPTH / 2.0;
            let (px, pz) = (b.at[0] + PITCH / 2.0 - 0.6, back + into * 0.6);
            self.charger(px, pz, 0.15, 0.0, into);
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
        // the aisle's south half), the poles beside it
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
        self.c.lot = Some(CarLot {
            bays,
            ground,
            wall,
            poles,
        });
    }
}
