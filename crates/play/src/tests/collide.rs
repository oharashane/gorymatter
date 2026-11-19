//! Players collide (D-170): they block and push each other, stand on each other's heads, and nobody
//! is made or set down inside anybody; the doorless track car bailed out of at speed, a parked car
//! pushed by hand.

use super::semi::forward;
use super::*;

/// Where these measures stand: the far floor east of the town (`spider::tests::AT`, its top at 0).
const AT: Vec3 = Vec3::new(1000.0, 0.0, -300.0);

/// The far floor with `n` players joined, the horde and the spiders sent away, a step taken; the
/// game before D-170 with `pass`.
fn floor_with(n: usize, pass: bool) -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.collide.pass = pass || g.collide.pass;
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
    g.step();
    g
}

/// Player `k`'s feet (NaN off their feet).
pub(crate) fn feet(g: &Game, k: usize) -> Vec3 {
    g.players[k]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map_or(Vec3::splat(f32::NAN), |c| Vec3::from(c.position()))
}

/// Player `k` stood with their feet at `at` exactly, still, facing along `yaw` (0: -z, PI: +z).
fn stand_at(g: &mut Game, k: usize, at: Vec3, yaw: f32) {
    let cid = g.players[k].character.expect("on their feet");
    g.world
        .character_mut(cid)
        .expect("a character")
        .set_position(v3(at))
        .expect("moved");
    let _ = g.world.refresh_character_contacts(cid, &QueryFilter::new());
    g.players[k].vel = Vec3::ZERO;
    g.players[k].input.yaw = yaw;
}

/// The least gap between any two players' bodies (m; below 0 inside each other).
fn least_gap(g: &Game) -> f32 {
    let at: Vec<Vec3> = (0..g.players.len())
        .map(|k| feet(g, k))
        .filter(|f| f.is_finite())
        .collect();
    let mut least = f32::MAX;
    for a in 0..at.len() {
        for b in a + 1..at.len() {
            least = least.min(crate::collide::between(at[a], at[b]).1);
        }
    }
    least
}

/// What a walker did walking at a stander for `secs` s: the stander's speed and the walker's over
/// the last second (m/s, along the way), the least gap between them, and whether the walker got
/// past the stander's middle.
struct Bump {
    pushed: f32,
    pusher: f32,
    least: f32,
    past: bool,
}

/// Player 0 at `AT` walking (or running) +z at player 1 standing 1.5 m ahead (and player 2 behind
/// them, `row`), `secs` s.
fn walk_into(pass: bool, run: bool, row: bool, secs: f32) -> Bump {
    let mut g = floor_with(if row { 3 } else { 2 }, pass);
    stand_at(&mut g, 0, AT, std::f32::consts::PI);
    stand_at(&mut g, 1, AT + Vec3::Z * 1.5, 0.0);
    if row {
        stand_at(&mut g, 2, AT + Vec3::Z * 2.15, 0.0);
    }
    for _ in 0..30 {
        g.step();
    }
    let n = (secs / DT) as usize;
    let mut least = f32::MAX;
    let mut past = false;
    let mut last = (feet(&g, 0), feet(&g, 1));
    for t in 0..n {
        g.players[0].input.f = 1.0;
        g.players[0].input.run = run;
        g.step();
        least = least.min(crate::collide::between(feet(&g, 0), feet(&g, 1)).1);
        past |= feet(&g, 0).z > feet(&g, 1).z;
        if t + 1 == n - 60 {
            last = (feet(&g, 0), feet(&g, 1));
        }
    }
    Bump {
        pusher: feet(&g, 0).z - last.0.z,
        pushed: feet(&g, 1).z - last.1.z,
        least,
        past,
    }
}

/// Metres a second as miles an hour, for the owner (2026-11-14).
fn mph(v: f32) -> f32 {
    v * 2.236_936
}

