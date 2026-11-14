//! The stretch limo (D-155; the owner: "one new car addition: a stretch limo (might need to be an suv
//! style, so it fits people sorta standing) where people can ride in the back and a person or robot
//! can drive, the stretch limo should have some break points in the middle so it can basically be
//! broken in half with enough force").
//!
//! Two vehicles of the game's own kind (`vehicles/limo.toml`, `vehicles/limo_rear.toml`), each a Jolt
//! wheeled vehicle: the front half driven as every car is (its front axle steers, its middle axle
//! drives), the back half a wheeled vehicle on one axle at its tail that nothing drives, its brakes
//! worked by whatever works the front half's (a player's pedal, or a driver of its own, D-143, so a
//! robot at the wheel brakes the back half too). The two frames are held at the middle by one weld
//! (`Link`, a Jolt fixed constraint): rigid, no give at all, until the force it carries averaged
//! over `WINDOW` passes `BREAKS` or the torque `BENDS`; then it lets go, once and for good, and each
//! half is a wreck on its own wheels: the front half still drives on its two axles, the back half lies
//! on its front end on the road and drags. Whoever stands in the riders' room is carried by the floor
//! under their feet (D-111's `riding`) and whoever sits on the back bench is welded to its seat, so
//! each stays with the half they were on.
//!
//! - **The riders' room** runs from the partition behind the front seats through the break to the
//!   back bench: its first two metres on the front half, the rest on the back half, 1.88 m clear under the
//!   raised roof, so a player stands in it. Riders get in by the doors at its front end, one each side
//!   on the back half, which E swings open and shut (held by their hinges' motors, as the van's,
//!   D-118); E at one of the back bench's three seats sits you there (a passenger's seat, D-82, its
//!   wheel or no wheel); from inside it nobody's look ever takes the wheel.
//! - **The rear camera** (D-150): while the halves are joined, the front half's is the back half's,
//!   at its tail.

use super::*;
use oxijolt::{ConstraintId, FixedConstraint, MotorSettings, MotorState};

/// The front half's and the back half's models.
pub(crate) const FRONT: &str = "limo";
pub(crate) const REAR: &str = "limo_rear";
/// The weld's place on each frame (m, the frames' middle line at the break): the front half's back
/// end and the back half's front end.
pub(crate) const JOINT_FRONT: Vec3 = Vec3::new(0.0, 0.0, -2.83);
pub(crate) const JOINT_REAR: Vec3 = Vec3::new(0.0, 0.0, 2.93);
/// The weld lets go above this force (N), or above these torques (N·m) about the front half's own
/// axes: bending it up or down (about its x), bending it to a side (about its y) and twisting it
/// (about its z), each averaged over `WINDOW` s, as a panel's weld is judged (D-22).
/// (Measured, play's `limo_weld_measured`, with a weld that never lets go, on the limo as made longer
/// in D-155's addition: a kerb struck at up to 70 km/h put at most 185 kN·m up and down on it and 118
/// twisting, the ramp jumped at up to 40 km/h 158 up and down, a full-lock turn 35 to a side; a fall of half a metre across a barrier 256 up and
/// down and of a metre 338; a sedan into its side at 80 km/h 288 to a side, the dually at 40 km/h 324
/// and at 50 433, the 18-wheeler's tractor at 30 km/h 296 and at 40 405. D-155's second addition, the
/// owner: "it should break when t boned at speed from other cars": a sedan square into its middle
/// at 40 km/h 159 to a side, at 50 190, at 60 235, at 80 284, so it now gives at 175 to a side; the
/// most a kerb put on it to a side was 99, a turn 36.)
pub(crate) const BREAKS: f32 = 600_000.0;
pub(crate) const BENDS: Vec3 = Vec3::new(290_000.0, 175_000.0, 200_000.0);
pub(crate) const WINDOW: f32 = 0.1;
/// Its paint unless it is given one (D-155's addition, the owner: "it should start in all black").
pub(crate) const PAINT: &str = "#141518";
/// Its trim: the bumpers, the grille, the running boards and the bands at the break, chrome; the
/// glowing stripe along its sides, cyan.
const CHROME: &str = "#c9ccd2";
const CYAN: &str = "#19d3e0";
const CHARCOAL: &str = "#26282e";
/// How fast a riders' door's motor swings it (rad/s), open to its hinge's far stop (100 degrees)
/// or shut to its near one, and the most it turns it with (N·m), as the van's.
const DOOR_SPEED: f32 = 2.0;
const DOOR_TORQUE: f32 = 1500.0;
/// A door looked at: its box this much thicker each way (m).
const DOOR_THICK: f32 = 0.03;
/// The riders' doors, left then right.
pub(crate) const DOORS: [&str; 2] = ["door_rl", "door_rr"];
/// The riders' room in each half's frame: half across inside its walls, from the floor to under the
/// roof, and along (the front half's from the partition to its back end, the back half's from its
/// front end to the back bench's back).
const ROOM_X: f32 = 0.94;
const ROOM_Y: [f32; 2] = [-0.05, 1.88];
const ROOM_FRONT: [f32; 2] = [-2.85, -0.79];
const ROOM_REAR: [f32; 2] = [-1.85, 2.95];
/// Its tag axle (the back half's, `steer` in its file) turned against the front wheels this share of
/// their lock at a standstill, the share fading to none at `TAG_FADE` m/s, as a long vehicle's
/// steered rear axle is locked straight at speed (D-155's addition: made longer, its circle grew).
const TAG_SHARE: f32 = 1.0;
const TAG_FADE: f32 = 9.0;
/// The front half's cab ends at its B pillars: looked at behind them, its sides are the riders'
/// room's walls, never a seat's.
pub(crate) const CAB_FROM: f32 = -0.6;

