//! No more instant hops (D-193, `transit.rs`): into a car by its door along a path, out of it the same
//! way backwards, a door that will not open wide slowing or stopping it, onto a bike with a leg over its
//! saddle and off it; every tick of it the body others see, no part of it jumping.

use super::*;
use crate::seats::Car;
use crate::transit::{Stage, Way};

const AT: Vec3 = Vec3::new(1000.0, 0.0, -300.0);

/// The far floor with `n` players joined, the horde and the spiders sent away, a step taken.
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
    g.step();
    g
}

fn steps(g: &mut Game, n: usize) {
    for _ in 0..n {
        g.step();
    }
}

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
    g.players[k].input.pitch = 0.0;
}

fn feet(g: &Game, k: usize) -> Vec3 {
    g.players[k]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map_or(Vec3::splat(f32::NAN), |c| Vec3::from(c.position()))
}

/// A fresh `model` standing at `at`, facing +z: its slot.
fn model_at(g: &mut Game, model: &'static str, at: Vec3) -> usize {
    if !g.vehs.iter().any(|v| v.model == model) {
        g.step();
    }
    let slot = g.vehs.iter().position(|v| v.model == model).expect("one");
    let group = g.vehs[slot].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    g.spawn_vehicle(model, file, group, at, 0.0, false, None)
        .unwrap();
    slot
}

/// Player `k` stood `out` m out from car `slot`'s seat `seat` (none: the driver's) door, looking at
/// its middle.
fn at_the_door(g: &mut Game, k: usize, slot: usize, seat: Option<usize>, out: f32) {
    let car = Car::Jolt(slot);
    let (cp, cr) = g.car_pose(car).unwrap();
    let door = g.door_at(car, seat);
    let local = cr.inverse() * (door - cp);
    let stand = cp + cr * Vec3::new(local.x + local.x.signum() * out, 0.0, local.z);
    stand_at(g, k, stand.with_y(0.05), 0.0);
    steps(g, 3);
    g.look_at(k, door);
}

/// E pressed by player `k`.
fn press_e(g: &mut Game, k: usize) {
    g.players[k].input.act += 1;
    g.step();
}

/// What a move measured, tick by tick: how long it walked to its spot and moved (ticks), the most any
/// part went in one tick (m), the poses at the shares asked for, and the hands' acts seen.
struct Watched {
    /// where the most step was: the part, the tick of the watch, the move's share then
    worst: (usize, usize, f32),
    walked: u64,
    moved: u64,
    most_step: f32,
    at: Vec<(f32, Vec<(Vec3, Quat)>)>,
    acts: Vec<u8>,
    shares: Vec<f32>,
}

/// Steps until player `k`'s move is done (at most `most` ticks), watching their drawn body.
fn watch(g: &mut Game, k: usize, most: usize, want: &[f32]) -> Watched {
    let mut w = Watched {
        worst: (0, 0, 0.0),
        walked: 0,
        moved: 0,
        most_step: 0.0,
        at: Vec::new(),
        acts: Vec::new(),
        shares: Vec::new(),
    };
    let mut last: Option<Vec<(Vec3, Quat)>> = g.players[k].stride.pose.clone();
    let _ = &mut last;
    let mut asked = want.iter().copied().peekable();
    for tick in 0..most {
        let before = g.players[k].transit.as_ref().map(|t| t.stage);
        g.step();
        match before {
            Some(Stage::Approach { .. }) => w.walked += 1,
            Some(Stage::Move { .. }) => w.moved += 1,
            _ => {}
        }
        if let Some(posed) = g.players[k].stride.pose.clone() {
            if let Some(l) = &last {
                for (i, (a, b)) in l.iter().zip(&posed).enumerate() {
                    if a.0.distance(b.0) > w.most_step {
                        w.most_step = a.0.distance(b.0);
                        let q = match g.players[k].transit.as_ref().map(|t| t.stage) {
                            Some(Stage::Move { q }) => q,
                            _ => -1.0,
                        };
                        w.worst = (i, tick, q);
                    }
                }
            }
            last = Some(posed.clone());
            if let Some(Stage::Move { q }) = g.players[k].transit.as_ref().map(|t| t.stage) {
                w.shares.push(q);
                w.acts.push(g.players[k].hands.act & 15);
                if asked.peek().is_some_and(|&s| q >= s) {
                    w.at.push((asked.next().unwrap(), posed));
                }
            }
        }
        if g.players[k].transit.is_none() && before.is_some() {
            break;
        }
    }
    let _ = ();
    // (and a few ticks on: no jump as the move hands over to walking or sitting)
    for t in 0..3 {
        g.step();
        if let (Some(posed), Some(l)) = (g.players[k].stride.pose.clone(), &last) {
            for (i, (a, b)) in l.iter().zip(&posed).enumerate() {
                if a.0.distance(b.0) > w.most_step {
                    w.most_step = a.0.distance(b.0);
                    w.worst = (i, 1000 + t, 2.0);
                }
            }
            last = Some(posed);
        }
    }
    println!(
        "WATCH the most step {:.3} m: part {} at tick {} (share {:.2})",
        w.most_step, w.worst.0, w.worst.1, w.worst.2
    );
    w
}

