//! The muscle car and the track car (D-110; the owner: "dodge challenger (over powered, hard to
//! control)", "ariel atom (light fragile, but fast and excellent control, hiding in a garage
//! somewhere in town)"). Their feel is their files' (`vehicles/muscle.toml`,
//! `vehicles/trackcar.toml`); here is where the town keeps them.
//!
//! - **The muscle car** stands in the car lot in a bay of its own (`city::lot`), made at the
//!   first step with the alleys' walls (D-100), after everything the town and a scene make, so
//!   every body made before it is made as it was. E at its bay's spot brings a fresh one, as at
//!   every bay (D-41).
//! - **The track car** stands in a lock-up garage on a lot's open ground, its door shut, off and
//!   in first with its hand brake on, as a parked car is (D-96). The garage is made at the first
//!   step too, out of the game's own static bodies drawn as a thing (not the town's parts: the
//!   town and its random numbers are as they were), where the ground is open and level beside a
//!   street, its door facing the street, farthest from where players start. Its door is a steel
//!   panel hung by its top edge, swung out and up by a torque-limited motor: E within
//!   `DOOR_REACH` of the doorway opens or shuts it, and a car inside pushes it open as well (the
//!   motor gives at `DOOR_TORQUE`). Rammed hard enough it tears off its hinge (`DOOR_TEARS`). E at
//!   the square painted in the garage's back corner brings a fresh track car, as a bay's spot
//!   does.

use super::*;
use crate::lot::LotCar;
use oxijolt::{ConstraintId, HingeConstraint, HingeConstraintSettings, MotorSettings, MotorState};

/// The car lot's models whose cars are made at the first step (see the module's note): the
/// school bus's too (D-111: made with the lot's other cars, it moved every body made after it
/// along, and D-61's walled-off zombie wandered along its wall and lived).
pub(crate) const LATE: [&str; 2] = ["muscle", "bus"];

/// The muscle car's paint and the track car's frame (hex paints, as the shop's, D-36).
pub(crate) const MUSCLE_PAINT: &str = "#d9541a";
pub(crate) const TRACK_PAINT: &str = "#5cb82a";

