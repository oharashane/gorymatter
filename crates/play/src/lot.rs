//! The car lot at work (the owner, 2026-11-02: "let's have a jeep car lot that has all of the
//! models clearly marked for inspecting and trying"): one of each model in its bay
//! (`city::CarLot`), and E at the square painted at a bay's corner brings a fresh one into it,
//! the one that was there taken away wherever it is (unless someone is in it).

use super::*;
use crate::beamcar::BEAM_MODELS;

/// The bays' vehicles made at the first step, after the alleys' walls and the muscle car's and the
/// track car's (D-109's small cars): a body added to a finished place moves every body made after
/// it along, and some of play's tests are chaos (AGENTS.md); made then, everything the town and a
/// test's scene make is made as it was before them.
/// The school bus's after them (D-111), and the sports saloon's and the rally car's after it
/// (D-117), and the work trucks' last of all (D-118).
const MADE_LAST: [&str; 9] = [
    "wagon", "hatch", "mini", "tuktuk", "bus", "saloon", "rally", "pickup", "van",
];

/// The order the lot's vehicles were made in until D-131, which they and the ones that left the lot
/// (`city::Home`, made where they stand now) keep, so every body made after them is made as it
/// was: with the town's others (beam cars apart, `make_lot_beams`), then at the first step.
const FIRST: [&str; 7] = [
    "jeep",
    "jeep2",
    "sedan",
    "police",
    "motorbike",
    "cyber",
    "dually",
];
const LAST: [&str; 9] = [
    "wagon", "hatch", "mini", "tuktuk", "bus", "saloon", "van", "pickup", "rally",
];

/// What stands in a bay: a vehicle's slot, or a beam car's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LotCar {
    Veh(usize),
    Beam(usize),
}

impl Game {
    /// The vehicles of the lot's bays, Jolt's, and the homes' made in the lot's turn (`FIRST`):
    /// made with the town's others, before the barrels and the zombies find their places round
    /// them.
    pub(crate) fn make_lot_vehicles(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let Some(lot) = self.city.lot.clone() else {
            return Ok(());
        };
        self.lot = vec![None; lot.bays.len()];
        self.home_cars = vec![None; self.city.homes.len()];
        for model in FIRST {
            self.make_in_turn(model)?;
        }
        // (any other bay's, with them: none since D-131; the beam cars later; the muscle car and
        // then the small cars and the bus at the first step, D-110, D-109, D-111)
        for (i, b) in lot.bays.iter().enumerate() {
            if BEAM_MODELS.contains(&b.model)
                || crate::fastcars::LATE.contains(&b.model)
                || MADE_LAST.contains(&b.model)
                || self.lot[i].is_some()
            {
                continue;
            }
            let slot = self.lot_vehicle(b, self.vehs.len())?;
            self.lot[i] = Some(LotCar::Veh(slot));
        }
        Ok(())
    }

    /// The one of `model` made in its turn: a bay's, else a home's (not one made late), if not
    /// made yet; a home's is watched from then (`comeback`, D-113, D-131).
    pub(crate) fn make_in_turn(&mut self, model: &str) -> Result<(), Box<dyn std::error::Error>> {
        let Some(lot) = self.city.lot.clone() else {
            return Ok(());
        };
        if let Some(i) = lot.bays.iter().position(|b| b.model == model) {
            if self.lot.get(i).is_some_and(|c| c.is_none()) {
                let slot = self.lot_vehicle(&lot.bays[i], self.vehs.len())?;
                self.lot[i] = Some(LotCar::Veh(slot));
            }
            return Ok(());
        }
        let homes = self.city.homes.clone();
        if let Some(i) = homes.iter().position(|h| h.model == model && !h.late) {
            self.make_home_car(i)?;
        }
        Ok(())
    }

