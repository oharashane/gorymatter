//! The sword thrown (D-95; the owner: "yes throwing the sword sounds great"). The right button
//! with the sword in hand throws it: the hilt is a body (`HILT_MASS` kg) flung from your hand
//! along your look at `OUT_SPEED` m/s, spinning `SPIN` rad/s in the plane of your look and your
//! right, the lit blade (`BLADE` m from the hilt) sweeping round it. Lit, its blade holds it up
//! against its weight (a lift each tick, as a boomerang's wings do), and it cuts whatever its
//! sweep passes through as the held blade does (`Game::strike`: a zombie's limb or head, a
//! spider's leg, a dead body's limb; a loose thing knocked along) and strikes any player it
//! meets where it meets them (D-84: no one is safe). After `OUT_FOR` s it turns for home: its
//! way turned toward your hand at most `TURN` rad/s, slowing to `SLOW` m/s while it faces away
//! and speeding to `BACK` m/s as it comes round, so it arcs back as a boomerang does. Every
//! push it is given is a force on its body (D-03); the world moves it.
//!
//! - **Facing it** as it comes within `DOUSE` m (your look within 60° of it, across the ground):
//!   its blade goes out and it comes into your hand (within `CATCH` m).
//! - **Your back to it**: it stays lit and goes through where you stand, and cuts you as anyone.
//!   Then it is spent: `SPENT_FOR` s on it goes out and falls.
//! - **Something solid** (the world, a vehicle) in its blade's way: it goes out and falls there.
//!   So does flying `FLY_MOST` s, or its thrower dying. Fallen, it is the wand lying where it
//!   stopped (D-169, `wands`): its thrower holds none until they pick it up with E (anyone holding
//!   none may) or fetch another from the machine by the hospital.
//! - Until it is back your sword hand is empty, and the wand's other powers with it (D-169: it is
//!   the one wand).

use super::*;

/// The hilt: half its length and its radius (m), its mass (kg); the blade from the hilt's end
/// (m).
const HILT: f32 = 0.13;
const HILT_R: f32 = 0.035;
const HILT_MASS: f32 = 1.2;
pub(crate) const BLADE: f32 = BLADE_TO - BLADE_FROM;
/// Out: its speed (m/s), its spin (rad/s), how long before it turns for home (s).
pub(crate) const OUT_SPEED: f32 = 18.0;
const SPIN: f32 = 20.0;
pub(crate) const OUT_FOR: f32 = 0.7;
/// Home: how fast its way turns (rad/s), its speed facing away and coming straight (m/s).
const TURN: f32 = 4.0;
const SLOW: f32 = 7.0;
const BACK: f32 = 14.0;
/// Within this of your hand, facing it, its blade goes out; within this, it is in your hand
/// (m). Faced within this of it (the cosine across the ground).
pub(crate) const DOUSE: f32 = 3.0;
const CATCH: f32 = 0.8;
const FACING: f32 = 0.5;
/// Its thrower is not cut by it this long after the throw (s); spent, it goes out after this
/// (s); it flies this long at most (s).
const OWN_SAFE: f32 = 0.4;
const SPENT_FOR: f32 = 0.5;
pub(crate) const FLY_MOST: f32 = 6.0;

/// Where a thrown sword is in its flight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Flight {
    /// Going out, along the throw.
    Out,
    /// Turned for home, lit.
    Home,
    /// Faced as it came: unlit, coming into the hand.
    Caught,
    /// Went past its thrower lit (the tick): out soon.
    Spent(u64),
    /// Unlit, falling: it is the wand lying loose from here (`Game::sword_lost`, D-169).
    Down,
}

