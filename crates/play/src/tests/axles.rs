//! Bent axles and wheels knocked off (D-200, `crate::axle`): the jolt at a hub that bends its axle
//! and the one that knocks the wheel off, the speeds that do it side on into a wall and corner on
//! into a post, the pull a bent axle gives, the loose wheel against a zombie, fitting one by hand
//! and the repair bay.

use super::fishtail::Rig;
use super::*;
use crate::axle::{BEND_G, FIT_SECS, OFF_G};
use gmat::vehicle::TyreState;

/// Where these measures stand: the far floor east of the town (its top at 0).
const AT: Vec3 = Vec3::new(1000.0, 0.0, 200.0);

/// What a knock is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Knock {
    /// Its left side square into a wall along it, sliding sideways.
    Side,
    /// Its front left wheel square into a post 0.24 m across, nose first.
    Post,
}

/// A game on the far floor (the horde and the spiders sent away, no players), a fresh `model` at
/// `AT` facing +z, a wall along its left side or a post before its front left wheel; its slot.
pub(super) fn set_up(model: &str, knock: Knock, watch: bool) -> (Game, usize) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 60.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(AT.x, -1.0, AT.z))
                .friction(0.9),
        )
        .unwrap();
    crate::tests::smart::clear(&mut g);
    g.wheels.watch_only = watch;
    g.step();
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == model)
        .expect("one in the town");
    let model: &'static str = g.vehs[slot].model;
    let group = g.vehs[slot].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    let slot = g
        .spawn_vehicle(model, file, group, AT, 0.0, false, None)
        .unwrap();
    for _ in 0..90 {
        g.step();
    }
    let (lo, hi) = g.vehs[slot].bounds;
    let (c, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    match knock {
        Knock::Side => {
            // (its left side 1.5 m from the wall's face: a few ticks' slide before it meets it)
            let face = c.x + hi.x + 1.5;
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(0.5, 1.5, 8.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(v3(Vec3::new(face + 0.5, 1.5, c.z)))
                        .friction(0.8),
                )
                .unwrap();
        }
        Knock::Post => {
            // (before its front left wheel, 3 m ahead of its nose)
            let w = g.wheel_now(slot, 0).unwrap().0;
            g.world
                .create_body(
                    &Shape::new_cylinder(1.5, 0.12).unwrap(),
                    &BodySettings::new_static()
                        .position(v3(Vec3::new(w.x, 1.5, c.z + hi.z + 3.0)))
                        .friction(0.8),
                )
                .unwrap();
        }
    }
    let _ = lo;
    // (its hand brake off, out of gear: it rolls or slides as it is sent)
    g.vehs[slot].ign.parked = false;
    g.vehs[slot].gear = 0;
    g.vehs[slot].want = 0;
    for _ in 0..10 {
        g.step();
    }
    (g, slot)
}

/// Every body of car `slot` set going at `v`.
pub(super) fn launch(g: &mut Game, slot: usize, v: Vec3) {
    let veh = &g.vehs[slot];
    let bodies: Vec<BodyId> = std::iter::once(veh.built.chassis)
        .chain(veh.built.panels.iter().map(|p| p.body))
        .collect();
    for b in bodies {
        if let Ok(mut b) = g.world.body_mut(b) {
            b.activate();
            let _ = b.set_linear_velocity(v.into());
        }
    }
}

/// What one knock did.
#[derive(Debug, Default, Clone)]
struct Run {
    /// Its speed as it met (mph), each wheel's hardest inward jolt with something against it, any,
    /// across alone (g), each wheel's toe after (degrees, in positive), and which came off.
    met: f32,
    hit: Vec<f32>,
    any: Vec<f32>,
    across: Vec<f32>,
    toe: Vec<f32>,
    off: Vec<bool>,
    /// The loose wheels made, their speeds as they came off (m/s), and how far the first rolled in
    /// 3 s (m).
    loose: usize,
    rolled: f32,
}

