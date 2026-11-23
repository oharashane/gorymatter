//! A zombie's bite is contact (D-185): its head on your body for the hold, never a distance. The
//! scenes are on the far floor (`tests::smart::quiet`: the town's horde taken away), the sun up
//! where it should see from afar; `today` is the game before (a grab by distance).
//!
//!     cargo test -p play --release tests::bite -- --nocapture

use super::*;
use crate::spider::tests::AT;
use crate::tests::smart::{block, feet, pelvis, put, quiet, zombie};

const WALK: &str = "walk-16_15-kerb";

/// What one scene came to: the first contact, the bite (s), the head's gap to the body at the bite
/// and its least over the scene (m), whether it bit from low, the zombie's falls, whether it
/// lunged.
#[derive(Debug, Default, Clone)]
pub(crate) struct Came {
    pub(crate) touched: Option<f32>,
    pub(crate) bitten: Option<f32>,
    pub(crate) gap: Option<f32>,
    pub(crate) least: f32,
    pub(crate) low: Option<bool>,
    pub(crate) falls: u32,
    pub(crate) lunged: bool,
    pub(crate) held_most: f32,
    /// The last time its head touched them (s).
    pub(crate) last_touch: Option<f32>,
}

/// A far game with player 0 standing at `AT`, the bite as it ships or `today`'s.
pub(crate) fn scene(today: bool) -> Game {
    let mut g = quiet();
    g.bite.today = today;
    knobs(&mut g);
    put(&mut g, AT);
    g
}

/// The measures' knobs, when set: the lunge's most bend (`BITE_BEND`, degrees) and the stand-off
/// one held is drawn to (`BITE_PULL`, m).
fn knobs(g: &mut Game) {
    let knob = |k: &str| std::env::var(k).ok().and_then(|v| v.parse().ok());
    g.bite.bend = knob("BITE_BEND");
    g.bite.pull = knob("BITE_PULL");
}

/// Zombie `z`'s yaw facing from `at` toward `to`.
fn facing(at: Vec3, to: Vec3) -> f32 {
    let d = to - at;
    d.x.atan2(d.z)
}

/// Steps `secs`, `each` run before every step (keys), watching zombie `z` bite player 0.
pub(crate) fn watch(
    g: &mut Game,
    z: usize,
    secs: f32,
    mut each: impl FnMut(&mut Game, f32),
) -> Came {
    let mut c = Came {
        least: f32::MAX,
        ..Default::default()
    };
    let key = g.zombies[z].body.parts[h::PELVIS];
    for t in 0..(secs / DT) as u32 {
        let s = t as f32 * DT;
        each(g, s);
        g.step();
        let Some(zi) = g
            .zombies
            .iter()
            .position(|q| q.body.parts[h::PELVIS] == key)
        else {
            break;
        };
        if let Some(gap) = g.head_gap(zi, 0) {
            c.least = c.least.min(gap);
            if gap <= crate::bite::CONTACT {
                c.last_touch = Some(s);
            }
            if std::env::var("BITE_GAPS").is_ok() && gap < 0.3 {
                eprintln!(
                    "GAP {s:.2} s: {gap:.3} m, head {:.2}, feet {:.2}, yaw {:.2}, hands {:?}, holds {:?}, grips {}, lunges {:?}, grabbed {:.2}, falls {:?} now {:?}",
                    pose(&g.world, g.zombies[zi].body.parts[h::HEAD]).map_or(Vec3::NAN, |p| p.0),
                    feet(g).unwrap_or(Vec3::NAN),
                    g.players[0].input.yaw,
                    g.grip_gap(zi, 0).map(|x| (x * 1000.0).round() / 1000.0),
                    g.bite
                        .holds
                        .iter()
                        .map(|h| (h.held, h.player))
                        .collect::<Vec<_>>(),
                    g.bite.grips.len(),
                    g.bite.lunges.iter().map(|l| l.2).collect::<Vec<_>>(),
                    g.players[0].grabbed,
                    g.zombies[zi].brain.as_ref().map(|b| b.falls),
                    g.zombies[zi].brain.as_ref().map(|b| b.now)
                );
            }
        }
        if c.touched.is_none() && g.bite.holds.iter().any(|h| h.zombie == key) {
            c.touched = Some(s);
        }
        c.lunged |= g.bite.lunges.iter().any(|l| l.0 == key);
        c.held_most = c.held_most.max(g.players[0].grabbed);
        c.falls = g.zombies[zi].brain.as_ref().map_or(c.falls, |b| b.falls);
        if c.bitten.is_none() && g.events.iter().any(|e| e["k"] == "chomp") {
            c.bitten = Some(s);
            if let Some(l) = g.bite.log.last() {
                c.gap = Some(l.3);
                c.low = Some(l.5);
            } else {
                c.gap = g.head_gap(zi, 0);
            }
            break;
        }
    }
    c
}

