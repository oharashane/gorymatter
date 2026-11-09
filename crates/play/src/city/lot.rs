//! The car lot (the owner, 2026-11-02: "let's have a jeep car lot that has all of the models
//! clearly marked for inspecting and trying"), at the dealership on the outskirts since D-128
//! (the owner, 2026-11-07: "let's move the car lot selection to a car dealership on outskirts"):
//! north of the town, west of the street you start in (`DEALER_LOT`). One of each model stands
//! in its own bay (the v3 and v4 jeeps side by side, to crash one into the other; the cyber truck
//! beside the motorbike, D-52), a square painted at each bay's front corner where E brings a
//! fresh one into the bay. At the back, a crash yard: a concrete wall to drive into square or half
//! on, and a row of poles of four thicknesses. No signs in the lot (the owner, 2026-11-04: "we
//! need to remove the signs in the car lot, they arent destructible and get in the way", D-93).
//!
//! Until D-128 it stood on the south half of the middle block, across the street from the auto
//! shop; the lots of the block it covered are still thrown away and paved (`CarLot::ground`), open
//! ground now with no bays, squares or lines. Its parts are made where they were in the town's
//! list, in the same order, only placed at the dealership: the solids among them (the wheel
//! stops, the wall and its cap, the poles) are made as bodies in the order they were, so every
//! body made after them is made as it was.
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
    /// Its painted lines: between its side lines' middles, from its back to its front (x0, z0,
    /// x1, z1); none where it has none (the rally car's place at the trailhead, a home).
    pub lines: Option<[f32; 4]>,
}

#[derive(Serialize, Clone, Debug)]
pub struct CarLot {
    pub bays: Vec<Bay>,
    /// The ground it covered until D-128: the lots of the middle block thrown away for it (x0,
    /// z0, x1, z1 each), open paving now, kept out of what the generators and the spiders choose
    /// as it was.
    pub ground: Vec<[f32; 4]>,
    /// The crash yard's wall (x0, z0, x1, z1) and poles (x, z, radius).
    pub wall: [f32; 4],
    pub poles: Vec<[f32; 3]>,
}

/// Each bay: the model, the hint's name, and how far the car's box's middle stands from its
/// frame's (to its left, ahead) so it stands in the middle of its bay: the cargo van's side step
/// and sliding door's rail on its right, the pickup's bull bar ahead (D-118). The jeeps along the
/// south row, the rest along the north row (D-131: only cars a dealership would have; the police
/// car, the dually, the bus, the muscle car and the sports saloon left the lot for the town and the
/// showroom, `homes.rs`, and the north row closed up, every bay 6 m across).
const BAYS: [(&str, &str, f32, f32); 9] = [
    ("jeep", "jeep v1", 0.0, 0.0),
    ("jeep2", "jeep v2", 0.0, 0.0),
    ("jeep3", "jeep v3", 0.0, 0.0),
    ("jeep4", "jeep v4", 0.0, 0.0),
    ("sedan", "sedan", 0.0, 0.0),
    ("motorbike", "motorbike", 0.0, 0.0),
    // (D-52)
    ("cyber", "cyber truck", 0.0, 0.0),
    // (D-118)
    ("van", "cargo van", -0.105, -0.025),
    ("pickup", "pickup", 0.0, 0.065),
];

/// How far apart the bays are, how deep, and how far in from the street the first begins.
const PITCH: f32 = 6.0;
const DEPTH: f32 = 7.0;
const FRONT: f32 = 3.0;

/// The lot at the dealership (D-128): x0, z0, x1, z1, the street on its -x side as it had in the
/// middle of town (the town's westmost street, running north out of it), its east end by the
/// street you start in. 60 m along x and 30 m across, as it was.
pub const DEALER_LOT: [f32; 4] = [-112.0, 176.0, -52.0, 206.0];
/// The ground under the lot's bays at the dealership: the band's own (the town's blocks stand a
/// kerb's height up; the band does not), and the dealership's paving drawn over it, its lines a
/// centimetre over that.
pub(super) const BASE: f32 = 0.0;
pub(super) const PAVE: f32 = 0.03;
/// The paving of the ground the lot stood on in the middle of town (D-41's addition).
const TOWN_PAVE: f32 = 0.171;

/// How far in from each side (x0, z0, x1, z1) paving `r` stops: half a metre, as on any of the
/// town's lots, but none on a side the lot's other ground meets along its whole length. The
/// block's lots thrown away for the lot are paved as one: each stopping short of the others left
/// pale stripes a metre wide across the bays, one under the north row's cars.
fn insets(r: [f32; 4], ground: &[[f32; 4]]) -> [f32; 4] {
    // whether the others' sides along the line `at` (x when `along_z`, else z), on the far side
    // (`far` is the index of their side that meets it), cover `lo` to `hi`
    let met = |along_z: bool, at: f32, far: usize, lo: f32, hi: f32| {
        let mut spans: Vec<(f32, f32)> = ground
            .iter()
            .filter(|o| (o[far] - at).abs() < 0.01)
            .map(|o| if along_z { (o[1], o[3]) } else { (o[0], o[2]) })
            .collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut reach = lo;
        for (s0, s1) in spans {
            if s0 > reach + 0.01 {
                break;
            }
            reach = reach.max(s1);
        }
        reach >= hi - 0.01
    };
    let pad = |m: bool| if m { 0.0 } else { 0.5 };
    [
        pad(met(true, r[0], 2, r[1], r[3])),
        pad(met(false, r[1], 3, r[0], r[2])),
        pad(met(true, r[2], 0, r[1], r[3])),
        pad(met(false, r[3], 1, r[0], r[2])),
    ]
}

