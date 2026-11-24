//! The race track's pits (D-136, inside the track since D-140): a worn car stopped in a pit box
//! made new, the garage's terminal building a track car and an 18-wheeler (never a helicopter),
//! and a walker under the highway's bridge from the north district into the pits.
//!
//!     cargo test -p play --release pits:: -- --test-threads=3

use super::*;
use crate::shop::{Order, PIT_MODELS};

/// A game stepped once (the track and its pits made), with a named player.
pub(super) fn game() -> (Game, u32) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let id = crate::laps::tests::joined(&mut g, "Ann");
    g.step();
    (g, id)
}

/// Player `k` on foot at `at` (x, z), on what is there.
pub(super) fn put(g: &mut Game, k: usize, x: f32, z: f32) {
    put_from(g, k, x, z, 8.0);
}

/// The same, on what is under `from` m up (under a ceiling: the hospital's ground floor).
fn put_from(g: &mut Game, k: usize, x: f32, z: f32, from: f32) {
    let y = g.floor_at(x, z, from) + 0.05;
    let cid = g.players[k].character.unwrap();
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(Vec3::new(x, y, z)))
        .unwrap();
    g.players[k].vel = Vec3::ZERO;
}

/// The gate in the fence under the bridge named `name` (D-140's addition: "north-west street",
/// "north-east street", "pit garage") swung open, both leaves past 85 degrees.
pub(super) fn open_gate(g: &mut Game, name: &str) {
    let i = g
        .gates
        .iter()
        .position(|d| d.name == name)
        .unwrap_or_else(|| panic!("the {name} gate"));
    g.set_gate(i, true);
    for _ in 0..240 {
        g.step();
    }
    assert!(
        (0..2).all(|l| g.gate_angle(i, l).unwrap() > 85.0),
        "the {name} gate shut"
    );
}

/// From the pit garage's pad north out of its bay over its box into the pit lane, turning west down
/// it (D-140's fifth addition): the marks to drive.
pub(super) fn pad_to_lane(g: &Game, p: &city::Pits) -> Vec<Vec3> {
    let h0 = g.city.half + city::HW_VERGE;
    let lane = (p.boxes[0][3] + h0 + city::TRACK_IN - 2.6) / 2.0;
    // (straight out of the middle bay north over its box, then west down the lane: the garage
    // inside the track's gates behind the boxes since D-140's fifth addition)
    vec![
        Vec3::new(p.pad[0], 0.0, p.pad[2]),
        Vec3::new(p.pad[0], 0.0, lane - 5.0),
        Vec3::new(p.pad[0] - 10.0, 0.0, lane),
    ]
}

/// A sedan as the game tunes it set down at (x, z) facing `heading` degrees: its slot.
pub(super) fn sedan_at(g: &mut Game, x: f32, z: f32, heading: f32) -> usize {
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "sedan")
        .expect("a sedan");
    let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    let y = g.floor_at(x, z, 3.0);
    g.spawn_vehicle(model, file, group, Vec3::new(x, y, z), heading, false, None)
        .unwrap()
}

