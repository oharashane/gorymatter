//! The small cars and the tuk tuk (D-109): the station wagon, the short old hatchback, the mini
//! and the three-wheeler, measured as the game drives them against the sedan (and the motorbike
//! for the tuk tuk). `small_car_numbers` prints the whole table:
//! `SMALL=sedan,wagon,hatch,mini,tuktuk,motorbike cargo test -p play --release small_car_numbers
//! -- --ignored --nocapture`.

use super::fishtail::{Move, Rig, Verdict, judge};
use super::grip::{cruise, to_speed};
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

/// From a standstill with the floor held, the seconds to 60 mph (96.56 km/h) and to 100 km/h.
/// The driver changes up as `run_up`'s does (`steady` false: at 0.9 of the red line on the road)
/// or as `numbers`' does (`steady`, D-160's `change_up`: that, or after a moment on the limiter),
/// so two cars are compared by the same hands (the wagon against the sedan, D-109's 2026-11-14
/// addition).
pub(super) fn launch(model: &str, steady: bool) -> (f32, f32) {
    let (mut g, read) = in_a(model);
    let redline = redline_of(&g, model);
    let top_gear = g.vehs[slot_of(&g)].file.gearbox.ratios.len() as i32;
    let (mut wait, mut limited, mut to_60mph) = (0u32, 0u32, f32::NAN);
    g.players[0].input.f = 1.0;
    for t in 1..=3600 {
        g.step();
        g.players[0].input.f = 1.0;
        let d = read(&g);
        let kmh = d.speed * 3.6;
        if to_60mph.is_nan() && kmh >= 96.56 {
            to_60mph = t as f32 * DT;
        }
        if kmh >= 100.0 {
            return (to_60mph, t as f32 * DT);
        }
        if d.blown {
            break;
        }
        wait = wait.saturating_sub(1);
        let up = if steady {
            change_up(&d, redline, &mut limited)
        } else {
            d.road > 0.9 * redline
        };
        if up && d.gear < top_gear && wait == 0 {
            // (off the gas for the shift, D-85)
            g.players[0].input.f = 0.0;
            g.players[0].input.ups += 1;
            wait = 30;
            limited = 0;
        }
    }
    (to_60mph, f32::NAN)
}