/// `model` knocked `knock` at `mph`, 3 s: what it did.
fn knock_run(model: &str, knock: Knock, mph: f32, watch: bool) -> (Game, usize, Run) {
    let (mut g, slot) = set_up(model, knock, watch);
    let v = mph / 2.237;
    let dir = match knock {
        Knock::Side => Vec3::X,
        Knock::Post => Vec3::Z,
    };
    launch(&mut g, slot, dir * v);
    let mut met = 0.0f32;
    let mut first: Option<(BodyId, Vec3)> = None;
    for _ in 0..(3.0 / DT) as u32 {
        let before = g
            .world
            .body(g.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).dot(dir));
        g.step();
        let now = g
            .world
            .body(g.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).dot(dir));
        if met == 0.0 && now < before - 0.3 {
            met = before;
        }
        if first.is_none()
            && let Some(l) = g.wheels.loose.first()
        {
            first = Some((l.body, pose(&g.world, l.body).unwrap().0));
        }
    }
    let a = &g.vehs[slot].axles;
    let rolled = first.map_or(0.0, |(b, p)| {
        pose(&g.world, b).map_or(0.0, |q| (q.0 - p).with_y(0.0).length())
    });
    let run = Run {
        met: met * 2.237,
        hit: a.peak_hit.clone(),
        any: a.peak_in.clone(),
        across: a.peak_across.clone(),
        toe: a.toe.iter().map(|t| t.to_degrees()).collect(),
        off: g.vehs[slot]
            .built
            .tyres
            .iter()
            .map(|t| *t == TyreState::Off)
            .collect(),
        loose: g.wheels.loose.len(),
        rolled,
    };
    (g, slot, run)
}

fn line(model: &str, knock: Knock, mph: f32, r: &Run) -> String {
    let f = |x: &[f32]| {
        x.iter()
            .map(|v| format!("{v:.0}"))
            .collect::<Vec<_>>()
            .join("/")
    };
    format!(
        "AXLES {model} {knock:?} sent {mph:.0} mph, met {:.1} mph: inward jolt with something against \
         it {} g, any {} g, across {} g; toe {} deg; off {:?}; loose {} (the first rolled {:.1} m in 3 s)",
        r.met,
        f(&r.hit),
        f(&r.any),
        f(&r.across),
        r.toe
            .iter()
            .map(|v| format!("{v:.1}"))
            .collect::<Vec<_>>()
            .join("/"),
        r.off,
        r.loose,
        r.rolled
    )
}

/// The jolts at the sedan's hubs side on into a wall and corner on into a post, nothing bent or
/// knocked off (the measure the thresholds were chosen by): `AXLES_MODEL` for another model.
#[test]
#[ignore]
fn jolt_measure() {
    let model = std::env::var("AXLES_MODEL").unwrap_or("sedan".into());
    for knock in [Knock::Side, Knock::Post] {
        for mph in [5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0, 40.0, 45.0] {
            let (_, _, r) = knock_run(&model, knock, mph, true);
            println!("{}", line(&model, knock, mph, &r));
        }
    }
}

/// What the knocks do with the rule on (the speeds that bend and knock off), the sedan family:
/// `AXLES_MODELS` for others.
#[test]
#[ignore]
fn knock_measure() {
    let models = std::env::var("AXLES_MODELS").unwrap_or("sedan".into());
    for model in models.split(',') {
        for knock in [Knock::Side, Knock::Post] {
            for mph in [10.0, 15.0, 20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0] {
                let (_, _, r) = knock_run(model, knock, mph, false);
                println!("{}", line(model, knock, mph, &r));
            }
        }
    }
}

/// A game on the far floor with one player standing at `AT` + (0, 0, 8), the horde and the spiders
/// away, a `model` parked at `AT` facing +z, settled; its slot.
fn parked(model: &str) -> (Game, usize) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 60.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(AT.x, -1.0, AT.z))
                .friction(0.9),
        )
        .unwrap();
    crate::tests::smart::clear(&mut g);
    g.step();
    crate::guns::tests::put(&mut g, AT + Vec3::new(0.0, 0.0, 8.0));
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == model)
        .expect("one in the town");
    let model: &'static str = g.vehs[slot].model;
    let group = g.vehs[slot].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    let slot = g
        .spawn_vehicle(model, file, group, AT, 0.0, false, None)
        .unwrap();
    for _ in 0..90 {
        g.step();
    }
    (g, slot)
}

fn eye(g: &Game, k: usize) -> Vec3 {
    g.players[k]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map(|c| Vec3::from(c.position()) + Vec3::Y * (HEIGHT - 0.18))
        .expect("on their feet")
}

