//! The muscle car and the track car (D-110) against the sedan and the police car, each alone on
//! the fishtail pad (`fishtail::Rig`: 3 km square, the town's ground, driven through player 0's
//! keys as the page sends them, the paddle up at 90% of the redline off the gas): 0 to 100 km/h
//! and its top, braking from 50 km/h, launches from a standstill with a little steering at full
//! and at half throttle, a skid pad's most lateral g, and the wall at 30 and 50 km/h.

use super::fishtail::Rig;
use super::*;

/// A model's mass as built: its file's chassis and panels (kg).
fn mass_of(model: &str) -> f32 {
    let f = vehicle::load(&repo_root().join(vehicle::model_path(model))).expect("its file");
    f.chassis.mass + f.panels.iter().map(|p| p.mass).sum::<f32>()
}

/// What a straight run measures: 0 to 60 mph and to 100 km/h (s; NaN if never), the most it
/// reached (km/h) and the mean step of the whole town meanwhile (ms).
#[derive(Debug, Clone, Copy)]
struct Run {
    to_60mph: f32,
    to_100: f32,
    top: f32,
    step_ms: f32,
}

/// W held at `f` from a standstill (W whole once past `whole_from` km/h), shifting up at 90% of
/// the redline, until it goes no faster in its top gear over 3 s, or 70 s.
fn run_of(model: &'static str, f: f32, whole_from: f32) -> Run {
    // (the muscle car shifted by its revs: its tyres grip most slipping 15%, so its engine runs
    // that far ahead of the road's revs and the road's never reach 90% of its redline in a low
    // gear, D-110's addition)
    run_by(model, f, whole_from, model == "muscle")
}

/// `run_of`, shifting up by the engine's revs (`by_revs`) or by what the gear makes of the speed.
fn run_by(model: &'static str, f: f32, whole_from: f32, by_revs: bool) -> Run {
    let mut rig = Rig::new(model);
    rig.by_revs = by_revs;
    let top_gear = rig.g.vehs[rig.slot].file.gearbox.ratios.len() as i32;
    let electric = rig.g.vehs[rig.slot].file.engine.electric;
    let t0 = rig.t;
    let (mut to_60mph, mut to_100, mut top) = (f32::NAN, f32::NAN, 0.0f32);
    let mut kmhs: Vec<f32> = Vec::new();
    let (mut spent, mut steps) = (0.0f64, 0u32);
    for _ in 0..(70.0 / DT) as usize {
        let gas = if kmhs.last().is_some_and(|k| *k >= whole_from) {
            1.0
        } else {
            f
        };
        let now = std::time::Instant::now();
        let t = rig.step(gas, 0.0);
        spent += now.elapsed().as_secs_f64();
        steps += 1;
        if to_60mph.is_nan() && t.kmh >= 96.56 {
            to_60mph = t.t - t0;
        }
        if to_100.is_nan() && t.kmh >= 100.0 {
            to_100 = t.t - t0;
        }
        top = top.max(t.kmh);
        kmhs.push(t.kmh);
        let n = kmhs.len();
        if (electric || t.gear == top_gear) && n > 180 && t.kmh - kmhs[n - 181] < 0.2 {
            break;
        }
    }
    Run {
        to_60mph,
        to_100,
        top,
        step_ms: (spent / steps.max(1) as f64 * 1000.0) as f32,
    }
}

/// From 50 km/h, S held to a stop: metres.
fn stop_from_50(model: &'static str) -> f32 {
    let mut rig = Rig::new(model);
    rig.up_to(50.0, 20.0);
    let (a, _, _) = rig.pose();
    for _ in 0..(10.0 / DT) as usize {
        if rig.step(-1.0, 0.0).kmh < 0.3 {
            break;
        }
    }
    let (b, _, _) = rig.pose();
    (b - a).with_y(0.0).length()
}

/// A launch from a standstill: W at `f` and the wheel at `s` (of its lock, D right) for 4 s,
/// through first and second: the most body slip (deg, counted past 10 km/h) and how far it
/// got (km/h).
fn launch(model: &'static str, f: f32, s: f32) -> (f32, f32) {
    let mut rig = Rig::new(model);
    let (mut slip, mut kmh) = (0.0f32, 0.0f32);
    for _ in 0..(4.0 / DT) as usize {
        let t = rig.step(f, s);
        if t.kmh > 10.0 {
            slip = slip.max(t.beta.abs());
        }
        kmh = t.kmh;
    }
    (slip, kmh)
}

