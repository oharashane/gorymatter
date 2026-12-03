//! For pictures (D-182), `PLAY_SPIDER_DEMO=scene[,secs]`: `secs` s (20 unless given) after the
//! first player is in, on the race track's main straight (flat, open) with the sun up, the town's
//! first spider (one is made if the town has none) is set to it:
//!
//! - `squeeze`: two walls 3 m apart and 8 m long ahead of it; told through (toward a point past
//!   them) at half its speed, it pulls its legs in when they press on the walls
//!   (`spider::squeeze_spider`).
//! - `wall`: a wall 12 m tall; the spider set on its face 1.6 m up as if it had climbed there, its
//!   feet stuck, told up it.
//! - `deck`: set upside down under the highway's bridge deck over the street at x 41 (as if it had
//!   climbed there), told along under it after a second, letting go 10 s on over a sedan parked under it.
//! - `car`: a mini with a player at its wheel ("driver") driven past it 12 m off, braking 4.5 s on
//!   and sitting there, its hand brake on: it goes berserk (`rage`).
//!
//! - `carfar`: the kill-rate measure's scene on a floor of its own far east of the town (a mini).
//! - `bite` (D-187): on that floor a sedan stopped, its hand brake on, a player at its wheel
//!   ("driver"), the glass beside him broken; the spider set down berserk lined up outside it: its
//!   fangs reach in and bite (play's `the_bite_lands_through_a_broken_window_every_time`).
//! - `eyes` (D-187): on that floor the spider standing, its eyes calm, hot (as berserk) from 4 s,
//!   calm again from 10 s; at night unless `,day` follows the seconds.
//! - `sedan` (D-187): `carfar` with a sedan: driven past, braking, its hand brake on.
//! - `climb` (D-187): on that floor a wall 6 m tall 3.5 m ahead of the spider; told at it, at its foot
//!   it tries to get onto it (`wall`).
//! - `pull` (D-187's addition): `sedan` with the spider where the kill-rate measure's fourth start
//!   puts it, the one whose roof its climbing did not tear off before the deliberate pull: after its
//!   wait at the car it goes for the roof on purpose (`rip`).
//!
//! - `climbtown` (D-187's second addition): by day, the spider set down on open ground 3.2 m in
//!   front of a plain building wall in the town (`wall::town_walls`, the nearest the town's middle,
//!   or with `PLAY_CLIMB_LOW=1` a low building's, `wall::town_low_walls`;
//!   `PLAY_CLIMB_WALL=k` the k-th), half a second later it climbs onto it the learned way
//!   (`wall::Learn`) and on up.
//!
//! Each prints `spider demo:` lines with where things are, for the film's camera.

use super::*;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct SpiderDemo {
    first_in: Option<u64>,
    made: bool,
    from: u64,
    scene: u8,
    driver: Option<u32>,
    slot: Option<usize>,
    said: u64,
    /// Where it is told to go (the far side of the gap), steered there each tick; the way it is
    /// told on a wall or under the deck once it has settled there a second, its feet stuck.
    aim: Option<Vec3>,
    go: Option<Vec3>,
    /// `climbtown`: the face's way out, the climb begun half a second in.
    wall_n: Option<Vec3>,
}

/// A static box drawn as the town's concrete: its middle and half sizes.
pub(crate) fn slab(g: &mut Game, c: Vec3, half: Vec3) -> Option<BodyId> {
    let body = g
        .world
        .create_body(
            &Shape::new_box(half.into()).ok()?,
            &BodySettings::new_static().position(v3(c)).friction(0.9),
        )
        .ok()?;
    g.add_obj(
        Some(body),
        None,
        vec![Vis {
            kind: "box",
            dims: half.into(),
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            colour: json!({"p": lab::replay::colour::CONCRETE}),
        }],
    );
    Some(body)
}