fn aim(g: &mut Game, k: usize, at: Vec3) {
    let d = at - eye(g, k);
    g.players[k].input.yaw = (-d.x).atan2(-d.z);
    g.players[k].input.pitch = d.y.atan2(d.with_y(0.0).length());
}

/// D-200: the bend's and the knock-off's jolts as the rule has them, and a side hit's speeds: the
/// sedan side on into a wall at 10 mph is untouched, at `BENT_MPH` its struck axles bend and nothing
/// comes off, at `OFF_MPH` its struck wheels come off; the far side never bends.
#[test]
fn a_side_hit_bends_an_axle_and_a_harder_one_knocks_the_wheel_off() {
    assert!(BEND_G < OFF_G);
    let (_, _, soft) = knock_run("sedan", Knock::Side, 10.0, false);
    println!("{}", line("sedan", Knock::Side, 10.0, &soft));
    let (_, _, bent) = knock_run("sedan", Knock::Side, BENT_MPH, false);
    println!("{}", line("sedan", Knock::Side, BENT_MPH, &bent));
    let (g, slot, off) = knock_run("sedan", Knock::Side, OFF_MPH, false);
    println!("{}", line("sedan", Knock::Side, OFF_MPH, &off));
    // (its left wheels are 0 and 2, its right 1 and 3: Jolt's +x is its left)
    let left = |w: usize| g.vehs[slot].wheels0[w].0.x > 0.0;
    assert!(soft.toe.iter().all(|t| t.abs() < 0.01) && !soft.off.contains(&true));
    assert!(
        (0..4).any(|w| left(w) && bent.toe[w].abs() > 0.5) && !bent.off.contains(&true),
        "bent, nothing off"
    );
    assert!(
        (0..4).all(|w| left(w) || bent.toe[w].abs() < 0.01),
        "the far side straight"
    );
    assert!(off.off.contains(&true) && off.loose >= 1, "a wheel off");
    // (square into a wall it falls between the car and the wall: how far a loose wheel rolls is
    // `a_wheel_knocked_off_at_speed_rolls_on`'s)
    // (the loose wheel: a body of the tyre's size and its mass)
    let l = &g.wheels.loose[0];
    let m = g.world.body(l.body).unwrap().mass().unwrap();
    println!(
        "AXLES the loose wheel: {:.2} m by {:.2} m, {m:.1} kg",
        l.r, l.w
    );
    assert!((m - crate::axle::wheel_mass(l.r, l.w)).abs() < 0.5);
}

/// The side hit's speeds the test above holds (mph), from `knock_measure`.
const BENT_MPH: f32 = 25.0;
const OFF_MPH: f32 = 40.0;

/// D-200: a loose wheel rolls, meets things and sleeps when still; the wand takes it.
#[test]
fn a_loose_wheel_rolls_sleeps_and_the_wand_takes_it() {
    let (mut g, slot) = parked("sedan");
    // (knocked off with its hub's speed, 6 m/s ahead)
    let n = g.knock_wheel_off(slot, 0, Vec3::Z * 6.0).expect("off");
    let body = g.wheels.loose[n].body;
    let p0 = pose(&g.world, body).unwrap().0;
    let corner0 = g.wheel_now(slot, 0).unwrap().0.y;
    let mut asleep_at = None;
    for t in 0..(20.0 / DT) as u32 {
        g.step();
        if asleep_at.is_none() && g.world.body(body).is_ok_and(|b| b.is_sleeping()) {
            asleep_at = Some(t as f32 * DT);
        }
    }
    let p1 = pose(&g.world, body).unwrap().0;
    let hub = g.wheel_now(slot, 0).unwrap().0.y;
    {
        let b = g.world.body(body).unwrap();
        println!(
            "AXLES loose at 20 s: at {p1:.2?}, up {:.2}, moving {:.2?} m/s, turning {:.2?} rad/s",
            (Quat::from(b.rotation()) * Vec3::Y).y,
            Vec3::from(b.linear_velocity()),
            Vec3::from(b.angular_velocity())
        );
    }
    println!(
        "AXLES loose: rolled {:.2} m, asleep {asleep_at:?} s on; the hub's middle {:.3} m up \
         (the wheel's was {corner0:.3}); tyre {:?}",
        (p1 - p0).with_y(0.0).length(),
        hub,
        g.vehs[slot].built.tyres[0]
    );
    assert!((p1 - p0).with_y(0.0).length() > 1.0, "it rolled");
    assert!(asleep_at.is_some(), "it slept");
    assert!(hub < corner0 - 0.1, "the corner on its hub");
    assert_eq!(g.vehs[slot].built.tyres[0], TyreState::Off);
    // the wand: grabbed from 3 m and lifted
    let stand = (p1 + Vec3::new(3.0, 0.0, 0.0)).with_y(0.0);
    crate::guns::tests::put(&mut g, stand);
    g.give_wand(0, Tool::Beam);
    for _ in 0..30 {
        g.step();
    }
    aim(&mut g, 0, p1);
    g.players[0].input.grab = true;
    for _ in 0..35 {
        g.step();
    }
    let held = g.players[0].held == Some(body);
    g.players[0].input.pitch += 0.4;
    for _ in 0..90 {
        g.step();
    }
    let rise = pose(&g.world, body).unwrap().0.y - p1.y;
    println!("AXLES the wand: held {held}, lifted {rise:.2} m");
    assert!(held && rise > 0.3);
}

