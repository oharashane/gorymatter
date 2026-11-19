//! The gravity wand's tap (D-95; the owner: "left click tap shoots something out which knocks
//! things over"): a pulse, a small body flung from the wand along your look at `SPEED` m/s,
//! untouched by its weight, that lasts `LIFE` s. Each tick before the step it looks ahead along
//! its way (as far as it goes in the tick and its radius): the first thing there is struck and
//! the pulse is spent. A zombie's motors let go `STUN` ticks and each of its parts is given
//! `DV` m/s along the pulse's way, more the higher the part (the head all of it, the feet a
//! fifth), so it goes over by its own weight and gets up on its own skill; the spider is given
//! the same, as a whole; a loose thing `DV` m/s at the point struck (at most `MOST` N·s, a car
//! `CAR_MOST`); a player is knocked back `SHOVE` m/s and, at the head, injured, as D-84 has a
//! zap (no one is safe). The world stops it.

use super::*;

/// Its speed (m/s), how long it lasts (s), its radius (m) and mass (kg).
pub(crate) const SPEED: f32 = 40.0;
pub(crate) const LIFE: f32 = 1.0;
const RADIUS: f32 = 0.12;
const MASS: f32 = 0.5;
/// What it gives what it meets: m/s, at most N·s (a vehicle at most `CAR_MOST`).
pub(crate) const DV: f32 = 5.0;
const MOST: f32 = 12_000.0;
const CAR_MOST: f32 = 1_500.0;
/// A zombie's motors let go this long (ticks).
pub(crate) const STUN: u64 = 36;
/// A player knocked back, m/s (and 1.5 up).
const SHOVE: f32 = 5.0;

/// A pulse in flight: whose (id), its body and drawn object, the tick it left.
pub(crate) struct Pulse {
    pub(crate) by: u32,
    pub(crate) body: BodyId,
    pub(crate) obj: usize,
    pub(crate) from: u64,
}

impl Game {
    /// Player `k`'s tap: a pulse from the wand along `look`.
    pub(crate) fn pulse(&mut self, k: usize, eye: Vec3, look: Vec3) {
        let by = self.players[k].id;
        // (from the wand's tip as everyone draws it, toward where your line of sight meets, so it
        // goes where you look, D-106)
        let (at, look) = self.from_the_tip(k, eye, look, SPEED * LIFE, 0.7);
        let Ok(shape) = Shape::new_sphere(RADIUS) else {
            return;
        };
        let Ok(body) = self.world.create_body(
            &shape,
            &BodySettings::new_dynamic()
                .position(v3(at))
                .linear_velocity((look * SPEED).into())
                .mass(MASS)
                .gravity_factor(0.0)
                .motion_quality(MotionQuality::LinearCast)
                .allow_sleeping(false),
        ) else {
            return;
        };
        let colour = json!({"fx": "pulse", "who": by});
        let obj = self.add_obj(
            Some(body),
            None,
            vec![Vis {
                kind: "ball",
                dims: [RADIUS, 0.0, 0.0],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour,
            }],
        );
        self.pulses.push(Pulse {
            by,
            body,
            obj,
            from: self.tick,
        });
        self.event(
            "pulse",
            at,
            json!({"by": by, "dir": [look.x, look.y, look.z]}),
        );
    }

    /// Each tick before the step: each pulse looks ahead along its way and strikes the first
    /// thing there, or is spent.
    pub(crate) fn pulses(&mut self) {
        let mut i = 0;
        while i < self.pulses.len() {
            if self.pulse_tick(i) {
                let p = self.pulses.remove(i);
                self.remove_obj(p.obj);
            } else {
                i += 1;
            }
        }
    }

    /// Pulse `i` this tick: whether it is spent.
    fn pulse_tick(&mut self, i: usize) -> bool {
        let (by, body, from) = (self.pulses[i].by, self.pulses[i].body, self.pulses[i].from);
        let Ok(b) = self.world.body(body) else {
            return true;
        };
        let (at, vel) = (Vec3::from(b.position()), Vec3::from(b.linear_velocity()));
        if (self.tick - from) as f32 * DT > LIFE {
            self.event("pulse_end", at, json!({"by": by}));
            return true;
        }
        let dir = vel.normalize_or(Vec3::Z);
        let ahead = dir * (vel.length() * DT * 1.5 + RADIUS);
        let k = self.players.iter().position(|p| p.id == by);
        // (not the car its maker rides in, D-82)
        let mut skip = k.map(|k| self.own_bodies(k)).unwrap_or_default();
        skip.push(body);
        let ray = oxijolt::RayCast::new(v3(at), ahead.into());
        let hit = self
            .world
            .cast_ray(&ray, &QueryFilter::new().exclude_bodies(&skip))
            .ok()
            .flatten();
        let upto = hit.as_ref().map_or(1.0, |h| h.fraction);
        // a player first (anyone but its maker)
        if let Some((j, _, struck, zone)) =
            self.round_meets_player(k.unwrap_or(usize::MAX), at, ahead, upto)
        {
            let push = dir.with_y(0.0).normalize_or(dir) * SHOVE + Vec3::Y * 1.5;
            self.event(
                "pulse_hit",
                struck,
                json!({"by": by, "player": self.players[j].id}),
            );
            self.wound(
                j,
                zone,
                struck,
                push,
                Some(by),
                Cause::Other,
                wounds::Hit::Zap,
            );
            return true;
        }
        let Some(h) = hit else {
            return false;
        };
        let struck = at + ahead * h.fraction;
        // (a panel of the car its maker is stuck in: a blow on it, D-196)
        if let Some(k) = k
            && self.pry_tap(k, h.body, struck, dir)
        {
            return true;
        }
        let what = if self.zombie_of(h.body).is_some() {
            "zombie"
        } else {
            "thing"
        };
        self.event("pulse_hit", struck, json!({"by": by, "what": what}));
        self.knock_over(h.body, struck, dir);
        true
    }