/// The wheel's small turns a launch is made with (of its lock): left and right.
const LAUNCH_STEER: [f32; 8] = [-0.2, -0.15, -0.1, -0.05, 0.05, 0.1, 0.15, 0.2];
/// A launch swung past this body slip (deg), and spun past `fishtail::SPUN`.
const SWUNG: f32 = 15.0;

/// Launches at `f`: how many of `LAUNCH_STEER`'s swung and spun, and each one's slip.
fn launches(model: &'static str, f: f32) -> (usize, usize, Vec<(f32, f32)>) {
    let runs: Vec<(f32, f32)> = LAUNCH_STEER.iter().map(|&s| launch(model, f, s)).collect();
    let swung = runs.iter().filter(|r| r.0 > SWUNG).count();
    let spun = runs.iter().filter(|r| r.0 > super::fishtail::SPUN).count();
    (swung, spun, runs)
}

/// A skid pad 40 m across to the middle, driven round to the right with the speed raised a
/// km/h a second, the wheel held to the circle (a feed-forward of the turn's steer and the
/// error off it, through the game's fade): the most lateral g held a second on the circle
/// (within 1.5 m), and the speed it was held at.
fn skid_pad(model: &'static str) -> (f32, f32) {
    const R: f32 = 40.0;
    let mut rig = Rig::new(model);
    let (start, _, _) = rig.pose();
    let file = &rig.g.vehs[rig.slot].file;
    let (lock, base) = (file.wheels.steer.to_radians(), file.wheels.wheelbase);
    // (to the right: the middle on the car's right, its -x)
    let middle = start - Vec3::X * R;
    let mut target = 20.0f32;
    let mut window: VecDeque<(f32, bool)> = VecDeque::new();
    let (mut best, mut at) = (0.0f32, 0.0f32);
    let mut wide = 0u32;
    for _ in 0..(120.0 / DT) as usize {
        let (p, heading, vel) = rig.pose();
        let off = (p - middle).with_y(0.0);
        let e = off.length() - R;
        // the circle's way at its nearest point, clockwise seen from above (to the right)
        let tangent = Vec3::new(-off.z, 0.0, off.x).normalize();
        let want = tangent.x.atan2(tangent.z);
        let mut he = want - heading;
        while he > std::f32::consts::PI {
            he -= std::f32::consts::TAU;
        }
        while he < -std::f32::consts::PI {
            he += std::f32::consts::TAU;
        }
        let v = vel.with_y(0.0).length();
        let fade = 1.0 + v / STEER_FADE;
        let ff = (base / R) / lock;
        // (D right: positive; outside the circle, turn in more; heading left of the way, right)
        let s = ((ff + 0.08 * e - 0.8 * he) * fade).clamp(-1.0, 1.0);
        let kmh = rig.forward() * 3.6;
        let f = ((target - kmh) * 0.3).clamp(-0.2, 1.0);
        let t = rig.step(f, s);
        target += DT;
        // (the circle's pull on what follows it: v² over the radius it is at)
        let lat = v * v / off.length().max(1.0) / 9.81;
        window.push_back((lat, e.abs() < 1.5 && t.beta.abs() < 20.0));
        if window.len() > 60 {
            window.pop_front();
        }
        if window.len() == 60 && window.iter().all(|w| w.1) {
            let mean = window.iter().map(|w| w.0).sum::<f32>() / 60.0;
            if mean > best {
                best = mean;
                at = kmh;
            }
        }
        wide = if e > 4.0 || t.beta.abs() > 30.0 {
            wide + 1
        } else {
            0
        };
        if wide > 60 {
            break;
        }
    }
    (best, at)
}

