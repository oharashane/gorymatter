//! The gravity wand's grab electrocutes (D-95; the owner: "a longer tap grabs (electrocutes
//! creatures, but otherwise picks things up)", and of gore, electrocution "with smoke,
//! convulsions and a quick cartoon skeleton flash").
//!
//! Held on a live zombie, its brain lets go and its motors are aimed each tick at its own pose
//! with every part turned a jerk (`JERK` rad about an axis that changes every `JERK_EVERY`
//! ticks, drawn from the tick and the part, so the same every run): it shakes by its own
//! muscles, nothing posed (D-03). The spider's parts are kicked (`KICK` m/s each, at a point off
//! their middles) as its walk goes on. A player held is pinned where they stand (their keys do
//! nothing) and their view shakes. Smoke rises from where the beam holds every `SMOKE_EVERY`
//! ticks, and the page flashes the skeleton of what it holds. After `KILLS` s of it the zombie,
//! the spider or the player dies (no one is safe). Let off sooner, a zombie's motors stay off
//! `STUN_AFTER` ticks and its brain takes it up again; the others go on as they were.

use super::*;

/// Seconds of the grab's current that kill.
pub(crate) const KILLS: f32 = 1.5;
/// How far each of a zombie's parts is turned off its own pose (rad), and how often the jerk
/// changes (ticks).
const JERK: f32 = 0.7;
const JERK_EVERY: u64 = 3;
/// The kick to each of the spider's parts each `JERK_EVERY` ticks, m/s.
const KICK: f32 = 0.6;
/// Smoke from where the beam holds every so many ticks.
const SMOKE_EVERY: u64 = 8;
/// A zombie let off before it dies: its motors stay off this long (ticks).
const STUN_AFTER: u64 = 24;

/// What the grab electrocutes: a zombie (by its pelvis), the spider (its index), a player (id).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Target {
    Zombie(BodyId),
    Spider(usize),
    Player(u32),
}

/// A grab's current: on what, the part it caught and where on it (that part's frame; a player:
/// where on them, against their feet), and the tick it began.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shock {
    pub(crate) on: Target,
    pub(crate) part: Option<BodyId>,
    pub(crate) local: Vec3,
    pub(crate) from: u64,
}

/// A number from the tick and a part, the same every run (no randomness in the simulation).
fn mix(a: u64, b: u64) -> u64 {
    let mut x = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    x ^= x >> 29;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^ (x >> 32)
}

/// A unit way from `h`.
fn way(h: u64) -> Vec3 {
    let u = |s: u32| ((h >> s) & 0xffff) as f32 / 65535.0 * 2.0 - 1.0;
    Vec3::new(u(0), u(16), u(32)).normalize_or(Vec3::X)
}

impl Game {
    /// What a grab on `body` electrocutes, if it is a live creature's: a zombie with its brain,
    /// in one piece; the spider alive, by a part still on it.
    pub(crate) fn creature(&self, body: BodyId) -> Option<Target> {
        if let Some(z) = self.zombie_of(body) {
            let zb = &self.zombies[z];
            return (zb.brain.is_some() && !zb.gibbed)
                .then(|| Target::Zombie(zb.body.parts[h::PELVIS]));
        }
        self.spiders
            .iter()
            .position(|s| {
                let sp = &s.spider;
                s.dead.is_none()
                    && ([sp.torso, sp.abdomen].contains(&body)
                        || sp.segments.iter().any(|&b| b == body && !sp.is_off(b)))
            })
            .map(Target::Spider)
    }

    fn zombie_by_pelvis(&self, pelvis: BodyId) -> Option<usize> {
        self.zombies
            .iter()
            .position(|z| z.body.parts[h::PELVIS] == pelvis)
    }

    fn player_by_id(&self, id: u32) -> Option<usize> {
        self.players.iter().position(|p| p.id == id)
    }