/// A thrown sword: whose (id), its body and drawn object, the tick it left, the way it was
/// thrown and from where, where it is in its flight, its blade's points last tick, what it has
/// struck lately and which players, and what it has done (for the tests and the log).
pub(crate) struct Thrown {
    pub(crate) by: u32,
    pub(crate) body: BodyId,
    pub(crate) obj: usize,
    pub(crate) from: u64,
    dir: Vec3,
    /// Its spin's axis as thrown: it turns for home about it, as a boomerang does, in the
    /// plane it spins in.
    up: Vec3,
    pub(crate) start: Vec3,
    pub(crate) flight: Flight,
    blade: Option<Vec<Vec3>>,
    struck: Vec<(BodyId, u64)>,
    cut: Vec<(u32, u64)>,
    /// The farthest it went from where it was thrown (m); things it cut going out and coming
    /// back; the tick it came home or fell.
    pub(crate) far: f32,
    pub(crate) cuts_out: u32,
    pub(crate) cuts_back: u32,
    pub(crate) ended: Option<u64>,
    /// Why it went out: "caught", "wall", "car", "spent", "long", "lost".
    pub(crate) why: &'static str,
}

impl Game {
    /// Player `k` throws their sword along `look` from `eye`.
    pub(crate) fn throw_sword(&mut self, k: usize, eye: Vec3, look: Vec3) {
        let by = self.players[k].id;
        let right = look.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(look).normalize_or(Vec3::Y);
        let at = eye + right * 0.25 - up * 0.2 + look * 0.5;
        // (the blade, its local +y, to your right; it spins in the plane of your look and your
        // right)
        let rot = Quat::from_rotation_arc(Vec3::Y, right);
        let vel = look * OUT_SPEED + self.players[k].vel;
        let Ok(shape) = Shape::new_capsule(HILT, HILT_R) else {
            return;
        };
        let Ok(body) = self.world.create_body(
            &shape,
            &BodySettings::new_dynamic()
                .position(v3(at))
                .rotation(rot.into())
                .linear_velocity(vel.into())
                .angular_velocity((up * SPIN).into())
                .angular_damping(0.0)
                .linear_damping(0.0)
                .mass(HILT_MASS)
                .friction(0.6)
                .allow_sleeping(false)
                // (lit, it meets the world by its blade's sweep: the hilt goes through what the
                // blade cuts; out, it is a solid body again, `sword_down`. Jolt's sensors are
                // stepped discretely; the sweep is the blade's rays.)
                .sensor(true),
        ) else {
            return;
        };
        let obj = self.add_obj(
            Some(body),
            None,
            vec![
                Vis {
                    kind: "cyl",
                    dims: [HILT, HILT_R, 0.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour: json!({"fx": "hilt", "who": by}),
                },
                Vis {
                    kind: "cyl",
                    dims: [BLADE / 2.0, 0.03, 0.0],
                    at: Vec3::Y * (HILT + BLADE / 2.0),
                    rot: Quat::IDENTITY,
                    colour: json!({"fx": "blade", "who": by}),
                },
            ],
        );
        self.objs[obj].mat = "metal";
        let p = &mut self.players[k];
        p.sword_away = true;
        p.ext = 0.0;
        p.blade = None;
        self.thrown.push(Thrown {
            by,
            body,
            obj,
            from: self.tick,
            dir: look,
            up,
            start: at,
            flight: Flight::Out,
            blade: None,
            struck: Vec::new(),
            cut: Vec::new(),
            far: 0.0,
            cuts_out: 0,
            cuts_back: 0,
            ended: None,
            why: "",
        });
        self.event("sword_throw", at, json!({"by": by, "obj": obj}));
        println!("play: player {by} threw their sword");
    }

    /// Where player `k` catches a sword coming home (before their chest: with their back to
    /// it, it comes through them to get there), and their look across the ground; none unless
    /// they are on foot or riding.
    fn sword_hand(&self, k: usize) -> Option<(Vec3, Vec3)> {
        let p = &self.players[k];
        let eye = match p.mode {
            Mode::Walk => {
                let c = self.world.character(p.character?).ok()?;
                Vec3::from(c.position()) + Vec3::Y * (HEIGHT - 0.18)
            }
            Mode::Ride { .. } => {
                self.objs
                    .get(p.eye?)?
                    .body
                    .and_then(|b| pose(&self.world, b))?
                    .0
            }
            _ => return None,
        };
        let yaw = p.input.yaw;
        let fwd = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
        Some((eye - Vec3::Y * 0.35 + fwd * 0.3, fwd))
    }

    /// Each tick before the step: every thrown sword flies, cuts and comes home (the module's
    /// note).
    pub(crate) fn swords_flying(&mut self) {
        let mut i = 0;
        while i < self.thrown.len() {
            if self.sword_tick(i) {
                let t = self.thrown.remove(i);
                self.remove_obj(t.obj);
            } else if self.thrown[i].flight == Flight::Down {
                // (fallen: the wand lying where it stopped, D-169)
                let t = self.thrown.remove(i);
                self.sword_lost(t);
            } else {
                i += 1;
            }
        }
    }

    /// Thrown sword `i` this tick: whether it is gone (caught).
    fn sword_tick(&mut self, i: usize) -> bool {
        let tick = self.tick;
        let (by, body) = (self.thrown[i].by, self.thrown[i].body);
        let Some((pos, rot)) = pose(&self.world, body) else {
            return true;
        };
        let vel = self
            .world
            .body(body)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        let age = (tick - self.thrown[i].from) as f32 * DT;
        let k = self.players.iter().position(|p| p.id == by);
        let hand = k.and_then(|k| self.sword_hand(k));
        let t = &mut self.thrown[i];
        t.far = t.far.max(pos.distance(t.start));
        if t.flight == Flight::Down {
            return false;
        }
        // (its thrower gone, dead or in a car's seat: it falls)
        let Some((home, facing)) = hand else {
            self.sword_down(i, "lost");
            return false;
        };
        let lit = matches!(t.flight, Flight::Out | Flight::Home | Flight::Spent(_));
        // where it is in its flight
        let to_home = home - pos;
        let d = to_home.length();
        match t.flight {
            Flight::Out if age >= OUT_FOR => t.flight = Flight::Home,
            Flight::Home if d < DOUSE => {
                let seen = (pos - home).with_y(0.0).normalize_or_zero().dot(facing);
                if seen > FACING {
                    t.flight = Flight::Caught;
                    self.event(
                        "sword_douse",
                        pos,
                        json!({"by": by, "obj": self.thrown[i].obj}),
                    );
                } else if d < CATCH + 0.4 {
                    t.flight = Flight::Spent(tick);
                }
            }
            Flight::Caught if d < CATCH => {
                let t = &mut self.thrown[i];
                t.ended = Some(tick);
                t.why = "caught";
                if let Some(k) = k {
                    self.players[k].sword_away = false;
                }
                self.event("sword_catch", home, json!({"by": by}));
                println!("play: player {by} caught their sword");
                return true;
            }
            Flight::Spent(at) if (tick - at) as f32 * DT >= SPENT_FOR => {
                self.sword_down(i, "spent");
                return false;
            }
            _ => {}
        }
        if age >= FLY_MOST {
            self.sword_down(i, "long");
            return false;
        }
        // its pushes: held up while lit, and steered
        let t = &self.thrown[i];
        let mut impulse = if lit || t.flight == Flight::Caught {
            Vec3::Y * GRAVITY * HILT_MASS * DT
        } else {
            Vec3::ZERO
        };
        let want = match t.flight {
            Flight::Out => Some(t.dir * OUT_SPEED),
            Flight::Home | Flight::Caught => {
                // (turned in the plane it spins in, about its axis, to the left when it is
                // straight away; up and down it eases toward your hand's height)
                let n = t.up;
                let flat = |v: Vec3| v - n * v.dot(n);
                let way = flat(to_home).normalize_or(-t.dir);
                let now = flat(vel).normalize_or(t.dir);
                let angle = now.dot(way).clamp(-1.0, 1.0).acos();
                let side = n.dot(now.cross(way));
                let axis = if side < 0.0 && angle < 3.0 { -n } else { n };
                let turned = Quat::from_axis_angle(axis, angle.min(TURN * DT)) * now;
                let speed = SLOW + (BACK - SLOW) * (0.5 + 0.5 * now.dot(way));
                // (coming into the hand, it slows to meet it)
                let speed = if t.flight == Flight::Caught {
                    speed.min(4.0 + 3.0 * d)
                } else {
                    speed
                };
                let rise = (to_home.dot(n) * 3.0).clamp(-3.0, 3.0);
                Some(turned * speed + n * rise)
            }
            _ => None,
        };
        if let Some(want) = want {
            impulse += (want - vel) * HILT_MASS;
        }
        if impulse != Vec3::ZERO
            && let Ok(mut b) = self.world.body_mut(body)
        {
            let _ = b.add_impulse(impulse.into());
        }
        // its blade's sweep since last tick
        if !lit {
            self.thrown[i].blade = None;
            return false;
        }
        let blade_dir = rot * Vec3::Y;
        let now: Vec<Vec3> = (0..=8)
            .map(|n| pos + blade_dir * (HILT + BLADE * n as f32 / 8.0))
            .collect();
        let was = self.thrown[i].blade.replace(now.clone());
        let Some(was) = was else {
            return false;
        };
        self.sword_cuts(i, k, &was, &now, age);
        false
    }

    /// What thrown sword `i`'s blade swept through from `was` to `now`: a solid thing puts it
    /// out; the rest is cut, players struck.
    fn sword_cuts(&mut self, i: usize, k: Option<usize>, was: &[Vec3], now: &[Vec3], age: f32) {
        let tick = self.tick;
        let (by, body) = (self.thrown[i].by, self.thrown[i].body);
        let mut skip = k.map(|k| self.own_bodies(k)).unwrap_or_default();
        skip.push(body);
        self.thrown[i]
            .struck
            .retain(|&(_, t)| tick < t + STRIKE_AGAIN);
        self.thrown[i]
            .cut
            .retain(|&(_, t)| tick < t + saber::BLADE_AGAIN);
        let mut sweeps: Vec<(Vec3, Vec3)> = was.iter().copied().zip(now.iter().copied()).collect();
        sweeps.push((now[0], now[now.len() - 1]));
        // (through a robot, as a round strikes it, D-154's addition)
        self.blade_on_robots(by, &sweeps);
        let mut hits: Vec<(BodyId, Vec3, Vec3, f32)> = Vec::new();
        for &(a, b) in &sweeps {
            let d = b - a;
            if d.length() < 1e-3 {
                continue;
            }
            // (a beam car is solid, and Jolt's rays do not meet it, D-43)
            if beamtools::nearest_beam(&self.beams, a, d).is_some() {
                self.sword_down(i, "car");
                return;
            }
            let ray = oxijolt::RayCast::new(v3(a), d.into());
            if let Ok(Some(h)) = self
                .world
                .cast_ray(&ray, &QueryFilter::new().exclude_bodies(&skip))
            {
                if !hits.iter().any(|x| x.0 == h.body) {
                    // (and how fast that point of the blade went, D-183)
                    hits.push((h.body, a + d * h.fraction, d.normalize(), d.length() / DT));
                }
            }
        }
        // (a zombie's parts by which part: a cut earlier this tick rebuilt its body)
        let hits: Vec<_> = hits
            .into_iter()
            .map(|(b, at, along, speed)| (b, self.zombie_part(b), at, along, speed))
            .collect();
        for (hit, zp0, at, along, speed) in hits {
            let hit = zp0
                .and_then(|(z, i)| self.zombies.get(z).map(|zb| zb.body.parts[i]))
                .unwrap_or(hit);
            // (static: a kinematic body is a player's own, whom the blade strikes as drawn; one
            // gone since the ray met it is nothing)
            let Some(kind) = self.world.body(hit).ok().map(|b| b.motion_type()) else {
                continue;
            };
            if kind == MotionType::Kinematic {
                continue;
            }
            let solid = kind == MotionType::Static;
            let car = self.vehs.iter().any(|v| {
                v.built.chassis == hit
                    || v.built
                        .panels
                        .iter()
                        .any(|p| p.body == hit && p.weld.is_some())
                    || v.seat.as_ref().is_some_and(|s| s.body == hit)
            });
            if solid || car {
                self.event("strike", at, json!({"by": by}));
                self.sword_down(i, if car { "car" } else { "wall" });
                return;
            }
            if self.thrown[i].struck.iter().any(|s| s.0 == hit) {
                continue;
            }
            self.thrown[i].struck.push((hit, tick));
            if self.thrown[i].flight == Flight::Out {
                self.thrown[i].cuts_out += 1;
            } else {
                self.thrown[i].cuts_back += 1;
            }
            // (cut along the blade's plane, as the sword in the hand cuts)
            let line = now[now.len() - 1] - now[0];
            let cut = crate::slice::Blade::through(at, line, along);
            let (zp, before) = (self.zombie_part(hit), self.pieces.len());
            let was = self.zombie_bodies(zp);
            self.strike_cut(hit, along, by, speed, Some(cut));
            let struck: Vec<BodyId> = self.thrown[i].struck.iter().map(|s| s.0).collect();
            for b in self.cut_made(zp, before, &was, &struck) {
                self.thrown[i].struck.push((b, tick));
            }
        }
        // the players its sweep meets (its thrower too, once it is coming home)
        let mut met: Vec<(usize, Vec3, wounds::Zone, Vec3)> = Vec::new();
        for j in 0..self.players.len() {
            let own = Some(j) == k;
            if !self.struck_able(j)
                || (own && (age < OWN_SAFE || self.thrown[i].flight == Flight::Out))
                || self.thrown[i].cut.iter().any(|c| c.0 == self.players[j].id)
            {
                continue;
            }
            let shape = self.body_of(j, None);
            let mut best: Option<(f32, Vec3, wounds::Zone, Vec3)> = None;
            for &(a, b) in &sweeps {
                if let Some((s, at, zone)) = wounds::segment_worst(&shape, a, b)
                    && best.is_none_or(|q| s < q.0)
                {
                    best = Some((s, at, zone, (b - a).normalize_or_zero()));
                }
            }
            if let Some((_, at, zone, along)) = best {
                met.push((j, at, zone, along));
            }
        }
        for (j, at, zone, along) in met {
            let who = self.players[j].id;
            self.thrown[i].cut.push((who, tick));
            self.event(
                "blade_hit",
                at,
                json!({"by": by, "who": who, "head": zone == wounds::Zone::Head, "zone": zone.word(), "thrown": true}),
            );
            println!(
                "play: player {by}'s thrown sword through player {who}'s {}",
                zone.word()
            );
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

    /// Thrown sword `i` goes out and falls where it is, for `why`.
    fn sword_down(&mut self, i: usize, why: &'static str) {
        let t = &mut self.thrown[i];
        if t.flight == Flight::Down {
            return;
        }
        t.flight = Flight::Down;
        t.blade = None;
        t.ended = Some(self.tick);
        t.why = why;
        let (by, obj, body) = (t.by, t.obj, t.body);
        let at = self.body_at(body);
        self.event("sword_drop", at, json!({"by": by, "obj": obj, "why": why}));
        println!("play: player {by}'s thrown sword fell ({why})");
    }

    /// Player `k` starts again (they hold no wand, D-169): a sword of theirs still in flight
    /// falls where it is, the wand lying there.
    pub(crate) fn sword_again(&mut self, k: usize) {
        let id = self.players[k].id;
        while let Some(i) = self.thrown.iter().position(|t| t.by == id) {
            let mut t = self.thrown.remove(i);
            if t.why.is_empty() {
                t.why = "lost";
            }
            self.sword_lost(t);
        }
        self.players[k].sword_away = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guns::tests::{feet, put};

    /// Open ground to throw over (D-140: the open ground north of the town at (0, 200) is the north
    /// district's cross street now, the hospital's block 3 m south of it; D-147: the junk yard's plot
    /// is built on): in the derby course by the junk yard, by its north wall east of its middle,
    /// 25 m of its level dirt south clear of its tyre island.
    fn open() -> (f32, f32) {
        let [_, _, ax1, az1] = crate::junk::ARENA;
        (ax1 - 11.0, az1 - 4.0)
    }

    /// A game with `n` players, the first holding the sword at (x, z) looking along `yaw` (0:
    /// -z), level, still.
    fn holding(n: usize, x: f32, z: f32, yaw: f32) -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..n {
            let (tx, rx) = mpsc::channel();
            std::mem::forget(rx);
            g.join(tx);
        }
        g.give_wand(0, crate::Tool::Sword);
        put(&mut g, Vec3::new(x, 0.0, z));
        g.players[0].input.yaw = yaw;
        g.players[0].input.pitch = 0.0;
        for _ in 0..30 {
            g.step();
        }
        g
    }

    /// What a throw did.
    #[derive(Debug, Default)]
    struct Flown {
        far: f32,
        secs: f32,
        why: &'static str,
        cuts_out: u32,
        cuts_back: u32,
        limbs: usize,
        back_in_hand: bool,
        thrower: &'static str,
    }

    /// Player 0 throws (a right click) and the world runs until the sword is caught or lies,
    /// at most 8 s; `turn` turns the thrower about this far (rad) 0.3 s after the throw.
    fn throw(g: &mut Game, turn: f32) -> Flown {
        g.events.clear();
        g.players[0].input.throws += 1;
        g.step();
        let id = g.players[0].id;
        assert!(g.players[0].sword_away, "not thrown");
        let (mut out, mut limbs) = (Flown::default(), 0);
        for t in 0..480 {
            if t == 18 {
                g.players[0].input.yaw += turn;
            }
            g.step();
            limbs += g.events.iter().filter(|e| e["k"] == "cut").count();
            g.events.clear();
            let Some(s) = g.thrown.iter().find(|s| s.by == id) else {
                out.secs = (t + 2) as f32 * DT;
                // (fallen, it is the wand lying loose, theirs last, D-169)
                out.why = g
                    .loose
                    .iter()
                    .find(|w| w.by == Some(id))
                    .map_or("caught", |w| w.why);
                break;
            };
            out.far = s.far;
            out.cuts_out = s.cuts_out;
            out.cuts_back = s.cuts_back;
            if s.flight == Flight::Down {
                out.secs = (t + 2) as f32 * DT;
                out.why = s.why;
                break;
            }
        }
        out.limbs = limbs;
        out.back_in_hand = g.players[0].has_wand && !g.players[0].sword_away;
        out.thrower = if matches!(g.players[0].mode, Mode::Dead { .. }) {
            "dead"
        } else if g.injured(0) {
            "injured"
        } else {
            "whole"
        };
        out
    }

    /// D-95: thrown in the open, facing where it went, it goes out, turns, and comes back into
    /// your hand.
    #[test]
    fn the_sword_comes_back_to_your_hand() {
        let (x, z) = open();
        let mut g = holding(1, x, z, 0.0);
        let f = throw(&mut g, 0.0);
        println!(
            "THROW in the open, facing it: out to {:.1} m, {} after {:.2} s; in your hand {}",
            f.far, f.why, f.secs, f.back_in_hand
        );
        assert!(f.why == "caught" && f.back_in_hand);
        assert!(f.far > 8.0 && f.secs < 4.0);
        // and it can be thrown again at once
        let f = throw(&mut g, 0.0);
        assert_eq!(f.why, "caught");
    }

    /// D-95: zombies along its way, a metre aside, and one where it loops back: cut going out
    /// and coming back.
    #[test]
    fn the_thrown_sword_cuts_on_the_way_out_and_back() {
        let (x, z) = open();
        let mut g = holding(1, x, z, 0.0);
        let at = feet(&g);
        // (two in its way out; one 3.5 m to the left, where it loops back)
        for (along, aside) in [(4.0f32, 0.9f32), (8.0, -0.9), (11.0, -3.5)] {
            g.spawn_zombie(at + Vec3::new(aside, 0.0, -along), 0.0)
                .expect("a zombie");
        }
        for _ in 0..40 {
            g.step();
        }
        let before: usize = g
            .zombies
            .iter()
            .map(|z| z.body.spec.parts.iter().filter(|p| p.lost()).count())
            .sum();
        let f = throw(&mut g, 0.0);
        let after: usize = g
            .zombies
            .iter()
            .map(|z| z.body.spec.parts.iter().filter(|p| p.lost()).count())
            .sum();
        let heads = g
            .zombies
            .iter()
            .filter(|z| z.body.spec.parts[h::HEAD].lost())
            .count();
        println!(
            "THROW past zombies 4 and 8 m out, a metre aside, and one 11 m out 3.5 m to the left: it struck {} things going out and {} coming back; {} parts came off ({} cuts heard), {heads} heads; it was {} after {:.2} s, out to {:.1} m",
            f.cuts_out,
            f.cuts_back,
            after - before,
            f.limbs,
            f.why,
            f.secs,
            f.far
        );
        assert!(f.cuts_out >= 1 && f.cuts_back >= 1, "{f:?}");
        assert!(after > before);
    }

    /// D-95: your back to it as it comes home, it cuts you; then it goes out and falls, and E
    /// by it puts it in your hand.
    #[test]
    fn turned_away_it_cuts_you() {
        let (x, z) = open();
        let mut g = holding(1, x, z, 0.0);
        let f = throw(&mut g, std::f32::consts::PI);
        println!(
            "THROW then turned away: out to {:.1} m; it {} after {:.2} s; the thrower {}",
            f.far, f.why, f.secs, f.thrower
        );
        assert!(f.thrower != "whole" && f.why != "caught", "{f:?}");
    }

    /// D-95: thrown at a wall, it goes out and falls by it; E there picks it up (D-169: it is the
    /// wand lying loose, and until then they hold none).
    #[test]
    fn a_wall_puts_it_out_and_e_picks_it_up() {
        // the factory's north wall between its doors (the warehouse's, moved north and grown,
        // D-140), 7 m ahead
        let [x0, _, _, z1] = city::generate(1987)
            .outskirts
            .expect("the outskirts")
            .factory;
        let mut g = holding(1, x0 + 55.0, z1 + 7.0, 0.0);
        let f = throw(&mut g, 0.0);
        let id = g.players[0].id;
        let lies = g
            .loose
            .iter()
            .find(|w| w.by == Some(id))
            .map(|w| g.body_at(w.body));
        for _ in 0..90 {
            g.step();
        }
        let lies_then = g
            .loose
            .iter()
            .find(|w| w.by == Some(id))
            .map(|w| g.body_at(w.body));
        // its sword hand is empty: the left lights nothing
        g.players[0].input.grab = true;
        for _ in 0..10 {
            g.step();
        }
        let lit_empty = g.players[0].blade.is_some();
        g.players[0].input.grab = false;
        // walk up to it and press E
        let at = lies_then.expect("it lies");
        put(&mut g, at + Vec3::new(0.0, 0.0, 1.2));
        for _ in 0..10 {
            g.step();
        }
        // (looking at it, D-115)
        g.look_at(0, at);
        g.players[0].input.act += 1;
        g.step();
        let taken = g.players[0].has_wand && !g.players[0].sword_away;
        g.players[0].input.grab = true;
        for _ in 0..20 {
            g.step();
        }
        let lit = g.players[0].blade.is_some();
        println!(
            "THROW at a wall 7 m ahead: it went out ({}) after {:.2} s at {:?}, lay at {:?}; the left lit nothing meanwhile ({}); E beside it: in hand {taken}, lit again {lit}",
            f.why,
            f.secs,
            lies.map(|p| [p.x, p.y, p.z]),
            lies_then.map(|p| [p.x, p.y, p.z]),
            !lit_empty
        );
        assert_eq!(f.why, "wall");
        assert!(lies_then.is_some_and(|p| p.y - g.floor_at(p.x, p.z, p.y + 1.0) < 0.3));
        assert!(!lit_empty && taken && lit);
    }

    /// D-95: thrown past another player, it strikes them where it meets them.
    #[test]
    fn the_thrown_sword_strikes_a_player() {
        let (x, z) = open();
        let mut g = holding(2, x, z, 0.0);
        let cid = g.players[1].character.expect("on foot");
        let at = feet(&g) + Vec3::new(0.8, 0.0, -6.0);
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(at.x, at.y + 0.05, at.z))
            .unwrap();
        for _ in 0..10 {
            g.step();
        }
        let f = throw(&mut g, 0.0);
        let struck = matches!(g.players[1].mode, Mode::Dead { .. }) || g.injured(1);
        println!(
            "THROW past a player 6 m out, 0.8 m aside: struck {struck} (dead {}); it {} after {:.2} s",
            matches!(g.players[1].mode, Mode::Dead { .. }),
            f.why,
            f.secs
        );
        assert!(struck);
    }
}
