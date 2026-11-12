//! The 18-wheeler (D-112; the owner: "18 wheeler, by the warehouse (real two piece, tractor
//! pulling the trailer, very very heavy, more gears, try to be somewhat realistic)").
//!
//! Two vehicles of the game's own kind (`vehicles/semi.toml`, `vehicles/trailer.toml`), each a
//! Jolt wheeled vehicle: the tractor driven as every car is, eighteen gears by the paddles; the
//! trailer a wheeled vehicle with no differential, its eight wheels rolling free and braking.
//! The trailer's kingpin is held to the tractor's fifth wheel by a swing-twist joint
//! (`Hitch`): it turns freely about the tractor's up (`YAW` either way, past where its front
//! meets the cab's back in a jackknife), pitches `PITCH` and rolls `ROLL`. So it swings, it can
//! jackknife and it can roll over, as its mass and its tyres have it.
//!
//! - **The brakes**: the trailer's air brakes are worked by the driver's pedal (S; not by the
//!   tractor's engine braking, which holds its own wheels), its spring brakes by the tractor's
//!   hand brake once the rig is stopped (pulled rolling, it locks the tractor's drive axles
//!   only: a jackknife), or on with nobody in the tractor and the tractor parked (as a parked
//!   rig stands), or with the trailer come off (its air lines torn, they set).
//! - **Coming apart**: the joint lets go when the force it carried, averaged over
//!   `HITCH_WINDOW` s, passes `HITCH_BREAKS` (as a panel's weld is judged, D-22): a crash tears
//!   the trailer off. It is not hitched again by hand.
//! - **Nobody gets into the trailer**: E does not take it, and it has no engine to start.

use super::*;
use oxijolt::{ConstraintId, SwingTwistConstraint, SwingTwistConstraintSettings};

/// Where the fifth wheel's top is on the tractor, and the kingpin under the trailer (each in
/// its own frame, m: x left, y up, z its nose).
pub(crate) const FIFTH_WHEEL: Vec3 = Vec3::new(0.0, 0.30, -2.45);
pub(crate) const KINGPIN: Vec3 = Vec3::new(0.0, -1.425, 7.175);
/// How far the trailer turns about the tractor's up either way, pitches and rolls on it,
/// degrees.
pub(crate) const YAW: f32 = 100.0;
pub(crate) const PITCH: f32 = 14.0;
pub(crate) const ROLL: f32 = 4.0;
/// The coupling lets go above this force (N), averaged over `HITCH_WINDOW` s.
pub(crate) const HITCH_BREAKS: f32 = 3.0e6;
pub(crate) const HITCH_WINDOW: f32 = 0.1;
/// Under this speed (m/s) the tractor's hand brake sets the trailer's spring brakes too.
const STOPPED: f32 = 1.0;
/// Where the rig stands in the freight yard (D-54): the tractor's ground point and heading
/// (degrees, 90 along +x), parked along the court's south fence, its nose east, the trailer
/// behind it toward the yard's west fence.
pub(crate) const YARD_SPOT: (Vec3, f32) = (Vec3::new(-84.5, 0.0, -260.0), 90.0);

/// A trailer held to its tractor: the two vehicles' slots and the joint, and the forces the
/// joint carried the last `HITCH_WINDOW`.
pub(crate) struct Hitch {
    pub(crate) tractor: usize,
    pub(crate) trailer: usize,
    pub(crate) joint: Option<ConstraintId<SwingTwistConstraint>>,
    recent: VecDeque<f32>,
    /// The most force (N, averaged) the joint has carried, for the measures.
    pub(crate) most: f32,
}

impl Game {
    /// The tractor and its trailer, coupled, the tractor's ground point at `at` facing
    /// `heading` degrees, both parked (off, the hand brakes on). Their slots.
    pub(crate) fn spawn_rig(
        &mut self,
        at: Vec3,
        heading: f32,
    ) -> Result<(usize, usize), Box<dyn std::error::Error>> {
        self.spawn_rig_painted(at, heading, None)
    }