/// Part `i` of `posed` in car `slot`'s frame.
fn local(g: &Game, slot: usize, p: Vec3) -> Vec3 {
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    cr.inverse() * (p - cp)
}

/// D-193: into the sedan by its open driver's door along a path: walked to the doorway, turned, the
/// head ducked, sat on the seat's edge with the legs out, the legs swung in last, in about 1.2 s;
/// no part jumps more than a few centimetres a tick; out the same way backwards, the door opened
/// first, standing beside the car at the end, facing where they look.
#[test]
fn players_get_into_and_out_of_a_car_along_a_path() {
    let mut g = floor(1);
    let slot = model_at(&mut g, "sedan", AT + Vec3::new(0.0, 0.0, -6.0));
    steps(&mut g, 60);
    at_the_door(&mut g, 0, slot, None, 1.0);
    let door = g.seat_door(slot, None).expect("the driver's door");
    press_e(&mut g, 0);
    steps(&mut g, 60);
    assert!(!g.door_shut(slot, door), "the first E opened it");
    g.look_at(0, g.door_at(Car::Jolt(slot), None));
    g.events.clear();
    let stood = feet(&g, 0);
    press_e(&mut g, 0);
    assert!(
        g.players[0]
            .transit
            .as_ref()
            .is_some_and(|t| t.way == Way::CarIn),
        "E again: on the way in"
    );
    assert!(g.players[0].mode == Mode::Walk, "not in the seat at once");
    let w = watch(&mut g, 0, 400, &[0.24, 0.5, 0.76]);
    let seated = g.players[0].stride.pose.clone().unwrap();
    let at = |q: usize, part: usize| local(&g, slot, w.at[q].1[part].0);
    let seat_head = local(&g, slot, seated[h::HEAD].0);
    let seat_pelvis = local(&g, slot, seated[h::PELVIS].0);
    let sounds: Vec<String> = g
        .events
        .iter()
        .filter(|e| {
            matches!(
                e["k"].as_str(),
                Some("shuffle" | "seat_squeak" | "door_shut")
            )
        })
        .map(|e| e["k"].as_str().unwrap().to_string())
        .collect();
    println!(
        "IN the sedan: walked {} ticks to the doorway from {:.2} m out, moved {} ticks; the most a part \
         went in a tick {:.3} m; pelvis (car frame) {:.2?} at 0.24, {:.2?} at 0.5, {:.2?} at 0.76, seated \
         {seat_pelvis:.2?}; head {:.2?}, {:.2?}, {:.2?}, seated {seat_head:.2?}; the hands' act {:?} to {:?}; \
         sounds {sounds:?}",
        w.walked,
        (stood - g.door_at(Car::Jolt(slot), None))
            .with_y(0.0)
            .length(),
        w.moved,
        w.most_step,
        at(0, h::PELVIS),
        at(1, h::PELVIS),
        at(2, h::PELVIS),
        at(0, h::HEAD),
        at(1, h::HEAD),
        at(2, h::HEAD),
        w.acts.first(),
        w.acts.last(),
    );
    assert!(
        g.players[0].mode == Mode::Drive { veh: slot },
        "in at the end"
    );
    assert!(
        (60..=100).contains(&w.moved),
        "about 1.2 s along the path: {} ticks",
        w.moved
    );
    assert!(w.most_step < 0.3, "no part jumps: {:.3} m", w.most_step);
    // halfway, sitting on the seat's outer edge with the legs out over the sill
    assert!(
        at(1, h::PELVIS).x > seat_pelvis.x + 0.1,
        "halfway on the seat's edge, toward the door"
    );
    let foot_out = local(&g, slot, w.at[1].1[h::FOOT_L].0)
        .x
        .max(local(&g, slot, w.at[1].1[h::FOOT_R].0).x);
    assert!(
        foot_out > 0.8,
        "the feet still outside at halfway: {foot_out:.2}"
    );
    assert!(w.acts.iter().all(|&a| a == crate::arms::ENTER));
    assert!(sounds.iter().any(|s| s == "shuffle") && sounds.iter().any(|s| s == "seat_squeak"));
    // the door swung shut behind you
    let mut shut = None;
    for t in 0..180 {
        if g.door_shut(slot, door) {
            shut = Some(t);
            break;
        }
        g.step();
    }
    println!("IN the door latched {shut:?} ticks after");
    assert!(shut.is_some());
    // out by E looking at the door: it opens first, then the path back out
    steps(&mut g, 30);
    g.players[0].input.look = [0.4, 0.0];
    g.events.clear();
    let look = g.players[0].input.look;
    g.players[0].input.look = [1.2, 0.0];
    press_e(&mut g, 0);
    g.players[0].input.look = look;
    assert!(
        g.players[0]
            .transit
            .as_ref()
            .is_some_and(|t| t.way == Way::CarOut),
        "E: on the way out"
    );
    let w = watch(&mut g, 0, 400, &[0.25, 0.5, 0.76]);
    let door_ticks = g
        .events
        .iter()
        .position(|e| e["k"] == "door_open")
        .is_some();
    let stand = feet(&g, 0);
    let out = local(&g, slot, stand);
    let face = g.players[0].input.yaw;
    let (_, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let car_yaw = {
        let f = cr * Vec3::Z;
        (-f.x).atan2(-f.z)
    };
    let turned = (face - car_yaw + 3.0 * std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI;
    println!(
        "OUT of the sedan: moved {} ticks; the most a part went in a tick {:.3} m (the walk's first ticks \
         after it too); standing at {out:.2?} in the car's frame, facing {turned:.2} rad left of its nose \
         (looked 0.4); the door opened {door_ticks}; pelvis {:.2?} at 0.5",
        w.moved,
        w.most_step,
        local(&g, slot, w.at[1].1[h::PELVIS].0),
    );
    assert!(g.players[0].mode == Mode::Walk, "out at the end");
    assert!((60..=110).contains(&w.moved), "{} ticks", w.moved);
    assert!(w.most_step < 0.3, "no part jumps: {:.3} m", w.most_step);
    assert!(
        out.x > 0.9 && out.x < 1.8,
        "beside the driver's door: {out:.2?}"
    );
    assert!(
        (turned - 0.4).abs() < 0.15,
        "facing where they looked: {turned:.2}"
    );
    assert!(w.acts.iter().all(|&a| a == crate::arms::OUT));
}

/// D-193: a door that will not open wide: held a third open by its motor (something leaning on it),
/// the squeeze in is slower than through a door wide open; against a wall that leaves it no room,
/// nobody gets in.
#[test]
fn a_door_that_will_not_open_wide_slows_or_stops_the_squeeze() {
    let mut ticks = Vec::new();
    for held in [None, Some(0.42f32)] {
        let mut g = floor(1);
        let slot = model_at(&mut g, "sedan", AT + Vec3::new(0.0, 0.0, -6.0));
        steps(&mut g, 60);
        at_the_door(&mut g, 0, slot, None, 1.0);
        let door = g.seat_door(slot, None).unwrap();
        press_e(&mut g, 0);
        steps(&mut g, 60);
        g.look_at(0, g.door_at(Car::Jolt(slot), None));
        press_e(&mut g, 0);
        // (the door pushed back to a gap of `held` m and held there)
        let mut gaps = Vec::new();
        let mut moved = 0;
        for _ in 0..400 {
            if let Some(gap) = held {
                let len = g.vehs[slot]
                    .file
                    .panels
                    .iter()
                    .find(|p| p.id == g.vehs[slot].built.panels[door].id)
                    .unwrap()
                    .size[2];
                let open = g.vehs[slot].built.panels[door]
                    .hinge_angle(&g.world)
                    .unwrap_or(0.0)
                    .signum();
                if let Some(m) = g.vehs[slot].built.panels[door].powered.as_mut() {
                    m.aim(open * (gap / len).asin());
                }
            }
            let moving = matches!(
                g.players[0].transit.as_ref().map(|t| t.stage),
                Some(Stage::Move { .. })
            );
            g.step();
            if moving {
                moved += 1;
                gaps.push(g.door_gap(slot, door).unwrap_or(f32::NAN));
            }
            if g.players[0].transit.is_none() {
                break;
            }
        }
        let mean = gaps.iter().sum::<f32>() / gaps.len().max(1) as f32;
        println!(
            "SQUEEZE the door {}: in after {moved} ticks of the move, its gap {mean:.2} m on average; in: {}",
            if held.is_some() {
                "held part open"
            } else {
                "wide open"
            },
            g.players[0].mode == Mode::Drive { veh: slot }
        );
        assert!(g.players[0].mode == Mode::Drive { veh: slot });
        ticks.push(moved);
    }
    assert!(
        ticks[1] as f32 > ticks[0] as f32 * 1.25,
        "slower through a narrow gap: {ticks:?}"
    );
    // a wall along the driver's side, 0.2 m off it: the door opens against it, and nobody gets in
    let mut g = floor(1);
    let slot = model_at(&mut g, "sedan", AT + Vec3::new(0.0, 0.0, -6.0));
    steps(&mut g, 60);
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let half = g.exit_reach(slot) - RADIUS - 0.15;
    let wall_at = cp + cr * Vec3::new(half + 0.2 + 0.05, 0.0, 0.0);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(0.05, 1.5, 3.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(wall_at.x, 1.5, wall_at.z))
                .rotation(cr.into()),
        )
        .unwrap();
    // (standing at the door's front end, past the wall's end, looking at it)
    let door = g.seat_door(slot, None).unwrap();
    let front = cp + cr * Vec3::new(half + 0.5, 0.0, 3.4);
    stand_at(&mut g, 0, front.with_y(0.05), 0.0);
    steps(&mut g, 3);
    g.look_at(0, g.door_at(Car::Jolt(slot), None));
    press_e(&mut g, 0);
    steps(&mut g, 90);
    let gap = g.door_gap(slot, door).unwrap_or(0.0);
    g.look_at(0, g.door_at(Car::Jolt(slot), None));
    press_e(&mut g, 0);
    let began = g.players[0].transit.is_some();
    steps(&mut g, 240);
    println!(
        "SQUEEZE against a wall 0.2 m off: the door's gap {gap:.2} m; E began a way in: {began}; in after 4 s: {}",
        g.players[0].mode != Mode::Walk
    );
    assert!(
        gap < crate::transit::GAP_LEAST + 0.05,
        "the wall holds it: {gap:.2}"
    );
    assert!(g.players[0].mode == Mode::Walk, "nobody gets through");
}

/// D-193: a door held to a crack (0.2 m) lets nobody in; and a driver whose doors on both sides are
/// held to a crack is shut in (`Game::exit_blocked`, where D-196 starts), still in the seat.
#[test]
fn nobody_squeezes_through_a_crack() {
    let mut g = floor(1);
    let slot = model_at(&mut g, "sedan", AT + Vec3::new(0.0, 0.0, -6.0));
    steps(&mut g, 60);
    at_the_door(&mut g, 0, slot, None, 1.0);
    let door = g.seat_door(slot, None).unwrap();
    press_e(&mut g, 0);
    steps(&mut g, 60);
    let hold = |g: &mut Game, i: usize, gap: f32| {
        let len = g.vehs[slot]
            .file
            .panels
            .iter()
            .find(|p| p.id == g.vehs[slot].built.panels[i].id)
            .unwrap()
            .size[2];
        let open = g.vehs[slot].built.panels[i]
            .hinge_angle(&g.world)
            .unwrap_or(0.0)
            .signum();
        if let Some(m) = g.vehs[slot].built.panels[i].powered.as_mut() {
            m.aim(open * (gap / len).asin());
        }
    };
    // (held to the crack first, then E)
    for _ in 0..60 {
        hold(&mut g, door, 0.2);
        g.step();
    }
    g.look_at(0, g.door_at(Car::Jolt(slot), None));
    g.events.clear();
    press_e(&mut g, 0);
    for _ in 0..200 {
        hold(&mut g, door, 0.2);
        g.step();
    }
    let failed = g.events.iter().any(|e| e["k"] == "squeeze_fail");
    println!(
        "CRACK in: the gap {:.2} m; in {}; the squeeze failed {failed}",
        g.door_gap(slot, door).unwrap_or(f32::NAN),
        g.players[0].mode != Mode::Walk
    );
    assert!(g.players[0].mode == Mode::Walk && failed);
    // in by a door wide open, then both front doors held to a crack as they open: shut in
    steps(&mut g, 60);
    g.players[0].transit = None;
    g.enter_vehicle(0, slot).unwrap();
    steps(&mut g, 30);
    let other = (0..g.vehs[slot].built.panels.len())
        .find(|&i| i != door && g.seat_door(slot, Some(0)) == Some(i))
        .expect("the passenger's door");
    g.events.clear();
    g.players[0].input.look = [1.2, 0.0];
    press_e(&mut g, 0);
    for _ in 0..200 {
        for i in [door, other] {
            if !g.door_shut(slot, i) {
                hold(&mut g, i, 0.15);
            }
        }
        g.step();
    }
    let shut_in = g.events.iter().find(|e| e["k"] == "shut_in").cloned();
    println!(
        "CRACK out: {shut_in:?}; still at the wheel {}",
        g.players[0].mode == Mode::Drive { veh: slot }
    );
    assert!(shut_in.is_some_and(|e| e["tried"] == 2));
    assert!(g.players[0].mode == Mode::Drive { veh: slot });
}

/// D-193: onto the motorbike from its side, the far leg swung up over the saddle, settled astride in
/// about 0.8 s; off it the same way back, standing beside it.
#[test]
fn players_swing_a_leg_over_the_bike() {
    for model in ["motorbike", "ebike"] {
        let mut g = floor(1);
        let slot = model_at(&mut g, model, AT + Vec3::new(0.0, 0.0, -6.0));
        steps(&mut g, 60);
        let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        stand_at(
            &mut g,
            0,
            (cp + cr * Vec3::new(1.0, 0.0, 0.0)).with_y(0.05),
            0.0,
        );
        steps(&mut g, 3);
        g.look_at(0, cp + Vec3::Y * 0.6);
        assert!(
            matches!(g.usable(0), Some(crate::usable::Use::Drive { .. })),
            "{model}: E would get on: {:?}",
            g.usable(0)
        );
        press_e(&mut g, 0);
        let w = watch(&mut g, 0, 300, &[0.55, 0.8]);
        // the far leg (the right, from the left side) over the saddle at the swing
        let foot = |q: usize| local(&g, slot, w.at[q].1[h::FOOT_R].0);
        let saddle = astride::astride(model).unwrap().hips;
        println!(
            "ON the {model}: walked {} ticks, moved {} ticks; the most a part went in a tick {:.3} m; the \
             right foot (bike frame) {:.2?} at 0.55, {:.2?} at 0.8 (the hips astride at {saddle:.2?})",
            w.walked,
            w.moved,
            w.most_step,
            foot(0),
            foot(1)
        );
        assert!(g.players[0].mode == Mode::Drive { veh: slot });
        assert!((44..=76).contains(&w.moved), "{model}: {} ticks", w.moved);
        assert!(w.most_step < 0.3, "{model}: {:.3}", w.most_step);
        assert!(
            foot(0).y > 0.35,
            "{model}: the leg up at the swing: {:.2?}",
            foot(0)
        );
        // off: E looking to the left, off on the left (D-96's "look either side + E")
        steps(&mut g, 30);
        g.players[0].input.look = [1.2, 0.0];
        press_e(&mut g, 0);
        let began = g.players[0].transit.as_ref().map(|t| t.way);
        let w = watch(&mut g, 0, 300, &[0.45]);
        let out = local(&g, slot, feet(&g, 0));
        println!(
            "OFF the {model}: {began:?}, moved {} ticks; the most a part went in a tick {:.3} m; standing at \
             {out:.2?} in its frame",
            w.moved, w.most_step
        );
        assert_eq!(began, Some(Way::BikeOff));
        assert!(g.players[0].mode == Mode::Walk);
        assert!(w.most_step < 0.3, "{model}: {:.3}", w.most_step);
        assert!(out.x > 0.35 && out.x < 0.9, "{model}: beside it: {out:.2?}");
    }
}

/// D-193: the page's eye rides the head along a path (`HEAD_EYE`, the eye in the head's frame): it is
/// where the walking eye is (1.62 m over the feet) for a body standing still, so the view does not
/// jump as a path ends on foot or begins from it.
#[test]
fn the_eye_in_the_head_is_the_walking_eye() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT.with_y(0.05), 0.7);
    steps(&mut g, 20);
    let posed = g.players[0].stride.pose.clone().unwrap();
    let (c, r) = posed[h::HEAD];
    let eye = feet(&g, 0) + Vec3::Y * (HEIGHT - 0.18);
    let e = r.inverse() * (eye - c);
    println!("EYE in the head's frame: {:.3?}", e);
    let page = std::fs::read_to_string(repo_root().join("crates/play/web/index.html")).unwrap();
    let js = format!(
        "const HEAD_EYE = new T.Vector3({:.2}, {:.2}, {:.2})",
        e.x, e.y, e.z
    )
    .replace("-0.00", "0.00");
    assert!(page.contains(&js), "the page's {js}");
}

