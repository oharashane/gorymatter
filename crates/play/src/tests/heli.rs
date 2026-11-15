//! The helicopter (D-134).

use super::*;
use crate::stats::Cause;

/// (a probe: what stands where, from above, after the first step: each 4 m cell's highest hit of a
/// ray from 80 m down, as a letter: '.' the ground, digits metres, '#' over 9 m)
#[test]
#[ignore]
fn heli_map() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.step();
    let (x0, x1, z0, z1, cell) = (-300.0f32, 300.0f32, -300.0f32, 300.0f32, 4.0f32);
    let mut z = z1;
    while z >= z0 {
        let mut line = String::new();
        let mut x = x0;
        while x <= x1 {
            let ray =
                oxijolt::RayCast::new(RVec3::new(x, 80.0, z), oxijolt::Vec3::new(0.0, -82.0, 0.0));
            let h = g
                .world
                .cast_ray(&ray, &QueryFilter::new())
                .ok()
                .flatten()
                .map(|hit| 80.0 - hit.fraction * 82.0);
            line.push(match h {
                None => ' ',
                Some(h) if h < 0.25 => '.',
                Some(h) if h < 1.0 => ',',
                Some(h) if h < 9.5 => char::from_digit(h.round() as u32, 10).unwrap(),
                Some(_) => '#',
            });
            x += cell;
        }
        println!("MAP{z:6.0} {line}");
        z -= cell;
    }
    for h in &g.city.homes {
        println!("home {} at {:?}", h.model, h.at);
    }
    println!("spawn {:?}", g.city.spawn);
}

/// The town (seed 1987) with one player joined and the first step taken; the helicopter's slot.
pub(super) fn heli_town() -> (Game, usize) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.step();
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == crate::heli::MODEL)
        .expect("a helicopter");
    (g, slot)
}

/// Player `k`'s keys and mouse for `secs`, watching each tick.
pub(super) fn hold(
    g: &mut Game,
    k: usize,
    f: f32,
    s: f32,
    stick: [f32; 2],
    secs: f32,
    mut each: impl FnMut(&Game),
) {
    for _ in 0..(secs / DT).round() as usize {
        g.players[k].input.f = f;
        g.players[k].input.s = s;
        g.players[k].input.stick = stick;
        g.step();
        each(g);
    }
}

pub(super) fn heli_state(g: &Game, slot: usize) -> (Vec3, Vec3, Quat, gmat::heli::Flight) {
    let v = &g.vehs[slot];
    let b = g.world.body(v.built.chassis).unwrap();
    (
        Vec3::from(b.position()),
        Vec3::from(b.linear_velocity()),
        Quat::from(b.rotation()),
        v.built.heli.as_ref().unwrap().out,
    )
}

#[test]
#[ignore]
fn heli_town_probe() {
    let (mut g, slot) = heli_town();
    let (p, _, r, _) = heli_state(&g, slot);
    println!("PROBE at home {p:.2?} up {:.3}", (r * Vec3::Y).y);
    g.enter_vehicle(0, slot).unwrap();
    let mut t = 0.0f32;
    let phases: [(f32, f32, f32, [f32; 2], &str); 6] = [
        (14.0, 0.0, 0.0, [0.0, 0.0], "spin up"),
        (5.0, 1.0, 0.0, [0.0, 0.0], "W"),
        (6.0, 0.0, 0.0, [0.0, 0.0], "hover"),
        (10.0, 0.0, 0.0, [0.0, 1.0], "forward"),
        (12.0, 0.0, 0.0, [0.0, 0.0], "let go"),
        (14.0, -1.0, 0.0, [0.0, 0.0], "S"),
    ];
    for (secs, f, s, stick, what) in phases {
        let mut n = 0;
        hold(&mut g, 0, f, s, stick, secs, |g| {
            n += 1;
            if n % 60 == 0 {
                let (p, v, r, o) = heli_state(g, slot);
                let (yaw, pitch, roll) = r.to_euler(glam::EulerRot::YXZ);
                println!(
                    "PROBE {what:8} t {:5.1} p ({:7.2},{:6.2},{:7.2}) v {:5.2} vy {:5.2} rpm {:4.0} thrust {:5.0} P {:4.1} kW lever {:.2} yaw {:6.1} pitch {:5.1} roll {:5.1} run {} clear {:?}",
                    t + n as f32 * DT,
                    p.x,
                    p.y,
                    p.z,
                    v.with_y(0.0).length(),
                    v.y,
                    o.omega * 60.0 / std::f32::consts::TAU,
                    o.thrust,
                    o.power / 1000.0,
                    o.controls.collective,
                    yaw.to_degrees(),
                    pitch.to_degrees(),
                    roll.to_degrees(),
                    g.vehs[slot].ign.code(),
                    o.clearance.map(|c| (c * 100.0).round() / 100.0)
                );
            }
        });
        t += secs;
    }
    g.exit_vehicle(0);
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 40.0, |_| {});
    let (_, _, _, o) = heli_state(&g, slot);
    println!(
        "PROBE out 40 s: rpm {:.0} run {}",
        o.omega * 60.0 / std::f32::consts::TAU,
        g.vehs[slot].ign.code()
    );
}

/// Where the measures stand: on the 3 km floor east of the town, far from everything.
const FLOOR_AT: Vec3 = Vec3::new(1000.0, 0.0, -1200.0);

/// The town with one player, a floor of its own east of it, and the town's helicopter taken away and
/// a fresh one (as the game tunes it) standing at `FLOOR_AT` facing +Z, settled; the player in it,
/// its engine started as they sat. Its slot.
pub(super) fn heli_floor() -> (Game, usize) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 1500.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(1000.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    g.step();
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == crate::heli::MODEL)
        .expect("a helicopter");
    let group = g.vehs[slot].group;
    g.despawn_vehicle(slot);
    let mut file =
        vehicle::load(&repo_root().join(vehicle::model_path(crate::heli::MODEL))).unwrap();
    tune(&mut file);
    let slot = g
        .spawn_vehicle(
            crate::heli::MODEL,
            file,
            group,
            FLOOR_AT,
            0.0,
            false,
            crate::fastcars::paint_of(crate::heli::MODEL),
        )
        .unwrap();
    for _ in 0..60 {
        g.step();
    }
    g.enter_vehicle(0, slot).expect("in it");
    (g, slot)
}

fn rpm(g: &Game, slot: usize) -> f32 {
    heli_state(g, slot).3.omega * 60.0 / std::f32::consts::TAU
}

/// Seconds until its rotor is at its speed (within 1 rpm), nothing pressed; at most `most`.
fn spin_up(g: &mut Game, slot: usize, most: f32) -> f32 {
    let mut t = 0.0;
    while t < most && rpm(g, slot) < 399.0 {
        hold(g, 0, 0.0, 0.0, [0.0, 0.0], DT, |_| {});
        t += DT;
    }
    t
}

/// A body of player `k`'s drawn box, a static block: `half` its half sizes, its middle `at`.
fn block(g: &mut Game, at: Vec3, half: Vec3) -> BodyId {
    g.world
        .create_body(
            &Shape::new_box(half.into()).unwrap(),
            &BodySettings::new_static().position(v3(at)).friction(0.9),
        )
        .unwrap()
}

