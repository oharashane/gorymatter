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
        let ray = oxijolt::RayCast::new(v3(eye), (look * ZAP_REACH).into());
        // (riding shotgun, out of the car you are in, D-82)
        let hit = self.tool_ray(k, &ray);
        let mut t = hit.map_or(1.0, |h| h.fraction);
        let mut body = hit.map(|h| h.body);
        // another player in its way, before what it met
        let mut struck = None;
        for (j, p) in self.players.iter().enumerate() {
            if j == k || p.mode != Mode::Walk {
                continue;
            }
            let Some(feet) = p
                .character
                .and_then(|c| self.world.character(c).ok())
                .map(|c| Vec3::from(c.position()))
            else {
                continue;
            };
            if let Some(s) = capsule_hit(eye, look * ZAP_REACH, feet, HEIGHT, RADIUS) {
                if s < t {
                    t = s;
                    struck = Some(j);
                    body = None;
                }
            }
        }
        let mut to = eye + look * ZAP_REACH * t;
        // a shield in the way stops it
        if let Some((s, _)) = self.shield_cut(Some(k), eye, to) {
            to = eye + (to - eye) * s;
            self.event("shield_hit", to, json!({"by": id}));
            struck = None;
            body = None;
        }
        let r = |v: Vec3| [v.x, v.y, v.z];
        self.event(
            "zap",
            hand,
            json!({"by": id, "from": r(hand), "to": r(to), "hit": body.is_some() || struck.is_some()}),
        );
        if let Some(j) = struck {
            let who = self.players[j].id;
            self.players[j].vel += look * ZAP_SHOVE + Vec3::Y * 1.5;
            self.event("zapped", to, json!({"by": id, "who": who}));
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

/// Where a segment from `a` along `d` first meets an upright capsule standing at `feet`
/// (`height` tall, `radius` round): the share of the way along.
fn capsule_hit(a: Vec3, d: Vec3, feet: Vec3, height: f32, radius: f32) -> Option<f32> {
    // (the segment's closest approach to the capsule's axis, sampled finely: it is short)
    let n = 200;
    (0..=n).map(|i| i as f32 / n as f32).find(|&s| {
        let p = a + d * s;
        let y = p.y.clamp(feet.y + radius, feet.y + height - radius);
        (p - Vec3::new(feet.x, y, feet.z)).length() <= radius
    })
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
}
