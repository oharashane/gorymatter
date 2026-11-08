//! The car dealership on the outskirts (D-128): what is made there at the first step, its pylon
//! and flags going down to a car, and the lot's cars in their bays there.

use super::*;
use crate::city::Thing;

/// A sedan sent at 50 km/h at held thing `i` along level, clear ground from 6 m off (the first
/// way of sixteen round it with nothing but the thing in a car's width): whether its hold gave,
/// how near the car came, and the way it came; none when no way was clear.
fn at_a_thing(g: &mut Game, i: usize, slot: usize) -> Option<(bool, f32, Vec3)> {
    let body = g.things[i].body;
    let base = g.things[i].feet.first().copied()?;
    let way = (0..16)
        .map(|k| k as f32 * std::f32::consts::TAU / 16.0)
        .find_map(|a| {
            let out = Vec3::new(a.sin(), 0.0, a.cos());
            let from = base.with_y(0.0) + out * 6.0;
            let floor = g.floor_at(from.x, from.z, 2.5);
            let level = (1..6).all(|m| {
                let p = base + out * m as f32;
                (g.floor_at(p.x, p.z, 2.5) - floor).abs() < 0.1
            });
            if !level {
                return None;
            }
            let side = Vec3::new(out.z, 0.0, -out.x);
            let clear = [-1.0f32, 0.0, 1.0].iter().all(|&k| {
                [0.4f32, 1.2].iter().all(|&up| {
                    let eye = (from + side * k).with_y(floor + up);
                    let to = -out * 6.0;
                    let ray = oxijolt::RayCast::new(v3(eye), to.into());
                    match g.world.cast_ray(&ray, &QueryFilter::new()) {
                        Ok(Some(hit)) => hit.body == body,
                        _ => true,
                    }
                })
            });
            clear.then_some((out, floor))
        })?;
    let (out, floor) = way;
    let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    let dir = -out;
    let start = (base + out * 6.0).with_y(floor + 0.02);
    g.spawn_vehicle(
        model,
        file,
        group,
        start,
        dir.x.atan2(dir.z).to_degrees(),
        false,
        None,
    )
    .unwrap();
    for _ in 0..10 {
        g.step();
    }
    let v = &g.vehs[slot];
    let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
        .chain(v.built.panels.iter().map(|p| p.body))
        .collect();
    for b in bodies {
        if let Ok(mut b) = g.world.body_mut(b) {
            b.activate();
            let _ = b.set_linear_velocity((dir * 50.0 / 3.6).into());
        }
    }
    let mut nearest = f32::MAX;
    for _ in 0..120 {
        g.step();
        if let Some((c, _)) = pose(&g.world, g.vehs[slot].built.chassis) {
            nearest = nearest.min((c - base).with_y(0.0).length());
        }
    }
    Some((g.things[i].weld.is_none(), nearest, out))
}

#[test]
fn the_dealerships_pylon_and_flags_go_down_to_a_car() {
    // the pylon and the flags are things a car knocks down (D-128, D-102): made at the first
    // step, held at their feet, each given way to a sedan at 50 km/h
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    let before = g.things.len();
    g.step();
    let ours: Vec<usize> = (0..g.things.len())
        .filter(|&i| matches!(g.things[i].kind, Thing::Flag | Thing::Pylon))
        .collect();
    let held = ours.iter().filter(|&&i| g.things[i].weld.is_some()).count();
    let pylons = ours
        .iter()
        .filter(|&&i| g.things[i].kind == Thing::Pylon)
        .count();
    println!(
        "DEALER THINGS: {} things before the first step, {} after; {} the dealership's ({pylons} pylon), {held} held",
        before,
        g.things.len(),
        ours.len()
    );
    assert!(
        ours.iter().all(|&i| i >= before),
        "made before the first step"
    );
    assert_eq!(held, ours.len());
    assert_eq!(pylons, 1);
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "sedan")
        .expect("a sedan");
    let (mut tried, mut down) = (0, 0);
    for &i in &ours {
        let kind = g.things[i].kind;
        let Some((gave, nearest, out)) = at_a_thing(&mut g, i, slot) else {
            continue;
        };
        tried += 1;
        down += usize::from(gave);
        println!(
            "DEALER THINGS: a sedan at 50 km/h into the {} from ({:.2}, {:.2}): gave {gave}, the car's middle {nearest:.2} m from its foot at its nearest",
            kind.name(),
            out.x,
            out.z
        );
    }
    assert!(tried >= ours.len() - 1, "{tried} of {} tried", ours.len());
    assert_eq!(down, tried, "{down} of {tried} went down");
}
