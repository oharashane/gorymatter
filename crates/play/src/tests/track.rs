//! The race track round the highway (D-129): made at the first step, the world's edge out past
//! it, its surfaces where the city says, its gates opened and shut with E, a shut gate against a
//! car slow and fast, a zombie through an open gate, and nothing leaving the world past it.
//!
//!     cargo test -p play --release track:: -- --test-threads=3
//!     cargo test -p play --release gate_rammed -- --ignored --nocapture

use super::*;
use crate::usable::Use;

/// A game with one player, stepped once (the track is made at the first step).
fn game() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.step();
    g
}

/// The height of what is under (x, z) from `from` down, or none (the ground below 0 too).
fn surface(g: &Game, x: f32, z: f32, from: f32) -> Option<f32> {
    let ray = oxijolt::RayCast::new(
        RVec3::new(x, from, z),
        oxijolt::Vec3::new(0.0, -(from + 5.0), 0.0),
    );
    let layers = [oxijolt::ObjectLayer::NON_MOVING];
    g.world
        .cast_ray(&ray, &QueryFilter::new().object_layers(&layers))
        .ok()
        .flatten()
        .map(|h| from - (from + 5.0) * h.fraction)
}

/// Whether a level ray from `a` to `b` meets anything static.
fn blocked(g: &Game, a: Vec3, b: Vec3) -> bool {
    let ray = oxijolt::RayCast::new(v3(a), (b - a).into());
    let layers = [oxijolt::ObjectLayer::NON_MOVING];
    g.world
        .cast_ray(&ray, &QueryFilter::new().object_layers(&layers))
        .ok()
        .flatten()
        .is_some()
}

/// The track's numbers from the highway's inner edge, and that edge's distance from the middle.
fn h0(g: &Game) -> f32 {
    g.city.half + city::HW_VERGE
}

#[test]
fn the_track_is_made_at_the_first_step_and_the_edge_moves_out() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    let before = g.world.body_count();
    let h0 = h0(&g);
    // before the first step: the highway as it stood, its fence over its sound wall, no gates
    let over_wall = |g: &Game, z: f32| {
        blocked(
            g,
            Vec3::new(h0 + 22.0, 20.0, z),
            Vec3::new(h0 + 28.0, 20.0, z),
        )
    };
    assert!(over_wall(&g, -60.0), "the fence over the sound wall before");
    assert!(g.gates.is_empty() && !g.uncut_bodies.is_empty());
    g.step();
    let after = g.world.body_count();
    // (the track's three, the fence's three under the bridge, D-140's addition, and the factory's
    // doors, hung as gates are, D-140)
    // (and the junk yard's two, D-147)
    let doors = g.city.outskirts.as_ref().map_or(0, |o| o.gates.len());
    assert_eq!(g.gates.len(), 6 + doors + g.junk.gates.len());
    assert!(g.uncut_bodies.is_empty());
    // the fence over the sound wall gone, the one over the closing wall there
    assert!(!over_wall(&g, -60.0), "the fence over the sound wall after");
    let edge = h0 + city::EDGE_IN;
    assert!(
        blocked(
            &g,
            Vec3::new(edge - 3.0, 20.0, -60.0),
            Vec3::new(edge + 3.0, 20.0, -60.0)
        ),
        "the fence over the closing wall"
    );
    // through each gate's opening a level ray at a metre up meets its leaves (shut), and beside
    // the opening the sound wall (the fence under the bridge for its three)
    for gt in &g.city.track.as_ref().unwrap().gates {
        let (n, t) = (gt.out, gt.along);
        let through = |s: f32| {
            blocked(
                &g,
                gt.mid + t * s - n * 3.0 + Vec3::Y,
                gt.mid + t * s + n * 3.0 + Vec3::Y,
            )
        };
        assert!(!through(0.0), "{}: the opening is static-free", gt.name);
        // (2 m past the opening's side: the fence's gates are wider than the wall's)
        let beside = gt.wide / 2.0 + 2.0;
        assert!(
            through(beside) && through(-beside),
            "{}: the wall beside it",
            gt.name
        );
    }
    // the surfaces where the city puts them: the track on a straight and round a corner, the
    // gravel on the shelf beyond it, a kerb's top, the grass
    let d = std::f32::consts::FRAC_1_SQRT_2;
    let corner = |r: f32| {
        let c = city::HW_CORNER;
        Vec3::new(c, 0.0, c) + Vec3::new(d, 0.0, d) * (h0 - c + r)
    };
    let mid = corner(city::TRACK_IN + city::TRACK_WIDTH / 2.0);
    let gravel = corner(city::TRACK_OUT + 5.0);
    let kerb = corner(city::TRACK_IN - 0.6);
    let grass = corner(city::TRACK_IN - 6.0);
    let read = |p: Vec3| surface(&g, p.x, p.z, 10.0).unwrap_or(f32::NAN);
    let rows = [
        (
            "the track mid-straight",
            Vec3::new(h0 + 45.0, 0.0, 0.0),
            0.0,
        ),
        ("the track round a corner", mid, g.city.track_y(mid)),
        (
            "the gravel round a corner",
            gravel,
            g.city.track_y(gravel) + 0.03,
        ),
        ("a kerb's top", kerb, 0.05),
        ("the grass round a corner", grass, 0.03),
        (
            "the grass mid-straight",
            Vec3::new(h0 + 30.0, 0.0, -60.0),
            0.03,
        ),
    ];
    for (what, p, want) in rows {
        let got = read(p);
        println!(
            "TRACK SURFACE {what} at ({:.1}, {:.1}): {got:.3} m (wants {want:.3})",
            p.x, p.z
        );
        assert!((got - want).abs() < 0.02, "{what}: {got} against {want}");
    }
    // the ground out past the closing wall
    assert!(surface(&g, edge + 20.0, 0.0, 5.0).is_some_and(|y| y.abs() < 0.01));
    println!(
        "TRACK MADE: {before} bodies before the first step, {after} after; the gates {:?}",
        g.gates.iter().map(|g| g.name).collect::<Vec<_>>()
    );
}

