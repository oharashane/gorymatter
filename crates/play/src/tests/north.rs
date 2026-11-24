//! The north district (D-140): players start by the fountain before the hospital with four
//! vehicles beside them, the factory's doors open on E and hold a zombie out shut, and the
//! 18-wheeler drives up the east street under the highway's bridge into the pits.
//!
//!     cargo test -p play --release north:: -- --test-threads=3

use super::pits::{drive_marks, put, walk_marks};
use super::*;
use crate::usable::Use;

/// A game stepped once (the track and the factory's doors are made at the first step), with a
/// named player.
fn game() -> (Game, u32) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let id = crate::laps::tests::joined(&mut g, "Ann");
    g.step();
    (g, id)
}

/// The owner: "let's move one jeep, one bike, one ebike, one sedan next to a spawn point thats
/// next to a fountain near the front of the hospital". Who joins stands beside the fountain, in
/// front of the hospital's doors across its forecourt; a jeep, a motorbike, a sedan and an e-bike
/// in its rack stand within 12 m, parked and still, the three not in the rack each squarely in a
/// bay of the hospital's car park, and nothing else is in their places.
#[test]
fn players_start_by_the_fountain_with_four_to_ride() {
    let (mut g, id) = game();
    for _ in 0..120 {
        g.step();
    }
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let start = Vec3::from(g.city.start);
    let feet = Vec3::from(
        g.world
            .character(g.players[k].character.unwrap())
            .unwrap()
            .position(),
    );
    let h = g.city.hospital.clone().unwrap();
    let doors = Vec3::from(h.doors);
    // (where the hospital's site has them, D-180's stage 4b addition; the bays read in its frame)
    let site = g.city.sites.hospital;
    let undo = site.undo();
    let fountain = site.point(Vec3::new(city::FOUNTAIN[0], 0.0, city::FOUNTAIN[1]));
    println!(
        "START: joined at ({:.1}, {:.2}, {:.1}); the start ({:.1}, {:.1}), the fountain {:.1} m off, the hospital's doors {:.1} m",
        feet.x,
        feet.y,
        feet.z,
        start.x,
        start.z,
        feet.with_y(0.0).distance(fountain),
        feet.with_y(0.0).distance(doors.with_y(0.0))
    );
    assert!(feet.with_y(0.0).distance(start.with_y(0.0)) < 3.0);
    assert!(feet.with_y(0.0).distance(fountain) < 10.0);
    assert!(
        feet.with_y(0.0).distance(doors.with_y(0.0)) < 40.0
            && undo.point(doors).x > undo.point(feet).x
    );
    let mut found = Vec::new();
    for model in ["jeep", "motorbike", "sedan", "ebike"] {
        let near = g
            .vehs
            .iter()
            .filter(|v| v.model == model)
            .filter_map(|v| pose(&g.world, v.built.chassis).map(|(p, _)| (p, v.built.chassis)))
            .map(|(p, b)| (p.with_y(0.0).distance(start.with_y(0.0)), p, b))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let (d, p, b) = near.unwrap_or_else(|| panic!("no {model}"));
        let vel = Vec3::from(g.world.body(b).unwrap().linear_velocity()).length();
        println!(
            "START: the nearest {model} at ({:.1}, {:.2}, {:.1}), {d:.1} m from the start, {vel:.3} m/s",
            p.x, p.y, p.z
        );
        assert!(d < 12.0 && vel < 0.05, "{model}");
        // (the three not in the rack each in a bay of the hospital's car park, D-140's addition:
        // "parked more naturally in parking spots as of a real hospital")
        if model != "ebike" {
            let p = undo.point(p);
            let [x0, x1, z0] = city::HOSPITAL_PARK;
            let bay = ((p.z - z0) / city::BAY_W).floor();
            let off = p.z - (z0 + (bay + 0.5) * city::BAY_W);
            println!("START: the {model} in bay {bay}, {off:.2} m off its middle");
            assert!(
                p.x > x0 && p.x < x1 && bay >= 0.0 && off.abs() < 0.4,
                "{model} not in a bay"
            );
        }
        found.push(p);
    }
    for (i, a) in found.iter().enumerate() {
        for b in &found[i + 1..] {
            assert!(
                a.with_y(0.0).distance(b.with_y(0.0)) > 2.0,
                "two in one place"
            );
        }
    }
}

