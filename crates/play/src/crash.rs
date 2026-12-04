//! Physical car crashes (D-171; the owner, 2026-11-14: "Car crashes must be physical": no
//! programmatic throw-out, no appearing standing in the road; the body is in the car, seen by
//! others; a hard enough impact kills you in the car, no air bags, maybe through the windscreen;
//! "Maybe you must pull your old body out after respawning, like the Trump robots.").
//!
//! - **A body in a seat is a body in the car.** Whoever sits in a Jolt car is a body on its seat
//!   (`DRIVER_HALF`, `DRIVER_MASS`) held there by a weld that is their own hold, braced on the floor
//!   and the wheel (`SEAT_BREAKS`, `SEAT_TWIST`); held, it meets nothing of the car, as before. A crash
//!   past their hold tears it, and the body, let go of (`loosen`), meets the car's panels (its seats,
//!   glass, doors and roof; `vehicle::OCCUPANT`), not its chassis, whose box the cabin's floor sits in,
//!   and goes on as the car stops into what is ahead of it: a windscreen it breaks it goes through,
//!   else it stays in the car. Nothing moves anyone out of a seat but that.
//! - **What kills is what their body goes through** (`harms`): their body's own speed, falling by
//!   `CRASH_KILLS` within `RAM_TICKS` (D-77's bar, judged on the body in the seat, not the car).
//! - **The dead stay where they died** (`Seated`): a body dead in its seat (or loose in the car it
//!   was thrown about in) stays there, slumped, its seat taken (`dead_in_seat`, through the hands'
//!   and doors' `seat_occupant`, D-172), until someone pulls it out (`body_out_of_seat`: by hand or
//!   the gravity wand's grab, `pull_out_of_seat`) or `SEATED_LIES` pass,
//!   when it fades (the owner, Q68). Clear of the car it is a body as any of the dead
//!   (`corpses`): its parts are the same objects, now on a ragdoll.
//! - **Bailing out at speed** (Q73): Q or E out of a car going faster than a walk (`BAIL_FROM`)
//!   puts you out beside it clear of its width (D-170's `exit_out`) going as fast as it, and you
//!   tumble till you come to rest, as off the motorbike; a hard landing hurts as any throw does.

use super::*;
use crate::seats::Car;

/// A body dead in a seat goes after this long (ticks; the owner, Q68: after 10 minutes).
pub(crate) const SEATED_LIES: u64 = 10 * 60 * 60;
/// A car moving faster than this (m/s) is bailed out of, not stepped out of (Q73): a walk.
pub(crate) const BAIL_FROM: f32 = WALK;
/// The cabin a body stays a body in a seat in (`in_cabin`): along the car, from this far behind
/// its rearmost seat to this far ahead of its foremost (m); across and up, its box.
const CABIN_BACK: f32 = 0.9;
const CABIN_AHEAD: f32 = 1.0;
/// A body out of a car this far beyond its box all round (m) is clear of it (`clear_of`).
const CLEAR: f32 = 0.6;
/// How far the trunk of a body dead in its seat slumps forward from sitting (rad), and its head
/// further.
const SLUMP: f32 = 0.45;
/// The cabin's floor (`cabin_floors`): a body sunk into it is eased out at this share of its depth a
/// second (1/s), no faster than this (m/s), and slides on it with a seat's friction.
const FLOOR_EASE: f32 = 6.0;
const FLOOR_EASE_MOST: f32 = 1.0;
const FLOOR_FRICTION: f32 = 0.6;
const SLUMP_HEAD: f32 = 0.5;
/// A curled body's trunk over its knees (rad, `huddled_body`).
const HUDDLE_TIP: f32 = 0.6;
/// A body dead in a car is drawn sitting (`slumped_body`) while its seat body is this near its seat's
/// place (m) and this upright (its up's share of the car's), else curled (`huddled_body`).
const STILL_SEATED: f32 = 0.2;
const SEATED_UP: f32 = 0.85;

/// A seat: the driver's (`None`) or passenger seat `n`.
pub(crate) type SeatOf = Option<usize>;

/// A body dead in a car (D-171): its body on the seat (`DRIVER_HALF`, the one they sat on), its
/// object (hidden: the camera of the dead rode it), its parts drawn on it, the car and its chassis
/// then (a slot made again is another car), the seat it took, the tick it died, and how it looks.
pub(crate) struct Seated {
    pub(crate) body: BodyId,
    pub(crate) obj: usize,
    pub(crate) parts: Vec<usize>,
    pub(crate) slot: usize,
    pub(crate) chassis: BodyId,
    pub(crate) seat: SeatOf,
    pub(crate) since: u64,
    pub(crate) model: &'static str,
    /// Fading out (the tick it goes), once `SEATED_LIES` have passed.
    pub(crate) fading: Option<u64>,
    /// Pulled out of its seat (`body_out_of_seat`): the seat is free; it is a body in the car being
    /// taken out, until it is clear of it.
    pub(crate) pulled: bool,
}

/// What the crash rules keep (D-171): the bodies dead in cars, and the pictures' scene.
#[derive(Default)]
pub(crate) struct Crash {
    pub(crate) seated: Vec<Seated>,
    demo: Option<Demo>,
    /// The tick someone was first in the game, for the demo's start.
    first_in: Option<u64>,
    /// What the dead left lying in their car with their body (D-174): their gun and their wand.
    pub(crate) aboard: Vec<Aboard>,
}

/// Something the dead left lying in their car with their body (D-174: their gun or their wand): its
/// body, the car (its slot and its chassis then: a slot made again is another car), its box's half
/// sizes and its mass, for the cabin's floor (`cabin_floors`), while it is in the car.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Aboard {
    pub(crate) body: BodyId,
    pub(crate) slot: usize,
    pub(crate) chassis: BodyId,
    pub(crate) half: Vec3,
    pub(crate) mass: f32,
}

/// How far toward the car's middle from a body dead in its seat its gun and wand are laid (m,
/// `drop_in_car`), and how far apart along the car.
const BESIDE: f32 = 0.4;
const BESIDE_APART: f32 = 0.35;
/// How far a thing the dead left may sink under the cabin's floor and still be held by it (m): the
/// floor's ease sinks a body some 3 cm into it at rest, more than a pistol's half thickness.
const THING_SINKS: f32 = 0.1;
/// A thing the dead left this near over the cabin's floor rests on it (m): its weight carried each
/// tick, so it lies still on it rather than dropping a tick and being caught the next.
const THING_TOUCH: f32 = 0.005;

/// The pictures' scene (`crash_demo`): its player, its car, the tick it set off, and its target.
#[derive(Clone, Copy, Debug)]
struct Demo {
    id: u32,
    slot: usize,
    from: u64,
    bail: bool,
    /// Where it drives from and the way it goes; the wall's face along the way (m from the start).
    start: Vec3,
    way: Vec3,
    face: f32,
}

/// D-27's seated pose slumped forward from the hips: a body dead in its seat, or one thrown about
/// in its car. Each part's centre and turn, on a seat body posed `seat` in a `model`.
pub(crate) fn slumped_body(
    spec: &h::Spec,
    stand: &[f32],
    seat: (Vec3, Quat),
    model: &str,
) -> Vec<(Vec3, Quat)> {
    let mut posed = seats::seated_body(spec, stand, seat, model);
    if posed.len() <= h::FOREARM_R {
        return posed;
    }
    let (_, r) = seat;
    let tip = Quat::from_axis_angle(r * Vec3::X, SLUMP);
    let pivot = posed[h::PELVIS].0;
    for part in [
        h::ABDOMEN,
        h::CHEST,
        h::HEAD,
        h::UPPER_ARM_L,
        h::FOREARM_L,
        h::UPPER_ARM_R,
        h::FOREARM_R,
    ] {
        let (c, q) = posed[part];
        posed[part] = (pivot + tip * (c - pivot), tip * q);
    }
    let nod = Quat::from_axis_angle(r * Vec3::X, SLUMP_HEAD);
    let neck = (posed[h::CHEST].0 + posed[h::HEAD].0) / 2.0;
    let (c, q) = posed[h::HEAD];
    posed[h::HEAD] = (neck + nod * (c - neck), nod * q);
    posed
}

