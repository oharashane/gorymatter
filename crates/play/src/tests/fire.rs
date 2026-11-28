//! Fire (D-188): what catches at what flux, the fire spell lighting a crate that burns out to char,
//! a crate stack spreading and burning out (on the far floor and in a spiders' alley), a shop's
//! goods, a zombie that keeps coming while it burns and dies, a spider that flees and dies, a player
//! who dies or rolls it out, a blown-up car's petrol, what the spell refuses, a town left alone
//! that never catches, and the cost: the step, the fire's own rounds and the bytes a player is sent;
//! a petrol engine on its red line smoking and catching, and an engine let off in time cooling
//! (D-188's fourth addition).

use super::*;
use crate::fire::{self, Fuel, Key, VehPart};
use crate::spells::{CAST_GAP, FIRE};

/// Where these measures stand: the far floor east of the town (its top at 0).
const AT: Vec3 = Vec3::new(1000.0, 0.0, -300.0);

/// The far floor with `n` players joined, the horde and the spiders sent away, a step taken.
fn floor(n: usize) -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    for _ in 0..n {
        let (tx, rx) = mpsc::channel();
        drop(rx);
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

/// Player `k` with the wand on 6 and the fire spell picked; a click looking at `at`; what fizzled.
fn cast_fire_at(g: &mut Game, k: usize, at: Vec3) -> Option<String> {
    if !g.players[k].has_wand {
        g.give_wand(k, Tool::Spell);
    }
    g.players[k].input.slot = 6;
    g.players[k].input.spell = FIRE;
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

/// A thing from its file on the far floor at `at` (its middle), asleep.
fn thing(g: &mut Game, name: &str, at: Vec3) -> usize {
    g.spawn_loose(name, at, Quat::IDENTITY, &[], false)
        .expect("a thing")
}

fn entry(g: &Game, key: Key) -> Option<&fire::Entry> {
    g.fire.get(key)
}

/// Seconds a lone 1 m² slab of each fuel takes to catch under a steady flux, with a flame near
/// (piloted) and with none; and a slab of wood burning by itself and under 25 kW/m² from outside.
/// Wood's critical flux is about 12 kW/m² (Drysdale); paper, cloth and petrol catch sooner, rubber
/// later.
#[test]
fn fire_lone_surfaces_catch_as_measured() {
    let fluxes = [10.0, 12.0, 15.0, 25.0, 50.0];
    let mut rows = Vec::new();
    for fuel in [
        Fuel::Wood,
        Fuel::Paper,
        Fuel::Cloth,
        Fuel::Rubber,
        Fuel::Plastic,
        Fuel::Petrol,
        Fuel::Flesh,
    ] {
        let mut cells = Vec::new();
        for &q in &fluxes {
            let mut row = Vec::new();
            for pilot in [true, false] {
                let mut e = fire::slab(fuel);
                let dt = 0.1;
                let mut t = 0.0;
                let mut caught = None;
                while t < 600.0 {
                    e.q = q;
                    e.pilot = pilot;
                    if fire::step_entry(&mut e, dt) {
                        caught = Some(t + dt);
                        break;
                    }
                    t += dt;
                }
                row.push(caught);
            }
            cells.push(row);
        }
        rows.push((fuel, cells));
    }
    for (fuel, cells) in &rows {
        let txt: Vec<String> = fluxes
            .iter()
            .zip(cells)
            .map(|(q, c)| {
                let f = |x: &Option<f32>| x.map_or("never".to_string(), |s| format!("{s:.1} s"));
                format!("{q:.0} kW/m² {} (no flame {})", f(&c[0]), f(&c[1]))
            })
            .collect();
        println!("FIRE catches: {:7} {}", format!("{fuel:?}"), txt.join(", "));
    }
    let wood = &rows[0].1;
    // (wood: not at 10 kW/m² in ten minutes, piloted from 15; sooner the hotter)
    assert!(wood[0][0].is_none(), "wood caught at 10 kW/m²");
    assert!(wood[2][0].is_some() && wood[3][0] < wood[2][0] && wood[4][0] < wood[3][0]);
    // (by heat alone it takes more)
    assert!(wood[4][1].is_none_or(|t| Some(t) > wood[4][0]));
    // a slab of wood burning: by itself, and under 25 kW/m²
    for q in [0.0, 25.0] {
        let mut e = fire::slab(Fuel::Wood);
        fire::light_up(&mut e, 1.0);
        let (mut t, mut most) = (0.0f32, 0.0f32);
        while !e.out && t < 3600.0 {
            e.q = q;
            fire::step_entry(&mut e, 0.1);
            most = most.max(e.heat);
            t += 0.1;
        }
        println!(
            "FIRE a 1 m² slab of 10 kg of wood alight under {q:.0} kW/m²: {most:.0} kW at most, out after {t:.0} s, {:.1} kg of char left",
            e.mass
        );
        assert!(e.out && (e.mass - 2.0).abs() < 0.01);
    }
}

/// The fire spell at a crate on the far floor: it catches, its fire grows over it, it burns at a
/// crate's heat and goes out, charred; what it weighed in wood and what is left; and the page told
/// each change once.
#[test]
fn the_spell_lights_a_crate_and_it_burns_out_to_char() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 6.0));
    let o = thing(&mut g, "crate", AT + Vec3::new(0.0, 0.5, 0.0));
    steps(&mut g, 30);
    let why = cast_fire_at(&mut g, 0, AT + Vec3::new(0.0, 0.5, 0.0));
    assert_eq!(why, None, "the spell fizzled");
    let key = Key::Obj(o);
    let e = entry(&g, key).expect("the crate an entry");
    assert!(e.burning(), "the crate alight");
    let mass0 = e.mass0;
    let (mut t, mut most, mut most_at, mut full_at, mut events, mut bytes) =
        (0.0f32, 0.0f32, 0.0f32, None, 0usize, 0usize);
    let dt = DT;
    while t < 1500.0 {
        g.step();
        t += dt;
        for ev in g.events.drain(..) {
            if ev["k"] == "burn" {
                events += 1;
                bytes += ev.to_string().len();
            }
        }
        let Some(e) = entry(&g, key) else { break };
        if e.heat > most {
            most = e.heat;
            most_at = t;
        }
        if full_at.is_none() && e.lit >= 0.999 {
            full_at = Some(t);
        }
        if e.out {
            break;
        }
    }
    let e = entry(&g, key).expect("the crate still an entry");
    println!(
        "FIRE a crate lit by the spell: {mass0:.1} kg of wood, alight all over after {:.0} s, {most:.0} kW at most at {most_at:.0} s, out after {t:.0} s, {:.1} kg of char left, char level {}; {events} burn events, {bytes} bytes",
        full_at.unwrap_or(f32::NAN),
        e.mass,
        e.char_level()
    );
    assert!(e.out, "the crate burnt out within 25 minutes");
    assert_eq!(e.char_level(), 9);
    assert!((e.mass - 0.2 * mass0).abs() < 0.1);
    assert!(most > 300.0, "a crate's fire: hundreds of kW");
}

/// A stack of ten crates (the town's, four, three, two, one) on the far floor with crates set out
/// 1.5, 2.5, 4 and 6 m from its side and a pallet 1 m over the top: one bottom crate lit, how the
/// fire goes through the stack, how far it reaches, the heat at its most, and when it is out.
fn stack_scene(g: &mut Game, base: Vec3, along: Vec3) -> (Vec<usize>, Vec<(f32, usize)>) {
    let mut stack = Vec::new();
    for (layer, n) in [4, 3, 2, 1].into_iter().enumerate() {
        for c in 0..n {
            let off = c as f32 - (n as f32 - 1.0) / 2.0;
            let at = base + along * (off * 1.02) + Vec3::Y * (0.5 + layer as f32 * 1.0);
            stack.push(thing(g, "crate", at));
        }
    }
    let end = base + along * 2.03;
    let mut set = Vec::new();
    for gap in [1.5, 2.5, 4.0, 6.0] {
        // (a crate this far beyond the stack's end, its near side `gap` from the end crate's)
        let at = end + along * (gap + 0.5) + Vec3::Y * 0.5;
        set.push((gap, thing(g, "crate", at)));
    }
    (stack, set)
}

