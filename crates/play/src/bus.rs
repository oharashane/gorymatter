//! The school bus at work (D-111; the owner: "school bus (slow, other players can get in and ride
//! in the back, like actually walk around while moving, easy to smash up, maybe some soft body
//! physics)"). Its body is `vehicles/bus.toml`; riders walk about on its floor by `riding`. Here:
//! its folding door, its leaves turned by their hinges' motors (a push harder than the motors
//! still moves them), worked by E as every door is (the owner: "school bus should use E for the
//! door, always E for all doors"): on foot at it, shut, E opens it; open, E takes the wheel when
//! nobody drives (as getting in at a car's door) and shuts it when someone does; the driver
//! looking right, at it, opens or shuts it, the engine on or off (`ignition::turn_key`). The
//! emergency door at the back, which E opens from inside or out; where E gets you into the
//! driver's seat (by the folding door or beside the seat, not anywhere within reach of the bus's
//! middle, where its riders stand); and where its driver stands up, getting out: in the bus,
//! beside the seat.

use super::*;
use oxijolt::{MotorSettings, MotorState, SpringSettings};

/// In the bus's frame (x its left, y up from its frame's middle, z its nose): outside the folding
/// door, on its steps, and beside the driver's seat. E with your chest within `ENTER_REACH` of one
/// takes the wheel.
const ENTER: [Vec3; 3] = [
    Vec3::new(-1.6, 0.25, 1.95),
    Vec3::new(-0.85, 0.6, 1.95),
    Vec3::new(0.1, 1.08, 1.75),
];
pub(crate) const ENTER_REACH: f32 = 1.5;
/// Where its driver stands up to, getting out (feet, in its frame): beside the seat, between it
/// and the steps down to the door.
const STANDS: Vec3 = Vec3::new(-0.05, 0.2, 1.9);
/// The folding door's leaves open, rad from shut (the front leaf turns one way, the back the
/// other), and the most their motors turn them with, N·m.
const DOOR_OPEN: f32 = 1.5;
const DOOR_TORQUE: f32 = 600.0;
const DOOR_HZ: f32 = 10.0;
/// Its bumper's front, ahead of its middle (m).
const AHEAD_OF_MIDDLE: f32 = 4.72;
/// The emergency door's middle (its frame) and how near your chest must be for E to open it.
const REAR_DOOR: Vec3 = Vec3::new(0.0, 1.13, -6.88);
const REAR_REACH: f32 = 1.3;

/// School bus yellow, its body's paint unless another is given.
pub(crate) const YELLOW: &str = "#f2a900";

/// A wall below its windows (`side_l1` .. `side_r4`): its x and its ends along (front, back), as
/// `vehicles/bus.toml` has them, for the rails drawn on it.
pub(crate) fn side_span(id: &str) -> Option<(f32, f32, f32)> {
    Some(match id {
        "side_l1" => (1.19, 2.48, 1.25),
        "side_l2" => (1.19, 1.25, -1.6),
        "side_l3" => (1.19, -1.6, -4.45),
        "side_l4" => (1.19, -4.45, -6.91),
        "side_r2" => (-1.19, 1.5, -1.6),
        "side_r3" => (-1.19, -1.6, -4.45),
        "side_r4" => (-1.19, -4.45, -6.91),
        _ => return None,
    })
}

/// The cream its inside is lined with, over its ceiling and above its windows.
pub(crate) const LINER: &str = "#d9d2bd";

/// A band over the windows (`band_l1` .. `band_r3`): its x and its ends along, as
/// `vehicles/bus.toml` has them.
pub(crate) fn band_span(id: &str) -> Option<(f32, f32, f32)> {
    Some(match id {
        "band_l1" => (1.19, 2.48, -0.6),
        "band_l2" => (1.19, -0.6, -3.7),
        "band_l3" => (1.19, -3.7, -6.91),
        "band_r1" => (-1.19, 1.5, -0.6),
        "band_r2" => (-1.19, -0.6, -3.7),
        "band_r3" => (-1.19, -3.7, -6.91),
        _ => return None,
    })
}

/// The posts between the windows that a band over them (`band_l1` .. `band_r3`) carries: each
/// one's x and z.
pub(crate) fn posts(id: &str) -> Vec<(f32, f32)> {
    let Some((x, z0, z1)) = band_span(id) else {
        return Vec::new();
    };
    // (either side of each of the nine windows by the rows, 0.85 m apart from 0.8 m ahead, and
    // the driver's window's front edge on the left)
    let mut zs: Vec<f32> = (0..=9).map(|i| 0.8 + 0.425 - 0.85 * i as f32).collect();
    if x > 0.0 {
        zs.push(2.36);
    }
    zs.into_iter()
        .filter(|z| *z <= z0 && *z > z1)
        .map(|z| (x + x.signum() * 0.01, z))
        .collect()
}