/// A standing zombie `d` m in front of a player standing still.
pub(crate) fn standing(today: bool, d: f32, side: f32, face: bool) -> Came {
    let mut g = scene(today);
    let at = AT + Vec3::new(side.sin(), 0.0, side.cos()) * d;
    // (`face`: the player turned to face it, as one watching it come is; else as they start)
    if face {
        let to = at - AT;
        g.players[0].input.yaw = (-to.x).atan2(-to.z);
    }
    let z = zombie(&mut g, at, facing(at, AT), WALK);
    watch(&mut g, z, 15.0, |_, _| {})
}

/// A crawler (a thigh off: it crawls on what it has, D-55; with both off it lay still and never
/// came, `stuck`'s legless one) `d` m in front of a player standing still.
pub(crate) fn crawler(today: bool, d: f32) -> Came {
    let mut g = scene(today);
    let at = AT + Vec3::new(0.0, 0.0, d);
    let z = zombie(&mut g, at, facing(at, AT), WALK);
    g.cut_zombie(z, h::THIGH_L).expect("cut");
    let z = g.zombies.len() - 1;
    let z = (0..g.zombies.len())
        .min_by(|&a, &b| {
            (pelvis(&g, a) - at)
                .length()
                .total_cmp(&(pelvis(&g, b) - at).length())
        })
        .unwrap_or(z);
    let key = g.zombies[z].body.parts[h::PELVIS];
    watch(&mut g, z, 30.0, move |g, s| {
        if std::env::var("BITE_TRACE").is_ok() && (s * 60.0) as u32 % 60 == 0 {
            if let Some(q) = g.zombies.iter().find(|q| q.body.parts[h::PELVIS] == key) {
                let at = pose(&g.world, key).map_or(Vec3::ZERO, |p| p.0);
                eprintln!(
                    "CRAWL {s:.1} s: at {at:.2}, eyes {:?}, heard {:?}, want {:?} wish {:?}",
                    q.eyes.on.map(|o| o.at),
                    q.wits.heard.map(|h| h.at),
                    q.brain.as_ref().map(|b| b.want),
                    q.brain.as_ref().map(|b| b.wish)
                );
            }
        }
    })
}

/// A standing zombie in front of a player standing still, today's bite and the contact bite: it
/// lunges head first and bites once its head has been on them the hold, its head touching them at
/// the bite; today it bit with its head off them. From three ways, the player as they start (side
/// on to it) and turned to face it.
#[test]
fn a_standing_zombie_lunges_and_bites_after_the_hold() {
    let hold = {
        let g = scene(false);
        g.settings.get(settings::K::BiteAfter)
    };
    for (side, face) in [0.0f32, 0.8, -0.8]
        .into_iter()
        .flat_map(|s| [(s, false), (s, true)])
    {
        let was = standing(true, 2.5, side, face);
        let now = standing(false, 2.5, side, face);
        eprintln!("LUNGE side {side} facing {face}: today {was:?}; contact {now:?}");
        let (Some(t), Some(bit), Some(last)) = (now.touched, now.bitten, now.last_touch) else {
            panic!("no bite from {side} facing {face}: {now:?}");
        };
        // (its head touched them first, and again within the grace before the bite)
        assert!(now.lunged, "{now:?}");
        assert!(now.least <= crate::bite::CONTACT, "{now:?}");
        assert!(bit - last <= crate::bite::GRACE + DT, "{now:?}");
        assert!(bit - t >= hold - 2.0 * DT, "{now:?}");
    }
}

