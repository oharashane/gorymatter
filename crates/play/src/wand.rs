//! The gravity wand's two buttons (D-79; the owner: "thinking about gravity wand, i think left
//! click should be rope style, and items can move, and can't pick up heavy stuff. but right
//! click should be a charged rigid beam, that keeps items in place/frozen (fixed to your pov,
//! so the crate side facing you stays facing you after you turn) and can lift and pull heavy
//! stuff and lift you off the ground, but is rigid").
//!
//! - **Left, the rope.** A press latches a rope from your hand to the exact point it meets.
//!   On the world it is D-58's line, as the left button took it before (a rope that pulls
//!   only taut and wraps round corners, stiff while reeled out on a straight line). On a thing the
//!   wand can lift (up to its 1,500 kg) the thing hangs on it, swings and turns about that
//!   point, pulled only while the rope is taut, you the anchor. On a thing it cannot lift the
//!   taut rope pulls on both of you by your masses: you are pulled to it, or dragged after it
//!   (D-56). The wheel reels it; letting go drops it.
//! - **Right, the rigid beam.** Held, it charges `CHARGE` s, then locks on what you look at.
//!   A thing the wand can lift is frozen in your view: where it is and how it is turned, fixed
//!   to you (the face toward you stays toward you as you turn), the wheel nearer or farther,
//!   up to the wand's strength. A thing it cannot lift is held at its point as D-62 holds it:
//!   lifted up to the wand's strength, pulled toward you or pushed away (the wheel) while you
//!   stand your ground, dragging you when it runs off; it turns about that point as its weight
//!   and the ground turn it (not frozen: see `hold_rigid`). The world takes D-50's rod, which
//!   pushes as well as pulls (the ground boost). Letting go ends it.
//!   A left click (the page sends it as a throw) while it holds a thing flings it, as hard as
//!   the old click and harder the longer it has held it; G puts a held light thing away.

use crate::settings::K;
use crate::{
    BEAM_FASTEST, BEAM_GAIN, BEAM_MOST, DT, FLING, FLING_MOST, GRAVITY, Game, MotionType,
    PLAYER_MASS, grapple, pose,
};
use glam::{Quat, Vec3};
use oxijolt::{BodyId, RayCast, RayCastHit};
use serde_json::json;