/// The two halves and their weld: the slots, the weld while it holds, the force and torque it
/// carried the last `WINDOW`, the most of each it has carried (averaged), and the tick it let go.
pub(crate) struct Link {
    pub(crate) front: usize,
    pub(crate) rear: usize,
    pub(crate) joint: Option<ConstraintId<FixedConstraint>>,
    recent: VecDeque<(Vec3, Vec3)>,
    pub(crate) most: f32,
    pub(crate) most_torque: f32,
    /// The most torque about each of the front half's axes (averaged, N·m: up and down, to a side,
    /// twisting).
    pub(crate) most_axes: Vec3,
    pub(crate) broke: Option<u64>,
    /// What it holds: `BREAKS` and `BENDS` (a measure sets them higher to see what a blow would
    /// have put on it).
    pub(crate) holds: (f32, Vec3),
}

impl Game {
    /// A limo, its front half's ground point at `at` facing `heading`, both halves parked (off, the
    /// hand brakes on) and welded. Their slots.
    pub(crate) fn spawn_limo(
        &mut self,
        at: Vec3,
        heading: f32,
    ) -> Result<(usize, usize), Box<dyn std::error::Error>> {
        let (f, r) = (self.vehs.len(), self.vehs.len() + 1);
        self.limo_into(f, r, at, heading)
    }

    /// A limo made into slots `f` (the front half) and `r` (the back half), each new or taken out of
    /// the world already, the front half's ground point at `at` facing `heading`; welded and
    /// parked. Their slots.
    pub(crate) fn limo_into(
        &mut self,
        f: usize,
        r: usize,
        at: Vec3,
        heading: f32,
    ) -> Result<(usize, usize), Box<dyn std::error::Error>> {
        self.limo_painted(f, r, at, heading, None)
    }

    /// `limo_into`, in `paint` (its own pearl white if none).
    pub(crate) fn limo_painted(
        &mut self,
        f: usize,
        r: usize,
        at: Vec3,
        heading: f32,
        paint: Option<String>,
    ) -> Result<(usize, usize), Box<dyn std::error::Error>> {
        // (the back half in the slot after the front half's: its lamps light by it, `dress`)
        if r != f + 1 {
            return Err("a limo's back half goes in the slot after its front half's".into());
        }
        let root = self.root.clone();
        let load = |m: &str| -> Result<VehicleFile, Box<dyn std::error::Error>> {
            let mut file =
                vehicle::load(&root.join(vehicle::model_path(m))).map_err(|e| e.join("; "))?;
            tune(&mut file);
            Ok(file)
        };
        let (ff, rf) = (load(FRONT)?, load(REAR)?);
        let paint = Some(paint.unwrap_or_else(|| PAINT.to_string()));
        let f = self.spawn_vehicle(FRONT, ff, f as u32 + 1, at, heading, false, paint.clone())?;
        // (the back half's frame behind the front half's, the welds' places together: the two files
        // stand their frames at one height over the ground)
        let q = Quat::from_rotation_y(heading.to_radians());
        let back = at + q * (JOINT_FRONT - JOINT_REAR).with_y(0.0);
        let r = self.spawn_vehicle(REAR, rf, r as u32 + 1, back, heading, false, paint)?;
        self.weld_limo(f, r)?;
        self.limo_doors(r, 0, false);
        self.limo_doors(r, 1, false);
        Ok((f, r))
    }

    /// The weld between the halves, where they stand now.
    fn weld_limo(&mut self, f: usize, r: usize) -> Result<(), Box<dyn std::error::Error>> {
        let (a, b) = (self.vehs[f].built.chassis, self.vehs[r].built.chassis);
        let (fp, fq) = pose(&self.world, a).ok_or("no front half")?;
        let at = fp + fq * JOINT_FRONT;
        let settings = oxijolt::FixedConstraintSettings::new(
            v3(at),
            (fq * Vec3::X).into(),
            (fq * Vec3::Y).into(),
        );
        let joint = self.world.create_constraint(a, b, &settings)?;
        self.limos.retain(|l| l.front != f && l.rear != r);
        self.limos.push(Link {
            front: f,
            rear: r,
            joint: Some(joint),
            recent: VecDeque::new(),
            most: 0.0,
            most_torque: 0.0,
            most_axes: Vec3::ZERO,
            broke: None,
            holds: (BREAKS, BENDS),
        });
        Ok(())
    }

