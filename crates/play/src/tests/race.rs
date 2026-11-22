//! Races on the race track (D-136): the clear switch, the start's count and its lights, the go and
//! its entrants, a jump start, the finish to a share of a tick and the photo finish's screens.
//!
//!     cargo test -p play --release race:: -- --test-threads=3

use super::*;
use crate::laps::{FOOT, Ride, Run};
use crate::race::{LAMP, LAMPS, Phase, WAIT};
const RACE_LAPS: u32 = 3;
use crate::screen::{COLS, LINES, ink};

/// A game stepped once (the track made), with named players.
fn game(names: &[&str]) -> (Game, Vec<u32>) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let ids = names
        .iter()
        .map(|n| crate::laps::tests::joined(&mut g, n))
        .collect();
    g.step();
    (g, ids)
}

/// A sedan as the game tunes it set down at `at` facing west (the race's way): its slot.
fn sedan(g: &mut Game, at: Vec3, slot: usize) -> usize {
    let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    let y = g.floor_at(at.x, at.z, 3.0);
    g.spawn_vehicle(
        model,
        file,
        group,
        Vec3::new(at.x, y, at.z),
        -90.0,
        false,
        None,
    )
    .unwrap()
}

/// Player `k` on foot at (x, z).
fn put(g: &mut Game, k: usize, x: f32, z: f32) {
    let y = g.floor_at(x, z, 4.0) + 0.05;
    let cid = g.players[k].character.unwrap();
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(Vec3::new(x, y, z)))
        .unwrap();
    g.players[k].vel = Vec3::ZERO;
}

/// The clear switch: a car in the pole box stays, one off the grid goes, one with someone in it
/// stays; a dead zombie on the track fades; a crate thrown onto it goes; the switch's lever up.
#[test]
fn the_clear_switch_clears_the_track_but_the_grid() {
    let (mut g, ids) = game(&["Ann", "Bo", "Cy"]);
    let track = g.city.track.clone().unwrap();
    let sedans: Vec<usize> = (0..g.vehs.len())
        .filter(|&s| g.vehs[s].model == "sedan")
        .take(3)
        .collect();
    let (pole, _) = track.grid[0];
    let mid = |x: f32| Vec3::new(x, 0.0, track.line[0].z + city::TRACK_WIDTH / 2.0);
    let kept = sedan(&mut g, pole, sedans[0]);
    let off = sedan(&mut g, mid(-120.0), sedans[1]);
    let driven = sedan(&mut g, mid(-160.0), sedans[2]);
    let kb = g.players.iter().position(|p| p.id == ids[1]).unwrap();
    g.enter_running(kb, driven).expect("Bo in it");
    // Cy on foot on the track, off the grid
    let kc = g.players.iter().position(|p| p.id == ids[2]).unwrap();
    {
        let at = mid(-60.0);
        let y = g.floor_at(at.x, at.z, 3.0) + 0.05;
        let cid = g.players[kc].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(at.with_y(y)))
            .unwrap();
    }
    // a crate onto the track, a dead zombie on it
    let crate_obj = (0..g.objs.len())
        .find(|&i| g.objs[i].alive && g.objs[i].mat == "wood" && g.objs[i].body.is_some())
        .expect("a crate");
    let cb = g.objs[crate_obj].body.unwrap();
    let _ = g.world.body_mut(cb).unwrap().set_position(
        v3(mid(-200.0) + Vec3::Y * 0.6),
        oxijolt::Activation::Activate,
    );
    g.spawn_zombie(mid(-240.0), 0.0).expect("a zombie");
    let z = g.zombies.len() - 1;
    if let Ok(mut r) = g.world.ragdoll_mut(g.zombies[z].body.id) {
        r.stop_motors();
    }
    g.zombies[z].brain = None;
    g.zombies[z].settle = 0;
    for _ in 0..((12.0 / DT) as u64) {
        g.step();
    }
    let dead_before = g.pieces.len();
    assert!(dead_before > 0, "the zombie's remains");
    // E on the switch
    let ka = g.players.iter().position(|p| p.id == ids[0]).unwrap();
    let n = g.events.len();
    g.race_clear(ka);
    let ev = g.events[n..]
        .iter()
        .find(|e| e["k"] == "cleared")
        .cloned()
        .expect("a cleared event");
    let standing = |g: &Game, s: usize| pose(&g.world, g.vehs[s].built.chassis).is_some();
    println!(
        "CLEAR: {ev}; the pole car standing {}, the one off the grid {}, Bo's {}; remains {} to {}",
        standing(&g, kept),
        standing(&g, off),
        standing(&g, driven),
        dead_before,
        g.pieces.len()
    );
    assert!(standing(&g, kept), "the pole car went");
    assert!(!standing(&g, off), "the car off the grid stayed");
    assert!(!standing(&g, driven), "Bo's car stayed");
    // Bo out of it and Cy off the track, both on their feet in the pits, apart, on the floor
    let bay = g.city.pits.as_ref().unwrap().ground;
    let feet = |g: &Game, k: usize| {
        let cid = g.players[k].character.unwrap();
        Vec3::from(g.world.character(cid).unwrap().position())
    };
    for _ in 0..30 {
        g.step();
    }
    // (zapped there by the robots' zap, D-193: waited out)
    g.settle_transits();
    let (b, c) = (feet(&g, kb), feet(&g, kc));
    println!("CLEAR: Bo set down at {b}, Cy at {c}");
    for (who, k, at) in [("Bo", kb, b), ("Cy", kc, c)] {
        assert!(matches!(g.players[k].mode, Mode::Walk), "{who} not on foot");
        assert!(
            // (in the garage or behind the stand, off the pit lane: the pits inside the track
            // since D-140, their mirror in the bay behind the closing wall)
            at.x > bay[0] && at.x < bay[2] && at.z > bay[1] && at.z < bay[3] - 15.0,
            "{who} not in the pits: {at}"
        );
        assert!(at.y.abs() < 0.3, "{who} not on the floor: {at}");
    }
    assert!(
        b.with_y(0.0).distance(c.with_y(0.0)) > 1.4,
        "on top of each other"
    );
    assert_eq!(ev["people"], 2);
    assert!(!g.objs[crate_obj].alive, "the crate stayed");
    assert!(g.pieces.len() < dead_before, "the remains stayed");
    assert!(ev["vehicles"].as_u64() >= Some(1) && ev["loose"].as_u64() >= Some(1));
    let lever = g.race.clear.as_ref().and_then(|s| s.lever).unwrap();
    assert!(g.objs[lever].fixed.is_some());
}

