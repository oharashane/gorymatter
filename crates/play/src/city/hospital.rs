//! The hospital (D-80): a small one downtown, on the middle block's north-east, its front to
//! the west across the open paving north of the car lot, toward the street you start in. The dead
//! start again in its lobby, facing the glass doors, and walk out under the ambulance bay's
//! canopy. The lots of the middle block it stands on are made and thrown away as the car lot's
//! are (`generate_with`), so the rest of the town is as it was; nothing here draws from the
//! town's random numbers. (The block's north-west, nearer the start, is the open spot many
//! tests build their walls and steps on, `footing.rs`, `grapple.rs`: it is left open.)
//!
//! The owner, 2026-11-03: "respawning dead players should exit a small hospital in downtown".

use super::*;

/// The lots of the middle block that touch this are the hospital's (x0, z0, x1, z1): the
/// block's north-east, from its apron to the block's east edge.
pub const HOSPITAL: [f32; 4] = [10.0, 3.0, 30.0, 30.0];

/// The building: its front wall's outer face (to the west, -x), its back's, its south and north
/// sides'.
/// (Bigger since D-140's addition, its roof the helipad: 24 by 30 m, where it was 12 by 18; the
/// owner: "can we're just make the hospital bigger?". The ground floor's rooms are as they were,
/// the building wider and deeper round them.)
const FRONT: f32 = 17.0;
const BACK: f32 = 41.0;
const SOUTH: f32 = 1.0;
const NORTH: f32 = 31.0;
/// Walls half a metre thick, as the shops' (the page throws lamp shadows with those).
const WALL: f32 = 0.5;
/// The ground floor's ceiling, the roof, and the lobby's back (where the corridors begin).
const CEIL: f32 = 3.4;
pub(super) const ROOF: f32 = 10.1;
const LOBBY_BACK: f32 = 24.0;
/// The doorway: its middle along the front, its half width, its height.
const DOOR_Z: f32 = 16.0;
const DOOR_HALF: f32 = 1.2;
const DOOR_TOP: f32 = 2.6;
/// The floor you stand on (the block's top) and the floors drawn over it: the forecourt's
/// apron and the lobby's lino, each a centimetre or more over the car lot's paving (0.171),
/// which may lie under them.
const STAND: f32 = 0.15;
const APRON: f32 = 0.185;
const LINO: f32 = 0.19;
/// The corridors back from the lobby: each one's two sides (z).
const CORRIDORS: [[f32; 2]; 2] = [[10.0, 12.0], [20.0, 22.0]];
/// Where a body starts again: rows this far in from the front wall's inner face, places this
/// far apart along each.
const ROWS: [f32; 3] = [0.8, 1.7, 2.6];
const PITCH: f32 = 0.9;
const PER_ROW: i32 = 7;
/// The stairs to the roof's helipad (D-193's round two, in place of D-136's lift that took you up in
/// a tick; the owner: "q198 yes a real lift (with doors and buttons), or stair well"): a stairwell in
/// the room south of the first corridor, its shaft (x0, z0, x1, z1) from the ground floor up through
/// the floors above to the roof, reached from the corridor by a short passage (its x0, x1 and its
/// top); four flights, two up each side of a wall down its middle (`STAIR_SPINE`, its z0 and z1),
/// turning on landings at its two ends (`STAIR_LANDING`, each end's depth along x), 14, 14, 14 and
/// 13 risers of `STAIR_RISE` m (55 of them up the 9.95 m from the floor to the roof); and a house
/// over the shaft on the roof (x0, z0, x1, z1, its height), its door in its north face to the roof
/// beside the pad (its x0, x1, its top).
const STAIR_SHAFT: [f32; 4] = [34.2, 6.0, BACK - WALL, 8.7];
const STAIR_PASSAGE: [f32; 3] = [39.35, 40.35, 2.3];
const STAIR_SPINE: [f32; 2] = [7.3, 7.4];
const STAIR_LANDING: f32 = 1.2;
const STAIR_RISERS: [usize; 4] = [14, 14, 14, 13];
const STAIR_RISE: f32 = (ROOF - STAND) / 55.0;
const STAIR_HOUSE: [f32; 5] = [34.0, 5.8, BACK, 8.9, 2.6];
const STAIR_DOOR: [f32; 3] = [39.4, 40.4, 2.2];
/// A tread's and a landing's thickness (m).
const TREAD: f32 = 0.3;
/// The helipad painted on the roof (D-140's addition; it stood on a helideck over the roof, which
/// the owner did not like: "not sure i like the oversized table on top of the hospital"): its
/// middle on the roof and half its side.
const PAD_AT: [f32; 2] = [29.5, 16.0];
pub(super) const PAD_HALF: f32 = 7.0;
/// Where the hospital was drawn downtown (D-80) and where it stands: moved by this to the north
/// district (D-140), its front to the west across its forecourt and the fountain to the street
/// that runs on north from the street you start in.
pub const MOVED: [f32; 2] = [-12.0, 150.0];
/// The room with the button to the race track's pits (the owner: "one room should contain a
/// button to go to the race pit (for when ppl die midrace)"): the middle room behind the lobby,
/// hollowed, its doorway from the lobby (z0, z1, its top), its walls' thickness.
const PITS_DOOR: [f32; 3] = [15.4, 16.6, 2.3];
const ROOM_WALL: f32 = 0.3;