/// The machine's reach over its bodies as they stand (its frame): its least and most corner, from
/// its boxes and the rotor's disc.
fn extent(g: &Game, slot: usize) -> (Vec3, Vec3) {
    let v = &g.vehs[slot];
    let (cp, cr) = pose(&g.world, v.built.chassis).unwrap();
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    let mut take = |p: Vec3| {
        let q = cr.inverse() * (p - cp);
        lo = lo.min(q);
        hi = hi.max(q);
    };
    let corners = |at: Vec3, rot: Quat, half: Vec3| {
        let mut c = Vec::new();
        for i in 0..8 {
            let s = Vec3::new(
                if i & 1 == 0 { -1.0 } else { 1.0 },
                if i & 2 == 0 { -1.0 } else { 1.0 },
                if i & 4 == 0 { -1.0 } else { 1.0 },
            );
            c.push(at + rot * (half * s));
        }
        c
    };
    let rotor = v.built.heli.as_ref().unwrap().rotor;
    for (i, p) in v.built.panels.iter().enumerate() {
        let Some((at, rot)) = pose(&g.world, p.body) else {
            continue;
        };
        if i == rotor {
            // (the disc: its radius every way round the mast)
            for a in 0..36 {
                let t = a as f32 / 36.0 * std::f32::consts::TAU;
                take(at + cr * Vec3::new(t.cos() * p.half.x, p.half.y, t.sin() * p.half.x));
            }
            continue;
        }
        for c in corners(at, rot, p.half) {
            take(c);
        }
    }
    for part in &v.file.chassis.parts {
        for c in corners(
            cp + cr * Vec3::from(part.at),
            cr,
            Vec3::from(part.size) / 2.0,
        ) {
            take(c);
        }
    }
    (lo, hi)
}

/// HELI: its numbers as the game flies it (D-134's specifications), each measured here: its size
/// and mass standing, its rotor's spin up, its hover, its climbs, its turn, its speed, its run down.
#[test]
#[ignore]
fn heli_specs() {
    let (mut g, slot) = heli_floor();
    let (lo, hi) = extent(&g, slot);
    let (p0, _, _, _) = heli_state(&g, slot);
    let floor = 0.0;
    let own: f32 = {
        let v = &g.vehs[slot];
        std::iter::once(v.built.chassis)
            .chain(v.built.panels.iter().map(|p| p.body))
            .filter_map(|b| g.world.body(b).ok().and_then(|b| b.mass()))
            .sum()
    };
    let pilot = g.vehs[slot]
        .seat
        .as_ref()
        .and_then(|s| g.world.body(s.body).ok().and_then(|b| b.mass()))
        .unwrap_or(0.0);
    println!(
        "HELI size: length {:.2} m (its rotor's front to its tail's end), width {:.2} m, height {:.2} m over the ground standing (the chassis's middle {:.3} m up); the fuselage alone {:.2} m long and {:.2} m wide",
        hi.z - lo.z,
        hi.x - lo.x,
        hi.y + p0.y - floor,
        p0.y - floor,
        {
            let v = &g.vehs[slot];
            let (mut a, mut b) = (f32::MAX, f32::MIN);
            for p in v.file.panels.iter().filter(|p| p.id != "rotor") {
                a = a.min(p.at[2] - p.size[2] / 2.0);
                b = b.max(p.at[2] + p.size[2] / 2.0);
            }
            b - a
        },
        {
            let v = &g.vehs[slot];
            let (mut a, mut b) = (f32::MAX, f32::MIN);
            for p in v.file.panels.iter().filter(|p| p.id != "rotor") {
                a = a.min(p.at[0] - p.size[0] / 2.0);
                b = b.max(p.at[0] + p.size[0] / 2.0);
            }
            let sk = v.file.skids.as_ref().unwrap();
            (b.max(sk.track / 2.0 + sk.tube / 2.0)) - (a.min(-sk.track / 2.0 - sk.tube / 2.0))
        }
    );
    println!(
        "HELI mass: {own:.0} kg as built, its pilot's seat body {pilot:.0} kg, {:.0} kg flying",
        own + pilot
    );
    let up = spin_up(&mut g, slot, 60.0);
    println!(
        "HELI spin up: its rotor at 400 rpm {up:.2} s after the pilot sat (its engine's starter and its clutch)"
    );
    // the hover, 3 m up, nothing pressed after a lift
    hold(&mut g, 0, 1.0, 0.0, [0.0, 0.0], 1.0, |_| {});
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 12.0, |_| {});
    let (mut p_sum, mut c_sum, mut n) = (0.0, 0.0, 0.0);
    let mut lo_y = f32::MAX;
    let mut hi_y = f32::MIN;
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 8.0, |g| {
        let (p, _, _, o) = heli_state(g, slot);
        p_sum += o.power;
        c_sum += o.pitch;
        n += 1.0;
        lo_y = lo_y.min(p.y);
        hi_y = hi_y.max(p.y);
    });
    let (_, _, _, o) = heli_state(&g, slot);
    println!(
        "HELI hover: its skids {:.2} m up, held within {:.2} m over 8 s; its rotor takes {:.1} kW of its engine's {:.1}, its collective {:.2} degrees, its thrust {:.0} N, the ground's effect {:.3}",
        o.clearance.unwrap_or(f32::NAN),
        hi_y - lo_y,
        p_sum / n / 1000.0,
        o.engine_most / 1000.0,
        c_sum / n,
        o.thrust,
        o.ground
    );
    // out of the ground's effect: up 30 m, hover
    hold(&mut g, 0, 1.0, 0.0, [0.0, 0.0], 9.0, |_| {});
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 10.0, |_| {});
    let (mut p_sum, mut n) = (0.0, 0.0);
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 5.0, |g| {
        p_sum += heli_state(g, slot).3.power;
        n += 1.0;
    });
    let (p, _, _, o) = heli_state(&g, slot);
    println!(
        "HELI hover out of the ground's effect ({:.1} m up): {:.1} kW, collective {:.2} degrees",
        p.y,
        p_sum / n / 1000.0,
        o.pitch
    );
    // the assist's climb (W held), its steady rate over the last 4 of 8 s
    let mut ys = Vec::new();
    hold(&mut g, 0, 1.0, 0.0, [0.0, 0.0], 8.0, |g| {
        ys.push(heli_state(g, slot).0.y)
    });
    let assist_climb = (ys[ys.len() - 1] - ys[ys.len() - 241]) / 4.0;
    let (_, _, _, o) = heli_state(&g, slot);
    println!(
        "HELI climb, the assist's (W held): {assist_climb:.2} m/s, its rotor taking {:.1} kW",
        o.power / 1000.0
    );
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 8.0, |_| {});
    // the best climb: W asking for more than it can give (12 m/s), the assist keeping its rotor at
    // its speed; the steady rate over the last 4 of 12 s
    if let Some(h) = g.vehs[slot].built.heli.as_mut() {
        h.pilot.ask_climb = Some(12.0);
    }
    let mut ys = Vec::new();
    let mut rpms = Vec::new();
    let mut kw = Vec::new();
    hold(&mut g, 0, 1.0, 0.0, [0.0, 0.0], 12.0, |g| {
        ys.push(heli_state(g, slot).0.y);
        rpms.push(rpm(g, slot));
        kw.push(heli_state(g, slot).3.power / 1000.0);
    });
    if let Some(h) = g.vehs[slot].built.heli.as_mut() {
        h.pilot.ask_climb = None;
    }
    let best_climb = (ys[ys.len() - 1] - ys[ys.len() - 241]) / 4.0;
    println!(
        "HELI climb, its best (W asking 12 m/s, its rotor kept at its speed): {best_climb:.2} m/s over the last 4 of 12 s, its rotor at {:.0} rpm, taking {:.1} kW",
        rpms[rpms.len() - 240..].iter().sum::<f32>() / 240.0,
        kw[kw.len() - 240..].iter().sum::<f32>() / 240.0
    );
    // and with the lever all the way up by hand (the assist off), 6 s: the blades pitched past
    // what the engine can turn
    g.settings.set_for_test(settings::K::HeliAssist, 0.0);
    let lever = heli_state_lever(&g, slot);
    if let Some(h) = g.vehs[slot].built.heli.as_mut() {
        h.pilot.lever = lever;
    }
    let mut ys = Vec::new();
    let mut rpms = Vec::new();
    hold(&mut g, 0, 1.0, 0.0, [0.0, 0.0], 6.0, |g| {
        ys.push(heli_state(g, slot).0.y);
        rpms.push(rpm(g, slot));
    });
    g.settings.set_for_test(settings::K::HeliAssist, 1.0);
    println!(
        "HELI the lever all the way up by hand (the assist off): {:.2} m/s over the last 2 of 6 s, its rotor down to {:.0} rpm",
        (ys[ys.len() - 1] - ys[ys.len() - 121]) / 2.0,
        rpms[rpms.len() - 1]
    );
    // settle again
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 15.0, |_| {});
    // the turn: A held 6 s, its rate over the last 3
    let mut yaws = Vec::new();
    hold(&mut g, 0, 0.0, -1.0, [0.0, 0.0], 6.0, |g| {
        let (_, _, r, _) = heli_state(g, slot);
        let f = r * Vec3::Z;
        yaws.push(f.x.atan2(f.z));
    });
    let mut turned = 0.0;
    for w in yaws[yaws.len() - 181..].windows(2) {
        let mut d = w[1] - w[0];
        d -= (d / std::f32::consts::TAU).round() * std::f32::consts::TAU;
        turned += d;
    }
    println!(
        "HELI turn, the assist's (A held): {:.1} degrees a second",
        turned.to_degrees() / 3.0
    );
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 8.0, |_| {});
    // full pedal, the assist off (its lever where the assist left it, the cyclic in the middle), 3 s
    g.settings.set_for_test(settings::K::HeliAssist, 0.0);
    let lever = heli_state_lever(&g, slot);
    if let Some(h) = g.vehs[slot].built.heli.as_mut() {
        h.pilot.lever = lever;
    }
    let mut yaws = Vec::new();
    hold(&mut g, 0, 0.0, -1.0, [0.0, 0.0], 3.0, |g| {
        let (_, _, r, _) = heli_state(g, slot);
        let f = r * Vec3::Z;
        yaws.push(f.x.atan2(f.z));
    });
    g.settings.set_for_test(settings::K::HeliAssist, 1.0);
    let mut turned = 0.0;
    for w in yaws[yaws.len() - 61..].windows(2) {
        let mut d = w[1] - w[0];
        d -= (d / std::f32::consts::TAU).round() * std::f32::consts::TAU;
        turned += d;
    }
    println!(
        "HELI turn, full pedal (the assist off): {:.1} degrees a second over its third second",
        turned.to_degrees()
    );
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 12.0, |_| {});
}

