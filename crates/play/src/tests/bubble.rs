//! The robots' electric bubble (D-194): a capture on foot made into a bubble that E and running
//! cannot move, walked to a cell and floated in, set down and let go, the player's controls back;
//! towed behind a police car; never through a wall. The bike's tow is in `tests::police`
//! (`a_police_bike_bubbles_you_and_tows_you`). Each test prints what it measured (`BUBBLE ...`).

use super::*;
use crate::base::{Brain, Duty};
use crate::bubble::{FADE, R};
use crate::police::Job;
use lab::march::Style;

/// Where the far floor's tests stand, its top at 0.
const AT: Vec3 = Vec3::new(1000.0, 0.0, -200.0);

/// The far floor with one player standing at `AT`.
fn floor() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 200.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(AT.x, -1.0, AT.z))
                .friction(0.9),
        )
        .unwrap();
    crate::tests::smart::clear(&mut g);
    g.step();
    put(&mut g, 0, AT);
    for _ in 0..30 {
        g.step();
    }
    g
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

/// The bubble player `k` is in: its middle.
fn middle(g: &Game, k: usize) -> Option<Vec3> {
    g.bubble_at(g.players[k].id)
}

/// E pressed and the run held toward `way` on foot's keys, as a player in a bubble might.
fn struggle(g: &mut Game, k: usize, i: usize) {
    let p = &mut g.players[k];
    if i % 15 == 0 {
        p.input.act = p.acts + 1;
    }
    p.input.f = 1.0;
    p.input.run = true;
    p.input.jump += (i % 20 == 0) as u32;
    p.input.fire = i % 10 < 5;
}

/// D-194, the owner: "like a special gravity wand, and so pressing e or running is useless". On
/// the far floor: a bubble made round a player standing there; E pressed four times a second, the
/// run held, jumping and firing for 4 s, it stays where it is held and they stay in it; sent 9 m
/// on, it goes there, its player's body drawn in it as frozen.
#[test]
fn in_the_bubble_e_and_running_do_nothing() {
    let mut g = floor();
    let feet = g.base_player_at(0).unwrap();
    assert!(g.bubble_make(0, None), "a bubble made");
    assert!(g.in_bubble(0));
    assert!(
        g.players[0].character.is_none(),
        "their body out of the world"
    );
    for _ in 0..(1.0 / DT) as usize {
        g.step();
    }
    let at = middle(&g, 0).unwrap();
    let i = g.bubble_of(g.players[0].id).unwrap();
    let radius = g.bubbles.list[i].radius;
    println!(
        "BUBBLE MADE: its middle {:.2} m over where their feet were, {:.2} m across, its radius {radius:.2}",
        at.y - feet.y,
        (at - feet).with_y(0.0).length()
    );
    assert!((radius - R).abs() < 1e-3, "grown to its size");
    // held still where it is (nobody holds it: the test sends it), struggling
    g.bubbles.list[i].aim = Some(at);
    let mut drift = 0.0f32;
    for n in 0..(4.0 / DT) as usize {
        struggle(&mut g, 0, n);
        g.step();
        drift = drift.max((middle(&g, 0).unwrap() - at).with_y(0.0).length());
        assert!(g.in_bubble(0), "still in it");
    }
    println!("BUBBLE STRUGGLE: 4 s of E, the run, jumps and the trigger: it moved {drift:.3} m");
    assert!(drift < 0.05, "E and running move it nowhere");
    // sent on
    let to = at + Vec3::X * 9.0;
    g.bubbles.list[i].aim = Some(to);
    g.players[0].input = Input::default();
    for _ in 0..(4.0 / DT) as usize {
        g.step();
    }
    let now = middle(&g, 0).unwrap();
    let drawn = g.players[0].stride.pose.as_ref().map(|p| p[h::PELVIS].0);
    let off = drawn.map_or(f32::MAX, |p| (p - now).length());
    let floor = g.floor_at(now.x, now.z, now.y);
    println!(
        "BUBBLE SENT: 9 m on, {:.3} m from where it was sent, its bottom {:.2} m over the floor, the body drawn with its hips {off:.2} m from its middle",
        (now - to).with_y(0.0).length(),
        now.y - R - floor
    );
    assert!((now - to).with_y(0.0).length() < 0.1);
    assert!(off < 0.5, "their body drawn inside it");
}