/// D-200: the pull a bent axle gives (the sedan's front left toed in `BEND_MOST`, 4 s at 60 km/h
/// with the wheel straight, against a whole one), as D-25 and D-165 measured theirs.
#[test]
fn a_bent_axle_pulls() {
    let run = |bend: f32| {
        let mut r = Rig::new("sedan");
        r.by_revs = true;
        let slot = r.slot;
        if bend != 0.0 {
            r.g.bend_axle(slot, 0, bend.to_radians());
        }
        for _ in 0..90 {
            r.step(0.0, 0.0);
        }
        super::grip::to_speed(&mut r, 60.0);
        let (p0, h0, _) = r.pose();
        for _ in 0..(4.0 / DT) as u32 {
            let f = super::grip::cruise(&r, 60.0);
            r.step(f, 0.0);
        }
        let (p1, h1, _) = r.pose();
        let mut pull = (h1 - h0).to_degrees();
        while pull > 180.0 {
            pull -= 360.0;
        }
        while pull < -180.0 {
            pull += 360.0;
        }
        let left = Vec3::new(h0.cos(), 0.0, -h0.sin());
        (pull, (p1 - p0).with_y(0.0).dot(left))
    };
    let whole = run(0.0);
    let bent_in = run(crate::axle::BEND_MOST);
    let bent_out = run(-crate::axle::BEND_MOST);
    let half = run(crate::axle::BEND_MOST / 2.0);
    println!(
        "AXLES pull, 4 s at 60 km/h, wheel straight (heading turned deg left+, m left+): whole \
         {whole:.3?}; front left toed in 8 deg {bent_in:.3?}, 4 deg {half:.3?}; toed out 8 deg \
         {bent_out:.3?}"
    );
    assert!((bent_in.0 - whole.0).abs() > 2.0, "it pulls");
}

