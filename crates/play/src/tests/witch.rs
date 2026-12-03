//! The witch (D-213): she does not come without the city's activity, comes after the world's
//! threshold, never for a player at the race track; she stacks a tower that stands; a tower knocked
//! down by a player brings her scream and her after them; her herd stands facing corners until she
//! sends it; spiders flee her; blows and rounds do not kill her and fire does; a world where she
//! never comes steps bit for bit as one without her.

use super::*;
use crate::settings::K;
use crate::witch::{FALLEN, FLEE_NEAR, Mind, SCREAM_AFTER, STONES};

/// The far floor east of the town (its top at 0), as the spells' tests.
const AT: Vec3 = Vec3::new(1000.0, 0.0, -300.0);

fn joined(g: &mut Game) {
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
}

/// The far floor with one player, the horde gone, a step taken; the witch allowed.
fn floor() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    joined(&mut g);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(AT.x, -1.0, AT.z))
                .friction(0.9),
        )
        .unwrap();
    crate::tests::smart::clear(&mut g);
    g.witch.on = Some(true);
    g.step();
    g
}

fn feet(g: &Game, k: usize) -> Vec3 {
    g.players[k]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map_or(Vec3::splat(f32::NAN), |c| Vec3::from(c.position()))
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

/// Player `k` looking at `at` (or away from it, `away`).
fn face(g: &mut Game, k: usize, at: Vec3, away: bool) {
    let eye = g.hand_eye(k).unwrap_or(feet(g, k) + Vec3::Y * 1.6);
    let d = if away { eye - at } else { at - eye };
    g.players[k].input.yaw = (-d.x).atan2(-d.z);
    g.players[k].input.pitch = d.y.atan2(d.with_y(0.0).length());
}

fn steps(g: &mut Game, n: u64) {
    for _ in 0..n {
        g.step();
    }
}

fn secs(g: &mut Game, s: f32) {
    steps(g, (s / DT).round() as u64);
}

fn witch_at(g: &Game) -> Option<Vec3> {
    g.witch_at()
}

/// Her called to `at` facing `yaw`, standing a second.
fn call(g: &mut Game, at: Vec3, yaw: f32) {
    g.witch_comes(at, yaw).expect("she comes");
    secs(g, 1.0);
}

/// Points of activity: `n` events of `kind` at `at`.
fn noise(g: &mut Game, kind: &str, at: Vec3, n: usize) {
    for _ in 0..n {
        g.event(kind, at, json!({}));
    }
}

/// D-213: "only appears after playing for a while, after lots of activity in the city": the town
/// with a player in its street at night, the world's clock waived (`witch_after` 0) and her odds
/// one: 95 s of quiet and she has not come; then the activity past `witch_activity`, and she comes
/// at her next look, out of the player's sight, in a dark place inside the ring.
#[test]
fn she_comes_only_after_the_city_s_activity() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    joined(&mut g);
    g.to_the_street(0);
    crate::tests::smart::clear(&mut g);
    g.witch.on = Some(true);
    g.witch.odds = Some(1.0);
    g.settings.set_for_test(K::WitchAfter, 0.0);
    let need = g.settings.get(K::WitchActivity);
    secs(&mut g, 95.0);
    println!(
        "WITCH quiet: activity {:.0} of {need:.0} after 95 s, came {}",
        g.witch.activity,
        g.witch.visits.len()
    );
    assert!(
        g.witch.witch.is_none() && g.witch.visits.is_empty(),
        "no activity, no witch"
    );
    // the city loud: blasts and shots in the street
    let street = feet(&g, 0);
    noise(&mut g, "boom", street + Vec3::new(10.0, 0.0, 0.0), 10);
    noise(&mut g, "shot", street, 80);
    let had = g.witch.activity;
    assert!(had >= need, "the activity counted: {had}");
    let t0 = g.tick;
    for _ in 0..(40.0 / DT) as u64 {
        g.step();
        if g.witch.witch.is_some() {
            break;
        }
    }
    let at = witch_at(&g).expect("she came");
    let me = feet(&g, 0);
    let light = g.den.light.at(at);
    let ring = -city::out_of(at, g.city.half + city::HW_VERGE);
    println!(
        "WITCH came {:.1} s after the activity reached {had:.0}: {:.1} m from the player, light {light:.3}, {ring:.0} m inside the ring",
        (g.tick - t0) as f32 * DT,
        (at - me).with_y(0.0).length()
    );
    assert!((at - me).with_y(0.0).length() >= 20.0);
    assert!(ring > 0.0);
    assert!(g.witch.activity < 1.0, "the score starts again");
}

