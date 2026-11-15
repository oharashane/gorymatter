//! Electric vehicles (D-167). The owner, 2026-11-14: "i don't think electric cars should have
//! neutral, just drive and reverse", and "there should be a charging station in the pit stop".
//!
//! - Every vehicle `drive_electric` drives (the cyber truck, the roadster, a cybercab, a car the
//!   factory built with its electric motor, the pit garage's ready track car) is only ever in
//!   drive or reverse, whatever its paddles and the game ask of it; an engine car keeps its
//!   neutral.
//! - Left by Q rolling, its motor running, an electric rolls on in drive with no gas and no motor
//!   braking until it stops (the owner: "ditching a car with q should leave it in drive, and so
//!   should keep driving (although no further gas push)"); an engine car stays in its gear.
//! - A towed electric rolls behind the tow truck (its motor let go of its wheels while it hangs
//!   on the lift), and holds again once set down.
//! - A flat-ish electric in either of the pit stop's two charging bays, along the pit wall, fills
//!   at its post as at any other; the pit lane and the garage's way out are driven with a car at
//!   each; and a truck drives in off the lane, charges and drives out again, never in reverse.
//!
//!     cargo test -p play --release ev:: -- --test-threads=3 --nocapture

use super::fishtail::Rig;
use super::*;
use crate::factory::Spec;
use crate::seats::Car;
use std::collections::BTreeSet;

/// The electrics, each as the game makes it: what it is, its model and the factory's numbers on
/// its file (the police roadster is the roadster's file with a siren, on no list, D-145).
fn electrics() -> Vec<(&'static str, &'static str, Option<Spec>)> {
    vec![
        ("the cyber truck", "cyber", None),
        ("the roadster", "roadster", None),
        ("a cybercab", "cab", None),
        (
            "a sedan built with the factory's electric motor",
            "sedan",
            Some(Spec::default().with(None, None, Some("electric"))),
        ),
        (
            "the pit garage's ready track car",
            "trackcar",
            Some(crate::ready::track_spec()),
        ),
    ]
}

fn rig(model: &'static str, spec: Option<Spec>) -> Rig {
    Rig::with_file(model, move |f| {
        if let Some(s) = spec {
            s.apply(f);
        }
    })
}

/// One tick; the gear it is in and the gear its dash is sent, noted.
fn tick(r: &mut Rig, gears: &mut BTreeSet<i32>) {
    r.g.step();
    gears.insert(r.g.vehs[r.slot].gear);
    gears.insert(r.g.car_dials(Car::Jolt(r.slot)).2);
}

fn hold(r: &mut Rig, f: f32, secs: f32, gears: &mut BTreeSet<i32>) {
    r.g.players[0].input.f = f;
    for _ in 0..(secs / DT) as usize {
        tick(r, gears);
    }
    r.g.players[0].input.f = 0.0;
}

