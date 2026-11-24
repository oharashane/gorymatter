//! Blood that lands (D-97; the owner after D-88's gore: "the new blood/gore is fantastic, im
//! even interested in more", and "comical is good"): blood on the cars that hit or run over
//! zombies, red tyre tracks from a wheel that rolls through blood, pools spreading under the
//! dead, footprints out of them, and the splatter behind a head shot or a shotgun blast.
//!
//! The page draws all of it. The server sends what the page cannot know cheaply:
//!
//! - **Behind a hit** (`spatter`): a round into a head (a zombie's, a dead player's or a
//!   player's), or a shotgun's pellet into flesh, carries on along its own ray past what it
//!   struck, through flesh, up to `SPATTER_REACH` m: the wall, the car or the ground there, the
//!   way that face looks, and, on a thing that moves, the object and the spot in its own frame
//!   (the page draws it there however the thing moves after).
//! - **The dead** (`lies_dead`): a zombie's death and a dead player's body send the object the
//!   pelvis is drawn by and the floor under it; the page spreads a pool there once it lies still.
//! - **Whose tyre** (`roadkill`): a crush, or a head crushed, names the vehicle and its wheel; a
//!   gib names the vehicle that did it; the vehicles' list names each one's objects and its
//!   wheels' (with the welcome, and whenever objects come or go).

use super::*;

/// How far past what a round struck its spatter can land, m.
pub(crate) const SPATTER_REACH: f32 = 3.0;

impl Game {
    /// A body has died: its pelvis (`pelvis`), for the page's pool under it once it lies still.
    pub(crate) fn lies_dead(&mut self, pelvis: BodyId) {
        let Some(obj) = self
            .objs
            .iter()
            .position(|o| o.alive && o.body == Some(pelvis))
        else {
            return;
        };
        let Some((at, _)) = pose(&self.world, pelvis) else {
            return;
        };
        let floor = self.floor_under(at);
        self.event("dead", at, json!({"obj": obj, "floor": floor}));
    }

    /// Where a round that struck at `at` along `dir` would carry the blood on to: the first
    /// solid thing within `SPATTER_REACH` m past it, flesh passed through. Its place and the way
    /// its face looks, and on a thing that moves its object and both in that object's frame
    /// (`obj`, `lat`, `ln`). Null when nothing is that near.
    pub(crate) fn behind(&self, at: Vec3, dir: Vec3) -> Value {
        let d = dir.normalize_or_zero();
        if d == Vec3::ZERO || !at.is_finite() {
            return Value::Null;
        }
        let from = at + d * 0.02;
        let ray = d * SPATTER_REACH;
        let layers = [
            oxijolt::ObjectLayer::NON_MOVING,
            oxijolt::ObjectLayer::MOVING,
            vehicle::PANEL,
            vehicle::CABIN,
        ];
        let cast = oxijolt::RayCast::new(v3(from), ray.into());
        let hit = self
            .world
            .cast_ray(&cast, &QueryFilter::new().object_layers(&layers))
            .ok()
            .flatten();
        // (a beam car is points and beams, no body a ray meets, D-39: its own ray)
        let beam = seats::nearest_beam_but(&self.beams, None, from, ray);
        let r = |v: Vec3| json!([v.x, v.y, v.z]);
        let far = hit.as_ref().map_or(f32::INFINITY, |h| h.distance);
        if let Some((car, s, p)) = beam.filter(|b| b.1 < far) {
            let (o, q) = self.beams[car].body.frame();
            let n = -d;
            let inv = q.inverse();
            return json!({"at": r(p), "n": r(n), "d": s, "obj": self.beams[car].obj,
                          "lat": r(inv * (p - o)), "ln": r(inv * n)});
        }
        let Some(h) = hit else {
            return Value::Null;
        };
        let p = from + ray * h.fraction;
        let n = Vec3::from(h.normal).normalize_or_zero();
        let mut e = json!({"at": r(p), "n": r(n), "d": h.distance});
        // (on a thing that moves, in its own frame: the page keeps it there)
        let moves = self
            .world
            .body(h.body)
            .is_ok_and(|b| b.motion_type() != MotionType::Static);
        if moves {
            if let (Some(obj), Some((o, q))) = (
                self.objs
                    .iter()
                    .position(|o| o.alive && o.body == Some(h.body)),
                pose(&self.world, h.body),
            ) {
                let inv = q.inverse();
                e["obj"] = json!(obj);
                e["lat"] = r(inv * (p - o));
                e["ln"] = r(inv * n);
            }
        }
        e
    }

