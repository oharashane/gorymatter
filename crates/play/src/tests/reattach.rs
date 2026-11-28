//! A zombie puts a limb back on (D-206, `reattach.rs`). The scenes are on the far floor
//! (`tests::smart::quiet`: the town's horde taken away), the player far off where no zombie sees
//! them unless a scene says, the zombies kept awake.
//!
//!     cargo test -p play --release tests::reattach -- --nocapture
//!     cargo test -p play --release reattach_town_measured -- --ignored --nocapture
//!     cargo test -p play --release reattach_walk_measured -- --ignored --nocapture

use super::*;
use crate::reattach::{Socket, Stump, fits, piece_top, stumps};
use crate::spider::tests::AT;
use crate::tests::smart::{put, quiet};

/// The far floor, quiet, the player 60 m off (unseen), zombies kept awake, the sun up.
pub(crate) fn floor() -> Game {
    let mut g = quiet();
    g.sleep.zombies_off = true;
    put(&mut g, AT + Vec3::new(0.0, 0.0, 60.0));
    g.step();
    g
}

/// A city zombie made at `at` facing `yaw` (on the city zombie's 16_15 walk, size 1), smart or
/// dumb, settled.
pub(crate) fn zombie_at(g: &mut Game, at: Vec3, yaw: f32, smart: bool) -> usize {
    g.spawn_zombie_as(0, 0, Variant::default(), false, at, yaw)
        .expect("a zombie");
    let z = g.zombies.len() - 1;
    g.zombies[z].wits = if smart {
        crate::smart::Wits::smart()
    } else {
        crate::smart::Wits::default()
    };
    for _ in 0..30 {
        g.step();
    }
    z
}

/// Zombie `z` taken out of the world, its drawn parts with it (what it shed stays).
pub(crate) fn take_away(g: &mut Game, z: usize) {
    let zb = g.zombies.remove(z);
    for &part in &zb.body.parts {
        for o in 0..g.objs.len() {
            if g.objs[o].alive && g.objs[o].body == Some(part) {
                g.objs[o].alive = false;
                g.removed.push(o);
            }
        }
    }
    let _ = g.world.remove_ragdoll(zb.body.id);
}

/// Piece `pi` taken out of the world, its drawn parts with it.
pub(crate) fn take_piece(g: &mut Game, pi: usize) {
    let b = g.pieces.remove(pi);
    for o in 0..g.objs.len() {
        if g.objs[o].alive && g.objs[o].body.is_some_and(|x| b.parts.contains(&x)) {
            g.objs[o].alive = false;
            g.removed.push(o);
        }
    }
    let _ = g.world.remove_ragdoll(b.id);
}

/// A limb lying at `at`: zombie kind `kind`'s part `part` cut off (with what hangs from it) and the
/// zombie taken away. Settled 2 s. The piece's index.
pub(crate) fn limb_at(g: &mut Game, kind: usize, at: Vec3, part: usize) -> usize {
    if kind == 0 {
        zombie_at(g, at, 0.0, false);
    } else {
        g.spawn_zombie_of(kind, at, 0.0).expect("a donor");
        for _ in 0..30 {
            g.step();
        }
    }
    let z = g.zombies.len() - 1;
    let before = g.pieces.len();
    g.cut_zombie(z, part).expect("cut");
    assert_eq!(g.pieces.len(), before + 1, "one piece cut off");
    take_away(g, z);
    for _ in 0..120 {
        g.step();
    }
    g.pieces.len() - 1
}

/// A crawler at `at` facing `yaw` without `part` (its own piece taken away unless `keep`), smart or
/// dumb, its crawl wished along its facing, come to rest and crawling.
pub(crate) fn crawler(
    g: &mut Game,
    at: Vec3,
    yaw: f32,
    part: usize,
    smart: bool,
    keep: bool,
) -> usize {
    let z = zombie_at(g, at, yaw, smart);
    let before = g.pieces.len();
    g.cut_zombie(z, part).expect("cut");
    if !keep {
        take_piece(g, before);
    }
    if let Some(b) = g.zombies[z].brain.as_mut() {
        b.wish = Quat::from_rotation_y(yaw) * Vec3::Z;
    }
    z
}

/// Steps until `done` or `secs` pass; the seconds it took, if it did.
pub(crate) fn until(g: &mut Game, secs: f32, mut done: impl FnMut(&Game) -> bool) -> Option<f32> {
    for t in 0..(secs / DT) as u32 {
        g.step();
        if done(g) {
            return Some(t as f32 * DT);
        }
    }
    None
}

/// What each reattach was, for a print.
fn said(g: &Game) -> String {
    format!(
        "{:?}; begun {}, gripped {}, gave up {:?}, dropped {}",
        g.reattach
            .done
            .iter()
            .map(|d| format!(
                "{} {} {:?} foreign {} at {:.1} s ({:.1} s in hand), gap {:.3} m",
                if d.smart { "smart" } else { "dumb" },
                h::PARTS[d.part].name,
                d.socket,
                d.foreign,
                d.secs,
                d.held_secs,
                d.gap
            ))
            .collect::<Vec<_>>(),
        g.reattach.begun,
        g.reattach.gripped,
        g.reattach.gave_up,
        g.reattach.dropped
    )
}

