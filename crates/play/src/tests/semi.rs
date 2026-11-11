//! The 18-wheeler (D-112): the tractor alone and pulling its trailer, measured beside the
//! dually and the sedan on a floor of their own; the trailer's swing, a jackknife, a rollover,
//! a sedan into its side; the step's cost.

use super::*;
use crate::semi::{FIFTH_WHEEL, KINGPIN};

/// A game with player 0 on foot and, on a floor of its own 3 km long (the town's friction),
/// the rig (`trailer`) or the tractor alone, or another model, parked facing +z at its south
/// end, settled 2 s (not with `RIG_RAW` set, for `rig_trace`'s first ticks); the town's own rig
/// taken away. The vehicle's slot and the trailer's.
pub(super) fn on_the_floor(model: &'static str, trailer: bool) -> (Game, usize, Option<usize>) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(80.0, 1.0, 1500.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(1000.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    let at = Vec3::new(1000.0, 0.0, -1440.0);
    let (slot, tr) = if model == "semi" {
        // (the town's own rig made again here)
        let t = g
            .vehs
            .iter()
            .position(|v| v.model == "semi")
            .expect("a tractor");
        let r = g
            .vehs
            .iter()
            .position(|v| v.model == "trailer")
            .expect("a trailer");
        g.despawn_vehicle(r);
        g.despawn_vehicle(t);
        if trailer {
            let (a, b) = g.respawn_rig_at(t, r, at, 0.0);
            (a, Some(b))
        } else {
            let group = g.vehs[t].group;
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path("semi"))).unwrap();
            tune(&mut file);
            g.spawn_vehicle("semi", file, group, at, 0.0, false, None)
                .unwrap();
            (t, None)
        }
    } else {
        let slot = g.vehs.iter().position(|v| v.model == model).expect("one");
        let group = g.vehs[slot].group;
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(model, file, group, at, 0.0, false, None)
            .unwrap();
        (slot, None)
    };
    for _ in 0..(if std::env::var("RIG_RAW").is_ok() {
        0
    } else {
        120
    }) {
        g.step();
    }
    (g, slot, tr)
}

/// A vehicle's speed along its nose (m/s), and where it is.
pub(super) fn forward(g: &Game, slot: usize) -> f32 {
    let c = g.vehs[slot].built.chassis;
    pose(&g.world, c)
        .zip(g.world.body(c).ok())
        .map_or(0.0, |((_, r), b)| {
            Vec3::from(b.linear_velocity()).dot(r * Vec3::Z)
        })
}

pub(super) fn at(g: &Game, slot: usize) -> Vec3 {
    pose(&g.world, g.vehs[slot].built.chassis).map_or(Vec3::NAN, |p| p.0)
}

/// How many of a vehicle's wheels touch the ground.
fn down(g: &Game, slot: usize) -> usize {
    match g.vehs[slot].built.vehicle {
        Ride::Car(id) => g.world.vehicle(id).map_or(0, |c| {
            (0..c.wheel_count())
                .filter(|&i| c.wheel(i).is_some_and(|w| w.contact.is_some()))
                .count()
        }),
        Ride::Bike(_) => 0,
        Ride::Tracked(_) => 0,
    }
}

/// The trailer's turn against the tractor about the vertical, degrees (left positive).
pub(super) fn articulation(g: &Game, tractor: usize, trailer: usize) -> f32 {
    let (Some((_, a)), Some((_, b))) = (
        pose(&g.world, g.vehs[tractor].built.chassis),
        pose(&g.world, g.vehs[trailer].built.chassis),
    ) else {
        return f32::NAN;
    };
    let (fa, fb) = (a * Vec3::Z, b * Vec3::Z);
    let (ya, yb) = (fa.x.atan2(fa.z), fb.x.atan2(fb.z));
    let mut d = yb - ya;
    while d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    }
    while d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    d.to_degrees()
}

#[test]
fn the_rig_stands_hitched_on_its_eighteen_wheels() {
    let (g, t, r) = on_the_floor("semi", true);
    let r = r.unwrap();
    let (tp, tq) = pose(&g.world, g.vehs[t].built.chassis).unwrap();
    let (rp, rq) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
    let gap = (tp + tq * FIFTH_WHEEL).distance(rp + rq * KINGPIN);
    let floor = |p: Vec3| p.y;
    let h = g.hitch_of(t).unwrap();
    let mass = |s: usize| {
        g.vehs[s].file.chassis.mass + g.vehs[s].file.panels.iter().map(|p| p.mass).sum::<f32>()
    };
    println!(
        "RIG standing: the tractor {:.0} kg on {} of {} wheels, its frame's middle {:.3} m up; the trailer {:.0} kg on {} of {}, its floor {:.3} m up; kingpin to fifth wheel {:.4} m; the joint's most {:.1} kN; articulation {:.2}°; hitched {}",
        mass(t),
        down(&g, t),
        g.vehs[t].file.wheel_count(),
        floor(tp),
        mass(r),
        down(&g, r),
        g.vehs[r].file.wheel_count(),
        floor(rp + rq * Vec3::new(0.0, -1.425, 0.0)),
        gap,
        h.most / 1000.0,
        articulation(&g, t, r),
        h.joint.is_some()
    );
    assert_eq!(down(&g, t), 10);
    assert_eq!(down(&g, r), 8);
    assert!(gap < 0.02 && h.joint.is_some());
}

