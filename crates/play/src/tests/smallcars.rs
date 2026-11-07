//! The small cars and the tuk tuk (D-109): the station wagon, the short old hatchback, the mini
//! and the three-wheeler, measured as the game drives them against the sedan (and the motorbike
//! for the tuk tuk). `small_car_numbers` prints the whole table:
//! `SMALL=sedan,wagon,hatch,mini,tuktuk,motorbike cargo test -p play --release small_car_numbers
//! -- --ignored --nocapture`.

use super::*;

/// The game's player 0 in `model` on the 3 km floor (`in_a`): its slot.
fn slot_of(g: &Game) -> usize {
    match g.players[0].mode {
        Mode::Drive { veh } => veh,
        _ => panic!("not driving"),
    }
}

/// From a standstill at full gas, a paddle up at 90% of the redline (off the gas for the shift,
/// D-85): the seconds to 60 and to 100 km/h, and the most it reaches before its red line in its
/// top gear (or 60 s), km/h.
pub(super) fn run_up(model: &str) -> (f32, f32, f32) {
    let (mut g, read) = in_a(model);
    let redline = redline_of(&g, model);
    let top_gear = g.vehs[slot_of(&g)].file.gearbox.ratios.len() as i32;
    let (mut wait, mut to_60, mut to_100, mut top) = (0u32, f32::NAN, f32::NAN, 0.0f32);
    g.players[0].input.f = 1.0;
    for t in 1..=3600 {
        g.step();
        g.players[0].input.f = 1.0;
        let d = read(&g);
        let kmh = d.speed * 3.6;
        if to_60.is_nan() && kmh >= 60.0 {
            to_60 = t as f32 * DT;
        }
        if to_100.is_nan() && kmh >= 100.0 {
            to_100 = t as f32 * DT;
        }
        top = top.max(kmh);
        if d.blown || (d.gear == top_gear && on_red_line(&d, redline)) {
            break;
        }
        wait = wait.saturating_sub(1);
        if d.road > 0.9 * redline && d.gear < top_gear && wait == 0 {
            g.players[0].input.f = 0.0;
            g.players[0].input.ups += 1;
            wait = 30;
        }
    }
    (to_60, to_100, top)
}

/// The throttle (W 1) or brake (S, -1) a driver gives to hold `kmh`, and a paddle up at 90% of
/// the redline when it is short of it.
fn hold_speed(g: &mut Game, read: &dyn Fn(&Game) -> Dash, redline: f32, kmh: f32, wait: &mut u32) {
    let d = read(g);
    let top_gear = g.vehs[slot_of(g)].file.gearbox.ratios.len() as i32;
    let f = ((kmh / 3.6 - d.speed) * 0.6).clamp(-1.0, 1.0);
    g.players[0].input.f = f;
    *wait = wait.saturating_sub(1);
    if d.road > 0.9 * redline && d.gear < top_gear && *wait == 0 && f > 0.0 {
        g.players[0].input.f = 0.0;
        g.players[0].input.ups += 1;
        *wait = 30;
    }
}

/// Brought to `kmh` on the floor, then S held: the metres and seconds to a stop.
pub(super) fn stop_from(model: &str, kmh: f32) -> (f32, f32) {
    let (mut g, read) = in_a(model);
    let redline = redline_of(&g, model);
    let mut wait = 0u32;
    for _ in 0..3600 {
        if read(&g).speed * 3.6 >= kmh {
            break;
        }
        hold_speed(&mut g, &*read, redline, kmh + 10.0, &mut wait);
        g.step();
    }
    let slot = slot_of(&g);
    let from = g.body_at(g.vehs[slot].built.chassis);
    g.players[0].input.f = -1.0;
    let mut secs = f32::NAN;
    for t in 1..=1200 {
        g.step();
        if read(&g).speed.abs() < 0.3 {
            secs = t as f32 * DT;
            break;
        }
    }
    let metres = (g.body_at(g.vehs[slot].built.chassis) - from)
        .with_y(0.0)
        .length();
    (metres, secs)
}

/// The chassis's pose, its velocity and its turning.
fn motion(g: &Game, slot: usize) -> (Vec3, Quat, Vec3, Vec3) {
    let c = g.vehs[slot].built.chassis;
    let (p, r) = pose(&g.world, c).unwrap();
    let b = g.world.body(c).unwrap();
    (
        p,
        r,
        Vec3::from(b.linear_velocity()),
        Vec3::from(b.angular_velocity()),
    )
}

