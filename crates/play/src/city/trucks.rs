//! The car lot's truck bay (D-53): the dually, 8.9 m from its plow's point to its tail since
//! D-69 (7.9 before) and 3 m across the plow, is too big for the lot's bays (6 m apart, 7 m
//! deep), so it stands in one of its own in the north row past the muscle car, between the cargo
//! van's bay and the pickup's (`lot::EAST_ROW`): 7 m across and 10 m deep, so the plow's point
//! stands inside its front line (at 9 m deep it stood past it, D-41's addition), its lines
//! painted as theirs are, no wheel stop, and a square painted at its front corner as theirs. Its
//! lines are drawn their full depth here, the van's east line and the pickup's west line with
//! them.
//!
//! Nothing here draws from the town's random numbers.

use super::*;

/// How wide the truck bay is and how deep, and how far the dually's box's middle (its plow's
/// point to its tail) stands ahead of its frame's, so the truck stands in the middle of its bay.
const WIDE: f32 = 7.0;
const DEEP: f32 = 10.0;
const AHEAD: f32 = 0.88;

impl Gen {
    /// The truck bay in the car lot `lot` (x0, z0, x1, z1), its back on the lot's north edge,
    /// facing south across the aisle, its lines at `y` (the lot's paving).
    pub(super) fn truck_bay(&mut self, lot: [f32; 4], y: f32) -> Bay {
        let [_, _, x1, z1] = lot;
        let (west, east) = east_row("dually", x1);
        debug_assert!((east - west - WIDE).abs() < 0.01);
        let (cx, back, into) = ((west + east) / 2.0, z1 - 0.5, -1.0f32);
        let front = back + into * DEEP;
        let line = y + 0.01;
        for sx in [west, east] {
            self.flat(
                sx - 0.07,
                front.min(back),
                sx + 0.07,
                front.max(back),
                line,
                "stripe",
                9.0,
            );
        }
        // where E brings a fresh one: a square painted at the bay's front corner on the
        // street's side, as the other bays'
        let (px, pz) = (west + 0.9, front - into * 0.35);
        self.flat(
            px - 0.45,
            pz - 0.45,
            px + 0.45,
            pz + 0.45,
            line,
            "hazard",
            9.0,
        );
        Bay {
            model: "dually",
            name: "dually",
            at: [cx, lot::BASE, back + into * (DEEP / 2.0 - AHEAD)],
            heading: 180.0,
            spot: [px, lot::BASE, pz],
            lines: Some([west, front.min(back), east, front.max(back)]),
        }
    }
}