/// HELI: its top speed (D-134), in a world of its own facing down the floor's length: the mouse all
/// the way forward 60 s, the assist holding its height, at its own most tilt and at 30 degrees
/// (`ask_tilt`, a measure's: what its engine gives); then stopped, landed, left, run down.
#[test]
#[ignore]
fn heli_speed() {
    let tilts: Vec<Option<f32>> = std::env::var("HELI_TILTS")
        .map(|v| {
            v.split(',')
                .filter_map(|t| t.parse().ok())
                .map(Some)
                .collect()
        })
        .unwrap_or(vec![None]);
    for tilt in tilts {
        let (mut g, slot) = heli_floor();
        spin_up(&mut g, slot, 60.0);
        hold(&mut g, 0, 1.0, 0.0, [0.0, 0.0], 8.0, |_| {});
        hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 6.0, |_| {});
        if let Some(h) = g.vehs[slot].built.heli.as_mut() {
            h.pilot.ask_tilt = tilt;
        }
        let mut fastest: f32 = 0.0;
        let mut last = Vec::new();
        let y0 = heli_state(&g, slot).0.y;
        hold(&mut g, 0, 0.0, 0.0, [0.0, 1.0], 50.0, |g| {
            let (_, v, _, _) = heli_state(g, slot);
            let s = v.with_y(0.0).length();
            fastest = fastest.max(s);
            last.push(s);
        });
        let (p, _, r, o) = heli_state(&g, slot);
        println!(
            "HELI top speed, the mouse all the way forward 50 s ({}): {:.1} km/h at most, {:.1} km/h over the last 5 s, nose down {:.1} degrees, its rotor at {:.0} rpm taking {:.1} kW, height {:.1} m (from {y0:.1})",
            match tilt {
                None => "the assist's own 15 degrees".to_string(),
                Some(t) => format!("asking {t:.0} degrees"),
            },
            fastest * 3.6,
            last[last.len() - 300..].iter().sum::<f32>() / 300.0 * 3.6,
            (-(r * Vec3::Z).y).asin().to_degrees(),
            rpm(&g, slot),
            o.power / 1000.0,
            p.y
        );
        if tilt.is_some() {
            continue;
        }
        // stop, land, get out, the rotor running down
        hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 25.0, |_| {});
        let mut t = 0.0;
        while t < 60.0 && heli_state(&g, slot).3.clearance.is_none_or(|c| c > 0.08) {
            hold(&mut g, 0, -1.0, 0.0, [0.0, 0.0], DT, |_| {});
            t += DT;
        }
        let (_, v, _, _) = heli_state(&g, slot);
        println!(
            "HELI landing: S held, down {t:.1} s later, touching at {:.2} m/s",
            -v.y
        );
        hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 3.0, |_| {});
        let before = rpm(&g, slot);
        g.exit_vehicle(0);
        let mut t = 0.0;
        let (mut half, mut slow) = (None, None);
        while t < 120.0 && rpm(&g, slot).abs() > 0.5 {
            hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], DT, |_| {});
            t += DT;
            if half.is_none() && rpm(&g, slot) < 200.0 {
                half = Some(t);
            }
            if slow.is_none() && rpm(&g, slot) < 160.0 {
                slow = Some(t);
            }
        }
        println!(
            "HELI run down: out at {before:.0} rpm, its engine off; at half its speed {:.1} s later, its brake on from 160 rpm at {:.1} s, still at {t:.1} s",
            half.unwrap_or(f32::NAN),
            slow.unwrap_or(f32::NAN)
        );
    }
}

/// The collective lever where the assist has it now.
fn heli_state_lever(g: &Game, slot: usize) -> f32 {
    heli_state(g, slot).3.controls.collective
}

