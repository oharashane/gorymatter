//! The works yard's machines (D-142; the owner, 2026-11-10: "real industrial stuff that does real
//! physics things / real construction equipment, steamrollers tractors cranes bulldozer"). Their
//! bodies are vehicle files (`vehicles/dozer.toml`, ...): Jolt's vehicles with panels, and their
//! tools panels on powered hinges (`gmat::powered`, D-133), so what they move they move by contact
//! and force alone (D-03).
//!
//! - **The levers** are held keys, as a machine's hydraulic valves are held open: Z lowers and X
//!   raises (the bulldozer's blade). Held, the tool moves at its hinge's speed toward that way's
//!   stop; let go, it holds the angle it has reached, with no more than its motor's torque. Neither
//!   key is taken in a vehicle, nor on foot by anything held (`Input::work`, the page's
//!   `workKeys`).
//! - **The bulldozer** (`dozer`) is a tracked vehicle (`kind = "tracked"`): it steers by its
//!   tracks' speeds against each other, and with the steering held over in gear at a crawl its
//!   driver gives it the throttle to turn on the spot (`PIVOT_GAS`).
//!
//! - **The steamroller** (`roller`) has no lever: it rolls. Its drum and tyres stand on what they
//!   roll over (`[wheels] over_panels`, D-132), so a car's body bears their weight and tears as any
//!   panel does past its rating, and flesh under them is crushed by the tyre's rule (`roadkill`).
//!
//! Their home is the works yard on the south outskirts, west of the street that runs south from the
//! town's west side to the highway (`city::HomeKind::Works`): each is made at the first step after everything else
//! (`make_works`, after the lap boards), so every body made before it is made as it was, and comes
//! home as the plow does (`comeback::Kind::Car`). `PLAY_NO_WORKS=1` leaves them out.

use super::*;

/// The bulldozer's model, and the steamroller's.
pub(crate) const DOZER: &str = "dozer";
pub(crate) const ROLLER: &str = "roller";
/// The machines, as their files and the game call them.
pub(crate) const MODELS: [&str; 2] = [DOZER, ROLLER];
/// Their paint: a works yellow on what their files paint (a hex paint, as the shop's, D-36).
pub(crate) const PAINT: &str = "#e2a41c";

/// The levers' keys, as the page sends them held (`Input::work`): Z, X.
pub(crate) const KEY_LOWER: u32 = 1;
pub(crate) const KEY_RAISE: u32 = 2;

/// A tracked machine stopped in gear (slower than this, m/s) with its steering held over past
/// `PIVOT_FROM` is given this share of the throttle for each share of the steering: its driver
/// turning it on the spot, as a crawler's does with its levers and the throttle.
pub(crate) const PIVOT_BELOW: f32 = 0.6;
pub(crate) const PIVOT_FROM: f32 = 0.1;
pub(crate) const PIVOT_GAS: f32 = 0.8;

/// A lever: the panel whose powered hinge it drives, and the keys that move it toward its hinge's
/// near stop (`less`) and its far one (`more`).
pub(crate) struct Lever {
    pub(crate) panel: &'static str,
    pub(crate) less: u32,
    pub(crate) more: u32,
}

/// A machine's levers.
pub(crate) fn levers(model: &str) -> &'static [Lever] {
    match model {
        // (the blade's hinge's far stop is up)
        DOZER => &[Lever {
            panel: "blade",
            less: KEY_LOWER,
            more: KEY_RAISE,
        }],
        _ => &[],
    }
}

/// Whether `model` is one of the works yard's machines.
pub(crate) fn is_machine(model: &str) -> bool {
    MODELS.contains(&model)
}

/// The yard's loading ramp: its width, its slope's length and its top's height and length (m),
/// and where its foot's middle stands and which way it rises (degrees, 0 along +Z).
pub(crate) const RAMP: [f32; 4] = [3.2, 6.0, 1.2, 3.0];
pub(crate) const RAMP_AT: ([f32; 2], f32) = ([-159.0, -230.0], 90.0);