/// A crawler (a leg off) crawls to a player standing still and bites at their feet and legs: its head low on
/// them at the bite, touching.
#[test]
fn a_crawler_bites_at_your_feet() {
    let now = crawler(false, 2.0);
    eprintln!("CRAWLER: {now:?}");
    assert!(now.bitten.is_some(), "{now:?}");
    assert_eq!(now.low, Some(true), "{now:?}");
    assert!(now.least <= crate::bite::CONTACT, "{now:?}");
    assert!(
        now.bitten
            .zip(now.last_touch)
            .is_some_and(|(b, l)| b - l <= crate::bite::GRACE + DT),
        "{now:?}"
    );
}

/// Pulling away mid-hold (the owner, 2026-11-16: "yes fighting or running to break free"): its
/// head on them 0.6 s, the player runs off for a second and stands again: the hold went back to
/// nothing within the second, and the first contact did not bite.
#[test]
fn pulling_away_mid_hold_resets_it() {
    let hold = scene(false).settings.get(settings::K::BiteAfter);
    let mut g = scene(false);
    let at = AT + Vec3::new(0.0, 0.0, 2.5);
    let z = zombie(&mut g, at, facing(at, AT), WALK);
    let mut pulled: Option<f32> = None;
    let mut reset_at: Option<f32> = None;
    let mut held_before = 0.0f32;
    let c = watch(&mut g, z, 20.0, |g, s| {
        let p = &mut g.players[0];
        if pulled.is_none() && p.grabbed >= 0.6 {
            pulled = Some(s);
            held_before = p.grabbed;
        }
        // (away from it, along -z, at a run, for a second)
        let away = pulled.is_some_and(|t| s < t + 1.0);
        p.input.yaw = 0.0;
        p.input.f = if away { 1.0 } else { 0.0 };
        p.input.run = away;
        if pulled.is_some() && reset_at.is_none() && p.grabbed == 0.0 {
            reset_at = Some(s);
        }
    });
    eprintln!(
        "PULL: pulled at {pulled:?} s with its head on them {held_before:.2} s; the hold back to nothing at {reset_at:?} s; then {c:?}"
    );
    let (Some(p), Some(r)) = (pulled, reset_at) else {
        panic!("no contact to pull away from, or the hold never reset: {c:?}");
    };
    assert!(held_before < hold);
    assert!(r > p && r <= p + 1.0, "{c:?}");
    assert!(c.bitten.is_none_or(|b| b > r), "{c:?}");
}

/// Fighting breaks the hold (the owner, 2026-11-16: "yes fighting or running to break free"):
/// held, its head on them 0.6 s, the player strikes it, once with a fist (`knock`, as a punch
/// lands) and once with the sword (`strike`): its hold is gone the next tick, it holds nobody for
/// `bite::SHAKEN`, and nobody is bitten in that time.
#[test]
fn fighting_breaks_the_hold() {
    let shaken = (crate::bite::SHAKEN / DT) as u32;
    for how in ["fist", "sword"] {
        let mut g = scene(false);
        let at = AT + Vec3::new(0.0, 0.0, 2.5);
        let z = zombie(&mut g, at, facing(at, AT), WALK);
        let key = g.zombies[z].body.parts[h::PELVIS];
        let (mut struck, mut free, mut again, mut bitten) = (None, None, None, None);
        for t in 0..(12.0 / DT) as u32 {
            g.step();
            if bitten.is_none() && g.events.iter().any(|e| e["k"] == "chomp") {
                bitten = Some(t);
            }
            g.events.clear();
            let holding = g.bite.holds.iter().any(|q| q.zombie == key);
            match struck {
                None if g.players[0].grabbed >= 0.6 => {
                    let zi = g
                        .zombies
                        .iter()
                        .position(|q| q.body.parts[h::PELVIS] == key)
                        .expect("the zombie");
                    let chest = g.zombies[zi].body.parts[h::CHEST];
                    let (c, _) = pose(&g.world, chest).expect("its chest");
                    let away = (c - feet(&g).expect("on foot"))
                        .with_y(0.0)
                        .normalize_or(Vec3::Z);
                    if how == "fist" {
                        g.knock(chest, c, away * 24.0);
                    } else {
                        let by = g.players[0].id;
                        g.strike(chest, away, by);
                    }
                    struck = Some(t);
                }
                Some(s) => {
                    if free.is_none() && !holding && g.players[0].grabbed == 0.0 {
                        free = Some(t);
                    }
                    if t <= s + shaken && holding {
                        again = Some(t);
                    }
                }
                None => {}
            }
        }
        eprintln!(
            "FIGHT {how}: struck at {struck:?}, free at {free:?}, held again within the shake {again:?}, bitten {bitten:?} (ticks)"
        );
        let s = struck.expect("it took hold");
        assert!(
            free.is_some_and(|f| f <= s + 1),
            "{how}: free {free:?} after {s}"
        );
        assert!(again.is_none(), "{how}: held again at {again:?}");
        assert!(
            bitten.is_none_or(|b| b > s + shaken),
            "{how}: bitten {bitten:?}"
        );
    }
}

