//! The gravity wand's buttons (D-95; D-79's rope and rigid beam before). The owner, 2026-11-04:
//! "left click tap shoots something out which knocks things over, a longer tap grabs
//! (electrocutes creatures, but otherwise picks things up), but then what happens with right
//! click? i think it should hold to charge for a while and become an eraser bfg9000 blast, it
//! gets sent out and anything it gets close to, gets zapped out of existence, good for cleanup".
//!
//! - **Left, a tap** (let go within `TAP` ticks, or pressed and let go between two inputs): a
//!   pulse flies out along your look and knocks over what it meets (`pulse.rs`).
//! - **Left, held** past `TAP`: the grab, at the exact point the look meets. A creature (a
//!   zombie, the spider) or a player there is electrocuted (`shock.rs`). Anything else is held
//!   as D-79's rigid beam held it: a thing the wand can lift (up to its 1,500 kg) frozen in your
//!   view, where it is and how it is turned, fixed to you, the wheel nearer or farther; a thing
//!   it cannot lift held at its point as D-62 holds it (lifted up to the wand's strength,
//!   pulled toward you or pushed away while you stand your ground, dragging you when it runs
//!   off). The world takes the server's line (D-50, D-58). Letting go ends it. A right click
//!   while it holds a thing flings it; G puts a held light thing away.
//! - **Right, held**: the eraser (`eraser.rs`): it charges, and let go when charged a slow ball
//!   flies out and erases what it passes near.
//!
//! D-79's rope on things (the left button's) is gone.

use crate::settings::K;
use crate::{
    BEAM_FASTEST, BEAM_GAIN, BEAM_MOST, DT, FLING, FLING_MOST, GRAVITY, Game, MotionType, pose, v3,
};
use glam::{Quat, Vec3};
use oxijolt::{BodyId, RayCast, RayCastHit};
use serde_json::json;

/// A tap is the left button let go within this many ticks of its press (0.2 s); held longer,
/// it grabs.
pub const TAP: u64 = 12;
/// The grab turns a thing toward how it was against your view at this rate (per second of the
/// angle).
pub const TURN_GAIN: f32 = 8.0;

/// A player's gravity wand between ticks (D-95).
#[derive(Default)]
pub(crate) struct Hand {
    /// The tick the left button went down (none: up), and whether it has grabbed since.
    pub(crate) down: Option<u64>,
    pub(crate) grabbed: bool,
    /// Left clicks seen: one pressed and let go between two inputs is a tap.
    pub(crate) clicks: u32,
    /// What the grab electrocutes (`shock.rs`).
    pub(crate) shock: Option<crate::shock::Shock>,
    /// The tick the right button went down, charging the eraser (none: up), and whether it is
    /// spent until let go (it went off in your hand, or the click flung what the grab held).
    pub(crate) erase_from: Option<u64>,
    pub(crate) spent: bool,
}

/// What the wand's look meets.
enum Aimed {
    /// A thing that moves (a vehicle's chassis for any piece still on it, or a wheel), the
    /// point met and how far.
    Thing(BodyId, Vec3, f32),
    /// A beam car (its index, where, how far).
    Beam(usize, Vec3, f32),
    /// The world.
    World(RayCastHit, Vec3),
    Nothing,
}

/// The way you look, as a turn.
pub(crate) fn view(yaw: f32, pitch: f32) -> Quat {
    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch)
}

impl Game {
    /// What player `k`'s wand looking along `look` from `eye` meets: a beam car (Jolt's rays
    /// miss them, D-43), a car's wheel (not a body, D-62), the thing a ray meets, or a thing a
    /// ray within `NEAR_MISS` meets when the look itself only met the world (D-62). Riding
    /// shotgun, nothing of the car you are in (D-82).
    fn aimed(&self, k: usize, eye: Vec3, look: Vec3) -> Aimed {
        // (the wand's reach as the world's settings have it, D-75)
        let reach = self.settings.get(K::BeamReach);
        let ray = RayCast::new(crate::v3(eye), (look * reach).into());
        let own = self.own_bodies(k);
        let hit = self.tool_ray(k, &ray);
        let moves = |b: BodyId| {
            self.world
                .body(b)
                .is_ok_and(|b| b.motion_type() == MotionType::Dynamic)
        };
        let (hit, aim) = match hit {
            Some(h) if moves(h.body) => (Some(h), look),
            missed => match self
                .near_miss(eye, look, reach, &own)
                .filter(|(h, _)| missed.as_ref().is_none_or(|m| h.distance < m.distance))
            {
                Some((h, dir)) => (Some(h), dir),
                None => (missed, look),
            },
        };
        let nearest = hit.as_ref().map_or(f32::INFINITY, |h| h.distance);
        if let Some((car, d, at)) = self.beam_in_line(k, eye, look * reach)
            && d < nearest
        {
            return Aimed::Beam(car, at, d);
        }
        if let Some((chassis, d)) = self
            .wheel_hit(eye, look * reach)
            .filter(|(c, _)| !own.contains(c))
            && d < nearest
        {
            return Aimed::Thing(chassis, eye + look * d, d);
        }
        let Some(hit) = hit else {
            return Aimed::Nothing;
        };
        let at = eye + aim * hit.distance;
        if !moves(hit.body) {
            return Aimed::World(hit, at);
        }
        // (a panel of the car you are stuck in, held by itself, D-196)
        if self.reaches(k, hit.body).is_some() {
            return Aimed::Thing(hit.body, at, hit.distance);
        }
        let whole = self
            .vehs
            .iter()
            .find(|v| {
                v.built.chassis == hit.body
                    || v.built
                        .panels
                        .iter()
                        .any(|p| p.body == hit.body && p.weld.is_some())
            })
            .map_or(hit.body, |v| v.built.chassis);
        Aimed::Thing(whole, at, hit.distance)
    }

