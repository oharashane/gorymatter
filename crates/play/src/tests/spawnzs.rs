//! Spawnable zombies and spiders, berserk soon after (D-177's addition; the owner, 2026-11-15:
//! "zombies and spiders should be spawnable, and they should be in berserk/run mode quickly /
//! eventually is fine"): the spawn spell's list ends with each zombie kind the town has and the
//! spider; one is made where you look, set down clear, and `BERSERK_AFTER` s on it goes for the
//! nearest player; the world holds at most `ZOMBIES_MOST` and `SPIDERS_MOST` of them; despawn takes
//! them away. `spawnzs_step_cost` measures what each costs a step.

use super::*;
use crate::spells::{
    BERSERK_AFTER, CAST_GAP, DESPAWN, Made, SPAWN, SPIDERS_FULL, SPIDERS_MOST, ZOMBIES_FULL,
    ZOMBIES_MOST,
};

/// Where these stand: the far floor east of the town (its top at 0), as the spells' tests.
const AT: Vec3 = Vec3::new(1000.0, 0.0, -300.0);

/// The far floor with `n` players joined, the horde sent away, a step taken.
fn floor(n: usize) -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    for _ in 0..n {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
    }
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(AT.x, -1.0, AT.z))
                .friction(0.9),
        )
        .unwrap();
    crate::tests::smart::clear(&mut g);
    g.step();
    g
}

fn feet(g: &Game, k: usize) -> Vec3 {
    g.players[k]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map_or(Vec3::splat(f32::NAN), |c| Vec3::from(c.position()))
}

fn eye(g: &Game, k: usize) -> Vec3 {
    feet(g, k) + Vec3::Y * (HEIGHT - 0.18)
}

fn stand_at(g: &mut Game, k: usize, at: Vec3) {
    let cid = g.players[k].character.expect("on their feet");
    g.world
        .character_mut(cid)
        .expect("a character")
        .set_position(v3(at))
        .expect("moved");
    let _ = g.world.refresh_character_contacts(cid, &QueryFilter::new());
    g.players[k].vel = Vec3::ZERO;
    for _ in 0..10 {
        g.step();
    }
}

fn aim(g: &mut Game, k: usize, at: Vec3) {
    let d = at - eye(g, k);
    g.players[k].input.yaw = (-d.x).atan2(-d.z);
    g.players[k].input.pitch = d.y.atan2(d.with_y(0.0).length());
}

fn steps(g: &mut Game, n: u64) {
    for _ in 0..n {
        g.step();
    }
}

/// The row of the spawn list made from `file`.
fn row(g: &Game, file: &str) -> u16 {
    g.spells
        .list
        .iter()
        .position(|s| s.file == file)
        .unwrap_or_else(|| panic!("{file} in the spawn list")) as u16
}

/// Player `k` with the wand on 6, spell `spell` and the row made from `file` picked (none: the
/// first).
fn ready(g: &mut Game, k: usize, spell: u8, file: &str) {
    let what = if file.is_empty() { 0 } else { row(g, file) };
    if !g.players[k].has_wand {
        g.give_wand(k, Tool::Spell);
    }
    g.players[k].input.slot = 6;
    g.players[k].input.spell = spell;
    g.players[k].input.what = what;
    g.step();
}

/// Players `ks` each clicking at once, each looking at their own spot of `at`; what fizzled for
/// each, if anything. The cast gap is waited out after.
fn cast_all(g: &mut Game, ks: &[usize], at: &[Vec3]) -> Vec<Option<String>> {
    for (&k, &a) in ks.iter().zip(at) {
        aim(g, k, a);
    }
    g.step();
    g.events.clear();
    for &k in ks {
        g.players[k].input.clicks += 1;
    }
    g.step();
    let ids: Vec<u32> = ks.iter().map(|&k| g.players[k].id).collect();
    let out = ids
        .iter()
        .map(|id| {
            g.events
                .iter()
                .find(|e| e["k"] == "spell_fizzle" && e["by"] == *id)
                .and_then(|e| e["why"].as_str())
                .map(str::to_string)
        })
        .collect();
    steps(g, CAST_GAP);
    out
}

fn cast(g: &mut Game, k: usize, at: Vec3) -> Option<String> {
    cast_all(g, &[k], &[at]).remove(0)
}

fn mine(g: &Game, k: usize) -> Vec<Made> {
    let name = &g.players[k].name;
    g.spells
        .casters
        .iter()
        .find(|c| &c.name == name)
        .map_or(Vec::new(), |c| {
            c.spawned.iter().map(|s| s.made.clone()).collect()
        })
}

fn zombie_of(g: &Game, serial: u64) -> Option<usize> {
    g.zombies.iter().position(|z| z.serial == serial)
}

fn spider_of(g: &Game, serial: u32) -> Option<usize> {
    g.spiders.iter().position(|h| h.serial == serial)
}

/// The berserk tick of what player `k` spawned last.
fn last_made(g: &Game, k: usize) -> Made {
    mine(g, k).pop().expect("something spawned")
}

