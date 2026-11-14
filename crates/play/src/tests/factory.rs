//! The car factory's assembly line, its order console, its deliveries and its crane (D-149).

use super::*;

#[test]
#[ignore]
fn factory_map() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.step();
    let c = &g.city;
    println!("MAP streets {:?} half {}", c.streets, c.half);
    if let Some(p) = &c.pits {
        println!(
            "MAP pits ground {:?} pad {:?} heading {} kiosk {:?} garage {:?} behind {} boxes {:?}",
            p.ground, p.pad, p.heading, p.kiosk, p.garage, p.behind, p.boxes
        );
    }
    if let Some(d) = &c.dealer {
        println!(
            "MAP dealer ground {:?} showroom {:?} pad {:?} heading {} kiosk {:?}",
            d.ground, d.showroom, d.pad, d.heading, d.kiosk
        );
    }
    if let Some(o) = &c.outskirts {
        println!("MAP factory {:?}", o.factory);
        for gt in &o.gates {
            println!("MAP factory gate {} {:?}", gt.name, gt.mid);
        }
    }
    println!("MAP start {:?} spawn {:?}", c.start, c.spawn);
    for (i, gt) in g.gates.iter().enumerate() {
        println!("MAP gate {i} {} {:?}", gt.name, gt.mid);
    }
}

/// The town of 1987 with the factory on, one player at the spawn, the horde taken away; stepped
/// once (the line made).
pub(crate) fn town() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.factory.on = true;
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    g.step();
    g
}

/// An order of `model` for `to`, placed as if by player 0.
fn order(g: &mut Game, model: &'static str, to: crate::factory::Place, spec: crate::factory::Spec) {
    let name = crate::factory::line_models()
        .iter()
        .find(|m| m.0 == model)
        .map(|m| m.1)
        // (the police roadster, built where the roadster is but on no list, D-145's addition)
        .or((model == crate::roadster::POLICE).then_some("police roadster"))
        .unwrap();
    let job = crate::factory::Job {
        by: g.players[0].id,
        model,
        name,
        paint: Some("#1f5fbf".into()),
        spec,
        to,
        placed: g.tick,
    };
    g.factory_order(g.players[0].id, job).expect("ordered");
}

/// FACTORY: one car of each `FACTORY_MODELS` (sedan by default) down the line to `FACTORY_TO`
/// (garage), printing each stage as it goes and the times.
#[test]
#[ignore]
fn factory_measured() {
    let models = std::env::var("FACTORY_MODELS").unwrap_or("sedan".into());
    let to = std::env::var("FACTORY_TO")
        .ok()
        .and_then(|t| crate::factory::Place::named(&t))
        .unwrap_or(crate::factory::Place::Garage);
    for model in models.split(',') {
        let model: &'static str = Box::leak(model.to_string().into_boxed_str());
        let mut g = town();
        order(&mut g, model, to, crate::factory::Spec::default());
        let mut last = None;
        let start = g.tick;
        for _ in 0..(400.0 / DT) as usize {
            g.step();
            let st = g.factory.line.as_ref().map(|l| l.stage);
            if st != last {
                let slot = g.factory.line.as_ref().and_then(|l| l.slot);
                let p = slot
                    .and_then(|s| pose(&g.world, g.vehs[s].built.chassis))
                    .map(|(p, _)| p);
                println!(
                    "FACTORY {model} {:.1} s: {:?} car at {:?}",
                    (g.tick - start) as f32 * DT,
                    st,
                    p
                );
                last = st;
            }
            if !g.factory.done.is_empty() {
                break;
            }
            if g.tick % 300 == 0 {
                for r in &g.factory.runs {
                    let p = pose(&g.world, g.vehs[r.slot].built.chassis).map(|(p, _)| p);
                    println!(
                        "FACTORY   run at {:?} stuck {:.1} ahead {:?} path {:?}",
                        p,
                        r.driver.stuck,
                        r.driver.ahead.map(|a| (a.what, a.dist, a.at)),
                        r.driver
                            .path()
                            .iter()
                            .map(|q| (q.x.round(), q.z.round()))
                            .collect::<Vec<_>>()
                    );
                }
            }
        }
        for d in &g.factory.done {
            println!(
                "FACTORY {} to {:?}: began {:.1} s after it was placed, rolled off {:.1} s after it began, arrived {:?} s after it rolled off",
                d.model,
                d.to,
                (d.began - d.placed) as f32 * DT,
                (d.rolled - d.began) as f32 * DT,
                d.arrived.map(|a| (a - d.rolled) as f32 * DT)
            );
            let p = pose(&g.world, g.vehs[d.slot].built.chassis).map(|(p, _)| p);
            println!("FACTORY   it stands at {:?}", p);
        }
    }
}