    /// What a pulse along `dir` does to `body`, struck at `at`.
    pub(crate) fn knock_over(&mut self, body: BodyId, at: Vec3, dir: Vec3) {
        let push = (dir.with_y(0.0).normalize_or(dir) + Vec3::Y * 0.25).normalize();
        // a zombie: motors off, and over it goes, the higher parts pushed the more
        if let Some(z) = self.zombie_of(body) {
            self.stun_zombie(z, STUN);
            let parts = self.zombies[z].body.parts.clone();
            self.topple(&parts, push);
            return;
        }
        // the spider, as a whole
        if let Some(i) = self.spiders.iter().position(|s| {
            let sp = &s.spider;
            [sp.torso, sp.abdomen].contains(&body) || sp.segments.contains(&body)
        }) {
            let parts: Vec<BodyId> = {
                let sp = &self.spiders[i].spider;
                [sp.torso, sp.abdomen]
                    .into_iter()
                    .chain(sp.segments.iter().copied().filter(|&b| !sp.is_off(b)))
                    .collect()
            };
            self.topple(&parts, push);
            return;
        }
        let Ok(b) = self.world.body(body) else {
            return;
        };
        if b.motion_type() != MotionType::Dynamic {
            return;
        }
        let in_car = self.vehs.iter().any(|v| {
            v.built.chassis == body
                || v.built
                    .panels
                    .iter()
                    .any(|p| p.body == body && p.weld.is_some())
        });
        let (body, mass) = match self.vehs.iter().find(|v| {
            v.built
                .panels
                .iter()
                .any(|p| p.body == body && p.weld.is_some())
        }) {
            Some(v) => (v.built.chassis, self.lift_mass(v.built.chassis)),
            None => (body, self.lift_mass(body)),
        };
        let most = if in_car { CAR_MOST } else { MOST };
        self.knock(body, at, push * (mass * DV).min(most));
    }