#[test]
#[ignore = "a trace: the rig's first seconds"]
fn rig_trace() {
    let part = std::env::var("RIG_PART").unwrap_or_default();
    let (mut g, t, r) = on_the_floor("semi", part != "tractor");
    let r = r.unwrap_or(t);
    if part == "trailer" || part == "lone" {
        g.unhitch(t);
    }
    if part == "lone" {
        // (the tractor driven 30 m away first: the trailer alone)
        let c = g.vehs[t].built.chassis;
        let (p, q) = pose(&g.world, c).unwrap();
        g.despawn_vehicle(t);
        let _ = (p, q);
    }
    for i in 0..=180 {
        if i % 10 == 0 {
            let (tp, tq) =
                pose(&g.world, g.vehs[t].built.chassis).unwrap_or((Vec3::ZERO, Quat::IDENTITY));
            let (rp, rq) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
            let pitch = |q: Quat| (q * Vec3::Z).y.asin().to_degrees();
            println!(
                "TRACE {i}: tractor y {:.3} pitch {:.2} down {}; trailer y {:.3} pitch {:.2} down {} kingpin {:.3} fifth {:.3}; most {:.0} kN",
                tp.y,
                pitch(tq),
                down(&g, t),
                rp.y,
                pitch(rq),
                down(&g, r),
                (rp + rq * KINGPIN).y,
                (tp + tq * FIFTH_WHEEL).y,
                g.hitch_of(t).map_or(0.0, |h| h.most / 1000.0)
            );
        }
        g.step();
    }
}

/// One tick with W at `f` (S below 0) and the wheel at `s`; off the gas for the tick of a
/// paddle up when the road turns the engine at its shift-up revs (as a driver shifts, D-85).
pub(super) fn drive_tick(g: &mut Game, slot: usize, f: f32, s: f32) {
    // (on the road's revs through the gear: pulling away the clutch slips and the engine's own
    // flare past them; shifted on those it was in third at a standstill, and stalled, D-96)
    let road = g.turned_revs(seats::Car::Jolt(slot), g.vehs[slot].gear);
    let v = &g.vehs[slot];
    let top = v.file.gearbox.ratios.len() as i32;
    let up =
        f > 0.0 && v.gear >= 1 && v.gear < top && road > v.file.engine.shift[0] && v.gear == v.want;
    let p = &mut g.players[0];
    p.input.f = if up { 0.0 } else { f };
    p.input.s = s;
    if up {
        p.input.ups += 1;
    }
    g.step();
}

/// Up to `kmh` on the gas (at most `secs`), shifting up; the seconds it took.
pub(super) fn up_to(g: &mut Game, slot: usize, kmh: f32, secs: f32) -> Option<f32> {
    for t in 0..(secs / DT) as usize {
        if forward(g, slot) * 3.6 >= kmh {
            return Some(t as f32 * DT);
        }
        drive_tick(g, slot, 1.0, 0.0);
    }
    None
}

/// Held near `kmh` (the gas on under it, off over it) for `ticks`, steering `s`.
pub(super) fn hold(g: &mut Game, slot: usize, kmh: f32, s: f32, ticks: usize) {
    for _ in 0..ticks {
        let f = if forward(g, slot) * 3.6 < kmh {
            1.0
        } else {
            0.0
        };
        drive_tick(g, slot, f, s);
    }
}

/// In it with its engine running: player 0 in vehicle `slot`.
pub(super) fn aboard(g: &mut Game, slot: usize) {
    g.enter_running(0, slot).expect("in it");
    for _ in 0..30 {
        g.step();
    }
}

/// From a standstill, W held up to 120 s: the seconds to 60 km/h and the fastest it went; then
/// from 50 km/h, S held: metres and seconds to a stop.
fn pace(model: &'static str, trailer: bool) -> (Option<f32>, f32, f32, f32) {
    let (mut g, slot, _) = on_the_floor(model, trailer);
    aboard(&mut g, slot);
    let t60 = up_to(&mut g, slot, 60.0, 120.0);
    let mut top = forward(&g, slot);
    let mut last = std::collections::VecDeque::new();
    for _ in 0..(110.0 / DT) as usize {
        if at(&g, slot).z > 1350.0 {
            break;
        }
        drive_tick(&mut g, slot, 1.0, 0.0);
        top = top.max(forward(&g, slot));
        last.push_back(forward(&g, slot));
        if last.len() > (10.0 / DT) as usize {
            last.pop_front();
        }
    }
    println!(
        "PACE {model}: the last 10 s before the floor's end or 110 s, from {:.1} to {:.1} km/h",
        last.front().copied().unwrap_or(0.0) * 3.6,
        last.back().copied().unwrap_or(0.0) * 3.6
    );
    let (mut g, slot, _) = on_the_floor(model, trailer);
    aboard(&mut g, slot);
    up_to(&mut g, slot, 50.0, 120.0);
    let from = at(&g, slot);
    let mut secs = 0.0;
    for t in 1..(30.0 / DT) as usize {
        g.players[0].input.f = -1.0;
        g.step();
        if forward(&g, slot).abs() < 0.3 {
            secs = t as f32 * DT;
            break;
        }
    }
    let metres = (at(&g, slot) - from).with_y(0.0).length();
    (t60, top * 3.6, metres, secs)
}