/// D-194: the bubble is a body that collides. On the far floor a wall 3 m high; a bubble sent 8 m
/// past it from 3 m before it, and again from 25 m back at its fastest: it stops against the wall
/// each time, never more than a quarter of its radius into it for a moment (Jolt's sweep), and
/// rests against its face.
#[test]
fn the_bubble_never_passes_through_a_wall() {
    for back in [3.0f32, 25.0] {
        let mut g = floor();
        let face = AT.x + back;
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.15, 1.5, 4.0)).unwrap(),
                &BodySettings::new_static().position(RVec3::new(face + 0.15, 1.5, AT.z)),
            )
            .unwrap();
        assert!(g.bubble_make(0, None));
        for _ in 0..(1.0 / DT) as usize {
            g.step();
        }
        let i = g.bubble_of(g.players[0].id).unwrap();
        g.bubbles.list[i].aim = Some(AT + Vec3::X * (back + 8.0));
        let (mut most, mut fastest) = (f32::MIN, 0.0f32);
        for _ in 0..(5.0 / DT) as usize {
            g.step();
            let m = middle(&g, 0).unwrap();
            most = most.max(m.x);
            let v = g
                .world
                .body(g.bubbles.list[i].body)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
            fastest = fastest.max(v);
        }
        let gap = face - most;
        let rest = face - middle(&g, 0).unwrap().x;
        println!(
            "BUBBLE WALL: sent from {back} m before it, at most {fastest:.1} m/s; its middle came within {gap:.3} m of the wall's face (its radius {R}), resting {rest:.3} m from it"
        );
        // (a swept body may sink into what it meets by up to a quarter of its radius for a tick,
        // Jolt's `mLinearCastMaxPenetration`, before it is pushed back out)
        assert!(gap > R * 0.75, "never through the wall");
        assert!((rest - R).abs() < 0.03, "at rest against it, not in it");
    }
}

/// D-194 on foot in the base: provoked standing near the cells, caught by a robot's reach: a
/// bubble; E and the run held all the while do nothing; the robot walks it alongside to the first
/// free cell, it floats in through the doorway, sets down, the door latches, they are jailed and
/// let go, and walking again once it has faded.
#[test]
fn a_robot_on_foot_bubbles_you_and_floats_you_into_a_cell() {
    let mut g = crate::tests::base::town(1);
    let at = Vec3::new(74.0, 0.0, 153.0);
    put(&mut g, 0, at);
    g.give_wand(0, Tool::Beam);
    for _ in 0..30 {
        g.step();
    }
    let id = g.players[0].id;
    let me = g.base_player_at(0).unwrap();
    g.provoke(id, "a test", me);
    let (mut made, mut jailed, mut walking) = (None, None, None);
    let mut walked = 0.0f32;
    let mut was: Option<Vec3> = None;
    let mut near = f32::MAX;
    let mut far = 0.0f32;
    let mut cell_mid = None;
    for n in 0..(150.0 / DT) as usize {
        let s = n as f32 * DT;
        if g.in_bubble(0) {
            struggle(&mut g, 0, n);
        } else if jailed.is_some() {
            // let go: W held
            g.players[0].input = Input {
                f: 1.0,
                ..Input::default()
            };
        } else {
            g.players[0].input = Input::default();
        }
        g.step();
        if made.is_none() && g.in_bubble(0) {
            made = Some(s);
        }
        if let Some(m) = middle(&g, 0) {
            if let Some(w) = was {
                walked += (m - w).with_y(0.0).length();
            }
            was = Some(m);
            // the robot holding it: how far from it
            if let Some(crate::bubble::Holder::Robot(t)) = g.bubble_holder(id) {
                let p = g.body_at(g.troopers.list[t].body.parts[h::PELVIS]);
                let d = (p - m).with_y(0.0).length();
                near = near.min(d);
                far = far.max(d);
            }
        }
        if jailed.is_none() && g.base.jailed.contains_key(&id) {
            jailed = Some(s);
            cell_mid = middle(&g, 0);
        }
        if jailed.is_some() && walking.is_none() && g.players[0].mode == Mode::Walk {
            walking = Some((s, g.base_player_at(0).unwrap()));
        }
        if let Some((t0, f0)) = walking
            && s > t0 + 1.0
        {
            let f = g.base_player_at(0).unwrap();
            println!(
                "BUBBLE CELL: walking again {:.2} s after being jailed; 1 s of W moved them {:.2} m",
                t0 - jailed.unwrap(),
                (f - f0).with_y(0.0).length()
            );
            assert!((f - f0).with_y(0.0).length() > 0.5, "their controls back");
            break;
        }
    }
    let cell = g.base.jailed.get(&id).copied();
    for (t, w, what) in &g.bubbles.log {
        println!("BUBBLE LOG {:.1} s: player {w}: {what}", *t as f32 * DT);
    }
    println!(
        "BUBBLE CELL: bubbled at {made:?} s, carried {walked:.1} m, its robot {near:.2} to {far:.2} m from its middle, jailed at {jailed:?} s in cell {cell:?}, its middle then {cell_mid:?}"
    );
    assert!(made.is_some(), "a bubble made");
    assert!(jailed.is_some(), "jailed");
    assert!(walked > 2.0, "it went with its robot");
    assert!(near > R, "never pressed into its robot");
    let c = cell.unwrap();
    let base = g.city.base.clone().unwrap();
    assert_eq!(base.cell_at(cell_mid.unwrap()), Some(c), "inside the cell");
    assert!(g.base.doors[c].latched, "the door latched");
    assert!(!g.players[0].has_wand, "the wand taken");
    assert!(walking.is_some(), "let go");
    let _ = FADE;
}