/// The measures, printed side by side (`cargo test --release -p play fastcars_table --
/// --ignored --nocapture`).
#[test]
#[ignore = "a measure: cargo test --release -p play fastcars_table -- --ignored --nocapture"]
fn fastcars_table() {
    let only = std::env::var("FAST_MODEL").ok();
    for model in ["sedan", "police", "muscle", "trackcar", "cyber"] {
        if only
            .as_deref()
            .is_some_and(|m| !m.split(',').any(|x| x == model))
        {
            continue;
        }
        let r = run_of(model, 1.0, 0.0);
        if model == "muscle" {
            // (fed the gas: 0.4 of it to 60 km/h, then all of it)
            let f = run_of(model, 0.4, 60.0);
            println!(
                "FAST muscle fed the gas: 0-60 mph {:.2} s, 0-100 km/h {:.2} s",
                f.to_60mph, f.to_100
            );
        }
        let stop = stop_from_50(model);
        println!(
            "FAST {model}: {:.0} kg; 0-60 mph {:.2} s, 0-100 km/h {:.2} s, top {:.1} km/h; from 50 km/h stopped in {stop:.1} m; the town's step {:.2} ms",
            mass_of(model),
            r.to_60mph,
            r.to_100,
            r.top,
            r.step_ms
        );
    }
}

#[test]
#[ignore = "a measure: cargo test --release -p play fastcars_launches -- --ignored --nocapture"]
fn fastcars_launches() {
    let only = std::env::var("FAST_MODEL").ok();
    for model in ["sedan", "police", "muscle", "trackcar"] {
        if only
            .as_deref()
            .is_some_and(|m| !m.split(',').any(|x| x == model))
        {
            continue;
        }
        for f in [1.0f32, 0.5] {
            let (swung, spun, runs) = launches(model, f);
            println!(
                "LAUNCH {model} at {f}: swung past {SWUNG}° {swung} of {}, spun {spun}; slip and km/h at 4 s {:?}",
                runs.len(),
                runs.iter()
                    .map(|r| format!("{:.1}°/{:.0}", r.0, r.1))
                    .collect::<Vec<_>>()
            );
        }
    }
}

#[test]
#[ignore = "a measure: cargo test --release -p play fastcars_pad -- --ignored --nocapture"]
fn fastcars_pad() {
    for model in ["sedan", "police", "muscle", "trackcar"] {
        let (g, kmh) = skid_pad(model);
        println!("PAD {model}: {g:.3} g held on a 40 m circle at {kmh:.1} km/h");
    }
}

#[test]
#[ignore = "a measure: cargo test --release -p play fastcars_walls -- --ignored --nocapture"]
fn fastcars_walls() {
    let only = std::env::var("FAST_MODEL").ok();
    for model in ["sedan", "muscle", "trackcar"] {
        if only
            .as_deref()
            .is_some_and(|m| !m.split(',').any(|x| x == model))
        {
            continue;
        }
        // (square on; and half on, the wall's edge across the car's middle: the left of it)
        for (kmh, offset) in [(30.0, 0.0), (50.0, 0.0), (30.0, 0.05), (50.0, 0.05)] {
            let w = into_a_wall(
                &repo_root().join(vehicle::model_path(model)),
                kmh,
                offset,
                0.0,
            );
            println!(
                "WALL {model} at {kmh} km/h{}: {:.1} g; lost {:?}; crushed {:?}; frame {:?}; swung {:?}; let go {:?}",
                if offset != 0.0 { " half on" } else { "" },
                w.g,
                w.lost,
                w.crushed
                    .iter()
                    .map(|(id, m)| format!("{id} {m:.2}"))
                    .collect::<Vec<_>>(),
                w.frame
                    .iter()
                    .map(|(id, a)| format!("{id} {a:.1}°"))
                    .collect::<Vec<_>>(),
                w.swung
                    .iter()
                    .map(|(id, a)| format!("{id} {a:.0}°"))
                    .collect::<Vec<_>>(),
                w.released
            );
        }
    }
}