fn run_stack(g: &mut Game, stack: &[usize], set: &[(f32, usize)], limit: f32, name: &str) {
    let keys: Vec<Key> = stack.iter().map(|&o| Key::Obj(o)).collect();
    let (mut t, mut most, mut most_at) = (0.0f32, 0.0f32, 0.0f32);
    let mut caught: Vec<Option<f32>> = vec![None; stack.len()];
    let mut set_caught: Vec<Option<f32>> = vec![None; set.len()];
    let mut all_out = None;
    let mut cost = Vec::new();
    while t < limit {
        let c0 = crate::smart::cpu_ns();
        g.step();
        cost.push(crate::smart::cpu_ns().saturating_sub(c0));
        t += DT;
        g.events.clear();
        if g.tick % fire::EVERY != 0 {
            continue;
        }
        let heat: f32 = g
            .fire
            .entries
            .iter()
            .filter(|e| !matches!(e.key, Key::Barrel(_)))
            .map(|e| e.heat)
            .sum();
        if heat > most {
            most = heat;
            most_at = t;
            if std::env::var("FIRE_TRACE").is_ok() {
                let mut top: Vec<String> = g
                    .fire
                    .entries
                    .iter()
                    .filter(|e| e.heat > 1.0 && !matches!(e.key, Key::Barrel(_)))
                    .map(|e| {
                        format!(
                            "{:?} {:.0} kW area {:.2} open {:.2} lit {:.2} q {:.1}",
                            e.key, e.heat, e.area, e.exposed, e.lit, e.q
                        )
                    })
                    .collect();
                top.truncate(16);
                println!("FIRE_TRACE {t:.0} s: {}", top.join(" | "));
            }
        }
        for (i, k) in keys.iter().enumerate() {
            if caught[i].is_none() && entry(g, *k).is_some_and(|e| e.burning() || e.out) {
                caught[i] = Some(t);
            }
        }
        for (i, (_, o)) in set.iter().enumerate() {
            if set_caught[i].is_none()
                && entry(g, Key::Obj(*o)).is_some_and(|e| e.burning() || e.out)
            {
                set_caught[i] = Some(t);
            }
        }
        let alight = g
            .fire
            .entries
            .iter()
            .any(|e| e.burning() && !matches!(e.key, Key::Barrel(_)));
        if !alight && t > 10.0 {
            all_out = Some(t);
            break;
        }
    }
    let n_caught = caught.iter().filter(|c| c.is_some()).count();
    let last = caught.iter().flatten().fold(0.0f32, |a, &b| a.max(b));
    cost.sort_unstable();
    let pct = |p: f64| cost[((cost.len() as f64 * p) as usize).min(cost.len() - 1)] as f64 / 1e6;
    println!(
        "FIRE {name}: {n_caught} of {} crates caught, the last {last:.0} s on; {most:.0} kW at most at {most_at:.0} s; crates beyond its end: {}; all out after {}; the step {:.2} ms median, {:.2} ms 99th centile; the fire's rounds {:.0} µs mean, {:.0} µs most",
        stack.len(),
        set.iter()
            .zip(&set_caught)
            .map(|((gap, _), c)| format!(
                "{gap} m {}",
                c.map_or("never".into(), |t| format!("at {t:.0} s"))
            ))
            .collect::<Vec<_>>()
            .join(", "),
        all_out.map_or(format!("more than {limit:.0} s"), |t| format!("{t:.0} s")),
        pct(0.5),
        pct(0.99),
        g.fire.cost.1 / g.fire.cost.2.max(1) as f64,
        g.fire.cost.0
    );
    assert_eq!(n_caught, stack.len(), "the whole stack caught");
    assert!(set_caught[3].is_none(), "the fire jumped 6 m");
    assert!(all_out.is_some(), "the fire went out within {limit} s");
}

/// The crate stack on the far floor.
#[test]
fn a_crate_stack_spreads_and_burns_out() {
    let mut g = floor(0);
    let (stack, set) = stack_scene(&mut g, AT, Vec3::X);
    steps(&mut g, 60);
    assert!(g.ignite(Key::Obj(stack[0]), None));
    run_stack(
        &mut g,
        &stack,
        &set,
        1800.0,
        "a crate stack on the far floor",
    );
}

/// The crate stack in the darker of the spiders' alleys (its walls on either side).
#[test]
fn a_crate_stack_in_an_alley_spreads_and_burns_out() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    crate::tests::smart::clear(&mut g);
    g.step();
    let alley = g.city.alleys.first().cloned().expect("an alley");
    let mid = alley.middle();
    let along = (alley.ends[1] - alley.ends[0])
        .with_y(0.0)
        .normalize_or(Vec3::Z);
    let base = mid.with_y(g.floor_at(mid.x, mid.z, 2.0)) - along * 5.0;
    let (stack, set) = stack_scene(&mut g, base, along);
    steps(&mut g, 60);
    assert!(g.ignite(Key::Obj(stack[0]), None));
    println!(
        "FIRE the alley at ({:.1}, {:.1}), {:.1} m long",
        mid.x,
        mid.z,
        alley.ends[0].distance(alley.ends[1])
    );
    run_stack(&mut g, &stack, &set, 1800.0, "a crate stack in an alley");
}

/// A shop's goods: the lowest box on a shop's shelf lit, the town's boxes that burn near it (the
/// goods, the counter, the clutter) and how far and long the fire goes; the shop's walls never
/// burn.
#[test]
fn a_fire_in_a_shop_goes_so_far() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    crate::tests::smart::clear(&mut g);
    g.step();
    // the shop with the most goods' boxes within 5 m of one
    let boxes: Vec<[f32; 6]> = g
        .city
        .parts
        .iter()
        .filter_map(|p| match p {
            city::Part::Box { b, s, .. } if s == "crate" => Some(*b),
            _ => None,
        })
        .collect();
    let mid = |b: &[f32; 6]| {
        Vec3::new(
            (b[0] + b[3]) / 2.0,
            (b[1] + b[4]) / 2.0,
            (b[2] + b[5]) / 2.0,
        )
    };
    let first = boxes
        .iter()
        .max_by_key(|b| {
            boxes
                .iter()
                .filter(|c| mid(c).distance(mid(b)) < 5.0)
                .count()
        })
        .copied()
        .expect("a shop's goods");
    // (its lowest neighbour on the same shelf)
    let start = boxes
        .iter()
        .filter(|c| mid(c).with_y(0.0).distance(mid(&first).with_y(0.0)) < 3.0)
        .min_by(|a, b| a[1].total_cmp(&b[1]))
        .copied()
        .unwrap_or(first);
    let at = mid(&start);
    let near = boxes.iter().filter(|c| mid(c).distance(at) < 5.0).count();
    let key = Key::Static(start.map(|x| (x * 1000.0).round() as i32));
    assert!(g.ignite(key, None), "a shop's box caught");
    let (mut t, mut most) = (0.0f32, 0.0f32);
    let mut out_at = None;
    while t < 2400.0 {
        g.step();
        g.events.clear();
        t += DT;
        if g.tick % 60 != 0 {
            continue;
        }
        let heat: f32 = g
            .fire
            .entries
            .iter()
            .filter(|e| matches!(e.key, Key::Static(_)))
            .map(|e| e.heat)
            .sum();
        most = most.max(heat);
        if !g
            .fire
            .entries
            .iter()
            .any(|e| e.burning() && matches!(e.key, Key::Static(_)))
        {
            out_at = Some(t);
            break;
        }
    }
    let burnt: Vec<&fire::Entry> = g
        .fire
        .entries
        .iter()
        .filter(|e| matches!(e.key, Key::Static(_)) && (e.out || e.burnt() > 0.0))
        .collect();
    let far = burnt
        .iter()
        .map(|e| e.at.distance(at))
        .fold(0.0f32, f32::max);
    println!(
        "FIRE a shop: the lowest box of goods lit at ({:.1}, {:.1}, {:.1}) with {near} boxes of goods within 5 m; {} of the town's boxes caught, the furthest {far:.1} m from it; {most:.0} kW at most; out after {}",
        at.x,
        at.y,
        at.z,
        burnt.len(),
        out_at.map_or("more than 2400 s".into(), |t| format!("{t:.0} s"))
    );
    assert!(!burnt.is_empty() && out_at.is_some());
    assert!(far < fire::REACH_MOST);
}

/// A zombie set alight walking at a player: it keeps coming while it burns, dies when its dose is
/// reached, and its body burns on.
#[test]
fn a_burning_zombie_keeps_coming_then_dies() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 30.0));
    g.smart_tune.telepathy = true;
    g.spawn_zombie_of(0, AT + Vec3::new(0.0, 0.05, 0.0), std::f32::consts::PI)
        .expect("a zombie");
    let z = g.zombies.len() - 1;
    steps(&mut g, 120);
    let first = g.zombies[z].body.parts[0];
    let p0 = g.body_at(first);
    g.fire_bodies();
    assert!(g.ignite(Key::Flesh(first), None));
    let (mut t, mut died) = (0.0f32, None);
    let mut walked = 0.0;
    let mut last = p0;
    while t < 240.0 {
        g.step();
        g.events.clear();
        t += DT;
        let p = g.body_at(first);
        if died.is_none() {
            walked += p.with_y(0.0).distance(last.with_y(0.0));
        }
        last = p;
        // (kept from reaching the player: it is the walk that is measured, not the bite)
        if p.z > AT.z + 24.0 {
            stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, p.z - AT.z + 6.0));
        }
        if died.is_none() && g.zombies.get(z).is_some_and(|z| z.brain.is_none()) {
            died = Some(t);
        }
        if died.is_some_and(|d| t > d + 10.0) {
            break;
        }
    }
    let e = entry(&g, Key::Flesh(first)).expect("the zombie an entry");
    println!(
        "FIRE a burning zombie: walked {walked:.1} m while it burned, died after {}, a dose of {:.0}, {:.0} kW from it, still alight {}, char level {}",
        died.map_or("never".into(), |d| format!("{d:.1} s")),
        e.dose,
        e.heat,
        e.burning(),
        e.char_level()
    );
    assert!(died.is_some(), "the zombie died of its burns");
    assert!(walked > 5.0, "the zombie kept coming");
    assert!(e.burning(), "its body burns on");
}