    /// `spawn_rig` in `paint` (D-156): the tractor's cab and the trailer's box both; none, the
    /// navy cab and the white box they come in.
    pub(crate) fn spawn_rig_painted(
        &mut self,
        at: Vec3,
        heading: f32,
        paint: Option<String>,
    ) -> Result<(usize, usize), Box<dyn std::error::Error>> {
        let root = self.root.clone();
        let load = |m: &str| -> Result<VehicleFile, Box<dyn std::error::Error>> {
            let mut file =
                vehicle::load(&root.join(vehicle::model_path(m))).map_err(|e| e.join("; "))?;
            tune(&mut file);
            Ok(file)
        };
        let tractor_file = load("semi")?;
        let group = 1 + self.vehs.len() as u32;
        let tractor = self.spawn_vehicle(
            "semi",
            tractor_file,
            group,
            at,
            heading,
            false,
            paint.clone(),
        )?;
        let trailer_file = load("trailer")?;
        let (tp, tr) = pose(&self.world, self.vehs[tractor].built.chassis).ok_or("no tractor")?;
        let fifth = tp + tr * FIFTH_WHEEL;
        // (`vehicle::spawn` stands a chassis this far over the point it is given)
        let w = &trailer_file.wheels;
        let rise = w.radius + w.suspension[1] - w.attach + 0.02;
        let centre = fifth - tr * KINGPIN;
        let group = 1 + self.vehs.len() as u32;
        let trailer = self.spawn_vehicle(
            "trailer",
            trailer_file,
            group,
            centre - Vec3::Y * rise,
            heading,
            false,
            paint,
        )?;
        self.couple(tractor, trailer)?;
        Ok((tractor, trailer))
    }

    /// The tractor and the trailer coupled together that vehicle `slot` is one of, if it is.
    pub(crate) fn coupled(&self, slot: usize) -> Option<(usize, usize)> {
        self.hitches
            .iter()
            .find(|h| h.joint.is_some() && (h.tractor == slot || h.trailer == slot))
            .map(|h| (h.tractor, h.trailer))
    }

    /// The rig in slots `t` and `r` made again where the tractor stands, new, in its paint or
    /// `paint` (the auto shop's, D-156), its trailer coupled straight behind; whoever drove it
    /// still at its wheel, its engine and gear as they were.
    pub(crate) fn rebuild_rig(
        &mut self,
        t: usize,
        r: usize,
        paint: Option<String>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let driver = self
            .players
            .iter()
            .position(|p| p.mode == Mode::Drive { veh: t });
        if let Some(k) = driver {
            self.exit_vehicle(k);
        }
        let (run, gear, parked) = (
            self.vehs[t].ign.run,
            self.vehs[t].gear,
            self.vehs[t].ign.parked,
        );
        let (p, rot) = pose(&self.world, self.vehs[t].built.chassis).ok_or("no tractor")?;
        let fwd = rot * Vec3::Z;
        let heading = fwd.x.atan2(fwd.z).to_degrees();
        let paint = paint.or_else(|| self.vehs[t].paint.clone());
        self.despawn_vehicle(r);
        self.despawn_vehicle(t);
        let floor = self.floor_at(p.x, p.z, p.y + 1.5);
        self.respawn_rig_at_painted(t, r, Vec3::new(p.x, floor, p.z), heading, paint);
        self.vehs[t].ign.run = run;
        self.vehs[t].ign.parked = parked;
        self.vehs[t].gear = gear;
        self.vehs[t].want = gear;
        if let Some(k) = driver {
            self.enter_vehicle(k, t)?;
        }
        Ok(())
    }

    /// The joint between a tractor's fifth wheel and a trailer's kingpin, where they are now.
    fn couple(&mut self, tractor: usize, trailer: usize) -> Result<(), Box<dyn std::error::Error>> {
        let (a, b) = (
            self.vehs[tractor].built.chassis,
            self.vehs[trailer].built.chassis,
        );
        let (tp, tr) = pose(&self.world, a).ok_or("no tractor")?;
        let at = tp + tr * FIFTH_WHEEL;
        let settings =
            SwingTwistConstraintSettings::new(v3(at), (tr * Vec3::Y).into(), (tr * Vec3::Z).into())
                .half_cone_angles(PITCH.to_radians(), ROLL.to_radians())
                .twist_limits(-YAW.to_radians(), YAW.to_radians());
        let joint = self.world.create_constraint(a, b, &settings)?;
        self.hitches
            .retain(|h| h.tractor != tractor && h.trailer != trailer);
        self.hitches.push(Hitch {
            tractor,
            trailer,
            joint: Some(joint),
            recent: VecDeque::new(),
            most: 0.0,
        });
        Ok(())
    }

