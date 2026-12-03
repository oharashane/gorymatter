//! The robot hack (D-212): the hold and its reset, orders through the robot's own brain, a new
//! order in place of the last (no queue, D-212's fourth addition), the network finding, attacking and purging a hacked robot, control ending, the camera and
//! the map for the hacker alone, two hackers, a take-over, the dog's self-destruct, and a world
//! where nobody hacks unchanged.

use super::*;
use crate::base::{Brain, Duty, Task};
use crate::hack::{HACK, Unit};
use crate::settings::K;
use lab::march::Style;
use std::sync::mpsc::Receiver;

/// Where these measures stand: the far floor east of the town (its top at 0).
const AT: Vec3 = Vec3::new(1000.0, 0.0, 600.0);

/// The far floor with `n` players joined (their pages' messages kept), the horde and spiders sent
/// away, a step taken, the base's state on (made, nothing built there).
fn floor(n: usize) -> (Game, Vec<Receiver<Out>>) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let mut rxs = Vec::new();
    for _ in 0..n {
        let (tx, rx) = mpsc::channel();
        rxs.push(rx);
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
    g.dogs.straight = true;
    g.step();
    g.base.made = true;
    (g, rxs)
}

fn steps(g: &mut Game, n: u64) {
    for _ in 0..n {
        g.step();
    }
}

fn secs(g: &mut Game, s: f32) {
    steps(g, (s / DT) as u64);
}

/// A base robot guarding `at` facing `yaw`, settled a second: its serial.
fn guard(g: &mut Game, at: Vec3, yaw: f32) -> u32 {
    let t = g
        .spawn_trooper_with(
            at,
            yaw,
            Style::MARCH,
            crate::trooper::Kind::Trooper,
            crate::base::ARMS,
        )
        .expect("a robot");
    g.troopers.list[t].brain = Some(Box::new(Brain::new(Duty::Guard { at, facing: yaw })));
    let s = g.troopers.list[t].serial;
    secs(g, 1.0);
    s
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

fn feet(g: &Game, k: usize) -> Vec3 {
    g.base_player_at(k).unwrap_or(Vec3::NAN)
}

fn eye(g: &Game, k: usize) -> Vec3 {
    g.look_of(k)
        .map_or(feet(g, k) + Vec3::Y * (HEIGHT - 0.18), |l| l.0)
}

fn aim(g: &mut Game, k: usize, at: Vec3) {
    let d = at - eye(g, k);
    g.players[k].input.yaw = (-d.x).atan2(-d.z);
    g.players[k].input.pitch = d.y.atan2(d.with_y(0.0).length());
}

/// Player `k` with the wand on 6 and the hack picked.
fn ready(g: &mut Game, k: usize) {
    if !g.players[k].has_wand {
        g.give_wand(k, Tool::Spell);
    }
    g.players[k].input.slot = 6;
    g.players[k].input.spell = HACK;
    g.step();
}

fn chest(g: &Game, serial: u32) -> Vec3 {
    let t = g.trooper_by_serial(serial).expect("the robot");
    g.body_at(g.troopers.list[t].body.parts[h::CHEST])
}

fn pelvis(g: &Game, serial: u32) -> Vec3 {
    let t = g.trooper_by_serial(serial).expect("the robot");
    g.body_at(g.troopers.list[t].body.parts[h::PELVIS])
}

/// Player `k` holds the hack on robot `serial` until it is theirs (at most 10 s): the seconds held.
fn hack_robot(g: &mut Game, k: usize, serial: u32) -> f32 {
    let id = g.players[k].id;
    let u = Unit::Trooper(serial);
    let mut n = 0;
    g.players[k].input.grab = true;
    while g.hacked(u).is_none_or(|h| h.by != id) && n < (10.0 / DT) as u32 {
        let c = chest(g, serial);
        aim(g, k, c);
        g.step();
        n += 1;
    }
    g.players[k].input.grab = false;
    g.step();
    n as f32 * DT
}

/// Player `k`'s order `what` at `at` (the click's way from their eye).
fn order(g: &mut Game, k: usize, units: &[Unit], what: &str, at: Option<Vec3>) {
    let id = g.players[k].id;
    let dir = at.map(|p| (p - eye(g, k)).normalize().to_array());
    let keys: Vec<String> = units.iter().map(|u| u.key()).collect();
    g.hack_order(id, &keys, what, dir);
}

/// The hack messages a player's page was sent since last asked.
fn hacks_told(rx: &Receiver<Out>) -> Vec<Value> {
    let mut out = Vec::new();
    while let Ok(m) = rx.try_recv() {
        if let Out::Text(t) = m
            && t.contains("\"t\":\"hack")
            && let Ok(v) = serde_json::from_str::<Value>(&t)
        {
            out.push(v);
        }
    }
    out
}

/// D-212: held on a robot for the world's `hack_hold` (3 s) it is the player's; off it for a moment,
/// or with a wall put between, the hold starts again.
#[test]
fn the_hack_takes_after_the_hold_and_resets_when_aim_breaks() {
    let (mut g, _rx) = floor(1);
    let id = g.players[0].id;
    let r = guard(&mut g, AT + Vec3::new(0.0, 0.0, 8.0), std::f32::consts::PI);
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 0.0));
    ready(&mut g, 0);
    let u = Unit::Trooper(r);
    let need = g.settings.get(K::HackHold);
    assert_eq!(need, crate::hack::HOLD);
    // held 2 s, then the aim off it 0.5 s: nothing taken, the hold gone
    g.players[0].input.grab = true;
    for _ in 0..(2.0 / DT) as u32 {
        let c = chest(&g, r);
        aim(&mut g, 0, c);
        g.step();
    }
    assert!(g.hacks.holds.contains_key(&id), "holding");
    let c = chest(&g, r);
    aim(&mut g, 0, c + Vec3::new(4.0, 0.0, 0.0));
    secs(&mut g, 0.5);
    assert!(
        !g.hacks.holds.contains_key(&id),
        "the hold kept off the aim"
    );
    assert!(g.hacked(u).is_none());
    // held 2 s, a wall put between: gone again
    for _ in 0..(2.0 / DT) as u32 {
        let c = chest(&g, r);
        aim(&mut g, 0, c);
        g.step();
    }
    let wall = g
        .world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(1.5, 1.5, 0.1)).unwrap(),
            &BodySettings::new_static().position(RVec3::new(AT.x, 1.5, AT.z + 4.0)),
        )
        .unwrap();
    for _ in 0..10 {
        let c = chest(&g, r);
        aim(&mut g, 0, c);
        g.step();
    }
    assert!(
        !g.hacks.holds.contains_key(&id),
        "the hold kept through a wall"
    );
    assert!(g.hacked(u).is_none());
    let _ = g.world.remove_body(wall);
    // held through: it takes at the hold
    g.players[0].input.grab = false;
    g.step();
    let took = hack_robot(&mut g, 0, r);
    println!("HACK: taken after {took:.3} s held (the hold {need} s)");
    assert!(g.hacked(u).is_some_and(|h| h.by == id));
    assert!(took >= need && took <= need + 0.1, "{took}");
    let t = g.trooper_by_serial(r).unwrap();
    assert_eq!(
        g.troopers.list[t].brain.as_deref().unwrap().task,
        Task::Hacked
    );
}