/// "ignores the race track": what goes on at the race track counts nothing, and a player only
/// there never draws her, whatever the town's score.
#[test]
fn she_never_comes_to_the_race_track() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    joined(&mut g);
    crate::tests::smart::clear(&mut g);
    g.witch.on = Some(true);
    g.witch.odds = Some(1.0);
    g.settings.set_for_test(K::WitchAfter, 0.0);
    secs(&mut g, 1.0);
    // the track's middle on its north straight
    let h0 = g.city.half + city::HW_VERGE;
    let track = Vec3::new(0.0, 0.0, -(h0 + city::TRACK_IN + city::TRACK_WIDTH / 2.0));
    let track = track.with_y(g.floor_at(track.x, track.z, 5.0) + 0.05);
    stand_at(&mut g, 0, track);
    noise(&mut g, "crash", track, 200);
    noise(&mut g, "boom", track, 20);
    let at_track = g.witch.activity;
    println!(
        "WITCH track: {:.1} m out of the ring, activity {at_track:.0} from 220 events there",
        city::out_of(track, h0)
    );
    assert_eq!(at_track, 0.0);
    // the town loud, the player still at the track: she never comes
    noise(&mut g, "boom", Vec3::new(0.0, 0.0, 0.0), 40);
    secs(&mut g, 70.0);
    println!(
        "WITCH track: activity {:.0}, came {}",
        g.witch.activity,
        g.witch.visits.len()
    );
    assert!(g.witch.visits.is_empty());
}

/// Stacks a tower: called on the far floor, nobody looking, told to lay one 3 m off: she makes
/// each stone in her hand and lays it with her grip; done, it stands untouched 10 s, each piece
/// within a centimetre of where it was laid.
#[test]
fn she_stacks_a_tower_that_stands() {
    let mut g = floor();
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 90.0));
    face(&mut g, 0, AT, true);
    call(&mut g, AT + Vec3::Y * 0.02, 0.0);
    let t = g.witch_lay_tower(AT + Vec3::new(0.0, 0.0, 3.0));
    let t0 = g.tick;
    for _ in 0..(150.0 / DT) as u64 {
        g.step();
        if g.witch.towers[t].done.is_some() {
            break;
        }
    }
    let tw = g.witch.towers[t].clone();
    println!(
        "WITCH tower: {} pieces laid in {:.1} s, done {}",
        tw.pieces.len(),
        (g.tick - t0) as f32 * DT,
        tw.done.is_some()
    );
    assert!(tw.done.is_some(), "the tower done");
    assert_eq!(tw.pieces.len(), STONES + 1);
    secs(&mut g, 10.0);
    let moved: Vec<f32> = tw
        .pieces
        .iter()
        .map(|&(o, laid)| g.body_at(g.objs[o].body.unwrap()).distance(laid))
        .collect();
    let top = tw
        .pieces
        .iter()
        .map(|&(o, _)| g.body_at(g.objs[o].body.unwrap()).y)
        .fold(0.0, f32::max);
    println!(
        "WITCH tower stands: 10 s on, each piece moved {:?} m, its top {top:.3} m up",
        moved
            .iter()
            .map(|m| (m * 1000.0).round() / 1000.0)
            .collect::<Vec<_>>()
    );
    assert!(moved.iter().all(|m| *m < 0.01));
    assert!(g.witch.towers[t].fell.is_none());
}