#[test]
fn players_block_and_push_each_other() {
    // a walker into a player standing still pushes them along at about half their pace and is
    // slowed to it (the owner: "push"); never through them. Two walking into each other stand. As
    // before D-170 the walker walked through
    let walk = walk_into(false, false, false, 3.0);
    let run = walk_into(false, true, false, 3.0);
    let row = walk_into(false, false, true, 3.0);
    let before = walk_into(true, false, false, 3.0);
    // head on
    let mut g = floor_with(2, false);
    stand_at(&mut g, 0, AT, std::f32::consts::PI);
    stand_at(&mut g, 1, AT + Vec3::Z * 1.5, 0.0);
    for _ in 0..30 {
        g.step();
    }
    let mut least = f32::MAX;
    let (mut a, mut b) = (feet(&g, 0), feet(&g, 1));
    for t in 0..180 {
        g.players[0].input.f = 1.0;
        g.players[1].input.f = 1.0;
        g.step();
        least = least.min(least_gap(&g));
        if t == 119 {
            (a, b) = (feet(&g, 0), feet(&g, 1));
        }
    }
    let (ha, hb) = (
        (feet(&g, 0) - a).with_y(0.0).length(),
        (feet(&g, 1) - b).with_y(0.0).length(),
    );
    let pace = WALK;
    println!(
        "PUSH: walking ({pace:.1} m/s, {:.1} mph) into one standing: pushed at {:.2} m/s ({:.1} mph, {:.0}% of the walk), the walker at {:.2} m/s, least gap {:.3} m, past {}; running: pushed at {:.2} m/s ({:.1} mph), the runner at {:.2}, least gap {:.3}, past {}; into two in a row: the first pushed at {:.2} m/s, the walker at {:.2}, least gap {:.3}, past {}; head on, the last second: {:.2} and {:.2} m/s, least gap {:.3} m; before D-170 (passing): pushed at {:.2} m/s, past {}",
        mph(pace),
        walk.pushed,
        mph(walk.pushed),
        100.0 * walk.pushed / pace,
        walk.pusher,
        walk.least,
        walk.past,
        run.pushed,
        mph(run.pushed),
        run.pusher,
        run.least,
        run.past,
        row.pushed,
        row.pusher,
        row.least,
        row.past,
        ha,
        hb,
        least,
        before.pushed,
        before.past,
    );
    assert!(
        before.past && before.pushed.abs() < 0.05,
        "as before: through"
    );
    for (what, b) in [("walking", &walk), ("running", &run), ("into a row", &row)] {
        assert!(!b.past && b.least > -0.05, "{what}: never through");
    }
    assert!(
        (0.4..=0.6).contains(&(walk.pushed / pace)),
        "pushed at about half the walk"
    );
    assert!(
        (walk.pusher - walk.pushed).abs() < 0.3,
        "the walker slowed to the pushed one's pace"
    );
    assert!(
        row.pushed > 0.2 && row.pushed < walk.pushed,
        "a row is pushed, slower"
    );
    assert!(ha < 0.3 && hb < 0.3 && least > -0.05, "head on they stand");
}