/// Player 0 stood on the highway's side of gate `i`, `back` m from its leaves, looking at its
/// middle a metre up (`side` along the gate from it).
fn at_the_gate(g: &mut Game, i: usize, back: f32, side: f32) {
    let (mid, out) = (g.gates[i].mid, g.gates[i].out);
    let along = g.city.track.as_ref().unwrap().gates[i].along;
    super::smart::put(g, mid - out * back + along * side);
    for _ in 0..10 {
        g.step();
    }
    g.look_at(0, mid + out * 0.4 + along * side + Vec3::Y * 1.1);
    g.step();
}

#[test]
fn e_opens_and_shuts_a_gate() {
    let mut g = game();
    let i = g.gates.iter().position(|g| g.name == "east").unwrap();
    at_the_gate(&mut g, i, 1.2, 1.5);
    let u = g.usable(0);
    assert!(
        matches!(u, Some(Use::Gate(j, _)) if j == i),
        "E would use {u:?}"
    );
    let shut = [g.gate_angle(i, 0).unwrap(), g.gate_angle(i, 1).unwrap()];
    g.players[0].input.act += 1;
    let mut opened = None;
    for t in 0..240 {
        g.step();
        let a = [g.gate_angle(i, 0).unwrap(), g.gate_angle(i, 1).unwrap()];
        if opened.is_none() && a.iter().all(|&x| x > 85.0) {
            opened = Some(t as f32 * DT);
        }
    }
    let open = [g.gate_angle(i, 0).unwrap(), g.gate_angle(i, 1).unwrap()];
    // the leaves swing out toward the track: each one's free end beyond the wall's line
    let out = g.gates[i].out;
    let ends_out = g.gates[i]
        .leaves
        .iter()
        .all(|l| pose(&g.world, l.body).is_some_and(|(p, _)| (p - g.gates[i].mid).dot(out) > 1.5));
    println!(
        "GATE E: shut at {shut:?} degrees, open at {open:?} after 4 s (both past 85 at {opened:?} s); the leaves out toward the track {ends_out}"
    );
    assert!(opened.is_some() && ends_out);
    assert!(g.gates[i].leaves.iter().all(|l| !l.latched));
    // E again, stood in the opening beside one open leaf and looking at it: shut, and latched
    let (mid, along) = (
        g.gates[i].mid,
        g.city.track.as_ref().unwrap().gates[i].along,
    );
    super::smart::put(&mut g, mid + out * 2.5 - along * 3.5);
    for _ in 0..10 {
        g.step();
    }
    let leaf = pose(&g.world, g.gates[i].leaves[0].body).unwrap().0;
    g.look_at(0, leaf.with_y(leaf.y + 0.1));
    g.step();
    assert!(
        matches!(g.usable(0), Some(Use::Gate(j, _)) if j == i),
        "E at the open leaf"
    );
    g.players[0].input.act += 1;
    let mut latched = None;
    for t in 0..300 {
        g.step();
        if latched.is_none() && g.gates[i].leaves.iter().all(|l| l.latched) {
            latched = Some(t as f32 * DT);
        }
    }
    let again = [g.gate_angle(i, 0).unwrap(), g.gate_angle(i, 1).unwrap()];
    println!("GATE E: shut again at {again:?} degrees, both latched at {latched:?} s");
    assert!(latched.is_some() && again.iter().all(|a| a.abs() < 1.0));
}

