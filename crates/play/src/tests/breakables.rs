//! What else in the town moves and breaks (D-102; `breakables.rs`): that it all stands where it
//! was put until touched, and the measures: a lamp's post snapped by a sedan and by the dually,
//! a sign's hold, a block of rubble moved by a car, the plow and the wand, the step's cost.
//!
//! The owner, 2026-11-04: "lets look into make more things in the world
//! destructible/physics/able, all lamps/posts, signs, everything sticking or protuding from a
//! wall."

use super::*;
use crate::breakables::{Fixture, mass_of, spec};
use crate::city::{Thing, ThingProp};

/// A game of the town with one player in.
fn town() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g
}

/// A thing's place.
fn at(g: &Game, f: &Fixture) -> Vec3 {
    pose(&g.world, f.body).map_or(Vec3::ZERO, |p| p.0)
}

/// Left alone 10 s, nothing moves by itself, nothing gives, and what fell asleep stays asleep
/// (the billboard too, made at the first step, D-126: watched from where it was made).
#[test]
fn things_stand_where_they_were_put() {
    let mut g = town();
    let mut start: Vec<Vec3> = g.things.iter().map(|f| at(&g, f)).collect();
    let posts = g.posts.iter().filter(|p| p.weld.is_some()).count();
    let mut gave = 0;
    let mut down = 0;
    let mut woke = vec![false; g.things.len()];
    for _ in 0..600 {
        g.step();
        for f in &g.things[start.len()..] {
            start.push(at(&g, f));
        }
        woke.resize(g.things.len(), false);
        for (i, f) in g.things.iter().enumerate() {
            woke[i] |= g.world.body(f.body).is_ok_and(|b| b.is_active());
        }
        gave += g.events.iter().filter(|e| e["k"] == "gave").count();
        down += g.events.iter().filter(|e| e["k"] == "post_down").count();
        g.events.clear();
    }
    let mut by: std::collections::BTreeMap<Thing, (usize, usize, f32, usize)> = Default::default();
    for (f, s) in g.things.iter().zip(&start) {
        let d = at(&g, f).distance(*s);
        let awake = g.world.body(f.body).is_ok_and(|b| b.is_active());
        let e = by.entry(f.kind).or_default();
        e.0 += 1;
        e.1 += usize::from(d > 0.05);
        e.2 = e.2.max(d);
        e.3 += usize::from(awake);
    }
    for (k, (n, moved, most, awake)) in &by {
        println!(
            "STAND: {n} {}: {moved} moved over 5 cm (most {most:.3} m), {awake} awake after 10 s",
            k.name()
        );
    }
    let welded = g.things.iter().filter(|f| f.weld.is_some()).count();
    let woken = woke.iter().filter(|w| **w).count();
    let held = g.things.iter().filter(|f| f.hold.is_some()).count();
    println!(
        "STAND: {} things, {welded} of {held} welds holding, {woken} woke; {gave} gave, {down} \
         lamp posts down ({} of {posts} still welded)",
        g.things.len(),
        g.posts.iter().filter(|p| p.weld.is_some()).count()
    );
    assert!(g.things.len() > 300);
    assert_eq!(gave, 0, "a thing gave by itself");
    assert_eq!(down, 0, "a lamp's post went down by itself");
    assert_eq!(welded, held);
    assert_eq!(woken, 0, "a thing woke by itself");
    assert!(by.values().all(|v| v.1 == 0), "something moved by itself");
}