/// The wagon and the sedan launched by both drivers (`WAGON_VS=wagon,sedan`; `GORYMATTER_ROOT` at
/// a copy of the files tries a wagon changed): to 60 mph and to 100 km/h, and the top as `run_up`
/// reads it.
#[test]
#[ignore = "a measure: cargo test --release -p play wagon_vs_sedan -- --ignored --nocapture"]
fn wagon_vs_sedan() {
    let models = std::env::var("WAGON_VS").unwrap_or("wagon,sedan".into());
    for m in models.split(',') {
        let (a60, a100) = launch(m, false);
        let (b60, b100) = launch(m, true);
        let (_, _, top) = run_up(m);
        println!(
            "WAGONVS {m}: {:.0} kg; run_up's driver 0-60 mph {a60:.2} s, 0-100 km/h {a100:.2} s; the steady driver {b60:.2} s, {b100:.2} s; top {top:.1} km/h ({:.1} mph)",
            mass(m),
            top / 1.609344
        );
    }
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
    // (the run-up with the wheel kept to the floor's middle, as D-160 keeps the bonnet test's: left
    // straight, the mini drifted 65 m aside on its way to 65 km/h and went off the floor's side
    // before the first cone, D-160's 2026-11-15 addition)
    let (middle, _, _, _) = motion(&g, slot);
    for _ in 0..3600 {
        if read(&g).speed * 3.6 >= kmh {
            break;
        }
        hold_speed(&mut g, &*read, redline, kmh, &mut wait);
        let (p, r, _, _) = motion(&g, slot);
        let nose = r * Vec3::Z;
        g.players[0].input.s =
            (0.4 * (p.x - middle.x) + 2.0 * nose.x.atan2(nose.z)).clamp(-1.0, 1.0);
        g.step();
    }
    g.players[0].input.s = 0.0;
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
        // (`SLALOM_TRACE` prints the chassis every tick: where, how fast, how it turns, how far
        // over, and its speed as a crash is judged, `ignition::crash_speed`)
        if std::env::var_os("SLALOM_TRACE").is_some() {
            let (p, r, v, w) = motion(&g, slot);
            eprintln!(
                "SLTRACE {model} {kmh} t {:.3} at {:.2} {:.3} {:.2} v {:.2} {:.2} {:.2} ({:.2}) w {:.2} up {:.3} crash {:.2}",
                t as f32 * DT,
                p.x,
                p.y,
                p.z,
                v.x,
                v.y,
                v.z,
                v.length(),
                w.length(),
                (r * Vec3::Y).y,
                crate::ignition::crash_speed(v, r)
            );
        }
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

/// How much later than the sedan the wagon reaches 100 km/h at the least, by either driver (s).
const WAGON_LATER: f32 = 0.3;

/// The wagon: the sedan's front and drive, heavier at the back; nearly the sedan to drive, and
/// slower than it to 100 km/h, both measured here by the same driver (the owner, 2026-11-14: "the
/// wagon should be slower than the sedan"; it had a bar of 9 to 11 s, set by the sedan's 10 s).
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
    // (both cars to 100 km/h in this run, by both drivers: `run_up`'s and D-160's steadier one)
    let ((_, wagon_100), (_, sedan_100)) = (launch("wagon", false), launch("sedan", false));
    let ((_, wagon_steady), (_, sedan_steady)) = (launch("wagon", true), launch("sedan", true));
    println!(
        "WAGON: {:.0} kg ({:.0} behind the seats; the sedan {:.0}, {:.0}); 0-60 {to_60:.2} s, 0-100 {to_100:.2} s, top {top:.1} km/h; to 100 km/h the wagon {wagon_100:.2} s and the sedan {sedan_100:.2} s, by the steady driver {wagon_steady:.2} and {sedan_steady:.2}",
        mass("wagon"),
        behind(&wagon),
        mass("sedan"),
        behind(&sedan)
    );
    assert!(mass("wagon") > mass("sedan") && behind(&wagon) > behind(&sedan) + 25.0);
    assert_eq!(wagon.engine.torque, sedan.engine.torque);
    assert!(
        wagon_100 >= sedan_100 + WAGON_LATER && wagon_steady >= sedan_steady + WAGON_LATER,
        "0 to 100 km/h: the wagon {wagon_100} and {wagon_steady} s, the sedan {sedan_100} and {sedan_steady} s"
    );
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
    // (lighter than the hatch since it was made smaller, D-109's 2026-11-06 addition)
    assert!(
        mass("mini") < mass("hatch") && mass("mini") > 750.0,
        "{} kg",
        mass("mini")
    );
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

// ---- D-109's 2026-11-06 addition: the wagon on its springs, the mini smaller than the hatch ----

/// `model`'s file as the game tunes it: the one at `path` (master's, kept to compare) or the
/// repo's.
fn tuned_file(model: &str, path: Option<&str>) -> VehicleFile {
    let p = path.map_or_else(
        || repo_root().join(vehicle::model_path(model)),
        std::path::PathBuf::from,
    );
    let mut f = vehicle::load(&p).unwrap();
    if path.is_none() {
        // (the measure's knobs, the file's own numbers before the game's tune:
        // `SPRUNG_FREQ=rear,front`, `SPRUNG_DAMPING`, `SPRUNG_ANTI_ROLL`)
        let num = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok());
        if let Ok(v) = std::env::var("SPRUNG_FREQ") {
            let hz: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
            f.wheels.frequency = hz[0];
            f.wheels.front_frequency = hz.get(1).copied();
        }
        if let Some(d) = num("SPRUNG_DAMPING") {
            f.wheels.damping = d;
        }
        if let Some(a) = num("SPRUNG_ANTI_ROLL") {
            f.wheels.anti_roll = a;
        }
        // (`SPRUNG_SET=steer=36,wheelbase=2.2,...`: more of the file's numbers)
        for kv in std::env::var("SPRUNG_SET").unwrap_or_default().split(',') {
            let Some((k, v)) = kv.split_once('=') else {
                continue;
            };
            let v: f32 = v.parse().unwrap();
            match k {
                "steer" => f.wheels.steer = v,
                "wheelbase" => f.wheels.wheelbase = v,
                "track" => f.wheels.track = v,
                "grip" => f.wheels.grip = v,
                "rear_grip" => f.wheels.rear_grip = v,
                "radius" => f.wheels.radius = v,
                "width" => f.wheels.width = v,
                "com_z" => f.chassis.centre_of_mass[2] = v,
                "com_y" => f.chassis.centre_of_mass[1] = v,
                "kg" => f.chassis.mass = v,
                "torque" => f.engine.torque = v,
                "brake" => f.wheels.brake = v,
                "final" => f.gearbox.final_ratio = v,
                "inertia" => f.wheels.inertia = v,
                "grip_along" => f.wheels.grip_along = v,
                _ => panic!("SPRUNG_SET: no {k}"),
            }
        }
    }
    tune(&mut f);
    f
}

