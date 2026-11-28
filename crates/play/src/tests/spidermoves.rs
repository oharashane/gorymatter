//! A spider's physical moves (D-209, `moves`; the owner, 2026-11-28): debris in its way taken up and
//! flung aside, a zombie in its way torn in two, the berserk menu at zombies and players. Each test
//! sets a scene on the far floor and asks what happened through the holds and the legs' motors; no
//! rating or bar of another test is changed.

use super::*;
use crate::moves::{Done, Kind, Prey};

/// Where these stand: the far floor east of the town (its top at 0).
pub(crate) const AT: Vec3 = Vec3::new(1000.0, 0.0, -300.0);

/// The far floor with one player joined, the horde sent away, a step taken.
pub(crate) fn floor() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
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

/// Player `k` standing at `at`.
pub(crate) fn stand_at(g: &mut Game, k: usize, at: Vec3) {
    let cid = g.players[k].character.expect("on their feet");
    g.world
        .character_mut(cid)
        .expect("a character")
        .set_position(RVec3::new(at.x, at.y, at.z))
        .expect("moved");
    let _ = g.world.refresh_character_contacts(cid, &QueryFilter::new());
    g.players[k].vel = Vec3::ZERO;
    for _ in 0..10 {
        g.step();
    }
}

/// A loose box (a crate's size and mass, or a block's) of half size `half` and `mass` kg at `at`,
/// drawn as wood: its body.
pub(crate) fn crate_at(g: &mut Game, at: Vec3, half: Vec3, mass: f32) -> BodyId {
    let body = g
        .world
        .create_body(
            &Shape::new_box(half.into()).unwrap(),
            &BodySettings::new_dynamic()
                .position(RVec3::new(at.x, at.y + half.y, at.z))
                .mass(mass)
                .friction(0.6),
        )
        .unwrap();
    let o = g.add_obj(
        Some(body),
        None,
        vec![Vis {
            kind: "box",
            dims: [half.x, half.y, half.z],
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            colour: json!({"p": 6}),
        }],
    );
    g.objs[o].mat = "wood";
    body
}

/// The alley (`Game::moves_alley`): walls from `z0` to `z1` along the floor's middle, `gap` apart.
pub(crate) fn corridor(g: &mut Game, z0: f32, z1: f32, gap: f32) {
    g.moves_alley(AT, z0, z1, gap);
}

/// The town's spider set down at `at` facing `yaw` (its index).
pub(crate) fn spider_here(g: &mut Game, at: Vec3, yaw: f32) -> usize {
    g.spawn_spider(at, yaw).expect("a spider");
    g.spiders.len() - 1
}

/// The moves spider `i` made, as noted.
fn done(g: &Game, i: usize) -> Vec<Done> {
    g.spiders[i].moves.done.clone()
}

/// What happened in a run, a line a second.
fn line(g: &Game, i: usize, t: f32) -> String {
    let s = &g.spiders[i];
    let (p, _, _, _) = s.spider.torso_state(&g.world);
    format!(
        "{t:.0} s: spider at ({:.1}, {:.1}) {:?}, poised {}, speed {:.2}",
        p.x - AT.x,
        p.z - AT.z,
        s.moves
            .act
            .as_ref()
            .map(|a| (a.kind, a.phase, a.holds.len(), a.step)),
        s.poise.is_some(),
        s.speed
    )
}

/// Debris (D-209): a 40 kg crate in the way of a spider hunting a player 16 m ahead is taken by a
/// front foot, lifted and flung out to the side; the spider goes on.
#[test]
fn a_hunting_spider_flings_a_crate_out_of_its_way() {
    let mut g = floor();
    stand_at(&mut g, 0, AT);
    corridor(&mut g, -24.0, 4.0, 3.4);
    let i = spider_here(&mut g, AT + Vec3::new(0.0, 0.0, -16.0), 0.0);
    let b = crate_at(
        &mut g,
        AT + Vec3::new(0.0, 0.0, -10.0),
        Vec3::new(0.35, 0.35, 0.35),
        40.0,
    );
    let start = g.body_at(b);
    let mut flung = None;
    for t in 0..(25.0 / DT) as u64 {
        g.step();
        g.events.clear();
        if t % 60 == 0 {
            println!("{}", line(&g, i, t as f32 * DT));
        }
        let d = done(&g, i);
        if flung.is_none() && d.iter().any(|d| d.kind == Kind::Clear && d.did) {
            flung = Some(t as f32 * DT);
        }
        if flung.is_some() && matches!(g.players[0].mode, Mode::Dead { .. }) {
            break;
        }
    }
    let end = g.body_at(b);
    let d = done(&g, i);
    println!(
        "MOVES crate: flung at {flung:?} s, moved {:.2} m off the line ({:.2} m in all), {:?}",
        (end.x - start.x).abs(),
        end.distance(start),
        d
    );
    assert!(flung.is_some(), "the crate taken up and flung");
    assert!(
        (end.x - start.x).abs() > 1.2 || end.y > start.y + 1.0,
        "flung aside, off its way"
    );
    let c = d.iter().find(|d| d.kind == Kind::Clear && d.did).unwrap();
    assert!(c.held && c.rose > 0.15);
}

