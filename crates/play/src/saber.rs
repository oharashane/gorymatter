//! The sword's right button (D-78). The owner, 2026-11-03: "similarly for light saber, left
//! click charges into a sword, right click should shoot out a small zap, hold down to create a
//! little electric shield".
//!
//! A click (the button let go within `TAP` ticks) shoots a zap: a bolt from the crystal along
//! where you look, the first thing within `ZAP_REACH` m it meets struck: pushed with `ZAP_PUSH`
//! N·s where it was struck; a zombie's motors let go for `STUN` ticks, so it sags or falls under
//! its own weight and its brain takes it up again after (nothing poses it); a player in its way
//! shoved (`ZAP_SHOVE` m/s along it) and their view flashed, never killed (the game has no
//! health; a zap that kills would be the owner's call). At most one zap every `ZAP_EVERY` ticks.
//!
//! Held, it raises a shield: a disc of crackling charge `SHIELD_R` m across its half, `SHIELD_OUT`
//! m before your chest, facing where you look. A round or a pellet that would pass through it
//! stops on it (the disc is a sensor the rounds' rays are cut against); a zombie's part or a
//! loose thing touching it is jolted away along its face (`JOLT` m/s, at most `JOLT_MOST` N·s, a
//! zombie's motors let go for `JOLT_STUN` ticks), each at most every `JOLT_AGAIN` ticks. It runs
//! on a charge that drains in `DRAIN` s held and comes back in `REFILL` s let go; empty, it drops
//! until let go and raised again. You walk at `PACE` m/s behind it.

use super::*;

/// A click is the button let go within this many ticks of its press.
const TAP: u64 = 12;
/// The zap: how far it reaches (m), what it pushes with (N·s), how long a zombie's motors let
/// go (ticks), how hard a player is shoved (m/s), the least ticks between zaps.
pub(crate) const ZAP_REACH: f32 = 30.0;
pub(crate) const ZAP_PUSH: f32 = 60.0;
pub(crate) const STUN: u64 = 24;
const ZAP_SHOVE: f32 = 4.0;
pub(crate) const ZAP_EVERY: u64 = 36;
/// The shield: its radius, how far before your chest, its half thickness (m).
pub(crate) const SHIELD_R: f32 = 0.6;
const SHIELD_OUT: f32 = 0.9;
const SHIELD_HALF: f32 = 0.06;
/// (its middle this far under your eye)
const SHIELD_DOWN: f32 = 0.45;
/// What it does to what touches it: the speed it gives (m/s), at most (N·s), a zombie's motors
/// let go (ticks), and again no sooner than (ticks).
const JOLT: f32 = 4.0;
const JOLT_MOST: f32 = 150.0;
const JOLT_STUN: u64 = 20;
const JOLT_AGAIN: u64 = 15;
/// Its charge: emptied in so many seconds held, filled again in so many let go; raised again
/// only with at least `RAISE` of it.
pub(crate) const DRAIN: f32 = 4.0;
pub(crate) const REFILL: f32 = 6.0;
const RAISE: f32 = 0.2;
/// Your pace behind it, m/s.
pub(crate) const PACE: f32 = 1.8;
/// Players struck (D-84, `wounds.rs`: where it strikes, not how fast): the same blade strikes
/// the same player again only once it has been out of them `BLADE_AGAIN` ticks (one pass
/// through them, one stroke), but a stroke that goes on from an arm into the chest or the head
/// is there too.
const BLADE_AGAIN: u64 = 15;
/// A real swing and a slow wave, degrees a second of your look (for the tests, D-83).
#[cfg(test)]
const SWING: f32 = 240.0;
#[cfg(test)]
const WAVE: f32 = 30.0;

/// A player's right button with the sword: presses seen, when the button went down (0: up),
/// when they may zap again, the shield's charge and whether it is up, and what it has jolted
/// lately.
#[derive(Default)]
pub(crate) struct Guard {
    presses: u32,
    held_from: u64,
    next_zap: u64,
    pub(crate) charge: f32,
    pub(crate) up: bool,
    /// Its disc now: middle and the way it faces.
    pub(crate) disc: Option<(Vec3, Vec3)>,
    jolted: Vec<(BodyId, u64)>,
    started: bool,
    /// Emptied while held: down until the button is let go.
    spent: bool,
    /// The blade the last two ticks it was lit (the tick, its points), for its speed through a
    /// player (the page's input comes every other tick: the blade moves on every other one).
    trail: VecDeque<(u64, Vec<Vec3>)>,
    /// The players the blade has struck lately (id, tick).
    cut: Vec<(u32, u64)>,
}

/// Where a segment from `a` to `b` crosses the disc at `c` facing `n`, radius `r`: the share of
/// the way along it.
pub(crate) fn through_disc(a: Vec3, b: Vec3, c: Vec3, n: Vec3, r: f32) -> Option<f32> {
    let d = b - a;
    let den = n.dot(d);
    if den.abs() < 1e-6 {
        return None;
    }
    let t = n.dot(c - a) / den;
    if !(0.0..=1.0).contains(&t) {
        return None;
    }
    ((a + d * t - c).length() <= r).then_some(t)
}