/// D-194 in a police car's chase: stopped in a sedan with a police car near, its robot pulls them
/// out and makes its bubble, walks it to its car and tows it behind toward the base; 20 s into the
/// tow the car has gone at least 60 m, the bubble behind it, never more than `BRAKE` from where it
/// tows it.
#[test]
fn a_police_car_tows_your_bubble() {
    let mut g = crate::tests::police::town(1, 1, 0);
    g.police.no_bail = true;
    crate::tests::police::start_as_made(&mut g, 0);
    let slot_p = g.police.units[0].slot.unwrap();
    let (pp, f) = {
        let (p, q) = pose(&g.world, g.vehs[slot_p].built.chassis).unwrap();
        (p, q * Vec3::Z)
    };
    let s0 = (0..g.vehs.len())
        .find(|&s| g.vehs[s].model == "sedan")
        .unwrap();
    let at = pp + f * 40.0;
    let (model, group) = (g.vehs[s0].model, g.vehs[s0].group);
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(s0);
    let s0 = g
        .spawn_vehicle(
            model,
            file,
            group,
            at.with_y(g.floor_at(at.x, at.z, at.y + 2.0)),
            f.x.atan2(f.z).to_degrees(),
            false,
            None,
        )
        .unwrap();
    for _ in 0..20 {
        g.step();
    }
    g.enter_vehicle(0, s0).expect("in");
    for _ in 0..20 {
        g.step();
    }
    let id = g.players[0].id;
    let me = g.body_at(g.vehs[s0].built.chassis);
    g.provoke(id, "a test", me);
    let (mut made, mut towing): (Option<f32>, Option<(f32, Vec3)>) = (None, None);
    let mut lag_most = 0.0f32;
    let mut last = String::new();
    for n in 0..(120.0 / DT) as usize {
        let s = n as f32 * DT;
        if g.in_bubble(0) {
            struggle(&mut g, 0, n);
        } else {
            g.players[0].input = Input::default();
        }
        g.step();
        let t = g.police_trooper(0);
        let line = format!(
            "{:?} custody {:?} task {:?} in bubble {}",
            g.police.units[0].job,
            g.police.units[0].custody,
            t.and_then(|t| g.troopers.list[t].brain.as_deref().map(|b| b.task)),
            g.in_bubble(0)
        );
        if line != last {
            println!("BUBBLE CAR {s:.1} s: {line}");
            last = line;
        }
        if made.is_none() && g.in_bubble(0) {
            made = Some(s);
        }
        let tow = matches!(g.police.units[0].job, Job::Transport { .. })
            && g.police.units[0].custody == Some(id);
        if towing.is_none() && tow {
            towing = Some((s, g.body_at(g.vehs[slot_p].built.chassis)));
        }
        if let Some((t0, p0)) = towing {
            lag_most = lag_most.max(g.bubble_lag(id));
            if s > t0 + 20.0 {
                let p = g.body_at(g.vehs[slot_p].built.chassis);
                let m = middle(&g, 0).unwrap();
                let (_, q) = pose(&g.world, g.vehs[slot_p].built.chassis).unwrap();
                let behind = (p - m)
                    .with_y(0.0)
                    .dot((q * Vec3::Z).with_y(0.0).normalize());
                println!(
                    "BUBBLE CAR: bubbled at {made:?} s, in tow at {t0:.1} s; 20 s on the car has gone {:.1} m, the bubble {behind:.1} m behind its middle, lagging at most {lag_most:.2} m",
                    (p - p0).with_y(0.0).length()
                );
                assert!(
                    (p - p0).with_y(0.0).length() > 60.0,
                    "towed on toward the base"
                );
                assert!(behind > 2.0, "behind the car");
                assert!(lag_most < crate::bubble::BRAKE, "it kept up");
                assert!(g.in_bubble(0));
                return;
            }
        }
    }
    for (t, w, what) in &g.police.log {
        println!("BUBBLE CAR LOG {:.1} s: player {w}: {what}", *t as f32 * DT);
    }
    panic!("never towed 20 s (bubbled at {made:?}, towing {towing:?})");
}