/// Debris too heavy for its leg (a 2,500 kg block) on the open floor: never lifted (tried, it does
/// not rise and is pushed); the spider goes on round it and reaches the player.
#[test]
fn a_block_too_heavy_to_lift_is_pushed_or_gone_round() {
    let mut g = floor();
    stand_at(&mut g, 0, AT);
    let i = spider_here(&mut g, AT + Vec3::new(0.0, 0.0, -16.0), 0.0);
    let b = crate_at(
        &mut g,
        AT + Vec3::new(0.0, 0.0, -10.0),
        Vec3::new(0.6, 0.5, 0.6),
        2500.0,
    );
    let start = g.body_at(b);
    let mut bitten = None;
    for t in 0..(45.0 / DT) as u64 {
        g.step();
        g.events.clear();
        if t % 60 == 0 {
            println!("{}", line(&g, i, t as f32 * DT));
        }
        if matches!(g.players[0].mode, Mode::Dead { .. }) {
            bitten = Some(t as f32 * DT);
            break;
        }
    }
    let d = done(&g, i);
    println!(
        "MOVES block: bitten at {bitten:?} s, the block moved {:.2} m, {:?}",
        g.body_at(b).distance(start),
        d
    );
    // (tried and not lifted, so pushed; or gone round as its way finds, never lifting it)
    assert!(
        d.iter()
            .filter(|d| d.kind == Kind::Clear)
            .all(|d| d.pushed || !d.did),
        "never lifted"
    );
    assert!(bitten.is_some(), "on to the player");
}

/// Zombies and spiders get along (D-209): a spider and a zombie standing 3 m apart with nobody
/// about for 20 s: neither touches the other, no move is made.
#[test]
fn zombies_and_spiders_get_along() {
    let mut g = floor();
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.0, 120.0));
    let i = spider_here(&mut g, AT, 0.0);
    g.spawn_zombie(AT + Vec3::new(3.0, 0.0, 0.0), 0.0)
        .expect("a zombie");
    let z = g.zombies.len() - 1;
    for _ in 0..(20.0 / DT) as u64 {
        g.step();
        g.events.clear();
    }
    let zb = &g.zombies[z];
    println!(
        "MOVES along: zombie alive {}, cut {:?}, spider dead {:?}, moves {:?}",
        zb.brain.is_some(),
        zb.body.spec.parts.iter().filter(|p| p.cut).count(),
        g.spiders[i].dead,
        done(&g, i)
    );
    assert!(zb.brain.is_some() && !zb.body.spec.parts.iter().any(|p| p.cut));
    assert!(g.spiders[i].dead.is_none());
    assert!(done(&g, i).is_empty());
}

/// What a rip came to: torn (s), the halves' least speed apart as flung (m/s, along the line
/// between them), the gap between them 3 s on (m), the most the pull carried and what tears it.
#[derive(Debug, Default)]
pub(crate) struct Ripped {
    pub(crate) torn: Option<f32>,
    pub(crate) apart: f32,
    pub(crate) gap: f32,
    pub(crate) tension: f32,
    pub(crate) rating: f32,
    pub(crate) note: Option<Done>,
}