/// A spider set alight flees from the fire, then dies.
#[test]
fn a_burning_spider_flees_then_dies() {
    let mut g = floor(0);
    g.make_n_spiders(1);
    let i = g.spiders.len() - 1;
    g.place_spider(i, AT + Vec3::new(0.0, 0.0, 0.0), 0.0, true);
    g.spiders[i].told = Some((Vec3::Z, 0.0));
    steps(&mut g, 120);
    // a fire beside it to flee from: a crate alight 3 m to its west
    let o = thing(&mut g, "crate", AT + Vec3::new(-3.0, 0.5, 0.0));
    steps(&mut g, 10);
    assert!(g.ignite(Key::Obj(o), None));
    let p0 = g.spiders[i].spider.torso_state(&g.world).0;
    g.fire_bodies();
    assert!(g.ignite(Key::Spider(i), None));
    let (mut t, mut died) = (0.0f32, None);
    let mut far = 0.0f32;
    while t < 120.0 {
        g.step();
        g.events.clear();
        t += DT;
        let p = g.spiders[i].spider.torso_state(&g.world).0;
        if died.is_none() {
            far = far.max(p.with_y(0.0).distance(p0.with_y(0.0)));
        }
        if died.is_none() && g.spiders[i].dead.is_some() {
            died = Some(t);
            break;
        }
    }
    let p = g.spiders[i].spider.torso_state(&g.world).0;
    println!(
        "FIRE a burning spider: fled {far:.1} m ({:.1} m further from the crate than it stood), died after {}",
        (p.x - (AT.x - 3.0)) - (p0.x - (AT.x - 3.0)),
        died.map_or("never".into(), |d| format!("{d:.1} s"))
    );
    assert!(died.is_some(), "the spider died of its burns");
    assert!(far > 3.0, "the spider fled");
}

/// A player alight dies of the burns after a few seconds; another who crouches and stands still
/// (stop, drop and roll) puts it out and lives.
#[test]
fn a_burning_player_dies_unless_they_roll() {
    let mut g = floor(2);
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 0.0));
    stand_at(&mut g, 1, AT + Vec3::new(20.0, 0.05, 0.0));
    let (a, b) = (g.players[0].id, g.players[1].id);
    assert!(g.ignite(Key::Player(a), None));
    assert!(g.ignite(Key::Player(b), None));
    g.players[1].input.roll = true;
    let (mut t, mut dead_a, mut out_b) = (0.0f32, None, None);
    while t < 30.0 {
        g.step();
        g.events.clear();
        t += DT;
        if dead_a.is_none() && matches!(g.players[0].mode, Mode::Dead { .. }) {
            dead_a = Some(t);
        }
        if out_b.is_none() && entry(&g, Key::Player(b)).is_some_and(|e| !e.burning()) {
            out_b = Some(t);
        }
    }
    let alive_b = !matches!(g.players[1].mode, Mode::Dead { .. });
    let dose_b = entry(&g, Key::Player(b)).map_or(0.0, |e| e.dose);
    println!(
        "FIRE a burning player: died after {}; one who crouched still put it out after {} (a dose of {dose_b:.0} of {:.0}) and lives: {alive_b}",
        dead_a.map_or("never".into(), |d| format!("{d:.1} s")),
        out_b.map_or("never".into(), |d| format!("{d:.1} s")),
        fire::PLAYER_DOSE
    );
    assert!(dead_a.is_some_and(|d| d < 15.0), "a few seconds");
    assert!(out_b.is_some() && alive_b);
}

/// A sedan blown up (D-30): its petrol spills into a pool alight under it, its tyres and inside
/// catch, it burns out and its panels' welds hold less; how wide the pool, how hot, how long.
#[test]
fn a_blown_up_car_spills_burning_petrol_and_burns_out() {
    let mut g = floor(0);
    let file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).expect("a sedan");
    let slot = g.vehs.len();
    let slot = g
        .spawn_vehicle("sedan", file, (slot + 1) as u32, AT, 0.0, false, None)
        .expect("made");
    steps(&mut g, 60);
    let breaks0: f32 = g.vehs[slot].built.panels.iter().map(|p| p.breaks).sum();
    g.blow_up_vehicle(slot, None);
    let (mut t, mut pool_r, mut most, mut inside_at, mut tyre_at) =
        (0.0f32, 0.0f32, 0.0f32, None, None);
    let mut pool_out = None;
    while t < 1200.0 {
        g.step();
        g.events.clear();
        t += DT;
        if g.tick % fire::EVERY != 0 {
            continue;
        }
        let heat: f32 = g
            .fire
            .entries
            .iter()
            .filter(|e| !matches!(e.key, Key::Barrel(_)))
            .map(|e| e.heat)
            .sum();
        most = most.max(heat);
        for e in &g.fire.entries {
            if let Key::Pool(_) = e.key {
                pool_r = pool_r.max(e.r);
                if pool_out.is_none() && e.out {
                    pool_out = Some(t);
                }
            }
        }
        if inside_at.is_none()
            && entry(&g, Key::Veh(slot, VehPart::Inside)).is_some_and(|e| e.burning())
        {
            inside_at = Some(t);
        }
        if tyre_at.is_none()
            && (0..4)
                .any(|i| entry(&g, Key::Veh(slot, VehPart::Tyre(i))).is_some_and(|e| e.burning()))
        {
            tyre_at = Some(t);
        }
        if entry(&g, Key::Veh(slot, VehPart::Inside)).is_some_and(|e| e.out) {
            break;
        }
    }
    let inside = entry(&g, Key::Veh(slot, VehPart::Inside)).cloned();
    let breaks1: f32 = g.vehs[slot].built.panels.iter().map(|p| p.breaks).sum();
    println!(
        "FIRE a blown-up sedan: its petrol a pool {:.2} m across, out after {}; its inside alight after {}, a tyre after {}; {most:.0} kW at most; its inside out after {t:.0} s ({}); its panels' welds {:.0} N then {:.0} N",
        pool_r * 2.0,
        pool_out.map_or("-".into(), |t| format!("{t:.0} s")),
        inside_at.map_or("never".into(), |t| format!("{t:.0} s")),
        tyre_at.map_or("never".into(), |t| format!("{t:.0} s")),
        inside.as_ref().map_or("none".into(), |e| format!(
            "{:.0} of {:.0} kg left",
            e.mass, e.mass0
        )),
        breaks0,
        breaks1
    );
    assert!(pool_r > 0.5, "a pool spread");
    assert!(inside_at.is_some(), "its inside caught");
    assert!(inside.is_some_and(|e| e.out), "its inside burnt out");
    assert!(breaks1 < breaks0);
}

/// What the spell does to what (fire2, the owner: "fire spells should work on almost everything,
/// eventually even walls but let's wait on that"): a steel drum heats, the ground refuses, a sofa
/// catches, a player in the way catches.
#[test]
fn the_fire_spell_lights_only_what_burns() {
    let mut g = floor(2);
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 8.0));
    stand_at(&mut g, 1, AT + Vec3::new(30.0, 0.05, 8.0));
    let drum = thing(&mut g, "drum", AT + Vec3::new(0.0, 0.45, 0.0));
    let sofa = thing(&mut g, "sofa", AT + Vec3::new(3.0, 0.0, 0.0));
    steps(&mut g, 30);
    let metal = cast_fire_at(&mut g, 0, AT + Vec3::new(0.0, 0.45, 0.0));
    let ground = cast_fire_at(&mut g, 0, AT + Vec3::new(-3.0, 0.0, 3.0));
    let lit = cast_fire_at(&mut g, 0, AT + Vec3::new(3.0, 0.3, 0.1));
    // another player between
    stand_at(&mut g, 1, AT + Vec3::new(0.0, 0.05, 4.0));
    let player = cast_fire_at(&mut g, 0, AT + Vec3::new(0.0, 0.45, 0.0));
    let other = g.players[1].id;
    let drum_t = entry(&g, Key::Obj(drum)).map_or(f32::NAN, |e| e.temp);
    println!(
        "FIRE the spell: a steel drum {metal:?} (heated to {drum_t:.0} °C), the ground {ground:?}, a sofa {lit:?} (alight {}), a player in the way {player:?} (alight {})",
        entry(&g, Key::Obj(sofa)).is_some_and(|e| e.burning()),
        entry(&g, Key::Player(other)).is_some_and(|e| e.burning())
    );
    assert_eq!(metal, None);
    assert!(drum_t > fire::AMBIENT + 30.0, "the drum heated");
    assert_eq!(ground.as_deref(), Some("that does not burn"));
    assert_eq!(lit, None);
    assert!(entry(&g, Key::Obj(sofa)).is_some_and(|e| e.burning()));
    assert_eq!(player, None);
    assert!(entry(&g, Key::Player(other)).is_some_and(|e| e.burning()));
    assert!(entry(&g, Key::Obj(drum)).is_none_or(|e| !e.burning()));
}