/// A zombie at arm's length behind a pane of solid wall 0.2 m thick (its head 0.5 m from their
/// body, within today's 0.75 m grab), facing the player: today it bit through the wall; with the
/// contact bite its head never touches and it does not bite.
#[test]
fn a_zombie_at_arms_length_whose_head_never_touches_does_not_bite() {
    let run = |today: bool| -> Came {
        let mut g = scene(today);
        // (the wall's near face 0.35 m in front of the player's middle, 2 m tall, 3 m wide)
        block(
            &mut g,
            AT + Vec3::new(0.0, 1.0, 0.45),
            Vec3::new(1.5, 1.0, 0.1),
        );
        let at = AT + Vec3::new(0.0, 0.0, 0.85);
        let z = zombie(&mut g, at, facing(at, AT), WALK);
        watch(&mut g, z, 10.0, |_, _| {})
    };
    let (was, now) = (run(true), run(false));
    eprintln!("WALL: today {was:?}; contact {now:?}");
    assert!(
        was.bitten.is_some(),
        "today's bite reached through: {was:?}"
    );
    assert!(now.bitten.is_none() && now.touched.is_none(), "{now:?}");
    assert!(now.least > crate::bite::CONTACT, "{now:?}");
}

// ---------------------------------------------------------------- measures

/// Today's bite against the contact bite, standing (2.5 m off, five ways round), crawling and
/// lying beside the player's feet: bitten, when, the head's gap at the bite, falls.
#[test]
#[ignore = "a measure: cargo test -p play --release bite_today_measured -- --ignored --nocapture --test-threads=3"]
fn bite_today_measured() {
    for today in [true, false] {
        let name = if today { "today" } else { "contact" };
        for face in [false, true] {
            for side in [0.0f32, 0.8, -0.8, 1.6, -1.6] {
                let c = standing(today, 2.5, side, face);
                eprintln!("MEASURE {name} standing side {side} facing {face}: {c:?}");
            }
        }
        let c = crawler(today, 2.0);
        eprintln!("MEASURE {name} crawler: {c:?}");
        // lying beside their feet, motors off, as one knocked down lies
        let mut g = scene(today);
        let at = AT + Vec3::new(0.0, 0.0, 1.0);
        let z = zombie(&mut g, at, facing(at, AT), WALK);
        for _ in 0..30 {
            g.step();
        }
        if let Ok(mut r) = g.world.ragdoll_mut(g.zombies[z].body.id) {
            r.stop_motors();
        }
        if let Some(b) = g.zombies[z].brain.as_mut() {
            b.down();
        }
        let c = watch(&mut g, z, 6.0, |_, _| {});
        eprintln!("MEASURE {name} lying at their feet: {c:?}");
        let _ = feet(&g);
    }
}

