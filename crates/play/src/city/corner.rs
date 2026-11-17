//! The corner building (D-131; the owner, 2026-11-07: "in the place of the old lot should be a new
//! bldg: corner store and restaurant on first floor, small apts upstairs, walk out roof on top").
//!
//! - **Where**: on the middle block's south half, where the car lot stood until D-128, on the
//!   corner of the street you start in and the cross street behind you: 30 m along the cross
//!   street and 14 m deep, a metre in from the block's edges as the town's buildings stand. The
//!   block's north half stays open paving, the open spot play's tests build on at (−15, 10) its
//!   forecourt, 25 m off its back; the hospital stands at the block's north-east as it did.
//! - **The ground floor**: the corner store on the corner, its door on the street you start in and
//!   windows on both streets, shelves of goods (`things/shelf.toml`), a till by the door and the
//!   fridges' lit fronts along its back; the restaurant beside it on the cross street, its door
//!   between two windows, a counter across its back under a lit menu, tables and chairs
//!   (`things/table.toml`, `things/chair.toml`). Behind them the back rooms, shut, as D-37's shops
//!   have them. Each entered from its street, its name in neon over its windows.
//! - **The stair**: its own door on the building's east side, to the open paving; a stair hall
//!   at the building's east end, two flights a storey, 0.18 m risers on 0.28 m treads (the steps
//!   play's footing test climbs), with a landing at each floor and halfway, up to the roof.
//! - **The flats**: two floors of four, off a corridor from the stair's landing: each a door, a
//!   bedroom behind a partition with its own doorway, a bed, a table and two chairs and a sofa
//!   (`things/bed.toml`, `things/sofa.toml`), windows to the street, a light (two long dark).
//! - **The roof**: a walk-out roof, reached by the stair, a parapet 1.1 m high round it, the
//!   stair's head standing on it with its door to the roof, two benches and the plant's box on it.
//! - **Made last**: its parts are among the town's last (`City::last_parts`, with the dealership's)
//!   and its furniture things among the town's things before the places made last (as the
//!   billboard's, D-126); the game makes them all at the first step after everything else
//!   (`Game::make_last`), so every body made before them is made as it was. Its windows are the
//!   town's dark glass, static as every building's is (none in the town breaks yet), and its
//!   doors are open doorways, as the shops' are.
//!
//! Nothing here draws from the town's random numbers.

use super::*;

/// The building's outer walls (x0, z0, x1, z1).
pub const CORNER: [f32; 4] = [-29.0, -29.0, 1.0, -15.0];
/// The outer walls' and the partitions' thickness.
const W: f32 = 0.4;
const T: f32 = 0.15;
/// The floors' heights (the slab's top): the ground (the block's top), the first and second floors,
/// the roof; each slab 0.3 m thick under its floor. A floor drawn 2 cm over its slab.
pub(super) const F: [f32; 4] = [KERB_HEIGHT, 3.75, 6.99, 10.23];
const SLAB: f32 = 0.3;
const FLOOR_UP: f32 = 0.022;
/// The stair hall (x0, z0, x1, z1) inside the walls at the building's east end: its two lanes
/// either side of a divider (x of the divider's sides), the floor landing at its north end from
/// `LANDING` on, the flights from `FLIGHT` to there, the half landing south of `FLIGHT`.
const HALL: [f32; 4] = [-4.45, -28.6, 0.6, -20.8];
const DIVIDER: [f32; 2] = [-2.025, -1.825];
const LANDING: f32 = -23.4;
const FLIGHT: f32 = -26.2;
const TREAD: f32 = 0.28;
const STEPS: usize = 20;
/// The corridor upstairs (z0, z1), from the hall's west wall to the building's west wall.
const CORRIDOR: [f32; 2] = [-23.3, -21.5];
/// The parapet's height and thickness; the stair's head's height over the roof.
const PARAPET: [f32; 2] = [1.1, 0.25];
const HEAD: f32 = 2.8;
/// The ground floor's back wall (z) behind the store and the restaurant, and the wall between them
/// (x).
const BACK: f32 = -19.0;
const BETWEEN: f32 = -16.0;

/// The flats upstairs, each (x0, x1) and which side of the corridor (south: true): its door's
/// middle along the corridor, its bedroom's side (the low x: true) and whether its light works.
const FLATS: [(f32, f32, bool, bool); 4] = [
    (-28.6, -16.675, true, true),
    (-16.525, -4.6, true, false),
    (-28.6, -13.9, false, true),
    (-13.75, 0.6, false, false),
];