/// D-212: a hacked robot sent to a clicked point walks there on its own legs; sent at a clicked
/// zombie, it closes and takes it apart with its blows.
#[test]
fn a_hacked_robot_goes_to_a_clicked_point_and_attacks_a_clicked_target() {
    let (mut g, _rx) = floor(1);
    let r = guard(&mut g, AT + Vec3::new(0.0, 0.0, 6.0), std::f32::consts::PI);
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 0.0));
    ready(&mut g, 0);
    hack_robot(&mut g, 0, r);
    let u = Unit::Trooper(r);
    // to a point 6 m to its side
    let to = AT + Vec3::new(6.0, 0.0, 9.0);
    order(&mut g, 0, &[], "click", Some(to));
    let mut t = 0.0;
    while t < 25.0 && pelvis(&g, r).with_y(0.0).distance(to.with_y(0.0)) > crate::hack::THERE {
        secs(&mut g, 0.1);
        t += 0.1;
    }
    let off = pelvis(&g, r).with_y(0.0).distance(to.with_y(0.0));
    println!("HACK: at the clicked point after {t:.1} s ({off:.2} m off)");
    assert!(off <= crate::hack::THERE + 0.05, "{off}");
    let ti = g.trooper_by_serial(r).unwrap();
    assert_eq!(g.troopers.list[ti].life, crate::trooper::Life::Up);
    // at a zombie 5 m on, the hacker stepped back out of its sight (40 m off in the dark), so it
    // stands rather than coming for them
    stand_at(&mut g, 0, AT + Vec3::new(-20.0, 0.05, -20.0));
    g.spawn_zombie_of(0, AT + Vec3::new(6.0, 0.05, 14.0), std::f32::consts::PI)
        .expect("a zombie");
    let z = g.zombies.len() - 1;
    let zs = g.zombies[z].serial;
    secs(&mut g, 0.5);
    let head = g.zombie_head(z);
    order(&mut g, 0, &[], "click", Some(head - Vec3::Y * 0.4));
    assert_eq!(
        g.hacked(u).unwrap().orders.front().copied(),
        Some(crate::hack::Order::Attack(crate::hack::Target::Zombie(zs)))
    );
    let parts0 = g.base.zombie_parts;
    let mut t = 0.0;
    while t < 30.0 && g.base.zombie_parts == parts0 {
        secs(&mut g, 0.1);
        t += 0.1;
    }
    println!(
        "HACK: the zombie's first part off after {t:.1} s ({} parts, {} heads)",
        g.base.zombie_parts - parts0,
        g.base.zombie_heads
    );
    assert!(g.base.zombie_parts > parts0, "no blow took anything");
}

/// D-212's third and fourth additions (the owner: "right click to select specific instead of whatever
/// is nearby, left click for directions"; then "1 double left click to follow", "3 double click to
/// release robot"): a left click with none selected sends all your robots, and one at your own feet
/// now sends them there too; the page's double click ("follow") has them follow you; a click on a
/// robot of your own sends the others to where it stands, never at it; named units alone take an
/// order; a double click on one of yours ("release") lets that one go and no other.
#[test]
fn the_left_click_sends_all_a_double_click_follows_or_lets_go_and_spares_your_own() {
    let (mut g, _rx) = floor(1);
    let a = guard(&mut g, AT + Vec3::new(-3.0, 0.0, 6.0), std::f32::consts::PI);
    let b = guard(&mut g, AT + Vec3::new(3.0, 0.0, 6.0), std::f32::consts::PI);
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 0.0));
    ready(&mut g, 0);
    hack_robot(&mut g, 0, a);
    hack_robot(&mut g, 0, b);
    let (ua, ub) = (Unit::Trooper(a), Unit::Trooper(b));
    let first = |g: &Game, u: Unit| g.hacked(u).and_then(|h| h.orders.front().copied());
    // none selected: both
    let to = AT + Vec3::new(0.0, 0.0, 14.0);
    order(&mut g, 0, &[], "click", Some(to));
    let (oa, ob) = (first(&g, ua), first(&g, ub));
    // at their own feet: no longer follow, sent there
    let at_feet = feet(&g, 0) + Vec3::new(1.2, 0.0, 0.6);
    order(&mut g, 0, &[], "click", Some(at_feet));
    let (pa, pb) = (first(&g, ua), first(&g, ub));
    // the double click: follow me
    order(&mut g, 0, &[], "follow", None);
    let (fa, fb) = (first(&g, ua), first(&g, ub));
    // on robot a, b selected: b goes to where a stands
    let ca = chest(&g, a);
    order(&mut g, 0, &[ub], "click", Some(ca));
    let (oa2, ob2) = (first(&g, ua), first(&g, ub));
    // a double click on a: a let go, b still theirs
    let ca = chest(&g, a);
    order(&mut g, 0, &[ua], "release", Some(ca));
    g.step();
    let (ha, hb) = (g.hacked(ua).is_some(), g.hacked(ub).is_some());
    println!(
        "HACK mouse: none selected, a click 14 m off: {oa:?}, {ob:?}; a click at their feet: {pa:?}, {pb:?}; the double click: {fa:?}, {fb:?}; b alone sent by a click on a: a {oa2:?}, b {ob2:?}; a double click on a: a hacked {ha}, b hacked {hb}, ended {:?}",
        g.hacks.ended
    );
    assert!(
        matches!(oa, Some(crate::hack::Order::Go(_)))
            && matches!(ob, Some(crate::hack::Order::Go(_)))
    );
    assert!(
        matches!(pa, Some(crate::hack::Order::Go(_)))
            && matches!(pb, Some(crate::hack::Order::Go(_))),
        "a click at your feet is no longer follow"
    );
    assert_eq!(
        (fa, fb),
        (
            Some(crate::hack::Order::Follow),
            Some(crate::hack::Order::Follow)
        )
    );
    assert_eq!(
        oa2,
        Some(crate::hack::Order::Follow),
        "a, not named, kept its order"
    );
    assert!(
        matches!(ob2, Some(crate::hack::Order::Go(_))),
        "b went to a, not at it"
    );
    assert!(!ha && hb, "a let go, b kept");
    assert_eq!(g.hacks.ended.get("released").copied(), Some(1));
}

