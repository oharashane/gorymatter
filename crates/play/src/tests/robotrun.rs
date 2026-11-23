//! Robots run in termination (D-194's addition, robotrun), and the walk's tune put on once after a
//! zap or a lost limb (found on the way).

use super::*;
use crate::base::{Brain, Duty};
use crate::trooper::Life;
use lab::march::Style;

/// The far floor east of the town, its top at 0.
const AT: Vec3 = Vec3::new(1000.0, 0.0, 200.0);

/// The far floor with `n` players joined, the horde and the spiders sent away, a step taken, the
/// base's state switched on (made, nothing built there): a robot given a brain thinks as a base
/// robot does.
fn floor(n: usize) -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    for _ in 0..n {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
    }
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(AT.x, -1.0, AT.z))
                .friction(0.9),
        )
        .unwrap();
    crate::tests::smart::clear(&mut g);
    g.smart_tune.telepathy = true;
    g.step();
    g.base.made = true;
    g
}

/// A base robot (a guard at `at` facing `yaw`, its arms the base's), a second on.
fn guard(g: &mut Game, at: Vec3, yaw: f32) -> usize {
    let t = g
        .spawn_trooper_with(
            at,
            yaw,
            Style::MARCH,
            crate::trooper::Kind::Trooper,
            crate::base::ARMS,
        )
        .expect("a robot");
    g.troopers.list[t].brain = Some(Box::new(Brain::new(Duty::Guard { at, facing: yaw })));
    for _ in 0..60 {
        g.step();
    }
    t
}

fn pelvis(g: &Game, t: usize) -> Vec3 {
    g.body_at(g.troopers.list[t].body.parts[h::PELVIS])
}

/// Player `k` standing at `at` (feet), still.
fn put(g: &mut Game, k: usize, at: Vec3) {
    let cid = g.players[k].character.expect("standing");
    let y = g.floor_at(at.x, at.z, 2.5);
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(RVec3::new(at.x, y + 0.05, at.z))
        .unwrap();
    g.players[k].vel = Vec3::ZERO;
}

/// A lap of a square `side` m across from `from`, turning left at each corner.
fn square(from: Vec3, yaw: f32, side: f32) -> Vec<Vec3> {
    let f = Vec3::new(yaw.sin(), 0.0, yaw.cos());
    let l = Vec3::new(f.z, 0.0, -f.x);
    vec![
        from + f * side,
        from + f * side + l * side,
        from + l * side,
        from,
    ]
}

/// Robot `t` walking its route `secs`: the seconds until it fell, if it did.
fn walk_for(g: &mut Game, t: usize, secs: f32) -> Option<f32> {
    for i in 0..(secs / DT) as usize {
        g.step();
        if g.troopers.list.get(t).is_none_or(|tr| tr.life != Life::Up) {
            return Some(i as f32 * DT);
        }
    }
    None
}

