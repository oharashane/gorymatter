//! What a zombie knows of the players (D-179). The owner, 2026-11-15: "yeah zombies should hear as
//! much as possible, that should their guidance not just telepathically sensing nearby players".
//! Before, every zombie went after the nearest player within its reach (the aggro, 80 m; one risen
//! from a manhole 300 m), through buildings, in the dark, behind its back. Now it knows where a
//! player is only by:
//!
//! - **Sight.** A ray from its head to their chest (`CHEST` m over their feet; a player in a car,
//!   the car's middle and the car let through) that meets nothing of the town's solid structure, no
//!   vehicle (chassis or panel) and nothing loose (flesh is let through: a zombie does not hide a
//!   player). How far depends on the light where they are (`dark::LightMap`, the lamps as the page
//!   bakes them, D-100): in moonlight alone the world's `sight_dark`, in lamp light of `BRIGHT` or
//!   more (or under the sun, D-125, or in a car whose engine runs, its lamps on) the world's `aggro`,
//!   between by how lit on a log scale. That far within `AHEAD` of the way its head faces, `SIDE` of
//!   it within `SIDE_COS`, and not at all behind. It looks every `LOOK_EVERY` ticks (each zombie
//!   on its own tick), and every `WATCH_EVERY` at one it sees, a little farther (`KEEP`) than it
//!   first saw them from.
//! - **Touch.** Anyone within `TOUCH` m of its middle, whichever way it faces.
//! - **Hearing** (`hear.rs`): a sound within its reach takes it to where it was heard; a smart one
//!   passes it on to the smart ones that see it (D-105).
//!
//! While it sees or touches someone it goes after them (`Eyes::on`, their place live). Losing
//! them, it goes to where it last saw them as to a sound it heard (`Wits::heard`), and stands
//! there; nothing more, it wanders (the one nearest a player, D-168's addition) or stands. Risen
//! zombies are no different: their hunt from anywhere (D-24) is gone with the rest.
//!
//! It steers as the hunt did (D-03): only its brain's wish and gait follow from what it knows.

use super::*;
use crate::seats::Car;

/// In moonlight alone a zombie sees you from this far ahead of it (m, the world's `sight_dark`).
pub(crate) const SIGHT_DARK: f32 = 30.0;
/// Lamp light this bright where you are (the light map's units) is full light: the world's `aggro`.
/// (`prowl`'s fully lit cell; `dark::DARK`, a quarter of what the moon gives level ground, is the
/// dark's edge, and between the two the range goes on a log scale.)
pub(crate) const BRIGHT: f32 = 0.5;
/// Ahead within this of the way its head faces (cosine: 60°) it sees as far as the light lets it;
/// to its sides within `SIDE_COS` (110°) `SIDE` of that; behind, nothing.
const AHEAD: f32 = 0.5;
const SIDE_COS: f32 = -0.34;
const SIDE: f32 = 0.5;
/// A player's chest over their feet (m), where its look goes.
pub(crate) const CHEST: f32 = 1.3;
/// Within this of its middle (m, along the ground, and `TOUCH_UP` up or down) it feels you.
pub(crate) const TOUCH: f32 = 1.5;
const TOUCH_UP: f32 = 2.0;
/// A chest whose facing has less than this left across the ground (its front within 30 degrees of
/// straight down or up) looks the way its spine runs (`eyes_way`).
const FACE_DOWN: f32 = 0.5;
/// It looks every this many ticks (a quarter second), and at one it sees every `WATCH_EVERY`;
/// someone it sees it keeps seeing to `KEEP` times as far as it would first see them.
const LOOK_EVERY: u64 = 15;
const WATCH_EVERY: u64 = 6;
const KEEP: f32 = 1.25;

/// What one zombie knows of the players: the one it sees or feels now.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Eyes {
    pub(crate) on: Option<Spot>,
    /// When it looks again.
    next: u64,
    /// For the tests: times it saw someone it had not, lost them, felt someone.
    pub(crate) saw: u32,
    pub(crate) lost: u32,
    pub(crate) felt: u32,
}