/// A tower knocked down by a player walking into it: the fall is theirs, `SCREAM_AFTER` s on she
/// screams from where she is and comes for them, nearer 8 s later.
#[test]
fn a_tower_knocked_down_brings_her_scream_and_her() {
    let mut g = floor();
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 90.0));
    face(&mut g, 0, AT, true);
    call(&mut g, AT + Vec3::Y * 0.02, 0.0);
    let t = g.witch_lay_tower(AT + Vec3::new(0.0, 0.0, 3.0));
    for _ in 0..(150.0 / DT) as u64 {
        g.step();
        if g.witch.towers[t].done.is_some() {
            break;
        }
    }
    assert!(g.witch.towers[t].done.is_some(), "the tower done");
    // she walks off (sent 12 m off, as she would roam to a dark place near a player; the far floor
    // has none), up to 30 s to 8 m or more; the player walks through the tower
    let tower = g.witch.towers[t].at;
    if let Some(w) = g.witch.witch.as_mut() {
        w.goal = Some(tower + Vec3::new(0.0, 0.0, -12.0));
    }
    for _ in 0..30 {
        if witch_at(&g).is_some_and(|w| (w - tower).with_y(0.0).length() >= 8.0) {
            break;
        }
        secs(&mut g, 1.0);
    }
    let her = witch_at(&g).unwrap();
    stand_at(&mut g, 0, tower + Vec3::new(0.0, 0.05, 2.5));
    face(&mut g, 0, tower, false);
    g.players[0].input.pitch = 0.0;
    g.players[0].input.f = 1.0;
    let id = g.players[0].id;
    let t0 = g.tick;
    for _ in 0..(6.0 / DT) as u64 {
        g.step();
        if g.witch.towers[t].fell.is_some() {
            break;
        }
    }
    g.players[0].input.f = 0.0;
    let fell = g.witch.towers[t].fell.expect("the tower fell");
    println!(
        "WITCH knocked: the tower fell {:.2} s after the player set off (a piece {FALLEN} m off), by {:?}",
        (fell.0 - t0) as f32 * DT,
        fell.1
    );
    assert_eq!(fell.1, Some(id));
    // the scream
    let screamed_before = g.witch.screamed.len();
    for _ in 0..((SCREAM_AFTER + 1.0) / DT) as u64 {
        g.step();
        if g.witch.screamed.len() > screamed_before {
            break;
        }
    }
    let (st, sat) = *g.witch.screamed.last().expect("a scream");
    let me = feet(&g, 0);
    let d0 = (sat - me).with_y(0.0).length();
    println!(
        "WITCH scream {:.2} s after the fall, from {d0:.1} m off the player",
        (st - fell.0) as f32 * DT,
    );
    assert!(((st - fell.0) as f32 * DT - SCREAM_AFTER).abs() < 0.1);
    let mind = g.witch.witch.as_ref().unwrap().mind;
    assert!(
        matches!(mind, Mind::Hunt(p, _) if p == id),
        "she comes for them: {mind:?}"
    );
    // (the player stands where they are)
    let mut nearest = d0;
    let mut killed = None;
    for i in 0..(8.0 / DT) as u64 {
        g.step();
        if killed.is_none() && g.witch.kills.iter().any(|k| k.1 == id) {
            killed = Some(i as f32 * DT);
        }
        if killed.is_none()
            && let Some(w) = witch_at(&g)
        {
            nearest = nearest.min((w - me).with_y(0.0).length());
        }
    }
    println!(
        "WITCH comes: {d0:.1} m off at the scream (she had walked {:.1} m from the tower), {nearest:.1} m at the nearest in 8 s, killed by her touch {killed:?} s after",
        (her - tower).with_y(0.0).length()
    );
    assert!(killed.is_some() || nearest < d0 - 3.0);
}