    /// The link a limo's half is part of.
    pub(crate) fn limo_of(&self, slot: usize) -> Option<&Link> {
        self.limos
            .iter()
            .find(|l| l.front == slot || l.rear == slot)
    }

    /// Whether a limo's halves are still welded.
    pub(crate) fn limo_whole(&self, slot: usize) -> bool {
        self.limo_of(slot).is_some_and(|l| l.joint.is_some())
    }

    /// Before the world's step: each back half braked as its front half is (its pedal and hand
    /// brake from the front half's inputs as they were set this tick, whoever or whatever drives it;
    /// parked, its hand brake on), its gearbox never in gear; woken with the front half. Come apart,
    /// it rolls free.
    pub(crate) fn limos_before(&mut self) {
        for i in 0..self.limos.len() {
            let (f, r) = (self.limos[i].front, self.limos[i].rear);
            if r >= self.vehs.len() || self.vehs[r].model != REAR {
                continue;
            }
            if self.world.body(self.vehs[r].built.chassis).is_err() {
                continue;
            }
            let input = if self.limos[i].joint.is_some() {
                let fi = self.vehs[f].built.input;
                let parked = self.vehs[f].ign.parked && self.vehs[f].driver.is_none();
                // (its tag axle against the front wheels, less as it goes faster, none past
                // `TAG_FADE`)
                let speed = self
                    .world
                    .body(self.vehs[f].built.chassis)
                    .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
                let share = TAG_SHARE * (1.0 - speed / TAG_FADE).clamp(0.0, 1.0);
                DriverInput {
                    brake: fi.brake,
                    hand_brake: if parked { 1.0 } else { fi.hand_brake },
                    right: -fi.right * share,
                    ..DriverInput::default()
                }
            } else {
                DriverInput::default()
            };
            // (asleep at home with the front half; driven, awake with it)
            if !self.vehs[f].file.chassis.sleeps && self.vehs[r].file.chassis.sleeps {
                self.rouse(r);
            }
            self.vehs[r].built.set_input(&mut self.world, input);
            if let Ride::Car(id) = self.vehs[r].built.vehicle {
                let _ = self.world.vehicle_mut(id).map(|mut c| c.set_gear(0, 0.0));
            }
        }
    }

    /// After the world's step: a weld that carried more than it holds lets go.
    pub(crate) fn limos_after(&mut self) {
        let window = ((WINDOW / DT).round() as usize).max(1);
        let mut torn = Vec::new();
        for i in 0..self.limos.len() {
            let Some(j) = self.limos[i].joint else {
                continue;
            };
            let Ok(c) = self.world.constraint(j) else {
                self.limos[i].joint = None;
                continue;
            };
            // (in the front half's frame: Jolt's lambdas are the world's)
            let q = pose(&self.world, self.vehs[self.limos[i].front].built.chassis)
                .map_or(Quat::IDENTITY, |p| p.1);
            let f = q.inverse() * Vec3::from(c.total_lambda_position()) / DT;
            let t = q.inverse() * Vec3::from(c.total_lambda_rotation()) / DT;
            let l = &mut self.limos[i];
            l.recent.push_back((f, t));
            if l.recent.len() > window {
                l.recent.pop_front();
            }
            let n = l.recent.len() as f32;
            let mean = l.recent.iter().map(|x| x.0).sum::<Vec3>() / n;
            let mean_t = l.recent.iter().map(|x| x.1).sum::<Vec3>() / n;
            l.most = l.most.max(mean.length());
            l.most_torque = l.most_torque.max(mean_t.length());
            l.most_axes = l.most_axes.max(mean_t.abs());
            if mean.length() > l.holds.0 || mean_t.abs().cmpgt(l.holds.1).any() {
                torn.push((i, mean.length(), mean_t.length()));
            }
        }
        for (i, f, t) in torn {
            if let Some(j) = self.limos[i].joint.take() {
                let _ = self.world.remove_constraint(j);
                self.limos[i].broke = Some(self.tick);
                let slot = self.limos[i].front;
                let at = pose(&self.world, self.vehs[slot].built.chassis)
                    .map_or(Vec3::ZERO, |(p, r)| p + r * JOINT_FRONT);
                println!(
                    "play: a limo broke in half ({:.0} kN, {:.0} kN·m)",
                    f / 1000.0,
                    t / 1000.0
                );
                self.event("tear", at, json!({"panel": "limo"}));
                self.event("crash", at, json!({"dv": 8.0}));
            }
        }
    }

    /// A vehicle leaving the world (`despawn_vehicle`): a limo half's weld first.
    pub(crate) fn unlink_limo(&mut self, slot: usize) {
        for l in self.limos.iter_mut() {
            if (l.front == slot || l.rear == slot)
                && let Some(j) = l.joint.take()
            {
                let _ = self.world.remove_constraint(j);
            }
        }
        self.limos.retain(|l| l.front != slot && l.rear != slot);
    }

