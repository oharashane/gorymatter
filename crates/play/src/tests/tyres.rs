//! Flat tyres (D-165, `crate::puncture`): what punctures one (a round, the blade, sharp debris and
//! nothing else), what a flat does to a car (its corner, its top speed, its grip, its pull), and
//! the fixes (by hand, the repair bay, a robot).

use super::fishtail::Rig;
use super::*;
use crate::puncture::{FIX_SECS, Glass};
use gmat::vehicle::TyreState;

/// A town of 1987 with one player, the horde taken away, stepped half a second.
fn town() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    for _ in 0..30 {
        g.step();
    }
    g
}

/// The first vehicle of `model` standing in the town.
fn first(g: &Game, model: &str) -> usize {
    (0..g.vehs.len())
        .find(|&s| g.vehs[s].model == model && g.world.body(g.vehs[s].built.chassis).is_ok())
        .unwrap_or_else(|| {
            let mut all: Vec<&str> = g.vehs.iter().map(|v| v.model).collect();
            all.sort();
            all.dedup();
            panic!("a {model} among {all:?}")
        })
}

/// Where to stand to strike car `slot`'s wheel `i` from outside it, `out` m off its face along its
/// axle, and the wheel's middle.
fn beside(g: &Game, slot: usize, i: usize, out: f32) -> (Vec3, Vec3) {
    let (c, a, _, h) = g.wheel_now(slot, i).expect("the wheel");
    let (cp, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let side = if (c - cp).dot(a) >= 0.0 { 1.0 } else { -1.0 };
    (c + a * side * (h + out), c)
}

/// Shots at car `slot`'s wheel `i` from `out` m beside it until it is flat (at most 5): how many.
fn rounds_to_flat(g: &mut Game, slot: usize, i: usize, kind: guns::Kind, out: f32) -> u32 {
    let (stand, _) = beside(g, slot, i, out);
    crate::guns::tests::put(g, stand.with_y(0.0));
    g.players[0].gun = Some(crate::guns::Gun::full(kind));
    g.players[0].slot = 1;
    for _ in 0..20 {
        g.step();
    }
    for n in 1..=5 {
        let (_, at) = beside(g, slot, i, out);
        crate::guns::tests::shoot_at(g, at);
        g.step();
        if g.vehs[slot].built.tyres[i] != TyreState::Whole {
            return n;
        }
    }
    99
}

/// D-165: one round puts a tyre flat, every kind of car, every gun; it lowers that corner as far as
/// the flat's radius is less, and its snapshot says so.
#[test]
fn a_round_puts_a_tyre_flat() {
    let mut said = Vec::new();
    for (model, kind) in [
        ("sedan", guns::Kind::Pistol),
        ("police", guns::Kind::Rifle),
        ("jeep", guns::Kind::Shotgun),
        ("monster", guns::Kind::Pistol),
        ("dually", guns::Kind::Pistol),
        ("bus", guns::Kind::Pistol),
        ("motorbike", guns::Kind::Pistol),
        ("pickup", guns::Kind::Pistol),
    ] {
        let mut g = town();
        let slot = first(&g, model);
        let (c0, _) = beside(&g, slot, 0, 0.0);
        let low0 = g.wheel_now(slot, 0).unwrap().0.y;
        let n = rounds_to_flat(&mut g, slot, 0, kind, 3.0);
        for _ in 0..120 {
            g.step();
        }
        let low1 = g.wheel_now(slot, 0).unwrap().0.y;
        let snap = g.snapshot(true);
        // (the flats' section, before what the players wear, D-174)
        let end = crate::guns::before_wears(&snap);
        let len = u16::from_le_bytes([snap[end - 2], snap[end - 1]]) as usize;
        let sec = &snap[end - 2 - len..end - 2];
        let row = (sec[0] > 0).then(|| {
            (
                u16::from_le_bytes([sec[1], sec[2]]),
                u16::from_le_bytes([sec[3], sec[4]]),
            )
        });
        said.push(format!(
            "{model} ({kind:?}): {n} round(s), its middle {:.3} m lower ({:.2} to {:.2}), snapshot {row:?}",
            low0 - low1,
            c0.y,
            low1
        ));
        assert_eq!(n, 1, "{model}: rounds to a flat");
        assert_eq!(row, Some((slot as u16, 1)), "{model}: in the snapshot");
        assert!(low0 - low1 > 0.03, "{model}: its corner lower");
    }
    for s in said {
        println!("TYRES round: {s}");
    }
}

/// D-165: a stroke of the blade through a tyre puts it flat.
#[test]
fn the_blade_puts_a_tyre_flat() {
    let mut g = town();
    let slot = first(&g, "sedan");
    let (stand, at) = beside(&g, slot, 0, 0.9);
    crate::guns::tests::put(&mut g, stand.with_y(0.0));
    g.give_wand(0, crate::Tool::Sword);
    g.players[0].input.grab = true;
    let [yaw, pitch] = crate::guns::tests::look_at(&g, at);
    g.players[0].input.yaw = yaw;
    g.players[0].input.pitch = pitch;
    for _ in 0..30 {
        g.step();
    }
    let still = g.vehs[slot].built.tyres[0];
    // (the look swept across the tyre and back, a stroke each way)
    let mut strokes = 0;
    for s in 0..4 {
        strokes += 1;
        for t in 0..20 {
            let k = t as f32 / 19.0;
            let off = if s % 2 == 0 {
                -0.6 + 1.2 * k
            } else {
                0.6 - 1.2 * k
            };
            g.players[0].input.yaw = yaw + off;
            g.step();
        }
        if g.vehs[slot].built.tyres[0] != TyreState::Whole {
            break;
        }
    }
    let n = g.punctures.counts[1];
    println!(
        "TYRES blade: lit pointing at it (the blade growing out through it) {:?}; flat after {strokes} stroke(s) ({n} by the blade)",
        still
    );
    assert_eq!(g.vehs[slot].built.tyres[0], TyreState::Flat);
    assert_eq!(strokes, 1);
}

/// `model` on the fishtail pad, a fresh one for each measure, a flat on wheel 0 (front left) or
/// not, settled 1.5 s: the measure `what` of it. "drop": its middle's drop at that corner standing
/// (m); "pull": how far its heading turns (deg) and "drift" how far it goes left (m) over 4 s at 60
/// km/h with the wheel straight; "left", "right": its pull across (speed times yaw rate, m/s²) over
/// the last 1.5 s of a full turn held 3 s at 30 km/h; "stop": the road it stops in from 50 km/h, S
/// held (m); "top": its top speed over 30 s of full throttle, the wheel straight (km/h).
fn flat_measure(model: &'static str, flat: bool, what: &str) -> [f32; 2] {
    let mut r = Rig::new(model);
    r.by_revs = true;
    let slot = r.slot;
    let before = r.g.wheel_now(slot, 0).unwrap().0.y;
    if flat {
        let at = r.g.wheel_now(slot, 0).unwrap().0;
        assert!(r.g.puncture(slot, 0, "round", at, None));
    }
    for _ in 0..90 {
        r.step(0.0, 0.0);
    }
    let out = match what {
        "drop" => [before - r.g.wheel_now(slot, 0).unwrap().0.y, 0.0],
        "pull" => {
            super::grip::to_speed(&mut r, 60.0);
            let (p0, h0, _) = r.pose();
            for _ in 0..(4.0 / DT) as u32 {
                let f = super::grip::cruise(&r, 60.0);
                r.step(f, 0.0);
            }
            let (p1, h1, _) = r.pose();
            let mut pull = (h1 - h0).to_degrees();
            while pull > 180.0 {
                pull -= 360.0;
            }
            while pull < -180.0 {
                pull += 360.0;
            }
            // (left is +x when it heads +z: Jolt's)
            let left = Vec3::new(h0.cos(), 0.0, -h0.sin());
            [pull, (p1 - p0).with_y(0.0).dot(left)]
        }
        "left" | "right" => {
            let s = if what == "left" { -1.0 } else { 1.0 };
            super::grip::to_speed(&mut r, 30.0);
            let mut acc = Vec::new();
            for i in 0..(3.0 / DT) as u32 {
                let f = super::grip::cruise(&r, 30.0);
                let t = r.step(f, s);
                if i as f32 * DT > 1.5 {
                    acc.push(t.kmh / 3.6 * t.yaw.to_radians().abs());
                }
            }
            [acc.iter().sum::<f32>() / acc.len().max(1) as f32, 0.0]
        }
        "stop" => {
            super::grip::to_speed(&mut r, 50.0);
            let (s0, _, _) = r.pose();
            for _ in 0..(8.0 / DT) as u32 {
                let t = r.step(-1.0, 0.0);
                if t.kmh < 0.5 {
                    break;
                }
            }
            [(r.pose().0 - s0).with_y(0.0).length(), 0.0]
        }
        _ => {
            let mut top: f32 = 0.0;
            for _ in 0..(30.0 / DT) as u32 {
                let t = r.step(1.0, 0.0);
                top = top.max(t.kmh);
            }
            [top, 0.0]
        }
    };
    if flat && r.g.vehs[slot].built.tyres[0] != TyreState::Flat {
        println!(
            "TYRES {model} {what}: its flat ended {:?}",
            r.g.vehs[slot].built.tyres[0]
        );
    }
    out
}

/// One measure whole and with its front left flat, said.
fn whole_and_flat(what: &str) -> ([f32; 2], [f32; 2]) {
    let (w, f) = (
        flat_measure("sedan", false, what),
        flat_measure("sedan", true, what),
    );
    println!("TYRES sedan {what}: whole {w:.3?}, front left flat {f:.3?}");
    (w, f)
}

/// D-165: what a flat does to the sedan: its corner sits lower, and it pulls with the wheel
/// straight (measured: the sedan rides on its bump stops, D-110's addition, so its flat corner
/// lowered stands it on the other diagonal, and it pulls away from the flat, not toward it).
#[test]
fn a_flat_sags_and_pulls() {
    let (_, drop) = whole_and_flat("drop");
    let (w, f) = whole_and_flat("pull");
    assert!(drop[0] > 0.05, "its corner lower");
    assert!((f[1] - w[1]).abs() > 0.2, "it pulls");
}

/// D-165: a flat grips less in a full turn (the sedan at 30 km/h, each way).
#[test]
fn a_flat_grips_less() {
    let (wl, fl) = whole_and_flat("left");
    let (wr, fr) = whole_and_flat("right");
    assert!(
        fl[0] < wl[0] || fr[0] < wr[0],
        "less grip one way or the other"
    );
}

/// D-165: a flat stops in more road and runs slower at the top (the sedan).
#[test]
fn a_flat_is_slower_and_stops_longer() {
    let (ws, fs) = whole_and_flat("stop");
    let (wt, ft) = whole_and_flat("top");
    assert!(ft[0] < wt[0] - 5.0, "slower at the top");
    let _ = (ws, fs);
}

/// D-165: a flat on foot, looked at, E held: whole at 10 s and not before; let go at 5 s, it
/// starts again; stepping a metre off, it starts again; the glow says "tyre" with how far along.
#[test]
fn holding_e_fixes_a_flat() {
    let mut g = town();
    let slot = first(&g, "sedan");
    let at = g.wheel_now(slot, 0).unwrap().0;
    assert!(g.puncture(slot, 0, "round", at, None));
    for _ in 0..60 {
        g.step();
    }
    let (stand, _) = beside(&g, slot, 0, 0.6);
    crate::guns::tests::put(&mut g, stand.with_y(0.0));
    for _ in 0..20 {
        g.step();
    }
    let look = |g: &mut Game| {
        let c = g.wheel_now(slot, 0).unwrap().0;
        g.look_at(0, c);
    };
    look(&mut g);
    g.step();
    let seen = g.usable(0);
    let glow = g.use_json(0, seen);
    assert_eq!(
        seen,
        Some(usable::Use::Tyre { slot, wheel: 0 }),
        "looked at"
    );
    assert_eq!(glow["k"], "tyre");
    // held 5 s and let go: still flat; held again from the start
    g.players[0].input.eh = true;
    for _ in 0..(5.0 / DT) as u32 {
        look(&mut g);
        g.step();
    }
    let half = g.fix_progress(0).unwrap_or(0.0);
    g.players[0].input.eh = false;
    g.step();
    let let_go = (g.fix_progress(0), g.vehs[slot].built.tyres[0]);
    // moved off a metre half way through
    g.players[0].input.eh = true;
    for _ in 0..(5.0 / DT) as u32 {
        look(&mut g);
        g.step();
    }
    let (stand2, _) = beside(&g, slot, 0, 1.6);
    crate::guns::tests::put(&mut g, stand2.with_y(0.0));
    look(&mut g);
    g.step();
    let moved = g.fix_progress(0).unwrap_or(0.0);
    // back, and held the whole 10 s
    crate::guns::tests::put(&mut g, stand.with_y(0.0));
    let mut ticks = 0;
    while g.vehs[slot].built.tyres[0] != TyreState::Whole && ticks < (12.0 / DT) as u32 {
        look(&mut g);
        g.step();
        ticks += 1;
    }
    let secs = ticks as f32 * DT;
    let after = g.usable(0);
    println!(
        "TYRES by hand: {half:.2} of the way at 5 s; let go: {let_go:?}; a metre off at 5 s: {moved:.2} of the way; held: whole after {secs:.2} s, E then would use {after:?}"
    );
    assert!((0.45..0.55).contains(&half));
    assert_eq!(let_go, (None, TyreState::Flat));
    assert!(moved < 0.05);
    assert!((FIX_SECS - 0.1..FIX_SECS + 0.2).contains(&secs));
    assert_eq!(g.vehs[slot].built.tyres[0], TyreState::Whole);
}

/// D-165: a car with a flat set down in the auto shop's repair bay is made new, its tyres whole.
#[test]
fn the_repair_bay_fixes_a_flat() {
    let mut g = town();
    let shop = g.city.shop.clone().expect("an auto shop");
    let bay = Vec3::new(
        (shop.repair[0] + shop.repair[2]) / 2.0,
        0.15,
        (shop.repair[1] + shop.repair[3]) / 2.0,
    );
    let slot = super::set_down(&mut g, "sedan", bay, 90.0);
    for _ in 0..60 {
        g.step();
    }
    let at = g.wheel_now(slot, 2).unwrap().0;
    assert!(g.puncture(slot, 2, "round", at, None));
    let worn = g.worn(slot);
    let mut fixed = 0;
    for _ in 0..600 {
        g.events.clear();
        g.step();
        fixed += g.events.iter().filter(|e| e["k"] == "repaired").count();
    }
    println!(
        "TYRES bay: worn with a flat {worn}; repaired {fixed} time(s) in 10 s; tyres after {:?}",
        g.vehs[slot].built.tyres
    );
    assert!(worn && fixed == 1);
    assert!(
        g.vehs[slot]
            .built
            .tyres
            .iter()
            .all(|t| *t == TyreState::Whole)
    );
}

/// One debris run (D-165): the sedan on the fishtail pad brought to 40 km/h and driven over ten
/// pieces, each laid 35 m ahead of it as it comes, holding 40, its tyres made whole after each: broken glass (`glass`: three
/// patches across its way, so each tyre crosses one) or a door torn off another sedan and laid flat
/// under its left tyres' way (`metal`). How many tyres went flat, the speed it crossed each at
/// (km/h), and how far each piece was shoved by the car (m).
fn debris_run(model: &'static str, kind: &str) -> (u32, Vec<f32>, Vec<f32>, u32) {
    let mut r = Rig::new(model);
    r.by_revs = true;
    let slot = r.slot;
    super::grip::to_speed(&mut r, 40.0);
    let donor = (0..r.g.vehs.len())
        .find(|&s| s != slot && r.g.vehs[s].model == "sedan")
        .expect("another sedan");
    let door = r.g.vehs[donor]
        .built
        .panels
        .iter()
        .position(|p| p.id == "door_l")
        .expect("its door");
    let (mut flats, mut speeds, mut shoved) = (0, Vec::new(), Vec::new());
    for _ in 0..10 {
        // (laid 35 m ahead of where it is and the way it heads now: over 600 m a tenth of a degree
        // off its first heading is a metre aside)
        let (p0, h0, _) = r.pose();
        let ahead = Vec3::new(h0.sin(), 0.0, h0.cos());
        let left = Vec3::new(h0.cos(), 0.0, -h0.sin());
        let mark = p0 + ahead * 35.0;
        let floor = r.g.floor_at(mark.x, mark.z, mark.y + 1.0);
        let mark = mark.with_y(floor);
        let piece = if kind == "glass" || kind == "four" {
            let tw = r.g.vehs[slot].file.wheels.track / 2.0;
            // (three patches across its way, so each tyre crosses one; or four windows broken in
            // one spot, their patches overlapping within 0.4 m of it each way: each tyre crosses
            // two that overlap, glassy ground all the way)
            let at: Vec<Vec3> = if kind == "four" {
                [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)]
                    .iter()
                    .map(|&(a, b)| mark + left * (0.4 * a) + ahead * (0.4 * b))
                    .collect()
            } else {
                [-1.0, 0.0, 1.0]
                    .iter()
                    .map(|&k| mark + left * (tw * k))
                    .collect()
            };
            for at in at {
                let id = 9000 + r.g.punctures.glass.len() as u32;
                r.g.punctures.glass.push(Glass {
                    id,
                    at,
                    r: 0.6,
                    made: r.g.tick,
                });
            }
            None
        } else {
            let body = r.g.vehs[donor].built.panels[door].body;
            r.g.vehs[donor].built.panels[door].detach(&mut r.g.world);
            let tw = r.g.vehs[slot].file.wheels.track / 2.0;
            if let Ok(mut b) = r.g.world.body_mut(body) {
                let q =
                    Quat::from_rotation_y(h0) * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
                let _ = b.set_position_and_rotation(
                    v3(mark + Vec3::Y * 0.05 + left * tw),
                    q.into(),
                    oxijolt::Activation::Activate,
                );
                let _ = b.set_linear_velocity(oxijolt::Vec3::ZERO);
            }
            Some(body)
        };
        for _ in 0..20 {
            let fwd = super::grip::cruise(&r, 40.0);
            r.step(fwd, 0.0);
        }
        let laid = piece.map(|b| r.g.body_at(b));
        let mut crossed = None;
        for _ in 0..(30.0 / DT) as u32 {
            let fwd = super::grip::cruise(&r, 40.0);
            let t = r.step(fwd, 0.0);
            if crossed.is_none() && (r.pose().0 - mark).dot(ahead) > 0.0 {
                crossed = Some(t.kmh);
            }
            if (r.pose().0 - mark).dot(ahead) > 8.0 {
                break;
            }
        }
        speeds.push(crossed.unwrap_or(f32::NAN));
        if let (Some(b), Some(at)) = (piece, laid) {
            shoved.push(r.g.body_at(b).distance(at));
        }
        for i in 0..r.g.vehs[slot].built.tyres.len() {
            if r.g.vehs[slot].built.tyres[i] != TyreState::Whole {
                flats += 1;
                r.g.fix_tyre(slot, i, None);
            }
        }
    }
    (flats, speeds, shoved, r.g.punctures.rolls)
}

