//! The junk yard (D-147): its stock, its crane, its press, the tow truck at work; the measures are
//! ignored and print (`JUNK ...`); the tests assert.

use super::*;
use crate::junk::{DROPS, Dest, Move, PressStep, Step, TABLE, Wreck};
use crate::tests::smart::{clear, put};

fn steps(g: &mut Game, secs: f32) {
    for _ in 0..(secs / DT).round() as usize {
        g.step();
    }
}

/// The town of 1987 with one player at `at`, the horde taken away, the tow trucks on (`tow`
/// of them); stepped once (the yard and the trucks made).
pub(crate) fn yard_town(tow: f32, at: Vec3) -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.tow.on = tow > 0.0;
    g.settings.set_for_test(settings::K::TowTrucks, tow);
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    clear(&mut g);
    put(&mut g, at);
    g.step();
    g
}

/// A fresh `model` at `at` facing `heading` degrees, parked; its slot.
pub(crate) fn car_at(g: &mut Game, model: &'static str, at: Vec3, heading: f32) -> usize {
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    let group = g.vehs.len() as u32 + 1;
    let floor = g.floor_at(at.x, at.z, 3.0);
    g.spawn_vehicle(model, file, group, at.with_y(floor), heading, false, None)
        .unwrap()
}

/// Car `slot` wrecked as a crash wrecks one: its engine torn out (it lies under it).
pub(crate) fn wreck(g: &mut Game, slot: usize) {
    let v = &mut g.vehs[slot];
    if let Some(p) = v.built.panels.iter_mut().find(|p| p.id == "engine") {
        p.detach(&mut g.world);
    }
}

/// Far from the yard (the player's place for these).
pub(crate) const AWAY: Vec3 = Vec3::new(-15.0, 0.0, 10.0);

/// Every probe while building: where things stand.
#[test]
#[ignore]
fn junk_probe() {
    let mut g = yard_town(1.0, AWAY);
    steps(&mut g, 3.0);
    println!(
        "JUNK places {} taken {} hulks {} awake {}",
        g.junk.slots.len(),
        g.junk.taken(),
        g.junk.hulks.len(),
        g.junk
            .hulks
            .iter()
            .filter(|h| g.world.body(h.body).is_ok_and(|b| b.is_active()))
            .count()
    );
    for (i, h) in g.junk.hulks.iter().enumerate() {
        let p = g.body_at(h.body);
        println!(
            "JUNK hulk {i} {} at ({:.2}, {:.2}, {:.2}) high {:.2} {:.0} kg",
            h.model, p.x, p.y, p.z, h.high, h.mass
        );
    }
}

/// The yard stocked mostly but not completely full (the owner's words), its hulks lying still on
/// the ground and on each other two high, each in its place.
#[test]
fn the_junk_yard_is_mostly_but_not_completely_full() {
    let mut g = yard_town(0.0, AWAY);
    steps(&mut g, 6.0);
    let taken = g.junk.taken();
    let n = g.junk.slots.len();
    let mut asleep = 0;
    let mut worst = 0.0f32;
    for s in &g.junk.slots {
        if let Some((Wreck::Hulk(h), _)) = s.holds {
            let hk = &g.junk.hulks[h];
            let p = g.body_at(hk.body);
            let off = (p.with_y(0.0) - Vec3::new(s.at[0], 0.0, s.at[1])).length();
            worst = worst.max(off);
            if g.world.body(hk.body).is_ok_and(|b| !b.is_active()) {
                asleep += 1;
            }
        }
    }
    println!(
        "JUNK stocked {taken} of {n}, {asleep} asleep after 6 s, the farthest {worst:.2} m from its place"
    );
    assert!(taken * 10 >= n * 7 && taken < n, "{taken} of {n}");
    assert!(worst < 1.0, "a hulk {worst:.2} m from its place");
    assert!(asleep * 10 >= taken * 9, "{asleep} of {taken} asleep");
}

