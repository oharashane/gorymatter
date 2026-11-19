//! The school bus (D-111).

use super::*;
use std::collections::VecDeque;

/// A game with player 0 at the wheel of a fresh bus (as the game tunes it), its engine running,
/// at one end of a floor 3 km long and 300 m wide, facing along it, a second in; its slot.
fn in_the_bus() -> (Game, usize) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, _rx) = mpsc::channel();
    std::mem::forget(_rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(150.0, 1.0, 1500.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(1000.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    // (the lot's bus is made at the first step, D-110's way)
    g.step();
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "bus")
        .expect("the lot's bus");
    let group = g.vehs[slot].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("bus"))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    g.spawn_vehicle(
        "bus",
        file,
        group,
        Vec3::new(1000.0, 0.0, -1400.0),
        0.0,
        false,
        None,
    )
    .unwrap();
    for _ in 0..30 {
        g.step();
    }
    g.enter_running(0, slot).expect("in it");
    for _ in 0..30 {
        g.step();
    }
    (g, slot)
}

/// Another player standing in bus `slot` at `at` (its frame: x across, + its left; z along, + its
/// nose; on its floor), facing its back; their index.
fn board(g: &mut Game, slot: usize, at: Vec3) -> usize {
    let (tx, _rx) = mpsc::channel();
    std::mem::forget(_rx);
    g.join(tx);
    let k = g.players.len() - 1;
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let feet = p + r * Vec3::new(at.x, 0.19, at.z);
    let cid = g.players[k].character.unwrap();
    let _ = g.world.character_mut(cid).unwrap().set_position(v3(feet));
    let _ = g.world.refresh_character_contacts(cid, &QueryFilter::new());
    let fwd = r * Vec3::Z;
    // (the walk's forward is (-sin yaw, 0, -cos yaw): facing the bus's back is facing along -nose)
    g.players[k].input.yaw = fwd.x.atan2(fwd.z);
    g.players[k].vel = Vec3::ZERO;
    k
}

/// The bus's speed along its nose, m/s, and its turn rate about the up, rad/s.
fn motion(g: &Game, slot: usize) -> (f32, f32) {
    let b = g.world.body(g.vehs[slot].built.chassis).unwrap();
    let r = Quat::from(b.rotation());
    (
        Vec3::from(b.linear_velocity()).dot(r * Vec3::Z),
        Vec3::from(b.angular_velocity()).y,
    )
}

/// Where player `k` stands in bus `slot`'s frame (m).
fn in_bus(g: &Game, slot: usize, k: usize) -> Vec3 {
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let feet = Vec3::from(
        g.world
            .character(g.players[k].character.unwrap())
            .unwrap()
            .position(),
    );
    r.inverse() * (feet - p)
}

/// One tick of the driver (player 0) holding `kmh` with the wheel at `steer`: the gas or the
/// brake by how far the speed is off, a paddle up at 85% of the redline (off the gas for it).
fn hold(g: &mut Game, slot: usize, kmh: f32, steer: f32, wait: &mut u32) {
    let (speed, _) = motion(g, slot);
    let v = &g.vehs[slot];
    let redline = v.file.engine.rpm[1];
    let top = v.file.gearbox.ratios.len() as i32;
    let ratio = v.file.gearbox.ratios[(v.gear.max(1) - 1) as usize];
    let road = speed.abs() / v.file.wheels.radius * ratio * v.file.gearbox.final_ratio * 60.0
        / std::f32::consts::TAU;
    let off = kmh / 3.6 - speed;
    let mut f = (off * 2.0).clamp(-1.0, 1.0);
    *wait = wait.saturating_sub(1);
    if road > 0.85 * redline && v.gear < top && *wait == 0 {
        g.players[0].input.ups += 1;
        *wait = 40;
    }
    if *wait > 34 {
        f = 0.0;
    }
    g.players[0].input.f = f;
    g.players[0].input.s = steer;
    g.step();
}

