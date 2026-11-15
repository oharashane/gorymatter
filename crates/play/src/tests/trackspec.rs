//! D-156's addition: the pit garage's track cars stand ready as the owner ordered his own at the
//! factory (the owner, 2026-11-12: "it was absolutely amazing ... i think we need the cars prebuilt
//! by the track to have some of these specs, at least the track car"): `ready::track_spec` on
//! them, through the factory's own `Spec::apply`.
//!
//! `TRACKSPEC=trackcar cargo test -p play --release trackspec_table -- --ignored --nocapture`
//! measures a model as its file has it and with the spec: 0 to 100 km/h and its top on the
//! fishtail pad, the 30 m skid pad, and three flying laps of the race track by one driver script.

use super::fishtail::Rig;
use super::*;
use crate::ready::{BLUE, ORANGE, RED, track_spec};

/// The file of `model` as the game tunes it, with the numbers it stands ready with on it or not
/// (the track car the owner's spec, the others their sticky tyres, `ready::spec_of`).
fn edit(model: &str, on: bool) -> impl FnOnce(&mut VehicleFile) {
    let spec = crate::ready::spec_of(model);
    move |f: &mut VehicleFile| {
        if let (true, Some(s)) = (on, spec) {
            s.apply(f);
        }
    }
}

/// W held from a standstill, shifting up at 90% of the red line (or none, electric), until it goes
/// no faster over 3 s, or 70 s: 0 to 100 km/h (s, NaN if never) and the most it reached (km/h).
pub(super) fn straight(model: &'static str, on: bool) -> (f32, f32) {
    let mut rig = Rig::with_file(model, edit(model, on));
    let top_gear = rig.g.vehs[rig.slot].file.gearbox.ratios.len() as i32;
    let electric = rig.g.vehs[rig.slot].file.engine.electric;
    let t0 = rig.t;
    let (mut to_100, mut top) = (f32::NAN, 0.0f32);
    let mut kmhs: Vec<f32> = Vec::new();
    for _ in 0..(70.0 / DT) as usize {
        let t = rig.step(1.0, 0.0);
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
    (to_100, top)
}

/// The skid pad `r` m to its middle, driven round to the right with the speed raised a km/h a
/// second, the wheel held to the circle (fastcars' skid pad, its radius given): the most lateral g
/// held a second on the circle (within 1.5 m, its slip under 20 degrees), and the speed then.
pub(super) fn skid_pad(model: &'static str, on: bool, r: f32) -> (f32, f32) {
    let mut rig = Rig::with_file(model, edit(model, on));
    let (start, _, _) = rig.pose();
    let file = &rig.g.vehs[rig.slot].file;
    let (lock, base) = (file.wheels.steer.to_radians(), file.wheels.wheelbase);
    let middle = start - Vec3::X * r;
    let mut target = 20.0f32;
    let mut window: VecDeque<(f32, bool)> = VecDeque::new();
    let (mut best, mut at) = (0.0f32, 0.0f32);
    let mut wide = 0u32;
    for _ in 0..(120.0 / DT) as usize {
        let (p, heading, vel) = rig.pose();
        let off = (p - middle).with_y(0.0);
        let e = off.length() - r;
        let tangent = Vec3::new(-off.z, 0.0, off.x).normalize();
        let want = tangent.x.atan2(tangent.z);
        let he = wrap(want - heading);
        let v = vel.with_y(0.0).length();
        let fade = 1.0 + v / STEER_FADE;
        let ff = (base / r) / lock;
        let s = ((ff + 0.08 * e - 0.8 * he) * fade).clamp(-1.0, 1.0);
        let kmh = rig.forward() * 3.6;
        let f = ((target - kmh) * 0.3).clamp(-0.2, 1.0);
        let t = rig.step(f, s);
        target += DT;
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

fn wrap(mut a: f32) -> f32 {
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

/// The driver script's corner speed: as much as `g` of lateral pull round the middle line's bend
/// ahead allows (flat; the corners' banking is the car's margin), braking at `BRAKE` m/s² to meet
/// it.
const BRAKE: f32 = 7.0;

/// What a lap run measures: each flying lap (s, between the car's middle crossing the start line
/// west), and the game's own best lap for the driver (s), and whether it stayed upright.
struct Laps {
    laps: Vec<f32>,
    game_best: Option<f32>,
    upright: bool,
}

/// `model` (with the spec or not) started still on the race track's middle line 150 m before the
/// start line, facing the race's way, and driven round three flying laps by one script: the wheel
/// at the middle line ahead, the gas full unless its corner speed (`g` of pull round the bend
/// ahead, met by braking at `BRAKE`) says brake, eased while the body slips past 6 degrees, up a
/// gear at 90% of the red line and down one under 45%.
fn laps(model: &'static str, on: bool, g_pull: f32) -> Laps {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let who = crate::laps::tests::joined(&mut g, "Ann");
    g.step();
    let c = &g.city;
    let m = crate::laps::tests::middle(c);
    let at = crate::laps::tests::line_at(c, &m);
    let total = m.2;
    // the line every metre from 150 m before the start line, four times round
    let line: Vec<Vec3> = crate::laps::tests::along(c, &m, at - 150.0, at + 4.0 * total, 1.0, 0.0);
    let tr = c.track.as_ref().unwrap();
    let (x, z0, z1) = (
        tr.line[0].x,
        tr.line[0].z.min(tr.line[1].z),
        tr.line[0].z.max(tr.line[1].z),
    );
    // its bend: the radius through points 12 m either side, flat
    let radius = |i: usize| -> f32 {
        let (a, b, cc) = (
            line[i.saturating_sub(12)],
            line[i],
            line[(i + 12).min(line.len() - 1)],
        );
        let (a, b, cc) = (a.with_y(0.0), b.with_y(0.0), cc.with_y(0.0));
        let cross = (b - a).cross(cc - a).y.abs();
        if cross < 1e-3 {
            return f32::INFINITY;
        }
        a.distance(b) * b.distance(cc) * cc.distance(a) / (2.0 * cross)
    };
    let corner: Vec<f32> = (0..line.len())
        .map(|i| (g_pull * 9.81 * radius(i)).sqrt())
        .collect();
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == model)
        .expect("one of the model");
    let group = g.vehs[slot].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    edit(model, on)(&mut file);
    g.despawn_vehicle(slot);
    let way = (line[5] - line[0]).with_y(0.0).normalize();
    let slot = g
        .spawn_vehicle(
            model,
            file,
            group,
            line[0] + Vec3::Y * 0.3,
            way.x.atan2(way.z).to_degrees(),
            false,
            None,
        )
        .unwrap();
    let k = g.players.iter().position(|p| p.id == who).unwrap();
    for _ in 0..30 {
        g.step();
    }
    g.enter_running(k, slot).expect("in it");
    for _ in 0..30 {
        g.step();
    }
    let (redline, top_gear, electric, radius_w, final_ratio, ratios) = {
        let f = &g.vehs[slot].file;
        (
            f.engine.rpm[1],
            f.gearbox.ratios.len() as i32,
            f.engine.electric,
            f.wheels.radius,
            f.gearbox.final_ratio,
            f.gearbox.ratios.clone(),
        )
    };
    let road = |kmh: f32, gear: i32| -> f32 {
        if gear < 1 {
            return 0.0;
        }
        kmh / 3.6 / radius_w * ratios[(gear - 1) as usize] * final_ratio * 60.0
            / std::f32::consts::TAU
    };
    let ch = g.vehs[slot].built.chassis;
    let mut near = 0usize;
    let mut last = pose(&g.world, ch).unwrap().0;
    let mut crossed: Vec<u64> = Vec::new();
    let mut wait = 0u32;
    let mut upright = true;
    for _ in 0..(600.0 / DT) as usize {
        let (p, r) = pose(&g.world, ch).unwrap();
        if last.x >= x && p.x < x && (z0..=z1).contains(&p.z) {
            crossed.push(g.tick + 1);
        }
        last = p;
        if crossed.len() >= 4 {
            break;
        }
        if (r * Vec3::Y).y < 0.5 || !matches!(g.players[k].mode, Mode::Drive { .. }) {
            upright = false;
            break;
        }
        let vel = Vec3::from(g.world.body(ch).unwrap().linear_velocity());
        let nose = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
        let v = vel.dot(r * Vec3::Z);
        let kmh = v * 3.6;
        let to = (near + 60).min(line.len());
        let flat = |q: Vec3| (q - p).with_y(0.0).length();
        if let Some(i) = (near..to).min_by(|&a, &b| flat(line[a]).total_cmp(&flat(line[b]))) {
            near = i;
        }
        if near + 2 >= line.len() {
            break;
        }
        // steering: the middle line ahead, further at speed
        let ahead = line[(near + 8 + (v * 0.5) as usize).min(line.len() - 1)];
        let want = (ahead - p).with_y(0.0).normalize_or_zero();
        let err = nose.cross(want).y.atan2(nose.dot(want));
        // speed: the least of each corner speed ahead met by braking from here
        let reach = (v * v / (2.0 * BRAKE) + 30.0) as usize;
        let allowed = (near..(near + reach).min(line.len()))
            .map(|i| (corner[i] * corner[i] + 2.0 * BRAKE * (i - near) as f32).sqrt())
            .fold(f32::INFINITY, f32::min);
        let flatv = vel.with_y(0.0);
        let beta = if flatv.length() > 2.0 {
            wrap(flatv.x.atan2(flatv.z) - nose.x.atan2(nose.z)).to_degrees()
        } else {
            0.0
        };
        let mut gas = if v > allowed + 1.0 {
            -1.0
        } else if v > allowed - 1.0 {
            0.2
        } else {
            1.0
        };
        if gas > 0.0 && beta.abs() > 6.0 {
            gas = 0.3;
        }
        let input = &mut g.players[k].input;
        input.s = (-err / 0.35).clamp(-1.0, 1.0);
        input.f = gas;
        wait = wait.saturating_sub(1);
        let gear = g.vehs[slot].gear;
        if !electric && wait == 0 && gear > 0 {
            if gear < top_gear && road(kmh, gear) > 0.9 * redline {
                g.players[k].input.f = gas.min(0.0);
                g.players[k].input.ups += 1;
                wait = 30;
            } else if gear > 1
                && road(kmh, gear) < 0.45 * redline
                && road(kmh, gear - 1) < 0.85 * redline
            {
                g.players[k].input.downs += 1;
                wait = 30;
            }
        }
        g.step();
    }
    let laps: Vec<f32> = crossed
        .windows(2)
        .map(|w| (w[1] - w[0]) as f32 * DT)
        .collect();
    let game_best = g
        .records
        .bests()
        .iter()
        .filter(|l| l.model == model)
        .map(|l| l.ticks as f32 * DT)
        .fold(None, |a: Option<f32>, b| Some(a.map_or(b, |a| a.min(b))));
    Laps {
        laps,
        game_best,
        upright,
    }
}

/// The measures, as the file has it and with the track cars' spec.
#[test]
#[ignore = "a measure: TRACKSPEC=trackcar cargo test -p play --release trackspec_table -- --ignored --nocapture"]
fn trackspec_table() {
    const ALL: [&str; 6] = [
        "trackcar",
        "rally",
        "roadster",
        "saloon",
        "motorbike",
        "ebike",
    ];
    let chosen = std::env::var("TRACKSPEC").unwrap_or_else(|_| ALL.join(","));
    for model in ALL
        .iter()
        .copied()
        .filter(|m| chosen.split(',').any(|c| c == *m))
    {
        table(model);
    }
}

/// One model's measures (`trackspec_table`): the straight and the skid pad, and the laps for the
/// track car, the rally car and the roadster.
fn table(model: &'static str) {
    let which: Vec<bool> = match std::env::var("TRACKSPEC_ON").as_deref() {
        Ok("0") => vec![false],
        Ok("1") => vec![true],
        _ => vec![false, true],
    };
    let parts = std::env::var("TRACKSPEC_PARTS").unwrap_or_else(|_| "straight,pad,lap".into());
    for on in which {
        let name = if on {
            "with the spec"
        } else {
            "as its file has it"
        };
        if parts.contains("straight") {
            let (to_100, top) = straight(model, on);
            println!("TRACKSPEC {model} {name}: 0-100 km/h {to_100:.2} s, top {top:.1} km/h");
        }
        let mut pull = 1.0f32;
        if parts.contains("pad") {
            let (g30, kmh) = skid_pad(model, on, 30.0);
            println!("TRACKSPEC {model} {name}: the 30 m skid pad {g30:.3} g at {kmh:.1} km/h");
            pull = g30 * 0.9;
        }
        if parts.contains("lap") && matches!(model, "trackcar" | "rally" | "roadster") {
            let l = laps(model, on, pull);
            let best = l.laps.iter().copied().fold(f32::INFINITY, f32::min);
            println!(
                "TRACKSPEC {model} {name}: laps {:?} s (best {best:.2} s; the game's best {:?}), the script's corner pull {pull:.3} g, upright {}",
                l.laps
                    .iter()
                    .map(|t| (t * 100.0).round() / 100.0)
                    .collect::<Vec<_>>(),
                l.game_best.map(|t| (t * 100.0).round() / 100.0),
                l.upright
            );
        }
    }
}

/// The pit garage's two track cars stand ready with the owner's spec on them (an electric motor,
/// the race engine's power, stiff springs, lowered 5 cm, soft tyres) in their red and blue; the
/// rally cars and the motorbikes with sticky tyres alone, and so every rally car, motorbike,
/// e-bike and sports saloon standing at its place, the roadster with stiff springs too (D-156's
/// second addition); one taken comes again orange with the spec on it, and one erased comes back
/// with it.
#[test]
fn the_ready_track_cars_carry_the_owners_spec() {
    use crate::comeback::Kind;
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 1500.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(1000.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    g.step();
    let mut stock = vehicle::load(&repo_root().join(vehicle::model_path("trackcar"))).unwrap();
    tune(&mut stock);
    let homes: Vec<usize> = (0..g.comebacks.len())
        .filter(|&i| g.comebacks[i].kind == Kind::Ready)
        .collect();
    assert_eq!(homes.len(), 6);
    let want = track_spec();
    let mut track = Vec::new();
    for &i in &homes {
        let s = g.comebacks[i].home[0];
        let v = &g.vehs[s];
        let f = &v.file;
        println!(
            "TRACKSPEC ready {} in {:?}: spec {:?}; electric {}, torque {:.0} N·m, power {:.0} kW, grip {:.3} / {:.3}, springs {:.2} Hz, longest {:.3} m",
            v.model,
            v.paint,
            v.spec.map(|s| s.said()),
            f.engine.electric,
            f.engine.torque,
            f.engine.power,
            f.wheels.grip,
            f.wheels.rear_grip,
            f.wheels.frequency,
            f.wheels.suspension[1]
        );
        if v.model == "trackcar" {
            assert_eq!(v.spec, Some(want));
            assert!(f.engine.electric);
            assert!((f.wheels.grip - stock.wheels.grip * 1.12).abs() < 1e-4);
            assert!((f.wheels.frequency - stock.wheels.frequency * 1.25).abs() < 1e-4);
            assert!((f.wheels.suspension[1] - (stock.wheels.suspension[1] - 0.05)).abs() < 1e-4);
            track.push((i, s, v.paint.clone()));
        } else {
            // (sticky tyres alone, D-156's second addition)
            let mut own = vehicle::load(&repo_root().join(vehicle::model_path(v.model))).unwrap();
            tune(&mut own);
            assert_eq!(v.spec, crate::ready::standing_spec(v.model));
            assert!(!f.engine.electric);
            assert!(
                (f.wheels.grip - own.wheels.grip * 1.12).abs() < 1e-4,
                "{}",
                v.model
            );
            assert!((f.wheels.frequency - own.wheels.frequency).abs() < 1e-4);
        }
    }
    // every rally car, motorbike, e-bike, sports saloon and roadster standing at its place has
    // sticky tyres (the roadster stiff springs too); no other car any number
    let mut seen: Vec<String> = Vec::new();
    for v in &g.vehs {
        if pose(&g.world, v.built.chassis).is_none() {
            continue;
        }
        let mut own = vehicle::load(&repo_root().join(vehicle::model_path(v.model))).unwrap();
        tune(&mut own);
        let f = &v.file;
        match v.model {
            "rally" | "motorbike" | "ebike" | "saloon" | "roadster" => {
                let stiff = if v.model == "roadster" { 1.25 } else { 1.0 };
                seen.push(format!(
                    "{} grip {:.3} (its file {:.3}), springs {:.2} Hz ({:.2})",
                    v.model,
                    f.wheels.grip,
                    own.wheels.grip,
                    f.wheels.frequency,
                    own.wheels.frequency
                ));
                assert!(
                    v.spec.is_some(),
                    "the {} standing without its numbers at {:?}",
                    v.model,
                    pose(&g.world, v.built.chassis).map(|p| p.0)
                );
                assert!(
                    (f.wheels.grip - own.wheels.grip * 1.12).abs() < 1e-4,
                    "{}",
                    v.model
                );
                assert!(
                    (f.wheels.frequency - own.wheels.frequency * stiff).abs() < 1e-4,
                    "{}",
                    v.model
                );
            }
            "trackcar" => {}
            m => assert!(v.spec.is_none(), "a {m} with numbers"),
        }
    }
    println!("TRACKSPEC standing: {seen:?}");
    for m in ["rally", "motorbike", "ebike", "saloon", "roadster"] {
        assert!(seen.iter().any(|s| s.starts_with(m)), "no {m} standing");
    }
    assert_eq!(track.len(), 2);
    let paints: Vec<_> = track
        .iter()
        .map(|t| t.2.clone().unwrap_or_default())
        .collect();
    assert!(paints.contains(&RED.to_string()) && paints.contains(&BLUE.to_string()));
    // the red one taken (set down far off, nobody in it): the fresh one orange, with the spec
    let &(i, first, _) = track.iter().find(|t| t.2.as_deref() == Some(RED)).unwrap();
    g.despawn_vehicle(first);
    let b = city::Bay {
        model: "trackcar",
        name: "trackcar",
        at: [1000.0, 0.0, -1300.0],
        heading: 0.0,
        spot: [1000.0, 0.0, -1300.0],
        lines: None,
    };
    g.lot_vehicle_spec(&b, first, Some(RED.into()), Some(want))
        .unwrap();
    let made0 = g.comebacks[i].made;
    for _ in 0..((crate::ready::AFTER + 3.0) / DT) as usize {
        g.step();
        if g.comebacks[i].made > made0 {
            break;
        }
    }
    let fresh = g.comebacks[i].home[0];
    let v = &g.vehs[fresh];
    println!(
        "TRACKSPEC a fresh {} in {:?}, spec {:?}, electric {}",
        v.model,
        v.paint,
        v.spec.map(|s| s.said()),
        v.file.engine.electric
    );
    assert!(fresh != first && v.model == "trackcar");
    assert_eq!(v.paint.as_deref(), Some(ORANGE));
    assert_eq!(v.spec, Some(want));
    assert!(v.file.engine.electric);
    // the blue one erased: back at its spot with its spec, after the eraser's wait
    let &(_, blue, _) = track.iter().find(|t| t.2.as_deref() == Some(BLUE)).unwrap();
    g.erase_vehicle(blue);
    for _ in 0..((crate::eraser::CARS_BACK + 3.0) / DT) as usize {
        g.step();
        if pose(&g.world, g.vehs[blue].built.chassis).is_some() {
            break;
        }
    }
    let v = &g.vehs[blue];
    println!(
        "TRACKSPEC the blue one erased and back: standing {}, in {:?}, spec {:?}, electric {}",
        pose(&g.world, v.built.chassis).is_some(),
        v.paint,
        v.spec.map(|s| s.said()),
        v.file.engine.electric
    );
    assert!(pose(&g.world, v.built.chassis).is_some());
    assert_eq!(v.spec, Some(want));
    assert!(v.file.engine.electric);
}
