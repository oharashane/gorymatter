//! The keys a vehicle has beyond the ones every vehicle has (D-162). The owner, 2026-11-12: "i think
//! we have too many keys, for all of the fun options. so we need a reminder, when you first get in a
//! car (each time you get in that car) you get a reminder on the side of these other key options".
//!
//! What the page lists as you get in is what the server says the vehicle has: its file's own `keys`
//! (`gmat::vehicle::VehicleFile::keys`), the hand-back of a vehicle that drives itself, and each
//! bolt-on kit's keys (sent beside them as `kits`, D-158). The factory's crane's keys go with its
//! `crane` message (`CRANE`).

use super::*;
use crate::autodrive::AutoSeat;

/// The factory's crane's keys while you hold its controls (D-149, `crane.rs`).
pub(crate) const CRANE: [[&str; 2]; 4] = [
    ["WASD", "the crane the way you look"],
    ["Z, X", "held: the hook down, up"],
    ["L", "the magnet on, off"],
    ["E", "let go of the controls"],
];

/// The hand-back's row, in a vehicle that drives itself and wears no kit (D-148: T is a kit's key
/// in one that does, D-158).
const HAND_BACK: [&str; 2] = ["T", "hand it back: it drives itself again"];

impl Game {
    /// Vehicle `slot`'s own keys as the page lists them (its kits' come as `kits`): its file's,
    /// then the hand-back where it applies.
    pub(crate) fn keys_json(&self, slot: usize) -> Value {
        let v = &self.vehs[slot];
        let mut rows: Vec<Value> = v.file.keys.iter().map(|r| json!(r)).collect();
        if v.auto_seat != AutoSeat::None && self.has_controls(slot) && v.kits.is_empty() {
            rows.push(json!(HAND_BACK));
        }
        Value::Array(rows)
    }

    /// For pictures, `PLAY_SEAT=model[,secs]`: from `secs` s in (8 by default) the first player on
    /// foot is put at the wheel of the last vehicle of `model` nobody drives (`kits`: the last one
    /// wearing a bolt-on kit), once a second until one is.
    pub(crate) fn seat_demo(&mut self) {
        let Ok(spec) = std::env::var("PLAY_SEAT") else {
            return;
        };
        let mut parts = spec.split(',');
        let model = parts.next().unwrap_or_default().trim().to_string();
        let secs = parts
            .next()
            .and_then(|s| s.trim().parse::<f32>().ok())
            .unwrap_or(8.0);
        if (self.tick as f32) < secs / DT || self.tick % 60 != 0 {
            return;
        }
        let Some(slot) = (0..self.vehs.len()).rev().find(|&s| {
            let v = &self.vehs[s];
            v.driver.is_none()
                && if model == "kits" {
                    !v.kits.is_empty()
                } else {
                    v.model == model
                }
        }) else {
            return;
        };
        let Some(k) = self
            .players
            .iter()
            .position(|p| p.mode == Mode::Walk && p.character.is_some())
        else {
            return;
        };
        let id = self.players[k].id;
        if self.enter_vehicle(k, slot).is_ok() {
            println!(
                "play: PLAY_SEAT: player {id} at the wheel of a {}",
                self.vehs[slot].model
            );
        }
    }
}
