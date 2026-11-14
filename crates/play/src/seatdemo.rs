//! For pictures of what a driver sees (D-153): `PLAY_SEAT_DEMO=x,z,heading[,secs[,models]]` puts
//! the first player to join in the driver's seat of each model in turn, its engine running, at
//! x, z facing `heading` (degrees, 0 north along +z, 90 east), `secs` (12) each, round and round;
//! `models` is a list joined by `+` (every drivable one if left out: each file with an engine or
//! a rotor, then the beam cars). The one before is taken away (a beam car is set down 30 m off to the
//! side, out of the view). A model may carry the factory's numbers after a colon, its power unit and
//! its gearing (`trackcar:electric`, `dually:diesel:tall`; D-153's addition), as the line builds it.
//! Mind what stands at x, z: the pictures' usual place (-9, -34.4) is the lowrider's home, so they
//! are taken with `PLAY_NO_LOWRIDER=1`, or the car put in stands inside the lowrider.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The slot of the Jolt vehicle the hook made last (`usize::MAX`: none), and its beam car.
static SLOT: AtomicUsize = AtomicUsize::new(usize::MAX);
static BEAM: AtomicUsize = AtomicUsize::new(usize::MAX);

/// Every model a player can drive: the files in `vehicles/` with an engine driving wheels or a
/// rotor (not the trailer), by name, then the beam cars.
pub(crate) fn drivable(root: &std::path::Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(root.join("vehicles"))
        .map(|d| {
            d.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "toml"))
                .filter_map(|p| {
                    let f = vehicle::load(&p).ok()?;
                    (f.wheels.drive != "none" || f.kind == "heli")
                        .then(|| p.file_stem()?.to_str().map(String::from))?
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out.extend(beamcar::BEAM_MODELS.iter().map(|s| s.to_string()));
    out
}

impl Game {
    pub(crate) fn seat_views_demo(&mut self) {
        let Ok(v) = std::env::var("PLAY_SEAT_DEMO") else {
            return;
        };
        let parts: Vec<&str> = v.split(',').map(str::trim).collect();
        let n: Vec<f32> = parts
            .iter()
            .take(4)
            .filter_map(|s| s.parse().ok())
            .collect();
        let (Some(&x), Some(&z), Some(&heading)) = (n.first(), n.get(1), n.get(2)) else {
            return;
        };
        let every = (n.get(3).copied().unwrap_or(12.0) / DT).round().max(1.0) as u64;
        let t0 = (3.0 / DT).round() as u64;
        if self.tick < t0 || (self.tick - t0) % every != 0 || self.players.is_empty() {
            return;
        }
        let models: Vec<String> = match parts.get(4) {
            Some(m) if !m.is_empty() => m.split('+').map(String::from).collect(),
            _ => drivable(&self.root),
        };
        let entry = models[((self.tick - t0) / every) as usize % models.len()].clone();
        let mut named = entry.split(':');
        let model = named.next().unwrap_or_default().to_string();
        let (power, gearing) = (named.next(), named.next());
        let spec = (power.is_some() || gearing.is_some())
            .then(|| factory::Spec::named(None, gearing, None).with(None, None, power));
        // out of what the first player drives, and the one before away
        self.exit_vehicle(0);
        self.exit_beam(0);
        let was = SLOT.swap(usize::MAX, Ordering::Relaxed);
        if was != usize::MAX && was < self.vehs.len() {
            self.despawn_vehicle(was);
        }
        let beam = BEAM.swap(usize::MAX, Ordering::Relaxed);
        let h = heading.to_radians();
        // (a beam car the hook made is set down off to the side, each in a place of its own)
        if beam != usize::MAX && beam < self.beams.len() {
            let side = Vec3::new(h.cos(), 0.0, -h.sin()) * 30.0 * (1 + beam % 6) as f32;
            let away = Vec3::new(x, 0.0, z) + side;
            self.reset_beam(
                beam,
                away.with_y(self.floor_at(away.x, away.z, 3.0) + 0.6),
                h,
            );
        }
        let at = Vec3::new(x, self.floor_at(x, z, 3.0), z);
        let m: &'static str = Box::leak(model.clone().into_boxed_str());
        if beamcar::BEAM_MODELS.contains(&m) {
            let car = self.spawn_beam(m, at + Vec3::Y * 0.6, h);
            BEAM.store(car, Ordering::Relaxed);
            self.enter_beam(0, car);
            self.beams[car].ign.run = ignition::Run::On;
            println!("play: the seat demo: in the {m} at {x}, {z}");
            return;
        }
        let Ok(mut file) = vehicle::load(&self.root.join(vehicle::model_path(m))) else {
            return;
        };
        tune(&mut file);
        if let Some(s) = spec {
            s.apply(&mut file);
        }
        let group = if was != usize::MAX && was < self.vehs.len() {
            self.vehs[was].group
        } else {
            1 + self.vehs.len() as u32
        };
        match self.spawn_vehicle(m, file, group, at, heading, false, None) {
            Ok(slot) => {
                SLOT.store(slot, Ordering::Relaxed);
                self.vehs[slot].spec = spec;
                match self.enter_vehicle(0, slot) {
                    Ok(()) => {
                        // (its engine running, as a driver's E would have it; the e-bike has no key)
                        if m != "ebike" {
                            self.vehs[slot].ign.run = ignition::Run::On;
                        }
                        println!("play: the seat demo: in the {entry} at {x}, {z}");
                    }
                    Err(e) => eprintln!("play: the seat demo: {e}"),
                }
            }
            Err(e) => eprintln!("play: the seat demo: {e}"),
        }
    }
}