/// Riders standing in the aisle through a drive: pulling away to 40 km/h, 10 s straight, 10 s
/// turning at `BUS_STEER` (0.3 unless set), then a hard stop from 30.
#[test]
#[ignore = "a measure: cargo test -p play --release bus_riders_probe -- --ignored --nocapture"]
fn bus_riders_probe() {
    let steer: f32 = std::env::var("BUS_STEER")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.3);
    let (mut g, slot) = in_the_bus();
    // (BUS_SHUT: its folding door shut, as a driver drives)
    if std::env::var("BUS_SHUT").is_ok() {
        g.bus_doors(slot, false);
    }
    let a = board(&mut g, slot, Vec3::new(0.0, 0.0, -1.0));
    let b = board(&mut g, slot, Vec3::new(0.0, 0.0, -4.0));
    for _ in 0..30 {
        g.step();
    }
    let start = [in_bus(&g, slot, a), in_bus(&g, slot, b)];
    println!("standing at {:.3?}", start);
    let mut wait = 0;
    let mut t = 0;
    // up to 40 and steady 2 s
    let mut steady = 0;
    while steady < 120 && t < 3600 {
        hold(&mut g, slot, 40.0, 0.0, &mut wait);
        t += 1;
        let (v, _) = motion(&g, slot);
        steady = if (v * 3.6 - 40.0).abs() < 1.0 {
            steady + 1
        } else {
            0
        };
    }
    let at40 = [in_bus(&g, slot, a), in_bus(&g, slot, b)];
    println!(
        "at 40 after {:.1} s, gear {}: riders at {:.3?} (moved {:.3} {:.3})",
        t as f32 * DT,
        g.vehs[slot].gear,
        at40,
        (at40[0] - start[0]).with_y(0.0).length(),
        (at40[1] - start[1]).with_y(0.0).length()
    );
    for _ in 0..600 {
        hold(&mut g, slot, 40.0, 0.0, &mut wait);
    }
    let after = [in_bus(&g, slot, a), in_bus(&g, slot, b)];
    println!(
        "10 s straight at {:.1} km/h: slid {:.4} {:.4}",
        motion(&g, slot).0 * 3.6,
        (after[0] - at40[0]).with_y(0.0).length(),
        (after[1] - at40[1]).with_y(0.0).length()
    );
    // the turn: 2 s to settle into it, then 10 s
    for _ in 0..120 {
        hold(&mut g, slot, 40.0, steer, &mut wait);
    }
    let into = [in_bus(&g, slot, a), in_bus(&g, slot, b)];
    let (mut lat, mut n, mut roll) = (0.0, 0, 0.0f32);
    for i in 0..600 {
        hold(&mut g, slot, 40.0, steer, &mut wait);
        if std::env::var("BUS_TRACE").is_ok() && i % 15 == 0 {
            let p = &g.players[a];
            let c = g.world.character(p.character.unwrap()).unwrap();
            let contacts: Vec<String> = c
                .active_contacts()
                .iter()
                .map(|t| {
                    let id = t.body.and_then(|b| {
                        g.vehs[slot]
                            .built
                            .panels
                            .iter()
                            .find(|q| q.body == b)
                            .map(|q| q.id.clone())
                    });
                    format!("{:?}", id)
                })
                .collect();
            println!(
                "  {:.2} s a at {:.2?} vel {:.2?} carry {:.2?} flying {} ground {:?} {:?}",
                i as f32 * DT,
                in_bus(&g, slot, a),
                p.vel,
                p.ride_vel,
                p.flying,
                c.ground_state(),
                contacts
            );
        }
        let (v, w) = motion(&g, slot);
        lat += v * w;
        n += 1;
        let (_, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        roll = roll.max((r * Vec3::X).y.abs().asin().to_degrees());
    }
    let out = [in_bus(&g, slot, a), in_bus(&g, slot, b)];
    let opened: Vec<String> = g.vehs[slot]
        .built
        .panels
        .iter()
        .filter(|p| p.weld.is_none() || (p.id == "rear_door" && p.latch.is_none()))
        .map(|p| p.id.clone())
        .collect();
    println!("  after the turn: loose or unlatched {opened:?}");
    println!(
        "10 s turning (steer {steer}) at {:.1} km/h, {:.2} m/s² across, roll {:.1}°: slid {:.4} {:.4}, riders at {:.3?}",
        motion(&g, slot).0 * 3.6,
        lat / n as f32,
        roll,
        (out[0] - into[0]).with_y(0.0).length(),
        (out[1] - into[1]).with_y(0.0).length(),
        out
    );
    // straighten, down to 30, then a hard stop
    let mut steady = 0;
    let mut t = 0;
    while steady < 120 && t < 1800 {
        t += 1;
        hold(&mut g, slot, 30.0, 0.0, &mut wait);
        let (v, _) = motion(&g, slot);
        steady = if (v * 3.6 - 30.0).abs() < 1.0 {
            steady + 1
        } else {
            0
        };
    }
    let before = [in_bus(&g, slot, a), in_bus(&g, slot, b)];
    g.players[0].input.f = -1.0;
    let mut stopped = 0.0;
    for t in 0..300 {
        g.players[0].input.f = -1.0;
        g.step();
        if stopped == 0.0 && motion(&g, slot).0.abs() < 0.2 {
            stopped = t as f32 * DT;
        }
    }
    let thrown = [in_bus(&g, slot, a), in_bus(&g, slot, b)];
    println!(
        "hard stop from 30: stopped in {stopped:.2} s; riders from {:.3?} to {:.3?}, thrown {:.3} {:.3}",
        before,
        thrown,
        (thrown[0] - before[0]).with_y(0.0).length(),
        (thrown[1] - before[1]).with_y(0.0).length()
    );
}

