//! Where the rally car stands (D-117; the sports saloon, its bay in the car lot's north row until
//! D-131, is in the dealership's showroom now, `homes.rs`).
//!
//! - **The rally car** at the trailhead where the east street runs out of town onto the off-road
//!   ground (D-54: the dirt track starts there), beside the jeep parked at it, facing in, on the
//!   flat ground short of the track; a square painted beside its tail where E brings a fresh one.
//!   It is one of the lot's bays as far as the game goes (E at its square, the shop's list), though
//!   it stands far from the lot; a town with no outskirts has none.
//!
//! It is made at the first step in its turn among the lot's (`lot::MADE_LAST`), so every body
//! made before it is made as it was. Nothing here draws from the town's random numbers.

use super::*;

/// The rally car's place against the trailhead (its middle across from the street's middle, and
/// on from the trailhead toward the town), and its square's against the car's middle.
const RALLY_AT: [f32; 2] = [3.5, 2.0];
const RALLY_SPOT: [f32; 2] = [2.2, 3.0];

impl Gen {
    /// The rally car's place at the trailhead (`Outskirts::trailhead`), added to the car lot's
    /// bays, if the town has both.
    pub(super) fn rally_bay(&mut self) {
        let Some(th) = self.c.outskirts.as_ref().map(|o| o.trailhead) else {
            return;
        };
        if self.c.lot.is_none() {
            return;
        }
        // (facing in: south, onto the track, as the jeep parked there)
        let (cx, cz) = (th.x + RALLY_AT[0], th.z + RALLY_AT[1]);
        let (px, pz) = (cx + RALLY_SPOT[0], cz + RALLY_SPOT[1]);
        self.flat(
            px - 0.45,
            pz - 0.45,
            px + 0.45,
            pz + 0.45,
            0.035,
            "hazard",
            9.0,
        );
        if let Some(lot) = self.c.lot.as_mut() {
            lot.bays.push(Bay {
                model: "rally",
                name: "rally car",
                at: [cx, 0.0, cz],
                heading: 180.0,
                spot: [px, 0.0, pz],
                lines: None,
            });
        }
    }
}