    /// Player `k`'s gravity wand this tick (D-95), the eye at `eye` looking along `look`,
    /// `pressed` whether the left button went down this tick.
    pub(crate) fn wand(&mut self, k: usize, eye: Vec3, look: Vec3, pressed: bool) {
        let input = self.players[k].input;
        let tick = self.tick;
        // G: what the grab holds, put away
        if input.stows != self.players[k].stows {
            self.players[k].stows = input.stows;
            if self.players[k].rigid {
                self.stow(k);
                self.players[k].rigid = self.players[k].held.is_some();
            }
        }
        // right: a click while the grab holds a thing flings it (the owner: "right click should
        // still fling as a release after a left click hold"), and charges nothing until let go;
        // else, held, the eraser
        let throw = input.throws != self.players[k].thrown;
        self.players[k].thrown = input.throws;
        if throw && self.players[k].hand.shock.is_some() {
            self.players[k].hand.spent = true;
            self.players[k].hand.erase_from = None;
            self.fling_shocked(k, look);
        } else if throw && self.players[k].rigid {
            self.players[k].hand.spent = true;
            self.players[k].hand.erase_from = None;
            self.fling_held(k, look);
        }
        self.eraser_button(k, eye, look, input.beam);
        // left: a tap pulses, held it grabs
        let click = input.clicks != self.players[k].hand.clicks;
        self.players[k].hand.clicks = input.clicks;
        if input.grab && (pressed || self.players[k].hand.down.is_none()) {
            self.players[k].hand.down = Some(tick);
            self.players[k].hand.grabbed = false;
        }
        if input.grab {
            let p = &self.players[k];
            let due = p.hand.down.is_some_and(|d| tick >= d + TAP);
            if due
                && !p.hand.grabbed
                && !p.latched
                && p.held.is_none()
                && p.grip.is_none()
                && p.line.is_none()
                && p.hand.shock.is_none()
            {
                self.players[k].hand.grabbed = true;
                self.grab(k, eye, look);
            }
        } else {
            let tap = match self.players[k].hand.down.take() {
                Some(d) => tick.saturating_sub(d) <= TAP && !self.players[k].hand.grabbed,
                // (pressed and let go between two inputs)
                None => click,
            };
            if tap && !self.players[k].latched {
                self.pulse(k, eye, look);
            }
            self.let_go(k);
        }
        // the grab's hold
        if self.players[k].rigid {
            if self.players[k].grip.is_some() {
                self.hold_beam(k, eye, look);
            } else if let Some(held) = self.players[k].held {
                self.hold_rigid(k, held, eye, look);
            } else {
                self.players[k].rigid = false;
            }
        }
    }

    /// Player `k`'s grab holding `body`, caught at `at`, `d` m off, as it holds any thing (D-79).
    fn wand_holds(&mut self, k: usize, body: BodyId, at: Vec3, d: f32) {
        let i = self.players[k].input;
        self.hold_at(k, body, at, d);
        if let Some((_, rot)) = pose(&self.world, body) {
            self.players[k].turn = view(i.yaw, i.pitch.clamp(-1.5, 1.5)).inverse() * rot;
        }
        self.players[k].rigid = true;
        let id = self.players[k].id;
        self.event("wand_grab", at, json!({"by": id}));
    }

    /// The left button let go: what the grab held, let go; what it electrocuted, let off.
    fn let_go(&mut self, k: usize) {
        let p = &mut self.players[k];
        p.latched = false;
        p.hand.grabbed = false;
        if p.rigid {
            p.held = None;
            p.grip = None;
            p.rigid = false;
        }
        p.line = None;
        if let Some(s) = p.hand.shock.take() {
            self.shock_off(k, s);
        }
    }

    /// The left held past a tap: the grab at what the look meets (D-95). A player first (no one
    /// is safe), then a creature, both electrocuted; a thing held by its point; the world, the
    /// server's line.
    fn grab(&mut self, k: usize, eye: Vec3, look: Vec3) {
        let reach = self.settings.get(K::BeamReach);
        let ray = RayCast::new(v3(eye), (look * reach).into());
        let upto = self.tool_ray(k, &ray).map_or(1.0, |h| h.fraction);
        if let Some((j, s, at, _)) = self.round_meets_player(k, eye, look * reach, upto) {
            // someone in a seat the beam reaches (their door open, their glass gone): pulled out of
            // it at once, and held as a thing (D-172: "pull them out with hands or the gravity wand")
            let by = self.players[k].id;
            if let Some((car, seat)) = self.seat_of_player(j)
                && let Some(body) = self.pull_out_of_seat(car, seat, Some(by))
            {
                self.wand_holds(k, body, at, (s * reach).max(crate::BEAM_NEAR));
                return;
            }
            let who = self.players[j].id;
            self.shock_on(
                k,
                crate::shock::Target::Player(who),
                None,
                at,
                (s * reach).max(crate::BEAM_NEAR),
            );
            return;
        }
        let (yaw, pitch) = (
            self.players[k].input.yaw,
            self.players[k].input.pitch.clamp(-1.5, 1.5),
        );
        let id = self.players[k].id;
        match self.aimed(k, eye, look) {
            Aimed::Thing(body, at, d) => {
                if let Some(t) = self.creature(body) {
                    self.shock_on(k, t, Some(body), at, d);
                    return;
                }
                // (what sits in a seat pulled out of it first, D-172)
                let body = match self.occupant_of_body(body) {
                    Some((car, seat)) => self.pull_out_of_seat(car, seat, Some(id)).unwrap_or(body),
                    None => body,
                };
                // (your own roof pried at from inside, D-196)
                self.pry_took(k, body, at);
                self.hold_at(k, body, at, d);
                if let Some((_, rot)) = pose(&self.world, body) {
                    self.players[k].turn = view(yaw, pitch).inverse() * rot;
                }
                self.players[k].rigid = true;
                self.event("wand_grab", at, json!({"by": id}));
            }
            Aimed::Beam(car, at, d) => {
                self.grab_beam(k, car, at, d);
                self.players[k].rigid = self.players[k].grip.is_some();
            }
            Aimed::World(hit, at) => {
                if let Some(line) = self.line_to(&hit, eye, at, look, self.line_kind) {
                    self.players[k].line = Some(line);
                    self.event("grapple", line.at, json!({"by": id}));
                }
            }
            Aimed::Nothing => {}
        }
    }

    /// Where player `k`'s wand's beam ends this tick, if it holds something (D-95): the point
    /// the grab caught on what it holds (the page drew the beam to the thing's middle, and the
    /// owner saw the grab "still attaching to the center/beginning of an entity"), or on what
    /// it electrocutes; what it is (1 a thing, 2 a shock).
    pub(crate) fn wand_point(&self, k: usize) -> Option<(Vec3, u8)> {
        let p = &self.players[k];
        if let Some(s) = &p.hand.shock {
            // (a plain hold before its current starts)
            let what = if self.tick >= s.from { 2 } else { 1 };
            return self.shock_point(s).map(|at| (at, what));
        }
        if !p.rigid {
            return None;
        }
        if let Some(body) = p.held {
            let (pos, rot) = pose(&self.world, body)?;
            return Some((pos + rot * p.pinch, 1));
        }
        let (car, grip) = p.grip.as_ref()?;
        Some((self.beams.get(*car)?.body.grip_at(grip).0, 1))
    }

    /// The snapshot's wands section (D-95): for each player with the gravity wand out, on foot
    /// or riding, doing something with it: their id, what (bit 1 a thing held, 2 a creature or
    /// a player electrocuted, 4 the eraser charging), the eraser's charge (25ths of a second,
    /// to 255) and where the beam ends (the point held); then the section's length (u16).
    pub(crate) fn wands_sent(&self) -> Vec<u8> {
        let mut rows: Vec<(u32, u8, u8, Vec3)> = Vec::new();
        for (k, p) in self.players.iter().enumerate() {
            if p.wand != Some(crate::Tool::Beam)
                || !(matches!(p.mode, crate::Mode::Walk | crate::Mode::Ride { .. })
                    || self.pry.stuck.iter().any(|s| s.id == p.id))
                || (p.slot == 1 && p.gun.is_some())
            {
                continue;
            }
            let (at, what) = self.wand_point(k).unwrap_or((Vec3::ZERO, 0));
            let charge = p
                .hand
                .erase_from
                .map_or(0.0, |f| (self.tick - f) as f32 * DT * 25.0);
            let what = what | if p.hand.erase_from.is_some() { 4 } else { 0 };
            if what != 0 {
                rows.push((p.id, what, charge.min(255.0) as u8, at));
            }
        }
        rows.truncate(255);
        let mut out = vec![rows.len() as u8];
        for (id, what, charge, at) in rows {
            out.extend((id as u16).to_le_bytes());
            out.push(what);
            out.push(charge);
            for f in [at.x, at.y, at.z] {
                out.extend(f.to_le_bytes());
            }
        }
        let n = out.len() as u16;
        out.extend(n.to_le_bytes());
        out
    }

