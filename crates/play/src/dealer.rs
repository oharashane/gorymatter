//! The car dealership on the outskirts at work (D-128; the owner, 2026-11-07: "let's move the car
//! lot selection to a car dealership on outskirts, autoshop should change to fix and color only,
//! dealership can create on demand though"). The lot's bays and their squares are `lot.rs`'s as
//! they were; the terminal that builds a car is `shop.rs`'s (`open_dealer`, `order`); here, the
//! showroom's solids and the pylon and the flags, made at the first step after everything else.

use super::*;

impl Game {
    /// The places made last of all (`city::City::last_parts`, the town's last: the dealership's,
    /// D-128, and the corner building's, D-131), static, and their things (the dealership's pylon
    /// and flags, held where they stand; the corner building's furniture, free where it stands):
    /// made at the first step after everything else, the sun switch's post included, so every
    /// body made before them is made as it was (the rule of D-66, D-100 and D-116).
    pub(crate) fn make_last(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // (`PLAY_NO_DEALER=1` leaves all their bodies out, for comparing a scene whose dice they
        // turn, as `PLAY_NO_SUN` does the sun switch's, D-125: the e-bike rider's zombie, D-128;
        // `PLAY_NO_CORNER=1` the corner building's alone and the police made late, D-131)
        if std::env::var_os("PLAY_NO_DEALER").is_some() {
            self.last_things.clear();
            return Ok(());
        }
        let no_corner = std::env::var_os("PLAY_NO_CORNER").is_some();
        let n = self.city.last_parts;
        // (the race track's come after them, D-129; the court house's are the last of them and
        // are made at the end of the first step, D-146)
        let len = self.city.parts.len() - self.city.track_parts;
        let end = len - self.city.court_parts;
        let end = if no_corner {
            end - self.city.corner_parts
        } else {
            end
        };
        let mut solids = 0;
        for p in &self.city.parts[len - n..end] {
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
        let mut things = std::mem::take(&mut self.last_things);
        if no_corner {
            things.retain(|t| matches!(t.kind, city::Thing::Flag | city::Thing::Pylon));
        }
        let held = things.len();
        for t in things {
            self.build_thing(&t, None)?;
        }
        println!("play: the places made last: {solids} solid parts, {held} things");
        Ok(())
    }
}
