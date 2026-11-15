//! Hearing (D-105). The owner, 2026-11-05, after the smart zombies (D-89): "i would still be
//! interested in even smarter and faster ones though"; of the ways offered he chose intercepting,
//! surrounding and hearing: gunshots, engines and crashes draw zombies from farther away.
//!
//! - **Sounds.** Every event the server sends that is a sound has a reach (`reach_of`, the world's
//!   settings, D-75): a shot by its gun, a crash by how hard it was, a blast, a body coming apart,
//!   a knock. A running engine (D-96: left running with nobody in it too) is heard every
//!   `ENGINE_EVERY` ticks, from its idle's reach to its redline's with its revs; an electric motor
//!   `ELECTRIC` as far.
//! - **Who hears.** A zombie, smart or dumb, with nobody within its aggro (D-24) within a sound's
//!   reach of it. A risen one hunts from `HUNT` m, but beyond the aggro that hunt gives way to a
//!   sound it hears (D-107): it goes to the sound, and hunts again from there (`Zombie::reach`).
//!   With the town's solid structure between the sound and its head, only within `hear_walls` of
//!   the reach: walls muffle.
//! - **What it does.** It goes to where it heard it (`Wits::heard`): a dumb one straight there, a
//!   smart one by a route (D-89), and it stands there. A newer sound takes it to the newer place.
//!   It lets the sound go there (and a sound there for `BEEN_FOR` s after), after `LISTEN_FOR` s,
//!   or when it makes no way (`stuck::MOVE` m in `STALL_FOR` s, its clock standing while it is
//!   down): a dumb one walking into a wall toward a shot gives up rather than die of the stuck rule
//!   (D-61), which counts it hunting while it goes.
//!   Someone coming into its reach is hunted as before, and the sound forgotten.
//! - **Passed on.** A smart one that hears a sound itself passes it on to the smart ones that see
//!   it (within `smart::SEE` m, facing it, nothing of the town's solid structure between their
//!   heads), as they see a fall (D-89): no telepathy, and only once (those it reaches pass nothing
//!   on).
//!
//! It steers as the hunt does (D-03): the wish and the gait. Nothing is drawn on the page.

use super::*;

/// The default reaches (m): shots by gun, an engine at its idle and at its redline, a hard crash,
/// a blast, a body coming apart, a knock; and the share of a reach heard through walls.
pub(crate) const PISTOL: f32 = 120.0;
pub(crate) const SHOTGUN: f32 = 150.0;
pub(crate) const RIFLE: f32 = 200.0;
pub(crate) const IDLE: f32 = 40.0;
pub(crate) const REVS: f32 = 120.0;
pub(crate) const CRASH: f32 = 150.0;
pub(crate) const BLAST: f32 = 250.0;
pub(crate) const GORE: f32 = 60.0;
pub(crate) const KNOCK: f32 = 30.0;
pub(crate) const WALLS: f32 = 0.6;
/// A crash (D-21: the chassis's speed changing over 1.2 m/s in a tick) this hard is heard the whole
/// `hear_crash`, a softer one in proportion, down to `CRASH_LEAST` of it; the crush of a car's
/// panels and hinges giving (D-27's crunch, m) as much at `CRUNCH_FULL`. A car's crush panels
/// spread a crash over ticks: into a wall at 70 km/h, the chassis's change in one tick was 2.99
/// m/s and its crunch 2.62 m; at 40 km/h there was no crash at all, and a crunch of 1.79 m.
const CRASH_FULL: f32 = 3.0;
const CRASH_LEAST: f32 = 0.4;
const CRUNCH_FULL: f32 = 1.0;
/// A thing's knock (D-21's "hit") is heard when it is not flesh (a zombie falling is not a knock).
/// Engines are heard every this many ticks; an electric motor this share as far.
const ENGINE_EVERY: u64 = 30;
const ELECTRIC: f32 = 0.25;
/// It is where it heard the sound within this (m: a car's engine is heard at its middle, which a
/// zombie at its side is 1 to 2.5 m from); it lets it go after `LISTEN_FOR` s, or when it has not
/// gone `stuck::MOVE` m in `STALL_FOR` s on its feet.
const THERE: f32 = 4.0;
const LISTEN_FOR: f32 = 90.0;
const STALL_FOR: f32 = 15.0;
/// A sound heard within this of the place it goes to (m) is the same one again: its progress clock
/// runs on (an engine is heard every half second).
const SAME_PLACE: f32 = 4.0;
/// Having been where it heard a sound, it does not go back to a sound there for this long (s).
const BEEN_FOR: f32 = 30.0;

