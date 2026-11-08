//! The race track's pits (D-136): a worn car stopped in a pit box made new, the garage's
//! terminal building a track car and an 18-wheeler (never a helicopter), and a walker over the
//! footbridge from inside the track into the pits.
//!
//!     cargo test -p play --release pits:: -- --test-threads=3

use super::*;
use crate::shop::{Order, PIT_MODELS};

/// A game stepped once (the track and its pits made), with a named player.
fn game() -> (Game, u32) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let id = crate::laps::tests::joined(&mut g, "Ann");
    g.step();
    (g, id)
}

/// Player `k` on foot at `at` (x, z), on what is there.
fn put(g: &mut Game, k: usize, x: f32, z: f32) {
    let y = g.floor_at(x, z, 8.0) + 0.05;
    let cid = g.players[k].character.unwrap();
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(Vec3::new(x, y, z)))
        .unwrap();
    g.players[k].vel = Vec3::ZERO;
}

/// A sedan as the game tunes it set down at (x, z) facing `heading` degrees: its slot.
fn sedan_at(g: &mut Game, x: f32, z: f32, heading: f32) -> usize {
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "sedan")
        .expect("a sedan");
    let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    let y = g.floor_at(x, z, 3.0);
    g.spawn_vehicle(model, file, group, Vec3::new(x, y, z), heading, false, None)
        .unwrap()
}

