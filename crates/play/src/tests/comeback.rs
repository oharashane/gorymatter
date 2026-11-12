//! D-113: the auto shop builds the tuk tuk, the muscle car, the hatchback, the station wagon and
//! the mini; the track car, the 18-wheeler and the school bus come home a minute after they are
//! taken (`comeback`).

use super::*;
use crate::comeback::{AFTER, AWAY, Kind, MOST};

/// A game with one player, stepped once (the garage and the track car are made at the first
/// step), and a floor 3 km long at x 1000 to take things to.
fn game() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 1500.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(1000.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    g.step();
    g
}

fn home_of(g: &Game, kind: Kind) -> usize {
    g.comebacks
        .iter()
        .position(|c| c.kind == kind)
        .expect("a home")
}

/// The one at home of `kind` taken: set down on the far floor `n` places along, as if driven
/// there (nobody in it).
fn take_away(g: &mut Game, kind: Kind, n: usize) {
    let i = home_of(g, kind);
    let home = g.comebacks[i].home.clone();
    let at = Vec3::new(
        1000.0 + 20.0 * (n % 3) as f32,
        0.0,
        -1400.0 + 40.0 * n as f32,
    );
    for &s in &home {
        g.despawn_vehicle(s);
    }
    match kind {
        Kind::Track | Kind::Bus | Kind::Car | Kind::Ebike | Kind::Ready => {
            let model = g.vehs[home[0]].model;
            let bay = city::Bay {
                model,
                name: model,
                at: [at.x, 0.0, at.z],
                heading: 0.0,
                spot: [at.x, 0.0, at.z],
                lines: None,
            };
            g.lot_vehicle(&bay, home[0]).expect("set down");
        }
        Kind::Rig => {
            let floor = g.floor_at(at.x, at.z, 3.0);
            g.respawn_rig_at(home[0], home[1], at.with_y(floor), 0.0);
        }
        Kind::Limo => {
            let floor = g.floor_at(at.x, at.z, 3.0);
            g.limo_into(home[0], home[1], at.with_y(floor), 0.0)
                .expect("set down");
        }
    }
}

/// How many of `model` stand in the world, the pit garage's ready ones left out.
fn standing(g: &Game, model: &str) -> usize {
    // (the pit garage's track cars standing ready are homes of their own, D-156: not counted)
    let ready: Vec<usize> = g
        .comebacks
        .iter()
        .filter(|c| c.kind == Kind::Ready)
        .flat_map(|c| c.home.iter().chain(c.taken.iter().flatten()).copied())
        .collect();
    g.vehs
        .iter()
        .enumerate()
        .filter(|(s, v)| {
            v.model == model && !ready.contains(s) && pose(&g.world, v.built.chassis).is_some()
        })
        .count()
}

/// Steps until home `i` has made `made` fresh ones (or `limit` s): the seconds it took.
fn until_made(g: &mut Game, i: usize, made: u32, limit: f32) -> f32 {
    for t in 1..=(limit / DT) as u32 {
        g.step();
        if g.comebacks[i].made >= made {
            return t as f32 * DT;
        }
    }
    f32::NAN
}

/// Where the one at home of `kind` stands from its home (m, along the ground), and whether it
/// is parked: off, in first, its hand brake on (and the rig's trailer hitched).
fn at_home(g: &Game, kind: Kind) -> (f32, bool, bool) {
    let c = &g.comebacks[home_of(g, kind)];
    let s = c.home[0];
    let off = (g.body_at(g.vehs[s].built.chassis) - c.at)
        .with_y(0.0)
        .length();
    let v = &g.vehs[s];
    let parked = v.ign.run == ignition::Run::Off && v.gear == 1;
    let hitched = kind == Kind::Track || g.hitch_of(s).is_some_and(|h| h.joint.is_some());
    (off, parked, hitched)
}

