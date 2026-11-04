//! Players hurting players (D-77; the owner, 2026-11-03: "yes p2p (guns and cars) should be
//! possible but not rewarded").
//!
//! - **Rounds strike players on foot.** A player is a capsule their height and `HIT_RADIUS`
//!   round; a round or pellet that meets one before anything else stops there. What it brings is its
//!   momentum, as on a zombie (guns.rs): a player dies once the rounds' momentum reaches
//!   `SHOT_KILLS`, what takes a zombie apart (`GIB_MOMENTUM`), a round to the head counting
//!   `HEAD_TIMES`. The hurt heals once no round has struck for `HEAL_AFTER` s. Your own rounds
//!   start inside you and go out: they cannot strike you. A blast a round sets off (a barrel, a
//!   car's nose) kills as that blast (D-72), not as a gun.
//! - **A vehicle closing on you faster than one takes a zombie apart kills you** (the world's
//!   `GibSpeed` setting, D-75; 30 km/h unless changed); slower, it throws you as before (D-30,
//!   D-40).
//! - **A driver dies in a crash** that takes `CRASH_KILLS` of their vehicle's speed off within a
//!   quarter of a second (`RAM_TICKS`), whatever the vehicle, half a second after (`DIE_AFTER`);
//!   thrown from a seat, the car's stop still counts for that quarter second, and their body's
//!   own speed after it (landing hard from a throw counts too).
//! - **Not rewarded**: nobody is credited with a player's death; it counts on the dead one's row
//!   only, under its cause (D-72).

use super::*;

/// The rounds' momentum that kills a player, N·s: what takes a zombie apart (15 kg at 12 m/s,
/// D-29). The pistol's 45 a round: four to the body, two to the head; the rifle's 160: two to
/// the body, one to the head; the shotgun's twelve pellets of 20: nine of them at once.
pub(crate) const SHOT_KILLS: f32 = guns::GIB_MOMENTUM;
/// A round to the head counts this many times its momentum.
pub(crate) const HEAD_TIMES: f32 = 2.0;
/// The head: where a round meets you above this height over your feet, m.
pub(crate) const HEAD_FROM: f32 = HEIGHT - 0.3;
/// What a round meets: a capsule your height, this round (m), as wide as the body drawn
/// (shoulders about 0.4 m), not the 0.3 m one you walk in, which is a little wider than you.
pub(crate) const HIT_RADIUS: f32 = 0.2;
/// Hurt heals once no round has struck you for this long, s, all of `SHOT_KILLS` in `HEAL_IN` s.
pub(crate) const HEAL_AFTER: f32 = 3.0;
pub(crate) const HEAL_IN: f32 = 10.0;
/// A driver whose vehicle (or whose body, thrown from it) loses this much flat speed within
/// `RAM_TICKS` dies, m/s. Measured (`crashes_measured`): into a wall at 40 km/h every vehicle
/// lost 32 to 38 in a quarter second, at 50 km/h 42 to 49; braking hard from 100, 8 to 12;
/// over a 15 cm kerb at 50, 2 to 19.
pub(crate) const CRASH_KILLS: f32 = 40.0 / 3.6;
/// A crash that kills its driver kills them this many ticks after (0.5 s), as it ends.
pub(crate) const DIE_AFTER: u64 = 30;

/// What a player has taken (by their id).
#[derive(Default)]
pub(crate) struct Harm {
    /// The rounds' momentum taken, healing (N·s), and the tick of the last.
    pub(crate) hurt: f32,
    at: u64,
    /// The flat speed of what they ride (or their body thrown from it), the last `RAM_TICKS`.
    speeds: VecDeque<f32>,
    /// A crash that will kill them: the tick it does, and the speed it began at (m/s).
    doomed: Option<(u64, f32)>,
    /// The Jolt vehicle they drive, or that threw them (its slot, and the tick until which it
    /// still counts: a quarter second after the throw), and its flat speed over that time: a
    /// seat torn off in a crash throws its driver before the car has finished stopping.
    car: Option<(usize, u64)>,
    car_speeds: VecDeque<f32>,
}