impl Gen {
    /// The corner building's parts (see the module's note).
    pub(super) fn corner_building(&mut self) {
        let [x0, z0, x1, z1] = CORNER;
        let (ix0, iz0, ix1, iz1) = (x0 + W, z0 + W, x1 - W, z1 - W);
        // ---- the outer walls, a storey at a time (the walls along z between the two along x, as
        // the auto shop's: over the corners their faces fought, D-94)
        for k in 0..3 {
            let (y0, y1) = (F[k], F[k + 1]);
            let (south, west, east, north) = self.corner_holes(k);
            self.wall(true, [x0, x1], [z0, z0 + W], [y0, y1], &south, "brick");
            self.wall(true, [x0, x1], [z1 - W, z1], [y0, y1], &north, "brick");
            self.wall(false, [iz0, iz1], [x0, x0 + W], [y0, y1], &west, "brick");
            self.wall(false, [iz0, iz1], [x1 - W, x1], [y0, y1], &east, "brick");
            // (a band round each floor's edge, the brick's trim)
            if k > 0 {
                self.bx(
                    x0 - 0.06,
                    y0 - 0.2,
                    z0 - 0.06,
                    x1 + 0.06,
                    y0 + 0.05,
                    z0,
                    "trim2",
                    3.0,
                );
                self.bx(
                    x0 - 0.06,
                    y0 - 0.2,
                    z1,
                    x1 + 0.06,
                    y0 + 0.05,
                    z1 + 0.06,
                    "trim2",
                    3.0,
                );
            }
        }
        // ---- the floors' slabs, open over the stair's flights and half landing, their floors
        // drawn on them; the roof's slab the same, its top drawn as a roof
        let well = [HALL[0], HALL[1], HALL[2], LANDING];
        for k in 1..4 {
            let (lo, hi) = (F[k] - SLAB, F[k]);
            // (round the well: west of the hall's west wall, which runs up through them; over the
            // hall's landing and north of it; and the wall's line north of the hall)
            self.bx(ix0, lo, iz0, well[0] - T, hi, iz1, "ceiling", 3.0);
            self.bx(well[0], lo, well[3], ix1, hi, iz1, "ceiling", 3.0);
            self.bx(well[0] - T, lo, HALL[3], well[0], hi, iz1, "ceiling", 3.0);
            let up = F[k] + FLOOR_UP;
            if k < 3 {
                // the corridor's lino, the flats' boards, the landing's
                self.flat(ix0, iz0, well[0] - 0.15, iz1, up, "lino", 2.0);
                self.flat(well[0] - 0.15, well[3], ix1, iz1, up, "lino", 2.0);
            } else {
                self.flat(ix0, iz0, well[0] - 0.15, iz1, up, "roof", 3.0);
                self.flat(well[0] - 0.15, well[3], ix1, iz1, up, "roof", 3.0);
            }
        }
        // (its three doors, for the hills to meet the street with, D-186's addition: the store's
        // on the street you start in, the restaurant's on the cross street, the stair's east)
        let f0 = F[0];
        self.room(
            CORNER,
            f0,
            vec![
                hills::Doorway::new(Vec3::new(-10.0, f0, z0), -Vec3::Z, 1.6, 0.0),
                hills::Doorway::new(Vec3::new(x0, f0, -24.6), -Vec3::X, 1.6, 0.0),
                hills::Doorway::new(Vec3::new(x1, f0, -22.1), Vec3::X, 1.6, 0.0),
            ],
        );
        // (one walks in the store, the restaurant and the stair hall, south of the back wall; the
        // back rooms behind it are shut)
        if let Some(r) = self.c.rooms.last_mut() {
            r.open = Some([x0, z0, x1, BACK]);
        }
        // ---- the stair: two flights a storey and the half landing, from the ground to the roof
        self.corner_stair();
        // ---- the ground floor
        self.corner_ground();
        // ---- the flats
        for k in 1..3 {
            self.corner_flats(k);
        }
        // ---- the roof: the parapet round it, the stair's head
        self.corner_roof();
    }

