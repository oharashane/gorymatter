//! The sword's blade through players (D-83, D-84), and what is sent of it (D-78). Its right
//! button was a zap and, held, a shield (D-78); the owner, 2026-11-04: "the shield is too
//! cheating, and the zap is pointless", and the right button now throws it (D-95, `throw.rs`).

use super::*;

/// Players struck (D-84, `wounds.rs`: where it strikes, not how fast): the same blade strikes
/// the same player again only once it has been out of them `BLADE_AGAIN` ticks (one pass
/// through them, one stroke), but a stroke that goes on from an arm into the chest or the head
/// is there too.
pub(crate) const BLADE_AGAIN: u64 = 15;
/// A real swing and a slow wave, degrees a second of your look (for the tests, D-83).
#[cfg(test)]
const SWING: f32 = 240.0;
#[cfg(test)]
const WAVE: f32 = 30.0;

/// A player's sword between ticks: its blade the last two ticks it was lit, and the players it
/// struck lately.
#[derive(Default)]
pub(crate) struct Guard {
    /// The blade the last two ticks it was lit (the tick, its points), for its speed through a
    /// player (the page's input comes every other tick: the blade moves on every other one).
    trail: VecDeque<(u64, Vec<Vec3>)>,
    /// The players the blade has struck lately (id, tick).
    cut: Vec<(u32, u64)>,
}

impl Game {
    /// Player `k`'s lit blade through the players (D-83; the owner, 2026-11-04: "light saber
    /// should hurt/kill other players"): each point of it swept over the last two ticks against
    /// each other player's body as drawn (`wounds::body_of`: on foot or seated, anyone's car,
    /// D-84); one met is struck where it met them (`wounds::wound`), unless the blade from the
    /// hand. Not you.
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

    pub(crate) fn zombie_of(&self, body: BodyId) -> Option<usize> {
        self.zombies
            .iter()
            .position(|z| z.body.parts.contains(&body))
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

    /// D-78: a lit blade is sent to everyone, its hand and its tip.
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
    /// them (m/s), if it met them, and whether they died.
    fn swing(g: &mut Game, rate: f32, half: f32) -> (Option<f32>, bool) {
        let chest = feet_k(g, 1) + Vec3::Y * 1.2;
        let [yaw0, pitch] = look_at(g, chest);
        let i = &mut g.players[0].input;
        i.yaw = yaw0 + half.to_radians();
        i.pitch = pitch;
        for _ in 0..20 {
            g.step();
        }
        let ticks = (2.0 * half / rate / DT).ceil() as u64;
        let mut v = None;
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
            if dead(g, 1) {
                return (v, true);
            }
        }
        (v, false)
    }

    /// D-83: how fast the blade moves through a player 1.5 m before you, swung across them at
    /// a wave's pace to a flick's, and what each does to them.
    #[test]
    fn blade_speeds_measured() {
        let mut rows = Vec::new();
        for rate in [30.0, 60.0, 120.0, 240.0, 480.0, 960.0] {
            let mut g = duel(1.5);
            let (v, died) = swing(&mut g, rate, 70.0);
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
        let (v, died) = swing(&mut g, SWING, 70.0);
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
        let (v, died) = swing(&mut g, WAVE, 70.0);
        println!(
            "BLADE waved at {WAVE} deg/s across the chest: through at {:.1} m/s, dead {died}",
            v.unwrap_or(0.0)
        );
        assert!(died);
    }
}
