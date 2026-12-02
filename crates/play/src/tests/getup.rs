//! Getting up stands still (D-193's addition, 2026-12-02): a player knocked down (by a spider's
//! knock or a fall) who gets up pressing nothing stands where they got up; Space held from the seat
//! or from lying there does not hop them off, so a knock after they are up does not carry them away.

use super::*;
use crate::spider::tests::{AT, far_game};

/// How a get-up went: when they were on their feet (s from the knock), the most their feet went
/// along the ground in the `secs` after (m), their feet's height above where they stood up at the
/// most (m), and their speed along the ground at the end (m/s).
#[derive(Debug, Clone, Copy)]
struct Still {
    up: Option<f32>,
    moved: f32,
    rose: f32,
    speed: f32,
}

/// Player `k`'s feet, if on foot.
fn feet(g: &Game, k: usize) -> Option<Vec3> {
    g.players[k]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map(|c| Vec3::from(c.position()))
}

/// What a watch does once, this long after they stood (s).
type Then = Option<(f32, Box<dyn FnMut(&mut Game)>)>;

/// Steps until player `k`, once down, is on their feet again (up to 10 s), then `secs` more, Space held as
/// `hb` throughout and no other key; `then` runs once, its seconds after they stood.
fn watch(g: &mut Game, k: usize, secs: f32, hb: bool, mut then: Then) -> Still {
    let (mut up, mut down) = (None, false);
    for t in 0..(10.0 / DT) as u64 {
        g.players[k].input.hb = hb;
        g.step();
        down |= matches!(g.players[k].mode, Mode::Thrown { .. });
        if down && g.players[k].mode == Mode::Walk && g.players[k].transit.is_none() {
            up = Some((t + 1) as f32 * DT);
            break;
        }
    }
    let Some(from) = feet(g, k) else {
        return Still {
            up: None,
            moved: f32::NAN,
            rose: f32::NAN,
            speed: f32::NAN,
        };
    };
    let (mut moved, mut rose) = (0.0f32, 0.0f32);
    for t in 0..(secs / DT) as u64 {
        if let Some((at, f)) = then.as_mut()
            && (t as f32 * DT) >= *at
        {
            f(g);
            then = None;
        }
        g.players[k].input.hb = hb;
        g.step();
        let Some(now) = feet(g, k) else { break };
        moved = moved.max((now - from).with_y(0.0).length());
        rose = rose.max(now.y - from.y);
    }
    Still {
        up,
        moved,
        rose,
        speed: g.players[k].went.with_y(0.0).length(),
    }
}

/// A 5 m fall onto the far floor (D-175's roll), going `drift` m/s across it.
fn fall(drift: f32) -> Game {
    let (mut g, land) = crate::tests::falls::set_up(crate::tests::falls::Onto::Floor);
    let cid = g.players[0].character.expect("standing");
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(land + Vec3::Y * 5.0))
        .unwrap();
    g.players[0].vel = Vec3::new(drift, 0.0, 0.0);
    g.players[0].flying = true;
    g
}

/// A spider's knock (`Game::knock_down`, what its foot does to someone standing, D-209) at `push`
/// m/s along the ground, the player 0.4 m off a parked sedan's driver's side (`car`) or on the open
/// floor; Space held as `hb` from before the knock.
fn knocked(car: bool, push: f32, hb: bool) -> Game {
    let mut g = far_game();
    if car {
        crate::tests::spiders3::car_at(&mut g, "sedan", AT + Vec3::new(0.0, 0.6, 0.0), 0.0);
    }
    for _ in 0..30 {
        g.step();
    }
    let cid = g.players[0].character.expect("standing");
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(AT + Vec3::new(1.35, 0.05, 0.0)))
        .unwrap();
    g.players[0].vel = Vec3::ZERO;
    for _ in 0..20 {
        g.step();
    }
    g.players[0].input.hb = hb;
    g.knock_down(0, Vec3::new(-push, 0.0, 0.3 * push));
    g
}

