//! The pickup made lighter (D-118's addition; the owner: "the van and truck are great. i think the
//! truck should be and feel a little lighter, but its nice") and the 18-wheeler's low gears (D-112's
//! addition; the owner: "im not sure about the 18wheeler gears, are the low gears correctly tuned?
//! because it seems like 1-5 are all the same"). The measures are ignored and print.

use super::fishtail::Rig;
use super::*;

/// The models a measure runs on (`TRUCKS_MODELS`, or `default`).
fn models(default: &str) -> Vec<&'static str> {
    std::env::var("TRUCKS_MODELS")
        .unwrap_or(default.into())
        .split(',')
        .map(|m| &*Box::leak(m.to_string().into_boxed_str()))
        .collect()
}

/// The yaw rate's rise in a step steer: on the fishtail pad at `kmh` with the speed held, the wheel
/// put over to `s` and held 4 s: the steady yaw rate (deg/s, its last second's mean), the seconds
/// to 90% of it, and the most roll (deg, toward the outside).
fn step_steer(model: &'static str, kmh: f32, s: f32) -> (f32, f32, f32) {
    let mut r = Rig::new(model);
    r.by_revs = true;
    for _ in 0..(60.0 / DT) as u32 {
        let now = r.forward() * 3.6;
        if now >= kmh - 1.0 {
            break;
        }
        r.step(1.0, 0.0);
    }
    for _ in 0..(1.5 / DT) as u32 {
        let f = ((kmh - r.forward() * 3.6) * 0.3).clamp(-0.3, 1.0);
        r.step(f, 0.0);
    }
    let mut yaws = Vec::new();
    let mut roll = 0.0f32;
    for _ in 0..(4.0 / DT) as u32 {
        let f = ((kmh - r.forward() * 3.6) * 0.3).clamp(-0.3, 1.0);
        let t = r.step(f, s);
        yaws.push(t.yaw.abs());
        if let Some((_, q)) = pose(&r.g.world, r.g.vehs[r.slot].built.chassis) {
            // (turning right, s > 0, the outside is its left: its left down is rolling out)
            let left_up = (q * Vec3::X).y.clamp(-1.0, 1.0).asin().to_degrees();
            roll = roll.max(if s > 0.0 { -left_up } else { left_up });
        }
    }
    let last = (1.0 / DT) as usize;
    let steady = yaws[yaws.len() - last..].iter().sum::<f32>() / last as f32;
    let rise = yaws
        .iter()
        .position(|&y| y >= 0.9 * steady)
        .map_or(f32::NAN, |i| (i + 1) as f32 * DT);
    (steady, rise, roll)
}

/// The pickup's feel against the sedan and the van (`TRUCKS_MODELS`): its mass; 0 to 30, 60 and
/// 100 km/h and its top (smallcars' `run_up` for 60, 100 and the top); the stop from 50; a step
/// steer at 60 km/h at 0.3 of the lock (its yaw rate's rise and its roll); and D-110's held turn and
/// lane change (`grip::measure`, the shared grip off).
#[test]
#[ignore = "a measure: cargo test -p play --release pickup_feel -- --ignored --nocapture"]
fn pickup_feel() {
    for m in models("pickup,sedan,van") {
        let mass = {
            let r = Rig::new(m);
            let v = &r.g.vehs[r.slot];
            std::iter::once(v.built.chassis)
                .chain(
                    v.built
                        .panels
                        .iter()
                        .filter(|p| p.weld.is_some())
                        .map(|p| p.body),
                )
                .filter_map(|b| r.g.world.body(b).ok().and_then(|b| b.mass()))
                .sum::<f32>()
        };
        let to_30 = {
            let mut r = Rig::new(m);
            r.by_revs = true;
            (0..(30.0 / DT) as u32)
                .position(|_| r.step(1.0, 0.0).kmh >= 30.0)
                .map_or(f32::NAN, |i| (i + 1) as f32 * DT)
        };
        let (t60, t100, top) = super::smallcars::run_up(m);
        let (stop, _) = super::smallcars::stop_from(m, 50.0);
        let (steady, rise, roll) = step_steer(m, 60.0, 0.3);
        let g = super::grip::measure(m, false);
        println!(
            "FEEL {m}: {mass:.0} kg; 0-30 {to_30:.2} s, 0-60 {t60:.2} s, 0-100 {t100:.2} s, top {top:.1} km/h; stop from 50 {stop:.2} m; step steer at 60, 0.3: {steady:.1}°/s steady, 90% in {rise:.2} s, rolled {roll:.2}°; held turn: most yaw {:.1}°/s, slip {:.1}°, settles {:.2} s, tilt {:.2}°, on stops {}; lane change at {:.0}: most yaw {:.1}°/s, slip {:.1}°, swings {}, settles {:.2} s",
            g.held.peak_yaw,
            g.held.peak_beta,
            g.held.settle,
            g.held_tilt,
            g.held_stops,
            g.lane_kmh,
            g.lane.peak_yaw,
            g.lane.peak_beta,
            g.lane.swings,
            g.lane.settle
        );
    }
}

