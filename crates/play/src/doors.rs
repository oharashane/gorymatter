//! Car doors that open (D-172; the owner, 2026-11-14: "E opens the door; an empty seat lets you in
//! (needs a smoother animation); an occupied seat is never auto-emptied — pull them out with hands
//! or the gravity wand, then E. the game should always make you work for it", and "no door locks").
//!
//! - **Which doors.** A car's door is a panel whose id starts `door` hung on a hinge with a latch
//!   (`vehicles/*.toml`: the sedan's `door_l` and `door_r`, the dually's four...): welded shut
//!   until something opens it, its hinge waiting (D-25). The door a seat is reached by is the one
//!   on its side nearest it along the car (`seat_door`); the cyber truck's and the 18-wheeler's since
//!   D-172's addition. A car with none (the jeeps, the track car, the tuk tuk, the works yard's
//!   machines, the bikes, the beam cars) is got into as before; the bus, the van's side and back and
//!   the limo's riders' doors keep their own (D-111, D-118, D-155).
//! - **E on a shut door** opens it, whoever sits behind it: its latch let go as a crash springs it
//!   (`PanelBody::open_latch`, the latch kept), and its hinge given a motor (`DOOR_TORQUE` N·m, at
//!   most `DOOR_SPEED` degrees a second, `gmat::powered`) that swings it out to `OPEN_SHARE` of its
//!   far stop. There a door on an upright hinge is let go and hangs on its hinge's friction; one on
//!   a slanted hinge (the cab's, the roadster's) is held up by its motor, as a strut holds it.
//! - **E at an open door** with its seat empty gets you in (`usable`), your body and your eyes
//!   brought from where you stood into the seat over `crate::ENTRY_TICKS` (`Game::entry`); then the
//!   door is swung shut by its motor and latched again where it closes (`PanelBody::relatch`). A
//!   seat that is taken (a player, a body left in it) is never emptied by E: pull them out first
//!   (`hands`, the gravity wand).
//! - **Out** by E or Q, the door on the side you get out opens, and swings shut behind you
//!   `OUT_SHUTS` ticks on (an open door left on every car you got out of stood in everyone's way).
//! - **Latching.** A door opened by hand that has swung out past `SWUNG` latches again whenever it
//!   comes back within `RELATCH` of shut (slammed by a car driving off, pulled shut by a hand, or
//!   swung shut by its motor); one a crash sprang hangs free as before.

use super::*;
use crate::seats::Car;
use gmat::powered::{Motor, PoweredHinge};
use gmat::vehicle::Mount;

/// A door's motor: the most it turns it with (N·m) and its fastest (degrees a second). A sedan's
/// door (20 kg, 1.1 m along) is swung out to 60 degrees in about half a second by it.
pub(crate) const DOOR_TORQUE: f32 = 150.0;
pub(crate) const DOOR_SPEED: f32 = 160.0;
/// How far open a door is swung: this share of its hinge's far stop.
pub(crate) const OPEN_SHARE: f32 = 0.85;
/// A door opened by hand is latched again within this of shut (rad) once it has swung out past
/// `SWUNG` (rad).
pub(crate) const RELATCH: f32 = 0.035;
pub(crate) const SWUNG: f32 = 0.17;
/// Out by a door, it swings shut again this long after (ticks: 1.2 s).
pub(crate) const OUT_SHUTS: u64 = 72;
/// The most a door's motor tries to reach where it is sent (ticks: 2 s), then lets it hang.
const TRY_TICKS: u64 = 120;
/// A door on a hinge this near upright (its axis's up share) hangs on its friction once open.
const UPRIGHT: f32 = 0.95;

/// A car door opened by hand: whose (the slot), its panel's body, what its motor is doing, and
/// whether it has swung out past `SWUNG` since.
pub(crate) struct Door {
    pub(crate) slot: usize,
    pub(crate) body: BodyId,
    pub(crate) work: Work,
    pub(crate) since: u64,
    pub(crate) swung: bool,
}

/// What a door's motor is doing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Work {
    Opening,
    /// Open: let hang, or held up (a slanted hinge).
    Open,
    /// To be swung shut from this tick.
    Closing(u64),
}

#[derive(Default)]
pub(crate) struct Doors {
    pub(crate) list: Vec<Door>,
    /// For pictures (`PLAY_HANDS_DEMO`, `Game::hands_demo`): the tick someone was first in, and
    /// whether it is set up.
    pub(crate) demo_from: Option<u64>,
    pub(crate) demo_done: bool,
}

