//! The town goes quiet when nobody is on (D-168's addition, the owner, 2026-12-04: "yes town should
//! go quiet when nobody online"; the freeze of 2026-12-04: an empty world left running for a day
//! went from about 700 awake bodies to 3,800).
//!
//! With the `quiet_empty` setting on (its default) and no player in the world, the robots' traffic
//! (police cars and bikes), the tow and trash trucks and the zombies rising from the town's holes
//! stop: their own ticks are not run, and each of their vehicles under way brakes to a stop where
//! it is and is parked to sleep as a dozing cab is (`park_asleep`); a robot's bike stands on its
//! rider's feet, awake. What is still moving comes to rest under the sleep rule as ever. When a player joins, each vehicle parked so is let go as it
//! was, and every tick runs again from where it left off. The cabs doze with nobody on already
//! (D-168's additions), the fire dog sleeps with nobody near (D-207); both are left as they are.

use super::*;

/// A vehicle under way slower than this (m/s) is parked, and rolls to its stop (a robot's bike,
/// braked, crept on at half a metre a second held up by its rider); and any after `BRAKE_MOST` s.
const STOPPED: f32 = 1.0;
const BRAKE_MOST: f32 = 15.0;

#[derive(Default)]
pub(crate) struct Quiet {
    /// Whether the town is quiet now.
    pub(crate) on: bool,
    /// Since when (tick).
    pub(crate) since: u64,
    /// The vehicles it stopped: slot, chassis (the same vehicle still), whether its file slept
    /// before (a vehicle driven is kept awake, `Game::rouse`), and whether it is parked yet.
    held: Vec<(usize, BodyId, bool, bool)>,
    /// In a test, quiet only when asked (`true`): the suite's worlds with nobody in them would
    /// otherwise all be quiet.
    #[cfg(test)]
    pub(crate) test: bool,
}

impl Game {
    /// Whether the town is quiet this tick, its vehicles braked and parked; at a player's coming,
    /// let go. Called once a tick before the systems it stops.
    pub(crate) fn quiet_tick(&mut self) -> bool {
        let want = self.players.is_empty() && self.settings.on(settings::K::QuietEmpty);
        #[cfg(test)]
        let want = want && self.quiet.test;
        if want && !self.quiet.on {
            self.quiet_begin();
        } else if !want && self.quiet.on {
            self.quiet_end();
        }
        if !self.quiet.on {
            return false;
        }
        for n in 0..self.quiet.held.len() {
            let (slot, chassis, _, parked) = self.quiet.held[n];
            if parked
                || self
                    .vehs
                    .get(slot)
                    .is_none_or(|v| v.built.chassis != chassis)
            {
                continue;
            }
            let speed = self
                .world
                .body(chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
            if speed < STOPPED || (self.tick - self.quiet.since) as f32 * DT > BRAKE_MOST {
                self.park_asleep(slot);
                self.park_gearbox(slot);
                self.vehs[slot].ign.parked = true;
                // (its brakes held: a bike's rider sends its last keys every step, `Built::ride`,
                // and with its feet down holds it standing, awake)
                self.vehs[slot].built.input = oxijolt::DriverInput {
                    forward: 0.0,
                    right: 0.0,
                    brake: 1.0,
                    hand_brake: 1.0,
                };
                self.quiet.held[n].3 = true;
            } else {
                // (braking: its hand brake on, nothing else pressed)
                self.auto.insert(
                    slot,
                    Input {
                        hb: true,
                        ..Input::default()
                    },
                );
            }
        }
        true
    }

    /// Nobody on: every vehicle of the robots' traffic and the tow and trash trucks not parked
    /// already, held.
    fn quiet_begin(&mut self) {
        let slots: Vec<usize> = self
            .police
            .units
            .iter()
            .filter_map(|u| u.slot)
            .chain(self.tow.trucks.iter().filter_map(|t| t.slot))
            .chain(self.trash.trucks.iter().filter_map(|t| t.slot))
            .collect();
        self.quiet.held.clear();
        for slot in slots {
            let Some(v) = self.vehs.get(slot) else {
                continue;
            };
            if v.ign.parked || v.driver.is_some() || self.quiet.held.iter().any(|h| h.0 == slot) {
                continue;
            }
            self.quiet
                .held
                .push((slot, v.built.chassis, v.file.chassis.sleeps, false));
        }
        self.quiet.on = true;
        self.quiet.since = self.tick;
        println!(
            "play: nobody on: the town goes quiet ({} vehicles of the robots' traffic and the trucks stop)",
            self.quiet.held.len()
        );
    }

    /// Someone on again: each vehicle held let go as it was, awake.
    fn quiet_end(&mut self) {
        for (slot, chassis, slept, parked) in std::mem::take(&mut self.quiet.held) {
            if self
                .vehs
                .get(slot)
                .is_none_or(|v| v.built.chassis != chassis)
            {
                continue;
            }
            if parked {
                self.vehs[slot].ign.parked = false;
            }
            if slept {
                self.wake_whole(slot);
            } else {
                // (driven, kept awake as before)
                self.rouse(slot);
            }
        }
        println!(
            "play: someone on: the town wakes after {:.0} s quiet",
            (self.tick - self.quiet.since) as f32 * DT
        );
        self.quiet.on = false;
    }
}
