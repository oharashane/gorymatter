//! The robots' traffic and what they answer (D-191): police cars and bikes about their business,
//! through or round, a robot pulled out, caught in a car and jailed, bubbled and towed by a bike
//! (D-194), a bail-out, termination's cabs, a gate fight with a player in it, the cost.
//! The measures are ignored and print (`POLICE ...`); the tests assert.

use super::*;
use crate::base::Task;
use crate::police::{Job, Kind, Way};
use crate::trooper::Life;

/// The town with its base and the robots' traffic (`cars`, `bikes`), `n` players joined at the
/// start, the horde and spiders away, the first step taken.
pub(crate) fn town(n: usize, cars: usize, bikes: usize) -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.base.on = true;
    g.police.on = true;
    g.police.want = Some((cars, bikes));
    for _ in 0..n {
        let (tx, rx) = mpsc::channel();
        drop(rx);
        g.join(tx);
    }
    crate::tests::smart::clear(&mut g);
    g.smart_tune.telepathy = true;
    g.step();
    g
}

/// Unit `u`'s car set where the town as made starts it (on the south edge street's lane, facing
/// east, 34 m in from the west street) wherever the town's turn has that (D-180's stage 4b: the
/// police start on a stretch of their roads drawn in the world's order, so a turned town starts
/// them elsewhere); left where it is in the town as made.
pub(crate) fn start_as_made(g: &mut Game, u: usize) {
    let town = g.city.sites.town_site();
    if town.is_home() {
        return;
    }
    // (made again there as the server makes a unit, its robot at its wheel)
    let at = town.point(Vec3::new(-86.1, 0.0, -120.0));
    g.make_unit(u, at, town.heading(90.0))
        .expect("the unit made again");
    g.step();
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

fn chassis_at(g: &Game, slot: usize) -> Vec3 {
    g.body_at(g.vehs[slot].built.chassis)
}

fn mph(ms: f32) -> f32 {
    ms * 2.236_94
}

/// Every unit drives about town on its own business for 90 s: it gets somewhere, stays upright
/// and keeps its robot; the cars' robots are drawn black (kind 3 in the snapshot).
#[test]
fn the_robots_drive_about_town() {
    let mut g = town(1, 2, 2);
    assert_eq!(g.police.units.len(), 4);
    let slots: Vec<usize> = g.police.units.iter().map(|u| u.slot.unwrap()).collect();
    let from: Vec<Vec3> = slots.iter().map(|&s| chassis_at(&g, s)).collect();
    let mut fastest = vec![0.0f32; slots.len()];
    for _ in 0..(90.0 / DT) as usize {
        g.players[0].input = Input::default();
        g.step();
        for (i, &s) in slots.iter().enumerate() {
            let v = g
                .world
                .body(g.vehs[s].built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
            fastest[i] = fastest[i].max(v);
        }
        // (`POLICE_TRACE=K`: unit K's place, speed and what of a vehicle's is within 4 m of it,
        // each second)
        if let Some(k) = std::env::var("POLICE_TRACE")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|&k| k < slots.len())
            && g.tick % 60 == 0
        {
            let s = slots[k];
            let at = chassis_at(&g, s);
            let v = g
                .world
                .body(g.vehs[s].built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
            let near: Vec<String> = g
                .vehs
                .iter()
                .enumerate()
                .filter(|(j, o)| {
                    *j != s
                        && g.world
                            .body(o.built.chassis)
                            .is_ok_and(|b| Vec3::from(b.position()).distance(at) < 6.0)
                })
                .map(|(j, o)| {
                    format!(
                        "{} {j}{} {:.1} m",
                        o.model,
                        if g.cage_of(j).is_some() { " caged" } else { "" },
                        chassis_at(&g, j).distance(at)
                    )
                })
                .collect();
            println!(
                "POLICETRACE {:.0} s unit {k} at ({:.1}, {:.1}) {v:.1} m/s driven {:.0} m; near {near:?}",
                g.tick as f32 * DT,
                at.x,
                at.z,
                g.police.units[k].driven
            );
        }
    }
    let snap = g.robots_sent();
    let black = (0..snap[0] as usize).filter(|_| true).count();
    for (i, u) in g.police.units.iter().enumerate() {
        let s = slots[i];
        let up = pose(&g.world, g.vehs[s].built.chassis).map_or(0.0, |(_, r)| (r * Vec3::Y).y);
        println!(
            "POLICE ABOUT unit {i} ({:?}, {}): drove {:.0} m, {} places reached, fastest {:.1} m/s ({:.0} mph), {:.0} m from where it began, upright {up:.2}, gone {:?}, through {} round {} braked {}, bike stood up again {}, walked back {}",
            u.kind,
            u.model,
            u.driven,
            u.reached,
            fastest[i],
            mph(fastest[i]),
            chassis_at(&g, s).distance(from[i]),
            u.gone,
            u.throughs,
            u.rounds,
            u.brakes,
            u.bike_ups,
            u.bike_backs
        );
    }
    println!("POLICE ABOUT robots drawn {black}");
    for (i, u) in g.police.units.iter().enumerate() {
        assert!(u.gone.is_none(), "unit {i} lost its vehicle");
        assert!(u.driven > 200.0, "unit {i} drove {:.0} m", u.driven);
        assert_eq!(u.job, Job::Business);
        if u.kind == Kind::Car {
            let id = u.robot.expect("a robot at its wheel");
            assert!(
                g.robots
                    .list
                    .iter()
                    .any(|r| r.id == id && matches!(r.role, crate::robot::Role::Police))
            );
        } else {
            assert!(g.vehs[slots[i]].built.ridden(), "bike {i} lost its rider");
        }
        // (its robot drawn at its controls in its own body, D-191's addition)
        assert_eq!(u.shown.len(), h::PART_COUNT, "unit {i}'s robot drawn");
    }
    // (nobody wanted: nobody chased)
    assert!(g.base.wanted.is_empty());
}

/// The bikes alone, longer (`BIKE_SECS`, 240 unless given; `BIKES` of them, 4): how often each goes
/// down (stood up again), is walked back, or loses its robot.
#[test]
#[ignore = "a measure: cargo test -p play --release bikes_measured -- --ignored --nocapture"]
fn bikes_measured() {
    let secs: f32 = std::env::var("BIKE_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(240.0);
    let n: usize = std::env::var("BIKES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4);
    let mut g = town(1, 0, n);
    for _ in 0..(secs / DT) as usize {
        g.players[0].input = Input::default();
        g.step();
    }
    let (mut ups, mut backs, mut lost, mut driven) = (0, 0, 0, 0.0);
    for (i, u) in g.police.units.iter().enumerate() {
        println!(
            "POLICE BIKES unit {i}: drove {:.0} m, {} places reached, down {} walked back {}, gone {:?}",
            u.driven, u.reached, u.bike_ups, u.bike_backs, u.gone
        );
        ups += u.bike_ups;
        backs += u.bike_backs;
        lost += u.gone.is_some() as u32;
        driven += u.driven;
    }
    println!(
        "POLICE BIKES {n} bikes {secs:.0} s: {:.1} km ridden, down {ups}, walked back {backs}, robots thrown off {lost}",
        driven / 1000.0
    );
}

/// Through or round (D-173's rule): a police car at 15 m/s with a player standing in its way goes
/// through; a police motorbike goes round; with walls either side the bike brakes.
#[test]
fn a_police_car_goes_through_a_person_a_bike_goes_round() {
    let mut g = town(1, 1, 1);
    let at = Vec3::new(1000.0, 0.0, 200.0);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 200.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(at.x, -1.0, at.z))
                .friction(0.9),
        )
        .unwrap();
    let mut rows = Vec::new();
    for u in 0..2 {
        let slot = g.police.units[u].slot.unwrap();
        let p = at + Vec3::new(u as f32 * 20.0, 1.0, 0.0);
        if let Ok(mut b) = g.world.body_mut(g.vehs[slot].built.chassis) {
            b.set_position(v3(p), oxijolt::Activation::Activate);
            b.set_rotation(Quat::IDENTITY.into(), oxijolt::Activation::Activate);
        }
        put(&mut g, 0, p + Vec3::new(0.0, 0.0, 12.0));
        g.players[0].vel = Vec3::ZERO;
        let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let way = g.way_ahead(slot, p, r, Vec3::new(0.0, 0.0, 15.0));
        let mass = g.veh_mass(slot);
        println!(
            "POLICE WAY unit {u} ({:?}, {:.0} kg) at 15 m/s, a player 12 m ahead: {way:?}",
            g.police.units[u].kind, mass
        );
        rows.push(way);
    }
    assert_eq!(rows[0], Some(Way::Through));
    assert!(matches!(rows[1], Some(Way::Round { .. })), "{:?}", rows[1]);
}

/// A police car's robot pulled out (E at its door twice: open, then in): it comes out a black
/// robot after whoever did it, they are wanted, the other units come after them.
#[test]
fn a_robot_pulled_out_of_its_car_brings_the_robots() {
    let mut g = town(1, 2, 0);
    for _ in 0..60 {
        g.step();
    }
    let slot = g.police.units[0].slot.unwrap();
    // (stopped: held where it stands, the player at its driver's door looking at it)
    let door = g.police_door(0).unwrap();
    let (p, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    put(&mut g, 0, door + (door - p).with_y(0.0).normalize() * 0.3);
    let look = (p - door).with_y(0.0).normalize();
    g.players[0].input.yaw = (-look.x).atan2(-look.z);
    if let Ok(mut b) = g.world.body_mut(g.vehs[slot].built.chassis) {
        b.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, 0.0));
    }
    let id = g.players[0].id;
    g.enter_vehicle(0, slot).expect("in");
    for _ in 0..20 {
        g.step();
    }
    let t = g.police_trooper(0);
    let task = t.and_then(|t| g.troopers.list[t].brain.as_deref().map(|b| b.task));
    println!(
        "POLICE PULLED: wanted {}, robot out {:?} {task:?}, unit 0 gone {:?}, unit 1 {:?}, log {:?}",
        g.base.wanted.contains_key(&id),
        t,
        g.police.units[0].gone,
        g.police.units[1].job,
        g.base.log.last()
    );
    assert!(g.base.wanted.contains_key(&id));
    assert!(matches!(task, Some(Task::Chase { who }) if who == id));
    assert!(g.police.units[0].gone.is_some());
    for _ in 0..30 {
        g.step();
    }
    assert_eq!(g.police.units[1].job, Job::Chase { who: id });
}

/// Wanted and stopped in a car: a police car comes, its robot gets out, pulls them out, makes its
/// bubble round them, walks it to its car, tows it to the base and floats it into a cell (D-194).
#[test]
#[ignore = "a measure (minutes): cargo test -p play --release caught_in_a_car -- --ignored --nocapture"]
fn caught_in_a_car_and_jailed() {
    let mut g = town(1, 1, 0);
    g.police.no_bail = true;
    let slot_p = g.police.units[0].slot.unwrap();
    let pp = chassis_at(&g, slot_p);
    // a sedan on the road 60 m on from the police car, the player at its wheel
    let s0 = (0..g.vehs.len())
        .find(|&s| g.vehs[s].model == "sedan")
        .unwrap();
    let (r, f) = {
        let (_, q) = pose(&g.world, g.vehs[slot_p].built.chassis).unwrap();
        (q, q * Vec3::Z)
    };
    let _ = r;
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
    let me = chassis_at(&g, s0);
    g.provoke(id, "a test", me);
    let mut marks: Vec<(f32, String)> = Vec::new();
    let mut last = String::new();
    for i in 0..(300.0 / DT) as usize {
        g.players[0].input = Input::default();
        g.step();
        let t = g.police_trooper(0);
        let s = format!(
            "{:?} mode {} custody {:?} task {:?}",
            g.police.units[0].job,
            match g.players[0].mode {
                Mode::Walk => "walk",
                Mode::Drive { .. } => "drive",
                Mode::Ride { .. } => "ride",
                Mode::Thrown { .. } => "thrown",
                Mode::Bubble { .. } => "bubble",
                Mode::Dead { .. } => "dead",
                Mode::Beam { .. } => "beam",
            },
            g.police.units[0].custody,
            t.and_then(|t| g.troopers.list[t].brain.as_deref().map(|b| b.task))
        );
        if s != last {
            marks.push((i as f32 * DT, s.clone()));
            last = s;
        }
        if g.base.jailed.contains_key(&id) {
            break;
        }
    }
    for (t, s) in &marks {
        println!("POLICE CAUGHT {t:.1} s: {s}");
    }
    println!(
        "POLICE CAUGHT: jailed {:?}, arrests {}, bubbles in tow {}",
        g.base.jailed.get(&id),
        g.police.arrests,
        g.police.towed
    );
    assert!(g.base.jailed.contains_key(&id));
}

/// Wanted on foot on a street: a police bike rides by and makes its bubble round them (D-194; it
/// took them across the bike before, D-191, and ten presses of E broke free: the owner, 2026-11-18,
/// "pressing e or running is useless"); it tows the bubble behind it at its pace, upright, the
/// bubble keeping up; E pressed and the run held the whole time free nobody.
#[test]
fn a_police_bike_bubbles_you_and_tows_you() {
    let mut g = town(1, 0, 1);
    let slot = g.police.units[0].slot.unwrap();
    let (p, q) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    // the player on its lane 50 m ahead
    let ahead = p + q * Vec3::Z * 50.0;
    put(&mut g, 0, ahead);
    let id = g.players[0].id;
    g.provoke(id, "a test", ahead);
    let mut took = None;
    for i in 0..(40.0 / DT) as usize {
        g.players[0].input.act = g.players[0].acts;
        g.step();
        if g.police.grabs > 0 {
            took = Some(i as f32 * DT);
            break;
        }
    }
    let speed = |g: &Game| {
        g.world
            .body(g.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length())
    };
    println!(
        "POLICE GRAB: in its bubble at {took:?} s, the bike at {:.1} m/s, in a bubble {}",
        speed(&g),
        g.in_bubble(0)
    );
    assert!(took.is_some(), "never caught");
    assert!(g.in_bubble(0));
    // towed 15 s, struggling the whole way: E four times a second, the run and W held
    let p0 = g.body_at(g.vehs[slot].built.chassis);
    let (mut lag, mut fastest, mut lowest_up) = (0.0f32, 0.0f32, 1.0f32);
    for i in 0..(15.0 / DT) as usize {
        let pl = &mut g.players[0];
        if i % 15 == 0 {
            pl.input.act = pl.acts + 1;
        }
        pl.input.f = 1.0;
        pl.input.run = true;
        g.step();
        assert!(
            g.in_bubble(0),
            "still in its bubble at {:.1} s",
            i as f32 * DT
        );
        if i as f32 * DT > 2.0 {
            lag = lag.max(g.bubble_lag(id));
        }
        fastest = fastest.max(speed(&g));
        let up = pose(&g.world, g.vehs[slot].built.chassis).map_or(0.0, |(_, r)| (r * Vec3::Y).y);
        lowest_up = lowest_up.min(up);
    }
    let went = (g.body_at(g.vehs[slot].built.chassis) - p0)
        .with_y(0.0)
        .length();
    let shown = g.police.units[0].shown.len();
    println!(
        "POLICE GRAB: 15 s in tow, the bike went {went:.1} m, at most {fastest:.1} m/s ({:.0} mph), upright at least {lowest_up:.2}, the bubble lagging at most {lag:.2} m, its robot drawn in {shown} parts",
        mph(fastest)
    );
    assert!(went > 40.0, "towed on");
    assert!(lowest_up > 0.5, "the bike stayed up");
    assert!(lag < crate::bubble::BRAKE, "the bubble kept up");
    assert_eq!(
        shown,
        h::PART_COUNT,
        "its robot drawn astride in its own body"
    );
}

/// Wanted on foot in the road ahead of a police car that bails: its robot out at speed, the car
/// rolling on with its gas held.
#[test]
fn a_robot_bails_out_and_its_car_rolls_on() {
    let mut g = town(1, 1, 0);
    g.police.always_bail = true;
    start_as_made(&mut g, 0);
    let slot = g.police.units[0].slot.unwrap();
    let (p, q) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let ahead = p + q * Vec3::Z * 70.0;
    put(&mut g, 0, ahead);
    let id = g.players[0].id;
    g.provoke(id, "a test", ahead);
    let mut bailed = None;
    for i in 0..(30.0 / DT) as usize {
        g.step();
        if bailed.is_none() && g.police.bails > 0 {
            bailed = Some((i as f32 * DT, chassis_at(&g, slot)));
            break;
        }
    }
    println!("POLICE BAIL: {bailed:?}");
    let Some((_, at)) = bailed else {
        panic!("never bailed");
    };
    for _ in 0..(2.0 / DT) as usize {
        g.step();
    }
    let rolled = chassis_at(&g, slot).distance(at);
    let t = g.police_trooper(0);
    println!(
        "POLICE BAIL: the car went on {rolled:.1} m in 2 s; its robot out {t:?}, the player {}",
        if matches!(g.players[0].mode, Mode::Dead { .. }) {
            "dead"
        } else {
            "alive"
        }
    );
    assert!(rolled > 5.0);
    assert!(t.is_some());
}

/// Targeted for termination with the cabs about: a cab is taken over and driven at them.
#[test]
fn termination_takes_over_a_cab() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.base.on = true;
    g.police.on = true;
    g.cabs.on = true;
    g.police.want = Some((0, 0));
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    g.step();
    let id = g.players[0].id;
    g.doom(id, "a test");
    let me = g.base_player_at(0).unwrap();
    let mut took = None;
    for i in 0..(5.0 / DT) as usize {
        g.step();
        if let Some(h) = g.police.hijacks.first() {
            took = Some((i as f32 * DT, h.slot));
            break;
        }
    }
    println!("POLICE HIJACK: {took:?}");
    let (_, slot) = took.expect("a cab taken over");
    let d0 = chassis_at(&g, slot).distance(me);
    for _ in 0..(10.0 / DT) as usize {
        g.players[0].input = Input::default();
        g.step();
    }
    let d1 = chassis_at(&g, slot).distance(g.base_player_at(0).unwrap_or(me));
    println!(
        "POLICE HIJACK: the {} {d0:.0} m off, 10 s later {d1:.0} m; the player {}",
        g.vehs[slot].model,
        if matches!(g.players[0].mode, Mode::Dead { .. }) {
            "dead"
        } else {
            "alive"
        }
    );
    assert!(d1 < d0 || matches!(g.players[0].mode, Mode::Dead { .. }));
}

