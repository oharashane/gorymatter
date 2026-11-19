//! The robot driver (D-154): at the trash truck's wheel while it drives itself, out of the way
//! while a player drives and back after; shot, it sparks, sheds small pieces that are bodies and
//! fade, its head knocked askew, and heals; a delivery driven in by one, E at its door and it
//! is pulled out at E, goes haywire and blows itself up, small; a blade strikes it as a round does;
//! the drive-through's robot. Measures print (`ROBOT ...`).

use super::*;
use crate::autodrive::Goal;
use crate::robot::{HEAL_SECS, HEAL_WAIT, Mount, Role};
use crate::tests::smart::put;
use crate::tests::trash::{frame, on_south_street, only, speed, steps, town};
use crate::trash::Job;

/// The robot in vehicle `slot`'s seat.
fn robot_in(g: &Game, slot: usize) -> Option<usize> {
    g.robots.in_seat(slot)
}

/// The events of kind `k` since the last look, and the list emptied.
fn took(g: &mut Game, k: &str) -> Vec<Value> {
    let out = g.events.iter().filter(|e| e["k"] == k).cloned().collect();
    g.events.clear();
    out
}

/// The robots the page is told of (ids, and the vehicle slot of each in a seat).
fn sent(g: &Game) -> Vec<(u16, Option<u16>)> {
    let b = g.robots_sent();
    let n = b[0] as usize;
    let mut o = 1;
    let mut out = Vec::new();
    for _ in 0..n {
        let id = u16::from_le_bytes([b[o], b[o + 1]]);
        let kind = b[o + 2];
        o += 3;
        let veh = if kind == 0 {
            let v = u16::from_le_bytes([b[o], b[o + 1]]);
            o += 2;
            Some(v)
        } else {
            // (1: behind a counter or on a machine, 16 bytes; 2: pulled out, 28)
            o += if kind == 2 { 28 } else { 16 };
            None
        };
        o += 9;
        out.push((id, veh));
    }
    assert_eq!(o + 2, b.len(), "the robots' section's length");
    out
}

#[test]
fn a_robot_drives_the_trash_truck_and_is_pulled_out_for_a_player() {
    let mut g = town(1.0);
    let (slot, _, _) = on_south_street(&mut g, 0);
    g.trash.trucks[0].job = Job::Patrol;
    steps(&mut g, 4.0);
    let i = robot_in(&g, slot).expect("a robot at the truck's wheel");
    let shown = sent(&g).iter().any(|r| r.1 == Some(slot as u16));
    let rolling = speed(&g, slot);
    // in at its wheel: the robot is pulled out onto the road, a body of its own
    let by = frame(&g, slot).0 + Vec3::new(0.0, 0.0, 3.0);
    put(&mut g, by);
    g.events.clear();
    g.enter_running(0, slot).expect("at its wheel");
    let first: Vec<String> = g
        .events
        .iter()
        .filter(|e| e["k"] == "say" && e["robot"].is_number())
        .map(|e| e["text"].as_str().unwrap_or("").to_string())
        .collect();
    let pulled = took(&mut g, "robot_pulled");
    let away = !g.robots.list[i].present && !sent(&g).iter().any(|r| r.1 == Some(slot as u16));
    let loose = g
        .robots
        .list
        .iter()
        .position(|r| matches!(r.mount, Mount::Loose { .. }))
        .expect("a robot pulled out");
    let Mount::Loose { body } = g.robots.list[loose].mount else {
        unreachable!()
    };
    let lid = g.robots.list[loose].id;
    // haywire on the road until it blows itself up
    let mut fritz = 0;
    let mut said = first;
    let mut boom = None;
    let mut out_m = 0.0f32;
    for t in 0..((crate::robot::HAYWIRE_SECS + 1.0) / DT) as usize {
        g.step();
        // (a second on: how far from the truck's middle it lies)
        if t + 1 == (1.0 / DT) as usize
            && let Ok(b) = g.world.body(body)
        {
            out_m = (Vec3::from(b.position()) - frame(&g, slot).0)
                .with_y(0.0)
                .length();
        }
        fritz += g.events.iter().filter(|e| e["k"] == "robot_fritz").count();
        said.extend(
            g.events
                .iter()
                .filter(|e| e["k"] == "say" && e["robot"] == lid)
                .map(|e| e["text"].as_str().unwrap_or("").to_string()),
        );
        if boom.is_none() && g.events.iter().any(|e| e["k"] == "robot_boom") {
            boom = Some((t + 1) as f32 * DT);
        }
        g.events.clear();
    }
    let gone = g.world.body(body).is_err()
        && !g.robots.list.iter().any(|r| r.id == lid)
        && !sent(&g).iter().any(|r| r.0 == lid);
    let still_away = !g.robots.list[i].present;
    // out: a new robot blinks into the seat and drives on
    g.out_by_door(0);
    g.events.clear();
    let mut back = None;
    for t in 0..240 {
        g.step();
        if g.robots.list[i].present {
            back = Some(t as f32 * DT);
            break;
        }
    }
    let back_blink = took(&mut g, "robot_blink");
    println!(
        "ROBOT DRIVER: shown {shown}, rolling {:.1} km/h; in: {} pulled out, the seat empty {away}, a second on {out_m:.2} m from the truck's middle, {fritz} fritzes, said {said:?}, blew up {boom:?} s on, gone {gone}; out: a new one in its seat {back:?} s later, {} blink(s)",
        rolling * 3.6,
        pulled.len(),
        back_blink.len()
    );
    assert!(shown && rolling > 3.0);
    assert_eq!(pulled.len(), 1);
    assert!(away && still_away);
    assert!(
        out_m > 1.5,
        "it did not come out of the truck: {out_m:.2} m"
    );
    assert!(fritz >= 5 && said.len() >= 2);
    assert!(
        boom.is_some_and(|s| (s - crate::robot::HAYWIRE_SECS).abs() < 0.05),
        "{boom:?}"
    );
    assert!(gone);
    assert!(back.is_some_and(|s| s >= 1.4 && s <= 1.6), "back {back:?}");
    assert!(back_blink.iter().any(|e| e["out"] == false));
    assert!(matches!(g.robots.list[i].role, Role::Driver));
}