/// What a vehicle does as the game drives it on the 3 km floor: seconds to 60 km/h from a
/// standstill (full gas, a paddle up at 90% of the redline, off the gas for it), the most it
/// reaches in 90 s, and from 50 km/h with S held, the metres and seconds to a stop.
fn pace(model: &str) -> (f32, f32, f32, f32) {
    let up = |g: &mut Game,
              read: &dyn Fn(&Game) -> Dash,
              wait: &mut u32,
              top_gear: i32,
              redline: f32| {
        g.players[0].input.f = 1.0;
        let d = read(g);
        *wait = wait.saturating_sub(1);
        if d.road > 0.9 * redline && d.gear < top_gear && *wait == 0 {
            g.players[0].input.f = 0.0;
            g.players[0].input.ups += 1;
            *wait = 30;
        }
        g.step();
        read(g)
    };
    let (mut g, read) = in_a(model);
    let redline = redline_of(&g, model);
    let top_gear = g
        .vehs
        .iter()
        .find(|v| v.model == model)
        .map_or(5, |v| v.file.gearbox.ratios.len() as i32);
    let (mut wait, mut to_60, mut top) = (0u32, f32::NAN, 0.0f32);
    for t in 1..=5400 {
        let d = up(&mut g, &*read, &mut wait, top_gear, redline);
        if to_60.is_nan() && d.speed * 3.6 >= 60.0 {
            to_60 = t as f32 * DT;
        }
        top = top.max(d.speed * 3.6);
        if d.blown || (d.gear == top_gear && on_red_line(&d, redline)) {
            break;
        }
    }
    let (mut g, read) = in_a(model);
    let mut wait = 0u32;
    for _ in 0..3600 {
        if up(&mut g, &*read, &mut wait, top_gear, redline).speed * 3.6 >= 50.0 {
            break;
        }
    }
    let slot = match g.players[0].mode {
        Mode::Drive { veh } => veh,
        _ => panic!("not driving"),
    };
    let from = g.body_at(g.vehs[slot].built.chassis);
    let (mut stop_s, mut stop_m) = (f32::NAN, f32::NAN);
    for t in 1..=1200 {
        g.players[0].input.f = -1.0;
        g.step();
        if read(&g).speed.abs() < 0.3 {
            stop_s = t as f32 * DT;
            stop_m = (g.body_at(g.vehs[slot].built.chassis) - from)
                .with_y(0.0)
                .length();
            break;
        }
    }
    (to_60, top, stop_m, stop_s)
}

#[test]
#[ignore = "a measure: BUS_PACE=bus,sedan,dually cargo test -p play --release bus_pace -- --ignored --nocapture"]
fn bus_pace() {
    let models = std::env::var("BUS_PACE").unwrap_or("bus,sedan,dually".into());
    for m in models.split(',') {
        let (to_60, top, stop_m, stop_s) = pace(m);
        println!(
            "PACE {m}: 0-60 km/h {to_60:.2} s, top {top:.1} km/h, from 50 km/h stopped in {stop_m:.2} m, {stop_s:.2} s"
        );
    }
}

/// What a crash did to the bus: the hardest its frame slowed (g, over three ticks), how far its
/// crush mounts gave (m, each that gave), how far its bonnet rose (m), the most each hinged wall
/// turned (degrees), the pieces gone, and its riders: how far each was thrown along it (m) and
/// whether they live; and whether its driver lives.
#[derive(Debug)]
struct Crash {
    g: f32,
    crushed: Vec<(String, f32)>,
    bonnet: f32,
    /// The bonnet's points still held by what holds it.
    held: usize,
    folded: Vec<(String, f32)>,
    lost: Vec<String>,
    thrown: Vec<f32>,
    riders_live: Vec<bool>,
    driver_lives: bool,
}

/// Bus `slot`'s state after a crash, `riders` standing where they stood at `before` (its frame).
fn crash_report(g: &Game, slot: usize, peak: f32, riders: &[usize], before: &[Vec3]) -> Crash {
    let v = &g.vehs[slot];
    let crushed = v
        .built
        .panels
        .iter()
        .map(|p| (p.id.clone(), p.crushed(&g.world)))
        .filter(|(_, c)| *c > 0.005)
        .collect();
    let bonnet = v.built.sheets.iter().map(|s| s.rise).fold(0.0, f32::max);
    let held = v
        .built
        .sheets
        .iter()
        .map(|s| s.sheet.as_ref().map_or(0, |sh| sh.held.len()))
        .sum::<usize>();
    let (_, cr) = pose(&g.world, v.built.chassis).unwrap();
    let folded = v
        .built
        .panels
        .iter()
        .filter(|p| p.id.starts_with("side_"))
        .filter_map(|p| {
            let (_, r) = pose(&g.world, p.body)?;
            let a = (cr.inverse() * r).angle_between(p.rest).to_degrees();
            (a > 1.0).then(|| (p.id.clone(), a))
        })
        .collect();
    let lost = v
        .built
        .panels
        .iter()
        .filter(|p| p.weld.is_none() || (p.id == "rear_door" && p.latch.is_none()))
        .map(|p| {
            if p.weld.is_some() {
                format!("{} (unlatched)", p.id)
            } else {
                p.id.clone()
            }
        })
        .collect();
    let thrown = riders
        .iter()
        .zip(before)
        .map(|(&k, b)| {
            if g.players[k].character.is_some() {
                in_bus(g, slot, k).z - b.z
            } else {
                f32::NAN
            }
        })
        .collect();
    let riders_live = riders
        .iter()
        .map(|&k| !matches!(g.players[k].mode, Mode::Dead { .. }))
        .collect();
    Crash {
        g: peak,
        crushed,
        bonnet,
        held,
        folded,
        lost,
        thrown,
        riders_live,
        driver_lives: matches!(g.players[0].mode, Mode::Drive { .. }),
    }
}