/// A horde let in at the gate with a player standing among the guards: the guards' blows at the
/// zombies, and whether the player is met by one (the owner: "not really care if they
/// accidentally kill them").
#[test]
#[ignore = "a measure: cargo test -p play --release gate_fight_measured -- --ignored --nocapture"]
fn gate_fight_measured() {
    let n: usize = std::env::var("HORDE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8);
    let secs: f32 = std::env::var("GATE_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60.0);
    for run in 0..3 {
        let mut g = town(1, 0, 0);
        let b = g.city.base.clone().unwrap();
        let (gate, out, _) = b.gates[0];
        // the player between the gate guards, a step out from their line
        let me =
            b.posts[0].0 + (b.posts[1].0 - b.posts[0].0) * (0.35 + 0.15 * run as f32) + out * 0.8;
        put(&mut g, 0, me);
        for _ in 0..60 {
            g.step();
        }
        let mut zs = Vec::new();
        for i in 0..n {
            let across = Vec3::new(-out.z, 0.0, out.x);
            let at =
                gate + out * (9.0 + (i / 4) as f32 * 1.5) + across * ((i % 4) as f32 - 1.5) * 1.6;
            let feet = Vec3::new(at.x, g.floor_at(at.x, at.z, 2.0), at.z);
            let yaw = (-out).x.atan2(-out.z);
            g.spawn_zombie_of(0, feet, yaw).expect("a zombie");
            zs.push(g.zombies.len() - 1);
        }
        let mut died = None;
        let mut was_up = vec![true; zs.len()];
        let (mut falls, mut by_robot) = (0, 0);
        for i in 0..(secs / DT) as usize {
            g.players[0].input = Input::default();
            g.step();
            // (each zombie's falls, and whether a robot was within reach of it as it went down)
            for (n, &z) in zs.iter().enumerate() {
                if z >= g.zombies.len() || !g.zombie_alive(z) {
                    continue;
                }
                let head = g.zombie_head(z);
                let up = head.y > 0.9;
                if was_up[n] && !up {
                    falls += 1;
                    let pel = g.body_at(g.zombies[z].body.parts[h::PELVIS]);
                    let robot = g
                        .troopers
                        .list
                        .iter()
                        .map(|t| {
                            g.body_at(t.body.parts[h::PELVIS])
                                .with_y(0.0)
                                .distance(pel.with_y(0.0))
                        })
                        .fold(f32::MAX, f32::min);
                    let other = zs
                        .iter()
                        .filter(|&&o| o != z && o < g.zombies.len() && g.zombie_alive(o))
                        .map(|&o| {
                            g.body_at(g.zombies[o].body.parts[h::PELVIS])
                                .with_y(0.0)
                                .distance(pel.with_y(0.0))
                        })
                        .fold(f32::MAX, f32::min);
                    let me = g
                        .base_player_at(0)
                        .map_or(f32::MAX, |f| f.with_y(0.0).distance(pel.with_y(0.0)));
                    if robot < 1.0 {
                        by_robot += 1;
                    }
                    println!(
                        "POLICE GATE run {run} at {:.1} s: zombie {n} down, a robot {robot:.2} m off, another zombie {other:.2} m, the player {me:.2} m",
                        i as f32 * DT
                    );
                }
                was_up[n] = up;
            }
            if died.is_none() && matches!(g.players[0].mode, Mode::Dead { .. }) {
                died = Some(i as f32 * DT);
            }
            if (i + 1) % (10.0 / DT) as usize == 0 {
                let alive = zs
                    .iter()
                    .filter(|&&z| z < g.zombies.len() && g.zombie_alive(z))
                    .count();
                let guards: Vec<String> = (0..g.troopers.list.len())
                    .filter(|&t| {
                        matches!(
                            g.troopers.list[t].brain.as_deref().map(|b| b.duty),
                            Some(crate::base::Duty::Guard { at, .. }) if at.distance(gate) < 12.0
                        )
                    })
                    .map(|t| {
                        let tr = &g.troopers.list[t];
                        format!("{:?}/{:?}", tr.life, tr.brain.as_deref().map(|b| b.task))
                    })
                    .collect();
                let standing = zs
                    .iter()
                    .filter(|&&z| {
                        z < g.zombies.len() && g.zombie_alive(z) && g.zombie_head(z).y > 1.0
                    })
                    .count();
                println!(
                    "POLICE GATE run {run} at {:.0} s: {alive} going ({standing} standing), swings {} short {} heads {} parts {} trodden {}, guards {guards:?}",
                    (i + 1) as f32 * DT,
                    g.base.zombie_swings,
                    g.base.zombie_short,
                    g.base.zombie_heads,
                    g.base.zombie_parts,
                    g.base.trodden
                );
            }
        }
        let alive = zs
            .iter()
            .filter(|&&z| z < g.zombies.len() && g.zombie_alive(z))
            .count();
        let up = g
            .troopers
            .list
            .iter()
            .filter(|t| t.life == Life::Up)
            .count();
        println!(
            "POLICE GATE run {run}: {n} zombies, trodden {}, {falls} falls ({by_robot} with a robot within 1 m), {alive} still going at {secs:.0} s, heads off {}, blows at the player's body {}, met by a blow at a zombie {}, the player died {died:?}, robots up {up}",
            g.base.trodden, g.base.zombie_heads, g.base.blows, g.base.collateral
        );
    }
}

/// What the traffic costs (the step, bodies awake, bytes to a player): `POLICE_COST` steps with the
/// robots' traffic against none, the player where players start.
#[test]
#[ignore = "a measure: cargo test -p play --release police_cost -- --ignored --nocapture"]
fn police_cost() {
    let steps: usize = std::env::var("POLICE_COST")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1800);
    for round in 0..2 {
        for with in [true, false] {
            let mut g = town(1, if with { 2 } else { 0 }, if with { 2 } else { 0 });
            for _ in 0..120 {
                g.step();
            }
            let t0 = Instant::now();
            let mut awake = 0usize;
            let mut bytes = 0usize;
            for i in 0..steps {
                g.players[0].input = Input::default();
                g.step();
                awake += g.world.active_body_poses().len();
                if i % 2 == 0 {
                    bytes += g.snapshot(false).len();
                }
            }
            let ms = t0.elapsed().as_secs_f64() * 1000.0 / steps as f64;
            let full = g.snapshot(true).len();
            println!(
                "POLICE COST round {round} {}: {ms:.2} ms a step (with snapshots), {:.0} bodies awake on average, {:.1} kB/s of snapshots, a full snapshot {:.1} kB",
                if with { "with" } else { "none" },
                awake as f64 / steps as f64,
                bytes as f64 / (steps as f64 * DT as f64) / 1000.0,
                full as f64 / 1000.0
            );
        }
    }
}

/// The freeze of 2026-12-04, fourth fix: a robot's bike that tips over is stood up again after
/// `BIKE_DOWN` as it always was, but it is the same bike, not a new one (a new one each time made
/// about 95 objects a minute in an empty world): here the town's one bike is laid on its side; it
/// is up again, the same chassis, with its robot on it and no new objects, and rides on.
#[test]
fn a_tipped_police_bike_is_the_same_bike_stood_up() {
    let mut g = town(1, 0, 1);
    for _ in 0..(4.0 / DT) as usize {
        g.players[0].input = Input::default();
        g.step();
    }
    let slot = g.police.units[0].slot.expect("the bike");
    let chassis = g.vehs[slot].built.chassis;
    let (c, cr) = pose(&g.world, chassis).expect("its chassis");
    let tip = Quat::from_axis_angle(cr * Vec3::Z, 1.45);
    let on = g.vehs[slot].built.on_car();
    let bodies: Vec<BodyId> = std::iter::once(chassis)
        .chain(
            g.vehs[slot]
                .built
                .panels
                .iter()
                .zip(on)
                .filter(|(_, on)| *on)
                .map(|(p, _)| p.body),
        )
        .collect();
    for b in bodies {
        let (bp, br) = pose(&g.world, b).unwrap();
        let mut bm = g.world.body_mut(b).unwrap();
        let _ = bm.set_position(v3(c + tip * (bp - c)), oxijolt::Activation::Activate);
        let _ = bm.set_rotation((tip * br).normalize().into(), oxijolt::Activation::Activate);
        let _ = bm.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, 0.0));
    }
    let objs0 = g.objs.len();
    let ups0 = g.police.units[0].bike_ups;
    for _ in 0..(5.0 / DT) as usize {
        g.players[0].input = Input::default();
        g.step();
    }
    let ups = g.police.units[0].bike_ups - ups0;
    let slot1 = g.police.units[0].slot.expect("the bike");
    let same = g.vehs[slot1].built.chassis == chassis;
    let made = g.objs.len() - objs0;
    let up = pose(&g.world, g.vehs[slot1].built.chassis).map_or(0.0, |p| (p.1 * Vec3::Y).y);
    let ridden = g.vehs[slot1].built.ridden();
    let d0 = g.police.units[0].driven;
    for _ in 0..(10.0 / DT) as usize {
        g.players[0].input = Input::default();
        g.step();
    }
    let rode = g.police.units[0].driven - d0;
    println!(
        "POLICE BIKE UP: stood up {ups} times in 5 s; the same chassis {same}, {made} objects made, its up {up:.2}, its robot on it {ridden}; rode {rode:.0} m in the next 10 s"
    );
    assert!(ups >= 1, "not stood up");
    assert!(same, "a new bike");
    assert_eq!(made, 0, "objects made");
    assert!(ridden, "its robot is off it");
    assert!(rode > 20.0, "it rode {rode} m");
}