#[test]
#[ignore = "a measure: the 18-wheeler's pace beside the dually and the sedan"]
fn semi_pace() {
    for (model, trailer) in [
        ("semi", true),
        ("semi", false),
        ("dually", false),
        ("sedan", false),
    ] {
        let (t60, top, m, s) = pace(model, trailer);
        println!(
            "PACE {model}{}: 0 to 60 km/h {t60:?} s, the fastest {top:.1} km/h; from 50 km/h, S: {m:.1} m in {s:.2} s",
            if model == "semi" && !trailer {
                " alone"
            } else {
                ""
            }
        );
    }
}

/// One run through the gears (D-112 addition): the tractor (`trailer` its trailer behind it)
/// pulled away in gear `from` (the paddle up off the gas at a standstill to get there), W held,
/// a paddle up off the gas each time the road turns the engine at its shift-up revs, `skip`
/// pressing it twice at once. The seconds to 60 and to 90 km/h, the shifts (paddle actions) and
/// the presses to 90; then held at 90 in its top gear 8 s: the gear and the engine's mean revs
/// over the last 5; then off the gas 3 s in that gear and in `down` below it: the revs at the
/// start and the speed lost each time (km/h).
pub(super) struct Gears {
    pub t60: Option<f32>,
    pub t90: Option<f32>,
    pub shifts: u32,
    pub presses: u32,
    pub cruise: (i32, f32),
    pub coast: [(i32, f32, f32); 2],
}

pub(super) fn through_the_gears(trailer: bool, from: i32, skip: bool, down: u32) -> Gears {
    let (mut g, t, _) = on_the_floor("semi", trailer);
    aboard(&mut g, t);
    while g.vehs[t].gear < from {
        g.players[0].input.f = 0.0;
        g.players[0].input.ups += 1;
        g.step();
    }
    let top = g.vehs[t].file.gearbox.ratios.len() as i32;
    let (mut t60, mut t90, mut shifts, mut presses) = (None, None, 0, 0);
    for k in 0..(120.0 / DT) as usize {
        let kmh = forward(&g, t) * 3.6;
        if t60.is_none() && kmh >= 60.0 {
            t60 = Some(k as f32 * DT);
        }
        if kmh >= 90.0 {
            t90 = Some(k as f32 * DT);
            break;
        }
        let road = g.turned_revs(seats::Car::Jolt(t), g.vehs[t].gear);
        let v = &g.vehs[t];
        let n = if v.gear >= 1 && v.gear < top && road > v.file.engine.shift[0] && v.gear == v.want
        {
            if skip {
                (top - v.gear).min(2) as u32
            } else {
                1
            }
        } else {
            0
        };
        let p = &mut g.players[0];
        p.input.f = if n > 0 { 0.0 } else { 1.0 };
        p.input.s = 0.0;
        if n > 0 {
            p.input.ups += n;
            shifts += 1;
            presses += n;
        }
        g.step();
    }
    // up to the top gear, held at 90 km/h
    while g.vehs[t].gear < top {
        g.players[0].input.f = 0.0;
        g.players[0].input.ups += 1;
        g.step();
    }
    let mut revs = Vec::new();
    for k in 0..(8.0 / DT) as usize {
        hold(&mut g, t, 90.0, 0.0, 1);
        if k as f32 * DT >= 3.0 {
            revs.push(g.vehs[t].revs);
        }
    }
    let cruise = (
        g.vehs[t].gear,
        revs.iter().sum::<f32>() / revs.len().max(1) as f32,
    );
    let mut coast = [(0, 0.0, 0.0); 2];
    for (i, down) in [0, down].into_iter().enumerate() {
        // (back up to 90 km/h in the top gear, then down `down` and off the gas)
        while g.vehs[t].gear < top {
            g.players[0].input.f = 0.0;
            g.players[0].input.ups += 1;
            g.step();
        }
        hold(&mut g, t, 90.0, 0.0, (4.0 / DT) as usize);
        for _ in 0..down {
            g.players[0].input.f = 0.0;
            g.players[0].input.downs += 1;
            g.step();
            g.step();
        }
        g.players[0].input.f = 0.0;
        g.step();
        let (at, from) = (g.vehs[t].revs, forward(&g, t) * 3.6);
        for _ in 0..(3.0 / DT) as usize {
            g.players[0].input.f = 0.0;
            g.step();
        }
        coast[i] = (g.vehs[t].gear, at, from - forward(&g, t) * 3.6);
    }
    Gears {
        t60,
        t90,
        shifts,
        presses,
        cruise,
        coast,
    }
}

/// The 18-speed, loaded (D-112 addition): it pulls away in its fourth (the last it pulls away
/// in) and stalls trying in its fifth, as a car pulls away in second and stalls in third (D-96).
#[test]
fn the_eighteen_speed_pulls_away_low_and_stalls_high() {
    let try_in = |gear: i32| {
        let (mut g, t, _) = on_the_floor("semi", true);
        aboard(&mut g, t);
        while g.vehs[t].gear < gear {
            g.players[0].input.f = 0.0;
            g.players[0].input.ups += 1;
            g.step();
        }
        for _ in 0..(4.0 / DT) as usize {
            g.players[0].input.f = 1.0;
            g.step();
        }
        (
            g.vehs[t].gear,
            forward(&g, t) * 3.6,
            g.vehs[t].ign.running(),
        )
    };
    let (four, four_kmh, four_runs) = try_in(4);
    let (five, five_kmh, five_runs) = try_in(5);
    println!(
        "PULLING AWAY loaded, W held 4 s: in gear {four} {four_kmh:.1} km/h, running {four_runs}; in gear {five} {five_kmh:.1} km/h, running {five_runs}"
    );
    assert!(four == 4 && four_runs && four_kmh > 5.0);
    assert!(five == 5 && !five_runs && five_kmh < 2.0);
}

