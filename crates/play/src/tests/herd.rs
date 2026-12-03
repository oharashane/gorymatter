//! The herd spell and its command mode (D-211): the cast takes the zombies in its circle and no
//! others; a smart zombie shakes it off more; a herd sent to a point gets there on its own feet; a
//! herd sent at a car someone sits in breaks in and bites; the hold fades as `herd.rs` says; two
//! casters' herds stay apart and spare their own casters. `herd_step_cost` measures a herd of 20.

use super::*;
use crate::herd::{Aim, CIRCLE, HERD, HERD_MOST, Order, SMART_TAKES, SPREAD, SURROUND_NEAR, THERE};
use crate::spells::CAST_GAP;
use lab::humanoid::State;

/// The far floor east of the town (its top at 0), as the spells' tests.
const AT: Vec3 = Vec3::new(1000.0, 0.0, -300.0);

/// The far floor with `n` players joined, the horde gone, a step taken.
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
    g.hand_eye(k)
        .unwrap_or_else(|| feet(g, k) + Vec3::Y * (HEIGHT - 0.18))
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
    g.step();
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

/// Player `k` with the wand on 6 and the herd picked.
fn ready(g: &mut Game, k: usize) {
    if !g.players[k].has_wand {
        g.give_wand(k, Tool::Spell);
    }
    g.players[k].input.slot = 6;
    g.players[k].input.spell = HERD;
    g.step();
}

/// Player `k`'s left click with the crosshair on `at` (D-211's first addition: the page's
/// `{"herd": {"click": true, "units", "dir"}}`): the cast on zombies not theirs, "follow me" at their
/// own feet, else their `units` (none: all) sent there.
fn left(g: &mut Game, k: usize, units: &[u64], at: Vec3) {
    aim(g, k, at);
    let d = (at - eye(g, k)).normalize();
    let id = g.players[k].id;
    g.herd_left(id, units, Some(d.to_array()));
}

/// Player `k` casts the herd at `at` by a left click: why it fizzled, if it did. The cast gap waited
/// out after.
fn cast(g: &mut Game, k: usize, at: Vec3) -> Option<String> {
    aim(g, k, at);
    g.step();
    g.events.clear();
    left(g, k, &[], at);
    g.step();
    let id = g.players[k].id;
    let why = g
        .events
        .iter()
        .find(|e| e["k"] == "spell_fizzle" && e["by"] == id)
        .and_then(|e| e["why"].as_str())
        .map(str::to_string);
    steps(g, CAST_GAP);
    why
}

/// A city zombie (not a runner) set down at `at` facing `face`, smart or not: its serial.
fn zombie(g: &mut Game, at: Vec3, face: Vec3, smart: bool) -> u64 {
    let d = (face - at).with_y(0.0);
    g.spawn_zombie_as(0, 0, Variant::default(), false, at, d.x.atan2(d.z))
        .expect("a zombie");
    let z = g.zombies.last_mut().unwrap();
    if smart {
        z.wits = crate::smart::Wits::smart();
    }
    z.serial
}

/// `n` zombies on rings round `c` from `r` m out (1.5 m apart), each ring filled 1.3 m apart and
/// spread evenly round, none square between `c` and the caster's side (+z).
fn ring_of(g: &mut Game, c: Vec3, n: usize, r: f32, smart: bool) -> Vec<u64> {
    ring_facing(g, c, n, r, smart, c)
}

/// As `ring_of`, each facing the way from `c` to `face` (`c` itself: each facing `c`).
fn ring_facing(g: &mut Game, c: Vec3, n: usize, r: f32, smart: bool, face: Vec3) -> Vec<u64> {
    ring_turned(g, c, n, r, smart, face, spin())
}

/// As `ring_facing`, the rings turned `turn` rad.
fn ring_turned(
    g: &mut Game,
    c: Vec3,
    n: usize,
    r: f32,
    smart: bool,
    face: Vec3,
    turn: f32,
) -> Vec<u64> {
    let mut spots = Vec::new();
    let mut rr = r;
    while spots.len() < n {
        let per = ((std::f32::consts::TAU * rr) / 1.3).floor().max(1.0) as usize;
        let here = per.min(n - spots.len());
        for j in 0..here {
            let a = (j as f32 + 0.5) * std::f32::consts::TAU / here as f32 + turn;
            spots.push(c + Vec3::new(rr * a.cos(), 0.0, rr * a.sin()));
        }
        rr += 1.5;
    }
    spots
        .into_iter()
        .map(|p| zombie(g, p, if face == c { c } else { p + (face - c) }, smart))
        .collect()
}

/// The rings' turn (rad): 0.37, or `HERD_SPIN` for `herd_berserk_probe`'s sweep over other turns of
/// the same scenes (D-211's second addition: the car scene's outcome hangs on where each stands).
fn spin() -> f32 {
    std::env::var("HERD_SPIN")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.37)
}

fn index_of(g: &Game, serial: u64) -> Option<usize> {
    g.zombies.iter().position(|z| z.serial == serial)
}

fn pelvis(g: &Game, serial: u64) -> Option<Vec3> {
    index_of(g, serial)
        .and_then(|z| pose(&g.world, g.zombies[z].body.parts[h::PELVIS]).map(|p| p.0))
}

fn held_by(g: &Game, serial: u64) -> Option<String> {
    g.herd.held.get(&serial).map(|h| h.by.clone())
}

/// Player `k`'s order along the click from their eye to `at` as the server takes it, whatever stands
/// there (`herd_order`: the left click's order once it is not a cast or "follow me").
fn order_at(g: &mut Game, k: usize, units: &[u64], at: Vec3) {
    let d = (at - eye(g, k)).normalize();
    let id = g.players[k].id;
    g.herd_order(id, units, Some(d.to_array()), false);
}

/// D-211: the cast takes the zombies whose middles are within `CIRCLE` of where it lands, and none
/// outside; told to every page; its sound heard.
#[test]
fn the_cast_takes_the_zombies_in_its_circle() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT);
    ready(&mut g, 0);
    let c = AT + Vec3::new(0.0, 0.0, -14.0);
    let inside = ring_of(&mut g, c, 5, 3.0, false);
    let outside = ring_of(&mut g, c, 5, CIRCLE + 2.5, false);
    steps(&mut g, 60);
    // (a left click where no zombie stands, none held, says so)
    let none = cast(&mut g, 0, AT + Vec3::new(20.0, 0.0, 10.0));
    println!("HERD a left click where no zombie stands, none held: {none:?}");
    assert_eq!(
        none.as_deref(),
        Some("no zombie there: aim at zombies to take them")
    );
    let why = cast(&mut g, 0, c);
    let name = g.players[0].name.clone();
    let took: Vec<bool> = inside
        .iter()
        .map(|s| held_by(&g, *s) == Some(name.clone()))
        .collect();
    let left: Vec<bool> = outside.iter().map(|s| g.herd.holds(*s)).collect();
    let dist = |s: &u64| pelvis(&g, *s).map_or(f32::NAN, |p| (p - c).with_y(0.0).length());
    println!(
        "HERD the cast at a point 14 m ahead (circle {CIRCLE} m): fizzled {why:?}; inside at {:?} m taken {took:?}; outside at {:?} m taken {left:?}",
        inside
            .iter()
            .map(|s| (dist(s) * 100.0).round() / 100.0)
            .collect::<Vec<_>>(),
        outside
            .iter()
            .map(|s| (dist(s) * 100.0).round() / 100.0)
            .collect::<Vec<_>>()
    );
    assert!(why.is_none());
    assert!(took.iter().all(|t| *t), "every zombie inside taken");
    assert!(left.iter().all(|t| !*t), "none outside taken");
    // (a left click where no zombie stands, the herd held: sent there, D-211's first addition)
    let empty = AT + Vec3::new(20.0, 0.0, 10.0);
    let why = cast(&mut g, 0, empty);
    let sent = inside
        .iter()
        .filter(|s| matches!(g.herd.held[s].order, Order::Go(p) if (p - empty).with_y(0.0).length() < 1.0))
        .count();
    println!(
        "HERD a left click where no zombie stands, five held: {why:?}, {sent} of 5 sent there"
    );
    assert!(why.is_none() && sent == 5);
}