/// The far floor with two players: the one caught (0) and a friend (1) with the wand; a black robot
/// standing at `AT` holding player 0 in its bubble beside it (no mind: it stands and holds).
fn rescue_scene() -> (Game, usize) {
    let mut g = floor();
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    for _ in 0..10 {
        g.step();
    }
    let t = g
        .spawn_trooper_with(
            AT,
            0.0,
            Style::MARCH,
            crate::trooper::Kind::Trooper,
            crate::base::ARMS,
        )
        .expect("a robot");
    g.troopers.list[t].brain = Some(Box::new(Brain::new(Duty::Guard {
        at: AT,
        facing: 0.0,
    })));
    put(&mut g, 0, AT + Vec3::X * 1.0);
    put(&mut g, 1, AT + Vec3::new(0.0, 0.0, -9.0));
    for _ in 0..60 {
        g.step();
    }
    assert!(g.bubble_make(0, None));
    let id = g.players[0].id;
    g.troopers.list[t].brain.as_deref_mut().unwrap().holding = Some(id);
    for _ in 0..(2.0 / DT) as usize {
        g.step();
    }
    assert_eq!(g.bubble_holder(id), Some(crate::bubble::Holder::Robot(t)));
    (g, t)
}

/// Player `k`'s eye.
fn eye_of(g: &Game, k: usize) -> Vec3 {
    g.base_player_at(k).unwrap() + Vec3::Y * (HEIGHT - 0.18)
}

/// Player `k` looks at `at`.
fn look_at(g: &mut Game, k: usize, at: Vec3) {
    let d = at - eye_of(g, k);
    g.players[k].input.yaw = (-d.x).atan2(-d.z);
    g.players[k].input.pitch = d.y.atan2(d.with_y(0.0).length());
}

