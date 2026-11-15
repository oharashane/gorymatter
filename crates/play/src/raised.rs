//! The raised places to step up onto (D-116, `city::RaisedMark`): stoops, porches, planters,
//! raised beds, bus stops and the loading dock's steps. Their parts are the town's last; here they
//! are made solid, static as the city's boxes, at the first step after the alleys' walls, so every
//! body made before them is made as it was (as the alleys' were, D-100), and before the garage
//! looks for room (D-110), so it stands clear of them.

use super::*;

impl Game {
    /// The raised places' solid parts (the city's last), static.
    pub(crate) fn make_raised(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let n = self.city.raised_parts;
        // (the dealership's and the corner building's come after them, D-128, D-131, and the race
        // track's, D-129)
        let len = self.city.parts.len() - self.city.track_parts - self.city.last_parts;
        for j in len - n..len {
            if let Some((shape, c, q)) = breakables::static_shape(&self.city.parts[j])? {
                let body = self.world.create_body(
                    &shape,
                    &BodySettings::new_static()
                        .position(v3(c))
                        .rotation(q.into())
                        .friction(0.8),
                )?;
                // (a plot re-made takes it away, D-176)
                self.town.bodies.insert(j, body);
            }
        }
        Ok(())
    }
}