/// D-193: thrown down by a fall (5 m, a roll), at rest the body gets up along a path: from how it lay
/// onto its knees, then up, in about 1.1 s, no part jumping; then on its feet where it knelt.
#[test]
fn a_thrown_body_gets_up_along_a_path() {
    let (mut g, land) = crate::tests::falls::set_up(crate::tests::falls::Onto::Floor);
    let cid = g.players[0].character.expect("standing");
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(land + Vec3::Y * 5.0))
        .unwrap();
    g.players[0].flying = true;
    let mut began = None;
    for i in 0..600 {
        g.step();
        if g.players[0]
            .transit
            .as_ref()
            .is_some_and(|t| t.way == Way::GetUp)
        {
            began = Some(i);
            break;
        }
    }
    let lay = g.players[0].stride.pose.clone();
    let w = watch(&mut g, 0, 300, &[0.45]);
    let knelt = w.at.first().map(|(_, p)| p[h::PELVIS].0.y - land.y);
    let up = g.players[0]
        .stride
        .pose
        .clone()
        .map(|p| p[h::PELVIS].0.y - land.y);
    println!(
        "GETUP after a 5 m fall: began {began:?} ticks on; moved {} ticks; the most a part went in a tick \
         {:.3} m; the pelvis {:.2?} m up as it lay, {knelt:.2?} kneeling, {up:.2?} standing; on foot {}",
        w.moved,
        w.most_step,
        lay.map(|p| p[h::PELVIS].0.y - land.y),
        g.players[0].mode == Mode::Walk
    );
    assert!(began.is_some(), "it got up along a path");
    assert!(g.players[0].mode == Mode::Walk);
    assert!((60..=80).contains(&w.moved), "{} ticks", w.moved);
    assert!(w.most_step < 0.3, "no part jumps: {:.3}", w.most_step);
    assert!(
        knelt.is_some_and(|y| y > 0.2 && y < 0.8),
        "kneeling: {knelt:?}"
    );
}

