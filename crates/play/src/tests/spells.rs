//! The spells on 6 (D-177): the spell wand needs the wand; spawn makes what is picked from the data
//! files where you look, ten each at most (the eleventh takes the oldest); despawn takes loose
//! things and empty vehicles, never a player, an occupied vehicle, anything held fast or the
//! boards; a world thing taken is kept, ten at most (the eleventh brings the earliest back), and
//! comes back by its home's rules or the daily change.

use super::*;
use crate::spells::{CAST_GAP, DESPAWN, DESPAWN_MOST, Kind, SPAWN, SPAWN_MOST, Target};

/// Where these measures stand: the far floor east of the town (its top at 0).
const AT: Vec3 = Vec3::new(1000.0, 0.0, -300.0);

/// The far floor with `n` players joined, the horde and the spiders sent away, a step taken.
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
    steps(g, 10);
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

/// Player `k` with the wand on 6, spell `spell` and row `what` picked.
fn ready(g: &mut Game, k: usize, spell: u8, what: u16) {
    if !g.players[k].has_wand {
        g.give_wand(k, Tool::Spell);
    }
    g.players[k].input.slot = 6;
    g.players[k].input.spell = spell;
    g.players[k].input.what = what;
    g.step();
}

/// A click by player `k` looking at `at`, and the cast gap after it; what fizzled, if anything.
fn cast(g: &mut Game, k: usize, at: Vec3) -> Option<String> {
    aim(g, k, at);
    g.step();
    g.events.clear();
    g.players[k].input.clicks += 1;
    g.step();
    let why = g
        .events
        .iter()
        .find(|e| e["k"] == "spell_fizzle")
        .and_then(|e| e["why"].as_str())
        .map(str::to_string);
    steps(g, CAST_GAP);
    why
}

fn caster<'a>(g: &'a Game, k: usize) -> &'a crate::spells::Caster {
    let name = &g.players[k].name;
    g.spells
        .casters
        .iter()
        .find(|c| &c.name == name)
        .expect("a caster")
}

fn alive(g: &Game) -> usize {
    g.objs.iter().filter(|o| o.alive).count()
}

fn up_of(g: &Game, b: BodyId) -> f32 {
    pose(&g.world, b).map_or(0.0, |(_, q)| (q * Vec3::Y).y)
}