/// A zombie in the way of a spider hunting a player (berserk or not, `berserk`), `start` one of a
/// few places: torn in two?
pub(crate) fn zombie_rip(start: usize, berserk: bool, secs: f32) -> Ripped {
    let mut g = floor();
    stand_at(&mut g, 0, AT);
    let k = start as f32 - 1.0;
    let i = spider_here(&mut g, AT + Vec3::new(k * 0.3, 0.0, -16.0), 0.0);
    if berserk {
        g.spiders[i].berserk_at = Some(g.tick);
        g.spiders[i].moves.only = Some(Kind::Rip);
    }
    g.spawn_zombie(AT + Vec3::new(k * 0.2, 0.0, -11.0), std::f32::consts::PI)
        .expect("a zombie");
    let z = g.zombies.len() - 1;
    let serial = g.zombies[z].serial;
    let mut r = Ripped::default();
    let mut halves: Option<(BodyId, BodyId, f32)> = None;
    for t in 0..(secs / DT) as u64 {
        g.step();
        g.events.clear();
        let now = t as f32 * DT;
        if t % 60 == 0 {
            println!("{}", line(&g, i, now));
        }
        let z = g.zombie_by_serial(serial);
        if r.torn.is_none()
            && let Some(z) = z
            && g.zombies[z].body.spec.parts[h::PELVIS].cut
        {
            r.torn = Some(now);
            // (the top's chest and the legs' pelvis)
            let top = g.zombies[z].body.parts[h::CHEST];
            let bottom = g
                .pieces
                .iter()
                .rev()
                .find(|p| !p.spec.parts[h::PELVIS].cut)
                .map(|p| p.parts[h::PELVIS]);
            if let Some(b) = bottom {
                halves = Some((top, b, now));
            }
        }
        if let Some((a, b, at)) = halves {
            let (pa, pb) = (g.body_at(a), g.body_at(b));
            let va = g
                .world
                .body(a)
                .map_or(Vec3::ZERO, |x| Vec3::from(x.linear_velocity()));
            let vb = g
                .world
                .body(b)
                .map_or(Vec3::ZERO, |x| Vec3::from(x.linear_velocity()));
            let line = (pa - pb).with_y(0.0).normalize_or_zero();
            r.apart = r.apart.max((va - vb).dot(line));
            if now > at + 3.0 {
                r.gap = pa.with_y(0.0).distance(pb.with_y(0.0));
                break;
            }
        }
    }
    let d = done(&g, i);
    if let Some(n) = d.iter().find(|d| d.kind == Kind::Rip) {
        r.tension = n.tension;
        r.rating = n.rating;
        r.note = Some(*n);
    }
    println!("MOVES zombie rip start {start} berserk {berserk}: {r:?}; moves {d:?}");
    r
}

/// Rip (D-209; the owner: "stab the zombie with both front legs and rip apart in half, fling halves
/// in opposite directions", "the stabs should be one above the other and rip top and bottom halves
/// from each other"): a zombie standing in a hunting spider's way is torn in two at its waist, the
/// halves flung apart.
#[test]
fn a_zombie_in_a_hunting_spiders_way_is_torn_in_two() {
    let runs: Vec<Ripped> = (0..3).map(|s| zombie_rip(s, false, 30.0)).collect();
    let torn = runs.iter().filter(|r| r.torn.is_some()).count();
    println!("MOVES zombie rips: {torn} of 3 torn");
    assert!(torn >= 2, "torn in two in 2 of 3 or more");
    for r in runs.iter().filter(|r| r.torn.is_some()) {
        assert!(r.tension >= r.rating, "torn only past what tears it");
        assert!(r.gap > 1.0, "the halves apart");
    }
}

/// A player run for a berserk move (`only`), the spider set down `d` m off.
pub(crate) fn player_move(
    kind: Kind,
    start: usize,
    secs: f32,
) -> (Option<f32>, Vec<Done>, Vec<String>) {
    let mut g = floor();
    stand_at(&mut g, 0, AT);
    let k = start as f32 - 1.0;
    let i = spider_here(&mut g, AT + Vec3::new(k * 0.4, 0.0, -9.0), 0.0);
    g.spiders[i].berserk_at = Some(g.tick);
    g.spiders[i].moves.only = Some(kind);
    let mut dead = None;
    let mut rows = Vec::new();
    for t in 0..(secs / DT) as u64 {
        g.step();
        g.events.clear();
        let now = t as f32 * DT;
        if t % 30 == 0 {
            rows.push(line(&g, i, now));
        }
        if dead.is_none() && matches!(g.players[0].mode, Mode::Dead { .. }) {
            dead = Some(now);
        }
        if dead.is_some() && g.spiders[i].moves.act.is_none() {
            break;
        }
    }
    let d = done(&g, i);
    println!(
        "MOVES player {} start {start}: dead {dead:?}, {d:?}",
        kind.word()
    );
    (dead, d, rows)
}