/// The crane takes a hulk from its place to the press's table, the press pushes it in and crushes
/// it flat, and it is destroyed: measured, the time and the most the platen bore.
#[test]
fn the_press_crushes_a_hulk_flat_and_it_is_destroyed() {
    let mut g = yard_town(0.0, AWAY);
    steps(&mut g, 3.0);
    // (one with nothing on it)
    let i = (0..g.junk.slots.len())
        .find(|&k| {
            g.junk.slots[k].holds.is_some()
                && !g
                    .junk
                    .slots
                    .iter()
                    .any(|s| s.under == Some(k) && s.holds.is_some())
        })
        .unwrap();
    let Some((w, _)) = g.junk.slots[i].holds else {
        panic!()
    };
    let Wreck::Hulk(h) = w else { panic!() };
    let (model, mass, high0) = (
        g.junk.hulks[h].model,
        g.junk.hulks[h].mass,
        g.junk.hulks[h].high0,
    );
    g.crane_start(Move {
        what: w,
        to: Dest::Press,
    });
    let t0 = g.tick;
    let mut on_table = None;
    let mut pressed = None;
    for _ in 0..(240.0 / DT) as usize {
        g.step();
        let p = g.junk.press.as_ref().unwrap();
        if on_table.is_none() && matches!(p.step, PressStep::Push(_)) {
            on_table = Some((g.tick - t0) as f32 * DT);
            let at = g.body_at(g.junk.hulks[h].body);
            println!(
                "JUNK on the table at ({:.2}, {:.2}), the table at {:?}",
                at.x, at.z, TABLE
            );
        }
        if pressed.is_none() && p.crushed > 0 {
            pressed = Some((g.tick - t0) as f32 * DT);
        }
        if pressed.is_some() && g.junk.hulks[h].gone && p.step == PressStep::Open {
            break;
        }
    }
    let p = g.junk.press.as_ref().unwrap();
    println!(
        "JUNK a {model} of {mass:.0} kg, {high0:.2} m high: on the table {on_table:?} s, crushed at {pressed:?} s, {:?} s pressing, the most borne {:?} N, now {:.2} m high, destroyed {}",
        p.times, p.forces, g.junk.hulks[h].high, g.junk.hulks[h].gone
    );
    assert_eq!(p.crushed, 1);
    assert!(g.junk.hulks[h].high <= crate::junk::BLOCK + 0.01);
    assert!(g.junk.hulks[h].gone);
    assert!(g.junk.slots[i].holds.is_none());
}

/// A car brought to the drop: a wreck goes to a free place, one that runs to the runners' row.
#[test]
fn the_crane_puts_a_wreck_in_its_place_and_a_runner_in_the_row() {
    let mut g = yard_town(0.0, AWAY);
    steps(&mut g, 2.0);
    let [dx, dz] = DROPS[0];
    let car = car_at(&mut g, "sedan", Vec3::new(dx, 0.0, dz), 90.0);
    wreck(&mut g, car);
    let wreck = car;
    steps(&mut g, 1.0);
    assert!(g.wrecked(wreck));
    g.junk.dropped.push(wreck);
    let t0 = g.tick;
    let mut placed = None;
    for _ in 0..(150.0 / DT) as usize {
        g.step();
        let c = g.junk.crane.as_ref().unwrap();
        if c.moves >= 1 && c.step == Step::Idle {
            placed = Some((g.tick - t0) as f32 * DT);
            break;
        }
    }
    let slot = g
        .junk
        .slots
        .iter()
        .position(|s| s.holds.is_some_and(|h| h.0 == Wreck::Veh(wreck)));
    let at = g.body_at(g.vehs[wreck].built.chassis);
    println!(
        "JUNK the wreck placed after {placed:?} s in place {slot:?}, at ({:.2}, {:.2}, {:.2})",
        at.x, at.y, at.z
    );
    let slot = slot.expect("a place");
    let s = &g.junk.slots[slot];
    assert!((at.with_y(0.0) - Vec3::new(s.at[0], 0.0, s.at[1])).length() < 1.0);
    let lost = g.vehs[wreck]
        .built
        .panels
        .iter()
        .filter(|p| p.weld.is_none())
        .count();
    println!(
        "JUNK its panels off {lost} of {}",
        g.vehs[wreck].built.panels.len()
    );
    // a runner
    let runner = car_at(&mut g, "hatch", Vec3::new(dx, 0.0, dz), 90.0);
    steps(&mut g, 1.0);
    g.junk.dropped.push(runner);
    let t0 = g.tick;
    for _ in 0..(150.0 / DT) as usize {
        g.step();
        let c = g.junk.crane.as_ref().unwrap();
        if c.moves >= 2 && c.step == Step::Idle {
            break;
        }
    }
    let at = g.body_at(g.vehs[runner].built.chassis);
    println!(
        "JUNK the runner after {:.1} s at ({:.2}, {:.2}, {:.2}), row {:?}",
        (g.tick - t0) as f32 * DT,
        at.x,
        at.y,
        at.z,
        g.junk.runners
    );
    assert!(g.junk.runners.contains(&Some(runner)));
}

