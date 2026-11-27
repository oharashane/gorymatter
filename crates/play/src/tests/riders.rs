//! The real player in every seat (D-192, `astride.rs`): on the bikes the body astride, its hands on
//! the grips, the rider's panels hidden; thrown off, curled; the head where they look, seated, on
//! foot and astride; the helicopter's pilot with a hand on the stick.

use super::*;
use crate::tests::ebike::riding;

/// Whether every one of bike `slot`'s rider's panels is drawn hidden.
fn rider_hidden(g: &Game, slot: usize) -> (usize, usize) {
    let names = g.vehs[slot]
        .file
        .rider
        .as_ref()
        .map(|r| r.panels.clone())
        .unwrap_or_default();
    let mut seen = 0;
    let mut hidden = 0;
    for p in g.vehs[slot]
        .built
        .panels
        .iter()
        .filter(|p| names.contains(&p.id))
    {
        let Some(&o) = g.vehs[slot].by_body.get(&p.body) else {
            continue;
        };
        seen += 1;
        if g.objs[o]
            .parts
            .iter()
            .all(|v| v.colour.get("hidden") == Some(&json!(true)))
        {
            hidden += 1;
        }
    }
    (hidden, seen)
}

/// In bike `slot`'s frame: where player 0's pelvis and head are drawn; how high the feet's middles
/// are over the floor (at y = 0, as `y`); and how far each hand
/// is from its grip on the bars as they turn now (m).
fn astride_numbers(g: &Game, slot: usize) -> (Vec3, Vec3, [Vec3; 2], [f32; 2]) {
    let posed = g.players[0].stride.pose.clone().expect("drawn astride");
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let local = |p: Vec3| cr.inverse() * (p - cp);
    let kit = g.pkit.as_ref().unwrap();
    let bars = g.vehs[slot].built.rider.as_ref().map_or(0.0, |r| r.bars());
    let grips =
        crate::arms::on_wheel(g.vehs[slot].model, bars, g.vehs[slot].file.made_at()).expect("bars");
    let off = [0usize, 1].map(|side| {
        let fo = posed[if side == 0 {
            h::FOREARM_L
        } else {
            h::FOREARM_R
        }];
        (local(kit.arms.hand_at(side, fo)) - grips[side].0).length()
    });
    (
        local(posed[h::PELVIS].0),
        local(posed[h::HEAD].0),
        [h::FOOT_L, h::FOOT_R].map(|f| Vec3::new(0.0, posed[f].0.y, 0.0)),
        off,
    )
}