/// The factory's doors hold for the building (D-124's eleventh answer, D-140): E looking at a
/// door's leaf opens it and E again shuts it, latched; a zombie set down outside a shut door, the
/// player inside, does not get in, and through the same door open it does.
#[test]
fn the_factorys_doors_open_on_e_and_hold_a_zombie_out() {
    let (mut g, id) = game();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let i = g
        .gates
        .iter()
        .position(|d| d.name == "factory's north-west")
        .expect("the factory's door");
    let (mid, out) = (g.gates[i].mid, g.gates[i].out);
    let along = Vec3::new(out.z, 0.0, -out.x);
    // E from outside, looking at a leaf a metre up
    put(
        &mut g,
        k,
        mid.x + out.x * 1.5 + along.x * 1.5,
        mid.z + out.z * 1.5 + along.z * 1.5,
    );
    for _ in 0..10 {
        g.step();
    }
    g.look_at(k, mid + out * 0.4 + along * 1.5 + Vec3::Y * 1.1);
    g.step();
    let u = g.usable(k);
    assert!(
        matches!(u, Some(Use::Gate(j, _)) if j == i),
        "E would use {u:?}"
    );
    g.players[k].input.act += 1;
    let mut opened = None;
    for t in 0..360 {
        g.step();
        if opened.is_none() && (0..2).all(|l| g.gate_angle(i, l).unwrap() > 85.0) {
            opened = Some(t as f32 * DT);
        }
    }
    g.set_gate(i, false);
    let mut latched = None;
    for t in 0..360 {
        g.step();
        if latched.is_none() && g.gates[i].leaves.iter().all(|l| l.latched) {
            latched = Some(t as f32 * DT);
        }
    }
    println!(
        "FACTORY DOOR: open past 85 degrees at {opened:?} s, shut and latched at {latched:?} s"
    );
    assert!(opened.is_some() && latched.is_some());
    // a zombie at it, shut and open
    let through = |open: bool| -> Option<f32> {
        let (mut g, id) = game();
        let k = g.players.iter().position(|q| q.id == id).unwrap();
        super::smart::clear(&mut g);
        if open {
            g.set_gate(i, true);
            for _ in 0..240 {
                g.step();
            }
        }
        let inside = mid - out * 12.0;
        put(&mut g, k, inside.x, inside.z);
        g.spawn_zombie(mid + out * 8.0, (-out.x).atan2(-out.z))
            .expect("a zombie");
        let z = g.zombies.len() - 1;
        for t in 0..(30.0 / DT) as usize {
            g.step();
            put(&mut g, k, inside.x, inside.z);
            if (super::smart::pelvis(&g, z) - mid).dot(out) < -2.0 {
                return Some(t as f32 * DT);
            }
        }
        None
    };
    let (shut, open) = (through(false), through(true));
    println!(
        "FACTORY DOOR ZOMBIE: in through the shut door {shut:?}; through the open one {open:?}"
    );
    assert!(shut.is_none(), "in through a shut door");
    assert!(open.is_some(), "not in through the open door");
}

/// The owner: "turn the north part of the highway into a bridge so that you can access the bldgs
/// under the highway"; the brief, high enough for the 18-wheeler. The tractor and its trailer,
/// set down on the east street in the north district, its gate under the deck opened, driven north
/// at 20 km/h through it under the bridge's deck into the pit lane: there, nothing struck, still
/// coupled, the deck over the street higher than the rig.
#[test]
fn the_18_wheeler_drives_under_the_bridge_into_the_pits() {
    let (mut g, id) = game();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let h0 = g.city.half + city::HW_VERGE;
    let x = g.city.streets[2] + 3.6;
    let z0 = h0 - 60.0;
    let y = g.floor_at(x, z0, 3.0);
    let (t, r) = g.spawn_rig(Vec3::new(x, y, z0), 0.0).expect("a rig");
    g.enter_running(k, t).expect("in the tractor");
    // the street's gate in the fence under the deck's inner edge opened first (D-140's addition)
    let gate = g
        .gates
        .iter()
        .position(|d| d.name == "north-east street")
        .expect("the street's gate");
    g.set_gate(gate, true);
    for _ in 0..240 {
        g.step();
    }
    assert!((0..2).all(|l| g.gate_angle(gate, l).unwrap() > 85.0));
    let p = g.city.pits.clone().unwrap();
    let lane = (p.boxes[0][3] + h0 + city::TRACK_IN - 2.6) / 2.0;
    let marks = [Vec3::new(x, 0.0, z0), Vec3::new(x, 0.0, lane)];
    let d = drive_marks(&mut g, k, t, &marks, 20.0, 60.0);
    // how high the rig's bodies reach, and the deck's underside over the street
    let top = [t, r]
        .iter()
        .flat_map(|&s| {
            std::iter::once(g.vehs[s].built.chassis)
                .chain(g.vehs[s].built.panels.iter().map(|q| q.body))
                .collect::<Vec<_>>()
        })
        .filter_map(|b| g.world.body_bounds(b).map(|(_, hi)| hi.y as f32))
        .fold(f32::MIN, f32::max);
    let under = city::bridge_lift(Vec3::new(x, 0.0, h0 + 1.0)) - city::BRIDGE_DECK;
    let (tp, _) = pose(&g.world, g.vehs[t].built.chassis).unwrap();
    let hitched = g
        .hitch_of(t)
        .is_some_and(|h| h.trailer == r && h.joint.is_some());
    println!(
        "UNDER THE BRIDGE, THE 18-WHEELER: {d:?}; the tractor at ({:.1}, {:.1}); the rig {top:.2} m high, the deck's underside {under:.2} m up; coupled {hitched}",
        tp.x, tp.z
    );
    assert!(d.reached && d.crashes == 0, "{d:?}");
    assert!(hitched && top < under - 0.5);
}