    /// Where vehicle `slot`'s reversing camera sits in its chassis's frame (D-150): a limo's front
    /// half, welded, carries its back half's at its tail.
    pub(crate) fn rear_camera_of(&self, slot: usize) -> Option<Vec3> {
        let v = &self.vehs[slot];
        if v.model == FRONT
            && let Some(l) = self.limo_of(slot).filter(|l| l.joint.is_some())
        {
            let back = self.vehs[l.rear].file.back_camera();
            return Some(JOINT_FRONT - JOINT_REAR + back);
        }
        v.file.rear_camera()
    }

    /// A limo half in the auto shop's bay made new (`rebuild_vehicle`, D-155): the whole limo, both
    /// halves welded again where its front half stands, in `paint` or the paint it had, its engine,
    /// gear and driver as they were.
    pub(crate) fn rebuild_limo(
        &mut self,
        slot: usize,
        paint: Option<String>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (f, r) = self
            .limo_of(slot)
            .map(|l| (l.front, l.rear))
            .ok_or("not a limo")?;
        let driver = self
            .players
            .iter()
            .position(|p| p.mode == Mode::Drive { veh: f });
        if let Some(k) = driver {
            self.exit_vehicle(k);
        }
        let (run, gear, parked) = (
            self.vehs[f].ign.run,
            self.vehs[f].gear,
            self.vehs[f].ign.parked,
        );
        let (p, q) = pose(&self.world, self.vehs[f].built.chassis).ok_or("no chassis")?;
        let fwd = q * Vec3::Z;
        let heading = fwd.x.atan2(fwd.z).to_degrees();
        let paint = paint.or_else(|| self.vehs[f].paint.clone());
        self.despawn_vehicle(r);
        self.despawn_vehicle(f);
        let floor = self.floor_at(p.x, p.z, p.y + 1.5);
        self.limo_painted(f, r, Vec3::new(p.x, floor, p.z), heading, paint)?;
        self.vehs[f].ign.run = run;
        self.vehs[f].ign.parked = parked;
        self.vehs[f].gear = gear;
        self.vehs[f].want = gear;
        if let Some(k) = driver {
            self.enter_vehicle(k, f)?;
        }
        Ok(())
    }

    /// The limo at home (D-155), made at the very end of the first step, after the court house it
    /// stands outside (`make_court`); `PLAY_NO_LIMO=1` leaves it out.
    pub(crate) fn make_limo(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("PLAY_NO_LIMO").is_some() {
            return Ok(());
        }
        let Some(i) = self
            .city
            .homes
            .iter()
            .position(|h| h.kind == city::HomeKind::Limo)
        else {
            return Ok(());
        };
        if self.home_cars.len() < self.city.homes.len() {
            self.home_cars.resize(self.city.homes.len(), None);
        }
        let h = self.city.homes[i].clone();
        let at = Vec3::from(h.at);
        let floor = self.floor_at(at.x, at.z, at.y + 1.5);
        let (f, r) = self.spawn_limo(at.with_y(floor), h.heading)?;
        self.park_asleep(f);
        self.park_asleep(r);
        self.home_cars[i] = Some(f);
        self.watch_home(
            crate::comeback::Kind::Limo,
            vec![f, r],
            at.with_y(floor),
            h.heading,
        );
        Ok(())
    }