/// What a sedan did at gate `i` (shut): sent from `back` m before it on the highway's side,
/// square on at its middle, at `kmh`, coasting (`gas` none) or driven toward `gas` km/h by
/// player 0 with the gas held; after `secs`, whether its middle got past the gate's line, the
/// most its latches and hinges carried (kN·m, kN), and each leaf: latched, given, torn off.
struct Ram {
    past: bool,
    latch_kn_m: f32,
    hinge_kn: f32,
    leaves: [(bool, bool, bool); 2],
}

fn ram(i: usize, back: f32, kmh: f32, gas: Option<f32>, secs: f32) -> Ram {
    let mut g = game();
    let (mid, out) = (g.gates[i].mid, g.gates[i].out);
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "sedan")
        .expect("a sedan");
    let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    let at = (mid - out * back).with_y(0.05);
    g.spawn_vehicle(
        model,
        file,
        group,
        at,
        out.x.atan2(out.z).to_degrees(),
        false,
        None,
    )
    .unwrap();
    for _ in 0..20 {
        g.step();
    }
    if gas.is_some() {
        g.enter_running(0, slot).expect("in it");
        for _ in 0..10 {
            g.step();
        }
    }
    let bodies: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
        .chain(g.vehs[slot].built.panels.iter().map(|p| p.body))
        .collect();
    for &b in &bodies {
        if let Ok(mut b) = g.world.body_mut(b) {
            b.activate();
            let _ = b.set_linear_velocity((out * kmh / 3.6).into());
        }
    }
    let mut past = false;
    for _ in 0..(secs / DT) as usize {
        match gas {
            Some(k) => super::busroll::drive(&mut g, slot, k, 0.0),
            None => g.step(),
        }
        if let Some((p, _)) = pose(&g.world, g.vehs[slot].built.chassis) {
            past |= (p - mid).dot(out) > 0.5;
        }
    }
    let ls = &g.gates[i].leaves;
    Ram {
        past,
        latch_kn_m: ls.iter().map(|l| l.peak.0).fold(0.0, f32::max) / 1000.0,
        hinge_kn: ls.iter().map(|l| l.peak.1).fold(0.0, f32::max) / 1000.0,
        leaves: [0, 1].map(|k| (ls[k].latched, ls[k].given, ls[k].hinge.is_none())),
    }
}

#[test]
fn a_shut_gate_holds_a_car_at_low_speed() {
    // a sedan driven into the shut west gate (the north one gone, D-140) at 10 km/h, its gas held down for 6 s
    let r = ram(1, 8.0, 10.0, Some(10.0), 6.0);
    println!(
        "GATE HOLDS: a sedan driven in at 10 km/h, the gas held 6 s: past the gate {}; the most a latch held {:.1} kN·m, a hinge {:.1} kN; the leaves (latched, given, torn) {:?}",
        r.past, r.latch_kn_m, r.hinge_kn, r.leaves
    );
    assert!(!r.past, "through the gate");
    assert!(
        r.leaves
            .iter()
            .all(|&(latched, given, torn)| latched && !given && !torn)
    );
}

