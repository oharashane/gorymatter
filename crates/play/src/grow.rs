//! The outskirts in the game (D-54; `city/grow.rs` lays them out): the band's ground round the
//! town's, the off-road ground's surfaces as meshes, each with its grip (the friction its body
//! gives a tyre, Jolt combining it with the tyre's own; the beam cars' wheels read it too,
//! `gmat::beam`), and the freight yard's loose things (pallets, crates, cartons, drums),
//! asleep until something touches them.

use super::*;

impl Game {
    pub(crate) fn make_outskirts(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // the band's ground past the town's own, out under the highway and past the wall: four
        // boxes round it (the town's ground body stays the size it was, `city::TOWN_GROUND`)
        let (a, b) = (
            self.city.half + city::TOWN_GROUND,
            self.city.half + city::GROUND_PAST,
        );
        let (m, w) = ((a + b) / 2.0, (b - a) / 2.0);
        for (c, h) in [
            (Vec3::new(m, -1.0, 0.0), Vec3::new(w, 1.0, b)),
            (Vec3::new(-m, -1.0, 0.0), Vec3::new(w, 1.0, b)),
            (Vec3::new(0.0, -1.0, m), Vec3::new(a, 1.0, w)),
            (Vec3::new(0.0, -1.0, -m), Vec3::new(a, 1.0, w)),
        ] {
            self.world.create_body(
                &Shape::new_box(h.into())?,
                &BodySettings::new_static().position(v3(c)).friction(0.9),
            )?;
        }
        let mut grounds = 0;
        // (not the race track's grass and gravel, made at the first step with the track, D-129)
        for p in &self.city.parts[..self.city.parts.len() - self.city.track_parts] {
            let city::Part::Surface { v, t, s, .. } = p else {
                continue;
            };
            let Some(grip) = city::grip(s) else {
                continue;
            };
            let o = v.iter().fold(Vec3::ZERO, |a, p| a + Vec3::from(*p)) / v.len() as f32;
            let pts: Vec<oxijolt::Vec3> = v.iter().map(|p| (Vec3::from(*p) - o).into()).collect();
            let (shape, dropped) = Shape::new_mesh(&pts, t)?;
            if !dropped.is_empty() {
                eprintln!(
                    "play: the {s} ground lost {} of {} triangles ({:.1} m2)",
                    dropped.count(),
                    t.len(),
                    dropped.area()
                );
            }
            self.world.create_body(
                &shape,
                &BodySettings::new_static().position(v3(o)).friction(grip),
            )?;
            grounds += 1;
        }
        let mut made = 0;
        // (each from its file by name, D-127: pallets, crates, cartons and drums)
        for l in self.city.loose.clone() {
            self.spawn_loose(l.file, l.at, Quat::from_rotation_y(l.yaw), &l.dims, false)?;
            made += 1;
        }
        println!("play: the outskirts: {grounds} off-road surfaces, {made} loose things");
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The car a test drives: a Jolt car's slot, or a beam car's.
    #[derive(Clone, Copy)]
    pub(crate) enum Car {
        Jolt(usize),
        Beam(usize),
    }

    /// Where its middle is, how it is turned, its speed forward (m/s), its engine against its
    /// red line.
    fn read(g: &Game, car: Car) -> (Vec3, Quat, f32, f32) {
        match car {
            Car::Jolt(slot) => {
                let v = &g.vehs[slot];
                let (p, r) =
                    pose(&g.world, v.built.chassis).unwrap_or((Vec3::ZERO, Quat::IDENTITY));
                let vel = g
                    .world
                    .body(v.built.chassis)
                    .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
                (p, r, vel.dot(r * Vec3::Z), v.revs / v.file.engine.rpm[1])
            }
            Car::Beam(c) => {
                let b = &g.beams[c].body;
                let (p, r) = b.frame();
                let rpm = if b.gear == 0 {
                    b.rpm
                } else {
                    b.rpm_in(b.gear).max(b.drive.idle)
                };
                (p, r, b.forward_speed(), rpm / b.drive.redline)
            }
        }
    }

    /// A game with player 0 in a fresh `model` set down at (x, z) on the ground there, facing
    /// `heading` degrees (0 along +z, 90 along +x), in first, half a second on.
    pub(crate) fn at_the_wheel(model: &str, x: f32, z: f32, heading: f32) -> (Game, Car) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        std::mem::forget(_rx);
        g.join(tx);
        let at = Vec3::new(x, g.floor_at(x, z, 40.0) + 0.02, z);
        let car = if let Some(c) = g.beams.iter().position(|b| b.model == model) {
            g.reset_beam(c, at, heading.to_radians());
            g.enter_beam_running(0, c);
            Car::Beam(c)
        } else {
            // (the cars made at the first step, D-110, D-109, D-111, D-117)
            if !g.vehs.iter().any(|v| v.model == model) {
                g.step();
            }
            let slot = g.vehs.iter().position(|v| v.model == model).expect("one");
            let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
            tune(&mut file);
            g.despawn_vehicle(slot);
            g.spawn_vehicle(model, file, group, at, heading, false, None)
                .unwrap();
            g.enter_running(0, slot).expect("in it");
            match g.players[0].mode {
                Mode::Drive { veh } => Car::Jolt(veh),
                _ => panic!("not driving"),
            }
        };
        for _ in 0..30 {
            g.step();
        }
        (g, car)
    }