/// The spawn list is the data files: every free thing (`things/*.toml` with no weld to the world,
/// no lamp, screen or fire) and every vehicle but those left out, each spawned on the far floor
/// once: each stands where it was cast, upright, two seconds on.
#[test]
fn every_row_of_the_spawn_list_comes_out() {
    let mut g = floor(1);
    let things: Vec<&str> = g
        .spells
        .list
        .iter()
        .filter(|s| s.kind == Kind::Thing)
        .map(|s| s.file)
        .collect();
    let vehicles: Vec<&str> = g
        .spells
        .list
        .iter()
        .filter(|s| s.kind == Kind::Vehicle)
        .map(|s| s.file)
        .collect();
    println!(
        "SPELLS the spawn list: {} things {things:?}, {} vehicles {vehicles:?}",
        things.len(),
        vehicles.len()
    );
    for f in ["crate", "bench", "sofa", "pallet"] {
        assert!(things.contains(&f), "{f} in the list");
    }
    for f in ["lamp-post", "billboard", "barrel", "tree"] {
        assert!(!things.contains(&f), "{f} not in the list");
    }
    for f in ["sedan", "semi", "limo", "heli", "motorbike"] {
        assert!(vehicles.contains(&f), "{f} in the list");
    }
    for (f, _) in crate::spells::NOT_SPAWNED {
        assert!(!vehicles.contains(&f), "{f} left out");
    }
    // (the creatures at the end, D-177's addition: made and set berserk, they run off, so
    // `tests/spawnzs.rs` measures them)
    let creatures: Vec<&str> = g
        .spells
        .list
        .iter()
        .filter(|s| matches!(s.kind, Kind::Zombie | Kind::Spider))
        .map(|s| s.file)
        .collect();
    println!("SPELLS the creatures: {creatures:?}");
    for f in ["city-zombie", "city-zombie-strong", "spider"] {
        assert!(creatures.contains(&f), "{f} in the list");
    }
    stand_at(&mut g, 0, AT);
    let n = g.spells.list.len();
    let mut bad = Vec::new();
    for i in 0..n {
        let s = g.spells.list[i].clone();
        if matches!(s.kind, Kind::Zombie | Kind::Spider) {
            continue;
        }
        // (each on a fresh patch of the floor, 60 m apart, cast 12 m ahead)
        let me = AT
            + Vec3::new(
                (i % 10) as f32 * 60.0 - 270.0,
                0.0,
                (i / 10) as f32 * 60.0 - 120.0,
            );
        stand_at(&mut g, 0, me);
        ready(&mut g, 0, SPAWN, i as u16);
        // (the limo and the 18-wheeler longer than the rest: their middle further off)
        let ahead = match s.file {
            "semi" => 22.0,
            "limo" => 16.0,
            _ => 12.0,
        };
        let spot = me + Vec3::new(0.0, 0.0, -ahead);
        let why = cast(&mut g, 0, spot);
        steps(&mut g, 120);
        let c = caster(&g, 0);
        let made = c
            .spawned
            .back()
            .filter(|x| x.what == s.file)
            .map(|x| x.made.clone());
        let (ok, at, up) = match &made {
            Some(crate::spells::Made::Thing(o)) => {
                let b = g.objs[*o].body.unwrap();
                (g.objs[*o].alive, g.body_at(b), up_of(&g, b))
            }
            Some(crate::spells::Made::Vehicles(slots)) => {
                let ch = g.vehs[slots[0]].built.chassis;
                (
                    slots.iter().all(|&s| g.standing(s)),
                    g.body_at(ch),
                    up_of(&g, ch),
                )
            }
            _ => (false, Vec3::ZERO, 0.0),
        };
        let off = (at - spot).with_y(0.0).length();
        println!(
            "SPELLS spawned {:>10} ({:?}): made {ok}, {off:.2} m from the spot, up {up:.3}, its middle {:.2} m up{}",
            s.file,
            s.kind,
            at.y,
            why.map(|w| format!(", fizzled: {w}")).unwrap_or_default()
        );
        // (the limo's and the rig's middle is behind their first half's)
        let far = if s.file == "limo" || s.file == "semi" {
            6.0
        } else {
            0.6
        };
        if !ok || up < 0.95 || off > far {
            bad.push(s.file);
        }
    }
    assert!(bad.is_empty(), "these did not come out standing: {bad:?}");
}

/// D-169 and D-177: without the wand 6 casts nothing and nothing is seen in the hand; with it the
/// others see the spell wand (code 6); lost, nothing again.
#[test]
fn six_needs_the_wand() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT);
    g.players[0].input.slot = 6;
    g.players[0].input.spell = SPAWN;
    g.players[0].input.what = row(&g, "crate");
    g.step();
    let before = alive(&g);
    let why = cast(&mut g, 0, AT + Vec3::new(0.0, 0.0, -5.0));
    let after = alive(&g);
    let p = &g.players[0];
    let seen = arms::held_code(p.slot, p.gun, p.wand_in_hand());
    println!("SPELLS no wand on 6: objects {before} then {after}, fizzled {why:?}, seen {seen}");
    assert_eq!(before, after, "no wand: nothing made");
    assert_eq!(seen, 0);
    let r = row(&g, "crate");
    ready(&mut g, 0, SPAWN, r);
    let p = &g.players[0];
    let seen_with = arms::held_code(p.slot, p.gun, p.wand_in_hand());
    let why = cast(&mut g, 0, AT + Vec3::new(0.0, 0.0, -5.0));
    let made = caster(&g, 0).spawned.len();
    g.lose_wand(0);
    g.step();
    let p = &g.players[0];
    let seen_lost = arms::held_code(p.slot, p.gun, p.wand_in_hand());
    // (what the cast made: the caster's own spawns; the town's live objects count everything
    // the town makes meanwhile, a bus's or jeep2's sheets of metal among them, made once it has
    // stood still or is 10 s old, D-204's addition)
    let n = caster(&g, 0).spawned.len();
    let why_lost = cast(&mut g, 0, AT + Vec3::new(3.0, 0.0, -5.0));
    let made_lost = caster(&g, 0).spawned.len().saturating_sub(n);
    println!(
        "SPELLS with the wand: seen {seen_with}, fizzled {why:?}, spawned {made}; lost: seen {seen_lost}, made {made_lost}, fizzled {why_lost:?}"
    );
    assert_eq!(seen_with, 6);
    assert_eq!(made, 1);
    assert_eq!(seen_lost, 0);
    assert_eq!(made_lost, 0);
}