/// The friend (player 1) takes a crate in the wand's grab from 2 m before them and flings it with
/// a click at `at`; the steps after until `secs`.
fn fling_crate_at(g: &mut Game, at: Vec3, secs: f32) {
    g.give_wand(1, Tool::Beam);
    let me = g.base_player_at(1).unwrap();
    let way = (at - me).with_y(0.0).normalize();
    let spot = me + way * 2.2;
    g.spawn_loose("crate", spot + Vec3::Y * 0.52, Quat::IDENTITY, &[], true)
        .expect("a crate");
    for _ in 0..30 {
        g.step();
    }
    look_at(g, 1, spot + Vec3::Y * 0.5);
    g.players[1].input.grab = false;
    g.step();
    g.players[1].input.grab = true;
    for _ in 0..(1.0 / DT) as usize {
        g.step();
    }
    assert!(g.players[1].held.is_some(), "the crate in the wand's grab");
    look_at(g, 1, at);
    for _ in 0..20 {
        g.step();
    }
    g.players[1].input.throws += 1;
    for _ in 0..(secs / DT) as usize {
        g.step();
    }
}

/// D-194, the owner (2026-11-18): "maybe it requires a friend to intervene and rescue you, launch a
/// crate or car at the robot to release the bubble". A friend flings a crate with the wand at the
/// robot holding the bubble: the robot loses it, the bubble fades, its player stands.
#[test]
fn a_friend_s_crate_makes_the_robot_lose_the_bubble() {
    let (mut g, t) = rescue_scene();
    let id = g.players[0].id;
    let chest = g.body_at(g.troopers.list[t].body.parts[h::CHEST]);
    fling_crate_at(&mut g, chest, 0.6);
    let i = g.bubble_of(id);
    let hit = i.map_or(0.0, |i| g.bubbles.list[i].robot_hit_most);
    let lost = i.is_none_or(|i| g.bubbles.list[i].fading.is_some());
    for _ in 0..(1.5 / DT) as usize {
        g.step();
    }
    for (t, w, what) in &g.bubbles.log {
        println!(
            "BUBBLE RESCUE LOG {:.1} s: player {w}: {what}",
            *t as f32 * DT
        );
    }
    println!(
        "BUBBLE RESCUE: a crate flung at the robot; the hardest hit on it {hit:.0} N·s before it let go, lost {lost}, the player {}",
        if g.players[0].mode == Mode::Walk {
            "standing"
        } else {
            "not standing"
        }
    );
    assert!(lost, "the robot lost the bubble");
    assert!(g.players[0].mode == Mode::Walk, "they stand free");
}

/// D-194, the owner: "or knock you out of the bubble". A friend flings a crate with the wand at the
/// bubble itself: its player is knocked out of it and stands.
#[test]
fn a_friend_s_crate_knocks_you_out_of_the_bubble() {
    let (mut g, _) = rescue_scene();
    let id = g.players[0].id;
    let at = middle(&g, 0).unwrap();
    fling_crate_at(&mut g, at, 0.6);
    let i = g.bubble_of(id);
    let knocked = i.is_none_or(|i| g.bubbles.list[i].fading.is_some());
    for _ in 0..(1.5 / DT) as usize {
        g.step();
    }
    for (t, w, what) in &g.bubbles.log {
        println!(
            "BUBBLE KNOCK LOG {:.1} s: player {w}: {what}",
            *t as f32 * DT
        );
    }
    println!(
        "BUBBLE KNOCK: a crate flung at the bubble: knocked out {knocked}, the player {}",
        if g.players[0].mode == Mode::Walk {
            "standing"
        } else {
            "not standing"
        }
    );
    assert!(knocked, "knocked out of the bubble");
    assert!(g.players[0].mode == Mode::Walk, "they stand free");
}