/// D-177's addition: a city zombie and a strong zombie each cast 12 m in front of a player standing
/// still: neither runs before its moment; from it, it runs at them and takes hold and bites
/// (the player injured) within 15 s of being cast.
#[test]
fn a_spawned_zombie_runs_at_you_and_bites() {
    let mut bad = Vec::new();
    for kind in ["city-zombie", "city-zombie-strong"] {
        let mut g = floor(1);
        stand_at(&mut g, 0, AT);
        ready(&mut g, 0, SPAWN, kind);
        let why = cast(&mut g, 0, AT + Vec3::new(0.0, 0.0, -12.0));
        let Made::Zombie(serial) = last_made(&g, 0) else {
            panic!("{kind}: no zombie made: {why:?}");
        };
        let zi = zombie_of(&g, serial).expect("the zombie");
        let berserk = g.zombies[zi].berserk_at.expect("berserk soon");
        let cast_at = berserk - (BERSERK_AFTER / DT).round() as u64;
        let secs = |t: u64| (t - cast_at) as f32 * DT;
        let (mut ran, mut held, mut bitten) = (None, None, None);
        let mut early = false;
        while g.tick < cast_at + (30.0 / DT) as u64 {
            g.step();
            let Some(zi) = zombie_of(&g, serial) else {
                break;
            };
            let running = g.zombies[zi]
                .brain
                .as_ref()
                .is_some_and(|b| b.want == Gait::Run);
            if running && ran.is_none() {
                ran = Some(g.tick);
                early = g.tick < berserk;
            }
            if held.is_none() && g.players[0].grabbed > 0.0 {
                held = Some(g.tick);
            }
            if g.injured(0) {
                bitten = Some(g.tick);
                break;
            }
        }
        println!(
            "SPAWNZS {kind}: cast {why:?}, berserk at {:.2} s, ran from {:?} s, took hold at {:?} s, bitten at {:?} s",
            secs(berserk),
            ran.map(secs),
            held.map(secs),
            bitten.map(secs)
        );
        if early || ran.is_none() || bitten.is_none_or(|t| secs(t) > 15.0) {
            bad.push(kind);
        }
    }
    assert!(bad.is_empty(), "these did not run at you and bite: {bad:?}");
}

/// D-177's addition: a spider cast 12 m in front of a player standing still stands until its
/// moment, then is berserk (its eyes told hot to the pages), after them, and bites within 25 s of
/// being cast.
#[test]
fn a_spawned_spider_goes_berserk_and_bites() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT);
    ready(&mut g, 0, SPAWN, "spider");
    let why = cast(&mut g, 0, AT + Vec3::new(0.0, 0.0, -12.0));
    let Made::Spider(serial) = last_made(&g, 0) else {
        panic!("no spider made: {why:?}");
    };
    let i = spider_of(&g, serial).expect("the spider");
    let berserk = g.spiders[i].berserk_at.expect("berserk soon");
    let cast_at = berserk - (BERSERK_AFTER / DT).round() as u64;
    let secs = |t: u64| (t - cast_at) as f32 * DT;
    let obj = g
        .objs
        .iter()
        .position(|o| o.alive && o.body == Some(g.spiders[i].spider.torso))
        .expect("its head drawn");
    let (mut hot, mut hunting, mut bitten) = (None, None, None);
    let mut early = false;
    g.events.clear();
    while g.tick < cast_at + (40.0 / DT) as u64 {
        g.step();
        let i = spider_of(&g, serial).expect("still there");
        if hot.is_none()
            && g.events
                .iter()
                .any(|e| e["k"] == "berserk" && e["obj"] == obj && e["on"] == true)
        {
            hot = Some(g.tick);
            early |= g.tick < berserk;
        }
        g.events.clear();
        if hunting.is_none() && g.spiders[i].hunting {
            hunting = Some(g.tick);
            early |= g.tick < berserk;
        }
        if matches!(g.players[0].mode, Mode::Dead { .. }) {
            bitten = Some(g.tick);
            break;
        }
    }
    let i = spider_of(&g, serial).expect("still there");
    println!(
        "SPAWNZS spider: cast {why:?}, berserk at {:.2} s, eyes hot at {:?} s, after you at {:?} s, bit at {:?} s, it bit {}",
        secs(berserk),
        hot.map(secs),
        hunting.map(secs),
        bitten.map(secs),
        g.spiders[i].bitten
    );
    assert!(!early, "nothing before its moment");
    assert!(hot.is_some(), "its eyes told hot");
    assert!(
        bitten.is_some_and(|t| secs(t) <= 25.0),
        "it bit you within 25 s: {:?}",
        bitten.map(secs)
    );
}

/// D-177's addition: as D-187's spider at a car, a spawned spider berserk goes for the car the
/// nearest player sits in, parked or not: within a second of its moment it is berserk at that car,
/// its eyes hot.
#[test]
fn a_spawned_spider_goes_for_the_car_you_sit_in() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT);
    ready(&mut g, 0, SPAWN, "sedan");
    let why_car = cast(&mut g, 0, AT + Vec3::new(5.0, 0.0, -2.0));
    let Made::Vehicles(slots) = last_made(&g, 0) else {
        panic!("no sedan: {why_car:?}");
    };
    let slot = slots[0];
    ready(&mut g, 0, SPAWN, "spider");
    let why = cast(&mut g, 0, AT + Vec3::new(-4.0, 0.0, -16.0));
    let Made::Spider(serial) = last_made(&g, 0) else {
        panic!("no spider made: {why:?}");
    };
    g.enter_running(0, slot).expect("in the sedan");
    let i = spider_of(&g, serial).expect("the spider");
    let berserk = g.spiders[i].berserk_at.expect("berserk soon");
    let mut at_car = None;
    while g.tick < berserk + 60 {
        g.players[0].input.hb = true;
        g.step();
        let i = spider_of(&g, serial).expect("still there");
        if at_car.is_none() && g.spiders[i].rage.car == Some(slot) {
            at_car = Some(g.tick);
        }
    }
    let i = spider_of(&g, serial).expect("still there");
    println!(
        "SPAWNZS spider at a car: berserk at tick {berserk}, at the sedan from tick {at_car:?}, its rage {:?}",
        g.spiders[i].rage.car
    );
    assert!(at_car.is_some_and(|t| t >= berserk), "berserk at the sedan");
}