    /// `parts` (a body of several) pushed along `push`, each its mass times `DV` scaled by how
    /// high it is over the lowest of them (a fifth at the bottom, all of it at the top), the
    /// whole at most `MOST` N·s.
    fn topple(&mut self, parts: &[BodyId], push: Vec3) {
        let at: Vec<(BodyId, Vec3, f32)> = parts
            .iter()
            .filter_map(|&b| {
                let p = pose(&self.world, b)?.0;
                let m = self.world.body(b).ok()?.mass()?;
                Some((b, p, m))
            })
            .collect();
        let low = at.iter().map(|a| a.1.y).fold(f32::INFINITY, f32::min);
        let high = at.iter().map(|a| a.1.y).fold(f32::NEG_INFINITY, f32::max);
        let span = (high - low).max(0.3);
        let shares: Vec<f32> = at
            .iter()
            .map(|a| 0.2 + 0.8 * ((a.1.y - low) / span).clamp(0.0, 1.0))
            .collect();
        let whole: f32 = at.iter().zip(&shares).map(|(a, s)| a.2 * DV * s).sum();
        let scale = if whole > MOST { MOST / whole } else { 1.0 };
        for ((b, p, m), s) in at.into_iter().zip(shares) {
            self.knock(b, p, push * (m * DV * s * scale));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wand::tests::{aim, crate_at, eye, feet, put, world_of};

    /// A tap of the left button (pressed 4 ticks, let go) looking at `at`.
    fn tap(g: &mut Game, at: Vec3) {
        aim(g, at);
        g.players[0].input.grab = true;
        for _ in 0..4 {
            g.step();
        }
        g.players[0].input.grab = false;
        g.step();
    }

    /// D-95: a zombie `d` m off, facing each of four ways, tapped at its chest: whether it went
    /// over (its head under 0.6 m within 2 s), and when it was up again (over 1.3 m).
    #[test]
    fn the_pulse_knocks_zombies_over() {
        let mut rows = Vec::new();
        for d in [5.0f32, 10.0, 20.0, 30.0] {
            let (mut over, mut ups, mut n, mut hit) = (0, Vec::new(), 0, 0);
            let mut missed: Vec<String> = Vec::new();
            for facing in [0.0f32, 90.0, 180.0, 270.0] {
                let (mut g, floor) = world_of(1);
                // (the open ground south of the car lot, the zombie along +z)
                g.spawn_zombie(floor + Vec3::new(0.0, 0.0, d), facing.to_radians())
                    .expect("a zombie");
                let z = g.zombies.len() - 1;
                for _ in 0..45 {
                    g.step();
                }
                let chest = State::read(&g.world, &g.zombies[z].body).pos[h::CHEST];
                g.events.clear();
                tap(&mut g, chest);
                let (mut down, mut up) = (None, None);
                for t in 0..600 {
                    g.step();
                    hit += g
                        .events
                        .iter()
                        .filter(|e| e["k"] == "pulse_hit" && e["what"] == "zombie")
                        .count();
                    for e in g.events.iter().filter(|e| {
                        (e["k"] == "pulse_hit" && e["what"] != "zombie") || e["k"] == "pulse_end"
                    }) {
                        missed.push(format!("{} at {}", e["k"], e["at"]));
                    }
                    g.events.clear();
                    let y = State::read(&g.world, &g.zombies[z].body).pos[h::HEAD].y - floor.y;
                    if down.is_none() && t < 120 && y < 0.6 {
                        down = Some(t);
                    }
                    if down.is_some() && up.is_none() && y > 1.3 {
                        up = Some(t as f32 * DT);
                    }
                }
                n += 1;
                if down.is_some() {
                    over += 1;
                }
                ups.extend(up);
            }
            println!(
                "PULSE zombies {d} m off, four facings: struck {hit}, over {over} of {n}; up again after {:?} s; the rest {missed:?}",
                ups.iter()
                    .map(|u| (u * 10.0).round() / 10.0)
                    .collect::<Vec<_>>()
            );
            rows.push((d, over, n, hit));
        }
        assert!(rows[0].1 == rows[0].2, "{rows:?}");
        assert!(rows.iter().take(3).all(|r| r.1 * 4 >= r.2 * 3), "{rows:?}");
    }

    /// D-95: a crate, another player and the spider tapped: knocked, shoved, kicked; past its
    /// reach nothing.
    #[test]
    fn the_pulse_knocks_things_and_people() {
        let (mut g, floor) = world_of(2);
        let body = crate_at(&mut g, floor + Vec3::new(0.0, 0.0, 8.0));
        let (c, _) = pose(&g.world, body).expect("the crate");
        tap(&mut g, c);
        let mut fastest = 0.0f32;
        for _ in 0..30 {
            g.step();
            fastest = fastest.max(
                g.world
                    .body(body)
                    .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length()),
            );
        }
        // another player 8 m off
        put(&mut g, 1, floor + Vec3::new(3.0, 0.0, 8.0));
        let start = feet(&g, 1);
        let chest = start + Vec3::Y * 1.1;
        tap(&mut g, chest);
        let mut pushed = 0.0f32;
        for _ in 0..60 {
            g.step();
            pushed = pushed.max((feet(&g, 1) - start).with_y(0.0).length());
        }
        let alive = g.players[1].mode == Mode::Walk;
        let hurt = g.injured(1);
        // the spider, 10 m off
        let (mut g, floor) = world_of(1);
        g.spawn_spider(floor + Vec3::new(0.0, 0.0, 10.0), std::f32::consts::PI)
            .expect("a spider");
        let i = g.spiders.len() - 1;
        g.spiders[i].told = Some((Vec3::Z, 0.0));
        for _ in 0..60 {
            g.step();
        }
        let torso = g.spiders[i].spider.torso;
        let (t0, r0) = pose(&g.world, torso).expect("it");
        tap(&mut g, t0);
        let (mut moved, mut tilt) = (0.0f32, 0.0f32);
        for _ in 0..120 {
            g.step();
            let (t, r) = pose(&g.world, torso).expect("it");
            moved = moved.max(t.distance(t0));
            tilt = tilt.max(((r * Vec3::Y).dot(r0 * Vec3::Y)).clamp(-1.0, 1.0).acos());
        }
        println!(
            "PULSE a crate 8 m off: at most {fastest:.1} m/s; a player 8 m off at the chest: pushed {pushed:.2} m, standing {alive}, injured {hurt}; the spider 10 m off: its body moved {moved:.2} m, tipped at most {:.0} degrees",
            tilt.to_degrees()
        );
        assert!(fastest > 3.0 && pushed > 0.3 && alive && !hurt && moved > 0.2);
        let _ = eye(&g);
    }
}