/// Rip at a player (D-209: "actually that would be a cool kill method against players too"): a
/// berserk spider's stab kills, and the body is torn in two at the waist.
#[test]
fn a_berserk_spider_rips_a_player_in_two() {
    let mut torn = 0;
    for s in 0..3 {
        let (dead, d, rows) = player_move(Kind::Rip, s, 25.0);
        for r in &rows {
            println!("{r}");
        }
        if dead.is_some() && d.iter().any(|d| d.kind == Kind::Rip && d.did) {
            torn += 1;
        }
    }
    println!("MOVES player rips: {torn} of 3");
    assert!(torn >= 2);
}

/// Throw up (D-209): a berserk spider takes a player up and throws them; measured how high and how
/// fast they leave its foot (the fall is D-175's).
#[test]
fn a_berserk_spider_throws_a_player_up() {
    let (dead, d, rows) = player_move(Kind::Throw, 1, 20.0);
    for r in &rows {
        println!("{r}");
    }
    let t = d.iter().find(|d| d.kind == Kind::Throw && d.did);
    println!("MOVES throw: dead {dead:?}, {t:?}");
    assert!(t.is_some(), "taken up and thrown");
}

/// Slam (D-209): a berserk spider slams a player on the ground until they die and their body
/// comes apart by the gore's rules.
#[test]
fn a_berserk_spider_slams_a_player() {
    let (dead, d, rows) = player_move(Kind::Slam, 1, 25.0);
    for r in &rows {
        println!("{r}");
    }
    let s = d.iter().find(|d| d.kind == Kind::Slam);
    println!("MOVES slam: dead {dead:?}, {s:?}");
    assert!(
        s.is_some_and(|s| s.held && s.slams >= 1),
        "taken up and slammed"
    );
}

/// The car (D-209; the owner: "pick up a nearby car and smash on top of them, throw a car at
/// them"; "if it can use its grip to remain stationary while picking things up with its
/// strength"): both front feet on an empty sedan beside it, lifted with its other feet gripping the
/// ground: how high it rises and what the holds carry. A measure.
#[test]
#[ignore = "a measure: cargo test spidermoves_car_lift -- --ignored --nocapture"]
fn spidermoves_car_lift() {
    for model in ["mini", "sedan"] {
        let mut g = floor();
        stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.0, 60.0));
        let slot =
            crate::tests::spiders3::car_at(&mut g, model, AT + Vec3::new(0.0, 0.6, 0.0), 0.0);
        for _ in 0..30 {
            g.step();
        }
        let i = spider_here(
            &mut g,
            AT + Vec3::new(4.0, 0.0, 0.0),
            -std::f32::consts::FRAC_PI_2,
        );
        for _ in 0..30 {
            g.step();
        }
        g.begin_move(i, Kind::Smash, Prey::Car(slot), None);
        let mut rows = Vec::new();
        for t in 0..(15.0 / DT) as u64 {
            g.step();
            g.events.clear();
            if t % 30 == 0 {
                rows.push(line(&g, i, t as f32 * DT));
            }
            if g.spiders[i].moves.act.is_none() && t > 60 {
                break;
            }
        }
        for r in &rows {
            println!("{r}");
        }
        println!("MOVES car lift {model}: {:?}", done(&g, i));
    }
}