/// D-211: a smart zombie shakes the cast off (`SMART_TAKES` of the casts that reach it take it):
/// ten dumb and ten smart, a cast at each ten.
#[test]
fn a_smart_zombie_resists_more() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT);
    ready(&mut g, 0);
    let (cd, cs) = (
        AT + Vec3::new(-8.0, 0.0, -14.0),
        AT + Vec3::new(8.0, 0.0, -14.0),
    );
    let dumb = ring_of(&mut g, cd, 10, 2.0, false);
    let smart = ring_of(&mut g, cs, 10, 2.0, true);
    steps(&mut g, 60);
    let wd = cast(&mut g, 0, cd);
    let ws = cast(&mut g, 0, cs);
    let nd = dumb.iter().filter(|s| g.herd.holds(**s)).count();
    let ns = smart.iter().filter(|s| g.herd.holds(**s)).count();
    // a second cast at the smart ones: more of them (each tried again)
    let ws2 = cast(&mut g, 0, cs);
    let ns2 = smart.iter().filter(|s| g.herd.holds(**s)).count();
    println!(
        "HERD ten dumb zombies, one cast: {nd} taken ({wd:?}); ten smart, one cast: {ns} taken ({ws:?}), a second cast: {ns2} ({ws2:?})"
    );
    assert_eq!(nd, 10, "every dumb one taken");
    assert!(ns < nd && ns <= 6, "the smart ones resist");
    assert!(ns2 >= ns);
    let _ = SMART_TAKES;
}

/// D-211: a herd of ten sent to a point 20 m off by a left click walks there on its own feet, each to
/// its place on the spread, and most of it gets there; it stands there. Held, they are berserk (D-211's
/// first addition).
#[test]
fn a_herd_sent_to_a_point_gets_most_of_it_there() {
    let r = point_scene(false);
    println!(
        "HERD ten held ({}) sent 20 m by a left click: there (within {:.1} m) at {:?} s; at 60 s {} of 10 within it, each {:?} m off; {} falls",
        r.held, r.reach, r.there_at, r.got, r.now, r.falls
    );
    assert_eq!(r.held, 10);
    assert!(r.got >= 7, "most of the herd there");
}

/// What became of a herd sent to a point (`point_scene`).
struct PointRun {
    held: usize,
    reach: f32,
    there_at: Vec<Option<f32>>,
    now: Vec<f32>,
    got: usize,
    falls: u32,
}

/// Ten held sent 20 m to a point by a left click, 60 s: `calm` at their own pace as before D-211's
/// first addition (the test's switch), else berserk.
fn point_scene(calm: bool) -> PointRun {
    let mut g = floor(1);
    g.herd.calm = calm;
    stand_at(&mut g, 0, AT);
    ready(&mut g, 0);
    let c = AT + Vec3::new(0.0, 0.0, -10.0);
    // (about 1.9 m apart, all facing the way they will be sent)
    let herd = ring_facing(&mut g, c, 10, 3.0, false, c + Vec3::new(10.0, 0.0, 0.0));
    steps(&mut g, 60);
    assert!(cast(&mut g, 0, c).is_none());
    let held = herd.iter().filter(|s| g.herd.holds(**s)).count();
    let to = AT + Vec3::new(20.0, 0.0, -10.0);
    left(&mut g, 0, &[], to);
    // (within the spread's edge of the point and a metre: where the herd was, reshaped no more)
    let reach = THERE + SPREAD * (herd.len() as f32).sqrt() + 1.0;
    let falls0: u32 = herd
        .iter()
        .filter_map(|s| index_of(&g, *s))
        .filter_map(|z| g.zombies[z].brain.as_ref().map(|b| b.falls))
        .sum();
    let t0 = g.tick;
    let mut there_at: Vec<Option<f32>> = vec![None; herd.len()];
    for _ in 0..(60.0 / DT) as u32 {
        g.step();
        for (i, s) in herd.iter().enumerate() {
            if there_at[i].is_none()
                && pelvis(&g, *s).is_some_and(|p| (p - to).with_y(0.0).length() < reach)
            {
                there_at[i] = Some((g.tick - t0) as f32 * DT);
            }
        }
    }
    let now: Vec<f32> = herd
        .iter()
        .map(|s| {
            pelvis(&g, *s).map_or(f32::NAN, |p| {
                ((p - to).with_y(0.0).length() * 10.0).round() / 10.0
            })
        })
        .collect();
    let got = now.iter().filter(|d| **d < reach).count();
    let falls: u32 = herd
        .iter()
        .filter_map(|s| index_of(&g, *s))
        .filter_map(|z| g.zombies[z].brain.as_ref().map(|b| b.falls))
        .sum::<u32>()
        - falls0;
    PointRun {
        held,
        reach,
        there_at,
        now,
        got,
        falls,
    }
}

/// D-211: a herd sent at a sedan its driver sits in by a left click on it goes round the car, beats
/// on the glass, breaks in and bites (within 150 s: they fall over one another at the car often); the
/// caster, standing by, is not bitten. Held, they are berserk (D-211's first addition).
#[test]
fn a_herd_sent_at_a_car_breaks_in_and_bites() {
    let r = car_scene(false);
    println!(
        "HERD eight held ({}, {:?}) sent at a sedan 14 m off with its driver in it ({:?}): at the car (within {AT_CAR} m of its outline) at {:?} s; first blow {:?} s, a window broke {:?} s, the driver bitten {:?} s; {} falls; the caster bitten {}",
        r.held,
        r.why,
        r.order,
        r.arrived,
        r.first_blow,
        r.broke,
        r.bitten,
        r.falls,
        r.caster_bitten
    );
    assert_eq!(r.order, Some(Order::Attack(Aim::Vehicle(r.slot))));
    assert!(r.broke.is_some() && r.bitten.is_some(), "broke in and bit");
    assert!(!r.caster_bitten, "never its caster");
}