/// The owner: "i don't think electric cars should have neutral, just drive and reverse". Each
/// electric's paddles stepped standing and at speed, mashed with W held, and neutral asked of it
/// as the game's own code asks (`set_gear`, and its gear set to 0 outright as a scene does): the
/// gears it was ever in and its dash was ever sent. One paddle down from drive, standing, is
/// reverse; one up is drive; down at 40 km/h it stays in drive until it is slow. The sedan, an
/// engine car, beside them: one down is neutral, a second reverse, as before.
#[test]
fn an_electric_has_only_drive_and_reverse() {
    for (what, model, spec) in electrics() {
        let mut r = rig(model, spec);
        let slot = r.slot;
        assert!(r.g.vehs[slot].file.engine.electric, "{what}: not electric");
        let mut gears = BTreeSet::new();
        let fresh = r.g.vehs[slot].gear;
        // standing: one paddle down, one up; three at once each way
        r.g.players[0].input.downs += 1;
        tick(&mut r, &mut gears);
        let down = r.g.vehs[slot].gear;
        r.g.players[0].input.ups += 1;
        tick(&mut r, &mut gears);
        let up = r.g.vehs[slot].gear;
        r.g.players[0].input.downs += 3;
        tick(&mut r, &mut gears);
        let down3 = r.g.vehs[slot].gear;
        r.g.players[0].input.ups += 3;
        tick(&mut r, &mut gears);
        let up3 = r.g.vehs[slot].gear;
        // mashed standing, W held: a press every third tick, down and up turn about
        r.g.players[0].input.f = 1.0;
        for i in 0..240 {
            if i % 3 == 0 {
                if (i / 3) % 2 == 0 {
                    r.g.players[0].input.downs += 1;
                } else {
                    r.g.players[0].input.ups += 1;
                }
            }
            tick(&mut r, &mut gears);
        }
        hold(&mut r, -1.0, 4.0, &mut gears);
        r.g.players[0].input.ups += 1;
        // up to 40 km/h in drive, then a paddle down: it waits in drive until S has it slow
        r.g.players[0].input.f = 1.0;
        for _ in 0..(30.0 / DT) as usize {
            if r.forward() * 3.6 >= 40.0 {
                break;
            }
            tick(&mut r, &mut gears);
        }
        let kmh = r.forward() * 3.6;
        r.g.players[0].input.f = 0.0;
        r.g.players[0].input.downs += 1;
        for _ in 0..30 {
            tick(&mut r, &mut gears);
        }
        let (waiting, still) = (r.g.vehs[slot].gear, r.forward() * 3.6);
        r.g.players[0].input.f = -1.0;
        let mut took = None;
        for i in 0..(20.0 / DT) as usize {
            tick(&mut r, &mut gears);
            if took.is_none() && r.g.vehs[slot].gear == -1 {
                took = Some((i as f32 * DT, r.forward() * 3.6));
            }
        }
        // W in reverse backs it
        hold(&mut r, 1.0, 2.0, &mut gears);
        let backing = r.forward() * 3.6;
        hold(&mut r, -1.0, 4.0, &mut gears);
        // neutral asked of it by the game's own code, in reverse and in drive
        r.g.set_gear(slot, 0);
        tick(&mut r, &mut gears);
        let asked_in_reverse = r.g.vehs[slot].gear;
        r.g.players[0].input.ups += 1;
        tick(&mut r, &mut gears);
        r.g.set_gear(slot, 0);
        tick(&mut r, &mut gears);
        let asked_in_drive = r.g.vehs[slot].gear;
        r.g.vehs[slot].gear = 0;
        r.g.vehs[slot].want = 0;
        tick(&mut r, &mut gears);
        let set_outright = r.g.vehs[slot].gear;
        println!(
            "EV {what}: fresh in gear {fresh}; standing, a paddle down {down}, up {up}, three down {down3}, three up {up3}; a paddle down at {kmh:.1} km/h: still in {waiting} a half second on at {still:.1} km/h, reverse taken {took:?} (s of S, km/h); 2 s of W in reverse {backing:.1} km/h; neutral asked by the game in reverse {asked_in_reverse}, in drive {asked_in_drive}, set outright {set_outright}; every gear it was in or its dash was sent {gears:?}"
        );
        assert_eq!(fresh, 1, "{what}: fresh, in drive");
        assert_eq!((down, up), (-1, 1), "{what}: one paddle each way");
        assert_eq!((down3, up3), (-1, 1), "{what}: three paddles each way");
        assert!(kmh >= 39.0, "{what}: it reached {kmh} km/h");
        assert_eq!(
            waiting, 1,
            "{what}: reverse asked at speed, it stays in drive"
        );
        assert!(
            took.is_some_and(|(_, v)| v.abs() < REVERSE_BELOW * 3.6),
            "{what}: reverse taken {took:?}"
        );
        assert!(backing < -3.0, "{what}: W in reverse {backing} km/h");
        assert_eq!(
            (asked_in_reverse, asked_in_drive, set_outright),
            (-1, 1, 1),
            "{what}: asked for neutral"
        );
        assert_eq!(
            gears.iter().copied().collect::<Vec<_>>(),
            vec![-1, 1],
            "{what}: only drive and reverse"
        );
    }
    // an engine car keeps its neutral: one down neutral, a second reverse
    let mut r = Rig::new("sedan");
    let slot = r.slot;
    let mut seen = Vec::new();
    for _ in 0..2 {
        r.g.players[0].input.downs += 1;
        r.g.step();
        seen.push(r.g.vehs[slot].gear);
    }
    println!("EV the sedan (an engine): from first, a paddle down and another: {seen:?}");
    assert_eq!(seen, vec![0, -1], "the sedan's neutral");
}