#[test]
fn the_kinds_weigh_what_they_should() {
    // (each kind's mass from its spec, on one of the town's)
    let mut c = city::generate(1987);
    let props = city::take_props(&mut c);
    for k in Thing::ALL {
        let Some(t) = props.things.iter().find(|t| t.kind == k) else {
            continue;
        };
        let sp = spec(k).expect("its file");
        let m = mass_of(&sp, &t.shapes);
        println!(
            "KIND: {}: {m:.0} kg, hold {:?}, {} shapes",
            k.name(),
            sp.hold,
            t.shapes.len()
        );
        // (a chair is light, D-131's 6 kg; every other kind 20 kg or more)
        assert!(m >= 20.0 || k == Thing::Chair, "{} weighs {m}", k.name());
    }
    let rubble = spec(Thing::Debris).expect("its file");
    let mut blocks: Vec<f32> = props
        .things
        .iter()
        .filter(|t| t.kind == Thing::Debris)
        .map(|t| mass_of(&rubble, &t.shapes))
        .collect();
    blocks.sort_by(f32::total_cmp);
    let q = |f: f32| blocks[((blocks.len() - 1) as f32 * f) as usize];
    println!(
        "DEBRIS: {} blocks, kg: least {:.0}, half {:.0}, nine tenths {:.0}, most {:.0}",
        blocks.len(),
        q(0.0),
        q(0.5),
        q(0.9),
        q(1.0)
    );
}

/// The thing whose body is `body`, by index.
fn fixture_of(g: &Game, body: BodyId) -> Option<usize> {
    g.things.iter().position(|f| f.body == body)
}

/// `model` sent square at `target` (on the ground) from `from` m out along `out`, at `kmh`, as
/// a lamp's post's test sends a sedan (D-29): every body of it set going, let roll.
fn send_at(g: &mut Game, model: &str, target: Vec3, out: Vec3, kmh: f32, from: f32) -> usize {
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == model)
        .expect("one of them");
    let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    let dir = -out;
    let start = target.with_y(0.0) + out * from;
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
    // (made again in its slot)
    assert_eq!(g.vehs[slot].model, model);
    let v = &g.vehs[slot];
    let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
        .chain(v.built.panels.iter().map(|p| p.body))
        .collect();
    for b in bodies {
        if let Ok(mut b) = g.world.body_mut(b) {
            b.activate();
            let _ = b.set_linear_velocity((dir * kmh / 3.6).into());
        }
    }
    slot
}

/// A lit lamp's post on a main street with nothing near its road side (as D-29's test picks):
/// its index, its foot, the way out to the road.
fn a_lit_post(g: &Game) -> (usize, Vec3, Vec3) {
    let i = (0..g.posts.len())
        .find(|&i| {
            let p = &g.posts[i];
            let base = pose(&g.world, p.body).unwrap().0;
            !p.lights.is_empty()
                && g.vehs.iter().all(|v| {
                    pose(&g.world, v.built.chassis)
                        .is_none_or(|(c, _)| (c - base).with_y(0.0).length() > 20.0)
                })
        })
        .expect("a lit post with nothing near");
    let base = pose(&g.world, g.posts[i].body).unwrap().0;
    (i, base, g.posts[i].reach.normalize())
}

/// A car at `kmh` at a lit lamp's post: whether its mount gave, and whether its lights went
/// out (the page's `dead_lights`).
fn car_at_post(model: &str, kmh: f32) -> (bool, bool) {
    let mut g = town();
    let (i, base, out) = a_lit_post(&g);
    let lights = g.posts[i].lights.clone();
    send_at(&mut g, model, base, out, kmh, 12.0);
    for _ in 0..150 {
        g.step();
    }
    let gave = g.posts[i].weld.is_none();
    let dark = lights.iter().all(|l| g.dead_lights.contains(l));
    (gave, dark)
}

/// The speed a sedan and the dually snap a town lamp's post at: each sent at it from 10 km/h
/// up in steps of 5 (D-29's posts: 180 kg, welded at the foot, giving above 30 kN or 40 kN·m).
#[test]
#[ignore = "a measure: cargo test -p play --release lamp_post_ladder -- --ignored --nocapture"]
fn lamp_post_ladder() {
    for model in ["sedan", "dually"] {
        let mut line = Vec::new();
        let mut first = None;
        for k in (10..=60).step_by(5) {
            let (gave, dark) = car_at_post(model, k as f32);
            line.push(format!("{k} {}", if gave { "snapped" } else { "held" }));
            if gave && first.is_none() {
                first = Some(k);
                assert!(dark, "{model} at {k}: the lamp still lit");
            }
        }
        println!(
            "LADDER {model}: {}; first snapped at {:?} km/h",
            line.join(", "),
            first
        );
    }
}