impl Game {
    /// How far `at` (a chest) is from where E takes bus `slot`'s wheel, m.
    pub(crate) fn bus_reach(&self, slot: usize, at: Vec3) -> Option<f32> {
        let (p, r) = pose(&self.world, self.vehs[slot].built.chassis)?;
        ENTER
            .iter()
            .map(|&e| (p + r * e).distance(at))
            .min_by(f32::total_cmp)
    }

    /// Where bus `slot`'s driver stands up to, getting out (world).
    pub(crate) fn bus_stands(&self, slot: usize) -> Option<Vec3> {
        pose(&self.world, self.vehs[slot].built.chassis).map(|(p, r)| p + r * STANDS)
    }

    /// Bus `slot`'s folding door opened or shut: its leaves' motors turned to it.
    pub(crate) fn bus_doors(&mut self, slot: usize, open: bool) {
        self.vehs[slot].doors_open = open;
        // (folding in: the front leaf turns one way about its front edge, the back the other)
        for (id, way) in [("door_f", -1.0f32), ("door_b", 1.0)] {
            let Some(vehicle::Mount::Hinge(h)) = self.vehs[slot]
                .built
                .panels
                .iter()
                .find(|p| p.id == id)
                .and_then(|p| p.weld)
            else {
                continue;
            };
            if let Ok(mut c) = self.world.constraint_mut(h) {
                // (a stiff spring: the leaves held where they are put, as the door's linkage
                // holds them; Jolt's default 2 Hz let a rider walk them open)
                let _ = c.set_motor_settings(
                    MotorSettings::default()
                        .spring(SpringSettings::FrequencyAndDamping {
                            frequency: DOOR_HZ,
                            damping: 1.0,
                        })
                        .torque_limits(-DOOR_TORQUE, DOOR_TORQUE),
                );
                let _ = c.set_target_angle(if open { way * DOOR_OPEN } else { 0.0 });
                c.set_motor_state(MotorState::Position);
            }
        }
    }

    /// E on foot at a bus's folding door (`at` your chest within `ENTER_REACH` of outside it or
    /// its steps): shut, it opens; open, with someone at the wheel, it shuts. Open with nobody
    /// at the wheel, E takes the wheel there (`act`'s vehicles) and this leaves it. Whether it
    /// worked a door.
    pub(crate) fn at_folding_door(&mut self, k: usize, at: Vec3) -> bool {
        let Some(slot) = (0..self.vehs.len()).find(|&s| {
            self.vehs[s].model == "bus"
                && pose(&self.world, self.vehs[s].built.chassis).is_some_and(|(p, r)| {
                    ENTER[..2]
                        .iter()
                        .any(|&e| (p + r * e).distance(at) < ENTER_REACH)
                })
        }) else {
            return false;
        };
        let v = &self.vehs[slot];
        if v.doors_open && v.driver.is_none() {
            return false;
        }
        // (nearer the seat than the door or its steps, standing up inside beside it, E takes the
        // wheel, the door shut or not: a bus waits with its door shut since D-113's addition)
        if v.driver.is_none()
            && let Some((p, r)) = pose(&self.world, v.built.chassis)
        {
            let door = ENTER[..2]
                .iter()
                .map(|&e| (p + r * e).distance(at))
                .fold(f32::INFINITY, f32::min);
            if (p + r * ENTER[2]).distance(at) < door {
                return false;
            }
        }
        let open = !v.doors_open;
        self.bus_doors(slot, open);
        println!(
            "play: player {} {} a bus's folding door",
            self.players[k].id,
            if open { "opened" } else { "shut" }
        );
        true
    }

    /// E at a bus's emergency door (`at` your chest, within `REAR_REACH` of its middle, inside or
    /// out): its latch let go, and it swings open on its spring. Whether there was one.
    pub(crate) fn at_rear_door(&mut self, k: usize, at: Vec3) -> bool {
        let Some(slot) = (0..self.vehs.len()).find(|&s| {
            self.vehs[s].model == "bus"
                && pose(&self.world, self.vehs[s].built.chassis)
                    .is_some_and(|(p, r)| (p + r * REAR_DOOR).distance(at) < REAR_REACH)
        }) else {
            return false;
        };
        let Some(i) = self.vehs[slot]
            .built
            .panels
            .iter()
            .position(|p| p.id == "rear_door" && p.latch.is_some())
        else {
            return false;
        };
        let opened = self.vehs[slot].built.panels[i].unlatch(&mut self.world);
        if opened {
            let at = self.body_at(self.vehs[slot].built.panels[i].body);
            println!(
                "play: player {} opened a bus's emergency door",
                self.players[k].id
            );
            self.event("tear", at, json!({"panel": "rear_door:latch"}));
        }
        opened
    }

