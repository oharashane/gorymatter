//! The work trucks' bays in the car lot (D-118): the pickup and the cargo van, in the north row,
//! facing south across the aisle as that row does, each in the gap between two bays already painted
//! there: the van between the muscle car's bay and the dually's truck bay (D-110, D-53), 3.5 m
//! across, the pickup between the truck bay and the sports saloon's (D-117), 3 m across. Their
//! lines are those bays' (two lines in one place fight, D-94); the floodlights at x 4 and 16 stand
//! behind their backs. Too narrow for a square beside the nose, each has its square painted on the
//! aisle just ahead of its nose, where E brings a fresh one (D-41). No wheel stops: a solid added
//! to a finished place moves every body made after it (AGENTS.md).
//!
//! Nothing here draws from the town's random numbers.

use super::*;

/// The work trucks, their gaps' lines from the lot's east edge (west, east), and the hint's names.
const WORK: [(&str, f32, f32, &str); 2] = [
    ("van", 27.0, 23.5, "cargo van"),
    ("pickup", 16.5, 13.5, "pickup"),
];

/// How deep the bays are, and how far each vehicle's middle stands from its back.
const DEPTH: f32 = 7.0;
const IN: f32 = 4.0;

impl Gen {
    /// The work trucks' bays in the car lot `lot` (x0, z0, x1, z1), their backs on its north
    /// edge, facing south, their squares at `y` (the lot's paving).
    pub(super) fn work_bays(&mut self, lot: [f32; 4], y: f32) -> Vec<Bay> {
        let [_, _, x1, z1] = lot;
        let back = z1 - 0.5;
        let front = back - DEPTH;
        let line = y + 0.01;
        let mut bays = Vec::new();
        for (model, west, east, name) in WORK {
            let cx = x1 - (west + east) / 2.0;
            // where E brings a fresh one: a square on the aisle just ahead of its nose
            let (px, pz) = (cx, front - 0.5);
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
                at: [cx, 0.15, back - IN],
                heading: 180.0,
                spot: [px, 0.15, pz],
            });
        }
        bays
    }
}
