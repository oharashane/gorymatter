//! Triage switches (D-214, `crate::triage` and the settings' "Triage" group): at their defaults the
//! game as it was; each one off does what its row says; `bare` masks without writing.

use super::*;
use crate::settings::{BARE, K, Live, SPECS, Values, bare_mask};
use crate::triage::{Cars, untune};

const ALL_ON: Cars = Cars {
    springs: true,
    tread_middle: true,
    bumpers: true,
};

fn file(model: &str) -> VehicleFile {
    vehicle::load(&repo_root().join(vehicle::model_path(model))).expect("a vehicle file")
}

/// Every vehicle file in `vehicles/`, by its file's name.
fn models() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(repo_root().join("vehicles"))
        .unwrap()
        .filter_map(|e| {
            let n = e.ok()?.file_name().into_string().ok()?;
            n.strip_suffix(".toml").map(str::to_string)
        })
        .collect();
    v.sort();
    v
}

/// The defaults: every triage row as the game was (on, the robots' two cars and two bikes), `bare`
/// and what brings groups back off; the mask over the defaults is the defaults; no vehicle file is
/// touched; a game's switches all read on.
#[test]
fn at_their_defaults_the_triage_switches_change_nothing() {
    let rows: Vec<_> = SPECS.iter().filter(|s| s.group == "Triage").collect();
    assert_eq!(rows.len(), 27);
    for s in &rows {
        let want = match s.k {
            K::Bare
            | K::BackDriving
            | K::BackCarDamage
            | K::BackZombies
            | K::BackSpiders
            | K::BackRobots
            | K::BackTown
            | K::BackSpells => 0.0,
            K::PoliceCars => crate::police::CARS as f32,
            K::PoliceBikes => crate::police::BIKES as f32,
            _ => 1.0,
        };
        assert_eq!(s.default, want, "{}", s.key);
    }
    assert_eq!(bare_mask(Values::default()), Values::default());
    assert_eq!(Cars::now(), ALL_ON);
    let models = models();
    assert!(models.len() >= 30);
    for m in &models {
        let was = file(m);
        let mut f = file(m);
        untune(&mut f, ALL_ON);
        assert_eq!(format!("{f:?}"), format!("{was:?}"), "{m}");
    }
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    assert!(g.transits() && !g.fire_off() && !g.webs_off() && !g.players_pass());
    assert_eq!(
        g.police_wanted(),
        (crate::police::CARS, crate::police::BIKES)
    );
    assert!(g.city.base.is_some(), "the base is in the town");
    assert!(crate::cagecar::strength_for("sedan", &file("sedan")).is_some());
    g.step();
    println!(
        "TRIAGE defaults: {} rows, {} vehicle files untouched",
        rows.len(),
        models.len()
    );
}