/// At the car: within this of its outline (m, across the ground), the game's own `SURROUND_NEAR`,
/// where a held zombie leaves its place round the car for whoever sits in it.
const AT_CAR: f32 = SURROUND_NEAR;

/// How far `p` is from car `slot`'s outline across the ground (m), as `herd_eyes` reckons it.
fn off_car(g: &Game, slot: usize, p: Vec3) -> Option<f32> {
    let (cp, yaw, hx, hz) = g.outline(slot)?;
    let l = yaw.inverse() * (p - cp);
    Some(Vec3::new((l.x.abs() - hx).max(0.0), 0.0, (l.z.abs() - hz).max(0.0)).length())
}

/// The median of times, a missing one counted as `none`.
fn median_of(t: &[Option<f32>], none: f32) -> f32 {
    let mut t: Vec<f32> = t.iter().map(|t| t.unwrap_or(none)).collect();
    t.sort_by(f32::total_cmp);
    let n = t.len();
    if n % 2 == 0 {
        (t[n / 2 - 1] + t[n / 2]) / 2.0
    } else {
        t[n / 2]
    }
}

/// What became of a herd sent at a car (`car_scene`).
struct CarRun {
    held: usize,
    why: Option<String>,
    order: Option<Order>,
    slot: usize,
    /// When each first came within `AT_CAR` m of the car's outline (s).
    arrived: Vec<Option<f32>>,
    first_blow: Option<f32>,
    broke: Option<f32>,
    bitten: Option<f32>,
    falls: u32,
    caster_bitten: bool,
}

/// Eight held sent by a left click at a sedan 14 m off with its driver in it, at most 150 s: `calm` at
/// their own pace as before D-211's first addition, else berserk.
fn car_scene(calm: bool) -> CarRun {
    let mut g = crate::windows::tests::far(2);
    g.herd.calm = calm;
    // (player 0 at the wheel of a sedan at x 1000; player 1 casts from 12 m off)
    let slot = crate::windows::tests::at_wheel(&mut g, "sedan", Vec3::new(1000.0, 0.0, 0.0));
    crate::tests::smart::clear(&mut g);
    let car = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
    stand_at(&mut g, 1, car + Vec3::new(-14.0, 0.0, 12.0));
    ready(&mut g, 1);
    let c = car + Vec3::new(-14.0, 0.0, 0.0);
    // (facing away from the car: they do not see the driver until they are sent)
    let herd = ring_facing(&mut g, c, 8, 2.0, false, c + Vec3::new(-10.0, 0.0, 0.0));
    steps(&mut g, 60);
    let why = cast(&mut g, 1, c);
    let held = herd.iter().filter(|s| g.herd.holds(**s)).count();
    left(&mut g, 1, &[], car + Vec3::Y * 0.6);
    let order = herd
        .iter()
        .find_map(|s| g.herd.held.get(s).map(|h| h.order));
    let falls_of = |g: &Game| -> u32 {
        herd.iter()
            .filter_map(|s| index_of(g, *s))
            .filter_map(|z| g.zombies[z].brain.as_ref().map(|b| b.falls))
            .sum()
    };
    let falls0 = falls_of(&g);
    let t0 = g.tick;
    let (mut first_blow, mut broke, mut bitten) = (None, None, None);
    let log0 = g.windows.log.len();
    let mut arrived: Vec<Option<f32>> = vec![None; herd.len()];
    for _ in 0..(150.0 / DT) as u32 {
        g.step();
        let t = (g.tick - t0) as f32 * DT;
        for (i, s) in herd.iter().enumerate() {
            if arrived[i].is_none()
                && pelvis(&g, *s)
                    .and_then(|p| off_car(&g, slot, p))
                    .is_some_and(|d| d < AT_CAR)
            {
                arrived[i] = Some(t);
            }
        }
        if first_blow.is_none() && g.windows.log.len() > log0 {
            first_blow = Some(t);
        }
        if broke.is_none() && g.windows.log[log0..].iter().any(|b| b.broke) {
            broke = Some(t);
        }
        if g.injured(0) {
            bitten = Some(t);
            break;
        }
    }
    let broken: Vec<String> = g.windows.log[log0..]
        .iter()
        .filter(|b| b.broke)
        .map(|b| match b.glass {
            crate::windows::Glass::Panel(i) => g.vehs[slot]
                .built
                .panels
                .get(i)
                .map_or(format!("panel {i}"), |p| p.id.clone()),
            crate::windows::Glass::Hull(i) => format!("hull {i}"),
        })
        .collect();
    println!("HERD the glass broken: {broken:?}");
    CarRun {
        held,
        why,
        order,
        slot,
        arrived,
        first_blow,
        broke,
        bitten,
        falls: falls_of(&g).saturating_sub(falls0),
        caster_bitten: g.injured(1),
    }
}

/// D-211's first addition (the owner: "oh any zombie she controls (or players control) should move
/// quickly (berserk mode)"): held zombies are berserk, and a herd sent to a point gets there sooner
/// than at its own pace as before; at a car the same is measured and printed; their falls counted.
#[test]
fn held_zombies_are_berserk_and_get_there_sooner() {
    let (pc, pb) = (point_scene(true), point_scene(false));
    let median = |r: &PointRun| median_of(&r.there_at, 60.0);
    let (mc, mb) = (median(&pc), median(&pb));
    println!(
        "HERD BERSERK a point 20 m off: at their own pace there at {:?} s (median {mc:.2}), {} of 10 at 60 s, {} falls; berserk there at {:?} s (median {mb:.2}), {} of 10, {} falls",
        pc.there_at, pc.got, pc.falls, pb.there_at, pb.got, pb.falls
    );
    let (cc, cb) = (car_scene(true), car_scene(false));
    let (ac, ab) = (median_of(&cc.arrived, 150.0), median_of(&cb.arrived, 150.0));
    println!(
        "HERD BERSERK a sedan 14 m off: at their own pace at the car (within {AT_CAR} m of its outline) at {:?} s (median {ac:.2}), first blow {:?} s, broke {:?} s, bitten {:?} s, {} falls; berserk at the car at {:?} s (median {ab:.2}), first blow {:?} s, broke {:?} s, bitten {:?} s, {} falls",
        cc.arrived,
        cc.first_blow,
        cc.broke,
        cc.bitten,
        cc.falls,
        cb.arrived,
        cb.first_blow,
        cb.broke,
        cb.bitten,
        cb.falls
    );
    assert!(mb < mc, "berserk, the herd gets to the point sooner");
    // (at the car, measured and printed, not held to a bar: set off from a huddle facing away,
    // four of eight fell in their first steps and got up only after 20 to 40 s, so the median came
    // later than at their own pace; turning before running fell more, and walking while crowded did
    // worse at the point, both tried, D-211's first addition. Since the second, a fallen one walks
    // the rest of its order: here the window and the bite came far sooner than at their own pace,
    // but over three other turns of the rings (`herd_berserk_probe`, `HERD_SPIN`) neither the
    // arrival nor the bite was steadily sooner, so still no bar)
}

