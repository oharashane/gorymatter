//! Standing on what moves (D-111; the owner: "school bus (slow, other players can get in and
//! ride in the back, like actually walk around while moving ...)"). A walker stood on a vehicle's
//! body (the bus's floor, a truck's bed, a car's roof) is carried by it: its velocity at the point
//! under their feet, its turn included, is theirs, and they walk against it as on the ground. The
//! floor's pull on their feet is footing, not a weld: it changes how they move by at most
//! `footing` m/s² (a world setting, `K::Footing`). A bus braking or turning harder than that leaves
//! them behind its floor, so a hard stop throws them forward and a sharp turn sways them to the
//! outside, until their feet catch up or something of the bus stops them; their own walk works
//! against it as a step to keep their feet does. Off a moving floor (a jump, a step out of the
//! door at speed) they keep what it gave them, and the ground takes it off at the same footing.
//!
//! Jolt's character takes the velocity it is given and meets moving bodies by their velocity, so
//! a rider carried at the floor's own velocity is not stopped by the seats and walls riding with
//! it. The floor's velocity is read once a tick before the world steps, and the bus's changes
//! during the step: in a steady turn a rider carried at the velocity read would fall behind the
//! floor by its acceleration times the tick each tick (0.67 m in 10 s at 4 m/s²), so the carry
//! leads by the floor's own acceleration over the last tick, as far as footing reaches.

use super::*;

/// The most the floor's pull on your feet changes how you move, m/s² (0.3 g): the bus pulling
/// away, braking and turning gently carries you exactly; braking or turning harder leaves you
/// behind it.
pub(crate) const FOOTING: f32 = 3.0;

/// What someone stands on that moves: a vehicle's body, or another player (D-170: you can stand on
/// someone's head).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Under {
    Body(BodyId),
    Player(CharacterId),
}

/// A body someone stands on, as it moved at a tick: its centre of mass, its turn, its velocity
/// and its spin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Floor {
    pub(crate) on: Under,
    pub(crate) com: Vec3,
    pub(crate) rot: Quat,
    pub(crate) vel: Vec3,
    pub(crate) spin: Vec3,
}

impl Floor {
    /// The velocity of its point at `p` (m/s).
    pub(crate) fn at(&self, p: Vec3) -> Vec3 {
        self.vel + self.spin.cross(p - self.com)
    }
}

/// What carries a walker this tick (`carry`): the velocity of the floor under their feet (m/s,
/// all three ways; none off a vehicle), and their carried velocity, along the ground: `was`
/// moved toward the floor's (led by its acceleration since `last`, as far as `footing` reaches)
/// by at most `footing` × `dt`.
pub(crate) fn carry(
    was: Vec3,
    last: Option<Floor>,
    now: Option<Floor>,
    feet: Vec3,
    footing: f32,
    dt: f32,
) -> (Vec3, Vec3) {
    let floor = now.map_or(Vec3::ZERO, |f| f.at(feet));
    // (the floor's acceleration at the point under the feet: that point a tick ago, carried back
    // by the floor's own motion, against where it is now)
    let accel = match (last, now) {
        (Some(o), Some(n)) if o.on == n.on => {
            let then = o.com + o.rot * (n.rot.inverse() * (feet - n.com));
            (floor - o.at(then)) / dt
        }
        _ => Vec3::ZERO,
    };
    let want = (floor + accel.clamp_length_max(footing) * dt).with_y(0.0);
    let was = was.with_y(0.0);
    (floor, was + (want - was).clamp_length_max(footing * dt))
}

impl Game {
    /// The Jolt vehicle (its slot) whose chassis or panel still on it `b` is.
    pub(crate) fn vehicle_of(&self, b: BodyId) -> Option<usize> {
        self.vehs.iter().position(|v| {
            v.built.chassis == b
                || v.built
                    .panels
                    .iter()
                    .any(|p| p.body == b && p.weld.is_some())
        })
    }

    /// The vehicle body `b` as someone standing on it sees it move: its chassis or a panel still
    /// on it (the floor riders stand on is a panel); none for anything else.
    pub(crate) fn floor_of(&self, b: BodyId) -> Option<Floor> {
        if !self.vehicle_body(b) {
            return None;
        }
        let body = self.world.body(b).ok()?;
        let (at, rot) = (Vec3::from(body.position()), Quat::from(body.rotation()));
        // (a chassis's centre of mass is moved from its box's middle; a panel's is its middle)
        let moved = self
            .vehs
            .iter()
            .find(|v| v.built.chassis == b)
            .map_or(Vec3::ZERO, |v| Vec3::from(v.file.chassis.centre_of_mass));
        Some(Floor {
            on: Under::Body(b),
            com: at + rot * moved,
            rot,
            vel: Vec3::from(body.linear_velocity()),
            spin: Vec3::from(body.angular_velocity()),
        })
    }