    /// What a drive did: how many of its marks it passed, where it stopped for good (stuck:
    /// under a metre in 5 s with the gas on) or rolled over, its time, its highest point.
    #[derive(Debug)]
    pub(crate) struct Run {
        pub passed: usize,
        pub of: usize,
        pub stuck: Option<Vec3>,
        pub rolled: bool,
        pub secs: f32,
        top: f32,
        at: Vec3,
        /// Its middle's height at the start.
        from: f32,
    }

    /// Drives `car` along `path` (marks on the ground), steering at the line a few metres
    /// ahead and holding `kmh` on the gas (eased off near the red line, as a driver does when
    /// the wheels spin; S when too fast), for at most `secs`. A mark is passed within 3 m of it
    /// or once past it along the line.
    pub(crate) fn drive(g: &mut Game, car: Car, path: &[Vec3], kmh: f32, secs: f32) -> Run {
        // the line every metre
        let mut line: Vec<(Vec3, usize)> = Vec::new();
        for (k, w) in path.windows(2).enumerate() {
            let n = (w[1] - w[0]).with_y(0.0).length().ceil().max(1.0) as usize;
            for i in 0..n {
                line.push((w[0].lerp(w[1], i as f32 / n as f32), k + 1));
            }
        }
        line.push((*path.last().unwrap(), path.len() - 1));
        let mut near = 0usize;
        let mut passed = 0usize;
        let mut track: VecDeque<Vec3> = VecDeque::new();
        let mut run = Run {
            passed: 0,
            of: path.len() - 1,
            stuck: None,
            rolled: false,
            secs: 0.0,
            top: f32::MIN,
            at: Vec3::ZERO,
            from: read(g, car).0.y,
        };
        let ticks = (secs / DT) as usize;
        for t in 0..ticks {
            let (p, r, speed, revs) = read(g, car);
            run.top = run.top.max(p.y);
            run.at = p;
            // the nearest point of the line from where it was, forward
            let flat = |q: Vec3| (q - p).with_y(0.0).length();
            let to = (near + 40).min(line.len());
            if let Some(k) = (near..to).min_by(|&a, &b| flat(line[a].0).total_cmp(&flat(line[b].0)))
            {
                near = k;
            }
            while passed + 1 < path.len() {
                let (m, next) = (path[passed + 1], path.get(passed + 2).copied());
                let along = next.map_or(m - path[passed], |n| n - m).with_y(0.0);
                if flat(m) < 3.0
                    || (p - m).with_y(0.0).dot(along) > 0.0 && line[near].1 > passed + 1
                {
                    passed += 1;
                } else {
                    break;
                }
            }
            if passed + 1 >= path.len() {
                break;
            }
            let ahead = line[(near + 6 + (speed.abs() * 0.6) as usize).min(line.len() - 1)].0;
            let f = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
            let want = (ahead - p).with_y(0.0).normalize_or_zero();
            let err = f.cross(want).y.atan2(f.dot(want));
            let input = &mut g.players[0].input;
            input.s = (-err / 0.35).clamp(-1.0, 1.0);
            let kmh_now = speed * 3.6;
            let mut gas = (0.4 + 0.12 * (kmh - kmh_now)).clamp(0.0, 1.0);
            if revs > 0.85 {
                gas = gas.min(0.45);
            }
            input.f = if kmh_now > kmh + 8.0 { -0.6 } else { gas };
            g.step();
            if (r * Vec3::Y).y < 0.3 {
                run.rolled = true;
                break;
            }
            track.push_back(p);
            if track.len() > 300 {
                track.pop_front();
                if (track[0] - p).length() < 1.0 {
                    run.stuck = Some(p);
                    break;
                }
            }
            run.secs = (t + 1) as f32 * DT;
        }
        g.players[0].input.f = 0.0;
        g.players[0].input.s = 0.0;
        run.passed = passed;
        run
    }