/// The owner: "i think ditching a car with q should leave it in drive, and so should keep driving
/// (although no further gas push)". Each electric a player drives up to about 30 km/h on the
/// flat, then Q: it is left in drive with its motor running and rolls on with no gas and no motor
/// braking: its speed 2 s on, how far it rolls in 5 and 10 s and until it is under 1 km/h, the
/// gears it was in on the way, and how far it goes in 10 s more once it has stopped (its motor
/// holds it). Beside each, a driver staying in it off the gas from the same speed: the motor's
/// regeneration stops that one far sooner. The sedan, an engine car, left by Q in third at 50
/// km/h and in first at 15: still in the gear it was left in, as D-96 has it.
#[test]
fn q_out_of_an_electric_leaves_it_rolling_in_drive() {
    for (what, model, spec) in electrics() {
        // (a cab's riders leave it by E once it has pulled over: it has no wheel to ditch)
        if model == "cab" {
            continue;
        }
        let up_to_30 = |r: &mut Rig| {
            r.g.players[0].input.f = 1.0;
            for _ in 0..(20.0 / DT) as usize {
                if r.forward() * 3.6 >= 30.0 {
                    break;
                }
                r.g.step();
            }
            r.g.players[0].input.f = 0.0;
        };
        // a driver staying in it, off the gas: how far to under 1 km/h
        let mut r = rig(model, spec);
        up_to_30(&mut r);
        let (p0, _, _) = r.pose();
        let mut seated = f32::NAN;
        for _ in 0..(60.0 / DT) as usize {
            r.g.step();
            if r.forward().abs() * 3.6 < 1.0 {
                seated = (r.pose().0 - p0).with_y(0.0).length();
                break;
            }
        }
        drop(r);
        // left by Q
        let mut r = rig(model, spec);
        let slot = r.slot;
        up_to_30(&mut r);
        let kmh = r.forward() * 3.6;
        // (how far its driven wheels' rims run ahead of the road as it is left, m/s: flat out a
        // wheel spinning ahead of the road gives its spin back to the car once nothing turns it,
        // D-167's addition)
        let radius = r.g.vehs[slot].file.wheels.radius;
        let ahead = match r.g.vehs[slot].built.vehicle {
            Ride::Car(id) => {
                let c = r.g.world.vehicle(id).unwrap();
                r.g.vehs[slot]
                    .file
                    .driven_wheels()
                    .iter()
                    .map(|&w| c.wheel(w).map_or(0.0, |w| w.angular_velocity) * radius)
                    .fold(f32::MIN, f32::max)
                    - r.forward()
            }
            _ => 0.0,
        };
        r.g.players[0].input.quits += 1;
        r.g.step();
        // (out at speed by Q you tumble out as fast as it went, D-171's bail: thrown, then up)
        let thrown = matches!(r.g.players[0].mode, Mode::Thrown { .. });
        let out = r.g.players[0].mode == Mode::Walk || thrown;
        let running = r.g.vehs[slot].ign.running();
        let (p0, _, _) = r.pose();
        let mut gears = BTreeSet::new();
        let (mut after2, mut at5, mut at10, mut slow) = (f32::NAN, f32::NAN, f32::NAN, None);
        // (the most it went in the first second, and whether it ever went faster after it: from
        // then on its wheels roll with the road and nothing pushes it)
        let (mut first_most, mut at1, mut later_most) = (kmh, f32::NAN, 0.0f32);
        for t in 1..=(180.0 / DT) as usize {
            r.g.step();
            gears.insert(r.g.vehs[slot].gear);
            let d = (r.pose().0 - p0).with_y(0.0).length();
            let v = r.forward() * 3.6;
            if t <= 60 {
                first_most = first_most.max(v);
            } else {
                later_most = later_most.max(v);
            }
            match t {
                60 => at1 = v,
                120 => after2 = v,
                300 => at5 = d,
                600 => at10 = d,
                _ => {}
            }
            if r.forward().abs() * 3.6 < 1.0 && t > 60 {
                slow = Some((t as f32 * DT, d));
                break;
            }
        }
        let rest = r.pose().0;
        for _ in 0..(10.0 / DT) as usize {
            r.g.step();
            gears.insert(r.g.vehs[slot].gear);
        }
        let crept = (r.pose().0 - rest).with_y(0.0).length();
        let up = r.g.players[0].mode == Mode::Walk;
        println!(
            "EV Q {what}: out at {kmh:.1} km/h, its driven wheels' rims {ahead:.1} m/s ahead of the road (out {out}, thrown {thrown}, on foot at the end {up}, its motor running {running}): at most {first_most:.1} km/h in the first second, {at1:.1} at 1 s, at most {later_most:.1} after; {after2:.1} km/h 2 s on, {at5:.1} m in 5 s, {at10:.1} m in 10 s, under 1 km/h {slow:?} (s, m); 10 s more, {crept:.3} m; gears {gears:?}, its motor {:?}; a driver staying in it off the gas: under 1 km/h in {seated:.1} m",
            r.g.vehs[slot].ign.run
        );
        // (no gas push: once its wheels roll with the road it only ever slows)
        assert!(
            later_most <= at1 + 0.05,
            "{what}: {at1} km/h at 1 s, then {later_most}: something pushed it"
        );
        assert!(out && running, "{what}: Q did not leave it running");
        assert!(up, "{what}: its driver not up again");
        assert_eq!(
            gears.iter().copied().collect::<Vec<_>>(),
            vec![1],
            "{what}: left in drive"
        );
        // (no motor braking: the regeneration alone takes 1.5 m/s² off, 10.8 km/h in 2 s)
        assert!(
            after2 > kmh - 7.0,
            "{what}: {after2} km/h 2 s after {kmh}: its motor braked it"
        );
        let (_, far) = slow.unwrap_or_else(|| panic!("{what}: it never stopped"));
        assert!(
            far > 2.0 * seated && far > 50.0,
            "{what}: it rolled {far} m (a driver off the gas {seated} m)"
        );
        assert!(crept < 0.3, "{what}: stopped, it went {crept} m more");
        assert!(r.g.vehs[slot].ign.running(), "{what}: its motor stopped");
    }
    // an engine car left by Q in gear stays in that gear (D-96)
    for (gear, kmh) in [(3, 50.0f32), (1, 15.0)] {
        let mut r = Rig::new("sedan");
        let slot = r.slot;
        for _ in 0..(40.0 / DT) as usize {
            if r.forward() * 3.6 >= kmh {
                break;
            }
            r.step(1.0, 0.0);
        }
        // (the paddles off the gas, one a tick, to the gear)
        r.g.players[0].input.f = 0.0;
        for _ in 0..8 {
            let now = r.g.vehs[slot].gear;
            if now == gear {
                break;
            }
            if now < gear {
                r.g.players[0].input.ups += 1;
            } else {
                r.g.players[0].input.downs += 1;
            }
            r.g.step();
        }
        for _ in 0..10 {
            r.g.step();
        }
        let (was, at) = (r.g.vehs[slot].gear, r.forward() * 3.6);
        r.g.players[0].input.quits += 1;
        r.g.step();
        let mut gears = BTreeSet::new();
        for _ in 0..(5.0 / DT) as usize {
            r.g.step();
            gears.insert(r.g.vehs[slot].gear);
        }
        println!(
            "EV Q the sedan (an engine): out at {at:.1} km/h in gear {was}: 5 s on {:.1} km/h, its gears since {gears:?}, its engine {:?}",
            r.forward() * 3.6,
            r.g.vehs[slot].ign.run
        );
        assert_eq!(was, gear, "the sedan in gear {gear}");
        assert_eq!(
            gears.iter().copied().collect::<Vec<_>>(),
            vec![gear],
            "the sedan left in gear {gear} stays in it"
        );
    }
}