/// What fits what: a whole arm a shoulder, a forearm an elbow, a leg a hip, the far side of a bone
/// cut through that bone, an arm either side's ("either arm fine", 2026-11-27); not an arm a hip, a
/// forearm a shoulder, a left leg a right hip, a head anything.
#[test]
fn what_fits_what() {
    assert!(fits(h::UPPER_ARM_L, h::UPPER_ARM_L));
    assert!(fits(h::UPPER_ARM_L, h::UPPER_ARM_R));
    assert!(fits(h::FOREARM_R, h::FOREARM_L));
    assert!(fits(h::THIGH_R, h::THIGH_R));
    assert!(!fits(h::THIGH_L, h::THIGH_R));
    assert!(!fits(h::SHIN_R, h::SHIN_L));
    assert!(!fits(h::UPPER_ARM_L, h::THIGH_L));
    assert!(!fits(h::FOREARM_L, h::UPPER_ARM_L));
    assert!(!fits(h::FOREARM_R, h::UPPER_ARM_L));
    assert!(!fits(h::UPPER_ARM_R, h::FOREARM_R));
    let spec = h::Spec::from_name("bodies/city-zombie.gmbd").expect("the city zombie");
    let cut = |names: &[&str]| {
        let mut s = (*spec).clone();
        s.cut(names).unwrap();
        s
    };
    let arm = cut(&["upper_arm_l", "forearm_l"]);
    assert_eq!(
        stumps(&arm),
        vec![Stump {
            part: h::UPPER_ARM_L,
            socket: Socket::Joint
        }]
    );
    // (a piece: everything but its limb cut)
    let only = |keep: &[usize]| {
        let mut s = (*spec).clone();
        let names: Vec<&str> = (0..h::PART_COUNT)
            .filter(|i| !keep.contains(i) && *i != h::PELVIS)
            .map(|i| h::PARTS[i].name)
            .collect();
        s.cut(&names).unwrap();
        s.parts[h::PELVIS].cut = true;
        s
    };
    assert_eq!(
        piece_top(&only(&[h::UPPER_ARM_L, h::FOREARM_L])),
        Some((h::UPPER_ARM_L, Socket::Joint))
    );
    assert_eq!(
        piece_top(&only(&[h::FOREARM_R])),
        Some((h::FOREARM_R, Socket::Joint))
    );
    assert_eq!(
        piece_top(&only(&[h::THIGH_L, h::SHIN_L, h::FOOT_L])),
        Some((h::THIGH_L, Socket::Joint))
    );
    assert_eq!(piece_top(&only(&[h::HEAD])), None);
    assert_eq!(piece_top(&only(&[h::CHEST, h::HEAD])), None);
    // (a bone cut through: the near side keeps its joint, the far side does not)
    let mut near = (*spec).clone();
    let mut q = near.parts[h::UPPER_ARM_L].clone();
    let plane = q.trimmed([0.0, 1.0, 0.0, 0.0]).expect("cut through");
    let j = crate::slice::joint_local(&near, h::UPPER_ARM_L);
    let plane = if Vec3::new(plane[0], plane[1], plane[2]).dot(j) > plane[3] {
        let mut q2 = near.parts[h::UPPER_ARM_L].clone();
        let p = q2.trimmed([0.0, -1.0, 0.0, 0.0]).unwrap();
        q = q2;
        p
    } else {
        plane
    };
    near.parts[h::UPPER_ARM_L] = q;
    near.cut(&["forearm_l"]).unwrap();
    assert_eq!(
        stumps(&near),
        vec![Stump {
            part: h::UPPER_ARM_L,
            socket: Socket::Cut
        }]
    );
    let mut far = only(&[h::UPPER_ARM_L, h::FOREARM_L]);
    far.parts[h::UPPER_ARM_L].trim_by([-plane[0], -plane[1], -plane[2], -plane[3]]);
    assert_eq!(piece_top(&far), Some((h::UPPER_ARM_L, Socket::Cut)));
}

/// A smart crawler without its left arm sees another zombie's left arm lying 3 m off to its side,
/// crawls to it, picks it up with its right hand, holds it to its shoulder and it takes: the arm is
/// its own again, a real joint at its shoulder, and whole it gets up.
#[test]
fn a_smart_zombie_fetches_a_nearby_arm_and_puts_it_on() {
    let mut g = floor();
    let at = AT + Vec3::new(5.0, 0.0, 0.0);
    let pi = limb_at(&mut g, 0, at + Vec3::new(3.0, 0.0, 0.0), h::UPPER_ARM_L);
    let arm_kg = g.pieces[pi].spec.mass * g.pieces[pi].spec.parts[h::UPPER_ARM_L].mass_fraction;
    let z = crawler(&mut g, at, 0.0, h::UPPER_ARM_L, true, false);
    let serial = g.zombies[z].serial;
    let took = until(&mut g, 60.0, |g| !g.reattach.done.is_empty());
    println!("REATTACH smart: put on after {took:?} s; {}", said(&g));
    let zi = g.zombies.iter().position(|q| q.serial == serial).unwrap();
    let spec = &g.zombies[zi].body.spec;
    assert!(took.is_some(), "it put the arm on");
    assert!(!spec.parts[h::UPPER_ARM_L].lost() && !spec.parts[h::FOREARM_L].lost());
    assert!(g.reattach.done[0].foreign, "another zombie's arm");
    let kg = spec.mass * spec.parts[h::UPPER_ARM_L].mass_fraction;
    assert!(
        (kg - arm_kg).abs() < 1e-3,
        "the arm weighs what it did: {kg} against {arm_kg}"
    );
    assert!(g.pieces.is_empty(), "the piece is gone into the zombie");
    // the shoulder holds: the arm's joint stays on the chest's socket
    let gap_most = (0..120)
        .map(|_| {
            g.step();
            let zi = g.zombies.iter().position(|q| q.serial == serial).unwrap();
            let zb = &g.zombies[zi].body;
            let (cp, cr) = pose(&g.world, zb.parts[h::CHEST]).unwrap();
            let (up, ur) = pose(&g.world, zb.parts[h::UPPER_ARM_L]).unwrap();
            let socket = cp + cr * crate::slice::child_joint(&zb.spec, h::CHEST, h::UPPER_ARM_L);
            let joint = up + ur * crate::slice::joint_local(&zb.spec, h::UPPER_ARM_L);
            socket.distance(joint)
        })
        .fold(0.0f32, f32::max);
    println!(
        "REATTACH smart: the shoulder's joint at most {gap_most:.3} m off its socket over 2 s"
    );
    assert!(gap_most < 0.03);
    // whole again, it gets up
    let up = until(&mut g, 20.0, |g| {
        g.zombies
            .iter()
            .find(|q| q.serial == serial)
            .and_then(|q| q.brain.as_ref())
            .is_some_and(|b| b.want != Gait::Crawl && b.now == brain::Now::Skill)
    });
    println!("REATTACH smart: on its feet {up:?} s later");
    assert!(up.is_some(), "whole again, it stands");
}

