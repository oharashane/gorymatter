//! The robots' base (D-189; the owner, 2026-11-14: "They run a top-secret high-tech military
//! compound that contains the factory (keeps a back entrance to the race track) and the shooting
//! range; more to be added later." "Trump is the secret leader, in a protected command tower on the
//! base.").
//!
//! - **Where**: walls round the factory's ground and round the shooting range, where they stand.
//!   The town's last street runs between the two, so the base is two walled yards facing across it:
//!   the north yard (the factory and its paved ground, `YARD`) and the range's yard (`RANGE_YARD`).
//!   The north yard's walls end against the factory's north corners, so its north doors stay the
//!   back way in from the race track's side.
//! - **The gate** (`GATE`): an opening in the north yard's south wall, across the street from the
//!   east street's mouth, between two pylons under a lit gantry, a gatehouse inside it, and a row of
//!   the base's motorbikes on a pad west of it (made by the game, black). The range's yard has its
//!   own gate on the street before it (`RANGE_GATE`), the range's board seen through it.
//! - **The command tower** (`TOWER`): a black shaft with a door on its west side (hung by the game),
//!   ramps up its inside walls to a glass cab on top (`TOWER_TOP`), a console there behind which the
//!   game stands the Trump robot (`Base::top`), an aerial with a red beacon.
//! - **The cell block** against the north yard's west wall: four cells side by side, barred fronts to
//!   the yard, each with a door in its bars (hung by the game, `Base::cells`), a canopy over the
//!   fronts, and a table in front of the first cell's bars, near enough to reach from inside
//!   (`Base::table`).
//! - **The look**: black walls with a gunmetal cap and a thin red line along their tops, red and
//!   cold white light; retro-futurist as the town's signs are, no words.
//!
//! Everything here is fixed (no layout moves it, D-180, and nothing draws from the town's random
//! numbers). Its parts are the last of the range's (`City::base_parts`); the game makes their solids
//! at the end of the first step (`play::base`), so every body made before is made as it was.

use super::*;

/// The north yard inside its walls (x0, z0, x1, z1): the factory's paved ground, the factory in its
/// north part, its walls meeting the factory's north corners.
pub const YARD: [f32; 4] = [56.1, 138.1, 166.9, 243.0];
/// The range's yard inside its walls.
pub const RANGE_YARD: [f32; 4] = [135.0, 52.0, 265.5, 110.5];
/// The walls' thickness and height; the cap's height over them.
const WALL_T: f32 = 0.5;
pub const WALL_H: f32 = 4.0;
const CAP: f32 = 0.15;
/// The main gate's opening in the north yard's south wall (x0, x1), and the range's in its yard's
/// south wall.
pub const GATE: [f32; 2] = [116.5, 130.5];
pub const RANGE_GATE: [f32; 2] = [135.0, 148.5];
/// The gate's pylons: half a side, height; the gantry's underside.
const PYLON: f32 = 0.75;
const PYLON_H: f32 = 7.0;
const GANTRY: f32 = 6.2;
/// The command tower's outer walls (x0, z0, x1, z1), its top floor's height, the cab's glass band
/// and its roof.
pub const TOWER: [f32; 4] = [144.0, 150.0, 154.0, 160.0];
pub const TOWER_TOP: f32 = 21.0;
const CAB_SILL: f32 = TOWER_TOP + 0.9;
const CAB_HEAD: f32 = TOWER_TOP + 3.0;
const CAB_ROOF: f32 = TOWER_TOP + 3.6;
/// The ramps up its inside walls: how many flights to the top (each up one wall, about 30°), and
/// the square of floor at each corner between them.
const FLIGHTS: usize = 6;
const CORNER: f32 = 1.5;
/// The tower's door: its opening along the west wall (z0, z1) and height.
const TOWER_DOOR: [f32; 2] = [151.0, 152.6];
const DOOR_HIGH: f32 = 2.3;
/// The cells: how many, their insides from the west wall to the bars (x0, x1), the first one's south
/// side (z), each one's width and the partitions between, their ceiling.
pub const CELLS: usize = 4;
const CELL_X: [f32; 2] = [56.1, 61.5];
const CELL_Z0: f32 = 142.2;
const CELL_W: f32 = 4.0;
const PARTITION: f32 = 0.2;
const CELL_H: f32 = 3.2;
/// A cell's front: the bars' thickness, their spacing (middle to middle), the door's opening (from
/// the cell's north side, m in, and its width), the top rail's height.
const BAR: f32 = 0.06;
const BAR_EVERY: f32 = 0.16;
const CELL_DOOR: [f32; 2] = [0.15, 1.15];
/// Each cell's barred window in the yard's west wall behind it (D-194's addition, the owner's
/// "yes let's add barred windows", Q209): its width (m, across its middle) and its sill and head
/// (m up): tall enough to step through once its bars are out (a player stands 1.8 m and steps up
/// 0.4 m; at 2.25 m the head of a player standing on a fallen bar met its head stepping up).
pub const WINDOW_W: f32 = 0.9;
pub const WINDOW_Y: [f32; 2] = [0.35, 2.6];
const RAIL: f32 = 2.3;
/// The canopy over the cells' fronts reaches this far out (x).
const CANOPY_X: f32 = 64.3;
/// The table before the first cell's bars (x0, z0, x1, z1) and its top's height.
const TABLE: [f32; 4] = [62.25, 142.6, 62.95, 143.8];
const TABLE_TOP: f32 = 0.8;
/// The attack helicopter's pad (D-205): its middle (x, z) in the north yard's open east part, north
/// of the command tower and clear of the patrol's round (z 147 to 165), the factory's south wall
/// (z 195) and the east wall (x 166.9) by more than its rotor's 5.5 m; half its side, and the
/// helicopter's heading on it (degrees, 0 along +z: its nose south to the gate, its tail to the
/// factory). Paint, drawn by the game when it makes the helicopter, never a body or a part.
pub const HELIPAD: [f32; 2] = [155.0, 178.0];
pub const HELIPAD_HALF: f32 = 8.0;
pub const HELIPAD_HEADING: f32 = 180.0;
/// The motorbikes' pad west of the gate inside (x0, z0, x1, z1) and how many stand on it.
const BIKE_PAD: [f32; 4] = [99.5, 138.6, 113.5, 142.6];
pub const BIKES: usize = 5;