    /// The objects drawn for what `on` is, for the page's skeleton.
    fn shock_objs(&self, on: Target) -> Vec<usize> {
        let bodies: Vec<BodyId> = match on {
            Target::Zombie(p) => self
                .zombie_by_pelvis(p)
                .map(|z| self.zombies[z].body.parts.clone())
                .unwrap_or_default(),
            Target::Spider(i) => self.spiders.get(i).map_or(Vec::new(), |s| {
                let sp = &s.spider;
                [sp.torso, sp.abdomen]
                    .into_iter()
                    .chain(sp.segments.iter().copied())
                    .collect()
            }),
            Target::Player(id) => {
                return self
                    .player_by_id(id)
                    .map(|j| self.players[j].puppet.clone())
                    .unwrap_or_default();
            }
        };
        (0..self.objs.len())
            .filter(|&i| {
                self.objs[i].alive && self.objs[i].body.is_some_and(|b| bodies.contains(&b))
            })
            .collect()
    }

    /// Player `k`'s grab begins electrocuting `on`, caught by `part` at `at`.
    pub(crate) fn shock_on(&mut self, k: usize, on: Target, part: Option<BodyId>, at: Vec3) {
        let local = match (part, on) {
            (Some(b), _) => {
                pose(&self.world, b).map_or(Vec3::ZERO, |(p, r)| r.inverse() * (at - p))
            }
            (None, Target::Player(id)) => self
                .player_by_id(id)
                .and_then(|j| self.players[j].character)
                .and_then(|c| self.world.character(c).ok())
                .map_or(Vec3::Y, |c| at - Vec3::from(c.position())),
            _ => Vec3::ZERO,
        };
        self.players[k].hand.shock = Some(Shock {
            on,
            part,
            local,
            from: self.tick,
        });
        let (by, objs) = (self.players[k].id, self.shock_objs(on));
        let who = match on {
            Target::Player(id) => json!(id),
            _ => Value::Null,
        };
        self.event("shock", at, json!({"by": by, "objs": objs, "who": who}));
        println!("play: player {by}'s wand electrocutes {on:?}");
    }

    /// Where the beam holds what `s` electrocutes now.
    pub(crate) fn shock_point(&self, s: &Shock) -> Option<Vec3> {
        if let Some(b) = s.part {
            return pose(&self.world, b).map(|(p, r)| p + r * s.local);
        }
        let Target::Player(id) = s.on else {
            return None;
        };
        let j = self.player_by_id(id)?;
        let c = self.world.character(self.players[j].character?).ok()?;
        Some(Vec3::from(c.position()) + s.local)
    }

    /// Whether what `s` electrocutes is still there to be: alive, the part still on it.
    fn shock_holds(&self, s: &Shock) -> bool {
        match s.on {
            Target::Zombie(p) => self.zombie_by_pelvis(p).is_some_and(|z| {
                let zb = &self.zombies[z];
                zb.brain.is_some()
                    && !zb.gibbed
                    && s.part.is_none_or(|b| {
                        zb.body
                            .parts
                            .iter()
                            .position(|&q| q == b)
                            .is_some_and(|i| !zb.body.spec.parts[i].cut)
                    })
            }),
            Target::Spider(i) => self
                .spiders
                .get(i)
                .is_some_and(|h| h.dead.is_none() && s.part.is_none_or(|b| !h.spider.is_off(b))),
            Target::Player(id) => self.player_by_id(id).is_some_and(|j| self.struck_able(j)),
        }
    }

    /// Player `k` let `s` off before it killed: a zombie's motors stay off a moment.
    pub(crate) fn shock_off(&mut self, k: usize, s: Shock) {
        if let Target::Zombie(p) = s.on
            && let Some(z) = self.zombie_by_pelvis(p)
        {
            self.stun_zombie(z, STUN_AFTER);
        }
        let at = self.shock_point(&s).unwrap_or(Vec3::ZERO);
        let (by, objs) = (self.players[k].id, self.shock_objs(s.on));
        self.event("shock_off", at, json!({"by": by, "objs": objs}));
    }