/// D-193, the owner's q197: sent far off (the pits' help point, the hospital's button, the clear
/// switch, the robot race from on foot) by the robots' zap: the body sinks into a puddle where it
/// stands, is gone under the ground while the puddle runs, and rises out of it there; the page is
/// told as for a robot's far zap.
#[test]
fn players_are_sent_far_off_by_the_robots_zap() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT.with_y(0.05), 0.0);
    steps(&mut g, 20);
    let from = feet(&g, 0);
    let stood = g.players[0].stride.pose.clone().unwrap()[h::PELVIS].0.y;
    let to = AT + Vec3::new(40.0, 0.0, -30.0);
    g.events.clear();
    g.zap_player(0, to);
    let told = g
        .events
        .iter()
        .find(|e| e["k"] == "robot_zap")
        .map(|e| (e["mode"].clone(), e["run"].as_f64().unwrap_or(0.0)));
    let (s1, s2, ticks) = {
        let t = g.players[0].transit.as_ref().expect("zapping");
        let (a, b) = t.zap.unwrap();
        (a, b, t.ticks)
    };
    let mut sunk = (f32::MAX, Vec3::NAN);
    let mut under = f32::MIN;
    let mut n = 0;
    while g.players[0].transit.is_some() && n < 300 {
        let q = match g.players[0].transit.as_ref().map(|t| t.stage) {
            Some(Stage::Move { q }) => q,
            _ => 0.0,
        };
        g.step();
        n += 1;
        let y = g.players[0]
            .stride
            .pose
            .as_ref()
            .map_or(f32::NAN, |p| p[h::PELVIS].0.y);
        if q < s1 * 0.95 {
            sunk = (sunk.0.min(y), feet(&g, 0));
        } else if q > s1 * 1.05 && q < s2 * 0.95 {
            under = under.max(y);
        }
    }
    steps(&mut g, 3);
    let arrived = feet(&g, 0);
    let up = g.players[0].stride.pose.clone().unwrap()[h::PELVIS].0.y;
    println!(
        "ZAP 50 m: the page told {told:?}; {n} ticks (planned {ticks}); sinking, the pelvis down to {:.2} m from {stood:.2} with the feet {:.2} m from where they stood; while the puddle ran it was at most {under:.2} m; arrived {:.2} m from the spot, the pelvis {up:.2} m",
        sunk.0,
        (sunk.1 - from).with_y(0.0).length(),
        (arrived - to).with_y(0.0).length()
    );
    assert!(told.is_some_and(|(m, _)| m == "fade"), "the page is told");
    assert!(sunk.0 < stood - 0.5 && (sunk.1 - from).with_y(0.0).length() < 0.05);
    assert!(under < -0.5, "under the ground while it runs: {under:.2}");
    assert!((arrived - to).with_y(0.0).length() < 0.3);
    assert!((up - stood).abs() < 0.05 && g.players[0].mode == Mode::Walk);
}