/// D-212's fourth addition (the owner: "4 drop", the shift-queue): three points given in turn, each
/// takes the place of the last; the robot goes to the third and has no order left there.
#[test]
fn a_new_order_takes_the_place_of_the_last() {
    let (mut g, _rx) = floor(1);
    let r = guard(&mut g, AT + Vec3::new(0.0, 0.0, 6.0), std::f32::consts::PI);
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 0.0));
    ready(&mut g, 0);
    hack_robot(&mut g, 0, r);
    let u = Unit::Trooper(r);
    let pts = [
        AT + Vec3::new(-4.0, 0.0, 10.0),
        AT + Vec3::new(3.0, 0.0, 13.0),
        AT + Vec3::new(5.0, 0.0, 7.0),
    ];
    let mut held = Vec::new();
    for p in pts {
        order(&mut g, 0, &[], "go", Some(p));
        held.push(g.hacked(u).unwrap().orders.len());
    }
    let mut reached: Vec<(usize, f32)> = Vec::new();
    let mut t = 0.0;
    while t < 60.0 && !reached.iter().any(|r| r.0 == 2) {
        secs(&mut g, 0.1);
        t += 0.1;
        let p = pelvis(&g, r).with_y(0.0);
        for (i, q) in pts.iter().enumerate() {
            if !reached.iter().any(|r| r.0 == i) && p.distance(q.with_y(0.0)) < crate::hack::THERE {
                reached.push((i, t));
            }
        }
    }
    secs(&mut g, 0.5);
    println!(
        "HACK: orders held after each of three: {held:?}; points reached (which, s): {reached:?}"
    );
    assert_eq!(held, vec![1, 1, 1], "no queue");
    assert!(reached.iter().any(|r| r.0 == 2), "the last point reached");
    assert!(g.hacked(u).unwrap().orders.is_empty());
}

/// D-212: a robot of the network 12 m off goes after the hacked one within the world's
/// `hack_detect` (10 s) and a think, strikes it, and takes it back: its hack purged sooner than the
/// timer alone, the robot back about its duty, the hacker told.
#[test]
fn the_network_finds_attacks_and_purges_a_hacked_robot() {
    let (mut g, rx) = floor(1);
    let r = guard(&mut g, AT + Vec3::new(0.0, 0.0, 6.0), std::f32::consts::PI);
    let n = guard(
        &mut g,
        AT + Vec3::new(12.0, 0.0, 6.0),
        -std::f32::consts::FRAC_PI_2,
    );
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 0.0));
    ready(&mut g, 0);
    hack_robot(&mut g, 0, r);
    let u = Unit::Trooper(r);
    let detect = g.settings.get(K::HackDetect);
    let purge = g.settings.get(K::HackPurge);
    let since = g.hacked(u).unwrap().since;
    let mut found_at = None;
    let mut sent_at = None;
    let mut blow_at = None;
    let mut near_at = None;
    let mut ended_at = None;
    let blows0 = g.hacks.blows;
    while ended_at.is_none() && ((g.tick - since) as f32 * DT) < detect + purge + 5.0 {
        g.step();
        let s = (g.tick - since) as f32 * DT;
        if found_at.is_none() && g.hacked(u).is_some_and(|h| h.found.is_some()) {
            found_at = Some(s);
        }
        let ni = g.trooper_by_serial(n).unwrap();
        if sent_at.is_none()
            && g.troopers.list[ni].brain.as_deref().unwrap().task == (Task::Purge { unit: u })
        {
            sent_at = Some(s);
        }
        if blow_at.is_none() && g.hacks.blows > blows0 {
            blow_at = Some(s);
        }
        if near_at.is_none() && pelvis(&g, n).distance(pelvis(&g, r)) <= crate::hack::RETAKE_NEAR {
            near_at = Some(s);
        }
        if g.hacked(u).is_none() {
            ended_at = Some(s);
        }
    }
    println!(
        "HACK: found at {found_at:?} s, the robot sent at {sent_at:?}, near at {near_at:?}, first blow at {blow_at:?}, purged at {ended_at:?} (the timer alone {} s); blows {}",
        detect + purge,
        g.hacks.blows - blows0
    );
    let found = found_at.expect("never found");
    assert!(found <= detect + DT * 2.0, "{found}");
    let sent = sent_at.expect("never sent after it");
    assert!(sent <= detect + 0.2, "{sent}");
    assert!(near_at.is_some(), "never came near it");
    let ended = ended_at.expect("never purged");
    assert!(ended < detect + purge, "{ended}");
    assert_eq!(g.hacks.ended.get("purged").copied(), Some(1));
    let ri = g.trooper_by_serial(r).unwrap();
    let b = g.troopers.list[ri].brain.as_deref().unwrap();
    assert!(b.hack.is_none());
    assert!(matches!(b.task, Task::Back | Task::Duty), "{:?}", b.task);
    let ni = g.trooper_by_serial(n).unwrap();
    assert!(!matches!(
        g.troopers.list[ni].brain.as_deref().unwrap().task,
        Task::Purge { .. }
    ));
    assert!(
        hacks_told(&rx[0])
            .iter()
            .any(|m| m["t"] == "hack_end" && m["why"] == "purged")
    );
}