/// Every gear of every vehicle file has its number on the dash (the page's `GLYPHS`): the
/// 18-speed's to 18 (D-112 addition).
#[test]
fn every_gear_has_its_number_on_the_dash() {
    let page = std::fs::read_to_string(repo_root().join("crates/play/web/index.html")).unwrap();
    let line = page
        .lines()
        .find(|l| l.starts_with("const GLYPHS = ["))
        .expect("the page's GLYPHS");
    let mut most = 0;
    for f in std::fs::read_dir(repo_root().join("vehicles")).unwrap() {
        let path = f.unwrap().path();
        if path.extension().is_some_and(|e| e == "toml") {
            let file = vehicle::load(&path).unwrap();
            for gear in 1..=file.gearbox.ratios.len() {
                assert!(
                    line.contains(&format!("'{gear}'")),
                    "{path:?}: no {gear} on the dash"
                );
                most = most.max(gear);
            }
        }
    }
    println!("DASH every file's gears have their numbers, up to {most}");
    assert_eq!(most, 18);
}

#[test]
#[ignore = "a measure: through the gears, loaded and alone, one at a time and two at a time"]
fn semi_gears() {
    let low = std::env::var("SEMI_FROM")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    let down = std::env::var("SEMI_DOWN")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    for trailer in [true, false] {
        for (from, skip) in [(1, false), (low, false), (low, true)] {
            if from == 1 && skip {
                continue;
            }
            let r = through_the_gears(trailer, from, skip, down);
            println!(
                "GEARS {}, from gear {from}, {}: 0 to 60 km/h {:?} s, to 90 {:?} s in {} shifts ({} presses); at 90 km/h in gear {} {:.0} rpm; off the gas 3 s in gear {} from {:.0} rpm lost {:.1} km/h, in gear {} from {:.0} rpm lost {:.1}",
                if trailer { "loaded" } else { "alone" },
                if skip {
                    "two at a time"
                } else {
                    "one at a time"
                },
                r.t60,
                r.t90,
                r.shifts,
                r.presses,
                r.cruise.0,
                r.cruise.1,
                r.coast[0].0,
                r.coast[0].1,
                r.coast[0].2,
                r.coast[1].0,
                r.coast[1].1,
                r.coast[1].2,
            );
        }
    }
}

/// Full lock left at a crawl (1st, about 6 km/h) for 25 s: the diameter of the path of the
/// tractor's middle and of the trailer's tail's middle (m).
fn turning(model: &'static str, trailer: bool) -> (f32, Option<f32>) {
    let (mut g, slot, tr) = on_the_floor(model, trailer);
    aboard(&mut g, slot);
    let (mut a, mut b) = (Vec::new(), Vec::new());
    for t in 0..(25.0 / DT) as usize {
        let f = if forward(&g, slot) * 3.6 < 6.0 {
            1.0
        } else {
            0.0
        };
        g.players[0].input.f = f;
        g.players[0].input.s = -1.0;
        g.step();
        if t > 300 {
            a.push(at(&g, slot));
            if let Some(r) = tr {
                let (p, q) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
                b.push(p + q * Vec3::new(0.0, 0.0, -8.0));
            }
        }
    }
    let span = |pts: &[Vec3]| {
        let mut most = 0.0f32;
        for i in (0..pts.len()).step_by(7) {
            for j in (i..pts.len()).step_by(7) {
                most = most.max((pts[i] - pts[j]).with_y(0.0).length());
            }
        }
        most
    };
    (span(&a), tr.map(|_| span(&b)))
}

#[test]
#[ignore = "a measure: the tightest turn"]
fn semi_turning() {
    for (model, trailer) in [
        ("semi", true),
        ("semi", false),
        ("dually", false),
        ("sedan", false),
    ] {
        let (a, b) = turning(model, trailer);
        println!(
            "TURN {model}{}: full lock at 6 km/h, its middle's circle {a:.1} m across; the trailer's tail's {b:?}",
            if model == "semi" && !trailer {
                " alone"
            } else {
                ""
            }
        );
    }
}

/// At 60 km/h, the wheel `s` left for 1.2 s then right for 1.2 s, then straight 4 s: the most the
/// tractor's middle and the trailer's tail moved across (m), the most articulation (deg), and
/// whether it stayed upright.
fn lane_change(s: f32) -> (f32, f32, f32, bool) {
    let (mut g, t, tr) = on_the_floor("semi", true);
    let r = tr.unwrap();
    aboard(&mut g, t);
    up_to(&mut g, t, 60.0, 120.0);
    hold(&mut g, t, 60.0, 0.0, 120);
    let x0 = at(&g, t).x;
    let tail = |g: &Game| {
        let (p, q) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
        p + q * Vec3::new(0.0, 0.0, -8.0)
    };
    let x0r = tail(&g).x;
    let (mut most_t, mut most_r, mut most_a, mut upright) = (0.0f32, 0.0f32, 0.0f32, true);
    for k in 0..(6.4 / DT) as usize {
        let secs = k as f32 * DT;
        let steer = if secs < 1.2 {
            -s
        } else if secs < 2.4 {
            s
        } else {
            0.0
        };
        hold(&mut g, t, 60.0, steer, 1);
        most_t = most_t.max((at(&g, t).x - x0).abs());
        most_r = most_r.max((tail(&g).x - x0r).abs());
        most_a = most_a.max(articulation(&g, t, r).abs());
        upright &= g.tilt(seats::Car::Jolt(r)) < 45.0 && g.tilt(seats::Car::Jolt(t)) < 45.0;
    }
    (most_t, most_r, most_a, upright)
}