/// A cab driving itself (the shared driver, `autodrive.rs`) from its rank to the hospital: it is
/// only ever in drive or reverse, and it gets there.
#[test]
fn a_cab_driving_itself_is_only_ever_in_drive_or_reverse() {
    let mut g = super::cabs::town(1.0);
    let slot = g.cabs.cabs[0].slot.expect("a cab");
    let p = &crate::cab::PLACES[0];
    g.cabs.cabs[0].job = crate::cab::Job::Told;
    g.cabs.cabs[0].driver.set(crate::cab::stop(p.at, p.way));
    let from = g.body_at(g.vehs[slot].built.chassis);
    let mut gears = BTreeSet::new();
    let mut secs = 0.0;
    while secs < 180.0 && !g.cabs.cabs[0].driver.arrived {
        g.step();
        secs += DT;
        gears.insert(g.vehs[slot].gear);
    }
    let went = (g.body_at(g.vehs[slot].built.chassis) - from)
        .with_y(0.0)
        .length();
    println!(
        "EV a cab driving itself to {}: there {} in {secs:.1} s, {went:.0} m from its rank; gears {gears:?}",
        p.name, g.cabs.cabs[0].driver.arrived
    );
    assert!(g.cabs.cabs[0].driver.arrived, "it did not get there");
    assert!(gears.iter().all(|&n| n == 1 || n == -1), "{gears:?}");
}