/// A worn sedan (a round in its nose) stopped in a pit box is made new, as in the auto shop's
/// repair bay; one that is not worn is left alone.
#[test]
fn a_worn_car_stopped_in_a_pit_box_is_made_new() {
    let (mut g, _) = game();
    let b = g.city.pits.as_ref().unwrap().boxes[1];
    let slot = sedan_at(&mut g, (b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0, 0.0);
    g.vehs[slot].shots = 1;
    assert!(g.worn(slot));
    let n = g.events.len();
    let mut made_new = None;
    for t in 0..600 {
        g.step();
        if g.events[n..].iter().any(|e| e["k"] == "repaired") {
            made_new = Some(t);
            break;
        }
    }
    println!(
        "PIT BOX: a worn sedan in the middle box made new after {made_new:?} ticks; worn after: {}",
        g.worn(slot)
    );
    assert!(made_new.is_some(), "not made new in 10 s");
    assert!(!g.worn(slot), "still worn");
    // whole, it is left alone
    let n = g.events.len();
    for _ in 0..300 {
        g.step();
    }
    assert!(!g.events[n..].iter().any(|e| e["k"] == "repaired"));
}

/// The garage's terminal: walked up to, it builds a track car on the pad facing down the pit lane;
/// it never builds a helicopter; away from it, nothing.
#[test]
fn the_pit_garage_builds_a_track_car_and_never_a_helicopter() {
    assert!(PIT_MODELS.iter().all(|(m, _)| *m != crate::heli::MODEL));
    assert!(
        ["trackcar", "rally", "semi"]
            .iter()
            .all(|m| PIT_MODELS.iter().any(|(p, _)| p == m))
    );
    let (mut g, id) = game();
    let p = g.city.pits.clone().unwrap();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let order = |model: &str| Order {
        order: "build".into(),
        model: Some(model.into()),
        paint: None,
    };
    let count = |g: &Game, m: &str| g.vehs.iter().filter(|v| v.model == m).count();
    // away from it: nothing
    let before = count(&g, "trackcar");
    g.order(id, order("trackcar"));
    assert_eq!(count(&g, "trackcar"), before);
    put(&mut g, k, p.kiosk[0], p.kiosk[2] - 1.0);
    g.order(id, order(crate::heli::MODEL));
    assert_eq!(count(&g, crate::heli::MODEL), 1, "the pad's helicopter");
    g.order(id, order("trackcar"));
    assert_eq!(count(&g, "trackcar"), before + 1);
    let slot = g.vehs.iter().rposition(|v| v.model == "trackcar").unwrap();
    for _ in 0..30 {
        g.step();
    }
    let (at, rot) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let way = rot * Vec3::Z;
    println!(
        "PIT GARAGE: the track car at ({:.1}, {:.1}), the pad ({:.1}, {:.1}), facing ({:.2}, {:.2})",
        at.x, at.z, p.pad[0], p.pad[2], way.x, way.z
    );
    assert!((at - Vec3::from(p.pad)).with_y(0.0).length() < 1.5);
    // (north, to the pit garage's gate and the pit lane beyond: the garage by the factory since
    // D-140's addition, where its pad faced down the lane)
    assert!(way.z > 0.99, "facing north to the pits");
}

/// The 18-wheeler from the garage's terminal: its tractor on its pad in the pit lane facing down it,
/// its trailer coupled behind; asked again, the same two made again, still one rig.
#[test]
fn the_pit_garage_builds_an_18_wheeler() {
    let (mut g, id) = game();
    let p = g.city.pits.clone().unwrap();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    put(&mut g, k, p.kiosk[0], p.kiosk[2] - 1.0);
    let order = Order {
        order: "build".into(),
        model: Some("semi".into()),
        paint: None,
    };
    let semis = |g: &Game| g.vehs.iter().filter(|v| v.model == "semi").count();
    let before = semis(&g);
    g.order(id, order.clone());
    assert_eq!(semis(&g), before + 1);
    let (t, r) = g.pit_rig.expect("the rig");
    assert_eq!((g.vehs[t].model, g.vehs[r].model), ("semi", "trailer"));
    assert!(g.hitch_of(t).is_some_and(|h| h.trailer == r));
    for _ in 0..60 {
        g.step();
    }
    let (tp, _) = pose(&g.world, g.vehs[t].built.chassis).unwrap();
    let (rp, _) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
    println!(
        "PIT RIG: the tractor at ({:.1}, {:.1}), the trailer's middle at ({:.1}, {:.1})",
        tp.x, tp.z, rp.x, rp.z
    );
    // (on its own pad in the pit lane facing down it, west, its trailer behind it to the east: a
    // rig is longer than the garage's bay, D-140's fifth addition)
    assert!((tp - Vec3::from(p.rig_pad)).with_y(0.0).length() < 2.0);
    assert!(rp.x > tp.x + 5.0, "the trailer behind it");
    g.order(id, order);
    assert_eq!(semis(&g), before + 1, "a second rig");
    assert_eq!(g.pit_rig, Some((t, r)));
}

/// Player `k` walks along `marks` (on the ground) for at most `secs`: how many it reached, its
/// feet's highest, their height where it crossed `over_z` (if it did), where it ended.
pub(super) fn walk_marks(
    g: &mut Game,
    k: usize,
    marks: &[Vec3],
    over_z: f32,
    secs: f32,
) -> (usize, f32, Option<f32>, Vec3) {
    let feet = |g: &Game| {
        let cid = g.players[k].character.unwrap();
        Vec3::from(g.world.character(cid).unwrap().position())
    };
    let (mut m, mut highest, mut over) = (0, f32::MIN, None);
    let mut last = feet(g);
    for _ in 0..(secs / DT) as usize {
        let at = feet(g);
        highest = highest.max(at.y);
        if (last.z - over_z) * (at.z - over_z) <= 0.0 && over.is_none() && last.z != at.z {
            over = Some(at.y);
        }
        last = at;
        let to = marks[m] - at.with_y(0.0);
        if to.length() < 0.6 {
            m += 1;
            if m == marks.len() {
                break;
            }
            continue;
        }
        let input = &mut g.players[k].input;
        input.yaw = (-to.x).atan2(-to.z);
        input.f = 1.0;
        g.step();
    }
    g.players[k].input.f = 0.0;
    (m, highest, over, feet(g))
}

/// Under the bridge into the pits (D-140; the owner: "turn the north part of the highway into a
/// bridge so that you can access the bldgs under the highway"): a player walks from beside the auto
/// shop's block up the street that runs on north from the one you start in, through its gate in the
/// fence under the deck (both streets' gates opened first, D-140's addition), under the highway's
/// deck past the stand, and out into the pit lane under the deck's edge, on the ground all the way;
/// then along the way behind the stand and race control to the east street, and back down it.
#[test]
fn a_walker_goes_under_the_bridge_into_the_pits() {
    let (mut g, id) = game();
    let p = g.city.pits.clone().unwrap();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    // (the streets' gates in the fence under the deck opened first, D-140's addition)
    open_gate(&mut g, "north-west street");
    open_gate(&mut g, "north-east street");
    let h0 = g.city.half + city::HW_VERGE;
    let deck = h0 + city::HW_WIDTH / 2.0;
    let (west, east) = (g.city.streets[1], g.city.streets[2]);
    let lane = (p.boxes[0][3] + h0 + city::TRACK_IN - 2.6) / 2.0;
    let into = vec![Vec3::new(west, 0.0, h0 - 12.0), Vec3::new(west, 0.0, lane)];
    let back = vec![
        Vec3::new(west, 0.0, p.behind),
        Vec3::new(east, 0.0, p.behind),
        Vec3::new(east, 0.0, h0 - 30.0),
    ];
    for (way, marks, from) in [
        ("into the pits", into, Vec3::new(west, 0.0, h0 - 30.0)),
        ("out of them", back, Vec3::new(west, 0.0, lane)),
    ] {
        put(&mut g, k, from.x, from.z);
        let (m, highest, over, end) = walk_marks(&mut g, k, &marks, deck, 80.0);
        println!(
            "UNDER THE BRIDGE, {way}: {m} of {} marks; under the deck's middle at {over:?} m up, {highest:.2} at the highest; ended at ({:.1}, {:.2}, {:.1})",
            marks.len(),
            end.x,
            end.y,
            end.z
        );
        assert_eq!(m, marks.len(), "{way}: stuck");
        assert!(
            highest < 0.5 && over.is_some_and(|y| y < 0.5),
            "{way}: off the ground"
        );
    }
}

/// The car park by the dealership: its cars parked in it, asleep, off, their hand brakes on, inside
/// the highway's band, clear of the dealership and the helicopter's pad; and the sedan that left it
/// for the fountain where players start (D-140) parked there.
#[test]
fn the_car_park_has_its_cars() {
    let (mut g, _) = game();
    for _ in 0..60 {
        g.step();
    }
    let p = g.city.pits.clone().unwrap();
    let h0 = g.city.half + city::HW_VERGE;
    let [x0, z0, x1, z1] = p.park;
    assert!(z1 < h0 && z0 > g.city.half, "inside the highway's band");
    assert!(z0 > 210.0 || x1 < -112.0 || x0 > -52.0, "on the dealership");
    assert!(
        (Vec3::new((x0 + x1) / 2.0, 0.0, (z0 + z1) / 2.0)
            - Vec3::new(crate::heli::PAD[0], 0.0, crate::heli::PAD[1]))
        .length()
            > 30.0
    );
    assert_eq!(p.parked.len(), 5);
    let start = Vec3::from(g.city.start);
    for (model, at, _) in p.parked.iter().chain(&g.city.start_cars) {
        let s = g
            .vehs
            .iter()
            .position(|v| {
                v.model == *model
                    && pose(&g.world, v.built.chassis).is_some_and(|(q, _)| {
                        q.with_y(0.0).distance(Vec3::from(*at).with_y(0.0)) < 0.5
                    })
            })
            .unwrap_or_else(|| panic!("no {model} at {at:?}"));
        let v = &g.vehs[s];
        assert!(
            v.driver.is_none() && v.ign.run == ignition::Run::Off,
            "{model}"
        );
        let b = g.world.body(v.built.chassis).unwrap();
        let vel = Vec3::from(b.linear_velocity()).length();
        println!(
            "CAR PARK {model} at {at:?}: active {}, {vel:.3} m/s",
            b.is_active()
        );
        assert!(vel < 0.05, "{model} moving");
    }
    assert!(
        g.city
            .start_cars
            .iter()
            .all(|c| Vec3::from(c.1).distance(start) < 12.0)
    );
}

/// What a drive along marks did: whether it got to the last, the crashes it had (the game's
/// `crash` events within 8 m of it), the furthest it strayed from the marks' line, and its
/// slowest and fastest (km/h).
#[derive(Debug)]
pub(super) struct Drove {
    pub(super) reached: bool,
    pub(super) crashes: usize,
    pub(super) strayed: f32,
    slowest: f32,
    fastest: f32,
}

/// Player `k` drives vehicle `slot` along `marks` (on the ground) holding `kmh`, steering at the
/// line ahead as the tests' drivers do and shifting up as a driver does (off the gas for the
/// paddle), for at most `secs`.
pub(super) fn drive_marks(
    g: &mut Game,
    k: usize,
    slot: usize,
    marks: &[Vec3],
    kmh: f32,
    secs: f32,
) -> Drove {
    let mut line: Vec<Vec3> = Vec::new();
    for w in marks.windows(2) {
        let n = w[0].distance(w[1]).ceil().max(1.0) as usize;
        line.extend((0..n).map(|i| w[0].lerp(w[1], i as f32 / n as f32)));
    }
    line.push(*marks.last().unwrap());
    let ch = g.vehs[slot].built.chassis;
    // (crashes counted from a second on: a car set down at speed reads its first tick's velocity
    // change as one, and its springs' settling as a bump)
    let mut n0 = g.events.len();
    let (mut near, mut strayed, mut slowest, mut fastest) = (0usize, 0.0f32, f32::MAX, 0.0f32);
    let mut reached = false;
    for t in 0..(secs / DT) as usize {
        let Some((p, r)) = pose(&g.world, ch) else {
            break;
        };
        let vel = Vec3::from(g.world.body(ch).unwrap().linear_velocity());
        let speed = vel.dot(r * Vec3::Z) * 3.6;
        let to = (near + 40).min(line.len());
        let flat = |q: Vec3| (q - p).with_y(0.0).length();
        if let Some(i) = (near..to).min_by(|&a, &b| flat(line[a]).total_cmp(&flat(line[b]))) {
            near = i;
        }
        strayed = strayed.max(flat(line[near]));
        if t == 60 {
            n0 = g.events.len();
        }
        if t > 30 {
            slowest = slowest.min(speed);
        }
        fastest = fastest.max(speed);
        if near + 2 >= line.len() {
            reached = true;
            break;
        }
        let ahead = line[(near + 6 + (speed / 3.6 * 0.6).max(0.0) as usize).min(line.len() - 1)];
        let f = (r * Vec3::Z).with_y(0.0).normalize_or_zero();
        let want = (ahead - p).with_y(0.0).normalize_or_zero();
        let err = f.cross(want).y.atan2(f.dot(want));
        let gas = if speed > kmh + 6.0 {
            -0.6
        } else {
            (0.4 + 0.12 * (kmh - speed)).clamp(0.0, 1.0)
        };
        // (a paddle up off the gas at the shift-up revs, as a driver shifts, D-85)
        let road = g.turned_revs(seats::Car::Jolt(slot), g.vehs[slot].gear);
        let v = &g.vehs[slot];
        let top = v.file.gearbox.ratios.len() as i32;
        let up = gas > 0.0
            && v.gear >= 1
            && v.gear < top
            && road > v.file.engine.shift[0]
            && v.gear == v.want;
        let input = &mut g.players[k].input;
        input.s = (-err / 0.35).clamp(-1.0, 1.0);
        input.f = if up { 0.0 } else { gas };
        if up {
            input.ups += 1;
        }
        g.step();
    }
    if std::env::var_os("PIT_DEBUG").is_some() {
        for e in g.events[n0..].iter().filter(|e| e["k"] == "crash") {
            eprintln!("PIT CRASH {e}");
        }
    }
    let crashes = g.events[n0..]
        .iter()
        .filter(|e| e["k"] == "crash")
        .filter(|e| {
            let a = &e["at"];
            let at = Vec3::new(
                a[0].as_f64().unwrap_or(0.0) as f32,
                a[1].as_f64().unwrap_or(0.0) as f32,
                a[2].as_f64().unwrap_or(0.0) as f32,
            );
            marks
                .iter()
                .any(|m| m.with_y(0.0).distance(at.with_y(0.0)) < 80.0)
        })
        .count();
    g.players[k].input.f = 0.0;
    g.players[k].input.s = 0.0;
    Drove {
        reached,
        crashes,
        strayed,
        slowest,
        fastest,
    }
}

/// A fresh `model` (as the game tunes it) set down at `at` facing west at `kmh`, in a gear for it,
/// player `k` at its wheel with its engine running: its slot.
pub(super) fn at_speed(g: &mut Game, k: usize, model: &'static str, at: Vec3, kmh: f32) -> usize {
    let slot = (0..g.vehs.len())
        .find(|&s| g.vehs[s].model == model)
        .unwrap_or_else(|| {
            (0..g.vehs.len())
                .find(|&s| g.vehs[s].model == "sedan")
                .unwrap()
        });
    let group = g.vehs[slot].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    let y = g.floor_at(at.x, at.z, 3.0);
    let slot = g
        .spawn_vehicle(
            model,
            file,
            group,
            Vec3::new(at.x, y + 0.2, at.z),
            -90.0,
            false,
            None,
        )
        .unwrap();
    g.enter_running(k, slot).expect("in it");
    let gear = if kmh >= 90.0 {
        4
    } else if kmh >= 55.0 {
        3
    } else {
        2
    };
    g.set_gear(slot, gear);
    let bodies: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
        .chain(g.vehs[slot].built.panels.iter().map(|p| p.body))
        .collect();
    for &b in &bodies {
        if let Ok(mut b) = g.world.body_mut(b) {
            b.activate();
            let _ = b.set_linear_velocity((Vec3::NEG_X * kmh / 3.6).into());
        }
    }
    slot
}

/// The pit lane's way in and out (D-136's addition): from the track's middle into the lane past
/// the pit wall's east end, and from the lane past its west end back out to the track's middle.
pub(super) fn pit_paths(g: &Game) -> (Vec<Vec3>, Vec<Vec3>) {
    let h0 = g.city.half + city::HW_VERGE;
    let mid = h0 + city::TRACK_IN + city::TRACK_WIDTH / 2.0;
    let p = g.city.pits.as_ref().unwrap();
    let lane = (p.boxes[0][3] + h0 + city::TRACK_IN - 2.6) / 2.0;
    let run = city::PIT_WALL_RUN;
    let into = vec![
        Vec3::new(140.0, 0.0, mid),
        Vec3::new(city::PITS_HALF - 2.0, 0.0, mid),
        Vec3::new(run, 0.0, lane),
        Vec3::new(run - 25.0, 0.0, lane),
    ];
    let out = vec![
        Vec3::new(-run + 45.0, 0.0, lane),
        Vec3::new(-run, 0.0, lane),
        Vec3::new(-city::PITS_HALF + 2.0, 0.0, mid),
        Vec3::new(-125.0, 0.0, mid),
    ];
    (into, out)
}

/// A sedan as the game tunes it goes into the pit lane from the track at 60 km/h, and out of it
/// back onto the track at 60, with no crash on the way.
#[test]
fn a_sedan_goes_in_and_out_of_the_pits_at_speed() {
    let (mut g, id) = game();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let (into, out) = pit_paths(&g);
    let slot = at_speed(&mut g, k, "sedan", into[0], 60.0);
    let a = drive_marks(&mut g, k, slot, &into, 60.0, 30.0);
    g.quit_vehicle(k);
    let slot = at_speed(&mut g, k, "sedan", out[0], 60.0);
    let b = drive_marks(&mut g, k, slot, &out, 60.0, 30.0);
    println!("PIT LANE: in at 60 km/h {a:?}; out at 60 km/h {b:?}");
    assert!(a.reached && a.crashes == 0 && a.strayed < 3.0, "in: {a:?}");
    assert!(b.reached && b.crashes == 0 && b.strayed < 3.0, "out: {b:?}");
}

/// A measure: the fastest a sedan and the track car take the pit lane's way in and its way out
/// with no crash, straying under 3 m: `cargo test -p play --release pit_lane_speeds -- --ignored
/// --nocapture`.
#[test]
#[ignore = "a measure: cargo test pit_lane_speeds -- --ignored --nocapture"]
fn pit_lane_speeds() {
    let models: Vec<String> = std::env::var("PIT_MODELS")
        .map(|v| v.split(',').map(String::from).collect())
        .unwrap_or(vec!["sedan".into(), "trackcar".into()]);
    let ways: Vec<(&str, usize)> = match std::env::var("PIT_WAYS").as_deref() {
        Ok("in") => vec![("in", 0)],
        Ok("out") => vec![("out", 1)],
        _ => vec![("in", 0), ("out", 1)],
    };
    for model in models
        .iter()
        .map(|m| -> &'static str { Box::leak(m.clone().into_boxed_str()) })
    {
        for &(way, which) in &ways {
            let mut best = None;
            let speeds: Vec<f32> = std::env::var("PIT_KMH")
                .ok()
                .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
                .unwrap_or(vec![40.0, 60.0, 80.0, 100.0, 120.0, 140.0]);
            for &kmh in &speeds {
                let (mut g, id) = game();
                let k = g.players.iter().position(|q| q.id == id).unwrap();
                let (into, out) = pit_paths(&g);
                let marks = if which == 0 { into } else { out };
                let slot = at_speed(&mut g, k, model, marks[0], kmh);
                let d = drive_marks(&mut g, k, slot, &marks, kmh, 30.0);
                let clean = d.reached && d.crashes == 0 && d.strayed < 3.0;
                println!("PIT SPEED {model} {way} at {kmh} km/h: clean {clean}; {d:?}");
                if clean {
                    best = Some(kmh);
                }
            }
            println!("PIT SPEED {model} {way}: the fastest clean {best:?} km/h");
        }
    }
}

/// The 18-wheeler the garage's terminal builds drives off its pad in the pit lane (D-140's fifth
/// addition), down the lane and out past the pit wall's west end onto the track, its trailer coupled
/// all the way, nothing struck.
#[test]
fn the_18_wheeler_drives_out_of_the_pits_onto_the_track() {
    let (mut g, id) = game();
    let p = g.city.pits.clone().unwrap();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    put(&mut g, k, p.kiosk[0], p.kiosk[2] - 1.0);
    g.order(
        id,
        Order {
            order: "build".into(),
            model: Some("semi".into()),
            paint: None,
        },
    );
    let (t, r) = g.pit_rig.expect("the rig");
    g.enter_running(k, t).expect("in the tractor");
    for _ in 0..60 {
        g.step();
    }
    let h0 = g.city.half + city::HW_VERGE;
    let mid = h0 + city::TRACK_IN + city::TRACK_WIDTH / 2.0;
    let run = city::PIT_WALL_RUN;
    let lane = (p.boxes[0][3] + h0 + city::TRACK_IN - 2.6) / 2.0;
    // (from its pad in the lane, already facing down it)
    let mut marks = vec![Vec3::from(p.rig_pad).with_y(0.0)];
    marks.extend([
        Vec3::new(-run, 0.0, lane),
        Vec3::new(-city::PITS_HALF + 2.0, 0.0, mid),
        Vec3::new(-150.0, 0.0, mid),
    ]);
    let d = drive_marks(&mut g, k, t, &marks, 25.0, 120.0);
    let (tp, _) = pose(&g.world, g.vehs[t].built.chassis).unwrap();
    let (rp, _) = pose(&g.world, g.vehs[r].built.chassis).unwrap();
    let hitched = g
        .hitch_of(t)
        .is_some_and(|h| h.trailer == r && h.joint.is_some());
    println!(
        "PIT RIG OUT: {d:?}; the tractor at ({:.1}, {:.1}), the trailer at ({:.1}, {:.1}), coupled {hitched}",
        tp.x, tp.z, rp.x, rp.z
    );
    assert!(d.reached && d.crashes == 0, "{d:?}");
    assert!(hitched, "the trailer came off");
    let on_track = |q: Vec3| (q.z - mid).abs() < city::TRACK_WIDTH / 2.0 + 1.0;
    assert!(
        on_track(tp) && rp.x < -city::PITS_HALF,
        "the rig not out on the track"
    );
}

/// The start behind the footbridge (D-136's second addition; the owner: "let's move the starting
/// line to be after the walk over, so that coming out of the pit takes you to the line up for
/// starting"): a sedan built on the pit garage's pad, driven north out of its bay over its box (the
/// garage behind the boxes since D-140's fifth addition), down the lane and out past the pit
/// wall's west end, rolls straight into the grid's row on the side nearer the pits (the inner row
/// since they moved inside the track, D-140) and stops in its last box, in it as the race counts
/// one, nothing struck on the way.
#[test]
fn out_of_the_pits_onto_the_grid() {
    let (mut g, id) = game();
    let p = g.city.pits.clone().unwrap();
    let tr = g.city.track.clone().unwrap();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let slot = sedan_at(&mut g, p.pad[0], p.pad[2], p.heading);
    g.enter_running(k, slot).expect("at its wheel");
    for _ in 0..60 {
        g.step();
    }
    let h0 = g.city.half + city::HW_VERGE;
    let mid = h0 + city::TRACK_IN + city::TRACK_WIDTH / 2.0;
    let lane = (p.boxes[0][3] + h0 + city::TRACK_IN - 2.6) / 2.0;
    // (the inner row's last box: the furthest back of those nearer the pits)
    let (at, way) = *tr
        .grid
        .iter()
        .filter(|(m, _)| m.z < mid)
        .min_by(|a, b| {
            (a.0 - tr.line[0])
                .dot(tr.forward)
                .total_cmp(&(b.0 - tr.line[0]).dot(tr.forward))
        })
        .expect("the inner row");
    let run = city::PIT_WALL_RUN;
    let mut marks = pad_to_lane(&g, &p);
    marks.extend([Vec3::new(-run, 0.0, lane), at - way * 8.0, at + way]);
    let d = drive_marks(&mut g, k, slot, &marks, 15.0, 90.0);
    g.players[k].input.f = -1.0;
    for _ in 0..180 {
        g.step();
    }
    g.players[k].input.f = 0.0;
    let (q, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let off = (q - at).with_y(0.0);
    let (along, across) = (off.dot(way), off.cross(way).y);
    println!(
        "PIT TO GRID: {d:?}; the box's middle at ({:.1}, {:.1}), {:.1} m behind the line; the sedan stopped at ({:.1}, {:.1}), {along:.2} m along and {across:.2} m across from it",
        at.x,
        at.z,
        -(at - tr.line[0]).dot(tr.forward),
        q.x,
        q.z
    );
    assert!(d.reached && d.crashes == 0, "{d:?}");
    assert!(along.abs() < 2.6 && across.abs() < 1.8, "not in the box");
}

/// The gantry's start lights low on its legs too (D-136's addition; the owner: "some cars can't
/// see the big board through the roof"): three screens on the lights' feed, the board's over the
/// track and one on each leg at a driver's eyes, every one showing the same rows.
#[test]
fn the_start_lights_are_on_the_gantrys_legs_too() {
    let (mut g, _) = game();
    for _ in 0..5 {
        g.step();
    }
    let lights: Vec<usize> = (0..g.screens.len())
        .filter(|&i| g.screens[i].feed == crate::screen::Feed::Lights)
        .collect();
    let heights: Vec<f32> = lights.iter().map(|&i| g.screens[i].at.y).collect();
    println!(
        "GANTRY LIGHTS: {} screens on the lights' feed, their middles {heights:?} m up",
        lights.len()
    );
    assert_eq!(lights.len(), 3);
    assert_eq!(heights.iter().filter(|&&y| y > 1.0 && y < 1.8).count(), 2);
    let rows = &g.screens[lights[0]].rows;
    assert!(lights.iter().all(|&i| &g.screens[i].rows == rows));
}

/// The help points by the race track's wall (D-136's addition; the owner: "add a little 911/help
/// thing under the lamps along the track along the wall but not too obtrusive, click the help
/// button and be teleported back to the pit"): one under each highway lamp, its button a little
/// over a metre over the grass at its foot; E on one on foot, and from a car's seat beside it,
/// sets you down in the pits, the car left where it was.
#[test]
fn a_help_point_by_the_track_sends_you_to_the_pits() {
    let (mut g, id) = game();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let p = g.city.pits.clone().unwrap();
    let help = g.city.help.clone();
    let ups: Vec<f32> = help
        .iter()
        .map(|&(b, n)| b.y - g.floor_at(b.x + n.x * 0.6, b.z + n.z * 0.6, b.y + 1.0))
        .collect();
    let (lo, hi) = ups
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), &u| (a.min(u), b.max(u)));
    println!(
        "HELP POINTS: {} of them; their buttons {lo:.2} to {hi:.2} m over the ground before them",
        help.len()
    );
    // (one a highway lamp, those at the gates' mouths and over the pits aside, D-140)
    assert!(help.len() >= 40, "{}", help.len());
    assert!(lo > 1.0 && hi < 1.6);
    let g0 = p.ground;
    let in_pits = |q: Vec3| q.x > g0[0] && q.x < g0[2] && q.z > g0[1] && q.z < g0[3] && q.y < 1.0;
    // (one on the east straight, its middle third: the north's over the pits are gone)
    let i = (0..help.len())
        .filter(|&i| help[i].1.x > 0.9 && help[i].0.z.abs() < 60.0 && help[i].0.z.abs() > 15.0)
        .min_by(|&a, &b| help[a].0.z.abs().total_cmp(&help[b].0.z.abs()))
        .expect("one on the east straight");
    let (b, n) = help[i];
    let feet = |g: &Game| {
        Vec3::from(
            g.world
                .character(g.players[k].character.unwrap())
                .unwrap()
                .position(),
        )
    };
    // on foot
    put(&mut g, k, b.x + n.x * 1.0, b.z + n.z * 1.0);
    for _ in 0..10 {
        g.step();
    }
    g.look_at(k, b);
    assert_eq!(g.usable(k), Some(usable::Use::Help(i)), "on foot");
    g.use_it(k, usable::Use::Help(i));
    g.step();
    // (zapped there by the robots' zap, D-193: its sinking, run and rising waited out)
    g.settle_transits();
    let walked = feet(&g);
    // from a car's seat beside it, facing along the wall
    let along = Vec3::new(-n.z, 0.0, n.x);
    let car = sedan_at(
        &mut g,
        b.x + n.x * 1.6,
        b.z + n.z * 1.6,
        along.x.atan2(along.z).to_degrees(),
    );
    g.enter_running(k, car).expect("at its wheel");
    for _ in 0..30 {
        g.step();
    }
    // (seated, the look turns from the car's nose: to the right, where the wall is)
    g.players[k].input.look = [-1.2, 0.0];
    g.step();
    let u = g.usable(k);
    let seat = Some(usable::Use::Help(i));
    if u == seat {
        g.use_it(k, usable::Use::Help(i));
    }
    g.step();
    g.settle_transits();
    let drove = g.players[k].character.map_or(Vec3::NAN, |_| feet(&g));
    let (left, _) = pose(&g.world, g.vehs[car].built.chassis).unwrap();
    println!(
        "HELP POINT {i} at ({:.1}, {:.2}, {:.1}): on foot set down at ({:.1}, {:.2}, {:.1}); from the car's seat (E would use {u:?}) at ({:.1}, {:.2}, {:.1}), on foot {}, the car left at ({:.1}, {:.1})",
        b.x,
        b.y,
        b.z,
        walked.x,
        walked.y,
        walked.z,
        drove.x,
        drove.y,
        drove.z,
        matches!(g.players[k].mode, Mode::Walk),
        left.x,
        left.z
    );
    assert!(in_pits(walked), "on foot: not in the pits");
    assert_eq!(u, seat, "seated");
    assert!(in_pits(drove) && matches!(g.players[k].mode, Mode::Walk));
    assert!((left - b).with_y(0.0).length() < 4.0, "the car moved");
}

/// The hospital (D-136's addition; the owner: "inside the hospital we're need some doors that go
/// up to the helipad, and one room should contain a button to go to the race pit (for when ppl
/// die midrace)"): a player walks from the first corridor up the stairwell's four flights to the
/// roof by the helipad and back down (D-193's round two, where a lift's door took you up in a tick);
/// a player walks from the lobby through the middle room's doorway to its button, and E on it sends
/// them to the pits.
#[test]
fn the_hospitals_stairs_and_its_button_to_the_pits() {
    let (mut g, id) = game();
    let k = g.players.iter().position(|q| q.id == id).unwrap();
    let p = g.city.pits.clone().unwrap();
    let h = g.city.hospital.clone().unwrap();
    let feet = |g: &Game| {
        Vec3::from(
            g.world
                .character(g.players[k].character.unwrap())
                .unwrap()
                .position(),
        )
    };
    let settle = |g: &mut Game| {
        for _ in 0..20 {
            g.step();
        }
        // (zapped there by the robots' zap, D-193: waited out)
        g.settle_transits();
    };
    // up the stairs from the corridor to the roof, walked (D-193's round two: a lift took you up in
    // a tick), and down again
    // (`walk_marks` steers by the marks' places on the ground)
    let way: Vec<Vec3> = h.stairs.iter().map(|p| p.with_y(0.0)).collect();
    put_from(&mut g, k, way[0].x, way[0].z, 2.0);
    settle(&mut g);
    let (up_marks, highest, _, up) = walk_marks(&mut g, k, &way, f32::MAX, 30.0);
    settle(&mut g);
    let pad = [h.pad[0], h.pad[2]];
    let back: Vec<Vec3> = way.iter().rev().copied().collect();
    let (down_marks, _, _, down) = walk_marks(&mut g, k, &back, f32::MAX, 30.0);
    settle(&mut g);
    // the lobby to the button (laid out in the hospital's own frame and set down where its site
    // has it, D-180's stage 4b addition)
    let site = g.city.sites.hospital;
    let undo = site.undo();
    let (lobby0, doors0) = (undo.rect(h.lobby), undo.at(h.doors));
    let button = h.pits_button;
    let button0 = undo.point(button);
    let from = site.point(Vec3::new(lobby0[2] - 0.6, 0.0, doors0[2] - 1.1));
    put_from(&mut g, k, from.x, from.z, 2.0);
    let marks = [
        site.point(Vec3::new(lobby0[2] - 0.4, 0.0, button0.z)),
        site.point(Vec3::new(button0.x - 1.0, 0.0, button0.z)),
    ];
    let (m, _, _, at) = walk_marks(&mut g, k, &marks, f32::MAX, 20.0);
    settle(&mut g);
    g.look_at(k, button);
    let u = g.usable(k);
    g.use_it(k, usable::Use::HospitalPits);
    g.step();
    g.settle_transits();
    let sent = feet(&g);
    println!(
        "HOSPITAL: up the stairs, {up_marks} of {} turns, to ({:.1}, {:.2}, {:.1}) (the highest {highest:.2}), {:.1} m from the pad's middle; down, {down_marks} turns, to ({:.1}, {:.2}, {:.1}); walked {m} of {} marks to the button, at ({:.1}, {:.1}), E would use {u:?}; sent to ({:.1}, {:.2}, {:.1})",
        way.len(),
        up.x,
        up.y,
        up.z,
        Vec3::new(up.x - pad[0], 0.0, up.z - pad[1]).length(),
        down.x,
        down.y,
        down.z,
        marks.len(),
        at.x,
        at.z,
        sent.x,
        sent.y,
        sent.z
    );
    assert_eq!(up_marks, way.len(), "up every flight");
    assert!((up.y - h.pad[1]).abs() < 0.5, "not on the roof");
    assert_eq!(down_marks, way.len(), "down every flight");
    assert!(down.y < 1.0 && (down - way[0]).with_y(0.0).length() < 1.0);
    assert!((highest - h.pad[1]).abs() < 0.5);
    assert_eq!(m, marks.len(), "never got into the room");
    assert_eq!(u, Some(usable::Use::HospitalPits));
    let g0 = p.ground;
    assert!(sent.x > g0[0] && sent.x < g0[2] && sent.z > g0[1] && sent.z < g0[3]);
}