#[test]
#[ignore = "a measure: a lane change at 60 km/h, the trailer's swing"]
fn semi_lane_change() {
    for s in [0.15, 0.3] {
        let (a, b, c, up) = lane_change(s);
        println!(
            "LANE at 60 km/h, the wheel {s} each way 1.2 s: the tractor's middle {a:.2} m across at most, the trailer's tail {b:.2} m, articulation {c:.1}° at most, upright {up}"
        );
    }
}

/// At `kmh`, the wheel at `s` 1.5 s, then (`hand`) the hand brake or S held 5 s with the wheel
/// held: the most articulation (deg), and whether either rolled past 45°.
fn hard_brake_in_turn(kmh: f32, s: f32, hand: bool) -> (f32, bool) {
    let (mut g, t, tr) = on_the_floor("semi", true);
    let r = tr.unwrap();
    aboard(&mut g, t);
    up_to(&mut g, t, kmh, 120.0);
    hold(&mut g, t, kmh, s, 90);
    let mut most = 0.0f32;
    let mut rolled = false;
    for _ in 0..300 {
        let p = &mut g.players[0];
        p.input.s = s;
        p.input.f = if hand { 0.0 } else { -1.0 };
        p.input.hb = hand;
        g.step();
        most = most.max(articulation(&g, t, r).abs());
        rolled |= g.tilt(seats::Car::Jolt(r)) > 45.0 || g.tilt(seats::Car::Jolt(t)) > 45.0;
    }
    (most, rolled)
}

/// The hand brake pulled at 50 km/h in a gentle turn locks the tractor's drive axles, and the
/// trailer, rolling on, folds it to the joint's stop; S in the same turn keeps it straight.
#[test]
fn the_hand_brake_jackknifes_it_and_the_pedal_does_not() {
    let (hand, rolled_hand) = hard_brake_in_turn(50.0, 0.2, true);
    let (pedal, rolled_pedal) = hard_brake_in_turn(50.0, 0.2, false);
    println!(
        "JACKKNIFE at 50 km/h, the wheel 0.2: the hand brake {hand:.1}° (rolled {rolled_hand}), S {pedal:.1}° (rolled {rolled_pedal})"
    );
    assert!(hand > 60.0, "the hand brake folded it only {hand:.1}°");
    assert!(pedal < 30.0, "S folded it {pedal:.1}°");
    assert!(!rolled_hand && !rolled_pedal);
}

#[test]
#[ignore = "a measure: braking hard in a turn, how often it jackknifes"]
fn semi_jackknife() {
    let mut runs = Vec::new();
    for hand in [false, true] {
        for kmh in [50.0, 70.0] {
            for s in [0.1, 0.2, 0.3] {
                let (a, rolled) = hard_brake_in_turn(kmh, s, hand);
                println!(
                    "JACKKNIFE {} at {kmh} km/h, the wheel {s}: articulation {a:.1}° at most, rolled {rolled}",
                    if hand { "the hand brake" } else { "S" }
                );
                runs.push((hand, a, rolled));
            }
        }
    }
    for hand in [false, true] {
        let of: Vec<_> = runs.iter().filter(|r| r.0 == hand).collect();
        println!(
            "JACKKNIFE {}: past 45° in {} of {}, rolled in {}",
            if hand { "the hand brake" } else { "S" },
            of.iter().filter(|r| r.1 > 45.0).count(),
            of.len(),
            of.iter().filter(|r| r.2).count()
        );
    }
}

/// At `kmh` held, the wheel at `s` for 6 s: whether it rolled over (either past 45°), the most
/// the trailer leaned (deg), and the sideways pull of its turn before (v²/r, g).
fn steady_turn(kmh: f32, s: f32) -> (bool, f32, f32) {
    let (mut g, t, tr) = on_the_floor("semi", true);
    let r = tr.unwrap();
    aboard(&mut g, t);
    up_to(&mut g, t, kmh, 120.0);
    hold(&mut g, t, kmh, 0.0, 60);
    let (mut rolled, mut lean, mut pull) = (false, 0.0f32, 0.0f32);
    for k in 0..(6.0 / DT) as usize {
        hold(&mut g, t, kmh, s, 1);
        let tilt = g.tilt(seats::Car::Jolt(r));
        lean = lean.max(tilt);
        rolled |= tilt > 45.0 || g.tilt(seats::Car::Jolt(t)) > 45.0;
        if !rolled && k > 120 {
            let b = g.world.body(g.vehs[t].built.chassis).unwrap();
            let v = Vec3::from(b.linear_velocity()).with_y(0.0);
            let w = Vec3::from(b.angular_velocity()).y;
            pull = pull.max(v.length() * w.abs() / 9.81);
        }
    }
    (rolled, lean, pull)
}