/// What the rescues' thresholds are judged against (D-194, a measure): the momentum a thing gives
/// up meeting the robot or the bubble: a crate flung by the wand (a click, and from 6 m), a crate
/// pushed at 4 m/s by hand's pace, a sedan driven into the robot at 3, 5 and 8 m/s.
#[test]
#[ignore = "a measure: cargo test -p play --release rescue_hits_measured -- --ignored --nocapture"]
fn rescue_hits_measured() {
    for (what, robot) in [("crate at the robot", true), ("crate at the bubble", false)] {
        let (mut g, t) = rescue_scene();
        let id = g.players[0].id;
        let at = if robot {
            g.body_at(g.troopers.list[t].body.parts[h::CHEST])
        } else {
            middle(&g, 0).unwrap()
        };
        fling_crate_at(&mut g, at, 0.6);
        let i = g.bubble_of(id).unwrap();
        println!(
            "RESCUE HIT {what}: on the robot {:.0} N·s, on the bubble {:.0} N·s; the robot {:?}, its pelvis {:.2} m from where it stood",
            g.bubbles.list[i].robot_hit_most,
            g.bubbles.list[i].hit_most,
            g.troopers.list[t].life,
            (g.body_at(g.troopers.list[t].body.parts[h::PELVIS]) - AT)
                .with_y(0.0)
                .length()
        );
    }
    for v in [3.0f32, 5.0, 8.0] {
        let (mut g, t) = rescue_scene();
        let id = g.players[0].id;
        let pelvis = g.body_at(g.troopers.list[t].body.parts[h::PELVIS]);
        // a sedan 8 m off the robot's far side from the bubble, rolling at it
        let start = pelvis - Vec3::X * 8.0;
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
        tune(&mut file);
        let group = g.vehs.len() as u32 + 1;
        let slot = g
            .spawn_vehicle("sedan", file, group, start.with_y(0.0), 90.0, false, None)
            .unwrap();
        for _ in 0..10 {
            g.step();
        }
        let (mut near, mut speed_near) = (f32::MAX, 0.0f32);
        for _ in 0..(3.0 / DT) as usize {
            // (rolling at it, its brakes off, held at that speed until its nose is 0.6 m short)
            let c = g.body_at(g.vehs[slot].built.chassis);
            g.auto_command(slot, crate::autodrive::Command::default());
            if (pelvis - c).with_y(0.0).length() > 2.9
                && let Ok(mut b) = g.world.body_mut(g.vehs[slot].built.chassis)
            {
                let vy = Vec3::from(b.linear_velocity()).y;
                b.set_linear_velocity(oxijolt::Vec3::new(v, vy, 0.0));
            }
            g.step();
            let c = g.body_at(g.vehs[slot].built.chassis);
            let d = (c - g.body_at(g.troopers.list[t].body.parts[h::PELVIS]))
                .with_y(0.0)
                .length();
            if d < near {
                near = d;
                speed_near = g
                    .world
                    .body(g.vehs[slot].built.chassis)
                    .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
            }
        }
        let i = g.bubble_of(id);
        for (t, w, what) in &g.bubbles.log {
            println!("RESCUE LOG {:.1} s: player {w}: {what}", *t as f32 * DT);
        }
        println!(
            "RESCUE HIT sedan (its middle within {near:.2} m of the robot's pelvis, then at {speed_near:.1} m/s)"
        );
        println!(
            "RESCUE HIT sedan at {v} m/s into the robot: on the robot {:.0} N·s, on the bubble {:.0} N·s, let go {}",
            i.map_or(f32::NAN, |i| g.bubbles.list[i].robot_hit_most),
            i.map_or(f32::NAN, |i| g.bubbles.list[i].hit_most),
            i.is_none_or(|i| g.bubbles.list[i].fading.is_some())
        );
    }
}

/// A tug of war (D-194's addition, Q210): the rescue's scene with the friend standing `from` m
/// from the bubble on its far side from the robot, the wand's grab on it, then walking back from it
/// `secs` s. Whether the robot lost it, when, the farthest it was dragged from where its robot
/// would have it, and the farthest the friend was from it.
fn tug(from: f32, secs: f32) -> (Option<f32>, f32, f32) {
    let (mut g, t) = rescue_scene();
    let id = g.players[0].id;
    let at = middle(&g, 0).unwrap();
    let robot = g.body_at(g.troopers.list[t].body.parts[h::PELVIS]);
    let away = (at - robot).with_y(0.0).normalize();
    put(&mut g, 1, at + away * from);
    g.give_wand(1, Tool::Beam);
    for _ in 0..30 {
        g.step();
    }
    let m = middle(&g, 0).unwrap();
    look_at(&mut g, 1, m);
    g.players[1].input.grab = false;
    g.step();
    g.players[1].input.grab = true;
    for _ in 0..30 {
        g.step();
    }
    let held = g
        .bubble_of(id)
        .is_some_and(|i| g.players[1].held == Some(g.bubbles.list[i].body));
    assert!(held, "the wand holds the bubble");
    let (mut lost, mut far) = (None, 0.0f32);
    for n in 0..(secs / DT) as usize {
        g.players[1].input.f = -1.0;
        g.step();
        if let (Some(m), Some(f)) = (middle(&g, 0), g.base_player_at(1)) {
            far = far.max((m - f).with_y(0.0).length());
        }
        if lost.is_none()
            && g.bubble_of(id)
                .is_none_or(|i| g.bubbles.list[i].fading.is_some())
        {
            lost = Some(n as f32 * DT);
        }
    }
    let dragged = g
        .bubble_of(id)
        .map_or(f32::NAN, |i| g.bubbles.list[i].tug_most);
    for (t, w, what) in &g.bubbles.log {
        println!("TUG LOG {:.1} s: player {w}: {what}", *t as f32 * DT);
    }
    (lost, dragged, far)
}

