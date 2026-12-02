//! Zombies with nobody near sleep, and the one nearest each player wanders (D-168's additions; the
//! owner, 2026-11-14: "occasional zombie should wander (like the closest zombie to a player), but if
//! no one is town, no activity, they should sleep").
//!
//! - **Asleep**: a zombie with nobody near and nothing to do sleeps. One idling on its feet is put to
//!   sleep in Jolt at a moment its trunk is nearly still (its pelvis, abdomen and chest each under
//!   `CALM` m/s); its idle never stands still (its forearms swing at 1 to 4 m/s, its pelvis sways
//!   at 0.2 to 0.8, `zombie_sway_probe`), and the standing controller it stands on for its first
//!   moments bobbed it as a whole at up to 0.8 m/s, so the moment is waited for. Asleep, nothing more
//!   is done for it: no policy, no plan, no part read. A crawler is put to sleep where it lies
//!   (nobody is near to see it stop). With nobody in the town (`Game::in_town`) that is every zombie:
//!   nobody is near any of them.
//! - **Awake**: a zombie within `WAKE_NEAR` m of a player, or within its own reach of one (the
//!   aggro, a risen one's hunt), wherever they are, is awake as before; so is one that heard
//!   something while anyone is playing, one at a car's window, one walking away from the hospital, one stunned or settling,
//!   and the one nearest each player in the town, which wanders (`Nap::to`) while it has noticed
//!   nobody.
//! - **Waking** is the same body taking up where it stopped: every part woken together (Jolt wakes a
//!   touched part alone, and what is jointed to it a step later, a joint at a time), its walker going
//!   on from the pose it stood in. A touch, a round, a blast or the wand wakes it as it wakes any
//!   sleeping body, and the rest of it with it the next tick.

use super::*;

/// A zombie stays awake within this of a player (m, level), as well as within its own reach. Measured
/// (`zombie_sway_probe`): an idling zombie's head went 0.14 to 0.24 m between its farthest two places
/// in 10 s, its forearms faster and further; on the page's view (72 degrees over a screen 1080 dots
/// high) 0.2 m is two dots at 86 m and one at 172 m. Within 90 m a zombie is seen to idle, so it does;
/// beyond, a still one and an idling one look the same.
pub(crate) const WAKE_NEAR: f32 = 90.0;
/// Calm: its pelvis, abdomen and chest each slower than this (m/s). Measured (`zombie_wake_measure`,
/// eight trials of eight zombies put to sleep, then woken by a player set down 50 m off): falls in
/// the 20 s after, 33 put to sleep so, 39 at any moment, 39 never asleep (16, 10 and 15 of them in
/// the first 2 s, as they set off walking); asleep within 1.43 s of being let.
pub(crate) const CALM: f32 = 0.3;
/// With nothing to keep it awake this long (s) before it may sleep.
pub(crate) const CALM_FOR: f32 = 0.5;
/// The wanderer's walks: to a place this far off (m, from and to) in a way drawn from the tick, with
/// nothing standing between at the height of its hips and level ground there; there within `THERE`
/// m, or after `LEG_MOST` s, it stands a while (s, from and to) and goes on.
const LEG: [f32; 2] = [8.0, 20.0];
pub(crate) const THERE: f32 = 1.5;
const LEG_MOST: f32 = 30.0;
const PAUSE: [f32; 2] = [3.0, 10.0];
/// The ground where it goes is within this of the ground it stands on (m).
const LEVEL: f32 = 0.4;

/// A zombie's sleep and its wandering.
#[derive(Default)]
pub(crate) struct Nap {
    /// Asleep: its parts asleep in Jolt, its walker stopped.
    pub(crate) asleep: bool,
    /// Ticks calm with nothing to keep it awake.
    calm: u32,
    /// The one nearest a player in the town this tick: it wanders while it has noticed nobody.
    pub(crate) wanders: bool,
    /// Where it wanders to (none: standing a while), until when it walks there, and when it goes on.
    pub(crate) to: Option<Vec3>,
    pub(crate) until: u64,
    pub(crate) next: u64,
}

/// What the zombies' sleep has done since the game began: put to sleep, woken by a player near or
/// something to do, woken by a touch (a part of it awake in Jolt), wander walks begun.
#[derive(Default, Clone, Copy, Debug)]
pub(crate) struct Naps {
    pub(crate) put: u64,
    pub(crate) woke: u64,
    pub(crate) touched: u64,
    pub(crate) walks: u64,
}

/// A time from `range` (s, from and to) by `k` (0 to 1), in ticks.
fn ticks(k: f32, range: [f32; 2]) -> u64 {
    ((range[0] + k * (range[1] - range[0])) / DT) as u64
}

/// How long zombie `zi` stands before it wanders on, from `tick` (ticks).
pub(crate) fn pause(tick: u64, zi: usize) -> u64 {
    ticks(cab::roll(tick, zi as u64, 31), PAUSE)
}

