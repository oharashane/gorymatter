//! The north straight of the ring highway a bridge (D-140; the owner, 2026-11-10: "turn the north
//! part of the highway into a bridge so that you can access the bldgs under the highway").
//!
//! - **How it rises** (`bridge_lift`): from where each north corner ends, a half cosine up over
//!   `BRIDGE_RAMP` m to `BRIDGE_UP`, level between. The road, its lines, its barrier, its lamps,
//!   the sound wall with its cap and posts all stand on `road_y`, which carries the lift, so they
//!   go up with it as they are.
//! - **The ramps** are the last `HW_EASE` m of the straight each end, where the corners' slant
//!   comes in (`BRIDGE_OPEN` m from the middle and out): filled solid to the ground, as the banked
//!   corners are (`banked_grid` lifts their rows), with a retaining face on the town's side.
//! - **The open span** between them is a deck `BRIDGE_DECK` m thick on piers, open under: the
//!   band north of the town runs through under it to the race track's grass and the pits
//!   (`pits.rs`). Its top is a surface as the banked road's is (driven on as drawn), solid down
//!   to its underside (hulls, as under the banked road); its underside, its two edges and the
//!   ramps' ends are drawn faces. A barrier stands along its inner edge, as the outer one does.
//! - **Under it**: dirt where the pits' paving does not reach, piers in rows across it where the
//!   pits leave room, lamps under the deck by the piers.
//!
//! Nothing here draws from the town's random numbers.

use super::*;

/// Where piers stand under the open span (x), each row two columns across the deck at
/// `PIER_ACROSS` m out from its inner edge: in the gaps between the stand (x −80 to −52), race
/// control (−6 to 4), the pit boxes (−26.5 to 26.5), the two streets that run on under it to the
/// pits (x ±41, their kerbs 16 m apart) and the way from the garage to the pit lane (x 71 to 87,
/// D-140's addition), and clear of the pit lane (outside the deck's outer 4 m).
const PIERS: [f32; 6] = [-90.0, -50.5, -30.5, 30.5, 50.5, 90.0];
/// (two to a row since D-140's fourth addition, under the deck's two edges, its middle one gone;
/// the owner, 2026-11-12: "let's remove some of the support beams under the high way bridge")
const PIER_ACROSS: [f32; 2] = [0.8, 20.6];
const PIER_HALF: f32 = 0.5;
/// The deck's rows along the open span are about this far apart (m).
const ROW: f32 = 2.0;

impl Gen {
    /// A surface through `rows` of points (each row the same count), every triangle turned to
    /// face `want`, drawn as `s`.
    pub(super) fn grid_surface(&mut self, rows: &[Vec<Vec3>], want: Vec3, s: &str) {
        let w = rows[0].len() as u32;
        let v: Vec<[f32; 3]> = rows
            .iter()
            .flat_map(|r| {
                r.iter().map(|p| {
                    let m = |a: f32| (a * 1000.0).round() / 1000.0;
                    [m(p.x), m(p.y), m(p.z)]
                })
            })
            .collect();
        let at = |i: u32| Vec3::from(v[i as usize]);
        let mut t = Vec::new();
        for i in 0..rows.len() as u32 - 1 {
            for j in 0..w - 1 {
                let (p00, p10) = (i * w + j, (i + 1) * w + j);
                for tri in [[p00, p10, p10 + 1], [p00, p10 + 1, p00 + 1]] {
                    let n = (at(tri[1]) - at(tri[0])).cross(at(tri[2]) - at(tri[0]));
                    t.push(if n.dot(want) < 0.0 {
                        [tri[0], tri[2], tri[1]]
                    } else {
                        tri
                    });
                }
            }
        }
        self.c.parts.push(Part::Surface {
            v,
            t,
            lift: 0.0,
            s: s.into(),
        });
    }

