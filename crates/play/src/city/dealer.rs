//! The car dealership on the outskirts (D-128; the owner, 2026-11-07: "let's move the car lot
//! selection to a car dealership on outskirts, autoshop should change to fix and color only,
//! dealership can create on demand though").
//!
//! - **Where**: north of the town, on the band between its last street and the ring highway, on
//!   the corner of that street and the street you start in, west of it: from the start, straight
//!   up your street out of town, on the right. The band's north and west sides were the bare ones
//!   (the south is the freight yard, the east the rough ground and the range, D-54, D-66); the
//!   north side's middle, and the west side's, are kept clear for the race track's gate roads to
//!   come (D-124, item 8).
//! - **What**: the car lot (`lot.rs` and its siblings, `DEALER_LOT`), every bay and its square,
//!   the bus's bay beside it and the crash yard at its east end; south of it a showroom, glass on
//!   its front (east, to the street you start in) and its south side, a wide door in its front,
//!   its name over the door; inside, the pad where the terminal builds a car facing out of the
//!   door, the terminal by the door, a desk. A sign on a pylon on the corner and flags along the
//!   two streets, both things a car knocks down (`things/pylon-sign.toml`,
//!   `things/flag-pole.toml`, D-127). All of it paved, flush with the band's ground.
//! - **Made last**: these parts are the town's last (`City::last_parts`, after the raised
//!   places), but for the pylon's and the flags', which stand among the town's things before the
//!   places made last as the billboard's do (D-126); the game makes its solids, the pylon and the
//!   flags at the first step after everything else (`Game::make_last`), so every body made
//!   before them is made as it was.
//!
//! Nothing here draws from the town's random numbers.

use super::*;

/// The dealership: its ground, the showroom, the pad and the terminal.
#[derive(Serialize, Clone, Debug)]
pub struct Dealer {
    /// Its ground, paved (x0, z0, x1, z1).
    pub ground: [f32; 4],
    /// The showroom's outer walls (x0, z0, x1, z1).
    pub showroom: [f32; 4],
    /// Where a car the terminal builds stands (its middle on the floor), and the way it faces
    /// (degrees, 0 along +Z, 90 along +X): out of the showroom's door.
    pub pad: [f32; 3],
    pub heading: f32,
    /// The terminal: its screen's middle (it faces -z, as the auto shop's).
    pub kiosk: [f32; 3],
}

/// Its ground (x0, z0, x1, z1): from the town's last street (its edge at z 134) to past the lot,
/// from the town's westmost street to the street you start in (their edges at x -112 and -52).
pub const DEALER: [f32; 4] = [-112.0, 134.0, -52.0, 210.0];
/// The showroom's outer walls (x0, z0, x1, z1): 24 m square, 6 m from each street's edge.
pub const SHOWROOM: [f32; 4] = [-82.0, 140.0, -58.0, 164.0];
/// Its walls' thickness, its roof deck's underside, the door's width and height, the glass's
/// sill and head.
const WALL: f32 = 0.5;
const HIGH: f32 = 6.0;
const DOOR: f32 = 7.0;
const DOOR_HIGH: f32 = 4.6;
const SILL: f32 = 0.5;
/// Its roof's top: the roof deck's (`HIGH`, 0.45 m thick), where the helicopter's pad is painted
/// since D-152 (the owner, 2026-11-11: "lets move the helicopter to be on top of the dealership
/// building, with outdoor stairs to access"), and the pad's middle on it (x, z): the roof's.
pub const ROOF_TOP: f32 = HIGH + 0.45;
pub const ROOF_PAD: [f32; 2] = [-70.0, 152.0];
/// The parapet round the roof: its height over the roof and its thickness (lower than the rotor
/// everywhere it turns, 2.6 m up).
const PARAPET: [f32; 2] = [0.6, 0.2];
/// The outdoor stair up the showroom's north side (to the lot), against the roof deck's edge: its
/// foot at the west end (x), each step's tread (m), how many steps up to the roof's top, how wide
/// (z, out from the deck's edge), and the landing at its head from the last step on east to this
/// (x), a gap in the parapet onto the roof; a rail 1 m high along its outer side.
const STAIR_FOOT: f32 = -81.5;
const STAIR_TREAD: f32 = 0.28;
const STAIR_STEPS: usize = 36;
const STAIR_WIDE: f32 = 1.6;
const STAIR_HEAD: f32 = -67.5;
const RAIL: [f32; 2] = [1.0, 0.1];
/// Its floor, drawn a little over the paving (`lot::PAVE`).
const FLOOR: f32 = 0.05;
/// The showroom's glass's colour slot: clear, which the page draws see-through (D-131).
pub(super) const CLEAR_GLASS: &str = "clearglass";
/// The pylon on the corner (its foot), and the flags: along the town's street (z) and along the
/// street you start in (x), each its place along it and its flag's colour.
const PYLON: [f32; 2] = [-55.0, 137.0];
const FLAGS_SOUTH: (f32, [f32; 6]) = (135.6, [-62.0, -70.0, -78.0, -86.0, -94.0, -102.0]);
const FLAGS_EAST: (f32, [f32; 3]) = (-53.4, [142.5, 162.0, 170.0]);
const FLAG_COLOURS: [&str; 3] = ["flagred", "flagyellow", "flagblue"];