/// HELI: its hover ceiling (D-134): W held through the assist from the floor until its climb has
/// stopped (under 0.1 m/s over 10 s), the air thinning and its engine's power with it.
#[test]
#[ignore]
fn heli_ceiling() {
    let (mut g, slot) = heli_floor();
    spin_up(&mut g, slot, 60.0);
    let mut t = 0.0;
    let mut ys: Vec<f32> = Vec::new();
    let mut marks = vec![500.0, 1000.0, 1500.0, 2000.0, 2500.0, 3000.0];
    while t < 3000.0 {
        hold(&mut g, 0, 1.0, 0.0, [0.0, 0.0], 1.0, |_| {});
        t += 1.0;
        let (p, v, _, o) = heli_state(&g, slot);
        ys.push(p.y);
        if marks.first().is_some_and(|m| p.y >= *m) {
            marks.remove(0);
            println!(
                "HELI ceiling: at {:.0} m after {t:.0} s, climbing {:.2} m/s, its rotor at {:.0} rpm, its engine's most {:.1} kW",
                p.y,
                v.y,
                o.omega * 60.0 / std::f32::consts::TAU,
                o.engine_most / 1000.0
            );
        }
        if ys.len() > 10 && ys[ys.len() - 1] - ys[ys.len() - 11] < 1.0 {
            println!(
                "HELI ceiling: the climb stopped at {:.0} m, {t:.0} s after W, its rotor at {:.0} rpm, the air {:.3} kg/m³",
                p.y,
                o.omega * 60.0 / std::f32::consts::TAU,
                gmat::heli::density(p.y)
            );
            break;
        }
    }
}

#[test]
#[ignore]
fn heli_land_probe() {
    let (mut g, slot) = heli_floor();
    spin_up(&mut g, slot, 60.0);
    hold(&mut g, 0, 1.0, 0.0, [0.0, 0.0], 3.0, |_| {});
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 5.0, |_| {});
    for i in 0..30 {
        hold(&mut g, 0, -1.0, 0.0, [0.0, 0.0], 0.5, |_| {});
        let (p, v, r, o) = heli_state(&g, slot);
        println!(
            "LAND {:.1} y {:.2} vy {:.2} clear {:?} hub {:?} lever {:.2} up {:.3} run {}",
            i as f32 * 0.5,
            p.y,
            v.y,
            o.clearance,
            o.hub_height,
            o.controls.collective,
            (r * Vec3::Y).y,
            g.vehs[slot].ign.code()
        );
    }
    g.exit_vehicle(0);
    for i in 0..20 {
        hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 2.0, |_| {});
        let (p, _, _, o) = heli_state(&g, slot);
        let m = g.vehs[slot].built.panels[g.vehs[slot].built.heli.as_ref().unwrap().rotor]
            .powered
            .as_ref()
            .and_then(|m| m.spinning());
        println!(
            "OUT {} rpm {:.0} run {} driver {:?} parked {} motor {:?} y {:.2} engine {} brake {}",
            i * 2,
            o.omega * 60.0 / std::f32::consts::TAU,
            g.vehs[slot].ign.code(),
            g.vehs[slot].driver,
            g.vehs[slot].ign.parked,
            m,
            p.y,
            o.controls.engine,
            o.controls.brake
        );
    }
}

/// The blades' state and the rotor's speed (rpm), and whether its rotor is on its mast.
fn rotor_now(g: &Game, slot: usize) -> ([bool; 2], f32, bool) {
    let h = g.vehs[slot].built.heli.as_ref().unwrap();
    (h.blades, rpm(g, slot), g.rotor_on(slot))
}

/// What a zombie is now: alive, its parts cut, gibbed.
fn zombie_now(g: &Game, z: usize) -> String {
    let zb = &g.zombies[z];
    let cut: Vec<&str> = (0..h::PART_COUNT)
        .filter(|&i| zb.body.spec.parts[i].cut)
        .map(|i| h::PARTS[i].name)
        .collect();
    format!(
        "{}{}{}",
        if g.zombie_alive(z) { "alive" } else { "dead" },
        if zb.gibbed { ", taken apart" } else { "" },
        if cut.is_empty() {
            String::new()
        } else {
            format!(", lost {}", cut.join(" "))
        }
    )
}

/// HELI strike: what its blades do (D-134). A zombie stood on a block beside it, its rotor at its
/// speed on the ground, its head, its chest or its belly at the disc's height, at 2.5 m and at 4 m
/// from the mast (the blade's mass there the rotor's inertia over the radius squared); a sedan
/// dropped on a block beside it, its roof in the disc; and the machine hovering, slid sideways into
/// a wall.
#[test]
#[ignore]
fn heli_strikes() {
    let disc = 2.57;
    for (what, top, r) in [
        ("head", disc - 1.62, 3.0),
        ("chest", disc - 1.32, 3.0),
        ("belly", disc - 1.0, 3.0),
        ("head", disc - 1.62, 4.0),
        ("chest", disc - 1.32, 4.0),
        ("chest", disc - 1.32, 2.4),
    ] {
        let (mut g, slot) = heli_floor();
        spin_up(&mut g, slot, 60.0);
        hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 1.0, |_| {});
        // the mast at its frame's z -0.5; the block to its left (+x), clear of the skid
        let at = FLOOR_AT + Vec3::new(r, 0.0, -0.5);
        let half = Vec3::new(0.5, top / 2.0, 0.6);
        block(&mut g, at + Vec3::Y * top / 2.0, half);
        g.spawn_zombie_of(0, at + Vec3::Y * (top + 0.02), std::f32::consts::FRAC_PI_2)
            .unwrap();
        let z = g.zombies.len() - 1;
        let before = rotor_now(&g, slot);
        let mut low = f32::MAX;
        hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 3.0, |g| {
            low = low.min(rpm(g, slot))
        });
        let after = rotor_now(&g, slot);
        println!(
            "HELI strike, a zombie's {what} at the disc, {r:.1} m from the mast (the blade's {:.0} m/s, its mass there {:.1} kg): the zombie {}; the rotor from {:.0} rpm to {low:.0} at least, blades {:?}{}",
            r * 400.0 * std::f32::consts::TAU / 60.0,
            {
                let v = &g.vehs[slot];
                gmat::heli::rotor_inertia(&v.file, v.built.heli.as_ref().unwrap()) / (r * r)
            },
            zombie_now(&g, z),
            before.1,
            after.0,
            if after.2 { "" } else { ", its rotor off" }
        );
    }
    // a sedan's roof in the disc: a block 1.2 m high to its left, the sedan dropped on it
    {
        let (mut g, slot) = heli_floor();
        spin_up(&mut g, slot, 60.0);
        let at = FLOOR_AT + Vec3::new(3.7, 0.0, -0.5);
        block(&mut g, at + Vec3::Y * 0.6, Vec3::new(1.1, 0.6, 2.6));
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
        tune(&mut file);
        let group = g.vehs.len() as u32 + 1;
        let car = g
            .spawn_vehicle("sedan", file, group, at + Vec3::Y * 1.2, 0.0, false, None)
            .unwrap();
        let roof = g.vehs[car]
            .built
            .panels
            .iter()
            .find(|p| p.id == "roof")
            .and_then(|p| pose(&g.world, p.body))
            .map_or(f32::NAN, |p| p.0.y);
        let mut low = f32::MAX;
        hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 3.0, |g| {
            low = low.min(rpm(g, slot))
        });
        let torn: Vec<String> = g.vehs[car]
            .built
            .panels
            .iter()
            .filter(|p| p.weld.is_none())
            .map(|p| p.id.clone())
            .collect();
        let after = rotor_now(&g, slot);
        println!(
            "HELI strike, a sedan's roof in the disc (its middle {roof:.2} m up, the disc {:.2}): torn off it {:?}; the rotor down to {low:.0} rpm, blades {:?}{}",
            heli_state(&g, slot).0.y + 1.95,
            torn,
            after.0,
            if after.2 { "" } else { ", its rotor off" }
        );
    }
    // a wall: hovering 3 m up, slid to its left (+x) into a wall 12 m high
    {
        let (mut g, slot) = heli_floor();
        let face = FLOOR_AT.x + 12.0;
        block(
            &mut g,
            Vec3::new(face + 0.25, 6.0, FLOOR_AT.z),
            Vec3::new(0.25, 6.0, 12.0),
        );
        spin_up(&mut g, slot, 60.0);
        hold(&mut g, 0, 1.0, 0.0, [0.0, 0.0], 0.8, |_| {});
        hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 6.0, |_| {});
        let (p0, _, _, o0) = heli_state(&g, slot);
        let mut struck: Option<(f32, f32, f32, f32)> = None;
        let mut t = 0.0;
        let mut fell: Option<f32> = None;
        hold(&mut g, 0, 0.0, 0.0, [-0.35, 0.0], 12.0, |g| {
            t += DT;
            let (p, v, _, o) = heli_state(g, slot);
            if struck.is_none() && !g.rotor_on(slot) {
                struck = Some((t, face - p.x, p.y, v.with_y(0.0).length()));
            }
            if struck.is_some() && fell.is_none() && p.y < 1.0 && v.y.abs() < 0.2 {
                fell = Some(t);
            }
            let _ = o;
        });
        let (p, _, r, _) = heli_state(&g, slot);
        let blades = rotor_now(&g, slot).0;
        let driver = g.vehs[slot].driver.is_some();
        println!(
            "HELI strike, a wall: hovering with its skids {:.2} m up ({:.1} m over the ground at its middle), slid toward a wall {:.1} m off its middle at first; {}; down on the ground {}; lies tipped {:.0} degrees, its pilot {}, blades {:?}",
            o0.clearance.unwrap_or(f32::NAN),
            p0.y,
            face - p0.x,
            match struck {
                Some((t, gap, y, v)) => format!(
                    "its rotor off its mast {t:.2} s on, its middle {gap:.2} m from the wall's face and {y:.2} m up, sliding at {v:.2} m/s"
                ),
                None => "its rotor never struck".into(),
            },
            fell.map_or("never".to_string(), |f| format!(
                "{:.2} s after",
                f - struck.map_or(0.0, |s| s.0)
            )),
            (r * Vec3::Y).y.clamp(-1.0, 1.0).acos().to_degrees(),
            if driver { "still in it" } else { "out of it" },
            blades
        );
        let _ = p;
    }
}

