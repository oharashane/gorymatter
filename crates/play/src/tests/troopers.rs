//! The black robots (D-183): their walk on the far floor, and what rounds, the sword, cars, falls
//! and blasts do to them, measured.

use super::*;
use crate::trooper::{HEAD_KILL, LIMB_OFF, Life, SWORD_BIG};
use lab::march::Style;

/// Where these measures stand: the far floor east of the town, its top at 0.
const AT: Vec3 = Vec3::new(1000.0, 0.0, 200.0);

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

/// A robot of walk `style` standing at `at` facing `yaw`, a second on.
fn robot(g: &mut Game, at: Vec3, yaw: f32, style: Style) -> usize {
    let t = g.spawn_trooper(at, yaw, style).expect("a robot");
    for _ in 0..60 {
        g.step();
    }
    t
}

fn part(g: &Game, t: usize, i: usize) -> Vec3 {
    g.body_at(g.troopers.list[t].body.parts[i])
}

fn state(g: &Game, t: usize) -> h::State {
    h::State::read(&g.world, &g.troopers.list[t].body)
}

/// D-183: each walk sent 12 m down the far floor and stopped: whether it got there on its feet,
/// in what time, and how its pelvis and head went on the way.
#[test]
fn each_walk_goes_down_the_far_floor_on_its_feet() {
    let mut rows = Vec::new();
    for st in Style::ALL {
        let mut g = floor(0);
        let t = robot(&mut g, AT, 0.0, st);
        let from = part(&g, t, h::PELVIS);
        g.troopers.list[t].route = vec![AT + Vec3::Z * 12.0];
        let (mut fell, mut arrived) = (false, None);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for i in 0..(25.0 / DT) as usize {
            g.step();
            if g.troopers.list.is_empty() || g.troopers.list[t].life != Life::Up {
                fell = true;
                break;
            }
            let p = part(&g, t, h::PELVIS);
            if i as f32 * DT > 4.0 && arrived.is_none() {
                lo = lo.min(p.y);
                hi = hi.max(p.y);
            }
            if arrived.is_none() && p.z - from.z > 11.5 {
                arrived = Some(i as f32 * DT);
            }
            if arrived.is_some_and(|a| i as f32 * DT > a + 3.0) {
                break;
            }
        }
        let went = part(&g, t, h::PELVIS).z - from.z;
        println!(
            "ROBOT WALK {:<9} fell {fell}, went {went:.2} m, 12 m in {} s, pelvis between {lo:.3} and {hi:.3} m",
            st.name,
            arrived.map_or("-".into(), |a| format!("{a:.1}"))
        );
        rows.push((st.name, fell, arrived));
    }
    let walked = rows.iter().filter(|r| !r.1 && r.2.is_some()).count();
    assert!(
        walked >= 3,
        "at least three walks down the floor on their feet: {rows:?}"
    );
}