    /// For pictures, `PLAY_BUS_BOARD=z;z;...`: the second player to join and those after start
    /// standing in the lot's bus's aisle, that far along it from its middle (m, + its nose), the
    /// last for the rest.
    pub(crate) fn bus_board(&self) -> Option<Vec3> {
        let all = std::env::var("PLAY_BUS_BOARD").ok()?;
        let n = self.players.len().checked_sub(1)?;
        let spots: Vec<f32> = all
            .split(';')
            .filter_map(|v| v.trim().parse().ok())
            .collect();
        let z = *spots.get(n.min(spots.len().checked_sub(1)?))?;
        let slot = self.vehs.iter().position(|v| v.model == "bus")?;
        let (p, r) = pose(&self.world, self.vehs[slot].built.chassis)?;
        Some(p + r * Vec3::new(0.0, 0.2, z))
    }

    /// For pictures (D-111's addition), `PLAY_BUS_TURN=<km/h>`: at `PLAY_BUS_DEMO_AT` s (20
    /// unless set) the lot's bus is set down in the street west of the car lot, 110 m short of
    /// the crossing north of it, facing north, running, and driven as play's `busroll_town`
    /// drives it: up to that speed and held there (the gas or the brake by how far off it is, a
    /// gear up past its shift-up revs and down under its shift-down revs, off the gas for the
    /// tick), and from 11 m short of the crossing's middle the wheel at `PLAY_BUS_TURN_STEER` (1:
    /// D, right) 3 s, then straight.
    pub(crate) fn bus_turn_demo(&mut self) {
        use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
        static TURNED: AtomicU64 = AtomicU64::new(0);
        // (the wheel where this left it: a car nobody drives is driven first each tick as a
        // driver pressing nothing, `engines_before`, which turns its wheel back toward straight)
        static WHEEL: AtomicU32 = AtomicU32::new(0);
        let num = |k: &str, or: f32| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(or)
        };
        let Some(kmh) = std::env::var("PLAY_BUS_TURN")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
        else {
            return;
        };
        let at_tick = (num("PLAY_BUS_DEMO_AT", 20.0) / DT) as u64;
        if self.tick < at_tick || self.city.streets.len() < 3 {
            return;
        }
        let cross = self.city.streets[2];
        if self.tick == at_tick {
            let Some(slot) = self.vehs.iter().position(|v| v.model == "bus") else {
                return;
            };
            let Ok(mut file) = vehicle::load(&self.root.join(vehicle::model_path("bus"))) else {
                return;
            };
            tune(&mut file);
            let group = self.vehs[slot].group;
            self.despawn_vehicle(slot);
            let at = Vec3::new(self.city.streets[1], 0.0, cross - 110.0);
            let at = at.with_y(self.floor_at(at.x, at.z, 3.0));
            let Ok(slot) = self.spawn_vehicle("bus", file, group, at, 0.0, false, None) else {
                return;
            };
            self.bus_doors(slot, false);
            let v = &mut self.vehs[slot];
            v.ign.parked = false;
            v.ign.run = ignition::Run::On;
            TURNED.store(0, Ordering::Relaxed);
            WHEEL.store(0f32.to_bits(), Ordering::Relaxed);
            println!("play: the bus turn demo: the bus to {kmh} km/h, a turn at the crossing");
            return;
        }
        // (settled 2 s first, as the measure's)
        if self.tick < at_tick + 120 {
            return;
        }
        let Some(slot) = self.vehs.iter().position(|v| v.model == "bus") else {
            return;
        };
        let Some((p, r)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        let speed = self
            .world
            .body(self.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).dot(r * Vec3::Z));
        if TURNED.load(Ordering::Relaxed) == 0 && p.z > cross - 11.0 {
            TURNED.store(self.tick, Ordering::Relaxed);
            println!(
                "play: the bus turn demo: the wheel over at {:.1} km/h",
                speed * 3.6
            );
        }
        let turned = TURNED.load(Ordering::Relaxed);
        if turned > 0 && (self.tick - turned) as f32 * DT > 12.0 {
            return;
        }
        if turned > 0 && (self.tick - turned) % 30 == 0 {
            let up = r * Vec3::Y;
            println!(
                "play: the bus turn demo: +{:.1} s, {:.1} km/h, its left {:.1}° up, tilted {:.1}°",
                (self.tick - turned) as f32 * DT,
                speed * 3.6,
                (r * Vec3::X).y.clamp(-1.0, 1.0).asin().to_degrees(),
                up.y.clamp(-1.0, 1.0).acos().to_degrees()
            );
        }
        let steer = if turned > 0 && (self.tick - turned) as f32 * DT < 3.0 {
            num("PLAY_BUS_TURN_STEER", 1.0)
        } else {
            0.0
        };
        // the gear by the road's revs, as a driver shifts (off the gas for the tick)
        let road = self.turned_revs(seats::Car::Jolt(slot), self.vehs[slot].gear);
        let v = &mut self.vehs[slot];
        let top = v.file.gearbox.ratios.len() as i32;
        let [up_at, down_at] = v.file.engine.shift;
        let mut f = ((kmh / 3.6 - speed) * 2.0).clamp(-1.0, 1.0);
        let gear = if v.gear < 1 {
            1
        } else if f > 0.0 && v.gear < top && road > up_at {
            v.gear + 1
        } else if v.gear > 1 && road < down_at {
            v.gear - 1
        } else {
            v.gear
        };
        if gear != v.gear {
            f = 0.0;
            v.gear = gear;
            v.want = gear;
            if let Ride::Car(id) = v.built.vehicle
                && let Ok(mut c) = self.world.vehicle_mut(id)
            {
                let _ = c.set_gear(gear, 1.0);
            }
        }
        let input = Input {
            f,
            s: steer,
            ..Input::default()
        };
        self.vehs[slot].steer = f32::from_bits(WHEEL.load(Ordering::Relaxed));
        let (mut shifted, mut grind) = (None, false);
        self.drive_with(None, slot, input, &mut shifted, &mut grind);
        WHEEL.store(self.vehs[slot].steer.to_bits(), Ordering::Relaxed);
    }

    /// For pictures, `PLAY_BUS_DEMO=<km/h>`: at `PLAY_BUS_DEMO_AT` s (20 unless set) a wall stands
    /// 25 m ahead of the lot's bus, which is brought up to that speed over a second, into it.
    pub(crate) fn bus_demo(&mut self) {
        let Some(kmh) = std::env::var("PLAY_BUS_DEMO")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
        else {
            return;
        };
        let at_s = std::env::var("PLAY_BUS_DEMO_AT")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(20.0);
        let at_tick = (at_s * 60.0) as u64;
        let Some(slot) = self.vehs.iter().position(|v| v.model == "bus") else {
            return;
        };
        let Some((cp, cr)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        let fwd = (cr * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
        if self.tick == at_tick {
            let wall = cp + fwd * (AHEAD_OF_MIDDLE + 25.0) + Vec3::Y * 1.0;
            if let Ok(shape) = Shape::new_box(oxijolt::Vec3::new(3.0, 1.5, 0.5)) {
                if let Ok(body) = self.world.create_body(
                    &shape,
                    &BodySettings::new_static()
                        .position(v3(wall))
                        .rotation(Quat::from_rotation_arc(Vec3::Z, fwd).into()),
                ) {
                    let vis = Vis {
                        kind: "box",
                        dims: [3.0, 1.5, 0.5],
                        at: Vec3::ZERO,
                        rot: Quat::IDENTITY,
                        colour: json!({"p": 9}),
                    };
                    self.add_obj(Some(body), None, vec![vis]);
                }
            }
            println!("play: the bus demo: the bus at {kmh} km/h into a wall 25 m ahead");
        }
        if (at_tick..at_tick + 60).contains(&self.tick) {
            let k = (self.tick - at_tick + 1) as f32 / 60.0;
            let v = fwd * kmh / 3.6 * k;
            let built = &self.vehs[slot].built;
            let bodies: Vec<BodyId> = std::iter::once(built.chassis)
                .chain(
                    built
                        .panels
                        .iter()
                        .filter(|p| p.weld.is_some())
                        .map(|p| p.body),
                )
                .collect();
            for b in bodies {
                if let Ok(mut b) = self.world.body_mut(b) {
                    b.activate();
                    let _ = b.set_linear_velocity(v.into());
                }
            }
        }
    }
}