    pub(crate) fn on(g: &Game, x: f32, z: f32) -> Vec3 {
        Vec3::new(x, g.floor_at(x, z, 40.0), z)
    }

    pub(crate) fn said(r: &Run) -> String {
        format!(
            "{} of {} marks in {:.1} s{}{}, its middle at most {:.1} m over where it started, ended at ({:.0}, {:.0})",
            r.passed,
            r.of,
            r.secs,
            r.stuck.map_or(String::new(), |p| format!(
                ", stuck at ({:.0}, {:.0}) {:.1} m over the start",
                p.x,
                p.z,
                p.y - r.from
            )),
            if r.rolled { ", rolled over" } else { "" },
            r.top - r.from,
            r.at.x,
            r.at.z
        )
    }

    #[test]
    fn up_the_mesa_rear_drive_and_all_wheels() {
        // from standing, 3 m short of the foot of the mesa's north face (27 degrees, loose
        // dirt), up it in first: the sedan drives its rear wheels, the jeep and the v4 jeep
        // all four; and the sedan up the gentle south side
        let o = city::generate(1987).outskirts.unwrap();
        let (foot, top) = o.climb;
        let mut made = Vec::new();
        for model in ["sedan", "jeep", "jeep4"] {
            let (mut g, car) = at_the_wheel(model, foot.x, foot.z + 3.0, 180.0);
            let path = [
                on(&g, foot.x, foot.z + 3.0),
                on(&g, top.x, top.z - 1.0),
                on(&g, top.x, top.z - 20.0),
            ];
            let r = drive(&mut g, car, &path, 18.0, 25.0);
            eprintln!("CLIMB the face, {model}: {}", said(&r));
            made.push((model, r.passed >= 1, r.top));
        }
        // the track up the south side: from the foot of its last stretch to the top
        let (a, b, c) = (o.track[9], o.track[10], o.track[11]);
        let way = Vec3::new(b[0] - a[0], 0.0, b[1] - a[1]);
        let (mut g, car) = at_the_wheel("sedan", a[0], a[1], way.x.atan2(way.z).to_degrees());
        let path = [on(&g, a[0], a[1]), on(&g, b[0], b[1]), on(&g, c[0], c[1])];
        let r = drive(&mut g, car, &path, 18.0, 25.0);
        eprintln!(
            "CLIMB the south side, sedan: {} (the gentle side's top {:.1} m up)",
            said(&r),
            o.gentle.1.y
        );
        assert!(r.passed >= 1, "the sedan up the gentle side");
        assert!(made.iter().any(|m| m.0 != "sedan" && m.1), "{made:?}");
    }

    #[test]
    fn out_of_the_mud_hole() {
        // standing in the middle of the mud hole on the track, out along it
        let o = city::generate(1987).outskirts.unwrap();
        let w = o.wallow;
        let (a, b) = (o.track[5], o.track[6]);
        let way = Vec3::new(b[0] - a[0], 0.0, b[1] - a[1]).normalize();
        let heading = way.x.atan2(way.z).to_degrees();
        for model in ["sedan", "jeep", "jeep4"] {
            let (mut g, car) = at_the_wheel(model, w[0], w[1], heading);
            let path = [
                on(&g, w[0], w[1]),
                on(&g, b[0], b[1]),
                on(&g, o.track[7][0], o.track[7][1]),
            ];
            let r = drive(&mut g, car, &path, 15.0, 20.0);
            eprintln!("MUD HOLE, {model}: {}", said(&r));
        }
    }