/// Someone it knows of: which player, where they are (their feet; a car's middle), how.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spot {
    pub(crate) k: usize,
    pub(crate) id: u32,
    pub(crate) at: Vec3,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) touch: bool,
    /// Their index among this tick's `targets` (those outside the refuge).
    pub(crate) t: usize,
}

/// A player a zombie may see this tick: their index, id, place, the point its look goes to, how
/// far it sees them from (before its cone) and what its look passes through (their own bodies).
struct Seen {
    k: usize,
    id: u32,
    at: Vec3,
    chest: Vec3,
    range: f32,
    skip: Vec<BodyId>,
    t: usize,
}

#[cfg(test)]
thread_local! {
    /// `look`'s time on this thread: the most in one tick, all of it, the ticks (µs); its rays.
    static COST: std::cell::Cell<(f64, f64, u32, u64)> = const { std::cell::Cell::new((0.0, 0.0, 0, 0)) };
}

/// The most and the mean `look` took a tick on the CPU since last asked (µs), and its rays, and
/// starts again.
#[cfg(test)]
pub(crate) fn cost_taken() -> (f64, f64, u64) {
    COST.with(|c| {
        let (most, all, n, rays) = c.replace((0.0, 0.0, 0, 0));
        (most, all / n.max(1) as f64, rays)
    })
}

/// The looks' rays since last asked, the rest left as it was.
#[cfg(test)]
pub(crate) fn cost_taken_peek() -> u64 {
    COST.with(|c| {
        let (m, all, n, rays) = c.get();
        c.set((m, all, n, 0));
        rays
    })
}

/// How far a zombie sees someone standing in `light` (the light map's units): `dark` in moonlight
/// alone, `lit` from `BRIGHT`, between on a log scale from `dark::DARK`.
pub(crate) fn range_in(light: f32, dark: f32, lit: f32) -> f32 {
    if light <= crate::dark::DARK {
        return dark;
    }
    let k = ((light / crate::dark::DARK).ln() / (BRIGHT / crate::dark::DARK).ln()).clamp(0.0, 1.0);
    dark + (lit - dark).max(0.0) * k
}

/// Its cone: the share of its range it sees at a cosine `cos` off the way its head faces.
pub(crate) fn cone(cos: f32) -> f32 {
    if cos >= AHEAD {
        1.0
    } else if cos >= SIDE_COS {
        SIDE
    } else {
        0.0
    }
}

/// The way a zombie looks across the ground from its chest's turn: the way its chest faces, or,
/// with its chest turned to the ground or the sky (lying, crawling on its belly), the way its spine
/// runs to its head. A crawler's chest faces the ground, and what little of its facing is left
/// across the ground swung about as it crawled: it saw a player 3 m ahead one look and not the next,
/// and each time it lost them it searched round where they stood (spawnzs2) and crawled away.
pub(crate) fn eyes_way(chest: Quat) -> Vec3 {
    let ahead = (chest * Vec3::Z).with_y(0.0);
    if ahead.length() >= FACE_DOWN {
        return ahead.normalize_or_zero();
    }
    (chest * Vec3::Y)
        .with_y(0.0)
        .normalize_or(ahead.normalize_or_zero())
}