/// Spawn: a crate where you look, on the floor, facing you, at rest; a sedan where you look, its
/// nose the way you look, parked and off, upright; a "spawned" event with each and a trail from the
/// wand's tip.
#[test]
fn spawn_a_crate_and_a_sedan_where_you_look() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT);
    let r = row(&g, "crate");
    ready(&mut g, 0, SPAWN, r);
    let spot = AT + Vec3::new(0.0, 0.0, -5.0);
    aim(&mut g, 0, spot);
    g.step();
    g.events.clear();
    g.players[0].input.clicks += 1;
    g.step();
    let trail = g
        .events
        .iter()
        .find(|e| e["k"] == "spell")
        .cloned()
        .unwrap_or_default();
    let spawned = g.events.iter().filter(|e| e["k"] == "spawned").count();
    steps(&mut g, 90);
    let Some(crate::spells::Made::Thing(o)) = caster(&g, 0).spawned.back().map(|s| s.made.clone())
    else {
        panic!("a crate made");
    };
    let b = g.objs[o].body.unwrap();
    let at = g.body_at(b);
    let still = g
        .world
        .body(b)
        .map(|b| Vec3::from(b.linear_velocity()).length())
        .unwrap_or(9.0);
    let tip = trail["at"].as_array().map(|a| {
        Vec3::new(
            a[0].as_f64().unwrap() as f32,
            a[1].as_f64().unwrap() as f32,
            a[2].as_f64().unwrap() as f32,
        )
    });
    println!(
        "SPELLS a crate: at ({:.2}, {:.3}, {:.2}), {:.3} m from the spot along the ground, moving {still:.3} m/s, up {:.3}; the trail from {tip:?} (eye {:?}); {spawned} spawned event",
        at.x,
        at.y,
        at.z,
        (at - spot).with_y(0.0).length(),
        up_of(&g, b),
        eye(&g, 0)
    );
    assert!((at - spot).with_y(0.0).length() < 0.1);
    assert!((at.y - 0.5).abs() < 0.05, "on the floor");
    assert!(still < 0.05 && up_of(&g, b) > 0.99);
    assert_eq!(spawned, 1);
    assert!(
        tip.is_some_and(|t| t.distance(eye(&g, 0)) < 0.8),
        "from the wand"
    );
    // the sedan
    g.players[0].input.what = row(&g, "sedan");
    // (beside the crate's line: a vehicle goes on the ground, not on the crate)
    let spot = AT + Vec3::new(5.0, 0.0, -14.0);
    let why = cast(&mut g, 0, spot);
    steps(&mut g, 120);
    let Some(crate::spells::Made::Vehicles(slots)) =
        caster(&g, 0).spawned.back().map(|s| s.made.clone())
    else {
        panic!("a sedan made ({why:?})");
    };
    let s = slots[0];
    let (p, q) = pose(&g.world, g.vehs[s].built.chassis).unwrap();
    let fwd = q * Vec3::Z;
    let look = (spot - eye(&g, 0)).with_y(0.0).normalize();
    println!(
        "SPELLS a sedan: slot {s}, model {}, at ({:.2}, {:.2}, {:.2}), {:.3} m from the spot, its nose {:.3} along your look, up {:.3}, engine running {}",
        g.vehs[s].model,
        p.x,
        p.y,
        p.z,
        (p - spot).with_y(0.0).length(),
        fwd.dot(look),
        up_of(&g, g.vehs[s].built.chassis),
        g.vehs[s].ign.running()
    );
    assert_eq!(g.vehs[s].model, "sedan");
    assert!((p - spot).with_y(0.0).length() < 0.3);
    assert!(fwd.dot(look) > 0.99);
    assert!(up_of(&g, g.vehs[s].built.chassis) > 0.99);
    assert!(!g.vehs[s].ign.running(), "parked, off");
}