/// STEP (D-134's addition): the step's time with the helicopter flown, as play's `step_time`
/// measures the town's (seed 1987, its horde, one player, 1,200 steps, wall clock and the process's
/// CPU): `HELI_STEP=hover` its pilot hovering it 3 m over its pad; `fast` flying it at the
/// assist's most tilt 89 m over the town (over its tallest building), turning gently.
#[test]
#[ignore]
fn heli_step_time() {
    let how = std::env::var("HELI_STEP").unwrap_or("hover".into());
    let (mut g, slot) = heli_town();
    g.enter_vehicle(0, slot).unwrap();
    spin_up(&mut g, slot, 60.0);
    let (f, s, stick) = if how == "fast" {
        // (up over the town's tallest building, 79 m, before it goes)
        hold(&mut g, 0, 1.0, 0.0, [0.0, 0.0], 22.0, |_| {});
        hold(&mut g, 0, 0.0, -0.25, [0.0, 1.0], 12.0, |_| {});
        (0.0, -0.25, [0.0, 1.0])
    } else {
        hold(&mut g, 0, 1.0, 0.0, [0.0, 0.0], 0.8, |_| {});
        hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 8.0, |_| {});
        (0.0, 0.0, [0.0, 0.0])
    };
    let cpu = || {
        std::fs::read_to_string("/proc/self/stat").map_or((0.0, 0.0), |s| {
            let f: Vec<&str> = s
                .rsplit(')')
                .next()
                .unwrap_or("")
                .split_whitespace()
                .collect();
            let tick = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            (tick(11) * 10.0, tick(12) * 10.0)
        })
    };
    let (t0, c0) = (std::time::Instant::now(), cpu());
    let mut fastest: f32 = 0.0;
    hold(&mut g, 0, f, s, stick, 1200.0 * DT, |g| {
        fastest = fastest.max(heli_state(g, slot).1.length());
    });
    let ms = t0.elapsed().as_secs_f64() * 1000.0 / 1200.0;
    let c1 = cpu();
    let (p, _, _, _) = heli_state(&g, slot);
    eprintln!(
        "STEP heli {how}: {ms:.2} ms a step ({:.2} ms of CPU in the process, {:.2} in the kernel), {} bodies; the helicopter at ({:.0}, {:.0}, {:.0}), {:.0} km/h at most, its rotor on {}",
        (c1.0 - c0.0) / 1200.0,
        (c1.1 - c0.1) / 1200.0,
        g.world.body_count(),
        p.x,
        p.y,
        p.z,
        fastest * 3.6,
        g.rotor_on(slot)
    );
}

#[test]
fn the_helicopter_waits_on_its_pad_and_comes_home() {
    // (D-134) at its pad north of the town, upright on its skids, parked and off, its rotor still;
    // flown 20 m off and left, a fresh one at home within a minute and a half
    let (mut g, slot) = heli_town();
    for _ in 0..120 {
        g.step();
    }
    let (p, v, r, o) = heli_state(&g, slot);
    let pad = Vec3::new(crate::heli::PAD[0], 0.0, crate::heli::PAD[1]);
    let off = p.with_y(0.0).distance(pad);
    let up = (r * Vec3::Y).y;
    println!(
        "HOME: {off:.3} m from the pad's middle, up {up:.4}, moving {:.3} m/s, its rotor at {:.1} rpm, run {}",
        v.length(),
        o.omega * 60.0 / std::f32::consts::TAU,
        g.vehs[slot].ign.code()
    );
    assert!(
        off < 0.3 && up > 0.999 && v.length() < 0.05,
        "standing on its pad"
    );
    assert!(
        g.vehs[slot].ign.code() == 0 && o.omega.abs() < 0.1,
        "off, its rotor still"
    );
    assert!(g.vehs[slot].ign.parked, "parked");
    // (the last home but the trash trucks' bays, D-143, and the lowrider's, D-141, after it, and the
    // stretch limo's, D-155)
    assert!(
        // (but the works yard's machines', D-142, and the junk yard's tow trucks and second monster
        // truck, D-147)
        g.city
            .homes
            .iter()
            .rev()
            .find(|h| {
                !matches!(
                    h.kind,
                    city::HomeKind::Lowrider
                        | city::HomeKind::Trash
                        | city::HomeKind::Works
                        | city::HomeKind::Limo
                        | city::HomeKind::Tow
                        | city::HomeKind::Yard
                        | city::HomeKind::Roadster
                )
            })
            .is_some_and(|h| h.kind == city::HomeKind::Heli),
        "the last home but the lowrider's"
    );
    // flown off
    g.enter_vehicle(0, slot).unwrap();
    spin_up(&mut g, slot, 60.0);
    hold(&mut g, 0, 1.0, 0.0, [0.0, 0.0], 2.0, |_| {});
    hold(&mut g, 0, 0.0, 0.0, [0.0, 1.0], 4.0, |_| {});
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 10.0, |_| {});
    let mut t = 0.0;
    while t < 30.0 && heli_state(&g, slot).3.clearance.is_none_or(|c| c > 0.08) {
        hold(&mut g, 0, -1.0, 0.0, [0.0, 0.0], DT, |_| {});
        t += DT;
    }
    let away = heli_state(&g, slot).0.with_y(0.0).distance(pad);
    g.exit_vehicle(0);
    let mut back = None;
    for i in 0..(100.0 / DT) as usize {
        g.step();
        if g.vehs
            .iter()
            .filter(|v| v.model == crate::heli::MODEL)
            .count()
            == 2
        {
            back = Some(i as f32 * DT);
            break;
        }
    }
    let fresh = g
        .vehs
        .iter()
        .rposition(|v| v.model == crate::heli::MODEL)
        .unwrap();
    let at = heli_state(&g, fresh).0.with_y(0.0).distance(pad);
    println!(
        "HOME: landed {away:.1} m off, a fresh one {back:?} s after it was left, {at:.3} m from the pad"
    );
    assert!(away > 10.0, "flown off");
    assert!(back.is_some() && at < 0.3, "a fresh one at home");
}