/// A body curled up (D-171): knees drawn to its chest, its trunk over them, its arms in, its middle
/// at `at`'s, turned as `at`. What a body thrown about in a car, or out of it, is drawn as, and
/// the pose a body out of its seat is made a ragdoll in: it keeps within about half a metre of its
/// seat body's middle, where a body seated on a seat body that has gone from its seat put its legs
/// out through the car.
pub(crate) fn huddled_body(spec: &h::Spec, stand: &[f32], at: (Vec3, Quat)) -> Vec<(Vec3, Quat)> {
    use lab::motion::{slot, unspan};
    let (c, r) = at;
    let mut pose = seated(stand);
    let mut set = |part: usize, axis: usize, radians: f32| {
        let (i, kind) = slot(part);
        let bounds = match kind {
            h::JointKind::Hinge { min, max, .. } => (min, max),
            h::JointKind::Free { bounds } => bounds[axis],
        };
        pose[i + axis] = unspan(radians.clamp(bounds.0, bounds.1), bounds);
    };
    for (thigh, shin) in [(h::THIGH_L, h::SHIN_L), (h::THIGH_R, h::SHIN_R)] {
        set(thigh, 0, -1.85);
        set(shin, 0, -2.3);
    }
    set(h::FOREARM_L, 0, 1.9);
    set(h::FOREARM_R, 0, 1.9);
    let mut posed = puppet_pose(spec, c, r, &pose, false);
    if posed.len() <= h::FOREARM_R {
        return posed;
    }
    let tip = Quat::from_axis_angle(r * Vec3::X, HUDDLE_TIP);
    let pivot = posed[h::PELVIS].0;
    for part in [
        h::ABDOMEN,
        h::CHEST,
        h::HEAD,
        h::UPPER_ARM_L,
        h::FOREARM_L,
        h::UPPER_ARM_R,
        h::FOREARM_R,
    ] {
        let (p, q) = posed[part];
        posed[part] = (pivot + tip * (p - pivot), tip * q);
    }
    let mid = posed.iter().map(|p| p.0).sum::<Vec3>() / posed.len() as f32;
    for p in &mut posed {
        p.0 += c - mid;
    }
    posed
}

impl Game {
    /// What a body sitting in vehicle `slot` collides as (D-171): its car's `OCCUPANT` sub group,
    /// which meets the car's panels and not its chassis.
    pub(crate) fn occupant_group(
        &self,
        slot: usize,
    ) -> Result<CollisionGroup, Box<dyn std::error::Error>> {
        let v = &self.vehs[slot];
        // (`PLAY_SEAT_GHOST=1`, a test's switch for comparisons: a loose seat body in a group of its
        // own, which meets nothing of its car, as before D-171)
        #[cfg(test)]
        if std::env::var_os("PLAY_SEAT_GHOST").is_some() {
            let table = GroupFilterTableBuilder::new(1)?.build();
            return Ok(CollisionGroup::new(&table, v.group, 0)?);
        }
        // (or the world's `crash_bodies` off, triage, D-214: the same, for bodies let go after it)
        if !self.settings.on(settings::K::CrashBodies) {
            let table = GroupFilterTableBuilder::new(1)?.build();
            return Ok(CollisionGroup::new(&table, v.group, 0)?);
        }
        Ok(CollisionGroup::new(
            v.built.collision.table(),
            v.group,
            vehicle::OCCUPANT,
        )?)
    }

    /// The collision group of a body held in a seat of vehicle `slot`: a group of its own in the
    /// car's, which meets nothing of it. In a cage car it is given its table's `SEATED`, which meets
    /// the cage's panels, once it is clear of them (`Game::seat_into_cages`, D-202 step two).
    pub(crate) fn seated_group(
        &self,
        slot: usize,
    ) -> Result<CollisionGroup, Box<dyn std::error::Error>> {
        let v = &self.vehs[slot];
        let table = GroupFilterTableBuilder::new(1)?.build();
        Ok(CollisionGroup::new(&table, v.group, 0)?)
    }

    /// Seat body `body` in vehicle `slot` let go of by its weld (the hold torn, its sitter dead, or
    /// pulled out): from now a body loose in the car, which meets its panels (`occupant_group`), swept
    /// so it does not pass through a pane between ticks. Held, it met nothing of the car: the weld
    /// carried it whole, and a body both welded and resting on its cushion moved the car's own
    /// numbers (the sedan stopped from 100 km/h 0.15 s sooner, the jeep2's bonnet folded 0.05 m less
    /// into a wall at 30 km/h). The same body (its id, its object) goes on.
    pub(crate) fn loosen(&mut self, body: BodyId, slot: usize) -> BodyId {
        let Ok(collision) = self.occupant_group(slot) else {
            return body;
        };
        if let Ok(mut b) = self.world.body_mut(body) {
            let _ = b.set_collision_group(&collision);
            let _ = b.set_motion_quality(MotionQuality::LinearCast);
            b.activate();
        }
        body
    }

    /// The panels of vehicle `slot`'s seats along its length (m, its frame): the rearmost's middle
    /// and the foremost's.
    fn seats_span(&self, slot: usize) -> (f32, f32) {
        let f = &self.vehs[slot].file;
        let zs: Vec<f32> = f
            .panels
            .iter()
            .filter(|p| {
                p.id == "seat_l"
                    || p.id
                        .strip_prefix("seat_r")
                        .is_some_and(|n| n.is_empty() || n.parse::<u32>().is_ok())
            })
            .map(|p| p.at[2])
            .collect();
        if zs.is_empty() {
            return (SEAT[2], SEAT[2]);
        }
        (
            zs.iter().copied().fold(f32::INFINITY, f32::min),
            zs.iter().copied().fold(f32::NEG_INFINITY, f32::max),
        )
    }

    /// Whether `at` is in vehicle `slot`'s cabin: inside its box across and up, and along it from
    /// `CABIN_BACK` behind its rearmost seat to `CABIN_AHEAD` before its foremost.
    pub(crate) fn in_cabin(&self, slot: usize, at: Vec3) -> bool {
        let Some((cp, cr)) = self
            .vehs
            .get(slot)
            .and_then(|v| pose(&self.world, v.built.chassis))
        else {
            return false;
        };
        let local = cr.inverse() * (at - cp);
        let (lo, hi) = self.vehs[slot].bounds;
        let (back, ahead) = self.seats_span(slot);
        local.x >= lo.x
            && local.x <= hi.x
            && local.y >= lo.y
            && local.y <= hi.y
            && local.z >= back - CABIN_BACK
            && local.z <= ahead + CABIN_AHEAD
    }

    /// Vehicle `slot`'s seats' height in its frame (m): the top of its highest seat panel.
    fn seats_top(&self, slot: usize) -> f32 {
        self.vehs[slot]
            .file
            .panels
            .iter()
            .filter(|p| {
                p.id == "seat_l"
                    || p.id
                        .strip_prefix("seat_r")
                        .is_some_and(|n| n.is_empty() || n.parse::<u32>().is_ok())
            })
            .map(|p| p.at[1] + p.size[1] / 2.0)
            .fold(f32::NEG_INFINITY, f32::max)
    }