/// Spawn needs room: not where a player stands, not into a wall, not into a body, not on a wall's
/// face; a vehicle on the ground only. Nothing is made and the caster is told why.
#[test]
fn spawn_needs_room() {
    let mut g = floor(2);
    stand_at(&mut g, 0, AT);
    stand_at(&mut g, 1, AT + Vec3::new(0.0, 0.0, -5.0));
    // a wall 10 m off
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(4.0, 2.0, 0.2)).unwrap(),
            &BodySettings::new_static().position(RVec3::new(AT.x + 8.0, 2.0, AT.z - 10.0)),
        )
        .unwrap();
    let r = row(&g, "crate");
    ready(&mut g, 0, SPAWN, r);
    let at_player = cast(&mut g, 0, AT + Vec3::new(0.0, 0.0, -5.0));
    let at_feet = cast(&mut g, 0, AT + Vec3::new(0.7, 0.0, -4.6));
    let on_face = cast(&mut g, 0, Vec3::new(AT.x + 8.0, 1.0, AT.z - 9.8));
    let by_wall = cast(&mut g, 0, Vec3::new(AT.x + 8.0, 0.0, AT.z - 9.6));
    g.players[0].input.what = row(&g, "sedan");
    let car_by_wall = cast(&mut g, 0, Vec3::new(AT.x + 8.0, 0.0, AT.z - 8.0));
    let made = caster(&g, 0).spawned.len();
    println!(
        "SPELLS no room: at a player {at_player:?}, by their feet {at_feet:?}, on a wall's face {on_face:?}, against the wall {by_wall:?}, a sedan by the wall {car_by_wall:?}; made {made}"
    );
    assert_eq!(at_player.as_deref(), Some("someone is in the way"));
    assert_eq!(at_feet.as_deref(), Some("no room there"));
    assert_eq!(on_face.as_deref(), Some("aim at the ground or a surface"));
    assert_eq!(by_wall.as_deref(), Some("no room there"));
    assert_eq!(car_by_wall.as_deref(), Some("no room there"));
    assert_eq!(made, 0);
    // a crate on a crate: on its top, which faces up
    g.players[0].input.what = row(&g, "crate");
    let first = cast(&mut g, 0, AT + Vec3::new(-3.0, 0.0, -4.0));
    steps(&mut g, 60);
    let top = AT + Vec3::new(-3.0, 1.0, -4.0);
    let second = cast(&mut g, 0, top);
    steps(&mut g, 90);
    let tops: Vec<f32> = caster(&g, 0)
        .spawned
        .iter()
        .filter_map(|s| match s.made {
            crate::spells::Made::Thing(o) => g.objs[o].body.map(|b| g.body_at(b).y),
            _ => None,
        })
        .collect();
    println!("SPELLS a crate on a crate: {first:?} {second:?}, their middles {tops:?} m up");
    assert!(first.is_none() && second.is_none());
    assert!(tops.len() == 2 && (tops[1] - 1.5).abs() < 0.06);
}

/// The eleventh spawn takes the oldest away with a puff: ten in the world.
#[test]
fn the_eleventh_spawn_takes_the_oldest() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT);
    let r = row(&g, "crate");
    ready(&mut g, 0, SPAWN, r);
    let mut objs = Vec::new();
    let mut puffs = 0;
    for i in 0..SPAWN_MOST + 1 {
        let spot = AT + Vec3::new(i as f32 * 1.6 - 8.0, 0.0, -6.0);
        aim(&mut g, 0, spot);
        g.step();
        g.events.clear();
        g.players[0].input.clicks += 1;
        g.step();
        puffs += g
            .events
            .iter()
            .filter(|e| e["k"] == "vanished" && e["why"] == "oldest")
            .count();
        steps(&mut g, CAST_GAP);
        if let Some(crate::spells::Made::Thing(o)) =
            caster(&g, 0).spawned.back().map(|s| s.made.clone())
        {
            objs.push(o);
        }
    }
    let alive_ones = objs.iter().filter(|&&o| g.objs[o].alive).count();
    println!(
        "SPELLS eleven crates: {} made, {alive_ones} in the world, the first alive {}, {} on the list, {puffs} taken away as the oldest",
        objs.len(),
        g.objs[objs[0]].alive,
        caster(&g, 0).spawned.len()
    );
    assert_eq!(objs.len(), SPAWN_MOST + 1);
    assert_eq!(alive_ones, SPAWN_MOST);
    assert!(!g.objs[objs[0]].alive);
    assert_eq!(caster(&g, 0).spawned.len(), SPAWN_MOST);
    assert_eq!(puffs, 1);
}