/// The car files' switches: off, the numbers of 2026-11-14 at the size the file is made at, and
/// only in the files that changed.
#[test]
fn the_car_files_switches_put_back_the_numbers_of_november_14() {
    // springs: the five cars, nothing else of theirs
    for (m, attach, hz) in [
        ("sedan", 0.0f32, 1.6f32),
        ("hatch", 0.0, 1.7),
        ("police", 0.0, 1.9),
        ("muscle", 0.0, 1.7),
        ("jeep2", -0.1, 1.3),
    ] {
        let was = file(m);
        let mut f = file(m);
        untune(
            &mut f,
            Cars {
                springs: false,
                ..ALL_ON
            },
        );
        assert!(
            (f.wheels.attach - attach * was.made_at()).abs() < 1e-6,
            "{m}"
        );
        assert_eq!((f.wheels.frequency, f.wheels.front_frequency), (hz, None));
        assert!(was.wheels.front_frequency.is_some() && was.wheels.frequency > hz);
        assert!(f.wheels.tread_middle, "{m}: its treads' middles kept");
        println!(
            "TRIAGE springs off {m}: attach {:.3} to {:.3} m, {:.2}/{:?} to {hz} Hz",
            was.wheels.attach, f.wheels.attach, was.wheels.frequency, was.wheels.front_frequency
        );
    }
    // the treads' middles: every file that has them
    let mut n = 0;
    for m in models() {
        let was = file(&m);
        let mut f = file(&m);
        untune(
            &mut f,
            Cars {
                tread_middle: false,
                ..ALL_ON
            },
        );
        assert!(!f.wheels.tread_middle);
        n += was.wheels.tread_middle as usize;
        // (and a file with neither springs nor bumpers of D-204's and D-202's is as it was but
        // for that)
        let mut g = file(&m);
        untune(
            &mut g,
            Cars {
                springs: false,
                bumpers: false,
                tread_middle: true,
            },
        );
        let slides = was.panels.iter().filter(|p| p.slide.is_some()).count();
        if was.wheels.front_frequency.is_none() && slides == 0 {
            assert_eq!(format!("{g:?}"), format!("{was:?}"), "{m}");
        }
    }
    println!("TRIAGE treads' middles off: {n} files had them");
    assert!(n >= 15);
    // bumpers: the nine cars, their slides gone and their crush as deep as it was
    for (m, front, rear) in [
        ("sedan", 0.45f32, 0.35f32),
        ("cab", 0.42, 0.34),
        ("hatch", 0.35, 0.3),
        ("mini", 0.24, 0.2),
        ("muscle", 0.45, 0.35),
        ("police", 0.45, 0.35),
        ("saloon", 0.42, 0.35),
        ("van", 0.35, 0.25),
        ("wagon", 0.45, 0.35),
    ] {
        let was = file(m);
        let mut f = file(m);
        untune(
            &mut f,
            Cars {
                bumpers: false,
                ..ALL_ON
            },
        );
        assert!(f.panels.iter().all(|p| p.slide.is_none()), "{m}");
        for (id, depth) in [("front_bumper", front), ("rear_bumper", rear)] {
            let p = f.panels.iter().find(|p| p.id == id).expect("a bumper");
            let q = was.panels.iter().find(|p| p.id == id).unwrap();
            assert!(q.slide.is_some(), "{m} {id} is sprung in its file");
            let (c, c0) = (p.crush.unwrap(), q.crush.unwrap());
            assert!((c[0] - depth * was.made_at()).abs() < 1e-5, "{m} {id}");
            assert!(c[0] > c0[0] && c[1] == c0[1]);
        }
        assert_eq!(f.wheels.frequency, was.wheels.frequency);
    }
    // (and a car made from a file with all three off stands and drives off)
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    crate::tests::smart::clear(&mut g);
    g.step();
    let slot = g.vehs.iter().position(|v| v.model == "sedan").unwrap();
    let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
    let (at, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let mut f = file("sedan");
    untune(
        &mut f,
        Cars {
            springs: false,
            tread_middle: false,
            bumpers: false,
        },
    );
    tune(&mut f);
    g.despawn_vehicle(slot);
    let slot = g
        .spawn_vehicle(model, f, group, at + Vec3::Y * 0.2, 0.0, false, None)
        .unwrap();
    for _ in 0..180 {
        g.step();
    }
    let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let up = (r * Vec3::Y).y;
    println!(
        "TRIAGE the sedan of 14 November's numbers: stands {:.3} m up, upright {up:.3}",
        p.y
    );
    assert!(up > 0.99 && p.y > 0.2 && p.y < 0.8);
    assert!(g.vehs[slot].built.panels.iter().all(|p| p.slide.is_none()));
}

/// `bare`: every one of its settings reads off while it is on, whatever is stored; each group's
/// switch gives its own back; off again, everything stored is as it was; the view marks what it
/// holds off.
#[test]
fn bare_masks_what_is_stored_and_each_group_comes_back() {
    let mut l = Live::default();
    l.set_for_test(K::Horde, 9.0);
    l.set_for_test(K::Hills, 1.0);
    let before = l.v;
    l.set_for_test(K::Bare, 1.0);
    for (k, off, _) in BARE {
        assert_eq!(l.get(k), off, "{}", SPECS[k as usize].key);
    }
    // (what it does not name is left alone)
    for s in SPECS
        .iter()
        .filter(|s| s.k != K::Bare && !BARE.iter().any(|(k, _, _)| *k == s.k))
    {
        assert_eq!(l.get(s.k), before.0[s.k as usize], "{}", s.key);
    }
    let view = l.view();
    let marked = view["settings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["bare"] == true)
        .count();
    assert_eq!(marked, BARE.len());
    // each group back, one at a time, in the owner's order
    for back in [
        K::BackDriving,
        K::BackCarDamage,
        K::BackZombies,
        K::BackSpiders,
        K::BackRobots,
        K::BackTown,
        K::BackSpells,
    ] {
        l.set_for_test(back, 1.0);
        let mine: Vec<K> = BARE
            .iter()
            .filter(|(_, _, b)| *b == back)
            .map(|(k, _, _)| *k)
            .collect();
        assert!(!mine.is_empty());
        for (k, off, b) in BARE {
            let want = if b == back { before.0[k as usize] } else { off };
            assert_eq!(l.get(k), want, "{}", SPECS[k as usize].key);
        }
        println!(
            "TRIAGE {} gives back {}",
            SPECS[back as usize].key,
            mine.iter()
                .map(|k| SPECS[*k as usize].key)
                .collect::<Vec<_>>()
                .join(" ")
        );
        l.set_for_test(back, 0.0);
    }
    assert_eq!((l.get(K::Horde), l.get(K::Hills)), (0.0, 0.0));
    l.set_for_test(K::Bare, 0.0);
    assert_eq!(l.v, before, "off again, what was stored");
    assert_eq!((l.get(K::Horde), l.get(K::Hills)), (9.0, 1.0));
}

/// A bare game: no zombies, spiders, bats, base robots, police, cabs or trucks are made, and none
/// rise; the town's cars are there and one drives.
#[test]
fn a_bare_town_makes_no_creatures_and_no_traffic() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.settings.set_for_test(K::Bare, 1.0);
    g.settings_applied(Values::default());
    // (a test's game makes none of these unless told; told, the settings still say no)
    g.bats.on = true;
    g.police.on = true;
    g.cabs.on = true;
    g.trash.on = true;
    g.tow.on = true;
    for _ in 0..(20.0 / DT) as usize {
        g.step();
    }
    let police = g.police_wanted();
    println!(
        "TRIAGE bare: horde {}, zombies {} (the game's start made them before the setting; the server's start reads it), spiders wanted {}, bats {}, police {police:?}, cabs made {}, trash trucks made {}, tow trucks made {}, webs off {}, fire off {}, paths {}, vehicles {}",
        g.horde,
        g.zombies.len(),
        g.settings.n(K::Spiders),
        g.bats.list.len(),
        g.cabs.cabs.iter().filter(|c| c.slot.is_some()).count(),
        g.trash.trucks.iter().filter(|t| t.slot.is_some()).count(),
        g.tow.trucks.iter().filter(|t| t.slot.is_some()).count(),
        g.webs_off(),
        g.fire_off(),
        g.transits(),
        g.vehs.len()
    );
    assert_eq!(g.horde, 0, "none rise");
    assert_eq!(g.settings.n(K::Spiders), 0);
    assert_eq!(g.settings.n(K::HordeStart), 0);
    assert!(g.bats.list.is_empty());
    assert_eq!(police, (0, 0));
    assert!(g.police.units.is_empty());
    assert!(
        g.cabs.cabs.iter().all(|c| c.slot.is_none())
            && g.trash.trucks.iter().all(|t| t.slot.is_none())
            && g.tow.trucks.iter().all(|t| t.slot.is_none()),
        "no cab or truck is made"
    );
    assert!(g.webs_off() && g.fire_off() && !g.transits());
    assert!(!g.witch_on());
    assert!(g.vehs.len() >= 10, "the town's cars are there");
}

/// `bats` off makes none where on makes them; `police_cars` and `police_bikes` are the count.
#[test]
fn bats_and_police_follow_their_switches() {
    let made = |bats: f32| {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        g.bats.on = true;
        g.settings.set_for_test(K::Bats, bats);
        g.settings.set_for_test(K::PoliceCars, 1.0);
        g.settings.set_for_test(K::PoliceBikes, 0.0);
        g.step();
        g.step();
        (g.bats.list.len(), g.police_wanted())
    };
    let (on, wanted) = made(1.0);
    let (off, _) = made(0.0);
    println!("TRIAGE bats: {on} made on, {off} off; police wanted {wanted:?}");
    assert!(on > 0 && off == 0);
    assert_eq!(wanted, (1, 0));
}

/// `fall_damage` off: a fall from 12 m lands on its feet (it kills with it on), and a thrown body's
/// hard landing does not kill.
#[test]
fn falls_do_nothing_with_fall_damage_off() {
    let drop = |on: f32| {
        let (mut g, land) = super::falls::set_up(super::falls::Onto::Floor);
        g.settings.set_for_test(K::FallDamage, on);
        let cid = g.players[0].character.expect("standing");
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(land + Vec3::Y * 12.0))
            .unwrap();
        g.players[0].flying = true;
        let (mut died, mut thrown) = (false, false);
        for _ in 0..(4.0 / DT) as usize {
            g.step();
            died |= matches!(g.players[0].mode, Mode::Dead { .. });
            thrown |= matches!(g.players[0].mode, Mode::Thrown { .. });
        }
        (died, thrown, g.players[0].mode == Mode::Walk)
    };
    let on = drop(1.0);
    let off = drop(0.0);
    println!("TRIAGE a fall from 12 m (died, thrown, walking after): on {on:?}, off {off:?}");
    assert!(on.0, "it kills by default");
    assert_eq!(off, (false, false, true));
}