impl Gen {
    /// The showroom's roof (D-152): a parapet round it, the helicopter's pad its middle (painted by
    /// the game, `heli::make_pad`; the roof deck solid concrete under it), and the outdoor stair up
    /// the north side to a gap in the parapet: concrete steps on steel posts, a rail along the
    /// outer side, a landing at the head level with the roof.
    fn dealer_roof(&mut self) {
        let [sx0, sz0, sx1, sz1] = SHOWROOM;
        let (rx0, rz0, rx1, rz1) = (sx0 - 0.15, sz0 - 0.15, sx1 + 0.15, sz1 + 0.15);
        let (top, [ph, pt]) = (ROOF_TOP, PARAPET);
        let head = [STAIR_FOOT + STAIR_STEPS as f32 * STAIR_TREAD, STAIR_HEAD];
        // the parapet: south and north (the north's cut at the stair's head), then west and east
        // between them
        self.bx(rx0, top, rz0, rx1, top + ph, rz0 + pt, "concrete", 3.0);
        self.bx(rx0, top, rz1 - pt, head[0], top + ph, rz1, "concrete", 3.0);
        self.bx(head[1], top, rz1 - pt, rx1, top + ph, rz1, "concrete", 3.0);
        self.bx(
            rx0,
            top,
            rz0 + pt,
            rx0 + pt,
            top + ph,
            rz1 - pt,
            "concrete",
            3.0,
        );
        self.bx(
            rx1 - pt,
            top,
            rz0 + pt,
            rx1,
            top + ph,
            rz1 - pt,
            "concrete",
            3.0,
        );
        // the stair: up eastward along the north side from its foot, each step a slab 0.35 m thick
        let (z0, z1) = (rz1, rz1 + STAIR_WIDE);
        let rise = top / STAIR_STEPS as f32;
        for i in 1..=STAIR_STEPS {
            let (x0, x1) = (
                STAIR_FOOT + (i - 1) as f32 * STAIR_TREAD,
                STAIR_FOOT + i as f32 * STAIR_TREAD,
            );
            let t = i as f32 * rise;
            self.bx(x0, (t - 0.35).max(0.0), z0, x1, t, z1, "concrete", 3.0);
            // its rail along the outer side
            self.bx(x0, t, z1 - RAIL[1], x1, t + RAIL[0], z1, "metal", 3.0);
        }
        // the landing at its head, level with the roof, its rail on round its outer side and end
        self.bx(head[0], top - 0.35, z0, head[1], top, z1, "concrete", 3.0);
        self.bx(
            head[0],
            top,
            z1 - RAIL[1],
            head[1],
            top + RAIL[0],
            z1,
            "metal",
            3.0,
        );
        self.bx(
            head[1] - RAIL[1],
            top,
            z0,
            head[1],
            top + RAIL[0],
            z1 - RAIL[1],
            "metal",
            3.0,
        );
        // the steel posts under its outer side: under the landing's two corners and every 2.8 m
        // along the flight (a step's underside over each)
        let mut posts = vec![head[0] + 0.1, head[1] - 0.15];
        let mut x = STAIR_FOOT + 2.8;
        while x < head[0] - 1.0 {
            posts.push(x);
            x += 2.8;
        }
        for px in posts {
            let under = if px >= head[0] {
                top - 0.35
            } else {
                (((px - STAIR_FOOT) / STAIR_TREAD).floor() + 1.0) * rise - 0.35
            };
            if under > 0.3 {
                self.bx(
                    px - 0.08,
                    0.0,
                    z1 - 0.3,
                    px + 0.08,
                    under,
                    z1 - 0.14,
                    "steel",
                    3.0,
                );
            }
        }
    }