/// D-177's addition: the world holds `ZOMBIES_MOST` spawned zombies and `SPIDERS_MOST` spawned
/// spiders, whoever cast them; a cast past either is refused and says so.
#[test]
fn the_creature_caps_hold() {
    let mut g = floor(3);
    let homes = [
        AT,
        AT + Vec3::new(120.0, 0.0, 0.0),
        AT + Vec3::new(-120.0, 0.0, 0.0),
    ];
    for (k, &h) in homes.iter().enumerate() {
        stand_at(&mut g, k, h);
    }
    // zombies: players 0 and 1 ten each, all at once, 25 m round them; then player 2 one more
    for k in 0..3 {
        ready(&mut g, k, SPAWN, "city-zombie");
    }
    let round = |c: Vec3, n: usize, of: usize, r: f32| {
        let a = n as f32 * std::f32::consts::TAU / of as f32;
        c + Vec3::new(r * a.sin(), 0.0, r * a.cos())
    };
    let half = ZOMBIES_MOST / 2;
    let mut refused = Vec::new();
    for n in 0..half {
        let spots = [
            round(homes[0], n, half, 25.0),
            round(homes[1], n, half, 25.0),
        ];
        for w in cast_all(&mut g, &[0, 1], &spots).into_iter().flatten() {
            refused.push(w);
        }
    }
    let out = g.zombies.iter().filter(|z| z.berserk_at.is_some()).count();
    let past = cast(&mut g, 2, round(homes[2], 0, 4, 25.0));
    let after = g.zombies.iter().filter(|z| z.berserk_at.is_some()).count();
    println!(
        "SPAWNZS zombies: {out} out after {} casts (refused {refused:?}); the next: {past:?}, {after} out",
        half * 2
    );
    assert!(refused.is_empty(), "every zombie under the cap made");
    assert_eq!(out, ZOMBIES_MOST);
    assert_eq!(past.as_deref(), Some(ZOMBIES_FULL));
    assert_eq!(after, ZOMBIES_MOST);
    // spiders: player 2 casts them round itself, one more than the world holds
    ready(&mut g, 2, SPAWN, "spider");
    let mut said = Vec::new();
    for n in 0..=SPIDERS_MOST {
        said.push(cast(&mut g, 2, round(homes[2], n, SPIDERS_MOST + 1, 24.0)));
    }
    let spiders = g.spiders.iter().filter(|h| h.berserk_at.is_some()).count();
    println!("SPAWNZS spiders: casts said {said:?}, {spiders} out");
    assert!(said[..SPIDERS_MOST].iter().all(|w| w.is_none()));
    assert_eq!(said[SPIDERS_MOST].as_deref(), Some(SPIDERS_FULL));
    assert_eq!(spiders, SPIDERS_MOST);
}