#[test]
fn the_robots_blast_measured_at_one_and_three_metres() {
    // a robot pulled out of a truck standing still, two players on foot about where it lies a
    // moment before it blows: what the blast does to each
    let mut g = town(1.0);
    for _ in 0..2 {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
    }
    let (slot, _, _) = on_south_street(&mut g, 0);
    only(&mut g, usize::MAX);
    g.trash.trucks[0].job = Job::Told;
    g.trash.trucks[0].driver.set(Goal::Halt);
    steps(&mut g, 4.0);
    let by = frame(&g, slot).0 + Vec3::new(0.0, 0.0, 3.0);
    put(&mut g, by);
    g.enter_running(0, slot).expect("at its wheel");
    let loose = g
        .robots
        .list
        .iter()
        .position(|r| matches!(r.mount, Mount::Loose { .. }))
        .expect("pulled out");
    let Mount::Loose { body } = g.robots.list[loose].mount else {
        unreachable!()
    };
    // (left to lie, then the two set down 1 and 3 m from where the blast will be, its torso's
    // middle, two ticks before it blows)
    for _ in 0..((crate::robot::HAYWIRE_SECS / DT) as usize - 3) {
        g.step();
    }
    let (e, r) = g.robot_frame(loose).expect("still there");
    let mid = (e + r * crate::robot::TORSO[1]).with_y(0.0);
    let _ = body;
    let away = (mid - frame(&g, slot).0.with_y(0.0)).normalize_or(Vec3::X);
    let side = Vec3::new(-away.z, 0.0, away.x);
    for (k, d) in [(1usize, 1.0f32), (2, 3.0)] {
        let at = mid + side * d;
        let cid = g.players[k].character.expect("on foot");
        let y = g.floor_at(at.x, at.z, 3.0);
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(at.x, y + 0.05, at.z))
            .unwrap();
        g.players[k].vel = Vec3::ZERO;
    }
    let feet = |g: &Game, k: usize| {
        g.players[k]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
    };
    let mut boom_at = None;
    let mut dist = [0.0f32; 2];
    let mut kick = [0.0f32; 2];
    let mut start = [Vec3::ZERO; 2];
    for _ in 0..(1.0 / DT) as usize {
        g.step();
        if boom_at.is_none()
            && let Some(e) = g.events.iter().find(|e| e["k"] == "boom")
        {
            let a = &e["at"];
            let at = Vec3::new(
                a[0].as_f64().unwrap() as f32,
                a[1].as_f64().unwrap() as f32,
                a[2].as_f64().unwrap() as f32,
            );
            boom_at = Some(at);
            for (n, k) in [1usize, 2].into_iter().enumerate() {
                if let Some(f) = feet(&g, k) {
                    dist[n] = (f - at).with_y(0.0).length();
                    start[n] = f;
                }
                kick[n] = g.players[k].vel.length();
            }
        }
        g.events.clear();
    }
    steps(&mut g, 1.5);
    let state = |g: &Game, k: usize| match g.players[k].mode {
        Mode::Dead { .. } => "dead".to_string(),
        _ => "alive".to_string(),
    };
    let moved: Vec<f32> = [1usize, 2]
        .iter()
        .enumerate()
        .map(|(n, &k)| feet(&g, k).map_or(f32::NAN, |f| (f - start[n]).with_y(0.0).length()))
        .collect();
    println!(
        "ROBOT BLAST (reach {} m): at {:.2} m: {}, thrown at {:.1} m/s, {:.2} m from where they stood 1.5 s on; at {:.2} m: {}, {:.1} m/s, {:.2} m",
        crate::robot::ROBOT_BOOM,
        dist[0],
        state(&g, 1),
        kick[0],
        moved[0],
        dist[1],
        state(&g, 2),
        kick[1],
        moved[1]
    );
    assert!(boom_at.is_some(), "it did not blow up");
    assert_eq!(state(&g, 2), "alive");
    assert!(kick[1] < 0.5, "thrown from 3 m");
}