/// A fresh `model` on the fishtail pad made from `path`'s file or its own, driven as a keyboard
/// player drives (W, S, A and D on or off, the paddle up by the dash's revs), as D-110's
/// `grip_table` drives every car.
fn rig_of(model: &'static str, path: Option<&str>) -> Rig {
    let file = tuned_file(model, path);
    let mut r = Rig::with_file(model, move |f| *f = file);
    r.by_revs = true;
    r.t = 0.0;
    r
}

/// Its wheels now: how many stand on their bump stops (counted as `grip_table` counts them),
/// how many are off the ground, and each spring's length (m).
fn wheels_now(r: &Rig) -> (usize, usize, Vec<f32>) {
    match r.g.vehs[r.slot].built.vehicle {
        Ride::Car(id) => r.g.world.vehicle(id).map_or((0, 0, vec![]), |c| {
            let w = c.wheels();
            (
                w.iter()
                    .filter(|w| w.contact.is_some() && w.hit_hard_point)
                    .count(),
                w.iter().filter(|w| w.contact.is_none()).count(),
                w.iter().map(|w| w.suspension_length).collect(),
            )
        }),
        Ride::Bike(_) => (0, 0, vec![]),
        Ride::Tracked(_) => (0, 0, vec![]),
    }
}

/// Its left side's rise against level (deg). D turns it right, so it leans out of a D turn with
/// its left side down, a negative rise.
fn left_rise(r: &Rig) -> f32 {
    pose(&r.g.world, r.g.vehs[r.slot].built.chassis).map_or(0.0, |(_, q)| {
        (q * Vec3::X).y.clamp(-1.0, 1.0).asin().to_degrees()
    })
}

/// How a car rides on its springs and drives (`sprung`).
#[derive(Debug, Default, Clone)]
struct Sprung {
    /// standing 2 s after it is made, the engine running, nothing pressed: wheels on their
    /// stops, each spring's length (m)
    stand_stops: usize,
    stand: Vec<f32>,
    /// straight at 60 km/h, the speed held 2 s: the most on their stops at once, each spring's
    /// mean length
    straight_stops: usize,
    straight: Vec<f32>,
    /// a held turn at 60 km/h (D 3 s, W held, then 5 s straight): its judge, the most wheels on
    /// their stops at once and off the ground, the most it leaned out while D was held (deg) and
    /// its mean lean over the last second of it; then the same with the speed held (the gas fed)
    held: Verdict,
    held_stops: usize,
    held_off: usize,
    held_lean: f32,
    held_lean_end: f32,
    fed: Verdict,
    fed_stops: usize,
    fed_lean: f32,
    /// a lane change at 80 km/h (D 0.5 s, A 0.5 s, W held): its judge, the most on their stops
    /// at once, the most it leaned either way
    lane: Verdict,
    lane_stops: usize,
    lane_lean: f32,
    /// 0 to 100 km/h (s, W held), the most it reaches (km/h, on its red line in its top gear or
    /// no faster in 5 s), from 50 km/h to a stop (m, S held)
    to_100: f32,
    top: f32,
    stop: f32,
    /// over a strip 12 cm high and 0.6 m deep met square at 18, 20 and 22 km/h (the speed held),
    /// the middle of the three by its first: its body's
    /// height highest less lowest in the 2 s from its front wheels meeting it (m), the most it
    /// pitched (deg); after its back wheels are over, how many times its rise or fall turned
    /// past 0.05 m/s, and the seconds until its body moved up or down slower than that for good
    strip: f32,
    strip_pitch: f32,
    strip_swings: u32,
    strip_settle: f32,
}

