//! The bhop instagib (D-97; the owner: "if you bhop past 20m/s and into an obstacle you should
//! instagib into a big celebratory bloody mess").
//!
//! A player on foot going faster than `INSTAGIB_SPEED` across the ground who runs into something
//! solid (the tick's move took `INSTAGIB_HIT` of that speed away against a wall, a car, a crate:
//! anything but the floor under them or flesh) dies at once, counted under "other", and comes
//! apart: their body falls as any death's (D-27), then its head, arms and legs come off and every
//! piece is flung back off what they hit. The page throws its party (`instagib`): far more blood
//! than a gib, blood fireworks, gore confetti, a party horn. They start again in the hospital as
//! after any death (D-49, D-80).

use super::*;

/// Faster than this across the ground (m/s) into something solid: apart. Hopping tops out at
/// `HOP_TOP` (24 m/s); a run is 8.
pub(crate) const INSTAGIB_SPEED: f32 = 20.0;
/// "Into" it: the tick's move took at least this much of the speed away (m/s); a wall grazed,
/// sliding along it, takes less.
pub(crate) const INSTAGIB_HIT: f32 = 6.0;

impl Game {
    /// A test hook for the pictures, as `PLAY_ZOMBIE_AT`: `PLAY_HOP=dx,dz,speed` keeps the first
    /// player on foot going `speed` m/s along (dx, dz) across the ground, as a hop would, while
    /// they hold the jump and someone else is in (a second page films it).
    pub(crate) fn hop_hook(&self, k: usize) -> Option<Vec3> {
        if k != 0 || self.players.len() < 2 || !self.players[0].input.hb {
            return None;
        }
        let v: Vec<f32> = std::env::var("PLAY_HOP")
            .ok()?
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        let &[dx, dz, speed] = v.as_slice() else {
            return None;
        };
        Some(Vec3::new(dx, 0.0, dz).normalize_or_zero() * speed)
    }

    /// Whether player `k`'s move this tick, `vel` asked across the ground and `after` what the
    /// world let them keep, ran them into something solid going faster than `INSTAGIB_SPEED`:
    /// the face they hit (the way out of it), if so.
    pub(crate) fn ran_into(&self, k: usize, vel: Vec3, after: Vec3) -> Option<Vec3> {
        let across = vel.with_y(0.0);
        if across.length() <= INSTAGIB_SPEED
            || (across - after.with_y(0.0)).length() <= INSTAGIB_HIT
        {
            return None;
        }
        let c = self.world.character(self.players[k].character?).ok()?;
        // (a face across your way, not the floor; nothing of flesh: a zombie is not a wall)
        c.active_contacts()
            .into_iter()
            .map(|t| (t.body, Vec3::from(t.contact_normal)))
            .filter(|(_, n)| n.y.abs() < 0.7 && n.dot(across) < 0.0)
            .find(|(b, _)| b.is_none_or(|b| !self.is_flesh(b)))
            .map(|(_, n)| n.normalize_or_zero())
    }