/// The robotrun fix: a robot zapped upright (D-189's addition) or one that lost a forearm walked with
/// its walk's tune put on twice (its hips 0.928 m up on 0.94 m legs, its time on both feet and its
/// lean doubled). Each of six robots on the far floor, alone: zapped upright after a shove at the
/// chest (its mind then taken away), or its left forearm torn off; then 120 s round a square of 8 m.
/// Falls per minute up, and its hips' height, with the fix and as before (`PLAY_TUNE_TWICE=1`, a
/// run of its own).
#[test]
#[ignore = "a measure: cargo test -p play --release retune_measured -- --ignored --nocapture"]
fn retune_measured() {
    let way = if crate::trooper::tune_twice() {
        "tune twice (before)"
    } else {
        "tune once (fixed)"
    };
    for case in ["zapped", "forearm off"] {
        let (mut falls, mut up_secs, mut hips) = (0u32, 0.0f32, Vec::new());
        for r in 0..6 {
            let yaw = r as f32 * 1.05;
            // (a player near by, or a base robot rests and never zaps)
            let mut g = floor(1);
            put(&mut g, 0, AT + Vec3::new(0.0, 0.0, 20.0));
            let t = guard(&mut g, AT, yaw);
            if case == "zapped" {
                let chest = g.troopers.list[t].body.parts[h::CHEST];
                let at = g.body_at(chest);
                let f = Vec3::new(yaw.sin(), 0.0, yaw.cos());
                g.knock(chest, at, f * 400.0);
                let mut ok = false;
                for _ in 0..(12.0 / DT) as usize {
                    g.step();
                    let tr = &g.troopers.list[t];
                    if tr.life == Life::Up
                        && tr
                            .brain
                            .as_deref()
                            .is_some_and(|b| b.zaps > 0 && g.tick > b.zap_busy + 60)
                    {
                        ok = true;
                        break;
                    }
                }
                assert!(ok, "it zapped up");
            } else {
                g.trooper_loses(t, h::FOREARM_L);
                for _ in 0..60 {
                    g.step();
                }
            }
            let tr = &mut g.troopers.list[t];
            tr.brain = None;
            tr.walker.lift = None;
            hips.push(tr.walker.style.height);
            let here = pelvis(&g, t).with_y(0.0);
            let tr = &mut g.troopers.list[t];
            tr.route = square(here, yaw, 8.0);
            tr.next = 0;
            tr.lap = true;
            match walk_for(&mut g, t, 120.0) {
                Some(s) => {
                    falls += 1;
                    up_secs += s;
                }
                None => up_secs += 120.0,
            }
        }
        println!(
            "RETUNE {way}: {case}: {falls} falls in {:.1} robot-minutes up ({:.2} a minute), its hips asked {:.3} m",
            up_secs / 60.0,
            falls as f32 / (up_secs / 60.0),
            hips.iter().sum::<f32>() / hips.len() as f32
        );
    }
}

/// Player 0 moved straight away from `from` along `way` at `speed` m/s, `ahead` m out at first:
/// where they are at `secs` s (scripted, its feet set each tick: a player fleeing at a set pace).
fn flee_at(from: Vec3, way: Vec3, ahead: f32, speed: f32, secs: f32) -> Vec3 {
    from + way * (ahead + speed * secs)
}

/// A doomed player fleeing a base robot on the far floor at `speed` m/s from `ahead` m: each second
/// the gap, the robot's walk and its speed; when the robot caught them (the gap under 1.2 m, or
/// they died), and whether it fell. Robot `t` is made at `AT` facing +z.
struct Chase {
    caught: Option<f32>,
    fell: Option<f32>,
    ran: bool,
    gaps: Vec<f32>,
    /// The robot's speed along the way over the chase's last 10 s before it caught them (m/s).
    speed: f32,
}

fn chase(speed: f32, ahead: f32, secs: f32) -> Chase {
    let mut g = floor(1);
    let way = Vec3::Z;
    put(&mut g, 0, flee_at(AT, way, ahead, 0.0, 0.0));
    let t = guard(&mut g, AT, 0.0);
    let id = g.players[0].id;
    g.doom(id, "a test");
    let mut out = Chase {
        caught: None,
        fell: None,
        ran: false,
        gaps: Vec::new(),
        speed: 0.0,
    };
    let mut track: Vec<(f32, f32)> = Vec::new();
    for i in 0..(secs / DT) as usize {
        let s = i as f32 * DT;
        let at = flee_at(AT, way, ahead, speed, s);
        put(&mut g, 0, at);
        // (moving as they go, for what reads their speed)
        g.players[0].vel = way * speed;
        g.players[0].input = Input::default();
        g.step();
        let Some(tr) = g.troopers.list.get(t) else {
            out.fell = Some(s);
            break;
        };
        if tr.walker.style.name == "run" {
            out.ran = true;
        }
        if tr.life != Life::Up {
            out.fell = Some(s);
            break;
        }
        let p = pelvis(&g, t);
        track.push((s, p.z));
        let gap = (at - p).with_y(0.0).length();
        if i % 60 == 0 {
            out.gaps.push(gap);
        }
        if gap < 1.2 || matches!(g.players[0].mode, Mode::Dead { .. }) {
            out.caught = Some(s);
            break;
        }
    }
    if let (Some(&(s1, z1)), true) = (track.last(), track.len() > 1) {
        let from = track
            .iter()
            .find(|(s, _)| *s >= s1 - 10.0)
            .copied()
            .unwrap_or(track[0]);
        out.speed = (z1 - from.1) / (s1 - from.0).max(1e-3);
    }
    out
}