/// A run traced (`FAST_MODEL`, `FAST_F` the gas, `FAST_S` the wheel, `FAST_SECS`): each quarter
/// second its speed, gear, revs, body slip and each wheel's slip across, load and slip along.
#[test]
#[ignore = "a trace: FAST_MODEL=muscle cargo test --release -p play fastcars_trace -- --ignored --nocapture"]
fn fastcars_trace() {
    let model: &'static str = match std::env::var("FAST_MODEL").as_deref() {
        Ok("muscle") => "muscle",
        Ok("trackcar") => "trackcar",
        Ok("police") => "police",
        Ok("cyber") => "cyber",
        _ => "sedan",
    };
    let num = |k: &str, d: f32| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let (f, s, secs) = (
        num("FAST_F", 1.0),
        num("FAST_S", 0.0),
        num("FAST_SECS", 12.0),
    );
    let mut rig = Rig::new(model);
    for i in 0..(secs / DT) as usize {
        let t = rig.step(f, s);
        if i % 15 == 14 {
            let v = &rig.g.vehs[rig.slot];
            let rpm = match v.built.vehicle {
                Ride::Car(id) => rig.g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
                Ride::Bike(_) => 0.0,
                Ride::Tracked(_) => 0.0,
            };
            let w: Vec<String> = rig
                .wheels()
                .iter()
                .map(|(a, l, s)| format!("{a:.1}°/{:.0}kN/{s:.2}", l / 1000.0))
                .collect();
            println!(
                "TRACE {model} {:.2} s: {:.1} km/h, gear {}, {rpm:.0} rpm, slip {:.1}°, yaw {:.1}°/s; wheels {w:?}",
                t.t, t.kmh, t.gear, t.beta, t.yaw
            );
        }
    }
}

/// Player `k` set down at `at` (on whatever is under it).
fn set_down(g: &mut Game, k: usize, at: Vec3) {
    let cid = g.players[k].character.expect("on their feet");
    let y = g.floor_at(at.x, at.z, at.y + 1.5);
    g.world
        .character_mut(cid)
        .expect("a character")
        .set_position(RVec3::new(at.x, y + 0.05, at.z))
        .expect("moved");
    g.players[k].vel = Vec3::ZERO;
}

/// "hiding in a garage somewhere in town": the town's garage stands where the ground is open,
/// its door shut and the track car in it, parked (off, in first, its hand brake on). E at its
/// doorway swings the door up and open; the car is driven out through it; E at the doorway shuts
/// it again; E where the garage's spot was brings no fresh one (D-113). And it is the same garage
/// every time the town is made.
#[test]
fn the_track_car_hides_in_a_garage() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    g.step();
    let (door_at, out, slot, bay) = {
        let gar = g.garage.as_ref().expect("a garage");
        (
            gar.door_at,
            gar.out,
            gar.car.expect("a car in it"),
            gar.bay.clone(),
        )
    };
    let car_at = |g: &Game, s: usize| g.body_at(g.vehs[s].built.chassis);
    for _ in 0..60 {
        g.step();
    }
    let v = &g.vehs[slot];
    let parked = v.model == "trackcar" && v.ign.run == ignition::Run::Off && v.gear == 1;
    let inside = (car_at(&g, slot) - door_at).dot(-out);
    let shut = g.garage_door_angle().expect("a door");
    println!(
        "GARAGE: doorway at ({:.1}, {:.2}, {:.1}) facing ({:.0}, {:.0}); the track car {inside:.2} m in, parked {parked}; the door at {shut:.1}°",
        door_at.x, door_at.y, door_at.z, out.x, out.z
    );
    assert!(parked && inside > 3.0 && shut.abs() < 3.0);
    // the same garage in a town made again
    let mut again = Game::new(1987, &repo_root()).expect("a game");
    again.step();
    assert_eq!(again.garage.as_ref().map(|x| x.door_at), Some(door_at));
    // E looking at the door, from outside (D-115): it swings up and open
    set_down(&mut g, 0, door_at + out * 1.2);
    g.look_at(0, door_at + Vec3::Y * 1.0);
    g.players[0].input.act += 1;
    for _ in 0..180 {
        g.step();
    }
    let open = g.garage_door_angle().expect("a door");
    println!("GARAGE: E at the doorway, 3 s later the door at {open:.1}°");
    assert!(open > 75.0, "the door at {open:.1}°");
    // in, out through the doorway: 1.2 s of W in first, then S
    g.enter_running(0, slot).expect("in it");
    for i in 0..240 {
        g.players[0].input.f = if i < 72 { 1.0 } else { -1.0 };
        g.step();
    }
    g.players[0].input.f = 0.0;
    let outside = (car_at(&g, slot) - door_at).dot(out);
    let lost: Vec<String> = g.vehs[slot]
        .built
        .panels
        .iter()
        .filter(|p| p.weld.is_none())
        .map(|p| p.id.clone())
        .collect();
    println!("GARAGE: driven out, {outside:.1} m out of the doorway; pieces off {lost:?}");
    assert!(
        outside > 5.0 && lost.is_empty(),
        "{outside} m out, lost {lost:?}"
    );
    // out of it, E at the doorway shuts it
    for _ in 0..60 {
        g.step();
    }
    g.out_by_door(0);
    for _ in 0..30 {
        g.step();
    }
    set_down(&mut g, 0, door_at + out * 1.2);
    g.look_at(0, door_at + Vec3::Y * 1.0);
    g.players[0].input.act += 1;
    for _ in 0..240 {
        g.step();
    }
    let shut = g.garage_door_angle().expect("a door");
    println!("GARAGE: E again, the door at {shut:.1}°");
    assert!(shut < 5.0, "the door at {shut:.1}°");
    // E where its spot was (inside: open it again first) brings no fresh one since D-113 (the
    // owner: "not the track car"): one comes home a minute after it is taken (`comeback`)
    g.players[0].input.act += 1;
    for _ in 0..180 {
        g.step();
    }
    set_down(&mut g, 0, Vec3::from(bay.spot));
    // (looking down at where its square was, D-115)
    g.look_at(0, Vec3::from(bay.spot));
    g.players[0].input.act += 1;
    for _ in 0..60 {
        g.step();
    }
    let s = g.garage.as_ref().and_then(|x| x.car).expect("a car in it");
    let still = (car_at(&g, s) - Vec3::from(bay.at)).with_y(0.0).length();
    println!(
        "GARAGE: E where its spot was: the track car still slot {s} (was {slot}), {still:.2} m from its place, {} track cars",
        g.vehs
            .iter()
            .filter(|v| v.model == "trackcar" && pose(&g.world, v.built.chassis).is_some())
            .count()
    );
    assert!(s == slot && still > 5.0, "a fresh one on E");
}