    #[test]
    fn through_the_factory() {
        // in at a north door, across the floor, out at the south door, both opened first (shut
        // they hold, D-140); and up the dock's ramp (the warehouse's, moved north and grown into
        // the factory)
        let o = city::generate(1987).outskirts.unwrap();
        let n = &o.doors[1];
        let s = &o.doors[3];
        let open = |g: &mut Game| {
            for name in ["factory's north-east", "factory's south"] {
                let i = g.gates.iter().position(|d| d.name == name).expect(name);
                g.set_gate(i, true);
            }
            for _ in 0..300 {
                g.step();
            }
        };
        for model in ["sedan", "jeep4"] {
            let (mut g, car) = at_the_wheel(model, n.at.x, n.at.z + 10.0, 180.0);
            open(&mut g);
            let path = [
                on(&g, n.at.x, n.at.z + 10.0),
                on(&g, n.at.x, n.at.z - 1.0),
                on(&g, n.at.x, n.at.z - 14.0),
                on(&g, s.at.x, s.at.z + 8.0),
                on(&g, s.at.x, s.at.z - 1.0),
                on(&g, s.at.x, s.at.z - 12.0),
            ];
            let r = drive(&mut g, car, &path, 20.0, 30.0);
            eprintln!("FACTORY, {model}: {}", said(&r));
            assert_eq!(r.passed, r.of, "{model} through the factory");
        }
        let [x0, z0, _, _] = o.factory;
        let z = z0 - 2.3;
        let (mut g, car) = at_the_wheel("sedan", x0 + 50.0, z, 270.0);
        let path = [
            on(&g, x0 + 50.0, z),
            on(&g, x0 + 42.0, z),
            on(&g, x0 + 20.0, z),
        ];
        let r = drive(&mut g, car, &path, 12.0, 20.0);
        eprintln!("DOCK RAMP, sedan: {}", said(&r));
        assert!(r.passed == r.of && r.at.y > city::DOCK, "onto the dock");
    }

    #[test]
    #[ignore = "a measure: cargo test --release -p play round_the_track -- --ignored --nocapture"]
    fn round_the_track() {
        // the loop from the first trailhead at 22 km/h: over the muddy ford, the hill, the
        // mud hole, up the mesa's south side and down its face, the rock garden, the gravel
        // ford, back
        let o = city::generate(1987).outskirts.unwrap();
        for model in ["sedan", "jeep", "jeep4"] {
            let t0 = o.track[0];
            let (mut g, car) = at_the_wheel(model, o.trailhead.x, o.trailhead.z, 180.0);
            let mut path = vec![on(&g, o.trailhead.x, o.trailhead.z)];
            path.extend(o.track.iter().skip(1).map(|p| on(&g, p[0], p[1])));
            path.push(on(&g, t0[0], t0[1]));
            let r = drive(&mut g, car, &path, 22.0, 300.0);
            eprintln!("LAP, {model}: {}", said(&r));
        }
    }