impl Game {
    /// The door seat `seat` (none: the driver's) of Jolt car `slot` is reached by: its panel's index
    /// in `built.panels` while it still hangs, if the car has one.
    pub(crate) fn seat_door(&self, slot: usize, seat: Option<usize>) -> Option<usize> {
        let v = self.vehs.get(slot)?;
        if ignition::doorless(v.model) || v.file.kind == "bike" {
            return None;
        }
        let at = match seat {
            None => v
                .file
                .panels
                .iter()
                .find(|p| p.id == "seat_l")
                .map_or(Vec3::from(SEAT), |p| Vec3::from(p.at)),
            Some(n) => Vec3::from(Self::passenger_panels(&v.file).get(n)?.at),
        };
        let side = |x: f32| if x >= 0.0 { 1.0 } else { -1.0 };
        let (id, _) = v
            .file
            .panels
            .iter()
            .filter(|p| {
                p.id.starts_with("door") && p.hinge.as_ref().is_some_and(|h| h.latch.is_some())
            })
            .filter(|p| side(p.at[0]) == side(at.x))
            .map(|p| (p.id.as_str(), (p.at[2] - at.z).abs()))
            .filter(|(_, dz)| *dz < 1.6)
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        v.built
            .panels
            .iter()
            .position(|p| p.id == id && p.weld.is_some())
    }

    /// Whether door `i` of car `slot` is shut: latched (welded) to its car.
    pub(crate) fn door_shut(&self, slot: usize, i: usize) -> bool {
        self.vehs
            .get(slot)
            .and_then(|v| v.built.panels.get(i))
            .is_some_and(|p| p.latch.is_some() && matches!(p.weld, Some(Mount::Weld(_))))
    }

    /// Door `i`'s angle when swung out to `OPEN_SHARE` of its far stop (rad, as its hinge counts).
    fn open_angle(&self, slot: usize, i: usize) -> Option<f32> {
        let v = self.vehs.get(slot)?;
        let id = &v.built.panels.get(i)?.id;
        let h = v.file.panels.iter().find(|p| &p.id == id)?.hinge.as_ref()?;
        let far = if h.limits[0].abs() > h.limits[1].abs() {
            h.limits[0]
        } else {
            h.limits[1]
        };
        Some(far.to_radians() * OPEN_SHARE)
    }

    /// Whether door `i`'s hinge stands near upright (it hangs open on its friction).
    fn upright_door(&self, slot: usize, i: usize) -> bool {
        let v = &self.vehs[slot];
        let id = &v.built.panels[i].id;
        v.file
            .panels
            .iter()
            .find(|p| &p.id == id)
            .and_then(|p| p.hinge.as_ref())
            .is_none_or(|h| Vec3::from(h.axis).normalize_or(Vec3::Y).y.abs() >= UPRIGHT)
    }

    /// Door `i` of car `slot` opened (E on it, or getting out by it): its latch let go and its
    /// motor swinging it out; one already let go by hand swung out again. Whether it was shut.
    pub(crate) fn open_door(&mut self, slot: usize, i: usize, by: Option<u32>) -> bool {
        let Some(angle) = self.open_angle(slot, i) else {
            return false;
        };
        let was_shut = self.door_shut(slot, i);
        let p = &mut self.vehs[slot].built.panels[i];
        if was_shut && !p.open_latch(&mut self.world) {
            return false;
        }
        // (only a door opened by hand is worked by hand: a crash's sprung one hangs free)
        let (Some(Mount::Hinge(h)), true) = (p.weld, p.shut.is_some()) else {
            return false;
        };
        let body = p.body;
        let motor = p.powered.get_or_insert_with(|| {
            PoweredHinge::new(
                h,
                Motor {
                    torque: DOOR_TORQUE,
                    speed: DOOR_SPEED,
                    steps: None,
                },
            )
        });
        motor.aim(angle);
        self.wake_whole(slot);
        let tick = self.tick;
        match self.doors.list.iter_mut().find(|d| d.body == body) {
            Some(d) => {
                d.work = Work::Opening;
                d.since = tick;
            }
            None => self.doors.list.push(Door {
                slot,
                body,
                work: Work::Opening,
                since: tick,
                swung: false,
            }),
        }
        if was_shut {
            let at = self.body_at(body);
            self.event("door_open", at, json!({"by": by, "veh": slot}));
        }
        was_shut
    }