/// A launch at full throttle with the wheel at `s` for half a second, then caught as a driver
/// catches a tail stepping out: the wheel turned against the slip (`k` of the lock a degree of
/// it), the gas held, or (`lift`) let go while the slip is past 10°. The most slip (deg, past
/// 10 km/h), where it ended (deg of slip) and its speed at 4 s.
fn launch_caught(model: &'static str, s: f32, k: f32, lift: bool) -> (f32, f32, f32) {
    let mut rig = Rig::new(model);
    let (mut most, mut beta, mut kmh) = (0.0f32, 0.0f32, 0.0f32);
    for i in 0..(4.0 / DT) as usize {
        let steer = if i < 30 {
            s
        } else {
            (s - k * beta).clamp(-1.0, 1.0)
        };
        let gas = if lift && beta.abs() > 10.0 { 0.0 } else { 1.0 };
        let t = rig.step(gas, steer);
        beta = t.beta;
        if t.kmh > 10.0 {
            most = most.max(t.beta.abs());
        }
        kmh = t.kmh;
    }
    (most, beta, kmh)
}

#[test]
#[ignore = "a measure: cargo test --release -p play fastcars_catch -- --ignored --nocapture"]
fn fastcars_catch() {
    let only = std::env::var("FAST_MODEL").ok();
    for model in ["sedan", "police", "muscle", "trackcar"] {
        if only
            .as_deref()
            .is_some_and(|m| !m.split(',').any(|x| x == model))
        {
            continue;
        }
        for (k, lift) in [(0.05f32, false), (0.1, false), (0.05, true)] {
            let runs: Vec<(f32, f32, f32)> = [-0.1f32, -0.05, 0.05, 0.1]
                .iter()
                .map(|&s| launch_caught(model, s, k, lift))
                .collect();
            println!(
                "CATCH {model}, the wheel {k} a degree against the slip{}: most slip, slip and km/h at 4 s {:?}",
                if lift {
                    ", the gas let go past 10°"
                } else {
                    ""
                },
                runs.iter()
                    .map(|r| format!("{:.1}°/{:.1}°/{:.0}", r.0, r.1, r.2))
                    .collect::<Vec<_>>()
            );
        }
    }
}

