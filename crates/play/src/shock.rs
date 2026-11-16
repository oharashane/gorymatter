//! The gravity wand's grab electrocutes (D-95; the owner: "a longer tap grabs (electrocutes
//! creatures, but otherwise picks things up)", and of gore, electrocution "with smoke,
//! convulsions and a quick cartoon skeleton flash").
//!
//! First the grab only holds it, as it holds any thing (the owner: "first you should be able to
//! grav them unzapping for a bit, and then it starts zapping, and it should take about 5s to
//! kill"): a creature held by the part it caught (a zombie limp in it), a player carried where
//! the beam takes them, their keys doing nothing; a right click flings either. After the
//! world's `shock_after` s (`BEFORE` unless set) the current starts, and what it holds dies the
//! world's `shock_kills` s (`KILLS`) after that, the spider `shock_kills_spider` s (`KILLS_SPIDER`).
//!
//! In the current a live zombie's brain lets go and its motors are aimed each tick at its own pose
//! with every part turned a jerk (`JERK` rad about an axis that changes every `JERK_EVERY`
//! ticks, drawn from the tick and the part, so the same every run): it shakes by its own
//! muscles, nothing posed (D-03). The spider's parts are kicked (`KICK` m/s each, at a point off
//! their middles) as its walk goes on. A player held is pinned where they stand (their keys do
//! nothing) and their view shakes. Smoke rises from where the beam holds every `SMOKE_EVERY`
//! ticks, and the page flashes the skeleton of what it holds. After `KILLS` s of it the zombie,
//! the spider or the player dies (no one is safe). Let off sooner, a zombie's motors stay off
//! `STUN_AFTER` ticks and its brain takes it up again; the others go on as they were.

use super::*;

/// Seconds the grab holds before its current starts, and of the current that kill a zombie or a
/// player, and the spider (the world's settings' defaults, D-95; the owner, 2026-11-05: "i think
/// it should take 2 seconds to start, and take 10 seconds to kill a zombie and 20 seconds to kill
/// a spider (which makes you vulnerable), that makes it more fair"; then, 2026-11-15: "let's
/// change the grip electrocution to start after 5 seconds, and zap zombies in 5 more seconds,
/// spiders in 15s", D-95's second addition).
pub(crate) const BEFORE: f32 = 5.0;
pub(crate) const KILLS: f32 = 5.0;
pub(crate) const KILLS_SPIDER: f32 = 15.0;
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