impl Game {
    pub(crate) fn spider_demo(&mut self) {
        static ASKED: std::sync::OnceLock<Option<(u8, f32)>> = std::sync::OnceLock::new();
        let Some((scene, secs)) = *ASKED.get_or_init(|| {
            let v = std::env::var("PLAY_SPIDER_DEMO").ok()?;
            let mut it = v.split(',');
            let scene = match it.next()?.trim() {
                "squeeze" => 0,
                "wall" => 1,
                "deck" => 2,
                "car" => 3,
                "carfar" => 4,
                "bite" => 5,
                "eyes" => 6,
                "sedan" => 7,
                "climb" => 8,
                "pull" => 9,
                "climbtown" => 10,
                // (D-208: a stopped car with someone at its wheel, the spider walking up to it)
                "door" => 11,
                _ => return None,
            };
            let secs = it
                .next()
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(20.0);
            Some((scene, secs))
        }) else {
            return;
        };
        if self.players.is_empty() {
            return;
        }
        let first = *self.spider_demo.first_in.get_or_insert(self.tick);
        if !self.spider_demo.made {
            if ((self.tick - first) as f32) < secs / DT {
                return;
            }
            self.spider_demo.made = true;
            self.spider_demo.scene = scene;
            self.spider_demo.from = self.tick;
            self.spider_demo_set(scene);
            return;
        }
        let d = self.spider_demo;
        let t = (self.tick - d.from) as f32 * DT;
        if d.scene == 2 && (t - 6.5).abs() < DT / 2.0 && !self.spiders.is_empty() {
            self.spiders[0].climb.held = Some(false);
            self.spiders[0].told = Some((Vec3::Z, 0.0));
            println!("spider demo: it lets go");
        }
        if let Some(go) = d.go {
            if (t - 1.0).abs() < DT / 2.0 && !self.spiders.is_empty() {
                self.spiders[0].told = Some((go, 0.5));
            }
        }
        if let (0, Some(aim)) = (d.scene, d.aim) {
            if !self.spiders.is_empty() {
                let p = self.spiders[0].spider.torso_state(&self.world).0;
                let to = (aim - p).with_y(0.0);
                let speed = if to.length() > 1.0 { 0.5 } else { 0.0 };
                self.spiders[0].told = Some((to.normalize_or_zero(), speed));
            }
        }
        if d.scene == 4 || d.scene == 7 || d.scene == 9 {
            self.spider_demo_far(t);
        }
        if d.scene == 11 {
            self.spider_demo_door(t);
        }
        if d.scene == 6 && !self.spiders.is_empty() {
            // (its eyes hot from 4 s, calm again from 10 s, D-187)
            if (t - 4.0).abs() < DT / 2.0 {
                self.tell_eyes(0, true);
                println!("spider demo: eyes hot");
            }
            if (t - 10.0).abs() < DT / 2.0 {
                self.tell_eyes(0, false);
                println!("spider demo: eyes calm");
            }
            if t > 4.0 && t < 10.0 && self.tick % 120 == 0 {
                self.tell_eyes(0, true);
            }
        }
        if d.scene == 8 && !self.spiders.is_empty() {
            let s = &self.spiders[0];
            if s.mount.is_none() && s.mounted == 0 && s.mount_failed < 3 {
                if let Some((face, n)) = self.face_ahead(0, crate::wall::FOOT_FROM) {
                    self.mount_begin(0, face, n);
                }
            }
            if self.spiders[0].mounted > 0 {
                self.spiders[0].told = Some((Vec3::Y, 0.5));
            }
        }
        if let (10, Some(n)) = (d.scene, d.wall_n) {
            if (t - 0.5).abs() < DT / 2.0 && !self.spiders.is_empty() {
                self.learn_begin(0, n);
                println!("spider demo: it sets out for the wall");
            }
        }
        if d.scene == 5 {
            if let (Some(id), Some(slot)) = (d.driver, d.slot) {
                if let Some(k) = self.players.iter().position(|p| p.id == id) {
                    self.players[k].input.hb = true;
                }
                // (the car settled: the spider set down lined up outside the broken glass, berserk)
                if (t - 1.5).abs() < DT / 2.0 && !self.spiders.is_empty() {
                    let pane = self.vehs[slot]
                        .built
                        .panels
                        .iter()
                        .position(|p| p.id == "windscreen_rl");
                    if let Some((stand, yaw)) = pane.and_then(|i| self.reach_stand(slot, i)) {
                        let ground = self.floor_at(stand.x, stand.z, 3.0);
                        self.place_spider(0, stand.with_y(ground), yaw, true);
                        self.spiders[0].told = None;
                        crate::rage::set_berserk(self, 0, slot);
                        println!("spider demo: set down by the car, berserk");
                    }
                }
            }
        }
        if d.scene == 3 {
            if let (Some(id), Some(_)) = (d.driver, d.slot) {
                if let Some(k) = self.players.iter().position(|p| p.id == id) {
                    self.players[k].input.f = if t < 4.5 {
                        0.35
                    } else if t < 7.5 {
                        -1.0
                    } else {
                        0.0
                    };
                    self.players[k].input.hb = t >= 7.5;
                }
            }
        }
        if !self.spiders.is_empty() && self.tick >= d.said + 60 {
            self.spider_demo.said = self.tick;
            let s = &self.spiders[0];
            let p = s.spider.torso_state(&self.world).0;
            let car = d
                .slot
                .and_then(|slot| pose(&self.world, self.vehs[slot].built.chassis));
            println!(
                "spider demo: {t:.0} s: spider at ({:.2}, {:.2}, {:.2}), tucked {:.2}, {} feet stuck, berserk {}{}",
                p.x,
                p.y,
                p.z,
                s.tuck(),
                s.climb.stuck,
                s.rage.car.is_some(),
                car.map_or(String::new(), |c| format!(
                    ", car at ({:.2}, {:.2}, {:.2})",
                    c.0.x, c.0.y, c.0.z
                ))
            );
        }
    }