/// D-211's first addition (the owner: "there should be some feedback from smart zombies who resist,
/// like they shake their head or something"): a smart zombie that shakes the cast off shakes its
/// head on its own neck's motor, the head's turn about the chest measured; its caster is told
/// (`herd_shake`, with its serial and the caster's id); it falls no more often in the six seconds
/// after than the same scene without the shake.
#[test]
fn a_smart_zombie_that_resists_shakes_its_head() {
    let run = |off: bool| {
        let mut g = floor(1);
        g.herd.shake_off = off;
        stand_at(&mut g, 0, AT);
        ready(&mut g, 0);
        let c = AT + Vec3::new(0.0, 0.0, -14.0);
        let smart = ring_of(&mut g, c, 12, 2.0, true);
        steps(&mut g, 60);
        aim(&mut g, 0, c);
        g.step();
        g.events.clear();
        left(&mut g, 0, &[], c);
        let id = g.players[0].id;
        let told: Vec<u64> = g
            .events
            .iter()
            .filter(|e| e["k"] == "herd_shake" && e["by"] == id)
            .filter_map(|e| e["z"].as_u64())
            .collect();
        let shook: Vec<u64> = smart
            .iter()
            .copied()
            .filter(|s| !g.herd.holds(*s))
            .collect();
        let falls_of = |g: &Game, list: &[u64]| -> u32 {
            list.iter()
                .filter_map(|s| index_of(g, *s))
                .filter_map(|z| g.zombies[z].brain.as_ref().map(|b| b.falls))
                .sum()
        };
        let falls0 = falls_of(&g, &shook);
        // the head's turn about the chest's up (its twist), each tick for 1.2 s
        let twist = |g: &Game, s: u64| -> Option<f32> {
            let z = index_of(g, s)?;
            let st = State::read(&g.world, &g.zombies[z].body);
            let q = st.rot[h::CHEST].inverse() * st.rot[h::HEAD];
            Some(2.0 * q.y.atan2(q.w))
        };
        let mut span: Vec<(f32, f32)> = vec![(f32::MAX, f32::MIN); smart.len()];
        for _ in 0..(1.2 / DT) as u32 {
            g.step();
            for (i, s) in smart.iter().enumerate() {
                if let Some(t) = twist(&g, *s) {
                    span[i] = (span[i].0.min(t), span[i].1.max(t));
                }
            }
        }
        steps(&mut g, ((6.0 - 1.2) / DT) as u64);
        let falls = falls_of(&g, &shook) - falls0;
        let swing: Vec<(bool, f32)> = smart
            .iter()
            .enumerate()
            .map(|(i, s)| {
                (
                    shook.contains(s),
                    ((span[i].1 - span[i].0).to_degrees() * 10.0).round() / 10.0,
                )
            })
            .collect();
        (shook, told, swing, falls)
    };
    let (shook, told, swing, falls) = run(false);
    let (shook_off, _, swing_off, falls_off) = run(true);
    let of = |w: &[(bool, f32)], k: bool| -> Vec<f32> {
        w.iter().filter(|x| x.0 == k).map(|x| x.1).collect()
    };
    println!(
        "HERD SHAKE twelve smart, one cast: {} shook it off ({:?}), told {:?}; the head's swing about the chest in the 1.2 s after (degrees, peak to peak): those who shook {:?}, those taken {:?}; falls of those who shook in 6 s: {falls}; the same scene without the shake: {} shook it off, swings {:?}, falls {falls_off}",
        shook.len(),
        shook,
        told,
        of(&swing, true),
        of(&swing, false),
        shook_off.len(),
        of(&swing_off, true)
    );
    assert!(!shook.is_empty(), "some shook it off");
    assert_eq!(shook, shook_off, "the same ones shook it off");
    let mut told_sorted = told.clone();
    told_sorted.sort();
    assert_eq!(
        told_sorted, shook,
        "each one that shook it off told to its caster"
    );
    let min_shake = of(&swing, true).into_iter().fold(f32::MAX, f32::min);
    let max_still = of(&swing_off, true).into_iter().fold(0.0, f32::max);
    assert!(
        min_shake > max_still,
        "every head that shook turned more than any without the shake"
    );
    assert!(falls <= falls_off, "the shake knocks none over");
}

/// D-211 (the owner, 2026-12-02: "big herds, no fade"): a herd is held however long and however far
/// from its caster: five held 150 s with their caster 130 m off are all still held; let go when the
/// caster leaves.
#[test]
fn a_herd_is_held_however_long_and_far() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT);
    ready(&mut g, 0);
    let c = AT + Vec3::new(0.0, 0.0, -10.0);
    let herd = ring_of(&mut g, c, 5, 2.0, false);
    steps(&mut g, 60);
    assert!(cast(&mut g, 0, c).is_none());
    stand_at(&mut g, 0, c + Vec3::new(0.0, 0.0, 130.0));
    let far = (feet(&g, 0) - c).with_y(0.0).length();
    steps(&mut g, (150.0 / DT) as u64);
    let kept = herd.iter().filter(|s| g.herd.holds(**s)).count();
    let alive = herd.iter().filter(|s| index_of(&g, **s).is_some()).count();
    let id = g.players[0].id;
    g.leave(id);
    steps(&mut g, 2);
    let after = herd.iter().filter(|s| g.herd.holds(**s)).count();
    let why: Vec<&str> = g.herd.gone.iter().map(|x| x.2).collect();
    println!(
        "HERD five held, their caster {far:.0} m off for 150 s: {kept} still held ({alive} standing); the caster gone: {after} held, let go {why:?}"
    );
    assert_eq!(kept, alive);
    assert!(alive >= 4);
    assert_eq!(after, 0);
    assert!(why.iter().all(|w| *w == "its caster left"));
}