    /// The dealership (see the module's note), round the car lot already made (`car_lot`) and
    /// its things (`dealer_things`): its paving, the showroom and what is in it.
    pub(super) fn dealership(&mut self) {
        let [sx0, sz0, sx1, sz1] = SHOWROOM;
        // the paving, all of it but under the showroom (whose floor is its own)
        self.flat_but(DEALER, &[SHOWROOM], lot::PAVE, "lot");
        // ---- the showroom
        let zm = (sz0 + sz1) / 2.0;
        let door = [zm - DOOR / 2.0, zm + DOOR / 2.0];
        // (the walls along z between the two along x, as the auto shop's: over the corners their
        // faces fought, D-94)
        // its front, to the street you start in: glass either side of the door; its south side,
        // to the town: three panes. The glass is clear (D-131: its two cars seen from the street),
        // a slot of its own the page draws see-through, set in the walls' openings as the town's
        // dark glass is (`wall`'s, 6 cm in the middle of the wall)
        let front = [
            [sz0 + 1.2, door[0] - 1.0, SILL, DOOR_HIGH],
            [door[1] + 1.0, sz1 - 1.2, SILL, DOOR_HIGH],
        ];
        let side = [
            [sx0 + 1.5, sx0 + 8.5, SILL, DOOR_HIGH],
            [sx0 + 9.5, sx1 - 8.5, SILL, DOOR_HIGH],
            [sx1 - 7.5, sx1 - 1.2, SILL, DOOR_HIGH],
        ];
        self.wall(
            false,
            [sz0 + WALL, sz1 - WALL],
            [sx1 - WALL, sx1],
            [0.0, HIGH],
            &[
                (front[0], false),
                ([door[0], door[1], 0.0, DOOR_HIGH], false),
                (front[1], false),
            ],
            "shopwall",
        );
        self.wall(
            true,
            [sx0, sx1],
            [sz0, sz0 + WALL],
            [0.0, HIGH],
            &side.map(|h| (h, false)),
            "shopwall",
        );
        let mid_x = sx1 - WALL / 2.0;
        for h in front {
            self.bx(
                mid_x - 0.03,
                h[2],
                h[0],
                mid_x + 0.03,
                h[3],
                h[1],
                CLEAR_GLASS,
                3.0,
            );
        }
        let mid_z = sz0 + WALL / 2.0;
        for h in side {
            self.bx(
                h[0],
                h[2],
                mid_z - 0.03,
                h[1],
                h[3],
                mid_z + 0.03,
                CLEAR_GLASS,
                3.0,
            );
        }
        // its north side, to the lot: a door for people
        self.wall(
            true,
            [sx0, sx1],
            [sz1 - WALL, sz1],
            [0.0, HIGH],
            &[([sx1 - 7.3, sx1 - 6.0, 0.0, 2.3], false)],
            "shopwall",
        );
        // its back
        self.wall(
            false,
            [sz0 + WALL, sz1 - WALL],
            [sx0, sx0 + WALL],
            [0.0, HIGH],
            &[],
            "shopwall",
        );
        self.bx(
            sx0 - 0.15,
            HIGH,
            sz0 - 0.15,
            sx1 + 0.15,
            HIGH + 0.45,
            sz1 + 0.15,
            "ceiling",
            3.0,
        );
        // a band over the front, its name on it, and a stripe of the lot's yellow under the door's
        // head (on the wall's face: 2 cm into it, an underside lay on the lintel's, D-94)
        self.bx(
            sx1,
            DOOR_HIGH + 0.25,
            sz0 + 0.3,
            sx1 + 0.12,
            HIGH - 0.1,
            sz1 - 0.3,
            "signboard",
            3.0,
        );
        self.bx(
            sx1,
            DOOR_HIGH,
            door[0] - 0.3,
            sx1 + 0.1,
            DOOR_HIGH + 0.2,
            door[1] + 0.3,
            "hazard",
            3.0,
        );
        self.named(
            sx1 + 0.42,
            (DOOR_HIGH + 0.25 + HIGH - 0.1) / 2.0,
            zm,
            1.0,
            0.0,
            9.0,
            1.1,
            "AUTO SALES",
            "#ff4a3a",
        );
        self.light(
            sx1 + 0.9,
            DOOR_HIGH - 0.2,
            zm,
            "#ffe8c8",
            1.4,
            13.0,
            STEADY,
            Lo {
                dir: Some([0.0, -1.0, 0.0]),
                co: 0.2,
                ci: 0.7,
                halo: Some(2.0),
                ..Lo::default()
            },
        );
        // inside: the floor, the pad facing out of the door (white lines, as the auto shop's
        // pad was), its name on the back wall over it, a desk and two chairs, two plants
        let (ix0, ix1, iz0, iz1) = (sx0 + WALL, sx1 - WALL, sz0 + WALL, sz1 - WALL);
        self.flat(ix0, iz0, ix1, iz1, FLOOR, "tile", 2.0);
        // (and under the two doors, through the walls' thickness)
        self.flat(ix1, door[0], sx1, door[1], FLOOR, "tile", 2.0);
        self.flat(sx1 - 7.3, iz1, sx1 - 6.0, sz1, FLOOR, "tile", 2.0);
        let (pad_x, pad_len, pad_wide) = (ix1 - 9.0, 6.0, 3.4);
        let pad = [
            pad_x - pad_len / 2.0,
            zm - pad_wide / 2.0,
            pad_x + pad_len / 2.0,
            zm + pad_wide / 2.0,
        ];
        let line = FLOOR + 0.01;
        self.flat(pad[0], pad[1], pad[2], pad[1] + 0.14, line, "stripe", 9.0);
        self.flat(pad[0], pad[3] - 0.14, pad[2], pad[3], line, "stripe", 9.0);
        // (between the other two, not over them)
        self.flat(
            pad[0],
            pad[1] + 0.14,
            pad[0] + 0.14,
            pad[3] - 0.14,
            line,
            "stripe",
            9.0,
        );
        self.named(
            ix0 + 0.3,
            3.9,
            zm,
            1.0,
            0.0,
            5.2,
            0.9,
            "NEW CARS",
            "#4fd8ff",
        );
        // the desk at the back, by the north wall, a chair either side of it
        let (dx, dz) = (ix0 + 3.0, iz1 - 4.0);
        self.bx(
            dx - 1.0,
            0.0,
            dz - 0.5,
            dx + 1.0,
            0.78,
            dz + 0.5,
            "counter",
            3.0,
        );
        for cz in [dz - 1.1, dz + 1.1] {
            self.bx(
                dx - 0.25,
                0.0,
                cz - 0.25,
                dx + 0.25,
                0.46,
                cz + 0.25,
                "metal",
                3.0,
            );
        }
        for (px, pz) in [(ix0 + 0.6, iz0 + 0.6), (ix1 - 0.6, iz1 - 0.6)] {
            self.cyl(px, 0.0, pz, 0.3, 0.5, 10, "rust", true);
            self.cone(px, 0.5, pz, 0.45, 1.3, 8, "grass");
        }
        // the terminal, inside by the door on its north side, facing -z toward the pad and the
        // door: a post, a sloped head, a lit screen (the auto shop's, on the ground's height)
        let (kx, kz) = (ix1 - 1.4, door[1] + 1.5);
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
        // the lights, strips under the roof
        for x in [sx0 + 6.0, sx1 - 6.0] {
            for z in [sz0 + 6.0, sz1 - 6.0] {
                self.ceiling_light(x, HIGH, z, true, 2.4, "#f2f6ff", 0.8, 13.0);
            }
        }
        self.dealer_roof();
        // where it is, for the game and the page
        self.c.dealer = Some(Dealer {
            ground: DEALER,
            showroom: SHOWROOM,
            pad: [pad_x, 0.0, zm],
            heading: 90.0,
            kiosk: [kx, 1.07, kz],
        });
    }

