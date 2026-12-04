//! Players collide (D-170; the owner, 2026-11-14: "i think everything should collide ... this is a
//! physics sandbox and physicality is paramount", "players should collide though"). Every player on
//! foot is a Jolt `CharacterVirtual` in the world's character-versus-character set
//! (`collide_with_characters`), so players block each other and one can stand on another's head:
//! the one underneath is ground, and carries whoever stands on them as a moving floor does
//! (`riding`, D-111: no harder than footing, so a walk under you carries you or leaves you sliding
//! off the round of their head).
//!
//! Jolt meets another character as a plane moving at that character's velocity, and keeps the
//! velocity a character was given whatever stopped it: a walker held against someone would shove
//! them at their whole pace. So after each player's move their character is left at the velocity
//! they really moved at (`Player::went`), and in Jolt a player beside you is a wall that does not
//! move you (`PlayerContacts`) unless you are inside them. The push is this file's
//! (`shove_players`, before anyone walks): two players touching side on and closing share their
//! momentum along the line between them, as two bodies of their masses meeting without a bounce
//! would, by `PUSH` of it. A walker into one standing still moves them at half their own pace
//! (their masses equal), and is slowed to it; two walking into each other stand; a walker into two
//! in a row moves both at about a third. One standing on another is not pushed sideways by them;
//! the one underneath lifts them as they rise.
//!
//! Nobody appears inside someone (D-170): wherever a player is made on their feet (joining,
//! starting again, every way out of a vehicle, landing after being thrown) or set down
//! (`race::set_down`), `clear_feet` moves them to the nearest place their body fits, clear of every
//! other player and every body, on the same floor, reached without passing through anything.

use super::*;

/// How much of a bump's momentum the two share (D-170; the owner, 2026-11-14: "push"): 1 shares it
/// as two bodies meeting without a bounce do (a walker into someone standing moves them at half
/// their own pace when they weigh the same, and is slowed to it); 0 makes a player a wall.
pub(crate) const PUSH: f32 = 1.0;

/// Two players this close (m, between their bodies' surfaces) count as touching, and as much again
/// as they close in a tick (so the push starts the tick they would meet): Jolt keeps their two
/// paddings (2 cm each) between them.
pub(crate) const TOUCH: f32 = 0.05;

/// A touch counts as side on (a push) when the line between the two bodies is at least this share
/// along the ground; nearer upright, one stands on the other.
const SIDE_ON: f32 = 0.5;

/// Rounds of sharing a tick, so a push carries on through a row of players.
const ROUNDS: usize = 4;

/// Two players found inside each other (m deeper than this) are eased apart over `EASE` s, at
/// most `EASE_MOST` m/s.
const SLOP: f32 = 0.02;
const EASE: f32 = 0.25;
const EASE_MOST: f32 = 2.0;

/// A contact with another player whose normal points up at least this much is them under you
/// (Jolt's character stands on up to 50 degrees).
pub(crate) const ON_TOP: f32 = 0.64;

/// The nearest clear place is looked for in rings this far apart (m), out to `CLEAR_RINGS` of
/// them, each `CLEAR_EACH` places more than the last.
const CLEAR_STEP: f32 = 0.35;
const CLEAR_RINGS: usize = 12;
const CLEAR_EACH: usize = 8;

/// A body is in the way of a player's when it is within this (m) of it.
const CLEAR_GAP: f32 = 0.05;

/// What is under a player's knees is not in the way: they stand on it or step up onto it (m).
const KNEE: f32 = 0.3;

/// A vehicle faster than this (m/s) is left clear of its path (`exit_out`).
const EXIT_MOVING: f32 = 1.0;

/// The players' collision in a game: `pass` is the game before D-170 (players pass through each
/// other, nobody moved clear of anybody, nobody got out clear of a moving vehicle's path), for a
/// comparison (`PLAY_PLAYERS_PASS=1`).
#[derive(Debug, Default)]
pub(crate) struct Collide {
    pub(crate) pass: bool,
    /// The pictures' two players (`bump_demo`).
    pub(crate) demo: Option<BumpDemo>,
    /// The time spent in the players' tick (the pushes and every walk), ns, for a measure.
    #[cfg(test)]
    pub(crate) walk_ns: u64,
}

impl Collide {
    pub(crate) fn made() -> Self {
        Collide {
            pass: std::env::var_os("PLAY_PLAYERS_PASS").is_some(),
            ..Collide::default()
        }
    }
}

impl Game {
    /// Players pass through each other: `PLAY_PLAYERS_PASS`, or the world's `players_collide` off
    /// (triage, D-214).
    pub(crate) fn players_pass(&self) -> bool {
        self.collide.pass || !self.settings.on(settings::K::PlayersCollide)
    }
}

