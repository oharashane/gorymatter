//! D-150: the reversing camera. The page draws it from where the server says each vehicle's camera
//! sits; only cars and trucks have one.

use super::*;
use std::collections::BTreeSet;

/// The town's vehicles as the page is told them: each car on four wheels or more (its file's, or a
/// beam car's) has a reversing camera behind its back, and no bike, three-wheeler or helicopter has.
#[test]
fn cars_and_trucks_carry_a_reversing_camera_and_bikes_do_not() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.step();
    let w: Value = serde_json::from_str(&g.welcome(0)).expect("the welcome");
    let vehicles = w["vehicles"].as_array().expect("vehicles");
    let (mut with, mut without) = (BTreeSet::new(), BTreeSet::new());
    for (i, v) in vehicles.iter().enumerate() {
        let model = v["model"].as_str().expect("a model").to_string();
        let file = g.vehs.get(i).map(|veh| &veh.file);
        match v["rear"].as_array() {
            Some(at) => {
                let z = at[2].as_f64().expect("z");
                if let Some(f) = file {
                    assert!(f.rear_view(), "{model}");
                    assert!(z < -(f.chassis.size[2] as f64) / 2.0, "{model}: {at:?}");
                } else {
                    assert!(z < 0.0, "{model}: {at:?}");
                }
                with.insert(model);
            }
            None => {
                assert!(file.is_some_and(|f| !f.rear_view()), "{model} has none");
                without.insert(model);
            }
        }
    }
    eprintln!("with: {with:?}\nwithout: {without:?}");
    for m in ["motorbike", "ebike", "tuktuk", "heli"] {
        assert!(without.contains(m) && !with.contains(m), "{m}");
    }
    for m in ["sedan", "bus", "lowrider", "dump", "jeep3"] {
        assert!(with.contains(m), "{m}");
    }
}