    /// Player `k` hit face `n` going `vel`: dead ("other"), and their body apart, flung back off
    /// it, with the page's party.
    pub(crate) fn instagib(&mut self, k: usize, vel: Vec3, n: Vec3) {
        let id = self.players[k].id;
        let before = self.corpses.len();
        let pieces = self.pieces.len();
        println!(
            "play: player {id} hit something at {:.1} m/s and came apart",
            vel.with_y(0.0).length()
        );
        if let Err(e) = self.kill(k, stats::Cause::Other) {
            eprintln!("play: an instagib: {e}");
            return;
        }
        if self.corpses.len() <= before {
            return;
        }
        let c = self.corpses.len() - 1;
        let at = State::read(&self.world, &self.corpses[c]).pos[h::CHEST];
        let back = (n + Vec3::Y * 0.3).normalize_or_zero();
        // (the head and the limbs off, each with its stump's spurts: the trunk last)
        for part in [
            h::HEAD,
            h::UPPER_ARM_L,
            h::UPPER_ARM_R,
            h::THIGH_L,
            h::THIGH_R,
        ] {
            if c < self.corpses.len() && !self.corpses[c].spec.parts[part].cut {
                let p = State::read(&self.world, &self.corpses[c]).pos[part];
                self.corpse_loses(c, part, p, back, None);
            }
        }
        // every piece flung back off it, up and about (from the tick: the same every run)
        let mut seed = (self.tick as u32) ^ id.wrapping_mul(0x9e37_79b9);
        let mut r = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed % 1000) as f32 / 1000.0 - 0.5
        };
        let speed = vel.with_y(0.0).length();
        let side = Vec3::new(-n.z, 0.0, n.x);
        let mut flung = 0;
        let bodies: Vec<Vec<BodyId>> = std::iter::once(self.corpses[c].parts.clone())
            .chain(self.pieces[pieces..].iter().map(|b| b.parts.clone()))
            .collect();
        for parts in bodies {
            let fling = n * speed * (0.15 + 0.15 * (r() + 0.5))
                + side * speed * 0.3 * r()
                + Vec3::Y * (3.0 + 4.0 * (r() + 0.5));
            for p in parts {
                if let Ok(mut b) = self.world.body_mut(p) {
                    b.activate();
                    let _ = b.set_linear_velocity(fling.into());
                    flung += 1;
                }
            }
        }
        let floor = self.floor_under(at);
        self.event(
            "instagib",
            at,
            json!({"who": id, "dir": [vel.x, vel.y, vel.z], "n": [n.x, n.y, n.z], "speed": speed,
                   "floor": floor, "parts": flung}),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guns::tests::{feet, put};

    /// Player 0 sent along +x at `speed` m/s across the ground from `at` (the jump held, so they
    /// hop on as they land and keep it), for up to `ticks` ticks: whether they came apart (the
    /// instagib's event), how fast they were going before they stopped, and how they died.
    fn hop_into(speed: f32, at: Vec3, dir: Vec3, ticks: u32) -> (bool, f32, usize) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        put(&mut g, at);
        for _ in 0..20 {
            g.step();
        }
        g.events.clear();
        let deaths0 = g.events.iter().filter(|e| e["k"] == "instagib").count();
        // (hopping as they land: no friction that tick, so they keep the speed)
        g.players[0].input.hb = true;
        g.players[0].vel = dir * speed;
        let mut fastest = 0.0f32;
        for _ in 0..ticks {
            if g.players[0].character.is_none() {
                break;
            }
            let was = g.players[0].vel.with_y(0.0).length();
            g.step();
            // (the speed the tick before it stopped short, or before it came apart)
            let now = g.players[0].vel.with_y(0.0).length();
            if g.players[0].character.is_none() || was - now > INSTAGIB_HIT {
                fastest = fastest.max(was);
            }
        }
        let gibbed = g.events.iter().filter(|e| e["k"] == "instagib").count() > deaths0;
        let dead = usize::from(g.players[0].character.is_none());
        (gibbed, fastest, dead)
    }

    /// An open spot `run` m from a wall straight along one of the four ways, the ground level
    /// and nothing else in the way, nothing within 2 m of the spot: (the spot, the way).
    fn before_wall(g: &Game, run: f32) -> (Vec3, Vec3) {
        let layers = [
            oxijolt::ObjectLayer::NON_MOVING,
            oxijolt::ObjectLayer::MOVING,
            vehicle::PANEL,
            vehicle::CABIN,
        ];
        let ray = |from: Vec3, d: Vec3, far: f32| {
            let r = oxijolt::RayCast::new(v3(from), (d * far).into());
            g.world
                .cast_ray(&r, &QueryFilter::new().object_layers(&layers))
                .ok()
                .flatten()
                .map(|h| h.distance)
        };
        for i in 0..2500 {
            let x = -120.0 + (i % 50) as f32 * 5.0;
            let z = -120.0 + (i / 50) as f32 * 5.0;
            let y = g.floor_at(x, z, 2.5);
            let at = Vec3::new(x, y, z);
            if g.in_solid(at + Vec3::Y) {
                continue;
            }
            let ways = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z];
            if ways.iter().any(|&d| ray(at + Vec3::Y, d, 2.0).is_some()) {
                continue;
            }
            for d in ways {
                let side = Vec3::new(-d.z, 0.0, d.x);
                let mut hits = Vec::new();
                for h in [0.3f32, 0.6, 1.2, 1.9] {
                    for s in [-0.4f32, 0.0, 0.4] {
                        hits.push(ray(at + Vec3::Y * h + side * s, d, run + 4.0));
                    }
                }
                let Some(Some(w)) = hits.first().copied() else {
                    continue;
                };
                let flat = hits.iter().all(|h| h.is_some_and(|v| (v - w).abs() < 0.05));
                let level = (0..=((w - 0.5) * 2.0) as i32).all(|s| {
                    let p = at + d * (s as f32 * 0.5);
                    (g.floor_at(p.x, p.z, y + 1.0) - y).abs() < 0.02
                });
                if flat && level && (w - run).abs() < 2.5 {
                    return (at, d);
                }
            }
        }
        panic!("no level run of about {run} m up to a flat wall");
    }

    /// D-97: hopping into a wall: from `INSTAGIB_SPEED` up the player comes apart, under it they
    /// live; a fall from high onto the street does not set it off either.
    #[test]
    fn instagib_past_twenty_into_a_wall() {
        let probe = Game::new(1987, &repo_root()).expect("a game");
        let (at, dir) = before_wall(&probe, 12.0);
        drop(probe);
        let mut rows = Vec::new();
        for speed in [12.0, 16.0, 18.0, 19.5, 19.9, 20.1, 20.5, 22.0, 24.0] {
            let (gib, fastest, dead) = hop_into(speed, at, dir, 120);
            eprintln!(
                "INSTAGIB from ({:.0}, {:.0}) along ({:.0}, {:.0}), 10 to 14 m from a wall: sent at {speed:.1} m/s, \
                 {fastest:.2} m/s the tick before the wall; apart {gib}, dead {dead}",
                at.x, at.z, dir.x, dir.z
            );
            rows.push((speed, gib, dead));
        }
        for &(speed, gib, dead) in &rows {
            if speed < INSTAGIB_SPEED {
                assert!(!gib && dead == 0, "at {speed} m/s into the wall they live");
            }
            if speed > INSTAGIB_SPEED + 0.4 {
                assert!(
                    gib && dead == 1,
                    "at {speed} m/s into the wall they come apart"
                );
            }
        }
        // a fall: from 25 m up onto the street, straight down and drifting at 6 m/s
        for drift in [0.0f32, 6.0] {
            let mut g = Game::new(1987, &repo_root()).expect("a game");
            let (tx, rx) = mpsc::channel();
            std::mem::forget(rx);
            g.join(tx);
            let f = feet(&g);
            let cid = g.players[0].character.expect("standing");
            g.world
                .character_mut(cid)
                .expect("a character")
                .set_position(RVec3::new(f.x, f.y + 25.0, f.z))
                .expect("moved");
            g.players[0].vel = Vec3::X * drift;
            g.events.clear();
            let mut fall = 0.0f32;
            for _ in 0..240 {
                fall = fall.max(-g.players[0].vel.y);
                g.step();
            }
            let gib = g.events.iter().any(|e| e["k"] == "instagib");
            eprintln!(
                "INSTAGIB a fall of 25 m drifting {drift:.0} m/s: down at {fall:.1} m/s at the most; apart {gib}, alive {}",
                g.players[0].character.is_some()
            );
            assert!(!gib, "a fall is not an instagib");
        }
    }
}