/// The town left alone two minutes: nothing catches but the barrels, which were alight already.
#[test]
fn a_town_left_alone_never_catches() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    steps(&mut g, 120 * 60);
    let alight: Vec<String> = g
        .fire
        .entries
        .iter()
        .filter(|e| e.burning() && !matches!(e.key, Key::Barrel(_)))
        .map(|e| format!("{:?} at {:.1?}", e.key, e.at))
        .collect();
    let barrels = g.barrels.iter().filter(|b| b.burning).count();
    println!(
        "FIRE the town alone two minutes: {} entries ({} barrels alight), nothing else alight: {:?}; the fire's rounds {:.0} µs mean, {:.0} µs most (its parts' most: {:.0?}, the look's {:.0?})",
        g.fire.entries.len(),
        barrels,
        alight,
        g.fire.cost.1 / g.fire.cost.2.max(1) as f64,
        g.fire.cost.0,
        g.fire.phases,
        g.fire.look_phases
    );
    assert!(alight.is_empty());
}

/// What a big fire costs: in the town with a player joined, the step's CPU time and the bytes the
/// player is sent (snapshots and messages) a second, with no fire set and then with the crate stack
/// in the alley alight at its most; and a page joining in the middle of it is told it all.
#[test]
fn fire_cost_measured() {
    let measure = |fire_on: bool| -> (f64, f64, f64, f64, usize, f64, usize) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        g.join(tx);
        crate::tests::smart::clear(&mut g);
        g.step();
        let alley = g.city.alleys.first().cloned().expect("an alley");
        let mid = alley.middle();
        let along = (alley.ends[1] - alley.ends[0])
            .with_y(0.0)
            .normalize_or(Vec3::Z);
        let base = mid.with_y(g.floor_at(mid.x, mid.z, 2.0)) - along * 5.0;
        let (stack, _) = stack_scene(&mut g, base, along);
        stand_at(&mut g, 0, base - along * 12.0 + Vec3::Y * 0.05);
        if fire_on {
            // (four times fire's pace to reach its most sooner; measured at it)
            g.settings.set_for_test(settings::K::FirePace, 4.0);
            for &o in &stack[..4] {
                g.ignite(Key::Obj(o), None);
            }
            // to the fire's most
            steps(&mut g, 150 * 60 / 4);
        } else {
            // (as long as the other waits, so both measure the town at the same minute)
            steps(&mut g, 150 * 60 / 4);
        }
        while rx.try_recv().is_ok() {}
        let ticks = 1200u64;
        let (mut cpu, mut bytes, mut snaps) = (0u64, 0usize, 0usize);
        let mut parts: std::collections::BTreeMap<String, usize> = Default::default();
        let burn0 = g.fire.bytes;
        for _ in 0..ticks {
            let c0 = crate::smart::cpu_ns();
            g.step();
            cpu += crate::smart::cpu_ns().saturating_sub(c0);
            g.send_out();
            while let Ok(m) = rx.try_recv() {
                match m {
                    Out::Text(t) => {
                        bytes += t.len();
                        // (what the messages carried, by part, for the measure's note)
                        if let Ok(m) = serde_json::from_str::<Value>(&t) {
                            let kind = m["t"].as_str().unwrap_or("?").to_string();
                            if let Some(evs) = m["ev"].as_array() {
                                for e in evs {
                                    let k = format!("ev:{}", e["k"].as_str().unwrap_or("?"));
                                    *parts.entry(k).or_insert(0) += e.to_string().len();
                                }
                            }
                            for f in ["vehicles", "add", "remove"] {
                                if !m[f].is_null() {
                                    *parts.entry(format!("{kind}:{f}")).or_insert(0) +=
                                        m[f].to_string().len();
                                }
                            }
                            *parts.entry(kind).or_insert(0) += t.len();
                        }
                    }
                    Out::Bin(b) => {
                        bytes += b.len();
                        snaps += b.len();
                    }
                    _ => {}
                }
            }
        }
        let burning = g.fire.burning();
        let fire_bytes = (g.fire.bytes - burn0) as usize;
        let mut top: Vec<(String, usize)> = parts.into_iter().collect();
        top.sort_by(|a, b| b.1.cmp(&a.1));
        top.truncate(10);
        println!(
            "FIRE cost's messages {}: {}",
            if fire_on {
                "with the fire"
            } else {
                "with none"
            },
            top.iter()
                .map(|(k, b)| format!("{k} {:.2} kB/s", *b as f64 / (ticks as f64 / 60.0) / 1000.0))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let welcome = g.welcome(g.players[0].id);
        let fires = serde_json::from_str::<Value>(&welcome)
            .ok()
            .map(|w| w["fires"]["f"].as_array().map_or(0, |a| a.len()))
            .unwrap_or(0);
        if fire_on {
            assert!(fires > 0, "the welcome carries the flames");
        }
        let secs = ticks as f64 / 60.0;
        (
            cpu as f64 / ticks as f64 / 1e6,
            bytes as f64 / secs / 1000.0,
            fire_bytes as f64 / secs / 1000.0,
            g.fire.cost.1 / g.fire.cost.2.max(1) as f64,
            burning,
            snaps as f64 / secs / 1000.0,
            fires,
        )
    };
    let none = measure(false);
    let big = measure(true);
    println!(
        "FIRE cost: no fire set: the step {:.2} ms, {:.1} kB/s to the player ({:.1} of it snapshots), the fire's rounds {:.0} µs; the crate stack alight ({} entries burning): the step {:.2} ms, {:.1} kB/s to the player ({:.1} of it snapshots, {:.2} the burn messages), the fire's rounds {:.0} µs; a page joining then is told {} fires",
        none.0, none.1, none.5, none.3, big.4, big.0, big.1, big.5, big.2, big.3, big.6
    );
}

/// A car of `model`, parked (off, its hand brake on) on the far floor facing +z, struck by
/// `striker` going `kmh` along `way` (into its tail: +z, from behind; into its nose: -z; into its
/// left side: -x) from a few metres off, or set going itself into a wall nose first (`striker`
/// "wall"); nobody in either. The struck car's change of velocity within a quarter second (km/h,
/// the crash fire's measure), and whether its engine bay caught, its tank tore or it blew up.
fn crash(model: &str, striker: &str, kmh: f32, way: Vec3) -> (f32, bool, bool, bool) {
    let mut g = floor(0);
    let load = |m: &str| vehicle::load(&repo_root().join(vehicle::model_path(m))).expect("a file");
    let slot = g.vehs.len();
    let car = g
        .spawn_vehicle(
            &*Box::leak(model.to_string().into_boxed_str()),
            load(model),
            (slot + 1) as u32,
            AT,
            0.0,
            false,
            None,
        )
        .expect("made");
    // (its hand brake let off and nothing at its pedals: it rolls at the speed it is set going)
    let set_going = |g: &mut Game, s: usize, v: Vec3| {
        let veh = &mut g.vehs[s];
        veh.built.set_input(&mut g.world, DriverInput::default());
        let veh = &g.vehs[s];
        let bodies: Vec<BodyId> = std::iter::once(veh.built.chassis)
            .chain(veh.built.panels.iter().map(|p| p.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = g.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity(v.into());
            }
        }
    };
    if striker == "wall" {
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(6.0, 1.5, 0.5)).unwrap(),
                &BodySettings::new_static().position(RVec3::new(AT.x, 1.5, AT.z + 12.0)),
            )
            .unwrap();
        steps(&mut g, 30);
        set_going(&mut g, car, Vec3::Z * kmh / 3.6);
    } else {
        // (the striker 7 m back along its way, square to it, nose first)
        let from = AT - way * 7.0;
        let slot = g.vehs.len();
        let s = g
            .spawn_vehicle(
                &*Box::leak(striker.to_string().into_boxed_str()),
                load(striker),
                (slot + 1) as u32,
                from,
                way.x.atan2(way.z),
                false,
                None,
            )
            .expect("made");
        steps(&mut g, 30);
        set_going(&mut g, s, way * kmh / 3.6);
    }
    let mut vels: std::collections::VecDeque<Vec3> = Default::default();
    let mut delta = 0.0f32;
    // (the mover's speed the tick before the blow: what it met it at)
    let mover = if striker == "wall" {
        car
    } else {
        g.vehs.len() - 1
    };
    let mut met = None;
    let mut last_speed = 0.0f32;
    let mut last_v = Vec3::ZERO;
    for _ in 0..150 {
        g.step();
        g.events.clear();
        let v = g
            .world
            .body(g.vehs[car].built.chassis)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        let ms = g
            .world
            .body(g.vehs[mover].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        let blow = if striker == "wall" {
            (ms - last_speed).abs()
        } else {
            (v - last_v).length()
        };
        if met.is_none() && blow > 0.6 {
            met = Some(last_speed * 3.6);
        }
        last_speed = ms;
        last_v = v;
        vels.push_back(v);
        if vels.len() > 15 {
            vels.pop_front();
        }
        delta = delta.max(vels.iter().map(|w| (v - *w).length()).fold(0.0, f32::max) * 3.6);
    }
    let engine = entry(&g, Key::Veh(car, VehPart::Engine)).is_some_and(|e| e.burning() || e.out);
    let tank = entry(&g, Key::Veh(car, VehPart::Tank)).is_some_and(|e| e.spilled);
    println!(
        "FIRE_CRASH {model} by {striker} set at {kmh:.0} km/h met at {:.1} km/h",
        met.unwrap_or(f32::NAN)
    );
    (delta, engine, tank, g.vehs[car].burning)
}