/// The slalom: eight cones down the floor's middle 15 m apart, the first 40 m on from where the
/// car reached `kmh` (held after by the driver's feet). The driver aims at a point on a line
/// weaving 2 m out past each cone in turn, 2.5 m and 0.3 s ahead, steering by its angle off the
/// nose (the same hands for every car: the keys' share 3 a radian). Whether it passed every cone on
/// its side with its middle clear by half its width and 10 cm, the least clearance (m), and the
/// seconds from the first cone to the last.
fn slalom(model: &str, kmh: f32) -> (bool, f32, f32) {
    let (mut g, read) = in_a(model);
    let redline = redline_of(&g, model);
    let slot = slot_of(&g);
    let half = g.vehs[slot]
        .file
        .panels
        .iter()
        .map(|p| p.at[0].abs() + p.size[0] / 2.0)
        .fold(g.vehs[slot].file.chassis.size[0] / 2.0, f32::max);
    let mut wait = 0u32;
    for _ in 0..3600 {
        if read(&g).speed * 3.6 >= kmh {
            break;
        }
        hold_speed(&mut g, &*read, redline, kmh, &mut wait);
        g.step();
    }
    let (p0, _, _, _) = motion(&g, slot);
    let (x0, z0) = (p0.x, p0.z + 40.0);
    const GAP: f32 = 15.0;
    const OUT: f32 = 2.0;
    let line = |z: f32| {
        if z < z0 - GAP / 2.0 {
            0.0
        } else {
            OUT * (std::f32::consts::PI * (z - (z0 - GAP / 2.0)) / GAP).sin()
        }
    };
    let cones: Vec<(f32, f32)> = (0..8)
        .map(|k| (z0 + k as f32 * GAP, if k % 2 == 0 { 1.0 } else { -1.0 }))
        .collect();
    let mut passed = vec![f32::NAN; cones.len()];
    let (mut t_first, mut t_last) = (f32::NAN, f32::NAN);
    let mut last_z = p0.z;
    for t in 0..(30.0 / DT) as u32 {
        let (p, r, v, _) = motion(&g, slot);
        // the cones it passed this tick: its middle's side of the line through them, beyond half
        // its width
        for (k, &(cz, side)) in cones.iter().enumerate() {
            if last_z < cz && p.z >= cz {
                passed[k] = (p.x - x0) * side - half;
                if k == 0 {
                    t_first = t as f32 * DT;
                }
                if k + 1 == cones.len() {
                    t_last = t as f32 * DT;
                }
            }
        }
        last_z = p.z;
        if p.z > cones[cones.len() - 1].0 + 5.0 {
            break;
        }
        let look = 2.5 + 0.3 * v.length();
        let aim = Vec3::new(x0 + line(p.z + look), p.y, p.z + look);
        let nose = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
        let to = (aim - p).with_y(0.0).normalize_or_zero();
        // (a turn to the left is +x here: the car's left is +X, D-25's frame)
        let off = nose.cross(to).y;
        hold_speed(&mut g, &*read, redline, kmh, &mut wait);
        g.players[0].input.s = (-3.0 * off.asin()).clamp(-1.0, 1.0);
        g.step();
    }
    let least = passed.iter().copied().fold(f32::INFINITY, f32::min);
    (least >= 0.1, least, t_last - t_first)
}

/// The fastest of `speeds` at which `model` clears the slalom, its time and least clearance.
fn best_slalom(model: &str, speeds: &[f32]) -> (f32, f32, f32, Vec<(f32, bool, f32, f32)>) {
    let mut rows = Vec::new();
    let mut best = (0.0, f32::NAN, f32::NAN);
    for &kmh in speeds {
        let (ok, least, secs) = slalom(model, kmh);
        rows.push((kmh, ok, least, secs));
        if ok {
            best = (kmh, secs, least);
        }
    }
    (best.0, best.1, best.2, rows)
}