    /// The bridge (see the module's note), the highway's inner edge `h0` m from the middle and its
    /// shelf `shelf` m out (past the sound wall).
    pub(super) fn bridge(&mut self, h0: f32, shelf: f32) {
        let open = BRIDGE_OPEN;
        let at = |x: f32, d: f32, y: f32| Vec3::new(x, y, h0 + d);
        let m = (2.0 * open / ROW).ceil() as usize;
        let xs: Vec<f32> = (0..=m)
            .map(|i| -open + 2.0 * open * i as f32 / m as f32)
            .collect();
        let lift = |x: f32| bridge_lift(Vec3::new(x, 0.0, h0 + 1.0));
        // ---- the deck: its top (the road and the shelf to past the wall), solid to its underside
        let row = |x: f32, ds: &[f32], under: f32| -> Vec<Vec3> {
            ds.iter().map(|&d| at(x, d, lift(x) - under)).collect()
        };
        let road: Vec<Vec<Vec3>> = xs.iter().map(|&x| row(x, &[0.0, HW_WIDTH], 0.0)).collect();
        let edge: Vec<Vec<Vec3>> = xs
            .iter()
            .map(|&x| row(x, &[HW_WIDTH, shelf], 0.0))
            .collect();
        // (the banked road's surfaces are drawn a little over where they collide: so is this)
        for (rows, s) in [(road, "asphalt"), (edge, "dirt")] {
            self.grid_surface(&rows, Vec3::Y, s);
            if let Some(Part::Surface { lift, .. }) = self.c.parts.last_mut() {
                *lift = 0.025;
            }
        }
        for w in xs.windows(2) {
            for (d0, d1) in [(0.0, HW_WIDTH), (HW_WIDTH, shelf)] {
                let mut pts = Vec::new();
                for &x in w {
                    for d in [d0, d1] {
                        pts.push(at(x, d, lift(x) - SOLID_UNDER).into());
                        pts.push(at(x, d, lift(x) - BRIDGE_DECK).into());
                    }
                }
                self.c.solids.push(pts);
            }
        }
        // its underside, its two edges, and the ramps' ends where they meet it
        let under: Vec<Vec<Vec3>> = xs
            .iter()
            .map(|&x| row(x, &[0.0, shelf], BRIDGE_DECK))
            .collect();
        self.grid_surface(&under, -Vec3::Y, "concrete");
        for (d, n) in [(0.0, -Vec3::Z), (shelf, Vec3::Z)] {
            let face: Vec<Vec<Vec3>> = xs
                .iter()
                .map(|&x| vec![at(x, d, lift(x) - BRIDGE_DECK), at(x, d, lift(x))])
                .collect();
            self.grid_surface(&face, n, "concrete");
        }
        for side in [-1.0f32, 1.0] {
            let x = side * open;
            let face: Vec<Vec<Vec3>> = [0.0, shelf]
                .iter()
                .map(|&d| vec![at(x, d, 0.0), at(x, d, lift(x) - BRIDGE_DECK)])
                .collect();
            self.grid_surface(&face, Vec3::X * -side, "concrete");
        }
        // ---- the ramps' faces on the town's side, from the ground up to the road's inner edge
        for side in [-1.0f32, 1.0] {
            let n = (HW_EASE / ROW).ceil() as usize;
            let face: Vec<Vec<Vec3>> = (0..=n)
                .map(|i| {
                    let x = side * (open + HW_EASE * i as f32 / n as f32);
                    vec![at(x, 0.0, 0.0), at(x, 0.0, lift(x))]
                })
                .collect();
            self.grid_surface(&face, -Vec3::Z, "concrete");
        }
        // (with the corners level, nothing else fills the ramps: their top and their solid here)
        if self.c.bank == 0.0 {
            for side in [-1.0f32, 1.0] {
                let n = (HW_EASE / ROW).ceil() as usize;
                let xr: Vec<f32> = (0..=n)
                    .map(|i| side * (open + HW_EASE * i as f32 / n as f32))
                    .collect();
                let top: Vec<Vec<Vec3>> = xr
                    .iter()
                    .map(|&x| row(x, &[0.0, HW_WIDTH, shelf], 0.0))
                    .collect();
                self.grid_surface(&top, Vec3::Y, "asphalt");
                let face: Vec<Vec<Vec3>> = xr
                    .iter()
                    .map(|&x| vec![at(x, shelf, 0.0), at(x, shelf, lift(x))])
                    .collect();
                self.grid_surface(&face, Vec3::Z, "concrete");
                for w in xr.windows(2) {
                    let mut pts = Vec::new();
                    for &x in w {
                        for d in [0.0, shelf] {
                            pts.push(at(x, d, lift(x) - SOLID_UNDER).into());
                            pts.push(at(x, d, -8.0).into());
                        }
                    }
                    self.c.solids.push(pts);
                }
            }
        }
        // ---- the barrier along its inner edge, standing on it as the outer one does
        let foot = HW_BARRIER.0;
        // (2 cm in from the deck's edge, so its face and the deck's never share a place)
        let pieces: Vec<(Vec3, Vec3)> = ring_pieces(&self.c, foot / 2.0 + 0.02, 3.5)
            .into_iter()
            .filter(|(a, b)| {
                let m = (*a + *b) / 2.0;
                m.z > HW_CORNER && m.x.abs() < HW_CORNER
            })
            .collect();
        for (i, (a, b)) in pieces.into_iter().enumerate() {
            let (a, b) = (
                a + Vec3::Y * self.c.road_y(a),
                b + Vec3::Y * self.c.road_y(b),
            );
            let skin = if i % 2 == 1 {
                [0.01, 0.01, 0.0]
            } else {
                [0.0; 3]
            };
            self.along3(a, b, foot, -0.2, HW_BARRIER.1, 0.04, "concrete", skin);
        }
        // ---- under it: dirt where the pits' paving does not reach (their span, `track::PITS`),
        // the piers, a lamp under the deck at each row of them
        let pits = track::PITS_HALF;
        for (x0, x1) in [(-open, -pits), (pits, open)] {
            self.flat(x0, h0, x1, h0 + shelf, 0.0, "dirt", 3.0);
        }
        for &x in &PIERS {
            let y = lift(x) - BRIDGE_DECK;
            for &d in &PIER_ACROSS {
                self.bx(
                    x - PIER_HALF,
                    0.0,
                    h0 + d - PIER_HALF,
                    x + PIER_HALF,
                    y,
                    h0 + d + PIER_HALF,
                    "concrete",
                    3.0,
                );
            }
            self.light(
                x,
                y - 0.3,
                h0 + (PIER_ACROSS[0] + PIER_ACROSS[1]) / 2.0,
                "#ffb070",
                1.2,
                14.0,
                STEADY,
                Lo {
                    dir: Some([0.0, -1.0, 0.0]),
                    co: 0.3,
                    ci: 0.75,
                    halo: Some(1.2),
                    ..Lo::default()
                },
            );
        }
    }
}