/// How a player's character meets another's in Jolt (D-170): one beside you does not move you
/// (`shove_players` pushes; a walker into one standing would shove them at the whole pace of their
/// move), unless you are inside them (Jolt eases you out); one under you lifts you as they rise.
/// Bodies as Jolt has them.
pub(crate) struct PlayerContacts;

impl PlayerContacts {
    fn judge(
        contact: &oxijolt::CharacterContact,
        settings: &mut oxijolt::CharacterContactSettings,
    ) {
        if contact.character.is_some() {
            settings.can_push_character =
                contact.distance < 0.0 || contact.contact_normal.y > ON_TOP;
        }
    }
}

impl oxijolt::CharacterContactListener for PlayerContacts {
    fn contact_added(
        &self,
        _character: CharacterId,
        contact: &oxijolt::CharacterContact,
        settings: &mut oxijolt::CharacterContactSettings,
    ) {
        Self::judge(contact, settings);
    }

    fn contact_persisted(
        &self,
        _character: CharacterId,
        contact: &oxijolt::CharacterContact,
        settings: &mut oxijolt::CharacterContactSettings,
    ) {
        Self::judge(contact, settings);
    }
}

/// The line from a standing body with its feet at `a` to one with its feet at `b` (both upright
/// capsules of the players' size), between the nearest points of their middles: its direction
/// and length less their two radii (m, negative inside each other).
pub(crate) fn between(a: Vec3, b: Vec3) -> (Vec3, f32) {
    let (a0, a1) = (a.y + RADIUS, a.y + HEIGHT - RADIUS);
    let (b0, b1) = (b.y + RADIUS, b.y + HEIGHT - RADIUS);
    let up = if a1 < b0 {
        b0 - a1
    } else if b1 < a0 {
        b1 - a0
    } else {
        0.0
    };
    let d = Vec3::new(b.x - a.x, up, b.z - a.z);
    let len = d.length();
    (d / len.max(1e-6), len - 2.0 * RADIUS)
}

/// What a bump between two touching bodies of masses `ma` and `mb` gives each along `d` (from the
/// first to the second), their velocities `va` and `vb`: `PUSH` of a meeting without a bounce, or
/// nothing if they are not closing.
pub(crate) fn bump(va: Vec3, vb: Vec3, ma: f32, mb: f32, d: Vec3) -> (Vec3, Vec3) {
    let closing = (va - vb).dot(d);
    if closing <= 0.0 {
        return (Vec3::ZERO, Vec3::ZERO);
    }
    let j = PUSH * closing * ma * mb / (ma + mb);
    (-d * j / ma, d * j / mb)
}

impl Game {
    /// Before anyone walks this tick: each player on foot's push from the others touching them side
    /// on (`Player::shove`, a velocity along the ground added to their walk for this tick's move).
    pub(crate) fn shove_players(&mut self) {
        for p in &mut self.players {
            p.shove = Vec3::ZERO;
        }
        if self.players_pass() {
            return;
        }
        let walkers: Vec<(usize, Vec3)> = (0..self.players.len())
            .filter(|&k| self.players[k].mode == Mode::Walk)
            .filter_map(|k| {
                let c = self.world.character(self.players[k].character?).ok()?;
                Some((k, Vec3::from(c.position())))
            })
            .collect();
        if walkers.len() < 2 {
            return;
        }
        let own: Vec<Vec3> = walkers
            .iter()
            .map(|&(k, _)| self.players[k].vel.with_y(0.0))
            .collect();
        // (the pairs touching side on, or that will within the tick: the two, the way from the
        // first to the second, how deep)
        let mut pairs = Vec::new();
        for a in 0..walkers.len() {
            for b in a + 1..walkers.len() {
                let (d, gap) = between(walkers[a].1, walkers[b].1);
                let flat = d.with_y(0.0);
                if flat.length() < SIDE_ON {
                    continue;
                }
                let way = flat.normalize();
                let closing = (own[a] - own[b]).dot(way).max(0.0);
                if gap > TOUCH + closing * DT {
                    continue;
                }
                pairs.push((a, b, way, (-gap).max(0.0)));
            }
        }
        if pairs.is_empty() {
            return;
        }
        let mut v = own.clone();
        for _ in 0..ROUNDS {
            for &(a, b, d, _) in &pairs {
                let (ga, gb) = bump(v[a], v[b], PLAYER_MASS, PLAYER_MASS, d);
                v[a] += ga;
                v[b] += gb;
            }
        }
        for &(a, b, d, deep) in &pairs {
            if deep > SLOP {
                let s = (deep / EASE).min(EASE_MOST) / 2.0;
                v[a] -= d * s;
                v[b] += d * s;
            }
        }
        for (i, &(k, _)) in walkers.iter().enumerate() {
            self.players[k].shove = v[i] - own[i];
        }
    }

