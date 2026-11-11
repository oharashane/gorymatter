//! The everyday cars' retro-futuristic look (D-144): the jeeps, the sedan, the police car, the
//! pickup and the dually as 1985 to 1995 drew the 2030s.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The six restyled, in the order their pictures are taken.
pub(crate) const MODELS: [&str; 6] = ["jeep", "jeep2", "sedan", "police", "pickup", "dually"];

/// The slot the picture hook's vehicle stands in (`usize::MAX`: none yet).
static DEMO_SLOT: AtomicUsize = AtomicUsize::new(usize::MAX);

impl Game {
    /// For pictures, `PLAY_RETRO_DEMO=x,z,heading[,secs]` (D-144): from three seconds in, each of
    /// the six stands alone at x, z for `secs` (40), then the next in its place, round and round;
    /// the sedan in a town car's paint, the police car in its black and white.
    pub(crate) fn retro_demo(&mut self) {
        let Ok(v) = std::env::var("PLAY_RETRO_DEMO") else {
            return;
        };
        let n: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        let (Some(&x), Some(&z), Some(&heading)) = (n.first(), n.get(1), n.get(2)) else {
            return;
        };
        let every = (n.get(3).copied().unwrap_or(40.0) / DT).round() as u64;
        let t0 = (3.0 / DT).round() as u64;
        if self.tick < t0 || (self.tick - t0) % every != 0 {
            return;
        }
        let model = MODELS[((self.tick - t0) / every) as usize % MODELS.len()];
        let Ok(mut file) = vehicle::load(&self.root.join(vehicle::model_path(model))) else {
            return;
        };
        tune(&mut file);
        let was = DEMO_SLOT.load(Ordering::Relaxed);
        let group = if was == usize::MAX {
            1 + self.vehs.len() as u32
        } else {
            let group = self.vehs[was].group;
            self.despawn_vehicle(was);
            group
        };
        let paint = match model {
            "sedan" => Some("car0".to_string()),
            "police" => Some("copblack".to_string()),
            _ => None,
        };
        let at = Vec3::new(x, self.floor_at(x, z, 3.0), z);
        match self.spawn_vehicle(model, file, group, at, heading, false, paint) {
            Ok(slot) => {
                DEMO_SLOT.store(slot, Ordering::Relaxed);
                println!("play: the retro demo: the {model} stands at {x}, {z}");
            }
            Err(e) => eprintln!("play: the retro demo: {e}"),
        }
    }
}