/// A steady turn: the driver follows a circle of radius 15 m (aiming 5 m ahead on it) while the
/// speed it holds climbs 1 km/h a second from 15: the speed (km/h) at which an inside wheel
/// first stays off the ground half a second, and at which it rolls past 45° (NaN for never,
/// by 70 km/h), with the sideways g at the wheel's lifting.
fn steady_turn(model: &str) -> (f32, f32, f32) {
    let (mut g, read) = in_a(model);
    let redline = redline_of(&g, model);
    let slot = slot_of(&g);
    let mut wait = 0u32;
    let (p0, _, _, _) = motion(&g, slot);
    const R: f32 = 15.0;
    // (the circle's middle 15 m to the car's left, +x)
    let centre = p0 + Vec3::X * R;
    let (mut lift, mut tip, mut lift_g) = (f32::NAN, f32::NAN, f32::NAN);
    let mut off_for = vec![0u32; g.vehs[slot].file.wheel_count()];
    let mut target = 15.0f32;
    for _ in 0..(80.0 / DT) as u32 {
        let (p, r, v, w) = motion(&g, slot);
        let kmh = v.length() * 3.6;
        // where on the circle it is, and a point 5 m on round it (anticlockwise seen from
        // above: to the left)
        let a = (p.z - centre.z).atan2(p.x - centre.x);
        let ahead = a - 5.0 / R;
        let aim = centre + Vec3::new(ahead.cos(), 0.0, ahead.sin()) * R;
        let nose = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
        let to = (aim - p).with_y(0.0).normalize_or_zero();
        let off = nose.cross(to).y;
        hold_speed(&mut g, &*read, redline, target, &mut wait);
        g.players[0].input.s = (-2.5 * off.asin()).clamp(-1.0, 1.0);
        g.step();
        target = (target + DT).min(70.0);
        let up = (r * Vec3::Y).y;
        if tip.is_nan() && up < 45f32.to_radians().cos() {
            tip = kmh;
            break;
        }
        if let Ride::Car(id) = g.vehs[slot].built.vehicle {
            if let Ok(c) = g.world.vehicle(id) {
                for (i, n) in off_for.iter_mut().enumerate() {
                    let free = c.wheel(i as u32).is_some_and(|s| s.contact.is_none());
                    *n = if free { *n + 1 } else { 0 };
                    if lift.is_nan() && *n == 30 {
                        lift = kmh;
                        lift_g = v.length() * w.y.abs() / 9.81;
                    }
                }
            }
        }
        if target >= 70.0 && kmh < 5.0 {
            break;
        }
    }
    (lift, tip, lift_g)
}

/// A sharp turn: brought to `kmh` straight, then the wheel thrown to full left lock and held 3 s,
/// the speed held by the feet: the most it rolled (degrees) and whether it went over (past 45°).
fn sharp_turn(model: &str, kmh: f32) -> (f32, bool) {
    let (mut g, read) = in_a(model);
    let redline = redline_of(&g, model);
    let slot = slot_of(&g);
    let mut wait = 0u32;
    for _ in 0..3600 {
        if read(&g).speed * 3.6 >= kmh {
            break;
        }
        hold_speed(&mut g, &*read, redline, kmh, &mut wait);
        g.players[0].input.s = 0.0;
        g.step();
    }
    let mut most = 0.0f32;
    for _ in 0..180 {
        hold_speed(&mut g, &*read, redline, kmh, &mut wait);
        g.players[0].input.s = -1.0;
        g.step();
        let (_, r, v, w) = motion(&g, slot);
        most = most.max((r * Vec3::Y).y.clamp(-1.0, 1.0).acos().to_degrees());
        if std::env::var("TURN_TRACE").is_ok() {
            eprintln!(
                "  {model} {kmh}: {:.1} km/h, yaw rate {:.2}, up {:.4}",
                v.length() * 3.6,
                w.y,
                (r * Vec3::Y).y
            );
        }
    }
    (most, most > 45.0)
}

/// The slowest of `speeds` at which `model` goes over in a sharp turn (NaN for none), and the
/// most each rolled.
fn tips_at(model: &str, speeds: &[f32]) -> (f32, Vec<(f32, f32)>) {
    let mut rows = Vec::new();
    for &kmh in speeds {
        let (roll, over) = sharp_turn(model, kmh);
        rows.push((kmh, roll));
        if over {
            return (kmh, rows);
        }
    }
    (f32::NAN, rows)
}