/// D-193's addition: knocked down and up again, pressing nothing, they stand where they got up: their
/// feet go less than 3 cm in the 3 s after, whether it was a fall (straight down or going 6 m/s) or a
/// spider's knock (on the open floor, or beside a car whose side the knock throws them at).
#[test]
fn a_player_who_gets_up_with_no_input_stands_still() {
    const BAR: f32 = 0.03;
    let cases: Vec<(&str, Game)> = vec![
        ("a 5 m fall", fall(0.0)),
        ("a 5 m fall going 6 m/s", fall(6.0)),
        ("a spider's knock, 3 m/s", knocked(false, 3.0, false)),
        (
            "a spider's knock beside a sedan, 3 m/s",
            knocked(true, 3.0, false),
        ),
    ];
    for (what, mut g) in cases {
        let s = watch(&mut g, 0, 3.0, false, None);
        println!(
            "GETUP {what}: up {:?} s after, moved {:.3} m in 3 s, rose {:.3} m, {:.2} m/s at the end",
            s.up, s.moved, s.rose, s.speed
        );
        assert!(s.up.is_some(), "{what}: on their feet again");
        assert!(s.moved < BAR, "{what}: moved {:.3} m", s.moved);
    }
}

/// D-193's addition: Space (the hand brake) held from before they were knocked down until after they
/// are up is not a hop: they stay on the ground, and a 40 kg crate flung into them 0.5 s after they
/// are up shoves them, but they come to a stop on the ground's friction (a held hop skips it, and
/// carried them off at what the shove gave them). Let go and pressed again, it hops as ever.
#[test]
fn space_held_through_a_get_up_does_not_hop_them_away() {
    let fling = |g: &mut Game| {
        let at = feet(g, 0).expect("on foot");
        let b = crate::tests::spidermoves::crate_at(
            g,
            at + Vec3::new(-1.2, 0.7, 0.0),
            Vec3::new(0.25, 0.25, 0.25),
            40.0,
        );
        if let Ok(mut b) = g.world.body_mut(b) {
            let _ = b.set_linear_velocity(oxijolt::Vec3::new(7.0, 1.0, 0.0));
        }
    };
    let mut g = knocked(false, 3.0, true);
    let s = watch(&mut g, 0, 3.0, true, Some((0.5, Box::new(fling))));
    println!(
        "GETUP Space held, a crate flung at 0.5 s: up {:?} s after, moved {:.3} m in 3 s, rose {:.3} m, {:.2} m/s at the end",
        s.up, s.moved, s.rose, s.speed
    );
    assert!(s.up.is_some(), "on their feet again");
    assert!(s.speed < 0.05, "stopped: {:.2} m/s at the end", s.speed);
    // (let go and held again: a hop)
    g.players[0].input.hb = false;
    g.step();
    let from = feet(&g, 0).expect("on foot").y;
    let mut rose = 0.0f32;
    for _ in 0..30 {
        g.players[0].input.hb = true;
        g.step();
        rose = rose.max(feet(&g, 0).expect("on foot").y - from);
    }
    println!("GETUP Space pressed again: rose {rose:.2} m");
    assert!(rose > 0.3, "pressed again, it hops: {rose:.2} m");
}

/// D-193's addition: the hand brake (Space) held at the wheel as they get out by Q along the path out
/// is not a hop once they stand: they stay on the ground; let go and pressed again, it hops.
#[test]
fn space_held_getting_out_of_a_seat_does_not_hop_them() {
    let mut g = far_game();
    let slot = crate::tests::spiders3::car_at(&mut g, "sedan", AT + Vec3::new(0.0, 0.6, 0.0), 0.0);
    for _ in 0..30 {
        g.step();
    }
    g.enter_running(0, slot).expect("in the car");
    for _ in 0..30 {
        g.players[0].input.hb = true;
        g.step();
    }
    g.players[0].input.quits += 1;
    g.step();
    g.settle_transits();
    assert!(g.players[0].mode == Mode::Walk, "out on foot");
    let from = feet(&g, 0).expect("on foot");
    let (mut rose, mut moved) = (0.0f32, 0.0f32);
    for _ in 0..60 {
        g.players[0].input.hb = true;
        g.step();
        let now = feet(&g, 0).expect("on foot");
        rose = rose.max(now.y - from.y);
        moved = moved.max((now - from).with_y(0.0).length());
    }
    g.players[0].input.hb = false;
    g.step();
    let base = feet(&g, 0).expect("on foot").y;
    let mut hop = 0.0f32;
    for _ in 0..30 {
        g.players[0].input.hb = true;
        g.step();
        hop = hop.max(feet(&g, 0).expect("on foot").y - base);
    }
    println!(
        "GETUP out of the sedan with Space held: rose {rose:.3} m, moved {moved:.3} m in 1 s; pressed again, rose {hop:.2} m"
    );
    assert!(rose < 0.02, "no hop while held from the seat: {rose:.3} m");
    assert!(hop > 0.3, "pressed again, it hops: {hop:.2} m");
}