    /// The holes in storey `k`'s outer walls: south, west, east, north (each `[a0, a1, y0, y1]`
    /// along the wall, and glazed or not).
    #[allow(clippy::type_complexity)]
    fn corner_holes(
        &self,
        k: usize,
    ) -> (
        Vec<([f32; 4], bool)>,
        Vec<([f32; 4], bool)>,
        Vec<([f32; 4], bool)>,
        Vec<([f32; 4], bool)>,
    ) {
        let f = F[k];
        let (mut s, mut w, mut e, mut n) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        if k == 0 {
            // the store's windows on both streets and its door on the street you start in; the
            // restaurant's door between its two windows on the cross street
            let (lo, hi) = (f + 0.45, f + 2.85);
            s.push(([-28.2, -22.8, lo, hi], true));
            s.push(([-21.8, -16.6, lo, hi], true));
            s.push(([-15.2, -11.4, lo, hi], true));
            s.push(([-10.8, -9.2, f, f + 2.4], false));
            s.push(([-8.6, -5.0, lo, hi], true));
            w.push(([-28.2, -26.0, lo, hi], true));
            w.push(([-25.4, -23.8, f, f + 2.4], false));
            w.push(([-23.0, -19.6, lo, hi], true));
            // the stair's door, to the open paving east
            e.push(([-22.9, -21.3, f, f + 2.4], false));
        } else {
            // each flat's windows: two to its street, the corner flats one more round the corner;
            // the stair hall's to the east
            let (lo, hi) = (f + 0.9, f + 2.3);
            for (a, b, south, _) in FLATS {
                let wins = [a + 1.4, a + 3.0, b - 4.0, b - 2.4];
                let list = if south { &mut s } else { &mut n };
                list.push(([wins[0], wins[1], lo, hi], true));
                list.push(([wins[2], wins[3], lo, hi], true));
            }
            w.push(([-27.4, -25.8, lo, hi], true));
            w.push(([-18.6, -17.0, lo, hi], true));
            e.push(([-19.2, -17.6, lo, hi], true));
            e.push(([-26.4, -25.0, lo, hi], true));
        }
        (s, w, e, n)
    }

    /// The stair hall's flights and landings, storey by storey, and its walls.
    fn corner_stair(&mut self) {
        let [hx0, hz0, hx1, _] = HALL;
        let east = [DIVIDER[1], hx1];
        let west = [hx0, DIVIDER[0]];
        for k in 0..3 {
            let (f, g) = (F[k], F[k + 1]);
            let rise = (g - f) / STEPS as f32;
            let half = STEPS / 2;
            // flight A, up from the floor landing going south in the east lane
            for i in 1..=half {
                let top = f + i as f32 * rise;
                let za = LANDING - i as f32 * TREAD;
                self.bx(
                    east[0],
                    (top - 0.35).max(f),
                    za,
                    east[1],
                    top,
                    za + TREAD,
                    "concrete",
                    3.0,
                );
            }
            // the half landing at the south end, across both lanes
            let mid = f + half as f32 * rise;
            self.bx(hx0, mid - 0.3, hz0, hx1, mid, FLIGHT, "concrete", 3.0);
            // flight B, up from it going north in the west lane to the next floor's landing
            for j in 1..=half {
                let top = mid + j as f32 * rise;
                let za = FLIGHT + (j - 1) as f32 * TREAD;
                self.bx(
                    west[0],
                    top - 0.35,
                    za,
                    west[1],
                    top,
                    za + TREAD,
                    "concrete",
                    3.0,
                );
            }
            // a light over the landing
            self.ceiling_light(
                (hx0 + hx1) / 2.0,
                g - SLAB,
                (LANDING + HALL[3]) / 2.0,
                true,
                1.2,
                "#eef4ff",
                0.55,
                8.0,
            );
        }
        // the divider between the flights, the ground to the roof
        self.bx(
            DIVIDER[0], F[0], FLIGHT, DIVIDER[1], F[3], LANDING, "shopwall", 3.0,
        );
        // the hall's west wall, storey by storey through the slabs (they stop at its face), a
        // doorway from each floor's landing to its corridor; its north wall, under each slab
        for k in 0..3 {
            let holes: Vec<([f32; 4], bool)> = if k == 0 {
                Vec::new()
            } else {
                vec![(
                    [CORRIDOR[0] + 0.1, CORRIDOR[1] - 0.1, F[k], F[k] + 2.2],
                    false,
                )]
            };
            self.wall(
                false,
                [hz0, HALL[3]],
                [hx0 - T, hx0],
                [F[k], F[k + 1]],
                &holes,
                "shopwall",
            );
            self.bx(
                hx0,
                F[k],
                HALL[3],
                hx1,
                F[k + 1] - SLAB,
                HALL[3] + T,
                "shopwall",
                3.0,
            );
        }
    }