/// A model's paint as the town makes it: the police car black and white (D-29), the muscle car
/// orange, the track car's frame green; the others their files' colours.
pub(crate) fn paint_of(model: &str) -> Option<String> {
    match model {
        "police" => Some("copblack".into()),
        "muscle" => Some(MUSCLE_PAINT.into()),
        "trackcar" => Some(TRACK_PAINT.into()),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------- the garage

/// Inside: wide, deep and high (m); its walls' and roof's thickness.
const IN_W: f32 = 4.0;
const IN_D: f32 = 6.6;
const IN_H: f32 = 2.7;
const WALL: f32 = 0.25;
const ROOF: f32 = 0.15;
/// The doorway, and the door in it: its thickness (m) and mass (kg).
const DOOR_W: f32 = 3.0;
const DOOR_H: f32 = 2.3;
const DOOR_THICK: f32 = 0.05;
const DOOR_MASS: f32 = 70.0;
/// How far the door swings out and up open (degrees, its hinge's stop), and the motor that swings
/// it there or back against its other stop: its most torque (N·m; the door's own weight hangs 790
/// N·m on it level) and how fast it turns it (rad/s).
const DOOR_OPEN: f32 = 85.0;
pub(crate) const DOOR_TORQUE: f32 = 1500.0;
const DOOR_SPEED: f32 = 1.2;
/// The hinge tears off when what it carried, averaged over a tenth of a second, passes this (N,
/// or N·m at its stop): a car run into the shut door from outside.
pub(crate) const DOOR_TEARS: f32 = 60_000.0;
const TEAR_TICKS: usize = 6;
/// E within this of the doorway's middle, a metre up (m, from your middle), opens or shuts it.
pub(crate) const DOOR_REACH: f32 = 1.8;
/// Ground before the door, between it and the block's edge (m).
const APRON: f32 = 1.5;
/// The town's sidewalks (`city::generate_with`'s `SW`): the block's edge to the kerb's foot.
const SIDEWALK: f32 = 3.0;
/// Where it may not stand: within this of where players start, or of an alley's middle (m).
const FROM_START: f32 = 40.0;
const FROM_ALLEY: f32 = 30.0;
/// Its collision group (its walls and its door never meet each other); the vehicles' are
/// `1 + slot`.
const GROUP: u32 = 0x7fff_0110;

/// The garage, as made.
pub(crate) struct Garage {
    /// The doorway's middle on the floor, and the way out of it (across the ground).
    pub door_at: Vec3,
    #[cfg_attr(not(test), allow(dead_code))]
    pub out: Vec3,
    /// The bay the track car stands in, and its spot; the slot of the track car it holds.
    pub bay: city::Bay,
    pub car: Option<usize>,
    /// The door and its hinge (gone once torn off).
    pub door: BodyId,
    pub hinge: Option<ConstraintId<HingeConstraint>>,
    pub open: bool,
    /// What the hinge carried, the last few ticks (N).
    pub carried: VecDeque<f32>,
}

impl Garage {
    /// Where E opens the door: the doorway's middle a metre up.
    pub(crate) fn handle(&self) -> Vec3 {
        self.door_at + Vec3::Y * 1.0
    }
    /// For the page (the welcome): the handle and the bay's spot.
    pub(crate) fn json(&self) -> Value {
        let h = self.handle();
        json!({"door": [h.x, h.y, h.z], "spot": self.bay.spot, "name": self.bay.name})
    }
}

/// A box of the garage in its own frame (x across, its left as you look out; y up from the
/// floor; z in from the doorway's outer face): its middle and half sizes.
struct Piece {
    at: Vec3,
    half: Vec3,
    slot: &'static str,
}

fn pieces() -> Vec<Piece> {
    let (w, d) = (IN_W + 2.0 * WALL, IN_D + 2.0 * WALL);
    let side = (IN_W - DOOR_W) / 2.0 + WALL;
    let mut out = vec![
        // the back wall, the two side walls, the front wall's two piers and the lintel
        Piece {
            at: Vec3::new(0.0, IN_H / 2.0, d - WALL / 2.0),
            half: Vec3::new(w / 2.0, IN_H / 2.0, WALL / 2.0),
            slot: "brick",
        },
        Piece {
            at: Vec3::new(DOOR_W / 2.0 + side / 2.0, IN_H / 2.0, WALL / 2.0),
            half: Vec3::new(side / 2.0, IN_H / 2.0, WALL / 2.0),
            slot: "brick",
        },
        Piece {
            at: Vec3::new(-DOOR_W / 2.0 - side / 2.0, IN_H / 2.0, WALL / 2.0),
            half: Vec3::new(side / 2.0, IN_H / 2.0, WALL / 2.0),
            slot: "brick",
        },
        Piece {
            at: Vec3::new(0.0, (DOOR_H + IN_H) / 2.0, WALL / 2.0),
            half: Vec3::new(DOOR_W / 2.0, (IN_H - DOOR_H) / 2.0, WALL / 2.0),
            slot: "brick",
        },
        // the roof, a little over the walls all round
        Piece {
            at: Vec3::new(0.0, IN_H + ROOF / 2.0, d / 2.0),
            half: Vec3::new(w / 2.0 + 0.1, ROOF / 2.0, d / 2.0 + 0.1),
            slot: "roof",
        },
        // the floor's slab, 3 cm over the lot's ground
        Piece {
            at: Vec3::new(0.0, -0.035, d / 2.0),
            half: Vec3::new(IN_W / 2.0, 0.065, IN_D / 2.0 + WALL),
            slot: "concrete",
        },
    ];
    for x in [1.0f32, -1.0] {
        out.push(Piece {
            at: Vec3::new(
                x * (IN_W / 2.0 + WALL / 2.0),
                IN_H / 2.0,
                (d - WALL) / 2.0 + WALL / 2.0,
            ),
            half: Vec3::new(WALL / 2.0, IN_H / 2.0, (d - 2.0 * WALL) / 2.0),
            slot: "brick",
        });
    }
    out
}

/// The garage's frame: its doorway's middle on the floor and the way out (across the ground);
/// its turn takes its own z (in) to `-out`.
fn frame(door_at: Vec3, out: Vec3) -> (Vec3, Quat) {
    let inward = -out.with_y(0.0).normalize();
    (door_at, Quat::from_rotation_y(inward.x.atan2(inward.z)))
}

/// The spot in its back corner (its own frame), on the driver's side of the car as it stands
/// facing out.
fn spot_local() -> Vec3 {
    Vec3::new(-(IN_W / 2.0 - 0.6), 0.03, WALL + IN_D - 0.6)
}

impl Game {
    /// At the first step, after the alleys' walls: the car lot's late bays' cars, and the garage
    /// with the track car in it.
    pub(crate) fn make_fastcars(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(lot) = self.city.lot.clone() {
            for (i, b) in lot.bays.iter().enumerate() {
                if LATE.contains(&b.model) && self.lot.get(i).is_some_and(|c| c.is_none()) {
                    let slot = self.lot_vehicle(b, self.vehs.len())?;
                    self.lot[i] = Some(LotCar::Veh(slot));
                }
            }
        }
        if self.garage.is_none() {
            if let Some((door_at, out)) = self.garage_spot() {
                self.build_garage(door_at, out)?;
            }
        }
        Ok(())
    }

    /// Where the garage goes: its doorway's middle on the floor and the way out, or none. Along
    /// every block's edge, a metre at a time, its front `APRON` in from the edge: the ground
    /// under it level, nothing standing in it (the town, the things that move, the vehicles; not
    /// a zombie), nothing on its way out to the road; not on the car lot's ground, the
    /// hospital's or the auto shop's block, nor near where players start or an alley. The one
    /// farthest from where players start.
    pub(crate) fn garage_spot(&self) -> Option<(Vec3, Vec3)> {
        let c = &self.city;
        if c.streets.len() < 2 {
            return None;
        }
        let st = 2.0 * (c.streets[0] + c.half);
        let spans: Vec<(f32, f32)> = c
            .streets
            .windows(2)
            .map(|w| (w[0] + st / 2.0, w[1] - st / 2.0))
            .collect();
        let spawn = Vec3::from(c.spawn);
        let mut keep_out: Vec<[f32; 4]> = Vec::new();
        if let Some(lot) = &c.lot {
            keep_out.extend(
                lot.ground
                    .iter()
                    .map(|r| [r[0] - 2.0, r[1] - 2.0, r[2] + 2.0, r[3] + 2.0]),
            );
        }
        if let Some(h) = &c.hospital {
            keep_out.extend(h.ground.iter().copied());
        }
        keep_out.push(city::PLACES_BLOCK);
        let alleys: Vec<Vec3> = c.alleys.iter().map(|a| a.middle()).collect();
        let (w, d) = (IN_W + 2.0 * WALL, IN_D + 2.0 * WALL);
        let shape = |hx: f32, hy: f32, hz: f32| Shape::new_box(oxijolt::Vec3::new(hx, hy, hz)).ok();
        let foot = shape(w / 2.0 + 0.4, IN_H / 2.0, d / 2.0 + 0.4)?;
        let lane_len = APRON + SIDEWALK + 2.0;
        let lane = shape(DOOR_W / 2.0 + 0.5, 1.1, lane_len / 2.0)?;
        let open = |s: &Shape, at: Vec3, q: Quat| {
            let hit = oxijolt::CollideShape::new(s, v3(at), q.into());
            self.world
                .collide_shape(&hit, &QueryFilter::new())
                .map(|h| h.iter().all(|x| x.object_layer == vehicle::FLESH))
                .unwrap_or(false)
        };
        let mut best: Option<(f32, Vec3, Vec3)> = None;
        for &(x0, x1) in &spans {
            for &(z0, z1) in &spans {
                // each edge: where it starts, which way it runs, the way out of the block
                let edges = [
                    (Vec3::new(x0, 0.0, z0), Vec3::X, -Vec3::Z, x1 - x0),
                    (Vec3::new(x0, 0.0, z1), Vec3::X, Vec3::Z, x1 - x0),
                    (Vec3::new(x0, 0.0, z0), Vec3::Z, -Vec3::X, z1 - z0),
                    (Vec3::new(x1, 0.0, z0), Vec3::Z, Vec3::X, z1 - z0),
                ];
                for (start, run, out, len) in edges {
                    let mut a = 6.0;
                    while a <= len - 6.0 {
                        let edge = start + run * a;
                        let door = edge - out * APRON;
                        a += 1.0;
                        let mid = door - out * (d / 2.0);
                        let far = spawn.with_y(0.0).distance(door.with_y(0.0));
                        if far < FROM_START
                            || best.is_some_and(|b| far <= b.0)
                            || alleys
                                .iter()
                                .any(|m| m.with_y(0.0).distance(mid) < FROM_ALLEY)
                            || keep_out.iter().any(|r| {
                                let hw = w / 2.0 + 0.5;
                                let hd = d / 2.0 + 0.5;
                                mid.x + hw > r[0]
                                    && mid.x - hw < r[2]
                                    && mid.z + hd > r[1]
                                    && mid.z - hd < r[3]
                            })
                        {
                            continue;
                        }
                        // level: the floor the same under its corners and middle, and low
                        let floor = self.floor_at(door.x, door.z, 6.0);
                        if !(0.05..0.4).contains(&floor) {
                            continue;
                        }
                        let across = run;
                        let level = [-0.5f32, 0.5].iter().all(|&u| {
                            [0.0f32, 0.5, 1.0].iter().all(|&v| {
                                let p = door + across * (u * w) - out * (v * d);
                                (self.floor_at(p.x, p.z, floor + 3.0) - floor).abs() < 0.04
                            })
                        });
                        if !level {
                            continue;
                        }
                        let (_, q) = frame(door, out);
                        if !open(&foot, mid.with_y(floor + 0.35 + IN_H / 2.0), q)
                            || !open(
                                &lane,
                                (door + out * (lane_len / 2.0)).with_y(floor + 1.5),
                                q,
                            )
                        {
                            continue;
                        }
                        best = Some((far, door.with_y(floor), out));
                    }
                }
            }
        }
        best.map(|(_, at, out)| (at, out))
    }

    /// The garage at `door_at` (its doorway's middle on the floor), its door facing `out`, and
    /// the track car in it.
    pub(crate) fn build_garage(
        &mut self,
        door_at: Vec3,
        out: Vec3,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (o, q) = frame(door_at, out);
        let table = oxijolt::GroupFilterTableBuilder::new(1)?.build();
        let group = oxijolt::CollisionGroup::new(&table, GROUP, 0)?;
        let ps = pieces();
        let shapes: Vec<Shape> = ps
            .iter()
            .map(|p| Shape::new_box(p.half.into()))
            .collect::<Result<_, _>>()?;
        let children: Vec<oxijolt::CompoundChild> = ps
            .iter()
            .zip(&shapes)
            .map(|(p, shape)| oxijolt::CompoundChild {
                shape,
                position: p.at.into(),
                rotation: Quat::IDENTITY.into(),
                user_data: 0,
            })
            .collect();
        let walls = self.world.create_body(
            &Shape::new_compound(&children)?,
            &BodySettings::new_static()
                .position(v3(o))
                .rotation(q.into())
                .friction(0.8)
                .collision_group(group.clone()),
        )?;
        let mut vis: Vec<Vis> = ps
            .iter()
            .map(|p| Vis {
                kind: "box",
                dims: p.half.into(),
                at: p.at,
                rot: Quat::IDENTITY,
                colour: json!({"s": p.slot}),
            })
            .collect();
        // the square painted in its back corner, where E brings a fresh track car
        vis.push(Vis {
            kind: "box",
            dims: [0.45, 0.004, 0.45],
            at: spot_local(),
            rot: Quat::IDENTITY,
            colour: json!({"s": "hazard"}),
        });
        let id = self.add_obj(Some(walls), None, vis);
        self.objs[id].mat = "wood";
        // the door, hung by its top edge across the doorway's outer face
        let half = Vec3::new(DOOR_W / 2.0 - 0.03, DOOR_H / 2.0 - 0.03, DOOR_THICK / 2.0);
        let door_mid = o + q * Vec3::new(0.0, DOOR_H / 2.0, DOOR_THICK / 2.0 + 0.01);
        let door = self.world.create_body(
            &Shape::new_box(half.into())?,
            &BodySettings::new_dynamic()
                .position(v3(door_mid))
                .rotation(q.into())
                .mass(DOOR_MASS)
                .friction(0.5)
                .collision_group(group),
        )?;
        let id = self.add_obj(
            Some(door),
            None,
            vec![Vis {
                kind: "box",
                dims: half.into(),
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"s": "cladding"}),
            }],
        );
        self.objs[id].mat = "metal";
        let axis = q * Vec3::X;
        let hinge_at = o + q * Vec3::new(0.0, DOOR_H, 0.0);
        let hinge = self.world.create_constraint(
            walls,
            door,
            &HingeConstraintSettings::new(v3(hinge_at), axis.into(), (q * Vec3::Z).into())
                .limits(0.0, DOOR_OPEN.to_radians()),
        )?;
        if let Ok(mut h) = self.world.constraint_mut(hinge) {
            let _ = h.set_motor_settings(
                MotorSettings::default().torque_limits(-DOOR_TORQUE, DOOR_TORQUE),
            );
            let _ = h.set_target_angular_velocity(-DOOR_SPEED);
            h.set_motor_state(MotorState::Velocity);
        }
        // the track car, nose to the door, in the middle of the floor
        let inward = q * Vec3::Z;
        let car_at = o + inward * (WALL + IN_D / 2.0 + 0.2);
        let spot = o + q * spot_local();
        let bay = city::Bay {
            model: "trackcar",
            name: "track car",
            at: [car_at.x, car_at.y, car_at.z],
            heading: out.x.atan2(out.z).to_degrees(),
            spot: [spot.x, o.y + 0.03, spot.z],
        };
        let slot = self.lot_vehicle(&bay, self.vehs.len())?;
        println!(
            "play: the garage at ({:.1}, {:.1}), its door facing ({:.0}, {:.0}); the track car in slot {slot}",
            door_at.x, door_at.z, out.x, out.z
        );
        self.garage = Some(Garage {
            door_at,
            out,
            bay,
            car: Some(slot),
            door,
            hinge: Some(hinge),
            open: false,
            carried: VecDeque::new(),
        });
        Ok(())
    }

    /// E at the garage: at its spot a fresh track car, at its doorway the door opened or shut.
    /// Whether `at` (the player's middle) was at either.
    pub(crate) fn at_garage(&mut self, k: usize, at: Vec3) -> bool {
        let Some(g) = self.garage.as_ref() else {
            return false;
        };
        let id = self.players[k].id;
        if (Vec3::from(g.bay.spot) - at).with_y(0.0).length() < lot::SPOT_REACH {
            match self.fresh_garage() {
                Ok(name) => {
                    println!("play: player {id} took a fresh {name} in the garage");
                    self.tell(id, &format!("A fresh {name} in the garage."));
                }
                Err(why) if !why.is_empty() => self.tell(id, &why),
                Err(_) => {}
            }
            return true;
        }
        if g.hinge.is_none() || g.handle().distance(at) >= DOOR_REACH {
            return false;
        }
        let open = !g.open;
        self.set_garage_door(open);
        println!(
            "play: player {id} {} the garage door",
            if open { "opened" } else { "shut" }
        );
        true
    }

    /// The garage door's motor swings it open (out and up) or shut.
    pub(crate) fn set_garage_door(&mut self, open: bool) {
        let Some(g) = self.garage.as_mut() else {
            return;
        };
        let Some(h) = g.hinge else {
            return;
        };
        g.open = open;
        let door = g.door;
        if let Ok(mut c) = self.world.constraint_mut(h) {
            let _ = c.set_target_angular_velocity(if open { DOOR_SPEED } else { -DOOR_SPEED });
        }
        if let Ok(mut b) = self.world.body_mut(door) {
            b.activate();
        }
        let at = self.garage.as_ref().map_or(Vec3::ZERO, |g| g.handle());
        self.event("garage", at, json!({"open": open}));
    }

    /// How far the garage door stands open (degrees), none without one.
    #[cfg(test)]
    pub(crate) fn garage_door_angle(&self) -> Option<f32> {
        let h = self.garage.as_ref()?.hinge?;
        self.world
            .constraint(h)
            .ok()
            .map(|c| c.current_angle().to_degrees())
    }

    /// Each tick: the door's hinge tears off past `DOOR_TEARS`, what it carried averaged over
    /// `TEAR_TICKS`.
    pub(crate) fn tend_garage(&mut self) {
        let Some(g) = self.garage.as_mut() else {
            return;
        };
        let Some(h) = g.hinge else {
            return;
        };
        let Ok(c) = self.world.constraint(h) else {
            return;
        };
        let force = Vec3::from(c.total_lambda_position()).length() / DT;
        let stop = c.total_lambda_rotation_limits().abs() / DT;
        g.carried.push_back(force.max(stop));
        if g.carried.len() > TEAR_TICKS {
            g.carried.pop_front();
        }
        let mean = g.carried.iter().sum::<f32>() / g.carried.len() as f32;
        if g.carried.len() == TEAR_TICKS && mean > DOOR_TEARS {
            let at = g.handle();
            g.hinge = None;
            let _ = self.world.remove_constraint(h);
            println!(
                "play: the garage door torn off its hinge ({:.0} kN)",
                mean / 1000.0
            );
            self.event("crash", at, json!({"v": 12.0}));
        }
    }

    /// A fresh track car in the garage's bay, the one there taken away wherever it is: its name,
    /// or why not (someone is in it; something else stands in the bay).
    pub(crate) fn fresh_garage(&mut self) -> Result<String, String> {
        let Some(g) = self.garage.as_ref() else {
            return Err(String::new());
        };
        let (bay, own) = (g.bay.clone(), g.car);
        if let Some(s) = own {
            if self
                .players
                .iter()
                .any(|p| p.mode == Mode::Drive { veh: s })
            {
                return Err(format!(
                    "Someone's in the {}: wait for them to get out.",
                    bay.name
                ));
            }
        }
        let here = Vec3::from(bay.at);
        let in_bay = |p: Vec3| (p - here).with_y(0.0).length() < 2.5;
        let other = (0..self.vehs.len()).any(|s| {
            own != Some(s)
                && self.vehs[s].objs.iter().any(|&o| self.objs[o].alive)
                && pose(&self.world, self.vehs[s].built.chassis).is_some_and(|(p, _)| in_bay(p))
        }) || (0..self.beams.len()).any(|c| in_bay(self.beams[c].body.frame().0));
        if other {
            return Err("Something else is in the garage: move it out first.".into());
        }
        let slot = match own {
            Some(s) => {
                self.despawn_vehicle(s);
                self.repairing.remove(&s);
                s
            }
            None => self.vehs.len(),
        };
        match self.lot_vehicle(&bay, slot) {
            Ok(s) => {
                if let Some(g) = self.garage.as_mut() {
                    g.car = Some(s);
                }
            }
            Err(e) => {
                eprintln!("play: a fresh track car: {e}");
                return Err(String::new());
            }
        }
        self.event(
            "repaired",
            here + Vec3::Y * 0.8,
            json!({"veh": null, "garage": true}),
        );
        Ok(bay.name.to_string())
    }
}