/// What a tug of war comes to (D-194's addition, a measure): the friend's wand on the bubble from
/// 3 to 10 m, walking back 5 s.
#[test]
#[ignore = "a measure: cargo test -p play --release tug_measured -- --ignored --nocapture"]
fn tug_measured() {
    for from in [3.0f32, 5.0, 6.0, 7.0, 8.0, 10.0] {
        let (lost, dragged, far) = tug(from, 5.0);
        println!(
            "TUG from {from} m: the robot lost it {lost:?} s in; dragged at most {dragged:.2} m; the friend at most {far:.1} m from it"
        );
    }
}

/// D-194's addition, the owner (Q210): "yes let's look into battling wands". A friend's wand on
/// a robot's bubble from near, walking back with it, wins it: the robot's field gives; from far
/// it does not, the field holding it until the wand lets go.
#[test]
fn a_friend_s_wand_wins_a_tug_near_and_loses_it_far() {
    let (near, _, _) = tug(4.0, 5.0);
    let (far, dragged, _) = tug(9.0, 5.0);
    println!(
        "TUG: from 4 m the robot lost it {near:?} s in; from 9 m {far:?} (dragged at most {dragged:.2} m)"
    );
    assert!(near.is_some(), "near, the wand wins");
    assert!(far.is_none(), "far, the robot keeps it");
}

/// D-194's addition, the owner (Q211): "if you really try resist or escape, termination mode
/// should be triggered". In the base, caught; a friend's crate makes the robot lose the bubble:
/// standing there, they are caught again and never targeted; walking off, targeted once they are
/// `ESCAPE_FROM` from where they stood free.
#[test]
fn escaping_after_a_rescue_brings_termination() {
    for walk in [false, true] {
        let mut g = crate::tests::base::town(2);
        put(&mut g, 0, Vec3::new(74.0, 0.0, 153.0));
        put(&mut g, 1, Vec3::new(100.0, 0.0, 190.0));
        for _ in 0..30 {
            g.step();
        }
        let id = g.players[0].id;
        let me = g.base_player_at(0).unwrap();
        g.provoke(id, "a test", me);
        // caught, held 5 s
        let mut held_for = 0;
        for _ in 0..(60.0 / DT) as usize {
            g.players[0].input = Input::default();
            g.step();
            if matches!(g.bubble_holder(id), Some(crate::bubble::Holder::Robot(_))) {
                held_for += 1;
            }
            if held_for as f32 * DT > 5.0 {
                break;
            }
        }
        let Some(crate::bubble::Holder::Robot(t)) = g.bubble_holder(id) else {
            panic!("never caught");
        };
        // the friend 5 m off the robot, away from the bubble, flings a crate at its chest
        let chest = g.body_at(g.troopers.list[t].body.parts[h::CHEST]);
        let b = middle(&g, 0).unwrap();
        let away = (chest - b).with_y(0.0).normalize();
        put(&mut g, 1, chest + away * 5.0);
        fling_crate_at(&mut g, chest, 1.5);
        let freed = g.players[0].mode == Mode::Walk;
        let start = g.base_player_at(0);
        let (mut doomed_at, mut caught_again) = (None, false);
        for n in 0..(12.0 / DT) as usize {
            let s = n as f32 * DT;
            g.players[0].input = Input::default();
            if walk && g.players[0].mode == Mode::Walk {
                g.players[0].input.yaw = std::f32::consts::FRAC_PI_2 * 3.0;
                g.players[0].input.f = 1.0;
            }
            g.step();
            if doomed_at.is_none() && g.base.doomed.contains(&id) {
                doomed_at = Some((s, g.base_player_at(0)));
            }
            caught_again |= g.in_bubble(0);
        }
        for (t, w, what) in &g.bubbles.log {
            println!("ESCAPE LOG {:.1} s: player {w}: {what}", *t as f32 * DT);
        }
        let went = match (start, doomed_at.and_then(|d| d.1)) {
            (Some(a), Some(b)) => (b - a).with_y(0.0).length(),
            _ => f32::NAN,
        };
        println!(
            "ESCAPE {}: freed {freed}, targeted {:?} s on ({went:.1} m from where freed), caught again {caught_again}",
            if walk { "walking off" } else { "standing" },
            doomed_at.map(|d| d.0)
        );
        assert!(freed, "the crate freed them");
        if walk {
            assert!(doomed_at.is_some(), "walking off is escaping: termination");
        } else {
            assert!(doomed_at.is_none(), "standing there is not escaping");
            assert!(caught_again, "standing there, caught again");
        }
    }
}