/// A smart crawler without its left arm fetches another zombie's right arm lying 3 m off to its side
/// and puts it on its left shoulder (the owner, 2026-11-27: "either arm fine"): turned half round,
/// the arm hangs out on its left, a real joint at the shoulder, and whole it gets up.
#[test]
fn a_right_arm_fits_a_left_shoulder() {
    let mut g = floor();
    let at = AT + Vec3::new(5.0, 0.0, 0.0);
    let pi = limb_at(&mut g, 0, at + Vec3::new(3.0, 0.0, 0.0), h::UPPER_ARM_R);
    let arm_kg = g.pieces[pi].spec.mass * g.pieces[pi].spec.parts[h::UPPER_ARM_R].mass_fraction;
    let z = crawler(&mut g, at, 0.0, h::UPPER_ARM_L, true, false);
    let serial = g.zombies[z].serial;
    let took = until(&mut g, 60.0, |g| !g.reattach.done.is_empty());
    println!("REATTACH other side: put on after {took:?} s; {}", said(&g));
    assert!(took.is_some(), "it put the right arm on its left shoulder");
    assert_eq!(g.reattach.done[0].part, h::UPPER_ARM_L);
    let zi = g.zombies.iter().position(|q| q.serial == serial).unwrap();
    let spec = &g.zombies[zi].body.spec;
    assert!(!spec.parts[h::UPPER_ARM_L].lost() && !spec.parts[h::FOREARM_L].lost());
    let kg = spec.mass * spec.parts[h::UPPER_ARM_L].mass_fraction;
    assert!(
        (kg - arm_kg).abs() < 1e-3,
        "the arm weighs what it did: {kg} against {arm_kg}"
    );
    assert!(g.pieces.is_empty(), "the piece is gone into the zombie");
    // the shoulder holds, and the upper arm is out on the left (the chest's +X), not through the
    // chest
    let (mut gap_most, mut out_least) = (0.0f32, f32::INFINITY);
    for _ in 0..120 {
        g.step();
        let zi = g.zombies.iter().position(|q| q.serial == serial).unwrap();
        let zb = &g.zombies[zi].body;
        let (cp, cr) = pose(&g.world, zb.parts[h::CHEST]).unwrap();
        let (up, ur) = pose(&g.world, zb.parts[h::UPPER_ARM_L]).unwrap();
        let socket = cp + cr * crate::slice::child_joint(&zb.spec, h::CHEST, h::UPPER_ARM_L);
        let joint = up + ur * crate::slice::joint_local(&zb.spec, h::UPPER_ARM_L);
        gap_most = gap_most.max(socket.distance(joint));
        let left = cr * Vec3::X;
        out_least = out_least.min((up - cp).dot(left));
    }
    println!(
        "REATTACH other side: the shoulder's joint at most {gap_most:.3} m off its socket, the upper arm's middle at least {out_least:.3} m out to the left of the chest's middle, over 2 s"
    );
    assert!(gap_most < 0.03);
    assert!(out_least > 0.1, "the arm hangs out on its left");
    let up = until(&mut g, 20.0, |g| {
        g.zombies
            .iter()
            .find(|q| q.serial == serial)
            .and_then(|q| q.brain.as_ref())
            .is_some_and(|b| b.want != Gait::Crawl && b.now == brain::Now::Skill)
    });
    println!("REATTACH other side: on its feet {up:?} s later");
    assert!(up.is_some(), "whole again, it stands");
}

/// A smart crawler without its left leg (off at the hip) fetches another zombie's left leg lying
/// 2.5 m off and puts it on at its hip: holding it, its trunk curls to that side and brings its
/// shoulder down toward the hip (`reattach_fetch_probe` with `RA_PART=8` counts it from six ways
/// round; before the curl it was taken in hand and never got on, D-206).
#[test]
fn a_legless_crawler_puts_a_leg_back() {
    let mut g = floor();
    let at = AT + Vec3::new(5.0, 0.0, 0.0);
    limb_at(&mut g, 0, at + Vec3::new(1.5, 0.0, 2.0), h::THIGH_L);
    let z = crawler(&mut g, at, 0.0, h::THIGH_L, true, false);
    let serial = g.zombies[z].serial;
    let took = until(&mut g, 60.0, |g| !g.reattach.done.is_empty());
    println!(
        "REATTACH leg by itself: put on after {took:?} s; {}",
        said(&g)
    );
    assert!(took.is_some(), "it put the leg on");
    let zi = g.zombies.iter().position(|q| q.serial == serial).unwrap();
    assert!(!g.zombies[zi].body.spec.parts[h::THIGH_L].lost());
}