    /// The store and the restaurant, and the back rooms behind them, shut.
    fn corner_ground(&mut self) {
        let [x0, z0, x1, z1] = CORNER;
        let (ix0, iz0, ix1, iz1) = (x0 + W, z0 + W, x1 - W, z1 - W);
        let f = F[0];
        let ceil = F[1] - SLAB;
        let up = f + FLOOR_UP;
        // the floors: the store's tiles, the restaurant's, the hall's concrete
        self.flat(ix0, iz0, BETWEEN, BACK, up, "tile", 1.5);
        self.flat(BETWEEN + T, iz0, HALL[0] - T, BACK, up, "lino", 1.5);
        self.flat(HALL[0], LANDING, HALL[2], HALL[3], up, "shopfloor", 2.0);
        self.flat(HALL[0], iz0, HALL[2], FLIGHT, up, "shopfloor", 2.0);
        self.flat(HALL[0], FLIGHT, DIVIDER[0], LANDING, up, "shopfloor", 2.0);
        self.flat(DIVIDER[1], FLIGHT, HALL[2], LANDING, up, "shopfloor", 2.0);
        // the wall between them, the back wall, the back rooms (solid, shut)
        self.bx(BETWEEN, f, iz0, BETWEEN + T, ceil, BACK, "shopwall", 3.0);
        self.bx(ix0, f, BACK, HALL[0] - T, ceil, BACK + T, "shopwall", 3.0);
        self.bx(ix0, f, BACK + T, HALL[0] - T, ceil, iz1, "brick", 3.0);
        self.bx(HALL[0] - T, f, HALL[3] + T, ix1, ceil, iz1, "brick", 3.0);
        // the store: a till by the door, the fridges' lit fronts along its back, its lights
        self.bx(
            ix0 + 0.6,
            f,
            -22.6,
            ix0 + 1.4,
            f + 1.0,
            -20.4,
            "counter",
            3.0,
        );
        self.bx(
            ix0 + 2.0,
            f,
            BACK - 0.8,
            BETWEEN - 0.4,
            f + 2.1,
            BACK,
            "steel",
            3.0,
        );
        self.e_box(
            STEADY,
            ix0 + 2.2,
            f + 0.3,
            BACK - 0.83,
            BETWEEN - 0.6,
            f + 1.9,
            BACK - 0.82,
            "#d8f0ff",
        );
        for x in [-25.0, -19.5] {
            self.ceiling_light(x, ceil, -24.0, true, 2.4, "#f4f8ff", 0.75, 10.0);
        }
        // the restaurant: a counter across its back under a lit menu, its lights
        self.bx(
            BETWEEN + 1.0,
            f,
            BACK - 1.0,
            HALL[0] - 2.5,
            f + 1.05,
            BACK - 0.4,
            "counter",
            3.0,
        );
        self.e_quad(
            STEADY,
            [(BETWEEN + HALL[0]) / 2.0 - 0.75, f + 2.35, BACK - 0.02],
            [2.6, 0.0, 0.0],
            [0.0, 0.45, 0.0],
            "#ffd890",
        );
        for x in [-13.0, -7.5] {
            self.ceiling_light(x, ceil, -24.0, true, 2.4, "#ffe6c0", 0.7, 10.0);
        }
        // the names in neon over the windows, and the flats' door's
        self.named(
            x0 - 0.3,
            f + 3.05,
            -24.6,
            -1.0,
            0.0,
            6.0,
            0.8,
            "CORNER STORE",
            "#5aff7a",
        );
        self.named(
            -22.4,
            f + 3.05,
            z0 - 0.3,
            0.0,
            -1.0,
            6.0,
            0.8,
            "CORNER STORE",
            "#5aff7a",
        );
        self.named(
            -10.0,
            f + 3.05,
            z0 - 0.3,
            0.0,
            -1.0,
            6.0,
            0.8,
            "RESTAURANT",
            "#ff8a3a",
        );
        self.named(
            x1 + 0.3,
            f + 2.75,
            -22.1,
            1.0,
            0.0,
            2.8,
            0.5,
            "APARTMENTS",
            "#cfe8ff",
        );
    }