/// Bad crashes start fires (D-188's addition; the owner: "i think bad car crashes should catch
/// fire"): a sedan into a wall nose first at 20 to 100 km/h, a knock never, its engine bay from the
/// world's `crash_fire` (60 km/h of change within a quarter second).
#[test]
fn bad_crashes_catch_fire() {
    let mut rows = Vec::new();
    for kmh in [20.0f32, 40.0, 60.0, 80.0, 100.0] {
        let (delta, engine, tank, blown) = crash("sedan", "wall", kmh, Vec3::Z);
        println!(
            "FIRE a sedan nose first into a wall at {kmh:.0} km/h ({:.0} mph): a change of {delta:.1} km/h in a quarter second; engine bay alight {engine}, tank torn {tank}, blown up {blown}",
            kmh / 1.609_344
        );
        rows.push((kmh, delta, engine, tank));
    }
    for &(kmh, delta, engine, tank) in &rows {
        if delta < crate::fire::CRASH_FIRE - 1.0 && kmh < 100.0 {
            assert!(!engine && !tank, "a knock at {kmh} km/h started a fire");
        }
        if delta >= crate::fire::CRASH_FIRE + 1.0 {
            assert!(
                engine,
                "a crash at {kmh} km/h ({delta} km/h of change) did not burn"
            );
        }
    }
    let (_, e20, t20, _) = crash("sedan", "wall", 20.0, Vec3::Z);
    assert!(!e20 && !t20, "a 20 km/h knock started a fire");
}

/// The hatchback's tank behind its rear axle (D-188's addition; the owner: "let's have the
/// hatchback car ready to explode in flames if hit from behind at moderate speed"): each car
/// parked and struck from behind by a sedan, the speed from which its tank tears (the hatchback's
/// when its bumper reaches the tank, every other car's when the crash's change passes the world's
/// `crash_fire`); and the hatchback struck at the front and at its side at the speed its tank tore
/// from behind, which do not.
#[test]
fn the_hatchback_burns_when_rear_ended() {
    let speeds = [
        20.0f32, 30.0, 40.0, 45.0, 50.0, 55.0, 60.0, 80.0, 100.0, 120.0,
    ];
    let mut first_hatch = None;
    for model in ["hatch", "sedan", "mini", "saloon", "wagon"] {
        let mut tore = None;
        for &kmh in &speeds {
            let (delta, _, tank, blown) = crash(model, "sedan", kmh, Vec3::Z);
            if tank || blown {
                tore = Some((kmh, delta, blown));
                break;
            }
        }
        println!(
            "FIRE a parked {model} rear-ended by a sedan: its tank tears from {}",
            tore.map_or("none up to 120 km/h".into(), |(k, d, b)| format!(
                "{k:.0} km/h ({:.0} mph; a change of {d:.1} km/h{})",
                k / 1.609_344,
                if b { ", blown up" } else { "" }
            ))
        );
        if model == "hatch" {
            first_hatch = tore.map(|t| t.0);
        }
    }
    let at = first_hatch.expect("the hatchback's tank tore from behind");
    assert!(at <= 60.0, "the hatchback's tank held to {at} km/h");
    let (df, _, front, _) = crash("hatch", "sedan", at, -Vec3::Z);
    let (ds, _, side, _) = crash("hatch", "sedan", at, -Vec3::X);
    println!(
        "FIRE the hatchback struck at {at:.0} km/h at its nose (a change of {df:.1} km/h): tank torn {front}; at its side ({ds:.1} km/h): tank torn {side}"
    );
    assert!(!front && !side);
    let (_, _, light, _) = crash("hatch", "sedan", 20.0, Vec3::Z);
    assert!(
        !light,
        "a 20 km/h knock from behind tore the hatchback's tank"
    );
}

/// fire2: the hatchback parked and a sedan rolling free into its tail at 50 km/h (31 mph), as the
/// rear-end film: its tank tears and runs out as it rolls on. The owner, on the first film: "the
/// fire starts but then the cars leave the fire and then fire jumps back to the cars. odd." Every
/// pool must stay where its petrol landed; the car catches from them only by being near.
#[test]
fn a_leaking_tank_leaves_its_petrol_where_it_ran_out() {
    let mut g = floor(0);
    let load = |m: &str| vehicle::load(&repo_root().join(vehicle::model_path(m))).expect("a file");
    let hatch = g.vehs.len();
    let hatch = g
        .spawn_vehicle(
            "hatch",
            load("hatch"),
            (hatch + 1) as u32,
            AT,
            0.0,
            false,
            None,
        )
        .expect("made");
    let s = g.vehs.len();
    // (the striker without its cabin cage, D-202: what is asked is where a torn tank's petrol
    // lies, not how a caged sedan strikes. Caged, its nose the same, the hatchback's rear bumper
    // tore off at 51.4 kN before it was pushed in to the tank, which a plain sedan's pushes 0.32 m
    // in, at 40.0 kN, and tears; the two the same to the millimetre until they met, softcar2-on)
    let mut striker = load("sedan");
    striker.cage = None;
    let sedan = g
        .spawn_vehicle(
            "sedan",
            striker,
            (s + 1) as u32,
            AT - Vec3::Z * 14.0,
            0.0,
            false,
            None,
        )
        .expect("made");
    steps(&mut g, 30);
    {
        let veh = &mut g.vehs[sedan];
        veh.built.set_input(&mut g.world, DriverInput::default());
        let veh = &g.vehs[sedan];
        let bodies: Vec<BodyId> = std::iter::once(veh.built.chassis)
            .chain(veh.built.panels.iter().map(|p| p.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = g.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity((Vec3::Z * 50.0 / 3.6).into());
            }
        }
    }
    let mut first_at: std::collections::BTreeMap<u32, Vec3> = Default::default();
    let mut lit: std::collections::BTreeSet<u32> = Default::default();
    let mut moved = 0.0f32;
    let mut caught: Vec<(String, f32, f32)> = Vec::new();
    let mut tore = None;
    let (mut t, mut most_pools) = (0.0f32, 0usize);
    while t < 90.0 {
        g.step();
        g.events.clear();
        t += DT;
        // (`FIRE_TANK_TRACE=1`: the two cars' noses, tails and speeds each tick of the first 1.5 s)
        if std::env::var_os("FIRE_TANK_TRACE").is_some() && t < 1.5 {
            let at = |s: usize| {
                let b = g.world.body(g.vehs[s].built.chassis).ok();
                (
                    g.body_at(g.vehs[s].built.chassis).z,
                    b.map_or(0.0, |b| Vec3::from(b.linear_velocity()).z),
                )
            };
            let (sz, sv) = at(sedan);
            let (hz, hv) = at(hatch);
            println!(
                "TANKTRACE tick {} sedan z {sz:.3} at {sv:.3} m/s, hatch z {hz:.3} at {hv:.3} m/s, apart {:.3}",
                g.tick,
                hz - sz
            );
        }
        if g.tick % fire::EVERY != 0 {
            continue;
        }
        if tore.is_none() && entry(&g, Key::Veh(hatch, VehPart::Tank)).is_some_and(|e| e.spilled) {
            tore = Some((t, g.body_at(g.vehs[hatch].built.chassis)));
        }
        let pools: Vec<(u32, Vec3, bool)> = g
            .fire
            .entries
            .iter()
            .filter_map(|e| match e.key {
                Key::Pool(n) => Some((n, e.at, e.burning())),
                _ => None,
            })
            .collect();
        most_pools = most_pools.max(pools.len());
        for &(n, at, b) in &pools {
            if b {
                lit.insert(n);
            }
            let a0 = *first_at.entry(n).or_insert(at);
            moved = moved.max(a0.distance(at));
        }
        for e in &g.fire.entries {
            if let Key::Veh(slot, part) = e.key {
                let name = format!("{} {part:?}", g.vehs[slot].model);
                if e.burning() && !caught.iter().any(|c| c.0 == name) {
                    let near = pools
                        .iter()
                        .filter(|p| p.2)
                        .map(|p| p.1.with_y(0.0).distance(e.at.with_y(0.0)))
                        .fold(f32::MAX, f32::min);
                    caught.push((name, t, near));
                }
            }
        }
    }
    let stop = g.body_at(g.vehs[hatch].built.chassis);
    let (tt, tat) = tore.expect("the hatchback's tank tore");
    let spread: Vec<String> = first_at
        .values()
        .map(|p| format!("({:.1}, {:.1})", p.x, p.z))
        .collect();
    println!(
        "FIRE a leaking tank: torn at {tt:.1} s at z {:.1}, the hatchback stopped at z {:.1} ({:.1} m on); {} pools (at most {most_pools} at once, {} of them alight) at {}; the most any pool moved {moved:.3} m; caught: {}",
        tat.z,
        stop.z,
        stop.z - tat.z,
        first_at.len(),
        lit.len(),
        spread.join(", "),
        caught
            .iter()
            .map(|(n, t, d)| if *d < f32::MAX {
                format!("{n} at {t:.1} s ({d:.1} m from a burning pool)")
            } else {
                format!("{n} at {t:.1} s (no pool burning)")
            })
            .collect::<Vec<_>>()
            .join("; ")
    );
    // (no most pools: the owner, 2026-11-22, "no max of petrol puddles", D-204's addition; it was
    // 12 at most)
    assert!(moved < 1e-4, "a pool moved {moved} m");
}