    /// Home `i`'s vehicle (D-131), if not made yet, parked and asleep as the lot's are, and its home
    /// watched: the bus's as the bus's (`Kind::Bus`), the police cars' by their wrecks
    /// (`police_again`), the rest as single cars (`Kind::Car`).
    pub(crate) fn make_home_car(&mut self, i: usize) -> Result<(), Box<dyn std::error::Error>> {
        if self.home_cars.len() < self.city.homes.len() {
            self.home_cars.resize(self.city.homes.len(), None);
        }
        if self.home_cars[i].is_some() {
            return Ok(());
        }
        let h = self.city.homes[i].clone();
        let bay = h.bay();
        let slot = self.lot_vehicle(&bay, self.vehs.len())?;
        self.home_cars[i] = Some(slot);
        let at = Vec3::from(h.at);
        let floor = self.floor_at(at.x, at.z, at.y + 1.5);
        match h.kind {
            city::HomeKind::Bus => self.watch_home(
                crate::comeback::Kind::Bus,
                vec![slot],
                at.with_y(floor),
                h.heading,
            ),
            // (a police car's place, where a new one stands when it is wrecked, `police_again`)
            city::HomeKind::Police => {
                if self.homes.len() <= slot {
                    self.homes.resize(slot + 1, None);
                }
                self.homes[slot] = Some((at.with_y(floor), h.heading));
            }
            _ => self.watch_home(
                crate::comeback::Kind::Car,
                vec![slot],
                at.with_y(floor),
                h.heading,
            ),
        }
        Ok(())
    }

    /// The bays' vehicles and the homes' made last (`LAST`), at the first step.
    pub(crate) fn make_lot_vehicles_last(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.city.lot.is_none() {
            return Ok(());
        }
        for model in LAST {
            self.make_in_turn(model)?;
        }
        Ok(())
    }

    /// The homes' vehicles made late (the police round the building but the first, D-131), at the
    /// first step after everything else.
    pub(crate) fn make_homes_late(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // (`PLAY_NO_CORNER=1` leaves them out with the corner building's bodies, `make_last`)
        if std::env::var_os("PLAY_NO_CORNER").is_some() {
            return Ok(());
        }
        for i in 0..self.city.homes.len() {
            // (the monster truck's after the track it stands by, `make_track_homes`, D-132; the dump
            // truck's after that, D-133: `dump::make_dump`; the helicopter's after that, D-134:
            // `heli::make_heli`; the lowrider's after the lap boards, D-141:
            // `lowrider::make_lowrider`; the trash trucks' and the works yard's machines after
            // everything, D-143 and D-142; the limo's two halves last of all, D-155:
            // `limo::make_limo`)
            if self.city.homes[i].late
                && !matches!(
                    self.city.homes[i].kind,
                    city::HomeKind::Monster
                        | city::HomeKind::Dump
                        | city::HomeKind::Heli
                        | city::HomeKind::Lowrider
                        | city::HomeKind::Trash
                        | city::HomeKind::Works
                        | city::HomeKind::Roadster
                        | city::HomeKind::Limo
                        | city::HomeKind::Tow
                        | city::HomeKind::Yard
                )
            {
                self.make_home_car(i)?;
            }
        }
        Ok(())
    }