/// D-200 (the owner, Q208: "probably just knock over"): a loose sedan wheel rolled into a standing
/// zombie's shins at speeds from 2 to 16 m/s, against a 20 kg crate thrown at its chest the same:
/// knocked down, taken apart or still up.
#[test]
fn a_loose_wheel_knocks_a_zombie_down_and_kills_only_hard() {
    let mut rows = Vec::new();
    let mut first_down = None;
    let mut first_kill = None;
    for v in [2.0f32, 4.0, 6.0, 8.0, 10.0, 12.0, 13.0, 16.0] {
        for crate_too in [false, true] {
            let (mut g, slot) = parked("sedan");
            let target = AT + Vec3::new(-8.0, 0.0, 8.0);
            g.spawn_zombie(target, 0.0).expect("a zombie");
            let z = g.zombies.len() - 1;
            for _ in 0..30 {
                g.step();
            }
            let pelvis = |g: &Game| State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS];
            let start = pelvis(&g);
            let body = if crate_too {
                let b = g
                    .world
                    .create_body(
                        &Shape::new_box(oxijolt::Vec3::new(0.2, 0.2, 0.2)).unwrap(),
                        &BodySettings::new_dynamic()
                            .position(v3(start + Vec3::new(1.2, 0.35, 0.0)))
                            .mass(20.0)
                            .friction(0.6),
                    )
                    .unwrap();
                g.add_obj(Some(b), None, Vec::new());
                if let Ok(mut m) = g.world.body_mut(b) {
                    let _ = m.set_linear_velocity((Vec3::NEG_X * v).into());
                }
                b
            } else {
                let n = g.knock_wheel_off(slot, 0, Vec3::ZERO).expect("off");
                let b = g.wheels.loose[n].body;
                let r = g.wheels.loose[n].r;
                // (upright, rolling along -x at `v` toward the zombie's shins)
                let rot = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
                if let Ok(mut m) = g.world.body_mut(b) {
                    let _ = m.clear_collision_group();
                    let _ = m.set_position_and_rotation(
                        v3(Vec3::new(start.x + 1.0, r + 0.01, start.z)),
                        rot.into(),
                        oxijolt::Activation::Activate,
                    );
                    let _ = m.set_linear_velocity((Vec3::NEG_X * v).into());
                    let _ = m.set_angular_velocity((Vec3::Z * (v / r)).into());
                }
                b
            };
            let mass = g.world.body(body).unwrap().mass().unwrap();
            let (mut down, mut dead) = (false, false);
            for _ in 0..120 {
                g.step();
                if z >= g.zombies.len() || g.zombies[z].gibbed {
                    dead = true;
                    break;
                }
                down |= pelvis(&g).y < 0.55;
            }
            let what = if crate_too { "crate" } else { "wheel" };
            let out = if dead {
                "taken apart"
            } else if down {
                "knocked down"
            } else {
                "still up"
            };
            rows.push(format!(
                "{what} {mass:.0} kg at {v:.0} m/s ({:.0} mph): {out}",
                v * 2.237
            ));
            if !crate_too {
                if first_down.is_none() && (down || dead) {
                    first_down = Some(v);
                }
                if first_kill.is_none() && dead {
                    first_kill = Some(v);
                }
            }
        }
    }
    for r in &rows {
        println!("AXLES zombie: {r}");
    }
    println!(
        "AXLES zombie: the wheel first knocked one down at {first_down:?} m/s, first killed at {first_kill:?} m/s"
    );
    let (down, kill) = (
        first_down.expect("knocked down"),
        first_kill.expect("killed"),
    );
    assert!(down < kill, "it knocks one down slower than it kills");
}