/// The server's step with each car driven (full throttle and a slow weave for 10 s on the pad,
/// the town and its horde as they are): the mean and the slowest tenth (ms), after a second.
#[test]
#[ignore = "a measure: cargo test --release -p play fastcars_cost -- --ignored --nocapture"]
fn fastcars_cost() {
    for model in ["sedan", "police", "muscle", "trackcar"] {
        let mut rig = Rig::new(model);
        let mut ms: Vec<f64> = Vec::new();
        for i in 0..660 {
            let s = ((i as f32) * DT * 0.8).sin() * 0.3;
            let now = std::time::Instant::now();
            rig.step(1.0, s);
            if i >= 60 {
                ms.push(now.elapsed().as_secs_f64() * 1000.0);
            }
        }
        let mean = ms.iter().sum::<f64>() / ms.len() as f64;
        ms.sort_by(|a, b| a.total_cmp(b));
        let slow =
            ms[ms.len() * 9 / 10..].iter().sum::<f64>() / (ms.len() - ms.len() * 9 / 10) as f64;
        let objs = rig.g.vehs[rig.slot].objs.len();
        println!(
            "COST {model}: the town's step {mean:.2} ms on average, the slowest tenth {slow:.2} ms; {} bodies, {objs} drawn things",
            1 + rig.g.vehs[rig.slot].built.panels.len()
        );
    }
}

/// "over powered, hard to control": from a standstill at full throttle with the wheel a tenth
/// over either way, the muscle car's tail comes round (its slip past 30°); at half throttle with
/// the wheel a twentieth over it runs straight (under 8°), as the sedan does at full throttle;
/// and a driver turning the wheel against the slip (a tenth of the lock a degree) catches it.
///
/// Carscale (D-202's addition): made 1.21 times its size, the muscle car measured 17.9° and 16.3°
/// at full throttle against the bar's 30° (the same mass, its yaw inertia 1.46 times). The owner,
/// 2026-11-27: "i'll have to drive the muscle car to see". Ignored until then: decide after the
/// owner's drive.
#[test]
#[ignore = "carscale: 17.9°/16.3° against the bar's 30° at 1.21; the owner: \"i'll have to drive the muscle car to see\"; decide after the owner's drive"]
fn the_muscle_car_comes_round_under_power() {
    let full: Vec<f32> = [-0.1f32, 0.1]
        .iter()
        .map(|&s| launch("muscle", 1.0, s).0)
        .collect();
    let half: Vec<f32> = [-0.05f32, 0.05]
        .iter()
        .map(|&s| launch("muscle", 0.5, s).0)
        .collect();
    let sedan = launch("sedan", 1.0, 0.1).0;
    let caught = launch_caught("muscle", 0.1, 0.1, false);
    println!(
        "MUSCLE: full throttle, the wheel a tenth over, most slip {full:?}°; half, a twentieth over, {half:?}°; the sedan full {sedan:.1}°; caught: most {:.1}°, at 4 s {:.1}° and {:.0} km/h",
        caught.0, caught.1, caught.2
    );
    // (measured 48.4° and 53.6°; 0.7° and 0.8°; 1.5°; caught 7.9°, ending 0.0°: D-110's addition;
    // at first 69.8° and 70.1°, 0.9° and 0.8°, caught 10.2°)
    assert!(full.iter().all(|&b| b > 30.0), "{full:?}");
    assert!(half.iter().all(|&b| b < 8.0), "{half:?}");
    assert!(sedan < 8.0, "{sedan}");
    assert!(caught.0 < 25.0 && caught.1.abs() < 10.0, "{caught:?}");
}

/// "fast and excellent control": the track car to 100 km/h quicker than the cyber truck's 3.35
/// s (D-74), the quickest of them, and on the skid pad holding over a quarter more than the
/// sedan's 1.04 g; and the muscle car to 100 km/h quicker than the sedan.
#[test]
fn the_track_car_is_the_quickest_and_grips() {
    let track = run_of("trackcar", 1.0, 0.0);
    let muscle = run_of("muscle", 1.0, 0.0);
    let (g, kmh) = skid_pad("trackcar");
    println!(
        "TRACK CAR: 0-100 km/h {:.2} s (0-60 mph {:.2} s), top {:.1} km/h; the skid pad {g:.3} g at {kmh:.1} km/h; the muscle car 0-100 {:.2} s, top {:.1} km/h",
        track.to_100, track.to_60mph, track.top, muscle.to_100, muscle.top
    );
    assert!(track.to_100 < 3.35, "0-100 km/h in {} s", track.to_100);
    assert!(g > 1.3, "{g} g on the pad");
    assert!(muscle.to_100 < 9.5 && muscle.top > 170.0, "{muscle:?}");
}