/// D-212: a hacked robot wrecked is no longer anyone's; its hacker is told.
#[test]
fn control_ends_when_the_robot_is_wrecked() {
    let (mut g, rx) = floor(1);
    let r = guard(&mut g, AT + Vec3::new(0.0, 0.0, 6.0), std::f32::consts::PI);
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 0.0));
    ready(&mut g, 0);
    hack_robot(&mut g, 0, r);
    let u = Unit::Trooper(r);
    assert!(g.hacks.held.contains_key(&u));
    let t = g.trooper_by_serial(r).unwrap();
    g.trooper_wreck(t);
    g.step();
    assert!(!g.hacks.held.contains_key(&u));
    assert_eq!(g.hacks.ended.get("wrecked").copied(), Some(1));
    assert!(
        hacks_told(&rx[0])
            .iter()
            .any(|m| m["t"] == "hack_end" && m["why"] == "wrecked")
    );
}

/// D-212: the hold's ring, the units with their camera's object, and the robots' picture of the
/// town are sent to the hacker's page alone.
#[test]
fn the_camera_and_the_map_go_only_to_the_hacker() {
    let (mut g, rx) = floor(2);
    let r = guard(&mut g, AT + Vec3::new(0.0, 0.0, 6.0), std::f32::consts::PI);
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 0.0));
    stand_at(&mut g, 1, AT + Vec3::new(3.0, 0.05, 0.0));
    ready(&mut g, 0);
    ready(&mut g, 1);
    let _ = hacks_told(&rx[0]);
    let _ = hacks_told(&rx[1]);
    hack_robot(&mut g, 0, r);
    secs(&mut g, 0.5);
    let mine = hacks_told(&rx[0]);
    let theirs = hacks_told(&rx[1]);
    let holds = mine.iter().filter(|m| m["hold"].is_object()).count();
    let with_unit = mine
        .iter()
        .find(|m| m["units"].as_array().is_some_and(|a| !a.is_empty()))
        .expect("a message with the unit");
    let unit = &with_unit["units"][0];
    let t = g.trooper_by_serial(r).unwrap();
    println!(
        "HACK: the hacker told {} times ({holds} with the hold), the other {}; the unit {unit}",
        mine.len(),
        theirs.len()
    );
    assert!(holds > 0);
    assert_eq!(unit["key"], format!("r{r}"));
    assert_eq!(unit["eye"], g.troopers.list[t].objs[h::HEAD]);
    let net = &with_unit["net"];
    assert!(net["r"].as_array().is_some_and(|a| !a.is_empty()));
    assert_eq!(net["p"].as_array().map(|a| a.len()), Some(2));
    assert!(theirs.is_empty(), "{theirs:?}");
}

/// D-212: two players each hack one; each one's orders move only their own; then one hacks the
/// other's robot from them (the owner: "they have no masters, will take commands from anyone").
#[test]
fn two_players_each_hack_one_and_one_can_take_the_others() {
    let (mut g, rx) = floor(2);
    let a = guard(&mut g, AT + Vec3::new(-3.0, 0.0, 6.0), std::f32::consts::PI);
    let b = guard(&mut g, AT + Vec3::new(3.0, 0.0, 6.0), std::f32::consts::PI);
    stand_at(&mut g, 0, AT + Vec3::new(-3.0, 0.05, 0.0));
    stand_at(&mut g, 1, AT + Vec3::new(3.0, 0.05, 0.0));
    ready(&mut g, 0);
    ready(&mut g, 1);
    let (ia, ib) = (g.players[0].id, g.players[1].id);
    hack_robot(&mut g, 0, a);
    hack_robot(&mut g, 1, b);
    assert_eq!(g.hacked(Unit::Trooper(a)).map(|h| h.by), Some(ia));
    assert_eq!(g.hacked(Unit::Trooper(b)).map(|h| h.by), Some(ib));
    // player 0's order: their robot alone
    let to = AT + Vec3::new(-3.0, 0.0, 11.0);
    order(&mut g, 0, &[], "click", Some(to));
    // (naming the other's robot does nothing)
    order(
        &mut g,
        0,
        &[Unit::Trooper(b)],
        "go",
        Some(AT + Vec3::new(9.0, 0.0, 6.0)),
    );
    assert!(g.hacked(Unit::Trooper(b)).unwrap().orders.is_empty());
    let b0 = pelvis(&g, b);
    secs(&mut g, 8.0);
    let da = pelvis(&g, a).with_y(0.0).distance(to.with_y(0.0));
    let db = pelvis(&g, b).with_y(0.0).distance(b0.with_y(0.0));
    println!("HACK: player 0's robot {da:.2} m from its point, player 1's moved {db:.2} m");
    assert!(da <= crate::hack::THERE + 0.05, "{da}");
    assert!(db < 0.5, "{db}");
    // player 1 takes player 0's
    let _ = hacks_told(&rx[0]);
    hack_robot(&mut g, 1, a);
    assert_eq!(g.hacked(Unit::Trooper(a)).map(|h| h.by), Some(ib));
    assert!(g.hacked(Unit::Trooper(a)).unwrap().orders.is_empty());
    assert!(
        hacks_told(&rx[0])
            .iter()
            .any(|m| m["t"] == "hack_end" && m["why"] == "taken")
    );
    // (player 1 holds both now)
    assert_eq!(g.hacks.held.values().filter(|&&p| p == ib).count(), 2);
}