/// How high each tall vehicle stands as it drives (its highest body's top over the ground: the
/// tractor and its trailer coupled, the bus, the monster truck, the dump truck with its bed down,
/// the dually with its plow up, the helicopter on the ground, and any vehicle file named in
/// `HEIGHTS_FILES`, comma-separated paths), against the bridge's deck's underside where each
/// street passes under it (D-140's addition). `cargo test -p play --release vehicle_heights --
/// --ignored --nocapture`
#[test]
#[ignore = "a measure"]
fn vehicle_heights() {
    let (mut g, _) = game();
    let [x1, z0, _, _] = city::JUNK_YARD;
    let at = Vec3::new(x1 - 20.0, 0.0, z0 + 20.0);
    let top = |g: &Game, slots: &[usize]| {
        slots
            .iter()
            .flat_map(|&s| {
                std::iter::once(g.vehs[s].built.chassis)
                    .chain(
                        g.vehs[s]
                            .built
                            .panels
                            .iter()
                            .filter(|p| p.weld.is_some())
                            .map(|q| q.body),
                    )
                    .collect::<Vec<_>>()
            })
            .filter_map(|b| g.world.body_bounds(b).map(|(_, hi)| hi.y as f32))
            .fold(f32::MIN, f32::max)
    };
    let settle = |g: &mut Game| {
        for _ in 0..180 {
            g.step();
        }
    };
    let mut rows: Vec<(String, f32)> = Vec::new();
    let (t, r) = g.spawn_rig(at, 0.0).expect("a rig");
    settle(&mut g);
    rows.push(("semi and trailer".into(), top(&g, &[t, r])));
    for s in [r, t] {
        g.despawn_vehicle(s);
    }
    let mut files: Vec<(&'static str, std::path::PathBuf)> =
        ["bus", "monster", "dump", "dually", "heli"]
            .iter()
            .map(|m| (*m, repo_root().join(vehicle::model_path(m))))
            .collect();
    if let Ok(more) = std::env::var("HEIGHTS_FILES") {
        for p in more.split(',') {
            let name: &'static str = Box::leak(
                std::path::Path::new(p)
                    .file_stem()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
                    .into_boxed_str(),
            );
            files.push((name, p.into()));
        }
    }
    for (model, path) in files {
        let mut file = vehicle::load(&path).unwrap();
        tune(&mut file);
        let group = 1 + g.vehs.len() as u32;
        let s = g
            .spawn_vehicle(model, file, group, at, 0.0, false, None)
            .unwrap();
        settle(&mut g);
        if model == "dually" {
            g.plow_lift(s, true);
            settle(&mut g);
        }
        rows.push((model.to_string(), top(&g, &[s])));
        g.despawn_vehicle(s);
    }
    let h0 = g.city.half + city::HW_VERGE;
    for &x in &[g.city.streets[1], g.city.streets[2]] {
        for edge in [-8.0f32, 0.0, 8.0] {
            let under = city::bridge_lift(Vec3::new(x + edge, 0.0, h0 + 1.0)) - city::BRIDGE_DECK;
            println!(
                "HEIGHTS: the deck's underside over x {:.0}: {under:.2} m",
                x + edge
            );
        }
    }
    for (m, h) in &rows {
        println!("HEIGHTS: {m} {h:.2} m");
    }
}

/// A jump off a ramp of the town's shape (`city::RAMP`, `RAMP_WIDE` across since D-140's
/// addition) on a floor of its own: each fast car from a standing start `RUNUP` m (default 40)
/// before the ramp's foot, flat out (shifting up as the tests' drivers do), steered straight; its
/// speed at the lip, where it first touched down past the lip, and where it stood still after
/// braking hard from there (each from the lip, m). `cargo test -p play --release ramp_runout --
/// --ignored --nocapture`
#[test]
#[ignore = "a measure"]
fn ramp_runout() {
    let runup: f32 = std::env::var("RUNUP")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(40.0);
    let [len, _, lip] = city::RAMP;
    let wide = city::RAMP_WIDE;
    let models = std::env::var("MODELS").unwrap_or_else(|_| {
        "trackcar,muscle,saloon,rally,sedan,jeep,monster,police,cyber,lowrider".into()
    });
    for model in models.split(',') {
        let (mut g, id) = game();
        let k = g.players.iter().position(|q| q.id == id).unwrap();
        // a floor of its own far off, the wedge on it rising along +z from its foot at z 0
        let o = Vec3::new(3000.0, 0.0, 0.0);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(40.0, 1.0, 400.0)).unwrap(),
                &BodySettings::new_static()
                    .position(v3(o + Vec3::new(0.0, -1.0, 150.0)))
                    .friction(0.9),
            )
            .unwrap();
        let w = wide / 2.0;
        let pts: Vec<oxijolt::Vec3> = [
            Vec3::new(-w, 0.0, 0.0),
            Vec3::new(w, 0.0, 0.0),
            Vec3::new(-w, lip, len),
            Vec3::new(w, lip, len),
            Vec3::new(-w, -0.3, len),
            Vec3::new(w, -0.3, len),
            Vec3::new(-w, -0.3, 0.0),
            Vec3::new(w, -0.3, 0.0),
        ]
        .iter()
        .map(|p| (*p).into())
        .collect();
        g.world
            .create_body(
                &Shape::new_convex_hull_with_convex_radius(&pts, 0.02).unwrap(),
                &BodySettings::new_static().position(v3(o)).friction(0.8),
            )
            .unwrap();
        let Some(slot) = g.vehs.iter().position(|v| v.model == model).or_else(|| {
            for _ in 0..2 {
                g.step();
            }
            g.vehs.iter().position(|v| v.model == model)
        }) else {
            println!("RAMP RUNOUT {model}: none in the town");
            continue;
        };
        let (m, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(m))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        let slot = g
            .spawn_vehicle(
                m,
                file,
                group,
                o + Vec3::new(0.0, 0.3, -runup),
                0.0,
                false,
                None,
            )
            .unwrap();
        g.enter_running(k, slot).expect("at its wheel");
        for _ in 0..30 {
            g.step();
        }
        let ch = g.vehs[slot].built.chassis;
        let (mut at_lip, mut left, mut landed, mut stopped) = (None, false, None, None);
        let mut low = 0usize;
        for _ in 0..(40.0 / DT) as usize {
            let Some((p, r)) = pose(&g.world, ch) else {
                break;
            };
            let vel = Vec3::from(g.world.body(ch).unwrap().linear_velocity());
            let speed = vel.dot(r * Vec3::Z) * 3.6;
            let z = p.z - o.z - len;
            if at_lip.is_none() && z > 0.0 {
                at_lip = Some(speed);
            }
            // airborne: the chassis's bottom well over the floor; touched down: back near it
            let height = p.y - o.y;
            if at_lip.is_some() && !left && height > 1.6 {
                left = true;
            }
            if left && landed.is_none() && height < 1.2 {
                low += 1;
                if low > 2 {
                    landed = Some(z);
                }
            }
            let input = &mut g.players[k].input;
            let f = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
            let err = f.cross(Vec3::Z).y.atan2(f.dot(Vec3::Z)) + (p.x - o.x) * -0.02;
            input.s = (-err / 0.35).clamp(-1.0, 1.0);
            if landed.is_some() {
                input.f = -1.0;
                if vel.length() < 0.5 {
                    stopped = Some(z);
                    break;
                }
            } else {
                let road = g.turned_revs(seats::Car::Jolt(slot), g.vehs[slot].gear);
                let v = &g.vehs[slot];
                let top = v.file.gearbox.ratios.len() as i32;
                let up = v.gear >= 1
                    && v.gear < top
                    && road > v.file.engine.shift[0]
                    && v.gear == v.want;
                let input = &mut g.players[k].input;
                input.f = if up { 0.0 } else { 1.0 };
                if up {
                    input.ups += 1;
                }
            }
            g.step();
        }
        println!(
            "RAMP RUNOUT {model}, {runup} m run-up: at the lip {:?} km/h; touched down {:?} m past it; stood still {:?} m past it",
            at_lip, landed, stopped
        );
    }
}