/// The bus at `kmh` square into a wall 3 m high and 8 m across, two riders standing in its aisle;
/// 3 s after it meets the wall.
fn bus_into_a_wall(kmh: f32) -> Crash {
    let (mut g, slot) = in_the_bus();
    let riders = [
        board(&mut g, slot, Vec3::new(0.0, 0.0, -1.0)),
        board(&mut g, slot, Vec3::new(0.0, 0.0, -4.0)),
    ];
    // (the door shut, as a driver drives)
    g.bus_doors(slot, false);
    let wall_z = -1400.0 + 160.0;
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(4.0, 1.5, 1.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(1000.0, 1.5, wall_z + 1.0))
                .friction(0.8),
        )
        .unwrap();
    let mut wait = 0;
    let nose = 4.72;
    // up to speed, then held to it until it meets the wall
    let mut before = Vec::new();
    let mut vels: VecDeque<Vec3> = VecDeque::new();
    let (mut peak, mut met) = (0.0f32, None);
    for t in 0..3600 {
        let (p, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        if met.is_none() {
            hold(&mut g, slot, kmh, 0.0, &mut wait);
            if p.z + nose > wall_z - 6.0 && before.is_empty() {
                before = riders.iter().map(|&k| in_bus(&g, slot, k)).collect();
            }
            if p.z + nose > wall_z - 0.05 {
                met = Some(t);
                g.players[0].input.f = 0.0;
            }
        } else {
            g.step();
        }
        let vel = g
            .world
            .body(g.vehs[slot].built.chassis)
            .map(|b| Vec3::from(b.linear_velocity()))
            .unwrap();
        vels.push_back(vel);
        if vels.len() > 4 {
            vels.pop_front();
        }
        if met.is_some() && vels.len() == 4 {
            peak = peak.max((vels[3] - vels[0]).length() / (3.0 * DT) / GRAVITY);
        }
        if met.is_some_and(|m| t > m + 180) {
            break;
        }
    }
    crash_report(&g, slot, peak, &riders, &before)
}

/// A sedan driven at `kmh` into the middle of the left side of a bus parked across its way, two
/// riders standing in its aisle there; 3 s after it meets the bus.
fn sedan_into_the_side(kmh: f32) -> Crash {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, _rx) = mpsc::channel();
    std::mem::forget(_rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(150.0, 1.0, 1500.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(1000.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    // (the lot's bus is made at the first step, D-110's way)
    g.step();
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "bus")
        .expect("the lot's bus");
    let group = g.vehs[slot].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("bus"))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    // (broadside across the floor, its left toward -z, its middle 2 m along it from x = 1000)
    g.spawn_vehicle(
        "bus",
        file,
        group,
        Vec3::new(1002.0, 0.0, -1250.0),
        90.0,
        false,
        None,
    )
    .unwrap();
    let car = set_down(&mut g, "sedan", Vec3::new(1000.0, 0.0, -1400.0), 0.0);
    for _ in 0..60 {
        g.step();
    }
    let riders = [
        board(&mut g, slot, Vec3::new(0.0, 0.0, -1.5)),
        board(&mut g, slot, Vec3::new(0.0, 0.0, -2.5)),
    ];
    for _ in 0..30 {
        g.step();
    }
    let before: Vec<Vec3> = riders.iter().map(|&k| in_bus(&g, slot, k)).collect();
    g.enter_running(0, car).expect("in the sedan");
    let mut wait = 0;
    let (mut met, mut peak) = (None, 0.0f32);
    let mut vels: VecDeque<Vec3> = VecDeque::new();
    for t in 0..3600 {
        let (p, _) = pose(&g.world, g.vehs[car].built.chassis).unwrap();
        if met.is_none() {
            hold(&mut g, car, kmh, 0.0, &mut wait);
            if p.z > -1250.0 - 1.22 - 2.3 {
                met = Some(t);
                g.players[0].input.f = 0.0;
            }
        } else {
            g.step();
        }
        let vel = g
            .world
            .body(g.vehs[slot].built.chassis)
            .map(|b| Vec3::from(b.linear_velocity()))
            .unwrap();
        vels.push_back(vel);
        if vels.len() > 4 {
            vels.pop_front();
        }
        if met.is_some() && vels.len() == 4 {
            peak = peak.max((vels[3] - vels[0]).length() / (3.0 * DT) / GRAVITY);
        }
        if let Some(m) = met
            && std::env::var("BUS_TRACE").is_ok()
            && (t - m) % 6 == 0
        {
            let (bp, br) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            let lost: Vec<&str> = g.vehs[slot]
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_none())
                .map(|p| p.id.as_str())
                .collect();
            println!(
                "  +{:.2} s bus at {:.2?} up {:.2?} vel {:.2?} lost {}",
                (t - m) as f32 * DT,
                bp,
                br * Vec3::Y,
                vel,
                lost.len()
            );
        }
        if met.is_some_and(|m| t > m + 180) {
            break;
        }
    }
    let mut c = crash_report(&g, slot, peak, &riders, &before);
    // (across, here: how far each rider was shoved toward the bus's right)
    c.thrown = riders
        .iter()
        .zip(&before)
        .map(|(&k, b)| b.x - in_bus(&g, slot, k).x)
        .collect();
    c.driver_lives = matches!(g.players[0].mode, Mode::Drive { .. });
    c
}

#[test]
#[ignore = "a measure: cargo test -p play --release bus_crashes -- --ignored --nocapture"]
fn bus_crashes() {
    let walls: Vec<f32> = std::env::var("BUS_WALLS").map_or(vec![30.0, 50.0], |s| {
        s.split(',').filter_map(|x| x.parse().ok()).collect()
    });
    let sides: Vec<f32> = std::env::var("BUS_SIDES").map_or(vec![40.0, 60.0], |s| {
        s.split(',').filter_map(|x| x.parse().ok()).collect()
    });
    for kmh in walls {
        println!(
            "CRASH into a wall at {kmh} km/h: {:?}",
            bus_into_a_wall(kmh)
        );
    }
    for kmh in sides {
        println!(
            "CRASH a sedan into its side at {kmh} km/h: {:?}",
            sedan_into_the_side(kmh)
        );
    }
}

