//! The court house (D-146; the owner asked for a court house on main street where you walk in to
//! read and change the game's rules and settings, those that take hold without a restart, and on
//! 2026-11-10: "so the sun switch should get moved to the court house (include a window or
//! sunroof nearby to see)").
//!
//! - **Where**: on the plot D-140 kept for it downtown (`north::COURT_HOUSE`), the auto shop's old
//!   half of the block west across the street you started in, its front to that street (east).
//! - **The building**: a civic hall in the town's retro-future look, raised on a stone podium four
//!   steps up from the pavement, a portico of six columns under a deep flat canopy whose edge
//!   carries a cyan line of neon, the sign `COURT HOUSE` lit on the fascia over it; behind the
//!   columns a glass front, floor to near the ceiling, with three open doorways (the middle one
//!   wider). Tall narrow windows down both sides; a flat roof with a fascia round it.
//! - **Inside**: one hall 33 by 19 m and 7 m high, lit from strips under its ceiling; in its middle
//!   a sunroof 12 by 8 m of clear glass, and under it the sun switch (`play::sun`), its face to the
//!   doors, so whoever throws it looks up and sees the sky change. Eight kiosks along the side
//!   walls, four a side, each under a lit board naming its part of the rules (`KIOSKS`): E on one
//!   opens that part's settings, read live from the server and changed there by anyone standing at
//!   it (`play::court`, D-146's addition). At the back, the bench under `THE RULES` in neon.
//! - **Made last**: its parts are the last of the places made last (`City::court_parts`, after the
//!   corner building's in `City::last_parts`) and the game makes them solid at the very end of the
//!   first step, after the works yard's machines (`Game::make_court`), so every body made before is
//!   made as it was. The sun switch's own solid keeps its turn in the first step (`make_sun_switch`).
//!
//! Nothing here draws from the town's random numbers.

use super::*;

/// The hall's outer walls (x0, z0, x1, z1): its front, to the street you started in, at x1.
pub const COURT: [f32; 4] = [-100.0, -25.0, -66.0, -5.0];
/// The walls' thickness.
const W: f32 = 0.5;
/// The block's top, the steps' rise and tread, how many: the hall's floor (the podium's top).
const G: f32 = KERB_HEIGHT;
const RISE: f32 = 0.15;
const TREAD: f32 = 0.45;
const STEPS: usize = 4;
pub const FLOOR: f32 = G + RISE * STEPS as f32;
/// A floor drawn a little over its slab.
const FLOOR_UP: f32 = 0.022;
/// The ceiling (the roof slab's underside) and the roof's top; the fascia's height over the roof.
const CEIL: f32 = FLOOR + 7.0;
const ROOF: f32 = CEIL + 0.45;
const FASCIA: f32 = 1.1;
/// The podium the hall stands on (x0, z0, x1, z1): out to the portico's front; the steps run on
/// east of it the hall's whole width.
const PODIUM: [f32; 4] = [-100.5, -25.5, -60.0, -4.5];
/// The roof's edge: over the portico and its top step.
const ROOF_EDGE: [f32; 4] = [-100.5, -25.5, -59.6, -4.5];
/// The portico's columns: their line (x), radius and places (z).
const COLUMN_X: f32 = -60.85;
const COLUMN_R: f32 = 0.42;
const COLUMNS: [f32; 6] = [-24.0, -21.0, -18.0, -12.0, -9.0, -6.0];
/// The sunroof in the roof (x0, z0, x1, z1), over the hall's middle.
pub const SKY: [f32; 4] = [-89.0, -19.0, -77.0, -11.0];
/// The glass front's panes and its doorways (z0, z1 each); a pane's sill and head over the floor,
/// a doorway's height (its lintel over it, then glass to the panes' head).
const PANES: [[f32; 2]; 4] = [[-24.0, -22.0], [-18.6, -17.2], [-12.8, -11.4], [-8.0, -6.0]];
const DOORS: [[f32; 2]; 3] = [[-21.4, -19.2], [-16.5, -13.5], [-10.8, -8.6]];
const SILL: f32 = 0.3;
const HEAD: f32 = 6.3;
const DOOR_HIGH: f32 = 3.0;
const LINTEL: f32 = 0.3;
/// The side walls' tall windows: their middles along x, their width, sill and head over the floor.
const WINDOWS: [f32; 7] = [-97.5, -92.5, -87.5, -83.0, -78.5, -73.5, -68.5];
const WINDOW_WIDE: f32 = 1.4;
const WINDOW_SILL: f32 = 1.0;
const WINDOW_HEAD: f32 = 6.0;
/// The kiosks along each side wall (x), how far from the wall they stand, and the boards over them.
const KIOSK_X: [f32; 4] = [-95.0, -90.0, -76.0, -71.0];
const KIOSK_OFF: f32 = 0.9;
const BOARD_UP: f32 = 2.7;
const BOARD: [f32; 2] = [2.2, 0.55];
/// Where the sun switch stands under the sunroof (x, z), its face to the doors (+x).
pub const SWITCH: [f32; 2] = [-83.0, -15.0];
/// The bench at the back (x0, z0, x1, z1) and its height.
const BENCH: [f32; 4] = [-98.6, -19.0, -96.8, -11.0];
const BENCH_HIGH: f32 = 1.15;