impl Game {
    /// Player `k`'s lit blade through the players (D-83; the owner, 2026-11-04: "light saber
    /// should hurt/kill other players"): each point of it swept over the last two ticks against
    /// each other player's body as drawn (`wounds::body_of`: on foot or seated, anyone's car,
    /// D-84); one met is struck where it met them (`wounds::wound`), unless the blade from the
    /// hand to them passes through their raised shield. Not you.
    pub(crate) fn blade_on_players(&mut self, k: usize) {
        let tick = self.tick;
        let Some(now) = self.players[k].blade.clone() else {
            self.players[k].guard.trail.clear();
            return;
        };
        let g = &mut self.players[k].guard;
        // (the blade lit without a break: what it was up to two ticks ago)
        if g.trail.back().is_some_and(|t| t.0 + 1 != tick) {
            g.trail.clear();
        }
        let back = g.trail.front().cloned();
        g.trail.push_back((tick, now.clone()));
        while g.trail.len() > 2 {
            g.trail.pop_front();
        }
        g.cut.retain(|&(_, t)| tick < t + BLADE_AGAIN);
        let (from, was) = back.map_or((tick, now.clone()), |b| (b.0, b.1));
        let dt = (tick - from).max(1) as f32 * DT;
        let mut met = Vec::new();
        for j in 0..self.players.len() {
            if j == k || !self.struck_able(j) {
                continue;
            }
            // (where it meets their body as drawn, D-84)
            let body = self.body_of(j, Some(k));
            let touch = |p1: Vec3, q1: Vec3| wounds::segment_worst(&body, p1, q1);
            // the fastest point of the blade whose sweep meets them; or the blade in them
            // between its points, as fast as it moves there
            let speeds: Vec<f32> = was
                .iter()
                .zip(&now)
                .map(|(w, n)| w.distance(*n) / dt)
                .collect();
            let mut best: Option<(f32, Vec3, wounds::Zone)> = None;
            for (i, (w, n)) in was.iter().zip(&now).enumerate() {
                if let Some((_, at, zone)) = touch(*w, *n) {
                    if best.is_none_or(|q| speeds[i] > q.0) {
                        best = Some((speeds[i], at, zone));
                    }
                }
            }
            let last = now.len() - 1;
            if best.is_none() {
                if let Some((s, at, zone)) = touch(now[0], now[last]) {
                    let f = s * last as f32;
                    let (i, w) = ((f.floor() as usize).min(last - 1), f.fract());
                    best = Some((speeds[i] + (speeds[i + 1] - speeds[i]) * w, at, zone));
                }
            }
            if let Some((v, at, zone)) = best {
                met.push((j, v, at, zone));
            }
        }
        let by = self.players[k].id;
        let hand = now[0];
        for (j, v, at, zone) in met {
            let who = self.players[j].id;
            if !self.struck_able(j) {
                continue;
            }
            // (still in them since it struck: the same stroke, held on until it has been out
            // of them `BLADE_AGAIN` ticks; it goes on to strike only the head or the chest)
            let cut = &mut self.players[k].guard.cut;
            let deadly = matches!(zone, wounds::Zone::Head | wounds::Zone::Chest);
            let ongoing = cut.iter().any(|c| c.0 == who);
            if let Some(c) = cut.iter_mut().find(|c| c.0 == who) {
                c.1 = tick;
                if !deadly {
                    continue;
                }
            } else {
                cut.push((who, tick));
                self.event(
                    "blade_hit",
                    at,
                    json!({"by": by, "who": who, "v": v, "head": zone == wounds::Zone::Head, "zone": zone.word()}),
                );
                self.tally(Some(by), "sword_hits", 1.0);
            }
            if let Some((s, _)) = self.shield_cut(Some(k), hand, at) {
                // (once a stroke)
                if !ongoing {
                    let stop = hand + (at - hand) * s;
                    self.event("shield_hit", stop, json!({"by": by, "blade": true}));
                    println!(
                        "play: player {who}'s shield stopped player {by}'s blade ({v:.1} m/s)"
                    );
                }
                continue;
            }
            println!(
                "play: player {by}'s blade through player {who}'s {} at {v:.1} m/s",
                zone.word()
            );
            let along = (at - hand).normalize_or_zero();
            self.wound(
                j,
                zone,
                at,
                along * 0.5,
                Some(by),
                Cause::Other,
                wounds::Hit::Blade,
            );
        }
    }

    /// The snapshot's blades section: each lit sword's player, its hand and its tip, so the
    /// others see it, in its owner's colour; then the section's length in bytes (u16), as the
    /// lines' shapes have theirs (a page reading only as far as those reads as before).
    pub(crate) fn blades_sent(&self) -> Vec<u8> {
        let lit: Vec<(u32, Vec3, Vec3)> = self
            .players
            .iter()
            // (riding shotgun too, D-82)
            .filter(|p| {
                matches!(p.mode, Mode::Walk | Mode::Ride { .. }) && p.wand == Some(Tool::Sword)
            })
            .filter(|p| !(p.slot == 1 && p.gun.is_some()))
            .filter_map(|p| {
                let b = p.blade.as_ref()?;
                Some((p.id, *b.first()?, *b.last()?))
            })
            .take(255)
            .collect();
        let mut out = vec![lit.len() as u8];
        for (id, hand, tip) in lit {
            out.extend((id as u16).to_le_bytes());
            for f in [hand.x, hand.y, hand.z, tip.x, tip.y, tip.z] {
                out.extend(f.to_le_bytes());
            }
        }
        let n = out.len() as u16;
        out.extend(n.to_le_bytes());
        out
    }