// --------------------------------------------------------------------- the 18-wheeler's gears

/// What one gear did, pulling through it on the gas.
#[derive(Debug, Default, Clone)]
struct Gear {
    n: i32,
    from_kmh: f32,
    to_kmh: f32,
    secs: f32,
    /// the pull at the driven wheels' contacts (kN): its mean and its most
    pull: f32,
    pull_most: f32,
    /// the most a driven wheel's rim ran ahead of the ground (its slip ratio), and the most revs
    slip: f32,
    rpm: f32,
    /// the gear Jolt's gearbox was in and the gear the dash read, if they ever differed
    jolt_gear_differed: bool,
}

/// The rig (`trailer`) or the tractor alone on a floor of its own, its driver in it: from a
/// standstill in `from`, W held, a paddle up (off the gas for the tick) each time the engine
/// reaches `shift_at` rpm, through gear `last`, `secs` at most. Each gear's run.
fn pull_through(trailer: bool, from: i32, last: i32, shift_at: f32, secs: f32) -> Vec<Gear> {
    let (mut g, t, _) = super::semi::on_the_floor("semi", trailer);
    super::semi::aboard(&mut g, t);
    // (`SEMI_AXLE`: the axle torque limit tried, N·m; 0 for none)
    if let Some(a) = std::env::var("SEMI_AXLE")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
    {
        g.vehs[t].file.gearbox.axle_torque = (a > 0.0).then_some(a);
    }
    while g.vehs[t].gear < from {
        g.players[0].input.f = 0.0;
        g.players[0].input.ups += 1;
        g.step();
    }
    let radius = g.vehs[t].file.wheels.radius;
    let driven = g.vehs[t].file.driven_wheels();
    let mut out: Vec<Gear> = Vec::new();
    let mut cur = Gear {
        n: g.vehs[t].gear,
        ..Default::default()
    };
    let (mut ticks, mut pulls) = (0u32, 0.0f32);
    let mut done = false;
    for _ in 0..(secs / DT) as usize {
        let kmh = super::semi::forward(&g, t) * 3.6;
        let gear = g.vehs[t].gear;
        if gear != cur.n {
            cur.to_kmh = kmh;
            cur.secs = ticks as f32 * DT;
            cur.pull = pulls / ticks.max(1) as f32;
            out.push(cur.clone());
            if gear > last {
                done = true;
                break;
            }
            cur = Gear {
                n: gear,
                from_kmh: kmh,
                ..Default::default()
            };
            ticks = 0;
            pulls = 0.0;
        }
        let rpm = g.vehs[t].revs;
        let up = rpm >= shift_at && g.vehs[t].gear == g.vehs[t].want && ticks as f32 * DT >= 0.2;
        let p = &mut g.players[0];
        p.input.f = if up { 0.0 } else { 1.0 };
        p.input.s = 0.0;
        if up {
            p.input.ups += 1;
        }
        g.step();
        ticks += 1;
        cur.rpm = cur.rpm.max(g.vehs[t].revs);
        let v = super::semi::forward(&g, t);
        if let Ride::Car(id) = g.vehs[t].built.vehicle
            && let Ok(c) = g.world.vehicle(id)
        {
            let mut pull = 0.0;
            for &i in &driven {
                if let Some(w) = c.wheel(i) {
                    pull += w.longitudinal_lambda / DT;
                    if w.contact.is_some() {
                        let rim = w.angular_velocity * radius;
                        cur.slip = cur.slip.max((rim - v) / v.abs().max(1.0));
                    }
                }
            }
            if std::env::var("SEMI_TRACE").is_ok() && ticks % 6 == 1 && ticks < 200 {
                let ws: Vec<String> = driven
                    .iter()
                    .filter_map(|&i| c.wheel(i).map(|w| (i, w)))
                    .map(|(i, w)| {
                        format!(
                            "{i}: load {:.1} pull {:.1} rim {:.2}",
                            w.suspension_lambda / DT / 1000.0,
                            w.longitudinal_lambda / DT / 1000.0,
                            w.angular_velocity * radius
                        )
                    })
                    .collect();
                println!(
                    "  trace gear {} t {:.2} v {:.2} m/s engine {:.0} rpm (Jolt {:.0}): {ws:?}",
                    g.vehs[t].gear,
                    ticks as f32 * DT,
                    v,
                    g.vehs[t].revs,
                    c.engine_rpm()
                );
            }
            let pull = pull.abs() / 1000.0;
            pulls += pull;
            cur.pull_most = cur.pull_most.max(pull);
            if c.current_gear() != g.vehs[t].gear {
                cur.jolt_gear_differed = true;
            }
        }
    }
    if !done {
        cur.to_kmh = super::semi::forward(&g, t) * 3.6;
        cur.secs = ticks as f32 * DT;
        cur.pull = pulls / ticks.max(1) as f32;
        out.push(cur);
    }
    out
}