/// A sound this tick: where, how far it carries, what it was.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct Noise {
    pub(crate) at: Vec3,
    pub(crate) reach: f32,
    pub(crate) what: &'static str,
}

/// A sound a zombie heard and goes to.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Heard {
    pub(crate) at: Vec3,
    pub(crate) since: u64,
    /// Where it was when it last made way, and when (its clock stands while it is down).
    made_way: (Vec3, u64),
}

#[cfg(test)]
thread_local! {
    /// `hear`'s time on this thread: the most in one tick, all of it, the ticks (µs).
    static COST: std::cell::Cell<(f64, f64, u32)> = const { std::cell::Cell::new((0.0, 0.0, 0)) };
}

/// The most and the mean `hear` took a tick on the CPU since last asked (µs), and starts again.
#[cfg(test)]
pub(crate) fn cost_taken() -> (f64, f64) {
    COST.with(|c| {
        let (most, all, n) = c.replace((0.0, 0.0, 0));
        (most, all / n.max(1) as f64)
    })
}

/// The sounds since the zombies last listened, and what they heard (for the tests).
#[derive(Default)]
pub(crate) struct Ears {
    pub(crate) noises: Vec<Noise>,
    /// Each hearing: the tick, the zombie (its pelvis), what, passed on, how far from it (m).
    #[cfg(test)]
    pub(crate) log: Vec<(u64, BodyId, &'static str, bool, f32)>,
}

impl Zombie {
    /// How far off it goes after a player (D-24): a town zombie within the aggro, a risen one
    /// within `HUNT`, unless it heard a sound with nobody within the aggro, when it goes to the
    /// sound first (D-107).
    pub(crate) fn reach(&self, aggro: f32) -> f32 {
        if self.hunts && self.wits.heard.is_none() {
            HUNT
        } else {
            aggro
        }
    }
}

impl Game {
    /// How far the sound of event `kind` at `at` carries (m; none: not a sound zombies hear).
    fn reach_of(&self, kind: &str, more: &Value) -> Option<(f32, &'static str)> {
        let s = |k| self.settings.get(k);
        use settings::K;
        let r = match kind {
            // (a mounted gun's round, D-163, as loud as the pistol's)
            "burst" => (s(K::HearPistol), "pistol"),
            "shot" => match more["kind"].as_str() {
                Some("rifle") => (s(K::HearRifle), "rifle"),
                Some("shotgun") => (s(K::HearShotgun), "shotgun"),
                _ => (s(K::HearPistol), "pistol"),
            },
            "crash" => {
                let dv = more["dv"].as_f64().unwrap_or(0.0) as f32;
                let k = (dv / CRASH_FULL).clamp(CRASH_LEAST, 1.0);
                (s(K::HearCrash) * k, "crash")
            }
            "crunch" => {
                let m = more["m"].as_f64().unwrap_or(0.0) as f32;
                (s(K::HearCrash) * (m / CRUNCH_FULL).min(1.0), "crash")
            }
            "boom" | "blown" | "erase_blast" => (s(K::HearBlast), "blast"),
            "gib" | "splat" | "instagib" => (s(K::HearGore), "gore"),
            "hit" if more["m"].as_str() != Some("flesh") => (s(K::HearKnock), "knock"),
            "tear" | "skid" | "land" | "post_down" | "snap" | "grind" | "knock" | "pane"
            | "engine" | "gate" => (s(K::HearKnock), "knock"),
            // (a lowrider's pumps whining and its dump valves, D-141's addition: as loud as a knock,
            // while they run)
            "pump" if more["n"].as_u64().unwrap_or(0) > 0 => (s(K::HearKnock), "knock"),
            "dump" => (s(K::HearKnock), "knock"),
            // (a tyre bursting and a rim coming off, D-165: as loud as a knock)
            "puncture" | "rim" => (s(K::HearKnock), "knock"),
            // (the roadster's thrusters, D-145: compressed air let go through nozzles, as loud as
            // the hardest crash while they fire)
            "thrust" if more["on"].as_u64().unwrap_or(0) > 0 => (s(K::HearCrash), "crash"),
            _ => return None,
        };
        (r.0 >= 1.0).then_some(r)
    }