/// D-192: on the motorbike and the e-bike the player's own body is drawn astride, over the rider's
/// panels, which nobody sees: the pelvis on the saddle, both hands on the grips (as they turn), and
/// the feet up at speed, down at a stop.
#[test]
fn players_ride_astride_the_bikes() {
    for model in ["motorbike", "ebike"] {
        let (mut g, slot) = riding(model, 0.0);
        let (hidden, seen) = rider_hidden(&g, slot);
        assert!(
            seen == 3 && hidden == 3,
            "{model}: {hidden} of the rider's {seen} panels hidden"
        );
        // at a stop, the feet down
        let (pelvis, head, feet0, off0) = astride_numbers(&g, slot);
        // under way at 20 km/h, then a turn asked for: the bars turned
        // (the left foot's lowest and highest in the bike's frame over a second: held still)
        let mut stroke = (f32::INFINITY, f32::NEG_INFINITY);
        for i in 0..(6.0 / DT) as u32 {
            let v = crate::tests::ebike::state(&g, slot).0;
            // (W held a little at its speed: on the e-bike nothing pedals, D-192)
            let least = if model == "ebike" { 0.05 } else { 0.0 };
            let f = ((20.0 - v) * 0.3).clamp(least, 1.0);
            let s = if i as f32 * DT > 5.5 { 0.6 } else { 0.0 };
            crate::tests::ebike::tick(&mut g, slot, f, s);
            if i as f32 * DT > 4.5 && i as f32 * DT <= 5.5 {
                // (in the bike's frame: its own pitch and roll left out)
                let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
                let foot = g.players[0].stride.pose.as_ref().expect("posed")[h::FOOT_L].0;
                let y = (cr.inverse() * (foot - cp)).y;
                stroke = (stroke.0.min(y), stroke.1.max(y));
            }
        }
        println!(
            "ASTRIDE {model}: the left foot over a second under way, before the turn, {:.2} to {:.2} m up in its frame",
            stroke.0, stroke.1
        );
        // (still on the pegs, or on the e-bike's frame: no pedalling, it has no pedals)
        assert!(
            stroke.1 - stroke.0 < 0.05,
            "{model}: the feet moved {:.2} m",
            stroke.1 - stroke.0
        );
        let kmh = crate::tests::ebike::state(&g, slot).0;
        let bars = g.vehs[slot].built.rider.as_ref().map_or(0.0, |r| r.bars());
        let (_, _, feet1, off1) = astride_numbers(&g, slot);
        {
            let posed = g.players[0].stride.pose.clone().expect("posed");
            let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            let l = |part: usize| cr.inverse() * (posed[part].0 - cp);
            let (fl, fr) = (l(h::FOOT_L), l(h::FOOT_R));
            println!(
                "ASTRIDE {model}: under way the feet's middles in its frame at {:.2} {:.2} {:.2} and {:.2} {:.2} {:.2}",
                fl.x, fl.y, fl.z, fr.x, fr.y, fr.z
            );
            // (the e-bike's feet still beside its frame's bottom bracket, where pedals would be:
            // `ebike::dress`, 0.0, -0.06, -0.09, its beam 0.06 wide)
            if model == "ebike" {
                for f in [fl, fr] {
                    assert!(
                        f.x.abs() > 0.06
                            && f.x.abs() < 0.2
                            && (f.y + 0.06).abs() < 0.08
                            && (f.z + 0.09).abs() < 0.08,
                        "{model}: a foot at {f:?}, the bottom bracket at 0.0, -0.06, -0.09"
                    );
                }
            }
        }
        let ridden = g.vehs[slot].built.ridden();
        println!(
            "ASTRIDE {model}: in its frame (x left, y up, z nose) stopped: pelvis {:.2} {:.2} {:.2}, head {:.2} {:.2} {:.2}, the feet's middles {:.2} and {:.2} m over the floor; the hands {:.3} and {:.3} m from the grips. At {kmh:.0} km/h, the bars at {bars:+.2}: the feet {:.2} and {:.2} m up, the hands {:.3} and {:.3} m off; still on {ridden}",
            pelvis.x,
            pelvis.y,
            pelvis.z,
            head.x,
            head.y,
            head.z,
            feet0[0].y,
            feet0[1].y,
            off0[0],
            off0[1],
            feet1[0].y,
            feet1[1].y,
            off1[0],
            off1[1]
        );
        assert!(ridden, "{model}: thrown off on the way");
        // (at the stop, the feet down: the e-bike's rider off its saddle)
        let a = crate::astride::astride(model).unwrap();
        let saddle = a.hips + a.down_hips;
        assert!(
            pelvis.distance(saddle) < 0.05,
            "{model}: the pelvis {pelvis:?}, the hips' place {saddle:?}"
        );
        assert!(head.y > pelvis.y + 0.4, "{model}: the head over the hips");
        for off in off0.iter().chain(&off1) {
            assert!(*off < 0.06, "{model}: a hand {off:.3} m off its grip");
        }
        assert!(bars.abs() > 0.02, "{model}: the bars turned {bars}");
        // (the feet down on the floor at the stop, a foot's half height over it, and clear of it
        // under way)
        assert!(
            feet0.iter().all(|f| f.y < 0.12) && feet1.iter().all(|f| f.y > 0.15),
            "{model}: the feet at the stop {:.2}, {:.2} m over the floor, under way {:.2}, {:.2}",
            feet0[0].y,
            feet0[1].y,
            feet1[0].y,
            feet1[1].y
        );
    }
}

/// D-192: thrown off the motorbike, the rider's panels tumble hidden and the body is drawn curled on
/// them, never as the old boxes.
#[test]
fn players_thrown_off_a_bike_are_drawn_curled() {
    let (mut g, slot) = riding("motorbike", 0.0);
    // (its mount let go, as a crash's force tears it)
    if let Some(p) = g.vehs[slot]
        .built
        .panels
        .iter_mut()
        .find(|p| p.id == "rider")
    {
        p.detach(&mut g.world);
    }
    g.step();
    g.step();
    assert!(matches!(g.players[0].mode, Mode::Thrown { .. }), "thrown");
    let (hidden, seen) = rider_hidden(&g, slot);
    let posed = g.players[0].stride.pose.clone().expect("drawn thrown");
    let Mode::Thrown { body, .. } = g.players[0].mode else {
        unreachable!()
    };
    let at = g.body_at(body);
    let mid = posed.iter().map(|p| p.0).sum::<Vec3>() / posed.len() as f32;
    println!(
        "ASTRIDE thrown: {hidden} of {seen} panels hidden, the body's middle {:.2} m from the torso panel's",
        mid.distance(at)
    );
    assert!(seen == 3 && hidden == 3);
    assert!(mid.distance(at) < 0.3);
}

/// The way a drawn head faces in a frame turned `r`: its yaw (left positive) and pitch (up
/// positive), rad.
fn facing(head: Quat, r: Quat) -> (f32, f32) {
    let d = r.inverse() * (head * Vec3::Z);
    (d.x.atan2(d.z), d.y.asin())
}