    fn spider_demo_set(&mut self, scene: u8) {
        if scene == 4 || scene == 7 || scene == 9 {
            // (the measure's second start, or for `pull` its fourth)
            let k: f32 = if scene == 9 { 1.0 } else { -1.0 };
            self.spider_demo_far_set(if scene == 4 { "mini" } else { "sedan" }, k);
            return;
        }
        if (5..=8).contains(&scene) {
            self.spider_demo_d187(scene);
            return;
        }
        if scene == 10 {
            self.spider_demo_climbtown();
            return;
        }
        if scene == 11 {
            self.spider_demo_door_set();
            return;
        }
        let Some(tr) = self.city.track.as_ref() else {
            println!("spider demo: no place");
            return;
        };
        let mid = (tr.line[0] + tr.line[1]) / 2.0;
        let way = tr.forward.with_y(0.0).normalize_or_zero();
        let left = Vec3::new(way.z, 0.0, -way.x);
        let mid = mid.with_y(self.floor_at(mid.x, mid.z, 3.0));
        if self.spiders.is_empty() && self.spawn_spider(mid, 0.0).is_err() {
            println!("spider demo: no spider");
            return;
        }
        // (the sun up, so it reads)
        self.flip_sun(0);
        let yaw = way.x.atan2(way.z);
        let ground = mid.y;
        match scene {
            0 => {
                let gap = mid + way * 12.0;
                for side in [1.0f32, -1.0] {
                    let c = gap + left * side * (1.5 + 0.2) + Vec3::Y * 1.5 + way * 4.0;
                    let half = Vec3::new(0.2, 1.5, 4.0);
                    let rot = Quat::from_rotation_y(yaw);
                    // (turned along the straight: a box of the town is square, so the straight's
                    // own axis is used, as the track runs along x or z)
                    let half = (rot * half).abs();
                    slab(self, c, half);
                }
                self.place_spider(0, mid, yaw, true);
                self.spiders[0].told = Some((way, 0.5));
                self.spider_demo.aim = Some(gap + way * 14.0);
                println!(
                    "spider demo: squeeze: gap at ({:.2}, {:.2}, {:.2}) along ({:.3}, {:.3}), 3 m wide; spider at ({:.2}, {:.2})",
                    gap.x, gap.y, gap.z, way.x, way.z, mid.x, mid.z
                );
            }
            1 => {
                let face = mid + way * 12.0;
                let half = (Quat::from_rotation_y(yaw) * Vec3::new(5.0, 6.0, 0.5)).abs();
                slab(self, face + way * 0.5 + Vec3::Y * 6.0, half);
                let up = -way;
                let ahead = Vec3::Y;
                let rot = Quat::from_mat3(&glam::Mat3::from_cols(up.cross(ahead), up, ahead));
                let centre = face - way * 0.69 + Vec3::Y * 1.6;
                self.spiders[0].climb.held = Some(true);
                self.pose_spider(0, centre, rot);
                self.spiders[0].told = Some((ahead, 0.0));
                self.spider_demo.go = Some(ahead);
                println!(
                    "spider demo: wall: face at ({:.2}, {:.2}, {:.2}) looking ({:.3}, {:.3}); spider at ({:.2}, {:.2}, {:.2})",
                    face.x, ground, face.z, -way.x, -way.z, centre.x, centre.y, centre.z
                );
            }
            2 => {
                // (the deck's underside over the street at x 41: found by a ray up from it)
                let x = 41.0;
                let h0 = self.city.half + city::HW_VERGE;
                // (the run of places along z where a ray up meets the deck's underside, 5.8 to 6.6 m
                // up: its middle)
                let mut hits: Vec<(f32, f32)> = Vec::new();
                for k in 0..120 {
                    let z = h0 - 10.0 + k as f32 * 0.5;
                    let ray = oxijolt::RayCast::new(
                        RVec3::new(x, 0.5, z),
                        oxijolt::Vec3::new(0.0, 12.0, 0.0),
                    );
                    if let Ok(Some(h)) = self.world.cast_ray(&ray, &QueryFilter::new()) {
                        let y = 0.5 + h.distance;
                        if (5.8..6.6).contains(&y) {
                            hits.push((z, y));
                        }
                    }
                }
                let under = (!hits.is_empty()).then(|| hits[hits.len() / 2]);
                println!("spider demo: the deck over {} places along z", hits.len());
                let Some((z0, y)) = under else {
                    println!("spider demo: no deck found");
                    return;
                };
                let start = Vec3::new(x, y - 0.69, z0 - 6.0);
                // (upside down, its front along +z)
                let rot = Quat::from_mat3(&glam::Mat3::from_cols(
                    (-Vec3::Y).cross(Vec3::Z),
                    -Vec3::Y,
                    Vec3::Z,
                ));
                self.spiders[0].climb.held = Some(true);
                self.pose_spider(0, start, rot);
                self.spiders[0].told = Some((Vec3::Z, 0.0));
                self.spider_demo.go = Some(Vec3::Z);
                // (a sedan under where it will be at 8 s)
                if let Some(old) = self.vehs.iter().position(|v| v.model == "sedan") {
                    let group = self.vehs[old].group;
                    if let Ok(file) = vehicle::load(&repo_root().join(vehicle::model_path("sedan")))
                    {
                        self.despawn_vehicle(old);
                        // (along its way, under where it lets go and lands)
                        let at = Vec3::new(x, self.floor_at(x, z0 + 1.5, 3.0) + 0.5, z0 + 1.5);
                        if let Ok(slot) =
                            self.spawn_vehicle("sedan", file, group, at, 0.0, false, None)
                        {
                            self.spider_demo.slot = Some(slot);
                        }
                    }
                }
                println!(
                    "spider demo: deck: underside {y:.2} m up over ({x:.1}, {:.1}); spider at ({:.2}, {:.2}, {:.2}) going +z",
                    z0, start.x, start.y, start.z
                );
            }
            _ => {
                // (40 m down the straight, clear of the start's gantry)
                let mid = mid + way * 40.0;
                let Some(old) = self.vehs.iter().position(|v| v.model == "sedan") else {
                    return;
                };
                let group = self.vehs[old].group;
                // (the mini: its driver sits by the glass, D-182's measure)
                let Ok(mut file) = vehicle::load(&repo_root().join(vehicle::model_path("mini")))
                else {
                    return;
                };
                crate::tune(&mut file);
                self.despawn_vehicle(old);
                let car = mid - way * 24.0 + left * 12.0;
                let Ok(slot) = self.spawn_vehicle(
                    "mini",
                    file,
                    group,
                    car.with_y(ground + 0.5),
                    yaw.to_degrees(),
                    false,
                    None,
                ) else {
                    return;
                };
                let (tx, rx) = mpsc::channel();
                drop(rx);
                let id = self.join(tx);
                self.set_name(id, "driver", None);
                if let Some(k) = self.players.iter().position(|p| p.id == id) {
                    let _ = self.enter_vehicle(k, slot);
                    self.vehs[slot].ign.run = ignition::Run::On;
                }
                self.spider_demo.driver = Some(id);
                self.spider_demo.slot = Some(slot);
                self.place_spider(0, mid, yaw + std::f32::consts::FRAC_PI_2, true);
                println!(
                    "spider demo: car: spider at ({:.2}, {:.2}, {:.2}); the car from ({:.2}, {:.2}) along ({:.3}, {:.3}), 12 m to the side",
                    mid.x, mid.y, mid.z, car.x, car.z, way.x, way.z
                );
            }
        }
    }

