//! The zombie sources' manhole covers (D-140's addition; the owner, 2026-11-10: "also i think
//! pressing e on a spawner should close the manhole cover (or reopen it off already closed)").
//!
//! A source is an open manhole, glowing green (D-24), where a zombie climbs out while the horde is
//! short (`Game::rise`). Each has its cover: a cast-iron lid (`LID_MASS`, `LID`), a body, hung on a
//! hinge at the hole's rim along the road, its axis level, whose motor swings it over (`SWING_*`).
//! The page draws the hole's iron ring and its glow (the welcome's `shut`, and each `cover`
//! event): shut, the glow, its shaft of light and its spores are gone, and its hum.
//! Open, it lies flipped on the road beside the hole; E looking at it swings it shut over the
//! hole, E again swings it open. While it is shut no zombie climbs out there. Swung to either
//! stop, its motor lets go and it lies there by its own weight: a zombie can stand or fall on it
//! and it stays as it is.
//!
//! It stays shut a while only (D-140's second addition; the owner, 2026-11-11: "lets say that
//! closing the manhole lid only last 5-10 minutes (maybe randomly in between), and the zombies can
//! reopen it themselves"): `REOPEN` after it was shut, a time drawn between its two ends, a zombie
//! comes up under it and pushes (`PUSH`, upward on its underside near its free edge, against its
//! weight and whatever stands on it) until it swings up past `PUSHED_OPEN`, and it is open again:
//! the motor swings it the rest of the way, and the one that pushed climbs out there as it comes
//! down open on the road (`CLIMB_AFTER`), while the horde is short (`Game::rise`, from that source on, nobody within its reach). Nothing of
//! the zombie under the road is a body; its push on the lid is a force on the lid's body.
//! The covers are made at the first step after the lowrider (`Game::make_covers`).

use super::*;
use oxijolt::{ConstraintId, HingeConstraint, HingeConstraintSettings, MotorSettings, MotorState};

/// A cover: its radius and half its thickness (m: a cast-iron disc 0.86 m across, 4 cm thick,
/// drawn and felt as one) and its mass (kg, cast iron of that size), the motor that swings it
/// (N·m, rad/s).
const LID: [f32; 2] = [0.43, 0.02];
const LID_MASS: f32 = 60.0;
const SWING_TORQUE: f32 = 900.0;
const SWING_SPEED: f32 = 2.0;
/// The stop it swings shut against: a hair short of a half turn (rad; at a half turn the hinge's
/// angle wraps round from -180° to 180°, and its stop with it).
const SHUT: f32 = std::f32::consts::PI - 0.01;
/// How long a cover stays shut before a zombie pushes it open from under it: between these
/// (seconds), drawn for each shutting from where and when it was shut.
pub(crate) const REOPEN: [f32; 2] = [300.0, 600.0];
/// The zombie's push up on the lid's underside (N: a person's push overhead with both arms, more
/// than the lid's weight on its hinge, less than its weight and a grown man's standing on it, so
/// one standing on the lid holds it shut), and how far from the hinge's line it pushes (m, near
/// the free edge of a lid 0.86 m across); the lid counts as open again once it has swung
/// up to this from shut (degrees from open: 180 shut).
const PUSH: f32 = 500.0;
const PUSH_ARM: f32 = 0.75;
const PUSHED_OPEN: f32 = 120.0;
/// How long after it is pushed open the one that pushed climbs out (s: the lid lies open on the
/// road by then, `tests::north::a_zombie_pushes_a_shut_manhole_open_after_its_time`).
const CLIMB_AFTER: f32 = 1.2;
/// Within this of a stop (degrees) its motor lets go and it lies on the stop by its weight.
const AT_STOP: f32 = 1.5;

/// A source's cover as hung.
pub(crate) struct Cover {
    pub(crate) at: Vec3,
    pub(crate) body: BodyId,
    pub(crate) obj: usize,
    pub(crate) hinge: ConstraintId<HingeConstraint>,
    pub(crate) shut: bool,
    /// Where its hinge's axis runs through.
    pub(crate) hinge_at: Vec3,
    /// When (the tick) a zombie starts pushing it open from under it, while it is shut; and
    /// whether one is pushing.
    pub(crate) reopen_at: Option<u64>,
    pub(crate) pushing: bool,
}