/// A map of the north half from above, 4 m a cell (`MAP` another piece), north up and east (+x) right: what stands on
/// the ground at each cell (`.` the ground, `-` a kerb or paving under 0.5 m, `+` something up to
/// 2 m, `#` higher, `o` a loose thing or a vehicle, `=` a street's line), for placing things.
/// `cargo test -p play --release north_map -- --ignored --nocapture`
#[test]
#[ignore = "a measure"]
fn north_map() {
    let (mut g, _) = game();
    for _ in 0..60 {
        g.step();
    }
    // (`MAP=x0,z0,x1,z1,cell` another piece of it)
    let m: Vec<f32> = std::env::var("MAP")
        .unwrap_or_else(|_| "-340,20,340,360,4".into())
        .split(',')
        .filter_map(|v| v.parse().ok())
        .collect();
    let (x0, z0, x1, z1, cell) = (m[0], m[1], m[2], m[3], m[4]);
    let streets = g.city.streets.clone();
    println!("streets {streets:?}");
    let mut z = z1;
    while z > z0 {
        let mut row = format!("{z:6.1} ");
        let mut x = x0;
        while x < x1 {
            let ray = oxijolt::RayCast::new(
                oxijolt::RVec3::new(x, 30.0, z),
                oxijolt::Vec3::new(0.0, -35.0, 0.0),
            );
            let moving = [oxijolt::ObjectLayer::MOVING];
            let loose = g
                .world
                .cast_ray(&ray, &QueryFilter::new().object_layers(&moving))
                .ok()
                .flatten()
                .is_some();
            let h = g.floor_at(x, z, 30.0);
            let street = streets
                .iter()
                .any(|s| (x - s).abs() < 2.0 || (z - s).abs() < 2.0);
            row.push(if loose {
                'o'
            } else if h > 2.0 {
                '#'
            } else if h > 0.5 {
                '+'
            } else if h > 0.05 {
                '-'
            } else if street {
                '='
            } else {
                '.'
            });
            x += cell;
        }
        println!("{row}");
        z -= cell;
    }
}

/// The zombie sources' manholes (D-140's addition; the owner: "also i think pressing e on a spawner
/// should close the manhole cover (or reopen it off already closed)"): E looking at the open lid
/// by the source nearest the start swings it shut over the hole, and while it is shut no zombie
/// climbs out there however short the horde (the other holes shut too, so none climbs out
/// anywhere); a zombie set down standing on it does not shift it; E again swings it open and
/// they climb out of it again.
#[test]
fn e_shuts_a_manhole_and_none_climb_out_of_it_shut() {
    let (mut g, id) = game();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let start = Vec3::from(g.city.start);
    let i = (0..g.sources.len())
        .min_by(|&a, &b| {
            let d = |j: usize| (g.sources[j] - start).with_y(0.0).length();
            d(a).total_cmp(&d(b))
        })
        .unwrap();
    let (at, along) = (g.sources[i], g.source_ways[i]);
    let side = along.cross(Vec3::Y).normalize();
    let lid = |g: &Game| g.body_at(g.covers[i].body);
    // E from beside the open lid along the road, looking down at it
    let by = at + side * 0.86 - along * 1.2;
    put(&mut g, k, by.x, by.z);
    for _ in 0..10 {
        g.step();
    }
    assert!(
        g.cover_angle(i).unwrap() < 5.0 && !g.source_covered(i),
        "open as made: {:?}",
        g.cover_angle(i)
    );
    let open_at = lid(&g);
    g.look_at(k, open_at);
    g.step();
    let u = g.usable(k);
    assert!(
        matches!(u, Some(Use::Cover(j)) if j == i),
        "E would use {u:?}"
    );
    g.players[k].input.act += 1;
    let mut shut = None;
    for t in 0..150 {
        g.step();
        if shut.is_none() && g.source_covered(i) {
            shut = Some(t as f32 * DT);
        }
    }
    let over = (lid(&g) - at).with_y(0.0).length();
    assert!(
        shut.is_some() && over < 0.1,
        "shut after {shut:?} s, its middle {over:.2} m off the hole's, at {:?}°",
        g.cover_angle(i)
    );
    // every other hole shut too, the horde short, and you well away: none climbs out
    for j in 0..g.covers.len() {
        if j != i {
            g.set_cover(j, true);
        }
    }
    put(&mut g, k, at.x - side.x * 12.0, at.z - side.z * 12.0);
    g.horde = 100;
    let every = g.settings.ticks(settings::K::RiseEvery) as usize;
    g.events.clear();
    for _ in 0..every * 3 + 10 {
        g.step();
    }
    let rose = g.events.iter().filter(|e| e["k"] == "rise").count();
    let covered = (0..g.covers.len()).filter(|&j| g.source_covered(j)).count();
    // a zombie standing on the lid
    g.spawn_zombie(at + Vec3::Y * 0.1, 0.0).expect("a zombie");
    let mut least = f32::MAX;
    for _ in 0..90 {
        g.step();
        least = least.min(g.cover_angle(i).unwrap());
    }
    eprintln!(
        "MANHOLE: source {i} at ({:.1}, {:.1}), {:.1} m from the start; shut in {shut:?} s, its middle {over:.3} m off the hole's; {covered} of {} covered, {rose} rose in {:.0} s; a zombie on it, the lid at {least:.1}° at least",
        at.x,
        at.z,
        (at - start).with_y(0.0).length(),
        g.covers.len(),
        (every * 3 + 10) as f32 * DT
    );
    assert_eq!(covered, g.covers.len());
    assert_eq!(rose, 0, "a zombie climbed out of a shut hole");
    assert!(
        least > 150.0 && g.source_covered(i),
        "the lid at {least}° under a zombie"
    );
    // E again, and it swings open; they climb out of it again
    g.zombies.retain(|_| false);
    let by = at - along * 1.2;
    put(&mut g, k, by.x, by.z);
    for _ in 0..10 {
        g.step();
    }
    g.look_at(k, lid(&g) + Vec3::Y * 0.02);
    g.step();
    let u = g.usable(k);
    assert!(
        matches!(u, Some(Use::Cover(j)) if j == i),
        "E would use {u:?}"
    );
    g.players[k].input.act += 1;
    for _ in 0..150 {
        g.step();
    }
    let angle = g.cover_angle(i).unwrap();
    put(&mut g, k, at.x - side.x * 12.0, at.z - side.z * 12.0);
    g.events.clear();
    for _ in 0..every * 2 + 10 {
        g.step();
    }
    let here = g
        .events
        .iter()
        .filter(|e| e["k"] == "rise")
        .filter(|e| {
            let a = &e["at"];
            let p = Vec3::new(
                a[0].as_f64().unwrap() as f32,
                0.0,
                a[2].as_f64().unwrap() as f32,
            );
            (p - at.with_y(0.0)).length() < 1.0
        })
        .count();
    eprintln!("MANHOLE: opened again to {angle:.1}°; {here} rose out of it");
    assert!(angle < 10.0 && !g.source_covered(i) && here >= 1);
}