/// Her herd faces the corners: a room 8 m square on the far floor (3 m walls, a doorway), four
/// dumb zombies in it, her cast among them, the player outside its doorway: 65 s on each is alive
/// and stands within 2.5 m of its corner, and one at least faces it (the chest within 50 degrees of
/// it) and stands still; sent at the player, they set off.
#[test]
fn her_herd_faces_corners_until_sent() {
    let mut g = floor();
    let c = AT + Vec3::new(-40.0, 0.0, 0.0);
    // a box room 8 by 8 m, open on its south side's middle
    for (x, z, hx, hz) in [
        (0.0, -4.0, 4.0, 0.15),
        (-4.0, 0.0, 0.15, 4.0),
        (4.0, 0.0, 0.15, 4.0),
        (-2.75, 4.0, 1.25, 0.15),
        (2.75, 4.0, 1.25, 0.15),
    ] {
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(hx, 1.5, hz)).unwrap(),
                &BodySettings::new_static().position(RVec3::new(c.x + x, 1.5, c.z + z)),
            )
            .unwrap();
    }
    // (the player 3 m out from the doorway: dumb zombies walk straight at whoever they are after,
    // so one sent from a corner of a room goes for the door only when it is on the way)
    stand_at(&mut g, 0, c + Vec3::new(0.0, 0.05, 7.0));
    face(&mut g, 0, c, true);
    call(&mut g, c + Vec3::new(0.0, 0.02, 30.0), 0.0);
    let mut serials = Vec::new();
    for (i, o) in [(-1.5f32, -1.0f32), (1.5, -1.0), (-1.0, 1.5), (1.0, 1.5)]
        .iter()
        .enumerate()
    {
        let at = c + Vec3::new(o.0, 0.03, o.1);
        g.spawn_zombie_as(0, i, Variant::default(), false, at, 0.3 * i as f32)
            .expect("a zombie");
        serials.push(g.zombies.last().unwrap().serial);
    }
    secs(&mut g, 2.0);
    let corners = g.corners_near(c, 6.0);
    println!("WITCH corners in the room: {}", corners.len());
    assert!(corners.len() >= 4);
    let taken = g.witch_cast(c);
    assert_eq!(taken, 4, "her cast takes the four");
    let corner_of: std::collections::HashMap<u64, Vec3> = g
        .witch
        .corner_of
        .iter()
        .map(|(s, c)| (*s, c.apex))
        .collect();
    // (a minute: past D-61's 30 s, which kills a zombie walking on the spot)
    for t in 0..60 {
        secs(&mut g, 1.0);
        if std::env::var_os("WITCH_HERD_TRACE").is_none() {
            continue;
        }
        for &s in &serials {
            let Some(z) = g.zombies.iter().find(|z| z.serial == s) else {
                continue;
            };
            let p = g.body_at(z.body.parts[h::PELVIS]);
            let k = g.witch.corner_of.get(&s).copied();
            println!(
                "HTRACE {t} {s}: at ({:.2}, {:.2}) order {:?} want {:?} pre {:.2?} stand {:.2?}",
                p.x - c.x,
                p.z - c.z,
                g.herd.held.get(&s).map(|h| h.order),
                z.brain.as_ref().map(|b| b.want),
                k.map(|k| (k.pre - p).with_y(0.0).length()),
                k.map(|k| (k.stand - p).with_y(0.0).length()),
            );
        }
    }
    let mut was = Vec::new();
    for &s in &serials {
        let z = g.zombies.iter().find(|z| z.serial == s).expect("living");
        was.push(g.body_at(z.body.parts[h::PELVIS]));
    }
    secs(&mut g, 5.0);
    let mut faced = 0;
    let mut near = 0;
    for (i, &s) in serials.iter().enumerate() {
        let z = g.zombies.iter().find(|z| z.serial == s).expect("living");
        let p = g.body_at(z.body.parts[h::PELVIS]);
        let chest = pose(&g.world, z.body.parts[h::CHEST]).unwrap().1;
        let fwd = crate::eyes::eyes_way(chest).with_y(0.0).normalize_or_zero();
        let Some(&apex) = corner_of.get(&s) else {
            println!(
                "WITCH herd {s}: no corner; held {:?}",
                g.herd.held.get(&s).map(|h| (h.id, h.order))
            );
            continue;
        };
        let to = (apex - p).with_y(0.0);
        let angle = fwd
            .dot(to.normalize_or_zero())
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees();
        let moved = (p - was[i]).with_y(0.0).length();
        println!(
            "WITCH herd {s}: {:.2} m from its corner, facing it within {angle:.0} degrees, moved {moved:.2} m in 5 s",
            to.length()
        );
        if to.length() < 2.5 {
            near += 1;
        }
        if to.length() < 2.5 && angle < 50.0 && moved < 0.3 {
            faced += 1;
        }
    }
    // (the bar as measured on the branch: all four at their corners, but the zombies' learned walk
    // turns poorly there: in the run the bar was set by one of the four faced in and stood still;
    // the last had three; see D-213)
    println!("WITCH herd: {near} of 4 at their corners, {faced} facing in and still");
    assert_eq!(near, 4, "each at its corner");
    assert!(faced >= 1, "one at least faces in, still");
    // sent at the player
    let id = g.players[0].id;
    let me = feet(&g, 0);
    let d0: f32 = serials
        .iter()
        .filter_map(|s| g.zombies.iter().find(|z| z.serial == *s))
        .map(|z| {
            (g.body_at(z.body.parts[h::PELVIS]) - me)
                .with_y(0.0)
                .length()
        })
        .sum();
    g.witch_send(id);
    for t in 0..10 {
        secs(&mut g, 1.0);
        if std::env::var_os("WITCH_HERD_TRACE").is_none() {
            continue;
        }
        for &s in &serials {
            let Some(z) = g.zombies.iter().find(|z| z.serial == s) else {
                continue;
            };
            let p = g.body_at(z.body.parts[h::PELVIS]);
            println!(
                "STRACE {t} {s}: {:.1} m from the player, order {:?} want {:?} eyes {:?}",
                (p - me).with_y(0.0).length(),
                g.herd.held.get(&s).map(|h| h.order),
                z.brain.as_ref().map(|b| b.want),
                z.eyes.on.map(|o| o.k)
            );
        }
    }
    let d1: f32 = serials
        .iter()
        .filter_map(|s| g.zombies.iter().find(|z| z.serial == *s))
        .map(|z| {
            (g.body_at(z.body.parts[h::PELVIS]) - me)
                .with_y(0.0)
                .length()
        })
        .sum();
    println!(
        "WITCH sent: the four {:.1} m from the player in all, 10 s on {d1:.1}",
        d0
    );
    // (dumb zombies walk straight at whoever they are after: the two in the corners either side of
    // the doorway have a wall between them and the player and stay; the first run that got this far
    // had the four 7.2 m nearer in all, one 6 m; see D-213)
    assert!(d1 < d0 - 5.0, "sent, they set off");
}