    /// `carfar` (D-182): the kill-rate measure's own scene (play's `attack_run`, start 1: its
    /// driver bitten at 17.8 s there) on a floor of its own far east of the town, drawn: a mini
    /// with a player at its wheel launched past the spider 12 m off at 20 km/h, braking at 4 s, its
    /// hand brake on from 7 s.
    fn spider_demo_far_set(&mut self, model: &'static str, k: f32) {
        let at = Vec3::new(1000.0, 0.0, -300.0);
        if slab(
            self,
            Vec3::new(at.x, -1.0, 0.0),
            Vec3::new(400.0, 1.0, 400.0),
        )
        .is_none()
        {
            return;
        }
        let Some(old) = self.vehs.iter().position(|v| v.model == "sedan") else {
            return;
        };
        let group = self.vehs[old].group;
        let Ok(mut file) = vehicle::load(&repo_root().join(vehicle::model_path(model))) else {
            return;
        };
        crate::tune(&mut file);
        self.despawn_vehicle(old);
        let Ok(slot) = self.spawn_vehicle(
            model,
            file,
            group,
            at + Vec3::new(-12.0, 0.6, -30.0),
            0.0,
            false,
            None,
        ) else {
            return;
        };
        if self.spiders.is_empty() && self.spawn_spider(at, 0.0).is_err() {
            return;
        }
        self.place_spider(
            0,
            at + Vec3::new(0.0, 0.0, k * 4.0),
            -std::f32::consts::FRAC_PI_2 + k * 0.6,
            true,
        );
        self.flip_sun(0);
        self.spider_demo.slot = Some(slot);
        let p = self.spiders[0].spider.torso_state(&self.world).0;
        println!(
            "spider demo: carfar: spider at ({:.2}, {:.2}, {:.2}); the {model} from ({:.2}, {:.2}) along +z, 12 m to the side",
            p.x,
            p.y,
            p.z,
            at.x - 12.0,
            at.z - 30.0
        );
    }