/// Over a kerb: a strip 12 cm high and 0.6 m deep across the floor, met square at `kmh` (held):
/// the chassis's height from the road, highest less lowest, in the 2 s from its front wheels
/// meeting it (m), and the most it was thrown up or down (g, its vertical acceleration over 3
/// ticks), and the most it pitched (degrees).
fn over_a_kerb(model: &str, kmh: f32) -> (f32, f32, f32) {
    let (mut g, read) = in_a(model);
    let redline = redline_of(&g, model);
    let slot = slot_of(&g);
    let mut wait = 0u32;
    for _ in 0..3600 {
        if read(&g).speed * 3.6 >= kmh {
            break;
        }
        hold_speed(&mut g, &*read, redline, kmh, &mut wait);
        g.step();
    }
    for _ in 0..120 {
        hold_speed(&mut g, &*read, redline, kmh, &mut wait);
        g.step();
    }
    let (p, r, _, _) = motion(&g, slot);
    let nose = g.vehs[slot]
        .file
        .panels
        .iter()
        .map(|q| q.at[2] + q.size[2] / 2.0)
        .fold(0.0f32, f32::max);
    let kerb_z = p.z + nose + 6.0;
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(30.0, 0.06, 0.3)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(p.x, 0.06, kerb_z))
                .friction(0.9),
        )
        .unwrap();
    let wheelbase = g.vehs[slot].file.wheels.wheelbase;
    let rest = p.y;
    let _ = r;
    let (mut lo, mut hi, mut most_g, mut pitch) = (rest, rest, 0.0f32, 0.0f32);
    let mut vys = VecDeque::new();
    let mut started = None;
    for t in 0..600u32 {
        hold_speed(&mut g, &*read, redline, kmh, &mut wait);
        g.step();
        let (p, r, v, _) = motion(&g, slot);
        // (its front wheels meet the kerb as its front axle comes to it, less a wheel's radius)
        if started.is_none() && p.z + wheelbase / 2.0 + 0.3 >= kerb_z - 0.3 {
            started = Some(t);
        }
        let Some(s) = started else { continue };
        if t > s + 120 {
            break;
        }
        lo = lo.min(p.y);
        hi = hi.max(p.y);
        vys.push_back(v.y);
        if vys.len() > 4 {
            vys.pop_front();
            most_g = most_g.max(((vys[3] - vys[0]) / (3.0 * DT)).abs() / 9.81);
        }
        let n = r * Vec3::Z;
        pitch = pitch.max(n.y.asin().abs().to_degrees());
    }
    (hi - lo, most_g, pitch)
}

/// What a wall did to `model` at `kmh`, square on: how many pieces came off, which, the g.
fn wall(model: &str, kmh: f32) -> (usize, Vec<String>, f32, Vec<(String, f32)>) {
    let w = into_a_wall(&repo_root().join(vehicle::model_path(model)), kmh, 0.0, 0.0);
    (w.lost.len(), w.lost, w.g, w.crushed)
}

/// Each model's mass as filed (chassis and panels), kg.
fn mass(model: &str) -> f32 {
    let f = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    f.chassis.mass + f.panels.iter().map(|p| p.mass).sum::<f32>()
}

#[test]
#[ignore = "a measure: SMALL=sedan,wagon cargo test -p play small_car_numbers -- --ignored --nocapture"]
fn small_car_numbers() {
    let models = std::env::var("SMALL").unwrap_or("sedan,wagon,hatch,mini,tuktuk,motorbike".into());
    for m in models.split(',') {
        let (to_60, to_100, top) = run_up(m);
        let (stop_m, stop_s) = stop_from(m, 50.0);
        println!(
            "SMALL {m}: {:.0} kg; 0-60 km/h {to_60:.2} s, 0-100 {to_100:.2} s, top {top:.1} km/h; from 50 km/h stopped in {stop_m:.2} m, {stop_s:.2} s",
            mass(m)
        );
        if m != "motorbike" {
            for kmh in [30.0, 50.0] {
                let (n, lost, g, crushed) = wall(m, kmh);
                println!("SMALL {m} wall {kmh}: {n} off {lost:?}, {g:.1} g, crushed {crushed:?}");
            }
        }
    }
}