/// A dumb crawler leaves an arm lying 3 m off to its side, and takes one lying in its way: 1.6 m
/// ahead where it crawls, under its free arm's side (0.35 m to its right; one straight ahead of its
/// chest it crawled onto and lay on, D-206).
#[test]
fn a_dumb_zombie_only_takes_one_it_comes_across() {
    let mut g = floor();
    let at = AT + Vec3::new(5.0, 0.0, 0.0);
    // off its way: 3 m to its side
    limb_at(&mut g, 0, at + Vec3::new(3.0, 0.0, 0.0), h::UPPER_ARM_L);
    let z = crawler(&mut g, at, 0.0, h::UPPER_ARM_L, false, false);
    let serial = g.zombies[z].serial;
    let side = until(&mut g, 25.0, |g| g.reattach.begun > 0);
    println!(
        "REATTACH dumb: one 3 m to its side: begun {side:?}; {}",
        said(&g)
    );
    assert!(side.is_none(), "it leaves one off its way");
    // in its way: lying ahead of it where it crawls
    let zi = g.zombies.iter().position(|q| q.serial == serial).unwrap();
    let (p, _) = pose(&g.world, g.zombies[zi].body.parts[h::CHEST]).unwrap();
    let way = g.zombies[zi].brain.as_ref().unwrap().wish;
    for pi in (0..g.pieces.len()).rev() {
        take_piece(&mut g, pi);
    }
    let right = way.cross(Vec3::Y).normalize();
    limb_at(
        &mut g,
        0,
        (p + way * 1.6 + right * 0.35).with_y(0.0),
        h::UPPER_ARM_L,
    );
    let took = until(&mut g, 40.0, |g| !g.reattach.done.is_empty());
    println!(
        "REATTACH dumb: one in its way: put on after {took:?} s; {}",
        said(&g)
    );
    assert!(took.is_some(), "it takes one it comes across");
}

/// A bigger zombie's arm (the strong zombie's, a twentieth bigger, darker) fits a city zombie's
/// shoulder on the same side: it keeps its own mass and colour, and its shoulder is the city
/// zombie's joint.
#[test]
fn a_foreign_limb_fits() {
    let mut g = floor();
    let strong = g
        .kits
        .iter()
        .position(|k| k.model == "city-zombie-strong")
        .expect("the strong zombie");
    let at = AT + Vec3::new(5.0, 0.0, 0.0);
    let pi = limb_at(
        &mut g,
        strong,
        at + Vec3::new(-3.0, 0.0, 0.0),
        h::UPPER_ARM_R,
    );
    let donor = g.pieces[pi].spec.clone();
    let z = crawler(&mut g, at, 0.0, h::UPPER_ARM_R, true, false);
    let serial = g.zombies[z].serial;
    let took = until(&mut g, 60.0, |g| !g.reattach.done.is_empty());
    println!("REATTACH foreign: put on after {took:?} s; {}", said(&g));
    assert!(took.is_some(), "it put the strong zombie's arm on");
    let zi = g.zombies.iter().position(|q| q.serial == serial).unwrap();
    let spec = &g.zombies[zi].body.spec;
    for i in [h::UPPER_ARM_R, h::FOREARM_R] {
        let (kg, was) = (
            spec.mass * spec.parts[i].mass_fraction,
            donor.mass * donor.parts[i].mass_fraction,
        );
        assert!(
            (kg - was).abs() < 1e-3,
            "{}: {kg} kg against {was}",
            h::PARTS[i].name
        );
        assert_eq!(spec.parts[i].geometry, donor.parts[i].geometry);
    }
    assert!(g.reattach.done[0].foreign);
    // drawn in the strong zombie's darker colour, as the zombie's own
    let arm = g.zombies[zi].body.parts[h::UPPER_ARM_R];
    let o = g
        .objs
        .iter()
        .find(|o| o.alive && o.body == Some(arm))
        .expect("the arm drawn");
    assert_eq!(o.parts[0].colour["tint"], json!(STRONG_TINT));
    assert_eq!(o.parts[0].colour["zg"], json!(serial));
}

/// A leg put back on a crawler that lost it at the hip: whole, it gets up and walks to the player
/// it sees, on the leg.
#[test]
fn a_reattached_leg_walks() {
    let mut g = floor();
    g.flip_sun(0);
    let at = AT + Vec3::new(0.0, 0.0, 10.0);
    put(&mut g, at + Vec3::new(0.0, 0.0, 12.0));
    let z = crawler(&mut g, at, 0.0, h::THIGH_L, false, true);
    let serial = g.zombies[z].serial;
    g.reattach.off = true;
    for _ in 0..60 {
        g.step();
    }
    let zi = g.zombies.iter().position(|q| q.serial == serial).unwrap();
    let pi = g.pieces.len() - 1;
    let stump = stumps(&g.zombies[zi].body.spec)[0];
    assert_eq!(stump.part, h::THIGH_L);
    g.put_on(zi, pi, stump).expect("put on");
    let start = pose(&g.world, g.zombies[zi].body.parts[h::PELVIS])
        .unwrap()
        .0;
    let feet = crate::tests::smart::feet(&g).unwrap();
    let walking = until(&mut g, 30.0, |g| {
        g.zombies
            .iter()
            .find(|q| q.serial == serial)
            .and_then(|q| q.brain.as_ref())
            .is_some_and(|b| b.want == Gait::Walk && b.now == brain::Now::Skill)
    });
    for _ in 0..(8.0 / DT) as usize {
        g.step();
    }
    let zi = g.zombies.iter().position(|q| q.serial == serial).unwrap();
    let now = pose(&g.world, g.zombies[zi].body.parts[h::PELVIS])
        .unwrap()
        .0;
    let nearer = (start - feet).with_y(0.0).length() - (now - feet).with_y(0.0).length();
    let foot = pose(&g.world, g.zombies[zi].body.parts[h::FOOT_L])
        .unwrap()
        .0;
    let b = g.zombies[zi].brain.as_ref().unwrap();
    println!(
        "REATTACH leg: walking {walking:?} s after; 8 s on {nearer:.2} m nearer the player, pelvis {:.2} m up, its left foot {:.2} m up, falls {}, now {:?}",
        now.y, foot.y, b.falls, b.now
    );
    assert!(walking.is_some(), "it walks");
    assert!(nearer > 1.5, "it walks toward the player: {nearer:.2} m");
}