fn fmt_gears(gs: &[Gear]) -> String {
    gs.iter()
        .map(|g| {
            format!(
                "\n    {:>2}: {:5.1} -> {:5.1} km/h in {:5.2} s, pull {:5.1} kN (most {:5.1}), slip {:.2}, {:4.0} rpm{}",
                g.n,
                g.from_kmh,
                g.to_kmh,
                g.secs,
                g.pull,
                g.pull_most,
                g.slip,
                g.rpm,
                if g.jolt_gear_differed {
                    ", Jolt's gear not the dash's"
                } else {
                    ""
                }
            )
        })
        .collect()
}

/// Gears 1 to 8 of the 18-wheeler, loaded and alone: up through them from first, shifting at the
/// red line (2,050 rpm); and each of its first four (the gears it pulls away in) from a standstill,
/// W held 3 s: how fast, how hard it pulled, and whether its tyres spun.
#[test]
#[ignore = "a measure: cargo test -p play --release semi_low_gears -- --ignored --nocapture"]
fn semi_low_gears() {
    let shift_at: f32 = std::env::var("SEMI_SHIFT_AT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2050.0);
    for trailer in [true, false] {
        let gs = pull_through(trailer, 1, 8, shift_at, 90.0);
        println!(
            "LOW GEARS {}: from first, up at {shift_at:.0} rpm:{}",
            if trailer { "loaded" } else { "alone" },
            fmt_gears(&gs)
        );
        for from in 1..=4 {
            let gs = pull_through(trailer, from, from, 9999.0, 3.0);
            let first = gs.first().cloned().unwrap_or_default();
            println!(
                "LOW GEARS {} from a standstill in {from}: {}",
                if trailer { "loaded" } else { "alone" },
                fmt_gears(&[first])
            );
        }
    }
}

/// D-112's 2026-11-06 addition: loaded, the 18-wheeler's low gears pull through their own speeds.
/// Up from first at the red line, third to eighth each last 0.4 s or more (with full torque its
/// drive tyres spun through them and each was over in about 0.2 to 0.5 s, the engine on its
/// limiter); pulled away in third and in fourth, W held 3 s, it gains speed with the engine still
/// under its red line (on full torque it sat on it, its tyres spinning).
#[test]
fn the_semi_s_low_gears_pull_through_their_speeds() {
    let gs = pull_through(true, 1, 8, 2050.0, 60.0);
    println!("LOW GEARS loaded, from first:{}", fmt_gears(&gs));
    for g in gs.iter().filter(|g| (3..=8).contains(&g.n)) {
        assert!(g.secs >= 0.4, "gear {}: {:.2} s", g.n, g.secs);
    }
    for from in [3, 4] {
        let g = pull_through(true, from, from, 9999.0, 3.0)[0].clone();
        println!(
            "LOW GEARS loaded, from a standstill in {from}:{}",
            fmt_gears(&[g.clone()])
        );
        assert!(g.to_kmh > 5.0, "gear {from}: {:.1} km/h", g.to_kmh);
        let (mut gm, t, _) = super::semi::on_the_floor("semi", true);
        super::semi::aboard(&mut gm, t);
        while gm.vehs[t].gear < from {
            gm.players[0].input.f = 0.0;
            gm.players[0].input.ups += 1;
            gm.step();
        }
        for _ in 0..(3.0 / DT) as u32 {
            gm.players[0].input.f = 1.0;
            gm.step();
        }
        let rpm = gm.vehs[t].revs;
        println!("LOW GEARS loaded, 3 s of W in {from}: {rpm:.0} rpm");
        assert!(rpm < 2000.0, "gear {from}: {rpm:.0} rpm");
    }
}