/// D-193 round two (the audit's 5): the bus's driver gets up out of the seat into the aisle beside it
/// along a path, and back down into it, not at once.
#[test]
fn the_bus_driver_sits_down_and_gets_up_along_a_path() {
    let mut g = floor(1);
    let slot = model_at(&mut g, "bus", AT + Vec3::new(0.0, 0.0, -6.0));
    steps(&mut g, 30);
    g.enter_vehicle(0, slot).unwrap();
    steps(&mut g, 30);
    // up: Q (the engine off)
    g.players[0].input.quits += 1;
    g.step();
    let began = g.players[0].transit.as_ref().map(|t| t.way);
    let w = watch(&mut g, 0, 300, &[0.5]);
    let stood = local(&g, slot, feet(&g, 0));
    println!(
        "BUS up: {began:?}, moved {} ticks, the most a part went in a tick {:.3} m; standing at {stood:.2?} in the bus's frame (the aisle's spot {:.2?})",
        w.moved,
        w.most_step,
        crate::bus::STANDS
    );
    assert_eq!(began, Some(Way::CarOut));
    assert!(g.players[0].mode == Mode::Walk);
    assert!(w.most_step < 0.3 && (40..=70).contains(&w.moved));
    assert!(
        (stood - crate::bus::STANDS).with_y(0.0).length() < 0.3,
        "in the aisle"
    );
    // down: E looking at the wheel
    steps(&mut g, 20);
    let wheel = g.bus_wheel(slot).unwrap().0;
    g.look_at(0, wheel);
    assert_eq!(g.usable(0), Some(crate::usable::Use::BusWheel(slot)));
    press_e(&mut g, 0);
    let w = watch(&mut g, 0, 300, &[0.5]);
    println!(
        "BUS down: walked {} ticks, moved {} ticks, the most a part went in a tick {:.3} m; driving {}",
        w.walked,
        w.moved,
        w.most_step,
        g.players[0].mode == Mode::Drive { veh: slot }
    );
    assert!(g.players[0].mode == Mode::Drive { veh: slot });
    assert!(w.most_step < 0.3 && (40..=70).contains(&w.moved));
}