/// "light fragile": into a wall at 30 km/h the track car's nose crushes and its lamps come off;
/// the muscle car's nose crushes as the sedan's does and it keeps its body.
#[test]
fn the_fast_cars_into_a_wall() {
    let track = into_a_wall(
        &repo_root().join(vehicle::model_path("trackcar")),
        30.0,
        0.0,
        0.0,
    );
    let muscle = into_a_wall(
        &repo_root().join(vehicle::model_path("muscle")),
        30.0,
        0.0,
        0.0,
    );
    let crushed =
        |w: &Wrecked, id: &str| w.crushed.iter().find(|(p, _)| p == id).map_or(0.0, |c| c.1);
    println!(
        "WALLS at 30 km/h: the track car lost {:?}, its nose crushed {:.2} m; the muscle car lost {:?}, its bumper crushed {:.2} m",
        track.lost,
        crushed(&track, "nose"),
        muscle.lost,
        crushed(&muscle, "front_bumper")
    );
    assert!(
        track.lost.iter().any(|p| p.starts_with("headlight")) && crushed(&track, "nose") > 0.25
    );
    assert!(muscle.lost.len() <= 2 && crushed(&muscle, "front_bumper") > 0.3);
}

/// A run up through the gears with the small corrections a player makes (the wheel weaving a
/// twenty-fifth of its lock either way, 0.4 Hz): the gas at `f` below gear `from_gear`, `f2` in it
/// and above, the
/// paddle up at 90% of the redline by the engine's revs (as the dash shows them) off the gas, 30
/// s or until it spins (slip past
/// `fishtail::SPUN`). The highest gear it reached, its most slip past 10 km/h (deg), whether it
/// spun, and its speed at the end (km/h).
fn through_the_gears(
    model: &'static str,
    f: f32,
    from_gear: i32,
    f2: f32,
) -> (i32, f32, bool, f32) {
    let mut rig = Rig::new(model);
    rig.by_revs = true;
    let (mut gear, mut most, mut kmh) = (1, 0.0f32, 0.0f32);
    for i in 0..(30.0 / DT) as usize {
        let s = (i as f32 * DT * 0.4 * std::f32::consts::TAU).sin() * 0.04;
        let gas = if rig.gear() < from_gear { f } else { f2 };
        let t = rig.step(gas, s);
        if std::env::var("FAST_TRACE").is_ok() && i % 15 == 0 {
            println!(
                "  {:.2} s: {:.1} km/h, gear {}, {:.0} rpm, slip {:.1}°, the wheel {s:.3}, the gas {gas}",
                t.t,
                t.kmh,
                t.gear,
                rig.engine_rpm(),
                t.beta
            );
        }
        kmh = t.kmh;
        gear = gear.max(t.gear);
        if t.kmh > 10.0 {
            most = most.max(t.beta.abs());
        }
        if most > super::fishtail::SPUN {
            return (gear, most, true, kmh);
        }
    }
    (gear, most, false, kmh)
}

/// On the skid pad's circle (40 m to its middle, to the right) held at `kmh` by the gas in second
/// (or higher), then the gas at `f` for 2 s still turning: its most slip before and after (deg), whether it spun.
fn kick_in_a_turn(model: &'static str, kmh_held: f32, gear: i32, f: f32) -> (f32, f32, bool) {
    const R: f32 = 40.0;
    let mut rig = Rig::new(model);
    let (start, _, _) = rig.pose();
    let file = &rig.g.vehs[rig.slot].file;
    let (lock, base) = (file.wheels.steer.to_radians(), file.wheels.wheelbase);
    let middle = start - Vec3::X * R;
    let (mut before, mut after) = (0.0f32, 0.0f32);
    let mut target = 0.0f32;
    let settle = (12.0 / DT) as usize;
    for i in 0..settle + (2.0 / DT) as usize {
        let (p, heading, vel) = rig.pose();
        let off = (p - middle).with_y(0.0);
        let e = off.length() - R;
        let tangent = Vec3::new(-off.z, 0.0, off.x).normalize();
        let mut he = tangent.x.atan2(tangent.z) - heading;
        while he > std::f32::consts::PI {
            he -= std::f32::consts::TAU;
        }
        while he < -std::f32::consts::PI {
            he += std::f32::consts::TAU;
        }
        let v = vel.with_y(0.0).length();
        let s =
            (((base / R) / lock + 0.08 * e - 0.8 * he) * (1.0 + v / STEER_FADE)).clamp(-1.0, 1.0);
        let fwd = rig.forward() * 3.6;
        target = (target + DT * 8.0).min(kmh_held);
        let mut gas = if i < settle {
            ((target - fwd) * 0.3).clamp(-0.2, 1.0)
        } else {
            f
        };
        // (up to `gear`, past 30 km/h, as a player drives a turn, not in first on the limiter)
        if i < settle && rig.gear() < gear && fwd > 30.0 && i % 30 == 0 {
            rig.g.players[0].input.ups += 1;
            gas = 0.0;
        }
        let t = rig.step(gas, s);
        if t.kmh > 10.0 {
            if i < settle {
                before = before.max(t.beta.abs());
            } else {
                after = after.max(t.beta.abs());
            }
        }
    }
    (before, after, after > super::fishtail::SPUN)
}