/// Steps `secs` seconds.
fn steps(g: &mut Game, secs: f32) {
    for _ in 0..(secs / DT).round() as usize {
        g.step();
    }
}

/// Steps until the factory has finished `n` jobs or `most` seconds pass: whether it did.
fn until_done(g: &mut Game, n: usize, most: f32) -> bool {
    for _ in 0..(most / DT) as usize {
        g.step();
        if g.factory.done.len() >= n {
            return true;
        }
    }
    false
}

/// D-149: a sedan ordered for the garage by the factory comes onto the line, is lowered onto the
/// skid, moves station to station on it pinned (its chassis never further than a centimetre off
/// the skid's line, no swap moving it), rolls off in a minute to two, drives itself out of the
/// factory's north-west door, opened for it, into the garage's third bay and stops there parked
/// (its engine off, its hand brake on), the door shut behind it.
#[test]
fn a_sedan_is_built_on_the_line_and_drives_itself_into_the_garage() {
    let mut g = town();
    order(
        &mut g,
        "sedan",
        crate::factory::Place::Garage,
        crate::factory::Spec::default(),
    );
    let mut off_line = 0.0f32;
    let mut door_opened = false;
    let mut on_skid = 0usize;
    for _ in 0..(200.0 / DT) as usize {
        g.step();
        let l = g.factory.line.as_ref().unwrap();
        if let (Some(s), true) = (
            l.slot,
            matches!(
                l.stage,
                crate::factory::Stage::To(_)
                    | crate::factory::Stage::Body
                    | crate::factory::Stage::Paint
            ),
        ) {
            let (p, _) = pose(&g.world, g.vehs[s].built.chassis).unwrap();
            let (c, _) = pose(&g.world, l.carrier).unwrap();
            off_line = off_line.max((p.x - c.x).abs()).max((p.z - c.z).abs());
            on_skid += 1;
        }
        if g.gates
            .iter()
            .any(|gt| gt.name == "factory's north-west" && gt.open)
        {
            door_opened = true;
        }
        if !g.factory.done.is_empty() {
            break;
        }
    }
    let d = g.factory.done.first().cloned().expect("done");
    let line_s = (d.rolled - d.began) as f32 * DT;
    let drive_s = d.arrived.map(|a| (a - d.rolled) as f32 * DT);
    steps(&mut g, 4.0);
    let (p, _) = pose(&g.world, g.vehs[d.slot].built.chassis).unwrap();
    let bay = g.city.pits.as_ref().unwrap().garage[2];
    let v = &g.vehs[d.slot];
    let shut = !g
        .gates
        .iter()
        .any(|gt| gt.name == "factory's north-west" && gt.open);
    println!(
        "FACTORY sedan: {line_s:.1} s on the line ({on_skid} ticks on the skid, its chassis at most {off_line:.3} m off the skid's middle), {drive_s:?} s to the garage; it stands at ({:.2}, {:.2}, {:.2}), the bay {:?}; engine {:?}, parked {}, the door opened {door_opened} and shut {shut}",
        p.x, p.y, p.z, bay, v.ign.run, v.ign.parked
    );
    assert!((60.0..=120.0).contains(&line_s), "{line_s} s on the line");
    assert!(off_line < 0.01, "{off_line} m off the skid");
    assert!(drive_s.is_some_and(|s| s < 40.0));
    assert!(p.x > bay[0] && p.x < bay[2] && p.z > bay[1] && p.z < bay[3]);
    assert!(door_opened && shut);
    assert!(v.ign.parked && v.ign.run == ignition::Run::Off);
    assert_eq!(v.paint.as_deref(), Some("#1f5fbf"));
    // (its robot at the wheel, waiting for whoever comes for it, D-154)
    let robot = g
        .robots
        .in_seat(d.slot)
        .is_some_and(|i| g.robots.list[i].present);
    println!("FACTORY sedan: a robot at its wheel {robot}");
    assert!(robot, "no robot at the delivered car's wheel");
}