/// The bus after 2 s: at its place (its bay in the car lot until D-131, a bus stop's kerb since,
/// its home, `city::Home`), level, whole, its door shut.
#[test]
fn the_bus_stands_in_its_bay() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let bay = g
        .city
        .homes
        .iter()
        .find(|h| h.model == "bus")
        .expect("the bus's home")
        .bay();
    // (the lot's bus is made at the first step, D-110's way)
    g.step();
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "bus")
        .expect("the lot's bus");
    for _ in 0..120 {
        g.step();
    }
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let off = (p - Vec3::from(bay.at)).with_y(0.0).length();
    let nose = r * Vec3::Z;
    let turned = (nose.x.atan2(nose.z).to_degrees() - bay.heading).abs();
    let pitch = nose.y.asin().to_degrees();
    let roll = (r * Vec3::X).y.asin().to_degrees();
    let loose: Vec<&str> = g.vehs[slot]
        .built
        .panels
        .iter()
        .filter(|p| p.weld.is_none())
        .map(|p| p.id.as_str())
        .collect();
    println!(
        "BUS: {off:.3} m from its bay's middle, {turned:.2}° off, pitch {pitch:.2}°, roll {roll:.2}°, door open {}, loose {loose:?}",
        g.vehs[slot].doors_open
    );
    assert!(off < 0.1 && turned < 1.0, "{off} m, {turned}°");
    assert!(pitch.abs() < 1.5 && roll.abs() < 1.0, "{pitch}° {roll}°");
    // (its door shut, as it comes home: the owner, "bus should spawn with door closed")
    assert!(loose.is_empty() && !g.vehs[slot].doors_open);
}

/// Riders standing in the aisle ride with it: pulling away to 40 km/h, 10 s straight and 10 s
/// through a turn at 3 m/s² they keep their place; from 30 km/h a hard stop throws them forward.
#[test]
fn riders_keep_their_footing_until_a_hard_stop() {
    let (mut g, slot) = in_the_bus();
    g.bus_doors(slot, false);
    let a = board(&mut g, slot, Vec3::new(0.0, 0.0, -1.0));
    let b = board(&mut g, slot, Vec3::new(0.0, 0.0, -4.0));
    for _ in 0..30 {
        g.step();
    }
    let at = |g: &Game| [in_bus(g, slot, a), in_bus(g, slot, b)];
    let moved = |x: [Vec3; 2], y: [Vec3; 2]| {
        [
            (y[0] - x[0]).with_y(0.0).length(),
            (y[1] - x[1]).with_y(0.0).length(),
        ]
    };
    let start = at(&g);
    let mut wait = 0;
    let (mut t, mut steady) = (0, 0);
    while steady < 120 && t < 3600 {
        hold(&mut g, slot, 40.0, 0.0, &mut wait);
        t += 1;
        steady = if (motion(&g, slot).0 * 3.6 - 40.0).abs() < 1.0 {
            steady + 1
        } else {
            0
        };
    }
    let at40 = at(&g);
    for _ in 0..600 {
        hold(&mut g, slot, 40.0, 0.0, &mut wait);
    }
    let straight = at(&g);
    for _ in 0..120 {
        hold(&mut g, slot, 40.0, 0.3, &mut wait);
    }
    let into = at(&g);
    let (mut across, mut n) = (0.0, 0);
    for _ in 0..600 {
        hold(&mut g, slot, 40.0, 0.3, &mut wait);
        let (v, w) = motion(&g, slot);
        across += (v * w).abs();
        n += 1;
    }
    let turned = at(&g);
    let (mut t, mut steady) = (0, 0);
    while steady < 120 && t < 1800 {
        t += 1;
        hold(&mut g, slot, 30.0, 0.0, &mut wait);
        steady = if (motion(&g, slot).0 * 3.6 - 30.0).abs() < 1.0 {
            steady + 1
        } else {
            0
        };
    }
    let before = at(&g);
    for _ in 0..240 {
        g.players[0].input.f = -1.0;
        g.step();
    }
    let after = at(&g);
    let thrown = [after[0].z - before[0].z, after[1].z - before[1].z];
    println!(
        "RIDERS: pulling away to 40 km/h moved {:.3?} m; 10 s straight at 40 slid {:.3?} m; 10 s turning at {:.2} m/s² slid {:.3?} m; a hard stop from 30 threw them {:.2?} m forward",
        moved(start, at40),
        moved(at40, straight),
        across / n as f32,
        moved(into, turned),
        thrown
    );
    assert!(moved(start, at40).iter().all(|m| *m < 0.3));
    assert!(moved(at40, straight).iter().all(|m| *m < 0.25));
    assert!(moved(into, turned).iter().all(|m| *m < 0.4));
    assert!(thrown.iter().all(|t| *t > 1.0), "{thrown:?}");
}