/// fire3: an electric held at a share of its pedal on a long floor (the owner: "it should be tied
/// to engine heat basically, so only sustained 95% full throttle should make it overheat. it should
/// spark briefly to let you know you are close"): when its motor warns with its burst of sparks and
/// how many sparks there were, when it catches, and then, parked, whether its fire reaches the pack
/// and how long the car burns. At 90% it must never warn or catch; at 95% and 100% it must, the
/// warning first.
#[test]
fn an_electric_held_flat_out_sparks_then_burns() {
    // (`FIRE_EV_MODELS=cab` measures one)
    let models = std::env::var("FIRE_EV_MODELS").unwrap_or("cyber,roadster,cab".into());
    for model in models.split(',') {
        let model: &'static str = Box::leak(model.to_string().into_boxed_str());
        for f in [1.0f32, 0.95, 0.9] {
            let (mut g, slot) = crate::battery::tests::on_a_long_floor_in(model);
            g.players[0].input.f = f;
            let (mut warned, mut caught, mut sparks) = (None, None, 0u32);
            let mut limped = None;
            let mut most = 0.0f32;
            let mut t = 0.0f32;
            while t < 180.0 && caught.is_none() {
                crate::battery::tests::step(&mut g, slot);
                t += DT;
                for e in g.events.drain(..) {
                    if e["k"] == "motor_sparks" {
                        sparks += 1;
                        warned.get_or_insert(t);
                    }
                }
                most = most.max(g.vehs[slot].battery.motor);
                if limped.is_none() && g.vehs[slot].battery.limp {
                    limped = Some(t);
                }
                if entry(&g, Key::Veh(slot, VehPart::Motor)).is_some_and(|e| e.burning()) {
                    caught = Some(t);
                }
            }
            let charge = g.vehs[slot].battery.charge;
            // parked, burning on
            g.players[0].input.f = 0.0;
            let (mut pack_at, mut out_at, mut most_kw) = (None, None, 0.0f32);
            if caught.is_some() {
                let mut t2 = 0.0f32;
                while t2 < 3600.0 {
                    g.step();
                    g.events.clear();
                    t2 += DT;
                    if g.tick % fire::EVERY != 0 {
                        continue;
                    }
                    let kw: f32 = g
                        .fire
                        .entries
                        .iter()
                        .filter(|e| matches!(e.key, Key::Veh(s, _) if s == slot))
                        .map(|e| e.heat)
                        .sum();
                    most_kw = most_kw.max(kw);
                    if pack_at.is_none()
                        && entry(&g, Key::Veh(slot, VehPart::Battery)).is_some_and(|e| e.burning())
                    {
                        pack_at = Some(t2);
                    }
                    let any = g
                        .fire
                        .entries
                        .iter()
                        .any(|e| e.burning() && matches!(e.key, Key::Veh(s, _) if s == slot));
                    if !any {
                        out_at = Some(t2);
                        break;
                    }
                }
            }
            println!(
                "FIRE {model} held at {:.0}% of its pedal: its motor at most {most:.0} °C; warned {} ({sparks} sparks), caught {}, {:.0}% charge left, the battery limping {}; then parked: its pack {}, {:.0} kW at most, all out {}",
                f * 100.0,
                warned.map_or("never".into(), |t| format!("at {t:.1} s")),
                caught.map_or("never".into(), |t| format!("at {t:.1} s")),
                charge * 100.0,
                limped.map_or("never".into(), |t| format!("from {t:.1} s")),
                pack_at.map_or("never caught".into(), |t| format!("caught {t:.0} s on")),
                most_kw,
                out_at.map_or(
                    if caught.is_some() {
                        "after more than an hour".into()
                    } else {
                        "-".into()
                    },
                    |t| format!("after {t:.0} s")
                )
            );
            if f < 0.95 {
                assert!(caught.is_none() && warned.is_none(), "{model} at {f}");
            } else {
                // (held at 95% its battery may limp first and the motor cool: the coordinator's
                // "it's fine if the battery limps first at 95%", fire3)
                let limped_first = limped.is_some_and(|l| caught.is_none_or(|c| l < c));
                assert!(
                    caught.is_some() || (f < 1.0 && limped_first),
                    "{model} never caught at {f}"
                );
                if caught.is_some() {
                    assert!(warned.is_some_and(|w| Some(w) < caught), "no warning first");
                }
                assert!(sparks <= 12, "the warning went on: {sparks} sparks");
            }
        }
    }
}

/// fire2: an electric nose first into a wall (the crash's measure, D-188's addition): from
/// `BATTERY_CRASH` times the world's `crash_fire` its pack is crushed and shorts, sparks and burns.
#[test]
fn a_crushed_battery_sparks_then_burns() {
    for model in ["cyber", "roadster", "cab"] {
        for kmh in [60.0f32, 80.0, 100.0, 120.0] {
            let mut g = floor(0);
            let file =
                vehicle::load(&repo_root().join(vehicle::model_path(model))).expect("a file");
            let slot = g.vehs.len();
            let car = g
                .spawn_vehicle(
                    &*Box::leak(model.to_string().into_boxed_str()),
                    file,
                    (slot + 1) as u32,
                    AT,
                    0.0,
                    false,
                    None,
                )
                .expect("made");
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(6.0, 1.5, 0.5)).unwrap(),
                    &BodySettings::new_static().position(RVec3::new(AT.x, 1.5, AT.z + 14.0)),
                )
                .unwrap();
            steps(&mut g, 30);
            {
                let veh = &mut g.vehs[car];
                veh.built.set_input(&mut g.world, DriverInput::default());
                let veh = &g.vehs[car];
                let bodies: Vec<BodyId> = std::iter::once(veh.built.chassis)
                    .chain(veh.built.panels.iter().map(|p| p.body))
                    .collect();
                for b in bodies {
                    if let Ok(mut b) = g.world.body_mut(b) {
                        b.activate();
                        let _ = b.set_linear_velocity((Vec3::Z * kmh / 3.6).into());
                    }
                }
            }
            let (mut sparks, mut caught) = (None, None);
            let mut t = 0.0f32;
            while t < 60.0 {
                g.step();
                g.events.clear();
                t += DT;
                if sparks.is_none() && g.vehs[car].battery.heat >= crate::battery::SPARKS_AT {
                    sparks = Some(t);
                }
                if caught.is_none()
                    && entry(&g, Key::Veh(car, VehPart::Battery)).is_some_and(|e| e.burning())
                {
                    caught = Some(t);
                    break;
                }
            }
            let crushed = g.vehs[car].battery.fault > 0.0;
            println!(
                "FIRE {model} into a wall at {kmh:.0} km/h ({:.0} mph): pack crushed {crushed}, sparks {}, caught {}",
                kmh / 1.609_344,
                sparks.map_or("never".into(), |t| format!("at {t:.1} s")),
                caught.map_or("never".into(), |t| format!("at {t:.1} s"))
            );
            if kmh <= 60.0 {
                assert!(!crushed, "{model}'s pack crushed at {kmh} km/h");
            }
            if crushed {
                assert!(caught.is_some(), "{model}'s crushed pack never caught");
            }
        }
    }
}