impl Game {
    /// The works yard's machines at their homes (D-142), and its loading ramp, at the first step
    /// after everything else. `PLAY_NO_WORKS=1` leaves them out, for a scene whose dice they turn.
    pub(crate) fn make_works(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("PLAY_NO_WORKS").is_some() || self.city.outskirts.is_none() {
            return Ok(());
        }
        for i in 0..self.city.homes.len() {
            if self.city.homes[i].kind == city::HomeKind::Works {
                self.make_home_car(i)?;
            }
        }
        let ([x, z], heading) = RAMP_AT;
        self.make_ramp(Vec3::new(x, 0.0, z), heading)?;
        // (and its lamps' masts, D-142's addition: their lights are the town's, `city::WORKS_LAMPS`)
        for [x, z] in city::WORKS_LAMPS {
            self.make_mast(Vec3::new(x, 0.0, z))?;
        }
        Ok(())
    }

    /// A lamp's mast at `at` (its foot on the ground under it): a steel pole to the lamp's head,
    /// a static body, and its head's housing over the lens the town draws lit (`city::WORKS_LAMPS`).
    pub(crate) fn make_mast(&mut self, at: Vec3) -> Result<BodyId, Box<dyn std::error::Error>> {
        let up = city::WORKS_LAMP_UP;
        let floor = self.floor_at(at.x, at.z, at.y + 1.5);
        let base = at.with_y(floor);
        let body = self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::new(0.12, up / 2.0, 0.12))?,
            &BodySettings::new_static()
                .position(RVec3::new(base.x, base.y + up / 2.0, base.z))
                .friction(0.6),
        )?;
        let steel = json!({"p": 9});
        let parts = vec![
            Vis {
                kind: "box",
                dims: [0.12, up / 2.0, 0.12],
                at: Vec3::new(0.0, up / 2.0, 0.0),
                rot: Quat::IDENTITY,
                colour: steel.clone(),
            },
            Vis {
                kind: "box",
                dims: [0.4, 0.1, 0.25],
                at: Vec3::new(0.0, up + 0.1, 0.0),
                rot: Quat::IDENTITY,
                colour: steel,
            },
        ];
        let id = self.add_obj(None, None, parts);
        self.objs[id].fixed = Some((base, Quat::IDENTITY));
        self.objs[id].mat = "metal";
        Ok(body)
    }

    /// A loading ramp of packed earth with its foot's middle at `at` (on the ground under it),
    /// rising along `heading` (degrees) to a flat top that ends in a sheer face (`RAMP`): one
    /// static body, drawn as its slope and its top.
    pub(crate) fn make_ramp(
        &mut self,
        at: Vec3,
        heading: f32,
    ) -> Result<BodyId, Box<dyn std::error::Error>> {
        let [w, slope, high, top] = RAMP;
        let floor = self.floor_at(at.x, at.z, at.y + 1.5);
        let hx = w / 2.0;
        let side = [
            [0.0, 0.0],
            [slope, high],
            [slope + top, high],
            [slope + top, 0.0],
        ];
        let points: Vec<oxijolt::Vec3> = side
            .iter()
            .flat_map(|&[z, y]| [Vec3::new(hx, y, z), Vec3::new(-hx, y, z)])
            .map(Into::into)
            .collect();
        let turn = Quat::from_rotation_y(heading.to_radians());
        let base = at.with_y(floor);
        let body = self.world.create_body(
            &Shape::new_convex_hull(&points)?,
            &BodySettings::new_static()
                .position(RVec3::new(base.x, base.y, base.z))
                .rotation(turn.into())
                .friction(0.8),
        )?;
        // (drawn as a thick plate along its slope whose underside is in the ground, and its top)
        let a = (high / slope).atan();
        let length = (slope * slope + high * high).sqrt();
        let thick = high * 1.1;
        let earth = json!({"hex": "#7a6448"});
        let parts = vec![
            Vis {
                kind: "box",
                dims: [hx, thick / 2.0, length / 2.0],
                at: Vec3::new(0.0, high / 2.0, slope / 2.0)
                    + Quat::from_rotation_x(-a) * Vec3::new(0.0, -thick / 2.0, 0.0),
                rot: Quat::from_rotation_x(-a),
                colour: earth.clone(),
            },
            Vis {
                kind: "box",
                dims: [hx, high / 2.0, top / 2.0],
                at: Vec3::new(0.0, high / 2.0, slope + top / 2.0),
                rot: Quat::IDENTITY,
                colour: earth,
            },
        ];
        let id = self.add_obj(None, None, parts);
        self.objs[id].fixed = Some((base, turn));
        self.objs[id].mat = "concrete";
        Ok(body)
    }

    /// Lever `n` of machine `slot` held toward its far stop (`dir` 1), its near one (−1), or let go
    /// (0): held, its hinge is asked for that stop and turns toward it at its motor's speed; let
    /// go, it is asked to hold the angle it stands at.
    pub(crate) fn work_lever(&mut self, slot: usize, n: usize, dir: i32) {
        let model = self.vehs[slot].model;
        let Some(lever) = levers(model).get(n) else {
            return;
        };
        let stops = self.vehs[slot]
            .file
            .panels
            .iter()
            .find(|p| p.id == lever.panel)
            .and_then(|p| p.hinge.as_ref())
            .map(|h| [h.limits[0].to_radians(), h.limits[1].to_radians()]);
        let world = &self.world;
        let Some(stops) = stops else {
            return;
        };
        let Some(hinge) = self.vehs[slot].built.powered(lever.panel) else {
            return;
        };
        let Some(angle) = hinge.angle(world) else {
            return;
        };
        let want = match dir {
            d if d > 0 => stops[1],
            d if d < 0 => stops[0],
            _ => angle.clamp(stops[0], stops[1]),
        };
        if hinge.target() != Some(want) {
            hinge.aim(want);
            self.wake_vehicle(slot);
        }
    }

    /// Each tick a machine is driven: its levers by the keys held (`Input::work`). A lever whose
    /// keys were held last tick and are let go holds where it is.
    pub(crate) fn work_keys(&mut self, k: usize, slot: usize) {
        let model = self.vehs[slot].model;
        if !is_machine(model) {
            return;
        }
        let held = self.players[k].input.work;
        let was = self.players[k].work_was;
        self.players[k].work_was = held;
        for (n, lever) in levers(model).iter().enumerate() {
            let dir = |keys: u32| (keys & lever.more != 0) as i32 - (keys & lever.less != 0) as i32;
            let (now, before) = (dir(held), dir(was));
            if now != before {
                self.work_lever(slot, n, now);
            }
        }
    }

    /// The angle lever `panel`'s hinge stands at on machine `slot` (degrees), while it hangs on it.
    pub(crate) fn tool_angle(&mut self, slot: usize, panel: &str) -> Option<f32> {
        let world = &self.world;
        self.vehs[slot]
            .built
            .powered(panel)
            .and_then(|h| h.angle(world))
            .map(f32::to_degrees)
    }
}