/// Over a strip as `over_a_kerb`'s, on the fishtail pad (`Sprung::strip`'s four).
fn over_a_strip(r: &mut Rig, kmh: f32) -> (f32, f32, u32, f32) {
    to_speed(r, kmh);
    let (p, _, _) = r.pose();
    let file = &r.g.vehs[r.slot].file;
    let nose = file
        .panels
        .iter()
        .map(|q| q.at[2] + q.size[2] / 2.0)
        .fold(0.0f32, f32::max);
    let (half, radius) = (file.wheels.wheelbase / 2.0, file.wheels.radius);
    let kerb_z = p.z + nose + 6.0;
    r.g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(30.0, 0.06, 0.3)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(p.x, 0.06, kerb_z))
                .friction(0.9),
        )
        .unwrap();
    let chassis = r.g.vehs[r.slot].built.chassis;
    let (mut lo, mut hi, mut pitch) = (f32::MAX, f32::MIN, 0.0f32);
    let (mut met, mut over) = (None, None);
    let (mut swings, mut side, mut last_fast) = (0u32, 0.0f32, 0.0f32);
    for i in 0..(8.0 / DT) as u32 {
        let t = i as f32 * DT;
        let f = cruise(r, kmh);
        r.step(f, 0.0);
        let Some((p, q)) = pose(&r.g.world, chassis) else {
            break;
        };
        let vy =
            r.g.world
                .body(chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).y);
        if met.is_none() && p.z + half + radius >= kerb_z - 0.3 {
            met = Some(t);
        }
        if over.is_none() && p.z - half - radius > kerb_z + 0.3 {
            over = Some(t);
        }
        if let Some(m) = met
            && t <= m + 2.0
        {
            lo = lo.min(p.y);
            hi = hi.max(p.y);
            pitch = pitch.max((q * Vec3::Z).y.clamp(-1.0, 1.0).asin().to_degrees().abs());
        }
        if let Some(o) = over {
            if t > o + 4.0 {
                break;
            }
            // (a swing: its vertical speed past 0.05 m/s the other way from the last)
            if vy.abs() > 0.05 {
                last_fast = t - o;
                if vy.signum() != side {
                    if side != 0.0 {
                        swings += 1;
                    }
                    side = vy.signum();
                }
            }
        }
    }
    (hi - lo, pitch, swings, last_fast)
}

/// From a standstill, W held: the seconds to 100 km/h, and the most it reaches (km/h) on its red
/// line in its top gear, no faster in 5 s, or at the pad's end (`SPRUNG_TOP` says which).
fn run_to_top(model: &'static str, path: Option<&str>) -> (f32, f32) {
    let mut r = rig_of(model, path);
    let file = &r.g.vehs[r.slot].file;
    let (redline, top_gear) = (file.engine.rpm[1], file.gearbox.ratios.len() as i32);
    let (mut to_100, mut top, mut red, mut since) = (f32::NAN, 0.0f32, 0u32, 0u32);
    let mut mark = 0.0f32;
    for i in 0..(90.0 / DT) as u32 {
        let t = r.step(1.0, 0.0);
        if to_100.is_nan() && t.kmh >= 100.0 {
            to_100 = (i + 1) as f32 * DT;
        }
        // (no faster: not 0.1 km/h past where it last was for 5 s)
        if t.kmh > mark + 0.1 {
            (mark, since) = (t.kmh, 0);
        } else {
            since += 1;
        }
        top = top.max(t.kmh);
        red = if r.gear() == top_gear && r.engine_rpm() >= 0.97 * redline {
            red + 1
        } else {
            0
        };
        if red > 60 || since > (5.0 / DT) as u32 || t.at.z > 1400.0 {
            if std::env::var("SPRUNG_TOP").is_ok() {
                println!(
                    "TOP {model}: {:.1} km/h at {:.1} s, gear {}, {:.0} rpm, at z {:.0} ({})",
                    t.kmh,
                    (i + 1) as f32 * DT,
                    r.gear(),
                    r.engine_rpm(),
                    t.at.z,
                    if red > 60 {
                        "its red line"
                    } else if t.at.z > 1400.0 {
                        "the pad's end"
                    } else {
                        "no faster"
                    }
                );
            }
            break;
        }
    }
    (to_100, top)
}

