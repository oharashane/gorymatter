//! The billboard downtown (D-126; the owner, 2026-11-07: "let's move the death score and some
//! stats to a billboard downtown"): a big screen in a dark frame on two steel posts, on the
//! middle block's sidewalk, its face to the street, where the deaths board and a few of the
//! world's numbers are shown (`play::screen`).
//!
//! - **Where**: the first clear place of a short list round the middle block (the town's
//!   centre: the car lot, the hospital, the open paving), on the sidewalk 0.9 m out from the
//!   block's edge, so it stands off the roadway and clear of the lamp posts (2.4 m out), facing
//!   the street. Clear means its posts, its frame and its screen meet nothing the town stands
//!   there (a building's face, a booth, a barrel, a lamp, a sign, a glow, a light), with the
//!   room the raised places keep, and 10 m from where you start. The west side's north end, by
//!   the start street, is tried first. Nothing here draws from the town's random numbers.
//! - **What it is**: a thing that moves and breaks (D-102, `Thing::Billboard`): one body, welded
//!   to the ground between its posts, held harder than a lamp's post; a truck at speed brings it
//!   down, and then its screen and its light go dark as a lamp's does. Its glass is shot out by
//!   a round (`play::screen`), the frame standing.
//! - **The screen** is a sign of state `screen` the page draws from the rows the server sends
//!   (`Sign::screen` is which screen); its light and halo are the sign's colour.
//!
//! Its parts stand among the town's (made after the highway, the outskirts and the ramps,
//! before the hospital and the other places whose parts are counted from the end of the list),
//! lifted out with the other things; the game makes it at the first step after the raised
//! places (`Game::make_billboard`), so every body made before it is made as it was. The places
//! made after it in the town (the hospital, the chargers, the range, the alleys, the raised
//! places) keep clear of it by their own checks or stand elsewhere; the test holds it to every
//! part.

use super::raised::{Aabb, InTheWay};
use super::*;

/// The screen: its picture's width and height (m, 4:3) and its colour, which its light and halo
/// take.
pub const SCREEN_W: f32 = 6.4;
pub const SCREEN_H: f32 = 4.8;
pub const SCREEN_COLOR: &str = "#5ad0ff";
/// The frame round it (m): across, up, deep, and its bottom's height over the ground.
const FRAME_W: f32 = 7.0;
const FRAME_H: f32 = 5.4;
const FRAME_D: f32 = 0.7;
const FRAME_Y0: f32 = 4.6;
/// The two posts: square, this much across; their middles this far apart.
const POST: f32 = 0.3;
const POST_SPAN: f32 = 3.6;
/// How far out from the block's edge the posts' middles stand on the sidewalk, and the
/// sidewalk's top they stand on.
const OUT: f32 = 0.9;
const STAND: f32 = KERB_HEIGHT;
/// The screen's face stands this far off the frame's.
const GLASS: f32 = 0.02;

/// The billboard as made: its footprint on the ground (x0, z0, x1, z1), its boxes, where its
/// screen's middle is and which way it faces, and where it is held.
#[derive(Clone, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct BillboardMark {
    pub rect: [f32; 4],
    pub boxes: Vec<Aabb>,
    pub screen: Vec3,
    pub out: Vec3,
    pub anchor: Vec3,
}

/// A place to try: the side's corner it is measured from, the way along it, the way out of the
/// block, and how far along the middle stands.
#[derive(Clone, Copy)]
struct Try {
    start: Vec3,
    along: Vec3,
    out: Vec3,
    at: f32,
}

