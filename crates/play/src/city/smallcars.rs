//! The small cars' bays in the car lot (D-109): the wagon, the hatch, the mini and the tuk tuk, in
//! the south row past the four jeeps, facing north across the aisle as theirs do, 6 m apart and
//! 7 m deep, their lines and the square at each front corner painted as theirs. No wheel stops:
//! a solid added to a finished place moves every body made after it (AGENTS.md), and the truck
//! bay (D-53) has none either. The crash yard's wall stands past the last of them.
//!
//! Nothing here draws from the town's random numbers.

use super::*;

/// The small cars, in order along the south row, and the hint's names.
const SMALL: [(&str, &str); 4] = [
    ("wagon", "station wagon"),
    ("hatch", "hatchback"),
    ("mini", "mini"),
    ("tuktuk", "tuk tuk"),
];

/// How far apart the bays are, how deep, how far in from the street the row begins, and which
/// of the south row's places the first is (the jeeps have 0 to 3).
const PITCH: f32 = 6.0;
const DEPTH: f32 = 7.0;
const FRONT: f32 = 3.0;
const FIRST: usize = 4;

impl Gen {
    /// The small cars' bays in the car lot `lot` (x0, z0, x1, z1), their backs on its south
    /// edge, facing north, their lines at `y` (the lot's paving).
    pub(super) fn small_bays(&mut self, lot: [f32; 4], y: f32) -> Vec<Bay> {
        let [x0, z0, _, _] = lot;
        let back = z0 + 0.5;
        let front = back + DEPTH;
        let line = y + 0.01;
        let mut bays = Vec::new();
        for (k, (model, name)) in SMALL.iter().enumerate() {
            let i = FIRST + k;
            let cx = x0 + FRONT + PITCH * (i as f32 + 0.5);
            // its lines: the one it shares with the bay before was drawn by that one (the
            // jeeps' row's last drew its right-hand one, D-94)
            self.flat(
                cx + PITCH / 2.0 - 0.07,
                back,
                cx + PITCH / 2.0 + 0.07,
                front,
                line,
                "stripe",
                9.0,
            );
            // where E brings a fresh one: a square painted at its front corner on the street's
            // side, as every bay's
            let (px, pz) = (cx - PITCH / 2.0 + 0.9, front - 0.35);
            self.flat(
                px - 0.45,
                pz - 0.45,
                px + 0.45,
                pz + 0.45,
                line,
                "hazard",
                9.0,
            );
            bays.push(Bay {
                model,
                name,
                at: [cx, lot::BASE, back + DEPTH / 2.0],
                heading: 0.0,
                spot: [px, lot::BASE, pz],
                lines: Some([cx - PITCH / 2.0, back, cx + PITCH / 2.0, front]),
            });
        }
        bays
    }
}