/// D-110's addition (the owner: "i cant even get it to fourth gear, and i can't go around a
/// turn"): through the gears fed the gas, W held, and the circle, for the muscle car beside the
/// sedan and the police car (`FAST_MODEL` to pick).
#[test]
#[ignore = "a measure: cargo test --release -p play fastcars_handful -- --ignored --nocapture"]
fn fastcars_handful() {
    let only = std::env::var("FAST_MODEL").ok();
    for model in ["sedan", "police", "muscle", "trackcar"] {
        if only
            .as_deref()
            .is_some_and(|m| !m.split(',').any(|x| x == model))
        {
            continue;
        }
        for (f, roll, f2, what) in [
            (0.7f32, 3, 1.0f32, "0.7 in first and second, then W held"),
            (0.7, 2, 1.0, "0.7 in first, then W held"),
            (1.0, 1, 1.0, "W held"),
            (0.7, 1, 0.7, "0.7 all the way"),
        ] {
            let (gear, most, spun, kmh) = through_the_gears(model, f, roll, f2);
            println!(
                "GEARS {model}, {what}: up to gear {gear}, most slip {most:.1}°{}, {kmh:.0} km/h at the end",
                if spun { ", spun" } else { "" }
            );
        }
        let r = run_by(model, 1.0, 0.0, true);
        println!(
            "RUN {model}, W held, shifting by the revs: 0-60 mph {:.2} s, 0-100 km/h {:.2} s, top {:.1} km/h",
            r.to_60mph, r.to_100, r.top
        );
        for (kmh, gear, f) in [
            (40.0f32, 2, 0.5f32),
            (40.0, 2, 1.0),
            (50.0, 2, 0.5),
            (50.0, 2, 1.0),
            (50.0, 3, 1.0),
        ] {
            let (before, after, spun) = kick_in_a_turn(model, kmh, gear, f);
            println!(
                "TURN {model}: held at {kmh} km/h in gear {gear} on the 40 m circle, most slip {before:.1}°; the gas at {f} for 2 s, {after:.1}°{}",
                if spun { ", spun" } else { "" }
            );
        }
    }
}

/// D-110's addition (the owner: "i cant even get it to fourth gear, and i can't go around a
/// turn"): fed the gas in first and second (0.7) and W held from third, with a player's small
/// corrections, the muscle car runs up to fourth without its tail coming round (under 10°); on a
/// 40 m circle at 50 km/h in second, half the gas holds it (under 10°), and W held in third steps
/// its tail out (past 15°).
#[test]
fn the_muscle_car_reaches_fourth_fed_the_gas() {
    let (gear, most, spun, kmh) = through_the_gears("muscle", 0.7, 3, 1.0);
    let (_, half, _) = kick_in_a_turn("muscle", 50.0, 2, 0.5);
    let (_, full, _) = kick_in_a_turn("muscle", 50.0, 3, 1.0);
    println!(
        "MUSCLE: fed the gas, up to gear {gear}, most slip {most:.1}°, {kmh:.0} km/h; on the circle at 50 km/h, half the gas {half:.1}°, W held in third {full:.1}°"
    );
    // (measured gear 4, 0.6°, 185 km/h; 1.3°; 28.3°. As D-110 had it: spun in first at 29 km/h,
    // 46.1°; 18.0°; 79.3°, spun)
    assert!(gear == 4 && !spun && most < 10.0, "gear {gear}, {most}°");
    assert!(half < 10.0, "{half}°");
    assert!(full > 15.0, "{full}°");
}