impl Game {
    /// Before the zombies decide, each tick: what each sees or feels of `ks` (the players outside the
    /// refuge, `targets`' order), and the last place of one it lost taken as a sound it goes to.
    pub(crate) fn look(&mut self, ks: &[usize], aggro: f32) {
        #[cfg(test)]
        let cpu0 = smart::cpu_ns();
        #[cfg(test)]
        let mut rays = 0u64;
        let tick = self.tick;
        let telepathy = self.smart_tune.telepathy;
        let dark = self.settings.get(settings::K::SightDark);
        let sun = self.sun_left() > 0.0;
        // each player's place, the point looked at, how lit, what the look passes through
        let mut seen: Vec<Seen> = Vec::with_capacity(ks.len());
        for (t, &k) in ks.iter().enumerate() {
            let Some(at) = self.target_at(k) else {
                continue;
            };
            let p = &self.players[k];
            let (chest, skip, lamps) = match (p.character, self.aboard(k)) {
                (Some(c), _) => {
                    let inner = self.world.character(c).ok().and_then(|c| c.inner_body());
                    (
                        at + Vec3::Y * CHEST,
                        inner.into_iter().collect::<Vec<_>>(),
                        false,
                    )
                }
                (None, Some(Car::Jolt(slot))) => (
                    at + Vec3::Y * 0.5,
                    self.car_bodies(slot),
                    self.vehs[slot].ign.running(),
                ),
                (None, Some(Car::Beam(c))) => {
                    (at + Vec3::Y * 0.5, Vec::new(), self.beams[c].ign.running())
                }
                (None, None) => (at + Vec3::Y * 0.5, Vec::new(), false),
            };
            // (a fire near is light too, D-188)
            let light = if sun || lamps {
                f32::MAX
            } else {
                self.den.light.at(at) + self.fire_light_at(at)
            };
            seen.push(Seen {
                k,
                id: p.id,
                at,
                chest,
                range: range_in(light, dark, aggro),
                skip,
                t,
            });
        }
        let most = seen.iter().map(|s| s.range).fold(0.0, f32::max) * KEEP;
        for zi in 0..self.zombies.len() {
            let z = &self.zombies[zi];
            if z.brain.is_none() || z.nap.asleep || seen.is_empty() {
                self.zombies[zi].eyes.on = None;
                continue;
            }
            let Some((mid, _)) = pose(&self.world, z.body.parts[h::PELVIS]) else {
                continue;
            };
            let was = z.eyes.on;
            // (spawned by a spell and berserk, D-177's addition, it sees and feels as every zombie
            // does: spawnzs2, the owner's "all creatures should use sight and sound to see player")
            // (the game before D-179, for a test's comparison: the nearest within its reach)
            if telepathy {
                let reach = z.reach(aggro);
                let near = seen
                    .iter()
                    .map(|s| (s, (s.at - mid).with_y(0.0).length()))
                    .filter(|(_, d)| *d < reach)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                self.zombies[zi].eyes.on = near.map(|(s, _)| Spot {
                    k: s.k,
                    id: s.id,
                    at: s.at,
                    touch: false,
                    t: s.t,
                });
                continue;
            }
            // touch: anyone within reach of its middle
            let felt = seen
                .iter()
                .filter(|s| {
                    (s.at - mid).with_y(0.0).length() < TOUCH && (s.at.y - mid.y).abs() < TOUCH_UP
                })
                .min_by(|a, b| {
                    (a.at - mid)
                        .with_y(0.0)
                        .length()
                        .total_cmp(&(b.at - mid).with_y(0.0).length())
                });
            if let Some(s) = felt {
                let e = &mut self.zombies[zi].eyes;
                if !was.is_some_and(|w| w.id == s.id) {
                    e.felt += 1;
                }
                e.on = Some(Spot {
                    k: s.k,
                    id: s.id,
                    at: s.at,
                    touch: true,
                    t: s.t,
                });
                e.next = tick + WATCH_EVERY;
                continue;
            }
            // between looks: one it sees is followed where they are now
            let keeps = was.and_then(|w| seen.iter().find(|s| s.id == w.id));
            if tick < z.eyes.next {
                let e = &mut self.zombies[zi].eyes;
                e.on = keeps.map(|s| Spot {
                    k: s.k,
                    id: s.id,
                    at: s.at,
                    touch: false,
                    t: s.t,
                });
                if was.is_some() && e.on.is_none() {
                    self.lost_sight(zi, was.unwrap().at);
                }
                continue;
            }
            // a look: the one it sees first, then the nearest it can see (from its head, the way
            // its chest faces: its head sways as it idles)
            let (Some((head, _)), Some((_, chest))) = (
                pose(&self.world, z.body.parts[h::HEAD]),
                pose(&self.world, z.body.parts[h::CHEST]),
            ) else {
                continue;
            };
            let facing = eyes_way(chest);
            let mut order: Vec<(usize, f32)> = seen
                .iter()
                .enumerate()
                .map(|(i, s)| (i, (s.at - mid).with_y(0.0).length()))
                .filter(|(_, d)| *d <= most)
                .collect();
            order.sort_by(|a, b| {
                let first = |i: usize| keeps.is_some_and(|k| k.id == seen[i].id);
                first(b.0).cmp(&first(a.0)).then(a.1.total_cmp(&b.1))
            });
            let mut found = None;
            for (i, d) in order {
                let s = &seen[i];
                let to = (s.chest - head).with_y(0.0);
                let cos = facing.dot(to.normalize_or_zero());
                let keep = if keeps.is_some_and(|k| k.id == s.id) {
                    KEEP
                } else {
                    1.0
                };
                if d > s.range * cone(cos) * keep {
                    continue;
                }
                #[cfg(test)]
                {
                    rays += 1;
                }
                if self.sees_point(head, s.chest, &s.skip) {
                    found = Some(i);
                    break;
                }
            }
            let e = &mut self.zombies[zi].eyes;
            e.on = found.map(|i| {
                let s = &seen[i];
                Spot {
                    k: s.k,
                    id: s.id,
                    at: s.at,
                    touch: false,
                    t: s.t,
                }
            });
            e.next = tick
                + if e.on.is_some() {
                    WATCH_EVERY
                } else {
                    LOOK_EVERY
                };
            if e.on.is_some_and(|o| !was.is_some_and(|w| w.id == o.id)) {
                e.saw += 1;
            }
            if let (Some(w), None) = (was, e.on) {
                self.lost_sight(zi, w.at);
            }
        }
        #[cfg(test)]
        {
            let us = smart::cpu_ns().saturating_sub(cpu0) as f64 / 1000.0;
            COST.with(|c| {
                let (m, all, n, r) = c.get();
                c.set((m.max(us), all + us, n + 1, r + rays));
            });
        }
    }