#[test]
#[ignore = "a measure: the speed it rolls over at in a steady turn"]
fn semi_rollover() {
    for s in [0.3, 0.6] {
        for kmh in [30.0, 40.0, 50.0, 60.0, 70.0] {
            let (rolled, lean, pull) = steady_turn(kmh, s);
            println!(
                "ROLL the wheel {s} at {kmh} km/h: rolled {rolled}, the trailer leaned {lean:.1}° at most, the turn's pull {pull:.2} g at most before"
            );
        }
    }
}

/// A sedan at 50 km/h into the middle of the parked trailer's left side: the trailer's move
/// (m) and turn (deg), the sedan's speed 1 s after (km/h, along its first way) and what tore off
/// it, and the joint's most (kN).
#[test]
#[ignore = "a measure: a sedan at 50 km/h into the trailer's side"]
fn semi_t_boned() {
    let (mut g, t, tr) = on_the_floor("semi", true);
    let r = tr.unwrap();
    let car = g.vehs.iter().position(|v| v.model == "sedan").unwrap();
    let (rp, rq) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
    let side = rq * Vec3::X;
    let start = rp + side * 9.0;
    let group = g.vehs[car].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(car);
    let toward = -side;
    let heading = toward.x.atan2(toward.z).to_degrees();
    g.spawn_vehicle(
        "sedan",
        file,
        group,
        start.with_y(0.0),
        heading,
        false,
        None,
    )
    .unwrap();
    // (rolling, not skidding on its parked hand brake)
    g.vehs[car].ign.parked = false;
    for _ in 0..30 {
        g.step();
    }
    let panels0 = g.vehs[car]
        .built
        .panels
        .iter()
        .filter(|p| p.weld.is_some())
        .count();
    let v = toward * 50.0 / 3.6;
    let ids: Vec<BodyId> = std::iter::once(g.vehs[car].built.chassis)
        .chain(g.vehs[car].built.panels.iter().map(|p| p.body))
        .collect();
    for b in ids {
        if let Ok(mut b) = g.world.body_mut(b) {
            let _ = b.set_linear_velocity(v.into());
        }
    }
    let before = (rp, rq);
    for _ in 0..120 {
        g.step();
    }
    let (rp2, rq2) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
    let moved = (rp2 - before.0).with_y(0.0).length();
    let turned = (rq2 * before.1.inverse()).to_axis_angle().1.to_degrees();
    let b = g.world.body(g.vehs[car].built.chassis).unwrap();
    let after = Vec3::from(b.linear_velocity()).dot(toward) * 3.6;
    // (how far its middle got toward the trailer's middle line: the box is 1.3 m each side)
    let reached = (at(&g, car) - rp2).with_y(0.0).dot(-toward);
    let torn = panels0
        - g.vehs[car]
            .built
            .panels
            .iter()
            .filter(|p| p.weld.is_some())
            .count();
    let h = g.hitch_of(t).unwrap();
    println!(
        "T-BONE a sedan at 50 km/h into the trailer's side: the trailer moved {moved:.3} m and turned {turned:.2}°; the sedan 1 s after at {after:.1} km/h along its way, its middle {reached:.2} m from the trailer's middle line, {torn} of its {panels0} pieces off; the joint's most {:.0} kN, hitched {}",
        h.most / 1000.0,
        h.joint.is_some()
    );
}

/// The rig at `kmh` into a wall (static, 12 m wide, 4 m tall) standing 6 m ahead of its
/// bumper: the joint's most force over the crash (kN, averaged as it is judged), whether the
/// trailer stayed hitched, the tractor's pieces torn off, and whether the driver is still in.
fn into_wall(kmh: f32) -> (f32, bool, usize, bool) {
    let (mut g, t, _) = on_the_floor("semi", true);
    aboard(&mut g, t);
    up_to(&mut g, t, kmh, 120.0);
    let (p, q) = pose(&g.world, g.vehs[t].built.chassis).unwrap();
    let fwd = (q * Vec3::Z).with_y(0.0).normalize();
    let wall = p.with_y(2.0) + fwd * (4.1 + 6.0 + 1.0);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(6.0, 2.0, 1.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(wall.x, wall.y, wall.z))
                .rotation(Quat::from_rotation_y(fwd.x.atan2(fwd.z)).into())
                .friction(0.8),
        )
        .unwrap();
    let pieces = g.vehs[t]
        .built
        .panels
        .iter()
        .filter(|p| p.weld.is_some())
        .count();
    if let Some(h) = g.hitches.iter_mut().find(|h| h.tractor == t) {
        h.most = 0.0;
    }
    for _ in 0..240 {
        hold(&mut g, t, kmh, 0.0, 1);
    }
    let left = g.vehs[t]
        .built
        .panels
        .iter()
        .filter(|p| p.weld.is_some())
        .count();
    let h = g.hitch_of(t);
    (
        h.map_or(f32::NAN, |h| h.most / 1000.0),
        h.is_some_and(|h| h.joint.is_some()),
        pieces - left,
        g.vehs[t].driver.is_some(),
    )
}

/// Into a wall at 15 km/h the trailer stays hitched; at 50 km/h it tears off.
#[test]
fn a_hard_crash_tears_the_trailer_off() {
    let (light, held, _, _) = into_wall(15.0);
    let (hard, kept, _, _) = into_wall(50.0);
    println!(
        "WALL at 15 km/h the joint's most {light:.0} kN, hitched {held}; at 50 km/h {hard:.0} kN, hitched {kept} (it lets go past {:.0} kN)",
        crate::semi::HITCH_BREAKS / 1000.0
    );
    assert!(held && light < 0.7 * crate::semi::HITCH_BREAKS / 1000.0);
    assert!(!kept && hard > 1.15 * crate::semi::HITCH_BREAKS / 1000.0);
}