    /// The homes' vehicles that stand by the race track (the monster truck, D-132), at the first
    /// step after the track, on its ground; with the track left out (`PLAY_NO_TRACK=1`), none, and
    /// none with `PLAY_NO_MONSTER=1` (master's world, for a scene whose dice it turns).
    pub(crate) fn make_track_homes(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("PLAY_NO_TRACK").is_some()
            || std::env::var_os("PLAY_NO_MONSTER").is_some()
            || self.city.track.is_none()
        {
            return Ok(());
        }
        for i in 0..self.city.homes.len() {
            if self.city.homes[i].kind == city::HomeKind::Monster {
                self.make_home_car(i)?;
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

    /// Vehicle `slot`, if it is one of the lot's let fall asleep while it stands parked
    /// (`lot_vehicle`), kept awake from now on as every other vehicle is, and woken: someone
    /// drives it (`drive_with`), and Jolt does not wake a body to its driver's keys. A touch, a
    /// shot or a shove wakes a sleeping one on its own.
    pub(crate) fn rouse(&mut self, slot: usize) {
        let v = &mut self.vehs[slot];
        // (the e-bike sleeps by its file in its rack and is kept awake while ridden, D-119)
        if !v.file.chassis.sleeps || v.model == "ebike" {
            return;
        }
        v.file.chassis.sleeps = false;
        // (and at rest again only once it has stood the whole wait, D-168)
        v.rest.still = 0;
        if v.rest.at_rest.take().is_some() {
            self.sleep.stale();
        }
        let v = &self.vehs[slot];
        let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
            .chain(v.built.panels.iter().map(|p| p.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = self.world.body_mut(b) {
                let _ = b.set_allow_sleeping(false);
                b.activate();
            }
        }
    }

    /// Vehicle `slot` woken, asleep or not, for what Jolt does not wake it to: its doors' motors
    /// turned (the bus's, D-111), a latch let go.
    pub(crate) fn wake_vehicle(&mut self, slot: usize) {
        let v = &self.vehs[slot];
        let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
            .chain(v.built.panels.iter().map(|p| p.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = self.world.body_mut(b) {
                b.activate();
            }
        }
    }

    /// A new vehicle of bay `b`'s model in its bay, in `slot`.
    pub(crate) fn lot_vehicle(
        &mut self,
        b: &city::Bay,
        slot: usize,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        self.lot_vehicle_painted(b, slot, None)
    }

    /// `lot_vehicle` in `paint` (D-156, the pit garage's ready cars); none, its own.
    pub(crate) fn lot_vehicle_painted(
        &mut self,
        b: &city::Bay,
        slot: usize,
        paint: Option<String>,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        // (with the numbers a car standing at its place has, D-156's second addition)
        self.lot_vehicle_spec(b, slot, paint, crate::ready::standing_spec(b.model))
    }

    /// `lot_vehicle_painted` with the factory's numbers `spec` on it (D-156's addition: the pit
    /// garage's track cars as the owner ordered his), kept through a rebuild as a factory car's are.
    pub(crate) fn lot_vehicle_spec(
        &mut self,
        b: &city::Bay,
        slot: usize,
        paint: Option<String>,
        spec: Option<crate::factory::Spec>,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let model = b.model;
        let mut file =
            vehicle::load(&self.root.join(vehicle::model_path(model))).map_err(|e| e.join("; "))?;
        tune(&mut file);
        if let Some(s) = spec {
            s.apply(&mut file);
        }
        // (asleep in Jolt until someone drives it, D-41's addition: awake, a parked car crept
        // sideways a few millimetres a second, its tyres holding nothing across below Jolt's
        // 1 mm/s, and after half an hour the lot's cars stood against each other; `rouse`)
        file.chassis.sleeps = true;
        let at = Vec3::from(b.at);
        let floor = self.floor_at(at.x, at.z, at.y + 1.5);
        let paint = paint.or_else(|| crate::fastcars::paint_of(model));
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
        self.vehs[slot].spec = spec;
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

    /// E looking at bay `i`'s painted spot (`usable`, D-115): a fresh one in its bay.
    pub(crate) fn bay_spot(&mut self, k: usize, i: usize) {
        let id = self.players[k].id;
        match self.fresh_bay(i) {
            Ok(name) => {
                println!("play: player {id} took a fresh {name} in the lot");
                self.tell(id, &format!("A fresh {name} in the bay."));
            }
            Err(why) if !why.is_empty() => self.tell(id, &why),
            Err(_) => {}
        }
    }

    /// A fresh one in bay `i`, the one that was there taken away wherever it is: its name, or
    /// why not (someone is in it, something else stands in the bay; empty: the bay has none).
    pub(crate) fn fresh_bay(&mut self, i: usize) -> Result<String, String> {
        let own = self.bay_ready(i)?;
        self.bay_cleared(own);
        self.bay_made(i, own)
    }

    /// "Respawn the lot" (the settings' button): a fresh one in every bay that may have one, the
    /// cars they had all taken away before any is made (D-41's addition: a vehicle taken out of
    /// the world in a fresh one's first ticks left the fresh dually sliding sideways at 2 to 3
    /// cm/s with no grip across, so the lot is no longer made fresh one bay at a time). How many
    /// were made fresh, and why the others were not.
    pub(crate) fn fresh_lot(&mut self) -> (usize, Vec<String>) {
        self.fresh_lot_of(false)
    }

    /// The same, with `home_only` (the court house's button, D-146's addition): only the bays whose
    /// own car still stands in its bay, so no car someone drove off and parked is taken away.
    pub(crate) fn fresh_lot_of(&mut self, home_only: bool) -> (usize, Vec<String>) {
        let bays = self.city.lot.as_ref().map_or(0, |l| l.bays.len());
        let mut kept = Vec::new();
        let mut ready = Vec::new();
        for i in 0..bays {
            match self.bay_ready(i) {
                Ok(own) if home_only && !self.bay_car_home(i, own) => {}
                Ok(own) => ready.push((i, own)),
                Err(why) if !why.is_empty() => kept.push(why),
                Err(_) => {}
            }
        }
        for &(_, own) in &ready {
            self.bay_cleared(own);
        }
        let mut fresh = 0;
        for (i, own) in ready {
            match self.bay_made(i, own) {
                Ok(_) => fresh += 1,
                Err(why) if !why.is_empty() => kept.push(why),
                Err(_) => {}
            }
        }
        (fresh, kept)
    }

    /// Whether bay `i`'s own car `own` stands in its bay (within 3 m of it, as `bay_ready` looks).
    fn bay_car_home(&self, i: usize, own: LotCar) -> bool {
        let Some(b) = self.city.lot.as_ref().and_then(|l| l.bays.get(i)) else {
            return false;
        };
        let here = Vec3::from(b.at);
        let at = match own {
            LotCar::Veh(s) => pose(&self.world, self.vehs[s].built.chassis).map(|(p, _)| p),
            LotCar::Beam(c) => Some(self.beams[c].body.frame().0),
        };
        at.is_some_and(|p| (p - here).with_y(0.0).length() < 3.0)
    }

    /// Whether bay `i` may have a fresh one: its own car (none: the bay has none), or why not.
    fn bay_ready(&self, i: usize) -> Result<LotCar, String> {
        let Some(b) = self.city.lot.as_ref().and_then(|l| l.bays.get(i)) else {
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
        own.ok_or_else(String::new)
    }

    /// A bay's own car taken out of the world (a beam car is made again in place instead).
    fn bay_cleared(&mut self, own: LotCar) {
        if let LotCar::Veh(s) = own {
            self.despawn_vehicle(s);
            // (the repair bay's count for it, if it was there, goes with it)
            self.repairing.remove(&s);
        }
    }

    /// A fresh one in bay `i`, its own car `own` taken away already (`bay_cleared`): its name.
    fn bay_made(&mut self, i: usize, own: LotCar) -> Result<String, String> {
        let Some(b) = self.city.lot.as_ref().and_then(|l| l.bays.get(i)).cloned() else {
            return Err(String::new());
        };
        match own {
            LotCar::Beam(c) => {
                let (at, heading) = self.bay_pose(&b);
                self.reset_beam(c, at, heading);
            }
            LotCar::Veh(s) => match self.lot_vehicle(&b, s) {
                Ok(s) => self.lot[i] = Some(LotCar::Veh(s)),
                Err(e) => {
                    eprintln!("play: a fresh {} in the lot: {e}", b.model);
                    return Err(String::new());
                }
            },
        }
        // (sparks and a clank where it stands, as a repair's)
        self.event(
            "repaired",
            Vec3::from(b.at) + Vec3::Y * 0.8,
            json!({"veh": null, "lot": i}),
        );
        Ok(b.name.to_string())
    }

    /// For pictures, `PLAY_RESPAWN_LOT=S`: "respawn the lot" once, S seconds in, as the settings'
    /// button does (a change needs the tailnet's stamp from another of its machines, D-75).
    pub(crate) fn test_respawn_lot(&mut self) {
        if self.tick % 60 != 0 {
            return;
        }
        let at = std::env::var("PLAY_RESPAWN_LOT")
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok());
        if at.is_some_and(|s| s > 0 && s * 60 == self.tick) {
            self.settings_cmd(Some(crate::settings::Change::RespawnLot));
        }
    }
}