/// A place in a lane of a street: street `line` along x (`along_x`) or z, `v` along it, `across` m off
/// its middle (toward +z, or +x), on its line where it bends (D-180), and the heading along it
/// (degrees, 0 along +z), the other way when `back`.
pub(crate) fn on_street(
    g: &Game,
    along_x: bool,
    line: usize,
    v: f32,
    across: f32,
    back: bool,
) -> (Vec3, f32) {
    let (at, way) = city::streets::street_point(
        &g.city.street_bends,
        &g.city.streets,
        along_x,
        line,
        v,
        across,
    );
    let way = if back { -way } else { way };
    (at, way.x.atan2(way.z).to_degrees())
}

/// The tow truck finds three wrecks in the streets one after another, hooks each, tows it to the
/// yard and drops it there, and the crane takes each from the drop to a place, so the drops stay
/// clear for the next.
#[test]
fn the_tow_truck_tows_three_wrecks_to_the_yard() {
    let mut g = yard_town(1.0, AWAY);
    let mut cars = Vec::new();
    // (each in its lane of its street, 4 m off its middle, along its line where it bends, D-180: the
    // town's last street at x 80 and 60, the east main street at z 80)
    for (m, along_x, line, v, across, back) in [
        ("sedan", true, 3, 80.0, 4.0, false),
        ("wagon", true, 3, 60.0, -4.0, true),
        ("hatch", false, 2, 80.0, -4.0, false),
    ] {
        let (at, h) = on_street(&g, along_x, line, v, across, back);
        let car = car_at(&mut g, m, at, h);
        wreck(&mut g, car);
        cars.push(car);
    }
    let t0 = g.tick;
    let mut hooked: Vec<(usize, f32)> = Vec::new();
    let mut dropped: Vec<(usize, f32)> = Vec::new();
    let mut placed: Vec<(usize, f32)> = Vec::new();
    for _ in 0..(900.0 / DT) as usize {
        g.step();
        let secs = (g.tick - t0) as f32 * DT;
        for &c in &cars {
            if g.tow_hooked(c) && !hooked.iter().any(|h| h.0 == c) {
                hooked.push((c, secs));
            }
            // (brought in: at the drop, or the crane's already: the yard looks once a second, and
            // one dropped on the tick of its look is the crane's job before this loop sees it at
            // the drop, D-168)
            let brought = g.junk.dropped.contains(&c)
                || g.junk
                    .crane
                    .as_ref()
                    .is_some_and(|k| k.job.is_some_and(|m| m.what == Wreck::Veh(c)));
            if brought && !dropped.iter().any(|h| h.0 == c) {
                dropped.push((c, secs));
            }
            let set = g
                .junk
                .slots
                .iter()
                .any(|s| s.holds.is_some_and(|h| h.0 == Wreck::Veh(c)))
                && !g.junk.dropped.contains(&c)
                && g.junk
                    .crane
                    .as_ref()
                    .is_some_and(|k| k.job.is_none_or(|m| m.what != Wreck::Veh(c)));
            if set && !placed.iter().any(|h| h.0 == c) {
                placed.push((c, secs));
            }
        }
        if placed.len() == cars.len() {
            break;
        }
        if g.tick % 1800 == 0 || (std::env::var_os("TOW_TRACE").is_some() && g.tick % 300 == 0) {
            let t = &g.tow.trucks[0];
            let p = g.body_at(g.vehs[t.slot.unwrap()].built.chassis);
            println!(
                "JUNK {secs:.0} s: the truck at ({:.1}, {:.1}) {:?}, ahead {:?}, blocked {:.1}, left {:.1}",
                p.x,
                p.z,
                t.job,
                t.driver.ahead.map(|a| (a.what, a.dist, a.at)),
                t.driver.blocked(),
                t.driver.left
            );
        }
    }
    println!(
        "JUNK three wrecks: hooked {hooked:?}, dropped {dropped:?}, put in their places {placed:?} (slot, s)"
    );
    assert_eq!(dropped.len(), 3, "all three brought to the yard");
    assert_eq!(placed.len(), 3, "all three put in their places");
}

