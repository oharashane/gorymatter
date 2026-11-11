//! The zombie sources' manhole covers (D-140's addition; the owner, 2026-11-10: "also i think
//! pressing e on a spawner should close the manhole cover (or reopen it off already closed)").
//!
//! A source is an open manhole, glowing green (D-24), where a zombie climbs out while the horde is
//! short (`Game::rise`). Each has its cover: a cast-iron lid (`LID_MASS`, `LID`), a body, hung on a
//! hinge at the hole's rim along the road, its axis level, whose motor swings it over (`SWING_*`).
//! The page draws the hole's iron ring and its glow (the welcome's `shut`, and each `cover`
//! event): shut, the glow, its shaft of light and its spores are gone, and its hum.
//! Open, it lies flipped on the road beside the hole; E looking at it swings it shut over the
//! hole, E again swings it open. While it is shut no zombie climbs out there. Nothing but E moves
//! its motor: a zombie can stand or fall on it and it stays as it is, held by its hinge's stops.
//! The covers are made at the first step after everything else, so no body before them moves.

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

/// A source's cover as hung.
pub(crate) struct Cover {
    pub(crate) at: Vec3,
    pub(crate) body: BodyId,
    pub(crate) obj: usize,
    pub(crate) hinge: ConstraintId<HingeConstraint>,
    pub(crate) shut: bool,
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
        let (hinge, body, at) = (c.hinge, c.body, c.at);
        if let Ok(mut h) = self.world.constraint_mut(hinge) {
            let _ = h.set_target_angular_velocity(if shut { -SWING_SPEED } else { SWING_SPEED });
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

    /// For a scene or a picture: `PLAY_COVER_DEMO=i` swings source `i`'s cover shut
    /// `PLAY_COVER_DEMO_AT` s in (10), as E would.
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
            println!("play: the cover demo: source {i}'s cover swung shut");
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
