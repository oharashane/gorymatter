//! The sun switch (D-125): E on it brings the sun for the setting's time, then the night comes
//! back; E again while it is up puts it out early; the sun's time goes in every snapshot and
//! with the sky; each flip is an event; the switch stands on its sidewalk, signed.

use super::*;
use crate::settings::K;
use crate::usable::Use;

/// A game with one player, stepped once (the switch's solid is made at the first step).
fn game() -> (Game, Receiver<Out>) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    g.join(tx);
    g.step();
    (g, rx)
}

/// The sun's seconds left as the snapshot carries them: two bytes after the players' block
/// (the tick, the moved objects' count and their rows, the players' count and their rows, as the
/// page reads them).
fn sun_in(snap: &[u8]) -> f32 {
    let objs = u16::from_le_bytes([snap[4], snap[5]]) as usize;
    let mut o = 6 + objs * 30;
    let players = snap[o] as usize;
    o += 1 + players * PLAYER_ROW;
    u16::from_le_bytes([snap[o], snap[o + 1]]) as f32 / 10.0
}

/// A player's row in the snapshot, bytes (as the page decodes it).
const PLAYER_ROW: usize = 2 + 1 + 2 + 2 + 20 + 1 + 2 + 1 + 2 + 1 + 1 + 2 + 1 + 4;

/// The `sun` values of every sky message sent since `rx` was last drained.
fn skies(rx: &Receiver<Out>) -> Vec<f64> {
    std::iter::from_fn(|| rx.try_recv().ok())
        .filter_map(|m| match m {
            Out::Text(t) => serde_json::from_str::<Value>(&t).ok(),
            _ => None,
        })
        .filter(|v| v["t"] == "sky")
        .filter_map(|v| v["sun"].as_f64())
        .collect()
}

/// Player 0 stood a step before the switch's face, looking at its lever.
fn at_the_switch(g: &mut Game) {
    let (at, face, pivot) = {
        let sw = g.sun.as_ref().expect("the switch");
        (sw.at, sw.face, sw.pivot())
    };
    super::smart::put(g, at + face * 1.1);
    for _ in 0..10 {
        g.step();
    }
    g.look_at(0, pivot);
    g.step();
}

/// The lever's pose: up (on) or down (off), by where its length points.
fn lever_up(g: &Game) -> bool {
    let sw = g.sun.as_ref().expect("the switch");
    let (_, q) = g.objs[sw.lever.expect("the lever")]
        .fixed
        .expect("posed by hand");
    (q * Vec3::Y).y > 0.0
}

/// E at the switch: the sun on for the setting's time, in the snapshot and the sky, an event;
/// the time up, the night comes back and the lever is down.
#[test]
fn e_at_the_switch_brings_the_sun_and_it_sets_on_time() {
    let (mut g, rx) = game();
    let sw = g.sun.as_ref().expect("the town has room for the switch");
    println!(
        "SUN the switch stands at ({:.1}, {:.2}, {:.1}), facing ({:.0}, {:.0})",
        sw.at.x, sw.at.y, sw.at.z, sw.face.x, sw.face.z
    );
    g.settings.set_for_test(K::SunSecs, 3.0);
    at_the_switch(&mut g);
    assert_eq!(g.usable(0), Some(Use::Sun), "E would flip the switch");
    assert_eq!(g.sun_left(), 0.0);
    assert_eq!(sun_in(&g.snapshot(true)), 0.0);
    assert!(!lever_up(&g));
    skies(&rx);
    g.players[0].input.act += 1;
    g.step();
    // (the sky it made due goes out with the next step's `settings_tick`)
    g.step();
    let left = g.sun_left();
    assert!((left - 3.0).abs() <= DT * 1.5, "{left} s of sun");
    assert!((sun_in(&g.snapshot(false)) - 3.0).abs() <= 0.11);
    assert!(lever_up(&g));
    let me = g.players[0].id as u64;
    let on: Vec<&Value> = g.events.iter().filter(|e| e["k"] == "sun").collect();
    assert_eq!(on.len(), 1, "{:?}", g.events);
    assert_eq!(
        (on[0]["on"].as_bool(), on[0]["by"].as_u64()),
        (Some(true), Some(me))
    );
    let sky = skies(&rx);
    assert!(
        sky.last().is_some_and(|&s| s > 2.5),
        "the sky says the sun is up: {sky:?}"
    );
    // a second on, still up and counting down
    for _ in 0..60 {
        g.step();
    }
    let left = g.sun_left();
    assert!((left - 2.0).abs() <= DT * 1.5, "{left} s left");
    assert!(lever_up(&g));
    // its time up: night, the lever down, the sunset an event, the sky says 0
    for _ in 0..125 {
        g.step();
    }
    assert_eq!(g.sun_left(), 0.0);
    assert_eq!(sun_in(&g.snapshot(false)), 0.0);
    assert!(!lever_up(&g));
    let set: Vec<&Value> = g
        .events
        .iter()
        .filter(|e| e["k"] == "sun" && e["set"] == true)
        .collect();
    assert_eq!(set.len(), 1);
    assert_eq!(skies(&rx).last(), Some(&0.0));
}

