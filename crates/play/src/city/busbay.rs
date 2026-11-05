//! The school bus's bay (D-111): the bus is 11.8 m from bumper to bumper, too long for the lot's
//! bays (6 m apart, 7 m deep) or the truck bay (9 m deep), so it stands in one of its own in the
//! lot's open north half, 5 m behind the north row's floodlights (a car sent at one from the north
//! starts clear of it), facing east (+X), its folding door on its right toward the open ground. Lines painted either side of it as the bays' are, and a square
//! painted at its front corner on the door's side where E brings a fresh one. A town whose block
//! did not give the lot its north half (another seed's: a parking lot stood there) has it along the
//! south edge past the jeeps instead, its door toward the aisle.
//!
//! Nothing here draws from the town's random numbers.

use super::*;

/// Where the bus stands: its middle (the frame's centre, between its axles) and its length from
/// that middle to its bumpers, m; and where, when the lot has no north half.
const AT: [f32; 2] = [-15.0, 7.5];
const ELSE_AT: [f32; 2] = [8.0, -26.0];
const AHEAD: f32 = 4.75;
const BEHIND: f32 = 7.1;
/// The bay's width across, m.
const WIDE: f32 = 3.8;

impl Gen {
    /// The bus bay in the car lot's north half, if the lot's `ground` has it, its lines at `y`
    /// (the lot's paving).
    pub(super) fn bus_bay(&mut self, ground: &[[f32; 4]], y: f32) -> Bay {
        let room = [
            AT[0] - BEHIND - 1.0,
            AT[1] - WIDE / 2.0 - 1.2,
            AT[0] + AHEAD + 1.0,
            AT[1] + WIDE / 2.0 + 1.2,
        ];
        let north = ground
            .iter()
            .any(|r| r[0] <= room[0] && r[1] <= room[1] && r[2] >= room[2] && r[3] >= room[3]);
        let [cx, cz] = if north { AT } else { ELSE_AT };
        let line = y + 0.01;
        let (x0, x1) = (cx - BEHIND - 0.5, cx + AHEAD + 0.5);
        for sz in [cz - WIDE / 2.0, cz + WIDE / 2.0] {
            self.flat(x0, sz - 0.07, x1, sz + 0.07, line, "stripe", 9.0);
        }
        // where E brings a fresh one: at its front corner on the door's side (its right, +z
        // facing east)
        let (px, pz) = (x1 - 0.9, cz + WIDE / 2.0 + 0.6);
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
            model: "bus",
            name: "school bus",
            at: [cx, 0.15, cz],
            heading: 90.0,
            spot: [px, 0.15, pz],
        }
    }
}