#[test]
#[ignore = "a measure: SLALOM=sedan,mini cargo test -p play slalom_numbers -- --ignored --nocapture"]
fn slalom_numbers() {
    let models = std::env::var("SLALOM").unwrap_or("sedan,mini,hatch,wagon".into());
    let speeds: Vec<f32> = std::env::var("SLALOM_KMH")
        .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
        .unwrap_or((6..=16).map(|k| k as f32 * 5.0).collect());
    for m in models.split(',') {
        let (kmh, secs, least, rows) = best_slalom(m, &speeds);
        println!("SLALOM {m}: best {kmh} km/h, {secs:.2} s through, least {least:.2} m; {rows:?}");
    }
}

#[test]
#[ignore = "a measure: TURN=sedan,tuktuk cargo test -p play turn_and_kerb_numbers -- --ignored --nocapture"]
fn turn_and_kerb_numbers() {
    let models = std::env::var("TURN").unwrap_or("sedan,tuktuk,hatch,mini".into());
    for m in models.split(',') {
        let (lift, tip, lift_g) = steady_turn(m);
        let (over, rolls) = tips_at(m, &[20.0, 30.0, 40.0, 50.0, 60.0]);
        let (bounce, kick, pitch) = over_a_kerb(m, 20.0);
        println!(
            "TURN {m}: on a 15 m circle an inside wheel up at {lift:.1} km/h ({lift_g:.2} g), over at {tip:.1}; thrown to full lock, over from {over} km/h (km/h, most roll° {rolls:?}); KERB at 20 km/h: {bounce:.3} m up and down, {kick:.2} g, pitched {pitch:.1}°"
        );
    }
}

/// The hatch: slower than the sedan to 100 km/h and at the top (the owner: "shorter old honda
/// hatchback"; a weak little engine that revs). The sedan's 10.0 s and 153.8 km/h are held by
/// `the_cars_drive_as_they_did`.
#[test]
fn the_hatch_is_slower_than_the_sedan() {
    let (to_60, to_100, top) = run_up("hatch");
    let (stop_m, _) = stop_from("hatch", 50.0);
    println!(
        "HATCH: {:.0} kg; 0-60 {to_60:.2} s, 0-100 {to_100:.2} s, top {top:.1} km/h; from 50 stopped in {stop_m:.2} m",
        mass("hatch")
    );
    assert!(mass("hatch") < 0.8 * mass("sedan"));
    assert!(to_100 > 11.0, "0 to 100 km/h in {to_100} s");
    assert!(top < 145.0, "its top {top} km/h");
    assert!(stop_m < 25.0, "from 50 km/h it stops in {stop_m} m");
}

/// The wagon: the sedan's front and drive, heavier at the back; nearly the sedan to drive.
#[test]
fn the_wagon_drives_as_a_heavier_sedan() {
    let wagon = vehicle::load(&repo_root().join(vehicle::model_path("wagon"))).unwrap();
    let sedan = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
    let behind = |f: &VehicleFile| {
        f.panels
            .iter()
            .filter(|p| p.at[2] < -1.0)
            .map(|p| p.mass)
            .sum::<f32>()
    };
    let (to_60, to_100, top) = run_up("wagon");
    println!(
        "WAGON: {:.0} kg ({:.0} behind the seats; the sedan {:.0}, {:.0}); 0-60 {to_60:.2} s, 0-100 {to_100:.2} s, top {top:.1} km/h",
        mass("wagon"),
        behind(&wagon),
        mass("sedan"),
        behind(&sedan)
    );
    assert!(mass("wagon") > mass("sedan") && behind(&wagon) > behind(&sedan) + 25.0);
    assert_eq!(wagon.engine.torque, sedan.engine.torque);
    assert!(to_100 > 9.0 && to_100 < 11.0, "0 to 100 km/h in {to_100} s");
    assert!(top > 140.0, "its top {top} km/h");
}

/// The mini through the slalom: faster than the sedan clears it ("quick and darty").
#[test]
fn the_mini_slaloms_faster_than_the_sedan() {
    let speeds: Vec<f32> = (8..=14).map(|k| k as f32 * 5.0).collect();
    let (sedan, sedan_s, _, rows_s) = best_slalom("sedan", &speeds);
    let (mini, mini_s, _, rows_m) = best_slalom("mini", &speeds);
    println!(
        "SLALOM sedan {sedan} km/h ({sedan_s:.2} s) {rows_s:?}\nSLALOM mini {mini} km/h ({mini_s:.2} s) {rows_m:?}"
    );
    assert!(mini > sedan, "the mini {mini} km/h, the sedan {sedan}");
}

