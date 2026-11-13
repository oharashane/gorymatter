//! The reminder of a vehicle's own keys (D-162): what the server tells the page a vehicle has, its
//! file's keys, the hand-back of one that drives itself, its kits'; and the front loader's L.

use super::*;

/// A game on a pad of its own (the fishtail pad's place), player 0 joined, its first step taken.
fn pad() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 60.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(4000.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    g.step();
    g
}

/// Vehicle `slot` as the page is told of it with its objects (the welcome, a fitting).
fn told(g: &Game, slot: usize) -> Value {
    g.vehicles_json(true)[slot].clone()
}

fn keys_of(e: &Value) -> Vec<String> {
    e["keys"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|r| r[0].as_str().unwrap().to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// Every vehicle file reads, and the ones with keys of their own say them; a plain car says none;
/// the police car its siren, the lowrider its five switches, a vehicle that drives itself its
/// hand-back until it wears a kit, which then says its own; the cab's keys are its riders'; the
/// keys come with a vehicle's objects only.
#[test]
fn the_reminder_lists_what_the_vehicle_has() {
    for entry in std::fs::read_dir(repo_root().join("vehicles")).unwrap() {
        let p = entry.unwrap().path();
        if p.extension().is_some_and(|e| e == "toml") {
            let f = vehicle::load(&p).unwrap_or_else(|e| panic!("{p:?}: {e:?}"));
            for [k, what] in &f.keys {
                assert!(!k.is_empty() && !what.is_empty(), "{p:?}");
            }
        }
    }
    let mut g = pad();
    let at = |i: f32| Vec3::new(4000.0 + i * 8.0, 0.0, 0.0);
    let sedan = g.demo_car("sedan", at(-4.0), 0.0).unwrap();
    let police = g.demo_car("police", at(-3.0), 0.0).unwrap();
    let low = g.demo_car("lowrider", at(-2.0), 0.0).unwrap();
    let cab = g.demo_car("cab", at(-1.0), 0.0).unwrap();
    let taxi = g.demo_car("sedan", at(0.0), 0.0).unwrap();
    let kitted = g.demo_car("sedan", at(1.0), 0.0).unwrap();
    g.allow_self_drive(taxi, true);
    g.step();
    let e = told(&g, sedan);
    assert_eq!(e["name"], "sedan");
    assert!(
        e["keys"].is_null() && e["kits"].is_null() && e["riders"].is_null(),
        "{e}"
    );
    assert_eq!(keys_of(&told(&g, police)), ["L"]);
    assert_eq!(keys_of(&told(&g, low)), ["L", "F, B", "Z, X"]);
    let c = told(&g, cab);
    assert_eq!(keys_of(&c), ["1 to 9, 0", "X"]);
    assert_eq!(c["riders"], true);
    assert_eq!(keys_of(&told(&g, taxi)), ["T"]);
    // (with its objects only: between, the page keeps what it was told)
    assert!(g.vehicles_json(false)[police]["keys"].is_null());
    // (three kits on one car, and on the one that drives itself: T is the winch's there)
    let three: Vec<String> = ["plow", "winch", "saw"].map(String::from).to_vec();
    g.refit(kitted, None, Some(three.clone())).unwrap();
    g.refit(taxi, None, Some(three)).unwrap();
    for slot in [kitted, taxi] {
        let e = told(&g, slot);
        let kits: Vec<(String, Vec<String>)> = e["kits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| {
                let keys = k["keys"].as_array().unwrap();
                (
                    k["id"].as_str().unwrap().to_string(),
                    keys.iter()
                        .map(|r| r[0].as_str().unwrap().to_string())
                        .collect(),
                )
            })
            .collect();
        assert_eq!(
            kits,
            [
                ("plow".to_string(), vec!["L".to_string()]),
                ("winch".into(), vec!["T".into(), "G".into(), "V".into()]),
                ("saw".into(), vec!["Y".into()]),
            ],
            "{e}"
        );
        assert!(keys_of(&e).is_empty(), "{e}");
    }
    println!(
        "KEYS police {} · lowrider {} · cab {} · kitted {}",
        told(&g, police)["keys"],
        told(&g, low)["keys"],
        told(&g, cab)["keys"],
        told(&g, kitted)["kits"]
    );
}

/// The front loader's L (D-143's help: "the front loader: its bucket down, and L again up and
/// over"): its arms' motor is asked a new angle and the arms move; L again sends them back.
#[test]
fn the_front_loader_works_its_bucket_on_l() {
    let mut g = pad();
    let slot = g
        .demo_car(crate::trash::LOADER, Vec3::new(4000.0, 0.0, 0.0), 0.0)
        .unwrap();
    g.enter_running(0, slot).unwrap();
    for _ in 0..120 {
        g.step();
    }
    let arms = |g: &mut Game| {
        let w = &g.world;
        let a = g.vehs[slot]
            .built
            .powered(crate::trash::ARMS)
            .expect("its arms");
        (a.target(), a.angle(w).unwrap_or(f32::NAN))
    };
    let (t0, a0) = arms(&mut g);
    g.players[0].input.siren += 1;
    for _ in 0..360 {
        g.step();
    }
    let (t1, a1) = arms(&mut g);
    g.players[0].input.siren += 1;
    for _ in 0..360 {
        g.step();
    }
    let (t2, a2) = arms(&mut g);
    println!(
        "LOADER arms aimed {t0:?} at {:.1} deg; L: aimed {t1:?}, at {:.1} deg 6 s on; L again: aimed {t2:?}, at {:.1} deg",
        a0.to_degrees(),
        a1.to_degrees(),
        a2.to_degrees()
    );
    assert_ne!(t1, t0, "L asks its arms a new angle");
    assert!((a1 - a0).abs().to_degrees() > 5.0, "and they move");
    assert_ne!(t2, t1, "L again asks them back");
}