// ------------------------------------------------------------------------ the track car's tubes

/// The tubes of the track car's frame drawn on the piece each belongs to (`part`, its middle
/// `centre` against the chassis's): from, to (in the car's frame), as round steel in its paint.
/// Its tail lamps, and the muscle car's band of them across its tail.
pub(crate) fn dress(model: &str, part: &str, centre: Vec3, veh: usize) -> Option<Vec<Vis>> {
    let tube = |a: [f32; 3], b: [f32; 3], r: f32| {
        let (a, b) = (Vec3::from(a), Vec3::from(b));
        let d = b - a;
        Vis {
            kind: "cyl",
            dims: [d.length() / 2.0, r, 0.0],
            at: (a + b) / 2.0 - centre,
            rot: Quat::from_rotation_arc(Vec3::Y, d.normalize()),
            colour: json!({"hex": TRACK_PAINT}),
        }
    };
    let lamp = |at: [f32; 3], half: [f32; 3], kind: &str| Vis {
        kind: "box",
        dims: half,
        at: Vec3::from(at) - centre,
        rot: Quat::IDENTITY,
        colour: json!({"lamp": kind, "veh": veh}),
    };
    let both = |f: &dyn Fn(f32) -> Vec<Vis>| -> Vec<Vis> {
        [1.0f32, -1.0].iter().flat_map(|&s| f(s)).collect()
    };
    const R: f32 = 0.022;
    Some(match (model, part) {
        ("muscle", "tail") => vec![
            lamp([0.48, 0.17, -2.355], [0.34, 0.05, 0.01], "tail"),
            lamp([-0.48, 0.17, -2.355], [0.34, 0.05, 0.01], "tail"),
        ],
        ("trackcar", "tail") => vec![
            lamp([0.2, 0.12, -1.685], [0.06, 0.035, 0.01], "tail"),
            lamp([-0.2, 0.12, -1.685], [0.06, 0.035, 0.01], "tail"),
        ],
        // the cage on the floor pan: the scuttle's posts and its braces to the front, the side
        // triangles down to the floor's edges
        ("trackcar", "chassis") => both(&|s| {
            vec![
                tube([s * 0.43, 0.07, 0.55], [s * 0.45, 0.5, 0.55], R),
                tube([s * 0.43, 0.07, 1.1], [s * 0.45, 0.32, 0.555], R),
                tube([s * 0.45, 0.5, 0.55], [s * 0.3, 0.1, 1.17], R),
                tube([s * 0.45, 0.32, -0.495], [s * 0.43, 0.07, -0.95], R),
                tube([s * 0.43, 0.07, 1.2], [s * 0.43, 0.07, -1.2], R),
            ]
        }),
        // the roll hoop's posts, and its braces back to the frame's back end
        ("trackcar", "hoop") => both(&|s| {
            vec![
                tube([s * 0.45, 0.07, -0.48], [s * 0.45, 0.95, -0.48], 0.026),
                tube([s * 0.42, 0.95, -0.48], [s * 0.3, 0.2, -1.17], R),
            ]
        }),
        // the front box of tubes and the front wishbones out to the wheels
        ("trackcar", "frame_front") => {
            let mut v = both(&|s| {
                vec![
                    tube([s * 0.3, 0.03, 1.2], [s * 0.26, 0.38, 1.24], R),
                    tube([s * 0.3, 0.03, 1.47], [s * 0.24, 0.3, 1.45], R),
                    tube([s * 0.26, 0.38, 1.24], [s * 0.24, 0.3, 1.45], R),
                    tube([s * 0.3, 0.0, 1.24], [s * 0.66, 0.06, 1.175], 0.016),
                    tube([s * 0.3, 0.0, 1.42], [s * 0.66, 0.06, 1.175], 0.016),
                    tube([s * 0.26, 0.3, 1.26], [s * 0.66, 0.2, 1.175], 0.016),
                ]
            });
            v.push(tube([0.26, 0.38, 1.24], [-0.26, 0.38, 1.24], R));
            v
        }
        // the back box, the rear wishbones, the rear wing's struts
        ("trackcar", "frame_rear") => {
            let mut v = both(&|s| {
                vec![
                    tube([s * 0.3, 0.03, -1.2], [s * 0.3, 0.45, -1.24], R),
                    tube([s * 0.3, 0.03, -1.64], [s * 0.28, 0.4, -1.6], R),
                    tube([s * 0.3, 0.45, -1.24], [s * 0.28, 0.4, -1.6], R),
                    tube([s * 0.3, 0.0, -1.24], [s * 0.66, 0.06, -1.175], 0.016),
                    tube([s * 0.3, 0.0, -1.5], [s * 0.66, 0.06, -1.175], 0.016),
                    tube([s * 0.3, 0.3, -1.26], [s * 0.66, 0.2, -1.175], 0.016),
                    tube([s * 0.35, 0.42, -1.6], [s * 0.35, 0.65, -1.62], 0.015),
                ]
            });
            v.push(tube([0.3, 0.45, -1.24], [-0.3, 0.45, -1.24], R));
            v
        }
        _ => return None,
    })
}