/// `model` (from `path`'s file, or its own) on its springs and driven: `Sprung`.
fn sprung(model: &'static str, path: Option<&str>, parts: &str) -> Sprung {
    let mut m = Sprung::default();
    let parts: Vec<&str> = parts.split(',').collect();
    // standing, then straight at 60
    if parts.contains(&"stand") {
        let mut r = rig_of(model, path);
        for _ in 0..(2.0 / DT) as u32 {
            r.step(0.0, 0.0);
        }
        (m.stand_stops, _, m.stand) = wheels_now(&r);
        to_speed(&mut r, 60.0);
        let n = (2.0 / DT) as u32;
        let mut mean = vec![0.0f32; m.stand.len()];
        for _ in 0..n {
            let f = cruise(&r, 60.0);
            r.step(f, 0.0);
            let (stops, _, springs) = wheels_now(&r);
            m.straight_stops = m.straight_stops.max(stops);
            for (a, b) in mean.iter_mut().zip(&springs) {
                *a += b / n as f32;
            }
        }
        m.straight = mean;
    }
    // the held turn, W held and fed
    for fed in [false, true] {
        if !parts.contains(&if fed { "fed" } else { "held" }) {
            continue;
        }
        let mut r = rig_of(model, path);
        to_speed(&mut r, 60.0);
        let mv = Move::Held;
        let (mut stops, mut off, mut lean, mut end) = (0usize, 0usize, 0.0f32, Vec::new());
        let mut ticks = Vec::new();
        for i in 0..(mv.length() / DT).round() as u32 {
            let t = i as f32 * DT;
            let (f, s) = mv.keys(t);
            let f = if fed { cruise(&r, 60.0) } else { f };
            let tick = r.step(f, s);
            if std::env::var("SPRUNG_TRACE").is_ok() && i % 6 == 0 && t < 5.0 {
                let w = r.wheels();
                println!(
                    "TRACE {model} {}: {t:.2} s, {:.1} km/h, gear {}, {:.0} rpm, yaw {:.1}°/s, slip {:.1}°, lean {:.2}°, wheel slips {:?}, loads {:?}",
                    if fed { "fed" } else { "held" },
                    tick.kmh,
                    tick.gear,
                    r.engine_rpm(),
                    tick.yaw,
                    tick.beta,
                    -left_rise(&r),
                    w.iter()
                        .map(|x| format!("{:.1}°/{:.2}", x.0, x.2))
                        .collect::<Vec<_>>(),
                    w.iter().map(|x| format!("{:.0}", x.1)).collect::<Vec<_>>()
                );
            }
            ticks.push(tick);
            let (st, of, _) = wheels_now(&r);
            stops = stops.max(st);
            off = off.max(of);
            if t < mv.release() {
                lean = lean.max(-left_rise(&r));
                if t >= mv.release() - 1.0 {
                    end.push(-left_rise(&r));
                }
            }
        }
        if fed {
            (m.fed, m.fed_stops, m.fed_lean) = (judge(mv, &ticks), stops, lean);
        } else {
            (m.held, m.held_stops, m.held_off, m.held_lean) = (judge(mv, &ticks), stops, off, lean);
            m.held_lean_end = end.iter().sum::<f32>() / end.len().max(1) as f32;
        }
    }
    // the lane change at 80
    if parts.contains(&"lane") {
        let mut r = rig_of(model, path);
        to_speed(&mut r, 80.0);
        let mv = Move::Lane(0.5);
        let mut ticks = Vec::new();
        for i in 0..(mv.length() / DT).round() as u32 {
            let (f, s) = mv.keys(i as f32 * DT);
            ticks.push(r.step(f, s));
            m.lane_stops = m.lane_stops.max(wheels_now(&r).0);
            m.lane_lean = m.lane_lean.max(left_rise(&r).abs());
        }
        m.lane = judge(mv, &ticks);
    }
    if parts.contains(&"top") {
        (m.to_100, m.top) = run_to_top(model, path);
    }
    // a stop from 50
    if parts.contains(&"stop") {
        let mut r = rig_of(model, path);
        r.up_to(50.0, 60.0);
        let (a, _, _) = r.pose();
        for _ in 0..(10.0 / DT) as usize {
            if r.step(-1.0, 0.0).kmh < 0.3 {
                break;
            }
        }
        let (b, _, _) = r.pose();
        m.stop = (b - a).with_y(0.0).length();
    }
    // over the strip at 18, 20 and 22 km/h: the middle one by how far it went up and down (a
    // tyre meets a step as a blow, and where in a tick it meets it changes it)
    if parts.contains(&"strip") {
        let mut runs: Vec<(f32, f32, u32, f32)> = [18.0, 20.0, 22.0]
            .iter()
            .map(|&kmh| over_a_strip(&mut rig_of(model, path), kmh))
            .collect();
        runs.sort_by(|a, b| a.0.total_cmp(&b.0));
        (m.strip, m.strip_pitch, m.strip_swings, m.strip_settle) = runs[1];
    }
    m
}