/// Bites a minute in the town, today's bite against the contact bite (D-185's "whether zombies got
/// weaker"): seeds 1987 and 7 (`BITE_SEEDS`), the horde of 24 risen as the game raises them, one
/// player standing where players start, put back there whenever they are moved or start again;
/// 180 s (`BITE_SECS`). Bites (the page's `chomp`), zombies whose heads touched them, falls.
#[test]
#[ignore = "a measure: cargo test -p play --release bite_rate_measured -- --ignored --nocapture --test-threads=3"]
fn bite_rate_measured() {
    let seeds: Vec<u32> = crate::tests::smart::list("BITE_SEEDS", "1987,7");
    let secs: f32 = crate::tests::smart::list("BITE_SECS", "180")[0];
    let mut jobs = Vec::new();
    for &seed in &seeds {
        for today in [true, false] {
            jobs.push((seed, today));
        }
    }
    let out = crate::tests::smart::pool(&jobs, |&(seed, today)| {
        let mut g = Game::new(seed, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        g.to_the_street(0);
        g.bite.today = today;
        knobs(&mut g);
        g.settings.v.0[settings::K::Horde as usize] = 24.0;
        g.horde = 24;
        let spot = feet(&g).expect("the player stands");
        let (mut bites, mut held) = (0u32, 0u32);
        let mut toucher: HashSet<BodyId> = HashSet::new();
        for _ in 0..(secs / DT) as u64 {
            g.step();
            bites += g.events.iter().filter(|e| e["k"] == "chomp").count() as u32;
            g.events.clear();
            if g.players[0].grabbed > 0.0 {
                held += 1;
            }
            for h in &g.bite.holds {
                toucher.insert(h.zombie);
            }
            if g.players[0].mode == Mode::Walk && feet(&g).is_some_and(|p| p.distance(spot) > 1.5) {
                put(&mut g, spot);
            }
        }
        let falls: u32 = g
            .zombies
            .iter()
            .filter_map(|z| z.brain.as_ref().map(|b| b.falls))
            .sum();
        (bites, held as f32 * DT, toucher.len(), falls)
    });
    for ((seed, today), (bites, held, touched, falls)) in jobs.iter().zip(out) {
        eprintln!(
            "BITERATE seed {seed} {}: {bites} bites in {secs} s, {:.2} a minute; held {held:.1} s; {touched} zombies' heads touched them; falls of the living {falls}",
            if *today { "today" } else { "contact" },
            bites as f32 / (secs / 60.0)
        );
    }
}

/// Through a sedan's window (D-101's scenes, a dumb zombie by its driver from the driver's side
/// places in turn): it breaks the window and bites only once its head is in, touching the body in
/// the seat (its gap to it at the bite within the grace's contact); with the window whole nothing
/// bites, and the cyber truck's driver is never bitten (`windows::tests::the_cyber_truck_holds`).
#[test]
fn through_a_broken_window_only_if_the_head_reaches_in() {
    use crate::windows::tests::{DRIVER_SIDE, at_the_driver, watch as watch_car};
    for case in DRIVER_SIDE {
        let (mut g, slot, z) = at_the_driver(case);
        let r = watch_car(&mut g, slot, z, 30.0);
        let bit = g.bite.log.last().copied();
        eprintln!(
            "WINDOW case {case}: broke {:?} s, bitten {:?} s, the bite {:?}",
            r.broke, r.bitten, bit
        );
        if let Some(b) = r.bitten {
            assert!(
                r.broke.is_some_and(|w| w < b),
                "bitten through whole glass: {r:?}"
            );
            let (_, _, _, gap, held, _) = bit.expect("a bite logged");
            assert!(
                held >= g.settings.get(settings::K::BiteAfter) - DT,
                "{bit:?}"
            );
            assert!(gap.is_finite(), "{bit:?}");
            return;
        }
        assert!(!g.injured(0), "hurt with no bite: {r:?}");
    }
    eprintln!("WINDOW: at none of the places did its head get in and bite in 30 s");
}

/// Zombies still push players with their bodies (only their heads go through the capsule): a
/// zombie walking into a player standing still pushes them as far as it did before.
#[test]
fn a_zombie_still_pushes_a_player_with_its_body() {
    let run = |today: bool| -> f32 {
        let mut g = scene(today);
        // (the bite held off, to see the push alone)
        g.settings.set_for_test(settings::K::BiteAfter, 5.0);
        let at = AT + Vec3::new(0.0, 0.0, 2.5);
        let _ = zombie(&mut g, at, facing(at, AT), WALK);
        let mut most = 0.0f32;
        for _ in 0..(6.0 / DT) as u32 {
            g.step();
            if let Some(f) = feet(&g) {
                most = most.max((f - AT).with_y(0.0).length());
            }
        }
        most
    };
    let (was, now) = (run(true), run(false));
    eprintln!("PUSH: the player moved {was:.2} m at most today, {now:.2} m with the heads through");
    assert!(now >= was * 0.5, "{now:.2} against {was:.2}");
}

/// What stops a zombie's head at a sedan's broken window (the coordinator's measure): D-101's
/// scene at the driver's side place where the window broke first (11, `WINDOW_CASE`), 30 s; every
/// quarter second after it broke, how far the zombie's head is past the window's plane (its outer
/// face, m, positive inside the car) and across it (within the opening or not), and what its head's
/// shape touches within 2 cm: the chassis's hull, a panel by its name, a seat's body, flesh.
#[test]
#[ignore = "a probe: cargo test -p play --release bite_window_probe -- --ignored --nocapture"]
fn bite_window_probe() {
    use crate::windows::tests::at_the_driver;
    let case: usize = crate::tests::smart::list("WINDOW_CASE", "11")[0];
    let (mut g, slot, z) = at_the_driver(case);
    let mut broke: Option<u32> = None;
    let mut deepest = f32::MIN;
    for t in 0..(30.0 / DT) as u32 {
        g.step();
        let panes = g.panes(slot);
        if broke.is_none() && g.windows.log.iter().any(|b| b.broke) {
            broke = Some(t);
            eprintln!("PROBE broke at {:.2} s", t as f32 * DT);
        }
        let Some(b) = broke else { continue };
        if (t - b) % 15 != 0 {
            continue;
        }
        let Some((head, rot)) = pose(&g.world, g.zombies[z].body.parts[h::HEAD]) else {
            break;
        };
        // the broken pane nearest its head
        let Some(p) = panes
            .iter()
            .filter(|p| !p.whole)
            .min_by(|a, b| a.c.distance(head).total_cmp(&b.c.distance(head)))
        else {
            continue;
        };
        let past = -(head - p.c).dot(p.n.normalize_or_zero()) - p.thick;
        let (lu, lv) = (p.u.length(), p.v.length());
        let d = head - p.c;
        let (a, bb) = (d.dot(p.u / lu.max(1e-6)), d.dot(p.v / lv.max(1e-6)));
        let inside = a.abs() <= lu && bb.abs() <= lv;
        deepest = deepest.max(past);
        // what its head's shape touches
        let spec = &g.zombies[z].body.spec;
        let shape = h::shapes(spec).remove(h::HEAD);
        let query =
            oxijolt::CollideShape::new(&shape, v3(head), rot.into()).max_separation_distance(0.02);
        let hits = g
            .world
            .collide_shape(&query, &QueryFilter::new())
            .unwrap_or_default();
        let v = &g.vehs[slot];
        let names: Vec<String> = hits
            .iter()
            .filter(|h| h.body != g.zombies[z].body.parts[h::HEAD])
            .map(|h| {
                if h.body == v.built.chassis {
                    format!("the hull ({:.3})", -h.penetration_depth)
                } else if let Some(q) = v.built.panels.iter().find(|q| q.body == h.body) {
                    format!("{} ({:.3})", q.id, -h.penetration_depth)
                } else if v.seat.as_ref().is_some_and(|s| s.body == h.body) {
                    format!("the driver's seat body ({:.3})", -h.penetration_depth)
                } else if g.zombies[z].body.parts.contains(&h.body) {
                    "its own body".to_string()
                } else {
                    format!("{:?} ({:.3})", h.object_layer, -h.penetration_depth)
                }
            })
            .collect();
        let seat = v
            .seat
            .as_ref()
            .and_then(|s| pose(&g.world, s.body))
            .map_or(f32::NAN, |s| s.0.distance(head));
        let falls = g.zombies[z].brain.as_ref().map_or(0, |b| b.falls);
        // (its fists' gap to the seat's body: what a grip through the hole would have)
        let fists: Vec<f32> = [h::FOREARM_L, h::FOREARM_R]
            .into_iter()
            .map(|part| {
                let Some(seat) = v.seat.as_ref().map(|s| s.body) else {
                    return f32::NAN;
                };
                let Some((at, rot)) = pose(&g.world, g.zombies[z].body.parts[part]) else {
                    return f32::NAN;
                };
                let shape = h::shapes(spec).remove(part);
                let q = oxijolt::CollideShape::new(&shape, v3(at), rot.into())
                    .max_separation_distance(2.0);
                g.world
                    .collide_shape(&q, &QueryFilter::new())
                    .unwrap_or_default()
                    .iter()
                    .filter(|h| h.body == seat)
                    .map(|h| -h.penetration_depth)
                    .fold(f32::NAN, f32::min)
            })
            .collect();
        eprintln!(
            "PROBE {:.2} s: fists {:.3} {:.3} m off the seat's body",
            t as f32 * DT,
            fists[0],
            fists[1]
        );
        eprintln!(
            "PROBE {:.2} s: head {past:+.3} m past the glass, {} the opening ({a:+.2}, {bb:+.2} of ±{lu:.2}, ±{lv:.2}), {:+.2} m above its middle; {:.2} m from the seat body's middle; touching {names:?}; held {:.2}; falls {falls}",
            t as f32 * DT,
            if inside { "within" } else { "outside" },
            d.y,
            seat,
            g.players[0].grabbed
        );
    }
    eprintln!(
        "PROBE: deepest past the glass {deepest:+.3} m; the chassis's hull {}",
        if g.vehs[slot].file.chassis.hull.is_some() {
            "a mesh hull"
        } else {
            "its box"
        }
    );
}

/// The bite demo's lunge (`PLAY_BITE_DEMO`) as a test: player 0 where the demo stands its
/// player on the race track's straight, turned as it turns them, the zombie `BITE_OFF` (2.5) m
/// along the straight, facing them, on the kit's first walk.
#[test]
#[ignore = "a probe: cargo test -p play --release bite_demo_probe -- --ignored --nocapture"]
fn bite_demo_probe() {
    let off: f32 = std::env::var("BITE_OFF")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2.5);
    let mut g = scene(false);
    let (at, way) = {
        let tr = g.city.track.as_ref().expect("a track");
        let mid = (tr.line[0] + tr.line[1]) / 2.0;
        let way = tr.forward.with_y(0.0).normalize_or_zero();
        (mid - way * 40.0, way)
    };
    put(&mut g, at);
    if std::env::var("BITE_TURN").is_ok() {
        g.players[0].input.yaw = (-way.x).atan2(-way.z);
    }
    let zat = at + way * off;
    let walk = std::env::var("BITE_WALK").ok();
    let w = walk
        .as_deref()
        .map_or(0, |n| crate::tests::smart::walk_of(&mut g, n));
    g.spawn_zombie_as(
        0,
        w,
        Variant::default(),
        false,
        zat.with_y(g.floor_at(zat.x, zat.z, 3.0)),
        (-way.x).atan2(-way.z),
    )
    .expect("a zombie");
    let z = g.zombies.len() - 1;
    eprintln!("DEMO walk {:?}", g.kits[0].walks[w].0);
    let c = watch(&mut g, z, 15.0, |_, _| {});
    eprintln!("DEMO off {off}: {c:?}");
}