    /// The grab's hold on `held` this tick (D-79's rigid beam, the left held since D-95): a thing
    /// the wand can lift frozen in
    /// your view, where it is and how it is turned; one it cannot held at its point as D-62
    /// holds it (lifted, pulled and pushed as far as the wand's strength goes), turning about
    /// that point as its weight and the ground turn it.
    fn hold_rigid(&mut self, k: usize, held: BodyId, eye: Vec3, look: Vec3) {
        let Some((pos, rot)) = pose(&self.world, held) else {
            self.players[k].held = None;
            self.players[k].rigid = false;
            return;
        };
        let (reach, mut force) = (self.settings.get(K::BeamReach), self.settings.beam_force());
        // (a robot's bubble: the wand pulls against its robot's field, the weaker the farther it
        // is from your eye, and lets go past `WAND_FIELD`, D-194's addition)
        if let Some(i) = self.bubbles.list.iter().position(|b| b.body == held) {
            let k_far = 1.0 - (pos - eye).length() / crate::bubble::WAND_FIELD;
            if k_far <= 0.0 {
                self.let_go(k);
                return;
            }
            force *= k_far;
            let (id, tick) = (self.players[k].id, self.tick);
            let fresh = self.bubbles.list[i]
                .tug
                .is_none_or(|(_, t)| tick.saturating_sub(t) > 2);
            self.bubbles.list[i].tug = Some((id, tick));
            if fresh {
                let who = self.bubbles.list[i].who;
                println!(
                    "play: bubble: player {who}: player {id}'s wand takes hold of it from {:.1} m",
                    (pos - eye).length()
                );
            }
        }
        let p = &mut self.players[k];
        p.hold = (p.hold + std::mem::take(&mut p.input.reel) * crate::BEAM_REEL)
            .clamp(crate::BEAM_NEAR, reach);
        let (hold, pinch, turn) = (p.hold, p.pinch, p.turn);
        let (yaw, pitch) = (p.input.yaw, p.input.pitch.clamp(-1.5, 1.5));
        let want_rot = view(yaw, pitch) * turn;
        let target = eye + look * hold;
        let mass = self.lift_mass(held);
        // (turned with your view as well, the trucks on their sides righted only from their
        // undersides looking up; held at the point alone, from their roofs' sides looking up
        // and reeled out and from their undersides reeled in too: D-79)
        // (a panel of the car you are stuck in is pulled at its point, turned only by what holds
        // it, its own mass servoed, D-196)
        if self.reaches(k, held).is_some()
            && let Ok(b) = self.world.body(held)
        {
            let (vel, spin) = (
                Vec3::from(b.linear_velocity()),
                Vec3::from(b.angular_velocity()),
            );
            let point = pos + rot * pinch;
            let own = b.mass().unwrap_or(10.0);
            let v_point = vel + spin.cross(point - pos);
            let want = ((target - point) * BEAM_GAIN).clamp_length_max(BEAM_FASTEST);
            let impulse = ((want - v_point) * own + Vec3::Y * GRAVITY * own * DT)
                .clamp_length_max(force * DT);
            if let Ok(mut bm) = self.world.body_mut(held) {
                bm.activate();
                let _ = bm.add_impulse_at_point(impulse.into(), v3(point));
            }
            self.pry.pulls.push((held, point, impulse / DT));
            // (pulled from inside, the pull's other end is on you, in your seat: on the car, at your
            // eye, so the car is not lifted by its own roof; on a caged car's cabin panel, on the
            // cage's frame it hangs on, D-202 step two)
            let caged = self
                .stuck_of(k)
                .map(|s| s.slot)
                .is_some_and(|slot| self.pull_inside(slot, held, point, -impulse));
            if !caged
                && let Some(chassis) = self.pry_chassis(k)
                && let Ok(mut c) = self.world.body_mut(chassis)
            {
                c.activate();
                let _ = c.add_impulse_at_point((-impulse).into(), v3(eye));
            }
            return;
        }
        if mass > BEAM_MOST {
            self.hold_heavy(k, held, target);
            return;
        }
        let Ok(b) = self.world.body(held) else {
            return;
        };
        let (vel, spin) = (
            Vec3::from(b.linear_velocity()),
            Vec3::from(b.angular_velocity()),
        );
        // the turn it wants: toward how it was against your view
        let (axis, angle) = (want_rot * rot.inverse()).to_axis_angle();
        let angle = if angle > std::f32::consts::PI {
            angle - std::f32::consts::TAU
        } else {
            angle
        };
        let spin_want = axis * angle * TURN_GAIN;
        // frozen: where its held point should be, how it should be turned
        let origin = target - want_rot * pinch;
        let want = ((origin - pos) * BEAM_GAIN).clamp_length_max(BEAM_FASTEST);
        let impulse =
            ((want - vel) * mass + Vec3::Y * GRAVITY * mass * DT).clamp_length_max(force * DT);
        if let Ok(mut bm) = self.world.body_mut(held) {
            bm.activate();
            let _ = bm.add_impulse(impulse.into());
            let _ = bm.set_angular_velocity((spin + (spin_want - spin) * 0.5).into());
        }
    }

    /// A right click while the grab holds: what it holds flung along `look` (D-79), as the
    /// old fling was (D-28: 0.6 of it at a click, twice that charged); one it cannot lift is
    /// let go.
    fn fling_held(&mut self, k: usize, look: Vec3) {
        let (held, grip) = (
            self.players[k].held,
            self.players[k].grip.as_ref().map(|g| g.0),
        );
        let p = &mut self.players[k];
        p.held = None;
        p.grip = None;
        p.rigid = false;
        p.latched = true;
        let c = if p.input.charge.is_finite() {
            p.input.charge.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if let Some(car) = grip {
            self.fling_beam(car, look, c);
            return;
        }
        let Some(body) = held else {
            return;
        };
        self.fling_by(body, look, c);
        // (a thing flung at a robot is an attack, D-191)
        let by = self.players[k].id;
        self.police_thrown(body, by);
    }

    /// `body` flung along `look`, charged `c` (0 to 1): the wand's fling as D-28 has it (0.6 of
    /// `FLING` at none, twice that at all); one the wand cannot lift is only let go.
    fn fling_by(&mut self, body: BodyId, look: Vec3, c: f32) {
        let at = self.body_at(body);
        self.event("throw", at, json!({"hard": true, "beam": true}));
        if self.lift_mass(body) > BEAM_MOST {
            return;
        }
        let Ok(b) = self.world.body(body) else {
            return;
        };
        let (vel, mass) = (Vec3::from(b.linear_velocity()), b.mass().unwrap_or(1.0));
        let kk = 0.6 + 1.4 * c;
        let impulse = ((look * FLING * kk - vel) * mass).clamp_length_max(FLING_MOST * kk);
        self.launched.insert(body, self.tick);
        if let Ok(mut bm) = self.world.body_mut(body) {
            bm.activate();
            let _ = bm.add_impulse(impulse.into());
        }
    }
}

/// The buttons in the game (D-95), measured.
#[cfg(test)]
pub(crate) mod tests {
    use super::TAP;
    use crate::{Game, HEIGHT, Mode, Tool, h, pose, v3};
    use glam::Vec3;
    use lab::humanoid::State;
    use lab::motion::repo_root;
    use lab::world::DT;
    use std::sync::mpsc;