    /// The hitch a vehicle is part of, as tractor or trailer.
    #[cfg(test)]
    pub(crate) fn hitch_of(&self, slot: usize) -> Option<&Hitch> {
        self.hitches
            .iter()
            .find(|h| h.tractor == slot || h.trailer == slot)
    }

    /// Before the world's step: each trailer braked as its tractor is (its air brakes by the
    /// tractor's pedal, its spring brakes by its hand brake, or set: the tractor parked by the
    /// world, or the trailer come off).
    pub(crate) fn trailers_before(&mut self) {
        for slot in 0..self.vehs.len() {
            if self.vehs[slot].model != "trailer" {
                continue;
            }
            let tractor = self
                .hitches
                .iter()
                .find(|h| h.trailer == slot && h.joint.is_some())
                .map(|h| h.tractor);
            let input = match tractor {
                Some(t) => {
                    let ti = self.vehs[t].built.input;
                    let parked = self.vehs[t].ign.parked && self.vehs[t].driver.is_none();
                    // (its air brakes by the driver's pedal, S: not by the tractor's engine
                    // braking, which Jolt is given as the tractor's own brakes, D-26, D-47; a
                    // truck's engine brake holds its drive axles only)
                    let pedal = self.vehs[t]
                        .driver
                        .and_then(|id| self.players.iter().find(|p| p.id == id))
                        .map_or(0.0, |p| (-p.input.f).clamp(0.0, 1.0));
                    // (the hand brake pulled rolling sets the tractor's own spring brakes only,
                    // its drive axles: they lock and the trailer, rolling on, pushes them round,
                    // a jackknife; stopped it sets the trailer's too, parked)
                    let rolling = self
                        .world
                        .body(self.vehs[t].built.chassis)
                        .is_ok_and(|b| Vec3::from(b.linear_velocity()).length() > STOPPED);
                    DriverInput {
                        brake: pedal,
                        hand_brake: if parked {
                            1.0
                        } else if rolling {
                            0.0
                        } else {
                            ti.hand_brake
                        },
                        ..DriverInput::default()
                    }
                }
                None => DriverInput {
                    hand_brake: 1.0,
                    ..DriverInput::default()
                },
            };
            self.vehs[slot].built.set_input(&mut self.world, input);
            // (its gearbox, which Jolt asks for, never in gear)
            if let Ride::Car(id) = self.vehs[slot].built.vehicle {
                let _ = self.world.vehicle_mut(id).map(|mut c| c.set_gear(0, 0.0));
            }
        }
    }

    /// After the world's step: a joint that carried more than it holds lets go.
    pub(crate) fn hitches_after(&mut self) {
        let window = ((HITCH_WINDOW / DT).round() as usize).max(1);
        let mut torn = Vec::new();
        for (i, h) in self.hitches.iter_mut().enumerate() {
            let Some(j) = h.joint else { continue };
            let Ok(c) = self.world.constraint(j) else {
                h.joint = None;
                continue;
            };
            let f = Vec3::from(c.total_lambda_position()).length() / DT;
            h.recent.push_back(f);
            if h.recent.len() > window {
                h.recent.pop_front();
            }
            let mean = h.recent.iter().sum::<f32>() / h.recent.len() as f32;
            h.most = h.most.max(mean);
            if mean > HITCH_BREAKS {
                torn.push((i, mean));
            }
        }
        for (i, f) in torn {
            if let Some(j) = self.hitches[i].joint.take() {
                let _ = self.world.remove_constraint(j);
                let slot = self.hitches[i].trailer;
                let at = pose(&self.world, self.vehs[slot].built.chassis)
                    .map_or(Vec3::ZERO, |(p, r)| p + r * KINGPIN);
                println!(
                    "play: the trailer tore off its tractor ({:.0} kN)",
                    f / 1000.0
                );
                self.event("tear", at, json!({"panel": "hitch"}));
            }
        }
    }

    /// A vehicle leaving the world (`despawn_vehicle`): its joint first.
    pub(crate) fn unhitch(&mut self, slot: usize) {
        for h in self.hitches.iter_mut() {
            if h.tractor == slot || h.trailer == slot {
                if let Some(j) = h.joint.take() {
                    let _ = self.world.remove_constraint(j);
                }
            }
        }
        self.hitches
            .retain(|h| h.tractor != slot && h.trailer != slot);
    }

