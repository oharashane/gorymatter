//! Where the sports saloon and the rally car stand (D-117).
//!
//! - **The saloon** in the car lot's north row, past the pickup's bay beyond the truck bay (D-53,
//!   D-118): the row's last bay (`lot::EAST_ROW`), 5 m across and 7 m deep, facing south across
//!   the aisle, its lines painted either side (its west line the pickup's east line) and a square
//!   at its front corner on the street's side where E brings a fresh one (D-41). Its east line
//!   stands a metre short of the crash yard's poles at x 26. No wheel stop: a solid added to a
//!   finished place moves every body made after it (AGENTS.md).
//! - **The rally car** at the trailhead where the east street runs out of town onto the off-road
//!   ground (D-54: the dirt track starts there), beside the jeep parked at it, facing in, on the
//!   flat ground short of the track; a square painted beside its tail where E brings a fresh one.
//!   It is one of the lot's bays as far as the game goes (E at its square, the shop's list), though
//!   it stands far from the lot; a town with no outskirts has none.
//!
//! Both are made at the first step after the school bus (`lot::MADE_LAST`), so every body made
//! before them is made as it was. Nothing here draws from the town's random numbers.

use super::*;

/// How deep the lot's bays are (`lot.rs`'s), and how far in from its west line the saloon's square
/// at its front corner is (the work trucks' 5 m bays' own, `workbays.rs`).
const DEPTH: f32 = 7.0;
const SQUARE_IN: f32 = 0.7;
/// The rally car's place against the trailhead (its middle across from the street's middle, and
/// on from the trailhead toward the town), and its square's against the car's middle.
const RALLY_AT: [f32; 2] = [3.5, 2.0];
const RALLY_SPOT: [f32; 2] = [2.2, 3.0];

impl Gen {
    /// The saloon's bay in the car lot `lot` (x0, z0, x1, z1), its back on the lot's north edge,
    /// facing south, its lines at `y` (the lot's paving).
    pub(super) fn saloon_bay(&mut self, lot: [f32; 4], y: f32) -> Bay {
        let [_, _, x1, z1] = lot;
        let (west, east) = east_row("saloon", x1);
        let (cx, back, into) = ((west + east) / 2.0, z1 - 0.5, -1.0f32);
        let front = back + into * DEPTH;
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
        let (px, pz) = (west + SQUARE_IN, front - into * 0.35);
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
            model: "saloon",
            name: "sports saloon",
            at: [cx, lot::BASE, back + into * DEPTH / 2.0],
            heading: 180.0,
            spot: [px, lot::BASE, pz],
            lines: Some([west, front.min(back), east, front.max(back)]),
        }
    }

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