#[test]
fn a_shot_robot_sparks_sheds_pieces_and_heals_and_keeps_driving() {
    let mut g = town(1.0);
    let (slot, _, _) = on_south_street(&mut g, 0);
    only(&mut g, usize::MAX);
    g.trash.trucks[0].job = Job::Told;
    g.trash.trucks[0].driver.set(Goal::Halt);
    steps(&mut g, 4.0);
    let i = robot_in(&g, slot).expect("a robot");
    // a player 3.5 m out from the driver's side (the truck's left, +x), level with the cab
    let (p, r) = frame(&g, slot);
    let (eye_at, _) = g.robot_frame(i).unwrap();
    let side = r * Vec3::X;
    put(&mut g, (eye_at + side * 3.5).with_y(p.y));
    steps(&mut g, 0.5);
    g.events.clear();
    let objs_before = g.objs.iter().filter(|o| o.alive).count();
    let mut hits = 0;
    let mut sparks_told = 0;
    let mut last_hit = 0u64;
    let mut worst = 0.0f32;
    let mut askew = [0.0f32; 2];
    let _ = crate::robot::TORSO;
    for n in 0..4 {
        let eye = g.hand_eye(0).unwrap();
        let (e, rot) = g.robot_frame(i).unwrap();
        // (through its side window: below the sill its torso is behind the door's steel)
        let aim = if n % 2 == 0 {
            crate::robot::HEAD_AT
        } else {
            crate::robot::HEAD_AT + Vec3::new(0.0, -0.06, 0.04)
        };
        g.players[0].input.aim = true;
        let dir = (e + rot * aim - eye).normalize();
        g.fire(0, eye, dir, crate::guns::Gun::pistol());
        // (a round that flies gets there a tick or two on, D-198)
        g.land_rounds(60);
        let h = took(&mut g, "robot_hit");
        hits += h.len();
        sparks_told += h.len();
        if !h.is_empty() {
            last_hit = g.tick;
        }
        worst = worst.max(g.robots.list[i].hurt);
        askew = g.robots.list[i].askew;
        steps(&mut g, 0.2);
    }
    let bits: Vec<usize> = g.robots.bits.iter().map(|b| b.obj).collect();
    let bodies = bits
        .iter()
        .filter(|&&o| g.objs[o].body.is_some_and(|b| g.world.body(b).is_ok()))
        .count();
    // the pieces fly: where they started and where they lie a second on
    let moved: f32 = {
        let at: Vec<Vec3> = bits
            .iter()
            .filter_map(|&o| g.objs[o].body.map(|b| g.body_at(b)))
            .collect();
        steps(&mut g, 1.0);
        let now: Vec<Vec3> = bits
            .iter()
            .filter_map(|&o| g.objs[o].body.map(|b| g.body_at(b)))
            .collect();
        at.iter()
            .zip(now.iter())
            .map(|(a, b)| a.distance(*b))
            .fold(0.0, f32::max)
    };
    // heals: whole again, timed from the last hit
    let mut whole = None;
    for _ in 0..(12.0 / DT) as usize {
        g.step();
        let rb = &g.robots.list[i];
        if rb.hurt == 0.0 && rb.askew == [0.0; 2] {
            whole = Some((g.tick - last_hit) as f32 * DT);
            break;
        }
        assert!(rb.present, "it left its seat");
    }
    let healed = took(&mut g, "robot_healed").len();
    // (a round at its torso from the side meets the door below the window, not the robot)
    let eye = g.hand_eye(0).unwrap();
    let (e, rot) = g.robot_frame(i).unwrap();
    g.fire(
        0,
        eye,
        (e + rot * crate::robot::TORSO[1] - eye).normalize(),
        crate::guns::Gun::pistol(),
    );
    g.land_rounds(60);
    let torso_met = took(&mut g, "robot_hit").len();
    steps(&mut g, HEAL_WAIT + HEAL_SECS + 0.5);
    // the pieces gone after they faded
    steps(&mut g, crate::robot::BIT_SECS);
    let left = bits.iter().filter(|&&o| g.objs[o].alive).count();
    let objs_after = g.objs.iter().filter(|o| o.alive).count();
    // and a shot robot keeps driving
    g.trash.trucks[0].job = Job::Patrol;
    g.trash.trucks[0].driver.set(Goal::Patrol);
    g.trash.trucks[0].driver.replan();
    let from = frame(&g, slot).0;
    let eye = g.hand_eye(0).unwrap();
    let (e, rot) = g.robot_frame(i).unwrap();
    g.fire(
        0,
        eye,
        (e + rot * crate::robot::HEAD_AT - eye).normalize(),
        crate::guns::Gun::pistol(),
    );
    g.land_rounds(60);
    let hit_driving = took(&mut g, "robot_hit").len();
    steps(&mut g, 8.0);
    let went = (frame(&g, slot).0 - from).with_y(0.0).length();
    println!(
        "ROBOT SHOT: {hits} hits of 4 rounds ({sparks_told} told), worst hurt {worst:.2}, head askew {:.2}/{:.2} rad, {} pieces broken off ({bodies} bodies, flung up to {moved:.2} m in 1 s); whole {whole:?} s after the last hit (wait {HEAL_WAIT} s + {HEAL_SECS} s from the worst), {healed} healed told; a round at its torso through the door met it {torso_met} time(s); pieces left after fading {left}, objects {objs_before} -> {objs_after}; shot while driving: {hit_driving} hit, went on {went:.1} m in 8 s",
        askew[0],
        askew[1],
        bits.len()
    );
    assert_eq!(hits, 4, "every round met it");
    assert!(worst >= 0.99);
    assert!(askew != [0.0; 2]);
    assert!(bits.len() >= 4 && bodies == bits.len());
    assert!(moved > 0.3, "the pieces did not fly");
    assert!(
        whole.is_some_and(|s| (5.0..=10.0).contains(&s)),
        "whole {whole:?}"
    );
    assert_eq!(healed, 1);
    assert_eq!(left, 0);
    assert_eq!(hit_driving, 1);
    assert!(went > 10.0, "it stopped driving: {went:.1} m");
    assert!(g.robots.list[i].present);
}