    /// Whether a zombie's look from `from` reaches `to`: nothing of the town's solid structure, no
    /// vehicle and nothing loose between (flesh let through), `skip` let through.
    pub(crate) fn sees_point(&self, from: Vec3, to: Vec3, skip: &[BodyId]) -> bool {
        let d = to - from;
        if d.length() < 0.05 {
            return true;
        }
        let layers = [
            oxijolt::ObjectLayer::NON_MOVING,
            oxijolt::ObjectLayer::MOVING,
            vehicle::PANEL,
            vehicle::CABIN,
        ];
        let ray = oxijolt::RayCast::new(v3(from), d.into());
        self.world
            .cast_ray(
                &ray,
                &QueryFilter::new()
                    .object_layers(&layers)
                    .exclude_bodies(skip),
            )
            .ok()
            .flatten()
            .is_none()
    }

    /// Zombie `zi` lost sight of whoever it saw at `at`: it goes there as to a sound it heard.
    fn lost_sight(&mut self, zi: usize, at: Vec3) {
        let tick = self.tick;
        let z = &mut self.zombies[zi];
        z.eyes.lost += 1;
        z.wits.heard = Some(crate::hear::Heard::seen(at, tick));
        z.wits.searching = None;
        #[cfg(test)]
        self.ears
            .log
            .push((tick, z.body.parts[h::PELVIS], "seen", false, 0.0));
    }

    /// The bodies of Jolt vehicle `slot`: its chassis, the panels still on it, its seats.
    pub(crate) fn car_bodies(&self, slot: usize) -> Vec<BodyId> {
        let v = &self.vehs[slot];
        let mut out = vec![v.built.chassis];
        out.extend(
            v.built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .map(|p| p.body),
        );
        out.extend(v.seat.as_ref().map(|s| s.body));
        out.extend(
            self.riders
                .iter()
                .filter(|r| r.car == Car::Jolt(slot))
                .filter_map(|r| r.seat.as_ref().map(|s| s.body)),
        );
        out
    }