/// "the garage needs to be able to create the tuktuk, challenger, honda, station wagon, but not
/// the track car or the 18 wheeler", "garage should build the mini, but not the bus": each of the
/// five ordered at the terminal stands on its pad.
#[test]
fn the_shop_builds_the_five() {
    let models: Vec<&str> = shop::SHOP_MODELS.iter().map(|m| m.0).collect();
    for m in ["tuktuk", "muscle", "hatch", "wagon", "mini"] {
        assert!(models.contains(&m), "{m} on the menu");
    }
    for m in ["trackcar", "semi", "trailer", "bus"] {
        assert!(!models.contains(&m), "{m} not on the menu");
    }
    // (D-137: "dealership should stop producing police cars but not plow trucks / no monster
    // trucks, dump trucks, 18 wheelers, helicopters at dealership")
    for m in ["police", "monster", "dump", "heli", "trash", "loader"] {
        assert!(!models.contains(&m), "{m} not on the menu");
    }
    assert!(models.contains(&"dually"), "the plow on the menu");
    // (D-141's addition: "the dealership should be able to make one")
    assert!(models.contains(&"lowrider"), "the lowrider on the menu");
    // (D-155: the stretch limo, as the lowrider was added)
    assert!(models.contains(&"limo"), "the stretch limo on the menu");
    for model in ["tuktuk", "muscle", "hatch", "wagon", "mini"] {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        std::mem::forget(_rx);
        g.join(tx);
        let id = g.players[0].id;
        let dealer = g.city.dealer.clone().expect("a dealership");
        let cid = g.players[0].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(Vec3::new(dealer.kiosk[0], 0.2, dealer.kiosk[2] - 1.0)))
            .unwrap();
        g.step();
        let n0 = g.vehs.len();
        g.order(
            id,
            shop::Order {
                order: "build".into(),
                model: Some(model.into()),
                paint: None,
            },
        );
        for _ in 0..90 {
            g.step();
        }
        let pad = Vec3::from(dealer.pad);
        let slot = (n0..g.vehs.len())
            .find(|&s| g.vehs[s].model == model)
            .unwrap_or_else(|| panic!("no {model} built"));
        let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).expect("its chassis");
        let off = (p - pad).with_y(0.0).length();
        let v = &g.vehs[slot];
        println!(
            "SHOP D-113: a {model} {off:.2} m from the pad, upright {:.3}, paint {:?}, off {}",
            (r * Vec3::Y).y,
            v.paint,
            v.ign.run == ignition::Run::Off
        );
        assert!(off < 1.0 && (r * Vec3::Y).y > 0.98, "{model} on the pad");
        if model == "muscle" {
            assert_eq!(v.paint.as_deref(), Some(crate::fastcars::MUSCLE_PAINT));
        }
    }
}

/// The track car driven out of its garage: a fresh one in the garage a minute after it went
/// further than `AWAY` from its place, not sooner, parked; the one taken still where it was left.
#[test]
fn the_track_car_comes_home_a_minute_after() {
    let mut g = game();
    let i = home_of(&g, Kind::Track);
    let first = g.comebacks[i].home[0];
    let home = g.comebacks[i].at;
    // the door opened, in, out through it: W in first, then S
    g.set_garage_door(true);
    for _ in 0..180 {
        g.step();
    }
    g.enter_running(0, first).expect("in it");
    let (mut gone_at, mut t) = (None, 0u32);
    for k in 0..240 {
        g.players[0].input.f = if k < 72 { 1.0 } else { -1.0 };
        g.step();
        t += 1;
        let d = (g.body_at(g.vehs[first].built.chassis) - home)
            .with_y(0.0)
            .length();
        if gone_at.is_none() && d > AWAY {
            gone_at = Some(t);
        }
    }
    g.players[0].input.f = 0.0;
    let gone_at = gone_at.expect("driven out") as f32 * DT;
    let out = (g.body_at(g.vehs[first].built.chassis) - home)
        .with_y(0.0)
        .length();
    let made_after = until_made(&mut g, i, 1, 90.0) + t as f32 * DT - gone_at;
    let (off, parked, _) = at_home(&g, Kind::Track);
    let fresh = g.comebacks[i].home[0];
    println!(
        "COMEBACK track car: driven {out:.1} m out, past {AWAY} m at {gone_at:.2} s; a fresh one {made_after:.2} s after that, {off:.2} m from its place, parked {parked}, in slot {fresh} (the taken one {first}, {} standing)",
        standing(&g, "trackcar")
    );
    assert!(
        made_after >= AFTER && made_after < AFTER + 1.0,
        "{made_after} s"
    );
    assert!(off < 0.5 && parked && fresh != first);
    assert_eq!(standing(&g, "trackcar"), 2);
    assert_eq!(g.garage.as_ref().and_then(|x| x.car), Some(fresh));
}