#[test]
fn a_delivery_arrives_and_its_robot_is_pulled_out_at_e() {
    let mut g = town(0.0);
    let s = g.city.streets.clone();
    let lane = s[0] + crate::trash::KEEP_RIGHT;
    let (a, b) = (
        Vec3::new(s[0] + 14.0, 0.0, lane),
        Vec3::new(s[0] + 60.0, 0.0, lane),
    );
    crate::tests::trash::clear_street(
        &mut g,
        a - Vec3::X * 10.0,
        b + Vec3::X * 10.0,
        11.0,
        usize::MAX,
    );
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
    tune(&mut file);
    let slot = g.vehs.len();
    let floor = g.floor_at(a.x, a.z, 3.0);
    g.spawn_vehicle(
        "sedan",
        file,
        slot as u32 + 1,
        a.with_y(floor),
        90.0,
        false,
        None,
    )
    .unwrap();
    g.valet(slot, Some(b));
    // the player waits on the far side of the street from where it stops
    put(&mut g, b + Vec3::new(4.0, 0.0, -8.0));
    let mut arrived = None;
    let mut most = 0.0f32;
    for t in 0..(40.0 / DT) as usize {
        g.step();
        most = most.max(speed(&g, slot));
        let stopped = speed(&g, slot) < 0.1;
        let there = (frame(&g, slot).0 - b).with_y(0.0).length() < 6.0;
        if stopped && there {
            arrived = Some(t as f32 * DT);
            break;
        }
    }
    let off = (frame(&g, slot).0 - b).with_y(0.0).length();
    steps(&mut g, 1.0);
    let i = robot_in(&g, slot).expect("its robot");
    let present = g.robots.list[i].present;
    // the player at its driver's door: the robot says it is ready
    let door = g.door_at(seats::Car::Jolt(slot), None);
    let (_, r) = frame(&g, slot);
    put(&mut g, door + r * Vec3::X * 1.0);
    g.events.clear();
    let mut said = Vec::new();
    for _ in 0..(3.0 / DT) as usize {
        g.step();
        g.look_at(0, door);
        said.extend(
            g.events
                .iter()
                .filter(|e| e["k"] == "say" && e["robot"].is_number())
                .map(|e| e["text"].as_str().unwrap_or("").to_string()),
        );
        g.events.clear();
    }
    let usable = g.usable(0);
    // (its door opened by E, E again in, D-172)
    crate::seats::tests::in_by_e(&mut g, 0);
    let blinks = took(&mut g, "robot_pulled");
    let driving = g.players[0].mode == Mode::Drive { veh: slot };
    let gone = robot_in(&g, slot).is_none();
    // out and in again: no robot comes back to a delivery taken
    g.out_by_door(0);
    steps(&mut g, 3.0);
    let came_back = robot_in(&g, slot).is_some();
    println!(
        "ROBOT VALET: arrived {arrived:?} s, {off:.1} m from its place, at most {:.1} km/h; said {said:?}; E ({usable:?}): {} pulled out, driving {driving}, robot gone {gone}, back after {came_back}",
        most * 3.6,
        blinks.len()
    );
    assert!(arrived.is_some() && present);
    assert!(
        said.iter().any(|t| t.to_lowercase().contains("car")),
        "{said:?}"
    );
    assert!(driving && gone && !came_back);
    assert_eq!(blinks.len(), 1);
    let _ = Mount::Fixed {
        eye: Vec3::ZERO,
        facing: 0.0,
    };
}