/// D-177's addition: despawn takes a spawned zombie and a spawned spider away with a puff, every
/// body of them gone and off the caster's list; with two spiders out, the first taken leaves the
/// second as it was (its place in the list moved up), still berserk; and since spawnzs2 a town
/// zombie is taken too.
#[test]
fn despawn_takes_spawned_creatures_away() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT);
    // (the wand given first: its own bodies are not the creatures')
    ready(&mut g, 0, SPAWN, "spider");
    steps(&mut g, 10);
    let bodies0 = g.world.body_count();
    let objs0 = g.objs.iter().filter(|o| o.alive).count();
    let objs_n0 = g.objs.len();
    let s1 = cast(&mut g, 0, AT + Vec3::new(-8.0, 0.0, -20.0));
    let s2 = cast(&mut g, 0, AT + Vec3::new(8.0, 0.0, -20.0));
    ready(&mut g, 0, SPAWN, "city-zombie");
    let z1 = cast(&mut g, 0, AT + Vec3::new(0.0, 0.0, 10.0));
    assert!(
        s1.is_none() && s2.is_none() && z1.is_none(),
        "{s1:?} {s2:?} {z1:?}"
    );
    let made = mine(&g, 0);
    let (Made::Spider(a), Made::Spider(b), Made::Zombie(z)) =
        (made[0].clone(), made[1].clone(), made[2].clone())
    else {
        panic!("made {made:?}");
    };
    let with = g.world.body_count();
    // the first spider despawned, its head looked at
    ready(&mut g, 0, DESPAWN, "");
    let head = |g: &Game, s: u32| {
        let i = spider_of(g, s).expect("there");
        g.spiders[i].spider.torso_state(&g.world).0
    };
    let at = head(&g, a);
    g.events.clear();
    let gone_a = cast(&mut g, 0, at);
    let puffs = g.events.iter().filter(|e| e["k"] == "vanished").count();
    let left = (spider_of(&g, a), spider_of(&g, b));
    // the zombie, its chest looked at
    let zi = zombie_of(&g, z).expect("the zombie");
    let chest = g.body_at(g.zombies[zi].body.parts[h::CHEST]);
    let gone_z = cast(&mut g, 0, chest);
    // the second spider still berserk a while on, then despawned too
    steps(&mut g, 120);
    let second = spider_of(&g, b).map(|i| g.spiders[i].berserk(g.tick));
    let at = head(&g, b);
    let gone_b = cast(&mut g, 0, at);
    steps(&mut g, 2);
    let after = g.world.body_count();
    let objs = g.objs.iter().filter(|o| o.alive).count();
    // (what the town made meanwhile that is not theirs: the sheets of metal it drops now and
    // then, one body each)
    let others: Vec<&'static str> = g
        .objs
        .iter()
        .skip(objs_n0)
        .filter(|o| o.alive && o.mat != "flesh")
        .map(|o| o.mat)
        .collect();
    let flesh = g
        .objs
        .iter()
        .skip(objs_n0)
        .filter(|o| o.alive && o.mat == "flesh")
        .count();
    println!(
        "SPAWNZS despawn: bodies {bodies0} before, {with} with two spiders and a zombie, {after} after; objects {objs0} then {objs} ({flesh} of flesh made since, others made since {others:?}); the first spider {gone_a:?} ({puffs} puff), then {left:?}; the zombie {gone_z:?}; the second berserk {second:?}, then {gone_b:?}; on the list {:?}",
        mine(&g, 0)
    );
    assert!(gone_a.is_none() && gone_z.is_none() && gone_b.is_none());
    assert_eq!(puffs, 1);
    assert_eq!(left.0, None);
    assert_eq!(left.1, Some(0), "the second moved up");
    assert_eq!(second, Some(true));
    assert!(g.spiders.is_empty() && zombie_of(&g, z).is_none());
    assert!(mine(&g, 0).is_empty());
    assert_eq!(flesh, 0, "every drawn part of theirs gone");
    assert_eq!(
        after as usize - others.len(),
        bodies0 as usize,
        "every body of theirs gone"
    );
    assert_eq!(objs - others.len(), objs0);
    // a town zombie: taken too since spawnzs2 (the owner: "despawn should remove anything
    // including town zombies")
    g.spawn_zombie(AT + Vec3::new(0.0, 0.0, -6.0), 0.0)
        .expect("a town zombie");
    steps(&mut g, 60);
    let zt = g.zombies.len() - 1;
    let serial = g.zombies[zt].serial;
    let chest = g.body_at(g.zombies[zt].body.parts[h::CHEST]);
    let town = cast(&mut g, 0, chest);
    println!(
        "SPAWNZS a town zombie: {town:?}, still there {}",
        zombie_of(&g, serial).is_some()
    );
    assert_eq!(town, None);
    assert!(zombie_of(&g, serial).is_none());
}

/// D-177's addition: a spawned spider dead lies its while (the world's `spider_again`) and is then
/// taken away for good, no new one standing in its place; off the caster's list once dead.
#[test]
fn a_dead_spawned_spider_is_taken_away() {
    let mut g = floor(1);
    g.settings
        .set_for_test(crate::settings::K::SpiderAgain, 5.0);
    stand_at(&mut g, 0, AT);
    ready(&mut g, 0, SPAWN, "spider");
    let why = cast(&mut g, 0, AT + Vec3::new(0.0, 0.0, -20.0));
    let Made::Spider(serial) = last_made(&g, 0) else {
        panic!("no spider: {why:?}");
    };
    let i = spider_of(&g, serial).expect("there");
    g.spider_dies(i, Vec3::ZERO, 0.0, Value::Null);
    let died = g.tick;
    let mut lying = 0;
    let mut gone = None;
    while g.tick < died + (8.0 / DT) as u64 {
        g.step();
        if spider_of(&g, serial).is_some() {
            lying += 1;
        } else if gone.is_none() {
            gone = Some((g.tick - died) as f32 * DT);
        }
    }
    println!(
        "SPAWNZS a dead spawned spider: lay {:.2} s, gone at {gone:?} s, spiders now {}, on the list {:?}",
        lying as f32 * DT,
        g.spiders.len(),
        mine(&g, 0)
    );
    assert!(
        gone.is_some_and(|s| (4.9..5.5).contains(&s)),
        "gone after its while"
    );
    assert!(g.spiders.is_empty(), "no new one");
    assert!(mine(&g, 0).is_empty());
}