    /// The player under character `c`'s feet, if it stands on someone's head (D-170), as a floor:
    /// where they stand, how they really moved along the ground last tick, and how they rise by
    /// their own legs (a jump under you lifts you).
    pub(crate) fn head_under(&self, c: &oxijolt::CharacterRef<'_>) -> Option<Floor> {
        let under = c
            .active_contacts()
            .into_iter()
            .filter(|t| t.had_collision && !t.was_discarded)
            .filter(|t| t.contact_normal.y > collide::ON_TOP)
            .filter_map(|t| t.character.map(|o| (o, t.contact_normal.y)))
            .fold(
                None,
                |best: Option<(CharacterId, f32)>, (o, up)| match best {
                    Some((_, b)) if b >= up => best,
                    _ => Some((o, up)),
                },
            )?
            .0;
        let j = self
            .players
            .iter()
            .position(|p| p.character == Some(under))?;
        let at = Vec3::from(self.world.character(under).ok()?.position());
        Some(Floor {
            on: Under::Player(under),
            com: at,
            rot: Quat::IDENTITY,
            vel: self.players[j].went.with_y(self.players[j].vel.y),
            spin: Vec3::ZERO,
        })
    }

    /// What player `k` stands on that moves, if they stand on a vehicle: on it, or pressed by it
    /// against a seat or a wall (Jolt's steep ground, which holds nobody up but is the bus's all
    /// the same), or on another player's head (D-170); and whether they stand on ground they could
    /// walk on.
    pub(crate) fn ridden(&self, k: usize) -> (Option<Floor>, bool) {
        let Some(c) = self.players[k]
            .character
            .and_then(|c| self.world.character(c).ok())
        else {
            return (None, false);
        };
        let state = c.ground_state();
        let on = state == oxijolt::GroundState::OnGround;
        let ground = (on || state == oxijolt::GroundState::OnSteepGround)
            .then(|| c.ground_body())
            .flatten();
        let floor = match ground {
            Some(b) => self.floor_of(b),
            // (no body under you, yet on ground: on someone's head, D-170)
            None if on => self.head_under(&c),
            None => None,
        };
        (floor, on)
    }

    /// Player `k`'s carry this tick (`carry`), kept for the next: the velocity under their feet
    /// of what they stand on (none off a vehicle), their carried velocity and the one it was, and
    /// the velocity of the vehicle they are aboard where they are (in the air off its floor too),
    /// which what stops them is measured against.
    pub(crate) fn ride_floor(&mut self, k: usize, feet: Vec3) -> (Vec3, Vec3, Vec3, Vec3) {
        let (now, on_ground) = self.ridden(k);
        let footing = self.settings.get(settings::K::Footing);
        // (on someone's head, aboard what they are aboard)
        let on = now.and_then(|f| match f.on {
            Under::Body(b) => self.vehicle_of(b),
            Under::Player(o) => self
                .players
                .iter()
                .find(|p| p.character == Some(o))
                .and_then(|p| p.aboard),
        });
        // (the vehicle stood on, kept in the air off it; ground that is not one ends it)
        let aboard = match (on, on_ground) {
            (Some(s), _) => Some(s),
            (None, true) => None,
            (None, false) => self.players[k].aboard,
        };
        let reference = match (now, aboard) {
            (Some(f), _) => f.at(feet),
            (None, Some(s)) => self
                .floor_of(self.vehs[s].built.chassis)
                .map_or(Vec3::ZERO, |f| f.at(feet)),
            _ => Vec3::ZERO,
        };
        let p = &mut self.players[k];
        p.aboard = aboard;
        let was = p.ride_vel;
        let (floor, carried) = if now.is_some() || on_ground {
            carry(was, p.floor, now, feet, footing, DT)
        } else {
            // (in the air nothing pulls at your feet: you keep what you were carried at)
            (Vec3::ZERO, was)
        };
        p.floor = now;
        p.ride_vel = carried;
        (floor, carried, was, reference)
    }

    /// What the world took off player `k`'s walk this tick (`taken`: their velocity after the
    /// move less what they were given) stops what carried them ahead of the floor (`floor`), as
    /// far as it goes against it: thrown forward into a seat back, they stop there and ride on
    /// with the bus.
    pub(crate) fn stopped_by(&mut self, k: usize, floor: Vec3, taken: Vec3) {
        let p = &mut self.players[k];
        let ahead = (p.ride_vel - floor).with_y(0.0);
        let len = ahead.length();
        if len < 1e-4 {
            return;
        }
        let way = ahead / len;
        let against = taken.with_y(0.0).dot(way);
        if against < 0.0 {
            p.ride_vel += way * against.max(-len);
        }
    }
}