#[test]
fn a_player_stands_on_anothers_head_and_rides_or_slides_off() {
    // dropped onto a standing player's head they stand there (ground: Jolt's on ground, carried by
    // them); the one underneath jumping lifts them; walking off at a walk they ride or slide off
    // the round of the head by its footing, and land on their feet on the floor beside, never in them
    let mut g = floor_with(2, false);
    stand_at(&mut g, 1, AT, 0.0);
    stand_at(&mut g, 0, AT + Vec3::Y * (HEIGHT + 0.4), 0.0);
    for _ in 0..90 {
        g.step();
    }
    let on_head = |g: &Game| {
        let (top, low) = (feet(g, 0), feet(g, 1));
        (top.y - low.y - HEIGHT, (top - low).with_y(0.0).length())
    };
    let (up0, off0) = on_head(&g);
    let grounded = |g: &Game| {
        g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .is_some_and(|c| c.ground_state() == oxijolt::GroundState::OnGround)
    };
    let stood = grounded(&g) && g.ridden(0).0.is_some();
    // three seconds standing there
    let mut worst = 0.0f32;
    for _ in 0..180 {
        g.step();
        worst = worst.max(on_head(&g).0.abs());
    }
    let (up1, off1) = on_head(&g);
    // the one underneath jumps
    let y0 = feet(&g, 0).y;
    let mut rose = 0.0f32;
    g.players[1].input.jump += 1;
    for _ in 0..40 {
        g.step();
        rose = rose.max(feet(&g, 0).y - y0);
    }
    for _ in 0..60 {
        g.step();
    }
    let (up2, off2) = on_head(&g);
    // walks off: half a walk, 3 s
    let low0 = feet(&g, 1);
    let mut least = f32::MAX;
    for _ in 0..180 {
        g.players[1].input.f = 0.5;
        g.step();
        least = least.min(least_gap(&g));
    }
    g.players[1].input.f = 0.0;
    for _ in 0..60 {
        g.step();
        least = least.min(least_gap(&g));
    }
    let went = (feet(&g, 1) - low0).with_y(0.0).length();
    let (up3, off3) = on_head(&g);
    let rode = up3.abs() < 0.1 && off3 < 0.3;
    let fell = feet(&g, 0).y < 0.1 && grounded(&g);
    println!(
        "ON THE HEAD: dropped on, {up0:.3} m over the head and {off0:.3} m off its middle, standing on it {stood}; 3 s on {up1:.3} and {off1:.3} (worst {worst:.3} m off its top); the one underneath jumped: lifted {rose:.2} m, after {up2:.3} and {off2:.3}; they walked {went:.2} m at half a walk: {} ({up3:.3} m over the head, {off3:.3} off its middle; feet at {:.2} m), least gap between them {least:.3} m",
        if rode {
            "rode"
        } else if fell {
            "slid off and stood on the floor"
        } else {
            "neither"
        },
        feet(&g, 0).y
    );
    assert!(
        stood && up0.abs() < 0.1 && off0 < 0.25,
        "stands on the head"
    );
    assert!(worst < 0.1 && off1 < 0.25, "stays there");
    assert!(rose > 0.3, "lifted by the jump");
    assert!(rode || fell, "rode or slid off onto their feet");
    assert!(least > -0.1, "never inside each other");
}

#[test]
fn spawn_nobody_inside_anyone_joining_or_getting_out() {
    // nine players joining at the fountain (its spots repeat every four), each made where nobody
    // stands; a driver getting out by Q where another player stands, a passenger by E, everyone
    // started again at once: all clear of each other and of the car
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    for _ in 0..9 {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
    }
    let joined = least_gap(&g);
    let mut pass = Game::new(1987, &repo_root()).expect("a game");
    pass.collide.pass = true;
    for _ in 0..9 {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        pass.join(tx);
    }
    let joined_before = least_gap(&pass);
    drop(pass);
    for _ in 0..60 {
        g.step();
    }
    let after = least_gap(&g);

    // a sedan on the far floor; player 0 at its wheel, player 1 in its passenger seat, player 2
    // standing where the driver gets out, player 3 where the passenger does
    let mut g = floor_with(4, false);
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "sedan")
        .expect("a sedan");
    let (m, group) = (g.vehs[slot].model, g.vehs[slot].group);
    g.despawn_vehicle(slot);
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(m))).unwrap();
    tune(&mut file);
    let slot = g
        .spawn_vehicle(m, file, group, AT + Vec3::Z * 10.0, 0.0, false, None)
        .unwrap();
    for _ in 0..60 {
        g.step();
    }
    g.enter_running(0, slot).expect("in it");
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    stand_at(&mut g, 1, cp + cr * Vec3::new(-2.6, -0.4, 0.4), 0.0);
    for _ in 0..10 {
        g.step();
    }
    g.look_at(1, cp + cr * Vec3::new(-0.6, 0.3, 0.0));
    // (its door opened by E, E again in, D-172)
    crate::seats::tests::in_by_e(&mut g, 1);
    let rides = g.riding(1).is_some();
    let floor = g.floor_at(cp.x, cp.z, cp.y + 1.5);
    stand_at(
        &mut g,
        2,
        (cp + cr * Vec3::new(1.6, 0.0, 0.0)).with_y(floor + 0.2),
        0.0,
    );
    stand_at(
        &mut g,
        3,
        (cp + cr * Vec3::new(-1.6, 0.0, 0.0)).with_y(floor + 0.2),
        0.0,
    );
    for _ in 0..10 {
        g.step();
    }
    g.players[0].input.quits += 1;
    g.step();
    // (out along a path walked to its end, D-193; a bail at speed has none)
    g.settle_transits();
    let driver_out = g.players[0].mode == Mode::Walk;
    // (looking toward their door, D-115)
    let f = cr * Vec3::Z;
    g.players[1].input.yaw = (-f.x).atan2(-f.z) - 1.2;
    crate::seats::tests::press_e(&mut g, 1);
    let rider_out = g.players[1].mode == Mode::Walk;
    let out_gap = least_gap(&g);
    let clear_of_car = [0, 1]
        .iter()
        .all(|&k| g.feet_clear(feet(&g, k), g.players[k].character));
    for _ in 0..60 {
        g.step();
    }
    let out_after = least_gap(&g);
    // everyone dead at once, and started again together
    for k in 0..4 {
        let _ = g.kill(k, crate::stats::Cause::Car);
    }
    let dead_for = g.settings.get(settings::K::DeadFor);
    for _ in 0..((dead_for + 0.5) / DT) as usize {
        g.step();
    }
    let all_back = g.players.iter().all(|p| p.mode == Mode::Walk);
    let again = least_gap(&g);
    println!(
        "SPAWN: nine joined, the least gap between two {joined:.3} m (as before D-170 {joined_before:.3}), a second on {after:.3}; the driver out by Q {driver_out} and the passenger by E {rider_out} (riding first {rides}) beside players standing where they get out: least gap {out_gap:.3} m, clear of the car {clear_of_car}, a second on {out_after:.3}; all four started again together {all_back}: least gap {again:.3} m"
    );
    assert!(
        joined_before < 0.0,
        "as before: two joined inside each other"
    );
    assert!(joined >= 0.0 && after > -0.02, "joined clear");
    assert!(rides && driver_out && rider_out, "in and out");
    assert!(
        out_gap >= 0.0 && clear_of_car && out_after > -0.02,
        "out clear"
    );
    assert!(all_back && again >= 0.0, "started again clear");
}