/// A learned bite of zero corrections (the steer task's clip alone, as told): the plumbing's
/// test, not a policy's.
fn zero_bite() -> &'static Policy {
    let obs = lab::motion::TRACK_OBS_LEN + lab::bite::TARGET_OBS;
    let act = lab::learn::ACT_LEN;
    Box::leak(Box::new(Policy {
        obs_len: obs,
        act_len: act,
        repeat: 2,
        mode: lab::policy::Mode::Track,
        share: 0.5,
        clip: "clips/walk-16_15.gmcl".into(),
        body: "bodies/city-zombie.gmbd".into(),
        layers: vec![lab::policy::Layer {
            rows: act,
            cols: obs,
            w: vec![0.0; act * obs],
            b: vec![0.0; act],
        }],
    }))
}

/// D-185's hand-over: with the learned bite on, a zombie walking at a player standing still is
/// handed to it within `HAND_OVER` of their feet, fed their numbers, and given back once they
/// are beyond `HAND_BACK` (the player moved 5 m off).
#[test]
fn the_learned_bite_takes_the_body_near_and_gives_it_back() {
    let mut g = scene(false);
    g.bite.learned = Some(zero_bite());
    let at = AT + Vec3::new(0.0, 0.0, 2.5);
    let z = zombie(&mut g, at, facing(at, AT), WALK);
    let key = g.zombies[z].body.parts[h::PELVIS];
    let biting = |g: &Game| {
        g.zombies
            .iter()
            .find(|q| q.body.parts[h::PELVIS] == key)
            .and_then(|q| q.brain.as_ref())
            .is_some_and(|b| b.biting())
    };
    let mut took: Option<(u32, f32)> = None;
    let mut moved: Option<u32> = None;
    let mut gave: Option<u32> = None;
    for t in 0..(10.0 / DT) as u32 {
        g.step();
        if took.is_none() && biting(&g) {
            let d = (pelvis(&g, z) - feet(&g).unwrap()).with_y(0.0).length();
            took = Some((t, d));
            put(&mut g, AT + Vec3::new(0.0, 0.0, -5.0));
            moved = Some(t);
        } else if moved.is_some() && gave.is_none() && !biting(&g) {
            gave = Some(t);
            break;
        }
    }
    eprintln!("LEARNED: taken {took:?} (tick, metres off), moved {moved:?}, given back {gave:?}");
    let (t, d) = took.expect("handed to the learned bite");
    assert!(d <= crate::bite::HAND_OVER + 0.3, "{d}");
    assert!(gave.is_some_and(|k| k <= t + 2), "{gave:?} after {t}");
}