    /// Each tick before the step (D-171): a body loose in a car's cabin (thrown about in it, or dead
    /// in it) stands on the cabin's floor. The floor a body meets in a car is its chassis, which no
    /// seat body meets (its box stands up through the seats in most cars, and in some it is the
    /// whole body): so the cabin's floor is the seats' height (`seats_top`) across the cabin
    /// (`in_cabin`'s length and the car's width), meeting a body sinking into it as a contact does
    /// (its speed into it taken away, eased out of it), with friction along it, the car pressed back.
    pub(crate) fn cabin_floors(&mut self) {
        // (`PLAY_NO_CABIN_FLOOR=1`, a test's switch for comparisons)
        #[cfg(test)]
        if std::env::var_os("PLAY_NO_CABIN_FLOOR").is_some() {
            return;
        }
        // (or the world's `crash_bodies` off, triage, D-214)
        if !self.settings.on(settings::K::CrashBodies) {
            return;
        }
        let half = Vec3::from(DRIVER_HALF);
        let mut loose: Vec<(BodyId, usize, Vec3, f32, bool)> = self
            .crash
            .seated
            .iter()
            .filter(|s| s.fading.is_none())
            .map(|s| (s.body, s.slot, half, DRIVER_MASS, false))
            .collect();
        for p in &self.players {
            if let (Mode::Thrown { body, .. }, Some((Car::Jolt(slot), _))) = (p.mode, p.thrown_from)
                && !p.bailed
            {
                loose.push((body, slot, half, DRIVER_MASS, false));
            }
        }
        // (and what the dead left in the car, D-174, while it lies in it: walled in its cabin)
        self.aboard_kept();
        loose.extend(
            self.crash
                .aboard
                .iter()
                .map(|a| (a.body, a.slot, a.half, a.mass, true)),
        );
        for (body, slot, half, mass, walled) in loose {
            if slot >= self.vehs.len() || self.vehs[slot].file.kind == "bike" {
                continue;
            }
            let chassis = self.vehs[slot].built.chassis;
            let Ok(c) = self.world.body(chassis) else {
                continue;
            };
            let (cp, cr) = (Vec3::from(c.position()), Quat::from(c.rotation()));
            let (cv, cw) = (
                Vec3::from(c.linear_velocity()),
                Vec3::from(c.angular_velocity()),
            );
            let car_awake = c.is_active();
            let Ok(b) = self.world.body(body) else {
                continue;
            };
            let (p, r) = (Vec3::from(b.position()), Quat::from(b.rotation()));
            let v = Vec3::from(b.linear_velocity());
            let local = cr.inverse() * (p - cp);
            let (lo, hi) = self.vehs[slot].bounds;
            let (back, ahead) = self.seats_span(slot);
            let (front, rear) = (ahead + CABIN_AHEAD, back - CABIN_BACK);
            if local.x < lo.x
                || local.x > hi.x
                || (!walled && (local.z < rear || local.z > front))
                || local.y > hi.y
            {
                continue;
            }
            let mut low = f32::INFINITY;
            let (mut near, mut far) = (f32::INFINITY, f32::NEG_INFINITY);
            for i in 0..8 {
                let corner = Vec3::new(
                    if i & 1 == 0 { -half.x } else { half.x },
                    if i & 2 == 0 { -half.y } else { half.y },
                    if i & 4 == 0 { -half.z } else { half.z },
                );
                let c = cr.inverse() * (p + r * corner - cp);
                low = low.min(c.y);
                near = near.min(c.z);
                far = far.max(c.z);
            }
            // (a thing the dead left, D-174, held in the cabin's length as its floor holds it: the
            // footwells' and the dash's ends, which the chassis it does not meet stands for, as for
            // the floor; a thing slid out of them fell through the car)
            if walled {
                let over = if far > front {
                    front - far
                } else if near < rear {
                    rear - near
                } else {
                    0.0
                };
                if over != 0.0 {
                    let rel = cr.inverse() * (v - (cv + cw.cross(p - cp)));
                    let want = over.signum() * (over.abs() * FLOOR_EASE).min(FLOOR_EASE_MOST);
                    let dz = if over > 0.0 {
                        (want - rel.z).max(0.0)
                    } else {
                        (want - rel.z).min(0.0)
                    };
                    let push = cr * Vec3::Z * (dz * mass);
                    if let Ok(mut bm) = self.world.body_mut(body) {
                        bm.activate();
                        let _ = bm.add_impulse(push.into());
                    }
                    if car_awake && let Ok(mut cm) = self.world.body_mut(chassis) {
                        let _ = cm.add_impulse_at_point((-push).into(), v3(p));
                    }
                }
            }
            let floor = self.seats_top(slot);
            let deep = floor - low;
            // (only a body over the floor sinking into it: one under it, out of the car below, is
            // not drawn up into it; a thing the dead left, thinner than the floor's ease sinks a
            // body into it at rest, so long as its middle is within `THING_SINKS` under it)
            let (under, touch) = if walled {
                (THING_SINKS, -THING_TOUCH)
            } else {
                (0.0, 0.0)
            };
            if !(deep > touch) || local.y < floor - under {
                continue;
            }
            let deep = deep.max(0.0);
            // as a contact does: its speed into the floor taken away and it eased out of it
            // (`FLOOR_EASE` of the depth a second, no faster than `FLOOR_EASE_MOST`), with friction
            // along it; the car pressed back
            let rel = cr.inverse() * (v - (cv + cw.cross(p - cp)));
            let out = (deep * FLOOR_EASE).min(FLOOR_EASE_MOST);
            // (a thing's own weight over the tick taken too, so it rests on the floor, not 3 cm in)
            let carried = if walled { 9.81 * DT } else { 0.0 };
            let up = (out - rel.y + carried).max(0.0) * mass;
            let along = rel.with_y(0.0);
            let slide = along.length();
            let rub = if slide > 1e-4 {
                -along / slide * (FLOOR_FRICTION * up).min(mass * slide)
            } else {
                Vec3::ZERO
            };
            let impulse = cr * (Vec3::Y * up + rub);
            if let Ok(mut bm) = self.world.body_mut(body) {
                bm.activate();
                let _ = bm.add_impulse(impulse.into());
            }
            if car_awake && let Ok(mut cm) = self.world.body_mut(chassis) {
                let _ = cm.add_impulse_at_point((-impulse).into(), v3(p));
            }
        }
    }

    /// Whether `at` is clear of vehicle `slot`: outside its box by `CLEAR` all round (a body there made
    /// a ragdoll, curled within about half a metre of it, is not made inside the car).
    pub(crate) fn clear_of(&self, slot: usize, at: Vec3) -> bool {
        let Some((cp, cr)) = self
            .vehs
            .get(slot)
            .and_then(|v| pose(&self.world, v.built.chassis))
        else {
            return true;
        };
        let local = cr.inverse() * (at - cp);
        let (lo, hi) = self.vehs[slot].bounds;
        let m = Vec3::splat(CLEAR);
        !(local.cmpge(lo - m).all() && local.cmple(hi + m).all())
    }

    /// Where a seat body sits in vehicle `slot`'s seat `seat` (the driver's over `seat_l`, a
    /// passenger's over its `seat_rN`), and the car's turn.
    pub(crate) fn seat_place(&self, slot: usize, seat: SeatOf) -> Option<(Vec3, Quat)> {
        match seat {
            Some(n) => self.passenger_seat_n(Car::Jolt(slot), n),
            None => {
                let v = self.vehs.get(slot)?;
                let (cp, cr) = pose(&self.world, v.built.chassis)?;
                let at = v
                    .file
                    .panels
                    .iter()
                    .find(|p| p.id == "seat_l")
                    .map(|p| Vec3::from(p.at) + Vec3::Y * (p.size[1] / 2.0 + DRIVER_HALF[1]))
                    .unwrap_or(Vec3::from(SEAT));
                Some((cp + cr * at, cr))
            }
        }
    }

    /// The body left dead in seat `seat` of `car` (D-171), if one takes it (the hands' and doors'
    /// `seated_body`, D-172): in its car (the same car: a slot made again is another), in the cabin,
    /// not pulled out, not fading.
    pub(crate) fn dead_in_seat(&self, car: Car, seat: SeatOf) -> Option<BodyId> {
        let Car::Jolt(slot) = car else {
            return None;
        };
        self.crash
            .seated
            .iter()
            .find(|s| s.slot == slot && s.seat == seat && s.fading.is_none() && !s.pulled)
            .filter(|s| {
                self.vehs
                    .get(slot)
                    .is_some_and(|v| v.built.chassis == s.chassis)
            })
            .filter(|s| self.in_cabin(slot, self.body_at(s.body)))
            .map(|s| s.body)
    }

    /// The seat body `body` dead in a seat takes (the hands' and doors' `seat_of_body`, D-172).
    pub(crate) fn seat_of_dead(&self, body: BodyId) -> Option<(Car, SeatOf)> {
        let s = self.crash.seated.iter().find(|s| s.body == body)?;
        (self.dead_in_seat(Car::Jolt(s.slot), s.seat) == Some(body))
            .then_some((Car::Jolt(s.slot), s.seat))
    }