/// D-183, the owner: "bullets do no damage (maybe knock back / disorient)". A player 6 m off
/// shooting a standing robot in the chest: a pistol's magazine, a rifle's three rounds, two shotgun
/// shells, each gun on a robot of its own: what pushed it, whether it stayed up, and nothing lost.
#[test]
fn rounds_spark_off_a_robot_and_push_it() {
    let mut rows = Vec::new();
    for (kind, shots) in [
        (guns::Kind::Pistol, 6),
        (guns::Kind::Rifle, 3),
        (guns::Kind::Shotgun, 2),
    ] {
        let mut g = floor(1);
        let t = robot(&mut g, AT, std::f32::consts::PI, Style::MARCH);
        crate::guns::tests::put(&mut g, AT + Vec3::new(0.0, 0.0, -6.0));
        g.players[0].gun = Some(guns::Gun::full(kind));
        g.players[0].slot = 1;
        for _ in 0..30 {
            g.step();
        }
        let from = part(&g, t, h::PELVIS);
        let (mut sparks, mut fastest) = (0, 0.0f32);
        let mut stayed = true;
        for _ in 0..shots {
            let chest = part(&g, t, h::CHEST);
            g.events.clear();
            crate::guns::tests::shoot_at(&mut g, chest);
            sparks += g.events.iter().filter(|e| e["k"] == "ricochet").count();
            for _ in 0..15 {
                g.step();
                if g.troopers.list.is_empty() {
                    break;
                }
                fastest = fastest.max(state(&g, t).com_velocity().length());
                stayed &= g.troopers.list[t].life == Life::Up;
            }
        }
        for _ in 0..180 {
            g.step();
            stayed &= !g.troopers.list.is_empty() && g.troopers.list[t].life == Life::Up;
        }
        let moved = (part(&g, t, h::PELVIS) - from).with_y(0.0).length();
        println!(
            "ROBOT SHOT {:?} x{shots} from 6 m: {sparks} sparks, its centre of mass at up to {fastest:.2} m/s, moved {moved:.2} m, stayed up {stayed}, limbs lost {}, wrecked {}",
            kind, g.troopers.limbs_lost, g.troopers.wrecked
        );
        rows.push((
            kind,
            sparks,
            stayed,
            g.troopers.limbs_lost,
            g.troopers.wrecked,
        ));
    }
    assert!(
        rows.iter().all(|r| r.1 > 0 && r.3 == 0 && r.4 == 0),
        "rounds spark and take nothing: {rows:?}"
    );
}

/// D-183, the owner: "only big sword hits to the head ... should kill it. and only big hits to a
/// limb should remove the limb, not typical sword hits". The blade through a robot's forearm and
/// its head at the speeds a swing reaches (D-83: 240 degrees a second is a real swing) and past
/// `SWORD_BIG`: below it a spark and a knock, above it the limb off or the robot wrecked.
#[test]
fn the_sword_takes_a_robots_limb_or_head_only_at_a_big_hit() {
    let mut rows = Vec::new();
    for speed in [3.0, 6.0, 12.0, 18.0, SWORD_BIG + 2.0, 30.0] {
        for target in [h::FOREARM_L, h::HEAD] {
            let mut g = floor(1);
            let t = robot(&mut g, AT, 0.0, Style::MARCH);
            let b = g.troopers.list[t].body.parts[target];
            let by = g.players[0].id;
            g.strike_at(b, Vec3::X, by, speed);
            for _ in 0..30 {
                g.step();
            }
            let (lost, wrecked) = (g.troopers.limbs_lost, g.troopers.wrecked);
            println!(
                "ROBOT SWORD {speed:.0} m/s through its {}: limbs lost {lost}, wrecked {wrecked}",
                h::PARTS[target].name
            );
            rows.push((speed, target, lost, wrecked));
        }
    }
    for &(speed, target, lost, wrecked) in &rows {
        let big = speed > SWORD_BIG;
        if target == h::HEAD {
            assert_eq!(wrecked > 0, big, "the head at {speed} m/s: {rows:?}");
        } else {
            assert_eq!(lost > 0, big, "the forearm at {speed} m/s: {rows:?}");
            assert_eq!(wrecked, 0, "a forearm never wrecks it: {rows:?}");
        }
    }
}

/// The vehicle model `model` set down `back` m behind `at` facing it, rolling at `kmh`.
fn rolling(g: &mut Game, model: &'static str, at: Vec3, back: f32, kmh: f32) -> usize {
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    let group = g.vehs.len() as u32 + 1;
    let slot = g
        .spawn_vehicle(model, file, group, at - Vec3::Z * back, 0.0, false, None)
        .unwrap();
    for _ in 0..30 {
        g.step();
    }
    g.rouse(slot);
    g.vehs[slot].ign.parked = false;
    g.vehs[slot].gear = 0;
    g.vehs[slot].want = 0;
    let v = &g.vehs[slot];
    let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
        .chain(v.built.panels.iter().map(|p| p.body))
        .collect();
    for b in bodies {
        if let Ok(mut b) = g.world.body_mut(b) {
            let _ = b.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, kmh / 3.6));
        }
    }
    slot
}