    #[test]
    fn nothing_but_the_jeep_and_the_rig_start_in_the_outskirts() {
        // where the zombies, the spider, the vehicles, the crates and the cars stand at the
        // start: all in the town, but for the jeep at the trailhead and the 18-wheeler in the
        // freight yard (D-112)
        let g = Game::new(1987, &repo_root()).expect("a game");
        let half = g.city.half + 1.0;
        let out = |p: Vec3| p.x.abs() > half || p.z.abs() > half;
        let zombies: Vec<Vec3> = g
            .zombies
            .iter()
            .map(|z| State::read(&g.world, &z.body).pos[h::PELVIS])
            .collect();
        let vehicles: Vec<(&str, Vec3)> = g
            .vehs
            .iter()
            .filter_map(|v| pose(&g.world, v.built.chassis).map(|p| (v.model, p.0)))
            .chain(g.beams.iter().map(|b| (b.model, b.body.frame().0)))
            .collect();
        let spiders: Vec<Vec3> = g
            .spiders
            .iter()
            .map(|s| s.spider.torso_state(&g.world).0)
            .collect();
        let far = |ps: &[Vec3]| {
            ps.iter()
                .map(|p| p.x.abs().max(p.z.abs()))
                .fold(0.0f32, f32::max)
        };
        // how far each zombie source is from the factory's middle, the nearest of the off-road
        // ground and its middle (risen zombies hunt within `HUNT`)
        let o = g.city.outskirts.clone().unwrap();
        let [x0, z0, x1, z1] = o.factory;
        let wh = Vec3::new((x0 + x1) / 2.0, 0.0, (z0 + z1) / 2.0);
        let gr = &o.ground;
        let cells: Vec<Vec3> = (0..gr.nz)
            .flat_map(|j| (0..gr.nx).map(move |i| (i, j)))
            .filter(|&(i, j)| gr.cells[j * gr.nx + i])
            .map(|(i, j)| {
                Vec3::new(
                    gr.x0 + (i as f32 + 0.5) * gr.cell,
                    0.0,
                    gr.z0 + (j as f32 + 0.5) * gr.cell,
                )
            })
            .collect();
        let mid = cells.iter().fold(Vec3::ZERO, |a, c| a + *c) / cells.len() as f32;
        let src: Vec<String> = g
            .sources
            .iter()
            .map(|s| {
                let s = s.with_y(0.0);
                let near = cells.iter().map(|c| c.distance(s)).fold(f32::MAX, f32::min);
                format!(
                    "{:.0} m from the warehouse, {near:.0} m from the nearest of the rough ground, {:.0} m from its middle",
                    s.distance(wh),
                    s.distance(mid)
                )
            })
            .collect();
        eprintln!(
            "SPAWNS: {} zombies (furthest {:.0} m out on either axis), {} spiders ({:.0} m), {} vehicles, those outside the town: {:?}; the zombie sources (risen ones hunt within {HUNT} m): {src:?}",
            zombies.len(),
            far(&zombies),
            spiders.len(),
            far(&spiders),
            vehicles.len(),
            vehicles
                .iter()
                .filter(|v| out(v.1))
                .map(|v| (v.0, v.1.x.round(), v.1.z.round()))
                .collect::<Vec<_>>()
        );
        assert!(!zombies.iter().any(|p| out(*p)) && !spiders.iter().any(|p| out(*p)));
        // (and the car lot's, at the dealership on the outskirts since D-128: on its ground, each
        // in its bay or, the showroom's two, at its home, D-131; the rest of its cars are made at
        // the first step; and the plow in the freight yard at its home, D-131)
        // (and the four beside the fountain where players start in the north district, D-140)
        let d = g.city.dealer.as_ref().expect("the dealership").ground;
        let dealer = |p: Vec3| p.x > d[0] && p.x < d[2] && p.z > d[1] && p.z < d[3];
        let start = Vec3::from(g.city.start);
        let mut outside: Vec<&str> = vehicles
            .iter()
            .filter(|v| out(v.1) && !dealer(v.1) && v.1.distance(start) > 15.0)
            .map(|v| v.0)
            .collect();
        outside.sort();
        assert_eq!(outside, ["dually", "jeep", "semi", "trailer"]);
        let places: Vec<(&str, Vec3)> = g
            .city
            .lot
            .as_ref()
            .expect("the car lot")
            .bays
            .iter()
            .map(|b| (b.model, Vec3::from(b.at)))
            .chain(g.city.homes.iter().map(|h| (h.model, Vec3::from(h.at))))
            .collect();
        for (model, p) in vehicles.iter().filter(|v| dealer(v.1) || v.0 == "dually") {
            assert!(
                places
                    .iter()
                    .any(|(m, at)| m == model && (*at - *p).with_y(0.0).length() < 1.5),
                "a {model} away from its bay or home at {p}"
            );
        }
    }

    #[test]
    fn the_off_road_ground_collides_as_drawn() {
        // the floor found from above at 3000 places over the off-road ground (none on the
        // cells' lines, where its surfaces meet), against the ground as drawn
        let g = Game::new(1987, &repo_root()).expect("a game");
        let o = g.city.outskirts.clone().unwrap();
        let gr = &o.ground;
        let mut r = 0x1234_5678u32;
        let mut next = || {
            r ^= r << 13;
            r ^= r >> 17;
            r ^= r << 5;
            r as f32 / u32::MAX as f32
        };
        let (mut n, mut worst) = (0, 0.0f32);
        while n < 3000 {
            let x = gr.x0 + (0.05 + 0.9 * next() + (next() * gr.nx as f32).floor()) * gr.cell;
            let z = gr.z0 + (0.05 + 0.9 * next() + (next() * gr.nz as f32).floor()) * gr.cell;
            let Some(want) = gr.height(x, z) else {
                continue;
            };
            // (a rock stands over it: the floor is the rock's)
            let f = g.floor_at(x, z, 40.0);
            if f > want + 0.05 {
                continue;
            }
            worst = worst.max((f - want).abs());
            n += 1;
        }
        eprintln!("GROUND: at {n} places the floor found within {worst:.3} m of the ground drawn");
        assert!(worst < 0.03);
    }
}