    /// Player `k`'s death in a car (D-171), when it is one: in a Jolt car's seat their body stays
    /// there; thrown, it stays where it lies, in the car or out of it (a ragdoll out of it); off a
    /// bike, its rider made a ragdoll where it is. False for anyone else (on foot, in a beam car),
    /// whose death is `kill_as`'s.
    pub(crate) fn die_in_car(&mut self, k: usize, cause: crate::stats::Cause) -> bool {
        let id = self.players[k].id;
        let model_of = |g: &Game, slot: usize| g.vehs.get(slot).map_or("", |v| v.model);
        match self.players[k].mode {
            Mode::Drive { veh } if self.vehs[veh].file.kind == "bike" => {
                let Some(obj) = self.panel_obj(veh, "rider") else {
                    return false;
                };
                let Some(body) = self.objs[obj].body else {
                    return false;
                };
                let beside = self.beside_car(Car::Jolt(veh), 1.0);
                self.leave_driver_seat(k, veh);
                // (the rider's panels go; a body is where they were, as they moved, over the bike)
                let made = self.rider_from(body, veh, k);
                self.unseat(veh);
                let head = made.map(|(_, head)| head);
                self.died_aboard(k, cause, head, beside, None);
                true
            }
            Mode::Drive { veh } => {
                let Some(seat) = self.vehs[veh].seat.take() else {
                    return false;
                };
                let _ = self.world.remove_constraint(seat.weld);
                let body = self.loosen(seat.body, veh);
                let beside = self.beside_car(Car::Jolt(veh), 1.6);
                self.leave_driver_seat(k, veh);
                let head = self.leave_body(body, seat.obj, veh, None, k);
                self.died_aboard(k, cause, head, beside, Some((veh, body)));
                true
            }
            Mode::Ride {
                car: Car::Jolt(slot),
            } => {
                let Some(r) = self.riders.iter().position(|r| r.id == id) else {
                    return false;
                };
                if self.riders[r].seat.is_none() {
                    return false;
                }
                let rider = self.riders.remove(r);
                let Some(seat) = rider.seat else {
                    return false;
                };
                let _ = self.world.remove_constraint(seat.weld);
                let body = self.loosen(seat.body, slot);
                let beside = self.beside_car(Car::Jolt(slot), 1.6);
                let head = self.leave_body(body, seat.obj, slot, Some(rider.n), k);
                self.died_aboard(k, cause, head, beside, Some((slot, body)));
                true
            }
            Mode::Thrown { obj, body, .. } => {
                let from = self.players[k].thrown_from;
                let at = self.body_at(body);
                // (the body left in the car: the gun and the wand with it there, D-174)
                let mut in_car = None;
                // (a bike's rider thrown: its panels; a car's seat body thrown about)
                let bike = (0..self.vehs.len()).find(|&s| {
                    self.vehs[s].file.kind == "bike"
                        && self.vehs[s].by_body.values().any(|&o| o == obj)
                });
                let head = match (bike, from) {
                    (Some(slot), _) => {
                        let made = if self.clear_of(slot, at) {
                            self.body_from(body, "motorbike", k)
                        } else {
                            self.rider_from(body, slot, k)
                        };
                        self.unseat(slot);
                        made.map(|m| m.1)
                    }
                    // (in the car or against it: a body in it, made a ragdoll once clear of it)
                    (None, Some((Car::Jolt(slot), seat)))
                        if self.vehs.get(slot).is_some()
                            && !self.players[k].bailed
                            && !self.clear_of(slot, at) =>
                    {
                        in_car = Some((slot, body));
                        self.leave_body(body, obj, slot, seat, k)
                    }
                    (None, from) => {
                        let model = match from {
                            Some((Car::Jolt(slot), _)) => model_of(self, slot),
                            _ => "",
                        };
                        let made = self.body_from(body, model, k);
                        self.remove_obj(obj);
                        made.map(|m| m.1)
                    }
                };
                self.died_aboard(
                    k,
                    cause,
                    head,
                    at.with_y(self.floor_at(at.x, at.z, at.y + 1.0)),
                    in_car,
                );
                true
            }
            _ => false,
        }
    }

    /// Beside `car` where its driver (or passenger) would get out, on the ground: where a bike's
    /// dead rider's gun and wand fall (a car's dead leave theirs in it, `drop_in_car`).
    fn beside_car(&self, car: Car, out: f32) -> Vec3 {
        self.car_pose(car)
            .map(|(p, r)| p + r * Vec3::new(out, 0.0, 0.0))
            .map(|b| b.with_y(self.floor_at(b.x, b.z, b.y + 1.5) + 0.05))
            .unwrap_or(Vec3::from(self.city.spawn))
    }

    /// The car `veh` without its driver `k` (dead in the seat or thrown): as `exit_vehicle` leaves it,
    /// but nobody gets out.
    fn leave_driver_seat(&mut self, k: usize, veh: usize) {
        let id = self.players[k].id;
        self.vehs[veh].built.cruise = None;
        self.vehs[veh].siren = false;
        self.heli_left(veh, Some(id));
        let v = &mut self.vehs[veh];
        v.ign.parked = false;
        v.driver = None;
        v.built.set_input(&mut self.world, DriverInput::default());
        self.left_rolling(veh);
    }

    /// Body `body` (a seat body, object `obj`) left dead in car `slot`'s seat `seat` by player `k`
    /// (D-171): it is no longer held (the dead hold nothing), and it is drawn slumped on it. The
    /// object of its head, for the dead one's camera.
    fn leave_body(
        &mut self,
        body: BodyId,
        obj: usize,
        slot: usize,
        seat: SeatOf,
        k: usize,
    ) -> Option<usize> {
        let model = self.vehs[slot].model;
        let parts = self.drawn_parts(k);
        if let Ok(mut b) = self.world.body_mut(body) {
            let _ = b.set_allow_sleeping(true);
            b.activate();
        }
        let head = parts.get(h::HEAD).copied();
        self.crash.seated.push(Seated {
            body,
            obj,
            parts,
            slot,
            chassis: self.vehs[slot].built.chassis,
            seat,
            since: self.tick,
            model,
            fading: None,
            pulled: false,
        });
        self.pose_seated();
        head
    }

