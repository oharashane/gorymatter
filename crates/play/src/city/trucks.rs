//! The car lot's truck bay (D-53): the dually, 8.9 m from its plow's point to its tail since
//! D-69 (7.9 before) and 3 m across the plow, is too big for the lot's bays (6 m apart, 7 m
//! deep), so it stands in one of its own on the lot's north edge, past the others, between the
//! floodlights at x 4 and 16: 7 m across and 9 m deep, its lines painted as theirs are, no
//! wheel stop, and a placard as theirs. Its plow's point stands 0.3 m past the bay's front line.
//!
//! Nothing here draws from the town's random numbers.

use super::*;

/// How wide the truck bay is, how deep, and how far its truck's middle stands from its back.
const WIDE: f32 = 7.0;
const DEEP: f32 = 9.0;
const IN: f32 = 4.0;

impl Gen {
    /// The truck bay in the car lot `lot` (x0, z0, x1, z1), its back on the lot's north edge,
    /// facing south across the aisle, its lines at `y` (the lot's paving).
    pub(super) fn truck_bay(&mut self, lot: [f32; 4], y: f32) -> Bay {
        let [_, _, x1, z1] = lot;
        let (cx, back, into) = (x1 - 20.0, z1 - 0.5, -1.0f32);
        let front = back + into * DEEP;
        let line = y + 0.004;
        for sx in [cx - WIDE / 2.0, cx + WIDE / 2.0] {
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
        // the placard: a post at the bay's front corner on the street's side, its board facing
        // the aisle
        let (px, pz) = (cx - WIDE / 2.0 + 0.9, front - into * 0.35);
        self.bx(
            px - 0.05,
            0.15,
            pz - 0.05,
            px + 0.05,
            1.1,
            pz + 0.05,
            "steel",
            3.0,
        );
        self.bx(
            px - 0.85,
            1.05,
            pz - 0.04 * into - 0.02,
            px + 0.85,
            1.95,
            pz - 0.04 * into + 0.02,
            "signboard",
            3.0,
        );
        self.c.signs.push(Sign {
            x: px,
            y: 1.5,
            z: pz + into * 0.01,
            nx: 0.0,
            nz: into,
            w: 1.6,
            h: 0.8,
            text: "DUALLY".into(),
            color: "#ffd23a".into(),
            state: "board".into(),
            ch: STEADY,
            sub: "lifted diesel 4x4 on six tyres, a V-plow: clears a road".into(),
        });
        Bay {
            model: "dually",
            name: "dually",
            at: [cx, 0.15, back + into * IN],
            heading: 180.0,
            placard: [px, 0.15, pz],
        }
    }
}