/// The 18-wheeler taken out of the freight yard: a fresh rig at its place a minute later, its
/// trailer hitched, parked.
#[test]
fn the_rig_comes_home_a_minute_after() {
    let mut g = game();
    let i = home_of(&g, Kind::Rig);
    let first = g.comebacks[i].home.clone();
    for _ in 0..60 {
        g.step();
    }
    take_away(&mut g, Kind::Rig, 0);
    // (taken this tick: seen within half a second)
    let t = until_made(&mut g, i, 1, 90.0);
    let (off, parked, hitched) = at_home(&g, Kind::Rig);
    println!(
        "COMEBACK semi: taken, a fresh rig {t:.2} s later, {off:.2} m from its place, parked {parked}, hitched {hitched}; slots {:?} (the taken {first:?}); {} tractors and {} trailers standing",
        g.comebacks[i].home,
        standing(&g, "semi"),
        standing(&g, "trailer")
    );
    assert!(t >= AFTER && t < AFTER + 1.0, "{t} s");
    assert!(off < 0.5 && parked && hitched);
    assert_eq!((standing(&g, "semi"), standing(&g, "trailer")), (2, 2));
}

/// Player `k` set down on foot at `at` (the floor there).
fn put(g: &mut Game, k: usize, at: Vec3) {
    let cid = g.players[k].character.expect("on foot");
    let y = g.floor_at(at.x, at.z, at.y + 2.0);
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(RVec3::new(at.x, y + 0.05, at.z))
        .unwrap();
    g.players[k].vel = Vec3::ZERO;
}

/// The second one taken, nobody near the first: the first taken away as the fresh one comes, two
/// in the world each time, three takings over; the rig the same.
#[test]
fn the_second_taken_the_first_goes() {
    let mut g = game();
    let i = home_of(&g, Kind::Track);
    let mut rows = Vec::new();
    for n in 0..3 {
        let older: Vec<usize> = g.comebacks[i].taken.iter().flatten().copied().collect();
        take_away(&mut g, Kind::Track, n);
        let t = until_made(&mut g, i, n as u32 + 1, 90.0);
        let gone = older.iter().all(|&s| {
            pose(&g.world, g.vehs[s].built.chassis).is_none() || g.comebacks[i].home.contains(&s)
        });
        rows.push((t, standing(&g, "trackcar"), gone));
    }
    let r = home_of(&g, Kind::Rig);
    take_away(&mut g, Kind::Rig, 3);
    until_made(&mut g, r, 1, 90.0);
    take_away(&mut g, Kind::Rig, 4);
    let t = until_made(&mut g, r, 2, 90.0);
    println!(
        "COMEBACK the second taken: (s to the fresh one, track cars standing, the older gone) {rows:?}; the rig taken twice, the second fresh one {t:.2} s on: {} tractors, {} trailers",
        standing(&g, "semi"),
        standing(&g, "trailer")
    );
    assert!(
        rows.iter()
            .all(|r| r.0 >= AFTER && r.0 < AFTER + 1.0 && r.1 == MOST && r.2)
    );
    assert!(t >= AFTER && t < AFTER + 1.0);
    assert_eq!(
        (standing(&g, "semi"), standing(&g, "trailer")),
        (MOST, MOST)
    );
}

/// The second one taken with a player standing within `NEAR` m of the first: the first stays and
/// no fresh one comes; the player walks off, and it goes as the fresh one comes.
#[test]
fn the_first_stays_while_someone_is_near() {
    let mut g = game();
    let i = home_of(&g, Kind::Track);
    take_away(&mut g, Kind::Track, 0);
    until_made(&mut g, i, 1, 90.0);
    let first = g.comebacks[i].taken[0][0];
    take_away(&mut g, Kind::Track, 1);
    let near = g.body_at(g.vehs[first].built.chassis) + Vec3::new(8.0, 0.0, 0.0);
    put(&mut g, 0, near);
    let none = until_made(&mut g, i, 2, AFTER + 10.0);
    let kept = pose(&g.world, g.vehs[first].built.chassis).is_some();
    let held = standing(&g, "trackcar");
    // off out of sight: 200 m along the floor
    put(&mut g, 0, near + Vec3::new(0.0, 0.0, 200.0));
    let then = until_made(&mut g, i, 2, 5.0);
    let first_gone = pose(&g.world, g.vehs[first].built.chassis).is_none()
        || g.comebacks[i].home.contains(&first);
    println!(
        "COMEBACK someone near: a player 8 m from the first taken one: {:.0} s on, no fresh one ({none:?}), the first kept {kept}, {held} standing; the player 200 m off, a fresh one {then:.2} s later, the first gone {first_gone}, {} standing",
        AFTER + 10.0,
        standing(&g, "trackcar")
    );
    assert!(none.is_nan() && kept && held == MOST);
    assert!(then < 1.0 && first_gone && standing(&g, "trackcar") == MOST);
}