/// D-193 round two (the audit's 6): into a beam car over its side along a path, and out the same
/// way.
#[test]
fn players_get_into_and_out_of_a_beam_car_along_a_path() {
    let mut g = floor(1);
    let c = g
        .beams
        .iter()
        .position(|b| b.model == "jeep4")
        .expect("a beam jeep");
    g.reset_beam(c, AT + Vec3::new(0.0, 0.05, -6.0), 0.0);
    steps(&mut g, 60);
    let (cp, cr) = g.beams[c].body.frame();
    stand_at(
        &mut g,
        0,
        (cp + cr * Vec3::new(2.2, 0.0, 0.0)).with_y(0.05),
        0.0,
    );
    steps(&mut g, 3);
    let seat = g.beam_seat(c).0;
    g.look_at(0, seat);
    let u = g.usable(0);
    press_e(&mut g, 0);
    let began = g.players[0].transit.as_ref().map(|t| t.way);
    let w = watch(&mut g, 0, 400, &[0.5]);
    println!(
        "BEAM in: E would {u:?}; {began:?}; walked {} ticks, moved {} ticks, the most a part went in a tick {:.3} m; in {}",
        w.walked,
        w.moved,
        w.most_step,
        g.players[0].mode == Mode::Beam { car: c }
    );
    assert_eq!(began, Some(Way::CarIn));
    assert!(g.players[0].mode == Mode::Beam { car: c });
    assert!(w.most_step < 0.3 && (60..=90).contains(&w.moved));
    steps(&mut g, 30);
    g.players[0].input.quits += 1;
    g.step();
    let began = g.players[0].transit.as_ref().map(|t| t.way);
    let w = watch(&mut g, 0, 400, &[0.5]);
    let (cp, cr) = g.beams[c].body.frame();
    let out = cr.inverse() * (feet(&g, 0) - cp);
    println!(
        "BEAM out: {began:?}; moved {} ticks, the most a part went in a tick {:.3} m; standing at {out:.2?} in its frame",
        w.moved, w.most_step
    );
    assert_eq!(began, Some(Way::CarOut));
    assert!(g.players[0].mode == Mode::Walk);
    assert!(w.most_step < 0.3 && out.x > 1.2);
}