#[test]
#[ignore = "a measure: cargo test gate_rammed -- --ignored --nocapture"]
fn gate_rammed() {
    // a sedan driven at the shut west gate square on at its middle from 12 m off, its driver
    // holding each speed (the gas down once it is stopped), 4 s; then coasting at each speed
    // from 1 m off (its hand brake on, as a car left running stands)
    for gas in [true, false] {
        for kmh in [10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 80.0, 100.0] {
            let r = if gas {
                ram(1, 12.0, kmh, Some(kmh), 4.0)
            } else {
                ram(1, 3.4, kmh, None, 4.0)
            };
            println!(
                "GATE RAMMED at {kmh:.0} km/h ({}): past the gate {}; the most a latch held {:.1} kN·m, a hinge {:.1} kN; the leaves (latched, given, torn) {:?}",
                if gas { "driven" } else { "coasting" },
                r.past,
                r.latch_kn_m,
                r.hinge_kn,
                r.leaves
            );
        }
    }
}

#[test]
fn a_gate_rammed_at_speed_gives() {
    // a sedan driven at the shut west gate at 60 km/h: its latches give (the measure,
    // `gate_rammed`: it held up to 30 km/h and gave from 40)
    let r = ram(1, 12.0, 60.0, Some(60.0), 4.0);
    println!(
        "GATE GIVES: a sedan driven in at 60 km/h: past the gate {}; the most a latch held {:.1} kN·m, a hinge {:.1} kN; the leaves (latched, given, torn) {:?}",
        r.past, r.latch_kn_m, r.hinge_kn, r.leaves
    );
    assert!(r.leaves.iter().any(|&(_, given, torn)| given || torn));
}

/// A zombie set down on the highway's side of the east gate (the north one gone, D-140), 8 m from it, and the player
/// standing on the track's side 12 m from it: whether the zombie came through the gate (its
/// pelvis 2 m past the gate's line) within `secs`, and when.
fn zombie_at_the_gate(open: bool, secs: f32) -> Option<f32> {
    let mut g = game();
    super::smart::clear(&mut g);
    let i = g.gates.iter().position(|g| g.name == "east").unwrap();
    if open {
        g.set_gate(i, true);
        for _ in 0..180 {
            g.step();
        }
    }
    let (mid, out) = (g.gates[i].mid, g.gates[i].out);
    super::smart::put(&mut g, mid + out * 12.0);
    g.spawn_zombie(mid - out * 8.0, out.x.atan2(out.z))
        .expect("a zombie");
    let z = g.zombies.len() - 1;
    for t in 0..(secs / DT) as usize {
        g.step();
        // (the player stays put, bitten or not)
        super::smart::put(&mut g, mid + out * 12.0);
        if (super::smart::pelvis(&g, z) - mid).dot(out) > 2.0 {
            return Some(t as f32 * DT);
        }
    }
    None
}

#[test]
fn a_zombie_goes_through_an_open_gate_and_not_a_shut_one() {
    let open = zombie_at_the_gate(true, 30.0);
    let shut = zombie_at_the_gate(false, 30.0);
    println!("GATE ZOMBIE: through the open gate at {open:?} s; through the shut one {shut:?}");
    assert!(open.is_some() && shut.is_none());
}