    /// D-208's scene on the far floor (`door`): `PLAY_TEAR_CAR` (a sedan) stopped, the spider
    /// `PLAY_TEAR_FROM` m (6) out from its driver's side, facing it.
    fn spider_demo_door_set(&mut self) {
        let at = Vec3::new(1000.0, 0.0, -300.0);
        if slab(
            self,
            Vec3::new(at.x, -1.0, 0.0),
            Vec3::new(400.0, 1.0, 400.0),
        )
        .is_none()
        {
            return;
        }
        let model: &'static str = Box::leak(
            std::env::var("PLAY_TEAR_CAR")
                .unwrap_or("sedan".into())
                .into_boxed_str(),
        );
        let from: f32 = std::env::var("PLAY_TEAR_FROM")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(6.0);
        let Some(old) = self.vehs.iter().position(|v| v.model == "sedan") else {
            return;
        };
        let group = self.vehs[old].group;
        let Ok(mut file) = vehicle::load(&repo_root().join(vehicle::model_path(model))) else {
            return;
        };
        crate::tune(&mut file);
        self.despawn_vehicle(old);
        let Ok(slot) = self.spawn_vehicle(model, file, group, at + Vec3::Y * 0.6, 0.0, false, None)
        else {
            return;
        };
        // (`PLAY_TEAR_HELD=1`: its doors' hinges never give, a door that holds for the film of the
        // ways in past it, D-208's ninth addition, as the measure's `TEAR_HELD`)
        if std::env::var("PLAY_TEAR_HELD").is_ok_and(|v| v.trim() == "1") {
            for p in self.vehs[slot].built.panels.iter_mut() {
                if p.id.starts_with("door") {
                    p.breaks = f32::INFINITY;
                    p.twist = f32::INFINITY;
                }
            }
        }
        if self.spiders.is_empty() && self.spawn_spider(at, 0.0).is_err() {
            return;
        }
        let half = self.vehs[slot].file.chassis.size[0] / 2.0;
        self.place_spider(
            0,
            at + Vec3::new(
                half + from,
                0.0,
                std::env::var("PLAY_TEAR_ALONG")
                    .ok()
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(0.5),
            ),
            -std::f32::consts::FRAC_PI_2,
            true,
        );
        self.flip_sun(0);
        self.spider_demo.slot = Some(slot);
        let p = self.spiders[0].spider.torso_state(&self.world).0;
        println!(
            "spider demo: door: spider at ({:.2}, {:.2}, {:.2}); the {model} stopped at ({:.2}, {:.2})",
            p.x, p.y, p.z, at.x, at.z
        );
    }

    /// The `door` scene as it runs: someone at the wheel from half a second in, the hand brake on;
    /// the spider berserk at the car from 1.5 s.
    fn spider_demo_door(&mut self, t: f32) {
        let Some(slot) = self.spider_demo.slot else {
            return;
        };
        if self.spider_demo.driver.is_none() && t >= 0.5 {
            let (tx, rx) = mpsc::channel();
            drop(rx);
            let id = self.join(tx);
            self.set_name(id, "driver", None);
            if let Some(k) = self.players.iter().position(|p| p.id == id) {
                let _ = self.enter_vehicle(k, slot);
                self.vehs[slot].ign.run = ignition::Run::On;
            }
            self.spider_demo.driver = Some(id);
            return;
        }
        let Some(id) = self.spider_demo.driver else {
            return;
        };
        if let Some(k) = self.players.iter().position(|p| p.id == id) {
            self.players[k].input.hb = true;
        }
        if (t - 1.5).abs() < DT / 2.0 && !self.spiders.is_empty() {
            self.spiders[0].told = None;
            crate::rage::set_berserk(self, 0, slot);
            println!("spider demo: berserk at the car");
        }
    }

    /// D-187's scenes on the far floor: `bite` (5), `eyes` (6), `climb` (8).
    fn spider_demo_d187(&mut self, scene: u8) {
        let at = Vec3::new(1000.0, 0.0, -300.0);
        if slab(
            self,
            Vec3::new(at.x, -1.0, 0.0),
            Vec3::new(400.0, 1.0, 400.0),
        )
        .is_none()
        {
            return;
        }
        if self.spiders.is_empty() && self.spawn_spider(at, 0.0).is_err() {
            return;
        }
        let day = std::env::var("PLAY_SPIDER_DEMO").is_ok_and(|v| v.contains("day"));
        if scene != 6 || day {
            self.flip_sun(0);
        }
        match scene {
            5 => {
                let Some(old) = self.vehs.iter().position(|v| v.model == "sedan") else {
                    return;
                };
                let group = self.vehs[old].group;
                let Ok(mut file) = vehicle::load(&repo_root().join(vehicle::model_path("sedan")))
                else {
                    return;
                };
                crate::tune(&mut file);
                self.despawn_vehicle(old);
                let Ok(slot) = self.spawn_vehicle(
                    "sedan",
                    file,
                    group,
                    at + Vec3::new(0.0, 0.6, 0.0),
                    0.0,
                    false,
                    None,
                ) else {
                    return;
                };
                self.spider_demo.slot = Some(slot);
                let (tx, rx) = mpsc::channel();
                drop(rx);
                let id = self.join(tx);
                self.set_name(id, "driver", None);
                if let Some(k) = self.players.iter().position(|p| p.id == id) {
                    let _ = self.enter_vehicle(k, slot);
                }
                self.spider_demo.driver = Some(id);
                self.den.tune.rip = false;
                if let Some(i) = self.vehs[slot]
                    .built
                    .panels
                    .iter()
                    .position(|p| p.id == "windscreen_rl")
                {
                    let c =
                        pose(&self.world, self.vehs[slot].built.panels[i].body).map_or(at, |p| p.0);
                    self.shatter(slot, i, c, json!({}));
                }
                // (the spider set down by it once the car has settled, `spider_demo_bite`)
                self.place_spider(0, at + Vec3::new(8.0, 0.0, -6.0), 0.0, true);
                self.spiders[0].told = Some((Vec3::Z, 0.0));
                let p = self.spiders[0].spider.torso_state(&self.world).0;
                println!(
                    "spider demo: bite: spider at ({:.2}, {:.2}, {:.2}); the sedan at ({:.2}, {:.2}), its driver's side glass broken",
                    at.x + 1.6,
                    p.y,
                    at.z - 0.5,
                    at.x,
                    at.z
                );
            }
            6 => {
                self.place_spider(0, at, std::f32::consts::PI, true);
                self.spiders[0].told = Some((-Vec3::Z, 0.0));
                let p = self.spiders[0].spider.torso_state(&self.world).0;
                println!(
                    "spider demo: eyes: spider at ({:.2}, {:.2}, {:.2}), facing -z, {}",
                    p.x,
                    p.y,
                    p.z,
                    if day { "day" } else { "night" }
                );
            }
            _ => {
                slab(
                    self,
                    at + Vec3::new(0.0, 3.0, 4.0),
                    Vec3::new(7.0, 3.0, 0.5),
                );
                self.place_spider(0, at, 0.0, true);
                self.spiders[0].told = Some((Vec3::Z, 0.4));
                let p = self.spiders[0].spider.torso_state(&self.world).0;
                println!(
                    "spider demo: climb: spider at ({:.2}, {:.2}, {:.2}), looking (0.00, 1.00), the wall's face 3.5 m ahead",
                    p.x, p.y, p.z
                );
            }
        }
    }

    /// `climbtown` (D-187's second addition): the spider in front of a building's wall, by day.
    fn spider_demo_climbtown(&mut self) {
        // (`PLAY_CLIMB_LOW=1`: a low building's wall, a roof behind it, D-187's fifth addition)
        let walls = if std::env::var("PLAY_CLIMB_LOW").is_ok_and(|v| v.trim() == "1") {
            crate::wall::town_low_walls(self, Vec3::ZERO, 3.2, 3.0, 6.5)
        } else {
            crate::wall::town_walls(self, Vec3::ZERO, 3.2, 7.0)
        };
        let k = std::env::var("PLAY_CLIMB_WALL")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .unwrap_or(0);
        println!("spider demo: {} plain walls found", walls.len());
        let Some(&(at, n)) = walls.get(k.min(walls.len().saturating_sub(1))) else {
            println!("spider demo: no wall");
            return;
        };
        if self.spiders.is_empty() && self.spawn_spider(at, 0.0).is_err() {
            return;
        }
        self.flip_sun(0);
        let look = -n.with_y(0.0).normalize_or_zero();
        let yaw = look.x.atan2(look.z);
        self.place_spider(0, at, yaw, true);
        self.spiders[0].told = Some((look, 0.0));
        self.spider_demo.wall_n = Some(n);
        let p = self.spiders[0].spider.torso_state(&self.world).0;
        println!(
            "spider demo: climbtown: spider at ({:.2}, {:.2}, {:.2}), looking ({:.3}, {:.3}), the wall's face 3.2 m ahead",
            p.x, p.y, p.z, look.x, look.z
        );
    }

    /// `carfar`'s driver: in and launched half a second on, then driven as in the measure.
    fn spider_demo_far(&mut self, t: f32) {
        let Some(slot) = self.spider_demo.slot else {
            return;
        };
        if self.spider_demo.driver.is_none() && t >= 0.5 {
            let (tx, rx) = mpsc::channel();
            drop(rx);
            let id = self.join(tx);
            self.set_name(id, "driver", None);
            if let Some(k) = self.players.iter().position(|p| p.id == id) {
                let _ = self.enter_vehicle(k, slot);
                self.vehs[slot].ign.run = ignition::Run::On;
            }
            self.spider_demo.driver = Some(id);
            let v = &self.vehs[slot];
            let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
                .chain(v.built.panels.iter().map(|p| p.body))
                .chain(v.seat.as_ref().map(|s| s.body))
                .collect();
            for b in bodies {
                if let Ok(mut b) = self.world.body_mut(b) {
                    b.activate();
                    let _ = b.set_linear_velocity((Vec3::Z * 20.0 / 3.6).into());
                }
            }
            self.spider_demo.from = self.tick;
            return;
        }
        let Some(id) = self.spider_demo.driver else {
            return;
        };
        let t = (self.tick - self.spider_demo.from) as f32 * DT;
        if let Some(k) = self.players.iter().position(|p| p.id == id) {
            self.players[k].input.f = if t < 4.0 {
                0.35
            } else if t < 7.0 {
                -1.0
            } else {
                0.0
            };
            self.players[k].input.hb = t >= 7.0;
        }
    }
}