/// D-212 (the owner: "one each at a time, but will continue following orders when switching to
/// other ones"): a robot sent off keeps going while its hacker hacks a second.
#[test]
fn a_robot_hacked_before_keeps_its_orders_while_another_is_hacked() {
    let (mut g, _rx) = floor(1);
    let a = guard(&mut g, AT + Vec3::new(-3.0, 0.0, 6.0), std::f32::consts::PI);
    let b = guard(&mut g, AT + Vec3::new(3.0, 0.0, 6.0), std::f32::consts::PI);
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 0.0));
    ready(&mut g, 0);
    hack_robot(&mut g, 0, a);
    let to = AT + Vec3::new(-8.0, 0.0, 14.0);
    order(&mut g, 0, &[], "click", Some(to));
    hack_robot(&mut g, 0, b);
    // (the latest is the one the camera follows; an order with none named goes to all, D-212's
    // third addition)
    assert_eq!(g.hacks.last.get(&g.players[0].id), Some(&Unit::Trooper(b)));
    let mut t = 0.0;
    while t < 25.0 && pelvis(&g, a).with_y(0.0).distance(to.with_y(0.0)) > crate::hack::THERE {
        secs(&mut g, 0.1);
        t += 0.1;
    }
    let off = pelvis(&g, a).with_y(0.0).distance(to.with_y(0.0));
    println!(
        "HACK: the first robot at its point {off:.2} m off, {t:.1} s on, while the second was hacked"
    );
    assert!(off <= crate::hack::THERE + 0.05);
    assert!(g.hacked(Unit::Trooper(a)).is_some());
}

/// D-212: the hacked fire dog sent to a point destroys itself there.
#[test]
fn a_hacked_dog_destroys_itself_where_it_is_sent() {
    let (mut g, _rx) = floor(1);
    let d = g
        .spawn_dog(AT + Vec3::new(0.0, 0.0, 6.0), std::f32::consts::PI)
        .expect("a dog");
    secs(&mut g, 1.0);
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 0.0));
    ready(&mut g, 0);
    let s = g.dogs.list[d].serial;
    let u = Unit::Dog(s);
    let id = g.players[0].id;
    g.players[0].input.grab = true;
    let mut n = 0;
    while g.hacked(u).is_none() && n < 600 {
        let p = g.dog_state(d).unwrap().0;
        aim(&mut g, 0, p);
        g.step();
        n += 1;
    }
    g.players[0].input.grab = false;
    assert_eq!(g.hacked(u).map(|h| h.by), Some(id));
    // (a robot destroys itself never)
    let to = AT + Vec3::new(5.0, 0.0, 16.0);
    order(&mut g, 0, &[], "destruct", Some(to));
    let mut t = 0.0;
    while t < 40.0 && !g.dogs.list[d].blown {
        secs(&mut g, 0.1);
        t += 0.1;
    }
    let p = g.body_at(g.dogs.list[d].tank);
    println!(
        "HACK: the dog blew after {t:.1} s, its tank {:.2} m from the point",
        p.with_y(0.0).distance(to.with_y(0.0))
    );
    assert!(g.dogs.list[d].blown);
    g.step();
    assert_eq!(g.hacks.ended.get("wrecked").copied(), Some(1));
}

/// D-212: a world where nobody hacks steps as one with the hack's code switched off, bit for bit:
/// a robot at its post, one walking, a zombie and the dog.
#[test]
fn a_world_without_the_hack_is_unchanged() {
    let run = |off: bool| -> Vec<[f32; 3]> {
        let (mut g, _rx) = floor(1);
        g.hacks.off = off;
        guard(&mut g, AT + Vec3::new(0.0, 0.0, 6.0), std::f32::consts::PI);
        let w = guard(&mut g, AT + Vec3::new(4.0, 0.0, 6.0), 0.0);
        let wt = g.trooper_by_serial(w).unwrap();
        if let Some(b) = g.troopers.list[wt].brain.as_deref_mut() {
            b.duty = Duty::Guard {
                at: AT + Vec3::new(4.0, 0.0, 16.0),
                facing: 0.0,
            };
        }
        g.spawn_dog(AT + Vec3::new(-6.0, 0.0, 6.0), 0.0)
            .expect("a dog");
        g.spawn_zombie_of(0, AT + Vec3::new(0.0, 0.05, 14.0), 0.0)
            .expect("a zombie");
        stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 0.0));
        ready(&mut g, 0);
        secs(&mut g, 12.0);
        let mut out: Vec<[f32; 3]> = g
            .troopers
            .list
            .iter()
            .flat_map(|t| t.body.parts.clone())
            .map(|b| g.body_at(b).to_array())
            .collect();
        out.extend(g.dogs.list.iter().map(|d| g.body_at(d.torso).to_array()));
        out.extend(
            g.zombies
                .iter()
                .map(|z| g.body_at(z.body.parts[h::PELVIS]).to_array()),
        );
        out
    };
    let with = run(false);
    let without = run(true);
    println!("HACK: {} bodies compared", with.len());
    assert_eq!(with, without);
}

/// D-212 (the owner: "all of them"): a police car hacked from its robot drives by the roads to a
/// point given it, held there; another player hacks it from the first.
#[test]
fn a_hacked_police_car_drives_where_it_is_sent() {
    let mut g = crate::tests::police::town(2, 1, 0);
    secs(&mut g, 3.0);
    let slot = g.police.units[0].slot.expect("its car");
    let chassis = |g: &Game| g.body_at(g.vehs[slot].built.chassis);
    // (a point along the way it plans, 40 m on or the furthest)
    let from = chassis(&g);
    let to = g.police.units[0]
        .driver
        .path()
        .iter()
        .copied()
        .find(|p| p.with_y(0.0).distance(from.with_y(0.0)) > 40.0)
        .expect("a way ahead");
    let (ia, ib) = (g.players[0].id, g.players[1].id);
    let u = Unit::Car(0);
    g.hack_take(ia, u);
    assert_eq!(g.police.units[0].job, crate::police::Job::Hacked);
    // (held where it is with no order: stopped within a few seconds)
    secs(&mut g, 4.0);
    let v = g
        .world
        .body(g.vehs[slot].built.chassis)
        .map(|b| Vec3::from(b.linear_velocity()).length())
        .unwrap();
    g.hacked_mut(u)
        .unwrap()
        .orders
        .push_back(crate::hack::Order::Go(to));
    let mut t = 0.0;
    while t < 40.0 && g.hacked(u).is_some_and(|h| !h.orders.is_empty()) {
        g.players[0].input = Input::default();
        g.players[1].input = Input::default();
        secs(&mut g, 0.1);
        t += 0.1;
    }
    let off = chassis(&g).with_y(0.0).distance(to.with_y(0.0));
    println!(
        "HACK: the police car held at {v:.2} m/s, then at its point after {t:.1} s ({off:.1} m off, {:.1} m from where it was)",
        to.with_y(0.0).distance(from.with_y(0.0))
    );
    assert!(v < 1.0, "{v}");
    assert!(off <= crate::hack::CAR_THERE + 1.0, "{off}");
    // player 1 hacks it from player 0, held on it from 10 m off
    let c = chassis(&g);
    let r = pose(&g.world, g.vehs[slot].built.chassis).unwrap().1;
    let side = (r * Vec3::X).with_y(0.0).normalize();
    let mut stood = false;
    for s in [1.0f32, -1.0] {
        let at = c + side * 10.0 * s;
        if !g.in_solid(at + Vec3::Y * 1.0) {
            stand_at(&mut g, 1, at + Vec3::Y * 0.05);
            stood = true;
            break;
        }
    }
    assert!(stood);
    ready(&mut g, 1);
    g.players[1].input.grab = true;
    let mut n = 0;
    while g.hacked(u).is_none_or(|h| h.by != ib) && n < 600 {
        let c = chassis(&g) + Vec3::Y * 0.4;
        aim(&mut g, 1, c);
        g.step();
        n += 1;
    }
    println!(
        "HACK: the police car taken by the second player after {:.2} s held",
        n as f32 * DT
    );
    assert_eq!(g.hacked(u).map(|h| h.by), Some(ib));
}