/// A car at speed snaps a lamp's post and its lamp goes dark; slower, it holds.
#[test]
fn a_car_snaps_a_lamp_post_and_its_lamp_goes_dark() {
    let (gave, dark) = car_at_post("dually", 30.0);
    let (held_slow, _) = car_at_post("sedan", 10.0);
    println!(
        "SNAP: the dually at 30 km/h: gave {gave}, dark {dark}; a sedan at 10: gave {held_slow}"
    );
    assert!(gave && dark && !held_slow);
}

/// The town's lit boards: a board's index, its middle, the way out of its wall, and its end
/// along the wall.
fn a_lit_board(g: &Game) -> (usize, Vec3, Vec3, Vec3) {
    let i = g
        .things
        .iter()
        .position(|f| f.kind == Thing::Board && !f.lights.is_empty())
        .expect("a lit board");
    let (p, _) = pose(&g.world, g.things[i].body).unwrap();
    // its box as drawn: the longest side along the wall, the shortest out of it
    let o = &g.objs[g.things[i].obj];
    let b = o.parts.iter().find(|v| v.kind == "box").unwrap();
    let mid = p + b.at;
    let (along, out) = if b.dims[0] > b.dims[2] {
        (Vec3::X * b.dims[0], Vec3::Z * b.dims[2])
    } else {
        (Vec3::Z * b.dims[2], Vec3::X * b.dims[0])
    };
    // (out of the wall: away from where it is held)
    let out = if (mid - p).dot(out) >= 0.0 { out } else { -out };
    (i, mid, out.normalize(), along)
}

/// A steady pull at `at` (along `dir`), growing by `rate` N a second from nothing, on thing
/// `i`, until its weld gives or `most` N: the pull it gave at (N), if it did.
fn pull_until(g: &mut Game, i: usize, at: Vec3, dir: Vec3, rate: f32, most: f32) -> Option<f32> {
    let body = g.things[i].body;
    let mut f = 0.0;
    while f < most {
        f += rate * DT;
        if let Ok(mut b) = g.world.body_mut(body) {
            b.activate();
            let _ = b.add_force_at_point((dir * f).into(), v3(at));
        }
        g.step();
        if g.things[i].weld.is_none() {
            return Some(f);
        }
    }
    None
}