/// At a steady 40 km/h a rider walks the aisle from the front to the back and back again.
#[test]
fn a_rider_walks_the_aisle_while_it_moves() {
    let (mut g, slot) = in_the_bus();
    g.bus_doors(slot, false);
    let k = board(&mut g, slot, Vec3::new(0.0, 0.0, 0.9));
    let mut wait = 0;
    let (mut t, mut steady) = (0, 0);
    while steady < 60 && t < 3600 {
        hold(&mut g, slot, 40.0, 0.0, &mut wait);
        t += 1;
        steady = if (motion(&g, slot).0 * 3.6 - 40.0).abs() < 1.0 {
            steady + 1
        } else {
            0
        };
    }
    let (_, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let nose = r * Vec3::Z;
    // facing the back, walking
    g.players[k].input.yaw = nose.x.atan2(nose.z);
    g.players[k].input.f = 1.0;
    let (mut back, mut front) = (f32::NAN, f32::NAN);
    for i in 1..=900 {
        hold(&mut g, slot, 40.0, 0.0, &mut wait);
        let z = in_bus(&g, slot, k).z;
        if back.is_nan() && z < -6.0 {
            back = i as f32 * DT;
            // and back to the front
            g.players[k].input.yaw += std::f32::consts::PI;
        }
        if !back.is_nan() && z > 0.6 {
            front = i as f32 * DT;
            break;
        }
    }
    println!(
        "AISLE: at {:.1} km/h, the front to the back in {back:.2} s, back to the front at {front:.2} s; at {:.2?} in it",
        motion(&g, slot).0 * 3.6,
        in_bus(&g, slot, k)
    );
    assert!(back < 4.0 && front < 8.0, "{back} {front}");
}

/// The door shut (as a bus waits since D-113's addition: "bus should spawn with door closed"),
/// the driver stood up beside the seat and E there looking at the wheel (D-115) takes it again,
/// not the door.
#[test]
fn beside_the_seat_e_takes_the_wheel_with_the_door_shut() {
    let (mut g, slot) = in_the_bus();
    g.out_by_door(0);
    assert!(g.players[0].mode == Mode::Walk && !g.vehs[slot].doors_open);
    // (looking at the wheel, D-115)
    let wheel = g.bus_wheel(slot).unwrap().0;
    g.look_at(0, wheel);
    g.players[0].input.act += 1;
    g.step();
    // (down into the seat along a path, D-193: waited out)
    g.settle_transits();
    println!(
        "SEAT: E beside the seat, door shut: driving {}, door open {}",
        matches!(g.players[0].mode, Mode::Drive { .. }),
        g.vehs[slot].doors_open
    );
    assert!(matches!(g.players[0].mode, Mode::Drive { .. }) && !g.vehs[slot].doors_open);
}

/// "School bus should use E for the door, always E for all doors" (D-111): the driver, E with the
/// engine off looking left, stands up in the bus; E beside the seat looking at the wheel, back at
/// it; E looking right shuts the door, the engine running, and a rider walking out is kept in; E
/// looking right opens it, and the rider walks out down the steps. On foot, E looking at the shut
/// door opens it (D-115).
#[test]
fn the_folding_door_and_the_drivers_seat() {
    let (mut g, slot) = in_the_bus();
    // (a bus waits with its door shut, D-113's addition: opened first, as this walk began)
    assert!(!g.vehs[slot].doors_open);
    g.bus_doors(slot, true);
    for _ in 0..90 {
        g.step();
    }
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let floor_y = p.y + 0.18;
    // out, standing up beside the seat
    g.out_by_door(0);
    assert!(g.players[0].mode == Mode::Walk);
    let stood = in_bus(&g, slot, 0);
    println!("DOOR: the driver stood up at {stood:.2?} in the bus");
    assert!((stood - Vec3::new(-0.05, 0.2, 1.9)).with_y(0.0).length() < 0.2);
    // back in by E beside the seat, looking at the wheel (D-115)
    let cid = g.players[0].character.unwrap();
    let wheel = g.bus_wheel(slot).unwrap().0;
    g.look_at(0, wheel);
    g.players[0].input.act += 1;
    g.step();
    // (down into the seat along a path, D-193: waited out)
    g.settle_transits();
    assert!(
        matches!(g.players[0].mode, Mode::Drive { .. }),
        "in again by the seat"
    );
    // (the engine running, E looking right at the door)
    g.vehs[slot].ign.run = ignition::Run::On;
    let door_e = |g: &mut Game| {
        g.players[0].input.look = [-1.2, 0.0];
        g.players[0].input.act += 1;
        g.step();
        g.players[0].input.look = [0.0, 0.0];
    };
    door_e(&mut g);
    for _ in 0..90 {
        g.step();
    }
    assert!(g.vehs[slot].ign.running(), "the engine left running");
    let angle = |g: &Game, id: &str| {
        let pb = g.vehs[slot]
            .built
            .panels
            .iter()
            .find(|p| p.id == id)
            .unwrap();
        match pb.weld {
            Some(vehicle::Mount::Hinge(h)) => g
                .world
                .constraint(h)
                .map_or(f32::NAN, |c| c.current_angle()),
            _ => f32::NAN,
        }
    };
    let shut = (angle(&g, "door_f"), angle(&g, "door_b"));
    assert!(shut.0.abs() < 0.1 && shut.1.abs() < 0.1, "{shut:?}");
    // a rider at the top of the steps walking out stays in
    let k = board(&mut g, slot, Vec3::new(-0.3, 0.0, 1.95));
    g.players[k].input.yaw = std::f32::consts::FRAC_PI_2 * 0.0;
    let out_way = r * Vec3::NEG_X;
    g.players[k].input.yaw = (-out_way.x).atan2(-out_way.z);
    g.players[k].input.f = 1.0;
    for i in 0..120 {
        g.step();
        if i % 10 == 0 {
            let loose: Vec<&str> = g.vehs[slot]
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_none())
                .map(|p| p.id.as_str())
                .collect();
            println!(
                "  {i}: rider {:.2?} doors {:.2} {:.2} loose {loose:?}",
                in_bus(&g, slot, k),
                angle(&g, "door_f"),
                angle(&g, "door_b")
            );
        }
    }
    let kept = in_bus(&g, slot, k);
    door_e(&mut g);
    for _ in 0..90 {
        g.step();
    }
    let open = (angle(&g, "door_f"), angle(&g, "door_b"));
    for _ in 0..120 {
        g.step();
    }
    let out = in_bus(&g, slot, k);
    let feet = Vec3::from(
        g.world
            .character(g.players[k].character.unwrap())
            .unwrap()
            .position(),
    );
    println!(
        "DOOR: shut {shut:.2?} rad, a rider walking out kept at x {:.2}; open {open:.2?} rad, the rider out at x {:.2}, feet {:.2} m under the floor",
        kept.x,
        out.x,
        floor_y - feet.y
    );
    let _ = cid;
    assert!(kept.x > -1.25, "kept in: {kept}");
    // (folded in: the front leaf turns back about its front edge, the back one forward)
    assert!(open.0 < -1.2 && open.1 > 1.2, "{open:?}");
    assert!(
        out.x < -1.6 && floor_y - feet.y > 0.6,
        "out: {out}, {}",
        floor_y - feet.y
    );
    // shut again from the seat, then on foot outside it E opens it
    door_e(&mut g);
    for _ in 0..90 {
        g.step();
    }
    let shut_again = !g.vehs[slot].doors_open;
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let cid = g.players[k].character.unwrap();
    let outside = (p + r * Vec3::new(-1.9, 0.0, 1.95)).with_y(p.y - 0.69);
    let _ = g
        .world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(outside));
    let _ = g.world.refresh_character_contacts(cid, &QueryFilter::new());
    g.players[k].input.f = 0.0;
    // (looking at it, D-115)
    let door = g.bus_doorway(slot).unwrap().0;
    g.look_at(k, door);
    g.players[k].input.act += 1;
    for _ in 0..90 {
        g.step();
    }
    let opened = (angle(&g, "door_f"), angle(&g, "door_b"));
    println!(
        "DOOR: shut from the seat again {shut_again}; E on foot outside it: open {opened:.2?} rad, the rider on foot {}",
        g.players[k].mode == Mode::Walk
    );
    assert!(
        shut_again && opened.0 < -1.2 && opened.1 > 1.2,
        "{opened:?}"
    );
    assert!(g.players[k].mode == Mode::Walk);
}