#[test]
fn the_helicopter_takes_off_hovers_turns_and_lands() {
    // (D-134) its engine started as the pilot sits; its rotor up to speed in under 20 s; W lifts it
    // and climbs; nothing pressed it holds its height; A turns it; S lands it on its skids; out, its
    // engine stops and its rotor runs down and stops
    let (mut g, slot) = heli_floor();
    let up = spin_up(&mut g, slot, 30.0);
    hold(&mut g, 0, 1.0, 0.0, [0.0, 0.0], 3.0, |_| {});
    let (p, v, _, _) = heli_state(&g, slot);
    println!(
        "FLY: up to speed in {up:.1} s; W 3 s: {:.2} m up, climbing {:.2} m/s",
        p.y, v.y
    );
    assert!(up < 20.0, "spun up");
    assert!(p.y > 5.0 && v.y > 2.0, "climbs");
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 4.0, |_| {});
    let y0 = heli_state(&g, slot).0.y;
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 6.0, |g| {
        let y = heli_state(g, slot).0.y;
        lo = lo.min(y);
        hi = hi.max(y);
    });
    println!("FLY: hovering 6 s from {y0:.2} m: {lo:.2} to {hi:.2}");
    assert!(hi - lo < 1.0, "holds its height");
    let yaw = |g: &Game| {
        let f = heli_state(g, slot).2 * Vec3::Z;
        f.x.atan2(f.z)
    };
    let a = yaw(&g);
    hold(&mut g, 0, 0.0, -1.0, [0.0, 0.0], 2.0, |_| {});
    let mut turned = yaw(&g) - a;
    turned -= (turned / std::f32::consts::TAU).round() * std::f32::consts::TAU;
    println!("FLY: A 2 s: turned {:.1} degrees", turned.to_degrees());
    assert!(turned.to_degrees() > 45.0, "turns left");
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 3.0, |_| {});
    let mut t = 0.0;
    let mut touch = 0.0;
    while t < 30.0 && heli_state(&g, slot).3.clearance.is_none_or(|c| c > 0.05) {
        hold(&mut g, 0, -1.0, 0.0, [0.0, 0.0], DT, |g| {
            touch = -heli_state(g, slot).1.y
        });
        t += DT;
    }
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 2.0, |_| {});
    let (_, v, r, _) = heli_state(&g, slot);
    println!(
        "FLY: S: down in {t:.1} s at {touch:.2} m/s; standing up {:.4}",
        (r * Vec3::Y).y
    );
    assert!(t < 30.0 && touch < 1.5, "a soft landing");
    assert!((r * Vec3::Y).y > 0.99 && v.length() < 0.1, "on its skids");
    g.exit_vehicle(0);
    let mut stopped = None;
    for i in 0..(60.0 / DT) as usize {
        g.step();
        if rpm(&g, slot).abs() < 0.5 {
            stopped = Some(i as f32 * DT);
            break;
        }
    }
    println!(
        "FLY: out, its engine {}, its rotor still {stopped:?} s after",
        g.vehs[slot].ign.code()
    );
    assert_eq!(g.vehs[slot].ign.code(), 0, "its engine off");
    assert!(stopped.is_some(), "its rotor stops");
}

#[test]
fn the_rotor_chops_a_zombie_and_breaks_on_a_wall() {
    // (D-134) at its speed on the ground, a zombie's head in the disc 3 m out comes off and the
    // blades hold; hovering, slid into a wall, a blade breaks at the wall, the rotor comes off and
    // the machine falls
    let (mut g, slot) = heli_floor();
    spin_up(&mut g, slot, 60.0);
    let at = FLOOR_AT + Vec3::new(3.0, 0.0, -0.5);
    let top = 2.57 - 1.62;
    block(
        &mut g,
        at + Vec3::Y * top / 2.0,
        Vec3::new(0.5, top / 2.0, 0.6),
    );
    g.spawn_zombie_of(0, at + Vec3::Y * (top + 0.02), std::f32::consts::FRAC_PI_2)
        .unwrap();
    let z = g.zombies.len() - 1;
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 3.0, |_| {});
    let lost = zombie_now(&g, z);
    let (blades, r, on) = rotor_now(&g, slot);
    println!("CHOP: the zombie {lost}; blades {blades:?}, the rotor at {r:.0} rpm, on {on}");
    assert!(g.zombies[z].body.spec.parts[h::HEAD].cut, "its head off");
    assert!(blades == [true, true] && on, "the blades hold");
    // the wall
    let (mut g, slot) = heli_floor();
    let face = FLOOR_AT.x + 12.0;
    block(
        &mut g,
        Vec3::new(face + 0.25, 6.0, FLOOR_AT.z),
        Vec3::new(0.25, 6.0, 12.0),
    );
    spin_up(&mut g, slot, 60.0);
    hold(&mut g, 0, 1.0, 0.0, [0.0, 0.0], 0.8, |_| {});
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 6.0, |_| {});
    let y0 = heli_state(&g, slot).0.y;
    let mut gap = None;
    hold(&mut g, 0, 0.0, 0.0, [-0.35, 0.0], 12.0, |g| {
        if gap.is_none() && !g.rotor_on(slot) {
            gap = Some(face - heli_state(g, slot).0.x);
        }
    });
    let (p, _, _, o) = heli_state(&g, slot);
    let blades = rotor_now(&g, slot).0;
    println!(
        "WALL: from {y0:.2} m up, its rotor off {gap:?} m from the wall's face, blades {blades:?}; now {:.2} m up, thrust {:.0} N",
        p.y, o.thrust
    );
    assert!(
        gap.is_some_and(|d| (d - 4.25).abs() < 0.4),
        "struck at the disc's edge"
    );
    assert!(blades.contains(&false), "a blade broke");
    assert!(p.y < 1.5 && o.thrust == 0.0, "fell, no lift");
    assert!(g.wrecked(slot), "a wreck without its rotor");
}

/// (a probe for the pictures' scripts: `HELI_LEGS` as `PLAY_HELI_DEMO`'s legs, flown from the pad
/// by its pilot's keys; where it ends, against the pad)
#[test]
#[ignore]
fn heli_legs_probe() {
    let legs = std::env::var("HELI_LEGS").unwrap_or_default();
    let (mut g, slot) = heli_town();
    g.enter_vehicle(0, slot).unwrap();
    let mut t = 0.0;
    for leg in legs.split(';') {
        let f: Vec<f32> = leg
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        let [secs, kf, ks, x, y] = f[..] else {
            continue;
        };
        hold(&mut g, 0, kf, ks, [x, y], secs, |_| {});
        t += secs;
        let (p, v, _, o) = heli_state(&g, slot);
        println!(
            "LEGS {t:5.1} s: ({:.1}, {:.1}, {:.1}) {:.1} m/s, clear {:?}, rotor on {}",
            p.x,
            p.y,
            p.z,
            v.length(),
            o.clearance,
            g.rotor_on(slot)
        );
    }
    let p = heli_state(&g, slot).0;
    println!(
        "LEGS end {:.1} m from the pad's middle",
        p.with_y(0.0)
            .distance(Vec3::new(crate::heli::PAD[0], 0.0, crate::heli::PAD[1]))
    );
}