impl Gen {
    /// The car lot in `lot` (x0, z0, x1, z1, `DEALER_LOT`), the street on its -x side, on the
    /// band's ground at the dealership (D-128); and `ground`, the lots of the middle block thrown
    /// away for it where it stood until then (they took in `CAR_LOT`, and maybe more of the
    /// block), each paved as it was, and nothing more on them.
    pub(super) fn car_lot(&mut self, lot: [f32; 4], ground: Vec<[f32; 4]>) {
        let [x0, z0, x1, z1] = lot;
        // (but under the corner building that stands on it since D-131, whose floors are its own)
        for r in &ground {
            let i = insets(*r, &ground);
            let paved = [r[0] + i[0], r[1] + i[1], r[2] - i[2], r[3] - i[3]];
            if self.insides {
                self.flat_but(paved, &[corner::CORNER], TOWN_PAVE, "lot");
            } else {
                self.flat(
                    paved[0], paved[1], paved[2], paved[3], TOWN_PAVE, "lot", 3.0,
                );
            }
        }
        // (the bays' lines and squares over the dealership's paving, `PAVE`; what stands in them
        // on the band's ground, `BASE`)
        let y = PAVE;
        // the two rows of bays: the jeeps along the south edge facing north across the aisle,
        // the others along the north edge facing south
        let south = (z0 + 0.5, 0.0f32);
        let north = (z1 - 0.5, 180.0f32);
        let mut bays = Vec::new();
        for (k, &(model, name, left, ahead)) in BAYS.iter().enumerate() {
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
            // a stop for its wheels at the back, the first eight bays' (a solid more or fewer here
            // moves every body made after it along: eight, as before D-131, the police car's going
            // to the van)
            let stop = back + into * 0.9;
            if k < 8 {
                self.bx(
                    cx - 0.9,
                    BASE,
                    stop - 0.1,
                    cx + 0.9,
                    BASE + 0.12,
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
            // (its box's middle on the bay's: `left` to its left and `ahead` along its heading;
            // facing south, as the north row does, its left is -x and its front -z, D-118)
            bays.push(Bay {
                model,
                name,
                at: [cx + left, BASE, cz + ahead],
                heading,
                spot: [px, BASE, pz],
                lines: Some([sides[0], back.min(front), sides[1], back.max(front)]),
            });
        }
        // (and the small cars', D-109, along the south row past the jeeps)
        bays.extend(self.small_bays(lot, y));
        // the cyber truck's charging post (D-74): at the back of its bay, on the side away
        // from its painted spot, facing the aisle
        if let Some(b) = bays.iter().find(|b| b.model == "cyber") {
            let into = if b.heading == 0.0 { 1.0 } else { -1.0 };
            let back = b.at[2] - into * DEPTH / 2.0;
            let (px, pz) = (b.at[0] + PITCH / 2.0 - 0.6, back + into * 0.6);
            self.charger(px, pz, BASE, 0.0, into);
        }
        // the lights: tall poles along both edges, between the bays and over the yard; posts a
        // car knocks down, as the town's (D-29; the owner, 2026-11-03: "some of the lamps by
        // the car lot weren't breakable either"). The north row's three stand on its lines: the
        // sedan's east line, the cyber truck's and the pickup's (six posts, made in their turn
        // as before D-131).
        for (lx, lz, dz) in [
            (x0 + FRONT + PITCH * 2.0, z0 + 0.4, 1.0f32),
            (x0 + FRONT + PITCH * 4.5, z0 + 0.4, 1.0),
            (x1 - 12.0, z0 + 0.4, 1.0),
            (x0 + FRONT + PITCH, z1 - 0.9, -1.0),
            (x0 + FRONT + PITCH * 3.0, z1 - 0.9, -1.0),
            (x0 + FRONT + PITCH * 5.0, z1 - 0.9, -1.0),
        ] {
            let start = self.mark();
            let hz = lz + dz * 1.2;
            // (its arm out over the aisle along dz: the file's +z, D-127)
            let turn = if dz > 0.0 {
                Quat::IDENTITY
            } else {
                Quat::from_rotation_y(std::f32::consts::PI)
            };
            self.place(
                "lot-lamp",
                Vec3::new(lx, BASE, lz),
                turn,
                &[("reach", 1.2)],
                None,
                Some((STEADY, "#f2f6ff")),
            );
            self.light(
                lx,
                BASE + 6.55,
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
                file: "lot-lamp",
                base: Vec3::new(lx, BASE, lz),
                head: Vec3::new(lx, BASE + 6.71, hz),
                lit: Some(STEADY),
                head2: None,
                made,
            });
        }
        // the crash yard at the back: a start line across the aisle, the wall (12 m across
        // the aisle's south half), the poles beside it
        let yard = x1 - 30.0;
        let (a0, a1) = (z0 + 0.5 + DEPTH, z1 - 0.5 - DEPTH);
        self.flat(yard, a0, yard + 0.3, a1, y + 0.01, "hazard", 9.0);
        // (1.6 m over the ground it stands on, its cap over that, as in the middle of town)
        let wall = [x1 - 3.2, z0 + 3.0, x1 - 2.0, z0 + 15.0];
        self.bx(
            wall[0],
            BASE,
            wall[1],
            wall[2],
            BASE + 1.45,
            wall[3],
            "concrete",
            3.0,
        );
        self.bx(
            wall[0] - 0.01,
            BASE + 1.45,
            wall[1],
            wall[2] + 0.01,
            BASE + 1.6,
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
            self.cyl(p[0], BASE, p[1], p[2], 2.4, 14, "hazard", true);
        }
        self.c.lot = Some(CarLot {
            bays,
            ground,
            wall,
            poles,
        });
    }
}