    /// Door `i` of car `slot`, opened by hand, to be swung shut by its motor from `from` (a tick).
    pub(crate) fn close_door_at(&mut self, slot: usize, i: usize, from: u64) {
        let Some(body) = self
            .vehs
            .get(slot)
            .and_then(|v| v.built.panels.get(i))
            .map(|p| p.body)
        else {
            return;
        };
        if let Some(d) = self.doors.list.iter_mut().find(|d| d.body == body) {
            d.work = Work::Closing(from);
            d.since = from;
        }
    }

    /// Each tick before the vehicles' motors are tended: each door opened by hand worked and
    /// watched: let hang once open (an upright hinge), swung shut when it is to be, and latched
    /// again when it comes back near shut after swinging out.
    pub(crate) fn doors_tick(&mut self) {
        let tick = self.tick;
        let mut k = 0;
        while k < self.doors.list.len() {
            let (slot, body, work, since) = {
                let d = &self.doors.list[k];
                (d.slot, d.body, d.work, d.since)
            };
            let i = self
                .vehs
                .get(slot)
                .and_then(|v| v.built.panels.iter().position(|p| p.body == body));
            let angle = i.and_then(|i| self.vehs[slot].built.panels[i].hinge_angle(&self.world));
            let (Some(i), Some(angle)) = (i, angle) else {
                // (latched again, torn off, or its car gone)
                self.doors.list.remove(k);
                continue;
            };
            if angle.abs() > SWUNG {
                self.doors.list[k].swung = true;
            }
            let open = self.open_angle(slot, i).unwrap_or(0.0);
            let upright = self.upright_door(slot, i);
            match work {
                Work::Opening => {
                    let there = (angle - open).abs() < 0.05;
                    if there || tick >= since + TRY_TICKS {
                        self.doors.list[k].work = Work::Open;
                        if upright && let Some(m) = self.vehs[slot].built.panels[i].powered.as_mut()
                        {
                            m.free();
                        }
                    }
                }
                Work::Closing(from) if tick >= from => {
                    if let Some(m) = self.vehs[slot].built.panels[i].powered.as_mut() {
                        if m.target() != Some(0.0) {
                            m.aim(0.0);
                            self.wake_whole(slot);
                        }
                    }
                    if tick >= from + TRY_TICKS {
                        // (held open by something: let hang where it is)
                        self.doors.list[k].work = Work::Open;
                        if let Some(m) = self.vehs[slot].built.panels[i].powered.as_mut() {
                            if upright {
                                m.free();
                            } else {
                                m.aim(open);
                            }
                        }
                    }
                }
                _ => {}
            }
            let closing = matches!(self.doors.list[k].work, Work::Closing(from) if tick >= from);
            if angle.abs() < RELATCH
                && (self.doors.list[k].swung || closing)
                && self.vehs[slot].built.panels[i].relatch(&mut self.world)
            {
                let at = self.body_at(body);
                self.event("door_shut", at, json!({"veh": slot}));
                self.doors.list.remove(k);
                continue;
            }
            k += 1;
        }
    }

