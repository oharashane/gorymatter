//! Spiders v3 (D-187): no car is safe. The bite through an opening made beforehand, the roof
//! ripped off, the eyes brighter when berserk, the floor to a wall.
//!
//!     cargo test -p play --release spiders3_ -- --ignored --nocapture

use super::*;
use crate::spider::tests::{AT, far_game};
use std::collections::BTreeMap;

/// A car of `model` on the far floor at `at`, facing `heading` degrees, with nobody in it.
pub(crate) fn car_at(g: &mut Game, model: &'static str, at: Vec3, heading: f32) -> usize {
    let old = g.vehs.iter().position(|v| v.model == "sedan").unwrap();
    let group = g.vehs[old].group;
    // (`S3_CAR_FILE`: another file for the car, for a measure, e.g. another branch's sedan)
    let path = std::env::var("S3_CAR_FILE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| repo_root().join(vehicle::model_path(model)));
    let mut file = vehicle::load(&path).unwrap();
    crate::tune(&mut file);
    g.despawn_vehicle(old);
    g.spawn_vehicle(model, file, group, at, heading, false, None)
        .unwrap()
}

/// Car `slot`'s panel `id` taken away as broken: glass shattered, anything else torn off and
/// gone (an opening made beforehand, for a scene).
pub(crate) fn open_up(g: &mut Game, slot: usize, id: &str) {
    let Some(i) = g.vehs[slot].built.panels.iter().position(|p| p.id == id) else {
        panic!("{id}: no such panel on a {}", g.vehs[slot].model);
    };
    let at = pose(&g.world, g.vehs[slot].built.panels[i].body).map_or(Vec3::ZERO, |p| p.0);
    if id.contains("windscreen") {
        g.shatter(slot, i, at, json!({}));
    } else {
        let p = &mut g.vehs[slot].built.panels[i];
        p.detach(&mut g.world);
        let body = p.body;
        match g.vehs[slot].by_body.get(&body).copied() {
            Some(o) => g.remove_obj(o),
            None => {
                let _ = g.world.remove_body(body);
            }
        }
    }
}

/// Where the town's spider stands lined up to reach in through the first of `opening` at whoever
/// sits in car `slot` (`rage`'s line up: square to it, its jaws `STANDOFF` short of the point it
/// goes for), on the ground, and the way it faces (yaw).
pub(crate) fn lined_up(g: &Game, slot: usize, opening: &[&str]) -> Option<(Vec3, f32)> {
    let i = g.vehs[slot]
        .built
        .panels
        .iter()
        .position(|p| Some(&p.id.as_str()) == opening.first())?;
    g.reach_stand(slot, i)
        .map(|(at, yaw)| (at.with_y(AT.y), yaw))
}

/// Spider `i` berserk at car `slot` from now (as a car driven past would set it off).
pub(crate) fn berserk_at(g: &mut Game, i: usize, slot: usize) {
    let r = &mut g.spiders[i].rage;
    r.car = Some(slot);
    r.until = g.tick + (crate::rage::FOR / DT) as u64;
    r.since = g.tick;
    r.rages += 1;
}

/// The simple bite (D-187): on the far floor `model` stopped, its hand brake on, someone at its
/// wheel, the panels in `opening` taken away beforehand; the town's spider set down berserk at it
/// beside the driver's side, its middle `out` m out from the car's side, at one of five places
/// along it 0.15 m apart about the driver's seat and turned 0.1 rad apart about square on (`start`). When the driver was bitten (s), within `secs`; and
/// each second a line of what it did.
pub(crate) fn bite_run(
    model: &'static str,
    opening: &[&str],
    start: usize,
    out: f32,
    secs: f32,
    say: bool,
) -> (Option<f32>, Vec<String>) {
    bite_run_k(model, opening, start, start as f32 - 2.0, out, secs, say)
}

/// `bite_run` set down `k` steps along and turned from the middle start (start 2 is 0; the five
/// starts are −2 to 2), named `start` in what it says.
pub(crate) fn bite_run_k(
    model: &'static str,
    opening: &[&str],
    start: usize,
    k: f32,
    out: f32,
    secs: f32,
    say: bool,
) -> (Option<f32>, Vec<String>) {
    let mut g = far_game();
    // (the opening made beforehand: no roof ripped first, D-187; `S3_BEFORE=1` D-182's reach)
    g.den.tune.rip = false;
    if std::env::var("S3_BEFORE").is_ok_and(|v| v == "1") {
        g.den.tune.poised = false;
    }
    let slot = car_at(&mut g, model, AT + Vec3::new(0.0, 0.6, 0.0), 0.0);
    for _ in 0..30 {
        g.step();
    }
    g.enter_running(0, slot).expect("in the car");
    for id in opening {
        open_up(&mut g, slot, id);
    }
    // (the driver's side is the car's left, its +x; the seat's middle along it)
    let (c, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let seat = g
        .seat_of_player(0)
        .and_then(|(car, n)| g.seat_body(car, n))
        .and_then(|b| pose(&g.world, b))
        .map_or(c, |p| p.0);
    let along = (r.inverse() * (seat - c)).z;
    let half = g.vehs[slot].file.chassis.size[0] / 2.0;
    let face = r * -Vec3::X;
    // (set where it lines up to reach in when `out` is 0: square to the opening, its jaws short of
    // the point it goes for as `rage` has it, a few centimetres along and turned a little apart)
    let (feet, yaw) = match lined_up(&g, slot, opening) {
        Some((at, turn)) if out <= 0.0 => (at + r * Vec3::new(0.0, 0.0, k * 0.05), turn + k * 0.05),
        _ => (
            c + r * Vec3::new(half + out, 0.0, along + k * 0.15),
            face.x.atan2(face.z) + k * 0.1,
        ),
    };
    // (`S3_ROOF_TRACE=K`: start K's roof's and windscreen's every new contact from here, printed)
    if std::env::var("S3_ROOF_TRACE")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        == Some(start)
        && let Ok(mut tr) = g.flesh_contacts.trace.write()
    {
        let v = &g.vehs[slot];
        tr.insert(v.built.chassis, "~chassis".into());
        for p in &v.built.panels {
            let named = matches!(p.id.as_str(), "roof" | "windscreen");
            tr.insert(p.body, format!("{}{}", if named { "" } else { "~" }, p.id));
        }
        println!("S3ROOF start {start}: tick {} the spider set down", g.tick);
    }
    g.spawn_spider(feet.with_y(AT.y), yaw).expect("a spider");
    let i = g.spiders.len() - 1;
    if std::env::var("S3_ROOF_TRACE")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        == Some(start)
        && let Ok(mut tr) = g.flesh_contacts.trace.write()
    {
        if let Some(b) = g.seat_of_player(0).and_then(|(car, n)| g.seat_body(car, n)) {
            tr.insert(b, "~seat body".into());
        }
        let sp = &g.spiders[i].spider;
        tr.insert(sp.torso, "~spider torso".into());
        tr.insert(sp.abdomen, "~spider abdomen".into());
        for (k, b) in sp.segments.iter().enumerate() {
            tr.insert(*b, format!("~spider leg {} seg {}", k / 3, k % 3));
        }
        let (sp_at, _, _, _) = g.spiders[i].spider.torso_state(&g.world);
        let (c, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        println!(
            "S3ROOF start {start}: the spider's middle {:.2?} in the car's frame",
            r.inverse() * (sp_at - c)
        );
    }
    for _ in 0..20 {
        g.players[0].input.hb = true;
        g.step();
    }
    berserk_at(&mut g, i, slot);
    // (`S3_CONTACTS=K`: start K's every new contact with the driver's seat body, the car's parts
    // by name, printed with the tick)
    if std::env::var("S3_CONTACTS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        == Some(start)
        && let Ok(mut tr) = g.flesh_contacts.trace.write()
    {
        if let Some(b) = g.seat_of_player(0).and_then(|(car, n)| g.seat_body(car, n)) {
            tr.insert(b, "seat".into());
        }
        let v = &g.vehs[slot];
        tr.insert(v.built.chassis, "~chassis".into());
        for p in &v.built.panels {
            tr.insert(p.body, format!("~{}", p.id));
        }
    }
    let mut out = Vec::new();
    let mut bitten = None;
    // (`S3_TRACE=K`: start K's reach traced every `S3_EVERY` ticks, 6 unless given)
    let trace = std::env::var("S3_TRACE")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&k| k == start)
        .map(|_| {
            std::env::var("S3_EVERY")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(6)
                .max(1)
        });
    let rest_y = pose(&g.world, g.vehs[slot].built.chassis).map_or(0.0, |p| p.0.y);
    let mut most = (0.0f32, 0.0f32, 0.0f32);
    let mut thrown = None;
    let mut ways: BTreeMap<&'static str, u32> = BTreeMap::new();
    for t in 0..(secs / DT) as u64 {
        g.players[0].input.f = 0.0;
        g.players[0].input.hb = true;
        g.step();
        g.events.clear();
        if matches!(g.players[0].mode, Mode::Dead { .. }) {
            bitten = Some((t + 1) as f32 * DT);
        }
        if thrown.is_none() && matches!(g.players[0].mode, Mode::Thrown { .. }) {
            thrown = Some((t + 1) as f32 * DT);
        }
        *ways.entry(g.spiders[i].rage.way).or_default() += 1;
        // (how far the car was tipped and lifted under it, most)
        if let Some((cp, cr)) = pose(&g.world, g.vehs[slot].built.chassis) {
            let tilt = (cr * Vec3::Y).angle_between(Vec3::Y).to_degrees();
            if tilt > most.0 {
                most = (tilt, (t + 1) as f32 * DT, most.2);
            }
            most.2 = most.2.max(cp.y - rest_y);
        }
        if std::env::var("S3_CONTACTS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            == Some(start)
            && t % 6 == 5
        {
            println!("S3TICK start {start} {:.2} s", (t + 1) as f32 * DT);
        }
        if trace.is_some_and(|e| t % e == e - 1) {
            eprintln!(
                "REACH start {start} {:.2} s: {}",
                (t + 1) as f32 * DT,
                reach_line(&g, i, slot)
            );
        }
        if t % 60 == 59 || bitten.is_some() {
            let s = &g.spiders[i];
            let (p, rot, _, _) = s.spider.torso_state(&g.world);
            let jaws = p + rot * Vec3::new(0.0, 0.0, lab::spider::CEPH_HALF.z);
            let seat_b = g.seat_of_player(0).and_then(|(car, n)| g.seat_body(car, n));
            let to_seat = seat_b
                .and_then(|b| pose(&g.world, b))
                .map_or(f32::NAN, |q| q.0.distance(jaws));
            let line = format!(
                "{:.0} s: berserk {}, middle {:.2} m up, {:.2} m off the hull, jaws {:.2} m from the seat body, {} feet stuck, striking {}, reaching {}, backing {}, tries {}; the car: {}",
                (t + 1) as f32 * DT,
                s.rage.car.is_some(),
                p.y - AT.y,
                g.off_car(slot, p),
                to_seat,
                s.climb.stuck,
                s.rage.strike.is_some(),
                s.rage.reach.is_some(),
                s.rage.backing,
                s.rage.tries,
                crate::tests::spiders2::car_state(&g, slot)
            );
            if say {
                eprintln!("BITE {model} {opening:?} start {start}: {line}");
            }
            out.push(line);
        }
        if bitten.is_some() {
            break;
        }
    }
    let ways: Vec<String> = ways
        .iter()
        .map(|(w, n)| format!("{w} {:.1}", *n as f32 * DT))
        .collect();
    out.push(format!(
        "the car tipped {:.0} degrees at most (at {:.1} s), lifted {:.2} m at most; the driver thrown {}; s each way: {}",
        most.0,
        most.1,
        most.2,
        thrown.map_or("no".into(), |t| format!("at {t:.2} s")),
        ways.join(", ")
    ));
    (bitten, out)
}

/// The simple bite measured (D-187): each opening (`S3_OPENINGS`, `;` between, panels `+`
/// between, a model first and `:`), five starts each, `S3_SECS` (30) s.
#[test]
#[ignore]
fn spiders3_bite_openings() {
    let secs: f32 = std::env::var("S3_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(30.0);
    let say = std::env::var("S3_SAY").is_ok();
    let out: f32 = std::env::var("S3_OUT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1.4);
    let cases = std::env::var("S3_OPENINGS").unwrap_or(
        "mini:windscreen_fl;mini:windscreen_rl;sedan:windscreen_rl;sedan:windscreen_rl+windscreen_fl;sedan:roof".into(),
    );
    for case in cases.split(';') {
        let (model, panels) = case.split_once(':').expect("model:panels");
        let model: &'static str = Box::leak(model.trim().to_string().into_boxed_str());
        let panels: Vec<&'static str> = panels
            .split('+')
            .map(|p| &*Box::leak(p.trim().to_string().into_boxed_str()))
            .collect();
        let jobs: Vec<Box<dyn FnOnce() -> (Option<f32>, Vec<String>) + Send>> = (0..5)
            .map(|k| {
                let panels = panels.clone();
                Box::new(move || bite_run(model, &panels, k, out, secs, say))
                    as Box<dyn FnOnce() -> (Option<f32>, Vec<String>) + Send>
            })
            .collect();
        let runs = crate::tests::prowl::three_at_a_time(jobs);
        for (k, (t, rows)) in runs.iter().enumerate() {
            eprintln!(
                "BITES {model} {panels:?} start {k}: {}; last: {}",
                t.map_or(format!("not bitten in {secs:.0} s"), |t| format!(
                    "bitten at {t:.2} s"
                )),
                rows.last().map_or("", |s| s.as_str())
            );
        }
        let times: Vec<f32> = runs.iter().filter_map(|r| r.0).collect();
        eprintln!(
            "BITES {model} {panels:?}: {} of 5, at {times:?} s",
            times.len()
        );
    }
}

/// What body `b` is on car `slot`: a panel's id, its chassis, someone's seat body, or another.
pub(crate) fn part_name(g: &Game, slot: usize, b: BodyId) -> String {
    let v = &g.vehs[slot];
    if b == v.built.chassis {
        return "chassis".into();
    }
    if let Some(p) = v.built.panels.iter().find(|p| p.body == b) {
        return p.id.clone();
    }
    if g.seat_of_player(0).and_then(|(car, n)| g.seat_body(car, n)) == Some(b) {
        return "the driver's seat body".into();
    }
    if b == g.ground {
        return "ground".into();
    }
    format!("body {b:?}")
}

/// Whether a car's window openings are holes (the coordinator's question, 2026-11-16): `model`
/// (`S3_HOLE_CAR`, sedan) with someone at its wheel and the panes in `S3_HOLE` (its two on the
/// driver's side) taken away; rays across the car through a grid over each opening, from 0.5 m
/// outside it to the car's middle line, each saying what it meets first; and a box the spider's
/// head's size (its width along the car) and a ball 0.2 m across pushed in through the opening's
/// middle 2 cm at a time, saying how far in it got and what stopped it.
#[test]
#[ignore]
fn spiders3_window_holes() {
    let model: &'static str = Box::leak(
        std::env::var("S3_HOLE_CAR")
            .unwrap_or("sedan".into())
            .into_boxed_str(),
    );
    let panes = std::env::var("S3_HOLE").unwrap_or("windscreen_fl,windscreen_rl".into());
    let mut g = far_game();
    let slot = car_at(&mut g, model, AT + Vec3::new(0.0, 0.6, 0.0), 0.0);
    for _ in 0..30 {
        g.step();
    }
    g.enter_running(0, slot).expect("in the car");
    for _ in 0..10 {
        g.players[0].input.hb = true;
        g.step();
    }
    let (c, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    // each pane where it is, as panes() has it, before it goes
    let all = g.panes(slot);
    let mut holes = Vec::new();
    for id in panes.split(',').map(str::trim) {
        let i = g.vehs[slot]
            .built
            .panels
            .iter()
            .position(|p| p.id == id)
            .unwrap_or_else(|| panic!("{id}: no such panel"));
        let pane = all
            .iter()
            .find(|p| p.glass == crate::windows::Glass::Panel(i))
            .copied()
            .expect("a pane");
        holes.push((id.to_string(), pane));
    }
    for (id, _) in &holes {
        open_up(&mut g, slot, id);
    }
    g.step();
    g.events.clear();
    let ground = g.ground;
    for (id, pane) in &holes {
        let (lu, lv) = (pane.u.length(), pane.v.length());
        eprintln!(
            "HOLE {model} {id}: {:.2} m along by {:.2} m up, its middle {:.2} m over the floor, {:.2} m out from the car's middle line",
            lu * 2.0,
            lv * 2.0,
            pane.c.y - AT.y,
            (r.inverse() * (pane.c - c)).x
        );
        let mut met: BTreeMap<String, u32> = BTreeMap::new();
        let n = 7;
        for a in 0..n {
            for b in 0..n {
                let su = (a as f32 / (n - 1) as f32) * 2.0 - 1.0;
                let sv = (b as f32 / (n - 1) as f32) * 2.0 - 1.0;
                let p = pane.c + pane.u * (su * 0.9) + pane.v * (sv * 0.9);
                let from = p + pane.n * 0.5;
                let inward = -(pane.n.with_y(0.0).normalize_or(pane.n));
                let to_mid = (r.inverse() * (from - c)).x.abs();
                let ray = oxijolt::RayCast::new(v3(from), (inward * to_mid).into());
                let name = match g.world.cast_ray(&ray, &QueryFilter::new()) {
                    Ok(Some(h)) if h.body != ground => {
                        format!(
                            "{} at {:.2} m in",
                            part_name(&g, slot, h.body),
                            h.distance - 0.5
                        )
                    }
                    _ => "nothing".into(),
                };
                let key = name.split(" at ").next().unwrap_or("").to_string();
                *met.entry(key).or_insert(0) += 1;
                if std::env::var("S3_SAY").is_ok() {
                    eprintln!("HOLE {id} ray ({su:.2}, {sv:.2}): {name}");
                }
            }
        }
        eprintln!("HOLE {model} {id}: rays across ({n}x{n} over 90% of it) met first {met:?}");
        // the heads pushed in through the middle
        let inward = -(pane.n.with_y(0.0).normalize_or(pane.n));
        let head_rot = Quat::from_rotation_arc(Vec3::Z, inward);
        let shapes = [
            (
                "the spider's head (0.66 wide, 0.32 tall)",
                Shape::new_box(lab::spider::CEPH_HALF.into()).unwrap(),
            ),
            ("a ball 0.2 m across", Shape::new_sphere(0.1).unwrap()),
        ];
        for (what, shape) in &shapes {
            let mut got = None;
            for k in 0..80 {
                let d = -0.6 + k as f32 * 0.02;
                let at = pane.c + inward * d;
                let q = oxijolt::CollideShape::new(shape, v3(at), head_rot.into())
                    .max_separation_distance(0.0);
                let hits: Vec<String> = g
                    .world
                    .collide_shape(&q, &QueryFilter::new())
                    .unwrap_or_default()
                    .iter()
                    .filter(|h| h.body != ground)
                    .map(|h| part_name(&g, slot, h.body))
                    .collect();
                if !hits.is_empty() {
                    got = Some((d, hits));
                    break;
                }
            }
            match got {
                Some((d, hits)) => eprintln!(
                    "HOLE {model} {id}: {what} through its middle stopped with its middle {d:.2} m in from the glass's plane, meeting {hits:?}"
                ),
                None => eprintln!("HOLE {model} {id}: {what} went 1 m in, meeting nothing"),
            }
        }
    }
}

/// A reaching spider's state for a trace: its body against the car and its aim, the reach's phase
/// and tries, and each foot: held (H), swinging (S) or up (U), how far it is from where it is held
/// (m), its height over the floor, stuck or not (and to what), how far it has slid from its hold
/// (the shear's stretch, m); what of the car it touches; the car's roll.
pub(crate) fn reach_line(g: &Game, i: usize, slot: usize) -> String {
    let s = &g.spiders[i];
    let (pos, rot, vel, _) = s.spider.torso_state(&g.world);
    let (c, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap_or((Vec3::ZERO, Quat::IDENTITY));
    let l = r.inverse() * (pos - c);
    let up = rot * Vec3::Y;
    let feet = s.spider.feet(&g.world);
    let legs: Vec<String> = (0..lab::spider::LEGS)
        .map(|leg| {
            let f = feet[leg];
            let (k, held) = match s.poise.as_ref().map(|p| p.feet[leg]) {
                Some(crate::poise::Foot::Held { on, at }) => ("H", Some(g.point_of(on, at))),
                Some(crate::poise::Foot::Swing { .. }) => ("S", None),
                Some(crate::poise::Foot::Up { .. }) => ("U", None),
                None => ("-", None),
            };
            let stuck = match s.climb.feet[leg] {
                Some((at, _, b)) => {
                    let what = if b == g.ground {
                        "floor".to_string()
                    } else {
                        part_name(g, slot, b)
                    };
                    let slid = s.climb.anchor[leg]
                        .and_then(|a| pose(&g.world, b).map(|(op, oq)| (op + oq * a - at).length()))
                        .unwrap_or(f32::NAN);
                    format!("stuck {what} slid {slid:.2}")
                }
                None => "free".into(),
            };
            format!(
                "{leg}{k} off {} up {:.2} {stuck}",
                held.map_or("-".into(), |h| format!("{:.2}", (f - h).length())),
                f.y - AT.y
            )
        })
        .collect();
    let mut touch: Vec<String> = g
        .spider_contacts(i, 0.02)
        .iter()
        .filter(|t| t.other != g.ground)
        .map(|t| {
            let part = if t.part == s.spider.torso {
                "head".to_string()
            } else if t.part == s.spider.abdomen {
                "belly".to_string()
            } else {
                let j = s
                    .spider
                    .segments
                    .iter()
                    .position(|&b| b == t.part)
                    .unwrap_or(99);
                format!("leg{}.{}", j / 3, ["coxa", "femur", "tibia"][j % 3])
            };
            format!("{part}-{}", part_name(g, slot, t.other))
        })
        .collect();
    touch.sort();
    touch.dedup();
    let aim = s.poise.as_ref().map_or("not poised".to_string(), |p| {
        format!(
            "lag {:.2} trim {:.2} goal {:.2} (aim {:.2} up, goal {:.2} up)",
            (p.at - pos).length(),
            p.trim.length(),
            (p.goal.0 - pos).length(),
            p.at.y - AT.y,
            p.goal.0.y - AT.y
        )
    });
    let head = g
        .body_points(0)
        .into_iter()
        .max_by(|a, b| a.y.total_cmp(&b.y));
    let panes: Vec<String> = head.map_or(vec![], |h| {
        g.panes(slot)
            .iter()
            .filter(|p| p.c.distance(h) < 2.0)
            .map(|p| {
                let l = r.inverse() * (p.c - c);
                format!(
                    "({:.2},{:.2},{:.2}){} {:.2}",
                    l.x,
                    l.y,
                    l.z,
                    if p.whole { "w" } else { "o" },
                    p.c.distance(h)
                )
            })
            .collect()
    });
    let head = head.map_or("none".into(), |h| {
        let l = r.inverse() * (h - c);
        format!("({:.2}, {:.2}, {:.2})", l.x, l.y, l.z)
    });
    format!(
        "mode {} head {head} panes [{}]; body ({:.2}, {:.2}, {:.2}) in the car's frame, {:.2} up, upright {:.2}, speed {:.2}; {aim}; way {} window {} target {} phase {:?} tries {} reach {} sticky {} stuck {}; car rolled {:.1}; feet [{}]; touching [{}]",
        match g.players[0].mode {
            Mode::Walk => "walk",
            Mode::Drive { .. } => "drive",
            Mode::Beam { .. } => "beam",
            Mode::Thrown { .. } => "thrown",
            Mode::Ride { .. } => "ride",
            Mode::Bubble { .. } => "bubble",
            Mode::Dead { .. } => "dead",
        },
        panes.join(" "),
        l.x,
        l.y,
        l.z,
        pos.y - AT.y,
        up.y,
        vel.length(),
        s.rage.way,
        s.rage.window.map_or("none".into(), |(w, off)| {
            let l = r.inverse() * (w - c);
            format!("({:.2}, {:.2}, {:.2}) off {off:.2}", l.x, l.y, l.z)
        }),
        s.rage.reach.map_or("none".into(), |t| {
            let l = r.inverse() * (t - c);
            format!("({:.2}, {:.2}, {:.2})", l.x, l.y, l.z)
        }),
        s.rage.reach_in.map(|p| p.0),
        s.rage.tries,
        s.rage.reach.is_some(),
        s.climb.sticky,
        s.climb.stuck,
        (r * Vec3::X).y.asin().to_degrees(),
        legs.join(" | "),
        touch.join(" ")
    )
}

/// A poised spider's state for a trace (D-187): its aim and goal against its body, each foot held
/// (on what) or swinging, what of the car its parts touch.
pub(crate) fn poise_line(g: &Game, i: usize, slot: usize) -> String {
    let s = &g.spiders[i];
    let (pos, rot, _, _) = s.spider.torso_state(&g.world);
    let Some(p) = &s.poise else {
        return "not poised".into();
    };
    let feet: Vec<String> = (0..lab::spider::LEGS)
        .map(|l| match p.feet[l] {
            crate::poise::Foot::Held { on, .. } => match on {
                Some(b) => format!("{l}:{}", part_name(g, slot, b)),
                None => format!("{l}:static"),
            },
            crate::poise::Foot::Swing { .. } => format!("{l}:swing"),
            crate::poise::Foot::Up { .. } => format!("{l}:up"),
        })
        .collect();
    let mut touch: Vec<String> = g
        .spider_contacts(i, 0.02)
        .iter()
        .filter(|t| t.other != g.ground)
        .map(|t| {
            let part = if t.part == s.spider.torso {
                "head".to_string()
            } else if t.part == s.spider.abdomen {
                "belly".to_string()
            } else {
                let j = s
                    .spider
                    .segments
                    .iter()
                    .position(|&b| b == t.part)
                    .unwrap_or(99);
                format!("leg{}.{}", j / 3, ["coxa", "femur", "tibia"][j % 3])
            };
            format!("{part}-{}", part_name(g, slot, t.other))
        })
        .collect();
    touch.sort();
    touch.dedup();
    format!(
        "aim {:.2} from the body, goal {:.2} from the body ({:.2} up), turned {:.2} rad off its aim; feet [{}]; touching [{}]",
        (p.at - pos).length(),
        (p.goal.0 - pos).length(),
        p.goal.0.y - pos.y,
        rot.angle_between(p.rot),
        feet.join(" "),
        touch.join(" ")
    )
}

/// One bite run traced each half second (D-187): `S3_CAR` (sedan), `S3_PANES` (windscreen_rl),
/// `S3_START` (2), `S3_OUT` (1.4), `S3_SECS` (12).
#[test]
#[ignore]
fn spiders3_bite_trace() {
    let num = |k: &str, d: f32| {
        std::env::var(k)
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(d)
    };
    let model: &'static str = Box::leak(
        std::env::var("S3_CAR")
            .unwrap_or("sedan".into())
            .into_boxed_str(),
    );
    let panes: Vec<String> = std::env::var("S3_PANES")
        .unwrap_or("windscreen_rl".into())
        .split(',')
        .map(String::from)
        .collect();
    let mut g = far_game();
    g.den.tune.rip = false;
    let slot = car_at(&mut g, model, AT + Vec3::new(0.0, 0.6, 0.0), 0.0);
    for _ in 0..30 {
        g.step();
    }
    g.enter_running(0, slot).expect("in the car");
    for id in &panes {
        open_up(&mut g, slot, id);
    }
    let (c, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let seat = g
        .seat_of_player(0)
        .and_then(|(car, n)| g.seat_body(car, n))
        .and_then(|b| pose(&g.world, b))
        .map_or(c, |p| p.0);
    let along = (r.inverse() * (seat - c)).z;
    let k = num("S3_START", 2.0) - 2.0;
    let half = g.vehs[slot].file.chassis.size[0] / 2.0;
    let feet = c + r * Vec3::new(half + num("S3_OUT", 1.4), 0.0, along + k * 0.15);
    let face = r * -Vec3::X;
    g.spawn_spider(feet.with_y(AT.y), face.x.atan2(face.z) + k * 0.1)
        .expect("a spider");
    for _ in 0..20 {
        g.players[0].input.hb = true;
        g.step();
    }
    berserk_at(&mut g, 0, slot);
    for t in 0..(num("S3_SECS", 12.0) / DT) as u64 {
        g.players[0].input.hb = true;
        g.step();
        g.events.clear();
        let dead = matches!(g.players[0].mode, Mode::Dead { .. });
        if t % 30 == 29 || dead {
            let s = &g.spiders[0];
            let (p, rot, _, _) = s.spider.torso_state(&g.world);
            let jaws = p + rot * crate::poise::jaws();
            let target = s.rage.reach;
            eprintln!(
                "TRACE {:.1} s: middle ({:.2}, {:.2}, {:.2}) from the car's middle, jaws {:.2} from the target, phase {:?}, tries {}; {}",
                (t + 1) as f32 * DT,
                (r.inverse() * (p - c)).x,
                p.y - AT.y,
                (r.inverse() * (p - c)).z,
                target.map_or(f32::NAN, |q| q.distance(jaws)),
                s.rage.reach_in,
                s.rage.tries,
                poise_line(&g, 0, slot)
            );
        }
        if dead {
            eprintln!("TRACE bitten at {:.2} s", (t + 1) as f32 * DT);
            break;
        }
    }
}

/// A rip (D-187): on the far floor `model` stopped, its hand brake on, someone at its wheel; the
/// town's spider set down berserk at it `out` m out from its side by the driver, turned `turn` rad
/// off broadside; its roof's seam made `rating` (N, N·m) when given (`f32::INFINITY`: what it can
/// pull), `secs`. What the rip came to, when the driver was bitten, and a line a second.
pub(crate) fn rip_run(
    model: &'static str,
    out: f32,
    turn: f32,
    rating: Option<(f32, f32)>,
    secs: f32,
    say: bool,
) -> (Vec<crate::rip::Ripped>, Option<f32>, Vec<String>) {
    let mut g = far_game();
    // (the grip and pull, off in the game, D-187)
    g.den.tune.rip = true;
    let slot = car_at(&mut g, model, AT + Vec3::new(0.0, 0.6, 0.0), 0.0);
    for _ in 0..30 {
        g.step();
    }
    g.enter_running(0, slot).expect("in the car");
    if let Some((f, t)) = rating {
        for p in g.vehs[slot].built.panels.iter_mut() {
            if p.id.starts_with("roof") {
                p.breaks = f;
                p.twist = t;
            }
        }
    }
    let (c, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let seat = g
        .seat_of_player(0)
        .and_then(|(car, n)| g.seat_body(car, n))
        .and_then(|b| pose(&g.world, b))
        .map_or(c, |p| p.0);
    let local = r.inverse() * (seat - c);
    let side = local.x.signum();
    let half = g.vehs[slot].file.chassis.size[0] / 2.0;
    // (where it stands to grip: its grips either side of the roof's middle, its front leg's 1.25 m
    // and its second's 0.4 m ahead of it, facing the car's back on its left side)
    let roof_z = g.vehs[slot]
        .file
        .panels
        .iter()
        .find(|p| p.id.starts_with("roof"))
        .map_or(0.0, |p| p.at[2]);
    let feet = c + r * Vec3::new(side * (half + out), 0.0, roof_z + side * 0.825);
    // (broadside, its left to the car)
    let fwd = r * Vec3::Z * -side;
    g.spawn_spider(feet.with_y(AT.y), fwd.x.atan2(fwd.z) + turn)
        .expect("a spider");
    for _ in 0..20 {
        g.players[0].input.hb = true;
        g.step();
    }
    berserk_at(&mut g, 0, slot);
    let mut out_rows = Vec::new();
    let mut bitten = None;
    for t in 0..(secs / DT) as u64 {
        g.players[0].input.hb = true;
        g.step();
        g.events.clear();
        if matches!(g.players[0].mode, Mode::Dead { .. }) && bitten.is_none() {
            bitten = Some((t + 1) as f32 * DT);
        }
        if t % 30 == 29 || bitten.is_some() {
            let s = &g.spiders[0];
            let roof = g.vehs[slot]
                .built
                .panels
                .iter()
                .find(|p| p.id.starts_with("roof"))
                .map(|p| (p.weld.is_some(), p.load()));
            let line = format!(
                "{:.1} s: rip {:?}, roof on {:?}, seam carrying {:.1} kN {:.1} kN·m; {}; car: {}",
                (t + 1) as f32 * DT,
                s.rage.rip.map(|r| r.phase),
                roof.map(|r| r.0),
                roof.map_or(0.0, |r| r.1.0 / 1000.0),
                roof.map_or(0.0, |r| r.1.1 / 1000.0),
                poise_line(&g, 0, slot),
                crate::tests::spiders2::car_state(&g, slot)
            );
            if say {
                eprintln!("RIP {model}: {line}");
            }
            out_rows.push(line);
        }
        if bitten.is_some() {
            break;
        }
    }
    (g.spiders[0].rage.ripped.clone(), bitten, out_rows)
}

/// The rip measured (D-187): `S3_RIP_CARS` (sedan), the seam as the files have it and unbreakable
/// (`S3_RIP_STRONG=1`: what it can pull), `S3_OUT` (1.75), `S3_SECS` (25), three turns.
#[test]
#[ignore]
fn spiders3_rip() {
    let num = |k: &str, d: f32| {
        std::env::var(k)
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(d)
    };
    let strong = std::env::var("S3_RIP_STRONG").is_ok_and(|v| v == "1");
    let say = std::env::var("S3_SAY").is_ok();
    let cars: Vec<&'static str> = std::env::var("S3_RIP_CARS")
        .unwrap_or("sedan".into())
        .split(',')
        .map(|m| &*Box::leak(m.trim().to_string().into_boxed_str()))
        .collect();
    let (out, secs) = (num("S3_OUT", 2.3), num("S3_SECS", 25.0));
    for model in cars {
        let jobs: Vec<
            Box<dyn FnOnce() -> (Vec<crate::rip::Ripped>, Option<f32>, Vec<String>) + Send>,
        > = std::env::var("S3_TURNS")
            .unwrap_or("-0.2,0,0.2".into())
            .split(',')
            .filter_map(|t| t.trim().parse::<f32>().ok())
            .collect::<Vec<_>>()
            .into_iter()
            .map(|turn| {
                Box::new(move || {
                    rip_run(
                        model,
                        out,
                        turn,
                        strong.then_some((f32::INFINITY, f32::INFINITY)),
                        secs,
                        say,
                    )
                })
                    as Box<
                        dyn FnOnce() -> (Vec<crate::rip::Ripped>, Option<f32>, Vec<String>) + Send,
                    >
            })
            .collect();
        for (k, (ripped, bitten, rows)) in crate::tests::prowl::three_at_a_time(jobs)
            .iter()
            .enumerate()
        {
            eprintln!(
                "RIPS {model} turn {k}: {}; bitten {}; last: {}",
                if ripped.is_empty() {
                    "no pull".to_string()
                } else {
                    ripped
                        .iter()
                        .map(|r| format!(
                            "{} pulling {:.1} kN and {:.1} kN·m against {:.1} kN and {:.1} kN·m, {:.2} s",
                            if r.off { "off" } else { "held" },
                            r.most.0 / 1000.0,
                            r.most.1 / 1000.0,
                            r.rating.0 / 1000.0,
                            r.rating.1 / 1000.0,
                            r.secs
                        ))
                        .collect::<Vec<_>>()
                        .join("; ")
                },
                bitten.map_or("no".into(), |t| format!("at {t:.2} s")),
                rows.last().map_or("", |s| s.as_str())
            );
        }
    }
}

/// Floor to wall (D-187): a wall `high` m tall, 14 m across and a metre thick on the far floor, its
/// face 3.5 m before the town's spider, which faces `angle` rad off square to it; told at it at 0.4
/// of its speed, it walks to its foot and gets onto it (`wall`), then is told up it, `secs` in all.
/// Whether it got on and when (s), the most its middle rose (m) and whether it was still on the face
/// at the end (its back within 0.7 of the face's way out, 3 feet or more stuck to it); a line a second.
pub(crate) fn wall_run(
    high: f32,
    angle: f32,
    secs: f32,
    say: bool,
) -> (Option<f32>, f32, bool, Vec<String>) {
    let mut g = crate::tests::smart::quiet();
    let ahead = 3.5;
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(7.0, high / 2.0, 0.5)).unwrap(),
            &BodySettings::new_static()
                .position(v3(AT + Vec3::new(0.0, high / 2.0, ahead + 0.5)))
                .friction(0.9),
        )
        .unwrap();
    g.spawn_spider(AT, angle).expect("a spider");
    g.spiders[0].told = Some((Vec3::Z, 0.0));
    for _ in 0..60 {
        g.step();
    }
    g.spiders[0].told = Some((Vec3::Z, 0.4));
    let mut got = None;
    let mut most: f32 = 0.0;
    let mut rows = Vec::new();
    let n = -Vec3::Z;
    for t in 0..(secs / DT) as u64 {
        // (at the wall's foot it gets onto it; on it, told up it)
        let s = &g.spiders[0];
        if got.is_none() && s.mount.is_none() && s.mounted == 0 {
            if let Some((face, normal)) = g.face_ahead(0, crate::wall::FOOT_FROM) {
                g.mount_begin(0, face, normal);
            }
        }
        if got.is_none() && g.spiders[0].mounted > 0 {
            got = Some(t as f32 * DT);
            g.spiders[0].told = Some((Vec3::Y, 0.5));
        }
        g.step();
        g.events.clear();
        let s = &g.spiders[0];
        let (p, r, _, _) = s.spider.torso_state(&g.world);
        most = most.max(p.y - AT.y - s.spider.build.rest_height);
        if t % 60 == 59 {
            let on_face = s
                .climb
                .feet
                .iter()
                .flatten()
                .filter(|f| f.1.dot(n) > 0.8)
                .count();
            let line = format!(
                "{:.0} s: middle {:.2} m up, {:.2} m from the face, its back's up ({:.2}, {:.2}, {:.2}), {} feet stuck ({on_face} on the face), mount {:?}; {}",
                (t + 1) as f32 * DT,
                p.y - AT.y,
                AT.z + ahead - p.z,
                (r * Vec3::Y).x,
                (r * Vec3::Y).y,
                (r * Vec3::Y).z,
                s.climb.stuck,
                s.mount.map(|m| m.phase),
                if s.poise.is_some() {
                    poise_line(&g, 0, 0)
                } else {
                    "walking".into()
                }
            );
            if say {
                eprintln!("WALL {high} m, {angle:.2} rad: {line}");
            }
            rows.push(line);
        }
    }
    let s = &g.spiders[0];
    let (_, r, _, _) = s.spider.torso_state(&g.world);
    let on_face = s
        .climb
        .feet
        .iter()
        .flatten()
        .filter(|f| f.1.dot(n) > 0.8)
        .count();
    let on = (r * Vec3::Y).dot(n) > 0.7 && on_face >= 3;
    (got, most, on, rows)
}

/// Floor to wall measured (D-187): walls `S3_HIGHS` (3,6,12) m tall, approached `S3_ANGLES`
/// (0,0.3,-0.3) rad off square, `S3_SECS` (25) s each.
#[test]
#[ignore]
fn spiders3_floor_to_wall() {
    let list = |k: &str, d: &str| -> Vec<f32> {
        std::env::var(k)
            .unwrap_or(d.into())
            .split(',')
            .filter_map(|s| s.trim().parse().ok())
            .collect()
    };
    let secs: f32 = std::env::var("S3_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(25.0);
    let say = std::env::var("S3_SAY").is_ok();
    let mut jobs: Vec<
        Box<dyn FnOnce() -> (f32, f32, (Option<f32>, f32, bool, Vec<String>)) + Send>,
    > = Vec::new();
    for h in list("S3_HIGHS", "3,6,12") {
        for a in list("S3_ANGLES", "0,0.3,-0.3") {
            jobs.push(Box::new(move || (h, a, wall_run(h, a, secs, say))));
        }
    }
    let runs = crate::tests::prowl::three_at_a_time(jobs);
    let mut ok = 0;
    for (h, a, (got, most, on, rows)) in &runs {
        if got.is_some() && *on {
            ok += 1;
        }
        eprintln!(
            "WALLS {h} m tall, {a:.2} rad off: {}; rose {most:.2} m at most; on the face at the end {on}; last: {}",
            got.map_or("never got on".into(), |t| format!("got on at {t:.1} s")),
            rows.last().map_or("", |s| s.as_str())
        );
    }
    eprintln!("WALLS on and staying on: {ok} of {}", runs.len());
}

// ---------------------------------------------------------------- what D-187 holds to

/// D-187 (the brief: "a simple test that proves the bite CAN work, the same every run"): a sedan
/// stopped on the far floor, its hand brake on, someone at its wheel, the glass beside the driver
/// broken beforehand: the side window behind the driver's door, which the driver sits beside (1.13 m
/// long and 0.50 m tall, wider than the spider's head is, 0.66 m; the door's own glass is 0.63 m
/// long, narrower than its head, and the raked pillar leans into it). The town's spider is set down
/// berserk at it, lined up outside that opening, at five places 5 cm apart along it and turned
/// 0.05 rad apart: poised, its legs bring its fangs in through the hole until they touch the body
/// that stands for the driver, and the bite lands each time within `BITE_BAR` s (measured 2.23 to
/// 3.72 s, D-187's third addition; 1.15 to 8.40 s before it).
#[test]
fn the_bite_lands_through_a_broken_window_every_time() {
    const BITE_BAR: f32 = 12.0;
    let jobs: Vec<Box<dyn FnOnce() -> (Option<f32>, Vec<String>) + Send>> = (0..5)
        .map(|k| {
            Box::new(move || bite_run("sedan", &["windscreen_rl"], k, 0.0, BITE_BAR, false))
                as Box<dyn FnOnce() -> (Option<f32>, Vec<String>) + Send>
        })
        .collect();
    let runs = crate::tests::prowl::three_at_a_time(jobs);
    let times: Vec<Option<f32>> = runs.iter().map(|r| r.0).collect();
    println!("BITE through the broken window, five starts: {times:?}");
    for (k, (t, rows)) in runs.iter().enumerate() {
        assert!(
            t.is_some_and(|t| t <= BITE_BAR),
            "start {k}: not bitten within {BITE_BAR} s: {rows:?}"
        );
    }
}

/// The simple bite set down at more places than the test's five (a measure): lined up as the test
/// has it, `S3_SPREAD` (17) starts evenly from 2 steps one way to 2 the other (a step 5 cm along
/// and 0.05 rad turned, the test's five among them when the count is 4n + 1), `S3_SECS` (12) s.
#[test]
#[ignore]
fn spiders3_bite_spread() {
    let n: usize = std::env::var("S3_SPREAD")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(17)
        .max(2);
    let secs: f32 = std::env::var("S3_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(12.0);
    let jobs: Vec<Box<dyn FnOnce() -> (Option<f32>, Vec<String>) + Send>> = (0..n)
        .map(|j| {
            let k = -2.0 + 4.0 * j as f32 / (n - 1) as f32;
            Box::new(move || bite_run_k("sedan", &["windscreen_rl"], 100 + j, k, 0.0, secs, false))
                as Box<dyn FnOnce() -> (Option<f32>, Vec<String>) + Send>
        })
        .collect();
    let runs = crate::tests::prowl::three_at_a_time(jobs);
    let times: Vec<String> = runs
        .iter()
        .map(|r| r.0.map_or("-".into(), |t| format!("{t:.2}")))
        .collect();
    for (j, r) in runs.iter().enumerate() {
        println!(
            "SPREAD start {j}: {} {}",
            r.0.map_or("-".into(), |t| format!("{t:.2}")),
            r.1.last().map_or("", |l| l.as_str())
        );
    }
    let bitten = runs.iter().filter(|r| r.0.is_some()).count();
    println!(
        "SPREAD {n} starts, bitten {bitten} within {secs} s: {}",
        times.join(" ")
    );
}

/// What one attack on a driven car came to (D-187).
#[derive(Clone, Debug, Default)]
pub(crate) struct Attack {
    pub(crate) bitten: Option<f32>,
    pub(crate) broken: usize,
    pub(crate) off: (usize, usize),
    pub(crate) roof_off: Option<f32>,
    pub(crate) roof_most: (f32, f32),
    pub(crate) roof_rating: (f32, f32),
    pub(crate) ripped: Vec<crate::rip::Ripped>,
}

/// One berserk attack as D-182's `attack_run` set it (on the far floor `model` with someone at its
/// wheel comes past the spider 12 m off at 20 km/h, braking at 4 s and its hand brake on from 7 s; the
/// spider at one of five places along the car's way, turned differently; `secs`), the spider's way
/// with a car as D-182 had it (`before`: no rip, D-182's reach) or as D-187 has it; and what its
/// roof carried: the most its seam carried while on (N, N·m), when it came off.
pub(crate) fn attack(model: &'static str, start: usize, way: &str, secs: f32) -> Attack {
    let mut g = far_game();
    // (as D-182 had it; the rip off and the poised reach on; the rip on too; or as the den has it)
    match way {
        "before" => {
            g.den.tune.rip = false;
            g.den.tune.poised = false;
        }
        "poise" | "strong" => {
            g.den.tune.rip = false;
            g.den.tune.poised = true;
        }
        "rip" => {
            g.den.tune.rip = true;
            g.den.tune.poised = true;
        }
        _ => {}
    }
    let slot = car_at(&mut g, model, AT + Vec3::new(-12.0, 0.6, -30.0), 0.0);
    let k = start as f32 - 2.0;
    g.spawn_spider(
        AT + Vec3::new(0.0, 0.0, k * 4.0),
        -std::f32::consts::FRAC_PI_2 + k * 0.6,
    )
    .expect("a spider");
    for _ in 0..30 {
        g.step();
    }
    g.enter_running(0, slot).expect("in the car");
    crate::tests::crash::launch(&mut g, slot, Vec3::Z * 20.0 / 3.6);
    let roof = g.vehs[slot]
        .built
        .panels
        .iter()
        .position(|p| p.id.starts_with("roof"));
    // (`strong`: the roof's seam made unbreakable, for what the spider pulls on it)
    if way == "strong"
        && let Some(r) = roof
    {
        g.vehs[slot].built.panels[r].breaks = f32::INFINITY;
        g.vehs[slot].built.panels[r].twist = f32::INFINITY;
    }
    let mut a = Attack {
        roof_rating: roof.map_or((0.0, 0.0), |r| {
            (
                g.vehs[slot].built.panels[r].breaks,
                g.vehs[slot].built.panels[r].twist,
            )
        }),
        ..Attack::default()
    };
    for t in 0..(secs / DT) as u64 {
        let p = &mut g.players[0];
        p.input.f = if t < (4.0 / DT) as u64 {
            0.35
        } else if t < (7.0 / DT) as u64 {
            -1.0
        } else {
            0.0
        };
        p.input.hb = t >= (7.0 / DT) as u64;
        g.step();
        g.events.clear();
        if let Some(r) = roof {
            let p = &g.vehs[slot].built.panels[r];
            if p.weld.is_some() {
                let l = p.load();
                a.roof_most = (a.roof_most.0.max(l.0), a.roof_most.1.max(l.1));
            } else if a.roof_off.is_none() {
                a.roof_off = Some((t + 1) as f32 * DT);
            }
        }
        if matches!(g.players[0].mode, Mode::Dead { .. }) {
            a.bitten = Some((t + 1) as f32 * DT);
            break;
        }
    }
    let v = &g.vehs[slot];
    let on = v.built.panels.iter().filter(|p| p.weld.is_some()).count();
    a.broken = g.panes(slot).iter().filter(|p| !p.whole).count();
    a.off = (v.built.panels.len() - on, v.built.panels.len());
    a.ripped = g.spiders[0].rage.ripped.clone();
    a
}

/// Kill rates before and after (D-187): `S3_CASES` (sedan,mini,cyber), five starts each, `S3_SECS`
/// (60) s, `S3_WAYS` (before,after): `before` the spider as D-182 had it, `after` as the den has it,
/// `poise` the rip off and the poised reach on, `rip` both on, `strong` as the den has it with the
/// roof's seam unbreakable (what its legs pull on a roof).
#[test]
#[ignore]
fn spiders3_kill_rates() {
    let secs: f32 = std::env::var("S3_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60.0);
    let cases: Vec<&'static str> = std::env::var("S3_CASES")
        .unwrap_or("sedan,mini,cyber".into())
        .split(',')
        .map(|m| &*Box::leak(m.trim().to_string().into_boxed_str()))
        .collect();
    let ways: Vec<&'static str> = std::env::var("S3_WAYS")
        .unwrap_or("before,after".into())
        .split(',')
        .map(|w| &*Box::leak(w.trim().to_string().into_boxed_str()))
        .collect();
    for model in cases {
        for &way in &ways {
            let jobs: Vec<Box<dyn FnOnce() -> Attack + Send>> = (0..5)
                .map(|k| {
                    Box::new(move || attack(model, k, way, secs))
                        as Box<dyn FnOnce() -> Attack + Send>
                })
                .collect();
            let runs = crate::tests::prowl::three_at_a_time(jobs);
            for (k, a) in runs.iter().enumerate() {
                eprintln!(
                    "KILL3 {model} {way} start {k}: {}; windows broken {}, panels off {} of {}; roof {} (its seam {:.1} kN, {:.1} kN·m; it carried {:.1} kN, {:.1} kN·m at most while on); rips {:?}",
                    a.bitten
                        .map_or(format!("alive at {secs:.0} s"), |t| format!(
                            "bitten at {t:.1} s"
                        )),
                    a.broken,
                    a.off.0,
                    a.off.1,
                    a.roof_off
                        .map_or("on".to_string(), |t| format!("off at {t:.1} s")),
                    a.roof_rating.0 / 1000.0,
                    a.roof_rating.1 / 1000.0,
                    a.roof_most.0 / 1000.0,
                    a.roof_most.1 / 1000.0,
                    a.ripped
                        .iter()
                        .map(|r| format!(
                            "{} {:.1} kN {:.1} kN·m {:.1} s",
                            if r.off { "off" } else { "held" },
                            r.most.0 / 1000.0,
                            r.most.1 / 1000.0,
                            r.secs
                        ))
                        .collect::<Vec<_>>()
                );
            }
            let kills: Vec<f32> = runs.iter().filter_map(|a| a.bitten).collect();
            let roofs = runs.iter().filter(|a| a.roof_off.is_some()).count();
            eprintln!(
                "KILLS3 {model} {way}: bitten {} of 5 at {kills:?} s; roof off in {roofs} of 5",
                kills.len()
            );
        }
    }
}

/// D-187 (the owner, 2026-11-15: "the spider eyes should glow brighter when berserk too"): the eyes
/// are marked for the page, and a spider going berserk tells every page its eyes are hot (again
/// every few seconds while it lasts); dying, calm.
#[test]
fn a_berserk_spiders_eyes_are_told_hot_and_calm_again() {
    let mut g = crate::tests::smart::quiet();
    g.spawn_spider(AT, 0.0).expect("a spider");
    let looks = crate::spider::looks(&g.spiders[0].spider);
    let eyes = looks[0]
        .1
        .iter()
        .filter(|v| v.colour["eyes"] == true)
        .count();
    assert_eq!(eyes, 2, "the strip and its halo marked as eyes");
    let torso = g.spiders[0].spider.torso;
    let obj = g
        .objs
        .iter()
        .position(|o| o.body == Some(torso))
        .expect("its head's object");
    let told = |g: &Game| -> Vec<bool> {
        g.events
            .iter()
            .filter(|e| e["k"] == "berserk" && e["obj"] == obj)
            .map(|e| e["on"] == true)
            .collect()
    };
    let slot = car_at(&mut g, "sedan", AT + Vec3::new(0.0, 0.6, 8.0), 0.0);
    g.enter_running(0, slot).expect("in the car");
    berserk_at(&mut g, 0, slot);
    let mut seen = Vec::new();
    for _ in 0..(4.0 / DT) as u32 {
        g.step();
        seen.extend(told(&g));
        g.events.clear();
    }
    println!("EYES told while berserk 4 s: {seen:?}");
    assert!(
        seen.len() >= 2 && seen.iter().all(|&on| on),
        "hot, and again: {seen:?}"
    );
    g.spider_dies(0, Vec3::Z, 0.0, json!(null));
    let calm = told(&g);
    println!("EYES told as it died: {calm:?}");
    assert_eq!(calm, vec![false], "calm as it dies");
}