    /// An erased tractor or trailer due back (D-95): the whole rig made again, coupled, where
    /// the tractor first stood (its partner, left where it was, taken away first). Whether it
    /// was one of the rig's.
    pub(crate) fn rig_back(&mut self, model: &str) -> bool {
        if model != "semi" && model != "trailer" {
            return false;
        }
        // (the one at home, D-113: with a fresh one made there, another may stand in the world)
        let home = self
            .comebacks
            .iter()
            .find(|c| c.kind == crate::comeback::Kind::Rig && c.home.len() == 2)
            .map(|c| (c.home[0], c.home[1]));
        let tractor = home
            .map(|h| h.0)
            .or_else(|| self.vehs.iter().position(|v| v.model == "semi"));
        let trailer = home
            .map(|h| h.1)
            .or_else(|| self.vehs.iter().position(|v| v.model == "trailer"));
        let (Some(t), Some(r)) = (tractor, trailer) else {
            return false;
        };
        let Some((at, heading)) = self.homes.get(t).copied().flatten() else {
            return false;
        };
        for s in [t, r] {
            if pose(&self.world, self.vehs[s].built.chassis).is_some() {
                self.despawn_vehicle(s);
            }
        }
        let floor = self.floor_at(at.x, at.z, at.y + 1.5);
        self.respawn_rig_at(t, r, at.with_y(floor), heading);
        self.gone.retain(|g| g.slot != t && g.slot != r);
        self.event("car_back", at, json!({"model": "semi", "slot": t}));
        true
    }

