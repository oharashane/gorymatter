//! Charging posts for the cyber truck's battery (D-74): one at the car lot by the cyber
//! truck's bay, one on the auto shop's forecourt. A post is a plinth, a dark pillar with a
//! green strip up its face, a holstered plug and a small lit board on top saying what it is;
//! it is solid, as the town's other boxes are. The page pulses its strip and draws a cable
//! from its plug while a vehicle charges at it (`play::battery`).
//!
//! The lot and the shop say where theirs stand (`charger`); the posts are built after
//! everything else but the shooting range (`charger_posts`), and the game makes their solid
//! parts last of all (`Game::make_chargers`), so the town's parts and bodies are made as they
//! were before them. Nothing here draws from the town's random numbers.
//!
//! Two more stand in the race track's pit stop since D-167 (the owner, 2026-11-14: "there should
//! be a charging station in the pit stop", then "there should be two pitt chargers, and they
//! should be along the pit path (so you can go into pit, charge, and go quickly), so probably
//! along the barrier"): the same post, against the pit wall on the lane's side, at the middle of
//! each of two bays painted along it (`Pits::charge`), facing the lane. They are the last two of
//! `chargers`; their parts are the town's very last (`pit_chargers`, `City::pit_charger_parts`,
//! the end of the race track's), and the game makes their solids at the very end of its first
//! step (`Game::make_pit_charger`), so every body made before them keeps its number.

use super::*;

/// A charging post: its foot, the way its face looks along the ground (a unit x, z along an
/// axis), and where its cable leaves it.
#[derive(Serialize, Clone, Debug)]
pub struct Charger {
    pub at: [f32; 3],
    pub face: [f32; 2],
    pub plug: [f32; 3],
}

/// The pillar's half sizes: along its face's look, across it.
const DEEP: f32 = 0.14;
const WIDE: f32 = 0.22;
/// Its top, and the strip up its face (its foot and top).
const TOP: f32 = 1.75;
const STRIP: [f32; 2] = [0.55, 1.55];
/// The plug's height, and how far out of the pillar's middle the cable leaves.
const PLUG_UP: f32 = 1.05;
const PLUG_OUT: f32 = 0.2;

impl Gen {
    /// A charging post to stand at (`x`, `z`) on ground at `y`, its face looking along
    /// (`nx`, `nz`) (one of them 0, the other ±1).
    pub(super) fn charger(&mut self, x: f32, z: f32, y: f32, nx: f32, nz: f32) {
        self.c.chargers.push(Charger {
            at: [x, y, z],
            face: [nx, nz],
            plug: [
                x + nx * PLUG_OUT - nz * 0.13,
                y + PLUG_UP,
                z + nz * PLUG_OUT + nx * 0.13,
            ],
        });
    }

    /// The posts said, built; their parts counted (`City::charger_parts`).
    pub(super) fn charger_posts(&mut self) {
        let before = self.c.parts.len();
        for c in self.c.chargers.clone() {
            let ([x, y, z], [nx, nz]) = (c.at, c.face);
            self.post(x, z, y, nx, nz);
        }
        self.c.charger_parts = self.c.parts.len() - before;
    }

    /// The pit stop's charging bays and their posts (D-167, see the module's note): each bay's
    /// outline painted as the pit boxes' are, its post between its wall-side line and the pit
    /// wall at its middle, facing south across it to the lane. Called after the race track, their
    /// parts the last of all.
    pub(super) fn pit_chargers(&mut self) {
        let Some(bays) = self.c.pits.as_ref().map(|p| p.charge.clone()) else {
            return;
        };
        for [x0, z0, x1, z1] in bays {
            self.outline([x0, z0, x1, z1], 0.15, 0.025, "stripe");
            let (x, z) = ((x0 + x1) / 2.0, z1 + pits::CHARGE_WALL - pits::CHARGE_POST);
            self.charger(x, z, 0.0, 0.0, -1.0);
            self.post(x, z, 0.0, 0.0, -1.0);
        }
    }

    /// One post's parts.
    fn post(&mut self, x: f32, z: f32, y: f32, nx: f32, nz: f32) {
        // a box `f` deep along the face's look, `s` wide across it, `y0` to `y1`, its middle
        // `out` along the look from the pillar's
        let along_x = nx != 0.0;
        let span = |out: f32, f: f32, s: f32| {
            let (cx, cz) = (x + nx * out, z + nz * out);
            if along_x {
                (cx - f, cz - s, cx + f, cz + s)
            } else {
                (cx - s, cz - f, cx + s, cz + f)
            }
        };
        let (a, b, c, d) = span(0.0, DEEP + 0.08, WIDE + 0.1);
        self.bx(a, y, b, c, y + 0.15, d, "concrete", 3.0);
        let (a, b, c, d) = span(0.0, DEEP, WIDE);
        self.bx(a, y + 0.15, b, c, y + TOP, d, "metal", 3.0);
        let (a, b, c, d) = span(0.0, DEEP + 0.02, WIDE + 0.02);
        self.bx(a, y + TOP, b, c, y + TOP + 0.05, d, "steel", 3.0);
        // the strip up its face, lit
        let (a, b, c, d) = span(DEEP + 0.005, 0.006, 0.035);
        self.e_box(STEADY, a, y + STRIP[0], b, c, y + STRIP[1], d, "#22c86a");
        // the plug in its holster on the face, beside the strip
        let (sx, sz) = (-nz * 0.13, nx * 0.13);
        let (a, b, c, d) = span(DEEP + 0.04, 0.04, 0.045);
        self.bx(
            a + sx,
            y + PLUG_UP - 0.08,
            b + sz,
            c + sx,
            y + PLUG_UP + 0.08,
            d + sz,
            "tyre",
            3.0,
        );
        // a small board over it, lit, saying what it is
        let (a, b, c, d) = span(0.0, 0.03, 0.5);
        self.bx(a, y + TOP + 0.1, b, c, y + TOP + 0.5, d, "signboard", 3.0);
        self.c.signs.push(Sign {
            // (a centimetre off the board: at half a centimetre the two fought, D-94)
            x: x + nx * 0.04,
            y: y + TOP + 0.3,
            z: z + nz * 0.04,
            nx,
            nz,
            w: 0.95,
            h: 0.36,
            text: "CHARGE".into(),
            color: "#38ff9c".into(),
            state: "lit".into(),
            ch: STEADY,
            sub: String::new(),
            screen: None,
        });
    }
}