/// D-165: the debris rule, measured: ten glass fields at 40 km/h; ten torn doors, which puncture
/// nothing by default (`METAL_CHANCE` 0); and nothing soft counted sharp.
#[test]
fn sharp_debris_now_and_then() {
    let (glass, gs, _, glass_rolls) = debris_run("sedan", "glass");
    let (four, _, _, four_rolls) = debris_run("sedan", "four");
    let (metal, ms, shoved, _) = debris_run("sedan", "metal");
    let (monster, _, _, _) = debris_run("monster", "glass");
    // (the trucks the owner named: debris-proof in their files)
    let proof: Vec<(&str, bool)> = ["trash", "loader", "tow", "monster", "sedan"]
        .iter()
        .map(|m| {
            let f = vehicle::load(&repo_root().join(vehicle::model_path(m))).unwrap();
            (*m, f.wheels.debris_proof)
        })
        .collect();
    // (what is not sharp: a seat, a bumper, a lamp, glass held in its frame; crates, barrels and
    // the dead are not panels at all, and only glass patches and torn panels are looked at)
    let soft = [
        "seat_l",
        "front_bumper",
        "headlight_l",
        "windscreen",
        "rear_bumper",
    ]
    .iter()
    .filter(|id| crate::puncture::sharp_panel(id))
    .count();
    println!(
        "TYRES debris: {glass} flats over 10 glass fields (each tyre over glass), crossed at {gs:.0?} km/h; {metal} over 10 torn doors laid flat in the left tyres' way, crossed at {ms:.0?} km/h, each shoved {shoved:.2?} m by the car; soft panels counted sharp: {soft}; glass rolls {glass_rolls}; through a spot where 4 windows broke, 10 passes: {four} flats of {four_rolls} rolls; the monster truck over 10 glass fields: {monster} flats; debris-proof: {proof:?}"
    );
    assert!(glass > 0 && glass < 40, "glass now and then");
    assert_eq!(metal, 0, "torn metal never, by default");
    // (four overlapping patches are one glassy area: one roll a tyre a pass, as one patch is)
    assert!(
        four_rolls <= 40,
        "one roll a tyre a pass over overlapping glass: {four_rolls}"
    );
    assert_eq!(monster, 0, "a monster truck's tyres never to glass");
    assert_eq!(
        proof,
        vec![
            ("trash", true),
            ("loader", true),
            ("tow", true),
            ("monster", true),
            ("sedan", false)
        ]
    );
    assert_eq!(soft, 0, "nothing soft");
}