/// The lab-to-game gap for seated riders (bite4): a zombie set down beside a seated driver
/// (`BITE_SEATED`: jeep2, ebike, sedan) as D-86's test sets it, the learned bite on
/// (`PLAY_BITE_POLICY`); every quarter second what the hand-over sees.
#[test]
#[ignore = "a probe: PLAY_BITE_POLICY=... cargo test -p play --release bite_seated_probe -- --ignored --nocapture"]
fn bite_seated_probe() {
    let model = std::env::var("BITE_SEATED").unwrap_or_else(|_| "jeep2".into());
    let (mut g, _slot) = if model == "ebike" {
        crate::tests::ebike::riding("ebike", 0.0)
    } else {
        let mut g = crate::arms::tests::far(1);
        let slot = crate::windows::tests::at_wheel(&mut g, &model, Vec3::new(1000.0, 0.0, 0.0));
        (g, slot)
    };
    let chest = g.body_points(0).first().copied().unwrap_or(Vec3::ZERO);
    let (p, r) = g.car_pose(g.aboard(0).unwrap()).unwrap();
    let side = (chest - p).dot(r * Vec3::X).signum();
    let at = chest.with_y(0.0) + r * Vec3::X * side * 0.9;
    g.spawn_zombie(at, 0.0).expect("a zombie");
    let z = g.zombies.len() - 1;
    let key = g.zombies[z].body.parts[h::PELVIS];
    eprintln!("SEATED {model}: learned {}", g.bite.learned.is_some());
    for t in 0..(10.0 / DT) as u32 {
        g.step();
        if g.injured(0) {
            eprintln!("SEATED bitten at {:.2} s", t as f32 * DT);
            break;
        }
        if t % 15 != 0 {
            continue;
        }
        let Some(zi) = g
            .zombies
            .iter()
            .position(|q| q.body.parts[h::PELVIS] == key)
        else {
            break;
        };
        let aims = g.lunge_aims();
        let zb = &g.zombies[zi];
        let br = zb.brain.as_ref();
        eprintln!(
            "SEATED {:.2} s: on {:?}, now {:?} biting {:?} can {:?}, aim {:?}, near {:?}, target {:?}",
            t as f32 * DT,
            zb.eyes.on.map(|o| o.k),
            br.map(|b| b.now),
            br.map(|b| b.biting()),
            br.map(|b| b.can_bite()),
            aims[zi].map(|l| (l.dist, l.speed, l.extra)),
            g.zombie_head_near(zi, 0),
            g.lunge_target_probe(0)
        );
    }
}