/// Robotrun: in termination a robot runs (its walker changes to the run) and closes on a player
/// fleeing at 1.3 m/s (about 2.9 mph), faster than termination's old walk (0.75 m/s): on the far
/// floor, 6 m apart, it catches them within 40 s and never falls.
#[test]
fn a_terminating_robot_runs_and_closes_on_a_fleeing_player() {
    let c = chase(1.3, 6.0, 40.0);
    println!(
        "ROBOT RUN CHASE at 1.3 m/s from 6 m: ran {}, caught at {:?} s, fell at {:?} s, its speed {:.2} m/s ({:.1} mph), the gap each second {:?}",
        c.ran,
        c.caught,
        c.fell,
        c.speed,
        c.speed * 2.237,
        c.gaps
            .iter()
            .map(|g| (g * 10.0).round() / 10.0)
            .collect::<Vec<_>>()
    );
    assert!(c.ran, "it ran");
    assert!(c.fell.is_none(), "it stayed up");
    assert!(c.caught.is_some(), "it closed on them and caught them");
}

/// Robotrun: a robot running (as in termination) round a square of 20 m on the far floor for 60 s,
/// turning at each corner as it runs: it never falls.
#[test]
fn a_running_robot_stays_up_on_flat_ground_for_a_minute() {
    let mut g = floor(0);
    let t = guard(&mut g, AT, 0.0);
    let tr = &mut g.troopers.list[t];
    tr.brain = None;
    tr.running = true;
    tr.pace = Some(crate::base::run_pace());
    tr.route = square(AT, 0.0, 20.0);
    tr.lap = true;
    let from = pelvis(&g, t);
    let (mut ran, mut way, mut last) = (0usize, 0.0f32, from);
    let mut fell = None;
    for i in 0..(60.0 / DT) as usize {
        g.step();
        let tr = &g.troopers.list[t];
        if tr.life != Life::Up {
            fell = Some(i as f32 * DT);
            break;
        }
        if tr.walker.style.name == "run" {
            ran += 1;
        }
        let p = pelvis(&g, t);
        way += (p - last).with_y(0.0).length();
        last = p;
    }
    println!(
        "ROBOT RUN SQUARE 60 s: fell at {fell:?}, ran {:.1} s of it, {way:.1} m round ({:.2} m/s)",
        ran as f32 * DT,
        way / 60.0
    );
    assert!(fell.is_none(), "it stayed up");
    assert!(ran as f32 * DT > 50.0, "it ran");
}

/// Robotrun: outside termination nothing changes: a base robot provoked (wanted, not targeted)
/// walks after the player at its walk's own pace, on march's walk as made, never the run; once
/// targeted it runs; when the target is dead it walks again.
#[test]
fn the_walk_is_unchanged_outside_termination() {
    let march = Style::MARCH.tuned(&lab::march::Tune::for_style("march"));
    let mut g = floor(1);
    put(&mut g, 0, AT + Vec3::new(0.0, 0.0, 14.0));
    let t = guard(&mut g, AT, 0.0);
    assert_eq!(g.troopers.list[t].walker.style, march, "march as made");
    let id = g.players[0].id;
    g.provoke(id, "a test", AT + Vec3::new(0.0, 0.0, 14.0));
    let mut walked = false;
    for _ in 0..(10.0 / DT) as usize {
        put(&mut g, 0, AT + Vec3::new(0.0, 0.0, 14.0));
        g.step();
        let tr = &g.troopers.list[t];
        assert_eq!(tr.walker.style, march, "wanted, it walks as ever");
        assert!(!tr.running && tr.pace.is_none(), "at its own pace");
        walked |= tr.cmd.speed > 0.0;
    }
    assert!(walked, "it walked after them");
    g.doom(id, "a test");
    let mut ran = false;
    for _ in 0..(4.0 / DT) as usize {
        put(&mut g, 0, AT + Vec3::new(0.0, 0.0, 14.0));
        g.step();
        ran |= g.troopers.list[t].walker.style.name == "run";
    }
    assert!(ran, "targeted, it runs");
    // (dead: no longer targeted, it walks back to its post on march)
    g.players[0].mode = Mode::Dead {
        obj: usize::MAX,
        t: 0.0,
    };
    let mut back = false;
    for _ in 0..(6.0 / DT) as usize {
        g.step();
        let tr = &g.troopers.list[t];
        if !tr.running && tr.walker.style == march {
            back = true;
            break;
        }
    }
    assert!(back, "after, it walks on march again");
}