/// A door the game hangs: its hinge's foot, the way along the leaf from the hinge to its free end,
/// the way it swings open, its width and height, and the side its bolt is on (E opens it only from
/// there; none, from either).
#[derive(Clone, Debug)]
pub struct Door {
    pub hinge: Vec3,
    pub along: Vec3,
    pub out: Vec3,
    pub wide: f32,
    pub high: f32,
    pub bolt: Option<Vec3>,
}

/// A cell: its inside (x0, z0, x1, z1), its door, and where one stands before its door outside.
#[derive(Clone, Debug)]
pub struct Cell {
    pub inside: [f32; 4],
    pub door: Door,
    pub front: Vec3,
    /// Its window through the west wall: its middle on the wall's inner face (y 0), and the wall's
    /// thickness (m, outward, -x).
    pub window: Vec3,
    pub window_deep: f32,
}

/// The base as the game needs it (`City::base`).
#[derive(Clone, Debug)]
pub struct Base {
    /// The two yards inside their walls (x0, z0, x1, z1): the north yard, the range's.
    pub yards: [[f32; 4]; 2],
    /// The two gates: each opening's middle in its wall's line, the way out, its width.
    pub gates: [(Vec3, Vec3, f32); 2],
    /// The command tower's outer walls and its door.
    pub tower: [f32; 4],
    pub tower_door: Door,
    /// Where the Trump robot stands behind the console at the top (its feet) and which way it faces.
    pub top: (Vec3, f32),
    pub cells: Vec<Cell>,
    /// Where a wand taken from a prisoner is laid: on the table's top, its middle.
    pub table: Vec3,
    /// The motorbikes' places (their middles on the ground) and headings (0 along +z).
    pub bikes: Vec<(Vec3, f32)>,
    /// The guards' posts (their feet) and which way each faces.
    pub posts: Vec<(Vec3, f32)>,
    /// The patrols' rounds, each a loop of points on the ground.
    pub rounds: Vec<Vec<Vec3>>,
    /// Where a new robot comes out into the yard: before the factory's south door.
    pub factory_door: Vec3,
    /// The attack helicopter's pad (D-205): its middle on the ground, half its side, the
    /// helicopter's heading on it (degrees, 0 along +z).
    pub pad: (Vec3, f32, f32),
}

impl Base {
    /// Whether `p` is inside either yard's walls (the factory's floor among them).
    pub fn inside(&self, p: Vec3) -> bool {
        self.yards
            .iter()
            .any(|y| p.x >= y[0] && p.x <= y[2] && p.z >= y[1] && p.z <= y[3])
    }

    /// Whether `p` is inside the command tower's walls.
    pub fn in_tower(&self, p: Vec3) -> bool {
        let t = self.tower;
        p.x > t[0] + WALL_T && p.x < t[2] - WALL_T && p.z > t[1] + WALL_T && p.z < t[3] - WALL_T
    }

    /// The cell `p` is inside, if any.
    pub fn cell_at(&self, p: Vec3) -> Option<usize> {
        self.cells.iter().position(|c| {
            let r = c.inside;
            p.x >= r[0] && p.x <= r[2] && p.z >= r[1] && p.z <= r[3]
        })
    }
}