/// A measure (D-177's addition): what each spawned zombie and spider costs a step, in the town as it
/// runs (its horde, its two spiders), one player standing in the street: the step's wall time and
/// the process's CPU time (all its threads, Jolt's workers with them) over 10 s while they come at
/// the player from 30 to 45 m, and what the page is sent. `SPAWNZS_COUNTS=z,z,..;s,s,..` the counts.
#[test]
#[ignore = "a measure: cargo test spawnzs_step_cost -- --ignored --nocapture"]
fn spawnzs_step_cost() {
    let counts = std::env::var("SPAWNZS_COUNTS").unwrap_or("0,5,10,20,30;1,2,4,6".into());
    let (zs, ss) = counts.split_once(';').unwrap_or((&counts, ""));
    let parse =
        |s: &str| -> Vec<usize> { s.split(',').filter_map(|x| x.trim().parse().ok()).collect() };
    let cpu = || {
        std::fs::read_to_string("/proc/self/stat").map_or(0.0, |s| {
            let f: Vec<&str> = s
                .rsplit(')')
                .next()
                .unwrap_or("")
                .split_whitespace()
                .collect();
            let tick = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            (tick(11) + tick(12)) * 10.0
        })
    };
    let run = |zombies: usize, spiders: usize| {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        g.to_the_street(0);
        g.make_n_spiders(2);
        g.step();
        let me = feet(&g, 0);
        // (round the player, where each stands clear, 30 m out and on)
        let mut spots: Vec<(Vec3, bool)> = Vec::new();
        let want = zombies + spiders;
        'out: for r in [30.0f32, 36.0, 42.0, 48.0] {
            for n in 0..72 {
                if spots.len() >= want {
                    break 'out;
                }
                let a = n as f32 * std::f32::consts::TAU / 72.0;
                let p = me + Vec3::new(r * a.sin(), 0.0, r * a.cos());
                let p = p.with_y(g.floor_at(p.x, p.z, me.y + 3.0));
                if spots
                    .iter()
                    .any(|(q, s)| q.distance(p) < if *s { 6.0 } else { 2.0 })
                {
                    continue;
                }
                let spider = spots.iter().filter(|s| s.1).count() < spiders;
                let ok = if spider {
                    g.spider_room(p + Vec3::Y * 0.03)
                } else {
                    g.zombie_room(p + Vec3::Y * 0.03)
                };
                if ok {
                    spots.push((p, spider));
                }
            }
        }
        let tick = g.tick;
        for (p, spider) in &spots {
            let face = (me - *p).with_y(0.0);
            let yaw = face.x.atan2(face.z);
            if *spider {
                g.spawn_spider(*p + Vec3::Y * 0.03, yaw).expect("a spider");
                g.spiders.last_mut().unwrap().berserk_at = Some(tick + 120);
            } else {
                g.spawn_zombie_of(0, *p + Vec3::Y * 0.03, yaw)
                    .expect("a zombie");
                let z = g.zombies.last_mut().unwrap();
                z.berserk_at = Some(tick + 120);
                z.runner = false;
            }
        }
        steps(&mut g, 150);
        let (t0, c0) = (Instant::now(), cpu());
        let mut sent = 0usize;
        for _ in 0..600 {
            g.step();
            if g.tick % SNAPSHOT_EVERY == 0 {
                sent += g.snapshot(false).len();
            }
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / 600.0;
        let cpu_ms = (cpu() - c0) / 600.0;
        let made = spots.len();
        let running = g
            .zombies
            .iter()
            .filter(|z| z.berserk_at.is_some())
            .filter(|z| z.brain.as_ref().is_some_and(|b| b.want == Gait::Run))
            .count();
        println!(
            "SPAWNZS COST {zombies} zombies and {spiders} spiders asked, {made} made: {ms:.2} ms a step, {cpu_ms:.2} ms of CPU; {} bodies; {:.1} kB/s to a page; {running} running at the end; the player {}",
            g.world.body_count(),
            sent as f64 / 10.0 / 1000.0,
            if matches!(g.players[0].mode, Mode::Dead { .. }) {
                "dead"
            } else {
                "standing"
            }
        );
    };
    for z in parse(zs) {
        run(z, 0);
    }
    for s in parse(ss) {
        run(0, s);
    }
}

/// spawnzs2 (the owner, 2026-11-23: "despawn should remove anything including town zombies"):
/// despawn takes a town spider (another stands in a lair of its own its while on), a black robot, a
/// car someone drives (they are out on foot) and a dead player's body.
#[test]
fn despawn_takes_anything_but_a_player() {
    let mut g = floor(3);
    g.settings
        .set_for_test(crate::settings::K::SpiderAgain, 5.0);
    stand_at(&mut g, 0, AT);
    stand_at(&mut g, 1, AT + Vec3::new(-30.0, 0.0, 0.0));
    stand_at(&mut g, 2, AT + Vec3::new(30.0, 0.0, 0.0));
    ready(&mut g, 0, SPAWN, "sedan");
    let why_car = cast(&mut g, 0, AT + Vec3::new(-8.0, 0.0, -10.0));
    let Made::Vehicles(slots) = last_made(&g, 0) else {
        panic!("no sedan: {why_car:?}");
    };
    // (the sedan's own spawn off the list, so it counts as the town's: a world car)
    for c in g.spells.casters.iter_mut() {
        c.spawned.clear();
    }
    let car = slots[0];
    g.enter_running(1, car).expect("in the sedan");
    // a town spider (no spell made it), a robot
    g.spawn_spider(AT + Vec3::new(8.0, 0.0, -14.0), 0.0)
        .expect("a spider");
    g.spiders.last_mut().unwrap().told = Some((Vec3::Z, 0.0));
    let t = g
        .spawn_trooper(
            AT + Vec3::new(0.0, 0.0, -9.0),
            0.0,
            lab::march::Style::ALL[0],
        )
        .expect("a robot");
    steps(&mut g, 60);
    let robots0 = g.troopers.list.len();
    let spider = g.spiders.last().unwrap().serial;
    ready(&mut g, 0, DESPAWN, "");
    let head = g.spiders.last().unwrap().spider.torso_state(&g.world).0;
    let a = cast(&mut g, 0, head);
    let spider_gone = spider_of(&g, spider).is_none();
    let chest = g.body_at(g.troopers.list[t].body.parts[h::CHEST]);
    let b = cast(&mut g, 0, chest);
    let robots = g.troopers.list.len();
    let car_at = g.body_at(g.vehs[car].built.chassis);
    let c = cast(&mut g, 0, car_at);
    let driver = g.players[1].mode == Mode::Walk;
    // a dead player's body
    g.kill(2, Cause::Other).expect("killed");
    steps(&mut g, 30);
    let corpses = g.corpses.len();
    let at = g
        .corpses
        .last()
        .and_then(|b| b.parts.first())
        .map(|&b| g.body_at(b));
    stand_at(&mut g, 0, at.unwrap_or(AT) + Vec3::new(0.0, 0.0, 6.0));
    let d = at.and_then(|p| cast(&mut g, 0, p + Vec3::Y * 0.1));
    let corpses_after = g.corpses.len();
    // the town's spider again, its while on
    let n0 = g.spiders.len();
    steps(&mut g, (6.0 / DT) as u64);
    let n1 = g.spiders.len();
    println!(
        "SPAWNZS despawn anything: the town spider {a:?} gone {spider_gone}; the robot {b:?}, robots {robots0} then {robots}; the driven sedan {c:?}, standing {}, its driver on foot {driver}; a body {d:?}, bodies {corpses} then {corpses_after}; spiders {n0} then {n1} after 6 s",
        g.standing(car)
    );
    assert!(a.is_none() && spider_gone);
    assert!(b.is_none() && robots + 1 == robots0);
    assert!(c.is_none() && !g.standing(car));
    assert!(driver, "its driver out on foot");
    assert!(d.is_none() && corpses_after + 1 == corpses);
    assert_eq!((n0, n1), (0, 1), "a new town spider after its while");
}

