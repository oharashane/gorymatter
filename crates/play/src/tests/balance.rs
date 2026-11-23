//! Robots that don't fall over (D-197): how often they fall in the town and why (the census), and
//! the self-balancing assist's measures.
//!
//!     PLAY_HILLS=1 cargo test -p play --release falls_census -- --ignored --nocapture

use super::*;
use crate::trooper::Life;

/// Seconds a census runs (`CENSUS_SECS`, else 600).
fn census_secs() -> f32 {
    std::env::var("CENSUS_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(600.0)
}

/// D-197 step 1: the town with the base, its gate guards and the police's cars and bikes, two
/// players, for `CENSUS_SECS`: a zombie let in at the main gate every 20 s; at 60 s the player in
/// town provoked (the police come by road, out on foot, to the base and a cell); at 200 s the
/// player in the yard provoked (the base's robots take them to a cell); at 400 s that one targeted
/// for termination. Every robot's fall and why (`balance::Fall`), by cause and by duty, and the
/// robot-hours standing.
#[test]
#[ignore = "a measure (minutes): PLAY_HILLS=1 cargo test -p play --release falls_census -- --ignored --nocapture"]
fn falls_census() {
    let secs = census_secs();
    // (`CENSUS_SHIFT=s`: the zombies let in that much later in each 20 s, another run of the same
    // scene)
    let shift: f32 = std::env::var("CENSUS_SHIFT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    let mut g = crate::tests::police::town(2, crate::police::CARS, crate::police::BIKES);
    g.troopers.census = true;
    let b = g.city.base.clone().expect("the base");
    put(&mut g, 0, Vec3::new(110.0, 0.0, 158.0));
    let s0 = g.city.start;
    put(&mut g, 1, Vec3::new(s0[0] + 3.0, 0.0, s0[2] + 4.0));
    let (id0, id1) = (g.players[0].id, g.players[1].id);
    let mut up_secs = 0.0f64;
    let mut walking_secs = 0.0f64;
    let mut most = 0usize;
    for i in 0..(secs / DT) as usize {
        let t = i as f32 * DT;
        if i % (20.0 / DT) as usize == ((2.0 + shift) / DT) as usize {
            let at = b.gates[0].0 + b.gates[0].1 * 9.0;
            let feet = Vec3::new(at.x, g.floor_at(at.x, at.z, 2.0), at.z);
            let _ = g.spawn_zombie_of(0, feet, 0.0);
        }
        if i == (60.0 / DT) as usize
            && let Some(at) = g.base_player_at(1)
        {
            g.provoke(id1, "the census", at);
        }
        if i == (200.0 / DT) as usize
            && let Some(at) = g.base_player_at(0)
        {
            g.provoke(id0, "the census", at);
        }
        if i == (400.0 / DT) as usize {
            g.doom(id0, "the census");
        }
        for k in 0..g.players.len() {
            g.players[k].input = Input::default();
        }
        g.step();
        let mut n = 0;
        for tr in &g.troopers.list {
            let resting = tr.brain.as_deref().is_some_and(|b| b.resting);
            if tr.life == Life::Up && !resting {
                up_secs += DT as f64;
                n += 1;
                if tr.cmd.speed > 0.05 {
                    walking_secs += DT as f64;
                }
            }
        }
        most = most.max(n);
        if (i + 1) % (60.0 / DT) as usize == 0 {
            println!(
                "CENSUS at {:.0} s: {} falls so far, {} robots ({n} up and awake), zaps {}",
                t + DT,
                g.troopers.falls.len(),
                g.troopers.list.len(),
                g.troopers
                    .list
                    .iter()
                    .filter_map(|t| t.brain.as_deref())
                    .map(|b| b.zaps)
                    .sum::<u32>()
            );
        }
    }
    report(&g, secs, up_secs, walking_secs, most);
}

/// The census's table: falls by cause and by duty, per robot-hour standing.
fn report(g: &Game, secs: f32, up_secs: f64, walking_secs: f64, most: usize) {
    let falls = &g.troopers.falls;
    for f in falls {
        println!(
            "CENSUS FALL {:.1} s robot {} ({}, {}) at {:.1}, {:.1}, {:.1}: {} {:?} [{}]",
            f.tick as f32 * DT,
            f.robot,
            f.duty,
            f.walk,
            f.at.x,
            f.at.y,
            f.at.z,
            f.cause,
            f.flags,
            f.detail
        );
    }
    let hours = up_secs / 3600.0;
    println!(
        "CENSUS: {secs:.0} s, {} falls, {:.3} robot-hours up and awake ({:.3} of them walking), {most} robots at most, {:.1} falls a robot-hour",
        falls.len(),
        hours,
        walking_secs / 3600.0,
        falls.len() as f64 / hours.max(1e-9)
    );
    for c in crate::balance::CAUSES {
        let n = falls.iter().filter(|f| f.cause == c).count();
        let also = falls.iter().filter(|f| f.flags.contains(&c)).count();
        println!("CENSUS CAUSE {c}: {n} (held in {also})");
    }
    let mut duties: Vec<String> = falls.iter().map(|f| f.duty.clone()).collect();
    duties.sort();
    duties.dedup();
    for d in duties {
        let n = falls.iter().filter(|f| f.duty == d).count();
        println!("CENSUS DUTY {d}: {n}");
    }
}

fn put(g: &mut Game, k: usize, at: Vec3) {
    let cid = g.players[k].character.expect("standing");
    let y = g.floor_at(at.x, at.z, at.y + 2.5);
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(RVec3::new(at.x, y + 0.05, at.z))
        .unwrap();
    g.players[k].vel = Vec3::ZERO;
}

/// One lane of the course: where its robot starts and faces, its route, how far round it turns on
/// the spot, and its name.
struct Lane {
    name: String,
    feet: Vec3,
    yaw: f32,
    route: Vec<Vec3>,
    spot_turn: f32,
    /// Its robot now (an index in the list), and when it went down.
    robot: Option<usize>,
    down_at: Option<u64>,
    falls: u32,
    /// Route points reached, and the way walked (m, across the ground).
    reached: u32,
    walked: f32,
    last: Option<(usize, Vec3)>,
}

/// The course's lanes in the town of `g`: up and down the town's own kerbs near the start, round
/// on the spot at each end (four kerbs); a zigzag of quarter turns 2.5 m apart, turning as it
/// walks; and two robots walking the same 8 m line the opposite ways, meeting in the middle.
fn lanes(g: &Game) -> Vec<Lane> {
    let s0 = g.city.start;
    let mut out = Vec::new();
    let mut seen: Vec<Vec3> = Vec::new();
    for (dx, dz) in [
        (3.0, 4.0),
        (-20.0, 10.0),
        (25.0, -15.0),
        (-30.0, -30.0),
        (40.0, 30.0),
        (10.0, 45.0),
        (-45.0, 20.0),
    ] {
        if out.len() >= 4 {
            break;
        }
        let from = Vec3::new(s0[0] + dx, 0.0, s0[2] + dz);
        let Some((foot, up, low)) = g.kerb_near(from, 40.0) else {
            continue;
        };
        if seen.iter().any(|s| s.distance(foot) < 12.0) {
            continue;
        }
        seen.push(foot);
        let start = foot - up * 4.0;
        out.push(Lane {
            name: format!("kerb {}", out.len()),
            feet: Vec3::new(start.x, low, start.z),
            yaw: up.x.atan2(up.z),
            route: vec![foot + up * 4.0, foot - up * 4.0],
            spot_turn: 2.0,
            robot: None,
            down_at: None,
            falls: 0,
            reached: 0,
            walked: 0.0,
            last: None,
        });
    }
    // (open ground: the far floor's own corner of the town is not needed, the start's paving is)
    let open = Vec3::new(s0[0] + 3.0, 0.0, s0[2] - 12.0);
    let zig: Vec<Vec3> = [
        (0.0, 0.0),
        (0.0, 2.5),
        (2.5, 2.5),
        (2.5, 5.0),
        (0.0, 5.0),
        (0.0, 2.5),
        (-2.5, 2.5),
        (-2.5, 0.0),
    ]
    .iter()
    .map(|&(x, z)| open + Vec3::new(x, 0.0, z))
    .collect();
    out.push(Lane {
        name: "zigzag".into(),
        feet: zig[0].with_y(g.floor_at(zig[0].x, zig[0].z, 2.0)),
        yaw: 0.0,
        route: zig[1..]
            .iter()
            .copied()
            .chain(std::iter::once(zig[0]))
            .collect(),
        spot_turn: 1.2,
        robot: None,
        down_at: None,
        falls: 0,
        reached: 0,
        walked: 0.0,
        last: None,
    });
    let a = Vec3::new(s0[0] + 10.0, 0.0, s0[2] - 12.0);
    let b = a + Vec3::Z * 8.0;
    for (n, (from, to)) in [(a, b), (b, a)].into_iter().enumerate() {
        let d = to - from;
        out.push(Lane {
            name: format!("meeting {n}"),
            feet: from.with_y(g.floor_at(from.x, from.z, 2.0)),
            yaw: d.x.atan2(d.z),
            route: vec![to, from],
            spot_turn: 2.0,
            robot: None,
            down_at: None,
            falls: 0,
            reached: 0,
            walked: 0.0,
            last: None,
        });
    }
    out
}

fn lane_robot(g: &mut Game, lane: &mut Lane) {
    let t = g
        .spawn_trooper(lane.feet, lane.yaw, lab::march::Style::MARCH)
        .expect("a robot");
    let tr = &mut g.troopers.list[t];
    tr.route = lane.route.clone();
    tr.lap = true;
    tr.spot_turn = lane.spot_turn;
    tr.start_at = g.tick + 60;
    // (`COURSE_RUN=1`: the lanes run, as robots in termination do, robotrun)
    if std::env::var_os("COURSE_RUN").is_some() {
        tr.running = true;
        tr.pace = Some(crate::base::run_pace());
    }
    lane.robot = Some(t);
    lane.down_at = None;
}

/// D-197: the course (`lanes`) walked by march robots for `COURSE_SECS` (else 180): each fall
/// counted and why, the fallen robot taken away 2 s on and another started at its lane's start.
/// Falls per robot-hour by lane, with `PLAY_BALANCE` as the measure asks.
#[test]
#[ignore = "a measure: PLAY_HILLS=1 PLAY_BALANCE=off cargo test -p play --release balance_course -- --ignored --nocapture"]
fn balance_course() {
    let secs: f32 = std::env::var("COURSE_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(180.0);
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    crate::tests::smart::clear(&mut g);
    g.step();
    g.troopers.census = true;
    let mut lanes = lanes(&g);
    for l in lanes.iter_mut() {
        lane_robot(&mut g, l);
        println!(
            "COURSE lane {}: from {:.1}, {:.1}, {:.1} by {:?}",
            l.name, l.feet.x, l.feet.y, l.feet.z, l.route
        );
    }
    let mut up_secs = 0.0f64;
    let mut torque = 0.0f64;
    let mut torque_n = 0u64;
    for _ in 0..(secs / DT) as usize {
        g.step();
        let tick = g.tick;
        let mut gone: Vec<usize> = Vec::new();
        for l in lanes.iter_mut() {
            let Some(t) = l.robot else { continue };
            let tr = &g.troopers.list[t];
            let p = g.body_at(tr.body.parts[h::PELVIS]).with_y(0.0);
            if let Some((n, q)) = l.last {
                if n != tr.next {
                    l.reached += 1;
                }
                if tr.life == Life::Up {
                    l.walked += p.distance(q);
                }
            }
            l.last = Some((tr.next, p));
            if tr.life == Life::Up {
                up_secs += DT as f64;
                if tick > tr.start_at {
                    torque += tr.watch.torque as f64;
                    torque_n += 1;
                }
            } else if l.down_at.is_none() {
                l.down_at = Some(tick);
                l.falls += 1;
            } else if l.down_at.is_some_and(|d| tick - d > 120) {
                gone.push(t);
            }
        }
        gone.sort_unstable();
        for t in gone.into_iter().rev() {
            let tr = g.troopers.list.remove(t);
            let _ = g.world.remove_ragdoll(tr.body.id);
            for o in tr.objs {
                g.remove_obj(o);
            }
            for l in lanes.iter_mut() {
                match l.robot {
                    Some(r) if r == t => {
                        l.robot = None;
                        l.last = None;
                    }
                    Some(r) if r > t => l.robot = Some(r - 1),
                    _ => {}
                }
            }
        }
        for l in lanes.iter_mut() {
            if l.robot.is_none() {
                lane_robot(&mut g, l);
            }
        }
    }
    let falls: u32 = lanes.iter().map(|l| l.falls).sum();
    for l in &lanes {
        println!(
            "COURSE LANE {}: {} falls, {} points reached, {:.1} m walked",
            l.name, l.falls, l.reached, l.walked
        );
    }
    for f in &g.troopers.falls {
        println!(
            "COURSE FALL {:.1} s robot {} at {:.1}, {:.1}, {:.1}: {} {:?} [{}]",
            f.tick as f32 * DT,
            f.robot,
            f.at.x,
            f.at.y,
            f.at.z,
            f.cause,
            f.flags,
            f.detail
        );
    }
    println!(
        "COURSE ({:?}): {secs:.0} s, {} lanes, {falls} falls, {:.3} robot-hours up, {:.1} falls a robot-hour, the assist's torque {:.0} N·m on average",
        crate::balance::Assist::current(),
        lanes.len(),
        up_secs / 3600.0,
        falls as f64 / (up_secs / 3600.0).max(1e-9),
        torque / torque_n.max(1) as f64
    );
}

/// Where the knocks stand: the far floor east of the town, its top at 0.
const FAR: Vec3 = Vec3::new(1000.0, 0.0, 200.0);

/// The far floor, the horde and spiders away, a step taken; a march robot standing at `FAR` facing
/// `yaw`, a second on.
fn far_robot(yaw: f32) -> (Game, usize) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(FAR.x, -1.0, FAR.z))
                .friction(0.9),
        )
        .unwrap();
    crate::tests::smart::clear(&mut g);
    g.step();
    let t = g
        .spawn_trooper(FAR, yaw, lab::march::Style::MARCH)
        .expect("a robot");
    for _ in 0..60 {
        g.step();
    }
    (g, t)
}