impl Gen {
    /// The base's fixed parts (see the module's note), after the range's.
    pub(super) fn base(&mut self) {
        let red = "#ff2b2b";
        let t = WALL_T;
        let [yx0, yz0, yx1, yz1] = YARD;
        // ---- the north yard's walls: south (the gate in it), west and east up the factory's sides
        // to its north corners, and a stub from each to its corner
        let gate = GATE;
        self.base_wall(
            true,
            [yx0 - t, yx1 + t],
            [yz0 - t, yz0],
            &[gate],
            &[],
            -1.0,
            red,
        );
        // (its west wall with the cells' windows in it, D-194's addition)
        let windows: Vec<[f32; 4]> = (0..CELLS)
            .map(|k| {
                let z = CELL_Z0 + k as f32 * (CELL_W + PARTITION) + CELL_W / 2.0;
                [
                    z - WINDOW_W / 2.0,
                    z + WINDOW_W / 2.0,
                    WINDOW_Y[0],
                    WINDOW_Y[1],
                ]
            })
            .collect();
        self.base_wall(false, [yz0, yz1], [yx0 - t, yx0], &[], &windows, -1.0, red);
        self.base_wall(false, [yz0, yz1], [yx1, yx1 + t], &[], &[], 1.0, red);
        let [fx0, _, fx1, fz1] = grow::FACTORY;
        self.base_wall(true, [yx0, fx0], [fz1 - t, fz1], &[], &[], 1.0, red);
        self.base_wall(true, [fx1, yx1], [fz1 - t, fz1], &[], &[], 1.0, red);
        // ---- the range's yard: its walls on all four sides, the gate in the south one
        let [rx0, rz0, rx1, rz1] = RANGE_YARD;
        self.base_wall(
            true,
            [rx0 - t, rx1 + t],
            [rz0 - t, rz0],
            &[RANGE_GATE],
            &[],
            -1.0,
            red,
        );
        self.base_wall(true, [rx0 - t, rx1 + t], [rz1, rz1 + t], &[], &[], 1.0, red);
        // (its west wall from past the range gate's pylon at the corner)
        self.base_wall(
            false,
            [rz0 + PYLON - t / 2.0, rz1],
            [rx0 - t, rx0],
            &[],
            &[],
            -1.0,
            red,
        );
        self.base_wall(false, [rz0, rz1], [rx1, rx1 + t], &[], &[], 1.0, red);
        // ---- the gates: pylons either side, a gantry over, a red line under it, lights; the main
        // gate's gatehouse
        self.base_gate(gate, yz0 - t / 2.0, -1.0, red);
        self.base_gate(RANGE_GATE, rz0 - t / 2.0, -1.0, red);
        self.gatehouse([gate[1] + 3.5, yz0 + 0.5, gate[1] + 7.5, yz0 + 4.5], red);
        // the motorbikes' pad, its lines
        let [px0, pz0, px1, pz1] = BIKE_PAD;
        // (over the factory's paving, `lot::PAVE`, a centimetre and two)
        self.flat(px0, pz0, px1, pz1, lot::PAVE + 0.01, "basepad", 3.0);
        for k in 0..=BIKES {
            let x = px0 + (px1 - px0) * k as f32 / BIKES as f32;
            self.flat(
                x - 0.05,
                pz0,
                x + 0.05,
                pz1,
                lot::PAVE + 0.02,
                "hazard",
                9.0,
            );
        }
        // ---- the command tower and the cell block
        self.tower(red);
        self.cell_block(red);
        // ---- floodlights on masts round the north yard
        for (x, z) in [
            (yx0 + 1.2, yz0 + 1.2),
            (yx1 - 1.2, yz0 + 1.2),
            (yx0 + 1.2, 193.0),
            (yx1 - 1.2, 193.0),
            (100.0, 168.0),
        ] {
            self.base_mast(x, z, 9.0);
        }
        // ---- what the game reads
        let cells: Vec<Cell> = (0..CELLS)
            .map(|k| {
                let z0 = CELL_Z0 + k as f32 * (CELL_W + PARTITION);
                let z1 = z0 + CELL_W;
                let (d0, d1) = (z1 - CELL_DOOR[0] - CELL_DOOR[1], z1 - CELL_DOOR[0]);
                Cell {
                    inside: [CELL_X[0], z0, CELL_X[1], z1],
                    // (it swings into the cell: shut, pushing on it from inside shuts it harder,
                    // and only a pull on its bars from inside forces it; its bolt is outside)
                    door: Door {
                        hinge: Vec3::new(CELL_X[1] + BAR / 2.0, 0.0, d0),
                        along: Vec3::Z,
                        out: Vec3::NEG_X,
                        wide: d1 - d0,
                        high: RAIL - 0.05,
                        bolt: Some(Vec3::X),
                    },
                    front: Vec3::new(CELL_X[1] + 1.9, 0.0, (d0 + d1) / 2.0),
                    window: Vec3::new(CELL_X[0], 0.0, (z0 + z1) / 2.0),
                    window_deep: WALL_T,
                }
            })
            .collect();
        let [tx0, tz0, tx1, tz1] = TOWER;
        let gm = (gate[0] + gate[1]) / 2.0;
        let rgm = (RANGE_GATE[0] + RANGE_GATE[1]) / 2.0;
        self.c.base = Some(Base {
            yards: [YARD, RANGE_YARD],
            gates: [
                (
                    Vec3::new(gm, 0.0, yz0 - t / 2.0),
                    Vec3::NEG_Z,
                    gate[1] - gate[0],
                ),
                (
                    Vec3::new(rgm, 0.0, rz0 - t / 2.0),
                    Vec3::NEG_Z,
                    RANGE_GATE[1] - RANGE_GATE[0],
                ),
            ],
            tower: TOWER,
            tower_door: Door {
                hinge: Vec3::new(tx0 - 0.03, 0.0, TOWER_DOOR[0]),
                along: Vec3::Z,
                out: Vec3::NEG_X,
                wide: TOWER_DOOR[1] - TOWER_DOOR[0],
                high: DOOR_HIGH - 0.05,
                bolt: None,
            },
            top: (
                Vec3::new((tx0 + tx1) / 2.0, TOWER_TOP, (tz0 + tz1) / 2.0 - 0.6),
                std::f32::consts::PI,
            ),
            cells,
            table: Vec3::new(
                (TABLE[0] + TABLE[2]) / 2.0,
                TABLE_TOP,
                (TABLE[1] + TABLE[3]) / 2.0,
            ),
            bikes: (0..BIKES)
                .map(|k| {
                    let x = px0 + (px1 - px0) * (k as f32 + 0.5) / BIKES as f32;
                    (Vec3::new(x, 0.0, (pz0 + pz1) / 2.0 + 0.3), 0.0)
                })
                .collect(),
            posts: vec![
                // the main gate's two, inside it a little either side of its middle, facing out (so
                // what comes in passes within reach of one)
                (Vec3::new(gm - 2.5, 0.0, yz0 + 3.0), std::f32::consts::PI),
                (Vec3::new(gm + 2.5, 0.0, yz0 + 3.0), std::f32::consts::PI),
                // the tower's door, facing out from it
                (
                    Vec3::new(tx0 - 2.3, 0.0, TOWER_DOOR[1] + 1.2),
                    -std::f32::consts::FRAC_PI_2,
                ),
                // the range's gate, inside it east of the board, facing out
                (
                    Vec3::new(RANGE_GATE[0] + 3.5, 0.0, rz0 + 3.0),
                    std::f32::consts::PI,
                ),
            ],
            factory_door: Vec3::new(116.0, 0.0, grow::FACTORY[1] - 2.5),
            pad: (
                Vec3::new(HELIPAD[0], 0.0, HELIPAD[1]),
                HELIPAD_HALF,
                HELIPAD_HEADING,
            ),
            rounds: vec![
                // round the north yard's open middle, clear of the cells, the tower and the dock
                vec![
                    Vec3::new(72.0, 0.0, 147.0),
                    Vec3::new(136.0, 0.0, 147.0),
                    Vec3::new(136.0, 0.0, 165.0),
                    Vec3::new(72.0, 0.0, 165.0),
                ],
                // up and down the range's path inside its west wall
                vec![Vec3::new(137.5, 0.0, 60.0), Vec3::new(137.5, 0.0, 92.0)],
            ],
        });
    }