/// Despawn: a world crate and a parked world sedan vanish and are kept (two taken); your own
/// spawned crate vanishes for good and counts for nothing; never a player, an occupied car, a wall.
#[test]
fn despawn_takes_loose_things_and_empty_vehicles() {
    let mut g = floor(3);
    stand_at(&mut g, 0, AT);
    stand_at(&mut g, 1, AT + Vec3::new(6.0, 0.0, 0.0));
    stand_at(&mut g, 2, AT + Vec3::new(-6.0, 0.0, 0.0));
    // a world crate and two parked sedans, made as the town makes them
    let wc = g
        .spawn_loose(
            "crate",
            AT + Vec3::new(0.0, 0.02, -5.0),
            Quat::IDENTITY,
            &[],
            true,
        )
        .unwrap();
    let bay = |at: Vec3| city::Bay {
        model: "sedan",
        name: "sedan",
        at: [at.x, at.y, at.z],
        heading: 90.0,
        spot: [at.x, at.y, at.z],
        lines: None,
    };
    let n = g.vehs.len();
    let parked = g
        .lot_vehicle(&bay(AT + Vec3::new(0.0, 0.0, -12.0)), n)
        .unwrap();
    let n = g.vehs.len();
    let driven = g
        .lot_vehicle(&bay(AT + Vec3::new(-10.0, 0.0, -12.0)), n)
        .unwrap();
    g.enter_running(1, driven).unwrap();
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(2.0, 2.0, 0.2)).unwrap(),
            &BodySettings::new_static().position(RVec3::new(AT.x + 10.0, 2.0, AT.z - 8.0)),
        )
        .unwrap();
    steps(&mut g, 60);
    ready(&mut g, 0, DESPAWN, 0);
    let crate_at = g.body_at(g.objs[wc].body.unwrap());
    let a = cast(&mut g, 0, crate_at);
    let crate_gone = !g.objs[wc].alive;
    let car_at = g.body_at(g.vehs[parked].built.chassis);
    let b = cast(&mut g, 0, car_at);
    let car_gone = !g.standing(parked);
    let taken = caster(&g, 0).taken.len();
    // never a player, an occupied car, a wall
    let them = feet(&g, 2) + Vec3::Y;
    let at_player = cast(&mut g, 0, them);
    let driven_at = g.body_at(g.vehs[driven].built.chassis);
    let at_driven = cast(&mut g, 0, driven_at);
    let at_wall = cast(&mut g, 0, Vec3::new(AT.x + 10.0, 1.0, AT.z - 7.8));
    let at_floor = cast(&mut g, 0, AT + Vec3::new(2.0, 0.0, -3.0));
    // your own spawned crate: gone for good, counted for nothing
    g.players[0].input.spell = SPAWN;
    g.players[0].input.what = row(&g, "crate");
    cast(&mut g, 0, AT + Vec3::new(-3.0, 0.0, -4.0));
    steps(&mut g, 60);
    let Some(crate::spells::Made::Thing(mine)) =
        caster(&g, 0).spawned.back().map(|s| s.made.clone())
    else {
        panic!("a crate spawned");
    };
    g.players[0].input.spell = DESPAWN;
    let mine_at = g.body_at(g.objs[mine].body.unwrap());
    let c = cast(&mut g, 0, mine_at);
    println!(
        "SPELLS despawn: a world crate {a:?} gone {crate_gone}, a parked sedan {b:?} gone {car_gone}, {taken} taken; a player {at_player:?}, a driven sedan {at_driven:?} (still standing {}), a wall {at_wall:?}, the floor {at_floor:?}; my spawned crate {c:?} gone {}, then {} spawned and {} taken",
        g.standing(driven),
        !g.objs[mine].alive,
        caster(&g, 0).spawned.len(),
        caster(&g, 0).taken.len()
    );
    assert!(a.is_none() && crate_gone);
    assert!(b.is_none() && car_gone);
    assert_eq!(taken, 2);
    assert_eq!(at_player.as_deref(), Some("never a player"));
    // (spawnzs2, the owner: "despawn should remove anything including town zombies": the driven
    // sedan is taken, its driver out on foot; D-177 refused it)
    assert_eq!(at_driven, None);
    assert!(!g.standing(driven));
    assert!(g.players[1].mode == Mode::Walk, "its driver out on foot");
    assert_eq!(at_wall.as_deref(), Some("it is held fast"));
    assert_eq!(at_floor.as_deref(), Some("it is held fast"));
    assert!(c.is_none() && !g.objs[mine].alive);
    assert_eq!(caster(&g, 0).spawned.len(), 0);
    assert_eq!(caster(&g, 0).taken.len(), 3);
}