#[test]
#[ignore = "a measure: the rig into a wall, whether the trailer tears off"]
fn semi_wall() {
    for kmh in [15.0, 30.0, 50.0] {
        let (most, hitched, torn, inside) = into_wall(kmh);
        println!(
            "WALL the rig at {kmh} km/h into a wall: the joint's most {most:.0} kN, hitched {hitched}; {torn} of the tractor's pieces off, the driver in {inside}"
        );
    }
}

/// The step's cost: 10 s of the town with the rig parked, then driven (W, the wheel half over
/// after 3 s), against the same with the rig taken away; mean ms a step, CPU of this thread.
#[test]
#[ignore = "a measure: the step's cost with the 18-wheeler driven"]
fn semi_step_cost() {
    let run = |rig: bool, driven: bool| -> f64 {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        let t = g.vehs.iter().position(|v| v.model == "semi").unwrap();
        let r = g.vehs.iter().position(|v| v.model == "trailer").unwrap();
        if !rig {
            g.despawn_vehicle(r);
            g.despawn_vehicle(t);
        } else if driven {
            aboard(&mut g, t);
        }
        for _ in 0..60 {
            g.step();
        }
        let t0 = std::time::Instant::now();
        let n = 600;
        for k in 0..n {
            if rig && driven {
                let s = if k > 180 { -0.5 } else { 0.0 };
                let f = if forward(&g, t) * 3.6 < 25.0 {
                    1.0
                } else {
                    0.0
                };
                drive_tick(&mut g, t, f, s);
            } else {
                g.step();
            }
        }
        t0.elapsed().as_secs_f64() * 1000.0 / n as f64
    };
    let none = run(false, false);
    let parked = run(true, false);
    let driven = run(true, true);
    println!(
        "STEP the town without the rig {none:.2} ms a step, with it parked {parked:.2}, with it driven {driven:.2} (wall clock, LAB_JOBS as set)"
    );
}

#[test]
#[ignore = "a trace: pulling away and up through the gears"]
fn pace_trace() {
    let trailer = std::env::var("RIG_ALONE").is_err();
    let (mut g, t, tr) = on_the_floor("semi", trailer);
    aboard(&mut g, t);
    for k in 0..(60.0 / DT) as usize {
        drive_tick(&mut g, t, 1.0, 0.0);
        let fine = std::env::var("RIG_FINE")
            .ok()
            .and_then(|v| v.parse::<f32>().ok());
        let every = if fine.is_some_and(|f| (k as f32 * DT - f).abs() < 4.0) {
            6
        } else {
            60
        };
        if k % every == 0 {
            let v = &g.vehs[t];
            if let Some(r) = tr {
                let b = g.world.body(g.vehs[r].built.chassis).unwrap();
                let w = Vec3::from(b.angular_velocity());
                let tb = g.world.body(g.vehs[t].built.chassis).unwrap();
                let tw = Vec3::from(tb.angular_velocity());
                println!(
                    "FINE {:.2} s: {} trailer tilt {:.1} spin ({:.2}, {:.2}, {:.2}); tractor spin ({:.2}, {:.2}, {:.2}); input brake {:.2}, steer {:.3}, gas {:.2}; joint most {:.0}",
                    k as f32 * DT,
                    match g.players[0].mode {
                        Mode::Drive { .. } => "driving",
                        Mode::Thrown { .. } => "THROWN",
                        _ => "other",
                    },
                    g.tilt(seats::Car::Jolt(r)),
                    w.x,
                    w.y,
                    w.z,
                    tw.x,
                    tw.y,
                    tw.z,
                    v.built.input.brake,
                    v.built.input.right,
                    v.built.input.forward,
                    g.hitch_of(t).map_or(0.0, |h| h.most / 1000.0)
                );
            }
            println!(
                "PACE {:.0} s: {:.1} km/h, gear {}, revs {:.0}, road {:.0}, run {:?}, tilt {:.1}, articulation {:.1}, x {:.2}",
                k as f32 * DT,
                forward(&g, t) * 3.6,
                v.gear,
                v.revs,
                g.turned_revs(seats::Car::Jolt(t), v.gear),
                v.ign.run,
                g.tilt(seats::Car::Jolt(t)),
                tr.map_or(0.0, |r| articulation(&g, t, r)),
                at(&g, t).x - 1000.0
            );
            if k % 300 == 60 {
                if let Ride::Car(id) = g.vehs[t].built.vehicle {
                    let c = g.world.vehicle(id).unwrap();
                    let ws: Vec<String> = (0..c.wheel_count())
                        .filter_map(|i| c.wheel(i))
                        .map(|w| {
                            format!(
                                "{:.2}/{:.0}/{}",
                                w.angular_velocity * 0.52,
                                w.longitudinal_lambda / DT,
                                w.contact.is_some() as u8
                            )
                        })
                        .collect();
                    println!("WHEELS (rim m/s / N along / down): {}", ws.join(" "));
                }
                for s in [Some(t), tr].into_iter().flatten() {
                    let v = &g.vehs[s];
                    let mut low: Vec<(f32, String)> = v
                        .built
                        .panels
                        .iter()
                        .filter_map(|p| {
                            let spec = v.file.panels.iter().find(|q| q.id == p.id)?;
                            let (c, q) = pose(&g.world, p.body)?;
                            let h = Vec3::from(spec.size) / 2.0;
                            let lowest = [-1.0f32, 1.0]
                                .iter()
                                .flat_map(|&x| [-1.0f32, 1.0].map(move |y| (x, y)))
                                .flat_map(|(x, y)| [-1.0f32, 1.0].map(move |z| Vec3::new(x, y, z)))
                                .map(|k| (c + q * (k * h)).y)
                                .fold(f32::MAX, f32::min);
                            Some((lowest, p.id.clone()))
                        })
                        .collect();
                    low.sort_by(|a, b| a.0.total_cmp(&b.0));
                    println!("LOWEST {}: {:?}", v.model, &low[..low.len().min(3)]);
                }
                if let Some(r) = tr {
                    if let Ride::Car(id) = g.vehs[r].built.vehicle {
                        let c = g.world.vehicle(id).unwrap();
                        let ws: Vec<String> = (0..c.wheel_count())
                            .filter_map(|i| c.wheel(i))
                            .map(|w| {
                                format!(
                                    "{:.2}/{:.0}/{}",
                                    w.angular_velocity * 0.52,
                                    w.longitudinal_lambda / DT,
                                    w.contact.is_some() as u8
                                )
                            })
                            .collect();
                        println!(
                            "TRAILER WHEELS: {}; its input {:?}, gear {}",
                            ws.join(" "),
                            g.vehs[r].built.input,
                            c.current_gear()
                        );
                    }
                }
            }
        }
    }
}

