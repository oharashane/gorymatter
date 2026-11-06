//! The car lot at work (the owner, 2026-11-02: "let's have a jeep car lot that has all of the
//! models clearly marked for inspecting and trying"): one of each model in its bay
//! (`city::CarLot`), and E at the square painted at a bay's corner brings a fresh one into it,
//! the one that was there taken away wherever it is (unless someone is in it).

use super::*;
use crate::beamcar::BEAM_MODELS;

/// E within this far of a bay's painted spot (m, along the ground) brings a fresh one.
pub(crate) const SPOT_REACH: f32 = 1.8;

/// The bays' vehicles made at the first step, after the alleys' walls and the muscle car's and the
/// track car's (D-109's small cars): a body added to a finished place moves every body made after
/// it along, and some of play's tests are chaos (AGENTS.md); made then, everything the town and a
/// test's scene make is made as it was before them.
/// The school bus's last of all (D-111), its bay the lot's last.
const MADE_LAST: [&str; 5] = ["wagon", "hatch", "mini", "tuktuk", "bus"];

/// What stands in a bay: a vehicle's slot, or a beam car's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LotCar {
    Veh(usize),
    Beam(usize),
}

impl Game {
    /// The vehicles of the lot's bays, Jolt's: made with the town's others, before the barrels
    /// and the zombies find their places round them.
    pub(crate) fn make_lot_vehicles(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let Some(lot) = self.city.lot.clone() else {
            return Ok(());
        };
        self.lot = vec![None; lot.bays.len()];
        for (i, b) in lot.bays.iter().enumerate() {
            // (the beam cars later; the muscle car and then the small cars and the bus at the
            // first step, D-110, D-109, D-111)
            if BEAM_MODELS.contains(&b.model)
                || crate::fastcars::LATE.contains(&b.model)
                || MADE_LAST.contains(&b.model)
            {
                continue;
            }
            let slot = self.lot_vehicle(b, self.vehs.len())?;
            self.lot[i] = Some(LotCar::Veh(slot));
        }
        Ok(())
    }

    /// The bays' vehicles made last (`MADE_LAST`), at the first step.
    pub(crate) fn make_lot_vehicles_last(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let Some(lot) = self.city.lot.clone() else {
            return Ok(());
        };
        for (i, b) in lot.bays.iter().enumerate() {
            if MADE_LAST.contains(&b.model) && self.lot.get(i).is_some_and(|c| c.is_none()) {
                let slot = self.lot_vehicle(b, self.vehs.len())?;
                self.lot[i] = Some(LotCar::Veh(slot));
                // (the bus's home, D-113: a fresh one a minute after it is taken)
                if b.model == "bus" {
                    let at = Vec3::from(b.at);
                    let floor = self.floor_at(at.x, at.z, at.y + 1.5);
                    self.watch_home(
                        crate::comeback::Kind::Bus,
                        vec![slot],
                        at.with_y(floor),
                        b.heading,
                    );
                }
            }
        }
        Ok(())
    }

    /// The beam cars of the lot's bays (D-39, D-46).
    pub(crate) fn make_lot_beams(&mut self) {
        let Some(lot) = self.city.lot.clone() else {
            return;
        };
        for (i, b) in lot.bays.iter().enumerate() {
            if BEAM_MODELS.contains(&b.model) {
                let (at, heading) = self.bay_pose(b);
                let car = self.spawn_beam(b.model, at, heading);
                self.lot[i] = Some(LotCar::Beam(car));
            }
        }
    }

    /// Where a beam car stands in bay `b`, on the ground, and its heading (radians).
    fn bay_pose(&self, b: &city::Bay) -> (Vec3, f32) {
        let at = Vec3::from(b.at);
        let floor = self.floor_at(at.x, at.z, at.y + 1.5);
        (at.with_y(floor + 0.02), b.heading.to_radians())
    }