/// Robotrun's measures on the far floor: the run's top speed (60 m straight, its speed over the
/// last 20 m), what a doomed player fleeing at a pace gains or loses against it (sneaking 1.8 m/s,
/// walking 4.5, running 8.0, on an e-bike at its 25 km/h), and falls a minute running against
/// walking (six robots each, 120 s round a square of 12 m, each alone, turned a sixth further
/// round each).
#[test]
#[ignore = "a measure: cargo test -p play --release robot_run_measured -- --ignored --nocapture"]
fn robot_run_measured() {
    // top speed
    let mut g = floor(0);
    let t = guard(&mut g, AT, 0.0);
    {
        let tr = &mut g.troopers.list[t];
        tr.brain = None;
        tr.running = true;
        tr.pace = Some(crate::base::run_pace());
        tr.route = vec![AT + Vec3::Z * 70.0];
    }
    let from = pelvis(&g, t);
    let (mut at40, mut at60, mut fell) = (None, None, None);
    for i in 0..(60.0 / DT) as usize {
        g.step();
        if g.troopers.list[t].life != Life::Up {
            fell = Some(i as f32 * DT);
            break;
        }
        let z = pelvis(&g, t).z - from.z;
        if at40.is_none() && z >= 40.0 {
            at40 = Some(i as f32 * DT);
        }
        if at60.is_none() && z >= 60.0 {
            at60 = Some(i as f32 * DT);
            break;
        }
    }
    match (at40, at60) {
        (Some(a), Some(b)) => println!(
            "ROBOT RUN TOP: 60 m in {b:.1} s, the last 20 m at {:.2} m/s ({:.1} mph)",
            20.0 / (b - a),
            20.0 / (b - a) * 2.237
        ),
        _ => println!("ROBOT RUN TOP: did not make 60 m (fell at {fell:?})"),
    }
    // the chase against a fleeing player
    for (what, speed) in [
        ("sneaking", crate::SNEAK_PACE),
        ("walking", 4.5f32),
        ("running", 8.0),
        ("on an e-bike", 25.0 / 3.6),
    ] {
        let c = chase(speed, 6.0, 20.0);
        let (g0, g1) = (
            c.gaps.first().copied().unwrap_or(0.0),
            c.gaps.last().copied().unwrap_or(0.0),
        );
        let secs = (c.gaps.len().max(2) - 1) as f32;
        println!(
            "ROBOT RUN CHASE {what} ({speed:.1} m/s, {:.1} mph) from 6 m: caught at {:?} s, fell at {:?}, the robot at {:.2} m/s ({:.1} mph), the gap {g0:.1} m to {g1:.1} m: it gains {:.2} m/s ({:.1} mph)",
            speed * 2.237,
            c.caught,
            c.fell,
            c.speed,
            c.speed * 2.237,
            (g0 - g1) / secs,
            (g0 - g1) / secs * 2.237
        );
    }
    // falls a minute, running and walking
    for run in [false, true] {
        let (mut falls, mut up) = (0u32, 0.0f32);
        let mut way = 0.0f32;
        for r in 0..6 {
            let yaw = r as f32 * 1.05;
            let mut g = floor(0);
            let t = guard(&mut g, AT, yaw);
            let tr = &mut g.troopers.list[t];
            tr.brain = None;
            tr.running = run;
            tr.pace = run.then(crate::base::run_pace);
            tr.route = square(AT, yaw, 12.0);
            tr.lap = true;
            let mut last = pelvis(&g, t);
            let mut fell = None;
            for i in 0..(120.0 / DT) as usize {
                g.step();
                if g.troopers.list[t].life != Life::Up {
                    fell = Some(i as f32 * DT);
                    break;
                }
                let p = pelvis(&g, t);
                way += (p - last).with_y(0.0).length();
                last = p;
            }
            match fell {
                Some(s) => {
                    falls += 1;
                    up += s;
                }
                None => up += 120.0,
            }
        }
        println!(
            "ROBOT RUN FALLS {}: {falls} falls in {:.1} robot-minutes up ({:.2} a minute), {way:.0} m in all ({:.2} m/s)",
            if run { "running" } else { "walking" },
            up / 60.0,
            falls as f32 / (up / 60.0),
            way / up
        );
    }
}

