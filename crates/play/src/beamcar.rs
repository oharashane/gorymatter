//! The v3 jeep in the game (D-39): a car of points and beams (`gmat::beam`), stepped by its own
//! solver before Jolt's step each tick, drawn on the page as one mesh whose points go with each
//! snapshot (as a sheet's do, D-32), its wheels and the seat the camera rides posed by hand.

use glam::{Quat, Vec3};
use gmat::beam::{self, BeamBody, Controls};
use gmat::vehicle;
use oxijolt::{BodySettings, Shape};
use serde_json::{Value, json};

use crate::{DT, Game, Input, Mode, REACH, STEER_FADE, STEER_TIME, Vis, pose, v3};

/// Where the seat's anchor (the camera's, and your hips') stands above the left seat's point:
/// as the jeep's seat body stands, its middle 0.35 m over the cushion.
const ANCHOR: Vec3 = Vec3::new(0.0, 0.25, 0.0);

pub(crate) struct BeamCar {
    pub body: BeamBody,
    pub model: &'static str,
    /// Its mesh, its wheels and the seat's anchor (objects).
    pub obj: usize,
    pub wheels: Vec<usize>,
    pub seat: usize,
    pub driver: Option<u32>,
    pub steer: f32,
}

fn colour_of(name: &str) -> Value {
    match name {
        "glass" => json!({"p": vehicle::colour("glass"), "glass": true}),
        n => json!({"p": vehicle::colour(n)}),
    }
}