#[test]
#[ignore]
fn heli_streets_probe() {
    let c = city::generate(1987);
    println!("STREETS {:?} half {}", c.streets, c.half);
    // the drawn ground's slot along x at z 180, every 2 m from -60 to 120
    let mut row = String::new();
    for i in 0..90 {
        let x = -60.0 + i as f32 * 2.0;
        let mut slot = '.';
        for p in &c.parts {
            if let city::Part::Box { b, s, .. } = p {
                if x >= b[0] && x <= b[3] && 180.0 >= b[2] && 180.0 <= b[5] && b[4] < 0.3 {
                    slot = s.chars().next().unwrap_or('?');
                }
            }
        }
        row.push(slot);
    }
    println!("ROW z=180 x from -60 by 2: {row}");
}

/// The town with two players joined and the first step taken; the helicopter made afresh on
/// helipad `pad` (`city::Helipad`, at its heading), or left on its own; player 0 at its controls,
/// its engine running, and player 1 in its passenger seat by E (D-138).
fn heli_two(pad: Option<usize>) -> (Game, usize) {
    use crate::seats::{
        Car,
        tests::{press_e, put},
    };
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    for _ in 0..2 {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
    }
    g.step();
    let mut slot = g
        .vehs
        .iter()
        .position(|v| v.model == crate::heli::MODEL)
        .expect("a helicopter");
    if let Some(i) = pad {
        let p = g.city.helipads[i];
        let floor = g.floor_at(p.at[0], p.at[2], p.at[1] + 1.5);
        let group = g.vehs[slot].group;
        g.despawn_vehicle(slot);
        let mut file =
            vehicle::load(&repo_root().join(vehicle::model_path(crate::heli::MODEL))).unwrap();
        tune(&mut file);
        slot = g
            .spawn_vehicle(
                crate::heli::MODEL,
                file,
                group,
                Vec3::new(p.at[0], floor, p.at[2]),
                p.heading,
                false,
                crate::fastcars::paint_of(crate::heli::MODEL),
            )
            .unwrap();
    }
    for _ in 0..60 {
        g.step();
    }
    g.enter_running(0, slot).expect("in it");
    let car = Car::Jolt(slot);
    let (seat, rot) = g.passenger_seat(car).expect("a passenger seat");
    put(&mut g, 1, seat + rot * Vec3::new(-1.2, 0.0, 0.0));
    for _ in 0..30 {
        g.step();
    }
    let door = g.door_at(car, Some(0));
    g.look_at(1, door);
    // (its door opened by E, E again seats you, D-172)
    crate::seats::tests::in_by_e(&mut g, 1);
    assert_eq!(
        g.riding(1),
        Some(car),
        "E by its right door seats a passenger"
    );
    (g, slot)
}

/// The helicopter's searchlight as the page is told it: `search` in its vehicle's record.
fn searchlight(g: &Game, slot: usize) -> bool {
    g.vehicles_json(false)[slot]["search"].as_bool() == Some(true)
}

#[test]
fn the_searchlight_turns_on_and_off_with_l() {
    // (D-138) off as you sit; L on, L off; on, and out: off (the police car's lights' rule)
    let (mut g, slot) = heli_town();
    g.enter_vehicle(0, slot).unwrap();
    g.step();
    let sat = searchlight(&g, slot);
    let mut press = |g: &mut Game| {
        g.players[0].input.siren += 1;
        g.step();
        searchlight(g, slot)
    };
    let on = press(&mut g);
    let off = press(&mut g);
    let again = press(&mut g);
    g.exit_vehicle(0);
    g.step();
    let out = searchlight(&g, slot);
    println!("SEARCH: as you sit {sat}, L {on}, L {off}, L {again}, out {out}");
    assert!(!sat && on && !off && again && !out);
}

#[test]
fn a_passenger_flies_in_the_helicopter() {
    // (D-138: "helicopter should allow one passenger") E by its right door with someone at its
    // controls seats you (D-82's shotgun seat, its `seat_r`); you go up with it, its rotor never
    // strikes you, and out by E on your side; the pilot alone works it
    use crate::seats::tests::press_e;
    let (mut g, slot) = heli_two(None);
    let car = crate::seats::Car::Jolt(slot);
    let mut up = 0.0f32;
    while up < 60.0 && heli_state(&g, slot).3.omega * 60.0 / std::f32::consts::TAU < 399.0 {
        g.step();
        up += DT;
    }
    let y0 = heli_state(&g, slot).0.y;
    let mut most = 0.0f32;
    // (the passenger's keys do nothing: W held by them alone)
    g.players[1].input.f = 1.0;
    for _ in 0..60 {
        g.step();
    }
    let still = heli_state(&g, slot).0.y - y0;
    g.players[1].input.f = 0.0;
    hold(&mut g, 0, 1.0, 0.0, [0.0, 0.0], 3.0, |g| {
        let (seat, _) = g.passenger_seat(car).unwrap();
        let (body, _) = g.rider_seat(1).unwrap();
        most = most.max(seat.distance(body));
    });
    let climbed = heli_state(&g, slot).0.y - y0;
    let hurt = g.injured(1);
    let mut t = 0.0;
    while t < 30.0 && heli_state(&g, slot).3.clearance.is_none_or(|c| c > 0.05) {
        hold(&mut g, 0, -1.0, 0.0, [0.0, 0.0], DT, |_| {});
        t += DT;
    }
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 1.0, |_| {});
    let (p, r) = g.car_pose(car).unwrap();
    g.players[1].input.look[0] = -1.0;
    press_e(&mut g, 1);
    let feet = g.players[1]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map_or(Vec3::NAN, |c| Vec3::from(c.position()));
    let side = (r.inverse() * (feet - p)).x;
    println!(
        "PASSENGER: up to speed in {up:.1} s; the passenger's W alone moved it {still:.2} m; the pilot's W 3 s climbed {climbed:.2} m with the seat body at most {most:.3} m from its place; struck {hurt}; down in {t:.1} s; out {} at {side:.2} m across (its left +)",
        g.players[1].mode == Mode::Walk
    );
    assert!(still.abs() < 0.1, "the passenger does not fly it");
    assert!(
        climbed > 4.0 && most < 0.05,
        "the passenger goes up with it"
    );
    assert!(!hurt, "its own rotor never strikes its passenger");
    assert!(
        g.players[1].mode == Mode::Walk && side < -1.0,
        "out on the right"
    );
}