/// The start switch from the pole car's seat looking right, and on foot by it; its count: the
/// first red 5 s after E, a red a second, out (the go) a second after the fifth; whoever stands on
/// the grid entered with their lap begun at the go, one who crossed the line before it a jump
/// start; their finishes after three laps to a share of a tick, the photo board's screens.
#[test]
fn a_race_starts_on_the_lights_and_finishes_in_a_photo() {
    let (mut g, ids) = game(&["Ann", "Bo", "Cy"]);
    let track = g.city.track.clone().unwrap();
    let (pole, _) = track.grid[0];
    let (second, _) = track.grid[1];
    let k: Vec<usize> = ids
        .iter()
        .map(|id| g.players.iter().position(|p| p.id == *id).unwrap())
        .collect();
    // the pole car's driver looking right sees the switch
    let slot = (0..g.vehs.len())
        .find(|&s| g.vehs[s].model == "sedan")
        .unwrap();
    let car = sedan(&mut g, pole, slot);
    g.enter_running(k[2], car).expect("Cy in pole");
    for _ in 0..20 {
        g.step();
    }
    g.players[k[2]].input.look = [-1.0, 0.0];
    assert_eq!(g.usable(k[2]), Some(usable::Use::RaceStart));
    g.players[k[2]].input.look = [0.0, 0.0];
    assert_ne!(g.usable(k[2]), Some(usable::Use::RaceStart));
    // Ann and Bo on foot on the grid; Ann presses
    put(&mut g, k[0], second.x, second.z);
    put(&mut g, k[1], second.x + 8.0, second.z);
    for _ in 0..30 {
        g.step();
    }
    // one lap unless set (D-136's addition); the buttons beside the switch take it to three
    assert!(g.lights_pages()[0][LINES - 1].1.starts_with(" 1 LAP "));
    g.race_laps_button(k[0], true);
    g.race_laps_button(k[0], true);
    g.race_laps_button(k[0], true);
    g.race_laps_button(k[0], false);
    assert_eq!(g.next_laps(), 3);
    assert!(g.lights_pages()[0][LINES - 1].1.starts_with(" 3 LAPS "));
    let t0 = g.tick + 1;
    g.race_start(k[0]);
    assert_eq!(g.race.phase(), Phase::Waiting(g.tick));
    let lamps = |g: &Game| -> usize {
        let rows = g.lights_pages();
        rows[0][4].1.matches('█').count() / 6
    };
    let mut seen = Vec::new();
    while !matches!(g.race.phase(), Phase::Racing(_)) {
        g.step();
        let n = lamps(&g);
        if seen.last().map(|l: &(usize, u64)| l.0) != Some(n) {
            seen.push((n, g.tick - t0));
        }
        // (Bo walks over the line in the reds: a jump start)
        if matches!(g.race.phase(), Phase::Lights(_)) && g.race.jumps.is_empty() {
            if let Some(r) = g.lap_runs.get_mut(&ids[1]) {
                r.crossed = Some((true, 0.5));
            }
            g.race_tick(&[]);
        }
        assert!(g.tick - t0 < 1000, "no go");
    }
    let Phase::Racing(go) = g.race.phase() else {
        unreachable!()
    };
    println!(
        "RACE: lamps lit (count, ticks after E) {seen:?}; the go {} ticks after E; entrants {:?}",
        go - t0 + 1,
        g.race
            .entrants
            .iter()
            .map(|e| (e.name.clone(), e.model, e.jump))
            .collect::<Vec<_>>()
    );
    let want: Vec<u64> = (1..=LAMPS).map(|n| WAIT + (n - 1) * LAMP).collect();
    let lit: Vec<u64> = seen.iter().filter(|s| s.0 > 0).map(|s| s.1 + 1).collect();
    assert_eq!(lit, want, "a red a second from 5 s");
    assert_eq!(
        go - t0 + 1,
        WAIT + LAMPS * LAMP,
        "out a second after the fifth"
    );
    assert_eq!(lamps(&g), 0, "all out at the go");
    assert_eq!(g.race.entrants.len(), 3);
    for e in &g.race.entrants {
        assert_eq!(g.lap_runs[&e.id].start, Some(go));
        assert_eq!(e.jump, e.id == ids[1], "{}", e.name);
    }
    assert!(
        g.timing_pages()[0][11].1.contains("JUMP START Bo"),
        "{:?}",
        g.timing_pages()[0][11]
    );
    // three laps each, fed to the race as the laps would: Ann first, Cy 12.25 ticks after,
    // Bo after that; at Ann's last crossing Cy 1.5 m and Bo 6 m short of the line
    let line = track.line[0];
    let fwd = track.forward;
    for lap in 1..=RACE_LAPS {
        let finish = go + 3000 * lap as u64;
        for (who, extra, share) in [(0usize, 0u64, 0.25f32), (2, 12, 0.5), (1, 40, 0.0)] {
            g.tick = finish + extra;
            let id = ids[who];
            if let Some(r) = g.lap_runs.get_mut(&id) {
                r.crossed = Some((true, share));
            }
            if lap == RACE_LAPS && who == 0 {
                // where each was over the winner's last tick
                for (w, short, d) in [(0usize, 0.0f32, 4.0f32), (2, 1.5, 8.0), (1, 6.0, 12.0)] {
                    let r = g.lap_runs.get_mut(&ids[w]).unwrap();
                    let at = Vec3::new(line.x, 0.0, line.z + d) - fwd * short;
                    r.prev = at - fwd * 0.7 * 0.25;
                    r.at = at + fwd * 0.7 * 0.75;
                }
            }
            let model = g.lap_runs[&id].model;
            g.race_tick(&[(id, model, 3000)]);
        }
    }
    assert!(
        matches!(g.race.phase(), Phase::Done(_)),
        "{:?}",
        g.race.phase()
    );
    let fin = |name: &str| {
        g.race
            .entrants
            .iter()
            .find(|e| e.name == name)
            .and_then(|e| e.finish)
            .unwrap()
    };
    println!(
        "RACE finishes (ticks after the go): Ann {:.2}, Cy {:.2}, Bo {:.2}",
        fin("Ann"),
        fin("Cy"),
        fin("Bo")
    );
    assert!((fin("Ann") - (9000.0 - 1.0 + 0.25)).abs() < 1e-6);
    assert!((fin("Cy") - fin("Ann") - 12.25).abs() < 1e-6);
    let top = g.photo_pages(false);
    let side = g.photo_pages(true);
    for (t, rows) in [("TOP", &top[0]), ("SIDE", &side[0])] {
        for (c, s) in rows {
            eprintln!("PHOTO {t} {c:>2} |{s:<40}|");
        }
    }
    assert!(
        top[0]
            .iter()
            .any(|(c, s)| *c == ink::YELLOW && s.contains('1'))
    );
    assert!(
        top[0].iter().any(|(_, s)| s.contains('2')) && top[0].iter().any(|(_, s)| s.contains('3'))
    );
    assert!(
        side[0]
            .iter()
            .any(|(_, s)| s.contains("+12.2 T") || s.contains("+12.3 T"))
    );
    assert!(
        side[0]
            .iter()
            .any(|(_, s)| s.contains("Bo") && s.ends_with(" J"))
    );
    assert!(g.timing_pages()[0][11].1.contains("WON BY Ann"));
    for rows in top.iter().chain(&side) {
        assert!(
            rows.len() == LINES
                && rows
                    .iter()
                    .all(|(c, s)| *c < 16 && s.chars().count() <= COLS)
        );
    }
    let _ = (FOOT, Ride::Foot, Run::new(Ride::Foot, FOOT, Vec3::ZERO));
}

