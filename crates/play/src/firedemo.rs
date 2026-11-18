//! Fire's pictures (D-188): `PLAY_FIRE_DEMO=scene` stages a scene once the first player is in and
//! drawing, and says in the log where to look, every half second.
//!
//! - `alley`: a stack of ten crates (four, three, two, one, as the town's stack by the start) across
//!   the darker of the spiders' alleys, a pallet and a carton behind it; the first player stands
//!   10 m off with the wand on 6 and the fire spell, looking at the stack's foot, and casts.
//! - `zombie`: a zombie walking at the player down a street 14 m off, the spell cast at its chest.
//! - `car`: a sedan parked in the street 9 m ahead, its tyre lit by the spell; then it burns.
//!
//! - `crash`: a sedan set going at a wall nose first at `PLAY_FIRE_DEMO_KMH` (80 unless set), its
//!   engine bay catching in the crash (D-188's addition).
//!
//! - `rearend`: the hatchback parked in the open and a sedan set going into its tail at
//!   `PLAY_FIRE_DEMO_KMH` (50 unless set): its tank behind its rear axle tears (D-188's addition).
//!
//! - `cyber` (fire2): the cyber truck with the player at its wheel, its nose to a wall, W held
//!   down until its motor warns with a burst of sparks and catches (fire3; its wheels spinning
//!   against the wall: the motor at full current); `PLAY_FIRE_DEMO_BATTERY` sets the world's `battery` (kWh) first.
//!
//! - `petrol` (D-188's fourth addition): the sedan with the player at its wheel in neutral, its
//!   nose to a wall, W held down: on its red line it strains, smokes, thin then thick and dark, and
//!   catches in its engine bay. `PLAY_FIRE_DEMO_LIFT=share` lets W go for good once the engine is
//!   that share of the way to failing (it is saved, and cools); `PLAY_FIRE_DEMO_MODEL` another car.
//!
//! - `wind` (fire2): the player on the bridge's east ramp, set alight, running down it (the film
//!   presses W twice and holds it, as the page's run is).
//!
//! `PLAY_FIRE_DEMO_AT=s` waits that long after the page is in (20 s unless set).

use super::*;
use crate::fire::Key;

/// What the scene has done.
#[derive(Default)]
pub(crate) struct FireDemo {
    from: Option<u64>,
    cast: bool,
    /// What it is about (where to look) and since when.
    at: Option<Vec3>,
    told: u64,
    zombie: Option<usize>,
    slot: Option<usize>,
    /// The player's pedal held down (`cyber`), and the player followed (`wind`).
    floor_it: bool,
    follow: bool,
    /// W let go for good (`petrol` with `PLAY_FIRE_DEMO_LIFT`).
    lifted: bool,
}