/// What a machine is drawn with that its physics does not have (`dress`): the bulldozer's exhaust
/// stack through its hood and its tracks' sprockets and idlers on the tracks' guards; each one's
/// tail lamps, on the bulldozer's tank and the steamroller's counterweight.
pub(crate) fn dress(model: &str, part: &str, centre: Vec3, veh: usize) -> Option<Vec<Vis>> {
    if !is_machine(model) {
        return None;
    }
    let cyl = |at: [f32; 3], radius: f32, half: f32, rot: Quat, colour: Value| Vis {
        kind: "cyl",
        dims: [half, radius, 0.0],
        at: Vec3::from(at) - centre,
        rot,
        colour,
    };
    let across = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let tails = |x: f32, y: f32, z: f32| {
        [x, -x]
            .map(|x| Vis {
                kind: "box",
                dims: [0.09, 0.05, 0.01],
                at: Vec3::new(x, y, z) - centre,
                rot: Quat::IDENTITY,
                colour: json!({"lamp": "tail", "veh": veh}),
            })
            .to_vec()
    };
    Some(match (model, part) {
        (DOZER, "hood") => vec![cyl(
            [-0.35, 1.55, 1.2],
            0.07,
            0.38,
            Quat::IDENTITY,
            json!({"p": 6}),
        )],
        // (each track's sprocket behind, its idler in front, standing proud of the guard)
        (DOZER, "track_l") | (DOZER, "track_r") => {
            let x = if part == "track_l" { 0.95 } else { -0.95 };
            vec![
                cyl([x, -0.25, -1.62], 0.42, 0.31, across, json!({"p": 5})),
                cyl([x, -0.42, 1.62], 0.36, 0.31, across, json!({"p": 5})),
            ]
        }
        (DOZER, "tank") => tails(0.6, 0.55, -2.17),
        (ROLLER, "counterweight") => tails(0.8, 0.3, -2.235),
        _ => return None,
    })
}

impl Game {
    /// Machine `model`'s slot, at its home in the yard.
    fn machine_slot(&self, model: &str) -> Option<usize> {
        let i = self.city.homes.iter().position(|h| h.model == model)?;
        self.home_cars.get(i).copied().flatten()
    }