/// The hospital: where the dead start again.
#[derive(Clone, Debug)]
pub struct Hospital {
    /// The lots of the middle block thrown away for it (x0, z0, x1, z1 each), and the lobby's
    /// floor (x0, z0, x1, z1): what the tests check it by.
    #[cfg_attr(not(test), allow(dead_code))]
    pub ground: Vec<[f32; 4]>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub lobby: [f32; 4],
    /// The doorway's middle on the floor, and the way out through it (a yaw as the players':
    /// 0 faces -Z).
    pub doors: [f32; 3],
    pub facing: f32,
    /// Where a body starts again: its feet on the lobby's floor, nearest the doors first.
    pub spawns: Vec<[f32; 3]>,
    /// The forecourt before the doors (the apron from the street, under the canopy) and the
    /// ambulance's bay on it (x0, z0, x1, z1): with the lobby, a refuge zombies and spiders keep
    /// out of; the bay and the doors, where a car driven up heals those in it (D-86).
    pub apron: [f32; 4],
    pub bay: [f32; 4],
    /// The way up the stairs to the roof, a walker's feet at each turn: from the corridor before the
    /// stairwell's passage, up the four flights, to the roof outside the stair house's door (D-193's
    /// round two); down is the same backwards.
    pub stairs: Vec<Vec3>,
    /// The button to the pits on the middle room's back wall: its middle.
    pub pits_button: Vec3,
    /// The helipad's middle, painted on its roof (D-140's addition), where a landing heals.
    pub pad: [f32; 3],
}

impl Hospital {
    /// Set down on `site` with its block (D-180's stage 4b addition): all but `ground`, the lots
    /// downtown it stood on, which stay with the middle block.
    pub fn moved(&mut self, site: super::sites::Site) {
        self.lobby = site.rect(self.lobby);
        self.doors = site.at(self.doors);
        self.facing = site.yaw(self.facing);
        for p in self.spawns.iter_mut() {
            *p = site.at(*p);
        }
        self.apron = site.rect(self.apron);
        self.bay = site.rect(self.bay);
        for p in self.stairs.iter_mut() {
            *p = site.point(*p);
        }
        self.pits_button = site.point(self.pits_button);
        self.pad = site.at(self.pad);
    }
}

impl Gen {
    /// A quad facing `n`, drawn and lit, felt by nothing (glass on a wall, a stripe).
    fn pane(&mut self, p0: [f32; 3], u: [f32; 3], v: [f32; 3], n: [f32; 3], s: &str) {
        self.facing(p0, u, v, n, s, 3.0);
    }

    /// A light strip under a ceiling, `len` m along x or z, on channel `ch`.
    #[allow(clippy::too_many_arguments)]
    fn strip(&mut self, x: f32, y: f32, z: f32, along_x: bool, len: f32, color: &str, ch: u8) {
        let (u, v) = if along_x {
            ([len / 2.0, 0.0, 0.0], [0.0, 0.0, 0.12])
        } else {
            ([0.0, 0.0, len / 2.0], [0.12, 0.0, 0.0])
        };
        self.e_quad(ch, [x, y - 0.02, z], u, v, color);
        self.light(
            x,
            y - 0.3,
            z,
            color,
            0.7,
            10.0,
            ch,
            Lo {
                halo: Some(1.2),
                ..Lo::default()
            },
        );
    }

    /// A red cross lit from inside, its middle at `c`, `arm` m from there to each arm's end,
    /// on a face along `a` (a unit vector across it) and up.
    fn red_cross(&mut self, c: [f32; 3], a: [f32; 3], arm: f32) {
        let w = arm * 0.34;
        let color = "#ff2a24";
        self.e_quad(
            STEADY,
            c,
            [a[0] * arm, 0.0, a[2] * arm],
            [0.0, w, 0.0],
            color,
        );
        self.e_quad(STEADY, c, [a[0] * w, 0.0, a[2] * w], [0.0, arm, 0.0], color);
    }