/// D-194's addition (Q211): fighting the robot taking you. Wanted on the far side of the base's
/// yard, a robot coming for them: one round into it is a slip (wanted, not targeted); a second
/// within 10 s is a fight: targeted for termination.
#[test]
fn fighting_the_robot_taking_you_brings_termination() {
    let mut g = crate::tests::base::town(1);
    put(&mut g, 0, Vec3::new(74.0, 0.0, 153.0));
    g.players[0].gun = Some(crate::guns::Gun::full(crate::guns::Kind::Pistol));
    g.players[0].slot = 1;
    for _ in 0..30 {
        g.step();
    }
    let id = g.players[0].id;
    let me = g.base_player_at(0).unwrap();
    g.provoke(id, "a test", me);
    let mut hits = Vec::new();
    for _ in 0..(40.0 / DT) as usize {
        g.players[0].input = Input::default();
        g.step();
        // the nearest robot after them, within 7 m: shot at its chest, twice, 2 s apart
        let t =
            (0..g.troopers.list.len()).find(|&t| {
                g.troopers.list[t].brain.as_deref().is_some_and(
                    |b| matches!(b.task, crate::base::Task::Chase { who } if who == id),
                ) && (g.body_at(g.troopers.list[t].body.parts[h::PELVIS]) - me)
                    .with_y(0.0)
                    .length()
                    < 7.0
            });
        if let Some(t) = t
            && hits.len() < 2
            && hits
                .last()
                .is_none_or(|&s: &u64| g.tick - s > (2.0 / DT) as u64)
        {
            let n = g.base.fights.get(&id).map_or(0, |v| v.len());
            let chest = g.body_at(g.troopers.list[t].body.parts[h::CHEST]);
            crate::guns::tests::shoot_at(&mut g, chest);
            if g.base.fights.get(&id).map_or(0, |v| v.len()) > n || g.base.doomed.contains(&id) {
                hits.push(g.tick);
                println!(
                    "FIGHT: a round into the robot after them ({} landed), targeted {}",
                    hits.len(),
                    g.base.doomed.contains(&id)
                );
                if hits.len() == 1 {
                    assert!(!g.base.doomed.contains(&id), "one round is a slip");
                }
            }
        }
        if g.base.doomed.contains(&id) || g.in_bubble(0) {
            break;
        }
    }
    for (t, w, what) in &g.base.log {
        println!("FIGHT LOG {:.1} s: player {w}: {what}", *t as f32 * DT);
    }
    assert_eq!(hits.len(), 2, "two rounds landed before it took them");
    assert!(g.base.doomed.contains(&id), "a fight: termination");
}