/// The doorless track car at `kmh`, its driver out by Q (as before D-170 with `pass`), and 4 s on
/// with nobody at its wheel: whether they were run down (dead) or thrown (out at speed, since D-171,
/// a tumble at the car's speed), how near its middle they were as they got out (m across), and the
/// least gap between their body and the car's outline as it went by.
fn bail(kmh: f32, pass: bool) -> (bool, bool, f32, f32) {
    let (mut g, slot) = super::busroll::at_the_wheel("trackcar");
    g.collide.pass = pass;
    for _ in 0..(6.0 / DT) as usize {
        super::busroll::drive(&mut g, slot, kmh, 0.0);
    }
    g.players[0].input.f = 0.0;
    g.players[0].input.quits += 1;
    g.step();
    // (out along a path walked to its end, D-193; a bail at speed has none)
    g.settle_transits();
    // (where their body is and how wide it is: on foot their feet and the capsule's radius; bailed
    // out at speed since D-171, the body they tumble as and its half width)
    let body = |g: &Game| match g.players[0].mode {
        Mode::Thrown { body, .. } => (g.body_at(body), DRIVER_HALF[0]),
        _ => (feet(g, 0), RADIUS),
    };
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let across = (cr.inverse() * (body(&g).0 - cp)).x.abs();
    let half = g.exit_reach(slot) - RADIUS - 0.15;
    let (mut dead, mut thrown, mut least) = (false, false, f32::MAX);
    for _ in 0..(4.0 / DT) as usize {
        g.step();
        dead |= matches!(g.players[0].mode, Mode::Dead { .. });
        thrown |= matches!(g.players[0].mode, Mode::Thrown { .. }) || g.players[0].flying;
        if matches!(g.players[0].mode, Mode::Walk | Mode::Thrown { .. }) {
            let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            let (at, width) = body(&g);
            let l = cr.inverse() * (at - cp);
            // (beside its length, how far outside its widest part)
            if l.z.abs() < 2.0 {
                least = least.min(l.x.abs() - half - width);
            }
        }
    }
    (dead, thrown, across, least)
}

