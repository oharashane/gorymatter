//! A push on a body of Jolt's world that Jolt may refuse (D-71; D-70 met it from a rifle's
//! side). Oxijolt refuses an impulse at a point that would change a body's spin by more than
//! twice Jolt's fastest about its lightest axis, and changes nothing: a rifle round left a 5 kg
//! plate unmoved, and a beam car's pushes on a zombie's legs were dropped. Then the push goes
//! whole to the body's middle and as much of its turn as Jolt takes, halved until it does: Jolt
//! holds a body's spin to its fastest anyway, and its momentum is all there.

use glam::Vec3;
use oxijolt::{BodyId, PhysicsWorld, RVec3};

/// How a push went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pushed {
    /// At its point, as given.
    Whole,
    /// At the body's middle, with as much of its turn as Jolt took.
    Split,
    /// Not at all (no body that moves, or more than Jolt takes even at its middle).
    Lost,
}

/// `body` pushed with `impulse` (N·s) at `at`; as much as Jolt takes (see the module).
pub fn push_at(world: &mut PhysicsWorld, body: BodyId, impulse: Vec3, at: Vec3) -> Pushed {
    let Some(c) = world.body(body).ok().map(|b| Vec3::from(b.position())) else {
        return Pushed::Lost;
    };
    let Ok(mut b) = world.body_mut(body) else {
        return Pushed::Lost;
    };
    if b.add_impulse_at_point(impulse.into(), RVec3::new(at.x, at.y, at.z))
        .is_ok()
    {
        return Pushed::Whole;
    }
    drop(b);
    push_turning(world, body, impulse, (at - c).cross(impulse))
}

/// `body` pushed with `impulse` (N·s) at its middle and turned by `turn` (N·m·s about its
/// middle), as much of the turn as Jolt takes, halved until it does.
pub fn push_turning(world: &mut PhysicsWorld, body: BodyId, impulse: Vec3, turn: Vec3) -> Pushed {
    let Ok(mut b) = world.body_mut(body) else {
        return Pushed::Lost;
    };
    if b.add_impulse(impulse.into()).is_err() {
        return Pushed::Lost;
    }
    let mut turn = turn;
    for _ in 0..16 {
        if turn.length_squared() < 1e-12 || b.add_angular_impulse(turn.into()).is_ok() {
            break;
        }
        turn *= 0.5;
    }
    Pushed::Split
}
