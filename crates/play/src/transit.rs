//! No more instant hops for players (D-193; the owner, 2026-11-18: "better physical transitions for
//! players, like getting in and out of a car, getting on/off a bike ... see the car door open and
//! squeezing inside the car. see the leg hop over the bike", and "i want us to spend some time looking
//! for these gaps where players hop instantly from one place to another, and find a more realistic
//! physical path instead").
//!
//! - **Getting in** (E at an open door, or at a seat with no door): first the player's own body walks,
//!   as a body that collides (their Jolt character), to the doorway beside the seat (`Stage::Approach`,
//!   at most `APPROACH_PACE` m/s, given up after `APPROACH_MOST` if something stands in the way). There
//!   it is put in the seat (the seat body welded as before) and the body is posed along a path in the
//!   car's frame (`Stage::Move`, `IN_TICKS`): it turns its back to the seat, ducks its head under the
//!   roof and sits on the seat's outer edge with its legs still outside, then pivots on the seat and
//!   swings its legs in last. The door it came by is swung shut once it is in.
//! - **Getting out** (E or Q, the vehicle at `PATH_MOST` or slower; between that and the bail's speed
//!   out at once as before, faster a tumble, D-171): the door on the side you get out opens first
//!   (`Stage::Door`, up to `DOOR_WAIT` for it to swing wide), then the same path backwards: the body
//!   turns to the door, the legs go out, it stands up out of the opening and straightens beside the car,
//!   facing where you look. Only then is it a walking body again (its character made where it stands).
//! - **A door that will not open wide** (against a wall, a car, a zombie): the gap it leaves (its length
//!   times the sine of its angle) sets the pace: under `GAP_FREE` the squeeze is slower, down to
//!   `SLOWEST` of the pace at `GAP_LEAST`; under `GAP_LEAST` nobody gets through, in or out. At the
//!   doorway a door not wide enough is pushed wide by hand first. Out, the other side's door is tried
//!   too; with neither, they are shut in (`Blocked`, `Game::exit_blocked`: where D-196 starts).
//! - **Getting up** after a throw, a fall or a bail: once the body has come to rest, it goes from how it
//!   lay onto its knees and up (`GETUP_TICKS`), not on its feet in one tick; thrown about in a car and
//!   at rest in its cabin, it is brought back up into its seat from how it lay (`SIT_UP_TICKS`).
//! - **A bike** (`BIKE_TICKS`): you walk to its side; it is stood up as before (D-16's one shortcut), and
//!   you swing the far leg up and over its saddle and settle astride, feet down. Off, the leg back over,
//!   and you stand beside it.
//! - **The bus's driver** (round two) stands up out of its seat into the aisle beside it (`bus::STANDS`)
//!   and sits back down from there along a path (`INSIDE_TICKS`); **a beam car** (`BEAM` added to its
//!   number in `slot`) is got into over its side and out the same way, as a car without doors.
//! - **A bike lying on its side** (the owner's q199) is lifted upright by hand first (`Stage::Lift`: a
//!   torque toward upright, at most `LIFT_TORQUE`), then the leg goes over.
//! - **Sent far off** (the pits' help point, the hospital's button, the clear switch, the robot
//!   race from on foot; the owner's q197) by the robots' zap (`Way::Zap`, `zap_player`): sunk into a
//!   puddle, the puddle run over the ground, risen out of it there.
//! - **Meanwhile** nothing but the look does anything (E, Q, the keys and the buttons are let pass); the
//!   car is held on its brakes; the page's eye rides the body's head (`arms::ENTER`, `arms::OUT` and
//!   the path's share in the hands' record) and eases into the seat's view, or out of it, without a cut.
//!   Others see every tick of it: it is the body they always see.

use super::*;
use crate::seats::Car;

/// Getting into a car's seat, and out of it, takes this long at full pace (ticks: 1.2 s).
pub(crate) const IN_TICKS: u64 = 72;
pub(crate) const OUT_TICKS: u64 = 72;
/// Onto a bike, and off it (ticks: 0.9 s).
pub(crate) const BIKE_TICKS: u64 = 54;
/// A player's zap (D-189's numbers for a robot's, its run shortened for the long ways a player is
/// sent): sinking, the run at `ZAP_RUN` m/s between its least and most, rising (s); how deep the body
/// goes into the puddle (m, the page's `PUDDLE_DEEP`); how far from each end the puddle fades (m).
const ZAP_SINK: f32 = 0.5;
const ZAP_RUN: f32 = 18.0;
const ZAP_RUN_LEAST: f32 = 0.25;
const ZAP_RUN_MOST: f32 = 1.0;
const ZAP_RISE: f32 = 0.6;
const ZAP_DEEP: f32 = 2.0;
const ZAP_FADE: f32 = 2.5;
/// Back up in the seat from how the body lay in the car (ticks: 0.6 s).
pub(crate) const SIT_UP_TICKS: u64 = 36;
/// Up off the ground after a throw (ticks: 1.1 s): onto the knees by `KNEEL_AT` of it, then up.
pub(crate) const GETUP_TICKS: u64 = 66;
const KNEEL_AT: f32 = 0.45;
/// Walking to the doorway or the bike's side: at most this pace (m/s), within this of the spot it is
/// there (m), and given up after this long (ticks: 2 s).
pub(crate) const APPROACH_PACE: f32 = 2.0;
pub(crate) const AT_SPOT: f32 = 0.12;
pub(crate) const APPROACH_MOST: u64 = 120;
/// Picking up pace walking to the spot (m/s²): a walk's start, not a jump to its pace.
const APPROACH_ACCEL: f32 = 6.0;
/// Held short of the spot (by the open door, a mirror), this near is near enough to begin (m).
const NEAR_ENOUGH: f32 = 0.6;
/// Getting out along a path only from a vehicle this slow or slower (m/s): faster, a seated squeeze
/// out is not what anyone does; out at once below the bail's speed as before (D-171), tumbling above.
pub(crate) const PATH_MOST: f32 = 1.5;
/// Getting out: the door given this long to swing wide (ticks: 0.6 s), and no longer.
pub(crate) const DOOR_WAIT: u64 = 36;
/// The gap a door leaves (m): from this up the squeeze is at full pace; under the least nobody gets
/// through; between, slower down to `SLOWEST` of the pace.
pub(crate) const GAP_FREE: f32 = 0.55;
pub(crate) const GAP_LEAST: f32 = 0.3;
pub(crate) const SLOWEST: f32 = 0.35;
/// Lifting a fallen bike (the owner's q199: "keep the behavior but let's watch the bike be moved
/// upright instead of instant snapping, might involve having to get back on the bike"): the most
/// torque the hands put on it (N·m: a 200 kg motorbike's weight 0.4 m out from its tyres is about
/// 800), how hard toward upright by its lean (N·m a radian) and against its turning (N·m s), upright
/// enough within `LIFT_DONE` (its up's height), and given up after `LIFT_MOST` (ticks: 3 s).
const LIFT_TORQUE: f32 = 1600.0;
const LIFT_K: f32 = 1400.0;
const LIFT_D: f32 = 260.0;
const LIFT_DONE: f32 = 0.985;
const LIFT_MOST: u64 = 180;
/// Out of a beam car: this far to its side (m, as `exit_beam` has always stood them).
const BEAM_OUT: f32 = 1.5;
/// Where someone stands to get on a bike: this far to its side of its middle (m), and back along it.
const BIKE_SIDE: f32 = 0.55;
const BIKE_BACK: f32 = -0.2;

/// Getting out could not be done by any door (D-193, for D-196's being stuck in a wreck to start
/// from): the car, the seat (none: the driver's), and each door tried with the gap it left (m), the
/// side first asked for first. Both sides' doors are tried before this is said.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Blocked {
    pub(crate) slot: usize,
    pub(crate) seat: Option<usize>,
    pub(crate) tried: Vec<(usize, f32)>,
}

/// A beam car's number in a move's `slot`: this added to it (the Jolt cars' slots are below).
pub(crate) const BEAM: usize = 1 << 20;
/// The bus's driver (and anyone else seated from inside a vehicle): from where they stand in it into
/// the seat beside them, and back up (ticks: 0.8 s).
pub(crate) const INSIDE_TICKS: u64 = 48;

/// Which move.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Way {
    CarIn,
    CarOut,
    BikeOn,
    BikeOff,
    /// Up off the ground after a throw, a fall or a bail (the thrown body come to rest).
    GetUp,
    /// Back up in the seat after being thrown about in the car (D-171's `back_in_seat`).
    SitUp,
    /// Sent far off (the pits' help point, the hospital's button, the race's clear switch, the robot
    /// race from on foot) by the robots' zap (D-189's puddle; the owner's q197): sunk into an
    /// electric puddle where they stand, the puddle run over the ground, risen out of it there.
    Zap,
}

/// Where in the move.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Stage {
    /// Walking to where the move starts, since this tick.
    Approach { since: u64 },
    /// Getting out: the door swinging open, since this tick.
    Door { since: u64 },
    /// Getting on a bike lying on its side: lifting it upright by hand first, since this tick, and
    /// how far it leaned then (its up's height, 1 upright).
    Lift { since: u64, from: f32 },
    /// The body along its path: this far (0 to 1).
    Move { q: f32 },
}

/// A body on the path: its root and turn in the vehicle's frame (as `puppet_pose` takes them) and its
/// joints.
#[derive(Clone, Debug)]
pub(crate) struct Key {
    pub(crate) root: Vec3,
    pub(crate) rot: Quat,
    pub(crate) act: Vec<f32>,
}

