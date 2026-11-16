//! Lap times on the race track (D-135), with a car driven round it in the game.
//!
//!     cargo test -p play --release laps:: -- --test-threads=3

use super::*;
use crate::laps::{self, FOOT, lap_time};

/// A sedan as the game tunes it, driven by a named player round the whole track at a held
/// speed (steering at the track's middle line ahead, as the tests' drivers do): one lap counted,
/// its ticks those between the two ticks this test saw the car's middle cross the start line,
/// shown on the timing tower while under way and on the leaderboard after.
#[test]
fn a_lap_driven_round_the_track_is_counted() {
    let kmh = 130.0;
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let ann = laps::tests::joined(&mut g, "Ann");
    g.step();
    let c = &g.city;
    let m = laps::tests::middle(c);
    let at = laps::tests::line_at(c, &m);
    // the line to follow: every 5 m round from 40 m before the start line to 60 m past it
    let marks = laps::tests::along(c, &m, at - 40.0, at + m.2 + 60.0, 5.0, 0.0);
    let tr = c.track.as_ref().unwrap();
    let (x, z0, z1) = (
        tr.line[0].x,
        tr.line[0].z.min(tr.line[1].z),
        tr.line[0].z.max(tr.line[1].z),
    );
    // the sedan on the track's middle line 40 m before the start line, facing the race's way,
    // already at speed, in fourth
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "sedan")
        .expect("a sedan");
    let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    let start = marks[0] + Vec3::Y * 0.3;
    let way = (marks[1] - marks[0]).with_y(0.0).normalize();
    let slot = g
        .spawn_vehicle(
            model,
            file,
            group,
            start,
            way.x.atan2(way.z).to_degrees(),
            false,
            None,
        )
        .unwrap();
    let k = g.players.iter().position(|p| p.id == ann).unwrap();
    g.enter_running(k, slot).expect("in it");
    g.set_gear(slot, 4);
    let bodies: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
        .chain(g.vehs[slot].built.panels.iter().map(|p| p.body))
        .collect();
    for &b in &bodies {
        if let Ok(mut b) = g.world.body_mut(b) {
            b.activate();
            let _ = b.set_linear_velocity((way * 100.0 / 3.6).into());
        }
    }
    // the line every metre, to steer by
    let mut line: Vec<Vec3> = Vec::new();
    for w in marks.windows(2) {
        let n = w[0].distance(w[1]).ceil().max(1.0) as usize;
        line.extend((0..n).map(|i| w[0].lerp(w[1], i as f32 / n as f32)));
    }
    let ch = g.vehs[slot].built.chassis;
    let mut near = 0usize;
    let mut last = pose(&g.world, ch).unwrap().0;
    let mut crossed: Vec<u64> = Vec::new();
    let mut seen_under_way = false;
    let (mut slowest, mut fastest) = (f32::MAX, 0.0f32);
    for _ in 0..(150.0 / DT) as usize {
        let (p, r) = pose(&g.world, ch).unwrap();
        // (the tick the game is about to take, in which it looks at this move)
        if last.x >= x && p.x < x && (z0..=z1).contains(&p.z) {
            crossed.push(g.tick + 1);
        }
        last = p;
        let vel = Vec3::from(g.world.body(ch).unwrap().linear_velocity());
        let speed = vel.dot(r * Vec3::Z) * 3.6;
        if crossed.len() == 1 {
            slowest = slowest.min(speed);
            fastest = fastest.max(speed);
        }
        let to = (near + 40).min(line.len());
        let flat = |q: Vec3| (q - p).with_y(0.0).length();
        if let Some(k) = (near..to).min_by(|&a, &b| flat(line[a]).total_cmp(&flat(line[b]))) {
            near = k;
        }
        if near + 2 >= line.len() {
            break;
        }
        let ahead = line[(near + 6 + (speed / 3.6 * 0.6) as usize).min(line.len() - 1)];
        let f = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
        let want = (ahead - p).with_y(0.0).normalize_or_zero();
        let err = f.cross(want).y.atan2(f.dot(want));
        let input = &mut g.players[k].input;
        input.s = (-err / 0.35).clamp(-1.0, 1.0);
        let gas = (0.4 + 0.12 * (kmh - speed)).clamp(0.0, 1.0);
        input.f = if speed > kmh + 8.0 { -0.6 } else { gas };
        g.step();
        assert!(
            matches!(g.players[k].mode, Mode::Drive { .. }),
            "Ann out of the car"
        );
        assert!((r * Vec3::Y).y > 0.5, "the sedan rolled at {p}");
        if crossed.len() == 1 && !seen_under_way && near * 2 > line.len() {
            let t = g.timing_pages();
            seen_under_way = t[0][3].1.contains("Ann") && t[0][3].1.contains("sedan");
            if seen_under_way {
                println!("LAP TIMING halfway: {:?}", t[0][3].1);
            }
        }
    }
    let bests = g.records.bests();
    println!(
        "LAP DRIVEN: the line crossed at ticks {crossed:?}; the laps {:?}; {:.0} to {:.0} km/h on the lap",
        bests
            .iter()
            .map(|l| (l.name.clone(), l.model.clone(), l.ticks, lap_time(l.ticks)))
            .collect::<Vec<_>>(),
        slowest,
        fastest
    );
    assert_eq!(crossed.len(), 2, "over the line twice");
    assert_eq!(bests.len(), 1);
    assert_eq!(
        (bests[0].name.as_str(), bests[0].model.as_str()),
        ("Ann", "sedan")
    );
    assert_eq!(bests[0].ticks, crossed[1] - crossed[0], "timed to the tick");
    assert!(seen_under_way, "never on the timing tower while under way");
    let top = &g.laps_pages()[0];
    assert!(top[2].1.contains("Ann") && top[2].1.contains(&lap_time(bests[0].ticks)));
    // the first lap in the sedan took its record (D-157), said to everyone
    assert_eq!(
        g.records.record("sedan").map(|l| l.ticks),
        Some(bests[0].ticks)
    );
    assert_eq!(g.records.last().map(|l| l.ticks), Some(bests[0].ticks));
    // (and nothing on foot: Ann drove it)
    assert!(g.records.bests().iter().all(|l| l.model != FOOT));
}