/// A towed electric rolls (D-147, D-167): the cyber truck, switched off in drive, its nose on a
/// tow truck's wheel-lift, towed 12 s at up to 20 km/h on the far floor: how far it went, how
/// fast its rear wheels' rims ran against the ground under them (rolling, not dragged), the
/// hook's pull, and the gear it is in; the sedan out of gear beside it. Before the hook, and
/// again set down, its motor holds it against a shove.
#[test]
fn a_towed_electric_rolls_behind_the_tow_truck() {
    let mut rows = Vec::new();
    for model in ["cyber", "sedan"] {
        let start = Vec3::new(1000.0, 0.0, -1400.0);
        let mut g = super::junk::yard_town(1.0, Vec3::new(-15.0, 0.0, 10.0));
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 1500.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(start.x, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let truck = g.place_tow(0, start, 0.0).expect("a tow truck");
        g.tow.trucks[0].job = crate::tow::Job::Told;
        g.tow.trucks[0].driver.set(crate::autodrive::Goal::Halt);
        for _ in 0..60 {
            g.step();
        }
        let at = g.body_at(g.vehs[truck].built.chassis);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        // (its hook's place over the crossbar's middle, 5.45 m behind the truck's, as the
        // tow truck's own measure sets a car down)
        let reach = file.wheels.wheelbase / 2.0 + 0.4;
        let radius = file.wheels.radius;
        let group = g.vehs.len() as u32 + 1;
        let car = g
            .spawn_vehicle(
                model,
                file,
                group,
                at.with_y(0.0) + Vec3::new(0.0, 0.0, -5.45 - reach),
                0.0,
                false,
                None,
            )
            .unwrap();
        // (left as a driver leaves it: off, in gear, no hand brake, D-96)
        g.vehs[car].ign.parked = false;
        for _ in 0..60 {
            g.step();
        }
        // a shove of 1.5 m/s along its nose: how far it rolls in 3 s, held by its motor (or its
        // dead engine in first)
        let shove = |g: &mut Game| {
            let bodies: Vec<BodyId> = std::iter::once(g.vehs[car].built.chassis)
                .chain(g.vehs[car].built.panels.iter().map(|p| p.body))
                .collect();
            let from = g.body_at(g.vehs[car].built.chassis);
            for b in bodies {
                if let Ok(mut b) = g.world.body_mut(b) {
                    b.activate();
                    let _ = b.set_linear_velocity((Vec3::NEG_Z * 1.5).into());
                }
            }
            for _ in 0..180 {
                g.step();
            }
            (g.body_at(g.vehs[car].built.chassis) - from)
                .with_y(0.0)
                .length()
        };
        let held_before = shove(&mut g);
        // (back where the hook reaches it)
        let slid = g.body_at(g.vehs[car].built.chassis).z - (at.z - 5.45 - reach);
        let truck = g
            .place_tow(0, at.with_y(0.0) + Vec3::new(0.0, 0.0, slid), 0.0)
            .unwrap();
        g.tow.trucks[0].job = crate::tow::Job::Told;
        g.tow.trucks[0].driver.set(crate::autodrive::Goal::Halt);
        for _ in 0..60 {
            g.step();
        }
        assert!(g.hook_on(0, truck, car), "{model}: hooked");
        for _ in 0..240 {
            g.step();
        }
        let gear_hooked = g.vehs[car].gear;
        g.enter_running(0, truck).expect("at the wheel");
        let from = g.body_at(g.vehs[car].built.chassis);
        let (mut most, mut sum, mut n) = (0.0f32, 0.0f32, 0u32);
        let (mut slip, mut slips) = (0.0f32, 0u32);
        let mut gears = BTreeSet::new();
        for k in 0..(12.0 / DT) as usize {
            super::busroll::drive(&mut g, truck, 20.0, 0.0);
            gears.insert(g.vehs[car].gear);
            if let Some((j, _)) = g.tow.trucks[0].hook {
                let f = g
                    .world
                    .constraint(j)
                    .map_or(0.0, |c| Vec3::from(c.total_lambda_position()).length() / DT);
                most = most.max(f);
                sum += f;
                n += 1;
            }
            // (from 4 s on, at speed: its rear wheels' rims against the ground under them)
            if k >= 240 {
                let v = g.world.body(g.vehs[car].built.chassis).map_or(0.0, |b| {
                    Vec3::from(b.linear_velocity()).with_y(0.0).length()
                });
                if let Ride::Car(id) = g.vehs[car].built.vehicle {
                    let c = g.world.vehicle(id).unwrap();
                    for w in [2, 3] {
                        let rim = c.wheel(w).map_or(0.0, |w| w.angular_velocity) * radius;
                        slip += (rim.abs() - v).abs() / v.max(0.5);
                        slips += 1;
                    }
                }
            }
        }
        let towed = (g.body_at(g.vehs[car].built.chassis) - from)
            .with_y(0.0)
            .length();
        let hooked = g.tow.trucks[0].hook.is_some();
        // stopped, set down and let go: held again
        g.players[0].input.f = -1.0;
        for _ in 0..240 {
            g.step();
        }
        g.players[0].input.f = 0.0;
        g.unhook(0);
        if let Some(a) = g.vehs[truck].built.powered(crate::tow::LIFT) {
            a.aim(0.0);
        }
        for _ in 0..180 {
            g.step();
        }
        // (as a driver leaves it again: no hand brake, the motor or the gear alone)
        g.vehs[car].ign.parked = false;
        let held_after = shove(&mut g);
        let row = (
            model,
            held_before,
            towed,
            slip / slips.max(1) as f32,
            sum / n.max(1) as f32 / 1000.0,
            most / 1000.0,
            hooked,
            gear_hooked,
            gears.clone(),
            held_after,
        );
        println!(
            "EV TOW {model}: off in gear, shoved at 1.5 m/s it went {:.2} m in 3 s; on the lift (gear {}) towed {:.1} m in 12 s, its rear rims off the ground's speed by {:.1}% on average, the hook {:.1} kN on average and {:.1} at most, still hooked {}; its gears while towed {:?}; set down, shoved again {:.2} m",
            row.1,
            row.7,
            row.2,
            row.3 * 100.0,
            row.4,
            row.5,
            row.6,
            row.8,
            row.9
        );
        rows.push(row);
    }
    let (cyber, sedan) = (&rows[0], &rows[1]);
    // off, its motor holds it (a shove of 1.5 m/s rolls a free car 4.5 m in 3 s)
    assert!(
        cyber.1 < 1.0 && cyber.9 < 1.0,
        "held before and after: {cyber:?}"
    );
    // towed, it rolls: as far as the sedan out of gear within a tenth, its wheels turning with
    // the ground, the hook holding
    assert!(cyber.6 && sedan.6, "still hooked: {cyber:?} {sedan:?}");
    assert!(
        cyber.2 > 0.9 * sedan.2 && cyber.2 > 30.0,
        "towed as far as the sedan: {cyber:?} {sedan:?}"
    );
    assert!(cyber.3 < 0.1, "its rear wheels roll: {cyber:?}");
    // and it never left drive: no neutral
    assert_eq!(cyber.7, 1);
    assert_eq!(cyber.8.iter().copied().collect::<Vec<_>>(), vec![1]);
    // (the sedan, an engine car, is towed out of gear as before)
    assert_eq!(sedan.8.iter().copied().collect::<Vec<_>>(), vec![0]);
}

/// A fresh `model` (the factory's numbers `spec` on it) standing in the middle of pit charging
/// bay `bay` (0 the first after the way in, 1 the second), facing down the lane, off, its battery
/// at `charge`: its slot.
fn in_pit_bay(
    g: &mut Game,
    model: &'static str,
    spec: Option<Spec>,
    bay: usize,
    charge: f32,
) -> usize {
    let (at, heading) = g.pit_bay_place(bay).expect("a charging bay");
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    if let Some(s) = spec {
        s.apply(&mut file);
    }
    // (asleep until something touches it, as the lot's cars stand, D-41's addition: awake, a
    // parked car creeps sideways a few millimetres a second, and these are watched for a touch)
    file.chassis.sleeps = true;
    let group = g.vehs.len() as u32 + 1;
    let slot = g
        .spawn_vehicle(model, file, group, at, heading, false, None)
        .unwrap();
    g.vehs[slot].spec = spec;
    g.vehs[slot].battery.charge = charge;
    g.vehs[slot].battery.limp = charge < battery::LIMP;
    slot
}

/// The owner: "there should be a charging station in the pit stop", then "there should be two
/// pitt chargers, and they should be along the pit path (so you can go into pit, charge, and go
/// quickly), so probably along the barrier". Two posts against the pit wall, each solid, each at
/// the middle of a bay along the wall. The cyber truck a quarter charged in the first bay and the
/// pit garage's electric track car in the second: the post each fills at, what the page is told,
/// and how long to full. While both stand there a sedan drives off the garage's pad over its
/// box, down the lane past both bays and out onto the track, and another takes the pit lane in
/// from the track and out again at 60 km/h (D-136's test, its bars); neither car at a post is
/// touched. Then the roadster a quarter charged in each bay in turn: each post fills it.
#[test]
fn the_pit_stops_two_chargers_fill_electrics_and_the_lane_stays_clear() {
    let (mut g, id) = super::pits::game();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let p = g.city.pits.clone().unwrap();
    let h0 = g.city.half + city::HW_VERGE;
    let wall = h0 + city::TRACK_IN - 2.6;
    assert_eq!(p.charge.len(), 2, "two charging bays");
    let first = g.city.chargers.len() - 2;
    let secs = g.settings.get(settings::K::ChargeSecs);
    // each post is solid: a ray across its bay's middle at 1 m up, toward the wall, meets it
    // before the wall
    let layers = [oxijolt::ObjectLayer::NON_MOVING];
    let mut solid = Vec::new();
    for (n, b) in p.charge.iter().enumerate() {
        let post = &g.city.chargers[first + n];
        assert!(
            post.at[0] > b[0] && post.at[0] < b[2] && post.at[2] > b[3] && post.at[2] < wall,
            "post {n} {:?} by its bay {b:?}, the wall at {wall}",
            post.at
        );
        let ray = oxijolt::RayCast::new(
            v3(Vec3::new(post.at[0], 1.0, b[1])),
            (Vec3::Z * (wall + 0.3 - b[1])).into(),
        );
        let hit = g
            .world
            .cast_ray(&ray, &QueryFilter::new().object_layers(&layers))
            .ok()
            .flatten()
            .map(|h| b[1] + h.fraction * (wall + 0.3 - b[1]));
        solid.push(hit);
    }
    let cars = [
        in_pit_bay(&mut g, "cyber", None, 0, 0.25),
        in_pit_bay(
            &mut g,
            "trackcar",
            Some(crate::ready::track_spec()),
            1,
            0.25,
        ),
    ];
    let stood: Vec<Vec3> = cars
        .iter()
        .map(|&s| g.body_at(g.vehs[s].built.chassis))
        .collect();
    let mut full_in = [None; 2];
    let mut told = [0.0f32; 2];
    let mut at_post = [BTreeSet::new(), BTreeSet::new()];
    let n0 = g.events.len();
    for t in 1..=(25.0 / DT) as usize {
        g.step();
        for (n, &s) in cars.iter().enumerate() {
            let b = &g.vehs[s].battery;
            if let Some(i) = b.post {
                at_post[n].insert(i);
            }
            if full_in[n].is_none() && b.charge >= 1.0 {
                full_in[n] = Some(t as f32 * DT);
            }
            if t == 300 {
                told[n] = b.charge;
            }
        }
    }
    for (n, &s) in cars.iter().enumerate() {
        let says: Vec<&Value> = g.events[n0.min(g.events.len())..]
            .iter()
            .filter(|e| e["k"] == "charge" && e["veh"] == s)
            .collect();
        let said_post = says.first().map(|e| e["post"].clone());
        let said_filling = says.iter().any(|e| e["filling"] == true);
        let post = &g.city.chargers[first + n];
        println!(
            "EV PIT CHARGER {n}: the post at ({:.1}, {:.2}) facing ({}, {}), solid at z {:?} (the pit wall's face at {wall:.2}); its bay {:?}; a {} at ({:.1}, {:.1}) from 25%: at post {:?} (this one is {}), {:.0}% after 5 s, full in {:?} s; the page told of post {said_post:?}, filling {said_filling}, {} times",
            post.at[0],
            post.at[2],
            post.face[0],
            post.face[1],
            solid[n],
            p.charge[n],
            g.vehs[s].model,
            stood[n].x,
            stood[n].z,
            at_post[n],
            first + n,
            told[n] * 100.0,
            full_in[n],
            says.len()
        );
        assert!(
            solid[n].is_some_and(|z| (z - post.at[2]).abs() < 0.5 && z < wall),
            "post {n}: not solid before the wall: {:?}",
            solid[n]
        );
        assert_eq!(
            at_post[n].iter().copied().collect::<Vec<_>>(),
            vec![first + n],
            "bay {n}: it charges at its own post"
        );
        // (a post fills from empty in the world's `charge_secs`, 20 s: three quarters in 15 s)
        assert!(
            told[n] > 0.25 + 0.9 * 5.0 / secs,
            "bay {n}: {} after 5 s",
            told[n]
        );
        assert!(
            full_in[n].is_some_and(|t| t < 0.75 * secs + 1.0),
            "bay {n}: full in {:?} s",
            full_in[n]
        );
        assert!(said_post == Some(json!(first + n)) && said_filling);
    }
    // with both standing there: off the garage's pad, over its box, down the lane past both bays
    // and out onto the track (stopped there before its driver gets out)
    let mid = h0 + city::TRACK_IN + city::TRACK_WIDTH / 2.0;
    let slot = super::pits::sedan_at(&mut g, p.pad[0], p.pad[2], p.heading);
    g.enter_running(k, slot).expect("at its wheel");
    for _ in 0..60 {
        g.step();
    }
    let mut marks = super::pits::pad_to_lane(&g, &p);
    let lane = marks.last().unwrap().z;
    marks.extend([
        Vec3::new(-city::PIT_WALL_RUN, 0.0, lane),
        Vec3::new(-city::PITS_HALF + 2.0, 0.0, mid),
        Vec3::new(-125.0, 0.0, mid),
    ]);
    let c = super::pits::drive_marks(&mut g, k, slot, &marks, 20.0, 90.0);
    g.players[k].input.f = -1.0;
    for _ in 0..180 {
        g.step();
    }
    g.players[k].input.f = 0.0;
    g.quit_vehicle(k);
    // and the pit lane in and out at 60 km/h, as D-136's test drives it
    let (into, out) = super::pits::pit_paths(&g);
    let slot = super::pits::at_speed(&mut g, k, "sedan", into[0], 60.0);
    let a = super::pits::drive_marks(&mut g, k, slot, &into, 60.0, 30.0);
    g.quit_vehicle(k);
    let slot = super::pits::at_speed(&mut g, k, "sedan", out[0], 60.0);
    let b = super::pits::drive_marks(&mut g, k, slot, &out, 60.0, 30.0);
    let moved: Vec<f32> = cars
        .iter()
        .zip(&stood)
        .map(|(&s, at)| {
            (g.body_at(g.vehs[s].built.chassis) - *at)
                .with_y(0.0)
                .length()
        })
        .collect();
    println!(
        "EV PIT CHARGERS, a car at each: from the garage's pad down the lane (its middle at z {lane:.1}, the bays' lane-side line at {:.1}) and out onto the track at 20 km/h {c:?}; the pit lane in at 60 km/h {a:?}, out at 60 km/h {b:?}; the cars at the posts moved {moved:.3?} m, their charge {:.0}% and {:.0}%",
        p.charge[0][1],
        g.vehs[cars[0]].battery.charge * 100.0,
        g.vehs[cars[1]].battery.charge * 100.0
    );
    assert!(a.reached && a.crashes == 0 && a.strayed < 3.0, "in: {a:?}");
    assert!(b.reached && b.crashes == 0 && b.strayed < 3.0, "out: {b:?}");
    assert!(c.reached && c.crashes == 0, "from the pad: {c:?}");
    assert!(
        moved.iter().all(|&m| m < 0.05),
        "a car at a charger was moved: {moved:?}"
    );
    assert!(cars.iter().all(|&s| g.vehs[s].battery.charge == 1.0));
    // the roadster in each bay in its turn
    for &s in &cars {
        g.despawn_vehicle(s);
    }
    for bay in 0..2 {
        let slot = in_pit_bay(&mut g, "roadster", None, bay, 0.25);
        for _ in 0..(5.0 / DT) as usize {
            g.step();
        }
        let bt = g.vehs[slot].battery;
        println!(
            "EV PIT CHARGER {bay}: the roadster in its bay, from 25%: {:.0}% after 5 s, at post {:?}",
            bt.charge * 100.0,
            bt.post
        );
        assert_eq!(bt.post, Some(first + bay), "the roadster in bay {bay}");
        assert!(
            bt.charge > 0.25 + 0.9 * 5.0 / secs,
            "the roadster in bay {bay}: {} after 5 s",
            bt.charge
        );
        g.despawn_vehicle(slot);
    }
}

/// "so you can go into pit, charge, and go quickly": the cyber truck, a tenth charged, driven
/// west down the pit lane at 25 km/h, pulls in off the lane to the first bay and stops beside
/// its post; it stands 6 s on the charger; it pulls out forward into the lane and on down it,
/// past the second bay. It is never in reverse; nothing is struck. Then the same into the
/// second bay and out past the pit wall's end onto the track.
#[test]
fn into_the_pit_charge_and_out_again_without_reversing() {
    let (mut g, id) = super::pits::game();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let p = g.city.pits.clone().unwrap();
    let h0 = g.city.half + city::HW_VERGE;
    let mid = h0 + city::TRACK_IN + city::TRACK_WIDTH / 2.0;
    let lane = (p.boxes[0][3] + h0 + city::TRACK_IN - 2.6) / 2.0;
    let first = g.city.chargers.len() - 2;
    let secs = g.settings.get(settings::K::ChargeSecs);
    // the truck in the lane's middle 14 m east of the first bay, facing west
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("cyber"))).unwrap();
    tune(&mut file);
    let start = Vec3::new(p.charge[0][2] + 14.0, 0.0, lane);
    let group = g.vehs.len() as u32 + 1;
    let slot = g
        .spawn_vehicle("cyber", file, group, start, -90.0, false, None)
        .unwrap();
    g.vehs[slot].battery.charge = 0.1;
    for _ in 0..60 {
        g.step();
    }
    g.enter_running(k, slot).expect("at its wheel");
    let mut gears = BTreeSet::new();
    let mut rows = Vec::new();
    for bay in 0..2 {
        let [x0, z0, x1, z1] = p.charge[bay];
        let (bx, bz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
        let from = g.body_at(g.vehs[slot].built.chassis);
        // in: off the lane into the bay, to a truck's half length short of its far end
        let marks = [
            from.with_y(0.0),
            Vec3::new(x1 + 5.0, 0.0, lane + 0.5),
            Vec3::new(x1 - 1.0, 0.0, bz),
            Vec3::new(bx - 0.5, 0.0, bz),
        ];
        let n0 = g.events.len();
        let into = super::pits::drive_marks(&mut g, k, slot, &marks, 25.0, 40.0);
        gears.insert(g.vehs[slot].gear);
        g.players[k].input.f = -1.0;
        g.players[k].input.s = 0.0;
        let mut stopped = 0;
        for t in 0..300 {
            g.step();
            gears.insert(g.vehs[slot].gear);
            let v = g
                .world
                .body(g.vehs[slot].built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
            if v < 0.05 {
                stopped = t;
                break;
            }
        }
        g.players[k].input.f = 0.0;
        let at = g.body_at(g.vehs[slot].built.chassis);
        let before = g.vehs[slot].battery.charge;
        for _ in 0..(6.0 / DT) as usize {
            g.step();
            gears.insert(g.vehs[slot].gear);
        }
        let (after, post) = (g.vehs[slot].battery.charge, g.vehs[slot].battery.post);
        // out: forward into the lane's middle and on west
        let on = if bay == 0 {
            vec![
                at.with_y(0.0),
                Vec3::new(x0 - 6.0, 0.0, lane),
                Vec3::new(p.charge[1][2] + 14.0, 0.0, lane),
            ]
        } else {
            vec![
                at.with_y(0.0),
                Vec3::new(x0 - 6.0, 0.0, lane),
                Vec3::new(-city::PIT_WALL_RUN, 0.0, lane),
                Vec3::new(-city::PITS_HALF + 2.0, 0.0, mid),
                Vec3::new(-125.0, 0.0, mid),
            ]
        };
        let out = super::pits::drive_marks(&mut g, k, slot, &on, 25.0, 60.0);
        gears.insert(g.vehs[slot].gear);
        let crashes = g.events[n0.min(g.events.len())..]
            .iter()
            .filter(|e| e["k"] == "crash")
            .count();
        println!(
            "EV PIT STOP bay {bay}: in off the lane {into:?}, stopped {:.2} s after the brake at ({:.1}, {:.1}) (the bay x {x0}..{x1}, z {z0:.1}..{z1:.1}); 6 s there: {:.0}% to {:.0}%, at post {post:?} (this one is {}); out and on {out:?}; crashes in all {crashes}",
            stopped as f32 * DT,
            at.x,
            at.z,
            before * 100.0,
            after * 100.0,
            first + bay
        );
        rows.push((into, out, at, before, after, post, crashes));
        assert!(
            at.x > x0 && at.x < x1 && at.z > z0 - 0.3 && at.z < z1 + 0.3,
            "bay {bay}: it stopped at ({}, {}), out of the bay",
            at.x,
            at.z
        );
        assert_eq!(post, Some(first + bay), "bay {bay}: not at its post");
        assert!(
            after > before + 0.9 * 6.0 / secs - 0.05,
            "bay {bay}: {before} to {after} in 6 s"
        );
    }
    println!("EV PIT STOP: every gear it was in {gears:?}");
    assert_eq!(
        gears.iter().copied().collect::<Vec<_>>(),
        vec![1],
        "never in reverse"
    );
    for (bay, r) in rows.iter().enumerate() {
        assert!(r.0.reached && r.1.reached, "bay {bay}: {:?} {:?}", r.0, r.1);
        assert_eq!(r.6, 0, "bay {bay}: something struck");
    }
}

/// A probe (D-167): the ready track car up to 30 km/h at full throttle and left by Q, traced
/// each tenth of a second for 3 s: its speed, its rear wheels' rims against the ground, the
/// motor's revs, what it is asked (gas, brake) and whether it is left rolling. `EV_PROBE_F`
/// sets the throttle up to 30 km/h (1 by default).
#[test]
#[ignore = "a probe: cargo test -p play --release q_coast_probe -- --ignored --nocapture"]
fn q_coast_probe() {
    let f: f32 = std::env::var("EV_PROBE_F")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0);
    let model = std::env::var("EV_PROBE_MODEL").unwrap_or("trackcar".into());
    let model: &'static str = Box::leak(model.into_boxed_str());
    let spec = crate::ready::spec_of(model);
    let mut r = rig(model, spec);
    let slot = r.slot;
    let radius = r.g.vehs[slot].file.wheels.radius;
    let trace = |r: &Rig, label: &str| {
        let v = r.forward();
        let rims: Vec<f32> = match r.g.vehs[slot].built.vehicle {
            Ride::Car(id) => {
                let c = r.g.world.vehicle(id).unwrap();
                (0..4)
                    .map(|w| c.wheel(w).map_or(0.0, |w| w.angular_velocity) * radius)
                    .collect()
            }
            _ => Vec::new(),
        };
        let inp = r.g.vehs[slot].built.input;
        println!(
            "PROBE {label}: {:.2} km/h; rims (fl, fr, rl, rr) {:.2?} m/s against {:.2}; motor {:.0} rpm (revs {:.0}); asked forward {:.2} brake {:.2} hand {:.2}; left {:?}, gear {}",
            v * 3.6,
            rims,
            v,
            match r.g.vehs[slot].built.vehicle {
                Ride::Car(id) => r.g.world.vehicle(id).map_or(0.0, |c| c.engine_rpm()),
                _ => 0.0,
            },
            r.g.vehs[slot].revs,
            inp.forward,
            inp.brake,
            inp.hand_brake,
            r.g.vehs[slot].left,
            r.g.vehs[slot].gear
        );
    };
    r.g.players[0].input.f = f;
    for _ in 0..(20.0 / DT) as usize {
        if r.forward() * 3.6 >= 30.0 {
            break;
        }
        r.g.step();
    }
    trace(&r, "at 30");
    r.g.players[0].input.f = 0.0;
    r.g.players[0].input.quits += 1;
    r.g.step();
    trace(&r, "Q");
    for t in 1..=180 {
        r.g.step();
        if t % 6 == 0 {
            trace(&r, &format!("{:.1} s", t as f32 * DT));
        }
    }
}