    /// Event `kind` at `at`: heard by the zombies if it is a sound (`Game::event` calls it).
    pub(crate) fn sound(&mut self, kind: &str, at: Vec3, more: &Value) {
        if let Some((reach, what)) = self.reach_of(kind, more) {
            self.ears.noises.push(Noise { at, reach, what });
            // (and the bats, D-181)
            if self.bats.made {
                self.bats.heard.push((at, what));
            }
        }
    }

    /// Every running engine's sound by its revs (D-96's engines on and off, a driver in or not; a car's
    /// revs as its dial reads them, a beam car's its own).
    fn engines(&mut self) {
        let (idle, top) = (
            self.settings.get(settings::K::HearIdle),
            self.settings.get(settings::K::HearRevs),
        );
        let reach = |share: f32| idle + (top - idle).max(0.0) * share.clamp(0.0, 1.0);
        let mut out = Vec::new();
        for v in &self.vehs {
            if !v.ign.running() || v.engine <= 0.0 {
                continue;
            }
            let Some((at, _)) = pose(&self.world, v.built.chassis) else {
                continue;
            };
            let [low, high] = [v.file.engine.rpm[0], v.file.engine.rpm[1]];
            let r = reach((v.revs - low) / (high - low).max(1.0));
            let r = if v.file.engine.electric {
                r * ELECTRIC
            } else {
                r
            };
            out.push(Noise {
                at,
                reach: r,
                what: "engine",
            });
        }
        for c in &self.beams {
            if !c.ign.running() {
                continue;
            }
            let d = &c.body.drive;
            let r = reach((c.body.rpm - d.idle) / (d.redline - d.idle).max(1.0));
            out.push(Noise {
                at: c.body.frame().0,
                reach: r,
                what: "engine",
            });
        }
        self.ears
            .noises
            .extend(out.into_iter().filter(|n| n.reach > 0.0));
    }

    /// The zombies listen (before they think, D-105): those with nobody in their reach hear the
    /// sounds since last time that reach them, and go to them; smart ones pass on what they heard.
    pub(crate) fn hear(&mut self, targets: &[Vec3], aggro: f32) {
        #[cfg(test)]
        let cpu0 = smart::cpu_ns();
        self.listen(targets, aggro);
        #[cfg(test)]
        {
            let us = smart::cpu_ns().saturating_sub(cpu0) as f64 / 1000.0;
            COST.with(|c| {
                let (most, all, n) = c.get();
                c.set((most.max(us), all + us, n + 1));
            });
        }
    }