/// The rigid beam charges this long before it locks (s).
pub const CHARGE: f32 = 0.4;
/// It turns a thing toward how it was against your view at this rate (per second of the
/// angle).
pub const TURN_GAIN: f32 = 8.0;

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

    /// Player `k`'s gravity wand this tick (D-79), the eye at `eye` looking along `look`,
    /// `pressed` whether the left button went down this tick.
    pub(crate) fn wand(&mut self, k: usize, eye: Vec3, look: Vec3, pressed: bool) {
        let input = self.players[k].input;
        // G: what the rigid beam holds, put away
        if input.stows != self.players[k].stows {
            self.players[k].stows = input.stows;
            if self.players[k].rigid {
                self.stow(k);
                self.players[k].rigid = self.players[k].held.is_some();
            }
        }
        // right: the rigid beam, charged, then locked
        if !input.beam {
            let p = &mut self.players[k];
            if p.rigid {
                p.held = None;
                p.grip = None;
                p.rigid = false;
            }
            p.beam_from = None;
        } else {
            let from = *self.players[k].beam_from.get_or_insert(self.tick);
            let p = &self.players[k];
            if self.tick == from + (CHARGE / DT).round() as u64
                && p.held.is_none()
                && p.grip.is_none()
                && p.line.is_none()
            {
                self.lock(k, eye, look);
            }
        }
        // a throw (the other button clicked) while the rigid beam or the rope holds a thing:
        // the fling (the owner: "right click should still fling as a release after a left click
        // hold, vice versa could work too")
        let throw = input.throws != self.players[k].thrown;
        self.players[k].thrown = input.throws;
        if throw && self.players[k].rigid {
            self.fling_held(k, look);
            return;
        }
        if throw && let Some(on) = self.players[k].line.and_then(|l| l.on) {
            self.players[k].line = None;
            self.players[k].latched = true;
            self.fling(on.body, look);
            return;
        }
        // left: the rope (a press, not the button held; a full hand takes none)
        if input.grab
            && pressed
            && !self.players[k].rigid
            && self.players[k].line.is_none()
            && !self.players[k].latched
        {
            self.rope(k, eye, look);
        }
        if !input.grab {
            self.players[k].latched = false;
        }
        // the rigid beam's hold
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

    /// A left press: a rope to what the look meets (D-79).
    fn rope(&mut self, k: usize, eye: Vec3, look: Vec3) {
        let line = match self.aimed(k, eye, look) {
            Aimed::Thing(body, at, _) => {
                let Some((pos, rot)) = pose(&self.world, body) else {
                    return;
                };
                let mass = self.lift_mass(body);
                let com = self
                    .vehs
                    .iter()
                    .find(|v| v.built.chassis == body)
                    .map_or(Vec3::ZERO, |v| Vec3::from(v.file.chassis.centre_of_mass));
                let mut line = grapple::Line::new(eye, at, self.settings.get(K::BeamReach));
                line.kind = grapple::Kind::Rope;
                line.on = Some(grapple::On {
                    body,
                    local: rot.inverse() * (at - pos),
                    com,
                    mass,
                    yours: if mass > BEAM_MOST {
                        mass / (mass + PLAYER_MASS)
                    } else {
                        0.0
                    },
                });
                Some(line)
            }
            // (the world: the line the left button took before, D-58's, the rope that goes stiff
            // reeled out unless `PLAY_LINE` says otherwise; the rod is the right button's)
            Aimed::World(hit, at) => {
                let kind = match self.line_kind {
                    grapple::Kind::Rod => grapple::Kind::Rope,
                    kind => kind,
                };
                self.line_to(&hit, eye, at, look, kind)
            }
            Aimed::Beam(..) | Aimed::Nothing => None,
        };
        if let Some(line) = line {
            self.players[k].line = Some(line);
            let id = self.players[k].id;
            self.event("grapple", line.at, json!({"by": id}));
        }
    }

    /// The rigid beam, charged: it locks on what the look meets (D-79).
    fn lock(&mut self, k: usize, eye: Vec3, look: Vec3) {
        let (yaw, pitch) = (
            self.players[k].input.yaw,
            self.players[k].input.pitch.clamp(-1.5, 1.5),
        );
        match self.aimed(k, eye, look) {
            Aimed::Thing(body, at, d) => {
                self.hold_at(k, body, at, d);
                if let Some((_, rot)) = pose(&self.world, body) {
                    self.players[k].turn = view(yaw, pitch).inverse() * rot;
                }
                self.players[k].rigid = true;
            }
            Aimed::Beam(car, at, d) => {
                self.grab_beam(k, car, at, d);
                self.players[k].rigid = self.players[k].grip.is_some();
            }
            Aimed::World(hit, at) => {
                if let Some(line) = self.line_to(&hit, eye, at, look, grapple::Kind::Rod) {
                    self.players[k].line = Some(line);
                    let id = self.players[k].id;
                    self.event("grapple", line.at, json!({"by": id}));
                }
            }
            Aimed::Nothing => {}
        }
    }

    /// The rigid beam's hold on `held` this tick (D-79): a thing the wand can lift frozen in
    /// your view, where it is and how it is turned; one it cannot held at its point as D-62
    /// holds it (lifted, pulled and pushed as far as the wand's strength goes), turning about
    /// that point as its weight and the ground turn it.
    fn hold_rigid(&mut self, k: usize, held: BodyId, eye: Vec3, look: Vec3) {
        let Some((pos, rot)) = pose(&self.world, held) else {
            self.players[k].held = None;
            self.players[k].rigid = false;
            return;
        };
        let (reach, force) = (self.settings.get(K::BeamReach), self.settings.beam_force());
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

    /// A throw while the rigid beam holds: what it holds flung along `look` (D-79), as the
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
    }

    /// What the rope holds flung along `look` at a click (D-79): the old click's fling.
    fn fling(&mut self, body: BodyId, look: Vec3) {
        let c = 0.0;
        self.fling_by(body, look, c);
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

/// The two buttons in the game (D-79), measured.
#[cfg(test)]
mod tests {
    use crate::{Game, HEIGHT, Tool, pose, v3};
    use glam::{Quat, Vec3};
    use lab::motion::repo_root;
    use lab::world::DT;
    use std::sync::mpsc;

    /// A game with one player on foot, the gravity wand out, at the open spot south of the car
    /// lot: the game and the floor there.
    fn world() -> (Game, Vec3) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        std::mem::forget(_rx);
        g.join(tx);
        g.players[0].wand = Some(Tool::Beam);
        g.players[0].slot = 3;
        let spot = Vec3::new(-15.0, 0.0, 10.0);
        let floor = spot.with_y(g.floor_at(spot.x, spot.z, 2.0));
        put(&mut g, floor);
        (g, floor)
    }

    fn put(g: &mut Game, feet: Vec3) {
        let cid = g.players[0].character.expect("a character");
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(feet + Vec3::Y * 0.05))
            .unwrap();
        g.players[0].vel = Vec3::ZERO;
        for _ in 0..30 {
            g.step();
        }
    }

    fn feet(g: &Game) -> Vec3 {
        g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .expect("on foot")
    }

    fn aim(g: &mut Game, at: Vec3) {
        let d = at - (feet(g) + Vec3::Y * (HEIGHT - 0.18));
        g.players[0].input.yaw = (-d.x).atan2(-d.z);
        g.players[0].input.pitch = d.y.atan2(d.with_y(0.0).length());
    }

    /// A crate set on the floor `at`: its body.
    fn crate_at(g: &mut Game, at: Vec3) -> oxijolt::BodyId {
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

    /// The left button pressed looking at `at`: the rope's line.
    fn rope_at(g: &mut Game, at: Vec3) -> Option<crate::grapple::Line> {
        g.players[0].input.grab = false;
        g.step();
        aim(g, at);
        g.players[0].input.grab = true;
        g.step();
        g.players[0].line
    }

    /// The right button held looking at `at` until the rigid beam locks: what it holds.
    fn beam_at(g: &mut Game, at: Vec3) -> Option<oxijolt::BodyId> {
        g.players[0].input.beam = false;
        g.step();
        aim(g, at);
        g.players[0].input.beam = true;
        for _ in 0..((super::CHARGE / DT).round() as usize + 2) {
            g.step();
        }
        g.players[0].held
    }

    #[test]
    fn the_rope_hangs_a_crate_and_drags_you_to_a_truck() {
        // a crate 6 m off on the floor: the rope, 8 notches in
        let (mut g, floor) = world();
        let body = crate_at(&mut g, floor + Vec3::new(0.0, 0.0, 6.0));
        let (c0, _) = pose(&g.world, body).expect("it");
        let line = rope_at(&mut g, c0 + Vec3::Y * 0.3);
        assert!(line.and_then(|l| l.on).is_some(), "no rope on the crate");
        let (mut spin, mut top) = (0.0f32, 0.0f32);
        for t in 0..240 {
            if t < 32 && t % 4 == 0 {
                g.players[0].input.reel = -1.0;
            }
            g.step();
            let b = g.world.body(body).expect("it");
            spin = spin.max(Vec3::from(b.angular_velocity()).length().to_degrees());
            top = top.max(Vec3::from(b.position()).y - floor.y);
        }
        let (c, _) = pose(&g.world, body).expect("it");
        let hand = feet(&g) + Vec3::Y * (HEIGHT - 0.18);
        let held = g.players[0].line.is_some();
        // the rope's fling, a right click (the page sends it as a throw)
        aim(&mut g, c + Vec3::new(0.0, 2.0, 6.0));
        g.players[0].input.throws += 1;
        g.step();
        g.step();
        let flung = g
            .world
            .body(body)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        eprintln!(
            "WAND rope on a crate 6 m off, 8 notches in, 4 s: it rose at most {top:.2} m, hangs {:.2} m from your hand ({:.2} under it), turning at most {spin:.0} degrees a second; still held {held}; a right click flung it at {flung:.1} m/s",
            c.distance(hand),
            hand.y - c.y
        );
        assert!(held && top > 0.5, "the crate did not come up on the rope");
    }

    #[test]
    fn the_rigid_beam_keeps_a_crate_s_face_to_you() {
        let (mut g, floor) = world();
        let body = crate_at(&mut g, floor + Vec3::new(0.0, 0.0, 5.0));
        let (c0, r0) = pose(&g.world, body).expect("it");
        let held = beam_at(&mut g, c0 + Vec3::Y * 0.2);
        assert_eq!(held, Some(body), "the beam did not lock on the crate");
        let yaw0 = g.players[0].input.yaw;
        // turn a quarter round over 1 s, then hold 1 s
        for t in 0..120 {
            if t < 60 {
                g.players[0].input.yaw += std::f32::consts::FRAC_PI_2 / 60.0;
            }
            g.step();
        }
        let (c, r) = pose(&g.world, body).expect("it");
        let turned = (r * r0.inverse()).to_axis_angle();
        let eye = feet(&g) + Vec3::Y * (HEIGHT - 0.18);
        let yaw = g.players[0].input.yaw - yaw0;
        let want = Quat::from_rotation_y(yaw);
        let off = (r * (want * r0).inverse()).to_axis_angle().1.to_degrees();
        let off = if off > 180.0 { 360.0 - off } else { off };
        // the beam's fling, a left click (the page sends it as a throw)
        g.players[0].input.throws += 1;
        g.players[0].input.charge = 0.0;
        g.step();
        g.step();
        let flung = g
            .world
            .body(body)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        eprintln!(
            "WAND rigid beam on a crate 5 m off, the view turned {:.0} degrees: the crate turned {:.0} degrees, {off:.1} from turning with you; {:.2} m from your eye; a left click flung it at {flung:.1} m/s",
            yaw.to_degrees(),
            turned.1.to_degrees(),
            c.distance(eye)
        );
        assert!(off < 10.0, "the crate did not turn with you");
    }
}