/// The clear switch takes what was left anywhere inside the track's fences (D-140's third addition;
/// the owner: "i think the "clear track" button could be more aggressive, i think it doesn't clean
/// cars that are driven from outside into the track and then abandoned in the sand or grass"): a
/// sedan driven off the highway through the east gate onto the grass inside the track and left
/// there, another driven through it and across the track into the sand and left there, a third
/// left in the stand's bay: all go; a car standing in a pit box stays, one with someone in it on
/// the grass stays, its driver in it, and the monster truck at its home there stays, as does the
/// record board by the switches knocked loose (it stands itself up again, D-157). The switch stands
/// with the start switch.
#[test]
fn the_clear_switch_takes_cars_left_on_the_grass_and_in_the_sand() {
    let (mut g, ids) = game(&["Ann", "Bo"]);
    let h0 = g.city.half + city::HW_VERGE;
    let p = g.city.pits.clone().unwrap();
    let sedans: Vec<usize> = (0..g.vehs.len())
        .filter(|&s| g.vehs[s].model == "sedan")
        .take(5)
        .collect();
    assert_eq!(sedans.len(), 5, "five sedans in the town");
    let ka = g.players.iter().position(|q| q.id == ids[0]).unwrap();
    let kb = g.players.iter().position(|q| q.id == ids[1]).unwrap();
    // the east gate open; from the highway's east straight in through it
    let gate = g
        .gates
        .iter()
        .position(|d| d.name == "east")
        .expect("the east gate");
    g.set_gate(gate, true);
    for _ in 0..240 {
        g.step();
    }
    let road = h0 + city::HW_WIDTH / 2.0;
    let grass = h0 + (city::WALL_OUT + city::TRACK_IN) / 2.0;
    let sand = h0 + (city::TRACK_OUT + city::EDGE_IN) / 2.0;
    let drive_in = |g: &mut Game, slot: usize, to: Vec3| {
        // (on the highway's outer lane before the gate, facing it)
        let at = Vec3::new(h0 + city::HW_WIDTH - 3.0, 0.0, 0.0);
        let y = g.floor_at(at.x, at.z, 3.0);
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        let s = g
            .spawn_vehicle(model, file, group, at.with_y(y), 90.0, false, None)
            .unwrap();
        g.enter_running(ka, s).expect("Ann in it");
        for _ in 0..30 {
            g.step();
        }
        // (straight in through the gate, on to 4 m short of the track, then back to where it is
        // left: turned at the grass's middle, 1.6 m past the gate's open leaves, the sedan on its
        // springs caught a leaf with its corner and stuck there, D-204's addition)
        let marks = [at, Vec3::new(h0 + city::TRACK_IN - 4.0, 0.0, 0.0), to];
        let d = super::pits::drive_marks(g, ka, s, &marks, 15.0, 60.0);
        g.players[ka].input.f = -1.0;
        for _ in 0..90 {
            g.step();
        }
        g.players[ka].input.f = 0.0;
        g.exit_vehicle(ka);
        for _ in 0..10 {
            g.step();
        }
        let (q, _) = pose(&g.world, g.vehs[s].built.chassis).unwrap();
        (s, d.reached, q)
    };
    let (on_grass, r1, q1) = drive_in(&mut g, sedans[0], Vec3::new(grass, 0.0, -14.0));
    let (in_sand, r2, q2) = drive_in(&mut g, sedans[1], Vec3::new(sand, 0.0, 6.0));
    // one in the stand's bay, one in a pit box, Bo in one on the grass
    let [bx0, bz0, bx1, bz1] = p.bay;
    let in_bay = sedan(
        &mut g,
        Vec3::new((bx0 + bx1) / 2.0 - 30.0, 0.0, (bz0 + bz1) / 2.0 - 8.0),
        sedans[2],
    );
    let b = p.boxes[1];
    let in_box = sedan(
        &mut g,
        Vec3::new((b[0] + b[2]) / 2.0, 0.0, (b[1] + b[3]) / 2.0),
        sedans[3],
    );
    let driven = sedan(&mut g, Vec3::new(grass, 0.0, -40.0), sedans[4]);
    g.enter_running(kb, driven).expect("Bo in it");
    put(&mut g, ka, road, 60.0);
    for _ in 0..60 {
        g.step();
    }
    // the record board by the switches knocked loose from its foot (it stands itself up again a
    // minute on, D-157): the clearing leaves it
    let rb = g
        .things
        .iter()
        .position(|t| t.kind == city::Thing::RecordBoard)
        .expect("the record board");
    if let Some(weld) = g.things[rb].weld.take() {
        let _ = g.world.remove_constraint(weld);
    }
    let rb_obj = g
        .objs
        .iter()
        .position(|o| o.body == Some(g.things[rb].body));
    let d = |q: Vec3| city::out_of(q, h0);
    g.race_clear(ka);
    g.step();
    let standing = |g: &Game, s: usize| pose(&g.world, g.vehs[s].built.chassis).is_some();
    let sw = g.race.clear.as_ref().unwrap().at;
    let st = g.race.start.as_ref().unwrap().at;
    println!(
        "CLEAR WIDER: driven in through the east gate, left on the grass ({:.1} m out of the highway's edge, reached {r1}) standing {}, in the sand ({:.1} m out, reached {r2}) standing {}; in the bay {}; in a pit box {}; Bo's on the grass {}, Bo in it {}; the clear switch {:.1} m from the start switch",
        d(q1),
        standing(&g, on_grass),
        d(q2),
        standing(&g, in_sand),
        standing(&g, in_bay),
        standing(&g, in_box),
        standing(&g, driven),
        matches!(g.players[kb].mode, Mode::Drive { veh } if veh == driven),
        sw.with_y(0.0).distance(st.with_y(0.0))
    );
    assert!(r1 && r2, "not driven in");
    assert!(
        d(q1) > city::WALL_OUT && d(q1) < city::TRACK_IN,
        "not left on the grass"
    );
    assert!(
        d(q2) > city::TRACK_OUT && d(q2) < city::EDGE_IN,
        "not left in the sand"
    );
    assert!(!standing(&g, on_grass) && !standing(&g, in_sand) && !standing(&g, in_bay));
    assert!(standing(&g, in_box), "the pit box's car went");
    assert!(
        standing(&g, driven) && matches!(g.players[kb].mode, Mode::Drive { veh } if veh == driven)
    );
    assert!(sw.with_y(0.0).distance(st.with_y(0.0)) < 5.0);
    assert!(
        rb_obj.is_none_or(|o| g.objs[o].alive) && g.world.body(g.things[rb].body).is_ok(),
        "the record board was cleared away"
    );
    // (the monster truck at its home on the grass inside the north straight stays)
    let monster = g.vehs.iter().position(|v| v.model == "monster").unwrap();
    assert!(
        standing(&g, monster),
        "the monster truck went from its home"
    );
}