/// The measure: how many broken and abandoned cars one tow truck clears from the town's streets in
/// ten minutes: six wrecks and four cars left running, along the streets both ways, abandoned after
/// a minute (the world's `abandoned_after` set to 1). `cargo test -p play --release tow_ten_minutes
/// -- --ignored --nocapture`
#[test]
#[ignore = "a measure"]
fn tow_ten_minutes() {
    // (`TOWS=2` for both tow trucks)
    let tows = std::env::var("TOWS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0);
    let mut g = yard_town(tows, AWAY);
    g.settings.set_for_test(settings::K::AbandonedAfter, 1.0);
    let wrecks = [
        ("sedan", 80.0, 127.0, 90.0),
        ("wagon", -80.0, 119.0, -90.0),
        ("hatch", 37.0, 10.0, 0.0),
        ("sedan", 80.0, -37.0, -90.0),
        ("police", 127.0, -80.0, 180.0),
        ("mini", -45.0, -70.0, 0.0),
    ];
    let left = [
        ("hatch", -119.0, 80.0, 180.0),
        ("sedan", -80.0, -45.0, 90.0),
        ("wagon", 60.0, 45.0, 90.0),
        ("pickup", 119.0, 70.0, 180.0),
    ];
    let mut cars = Vec::new();
    for (m, x, z, h) in wrecks {
        let s = car_at(&mut g, m, Vec3::new(x, 0.0, z), h);
        wreck(&mut g, s);
        cars.push((s, m, true));
    }
    for (m, x, z, h) in left {
        let s = car_at(&mut g, m, Vec3::new(x, 0.0, z), h);
        cars.push((s, m, false));
    }
    steps(&mut g, 3.0);
    // (the ones left running were driven there: moved from where the world first had them)
    for &(s, _, w) in &cars {
        if !w {
            g.tow.first[s] = Some(Vec3::new(0.0, 0.0, -400.0));
        }
    }
    let t0 = g.tick;
    let mut dropped: Vec<(usize, f32)> = Vec::new();
    let mut hook_most = 0.0f32;
    let mut towing_kmh = 0.0f32;
    for _ in 0..(600.0 / DT) as usize {
        g.step();
        for &(s, _, _) in &cars {
            if g.junk.dropped.contains(&s) && !dropped.iter().any(|d| d.0 == s) {
                dropped.push((s, (g.tick - t0) as f32 * DT));
            }
        }
        let towing = g
            .tow
            .trucks
            .iter()
            .any(|t| matches!(t.job, crate::tow::Job::Tow(_) | crate::tow::Job::Lift(..)));
        if g.tick % 1800 == 0 || (towing && g.tick % 120 == 0) {
            for t in &g.tow.trucks {
                if let Some(slot) = t.slot {
                    let p = g.body_at(g.vehs[slot].built.chassis);
                    let job = format!("{:?}", t.job);
                    let goal = format!("{:?}", t.driver.goal);
                    println!(
                        "JUNK {:.0} s: a truck at ({:.0}, {:.0}) {} goal {}",
                        (g.tick - t0) as f32 * DT,
                        p.x,
                        p.z,
                        &job[..job.len().min(30)],
                        &goal[..goal.len().min(200)]
                    );
                }
            }
        }
        for t in &g.tow.trucks {
            if let (Some((j, _)), Some(slot)) = (t.hook, t.slot) {
                let f = g
                    .world
                    .constraint(j)
                    .map_or(0.0, |c| Vec3::from(c.total_lambda_position()).length() / DT);
                if f > 150_000.0 && f > hook_most {
                    let others: Vec<String> = g
                        .tow
                        .trucks
                        .iter()
                        .filter_map(|o| o.slot)
                        .map(|s| {
                            let q = g.body_at(g.vehs[s].built.chassis);
                            format!("({:.0}, {:.0})", q.x, q.z)
                        })
                        .collect();
                    println!(
                        "JUNK {:.1} s: the hook's pull {:.0} kN, its truck {:?}, the trucks at {others:?}",
                        (g.tick - t0) as f32 * DT,
                        f / 1000.0,
                        t.job
                    );
                }
                hook_most = hook_most.max(f);
                if matches!(t.job, crate::tow::Job::Tow(_)) {
                    let v = g
                        .world
                        .body(g.vehs[slot].built.chassis)
                        .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length() * 3.6);
                    towing_kmh = towing_kmh.max(v);
                }
            }
        }
    }
    let placed = cars
        .iter()
        .filter(|(s, _, _)| g.junk.held.contains(s))
        .count();
    for (s, m, w) in &cars {
        let p = g.body_at(g.vehs[*s].built.chassis);
        println!(
            "JUNK {m} (slot {s}, {}): dropped {:?}, now at ({:.0}, {:.0}), given up {}",
            if *w { "a wreck" } else { "left running" },
            dropped.iter().find(|d| d.0 == *s).map(|d| d.1),
            p.x,
            p.z,
            g.tow.given_up.contains(s)
        );
    }
    println!(
        "JUNK in ten minutes, {tows} tow truck(s): {} of {} brought to the yard (at {:?} s), {placed} set in its places or row by the crane; the hook's most {:.1} kN; towing at most {:.1} km/h; the press crushed {}",
        dropped.len(),
        cars.len(),
        dropped.iter().map(|d| d.1.round()).collect::<Vec<_>>(),
        hook_most / 1000.0,
        towing_kmh,
        g.junk.press.as_ref().map_or(0, |p| p.crushed)
    );
}