    /// The shields up now: whose (index), their disc.
    fn shields(&self) -> Vec<(usize, Vec3, Vec3)> {
        self.players
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                p.guard.up
                    && p.wand == Some(Tool::Sword)
                    && matches!(p.mode, Mode::Walk | Mode::Ride { .. })
            })
            .filter_map(|(k, p)| p.guard.disc.map(|(c, n)| (k, c, n)))
            .collect()
    }

    /// A round from `a` to `b` fired by player `by_k` (or nobody): where it stops on a shield
    /// that is not the shooter's own, the share of the way, if one is in the way.
    pub(crate) fn shield_cut(&self, by_k: Option<usize>, a: Vec3, b: Vec3) -> Option<(f32, usize)> {
        self.shields()
            .into_iter()
            .filter(|s| Some(s.0) != by_k)
            .filter_map(|(k, c, n)| through_disc(a, b, c, n, SHIELD_R).map(|t| (t, k)))
            .min_by(|x, y| x.0.total_cmp(&y.0))
    }

    /// Zombie `z`'s motors let go for `ticks`: it sags under its own weight; its brain takes
    /// it up again after.
    pub(crate) fn stun_zombie(&mut self, z: usize, ticks: u64) {
        if self.zombies[z].brain.is_none() {
            return;
        }
        if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[z].body.id) {
            r.stop_motors();
        }
        let until = self.tick + ticks;
        self.zombies[z].stunned = self.zombies[z].stunned.max(until);
    }

    fn zombie_of(&self, body: BodyId) -> Option<usize> {
        self.zombies
            .iter()
            .position(|z| z.body.parts.contains(&body))
    }

    /// The sword's right button (`sword` calls it each tick): a click zaps, held raises the
    /// shield; the charge drains and fills.
    pub(crate) fn saber_right(&mut self, k: usize, eye: Vec3, look: Vec3) {
        let input = self.players[k].input;
        let tick = self.tick;
        // (the hands' throws, the right button's presses, are this button's while the sword
        // is out; they are counted here and not left for the hands)
        self.players[k].thrown = input.throws;
        let g = &mut self.players[k].guard;
        if !g.started {
            g.started = true;
            g.charge = 1.0;
            g.presses = input.throws;
        }
        let pressed = input.throws != g.presses;
        g.presses = input.throws;
        let mut zap = false;
        if input.guard {
            if g.held_from == 0 {
                g.held_from = tick;
            }
        } else if g.held_from != 0 {
            // let go: a click if it was short and the shield never rose
            if tick - g.held_from <= TAP && !g.up {
                zap = true;
            }
            g.held_from = 0;
        } else if pressed {
            // (pressed and let go between two inputs)
            zap = true;
        }
        let held_long = g.held_from != 0 && tick - g.held_from > TAP;
        let was = g.up;
        if g.held_from == 0 {
            g.spent = false;
        }
        g.up = if held_long && !g.spent {
            if g.up {
                g.charge > 0.0
            } else {
                g.charge >= RAISE
            }
        } else {
            false
        };
        if was && !g.up && held_long {
            g.spent = true;
        }
        if g.up {
            g.charge = (g.charge - DT / DRAIN).max(0.0);
        } else {
            g.charge = (g.charge + DT / REFILL).min(1.0);
        }
        let up = g.up;
        let charge = g.charge;
        let id = self.players[k].id;
        if was != up {
            self.event(
                if up { "shield_on" } else { "shield_off" },
                eye,
                json!({"by": id, "charge": charge}),
            );
        }
        if up {
            self.shield_tick(k, eye, look);
        } else {
            self.players[k].guard.disc = None;
        }
        if zap && tick >= self.players[k].guard.next_zap {
            self.players[k].guard.next_zap = tick + ZAP_EVERY;
            self.zap(k, eye, look);
        }
    }

    /// The shield up: its disc before your chest, what touches it jolted away, its place told.
    fn shield_tick(&mut self, k: usize, eye: Vec3, look: Vec3) {
        let c = eye - Vec3::Y * SHIELD_DOWN + look * SHIELD_OUT;
        self.players[k].guard.disc = Some((c, look));
        let tick = self.tick;
        self.players[k]
            .guard
            .jolted
            .retain(|&(_, t)| tick < t + JOLT_AGAIN);
        // (what touches the disc: a thin cylinder whose axis is your look)
        let turn = Quat::from_rotation_arc(Vec3::Y, look);
        // (riding shotgun, not the car you are in, D-82)
        let own = self.own_bodies(k);
        let touching: Vec<BodyId> = Shape::new_cylinder(SHIELD_HALF, SHIELD_R)
            .ok()
            .and_then(|shape| {
                let q = oxijolt::CollideShape::new(&shape, v3(c), turn.into());
                self.world
                    .collide_shape(&q, &crate::seats::tool_filter(&own))
                    .ok()
            })
            .map(|hits| hits.into_iter().map(|h| h.body).collect())
            .unwrap_or_default();
        let mut jolted = Vec::new();
        for body in touching {
            if jolted.contains(&body) || self.players[k].guard.jolted.iter().any(|j| j.0 == body) {
                continue;
            }
            let Ok(mut b) = self.world.body_mut(body) else {
                continue;
            };
            if b.motion_type() != MotionType::Dynamic {
                continue;
            }
            let mass = b.mass().unwrap_or(1.0);
            b.activate();
            let push = look.with_y(0.0).normalize_or(look) + Vec3::Y * 0.2;
            let _ = b.add_impulse((push * (JOLT * mass).min(JOLT_MOST)).into());
            jolted.push(body);
        }
        let id = self.players[k].id;
        for &body in &jolted {
            self.players[k].guard.jolted.push((body, tick));
            if let Some(z) = self.zombie_of(body) {
                self.stun_zombie(z, JOLT_STUN);
            }
            let at = self.body_at(body);
            self.event("jolt", at, json!({"by": id}));
        }
        if tick % 6 == 0 {
            let charge = self.players[k].guard.charge;
            self.event(
                "shield",
                c,
                json!({"by": id, "n": [look.x, look.y, look.z], "r": SHIELD_R, "charge": charge}),
            );
        }
    }

    /// A zap from player `k`: the bolt from the crystal along where they look, the first thing
    /// within reach struck (a player's capsule too), a shield in the way stopping it.
    fn zap(&mut self, k: usize, eye: Vec3, look: Vec3) {
        let id = self.players[k].id;
        let right = look.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(look);
        let hand = eye + right * 0.25 - up * 0.25 + look * 0.3;
        // (its way as a round's, D-84: out of the car you sit in, through glass, to a player,
        // a raised shield, or what stops it)
        let (mut body, mut struck, mut to) = (None, None, eye + look * ZAP_REACH);
        match self.round_path(k, eye, look * ZAP_REACH) {
            wounds::End::Player(j, s, _, zone) => {
                struck = Some((j, zone));
                to = eye + look * ZAP_REACH * s;
            }
            wounds::End::Shield(s) => {
                to = eye + look * ZAP_REACH * s;
                self.event("shield_hit", to, json!({"by": id}));
            }
            wounds::End::Thing(b, s) => {
                body = Some(b);
                to = eye + look * ZAP_REACH * s;
            }
            wounds::End::Nothing => {}
        }
        let r = |v: Vec3| [v.x, v.y, v.z];
        self.event(
            "zap",
            hand,
            json!({"by": id, "from": r(hand), "to": r(to), "hit": body.is_some() || struck.is_some()}),
        );
        if let Some((j, zone)) = struck {
            // knocked back, injured at the head (D-84), and their view flashed
            let who = self.players[j].id;
            self.tally(Some(id), "sword_hits", 1.0);
            let push = look * ZAP_SHOVE + Vec3::Y * 1.5;
            if !self.wound(j, zone, to, push, Some(id), Cause::Other, wounds::Hit::Zap) {
                self.event("zapped", to, json!({"by": id, "who": who}));
            }
            return;
        }
        let Some(body) = body else {
            return;
        };
        if let Some(z) = self.zombie_of(body) {
            self.stun_zombie(z, STUN);
        }
        self.knock(body, to, look * ZAP_PUSH);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guns::tests::{feet, look_at, put};

    /// A game with `n` players, the first holding the sword at (x, z) looking along `yaw`.
    fn with_sword(n: usize, x: f32, z: f32, yaw: f32) -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..n {
            let (tx, rx) = mpsc::channel();
            std::mem::forget(rx);
            g.join(tx);
        }
        g.players[0].slot = 2;
        g.players[0].wand = Some(Tool::Sword);
        put(&mut g, Vec3::new(x, 0.0, z));
        g.players[0].input.yaw = yaw;
        for _ in 0..30 {
            g.step();
        }
        g
    }

    /// A click of the right button: pressed and let go between two inputs.
    fn click(g: &mut Game) {
        g.players[0].input.throws += 1;
        g.step();
    }

    /// Zombie `z` watched 10 s: its head's lowest, when it went under 0.6 m (down), and when
    /// it was back over 1.3 m after that (up).
    fn sag(g: &mut Game, z: usize) -> (f32, Option<u64>, Option<u64>) {
        let (mut low, mut down, mut up) = (f32::MAX, None, None);
        for t in 0..600 {
            g.step();
            let y = State::read(&g.world, &g.zombies[z].body).pos[h::HEAD].y;
            low = low.min(y);
            if down.is_none() && y < 0.6 {
                down = Some(t);
            }
            if down.is_some() && up.is_none() && y > 1.3 {
                up = Some(t);
            }
        }
        (low, down, up)
    }

    fn secs(t: Option<u64>) -> String {
        t.map_or("never in 10 s".into(), |t| {
            format!("{:.2} s", t as f32 * DT)
        })
    }

    fn count(g: &Game, k: &str) -> usize {
        g.events.iter().filter(|e| e["k"] == k).count()
    }

    /// D-78: a click zaps what you look at within its reach; a zombie's motors let go; a crate
    /// and a car's panel are pushed; no more than one zap every `ZAP_EVERY` ticks.
    #[test]
    fn a_lit_blade_is_sent_to_everyone() {
        let mut g = with_sword(1, 0.0, 200.0, 0.0);
        let unlit = g.blades_sent();
        g.players[0].input.grab = true;
        for _ in 0..30 {
            g.step();
        }
        let sent = g.blades_sent();
        let f = |o: usize| f32::from_le_bytes(sent[o..o + 4].try_into().unwrap());
        let hand = Vec3::new(f(3), f(7), f(11));
        let tip = Vec3::new(f(15), f(19), f(23));
        eprintln!(
            "BLADE sent: {} bytes unlit, {} lit; hand {hand:.2}, tip {tip:.2}, {:.2} m",
            unlit.len(),
            sent.len(),
            hand.distance(tip)
        );
        assert_eq!(unlit, vec![0, 1, 0]);
        assert_eq!((sent[0], sent[1]), (1, g.players[0].id as u8));
        assert_eq!(sent.len(), 1 + 26 + 2);
        assert!(hand.distance(tip) > 0.5 && (hand - feet(&g)).length() < 2.5);
    }

    #[test]
    fn a_zap_strikes_what_you_look_at() {
        // its reach: the warehouse's north wall (its face at z -186) from 29 and 31 m
        for d in [29.0f32, 31.0] {
            let mut g = with_sword(1, -45.0, -186.0 + d, 0.0);
            g.players[0].input.pitch = 0.0;
            g.events.clear();
            click(&mut g);
            let zap = g
                .events
                .iter()
                .find(|e| e["k"] == "zap")
                .expect("a zap")
                .clone();
            eprintln!(
                "ZAP at the wall from {d} m: struck {}, to {}",
                zap["hit"], zap["to"]
            );
            assert_eq!(zap["hit"].as_bool(), Some(d < ZAP_REACH));
        }
        // clicking every tick for 3 s
        let mut g = with_sword(1, -45.0, -170.0, 0.0);
        g.events.clear();
        let mut zaps = Vec::new();
        for t in 0..180 {
            g.events.clear();
            click(&mut g);
            if count(&g, "zap") > 0 {
                zaps.push(t);
            }
        }
        eprintln!(
            "ZAP clicked every tick for 3 s: {} zaps, {} ticks apart",
            zaps.len(),
            zaps.windows(2).map(|w| w[1] - w[0]).min().unwrap_or(0)
        );
        assert_eq!(zaps.len() as u64, 180u64.div_ceil(ZAP_EVERY));
        // a zombie 5 m off (open ground north of the town): its motors let go, it sags, then
        // its brain has it again
        let mut g = with_sword(1, 0.0, 200.0, 0.0);
        let at = feet(&g) - Vec3::Z * 5.0;
        g.spawn_zombie(at, 0.0).expect("a zombie");
        for _ in 0..60 {
            g.step();
        }
        let z = g.zombies.len() - 1;
        let chest = State::read(&g.world, &g.zombies[z].body).pos[h::CHEST];
        let [yaw, pitch] = look_at(&g, chest);
        g.players[0].input.yaw = yaw;
        g.players[0].input.pitch = pitch;
        let before = State::read(&g.world, &g.zombies[z].body);
        click(&mut g);
        let stunned = g.zombies[z].stunned > g.tick;
        let v = State::read(&g.world, &g.zombies[z].body).vel[h::CHEST] - before.vel[h::CHEST];
        let (low, down, up) = sag(&mut g, z);
        eprintln!(
            "ZAP a zombie at 5 m: stunned {stunned} for {:.2} s, its chest's speed changed {:.2} m/s; its head {low:.2} m up at the lowest, down (under 0.6 m) at {}, up again (over 1.3 m) at {}",
            STUN as f32 * DT,
            v.length(),
            secs(down),
            secs(up)
        );
        assert!(stunned);
        // the same zombie's motors let go so long, without a push
        for ticks in [12u64, 24, 48] {
            let mut g = with_sword(1, 0.0, 200.0, 0.0);
            g.spawn_zombie(feet(&g) - Vec3::Z * 5.0, 0.0)
                .expect("a zombie");
            for _ in 0..60 {
                g.step();
            }
            let z = g.zombies.len() - 1;
            g.stun_zombie(z, ticks);
            let (low, down, up) = sag(&mut g, z);
            eprintln!(
                "STUN {:.2} s: its head {low:.2} m up at the lowest, down at {}, up again at {}",
                ticks as f32 * DT,
                secs(down),
                secs(up)
            );
        }
        // a crate and a car's panel
        let mut g = with_sword(1, 0.0, 200.0, 0.0);
        let at = feet(&g) - Vec3::Z * 6.0 + Vec3::Y * 0.5;
        let crate_body = g
            .world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.5, 0.5, 0.5)).expect("a box"),
                &BodySettings::new_dynamic()
                    .position(v3(at))
                    .mass(30.0)
                    .friction(0.8),
            )
            .expect("a crate");
        for _ in 0..30 {
            g.step();
        }
        let [yaw, pitch] = look_at(&g, at);
        g.players[0].input.yaw = yaw;
        g.players[0].input.pitch = pitch;
        g.events.clear();
        click(&mut g);
        let v = g
            .world
            .body(crate_body)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        eprintln!("ZAP a crate (30 kg) at 6 m: {:.2} m/s", v.length());
        assert!(v.length() > 0.5);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "sedan")
            .expect("a sedan");
        let panel = g.vehs[slot]
            .built
            .panels
            .iter()
            .find(|p| p.id.starts_with("bonnet") || p.id.starts_with("door"))
            .map(|p| (p.body, p.id.clone()))
            .expect("a panel");
        let pat = pose(&g.world, panel.0).expect("its pose").0;
        let stand = pat + Vec3::new(4.0, 0.0, 0.0);
        put(&mut g, stand.with_y(0.0));
        // (the last zap's wait out)
        for _ in 0..ZAP_EVERY {
            g.step();
        }
        let [yaw, pitch] = look_at(&g, pat);
        g.players[0].input.yaw = yaw;
        g.players[0].input.pitch = pitch;
        let v0 = g
            .world
            .body(panel.0)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        g.events.clear();
        click(&mut g);
        let v1 = g
            .world
            .body(panel.0)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        let on = g.vehs[slot]
            .built
            .panels
            .iter()
            .find(|p| p.body == panel.0)
            .is_some_and(|p| p.weld.is_some());
        eprintln!(
            "ZAP a sedan's {} from 4 m: struck {}, its speed changed {:.2} m/s, still welded {on}",
            panel.1,
            g.events.iter().any(|e| e["k"] == "zap" && e["hit"] == true),
            (v1 - v0).length()
        );
    }

    /// D-78: held, the shield stops another player's rounds, jolts a zombie that walks into
    /// it, and holds for `DRAIN` s; you walk at `PACE` behind it.
    #[test]
    fn the_shield_stops_rounds_and_jolts_what_touches_it() {
        let mut g = with_sword(2, 0.0, 200.0, 0.0);
        g.players[0].input.guard = true;
        for _ in 0..20 {
            g.step();
        }
        assert!(g.players[0].guard.up, "up after a moment held");
        // the second player, 10 m before it, a pistol, rounds at the first's chest
        let me = feet(&g);
        let cid = g.players[1].character.expect("the second stands");
        g.world
            .character_mut(cid)
            .expect("a character")
            .set_position(v3(me - Vec3::Z * 10.0 + Vec3::Y * 0.05))
            .expect("moved");
        g.players[1].gun = Some(guns::Gun::pistol());
        g.players[1].slot = 1;
        g.players[1].input.yaw = std::f32::consts::PI;
        for _ in 0..10 {
            g.step();
        }
        let (mut fired, mut stopped) = (0, 0);
        for i in 0..6 {
            let eye1 = Vec3::from(g.world.character(cid).expect("c").position())
                + Vec3::Y * (HEIGHT - 0.18);
            let aim = me + Vec3::new(0.05 * (i % 3) as f32, 1.2, 0.0);
            let d = aim - eye1;
            let inp = &mut g.players[1].input;
            inp.aim = true;
            inp.yaw = (-d.x).atan2(-d.z);
            inp.pitch = d.y.atan2(d.with_y(0.0).length());
            inp.aimed = Some([inp.yaw, inp.pitch]);
            inp.clicks += 1;
            g.events.clear();
            g.step();
            fired += count(&g, "shot");
            stopped += count(&g, "shield_hit");

            for _ in 0..12 {
                g.step();
            }
        }
        eprintln!("SHIELD: {fired} pistol rounds at it from 10 m, {stopped} stopped on it");
        assert!(fired == 6 && stopped == 6);
        // how long it holds, and how long its charge takes to come back
        let mut g = with_sword(1, 0.0, 200.0, 0.0);
        g.players[0].input.guard = true;
        let (mut rose, mut fell) = (None, None);
        for t in 0..600 {
            g.step();
            if rose.is_none() && g.players[0].guard.up {
                rose = Some(t);
            }
            if rose.is_some() && !g.players[0].guard.up {
                fell = Some(t);
                break;
            }
        }
        // (held on a second after it fell: it stays down)
        for _ in 0..60 {
            g.step();
            assert!(!g.players[0].guard.up, "down until let go");
        }
        g.players[0].input.guard = false;
        let (mut again, mut full) = (None, None);
        for t in 0..600 {
            g.step();
            if again.is_none() && g.players[0].guard.charge >= RAISE {
                again = Some(t + 60);
            }
            if full.is_none() && g.players[0].guard.charge >= 1.0 {
                full = Some(t + 60);
            }
        }
        let (rose, fell) = (rose.expect("rose"), fell.expect("fell"));
        eprintln!(
            "SHIELD: up {:.2} s after the button, held up {:.2} s; let go a second after it fell, it could be raised again {} after it fell, full {} after",
            rose as f32 * DT,
            (fell - rose) as f32 * DT,
            secs(again),
            secs(full)
        );
        // walking behind it
        let mut g = with_sword(1, 149.0, 59.0, std::f32::consts::PI);
        g.players[0].input.guard = true;
        g.players[0].input.f = 1.0;
        g.players[0].input.run = true;
        for _ in 0..60 {
            g.step();
        }
        let a = feet(&g);
        for _ in 0..60 {
            g.step();
        }
        let pace = (feet(&g) - a).with_y(0.0).length();
        eprintln!("SHIELD: run held behind it, {pace:.2} m/s");
        assert!((pace - PACE).abs() < 0.1);
        // a zombie walking into it
        let mut g = with_sword(1, 0.0, 200.0, 0.0);
        let at = feet(&g) - Vec3::Z * 2.5;
        g.spawn_zombie(at, 0.0).expect("a zombie");
        g.players[0].input.guard = true;
        let z = g.zombies.len() - 1;
        let (mut jolts, mut nearest, mut first) = (0, f32::MAX, None);
        for t in 0..240 {
            g.events.clear();
            g.step();
            let n = count(&g, "jolt");
            if n > 0 && first.is_none() {
                first = Some(t);
            }
            jolts += n;
            let p = State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS];
            nearest = nearest.min((p - feet(&g)).with_y(0.0).length());
        }
        let bit = g.players[0].mode != Mode::Walk;
        eprintln!(
            "SHIELD: a zombie set down 2.5 m before it: {jolts} jolts in 4 s (the first at {:.2} s), it came within {nearest:.2} m, bit {bit}",
            first.map_or(f32::NAN, |t| t as f32 * DT)
        );
        assert!(jolts > 0);
    }

    /// D-78: a zap at another player shoves them and flashes their view; it does not kill.
    #[test]
    fn a_zap_shoves_a_player() {
        let mut g = with_sword(2, 0.0, 200.0, 0.0);
        let me = feet(&g);
        let cid = g.players[1].character.expect("the second stands");
        g.world
            .character_mut(cid)
            .expect("a character")
            .set_position(v3(me - Vec3::Z * 5.0 + Vec3::Y * 0.05))
            .expect("moved");
        for _ in 0..10 {
            g.step();
        }
        let at = Vec3::from(g.world.character(cid).expect("c").position()) + Vec3::Y * 1.0;
        let [yaw, pitch] = look_at(&g, at);
        g.players[0].input.yaw = yaw;
        g.players[0].input.pitch = pitch;
        g.events.clear();
        let before = g.players[1].vel;
        click(&mut g);
        let after = g.players[1].vel;
        let zapped = count(&g, "zapped");
        let mut moved = 0.0f32;
        let start = Vec3::from(g.world.character(cid).expect("c").position());
        for _ in 0..60 {
            g.step();
            if let Ok(c) = g.world.character(cid) {
                moved = moved.max((Vec3::from(c.position()) - start).with_y(0.0).length());
            }
        }
        eprintln!(
            "ZAP a player at 5 m: zapped {zapped}, their speed changed {:.2} m/s, pushed {moved:.2} m, still standing {}",
            (after - before).length(),
            g.players[1].mode == Mode::Walk
        );
        assert!(zapped == 1 && g.players[1].mode == Mode::Walk);
    }

    // ------------------------------------------------------------ D-83: players hurt

    /// Player `k` stood at (x, z), on the floor there.
    fn put_k(g: &mut Game, k: usize, at: Vec3) {
        let cid = g.players[k].character.expect("on foot");
        let y = g.floor_at(at.x, at.z, 2.5);
        g.world
            .character_mut(cid)
            .expect("a character")
            .set_position(RVec3::new(at.x, y + 0.05, at.z))
            .expect("moved");
        g.players[k].vel = Vec3::ZERO;
    }

    fn feet_k(g: &Game, k: usize) -> Vec3 {
        g.players[k]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .expect("on foot")
    }

    fn dead(g: &Game, k: usize) -> bool {
        matches!(g.players[k].mode, Mode::Dead { .. })
    }

    fn injured(g: &Game, k: usize) -> bool {
        g.injured(k)
    }

    /// Two players in the open: player 0 at (0, 200) with the sword lit, named Ann; player 1,
    /// Bo, `d` m before them (along -z).
    fn duel(d: f32) -> Game {
        let mut g = with_sword(2, 0.0, 200.0, 0.0);
        for (k, name) in ["Ann", "Bo"].iter().enumerate() {
            let id = g.players[k].id;
            g.set_name(id, name, None);
        }
        put_k(&mut g, 1, Vec3::new(0.0, 0.0, 200.0 - d));
        // (lit looking away: lit into them it would go into them, D-83, and that kills, D-84)
        g.players[0].input.yaw = std::f32::consts::FRAC_PI_2;
        g.players[0].input.grab = true;
        for _ in 0..30 {
            g.step();
        }
        g
    }

    /// Player 0 swings the lit blade across player 1 at `rate` degrees a second, from `half`
    /// degrees to their left to as far to their right, looking at their chest (1.2 m up), the
    /// look changing every other tick as the page's input comes. The blade's speed through
    /// them (m/s), if it met them, whether they died, and how often a shield stopped it.
    fn swing(g: &mut Game, rate: f32, half: f32) -> (Option<f32>, bool, usize) {
        let chest = feet_k(g, 1) + Vec3::Y * 1.2;
        let [yaw0, pitch] = look_at(g, chest);
        let i = &mut g.players[0].input;
        i.yaw = yaw0 + half.to_radians();
        i.pitch = pitch;
        for _ in 0..20 {
            g.step();
        }
        let ticks = (2.0 * half / rate / DT).ceil() as u64;
        let (mut v, mut stopped) = (None, 0);
        for t in 0..=ticks + 2 {
            if t % 2 == 0 {
                let a = (half - rate * (t.min(ticks) as f32) * DT).max(-half);
                g.players[0].input.yaw = yaw0 + a.to_radians();
            }
            g.events.clear();
            g.step();
            if let Some(e) = g.events.iter().find(|e| e["k"] == "blade_hit") {
                v = e["v"].as_f64().map(|x| x as f32);
            }
            stopped += count(g, "shield_hit");
            if dead(g, 1) {
                return (v, true, stopped);
            }
        }
        (v, false, stopped)
    }

    /// D-83: how fast the blade moves through a player 1.5 m before you, swung across them at
    /// a wave's pace to a flick's, and what each does to them.
    #[test]
    fn blade_speeds_measured() {
        let mut rows = Vec::new();
        for rate in [30.0, 60.0, 120.0, 240.0, 480.0, 960.0] {
            let mut g = duel(1.5);
            let (v, died, _) = swing(&mut g, rate, 70.0);
            println!(
                "BLADE swung across a player 1.5 m off at {rate} deg/s: through them at {} m/s; {}",
                v.map_or("-".into(), |v| format!("{v:.1}")),
                if died {
                    "dead"
                } else if injured(&g, 1) {
                    "injured"
                } else {
                    "untouched"
                }
            );
            rows.push((rate, v, died));
        }
        assert!(rows.iter().all(|r| r.1.is_some()), "every swing met them");
        assert!(
            rows.windows(2).all(|w| w[1].1 > w[0].1),
            "faster swings, faster blades"
        );
    }

    /// D-83: one real swing across a player kills them; their row counts a death by other, and
    /// nothing is credited to the swinger but the stroke (D-77).
    #[test]
    fn one_swing_kills() {
        let mut g = duel(1.5);
        let (v, died, _) = swing(&mut g, SWING, 70.0);
        let board = g.stats.board(&[]);
        let deaths = |name: &str| {
            board
                .iter()
                .find(|r| r.0 == name)
                .map(|r| r.1)
                .unwrap_or_default()
        };
        let (bo, ann) = (deaths("Bo"), deaths("Ann"));
        let counts = g.stats.counts();
        let struck = counts
            .players
            .get("Ann")
            .and_then(|r| r.get("sword_hits").copied());
        println!(
            "BLADE one swing at {SWING} deg/s: through at {:.1} m/s, dead {died}; Bo's deaths {bo:?}, Ann's {ann:?}; Ann's players struck {struck:?}",
            v.unwrap_or(0.0)
        );
        assert!(died);
        assert_eq!((bo.other, bo.total(), ann.total()), (1, 1, 0));
        assert_eq!(struck, Some(1.0));
    }

    /// D-84: the blade waved slowly through a player kills them too: across the chest it goes
    /// through an arm and on into the chest, at any speed.
    #[test]
    fn a_slow_touch_kills_too() {
        let mut g = duel(1.5);
        let (v, died, _) = swing(&mut g, WAVE, 70.0);
        println!(
            "BLADE waved at {WAVE} deg/s across the chest: through at {:.1} m/s, dead {died}",
            v.unwrap_or(0.0)
        );
        assert!(died);
    }

    /// D-84: zaps knock a player 8 m off back and do nothing more (at 1.2 m up), but at the
    /// head (where it is drawn) they injure, and 10 s on the injured one dies (other).
    #[test]
    fn zaps_knock_back_and_injure_at_the_head() {
        let mut out = Vec::new();
        for height in [1.2, 1.7] {
            let mut g = duel(8.0);
            g.players[0].input.grab = false;
            let mut n = 0;
            while n < 6 && !injured(&g, 1) && !dead(&g, 1) {
                // (the body's middle, or its head where it is drawn)
                let at = if height > 1.5 {
                    g.players[1].stride.pose.as_ref().expect("a pose")[h::HEAD].0
                } else {
                    feet_k(&g, 1) + Vec3::Y * height
                };
                let [yaw, pitch] = look_at(&g, at);
                g.players[0].input.yaw = yaw;
                g.players[0].input.pitch = pitch;
                for _ in 0..ZAP_EVERY {
                    g.step();
                }
                click(&mut g);
                n += 1;
            }
            let hurt = injured(&g, 1);
            let mut died_after = None;
            for t in 0..((crate::wounds::INJURY_SECS + 1.0) / DT) as u32 {
                g.step();
                if died_after.is_none() && dead(&g, 1) {
                    died_after = Some(t as f32 * DT);
                }
            }
            println!(
                "ZAP a player 8 m off at {height} m up: {n} zaps, injured {hurt}, dead {:?} s after",
                died_after
            );
            out.push((n, hurt, died_after.is_some()));
        }
        assert_eq!(out[0], (6, false, false), "to the body: knocked back only");
        assert_eq!(
            (out[1].0, out[1].1, out[1].2),
            (1, true, true),
            "to the head: injured, then dead"
        );
    }

    /// D-83: a raised shield facing the swinger stops the blade and the zaps: its holder takes
    /// nothing.
    #[test]
    fn a_shield_stops_the_blade_and_zaps() {
        let mut g = duel(1.5);
        // player 1 faces player 0 and holds the right button with the sword
        g.players[1].slot = 2;
        g.players[1].wand = Some(Tool::Sword);
        let me = feet_k(&g, 0);
        let them = feet_k(&g, 1);
        let d = me - them;
        g.players[1].input.yaw = (-d.x).atan2(-d.z);
        g.players[1].input.pitch = -0.1;
        g.players[1].input.guard = true;
        for _ in 0..30 {
            g.step();
        }
        let up = g.players[1].guard.up;
        let (v, died, stopped) = swing(&mut g, SWING, 70.0);
        let blade_hurt = injured(&g, 1);
        // and zaps at their chest from 1.5 m
        g.players[0].input.grab = false;
        let mut zap_stops = 0;
        for _ in 0..3 {
            let at = feet_k(&g, 1) + Vec3::Y * 1.2;
            let [yaw, pitch] = look_at(&g, at);
            g.players[0].input.yaw = yaw;
            g.players[0].input.pitch = pitch;
            for _ in 0..ZAP_EVERY {
                g.step();
            }
            g.events.clear();
            click(&mut g);
            zap_stops += count(&g, "shield_hit");
        }
        println!(
            "SHIELD up {up}: a swing at {SWING} deg/s ({} m/s at it), dead {died}, injured {blade_hurt}, stopped on it {stopped}; three zaps, stopped {zap_stops}, injured after {}",
            v.map_or("-".into(), |v| format!("{v:.1}")),
            injured(&g, 1)
        );
        assert!(up && v.is_some() && !died && !blade_hurt && !injured(&g, 1));
        assert_eq!((stopped, zap_stops), (1, 3));
    }
}