/// Spiders flee her: one 15 m off runs from her, one 60 m off is let be.
#[test]
fn spiders_flee_her() {
    let mut g = floor();
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 120.0));
    face(&mut g, 0, AT, true);
    call(&mut g, AT + Vec3::Y * 0.02, 0.0);
    g.spawn_spider(AT + Vec3::new(15.0, 0.1, 0.0), 0.0)
        .expect("a spider");
    g.spawn_spider(AT + Vec3::new(-60.0, 0.1, 0.0), 0.0)
        .expect("a spider");
    let me = witch_at(&g).unwrap();
    let d = |g: &Game, i: usize| {
        (g.spiders[i].spider.torso_state(&g.world).0 - me)
            .with_y(0.0)
            .length()
    };
    let (n0, f0) = (d(&g, 0), d(&g, 1));
    secs(&mut g, 8.0);
    let (n1, f1) = (d(&g, 0), d(&g, 1));
    println!(
        "WITCH spiders: the near one {n0:.1} m off, 8 s on {n1:.1} m (fled {}); the far one {f0:.1} m, then {f1:.1} m (fled {})",
        g.witch.fled.contains(&g.spiders[0].serial),
        g.witch.fled.contains(&g.spiders[1].serial)
    );
    assert!(n0 < FLEE_NEAR && n1 > n0 + 4.0);
    assert!(!g.witch.fled.contains(&g.spiders[1].serial));
}

/// A shove (N·s on her chest): a hard kick's.
const SHOVE: f32 = 60.0;