/// D-193 round two, the owner's q199: a motorbike lying on its side is lifted upright by hand (a
/// torque, not a snap: it comes up over a second or so), then the leg goes over it.
#[test]
fn a_fallen_bike_is_lifted_upright_before_the_leg_goes_over() {
    let mut g = floor(1);
    let slot = model_at(&mut g, "motorbike", AT + Vec3::new(0.0, 0.0, -6.0));
    // (pushed over: a shove about its length, and let lie)
    steps(&mut g, 30);
    let (_, r0) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let chassis = g.vehs[slot].built.chassis;
    g.wake_whole(slot);
    if let Ok(mut b) = g.world.body_mut(chassis) {
        let _ = b.add_angular_impulse((r0 * Vec3::Z * 140.0).into());
    }
    steps(&mut g, 240);
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let lay = (cr * Vec3::Y).y;
    let f = (cr * Vec3::Z).with_y(0.0).normalize();
    let left = Vec3::Y.cross(f);
    stand_at(&mut g, 0, (cp + left * 1.2).with_y(0.05), 0.0);
    steps(&mut g, 3);
    g.look_at(0, cp + Vec3::Y * 0.3);
    let u = g.usable(0);
    press_e(&mut g, 0);
    let mut ups = Vec::new();
    let mut lifting = 0;
    let mut chassis = g.vehs[slot].built.chassis;
    for _ in 0..400 {
        let before = g.players[0].transit.as_ref().map(|t| t.stage);
        g.step();
        if matches!(before, Some(Stage::Lift { .. })) {
            lifting += 1;
            if let Some((_, r)) = pose(&g.world, chassis) {
                ups.push((r * Vec3::Y).y.clamp(-1.0, 1.0).acos());
            }
        }
        chassis = g.vehs[slot].built.chassis;
        if g.players[0].transit.is_none() && before.is_some() {
            break;
        }
    }
    let most_tilt_step = ups
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0f32, f32::max);
    println!(
        "LIFT the motorbike lying (its up {lay:.2}); E would {u:?}; lifted over {lifting} ticks, its lean {:.2?} rad at the start, {:.2?} a third of the way, {:.2?} at the end; the most its lean changed in a tick {most_tilt_step:.3} rad; on it {}",
        ups.first(),
        ups.get(ups.len() / 3),
        ups.last(),
        g.players[0].mode == Mode::Drive { veh: slot }
    );
    assert!(lay < 0.7, "it lay down: {lay:.2}");
    assert!(
        lifting >= 20,
        "lifted over time, not at once: {lifting} ticks"
    );
    assert!(most_tilt_step < 0.17, "no snap: {most_tilt_step:.3} rad");
    assert!(g.players[0].mode == Mode::Drive { veh: slot });
}