/// The kiosks, the south wall's four from the back then the north wall's: each one's board, its
/// second line, and the part of the world's settings it shows (a group of `play::settings::SPECS`).
pub const KIOSKS: [(&str, &str, &str); 8] = [
    ("ZOMBIES", "THE HORDE · E", "Horde"),
    ("HEARING", "WHAT THEY HEAR · E", "Hearing"),
    ("SPIDERS", "THE SPIDER · E", "Spider"),
    ("PLAYERS", "ON FOOT · E", "Players"),
    ("HANDS & WAND", "WHAT YOU HOLD · E", "Hands and the wand"),
    ("VEHICLES", "ON THE ROAD · E", "Vehicles"),
    ("RULES", "GUNS · BLASTS · E", "Rules"),
    ("THE WORLD", "NIGHT · SUN · GORE · E", "World"),
];

/// A kiosk in the hall: its screen's middle (as the terminals', D-36), the way it faces (+1: +z,
/// -1: -z), and which of `KIOSKS` it is.
#[derive(Clone, Debug)]
pub struct Kiosk {
    pub screen: [f32; 3],
    #[cfg_attr(not(test), allow(dead_code))]
    pub face: f32,
    pub n: usize,
}

/// The court house as the game uses it (the tests read the rest).
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct Court {
    pub kiosks: Vec<Kiosk>,
    /// The sun switch's foot (on the hall's floor) and the way its face looks.
    pub switch: Vec3,
    pub face: Vec3,
    /// The sunroof (x0, z0, x1, z1) and the hall's floor.
    pub sky: [f32; 4],
    pub floor: f32,
    /// The hall inside its walls (x0, z0, x1, z1).
    pub hall: [f32; 4],
    /// The doorways' middles at the front's floor.
    pub doors: Vec<Vec3>,
}

impl Court {
    /// Set down with its block on `site` (D-180's stage 4).
    pub fn moved(&mut self, site: sites::Site) {
        for k in self.kiosks.iter_mut() {
            k.screen = site.at(k.screen);
            k.face = site.yaw(k.face);
        }
        self.switch = site.point(self.switch);
        self.face = site.way(self.face);
        self.sky = site.rect(self.sky);
        self.hall = site.rect(self.hall);
        for d in self.doors.iter_mut() {
            *d = site.point(*d);
        }
    }
}

