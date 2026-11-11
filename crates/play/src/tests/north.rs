//! The north district (D-140): players start by the fountain before the hospital with four
//! vehicles beside them, the factory's doors open on E and hold a zombie out shut, and the
//! 18-wheeler drives up the east street under the highway's bridge into the pits.
//!
//!     cargo test -p play --release north:: -- --test-threads=3

use super::pits::{drive_marks, put};
use super::*;
use crate::usable::Use;

/// A game stepped once (the track and the factory's doors are made at the first step), with a
/// named player.
fn game() -> (Game, u32) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let id = crate::laps::tests::joined(&mut g, "Ann");
    g.step();
    (g, id)
}

/// The owner: "let's move one jeep, one bike, one ebike, one sedan next to a spawn point thats
/// next to a fountain near the front of the hospital". Who joins stands beside the fountain, in
/// front of the hospital's doors across its forecourt; a jeep, a motorbike, a sedan and an e-bike
/// in its rack stand within 12 m, parked and still, and nothing else is in their places.
#[test]
fn players_start_by_the_fountain_with_four_to_ride() {
    let (mut g, id) = game();
    for _ in 0..120 {
        g.step();
    }
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let start = Vec3::from(g.city.start);
    let feet = Vec3::from(
        g.world
            .character(g.players[k].character.unwrap())
            .unwrap()
            .position(),
    );
    let h = g.city.hospital.clone().unwrap();
    let doors = Vec3::from(h.doors);
    let fountain = Vec3::new(city::FOUNTAIN[0], 0.0, city::FOUNTAIN[1]);
    println!(
        "START: joined at ({:.1}, {:.2}, {:.1}); the start ({:.1}, {:.1}), the fountain {:.1} m off, the hospital's doors {:.1} m",
        feet.x,
        feet.y,
        feet.z,
        start.x,
        start.z,
        feet.with_y(0.0).distance(fountain),
        feet.with_y(0.0).distance(doors.with_y(0.0))
    );
    assert!(feet.with_y(0.0).distance(start.with_y(0.0)) < 3.0);
    assert!(feet.with_y(0.0).distance(fountain) < 10.0);
    assert!(feet.with_y(0.0).distance(doors.with_y(0.0)) < 40.0 && doors.x > feet.x);
    let mut found = Vec::new();
    for model in ["jeep", "motorbike", "sedan", "ebike"] {
        let near = g
            .vehs
            .iter()
            .filter(|v| v.model == model)
            .filter_map(|v| pose(&g.world, v.built.chassis).map(|(p, _)| (p, v.built.chassis)))
            .map(|(p, b)| (p.with_y(0.0).distance(start.with_y(0.0)), p, b))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let (d, p, b) = near.unwrap_or_else(|| panic!("no {model}"));
        let vel = Vec3::from(g.world.body(b).unwrap().linear_velocity()).length();
        println!(
            "START: the nearest {model} at ({:.1}, {:.2}, {:.1}), {d:.1} m from the start, {vel:.3} m/s",
            p.x, p.y, p.z
        );
        assert!(d < 12.0 && vel < 0.05, "{model}");
        found.push(p);
    }
    for (i, a) in found.iter().enumerate() {
        for b in &found[i + 1..] {
            assert!(
                a.with_y(0.0).distance(b.with_y(0.0)) > 2.0,
                "two in one place"
            );
        }
    }
}