/// `flat` speed into a quarter second's `speeds`: the most in it, and how much is lost since.
fn loss(speeds: &mut VecDeque<f32>, flat: f32) -> (f32, f32) {
    speeds.push_back(flat);
    if speeds.len() > RAM_TICKS {
        speeds.pop_front();
    }
    let was = speeds.iter().copied().fold(0.0, f32::max);
    (was, was - flat)
}

/// The closest points of segments `p1 q1` and `p2 q2`: their parameters along each (0 to 1).
pub(crate) fn closest(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> (f32, f32) {
    let (d1, d2, r) = (q1 - p1, q2 - p2, p1 - p2);
    let (a, e, f) = (d1.dot(d1), d2.dot(d2), d2.dot(r));
    if a <= 1e-9 && e <= 1e-9 {
        return (0.0, 0.0);
    }
    if a <= 1e-9 {
        return (0.0, (f / e).clamp(0.0, 1.0));
    }
    let c = d1.dot(r);
    if e <= 1e-9 {
        return ((-c / a).clamp(0.0, 1.0), 0.0);
    }
    let b = d1.dot(d2);
    let denom = a * e - b * b;
    let mut s = if denom > 1e-9 {
        ((b * f - c * e) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut t = (b * s + f) / e;
    if t < 0.0 {
        t = 0.0;
        s = (-c / a).clamp(0.0, 1.0);
    } else if t > 1.0 {
        t = 1.0;
        s = ((b - c) / a).clamp(0.0, 1.0);
    }
    (s, t)
}

/// Where a round from `eye` along `ray` (its whole reach) first meets a capsule from `a` to `b`
/// of `radius`: its share of the reach, and the point.
fn meets_capsule(eye: Vec3, ray: Vec3, a: Vec3, b: Vec3, radius: f32) -> Option<(f32, Vec3)> {
    let (s, t) = closest(eye, eye + ray, a, b);
    let on_ray = eye + ray * s;
    let d = on_ray.distance(a + (b - a) * t);
    if d > radius {
        return None;
    }
    let len = ray.length().max(1e-6);
    let s = (s - (radius * radius - d * d).sqrt() / len).max(0.0);
    Some((s, eye + ray * s))
}

impl Game {
    /// The nearest player on foot other than `k` a round from `eye` along `ray` meets before
    /// `upto` of its reach (where it meets the world): them, the share of the reach, the point
    /// and whether it is their head.
    pub(crate) fn round_meets_player(
        &self,
        k: usize,
        eye: Vec3,
        ray: Vec3,
        upto: f32,
    ) -> Option<(usize, f32, Vec3, bool)> {
        let mut best: Option<(usize, f32, Vec3, bool)> = None;
        for (j, p) in self.players.iter().enumerate() {
            // (not anyone in the car the shooter rides in, D-82: a passenger's rounds go out of
            // the window; a player in a car is not struck, D-77)
            if j == k || p.mode != Mode::Walk || self.same_car(k, j) {
                continue;
            }
            let Some(c) = p.character.and_then(|c| self.world.character(c).ok()) else {
                continue;
            };
            let feet = Vec3::from(c.position());
            let (a, b) = (
                feet + Vec3::Y * HIT_RADIUS,
                feet + Vec3::Y * (HEIGHT - HIT_RADIUS),
            );
            let Some((s, at)) = meets_capsule(eye, ray, a, b, HIT_RADIUS) else {
                continue;
            };
            if s <= upto && best.is_none_or(|q| s < q.1) {
                best = Some((j, s, at, at.y - feet.y > HEAD_FROM));
            }
        }
        best
    }

    /// One shot's rounds that met players: (the player, where, along what, the head). Each
    /// takes what struck them together; enough and they die (cause gun), else they are
    /// pushed by it and bleed.
    pub(crate) fn rounds_on_players(&mut self, hits: &[(usize, Vec3, Vec3, bool)], push: f32) {
        let mut took: Vec<(usize, f32, Vec3, Vec3, u32)> = Vec::new();
        for &(j, at, dir, head) in hits {
            let m = push * if head { HEAD_TIMES } else { 1.0 };
            match took.iter_mut().find(|t| t.0 == j) {
                Some(t) => {
                    t.1 += m;
                    t.3 += dir * m;
                    t.4 += 1;
                }
                None => took.push((j, m, at, dir * m, 1)),
            }
        }
        for (j, m, at, along, n) in took {
            self.hurt_player(j, m, at, along / PLAYER_MASS, n, None, Cause::Gun);
        }
    }

    /// Player `j` takes `m` N·s of hurt at `at` (`n` strokes, by player `by` if credited on
    /// the page): dead once their hurt reaches `SHOT_KILLS`, by `cause`; else their speed
    /// changes by `push` and they are told how near to death they are. Whether they died.
    pub(crate) fn hurt_player(
        &mut self,
        j: usize,
        m: f32,
        at: Vec3,
        push: Vec3,
        n: u32,
        by: Option<u32>,
        cause: Cause,
    ) -> bool {
        let tick = self.tick;
        let id = self.players[j].id;
        let h = self.pvp.entry(id).or_default();
        h.hurt += m;
        h.at = tick;
        let hurt = h.hurt;
        let mut e = json!({"flesh": true, "player": id, "n": n});
        if let Some(by) = by {
            e["by"] = json!(by);
        }
        self.event("strike", at, e);
        println!(
            "play: player {id} hurt ({}, {m:.0} N·s, {:.0} of {SHOT_KILLS:.0})",
            cause.word(),
            hurt.min(SHOT_KILLS)
        );
        if hurt >= SHOT_KILLS {
            if let Err(e) = self.kill(j, cause) {
                eprintln!("play: killed ({}): {e}", cause.word());
            }
            return true;
        }
        self.players[j].vel += push;
        // (yours alone: how near to death, and how it heals; the page reddens the view's
        // edges by it, as it does held by a zombie, without the shake)
        let msg = json!({"t": "hurt", "v": hurt / SHOT_KILLS, "after": HEAL_AFTER, "in": HEAL_IN});
        let _ = self.players[j].tx.send(Out::Text(msg.to_string()));
        false
    }

    /// A vehicle closing on a player on foot faster than this kills them, m/s: as fast as one
    /// that takes a zombie apart (the `GibSpeed` setting); slower, over 3 m/s, it throws them.
    pub(crate) fn run_over_kills(&self) -> f32 {
        self.settings.get(settings::K::GibSpeed) / 3.6
    }

    /// Whether `b` is a Jolt vehicle's: its chassis or a panel still on it.
    pub(crate) fn vehicle_body(&self, b: BodyId) -> bool {
        self.vehs.iter().any(|v| {
            v.built.chassis == b
                || v.built
                    .panels
                    .iter()
                    .any(|p| p.body == b && p.weld.is_some())
        })
    }

    /// Player `k` killed wherever they are: out of a vehicle first, or up from where their
    /// thrown body lies, as a blast does it (D-49).
    pub(crate) fn kill_aboard(&mut self, k: usize, cause: Cause) {
        // (the body falls standing where they got out, not in the seat's pose: laid there it
        // was inside the car, and a beam car crumpling round it tore itself apart)
        if self.players[k].mode != Mode::Walk {
            self.players[k].stride.pose = None;
        }
        match self.players[k].mode {
            Mode::Drive { .. } => self.exit_vehicle(k),
            Mode::Beam { .. } => self.exit_beam(k),
            // (riding shotgun, out on your side, D-82)
            Mode::Ride { .. } => self.leave_shotgun(k),
            Mode::Thrown { obj, body, .. } => {
                let at = pose(&self.world, body).map_or(Vec3::ZERO, |p| p.0);
                for slot in 0..self.vehs.len() {
                    if self.vehs[slot].by_body.values().any(|&o| o == obj) {
                        self.unseat(slot);
                    }
                }
                self.remove_obj(obj);
                let floor = self.floor_at(at.x, at.z, at.y + 1.0);
                self.players[k].character = self.make_character(at.with_y(floor + 0.05));
                self.players[k].mode = Mode::Walk;
                self.players[k].eye = None;
            }
            _ => {}
        }
        if let Err(e) = self.kill(k, cause) {
            eprintln!("play: killed ({}): {e}", cause.word());
        }
    }

    /// Each tick, after everything has moved: hurt heals; a driver (or a body thrown from a
    /// vehicle) whose speed fell by `CRASH_KILLS` within `RAM_TICKS` dies.
    pub(crate) fn harms(&mut self) {
        let tick = self.tick;
        let ids: Vec<u32> = self.players.iter().map(|p| p.id).collect();
        self.pvp.retain(|id, _| ids.contains(id));
        let heal = SHOT_KILLS * DT / HEAL_IN;
        for h in self.pvp.values_mut() {
            if (tick.saturating_sub(h.at)) as f32 * DT > HEAL_AFTER {
                h.hurt = (h.hurt - heal).max(0.0);
            }
        }
        let mut crashed = Vec::new();
        for k in 0..self.players.len() {
            let speed = match self.players[k].mode {
                Mode::Drive { veh } => self
                    .world
                    .body(self.vehs[veh].built.chassis)
                    .ok()
                    .map(|b| Vec3::from(b.linear_velocity())),
                Mode::Beam { car } => Some(self.beams[car].body.velocity()),
                // (a passenger's crash is the car's, as its driver's, D-82)
                Mode::Ride { car } => match car {
                    crate::seats::Car::Jolt(slot) => self
                        .world
                        .body(self.vehs[slot].built.chassis)
                        .ok()
                        .map(|b| Vec3::from(b.linear_velocity())),
                    crate::seats::Car::Beam(c) => Some(self.beams[c].body.velocity()),
                },
                Mode::Thrown { body, .. } => self
                    .world
                    .body(body)
                    .ok()
                    .map(|b| Vec3::from(b.linear_velocity())),
                _ => None,
            };
            let mode = self.players[k].mode;
            let id = self.players[k].id;
            let h = self.pvp.entry(id).or_default();
            if let Some((at, was)) = h.doomed {
                if tick >= at {
                    h.doomed = None;
                    crashed.push((k, was));
                }
                continue;
            }
            match mode {
                Mode::Drive { veh } => h.car = Some((veh, u64::MAX)),
                Mode::Ride {
                    car: crate::seats::Car::Jolt(slot),
                } => h.car = Some((slot, u64::MAX)),
                Mode::Thrown { .. } => {
                    if let Some((slot, u64::MAX)) = h.car {
                        h.car = Some((slot, tick + RAM_TICKS as u64));
                    }
                }
                _ => h.car = None,
            }
            if h.car.is_none_or(|c| tick > c.1) {
                h.car = None;
                h.car_speeds.clear();
            }
            let Some(v) = speed.filter(|v| v.is_finite()) else {
                h.speeds.clear();
                continue;
            };
            // what they ride (or their body, thrown), and the car that threw them
            let mut worst = loss(&mut h.speeds, v.with_y(0.0).length());
            let car = match (mode, h.car) {
                (Mode::Drive { .. } | Mode::Ride { .. }, _) => Some(v),
                (Mode::Thrown { .. }, Some((slot, _))) => self
                    .vehs
                    .get(slot)
                    .and_then(|veh| self.world.body(veh.built.chassis).ok())
                    .map(|b| Vec3::from(b.linear_velocity())),
                _ => None,
            };
            if let Some(c) = car.filter(|c| c.is_finite()) {
                let l = loss(&mut h.car_speeds, c.with_y(0.0).length());
                if l.1 > worst.1 {
                    worst = l;
                }
            }
            if worst.1 >= CRASH_KILLS {
                h.speeds.clear();
                h.car_speeds.clear();
                h.doomed = Some((tick + DIE_AFTER, worst.0));
            }
        }
        for (k, was) in crashed {
            if matches!(self.players[k].mode, Mode::Dead { .. }) {
                continue;
            }
            println!(
                "play: player {} died in a crash from {:.0} km/h",
                self.players[k].id,
                was * 3.6
            );
            self.kill_aboard(k, Cause::Car);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guns::Kind;
    use crate::guns::tests::look_at;

    /// A game far from the town (a floor of its own at x = 1000) with `n` players.
    fn far(n: usize) -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..n {
            let (tx, rx) = mpsc::channel();
            std::mem::forget(rx);
            g.join(tx);
        }
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        g
    }

    fn put(g: &mut Game, k: usize, at: Vec3) {
        let cid = g.players[k].character.expect("on foot");
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(at.with_y(0.05)))
            .unwrap();
        g.players[k].vel = Vec3::ZERO;
    }

    fn feet_of(g: &Game, k: usize) -> Vec3 {
        Vec3::from(
            g.world
                .character(g.players[k].character.expect("on foot"))
                .unwrap()
                .position(),
        )
    }

    fn dead(g: &Game, k: usize) -> bool {
        matches!(g.players[k].mode, Mode::Dead { .. })
    }

    /// Player 0 with `kind` in hand shoots player 1, `d` m ahead, at `height` over their feet,
    /// down the sights, a shot every 0.1 s, until they die (at most 12): the shots it took, and
    /// the pellets of each that struck.
    fn shots_to_kill(kind: Kind, d: f32, height: f32) -> (Option<u32>, Vec<usize>) {
        let mut g = far(2);
        put(&mut g, 0, Vec3::new(1000.0, 0.0, 0.0));
        put(&mut g, 1, Vec3::new(1000.0, 0.0, -d));
        g.players[0].gun = Some(Gun::full(kind));
        g.players[0].slot = 1;
        for _ in 0..30 {
            g.step();
        }
        let mut struck = Vec::new();
        for n in 1..=12 {
            if let Some(gun) = g.players[0].gun.as_mut() {
                gun.ready = true;
                gun.mag = gun.mag.max(1);
            }
            g.players[0].fire_at = 0;
            g.players[0].reload_at = 0;
            g.players[0].arms.pump_at = 0;
            let target = feet_of(&g, 1) + Vec3::Y * height;
            let [yaw, pitch] = look_at(&g, target);
            let i = &mut g.players[0].input;
            i.aim = true;
            i.yaw = yaw;
            i.pitch = pitch;
            i.aimed = Some([yaw, pitch]);
            i.clicks += 1;
            g.events.clear();
            g.step();
            struck.push(
                g.events
                    .iter()
                    .filter(|e| e["k"] == "strike" && e["player"] == g.players[1].id)
                    .filter_map(|e| e["n"].as_u64())
                    .sum::<u64>() as usize,
            );
            if dead(&g, 1) {
                return (Some(n), struck);
            }
            for _ in 0..5 {
                g.step();
            }
        }
        (None, struck)
    }

    /// D-77: what it takes each gun to kill a player, to the body (1.2 m up) and to the head
    /// (1.65 m), at its own distances. Also: the dead one's row counts a gun death; the
    /// shooter's row counts nothing for it.
    #[test]
    fn what_it_takes_to_shoot_a_player_dead() {
        let mut rows = Vec::new();
        for (kind, d) in [
            (Kind::Pistol, 10.0),
            (Kind::Rifle, 30.0),
            (Kind::Shotgun, 3.0),
            (Kind::Shotgun, 8.0),
            (Kind::Shotgun, 15.0),
            (Kind::Shotgun, 25.0),
        ] {
            for (part, height) in [("body", 1.2), ("head", 1.65)] {
                if kind == Kind::Shotgun && part == "head" {
                    continue;
                }
                let (n, struck) = shots_to_kill(kind, d, height);
                println!(
                    "PVP GUN: the {} at {d} m to the {part}: dead after {} shot(s); struck by each: {struck:?}",
                    kind.spec().name,
                    n.map_or("no".to_string(), |n| n.to_string())
                );
                rows.push((kind, d, part, n));
            }
        }
        let took = |k: Kind, d: f32, part: &str| {
            rows.iter()
                .find(|r| r.0 == k && r.1 == d && r.2 == part)
                .and_then(|r| r.3)
        };
        assert_eq!(took(Kind::Pistol, 10.0, "body"), Some(4));
        assert_eq!(took(Kind::Pistol, 10.0, "head"), Some(2));
        assert_eq!(took(Kind::Rifle, 30.0, "body"), Some(2));
        assert_eq!(took(Kind::Rifle, 30.0, "head"), Some(1));
        assert_eq!(took(Kind::Shotgun, 3.0, "body"), Some(1));
        assert!(took(Kind::Shotgun, 25.0, "body").is_some_and(|n| n > 1));
    }

    /// Shot dead, the dead one's row counts it under gun; nothing is credited to the shooter
    /// but the shots and hits (D-77: "possible but not rewarded"). A round meant for someone
    /// behind another stops in the one in front.
    #[test]
    fn a_shot_death_is_the_dead_one_s_only() {
        let mut g = far(3);
        for (k, name) in ["Ann", "Bo", "Cy"].iter().enumerate() {
            let id = g.players[k].id;
            g.set_name(id, name, None);
        }
        put(&mut g, 0, Vec3::new(1000.0, 0.0, 0.0));
        put(&mut g, 1, Vec3::new(1000.0, 0.0, -10.0));
        put(&mut g, 2, Vec3::new(1000.0, 0.0, -20.0));
        g.players[0].gun = Some(Gun::full(Kind::Rifle));
        g.players[0].slot = 1;
        for _ in 0..30 {
            g.step();
        }
        for _ in 0..2 {
            if let Some(gun) = g.players[0].gun.as_mut() {
                gun.ready = true;
            }
            g.players[0].fire_at = 0;
            g.players[0].arms.pump_at = 0;
            let target = feet_of(&g, 2) + Vec3::Y * 1.2;
            let [yaw, pitch] = look_at(&g, target);
            let i = &mut g.players[0].input;
            i.aim = true;
            i.yaw = yaw;
            i.pitch = pitch;
            i.aimed = Some([yaw, pitch]);
            i.clicks += 1;
            g.step();
            for _ in 0..5 {
                g.step();
            }
        }
        assert!(dead(&g, 1) && !dead(&g, 2), "Bo, in front, took both");
        let board = g.stats.board(&[]);
        let deaths = |name: &str| {
            board
                .iter()
                .find(|r| r.0 == name)
                .map(|r| r.1)
                .unwrap_or_default()
        };
        assert_eq!(deaths("Bo").gun, 1);
        assert_eq!(deaths("Ann").total(), 0);
        let counts = g.stats.counts();
        let ann = &counts.players["Ann"];
        assert_eq!((ann["shots"], ann["hits"]), (2.0, 2.0));
        let keys: Vec<&str> = ann.keys().map(|k| k.as_str()).collect();
        println!("PVP CREDIT: the shooter's row after killing Bo: {keys:?}");
        assert!(
            keys.iter()
                .all(|k| COUNTER_KEYS.contains(k) && !k.contains("player"))
        );
    }

    const COUNTER_KEYS: [&str; 18] = [
        "zombies_car",
        "zombies_gun",
        "zombies_sword",
        "zombies_blast",
        "zombies_stuck",
        "zombies_other",
        "spiders_killed",
        "spider_legs",
        "shots",
        "hits",
        "sword_hits",
        "walked_m",
        "driven_m",
        "played_s",
        "cars_wrecked",
        "engines_blown",
        "posts_down",
        "cheeseburgers",
    ];

    #[test]
    fn the_counters_listed_are_the_counters_kept() {
        let listed: Vec<&str> = crate::stats::COUNTERS.iter().map(|c| c.0).collect();
        assert_eq!(listed, COUNTER_KEYS);
    }

    /// A vehicle: a Jolt one by model (its slot) or a beam one (its car).
    #[derive(Clone, Copy, Debug)]
    enum Ride {
        Jolt(usize),
        Beam(usize),
    }

    /// `model` set down at `at` facing +z, with player 0 at its wheel.
    fn aboard(g: &mut Game, model: &str, at: Vec3) -> Option<Ride> {
        if let Some(c) = g.beams.iter().position(|b| b.model == model) {
            g.reset_beam(c, at, 0.0);
            let f = g.beams[c].body.frame().1 * Vec3::Z;
            if f.z < 0.0 {
                g.reset_beam(c, at, std::f32::consts::PI);
            }
            for _ in 0..20 {
                g.step();
            }
            g.enter_beam(0, c);
            return Some(Ride::Beam(c));
        }
        let slot = g.vehs.iter().position(|v| v.model == model)?;
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        let slot = g
            .spawn_vehicle(model, file, group, at, 0.0, false, None)
            .unwrap();
        for _ in 0..20 {
            g.step();
        }
        g.enter_vehicle(0, slot).ok()?;
        Some(Ride::Jolt(slot))
    }

    fn velocity(g: &Game, r: Ride) -> Vec3 {
        match r {
            Ride::Jolt(slot) => g
                .world
                .body(g.vehs[slot].built.chassis)
                .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity())),
            Ride::Beam(c) => g.beams[c].body.velocity(),
        }
    }

    fn launch(g: &mut Game, r: Ride, v: Vec3) {
        match r {
            Ride::Jolt(slot) => {
                let veh = &g.vehs[slot];
                let bodies: Vec<BodyId> = std::iter::once(veh.built.chassis)
                    .chain(veh.built.panels.iter().map(|p| p.body))
                    .chain(veh.seat.as_ref().map(|s| s.body))
                    .collect();
                for b in bodies {
                    if let Ok(mut b) = g.world.body_mut(b) {
                        b.activate();
                        let _ = b.set_linear_velocity(v.into());
                    }
                }
            }
            Ride::Beam(c) => {
                for n in &mut g.beams[c].body.nodes {
                    n.v = v;
                }
            }
        }
    }

    /// What one run did to the driver: the vehicle's speed as it met the wall (km/h), the most
    /// speed it lost in a quarter second (km/h), the driver thrown, dead.
    #[derive(Debug)]
    struct Crash {
        met: f32,
        lost: f32,
        thrown: bool,
        dead: bool,
    }

    /// `model` driven at `kmh` into a wall (`wall`), or on open ground braking hard (S held),
    /// or over a kerb 15 cm high (`kerb`), for 2.5 s.
    fn crash(model: &str, kmh: f32, what: &str) -> Option<Crash> {
        let mut g = far(1);
        let ahead = Vec3::new(1000.0, 0.0, 0.0);
        match what {
            "wall" => {
                g.world
                    .create_body(
                        &Shape::new_box(oxijolt::Vec3::new(6.0, 1.5, 0.5)).unwrap(),
                        &BodySettings::new_static()
                            .position(v3(ahead + Vec3::Y * 1.5))
                            .friction(0.8),
                    )
                    .unwrap();
            }
            "kerb" => {
                g.world
                    .create_body(
                        &Shape::new_box(oxijolt::Vec3::new(6.0, 0.075, 0.3)).unwrap(),
                        &BodySettings::new_static()
                            .position(v3(ahead + Vec3::Y * 0.075))
                            .friction(0.8),
                    )
                    .unwrap();
            }
            _ => {}
        }
        let r = aboard(&mut g, model, ahead - Vec3::Z * 9.0)?;
        if what == "brake" {
            g.players[0].input.f = -1.0;
        }
        launch(&mut g, r, Vec3::Z * kmh / 3.6);
        let mut speeds: VecDeque<f32> = VecDeque::new();
        let (mut lost, mut met, mut thrown) = (0.0f32, 0.0f32, false);
        for _ in 0..150 {
            g.step();
            let flat = velocity(&g, r).with_y(0.0).length();
            speeds.push_back(flat);
            if speeds.len() > RAM_TICKS {
                speeds.pop_front();
            }
            let was = speeds.iter().copied().fold(0.0, f32::max);
            if was - flat > lost {
                lost = was - flat;
                met = was;
            }
            thrown |= matches!(g.players[0].mode, Mode::Thrown { .. });
        }
        Some(Crash {
            met: met * 3.6,
            lost: lost * 3.6,
            thrown,
            dead: dead(&g, 0),
        })
    }

    /// D-77: what a crash takes off a vehicle's speed in a quarter second, by model and speed,
    /// into a wall, braking hard and over a kerb; and who it kills (`CRASH_KILLS`).
    /// (`cargo test -p play --release crashes_measured -- --ignored --nocapture`)
    #[test]
    #[ignore]
    fn crashes_measured() {
        for model in ["sedan", "police", "cyber", "motorbike", "jeep4", "dually"] {
            for (what, kmh) in [
                ("wall", 30.0),
                ("wall", 40.0),
                ("wall", 50.0),
                ("wall", 70.0),
                ("wall", 90.0),
                ("brake", 100.0),
                ("kerb", 50.0),
            ] {
                match crash(model, kmh, what) {
                    Some(c) => println!(
                        "PVP CRASH: {model} {what} at {kmh} km/h: {:.0} km/h when it began to lose, {:.0} km/h lost in a quarter second; thrown {}, dead {}",
                        c.met, c.lost, c.thrown, c.dead
                    ),
                    None => println!("PVP CRASH: {model}: none here"),
                }
            }
        }
    }

    /// D-77: into a wall at 30 km/h the driver lives; at 70 they die; braking hard from 100
    /// and over a kerb at 50 they live.
    #[test]
    fn a_hard_crash_kills_the_driver_and_a_bump_does_not() {
        for model in ["sedan", "jeep4"] {
            let soft = crash(model, 30.0, "wall").unwrap();
            let hard = crash(model, 70.0, "wall").unwrap();
            let brake = crash(model, 100.0, "brake").unwrap();
            let kerb = crash(model, 50.0, "kerb").unwrap();
            println!(
                "PVP CRASH {model}: wall 30 {soft:?}; wall 70 {hard:?}; brake from 100 {brake:?}; kerb at 50 {kerb:?}"
            );
            assert!(
                !soft.dead && hard.dead && !brake.dead && !kerb.dead,
                "{model}"
            );
        }
    }

    /// `model` driven by player 0 at `kmh` at player 1 standing 6 m ahead: the vehicle's speed
    /// as it met them (km/h), whether they died or were thrown.
    fn run_at(model: &str, kmh: f32) -> Option<(f32, bool, bool)> {
        let mut g = far(2);
        let r = aboard(&mut g, model, Vec3::new(1000.0, 0.0, -8.0))?;
        put(&mut g, 1, Vec3::new(1000.0, 0.0, 0.0));
        for _ in 0..5 {
            g.step();
        }
        let (mut met, mut thrown) = (0.0f32, false);
        for _ in 0..120 {
            // (held at its speed until its middle is 3.5 m short of them)
            let gap = feet_of_or(&g, 1).z - ride_at(&g, r).z;
            if met == 0.0 && gap > 3.5 {
                launch(&mut g, r, Vec3::Z * kmh / 3.6);
            }
            let v = velocity(&g, r).length();
            g.step();
            if met == 0.0 && (g.players[1].flying || dead(&g, 1)) {
                met = v * 3.6;
            }
            thrown |= g.players[1].flying;
        }
        Some((met, dead(&g, 1), thrown))
    }

    fn ride_at(g: &Game, r: Ride) -> Vec3 {
        match r {
            Ride::Jolt(slot) => {
                pose(&g.world, g.vehs[slot].built.chassis).map_or(Vec3::ZERO, |p| p.0)
            }
            Ride::Beam(c) => g.beams[c].body.frame().0,
        }
    }

    fn feet_of_or(g: &Game, k: usize) -> Vec3 {
        g.players[k]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map_or(Vec3::ZERO, |c| Vec3::from(c.position()))
    }

    /// D-77: a vehicle at speed runs a player down; slower, it throws them as before.
    #[test]
    fn a_vehicle_at_speed_runs_you_down() {
        let mut out = Vec::new();
        for model in ["sedan", "jeep4"] {
            for kmh in [15.0, 25.0, 35.0, 40.0] {
                let (met, died, thrown) = run_at(model, kmh).unwrap();
                println!(
                    "PVP RUN DOWN: a {model} sent at {kmh} km/h met you at {met:.0} km/h: dead {died}, thrown {thrown}"
                );
                out.push((model, kmh, died, thrown));
            }
        }
        for (model, kmh, died, thrown) in out {
            if kmh < 20.0 {
                assert!(!died && thrown, "{model} at {kmh}: thrown, alive");
            }
            if kmh > 35.0 {
                assert!(died, "{model} at {kmh}: dead");
            }
        }
    }

    #[test]
    fn a_round_meets_a_capsule_where_it_enters() {
        let (a, b) = (Vec3::new(0.0, 0.3, 10.0), Vec3::new(0.0, 1.5, 10.0));
        let eye = Vec3::new(0.0, 1.0, 0.0);
        let (s, at) = meets_capsule(eye, Vec3::Z * 100.0, a, b, 0.3).expect("meets");
        assert!(
            (at.z - 9.7).abs() < 0.01 && (s - 0.097).abs() < 1e-3,
            "{at} {s}"
        );
        assert!(meets_capsule(eye + Vec3::X * 0.31, Vec3::Z * 100.0, a, b, 0.3).is_none());
        assert!(meets_capsule(eye, -Vec3::Z * 100.0, a, b, 0.3).is_none());
        // over the head and past it
        assert!(meets_capsule(Vec3::new(0.0, 1.85, 0.0), Vec3::Z * 100.0, a, b, 0.3).is_none());
    }
}
