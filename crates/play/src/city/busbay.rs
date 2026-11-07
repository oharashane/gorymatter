//! The school bus's bay (D-111): the bus is 11.8 m from bumper to bumper, too long for the lot's
//! bays (6 m apart, 7 m deep) or the truck bay (10 m deep), so it stands in one of its own in the
//! lot's open north half, along its west edge, facing +z, its folding door on its right toward
//! the street. Clear of the open spot play's tests use at (-15, 10) and what they set round it
//! (the footing's wall 50 m across 2.45 m beyond it, the wand's line aimed at a wall 35 m off
//! along +z, its sedan set 8 m to the side and 9 m on), and of a car sent at the north row's
//! floodlights from the north. Lines painted either side of it as the bays' are, from half a metre
//! behind its tail to half a metre past its nose (until D-41's addition they were drawn as if it
//! faced -z, and its tail stood 1.9 m out past them), and a square painted at its front corner on
//! the lot's side where E brings a fresh one. A town whose block did not give the lot its north half (another
//! seed's: a parking lot stood there) has no room for it, and no bus: the south row past the
//! jeeps is the small cars' (D-109).
//!
//! Nothing here draws from the town's random numbers.

use super::*;

/// Where the bus stands: its middle (the frame's centre, between its axles), facing +Z, and its
/// length from that middle to its bumpers, m.
const AT: [f32; 2] = [-27.3, 21.0];
const AHEAD: f32 = 4.75;
const BEHIND: f32 = 7.1;
/// The bay's width across, m.
const WIDE: f32 = 3.8;

impl Gen {
    /// The bus bay in the car lot's north half, if the lot's `ground` has it, its lines at `y`
    /// (the lot's paving).
    pub(super) fn bus_bay(&mut self, ground: &[[f32; 4]], y: f32) -> Option<Bay> {
        let [cx, cz] = AT;
        // (its front to the north, its back to the south; the door on its right, -x)
        let (z0, z1) = (cz - BEHIND - 0.5, cz + AHEAD + 0.5);
        let room = [
            cx - WIDE / 2.0 - 0.5,
            z0 - 0.5,
            cx + WIDE / 2.0 + 1.2,
            z1 + 0.5,
        ];
        let north = ground
            .iter()
            .any(|r| r[0] <= room[0] && r[1] <= room[1] && r[2] >= room[2] && r[3] >= room[3]);
        if !north {
            return None;
        }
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
        Some(Bay {
            model: "bus",
            name: "school bus",
            at: [cx, 0.15, cz],
            heading: 0.0,
            spot: [px, 0.15, pz],
            lines: Some([cx - WIDE / 2.0, z0, cx + WIDE / 2.0, z1]),
        })
    }
}