    /// A parked vehicle let fall asleep in Jolt until someone drives it, as the lot's cars are
    /// (D-41's addition, `lot_vehicle`; `rouse` wakes it).
    pub(crate) fn park_asleep(&mut self, slot: usize) {
        let v = &mut self.vehs[slot];
        v.file.chassis.sleeps = true;
        v.rest.by_rule = false;
        let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
            .chain(v.built.panels.iter().map(|p| p.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = self.world.body_mut(b) {
                let _ = b.set_allow_sleeping(true);
            }
        }
    }

    /// Vehicle `slot`'s gearbox out of gear in Jolt, as a parked one's is from the start
    /// (`spawn_vehicle`): Jolt's engine never stops, and in gear at its idle it pushes a vehicle
    /// nobody drives on against its hand brake. Its own gear is kept: driven again, Jolt is told it.
    pub(crate) fn park_gearbox(&mut self, slot: usize) {
        let _ = match self.vehs[slot].built.vehicle {
            Ride::Car(id) => self.world.vehicle_mut(id).map(|mut c| c.set_gear(0, 1.0)),
            Ride::Bike(id) => self.world.vehicle_mut(id).map(|mut c| c.set_gear(0, 1.0)),
            Ride::Tracked(id) => self.world.vehicle_mut(id).map(|mut c| c.set_gear(0, 1.0)),
        };
    }

    /// The limo at home's slots, if one stands there.
    #[cfg(test)]
    pub(crate) fn limo_slots(&self) -> Option<(usize, usize)> {
        let f = self
            .comebacks
            .iter()
            .find(|c| c.kind == crate::comeback::Kind::Limo)
            .map(|c| c.home[0])?;
        self.limo_of(f).map(|l| (l.front, l.rear))
    }

    /// An erased limo half due back (D-95): the whole limo made again, welded, at its home (its
    /// partner, left where it was, taken away first). Whether it was one of a limo's.
    pub(crate) fn limo_back(&mut self, model: &str) -> bool {
        if model != FRONT && model != REAR {
            return false;
        }
        let home = self
            .comebacks
            .iter()
            .find(|c| c.kind == crate::comeback::Kind::Limo && c.home.len() == 2)
            .map(|c| (c.home[0], c.home[1]));
        let Some((f, r)) = home else {
            return false;
        };
        let Some((at, heading)) = self.homes.get(f).copied().flatten() else {
            return false;
        };
        for s in [f, r] {
            if pose(&self.world, self.vehs[s].built.chassis).is_some() {
                self.despawn_vehicle(s);
            }
        }
        let floor = self.floor_at(at.x, at.z, at.y + 1.5);
        if let Err(e) = self.limo_into(f, r, at.with_y(floor), heading) {
            eprintln!("play: an erased limo back: {e}");
        }
        self.gone.retain(|g| g.slot != f && g.slot != r);
        self.event("car_back", at, json!({"model": FRONT, "slot": f}));
        true
    }

    // ------------------------------------------------------------ the riders' doors
    /// Back half `slot`'s door `side` (0 its left, 1 its right) opened or shut: its hinge's motor
    /// swung to its far stop or its near one.
    pub(crate) fn limo_doors(&mut self, slot: usize, side: usize, open: bool) {
        self.vehs[slot].van_open[side] = open;
        let id = DOORS[side];
        // (the left door opens one way about its hinge, the right the other)
        let way = if side == 0 { -1.0 } else { 1.0 };
        let Some(p) = self.vehs[slot].built.panels.iter().find(|p| p.id == id) else {
            return;
        };
        let (Some(vehicle::Mount::Hinge(h)), body) = (p.weld, p.body) else {
            return;
        };
        if let Ok(mut c) = self.world.constraint_mut(h) {
            let _ = c.set_motor_settings(
                MotorSettings::default().torque_limits(-DOOR_TORQUE, DOOR_TORQUE),
            );
            let _ = c.set_target_angular_velocity(if open { way } else { -way } * DOOR_SPEED);
            c.set_motor_state(MotorState::Velocity);
        }
        if let Ok(mut b) = self.world.body_mut(body) {
            b.activate();
        }
    }

    /// Back half `slot`'s door `side` while it still hangs, a box for E's look (middle, turn, half
    /// sizes): the door and its glass, floor to roof.
    pub(crate) fn limo_door_box(&self, slot: usize, side: usize) -> Option<(Vec3, Quat, Vec3)> {
        let v = &self.vehs[slot];
        let id = DOORS[side];
        let p = v
            .built
            .panels
            .iter()
            .find(|p| p.id == id && p.weld.is_some())?;
        let spec = v.file.panels.iter().find(|q| q.id == id)?;
        let (c, q) = pose(&self.world, p.body)?;
        // (its glass over it: the box from the door's foot to the glass's top)
        let half =
            Vec3::new(spec.size[0] / 2.0, 0.93, spec.size[2] / 2.0) + Vec3::splat(DOOR_THICK);
        Some((c + q * Vec3::Y * (0.93 - spec.size[1] / 2.0), q, half))
    }

    /// E looking at back half `slot`'s door `side`: shut, it opens; open, it shuts.
    pub(crate) fn limo_door(&mut self, k: usize, slot: usize, side: usize) {
        let open = !self.vehs[slot].van_open[side];
        self.limo_doors(slot, side, open);
        println!(
            "play: player {} {} a limo's {} door",
            self.players[k].id,
            if open { "opened" } else { "shut" },
            if side == 0 { "left" } else { "right" }
        );
    }

    /// The glow for E on back half `slot`'s door `side`: its handle near its free edge at a hand's
    /// height, on the face toward `eye` (the page draws it on the door's own object).
    pub(crate) fn limo_handle(&self, slot: usize, side: usize, eye: Vec3) -> Value {
        let v = &self.vehs[slot];
        let id = DOORS[side];
        let Some(p) = v.built.panels.iter().find(|p| p.id == id) else {
            return Value::Null;
        };
        let (Some(&obj), Some((c, q))) = (v.by_body.get(&p.body), pose(&self.world, p.body)) else {
            return Value::Null;
        };
        let local = q.inverse() * (eye - c);
        let at = Vec3::new(0.04 * local.x.signum(), 0.3, -0.4);
        json!({"k": "part", "obj": obj, "at": [at.x, at.y, at.z]})
    }

    /// Whether `eye` is in a limo's riders' room: half `slot`'s part of it.
    pub(crate) fn in_limo_room(&self, slot: usize, eye: Vec3) -> bool {
        let v = &self.vehs[slot];
        let along = match v.model {
            FRONT => ROOM_FRONT,
            REAR => ROOM_REAR,
            _ => return false,
        };
        pose(&self.world, v.built.chassis).is_some_and(|(p, r)| {
            let l = r.inverse() * (eye - p);
            l.x.abs() < ROOM_X
                && (ROOM_Y[0]..ROOM_Y[1]).contains(&l.y)
                && (along[0]..along[1]).contains(&l.z)
        })
    }

    /// The back bench's seat of back half `slot` nearest `local` (its frame) across the ground,
    /// within half a metre, and not taken: E there sits you on it (D-82's passenger's seat).
    pub(crate) fn limo_seat(&self, slot: usize, local: Vec3) -> Option<usize> {
        let v = &self.vehs[slot];
        if v.burning {
            return None;
        }
        let car = seats::Car::Jolt(slot);
        Self::passenger_panels(&v.file)
            .iter()
            .enumerate()
            .map(|(n, p)| (n, (Vec3::from(p.at) - local).with_y(0.0).length()))
            .filter(|&(n, d)| d < 0.5 && !self.riders.iter().any(|r| r.car == car && r.n == n))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(n, _)| n)
    }