    /// A new vehicle of bay `b`'s model in its bay, in `slot`.
    pub(crate) fn lot_vehicle(
        &mut self,
        b: &city::Bay,
        slot: usize,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let model = b.model;
        let mut file =
            vehicle::load(&self.root.join(vehicle::model_path(model))).map_err(|e| e.join("; "))?;
        tune(&mut file);
        let at = Vec3::from(b.at);
        let floor = self.floor_at(at.x, at.z, at.y + 1.5);
        let paint = crate::fastcars::paint_of(model);
        let slot = self.spawn_vehicle(
            model,
            file,
            slot as u32 + 1,
            at.with_y(floor),
            b.heading,
            false,
            paint,
        )?;
        if model == "police" {
            self.vehs[slot].siren = false;
        }
        Ok(slot)
    }

    /// The vehicles' slots standing in the lot's bays (not to be taken for anything else, as
    /// a police car wrecked elsewhere is replaced, D-31).
    pub(crate) fn lot_slots(&self) -> Vec<usize> {
        self.lot
            .iter()
            .filter_map(|c| match c {
                Some(LotCar::Veh(s)) => Some(*s),
                _ => None,
            })
            .collect()
    }

    /// E at a bay's painted spot: a fresh one in its bay. Whether `at` (the player's middle)
    /// was at one.
    pub(crate) fn at_spot(&mut self, k: usize, at: Vec3) -> bool {
        let Some(lot) = self.city.lot.clone() else {
            return false;
        };
        let Some(i) = lot
            .bays
            .iter()
            .position(|b| (Vec3::from(b.spot) - at).with_y(0.0).length() < SPOT_REACH)
        else {
            return false;
        };
        let id = self.players[k].id;
        match self.fresh_bay(i) {
            Ok(name) => {
                println!("play: player {id} took a fresh {name} in the lot");
                self.tell(id, &format!("A fresh {name} in the bay."));
            }
            Err(why) if !why.is_empty() => self.tell(id, &why),
            Err(_) => {}
        }
        true
    }

    /// A fresh one in bay `i`, the one that was there taken away wherever it is: its name, or
    /// why not (someone is in it, something else stands in the bay; empty: the bay has none).
    pub(crate) fn fresh_bay(&mut self, i: usize) -> Result<String, String> {
        let Some(lot) = self.city.lot.clone() else {
            return Err(String::new());
        };
        let Some(b) = lot.bays.get(i) else {
            return Err(String::new());
        };
        let here = Vec3::from(b.at);
        // whoever is in the bay's own car keeps it
        let driven = match self.lot.get(i).copied().flatten() {
            Some(LotCar::Veh(s)) => self
                .players
                .iter()
                .any(|p| p.mode == Mode::Drive { veh: s }),
            Some(LotCar::Beam(c)) => self.beams[c].driver.is_some(),
            None => false,
        };
        if driven {
            return Err(format!(
                "Someone's in this bay's {}: wait for them to get out.",
                b.name
            ));
        }
        // and anything else standing in the bay waits to be moved
        let own = self.lot.get(i).copied().flatten();
        let in_bay = |p: Vec3| (p - here).with_y(0.0).length() < 3.0;
        let other_veh = (0..self.vehs.len()).any(|s| {
            own != Some(LotCar::Veh(s))
                && self.vehs[s].objs.iter().any(|&o| self.objs[o].alive)
                && pose(&self.world, self.vehs[s].built.chassis).is_some_and(|(p, _)| in_bay(p))
        });
        let other_beam = (0..self.beams.len())
            .any(|c| own != Some(LotCar::Beam(c)) && in_bay(self.beams[c].body.frame().0));
        if other_veh || other_beam {
            return Err("Something else is in the bay: move it out first.".into());
        }
        match own {
            Some(LotCar::Beam(c)) => {
                let (at, heading) = self.bay_pose(b);
                self.reset_beam(c, at, heading);
            }
            Some(LotCar::Veh(s)) => {
                self.despawn_vehicle(s);
                // (the repair bay's count for it, if it was there, goes with it)
                self.repairing.remove(&s);
                match self.lot_vehicle(b, s) {
                    Ok(s) => self.lot[i] = Some(LotCar::Veh(s)),
                    Err(e) => {
                        eprintln!("play: a fresh {} in the lot: {e}", b.model);
                        return Err(String::new());
                    }
                }
            }
            None => return Err(String::new()),
        }
        // (sparks and a clank where it stands, as a repair's)
        self.event(
            "repaired",
            here + Vec3::Y * 0.8,
            json!({"veh": null, "lot": i}),
        );
        Ok(b.name.to_string())
    }
}