    /// Where a player asked to stand with their feet at `feet` can: there if their body fits (clear
    /// of every other player but `me` and of every body), else the nearest place round it that
    /// does, on the same floor (ground under their feet within half a metre) and reached from
    /// there without passing through anything; `feet` itself if nowhere within reach is clear.
    pub(crate) fn clear_feet(&self, feet: Vec3, me: Option<CharacterId>) -> Vec3 {
        if self.players_pass() || self.feet_clear(feet, me) {
            return feet;
        }
        for ring in 1..=CLEAR_RINGS {
            let r = ring as f32 * CLEAR_STEP;
            let n = ring * CLEAR_EACH;
            for i in 0..n {
                let a = i as f32 / n as f32 * std::f32::consts::TAU;
                let at = feet + Vec3::new(a.cos() * r, 0.0, a.sin() * r);
                if self.feet_clear(at, me)
                    && self.floor_near(at)
                    && self.way_clear(feet + Vec3::Y * 1.0, at + Vec3::Y * 1.0)
                {
                    return at;
                }
            }
        }
        feet
    }

    /// Whether a player's body with its feet at `feet` is clear of every other player's (but
    /// `me`) and of every body but what is under their knees.
    pub(crate) fn feet_clear(&self, feet: Vec3, me: Option<CharacterId>) -> bool {
        let crowded = self
            .players
            .iter()
            .filter_map(|p| p.character)
            .filter(|&c| Some(c) != me)
            .filter_map(|c| self.world.character(c).ok())
            .any(|c| between(feet, Vec3::from(c.position())).1 < CLEAR_GAP);
        if crowded {
            return false;
        }
        let Ok(shape) = Shape::new_capsule((HEIGHT - KNEE) / 2.0 - RADIUS, RADIUS) else {
            return true;
        };
        let q = oxijolt::CollideShape::new(
            &shape,
            v3(feet + Vec3::Y * (KNEE + (HEIGHT - KNEE) / 2.0)),
            Quat::IDENTITY.into(),
        )
        .max_separation_distance(CLEAR_GAP);
        let hits = self
            .world
            .collide_shape(&q, &QueryFilter::new())
            .unwrap_or_default();
        !hits
            .iter()
            .any(|h| self.solid_to_players(h.body, h.object_layer))
    }

    /// Whether body `b` (on `layer`) stands in a player's way: not a sensor, not the helicopter's
    /// rotor (it meets nothing in Jolt, D-134).
    fn solid_to_players(&self, b: BodyId, layer: oxijolt::ObjectLayer) -> bool {
        layer != vehicle::BLADE && self.world.body(b).is_ok_and(|b| !b.is_sensor())
    }

    /// Whether there is ground (anything solid) within half a metre under `feet`.
    fn floor_near(&self, feet: Vec3) -> bool {
        self.first_solid(feet + Vec3::Y * KNEE, Vec3::Y * -(KNEE + 0.5))
            .is_some()
    }

    /// Whether the segment from `a` to `b` meets nothing solid.
    fn way_clear(&self, a: Vec3, b: Vec3) -> bool {
        self.first_solid(a, b - a).is_none()
    }

    /// The first solid body along `dir` from `from` (sensors and the like passed through).
    fn first_solid(&self, from: Vec3, dir: Vec3) -> Option<BodyId> {
        let mut skip: Vec<BodyId> = Vec::new();
        for _ in 0..8 {
            let ray = oxijolt::RayCast::new(v3(from), dir.into());
            let hit = self
                .world
                .cast_ray(&ray, &QueryFilter::new().exclude_bodies(&skip))
                .ok()
                .flatten()?;
            if self.solid_to_players(hit.body, hit.object_layer) {
                return Some(hit.body);
            }
            skip.push(hit.body);
        }
        None
    }

    /// How far out from vehicle `slot`'s middle someone getting out stands clear of it (m): its
    /// widest part along its whole length, panels and wheels (not what is over their head, the
    /// helicopter's rotor), their body's width and a little.
    pub(crate) fn exit_reach(&self, slot: usize) -> f32 {
        let f = &self.vehs[slot].file;
        let mut half = f.chassis.size[0] / 2.0;
        for p in f
            .panels
            .iter()
            .filter(|p| p.at[1] - p.size[1] / 2.0 < HEIGHT)
        {
            half = half.max(p.at[0].abs() + p.size[0] / 2.0);
        }
        let track = f.wheels.track.max(f.wheels.rear_track.unwrap_or(0.0));
        half = half.max(track / 2.0 + f.wheels.dual + f.wheels.width / 2.0);
        half + RADIUS + 0.15
    }