    /// Player `k`'s body's parts as objects of a body (as `kill_as` draws the dead: their colours,
    /// the blood they wore), posed by whoever keeps them; empty without the players' kit.
    fn drawn_parts(&mut self, k: usize) -> Vec<usize> {
        let Some(kit) = self.pkit.as_ref() else {
            return Vec::new();
        };
        let (spec, meshes) = (kit.spec.clone(), kit.meshes.clone());
        let tint = self.players[k].colour.clone();
        let bled = self.gore.bled(self.players[k].id);
        let mut out = Vec::with_capacity(h::PART_COUNT);
        for i in 0..h::PART_COUNT {
            let mut colour = json!({"p": 3, "human": true, "part": h::PARTS[i].name, "tint": tint});
            if bled & (1 << i) != 0 {
                colour["blood"] = json!(1);
            }
            let vis = match (meshes.get(i).copied().flatten(), spec.parts[i].geometry) {
                (Some(m), _) => Vis {
                    kind: "mesh",
                    dims: [m as f32, 0.0, 0.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                },
                (
                    None,
                    h::Geometry::Capsule {
                        half_height,
                        radius,
                    },
                ) => Vis {
                    kind: "cap",
                    dims: [half_height, radius, 0.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                },
                (None, h::Geometry::Box(b)) => Vis {
                    kind: "box",
                    dims: [b.x, b.y, b.z],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                },
            };
            let o = self.add_obj(None, None, vec![vis]);
            self.objs[o].mat = "flesh";
            out.push(o);
        }
        out
    }

    /// A ragdoll where body `body` (a seat body or a bike's rider) is, posed slumped on it as a body
    /// in a `model`'s seat is drawn, moving as it moved, its motors off; lifted clear of the ground
    /// under it. Its parts are drawn by `parts` (re-pointed to the ragdoll) or by new objects in
    /// player `k`'s look. Among the dead (`corpses`); its pool once still. The ragdoll and its head's
    /// object.
    fn ragdoll_at(
        &mut self,
        body: BodyId,
        model: &str,
        parts: Option<Vec<usize>>,
        k: Option<usize>,
        above: Option<f32>,
    ) -> Option<(h::Body, usize)> {
        let (spec, stand) = match self.pkit.as_ref() {
            Some(kit) => (kit.spec.clone(), lab::motion::Clip::Stand.pose(0.0, 0.0)),
            None => return None,
        };
        let (c, r, v, w) = {
            let b = self.world.body(body).ok()?;
            (
                Vec3::from(b.position()),
                Quat::from(b.rotation()),
                Vec3::from(b.linear_velocity()),
                Vec3::from(b.angular_velocity()),
            )
        };
        let _ = model;
        let mut posed = huddled_body(&spec, &stand, (c, r));
        // (clear of the ground under it: a part's reach under its middle)
        let reach = |i: usize| match spec.parts[i].geometry {
            h::Geometry::Capsule {
                half_height,
                radius,
            } => half_height + radius,
            h::Geometry::Box(b) => b.length(),
        };
        let low = (0..posed.len())
            .map(|i| posed[i].0.y - reach(i))
            .fold(f32::INFINITY, f32::min);
        let floor = self
            .floor_at(c.x, c.z, c.y + 0.5)
            .max(above.unwrap_or(f32::NEG_INFINITY));
        let lift = (floor + 0.02 - low).max(0.0);
        for p in &mut posed {
            p.0.y += lift;
        }
        let settings = flesh_settings(&spec);
        let made = h::spawn_with(&mut self.world, spec.clone(), &settings, c, 0.0).ok()?;
        for (&part, (at, rot)) in made.parts.iter().zip(&posed) {
            if at.is_finite()
                && let Ok(mut b) = self.world.body_mut(part)
            {
                let _ = b.set_position(v3(*at), oxijolt::Activation::Activate);
                let _ = b.set_rotation((*rot).into(), oxijolt::Activation::Activate);
                let _ = b.set_linear_velocity((v + w.cross(*at - c)).into());
                let _ = b.set_angular_velocity(w.into());
            }
        }
        if let Ok(mut rd) = self.world.ragdoll_mut(made.id) {
            rd.stop_motors();
        }
        let objs = match parts {
            Some(p) if p.len() == made.parts.len() => p,
            _ => match k {
                Some(k) => self.drawn_parts(k),
                None => return None,
            },
        };
        for (&o, &part) in objs.iter().zip(&made.parts) {
            if let Some(ob) = self.objs.get_mut(o) {
                ob.body = Some(part);
                ob.fixed = None;
            }
        }
        // (whoever held the seat body holds its chest)
        let chest = made.parts[h::CHEST];
        for p in self.players.iter_mut() {
            if p.held == Some(body) {
                p.held = Some(chest);
            }
            // (either bare hand, D-172's addition)
            p.bare.moved(body, Some(chest));
            if p.bare.shown == Some(body) {
                p.bare.shown = Some(chest);
            }
        }
        let head = objs[h::HEAD];
        let pelvis = made.parts[h::PELVIS];
        self.corpses.push(h::Body {
            id: made.id,
            parts: made.parts.clone(),
            spec: made.spec.clone(),
        });
        self.lies_dead(pelvis);
        Some((made, head))
    }

    /// `ragdoll_at` for player `k`'s body `body` just dead out of a seat, drawn anew.
    fn body_from(&mut self, body: BodyId, model: &str, k: usize) -> Option<(h::Body, usize)> {
        self.ragdoll_at(body, model, None, Some(k), None)
    }

    /// `body_from` for a bike's rider still on it: over the bike (its box's top), not in it.
    fn rider_from(&mut self, body: BodyId, slot: usize, k: usize) -> Option<(h::Body, usize)> {
        let top = pose(&self.world, self.vehs[slot].built.chassis)
            .map(|(p, _)| p.y + self.vehs[slot].bounds.1.y);
        self.ragdoll_at(body, "motorbike", None, Some(k), top)
    }

    /// The rest of player `k`'s death aboard (`kill_as`'s, the body made elsewhere): counted under
    /// `cause`, the blood of it at the body, the gun and the wand down at `beside`, or, their body
    /// left in a car (`in_car`: its slot and the body), with it in the car (`drop_in_car`, D-174);
    /// nothing held; they watch from `head` (their body's head) until they start again.
    fn died_aboard(
        &mut self,
        k: usize,
        cause: crate::stats::Cause,
        head: Option<usize>,
        beside: Vec3,
        in_car: Option<(usize, BodyId)>,
    ) {
        self.count_death(k, cause);
        self.pvp.remove(&self.players[k].id);
        let at = head
            .and_then(|o| {
                let ob = self.objs.get(o)?;
                ob.fixed
                    .map(|f| f.0)
                    .or_else(|| ob.body.map(|b| self.body_at(b)))
            })
            .unwrap_or(beside);
        self.event("bite", at, json!({"id": self.players[k].id}));
        if let Some(c) = self.players[k].character.take() {
            let _ = self.world.remove_character(c);
        }
        match in_car {
            Some((slot, body)) => self.drop_in_car(k, slot, body),
            None => {
                self.drop_guns(k, beside);
                self.drop_wand(k, beside);
            }
        }
        self.clean(k);
        if let Some(s) = self.players[k].hand.shock.take() {
            self.shock_off(k, s);
        }
        let p = &mut self.players[k];
        p.held = None;
        p.grip = None;
        p.grabbed = 0.0;
        p.grabber = None;
        p.rigid = false;
        p.hand.down = None;
        p.hand.erase_from = None;
        p.stride.pose = None;
        p.thrown_from = None;
        p.bailed = false;
        p.eye = None;
        p.mode = Mode::Dead {
            obj: head.unwrap_or(usize::MAX),
            t: 0.0,
        };
        println!("play: player {} died ({}) in their car", p.id, cause.word());
    }

    /// Player `k` dead in car `slot`, their body `by` left in it (D-174 with D-171; the coordinator,
    /// 2026-11-15: "Dying in a seat leaves the gun and the wand with the body in the car"): the gun
    /// they carried and their wand fall with it in the car, not outside. Real bodies, laid beside it
    /// toward the car's middle (`BESIDE`) on the cabin's floor (the seats' height, on a seat or
    /// between them), the gun along the car before the wand (`BESIDE_APART`), moving with the car.
    /// They meet the car's panels as the body does (`occupant_group`, its seats, glass, doors and
    /// roof, not the chassis whose box the cabin's floor sits in), the cabin's floor keeps them while
    /// they lie in it (`Crash::aboard`, `cabin_floors`), and anyone may take them with E. The body
    /// pulled out or faded goes without them: they lie where they are.
    fn drop_in_car(&mut self, k: usize, slot: usize, by: BodyId) {
        let chassis = self.vehs[slot].built.chassis;
        let Some((cp, cr, cv, cw)) = self.world.body(chassis).ok().map(|b| {
            (
                Vec3::from(b.position()),
                Quat::from(b.rotation()),
                Vec3::from(b.linear_velocity()),
                Vec3::from(b.angular_velocity()),
            )
        }) else {
            let at = self.body_at(by);
            self.drop_guns(k, at);
            self.drop_wand(k, at);
            return;
        };
        let local = cr.inverse() * (self.body_at(by) - cp);
        let (lo, hi) = self.vehs[slot].bounds;
        let inward = if local.x > (lo.x + hi.x) / 2.0 {
            -1.0
        } else {
            1.0
        };
        let x = (local.x + inward * BESIDE).clamp(lo.x + 0.15, hi.x - 0.15);
        let floor = self.seats_top(slot);
        let moving = |p: Vec3| cv + cw.cross(p - cp);
        let group = self.occupant_group(slot).ok();
        let gun = {
            let p = &mut self.players[k];
            p.arms.pump_at = 0;
            p.arms.loading = false;
            p.gun.take().or(p.arms.slung.take())
        };
        if let Some(gun) = gun {
            let s = gun.kind.spec();
            let at = cp + cr * Vec3::new(x, floor + s.lies[0] + 0.03, local.z + BESIDE_APART / 2.0);
            let rot = cr * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
            if self.lay_gun(at, rot, gun, true).is_ok()
                && let Some(&(obj, _)) = self.guns.last()
            {
                // (lying about: tidied past `tidy::DROPPED_MOST` or left long, D-159)
                self.note_made(obj, None);
                if let Some(b) = self.objs[obj].body {
                    let a = Aboard {
                        body: b,
                        slot,
                        chassis,
                        half: Vec3::from(s.lies),
                        mass: s.mass,
                    };
                    self.lay_aboard(a, group.as_ref(), moving(at));
                }
            }
        }
        let p = &self.players[k];
        if p.has_wand && !p.sword_away {
            let id = p.id;
            let at = cp
                + cr * Vec3::new(
                    x,
                    floor + crate::wands::WAND_HALF[1] + 0.03,
                    local.z - BESIDE_APART / 2.0,
                );
            if let Some(i) = self.lay_wand(at, cr, moving(at), cw, Some(id), "died", None) {
                let a = Aboard {
                    body: self.loose[i].body,
                    slot,
                    chassis,
                    half: Vec3::from(crate::wands::WAND_HALF),
                    mass: crate::wands::WAND_MASS,
                };
                self.lay_aboard(a, group.as_ref(), moving(at));
            }
        }
        self.lose_wand(k);
    }

    /// Thing `a` laid in its car (`drop_in_car`): in the car's occupants' group, swept, moving at
    /// `vel`, and kept by the cabin's floor.
    fn lay_aboard(&mut self, a: Aboard, group: Option<&CollisionGroup>, vel: Vec3) {
        if let Ok(mut b) = self.world.body_mut(a.body) {
            if let Some(g) = group {
                let _ = b.set_collision_group(g);
            }
            let _ = b.set_motion_quality(MotionQuality::LinearCast);
            let _ = b.set_linear_velocity(vel.into());
            b.activate();
        }
        self.crash.aboard.push(a);
    }

    /// What the dead left in their cars (`Crash::aboard`) still in them: a gun still lying (not
    /// taken, not tidied) or a wand still loose, in the same car (its chassis), not clear of it.
    /// One out of its car (thrown out through the glass or a door, carried out) meets the world as
    /// any body again (out of the car's group); one taken or gone is dropped from the list (a body's
    /// id is reused, D-160, so the list never outlives what it names).
    fn aboard_kept(&mut self) {
        let mut out = Vec::new();
        let list = std::mem::take(&mut self.crash.aboard);
        let kept: Vec<Aboard> = list
            .into_iter()
            .filter(|a| {
                let lies = self
                    .guns
                    .iter()
                    .any(|(o, _)| self.objs[*o].body == Some(a.body))
                    || self.loose.iter().any(|w| w.body == a.body);
                if !lies {
                    return false;
                }
                let same = self
                    .vehs
                    .get(a.slot)
                    .is_some_and(|v| v.built.chassis == a.chassis);
                if !same || self.clear_of(a.slot, self.body_at(a.body)) {
                    out.push(a.body);
                    return false;
                }
                true
            })
            .collect();
        self.crash.aboard = kept;
        for b in out {
            if let Ok(mut body) = self.world.body_mut(b) {
                let _ = body.clear_collision_group();
            }
        }
    }

    /// How player `k`, thrown, is drawn on their body posed `at` (D-171, D-172): sitting as in the
    /// seat they came from while it is still in that seat and upright (pulled out, before it has
    /// moved), curled up once it has left it.
    pub(crate) fn thrown_pose(
        &self,
        spec: &h::Spec,
        stand: &[f32],
        k: usize,
        at: (Vec3, Quat),
    ) -> Vec<(Vec3, Quat)> {
        let from = self.players[k].thrown_from;
        let sitting = match from {
            Some((Car::Jolt(slot), seat)) if !self.players[k].bailed => {
                self.seat_place(slot, seat).is_some_and(|(p, r)| {
                    p.distance(at.0) < STILL_SEATED && (at.1 * Vec3::Y).dot(r * Vec3::Y) > SEATED_UP
                })
            }
            _ => false,
        };
        // (pulled out of a seat by a hand or the wand, D-172: as they sat; thrown down by a fall,
        // D-175, curled as a bail)
        if sitting || (from.is_none() && !self.players[k].bailed) {
            let model = match from {
                Some((Car::Jolt(slot), _)) => self.vehs.get(slot).map_or("sedan", |v| v.model),
                _ => "sedan",
            };
            seats::seated_body(spec, stand, at, model)
        } else {
            huddled_body(spec, stand, at)
        }
    }

    /// The bodies dead in seats drawn where their seat bodies are (D-171).
    pub(crate) fn pose_seated(&mut self) {
        let Some(kit) = self.pkit.as_ref() else {
            return;
        };
        let spec = kit.spec.clone();
        let stand = lab::motion::Clip::Stand.pose(0.0, 0.0);
        for s in &self.crash.seated {
            let Some(at) = pose(&self.world, s.body) else {
                continue;
            };
            let sitting = !s.pulled
                && self.seat_place(s.slot, s.seat).is_some_and(|(p, r)| {
                    p.distance(at.0) < STILL_SEATED && (at.1 * Vec3::Y).dot(r * Vec3::Y) > SEATED_UP
                });
            let posed = if sitting {
                slumped_body(&spec, &stand, at, s.model)
            } else {
                huddled_body(&spec, &stand, at)
            };
            for (&o, p) in s.parts.iter().zip(posed) {
                if let Some(ob) = self.objs.get_mut(o) {
                    ob.fixed = Some(p);
                }
            }
        }
    }

    /// Each tick after the step (D-171): the bodies dead in cars drawn where they are; one out of
    /// its car's cabin (pulled out, thrown out by a blast, its car rolled off it) becomes a body as
    /// any of the dead, the same objects drawing it; one whose car is gone goes with it; one left
    /// `SEATED_LIES` fades on every page (`FADE_SECS`) and goes.
    pub(crate) fn seated_tick(&mut self) {
        if self.crash.seated.is_empty() {
            return;
        }
        let tick = self.tick;
        let mut i = 0;
        while i < self.crash.seated.len() {
            let s = &self.crash.seated[i];
            let car_there = self
                .vehs
                .get(s.slot)
                .is_some_and(|v| v.built.chassis == s.chassis);
            if let Some(until) = s.fading {
                if tick >= until {
                    let s = self.crash.seated.remove(i);
                    self.seated_gone(s);
                    continue;
                }
                i += 1;
                continue;
            }
            if !car_there {
                let s = self.crash.seated.remove(i);
                self.seated_gone(s);
                continue;
            }
            let at = self.body_at(s.body);
            if self.clear_of(s.slot, at) {
                let s = self.crash.seated.remove(i);
                println!("play: a body out of the {} lies as the dead do", s.model);
                let (body, obj, model, parts) = (s.body, s.obj, s.model, s.parts);
                if self
                    .ragdoll_at(body, model, Some(parts.clone()), None, None)
                    .is_none()
                {
                    for o in parts {
                        self.remove_obj(o);
                    }
                }
                self.remove_obj(obj);
                continue;
            }
            if tick >= s.since + SEATED_LIES {
                let until = tick + (tidy::FADE_SECS / DT).round() as u64;
                self.crash.seated[i].fading = Some(until);
                let objs: Vec<usize> = std::iter::once(self.crash.seated[i].obj)
                    .chain(self.crash.seated[i].parts.iter().copied())
                    .collect();
                self.event(
                    "fade",
                    at,
                    json!({"objs": objs, "secs": tidy::FADE_SECS, "left": tidy::FADE_SECS}),
                );
            }
            i += 1;
        }
        self.pose_seated();
    }

    /// A body dead in a seat gone (faded, or its car gone): its objects and its seat body out of
    /// the world; whoever watched from it looks from where it was.
    pub(crate) fn seated_gone(&mut self, s: Seated) {
        for p in self.players.iter_mut() {
            if let Mode::Dead { obj, t } = p.mode
                && s.parts.contains(&obj)
            {
                p.mode = Mode::Dead { obj: usize::MAX, t };
            }
            if p.held == Some(s.body) {
                p.held = None;
            }
            p.bare.moved(s.body, None);
        }
        for o in s.parts {
            self.remove_obj(o);
        }
        self.remove_obj(s.obj);
    }

    /// How a body dead in a seat fades, for a page that joins while it does: the fade's seconds and
    /// those left.
    pub(crate) fn seated_fade_of(&self, obj: usize) -> Option<(f32, f32)> {
        let s = self
            .crash
            .seated
            .iter()
            .find(|s| s.fading.is_some() && (s.obj == obj || s.parts.contains(&obj)))?;
        let left = s.fading?.saturating_sub(self.tick) as f32 * DT;
        Some((tidy::FADE_SECS, left))
    }

    /// The body dead in a seat that `body` is (its seat body), pulled out of it (the hands' and doors'
    /// `pull_out_of_seat`, D-172): its seat is free from now, and it is drawn out by whatever holds it
    /// as a pulled player is, through the car; clear of the car (`clear_of`) it is a body as any of
    /// the dead, the same objects drawing it. What to take hold of (its seat body); none if `body`
    /// is no such body.
    pub(crate) fn body_out_of_seat(&mut self, body: BodyId) -> Option<Vec<BodyId>> {
        let s = self.crash.seated.iter_mut().find(|s| s.body == body)?;
        s.pulled = true;
        let slot = s.slot;
        // (drawn out by what holds it as a pulled player is, D-172: through the car, which it no
        // longer meets; its box, the seat body, sits behind the sedan's door opening, against the
        // side behind it, where meeting the car it would stay)
        let own = self.vehs.get(slot).and_then(|v| {
            let table = GroupFilterTableBuilder::new(1).ok()?.build();
            CollisionGroup::new(&table, v.group, 0).ok()
        });
        if let Ok(mut b) = self.world.body_mut(body) {
            if let Some(own) = own {
                let _ = b.set_collision_group(&own);
            }
            b.activate();
        }
        Some(vec![body])
    }

    /// Player `k` thrown from a seat whose body has come to rest inside the car it was thrown about
    /// in: back in that seat if it is free (they sit up in it again), true; else false.
    pub(crate) fn back_in_seat(&mut self, k: usize) -> bool {
        let Mode::Thrown { obj, body, .. } = self.players[k].mode else {
            return false;
        };
        let Some((Car::Jolt(slot), seat)) = self.players[k].thrown_from else {
            return false;
        };
        if slot >= self.vehs.len() || !self.in_cabin(slot, self.body_at(body)) {
            return false;
        }
        if !self.seat_free(Car::Jolt(slot), seat) || self.vehs[slot].burning {
            return false;
        }
        // (the thrown seat body goes; they sit in the seat as getting in does, from how they lay, D-193)
        let lay = self.players[k].stride.pose.clone();
        self.remove_obj(obj);
        self.players[k].thrown_from = None;
        self.players[k].bailed = false;
        self.players[k].mode = Mode::Walk;
        let ok = match seat {
            None => self.enter_vehicle(k, slot).is_ok(),
            Some(n) => self.ride_shotgun_in(k, Car::Jolt(slot), n).is_ok(),
        };
        if ok {
            if let Some(lay) = lay {
                self.begin_sit_up(k, slot, seat, lay);
            }
            println!(
                "play: player {} sat up in the {} again",
                self.players[k].id, self.vehs[slot].model
            );
        }
        ok
    }

    /// Q or E out of a car going faster than a walk (Q73): out beside it as getting out puts you,
    /// clear of its width (D-170's `exit_out`), but going as fast as it there, a body that tumbles
    /// till it rests (`check_thrown`) as off the motorbike; a hard landing counts as a throw's
    /// (`harms`). True if it was a bail.
    pub(crate) fn bail(&mut self, k: usize) -> bool {
        let (car, seat) = match self.players[k].mode {
            Mode::Drive { veh } if self.vehs[veh].file.kind != "bike" => (Car::Jolt(veh), None),
            Mode::Ride {
                car: car @ Car::Jolt(_),
            } => {
                let id = self.players[k].id;
                let n = self.riders.iter().find(|r| r.id == id).map_or(0, |r| r.n);
                (car, Some(n))
            }
            _ => return false,
        };
        let Car::Jolt(slot) = car else {
            return false;
        };
        // (a bus's driver stands up in the bus, D-111; nothing bails from it)
        if self.vehs[slot].model == "bus" {
            return false;
        }
        let Ok(b) = self.world.body(self.vehs[slot].built.chassis) else {
            return false;
        };
        let (cp, cr) = (Vec3::from(b.position()), Quat::from(b.rotation()));
        let (v, w) = (
            Vec3::from(b.linear_velocity()),
            Vec3::from(b.angular_velocity()),
        );
        if v.length() <= BAIL_FROM {
            return false;
        }
        // where their seat body is, and out to the side getting out puts them
        let from = match seat {
            None => self.vehs[slot].seat.as_ref().map(|s| s.body),
            Some(_) => {
                let id = self.players[k].id;
                self.riders
                    .iter()
                    .find(|r| r.id == id)
                    .and_then(|r| r.seat.as_ref().map(|s| s.body))
            }
        };
        let Some(seat_at) = from.and_then(|b| pose(&self.world, b)).map(|p| p.0) else {
            return false;
        };
        let local = cr.inverse() * (seat_at - cp);
        let side = match seat {
            None if ignition::doorless(&self.vehs[slot].model) => {
                let out = self.exit_out(slot, 1.0);
                if self.players[k].input.look[0] < -ignition::DOOR_FROM {
                    -out
                } else {
                    out
                }
            }
            None => self.exit_side(slot, self.exit_out(slot, 1.6)),
            Some(_) => {
                let s = self.rider_side(k).unwrap_or(-1.0);
                self.exit_side(slot, s * self.exit_out(slot, 1.6))
            }
        };
        let at = cp + cr * Vec3::new(side, local.y, local.z);
        let moving = v + w.cross(at - cp);
        // out of the seat as getting out does, the car left as it is
        match seat {
            None => {
                let id = self.players[k].id;
                self.unseat(slot);
                self.heli_left(slot, Some(id));
                let veh = &mut self.vehs[slot];
                veh.ign.parked = false;
                veh.driver = None;
                self.left_rolling(slot);
            }
            Some(_) => {
                let id = self.players[k].id;
                if let Some(r) = self.riders.iter().position(|r| r.id == id) {
                    let rider = self.riders.remove(r);
                    if let Some(s) = rider.seat {
                        let _ = self.world.remove_constraint(s.weld);
                    }
                    self.remove_obj(rider.obj);
                }
            }
        }
        // a body of their own going as the car went there, clear of it
        let id = self.players[k].id;
        let Ok(shape) = Shape::new_box(Vec3::from(DRIVER_HALF).into()) else {
            return false;
        };
        let Ok(body) = self.world.create_body(
            &shape,
            &BodySettings::new_dynamic()
                .position(v3(at))
                .rotation(cr.into())
                .mass(DRIVER_MASS)
                .friction(0.6)
                .allow_sleeping(false)
                .motion_quality(MotionQuality::LinearCast),
        ) else {
            return false;
        };
        if let Ok(mut b) = self.world.body_mut(body) {
            let _ = b.set_linear_velocity(moving.into());
            let _ = b.set_angular_velocity(w.into());
        }
        let obj = self.add_obj(
            Some(body),
            None,
            vec![Vis {
                kind: "box",
                dims: DRIVER_HALF,
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                // (not drawn: the camera rides it, your body is drawn on it)
                colour: json!({"p": 11 + (id % 6) as u8, "hidden": true}),
            }],
        );
        self.objs[obj].mat = "flesh";
        let model = self.vehs[slot].model;
        println!(
            "play: player {id} bailed out of the {model} at {:.0} km/h",
            moving.length() * 3.6
        );
        self.event("thrown", at, json!({}));
        let p = &mut self.players[k];
        p.held = None;
        p.grip = None;
        p.line = None;
        p.eye = Some(obj);
        p.thrown_from = Some((car, seat));
        p.bailed = true;
        p.mode = Mode::Thrown {
            obj,
            body,
            still: 0.0,
            t: 0.0,
        };
        true
    }
}

impl Game {
    /// For pictures (D-171), `PLAY_CRASH_DEMO=secs,kmh,what`: `secs` s after the first player is in
    /// (the page that films it), a player of the server's
    /// own ("crash") at the wheel of a sedan going at `kmh`, held at it: into the crash yard's wall
    /// square on (`wall`, from `PLAY_CRASH_RUN` m short of it, 30 unless set), or down the race
    /// track's straight, out by Q (`bail`) `PLAY_CRASH_Q` s in (1.5 unless set). Says where.
    pub(crate) fn crash_demo(&mut self) {
        static ASKED: std::sync::OnceLock<Option<(f32, f32, bool)>> = std::sync::OnceLock::new();
        let Some((secs, kmh, bail)) = *ASKED.get_or_init(|| {
            let v = std::env::var("PLAY_CRASH_DEMO").ok()?;
            let f: Vec<&str> = v.split(',').map(str::trim).collect();
            Some((
                f.first()?.parse().ok()?,
                f.get(1)?.parse().ok()?,
                f.get(2) == Some(&"bail"),
            ))
        }) else {
            return;
        };
        let num = |k: &str, or: f32| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(or)
        };
        let d = match self.crash.demo {
            Some(d) => d,
            None => {
                if self.players.is_empty() {
                    return;
                }
                let first = *self.crash.first_in.get_or_insert(self.tick);
                if ((self.tick - first) as f32) < secs / DT {
                    return;
                }
                let Some(d) = self.crash_demo_start(kmh, bail, num("PLAY_CRASH_RUN", 30.0)) else {
                    println!("play: the crash demo found no place");
                    self.crash.demo = Some(Demo {
                        id: u32::MAX,
                        slot: usize::MAX,
                        from: 0,
                        bail,
                        start: Vec3::ZERO,
                        way: Vec3::Z,
                        face: 0.0,
                    });
                    return;
                };
                self.crash.demo = Some(d);
                d
            }
        };
        let Some(k) = self.players.iter().position(|p| p.id == d.id) else {
            return;
        };
        let t = (self.tick - d.from) as f32 * DT;
        let quit_at = num("PLAY_CRASH_Q", 1.5);
        // (held at its speed while its driver is at the wheel: to 3 m short of the wall, or until Q)
        let at_wheel = matches!(self.players[k].mode, Mode::Drive { veh } if veh == d.slot);
        let Some((cp, _)) = pose(&self.world, self.vehs[d.slot].built.chassis) else {
            return;
        };
        let along = (cp - d.start).dot(d.way);
        if std::env::var_os("PLAY_CRASH_TRACE").is_some() && self.tick % 6 == 0 {
            let (_, cr) =
                pose(&self.world, self.vehs[d.slot].built.chassis).unwrap_or((cp, Quat::IDENTITY));
            let fwd = (cr * Vec3::Z).with_y(0.0).normalize_or_zero();
            let side = Vec3::new(d.way.z, 0.0, -d.way.x);
            let v = self
                .world
                .body(self.vehs[d.slot].built.chassis)
                .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
            println!(
                "play: crash trace t {:.2} along {along:.2} aside {:+.4} yaw {:+.3} deg v_aside {:+.3} height {:.3}",
                (self.tick - d.from) as f32 * DT,
                (cp - d.start).dot(side),
                fwd.cross(d.way).y.atan2(fwd.dot(d.way)).to_degrees(),
                v.dot(side),
                cp.y
            );
        }
        let hold = at_wheel
            && if d.bail {
                t < quit_at
            } else {
                // (`PLAY_CRASH_HOLD_TO` m short, 3 unless set: a slow tap held to its touch)
                along < d.face - 2.24 - num("PLAY_CRASH_HOLD_TO", 3.0)
            };
        if hold {
            let v = d.way * kmh / 3.6;
            let veh = &self.vehs[d.slot];
            let bodies: Vec<BodyId> = std::iter::once(veh.built.chassis)
                .chain(
                    veh.built
                        .panels
                        .iter()
                        .filter(|p| p.weld.is_some())
                        .map(|p| p.body),
                )
                .chain(veh.seat.as_ref().map(|s| s.body))
                .collect();
            for b in bodies {
                if let Ok(mut b) = self.world.body_mut(b) {
                    let was = Vec3::from(b.linear_velocity());
                    let _ = b.set_linear_velocity(v.with_y(was.y).into());
                }
            }
        }
        if d.bail && at_wheel && t >= quit_at {
            self.players[k].input.quits += 1;
            println!("play: the crash demo's driver presses Q at {t:.2} s");
        }
        if self.tick % 30 == 0 && t < 12.0 {
            let what = match self.players[k].mode {
                Mode::Drive { .. } => "at the wheel",
                Mode::Thrown { .. } => "thrown",
                Mode::Walk => "on foot",
                Mode::Dead { .. } => "dead",
                _ => "",
            };
            let body = self.players[k]
                .eye
                .and_then(|o| self.objs.get(o))
                .and_then(|o| o.body.map(|b| self.body_at(b)).or(o.fixed.map(|f| f.0)));
            println!(
                "play: crash demo {t:.1} s: the sedan {:.1} m along at {:.0} km/h; its driver {what}{}",
                along,
                self.world
                    .body(self.vehs[d.slot].built.chassis)
                    .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length() * 3.6),
                body.map_or(String::new(), |b| format!(
                    " at ({:.1}, {:.1}, {:.1})",
                    b.x, b.y, b.z
                ))
            );
        }
    }