/// fire2: a burning player going faster than 8 m/s through the open air for 2 s goes out (the
/// owner: "maybe if you go past 8m/s for a while, that can put out a fire"): running down a ramp
/// of 20 degrees, against running on the flat (8 m/s, the run's pace, not past it); driving the
/// jeep (open) and the sedan (closed) away at full throttle.
#[test]
fn speed_puts_a_burning_player_out() {
    // running down a ramp, and on the flat
    for ramp in [true, false] {
        let mut g = floor(1);
        let th = 20f32.to_radians();
        let mid = AT + Vec3::new(0.0, 15.0 * th.sin() - 0.5, 0.0);
        let rot = Quat::from_rotation_x(th);
        if ramp {
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(3.0, 0.5, 15.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(v3(mid))
                        .rotation(rot.into())
                        .friction(0.9),
                )
                .unwrap();
        }
        let start = if ramp {
            mid + rot * Vec3::new(0.0, 0.6, -13.5)
        } else {
            AT + Vec3::new(0.0, 0.05, -10.0)
        };
        stand_at(&mut g, 0, start);
        let id = g.players[0].id;
        g.players[0].input.yaw = std::f32::consts::PI;
        g.players[0].input.f = 1.0;
        g.players[0].input.run = true;
        steps(&mut g, 20);
        assert!(g.ignite(Key::Player(id), None));
        let (mut t, mut out, mut dead, mut fastest) = (0.0f32, None, None, 0.0f32);
        let mut last = feet(&g, 0);
        while t < 15.0 {
            g.step();
            g.events.clear();
            t += DT;
            let p = feet(&g, 0);
            if p.is_finite() && last.is_finite() {
                fastest = fastest.max(p.distance(last) / DT);
            }
            last = p;
            if out.is_none() && entry(&g, Key::Player(id)).is_some_and(|e| !e.burning()) {
                out = Some(t);
            }
            if dead.is_none() && matches!(g.players[0].mode, Mode::Dead { .. }) {
                dead = Some(t);
            }
        }
        let dose = entry(&g, Key::Player(id)).map_or(f32::NAN, |e| e.dose);
        println!(
            "FIRE a burning player running {}: fastest {fastest:.2} m/s; out {}, dead {}, a dose of {dose:.0}",
            if ramp {
                "down a 20-degree ramp"
            } else {
                "on the flat"
            },
            out.map_or("never".into(), |t| format!("after {t:.1} s")),
            dead.map_or("no".into(), |t| format!("after {t:.1} s"))
        );
        if ramp {
            assert!(
                out.is_some() && dead.is_none(),
                "the ramp's wind did not save them"
            );
        } else {
            assert!(out.is_none(), "running on the flat put it out");
        }
    }
    // driving off in an open car and a closed one
    for model in ["jeep", "sedan"] {
        let mut g = floor(1);
        let file = vehicle::load(&repo_root().join(vehicle::model_path(model))).expect("a file");
        let slot = g.vehs.len();
        let car = g
            .spawn_vehicle(
                &*Box::leak(model.to_string().into_boxed_str()),
                file,
                (slot + 1) as u32,
                AT,
                0.0,
                false,
                None,
            )
            .expect("made");
        steps(&mut g, 30);
        g.enter_running(0, car).expect("in it");
        steps(&mut g, 30);
        let id = g.players[0].id;
        assert!(g.ignite(Key::Player(id), None));
        g.players[0].input.f = 1.0;
        let (mut t, mut out, mut dead, mut fast_at) = (0.0f32, None, None, None);
        while t < 15.0 {
            g.step();
            g.events.clear();
            t += DT;
            let v = g
                .world
                .body(g.vehs[car].built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
            if fast_at.is_none() && v > fire::OUT_SPEED {
                fast_at = Some(t);
            }
            if out.is_none() && entry(&g, Key::Player(id)).is_some_and(|e| !e.burning()) {
                out = Some(t);
            }
            if dead.is_none() && matches!(g.players[0].mode, Mode::Dead { .. }) {
                dead = Some(t);
            }
        }
        println!(
            "FIRE a burning player driving the {model} off at full throttle: past 8 m/s after {}; out {}, dead {}",
            fast_at.map_or("never".into(), |t| format!("{t:.1} s")),
            out.map_or("never".into(), |t| format!("after {t:.1} s")),
            dead.map_or("no".into(), |t| format!("after {t:.1} s"))
        );
        if model == "jeep" {
            assert!(out.is_some(), "the open jeep's wind did not put it out");
        } else {
            assert!(out.is_none(), "the closed sedan's wind put it out");
        }
    }
}

/// fire2: the town's burnt-out cars (the owner: "there was a static/fixed burning car in the old
/// city, let's replace that with a real crashed car on fire, or remove it entirely") are charred
/// wrecks with no baked fire light on them.
#[test]
fn the_burnt_out_cars_are_cold() {
    let g = Game::new(1987, &repo_root()).expect("a game");
    let wrecks: Vec<Vec3> = g
        .city
        .parts
        .iter()
        .filter_map(|p| match p {
            city::Part::Rbox { c, s, .. } if s == "char" => Some(Vec3::from(*c)),
            _ => None,
        })
        .collect();
    let lit = g
        .city
        .lights
        .iter()
        .filter(|l| l.ch == city::FIRE_B || l.ch == city::FIRE_A)
        .filter(|l| {
            wrecks
                .iter()
                .any(|w| w.with_y(0.0).distance(Vec3::new(l.x, 0.0, l.z)) < 1.5)
        })
        .count();
    println!(
        "FIRE the town's burnt-out cars: {} charred boxes ({} wrecks), {lit} fire lights on them",
        wrecks.len(),
        wrecks.len() / 2
    );
    assert!(!wrecks.is_empty());
    assert_eq!(lit, 0);
}

/// fire3: the wind puts out a burning loose thing (a crate flung fast through the air) but never a
/// car's fire (the owner: "speed/wind should affect creates but not cars since that is more of a
/// gas/electric fire"): the open jeep rolling free at 20 m/s with its inside alight.
#[test]
fn the_wind_puts_out_a_crate_but_never_a_car() {
    let mut g = floor(0);
    let o = thing(&mut g, "crate", AT + Vec3::new(0.0, 0.5, 0.0));
    steps(&mut g, 30);
    assert!(g.ignite(Key::Obj(o), None));
    steps(&mut g, 60);
    let body = g.objs[o].body.expect("a body");
    if let Ok(mut b) = g.world.body_mut(body) {
        b.activate();
        let _ = b.set_linear_velocity(oxijolt::Vec3::new(14.0, 10.0, 0.0));
    }
    let (mut t, mut out) = (0.0f32, None);
    while t < 6.0 {
        g.step();
        g.events.clear();
        t += DT;
        if out.is_none() && entry(&g, Key::Obj(o)).is_some_and(|e| !e.burning()) {
            out = Some(t);
        }
    }
    // the jeep
    let file = vehicle::load(&repo_root().join(vehicle::model_path("jeep"))).expect("a jeep");
    let s = g.vehs.len();
    let car = g
        .spawn_vehicle(
            "jeep",
            file,
            (s + 1) as u32,
            AT + Vec3::new(0.0, 0.0, 60.0),
            0.0,
            false,
            None,
        )
        .expect("made");
    steps(&mut g, 30);
    assert!(g.ignite(Key::Veh(car, VehPart::Inside), None));
    {
        let veh = &mut g.vehs[car];
        veh.built.set_input(&mut g.world, DriverInput::default());
        let veh = &g.vehs[car];
        let bodies: Vec<BodyId> = std::iter::once(veh.built.chassis)
            .chain(veh.built.panels.iter().map(|p| p.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = g.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, 20.0));
            }
        }
    }
    let (mut t2, mut fast, mut car_out) = (0.0f32, 0.0f32, false);
    while t2 < 6.0 {
        g.step();
        g.events.clear();
        t2 += DT;
        let v = g
            .world
            .body(g.vehs[car].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        if v > fire::OUT_SPEED {
            fast += DT;
        }
        car_out |= entry(&g, Key::Veh(car, VehPart::Inside)).is_some_and(|e| !e.burning());
    }
    println!(
        "FIRE the wind: a burning crate flung at 17 m/s: out {}; the open jeep rolling at 20 m/s with its inside alight, {fast:.1} s past 8 m/s: its fire out {car_out}",
        out.map_or("never".into(), |t| format!("after {t:.1} s"))
    );
    assert!(out.is_some(), "the flung crate burned on");
    assert!(fast >= 2.0 && !car_out, "the car's fire blew out");
}

/// fire3: a car burning at the hospital's doors (the cyber truck's film had one there, and the
/// player, starting again in the lobby beside it, burned to death four more times): the player
/// dies of its fire, starts again out of its heat, and is not set alight again within 30 s.
#[test]
fn a_player_never_starts_again_beside_a_fire() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    g.step();
    let h = g.city.hospital.clone().expect("a hospital");
    let door = Vec3::new(h.doors[0], h.doors[1], h.doors[2]);
    let out = Vec3::new(-h.facing.sin(), 0.0, -h.facing.cos());
    // a sedan blown up 4 m out of the doors, its fire at its height
    let file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).expect("a sedan");
    let s = g.vehs.len();
    let at = door + out * 4.0;
    let at = at.with_y(g.floor_at(at.x, at.z, at.y + 2.0));
    let car = g
        .spawn_vehicle("sedan", file, (s + 1) as u32, at, 0.0, false, None)
        .expect("made");
    steps(&mut g, 30);
    g.blow_up_vehicle(car, None);
    steps(&mut g, 20 * 60);
    let lobby_hot = !g.fire_cool_at(Vec3::from(h.spawns[0]));
    // the player stands by it, alight, and dies
    stand_at(&mut g, 0, door + out * 1.5 + Vec3::Y * 0.05);
    let id = g.players[0].id;
    assert!(g.ignite(Key::Player(id), None));
    let died = (0..30 * 60).find(|_| {
        g.step();
        g.events.clear();
        matches!(g.players[0].mode, Mode::Dead { .. })
    });
    let back = (0..20 * 60).find(|_| {
        g.step();
        g.events.clear();
        g.players[0].mode == Mode::Walk
    });
    let start = feet(&g, 0);
    let mut caught = None;
    for i in 0..30 * 60 {
        g.step();
        g.events.clear();
        if caught.is_none() && entry(&g, Key::Player(id)).is_some_and(|e| e.burning()) {
            caught = Some(i as f32 * DT);
        }
    }
    let alive = g.players[0].mode == Mode::Walk;
    println!(
        "FIRE a car burning at the hospital's doors: the lobby too hot {lobby_hot}; the player died {}, started again {} at ({:.1}, {:.1}, {:.1}), {:.1} m from the fire; alight again {}; alive after 30 s {alive}",
        died.map_or("never".into(), |t| format!("after {:.1} s", t as f32 * DT)),
        back.map_or("never".into(), |t| format!("{:.1} s on", t as f32 * DT)),
        start.x,
        start.y,
        start.z,
        start.with_y(0.0).distance(at.with_y(0.0)),
        caught.map_or("never".into(), |t| format!("after {t:.1} s"))
    );
    assert!(died.is_some() && back.is_some());
    assert!(
        caught.is_none() && alive,
        "set alight again where they started"
    );
}