impl Gen {
    /// The court house (see the module's note).
    pub(super) fn court_house(&mut self) {
        let [x0, z0, x1, z1] = COURT;
        let (ix0, iz0, ix1, iz1) = (x0 + W, z0 + W, x1 - W, z1 - W);
        // ---- the podium and its steps up from the pavement, the hall's whole width
        let [px0, pz0, px1, pz1] = PODIUM;
        self.bx(px0, G, pz0, px1, FLOOR, pz1, "marble", 3.0);
        for i in 0..STEPS {
            let top = FLOOR - i as f32 * RISE;
            let (a, b) = (px1 + i as f32 * TREAD, px1 + (i + 1) as f32 * TREAD);
            self.bx(a, G, pz0, b, top, pz1, "marble", 3.0);
        }
        // (the podium, the steps and the hall on them one room, its three doorways reached from
        // the street up the steps, for the hills to meet the street with, D-186's addition)
        let foot = px1 + STEPS as f32 * TREAD;
        self.room(
            [px0, pz0, foot, pz1],
            FLOOR,
            DOORS
                .iter()
                .map(|d| {
                    hills::Doorway::new(
                        Vec3::new(x1, FLOOR, (d[0] + d[1]) / 2.0),
                        Vec3::X,
                        d[1] - d[0],
                        foot - x1,
                    )
                })
                .collect(),
        );
        // the floors drawn: the hall's terrazzo, the portico's stone
        self.flat(ix0, iz0, ix1, iz1, FLOOR + FLOOR_UP, "terrazzo", 2.0);
        self.flat(x1, pz0, px1, pz1, FLOOR + FLOOR_UP, "marble", 3.0);
        // ---- the walls: the sides along x, the back and the front along z between them (D-94)
        let side: Vec<([f32; 4], bool)> = WINDOWS
            .iter()
            .map(|&m| {
                (
                    [
                        m - WINDOW_WIDE / 2.0,
                        m + WINDOW_WIDE / 2.0,
                        FLOOR + WINDOW_SILL,
                        FLOOR + WINDOW_HEAD,
                    ],
                    false,
                )
            })
            .collect();
        self.wall(true, [x0, x1], [z0, z0 + W], [FLOOR, CEIL], &side, "marble");
        self.wall(true, [x0, x1], [z1 - W, z1], [FLOOR, CEIL], &side, "marble");
        for (h, _) in &side {
            for zm in [z0 + W / 2.0, z1 - W / 2.0] {
                self.bx(
                    h[0],
                    h[2],
                    zm - 0.03,
                    h[1],
                    h[3],
                    zm + 0.03,
                    dealer::CLEAR_GLASS,
                    3.0,
                );
            }
        }
        self.wall(
            false,
            [iz0, iz1],
            [x0, x0 + W],
            [FLOOR, CEIL],
            &[],
            "marble",
        );
        // the glass front: its panes, its doorways (a lintel over each, glass over that)
        let mut front: Vec<([f32; 4], bool)> = PANES
            .iter()
            .map(|p| ([p[0], p[1], FLOOR + SILL, FLOOR + HEAD], false))
            .collect();
        front.extend(
            DOORS
                .iter()
                .map(|d| ([d[0], d[1], FLOOR, FLOOR + HEAD], false)),
        );
        self.wall(
            false,
            [iz0, iz1],
            [x1 - W, x1],
            [FLOOR, CEIL],
            &front,
            "marble",
        );
        let xm = x1 - W / 2.0;
        for p in PANES {
            self.bx(
                xm - 0.03,
                FLOOR + SILL,
                p[0],
                xm + 0.03,
                FLOOR + HEAD,
                p[1],
                dealer::CLEAR_GLASS,
                3.0,
            );
        }
        for d in DOORS {
            let lintel = FLOOR + DOOR_HIGH;
            self.bx(
                x1 - W,
                lintel,
                d[0],
                x1,
                lintel + LINTEL,
                d[1],
                "steel",
                3.0,
            );
            self.bx(
                xm - 0.03,
                lintel + LINTEL,
                d[0],
                xm + 0.03,
                FLOOR + HEAD,
                d[1],
                dealer::CLEAR_GLASS,
                3.0,
            );
        }
        // ---- the portico's columns under the canopy
        for z in COLUMNS {
            self.cyl(
                COLUMN_X,
                FLOOR,
                z,
                COLUMN_R,
                CEIL - FLOOR,
                16,
                "marble",
                true,
            );
        }
        // ---- the roof slab round the sunroof, its glass and its frame's bars, the fascia
        let [rx0, rz0, rx1, rz1] = ROOF_EDGE;
        let [sx0, sz0, sx1, sz1] = SKY;
        self.bx(rx0, CEIL, rz0, sx0, ROOF, rz1, "ceiling", 3.0);
        self.bx(sx1, CEIL, rz0, rx1, ROOF, rz1, "ceiling", 3.0);
        self.bx(sx0, CEIL, rz0, sx1, ROOF, sz0, "ceiling", 3.0);
        self.bx(sx0, CEIL, sz1, sx1, ROOF, rz1, "ceiling", 3.0);
        let pane = CEIL + 0.2;
        self.bx(
            sx0,
            pane,
            sz0,
            sx1,
            pane + 0.06,
            sz1,
            dealer::CLEAR_GLASS,
            3.0,
        );
        // (two bars across it, in thirds, so the switch under its middle looks up at clear glass)
        let third = (sx1 - sx0) / 3.0;
        for x in [sx0 + third, sx1 - third] {
            self.bx(
                x - 0.06,
                pane + 0.06,
                sz0,
                x + 0.06,
                pane + 0.2,
                sz1,
                "steel",
                3.0,
            );
        }
        // the roof's top drawn, inside the fascia
        let t = 0.4;
        let up = ROOF + FLOOR_UP;
        self.flat(rx0 + t, rz0 + t, sx0, rz1 - t, up, "roof", 3.0);
        self.flat(sx1, rz0 + t, rx1 - t, rz1 - t, up, "roof", 3.0);
        self.flat(sx0, rz0 + t, sx1, sz0, up, "roof", 3.0);
        self.flat(sx0, sz1, sx1, rz1 - t, up, "roof", 3.0);
        let f = ROOF + FASCIA;
        // (its front dark, so the sign's neon reads on it)
        self.bx(rx1 - t, ROOF, rz0, rx1, f, rz1, "metal", 3.0);
        self.bx(rx0, ROOF, rz0, rx0 + t, f, rz1, "marble", 3.0);
        self.bx(rx0 + t, ROOF, rz0, rx1 - t, f, rz0 + t, "marble", 3.0);
        self.bx(rx0 + t, ROOF, rz1 - t, rx1 - t, f, rz1, "marble", 3.0);
        // ---- its look at night: the neon line along the canopy's edge and over the fascia, the
        // sign, the lamps under the canopy
        let zc = (rz0 + rz1) / 2.0;
        let half = (rz1 - rz0) / 2.0 - 0.2;
        self.e_quad(
            STEADY,
            [rx1 + 0.02, CEIL + 0.1, zc],
            [0.0, 0.0, half],
            [0.0, 0.035, 0.0],
            "#3fe8ff",
        );
        self.e_quad(
            STEADY,
            [rx1 + 0.02, f - 0.12, zc],
            [0.0, 0.0, half],
            [0.0, 0.025, 0.0],
            "#ff4fd8",
        );
        self.named(
            rx1 + 0.3,
            ROOF + FASCIA / 2.0,
            zc,
            1.0,
            0.0,
            9.0,
            0.85,
            "COURT HOUSE",
            "#3fe0ff",
        );
        for z in [-21.0, -15.0, -9.0] {
            self.ceiling_light(-63.2, CEIL, z, false, 2.0, "#fff0d8", 0.8, 11.0);
        }
        // ---- inside: the strips under the ceiling, either side of the sunroof
        // (in from the side walls, so the pale stone by the kiosks is not lit near white at night,
        // D-146's addition)
        for x in [-95.0, -71.0] {
            for z in [-18.0, -12.0] {
                self.ceiling_light(x, CEIL, z, true, 3.0, "#eef4ff", 0.6, 13.0);
            }
        }
        // ---- the bench at the back, under its neon
        let [bx0, bz0, bx1, bz1] = BENCH;
        self.bx(
            bx0,
            FLOOR,
            bz0,
            bx1,
            FLOOR + BENCH_HIGH,
            bz1,
            "counter",
            3.0,
        );
        self.named(
            ix0 + 0.3,
            FLOOR + 4.3,
            (bz0 + bz1) / 2.0,
            1.0,
            0.0,
            6.0,
            0.9,
            "THE RULES",
            "#ffb020",
        );
        // ---- the kiosks, each under its board
        let mut kiosks = Vec::new();
        for (n, (title, sub, _)) in KIOSKS.iter().enumerate() {
            let (wall_z, face) = if n < 4 { (iz0, 1.0) } else { (iz1, -1.0) };
            let kx = KIOSK_X[n % 4];
            let kz = wall_z + face * KIOSK_OFF;
            let screen = self.court_kiosk(kx, kz, face);
            self.c.signs.push(Sign {
                x: kx,
                y: FLOOR + BOARD_UP,
                z: wall_z + face * 0.01,
                nx: 0.0,
                nz: face,
                w: BOARD[0],
                h: BOARD[1],
                text: (*title).into(),
                color: "#4fc8ff".into(),
                state: "board".into(),
                ch: STEADY,
                sub: (*sub).into(),
                screen: None,
            });
            kiosks.push(Kiosk { screen, face, n });
        }
        self.c.court = Some(Court {
            kiosks,
            switch: Vec3::new(SWITCH[0], FLOOR, SWITCH[1]),
            face: Vec3::X,
            sky: SKY,
            floor: FLOOR,
            hall: [ix0, iz0, ix1, iz1],
            doors: DOORS
                .iter()
                .map(|d| Vec3::new(x1, FLOOR, (d[0] + d[1]) / 2.0))
                .collect(),
        });
    }