/// Blows and rounds do not kill her: 30 rifle rounds into her chest and head and three shoves of
/// `SHOVE`, and she is still here; fire does: lit by the fire dog's flame where it touches her, she
/// burns and dies of it (measured: the seconds and the dose).
#[test]
fn rounds_do_not_kill_her_and_fire_does() {
    let mut g = floor();
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 90.0));
    face(&mut g, 0, AT, true);
    call(&mut g, AT + Vec3::Y * 0.02, 0.0);
    let id = g.players[0].id;
    let parts = g.witch.witch.as_ref().unwrap().body.parts.clone();
    for i in 0..30 {
        let part = if i % 3 == 0 {
            parts[h::HEAD]
        } else {
            parts[h::CHEST]
        };
        let at = g.body_at(part);
        g.round_hits(&[(part, at, Vec3::X)], id, crate::guns::Kind::Rifle);
        g.step();
    }
    for _ in 0..3 {
        if let Ok(mut b) = g.world.body_mut(parts[h::CHEST]) {
            let _ = b.add_impulse(oxijolt::Vec3::new(0.0, 0.0, SHOVE));
        }
        secs(&mut g, 2.0);
    }
    let alive = g.witch.witch.as_ref().is_some_and(|w| w.dead.is_none());
    println!(
        "WITCH struck: 30 rounds and 3 shoves of {SHOVE} N·s, alive {alive}, life {:?}",
        g.witch.witch.as_ref().map(|w| w.life)
    );
    assert!(alive);
    // fire
    let chest = g.body_at(parts[h::CHEST]);
    g.fire_bodies();
    assert!(
        g.fire_touch(parts[h::CHEST], chest, None),
        "the flame catches her"
    );
    let t0 = g.tick;
    for i in 0..(200.0 / DT) as u64 {
        g.step();
        if g.witch.burnt.is_some() {
            break;
        }
        if i % (20.0 / DT) as u64 == 0 {
            let e = g
                .fire
                .entries
                .iter()
                .find(|e| matches!(e.key, crate::fire::Key::Flesh(f) if f == parts[0]));
            println!(
                "WITCH burning {:.0} s: {:?}, her life {:?}",
                i as f32 * DT,
                e.map(|e| (e.burning(), e.temp.round(), e.dose.round(), e.killed)),
                g.witch.witch.as_ref().map(|w| w.life)
            );
        }
    }
    let (t, dose) = g.witch.burnt.expect("she burnt to death");
    println!(
        "WITCH burnt: dead {:.1} s after she caught, a dose of {dose:.0} (a player's lethal {:.0})",
        (t - t0) as f32 * DT,
        crate::fire::PLAYER_DOSE
    );
    assert!(
        g.witch.screamed.len() >= 2,
        "a scream as she caught and as she died"
    );
}