/// The mini holds together better than the sedan for its weight: into a wall at 30 and 50 km/h,
/// fewer pieces come off it.
#[test]
fn the_mini_is_solid() {
    for kmh in [30.0, 50.0] {
        let (s, s_lost, s_g, _) = wall("sedan", kmh);
        let (m, m_lost, m_g, _) = wall("mini", kmh);
        println!(
            "SOLID at {kmh} km/h: the sedan lost {s} {s_lost:?} ({s_g:.1} g), the mini {m} {m_lost:?} ({m_g:.1} g)"
        );
        assert!(
            m < s || (s == 0 && m == 0),
            "{kmh} km/h: the mini lost {m}, the sedan {s}"
        );
    }
    assert!(mass("mini") < mass("sedan") && mass("mini") > 1100.0 && mass("mini") < 1250.0);
}

/// The tuk tuk: slow, light, on three wheels; it tips in a hard turn where the sedan slides,
/// and it bounces over a kerb more than the sedan does.
#[test]
fn the_tuktuk_drives_tips_and_bounces() {
    let (to_60, _, top) = run_up("tuktuk");
    let (lift, tip, lift_g) = steady_turn("tuktuk");
    let (s_lift, s_tip, _) = steady_turn("sedan");
    let speeds = [20.0, 30.0, 40.0, 50.0, 60.0];
    let (over, rolls) = tips_at("tuktuk", &speeds);
    let (s_over, s_rolls) = tips_at("sedan", &speeds);
    let (bounce, kick, pitch) = over_a_kerb("tuktuk", 20.0);
    let (s_bounce, s_kick, s_pitch) = over_a_kerb("sedan", 20.0);
    println!(
        "TUKTUK: {:.0} kg; 0-60 {to_60:.2} s, top {top:.1} km/h; on a 15 m circle a wheel up at {lift:.1} km/h ({lift_g:.2} g), over at {tip:.1} (the sedan {s_lift:.1}, {s_tip:.1}); thrown to full lock, over from {over} km/h {rolls:?} (the sedan {s_over} {s_rolls:?}); over a kerb at 20 km/h {bounce:.3} m, {kick:.2} g, {pitch:.1}° (the sedan {s_bounce:.3} m, {s_kick:.2} g, {s_pitch:.1}°)",
        mass("tuktuk")
    );
    assert!(over <= 60.0, "it never went over thrown into a turn");
    assert!(s_over.is_nan(), "the sedan went over at {s_over} km/h");
    let m = mass("tuktuk");
    assert!(m > 350.0 && m < 450.0, "{m} kg");
    assert!(to_60 > 5.0 && to_60 < 20.0, "0 to 60 km/h in {to_60} s");
    assert!(top > 60.0 && top < 110.0, "its top {top} km/h");
    assert!(!lift.is_nan(), "a wheel never came up");
    assert!(s_tip.is_nan(), "the sedan rolled over at {s_tip}");
    assert!(
        bounce > s_bounce || kick > s_kick,
        "no bumpier than the sedan"
    );
}