    /// The hospital on `ground` (the lots thrown away for it): the lots the car lot did not
    /// pave are paved, the rest of the building stands on whatever is there.
    pub(super) fn hospital(&mut self, ground: Vec<[f32; 4]>) {
        let paved: Vec<[f32; 4]> = self
            .c
            .lot
            .as_ref()
            .map(|l| l.ground.clone())
            .unwrap_or_default();
        // (the lots it stood on downtown are a plaza now, paved as they were under it, D-140)
        for r in ground.iter().filter(|r| !paved.contains(r)) {
            self.flat(
                r[0] + 0.5,
                r[1] + 0.5,
                r[2] - 0.5,
                r[3] - 0.5,
                0.171,
                "lot",
                3.0,
            );
        }
        // (drawn where it stood downtown, then moved as a whole, D-140)
        let start = self.mark();
        let (fx, bx, z0, z1) = (FRONT, BACK, SOUTH, NORTH);
        let (ix0, ix1, iz0, iz1) = (fx + WALL, bx - WALL, z0 + WALL, z1 - WALL);
        let door = [DOOR_Z - DOOR_HALF, DOOR_Z + DOOR_HALF];
        let wall = "hospital";

        // ---- outside: the apron from the street to the doors, the ambulance bay, the canopy
        let edge = HOSPITAL[0] + 0.5;
        self.flat(edge, 9.0, fx, 23.0, APRON, "concrete", 3.0);
        // (a crossing from the street to the doors)
        for k in 0..5 {
            let x = edge + 1.0 + k as f32 * 1.1;
            self.flat(x, door[0], x + 0.5, door[1], APRON + 0.01, "stripe", 9.0);
        }
        // the ambulance's bay, striped, north of the doors under the canopy, open to the street
        let bay = [edge + 1.2, 18.4, fx - 0.8, 21.3];
        let y = APRON + 0.01;
        for (a, b, c, d) in [
            (bay[0], bay[1], bay[2], bay[1] + 0.15),
            (bay[0], bay[3] - 0.15, bay[2], bay[3]),
            // (between the other two, not over them, D-94)
            (bay[2] - 0.15, bay[1] + 0.15, bay[2], bay[3] - 0.15),
        ] {
            self.flat(a, b, c, d, y, "hazard", 9.0);
        }
        for k in 0..2 {
            // (hatched across its back)
            let x = bay[2] - 0.7 - k as f32 * 0.7;
            self.flat(x, bay[1] + 0.3, x + 0.3, bay[3] - 0.3, y, "hazard", 9.0);
        }
        // the canopy: a white slab on two posts out over the drive, the name on its fascia,
        // lit from under
        let cx = edge + 1.3;
        // (the slab runs 15 cm into the fascia, a centimetre short of its ends: met face to
        // face, the two faces lay in one plane and fought under the canopy, D-94)
        self.bx(cx - 0.15, 3.55, 9.81, fx, 3.85, 22.19, wall, 3.0);
        self.bx(cx - 0.3, 3.3, 9.8, cx, 4.2, 22.2, wall, 3.0);
        self.bx(cx - 0.32, 3.3, 9.8, cx - 0.3, 3.4, 22.2, "awning1", 3.0);
        for z in [10.3, 21.7] {
            self.cyl(cx + 0.35, STAND, z, 0.18, 3.55 - STAND, 10, "steel", true);
        }
        self.named(
            cx - 0.34,
            3.8,
            DOOR_Z,
            -1.0,
            0.0,
            5.4,
            0.7,
            "EMERGENCY",
            "#ff3a2a",
        );
        for z in [12.6, 19.6] {
            let x = (cx + fx) / 2.0;
            self.e_quad(
                STEADY,
                [x, 3.53, z],
                [0.7, 0.0, 0.0],
                [0.0, 0.0, 0.25],
                "#eef4ff",
            );
            self.light(
                x,
                3.45,
                z,
                "#e8f0ff",
                0.8,
                11.0,
                STEADY,
                Lo {
                    dir: Some([0.0, -1.0, 0.0]),
                    co: 0.3,
                    ci: 0.8,
                    halo: Some(1.4),
                    ..Lo::default()
                },
            );
        }
        // bollards either side of the way out
        // (they stay as they were, D-102: made to move, off the smart zombies' map of what is
        // static, they held back a zombie walking out of the lobby)
        for z in [door[0] - 0.7, door[1] + 0.7] {
            self.cyl(fx - 1.2, STAND, z, 0.12, 0.9, 8, "hazard", true);
        }

        // ---- the walls of the ground floor: glass doors in the front between two windows,
        // windows into the lobby on its two sides
        // (the front and the back between the sides: over the corners, their faces fought,
        // D-94)
        self.wall(
            false,
            [iz0, iz1],
            [fx, ix0],
            [STAND, CEIL],
            &[
                ([z0 + 1.0, door[0] - 1.2, 0.9, 2.9], true),
                ([door[0], door[1], STAND, DOOR_TOP], false),
                ([door[1] + 1.2, z1 - 1.0, 0.9, 2.9], true),
            ],
            wall,
        );
        for (c0, c1) in [(z0, iz0), (iz1, z1)] {
            self.wall(
                true,
                [fx, bx],
                [c0, c1],
                [STAND, CEIL],
                &[([ix0 + 0.4, LOBBY_BACK - 0.6, 1.0, 2.9], true)],
                wall,
            );
        }
        self.wall(false, [iz0, iz1], [ix1, bx], [STAND, CEIL], &[], wall);
        // the doors: two glass leaves slid open behind the wall either side of the doorway, a
        // steel frame round it, a sensor over it with its red eye
        for (a, b) in [(door[0] - 1.25, door[0]), (door[1], door[1] + 1.25)] {
            // (the glass up to the frame's foot, not inside it: their ends and tops fought)
            self.bx(
                ix0 + 0.04,
                STAND,
                a,
                ix0 + 0.1,
                DOOR_TOP - 0.06,
                b,
                "glass",
                3.0,
            );
            self.bx(
                ix0 + 0.02,
                DOOR_TOP - 0.06,
                a,
                ix0 + 0.12,
                DOOR_TOP,
                b,
                "steel",
                3.0,
            );
        }
        // (the sides up to the head's foot: up through it, their faces lay on its, D-94)
        for (a, b) in [(door[0] - 0.12, door[0]), (door[1], door[1] + 0.12)] {
            self.bx(fx - 0.06, STAND, a, fx, DOOR_TOP, b, "steel", 3.0);
        }
        self.bx(
            fx - 0.06,
            DOOR_TOP,
            door[0] - 0.12,
            fx,
            DOOR_TOP + 0.12,
            door[1] + 0.12,
            "steel",
            3.0,
        );
        self.bx(
            fx - 0.16,
            DOOR_TOP + 0.14,
            DOOR_Z - 0.2,
            fx,
            DOOR_TOP + 0.26,
            DOOR_Z + 0.2,
            "metal",
            3.0,
        );
        self.e_quad(
            STEADY,
            [fx - 0.17, DOOR_TOP + 0.2, DOOR_Z],
            [0.0, 0.0, 0.03],
            [0.0, 0.03, 0.0],
            "#ff2020",
        );

        // ---- the floors above: solid over the ceiling, a teal band at the ceiling's line, a
        // band between the two floors, a parapet; rows of windows, a few lit
        // (round the stairwell's shaft, up through them to the roof, D-193)
        {
            let [sx0, sz0, sx1, sz1] = STAIR_SHAFT;
            for (y0, y1, m) in [(CEIL, CEIL + 0.3, "ceiling"), (CEIL + 0.3, ROOF, wall)] {
                self.bx(fx, y0, z0, sx0, y1, z1, m, 3.0);
                self.bx(sx0, y0, z0, bx, y1, sz0, m, 3.0);
                self.bx(sx0, y0, sz1, bx, y1, z1, m, 3.0);
                self.bx(sx1, y0, sz0, bx, y1, sz1, m, 3.0);
            }
        }
        let band = |g: &mut Gen, y0: f32, y1: f32, out: f32, s: &str| {
            g.bx(fx - out, y0, z0 - out, bx + out, y1, z0, s, 3.0);
            g.bx(fx - out, y0, z1, bx + out, y1, z1 + out, s, 3.0);
            g.bx(fx - out, y0, z0, fx, y1, z1, s, 3.0);
            g.bx(bx, y0, z0, bx + out, y1, z1, s, 3.0);
        };
        band(self, CEIL, CEIL + 0.3, 0.1, "awning1");
        band(self, 6.75, 6.95, 0.12, "concrete");
        band(self, ROOF, ROOF + 0.6, 0.15, "concrete");
        let floors = [(4.4, 5.9), (7.6, 8.9)];
        // the front: eight windows a floor; which are lit (floor, window, colour, channel)
        let lit_front = [
            (0, 1, "#d6ffe6", STEADY),
            (0, 4, "#cfe8ff", STEADY),
            (0, 6, "#ffbd6a", STEADY),
            (1, 2, "#d6ffe6", STEADY),
            (1, 7, "#7fb4ff", BUZZ),
        ];
        for (f, (y0, y1)) in floors.iter().enumerate() {
            for i in 0..((z1 - z0 - 2.0) / 2.0) as i32 {
                let zc = z0 + 2.0 + i as f32 * 2.0;
                match lit_front.iter().find(|l| l.0 == f && l.1 == i) {
                    Some(&(_, _, color, ch)) => self.e_quad(
                        ch,
                        [fx - 0.02, (y0 + y1) / 2.0, zc],
                        [0.0, 0.0, 0.65],
                        [0.0, (y1 - y0) / 2.0, 0.0],
                        color,
                    ),
                    None => self.pane(
                        [fx - 0.02, *y0, zc - 0.65],
                        [0.0, 0.0, 1.3],
                        [0.0, y1 - y0, 0.0],
                        [-1.0, 0.0, 0.0],
                        "glass",
                    ),
                }
            }
        }
        // the two sides: five a floor; the south side faces the start
        let lit_side = [
            (0, 0, 1, "#ffbd6a", STEADY),
            (0, 1, 3, "#d6ffe6", STEADY),
            (1, 0, 2, "#cfe8ff", STEADY),
        ];
        for (side, (z, n)) in [(z0 - 0.02, -1.0f32), (z1 + 0.02, 1.0)]
            .into_iter()
            .enumerate()
        {
            for (f, (y0, y1)) in floors.iter().enumerate() {
                for i in 0..((bx - fx - 1.5) / 2.25) as i32 {
                    let xc = fx + 1.5 + i as f32 * 2.25;
                    match lit_side
                        .iter()
                        .find(|l| l.0 == side && l.1 == f && l.2 == i)
                    {
                        Some(&(_, _, _, color, ch)) => self.e_quad(
                            ch,
                            [xc, (y0 + y1) / 2.0, z],
                            [0.65, 0.0, 0.0],
                            [0.0, (y1 - y0) / 2.0, 0.0],
                            color,
                        ),
                        None => self.pane(
                            [xc - 0.65, *y0, z],
                            [1.3, 0.0, 0.0],
                            [0.0, y1 - y0, 0.0],
                            [0.0, 0.0, n],
                            "glass",
                        ),
                    }
                }
            }
        }
        // its name over the doors on a dark board, buzzing, and on the roof a red cross that can
        // be seen from across the town
        self.bx(
            fx - 0.05,
            8.98,
            DOOR_Z - 3.7,
            fx,
            10.1,
            DOOR_Z + 3.7,
            "signboard",
            3.0,
        );
        self.c.signs.push(Sign {
            x: fx - 0.06,
            y: 9.55,
            z: DOOR_Z,
            nx: -1.0,
            nz: 0.0,
            w: 7.0,
            h: 1.1,
            text: "HOSPITAL".into(),
            color: "#8fe0ff".into(),
            state: "buzz".into(),
            ch: BUZZ,
            sub: String::new(),
            screen: None,
        });
        self.light(
            fx - 1.2,
            9.55,
            DOOR_Z,
            "#8fe0ff",
            1.2,
            13.0,
            BUZZ,
            Lo {
                halo: Some(0.0),
                ..Lo::default()
            },
        );
        // (its glow's middle a quarter metre out from the board, D-102)
        self.halo(fx - 0.3, 9.55, DOOR_Z, rgb("#8fe0ff"), 7.7, BUZZ);
        // (on the front wall below the roof's edge, north of the name, since D-140's addition: it
        // stood on the roof and a helicopter's blades met it; the owner: "let's move the red cross
        // sign on the hospital so it doesn't stick out the top")
        let (cz, cy) = (DOOR_Z + 6.5, 8.6);
        self.bx(
            fx - 0.05,
            cy - 1.3,
            cz - 1.3,
            fx,
            cy + 1.3,
            cz + 1.3,
            "signboard",
            3.0,
        );
        self.red_cross([fx - 0.06, cy, cz], [0.0, 0.0, 1.0], 1.15);
        self.light(
            fx - 1.5,
            cy,
            cz,
            "#ff3028",
            1.0,
            12.0,
            STEADY,
            Lo {
                halo: Some(6.0),
                ..Lo::default()
            },
        );
        // and one on a box out from the front's south corner, both faces: up the street from
        // the start, it is seen face on
        let (bz0, bz1) = (z0 + 0.45, z0 + 0.75);
        let bmid = (fx - 1.5, 6.4);
        self.bx(fx - 2.9, 5.0, bz0, fx, 7.8, bz1, wall, 3.0);
        for z in [bz0 - 0.01, bz1 + 0.01] {
            self.red_cross([bmid.0, bmid.1, z], [1.0, 0.0, 0.0], 1.0);
        }
        self.light(
            bmid.0,
            bmid.1,
            z0 - 1.0,
            "#ff3028",
            0.9,
            10.0,
            STEADY,
            Lo {
                halo: Some(5.0),
                ..Lo::default()
            },
        );
        // on the roof: the cooling plant on its north-east corner, clear of the pad (the pad's
        // paint is the game's, `heli::make_pad`)
        self.bx(
            bx - 4.0,
            ROOF,
            z1 - 4.0,
            bx - 1.5,
            ROOF + 1.2,
            z1 - 1.0,
            "metal",
            3.0,
        );
        self.bx(
            bx - 3.6,
            ROOF + 1.2,
            z1 - 3.6,
            bx - 1.9,
            ROOF + 1.3,
            z1 - 1.4,
            "steel",
            3.0,
        );

        // ---- the lobby: lino with a line to each corridor, the desk facing the doors, chairs
        // along both sides, plants by the windows, a drinks machine glowing at the back
        self.flat(ix0, iz0, LOBBY_BACK, iz1, LINO, "lino", 1.5);
        for c in CORRIDORS {
            self.flat(LOBBY_BACK, c[0], ix1, c[1], LINO, "lino", 1.5);
        }
        for (k, c) in CORRIDORS.iter().enumerate() {
            let zm = (c[0] + c[1]) / 2.0;
            let s = if k == 0 { "guide" } else { "paint" };
            self.flat(ix0 + 0.6, zm - 0.06, ix1, zm + 0.06, LINO + 0.01, s, 9.0);
        }
        let (dx0, dx1) = (LOBBY_BACK - 2.6, LOBBY_BACK - 1.8);
        self.bx(dx0, STAND, 13.6, dx1, 1.05, 18.4, "counter", 3.0);
        self.bx(dx0 - 0.1, 1.05, 13.5, dx1 + 0.1, 1.1, 18.5, "steel", 3.0);
        // (its screen to the one who sat behind it)
        self.bx(dx0 + 0.3, 1.1, 15.6, dx0 + 0.38, 1.45, 16.3, "metal", 3.0);
        self.e_quad(
            STEADY,
            [dx0 + 0.39, 1.28, 15.95],
            [0.0, 0.0, 0.3],
            [0.0, 0.14, 0.0],
            "#7dffa8",
        );
        self.bx(dx1 + 0.5, STAND, 15.7, dx1 + 1.0, 0.6, 16.2, "metal", 3.0);
        // the chairs: a row of five on a rail along each side, facing in
        for (wall_z, into) in [(iz0, 1.0f32), (iz1, -1.0)] {
            let (s0, s1) = (wall_z + into * 0.15, wall_z + into * 0.65);
            let (b0, b1) = (wall_z + into * 0.08, wall_z + into * 0.2);
            self.bx(
                ix0 + 1.0,
                0.38,
                s0.min(s1),
                ix0 + 4.7,
                0.42,
                s0.max(s1),
                "steel",
                3.0,
            );
            for i in 0..5 {
                let x = ix0 + 1.4 + i as f32 * 0.72;
                self.bx(
                    x - 0.27,
                    0.42,
                    s0.min(s1),
                    x + 0.27,
                    0.5,
                    s0.max(s1),
                    "awning1",
                    3.0,
                );
                self.bx(
                    x - 0.27,
                    0.5,
                    b0.min(b1),
                    x + 0.27,
                    1.05,
                    b0.max(b1),
                    "awning1",
                    3.0,
                );
            }
            for x in [ix0 + 1.1, ix0 + 4.6] {
                self.bx(
                    x - 0.04,
                    STAND,
                    s0.min(s1),
                    x + 0.04,
                    0.38,
                    s0.max(s1),
                    "steel",
                    3.0,
                );
            }
        }
        for z in [iz0 + 0.45, iz1 - 0.45] {
            self.cyl(ix0 + 0.45, STAND, z, 0.26, 0.5, 8, "rust", true);
            self.cone(ix0 + 0.45, 0.65, z, 0.45, 1.2, 7, "grass");
        }
        self.bx(
            LOBBY_BACK - 0.75,
            STAND,
            12.4,
            LOBBY_BACK,
            1.9,
            13.4,
            "metal",
            3.0,
        );
        self.e_quad(
            STEADY,
            [LOBBY_BACK - 0.76, 1.15, 12.9],
            [0.0, 0.0, 0.42],
            [0.0, 0.6, 0.0],
            "#ff4a5a",
        );
        // the lights: three strips across the lobby, the north one buzzing
        for (z, ch) in [(11.0, STEADY), (DOOR_Z, STEADY), (21.0, BUZZ)] {
            self.strip((ix0 + LOBBY_BACK) / 2.0, CEIL, z, true, 2.4, "#eef6ff", ch);
        }

        // ---- behind the lobby: two short corridors to doors at the back, the rooms either
        // side of them shut
        let rooms = [
            [iz0, CORRIDORS[0][0]],
            [CORRIDORS[0][1], CORRIDORS[1][0]],
            [CORRIDORS[1][1], iz1],
        ];
        for (i, r) in rooms.into_iter().enumerate() {
            if i == 0 {
                // (the south one round the stairwell's shaft and the passage to it, D-193)
                let [sx0, sz0, sx1, sz1] = STAIR_SHAFT;
                let [px0, px1, ptop] = STAIR_PASSAGE;
                self.bx(LOBBY_BACK, STAND, r[0], sx0, CEIL, r[1], wall, 3.0);
                self.bx(sx0, STAND, r[0], sx1, CEIL, sz0, wall, 3.0);
                self.bx(sx0, STAND, sz1, px0, CEIL, r[1], wall, 3.0);
                self.bx(px1, STAND, sz1, sx1, CEIL, r[1], wall, 3.0);
                self.bx(px0, ptop, sz1, px1, CEIL, r[1], wall, 3.0);
                continue;
            }
            if i != 1 {
                self.bx(LOBBY_BACK, STAND, r[0], ix1, CEIL, r[1], wall, 3.0);
                continue;
            }
            // (the middle one hollowed, D-136's addition: its wall to the lobby with a doorway,
            // its walls to the corridors, the building's back wall its own)
            let [d0, d1, dtop] = PITS_DOOR;
            self.wall(
                false,
                [r[0], r[1]],
                [LOBBY_BACK, LOBBY_BACK + ROOM_WALL],
                [STAND, CEIL],
                &[([d0, d1, STAND, dtop], false)],
                wall,
            );
            let x0 = LOBBY_BACK + ROOM_WALL;
            self.bx(x0, STAND, r[0], ix1, CEIL, r[0] + ROOM_WALL, wall, 3.0);
            self.bx(x0, STAND, r[1] - ROOM_WALL, ix1, CEIL, r[1], wall, 3.0);
            self.flat(LOBBY_BACK, d0, x0, d1, LINO, "lino", 1.5);
            self.flat(
                x0,
                r[0] + ROOM_WALL,
                ix1,
                r[1] - ROOM_WALL,
                LINO,
                "lino",
                1.5,
            );
            self.strip(
                (x0 + ix1) / 2.0,
                CEIL,
                (r[0] + r[1]) / 2.0,
                false,
                1.6,
                "#eef6ff",
                STEADY,
            );
        }
        // the button to the race track's pits on the middle room's back wall: a steel plate, a
        // green button lit on it, "RACE PITS" over it
        let zm = (rooms[1][0] + rooms[1][1]) / 2.0;
        self.bx(
            ix1 - 0.06,
            1.0,
            zm - 0.22,
            ix1,
            1.5,
            zm + 0.22,
            "steel",
            3.0,
        );
        let pits_button = Vec3::new(ix1 - 0.072, 1.25, zm);
        self.e_quad(
            STEADY,
            pits_button.into(),
            [0.0, 0.0, 0.08],
            [0.0, 0.08, 0.0],
            "#3cff6a",
        );
        self.c.signs.push(Sign {
            x: ix1 - 0.02,
            y: 2.0,
            z: zm,
            nx: -1.0,
            nz: 0.0,
            w: 1.8,
            h: 0.35,
            text: "RACE PITS".into(),
            color: "#8fe0ff".into(),
            state: "lit".into(),
            ch: STEADY,
            sub: String::new(),
            screen: None,
        });
        for (k, c) in CORRIDORS.iter().enumerate() {
            let zm = (c[0] + c[1]) / 2.0;
            self.bx(
                ix1 - 0.06,
                STAND,
                zm - 0.6,
                ix1,
                2.2,
                zm + 0.6,
                "signboard",
                3.0,
            );
            self.bx(
                ix1 - 0.1,
                1.0,
                zm + 0.3,
                ix1 - 0.06,
                1.12,
                zm + 0.45,
                "steel",
                3.0,
            );
            // (side doors along it, shut)
            for side in [c[0], c[1]] {
                let into = if side == c[0] { 1.0 } else { -1.0 };
                let x = (LOBBY_BACK + ix1) / 2.0;
                self.bx(
                    x - 0.5,
                    STAND,
                    side.min(side + into * 0.05),
                    x + 0.5,
                    2.15,
                    side.max(side + into * 0.05),
                    "signboard",
                    3.0,
                );
            }
            let (color, ch) = if k == 0 {
                ("#d8ffe8", STEADY)
            } else {
                ("#cfe8ff", BUZZ)
            };
            self.strip((LOBBY_BACK + ix1) / 2.0, CEIL, zm, true, 1.6, color, ch);
        }

        // ---- where the dead start again: in rows just inside the doors, the nearest first
        let mut spawns = Vec::new();
        for &row in &ROWS {
            for k in -PER_ROW..=PER_ROW {
                spawns.push([ix0 + row, STAND, DOOR_Z + k as f32 * PITCH]);
            }
        }
        let inside = Vec3::new(ix0, STAND, DOOR_Z);
        spawns.sort_by(|a, b| {
            let (da, db) = (
                (Vec3::from(*a) - inside).length(),
                (Vec3::from(*b) - inside).length(),
            );
            da.total_cmp(&db)
        });
        let stairs = self.stairwell(wall);
        // moved as a whole to the north district (D-140), and what is kept of it with it
        let [mx, mz] = MOVED;
        let by = Vec3::new(mx, 0.0, mz);
        self.shift(&start, by);
        let mv = |p: [f32; 3]| [p[0] + mx, p[1], p[2] + mz];
        let mr = |r: [f32; 4]| [r[0] + mx, r[1] + mz, r[2] + mx, r[3] + mz];
        self.c.hospital = Some(Hospital {
            ground,
            lobby: mr([ix0, iz0, LOBBY_BACK, iz1]),
            doors: mv([fx, STAND, DOOR_Z]),
            facing: std::f32::consts::FRAC_PI_2,
            spawns: spawns.into_iter().map(mv).collect(),
            apron: mr([HOSPITAL[0] + 0.5, 9.0, fx, 23.0]),
            bay: mr([HOSPITAL[0] + 1.7, 18.4, fx - 0.8, 21.3]),
            stairs: stairs.into_iter().map(|p| p + by).collect(),
            pits_button: pits_button + by,
            pad: mv([PAD_AT[0], ROOF, PAD_AT[1]]),
        });
    }
}