/// D-183: a car at speed into a standing robot knocks it down; a fast heavy truck wrecks it. Each
/// vehicle rolling into a robot standing side on: whether it went down, what came off, whether it
/// was wrecked, and the biggest jolt its head and its limbs took.
#[test]
fn vehicles_into_a_robot_measured() {
    let mut rows = Vec::new();
    for (model, kmh) in [
        ("sedan", 32.0),
        ("sedan", 48.0),
        ("sedan", 64.0),
        ("sedan", 80.0),
        ("dually", 48.0),
        ("dually", 80.0),
        ("semi", 64.0),
        ("semi", 96.0),
    ] {
        let mut g = floor(0);
        let at = AT + Vec3::Z * 20.0;
        let t = robot(&mut g, at, std::f32::consts::FRAC_PI_2, Style::MARCH);
        let before = (g.troopers.limbs_lost, g.troopers.wrecked);
        rolling(&mut g, model, at, 12.0, kmh);
        let (mut down, mut head, mut limb) = (false, 0.0f32, 0.0f32);
        for _ in 0..240 {
            g.step();
            if let Some(tr) = g.troopers.list.get(t) {
                down |= tr.life != Life::Up;
                head = head.max(tr.peak[h::HEAD]);
                limb = limb.max(
                    (0..h::PART_COUNT)
                        .filter(|&i| !matches!(i, h::PELVIS | h::ABDOMEN | h::CHEST | h::HEAD))
                        .map(|i| tr.peak[i])
                        .fold(0.0, f32::max),
                );
            }
        }
        let lost = g.troopers.limbs_lost - before.0;
        let wrecked = g.troopers.wrecked - before.1;
        println!(
            "ROBOT HIT by a {model} at {kmh:.0} km/h ({:.0} mph): down {down}, limbs lost {lost}, wrecked {wrecked}, jolts head {head:.1} limbs {limb:.1} m/s (limits {HEAD_KILL}, {LIMB_OFF})",
            kmh / 1.609
        );
        rows.push((model, kmh, down, lost, wrecked));
    }
    // (a car at a town's speed knocks it down and leaves it whole; a heavy truck at speed wrecks it)
    let sedan30 = rows.iter().find(|r| r.0 == "sedan" && r.1 == 48.0).unwrap();
    assert!(sedan30.2 && sedan30.4 == 0, "a sedan at 30 mph: {rows:?}");
    // (the owner, 2026-11-15: only a big hit to the head kills it, only a big hit to a limb takes
    // the limb: a semi at 60 mph takes limbs or wrecks it, whichever it meets)
    let semi = rows.iter().find(|r| r.0 == "semi" && r.1 == 96.0).unwrap();
    assert!(
        semi.3 + semi.4 > 0,
        "a semi at 60 mph takes limbs or wrecks it: {rows:?}"
    );
}