/// E looking at the emergency door from inside (D-115) lets its latch go and it swings open.
#[test]
fn e_opens_the_emergency_door() {
    let (mut g, slot) = in_the_bus();
    let k = board(&mut g, slot, Vec3::new(0.0, 0.0, -6.3));
    for _ in 0..20 {
        g.step();
    }
    // (looking at it, D-115)
    let rear = g.bus_rear_door(slot).unwrap().0;
    g.look_at(k, rear);
    g.players[k].input.act += 1;
    for _ in 0..120 {
        g.step();
    }
    let pb = g.vehs[slot]
        .built
        .panels
        .iter()
        .find(|p| p.id == "rear_door")
        .unwrap();
    let angle = match pb.weld {
        Some(vehicle::Mount::Hinge(h)) => g
            .world
            .constraint(h)
            .map_or(f32::NAN, |c| c.current_angle()),
        _ => f32::NAN,
    };
    println!(
        "REAR DOOR: latched {}, swung {:.1}°",
        pb.latch.is_some(),
        angle.to_degrees()
    );
    assert!(pb.latch.is_none() && angle.to_degrees() < -45.0);
    assert!(
        g.players[k].mode == Mode::Walk,
        "not into the driver's seat"
    );
}

/// The server's step with the bus driven at 40 km/h and four riders standing in it, against the
/// same game with the bus parked and nobody in it, and with the sedan driven alone (ms a step,
/// the median and the 90th of 600 after 5 s; the town and its zombies step too).
#[test]
#[ignore = "a measure: cargo test -p play --release bus_cost -- --ignored --nocapture"]
fn bus_cost() {
    let times = |g: &mut Game, slot: usize, kmh: f32| -> (f32, f32) {
        let mut wait = 0;
        for _ in 0..300 {
            hold(g, slot, kmh, 0.0, &mut wait);
        }
        let mut ms = Vec::new();
        for _ in 0..600 {
            let t = std::time::Instant::now();
            hold(g, slot, kmh, 0.0, &mut wait);
            ms.push(t.elapsed().as_secs_f32() * 1000.0);
        }
        ms.sort_by(f32::total_cmp);
        (ms[300], ms[540])
    };
    // parked: the driver out, standing beside it
    let (mut g, slot) = in_the_bus();
    g.out_by_door(0);
    let mut ms = Vec::new();
    for i in 0..900 {
        let t = std::time::Instant::now();
        g.step();
        if i >= 300 {
            ms.push(t.elapsed().as_secs_f32() * 1000.0);
        }
    }
    ms.sort_by(f32::total_cmp);
    let parked = (ms[300], ms[540]);
    // driven, four riders
    let (mut g, slot2) = in_the_bus();
    for z in [0.5, -1.5, -3.5, -5.5] {
        board(&mut g, slot2, Vec3::new(0.0, 0.0, z));
    }
    g.bus_doors(slot2, false);
    let driven = times(&mut g, slot2, 40.0);
    let riders_in = (1..5)
        .filter(|&k| g.players[k].aboard == Some(slot2))
        .count();
    // the sedan driven alone, for comparison
    let (mut g, _) = in_a("sedan");
    let car = match g.players[0].mode {
        Mode::Drive { veh } => veh,
        _ => panic!("not driving"),
    };
    let sedan = times(&mut g, car, 40.0);
    let _ = slot;
    println!(
        "COST: a step, median and 90th, ms: the bus parked {:.2}, {:.2}; driven at 40 km/h with four riders ({riders_in} still in it) {:.2}, {:.2}; the sedan driven alone {:.2}, {:.2}",
        parked.0, parked.1, driven.0, driven.1, sedan.0, sedan.1
    );
}