impl Game {
    /// For pictures, `PLAY_CAR_DEMO=<model>:<km/h>`: ten seconds in (`PLAY_CAR_DEMO_AT`), a wall
    /// stands 9 m ahead of the first of that model, its hand brake let off (the garage's door
    /// opened first, for the track car), and it is brought up to that speed over a third of a
    /// second, into it.
    pub(crate) fn car_demo(&mut self) {
        let Some((model, kmh)) = std::env::var("PLAY_CAR_DEMO").ok().and_then(|v| {
            let (m, k) = v.split_once(':')?;
            Some((m.to_string(), k.parse::<f32>().ok()?))
        }) else {
            return;
        };
        let Some(slot) = self.vehs.iter().position(|v| v.model == model) else {
            return;
        };
        let at_s = std::env::var("PLAY_CAR_DEMO_AT")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(10.0);
        let at_tick = (at_s * 60.0) as u64;
        if self.tick + 120 == at_tick && model == "trackcar" {
            self.set_garage_door(true);
        }
        let Some((cp, cr)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        let fwd = (cr * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
        if self.tick == at_tick {
            let wall = cp + fwd * 9.0 + Vec3::Y * 1.0;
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
                        colour: json!({"s": "concrete"}),
                    };
                    self.add_obj(Some(body), None, vec![vis]);
                }
            }
            println!("play: the car demo: the {model} at {kmh} km/h into a wall 9 m ahead");
        }
        if (at_tick..at_tick + 20).contains(&self.tick) {
            let k = (self.tick - at_tick + 1) as f32 / 20.0;
            let v = fwd * kmh / 3.6 * k;
            let built = &mut self.vehs[slot].built;
            built.set_input(&mut self.world, DriverInput::default());
            let bodies: Vec<BodyId> = std::iter::once(built.chassis)
                .chain(built.panels.iter().map(|p| p.body))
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