impl Key {
    fn mix(&self, b: &Key, w: f32) -> Key {
        Key {
            root: self.root.lerp(b.root, w),
            rot: self.rot.slerp(b.rot, w).normalize(),
            act: self
                .act
                .iter()
                .zip(&b.act)
                .map(|(x, y)| x + (y - x) * w)
                .collect(),
        }
    }
}

/// A player getting in or out (or on or off).
pub(crate) struct Transit {
    pub(crate) way: Way,
    pub(crate) slot: usize,
    /// The vehicle's chassis when it began (a slot made again is another vehicle).
    pub(crate) chassis: Option<BodyId>,
    /// The seat: none the driver's, else the passenger seat's number.
    pub(crate) seat: Option<usize>,
    /// The door (its panel's index), if the way is by one.
    pub(crate) door: Option<usize>,
    /// The side (the vehicle's +x 1, its -x -1).
    pub(crate) side: f32,
    /// Where the body stands outside, in the vehicle's frame (its feet; y is found on the floor).
    pub(crate) spot: Vec3,
    pub(crate) stage: Stage,
    /// The path (each key at its share of the way) once the move has begun.
    pub(crate) path: Vec<(f32, Key)>,
    /// The move's length at full pace (ticks).
    pub(crate) ticks: u64,
    /// The seat's squeak made on the way (the hips on the seat).
    pub(crate) squeaked: bool,
    /// Getting out: the doors tried already and the gap each left (the other side's is tried
    /// before giving up).
    pub(crate) tried: Vec<(usize, f32)>,
    /// Getting up: the body as it lay (each part in the world), which the path leaves first.
    pub(crate) from_parts: Vec<(Vec3, Quat)>,
    /// Getting in: the tick the door was pushed wide by hand at the doorway, if it was.
    pub(crate) pushed: Option<u64>,
    /// A zap: the share of its time the sinking ends at and the share the run ends at; and the car to
    /// be got into at its end (its slot and its driver's door), for the robot race from on foot.
    pub(crate) zap: Option<(f32, f32)>,
    pub(crate) then_in: Option<(usize, Option<usize>)>,
    /// Getting on a bike: whether it has been lifted upright (or stood so).
    pub(crate) lifted: bool,
}

/// smoothstep, 0 to 1.
pub(crate) fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The body `q` of the way along `path` (each segment eased: a step, then the next).
pub(crate) fn along(path: &[(f32, Key)], q: f32) -> Option<Key> {
    let first = path.first()?;
    if q <= first.0 {
        return Some(first.1.clone());
    }
    for w in path.windows(2) {
        let ((a, ka), (b, kb)) = (&w[0], &w[1]);
        if q <= *b {
            let t = if b > a { (q - a) / (b - a) } else { 1.0 };
            return Some(ka.mix(kb, ease(t)));
        }
    }
    path.last().map(|l| l.1.clone())
}

/// The pace by a door's gap (m): 1 from `GAP_FREE`, `SLOWEST` at `GAP_LEAST`.
pub(crate) fn pace_by_gap(gap: f32) -> f32 {
    if gap >= GAP_FREE {
        1.0
    } else {
        SLOWEST + (1.0 - SLOWEST) * ((gap - GAP_LEAST) / (GAP_FREE - GAP_LEAST)).clamp(0.0, 1.0)
    }
}

/// A joint axis of `act` set (rad).
fn set(act: &mut [f32], part: usize, axis: usize, radians: f32) {
    astride::set(act, part, axis, radians);
}

/// The stand with the knees a little bent and the head and back ducked by `duck` (rad at the waist).
fn ducked(stand: &[f32], duck: f32, knee: f32) -> Vec<f32> {
    let mut a = stand.to_vec();
    set(&mut a, h::ABDOMEN, 0, duck * 0.6);
    set(&mut a, h::CHEST, 0, duck * 0.4);
    set(&mut a, h::HEAD, 0, duck * 0.3);
    for (thigh, shin) in [(h::THIGH_L, h::SHIN_L), (h::THIGH_R, h::SHIN_R)] {
        set(&mut a, thigh, 0, -knee * 0.6);
        set(&mut a, shin, 0, -knee);
    }
    a
}

/// A turn about the vertical by `yaw` (rad, left positive): the body's +z (its front) toward
/// (sin yaw, 0, cos yaw).
fn yawed(yaw: f32) -> Quat {
    Quat::from_rotation_y(yaw)
}

impl Game {
    /// Whether players get in and out along a path (D-193), not at once.
    pub(crate) fn transits(&self) -> bool {
        // (and the world's `player_paths`, triage, D-214: off, every way in and out at once as
        // before D-193; a move under way finishes)
        self.transit_on && self.settings.on(settings::K::PlayerPaths)
    }

    /// Whether player `k`, in a vehicle, would tumble out of it if they left it now (D-171's bail: a
    /// car going faster than a walk; a bike as fast).
    pub(crate) fn bails_now(&self, k: usize) -> bool {
        self.moving_over(k, crash::BAIL_FROM)
    }

    /// Whether the vehicle player `k` is in moves faster than `speed` (m/s).
    fn moving_over(&self, k: usize, speed: f32) -> bool {
        let slot = match self.players[k].mode {
            Mode::Drive { veh } => veh,
            Mode::Ride {
                car: Car::Jolt(slot),
            } => slot,
            Mode::Beam { car } => {
                return self
                    .beams
                    .get(car)
                    .is_some_and(|b| b.body.velocity().length() > speed);
            }
            _ => return false,
        };
        self.vehs.get(slot).is_some_and(|v| {
            self.world
                .body(v.built.chassis)
                .is_ok_and(|b| Vec3::from(b.linear_velocity()).length() > speed)
        })
    }

    /// A move's vehicle's place and turn: a Jolt car's chassis, or a beam car's frame (`BEAM`).
    pub(crate) fn veh_frame(&self, slot: usize) -> Option<(Vec3, Quat)> {
        if slot >= BEAM {
            self.beams.get(slot - BEAM).map(|b| b.body.frame())
        } else {
            pose(&self.world, self.vehs.get(slot)?.built.chassis)
        }
    }