/// D-211: two casters' herds stay apart: each takes its own; a cast on another's takes them over
/// (the owner, 2026-12-02: "yes because they have no masters, will take commands from anyone") and
/// a cast back takes them back; an order moves only the giver's own; each caster stands in their
/// own herd unbitten, and one sent at the other caster bites them.
#[test]
fn two_casters_herds_stay_apart() {
    let mut g = floor(2);
    let (pa, pb) = (AT, AT + Vec3::new(20.0, 0.0, 0.0));
    stand_at(&mut g, 0, pa);
    stand_at(&mut g, 1, pb);
    ready(&mut g, 0);
    ready(&mut g, 1);
    let (ca, cb) = (
        pa + Vec3::new(0.0, 0.0, -10.0),
        pb + Vec3::new(0.0, 0.0, -10.0),
    );
    let ha = ring_of(&mut g, ca, 5, 2.0, false);
    let hb = ring_of(&mut g, cb, 5, 2.0, false);
    steps(&mut g, 60);
    assert!(cast(&mut g, 0, ca).is_none());
    assert!(cast(&mut g, 1, cb).is_none());
    let (na, nb) = (g.players[0].name.clone(), g.players[1].name.clone());
    let a_ok = ha.iter().all(|s| held_by(&g, *s) == Some(na.clone()));
    let b_ok = hb.iter().all(|s| held_by(&g, *s) == Some(nb.clone()));
    // B casting at A's herd takes it over; A casting back takes it back
    let why = cast(&mut g, 1, ca);
    let taken_over = ha
        .iter()
        .filter(|s| held_by(&g, **s) == Some(nb.clone()))
        .count();
    let back = cast(&mut g, 0, ca);
    let still = ha.iter().all(|s| held_by(&g, *s) == Some(na.clone()));
    // A's order (all of A's, and a serial of B's asked for too) moves only A's
    let b_was: Vec<Order> = hb.iter().map(|s| g.herd.held[s].order).collect();
    let mut ask: Vec<u64> = ha.clone();
    ask.push(hb[0]);
    // (a metre before A: the server's order, as a left click there would be "follow me")
    order_at(&mut g, 0, &ask, pa + Vec3::new(0.0, 0.0, -1.0));
    let a_go = ha
        .iter()
        .all(|s| matches!(g.herd.held[s].order, Order::Go(_)));
    let b_free = hb
        .iter()
        .zip(&b_was)
        .all(|(s, o)| g.herd.held[s].order == *o && matches!(o, Order::Go(_)));
    // B's herd to B too: each caster among their own for 25 s
    order_at(&mut g, 1, &[], pb + Vec3::new(0.0, 0.0, -1.0));
    let mut near_a = f32::INFINITY;
    for _ in 0..(25.0 / DT) as u32 {
        g.step();
        for s in &ha {
            if let Some(p) = pelvis(&g, *s) {
                near_a = near_a.min((p - feet(&g, 0)).with_y(0.0).length());
            }
        }
    }
    let (bit_a, bit_b) = (g.injured(0), g.injured(1));
    // A's herd sent at B
    let t0 = g.tick;
    // (A steps aside to where one of her own does not stand in her way to B's chest, if one does:
    // a click on one of your own is a "go" to it)
    let b_chest = feet(&g, 1) + Vec3::Y * 1.2;
    let pa0 = feet(&g, 0);
    for off in [0.0, 1.5, -1.5, 3.0, -3.0] {
        if off != 0.0 {
            stand_at(&mut g, 0, pa0 + Vec3::new(0.0, 0.05, off));
        }
        let e = eye(&g, 0);
        if matches!(
            g.herd_click(0, e, (b_chest - e).normalize()),
            Some(Order::Attack(Aim::Player(_)))
        ) {
            break;
        }
    }
    println!(
        "HERD the click at B meets {:?} (A stepped {:.1} m aside); A's herd at {:?}, B at {:?}",
        g.herd_click(0, eye(&g, 0), (b_chest - eye(&g, 0)).normalize()),
        (feet(&g, 0) - pa0).with_y(0.0).length(),
        ha.iter()
            .map(|s| pelvis(&g, *s).map(|p| p.to_array().map(|v| (v * 10.0).round() / 10.0)))
            .collect::<Vec<_>>(),
        feet(&g, 1)
    );
    // (the server's order: B stands among B's herd, so A's left click there would cast on it
    // and take it over, D-211's first addition)
    order_at(&mut g, 0, &[], b_chest);
    let at_b = g.herd.held[&ha[0]].order;
    let mut b_bitten = None;
    for _ in 0..(60.0 / DT) as u32 {
        g.step();
        if g.injured(1) {
            b_bitten = Some((g.tick - t0) as f32 * DT);
            break;
        }
    }
    println!(
        "HERD two casters: A's five A's {a_ok}, B's five B's {b_ok}; B cast at A's herd ({why:?}): {taken_over} of 5 B's, A cast back ({back:?}): all A's again {still}; A's order moved A's {a_go}, B's left standing their ground {b_free}; among their own 25 s (A's nearest {near_a:.2} m): A bitten {bit_a}, B bitten {bit_b}; A's herd sent at B ({at_b:?}): B bitten {b_bitten:?} s, A bitten {}",
        g.injured(0)
    );
    assert!(a_ok && b_ok && still && a_go && b_free);
    assert!(why.is_none() && back.is_none() && taken_over == 5);
    assert!(near_a < 2.5, "A's herd came close round A");
    assert!(!bit_a && !bit_b, "each spared by their own");
    assert_eq!(at_b, Order::Attack(Aim::Player(g.players[1].id)));
    assert!(b_bitten.is_some() && !g.injured(0));
}

/// D-211: the world where nobody casts it: every zombie's pelvis after 20 s of a horde at a player
/// in the town, hashed (`herd_quiet_world_print`, run the same on the branch before to compare); and
/// nothing of the herd's is made or sent.
#[test]
fn nobody_casting_it_leaves_the_world_as_it_was() {
    let (g, hash) = quiet_world();
    println!(
        "HERD QUIET {hash:016x}: {} zombies, herd goals {}",
        g.zombies.len(),
        g.herd.goals.len()
    );
    assert!(g.herd.held.is_empty() && g.herd.goals.is_empty() && g.herd.owners.is_empty());
}

