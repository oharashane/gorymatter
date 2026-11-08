//! The school bus's bay (D-111): the bus is 11.8 m from bumper to bumper, too long for the lot's
//! bays (6 m apart, 7 m deep) or the truck bay (10 m deep), so it stands in one of its own beside
//! the lot, facing +z, its folding door on its right toward the street on the lot's -x side, 2.7 m
//! in from the lot's street edge as it stood in the middle of town. There it stood in the lot's
//! open north half where the block gave the lot that half (seed 1987's; another seed's had a
//! parking lot there, and no bus); at the dealership (D-128) it stands south of the lot, in front
//! of its south row, and every town has it. Lines painted either side of it as the bays' are,
//! from half a metre behind its tail to half a metre past its nose (until D-41's addition they
//! were drawn as if it faced -z, and its tail stood 1.9 m out past them), and a square painted at
//! its front corner on the lot's side where E brings a fresh one.
//!
//! Nothing here draws from the town's random numbers.

use super::*;

/// Where the bus stands against the lot: its middle (the frame's centre, between its axles) this
/// far in from the lot's street edge and this far south of the lot's south edge, facing +Z; and
/// its length from that middle to its bumpers, m.
const IN: f32 = 2.7;
const SOUTH: f32 = 18.0;
const AHEAD: f32 = 4.75;
const BEHIND: f32 = 7.1;
/// The bay's width across, m.
const WIDE: f32 = 3.8;

impl Gen {
    /// The bus bay beside the car lot `lot` (x0, z0, x1, z1), its lines at `y` (the lot's
    /// paving).
    pub(super) fn bus_bay(&mut self, lot: [f32; 4], y: f32) -> Bay {
        let (cx, cz) = (lot[0] + IN, lot[1] - SOUTH);
        // (its front to the north, its back to the south; the door on its right, -x)
        let (z0, z1) = (cz - BEHIND - 0.5, cz + AHEAD + 0.5);
        let line = y + 0.01;
        for sx in [cx - WIDE / 2.0, cx + WIDE / 2.0] {
            self.flat(sx - 0.07, z0, sx + 0.07, z1, line, "stripe", 9.0);
        }
        // where E brings a fresh one: at its front corner on the lot's side (its door's is by
        // the lot's edge)
        let (px, pz) = (cx + WIDE / 2.0 + 0.6, z1 - 0.9);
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
            at: [cx, lot::BASE, cz],
            heading: 0.0,
            spot: [px, lot::BASE, pz],
            lines: Some([cx - WIDE / 2.0, z0, cx + WIDE / 2.0, z1]),
        }
    }
}