/// The factory's doors hold for the building (D-124's eleventh answer, D-140): E looking at a
/// door's leaf opens it and E again shuts it, latched; a zombie set down outside a shut door, the
/// player inside, does not get in, and through the same door open it does.
#[test]
fn the_factorys_doors_open_on_e_and_hold_a_zombie_out() {
    let (mut g, id) = game();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let i = g
        .gates
        .iter()
        .position(|d| d.name == "factory's north-west")
        .expect("the factory's door");
    let (mid, out) = (g.gates[i].mid, g.gates[i].out);
    let along = Vec3::new(out.z, 0.0, -out.x);
    // E from outside, looking at a leaf a metre up
    put(
        &mut g,
        k,
        mid.x + out.x * 1.5 + along.x * 1.5,
        mid.z + out.z * 1.5 + along.z * 1.5,
    );
    for _ in 0..10 {
        g.step();
    }
    g.look_at(k, mid + out * 0.4 + along * 1.5 + Vec3::Y * 1.1);
    g.step();
    let u = g.usable(k);
    assert!(
        matches!(u, Some(Use::Gate(j, _)) if j == i),
        "E would use {u:?}"
    );
    g.players[k].input.act += 1;
    let mut opened = None;
    for t in 0..360 {
        g.step();
        if opened.is_none() && (0..2).all(|l| g.gate_angle(i, l).unwrap() > 85.0) {
            opened = Some(t as f32 * DT);
        }
    }
    g.set_gate(i, false);
    let mut latched = None;
    for t in 0..360 {
        g.step();
        if latched.is_none() && g.gates[i].leaves.iter().all(|l| l.latched) {
            latched = Some(t as f32 * DT);
        }
    }
    println!(
        "FACTORY DOOR: open past 85 degrees at {opened:?} s, shut and latched at {latched:?} s"
    );
    assert!(opened.is_some() && latched.is_some());
    // a zombie at it, shut and open
    let through = |open: bool| -> Option<f32> {
        let (mut g, id) = game();
        let k = g.players.iter().position(|q| q.id == id).unwrap();
        super::smart::clear(&mut g);
        if open {
            g.set_gate(i, true);
            for _ in 0..240 {
                g.step();
            }
        }
        let inside = mid - out * 12.0;
        put(&mut g, k, inside.x, inside.z);
        g.spawn_zombie(mid + out * 8.0, (-out.x).atan2(-out.z))
            .expect("a zombie");
        let z = g.zombies.len() - 1;
        for t in 0..(30.0 / DT) as usize {
            g.step();
            put(&mut g, k, inside.x, inside.z);
            if (super::smart::pelvis(&g, z) - mid).dot(out) < -2.0 {
                return Some(t as f32 * DT);
            }
        }
        None
    };
    let (shut, open) = (through(false), through(true));
    println!(
        "FACTORY DOOR ZOMBIE: in through the shut door {shut:?}; through the open one {open:?}"
    );
    assert!(shut.is_none(), "in through a shut door");
    assert!(open.is_some(), "not in through the open door");
}

/// The owner: "turn the north part of the highway into a bridge so that you can access the bldgs
/// under the highway"; the brief, high enough for the 18-wheeler. The tractor and its trailer,
/// set down on the east street in the north district, driven north at 20 km/h under the bridge's
/// deck into the pit lane: there, nothing struck, still coupled, the deck over the street higher
/// than the rig.
#[test]
fn the_18_wheeler_drives_under_the_bridge_into_the_pits() {
    let (mut g, id) = game();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let h0 = g.city.half + city::HW_VERGE;
    let x = g.city.streets[2] + 3.6;
    let z0 = h0 - 60.0;
    let y = g.floor_at(x, z0, 3.0);
    let (t, r) = g.spawn_rig(Vec3::new(x, y, z0), 0.0).expect("a rig");
    g.enter_running(k, t).expect("in the tractor");
    for _ in 0..60 {
        g.step();
    }
    let p = g.city.pits.clone().unwrap();
    let lane = (p.boxes[0][3] + h0 + city::TRACK_IN - 2.6) / 2.0;
    let marks = [Vec3::new(x, 0.0, z0), Vec3::new(x, 0.0, lane)];
    let d = drive_marks(&mut g, k, t, &marks, 20.0, 60.0);
    // how high the rig's bodies reach, and the deck's underside over the street
    let top = [t, r]
        .iter()
        .flat_map(|&s| {
            std::iter::once(g.vehs[s].built.chassis)
                .chain(g.vehs[s].built.panels.iter().map(|q| q.body))
                .collect::<Vec<_>>()
        })
        .filter_map(|b| g.world.body_bounds(b).map(|(_, hi)| hi.y as f32))
        .fold(f32::MIN, f32::max);
    let under = city::bridge_lift(Vec3::new(x, 0.0, h0 + 1.0)) - city::BRIDGE_DECK;
    let (tp, _) = pose(&g.world, g.vehs[t].built.chassis).unwrap();
    let hitched = g
        .hitch_of(t)
        .is_some_and(|h| h.trailer == r && h.joint.is_some());
    println!(
        "UNDER THE BRIDGE, THE 18-WHEELER: {d:?}; the tractor at ({:.1}, {:.1}); the rig {top:.2} m high, the deck's underside {under:.2} m up; coupled {hitched}",
        tp.x, tp.z
    );
    assert!(d.reached && d.crashes == 0, "{d:?}");
    assert!(hitched && top < under - 0.5);
}