    /// For pictures, `PLAY_LIMO_BOARD=x,z;x,z;...`: the second player to join and those after start
    /// standing in the limo at home's riders' room, at those places in its back half's frame (m: x
    /// its left, z its nose), the last for the rest; `PLAY_LIMO_OPEN=1` opens its right door first.
    pub(crate) fn limo_board(&mut self) -> Option<Vec3> {
        let all = std::env::var("PLAY_LIMO_BOARD").ok()?;
        let n = self.players.len().checked_sub(1)?;
        let spots: Vec<Vec3> = all
            .split(';')
            .filter_map(|s| {
                let v: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                (v.len() == 2).then(|| Vec3::new(v[0], 0.1, v[1]))
            })
            .collect();
        let spot = *spots.get(n.min(spots.len().checked_sub(1)?))?;
        let r = self.limos.first()?.rear;
        if std::env::var("PLAY_LIMO_OPEN").is_ok_and(|v| v == "1") {
            self.limo_doors(r, 1, true);
        }
        let (p, q) = pose(&self.world, self.vehs[r].built.chassis)?;
        Some(p + q * spot)
    }

    /// For pictures (D-155), `PLAY_LIMO_DEMO=mode`, `PLAY_LIMO_DEMO_AT` s in (8 by default), the
    /// limo at home first moved to `PLAY_LIMO_DEMO_SPOT` (`x,z,heading`) if given:
    /// - `tbone`: an 18-wheeler's tractor (`PLAY_LIMO_DEMO_TRUCK`, any model) set 14 m off the limo's
    ///   right side at its middle and sent into it at `PLAY_LIMO_DEMO_KMH` (60);
    /// - `jump`: the limo sent along its way at `PLAY_LIMO_DEMO_KMH`, its engine running in its top
    ///   gear and its gas held, nobody at its wheel (point it at the ramps behind the dealership);
    /// - `drive`: the same at a walk and no further (for pictures of it moving).
    pub(crate) fn limo_demo(&mut self) {
        let Ok(mode) = std::env::var("PLAY_LIMO_DEMO") else {
            return;
        };
        let num = |k: &str, or: f32| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(or)
        };
        let start = (num("PLAY_LIMO_DEMO_AT", 8.0) / DT) as u64;
        let kmh = num("PLAY_LIMO_DEMO_KMH", 60.0);
        let Some(l) = self.limos.first() else {
            return;
        };
        let (f, r) = (l.front, l.rear);
        let send = |g: &mut Game, slot: usize, v: Vec3| {
            let b = &g.vehs[slot].built;
            let ids: Vec<BodyId> = std::iter::once(b.chassis)
                .chain(b.panels.iter().filter(|p| p.weld.is_some()).map(|p| p.body))
                .collect();
            for id in ids {
                if let Ok(mut body) = g.world.body_mut(id) {
                    let _ = body.set_linear_velocity(v.into());
                    body.activate();
                }
            }
        };
        if self.tick == start.saturating_sub(60)
            && let Ok(v) = std::env::var("PLAY_LIMO_DEMO_SPOT")
        {
            let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if n.len() == 3 {
                self.despawn_vehicle(r);
                self.despawn_vehicle(f);
                let floor = self.floor_at(n[0], n[1], 3.0);
                if let Err(e) = self.limo_into(f, r, Vec3::new(n[0], floor, n[1]), n[2]) {
                    eprintln!("play: the limo demo: {e}");
                }
                println!("play: the limo demo: the limo at {}, {}", n[0], n[1]);
            }
            return;
        }
        let Some((fp, fq)) = pose(&self.world, self.vehs[f].built.chassis) else {
            return;
        };
        let ahead = fq * Vec3::Z;
        match mode.as_str() {
            "tbone" if self.tick == start => {
                let model: &'static str = match std::env::var("PLAY_LIMO_DEMO_TRUCK") {
                    Ok(m) => Box::leak(m.into_boxed_str()),
                    Err(_) => "semi",
                };
                let Ok(mut file) = vehicle::load(&self.root.join(vehicle::model_path(model)))
                else {
                    return;
                };
                tune(&mut file);
                let middle = fp + fq * JOINT_FRONT;
                let side = fq * -Vec3::X;
                let from = middle + side * 14.0;
                let toward = -side;
                let heading = toward.x.atan2(toward.z).to_degrees();
                let floor = self.floor_at(from.x, from.z, 3.0);
                let slot = self.vehs.len();
                match self.spawn_vehicle(
                    model,
                    file,
                    slot as u32 + 1,
                    from.with_y(floor),
                    heading,
                    false,
                    None,
                ) {
                    Ok(t) => {
                        // (rolling free in neutral, nobody at its wheel)
                        self.vehs[t].ign.parked = false;
                        self.vehs[t].gear = 0;
                        self.vehs[t].want = 0;
                        let v = toward * kmh / 3.6;
                        send(self, t, v);
                        println!(
                            "play: the limo demo: a {model} into the limo's side at {kmh} km/h"
                        );
                    }
                    Err(e) => eprintln!("play: the limo demo: {e}"),
                }
            }
            "jump" | "drive" if self.tick == start => {
                self.rouse(f);
                self.rouse(r);
                let v = &mut self.vehs[f];
                v.ign.parked = false;
                v.ign.run = ignition::Run::On;
                let top = v.file.gearbox.ratios.len() as i32;
                let gear = if mode == "jump" { top.min(3) } else { 1 };
                v.gear = gear;
                v.want = gear;
                let vel = ahead * kmh / 3.6;
                send(self, f, vel);
                send(self, r, vel);
                println!("play: the limo demo: the limo away at {kmh} km/h");
            }
            "jump" | "drive" if self.tick > start && self.tick < start + 600 => {
                let speed = self
                    .world
                    .body(self.vehs[f].built.chassis)
                    .map_or(0.0, |b| Vec3::from(b.linear_velocity()).dot(ahead));
                let gas = if speed * 3.6 < kmh { 1.0 } else { 0.0 };
                self.auto.insert(
                    f,
                    Input {
                        f: gas,
                        ..Input::default()
                    },
                );
            }
            _ => {}
        }
    }
}