impl Game {
    /// `PLAY_FIRE_DEMO`'s scene, each tick.
    pub(crate) fn fire_demo(&mut self) {
        let Ok(scene) = std::env::var("PLAY_FIRE_DEMO") else {
            return;
        };
        if self.players.is_empty() {
            return;
        }
        let wait = std::env::var("PLAY_FIRE_DEMO_AT")
            .ok()
            .and_then(|s| s.parse::<f32>().ok())
            .unwrap_or(20.0);
        let first = *self.fire_demo.from.get_or_insert(self.tick);
        if self.fire_demo.floor_it {
            let burning = self.fire_demo.slot.is_some_and(|s| {
                self.vehs[s].burning
                    || self
                        .fire
                        .get(Key::Veh(s, fire::VehPart::Battery))
                        .is_some_and(|e| e.burning())
                    || self
                        .fire
                        .get(Key::Veh(s, fire::VehPart::Motor))
                        .is_some_and(|e| e.burning())
                    || self.vehs[s].heat.failed
            });
            // (`PLAY_FIRE_DEMO_LIFT`: off the gas for good once that hot)
            if let (Some(s), Some(lift)) = (
                self.fire_demo.slot,
                std::env::var("PLAY_FIRE_DEMO_LIFT")
                    .ok()
                    .and_then(|s| s.parse::<f32>().ok()),
            ) {
                if !self.fire_demo.lifted && self.vehs[s].heat.share() >= lift {
                    self.fire_demo.lifted = true;
                    println!(
                        "play: the fire demo: W let go at {:.0} °C, {:.2} of the way to failing",
                        self.vehs[s].heat.temp,
                        self.vehs[s].heat.share()
                    );
                }
            }
            let burning = burning || self.fire_demo.lifted;
            // (only while at its wheel: started again on foot, the player is let be)
            let at_wheel = matches!(self.players[0].mode, Mode::Drive { .. });
            if at_wheel {
                self.players[0].input.f = if burning { 0.0 } else { 1.0 };
            } else {
                self.fire_demo.floor_it = false;
            }
        }
        if !self.fire_demo.cast {
            if self.tick < first + (wait * 60.0) as u64 {
                return;
            }
            self.fire_demo.cast = true;
            if let Err(e) = self.fire_scene(&scene) {
                println!("play: the fire demo: {scene} could not be staged: {e}");
            }
            return;
        }
        // where to look, every half second (the film follows it)
        if self.tick >= self.fire_demo.told + 30 {
            self.fire_demo.told = self.tick;
            let at = match (self.fire_demo.zombie, self.fire_demo.slot) {
                _ if self.fire_demo.follow => self.player_at(0),
                (Some(z), _) => self
                    .zombies
                    .get(z)
                    .and_then(|z| pose(&self.world, z.body.parts[h::PELVIS]))
                    .map(|p| p.0),
                (_, Some(s)) => self
                    .vehs
                    .get(s)
                    .and_then(|v| pose(&self.world, v.built.chassis))
                    .map(|p| p.0),
                _ => self.fire_demo.at,
            };
            if let Some(p) = at {
                if let Some(s) = self.fire_demo.slot {
                    let b = self.vehs[s].battery;
                    if self.vehs[s].file.engine.electric {
                        println!(
                            "play: the fire demo: motor {:.0} °C, pack {:.0} °C, charge {:.0}%",
                            b.motor,
                            b.heat,
                            b.charge * 100.0
                        );
                    } else {
                        let h = self.vehs[s].heat;
                        println!(
                            "play: the fire demo: engine {:.0} °C, {:.2} of the way, {:.0} rpm",
                            h.temp,
                            h.share(),
                            self.vehs[s].revs
                        );
                    }
                }
                let burning = self.fire.burning();
                let heat: f32 = self
                    .fire
                    .entries
                    .iter()
                    .filter(|e| !matches!(e.key, Key::Barrel(_)))
                    .map(|e| e.heat)
                    .sum();
                println!(
                    "play: the fire demo: {:.1} s: at ({:.2}, {:.2}, {:.2}) burning {burning} heat {:.0} kW",
                    (self.tick - first) as f32 * DT,
                    p.x,
                    p.y,
                    p.z,
                    heat
                );
            }
        }
    }