fn show_sprung(m: &Sprung) -> String {
    let settle = |s: f32| {
        if s.is_finite() {
            format!("{s:.2} s")
        } else {
            ">5 s".into()
        }
    };
    let v = |v: &Verdict| {
        format!(
            "most yaw {:.1}°/s, slip {:.1}°, {} swings, settled {}{}",
            v.peak_yaw,
            v.peak_beta,
            v.swings,
            settle(v.settle),
            if v.spun { ", SPUN" } else { "" }
        )
    };
    let n = m.stand.len();
    format!(
        "standing {} of {n} on stops, springs {:.3?} m | straight at 60: {} on stops at most, springs {:.3?} m | held turn at 60, W held: {}, on stops {} at most, off the ground {}, leaned out {:.2}° at most ({:.2}° its last second) | fed: {}, on stops {}, leaned {:.2}° | lane change at 80: {}, on stops {}, leaned {:.2}° | 0-100 {:.2} s, top {:.1} km/h, stop from 50 {:.2} m | over a 12 cm strip at 18 to 22 (the middle run): {:.3} m up and down, pitched {:.1}°, {} swings after, still in {:.2} s",
        m.stand_stops,
        m.stand,
        m.straight_stops,
        m.straight,
        v(&m.held),
        m.held_stops,
        m.held_off,
        m.held_lean,
        m.held_lean_end,
        v(&m.fed),
        m.fed_stops,
        m.fed_lean,
        v(&m.lane),
        m.lane_stops,
        m.lane_lean,
        m.to_100,
        m.top,
        m.stop,
        m.strip,
        m.strip_pitch,
        m.strip_swings,
        m.strip_settle,
    )
}