/// A rider steps out of the open door of the bus at `BUS_JUMP` km/h (20 unless set): how fast
/// they were going as they left it, and how far they went along the ground from landing to a
/// stop, and in what time.
#[test]
#[ignore = "a measure: cargo test -p play --release bus_jump_off -- --ignored --nocapture"]
fn bus_jump_off() {
    let kmh: f32 = std::env::var("BUS_JUMP")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(20.0);
    let (mut g, slot) = in_the_bus();
    let k = board(&mut g, slot, Vec3::new(-0.3, 0.0, 1.95));
    let mut wait = 0;
    let (mut t, mut steady) = (0, 0);
    while steady < 60 && t < 3600 {
        hold(&mut g, slot, kmh, 0.0, &mut wait);
        t += 1;
        steady = if (motion(&g, slot).0 * 3.6 - kmh).abs() < 1.0 {
            steady + 1
        } else {
            0
        };
    }
    let (_, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let out = r * Vec3::NEG_X;
    g.players[k].input.yaw = (-out.x).atan2(-out.z);
    g.players[k].input.f = 1.0;
    let (mut left, mut landed, mut stopped) = (None, None, None);
    for i in 0..900 {
        hold(&mut g, slot, kmh, 0.0, &mut wait);
        let (aboard, speed) = (g.players[k].aboard, g.players[k].vel.with_y(0.0).length());
        if left.is_none() && aboard.is_none() {
            left = Some((i, speed));
            g.players[k].input.f = 0.0;
        }
        let p = &g.players[k];
        let feet = Vec3::from(g.world.character(p.character.unwrap()).unwrap().position());
        if left.is_some() && landed.is_none() && feet.y < 0.3 && p.floor.is_none() {
            let c = g.world.character(p.character.unwrap()).unwrap();
            if c.ground_state() == oxijolt::GroundState::OnGround {
                landed = Some((i, feet, p.vel.with_y(0.0).length()));
            }
        }
        if let Some((_, from, _)) = landed
            && stopped.is_none()
            && p.vel.with_y(0.0).length() < 0.1
        {
            stopped = Some((i, (feet - from).with_y(0.0).length()));
            break;
        }
    }
    println!(
        "JUMP OFF at {kmh} km/h: left the bus at {:.2?} m/s; landed at {:.2?} m/s; slid {:.2?} m in {:.2?} s",
        left.map(|l| l.1),
        landed.map(|l| l.2),
        stopped.map(|s| s.1),
        landed.zip(stopped).map(|(l, s)| (s.0 - l.0) as f32 * DT)
    );
}

/// A rider standing in the aisle shoots out of a window: the round breaks the glass and goes on
/// out of the bus.
#[test]
fn a_rider_shoots_out_of_a_window() {
    let (mut g, slot) = in_the_bus();
    let k = board(&mut g, slot, Vec3::new(0.0, 0.0, -1.7));
    g.players[k].gun = Some(crate::guns::Gun::full(crate::guns::Kind::Pistol));
    g.players[k].slot = 1;
    g.players[k].input.slot = 1;
    for _ in 0..30 {
        g.step();
    }
    let eye = g.hand_eye(k).expect("its eyes");
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    // at the middle of the window by the third row on the left, and 20 m on past it
    let window = p + r * Vec3::new(1.19, 1.38, 0.8 - 0.85 * 2.0);
    let d = window - eye;
    let (yaw, pitch) = ((-d.x).atan2(-d.z), d.y.atan2(d.with_y(0.0).length()));
    let i = &mut g.players[k].input;
    i.aim = true;
    i.yaw = yaw;
    i.pitch = pitch;
    i.aimed = Some([yaw, pitch]);
    i.clicks += 1;
    g.events.clear();
    g.step();
    let to = g
        .events
        .iter()
        .find(|e| e["k"] == "shot")
        .and_then(|e| {
            let t = &e["to"];
            Some(Vec3::new(
                t[0].as_f64()? as f32,
                t[1].as_f64()? as f32,
                t[2].as_f64()? as f32,
            ))
        })
        .expect("a shot");
    for _ in 0..10 {
        g.step();
    }
    let broken = g.vehs[slot]
        .built
        .panels
        .iter()
        .find(|p| p.id == "windscreen_l3")
        .is_some_and(|p| p.weld.is_none());
    let out = (r.inverse() * (to - p)).x;
    println!(
        "SHOT: from the aisle the round went to {out:.1} m out from the bus's middle; the window broken {broken}"
    );
    assert!(broken && out > 3.0, "{out} {broken}");
}