/// D-200 (the owner, Q207: "i think you should have wheel in hand"): a wheel knocked off a parked
/// sedan, picked up in the left hand, carried to its hub, E held: not before `FIT_SECS`, on at it,
/// drawn to the hub meanwhile; E held with nothing in hand does nothing; the glow says "hub".
#[test]
fn a_wheel_in_hand_fitted_with_e_held() {
    let (mut g, slot) = parked("sedan");
    // (its front left: out to its left, +x)
    let n = g
        .knock_wheel_off(slot, 0, Vec3::new(2.0, 0.0, 0.0))
        .expect("off");
    let body = g.wheels.loose[n].body;
    for _ in 0..240 {
        g.step();
    }
    let lying = pose(&g.world, body).unwrap().0;
    // (E held with empty hands beside the hub: nothing)
    let hub = g.wheel_now(slot, 0).unwrap().0;
    let side = Vec3::X * 1.0;
    crate::guns::tests::put(&mut g, (hub + side).with_y(0.0));
    for _ in 0..10 {
        g.step();
    }
    aim(&mut g, 0, hub);
    g.players[0].input.eh = true;
    for _ in 0..((FIT_SECS + 1.0) / DT) as u32 {
        g.step();
    }
    g.players[0].input.eh = false;
    let empty_handed = g.vehs[slot].built.tyres[0];
    // picked up: standing a metre from it, looking at it, the left button held
    crate::guns::tests::put(&mut g, (lying + Vec3::new(1.2, 0.0, 0.0)).with_y(0.0));
    for _ in 0..10 {
        g.step();
    }
    aim(&mut g, 0, lying);
    g.players[0].input.grab = true;
    for _ in 0..30 {
        g.step();
    }
    println!("AXLES fit: the wheel lies at {lying:.2?}, the hub at {hub:.2?}");
    let carried = g.wheel_in_hands(0).is_some();
    let shown = g.players[0].held == Some(body);
    // to its hub: a metre out from it, looking at it (carried there half a metre at a time: the
    // wheel lets go of a hand put more than `HAND_SNAG` from it at once, and the sedan made 1.1
    // times its size, carscale, had its wheel lie 4.6 m out from its hub)
    let from = lying + Vec3::new(1.2, 0.0, 0.0);
    let to = hub + side;
    let n = ((to - from).with_y(0.0).length() / 0.5).ceil().max(1.0) as usize;
    for i in 1..=n {
        crate::guns::tests::put(&mut g, from.lerp(to, i as f32 / n as f32).with_y(0.0));
        for _ in 0..10 {
            aim(&mut g, 0, hub);
            g.step();
        }
    }
    for _ in 0..40 {
        aim(&mut g, 0, hub);
        g.step();
    }
    let seen = g.usable(0);
    let glow = g.use_json(0, seen);
    let far0 = pose(&g.world, body).unwrap().0.distance(hub);
    g.players[0].input.eh = true;
    let mut on_at = None;
    let mut half = (0.0, f32::NAN);
    for t in 0..((FIT_SECS + 1.0) / DT) as u32 {
        aim(&mut g, 0, hub);
        g.step();
        if t == (FIT_SECS / 2.0 / DT) as u32 {
            half = (
                g.fit_progress(0).unwrap_or(0.0),
                pose(&g.world, body).map_or(f32::NAN, |p| p.0.distance(hub)),
            );
        }
        if on_at.is_none() && g.vehs[slot].built.tyres[0] == TyreState::Whole {
            on_at = Some((t + 1) as f32 * DT);
        }
    }
    g.players[0].input.eh = false;
    g.players[0].input.grab = false;
    g.step();
    println!(
        "AXLES fit: empty-handed E held {:.0} s left it {empty_handed:?}; carried {carried} (sent as \
         held {shown}); at the hub E would {seen:?}, glow {}; the wheel {far0:.2} m from the hub, \
         half way {:.2} along and {:.2} m from it; on at {on_at:?} s; loose wheels left {}; the \
         hands {:?}",
        FIT_SECS + 1.0,
        glow["k"],
        half.0,
        half.1,
        g.wheels.loose.len(),
        g.players[0].held
    );
    assert_eq!(
        empty_handed,
        TyreState::Off,
        "nothing in hand, nothing fitted"
    );
    assert!(carried && shown, "carried, and everyone sees it held");
    assert_eq!(seen, Some(usable::Use::Wheel { slot, wheel: 0 }));
    assert_eq!(glow["k"], "hub");
    assert!(half.0 > 0.4 && half.0 < 0.6, "half way at half time");
    assert!(half.1 < far0, "drawn to the hub");
    let t = on_at.expect("fitted");
    assert!((t - FIT_SECS).abs() < 0.1, "on at {t}");
    assert!(g.wheels.loose.is_empty() && g.players[0].held.is_none());
    // (the corner up on its wheel again)
    for _ in 0..60 {
        g.step();
    }
    let up = g.wheel_now(slot, 0).unwrap().0.y;
    println!(
        "AXLES fit: the wheel's middle {up:.3} m up after (the hub's was {:.3})",
        hub.y
    );
    assert!(up > hub.y + 0.1);
}

/// D-200 (the owner, Q207: "repair bay can fix with a new wheel"): a sedan with a wheel knocked off
/// and another axle bent, set down in the auto shop's repair bay: worn, made new once, every tyre
/// whole and no axle bent; the old wheel still lies where it fell.
#[test]
fn the_repair_bay_fits_a_new_wheel_and_straightens_an_axle() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    for _ in 0..30 {
        g.step();
    }
    let shop = g.city.shop.clone().expect("an auto shop");
    let bay = Vec3::new(
        (shop.repair[0] + shop.repair[2]) / 2.0,
        0.15,
        (shop.repair[1] + shop.repair[3]) / 2.0,
    );
    let slot = super::set_down(&mut g, "sedan", bay, 90.0);
    for _ in 0..60 {
        g.step();
    }
    g.bend_axle(slot, 1, 6f32.to_radians());
    g.knock_wheel_off(slot, 2, Vec3::ZERO).expect("off");
    let worn = g.worn(slot);
    let mut fixed = 0;
    for _ in 0..600 {
        g.events.clear();
        g.step();
        fixed += g.events.iter().filter(|e| e["k"] == "repaired").count();
    }
    let left = g.wheels.loose.len();
    println!(
        "AXLES bay: worn {worn}; repaired {fixed} time(s) in 10 s; tyres after {:?}; bent after {}; \
         loose wheels lying {left}",
        g.vehs[slot].built.tyres,
        g.vehs[slot].axles.bent()
    );
    assert!(worn && fixed == 1);
    assert!(
        g.vehs[slot]
            .built
            .tyres
            .iter()
            .all(|t| *t == TyreState::Whole)
    );
    assert!(!g.vehs[slot].axles.bent());
    assert_eq!(left, 1, "the old wheel lies there still");
}