    /// Floor `k`'s corridor and its four flats.
    fn corner_flats(&mut self, k: usize) {
        let [x0, _, _, _] = CORNER;
        let ix0 = x0 + W;
        let (f, ceil) = (F[k], F[k + 1] - SLAB);
        let (iz0, iz1) = (CORNER[1] + W, CORNER[3] - W);
        let door = 2.1;
        // the corridor's walls, a doorway to each flat
        let mut south: Vec<([f32; 4], bool)> = Vec::new();
        let mut north: Vec<([f32; 4], bool)> = Vec::new();
        for (a, b, s, _) in FLATS {
            let d = if s { b - 1.6 } else { a + 0.7 };
            let hole = ([d, d + 0.9, f, f + door], false);
            if s {
                south.push(hole);
            } else if b <= HALL[0] {
                north.push(hole);
            } else {
                north.push(([a + 0.7, a + 1.6, f, f + door], false));
            }
        }
        self.wall(
            true,
            [ix0, HALL[0] - T],
            [CORRIDOR[0] - T, CORRIDOR[0]],
            [f, ceil],
            &south,
            "shopwall",
        );
        self.wall(
            true,
            [ix0, HALL[0] - T],
            [CORRIDOR[1], CORRIDOR[1] + T],
            [f, ceil],
            &north,
            "shopwall",
        );
        self.ceiling_light(
            -16.0,
            ceil,
            (CORRIDOR[0] + CORRIDOR[1]) / 2.0,
            true,
            2.0,
            "#f0f0e0",
            0.5,
            9.0,
        );
        for (n, (a, b, s, lit)) in FLATS.into_iter().enumerate() {
            // (between it and the next on its side, a wall)
            let (fz0, fz1) = if s {
                (iz0, CORRIDOR[0] - T)
            } else if b <= HALL[0] {
                (CORRIDOR[1] + T, iz1)
            } else {
                (HALL[3] + T, iz1)
            };
            if n == 0 || n == 2 {
                let nb = FLATS[n + 1].0;
                self.bx(b, f, fz0, nb, ceil, fz1, "shopwall", 3.0);
            }
            // the bedroom behind a partition, its doorway by the room's middle
            let px = if s { a + 4.2 } else { b - 4.2 };
            let dz = (fz0 + fz1) / 2.0;
            self.wall(
                false,
                [fz0, fz1],
                [px, px + T],
                [f, ceil],
                &[([dz - 0.45, dz + 0.45, f, f + door], false)],
                "shopwall",
            );
            // its floor's boards
            let _ = n;
            // its light, or none (two have been dark a long time)
            let (mx, mz) = if s {
                ((px + T + b) / 2.0, dz)
            } else {
                ((a + px) / 2.0, dz)
            };
            if lit {
                self.ceiling_light(mx, ceil, mz, true, 1.6, "#ffe8c8", 0.55, 8.0);
            }
        }
    }

    /// The roof: its parapet, the stair's head with its door to the roof.
    fn corner_roof(&mut self) {
        let [x0, z0, x1, z1] = CORNER;
        let r = F[3];
        let (h, t) = (PARAPET[0], PARAPET[1]);
        let head = [HALL[0] - T, z0, x1, HALL[3] + T];
        // the parapet along the four edges (the stair's head takes the south-east corner)
        self.bx(x0, r, z0, head[0], r + h, z0 + t, "concrete", 3.0);
        self.bx(x0, r, z1 - t, x1, r + h, z1, "concrete", 3.0);
        self.bx(x0, r, z0 + t, x0 + t, r + h, z1 - t, "concrete", 3.0);
        self.bx(x1 - t, r, head[3], x1, r + h, z1 - t, "concrete", 3.0);
        // the head: its walls over the hall, a door west onto the roof at the landing, a roof
        let top = r + HEAD;
        self.wall(true, [head[0], x1], [z0, z0 + W], [r, top], &[], "brick");
        self.wall(
            false,
            [z0 + W, head[3]],
            [x1 - W, x1],
            [r, top],
            &[],
            "brick",
        );
        self.wall(
            false,
            [z0 + W, head[3]],
            [head[0], head[0] + T],
            [r, top],
            &[([CORRIDOR[0] + 0.1, CORRIDOR[1] - 0.1, r, r + 2.2], false)],
            "brick",
        );
        self.bx(
            head[0] + T,
            r,
            head[3] - T,
            x1 - W,
            top,
            head[3],
            "brick",
            3.0,
        );
        self.bx(
            head[0] - 0.1,
            top,
            z0 - 0.1,
            x1 + 0.1,
            top + 0.2,
            head[3] + 0.1,
            "roof",
            3.0,
        );
        // a lamp over the door
        self.light(
            head[0] - 0.6,
            r + 2.45,
            (CORRIDOR[0] + CORRIDOR[1]) / 2.0,
            "#ffe0b0",
            0.8,
            9.0,
            STEADY,
            Lo {
                halo: Some(1.0),
                ..Lo::default()
            },
        );
    }