/// The zombie sources (D-140's addition; the owner: "let's add more zombie spawners but none by the
/// race track ... but there should be one closer to spawn"): more than the two there were, every
/// one far inside the highway (the race track rings it outside), and one a short walk from the
/// start by the fountain.
#[test]
fn the_sources_keep_off_the_track_and_one_stands_near_the_start() {
    let (g, _) = game();
    let h0 = g.city.half + city::HW_VERGE;
    let start = Vec3::from(g.city.start);
    let inside: Vec<f32> = g.sources.iter().map(|p| -city::out_of(*p, h0)).collect();
    let near = g
        .sources
        .iter()
        .map(|p| (*p - start).with_y(0.0).length())
        .fold(f32::MAX, f32::min);
    eprintln!(
        "SOURCES: {} at {:?}; their least way in from the highway's inner edge {:.0} m; the nearest {near:.1} m from the start",
        g.sources.len(),
        g.sources
            .iter()
            .map(|p| [p.x.round(), p.z.round()])
            .collect::<Vec<_>>(),
        inside.iter().copied().fold(f32::MAX, f32::min)
    );
    assert!(g.sources.len() >= 6 && g.covers.len() == g.sources.len());
    assert!(inside.iter().all(|d| *d > 100.0));
    assert!(near < 40.0 && near > 10.0);
}

/// The helicopter set down on the hospital's roof pad (D-140's addition; the owner: "i keep
/// hitting it with the helicopter blades"): its rotor's hub over the roof, the highest of the
/// town under its disc, and how far from the hub the nearest of the town stands that reaches
/// within 0.5 m of the hub's height (within 15 m). `cargo test -p play --release
/// hospital_rotor_clearance -- --ignored --nocapture`
#[test]
#[ignore = "a measure"]
fn hospital_rotor_clearance() {
    let (mut g, _) = game();
    // (`ROTOR_PAD=dealer` the dealership's roof's, D-152)
    let dealer = std::env::var("ROTOR_PAD").is_ok_and(|v| v == "dealer");
    let i = g
        .city
        .helipads
        .iter()
        .position(|p| {
            if dealer {
                p.name == "on the dealership's roof"
            } else {
                p.heals
            }
        })
        .expect("the pad");
    let p = g.city.helipads[i];
    let mut slot = g
        .vehs
        .iter()
        .position(|v| v.model == crate::heli::MODEL)
        .expect("a helicopter");
    let floor = g.floor_at(p.at[0], p.at[2], p.at[1] + 1.5);
    let group = g.vehs[slot].group;
    g.despawn_vehicle(slot);
    let mut file =
        vehicle::load(&repo_root().join(vehicle::model_path(crate::heli::MODEL))).unwrap();
    tune(&mut file);
    let radius = file.rotor.as_ref().expect("a rotor").radius;
    slot = g
        .spawn_vehicle(
            crate::heli::MODEL,
            file,
            group,
            Vec3::new(p.at[0], floor, p.at[2]),
            p.heading,
            false,
            None,
        )
        .unwrap();
    for _ in 0..120 {
        g.step();
    }
    let b = &g.vehs[slot].built;
    let rotor = b.panels[b.heli.as_ref().unwrap().rotor].body;
    let hub = g.body_at(rotor);
    let (mut under, mut near) = (f32::MIN, f32::MAX);
    let n = 120;
    for a in -n..=n {
        for c in -n..=n {
            let (x, z) = (hub.x + a as f32 * 0.125, hub.z + c as f32 * 0.125);
            let d = ((x - hub.x).powi(2) + (z - hub.z).powi(2)).sqrt();
            let h = g.floor_at(x, z, hub.y + 10.0);
            if d <= radius {
                under = under.max(h);
            }
            if h > hub.y - 0.5 {
                near = near.min(d);
            }
        }
    }
    println!(
        "ROTOR ({}): the pad's floor {floor:.2} m up; the hub {:.2} m up, {:.2} over the floor, its disc {radius:.2} m round; the highest under the disc {under:.2} m up ({:.2} m under the hub); the nearest reaching within 0.5 m of the hub's height {near:.2} m from it (the disc's edge {:.2} m)",
        p.name,
        hub.y,
        hub.y - floor,
        hub.y - under,
        radius
    );
}