/// What a board takes to come off its wall: pulled straight out at its end, at its middle, and
/// straight down at its middle (as a body hanging from it), the pull growing 600 N a second;
/// and a pistol round, a rifle round and a shotgun's pellets at its end and its middle. And the
/// same for an awning at its outer edge.
#[test]
fn what_a_sign_takes_to_come_off() {
    let mut out = Vec::new();
    for (what, at_end, down) in [
        ("out at its end", true, false),
        ("out at its middle", false, false),
        ("down at its middle", false, true),
    ] {
        let mut g = town();
        let (i, mid, way, along) = a_lit_board(&g);
        let at = if at_end { mid + along } else { mid };
        let dir = if down { -Vec3::Y } else { way };
        let gave = pull_until(&mut g, i, at, dir, 600.0, 20_000.0);
        let dark = g.dead_lights.iter().any(|l| g.things[i].lights.contains(l))
            || g.things[i].lights.is_empty();
        out.push(format!(
            "pulled {what}: {}",
            gave.map_or("held to 20 kN".into(), |f| format!(
                "off at {f:.0} N (dark {dark})"
            ))
        ));
        if at_end {
            assert!(
                gave.is_some_and(|f| f < 1_500.0),
                "a board held {gave:?} at its end"
            );
        }
    }
    for (name, kind) in [
        ("pistol", crate::guns::Kind::Pistol),
        ("rifle", crate::guns::Kind::Rifle),
        ("shotgun", crate::guns::Kind::Shotgun),
    ] {
        for at_end in [true, false] {
            let mut g = town();
            let (i, mid, way, along) = a_lit_board(&g);
            let at = if at_end { mid + along * 0.95 } else { mid };
            let body = g.things[i].body;
            // (into its face, from the street: a shotgun's pellets all on it)
            let pellets = kind.spec().pellets as usize;
            let hits: Vec<(BodyId, Vec3, Vec3)> = (0..pellets)
                .map(|_| (body, at + way * 0.13, -way))
                .collect();
            g.round_hits(&hits, 1, kind);
            for _ in 0..30 {
                g.step();
            }
            let off = g.things[i].weld.is_none();
            out.push(format!(
                "a {name} shot at its {}: {}",
                if at_end { "end" } else { "middle" },
                if off { "off" } else { "held" }
            ));
            if name == "pistol" {
                assert_eq!(
                    off,
                    at_end,
                    "a pistol round at its {}",
                    if at_end { "end" } else { "middle" }
                );
            }
        }
    }
    // an awning: a round at its outer edge, and a body (the player) dropped on its edge
    let mut g = town();
    let i = g
        .things
        .iter()
        .position(|f| f.kind == Thing::Awning)
        .expect("an awning");
    let (p, _) = pose(&g.world, g.things[i].body).unwrap();
    let o = &g.objs[g.things[i].obj];
    let b = o.parts.iter().find(|v| v.kind == "box").unwrap();
    let mid = p + b.at;
    let edge = mid + (mid - p).with_y(0.0).normalize() * (mid - p).with_y(0.0).length();
    let body = g.things[i].body;
    g.round_hits(&[(body, edge, -Vec3::Y)], 1, crate::guns::Kind::Pistol);
    for _ in 0..30 {
        g.step();
    }
    let shot_off = g.things[i].weld.is_none();
    let mut g = town();
    let cid = g.players[0].character.unwrap();
    let on = edge.lerp(mid, 0.3) + Vec3::Y * 0.4;
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(on))
        .unwrap();
    g.players[0].vel = Vec3::ZERO;
    for _ in 0..90 {
        g.step();
    }
    let stood_off = g.things[i].weld.is_none();
    out.push(format!(
        "an awning: a pistol round at its edge: {}; you standing at its edge: {}",
        if shot_off { "off" } else { "held" },
        if stood_off { "came down" } else { "held" }
    ));
    println!("SIGN: {}", out.join("; "));
    assert!(shot_off, "an awning held a round at its edge");
}

/// The town's blocks of rubble by mass, lightest first.
fn blocks() -> Vec<ThingProp> {
    let mut c = city::generate(1987);
    let mut v: Vec<ThingProp> = city::take_props(&mut c)
        .things
        .into_iter()
        .filter(|t| t.kind == Thing::Debris)
        .collect();
    let rubble = spec(Thing::Debris).expect("its file");
    v.sort_by(|a, b| mass_of(&rubble, &a.shapes).total_cmp(&mass_of(&rubble, &b.shapes)));
    v
}

/// The block `share` of the way up the town's by mass (0.5: the middle one), stood upright on
/// the ground at `spot` turned `yaw`: its fixture index and mass.
fn block_at(g: &mut Game, share: f32, spot: Vec3, yaw: f32) -> (usize, f32) {
    let all = blocks();
    let t = &all[((all.len() - 1) as f32 * share).round() as usize];
    let half = t.shapes[0].half;
    let at = spot + Vec3::Y * (half.y + 0.01);
    let i = g
        .build_thing(t, Some((at, Quat::from_rotation_y(yaw))))
        .expect("a block");
    (i, mass_of(&spec(t.kind).expect("its file"), &t.shapes))
}

