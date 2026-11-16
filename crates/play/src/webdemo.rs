//! For pictures (D-184), `PLAY_WEBS_DEMO=scene[,secs]`: `secs` s (20 unless given) after the first
//! player is in, the sun up so it reads, on the race track's main straight (flat, open) unless
//! said:
//!
//! - `spin`: the town's first spider where it is, in its alley, its webs taken away and the first
//!   player put 80 m from it (a spider within 50 m of a player hunts): it goes to a place across its
//!   alley and spins.
//! - `stuck`: a web across a 4 m gap between two walls; a player ("stuck") with the sword lit
//!   walks into it from 5 m off and is held; from 6 s they swing the sword round five times, 100
//!   degrees either side in half a second each, their look from low to high (`SWINGS`), and walk on.
//! - `car`: a web across a 6 m gap; a sedan with a driver ("driver") 25 m short of it, set going at
//!   40 km/h 2 s on, the gas shut.
//! - `bike`: the same, a motorbike at 25 km/h from 15 m short of it.
//! - `bat`: a web across a 6 m gap, the town's first spider 3.2 m short of it facing it, the first
//!   player put 80 m off; at 1 s a bat let out 1 m short of it just under its lowest strand
//!   (0.6 m up), flying at it.
//!
//! Each prints `webs demo:` lines with where things are, for the film's camera.

use super::*;

/// The stuck player's swings: their look up by this much in each (radians).
pub(crate) const SWINGS: [f32; 5] = [-0.8, -0.4, 0.0, 0.4, 0.8];

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct WebsDemo {
    first_in: Option<u64>,
    made: bool,
    from: u64,
    scene: u8,
    /// The web's middle and the way into it; the demo's player; the car; the bat; when last said.
    at: Vec3,
    way: Vec3,
    who: Option<u32>,
    slot: Option<usize>,
    bat: Option<usize>,
    said: u64,
    /// The car's or the bike's speed when it is set going (km/h).
    kmh: f32,
}