    /// How far out to the side of vehicle `slot`'s middle someone getting out of it stands (m):
    /// `usual`, or, while it moves, clear of its path (`exit_reach`: the doorless track car bailed
    /// out of at speed rolled on over who left it, D-170).
    pub(crate) fn exit_out(&self, slot: usize, usual: f32) -> f32 {
        let moving = self
            .world
            .body(self.vehs[slot].built.chassis)
            .is_ok_and(|b| Vec3::from(b.linear_velocity()).length() > EXIT_MOVING);
        if moving && !self.players_pass() {
            usual.max(self.exit_reach(slot))
        } else {
            usual
        }
    }
}

/// For pictures (`PLAY_BUMP_DEMO=secs`, D-170): that many seconds in, two players of the server's
/// own join north of the fountain (`PLAY_BUMP_AT=x,z` elsewhere): one walks into the other standing
/// and pushes them along; is dropped onto their head and stands there; the one underneath jumps,
/// then walks off at half a walk.
#[derive(Debug, Clone, Copy)]
pub(crate) struct BumpDemo {
    /// The two (ids: the walker, the one stood on) and the tick they joined.
    pub(crate) ids: (u32, u32),
    pub(crate) from: u64,
}

impl Game {
    pub(crate) fn bump_demo(&mut self) {
        let Some(secs) = std::env::var("PLAY_BUMP_DEMO")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
        else {
            return;
        };
        let demo = match self.collide.demo {
            Some(d) => d,
            None => {
                if (self.tick as f32) < secs / DT {
                    return;
                }
                let s = self.city.start;
                let at = std::env::var("PLAY_BUMP_AT")
                    .ok()
                    .and_then(|v| {
                        let mut it = v.split(',').map(|x| x.trim().parse::<f32>().ok());
                        Some(Vec3::new(it.next()??, 0.0, it.next()??))
                    })
                    .unwrap_or(Vec3::new(s[0] + 4.0, 0.0, s[2] - 14.0));
                let at = at.with_y(self.floor_at(at.x, at.z, 2.5) + 0.05);
                let mut ids = Vec::new();
                for (name, x) in [("one", -3.0), ("two", 0.0)] {
                    let (tx, rx) = mpsc::channel();
                    drop(rx);
                    let id = self.join(tx);
                    self.set_name(id, name, None);
                    if let Some(k) = self.players.iter().position(|p| p.id == id) {
                        self.put_feet(k, at + Vec3::X * x);
                        self.players[k].input.yaw = -std::f32::consts::FRAC_PI_2;
                    }
                    ids.push(id);
                }
                let d = BumpDemo {
                    ids: (ids[0], ids[1]),
                    from: self.tick,
                };
                self.collide.demo = Some(d);
                println!(
                    "play: the bump demo's two joined ({}, {})",
                    d.ids.0, d.ids.1
                );
                d
            }
        };
        let t = (self.tick - demo.from) as f32 * DT;
        let (Some(a), Some(b)) = (
            self.players.iter().position(|p| p.id == demo.ids.0),
            self.players.iter().position(|p| p.id == demo.ids.1),
        ) else {
            return;
        };
        self.players[a].input.f = if (0.5..4.0).contains(&t) { 1.0 } else { 0.0 };
        self.players[b].input.f = if (9.0..11.5).contains(&t) { 0.5 } else { 0.0 };
        // (dropped onto the other's head)
        if (t - 4.5).abs() < DT / 2.0
            && let Some(c) = self.players[b].character
            && let Ok(c) = self.world.character(c)
        {
            let top = Vec3::from(c.position()) + Vec3::Y * (HEIGHT + 0.5);
            self.put_feet(a, top);
            println!("play: the bump demo's walker dropped onto the other's head");
        }
        if (t - 7.5).abs() < DT / 2.0 {
            self.players[b].input.jump += 1;
        }
    }

    /// Player `k` (on their feet) moved to stand at `feet`, still.
    fn put_feet(&mut self, k: usize, feet: Vec3) {
        if let Some(c) = self.players[k].character
            && let Ok(mut ch) = self.world.character_mut(c)
        {
            let _ = ch.set_position(v3(feet));
        }
        self.players[k].vel = Vec3::ZERO;
    }
}