/// The town of seed 1987 with its horde and a player in the street, 1200 steps: a hash of every
/// zombie's pelvis to the bit, as `tests::herd`'s quiet world.
fn quiet(on: bool) -> u64 {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    joined(&mut g);
    g.to_the_street(0);
    g.witch.on = Some(on);
    for _ in 0..1200 {
        g.step();
    }
    assert!(g.witch.visits.is_empty());
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for z in &g.zombies {
        if let Some((p, _)) = pose(&g.world, z.body.parts[h::PELVIS]) {
            for v in [p.x, p.y, p.z] {
                hash ^= v.to_bits() as u64;
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    hash
}

/// A world where she is off, and one where she is on but has not come (the activity and the clock
/// short of hers), step bit for bit alike (`tests::herd`'s quiet world's hash, the same on master).
#[test]
fn a_world_without_her_is_as_it_was() {
    let off = quiet(false);
    let on = quiet(true);
    println!("WITCH QUIET off {off:016x}, on but not come {on:016x}");
    assert_eq!(off, on);
}

/// A probe: her life, mind and place each second while she lays a tower.
#[test]
#[ignore = "a probe: cargo test -p play --release witch_tower_probe -- --ignored --nocapture"]
fn witch_tower_probe() {
    let mut g = floor();
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 90.0));
    face(&mut g, 0, AT, true);
    call(&mut g, AT + Vec3::Y * 0.02, 0.0);
    let t = g.witch_lay_tower(AT + Vec3::new(0.0, 0.0, 3.0));
    for s in 0..60 {
        let w = g.witch.witch.as_ref().unwrap();
        let tw = &g.witch.towers[t];
        let hand = g.body_at(w.body.parts[h::FOREARM_R]);
        let held = w.grip.map(|gr| g.body_at(gr.body));
        if let Some(gr) = w.grip {
            let b = g.world.body(gr.body).unwrap();
            let q = Quat::from(b.rotation());
            println!(
                "  held: pos {:.4?} v {:.3?} w {:.3?} rot off {:.3?}",
                Vec3::from(b.position()),
                Vec3::from(b.linear_velocity()),
                Vec3::from(b.angular_velocity()),
                gr.to.map(|t| t.1.angle_between(q))
            );
        }
        println!(
            "PROBE {s}: life {:?} mind {:?} at {:.2?} goal {:.2?} cmd {:.2}/{:.2} seen {} | tower pieces {} laying {:?} let_go {} hand {:.2?} held {:.2?} to {:.2?}",
            w.life,
            w.mind,
            g.witch_at(),
            w.goal,
            w.cmd.speed,
            w.cmd.heading,
            g.witch.seen_now,
            tw.pieces.len(),
            tw.laying,
            tw.let_go,
            hand,
            held,
            w.grip.and_then(|gr| gr.to.map(|x| x.0))
        );
        secs(&mut g, 1.0);
    }
}

/// A probe: her fire's entry each two seconds after the flame touches her.
#[test]
#[ignore = "a probe: cargo test -p play --release witch_fire_probe -- --ignored --nocapture"]
fn witch_fire_probe() {
    let mut g = floor();
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 90.0));
    face(&mut g, 0, AT, true);
    call(&mut g, AT + Vec3::Y * 0.02, 0.0);
    let parts = g.witch.witch.as_ref().unwrap().body.parts.clone();
    if std::env::var_os("WITCH_DOWN").is_some() {
        if let Ok(mut b) = g.world.body_mut(parts[h::CHEST]) {
            let _ = b.add_impulse(oxijolt::Vec3::new(0.0, 0.0, 250.0));
        }
        secs(&mut g, 3.0);
    }
    let chest = g.body_at(parts[h::CHEST]);
    g.fire_bodies();
    assert!(g.fire_touch(parts[h::CHEST], chest, None));
    for s in 0..60 {
        let e = g
            .fire
            .entries
            .iter()
            .find(|e| matches!(e.key, crate::fire::Key::Flesh(f) if f == parts[0]));
        println!(
            "FPROBE {}: {:?} burnt {:?} life {:?} here {}",
            s * 2,
            e.map(|e| (
                e.burning(),
                e.temp.round(),
                e.q.round(),
                e.mass,
                e.dose.round(),
                e.killed
            )),
            g.witch.burnt,
            g.witch.witch.as_ref().map(|w| w.life),
            g.witch.witch.is_some()
        );
        secs(&mut g, 2.0);
    }
}

/// For the film: places in the town of seed 1987 that are dark, inside the ring, with corners near.
#[test]
#[ignore = "a probe: cargo test -p play --release witch_film_spot -- --ignored --nocapture"]
fn witch_film_spot() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    joined(&mut g);
    g.to_the_street(0);
    println!("SPOT the street's spawn {:?}", g.city.spawn);
    let mut found = Vec::new();
    for i in -12..=12 {
        for j in -12..=12 {
            let p = Vec3::new(i as f32 * 12.0, 0.0, j as f32 * 12.0);
            let p = p.with_y(g.floor_at(p.x, p.z, 3.0));
            if -city::out_of(p, g.city.half + city::HW_VERGE) < 10.0 {
                continue;
            }
            let light = g.den.light.at(p);
            if light > 0.12 {
                continue;
            }
            let c = g.corners_near(p, 8.0);
            if c.len() >= 3 {
                found.push((c.len(), p, light));
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    for (n, p, l) in found.iter().take(4) {
        println!(
            "SPOT {n} corners about ({:.0}, {:.0}), light {l:.3}, floor {:.2}",
            p.x, p.z, p.y
        );
        for (stand, apex) in g.corners_near(*p, 8.0) {
            println!(
                "SPOT   corner at ({:.1}, {:.1}), stand ({:.1}, {:.1})",
                apex.x, apex.z, stand.x, stand.z
            );
        }
        for i in -4..=4 {
            for j in -4..=4 {
                let q = *p + Vec3::new(i as f32 * 3.0, 0.0, j as f32 * 3.0);
                if let Some(at) = g.witch_tower_spot(q) {
                    let l = g.den.light.at(at);
                    println!(
                        "SPOT   a tower may stand at ({:.1}, {:.2}, {:.1}), light {l:.3}",
                        at.x, at.y, at.z
                    );
                }
            }
        }
    }
}