    /// One shot's rounds (`hits`: on things, `players`: on players): those into a head, and
    /// with the shotgun (`pellets` over one) those into flesh, splatter what is behind them
    /// (`spatter`, one event for the shot).
    pub(crate) fn spatter_of(
        &mut self,
        hits: &[(BodyId, Vec3, Vec3)],
        players: &[(usize, Vec3, Vec3, wounds::Zone)],
        pellets: u32,
    ) {
        let shotgun = pellets > 1;
        let head_of = |b: &h::Body, x: BodyId| b.parts[h::HEAD] == x && !b.spec.parts[h::HEAD].cut;
        let mut rounds: Vec<(Vec3, Vec3)> = Vec::new();
        let mut head = false;
        for &(b, at, dir) in hits {
            let on_head = self.zombies.iter().any(|z| head_of(&z.body, b))
                || self.corpses.iter().any(|c| head_of(c, b));
            if on_head {
                head = true;
                rounds.push((at, dir));
            } else if shotgun && self.is_flesh(b) {
                rounds.push((at, dir));
            }
        }
        for &(_, at, dir, zone) in players {
            if zone == wounds::Zone::Head {
                head = true;
                rounds.push((at, dir));
            } else if shotgun {
                rounds.push((at, dir));
            }
        }
        let Some(&(first, dir)) = rounds.first() else {
            return;
        };
        let behind: Vec<Value> = rounds.iter().map(|&(at, d)| self.behind(at, d)).collect();
        let hits: Vec<Value> = rounds.iter().map(|(a, _)| json!([a.x, a.y, a.z])).collect();
        let floor = self.floor_under(first);
        self.event(
            "spatter",
            first,
            json!({"dir": [dir.x, dir.y, dir.z], "hits": hits, "behind": behind, "head": head,
                   "floor": floor}),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guns::Kind;
    use crate::guns::tests::{feet, put, shoot_at};

    /// A game with player 0 at (x, z) holding `gun` and a zombie `ahead` m in front of them
    /// along `yaw` (0: -z, -pi/2: +x), a second on.
    fn facing(x: f32, z: f32, yaw: f32, gun: Kind, ahead: f32) -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        put(&mut g, Vec3::new(x, 0.0, z));
        g.players[0].gun = Some(crate::guns::Gun::full(gun));
        g.players[0].slot = 1;
        g.players[0].input.yaw = yaw;
        let f = feet(&g);
        let look = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
        g.spawn_zombie(f + look * ahead, yaw).expect("a zombie");
        for _ in 0..60 {
            g.step();
        }
        g
    }

    /// The nearest wall within `most` m of (x, z) at chest height looking along `yaw`, by a ray.
    fn wall_ahead(g: &Game, x: f32, z: f32, yaw: f32, most: f32) -> Option<f32> {
        let d = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
        let y = g.floor_at(x, z, 2.5) + 1.5;
        let ray = oxijolt::RayCast::new(RVec3::new(x, y, z), (d * most).into());
        let layers = [oxijolt::ObjectLayer::NON_MOVING];
        g.world
            .cast_ray(&ray, &QueryFilter::new().object_layers(&layers))
            .ok()
            .flatten()
            .map(|h| h.distance)
    }

    /// A spot in the town under the open sky 7 to 8.5 m from a wall, the wall straight ahead
    /// along one of the four ways and flat for a metre either side: (x, z, yaw, its distance).
    fn before_a_wall(g: &Game) -> (f32, f32, f32, f32) {
        let open = |x: f32, z: f32| {
            let y = g.floor_at(x, z, 2.5);
            let up = oxijolt::RayCast::new(
                RVec3::new(x, y + 1.0, z),
                oxijolt::Vec3::new(0.0, 30.0, 0.0),
            );
            let layers = [oxijolt::ObjectLayer::NON_MOVING];
            !g.in_solid(Vec3::new(x, y + 1.0, z))
                && g.world
                    .cast_ray(&up, &QueryFilter::new().object_layers(&layers))
                    .ok()
                    .flatten()
                    .is_none()
        };
        // (the middle of the town first, as it was; then all of it, D-140: the walls it found in
        // the middle were the auto shop's and the hospital's, moved to the north district)
        let all = (0..400)
            .map(|i| (-60.0 + (i % 20) as f32 * 6.0, -60.0 + (i / 20) as f32 * 6.0))
            .chain((0..44 * 44).map(|i| {
                (
                    -130.0 + (i % 44) as f32 * 6.0,
                    -130.0 + (i / 44) as f32 * 6.0,
                )
            }));
        for (x, z) in all {
            if !open(x, z) {
                continue;
            }
            for k in 0..4 {
                let yaw = k as f32 * std::f32::consts::FRAC_PI_2;
                let (sx, sz) = (yaw.cos(), -yaw.sin());
                let Some(w) = wall_ahead(g, x, z, yaw, 9.0).filter(|w| *w > 7.0 && *w < 8.5) else {
                    continue;
                };
                let flat = [-1.0f32, 1.0].iter().all(|s| {
                    wall_ahead(g, x + sx * s, z + sz * s, yaw, 9.0)
                        .is_some_and(|v| (v - w).abs() < 0.05)
                });
                if flat {
                    return (x, z, yaw, w);
                }
            }
        }
        panic!("no wall in the town 7 to 8.5 m from a spot under the sky");
    }

    fn spatters(g: &Game) -> Vec<Value> {
        g.events
            .iter()
            .filter(|e| e["k"] == "spatter")
            .cloned()
            .collect()
    }

    /// D-97: a head shot at a zombie standing before a wall splatters the wall behind it, along
    /// the round's own ray: the spot on the wall, its face looking back at the gun.
    #[test]
    fn a_head_shot_splatters_the_wall_behind() {
        let probe = Game::new(1987, &repo_root()).expect("a game");
        let (x, z, yaw, wall) = before_a_wall(&probe);
        drop(probe);
        for kind in [Kind::Pistol, Kind::Shotgun] {
            let mut g = facing(x, z, yaw, kind, wall - 1.2);
            let zb = g.zombies.len() - 1;
            let head = State::read(&g.world, &g.zombies[zb].body).pos[h::HEAD];
            g.events.clear();
            shoot_at(&mut g, head);
            let s = spatters(&g);
            let e = s.first().unwrap_or_else(|| {
                panic!(
                    "the {} at the head made no spatter: {:?}",
                    kind.spec().name,
                    g.events.iter().map(|e| e["k"].clone()).collect::<Vec<_>>()
                )
            });
            let behind: Vec<&Value> = e["behind"]
                .as_array()
                .expect("behind")
                .iter()
                .filter(|b| !b.is_null())
                .collect();
            let hits = e["hits"].as_array().map_or(0, |h| h.len());
            let eye = feet(&g) + Vec3::Y * (HEIGHT - 0.18);
            let v = |j: &Value| {
                Vec3::new(
                    j[0].as_f64().unwrap_or(0.0) as f32,
                    j[1].as_f64().unwrap_or(0.0) as f32,
                    j[2].as_f64().unwrap_or(0.0) as f32,
                )
            };
            let first = behind.first().expect("a spot behind");
            let (at, n) = (v(&first["at"]), v(&first["n"]));
            let back = (eye - at).normalize();
            eprintln!(
                "SPATTER {} from ({x:.1}, {z:.1}) looking along yaw {yaw:.2}, the wall {wall:.1} m off: {} rounds into flesh, {} with a spot behind; the first {:.2} m past its hit, \
                 {:.1} m from the gun, its face {:.0}° from looking back at the gun; head {}",
                kind.spec().name,
                hits,
                behind.len(),
                first["d"].as_f64().unwrap_or(-1.0),
                (at - eye).length(),
                n.dot(back).clamp(-1.0, 1.0).acos().to_degrees(),
                e["head"]
            );
            // (what one round's look behind costs the server: a ray and, on a thing that moves,
            // its object found)
            let t0 = std::time::Instant::now();
            let d = (at - eye).normalize();
            for _ in 0..1000 {
                std::hint::black_box(g.behind(eye + d * 5.0, d));
            }
            eprintln!(
                "SPATTER {}: the look behind a round, {:.1} µs each (1000)",
                kind.spec().name,
                t0.elapsed().as_secs_f64() * 1000.0
            );
            assert!(e["head"] == true, "a head shot");
            assert!(
                n.dot(back) > 0.5,
                "the wall's face looks back toward the gun"
            );
            assert!(
                ((at - eye).length() - wall).abs() < 1.0,
                "the spot is on the wall, {wall:.1} m off"
            );
        }
    }

    /// D-97: the shotgun's pellets into a zombie's chest splatter what is behind them too; a
    /// pistol round to the chest does not.
    #[test]
    fn the_shotgun_splatters_and_a_pistol_to_the_chest_does_not() {
        let probe = Game::new(1987, &repo_root()).expect("a game");
        let (x, z, yaw, wall) = before_a_wall(&probe);
        drop(probe);
        let mut counts = Vec::new();
        for kind in [Kind::Shotgun, Kind::Pistol] {
            let mut g = facing(x, z, yaw, kind, wall - 1.2);
            let zb = g.zombies.len() - 1;
            let chest = State::read(&g.world, &g.zombies[zb].body).pos[h::CHEST];
            g.events.clear();
            shoot_at(&mut g, chest);
            let s = spatters(&g);
            let n = s.first().map_or(0, |e| {
                e["behind"]
                    .as_array()
                    .map_or(0, |b| b.iter().filter(|b| !b.is_null()).count())
            });
            eprintln!(
                "SPATTER {} at the chest: {} events, {} spots behind",
                kind.spec().name,
                s.len(),
                n
            );
            counts.push((kind, s.len(), n));
        }
        assert!(
            counts[0].1 == 1 && counts[0].2 >= 3,
            "the shotgun's pellets: {counts:?}"
        );
        assert!(counts[1].1 == 0, "a pistol round to the chest: {counts:?}");
    }

    /// D-97: a zombie's death tells the page the object its pelvis is drawn by and the floor
    /// under it, once; the welcome names each zombie part and each vehicle's objects and wheels.
    #[test]
    fn the_dead_and_the_wheels_are_told() {
        let mut g = facing(-39.0, -26.0, 0.0, Kind::Pistol, 4.0);
        let zb = g.zombies.len() - 1;
        let pelvis = g.zombies[zb].body.parts[h::PELVIS];
        // (the object, before the cut rebuilds the body under it)
        let obj = g
            .objs
            .iter()
            .position(|o| o.alive && o.body == Some(pelvis));
        let head = State::read(&g.world, &g.zombies[zb].body).pos[h::HEAD];
        g.events.clear();
        shoot_at(&mut g, head);
        for _ in 0..5 {
            g.step();
        }
        let dead: Vec<&Value> = g.events.iter().filter(|e| e["k"] == "dead").collect();
        eprintln!(
            "DEAD events {}: {:?}; the pelvis's object {obj:?}",
            dead.len(),
            dead
        );
        assert_eq!(dead.len(), 1, "one death told");
        assert_eq!(dead[0]["obj"].as_u64().map(|o| o as usize), obj);
        assert!(dead[0]["floor"].is_number());
        let w: Value = serde_json::from_str(&g.welcome(0)).expect("the welcome");
        let feet_named = w["objs"]
            .as_array()
            .expect("objs")
            .iter()
            .filter(|o| o["parts"][0]["c"]["part"] == "foot_l")
            .count();
        let vehicles = w["vehicles"].as_array().expect("vehicles");
        let mut wheels = 0;
        for v in vehicles {
            for id in v["wheels"].as_array().expect("wheels") {
                let id = id.as_u64().expect("a wheel object") as usize;
                assert!(
                    v["objs"]
                        .as_array()
                        .expect("objs")
                        .iter()
                        .any(|o| o.as_u64() == Some(id as u64)),
                    "a wheel is one of its vehicle's objects"
                );
                assert_eq!(
                    g.objs[id].parts[0].kind, "cyl",
                    "a wheel is drawn as a cylinder"
                );
                wheels += 1;
            }
        }
        eprintln!(
            "WELCOME: {feet_named} zombies' left feet named; {} vehicles, {wheels} wheels",
            vehicles.len()
        );
        assert!(feet_named >= g.zombies.len(), "every zombie's foot named");
        assert!(wheels >= 2 * vehicles.len(), "every vehicle's wheels");
    }
}