/// Whether robot `t` goes down within `secs`.
fn goes_down(g: &mut Game, t: usize, secs: f32) -> bool {
    for _ in 0..(secs / DT) as usize {
        g.step();
        match g.troopers.list.get(t) {
            Some(tr) if tr.life == Life::Up => {}
            _ => return true,
        }
    }
    false
}

/// D-197: the assist holds a robot up on its own, not against a real knock. Standing on the far
/// floor: a sedan rolling into it side on at 15, 20 and 30 mph; a car's blast 2 and 3.5 m off;
/// shoves at the chest from the front and the side, 80 to 400 N·s. Which floored it, with the
/// assist as the game has it (`PLAY_BALANCE` for another). A sedan at 20 mph and the blast 2 m off
/// must still floor it.
#[test]
fn a_knock_still_floors_a_balanced_robot() {
    let assist = crate::balance::Assist::current();
    let mut rows: Vec<(String, bool)> = Vec::new();
    for kmh in [24.0f32, 32.0, 48.0] {
        let (mut g, t) = far_robot(std::f32::consts::FRAC_PI_2);
        let at = g
            .body_at(g.troopers.list[t].body.parts[h::PELVIS])
            .with_y(0.0);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
        tune(&mut file);
        let group = g.vehs.len() as u32 + 1;
        let slot = g
            .spawn_vehicle("sedan", file, group, at - Vec3::Z * 12.0, 0.0, false, None)
            .unwrap();
        for _ in 0..30 {
            g.step();
        }
        g.rouse(slot);
        g.vehs[slot].ign.parked = false;
        g.vehs[slot].gear = 0;
        g.vehs[slot].want = 0;
        let v = &g.vehs[slot];
        let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
            .chain(v.built.panels.iter().map(|p| p.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = g.world.body_mut(b) {
                let _ = b.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, kmh / 3.6));
            }
        }
        let down = goes_down(&mut g, t, 4.0);
        rows.push((format!("a sedan at {:.0} mph", kmh / 1.609), down));
    }
    for d in [2.0f32, 3.5] {
        let (mut g, t) = far_robot(0.0);
        let chest = g.body_at(g.troopers.list[t].body.parts[h::CHEST]);
        g.explode(
            chest + Vec3::new(d, -0.8, 0.0),
            CAR_BOOM,
            None,
            Cause::Other,
        );
        let down = goes_down(&mut g, t, 4.0);
        rows.push((format!("a car's blast {d:.1} m off"), down));
    }
    for (way, dir) in [("front", Vec3::Z), ("side", Vec3::X)] {
        for ns in [80.0f32, 150.0, 250.0, 400.0] {
            let (mut g, t) = far_robot(std::f32::consts::PI);
            let chest = g.troopers.list[t].body.parts[h::CHEST];
            if let Ok(mut b) = g.world.body_mut(chest) {
                let _ = b.add_impulse((dir * ns).into());
            }
            let down = goes_down(&mut g, t, 4.0);
            rows.push((format!("a {ns:.0} N·s shove from the {way}"), down));
        }
    }
    for (what, down) in &rows {
        println!(
            "BALANCE KNOCK ({assist:?}) {what}: {}",
            if *down { "floored" } else { "stood" }
        );
    }
    let floored = |w: &str| rows.iter().any(|r| r.0 == w && r.1);
    assert!(floored("a sedan at 20 mph"), "{rows:?}");
    assert!(floored("a car's blast 2.0 m off"), "{rows:?}");
}
