//! The auto shop and the burger place (D-36), on the block west of where you start. The
//! lots that block would have had are made and thrown away (`generate_banked`), so the rest of
//! the town is as it was; nothing here draws from the town's random numbers.
//!
//! The owner, 2026-11-02: "i feel like we need an auto shop building, where we can drive in a
//! car to get fixed, and also have a little computer or buttons or something to just have it
//! build a new car"; "can we also add a mcdonalds restaurant with a drive thru"; "can were
//! work on some building interiors too?"

use super::*;

/// The auto shop: a car standing still in its repair bay is made new; the terminal by the door
/// paints the car in its paint bay or its repair bay (D-128: "fix and color only"; it built a
/// new car on the pad beside the repair bay until then, which is the paint bay now).
#[derive(Serialize, Clone, Debug)]
pub struct AutoShop {
    /// The repair bay on the floor (x0, z0, x1, z1).
    pub repair: [f32; 4],
    /// The paint bay on the floor (x0, z0, x1, z1), the pad's white lines.
    pub paint: [f32; 4],
    /// The terminal: its screen's middle.
    pub kiosk: [f32; 3],
}

/// The burger place: its drive-through window, the one who works it, and the stretch of lane
/// where a car is served.
#[derive(Serialize, Clone, Debug)]
pub struct Diner {
    /// The window's middle.
    pub window: [f32; 3],
    /// Where the one at the window stands (feet), and which way they face (a yaw as the
    /// players' is: 0 faces -Z).
    pub worker: [f32; 3],
    pub facing: f32,
    /// A vehicle whose middle is in here (x0, z0, x1, z1) is served.
    pub serve: [f32; 4],
}

impl Diner {
    /// Set down with its block on `site` (D-180's stage 4).
    pub fn moved(&mut self, site: sites::Site) {
        self.window = site.at(self.window);
        self.worker = site.at(self.worker);
        self.facing = site.yaw(self.facing);
        self.serve = site.rect(self.serve);
    }
}

/// How thick the outside walls are: thick enough to throw the lights' shadows (the page
/// shadows with boxes 0.5 m thick and 3 m tall, and every `ceiling`).
const WALL: f32 = 0.5;
/// The floor inside, a hair over the block's top.
const FLOOR: f32 = 0.172;