/// What a limo half's part is drawn in, whatever its paint: its bumpers, grille and running boards
/// chrome. (The posts at the break are in its paint, so its body reads as one, D-155's second
/// addition: the owner, "i don't like the vertical white line, it should look seamless".)
pub(crate) fn colour(model: &str, part: &str) -> Option<Value> {
    if model != FRONT && model != REAR {
        return None;
    }
    match part {
        "front_bumper" | "rear_bumper" | "step_l" | "step_r" => Some(json!({ "hex": CHROME })),
        "grille" => Some(json!({"p": 6})),
        _ => None,
    }
}

/// Whether a glass pane of a limo half is smoked: every pane but the windscreen the driver looks
/// through and the partition behind him.
pub(crate) fn smoked(model: &str, part: &str) -> bool {
    (model == FRONT || model == REAR) && part != "windscreen" && part != "windscreen_div"
}

/// Whether a glass pane of a limo half is dark privacy glass: the riders' room's (its sides, its
/// doors', its back's and the raised roof's front), not the driver's.
pub(crate) fn dark(model: &str, part: &str) -> bool {
    match model {
        FRONT => matches!(part, "windscreen_l" | "windscreen_r" | "windscreen_brow"),
        REAR => part.starts_with("windscreen"),
        _ => false,
    }
}