    /// Where player `k` is for the zombies: their feet on foot, the car's middle in one.
    pub(crate) fn target_at(&self, k: usize) -> Option<Vec3> {
        let p = &self.players[k];
        match (p.character, p.eye) {
            (Some(c), _) => self
                .world
                .character(c)
                .ok()
                .map(|c| Vec3::from(c.position())),
            (None, Some(e)) => self
                .objs
                .get(e)
                .and_then(|o| o.body)
                .and_then(|b| pose(&self.world, b))
                .map(|(p, _)| p),
            _ => None,
        }
    }
}

/// The picture's scene (`ears_demo`, D-179): its zombie, car, door, player, and when it began.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct EarsDemo {
    first_in: Option<u64>,
    made: bool,
    id: u32,
    from: u64,
    slot: usize,
    door: usize,
    way: Vec3,
    left: Vec3,
    zombie: Vec3,
    stand: Vec3,
    opened: Option<u64>,
    shut: bool,
    zombie_made: bool,
}

/// The demo's zombie is made this long after its car (s), once the car has landed and settled.
const DEMO_SETTLE: f32 = 4.0;

impl Game {
    /// For pictures (D-179), `PLAY_EARS_DEMO=secs`: `secs` s after the first player is in (the page
    /// that films it), on the race track's straight, a zombie facing along it, a sedan parked 19 m
    /// behind it and 5 m to its left, and a player of the server's own ("sneak") 4 m behind it and
    /// 5 m to its right, who sneaks (C) across behind it, then back to the car's door, opens it,
    /// and lets it swing shut 1.5 s later. Says where, and what the zombie made of it.
    pub(crate) fn ears_demo(&mut self) {
        static ASKED: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
        let Some(secs) = *ASKED.get_or_init(|| {
            std::env::var("PLAY_EARS_DEMO")
                .ok()
                .and_then(|v| v.trim().parse().ok())
        }) else {
            return;
        };
        if self.players.is_empty() {
            return;
        }
        let first = *self.ears_demo.first_in.get_or_insert(self.tick);
        if !self.ears_demo.made {
            if ((self.tick - first) as f32) < secs / DT || self.kits.is_empty() {
                return;
            }
            self.ears_demo.made = true;
            let Some(tr) = self.city.track.as_ref() else {
                println!("play: the ears demo found no place");
                return;
            };
            let mid = (tr.line[0] + tr.line[1]) / 2.0;
            let way = tr.forward.with_y(0.0).normalize_or_zero();
            let left = Vec3::new(way.z, 0.0, -way.x);
            let at = mid - way * 40.0;
            let at = at.with_y(self.floor_at(at.x, at.z, 3.0));
            let car = at - way * 19.0 + left * 5.0;
            let Some(old) = self.vehs.iter().position(|v| v.model == "sedan") else {
                return;
            };
            let group = self.vehs[old].group;
            let Ok(file) = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))) else {
                return;
            };
            self.despawn_vehicle(old);
            // (its nose along the straight: the driver's door on the zombie's side or not, found)
            let heading = way.x.atan2(way.z).to_degrees();
            let Ok(slot) = self.spawn_vehicle(
                "sedan",
                file,
                group,
                car.with_y(at.y + 0.5),
                heading,
                false,
                None,
            ) else {
                return;
            };
            let Some(door) = self.seat_door(slot, None) else {
                return;
            };
            let dp = self.body_at(self.vehs[slot].built.panels[door].body);
            let out = (dp - car).with_y(0.0).normalize_or_zero();
            let stand = (dp + out * 1.2).with_y(at.y);
            let (tx, rx) = mpsc::channel();
            std::mem::forget(rx);
            let id = self.join(tx);
            self.set_name(id, "sneak", None);
            let start = at - way * 4.0 - left * 5.0;
            if let Some(k) = self.players.iter().position(|p| p.id == id)
                && let Some(c) = self.players[k].character
                && let Ok(mut ch) = self.world.character_mut(c)
            {
                let _ = ch.set_position(v3(start.with_y(at.y + 0.05)));
            }
            // (the zombie made once the car has landed and settled: `SETTLE` s on, the clock from
            // then)
            self.ears_demo = EarsDemo {
                first_in: Some(first),
                made: true,
                id,
                from: self.tick,
                slot,
                door,
                way,
                left,
                zombie: at,
                stand,
                opened: None,
                shut: false,
                zombie_made: false,
            };
            println!(
                "play: ears demo: zombie at ({:.2}, {:.2}, {:.2}) facing ({:.3}, {:.3}); car at ({:.2}, {:.2}); player {id} at ({:.2}, {:.2}) to the door at ({:.2}, {:.2})",
                at.x, at.y, at.z, way.x, way.z, car.x, car.z, start.x, start.z, stand.x, stand.z
            );
            return;
        }
        let d = self.ears_demo;
        let Some(k) = self.players.iter().position(|p| p.id == d.id) else {
            return;
        };
        if !d.zombie_made {
            if ((self.tick - d.from) as f32) < DEMO_SETTLE / DT {
                return;
            }
            let yaw = d.way.x.atan2(d.way.z);
            if self
                .spawn_zombie_as(0, 0, Variant::default(), false, d.zombie, yaw)
                .is_err()
            {
                return;
            }
            let z = self.zombies.len() - 1;
            self.zombies[z].wits = smart::Wits::default();
            self.ears_demo.zombie_made = true;
            self.ears_demo.from = self.tick;
            println!("play: ears demo: the zombie stands");
            return;
        }
        let t = (self.tick - d.from) as f32 * DT;
        let Some(feet) = self.target_at(k) else {
            return;
        };
        // (across behind it, then to the door; there, the door opened and let swing shut)
        let across = d.zombie - d.way * 4.0 + d.left * 5.0;
        let goal = if t < 1.0 {
            None
        } else if d.opened.is_none() && (feet - across).with_y(0.0).dot(d.left) < -0.4 {
            Some(across)
        } else {
            Some(d.stand)
        };
        let to = goal.map_or(Vec3::ZERO, |g| (g - feet).with_y(0.0));
        let p = &mut self.players[k];
        p.input.sneak = true;
        p.input.run = false;
        if to.length() > 0.3 && d.opened.is_none() {
            p.input.yaw = (-to.x).atan2(-to.z);
            p.input.f = 1.0;
        } else {
            p.input.f = 0.0;
        }
        if goal == Some(d.stand) && to.length() <= 0.3 && d.opened.is_none() {
            self.open_door(d.slot, d.door, Some(d.id));
            self.ears_demo.opened = Some(self.tick);
            println!("play: ears demo: the door opened at {t:.2} s");
        }
        if let Some(o) = d.opened
            && !d.shut
            && self.tick >= o + (1.5 / DT) as u64
        {
            self.close_door_at(d.slot, d.door, self.tick);
            self.ears_demo.shut = true;
            println!("play: ears demo: the door let swing shut at {t:.2} s");
        }
        if (self.tick - d.from) % 30 == 0 {
            if let Some(z) = self.zombies.iter().find(|z| {
                pose(&self.world, z.body.parts[h::PELVIS])
                    .is_some_and(|p| (p.0 - d.zombie).with_y(0.0).length() < 40.0)
            }) {
                let at = pose(&self.world, z.body.parts[h::PELVIS]).map_or(Vec3::ZERO, |p| p.0);
                println!(
                    "play: ears demo {t:.1} s: zombie at ({:.2}, {:.2}) sees {} heard {} (saw {}, lost {}); player at ({:.2}, {:.2})",
                    at.x,
                    at.z,
                    z.eyes.on.is_some(),
                    z.wits.heard.is_some(),
                    z.eyes.saw,
                    z.eyes.lost,
                    feet.x,
                    feet.z
                );
            }
        }
    }
}