/// The tuk tuk's bench seats two (D-82's riding shotgun, D-109): E looking at its right half
/// seats one there, at its left half a second (D-115), each in a seat of their own with what they carry;
/// it is open (D-86: not one of the closed cars), so they can be bitten and shot.
#[test]
fn two_ride_in_the_tuktuks_bench() {
    use crate::seats::Car;
    use crate::seats::tests::{press_e, put, two_aboard};
    let (mut g, car) = two_aboard("tuktuk");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    assert_eq!(g.passenger_seats(car), 2);
    press_e(&mut g, 1);
    assert_eq!(g.riding(1), Some(car), "the first on the bench");
    let (left, rot) = g.passenger_seat_n(car, 1).expect("the bench's left half");
    put(&mut g, 2, left + rot * Vec3::new(1.2, 0.0, 0.0));
    for _ in 0..30 {
        g.step();
    }
    // (looking at the bench's left half, D-115)
    let door = g.door_at(car, Some(1));
    g.look_at(2, door);
    press_e(&mut g, 2);
    assert_eq!(g.riding(2), Some(car), "the second on the bench");
    for _ in 0..30 {
        g.step();
    }
    let Car::Jolt(slot) = car else { unreachable!() };
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    // the driver's hands on the bars' grips (`arms::bars_of`)
    let (bars, half, _) = crate::arms::bars_of("tuktuk").unwrap();
    let kit = g.pkit.as_ref().unwrap();
    let now = g.players[0].stride.pose.clone().expect("seated");
    for (side, part) in [(0usize, h::FOREARM_L), (1, h::FOREARM_R)] {
        let hand = cr.inverse() * (kit.arms.hand_at(side, now[part]) - cp);
        let grip = bars + Vec3::X * half * if side == 0 { 1.0 } else { -1.0 };
        println!("TUKTUK BARS: the driver's {side} hand {hand:?}, its grip {grip:?}");
        assert!(hand.distance(grip) < 0.08, "the {side} hand off its grip");
    }
    let at = |k: usize| cr.inverse() * (g.rider_seat(k).unwrap().0 - cp);
    let (a, b) = (at(1), at(2));
    println!("TUKTUK BENCH: the riders' seats at {a:?} and {b:?} in its frame");
    assert!(
        a.x < -0.1 && b.x > 0.1 && a.z < -0.2 && b.z < -0.2,
        "both on the bench"
    );
    assert!(!crate::windows::CLOSED.contains(&"tuktuk"), "open");
    // (a third finds no seat)
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    put(&mut g, 3, left + rot * Vec3::new(1.2, 0.0, 0.0));
    for _ in 0..30 {
        g.step();
    }
    let door = g.door_at(car, Some(1));
    g.look_at(3, door);
    press_e(&mut g, 3);
    assert_eq!(g.riding(3), None, "no third seat");
    // out on their own sides, each looking that way (D-115)
    g.leave_by_door(2);
    g.leave_by_door(1);
    let feet = |g: &Game, k: usize| {
        g.players[k]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .unwrap()
    };
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let (l, r) = (
        cr.inverse() * (feet(&g, 2) - cp),
        cr.inverse() * (feet(&g, 1) - cp),
    );
    println!("TUKTUK BENCH: out at {l:?} (left) and {r:?} (right)");
    assert!(l.x > 1.0 && r.x < -1.0, "each out on their own side");
}

/// The tuk tuk has no doors (its sides open, D-109): with its engine off, E looking to either
/// side gets its driver off on that side, as the motorbike's rider (D-96 addition); looking ahead,
/// E starts it.
#[test]
fn off_the_tuktuk_either_side() {
    use crate::seats::Car;
    let (mut g, _read) = in_a("tuktuk");
    let slot = slot_of(&g);
    let car = Car::Jolt(slot);
    assert!(crate::ignition::doorless("tuktuk"));
    // (out and in again with the engine off: in_a starts it)
    g.key_press(0);
    for _ in 0..60 {
        g.step();
    }
    let mut side_of = |g: &mut Game, look: f32| -> Option<f32> {
        g.players[0].input.look = [look, 0.0];
        g.key_press(0);
        g.players[0].input.look = [0.0, 0.0];
        g.step();
        let (p, r) = g.car_pose(car)?;
        let cid = g.players[0].character?;
        let feet = Vec3::from(g.world.character(cid).ok()?.position());
        let off = (g.players[0].mode == Mode::Walk).then(|| (feet - p).dot(r * Vec3::X));
        // (in again by its left, the engine left off)
        let side = p + r * Vec3::new(1.6, 0.0, 0.0);
        let y = g.floor_at(side.x, side.z, side.y + 1.5);
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(side.x, y + 0.05, side.z))
            .unwrap();
        for _ in 0..10 {
            g.step();
        }
        // (looking at its driver's side, D-115)
        let door = g.door_at(car, None);
        g.look_at(0, door);
        g.key_press(0);
        g.step();
        off
    };
    let running = g.ign(car).running();
    let right = side_of(&mut g, -1.2);
    let left = side_of(&mut g, 1.2);
    g.players[0].input.look = [0.0, 0.0];
    g.key_press(0);
    for _ in 0..(1.5 / DT) as usize {
        g.step();
    }
    let on = matches!(g.players[0].mode, Mode::Drive { .. });
    println!(
        "TUKTUK OFF: running before {running}; looking right off at {right:?} m across (its left +), looking left {left:?}; looking ahead, E kept the driver on: {on}"
    );
    assert!(!running, "its engine off first");
    assert!(
        right.is_some_and(|x| x < -0.5),
        "off on the right: {right:?}"
    );
    assert!(left.is_some_and(|x| x > 0.5), "off on the left: {left:?}");
    assert!(on, "looking ahead, E starts it");
}