/// The eleventh world thing despawned brings the earliest back where it stood, with a puff: ten
/// taken. The car taken first comes back in its slot, parked where it stood.
#[test]
fn the_eleventh_despawn_brings_the_earliest_back() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT);
    let n = g.vehs.len();
    let bay = city::Bay {
        model: "sedan",
        name: "sedan",
        at: [AT.x - 6.0, 0.0, AT.z - 14.0],
        heading: 90.0,
        spot: [AT.x - 6.0, 0.0, AT.z - 14.0],
        lines: None,
    };
    let car = g.lot_vehicle(&bay, n).unwrap();
    let crates: Vec<usize> = (0..DESPAWN_MOST)
        .map(|i| {
            g.spawn_loose(
                "crate",
                AT + Vec3::new(i as f32 * 1.6 - 7.0, 0.02, -6.0),
                Quat::IDENTITY,
                &[],
                true,
            )
            .unwrap()
        })
        .collect();
    steps(&mut g, 60);
    ready(&mut g, 0, DESPAWN, 0);
    let car_was = g.body_at(g.vehs[car].built.chassis);
    cast(&mut g, 0, car_was);
    let car_gone = !g.standing(car);
    for &o in &crates {
        let at = g.body_at(g.objs[o].body.unwrap());
        cast(&mut g, 0, at);
    }
    steps(&mut g, 60);
    let back = g.standing(car);
    let car_now = g.body_at(g.vehs[car].built.chassis);
    let gone = crates.iter().filter(|&&o| !g.objs[o].alive).count();
    println!(
        "SPELLS eleven despawned: the car gone {car_gone}, then back in its slot {back}, {:.3} m from where it stood, {} engine running {}; {gone} crates gone, {} taken",
        (car_now - car_was).length(),
        g.vehs[car].model,
        g.vehs[car].ign.running(),
        caster(&g, 0).taken.len()
    );
    assert!(car_gone && back);
    assert!((car_now - car_was).length() < 0.3);
    assert!(!g.vehs[car].ign.running());
    assert_eq!(gone, DESPAWN_MOST);
    assert_eq!(caster(&g, 0).taken.len(), DESPAWN_MOST);
    // the next brings the first crate back where it stood
    let first_at = AT + Vec3::new(-7.0, 0.5, -6.0);
    let n = alive(&g);
    let car_at = g.body_at(g.vehs[car].built.chassis);
    g.events.clear();
    cast(&mut g, 0, car_at);
    steps(&mut g, 30);
    let came = g.objs.iter().rposition(|o| o.alive && o.mat == "wood");
    let at = came.and_then(|o| g.objs[o].body).map(|b| g.body_at(b));
    println!(
        "SPELLS the twelfth: objects {n} then {}, a crate back at {at:?} (it stood at {first_at})",
        alive(&g)
    );
    assert!(at.is_some_and(|a| a.distance(first_at) < 0.1));
}

/// A home's car despawned comes back by its home's rules (comeback.rs: a fresh one a minute on),
/// and the caster's list lets it go then.
#[test]
fn a_home_car_despawned_comes_home() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT);
    let home = AT + Vec3::new(0.0, 0.0, -14.0);
    let n = g.vehs.len();
    let bay = city::Bay {
        model: "pickup",
        name: "pickup",
        at: [home.x, 0.0, home.z],
        heading: 90.0,
        spot: [home.x, 0.0, home.z],
        lines: None,
    };
    let car = g.lot_vehicle(&bay, n).unwrap();
    g.watch_home(crate::comeback::Kind::Car, vec![car], home, 90.0);
    steps(&mut g, 60);
    ready(&mut g, 0, DESPAWN, 0);
    let at = g.body_at(g.vehs[car].built.chassis);
    cast(&mut g, 0, at);
    let gone = !g.standing(car);
    let taken = caster(&g, 0).taken.len();
    let mut back_at = None;
    for t in 0..(crate::comeback::AFTER as u64 + 5) * 60 {
        g.step();
        if g.vehs.iter().enumerate().any(|(s, v)| {
            v.model == "pickup"
                && g.standing(s)
                && (g.body_at(v.built.chassis) - home).with_y(0.0).length() < 0.5
        }) {
            back_at = Some(t as f32 / 60.0);
            break;
        }
    }
    steps(&mut g, 31);
    println!(
        "SPELLS a home's pickup despawned: gone {gone}, {taken} taken; a fresh one at home {back_at:?} s on; then {} taken",
        caster(&g, 0).taken.len()
    );
    assert!(gone && taken == 1);
    assert!(back_at.is_some_and(|t| t > crate::comeback::AFTER - 1.0));
    assert_eq!(caster(&g, 0).taken.len(), 0);
}