#[test]
fn a_trackcar_bailed_out_of_at_speed_rolls_on_past_who_left_it() {
    // the doorless track car at 50 km/h, out by Q: it rolls on beside them, never over them (it
    // ran them down: they got out 1 m from its middle, inside its rear wings' 0.9); stopped, out
    // where they always got out
    let now = bail(50.0, false);
    let before = bail(50.0, true);
    let still = bail(0.0, false);
    println!(
        "TRACKCAR BAIL at 50 km/h: run down {}, thrown {}, out {:.2} m from its middle, the least gap to it going by {:.2} m; as before D-170: run down {}, thrown {}, out {:.2} m, least gap {:.2} m; stopped: out {:.2} m from its middle, run down {}, thrown {}",
        now.0,
        now.1,
        now.2,
        now.3,
        before.0,
        before.1,
        before.2,
        before.3,
        still.2,
        still.0,
        still.1
    );
    // (out by Q at speed they tumble on as fast as it went, D-171's bail: thrown, by design)
    assert!(!now.0 && now.1 && now.3 > 0.0, "rolled on past them");
    assert!(
        (still.2 - 1.0).abs() < 0.1 && !still.0 && !still.1,
        "stopped, out as ever"
    );
}

/// A fresh sedan set down at `AT` + 10 m along +z facing +z on the far floor of `g`, settled 2 s.
fn sedan(g: &mut Game) -> usize {
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "sedan")
        .expect("a sedan");
    let (m, group) = (g.vehs[slot].model, g.vehs[slot].group);
    g.despawn_vehicle(slot);
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(m))).unwrap();
    tune(&mut file);
    let slot = g
        .spawn_vehicle(m, file, group, AT + Vec3::Z * 10.0, 0.0, false, None)
        .unwrap();
    for _ in 0..120 {
        g.step();
    }
    slot
}

/// Player 0 walked into sedan `slot` from 4 m behind it for `secs` s: whether it was asleep before,
/// woke whole as they reached it, how far it went (m) and its speed at the end (m/s), and whether
/// they stayed behind its back.
fn push_car(g: &mut Game, slot: usize, secs: f32) -> (bool, bool, f32, f32, bool) {
    let before = g.asleep(slot);
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    stand_at(
        g,
        0,
        (cp + cr * Vec3::new(0.0, 0.0, -4.0)).with_y(0.0),
        std::f32::consts::PI,
    );
    for _ in 0..10 {
        g.step();
    }
    let p0 = cp;
    let (mut woke, mut behind) = (false, true);
    for _ in 0..(secs / DT) as usize {
        g.players[0].input.f = 1.0;
        g.step();
        let near = (feet(g, 0) - p0).with_y(0.0).length() < 3.5;
        woke |= near && !g.asleep(slot);
        let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        behind &= (cr.inverse() * (feet(g, 0) - cp)).z < -2.0;
    }
    g.players[0].input.f = 0.0;
    let (cp, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let speed = forward(g, slot);
    (before, woke, (cp - p0).with_y(0.0).length(), speed, behind)
}

#[test]
fn a_player_pushes_a_parked_car_by_hand_and_a_moving_one_hits_them() {
    // the one-way rule checked (D-170): a sedan set down parked (off, in first, its hand brake on)
    // falls asleep; walked into, it wakes whole (D-168) and its brake holds it; let off (out of
    // gear, the hand brake off) the walker pushes it along slowly, with their 400 N; rolling at
    // 30 km/h into a player standing, it hits them
    let mut g = floor_with(1, false);
    let slot = sedan(&mut g);
    let held = push_car(&mut g, slot, 4.0);
    let mut g = floor_with(1, false);
    let slot = sedan(&mut g);
    g.vehs[slot].ign.parked = false;
    g.vehs[slot].gear = 0;
    g.vehs[slot].want = 0;
    let free = push_car(&mut g, slot, 6.0);
    // rolling into a player
    let mut g = floor_with(1, false);
    let slot = sedan(&mut g);
    g.vehs[slot].ign.parked = false;
    g.vehs[slot].gear = 0;
    g.vehs[slot].want = 0;
    let (cp, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    stand_at(&mut g, 0, (cp + Vec3::Z * 14.0).with_y(0.0), 0.0);
    for _ in 0..10 {
        g.step();
    }
    g.rouse(slot);
    let v = &g.vehs[slot];
    let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
        .chain(v.built.panels.iter().map(|p| p.body))
        .collect();
    for b in bodies {
        if let Ok(mut b) = g.world.body_mut(b) {
            let _ = b.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, 30.0 / 3.6));
        }
    }
    let (mut hit, mut fastest) = (false, 0.0f32);
    let mut speed_at = 0.0f32;
    for _ in 0..180 {
        let s = forward(&g, slot);
        g.step();
        let p = &g.players[0];
        if !hit && (p.mode != Mode::Walk || p.flying || p.vel.length() > 3.0) {
            hit = true;
            speed_at = s;
        }
        fastest = fastest.max(p.vel.length());
    }
    let after = forward(&g, slot);
    let how = match g.players[0].mode {
        Mode::Dead { .. } => "killed",
        Mode::Walk => "on their feet",
        _ => "thrown",
    };
    println!(
        "CAR BY HAND: parked, asleep before {}, woken as they reached it {}, moved {:.3} m, {:.2} m/s at the end, they stayed behind it {}; out of gear and let off, asleep before {}, woken {}, pushed {:.2} m in 6 s, {:.2} m/s ({:.1} mph) at the end, behind it {}; rolling at 30 km/h into one standing: hit {hit} at {:.1} km/h, the player thrown at up to {fastest:.1} m/s and {how}, the car at {:.1} km/h 3 s on",
        held.0,
        held.1,
        held.2,
        held.3,
        held.4,
        free.0,
        free.1,
        free.2,
        free.3,
        mph(free.3),
        free.4,
        speed_at * 3.6,
        after * 3.6
    );
    assert!(
        held.0 && held.1 && held.2 < 0.1 && held.4,
        "parked: woken, held"
    );
    assert!(
        free.0 && free.1 && free.2 > 0.3 && free.3 < WALK && free.4,
        "let off: pushed slowly"
    );
    assert!(hit, "a car rolling into a player hits them");
}