/// A worn sedan (a round in its nose) stopped in a pit box is made new, as in the auto shop's
/// repair bay; one that is not worn is left alone.
#[test]
fn a_worn_car_stopped_in_a_pit_box_is_made_new() {
    let (mut g, _) = game();
    let b = g.city.pits.as_ref().unwrap().boxes[1];
    let slot = sedan_at(&mut g, (b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0, 0.0);
    g.vehs[slot].shots = 1;
    assert!(g.worn(slot));
    let n = g.events.len();
    let mut made_new = None;
    for t in 0..600 {
        g.step();
        if g.events[n..].iter().any(|e| e["k"] == "repaired") {
            made_new = Some(t);
            break;
        }
    }
    println!(
        "PIT BOX: a worn sedan in the middle box made new after {made_new:?} ticks; worn after: {}",
        g.worn(slot)
    );
    assert!(made_new.is_some(), "not made new in 10 s");
    assert!(!g.worn(slot), "still worn");
    // whole, it is left alone
    let n = g.events.len();
    for _ in 0..300 {
        g.step();
    }
    assert!(!g.events[n..].iter().any(|e| e["k"] == "repaired"));
}

/// The garage's terminal: walked up to, it builds a track car on the pad facing down the pit lane;
/// it never builds a helicopter; away from it, nothing.
#[test]
fn the_pit_garage_builds_a_track_car_and_never_a_helicopter() {
    assert!(PIT_MODELS.iter().all(|(m, _)| *m != crate::heli::MODEL));
    assert!(
        ["trackcar", "rally", "semi"]
            .iter()
            .all(|m| PIT_MODELS.iter().any(|(p, _)| p == m))
    );
    let (mut g, id) = game();
    let p = g.city.pits.clone().unwrap();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let order = |model: &str| Order {
        order: "build".into(),
        model: Some(model.into()),
        paint: None,
    };
    let count = |g: &Game, m: &str| g.vehs.iter().filter(|v| v.model == m).count();
    // away from it: nothing
    let before = count(&g, "trackcar");
    g.order(id, order("trackcar"));
    assert_eq!(count(&g, "trackcar"), before);
    put(&mut g, k, p.kiosk[0], p.kiosk[2] - 1.0);
    g.order(id, order(crate::heli::MODEL));
    assert_eq!(count(&g, crate::heli::MODEL), 1, "the pad's helicopter");
    g.order(id, order("trackcar"));
    assert_eq!(count(&g, "trackcar"), before + 1);
    let slot = g.vehs.iter().rposition(|v| v.model == "trackcar").unwrap();
    for _ in 0..30 {
        g.step();
    }
    let (at, rot) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let way = rot * Vec3::Z;
    println!(
        "PIT GARAGE: the track car at ({:.1}, {:.1}), the pad ({:.1}, {:.1}), facing ({:.2}, {:.2})",
        at.x, at.z, p.pad[0], p.pad[2], way.x, way.z
    );
    assert!((at - Vec3::from(p.pad)).with_y(0.0).length() < 1.5);
    assert!(way.x < -0.99, "facing down the pit lane");
}

/// The 18-wheeler from the garage's terminal: its tractor on the pad facing down the pit lane,
/// its trailer coupled behind; asked again, the same two made again, still one rig.
#[test]
fn the_pit_garage_builds_an_18_wheeler() {
    let (mut g, id) = game();
    let p = g.city.pits.clone().unwrap();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    put(&mut g, k, p.kiosk[0], p.kiosk[2] - 1.0);
    let order = Order {
        order: "build".into(),
        model: Some("semi".into()),
        paint: None,
    };
    let semis = |g: &Game| g.vehs.iter().filter(|v| v.model == "semi").count();
    let before = semis(&g);
    g.order(id, order.clone());
    assert_eq!(semis(&g), before + 1);
    let (t, r) = g.pit_rig.expect("the rig");
    assert_eq!((g.vehs[t].model, g.vehs[r].model), ("semi", "trailer"));
    assert!(g.hitch_of(t).is_some_and(|h| h.trailer == r));
    for _ in 0..60 {
        g.step();
    }
    let (tp, _) = pose(&g.world, g.vehs[t].built.chassis).unwrap();
    let (rp, _) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
    println!(
        "PIT RIG: the tractor at ({:.1}, {:.1}), the trailer's middle at ({:.1}, {:.1})",
        tp.x, tp.z, rp.x, rp.z
    );
    assert!((tp - Vec3::from(p.pad)).with_y(0.0).length() < 2.0);
    assert!(rp.x > tp.x + 5.0, "the trailer behind it");
    g.order(id, order);
    assert_eq!(semis(&g), before + 1, "a second rig");
    assert_eq!(g.pit_rig, Some((t, r)));
}

/// A player walks from the grass inside the north straight up the footbridge's stair, over the
/// track on its deck and down into the pits.
#[test]
fn a_walker_crosses_the_footbridge_into_the_pits() {
    let (mut g, id) = game();
    let p = g.city.pits.clone().unwrap();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let (x0, x1) = (p.bridge[0], p.bridge[2]);
    let xm = (x0 + x1) / 2.0;
    let zl = p.bridge[1] - 1.5;
    // the foot of the inner stair, east of the landing on the grass
    put(&mut g, k, x1 + 11.0, zl);
    let marks = [
        Vec3::new(x1 - 0.6, 0.0, zl),
        Vec3::new(xm, 0.0, zl),
        Vec3::new(xm, 0.0, p.bridge[3] + 1.5),
        Vec3::new(xm, 0.0, p.bridge[3] + 14.0),
    ];
    let feet = |g: &Game| {
        let cid = g.players[k].character.unwrap();
        Vec3::from(g.world.character(cid).unwrap().position())
    };
    let (mut m, mut highest, mut over) = (0, f32::MIN, None);
    for _ in 0..(30.0 / DT) as usize {
        let at = feet(&g);
        highest = highest.max(at.y);
        let track = g.city.half + city::HW_VERGE + city::TRACK_IN + city::TRACK_WIDTH / 2.0;
        if (at.z - track).abs() < 1.0 && over.is_none() {
            over = Some(at.y);
        }
        let to = marks[m] - at.with_y(0.0);
        if to.length() < 0.6 {
            m += 1;
            if m == marks.len() {
                break;
            }
            continue;
        }
        let input = &mut g.players[k].input;
        input.yaw = (-to.x).atan2(-to.z);
        input.f = 1.0;
        g.step();
    }
    let end = feet(&g);
    println!(
        "FOOTBRIDGE: {m} of {} marks; over the track's middle at {over:?} m up, {highest:.2} at the highest; ended at ({:.1}, {:.2}, {:.1})",
        marks.len(),
        end.x,
        end.y,
        end.z
    );
    assert_eq!(m, marks.len(), "never got there");
    assert!(
        over.is_some_and(|y| y > 5.0),
        "not over the track on the deck"
    );
    assert!(end.y < 0.5 && end.z > p.bridge[3]);
}