/// What `part` of a limo half (its middle `centre` against the chassis's) is drawn with beyond its
/// box: the lamp bars across the nose and the tail that wrap round the corners, the glowing cyan
/// stripe and the chrome line along the sides (carried across the posts at the break, and the
/// front half's posts and raised roof lapped over the break's gap in its paint, so the body reads
/// as one, D-155's second addition), door mirrors, the riders' doors' handles, a wing over the back
/// glass.
pub(crate) fn dress(model: &str, part: &str, centre: Vec3, veh: usize) -> Option<Vec<Vis>> {
    if model != FRONT && model != REAR {
        return None;
    }
    let boxed = |at: [f32; 3], size: [f32; 3], colour: Value| Vis {
        kind: "box",
        dims: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0],
        at: Vec3::from(at) - centre,
        rot: Quat::IDENTITY,
        colour,
    };
    // (in the part's own frame: a tilted panel's)
    let own = |at: [f32; 3], size: [f32; 3], colour: Value| Vis {
        kind: "box",
        dims: [size[0] / 2.0, size[1] / 2.0, size[2] / 2.0],
        at: Vec3::from(at),
        rot: Quat::IDENTITY,
        colour,
    };
    // (the back half's lamps light while its front half is driven: its front half is made in the
    // slot before it, `limo_painted`)
    let by = if model == REAR {
        veh.saturating_sub(1)
    } else {
        veh
    };
    let lamp = |kind: &str| json!({"lamp": kind, "veh": by});
    let black = || json!({"p": 6});
    let glow = json!({ "glow": CYAN });
    let band = json!({ "hex": CHARCOAL });
    // (a piece in the car's own paint, whatever it is: `retro::BODY`'s key)
    const PAINTED: &str = crate::retro::BODY;
    let chrome = json!({ "hex": CHROME });
    let s = if part.ends_with('r') && part.contains('_') && !part.ends_with("rear") {
        -1.0f32
    } else {
        1.0
    };
    // the band low on a side and the stripe over it, on a side whose outer face is at x, z[0] to z[1]
    let flank = |v: &mut Vec<Vis>, x: f32, z: [f32; 2]| {
        let (mid, len) = ((z[0] + z[1]) / 2.0, z[1] - z[0]);
        v.push(boxed(
            [s * (x + 0.002), 0.17, mid],
            [0.012, 0.03, len],
            chrome.clone(),
        ));
        v.push(boxed(
            [s * (x + 0.003), 0.64, mid],
            [0.012, 0.035, len],
            glow.clone(),
        ));
    };
    let mut v = Vec::new();
    match (model, part) {
        ("limo", "door_l" | "door_r") => {
            flank(&mut v, 1.0, [-0.6, 0.6]);
            // a door mirror, black, at the glass's foot
            v.push(boxed([s * 1.06, 0.9, 0.5], [0.12, 0.09, 0.06], black()));
        }
        ("limo", "side_l" | "side_r") => flank(&mut v, 1.0, [-0.78, -0.6]),
        ("limo", "wall_l" | "wall_r") => flank(&mut v, 1.0, [-2.77, -0.77]),
        ("limo", "post_l" | "post_r") => {
            // its side lapped over the gap at the break, floor to roof, in its paint, and the
            // stripes carried across
            v.push(boxed(
                [s * 0.97, 0.94, -2.83],
                [0.06, 1.88, 0.06],
                json!({ PAINTED: true }),
            ));
            flank(&mut v, 1.0, [-2.86, -2.75]);
        }
        ("limo", "roof_hi") => {
            // the raised roof lapped over the gap at the break, in its paint
            v.push(boxed(
                [0.0, 1.905, -2.85],
                [2.0, 0.05, 0.07],
                json!({ PAINTED: true }),
            ));
        }
        ("limo_rear", "post_fl" | "post_fr") => flank(&mut v, 1.0, [2.85, 2.9]),
        ("limo_rear", "wall_fl" | "wall_fr") => flank(&mut v, 1.0, [1.79, 2.85]),
        ("limo_rear", "door_rl" | "door_rr") => {
            flank(&mut v, 1.0, [0.8, 1.8]);
            // its handle, near its free edge
            v.push(boxed([s * 1.006, 0.76, 0.9], [0.02, 0.05, 0.18], chrome));
        }
        ("limo_rear", "wall_l" | "wall_r") => {
            flank(&mut v, 1.0, [-1.86, 0.75]);
            // the tail lamps wrapped round onto the sides
            v.push(boxed(
                [s * 1.003, 0.64, -1.78],
                [0.012, 0.06, 0.18],
                lamp("tail"),
            ));
        }
        ("limo_rear", "back") => {
            // one tail lamp bar across the back, and a dark plinth under it
            v.push(boxed(
                [0.0, 0.64, -1.902],
                [1.86, 0.06, 0.012],
                lamp("tail"),
            ));
            v.push(boxed([0.0, 0.3, -1.902], [1.2, 0.2, 0.01], band));
        }
        // the slit of lamps wrapped round onto the wings
        ("limo", "headlight_l" | "headlight_r") => {
            v.push(boxed(
                [s * 1.003, 0.42, 2.18],
                [0.012, 0.05, 0.26],
                lamp("head"),
            ));
        }
        // the sloped wings: the band and the stripe, in their own frames
        ("limo", "wing_l" | "wing_r") => {
            v.push(own([s * 0.032, -0.17, 0.0], [0.012, 0.16, 1.5], band));
            v.push(own([s * 0.033, 0.18, -0.1], [0.012, 0.035, 1.3], glow));
        }
        // a lamp strip over the windscreen, in its black housing, and an aerial's foot
        ("limo", "roof") => {
            v.push(boxed([0.0, 1.512, 0.22], [1.6, 0.05, 0.1], black()));
            v.push(boxed([0.0, 1.512, 0.272], [1.5, 0.03, 0.012], lamp("head")));
        }
        // a wing over the back glass, on two posts
        ("limo_rear", "roof") => {
            v.push(boxed([0.0, 2.02, -1.8], [1.8, 0.03, 0.26], band.clone()));
            for x in [0.7f32, -0.7] {
                v.push(boxed([x, 1.97, -1.75], [0.05, 0.08, 0.06], band.clone()));
            }
        }
        // the grille's slots
        ("limo", "grille") => {
            for y in [0.3f32, 0.22] {
                v.push(boxed([0.0, y, 2.327], [1.3, 0.03, 0.01], json!({"p": 5})));
            }
        }
        _ => return None,
    }
    Some(v)
}