/// Lasso (D-209: "pick up zombies by the leg like a lasso and throw them at other zombies or
/// players"): a berserk spider with a zombie standing beside it takes the zombie by a leg, swings it
/// and lets go toward the player. Measured: how fast it left the foot and how far it flew toward
/// the player.
#[test]
fn a_berserk_spider_throws_a_zombie_by_its_leg() {
    let mut g = floor();
    stand_at(&mut g, 0, AT);
    let i = spider_here(&mut g, AT + Vec3::new(0.0, 0.0, -3.6), 0.0);
    g.spawn_zombie(AT + Vec3::new(3.0, 0.0, -4.5), 0.0)
        .expect("a zombie");
    let z = g.zombies.len() - 1;
    let serial = g.zombies[z].serial;
    g.spiders[i].berserk_at = Some(g.tick);
    g.spiders[i].moves.only = Some(Kind::Lasso);
    let mut thrown: Option<(f32, Vec3)> = None;
    let mut nearest = f32::INFINITY;
    let mut rows = Vec::new();
    for t in 0..(25.0 / DT) as u64 {
        g.step();
        g.events.clear();
        let now = t as f32 * DT;
        if t % 30 == 0 {
            rows.push(line(&g, i, now));
        }
        let lasso = done(&g, i)
            .into_iter()
            .find(|d| d.kind == Kind::Lasso && d.did);
        if let Some(zi) = g.zombie_by_serial(serial) {
            let p = State::read(&g.world, &g.zombies[zi].body).pos[h::PELVIS];
            if thrown.is_none() && lasso.is_some() {
                thrown = Some((now, p));
            }
            if let Some((at, _)) = thrown
                && now < at + 2.0
            {
                nearest = nearest.min(p.with_y(0.0).distance(AT.with_y(0.0)));
            }
        }
        if thrown.is_some_and(|t| now > t.0 + 2.0) {
            break;
        }
    }
    for r in &rows {
        println!("{r}");
    }
    let d = done(&g, i);
    println!("MOVES lasso: thrown {thrown:?}, came within {nearest:.2} m of the player, {d:?}");
    let l = d.iter().find(|d| d.kind == Kind::Lasso);
    assert!(
        l.is_some_and(|l| l.held && l.did),
        "taken by the leg and thrown"
    );
}

/// Car `slot`'s door nearest `near` torn off and left lying (a part to use as a weapon): its body.
fn door_lying(g: &mut Game, slot: usize, near: Vec3) -> BodyId {
    let k = g.car_door(slot, near).expect("a door");
    let p = &mut g.vehs[slot].built.panels[k];
    p.detach(&mut g.world);
    p.body
}