/// Holds `kmh` with W and, over it, a little S.
fn cruise(kmh_now: f32, kmh: f32) -> f32 {
    ((kmh - kmh_now) * 0.15).clamp(-0.3, 1.0)
}

/// `model` on the fishtail pad brought to `kmh` and held there, into a block of rubble (the
/// town's `share` by mass) set square across its way, for `secs`: the block's mass, how far it
/// was pushed along the ground, its fastest, and the car's slowest after it struck.
fn car_into_block(model: &'static str, kmh: f32, share: f32, secs: f32) -> (f32, f32, f32, f32) {
    let mut r = super::fishtail::Rig::new(model);
    r.up_to(kmh, 60.0);
    for _ in 0..60 {
        let k = r.forward() * 3.6;
        r.step(cruise(k, kmh), 0.0);
    }
    let (at, heading, _) = r.pose();
    let fwd = Vec3::new(heading.sin(), 0.0, heading.cos());
    let spot = at.with_y(0.0) + fwd * (kmh / 3.6 * 1.0 + 10.0);
    let (i, mass) = block_at(&mut r.g, share, spot, heading);
    let body = r.g.things[i].body;
    let start = pose(&r.g.world, body).unwrap().0;
    let (mut fastest, mut slowest, mut struck) = (0.0f32, f32::MAX, false);
    for _ in 0..((secs + 1.0) / DT) as u32 {
        let k = r.forward() * 3.6;
        r.step(cruise(k, kmh), 0.0);
        let v =
            r.g.world
                .body(body)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        fastest = fastest.max(v);
        struck |= v > 0.05;
        if struck {
            slowest = slowest.min(k);
        }
    }
    let moved = (pose(&r.g.world, body).unwrap().0 - start)
        .with_y(0.0)
        .length();
    (mass, moved, fastest, if struck { slowest } else { kmh })
}

/// A car rams a block of rubble and shoves it; the dually's plow pushes one along.
#[test]
fn a_car_moves_a_block_of_rubble() {
    let (mass, moved, fastest, slowest) = car_into_block("sedan", 50.0, 0.5, 3.0);
    println!(
        "RAM: a sedan held at 50 km/h into the middle block ({mass:.0} kg): it went {moved:.2} m, \
         at most {fastest:.2} m/s; the sedan down to {slowest:.1} km/h"
    );
    assert!(moved > 0.3, "the block went {moved} m");
}

/// Blocks of rubble moved by a car, the plow and the wand: the sedan and the dually held at a
/// speed into the middle block, the nine-tenths one and the heaviest, 4 s; the dually's plow
/// pushing at a walk 8 s.
#[test]
#[ignore = "a measure: cargo test -p play --release rubble_moved -- --ignored --nocapture"]
fn rubble_moved() {
    for (model, kmh, secs) in [
        ("sedan", 30.0, 4.0),
        ("sedan", 50.0, 4.0),
        ("dually", 30.0, 4.0),
        ("dually", 50.0, 4.0),
        ("dually", 10.0, 8.0),
    ] {
        for share in [0.5, 0.9, 1.0] {
            let (mass, moved, fastest, slowest) = car_into_block(model, kmh, share, secs);
            println!(
                "MOVED: {model} held at {kmh} km/h for {secs} s into a block of {mass:.0} kg (the \
                 {share} by mass): it went {moved:.2} m, at most {fastest:.2} m/s; the car down to \
                 {slowest:.1} km/h"
            );
        }
    }
}

