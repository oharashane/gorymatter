//! The work trucks' bays in the car lot (D-118): the pickup and the cargo van, in the north row,
//! facing south across the aisle as that row does, either side of the dually's truck bay (D-53):
//! the van's between the muscle car's bay (D-110) and the truck bay, the pickup's between the
//! truck bay and the sports saloon's (D-117), each 5 m across and 7 m deep (`lot::EAST_ROW`,
//! D-41's addition: they had stood in the 3.5 m and 3 m gaps there between lines that were not
//! theirs). Their side lines are their neighbours' (two lines in one place fight, D-94): the
//! van's the muscle car's east line and the truck bay's west line, the pickup's the truck bay's
//! east line and the saloon's west line. A square painted at each one's front corner on the
//! street's side, where E brings a fresh one (D-41). No wheel stops: a solid added to a finished
//! place moves every body made after it (AGENTS.md).
//!
//! Nothing here draws from the town's random numbers.

use super::*;

/// The work trucks, the hint's names, and how far each one's box's middle stands from its frame's
/// (to its left, ahead), so each stands in the middle of its bay: the van's side step and sliding
/// door's rail on its right, the pickup's bull bar ahead.
const WORK: [(&str, &str, f32, f32); 2] = [
    ("van", "cargo van", -0.105, -0.025),
    ("pickup", "pickup", 0.0, 0.065),
];

/// How deep the bays are, and how far in from a side line the square at the front corner is.
const DEPTH: f32 = 7.0;
const SQUARE_IN: f32 = 0.7;

impl Gen {
    /// The work trucks' bays in the car lot `lot` (x0, z0, x1, z1), their backs on its north
    /// edge, facing south, their squares at `y` (the lot's paving).
    pub(super) fn work_bays(&mut self, lot: [f32; 4], y: f32) -> Vec<Bay> {
        let [_, _, x1, z1] = lot;
        let back = z1 - 0.5;
        let front = back - DEPTH;
        let line = y + 0.01;
        let mut bays = Vec::new();
        for (model, name, left, ahead) in WORK {
            let (west, east) = east_row(model, x1);
            let cx = (west + east) / 2.0;
            // where E brings a fresh one: a square painted at its front corner on the street's
            // side, as every bay's
            let (px, pz) = (west + SQUARE_IN, front + 0.35);
            self.flat(
                px - 0.45,
                pz - 0.45,
                px + 0.45,
                pz + 0.45,
                line,
                "hazard",
                9.0,
            );
            // (facing south, its left is -x and its front -z)
            bays.push(Bay {
                model,
                name,
                at: [cx + left, lot::BASE, (back + front) / 2.0 + ahead],
                heading: 180.0,
                spot: [px, lot::BASE, pz],
                lines: Some([west, front, east, back]),
            });
        }
        bays
    }
}