    /// A game with `n` players on foot, the first with the gravity wand out, at the open spot
    /// south of the car lot: the game and the floor there.
    pub(crate) fn world_of(n: usize) -> (Game, Vec3) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..n {
            let (tx, rx) = mpsc::channel();
            std::mem::forget(rx);
            g.join(tx);
        }
        g.give_wand(0, crate::Tool::Beam);
        let spot = Vec3::new(-15.0, 0.0, 10.0);
        let floor = spot.with_y(g.floor_at(spot.x, spot.z, 2.0));
        put(&mut g, 0, floor);
        (g, floor)
    }

    pub(crate) fn put(g: &mut Game, k: usize, feet: Vec3) {
        let cid = g.players[k].character.expect("a character");
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(feet + Vec3::Y * 0.05))
            .unwrap();
        g.players[k].vel = Vec3::ZERO;
        for _ in 0..30 {
            g.step();
        }
    }

    pub(crate) fn feet(g: &Game, k: usize) -> Vec3 {
        g.players[k]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .expect("on foot")
    }

    pub(crate) fn eye(g: &Game) -> Vec3 {
        feet(g, 0) + Vec3::Y * (HEIGHT - 0.18)
    }

    pub(crate) fn aim(g: &mut Game, at: Vec3) {
        let d = at - eye(g);
        g.players[0].input.yaw = (-d.x).atan2(-d.z);
        g.players[0].input.pitch = d.y.atan2(d.with_y(0.0).length());
    }

    /// A crate set on the floor `at`, turned square: its body.
    pub(crate) fn crate_at(g: &mut Game, at: Vec3) -> oxijolt::BodyId {
        let i = g
            .objs
            .iter()
            .position(|o| o.alive && o.mat == "wood")
            .expect("a crate");
        let body = g.objs[i].body.expect("its body");
        if let Ok(mut b) = g.world.body_mut(body) {
            let _ = b.set_position_and_rotation(
                v3(at + Vec3::Y * 0.52),
                oxijolt::Quat::IDENTITY,
                oxijolt::Activation::Activate,
            );
            let _ = b.set_linear_velocity(oxijolt::Vec3::ZERO);
        }
        for _ in 0..30 {
            g.step();
        }
        body
    }

    /// The left button held from now until the grab takes (a tap's ticks and one).
    pub(crate) fn grab(g: &mut Game) {
        g.players[0].input.grab = false;
        g.step();
        g.players[0].input.grab = true;
        for _ in 0..=TAP {
            g.step();
        }
    }

    fn count(g: &Game, k: &str) -> usize {
        g.events.iter().filter(|e| e["k"] == k).count()
    }

    /// The wands section of a snapshot (before the engines left on, D-96, and the rifles'
    /// lasers, D-91's addition, the last): each row's id, what, charge and point.
    pub(crate) fn wands_in(snap: &[u8]) -> Vec<(u16, u8, u8, Vec3)> {
        let back = |n: usize| n - 2 - u16::from_le_bytes([snap[n - 2], snap[n - 1]]) as usize;
        // (the robots' section last since D-154)
        let n = back(back(crate::robot::before_robots(snap)));
        let len = u16::from_le_bytes([snap[n - 2], snap[n - 1]]) as usize;
        let mut o = n - 2 - len;
        let rows = snap[o] as usize;
        o += 1;
        let f = |o: usize| f32::from_le_bytes(snap[o..o + 4].try_into().unwrap());
        (0..rows)
            .map(|i| {
                let a = o + i * 16;
                (
                    u16::from_le_bytes([snap[a], snap[a + 1]]),
                    snap[a + 2],
                    snap[a + 3],
                    Vec3::new(f(a + 4), f(a + 8), f(a + 12)),
                )
            })
            .collect()
    }

    /// The owner: "it still doesnt seem like per-point grav clicking is working, its still
    /// attaching to the center/beginning of an entity". The grab at a crate's top corner holds
    /// it by that corner: the corner stays where the beam ends as the view turns, and the
    /// snapshot tells the page that point (the page drew the beam to the thing's middle).
    #[test]
    fn a_grab_holds_a_box_by_its_corner() {
        let (mut g, floor) = world_of(1);
        let body = crate_at(&mut g, floor + Vec3::new(0.0, 0.0, 5.0));
        let (c, r) = pose(&g.world, body).expect("the crate");
        // its top corner nearest you, 5 cm in from each face
        let corner_local = Vec3::new(0.45, 0.45, -0.45);
        let corner = c + r * corner_local;
        aim(&mut g, corner);
        grab(&mut g);
        assert_eq!(g.players[0].held, Some(body), "not held");
        let pinch = g.players[0].pinch;
        let caught = pinch.distance(corner_local);
        let (mut worst, mut settled, mut sent_off, mut middle_off) =
            (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let yaw0 = g.players[0].input.yaw;
        for t in 0..180 {
            // the view raised 0.35 rad over 0.5 s, then turned 0.6 rad over 1 s
            if t < 30 {
                g.players[0].input.pitch += 0.35 / 30.0;
            } else if t < 90 {
                g.players[0].input.yaw = yaw0 + 0.6 * (t - 30) as f32 / 60.0;
            }
            g.step();
            let (p, r) = pose(&g.world, body).expect("it");
            let held_at = p + r * pinch;
            let i = g.players[0].input;
            let look = Vec3::new(
                -i.yaw.sin() * i.pitch.cos(),
                i.pitch.sin(),
                -i.yaw.cos() * i.pitch.cos(),
            );
            let target = eye(&g) + look * g.players[0].hold;
            let off = held_at.distance(target);
            worst = worst.max(off);
            if t >= 120 {
                settled = settled.max(off);
            }
            let rows = wands_in(&g.snapshot(true));
            if let Some(row) = rows.iter().find(|w| w.0 == g.players[0].id as u16) {
                sent_off = sent_off.max(row.3.distance(held_at));
            }
            middle_off = middle_off.max(p.distance(held_at));
        }
        println!(
            "GRAB a crate 5 m off at its top corner: caught {caught:.3} m from the corner aimed at; while the view rose and turned the corner trailed where the beam ends by at most {worst:.3} m, and 0.5 s after the view stopped it was within {settled:.3} m of it; the snapshot's beam end within {sent_off:.4} m of it; the crate's middle (where the page drew the beam) {middle_off:.2} m from it"
        );
        assert!(caught < 0.1, "caught away from the corner");
        assert!(settled < 0.05, "the corner left the beam's end");
        assert!(sent_off < 0.01, "the page is told another point");
        assert!(middle_off > 0.6);
    }

    /// A tap pulses (the crate is knocked, nothing held); held, the grab takes it and nothing
    /// is pulsed.
    #[test]
    fn a_tap_pulses_and_a_hold_grabs() {
        let (mut g, floor) = world_of(1);
        let body = crate_at(&mut g, floor + Vec3::new(0.0, 0.0, 6.0));
        let (c, _) = pose(&g.world, body).expect("the crate");
        aim(&mut g, c);
        g.events.clear();
        g.players[0].input.grab = true;
        for _ in 0..4 {
            g.step();
        }
        g.players[0].input.grab = false;
        let mut fastest = 0.0f32;
        let mut pulsed = 0;
        for _ in 0..30 {
            g.step();
            pulsed += count(&g, "pulse");
            g.events.clear();
            fastest = fastest.max(
                g.world
                    .body(body)
                    .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length()),
            );
        }
        let tapped_held = g.players[0].held.is_some();
        // a click between two inputs: no grab ever seen, the clicks counted
        for _ in 0..90 {
            g.step();
        }
        let body = crate_at(&mut g, floor + Vec3::new(0.0, 0.0, 6.0));
        let (c, _) = pose(&g.world, body).expect("the crate");
        aim(&mut g, c);
        g.events.clear();
        g.players[0].input.clicks += 1;
        g.step();
        let clicked = count(&g, "pulse");
        for _ in 0..60 {
            g.step();
        }
        // held: the grab
        let (c, _) = pose(&g.world, body).expect("the crate");
        aim(&mut g, c);
        g.events.clear();
        grab(&mut g);
        for _ in 0..20 {
            g.step();
        }
        let held = g.players[0].held == Some(body);
        let pulsed_held = count(&g, "pulse");
        g.players[0].input.grab = false;
        g.step();
        let after = count(&g, "pulse");
        println!(
            "TAP held 4 ticks: {pulsed} pulse, the crate at most {fastest:.1} m/s, held {tapped_held}; a click between inputs: {clicked} pulse; held {} ticks: held {held}, {} pulses, let go: {}",
            TAP + 21,
            pulsed_held,
            after - pulsed_held
        );
        assert_eq!((pulsed, clicked), (1, 1));
        assert!(fastest > 2.0 && !tapped_held);
        assert!(held && pulsed_held == 0 && after == pulsed_held);
    }

    /// A zombie set down 5 m before you, facing you: the grab at its chest. Its head's height
    /// and whether it has its brain, each tick.
    fn zombie_before(g: &mut Game, floor: Vec3) -> usize {
        // (on 104_02's -kerb walk, as these tests were measured: D-186's third addition keeps the
        // grab's bar on it; the walk trained on slopes is measured by `grab_drop_measured`)
        deal(g, "walk-104_02-r100-kerb");
        g.spawn_zombie(floor + Vec3::new(0.0, 0.0, 5.0), std::f32::consts::PI)
            .expect("a zombie");
        let z = g.zombies.len() - 1;
        for _ in 0..45 {
            g.step();
        }
        z
    }

    /// The city zombie's next walk dealt the one named.
    fn deal(g: &mut Game, walk: &str) {
        let w = g.kits[0]
            .walks
            .iter()
            .position(|w| w.0 == walk)
            .unwrap_or_else(|| panic!("no walk {walk}"));
        g.kits[0].next_walk = w;
    }

    /// `grab_drop_measured`'s fifteen drops on `walk`: for each, whether it was down, when it was
    /// up again (s after the let-go, within 15), and which way it lay at its first get-up.
    fn grab_drops(walk: &str) -> Vec<(bool, Option<f32>, Option<gmat::brain::Lie>)> {
        let mut places = Vec::new();
        for aside in [-1.0f32, 0.0, 1.0] {
            for turn in [-0.6f32, -0.3, 0.0, 0.3, 0.6] {
                places.push((aside, turn));
            }
        }
        crate::tests::smart::pool(&places, |&(aside, turn)| {
            let (mut g, floor) = world_of(1);
            deal(&mut g, walk);
            g.spawn_zombie(
                floor + Vec3::new(aside, 0.0, 5.0),
                std::f32::consts::PI + turn,
            )
            .expect("a zombie");
            let z = g.zombies.len() - 1;
            for _ in 0..45 {
                g.step();
            }
            let chest = State::read(&g.world, &g.zombies[z].body).pos[h::CHEST];
            aim(&mut g, chest);
            g.events.clear();
            g.players[0].input.grab = false;
            g.step();
            g.players[0].input.grab = true;
            let mut held_at = None;
            for t in 0..60u64 {
                if held_at.is_some_and(|h| t < h + 30) {
                    g.players[0].input.pitch += 0.3 / 30.0;
                }
                g.step();
                if held_at.is_none() && g.players[0].hand.shock.is_some() {
                    held_at = Some(t);
                }
                g.events.clear();
            }
            g.players[0].input.grab = false;
            let (mut up, mut down, mut lay) = (None, false, None);
            for t in 0..900u64 {
                g.step();
                g.events.clear();
                if g.zombies.len() <= z {
                    break;
                }
                let y = State::read(&g.world, &g.zombies[z].body).pos[h::HEAD].y - floor.y;
                down |= y < 0.6;
                if up.is_none() && down && y > 1.3 {
                    up = Some(t as f32 * DT);
                }
                if lay.is_none() {
                    lay = g.zombies[z].brain.as_ref().and_then(|b| b.lay);
                }
            }
            eprintln!(
                "GRABDROP {walk} {aside} m across, turned {turn}: held {}, down {down}, up again {up:?} s, lay {:?}",
                held_at.is_some(),
                lay.map(|l| l.word())
            );
            (down, up, lay)
        })
    }

    /// D-186's fourth addition: grabbed, held 1 s and let go (`grab_drops`), the zombie is up again
    /// within 15 s in at least 11 of the 15 drops on 104_02's walk trained on slopes and on its
    /// -kerb walk (the side get-up trained on hang drops and the front's: 13 and 12 that day; the
    /// -kerb walker's 11 before them, the bar).
    #[test]
    fn a_grabbed_zombie_dropped_gets_up_again_on_either_104_02_walk() {
        for walk in ["walk-104_02-r100-slope", "walk-104_02-r100-kerb"] {
            let rows = grab_drops(walk);
            let up = rows.iter().filter(|r| r.1.is_some()).count();
            eprintln!(
                "GRABDROP {walk}: up again within 15 s {up} of {}",
                rows.len()
            );
            assert!(
                up >= 11,
                "{walk}: up again in {up} of {}, wanted 11",
                rows.len()
            );
        }
    }

    /// The grab's drop measured wider than `the_grab_holds_a_zombie_then_electrocutes_it`'s one
    /// (D-186's addition): a zombie made 5 m before you (each of -1, 0 and 1 m across, turned each of
    /// -0.6, -0.3, 0, 0.3 and 0.6 rad off facing you), grabbed at its chest 45 ticks on, held 1 s
    /// (the view raised as that test raises it), let go: how many were down (the head under
    /// 0.6 m) and up again (over 1.3 m) within 15 s, and which way each lay at its first get-up.
    /// On `GRAB_WALK` (104_02's walk trained on slopes; D-186's third addition: the test's own bar
    /// stays on -kerb's).
    #[test]
    #[ignore = "a measure: cargo test --release grab_drop_measured -- --ignored --nocapture"]
    fn grab_drop_measured() {
        let walk = std::env::var("GRAB_WALK").unwrap_or_else(|_| "walk-104_02-r100-slope".into());
        let rows = grab_drops(&walk);
        let ups: Vec<f32> = rows.iter().filter_map(|r| r.1).collect();
        let by = |w: &str| {
            let r: Vec<_> = rows
                .iter()
                .filter(|r| r.2.map(|l| l.word()) == Some(w))
                .collect();
            format!(
                "{w} {} (up {})",
                r.len(),
                r.iter().filter(|r| r.1.is_some()).count()
            )
        };
        eprintln!(
            "GRABDROP: {walk}: {} drops, down {}, up again within 15 s {} (mean {:.1} s); lay {}, {}, {}",
            rows.len(),
            rows.iter().filter(|r| r.0).count(),
            ups.len(),
            ups.iter().sum::<f32>() / ups.len().max(1) as f32,
            by("back"),
            by("front"),
            by("side")
        );
    }

    /// The press-to-current and current-to-death times as the world's settings have them (s).
    fn shock_times(g: &Game) -> (f32, f32) {
        (
            g.settings.get(crate::settings::K::ShockAfter),
            g.settings.get(crate::settings::K::ShockKills),
        )
    }

    /// D-95's addition: the grab on a zombie first only holds it (limp, carried as the view
    /// rises), then its current starts, and it dies `shock_kills` s on; let go before the
    /// current, or partway into it, it lives and gets up; flung before the current, it flies.
    #[test]
    fn the_grab_holds_a_zombie_then_electrocutes_it() {
        let mut out = Vec::new();
        // let go: before the current (1 s after the press), 2 s into it, never (past its kill)
        let holds = {
            let (g, _) = world_of(1);
            let (before, kills) = shock_times(&g);
            [1.0f32, before + 2.2, before + kills + 1.5]
        };
        for hold in holds {
            let (mut g, floor) = world_of(1);
            let (before, kills) = shock_times(&g);
            let z = zombie_before(&mut g, floor);
            let chest = State::read(&g.world, &g.zombies[z].body).pos[h::CHEST];
            aim(&mut g, chest);
            g.events.clear();
            g.players[0].input.grab = false;
            g.step();
            g.players[0].input.grab = true;
            let pelvis0 = State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS];
            let (mut held_at, mut began, mut died, mut smoke, mut rose) =
                (None, None, None, 0, 0.0f32);
            for t in 0..(hold / DT) as u64 {
                // (the view raised 0.3 rad over 0.5 s once it holds, before the current)
                if held_at.is_some() && t < held_at.unwrap() + 30 {
                    g.players[0].input.pitch += 0.3 / 30.0;
                }
                g.step();
                if held_at.is_none() && g.players[0].hand.shock.is_some() {
                    held_at = Some(t);
                }
                if began.is_none() && count(&g, "shock") > 0 {
                    began = Some(t);
                }
                if began.is_none() && g.zombies.len() > z {
                    let p = State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS];
                    rose = rose.max(p.y - pelvis0.y);
                }
                smoke += count(&g, "smoke");
                if died.is_none() && count(&g, "fried") > 0 {
                    died = Some(t);
                }
                g.events.clear();
            }
            g.players[0].input.grab = false;
            // (up again: its head over 1.3 m after it was down under 0.6 m, dropped from the grab)
            let (mut up_again, mut down) = (None, false);
            for t in 0..900 {
                g.step();
                if g.zombies.len() <= z {
                    break;
                }
                let y = State::read(&g.world, &g.zombies[z].body).pos[h::HEAD].y - floor.y;
                down |= y < 0.6;
                if up_again.is_none() && down && y > 1.3 {
                    up_again = Some(t as f32 * DT);
                }
            }
            let alive = g.zombies.len() > z && g.zombies[z].brain.is_some();
            let secs = |a: Option<u64>, b: Option<u64>| match (a, b) {
                (Some(a), Some(b)) => format!("{:.2} s", (b - a) as f32 * DT),
                _ => "never".into(),
            };
            println!(
                "SHOCK a zombie 5 m off, the left held {hold:.1} s (settings: {before} s held before the current, it kills {kills} s into it): held {} after the press; the current began {} after it held; it died {} after the current began; held before it, its pelvis rose at most {rose:.2} m with the view; smoke {smoke} times; alive after {alive}, down and up again {up_again:?} s after letting go",
                held_at.map_or("never".into(), |h| format!("{:.2} s", (h + 1) as f32 * DT)),
                secs(held_at, began),
                secs(began, died),
            );
            out.push((held_at, began, died, alive, up_again, rose));
        }
        let (before, kills) = {
            let (g, _) = world_of(1);
            shock_times(&g)
        };
        let near = |a: Option<u64>, b: Option<u64>, want: f32| match (a, b) {
            (Some(a), Some(b)) => ((b - a) as f32 * DT - want).abs() < 0.1,
            _ => false,
        };
        // let go before the current: no current, alive, up again
        assert!(
            out[0].1.is_none() && out[0].3 && out[0].4.is_some(),
            "{:?}",
            out[0]
        );
        // let go 2 s into it: alive
        assert!(near(out[1].0, out[1].1, before) && out[1].2.is_none() && out[1].3);
        // held on: dead the setting's seconds into the current
        assert!(near(out[2].0, out[2].1, before) && near(out[2].1, out[2].2, kills) && !out[2].3);
        assert!(
            out[2].5 > 0.3,
            "held before the current, it was not carried"
        );
        // flung before the current
        let (mut g, floor) = world_of(1);
        let z = zombie_before(&mut g, floor);
        let chest = State::read(&g.world, &g.zombies[z].body).pos[h::CHEST];
        aim(&mut g, chest);
        grab(&mut g);
        for _ in 0..30 {
            g.step();
        }
        g.players[0].input.charge = 0.0;
        g.players[0].input.throws += 1;
        g.step();
        g.step();
        let flung = State::read(&g.world, &g.zombies[z].body).vel[h::PELVIS].length();
        let still = g.players[0].hand.shock.is_none() && g.zombies[z].brain.is_some();
        println!(
            "SHOCK a zombie held 0.5 s, then a right click: flung, its pelvis at {flung:.1} m/s; no current, alive {still}"
        );
        assert!(flung > 5.0 && still);
    }

    /// D-95's addition: the current runs only through what is still joined: a zombie's arm cut
    /// off and lying beside it, and a leg the spider has lost, do not twitch and are not in the
    /// skeleton's flash; a severed part held by the grab is a thing, with no current.
    #[test]
    fn the_current_shocks_only_what_is_joined() {
        // a zombie with its left arm off, lying by it
        let (mut g, floor) = world_of(1);
        g.settings.set_for_test(crate::settings::K::ShockAfter, 0.0);
        let z = zombie_before(&mut g, floor);
        g.cut_zombie(z, h::UPPER_ARM_L).expect("an arm off");
        let piece = g.pieces.len() - 1;
        let arm = g.pieces[piece].parts[h::UPPER_ARM_L];
        let arm_objs: Vec<usize> = (0..g.objs.len())
            .filter(|&i| g.objs[i].alive && g.objs[i].body == Some(arm))
            .collect();
        for _ in 0..90 {
            g.step();
        }
        let chest = State::read(&g.world, &g.zombies[z].body).pos[h::CHEST];
        aim(&mut g, chest);
        g.events.clear();
        grab(&mut g);
        let (mut objs, mut arm_fast, mut body_fast) = (Vec::new(), 0.0f32, 0.0f32);
        for _ in 0..60 {
            g.step();
            for e in g.events.iter().filter(|e| e["k"] == "shock") {
                objs = e["objs"].as_array().cloned().unwrap_or_default();
            }
            g.events.clear();
            // (the arm made one solid body once it lies still, D-168's additions: followed)
            if let Ok(b) = g.world.body(g.follow(arm)) {
                arm_fast = arm_fast.max(Vec3::from(b.angular_velocity()).length());
            }
            let s = State::read(&g.world, &g.zombies[z].body);
            body_fast = body_fast.max(s.ang.iter().map(|a| a.length()).fold(0.0, f32::max));
        }
        let arm_flashed = objs
            .iter()
            .any(|o| arm_objs.contains(&(o.as_u64().unwrap_or(u64::MAX) as usize)));
        g.players[0].input.grab = false;
        for _ in 0..30 {
            g.step();
        }
        // the severed arm held: a thing
        let arm = g.follow(arm);
        let at = pose(&g.world, arm).expect("the arm").0;
        aim(&mut g, at);
        grab(&mut g);
        let arm_held = g.players[0].held == Some(arm) && g.players[0].hand.shock.is_none();
        // the spider with a leg off
        let (mut g, floor) = world_of(1);
        g.settings.set_for_test(crate::settings::K::ShockAfter, 0.0);
        g.spawn_spider(floor + Vec3::new(0.0, 0.0, 9.0), std::f32::consts::PI)
            .expect("a spider");
        let i = g.spiders.len() - 1;
        g.spiders[i].told = Some((Vec3::Z, 0.0));
        for _ in 0..60 {
            g.step();
        }
        // (its first leg off at the hip)
        assert!(g.sever_leg(i, 0, 0, Vec3::X, None), "no leg came off");
        let off: Vec<oxijolt::BodyId> = g.spiders[i]
            .spider
            .segments
            .iter()
            .copied()
            .filter(|&b| g.spiders[i].spider.is_off(b))
            .collect();
        for _ in 0..120 {
            g.step();
        }
        let torso = pose(&g.world, g.spiders[i].spider.torso).expect("it").0;
        aim(&mut g, torso);
        g.events.clear();
        grab(&mut g);
        let (mut leg_fast, mut legs_flashed) = (0.0f32, false);
        let off_objs: Vec<usize> = (0..g.objs.len())
            .filter(|&o| g.objs[o].alive && g.objs[o].body.is_some_and(|b| off.contains(&b)))
            .collect();
        for _ in 0..60 {
            g.step();
            for e in g.events.iter().filter(|e| e["k"] == "shock") {
                legs_flashed |= e["objs"].as_array().is_some_and(|a| {
                    a.iter()
                        .any(|o| off_objs.contains(&(o.as_u64().unwrap_or(u64::MAX) as usize)))
                });
            }
            g.events.clear();
            for &b in &off {
                if let Ok(bb) = g.world.body(b) {
                    leg_fast = leg_fast.max(Vec3::from(bb.linear_velocity()).length());
                }
            }
        }
        println!(
            "SHOCK only what is joined: a zombie with its arm off, in the current 1 s: its joined parts turned at most {body_fast:.1} rad/s, the arm lying by it {arm_fast:.2} rad/s, the arm in the skeleton's flash {arm_flashed}; the arm itself grabbed: held as a thing {arm_held}; the spider with a leg off ({} parts), the lost leg at most {leg_fast:.2} m/s, in the flash {legs_flashed}",
            off.len()
        );
        assert!(!arm_flashed && !legs_flashed && arm_held);
        assert!(arm_fast < 1.0 && body_fast > 5.0 && leg_fast < 0.5);
    }

    /// D-95's addition, one gun a player (D-174): the grab takes another player's gun, its rounds
    /// in it, as it takes hold, and leaves them their wand; you keep yours in your hand. Carrying a
    /// gun already, you keep it, and theirs is wrenched from them and falls where they are, a real
    /// body with its rounds in it.
    #[test]
    fn the_grab_takes_a_player_s_guns_not_their_wand() {
        use crate::guns::{Gun, Kind};
        let run = |mine: Option<Kind>| {
            let (mut g, floor) = world_of(2);
            put(&mut g, 1, floor + Vec3::new(0.0, 0.0, 5.0));
            g.players[1].gun = Some(Gun::full(Kind::Shotgun));
            g.give_wand(1, crate::Tool::Sword);
            // (a gun of your own, put away for your slot 1, or none)
            g.players[0].gun = mine.map(Gun::full);
            let rounds = |g: &Game, k: usize| -> u32 {
                g.players[k]
                    .carried_gun()
                    .map_or(0, |g| g.rounds() + g.spare)
            };
            let kind = |g: &Game, k: usize| g.players[k].carried_gun().map(|g| g.kind);
            let lying = |g: &Game| -> Vec<(Kind, u32, Vec3)> {
                g.guns
                    .iter()
                    .filter_map(|(o, gun)| {
                        let p = pose(&g.world, g.objs[*o].body?)?.0;
                        (p.distance(floor) < 12.0).then_some((
                            gun.kind,
                            gun.rounds() + gun.spare,
                            p,
                        ))
                    })
                    .collect()
            };
            let (mine0, theirs0, lying0) = (rounds(&g, 0), rounds(&g, 1), lying(&g).len());
            let chest = feet(&g, 1) + Vec3::Y * 1.2;
            aim(&mut g, chest);
            g.events.clear();
            g.players[0].input.grab = false;
            g.step();
            g.players[0].input.grab = true;
            let mut took = None;
            for t in 0..60u64 {
                g.step();
                if took.is_none() && count(&g, "gun_steal") + count(&g, "gun_drop") > 0 {
                    took = Some((t + 1) as f32 * DT);
                }
            }
            g.players[0].input.grab = false;
            for _ in 0..120 {
                g.step();
            }
            let fell: Vec<(Kind, u32, Vec3)> = lying(&g).into_iter().skip(lying0).collect();
            println!(
                "STEAL another player's shotgun ({theirs0} rounds) by the grab, carrying {mine:?}: taken {took:?} s after the press; you now carry {:?} ({mine0} → {} rounds), they carry {:?} ({} rounds); fallen {:?}; their wand {:?}, yours in hand {:?} (slot {})",
                kind(&g, 0),
                rounds(&g, 0),
                kind(&g, 1),
                rounds(&g, 1),
                fell.iter()
                    .map(|f| (f.0, f.1, f.2.distance(feet(&g, 1))))
                    .collect::<Vec<_>>(),
                g.players[1].wand.map(|w| w == Tool::Sword),
                g.players[0].wand.map(|w| w == Tool::Beam),
                g.players[0].slot
            );
            assert!(took.is_some() && kind(&g, 1).is_none() && rounds(&g, 1) == 0);
            match mine {
                None => {
                    assert_eq!(kind(&g, 0), Some(Kind::Shotgun));
                    assert_eq!(rounds(&g, 0), mine0 + theirs0, "rounds lost or made");
                    assert!(fell.is_empty());
                }
                Some(k) => {
                    assert_eq!(kind(&g, 0), Some(k), "you keep your own");
                    assert_eq!(rounds(&g, 0), mine0, "your rounds as they were");
                    assert_eq!(fell.len(), 1, "theirs fell");
                    assert_eq!((fell[0].0, fell[0].1), (Kind::Shotgun, theirs0));
                }
            }
            assert!(g.players[1].wand == Some(Tool::Sword), "their wand taken");
            assert!(g.players[0].wand == Some(Tool::Beam) && g.players[0].slot == 3);
        };
        run(None);
        run(Some(Kind::Rifle));
    }

    /// D-95's addition: the two times are the world's settings (D-75): set to 0.5 s and 2 s,
    /// the current starts 0.5 s after the grab takes a zombie and kills it 2 s on.
    #[test]
    fn the_grab_s_times_are_the_world_s_settings() {
        let (mut g, floor) = world_of(1);
        g.settings.set_for_test(crate::settings::K::ShockAfter, 0.5);
        g.settings.set_for_test(crate::settings::K::ShockKills, 2.0);
        let z = zombie_before(&mut g, floor);
        let chest = State::read(&g.world, &g.zombies[z].body).pos[h::CHEST];
        aim(&mut g, chest);
        g.events.clear();
        grab(&mut g);
        let (mut began, mut died) = (None, None);
        for t in 0..300u64 {
            g.step();
            if began.is_none() && count(&g, "shock") > 0 {
                began = Some(t + 1);
            }
            if died.is_none() && count(&g, "fried") > 0 {
                died = Some(t + 1);
            }
            g.events.clear();
        }
        let (b, d) = (
            began.map(|b| b as f32 * DT),
            began.zip(died).map(|(b, d)| (d - b) as f32 * DT),
        );
        println!(
            "SHOCK with the settings at 0.5 s and 2 s: the current {b:?} s after the grab took, dead {d:?} s after it"
        );
        assert!(
            b.is_some_and(|b| (b - 0.5).abs() < 0.05) && d.is_some_and(|d| (d - 2.0).abs() < 0.05)
        );
    }

    /// D-95's addition: another player in the grab is carried (their keys doing nothing), then
    /// electrocuted, dead `shock_kills` s into the current; the spider too.
    #[test]
    fn the_grab_holds_then_electrocutes_a_player_and_the_spider() {
        let (mut g, floor) = world_of(2);
        let (before, kills) = shock_times(&g);
        put(&mut g, 1, floor + Vec3::new(0.0, 0.0, 5.0));
        let chest = feet(&g, 1) + Vec3::Y * 1.2;
        aim(&mut g, chest);
        g.events.clear();
        grab(&mut g);
        let held = g.players[0].hand.shock.is_some();
        let start = feet(&g, 1);
        g.players[1].input.f = 1.0;
        let (mut began, mut died, mut carried) = (None, None, 0.0f32);
        for t in 0..((before + kills + 1.0) / DT) as u64 {
            // (turned 0.5 rad to the left over 0.5 s, before the current)
            if t < 30 {
                g.players[0].input.yaw += 0.5 / 30.0;
            }
            g.step();
            if began.is_none() && count(&g, "shock") > 0 {
                began = Some(t + 1);
            }
            g.events.clear();
            if let Some(c) = g.players[1]
                .character
                .and_then(|c| g.world.character(c).ok())
            {
                let d = (Vec3::from(c.position()) - start).with_y(0.0);
                carried = carried.max(d.length());
            }
            if died.is_none() && matches!(g.players[1].mode, Mode::Dead { .. }) {
                died = Some(t + 1);
            }
        }
        g.players[0].input.grab = false;
        let board = g.stats.board(&[]);
        let other: u32 = board.iter().map(|r| r.1.other).sum();
        // the spider, 9 m off, standing
        let (mut g, floor) = world_of(1);
        g.spawn_spider(floor + Vec3::new(0.0, 0.0, 9.0), std::f32::consts::PI)
            .expect("a spider");
        let i = g.spiders.len() - 1;
        g.spiders[i].told = Some((Vec3::Z, 0.0));
        for _ in 0..60 {
            g.step();
        }
        let torso = pose(&g.world, g.spiders[i].spider.torso).expect("it").0;
        aim(&mut g, torso);
        grab(&mut g);
        let spider_held = g.players[0].hand.shock.is_some();
        let mut spider_died = None;
        let kills_spider = g.settings.get(crate::settings::K::ShockKillsSpider);
        for t in 0..((before + kills_spider + 1.0) / DT) as u64 {
            g.step();
            if spider_died.is_none() && g.spiders[i].dead.is_some() {
                spider_died = Some((t + 1) as f32 * DT);
            }
        }
        let secs = |a: Option<u64>| a.map(|a| a as f32 * DT);
        println!(
            "SHOCK a player 5 m off, walking ahead: held {held}, carried {carried:.2} m as the view turned 0.5 rad; the current {:?} s after the grab took, dead {:?} s after it ({other} death under other); the spider 9 m off: held {spider_held}, dead {spider_died:?} s after the grab took",
            secs(began),
            began.zip(died).map(|(b, d)| (d - b) as f32 * DT)
        );
        assert!(held && spider_held && other == 1);
        assert!(secs(began).is_some_and(|b| (b - before).abs() < 0.1));
        assert!(
            began
                .zip(died)
                .is_some_and(|(b, d)| ((d - b) as f32 * DT - kills).abs() < 0.1)
        );
        assert!(spider_died.is_some_and(|d| (d - before - kills_spider).abs() < 0.15));
        assert!(carried > 1.0, "not carried");
    }
}