#[test]
fn only_the_hospital_pad_heals_its_pilot_and_passenger() {
    // (D-138: "it should heal people who land"; then "landing only on hospital pad is healing, not
    // others") on the hospital's roof the pilot shot in the arm and the passenger bitten are
    // healed; on the helicopter's own pad and the corner building's roof, nobody; on open ground,
    // nobody
    let (mut g, _) = heli_two(None);
    let pads = g.city.helipads.clone();
    assert_eq!(pads.len(), 3, "three pads");
    assert_eq!(
        pads.iter()
            .filter(|p| p.heals)
            .map(|p| p.name)
            .collect::<Vec<_>>(),
        ["on the hospital's roof"],
        "the hospital's alone heals"
    );
    drop(g);
    for (i, pad) in pads.iter().enumerate() {
        let (mut g, slot) = heli_two(Some(i));
        let (p, r) = g.car_pose(crate::seats::Car::Jolt(slot)).unwrap();
        let floor = g.floor_at(pad.at[0], pad.at[2], pad.at[1] + 1.5);
        let landed = g.landed_on(slot) == Some(i);
        g.injure(0, Cause::Gun, false);
        g.injure(1, Cause::Creature, true);
        let hurt = (g.injured(0), g.injured(1));
        let mut healed = None;
        for t in 0..60 {
            g.step();
            if healed.is_none() && !g.injured(0) && !g.injured(1) {
                healed = Some(t);
            }
        }
        println!(
            "PAD {} at ({:.1}, {floor:.2}, {:.1}): the helicopter {:.2} m over its floor, {:.2} m from its middle, upright {:.4}, landed on it {landed}; injured {hurt:?}, both healed {healed:?} ticks on",
            pad.name,
            pad.at[0],
            pad.at[2],
            p.y - floor,
            p.with_y(0.0).distance(Vec3::new(pad.at[0], 0.0, pad.at[2])),
            (r * Vec3::Y).y
        );
        assert!(landed && hurt.0 && hurt.1, "down on {}", pad.name);
        assert_eq!(healed.is_some(), pad.heals, "healed {}", pad.name);
    }
    // on open ground, a long way from any pad
    let (mut g, slot) = heli_floor();
    let _ = slot;
    g.injure(0, Cause::Gun, false);
    for _ in 0..60 {
        g.step();
    }
    println!("PAD none: still injured {}", g.injured(0));
    assert!(g.injured(0), "no pad, no healing");
}

/// Taken off from helipad `pad`, its pilot shot and its passenger bitten in the air, hovered 1 s
/// and landed back on it by S (at most 9 s, the injury's 10 s running out at its end): (ticks of the hover still injured, its skids' most
/// clearance in it, seconds to its skids, seconds to both healed, both alive).
fn land_hurt(pad: usize) -> (usize, f32, Option<f32>, Option<f32>, [bool; 2]) {
    let (mut g, slot) = heli_two(Some(pad));
    let mut t = 0.0;
    while t < 60.0 && rpm(&g, slot) < 399.0 {
        g.step();
        t += DT;
    }
    hold(&mut g, 0, 1.0, 0.0, [0.0, 0.0], 1.0, |_| {});
    g.injure(0, Cause::Gun, false);
    g.injure(1, Cause::Creature, true);
    let mut aloft = 0usize;
    let mut top = 0.0f32;
    hold(&mut g, 0, 0.0, 0.0, [0.0, 0.0], 1.0, |g| {
        top = top.max(heli_state(g, slot).3.clearance.unwrap_or(9.0));
        if g.injured(0) {
            aloft += 1;
        }
    });
    let mut down = None;
    let mut healed = None;
    let mut t = 0.0;
    while t < 9.0 && healed.is_none() {
        hold(&mut g, 0, -1.0, 0.0, [0.0, 0.0], DT, |_| {});
        t += DT;
        if down.is_none() && heli_state(&g, slot).3.clearance.is_some_and(|c| c < 0.05) {
            down = Some(t);
        }
        let alive = [0, 1].map(|k| !matches!(g.players[k].mode, Mode::Dead { .. }));
        // (healed, not dead: an injury ends either way)
        if !g.injured(0) && !g.injured(1) && alive == [true, true] {
            healed = Some(t);
        }
    }
    let alive = [0, 1].map(|k| !matches!(g.players[k].mode, Mode::Dead { .. }));
    (aloft, top, down, healed, alive)
}

#[test]
fn a_landing_on_the_hospital_roof_heals_and_on_its_own_pad_does_not() {
    // (D-138) taken off from the hospital's roof and injured in the air: not healed while it
    // hovers over it; landed back on it, healed, its passenger too. The same from its own pad
    // north of the town: landed, still injured
    let pads = city::generate_with(1987, 0.0, true).helipads;
    let hospital = pads
        .iter()
        .position(|p| p.heals)
        .expect("the hospital's pad");
    let own = pads
        .iter()
        .position(|p| p.name == "on the dealership's roof")
        .expect("its own pad");
    let (aloft, top, down, healed, alive) = land_hurt(hospital);
    println!(
        "LANDING on the hospital's roof: injured {top:.1} m over it, still injured {aloft}/60 ticks hovering; S: on its skids {down:?} s, both healed {healed:?} s; alive {alive:?}",
    );
    assert_eq!(aloft, 60, "not healed in the air");
    assert!(
        down.is_some() && healed.is_some() && alive == [true, true],
        "healed by landing on the hospital's roof"
    );
    let (aloft, top, down, healed, alive) = land_hurt(own);
    println!(
        "LANDING on its own pad: injured {top:.1} m over it, still injured {aloft}/60 ticks hovering; S: on its skids {down:?} s, both healed {healed:?}; alive {alive:?}",
    );
    assert!(
        down.is_some() && healed.is_none(),
        "landed on its own pad, not healed"
    );
}

#[test]
fn the_helipads_are_lit_from_the_ground() {
    // (D-138: "the pad should be lit from the ground") each pad: four floods low at its corners
    // aimed in and down at its middle, green lamps round its edge; a roof's floods reach no street
    let c = city::generate_with(1987, 0.0, true);
    assert_eq!(c.helipads.len(), 3);
    for pad in &c.helipads {
        let mid = Vec3::from(pad.at);
        let floods: Vec<&city::Light> = c
            .lights
            .iter()
            .filter(|l| {
                l.color == "#fff0d6"
                    && (l.x - mid.x).abs() < pad.half + 1.0
                    && (l.z - mid.z).abs() < pad.half + 1.0
                    && (l.y - mid.y).abs() < 1.0
            })
            .collect();
        let aimed = floods.iter().all(|l| {
            let d = Vec3::from(l.dir.unwrap_or([0.0; 3]));
            let to = (mid - Vec3::new(l.x, l.y, l.z)).normalize();
            d.dot(to) > 0.999 && d.y < 0.0
        });
        // (the page's reach of a light, `R: l.r * 1.15`, as the light map's)
        let reach = floods.iter().map(|l| l.r * 1.15).fold(0.0f32, f32::max);
        let edge = c
            .halos
            .iter()
            .map(|h| {
                h.p.chunks(3)
                    .filter(|p| {
                        (p[1] - mid.y).abs() < 1.0
                            && (((p[0] - mid.x).abs() - pad.half).abs() < 0.01
                                && (p[2] - mid.z).abs() <= pad.half + 0.01
                                || ((p[2] - mid.z).abs() - pad.half).abs() < 0.01
                                    && (p[0] - mid.x).abs() <= pad.half + 0.01)
                    })
                    .count()
            })
            .sum::<usize>();
        println!(
            "LIT {}: {} floods, aimed at its middle {aimed}, reaching {reach:.1} m from {:.2} m up; {edge} edge lamps",
            pad.name,
            floods.len(),
            mid.y
        );
        assert!(floods.len() == 4 && aimed && edge == 4 * (2.0 * pad.half / 3.0).ceil() as usize);
        if mid.y > 1.0 {
            assert!(reach < mid.y, "a roof's floods reach no street");
        }
    }
}