    /// For pictures (D-112), `PLAY_SEMI_DEMO`, `PLAY_SEMI_DEMO_AT` s in (10 by default):
    /// - `jackknife`: the rig made again at `PLAY_SEMI_DEMO_SPOT` (`x,z,heading`; where it is
    ///   parked by default), sent along its way at `PLAY_SEMI_DEMO_KMH` (50), and from 1 s
    ///   later the tractor's wheel held at `PLAY_SEMI_DEMO_STEER` (0.3, right) with the brake
    ///   `PLAY_SEMI_DEMO_BRAKE` (`hand`, or `pedal`) on, 6 s;
    /// - `tbone`: the town's sedan set 9 m off the trailer's right side and sent into its middle
    ///   at `PLAY_SEMI_DEMO_KMH` (50);
    /// - `gone`: the rig taken out of the world (the page's draw calls without it).
    pub(crate) fn semi_demo(&mut self) {
        let Ok(mode) = std::env::var("PLAY_SEMI_DEMO") else {
            return;
        };
        let num = |k: &str, or: f32| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(or)
        };
        let start = (num("PLAY_SEMI_DEMO_AT", 10.0) / DT) as u64;
        let kmh = num("PLAY_SEMI_DEMO_KMH", 50.0);
        let Some(h) = self.hitches.first() else {
            return;
        };
        let (t, r) = (h.tractor, h.trailer);
        let send = |g: &mut Game, slot: usize, v: Vec3| {
            let b = &g.vehs[slot].built;
            let ids: Vec<BodyId> = std::iter::once(b.chassis)
                .chain(b.panels.iter().filter(|p| p.weld.is_some()).map(|p| p.body))
                .collect();
            for id in ids {
                if let Ok(mut body) = g.world.body_mut(id) {
                    let _ = body.set_linear_velocity(v.into());
                }
            }
        };
        if mode == "jackknife" {
            if self.tick == start {
                let (mut at, mut heading) =
                    self.homes.get(t).copied().flatten().unwrap_or(YARD_SPOT);
                if let Ok(v) = std::env::var("PLAY_SEMI_DEMO_SPOT") {
                    let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if n.len() == 3 {
                        at = Vec3::new(n[0], 0.0, n[1]);
                        heading = n[2];
                    }
                }
                self.despawn_vehicle(r);
                self.despawn_vehicle(t);
                let floor = self.floor_at(at.x, at.z, at.y + 3.0);
                self.respawn_rig_at(t, r, at.with_y(floor), heading);
                // (running, in neutral: nobody's foot on the gas, nothing held by its engine)
                let v = &mut self.vehs[t];
                v.ign.parked = false;
                v.ign.run = ignition::Run::On;
                v.gear = 0;
                v.want = 0;
                let v = Quat::from_rotation_y(heading.to_radians()) * Vec3::Z * kmh / 3.6;
                send(self, t, v);
                send(self, r, v);
                println!("play: the semi demo: the rig at {kmh} km/h, a jackknife to come");
            } else if self.tick > start + 60 && self.tick < start + 420 {
                let hand = std::env::var("PLAY_SEMI_DEMO_BRAKE").map_or(true, |b| b != "pedal");
                let input = Input {
                    f: if hand { 0.0 } else { -1.0 },
                    s: num("PLAY_SEMI_DEMO_STEER", 0.3),
                    hb: hand,
                    ..Input::default()
                };
                let (mut shifted, mut grind) = (None, false);
                self.drive_with(None, t, input, &mut shifted, &mut grind);
            }
        } else if mode == "gone" && self.tick == start {
            self.despawn_vehicle(r);
            self.despawn_vehicle(t);
            println!("play: the semi demo: the rig taken away");
        } else if mode == "tbone" && self.tick == start {
            let Some(car) = self.vehs.iter().position(|v| v.model == "sedan") else {
                return;
            };
            let Some((rp, rq)) = pose(&self.world, self.vehs[r].built.chassis) else {
                return;
            };
            // (from its right: parked along the yard's south fence, its left is the fence)
            let side = rq * -Vec3::X;
            let toward = -side;
            let start_at = rp + side * 9.0;
            let mut file = match vehicle::load(&self.root.join(vehicle::model_path("sedan"))) {
                Ok(f) => f,
                Err(_) => return,
            };
            tune(&mut file);
            let group = self.vehs[car].group;
            self.despawn_vehicle(car);
            let floor = self.floor_at(start_at.x, start_at.z, 3.0);
            let heading = toward.x.atan2(toward.z).to_degrees();
            if self
                .spawn_vehicle(
                    "sedan",
                    file,
                    group,
                    start_at.with_y(floor),
                    heading,
                    false,
                    None,
                )
                .is_ok()
            {
                // (rolling, not skidding on its parked hand brake)
                self.vehs[car].ign.parked = false;
                send(self, car, toward * kmh / 3.6);
                println!("play: the semi demo: the sedan into the trailer's side at {kmh} km/h");
            }
        }
    }

    /// The rig made again into slots `t` (the tractor) and `r` (the trailer), both taken out of
    /// the world already, the tractor's ground point at `at` facing `heading` degrees, coupled
    /// and parked. The two slots.
    pub(crate) fn respawn_rig_at(
        &mut self,
        t: usize,
        r: usize,
        at: Vec3,
        heading: f32,
    ) -> (usize, usize) {
        self.respawn_rig_at_painted(t, r, at, heading, None)
    }

    /// `respawn_rig_at` in `paint` (D-156), as `spawn_rig_painted`.
    pub(crate) fn respawn_rig_at_painted(
        &mut self,
        t: usize,
        r: usize,
        at: Vec3,
        heading: f32,
        paint: Option<String>,
    ) -> (usize, usize) {
        let load = |root: &Path, m: &str| -> Option<VehicleFile> {
            let mut file = vehicle::load(&root.join(vehicle::model_path(m))).ok()?;
            tune(&mut file);
            Some(file)
        };
        let (Some(tf), Some(rf)) = (load(&self.root, "semi"), load(&self.root, "trailer")) else {
            return (t, r);
        };
        let (group_t, group_r) = (self.vehs[t].group, self.vehs[r].group);
        if self
            .spawn_vehicle("semi", tf, group_t, at, heading, false, paint.clone())
            .is_err()
        {
            return (t, r);
        }
        let Some((tp, tr)) = pose(&self.world, self.vehs[t].built.chassis) else {
            return (t, r);
        };
        let w = &rf.wheels;
        let rise = w.radius + w.suspension[1] - w.attach + 0.02;
        let centre = tp + tr * FIFTH_WHEEL - tr * KINGPIN;
        if self
            .spawn_vehicle(
                "trailer",
                rf,
                group_r,
                centre - Vec3::Y * rise,
                heading,
                false,
                paint,
            )
            .is_ok()
        {
            let _ = self.couple(t, r);
        }
        (t, r)
    }
}