/// A grab on what lives: on what, the part it caught and where on it (that part's frame; a
/// player: where on them, against their feet), how far from the eye (a player carried), the
/// tick its current starts, and whether it has.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shock {
    pub(crate) on: Target,
    pub(crate) part: Option<BodyId>,
    pub(crate) local: Vec3,
    pub(crate) dist: f32,
    pub(crate) from: u64,
    pub(crate) started: bool,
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

    /// The objects drawn for what `on` is, for the page's skeleton: only the parts still joined
    /// to it (D-95's addition, the owner: "electrocuting a zombie or spider should just shock the
    /// connected limbs, not those already disconnected"); a limb cut off or a leg lost lies still.
    fn shock_objs(&self, on: Target) -> Vec<usize> {
        let bodies: Vec<BodyId> = match on {
            Target::Zombie(p) => self
                .zombie_by_pelvis(p)
                .map(|z| {
                    let b = &self.zombies[z].body;
                    (0..b.parts.len())
                        .filter(|&i| !b.spec.parts[i].cut)
                        .map(|i| b.parts[i])
                        .collect()
                })
                .unwrap_or_default(),
            Target::Spider(i) => self.spiders.get(i).map_or(Vec::new(), |s| {
                let sp = &s.spider;
                [sp.torso, sp.abdomen]
                    .into_iter()
                    .chain(sp.segments.iter().copied().filter(|&b| !sp.is_off(b)))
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

    /// Player `k`'s grab takes `on`, caught by `part` at `at`, `dist` m off: held as a thing
    /// (a part by the point it caught), its current to start in the world's `shock_after` s.
    pub(crate) fn shock_on(
        &mut self,
        k: usize,
        on: Target,
        part: Option<BodyId>,
        at: Vec3,
        dist: f32,
    ) {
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
        let before = (self.settings.get(settings::K::ShockAfter) / DT).round() as u64;
        self.players[k].hand.shock = Some(Shock {
            on,
            part,
            local,
            dist,
            from: self.tick + before,
            started: false,
        });
        // (a zombie limp in it until the current starts)
        if let Target::Zombie(p) = on
            && let Some(z) = self.zombie_by_pelvis(p)
        {
            self.stun_zombie(z, before + 2);
        }
        // (a creature held as any thing, by the point it caught)
        if let Some(b) = part {
            self.hold_at(k, b, at, dist);
            if let Some((_, rot)) = pose(&self.world, b) {
                let i = self.players[k].input;
                self.players[k].turn = wand::view(i.yaw, i.pitch.clamp(-1.5, 1.5)).inverse() * rot;
            }
            self.players[k].rigid = true;
        }
        let by = self.players[k].id;
        self.event("wand_grab", at, json!({"by": by}));
        println!("play: player {by}'s wand holds {on:?}");
        // (a player's guns come away with the grab, their wand stays, D-95's addition)
        if let Target::Player(id) = on
            && let Some(j) = self.player_by_id(id)
        {
            self.steal_guns(k, j, at);
        }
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

    /// A right click while player `k`'s grab holds what lives: flung along `look` as a held
    /// thing is (D-28's fling, charged by how long it was held), a zombie whole and limp a
    /// moment, a player off their feet; the spider, too heavy, let go.
    pub(crate) fn fling_shocked(&mut self, k: usize, look: Vec3) {
        let Some(s) = self.players[k].hand.shock.take() else {
            return;
        };
        let p = &mut self.players[k];
        p.held = None;
        p.rigid = false;
        p.latched = true;
        let c = if p.input.charge.is_finite() {
            p.input.charge.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.shock_off(k, s);
        let kk = 0.6 + 1.4 * c;
        let speed = self.settings.get(settings::K::Fling) * kk;
        let at = self.shock_point(&s).unwrap_or(Vec3::ZERO);
        self.event("throw", at, json!({"hard": true, "beam": true}));
        match s.on {
            Target::Zombie(pelvis) => {
                let Some(z) = self.zombie_by_pelvis(pelvis) else {
                    return;
                };
                self.stun_zombie(z, crate::pulse::STUN);
                let parts = self.zombies[z].body.parts.clone();
                let whole: f32 = parts
                    .iter()
                    .filter_map(|&b| self.world.body(b).ok().and_then(|b| b.mass()))
                    .sum();
                let most = (FLING_MOST * kk / (whole * speed).max(1e-3)).min(1.0);
                for b in parts {
                    if let Ok(mut bm) = self.world.body_mut(b) {
                        let (m, v) = (bm.mass().unwrap_or(1.0), Vec3::from(bm.linear_velocity()));
                        bm.activate();
                        let _ = bm.add_impulse(((look * speed * most - v) * m).into());
                    }
                }
            }
            Target::Player(id) => {
                if let Some(j) = self.player_by_id(id) {
                    let v = &mut self.players[j];
                    v.carried = None;
                    v.jolted = 0;
                    if v.mode == Mode::Walk {
                        v.vel = look * speed.min(FLING_MOST * kk / PLAYER_MASS);
                        v.flying = true;
                    }
                }
            }
            Target::Spider(_) => {}
        }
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

    /// Each tick before the step: every grab on what lives carries it (a player) or holds it limp
    /// (a zombie); from its start its current shakes what it holds, smokes, and kills the world's
    /// `shock_kills` s on.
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
            self.carry(k, &s);
            if self.tick < s.from {
                // (held, limp, before the current)
                if let Target::Zombie(p) = s.on
                    && let Some(z) = self.zombie_by_pelvis(p)
                {
                    self.zombies[z].stunned = self.zombies[z].stunned.max(self.tick + 2);
                }
                continue;
            }
            if !s.started {
                if let Some(h) = self.players[k].hand.shock.as_mut() {
                    h.started = true;
                }
                let at = self.shock_point(&s).unwrap_or(Vec3::ZERO);
                let (by, objs) = (self.players[k].id, self.shock_objs(s.on));
                let who = match s.on {
                    Target::Player(id) => json!(id),
                    _ => Value::Null,
                };
                self.event("shock", at, json!({"by": by, "objs": objs, "who": who}));
                println!("play: player {by}'s wand electrocutes {:?}", s.on);
            }
            let ticks = self.tick - s.from;
            self.convulse(s.on);
            if ticks % SMOKE_EVERY == 0
                && let Some(at) = self.shock_point(&s)
            {
                self.event("smoke", at, json!({}));
            }
            let kills = match s.on {
                Target::Spider(_) => settings::K::ShockKillsSpider,
                _ => settings::K::ShockKills,
            };
            if ticks as f32 * DT >= self.settings.get(kills) {
                self.fry(k, s);
            }
        }
    }

    /// A player in player `k`'s grab carried toward where its beam reaches (as a held thing is,
    /// `BEAM_GAIN`, at most `BEAM_FASTEST`), their keys doing nothing.
    fn carry(&mut self, k: usize, s: &Shock) {
        let Target::Player(id) = s.on else {
            return;
        };
        let (Some(j), Some(at)) = (self.player_by_id(id), self.shock_point(s)) else {
            return;
        };
        let Some(feet) = self.players[k]
            .character
            .and_then(|c| self.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
        else {
            return;
        };
        let i = self.players[k].input;
        let p = i.pitch.clamp(-1.5, 1.5);
        let look = Vec3::new(-i.yaw.sin() * p.cos(), p.sin(), -i.yaw.cos() * p.cos());
        let target = feet + Vec3::Y * (HEIGHT - 0.18) + look * s.dist;
        let want = ((target - at) * BEAM_GAIN).clamp_length_max(BEAM_FASTEST);
        let v = &mut self.players[j];
        v.jolted = v.jolted.max(self.tick + 2);
        if v.mode == Mode::Walk {
            v.carried = Some(want);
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
                // (only the parts still joined jerk; a cut stub, which touches nothing and is not
                // drawn, is held where it is)
                let spec = self.zombies[z].body.spec.clone();
                let want: Vec<Quat> = (0..h::PART_COUNT)
                    .map(|i| {
                        if spec.parts[i].cut {
                            return state.rot[i];
                        }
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

    /// `s`'s current has run the world's `shock_kills` s: what it held dies, and the grab lets
    /// go of it.
    fn fry(&mut self, k: usize, s: Shock) {
        let by = self.players[k].id;
        let at = self.shock_point(&s).unwrap_or(Vec3::ZERO);
        let objs = self.shock_objs(s.on);
        let p = &mut self.players[k];
        p.hand.shock = None;
        p.latched = true;
        if p.rigid {
            p.held = None;
            p.rigid = false;
        }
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