/// D-149: the order's numbers are on the car built (the engine's torque, the final drive, the
/// springs), against a stock one's file, and kept when it is built again (the repair bay's or
/// the auto shop's rebuild).
#[test]
fn the_ordered_engine_gearing_and_springs_are_the_cars() {
    let mut g = town();
    let spec = crate::factory::Spec::named(Some("race"), Some("short"), Some("stiff"));
    order(&mut g, "muscle", crate::factory::Place::Factory, spec);
    assert!(until_done(&mut g, 1, 200.0));
    let slot = g.factory.done[0].slot;
    let mut stock = vehicle::load(&repo_root().join(vehicle::model_path("muscle"))).unwrap();
    tune(&mut stock);
    let f = &g.vehs[slot].file;
    let ratio = |a: f32, b: f32| a / b;
    println!(
        "FACTORY muscle race/short/stiff: torque {:.0} against {:.0}, final {:.3} against {:.3}, springs {:.3} against {:.3} Hz",
        f.engine.torque,
        stock.engine.torque,
        f.gearbox.final_ratio,
        stock.gearbox.final_ratio,
        f.wheels.frequency,
        stock.wheels.frequency
    );
    assert!((ratio(f.engine.torque, stock.engine.torque) - 1.5).abs() < 1e-4);
    assert!((ratio(f.gearbox.final_ratio, stock.gearbox.final_ratio) - 1.2).abs() < 1e-4);
    assert!((ratio(f.wheels.frequency, stock.wheels.frequency) - 1.25).abs() < 1e-4);
    g.rebuild_vehicle(slot, None).unwrap();
    let f = &g.vehs[slot].file;
    assert!((ratio(f.engine.torque, stock.engine.torque) - 1.5).abs() < 1e-4);
    // (and it stopped inside the factory's door, as ordered)
    let (p, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    println!("FACTORY it stopped at ({:.2}, {:.2})", p.x, p.z);
    assert!(p.z > crate::factory::STATIONS[3] + 3.0 && p.z < 243.0);
}

/// D-149: the order console is at the factory, the dealership and the pit garage: an order placed
/// at the dealership's terminal with no place goes to the dealership, one at the factory's to the
/// garage, one naming the pits to the pits; none from far off; a player has two at most on order;
/// the wagon ordered at the dealership drives itself into its showroom; the motorbike is not the
/// line's.
#[test]
fn the_order_consoles_take_orders_for_their_places() {
    use crate::factory::Place;
    use crate::shop::FactoryOrder;
    let mut g = town();
    let id = g.players[0].id;
    let fo = |model: &str, to: Option<&str>| FactoryOrder {
        order: "factory".into(),
        model: Some(model.into()),
        paint: Some("#e8c21c".into()),
        engine: Some("sport".into()),
        gearing: None,
        springs: Some("soft".into()),
        to: to.map(Into::into),
        ..FactoryOrder::default()
    };
    // (far off: nothing)
    g.order_factory(id, fo("sedan", None));
    assert!(g.factory.queue.is_empty() && g.factory.line.as_ref().unwrap().job.is_none());
    let dealer = Vec3::from(g.city.dealer.as_ref().unwrap().kiosk);
    crate::tests::smart::put(&mut g, Vec3::new(dealer.x, 0.1, dealer.z - 1.2));
    g.order_factory(id, fo("wagon", None));
    let c = Vec3::from(crate::factory::CONSOLE);
    crate::tests::smart::put(&mut g, Vec3::new(c.x - 1.2, 0.1, c.z));
    g.order_factory(id, fo("hatch", Some("pits")));
    // (a third: refused, two on order)
    g.order_factory(id, fo("mini", None));
    let jobs: Vec<(&str, Place)> = g
        .factory
        .queue
        .iter()
        .chain(g.factory.line.as_ref().unwrap().job.iter())
        .map(|j| (j.model, j.to))
        .collect();
    println!("FACTORY orders: {jobs:?}");
    assert_eq!(jobs.len(), 2);
    assert!(jobs.contains(&("wagon", Place::Dealer)) && jobs.contains(&("hatch", Place::Pits)));
    let j = g.factory.queue.iter().find(|j| j.model == "hatch").unwrap();
    assert_eq!(
        j.spec,
        crate::factory::Spec::named(Some("sport"), None, Some("soft"))
    );
    // the wagon on the line, the hatch taken back: the wagon to the dealership
    steps(&mut g, 0.1);
    assert_eq!(
        g.factory
            .line
            .as_ref()
            .unwrap()
            .job
            .as_ref()
            .map(|j| j.model),
        Some("wagon")
    );
    g.factory.queue.retain(|j| j.model != "hatch");
    assert!(until_done(&mut g, 1, 300.0));
    let wagon = g.factory.done.iter().find(|d| d.model == "wagon").unwrap();
    println!(
        "FACTORY the wagon to the dealership: {:?} s after it rolled off",
        wagon.arrived.map(|a| (a - wagon.rolled) as f32 * DT)
    );
    assert!(wagon.arrived.is_some());
    let (p, _) = pose(&g.world, g.vehs[wagon.slot].built.chassis).unwrap();
    let room = g.city.dealer.as_ref().unwrap().showroom;
    println!(
        "FACTORY it stands at ({:.2}, {:.2}), the showroom {room:?}",
        p.x, p.z
    );
    assert!(p.x > room[0] && p.x < room[2] && p.z > room[1] && p.z < room[3]);
    // (the motorbike is not the line's: the pads build it, as the beam jeeps and the rig)
    assert!(
        !crate::factory::line_models()
            .iter()
            .any(|m| m.0 == "motorbike")
    );
}

/// Player 0 holding the crane's controls looking along +x (`yaw` -90 degrees), keys `f`, `s` and
/// `work` held for `secs`.
fn crane_keys(g: &mut Game, f: f32, s: f32, work: u32, secs: f32) {
    g.players[0].input.yaw = -std::f32::consts::FRAC_PI_2;
    g.players[0].input.f = f;
    g.players[0].input.s = s;
    g.players[0].input.work = work;
    steps(g, secs);
    g.players[0].input.f = 0.0;
    g.players[0].input.s = 0.0;
    g.players[0].input.work = 0;
}

/// D-149: E at the crane's pendant takes its controls and you stand; W looking along the bay runs
/// the bridge along it, D the trolley across it (to your right), each at its drive's speed and
/// stopping when let go; Z lowers the hook onto a crate under it, L takes hold of it, X lifts it
/// off the floor and it hangs from the hook; L again drops it; E lets the controls go.
#[test]
fn the_crane_runs_the_way_you_look_and_lifts_a_crate() {
    let mut g = town();
    let p = Vec3::from(crate::crane::PENDANT);
    crate::tests::smart::put(&mut g, Vec3::new(p.x + 1.0, 0.1, p.z));
    steps(&mut g, 0.5);
    let feet0 = crate::tests::smart::feet(&g).unwrap();
    g.crane_use(0);
    assert!(g.players[0].crane && g.crane.as_ref().unwrap().by.is_some());
    let (x0, z0, _) = g.crane_at().unwrap();
    crane_keys(&mut g, 1.0, 0.0, 0, 4.0);
    steps(&mut g, 2.0);
    let (x1, z1, _) = g.crane_at().unwrap();
    crane_keys(&mut g, 0.0, 1.0, 0, 3.0);
    steps(&mut g, 2.0);
    let (x2, z2, hook) = g.crane_at().unwrap();
    let feet1 = crate::tests::smart::feet(&g).unwrap();
    println!(
        "FACTORY crane: W 4 s, the bridge {:.2} m along x (trolley {:.2}); D 3 s, the trolley {:.2} m along z (bridge {:.2}); the player moved {:.3} m",
        x1 - x0,
        z1 - z0,
        z2 - z1,
        x2 - x1,
        (feet1 - feet0).with_y(0.0).length()
    );
    assert!(x1 - x0 > 2.5 && (z1 - z0).abs() < 0.05);
    // (D looking along +x: to the right is +z)
    assert!(z2 - z1 > 1.5 && (x2 - x1).abs() < 0.05);
    assert!((feet1 - feet0).with_y(0.0).length() < 0.05);
    // a crate under the hook
    let floor = 0.02;
    let o = g
        .spawn_loose(
            "crate",
            Vec3::new(hook.x, floor + 0.5, hook.z),
            Quat::IDENTITY,
            &[],
            true,
        )
        .unwrap();
    let body = g.objs[o].body.unwrap();
    steps(&mut g, 1.0);
    // lowered until the magnet's face is on its top
    for _ in 0..(20.0 / DT) as usize {
        let (_, _, h) = g.crane_at().unwrap();
        if h.y - 0.3 < floor + 1.0 + 0.04 {
            break;
        }
        crane_keys(&mut g, 0.0, 0.0, 1, DT);
    }
    steps(&mut g, 1.5);
    g.players[0].input.siren += 1;
    steps(&mut g, 0.2);
    assert!(
        g.crane.as_ref().unwrap().held.is_some(),
        "the magnet took nothing"
    );
    crane_keys(&mut g, 0.0, 0.0, 2, 3.0);
    steps(&mut g, 1.0);
    let lifted = g.body_at(body).y;
    println!(
        "FACTORY crane: the crate lifted to {lifted:.2} m (its middle), the rope pulling {:.0} N",
        g.crane.as_ref().unwrap().pull
    );
    assert!(lifted > floor + 0.5 + 1.0);
    g.players[0].input.siren += 1;
    steps(&mut g, 2.0);
    assert!(g.crane.as_ref().unwrap().held.is_none());
    assert!(g.body_at(body).y < floor + 0.6);
    g.players[0].input.act += 1;
    steps(&mut g, 0.1);
    assert!(!g.players[0].crane && g.crane.as_ref().unwrap().by.is_none());
}

/// D-149: the crane's magnet set on a parked sedan's roof takes hold of the car (the pull taken to
/// its chassis), and the hoist lifts it off the floor whole, the rope carrying its weight; let go, it
/// drops back on its wheels.
#[test]
fn the_crane_lifts_a_car_by_its_roof() {
    let mut g = town();
    let p = Vec3::from(crate::crane::PENDANT);
    crate::tests::smart::put(&mut g, Vec3::new(p.x + 1.0, 0.1, p.z));
    steps(&mut g, 0.5);
    g.crane_use(0);
    let (_, _, hook) = g.crane_at().unwrap();
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
    tune(&mut file);
    let slot = g.vehs.len();
    g.spawn_vehicle(
        "sedan",
        file,
        slot as u32 + 1,
        Vec3::new(hook.x, 0.02, hook.z),
        90.0,
        false,
        None,
    )
    .unwrap();
    steps(&mut g, 2.0);
    let floor_y = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0.y;
    // lowered until it rests on the roof (the rope slack a third of a second)
    let (mut rested, mut slack) = (false, 0);
    for _ in 0..(15.0 / DT) as usize {
        crane_keys(&mut g, 0.0, 0.0, 1, DT);
        slack = if g.crane.as_ref().unwrap().pull < 900.0 {
            slack + 1
        } else {
            0
        };
        if slack >= 20 {
            rested = true;
            break;
        }
    }
    assert!(rested, "the hook never came to rest on the roof");
    g.players[0].input.siren += 1;
    steps(&mut g, 0.3);
    let held = g.crane.as_ref().unwrap().held.map(|h| h.0);
    let chassis = held == Some(g.vehs[slot].built.chassis);
    crane_keys(&mut g, 0.0, 0.0, 2, 4.0);
    steps(&mut g, 2.0);
    let up = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0.y - floor_y;
    let pull = g.crane.as_ref().unwrap().pull;
    let mass: f32 = std::iter::once(g.vehs[slot].built.chassis)
        .chain(g.vehs[slot].built.panels.iter().map(|q| q.body))
        .filter_map(|b| g.world.body(b).ok().and_then(|b| b.mass()))
        .sum();
    let whole = g.vehs[slot].built.panels.iter().all(|q| q.weld.is_some());
    println!(
        "FACTORY crane: held the sedan by its chassis {chassis}, lifted it {up:.2} m, the rope pulling {pull:.0} N (the car {mass:.0} kg, {:.0} N), every panel on {whole}",
        mass * 9.81
    );
    assert!(chassis && whole);
    assert!(up > 1.0);
    g.players[0].input.siren += 1;
    steps(&mut g, 3.0);
    let down = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0.y - floor_y;
    println!("FACTORY crane: let go, it stands {down:.2} m over where it stood");
    assert!(down.abs() < 0.15);
}

/// fcrane (the owner: "i also couldnt get the crane working inside the factory"): a player switches
/// the magnet on (L) before the hook comes down, as one would; lowered onto a parked sedan's roof it
/// takes hold when it touches, the hoist lifts the car, and L again lets it go. Before, L was one
/// try at the press and took nothing while the hook was still in the air. The laser's spot lies on
/// the roof under the hook.
#[test]
fn the_crane_magnet_switched_on_first_takes_the_car_it_comes_down_on() {
    let mut g = town();
    let p = Vec3::from(crate::crane::PENDANT);
    crate::tests::smart::put(&mut g, Vec3::new(p.x + 1.0, 0.1, p.z));
    steps(&mut g, 0.5);
    g.crane_use(0);
    let (_, _, hook) = g.crane_at().unwrap();
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
    tune(&mut file);
    let slot = g.vehs.len();
    g.spawn_vehicle(
        "sedan",
        file,
        slot as u32 + 1,
        Vec3::new(hook.x, 0.02, hook.z),
        90.0,
        false,
        None,
    )
    .unwrap();
    steps(&mut g, 2.0);
    let floor_y = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0.y;
    // the laser's spot on the roof, under the hook
    let spot = g.crane_spot().unwrap();
    let roof = g.vehs[slot]
        .built
        .panels
        .iter()
        .filter_map(|q| pose(&g.world, q.body).map(|(p, _)| p.y))
        .fold(f32::MIN, f32::max);
    println!(
        "FACTORY crane: the laser's spot at ({:.2}, {:.2}, {:.2}), the hook at ({:.2}, {:.2}), the car's highest panel's middle {roof:.2} m",
        spot.x, spot.y, spot.z, hook.x, hook.z
    );
    assert!((spot - hook).with_y(0.0).length() < 0.1 && spot.y > 1.0);
    // L first, in the air: nothing yet
    g.players[0].input.siren += 1;
    steps(&mut g, 0.3);
    assert!(g.crane.as_ref().unwrap().on && g.crane.as_ref().unwrap().held.is_none());
    // Z: down until it has taken hold
    let mut took = None;
    for k in 0..(15.0 / DT) as usize {
        crane_keys(&mut g, 0.0, 0.0, 1, DT);
        if g.crane.as_ref().unwrap().held.is_some() {
            took = Some(k as f32 * DT);
            break;
        }
    }
    let held = g.crane.as_ref().unwrap().held.map(|h| h.0);
    println!("FACTORY crane: switched on first, it took hold {took:?} s after Z");
    assert_eq!(held, Some(g.vehs[slot].built.chassis), "it took the car");
    crane_keys(&mut g, 0.0, 0.0, 2, 4.0);
    steps(&mut g, 2.0);
    let up = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0.y - floor_y;
    println!("FACTORY crane: lifted {up:.2} m");
    assert!(up > 1.0);
    g.players[0].input.siren += 1;
    steps(&mut g, 3.0);
    let c = g.crane.as_ref().unwrap();
    assert!(!c.on && c.held.is_none());
    let down = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0.y - floor_y;
    println!("FACTORY crane: let go, it stands {down:.2} m over where it stood");
    assert!(down.abs() < 0.15);
}

/// D-149's addition: at the factory's console a sedan ordered with an electric motor, lowered, on
/// soft tyres, picked up at the factory's door. The parts printer prints its biggest panels' plates
/// down its chute onto the parts table while its chassis comes onto the line, each lying on the
/// table, and the body station uses every one; the car's file has the motor, the ride and the
/// tyres; it drives off the line on the motor and waits at the door. At the dealership's console
/// the same order is a model and a paint alone.
#[test]
fn the_factory_console_orders_a_motor_a_ride_and_tyres_and_the_printer_feeds_the_line() {
    use crate::factory::{PRINTER, Place, Spec};
    use crate::shop::FactoryOrder;
    let mut g = town();
    let id = g.players[0].id;
    let fo = || FactoryOrder {
        order: "factory".into(),
        model: Some("sedan".into()),
        paint: Some("#2f8f3a".into()),
        ride: Some("low".into()),
        tyres: Some("soft".into()),
        power: Some("electric".into()),
        to: Some("factory".into()),
        ..FactoryOrder::default()
    };
    // (at the dealership: a model and its paint, for the dealership; "factory" refused there)
    let dealer = Vec3::from(g.city.dealer.as_ref().unwrap().kiosk);
    crate::tests::smart::put(&mut g, Vec3::new(dealer.x, 0.1, dealer.z - 1.2));
    g.order_factory(id, fo());
    let j = g
        .factory
        .queue
        .pop_back()
        .expect("ordered at the dealership");
    assert_eq!(j.spec, Spec::plain());
    assert_eq!(j.to, Place::Dealer);
    // (at the factory: all of it)
    let c = Vec3::from(crate::factory::CONSOLE);
    crate::tests::smart::put(&mut g, Vec3::new(c.x - 1.2, 0.1, c.z));
    g.order_factory(id, fo());
    let j = g
        .factory
        .queue
        .front()
        .cloned()
        .expect("ordered at the factory");
    assert_eq!(
        j.spec,
        Spec::default().with(Some("low"), Some("soft"), Some("electric"))
    );
    assert_eq!(j.to, Place::Factory);
    // the printer at work
    let (mut printed, mut on_table, mut most_left) = (0usize, 0usize, 0usize);
    let mut seen: Vec<usize> = Vec::new();
    for _ in 0..(40.0 / DT) as usize {
        g.step();
        let l = g.factory.line.as_ref().unwrap();
        for &o in &l.parts {
            if !seen.contains(&o) {
                seen.push(o);
                printed += 1;
            }
        }
        most_left = most_left.max(l.parts.len());
        if l.stage == crate::factory::Stage::Body && on_table == 0 {
            on_table = l
                .parts
                .iter()
                .filter(|&&o| {
                    g.objs[o].body.is_some_and(|b| {
                        let p = g.body_at(b);
                        p.x > PRINTER[0]
                            && p.x < 93.5
                            && (p.z - PRINTER[1]).abs() < 1.4
                            && p.y > 0.85
                    })
                })
                .count();
        }
        if matches!(l.stage, crate::factory::Stage::To(2)) {
            break;
        }
    }
    let left = g.factory.line.as_ref().unwrap().parts.len();
    println!(
        "FACTORY printer: {printed} parts printed, {on_table} on the table when the body station began, {left} left after it"
    );
    assert!(printed >= 4 && on_table == printed && left == 0);
    assert!(until_done(&mut g, 1, 200.0));
    let d = g.factory.done[0].clone();
    let f = &g.vehs[d.slot].file;
    let mut stock = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
    tune(&mut stock);
    let (p, _) = pose(&g.world, g.vehs[d.slot].built.chassis).unwrap();
    println!(
        "FACTORY electric sedan: motor {} ({:.0} N·m, {:.0} kW, reduction {:.2}), springs' longest {:.3} against {:.3} m, grip {:.3} against {:.3}; it waits at ({:.2}, {:.2}), {:?} s after it rolled off",
        f.engine.electric,
        f.engine.torque,
        f.engine.power,
        f.gearbox.final_ratio,
        f.wheels.suspension[1],
        stock.wheels.suspension[1],
        f.wheels.grip,
        stock.wheels.grip,
        p.x,
        p.z,
        d.arrived.map(|a| (a - d.rolled) as f32 * DT)
    );
    assert!(f.engine.electric);
    assert!((f.wheels.suspension[1] - (stock.wheels.suspension[1] - 0.05)).abs() < 1e-4);
    assert!((f.wheels.grip / stock.wheels.grip - 1.12).abs() < 1e-4);
    assert!(d.arrived.is_some() && p.z > crate::factory::STATIONS[3] + 3.0 && p.z < 243.5);
}

/// Where a car the factory delivers to `FACTORY_TRACE_TO` (garage, pits, dealer) is every 5 s.
/// `cargo test -p play --release factory_trace -- --ignored --nocapture`
#[test]
#[ignore = "a measure"]
fn factory_trace() {
    let mut g = town();
    let to = std::env::var("FACTORY_TRACE_TO").unwrap_or_else(|_| "garage".into());
    let place = crate::factory::Place::named(&to).unwrap_or(crate::factory::Place::Garage);
    order(&mut g, "sedan", place, crate::factory::Spec::default());
    for t in 0..(300.0 / DT) as usize {
        g.step();
        if t % 150 == 0
            && let Some(r) = g.factory.runs.first()
            && let Some((p, _)) = pose(&g.world, g.vehs[r.slot].built.chassis)
        {
            println!(
                "TRACE {:.0} s: at ({:.1}, {:.1}) stuck {}",
                t as f32 * DT,
                p.x,
                p.z,
                r.driver.stuck
            );
        }
        if !g.factory.done.is_empty() {
            println!(
                "TRACE done at {:.0} s: {:?}",
                t as f32 * DT,
                g.factory.done[0].arrived.is_some()
            );
            break;
        }
    }
}