/// A measure (spawnzs2; the owner, 2026-11-23: "all creatures should use sight and sound to see
/// player"): a city zombie and a spider set down berserk 12 m in front of a player standing still,
/// facing them, as a cast sets one down (berserk 2 s on), the time to the bite (the zombie's grab and
/// bite, the spider's): in sight; with a wall 12 m wide and 4 m tall between them made first (out of
/// sight, the player silent); and the same with a pistol shot at the player 3 s on. 60 s each;
/// `SPAWNZS2_RUNS` starts each (3), 40 m apart on the far floor.
#[test]
#[ignore = "a measure: cargo test spawnzs2_bite_measure -- --ignored --nocapture"]
fn spawnzs2_bite_measure() {
    let runs: usize = std::env::var("SPAWNZS2_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let only = std::env::var("SPAWNZS2_ONLY").unwrap_or_default();
    for what in ["city-zombie", "spider"] {
        for case in ["sight", "wall", "wall+shot"] {
            if !only.is_empty() && only != format!("{what} {case}") {
                continue;
            }
            let mut out = Vec::new();
            for r in 0..runs {
                let mut g = floor(1);
                stand_at(&mut g, 0, AT + Vec3::new(r as f32 * 40.0, 0.0, 0.0));
                let me = feet(&g, 0);
                if case != "sight" {
                    // (a wall 12 m wide and 4 m tall, 6 m in front of the player, made first: the
                    // creature never sees them before it finds them)
                    g.world
                        .create_body(
                            &Shape::new_box(oxijolt::Vec3::new(6.0, 2.0, 0.25)).unwrap(),
                            &BodySettings::new_static()
                                .position(v3(me + Vec3::new(0.0, 2.0, -6.0))),
                        )
                        .unwrap();
                }
                // (set down 12 m ahead facing them, berserk 2 s on, as a cast makes one)
                let spot = me + Vec3::new(0.0, 0.03, -12.0);
                let cast_at = g.tick;
                let berserk = cast_at + (BERSERK_AFTER / DT).round() as u64;
                if what == "spider" {
                    g.spawn_spider(spot, 0.0).expect("a spider");
                    g.spiders.last_mut().unwrap().berserk_at = Some(berserk);
                } else {
                    g.spawn_zombie_of(0, spot, 0.0).expect("a zombie");
                    let z = g.zombies.last_mut().unwrap();
                    z.berserk_at = Some(berserk);
                    z.runner = false;
                }
                let mut shot = case != "wall+shot";
                let mut bit = None;
                while g.tick < cast_at + (60.0 / DT) as u64 {
                    if !shot && g.tick >= cast_at + (3.0 / DT) as u64 {
                        g.event(
                            "shot",
                            me + Vec3::Y * 1.4,
                            json!({"kind": "pistol", "by": g.players[0].id}),
                        );
                        shot = true;
                    }
                    g.step();
                    if std::env::var("SPAWNZS2_TRACE").is_ok() && (g.tick - cast_at) % 30 == 0 {
                        if let Some(h) = g.spiders.last() {
                            let p = h.spider.torso_state(&g.world).0;
                            eprintln!(
                                "TRACE {:.1} s spider at ({:.1}, {:.1}) sensed {:?} heard {:?} rage {:?} hunting {} mode {:?}",
                                (g.tick - cast_at) as f32 * DT,
                                p.x - me.x,
                                p.z - me.z,
                                h.wits.sensed,
                                h.wits.heard,
                                h.rage.car,
                                h.hunting,
                                h.wits.mode
                            );
                        }
                    }
                    if g.injured(0) || matches!(g.players[0].mode, Mode::Dead { .. }) {
                        bit = Some((g.tick - cast_at) as f32 * DT);
                        break;
                    }
                }
                out.push(match bit {
                    Some(t) => format!("{t:.2} s"),
                    None => "none in 60 s".into(),
                });
            }
            println!("SPAWNZS2 BITE {what} {case}: {out:?}");
        }
    }
}

/// The town with one player joined, the horde away, a step taken.
fn town_game() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    g.step();
    g
}