/// `bent_axles` off: the side hit that knocks a wheel off bends nothing.
#[test]
fn no_axle_bends_with_bent_axles_off() {
    let run = |on: f32| {
        let (mut g, slot) = super::axles::set_up("sedan", super::axles::Knock::Side, false);
        g.settings.set_for_test(K::BentAxles, on);
        super::axles::launch(&mut g, slot, Vec3::X * (40.0 / 2.237));
        for _ in 0..(3.0 / DT) as u32 {
            g.step();
        }
        let toe = g.vehs[slot]
            .axles
            .toe
            .iter()
            .fold(0.0f32, |a, t| a.max(t.abs()));
        let off = g.vehs[slot]
            .built
            .tyres
            .iter()
            .filter(|t| **t == gmat::vehicle::TyreState::Off)
            .count();
        (toe.to_degrees(), off, g.wheels.loose.len())
    };
    let on = run(1.0);
    let off = run(0.0);
    println!(
        "TRIAGE a 40 mph side hit (most toe degrees, wheels off, loose): on {on:?}, off {off:?}"
    );
    assert!(on.1 >= 1, "a wheel off by default");
    assert_eq!(off, (0.0, 0, 0));
}

/// `stuck_in_wreck` off: every door jammed, the driver is out at once and nobody is stuck; with
/// `player_paths` off the same car is left at once too.
#[test]
fn nobody_is_stuck_with_stuck_in_wreck_off() {
    use crate::tests::crash::{What, set_up};
    for (k, what) in [
        (K::StuckInWreck, "stuck_in_wreck"),
        (K::PlayerPaths, "player_paths"),
    ] {
        let (mut g, slot) = set_up("sedan", What::Brake, false);
        g.settings.set_for_test(k, 0.0);
        for p in g.vehs[slot].built.panels.iter_mut() {
            if p.id.starts_with("door") {
                p.jam();
            }
        }
        let stuck = g.try_to_get_out(0);
        for _ in 0..30 {
            g.step();
        }
        println!(
            "TRIAGE {what} off, both doors jammed: stuck {stuck}, the driver walking {}",
            g.players[0].mode == Mode::Walk
        );
        assert!(!stuck && !g.is_stuck(0));
        assert!(g.players[0].mode == Mode::Walk, "{what}: out on their feet");
    }
}