/// The wand on a block of rubble (D-62's hold): you 6 m off on a floor of your own, a press at
/// the middle of its near side, the view raised 0.4 rad a second for 1.5 s, held 3 s more, let
/// go: how high the point it caught rose, how far the block's middle rose, how far it tipped,
/// how far it went along the ground.
fn wand_on_block(share: f32) -> (f32, f32, f32, f32, f32, bool) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.players[0].wand = Some(crate::Tool::Beam);
    g.players[0].slot = 3;
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(40.0, 0.5, 40.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(0.0, 299.5, 0.0))
                .friction(0.9),
        )
        .unwrap();
    let floor = Vec3::new(0.0, 300.0, 0.0);
    let cid = g.players[0].character.unwrap();
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(floor + Vec3::Z * 6.0 + Vec3::Y * 0.05))
        .unwrap();
    g.players[0].vel = Vec3::ZERO;
    let (i, mass) = block_at(&mut g, share, floor - Vec3::Z * 1.5, 0.0);
    for _ in 0..30 {
        g.step();
    }
    let body = g.things[i].body;
    let (p0, _) = pose(&g.world, body).unwrap();
    let half = Vec3::from(g.objs[g.things[i].obj].parts[0].dims);
    // its near side's middle, looked at from your eye
    let caught = p0 + Vec3::Z * half.z;
    let feet = Vec3::from(g.world.character(cid).unwrap().position());
    let eye = feet + Vec3::Y * (HEIGHT - 0.18);
    let d = caught - eye;
    g.players[0].input.yaw = (-d.x).atan2(-d.z);
    g.players[0].input.pitch = d.y.atan2(d.with_y(0.0).length());
    g.players[0].input.grab = true;
    for _ in 0..crate::wand::TAP as usize + 2 {
        g.step();
    }
    let held = g.players[0].held == Some(body);
    let (mut rise, mut lift, mut tip) = (0.0f32, 0.0f32, 0.0f32);
    for t in 0..270 {
        if t < 90 {
            g.players[0].input.pitch += 0.4 * DT;
        }
        g.step();
        let (p, q) = pose(&g.world, body).unwrap();
        rise = rise.max((p + q * Vec3::Z * half.z).y - caught.y);
        lift = lift.max(p.y - p0.y);
        tip = tip.max((q * Vec3::Y).angle_between(Vec3::Y).to_degrees());
    }
    g.players[0].input.grab = false;
    for _ in 0..120 {
        g.step();
    }
    let went = (pose(&g.world, body).unwrap().0 - p0).with_y(0.0).length();
    (mass, rise, lift, tip, went, held)
}

#[test]
#[ignore = "a measure: cargo test -p play --release rubble_and_the_wand -- --ignored --nocapture"]
fn rubble_and_the_wand() {
    for share in [0.1, 0.25, 0.5, 0.75, 0.9] {
        let (mass, rise, lift, tip, went, held) = wand_on_block(share);
        println!(
            "WAND: a block of {mass:.0} kg (the {share} by mass): held {held}; the point it caught \
             rose {rise:.2} m, its middle {lift:.2} m, it tipped {tip:.0} degrees, and lay {went:.2} m \
             from where it stood"
        );
    }
}