impl Gen {
    /// A wall along x (`along_x`) or z from `a0` to `a1`, `c0` to `c1` across it, `y0` to `y1`
    /// up, with holes (`[a0, a1, y0, y1]`), glazed where `glass` says.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn wall(
        &mut self,
        along_x: bool,
        a: [f32; 2],
        c: [f32; 2],
        y: [f32; 2],
        holes: &[([f32; 4], bool)],
        s: &str,
    ) {
        let put = |g: &mut Gen, a0: f32, a1: f32, y0: f32, y1: f32, c0: f32, c1: f32, s: &str| {
            if a1 - a0 < 0.01 || y1 - y0 < 0.01 {
                return;
            }
            if along_x {
                g.bx(a0, y0, c0, a1, y1, c1, s, 3.0);
            } else {
                g.bx(c0, y0, a0, c1, y1, a1, s, 3.0);
            }
        };
        let mut holes = holes.to_vec();
        holes.sort_by(|p, q| p.0[0].total_cmp(&q.0[0]));
        let mut from = a[0];
        for (h, glazed) in holes {
            // (a hole reaching past this wall's heights is cut at them: a door taller than
            // the warehouse's concrete stood the cladding over it down into the concrete,
            // their faces fighting, D-94)
            let (h2, h3) = (h[2].clamp(y[0], y[1]), h[3].clamp(y[0], y[1]));
            put(self, from, h[0], y[0], y[1], c[0], c[1], s);
            put(self, h[0], h[1], y[0], h2, c[0], c[1], s);
            put(self, h[0], h[1], h3, y[1], c[0], c[1], s);
            if glazed {
                let m = (c[0] + c[1]) / 2.0;
                put(self, h[0], h[1], h2, h3, m - 0.03, m + 0.03, "glass");
            }
            from = h[1];
        }
        put(self, from, a[1], y[0], y[1], c[0], c[1], s);
    }

    /// A band round a building's top (x0, z0, x1, z1), `out` m proud of its walls and as far
    /// in, from `y0` to `y1`.
    fn ring(&mut self, f: [f32; 4], out: f32, y0: f32, y1: f32, s: &str) {
        let [x0, z0, x1, z1] = f;
        let (o, i) = (out, WALL.min(out));
        self.bx(x0 - o, y0, z0 - o, x1 + o, y1, z0 + i, s, 3.0);
        self.bx(x0 - o, y0, z1 - i, x1 + o, y1, z1 + o, s, 3.0);
        self.bx(x0 - o, y0, z0 + i, x0 + i, y1, z1 - i, s, 3.0);
        self.bx(x1 - i, y0, z0 + i, x1 + o, y1, z1 - i, s, 3.0);
    }

    /// A light under a ceiling, and its fitting drawn there: a strip `len` m along x or z.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn ceiling_light(
        &mut self,
        x: f32,
        y: f32,
        z: f32,
        along_x: bool,
        len: f32,
        color: &str,
        i: f32,
        r: f32,
    ) {
        let u = if along_x {
            [len / 2.0, 0.0, 0.0]
        } else {
            [0.0, 0.0, len / 2.0]
        };
        let v = if along_x {
            [0.0, 0.0, 0.1]
        } else {
            [0.1, 0.0, 0.0]
        };
        self.e_quad(STEADY, [x, y - 0.02, z], u, v, color);
        self.light(
            x,
            y - 0.3,
            z,
            color,
            i,
            r,
            STEADY,
            Lo {
                halo: Some(1.2),
                ..Lo::default()
            },
        );
    }

    /// A neon sign: `text` on a board facing (nx, nz), lit.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn named(
        &mut self,
        x: f32,
        y: f32,
        z: f32,
        nx: f32,
        nz: f32,
        w: f32,
        h: f32,
        text: &str,
        color: &str,
    ) {
        self.c.signs.push(Sign {
            x,
            y,
            z,
            nx,
            nz,
            w,
            h,
            text: text.into(),
            color: color.into(),
            state: "lit".into(),
            ch: STEADY,
            sub: String::new(),
            screen: None,
        });
        self.light(
            x + nx * 1.0,
            y,
            z + nz * 1.0,
            color,
            1.3,
            12.0,
            STEADY,
            Lo {
                halo: Some(0.0),
                ..Lo::default()
            },
        );
        // (its glow's middle a quarter metre out from the board, D-102)
        self.halo(x + nx * 0.25, y, z + nz * 0.25, rgb(color), w * 1.1, STEADY);
    }

    /// A row of shops' insides (D-37), in place of the solid block they were: `n` shops `sw`
    /// m wide along the front `f`, each a door between two windows, a counter, shelves, a
    /// light (or none: some are dark), clutter; the upper floors solid over a ceiling at
    /// 3.4 m. What is inside draws from its own random numbers (from where it stands), not
    /// the town's, so nothing else in the town moves.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn shop_insides(
        &mut self,
        b: [f32; 4],
        hh: f32,
        facade: &str,
        f: &Face,
        n: i32,
        sw: f32,
    ) {
        let [x0, z0, x1, z1] = b;
        let g = 3.4;
        // (a shop 9 m deep at most: behind it the back rooms, shut)
        let full = if f.nx != 0.0 { x1 - x0 } else { z1 - z0 };
        let depth = full.min(9.0);
        self.bx(x0, g + 0.3, z0, x1, hh, z1, facade, 3.0);
        self.bx(x0, g, z0, x1, g + 0.3, z1, "ceiling", 3.0);
        if full - depth > 0.05 {
            self.fbox(f, 0.0, f.len, -full, -depth, 0.15, g, facade);
        }
        self.fbox(f, 0.0, f.len, -depth, -depth + WALL, 0.15, g, facade);
        self.fbox(f, 0.0, WALL, -depth + WALL, -WALL, 0.15, g, facade);
        self.fbox(
            f,
            f.len - WALL,
            f.len,
            -depth + WALL,
            -WALL,
            0.15,
            g,
            facade,
        );
        // the front: each shop's door between its two windows
        let mut holes = Vec::new();
        for k in 0..n {
            let (a0, a1) = (k as f32 * sw + 0.6, (k + 1) as f32 * sw - 0.6);
            let mid = (a0 + a1) / 2.0;
            holes.push((a0, mid - 0.85, 0.6, 3.0, true));
            holes.push((mid - 0.65, mid + 0.65, 0.15, 2.4, false));
            holes.push((mid + 0.85, a1, 0.6, 3.0, true));
        }
        let mut from = 0.0;
        for (h0, h1, y0, y1, glass) in holes {
            self.fbox(f, from, h0, -WALL, 0.0, 0.15, g, facade);
            if y0 > 0.16 {
                self.fbox(f, h0, h1, -WALL, 0.0, 0.15, y0, facade);
            }
            self.fbox(f, h0, h1, -WALL, 0.0, y1, g, facade);
            if glass {
                self.fbox(f, h0, h1, -0.28, -0.22, y0, y1, "glass");
            }
            from = h1;
        }
        self.fbox(f, from, f.len, -WALL, 0.0, 0.15, g, facade);
        // (its doors, for the hills to meet the street with, D-186's addition)
        let doors = (0..n)
            .map(|k| {
                let mid = (k as f32 + 0.5) * sw;
                let p = at(f, mid, 0.0);
                hills::Doorway::new(
                    Vec3::new(p[0], KERB_HEIGHT, p[1]),
                    Vec3::new(f.nx, 0.0, f.nz),
                    1.3,
                    0.0,
                )
            })
            .collect();
        self.room(b, KERB_HEIGHT, doors);
        // (one walks in its front `depth` m; the back rooms are shut and solid)
        let (p, q) = (at(f, 0.0, 0.0), at(f, f.len, -depth));
        if let Some(r) = self.c.rooms.last_mut() {
            r.open = Some([
                p[0].min(q[0]),
                p[1].min(q[1]),
                p[0].max(q[0]),
                p[1].max(q[1]),
            ]);
        }
        for k in 1..n {
            let a = k as f32 * sw;
            self.fbox(f, a - 0.08, a + 0.08, -depth + WALL, -WALL, 0.15, g, facade);
        }
        // each one inside
        let (o0, o1) = (-depth + WALL, -WALL);
        for k in 0..n {
            let mut r = Rng(((x0 * 73.0) as i32 as u32)
                ^ ((z0 * 151.0) as i32 as u32).rotate_left(16)
                ^ (k as u32).wrapping_mul(0x9E37_79B9));
            let s0 = k as f32 * sw + if k == 0 { WALL } else { 0.08 };
            let s1 = (k + 1) as f32 * sw - if k == n - 1 { WALL } else { 0.08 };
            let (p, q) = (at(f, s0, o0), at(f, s1, o1));
            let floor = if r.next() < 0.5 { "tile" } else { "shopfloor" };
            self.flat(
                p[0].min(q[0]),
                p[1].min(q[1]),
                p[0].max(q[0]),
                p[1].max(q[1]),
                FLOOR,
                floor,
                1.5,
            );
            // a counter across the back, shelves down one side with things on them
            let w = s1 - s0;
            let c0 = s0 + 0.5 + r.next() as f32 * 0.3 * w;
            self.fbox(
                f,
                c0,
                c0 + 0.45 * w,
                o0 + 1.0,
                o0 + 1.65,
                0.15,
                1.0,
                "counter",
            );
            let side = r.next() < 0.5;
            let (h0, h1) = if side {
                (s0 + 0.05, s0 + 0.55)
            } else {
                (s1 - 0.55, s1 - 0.05)
            };
            self.fbox(f, h0, h1, o0 + 0.4, o1 - 1.4, 0.15, 2.1, "steel");
            let along = (o1 - 1.4) - (o0 + 0.4);
            let m = (along / 0.7) as i32;
            for i in 0..m {
                if r.next() < 0.35 {
                    continue;
                }
                let o = o0 + 0.6 + i as f32 * 0.7;
                let y = if r.next() < 0.5 { 1.05 } else { 1.65 };
                self.fbox(
                    f,
                    h0 + 0.08,
                    h1 - 0.08,
                    o,
                    o + 0.35 + r.next() as f32 * 0.2,
                    y,
                    y + 0.22 + r.next() as f32 * 0.15,
                    "crate",
                );
            }
            // clutter on the floor (on a plot's shop never one in another: in a shallow shop they
            // all fall on one line, and two that met there fought for their faces, D-94; the
            // town as generated keeps its own, as it always had them)
            let apart = matches!(self.owner, Some(Owner::Plot(_)));
            let mut laid: Vec<[f32; 3]> = Vec::new();
            for _ in 0..(r.next() * 4.0) as i32 {
                let a = s0 + 0.8 + r.next() as f32 * (w - 1.6);
                let o = o0 + 2.0 + r.next() as f32 * (depth - 3.5).max(0.1);
                let sz = 0.25 + r.next() as f32 * 0.25;
                let meets = laid.iter().any(|&[la, lo, ls]| {
                    a < la + ls + 0.01
                        && a + sz > la - 0.01
                        && o < lo + ls + 0.01
                        && o + sz > lo - 0.01
                });
                if apart && meets {
                    continue;
                }
                laid.push([a, o, sz]);
                self.fbox(f, a, a + sz, o, o + sz, 0.15, 0.15 + sz, "crate");
            }
            // a light, or none (some have been dark a long time)
            if r.next() < 0.7 {
                let colors = ["#ffe9c8", "#e8f0ff", "#d8ffe8"];
                let color = colors[(r.next() * 3.0) as usize % 3];
                let ch = if r.next() < 0.3 { BUZZ } else { STEADY };
                let mid = at(f, (s0 + s1) / 2.0, (o0 + o1) / 2.0);
                let u = [f.ux * 0.9, 0.0, f.uz * 0.9];
                let v = [f.nx * 0.08, 0.0, f.nz * 0.08];
                self.e_quad(ch, [mid[0], g - 0.02, mid[1]], u, v, color);
                self.light(
                    mid[0],
                    g - 0.35,
                    mid[1],
                    color,
                    0.7,
                    8.0,
                    ch,
                    Lo {
                        halo: Some(1.0),
                        ..Lo::default()
                    },
                );
            }
        }
    }

    /// The auto shop, in `lot` (x0, z0, x1, z1), its door to the street on the +x side.
    pub(super) fn auto_shop(&mut self, lot: [f32; 4]) {
        let e = lot[2];
        // the building: 22 m deep, 22 m along the street, 6.2 m to its roof
        let (x0, x1) = (e - 26.0, e - 4.0);
        let (z0, z1) = (lot[1] + 3.0, lot[3] - 3.0);
        let h = 6.2;
        let zm = (z0 + z1) / 2.0;
        let door = [zm - 5.5, zm + 5.5];
        // the yard: the forecourt to the street, a fenced yard behind
        self.flat(x1, door[0] - 2.0, e, door[1] + 2.0, 0.171, "lot", 3.0);
        self.flat(lot[0] + 1.0, z0, x0, z1, 0.171, "lot", 3.0);
        // the walls: the big door to the street, a door for people on the side away from
        // the street's start, high windows on the other side
        // (the walls along z between the two along x: over the corners, their faces fought,
        // D-94)
        self.wall(
            false,
            [z0 + WALL, z1 - WALL],
            [x1 - WALL, x1],
            [0.15, h],
            &[([door[0], door[1], 0.15, 4.8], false)],
            "shopwall",
        );
        self.wall(
            true,
            [x0, x1],
            [z1 - WALL, z1],
            [0.15, h],
            &[([x1 - 6.5, x1 - 5.2, 0.15, 2.3], false)],
            "shopwall",
        );
        self.wall(
            true,
            [x0, x1],
            [z0, z0 + WALL],
            [0.15, h],
            &[([x0 + 4.0, x1 - 4.0, 3.6, 5.0], true)],
            "shopwall",
        );
        self.wall(
            false,
            [z0 + WALL, z1 - WALL],
            [x0, x0 + WALL],
            [0.15, h],
            &[],
            "shopwall",
        );
        self.bx(
            x0 - 0.15,
            h,
            z0 - 0.15,
            x1 + 0.15,
            h + 0.45,
            z1 + 0.15,
            "ceiling",
            3.0,
        );
        // (on the wall's face: 2 cm into it, its underside lay on the lintel's, D-94)
        self.bx(
            x1,
            4.8,
            door[0] - 0.3,
            x1 + 0.1,
            5.05,
            door[1] + 0.3,
            "hazard",
            3.0,
        );
        // inside: the floor, the two bays (the repair bay striped yellow, the paint bay white: the
        // pad until D-128), a lift's posts between them
        let (ix0, ix1, iz0, iz1) = (x0 + WALL, x1 - WALL, z0 + WALL, z1 - WALL);
        self.flat(ix0, iz0, ix1, iz1, FLOOR, "shopfloor", 2.0);
        let bay_x = [x0 + 3.5, x1 - 1.5];
        let repair = [door[0] + 0.5, zm - 0.25];
        let pad = [zm + 0.25, door[1] - 0.5];
        for (b, s) in [(repair, "hazard"), (pad, "stripe")] {
            let y = FLOOR + 0.01;
            self.flat(bay_x[0], b[0], bay_x[1], b[0] + 0.14, y, s, 9.0);
            self.flat(bay_x[0], b[1] - 0.14, bay_x[1], b[1], y, s, 9.0);
            // (between the other two, not over them)
            self.flat(
                bay_x[0],
                b[0] + 0.14,
                bay_x[0] + 0.14,
                b[1] - 0.14,
                y,
                s,
                9.0,
            );
        }
        for z in [repair[0] - 0.35, repair[1] + 0.25] {
            self.bx(
                x0 + 11.0,
                0.15,
                z - 0.14,
                x0 + 11.3,
                3.1,
                z + 0.14,
                "lift",
                3.0,
            );
            self.bx(
                x0 + 10.2,
                0.15,
                z - 0.2,
                x0 + 12.1,
                0.25,
                z + 0.2,
                "lift",
                3.0,
            );
        }
        // the back wall: a workbench under a board of tools, drums, a compressor; tyres
        // stacked in the corner
        self.bx(
            ix0,
            0.15,
            z0 + 1.0,
            ix0 + 0.75,
            0.95,
            z0 + 7.0,
            "counter",
            3.0,
        );
        self.bx(ix0, 1.3, z0 + 1.0, ix0 + 0.06, 2.7, z0 + 7.0, "tool", 3.0);
        for k in 0..7 {
            let z = z0 + 1.5 + k as f32 * 0.8;
            let up = 0.25 + 0.2 * (k % 3) as f32;
            self.bx(
                ix0 + 0.06,
                1.6 + up,
                z - 0.04,
                ix0 + 0.12,
                2.2 + up,
                z + 0.04,
                "metal",
                3.0,
            );
        }
        self.bx(
            ix0 + 0.1,
            0.15,
            zm - 0.8,
            ix0 + 0.8,
            0.95,
            zm + 0.0,
            "pump",
            3.0,
        );
        for k in 0..3 {
            self.cyl(
                ix0 + 0.5,
                0.15,
                iz1 - 0.5 - k as f32 * 0.75,
                0.32,
                0.92,
                10,
                "rust",
                true,
            );
        }
        for (k, x) in [ix1 - 4.0, ix1 - 4.8].into_iter().enumerate() {
            for t in 0..(4 - k) {
                self.cyl(
                    x,
                    0.15 + t as f32 * 0.24,
                    iz0 + 0.6,
                    0.36,
                    0.23,
                    12,
                    "tyre",
                    true,
                );
            }
        }
        // the terminal, inside by the door, facing the bays: a post, a sloped head, a lit
        // screen
        let (kx, kz) = (ix1 - 1.4, iz1 - 0.9);
        self.bx(
            kx - 0.22,
            0.15,
            kz - 0.16,
            kx + 0.22,
            1.0,
            kz + 0.16,
            "metal",
            3.0,
        );
        self.rbox(
            Vec3::new(kx, 1.22, kz),
            [0.34, 0.24, 0.06],
            Quat::from_rotation_x(0.35),
            "metal",
        );
        let tilt = Quat::from_rotation_x(0.35);
        let up = tilt * Vec3::Y;
        let out = tilt * Vec3::NEG_Z;
        let c = Vec3::new(kx, 1.22, kz) + out * 0.07;
        self.e_quad(
            STEADY,
            c.into(),
            [0.29, 0.0, 0.0],
            (up * 0.2).into(),
            "#4fc8ff",
        );
        self.light(
            kx,
            1.3,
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
        // the lights, strips under the roof; the names over the bays and the door
        for x in [x0 + 7.0, x1 - 7.0] {
            for z in [zm - 5.5, zm + 5.5] {
                self.ceiling_light(x, h, z, true, 2.4, "#eef6ff", 0.75, 12.0);
            }
        }
        self.named(
            ix0 + 0.3,
            4.3,
            (repair[0] + repair[1]) / 2.0,
            1.0,
            0.0,
            3.2,
            0.8,
            "REPAIR",
            "#ffb020",
        );
        self.named(
            ix0 + 0.3,
            4.3,
            (pad[0] + pad[1]) / 2.0,
            1.0,
            0.0,
            3.2,
            0.8,
            "PAINT",
            "#4fd8ff",
        );
        self.named(
            x1 + 0.3,
            5.55,
            zm,
            1.0,
            0.0,
            6.5,
            1.3,
            "AUTO SHOP",
            "#ff5a2a",
        );
        self.light(
            x1 + 0.8,
            4.6,
            zm,
            "#ffe0b0",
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
        // a charging post for the cyber truck (D-74) on the forecourt beside the big door,
        // facing the street
        self.charger(x1 + 0.9, door[0] - 1.2, 0.15, 1.0, 0.0);
        // the yard's fence
        let fx = lot[0] + 1.0;
        for (run, (a, b)) in [
            ((fx, z0), (x0, z0)),
            ((fx, z1), (x0, z1)),
            ((fx, z0), (fx, z1)),
        ]
        .into_iter()
        .enumerate()
        {
            let (ax, az, bxx, bz) = (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1));
            self.bx(
                ax - 0.04,
                1.9,
                az - 0.04,
                bxx + 0.04,
                1.98,
                bz + 0.04,
                "metal",
                3.0,
            );
            let len = (bxx - ax).max(bz - az);
            let n = (len / 3.0).ceil() as i32;
            for k in 0..=n {
                let t = k as f32 / n as f32;
                let (px, pz) = (ax + (bxx - ax) * t, az + (bz - az) * t);
                // (the last run's end posts stand where the first two's do: a centimetre
                // inside them, or the two posts' faces fight, D-94)
                let e = if run == 2 && (k == 0 || k == n) {
                    0.01
                } else {
                    0.0
                };
                self.bx(
                    px - 0.05 + e,
                    0.15,
                    pz - 0.05 + e,
                    px + 0.05 - e,
                    2.0 - e,
                    pz + 0.05 - e,
                    "metal",
                    3.0,
                );
            }
        }
        self.c.shop = Some(AutoShop {
            repair: [bay_x[0], repair[0], bay_x[1], repair[1]],
            paint: [bay_x[0], pad[0], bay_x[1], pad[1]],
            kiosk: [kx, 1.22, kz],
        });
    }

    /// The burger place and its drive-through, in `lot` (x0, z0, x1, z1), its front door to
    /// the street on the +x side. The lane goes in from the street along the building's -z
    /// side, up its -x side past the window, out along its +z side: the building is on the
    /// driver's left all the way round, the window at the driver's elbow.
    pub(super) fn diner(&mut self, lot: [f32; 4]) {
        let e = lot[2];
        let (x0, x1) = (e - 32.0, e - 14.0);
        let (z0, z1) = (lot[1] + 10.0, lot[1] + 21.0);
        let h = 4.0;
        let ln = 4.0;
        // the lane
        let (s0, s1) = (lot[1] + 3.5, lot[1] + 8.5);
        let (w0, w1) = (x0 - 0.5 - ln, x0 - 0.5);
        let (n0, n1) = (z1 + 2.0, z1 + 6.5);
        self.flat(w0, s0, e, s1, 0.171, "lot", 3.0);
        self.flat(w0, s1, w1, n0, 0.171, "lot", 3.0);
        self.flat(w0, n0, e, n1, 0.171, "lot", 3.0);
        // (a centimetre over the paving at 0.171: at 0.175 the two fought, D-94)
        let y = 0.181;
        for (a, b, c, d) in [
            (w0, s0, e, s0 + 0.12),
            (w1, s1 - 0.12, x1, s1),
            // (between the two across, not over them, D-94)
            (w0, s0 + 0.12, w0 + 0.12, n1 - 0.12),
            (w1 - 0.12, s1, w1, n0),
            (w0, n1 - 0.12, e, n1),
            (w1, n0, x1, n0 + 0.12),
        ] {
            self.flat(a, b, c, d, y, "hazard", 9.0);
        }
        // the front: parking along the street, a path to the door
        self.flat(x1, z0, e, z1, 0.171, "lot", 3.0);
        for k in 0..4 {
            let z = z0 + 0.4 + k as f32 * 2.8;
            self.flat(x1 + 3.5, z, e - 1.0, z + 0.1, y, "stripe", 9.0);
        }
        // the building: brick, a red band round its roof with a yellow line under it
        let zm = (z0 + z1) / 2.0;
        let win = zm + 0.5;
        // (the walls along z between the two along x, D-94)
        self.wall(
            false,
            [z0 + WALL, z1 - WALL],
            [x1 - WALL, x1],
            [0.15, h],
            &[
                ([z0 + 1.0, zm - 0.9, 1.0, 2.8], true),
                ([zm - 0.9, zm + 0.9, 0.15, 2.5], false),
                ([zm + 1.6, z1 - 1.0, 1.0, 2.8], true),
            ],
            "brick",
        );
        self.wall(
            true,
            [x0, x1],
            [z0, z0 + WALL],
            [0.15, h],
            &[([x0 + 8.5, x1 - 1.5, 1.0, 2.8], true)],
            "brick",
        );
        self.wall(
            false,
            [z0 + WALL, z1 - WALL],
            [x0, x0 + WALL],
            [0.15, h],
            &[([win - 0.8, win + 0.8, 1.05, 2.2], false)],
            "brick",
        );
        self.wall(true, [x0, x1], [z1 - WALL, z1], [0.15, h], &[], "brick");
        // (its front door, for the hills to meet the street with, D-186's addition)
        self.room(
            [x0, z0, x1, z1],
            KERB_HEIGHT,
            vec![hills::Doorway::new(
                Vec3::new(x1, KERB_HEIGHT, zm),
                Vec3::X,
                1.8,
                0.0,
            )],
        );
        // (a centimetre over the paving: at 0.17 the paving lay a millimetre over it, D-94)
        self.bx(
            x1 - 0.06,
            0.15,
            z1 - 2.2,
            x1 + 0.02,
            0.181,
            z1 - 1.4,
            "dirt",
            3.0,
        );
        self.ring([x0, z0, x1, z1], 0.25, h - 0.75, h - 0.6, "mcyellow");
        self.ring([x0, z0, x1, z1], 0.35, h - 0.6, h + 0.9, "mcred");
        self.bx(
            x0 - 0.1,
            h,
            z0 - 0.1,
            x1 + 0.1,
            h + 0.4,
            z1 + 0.1,
            "ceiling",
            3.0,
        );
        // inside: a tiled floor; the counter, its tills, the menu over it; the kitchen
        // behind (a grill and a fryer glowing, a fridge, a table to work at), the window
        // clear; tables and stools out front
        let (ix0, ix1, iz0, iz1) = (x0 + WALL, x1 - WALL, z0 + WALL, z1 - WALL);
        self.flat(ix0, iz0, ix1, iz1, FLOOR, "tile", 1.5);
        let cx = x0 + 7.0;
        self.bx(cx, 0.15, iz0, cx + 0.7, 1.05, iz1 - 2.7, "counter", 3.0);
        self.bx(cx - 0.05, 1.05, iz0, cx + 0.8, 1.1, iz1 - 2.7, "steel", 3.0);
        for z in [z0 + 2.5, z0 + 5.0] {
            self.bx(
                cx + 0.2,
                1.1,
                z - 0.15,
                cx + 0.5,
                1.35,
                z + 0.15,
                "metal",
                3.0,
            );
            self.e_quad(
                STEADY,
                [cx + 0.51, 1.27, z],
                [0.0, 0.0, 0.11],
                [0.0, 0.07, 0.0],
                "#7dffa8",
            );
        }
        self.bx(
            cx - 1.6,
            2.55,
            iz0 + 0.4,
            cx - 1.5,
            3.45,
            iz1 - 3.1,
            "signboard",
            3.0,
        );
        for k in 0..3 {
            let z = iz0 + 1.6 + k as f32 * 2.3;
            self.e_quad(
                STEADY,
                [cx - 1.49, 3.0, z],
                [0.0, 0.0, 1.0],
                [0.0, 0.38, 0.0],
                "#ffe7a8",
            );
        }
        self.light(
            cx - 0.6,
            3.0,
            (iz0 + iz1) / 2.0 - 1.0,
            "#ffe2a0",
            0.8,
            6.0,
            STEADY,
            Lo {
                halo: Some(0.0),
                ..Lo::default()
            },
        );
        self.bx(
            ix0 + 1.0,
            0.15,
            iz0 + 0.5,
            ix0 + 2.2,
            0.9,
            iz0 + 2.5,
            "steel",
            3.0,
        );
        self.e_quad(
            STEADY,
            [ix0 + 1.6, 0.91, iz0 + 1.5],
            [0.55, 0.0, 0.0],
            [0.0, 0.0, 0.9],
            "#ff7a30",
        );
        self.bx(
            ix0 + 1.0,
            0.15,
            iz0 + 2.9,
            ix0 + 2.2,
            0.9,
            iz0 + 4.1,
            "steel",
            3.0,
        );
        self.e_quad(
            STEADY,
            [ix0 + 1.6, 0.91, iz0 + 3.5],
            [0.5, 0.0, 0.0],
            [0.0, 0.0, 0.5],
            "#ffb040",
        );
        self.bx(ix0, 0.15, iz1 - 1.9, ix0 + 0.8, 2.2, iz1, "steel", 3.0);
        self.bx(
            ix0 + 2.6,
            0.15,
            iz1 - 3.2,
            ix0 + 3.8,
            0.9,
            iz1 - 0.2,
            "steel",
            3.0,
        );
        for (tx, tz) in [
            (cx + 3.5, z0 + 2.0),
            (cx + 7.0, z0 + 2.0),
            (cx + 3.5, z1 - 2.0),
            (cx + 7.0, z1 - 2.0),
        ] {
            self.cyl(tx, 0.15, tz, 0.08, 0.57, 8, "metal", true);
            self.bx(
                tx - 0.45,
                0.72,
                tz - 0.45,
                tx + 0.45,
                0.77,
                tz + 0.45,
                "counter",
                3.0,
            );
            for (ox, oz) in [(0.75, 0.0), (-0.75, 0.0), (0.0, 0.75), (0.0, -0.75)] {
                self.cyl(tx + ox, 0.15, tz + oz, 0.18, 0.45, 10, "booth", true);
            }
        }
        // the lights inside
        self.ceiling_light(ix0 + 3.5, h, zm, false, 2.0, "#e8f0ff", 0.8, 9.0);
        self.ceiling_light(cx + 5.2, h, z0 + 2.6, true, 2.0, "#ffe9c8", 0.75, 9.0);
        self.ceiling_light(cx + 5.2, h, z1 - 2.6, true, 2.0, "#ffe9c8", 0.75, 9.0);
        // the drive-through: the menu on the wall before the window, a shelf and an awning
        // at the window, a light over it, its name over it
        self.bx(
            x0 - 0.1,
            1.05,
            z0 + 1.0,
            x0,
            2.55,
            z0 + 3.4,
            "signboard",
            3.0,
        );
        self.e_quad(
            STEADY,
            [x0 - 0.11, 1.8, z0 + 2.2],
            [0.0, 0.0, 1.1],
            [0.0, 0.65, 0.0],
            "#ffd890",
        );
        self.bx(x0 - 0.35, 1.0, win - 0.9, x0, 1.06, win + 0.9, "steel", 3.0);
        self.bx(x0 - 0.9, 2.45, win - 1.2, x0, 2.55, win + 1.2, "mcred", 3.0);
        self.light(
            x0 - 0.8,
            2.3,
            win,
            "#fff2d0",
            1.0,
            7.0,
            STEADY,
            Lo {
                halo: Some(1.0),
                ..Lo::default()
            },
        );
        self.named(
            x0 - 0.36,
            3.1,
            win,
            -1.0,
            0.0,
            3.0,
            0.75,
            "DRIVE THRU",
            "#ffd23a",
        );
        self.named(
            x1 + 0.36,
            h + 0.15,
            zm,
            1.0,
            0.0,
            5.0,
            1.15,
            "McDonald's",
            "#ffd23a",
        );
        // the sign by the street: a post, a red board with the name, the arches over it
        let (px, pz) = (e - 3.5, lot[1] + 1.2);
        self.bx(
            px - 0.14,
            0.15,
            pz - 0.14,
            px + 0.14,
            8.4,
            pz + 0.14,
            "metal",
            3.0,
        );
        self.bx(
            px - 2.2,
            7.0,
            pz - 0.18,
            px + 2.2,
            8.3,
            pz + 0.18,
            "mcred",
            3.0,
        );
        for nz in [1.0f32, -1.0] {
            self.c.signs.push(Sign {
                x: px,
                y: 7.65,
                z: pz + nz * 0.19,
                nx: 0.0,
                nz,
                w: 4.0,
                h: 1.05,
                text: "McDonald's".into(),
                color: "#ffd23a".into(),
                state: "lit".into(),
                ch: STEADY,
                sub: String::new(),
                screen: None,
            });
        }
        for side in [-1.0f32, 1.0] {
            let cxa = px + side * 0.62;
            let n = 12;
            for k in 0..n {
                let t0 = -1.0 + 2.0 * k as f32 / n as f32;
                let t1 = -1.0 + 2.0 * (k + 1) as f32 / n as f32;
                let p = |t: f32| Vec3::new(cxa + 0.6 * t, 8.35 + 2.3 * (1.0 - t * t), pz);
                let (a, b) = (p(t0), p(t1));
                let m = (a + b) / 2.0;
                let u = (b - a) / 2.0;
                let v = Vec3::new(-u.y, u.x, 0.0).normalize() * 0.11;
                for dz in [0.12f32, -0.12] {
                    self.e_quad(STEADY, [m.x, m.y, m.z + dz], u.into(), v.into(), "#ffc21a");
                }
            }
        }
        self.light(
            px,
            9.3,
            pz,
            "#ffc83a",
            1.6,
            16.0,
            STEADY,
            Lo {
                halo: Some(7.0),
                ..Lo::default()
            },
        );
        self.c.diner = Some(Diner {
            window: [x0, 1.6, win],
            worker: [x0 + 0.8, FLOOR, win],
            facing: std::f32::consts::FRAC_PI_2,
            serve: [w0, win - 2.2, w1 + 0.3, win + 2.2],
        });
    }
}