    /// A move's vehicle's model.
    fn veh_model(&self, slot: usize) -> &'static str {
        if slot >= BEAM {
            self.beams.get(slot - BEAM).map_or("", |b| b.model)
        } else {
            self.vehs.get(slot).map_or("", |v| v.model)
        }
    }

    /// Whether a move in vehicle `slot` is from where one stands inside it (the bus).
    fn stands_inside(&self, slot: usize) -> bool {
        self.veh_model(slot) == "bus"
    }

    /// The seat `seat` (none: the driver's) of car `slot` as built, in its chassis's frame.
    fn seat_local(&self, slot: usize, seat: Option<usize>) -> Option<Vec3> {
        if slot >= BEAM {
            let (cp, cr) = self.veh_frame(slot)?;
            let (sp, _) = self.beam_seat(slot - BEAM);
            return Some(cr.inverse() * (sp - cp));
        }
        let v = self.vehs.get(slot)?;
        match seat {
            None => Some(
                v.file
                    .panels
                    .iter()
                    .find(|p| p.id == "seat_l")
                    .map_or(Vec3::from(SEAT), |p| Vec3::from(p.at)),
            ),
            Some(n) => Self::passenger_panels(&v.file)
                .get(n)
                .map(|p| Vec3::from(p.at)),
        }
    }

    /// The gap door `i` of car `slot` leaves (m): its length along the car times the sine of how far
    /// it is open; none if it hangs no more (torn off: no door).
    pub(crate) fn door_gap(&self, slot: usize, i: usize) -> Option<f32> {
        let v = self.vehs.get(slot)?;
        let p = v.built.panels.get(i)?;
        p.weld?;
        if self.door_shut(slot, i) {
            return Some(0.0);
        }
        let angle = p.hinge_angle(&self.world)?;
        let len = v.file.panels.iter().find(|q| q.id == p.id)?.size[2];
        Some(len * angle.abs().min(std::f32::consts::FRAC_PI_2).sin())
    }

    /// The pace a move's door allows now (1 with none).
    fn door_pace(&self, t: &Transit) -> f32 {
        t.door
            .and_then(|i| self.door_gap(t.slot, i))
            .map_or(1.0, pace_by_gap)
    }

    /// Player `k` on foot begins to get into seat `seat` of car `slot` by the doorway of seat `via`
    /// (none: the driver's) and its door `door` (D-193): they walk to that doorway first. False if
    /// this car is not got into so (the bus, a beam car).
    pub(crate) fn begin_in(
        &mut self,
        k: usize,
        slot: usize,
        seat: Option<usize>,
        via: Option<usize>,
        door: Option<usize>,
    ) -> bool {
        // (not from inside a vehicle's room, the limo's riders' or a van's box: they sit down where
        // they stand, as before)
        if !self.transits()
            || self.players[k].mode != Mode::Walk
            || self.players[k].character.is_none()
            || (self.players[k].aboard.is_some()
                && self.vehs.get(slot).is_none_or(|v| v.model != "bus"))
            || self.vehs.get(slot).is_none()
        {
            return false;
        }
        let bike = self.vehs[slot].file.kind == "bike";
        if bike && astride::astride(self.vehs[slot].model).is_none() {
            return false;
        }
        let Some((cp, cr)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return false;
        };
        let feet = self.feet_of(k).unwrap_or(cp);
        let (side, spot) = if bike {
            // (from the side they stand on, in the bike's heading: a bike lying down is stood up
            // where it lies, facing as it faced)
            let f = (cr * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
            let left = Vec3::Y.cross(f);
            let s = if (feet - cp).dot(left) >= 0.0 {
                1.0
            } else {
                -1.0
            };
            (s, Vec3::new(s * BIKE_SIDE, 0.0, BIKE_BACK))
        } else if self.stands_inside(slot) {
            // (standing in it beside the seat, where getting up has always stood them)
            let Some(at) = self.seat_local(slot, via) else {
                return false;
            };
            let spot = crate::bus::STANDS;
            (if at.x >= spot.x { 1.0 } else { -1.0 }, spot)
        } else {
            let Some(at) = self.seat_local(slot, via) else {
                return false;
            };
            let s = if at.x >= 0.0 { 1.0 } else { -1.0 };
            (s, Vec3::new(s * self.out_from(slot), 0.0, at.z))
        };
        let chassis = self.vehs[slot].built.chassis;
        let ticks = if bike {
            BIKE_TICKS
        } else if self.stands_inside(slot) {
            INSIDE_TICKS
        } else {
            IN_TICKS
        };
        let p = &mut self.players[k];
        p.held = None;
        p.line = None;
        p.lean = 0.0;
        p.entry = None;
        p.transit = Some(Transit {
            way: if bike { Way::BikeOn } else { Way::CarIn },
            slot,
            chassis: Some(chassis),
            seat,
            door,
            side,
            spot,
            stage: Stage::Approach { since: self.tick },
            path: Vec::new(),
            ticks,
            squeaked: false,
            tried: Vec::new(),
            from_parts: Vec::new(),
            pushed: None,
            zap: None,
            then_in: None,
            lifted: false,
        });
        true
    }

    /// Player `k` on foot begins to get into beam car `car` (D-39): they walk to its side by the
    /// driver's seat, then step over its side into the seat, as into a car without doors.
    pub(crate) fn begin_in_beam(&mut self, k: usize, car: usize) -> bool {
        if !self.transits()
            || self.players[k].mode != Mode::Walk
            || self.players[k].character.is_none()
            || car >= self.beams.len()
        {
            return false;
        }
        let slot = BEAM + car;
        let Some(at) = self.seat_local(slot, None) else {
            return false;
        };
        let s = if at.x >= 0.0 { 1.0 } else { -1.0 };
        let p = &mut self.players[k];
        p.held = None;
        p.line = None;
        p.lean = 0.0;
        p.entry = None;
        p.transit = Some(Transit {
            way: Way::CarIn,
            slot,
            chassis: None,
            seat: None,
            door: None,
            side: s,
            spot: Vec3::new(s * BEAM_OUT, 0.0, at.z),
            stage: Stage::Approach { since: self.tick },
            path: Vec::new(),
            ticks: IN_TICKS,
            squeaked: false,
            tried: Vec::new(),
            from_parts: Vec::new(),
            pushed: None,
            zap: None,
            then_in: None,
            lifted: false,
        });
        true
    }

    /// Player `k`'s feet, on foot.
    fn feet_of(&self, k: usize) -> Option<Vec3> {
        self.players[k]
            .character
            .and_then(|c| self.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
    }

    /// The spot of `t` in the world now: on the floor beside its vehicle. A bike's in its heading
    /// alone (it may lie on its side).
    fn spot_now(&self, t: &Transit) -> Option<Vec3> {
        let (cp, cr) = self.veh_frame(t.slot)?;
        if self.stands_inside(t.slot) {
            return Some(cp + cr * t.spot);
        }
        let turn = if matches!(t.way, Way::BikeOn | Way::BikeOff) {
            let f = (cr * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
            Quat::from_rotation_arc(Vec3::Z, f)
        } else {
            cr
        };
        let at = cp + turn * t.spot;
        Some(at.with_y(self.floor_at(at.x, at.z, cp.y + 1.0)))
    }

    /// Player `k` driving or riding begins to get out (or off) by hand (E or Q), below the bail's
    /// speed (D-193): the door on the side they get out opened first. False if this one is not got
    /// out of so (then the caller gets them out as before).
    pub(crate) fn begin_out(&mut self, k: usize) -> bool {
        if !self.transits() || self.players[k].transit.is_some() || self.moving_over(k, PATH_MOST) {
            return false;
        }
        let (slot, seat) = match self.players[k].mode {
            Mode::Drive { veh } => (veh, None),
            Mode::Ride {
                car: Car::Jolt(slot),
            } => {
                let id = self.players[k].id;
                let n = self.riders.iter().find(|r| r.id == id).map_or(0, |r| r.n);
                (slot, Some(n))
            }
            Mode::Beam { car } => {
                // (a beam car: up and over its side, as out of a car without doors)
                let slot = BEAM + car;
                let Some(at) = self.seat_local(slot, None) else {
                    return false;
                };
                let s = if at.x >= 0.0 { 1.0 } else { -1.0 };
                self.players[k].entry = None;
                self.players[k].transit = Some(Transit {
                    way: Way::CarOut,
                    slot,
                    chassis: None,
                    seat: None,
                    door: None,
                    side: s,
                    spot: Vec3::new(s * BEAM_OUT, 0.0, at.z),
                    stage: Stage::Move { q: 0.0 },
                    path: Vec::new(),
                    ticks: OUT_TICKS,
                    squeaked: false,
                    tried: Vec::new(),
                    from_parts: Vec::new(),
                    pushed: None,
                    zap: None,
                    then_in: None,
                    lifted: false,
                });
                if !self.start_move(k) {
                    self.players[k].transit = None;
                    return false;
                }
                return true;
            }
            _ => return false,
        };
        let Some(v) = self.vehs.get(slot) else {
            return false;
        };
        if v.model == "bus" {
            // (the bus's driver: up out of the seat, standing in the aisle beside it, D-111)
            let chassis = v.built.chassis;
            let Some(at) = self.seat_local(slot, None) else {
                return false;
            };
            let spot = crate::bus::STANDS;
            self.players[k].entry = None;
            self.players[k].transit = Some(Transit {
                way: Way::CarOut,
                slot,
                chassis: Some(chassis),
                seat: None,
                door: None,
                side: if at.x >= spot.x { 1.0 } else { -1.0 },
                spot,
                stage: Stage::Move { q: 0.0 },
                path: Vec::new(),
                ticks: INSIDE_TICKS,
                squeaked: false,
                tried: Vec::new(),
                from_parts: Vec::new(),
                pushed: None,
                zap: None,
                then_in: None,
                lifted: false,
            });
            if !self.start_move(k) {
                self.players[k].transit = None;
                return false;
            }
            return true;
        }
        let bike = v.file.kind == "bike";
        if bike && (astride::astride(v.model).is_none() || v.built.rider.is_none()) {
            return false;
        }
        let look = self.players[k].input.look[0];
        let (side, spot, door) = if bike {
            // (off on the side you look, left unless you look right, as before)
            let s = if look < -ignition::DOOR_FROM {
                -1.0
            } else {
                1.0
            };
            (s, Vec3::new(s * BIKE_SIDE, 0.0, BIKE_BACK), None)
        } else {
            let Some(at) = self.seat_local(slot, seat) else {
                return false;
            };
            let own = if at.x >= 0.0 { 1.0 } else { -1.0 };
            let s = if seat.is_none() && ignition::doorless(v.model) {
                // (off on the side you look, D-96's addition)
                if look < -ignition::DOOR_FROM {
                    -1.0
                } else {
                    1.0
                }
            } else {
                // (out on the other side when zombies are at your window, D-101)
                self.exit_side(slot, own).signum()
            };
            let door = self.door_by(slot, s, at.z);
            (s, Vec3::new(s * self.out_from(slot), 0.0, at.z), door)
        };
        let chassis = self.vehs[slot].built.chassis;
        let id = self.players[k].id;
        let stage = match door {
            Some(i) => {
                self.open_door(slot, i, Some(id));
                Stage::Door { since: self.tick }
            }
            None => Stage::Move { q: 0.0 },
        };
        self.players[k].entry = None;
        self.players[k].transit = Some(Transit {
            way: if bike { Way::BikeOff } else { Way::CarOut },
            slot,
            chassis: Some(chassis),
            seat,
            door,
            side,
            spot,
            stage,
            path: Vec::new(),
            ticks: if bike { BIKE_TICKS } else { OUT_TICKS },
            squeaked: false,
            tried: Vec::new(),
            from_parts: Vec::new(),
            pushed: None,
            zap: None,
            then_in: None,
            lifted: false,
        });
        if matches!(stage, Stage::Move { .. }) && !self.start_move(k) {
            self.players[k].transit = None;
            return false;
        }
        true
    }

    /// How far out from car `slot`'s middle someone stands beside it to get in or out (m): where getting
    /// out has always stood them (1.6 by a door, 1.0 from a car without, D-96, D-170).
    fn out_from(&self, slot: usize) -> f32 {
        let usual = if ignition::doorless(self.vehs[slot].model) {
            1.0
        } else {
            1.6
        };
        usual
    }

    /// The door of car `slot` on side `s` nearest `z` along it that reaches a seat.
    fn door_by(&self, slot: usize, s: f32, z: f32) -> Option<usize> {
        let n = self.passenger_seats(Car::Jolt(slot));
        std::iter::once(None)
            .chain((0..n).map(Some))
            .filter_map(|seat| self.seat_door(slot, seat))
            .filter_map(|i| {
                let p = &self.vehs[slot].built.panels[i];
                (p.at.x.signum() == s).then(|| (i, (p.at.z - z).abs()))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Each tick for player `k` while they get in or out: true if it took their tick (nothing else of
    /// theirs runs), false if there is none (or it has just been called off).
    pub(crate) fn transit_tick(&mut self, k: usize) -> bool {
        let Some(t) = self.players[k].transit.as_ref() else {
            return false;
        };
        let (way, stage, slot, chassis, seat) = (t.way, t.stage, t.slot, t.chassis, t.seat);
        // (the vehicle still the one it was, and they still where the move has them)
        let same = if slot >= BEAM {
            slot - BEAM < self.beams.len()
        } else {
            self.vehs
                .get(slot)
                .is_some_and(|v| Some(v.built.chassis) == chassis)
        };
        let mode = self.players[k].mode;
        let placed = match stage {
            Stage::Approach { .. } | Stage::Lift { .. } => {
                mode == Mode::Walk
                    && self.players[k].character.is_some()
                    && self.players[k].grabber.is_none()
                    && !self.in_bubble(k)
                    && same
                    && (slot >= BEAM || self.seat_free(Car::Jolt(slot), seat))
            }
            _ if way == Way::GetUp => {
                matches!(mode, Mode::Thrown { body, .. } if Some(body) == chassis)
            }
            _ if way == Way::Zap => mode == Mode::Walk && self.players[k].character.is_some(),
            _ => match (seat, mode) {
                (None, Mode::Drive { veh }) => veh == slot && same,
                (None, Mode::Beam { car }) => car + BEAM == slot && same,
                (Some(_), Mode::Ride { car }) => car == Car::Jolt(slot) && same,
                _ => false,
            },
        };
        if !placed {
            self.players[k].transit = None;
            return false;
        }
        match stage {
            Stage::Approach { since } => self.walk_to_spot(k, since),
            Stage::Lift { since, .. } => self.lift_bike(k, since),
            Stage::Door { since } => {
                self.hold_still(k);
                let gap = self.players[k]
                    .transit
                    .as_ref()
                    .and_then(|t| t.door)
                    .and_then(|i| self.door_gap(slot, i))
                    .unwrap_or(f32::INFINITY);
                if gap >= GAP_FREE || self.tick >= since + DOOR_WAIT {
                    if gap < GAP_LEAST {
                        self.squeeze_fails(k, way);
                    } else if !self.start_move(k) {
                        self.players[k].transit = None;
                    }
                }
            }
            Stage::Move { q } => {
                self.hold_still(k);
                let Some(t) = self.players[k].transit.as_ref() else {
                    return true;
                };
                let pace = self.door_pace(t);
                let was = q;
                let q = (q + pace / t.ticks as f32).min(1.0);
                // (a zap: at the end of the sinking, the body is where the puddle will rise)
                if let (Way::Zap, Some((s1, _))) = (way, t.zap)
                    && was < s1
                    && q >= s1
                {
                    let to = t.spot;
                    self.zap_across(k, to);
                }
                let Some(t) = self.players[k].transit.as_ref() else {
                    return true;
                };
                let squeak = !t.squeaked
                    && match way {
                        Way::CarIn | Way::BikeOn => q >= 0.45,
                        Way::CarOut | Way::BikeOff => q > 0.0,
                        Way::GetUp | Way::SitUp | Way::Zap => false,
                    };
                if let Some(t) = self.players[k].transit.as_mut() {
                    t.stage = Stage::Move { q };
                    t.squeaked |= squeak;
                }
                if squeak {
                    let at = self.seat_point(k).unwrap_or(Vec3::ZERO);
                    let id = self.players[k].id;
                    let kind = if matches!(way, Way::BikeOn | Way::BikeOff) {
                        "saddle_creak"
                    } else {
                        "seat_squeak"
                    };
                    self.event(kind, at, json!({"by": id}));
                }
                if q >= 1.0 {
                    self.finish_transit(k);
                }
            }
        }
        true
    }

    /// Where player `k`'s hips are as posed (for a sound), or their feet.
    fn seat_point(&self, k: usize) -> Option<Vec3> {
        self.players[k]
            .stride
            .pose
            .as_ref()
            .and_then(|p| p.get(h::PELVIS))
            .map(|p| p.0)
            .or_else(|| self.feet_of(k))
    }

    /// The vehicle player `k` is in held on its brakes while they move in it, its rider (a bike's)
    /// still steering it upright.
    fn hold_still(&mut self, k: usize) {
        if let Mode::Drive { veh } = self.players[k].mode {
            let mut input = self.players[k].input;
            input.f = 0.0;
            input.s = 0.0;
            input.hb = true;
            input.run = false;
            let (mut shifted, mut grind) = (None, false);
            self.drive_with(Some(k), veh, input, &mut shifted, &mut grind);
        } else if let Mode::Beam { car } = self.players[k].mode {
            let mut input = self.players[k].input;
            input.f = 0.0;
            input.s = 0.0;
            input.hb = true;
            input.run = false;
            self.drive_beam_with(Some(k), car, input);
        }
    }

    /// Walking to the doorway (or the bike's side): the body moves as a body that collides, at most
    /// `APPROACH_PACE`; there, the move begins; held back too long, it is given up.
    fn walk_to_spot(&mut self, k: usize, since: u64) {
        let Some(spot) = self.players[k]
            .transit
            .as_ref()
            .and_then(|t| self.spot_now(t))
        else {
            self.players[k].transit = None;
            return;
        };
        let Some(feet) = self.feet_of(k) else {
            self.players[k].transit = None;
            return;
        };
        let d = (spot - feet).with_y(0.0);
        let far = d.length();
        // (there, or as near as the car's open door lets them come: held still short of the spot, the
        // move begins from where they stand)
        let held = self.tick > since + 15 && self.players[k].went.with_y(0.0).length() < 0.15;
        if far <= AT_SPOT || (held && far < NEAR_ENOUGH) {
            // (a door not wide enough at the doorway (it swung against them on the way, or hangs
            // half open) is pushed wide by hand, and given a moment to swing)
            let (slot, door, pushed) = {
                let t = self.players[k].transit.as_ref().unwrap();
                (t.slot, t.door, t.pushed)
            };
            if let Some(i) = door {
                let gap = self.door_gap(slot, i).unwrap_or(f32::INFINITY);
                if gap < GAP_FREE {
                    match pushed {
                        None => {
                            let id = self.players[k].id;
                            self.open_door(slot, i, Some(id));
                            let tick = self.tick;
                            if let Some(t) = self.players[k].transit.as_mut() {
                                t.pushed = Some(tick);
                            }
                            return;
                        }
                        Some(at) if self.tick < at + DOOR_WAIT => return,
                        _ => {}
                    }
                }
            }
            if !self.start_move(k) {
                self.players[k].transit = None;
            }
            return;
        }
        if self.tick >= since + APPROACH_MOST || far > 4.0 {
            println!(
                "play: player {} could not reach the {}'s side ({far:.2} m short)",
                self.players[k].id,
                self.veh_model(self.players[k].transit.as_ref().unwrap().slot)
            );
            self.players[k].transit = None;
            return;
        }
        let Some(cid) = self.players[k].character else {
            return;
        };
        let foot = self.settings.foot();
        // (picking up pace as a walk does, and slowing to the spot)
        let was = self.players[k].went.with_y(0.0).length();
        let pace = APPROACH_PACE
            .min(0.4 + far * 3.0)
            .min(was + APPROACH_ACCEL * DT);
        let (supported, vy) = self.world.character(cid).map_or((true, 0.0), |c| {
            (
                c.ground_state() == oxijolt::GroundState::OnGround,
                Vec3::from(c.linear_velocity()).y,
            )
        });
        let mut vel = d / far * pace;
        vel.y = if supported {
            0.0
        } else {
            vy - foot.gravity * DT
        };
        if let Ok(mut cm) = self.world.character_mut(cid) {
            let _ = cm.set_linear_velocity(vel.into());
        }
        let _ = self.world.update_character(
            cid,
            DT,
            oxijolt::Vec3::new(0.0, -foot.gravity, 0.0),
            &ExtendedUpdateSettings::default(),
            &QueryFilter::new(),
        );
        if let Some(now) = self.feet_of(k) {
            let went = (now - feet) / DT;
            self.players[k].went = went;
            if !self.players_pass()
                && let Ok(mut cm) = self.world.character_mut(cid)
            {
                let _ = cm.set_linear_velocity(went.into());
            }
        }
        self.players[k].vel = Vec3::ZERO;
    }

    /// Lifting the fallen bike of player `k`'s move upright by hand: a torque about the line it lies
    /// along, toward upright and against its turning, no more than the hands give (`LIFT_TORQUE`);
    /// upright, the leg goes over (`start_move`); not upright in `LIFT_MOST`, given up.
    fn lift_bike(&mut self, k: usize, since: u64) {
        let Some(slot) = self.players[k].transit.as_ref().map(|t| t.slot) else {
            return;
        };
        let Some(chassis) = self.vehs.get(slot).map(|v| v.built.chassis) else {
            self.players[k].transit = None;
            return;
        };
        let Some((_, r)) = pose(&self.world, chassis) else {
            self.players[k].transit = None;
            return;
        };
        let up = r * Vec3::Y;
        if up.y >= LIFT_DONE {
            if !self.start_move(k) {
                self.players[k].transit = None;
            }
            return;
        }
        if self.tick >= since + LIFT_MOST {
            println!(
                "play: player {} could not lift the {} (its up at {:.2})",
                self.players[k].id, self.vehs[slot].model, up.y
            );
            self.players[k].transit = None;
            return;
        }
        let axis = up.cross(Vec3::Y);
        let lean = axis.length().asin().max(if up.y < 0.0 { 1.0 } else { 0.0 });
        let axis = axis.normalize_or(r * Vec3::Z);
        let spin = self
            .world
            .body(chassis)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.angular_velocity()));
        let want = (LIFT_K * lean - LIFT_D * spin.dot(axis)).clamp(-LIFT_TORQUE, LIFT_TORQUE);
        self.wake_whole(slot);
        if let Ok(mut b) = self.world.body_mut(chassis) {
            let _ = b.add_torque((axis * want).into());
        }
    }

    /// Nobody gets through the door's gap: in, they stay on their feet; out, they stay in the seat,
    /// and the door is swung shut again.
    fn squeeze_fails(&mut self, k: usize, way: Way) {
        // (out: the other side's door tried first, if it has one not yet tried)
        if way == Way::CarOut && self.try_other_door(k) {
            return;
        }
        let Some(t) = self.players[k].transit.take() else {
            return;
        };
        let gap = t.door.and_then(|i| self.door_gap(t.slot, i)).unwrap_or(0.0);
        println!(
            "play: player {} could not squeeze {} the {} (the door's gap {gap:.2} m)",
            self.players[k].id,
            if way == Way::CarIn { "into" } else { "out of" },
            self.vehs[t.slot].model
        );
        if way == Way::CarOut
            && let Some(i) = t.door
        {
            let at = self.tick + doors::OUT_SHUTS / 2;
            self.close_door_at(t.slot, i, at);
        }
        let at = self.seat_point(k).unwrap_or(Vec3::ZERO);
        let id = self.players[k].id;
        self.event("squeeze_fail", at, json!({"by": id}));
        if way == Way::CarOut {
            let mut tried = t.tried;
            if let Some(i) = t.door {
                tried.push((i, gap));
            }
            self.exit_blocked(
                k,
                Blocked {
                    slot: t.slot,
                    seat: t.seat,
                    tried,
                },
            );
        }
    }

    /// Getting out of car `slot`'s door on the side first asked for left too narrow a gap: the other
    /// side's door, if there is one not tried, opened and waited for instead. Whether it is.
    fn try_other_door(&mut self, k: usize) -> bool {
        let Some(t) = self.players[k].transit.as_ref() else {
            return false;
        };
        let (slot, side, seat) = (t.slot, -t.side, t.seat);
        let Some(i) = t.door else {
            return false;
        };
        if !t.tried.is_empty() {
            return false;
        }
        let gap = self.door_gap(slot, i).unwrap_or(0.0);
        let Some(at) = self.seat_local(slot, seat) else {
            return false;
        };
        let Some(other) = self.door_by(slot, side, at.z) else {
            return false;
        };
        let id = self.players[k].id;
        let spot = Vec3::new(side * self.out_from(slot), 0.0, at.z);
        let tick = self.tick;
        self.close_door_at(slot, i, tick + doors::OUT_SHUTS / 2);
        self.open_door(slot, other, Some(id));
        if let Some(t) = self.players[k].transit.as_mut() {
            t.tried.push((i, gap));
            t.door = Some(other);
            t.side = side;
            t.spot = spot;
            t.stage = Stage::Door { since: tick };
        }
        true
    }

    /// No door of car `slot` lets player `k` out of their seat (D-193: `Blocked` says which were tried
    /// and how far each opened). They stay in the seat as they were. The hook D-196 (stuck in a wreck,
    /// prying out with the wand) starts from.
    pub(crate) fn exit_blocked(&mut self, k: usize, why: Blocked) {
        println!(
            "play: player {} is shut in the {}: every door tried ({:?})",
            self.players[k].id, self.vehs[why.slot].model, why.tried
        );
        let at = self.seat_point(k).unwrap_or(Vec3::ZERO);
        let id = self.players[k].id;
        self.event_unheard(
            "shut_in",
            at,
            json!({"by": id, "veh": why.slot, "tried": why.tried.len()}),
        ); // (stuck: off the wheel, your wand out if you carry one, to pry your way out, D-196)
        // (the world's `stuck_in_wreck` off, triage, D-214: out at once the way a seat is left
        // with no path, as before D-193)
        if !self.settings.on(settings::K::StuckInWreck) {
            match self.players[k].mode {
                Mode::Drive { .. } => self.quit_vehicle(k),
                Mode::Ride { .. } => {
                    if !self.bail(k) {
                        self.leave_shotgun(k);
                    }
                }
                _ => {}
            }
            return;
        }
        self.make_stuck(k, why.slot, why.seat);
    }

    /// The move begins: in, the player is put in the seat (or on the bike) and their path made from
    /// how they stand to how they sit; out, from how they sit to standing at the spot. False if it
    /// cannot (the seat taken, the door shut, no body kit).
    fn start_move(&mut self, k: usize) -> bool {
        let Some(t) = self.players[k].transit.as_ref() else {
            return false;
        };
        let (way, slot, seat, door, lifted) = (t.way, t.slot, t.seat, t.door, t.lifted);
        let Some(spec) = self.pkit.as_ref().map(|kit| kit.spec.clone()) else {
            return false;
        };
        let stand = lab::motion::Clip::Stand.pose(0.0, 0.0);
        // (a bike lying on its side is lifted upright by hand first)
        if way == Way::BikeOn && !lifted {
            let up = self.veh_frame(slot).map_or(1.0, |(_, r)| (r * Vec3::Y).y);
            let tick = self.tick;
            if let Some(t) = self.players[k].transit.as_mut() {
                t.lifted = true;
                if up < LIFT_DONE {
                    t.stage = Stage::Lift {
                        since: tick,
                        from: up,
                    };
                }
            }
            if up < LIFT_DONE {
                let at = self.feet_of(k).unwrap_or(Vec3::ZERO);
                let id = self.players[k].id;
                self.event("shuffle", at, json!({"by": id}));
                self.event("bike_lift", at, json!({"by": id}));
                return true;
            }
        }
        if matches!(way, Way::CarIn | Way::BikeOn) {
            // (a door shut again, or left too narrow, lets nobody through)
            if door.and_then(|i| self.door_gap(slot, i)).unwrap_or(1.0) < GAP_LEAST {
                self.squeeze_fails(k, way);
                return true;
            }
            if slot < BEAM && !self.seat_free(Car::Jolt(slot), seat) {
                return false;
            }
            // (how they stand now, before their character goes)
            let Some(feet) = self.feet_of(k) else {
                return false;
            };
            let yaw = self.players[k].input.yaw;
            let facing = Quat::from_rotation_y(yaw + std::f32::consts::PI);
            let fwd = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
            // (the body as it walked up, which the path eases out of over its first step)
            let walked = self.players[k].stride.pose.clone().unwrap_or_default();
            let from_root = Vec3::from(
                lab::learn::grounded(&spec, feet - fwd * 0.08, facing, &stand).root_offset,
            );
            let put = match seat {
                _ if slot >= BEAM => {
                    self.enter_beam(k, slot - BEAM);
                    Ok(())
                }
                None => self.enter_vehicle(k, slot),
                Some(n) => self.ride_shotgun_in(k, Car::Jolt(slot), n),
            };
            if let Err(e) = put {
                eprintln!("play: getting in: {e}");
                return false;
            }
            // (a bike stood up is another body: its chassis now)
            let chassis = self.vehs.get(slot).map(|v| v.built.chassis);
            let Some((cp, cr)) = self.veh_frame(slot) else {
                return false;
            };
            let inv = cr.inverse();
            let from = Key {
                root: inv * (from_root - cp),
                rot: inv * facing,
                act: stand.clone(),
            };
            let path = if way == Way::BikeOn {
                self.players[k].stride.feet = 1.0;
                self.bike_path(&spec, &stand, k, slot, from, true)
            } else {
                self.car_path(&spec, &stand, k, slot, from, true)
            };
            let Some(path) = path else {
                return false;
            };
            self.players[k].entry = None;
            if let Some(t) = self.players[k].transit.as_mut() {
                t.chassis = chassis;
                t.path = path;
                t.stage = Stage::Move { q: 0.0 };
                t.from_parts = walked
                    .iter()
                    .map(|&(c, r)| (inv * (c - cp), inv * r))
                    .collect();
            }
        } else {
            let Some((cp, cr)) = self.veh_frame(slot) else {
                return false;
            };
            let inv = cr.inverse();
            // (from how they sit now)
            let from = match way {
                Way::BikeOff => {
                    let feet = self.players[k].stride.feet;
                    let Some((root, act)) =
                        astride::astride_key(&spec, &stand, self.veh_model(slot), feet)
                    else {
                        return false;
                    };
                    Key {
                        root,
                        rot: Quat::IDENTITY,
                        act,
                    }
                }
                _ => {
                    let Some((sc, sr)) = self.seat_pose_of(k) else {
                        return false;
                    };
                    let (off, turn, act) = seats::seated_key(&stand, self.veh_model(slot));
                    let (sc, sr) = (inv * (sc - cp), inv * sr);
                    Key {
                        root: sc + sr * off,
                        rot: sr * turn,
                        act,
                    }
                }
            };
            let path = if way == Way::BikeOff {
                self.bike_path(&spec, &stand, k, slot, from, false)
            } else {
                self.car_path(&spec, &stand, k, slot, from, false)
            };
            let Some(path) = path else {
                return false;
            };
            if let Some(t) = self.players[k].transit.as_mut() {
                t.path = path;
                t.stage = Stage::Move { q: 0.0 };
            }
        }
        let at = self.seat_point(k).unwrap_or(Vec3::ZERO);
        let id = self.players[k].id;
        self.event("shuffle", at, json!({"by": id}));
        true
    }

    /// The seat body player `k` sits on (a driver's or a passenger's): its place and turn.
    fn seat_pose_of(&self, k: usize) -> Option<(Vec3, Quat)> {
        match self.players[k].mode {
            Mode::Drive { veh } => pose(&self.world, self.vehs[veh].seat.as_ref()?.body),
            Mode::Ride { .. } => self.rider_seat(k),
            Mode::Beam { car } => Some(self.beam_seat(car)),
            _ => None,
        }
    }

    /// Standing at `spot` (the vehicle's frame, its floor found) turned `rot`, joints `act`: the key,
    /// the lowest part on the floor.
    fn standing_key(
        &self,
        spec: &h::Spec,
        slot: usize,
        spot: Vec3,
        rot: Quat,
        act: &[f32],
    ) -> Option<Key> {
        let (cp, cr) = self.veh_frame(slot)?;
        let w = cp + cr * spot;
        // (standing in the bus, on its floor: the spot's own height)
        let floor = if self.stands_inside(slot) {
            w.y
        } else {
            self.floor_at(w.x, w.z, cp.y + 1.0)
        };
        let fwd = (cr * rot * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
        let root = Vec3::from(
            lab::learn::grounded(spec, w.with_y(floor) - fwd * 0.08, cr * rot, act).root_offset,
        );
        Some(Key {
            root: cr.inverse() * (root - cp),
            rot,
            act: act.to_vec(),
        })
    }

    /// A car's path between standing (`from` in: how they stood; out: the standing at the spot) and
    /// its seat: in, from `from` to seated; out, from `from` (seated) to standing.
    fn car_path(
        &self,
        spec: &h::Spec,
        stand: &[f32],
        k: usize,
        slot: usize,
        from: Key,
        inward: bool,
    ) -> Option<Vec<(f32, Key)>> {
        let t = self.players[k].transit.as_ref()?;
        let s = t.side;
        let model = self.veh_model(slot);
        let (cp, cr) = self.veh_frame(slot)?;
        let inv = cr.inverse();
        // the seat, in the car's frame
        let (sc, sr) = self.seat_pose_of(k)?;
        let (sc, sr) = (inv * (sc - cp), inv * sr);
        let (off, turn, seated) = seats::seated_key(stand, model);
        let seat = Key {
            root: sc + sr * off,
            rot: sr * turn,
            act: seated.clone(),
        };
        // (the seat on the door's side: across the car if they get out on the other side)
        let sill_x = if (seat.root.x >= 0.0) == (s > 0.0) {
            seat.root.x
        } else {
            -seat.root.x
        };
        let out = t.spot.x.abs();
        let face_out = yawed(s * std::f32::consts::FRAC_PI_2);
        // (turned to the door, the legs out over the sill, the head and back ducked under the roof)
        let mut edge_act = seated.clone();
        set(&mut edge_act, h::ABDOMEN, 0, 0.5 * 0.6);
        set(&mut edge_act, h::CHEST, 0, 0.5 * 0.4);
        set(&mut edge_act, h::HEAD, 0, 0.15);
        for shin in [h::SHIN_L, h::SHIN_R] {
            set(&mut edge_act, shin, 0, -1.3);
        }
        let edge = Key {
            root: Vec3::new(sill_x + s * 0.24, seat.root.y + 0.03, seat.root.z),
            rot: face_out,
            act: edge_act.clone(),
        };
        let pivot = Key {
            root: Vec3::new(sill_x + s * 0.1, seat.root.y + 0.01, seat.root.z),
            rot: yawed(s * std::f32::consts::FRAC_PI_4) * Quat::from_rotation_x(-0.1),
            act: Key {
                root: Vec3::ZERO,
                rot: Quat::IDENTITY,
                act: edge_act,
            }
            .mix(&seat, 0.5)
            .act,
        };
        // (risen out of the doorway, still ducked, the back to the car)
        let door_stand = self.standing_key(
            spec,
            slot,
            Vec3::new(s * (out - 0.18), 0.0, seat.root.z),
            face_out,
            &ducked(stand, 0.7, 0.35),
        )?;
        let across = Key {
            root: Vec3::new(sill_x, seat.root.y, seat.root.z),
            ..seat.clone()
        };
        let crossing = (sill_x - seat.root.x).abs() > 0.1;
        if self.stands_inside(slot) {
            // (in the bus: from standing beside the seat, the back turned to it, half down onto it,
            // seated; out the same back up, standing where they look)
            let away = yawed(-s * std::f32::consts::FRAC_PI_2);
            let beside = self.standing_key(spec, slot, t.spot, away, &ducked(stand, 0.3, 0.2))?;
            let mut half = beside.mix(&seat, 0.6);
            half.rot = beside.rot.slerp(seat.rot, 0.5);
            half.root.y = half.root.y.max(seat.root.y + 0.08);
            return Some(if inward {
                vec![(0.0, from), (0.35, beside), (0.7, half), (1.0, seat)]
            } else {
                let look = self.out_facing(k, cr);
                let up = self.standing_key(spec, slot, t.spot, look, stand)?;
                vec![(0.0, from), (0.3, half), (0.65, beside), (1.0, up)]
            });
        }
        if inward {
            if crossing {
                Some(vec![
                    (0.0, from),
                    (0.2, door_stand),
                    (0.42, edge),
                    (0.62, pivot),
                    (0.82, across),
                    (1.0, seat),
                ])
            } else {
                Some(vec![
                    (0.0, from),
                    (0.24, door_stand),
                    (0.5, edge),
                    (0.76, pivot),
                    (1.0, seat),
                ])
            }
        } else {
            // (standing straight at the spot, facing where they look)
            let look = self.out_facing(k, cr);
            let up = self.standing_key(spec, slot, t.spot, look, stand)?;
            let mut path = vec![(0.0, from)];
            if crossing {
                path.push((0.18, across));
            }
            let b = if crossing { 0.18 } else { 0.0 };
            let at = |x: f32| b + (1.0 - b) * x;
            path.extend([
                (at(0.25), pivot),
                (at(0.5), edge),
                (at(0.76), door_stand),
                (1.0, up),
            ]);
            Some(path)
        }
    }

    /// The way player `k` will face standing outside their vehicle (turned `cr`): where they look, in
    /// the vehicle's frame, about the vertical.
    fn out_facing(&self, k: usize, cr: Quat) -> Quat {
        let p = &self.players[k];
        match p.mode {
            Mode::Beam { .. } => Quat::IDENTITY,
            Mode::Ride { .. } => yawed(astride::yaw_in(cr, p.input.yaw)),
            _ => yawed(p.input.look[0]),
        }
    }

    /// A bike's path between standing at its side and astride it (feet down).
    fn bike_path(
        &self,
        spec: &h::Spec,
        stand: &[f32],
        k: usize,
        slot: usize,
        from: Key,
        onward: bool,
    ) -> Option<Vec<(f32, Key)>> {
        let t = self.players[k].transit.as_ref()?;
        let s = t.side;
        let model = self.vehs[slot].model;
        let (root, sat) = astride::astride_key(spec, stand, model, 1.0)?;
        let astride = Key {
            root,
            rot: Quat::IDENTITY,
            act: sat.clone(),
        };
        // (beside the saddle, facing along the bike)
        let beside = self.standing_key(
            spec,
            slot,
            Vec3::new(s * (BIKE_SIDE - 0.05), 0.0, BIKE_BACK),
            Quat::IDENTITY,
            &ducked(stand, 0.25, 0.15),
        )?;
        // the far leg (the one nearer the bike) swung up and out over the saddle; the near one
        // holds the body up
        let (far_thigh, far_shin, out) = if s > 0.0 {
            (h::THIGH_R, h::SHIN_R, -1.0)
        } else {
            (h::THIGH_L, h::SHIN_L, 1.0)
        };
        // (swung back and out, the knee bent, the body tipped forward over the saddle: the foot up at
        // the hips' height behind them)
        let mut swing = ducked(stand, 0.35, 0.2);
        set(&mut swing, far_thigh, 0, 0.4);
        set(&mut swing, far_thigh, 2, out * 1.2);
        set(&mut swing, far_shin, 0, -1.8);
        let mut lifted = beside.clone();
        lifted.root += Vec3::new(-s * 0.15, 0.04, 0.0);
        lifted.rot = Quat::from_rotation_x(0.3);
        lifted.act = swing;
        // (the leg over, the hips coming down onto the saddle)
        let mut over = astride.clone();
        over.root += Vec3::new(s * 0.08, 0.1, 0.0);
        let (near_thigh, near_shin) = if s > 0.0 {
            (h::THIGH_L, h::SHIN_L)
        } else {
            (h::THIGH_R, h::SHIN_R)
        };
        set(&mut over.act, near_thigh, 0, -0.3);
        set(&mut over.act, near_shin, 0, -0.3);
        if onward {
            Some(vec![
                (0.0, from),
                (0.25, beside),
                (0.55, lifted),
                (0.8, over),
                (1.0, astride),
            ])
        } else {
            let (_, cr) = pose(&self.world, self.vehs[slot].built.chassis)?;
            let look = self.out_facing(k, cr);
            let up = self.standing_key(spec, slot, t.spot, look, stand)?;
            Some(vec![
                (0.0, from),
                (0.2, over),
                (0.45, lifted),
                (0.75, beside),
                (1.0, up),
            ])
        }
    }

    /// The move done: in, seated as any driver or passenger, their door swung shut; out, on their feet
    /// where the path stood them, facing where they looked, the door swung shut behind them; up, on
    /// their feet where they knelt.
    fn finish_transit(&mut self, k: usize) {
        let Some(t) = self.players[k].transit.take() else {
            return;
        };
        let jumps = self.players[k].input.jump;
        self.players[k].jumps = jumps;
        match t.way {
            Way::GetUp => {
                if let Mode::Thrown { obj, .. } = self.players[k].mode {
                    self.stand_up_thrown(k, obj, t.spot + Vec3::Y * 0.004);
                    self.settle_feet(k);
                }
            }
            Way::CarIn | Way::BikeOn => {
                if let Some(i) = t.door {
                    let at = self.tick;
                    self.close_door_at(t.slot, i, at);
                }
            }
            Way::SitUp => {}
            Way::Zap => {
                if let Some((slot, door)) = t.then_in {
                    // (into the car beside them: its door opened, and in by its doorway)
                    if let Some(i) = door {
                        let id = self.players[k].id;
                        self.open_door(slot, i, Some(id));
                    }
                    self.begin_in(k, slot, None, None, door);
                }
            }
            Way::CarOut | Way::BikeOff => {
                let feet = self.spot_now(&t).map(|f| f + Vec3::Y * 0.004);
                let face = self
                    .veh_frame(t.slot)
                    .map(|(_, cr)| cr * self.out_facing(k, cr) * Vec3::Z);
                match self.players[k].mode {
                    Mode::Drive { .. } => self.exit_vehicle_at(k, feet),
                    Mode::Ride { .. } => self.leave_shotgun_at(k, feet),
                    Mode::Beam { .. } => self.exit_beam_at(k, feet),
                    _ => {}
                }
                self.settle_feet(k);
                if let Some(f) = face {
                    // (the game's yaw: 0 faces -z; the body faces the yaw's way plus a half turn)
                    self.players[k].input.yaw = (-f.x).atan2(-f.z);
                }
                if let Some(i) = t.door {
                    let at = self.tick + doors::OUT_SHUTS / 2;
                    self.close_door_at(t.slot, i, at);
                }
            }
        }
    }

    /// Player `k`, just made on their feet, set down on the ground at once: a body made a hair over it
    /// reads as in the air for a tick, and is drawn mid-leap.
    fn settle_feet(&mut self, k: usize) {
        let Some(cid) = self.players[k].character else {
            return;
        };
        let g = self.settings.foot().gravity;
        // (a few small drops, to the floor, a vehicle's floor too)
        for _ in 0..6 {
            if self
                .world
                .character(cid)
                .is_ok_and(|c| c.ground_state() == oxijolt::GroundState::OnGround)
            {
                break;
            }
            if let Ok(mut cm) = self.world.character_mut(cid) {
                let _ = cm.set_linear_velocity(oxijolt::Vec3::new(0.0, -0.5, 0.0));
            }
            let _ = self.world.update_character(
                cid,
                DT,
                oxijolt::Vec3::new(0.0, -g, 0.0),
                &ExtendedUpdateSettings::default(),
                &QueryFilter::new(),
            );
        }
        if let Ok(mut cm) = self.world.character_mut(cid) {
            let _ = cm.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, 0.0));
        }
    }

    /// Player `k` on their feet sent to `feet` far off by the robots' zap (the owner's q197: "keep the
    /// teleport, but give it the robot zap effect. like the robots programmed these long range zaps
    /// that you are able to use"): they sink into a puddle where they stand, the puddle runs over the
    /// ground (fading out as it leaves and in as it arrives, as a robot's far zap does), and they rise
    /// out of it there. With ways along a path off, put there at once.
    pub(crate) fn zap_player(&mut self, k: usize, feet: Vec3) {
        self.zap_player_then(k, feet, None);
    }

    /// `zap_player`, and then into car `then_in` (its slot and its driver's door) by its doorway.
    pub(crate) fn zap_player_then(
        &mut self,
        k: usize,
        feet: Vec3,
        then_in: Option<(usize, Option<usize>)>,
    ) {
        let Some(from) = self.feet_of(k) else {
            return;
        };
        if !self.transits() || self.players[k].mode != Mode::Walk {
            self.zap_across(k, feet);
            if let Some((slot, door)) = then_in {
                self.begin_in(k, slot, None, None, door);
            }
            return;
        }
        let far = (feet - from).with_y(0.0).length();
        let run = (far / ZAP_RUN).clamp(ZAP_RUN_LEAST, ZAP_RUN_MOST);
        let dur = ZAP_SINK + run + ZAP_RISE;
        let foot = self.floor_at(from.x, from.z, from.y + 0.5);
        // (the ground's heights along the way for the page to lay the puddle on, every half metre or
        // so, at most 32)
        let pts = ((far / 0.5).ceil() as usize).clamp(1, 32);
        let ground: Vec<f32> = (0..=pts)
            .map(|i| {
                let p = from.lerp(feet, i as f32 / pts as f32);
                self.floor_at(p.x, p.z, p.y.max(feet.y) + 1.0)
            })
            .collect();
        let fade = ZAP_FADE.min(0.45 * far).max(0.3_f32.min(0.45 * far));
        let id = self.players[k].id;
        let p = &mut self.players[k];
        p.held = None;
        p.line = None;
        p.lean = 0.0;
        p.entry = None;
        p.vel = Vec3::ZERO;
        p.transit = Some(Transit {
            way: Way::Zap,
            slot: usize::MAX,
            chassis: None,
            seat: None,
            door: None,
            side: 1.0,
            spot: feet,
            stage: Stage::Move { q: 0.0 },
            path: Vec::new(),
            ticks: ((dur / DT).round() as u64).max(1),
            squeaked: true,
            tried: Vec::new(),
            from_parts: Vec::new(),
            pushed: None,
            zap: Some((ZAP_SINK / dur, (ZAP_SINK + run) / dur)),
            then_in,
            lifted: false,
        });
        println!(
            "play: player {id} zapped from ({:.1}, {:.1}, {:.1}) to ({:.1}, {:.1}, {:.1}), {far:.1} m",
            from.x, from.y, from.z, feet.x, feet.y, feet.z
        );
        // (the page draws the puddle as a robot's far zap and plays its sound; the body's sinking and
        // rising are posed here, `transit_pose`)
        self.event(
            "robot_zap",
            from,
            json!({
                "to": [feet.x, feet.y, feet.z],
                "foot": foot,
                "objs": [],
                "old": [],
                "mode": "fade",
                "ground": ground,
                "fade": [fade, fade],
                "sink": ZAP_SINK,
                "run": run,
                "rise": ZAP_RISE,
                "dur": dur,
                "by": id,
            }),
        );
    }

    /// Player `k`'s body put at `feet` (the nearest place clear of everyone round it), still.
    fn zap_across(&mut self, k: usize, feet: Vec3) {
        let Some(cid) = self.players[k].character else {
            return;
        };
        let spot = self.clear_feet(feet, Some(cid));
        if let Ok(mut c) = self.world.character_mut(cid) {
            let _ = c.set_position(v3(spot));
        }
        let p = &mut self.players[k];
        p.vel = Vec3::ZERO;
        p.ride_vel = Vec3::ZERO;
        p.aboard = None;
        p.floor = None;
        p.stride.last = None;
    }

    /// Player `k`, just put back in seat `seat` of car `slot` after being thrown about in it (D-171),
    /// brought up into it from how their body lay (`lay`, each part in the world), not at once.
    pub(crate) fn begin_sit_up(
        &mut self,
        k: usize,
        slot: usize,
        seat: Option<usize>,
        lay: Vec<(Vec3, Quat)>,
    ) {
        if !self.transits() {
            return;
        }
        let Some((cp, cr)) = self
            .vehs
            .get(slot)
            .and_then(|v| pose(&self.world, v.built.chassis))
        else {
            return;
        };
        let Some((sc, sr)) = self.seat_pose_of(k) else {
            return;
        };
        let inv = cr.inverse();
        let stand = lab::motion::Clip::Stand.pose(0.0, 0.0);
        let (off, turn, act) = seats::seated_key(&stand, self.vehs[slot].model);
        let (sc, sr) = (inv * (sc - cp), inv * sr);
        let seated = Key {
            root: sc + sr * off,
            rot: sr * turn,
            act,
        };
        let chassis = self.vehs[slot].built.chassis;
        self.players[k].transit = Some(Transit {
            way: Way::SitUp,
            slot,
            chassis: Some(chassis),
            seat,
            door: None,
            side: 1.0,
            spot: Vec3::ZERO,
            stage: Stage::Move { q: 0.0 },
            path: vec![(0.0, seated.clone()), (1.0, seated)],
            ticks: SIT_UP_TICKS,
            squeaked: true,
            tried: Vec::new(),
            from_parts: lay
                .iter()
                .map(|&(c, r)| (inv * (c - cp), inv * r))
                .collect(),
            pushed: None,
            zap: None,
            then_in: None,
            lifted: false,
        });
    }

    /// Thrown player `k`, their body `body` come to rest at `at`, begins to get up there (D-193): from
    /// how the body lies, onto the knees, then up, facing where they look. False if not (no body drawn,
    /// or ways along a path are off): then they are stood up at once as before.
    pub(crate) fn begin_get_up(&mut self, k: usize, body: BodyId, at: Vec3) -> bool {
        if !self.transits() || self.players[k].transit.is_some() {
            return false;
        }
        let Some(lay) = self.players[k].stride.pose.clone() else {
            return false;
        };
        let Some(spec) = self.pkit.as_ref().map(|kit| kit.spec.clone()) else {
            return false;
        };
        let stand = lab::motion::Clip::Stand.pose(0.0, 0.0);
        let feet = at.with_y(self.floor_at(at.x, at.z, at.y + 0.5));
        let yaw = self.players[k].input.yaw;
        let facing = Quat::from_rotation_y(yaw + std::f32::consts::PI);
        let fwd = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
        let key = |act: &[f32]| Key {
            root: Vec3::from(
                lab::learn::grounded(&spec, feet - fwd * 0.08, facing, act).root_offset,
            ),
            rot: facing,
            act: act.to_vec(),
        };
        // (on the knees: the thighs down and forward, the shins back along the ground, the back bent)
        let mut kneel = ducked(&stand, 0.5, 0.0);
        for (thigh, shin) in [(h::THIGH_L, h::SHIN_L), (h::THIGH_R, h::SHIN_R)] {
            set(&mut kneel, thigh, 0, -0.35);
            set(&mut kneel, shin, 0, -2.0);
        }
        let path = vec![(KNEEL_AT, key(&kneel)), (1.0, key(&stand))];
        let id = self.players[k].id;
        self.players[k].transit = Some(Transit {
            way: Way::GetUp,
            slot: usize::MAX,
            chassis: Some(body),
            seat: None,
            door: None,
            side: 1.0,
            spot: feet,
            stage: Stage::Move { q: 0.0 },
            path,
            ticks: GETUP_TICKS,
            squeaked: true,
            tried: Vec::new(),
            from_parts: lay,
            pushed: None,
            zap: None,
            then_in: None,
            lifted: false,
        });
        self.event("shuffle", feet, json!({"by": id}));
        true
    }

    /// Player `k`'s body along their move's path this tick, in the world (none while they walk to it
    /// or wait for the door).
    pub(crate) fn transit_pose(&self, k: usize) -> Option<Vec<(Vec3, Quat)>> {
        let t = self.players[k].transit.as_ref()?;
        // (lifting a fallen bike: bent over it beside it, facing it, straightening as it comes up)
        if let Stage::Lift { from, .. } = t.stage {
            let spec = &self.pkit.as_ref()?.spec;
            let feet = self.feet_of(k)?;
            let (bp, br) = self.veh_frame(t.slot)?;
            let rise = (((br * Vec3::Y).y - from) / (1.0 - from).max(1e-3)).clamp(0.0, 1.0);
            let to = (bp - feet).with_y(0.0).normalize_or(Vec3::Z);
            let facing = Quat::from_rotation_arc(Vec3::Z, to);
            let stand = lab::motion::Clip::Stand.pose(0.0, 0.0);
            let act = ducked(&stand, 1.0 - 0.6 * rise, 0.7 - 0.5 * rise);
            let root =
                Vec3::from(lab::learn::grounded(spec, feet - to * 0.08, facing, &act).root_offset);
            return Some(puppet_pose(spec, root, facing, &act, false));
        }
        let Stage::Move { q } = t.stage else {
            return None;
        };
        let spec = &self.pkit.as_ref()?.spec;
        // (a zap: standing where they are, sunk into the puddle, under the ground while it runs, risen
        // out of it)
        if let (Way::Zap, Some((s1, s2))) = (t.way, t.zap) {
            let feet = self.feet_of(k)?;
            let yaw = self.players[k].input.yaw;
            let facing = Quat::from_rotation_y(yaw + std::f32::consts::PI);
            let fwd = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
            let stand = lab::motion::Clip::Stand.pose(0.0, 0.0);
            let down = if q < s1 {
                ZAP_DEEP * (q / s1).powi(2)
            } else if q < s2 {
                ZAP_DEEP
            } else {
                ZAP_DEEP * (1.0 - (q - s2) / (1.0 - s2).max(1e-3)).powi(2)
            };
            let root = Vec3::from(
                lab::learn::grounded(spec, feet - fwd * 0.08, facing, &stand).root_offset,
            ) - Vec3::Y * down;
            return Some(puppet_pose(spec, root, facing, &stand, false));
        }
        // (up off the ground: from how the body lay to the knees part by part, then up, in the world)
        if t.way == Way::GetUp {
            let first = t.path.first()?;
            if q < first.0 {
                let to = puppet_pose(spec, first.1.root, first.1.rot, &first.1.act, false);
                let w = ease(q / first.0);
                return Some(
                    t.from_parts
                        .iter()
                        .zip(to)
                        .map(|(&(a, ar), (b, br))| (a.lerp(b, w), ar.slerp(br, w).normalize()))
                        .collect(),
                );
            }
            let key = along(&t.path, q)?;
            return Some(puppet_pose(spec, key.root, key.rot, &key.act, false));
        }
        let (cp, cr) = self.veh_frame(t.slot)?;
        // (out, the last key stands facing where they look now: they get out turning to it)
        let key = match (t.way, t.path.last()) {
            (Way::CarOut | Way::BikeOff, Some(&(at, _))) => {
                let mut path = t.path.clone();
                let look = self.out_facing(k, cr);
                let stand = lab::motion::Clip::Stand.pose(0.0, 0.0);
                if let Some(up) = self.standing_key(spec, t.slot, t.spot, look, &stand) {
                    *path.last_mut()? = (at, up);
                }
                along(&path, q)?
            }
            _ => along(&t.path, q)?,
        };
        let root = cp + cr * key.root;
        let mut posed = puppet_pose(spec, root, cr * key.rot, &key.act, false);
        // (in or on: out of the walk the body came up in, over the path's first step)
        if let (Some(&(q1, _)), false) = (t.path.get(1), t.from_parts.is_empty())
            && q < q1
        {
            let w = ease(q / q1);
            for (part, &(c, r)) in posed.iter_mut().zip(&t.from_parts) {
                let (wc, wr) = (cp + cr * c, cr * r);
                *part = (wc.lerp(part.0, w), wr.slerp(part.1, w).normalize());
            }
        }
        Some(posed)
    }

    /// How far player `k` is through getting in (0 to 1), while their body moves along the path.
    pub(crate) fn transit_share(&self, k: usize) -> Option<(Way, f32)> {
        let t = self.players.get(k)?.transit.as_ref()?;
        match t.stage {
            Stage::Move { q } => Some((t.way, q)),
            Stage::Door { .. } | Stage::Lift { .. } => Some((t.way, 0.0)),
            Stage::Approach { .. } => None,
        }
    }
}

impl Game {
    /// For pictures (`PLAY_TRANSIT_DEMO=car|bike`, D-193): two seconds after the first player is in,
    /// the sedan beside them with its driver's door at their right hand, or the motorbike standing
    /// 1.2 m to their right with its left side to them.
    pub(crate) fn transit_demo(&mut self) {
        let Ok(what) = std::env::var("PLAY_TRANSIT_DEMO") else {
            return;
        };
        // (`stairs`: nothing to set up, the page walks the hospital's stairwell)
        if what == "stairs" {
            return;
        }
        // (whoever joins after the first stood well off, out of the pictures: the watcher)
        while self.transit_demo_done && self.transit_demo_moved + 1 < self.players.len() {
            self.transit_demo_moved += 1;
            let k = self.transit_demo_moved;
            if let (Some(a), Some(cid)) = (self.feet_of(0), self.players[k].character) {
                let to = a + Vec3::new(-8.0, 0.0, -8.0);
                let to = to.with_y(self.floor_at(to.x, to.z, to.y + 2.0) + 0.05);
                if let Ok(mut c) = self.world.character_mut(cid) {
                    let _ = c.set_position(v3(to));
                }
            }
        }
        if self.players.is_empty() {
            return;
        }
        let first = *self.transit_demo_from.get_or_insert(self.tick);
        // (`zap`: ten seconds in, the first player zapped 10 m off, as the pits' help point does)
        if what == "zap" {
            if self.tick == first + 600
                && let Some(at) = self.feet_of(0)
            {
                let to = at + Vec3::new(8.0, 0.0, -6.0);
                let to = to.with_y(self.floor_at(to.x, to.z, to.y + 2.0));
                self.zap_player(0, to);
            }
            self.transit_demo_done = true;
            return;
        }
        if self.transit_demo_done {
            return;
        }
        if self.tick < first + 120 {
            return;
        }
        self.transit_demo_done = true;
        let Some(at) = self.feet_of(0) else {
            return;
        };
        // (`car`: the sedan, or the car `PLAY_TRANSIT_MODEL` names, put in the sedan's slot)
        let asked = std::env::var("PLAY_TRANSIT_MODEL").ok();
        let (model, off) = match what.as_str() {
            "bike" | "bikelift" => ("motorbike", Vec3::new(1.2, 0.0, 0.0)),
            _ => ("sedan", Vec3::new(2.2, 0.0, 0.6)),
        };
        let Some(slot) = self.vehs.iter().position(|v| v.model == model) else {
            return;
        };
        let model: &'static str = match asked {
            Some(m) if model == "sedan" => Box::leak(m.into_boxed_str()),
            _ => model,
        };
        let group = self.vehs[slot].group;
        let Ok(mut file) = vehicle::load(&repo_root().join(vehicle::model_path(model))) else {
            return;
        };
        tune(&mut file);
        self.despawn_vehicle(slot);
        let p = at + off;
        let p = p.with_y(self.floor_at(p.x, p.z, p.y + 2.0) + 0.05);
        if self
            .spawn_vehicle(model, file, group, p, 180.0, false, None)
            .is_ok()
        {
            println!("play: the transit demo: the {model} at {p:.2?}, slot {slot}");
            // (`bikelift`: pushed over on its side to lie there, for the lift, the owner's q199)
            if what == "bikelift"
                && let Some((_, r)) = pose(&self.world, self.vehs[slot].built.chassis)
            {
                let chassis = self.vehs[slot].built.chassis;
                self.wake_whole(slot);
                if let Ok(mut b) = self.world.body_mut(chassis) {
                    let _ = b.add_angular_impulse((r * Vec3::Z * -140.0).into());
                }
            }
        }
    }
}