/// A fraction in [0, 1) drawn from `a` and `b` (splitmix64), for a reopening's time: nothing of
/// the game's own random numbers is drawn, so nothing else changes with a cover shut.
fn draw(a: u64, b: u64) -> f32 {
    let mut z = a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

impl Game {
    /// Each source's cover, hung open beside its hole (see the module's note).
    pub(crate) fn make_covers(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        for k in 0..self.sources.len() {
            let at = self.sources[k];
            let along = self.source_ways.get(k).copied().unwrap_or(Vec3::Z);
            let side = along.cross(Vec3::Y).normalize();
            let y = self.floor_at(at.x, at.z, 1.0);
            // the hinge on the rim, its axis along the road; open, the lid flipped over it onto
            // the road beyond
            let hinge_at = at.with_y(y + LID[1]) + side * LID[0];
            let open_at = hinge_at + side * LID[0];
            let flip = Quat::from_axis_angle(along, std::f32::consts::PI);
            let body = self.world.create_body(
                &Shape::new_cylinder_with_convex_radius(LID[1], LID[0], 0.01)?,
                &BodySettings::new_dynamic()
                    .position(v3(open_at + Vec3::Y * 0.002))
                    .rotation(flip.into())
                    .mass(LID_MASS)
                    .friction(0.6),
            )?;
            let vis = vec![Vis {
                kind: "cyl",
                dims: [LID[1], LID[0], 0.0],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"s": "metal"}),
            }];
            let obj = self.add_obj(Some(body), None, vis);
            self.objs[obj].mat = "metal";
            // (its angle 0 open, as made; shut, a half turn back over the hole)
            let normal = side.cross(along).normalize();
            let hinge = self.world.create_constraint(
                self.ground,
                body,
                &HingeConstraintSettings::new(v3(hinge_at), along.into(), normal.into())
                    .limits(-SHUT, 0.0),
            )?;
            if let Ok(mut h) = self.world.constraint_mut(hinge) {
                let _ = h.set_motor_settings(
                    MotorSettings::default().torque_limits(-SWING_TORQUE, SWING_TORQUE),
                );
                let _ = h.set_target_angular_velocity(SWING_SPEED);
                h.set_motor_state(MotorState::Velocity);
            }
            self.covers.push(Cover {
                at,
                body,
                obj,
                hinge,
                shut: false,
                hinge_at,
                reopen_at: None,
                pushing: false,
            });
        }
        Ok(())
    }

    /// E looking at source `i`'s cover (`usable`): it swings shut if it was open, open if shut.
    pub(crate) fn cover_use(&mut self, k: usize, i: usize) {
        let shut = !self.covers.get(i).is_some_and(|c| c.shut);
        self.set_cover(i, shut);
        println!(
            "play: player {} {} the manhole at source {i}",
            self.players[k].id,
            if shut { "shut" } else { "opened" }
        );
    }

    /// Source `i`'s cover swung shut or open by its motor.
    pub(crate) fn set_cover(&mut self, i: usize, shut: bool) {
        let Some(c) = self.covers.get_mut(i) else {
            return;
        };
        c.shut = shut;
        c.pushing = false;
        // (shut, a zombie comes to push it open between `REOPEN`'s ends from now)
        let tick = self.tick;
        c.reopen_at = shut.then(|| {
            let f = draw(tick, i as u64 + 1);
            tick + ((REOPEN[0] + (REOPEN[1] - REOPEN[0]) * f) / DT) as u64
        });
        let (hinge, body, at) = (c.hinge, c.body, c.at);
        if let Ok(mut h) = self.world.constraint_mut(hinge) {
            let _ = h.set_target_angular_velocity(if shut { -SWING_SPEED } else { SWING_SPEED });
            h.set_motor_state(MotorState::Velocity);
        }
        if let Ok(mut b) = self.world.body_mut(body) {
            b.activate();
        }
        self.event(
            "cover",
            at + Vec3::Y * 0.2,
            json!({"shut": shut, "source": i}),
        );
    }

    /// How far source `i`'s cover stands from open (degrees: 0 open, 180 shut over the hole).
    pub(crate) fn cover_angle(&self, i: usize) -> Option<f32> {
        let c = self.covers.get(i)?;
        self.world.constraint(c.hinge).ok().map(|h| {
            // (past the stop, over a half turn: read on round)
            let a = -h.current_angle().to_degrees();
            if a < -90.0 { a + 360.0 } else { a }
        })
    }

    /// Whether source `k`'s hole is covered: its lid told shut and lying over it.
    pub(crate) fn source_covered(&self, k: usize) -> bool {
        self.covers.get(k).is_some_and(|c| c.shut) && self.cover_angle(k).is_some_and(|a| a > 150.0)
    }

    /// Each step, before the world's: each cover swung to a stop lets its motor go; one shut past
    /// its time is pushed open from under it, and once it is up past `PUSHED_OPEN` it is open
    /// again and its motor swings it over (see the module's note).
    pub(crate) fn covers_tick(&mut self) {
        for i in 0..self.covers.len() {
            let Some(a) = self.cover_angle(i) else {
                continue;
            };
            let c = &self.covers[i];
            let (body, hinge, hinge_at, shut) = (c.body, c.hinge, c.hinge_at, c.shut);
            let due = shut && c.reopen_at.is_some_and(|t| self.tick >= t);
            if due && !c.pushing {
                self.covers[i].pushing = true;
                println!("play: a zombie pushes at the manhole at source {i} from under it");
            }
            if self.covers[i].pushing {
                if a < PUSHED_OPEN {
                    self.set_cover(i, false);
                    println!("play: a zombie pushed the manhole at source {i} open");
                    // (the one that pushed climbs out there next, as the lid comes down open on
                    // the road, while the horde is short)
                    self.next_source = i;
                    self.rise_at = self.tick + (CLIMB_AFTER / DT) as u64;
                    continue;
                }
                // up on its underside near the free edge, as it lies now
                let Some((p, _)) = pose(&self.world, body) else {
                    continue;
                };
                let out = (p - hinge_at).normalize_or_zero();
                let at = hinge_at + out * PUSH_ARM;
                if let Ok(mut h) = self.world.constraint_mut(hinge) {
                    h.set_motor_state(MotorState::Off);
                }
                if let Ok(mut b) = self.world.body_mut(body) {
                    b.activate();
                    let _ = b.add_force_at_point((Vec3::Y * PUSH).into(), v3(at));
                }
                continue;
            }
            // (at its stop: lying there by its weight)
            let at_stop = if shut {
                a > 180.0 - AT_STOP - 0.6
            } else {
                a < AT_STOP
            };
            if at_stop && let Ok(mut h) = self.world.constraint_mut(hinge) {
                h.set_motor_state(MotorState::Off);
            }
        }
    }

    /// For a scene or a picture: `PLAY_COVER_DEMO=i` swings source `i`'s cover shut
    /// `PLAY_COVER_DEMO_AT` s in (10), as E would; `PLAY_COVER_DEMO_PUSH` s after (for a picture
    /// only; else between `REOPEN`'s ends) a zombie pushes it open, the horde one more wanted so
    /// that it climbs out.
    pub(crate) fn cover_demo(&mut self) {
        let Some(i) = std::env::var("PLAY_COVER_DEMO")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
        else {
            return;
        };
        let at = std::env::var("PLAY_COVER_DEMO_AT")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(10.0);
        if self.tick == (at / DT) as u64 {
            self.set_cover(i, true);
            if let Some(after) = std::env::var("PLAY_COVER_DEMO_PUSH")
                .ok()
                .and_then(|v| v.parse::<f32>().ok())
                && let Some(c) = self.covers.get_mut(i)
            {
                c.reopen_at = Some(self.tick + (after / DT) as u64);
            }
            println!("play: the cover demo: source {i}'s cover swung shut");
        }
        // (as it is pushed, one more wanted in the horde, so the one that pushes climbs out)
        if let Some(after) = std::env::var("PLAY_COVER_DEMO_PUSH")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            && self.tick == ((at + after) / DT) as u64
        {
            self.horde += 1;
        }
    }

    /// For the page's glow: on the cover looked at, its middle.
    pub(crate) fn cover_glow(&self, i: usize) -> Value {
        self.covers.get(i).map_or(
            Value::Null,
            |c| json!({"k": "part", "obj": c.obj, "at": [0.0, LID[1], 0.0]}),
        )
    }
}
