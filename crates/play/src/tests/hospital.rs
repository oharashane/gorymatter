//! The dead start again in the hospital's lobby (D-80): where they land, that nobody lands in
//! another or in what lies there, that they are turned to the doors, and that they walk out.

use super::*;

/// A game with `n` players in it, each where joining puts them.
fn with_players(n: usize) -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    for _ in 0..n {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
    }
    for _ in 0..30 {
        g.step();
    }
    g
}

fn feet(g: &Game, k: usize) -> Option<Vec3> {
    g.players[k]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map(|c| Vec3::from(c.position()))
}

/// What a body standing at `at` would meet (the game's capsule, 5 cm up): the bodies.
fn meets(g: &Game, at: Vec3) -> Vec<BodyId> {
    let capsule = Shape::new_capsule(HEIGHT / 2.0 - RADIUS, RADIUS).unwrap();
    let q = oxijolt::CollideShape::new(
        &capsule,
        v3(at + Vec3::Y * (HEIGHT / 2.0 + 0.05)),
        Quat::IDENTITY.into(),
    );
    g.world
        .collide_shape(&q, &QueryFilter::new())
        .unwrap()
        .into_iter()
        .map(|h| h.body)
        .collect()
}

/// Steps until every player in `ks` is on their feet again (at most `secs`), draining the
/// events; the "reborn" ones.
fn until_back(g: &mut Game, ks: &[usize], secs: f32) -> (f32, Vec<Value>) {
    let mut reborn = Vec::new();
    let mut t = 0.0;
    while t < secs && ks.iter().any(|&k| g.players[k].mode != Mode::Walk) {
        g.step();
        t += DT;
        reborn.extend(g.events.drain(..).filter(|e| e["k"] == "reborn"));
    }
    (t, reborn)
}

#[test]
fn the_dead_start_again_in_the_hospital_lobby_facing_the_doors_and_walk_out() {
    let mut g = with_players(6);
    let h = g.city.hospital.clone().expect("a hospital");
    let [lx0, lz0, lx1, lz1] = h.lobby;
    let doors = Vec3::from(h.doors);
    // all six die at once, in the street where they joined
    for k in 0..6 {
        g.kill(k, Cause::Other).expect("dead");
    }
    let (t, reborn) = until_back(&mut g, &(0..6).collect::<Vec<_>>(), 10.0);
    let at: Vec<Vec3> = (0..6)
        .map(|k| feet(&g, k).expect("on their feet"))
        .collect();
    eprintln!(
        "HOSPITAL: six dead at once, back after {t:.2} s at {:?}; {} reborn events, yaw {:?}",
        at.iter()
            .map(|p| format!("({:.2}, {:.2}, {:.2})", p.x, p.y, p.z))
            .collect::<Vec<_>>(),
        reborn.len(),
        reborn.iter().map(|e| e["yaw"].as_f64()).collect::<Vec<_>>()
    );
    assert_eq!(reborn.len(), 6);
    for (k, e) in reborn.iter().enumerate() {
        assert_eq!(e["by"].as_u64(), Some(g.players[k].id as u64));
        assert!((e["yaw"].as_f64().unwrap() as f32 - h.facing).abs() < 1e-6);
    }
    let mut nearest = f32::MAX;
    for (i, p) in at.iter().enumerate() {
        assert!(
            p.x > lx0 && p.x < lx1 && p.z > lz0 && p.z < lz1,
            "{p} is not in the lobby"
        );
        // inside, standing on its floor, in nothing
        assert!((p.y - h.doors[1]).abs() < 0.1, "{p} is not on the floor");
        assert!(meets(&g, *p).is_empty(), "{p} stands in something");
        for q in &at[i + 1..] {
            nearest = nearest.min((*p - *q).with_y(0.0).length());
        }
    }
    eprintln!("HOSPITAL: the nearest two {nearest:.2} m apart");
    assert!(nearest >= 2.0 * RADIUS + 0.1);
    // facing the doors, they walk out through them: each one's time to be 1 m outside
    for k in 0..6 {
        g.players[k].input.yaw = h.facing;
        g.players[k].input.f = 1.0;
    }
    let mut out = [None; 6];
    for tick in 1..=600 {
        g.step();
        for (k, o) in out.iter_mut().enumerate() {
            // (1 m out past the doors the way they face, wherever the hospital's site has them)
            let out_way = Vec3::new(-h.facing.sin(), 0.0, -h.facing.cos());
            if o.is_none()
                && feet(&g, k).is_some_and(|p| (p - doors).with_y(0.0).dot(out_way) > 1.0)
            {
                *o = Some(tick as f32 * DT);
            }
        }
        if out.iter().all(|o| o.is_some()) {
            break;
        }
    }
    eprintln!("HOSPITAL: walking out, each 1 m past the doors after {out:.2?} s");
    assert!(out.iter().all(|o| o.is_some()), "someone did not get out");
}