/// The springs' table (`SPRUNG=wagon,wagon@FILE,mini`: a model, or a model made from another
/// file, master's kept to compare; `SPRUNG_DO=drive,top,kerb,wall` for some of it, and
/// `SPRUNG_PARTS=stand,held,fed,lane,top,stop,strip` for some of the driving).
#[test]
#[ignore = "a measure: SPRUNG=wagon,wagon@FILE cargo test -p play --release sprung_numbers -- --ignored --nocapture"]
fn sprung_numbers() {
    let list = std::env::var("SPRUNG").unwrap_or("wagon,mini,hatch,sedan".into());
    let doing = std::env::var("SPRUNG_DO").unwrap_or("drive,kerb,wall".into());
    for item in list.split(',') {
        let (model, path) = match item.split_once('@') {
            Some((m, p)) => (m, Some(p)),
            None => (item, None),
        };
        let model: &'static str = Box::leak(model.to_string().into_boxed_str());
        let name = if path.is_some() { "before" } else { "now" };
        let file = tuned_file(model, path);
        let kg = file.chassis.mass + file.panels.iter().map(|p| p.mass).sum::<f32>();
        if doing.contains("drive") {
            let clock = std::time::Instant::now();
            let parts = std::env::var("SPRUNG_PARTS")
                .unwrap_or("stand,held,fed,lane,top,stop,strip".into());
            let m = sprung(model, path, &parts);
            println!(
                "SPRUNG {model} {name}: {kg:.0} kg; {} ({:.0} s)",
                show_sprung(&m),
                clock.elapsed().as_secs_f32()
            );
        }
        if doing.contains("top") {
            let (to_100, top) = run_to_top(model, path);
            println!("SPRUNG {model} {name}: 0-100 {to_100:.2} s, top {top:.1} km/h");
        }
        if doing.contains("kerb") {
            for kmh in [30.0, 50.0] {
                for angle in [15.0, 30.0] {
                    let (most, rolled, off) = super::busroll::kerb_strike_of(
                        model,
                        Some(tuned_file(model, path)),
                        kmh,
                        angle,
                        false,
                    );
                    println!(
                        "SPRUNG {model} {name} kerb driven at at {kmh} km/h at {angle}°: tilted {most:.1}° at most, a wheel off {off:.2} s at most, rolled {rolled}"
                    );
                }
            }
        }
        if doing.contains("wall") {
            let p = path.map_or_else(
                || repo_root().join(vehicle::model_path(model)),
                std::path::PathBuf::from,
            );
            for kmh in [30.0, 50.0] {
                let w = into_a_wall(&p, kmh, 0.0, 0.0);
                let most = |id: &str| w.crushed.iter().find(|c| c.0 == id).map_or(0.0, |c| c.1);
                println!(
                    "SPRUNG {model} {name} wall {kmh}: {} off {:?}, {:.1} g, bumper crushed {:.3} m, engine {:.3} m, frame bent {:?}, bonnet up {:.2} m",
                    w.lost.len(),
                    w.lost,
                    w.g,
                    most("front_bumper"),
                    most("engine"),
                    w.frame
                        .iter()
                        .map(|(id, a)| format!("{id} {a:.1}°"))
                        .collect::<Vec<_>>(),
                    w.bonnet
                );
            }
        }
    }
}

/// A file's length and width overall (m): every panel's box and the floor pan's.
fn overall(f: &VehicleFile) -> (f32, f32) {
    let (lo, hi) = crate::usable::file_bounds(f);
    (hi.z - lo.z, hi.x.max(-lo.x) * 2.0)
}

/// The mini smaller than the hatch (D-109's 2026-11-06 addition; the owner: "the mini should be
/// smaller than the hatch back"): shorter overall by 0.6 m and more, narrower by 0.1 m and more,
/// on a shorter wheelbase and a narrower track, its floor pan smaller both ways.
#[test]
fn the_mini_is_smaller_than_the_hatch() {
    let load = |m: &str| vehicle::load(&repo_root().join(vehicle::model_path(m))).unwrap();
    let (mini, hatch) = (load("mini"), load("hatch"));
    let ((ml, mw), (hl, hw)) = (overall(&mini), overall(&hatch));
    println!(
        "SIZE mini: {ml:.2} by {mw:.2} m, floor {:.2} by {:.2}, wheelbase {:.2}, track {:.2}, {:.0} kg; hatch: {hl:.2} by {hw:.2} m, floor {:.2} by {:.2}, wheelbase {:.2}, track {:.2}, {:.0} kg",
        mini.chassis.size[0],
        mini.chassis.size[2],
        mini.wheels.wheelbase,
        mini.wheels.track,
        mass("mini"),
        hatch.chassis.size[0],
        hatch.chassis.size[2],
        hatch.wheels.wheelbase,
        hatch.wheels.track,
        mass("hatch")
    );
    assert!(
        ml < hl - 0.6 && mw < hw - 0.1,
        "{ml} by {mw} against {hl} by {hw}"
    );
    assert!(mini.wheels.wheelbase < hatch.wheels.wheelbase - 0.15);
    assert!(mini.wheels.track < hatch.wheels.track);
    assert!(
        mini.chassis.size[0] < hatch.chassis.size[0]
            && mini.chassis.size[2] < hatch.chassis.size[2]
    );
}

