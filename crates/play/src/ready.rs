//! The pit garage's cars standing ready (D-156; the owner, 2026-11-11: "let's have a few more
//! prebuilt options available in the pit garage - 2 track cars, 2 motorcycles, 2 rally cars ... red
//! and blue each, if someone takes them the new ones are orange and green, then back to red and
//! blue, alternating").
//!
//! Six vehicles stand in a row in the pit garage's west bay (`city::Pits::garage`'s first, beside
//! the middle bay's terminal and its pad), noses out to the pit boxes and the pit lane before
//! them (the garage inside the track's gates since D-140's fifth addition): from the west wall the two motorbikes, the two rally cars, the two track cars, each pair
//! red then blue, in the shop's red and blue. Each spot is a home (`comeback::Kind::Ready`): the one
//! standing there driven or pushed more than `comeback::AWAY` m off it, or burning, for `AFTER` s,
//! a fresh one comes there, parked, in its spot's next paint: the red spot's orange, then red
//! again; the blue spot's green, then blue. The rest is the homes' rule (`comeback.rs`): not into
//! anything standing there, at most `comeback::MOST` of a spot's in the world, the oldest nobody is
//! in taken away only with nobody near it. They are cars standing ready, not orders: nothing is
//! built or delivered.
//!
//! They are made at the first step after everything else, the court house's walls included
//! (`make_ready`), so every body made before is made as it was; `PLAY_NO_READY=1` leaves them out,
//! for a scene whose dice they turn.

use super::*;
use crate::comeback::Kind;

/// Taken this long (s), a fresh one comes to its spot: a short wait, the homes' minute shortened.
pub(crate) const AFTER: f32 = 10.0;
/// The shop's red, blue, orange and green (the page's `SHOP_PAINTS`).
pub(crate) const RED: &str = "#b3261e";
pub(crate) const BLUE: &str = "#1f5fbf";
pub(crate) const ORANGE: &str = "#e8731c";
pub(crate) const GREEN: &str = "#2f8f3a";
/// The row from the west bay's west wall: each spot's model, its middle's distance from the wall
/// (m; a metre between their outlines), and its paints in turn.
pub(crate) const SPOTS: [(&str, f32, [&str; 2]); 6] = [
    ("motorbike", 1.35, [RED, ORANGE]),
    ("motorbike", 3.05, [BLUE, GREEN]),
    ("rally", 5.25, [RED, ORANGE]),
    ("rally", 7.95, [BLUE, GREEN]),
    ("trackcar", 10.7, [RED, ORANGE]),
    ("trackcar", 13.5, [BLUE, GREEN]),
];
/// Each one's middle this far in from the bay's open front (m): its nose a metre or more inside.
const IN_FROM_FRONT: f32 = 3.0;

impl Game {
    /// Where the spots are: each one's ground point (its middle, on the floor) and heading
    /// (degrees: north, out of the bay), none without the pits.
    pub(crate) fn ready_spots(&self) -> Vec<(&'static str, Vec3, [&'static str; 2])> {
        let Some(bay) = self.city.pits.as_ref().and_then(|p| p.garage.first()) else {
            return Vec::new();
        };
        SPOTS
            .iter()
            .map(|&(model, x, paints)| {
                let at = Vec3::new(bay[0] + x, 0.0, bay[3] - IN_FROM_FRONT);
                (model, at.with_y(self.floor_at(at.x, at.z, 2.0)), paints)
            })
            .collect()
    }

    /// The six in their spots, each spot watched from now (`comeback::Kind::Ready`).
    pub(crate) fn make_ready(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("PLAY_NO_READY").is_some()
            || std::env::var_os("PLAY_NO_TRACK").is_some()
        {
            return Ok(());
        }
        for (model, at, paints) in self.ready_spots() {
            let bay = city::Bay {
                model,
                name: model,
                at: [at.x, at.y, at.z],
                heading: 0.0,
                spot: [at.x, at.y, at.z],
                lines: None,
            };
            let slot = self.lot_vehicle_painted(&bay, self.vehs.len(), Some(paints[0].into()))?;
            self.watch_home(Kind::Ready, vec![slot], at, 0.0);
            if let Some(c) = self.comebacks.last_mut() {
                c.paints = paints.iter().map(|p| p.to_string()).collect();
            }
        }
        println!(
            "play: the pit garage's ready cars: {} in their spots",
            SPOTS.len()
        );
        Ok(())
    }
    /// For pictures, `PLAY_READY_DEMO=secs`: that many seconds in, the red rally car rolled out of
    /// its spot north onto the apron (in neutral, its hand brake let off, its bodies sent along at
    /// 3.5 m/s for two thirds of a second, its hand brake on again 2.5 s later), so a fresh one comes
    /// in its next paint `AFTER` s after it is out.
    pub(crate) fn ready_demo(&mut self) {
        let Some(at_s) = std::env::var("PLAY_READY_DEMO")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
        else {
            return;
        };
        let at = (at_s / DT) as u64;
        if !(at..=at + 150).contains(&self.tick) {
            return;
        }
        let Some(slot) = self
            .comebacks
            .iter()
            .filter(|c| c.kind == Kind::Ready)
            .map(|c| c.home[0])
            .chain(
                self.comebacks
                    .iter()
                    .flat_map(|c| c.taken.iter().map(|g| g[0])),
            )
            .find(|&s| self.vehs[s].model == "rally" && self.vehs[s].paint.as_deref() == Some(RED))
        else {
            return;
        };
        if self.tick == at {
            self.rouse(slot);
            if let Ride::Car(id) = self.vehs[slot].built.vehicle {
                if let Ok(mut c) = self.world.vehicle_mut(id) {
                    c.set_gear(0, 1.0);
                }
            }
            self.vehs[slot].gear = 0;
            self.vehs[slot].want = 0;
            println!("play: the ready demo: the red rally car rolled out of its spot");
        }
        let hold = self.tick == at + 150;
        let built = &mut self.vehs[slot].built;
        built.set_input(
            &mut self.world,
            DriverInput {
                hand_brake: if hold { 1.0 } else { 0.0 },
                ..DriverInput::default()
            },
        );
        if self.tick >= at + 40 {
            return;
        }
        let bodies: Vec<BodyId> = std::iter::once(built.chassis)
            .chain(
                built
                    .panels
                    .iter()
                    .filter(|p| p.weld.is_some())
                    .map(|p| p.body),
            )
            .collect();
        for b in bodies {
            if let Ok(mut b) = self.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, 3.5));
            }
        }
    }
}