/// Lamp post `i` knocked down as its mount gives: its weld gone, its lamps out, pushed over.
fn knock_post(g: &mut Game, i: usize) {
    let w = g.posts[i].weld.take().expect("standing");
    let _ = g.world.remove_constraint(w);
    g.posts[i].down = Some(g.tick);
    let l = std::mem::take(&mut g.posts[i].lights);
    g.dead_lights.extend(&l);
    let push = g.posts[i].reach.normalize_or_zero();
    if let Ok(mut b) = g.world.body_mut(g.posts[i].body) {
        b.activate();
        let _ = b.set_angular_velocity((push.cross(Vec3::Y) * -2.0).into());
    }
}

/// Player 0 set down far off, out of sight of `home` (the far floor's corner of the town).
fn away_from(g: &mut Game, home: Vec3) {
    for d in [300.0f32, 400.0, 500.0] {
        for a in 0..8 {
            let an = a as f32 * std::f32::consts::FRAC_PI_4;
            let p = home + Vec3::new(an.sin(), 0.0, an.cos()) * d;
            crate::tests::smart::put(g, p);
            g.step();
            if g.post_unseen(home) {
                return;
            }
        }
    }
    panic!("nowhere out of sight of the post");
}

/// D-177's third addition (the owner, 2026-11-25: "lamp posts can come back, not sure when"): a lamp
/// post knocked down lies while a player is near it (40 s, its while 30 s here), and stands again at
/// its foot, upright, welded, its lamps lit, within a second or two of that player going out of
/// sight of it; a post despawned comes back the same way.
#[test]
fn a_lamp_post_stands_again_unseen() {
    let mut g = town_game();
    g.settings.set_for_test(crate::settings::K::PostBack, 30.0);
    let me = feet(&g, 0);
    let i = (0..g.posts.len())
        .filter(|&i| !g.posts[i].lit.is_empty())
        .min_by(|&a, &b| {
            (g.posts[a].home - me)
                .length()
                .total_cmp(&(g.posts[b].home - me).length())
        })
        .expect("a lit post");
    let (home, lit) = (g.posts[i].home, g.posts[i].lit.clone());
    knock_post(&mut g, i);
    crate::tests::smart::put(&mut g, home + Vec3::new(0.0, 0.0, 12.0));
    let down_at = g.tick;
    steps(&mut g, (40.0 / DT) as u64);
    let lying = g.posts[i].weld.is_none();
    let fallen_to = g.body_at(g.posts[i].body).distance(home);
    g.events.clear();
    away_from(&mut g, home);
    let gone_at = g.tick;
    let mut stood = g.posts[i].weld.is_some().then_some(0.0);
    while g.tick < gone_at + (10.0 / DT) as u64 {
        g.step();
        if stood.is_none() && g.posts[i].weld.is_some() {
            stood = Some((g.tick - gone_at) as f32 * DT);
        }
    }
    let (p, q) = pose(&g.world, g.posts[i].body).unwrap();
    let lit_again = lit.iter().all(|l| !g.dead_lights.contains(l)) && g.posts[i].lights == lit;
    let told = g
        .events
        .iter()
        .any(|e| e["k"] == "mended" && e["what"] == "post");
    println!(
        "SPAWNZS3 POST knocked down: lying after 40 s with a player 12 m off {lying} (its middle {fallen_to:.1} m from its foot); stood again {stood:?} s after they went out of sight ({:.0} s after it fell), {:.3} m from its foot, up {:.4}, lit {lit_again}, told {told}",
        (gone_at - down_at) as f32 * DT,
        p.distance(home),
        (q * Vec3::Y).y
    );
    assert!(lying, "it waits while seen");
    assert!(stood.is_some_and(|s| s <= 2.0), "it stands again unseen");
    assert!(p.distance(home) < 0.05 && (q * Vec3::Y).y > 0.999);
    assert!(lit_again && told);
    // despawned: kept, and made again the same way
    let n = g.posts.len();
    stand_at(&mut g, 0, home + Vec3::new(0.0, 0.0, 8.0));
    ready(&mut g, 0, DESPAWN, "");
    let why = cast(&mut g, 0, home + Vec3::Y * 2.5);
    let taken = (g.posts.len(), g.posts_gone.len());
    steps(&mut g, (35.0 / DT) as u64);
    let waited = g.posts_gone.len();
    away_from(&mut g, home);
    let gone_at = g.tick;
    while g.tick < gone_at + (5.0 / DT) as u64 && !g.posts_gone.is_empty() {
        g.step();
    }
    let back = g.posts.iter().position(|p| p.home.distance(home) < 0.01);
    let welded = back.is_some_and(|j| g.posts[j].weld.is_some());
    let lit_back = lit.iter().all(|l| !g.dead_lights.contains(l));
    println!(
        "SPAWNZS3 POST despawned: {why:?}, posts {n} then {} with {} kept; still kept after 35 s with a player 8 m off: {waited}; made again {:.2} s after they went out of sight: {back:?}, welded {welded}, lit {lit_back}",
        taken.0,
        taken.1,
        (g.tick - gone_at) as f32 * DT
    );
    assert!(why.is_none() && taken == (n - 1, 1));
    assert_eq!(waited, 1, "it waits while seen");
    assert!(back.is_some() && welded && lit_back);
    assert_eq!(g.posts.len(), n);
}