impl Game {
    pub(crate) fn webs_demo(&mut self) {
        static ASKED: std::sync::OnceLock<Option<(u8, f32)>> = std::sync::OnceLock::new();
        let Some((scene, secs)) = *ASKED.get_or_init(|| {
            let v = std::env::var("PLAY_WEBS_DEMO").ok()?;
            let mut it = v.split(',');
            let scene = match it.next()?.trim() {
                "spin" => 0,
                "stuck" => 1,
                "car" => 2,
                "bike" => 3,
                "bat" => 4,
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
        let first = *self.webs_demo.first_in.get_or_insert(self.tick);
        if !self.webs_demo.made {
            if ((self.tick - first) as f32) < secs / DT {
                return;
            }
            self.webs_demo.made = true;
            self.webs_demo.scene = scene;
            self.webs_demo.from = self.tick;
            self.webs_demo_set(scene);
            return;
        }
        let d = self.webs_demo;
        let t = (self.tick - d.from) as f32 * DT;
        let k = d
            .who
            .and_then(|id| self.players.iter().position(|p| p.id == id));
        match (d.scene, k) {
            (1, Some(k)) => {
                // (W into the web, the sword lit; at 6 s swung round and on)
                let yaw0 = (-d.way.x).atan2(-d.way.z);
                let i = &mut self.players[k].input;
                i.f = 1.0;
                i.grab = true;
                // (five swings round, left to right and back, from low to high)
                let n = ((t - 6.0) / 0.5).floor();
                i.pitch = SWINGS[(n.clamp(0.0, 4.0)) as usize];
                i.yaw = if (0.0..5.0).contains(&n) {
                    let q = (t - 6.0) / 0.5 - n;
                    let q = if n as u32 % 2 == 0 { q } else { 1.0 - q };
                    yaw0 + (100.0 - 200.0 * q).to_radians()
                } else {
                    yaw0
                };
            }
            (2 | 3, Some(k)) => self.players[k].input.f = 0.0,
            _ => {}
        }
        // (the car or the bike set going 2 s on, the sky lit by then)
        if let (2 | 3, Some(slot), true) = (d.scene, d.slot, (t - 2.0).abs() < DT / 2.0) {
            let v = &self.vehs[slot];
            let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
                .chain(v.built.panels.iter().map(|p| p.body))
                .chain(v.seat.as_ref().map(|s| s.body))
                .chain(
                    self.riders
                        .iter()
                        .filter(|r| r.car == crate::seats::Car::Jolt(slot))
                        .filter_map(|r| r.seat.as_ref().map(|s| s.body)),
                )
                .collect();
            for b in bodies {
                if let Ok(mut b) = self.world.body_mut(b) {
                    b.activate();
                    let _ = b.set_linear_velocity((d.way * d.kmh / 3.6).into());
                }
            }
            println!("webs demo: set going at {} km/h", d.kmh);
        }
        if d.scene == 4 && d.bat.is_none() && t >= 1.0 {
            let bat = (0..self.bats.list.len()).find(|&b| {
                matches!(
                    self.bats.list[b].doing,
                    crate::bats::Doing::Hang | crate::bats::Doing::Inside
                )
            });
            if let (Some(b), Some(w)) = (bat, self.webs.list.last()) {
                let s = &w.strands[0];
                let p = s.a.lerp(s.b, 0.4) - Vec3::Y * 0.03;
                self.bat_flung(b, p - d.way, d.way * 6.0);
                self.webs_demo.bat = Some(b);
                println!(
                    "webs demo: a bat let out at ({:.2}, {:.2}, {:.2})",
                    p.x, p.y, p.z
                );
            }
        }
        if self.tick >= d.said + 30 {
            self.webs_demo.said = self.tick;
            self.webs_demo_say(t);
        }
    }

    /// Where the scene's thing is now and what holds it, for the film's camera.
    fn webs_demo_say(&self, t: f32) {
        let d = self.webs_demo;
        let what = match d.scene {
            0 | 4 => self
                .spiders
                .first()
                .map(|s| s.spider.torso_state(&self.world).0),
            1 => d.who.and_then(|id| {
                let p = self.players.iter().find(|p| p.id == id)?;
                Some(Vec3::from(
                    self.world.character(p.character?).ok()?.position(),
                ))
            }),
            _ => d
                .slot
                .and_then(|s| pose(&self.world, self.vehs[s].built.chassis))
                .map(|p| p.0),
        };
        let Some(p) = what else {
            return;
        };
        let (laid, holding, parted) = self.webs.list.iter().fold((0, 0, 0), |n, w| {
            w.strands.iter().fold(n, |(l, h, g), s| {
                (
                    l + s.laid as usize,
                    h + (s.on.is_some() && s.parted.is_none()) as usize,
                    g + s.parted.is_some() as usize,
                )
            })
        });
        println!(
            "webs demo: {t:.1} s: at ({:.2}, {:.2}, {:.2}), strands laid {laid}, holding {holding}, parted {parted}{}",
            p.x,
            p.y,
            p.z,
            d.bat.map_or(String::new(), |b| format!(
                ", the bat {:?}",
                self.bats.list[b].doing
            ))
        );
    }

    /// A web across a `gap` m gap between two walls 4 m tall on the straight, `ahead` m along it
    /// from its middle, for spider `i`: its middle, and the way along the straight.
    fn webs_demo_web(&mut self, gap: f32, ahead: f32, i: usize) -> Option<(Vec3, Vec3)> {
        let tr = self.city.track.as_ref()?;
        let mid = (tr.line[0] + tr.line[1]) / 2.0;
        let way = tr.forward.with_y(0.0).normalize_or_zero();
        let left = Vec3::new(way.z, 0.0, -way.x);
        let c = mid + way * ahead;
        let c = c.with_y(self.floor_at(c.x, c.z, 3.0));
        let yaw = way.x.atan2(way.z);
        for side in [1.0f32, -1.0] {
            let half = (Quat::from_rotation_y(yaw) * Vec3::new(0.5, 2.0, 3.0)).abs();
            crate::spiderdemo::slab(
                self,
                c + left * side * (gap / 2.0 + 0.5) + Vec3::Y * 2.0,
                half,
            )?;
        }
        let l: Vec<Vec3> = crate::webs::WEB_HEIGHTS
            .iter()
            .map(|&h| c + left * gap / 2.0 + Vec3::Y * h)
            .collect();
        let r: Vec<Vec3> = crate::webs::WEB_HEIGHTS
            .iter()
            .map(|&h| c - left * gap / 2.0 + Vec3::Y * h)
            .collect();
        self.make_web(i, &crate::webs::web_pattern(&l, &r, c.y), true);
        Some((c, way))
    }

    /// The first player stood `d` m from `at`, on the ground there (out of a spider's hunt).
    fn webs_demo_away(&mut self, at: Vec3, d: f32) {
        let p = at + Vec3::new(d * 0.6, 0.0, d * 0.8);
        let floor = self.floor_at(p.x, p.z, 30.0);
        if let Some(cid) = self.players.first().and_then(|p| p.character)
            && let Ok(mut c) = self.world.character_mut(cid)
        {
            let _ = c.set_position(v3(p.with_y(floor + 0.05)));
        }
    }

    fn webs_demo_set(&mut self, scene: u8) {
        self.flip_sun(0);
        if self.spiders.is_empty() {
            println!("webs demo: no spider");
            return;
        }
        match scene {
            0 => {
                let p = self.spiders[0].spider.torso_state(&self.world).0;
                self.webs_demo_away(p, 80.0);
                // (what it spun since the server started goes: it spins again, filmed)
                while let Some(w) = self.webs.list.iter().position(|w| w.spider == 0) {
                    self.drop_web(w);
                }
                self.spiders[0].spin = None;
                let sites = self.web_sites(0);
                println!(
                    "webs demo: spin: spider at ({:.2}, {:.2}, {:.2}), {} places across its alley{}",
                    p.x,
                    p.y,
                    p.z,
                    sites.len(),
                    sites.first().map_or(String::new(), |s| format!(
                        ", the first from ({:.2}, {:.2}, {:.2}) to ({:.2}, {:.2}, {:.2})",
                        s[0].0.x, s[0].0.y, s[0].0.z, s[0].1.x, s[0].1.y, s[0].1.z
                    ))
                );
            }
            1 => {
                let Some((c, way)) = self.webs_demo_web(4.0, 30.0, 0) else {
                    return;
                };
                let (tx, rx) = mpsc::channel();
                std::mem::forget(rx);
                let id = self.join(tx);
                self.set_name(id, "stuck", None);
                let Some(k) = self.players.iter().position(|p| p.id == id) else {
                    return;
                };
                self.give_wand(k, Tool::Sword);
                let start = c - way * 5.0;
                if let Some(cid) = self.players[k].character
                    && let Ok(mut ch) = self.world.character_mut(cid)
                {
                    let _ = ch.set_position(v3(start.with_y(c.y + 0.05)));
                }
                self.webs_demo.who = Some(id);
                self.webs_demo.at = c;
                self.webs_demo.way = way;
                println!(
                    "webs demo: stuck: web at ({:.2}, {:.2}, {:.2}) across ({:.3}, {:.3}); player from ({:.2}, {:.2}, {:.2})",
                    c.x, c.y, c.z, way.x, way.z, start.x, start.y, start.z
                );
            }
            2 | 3 => {
                let Some((c, way)) = self.webs_demo_web(6.0, 30.0, 0) else {
                    return;
                };
                let (model, kmh, back) = if scene == 2 {
                    ("sedan", 40.0, 25.0)
                } else {
                    ("motorbike", 25.0, 15.0)
                };
                let Some(old) = self.vehs.iter().position(|v| v.model == "sedan") else {
                    return;
                };
                let group = self.vehs[old].group;
                let Ok(mut file) = vehicle::load(&repo_root().join(vehicle::model_path(model)))
                else {
                    return;
                };
                crate::tune(&mut file);
                self.despawn_vehicle(old);
                let start = c - way * back;
                let Ok(slot) = self.spawn_vehicle(
                    model,
                    file,
                    group,
                    start.with_y(c.y + 0.6),
                    way.x.atan2(way.z).to_degrees(),
                    false,
                    None,
                ) else {
                    return;
                };
                let (tx, rx) = mpsc::channel();
                std::mem::forget(rx);
                let id = self.join(tx);
                self.set_name(id, "driver", None);
                if let Some(k) = self.players.iter().position(|p| p.id == id) {
                    let _ = self.enter_vehicle(k, slot);
                    self.vehs[slot].ign.run = ignition::Run::On;
                }
                self.webs_demo.kmh = kmh;
                self.webs_demo.who = Some(id);
                self.webs_demo.slot = Some(slot);
                self.webs_demo.at = c;
                self.webs_demo.way = way;
                println!(
                    "webs demo: {}: web at ({:.2}, {:.2}, {:.2}) across ({:.3}, {:.3}); the {model} from ({:.2}, {:.2}, {:.2}) at {kmh} km/h",
                    if scene == 2 { "car" } else { "bike" },
                    c.x,
                    c.y,
                    c.z,
                    way.x,
                    way.z,
                    start.x,
                    start.y,
                    start.z
                );
            }
            _ => {
                let Some((c, way)) = self.webs_demo_web(6.0, 30.0, 0) else {
                    return;
                };
                let s = &self.webs.list[self.webs.list.len() - 1].strands[0];
                let p = s.a.lerp(s.b, 0.4) - Vec3::Y * 0.03;
                // (its lair here: no alley near to go off and spin in)
                self.spiders[0].wits.lair = c;
                self.place_spider(0, p - way * 3.2, way.x.atan2(way.z), true);
                self.spiders[0].told = None;
                self.webs_demo_away(c, 80.0);
                self.webs_demo.at = c;
                self.webs_demo.way = way;
                println!(
                    "webs demo: bat: web at ({:.2}, {:.2}, {:.2}) across ({:.3}, {:.3}); spider at ({:.2}, {:.2})",
                    c.x,
                    c.y,
                    c.z,
                    way.x,
                    way.z,
                    p.x - way.x * 3.2,
                    p.z - way.z * 3.2
                );
            }
        }
    }
}