#[test]
fn a_blocked_lobby_still_gives_the_nearest_clear_place() {
    let mut g = with_players(3);
    let h = g.city.hospital.clone().expect("a hospital");
    let first = Vec3::from(h.spawns[0]);
    // a jeep driven in, standing across the doors' first two rows
    let (model, group) = (g.vehs[0].model, g.vehs[0].group);
    let file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    g.despawn_vehicle(0);
    let jeep = Vec3::new(first.x + 0.7, 0.3, first.z);
    g.spawn_vehicle(model, file, group, jeep, 0.0, false, None)
        .unwrap();
    for _ in 0..60 {
        g.step();
    }
    let blocked = h
        .spawns
        .iter()
        .filter(|s| !meets(&g, Vec3::from(**s)).is_empty())
        .count();
    // player 1 dies at the nearest place left and lies there; started again, it stands in the
    // lobby
    let p1 = g.lobby_spot().expect("room");
    let c1 = g.players[1].character.unwrap();
    g.world
        .character_mut(c1)
        .unwrap()
        .set_position(v3(p1 + Vec3::Y * 0.05))
        .unwrap();
    g.step();
    g.kill(1, Cause::Other).expect("dead");
    let (_, reborn1) = until_back(&mut g, &[1], 10.0);
    let p2 = feet(&g, 1).expect("on their feet");
    let lying = h
        .spawns
        .iter()
        .filter(|s| !meets(&g, Vec3::from(**s)).is_empty())
        .count()
        - blocked;
    // player 0 dies in the street and comes back: where the lobby has room, nearest the doors
    let expect = g.lobby_spot().expect("room");
    g.kill(0, Cause::Other).expect("dead");
    let (t, reborn) = until_back(&mut g, &[0], 10.0);
    let back = feet(&g, 0).expect("on their feet");
    let index = |p: Vec3| {
        h.spawns
            .iter()
            .position(|s| (Vec3::from(*s) - p).with_y(0.0).length() < 0.05)
    };
    let apart = (back - p2).with_y(0.0).length();
    eprintln!(
        "HOSPITAL: the jeep blocks {blocked} of {} places, the body lying in them {lying} more; \
         player 1 died at place {:?} and came back at place {:?}; player 0 back after {t:.2} s \
         at ({:.2}, {:.2}), place {:?}, {apart:.2} m from player 1",
        h.spawns.len(),
        index(p1),
        index(p2),
        back.x,
        back.z,
        index(back),
    );
    assert!(blocked > 0, "the jeep blocked nothing");
    assert!(lying > 0, "the body blocked nothing");
    assert_eq!(reborn1.len(), 1);
    assert_eq!(reborn.len(), 1);
    assert_eq!(reborn[0]["by"].as_u64(), Some(g.players[0].id as u64));
    assert!((back - expect).with_y(0.0).length() < 0.05);
    for p in [p2, back] {
        assert!(meets(&g, p).is_empty(), "{p} stands inside something");
        let [lx0, lz0, lx1, lz1] = h.lobby;
        assert!(p.x > lx0 && p.x < lx1 && p.z > lz0 && p.z < lz1);
    }
    assert!(apart >= 2.0 * RADIUS + 0.1);
}

#[test]
fn a_full_lobby_falls_back_to_the_start_furthest_from_the_zombies() {
    // the lobby's one place (the rest taken away) taken by someone standing there: the old
    // starts, as before the hospital
    let mut g = with_players(2);
    let only = g.city.hospital.as_ref().unwrap().spawns[0];
    g.city.hospital.as_mut().unwrap().spawns = vec![only];
    let c = g.players[1].character.unwrap();
    g.world
        .character_mut(c)
        .unwrap()
        .set_position(v3(Vec3::from(only) + Vec3::Y * 0.05))
        .unwrap();
    g.step();
    assert!(g.lobby_spot().is_none());
    let far = g.far_start();
    g.kill(0, Cause::Other).expect("dead");
    let (_, reborn) = until_back(&mut g, &[0], 10.0);
    let back = feet(&g, 0).expect("on their feet");
    assert!(reborn.is_empty());
    assert!(
        (back - far).with_y(0.0).length() < 0.5,
        "{back} against {far}"
    );
}

/// This process's CPU time, all its threads, in clock ticks (`/proc/self/stat`).
fn cpu_ticks() -> u64 {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
    // (after the command's name in brackets: utime and stime are the 12th and 13th fields)
    let rest = &stat[stat.rfind(')').unwrap() + 2..];
    let f: Vec<&str> = rest.split_whitespace().collect();
    f[11].parse::<u64>().unwrap() + f[12].parse::<u64>().unwrap()
}