/// A shut manhole does not stay shut (D-140's second addition; the owner: "lets say that closing
/// the manhole lid only last 5-10 minutes (maybe randomly in between), and the zombies can reopen
/// it themselves"): shut, each cover's time to be pushed open is between 5 and 10 minutes off,
/// drawn differently for each; at its time a zombie pushes it up from under it, which you standing
/// on it hold down; stepped off, it is pushed open, it swings over onto the road, and with the
/// horde short a zombie climbs out of it.
#[test]
fn a_zombie_pushes_a_shut_manhole_open_after_its_time() {
    let (mut g, id) = game();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let start = Vec3::from(g.city.start);
    let i = (0..g.sources.len())
        .min_by(|&a, &b| {
            let d = |j: usize| (g.sources[j] - start).with_y(0.0).length();
            d(a).total_cmp(&d(b))
        })
        .unwrap();
    let at = g.sources[i];
    let side = g.source_ways[i].cross(Vec3::Y).normalize();
    put(&mut g, k, at.x - side.x * 12.0, at.z - side.z * 12.0);
    let shut_at = g.tick;
    for j in 0..g.covers.len() {
        g.set_cover(j, true);
    }
    let after: Vec<f32> = g
        .covers
        .iter()
        .map(|c| (c.reopen_at.unwrap() - shut_at) as f32 * DT)
        .collect();
    for _ in 0..90 {
        g.step();
    }
    let covered = (0..g.covers.len()).all(|j| g.source_covered(j));
    // (its time brought on, so the test need not wait minutes for it): you standing on it hold it
    // shut against the push; stepped off, it opens
    put(&mut g, k, at.x, at.z);
    g.covers[i].reopen_at = Some(g.tick + 1);
    let mut held = f32::MAX;
    for _ in 0..90 {
        g.step();
        held = held.min(g.cover_angle(i).unwrap());
    }
    let pushing = g.covers[i].pushing;
    put(&mut g, k, at.x - side.x * 12.0, at.z - side.z * 12.0);
    g.horde = 100;
    g.events.clear();
    let (mut opened, mut over, mut rose) = (None, None, None);
    let every = g.settings.ticks(settings::K::RiseEvery) as usize;
    for t in 0..(20.0 / DT) as usize + every {
        g.step();
        let s = t as f32 * DT;
        if opened.is_none() && !g.source_covered(i) {
            opened = Some(s);
        }
        if over.is_none() && g.cover_angle(i).is_some_and(|a| a < 5.0) {
            over = Some(s);
        }
        if rose.is_none()
            && g.events.iter().any(|e| {
                e["k"] == "rise"
                    && (Vec3::new(
                        e["at"][0].as_f64().unwrap_or(0.0) as f32,
                        0.0,
                        e["at"][2].as_f64().unwrap_or(0.0) as f32,
                    ) - at.with_y(0.0))
                    .length()
                        < 1.0
            })
        {
            rose = Some(s);
        }
        if rose.is_some() && over.is_some() {
            break;
        }
    }
    let others = (0..g.covers.len())
        .filter(|&j| j != i && g.source_covered(j))
        .count();
    eprintln!(
        "MANHOLE PUSHED: the covers' times to be pushed open {:?} s; all covered {covered}; you standing on it, pushed at {pushing}, it stood at {held:.1}° at the least in 3 s; stepped off, source {i}'s pushed open (out of covered) {opened:?} s after its time, lying open on the road at {over:?} s, a zombie out of it at {rose:?} s; {others} others still covered",
        after
            .iter()
            .map(|a| (a * 10.0).round() / 10.0)
            .collect::<Vec<_>>()
    );
    assert!(after.iter().all(|a| (300.0..=600.0).contains(a)));
    assert!(
        after.windows(2).any(|w| (w[0] - w[1]).abs() > 1.0),
        "all the same"
    );
    assert!(covered && others == g.covers.len() - 1);
    assert!(pushing && held > 150.0, "not held shut by you on it");
    assert!(opened.is_some_and(|s| s < 5.0) && over.is_some() && rose.is_some());
}