/// The town of seed 1987 with its horde and a player in the street, 1200 steps: a hash of every
/// zombie's pelvis to the bit.
fn quiet_world() -> (Game, u64) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    g.to_the_street(0);
    for _ in 0..1200 {
        g.step();
    }
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for z in &g.zombies {
        if let Some((p, _)) = pose(&g.world, z.body.parts[h::PELVIS]) {
            for v in [p.x, p.y, p.z] {
                hash ^= v.to_bits() as u64;
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    (g, hash)
}

/// The cost of a herd of 20 a step (D-211): the town of seed 1987 with its horde, one player in the
/// street, 20 city zombies set down 30 to 48 m round them; free (hunting the player), then held by
/// them and sent to and fro 20 m: the process's CPU a step over 10 s, and the herd's own work.
#[test]
#[ignore = "a measure: cargo test -p play --release herd_step_cost -- --ignored --nocapture"]
fn herd_step_cost() {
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
    let sizes: Vec<usize> = std::env::var("HERD_SIZES")
        .unwrap_or("20,40,60".into())
        .split(',')
        .filter_map(|x| x.trim().parse().ok())
        .collect();
    for (n, held) in sizes.iter().flat_map(|&n| [(n, false), (n, true)]) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        drop(rx);
        g.join(tx);
        g.to_the_street(0);
        g.step();
        let me = feet(&g, 0);
        let mut spots: Vec<Vec3> = Vec::new();
        'out: for r in [30.0f32, 34.0, 38.0, 42.0, 46.0, 50.0, 54.0] {
            for a72 in 0..72 {
                if spots.len() >= n {
                    break 'out;
                }
                let a = a72 as f32 * std::f32::consts::TAU / 72.0;
                let p = me + Vec3::new(r * a.sin(), 0.0, r * a.cos());
                let p = p.with_y(g.floor_at(p.x, p.z, me.y + 3.0));
                if spots.iter().any(|q| q.distance(p) < 2.0) || !g.zombie_room(p + Vec3::Y * 0.03) {
                    continue;
                }
                spots.push(p);
            }
        }
        let mut serials = Vec::new();
        for p in &spots {
            serials.push(zombie(&mut g, *p + Vec3::Y * 0.03, me, false));
        }
        steps(&mut g, 60);
        if held {
            // (taken as a cast takes them, and sent where the player stands; the wand in hand, or
            // they are let go)
            g.give_wand(0, Tool::Spell);
            let tick = g.tick;
            let (name, id) = (g.players[0].name.clone(), g.players[0].id);
            for (i, s) in serials.iter().enumerate() {
                g.herd.held.insert(
                    *s,
                    crate::herd::Held {
                        by: name.clone(),
                        id,
                        since: tick,
                        smart: false,
                        order: Order::Free,
                        slot: i as u32,
                        off: Vec3::ZERO,
                        wild: 0.2,
                        rolled: 0,
                        distracted: 0,
                        maul: None,
                    },
                );
            }
        }
        steps(&mut g, 90);
        let (t0, c0) = (Instant::now(), cpu());
        let ns0 = crate::herd::cost_taken();
        for i in 0..600u32 {
            if held && i % 300 == 0 {
                let to = me
                    + if i % 600 == 0 {
                        Vec3::new(0.0, 0.0, 0.0)
                    } else {
                        Vec3::new(20.0, 0.0, 0.0)
                    };
                for (j, s) in serials.iter().enumerate() {
                    if let Some(h) = g.herd.held.get_mut(s) {
                        h.order = Order::Go(to);
                        h.slot = j as u32;
                    }
                }
            }
            g.step();
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / 600.0;
        let cpu_ms = (cpu() - c0) / 600.0;
        let (herd_us, _) = crate::herd::cost_taken();
        let _ = ns0;
        println!(
            "HERD COST {} of {n} zombies {}: {ms:.2} ms a step, {cpu_ms:.2} ms of CPU (all threads); the herd's own work {herd_us:.1} µs a step; {} held at the end",
            spots.len(),
            if held {
                "held and sent to and fro"
            } else {
                "free"
            },
            g.herd.held.len()
        );
    }
}

/// A probe: the herd sent to a point, what befalls each (`HERD_PROBE=1`).
#[test]
#[ignore = "a probe"]
fn herd_go_probe() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT);
    ready(&mut g, 0);
    let c = AT + Vec3::new(0.0, 0.0, -10.0);
    let herd = ring_of(&mut g, c, 10, 2.0, false);
    steps(&mut g, 60);
    assert!(cast(&mut g, 0, c).is_none());
    let to = AT + Vec3::new(20.0, 0.0, -10.0);
    order_at(&mut g, 0, &[], to);
    println!(
        "orders {:?}",
        herd.iter()
            .map(|s| g.herd.held.get(s).map(|h| h.order))
            .collect::<Vec<_>>()
    );
    let mut alive: Vec<bool> = vec![true; herd.len()];
    for t in 0..(40.0 / DT) as u32 {
        g.events.clear();
        g.step();
        for (i, s) in herd.iter().enumerate() {
            let z = index_of(&g, *s);
            let live = z.is_some_and(|z| g.zombies[z].brain.is_some());
            if alive[i] && !live {
                alive[i] = false;
                let ev: Vec<String> = g
                    .events
                    .iter()
                    .map(|e| e.to_string())
                    .filter(|e| e.len() < 300)
                    .collect();
                println!(
                    "{:.2} s zombie {s} died; held {:?}; events {:?}",
                    t as f32 * DT,
                    g.herd.held.get(s).map(|h| h.order),
                    ev
                );
            }
        }
        if t % 300 == 0 {
            let d: Vec<String> = herd
                .iter()
                .map(|s| {
                    pelvis(&g, *s).map_or("-".into(), |p| {
                        format!("{:.1}", (p - to).with_y(0.0).length())
                    })
                })
                .collect();
            let goals: usize = g.herd.goals.iter().filter(|x| x.is_some()).count();
            println!("{:.0} s: dist {:?}, goals {goals}", t as f32 * DT, d);
            for s in &herd {
                if let Some(z) = index_of(&g, *s) {
                    let zz = &g.zombies[z];
                    let br = zz.brain.as_ref();
                    let h = g.herd.held.get(s);
                    println!(
                        "  z{s}: want {:?} now {:?} wish {:?} falls {:?} goal {:?} eyes {:?} heard {:?} distracted {:?} settle {} stunned {}",
                        br.map(|b| b.want),
                        br.map(|b| b.now),
                        br.map(|b| b.wish),
                        br.map(|b| b.falls),
                        g.herd.goal(z).map(|g| g.to),
                        zz.eyes.on.map(|o| o.k),
                        zz.wits.heard.map(|w| w.at),
                        h.map(|h| h.distracted.saturating_sub(g.tick)),
                        zz.settle,
                        zz.stunned
                    );
                }
            }
        }
    }
}