    /// Stages `scene` for the first player.
    fn fire_scene(&mut self, scene: &str) -> Result<(), Box<dyn std::error::Error>> {
        let k = 0;
        self.give_wand(k, Tool::Spell);
        let cid = self.players[k].character.ok_or("no player on foot")?;
        match scene {
            "alley" => {
                let alley = self.city.alleys.first().cloned().ok_or("no alley")?;
                let mid = alley.middle();
                let along = (alley.ends[1] - alley.ends[0])
                    .with_y(0.0)
                    .normalize_or(Vec3::Z);
                // (the stack across the alley, its face to whoever looks down the alley)
                let across = Vec3::new(along.z, 0.0, -along.x);
                let floor = self.floor_at(mid.x, mid.z, 2.0);
                let base = mid.with_y(floor);
                for (layer, n) in [4, 3, 2, 1].into_iter().enumerate() {
                    for c in 0..n {
                        let off = c as f32 - (n as f32 - 1.0) / 2.0;
                        let at =
                            base + across * (off * 1.02) + Vec3::Y * (0.5 + layer as f32 * 1.0);
                        self.spawn_loose("crate", at, Quat::IDENTITY, &[], false)?;
                    }
                }
                // a pallet and a carton behind it, off the way the spell comes
                self.spawn_loose(
                    "pallet",
                    base + along * 2.2 + across * 1.6 + Vec3::Y * 0.08,
                    Quat::IDENTITY,
                    &[],
                    false,
                )?;
                self.spawn_loose(
                    "carton",
                    base + along * 2.4 - across * 1.4 + Vec3::Y * 0.46,
                    Quat::IDENTITY,
                    &[],
                    false,
                )?;
                let stand = base - along * 10.0;
                let stand = stand.with_y(self.floor_at(stand.x, stand.z, 2.0) + 0.05);
                self.world.character_mut(cid)?.set_position(v3(stand))?;
                // (at the bottom row's second crate's face)
                let target = base - across * 0.51 - along * 0.45 + Vec3::Y * 0.5;
                self.aim_player(k, target);
                self.fire_demo.at = Some(base + Vec3::Y * 1.5);
                println!(
                    "play: the fire demo: alley: stack at ({:.2}, {:.2}, {:.2}) along ({:.2}, {:.2}) player at ({:.2}, {:.2}, {:.2})",
                    base.x, base.y, base.z, along.x, along.z, stand.x, stand.y, stand.z
                );
                self.fire_demo_cast(k);
            }
            "zombie" => {
                let at = self.player_at(k).ok_or("no player")?;
                let ahead = self.open_way(at, 16.0);
                let p = at + ahead * 14.0;
                let p = p.with_y(self.floor_at(p.x, p.z, p.y + 2.0) + 0.05);
                self.spawn_zombie_of(0, p, (ahead.x).atan2(ahead.z))?;
                let z = self.zombies.len() - 1;
                self.fire_demo.zombie = Some(z);
                self.smart_tune.telepathy = true;
                // (the spell cast at its chest, as a click would: fire2)
                let chest = self
                    .zombies
                    .get(z)
                    .and_then(|z| pose(&self.world, z.body.parts[h::PELVIS]))
                    .map_or(p + Vec3::Y, |q| q.0 + Vec3::Y * 0.35);
                self.aim_player(k, chest);
                self.fire_demo_cast(k);
                println!(
                    "play: the fire demo: zombie: at ({:.2}, {:.2}, {:.2}) player at ({:.2}, {:.2}, {:.2})",
                    p.x, p.y, p.z, at.x, at.y, at.z
                );
            }
            "car" => {
                let at = self.player_at(k).ok_or("no player")?;
                let ahead = self.open_way(at, 13.0);
                let yaw = (-ahead.x).atan2(-ahead.z);
                let p = at + ahead * 9.0;
                let p = p.with_y(self.floor_at(p.x, p.z, p.y + 2.0));
                let file = vehicle::load(&self.root.join(vehicle::model_path("sedan")))
                    .map_err(|e| e.join("; "))?;
                let slot = self.vehs.len();
                let slot = self.spawn_vehicle(
                    "sedan",
                    file,
                    (slot + 1) as u32,
                    p,
                    yaw + std::f32::consts::FRAC_PI_2,
                    false,
                    None,
                )?;
                self.fire_demo.slot = Some(slot);
                self.fire_bodies();
                let id = self.players[k].id;
                self.ignite(Key::Veh(slot, fire::VehPart::Tyre(0)), Some(id));
                self.ignite(Key::Veh(slot, fire::VehPart::Inside), Some(id));
                let from = self.wand_tip(k).unwrap_or(at + Vec3::Y * 1.5);
                self.event(
                    "ignite",
                    p + Vec3::Y * 0.6,
                    json!({"by": id, "from": [from.x, from.y, from.z]}),
                );
                println!(
                    "play: the fire demo: car: a sedan at ({:.2}, {:.2}, {:.2}) player at ({:.2}, {:.2}, {:.2})",
                    p.x, p.y, p.z, at.x, at.y, at.z
                );
            }
            "crash" => {
                // a sedan set going at a wall (the first way round with a wall 25 to 60 m off
                // and nothing before it), nose first, at `PLAY_FIRE_DEMO_KMH` (80 unless set)
                let at = self.player_at(k).ok_or("no player")?;
                let kmh = std::env::var("PLAY_FIRE_DEMO_KMH")
                    .ok()
                    .and_then(|s| s.parse::<f32>().ok())
                    .unwrap_or(80.0);
                let layers = [oxijolt::ObjectLayer::NON_MOVING];
                let mut pick = None;
                for i in 0..32 {
                    let a = i as f32 / 32.0 * std::f32::consts::TAU;
                    let w = Vec3::new(a.sin(), 0.0, a.cos());
                    let from = at + Vec3::Y * 0.8;
                    let ray = oxijolt::RayCast::new(v3(from), (w * 60.0).into());
                    let hit = self
                        .world
                        .cast_ray(&ray, &QueryFilter::new().object_layers(&layers))
                        .ok()
                        .flatten();
                    let all = self
                        .world
                        .cast_ray(&ray, &QueryFilter::new())
                        .ok()
                        .flatten();
                    if let (Some(h), Some(any)) = (hit, all) {
                        let d = 60.0 * h.fraction;
                        // (the wall the first thing met, far enough to get going)
                        if (25.0..60.0).contains(&d) && (any.fraction - h.fraction).abs() < 1e-4 {
                            pick = Some((w, d));
                            break;
                        }
                    }
                }
                let (w, d) = pick.ok_or("no wall in reach")?;
                let start = at + w * 4.0;
                let start = start.with_y(self.floor_at(start.x, start.z, start.y + 2.0));
                let file = vehicle::load(&self.root.join(vehicle::model_path("sedan")))
                    .map_err(|e| e.join("; "))?;
                let slot = self.vehs.len();
                let slot = self.spawn_vehicle(
                    "sedan",
                    file,
                    (slot + 1) as u32,
                    start,
                    w.x.atan2(w.z),
                    false,
                    None,
                )?;
                // (its hand brake off and nothing at its pedals: it rolls on at its speed)
                let vm = &mut self.vehs[slot];
                vm.built.set_input(&mut self.world, DriverInput::default());
                let v = &self.vehs[slot];
                let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
                    .chain(v.built.panels.iter().map(|p| p.body))
                    .collect();
                for b in bodies {
                    if let Ok(mut b) = self.world.body_mut(b) {
                        b.activate();
                        let _ = b.set_linear_velocity((w * kmh / 3.6).into());
                    }
                }
                self.fire_demo.slot = Some(slot);
                let wall = at + w * d;
                println!(
                    "play: the fire demo: crash: a sedan at ({:.2}, {:.2}, {:.2}) player at ({:.2}, {:.2}, {:.2}) going {kmh:.0} km/h at a wall {:.1} m off at ({:.2}, {:.2})",
                    start.x, start.y, start.z, at.x, at.y, at.z, d, wall.x, wall.z
                );
            }
            "rearend" => {
                // the hatchback parked in the open, a sedan set going into its tail from 14 m back
                // at `PLAY_FIRE_DEMO_KMH` (50 unless set), nobody in either
                let at = self.player_at(k).ok_or("no player")?;
                let kmh = std::env::var("PLAY_FIRE_DEMO_KMH")
                    .ok()
                    .and_then(|s| s.parse::<f32>().ok())
                    .unwrap_or(50.0);
                let w = self.open_way(at, 30.0);
                let side = Vec3::new(w.z, 0.0, -w.x);
                let place = |g: &Game, p: Vec3| p.with_y(g.floor_at(p.x, p.z, p.y + 2.0));
                let hatch_at = place(self, at + w * 24.0 + side * 3.0);
                let sedan_at = place(self, at + w * 10.0 + side * 3.0);
                let heading = w.x.atan2(w.z);
                let load = |g: &Game, m: &str| {
                    vehicle::load(&g.root.join(vehicle::model_path(m))).map_err(|e| e.join("; "))
                };
                let hf = load(self, "hatch")?;
                let slot = self.vehs.len();
                let hatch = self.spawn_vehicle(
                    "hatch",
                    hf,
                    (slot + 1) as u32,
                    hatch_at,
                    heading,
                    false,
                    None,
                )?;
                let sf = load(self, "sedan")?;
                let slot = self.vehs.len();
                let sedan = self.spawn_vehicle(
                    "sedan",
                    sf,
                    (slot + 1) as u32,
                    sedan_at,
                    heading,
                    false,
                    None,
                )?;
                // (its hand brake off and nothing at its pedals: it rolls on at its speed)
                let vm = &mut self.vehs[sedan];
                vm.built.set_input(&mut self.world, DriverInput::default());
                let v = &self.vehs[sedan];
                let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
                    .chain(v.built.panels.iter().map(|p| p.body))
                    .collect();
                for b in bodies {
                    if let Ok(mut b) = self.world.body_mut(b) {
                        b.activate();
                        let _ = b.set_linear_velocity((w * kmh / 3.6).into());
                    }
                }
                self.fire_demo.slot = Some(hatch);
                println!(
                    "play: the fire demo: rearend: a hatch at ({:.2}, {:.2}, {:.2}) player at ({:.2}, {:.2}, {:.2}) struck from behind at {kmh:.0} km/h ({:.0} mph) by a sedan from ({:.2}, {:.2})",
                    hatch_at.x,
                    hatch_at.y,
                    hatch_at.z,
                    at.x,
                    at.y,
                    at.z,
                    kmh / 1.609_344,
                    sedan_at.x,
                    sedan_at.z
                );
            }
            "cyber" | "petrol" => {
                // the cyber truck (or a petrol car) nose to the first wall 8 to 60 m off along a
                // street, a metre off it
                let model: &'static str = if scene == "cyber" {
                    "cyber"
                } else {
                    match std::env::var("PLAY_FIRE_DEMO_MODEL").as_deref() {
                        Ok("police") => "police",
                        Ok("hatch") => "hatch",
                        _ => "sedan",
                    }
                };
                if let Some(kwh) = std::env::var("PLAY_FIRE_DEMO_BATTERY")
                    .ok()
                    .and_then(|s| s.parse::<f32>().ok())
                {
                    self.settings_cmd(Some(settings::Change::Set(vec![(
                        settings::K::Battery,
                        kwh,
                    )])));
                }
                let at = self.player_at(k).ok_or("no player")?;
                let (w, d) = self.wall_round(at).ok_or("no wall in reach")?;
                let file = vehicle::load(&self.root.join(vehicle::model_path(model)))
                    .map_err(|e| e.join("; "))?;
                // (its nose a metre short of the wall: W takes it there)
                let p = at + w * (d - 4.0);
                let p = p.with_y(self.floor_at(p.x, p.z, p.y + 2.0));
                let slot = self.vehs.len();
                let slot = self.spawn_vehicle(
                    model,
                    file,
                    (slot + 1) as u32,
                    p,
                    w.x.atan2(w.z).to_degrees(),
                    false,
                    None,
                )?;
                // (its nose to the wall, `spawn_vehicle`'s heading in degrees; made turned about if its file
                // faces the other way)
                let nose = pose(&self.world, self.vehs[slot].built.chassis)
                    .map_or(Vec3::Z, |(_, q)| q * Vec3::Z);
                println!(
                    "play: the fire demo: the {model}'s nose ({:.2}, {:.2}), the wall's way ({:.2}, {:.2})",
                    nose.x, nose.z, w.x, w.z
                );
                let slot = if nose.dot(w) < 0.0 {
                    self.despawn_vehicle(slot);
                    let file = vehicle::load(&self.root.join(vehicle::model_path(model)))
                        .map_err(|e| e.join("; "))?;
                    let s = self.vehs.len();
                    self.spawn_vehicle(
                        model,
                        file,
                        (s + 1) as u32,
                        p,
                        w.x.atan2(w.z).to_degrees() + 180.0,
                        false,
                        None,
                    )?
                } else {
                    slot
                };
                // (in, its motor on, as E and E again would have it)
                self.enter_vehicle(k, slot)?;
                self.vehs[slot].ign.run = ignition::Run::On;
                // (a petrol car in neutral: W revs it where it stands, D-188's fourth addition)
                if !self.vehs[slot].file.engine.electric {
                    self.vehs[slot].gear = 0;
                    self.vehs[slot].want = 0;
                }
                self.fire_demo.slot = Some(slot);
                self.fire_demo.floor_it = true;
                println!(
                    "play: the fire demo: {scene}: a {model} at ({:.2}, {:.2}, {:.2}) player at ({:.2}, {:.2}, {:.2}) its nose to a wall {:.1} m off",
                    p.x, p.y, p.z, at.x, at.y, at.z, d
                );
            }
            "wind" => {
                // the bridge's east ramp (D-140): its road's middle, where it is steepest and down
                let x0 = city::HW_CORNER - city::BRIDGE_RAMP * 0.68;
                let (mut lo, mut hi) = (None, None);
                for i in 0..600 {
                    let z = city::HW_CORNER + i as f32 * 0.5;
                    let lift = city::bridge_lift(Vec3::new(x0, 0.0, z));
                    let y = self.floor_at(x0, z, lift + 1.0);
                    if lift > 1.0 && (y - lift).abs() < 0.3 {
                        lo.get_or_insert(z);
                        hi = Some(z);
                    }
                }
                let (lo, hi) = (lo.ok_or("no bridge")?, hi.ok_or("no bridge")?);
                let z = (lo + hi) / 2.0;
                let y = self.floor_at(x0, z, city::bridge_lift(Vec3::new(x0, 0.0, z)) + 1.0);
                let start = Vec3::new(x0, y + 0.05, z);
                self.world.character_mut(cid)?.set_position(v3(start))?;
                self.players[k].vel = Vec3::ZERO;
                // (down the ramp is +x; yaw such that the look is +x)
                let yaw = -std::f32::consts::FRAC_PI_2;
                self.players[k].input.yaw = yaw;
                self.fire_demo.follow = true;
                let id = self.players[k].id;
                self.fire_bodies();
                self.ignite(Key::Player(id), None);
                println!(
                    "play: the fire demo: wind: player at ({:.2}, {:.2}, {:.2}) yaw {yaw:.3} down the bridge's ramp, alight",
                    start.x, start.y, start.z
                );
            }
            _ => {
                return Err(
                    "scene: alley, zombie, car, crash, rearend, cyber, petrol or wind".into(),
                );
            }
        }
        Ok(())
    }

    /// The first of 32 ways round `at` with a wall 8 to 60 m off and
    /// nothing before it: the way and how far.
    fn wall_round(&self, at: Vec3) -> Option<(Vec3, f32)> {
        let layers = [oxijolt::ObjectLayer::NON_MOVING];
        for i in 0..32 {
            let a = i as f32 / 32.0 * std::f32::consts::TAU;
            let w = Vec3::new(a.sin(), 0.0, a.cos());
            let from = at + Vec3::Y * 0.8;
            let ray = oxijolt::RayCast::new(v3(from), (w * 60.0).into());
            let hit = self
                .world
                .cast_ray(&ray, &QueryFilter::new().object_layers(&layers))
                .ok()
                .flatten();
            let all = self
                .world
                .cast_ray(&ray, &QueryFilter::new())
                .ok()
                .flatten();
            if let (Some(h), Some(any)) = (hit, all) {
                let d = 60.0 * h.fraction;
                if (8.0..60.0).contains(&d) && (any.fraction - h.fraction).abs() < 1e-4 {
                    return Some((w, d));
                }
            }
        }
        None
    }

    /// The first of sixteen ways round `at` along which nothing stands for `far` m (rays at knee and
    /// chest height, and the ground there level), or the first way.
    fn open_way(&self, at: Vec3, far: f32) -> Vec3 {
        let ways: Vec<Vec3> = (0..16)
            .map(|i| {
                let a = i as f32 / 16.0 * std::f32::consts::TAU;
                Vec3::new(a.sin(), 0.0, a.cos())
            })
            .collect();
        ways.iter()
            .copied()
            .find(|&w| {
                [0.4, 1.2, 2.0].iter().all(|&y| {
                    let from = at + Vec3::Y * y;
                    let ray = oxijolt::RayCast::new(v3(from), (w * far).into());
                    self.world
                        .cast_ray(&ray, &QueryFilter::new())
                        .ok()
                        .flatten()
                        .is_none()
                }) && (self.floor_at(at.x + w.x * far, at.z + w.z * far, at.y + 2.0) - at.y).abs()
                    < 0.3
            })
            .unwrap_or(ways[0])
    }

    /// Player `k` looks at `at`.
    fn aim_player(&mut self, k: usize, at: Vec3) {
        let Some(feet) = self.player_at(k) else {
            return;
        };
        let eye = feet + Vec3::Y * (HEIGHT - 0.18);
        let d = at - eye;
        self.players[k].input.yaw = (-d.x).atan2(-d.z);
        self.players[k].input.pitch = d.y.atan2(d.with_y(0.0).length());
    }

    /// Player `k` casts the fire spell where they look (as a click would).
    fn fire_demo_cast(&mut self, k: usize) {
        let Some(feet) = self.player_at(k) else {
            return;
        };
        let eye = feet + Vec3::Y * (HEIGHT - 0.18);
        let (yaw, pitch) = (self.players[k].input.yaw, self.players[k].input.pitch);
        let look = Vec3::new(
            -yaw.sin() * pitch.cos(),
            pitch.sin(),
            -yaw.cos() * pitch.cos(),
        );
        match self.cast_fire(k, eye, look) {
            Ok(()) => println!("play: the fire demo: the spell cast"),
            Err(e) => println!("play: the fire demo: the spell did nothing: {e}"),
        }
    }
}
