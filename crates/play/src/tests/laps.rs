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
    assert!(top[2].1.contains("Ann") && top[2].1.ends_with(&lap_time(bests[0].ticks)));
    assert_eq!(g.records.last().map(|l| l.ticks), Some(bests[0].ticks));
    // (and nothing on foot: Ann drove it)
    assert!(g.records.bests().iter().all(|l| l.model != FOOT));
}