/// E again while the sun is up puts it out early; the switch works again after.
#[test]
fn a_second_press_turns_it_off_early() {
    let (mut g, _rx) = game();
    g.settings.set_for_test(K::SunSecs, 60.0);
    at_the_switch(&mut g);
    g.players[0].input.act += 1;
    g.step();
    assert!(g.sun_left() > 59.0);
    for _ in 0..30 {
        g.step();
    }
    assert_eq!(g.usable(0), Some(Use::Sun));
    g.players[0].input.act += 1;
    g.step();
    assert_eq!(g.sun_left(), 0.0);
    assert_eq!(sun_in(&g.snapshot(false)), 0.0);
    assert!(!lever_up(&g));
    let flips: Vec<(Option<bool>, Option<u64>)> = g
        .events
        .iter()
        .filter(|e| e["k"] == "sun")
        .map(|e| (e["on"].as_bool(), e["by"].as_u64()))
        .collect();
    let me = g.players[0].id as u64;
    assert_eq!(flips, vec![(Some(true), Some(me)), (Some(false), Some(me))]);
    // and on again
    g.players[0].input.act += 1;
    g.step();
    assert!(g.sun_left() > 59.0);
    assert!(lever_up(&g));
}

/// The switch stands on the middle block's west sidewalk by the crossing you start at, off the
/// roadway, signed; its solid is in the world; E from the road's middle does not reach it.
#[test]
fn the_switch_stands_on_the_sidewalk_signed() {
    let (mut g, _rx) = game();
    let (at, face, body) = {
        let sw = g.sun.as_ref().expect("the switch");
        (sw.at, sw.face, sw.body.expect("its solid"))
    };
    let s = g.city.streets[1];
    let kerb = s + city::STREET / 2.0 - city::SIDEWALK;
    assert!(
        at.x > kerb && at.x < s + city::STREET / 2.0,
        "{at}: on the sidewalk"
    );
    assert!(
        (at.y - city::KERB_HEIGHT).abs() < 0.02,
        "{at}: on the sidewalk's top"
    );
    assert!(at.z > s + city::STREET / 2.0 && at.z < s + city::STREET / 2.0 + 15.0);
    assert_eq!(face, Vec3::NEG_X, "its face to the street you start in");
    let start = Vec3::from(g.city.spawn);
    println!(
        "SUN {:.1} m from where you start",
        (at - start).with_y(0.0).length()
    );
    assert!(
        g.world
            .body(body)
            .is_ok_and(|b| b.motion_type() == oxijolt::MotionType::Static)
    );
    // it has its room to itself: its whole box meets nothing in the world but its own body and
    // the ground (the billboard's, D-126, and every other body made before it included)
    let half = Vec3::new(0.5, 1.05, 0.5);
    let shape = Shape::new_box(half.into()).unwrap();
    let probe = oxijolt::CollideShape::new(
        &shape,
        v3(at + Vec3::Y * (half.y + 0.1)),
        Quat::IDENTITY.into(),
    );
    let others: Vec<BodyId> = g
        .world
        .collide_shape(&probe, &QueryFilter::new())
        .unwrap_or_default()
        .into_iter()
        .map(|h| h.body)
        .filter(|&b| b != body && b != g.ground)
        .collect();
    assert!(others.is_empty(), "the switch's room is taken: {others:?}");
    if let Some(bb) = g.screens.first() {
        println!(
            "SUN the billboard's screen at ({:.1}, {:.1})",
            bb.at.x, bb.at.z
        );
    }
    let sign = g
        .city
        .signs
        .iter()
        .find(|s| s.text == "SUN SWITCH")
        .expect("its board");
    assert!((Vec3::new(sign.x, 0.0, sign.z) - at.with_y(0.0)).length() < 0.2);
    assert_eq!(sign.state, "board");
    assert!(g.city_json.contains("SUN SWITCH"), "the pages are sent it");
    // from the road's middle, out of reach
    super::smart::put(&mut g, Vec3::new(s, 0.0, at.z));
    for _ in 0..10 {
        g.step();
    }
    let pivot = g.sun.as_ref().unwrap().pivot();
    g.look_at(0, pivot);
    g.step();
    assert_ne!(g.usable(0), Some(Use::Sun));
}