/// The daily change's hook: what was taken from a place made again is forgotten, the rest comes
/// back where it stood.
#[test]
fn the_daily_change_brings_back_or_forgets() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT);
    let east = g
        .spawn_loose(
            "crate",
            AT + Vec3::new(4.0, 0.02, -6.0),
            Quat::IDENTITY,
            &[],
            true,
        )
        .unwrap();
    let west = g
        .spawn_loose(
            "crate",
            AT + Vec3::new(-4.0, 0.02, -6.0),
            Quat::IDENTITY,
            &[],
            true,
        )
        .unwrap();
    steps(&mut g, 60);
    ready(&mut g, 0, DESPAWN, 0);
    for o in [east, west] {
        let at = g.body_at(g.objs[o].body.unwrap());
        cast(&mut g, 0, at);
    }
    let taken = caster(&g, 0).taken.len();
    // (the east half made again)
    g.spells_daily(&|p: Vec3| p.x > AT.x);
    let near = |g: &Game, p: Vec3| {
        g.objs.iter().any(|o| {
            o.alive && o.mat == "wood" && o.body.is_some_and(|b| g.body_at(b).distance(p) < 0.1)
        })
    };
    let west_back = near(&g, AT + Vec3::new(-4.0, 0.5, -6.0));
    let east_back = near(&g, AT + Vec3::new(4.0, 0.5, -6.0));
    println!(
        "SPELLS the daily change: {taken} taken; the west crate back {west_back}, the east (its place made again) back {east_back}; {} taken after",
        caster(&g, 0).taken.len()
    );
    assert_eq!(taken, 2);
    assert!(west_back && !east_back);
    assert_eq!(caster(&g, 0).taken.len(), 0);
}

/// In the town: since spawnzs2 (the owner: "despawn should remove anything including town zombies")
/// a tree on its weld, the billboard, a lamp's post, a bench and a zombie are all taken (D-177
/// refused the first three and the zombie).
#[test]
fn in_the_town_what_despawn_takes() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.step();
    // a ray at a body from round it, the first way that meets it first: what spell_target says
    let judge = |g: &Game, body: BodyId| -> Option<Result<Target, &'static str>> {
        let (p, _) = pose(&g.world, body)?;
        for i in 0..16 {
            let a = i as f32 * std::f32::consts::TAU / 16.0;
            for (r, up) in [(3.0, 1.0), (4.0, 2.5), (2.0, 0.5)] {
                let from = p + Vec3::new(a.cos() * r, up, a.sin() * r);
                let look = (p - from).normalize();
                let ray = oxijolt::RayCast::new(v3(from), (look * 10.0).into());
                if g.world
                    .cast_ray(&ray, &QueryFilter::new())
                    .ok()
                    .flatten()
                    .is_some_and(|h| h.body == body)
                {
                    return Some(g.spell_target(0, from, look));
                }
            }
        }
        None
    };
    let (held, tree_obj) = g
        .things
        .iter()
        .find(|f| f.weld.is_some() && f.kind == city::Thing::Tree)
        .map(|f| (f.body, f.obj))
        .expect("a tree");
    let (board, board_obj) = g
        .things
        .iter()
        .find(|f| f.kind == city::Thing::Billboard)
        .map(|f| (f.body, f.obj))
        .expect("the billboard");
    let post = g.posts.first().map(|p| p.body).expect("a lamp post");
    let bench = g
        .things
        .iter()
        .find(|f| f.weld.is_none() && f.kind == city::Thing::Bench)
        .map(|f| (f.body, f.obj))
        .expect("a bench");
    let zombie = g.zombies.first().map(|z| z.body.parts[0]);
    let serial = g.zombies.first().map(|z| z.serial);
    let r_tree = judge(&g, held);
    let r_board = judge(&g, board);
    let r_post = judge(&g, post);
    let r_bench = judge(&g, bench.0);
    let r_zombie = zombie.and_then(|b| judge(&g, b));
    println!(
        "SPELLS in the town: a tree {r_tree:?}, the billboard {r_board:?}, a lamp post {r_post:?}, a bench {r_bench:?}, a zombie {r_zombie:?}"
    );
    assert_eq!(r_tree, Some(Ok(Target::Thing(tree_obj))));
    assert_eq!(r_board, Some(Ok(Target::Thing(board_obj))));
    assert_eq!(r_post, Some(Ok(Target::Post(0))));
    assert_eq!(r_bench, Some(Ok(Target::Thing(bench.1))));
    if let Some(s) = serial {
        assert_eq!(r_zombie, Some(Ok(Target::Zombie(s))));
    }
}