/// D-192: the head turns where they look: at a wheel (the look against the nose), riding (the look
/// against the car's), astride, and on foot (up and down); past the neck's reach the chest turns.
#[test]
fn players_heads_turn_where_they_look() {
    let (mut g, car) = crate::seats::tests::two_aboard("sedan");
    crate::seats::tests::press_e(&mut g, 1);
    // (well past getting in by E, which eases the body from how it stood, D-172)
    for _ in 0..120 {
        g.step();
    }
    let crate::seats::Car::Jolt(slot) = car else {
        unreachable!()
    };
    let head_of = |g: &Game, k: usize| g.players[k].stride.pose.as_ref().expect("posed")[h::HEAD].1;
    let chest_of =
        |g: &Game, k: usize| g.players[k].stride.pose.as_ref().expect("posed")[h::CHEST].1;
    let car_r = |g: &Game| pose(&g.world, g.vehs[slot].built.chassis).unwrap().1;
    let (y0, p0) = facing(head_of(&g, 0), car_r(&g));
    let mut rows = vec![format!("driver ahead {y0:+.2} {p0:+.2}")];
    for (yaw, pitch) in [
        (0.6f32, 0.0f32),
        (-0.6, 0.0),
        (0.0, 0.4),
        (0.0, -0.4),
        (1.2, 0.0),
    ] {
        g.players[0].input.look = [yaw, pitch];
        g.step();
        let (y, p) = facing(head_of(&g, 0), car_r(&g));
        let (cy, _) = facing(chest_of(&g, 0), car_r(&g));
        rows.push(format!(
            "driver look {yaw:+.1} {pitch:+.1}: head {:+.2} {:+.2}, chest {:+.2}",
            y - y0,
            p - p0,
            cy
        ));
        let want_y = yaw.clamp(-1.15, 1.15);
        assert!(
            (y - y0 - want_y).abs() < 0.15,
            "the driver's head {:.2} for a look {yaw}",
            y - y0
        );
        assert!(
            (p - p0 - pitch).abs() < 0.15,
            "the driver's head {:.2} up for a look {pitch}",
            p - p0
        );
    }
    g.players[0].input.look = [0.0, 0.0];
    // the passenger: the look as the world has it, against the car's nose
    let r = car_r(&g);
    let nose = r * Vec3::Z;
    let car_yaw = (-nose.x).atan2(-nose.z);
    g.players[1].input.yaw = car_yaw;
    g.players[1].input.pitch = 0.0;
    g.step();
    let (ry0, _) = facing(head_of(&g, 1), car_r(&g));
    g.players[1].input.yaw = car_yaw - 0.7;
    g.step();
    let (ry, _) = facing(head_of(&g, 1), car_r(&g));
    let turned =
        (ry - ry0 + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    rows.push(format!(
        "passenger look 0.7 right: head {turned:+.2} (from {ry0:+.2} to {ry:+.2}; the car's yaw {car_yaw:+.2})"
    ));
    assert!(
        (turned + 0.7).abs() < 0.15,
        "the passenger's head {turned:.2} (from {ry0:.2} to {ry:.2})"
    );
    // on foot, up and down
    let mut w = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    w.join(tx);
    w.step();
    let pel = |w: &Game| w.players[0].stride.pose.as_ref().expect("posed")[h::PELVIS].1;
    let (_, f0) = facing(head_of(&w, 0), pel(&w));
    w.players[0].input.pitch = 0.5;
    w.step();
    let (_, f1) = facing(head_of(&w, 0), pel(&w));
    rows.push(format!("on foot look 0.5 up: head {:+.2}", f1 - f0));
    assert!(
        (f1 - f0 - 0.5).abs() < 0.15,
        "on foot the head {:.2}",
        f1 - f0
    );
    // astride, to the left
    let (mut b, bike) = riding("motorbike", 0.0);
    let br = |b: &Game| pose(&b.world, b.vehs[bike].built.chassis).unwrap().1;
    let (by0, _) = facing(head_of(&b, 0), br(&b));
    b.players[0].input.look = [0.7, 0.0];
    b.step();
    let (by, _) = facing(head_of(&b, 0), br(&b));
    rows.push(format!("astride look 0.7 left: head {:+.2}", by - by0));
    assert!(
        (by - by0 - 0.7).abs() < 0.15,
        "astride the head {:.2}",
        by - by0
    );
    println!("LOOK {}", rows.join("; "));
}

/// D-192: the helicopter's pilot holds its cyclic stick in the right hand.
#[test]
fn players_fly_the_helicopter_with_a_hand_on_the_stick() {
    let (mut g, car) = crate::seats::tests::two_aboard("heli");
    for _ in 0..10 {
        g.step();
    }
    let crate::seats::Car::Jolt(slot) = car else {
        unreachable!()
    };
    let posed = g.players[0].stride.pose.clone().expect("seated");
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let kit = g.pkit.as_ref().unwrap();
    let hand = cr.inverse() * (kit.arms.hand_at(1, posed[h::FOREARM_R]) - cp);
    let stick = crate::arms::stick_of("heli").unwrap();
    println!(
        "HELI the pilot's right hand {:.3} m from the stick's grip",
        hand.distance(stick)
    );
    assert!(hand.distance(stick) < 0.06);
}