/// D-212: the attack helicopter hacked on its pad lifts off and flies over a point given it; let go,
/// it goes home.
#[test]
fn the_hacked_gunship_flies_where_it_is_sent() {
    let (mut g, slot) = crate::tests::gunship::ship_town(1);
    let id = g.players[0].id;
    let u = Unit::Gunship(0);
    let pad = g.body_at(g.vehs[slot].built.chassis);
    g.hack_take(id, u);
    assert!(g.hacked(u).is_some());
    let to = pad + Vec3::new(0.0, 0.0, -60.0);
    g.hacked_mut(u)
        .unwrap()
        .orders
        .push_back(crate::hack::Order::Go(to));
    let mut t = 0.0;
    let mut high = 0.0f32;
    while t < 90.0 && g.hacked(u).is_some_and(|h| !h.orders.is_empty()) {
        g.players[0].input = Input::default();
        secs(&mut g, 0.1);
        t += 0.1;
        high = high.max(g.body_at(g.vehs[slot].built.chassis).y - pad.y);
    }
    let p = g.body_at(g.vehs[slot].built.chassis);
    let off = p.with_y(0.0).distance(to.with_y(0.0));
    println!(
        "HACK: the helicopter over its point after {t:.1} s ({off:.1} m off, at most {high:.1} m up)"
    );
    assert!(off <= crate::hack::GUNSHIP_THERE, "{off}");
    assert!(high > 10.0, "{high}");
    let id_hold = g.hacks.held.get(&u).copied();
    assert_eq!(id_hold, Some(id));
    g.hack_end(u, crate::hack::End::Released);
    g.step();
    assert!(matches!(
        g.gunship.ship.as_ref().unwrap().job,
        crate::gunship::Job::Home
    ));
}

/// D-212's 2nd addition: the fire dog of the network, 14 m from a hacked robot, goes after it once
/// the network knows (its own think, through its `Input`), flames it from its range, and counts as a
/// robot beside it: the hack purged sooner than the timer alone; the dog back on its round after.
#[test]
fn the_dog_joins_the_purge_of_a_hacked_robot() {
    let (mut g, _rx) = floor(1);
    let r = guard(&mut g, AT + Vec3::new(0.0, 0.0, 6.0), std::f32::consts::PI);
    let d = g
        .spawn_dog(AT + Vec3::new(14.0, 0.0, 6.0), -std::f32::consts::FRAC_PI_2)
        .expect("a dog");
    let ds = g.dogs.list[d].serial;
    secs(&mut g, 1.0);
    stand_at(&mut g, 0, AT + Vec3::new(0.0, 0.05, 0.0));
    ready(&mut g, 0);
    hack_robot(&mut g, 0, r);
    let u = Unit::Trooper(r);
    let detect = g.settings.get(K::HackDetect);
    let purge = g.settings.get(K::HackPurge);
    let since = g.hacked(u).unwrap().since;
    let (mut found_at, mut sent_at, mut near_at, mut flame_at, mut ended_at) =
        (None, None, None, None, None);
    let thrown0 = g.dogs.list[d].thrown;
    let mut nearest = f32::MAX;
    while ended_at.is_none() && ((g.tick - since) as f32 * DT) < detect + purge + 5.0 {
        g.step();
        let s = (g.tick - since) as f32 * DT;
        if found_at.is_none() && g.hacked(u).is_some_and(|h| h.found.is_some()) {
            found_at = Some(s);
        }
        let dog = &g.dogs.list[d];
        if sent_at.is_none() && dog.brain.job == crate::dog::Job::Hunt(crate::dog::Prey::Unit(u)) {
            sent_at = Some(s);
        }
        if flame_at.is_none() && dog.thrown > thrown0 {
            flame_at = Some(s);
        }
        let far = g.body_at(dog.torso).distance(pelvis(&g, r));
        if sent_at.is_some() {
            nearest = nearest.min(far);
        }
        if near_at.is_none() && far <= crate::dog::FLAME_FROM {
            near_at = Some(s);
        }
        if g.hacked(u).is_none() {
            ended_at = Some(s);
        }
    }
    secs(&mut g, 1.0);
    let job = g.dogs.list[d].brain.job;
    println!(
        "HACK: the dog {ds}: found at {found_at:?} s, the dog after it at {sent_at:?}, within its flame's reach at {near_at:?} (nearest {nearest:.2} m), its first flame at {flame_at:?}, {} blobs; purged at {ended_at:?} (the timer alone {} s); after: {job:?}",
        g.dogs.list[d].thrown - thrown0,
        detect + purge
    );
    let found = found_at.expect("never found");
    assert!(found <= detect + DT * 2.0, "{found}");
    let sent = sent_at.expect("the dog never went after it");
    assert!(sent <= detect + 0.5, "{sent}");
    assert!(near_at.is_some(), "never came within its flame's reach");
    assert!(flame_at.is_some(), "never flamed it");
    let ended = ended_at.expect("never purged");
    assert!(ended < detect + purge, "{ended}");
    assert_eq!(g.hacks.ended.get("purged").copied(), Some(1));
    assert!(g.dogs.list[d].up());
    assert!(
        !matches!(job, crate::dog::Job::Hunt(crate::dog::Prey::Unit(_))),
        "{job:?}"
    );
}