/// D-200: a wheel knocked off a car going along rolls on as it spun: the sedan at 40 km/h on the
/// fishtail pad, its front left wheel knocked off with its hub's speed: its tread's slip against
/// the road just after (m/s), how far it rolled in 3 s and whether it was still up.
#[test]
fn a_wheel_knocked_off_at_speed_rolls_on() {
    let mut r = Rig::new("sedan");
    r.by_revs = true;
    let slot = r.slot;
    super::grip::to_speed(&mut r, 40.0);
    let v =
        r.g.world
            .body(r.g.vehs[slot].built.chassis)
            .map(|b| Vec3::from(b.linear_velocity()))
            .unwrap();
    let n = r.g.knock_wheel_off(slot, 0, v).expect("off");
    let body = r.g.wheels.loose[n].body;
    let rad = r.g.wheels.loose[n].r;
    let p0 = pose(&r.g.world, body).unwrap().0;
    r.g.step();
    let slip = {
        let b = r.g.world.body(body).unwrap();
        let (lv, av) = (
            Vec3::from(b.linear_velocity()),
            Vec3::from(b.angular_velocity()),
        );
        (lv + av.cross(Vec3::NEG_Y * rad)).with_y(0.0).length()
    };
    let mut up_at_end = false;
    for _ in 0..(3.0 / DT) as u32 {
        r.g.step();
        let (_, q) = pose(&r.g.world, body).unwrap();
        up_at_end = (q * Vec3::Y).y.abs() < 0.5;
    }
    let p1 = pose(&r.g.world, body).unwrap().0;
    println!(
        "AXLES at speed: off at {:.1} m/s; its tread slipping {slip:.2} m/s just after; rolled \
         {:.1} m in 3 s; still up {up_at_end}",
        v.length(),
        (p1 - p0).with_y(0.0).length()
    );
    assert!(slip < v.length() * 0.3, "it rolls, not skids");
    assert!((p1 - p0).with_y(0.0).length() > 10.0, "it rolled on");
}

/// Softcar2-on's probe: the sedan's front left knocked off as `a_wheel_in_hand_fitted_with_e_held`
/// does it, the loose wheel's place and speed, the chassis's speed and any of the car's wheels
/// standing on it, by tick (`PLAY_CAGE=0` plain).
#[test]
#[ignore = "a measure: cargo test -p play --release axles_knock_probe -- --ignored --nocapture"]
fn axles_knock_probe() {
    let (mut g, slot) = parked("sedan");
    let n = g
        .knock_wheel_off(slot, 0, Vec3::new(2.0, 0.0, 0.0))
        .expect("off");
    let body = g.wheels.loose[n].body;
    let hub = g.wheel_now(slot, 0).map(|h| h.0);
    for t in 0..240 {
        g.step();
        if t < 12 || t % 20 == 19 {
            let (p, _) = pose(&g.world, body).unwrap();
            let v = g
                .world
                .body(body)
                .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
            let c = g
                .world
                .body(g.vehs[slot].built.chassis)
                .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
            if let gmat::vehicle::Ride::Car(id) = g.vehs[slot].built.vehicle
                && let Ok(c) = g.world.vehicle(id)
            {
                for (w, s) in c.wheels().iter().enumerate() {
                    if let Some(ct) = s.contact.as_ref()
                        && ct.body == body
                    {
                        println!("KNOCKPROBE t {t}: the car's wheel {w} stands on the loose wheel");
                    }
                }
            }
            println!(
                "KNOCKPROBE caged {} t {t}: wheel at {p:.2?} going {v:.2?}, chassis going {c:.2?} (hub {hub:.2?})",
                g.cage_of(slot).is_some()
            );
        }
    }
}