/// A limb put back on comes off again like any: cut, it falls as a piece with the part, and the
/// zombie crawls again.
#[test]
fn a_limb_put_back_comes_off_again() {
    let mut g = floor();
    let at = AT + Vec3::new(5.0, 0.0, 0.0);
    let z = crawler(&mut g, at, 0.0, h::UPPER_ARM_L, false, true);
    let serial = g.zombies[z].serial;
    g.reattach.off = true;
    for _ in 0..60 {
        g.step();
    }
    let zi = g.zombies.iter().position(|q| q.serial == serial).unwrap();
    let stump = stumps(&g.zombies[zi].body.spec)[0];
    g.put_on(zi, g.pieces.len() - 1, stump).expect("put on");
    for _ in 0..60 {
        g.step();
    }
    let zi = g.zombies.iter().position(|q| q.serial == serial).unwrap();
    assert!(!g.zombies[zi].body.spec.parts[h::UPPER_ARM_L].lost());
    let before = g.pieces.len();
    g.cut_zombie(zi, h::UPPER_ARM_L).expect("cut again");
    let zi = g.zombies.iter().position(|q| q.serial == serial).unwrap();
    let crawls = g.zombies[zi]
        .brain
        .as_ref()
        .is_some_and(|b| b.want == Gait::Crawl);
    let top = g.pieces.get(before).and_then(|b| piece_top(&b.spec));
    println!(
        "REATTACH again: pieces {before} then {}, its top {top:?}, crawls {crawls}",
        g.pieces.len()
    );
    assert_eq!(top, Some((h::UPPER_ARM_L, Socket::Joint)));
    assert!(crawls);
    assert!(g.zombies[zi].body.spec.parts[h::UPPER_ARM_L].cut);
}

/// What does not fit is left: a crawler without its whole left arm, a right forearm and a leg lying
/// by it (a right arm would fit: "either arm fine", `a_right_arm_fits_a_left_shoulder`).
#[test]
fn a_limb_that_does_not_fit_is_left() {
    let mut g = floor();
    let at = AT + Vec3::new(5.0, 0.0, 0.0);
    limb_at(&mut g, 0, at + Vec3::new(1.0, 0.0, 1.0), h::FOREARM_R);
    limb_at(&mut g, 0, at + Vec3::new(-1.0, 0.0, 1.0), h::THIGH_L);
    let _ = crawler(&mut g, at, 0.0, h::UPPER_ARM_L, true, false);
    let begun = until(&mut g, 15.0, |g| g.reattach.begun > 0);
    println!("REATTACH misfit: begun {begun:?}; {}", said(&g));
    assert!(begun.is_none());
}

/// Where a body can lie at `at` or near it: the first place, going round `at` in rings of half a
/// metre, where a standing zombie's capsule (1.8 m tall, 0.35 m round, 5 cm up) overlaps nothing
/// (the town's buildings, cars and props), as `mix`'s `clear_start`.
fn clear_near(g: &Game, at: Vec3) -> Vec3 {
    const HEIGHT: f32 = 1.8;
    const RADIUS: f32 = 0.35;
    let capsule = Shape::new_capsule(HEIGHT / 2.0 - RADIUS, RADIUS).expect("a capsule");
    for ring in 0..20 {
        let n = (ring * 6).max(1);
        for k in 0..n {
            let a = k as f32 / n as f32 * std::f32::consts::TAU;
            let p = at + Vec3::new(a.cos(), 0.0, a.sin()) * (0.5 * ring as f32);
            let floor = g.floor_at(p.x, p.z, p.y + 3.0);
            let p = p.with_y(floor);
            let q = oxijolt::CollideShape::new(
                &capsule,
                (p + Vec3::Y * (HEIGHT / 2.0 + 0.05)).into(),
                Quat::IDENTITY.into(),
            );
            if g.world
                .collide_shape(&q, &QueryFilter::new())
                .is_ok_and(|hits| hits.is_empty())
            {
                return p;
            }
        }
    }
    at
}