/// The race track's lap records boards stand themselves up again (D-157's addition; the owner:
/// "also if the record billboards get knocked over, they should fix themselves after a minute"):
/// the record board behind the start switch and the start gantry pushed over at their tops until
/// their welds give, and the leaderboard's and the photo board's glass shot out, at the same tick;
/// a minute on, the record board waits while a player stands in its place, and stands again,
/// whole, once they step out of it: at its anchor, upright, welded, its light lit, its screen fed;
/// the gantry stands again where it was, and the glass is whole again and fed.
#[test]
fn a_knocked_down_board_stands_again_a_minute_later() {
    use crate::breakables::MEND_TICKS;
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let ann = laps::tests::joined(&mut g, "Ann");
    g.step();
    let find = |g: &Game, k: city::Thing| g.things.iter().position(|f| f.kind == k).unwrap();
    let (rb, lb) = (
        find(&g, city::Thing::RecordBoard),
        find(&g, city::Thing::LapBoard),
    );
    let body = g.things[rb].body;
    let home = g.things[rb].anchor.expect("held");
    let lights = g.things[rb].own_lights.clone();
    assert_eq!(lights.len(), 1);
    // (Ann out of the town's way meanwhile, on the track 30 m before the board)
    let k = g.players.iter().position(|p| p.id == ann).unwrap();
    g.set_down(k, home + Vec3::new(0.0, 1.0, 30.0));
    // the record board's screen, found by its glass on the board's body: the last screen hung on
    // a thing of the town's (D-157; a board made after the things, the robot race's by the pit lane,
    // D-173, is not one, nor the robots' broadcast's screens the game makes after it, D-178), on the
    // records feed
    let screen = g
        .screens
        .iter()
        .position(|s| s.glass.is_some_and(|q| q.0 == body))
        .expect("its screen");
    let on_things = g
        .screens
        .iter()
        .rposition(|s| {
            s.glass.is_some_and(|q| {
                g.things.iter().any(|t| {
                    t.body == q.0
                        && !matches!(
                            t.kind,
                            city::Thing::BroadcastRoof
                                | city::Thing::BroadcastWall
                                | city::Thing::HighwayGantry
                        )
                })
            })
        })
        .expect("screens on things");
    assert_eq!(screen, on_things);
    assert_eq!(g.screens[screen].feed, screen::Feed::Records);
    // shot out: the leaderboard's glass
    let lbody = g.things[lb].body;
    let li = g
        .screens
        .iter()
        .position(|s| s.glass.is_some_and(|q| q.0 == lbody))
        .unwrap();
    let face = g.screens[li].at;
    assert!(g.screen_shot(lbody, face, ann));
    // and the photo board's first glass, and the start gantry pushed over the same way below
    let pb = find(&g, city::Thing::PhotoBoard);
    let pbody = g.things[pb].body;
    let pi = g
        .screens
        .iter()
        .position(|s| s.glass.is_some_and(|q| q.0 == pbody))
        .unwrap();
    let pface = g.screens[pi].at;
    assert!(g.screen_shot(pbody, pface, ann));
    let gt = find(&g, city::Thing::StartGantry);
    let gbody = g.things[gt].body;
    let ghome = g.things[gt].anchor.expect("held");
    let glights: Vec<usize> = g.things[gt].own_lights.clone();
    // pushed over: 200 kN at the frame's top, out of its face, until its weld gives
    let mut gave = None;
    for t in 0..60 {
        if g.things[rb].weld.is_some() {
            if let Ok(mut b) = g.world.body_mut(body) {
                let _ = b.add_force_at_point(
                    oxijolt::Vec3::new(0.0, 0.0, -200_000.0),
                    oxijolt::RVec3::new(home.x, home.y + 5.1, home.z),
                );
            }
        }
        // (the gantry pushed back along the straight at its beam's top, 400 kN)
        if g.things[gt].weld.is_some() {
            if let Ok(mut b) = g.world.body_mut(gbody) {
                let _ = b.add_force_at_point(
                    oxijolt::Vec3::new(-400_000.0, 0.0, 0.0),
                    oxijolt::RVec3::new(ghome.x, ghome.y + 10.5, ghome.z),
                );
            }
        }
        g.step();
        if g.things[rb].weld.is_none() && g.things[gt].weld.is_none() {
            gave = Some(t);
            break;
        }
    }
    assert!(gave.is_some(), "the record board or the gantry never gave");
    let fell = g.tick;
    for _ in 0..120 {
        g.step();
    }
    let lying = pose(&g.world, body).unwrap();
    println!(
        "MEND: the record board gave at tick {fell}; 2 s on its middle at {:?}, upright {:.2}",
        lying.0,
        (lying.1 * Vec3::Y).y
    );
    assert!(g.dead_lights.contains(&lights[0]), "its light still lit");
    // a minute less a second on: still down, the glass still out
    while g.tick < fell + MEND_TICKS - 60 {
        g.step();
    }
    assert!(g.things[rb].weld.is_none() && g.screens[li].dead);
    // Ann stands in its place: it waits for her
    g.set_down(k, home + Vec3::new(0.0, 1.0, 0.6));
    while g.tick < fell + MEND_TICKS + 120 {
        g.step();
    }
    let ann_at = g.player_at(k).unwrap();
    println!("MEND: Ann at {ann_at:?} at tick {}", g.tick);
    assert!(g.things[rb].weld.is_none(), "stood up into Ann");
    // the leaderboard and the photo board, with nobody in their places, whole at the minute, fed
    // again; the gantry stood again over the track, its start lights' screens fed
    assert!(!g.screens[li].dead, "the leaderboard's glass still out");
    assert!(!g.screens[pi].dead, "the photo board's glass still out");
    assert!(g.things[gt].weld.is_some(), "the gantry still down");
    let (gp, gq) = pose(&g.world, gbody).unwrap();
    println!(
        "MEND: the gantry {:.4} m from home, upright {:.4}",
        gp.distance(ghome),
        (gq * Vec3::Y).y
    );
    assert!(gp.distance(ghome) < 0.02 && (gq * Vec3::Y).y > 0.9999);
    assert!(glights.iter().all(|l| !g.dead_lights.contains(l)));
    // she steps away: it stands within a second
    let n = g.events.len();
    g.set_down(k, home + Vec3::new(0.0, 1.0, 30.0));
    let away = g.tick;
    while g.things[rb].weld.is_none() && g.tick < away + 120 {
        g.step();
    }
    let stood = g.tick;
    assert!(g.things[rb].weld.is_some(), "never stood again");
    for _ in 0..120 {
        g.step();
    }
    let (p, q) = pose(&g.world, body).unwrap();
    println!(
        "MEND: stood again {} ticks after she stepped away, {:.1} s after it gave; 2 s on at {p:?}, {:.4} m from home, upright {:.4}",
        stood - away,
        (stood - fell) as f32 / 60.0,
        p.distance(home),
        (q * Vec3::Y).y
    );
    assert!(
        p.distance(home) < 0.02,
        "not at home: {p:?} against {home:?}"
    );
    assert!((q * Vec3::Y).y > 0.9999);
    assert!(!g.dead_lights.contains(&lights[0]), "its light still out");
    assert!(!g.screens[screen].dead && !g.screens[screen].rows.is_empty());
    let title = &g.screens[screen].rows[0].1;
    assert!(
        title.contains("LAP RECORDS") || title.contains("YOUR BESTS"),
        "{title}"
    );
    let mended: Vec<&Value> = g.events[n..]
        .iter()
        .filter(|e| e["k"] == "mended")
        .collect();
    assert_eq!(mended.len(), 1, "{mended:?}");
    assert_eq!(mended[0]["kind"], "record board");
    assert_eq!(mended[0]["lights"][0], lights[0]);
    // and it holds: a welded board, asleep or still, at home
    assert!(g.things[rb].weld.is_some());
}