/// The boxes of a billboard whose posts' middles stand either side of `c` (on the ground),
/// facing `out` with `along` across it: the two posts, then the frame, then the screen's slab
/// (as thin as the frame's face it stands off).
fn boxes_at(c: Vec3, along: Vec3, out: Vec3) -> Vec<Aabb> {
    let bx = |centre: Vec3, half_along: f32, y0: f32, y1: f32, half_out: f32| -> Aabb {
        let e = along.abs() * half_along + out.abs() * half_out;
        [
            centre.x - e.x,
            y0,
            centre.z - e.z,
            centre.x + e.x,
            y1,
            centre.z + e.z,
        ]
    };
    let mut v = vec![
        bx(
            c - along * (POST_SPAN / 2.0),
            POST / 2.0,
            STAND,
            FRAME_Y0 + 0.2,
            POST / 2.0,
        ),
        bx(
            c + along * (POST_SPAN / 2.0),
            POST / 2.0,
            STAND,
            FRAME_Y0 + 0.2,
            POST / 2.0,
        ),
        bx(
            c,
            FRAME_W / 2.0,
            FRAME_Y0,
            FRAME_Y0 + FRAME_H,
            FRAME_D / 2.0,
        ),
    ];
    let face = c + out * (FRAME_D / 2.0 + GLASS);
    let mid = FRAME_Y0 + FRAME_H / 2.0;
    v.push(bx(
        face,
        SCREEN_W / 2.0,
        mid - SCREEN_H / 2.0,
        mid + SCREEN_H / 2.0,
        0.01,
    ));
    v
}

impl Gen {
    /// The billboard (see the module's note) on the middle block `middle` (`sw` its sidewalks'
    /// width; where its site has set it down, D-180's stage 4), where it first stands clear.
    pub(super) fn billboard(&mut self, middle: [f32; 4], site: super::sites::Site, sw: f32) {
        let [x0, z0, x1, z1] = middle;
        let _ = sw;
        // (the west side by the start street first, from its north end; then the north side
        // from its west end; then the east and the south)
        let mut tries = Vec::new();
        for (start, along, out) in [
            (Vec3::new(x0, 0.0, z1), -Vec3::Z, -Vec3::X),
            (Vec3::new(x0, 0.0, z1), Vec3::X, Vec3::Z),
            (Vec3::new(x1, 0.0, z1), -Vec3::Z, Vec3::X),
            (Vec3::new(x0, 0.0, z0), Vec3::X, -Vec3::Z),
        ] {
            let len = if along.x != 0.0 { x1 - x0 } else { z1 - z0 };
            // (round the block where its site set it down, D-180's stage 4: in its frame)
            for at in [5.5, 25.0, 35.0, len - 5.5] {
                tries.push(Try {
                    start: site.point(start),
                    along: site.way(along),
                    out: site.way(out),
                    at,
                });
            }
        }
        // (and then every 4 m along each side, for a turned town whose corners stand otherwise,
        // D-180's stage 4b: the first tries are the town's as it always was)
        for k in 0..tries.len() / 4 {
            let t = tries[k * 4];
            let len = if t.along.x.abs() > 0.5 {
                x1 - x0
            } else {
                z1 - z0
            };
            let mut at = 9.5;
            while at < len - 5.0 {
                tries.push(Try { at, ..t });
                at += 4.0;
            }
        }
        let way = InTheWay::of(&self.c);
        for t in tries {
            let c = t.start + t.along * t.at + t.out * OUT;
            let boxes = boxes_at(c, t.along, t.out);
            if !boxes.iter().all(|b| way.clear_box(*b, STAND)) {
                continue;
            }
            self.make_billboard(c, t.along, t.out, boxes);
            return;
        }
        eprintln!("city: no clear place for the billboard round the middle block");
    }