    fn listen(&mut self, targets: &[Vec3], aggro: f32) {
        let tick = self.tick;
        if !self.smart_tune.hear {
            self.ears.noises.clear();
            for z in &mut self.zombies {
                z.wits.heard = None;
            }
            return;
        }
        if tick % ENGINE_EVERY == 0 {
            self.engines();
        }
        let noises = std::mem::take(&mut self.ears.noises);
        let walls = self.settings.get(settings::K::HearWalls);
        // who listens: nobody in its reach; and what it heard let go when it is there, has gone
        // to it long enough, or makes no way
        let mut ears: Vec<(usize, Vec3, Vec3, bool)> = Vec::new();
        for (i, z) in self.zombies.iter_mut().enumerate() {
            if z.brain.is_none() {
                z.wits.heard = None;
                continue;
            }
            let Some((at, _)) = pose(&self.world, z.body.parts[h::PELVIS]) else {
                continue;
            };
            // (a risen one too only within the aggro: farther, its hunt gives way to a sound, D-107)
            let near = if z.hunts && !self.smart_tune.risers {
                HUNT
            } else {
                aggro
            };
            if targets
                .iter()
                .any(|t| (*t - at).with_y(0.0).length() < near)
            {
                z.wits.heard = None;
                continue;
            }
            let down = z.brain.as_ref().is_some_and(|b| b.now != brain::Now::Skill);
            if let Some(h) = z.wits.heard.as_mut() {
                // (its clock stands while it is down: running on, smart risers that fell on their
                // way gave up and went back to hunting from afar, D-107)
                if down {
                    h.made_way.1 += 1;
                } else if (at - h.made_way.0).with_y(0.0).length() > stuck::MOVE {
                    h.made_way = (at, tick);
                }
                let there = (h.at - at).with_y(0.0).length() < THERE;
                let long = tick >= h.since + (LISTEN_FOR / DT) as u64;
                let stalled = tick >= h.made_way.1 + (STALL_FOR / DT) as u64;
                if there {
                    z.wits.been = Some((h.at, tick));
                }
                if there || long || stalled {
                    z.wits.heard = None;
                }
            }
            if noises.is_empty() {
                continue;
            }
            let head = pose(&self.world, z.body.parts[h::HEAD]).map_or(at, |p| p.0);
            ears.push((i, at, head, z.wits.is_smart()));
        }
        for n in &noises {
            let mut heard: Vec<usize> = Vec::new();
            for &(i, at, head, smart) in &ears {
                let d = (n.at - at).with_y(0.0).length();
                if d > n.reach {
                    continue;
                }
                // (walls between muffle it)
                if d > n.reach * walls && !self.clear_sight(n.at + Vec3::Y * 0.3, head) {
                    continue;
                }
                self.heard_at(i, n, at, false, d);
                if smart {
                    heard.push(i);
                }
            }
            // (passed on to the smart ones that see one that heard it)
            if !self.smart_tune.relay || heard.is_empty() {
                continue;
            }
            for &(j, at, head, smart) in &ears {
                if !smart || heard.contains(&j) {
                    continue;
                }
                let facing =
                    State::read(&self.world, &self.zombies[j].body).rot[h::CHEST] * Vec3::Z;
                let facing = facing.with_y(0.0).normalize_or_zero();
                let sees = heard.iter().any(|&i| {
                    let Some((other, _)) = pose(&self.world, self.zombies[i].body.parts[h::HEAD])
                    else {
                        return false;
                    };
                    let to = (other - head).with_y(0.0);
                    to.length() <= smart::SEE
                        && facing.dot(to.normalize_or_zero()) >= smart::FACING
                        && self.clear_sight(head, other)
                });
                if sees {
                    let d = (n.at - at).with_y(0.0).length();
                    self.heard_at(j, n, at, true, d);
                }
            }
        }
    }

    /// Zombie `i` at `at` heard `n` (or had it passed on), `d` m off.
    fn heard_at(&mut self, i: usize, n: &Noise, at: Vec3, relayed: bool, d: f32) {
        let tick = self.tick;
        let z = &mut self.zombies[i];
        // (where it has just been and found nothing: a car left running there is heard every half
        // second, and a smart one that kept going back to it pushed at it until the stuck rule
        // took it, D-107)
        if z.wits.been.is_some_and(|(p, when)| {
            p.distance(n.at) < SAME_PLACE && tick < when + (BEEN_FOR / DT) as u64
        }) {
            return;
        }
        // (the same place again, an engine heard every half second: its progress clock runs on)
        let made_way = z
            .wits
            .heard
            .filter(|h| h.at.distance(n.at) < SAME_PLACE)
            .map_or((at, tick), |h| h.made_way);
        z.wits.heard = Some(Heard {
            at: n.at,
            since: tick,
            made_way,
        });
        #[cfg(test)]
        self.ears
            .log
            .push((tick, z.body.parts[h::PELVIS], n.what, relayed, d));
        #[cfg(not(test))]
        let _ = (d, relayed);
    }
}