/// The town with limbs lying about (D-206's measure): `RA_CRAWLERS` (12) crawlers, half smart and
/// half dumb, each missing one limb (a whole arm, a forearm, a whole leg or a shin, either side, in
/// turn), their own pieces taken away, set about a street 40 m from where players start (the player
/// standing there, unseen at night); one fitting limb for each lying within `RA_SPREAD` (12) m of the
/// street's middle, and a head, a misfit, for every three; `RA_SECS` (180) s. How many smart and
/// dumb put a limb on, how long it took (from the scene's start and from the job's), what they gave
/// up, and what `reattach_tick` cost a tick on the CPU.
#[test]
#[ignore]
fn reattach_town_measured() {
    let seeds: Vec<u32> = crate::tests::smart::list("RA_SEEDS", "1987,7");
    let secs: f32 = crate::tests::smart::list("RA_SECS", "180")[0];
    let n: usize = crate::tests::smart::list("RA_CRAWLERS", "12")[0];
    let spread: f32 = crate::tests::smart::list("RA_SPREAD", "12")[0];
    let out = crate::tests::smart::pool(&seeds, |&seed| {
        let mut g = Game::new(seed, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        drop(rx);
        g.join(tx);
        g.to_the_street(0);
        crate::tests::smart::clear(&mut g);
        g.sleep.zombies_off = true;
        // (nobody puts a limb on while the scene is set: setting it takes a minute of steps, in
        // which the first crawlers set down went for limbs and one was whole before the clock)
        g.reattach.off = true;
        for _ in 0..30 {
            g.step();
        }
        let start = crate::tests::smart::feet(&g).expect("the player stands");
        // the street's middle: 40 m off along the street the player starts in, at a clear place
        let mid = clear_near(&g, start + Vec3::new(0.0, 0.0, -40.0));
        let mut seedr = seed as u64 | 1;
        let mut r = move || {
            seedr ^= seedr << 13;
            seedr ^= seedr >> 7;
            seedr ^= seedr << 17;
            (seedr % 10_000) as f32 / 10_000.0
        };
        const LOST: [usize; 8] = [
            h::UPPER_ARM_L,
            h::THIGH_R,
            h::FOREARM_R,
            h::SHIN_L,
            h::UPPER_ARM_R,
            h::THIGH_L,
            h::FOREARM_L,
            h::SHIN_R,
        ];
        let mut serials = Vec::new();
        for i in 0..n {
            let a = r() * std::f32::consts::TAU;
            let at = clear_near(
                &g,
                mid + Vec3::new(a.cos(), 0.0, a.sin()) * (spread * r().sqrt()),
            );
            let z = crawler(
                &mut g,
                at,
                r() * std::f32::consts::TAU,
                LOST[i % LOST.len()],
                i % 2 == 0,
                false,
            );
            serials.push((g.zombies[z].serial, i % 2 == 0));
        }
        let mut limbs = 0;
        for i in 0..n {
            let a = r() * std::f32::consts::TAU;
            let at = clear_near(
                &g,
                mid + Vec3::new(a.cos(), 0.0, a.sin()) * (spread * r().sqrt()),
            );
            limb_at(&mut g, 0, at, LOST[i % LOST.len()]);
            limbs += 1;
            if i % 3 == 0 {
                let a = r() * std::f32::consts::TAU;
                let at = clear_near(
                    &g,
                    mid + Vec3::new(a.cos(), 0.0, a.sin()) * (spread * r().sqrt()),
                );
                limb_at(&mut g, 0, at, h::HEAD);
            }
        }
        // (the scene's clock from here: every zombie set down and every limb lying)
        g.reattach.off = false;
        g.reattach.jobs.clear();
        g.reattach.done.clear();
        g.reattach.begun = 0;
        g.reattach.gripped = 0;
        g.reattach.gave_up = [0; 3];
        g.reattach.dropped = 0;
        g.reattach.cost_ns = 0;
        g.reattach.cost_ticks = 0;
        let t0 = g.tick;
        let mut most_ns = 0u64;
        for _ in 0..(secs / DT) as u64 {
            let before = g.reattach.cost_ns;
            g.step();
            most_ns = most_ns.max(g.reattach.cost_ns - before);
            if g.players[0].mode == Mode::Walk
                && crate::tests::smart::feet(&g).is_some_and(|p| p.distance(start) > 1.5)
            {
                put(&mut g, start);
            }
        }
        let tally = |smart: bool| {
            let mine: Vec<&crate::reattach::Done> = g
                .reattach
                .done
                .iter()
                .filter(|d| d.smart == smart)
                .collect();
            let from_start: Vec<f32> = mine.iter().map(|d| (d.tick - t0) as f32 * DT).collect();
            let job: Vec<f32> = mine.iter().map(|d| d.secs).collect();
            let foreign = mine.iter().filter(|d| d.foreign).count();
            (mine.len(), from_start, job, foreign)
        };
        let (s, d) = (tally(true), tally(false));
        let whole = g
            .zombies
            .iter()
            .filter(|z| serials.iter().any(|s| s.0 == z.serial) && stumps(&z.body.spec).is_empty())
            .count();
        format!(
            "seed {seed}: {n} crawlers ({} smart), {limbs} fitting limbs and {} heads, {secs} s. Smart put on {} ({} another's) at {:?} s from the start, {:?} s from the job's; dumb {} at {:?} s, {:?} s. Whole at the end {whole}. Jobs begun {}, taken in hand {}, given up seeking/reaching/holding {:?}, pulled from a hand {}. reattach_tick on the CPU: {:.1} µs a tick on average, {:.0} µs at most",
            serials.iter().filter(|s| s.1).count(),
            n.div_ceil(3),
            s.0,
            s.3,
            s.1.iter()
                .map(|x| (x * 10.0).round() / 10.0)
                .collect::<Vec<_>>(),
            s.2.iter()
                .map(|x| (x * 10.0).round() / 10.0)
                .collect::<Vec<_>>(),
            d.0,
            d.1.iter()
                .map(|x| (x * 10.0).round() / 10.0)
                .collect::<Vec<_>>(),
            d.2.iter()
                .map(|x| (x * 10.0).round() / 10.0)
                .collect::<Vec<_>>(),
            g.reattach.begun,
            g.reattach.gripped,
            g.reattach.gave_up,
            g.reattach.dropped,
            g.reattach.cost_ns as f64 / 1000.0 / g.reattach.cost_ticks.max(1) as f64,
            most_ns as f64 / 1000.0
        )
    });
    for line in out {
        println!("REATTACH TOWN: {line}");
    }
}

/// Walk stability after a limb is put back on (D-206's measure): a city zombie walking after the
/// player kept 6 m ahead of it on a course turning at 0.2 rad/s, `RA_WALK_SECS` (60) s, on the far
/// floor by day, `RA_WALK_RUNS` (5) runs each: whole; its own left arm put back; the strong zombie's
/// left arm put on; its own left leg put back; and without its left arm, walking on its walk (the
/// game crawls it). Falls a zombie-minute and the share of the time down.
#[test]
#[ignore]
fn reattach_walk_measured() {
    let secs: f32 = crate::tests::smart::list("RA_WALK_SECS", "60")[0];
    let runs: usize = crate::tests::smart::list("RA_WALK_RUNS", "5")[0];
    const KINDS: [&str; 5] = [
        "whole",
        "own arm back",
        "strong's arm on",
        "own leg back",
        "no arm, walking",
    ];
    let mut jobs = Vec::new();
    for k in 0..KINDS.len() {
        for run in 0..runs {
            jobs.push((k, run));
        }
    }
    let out = crate::tests::smart::pool(&jobs, |&(k, run)| {
        let mut g = floor();
        g.flip_sun(0);
        g.reattach.off = true;
        let yaw = run as f32 * 1.3;
        let at = AT + Vec3::new(0.0, 0.0, -20.0);
        let strong = g
            .kits
            .iter()
            .position(|q| q.model == "city-zombie-strong")
            .expect("the strong zombie");
        let donor = (k == 2).then(|| {
            limb_at(
                &mut g,
                strong,
                at + Vec3::new(30.0, 0.0, 0.0),
                h::UPPER_ARM_L,
            )
        });
        let z = match k {
            0 => zombie_at(&mut g, at, yaw, false),
            1 | 2 => crawler(&mut g, at, yaw, h::UPPER_ARM_L, false, k == 1),
            3 => crawler(&mut g, at, yaw, h::THIGH_L, false, true),
            _ => crawler(&mut g, at, yaw, h::UPPER_ARM_L, false, false),
        };
        let serial = g.zombies[z].serial;
        for _ in 0..30 {
            g.step();
        }
        let zi = g.zombies.iter().position(|q| q.serial == serial).unwrap();
        match k {
            1 | 3 => {
                let stump = stumps(&g.zombies[zi].body.spec)[0];
                let pi = g.pieces.len() - 1;
                g.put_on(zi, pi, stump).expect("put on");
            }
            2 => {
                let stump = stumps(&g.zombies[zi].body.spec)[0];
                g.put_on(zi, donor.unwrap(), stump).expect("put on");
            }
            4 => {
                // (walking without its arm, as the strong zombie does: its kit's walk, down)
                let kit = &g.kits[g.zombies[zi].kind];
                let skills = kit.skills_walking(g.zombies[zi].walk);
                let mut b = brain::Brain::new(skills, kit.side, Gait::Idle, Vec3::Z);
                b.down();
                g.zombies[zi].brain = Some(b);
            }
            _ => {}
        }
        // up first (a minute at most), then the measured walk
        let up = until(&mut g, 60.0, |g| {
            g.zombies
                .iter()
                .find(|q| q.serial == serial)
                .and_then(|q| q.brain.as_ref())
                .is_some_and(|b| b.now == brain::Now::Skill && b.want != Gait::Crawl)
        });
        // (one gone from the world, stuck dead or taken away, is counted as gone, not measured)
        let Some(zi) = g.zombies.iter().position(|q| q.serial == serial) else {
            return (k, None);
        };
        let falls0 = g.zombies[zi].brain.as_ref().map_or(0, |b| b.falls);
        let mut down = 0u32;
        let n = (secs / DT) as u32;
        for t in 0..n {
            let Some(zi) = g.zombies.iter().position(|q| q.serial == serial) else {
                return (k, None);
            };
            let p = pose(&g.world, g.zombies[zi].body.parts[h::PELVIS])
                .unwrap()
                .0;
            let way = Quat::from_rotation_y(yaw + 0.2 * t as f32 * DT) * Vec3::Z;
            if t % 30 == 0 {
                put(&mut g, (p + way * 6.0).with_y(0.0));
            }
            g.step();
            let Some(zi) = g.zombies.iter().position(|q| q.serial == serial) else {
                return (k, None);
            };
            if g.zombies[zi]
                .brain
                .as_ref()
                .is_some_and(|b| b.now != brain::Now::Skill)
            {
                down += 1;
            }
        }
        let Some(zi) = g.zombies.iter().position(|q| q.serial == serial) else {
            return (k, None);
        };
        let falls = g.zombies[zi].brain.as_ref().map_or(0, |b| b.falls) - falls0;
        let _ = run;
        (k, Some((k, up, falls, down as f32 / n as f32)))
    });
    for (k, name) in KINDS.iter().enumerate() {
        let gone = out.iter().filter(|o| o.0 == k && o.1.is_none()).count();
        let mine: Vec<_> = out
            .iter()
            .filter(|o| o.0 == k)
            .filter_map(|o| o.1)
            .map(|o| (o.0, 0, o.1, o.2, o.3))
            .collect();
        let falls: u32 = mine.iter().map(|o| o.3).sum();
        let minutes = mine.len() as f32 * secs / 60.0;
        let down = mine.iter().map(|o| o.4).sum::<f32>() / mine.len().max(1) as f32;
        println!(
            "REATTACH WALK: {name}: {:.2} falls a zombie-minute ({falls} in {minutes:.0} zombie-minutes), down {:.0}% of the time; up after {:?} s; falls by run {:?}; gone from the world {gone}",
            falls as f32 / minutes.max(1e-3),
            down * 100.0,
            mine.iter()
                .map(|o| o.2.map(|s| (s * 10.0).round() / 10.0))
                .collect::<Vec<_>>(),
            mine.iter().map(|o| o.3).collect::<Vec<_>>()
        );
    }
}

/// The smart fetch from six ways round (`RA_PART`: the part it lacks and the limb lying, an index
/// into `h::PARTS`, the left arm unless set), 3 m off, 60 s each: when it went on, what it gave up.
#[test]
#[ignore]
fn reattach_fetch_probe() {
    let part: usize = crate::tests::smart::list("RA_PART", "4")[0];
    let n = crate::tests::smart::list("RA_WAYS", "6")[0];
    // (`RA_ONLY`: those ways alone, for a trace)
    let ways: Vec<usize> = match std::env::var("RA_ONLY") {
        Ok(_) => crate::tests::smart::list("RA_ONLY", "0"),
        Err(_) => (0..n).collect(),
    };
    let out = crate::tests::smart::pool(&ways, |&k| {
        let mut g = floor();
        let at = AT + Vec3::new(5.0, 0.0, 0.0);
        let a = k as f32 * std::f32::consts::TAU / n as f32;
        limb_at(&mut g, 0, at + Vec3::new(a.sin(), 0.0, a.cos()) * 3.0, part);
        let _ = crawler(&mut g, at, 0.0, part, true, false);
        let took = until(&mut g, 60.0, |g| !g.reattach.done.is_empty());
        format!(
            "way {k} ({:.0} deg): on after {took:?} s; {}",
            a.to_degrees(),
            said(&g)
        )
    });
    for line in out {
        println!("REATTACH FETCH: {line}");
    }
}

/// The free arm's reach on its own (a measure of `drive_reach`): a crawler without its left arm
/// come to rest, its brain held, its right hand sent to points about its right shoulder; where the
/// hand got to in 2 s.
#[test]
#[ignore]
fn reattach_arm_probe() {
    let mut g = floor();
    g.reattach.off = true;
    let at = AT + Vec3::new(5.0, 0.0, 0.0);
    let z = crawler(&mut g, at, 0.0, h::UPPER_ARM_L, false, false);
    for _ in 0..(6.0 / DT) as usize {
        g.step();
    }
    g.zombies[z].stunned = u64::MAX;
    let job = crate::reattach::Job {
        serial: g.zombies[z].serial,
        smart: true,
        phase: crate::reattach::Phase::Reach,
        piece: g.zombies[z].body.parts[0],
        top: h::UPPER_ARM_L,
        stump: h::UPPER_ARM_L,
        socket: Socket::Joint,
        hand: h::FOREARM_R,
        began: 0,
        since: 0,
        held: None,
        grip_turn: Quat::IDENTITY,
        rel: g.pose_kept(z),
        goal: Vec3::ZERO,
        tries: 0,
    };
    let (shoulder, _, hand0) = g.arm_points(z, h::FOREARM_R).unwrap();
    let chest = pose(&g.world, g.zombies[z].body.parts[h::CHEST]).unwrap().0;
    let out = (shoulder - chest).with_y(0.0).normalize();
    let fwd = (pose(&g.world, g.zombies[z].body.parts[h::HEAD]).unwrap().0 - chest)
        .with_y(0.0)
        .normalize();
    println!(
        "ARM: chest {chest:.2}, shoulder {shoulder:.2}, hand {hand0:.2}, out {out:.2}, ahead {fwd:.2}"
    );
    for (name, off) in [
        (
            "out 0.4 on the ground",
            out * 0.4 + Vec3::Y * (0.06 - shoulder.y),
        ),
        ("out 0.4 up 0.15", out * 0.4 + Vec3::Y * 0.15),
        (
            "out 0.3 ahead 0.2 ground",
            out * 0.3 + fwd * 0.2 + Vec3::Y * (0.06 - shoulder.y),
        ),
        (
            "ahead 0.4 ground",
            fwd * 0.4 + Vec3::Y * (0.06 - shoulder.y),
        ),
        (
            "back 0.3 out 0.2 ground",
            -fwd * 0.3 + out * 0.2 + Vec3::Y * (0.06 - shoulder.y),
        ),
    ] {
        let mut path = Vec::new();
        for t in 0..(2.0 / DT) as usize {
            let (sh, _, _) = g.arm_points(z, h::FOREARM_R).unwrap();
            let target = sh + off;
            g.drive_reach_with(z, &job, target, None);
            g.step();
            if t % 30 == 29 {
                let fb = g.zombies[z].body.parts[h::FOREARM_R];
                let b = g.world.body(fb).unwrap();
                println!(
                    "ARM: active {} v {:.3} motion {:?}, brain {:?}",
                    b.is_active(),
                    Vec3::from(b.linear_velocity()).length(),
                    b.motion_type(),
                    g.zombies[z].brain.as_ref().map(|b| b.now)
                );
                let (sh, _, hd) = g.arm_points(z, h::FOREARM_R).unwrap();
                path.push(((hd - (sh + off)).length() * 100.0).round() / 100.0);
            }
        }
        println!("ARM: {name}: hand off its target {path:?} m");
    }
}