/// A probe: a herd sent at a sedan its driver sits in, what goes on each 2 s.
#[test]
#[ignore = "a probe"]
fn herd_car_probe() {
    let mut g = crate::windows::tests::far(2);
    let slot = crate::windows::tests::at_wheel(&mut g, "sedan", Vec3::new(1000.0, 0.0, 0.0));
    crate::tests::smart::clear(&mut g);
    let car = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
    stand_at(&mut g, 1, car + Vec3::new(-14.0, 0.0, 12.0));
    ready(&mut g, 1);
    let c = car + Vec3::new(-14.0, 0.0, 0.0);
    let n: usize = std::env::var("HERD_N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8);
    let herd = ring_facing(&mut g, c, n, 2.0, false, c + Vec3::new(-10.0, 0.0, 0.0));
    g.herd.calm = std::env::var("HERD_CALM").is_ok_and(|v| !v.is_empty());
    steps(&mut g, 60);
    let _ = cast(&mut g, 1, c);
    left(&mut g, 1, &[], car + Vec3::Y * 0.6);
    let t0 = g.tick;
    for _ in 0..(60.0 / DT) as u32 {
        g.step();
        if (g.tick - t0) % 120 == 0 {
            let cp = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
            let v = g
                .world
                .body(g.vehs[slot].built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
            let jobs: Vec<String> = g
                .windows
                .jobs
                .values()
                .map(|j| format!("{:?}", j.phase))
                .collect();
            let d: Vec<String> = herd
                .iter()
                .map(|s| match index_of(&g, *s) {
                    Some(z) => {
                        let zz = &g.zombies[z];
                        let p = pose(&g.world, zz.body.parts[h::PELVIS]).unwrap().0;
                        let goal = g.herd.goal(z);
                        format!(
                            "{:.1}/{:.1}{}{}{}",
                            (p - cp).with_y(0.0).length(),
                            off_car(&g, slot, p).unwrap_or(-1.0),
                            match goal {
                                Some(gl) if gl.run => "R",
                                Some(_) => "W",
                                None => "",
                            },
                            if zz.eyes.on.is_some() { "e" } else { "" },
                            zz.brain.as_ref().map_or("x".into(), |b| match b.now {
                                brain::Now::Skill => format!("f{}", b.falls),
                                brain::Now::Down => format!("D{}", b.falls),
                                brain::Now::GettingUp => format!("G{}", b.falls),
                            })
                        )
                    }
                    None => "-".into(),
                })
                .collect();
            let blows = g.windows.log.len();
            println!(
                "{:.0} s: car moved {:.2} m, {v:.2} m/s; jobs {jobs:?}; blows {blows}; zombies {d:?}; bitten {}",
                (g.tick - t0) as f32 * DT,
                (cp - car).length(),
                g.injured(0)
            );
        }
    }
}

/// D-211: "follow me" (the double click since D-211's second addition): five held, told to follow,
/// trail their caster as they walk 20 m off, and come round them; a zombie sent at another zombie
/// tears it apart. The scene at four turns of the ring (its own, 0.37 rad, and 1.1, 2.0 and 2.9:
/// how many come after their caster hangs on where each stands, D-211's second addition): at least
/// 12 of the 20 within 10 m of their caster (the 3 of 5 the scene held alone), the maul at its own.
#[test]
fn a_herd_follows_and_mauls() {
    let turns = [0.37, 1.1, 2.0, 2.9];
    let runs: Vec<FollowRun> = turns.iter().map(|t| follow_scene(*t)).collect();
    for (t, r) in turns.iter().zip(&runs) {
        println!(
            "HERD turned {t}: five told to follow ({:?}), their caster walked {:.1} m: each {:?} m from them 25 s on; sent at a free zombie (at it {}): first part torn {:?} s, torn {:?}",
            r.follow, r.walked, r.near, r.at_it, r.torn, r.parts
        );
    }
    let within: usize = runs
        .iter()
        .map(|r| r.near.iter().filter(|d| **d < 10.0).count())
        .sum();
    println!("HERD FOLLOW over the four turns: {within} of 20 within 10 m of their caster 25 s on");
    for r in &runs {
        assert_eq!(r.follow, Order::Follow);
        assert!(r.walked > 12.0);
    }
    assert!(
        within >= 12,
        "most came after their caster (from about 8 m behind; one that falls running is a while getting up)"
    );
    assert!(runs[0].at_it, "sent at the free zombie");
    assert!(runs[0].torn.is_some(), "it was torn apart");
}

/// What became of a herd told to follow and then sent at a free zombie (`follow_scene`).
struct FollowRun {
    follow: Order,
    walked: f32,
    near: Vec<f32>,
    at_it: bool,
    torn: Option<f32>,
    parts: Vec<&'static str>,
}

/// Five held, the rings turned `turn` rad, told to follow by the double click's message while their
/// caster walks east 20 m over 8 s and stands 25 s; then all five sent at a free zombie 34 m off, 60 s.
fn follow_scene(turn: f32) -> FollowRun {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT);
    ready(&mut g, 0);
    let c = AT + Vec3::new(0.0, 0.0, -8.0);
    let herd = ring_turned(
        &mut g,
        c,
        5,
        2.0,
        false,
        c + Vec3::new(0.0, 0.0, 10.0),
        turn,
    );
    // (one more, free, 12 m to the side: what they will maul)
    let prey = zombie(
        &mut g,
        AT + Vec3::new(-14.0, 0.0, -8.0),
        AT + Vec3::new(-24.0, 0.0, -8.0),
        false,
    );
    steps(&mut g, 60);
    assert!(cast(&mut g, 0, c).is_none());
    let id = g.players[0].id;
    // ("follow me": the page's double click, D-211's second addition, the owner's "double left
    // click to follow")
    g.herd_order(id, &[], None, true);
    let follow = g.herd.held[&herd[0]].order;
    // the caster walks east 20 m over 8 s, then stands
    let yaw = (-1.0f32).atan2(0.0);
    for _ in 0..(8.0 / DT) as u32 {
        g.players[0].input.yaw = yaw;
        g.players[0].input.f = 0.55;
        g.step();
    }
    g.players[0].input.f = 0.0;
    steps(&mut g, (25.0 / DT) as u64);
    let me = feet(&g, 0);
    let walked = (me - AT).with_y(0.0).length();
    let near: Vec<f32> = herd
        .iter()
        .filter_map(|s| pelvis(&g, *s))
        .map(|p| ((p - me).with_y(0.0).length() * 10.0).round() / 10.0)
        .collect();
    // the maul: all five sent at the free one (a left click on it: beyond the cast's reach)
    let p = pelvis(&g, prey).unwrap();
    left(&mut g, 0, &[], p);
    let at_it =
        g.herd.held.get(&herd[0]).map(|h| h.order) == Some(Order::Attack(Aim::Zombie(prey)));
    let t0 = g.tick;
    let mut torn = None;
    for _ in 0..(60.0 / DT) as u32 {
        g.step();
        if torn.is_none() && g.herd.torn.iter().any(|t| t.2 == prey) {
            torn = Some((g.tick - t0) as f32 * DT);
        }
    }
    let parts: Vec<&str> = g
        .herd
        .torn
        .iter()
        .filter(|t| t.2 == prey)
        .map(|t| h::PARTS[t.3].name)
        .collect();
    FollowRun {
        follow,
        walked,
        near,
        at_it,
        torn,
        parts,
    }
}

/// Player `k`'s double click as the page sends it (D-211's second addition): on one of theirs
/// (`release`), that one let go; elsewhere, "follow me".
fn double(g: &mut Game, k: usize, on: Option<u64>) {
    let id = g.players[k].id;
    match on {
        Some(s) => g.herd_let_go(id, &[s]),
        None => g.herd_order(id, &[], None, true),
    }
}

/// D-211's second addition (the owner: "1 double left click to follow", "3 double click to release
/// robot"): a left click on the ground at your own feet sends the herd there, no longer "follow me";
/// the double click has them follow; a double click on one of yours lets that one go and no other;
/// someone else's double click on it, or one naming none, lets none go.
#[test]
fn a_double_click_follows_and_on_one_of_yours_lets_it_go() {
    let mut g = floor(2);
    stand_at(&mut g, 0, AT);
    stand_at(&mut g, 1, AT + Vec3::new(30.0, 0.0, 0.0));
    ready(&mut g, 0);
    ready(&mut g, 1);
    let c = AT + Vec3::new(0.0, 0.0, -8.0);
    let herd = ring_facing(&mut g, c, 4, 2.0, false, c + Vec3::new(0.0, 0.0, 10.0));
    steps(&mut g, 60);
    assert!(cast(&mut g, 0, c).is_none());
    let held0 = herd.iter().filter(|s| g.herd.holds(**s)).count();
    // a left click at their own feet: sent there
    let at_feet = feet(&g, 0) + Vec3::new(1.0, 0.0, 0.5);
    left(&mut g, 0, &[], at_feet);
    let clicked: Vec<Order> = herd.iter().map(|s| g.herd.held[s].order).collect();
    // the double click on the ground: follow me
    double(&mut g, 0, None);
    let followed: Vec<Order> = herd.iter().map(|s| g.herd.held[s].order).collect();
    // B's double click on A's first, and one naming none: none let go
    let id1 = g.players[1].id;
    g.herd_let_go(id1, &[herd[0]]);
    let id0 = g.players[0].id;
    g.herd_let_go(id0, &[]);
    let after_others = herd.iter().filter(|s| g.herd.holds(**s)).count();
    // A's double click on her first: it alone let go
    g.events.clear();
    double(&mut g, 0, Some(herd[0]));
    g.step();
    let left_held: Vec<bool> = herd.iter().map(|s| g.herd.holds(*s)).collect();
    let why = g.herd.gone.iter().find(|x| x.1 == herd[0]).map(|x| x.2);
    let sound = g
        .events
        .iter()
        .any(|e| e["k"] == "herd_release" && e["z"] == herd[0]);
    println!(
        "HERD DOUBLE held {held0}; a click at the caster's feet: {clicked:?}; the double click: {followed:?}; B's on A's and one naming none: {after_others} still held; A's on her first: held {left_held:?}, why {why:?}, its sound {sound}"
    );
    assert_eq!(held0, 4);
    assert!(
        clicked.iter().all(|o| matches!(o, Order::Go(_))),
        "a click at your feet sends them there"
    );
    assert!(followed.iter().all(|o| *o == Order::Follow));
    assert_eq!(
        after_others, 4,
        "nobody else lets yours go, and none named lets none go"
    );
    assert_eq!(left_held, vec![false, true, true, true]);
    assert_eq!(why, Some("let go by its caster"));
    assert!(sound);
}

/// D-211's second addition (the owner: "5 berserk zombies who fall down get up no longer berserk"):
/// a held zombie running to its point, knocked down, gets up and walks the rest of the way; a new
/// order makes it berserk again.
#[test]
fn a_berserk_zombie_that_falls_gets_up_walking() {
    let mut g = floor(1);
    stand_at(&mut g, 0, AT);
    ready(&mut g, 0);
    let c = AT + Vec3::new(0.0, 0.0, -8.0);
    let z = zombie(&mut g, c, c + Vec3::new(10.0, 0.0, 0.0), false);
    steps(&mut g, 60);
    assert!(cast(&mut g, 0, c).is_none());
    let to = c + Vec3::new(40.0, 0.0, 0.0);
    left(&mut g, 0, &[], to);
    let want = |g: &Game| {
        index_of(g, z)
            .and_then(|i| g.zombies[i].brain.as_ref())
            .map(|b| (b.want, b.now, b.falls))
    };
    // running before the fall
    let mut ran = 0;
    for _ in 0..(3.0 / DT) as u32 {
        g.step();
        if want(&g).is_some_and(|w| w.0 == Gait::Run) {
            ran += 1;
        }
    }
    let falls0 = want(&g).map_or(0, |w| w.2);
    let berserk0 = g.herd.berserk_held(index_of(&g, z).unwrap(), z);
    // knocked down: a shove at its chest across its way, again each second till it falls
    let mut shoves = 0;
    let mut t = 0;
    while want(&g).is_some_and(|w| w.2 == falls0) && shoves < 6 {
        if t % 60 == 0 {
            shoves += 1;
            let i = index_of(&g, z).unwrap();
            let chest = g.zombies[i].body.parts[h::CHEST];
            if let Ok(mut b) = g.world.body_mut(chest) {
                let _ = b.add_impulse(oxijolt::Vec3::new(0.0, 0.0, 200.0));
            }
        }
        g.step();
        t += 1;
    }
    let fell = want(&g).is_some_and(|w| w.2 > falls0);
    // up again: its gait until it is there or 20 s
    let mut up_at = None;
    let (mut walk, mut run) = (0, 0);
    for i in 0..(40.0 / DT) as u32 {
        g.step();
        let Some((w, now, _)) = want(&g) else { break };
        if now != brain::Now::Skill {
            continue;
        }
        up_at.get_or_insert(i as f32 * DT);
        if up_at.is_some_and(|u| i as f32 * DT > u + 20.0) {
            break;
        }
        if pelvis(&g, z).is_some_and(|p| (p - to).with_y(0.0).length() < THERE + 1.0) {
            break;
        }
        match w {
            Gait::Run => run += 1,
            Gait::Walk => walk += 1,
            _ => {}
        }
    }
    let berserk1 = g.herd.berserk_held(index_of(&g, z).unwrap(), z);
    let fell_flag = g.herd.fell(z);
    // a new order: berserk again
    left(&mut g, 0, &[], c);
    g.step();
    let berserk2 = g.herd.berserk_held(index_of(&g, z).unwrap(), z);
    let falls2 = want(&g).map_or(0, |w| w.2);
    let mut ran2 = 0;
    for _ in 0..(3.0 / DT) as u32 {
        g.step();
        if want(&g).is_some_and(|w| w.0 == Gait::Run) {
            ran2 += 1;
        }
    }
    let fell2 = want(&g).map_or(0, |w| w.2) - falls2;
    println!(
        "HERD FALL running before the fall {:.2} s of 3 (berserk {berserk0}); {shoves} shoves, fell {fell}; up {up_at:?} s after, then walking {:.2} s, running {:.2} s (berserk {berserk1}, fell {fell_flag}); a new order: berserk {berserk2}, running {:.2} s of the 3 after, falls {fell2}",
        ran as f32 * DT,
        walk as f32 * DT,
        run as f32 * DT,
        ran2 as f32 * DT
    );
    assert!(berserk0 && ran > 0, "running, berserk, before the fall");
    assert!(fell, "knocked down");
    assert!(up_at.is_some(), "it got up");
    assert!(
        walk > 0 && run == 0,
        "walking the rest of the way, never running"
    );
    assert!(!berserk1 && fell_flag);
    assert!(berserk2 && ran2 > 0, "a new order, berserk again");
}

/// A probe (D-211's second addition): the 20 m point and the car scene, berserk (`HERD_CALM=1` at
/// their own pace), `HERD_WHICH` p, c or pc, the rings turned by `HERD_SPIN`.
#[test]
#[ignore = "a probe"]
fn herd_berserk_probe() {
    let which = std::env::var("HERD_WHICH")
        .ok()
        .filter(|w| !w.is_empty())
        .unwrap_or_else(|| "pc".into());
    let calm = std::env::var("HERD_CALM").is_ok_and(|v| !v.is_empty());
    if which.contains('p') {
        let pb = point_scene(calm);
        println!(
            "PROBE point spin {} calm {calm}: there {:?} median {:.2}, {} of 10, {} falls",
            spin(),
            pb.there_at,
            median_of(&pb.there_at, 60.0),
            pb.got,
            pb.falls
        );
    }
    if which.contains('c') {
        let cb = car_scene(calm);
        println!(
            "PROBE car spin {} calm {calm}: arrived {:?} median {:.2}, first blow {:?}, broke {:?}, bitten {:?}, {} falls",
            spin(),
            cb.arrived,
            median_of(&cb.arrived, 150.0),
            cb.first_blow,
            cb.broke,
            cb.bitten,
            cb.falls
        );
    }
}