/// Both in use (a player driving each, far from anyone else): no third comes.
#[test]
fn both_driven_no_third() {
    let mut g = game();
    // (far from the zombies too: they notice a player from no further than 10 m. The second sits
    // in an open track car at its home for 70 s, and with the town's static parts as D-136's third
    // addition left them a zombie's way led it there and it bit him dead, so a third came)
    g.settings.set_for_test(settings::K::Aggro, 10.0);
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    let i = home_of(&g, Kind::Track);
    take_away(&mut g, Kind::Track, 0);
    until_made(&mut g, i, 1, 90.0);
    let first = g.comebacks[i].taken[0][0];
    g.enter_running(0, first).expect("in the first");
    take_away(&mut g, Kind::Track, 1);
    let second = g.comebacks[i].home[0];
    g.enter_running(1, second).expect("in the second");
    let none = until_made(&mut g, i, 2, AFTER + 10.0);
    let n = standing(&g, "trackcar");
    // one of them left empty, and nobody near it: the fresh one comes, that one gone
    g.out_by_door(0);
    put(&mut g, 0, Vec3::new(1000.0, 0.0, 1300.0));
    let then = until_made(&mut g, i, 2, 5.0);
    println!(
        "COMEBACK both driven: {:.0} s on, no third ({none:?}), {n} standing; the first left empty, nobody near, a fresh one {then:.2} s later, {} standing, the second still driven {}",
        AFTER + 10.0,
        standing(&g, "trackcar"),
        g.players[1].mode == Mode::Drive { veh: second }
    );
    assert!(none.is_nan() && n == MOST);
    assert!(then < 1.0 && standing(&g, "trackcar") == MOST);
    assert!(g.players[1].mode == Mode::Drive { veh: second });
}

/// The school bus taken from its bay: a fresh one there a minute later, parked, its doors shut,
/// the bay's own (E at its spot takes it).
#[test]
fn the_bus_comes_home_a_minute_after() {
    let mut g = game();
    let i = home_of(&g, Kind::Bus);
    let first = g.comebacks[i].home[0];
    let home = g.comebacks[i].at;
    let at = Vec3::new(1000.0, 0.0, -1400.0);
    let bay = city::Bay {
        model: "bus",
        name: "bus",
        at: [at.x, 0.0, at.z],
        heading: 0.0,
        spot: [at.x, 0.0, at.z],
        lines: None,
    };
    g.despawn_vehicle(first);
    g.lot_vehicle(&bay, first).expect("set down");
    let t = until_made(&mut g, i, 1, 90.0);
    let fresh = g.comebacks[i].home[0];
    let off = (g.body_at(g.vehs[fresh].built.chassis) - home)
        .with_y(0.0)
        .length();
    let v = &g.vehs[fresh];
    let parked = v.ign.run == ignition::Run::Off && v.gear == 1;
    // (its home's car: the bay's until D-131, the bus stop's since)
    let bay_s = g.home_cars.contains(&Some(fresh));
    println!(
        "COMEBACK bus: taken, a fresh one {t:.2} s later, {off:.2} m from its place at ({:.1}, {:.1}), parked {parked}, doors shut {}, its home's {bay_s}; {} standing",
        home.x,
        home.z,
        !v.doors_open,
        standing(&g, "bus")
    );
    assert!(t >= AFTER && t < AFTER + 1.0 && off < 0.5 && parked && !v.doors_open && bay_s);
    assert_eq!(standing(&g, "bus"), 2);
}

/// Something standing where the fresh one would go: it waits, and comes once that is moved.
#[test]
fn a_blocked_home_waits() {
    let mut g = game();
    let i = home_of(&g, Kind::Track);
    let home = g.comebacks[i].at;
    take_away(&mut g, Kind::Track, 0);
    let floor = g.floor_at(home.x, home.z, home.y + 2.0);
    let crate_ = g
        .world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(0.4, 0.4, 0.4)).unwrap(),
            &BodySettings::new_dynamic()
                .position(v3(home.with_y(floor + 0.45)))
                .mass(60.0),
        )
        .unwrap();
    let none = until_made(&mut g, i, 1, AFTER + 10.0);
    let waited = g.comebacks[i].waited as f32 * DT;
    g.world.remove_body(crate_).unwrap();
    let then = until_made(&mut g, i, 1, 5.0);
    println!(
        "COMEBACK blocked: a crate where it goes: none in {:.0} s (NaN: none), waited {waited:.1} s once due; the crate taken away, a fresh one {then:.2} s later",
        AFTER + 10.0
    );
    assert!(none.is_nan() && waited > 5.0);
    assert!(then < 1.0);
}