/// D-183: a robot dropped from heights and caught in blasts at distances: what came off, whether
/// it was wrecked, and the biggest jolts.
#[test]
fn falls_and_blasts_on_a_robot_measured() {
    for height in [3.0, 6.0, 10.0, 15.0, 25.0] {
        let mut g = floor(0);
        let t = robot(&mut g, AT + Vec3::Y * height, 0.0, Style::MARCH);
        let mut head = 0.0f32;
        let mut limb = 0.0f32;
        for _ in 0..240 {
            g.step();
            if let Some(tr) = g.troopers.list.get(t) {
                head = head.max(tr.peak[h::HEAD]);
                limb = limb.max((4..h::PART_COUNT).map(|i| tr.peak[i]).fold(0.0, f32::max));
            }
        }
        println!(
            "ROBOT FELL {height:.0} m ({:.0} ft): limbs lost {}, wrecked {}, jolts head {head:.1} limbs {limb:.1} m/s",
            height * 3.281,
            g.troopers.limbs_lost,
            g.troopers.wrecked
        );
    }
    for d in [1.0, 2.0, 3.5, 6.0] {
        let mut g = floor(0);
        let t = robot(&mut g, AT, 0.0, Style::MARCH);
        let chest = part(&g, t, h::CHEST);
        g.explode(
            chest + Vec3::new(d, -0.8, 0.0),
            CAR_BOOM,
            None,
            Cause::Other,
        );
        let mut head = 0.0f32;
        for _ in 0..120 {
            g.step();
            if let Some(tr) = g.troopers.list.get(t) {
                head = head.max(tr.peak[h::HEAD]);
            }
        }
        println!(
            "ROBOT BLAST a car's blast {d:.1} m off: limbs lost {}, wrecked {}, head jolt {head:.1} m/s",
            g.troopers.limbs_lost, g.troopers.wrecked
        );
    }
}

/// D-183: the step's cost of 1, 5 and 10 robots walking on the far floor (each its own way round
/// a square of 6 m), against none: the process's CPU a step over 10 s.
#[test]
#[ignore]
fn robots_walking_cost() {
    for n in [0usize, 1, 5, 10] {
        let mut g = floor(0);
        for i in 0..n {
            let at = AT + Vec3::new((i % 5) as f32 * 9.0, 0.0, (i / 5) as f32 * 9.0);
            let t = g
                .spawn_trooper(at, 0.0, Style::ALL[i % Style::ALL.len()])
                .expect("a robot");
            let tr = &mut g.troopers.list[t];
            tr.route = vec![
                at + Vec3::Z * 6.0,
                at + Vec3::new(6.0, 0.0, 6.0),
                at + Vec3::X * 6.0,
                at,
            ];
            tr.lap = true;
        }
        for _ in 0..120 {
            g.step();
        }
        let steps = 600;
        let c0 = super::sleep::cpu_ms();
        let w0 = Instant::now();
        for _ in 0..steps {
            g.step();
        }
        let cpu = (super::sleep::cpu_ms() - c0) / steps as f64;
        let wall = w0.elapsed().as_secs_f64() * 1000.0 / steps as f64;
        let up = g
            .troopers
            .list
            .iter()
            .filter(|t| t.life == Life::Up)
            .count();
        println!(
            "ROBOT COST {n} walking: {cpu:.2} ms CPU and {wall:.2} ms a step ({up} of {n} still up)"
        );
    }
}