impl Game {
    /// The v3 jeep, parked beside the v2.
    pub(crate) fn make_beams(&mut self) {
        let Some(slot) = self.vehs.iter().position(|v| v.model == "jeep2") else {
            return;
        };
        let Some((p, r)) = pose(&self.world, self.vehs[slot].built.chassis) else {
            return;
        };
        let fwd = (r * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
        let side = Vec3::Y.cross(fwd);
        let at = p + side * 3.4;
        let floor = self.floor_at(at.x, at.z, at.y + 1.5);
        let heading = fwd.x.atan2(fwd.z);
        self.spawn_beam("jeep3", at.with_y(floor + 0.02), heading);
    }

    pub(crate) fn spawn_beam(&mut self, model: &'static str, at: Vec3, heading: f32) -> usize {
        let body = beam::jeep3(at, heading);
        let pts: Vec<f32> = body
            .shape
            .iter()
            .flat_map(|p| [p.x, p.y, p.z])
            .map(|x| (x * 1000.0).round() / 1000.0)
            .collect();
        // one drawn part for each colour: its triangles, over the points they share
        let mut parts = Vec::new();
        for (c, name) in body.colours.iter().enumerate() {
            let idx: Vec<u32> = body
                .faces
                .iter()
                .filter(|f| f.colour as usize == c)
                .flat_map(|f| f.n)
                .collect();
            let rods: Vec<Value> = body
                .rods
                .iter()
                .filter(|r| r.colour as usize == c)
                .map(|r| json!([r.a, r.b, r.r]))
                .collect();
            if !idx.is_empty() {
                let mut colour = colour_of(name);
                colour["pts"] = json!(pts);
                colour["idx"] = json!(idx);
                parts.push(Vis {
                    kind: "beam",
                    dims: [body.nodes.len() as f32, 0.0, 0.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                });
            }
            if !rods.is_empty() {
                let mut colour = colour_of(name);
                colour["pts"] = json!(pts);
                colour["rods"] = json!(rods);
                parts.push(Vis {
                    kind: "rods",
                    dims: [body.nodes.len() as f32, 0.0, 0.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                });
            }
        }
        let car = self.beams.len();
        let obj = self.add_obj(None, None, parts);
        self.objs[obj].mesh = Some(car);
        self.objs[obj].fixed = Some(body.frame());
        let wheels = (0..body.wheels.len())
            .map(|i| {
                let w = &body.wheels[i];
                let id = self.add_obj(
                    None,
                    None,
                    vec![Vis {
                        kind: "cyl",
                        dims: [w.width / 2.0, w.radius, 0.0],
                        at: Vec3::ZERO,
                        rot: Quat::IDENTITY,
                        colour: json!({"p": 6}),
                    }],
                );
                self.objs[id].fixed = Some(body.wheel_pose(i));
                id
            })
            .collect();
        let seat = self.add_obj(
            None,
            None,
            vec![Vis {
                kind: "box",
                dims: [0.2, 0.35, 0.15],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"p": 11, "hidden": true}),
            }],
        );
        self.beams.push(BeamCar {
            body,
            model,
            obj,
            wheels,
            seat,
            driver: None,
            steer: 0.0,
        });
        self.pose_beam(car);
        car
    }

    fn seat_pose(&self, car: usize) -> (Vec3, Quat) {
        let b = &self.beams[car].body;
        let (_, r) = b.frame();
        (b.at("seatl") + r * ANCHOR, r)
    }

    fn pose_beam(&mut self, car: usize) {
        let frame = self.beams[car].body.frame();
        let obj = self.beams[car].obj;
        self.objs[obj].fixed = Some(frame);
        for i in 0..self.beams[car].wheels.len() {
            let w = self.beams[car].wheels[i];
            self.objs[w].fixed = Some(self.beams[car].body.wheel_pose(i));
        }
        let seat = self.beams[car].seat;
        self.objs[seat].fixed = Some(self.seat_pose(car));
    }

    /// Each beam car's tick, before Jolt's: parked ones with their brakes on.
    pub(crate) fn step_beams(&mut self) {
        for car in 0..self.beams.len() {
            if self.beams[car].driver.is_none() {
                self.beams[car].body.set_controls(Controls {
                    brake: 1.0,
                    hand: 1.0,
                    ..Default::default()
                });
            }
            self.beams[car].body.step(&mut self.world, DT);
            self.pose_beam(car);
        }
    }

    /// The nearest free beam car within reach of `at`, and how far.
    pub(crate) fn near_beam(&self, at: Vec3) -> Option<(usize, f32)> {
        (0..self.beams.len())
            .filter(|&c| self.beams[c].driver.is_none())
            .map(|c| (c, self.beams[c].body.frame().0.distance(at)))
            .filter(|(_, d)| *d < REACH)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    pub(crate) fn enter_beam(&mut self, k: usize, car: usize) {
        if let Some(c) = self.players[k].character.take() {
            let _ = self.world.remove_character(c);
        }
        let id = self.players[k].id;
        self.beams[car].driver = Some(id);
        self.beams[car].steer = 0.0;
        self.players[k].held = None;
        self.players[k].eye = Some(self.beams[car].seat);
        self.players[k].mode = Mode::Beam { car };
    }

    /// Out on your feet beside it, on its left.
    pub(crate) fn exit_beam(&mut self, k: usize) {
        let Mode::Beam { car } = self.players[k].mode else {
            return;
        };
        let (p, r) = self.beams[car].body.frame();
        let b = p + r * Vec3::new(1.5, 0.0, 0.0);
        let feet = b.with_y(self.floor_at(b.x, b.z, b.y + 1.5) + 0.2);
        self.beams[car].driver = None;
        self.players[k].character = self.make_character(feet);
        self.players[k].vel = Vec3::ZERO;
        self.players[k].mode = Mode::Walk;
        self.players[k].eye = None;
    }

    /// The driver's keys to its throttle, brakes and wheel: the throttle held against the way
    /// it moves brakes, held back stopped it reverses; the wheel turns over `STEER_TIME`, less
    /// the faster it goes, as the other cars' do (D-22).
    pub(crate) fn drive_beam(&mut self, k: usize, car: usize) {
        let input: Input = self.players[k].input;
        let c = &mut self.beams[car];
        let speed = c.body.forward_speed();
        let f = input.f.clamp(-1.0, 1.0);
        let (throttle, brake) = if (f < 0.0 && speed > 1.0) || (f > 0.0 && speed < -1.0) {
            (0.0, f.abs())
        } else {
            (f.abs(), 0.0)
        };
        let reverse = if speed.abs() < 0.8 {
            f < 0.0
        } else {
            c.body.gear < 0
        };
        let target = input.s.clamp(-1.0, 1.0) / (1.0 + speed.abs() / STEER_FADE);
        let most = DT / STEER_TIME;
        c.steer += (target - c.steer).clamp(-most, most);
        c.body.set_controls(Controls {
            throttle,
            brake,
            hand: if input.hb { 1.0 } else { 0.0 },
            // (the page's right is the beam car's left negative)
            steer: -c.steer,
            reverse,
        });
    }

    /// For the snapshot: the speed, engine and wheel of the beam car player `k` drives.
    pub(crate) fn beam_dials(&self, car: usize) -> (f32, f32, i32, f32) {
        let c = &self.beams[car];
        (
            c.body.velocity().length() * 3.6,
            c.body.rpm,
            c.body.gear,
            c.steer,
        )
    }

    /// The seated pose of a beam car's driver: hips on its seat.
    pub(crate) fn beam_seat(&self, car: usize) -> (Vec3, Quat) {
        self.seat_pose(car)
    }

    /// For pictures, `PLAY_BEAM_DEMO=<km/h>`: ten seconds in (`PLAY_BEAM_DEMO_AT`), a wall
    /// stands 9 m ahead of the v3 jeep and it is sent into it at that speed.
    pub(crate) fn beam_demo(&mut self) {
        let Some(kmh) = std::env::var("PLAY_BEAM_DEMO")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
        else {
            return;
        };
        let at = std::env::var("PLAY_BEAM_DEMO_AT")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(10.0);
        if self.beams.is_empty() || self.tick != (at * 60.0) as u64 {
            return;
        }
        let (p, r) = self.beams[0].body.frame();
        let fwd = (r * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
        let wall = p + fwd * 9.0 + Vec3::Y * 0.9;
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
                    colour: json!({"p": 1}),
                };
                self.add_obj(Some(body), None, vec![vis]);
            }
        }
        let v = fwd * kmh / 3.6;
        let b = &mut self.beams[0].body;
        for n in &mut b.nodes {
            n.v += v;
        }
        for w in &mut b.wheels {
            w.spin = kmh / 3.6 / w.radius;
        }
        println!("play: the beam demo: the v3 jeep at {kmh} km/h into a wall 9 m ahead");
    }
}