    /// Machine `model` set down afresh at `at` facing `heading`, its engine running; its slot.
    fn machine_afresh(&mut self, model: &'static str, at: Vec3, heading: f32) -> Option<usize> {
        let slot = self.machine_slot(model)?;
        let mut file = vehicle::load(&self.root.join(vehicle::model_path(model))).ok()?;
        tune(&mut file);
        let group = self.vehs[slot].group;
        self.despawn_vehicle(slot);
        let at = at.with_y(self.floor_at(at.x, at.z, 3.0));
        self.spawn_vehicle(model, file, group, at, heading, false, Some(PAINT.into()))
            .ok()?;
        self.vehs[slot].ign.run = ignition::Run::On;
        Some(slot)
    }

    /// For pictures, `PLAY_WORKS_DEMO=start[,again]` (D-142): every `again` s from `start` (by the
    /// server's clock) the yard's machines are set down afresh and worked by a script as their
    /// driver's keys would: the bulldozer shoves a sedan parked across its way, raises its blade and
    /// lowers it; the steamroller climbs the loading ramp and rolls off its top over a sedan parked
    /// nose to it. What the last round left (the sedans) is taken away first.
    pub(crate) fn works_demo(&mut self) {
        static DEMO: std::sync::OnceLock<Option<(f32, f32)>> = std::sync::OnceLock::new();
        static LEFT: std::sync::Mutex<(Vec<usize>, Vec<usize>)> =
            std::sync::Mutex::new((Vec::new(), Vec::new()));
        let Some((start, again)) = *DEMO.get_or_init(|| {
            let v = std::env::var("PLAY_WORKS_DEMO").ok()?;
            let n: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            Some((*n.first()?, n.get(1).copied().unwrap_or(0.0)))
        }) else {
            return;
        };
        let t0 = (start / DT).round() as u64;
        if self.tick < t0 {
            return;
        }
        let every = (again / DT).round() as u64;
        let k = if every > 0 {
            (self.tick - t0) % every
        } else {
            self.tick - t0
        };
        let secs = k as f32 * DT;
        let ([rx, rz], rh) = RAMP_AT;
        let [_, slope, _, top] = RAMP;
        let way = |h: f32| Vec3::new(h.to_radians().sin(), 0.0, h.to_radians().cos());
        let ([dx, dz], dh) = (city::WORKS[0].2, city::WORKS[0].3);
        let dozer_at = Vec3::new(dx, 0.0, dz);
        let ramp = Vec3::new(rx, 0.0, rz);
        if k == 0 {
            let (cars, objs) = std::mem::take(&mut *LEFT.lock().unwrap());
            for s in cars.into_iter().rev() {
                if s < self.vehs.len() {
                    self.despawn_vehicle(s);
                }
            }
            for o in objs {
                self.remove_obj(o);
            }
            let mut cars = Vec::new();
            let objs = Vec::new();
            self.machine_afresh(DOZER, dozer_at, dh);
            self.machine_afresh(ROLLER, ramp - way(rh) * 5.0, rh);
            let sedan = |g: &mut Game, at: Vec3, heading: f32| {
                let file = vehicle::load(&g.root.join(vehicle::model_path("sedan"))).ok()?;
                let mut file = file;
                tune(&mut file);
                let group = g.vehs.len() as u32 + 1;
                let at = at.with_y(g.floor_at(at.x, at.z, 3.0));
                g.spawn_vehicle("sedan", file, group, at, heading, false, None)
                    .ok()
            };
            cars.extend(sedan(self, dozer_at + way(dh) * 6.5, dh + 90.0));
            cars.extend(sedan(
                self,
                ramp + way(rh) * (slope + top + 0.3 + 2.25),
                rh + 180.0,
            ));
            *LEFT.lock().unwrap() = (cars, objs);
            println!("play: PLAY_WORKS_DEMO: the yard's machines set down afresh");
        }
        let drive = |g: &mut Game, model: &str, f: f32| {
            if let Some(slot) = g.machine_slot(model) {
                let input = Input {
                    f,
                    ..Input::default()
                };
                let (mut shifted, mut grind) = (None, false);
                g.drive_with(None, slot, input, &mut shifted, &mut grind);
            }
        };
        // (a lever moved only when its keys would change, as `work_keys` moves it: let go, it holds
        // the angle it reached)
        static HELD: std::sync::Mutex<[i32; 1]> = std::sync::Mutex::new([0; 1]);
        if k == 0 {
            *HELD.lock().unwrap() = [0; 1];
        }
        let lever = |g: &mut Game, model: &str, n: usize, dir: i32| {
            let i = n;
            let mut held = HELD.lock().unwrap();
            if held[i] == dir {
                return;
            }
            held[i] = dir;
            drop(held);
            if let Some(slot) = g.machine_slot(model) {
                g.work_lever(slot, n, dir);
            }
        };
        let within = |a: f32, b: f32| secs >= a && secs < b;
        // the bulldozer: shove, then the blade up and down
        drive(self, DOZER, if within(1.0, 12.0) { 1.0 } else { 0.0 });
        lever(
            self,
            DOZER,
            0,
            if within(12.0, 14.0) {
                1
            } else if within(15.0, 17.0) {
                -1
            } else {
                0
            },
        );
        // the steamroller: up the ramp and over the car
        drive(self, ROLLER, if within(1.0, 24.0) { 1.0 } else { 0.0 });
    }
}

