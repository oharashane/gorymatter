//! The dually's plow raised and lowered (D-137; the owner: "not sure i follow the issue with the
//! plow, but maybe L key can lower and raise the plow?"). Its push frame hangs on a hinge at the
//! frame's nose with a motor (`gmat::powered`, the one the dump truck's bed tips on, D-133): down,
//! it holds the plow on its stop where it always was; L at the wheel lifts it to its hinge's far
//! stop, clear of the road, and L again lets it down. The ram and the wings are welded to the push
//! frame and go with it. Nothing else changes: what the plow meets, it meets as it did.

use super::*;

/// The model and the panel whose hinge lifts the plow.
pub(crate) const MODEL: &str = "dually";
pub(crate) const FRAME: &str = "plow_frame";

/// Whether a vehicle has a plow: the dually's, or the plow kit on any (D-158, `kits/plow.toml`,
/// whose panels keep the dually's ids).
pub(crate) fn has_plow(v: &Veh) -> bool {
    v.file.panels.iter().any(|p| p.id == FRAME)
}

impl Game {
    /// Whether dually `slot`'s plow is asked up.
    pub(crate) fn plow_up(&mut self, slot: usize) -> bool {
        self.vehs[slot]
            .built
            .powered(FRAME)
            .and_then(|b| b.target())
            .is_some_and(|t| t > 0.0)
    }

    /// Dually `slot`'s plow asked up to its hinge's far stop, or down onto its near one.
    pub(crate) fn plow_lift(&mut self, slot: usize, up: bool) {
        let most = self.vehs[slot]
            .file
            .panels
            .iter()
            .find(|p| p.id == FRAME)
            .and_then(|p| p.hinge.as_ref())
            .map_or(0.0, |h| h.limits[1].to_radians());
        let Some(hinge) = self.vehs[slot].built.powered(FRAME) else {
            return;
        };
        hinge.aim(if up { most } else { 0.0 });
        self.wake_vehicle(slot);
    }

    /// L while driving dually `slot` (player `k`): its plow up if it was down, down if up.
    pub(crate) fn plow_key(&mut self, k: usize, slot: usize) {
        let up = !self.plow_up(slot);
        self.plow_lift(slot, up);
        println!(
            "play: player {} {} a {}'s plow",
            self.players[k].id,
            if up { "raised" } else { "lowered" },
            self.vehs[slot].model
        );
    }
}

impl Game {
    /// For pictures, `PLAY_PLOW_DEMO=up,down[,again]` (D-137): the plow's dually raises its plow at
    /// `up` s and lowers it at `down` s (every `again` s), as L at its wheel does.
    pub(crate) fn plow_demo(&mut self) {
        let Ok(v) = std::env::var("PLAY_PLOW_DEMO") else {
            return;
        };
        let n: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        let (Some(&up), Some(&down)) = (n.first(), n.get(1)) else {
            return;
        };
        let again = (n.get(2).copied().unwrap_or(0.0) / DT).round() as u64;
        let at = |s: f32| {
            let t = (s / DT).round() as u64;
            match again {
                0 => self.tick == t,
                e => self.tick >= t && (self.tick - t) % e == 0,
            }
        };
        let (raise, lower) = (at(up), at(down));
        if !raise && !lower {
            return;
        }
        let Some(slot) = self.vehs.iter().position(|v| v.model == MODEL) else {
            return;
        };
        self.plow_lift(slot, raise);
        println!(
            "play: PLAY_PLOW_DEMO: the plow {}",
            if raise { "up" } else { "down" }
        );
    }
}