#[test]
fn the_hospital_costs_the_step_nothing_and_moves_nothing_else() {
    // the town with its hospital, and the same town with the hospital's solids taken out (the
    // server makes them last, so without them its world is the one before the hospital): 10 s
    // each, nobody in, stepped in turns of 5 s so the machine's load falls on both alike; the
    // CPU time of all the process's threads is the measure (the wall clock waits on the load),
    // and only alone: tests running beside it count in it (`-- the_hospital_costs --test-threads=1`)
    let with = Game::new(1987, &repo_root()).expect("a game");
    // (the same town, its hospital on the same site, as `Game::new` makes it, D-180's stage 4b
    // addition)
    let turn = std::env::var("PLAY_TOWN_TURN")
        .ok()
        .and_then(|v| v.trim().parse::<u8>().ok())
        .unwrap_or(0)
        % 4;
    let mut c = city::generate_town_placed(
        1987,
        city::layouts::Layout::Grid,
        turn,
        crate::town_hospital_asked().unwrap_or(0),
        crate::hills_high(),
    );
    let end = c.parts.len()
        - c.track_parts
        - c.last_parts
        - c.raised_parts
        - c.alley_parts
        - c.range_parts
        - c.charger_parts;
    c.parts.drain(end - c.hospital_parts..end);
    c.hospital_parts = 0;
    c.hospital = None;
    let without = Game::with_city(1987, &repo_root(), c).expect("a game");
    let mut games = [with, without];
    let (mut wall, mut cpu) = ([0.0f64; 2], [0u64; 2]);
    for _ in 0..2 {
        for (i, g) in games.iter_mut().enumerate() {
            let (t0, c0) = (Instant::now(), cpu_ticks());
            for _ in 0..300 {
                g.step();
            }
            wall[i] += t0.elapsed().as_secs_f64();
            cpu[i] += cpu_ticks() - c0;
        }
    }
    let steps = 600.0;
    // (but what stands on the north district's blocks round it, made with it since D-140: the
    // fountain's vehicles stand on the plaza's slab)
    let half = games[0].city.half;
    // (on the town's side of the band the hospital stands on, wherever its site has it, D-180's
    // stage 4b addition: read in its frame)
    let undo = games[0].city.sites.hospital.undo();
    let moved = !games[0].city.sites.hospital.is_home();
    let print = |g: &Game| {
        let mut s = String::new();
        for o in g.objs.iter().filter(|o| o.alive) {
            if let Some((p, r)) = o
                .body
                .and_then(|b| pose(&g.world, b))
                .filter(|(p, _)| undo.point(*p).z < half)
            {
                s += &format!("{:?}{:?}", p.to_array(), r.to_array());
            }
        }
        for z in &g.zombies {
            let pos = State::read(&g.world, &z.body).pos;
            // (on a moved hospital's band, as the objects there: at home every zombie, as ever)
            if !moved || pos.first().is_none_or(|p| undo.point(*p).z < half) {
                s += &format!("{:?}", pos);
            }
        }
        s
    };
    let same = print(&games[0]) == print(&games[1]);
    eprintln!(
        "HOSPITAL STEP: with it {:.2} ms a step (wall), {:.2} ms CPU of all threads; without its \
         solids {:.2} ms, {:.2} ms CPU; bodies {} against {}; every object and zombie in the same \
         place after 10 s: {same}",
        wall[0] * 1000.0 / steps,
        cpu[0] as f64 * 10.0 / steps,
        wall[1] * 1000.0 / steps,
        cpu[1] as f64 * 10.0 / steps,
        games[0].world.body_count(),
        games[1].world.body_count(),
    );
    assert!(same, "the hospital moved something else in the world");
}

#[test]
fn the_charging_posts_stand_clear_of_the_hospital() {
    // the posts (D-74) were placed before the hospital (D-80) was: neither may stand in the
    // other, on the towns the tests play
    for seed in [1987, 7] {
        let c = city::generate(seed);
        let end = c.parts.len()
            - c.track_parts
            - c.last_parts
            - c.raised_parts
            - c.alley_parts
            - c.range_parts
            - c.charger_parts;
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        // (its building's walls and slabs, not the north district's blocks round it, made with it
        // since D-140, nor the plaza's lamps)
        for p in &c.parts[end - c.hospital_parts..end] {
            if let city::Part::Box { b, .. } = p
                && b[4] - b[1] > 2.0
                && (b[3] - b[0]).max(b[5] - b[2]) > 1.0
            {
                lo = [lo[0].min(b[0]), lo[1].min(b[2])];
                hi = [hi[0].max(b[3]), hi[1].max(b[5])];
            }
        }
        assert!(
            c.hospital_parts > 0 && lo[0] < hi[0],
            "seed {seed}: no hospital"
        );
        assert!(!c.chargers.is_empty(), "seed {seed}: no posts");
        for post in &c.chargers {
            let [x, _, z] = post.at;
            let inside = x > lo[0] - 1.0 && x < hi[0] + 1.0 && z > lo[1] - 1.0 && z < hi[1] + 1.0;
            println!(
                "seed {seed}: post at ({x:.1}, {z:.1}); hospital x {:.1}..{:.1}, z {:.1}..{:.1}",
                lo[0], hi[0], lo[1], hi[1]
            );
            assert!(
                !inside,
                "seed {seed}: a charging post at ({x:.1}, {z:.1}) stands in the hospital"
            );
        }
    }
}