/// The town's abandoned cars (D-109): some wagons and hatches among the sedans, chosen without
/// the town's random numbers (`town_cars`), the first and the last still sedans.
#[test]
fn the_town_parks_wagons_and_hatches_among_the_sedans() {
    let g = Game::new(1987, &repo_root()).expect("a game");
    let lot = g.lot_slots();
    let town: Vec<&str> = g
        .vehs
        .iter()
        .enumerate()
        .filter(|(i, v)| !lot.contains(i) && ["sedan", "wagon", "hatch"].contains(&v.model))
        .map(|(_, v)| v.model)
        .collect();
    let count = |m: &str| town.iter().filter(|&&t| t == m).count();
    println!(
        "TOWN CARS seed 1987: {} in all, {} sedans, {} wagons, {} hatches",
        town.len(),
        count("sedan"),
        count("wagon"),
        count("hatch")
    );
    assert_eq!(town.len(), g.city.cars.len());
    assert!(count("wagon") >= 2 && count("hatch") >= 2 && count("sedan") > town.len() / 3);
    assert_eq!((town[0], town[town.len() - 1]), ("sedan", "sedan"));
    // parked: off, in first, the hand brake on (D-53, D-96), and none moved in its first 2 s
    let mut g = g;
    let cars: Vec<usize> = (0..g.vehs.len())
        .filter(|i| !lot.contains(i) && ["wagon", "hatch"].contains(&g.vehs[*i].model))
        .collect();
    let before: Vec<Vec3> = cars
        .iter()
        .map(|&s| g.body_at(g.vehs[s].built.chassis))
        .collect();
    for _ in 0..120 {
        g.step();
    }
    for (k, &s) in cars.iter().enumerate() {
        let moved = (g.body_at(g.vehs[s].built.chassis) - before[k])
            .with_y(0.0)
            .length();
        assert!(
            moved < 0.05,
            "the {} in slot {s} moved {moved} m",
            g.vehs[s].model
        );
        assert_eq!(g.vehs[s].ign.code(), 0, "off");
    }
}

/// What a small car costs the server: player 0 driving `model` on the floor (the whole town
/// about it), full gas and the wheel swinging, 10 s; the median and the mean step, ms (wall
/// clock; `LAB_JOBS=single` keeps the world on one core).
#[test]
#[ignore = "a measure: COST=sedan,wagon LAB_JOBS=single cargo test -p play small_car_cost -- --ignored --nocapture"]
fn small_car_cost() {
    let models = std::env::var("COST").unwrap_or("sedan,wagon,hatch,mini,tuktuk".into());
    for m in models.split(',') {
        let (mut g, _read) = in_a(m);
        let mut ms = Vec::new();
        for t in 0..600 {
            g.players[0].input.f = 1.0;
            g.players[0].input.s = (t as f32 * DT * 1.5).sin() * 0.4;
            let t0 = std::time::Instant::now();
            g.step();
            ms.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        let mean = ms.iter().sum::<f64>() / ms.len() as f64;
        ms.sort_by(|a, b| a.total_cmp(b));
        println!(
            "COST {m}: a step {:.2} ms median, {mean:.2} mean, {:.2} at the 90th, driven 10 s",
            ms[ms.len() / 2],
            ms[ms.len() * 9 / 10]
        );
    }
}

#[test]
#[ignore = "a measure: SHARP=sedan:40,tuktuk:30 cargo test -p play sharp_numbers -- --ignored --nocapture"]
fn sharp_numbers() {
    let runs = std::env::var("SHARP").unwrap_or("sedan:40,tuktuk:40".into());
    for r in runs.split(',') {
        let (m, k) = r.split_once(':').unwrap();
        let kmh: f32 = k.parse().unwrap();
        let (roll, over) = sharp_turn(m, kmh);
        println!("SHARP {m} at {kmh} km/h: rolled {roll:.1}° at the most, over {over}");
    }
}