impl Gen {
    /// The stairwell to the roof (D-193's round two, `STAIR_SHAFT`): its flights, landings and middle
    /// wall, lights under the landings, "ROOF" over its passage from the corridor, a rail where the
    /// top landing looks down the shaft, and its house on the roof. The way up it, a walker's feet at
    /// each turn (as built, before the hospital is moved).
    fn stairwell(&mut self, wall: &'static str) -> Vec<Vec3> {
        let [sx0, sz0, sx1, sz1] = STAIR_SHAFT;
        let [px0, px1, _] = STAIR_PASSAGE;
        let [w0, w1] = STAIR_SPINE;
        let (front, back) = (sx0 + STAIR_LANDING, sx1 - STAIR_LANDING);
        // the floor at its foot and along the passage
        self.flat(sx0, sz0, sx1, sz1, LINO, "concrete", 3.0);
        self.flat(px0, sz1, px1, CORRIDORS[0][0], LINO, "lino", 1.5);
        // the flights: up from the back on the north side, from the front on the south, and again
        let mut h = STAND;
        let mut tops = Vec::new();
        for (f, &n) in STAIR_RISERS.iter().enumerate() {
            let north = f % 2 == 0;
            let (za, zb) = if north { (w1, sz1) } else { (sz0, w0) };
            let (from, to) = if north { (back, front) } else { (front, back) };
            let d = (to - from) / (n - 1) as f32;
            for i in 1..n {
                let top = h + i as f32 * STAIR_RISE;
                let (xa, xb) = (from + (i - 1) as f32 * d, from + i as f32 * d);
                self.bx(
                    xa.min(xb),
                    top - TREAD,
                    za,
                    xa.max(xb),
                    top,
                    zb,
                    "concrete",
                    3.0,
                );
            }
            h += n as f32 * STAIR_RISE;
            // (the landing it arrives on, the whole shaft's width: at the roof's height the top one)
            let (lx0, lx1) = if north { (sx0, front) } else { (back, sx1) };
            self.bx(lx0, h - TREAD, sz0, lx1, h, sz1, "concrete", 3.0);
            // (a light under it)
            if h < ROOF - 0.5 {
                self.strip(
                    (lx0 + lx1) / 2.0,
                    h - TREAD,
                    (sz0 + sz1) / 2.0,
                    false,
                    1.4,
                    "#eef6ff",
                    STEADY,
                );
            }
            tops.push(h);
        }
        // the wall down the middle between the flights, up past the roof as the top's rail (over the
        // roof short of the rail's end, so no two faces lie in one place)
        self.bx(front, STAND, w0, back, ROOF, w1, wall, 3.0);
        self.bx(front, ROOF, w0, back - 0.1, ROOF + 1.0, w1, wall, 3.0);
        // the rail where the top landing looks down over the north flights, across the wall's end
        self.bx(back - 0.1, ROOF, w0, back, ROOF + 1.0, sz1, "steel", 3.0);
        // "ROOF" over the passage from the corridor
        self.c.signs.push(Sign {
            x: (px0 + px1) / 2.0,
            y: STAIR_PASSAGE[2] + 0.35,
            z: CORRIDORS[0][0] + 0.02,
            nx: 0.0,
            nz: 1.0,
            w: 1.0,
            h: 0.3,
            text: "ROOF".into(),
            color: "#d8ffe8".into(),
            state: "lit".into(),
            ch: STEADY,
            sub: String::new(),
            screen: None,
        });
        // the house over it on the roof, its doorway in its north face to the roof beside the pad
        let [hx0, hz0, hx1, hz1, hh] = STAIR_HOUSE;
        let [dx0, dx1, dtop] = STAIR_DOOR;
        let t = 0.2;
        let top = ROOF + hh;
        // (each corner one wall's: the south wall from the west wall's inside face)
        self.bx(hx0, ROOF, hz0, hx0 + t, top, hz1, wall, 3.0);
        self.bx(hx0 + t, ROOF, hz0, hx1, top, hz0 + t, wall, 3.0);
        self.bx(
            hx1 - (hx1 - sx1),
            ROOF,
            hz0 + t,
            hx1,
            top,
            hz1 - t,
            wall,
            3.0,
        );
        self.bx(hx0 + t, ROOF, hz1 - t, dx0, top, hz1, wall, 3.0);
        self.bx(dx1, ROOF, hz1 - t, hx1, top, hz1, wall, 3.0);
        self.bx(dx0, ROOF + dtop, hz1 - t, dx1, top, hz1, wall, 3.0);
        self.bx(hx0, top, hz0, hx1, top + 0.2, hz1, "concrete", 3.0);
        self.strip(
            (hx0 + hx1) / 2.0,
            top,
            (sz0 + sz1) / 2.0,
            true,
            2.0,
            "#eef6ff",
            STEADY,
        );
        self.e_quad(
            STEADY,
            [(dx0 + dx1) / 2.0, ROOF + dtop + 0.2, hz1 + 0.015],
            [0.4, 0.0, 0.0],
            [0.0, 0.06, 0.0],
            "#d8ffe8",
        );
        // the way up, a walker's feet at each turn
        let (zn, zs) = ((w1 + sz1) / 2.0, (sz0 + w0) / 2.0);
        let (xb, xf) = ((back + sx1) / 2.0, (sx0 + front) / 2.0);
        let xp = (px0 + px1) / 2.0;
        vec![
            Vec3::new(xp, STAND, CORRIDORS[0][0] + 0.9),
            Vec3::new(xp, STAND, sz1 + 0.5),
            Vec3::new(xb, STAND, zn),
            Vec3::new(xf, tops[0], zn),
            Vec3::new(xf, tops[0], zs),
            Vec3::new(xb, tops[1], zs),
            Vec3::new(xb, tops[1], zn),
            Vec3::new(xf, tops[2], zn),
            Vec3::new(xf, tops[2], zs),
            Vec3::new(xb, tops[3], zs),
            Vec3::new((dx0 + dx1) / 2.0, ROOF, (sz1 + hz1) / 2.0),
            Vec3::new((dx0 + dx1) / 2.0, ROOF, hz1 + 1.2),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether a body standing at `feet` (the game's capsule: 0.3 m round, 1.8 m tall) would
    /// meet the box `b` (x0, y0, z0, x1, y1, z1), lifted 5 cm as the game makes it.
    fn meets(feet: [f32; 3], b: &[f32; 6]) -> bool {
        let r = 0.3;
        let (y0, y1) = (feet[1] + 0.05, feet[1] + 1.85);
        feet[0] + r > b[0]
            && feet[0] - r < b[3]
            && y1 > b[1]
            && y0 < b[4]
            && feet[2] + r > b[2]
            && feet[2] - r < b[5]
    }

    #[test]
    fn what_the_hospital_is_made_of() {
        // the building alone (no lots to pave), on an empty city
        let mut g = Gen {
            r: Rng(1),
            c: City {
                emis: vec![Glow::default(); CHANNELS],
                halos: vec![Halos::default(); CHANNELS],
                ..City::default()
            },
            windows: 0,
            gas: false,
            mech: false,
            tvs: 0,
            park: None,
            insides: true,
            last: false,
            owner: None,
        };
        g.hospital(Vec::new());
        let c = &g.c;
        let kind = |k: &str| {
            c.parts
                .iter()
                .filter(|p| {
                    matches!(
                        (k, p),
                        ("box", Part::Box { .. })
                            | ("quad", Part::Quad { .. })
                            | ("cyl", Part::Cyl { .. })
                            | ("cone", Part::Cone { .. })
                    )
                })
                .count()
        };
        let tris: usize = c.emis.iter().map(|e| e.w.len() / 3).sum();
        let halos: usize = c.halos.iter().map(|h| h.s.len()).sum();
        eprintln!(
            "HOSPITAL MADE OF: {} parts ({} boxes, {} quads, {} cylinders, {} cones), {} lights \
             ({} buzzing), {} glowing triangles, {} halos, {} signs; the city's random numbers \
             untouched: {}",
            c.parts.len(),
            kind("box"),
            kind("quad"),
            kind("cyl"),
            kind("cone"),
            c.lights.len(),
            c.lights.iter().filter(|l| l.ch == BUZZ).count(),
            tris,
            halos,
            c.signs.len(),
            g.r.0 == 1
        );
        assert_eq!(g.r.0, 1, "it drew from the town's random numbers");
        // (its name and "EMERGENCY"; the lift's "ROOF" and the pits room's "RACE PITS", D-136's
        // addition)
        assert_eq!(c.signs.len(), 4);
    }

    #[test]
    fn the_hospital_stands_in_the_north_district_with_room_to_start_again() {
        let page = include_str!("../../web/index.html");
        for seed in [1987, 7, 1, 2, 3, 42, 777, 2024] {
            let c = generate(seed);
            let h = c.hospital.as_ref().expect("a hospital");
            // the lots it stood on downtown cover the ground it was given, a plaza now (D-140), and
            // nothing else of the town stands there
            let covered = |x: f32, z: f32| {
                h.ground
                    .iter()
                    .any(|r| x >= r[0] && x <= r[2] && z >= r[1] && z <= r[3])
            };
            for (x, z) in [
                (HOSPITAL[0], HOSPITAL[1]),
                (HOSPITAL[2], HOSPITAL[1]),
                (HOSPITAL[0], HOSPITAL[3]),
                (HOSPITAL[2], HOSPITAL[3]),
            ] {
                assert!(covered(x, z), "seed {seed}: ({x}, {z}) is not its ground");
            }
            let on_it = |p: Vec3| covered(p.x, p.z);
            assert!(c.cars.iter().all(|k| !on_it(k.at)), "seed {seed}: a car");
            assert!(c.wrecks.iter().all(|w| !on_it(w.0)), "seed {seed}: a wreck");
            assert!(c.crates.iter().all(|k| !on_it(*k)), "seed {seed}: a crate");
            assert!(
                c.parked.iter().all(|p| !on_it(p.at)),
                "seed {seed}: a car parked"
            );
            // every place to start again is in the lobby, a body's width from the next, and
            // meets nothing solid
            let boxes: Vec<[f32; 6]> = c
                .parts
                .iter()
                .filter_map(|p| match p {
                    Part::Box { b, .. } => Some(*b),
                    Part::Cyl { x, y, z, r, h, .. } => {
                        Some([x - r, *y, z - r, x + r, y + h, z + r])
                    }
                    _ => None,
                })
                .collect();
            let [lx0, lz0, lx1, lz1] = h.lobby;
            assert_eq!(h.spawns.len(), ROWS.len() * (2 * PER_ROW as usize + 1));
            for (i, s) in h.spawns.iter().enumerate() {
                assert!(
                    s[0] > lx0 + 0.3 && s[0] < lx1 - 0.3 && s[2] > lz0 + 0.3 && s[2] < lz1 - 0.3,
                    "seed {seed}: {s:?} is not in the lobby"
                );
                for b in &boxes {
                    assert!(!meets(*s, b), "seed {seed}: {s:?} meets {b:?}");
                }
                for t in &h.spawns[i + 1..] {
                    assert!((Vec3::from(*s) - Vec3::from(*t)).length() >= PITCH - 0.001);
                }
            }
            // the nearest is just inside the doors, the doors in the north district (D-140), east of
            // where players start by the fountain across its forecourt; and the ground it stood on
            // downtown the car lot's already, or not
            let first = Vec3::from(h.spawns[0]);
            let doors = Vec3::from(h.doors);
            let start = Vec3::from(c.start);
            assert!((first - doors).with_y(0.0).length() < 1.5);
            let from_start = (doors - start).with_y(0.0);
            let car_lots = &c.lot.as_ref().expect("the car lot").ground;
            let lots_too = h.ground.iter().filter(|r| !car_lots.contains(r)).count();
            if seed == 1987 || seed == 7 {
                eprintln!(
                    "HOSPITAL: seed {seed}: doors at ({:.1}, {:.1}), {:.1} m from the start; {} places to start again, the first ({:.1}, {:.1}); {} lots of ground, {lots_too} of them not the car lot's",
                    doors.x,
                    doors.z,
                    from_start.length(),
                    h.spawns.len(),
                    first.x,
                    first.z,
                    h.ground.len()
                );
            }
            assert!(from_start.x > 0.0 && from_start.length() < 40.0);
            assert!(
                doors.z > c.half && doors.z < c.half + HW_VERGE,
                "not in the north district"
            );
            // its pad painted on its roof (D-140's addition): nothing over the pad within the pad,
            // nor within a rotor's reach (its disc 4.25 m round, 2.59 m up, `vehicles/heli.toml`)
            // of a helicopter on its middle
            assert!(h.pad[1] >= ROOF && PAD_HALF > 4.5);
            let [px, py, pz] = h.pad;
            for b in &boxes {
                let near =
                    |r: f32| b[3] > px - r && b[0] < px + r && b[5] > pz - r && b[2] < pz + r;
                if b[4] > py + 0.05 {
                    assert!(!near(PAD_HALF), "seed {seed}: {b:?} on the pad");
                }
                if b[4] > py + 2.0 {
                    assert!(!near(4.25 + 1.0), "seed {seed}: {b:?} in the rotor's reach");
                }
            }
            // the page knows every colour it is drawn in
            let named: Vec<&str> = c
                .parts
                .iter()
                .filter_map(|p| match p {
                    Part::Box { s, .. }
                    | Part::Quad { s, .. }
                    | Part::Cyl { s, .. }
                    | Part::Cone { s, .. } => Some(s.as_str()),
                    _ => None,
                })
                .collect();
            for s in ["hospital", "lino", "guide"] {
                assert!(named.contains(&s));
                assert!(
                    page.contains(&format!("defSlot('{s}'")),
                    "the page has no {s}"
                );
            }
        }
    }
}