#[test]
fn the_drive_through_has_its_robot_at_the_window() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let d = g.city.diner.clone().expect("a burger place");
    let w = g
        .robots
        .list
        .iter()
        .position(|r| matches!(r.role, Role::Window))
        .expect("the window's robot");
    let (eye, rot) = g.robot_frame(w).unwrap();
    let ahead = rot * Vec3::Z;
    let to_window = (Vec3::from(d.window) - eye).with_y(0.0).normalize();
    let from_window = (Vec3::from(d.window) - eye).with_y(0.0).length();
    let shown = sent(&g).iter().any(|r| r.1.is_none());
    println!(
        "ROBOT WINDOW: its eyes {:.2} m up, {from_window:.2} m from the window, facing it by {:.2}",
        eye.y - g.floor_at(eye.x, eye.z, eye.y),
        ahead.dot(to_window)
    );
    assert!(shown);
    assert!(ahead.dot(to_window) > 0.7, "it faces away from the window");
    assert!(from_window < 2.0);
    let _ = steps;
}

#[test]
fn a_robot_honks_at_a_player_in_its_way() {
    let mut g = town(1.0);
    let (slot, a, b) = on_south_street(&mut g, 0);
    g.trash.trucks[0].job = Job::Told;
    g.trash.trucks[0].driver.set(Goal::To(b));
    // a player standing in its lane 50 m on
    let way = (b - a).with_y(0.0).normalize();
    put(&mut g, a + way * 50.0);
    g.events.clear();
    let mut honk = None;
    let mut line = String::new();
    for t in 0..(25.0 / DT) as usize {
        g.step();
        if honk.is_none() && g.events.iter().any(|e| e["k"] == "robot_honk") {
            honk = Some(t as f32 * DT);
            let at = frame(&g, slot).0;
            line = g
                .events
                .iter()
                .find(|e| e["k"] == "say" && e["robot"].is_number())
                .and_then(|e| e["text"].as_str())
                .unwrap_or("")
                .to_string();
            println!(
                "ROBOT HONK: {:.1} s on, the truck {:.1} m from the player at {:.1} km/h: {line:?}",
                t as f32 * DT,
                (at - (a + way * 50.0)).with_y(0.0).length(),
                speed(&g, slot) * 3.6
            );
        }
        g.events.clear();
    }
    assert!(honk.is_some(), "no honk");
    assert!(!line.is_empty(), "no line with the honk");
}