/// A bench of the town despawned and brought back (the daily change) is a bench again: the same
/// mass, friction and shapes, in the town's things in its place, where it stood.
#[test]
fn a_town_thing_comes_back_as_it_was() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.step();
    let i = g
        .things
        .iter()
        .position(|f| f.weld.is_none() && f.kind == city::Thing::Bench)
        .expect("a bench");
    let (body, obj) = (g.things[i].body, g.things[i].obj);
    let (p, q) = pose(&g.world, body).unwrap();
    let (mass, friction) = {
        let b = g.world.body(body).unwrap();
        (b.mass().unwrap(), b.friction())
    };
    let parts = g.objs[obj].parts.len();
    // taken as a cast takes it, then the daily change
    let taken = g.take_thing_for_test(obj);
    let gone = !g.objs[obj].alive;
    g.spells.back.push(taken);
    g.spells_daily(&|_| false);
    let (body2, obj2) = (g.things[i].body, g.things[i].obj);
    let (p2, q2) = pose(&g.world, body2).unwrap();
    let (mass2, friction2) = {
        let b = g.world.body(body2).unwrap();
        (b.mass().unwrap(), b.friction())
    };
    println!(
        "SPELLS a bench taken {gone} and back: mass {mass:.2} then {mass2:.2} kg, friction {friction} then {friction2}, {parts} then {} parts, {:.4} m and {:.5} of a turn from where it stood, obj {obj} then {obj2}",
        g.objs[obj2].parts.len(),
        p.distance(p2),
        q.angle_between(q2)
    );
    assert!(gone && g.objs[obj2].alive && obj2 != obj);
    assert!((mass - mass2).abs() < 0.01 * mass && friction == friction2);
    assert_eq!(parts, g.objs[obj2].parts.len());
    assert!(p.distance(p2) < 0.01 && q.angle_between(q2) < 0.01);
}

/// The eleventh spawn never takes away one of yours that someone holds or is in: the oldest free one
/// goes instead.
#[test]
fn the_eleventh_spawn_spares_one_in_use() {
    let mut g = floor(2);
    stand_at(&mut g, 0, AT);
    stand_at(&mut g, 1, AT + Vec3::new(20.0, 0.0, 0.0));
    let r = row(&g, "crate");
    ready(&mut g, 0, SPAWN, r);
    let mut objs = Vec::new();
    for i in 0..SPAWN_MOST {
        cast(&mut g, 0, AT + Vec3::new(i as f32 * 1.6 - 8.0, 0.0, -6.0));
        if let Some(crate::spells::Made::Thing(o)) =
            caster(&g, 0).spawned.back().map(|s| s.made.clone())
        {
            objs.push(o);
        }
    }
    // (the other player holds the first as the click comes: player 0's spell is cast first)
    aim(&mut g, 0, AT + Vec3::new(0.0, 0.0, -3.0));
    g.step();
    g.events.clear();
    g.players[1].held = g.objs[objs[0]].body;
    g.players[0].input.clicks += 1;
    g.step();
    let why = g
        .events
        .iter()
        .find(|e| e["k"] == "spell_fizzle")
        .and_then(|e| e["why"].as_str())
        .map(str::to_string);
    let (first, second) = (g.objs[objs[0]].alive, g.objs[objs[1]].alive);
    println!(
        "SPELLS the eleventh with the first held: {why:?}, the first still there {first}, the second {second}, {} on the list",
        caster(&g, 0).spawned.len()
    );
    assert!(why.is_none() && first && !second);
    assert_eq!(caster(&g, 0).spawned.len(), SPAWN_MOST);
}