/// D-183: each walk sent 14 m down the far floor with a lamp post's pole (0.09 m across, 4 m
/// tall) square in its way at 4 m and a motorbike parked across it at 9 m (fallen on its side, as
/// a riderless bike does): whether it got there on its feet, its pelvis's nearest pass of the pole,
/// and how far the pole's neighbour, the bike, was pushed.
#[test]
#[ignore = "a measure until every walk passes: cargo test -p play --release each_walk_steers -- --ignored --nocapture"]
fn each_walk_steers_round_a_post_and_a_parked_bike() {
    let mut rows = Vec::new();
    for st in Style::ALL {
        let mut g = floor(0);
        let pole = AT + Vec3::Z * 4.0;
        g.world
            .create_body(
                &Shape::new_cylinder(2.0, 0.045).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(pole.x, 2.0, pole.z))
                    .friction(0.6),
            )
            .unwrap();
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("motorbike"))).unwrap();
        tune(&mut file);
        let group = g.vehs.len() as u32 + 1;
        let bike_at = AT + Vec3::Z * 9.0;
        let slot = g
            .spawn_vehicle(
                "motorbike",
                file,
                group,
                bike_at,
                std::f32::consts::FRAC_PI_2,
                false,
                None,
            )
            .unwrap();
        // (left 3 s to fall over and lie)
        for _ in 0..(3.0 / DT) as usize {
            g.step();
        }
        let bike0 = g.body_at(g.vehs[slot].built.chassis);
        let t = robot(&mut g, AT, 0.0, st);
        g.troopers.list[t].route = vec![AT + Vec3::Z * 14.0];
        let (mut fell, mut arrived) = (false, None);
        let mut nearest = f32::MAX;
        for i in 0..(40.0 / DT) as usize {
            g.step();
            if g.troopers.list[t].life != Life::Up {
                fell = true;
                break;
            }
            let p = part(&g, t, h::PELVIS);
            nearest = nearest.min(Vec3::new(p.x - pole.x, 0.0, p.z - pole.z).length());
            if std::env::var_os("ROBOT_STEER_TRACE").is_some() && i % 15 == 0 {
                let tr = &g.troopers.list[t];
                println!(
                    "  {} t {:.2} pelvis {:.2} {:.2} steer {:.2} heading {:.2} speed {:.2} up {:.2}",
                    st.name,
                    i as f32 * DT,
                    p.x - AT.x,
                    p.z - AT.z,
                    tr.steer,
                    tr.cmd.heading,
                    tr.cmd.speed,
                    state(&g, t).upright()
                );
            }
            if arrived.is_none() && g.troopers.list[t].next >= 1 {
                arrived = Some(i as f32 * DT);
                break;
            }
        }
        let bike1 = g.body_at(g.vehs[slot].built.chassis);
        let pushed = Vec3::new(bike1.x - bike0.x, 0.0, bike1.z - bike0.z).length();
        println!(
            "steer {:<9} fell {fell} arrived {:?} nearest pass of the pole {nearest:.2} m bike pushed {pushed:.2} m (lying at y {:.2})",
            st.name,
            arrived.map(|a| (a * 10.0).round() / 10.0),
            bike0.y
        );
        rows.push((st.name, fell, arrived, nearest, pushed));
    }
    for (name, fell, arrived, nearest, pushed) in rows {
        assert!(!fell, "{name} fell steering round the post and the bike");
        assert!(arrived.is_some(), "{name} did not get past them");
        assert!(
            nearest > 0.3,
            "{name} walked into the post ({nearest:.2} m)"
        );
        assert!(pushed < 0.3, "{name} walked into the bike ({pushed:.2} m)");
    }
}