/// A measure (D-170): the step's cost of players colliding, `PLAYERS` (8) on foot in a crowd in
/// the street before the fountain, walking into each other (each toward the crowd's middle, turned
/// a little every second), 30 s, as now and as before D-170: the time in the players' tick (the
/// pushes and every walk) and the process's CPU a step.
#[test]
#[ignore = "a measure: cargo test -p play --release players_collide_cost -- --ignored --nocapture --test-threads=1"]
fn players_collide_cost() {
    let n: usize = std::env::var("PLAYERS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8);
    for pass in [false, true, false, true] {
        let mut g = floor_with(n, pass);
        for k in 0..n {
            let a = k as f32 / n as f32 * std::f32::consts::TAU;
            stand_at(&mut g, k, AT + Vec3::new(a.cos(), 0.0, a.sin()) * 2.0, 0.0);
        }
        for _ in 0..30 {
            g.step();
        }
        g.collide.walk_ns = 0;
        let c0 = super::sleep::cpu_ms();
        let steps = (30.0 / DT) as usize;
        let mut touching = 0usize;
        for t in 0..steps {
            for k in 0..n {
                let f = feet(&g, k);
                let mid = (0..n).map(|j| feet(&g, j)).sum::<Vec3>() / n as f32;
                let d = (mid - f).with_y(0.0);
                let turn = ((t / 60 + k) % 5) as f32 * 0.3 - 0.6;
                g.players[k].input.yaw = (-d.x).atan2(-d.z) + turn;
                g.players[k].input.f = 1.0;
            }
            g.step();
            if least_gap(&g) < crate::collide::TOUCH + 0.05 {
                touching += 1;
            }
        }
        let cpu = (super::sleep::cpu_ms() - c0) / steps as f64;
        println!(
            "COLLIDE COST {} players, {}: the players' tick {:.3} ms a step, the process's CPU {:.2} ms a step; two touching in {:.0}% of the steps, the least gap {:.3} m at the end",
            n,
            if pass {
                "passing (before D-170)"
            } else {
                "colliding"
            },
            g.collide.walk_ns as f64 / 1e6 / steps as f64,
            cpu,
            100.0 * touching as f64 / steps as f64,
            least_gap(&g)
        );
    }
}
