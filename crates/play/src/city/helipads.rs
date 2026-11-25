//! The helipads (D-138; the owner, 2026-11-08: "the pad should be lit from the ground, and another
//! pad on top of a building in town, and also on the hospital, and it should heal people who
//! land"; then: "landing only on hospital pad is healing, not others").
//!
//! - **Where**: the helicopter's own on the dealership's showroom's roof (D-152, `heli::PAD`; on
//!   the open ground north of the town until then, D-134);
//!   one on the corner building's walk-out roof (D-131), the one roof in the town you can walk up
//!   to (its stair), flat inside its parapet, in the middle of the town on the street you start
//!   in; and one on the hospital's roof (D-80), flat inside its parapet, between the red cross's
//!   board at its front and the cooling plant at its back. Each roof is solid concrete under the
//!   pad and lower than the rotor everywhere it turns (a parapet 1.1 m or 0.6 m high, the plant
//!   1.3 m, a bench 0.75 m; the rotor's 2.6 m up), so the pad needs nothing physical of its
//!   own: its paint is the game's (`heli::make_pad`), drawn and never a body.
//! - **Lit from the ground**: a floodlight low at each corner, aimed in and down at the pad's
//!   middle, and green lamps round its edge every 3 m, as a heliport's are. The floods are town
//!   lights, baked by the page as every lamp is (no light added to the page's frame) and in the
//!   town's light map (`dark.rs`); a roof's reach less than its height, so none reaches the street
//!   under it. The edge lamps are glowing boxes and halos only.
//! - **Made after everything** (after the race track): nothing here is a body or draws from the
//!   town's random numbers, and the lights, glows and halos go on the ends of their lists, so
//!   nothing made before them moves.

use super::*;

/// A helipad: its middle on its floor (x, y, z), half its side (m), and the heading a helicopter
/// stands on it at (degrees, 0 along +Z).
#[derive(Clone, Copy, Debug)]
pub struct Helipad {
    pub at: [f32; 3],
    pub half: f32,
    pub heading: f32,
    pub name: &'static str,
    /// Whether a landing on it heals who is aboard: the hospital's alone (the owner, 2026-11-08:
    /// "landing only on hospital pad is healing, not others").
    pub heals: bool,
}

/// The corner building's roof pad: in the middle of the roof's depth (z −28.75 to −15.25 inside
/// the parapet), its nose east toward the stair's head (x −4.6 on): the disc stays 6.6 m short of
/// the head's wall and 2.5 m inside the parapet, the benches and the plant's box off the pad.
pub const CORNER_PAD: [f32; 2] = [-15.0, -22.0];
/// Half the corner building's roof pad's side: its roof is 13.5 m across inside its parapet (the
/// hospital's pad painted on its roof is `hospital::PAD_HALF`, D-140's addition).
pub const ROOF_HALF: f32 = 4.5;
/// The floods' light: warm white, its strength and range (a roof's range under its height).
const FLOOD: &str = "#fff0d6";
const FLOOD_I: f32 = 1.6;
const FLOOD_R: [f32; 2] = [17.0, 8.5];
/// The edge lamps: their colour, and the most between two along a side (m).
const EDGE: &str = "#4dff6a";
const EDGE_STEP: f32 = 3.0;

impl Gen {
    /// The three helipads and their lights (see the module's note): the helicopter's when it has
    /// a home, the two roofs' when the town has its hospital and its corner building.
    pub(super) fn helipads(&mut self) {
        if self.c.homes.iter().any(|h| h.kind == homes::HomeKind::Heli) {
            let [x, z] = crate::heli::PAD;
            self.helipad(Helipad {
                at: [x, crate::heli::PAD_Y, z],
                half: crate::heli::PAD_HALF,
                heading: crate::heli::HEADING,
                name: "on the dealership's roof",
                heals: false,
            });
        }
        if let Some(h) = &self.c.hospital {
            // (on its roof, bigger since D-140's addition)
            let at = h.pad;
            self.helipad(Helipad {
                at,
                half: hospital::PAD_HALF,
                // (turned with the hospital's site, D-180's stage 4b addition)
                heading: self.c.sites.hospital.heading(0.0),
                name: "on the hospital's roof",
                heals: true,
            });
        }
        if self.c.corner_parts > 0 {
            // (where the middle block's site set the corner building down, the town's turn with
            // it, D-180's stage 4: its lights stood where it was built until then)
            let [x, z] = CORNER_PAD;
            let site = self.c.sites.middle;
            self.helipad(Helipad {
                at: site.at([x, corner::F[3], z]),
                half: ROOF_HALF,
                heading: site.heading(90.0),
                name: "on the corner building's roof",
                heals: false,
            });
        }
    }

    /// One pad's lights, and the pad noted for the game.
    fn helipad(&mut self, pad: Helipad) {
        let [x, y, z] = pad.at;
        let h = pad.half;
        let roof = y > 1.0;
        // (a roof's floods reach less than its height, as the page reaches a light, `r * 1.15`, so
        // none lights the ground under it: the dealership's roof is 6.45 m up, D-152)
        let r = if roof {
            FLOOD_R[1].min(y / 1.15 - 0.2)
        } else {
            FLOOD_R[0]
        };
        // a flood at each corner, 0.7 m out from it and 0.45 m up, aimed at the pad's middle
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let lamp = Vec3::new(x + sx * (h + 0.5), y + 0.45, z + sz * (h + 0.5));
            let dir = (Vec3::new(x, y, z) - lamp).normalize();
            self.e_box(
                STEADY,
                lamp.x - 0.15,
                lamp.y - 0.1,
                lamp.z - 0.15,
                lamp.x + 0.15,
                lamp.y + 0.1,
                lamp.z + 0.15,
                FLOOD,
            );
            self.light(
                lamp.x,
                lamp.y,
                lamp.z,
                FLOOD,
                FLOOD_I,
                r,
                STEADY,
                Lo {
                    dir: Some(dir.into()),
                    co: 0.45,
                    ci: 0.85,
                    halo: Some(1.4),
                    ..Lo::default()
                },
            );
        }
        // the green lamps round its edge, 5 cm over the floor (clear of the ground and the roofs drawn
        // a few centimetres proud of where they collide)
        let n = (2.0 * h / EDGE_STEP).ceil() as i32;
        for side in 0..4 {
            for i in 0..n {
                let t = -h + 2.0 * h * i as f32 / n as f32;
                let (ex, ez) = match side {
                    0 => (t, -h),
                    1 => (h, t),
                    2 => (-t, h),
                    _ => (-h, -t),
                };
                let (ex, ez) = (x + ex, z + ez);
                self.e_box(
                    STEADY,
                    ex - 0.07,
                    y + 0.05,
                    ez - 0.07,
                    ex + 0.07,
                    y + 0.17,
                    ez + 0.07,
                    EDGE,
                );
                self.halo(ex, y + 0.2, ez, rgb(EDGE), 0.7, STEADY);
            }
        }
        self.c.helipads.push(pad);
    }
}