/// On its springs (D-109's 2026-11-06 addition): standing and straight at 60 km/h no wheel on its
/// stop; a held turn at 60 with W held, at most `held_stops` on their stops at once, leaning out
/// between 1 and 8 degrees, no spin; the lane change at 80 with W held, no spin and at most one
/// swing after; over a 12 cm strip at about 20 km/h its body rises and falls under 0.2 m.
fn rides_on_its_springs(model: &'static str, held_stops: usize) {
    let m = sprung(model, None, "stand,held,lane,strip");
    println!("SPRUNG {model}: {}", show_sprung(&m));
    assert_eq!((m.stand_stops, m.straight_stops), (0, 0), "{model}");
    assert!(
        m.held_stops <= held_stops && !m.held.spun,
        "{model}: held turn {m:?}"
    );
    assert!(
        m.held_lean_end > 1.0 && m.held_lean < 8.0,
        "{model}: leaned {} ({} at most)",
        m.held_lean_end,
        m.held_lean
    );
    assert!(
        !m.lane.spun && m.lane.swings <= 1,
        "{model}: lane {:?}",
        m.lane
    );
    assert!(m.strip < 0.2, "{model}: over the strip {} m", m.strip);
}

/// The wagon on its springs (the owner: "try doing the springs on the station wagon and we can
/// see how it goes"): no wheel on its stop round the held turn.
#[test]
fn the_wagon_rides_on_its_springs() {
    rides_on_its_springs("wagon", 0);
}

/// The mini, made smaller, on its springs too: a short wheelbase turns quicker, and W held
/// through the held turn and the lane change does not spin it.
#[test]
fn the_mini_rides_on_its_springs() {
    rides_on_its_springs("mini", 0);
}

/// Where a seated body reaches out across the car (`SEATED_WIDE=mini,hatch`): for the driver and
/// the passenger, each body part's outermost drawn corner (its distance from the car's middle
/// line) and that corner's height, in the car's frame; the side glass's inner face beside it.
#[test]
#[ignore = "a measure: SEATED_WIDE=mini cargo test -p play --release seated_wide -- --ignored --nocapture"]
fn seated_wide() {
    use crate::seats::tests::{press_e, two_aboard};
    for model in std::env::var("SEATED_WIDE")
        .unwrap_or("mini,hatch".into())
        .split(',')
    {
        let model: &'static str = Box::leak(model.to_string().into_boxed_str());
        let (mut g, car) = two_aboard(model);
        press_e(&mut g, 1);
        for _ in 0..30 {
            g.step();
        }
        let kit = g.pkit.as_ref().unwrap();
        let (cp, cr) = g.car_pose(car).unwrap();
        for k in 0..2 {
            let posed = g.players[k].stride.pose.as_ref().unwrap();
            let mut rows = Vec::new();
            for (i, (c, r)) in posed.iter().enumerate() {
                if let Some(m) = kit.meshes[i].and_then(|m| g.zrec.mesh(m as usize)) {
                    let w = m
                        .vertices
                        .iter()
                        .map(|(v, _)| cr.inverse() * (*c + *r * *v - cp))
                        .max_by(|a, b| a.x.abs().total_cmp(&b.x.abs()))
                        .unwrap();
                    rows.push(format!(
                        "{i}: {:.3} at y {:.3} z {:.3}",
                        w.x.abs(),
                        w.y,
                        w.z
                    ));
                }
            }
            println!(
                "WIDE {model} {}: {}",
                if k == 0 { "driver" } else { "passenger" },
                rows.join("; ")
            );
        }
    }
}