#[test]
fn the_sword_strikes_the_robot_as_a_round_does() {
    // the lit blade swung through the robot at the wheel of a truck standing still, from beside
    // its driver's door (D-154's addition; the owner: "melee hits should work like bullets")
    let mut g = town(1.0);
    let (slot, _, _) = on_south_street(&mut g, 0);
    only(&mut g, usize::MAX);
    g.trash.trucks[0].job = Job::Told;
    g.trash.trucks[0].driver.set(Goal::Halt);
    steps(&mut g, 4.0);
    let i = robot_in(&g, slot).expect("a robot");
    let (eye, rot) = g.robot_frame(i).unwrap();
    let head = eye + rot * crate::robot::HEAD_AT;
    let (p, _) = frame(&g, slot);
    put(&mut g, (head + rot * Vec3::X * 1.3).with_y(p.y));
    g.give_wand(0, crate::Tool::Sword);
    g.players[0].input.grab = true;
    let look = |g: &Game| {
        let e = g.hand_eye(0).unwrap();
        let d = head - e;
        let h = d.with_y(0.0).length();
        [(-d.x).atan2(-d.z), d.y.atan2(h)]
    };
    let [yaw0, pitch] = look(&g);
    g.players[0].input.pitch = pitch;
    g.players[0].input.yaw = yaw0 + 0.7;
    steps(&mut g, 0.5);
    g.events.clear();
    // swung across it at 240 degrees a second, twice
    let mut hits = Vec::new();
    for swing in 0..2 {
        let from = if swing == 0 { 0.7f32 } else { -0.7 };
        let ticks = (1.4f32 / 240f32.to_radians() / DT).ceil() as usize;
        for t in 0..=ticks + 10 {
            let a = from - from.signum() * (t.min(ticks) as f32 / ticks as f32) * 1.4;
            if t % 2 == 0 {
                g.players[0].input.yaw = yaw0 + a;
            }
            g.step();
            hits.extend(g.events.iter().filter(|e| e["k"] == "robot_hit").cloned());
            g.events.clear();
        }
    }
    let r = &g.robots.list[i];
    let (hurt, askew) = (r.hurt, r.askew);
    let bits = g.robots.bits.len();
    println!(
        "ROBOT SWORD: two swings across it from beside its door: {} hits ({} at its head), hurt {hurt:.2}, head askew {:.2}/{:.2}, {bits} pieces about, {} blade strikes counted",
        hits.len(),
        hits.iter().filter(|e| e["head"] == true).count(),
        askew[0],
        askew[1],
        g.robots.cuts
    );
    assert!(!hits.is_empty(), "the blade passed it by");
    assert!(
        hits.len() <= 4,
        "struck more than once a stroke: {}",
        hits.len()
    );
    assert!(hurt > 0.2 && bits >= 1);
}