/// `player_paths` off: E at an open door seats you the same tick's step, no path; `engine_heat`
/// off: a warm engine neither cools nor heats (its clock does not run); `crush_rule` off: nothing
/// crushes.
#[test]
fn the_live_switches_read_off() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    crate::tests::smart::clear(&mut g);
    g.step();
    let slot = g.vehs.iter().position(|v| v.model == "sedan").unwrap();
    let warm = |g: &mut Game, on: f32| {
        g.settings.set_for_test(K::EngineHeat, on);
        g.vehs[slot].heat.temp = 80.0;
        for _ in 0..600 {
            g.step();
        }
        g.vehs[slot].heat.temp
    };
    let off = warm(&mut g, 0.0);
    let on = warm(&mut g, 1.0);
    println!("TRIAGE an engine at 80 °C left 10 s: {off:.2} with engine_heat off, {on:.2} on");
    assert_eq!(off, 80.0);
    assert!(on < 80.0, "it cools by default");
    for (k, read) in [
        (
            K::PlayerPaths,
            (|g: &Game| g.transits()) as fn(&Game) -> bool,
        ),
        (K::Fire, |g: &Game| !g.fire_off()),
        (K::Webs, |g: &Game| !g.webs_off()),
        (K::PlayersCollide, |g: &Game| !g.players_pass()),
    ] {
        assert!(read(&g));
        g.settings.set_for_test(k, 0.0);
        assert!(!read(&g), "{}", SPECS[k as usize].key);
        g.settings.set_for_test(k, 1.0);
    }
    // the crush rule: a tonne coming down at 3 m/s onto someone standing
    let body = g
        .world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(1.0, 0.5, 1.0)).unwrap(),
            &BodySettings::new_dynamic()
                .position(RVec3::new(1000.0, 50.0, 1000.0))
                .mass(1000.0),
        )
        .unwrap();
    let hit = |g: &Game| g.crushes(body, -Vec3::Y, -Vec3::Y * 3.0, Vec3::Y * 1.7, Vec3::ZERO);
    let on = hit(&g);
    g.settings.set_for_test(K::CrushRule, 0.0);
    let off = hit(&g);
    println!("TRIAGE a tonne coming down at 3 m/s: {on:?} N·s with crush_rule on, {off:?} off");
    assert!(on.is_some() && off.is_none());
}