    /// A kiosk at (x, z) facing +z (`face` 1) or -z (-1), drawn as the dealership's terminal (a
    /// post, a sloped head, a lit screen) on the hall's floor: its screen's middle.
    fn court_kiosk(&mut self, kx: f32, kz: f32, face: f32) -> [f32; 3] {
        self.bx(
            kx - 0.22,
            FLOOR,
            kz - 0.16,
            kx + 0.22,
            FLOOR + 0.85,
            kz + 0.16,
            "metal",
            3.0,
        );
        let turn = if face > 0.0 {
            Quat::from_rotation_y(std::f32::consts::PI)
        } else {
            Quat::IDENTITY
        };
        let tilt = turn * Quat::from_rotation_x(0.35);
        let head = Vec3::new(kx, FLOOR + 1.07, kz);
        self.rbox(head, [0.34, 0.24, 0.06], tilt, "metal");
        let up = tilt * Vec3::Y;
        let out = tilt * Vec3::NEG_Z;
        let c = head + out * 0.07;
        self.e_quad(
            STEADY,
            c.into(),
            [-0.29 * face, 0.0, 0.0],
            (up * 0.2).into(),
            "#4fc8ff",
        );
        self.light(
            kx,
            FLOOR + 1.15,
            kz + face * 0.6,
            "#5fd0ff",
            0.3,
            3.0,
            STEADY,
            Lo {
                halo: Some(0.7),
                ..Lo::default()
            },
        );
        head.into()
    }
}