#[test]
fn round_a_banked_track_corner() {
    // a sedan (as the game tunes it) held to the track's middle round its first corner, the
    // corners banked as they are (12 degrees, as the highway's) and level (`cargo test
    // round_a_banked_track -- --nocapture` prints it)
    let line = city::TRACK_IN + city::TRACK_WIDTH / 2.0;
    let edges = (city::TRACK_IN - 1.2, city::TRACK_OUT - 0.9);
    let mut kept = Vec::new();
    for kmh in [120.0, 140.0, 160.0] {
        for bank in [city::HW_BANK, 0.0] {
            let l = super::round_the_corner_on(bank, kmh, line, edges);
            println!(
                "TRACK CORNER {kmh} km/h, banked {bank} degrees: jolt {:.1} m/s2 a tick, {:.1} over two; rolled {:.1} deg, wide {:.1} m, inside {:.1} m, slowest {:.0} km/h, kept on the track {}",
                l.jolt, l.jolt30, l.roll, l.wide, l.inside, l.slowest, l.kept
            );
            kept.push((kmh, bank, l));
        }
    }
    // banked, the corner is taken at 140 km/h on the line, on the track, without a hard jolt
    // as a snapshot sees it
    let (kmh, _, l) = &kept[2];
    assert!(l.kept && l.wide < 1.0 && l.jolt30 < 12.0, "{kmh} km/h");
}

#[test]
fn nothing_ends_up_under_the_tracks_banked_corner() {
    // things thrown at the track's banked corner hard (down onto it, along it uphill and
    // downhill just above it, put in under its surface as if they had gone through it, and at
    // the ground under it), on the track and on the gravel above it, as the highway's are
    // (`nothing_ends_up_under_the_banked_corner`): 3 s later, each one against the surface there
    let mut g = game();
    let h0 = h0(&g);
    let q = std::f32::consts::FRAC_1_SQRT_2;
    let at = |d: f32, k: f32| {
        let r = h0 - city::HW_CORNER + d;
        Vec3::new(city::HW_CORNER + r * q, 0.0, city::HW_CORNER + r * q) + Vec3::new(k, 0.0, -k)
    };
    let out = Vec3::new(q, 0.0, q);
    let shapes = [
        (
            "rider",
            Shape::new_box(oxijolt::Vec3::new(0.19, 0.3, 0.12)).unwrap(),
            45.0,
        ),
        ("zombie", Shape::new_capsule(0.6, 0.25).unwrap(), 70.0),
    ];
    let mut things = Vec::new();
    for (k, (name, shape, mass)) in shapes.iter().enumerate() {
        for (how, d, dy, vel) in [
            (
                "dropped onto the track",
                city::TRACK_IN + 6.0,
                1.5,
                Vec3::Y * -15.0,
            ),
            (
                "sliding up the track",
                city::TRACK_IN + 4.0,
                0.5,
                out * 20.0,
            ),
            (
                "sliding down the gravel",
                city::TRACK_OUT + 6.0,
                0.5,
                -out * 20.0,
            ),
            (
                "put 0.3 m under the track",
                city::TRACK_IN + 10.0,
                -0.3,
                Vec3::ZERO,
            ),
            (
                "put 0.3 m under the gravel",
                city::TRACK_OUT + 4.0,
                -0.3,
                Vec3::ZERO,
            ),
            (
                "put in at the ground",
                city::TRACK_IN + 14.0,
                f32::NAN,
                Vec3::ZERO,
            ),
        ] {
            let p = at(d, k as f32 * 3.0);
            let y = if dy.is_nan() {
                0.5
            } else {
                g.city.track_y(p) + dy + 0.6
            };
            let b = g
                .world
                .create_body(
                    shape,
                    &BodySettings::new_dynamic()
                        .position(RVec3::new(p.x, y, p.z))
                        .mass(*mass)
                        .friction(0.6)
                        .linear_velocity(vel.into()),
                )
                .unwrap();
            things.push((format!("{name} {how}"), b));
        }
    }
    for _ in 0..180 {
        let _ = g.world.step(DT).unwrap();
    }
    let mut under = Vec::new();
    for (what, b) in &things {
        let p = Vec3::from(g.world.body(*b).unwrap().position());
        let above = p.y - g.city.track_y(p);
        println!("TRACK UNDER: {what}: {above:+.2} m against the surface");
        // (one set in at the ground's level stays there, deep in the fill, as under the
        // highway's corner: nothing gets there but by being put there)
        if above < 0.0 && !what.contains("at the ground") {
            under.push(what.clone());
        }
    }
    assert!(under.is_empty(), "under the track: {under:?}");
}