/// The helicopter's home on the dealership's roof (D-152; the owner: "lets move the helicopter to
/// be on top of the dealership building, with outdoor stairs to access"): it stands there on its
/// skids, upright and still; a player walks up the outdoor stair from its foot by the showroom's
/// north-west corner, on the steps all the way, onto the roof through the parapet's gap and to the
/// helicopter's door.
#[test]
fn up_the_dealerships_stair_to_the_helicopter_on_its_roof() {
    let (mut g, id) = game();
    for _ in 0..120 {
        g.step();
    }
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == crate::heli::MODEL)
        .expect("the helicopter");
    let (hp, hr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let still = Vec3::from(
        g.world
            .body(g.vehs[slot].built.chassis)
            .unwrap()
            .linear_velocity(),
    )
    .length();
    let pad = Vec3::new(crate::heli::PAD[0], crate::heli::PAD_Y, crate::heli::PAD[1]);
    let [_, _, _, sz1] = city::SHOWROOM;
    let z = sz1 + 0.15 + 0.8;
    let marks = [
        Vec3::new(-81.0, 0.0, z),
        Vec3::new(-70.5, 0.0, z),
        Vec3::new(-69.5, 0.0, z - 3.0),
        Vec3::new(-64.0, 0.0, 158.0),
    ];
    put(&mut g, k, -84.0, z);
    for _ in 0..10 {
        g.step();
    }
    let feet = |g: &Game| {
        Vec3::from(
            g.world
                .character(g.players[k].character.unwrap())
                .unwrap()
                .position(),
        )
    };
    let (m, highest, _, end) = walk_marks(&mut g, k, &marks, f32::MAX, 40.0);
    let ground = g.floor_at(end.x, end.z, end.y + 1.0);
    let _ = feet;
    println!(
        "DEALER ROOF: the helicopter at ({:.1}, {:.2}, {:.1}), {:.2} m from the pad's middle, up {:.4}, {still:.3} m/s; walked {m} of {} marks up the stair, ended at ({:.1}, {:.2}, {:.1}) on {ground:.2}, {highest:.2} at the highest",
        hp.x,
        hp.y,
        hp.z,
        hp.with_y(0.0).distance(pad.with_y(0.0)),
        (hr * Vec3::Y).y,
        marks.len(),
        end.x,
        end.y,
        end.z
    );
    assert!(
        hp.with_y(0.0).distance(pad.with_y(0.0)) < 0.5
            && hp.y > pad.y
            && (hr * Vec3::Y).y > 0.999
            && still < 0.05
    );
    assert_eq!(m, marks.len(), "never got up the stair");
    assert!((end.y - pad.y).abs() < 0.3, "not on the roof");
}

/// The stand and race control outside the track (D-140's third addition) and the way in to them on
/// foot since the footbridge went (D-140's fourth addition; the owner: "the race track over walk
/// isn't needed anymore"): a player walks from the pits' ground inside the north straight across
/// the track, through the gap in the barrier before the stand's bay, up the aisle between the
/// stand's two parts and to the stand's front by race control, on the ground all the way; a step to
/// the side of the gap, the barrier stops them.
#[test]
fn through_the_barriers_gap_to_the_stand_outside_the_track() {
    let (mut g, id) = game();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let p = g.city.pits.clone().unwrap();
    let h0 = g.city.half + city::HW_VERGE;
    let [gx0, _, gx1, _] = p.gap;
    let gx = (gx0 + gx1) / 2.0;
    let e = h0 + city::EDGE_IN;
    let w = h0 + city::WALL_OUT;
    let marks = [
        Vec3::new(gx, 0.0, w + 1.0),
        Vec3::new(gx, 0.0, e + 3.0),
        Vec3::new(gx, 0.0, e + 22.0),
        Vec3::new(-20.0, 0.0, e + 22.0),
        Vec3::new(-20.0, 0.0, e + 6.0),
    ];
    put(&mut g, k, gx, w + 1.0);
    for _ in 0..10 {
        g.step();
    }
    let (m, highest, _, end) = walk_marks(&mut g, k, &marks, f32::MAX, 90.0);
    // and 4 m to the side of the gap, the barrier there
    let beside = gx + 4.0;
    put(&mut g, k, beside, e - 6.0);
    for _ in 0..10 {
        g.step();
    }
    let (m2, _, _, stopped) =
        walk_marks(&mut g, k, &[Vec3::new(beside, 0.0, e + 3.0)], f32::MAX, 8.0);
    println!(
        "THROUGH THE GAP: {m} of {} marks, {highest:.2} m at the highest; ended at ({:.1}, {:.2}, {:.1}) in the bay {:?}; beside the gap stopped at z {:.1} (the barrier before {:.1}), {m2} of 1",
        marks.len(),
        end.x,
        end.y,
        end.z,
        p.bay,
        stopped.z,
        e
    );
    assert_eq!(m, marks.len(), "stuck");
    assert!(
        highest < 0.5 && end.z > e && end.y < 0.5,
        "not on the ground in the bay"
    );
    assert!(m2 == 0 && stopped.z < e, "over the barrier beside the gap");
}

/// What stands by the fountain where players start, the first step and four seconds on: each
/// vehicle within 15 m, where its chassis is and how high. `cargo test -p play --release
/// start_probe -- --ignored --nocapture`
#[test]
#[ignore = "a measure"]
fn start_probe() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let _ = crate::laps::tests::joined(&mut g, "Ann");
    let start = Vec3::from(g.city.start);
    for t in [1, 120] {
        while g.tick < t {
            g.step();
        }
        for (s, v) in g.vehs.iter().enumerate() {
            if let Some((p, _)) = pose(&g.world, v.built.chassis)
                && p.with_y(0.0).distance(start.with_y(0.0)) < 15.0
            {
                println!(
                    "START PROBE tick {t}: {} (slot {s}) at ({:.2}, {:.2}, {:.2}), bounds {:?}",
                    v.model, p.x, p.y, p.z, v.bounds
                );
            }
        }
    }
    for h in &g.city.homes {
        if Vec3::from(h.at).with_y(0.0).distance(start.with_y(0.0)) < 15.0 {
            println!(
                "START PROBE home: {} {:?} {:?} heading {}",
                h.model, h.kind, h.at, h.heading
            );
        }
    }
    for p in &g.city.parked {
        if p.at.with_y(0.0).distance(start.with_y(0.0)) < 15.0 {
            println!(
                "START PROBE parked: {} {:?} heading {}",
                p.model, p.at, p.heading
            );
        }
    }
}