/// D-188's fourth addition: a petrol car in neutral, W held, sitting on its red line on the far
/// floor; when its strain is first heard, when it first smokes, when it catches and what it is then.
struct Redlined {
    strain: Option<f32>,
    smoke: Option<f32>,
    caught: Option<f32>,
    /// `engine_fire` events, `blown` events, its engine working after, its driver at the wheel and
    /// alive after, its speed after (m/s), its needle's most (rpm) and its red line.
    whumps: u32,
    blasts: u32,
    works: bool,
    driver_alive: bool,
    speed: f32,
    most_rpm: f32,
    redline: f32,
}

fn redlined(model: &'static str, secs: f32) -> (Game, usize, Redlined) {
    let (mut g, slot) = crate::battery::tests::on_a_long_floor_in(model);
    g.players[0].input.downs += 1;
    g.step();
    assert_eq!(g.vehs[slot].gear, 0, "{model} in neutral");
    g.players[0].input.f = 1.0;
    let redline = g.vehs[slot].file.engine.rpm[1];
    let mut r = Redlined {
        strain: None,
        smoke: None,
        caught: None,
        whumps: 0,
        blasts: 0,
        works: true,
        driver_alive: true,
        speed: 0.0,
        most_rpm: 0.0,
        redline,
    };
    let mut t = 0.0f32;
    while t < secs && r.caught.is_none() {
        g.step();
        t += DT;
        r.most_rpm = r.most_rpm.max(g.vehs[slot].revs);
        for e in g.events.drain(..) {
            match e["k"].as_str() {
                Some("engine_hot") => {
                    r.strain.get_or_insert(t);
                    if e["h"].as_f64().unwrap_or(0.0) >= crate::overheat::SMOKE_FROM as f64 {
                        r.smoke.get_or_insert(t);
                    }
                }
                Some("engine_fire") => r.whumps += 1,
                Some("blown") => r.blasts += 1,
                _ => {}
            }
        }
        if entry(&g, Key::Veh(slot, VehPart::Engine)).is_some_and(|e| e.burning()) {
            r.caught = Some(t);
        }
    }
    // a second on, still at the wheel with W held
    for _ in 0..60 {
        g.step();
        for e in g.events.drain(..) {
            if e["k"] == "blown" {
                r.blasts += 1;
            }
        }
    }
    r.works = g.vehs[slot].ign.running() && g.vehs[slot].engine > 0.0;
    r.driver_alive = matches!(g.players[0].mode, Mode::Drive { veh } if veh == slot);
    r.speed = g
        .world
        .body(g.vehs[slot].built.chassis)
        .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
    (g, slot, r)
}

/// D-188's fourth addition (the owner: "ice engine cars, we had explode off you redline for too
/// long, i think it needs a similar fire effect instead of explosion / similar over heating based on
/// red lining. and it should get smoke as it gets hot instead of sparks"): held on its red line in
/// neutral each petrol car strains, smokes and catches in its engine bay in about 30 s, its engine
/// dead, no blast, its driver still at the wheel (`FIRE_ICE_MODELS` picks models).
#[test]
fn a_petrol_engine_on_its_red_line_smokes_then_catches() {
    let models = std::env::var("FIRE_ICE_MODELS").unwrap_or("sedan,police,hatch,motorbike".into());
    for model in models.split(',') {
        let model: &'static str = Box::leak(model.to_string().into_boxed_str());
        let (_, _, r) = redlined(model, 90.0);
        let f = |t: Option<f32>| t.map_or("never".into(), |t| format!("at {t:.1} s"));
        println!(
            "FIRE {model} in neutral, W held (its needle at most {:.0} of its red line {:.0}): strain heard {}, smoking {}, its engine bay caught {} ({} whump); blasts {}; a second on its engine works {}, its driver at the wheel {}, moving {:.2} m/s",
            r.most_rpm,
            r.redline,
            f(r.strain),
            f(r.smoke),
            f(r.caught),
            r.whumps,
            r.blasts,
            r.works,
            r.driver_alive,
            r.speed
        );
        assert!(
            r.caught.is_some_and(|t| t > 20.0 && t < 40.0),
            "{model}: caught {:?}",
            r.caught
        );
        assert!(
            r.strain < r.smoke && r.smoke < r.caught && r.strain.is_some(),
            "{model}: the strain, then the smoke, then the fire"
        );
        assert_eq!(r.whumps, 1, "{model}: one whump");
        assert_eq!(r.blasts, 0, "{model}: no blast");
        assert!(!r.works, "{model}: its engine dead");
        assert!(r.driver_alive, "{model}: its driver alive at the wheel");
    }
}

/// The heat's share of vehicle `slot`'s engine (a petrol engine's, or an electric's motor).
fn heat_share(g: &Game, slot: usize) -> f32 {
    let v = &g.vehs[slot];
    if v.file.engine.electric {
        crate::overheat::share_of(v.battery.motor, crate::battery::MOTOR_FAILS)
    } else {
        v.heat.share()
    }
}

/// D-188's fourth addition (the owner: "both ice and electric cars should be able to cool off slowly
/// if you lay off the throttle"): W held until the warning (a petrol engine's first smoke, an
/// electric's sparks), or later, until `late` of the way to failing, then let go: the most it
/// reached, how long until it is under the warning again (the smoke stops, the sparks re-arm) and
/// until the gauge is quiet (half way), and that it never catches; then W again once it is quiet,
/// how long to failing.
#[test]
fn lifting_off_saves_an_overheating_engine() {
    for model in ["sedan", "cyber"] {
        let electric = model == "cyber";
        for late in [None, Some(0.99f32)] {
            let (mut g, slot) = crate::battery::tests::on_a_long_floor_in(model);
            if !electric {
                g.players[0].input.downs += 1;
                g.step();
            }
            g.players[0].input.f = 1.0;
            let warned = |g: &Game| {
                if electric {
                    g.vehs[slot].battery.warned
                } else {
                    heat_share(g, slot) >= crate::overheat::SMOKE_FROM
                }
            };
            let mut t = 0.0f32;
            let mut warn_at = None;
            while t < 120.0 {
                if electric {
                    crate::battery::tests::step(&mut g, slot);
                } else {
                    g.step();
                }
                g.events.clear();
                t += DT;
                if warn_at.is_none() && warned(&g) {
                    warn_at = Some(t);
                }
                let go = match late {
                    None => warn_at.is_some(),
                    Some(s) => heat_share(&g, slot) >= s,
                };
                if go {
                    break;
                }
            }
            let lift_at = t;
            let lift_share = heat_share(&g, slot);
            g.players[0].input.f = 0.0;
            // under the warning: a petrol engine's smoke, an electric's re-arming
            let under = |g: &Game| {
                if electric {
                    g.vehs[slot].battery.motor
                        < crate::battery::MOTOR_WARN - crate::battery::MOTOR_REARM
                } else {
                    heat_share(g, slot) < crate::overheat::SMOKE_FROM
                }
            };
            let (mut most, mut under_at, mut quiet_at, mut caught) =
                (lift_share, None, None, false);
            let mut t2 = 0.0f32;
            while t2 < 120.0 && quiet_at.is_none() {
                if electric {
                    crate::battery::tests::step(&mut g, slot);
                } else {
                    g.step();
                }
                g.events.clear();
                t2 += DT;
                most = most.max(heat_share(&g, slot));
                if under_at.is_none() && under(&g) {
                    under_at = Some(t2);
                }
                if quiet_at.is_none() && heat_share(&g, slot) < 0.5 {
                    quiet_at = Some(t2);
                }
                let lit = if electric {
                    entry(&g, Key::Veh(slot, VehPart::Motor)).is_some_and(|e| e.burning())
                } else {
                    g.vehs[slot].heat.failed
                };
                caught |= lit;
            }
            // W again, from quiet
            g.players[0].input.f = 1.0;
            let mut again = None;
            let mut t3 = 0.0f32;
            while t3 < 120.0 && again.is_none() {
                if electric {
                    crate::battery::tests::step(&mut g, slot);
                } else {
                    g.step();
                }
                g.events.clear();
                t3 += DT;
                if heat_share(&g, slot) >= 1.0 {
                    again = Some(t3);
                }
            }
            let f = |t: Option<f32>| t.map_or("never".into(), |t| format!("{t:.1} s"));
            println!(
                "FIRE {model}: W held, the warning at {}; let go at {lift_at:.1} s at {lift_share:.2} of the way to failing; at most {most:.2} after; under the warning again {} later, the gauge quiet (under half way) {} later; caught {caught}; W again from there: failing {} later",
                f(warn_at),
                f(under_at),
                f(quiet_at),
                f(again)
            );
            assert!(!caught, "{model}: let go in time, it is saved");
            assert!(
                most <= lift_share + 0.005,
                "{model}: off the gas it heats no more"
            );
            assert!(quiet_at.is_some(), "{model}: it cools");
        }
    }
}