/// The measure: the tow truck's specifications on the far floor, at the wheel: its mass, from a
/// standstill flat out on its own and towing a sedan on its wheel-lift (0 to 30 and 50 km/h, the
/// most in 60 s), the hook's pull, and the stop from its top speed. `cargo test -p play --release
/// tow_specs -- --ignored --nocapture`
#[test]
#[ignore = "a measure"]
fn tow_specs() {
    let start = Vec3::new(1000.0, 0.0, -1400.0);
    let mut g = yard_town(1.0, AWAY);
    g.tow.trucks[0].job = crate::tow::Job::Told;
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 1500.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(start.x, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    let slot = g.place_tow(0, start, 0.0).expect("a tow truck");
    g.tow.trucks[0].job = crate::tow::Job::Told;
    g.tow.trucks[0].driver.set(crate::autodrive::Goal::Halt);
    steps(&mut g, 2.0);
    let v = &g.vehs[slot];
    let mass: f32 = std::iter::once(v.built.chassis)
        .chain(v.built.panels.iter().map(|p| p.body))
        .filter_map(|b| g.world.body(b).ok().and_then(|b| b.mass()))
        .sum();
    let (lo, hi) = v.bounds;
    println!(
        "JUNK the tow truck: {mass:.0} kg, {:.2} m long with its lift, {:.2} m wide, {:.2} m high",
        hi.z - lo.z,
        hi.x - lo.x,
        hi.y - lo.y
    );
    let run = |g: &mut Game, slot: usize, label: &str| {
        g.enter_running(0, slot).expect("at the wheel");
        let p0 = g.body_at(g.vehs[slot].built.chassis);
        let mut t30 = None;
        let mut t50 = None;
        let mut top = 0.0f32;
        for k in 0..(60.0 / DT) as usize {
            super::busroll::drive(g, slot, 150.0, 0.0);
            let kmh = g
                .world
                .body(g.vehs[slot].built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length() * 3.6);
            top = top.max(kmh);
            if t30.is_none() && kmh >= 30.0 {
                t30 = Some(k as f32 * DT);
            }
            if t50.is_none() && kmh >= 50.0 {
                t50 = Some(k as f32 * DT);
            }
        }
        let p1 = g.body_at(g.vehs[slot].built.chassis);
        // stop from there
        let mut stop = 0.0;
        let at = g.body_at(g.vehs[slot].built.chassis);
        for k in 0..(20.0 / DT) as usize {
            g.players[0].input.f = -1.0;
            g.step();
            let kmh = g
                .world
                .body(g.vehs[slot].built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length() * 3.6);
            if kmh < 0.5 {
                stop = k as f32 * DT;
                break;
            }
        }
        let stopped = (g.body_at(g.vehs[slot].built.chassis) - at)
            .with_y(0.0)
            .length();
        g.players[0].input.f = 0.0;
        println!(
            "JUNK {label}: 0 to 30 km/h {t30:?} s, to 50 {t50:?} s, the most in 60 s {top:.1} km/h over {:.0} m; stopped in {stopped:.1} m, {stop:.2} s",
            (p1 - p0).with_y(0.0).length()
        );
        g.out_by_door(0);
    };
    run(&mut g, slot, "alone");
    // a sedan behind it on its wheel-lift
    let place = g.body_at(g.vehs[slot].built.chassis);
    let slot = g
        .place_tow(0, place.with_y(0.0) + Vec3::new(0.0, 0.0, 20.0), 0.0)
        .unwrap();
    g.tow.trucks[0].job = crate::tow::Job::Told;
    g.tow.trucks[0].driver.set(crate::autodrive::Goal::Halt);
    steps(&mut g, 1.0);
    let truck = g.body_at(g.vehs[slot].built.chassis);
    // (its nose to the crossbar, the hook's place 1.75 m behind the crossbar's middle along -z)
    let w = &vehicle::load(&repo_root().join(vehicle::model_path("sedan")))
        .unwrap()
        .wheels;
    let reach = w.wheelbase / 2.0 + 0.4;
    let car = car_at(
        &mut g,
        "sedan",
        truck.with_y(0.0) + Vec3::new(0.0, 0.0, -5.45 - reach),
        0.0,
    );
    steps(&mut g, 1.0);
    assert!(g.hook_on(0, slot, car), "hooked");
    steps(&mut g, 4.0);
    let up = g.body_at(g.vehs[car].built.chassis);
    println!(
        "JUNK the sedan on the lift: its chassis's middle {:.2} m up",
        up.y
    );
    let mut most = 0.0f32;
    let mut sum = 0.0;
    let mut n = 0;
    let p0 = g.body_at(g.vehs[slot].built.chassis);
    g.enter_running(0, slot).expect("at the wheel");
    let mut t30 = None;
    let mut top = 0.0f32;
    for k in 0..(60.0 / DT) as usize {
        super::busroll::drive(&mut g, slot, 150.0, 0.0);
        if let Some((j, _)) = g.tow.trucks[0].hook {
            let f = g
                .world
                .constraint(j)
                .map_or(0.0, |c| Vec3::from(c.total_lambda_position()).length() / DT);
            most = most.max(f);
            sum += f;
            n += 1;
        }
        let kmh = g
            .world
            .body(g.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length() * 3.6);
        top = top.max(kmh);
        if t30.is_none() && kmh >= 30.0 {
            t30 = Some(k as f32 * DT);
        }
    }
    let p1 = g.body_at(g.vehs[slot].built.chassis);
    println!(
        "JUNK towing a sedan: 0 to 30 km/h {t30:?} s, the most in 60 s {top:.1} km/h over {:.0} m; the hook pulled {:.1} kN on average, {:.1} at most; still hooked {}",
        (p1 - p0).with_y(0.0).length(),
        sum / n.max(1) as f32 / 1000.0,
        most / 1000.0,
        g.tow.trucks[0].hook.is_some()
    );
}

/// A probe: one car (`TOW_PROBE=model,x,z,heading,wreck`) and the tow truck after it, traced.
#[test]
#[ignore = "a probe"]
fn tow_probe() {
    let mut g = yard_town(1.0, AWAY);
    g.settings.set_for_test(settings::K::AbandonedAfter, 1.0);
    let spec = std::env::var("TOW_PROBE").unwrap_or("pickup,119,70,180,0".into());
    let f: Vec<&str> = spec.split(',').collect();
    let model: &'static str = Box::leak(f[0].to_string().into_boxed_str());
    let n: Vec<f32> = f[1..].iter().map(|v| v.parse().unwrap()).collect();
    let car = car_at(&mut g, model, Vec3::new(n[0], 0.0, n[1]), n[2]);
    if n[3] > 0.0 {
        wreck(&mut g, car);
    }
    steps(&mut g, 3.0);
    g.tow.first[car] = Some(Vec3::new(0.0, 0.0, -400.0));
    let t0 = g.tick;
    for _ in 0..(300.0 / DT) as usize {
        g.step();
        if g.tick % 180 == 0 {
            let t = &g.tow.trucks[0];
            let p = g.body_at(g.vehs[t.slot.unwrap()].built.chassis);
            let job = format!("{:?}", t.job);
            println!(
                "PROBE {:.0} s ({:.1}, {:.1}) {} arrived {} left {:.1} stuck {:.1} ahead {:?} goal {}",
                (g.tick - t0) as f32 * DT,
                p.x,
                p.z,
                &job[..job.len().min(40)],
                t.driver.arrived,
                t.driver.left,
                t.driver.stuck,
                t.driver.ahead.map(|a| (a.what, a.dist, a.at)),
                &format!("{:?}", t.driver.goal)[..format!("{:?}", t.driver.goal).len().min(120)]
            );
        }
        if g.junk.dropped.contains(&car) {
            println!("PROBE dropped at {:.0} s", (g.tick - t0) as f32 * DT);
            break;
        }
    }
}

/// The race track's clear switch never reaches the junk yard or the derby course: every corner of
/// both lies inside the highway's inner edge, and the switch clears only from the highway's sound
/// wall outward (`race::race_clear`'s `in_fences`), or in the stand's bay outside the track.
#[test]
fn the_clear_switch_never_reaches_the_junk_yard() {
    let c = city::generate(1987);
    let h0 = c.half + city::HW_VERGE;
    let [x0, z0, x1, z1] = crate::junk::YARD;
    let [ax0, az0, ax1, az1] = crate::junk::ARENA;
    let [[cx, cz], [nx, _]] = crate::junk::YARD_CUT;
    let corners = [
        [x0, z0],
        [x1, z0],
        [cx, cz],
        [nx, z1],
        [x0, z1],
        [ax0, az0],
        [ax1, az0],
        [ax1, az1],
        [ax0, az1],
    ];
    let mut most = f32::MIN;
    for [x, z] in corners {
        let p = Vec3::new(x, 0.0, z);
        let d = city::out_of(p, h0);
        most = most.max(d);
        assert!(!city::in_stand_bay(p, 0.0), "({x}, {z}) in the stand's bay");
    }
    println!(
        "JUNK the yard's and the course's corners at most {most:.1} m out of the highway's inner edge; the clear switch from {:.1} m",
        city::WALL_OUT
    );
    assert!(most < 0.0 && most < city::WALL_OUT);
}

/// A probe: the tow truck with a sedan on its lift heading north up the town's east street, sent
/// to the yard, traced (the turn east onto the street along the town's north edge).
#[test]
#[ignore = "a probe"]
fn tow_turn_probe() {
    let mut g = yard_town(1.0, AWAY);
    g.tow.trucks[0].job = crate::tow::Job::Told;
    // (`PROBE_AT=x,z,heading`: where the truck starts)
    let at: Vec<f32> = std::env::var("PROBE_AT")
        .unwrap_or("119,70,0".into())
        .split(',')
        .map(|x| x.parse().unwrap())
        .collect();
    let (start, heading) = (Vec3::new(at[0], 0.0, at[1]), at[2]);
    let fwd = Vec3::new(heading.to_radians().sin(), 0.0, heading.to_radians().cos());
    let slot = g.place_tow(0, start, heading).unwrap();
    g.tow.trucks[0].job = crate::tow::Job::Told;
    g.tow.trucks[0].driver.set(crate::autodrive::Goal::Halt);
    steps(&mut g, 1.0);
    let w = &vehicle::load(&repo_root().join(vehicle::model_path("sedan")))
        .unwrap()
        .wheels;
    let reach = w.wheelbase / 2.0 + 0.4;
    // (`PROBE_MODEL`, `PROBE_REAR=1` its tail on the lift, `PROBE_RUN=1` its engine running)
    let model: &'static str = Box::leak(
        std::env::var("PROBE_MODEL")
            .unwrap_or("sedan".into())
            .into_boxed_str(),
    );
    let rear = std::env::var_os("PROBE_REAR").is_some();
    let car = car_at(
        &mut g,
        model,
        start - fwd * (5.45 + reach),
        if rear { heading + 180.0 } else { heading },
    );
    if std::env::var_os("PROBE_RUN").is_some() {
        g.vehs[car].ign.run = ignition::Run::On;
        g.vehs[car].ign.parked = false;
    }
    steps(&mut g, 1.0);
    assert!(g.hook_on(0, slot, car));
    steps(&mut g, 4.0);
    g.tow_to_yard(0, car);
    println!("PROBE path {:?}", g.tow.trucks[0].driver.goal);
    let secs: f32 = std::env::var("PROBE_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(80.0);
    for k in 0..(secs / DT) as usize {
        g.step();
        if k == 60 || (k % 300 == 0 && std::env::var_os("PROBE_PATHS").is_some()) {
            let path: Vec<[i32; 2]> = g.tow.trucks[0]
                .driver
                .path()
                .iter()
                .map(|q| [q.x.round() as i32, q.z.round() as i32])
                .collect();
            println!("PROBE path {path:?}");
        }
        if k % 30 == 0 {
            let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            let f = r * Vec3::Z;
            let d = &g.tow.trucks[0].driver;
            let goal = format!("{:?}", d.goal);
            println!(
                "PROBE {:.1} s ({:.1}, {:.1}) facing ({:.2}, {:.2}) {:?} {} left {:.1} stuck {:.1} blocked {:.1} ahead {:?}",
                k as f32 * DT,
                p.x,
                p.z,
                f.x,
                f.z,
                g.tow.trucks[0].job,
                &goal[..goal.len().min(60)],
                d.left,
                d.stuck,
                d.blocked(),
                d.ahead
                    .map(|a| (a.what, (a.dist * 10.0).round() / 10.0, a.at))
            );
        }
    }
}

/// A probe: one tow truck set down at `PROBE_FROM` (x,z,heading) going for a wreck at `PROBE_CAR`
/// (model,x,z,heading), traced every half second (where, how fast, its goal, what is ahead).
#[test]
#[ignore = "a probe"]
fn tow_route_probe() {
    let mut g = yard_town(1.0, AWAY);
    let nums = |k: &str, d: &str| -> Vec<String> {
        std::env::var(k)
            .unwrap_or(d.into())
            .split(',')
            .map(|x| x.to_string())
            .collect()
    };
    let from = nums("PROBE_FROM", "114,120,-90");
    let f: Vec<f32> = from.iter().map(|x| x.parse().unwrap()).collect();
    let car = nums("PROBE_CAR", "hatch,37,10,0");
    let model: &'static str = Box::leak(car[0].clone().into_boxed_str());
    let c: Vec<f32> = car[1..].iter().map(|x| x.parse().unwrap()).collect();
    let slot = g.place_tow(0, Vec3::new(f[0], 0.0, f[1]), f[2]).unwrap();
    let wreck_slot = car_at(&mut g, model, Vec3::new(c[0], 0.0, c[1]), c[2]);
    wreck(&mut g, wreck_slot);
    // (it waits until the wreck is one to take, then looks)
    g.tow.trucks[0].job = crate::tow::Job::Told;
    g.tow.trucks[0].driver.set(crate::autodrive::Goal::Halt);
    steps(&mut g, 32.0);
    g.tow.trucks[0].job = crate::tow::Job::Patrol;
    let secs: f32 = std::env::var("PROBE_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(120.0);
    for k in 0..(secs / DT) as usize {
        g.step();
        if k == 60 || (k % 600 == 0 && std::env::var_os("PROBE_PATHS").is_some()) {
            let path: Vec<[i32; 2]> = g.tow.trucks[0]
                .driver
                .path()
                .iter()
                .map(|q| [q.x.round() as i32, q.z.round() as i32])
                .collect();
            println!("PROBE path {path:?}; streets {:?}", g.city.streets);
        }
        if k % 30 == 0 {
            let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            let fw = r * Vec3::Z;
            let v = g
                .world
                .body(g.vehs[slot].built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
            let t = &g.tow.trucks[0];
            let goal = format!("{:?}", t.driver.goal);
            println!(
                "PROBE {:.1} s ({:.1}, {:.1}) facing ({:.2}, {:.2}) {:.1} m/s gear {} {:?} {} left {:.1} stuck {:.1} blocked {:.1} ahead {:?}",
                k as f32 * DT,
                p.x,
                p.z,
                fw.x,
                fw.z,
                v,
                g.vehs[slot].gear,
                t.job,
                &goal[..goal.len().min(90)],
                t.driver.left,
                t.driver.stuck,
                t.driver.blocked(),
                t.driver
                    .ahead
                    .map(|a| (a.what, (a.dist * 10.0).round() / 10.0, a.at))
            );
        }
    }
}

/// A probe: the police cars standing in the town's streets (where, which way, how far into the
/// road), then a tow truck set down at `PROBE_FROM` (x,z,heading) sent to a kerb stop at
/// `PROBE_TO` (x,z,way-x,way-z) past them, traced every half second.
#[test]
#[ignore = "a probe"]
fn tow_police_probe() {
    let mut g = yard_town(1.0, AWAY);
    for (s, v) in g.vehs.iter().enumerate() {
        let on_road = pose(&g.world, v.built.chassis)
            .and_then(|(p, _)| g.tow.roads.on_road(p))
            .is_some();
        if v.model == "police" || v.model == "roadcop" || on_road {
            let (p, r) = pose(&g.world, v.built.chassis).unwrap();
            let f = r * Vec3::Z;
            let on = g.tow.roads.on_road(p);
            println!(
                "PROBE {} slot {s} at ({:.1}, {:.1}) facing ({:.2}, {:.2}) on the roads {:?}",
                v.model,
                p.x,
                p.z,
                f.x,
                f.z,
                on.map(|(e, t, a)| (e, (t * 10.0).round() / 10.0, (a * 10.0).round() / 10.0))
            );
        }
    }
    let nums = |k: &str, d: &str| -> Vec<f32> {
        std::env::var(k)
            .unwrap_or(d.into())
            .split(',')
            .map(|x| x.parse().unwrap())
            .collect()
    };
    let f = nums("PROBE_FROM", "126,90,180");
    let to = nums("PROBE_TO", "126,-30,0,-1");
    g.tow.trucks[0].job = crate::tow::Job::Told;
    let slot = g.place_tow(0, Vec3::new(f[0], 0.0, f[1]), f[2]).unwrap();
    g.tow.trucks[0].job = crate::tow::Job::Told;
    g.tow.trucks[0].driver.set(crate::autodrive::Goal::Stop {
        at: Vec3::new(to[0], 0.0, to[1]),
        way: Vec3::new(to[2], 0.0, to[3]),
    });
    let secs: f32 = std::env::var("PROBE_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60.0);
    for k in 0..(secs / DT) as usize {
        g.step();
        if k % 30 == 0 {
            let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            let fw = r * Vec3::Z;
            let d = &g.tow.trucks[0].driver;
            println!(
                "PROBE {:.1} s ({:.1}, {:.1}) facing ({:.2}, {:.2}) arrived {} left {:.1} blocked {:.1} passing {:?} ahead {:?}",
                k as f32 * DT,
                p.x,
                p.z,
                fw.x,
                fw.z,
                d.arrived,
                d.left,
                d.blocked(),
                d.passing(),
                d.ahead
                    .map(|a| (a.what, (a.dist * 10.0).round() / 10.0, a.at))
            );
        }
    }
}