/// D-177's third addition: at the city's turn every post down stands again whatever its while (the
/// default 600 s), unseen.
#[test]
fn the_citys_turn_stands_the_lamp_posts_again() {
    let mut g = town_game();
    let me = feet(&g, 0);
    let mut by: Vec<usize> = (0..g.posts.len()).collect();
    by.sort_by(|&a, &b| {
        (g.posts[a].home - me)
            .length()
            .total_cmp(&(g.posts[b].home - me).length())
    });
    let three: Vec<usize> = by.into_iter().take(3).collect();
    for &i in &three {
        knock_post(&mut g, i);
    }
    steps(&mut g, 120);
    let homes: Vec<Vec3> = three.iter().map(|&i| g.posts[i].home).collect();
    // (what a look costs with three down and seen: the town's 170-odd posts gone through)
    let t0 = Instant::now();
    let none = g.posts_back(false);
    let seen_us = t0.elapsed().as_secs_f64() * 1e6;
    away_from(&mut g, homes[0]);
    let unseen = homes.iter().filter(|h| g.post_unseen(**h)).count();
    let before = three.iter().filter(|&&i| g.posts[i].weld.is_some()).count();
    let t0 = Instant::now();
    let stood = g.posts_back(true);
    let turn_us = t0.elapsed().as_secs_f64() * 1e6;
    steps(&mut g, 2);
    let after = three.iter().filter(|&&i| g.posts[i].weld.is_some()).count();
    println!(
        "SPAWNZS3 POST the city's turn: three down, {unseen} unseen; standing {before} before, {stood} stood, {after} standing after; a look with them down and seen {seen_us:.0} µs ({none} stood), the turn's {turn_us:.0} µs"
    );
    assert_eq!(before, 0);
    assert_eq!(after, unseen);
    assert!(unseen >= 1);
}

/// Bite5's probe of the strong zombie that holds and never bites (`a_spawned_zombie_runs_at_you_and_bites`
/// with the walk's lunge): `SPAWNZS_KIND` (city-zombie-strong) cast as that test casts it, and every
/// quarter second from its first touch, its head's gap to the player, its hold (time, its head
/// off), whether its hands or chest grip them, its brain's mode, its chest's up, its head's height
/// over their feet, and whether it lunges.
#[test]
#[ignore = "a probe: cargo test -p play --release spawnzs_hold_probe -- --ignored --nocapture"]
fn spawnzs_hold_probe() {
    let kind = std::env::var("SPAWNZS_KIND").unwrap_or_else(|_| "city-zombie-strong".into());
    let mut g = floor(1);
    stand_at(&mut g, 0, AT);
    ready(&mut g, 0, SPAWN, &kind);
    let _ = cast(&mut g, 0, AT + Vec3::new(0.0, 0.0, -12.0));
    let Made::Zombie(serial) = last_made(&g, 0) else {
        panic!("no zombie made");
    };
    let start = g.tick;
    let mut first = None;
    while g.tick < start + (30.0 / DT) as u64 {
        g.step();
        let Some(zi) = zombie_of(&g, serial) else {
            break;
        };
        let gap = g.head_gap(zi, 0);
        let gripping = g.grip_gap(zi, 0).is_some_and(|x| x <= crate::bite::CONTACT);
        if first.is_none() && (gap.is_some_and(|x| x <= crate::bite::CONTACT) || gripping) {
            first = Some(g.tick);
        }
        let Some(f) = first else { continue };
        if (g.tick - f) % 15 != 0 {
            continue;
        }
        let key = g.zombies[zi].body.parts[h::PELVIS];
        let hold = g.bite.holds.iter().find(|x| x.zombie == key);
        let lunging = g.bite.lunges.iter().any(|l| l.0 == key);
        let st = h::State::read(&g.world, &g.zombies[zi].body);
        let b = g.zombies[zi].brain.as_ref().expect("a brain");
        let (spot, part) = g.bite_spot(0, st.pos[h::HEAD]);
        let lean = g
            .gore
            .leans
            .get(&key)
            .map(|l| (l.0 * 100.0).round() / 100.0);
        let axis = (st.pos[h::CHEST] - feet(&g, 0)).with_y(0.0).length();
        println!(
            "HOLDPROBE spot part {part}: head to it across {:.2} m, above it {:.2} m; its chest {axis:.2} m from their middle; lean share {lean:?}",
            (spot - st.pos[h::HEAD]).with_y(0.0).length(),
            st.pos[h::HEAD].y - spot.y
        );
        println!(
            "HOLDPROBE {:.2} s: gap {:?}, hold {:?}, grip {gripping}, mode {:.0}, chest up {:.2}, head {:.2} m over their feet, pelvis {:.2}, lunging {lunging}, falls {}, injured {}",
            (g.tick - start) as f32 * DT,
            gap.map(|x| (x * 100.0).round() / 100.0),
            hold.map(|x| (
                (x.held * 100.0).round() / 100.0,
                (x.head_off * 100.0).round() / 100.0
            )),
            b.code(),
            st.upright(),
            st.pos[h::HEAD].y - feet(&g, 0).y,
            st.pos[h::PELVIS].y - feet(&g, 0).y,
            b.falls,
            g.injured(0),
        );
        if g.injured(0) {
            break;
        }
    }
}