/// A street of the town's rubble (D-102 with D-89): on the far floor, between two walls 16 m
/// apart, the blocks of seed 1987's thickest pile (those within 5 m of the block with most others
/// near it, set down as they lay in the town); you 5 m short of it, a zombie 6 m beyond it coming
/// at you, `aside` m off the middle; smart or dumb; the pile as it is now, or (`fixed`) static as
/// it was before D-102. What it did in `secs`, and how many blocks.
fn rubble_street(
    walk: &str,
    aside: f32,
    smart: bool,
    fixed: bool,
    secs: f32,
) -> (super::smart::Went, usize) {
    use super::smart::{block, make_smart, put, quiet, run, zombie};
    use crate::spider::tests::AT;
    let mut g = quiet();
    put(&mut g, AT);
    for side in [-1.0f32, 1.0] {
        block(
            &mut g,
            AT + Vec3::new(side * 8.25, 1.5, 6.0),
            Vec3::new(0.25, 1.5, 9.0),
        );
    }
    // the pile, from the town's settled blocks
    let blocks: Vec<(Vec3, Quat, Vec3)> = g
        .things
        .iter()
        .filter(|f| f.kind == Thing::Debris)
        .filter_map(|f| {
            let (p, q) = pose(&g.world, f.body)?;
            let half = Vec3::from(g.objs[f.obj].parts[0].dims);
            (p.y < 2.5).then_some((p, q, half))
        })
        .collect();
    let near = |c: Vec3| {
        blocks
            .iter()
            .filter(|b| (b.0 - c).with_y(0.0).length() < 5.0)
            .count()
    };
    let c0 = blocks
        .iter()
        .max_by_key(|b| near(b.0))
        .map(|b| b.0)
        .expect("rubble");
    let pile: Vec<(Vec3, Quat, Vec3)> = blocks
        .iter()
        .filter(|b| (b.0 - c0).with_y(0.0).length() < 5.0)
        .copied()
        .collect();
    let mid = AT + Vec3::new(0.0, 0.0, 5.0);
    let floor = |p: Vec3| g.floor_at(p.x, p.z, p.y + 3.0);
    let town_floor: Vec<f32> = pile.iter().map(|b| floor(b.0)).collect();
    for ((p, q, half), f) in pile.iter().zip(town_floor) {
        // (as high over the far floor as it lay over the town's ground there)
        let at = mid + (*p - c0).with_y(0.0) + Vec3::Y * (p.y - f);
        if fixed {
            g.world
                .create_body(
                    &Shape::new_box((*half).into()).unwrap(),
                    &BodySettings::new_static()
                        .position(v3(at))
                        .rotation((*q).into())
                        .friction(0.8),
                )
                .unwrap();
            continue;
        }
        let t = ThingProp {
            kind: Thing::Debris,
            anchor: None,
            last: false,
            shapes: vec![crate::city::Shaped {
                centre: at,
                half: *half,
                rot: *q,
                cyl: false,
                slot: "rubble".into(),
            }],
            glows: vec![],
            halos: vec![],
            lights: vec![],
            signs: vec![],
        };
        g.build_thing(&t, None).expect("a block");
    }
    let z = zombie(
        &mut g,
        AT + Vec3::new(aside, 0.0, 11.0),
        std::f32::consts::PI,
        walk,
    );
    if smart {
        make_smart(&mut g, z);
    }
    (run(&mut g, z, AT, secs, |_, _| {}), pile.len())
}

/// Dumb and smart zombies through the rubble street, each walk of D-89's measures, three places
/// across: how many took hold of you, how soon, how often they fell.
#[test]
#[ignore = "a measure: cargo test -p play --release rubble_street_measured -- --ignored --nocapture"]
fn rubble_street_measured() {
    use super::smart::{pool, row};
    let secs = 60.0;
    let mut jobs = Vec::new();
    for fixed in [true, false] {
        for smart in [false, true] {
            for w in ["walk-16_15-kerb", "walk-104_02-r100-kerb"] {
                for a in [-1.5f32, 0.0, 1.5] {
                    jobs.push((fixed, smart, w, a));
                }
            }
        }
    }
    let name = |fixed: bool, smart: bool| {
        format!(
            "{} {}",
            if smart { "smart" } else { "dumb" },
            if fixed {
                "(the pile static)"
            } else {
                "(the pile moving)"
            }
        )
    };
    let out = pool(&jobs, |(fixed, smart, w, a)| {
        let (r, n) = rubble_street(w, *a, *smart, *fixed, secs);
        eprintln!(
            "RUBBLE RUN: {} {w} aside {a}: {n} blocks; {r:?}",
            name(*fixed, *smart)
        );
        r
    });
    for fixed in [true, false] {
        for smart in [false, true] {
            let w: Vec<super::smart::Went> = jobs
                .iter()
                .zip(&out)
                .filter(|(j, _)| j.0 == fixed && j.1 == smart)
                .map(|(_, r)| *r)
                .collect();
            eprintln!("RUBBLE STREET: {}", row(&name(fixed, smart), &w));
        }
    }
}