    /// The billboard's parts, light, halo and screen about `c`, a thing held at `c`: its posts
    /// and frame from `things/billboard.toml` (D-127), facing `out`.
    fn make_billboard(&mut self, c: Vec3, along: Vec3, out: Vec3, boxes: Vec<Aabb>) {
        let start = self.mark();
        self.place(
            "billboard",
            c,
            Quat::from_rotation_y(out.x.atan2(out.z)),
            &[],
            None,
            None,
        );
        // the screen, a sign the page draws from the server's rows, its face off the frame's
        let mid = FRAME_Y0 + FRAME_H / 2.0;
        let face = c + out * (FRAME_D / 2.0 + GLASS) + Vec3::Y * mid;
        let screen = self.c.signs.iter().filter(|s| s.screen.is_some()).count();
        self.c.signs.push(Sign {
            x: face.x,
            y: face.y,
            z: face.z,
            nx: out.x,
            nz: out.z,
            w: SCREEN_W,
            h: SCREEN_H,
            text: String::new(),
            color: SCREEN_COLOR.into(),
            state: "screen".into(),
            ch: STEADY,
            sub: String::new(),
            screen: Some(screen),
        });
        // its glow: a soft halo off its face (small and dim, so it does not sit over the words
        // up close), and a light out in front of it, down onto the sidewalk and the road (baked
        // in the town until the billboard falls, D-102)
        let halo = face + out * 0.5;
        let dim = rgb(SCREEN_COLOR).map(|c| c * 0.45);
        self.halo(halo.x, halo.y, halo.z, dim, 4.5, STEADY);
        let l = face + out * 1.6 - Vec3::Y * 0.6;
        let dir = (out - Vec3::Y * 0.7).normalize();
        self.light(
            l.x,
            l.y,
            l.z,
            SCREEN_COLOR,
            1.6,
            16.0,
            STEADY,
            Lo {
                dir: Some(dir.into()),
                co: 0.1,
                ci: 0.6,
                halo: Some(0.0),
                ..Lo::default()
            },
        );
        self.thing(start, Thing::Billboard, Some(c));
        let fp = &boxes[2];
        self.c.billboard = Some(BillboardMark {
            rect: [
                fp[0].min(boxes[0][0]),
                fp[2].min(boxes[0][2]),
                fp[3].max(boxes[1][3]),
                fp[5].max(boxes[1][5]),
            ],
            boxes,
            screen: face,
            out,
            anchor: c,
        });
        let _ = along;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEEDS: [u32; 9] = [1987, 7, 1, 2, 3, 42, 777, 2024, 2026];

    /// Every seed's town has the billboard: on a sidewalk of the middle block (off the roadway),
    /// inside no building and meeting no part of the town, a thing with its screen, its light
    /// and its halo; where it stands, printed.
    #[test]
    fn the_billboard_stands_in_every_town() {
        for seed in SEEDS {
            let c = generate(seed);
            let m = c
                .billboard
                .as_ref()
                .unwrap_or_else(|| panic!("seed {seed}: no billboard"));
            eprintln!(
                "BILLBOARD seed {seed}: screen at ({:.1}, {:.1}, {:.1}) facing ({:.0}, {:.0}), held at ({:.1}, {:.2}, {:.1})",
                m.screen.x,
                m.screen.y,
                m.screen.z,
                m.out.x,
                m.out.z,
                m.anchor.x,
                m.anchor.y,
                m.anchor.z
            );
            // on the middle block's sidewalk: within 3 m of its edge, outside it (the block
            // lies between the two main streets, 11 m in from each one's middle)
            let (a, b) = (c.streets[1] + 11.0, c.streets[2] - 11.0);
            let block = [a, a, b, b];
            let band = [
                block[0] - 3.0,
                block[1] - 3.0,
                block[2] + 3.0,
                block[3] + 3.0,
            ];
            let r = m.rect;
            assert!(
                r[0] >= band[0] && r[1] >= band[1] && r[2] <= band[2] && r[3] <= band[3],
                "seed {seed}: {r:?} off the middle block's sidewalk"
            );
            let inside = r[0] > block[0] && r[2] < block[2] && r[1] > block[1] && r[3] < block[3];
            assert!(!inside, "seed {seed}: {r:?} inside the block");
            // its own parts are the thing's
            let t = c
                .things
                .iter()
                .find(|t| t.kind == Thing::Billboard)
                .expect("the billboard among the things");
            assert_eq!(t.made.parts.1 - t.made.parts.0, 3);
            assert_eq!(t.made.signs.1 - t.made.signs.0, 1);
            assert_eq!(t.made.lights.1 - t.made.lights.0, 1);
            assert_eq!(t.anchor, Some(m.anchor));
            let s = &c.signs[t.made.signs.0];
            assert_eq!((s.state.as_str(), s.screen), ("screen", Some(0)));
            // in no building, touching no other part above the ground
            let own = t.made.parts.0..t.made.parts.1;
            for (i, p) in c.parts.iter().enumerate() {
                if own.contains(&i) {
                    continue;
                }
                let Some(o) = raised::aabb(p) else { continue };
                if o[4] <= KERB_HEIGHT + 0.06 {
                    continue;
                }
                for b in &m.boxes {
                    let apart = b[0] >= o[3]
                        || b[3] <= o[0]
                        || b[1] >= o[4]
                        || b[4] <= o[1]
                        || b[2] >= o[5]
                        || b[5] <= o[2];
                    assert!(
                        apart,
                        "seed {seed}: the billboard's {b:?} meets part {i} {o:?}"
                    );
                }
            }
        }
    }
}