    /// Player `k`, just out of car `slot` by E or Q, its door on the side they got out opened (the
    /// one nearest where they stand).
    pub(crate) fn door_on_the_way_out(&mut self, k: usize, slot: usize) {
        let Some(feet) = self.players[k]
            .character
            .and_then(|c| self.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
        else {
            return;
        };
        let Some((cp, cr)) = self
            .vehs
            .get(slot)
            .and_then(|v| pose(&self.world, v.built.chassis))
        else {
            return;
        };
        let local = cr.inverse() * (feet - cp);
        let n = self.passenger_seats(Car::Jolt(slot));
        let best = std::iter::once(None)
            .chain((0..n).map(Some))
            .filter_map(|s| self.seat_door(slot, s))
            .filter_map(|i| {
                let p = &self.vehs[slot].built.panels[i];
                let side = p.at.x.signum() == local.x.signum();
                side.then(|| (i, (p.at.z - local.z).abs()))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = best {
            let id = self.players[k].id;
            self.open_door(slot, i, Some(id));
            let at = self.tick + OUT_SHUTS;
            self.close_door_at(slot, i, at);
        }
    }
}

/// Getting into a seat by E takes this long (ticks: 0.5 s): your body brought from where you stood
/// into the seat, your eyes with it (the page eases its view over the same, from the hands' act
/// `arms::ENTER` and its phase).
pub(crate) const ENTRY_TICKS: u64 = 30;

/// Getting into a seat by E (D-172): the car, the body as it stood in the car's frame (each part's
/// middle and turn), and the tick it began.
pub(crate) struct Entry {
    pub(crate) car: Car,
    pub(crate) from: Vec<(Vec3, Quat)>,
    pub(crate) start: u64,
}

/// smoothstep's ease, 0 to 1.
pub(crate) fn ease(q: f32) -> f32 {
    let t = q.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Game {
    /// Player `k`, standing, about to be put in a seat of `car` by E: their body as it stands, kept
    /// in the car's frame for `Entry`.
    pub(crate) fn entry_from(&self, k: usize, car: Car) -> Option<Entry> {
        let (cp, cr) = self.car_pose(car)?;
        let posed = self.players[k].stride.pose.as_ref()?;
        let inv = cr.inverse();
        Some(Entry {
            car,
            from: posed
                .iter()
                .map(|&(c, r)| (inv * (c - cp), inv * r))
                .collect(),
            start: self.tick,
        })
    }

    /// How far player `k` is into the seat they are getting into by E (0 to 1), while they are.
    pub(crate) fn entering(&self, k: usize) -> Option<f32> {
        let e = self.players.get(k)?.entry.as_ref()?;
        let q = self.tick.saturating_sub(e.start) as f32 / ENTRY_TICKS as f32;
        (q < 1.0).then_some(q)
    }

    /// Player `k`'s seated body (`pose`, each part's middle and turn) brought from how they stood by
    /// how far they are into the seat; their entry over once they are in.
    pub(crate) fn ease_entry(&mut self, k: usize, pose: &mut [(Vec3, Quat)]) {
        let Some(q) = self.entering(k) else {
            self.players[k].entry = None;
            return;
        };
        let Some(e) = self.players[k].entry.as_ref() else {
            return;
        };
        let Some((cp, cr)) = self.car_pose(e.car) else {
            return;
        };
        let w = ease(q);
        for (part, &(fc, fr)) in pose.iter_mut().zip(&e.from) {
            let (c, r) = (cp + cr * fc, cr * fr);
            if c.is_finite() && part.0.is_finite() {
                *part = (c.lerp(part.0, w), r.slerp(part.1, w).normalize());
            }
        }
    }

    /// Player `k` put in a seat of car `slot` by E (`seat` the one whose door they came by: none the
    /// driver's): eased in from how they stood (`from`), and the door they came by swung shut once
    /// they are in.
    pub(crate) fn got_in(
        &mut self,
        k: usize,
        slot: usize,
        seat: Option<usize>,
        from: Option<Entry>,
    ) {
        if !matches!(self.players[k].mode, Mode::Drive { .. } | Mode::Ride { .. })
            || self.vehs.get(slot).is_none_or(|v| v.file.kind == "bike")
        {
            return;
        }
        self.players[k].entry = from;
        if let Some(i) = self.seat_door(slot, seat) {
            let at = self.tick + ENTRY_TICKS;
            self.close_door_at(slot, i, at);
        }
    }
}

impl Game {
    /// The glow for E on door `i` of car `slot` (D-172; the page draws it on the door's own object,
    /// so it swings with it): its handle, on its outer face near its free edge.
    pub(crate) fn door_handle(&self, slot: usize, i: usize) -> Value {
        let Some(v) = self.vehs.get(slot) else {
            return Value::Null;
        };
        let Some(p) = v.built.panels.get(i) else {
            return Value::Null;
        };
        let (Some(spec), Some(&obj)) = (
            v.file.panels.iter().find(|q| q.id == p.id),
            v.by_body.get(&p.body),
        ) else {
            return Value::Null;
        };
        let half = Vec3::from(spec.size) / 2.0;
        let hinge_z = spec.hinge.as_ref().map_or(half.z, |h| h.at[2] - spec.at[2]);
        let at = Vec3::new(
            spec.at[0].signum() * (half.x + 0.01),
            0.05,
            -hinge_z.signum() * half.z * 0.75,
        );
        json!({"k": "part", "obj": obj, "at": [at.x, at.y, at.z], "door": 1, "veh": slot})
    }
}

impl Game {
    /// Whether every door of car `slot` that reaches a seat is shut (D-172's addition: the cyber
    /// truck's cabin sealed only so, D-86); a car with none, yes.
    pub(crate) fn doors_all_shut(&self, slot: usize) -> bool {
        let n = self.passenger_seats(Car::Jolt(slot));
        std::iter::once(None)
            .chain((0..n).map(Some))
            .filter_map(|s| self.seat_door(slot, s))
            .all(|i| self.door_shut(slot, i))
    }
}