/// Weapon (D-209: "use ripped off doors or car parts and swipe and fling as weapons"): a berserk
/// spider with a torn-off door lying by it takes it up, swings it at the player and flings it.
#[test]
fn a_berserk_spider_swings_a_door_at_a_player() {
    let mut g = floor();
    stand_at(&mut g, 0, AT);
    let slot = crate::tests::spiders3::car_at(&mut g, "sedan", AT + Vec3::new(5.5, 0.6, -2.0), 0.0);
    for _ in 0..30 {
        g.step();
    }
    let (c, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let door = door_lying(&mut g, slot, c - Vec3::X * 2.0);
    for _ in 0..60 {
        g.step();
    }
    let at = g.body_at(door);
    println!(
        "MOVES swipe: the door {:.1} kg, loose {}, {:.2} m over the floor",
        g.world
            .body(door)
            .ok()
            .and_then(|b| b.mass())
            .unwrap_or(0.0),
        g.loose(door),
        at.y
    );
    let i = spider_here(&mut g, AT + Vec3::new(0.0, 0.0, -9.0), 0.0);
    g.spiders[i].berserk_at = Some(g.tick);
    g.spiders[i].moves.only = Some(Kind::Swipe);
    let mut rows = Vec::new();
    for t in 0..(25.0 / DT) as u64 {
        g.step();
        g.events.clear();
        if t % 30 == 0 {
            rows.push(line(&g, i, t as f32 * DT));
        }
        if done(&g, i).iter().any(|d| d.kind == Kind::Swipe) {
            break;
        }
    }
    for r in &rows {
        println!("{r}");
    }
    let d = done(&g, i);
    println!(
        "MOVES swipe: the door moved {:.2} m, the player {}, {d:?}",
        g.body_at(door).distance(at),
        if matches!(g.players[0].mode, Mode::Dead { .. }) {
            "dead"
        } else {
            "alive"
        }
    );
    let s = d.iter().find(|d| d.kind == Kind::Swipe);
    assert!(
        s.is_some_and(|s| s.held && s.did),
        "the door taken up and flung"
    );
}

/// The menu (D-209: "there should be a few options for berserk spiders to choose from ...
/// sometimes using many of those in a row"): a berserk spider at a player standing with a zombie
/// and a lying door about, `RUNS` starts; which moves come up, how many in a row. A measure.
#[test]
#[ignore = "a measure: cargo test spidermoves_menu -- --ignored --nocapture"]
fn spidermoves_menu() {
    let runs: usize = std::env::var("RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(6);
    let mut counts: std::collections::BTreeMap<&'static str, (u32, u32)> = Default::default();
    for r in 0..runs {
        let mut g = floor();
        stand_at(&mut g, 0, AT);
        let i = spider_here(
            &mut g,
            AT + Vec3::new(r as f32 * 0.3 - 0.75, 0.0, -9.0),
            0.0,
        );
        g.spawn_zombie(AT + Vec3::new(2.5, 0.0, -7.0), 0.0).ok();
        g.spiders[i].berserk_at = Some(g.tick);
        let mut seq = Vec::new();
        for _ in 0..(40.0 / DT) as u64 {
            g.step();
            g.events.clear();
            if matches!(g.players[0].mode, Mode::Dead { .. }) && g.spiders[i].moves.act.is_none() {
                break;
            }
        }
        for d in done(&g, i) {
            let e = counts.entry(d.kind.word()).or_default();
            e.0 += 1;
            e.1 += d.did as u32;
            seq.push(format!(
                "{}{}",
                d.kind.word(),
                if d.did { "" } else { "(no)" }
            ));
        }
        println!("MOVES menu run {r}: {}", seq.join(" > "));
    }
    println!("MOVES menu: chosen and done {counts:?}");
}

/// What the moves cost (D-209, phase 4): `n` berserk spiders each at a player of its own 30 m
/// apart, every one in the menu's moves, the step's time over 20 s from 2 s; against the same with
/// the moves off. A measure.
#[test]
#[ignore = "a measure: cargo test spidermoves_cost -- --ignored --nocapture"]
fn spidermoves_cost() {
    for n in [1usize, 4] {
        for on in [false, true] {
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
            g.den.tune.moves = on;
            for k in 0..n {
                let base = AT + Vec3::new(k as f32 * 30.0 - 45.0, 0.0, 0.0);
                stand_at(&mut g, k, base);
                let i = spider_here(&mut g, base + Vec3::new(0.0, 0.0, -9.0), 0.0);
                g.spiders[i].berserk_at = Some(g.tick);
                g.spawn_zombie(base + Vec3::new(2.5, 0.0, -7.0), 0.0).ok();
            }
            for _ in 0..(2.0 / DT) as u64 {
                g.step();
                g.events.clear();
            }
            let t0 = std::time::Instant::now();
            let steps = (20.0 / DT) as u64;
            let mut moving = 0u64;
            for _ in 0..steps {
                g.step();
                g.events.clear();
                moving += g.spiders.iter().filter(|s| s.moves.act.is_some()).count() as u64;
            }
            let ms = t0.elapsed().as_secs_f64() * 1000.0 / steps as f64;
            let made: usize = g.spiders.iter().map(|s| s.moves.done.len()).sum();
            println!(
                "MOVES cost: {n} spiders, moves {on}: {ms:.2} ms a step, {:.1} spider-s in a move, {made} moves",
                moving as f64 * DT as f64
            );
        }
    }
}

/// The toss (D-209; the owner, 2026-11-28: "make the legs stronger, or use two legs to toss"): both
/// front feet under a player, swung up together, three starts; how fast the body leaves its feet
/// and whether the fall kills (D-175). `MOVEK_TOSS_DAMP` sets the front pair's lift and knee
/// damping as a share of the build's while they throw. A measure.
#[test]
#[ignore = "a measure: MOVEK_TOSS_DAMP=1 cargo test spidermoves_toss -- --ignored --nocapture"]
fn spidermoves_toss() {
    for s in 0..3 {
        let (dead, d, _) = player_move(Kind::Throw, s, 20.0);
        let t = d.iter().find(|d| d.kind == Kind::Throw && d.did);
        println!(
            "MOVES toss start {s}: damping share {}, out {:?} m/s, up {:?} m/s, dead {dead:?}",
            std::env::var("MOVEK_TOSS_DAMP").unwrap_or("1".into()),
            t.map(|t| t.out),
            t.map(|t| t.up)
        );
    }
}