    /// Each tick before the step: every grab's current shakes what it holds, smokes, and kills
    /// at `KILLS` s.
    pub(crate) fn shocks(&mut self) {
        for k in 0..self.players.len() {
            let Some(s) = self.players[k].hand.shock else {
                continue;
            };
            let able = matches!(self.players[k].mode, Mode::Walk | Mode::Ride { .. });
            if self.players[k].wand != Some(Tool::Beam) || !able || !self.shock_holds(&s) {
                self.players[k].hand.shock = None;
                let at = self.shock_point(&s).unwrap_or(Vec3::ZERO);
                let objs = self.shock_objs(s.on);
                self.event(
                    "shock_off",
                    at,
                    json!({"by": self.players[k].id, "objs": objs}),
                );
                continue;
            }
            let ticks = self.tick - s.from;
            self.convulse(s.on);
            if ticks % SMOKE_EVERY == 0
                && let Some(at) = self.shock_point(&s)
            {
                self.event("smoke", at, json!({}));
            }
            if ticks as f32 * DT >= KILLS {
                self.fry(k, s);
            }
        }
    }

    /// One tick of `on`'s convulsions.
    fn convulse(&mut self, on: Target) {
        let jerk = self.tick / JERK_EVERY;
        match on {
            Target::Zombie(p) => {
                let Some(z) = self.zombie_by_pelvis(p) else {
                    return;
                };
                // (its brain waits, as it does stunned, D-78)
                self.zombies[z].stunned = self.zombies[z].stunned.max(self.tick + 2);
                let state = State::read(&self.world, &self.zombies[z].body);
                let want: Vec<Quat> = (0..h::PART_COUNT)
                    .map(|i| {
                        let hsh = mix(jerk, (z * 31 + i) as u64);
                        let a = if hsh & 1 == 0 { JERK } else { -JERK };
                        Quat::from_axis_angle(way(hsh >> 1), a) * state.rot[i]
                    })
                    .collect();
                if let Err(e) =
                    control::drive(&mut self.world, &self.zombies[z].body, &state, &want)
                {
                    eprintln!("play: a zombie's convulsion: {e}");
                }
            }
            Target::Spider(i) => {
                if self.tick % JERK_EVERY != 0 {
                    return;
                }
                let parts: Vec<BodyId> = {
                    let sp = &self.spiders[i].spider;
                    [sp.torso, sp.abdomen]
                        .into_iter()
                        .chain(sp.segments.iter().copied().filter(|&b| !sp.is_off(b)))
                        .collect()
                };
                for (n, b) in parts.into_iter().enumerate() {
                    let hsh = mix(jerk, 7_000 + n as u64);
                    let Some((at, _)) = pose(&self.world, b) else {
                        continue;
                    };
                    let mass = self
                        .world
                        .body(b)
                        .ok()
                        .and_then(|b| b.mass())
                        .unwrap_or(1.0);
                    self.knock(b, at + way(hsh) * 0.1, way(hsh >> 7) * mass * KICK);
                }
            }
            Target::Player(id) => {
                if let Some(j) = self.player_by_id(id) {
                    self.players[j].jolted = self.tick + 2;
                }
            }
        }
    }

    /// `s`'s current has run `KILLS` s: what it held dies, and the grab lets go of it.
    fn fry(&mut self, k: usize, s: Shock) {
        let by = self.players[k].id;
        let at = self.shock_point(&s).unwrap_or(Vec3::ZERO);
        let objs = self.shock_objs(s.on);
        self.players[k].hand.shock = None;
        self.players[k].latched = true;
        self.event("fried", at, json!({"by": by, "objs": objs}));
        match s.on {
            Target::Zombie(p) => {
                let Some(z) = self.zombie_by_pelvis(p) else {
                    return;
                };
                let was = self.zombie_alive(z);
                self.zombies[z].brain = None;
                if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[z].body.id) {
                    r.stop_motors();
                }
                self.tally_zombie(z, was, "zombies_other", Some(by));
                println!("play: player {by}'s wand electrocuted a zombie");
            }
            Target::Spider(i) => {
                self.spider_dies(i, Vec3::ZERO, 0.0, json!(by));
                println!("play: player {by}'s wand electrocuted the spider");
            }
            Target::Player(id) => {
                if let Some(j) = self.player_by_id(id) {
                    println!("play: player {by}'s wand electrocuted player {id}");
                    self.kill_aboard(j, Cause::Other);
                }
            }
        }
    }
}