    /// The corner building's furniture, things among the town's (see the module's note).
    pub(super) fn corner_things(&mut self) {
        let f = F[0];
        // the store's shelves, two rows of two
        for (x, z) in [
            (-25.2, -26.2),
            (-20.2, -26.2),
            (-25.2, -23.2),
            (-20.2, -23.2),
        ] {
            self.furniture(Thing::Shelf, Vec3::new(x, f, z), 0.0, &[("length", 3.2)]);
        }
        // the restaurant's tables, a chair either side of each
        for (x, z) in [(-13.4, -26.4), (-7.4, -26.4), (-13.4, -23.0), (-7.4, -23.0)] {
            self.furniture(
                Thing::Table,
                Vec3::new(x, f, z),
                0.0,
                &[("width", 1.2), ("depth", 0.8)],
            );
            self.furniture(Thing::Chair, Vec3::new(x - 0.95, f, z), 90.0, &[]);
            self.furniture(Thing::Chair, Vec3::new(x + 0.95, f, z), -90.0, &[]);
        }
        // the flats: a bed in the bedroom, a table and two chairs and a sofa in the room
        for k in 1..3 {
            let f = F[k];
            let (iz0, iz1) = (CORNER[1] + W, CORNER[3] - W);
            for (a, b, s, _) in FLATS {
                let (fz0, fz1) = if s {
                    (iz0, CORRIDOR[0] - T)
                } else if b <= HALL[0] {
                    (CORRIDOR[1] + T, iz1)
                } else {
                    (HALL[3] + T, iz1)
                };
                let px = if s { a + 4.2 } else { b - 4.2 };
                // (the bed's head to the outer wall)
                let (bx, room0, room1) = if s {
                    (a + 2.1, px + T, b)
                } else {
                    (b - 2.1, a, px)
                };
                let (bz, bed_turn) = if s {
                    (fz0 + 1.15, 0.0)
                } else {
                    (fz1 - 1.15, 180.0)
                };
                self.furniture(Thing::Bed, Vec3::new(bx, f, bz), bed_turn, &[]);
                let mx = (room0 + room1) / 2.0;
                let mz = (fz0 + fz1) / 2.0;
                self.furniture(
                    Thing::Table,
                    Vec3::new(mx + 1.2, f, mz),
                    0.0,
                    &[("width", 1.0), ("depth", 0.8)],
                );
                self.furniture(Thing::Chair, Vec3::new(mx + 0.4, f, mz), 90.0, &[]);
                self.furniture(Thing::Chair, Vec3::new(mx + 2.0, f, mz), -90.0, &[]);
                // (the sofa against the outer wall, facing in)
                let (sz, sofa_turn) = if s {
                    (fz0 + 0.55, 0.0)
                } else {
                    (fz1 - 0.55, 180.0)
                };
                self.furniture(Thing::Sofa, Vec3::new(mx - 1.6, f, sz), sofa_turn, &[]);
            }
        }
        // the roof: two benches and the plant's box
        let r = F[3];
        self.furniture(Thing::Bench, Vec3::new(-24.0, r, -27.6), 90.0, &[]);
        self.furniture(Thing::Bench, Vec3::new(-14.0, r, -16.4), 90.0, &[]);
        self.furniture(
            Thing::RoofBox,
            Vec3::new(-9.0, r, -25.0),
            0.0,
            &[("height", 1.1)],
        );
    }

    /// A free thing of `kind` standing at `foot`, turned `deg` about its upright.
    fn furniture(&mut self, kind: Thing, foot: Vec3, deg: f32, dims: &[(&str, f32)]) {
        let start = self.mark();
        self.place(
            kind.file(),
            foot,
            Quat::from_rotation_y(deg.to_radians()),
            dims,
            None,
            None,
        );
        self.thing(start, kind, None);
    }
}