    /// The crash demo's player, car and place.
    fn crash_demo_start(&mut self, kmh: f32, bail: bool, run: f32) -> Option<Demo> {
        let (start, way, face) = if bail {
            let tr = self.city.track.as_ref()?;
            let mid = (tr.line[0] + tr.line[1]) / 2.0;
            let way = tr.forward.with_y(0.0).normalize_or_zero();
            (mid - way * 90.0, way, 0.0)
        } else {
            let lot = self.city.lot.as_ref()?;
            let w = lot.wall;
            let z = (w[1] + w[3]) / 2.0;
            let face = w[0];
            (Vec3::new(face - 2.24 - run, 0.0, z), Vec3::X, run + 2.24)
        };
        let start = start.with_y(self.floor_at(start.x, start.z, 3.0));
        // (into a pole instead, `PLAY_CRASH_POLE` m short of the wall on its line, D-202's
        // addition: a 0.24 m post, 3 m tall, the softcar lab's)
        let pole = std::env::var("PLAY_CRASH_POLE")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|_| !bail);
        // (or into a parked sedan's tail there, `PLAY_CRASH_CAR` m short of the wall, D-202's
        // addition: the mesh car's car-into-car)
        let parked = std::env::var("PLAY_CRASH_CAR")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|_| !bail);
        let face = match parked {
            Some(short) => {
                let tail = start + way * (face - short);
                let at = tail + way * 2.3;
                let at = at.with_y(self.floor_at(at.x, at.z, 3.0));
                if let Ok(mut f) = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))) {
                    tune(&mut f);
                    let group = self.vehs.len() as u32 + 1;
                    let heading = way.x.atan2(way.z).to_degrees();
                    let _ = self.spawn_vehicle("sedan", f, group, at, heading, false, None);
                }
                face - short
            }
            None => face,
        };
        // (or into a parked sedan's driver's door there, `PLAY_CRASH_SIDE` m short of the wall,
        // D-202 step two: the softcar lab's door hit, caged with the rest under `PLAY_CAGE`;
        // `PLAY_CRASH_SIDE_MODEL` another car than the sedan, its own door's middle on the line,
        // round ten's films)
        let side = std::env::var("PLAY_CRASH_SIDE")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|_| !bail);
        let face = match side {
            Some(short) => {
                let door = start + way * (face - short);
                // (its left, the driver's side, toward the oncoming car; its door's middle on the
                // line)
                let heading = way.z.atan2(-way.x);
                let fwd = Vec3::new(heading.sin(), 0.0, heading.cos());
                let model: &'static str = match std::env::var("PLAY_CRASH_SIDE_MODEL") {
                    Ok(m) if !m.is_empty() => Box::leak(m.into_boxed_str()),
                    _ => "sedan",
                };
                if let Ok(mut f) = vehicle::load(&repo_root().join(vehicle::model_path(model))) {
                    tune(&mut f);
                    // (its driver's door: how far ahead of its middle, how far out its face)
                    let (along, out) = f
                        .panels
                        .iter()
                        .find(|p| p.id == "door_l")
                        .map_or((0.6, 0.86), |p| (p.at[2], p.at[0] + p.size[0] / 2.0));
                    let at = door + way * out - fwd * along;
                    let at = at.with_y(self.floor_at(at.x, at.z, 3.0));
                    let group = self.vehs.len() as u32 + 1;
                    let _ =
                        self.spawn_vehicle(model, f, group, at, heading.to_degrees(), false, None);
                }
                face - short
            }
            None => face,
        };
        let face = match pole {
            Some(short) => {
                let at = start + way * (face - short);
                let at = at.with_y(self.floor_at(at.x, at.z, 3.0) + 1.5);
                if let Ok(b) = self.world.create_body(
                    &Shape::new_cylinder(1.5, 0.12).expect("a post"),
                    &BodySettings::new_static().position(v3(at)).friction(0.8),
                ) {
                    let vis = Vis {
                        kind: "cyl",
                        dims: [1.5, 0.12, 0.12],
                        at: Vec3::ZERO,
                        rot: Quat::IDENTITY,
                        colour: json!({"hex": "#8f8a80"}),
                    };
                    self.add_obj(Some(b), None, vec![vis]);
                }
                face - short
            }
            None => face,
        };
        let slot = self
            .vehs
            .iter()
            .position(|v| v.model == "sedan" && v.driver.is_none())?;
        let (tx, rx) = mpsc::channel();
        drop(rx);
        let id = self.join(tx);
        self.set_name(id, "crash", None);
        let k = self.players.iter().position(|p| p.id == id)?;
        let group = self.vehs[slot].group;
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).ok()?;
        tune(&mut file);
        // (a mesh car, `PLAY_CRASH_MESH`, D-202's addition: its drawn panels the mesh's)
        let mesh = std::env::var_os("PLAY_CRASH_MESH").is_some();
        let full = if mesh {
            let mut f = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).ok()?;
            tune(&mut f);
            Some(f)
        } else {
            None
        };
        let file = if mesh {
            crate::meshcar::stripped(file)
        } else {
            file
        };
        self.despawn_vehicle(slot);
        let heading = way.x.atan2(way.z).to_degrees();
        let slot = self
            .spawn_vehicle("sedan", file, group, start, heading, false, None)
            .ok()?;
        if let Some(full) = full {
            self.add_mesh_car(slot, &full);
        }
        self.enter_vehicle(k, slot).ok()?;
        self.vehs[slot].ign.run = ignition::Run::On;
        let file = &self.vehs[slot].file;
        let top = file.gearbox.ratios.len() as i32;
        let rpm = |n: i32| {
            kmh / 3.6 / file.wheels.radius
                * file.gearbox.ratios[(n - 1) as usize]
                * file.gearbox.final_ratio
                * 60.0
                / std::f32::consts::TAU
        };
        let gear = (1..=top)
            .find(|&n| rpm(n) < 0.9 * file.engine.rpm[1])
            .unwrap_or(top);
        self.set_gear(slot, gear);
        // (what is in its way, for the record)
        let eye = start + Vec3::Y * 0.8;
        let ray = oxijolt::RayCast::new(v3(eye + way * 2.5), (way * 200.0).into());
        let met = self
            .world
            .cast_ray(&ray, &QueryFilter::new())
            .ok()
            .flatten()
            .map_or(f32::NAN, |h| h.fraction * 200.0 + 2.5);
        println!(
            "play: crash demo: player {id} in a sedan from ({:.2}, {:.2}, {:.2}) along ({:.3}, {:.3}) at {kmh} km/h, {}; the first thing in its way {met:.1} m ahead",
            start.x,
            start.y,
            start.z,
            way.x,
            way.z,
            if bail {
                "out by Q".to_string()
            } else {
                format!(
                    "the wall's face {:.1} m ahead{}",
                    face,
                    if pole.is_some() { " (a post)" } else { "" }
                )
            }
        );
        Some(Demo {
            id,
            slot,
            from: self.tick,
            bail,
            start,
            way,
            face,
        })
    }
}