    /// The dealership's things (see the module's note): the pylon on the corner and the flags.
    /// Made among the town's things before the places made last (as the billboard is, D-126), so
    /// the parts counted from the end stay right when a test takes a place's out; lifted out
    /// with the other things and made at the first step (`Game::make_last`).
    pub(super) fn dealer_things(&mut self) {
        // the pylon on the corner, its words on both faces of its box, to the town's street and
        // to the lot
        let start = self.mark();
        let foot = Vec3::new(PYLON[0], 0.0, PYLON[1]);
        self.place(Thing::Pylon.file(), foot, Quat::IDENTITY, &[], None, None);
        for nz in [-1.0f32, 1.0] {
            let (x, y, z) = (foot.x, 6.1, foot.z + nz * 0.27);
            self.c.signs.push(Sign {
                x,
                y,
                z,
                nx: 0.0,
                nz,
                w: 4.0,
                h: 1.4,
                text: "AUTO SALES".into(),
                color: "#ff4a3a".into(),
                state: "lit".into(),
                ch: STEADY,
                sub: String::new(),
                screen: None,
            });
            self.light(
                x,
                y,
                z + nz * 1.0,
                "#ff4a3a",
                1.3,
                12.0,
                STEADY,
                Lo {
                    halo: Some(0.0),
                    ..Lo::default()
                },
            );
            self.halo(x, y, z + nz * 0.25, rgb("#ff4a3a"), 4.4, STEADY);
        }
        self.thing(start, Thing::Pylon, Some(foot));
        // the flags along the two streets, their flags out over the paving
        let mut k = 0;
        let (fz, xs) = FLAGS_SOUTH;
        for x in xs {
            // (its flag out along +z: north, over the paving)
            self.flag(Vec3::new(x, 0.0, fz), Quat::IDENTITY, k);
            k += 1;
        }
        let (fx, zs) = FLAGS_EAST;
        for z in zs {
            // (out along -x: west, over the paving)
            self.flag(
                Vec3::new(fx, 0.0, z),
                Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
                k,
            );
            k += 1;
        }
    }

    /// The `k`th flag on its pole, its foot at `foot`, turned `turn`.
    fn flag(&mut self, foot: Vec3, turn: Quat, k: usize) {
        let start = self.mark();
        self.place_with(
            Thing::Flag.file(),
            foot,
            turn,
            &[],
            None,
            &[("flagred", FLAG_COLOURS[k % FLAG_COLOURS.len()])],
            None,
        );
        self.thing(start, Thing::Flag, Some(foot));
    }
}