impl Game {
    /// For pictures, `PLAY_ROLLER_DEMO=start[,go]` (D-142's addition): at `start` s (by the server's
    /// clock) the steamroller is set down afresh in the works yard facing the street, with two
    /// zombies dead on the ground and one standing in its way and two town crates (a 1 m wooden box
    /// of 30 kg each) between them, and from `go` s (a second after `start` if not given) it is
    /// driven at them in low, W held 22 s. (A page that joins a world with no zombie in it draws
    /// none it meets later, D-130's finding: a film joins between the two.)
    pub(crate) fn roller_demo(&mut self) {
        static DEMO: std::sync::OnceLock<Option<(f32, f32)>> = std::sync::OnceLock::new();
        let Some((start, go)) = *DEMO.get_or_init(|| {
            let v = std::env::var("PLAY_ROLLER_DEMO").ok()?;
            let n: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            let start = *n.first()?;
            Some((start, n.get(1).copied().unwrap_or(start + 1.0)))
        }) else {
            return;
        };
        let t0 = (start / DT).round() as u64;
        if self.tick < t0 {
            return;
        }
        let secs = (self.tick - t0) as f32 * DT;
        let (from, z) = (-160.0f32, -204.0f32);
        if self.tick == t0 {
            if self
                .machine_afresh(ROLLER, Vec3::new(from, 0.0, z), 90.0)
                .is_none()
            {
                return;
            }
            for (k, x) in [-150.0f32, -144.5, -139.0].into_iter().enumerate() {
                let feet = Vec3::new(x, 0.0, z + [0.3, 0.0, -0.4][k]);
                let feet = feet.with_y(self.floor_at(feet.x, feet.z, 2.0));
                if self
                    .spawn_zombie_of(0, feet, -std::f32::consts::FRAC_PI_2)
                    .is_err()
                {
                    continue;
                }
                // (the first and the last dead on the ground; the middle one standing)
                if k != 1 {
                    let zi = self.zombies.len() - 1;
                    if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[zi].body.id) {
                        r.stop_motors();
                    }
                    self.zombies[zi].brain = None;
                    self.zombies[zi].settle = 0;
                }
            }
            for (x, dz) in [(-147.5f32, 0.7f32), (-141.8, -0.7)] {
                let at = Vec3::new(x, 0.0, z + dz);
                let at = at.with_y(self.floor_at(at.x, at.z, 2.0) + 0.5);
                if let Ok(body) = self.world.create_body(
                    &Shape::new_box(oxijolt::Vec3::new(0.5, 0.5, 0.5)).unwrap(),
                    &BodySettings::new_dynamic()
                        .position(RVec3::new(at.x, at.y, at.z))
                        .mass(30.0)
                        .friction(0.8),
                ) {
                    let id = self.add_obj(
                        Some(body),
                        None,
                        vec![Vis {
                            kind: "box",
                            dims: [0.5, 0.5, 0.5],
                            at: Vec3::ZERO,
                            rot: Quat::IDENTITY,
                            colour: json!({"s": "crate"}),
                        }],
                    );
                    self.objs[id].mat = "wood";
                }
            }
            println!("play: PLAY_ROLLER_DEMO: the steamroller, three zombies and two crates");
        }
        if let Some(slot) = self.machine_slot(ROLLER) {
            let input = Input {
                f: if (go - start..go - start + 22.0).contains(&secs) {
                    1.0
                } else {
                    0.0
                },
                ..Input::default()
            };
            let (mut shifted, mut grind) = (None, false);
            self.drive_with(None, slot, input, &mut shifted, &mut grind);
        }
    }
}
