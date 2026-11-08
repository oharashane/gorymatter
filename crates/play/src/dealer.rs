//! The car dealership on the outskirts at work (D-128; the owner, 2026-11-07: "let's move the car
//! lot selection to a car dealership on outskirts, autoshop should change to fix and color only,
//! dealership can create on demand though"). The lot's bays and their squares are `lot.rs`'s as
//! they were; the terminal that builds a car is `shop.rs`'s (`open_dealer`, `order`); here, the
//! showroom's solids and the pylon and the flags, made at the first step after everything else.

use super::*;

impl Game {
    /// The dealership's solid parts (`city::City::dealer_parts`, the town's last), static, and
    /// its pylon and flags, held where they stand: made at the first step after everything else,
    /// the sun switch's post included, so every body made before them is made as it was (the
    /// rule of D-66, D-100 and D-116).
    pub(crate) fn make_dealer(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // (`PLAY_NO_DEALER=1` leaves its bodies out, for comparing a scene whose dice they turn,
        // as `PLAY_NO_SUN` does the sun switch's, D-125: the e-bike rider's zombie, D-128)
        if std::env::var_os("PLAY_NO_DEALER").is_some() {
            self.dealer_things.clear();
            return Ok(());
        }
        let n = self.city.dealer_parts;
        // (the race track's come after them, D-129)
        let len = self.city.parts.len() - self.city.track_parts;
        let mut solids = 0;
        for p in &self.city.parts[len - n..len] {
            if let Some((shape, c, q)) = breakables::static_shape(p)? {
                self.world.create_body(
                    &shape,
                    &BodySettings::new_static()
                        .position(v3(c))
                        .rotation(q.into())
                        .friction(0.8),
                )?;
                solids += 1;
            }
        }
        let things = std::mem::take(&mut self.dealer_things);
        let held = things.len();
        for t in things {
            self.build_thing(&t, None)?;
        }
        if let Some(d) = &self.city.dealer {
            println!(
                "play: the dealership at ({:.1}, {:.1}) to ({:.1}, {:.1}): {solids} solid parts, {held} things",
                d.ground[0], d.ground[1], d.ground[2], d.ground[3]
            );
        }
        Ok(())
    }
}