/// No two vehicles stand in one another's place where the town puts them (D-140's fourth addition;
/// the owner: "by the hospital, the jeep is spawning on top of the motorcycle"): in every town the
/// prints are made of, two steps in (the homes made late at the first step made too), every
/// vehicle's footprint (its box across the ground, turned as it stands, 0.15 m more each way)
/// meets no other's.
#[test]
fn no_two_vehicles_start_in_one_place() {
    let mut worst: Vec<String> = Vec::new();
    for seed in super::print::SEEDS {
        let mut g = Game::new(seed, &repo_root()).expect("a game");
        let _ = crate::laps::tests::joined(&mut g, "Ann");
        for _ in 0..2 {
            g.step();
        }
        // each one's footprint: its middle across the ground, its two half axes
        let feet: Vec<(usize, Vec3, Vec3, Vec3)> = g
            .vehs
            .iter()
            .enumerate()
            .filter_map(|(s, v)| {
                let (p, r) = pose(&g.world, v.built.chassis)?;
                let (a, b) = v.bounds;
                let mid = p + r * ((a + b) / 2.0);
                let half = (b - a) / 2.0 + Vec3::splat(0.15);
                let ax = (r * Vec3::X).with_y(0.0).normalize_or_zero() * half.x;
                let az = (r * Vec3::Z).with_y(0.0).normalize_or_zero() * half.z;
                // (its middle's height kept in y, for one over another: the helicopter on the
                // dealership's roof over the showroom's cars)
                Some((s, mid.with_y(mid.y), ax, az))
            })
            .collect();
        // (a tractor and its trailer coupled, and the limo's two halves, stand as one)
        let joined = |s: usize, t: usize| {
            g.hitches
                .iter()
                .any(|h| (h.tractor, h.trailer) == (s, t) || (h.tractor, h.trailer) == (t, s))
                || (g.vehs[s].model.starts_with("limo") && g.vehs[t].model.starts_with("limo"))
        };
        // (two boxes across the ground meet unless one of their four axes parts them)
        let parted = |a: &(usize, Vec3, Vec3, Vec3), b: &(usize, Vec3, Vec3, Vec3)| {
            if (a.1.y - b.1.y).abs() > 3.0 {
                return true;
            }
            let d = (b.1 - a.1).with_y(0.0);
            [a.2, a.3, b.2, b.3].iter().any(|axis| {
                let n = axis.normalize_or_zero();
                let reach = |x: Vec3, z: Vec3| x.dot(n).abs() + z.dot(n).abs();
                d.dot(n).abs() > reach(a.2, a.3) + reach(b.2, b.3)
            })
        };
        let mut met = Vec::new();
        for i in 0..feet.len() {
            for j in i + 1..feet.len() {
                if !parted(&feet[i], &feet[j]) && !joined(feet[i].0, feet[j].0) {
                    let (s, t) = (feet[i].0, feet[j].0);
                    met.push(format!(
                        "seed {seed}: the {} (slot {s}) at ({:.1}, {:.1}) and the {} (slot {t}) at ({:.1}, {:.1})",
                        g.vehs[s].model, feet[i].1.x, feet[i].1.z, g.vehs[t].model, feet[j].1.x, feet[j].1.z
                    ));
                }
            }
        }
        println!(
            "ONE PLACE seed {seed}: {} vehicles, {} met",
            feet.len(),
            met.len()
        );
        worst.extend(met);
    }
    for m in &worst {
        println!("ONE PLACE: {m}");
    }
    assert!(worst.is_empty(), "{} pairs met", worst.len());
}

/// An erased vehicle comes back only to a clear place (D-140's fourth addition; the owner: "by the
/// hospital, the jeep is spawning on top of the motorcycle"): the jeep by the fountain erased, and
/// the motorbike left standing on the jeep's place; when the jeep is due back it waits while the
/// motorbike is there, nothing made in its place; the motorbike taken off, the jeep comes back in
/// its place a second or so later, not on anything.
#[test]
fn an_erased_jeep_waits_for_the_motorbike_on_its_place() {
    let (mut g, _) = game();
    // (where the hospital's site has its car park, D-180's stage 4b addition)
    let site = g.city.sites.hospital;
    let jeep_at = site.point(Vec3::new(city::START_JEEP[0], 0.0, city::START_JEEP[1]));
    let near = |g: &Game, model: &str, at: Vec3| {
        g.vehs.iter().position(|v| {
            v.model == model
                && pose(&g.world, v.built.chassis)
                    .is_some_and(|(p, _)| p.with_y(0.0).distance(at) < 2.0)
        })
    };
    let jeep = near(&g, "jeep", jeep_at).expect("the jeep in its bay");
    let bike_at = site.point(Vec3::new(city::START_BIKE[0], 0.0, city::START_BIKE[1]));
    let bike = near(&g, "motorbike", bike_at).expect("the motorbike in its bay");
    g.erase_vehicle(jeep);
    // the motorbike left on the jeep's place
    let (model, group) = (g.vehs[bike].model, g.vehs[bike].group);
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(bike);
    let y = g.floor_at(jeep_at.x, jeep_at.z, 3.0);
    let bike = g
        .spawn_vehicle(
            model,
            file,
            group,
            jeep_at.with_y(y),
            site.heading(270.0),
            false,
            None,
        )
        .unwrap();
    for _ in 0..30 {
        g.step();
    }
    // (its time brought on, so the test need not wait half a minute)
    for gone in g.gone.iter_mut() {
        gone.due = g.tick + 1;
    }
    for _ in 0..150 {
        g.step();
    }
    let waited = near(&g, "jeep", jeep_at).is_none() && g.gone.iter().any(|x| x.model == "jeep");
    // the motorbike taken off its place, back to its own
    g.despawn_vehicle(bike);
    let back_at = g.tick;
    let mut came = None;
    for t in 0..150 {
        g.step();
        if came.is_none() && near(&g, "jeep", jeep_at).is_some() {
            came = Some(t as f32 * DT);
        }
    }
    let _ = back_at;
    println!(
        "ERASED JEEP BACK: waited while the motorbike stood in its place {waited}; back in its place {came:?} s after it was taken off"
    );
    assert!(waited, "made on the motorbike");
    assert!(came.is_some_and(|s| s < 2.5), "not back");
}