impl Game {
    /// Whether zombie `zi`'s parts are all asleep in Jolt.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn zombie_asleep(&self, zi: usize) -> bool {
        self.zombies[zi]
            .body
            .parts
            .iter()
            .all(|&p| self.world.body(p).is_ok_and(|b| !b.is_active()))
    }

    /// Before the zombies decide, each tick: which sleep and which wake, and the one nearest each
    /// player in the town marked to wander (the module's note). `windows` is who is at a car's
    /// window this tick (`window_wants`).
    pub(crate) fn naps(&mut self, aggro: f32, windows: &[Option<(Vec3, Gait)>]) {
        let tick = self.tick;
        let n = self.zombies.len();
        #[cfg(test)]
        let off = self.sleep.zombies_off;
        #[cfg(not(test))]
        let off = false;
        let town = self.sleep.town.anyone;
        // (a sound keeps one awake, or wakes it, only while someone is playing: with nobody, the
        // front loader's rounds drew the town's zombies after its engine for nobody to see)
        let playing = !self.players.is_empty();
        let people: Vec<Vec3> = self.sleep.town.people.iter().map(|p| p.1).collect();
        // (every player, in the town or not: one near a zombie keeps it awake wherever they are)
        let everyone: Vec<Vec3> = (0..self.players.len())
            .filter_map(|k| self.player_at(k))
            .collect();
        let pelvis = |z: &Zombie, w: &PhysicsWorld| pose(w, z.body.parts[h::PELVIS]).map(|p| p.0);
        // the one on its feet nearest each player in the town
        let mut wanderers = vec![false; n];
        if !off {
            for p in &people {
                let near = (0..n)
                    .filter(|&i| {
                        let z = &self.zombies[i];
                        z.settle == 0
                            && !z.gibbed
                            && z.brain.as_ref().is_some_and(|b| b.want != Gait::Crawl)
                    })
                    .filter_map(|i| {
                        pelvis(&self.zombies[i], &self.world)
                            .map(|a| (i, (a - *p).with_y(0.0).length()))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((i, _)) = near {
                    wanderers[i] = true;
                }
            }
        }
        let calm_for = (CALM_FOR / DT).round() as u32;
        let mut naps = self.naps;
        // (those calm long enough to sleep this tick, put to sleep after the rest are seen to)
        let mut ready: Vec<usize> = Vec::new();
        for zi in 0..n {
            let z = &self.zombies[zi];
            let Some(br) = z.brain.as_ref() else {
                // (the dead: `lying_tick`'s)
                self.zombies[zi].nap = Nap::default();
                continue;
            };
            let Some(at) = pelvis(z, &self.world) else {
                continue;
            };
            // (within its sight in the light, D-179: before, its reach, a risen one's 300 m)
            let near = if self.smart_tune.telepathy {
                z.reach(aggro)
            } else {
                aggro
            }
            .max(WAKE_NEAR);
            let wanted = off
                || z.settle > 0
                || tick < z.stunned
                || z.eyes.on.is_some()
                || everyone
                    .iter()
                    .any(|p| (*p - at).with_y(0.0).length() < near)
                || (playing && z.wits.heard.is_some())
                // (spawned by a spell: berserk at whoever plays, wherever they are, D-177's
                // addition)
                || (playing && z.berserk_at.is_some())
                // (held by a caster, D-211)
                || self.herd.holds(z.serial)
                || windows.get(zi).copied().flatten().is_some()
                // (at a limb it is putting back on, D-206)
                || self.reattach.jobs.iter().any(|j| j.serial == z.serial)
                || z.leave != 0
                || (town && wanderers[zi]);
            if z.nap.asleep {
                let touched = z
                    .body
                    .parts
                    .iter()
                    .any(|&p| self.world.body(p).is_ok_and(|b| b.is_active()));
                if wanted || touched {
                    for &p in &z.body.parts {
                        if let Ok(mut b) = self.world.body_mut(p) {
                            b.activate();
                        }
                    }
                    if touched && !wanted {
                        naps.touched += 1;
                    } else {
                        naps.woke += 1;
                    }
                    let nap = &mut self.zombies[zi].nap;
                    nap.asleep = false;
                    nap.calm = 0;
                }
                self.zombies[zi].nap.wanders = wanderers[zi];
                continue;
            }
            if wanted {
                let nap = &mut self.zombies[zi].nap;
                nap.calm = 0;
                nap.wanders = wanderers[zi];
                continue;
            }
            // nothing to keep it awake: one idling asleep at a moment its trunk is nearly still,
            // a crawler as it lies
            #[cfg(test)]
            let calm_under = self.sleep.zombie_calm.unwrap_or(CALM);
            #[cfg(not(test))]
            let calm_under = CALM;
            let still = match br.code() as u8 {
                0 => [h::PELVIS, h::ABDOMEN, h::CHEST].iter().all(|&i| {
                    self.world
                        .body(z.body.parts[i])
                        .is_ok_and(|b| Vec3::from(b.linear_velocity()).length() < calm_under)
                }),
                5 => true,
                _ => false,
            };
            let nap = &mut self.zombies[zi].nap;
            nap.wanders = false;
            nap.to = None;
            nap.calm += 1;
            if nap.calm >= calm_for && still {
                ready.push(zi);
            }
        }
        // the ready put to sleep, but not one pressed against an awake zombie that is not ready too
        // (D-186's addition: put to sleep alone it was woken by the other's touch the next step,
        // and the two woke each other in turn, 55 times in a minute where two idle zombies had
        // come to one place on 2 m hills); it waits, ready, and sleeps with the other once both are
        for &zi in &ready {
            let pressed = (0..n).any(|o| {
                o != zi
                    && !self.zombies[o].nap.asleep
                    && !ready.contains(&o)
                    && self.zombies_touch(zi, o)
            });
            if pressed {
                continue;
            }
            let nap = &mut self.zombies[zi].nap;
            nap.asleep = true;
            nap.calm = 0;
            naps.put += 1;
            for &p in &self.zombies[zi].body.parts {
                if let Ok(mut b) = self.world.body_mut(p) {
                    let _ = b.deactivate();
                }
            }
        }
        // a wanderer standing a while: off again to a place it picks once its pause is over
        for zi in 0..n {
            let z = &self.zombies[zi];
            if !z.nap.wanders || z.nap.asleep || z.nap.to.is_some() || tick < z.nap.next {
                continue;
            }
            let Some(at) = pelvis(z, &self.world) else {
                continue;
            };
            match self.wander_to(zi, at) {
                Some(to) => {
                    let leg = (LEG_MOST / DT) as u64;
                    let nap = &mut self.zombies[zi].nap;
                    nap.to = Some(to);
                    nap.until = tick + leg;
                    naps.walks += 1;
                }
                None => {
                    self.zombies[zi].nap.next = tick + pause(tick, zi);
                }
            }
        }
        self.naps = naps;
    }

    /// Whether a part of zombie `a` touched a part of zombie `b` in the last step (only looked for
    /// when their pelvises are within 2.5 m).
    fn zombies_touch(&self, a: usize, b: usize) -> bool {
        let (za, zb) = (&self.zombies[a], &self.zombies[b]);
        let at = |z: &Zombie| pose(&self.world, z.body.parts[h::PELVIS]).map(|p| p.0);
        let (Some(pa), Some(pb)) = (at(za), at(zb)) else {
            return false;
        };
        if pa.distance(pb) > 2.5 {
            return false;
        }
        za.body.parts.iter().any(|&x| {
            zb.body
                .parts
                .iter()
                .any(|&y| self.world.were_bodies_in_contact(x, y).unwrap_or(false))
        })
    }

    /// A place for zombie `zi` (its pelvis at `at`) to wander to: `LEG` m off in a way drawn from the
    /// tick, the ground there level with its own, and nothing between at the height of its hips (the
    /// town's solids, the vehicles, the props); none in eight tries.
    fn wander_to(&self, zi: usize, at: Vec3) -> Option<Vec3> {
        let tick = self.tick;
        let ground = self.floor_at(at.x, at.z, at.y);
        let hips = at.y - ground;
        let layers = [
            oxijolt::ObjectLayer::NON_MOVING,
            oxijolt::ObjectLayer::MOVING,
            vehicle::PANEL,
            vehicle::CABIN,
        ];
        for k in 0..8u64 {
            let a = cab::roll(tick, zi as u64, 40 + k) * std::f32::consts::TAU;
            let d = LEG[0] + cab::roll(tick, zi as u64, 50 + k) * (LEG[1] - LEG[0]);
            let to = at + Vec3::new(a.sin(), 0.0, a.cos()) * d;
            let floor = self.floor_at(to.x, to.z, at.y + 1.0);
            // (level as the town's ground goes, where it has hills, D-186)
            let rise = self.ground_at(to.x, to.z) - self.ground_at(at.x, at.z);
            if (floor - ground - rise).abs() > LEVEL || !self.in_town(to) {
                continue;
            }
            let end = to.with_y(floor + hips);
            let ray = oxijolt::RayCast::new(
                RVec3::new(at.x, at.y, at.z),
                oxijolt::Vec3::new(end.x - at.x, end.y - at.y, end.z - at.z),
            );
            let hit = self
                .world
                .cast_ray(&ray, &QueryFilter::new().object_layers(&layers))
                .ok()
                .flatten();
            if hit.is_none() {
                return Some(to.with_y(floor));
            }
        }
        None
    }
}