/// D-183 and D-186 (the hills agent's measure): each walk sent 12 m up and 12 m down a floor sloping
/// `HILLS_SLOPE` (4.5%, the hills' steepest) and on the level, as above.
#[test]
#[ignore = "a measure: cargo test -p play --release robots_on_a_slope -- --ignored --nocapture"]
fn robots_on_a_slope() {
    let slope: f32 = std::env::var("HILLS_SLOPE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.045);
    slope_runs(&[("level", 0.0), ("up", slope), ("down", -slope)]);
}

/// D-183 and D-186: the hills as dev has them (1 m, the owner: "let's try 1m for now"; their
/// steepest about 2.3%): each walk 12 m up such a slope and 12 m down it on its feet, its feet
/// pitched to the ground (`march::GENTLE`; held level, at 2% one walk of five fell).
#[test]
fn each_walk_holds_on_the_hills() {
    for (name, way, fell, arrived) in slope_runs(&[("up", 0.023), ("down", -0.023)]) {
        assert!(!fell, "{name} fell walking {way} a 2.3% slope");
        assert!(arrived, "{name} did not get 12 m {way} a 2.3% slope");
    }
}

/// Each walk 12 m along a floor rising `rise` a metre, for each of `ways`: its name, the way,
/// whether it fell and whether it arrived.
fn slope_runs(ways: &[(&'static str, f32)]) -> Vec<(&'static str, &'static str, bool, bool)> {
    let mut rows = Vec::new();
    let at = AT + Vec3::X * 500.0;
    for st in Style::ALL {
        for &(way, rise) in ways {
            let mut g = floor(0);
            // (a floor of its own beside the far floor's, rising along +z by `rise`)
            let th = rise.atan();
            let q = Quat::from_rotation_x(-th);
            let n = q * Vec3::Y;
            let c = at - n * 1.0;
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 60.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(RVec3::new(c.x, c.y, c.z))
                        .rotation(q.into())
                        .friction(0.9),
                )
                .unwrap();
            let t = robot(&mut g, at + Vec3::Y * 0.02, 0.0, st);
            let up_at_start = !g.troopers.list.is_empty() && g.troopers.list[t].life == Life::Up;
            let from = part(&g, t, h::PELVIS);
            g.troopers.list[t].route = vec![at + Vec3::new(0.0, 12.0 * rise, 12.0)];
            let (mut fell, mut arrived) = (false, None);
            let mut fell_at = (0.0f32, 0.0f32);
            for i in 0..(25.0 / DT) as usize {
                g.step();
                if g.troopers.list.is_empty() || g.troopers.list[t].life != Life::Up {
                    fell = true;
                    fell_at = (i as f32 * DT, part(&g, t, h::PELVIS).z - from.z);
                    break;
                }
                let p = part(&g, t, h::PELVIS);
                if arrived.is_none() && p.z - from.z > 11.5 {
                    arrived = Some(i as f32 * DT);
                    break;
                }
            }
            let went = if fell {
                f32::NAN
            } else {
                part(&g, t, h::PELVIS).z - from.z
            };
            println!(
                "ROBOT SLOPE {:<9} {way:<5} ({:.1}%): up at the start {up_at_start}; fell {fell} (at {:.1} s, {:.1} m along); went {went:.2} m, 12 m in {} s",
                st.name,
                rise * 100.0,
                fell_at.0,
                fell_at.1,
                arrived.map_or("-".into(), |a| format!("{a:.1}"))
            );
            rows.push((st.name, way, fell, arrived.is_some()));
        }
    }
    rows
}

/// D-183: the two types of one style: a trooper and an enforcer side by side, the same body to the
/// physics (parts, masses, joints), each drawn with its own meshes, each walking 6 m on its feet.
#[test]
fn a_trooper_and_an_enforcer_differ_only_in_look() {
    use crate::trooper::Kind;
    let mut g = floor(0);
    let a = g
        .spawn_trooper_as(AT, 0.0, Style::MARCH, Kind::Trooper)
        .expect("a trooper");
    let d = g
        .spawn_trooper_as(AT + Vec3::X * 4.0, 0.0, Style::MARCH, Kind::Enforcer)
        .expect("an enforcer");
    let (sa, sd) = (
        g.troopers.list[a].body.spec.clone(),
        g.troopers.list[d].body.spec.clone(),
    );
    assert_eq!(sa.mass, sd.mass);
    for i in 0..h::PART_COUNT {
        assert_eq!(sa.parts[i].mass_fraction, sd.parts[i].mass_fraction);
        assert_eq!(sa.parts[i].joint, sd.parts[i].joint);
    }
    let mesh = |t: usize| g.objs[g.troopers.list[t].objs[h::HEAD]].parts[0].dims[0];
    assert_ne!(mesh(a), mesh(d), "each its own mesh");
    let from = [part(&g, a, h::PELVIS), part(&g, d, h::PELVIS)];
    g.troopers.list[a].route = vec![from[0] + Vec3::Z * 6.0];
    g.troopers.list[d].route = vec![from[1] + Vec3::Z * 6.0];
    for _ in 0..(14.0 / DT) as usize {
        g.step();
    }
    for (k, t) in [a, d].into_iter().enumerate() {
        let went = part(&g, t, h::PELVIS).z - from[k].z;
        println!(
            "ROBOT KIND {:?}: up {}, went {went:.2} m",
            g.troopers.list[t].kind,
            g.troopers.list[t].life == Life::Up
        );
        assert_eq!(g.troopers.list[t].life, Life::Up);
        assert!(went > 5.0, "it walked ({went:.2} m)");
    }
}