    /// A stretch of the base's wall, `along_x` or along z over `a`, across `c`, with `holes` (from,
    /// to along it) cut to the ground; its cap, and a red line near its top on its outer face (the
    /// side `out` says: -1 the lower x or z).
    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::too_many_arguments)]
    fn base_wall(
        &mut self,
        along_x: bool,
        a: [f32; 2],
        c: [f32; 2],
        holes: &[[f32; 2]],
        windows: &[[f32; 4]],
        out: f32,
        red: &str,
    ) {
        // (a gate's pylons stand either side of its hole: the wall stops at their outer faces)
        let holes: Vec<[f32; 2]> = holes
            .iter()
            .map(|h| [h[0] - 2.0 * PYLON, h[1] + 2.0 * PYLON])
            .collect();
        let holes = &holes[..];
        let hs: Vec<([f32; 4], bool)> = holes
            .iter()
            .map(|h| ([h[0], h[1], 0.0, WALL_H + CAP + 0.01], false))
            .chain(windows.iter().map(|w| (*w, false)))
            .collect();
        self.wall(along_x, a, c, [0.0, WALL_H], &hs, "basewall");
        // the cap, a little proud either side, and the line on the outer face, over each stretch
        // the holes leave
        let mut runs = Vec::new();
        let mut from = a[0];
        let mut sorted: Vec<[f32; 2]> = holes.to_vec();
        sorted.sort_by(|p, q| p[0].total_cmp(&q[0]));
        for h in sorted {
            runs.push([from, h[0]]);
            from = h[1];
        }
        runs.push([from, a[1]]);
        let face = if out < 0.0 { c[0] } else { c[1] };
        for [r0, r1] in runs {
            if r1 - r0 < 0.05 {
                continue;
            }
            let (c0, c1) = (c[0] - 0.05, c[1] + 0.05);
            // (where two walls meet, their caps overlap: those along z sit a centimetre higher, so
            // their tops are not in one plane, D-94)
            let lift = if along_x { 0.0 } else { 0.012 };
            let (l0, l1) = if out < 0.0 {
                (face - 0.015, face)
            } else {
                (face, face + 0.015)
            };
            if along_x {
                self.bx(
                    r0,
                    WALL_H + lift,
                    c0,
                    r1,
                    WALL_H + CAP + lift,
                    c1,
                    "basetrim",
                    3.0,
                );
                self.e_box(STEADY, r0, WALL_H - 0.4, l0, r1, WALL_H - 0.33, l1, red);
            } else {
                self.bx(
                    c0,
                    WALL_H + lift,
                    r0,
                    c1,
                    WALL_H + CAP + lift,
                    r1,
                    "basetrim",
                    3.0,
                );
                self.e_box(STEADY, l0, WALL_H - 0.4, r0, l1, WALL_H - 0.33, r1, red);
            }
        }
    }

    /// A gate in a wall along x at `z` (its line's middle): a pylon either side of the opening
    /// `x` (x0, x1), a gantry across their tops, a red line under it, two lights over the way.
    fn base_gate(&mut self, x: [f32; 2], z: f32, out: f32, red: &str) {
        let p = PYLON;
        for cx in [x[0] - p, x[1] + p] {
            self.bx(cx - p, 0.0, z - p, cx + p, PYLON_H, z + p, "basewall", 3.0);
            self.bx(
                cx - p - 0.05,
                PYLON_H,
                z - p - 0.05,
                cx + p + 0.05,
                PYLON_H + CAP,
                z + p + 0.05,
                "basetrim",
                3.0,
            );
            // (a red line up the pylon's outer face)
            let f = z + out * (p + 0.015);
            let (f0, f1) = if out < 0.0 {
                (f, f + 0.015)
            } else {
                (f - 0.015, f)
            };
            self.e_box(
                STEADY,
                cx - 0.06,
                0.6,
                f0,
                cx + 0.06,
                PYLON_H - 0.6,
                f1,
                red,
            );
        }
        self.bx(
            x[0],
            GANTRY,
            z - 0.45,
            x[1],
            PYLON_H - 0.02,
            z + 0.45,
            "basewall",
            3.0,
        );
        self.e_box(
            STEADY,
            x[0] + 0.2,
            GANTRY - 0.05,
            z - 0.06,
            x[1] - 0.2,
            GANTRY,
            z + 0.06,
            red,
        );
        for k in [0.25f32, 0.75] {
            let lx = x[0] + (x[1] - x[0]) * k;
            self.light(
                lx,
                GANTRY - 0.15,
                z,
                "#eaf2ff",
                1.0,
                12.0,
                STEADY,
                Lo {
                    dir: Some([0.0, -1.0, 0.0]),
                    co: 0.15,
                    ci: 0.6,
                    halo: Some(1.4),
                    ..Lo::default()
                },
            );
        }
    }

    /// The gatehouse inside the main gate (x0, z0, x1, z1): black walls, dark glass all round above
    /// the sill, a doorway toward the gate, a roof with a red line round it.
    fn gatehouse(&mut self, f: [f32; 4], red: &str) {
        let [x0, z0, x1, z1] = f;
        let w = 0.25;
        let (sill, head, top) = (1.0, 2.4, 3.0);
        let glass = |a: f32, b: f32| ([a + 0.3, b - 0.3, sill, head], true);
        // the west wall, toward the gate: the doorway and a window
        self.wall(
            false,
            [z0, z1],
            [x0, x0 + w],
            [0.0, top],
            &[
                ([z0 + 0.6, z0 + 1.6, 0.0, 2.2], false),
                ([z0 + 2.0, z1 - 0.3, sill, head], true),
            ],
            "basewall",
        );
        self.wall(
            false,
            [z0, z1],
            [x1 - w, x1],
            [0.0, top],
            &[glass(z0, z1)],
            "basewall",
        );
        self.wall(
            true,
            [x0 + w, x1 - w],
            [z0, z0 + w],
            [0.0, top],
            &[glass(x0 + w, x1 - w)],
            "basewall",
        );
        self.wall(
            true,
            [x0 + w, x1 - w],
            [z1 - w, z1],
            [0.0, top],
            &[glass(x0 + w, x1 - w)],
            "basewall",
        );
        self.bx(
            x0 - 0.2,
            top,
            z0 - 0.2,
            x1 + 0.2,
            top + 0.25,
            z1 + 0.2,
            "basetrim",
            3.0,
        );
        self.underside(x0 + w, z0 + w, x1 - w, z1 - w, top, "ceiling");
        self.e_box(
            STEADY,
            x0 - 0.215,
            top + 0.08,
            z0 - 0.215,
            x1 + 0.215,
            top + 0.13,
            z0 - 0.2,
            red,
        );
        self.ceiling_light(
            (x0 + x1) / 2.0,
            top,
            (z0 + z1) / 2.0,
            true,
            1.2,
            "#ff6a5a",
            0.5,
            6.0,
        );
    }

    /// The command tower (see the module's note): a plinth, its shaft with fins up its corners, the
    /// door's heavy frame, ramps up the inside walls round and round with a landing at each corner,
    /// the top floor, the leader's room of dark glass a little wider than the shaft, its roof, the
    /// console, the aerial.
    fn tower(&mut self, red: &str) {
        let [x0, z0, x1, z1] = TOWER;
        let w = WALL_T;
        let (ix0, iz0, ix1, iz1) = (x0 + w, z0 + w, x1 - w, z1 - w);
        let top = TOWER_TOP;
        // the plinth round its foot (the door cut through it)
        let p = 0.5;
        for (bx0, bz0, bx1, bz1) in [
            (x0 - p, z0 - p, x1 + p, z0),
            (x0 - p, z1, x1 + p, z1 + p),
            (x1, z0, x1 + p, z1),
            (x0 - p, z0, x0, TOWER_DOOR[0] - 0.4),
            (x0 - p, TOWER_DOOR[1] + 0.4, x0, z1),
        ] {
            self.bx(bx0, 0.0, bz0, bx1, 1.2, bz1, "basetrim", 3.0);
        }
        // the shaft's walls, the door in the west one, up to the leader's room's floor
        self.wall(
            false,
            [z0, z1],
            [x0, x0 + w],
            [0.0, top - 0.3],
            &[([TOWER_DOOR[0], TOWER_DOOR[1], 0.0, DOOR_HIGH], false)],
            "basewall",
        );
        self.wall(
            false,
            [z0, z1],
            [x1 - w, x1],
            [0.0, top - 0.3],
            &[],
            "basewall",
        );
        self.wall(
            true,
            [x0 + w, x1 - w],
            [z0, z0 + w],
            [0.0, top - 0.3],
            &[],
            "basewall",
        );
        self.wall(
            true,
            [x0 + w, x1 - w],
            [z1 - w, z1],
            [0.0, top - 0.3],
            &[],
            "basewall",
        );
        // fins up its corners, a red line up each
        let f = 0.45;
        for (cx, cz) in [(x0, z0), (x1, z0), (x0, z1), (x1, z1)] {
            let (ax, az) = (
                if cx < x1 { -1.0 } else { 1.0 },
                if cz < z1 { -1.0 } else { 1.0 },
            );
            let (fx0, fx1) = if ax < 0.0 {
                (cx - f, cx + 0.6)
            } else {
                (cx - 0.6, cx + f)
            };
            let (fz0, fz1) = if az < 0.0 {
                (cz - f, cz + 0.6)
            } else {
                (cz - 0.6, cz + f)
            };
            self.bx(fx0, 1.2, fz0, fx1, top - 0.3, fz1, "basetrim", 3.0);
            let (lx0, lx1) = if ax < 0.0 {
                (fx0 - 0.015, fx0)
            } else {
                (fx1, fx1 + 0.015)
            };
            let (lz0, lz1) = if az < 0.0 {
                (fz0 - 0.015, fz0)
            } else {
                (fz1, fz1 + 0.015)
            };
            let (mz, mx) = ((fz0 + fz1) / 2.0, (fx0 + fx1) / 2.0);
            self.e_box(STEADY, lx0, 2.0, mz - 0.04, lx1, top - 0.9, mz + 0.04, red);
            self.e_box(STEADY, mx - 0.04, 2.0, lz0, mx + 0.04, top - 0.9, lz1, red);
        }
        // red bands round the shaft every third of the way up
        for k in 1..3 {
            let y = top * k as f32 / 3.0;
            for (lx0, lz0, lx1, lz1) in [
                (x0 - 0.015, z0 + 0.6, x0, z1 - 0.6),
                (x1, z0 + 0.6, x1 + 0.015, z1 - 0.6),
                (x0 + 0.6, z0 - 0.015, x1 - 0.6, z0),
                (x0 + 0.6, z1, x1 - 0.6, z1 + 0.015),
            ] {
                self.e_box(STEADY, lx0, y, lz0, lx1, y + 0.08, lz1, red);
            }
        }
        // the door's heavy frame, proud of the wall, a red line over it
        let (d0, d1) = (TOWER_DOOR[0], TOWER_DOOR[1]);
        self.bx(
            x0 - 0.6,
            0.0,
            d0 - 0.5,
            x0,
            DOOR_HIGH + 0.6,
            d0 - 0.1,
            "basetrim",
            3.0,
        );
        self.bx(
            x0 - 0.6,
            0.0,
            d1 + 0.1,
            x0,
            DOOR_HIGH + 0.6,
            d1 + 0.5,
            "basetrim",
            3.0,
        );
        self.bx(
            x0 - 0.6,
            DOOR_HIGH,
            d0 - 0.1,
            x0,
            DOOR_HIGH + 0.6,
            d1 + 0.1,
            "basetrim",
            3.0,
        );
        self.e_box(
            STEADY,
            x0 - 0.615,
            DOOR_HIGH + 0.25,
            d0 - 0.3,
            x0 - 0.6,
            DOOR_HIGH + 0.33,
            d1 + 0.3,
            red,
        );
        // the ramps, round the inside walls: south going east, east going north, north going
        // west, west going south, and round again; a landing at each corner between
        let wide = 1.4;
        let thick = 0.25;
        let c = CORNER;
        let rise = top / FLIGHTS as f32;
        let corner = |k: usize| -> (f32, f32) {
            // (the corner flight k ends at: south-east, north-east, north-west, south-west)
            match k % 4 {
                0 => (ix1 - c / 2.0, iz0 + c / 2.0),
                1 => (ix1 - c / 2.0, iz1 - c / 2.0),
                2 => (ix0 + c / 2.0, iz1 - c / 2.0),
                _ => (ix0 + c / 2.0, iz0 + c / 2.0),
            }
        };
        for k in 0..FLIGHTS {
            let (h0, h1) = (k as f32 * rise, (k + 1) as f32 * rise);
            let (a, b) = match k % 4 {
                0 => (
                    Vec3::new(ix0 + c, h0, iz0 + wide / 2.0),
                    Vec3::new(ix1 - c, h1, iz0 + wide / 2.0),
                ),
                1 => (
                    Vec3::new(ix1 - wide / 2.0, h0, iz0 + c),
                    Vec3::new(ix1 - wide / 2.0, h1, iz1 - c),
                ),
                2 => (
                    Vec3::new(ix1 - c, h0, iz1 - wide / 2.0),
                    Vec3::new(ix0 + c, h1, iz1 - wide / 2.0),
                ),
                _ => (
                    Vec3::new(ix0 + wide / 2.0, h0, iz1 - c),
                    Vec3::new(ix0 + wide / 2.0, h1, iz0 + c),
                ),
            };
            self.base_ramp(a, b, wide, thick);
            // the landing at the corner it reaches (the last is the top floor's)
            if k + 1 < FLIGHTS {
                let (mx, mz) = corner(k);
                self.bx(
                    mx - c / 2.0,
                    h1 - 0.3,
                    mz - c / 2.0,
                    mx + c / 2.0,
                    h1,
                    mz + c / 2.0,
                    "basetrim",
                    3.0,
                );
            }
            // a light over each landing
            if k % 2 == 1 {
                let (mx, mz) = corner(k);
                self.light(
                    mx,
                    h1 + 2.2,
                    mz,
                    "#ff5a4a",
                    0.45,
                    6.0,
                    STEADY,
                    Lo {
                        halo: Some(0.8),
                        ..Lo::default()
                    },
                );
            }
        }
        // the top floor: all but the strip over the last flight (up the east wall), its corner
        // landing (the north-east) floor
        let last = FLIGHTS - 1;
        debug_assert_eq!(last % 4, 1, "the last flight runs up the east wall");
        let open = ix1 - wide - 0.3;
        self.bx(ix0, top - 0.3, iz0, open, top, iz1, "basetrim", 3.0);
        self.bx(open, top - 0.3, iz1 - c, ix1, top, iz1, "basetrim", 3.0);
        // a rail along the opening's edge
        self.bx(
            open - 0.05,
            top,
            iz0,
            open,
            top + 1.0,
            iz1 - c,
            "metal",
            3.0,
        );
        // the leader's room: a sill wall, dark glass all round, a header and a roof a little wider
        // than the shaft, a red band at its foot
        let o = 0.9;
        let (cx0, cz0, cx1, cz1) = (x0 - o, z0 - o, x1 + o, z1 + o);
        // (its floor a ring round the shaft's inside, whose own top floor it meets)
        self.bx(cx0, top - 0.3, cz0, cx1, top, iz0, "basetrim", 3.0);
        self.bx(cx0, top - 0.3, iz1, cx1, top, cz1, "basetrim", 3.0);
        self.bx(cx0, top - 0.3, iz0, ix0, top, iz1, "basetrim", 3.0);
        self.bx(ix1, top - 0.3, iz0, cx1, top, iz1, "basetrim", 3.0);
        for (along_x, a, c) in [
            (true, [cx0, cx1], [cz0, cz0 + 0.2]),
            (true, [cx0, cx1], [cz1 - 0.2, cz1]),
            (false, [cz0 + 0.2, cz1 - 0.2], [cx0, cx0 + 0.2]),
            (false, [cz0 + 0.2, cz1 - 0.2], [cx1 - 0.2, cx1]),
        ] {
            let (a0, a1) = (a[0], a[1]);
            self.wall(
                along_x,
                a,
                c,
                [top, CAB_ROOF],
                &[([a0 + 0.3, a1 - 0.3, CAB_SILL, CAB_HEAD], true)],
                "basewall",
            );
        }
        self.bx(
            cx0 - 0.4,
            CAB_ROOF,
            cz0 - 0.4,
            cx1 + 0.4,
            CAB_ROOF + 0.35,
            cz1 + 0.4,
            "basetrim",
            3.0,
        );
        self.underside(
            cx0 + 0.2,
            cz0 + 0.2,
            cx1 - 0.2,
            cz1 - 0.2,
            CAB_ROOF,
            "ceiling",
        );
        // (its red bands: one round its foot on its walls, one round the roof's edge; each side's
        // short of the corners, so no band's end lies on a face)
        for (g, y0, y1) in [
            (0.0, top + 0.2, top + 0.32),
            (0.4, CAB_ROOF + 0.12, CAB_ROOF + 0.22),
        ] {
            let (ax0, az0, ax1, az1) = (cx0 - g, cz0 - g, cx1 + g, cz1 + g);
            for (lx0, lz0, lx1, lz1) in [
                (ax0 - 0.015, az0 + 0.03, ax0, az1 - 0.03),
                (ax1, az0 + 0.03, ax1 + 0.015, az1 - 0.03),
                (ax0 + 0.03, az0 - 0.015, ax1 - 0.03, az0),
                (ax0 + 0.03, az1, ax1 - 0.03, az1 + 0.015),
            ] {
                self.e_box(STEADY, lx0, y0, lz0, lx1, y1, lz1, red);
            }
        }
        self.ceiling_light(
            (cx0 + cx1) / 2.0,
            CAB_ROOF,
            (cz0 + cz1) / 2.0 + 1.5,
            true,
            2.0,
            "#ff7a6a",
            0.6,
            8.0,
        );
        // the console the Trump robot stands behind, facing south over the gate
        let (mx, mz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0 - 0.6);
        self.bx(
            mx - 1.4,
            top,
            mz - 1.05,
            mx + 1.4,
            top + 1.0,
            mz - 0.55,
            "basetrim",
            3.0,
        );
        self.e_box(
            STEADY,
            mx - 1.2,
            top + 1.012,
            mz - 1.0,
            mx + 1.2,
            top + 1.03,
            mz - 0.6,
            "#ff4a3a",
        );
        // the aerial on the roof, a red beacon on its top
        let a = CAB_ROOF + 0.35;
        self.bx(
            mx - 0.1,
            a,
            mz - 0.1,
            mx + 0.1,
            a + 7.0,
            mz + 0.1,
            "metal",
            3.0,
        );
        self.light(
            mx,
            a + 7.15,
            mz,
            red,
            0.9,
            12.0,
            BLINK,
            Lo {
                halo: Some(2.6),
                ..Lo::default()
            },
        );
        self.e_box(
            BLINK,
            mx - 0.13,
            a + 7.0,
            mz - 0.13,
            mx + 0.13,
            a + 7.26,
            mz + 0.13,
            red,
        );
    }

    /// A ramp whose top runs from `a` to `b` along its middle, `wide` across, `thick` deep.
    fn base_ramp(&mut self, a: Vec3, b: Vec3, wide: f32, thick: f32) {
        let d = b - a;
        let len = d.length();
        let up = d / len;
        // its frame: x along the slope, y its normal, z across
        let across = up.cross(Vec3::Y).normalize_or_zero();
        let normal = across.cross(up);
        let q = Quat::from_mat3(&glam::Mat3::from_cols(up, normal, across));
        let c = (a + b) / 2.0 - normal * (thick / 2.0);
        self.rbox(c, [len / 2.0, thick / 2.0, wide / 2.0], q, "basetrim");
    }

    /// The cell block against the north yard's west wall (see the module's note): its walls and
    /// partitions, the barred fronts with their doorways, the roof with its canopy, the table.
    fn cell_block(&mut self, red: &str) {
        let [x0, x1] = CELL_X;
        let n = CELLS as f32;
        let z_end = CELL_Z0 + n * CELL_W + (n - 1.0) * PARTITION;
        let p = PARTITION;
        // the end walls and the partitions, from the west wall to the bars
        self.bx(
            x0,
            0.0,
            CELL_Z0 - 0.4,
            x1 + BAR,
            CELL_H,
            CELL_Z0,
            "basewall",
            3.0,
        );
        self.bx(
            x0,
            0.0,
            z_end,
            x1 + BAR,
            CELL_H,
            z_end + 0.4,
            "basewall",
            3.0,
        );
        for k in 1..CELLS {
            let z = CELL_Z0 + k as f32 * (CELL_W + p) - p;
            self.bx(x0, 0.0, z, x1 + BAR, CELL_H, z + p, "basewall", 3.0);
        }
        // each front: a bottom rail, bars up to the top rail, the header over it to the roof; its
        // doorway at the north end
        for k in 0..CELLS {
            let za = CELL_Z0 + k as f32 * (CELL_W + p);
            let zb = za + CELL_W;
            let d0 = zb - CELL_DOOR[0] - CELL_DOOR[1];
            let (bx0, bx1) = (x1, x1 + BAR);
            self.bx(bx0, RAIL, za, bx1, RAIL + 0.12, zb, "basetrim", 3.0);
            self.bx(bx0, RAIL + 0.12, za, bx1, CELL_H, zb, "basewall", 3.0);
            self.bx(bx0, 0.0, za, bx1, 0.08, d0 - 0.1, "basetrim", 3.0);
            // (a stile each side of the doorway, the door's latch post and its hinge post)
            self.bx(bx0, 0.0, d0 - 0.1, bx1, RAIL, d0 - 0.06, "basetrim", 3.0);
            self.bx(bx0, 0.0, zb - CELL_DOOR[0], bx1, RAIL, zb, "basetrim", 3.0);
            let bars = ((d0 - 0.06 - za) / BAR_EVERY).floor() as usize;
            for i in 0..bars {
                let z = za + BAR_EVERY * (i as f32 + 0.5);
                self.bx(
                    bx0,
                    0.08,
                    z - BAR / 2.0,
                    bx1,
                    RAIL,
                    z + BAR / 2.0,
                    "basetrim",
                    3.0,
                );
            }
            // a light in the cell
            self.ceiling_light(
                (x0 + x1) / 2.0,
                CELL_H,
                (za + zb) / 2.0,
                false,
                1.0,
                "#d8e4ff",
                0.35,
                5.0,
            );
        }
        // the roof and its canopy over the fronts, a red line along its edge
        self.bx(
            x0,
            CELL_H,
            CELL_Z0 - 0.6,
            CANOPY_X,
            CELL_H + 0.25,
            z_end + 0.6,
            "basetrim",
            3.0,
        );
        self.underside(x0, CELL_Z0, CANOPY_X, z_end, CELL_H, "ceiling");
        self.e_box(
            STEADY,
            CANOPY_X,
            CELL_H + 0.08,
            CELL_Z0 - 0.6,
            CANOPY_X + 0.015,
            CELL_H + 0.15,
            z_end + 0.6,
            red,
        );
        for k in 0..CELLS {
            let z = CELL_Z0 + k as f32 * (CELL_W + p) + CELL_W / 2.0;
            self.ceiling_light(
                (x1 + CANOPY_X) / 2.0 + 0.3,
                CELL_H,
                z,
                false,
                1.2,
                "#eaf0ff",
                0.6,
                7.0,
            );
        }
        // the table before the first cell's bars
        let [tx0, tz0, tx1, tz1] = TABLE;
        self.bx(tx0, 0.0, tz0, tx1, TABLE_TOP, tz1, "counter", 3.0);
    }

    /// A floodlight's mast at (x, z), its lamp `h` m up lighting the ground round it.
    fn base_mast(&mut self, x: f32, z: f32, h: f32) {
        self.bx(x - 0.1, 0.0, z - 0.1, x + 0.1, h, z + 0.1, "metal", 3.0);
        self.bx(
            x - 0.35,
            h,
            z - 0.2,
            x + 0.35,
            h + 0.25,
            z + 0.2,
            "basetrim",
            3.0,
        );
        self.light(
            x,
            h - 0.1,
            z,
            "#eef4ff",
            1.2,
            22.0,
            STEADY,
            Lo {
                dir: Some([0.0, -1.0, 0.0]),
                co: 0.05,
                ci: 0.5,
                halo: Some(2.0),
                ..Lo::default()
            },
        );
    }
}