/// D-212's 2nd addition: a police car about its business goes after a hacked robot the network
/// knows of, drives at it, stops short of it, and its robot gets out and strikes it and takes it
/// back; then gets back in and drives about its business.
#[test]
fn a_police_car_joins_the_purge_and_its_robot_gets_out() {
    let mut g = crate::tests::police::town(1, 1, 0);
    secs(&mut g, 3.0);
    let slot = g.police.units[0].slot.expect("its car");
    let chassis = |g: &Game| g.body_at(g.vehs[slot].built.chassis);
    // (a robot on the car's way, 45 m on, hacked by the player; the network told at once: its
    // finding is measured above)
    let from = chassis(&g);
    let at = g.police.units[0]
        .driver
        .path()
        .iter()
        .copied()
        .find(|p| p.with_y(0.0).distance(from.with_y(0.0)) > 45.0)
        .expect("a way ahead");
    let y = g.floor_at(at.x, at.z, at.y + 2.0);
    let r = guard(&mut g, at.with_y(y + 0.02), 0.0);
    let id = g.players[0].id;
    let u = Unit::Trooper(r);
    g.hack_take(id, u);
    let since = g.tick;
    g.hacked_mut(u).unwrap().found = Some(since);
    let purge = g.settings.get(K::HackPurge);
    let (mut sent_at, mut still_at, mut out_at, mut near_at, mut blow_at, mut ended_at) =
        (None, None, None, None, None, None);
    let blows0 = g.hacks.blows;
    let mut closest = f32::MAX;
    let mut fastest = 0.0f32;
    while ended_at.is_none() && ((g.tick - since) as f32 * DT) < purge + 5.0 {
        g.players[0].input = Input::default();
        g.step();
        let s = (g.tick - since) as f32 * DT;
        let job = g.police.units[0].job;
        if sent_at.is_none() && job == (crate::police::Job::Purge { unit: u }) {
            sent_at = Some(s);
        }
        let v = g
            .world
            .body(g.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        let gap = chassis(&g).with_y(0.0).distance(pelvis(&g, r).with_y(0.0));
        if job == (crate::police::Job::Purge { unit: u }) {
            closest = closest.min(gap);
            fastest = fastest.max(v);
            if still_at.is_none() && v < crate::police::STILL_UNDER && gap < 12.0 {
                still_at = Some((s, gap));
            }
        }
        if out_at.is_none() && job == crate::police::Job::Out {
            out_at = Some(s);
        }
        if let Some(t) = g.police_trooper(0)
            && near_at.is_none()
            && g.body_at(g.troopers.list[t].body.parts[h::PELVIS])
                .distance(pelvis(&g, r))
                <= crate::hack::RETAKE_NEAR
        {
            near_at = Some(s);
        }
        if blow_at.is_none() && g.hacks.blows > blows0 {
            blow_at = Some(s);
        }
        if g.hacked(u).is_none() {
            ended_at = Some(s);
        }
    }
    // back in and about its business
    let mut back = 0.0;
    while back < 40.0 && g.police.units[0].job != crate::police::Job::Business {
        secs(&mut g, 0.1);
        back += 0.1;
    }
    let ri = g.trooper_by_serial(r).unwrap();
    println!(
        "HACK: the police car after it at {sent_at:?} s (fastest {fastest:.1} m/s, closest {closest:.1} m), stopped by it at {still_at:?}, its robot out at {out_at:?}, beside it at {near_at:?}, first blow at {blow_at:?}, purged at {ended_at:?} (the timer alone {purge} s), {} blows; back in and about its business {back:.1} s after; the hacked robot {:?}",
        g.hacks.blows - blows0,
        g.troopers.list[ri].life
    );
    let sent = sent_at.expect("the car never went after it");
    assert!(sent <= 0.2, "{sent}");
    assert!(closest >= crate::police::PURGE_SHORT - 2.0, "{closest}");
    assert!(out_at.is_some(), "its robot never got out");
    assert!(near_at.is_some(), "its robot never came beside it");
    let ended = ended_at.expect("never purged");
    assert!(ended < purge, "{ended}");
    assert_eq!(g.troopers.list[ri].life, crate::trooper::Life::Up);
    assert_eq!(g.police.units[0].job, crate::police::Job::Business);
    assert!(
        g.police.units[0].robot.is_some(),
        "its robot not at its wheel"
    );
}

/// D-212's 2nd addition: a hacked police car sent at a zombie stops near it and its robot gets out,
/// still the hacker's, and strikes it as a police robot on foot does; the zombie done, it walks back
/// and gets in, and the car is the hacker's again.
#[test]
fn a_hacked_police_cars_robot_gets_out_to_strike() {
    let mut g = crate::tests::police::town(1, 1, 0);
    g.smart_tune.telepathy = false;
    secs(&mut g, 3.0);
    let slot = g.police.units[0].slot.expect("its car");
    let chassis = |g: &Game| g.body_at(g.vehs[slot].built.chassis);
    let from = chassis(&g);
    let at = g.police.units[0]
        .driver
        .path()
        .iter()
        .copied()
        .find(|p| p.with_y(0.0).distance(from.with_y(0.0)) > 40.0)
        .expect("a way ahead");
    let id = g.players[0].id;
    let car = Unit::Car(0);
    g.hack_take(id, car);
    let y = g.floor_at(at.x, at.z, at.y + 2.0);
    g.spawn_zombie_of(0, at.with_y(y + 0.05), 0.0)
        .expect("a zombie");
    let z = g.zombies.len() - 1;
    let zs = g.zombies[z].serial;
    secs(&mut g, 0.5);
    let tg = crate::hack::Target::Zombie(zs);
    g.hacked_mut(car)
        .unwrap()
        .orders
        .push_back(crate::hack::Order::Attack(tg));
    let t0 = g.tick;
    let parts0 = g.base.zombie_parts;
    let (mut out_at, mut part_at, mut done_at, mut in_at) = (None, None, None, None);
    let mut robot = None;
    let mut out_gap = 0.0;
    while in_at.is_none() && ((g.tick - t0) as f32 * DT) < 90.0 {
        g.players[0].input = Input::default();
        g.step();
        let s = (g.tick - t0) as f32 * DT;
        if out_at.is_none()
            && let Some(t) = g.police_trooper(0)
        {
            let rs = g.troopers.list[t].serial;
            robot = Some(rs);
            out_at = Some(s);
            out_gap = chassis(&g)
                .with_y(0.0)
                .distance(g.body_at(g.zombies[z].body.parts[h::PELVIS]).with_y(0.0));
        }
        if part_at.is_none() && g.base.zombie_parts > parts0 {
            part_at = Some(s);
        }
        if done_at.is_none()
            && let Some(rs) = robot
            && g.hacked(Unit::Trooper(rs))
                .is_some_and(|h| h.orders.is_empty())
        {
            done_at = Some(s);
        }
        if out_at.is_some() && g.hacked(car).is_some_and(|h| h.by == id) {
            in_at = Some(s);
        }
    }
    let rs = robot.expect("its robot never got out");
    println!(
        "HACK: the hacked car's robot out as r{rs} at {out_at:?} s ({out_gap:.1} m from the zombie), its first part off at {part_at:?} ({} parts, {} heads), done at {done_at:?}, back in at {in_at:?}; outs {}, back in {}",
        g.base.zombie_parts - parts0,
        g.base.zombie_heads,
        g.hacks.outs,
        g.hacks.back_in
    );
    assert!(part_at.is_some(), "no blow took anything");
    assert!(in_at.is_some(), "never back in");
    assert_eq!(g.hacks.held.get(&car).copied(), Some(id));
    assert_eq!(g.police.units[0].job, crate::police::Job::Hacked);
    // (an order naming the robot on foot it was finds the car)
    g.hack_order(id, &[format!("r{rs}")], "stop", None);
    assert!(g.hacks.log.last().is_some_and(|l| l.1.contains("stopped")));
}

/// D-212's 2nd addition: the hacked attack helicopter on its pad is in the network's reach: a robot
/// near goes after it; flying, nothing of the network's reaches it (the robots' fists, the dog's
/// flame, the cars; the one gunship is the unit itself, the base has no guns): the robots go back,
/// none is sent, and its purge is the timer's alone.
#[test]
fn a_flying_hacked_gunship_is_out_of_the_networks_reach() {
    let (mut g, slot) = crate::tests::gunship::ship_town(1);
    let id = g.players[0].id;
    let u = Unit::Gunship(0);
    let pad = g.body_at(g.vehs[slot].built.chassis);
    let r = guard(&mut g, pad + Vec3::new(9.0, 0.0, 0.0), 0.0);
    g.hack_take(id, u);
    let since = g.tick;
    g.hacked_mut(u).unwrap().found = Some(since);
    let purge = g.settings.get(K::HackPurge);
    // on its pad: the robot after it
    let mut sent_at = None;
    while sent_at.is_none() && ((g.tick - since) as f32 * DT) < 2.0 {
        g.step();
        let t = g.trooper_by_serial(r).unwrap();
        if g.troopers.list[t].brain.as_deref().unwrap().task == (Task::Purge { unit: u }) {
            sent_at = Some((g.tick - since) as f32 * DT);
        }
    }
    // sent away 60 m: once it is up, nothing of the network after it
    g.hacked_mut(u)
        .unwrap()
        .orders
        .push_back(crate::hack::Order::Go(pad + Vec3::new(0.0, 0.0, -60.0)));
    let mut up_at = None;
    let mut purge_up = 0.0;
    let mut after_up = 0u32;
    let sent0 = g.hacks.cars_sent;
    let mut ended_at = None;
    let mut high = 0.0f32;
    while ended_at.is_none() && ((g.tick - since) as f32 * DT) < purge + 10.0 {
        g.players[0].input = Input::default();
        g.step();
        let s = (g.tick - since) as f32 * DT;
        let p = g.body_at(g.vehs[slot].built.chassis);
        high = high.max(p.y - pad.y);
        if up_at.is_none() && !g.unit_reachable(u) {
            up_at = Some(s);
            purge_up = g.hacked(u).unwrap().purge;
        }
        // (a think's wait allowed for those already after it to see it gone up)
        if up_at.is_some_and(|t| s > t + 0.25) {
            after_up += g
                .troopers
                .list
                .iter()
                .filter(|t| {
                    t.brain
                        .as_deref()
                        .is_some_and(|b| b.task == (Task::Purge { unit: u }))
                })
                .count() as u32;
            after_up += g
                .dogs
                .list
                .iter()
                .filter(|d| d.brain.job == crate::dog::Job::Hunt(crate::dog::Prey::Unit(u)))
                .count() as u32;
        }
        if g.hacked(u).is_none() {
            ended_at = Some(s);
        }
    }
    let up = up_at.expect("it never left the network's reach");
    let ended = ended_at.expect("never purged");
    // (from the purge it had when it left their reach, at the timer's rate alone)
    let timer = up + (1.0 - purge_up) * purge;
    println!(
        "HACK: the hacked helicopter: a robot after it on its pad at {sent_at:?} s; out of reach at {up:.1} s (its purge {purge_up:.3}), at most {high:.1} m up; robots or the dog after it while up (ticks summed, after a think's wait) {after_up}, cars sent {}; purged at {ended:.1} s (the timer from there {timer:.1} s)",
        g.hacks.cars_sent - sent0
    );
    assert!(sent_at.is_some(), "no robot went after it on its pad");
    assert_eq!(after_up, 0);
    assert_eq!(g.hacks.cars_sent, sent0);
    assert!((ended - timer).abs() < 0.2, "{ended} against {timer}");
}