/// Robotrun: a flight of stairs on the far floor as the hospital's stairwell has them (risers of
/// 0.18 m, treads 0.3 m deep), `RUN_STAIRS` risers (6 unless set) 60 m wide (nothing to steer round)
/// up to a landing 2 m deep and as many down; a robot sent from 4 m before the first step to 4 m past
/// the last, running (as in termination) and walking, three tries each, turned a little each try:
/// whether it got up onto the landing and over, how far it got and when it fell.
#[test]
#[ignore = "a measure: cargo test -p play --release robot_stairs_measured -- --ignored --nocapture"]
fn robot_stairs_measured() {
    let n: usize = std::env::var("RUN_STAIRS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(6);
    let (rise, going, land) = (0.18f32, 0.3f32, 2.0f32);
    for run in [false, true] {
        for k in 0..3 {
            let mut g = floor(0);
            let z0 = AT.z + 4.0;
            // (each step a box from the floor to its top: up, the landing, down)
            let mut z = z0;
            let mut steps = Vec::new();
            for i in 1..=n {
                steps.push((z, z + going, i as f32 * rise));
                z += going;
            }
            steps.push((z, z + land, n as f32 * rise));
            z += land;
            for i in (1..n).rev() {
                steps.push((z, z + going, i as f32 * rise));
                z += going;
            }
            for &(a, b, top) in &steps {
                g.world
                    .create_body(
                        &Shape::new_box(oxijolt::Vec3::new(30.0, top / 2.0, (b - a) / 2.0))
                            .unwrap(),
                        &BodySettings::new_static()
                            .position(RVec3::new(AT.x, top / 2.0, (a + b) / 2.0))
                            .friction(0.9),
                    )
                    .unwrap();
            }
            let end = Vec3::new(AT.x, 0.0, z + 4.0);
            let yaw = (k as f32 - 1.0) * 0.1;
            let t = guard(&mut g, AT, yaw);
            let tr = &mut g.troopers.list[t];
            tr.brain = None;
            tr.running = run;
            tr.pace = run.then(crate::base::run_pace);
            tr.route = vec![end];
            let (mut fell, mut over, mut top, mut landed) = (None, None, 0.0f32, None);
            let land_at = z0 + n as f32 * going;
            for i in 0..(60.0 / DT) as usize {
                g.step();
                if g.troopers.list[t].life != Life::Up {
                    fell = Some(i as f32 * DT);
                    break;
                }
                let p = pelvis(&g, t);
                top = top.max(p.y);
                if landed.is_none() && p.z > land_at + 0.3 && p.y > n as f32 * rise + 0.6 {
                    landed = Some(i as f32 * DT);
                }
                if p.z > z + 1.0 && p.y < 1.2 {
                    over = Some(i as f32 * DT);
                    break;
                }
            }
            let p = pelvis(&g, t);
            println!(
                "ROBOT STAIRS {} try {k}: {n} risers of {rise} m: on the landing at {landed:?} s, over at {over:?} s, fell at {fell:?} s, {:.1} m along, its pelvis at most {:.2} m up",
                if run { "running" } else { "walking" },
                p.z - z0,
                top
            );
        }
    }
}
