//! The work trucks' bays in the car lot (D-118): the pickup and the cargo van, in the north row past
//! the dually's truck bay (D-53), facing south across the aisle as that row does, 6 m apart and 7 m
//! deep, their lines and the square at each front corner painted as every bay's. No wheel stops: a
//! solid added to a finished place moves every body made after it (AGENTS.md). The truck bay's
//! line on its east side is the first bay's west line (two lines in one place fight, D-94); the
//! floodlight between them stands behind their backs, the crash yard's poles past the second.
//!
//! Nothing here draws from the town's random numbers.

use super::*;

/// The work trucks, in order along the row from the truck bay, and the hint's names.
const WORK: [(&str, &str); 2] = [("pickup", "pickup"), ("van", "cargo van")];

/// How far apart the bays are, how deep, and how far each vehicle's middle stands from its back;
/// the first bay's west line, from the lot's east edge (the truck bay's east line, D-53).
const PITCH: f32 = 6.0;
const DEPTH: f32 = 7.0;
const IN: f32 = 4.0;
const FIRST_LINE: f32 = 16.5;

impl Gen {
    /// The work trucks' bays in the car lot `lot` (x0, z0, x1, z1), their backs on its north
    /// edge, facing south, their lines at `y` (the lot's paving).
    pub(super) fn work_bays(&mut self, lot: [f32; 4], y: f32) -> Vec<Bay> {
        let [_, _, x1, z1] = lot;
        let back = z1 - 0.5;
        let front = back - DEPTH;
        let line = y + 0.01;
        let mut bays = Vec::new();
        for (k, (model, name)) in WORK.iter().enumerate() {
            let cx = x1 - FIRST_LINE + PITCH * (k as f32 + 0.5);
            // its east line (its west one is the truck bay's or the bay before's)
            self.flat(
                cx + PITCH / 2.0 - 0.07,
                front,
                cx + PITCH / 2.0 + 0.07,
                back,
                line,
                "stripe",
                9.0,
            );
            // where E brings a fresh one: a square painted at its front corner on the street's
            // side, as every bay's
            let (px, pz) = (cx - PITCH / 2.0 + 0.9, front + 0.35);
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