#[test]
#[ignore = "a trace: what kicks the tractor in roll"]
fn kick_trace() {
    let (mut g, t, _) = on_the_floor("semi", true);
    aboard(&mut g, t);
    let mut last = Vec3::ZERO;
    for k in 0..(30.0 / DT) as usize {
        drive_tick(&mut g, t, 1.0, 0.0);
        let b = g.world.body(g.vehs[t].built.chassis).unwrap();
        let w = Vec3::from(b.angular_velocity());
        let dw = (w - last).length();
        last = w;
        if dw > 0.4 {
            if let Ride::Car(id) = g.vehs[t].built.vehicle {
                let c = g.world.vehicle(id).unwrap();
                let ws: Vec<String> = (0..c.wheel_count())
                    .filter_map(|i| c.wheel(i))
                    .map(|w| {
                        format!(
                            "{:.2}{}{:.0}",
                            w.suspension_length,
                            if w.hit_hard_point { "!" } else { "" },
                            w.suspension_lambda / DT / 1000.0
                        )
                    })
                    .collect();
                println!(
                    "KICK {:.2} s: spin jumped {dw:.2} to {w:?}; gear {} revs {:.0}; wheels (length, ! hard, kN): {}",
                    k as f32 * DT,
                    g.vehs[t].gear,
                    g.vehs[t].revs,
                    ws.join(" ")
                );
            }
        }
    }
}

#[test]
#[ignore = "a trace: the rig's momentum against its tyres' push"]
fn momentum_trace() {
    let (mut g, t, tr) = on_the_floor("semi", true);
    let r = tr.unwrap();
    aboard(&mut g, t);
    let bodies = |g: &Game| -> Vec<BodyId> {
        [t, r]
            .iter()
            .flat_map(|&s| {
                std::iter::once(g.vehs[s].built.chassis)
                    .chain(
                        g.vehs[s]
                            .built
                            .panels
                            .iter()
                            .filter(|p| p.weld.is_some())
                            .map(|p| p.body),
                    )
                    .chain(g.vehs[s].seat.as_ref().map(|q| q.body))
            })
            .collect()
    };
    let momentum = |g: &Game| -> Vec3 {
        bodies(g)
            .iter()
            .filter_map(|&b| {
                g.world
                    .body(b)
                    .ok()
                    .map(|b| Vec3::from(b.linear_velocity()) * b.mass().unwrap_or(0.0))
            })
            .sum()
    };
    let push = |g: &Game| -> f32 {
        [t, r]
            .iter()
            .map(|&s| match g.vehs[s].built.vehicle {
                Ride::Car(id) => g.world.vehicle(id).map_or(0.0, |c| {
                    (0..c.wheel_count())
                        .filter_map(|i| c.wheel(i))
                        .map(|w| w.longitudinal_lambda / DT)
                        .sum::<f32>()
                }),
                Ride::Bike(_) => 0.0,
                Ride::Tracked(_) => 0.0,
            })
            .sum()
    };
    let mut last = momentum(&g);
    let mut pushes = 0.0f32;
    for k in 1..=(50.0 / DT) as usize {
        drive_tick(&mut g, t, 1.0, 0.0);
        pushes += push(&g) * DT;
        if k % 300 == 0 {
            let now = momentum(&g);
            let mass: f32 = bodies(&g)
                .iter()
                .filter_map(|&b| g.world.body(b).ok().and_then(|b| b.mass()))
                .sum();
            println!(
                "MOMENTUM {:.0} s: {:.1} km/h, gear {}; the rig's {:.0} kg: its momentum along changed {:.0} N·s in 5 s ({:.0} N), its tyres pushed {:.0} N·s ({:.0} N)",
                k as f32 * DT,
                forward(&g, t) * 3.6,
                g.vehs[t].gear,
                mass,
                now.z - last.z,
                (now.z - last.z) / 5.0,
                pushes,
                pushes / 5.0
            );
            last = now;
            pushes = 0.0;
        }
    }
}