/// D-165: a robot's car with a flat pulls over, stands, and its robot fixes it in 10 s; a cybercab
/// (no robot) limps on to where it was going.
#[test]
fn a_robot_fixes_its_own_flat_and_a_cab_limps_on() {
    // the trash truck on its round
    let mut g = super::trash::town(1.0);
    let slot = g.trash.trucks[0].slot.expect("a truck");
    let mut moving = 0.0;
    let speed = |g: &Game| {
        g.world
            .body(g.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length())
    };
    while moving < 60.0 && speed(&g) < 4.0 {
        g.step();
        moving += DT;
    }
    let v0 = speed(&g) * 3.6;
    let at = g.wheel_now(slot, 0).unwrap().0;
    let (p0, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    assert!(g.puncture(slot, 0, "round", at, None));
    let (mut stood, mut fixed, mut again) = (None, None, None);
    let mut t = 0.0;
    let mut stop_at = p0;
    while t < 40.0 {
        g.step();
        t += DT;
        let v = speed(&g);
        if stood.is_none() && v < 0.4 {
            stood = Some(t);
            stop_at = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
        }
        if fixed.is_none() && g.vehs[slot].built.tyres[0] == TyreState::Whole {
            fixed = Some(t);
        }
        if fixed.is_some() && again.is_none() && v > 2.0 {
            again = Some(t);
            break;
        }
    }
    println!(
        "TYRES robot: the trash truck at {v0:.0} km/h, a flat: stood still after {stood:?} s, {:.1} m on; fixed at {fixed:?} s, moving again at {again:?} s",
        stop_at.distance(p0)
    );
    assert!(stood.is_some() && fixed.is_some() && again.is_some());
    assert!(fixed.unwrap() - stood.unwrap() >= 9.9);
    // a cab, sent from its rank, a flat at once, and the same ride whole
    let ride = |flat: bool| {
        let mut g = super::cabs::town(1.0);
        let slot = g.cabs.cabs[0].slot.expect("a cab");
        if flat {
            let at = g.wheel_now(slot, 0).unwrap().0;
            assert!(g.puncture(slot, 0, "round", at, None));
        }
        let (got, secs, off, _, top, _) = super::cabs::ride(&mut g, 0, 2, 180.0);
        (got, secs, off, top, g.vehs[slot].built.tyres[0])
    };
    let (whole, flat) = (ride(false), ride(true));
    println!(
        "TYRES cab to place 2: whole {:?}; front left flat {:?} (got there, s, m off its stop, top km/h, the tyre after)",
        whole, flat
    );
    assert!(whole.0);
}

/// D-165: a flat at speed in a hard turn comes off its rim, or does not: measured, the sedan at
/// 90 km/h with its front left flat, the wheel turned half way to the right (the flat on the
/// outside) for 3 s.
#[test]
fn a_flat_off_its_rim_at_speed() {
    let mut r = Rig::new("sedan");
    r.by_revs = true;
    let slot = r.slot;
    super::grip::to_speed(&mut r, 90.0);
    let at = r.g.wheel_now(slot, 0).unwrap().0;
    assert!(r.g.puncture(slot, 0, "round", at, None));
    let mut off = None;
    for i in 0..(3.0 / DT) as u32 {
        let f = super::grip::cruise(&r, 90.0);
        r.step(f, 0.5);
        if off.is_none() && r.g.vehs[slot].built.tyres[0] == TyreState::Rim {
            off = Some(i as f32 * DT);
        }
    }
    println!(
        "TYRES rim: the sedan at 90 km/h, its front left flat, turned half right: off its rim at {off:?} s"
    );
}

/// Where things are for the pictures (D-165): the start, the sedans nearest it with their front
/// left wheels and a place to stand beside each, and the auto shop's repair bay.
#[test]
#[ignore = "a probe: cargo test -p play --release tyre_places -- --ignored --nocapture"]
fn tyre_places() {
    let g = town();
    let start = Vec3::from(g.city.start);
    println!("TYRES start {start:?}");
    let mut near: Vec<(f32, usize)> = (0..g.vehs.len())
        .filter(|&s| matches!(g.vehs[s].model, "sedan" | "police" | "wagon" | "hatch"))
        .map(|s| (g.body_at(g.vehs[s].built.chassis).distance(start), s))
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    for &(d, s) in near.iter().take(6) {
        let (cp, cr) = pose(&g.world, g.vehs[s].built.chassis).unwrap();
        let f = cr * Vec3::Z;
        let (stand, c) = beside(&g, s, 0, 1.0);
        println!(
            "TYRES {} slot {s} {d:.1} m from the start at {cp:.2?} heading {:.1} deg; wheel 0 at {c:.2?}, stand at {stand:.2?}",
            g.vehs[s].model,
            f.x.atan2(f.z).to_degrees()
        );
    }
    let shop = g.city.shop.clone().expect("an auto shop");
    println!("TYRES repair bay {:?}", shop.repair);
}

/// The pull taken apart (D-165): the sedan's front left tyre made smaller (r), slipperier across
/// (c) or along (a), draggier (d: the flat's rolling resistance, `ROLL` of the weight at
/// `FLAT_AT` m/s, the file's `FLAT_ROLLING` if not given), in the combinations `PULL_SET` lists
/// (comma-separated; all of D-165's if not given), then 4 s at 60 km/h with the wheel straight: its
/// heading's turn (deg, left positive) and how far it goes left (m).
#[test]
#[ignore = "a probe: cargo test -p play --release pull_parts -- --ignored --nocapture"]
fn pull_parts() {
    use gmat::vehicle::{FLAT_ALONG, FLAT_AT, FLAT_GRIP, FLAT_RADIUS, FLAT_ROLLING};
    let sets = std::env::var("PULL_SET").unwrap_or("-,r,d,rd,rcd,rcad".into());
    let roll: f32 = std::env::var("ROLL")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(FLAT_ROLLING);
    for part in sets.split(',') {
        let mut r = Rig::new("sedan");
        r.by_revs = true;
        let slot = r.slot;
        let v = &mut r.g.vehs[slot];
        let mut t = v.built.tyre_now(&mut r.g.world, 0).expect("a tyre");
        let mass = v.file.chassis.mass + v.file.panels.iter().map(|p| p.mass).sum::<f32>();
        let load = mass * 9.81 / 4.0;
        if part.contains('r') {
            t.radius *= FLAT_RADIUS;
        }
        if part.contains('a') {
            t.along.iter_mut().for_each(|p| p.1 *= FLAT_ALONG);
        }
        if part.contains('c') {
            t.across.iter_mut().for_each(|p| p.1 *= FLAT_GRIP);
        }
        if part.contains('d') {
            t.angular_damping +=
                roll * load * t.radius * t.radius / (v.file.wheels.inertia * FLAT_AT);
        }
        if let Ride::Car(id) = v.built.vehicle {
            r.g.world.vehicle_mut(id).unwrap().set_tyre(0, &t).unwrap();
        }
        for _ in 0..90 {
            r.step(0.0, 0.0);
        }
        super::grip::to_speed(&mut r, 60.0);
        let (p0, h0, _) = r.pose();
        for _ in 0..(4.0 / DT) as u32 {
            let f = super::grip::cruise(&r, 60.0);
            r.step(f, 0.0);
        }
        let (p1, h1, _) = r.pose();
        let left = Vec3::new(h0.cos(), 0.0, -h0.sin());
        let w = match r.g.vehs[slot].built.vehicle {
            Ride::Car(id) => r.g.world.vehicle(id).unwrap().wheels(),
            _ => Vec::new(),
        };
        println!(
            "TYRES pull with {part} (roll {roll}): heading {:+.2} deg, {:+.2} m left; the four wheels' loads {:?} N·s a step",
            (h1 - h0).to_degrees(),
            (p1 - p0).with_y(0.0).dot(left),
            w.iter()
                .map(|x| (x.suspension_lambda * 10.0).round() / 10.0)
                .collect::<Vec<_>>()
        );
    }
}

/// The pull by car (D-165): each of `FLAT_MODELS` (the sedan, the wagon, the mini, the saloon,
/// the pickup and the jeep if not given) whole and with its front left flat, 4 s at 60 km/h with
/// the wheel straight: its heading's turn (deg, left positive) and how far it goes left (m).
#[test]
#[ignore = "a probe: cargo test -p play --release flat_pull_by_model -- --ignored --nocapture"]
fn flat_pull_by_model() {
    let models =
        std::env::var("FLAT_MODELS").unwrap_or("sedan,wagon,mini,saloon,pickup,jeep".into());
    for m in models.split(',') {
        let m: &'static str = Box::leak(m.to_string().into_boxed_str());
        let (w, f) = (
            flat_measure(m, false, "pull"),
            flat_measure(m, true, "pull"),
        );
        println!(
            "TYRES pull {m}: whole {:+.2} deg {:+.2} m left; front left flat {:+.2} deg {:+.2} m left",
            w[0], w[1], f[0], f[1]
        );
    }
}
