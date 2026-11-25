//! The robots' base (D-189): the compound made, its robots at their work, their blows on zombies
//! and on the doomed, being caught and jailed, the cells' doors, and what it costs; measured.

use super::*;
use crate::base::{Aim, Brain, Duty, Task};
use crate::trooper::Life;
use lab::march::Style;

/// Where the far floor's measures stand, its top at 0.
const AT: Vec3 = Vec3::new(1000.0, 0.0, 200.0);

/// The town with its base made (`base.on`), `n` players joined, the horde and spiders away, the
/// first step taken.
pub(crate) fn town(n: usize) -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.base.on = true;
    for _ in 0..n {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
    }
    crate::tests::smart::clear(&mut g);
    g.smart_tune.telepathy = true;
    g.step();
    g
}

/// The far floor with `n` players, the base's state switched on (made, nothing built there): a
/// robot given a brain there thinks as a base robot does.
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
    g.smart_tune.telepathy = true;
    g.step();
    g.base.made = true;
    g
}

/// A base robot on the far floor at `at` facing `yaw`, guarding there, a second on.
fn guard(g: &mut Game, at: Vec3, yaw: f32) -> usize {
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
    for _ in 0..60 {
        g.step();
    }
    t
}

fn put(g: &mut Game, k: usize, at: Vec3) {
    let cid = g.players[k].character.expect("standing");
    let y = g.floor_at(at.x, at.z, 2.5);
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(RVec3::new(at.x, y + 0.05, at.z))
        .unwrap();
    g.players[k].vel = Vec3::ZERO;
}

fn feet(g: &Game, k: usize) -> Vec3 {
    g.base_player_at(k).unwrap_or(Vec3::NAN)
}

fn pelvis(g: &Game, t: usize) -> Vec3 {
    g.body_at(g.troopers.list[t].body.parts[h::PELVIS])
}

/// D-189: the base made in the town: its doors latched, its motorbikes black, its robots up at
/// their work 10 s on, the leader at the top of the tower.
#[test]
fn the_base_is_made_and_its_robots_stand() {
    let mut g = town(1);
    put(&mut g, 0, Vec3::new(100.0, 0.0, 170.0));
    let b = g.city.base.clone().expect("the base");
    assert_eq!(g.base.doors.len(), b.cells.len() + 1);
    assert!(g.base.doors.iter().all(|d| d.latched));
    assert_eq!(g.base.bikes.len(), b.bikes.len());
    for &s in &g.base.bikes {
        assert_eq!(g.vehs[s].model, "motorbike");
        assert_eq!(g.vehs[s].paint.as_deref(), Some("#202020"));
    }
    assert!(g.base.leader.is_some());
    let robots = g.troopers.list.len();
    // (and the main gate's outer two, D-191)
    assert_eq!(
        robots,
        b.posts.len() + b.rounds.len() + crate::base::gate_flanks(&b).len()
    );
    for _ in 0..(10.0 / DT) as usize {
        g.step();
    }
    let up = g
        .troopers
        .list
        .iter()
        .filter(|t| t.life == Life::Up)
        .count();
    for (t, tr) in g.troopers.list.iter().enumerate() {
        let b = tr.brain.as_deref().unwrap();
        println!(
            "BASE ROBOT {t}: {:?} {:?}, at {:.1}, {:.1}, {:?}",
            b.duty,
            b.task,
            pelvis(&g, t).x,
            pelvis(&g, t).z,
            tr.life
        );
    }
    println!("BASE MADE: {robots} robots, {up} up after 10 s");
    assert_eq!(up, robots, "every robot up at its work");
}

/// D-189: a robot's blow at a zombie standing before it: what came off, the fist's speed, in how
/// long; each of a few places round it.
#[test]
#[ignore = "a measure: cargo test -p play --release robot_blows_measured -- --ignored --nocapture"]
fn robot_blows_measured() {
    let only: Option<usize> = std::env::var("BLOW_ONLY").ok().and_then(|v| v.parse().ok());
    // (first, three blows at the air with nothing before it: whether swinging alone fells it)
    if only.is_none() || only == Some(99) {
        let mut g = floor(1);
        put(&mut g, 0, AT + Vec3::new(0.0, 0.0, -30.0));
        let t = guard(&mut g, AT, 0.0);
        let mut fell = None;
        for k in 0..3 {
            let target = pelvis(&g, t) + Vec3::new(-0.1, 0.65, 0.6);
            if let Some(b) = g.troopers.list[t].brain.as_deref_mut() {
                b.strike = Some(crate::base::Strike {
                    from: g.tick,
                    target,
                    aim: Aim::Zombie,
                    landed: false,
                    fastest: 0.0,
                    jolt: 0.0,
                    armed: false,
                    left: false,
                });
            }
            for i in 0..(2.0 / DT) as usize {
                g.step();
                if fell.is_none() && g.troopers.list[t].life != Life::Up {
                    fell = Some(k as f32 * 2.0 + i as f32 * DT);
                }
            }
        }
        println!("ROBOT BLOW AIR: three blows at the air, fell at {fell:?}");
    }
    // (each zombie coming at a player behind the robot, as one at the gate comes for a player in
    // the yard: the robot between)
    for (k, (dx, dz)) in [
        (0.0, 3.0),
        (0.4, 3.0),
        (-0.4, 3.0),
        (0.8, 4.0),
        (-0.8, 4.0),
        (0.2, 5.0),
    ]
    .into_iter()
    .enumerate()
    {
        if only.is_some_and(|o| o != k) {
            continue;
        }
        let mut g = floor(1);
        put(&mut g, 0, AT + Vec3::new(0.0, 0.0, -6.0));
        let t = guard(&mut g, AT, 0.0);
        g.spawn_zombie_of(0, AT + Vec3::new(dx, 0.0, dz), std::f32::consts::PI)
            .expect("a zombie");
        let z = g.zombies.len() - 1;
        // (it stands still: no one for it to go after)
        g.players[0].mode = Mode::Walk;
        if let Some(b) = g.troopers.list[t].brain.as_deref_mut() {
            b.task = Task::Clear {
                at: AT + Vec3::new(dx, 0.0, dz),
            };
        }
        let mut took = None;
        let mut fastest = 0.0f32;
        let mut hardest = 0.0f32;
        let mut blows = 0;
        let mut was_striking = false;
        let mut fell = None;
        for i in 0..(12.0 / DT) as usize {
            g.step();
            if fell.is_none() && g.troopers.list.get(t).is_some_and(|tr| tr.life != Life::Up) {
                fell = Some(i as f32 * DT);
            }
            let b = g.troopers.list.get(t).and_then(|tr| tr.brain.as_deref());
            if let Some(st) = b.and_then(|b| b.strike) {
                fastest = fastest.max(st.fastest);
                hardest = hardest.max(st.jolt);
                if !was_striking {
                    blows += 1;
                }
                was_striking = true;
            } else {
                was_striking = false;
            }
            if std::env::var_os("BASE_TRACE").is_some() && i % 6 == 0 && t < g.troopers.list.len() {
                let p = pelvis(&g, t);
                let zp = g.body_at(g.zombies[z].body.parts[h::PELVIS]);
                let tr = &g.troopers.list[t];
                println!(
                    "BLOW TRACE {:.1} s: robot {:.2},{:.2},{:.2} cmd {:.2} @ {:.2} life {:?} task {:?} strike {:?}; zombie {:.2},{:.2},{:.2}, apart {:.2}",
                    i as f32 * DT,
                    p.x,
                    p.y,
                    p.z,
                    tr.cmd.speed,
                    tr.cmd.heading,
                    tr.life,
                    tr.brain.as_deref().map(|b| b.task),
                    tr.brain.as_deref().and_then(|b| b.strike).map(|s| s.from),
                    zp.x,
                    zp.y,
                    zp.z,
                    (zp - p).with_y(0.0).length()
                );
            }
            if took.is_none() && g.base.zombie_parts > 0 {
                took = Some(i as f32 * DT);
            }
            if g.base.zombie_heads > 0 {
                break;
            }
        }
        let alive = z < g.zombies.len() && g.zombie_alive(z);
        let up = g.troopers.list.get(t).is_some_and(|tr| tr.life == Life::Up);
        let zaps = g
            .troopers
            .list
            .get(t)
            .and_then(|tr| tr.brain.as_deref())
            .map_or(0, |b| b.zaps);
        println!("ROBOT BLOW {k} zaps: {zaps}");
        println!(
            "ROBOT BLOW {k} (zombie {dx:.1}, {dz:.1} m off): {blows} blows, parts off {}, heads {}, first at {}, fist fastest {fastest:.1} m/s, hardest jolt near it {hardest:.1} m/s, zombie alive {alive}, robot up {up} (fell at {fell:?})",
            g.base.zombie_parts,
            g.base.zombie_heads,
            took.map_or("-".into(), |s| format!("{s:.2} s"))
        );
    }
}

/// D-189: termination: robots after a doomed player standing still on the far floor, 4 m off:
/// how long the player lasts (none: not dead in 60 s), and a player who walks away.
#[test]
#[ignore = "a measure: cargo test -p play --release termination_measured -- --ignored --nocapture"]
fn termination_measured() {
    for run in [false, true] {
        for (robots, off) in [(1usize, 4.0f32), (3, 4.0), (1, 12.0), (3, 12.0)] {
            let mut g = floor(1);
            g.base.no_run = !run;
            // (`TERM_X`: the player that far to the side, to see how much one place decides)
            let dx: f32 = std::env::var("TERM_X")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.0);
            put(&mut g, 0, AT + Vec3::new(dx, 0.0, off));
            let ts: Vec<usize> = (0..robots)
                .map(|r| {
                    guard(
                        &mut g,
                        AT + Vec3::new(
                            r as f32 * 1.5 - 1.5 * (robots as f32 - 1.0) / 2.0,
                            0.0,
                            0.0,
                        ),
                        0.0,
                    )
                })
                .collect();
            let id = g.players[0].id;
            g.doom(id, "a measure");
            let mut died = None;
            for i in 0..(60.0 / DT) as usize {
                g.players[0].input = Input::default();
                g.step();
                if matches!(g.players[0].mode, Mode::Dead { .. }) {
                    died = Some(i as f32 * DT);
                    break;
                }
            }
            let fallen = ts
                .iter()
                .filter(|&&t| t >= g.troopers.list.len() || g.troopers.list[t].life != Life::Up)
                .count();
            let zaps: u32 = ts
                .iter()
                .filter_map(|&t| g.troopers.list.get(t).and_then(|tr| tr.brain.as_deref()))
                .map(|b| b.zaps)
                .sum();
            println!(
                "TERMINATION {} {robots} robot(s), standing still {off:.0} m off: dead at {}, blows {}, robots down at the end {fallen}, zaps {zaps}",
                if run {
                    "termination's pace"
                } else {
                    "own pace"
                },
                died.map_or("never (60 s)".into(), |s| format!("{s:.1} s")),
                g.base.blows
            );
        }
    }
}

/// D-189's addition, the zap with zombies pressing: a guard on the far floor with player 0 close
/// behind it (1 m, so the zombies crowd against the robot to reach them) and five zombies coming for
/// the player from 8 to 12 m in front, for 60 s (or until the player is dead): how often it fell
/// and zapped, and what it did to the zombies.
#[test]
#[ignore = "a measure: cargo test -p play --release zombies_pressing_measured -- --ignored --nocapture"]
fn zombies_pressing_measured() {
    for k in 0..3u32 {
        let mut g = floor(1);
        put(&mut g, 0, AT + Vec3::new(0.0, 0.0, -1.0));
        let t = guard(&mut g, AT, 0.0);
        for z in 0..5 {
            let a = (z as f32 - 2.0) * 0.35 + k as f32 * 0.1;
            let r = 8.0 + z as f32;
            g.spawn_zombie_of(
                0,
                AT + Vec3::new(r * a.sin(), 0.0, r * a.cos()),
                std::f32::consts::PI,
            )
            .expect("a zombie");
        }
        let (mut downs, mut was_up, mut died) = (0, true, None);
        for i in 0..(60.0 / DT) as usize {
            g.step();
            let up = g.troopers.list[t].life == Life::Up;
            if was_up && !up {
                downs += 1;
            }
            was_up = up;
            if matches!(g.players[0].mode, Mode::Dead { .. }) {
                died = Some(i as f32 * DT);
                break;
            }
        }
        let b = g.troopers.list[t].brain.as_deref().unwrap();
        println!(
            "ZOMBIES PRESSING {k}: the guard went down {downs} times and zapped {} times in {}; zombies' heads off {}, parts {}; {:?} at the end",
            b.zaps,
            died.map_or("60 s".into(), |s| format!("{s:.1} s (the player killed)")),
            g.base.zombie_heads,
            g.base.zombie_parts,
            g.troopers.list[t].life
        );
    }
}

/// Player 0 standing still in the north yard near the cells, a pistol and the wand in hand,
/// provoked: when a robot caught them in its bubble (D-194), when they were jailed, and what was
/// taken.
fn caught(g: &mut Game) -> (Option<f32>, Option<f32>) {
    put(g, 0, Vec3::new(74.0, 0.0, 153.0));
    g.give_wand(0, Tool::Beam);
    g.players[0].gun = Some(guns::Gun::full(guns::Kind::Pistol));
    g.players[0].slot = 1;
    for _ in 0..30 {
        g.step();
    }
    let id = g.players[0].id;
    let at = feet(g, 0);
    g.provoke(id, "a test", at);
    let (mut held, mut jailed) = (None, None);
    for i in 0..(120.0 / DT) as usize {
        g.players[0].input = Input::default();
        g.step();
        let s = i as f32 * DT;
        if std::env::var_os("BASE_TRACE").is_some() && i % 120 == 0 {
            for (t, tr) in g.troopers.list.iter().enumerate() {
                let b = tr.brain.as_deref().unwrap();
                println!(
                    "CAUGHT TRACE {s:.0} s robot {t}: {:?} holding {:?} at {:.1},{:.1} {:?}; the player at {:?}, held {:?}",
                    b.task,
                    b.holding,
                    pelvis(g, t).x,
                    pelvis(g, t).z,
                    tr.life,
                    feet(g, 0),
                    g.in_bubble(0)
                );
            }
        }
        // (taken: in a robot's bubble, D-194)
        if held.is_none() && g.in_bubble(0) {
            held = Some(s);
        }
        if g.base.jailed.contains_key(&id) {
            jailed = Some(s);
            break;
        }
    }
    (held, jailed)
}

/// D-189, the owner: "They take you to a cell on base"; "Jail: guns are taken; the wand is taken
/// but left on a table within reach of the cell". Provoked standing still near the cells: caught in
/// a robot's bubble (D-194; it took hold of them and threw them in before), floated into a cell,
/// its door latched on them, the pistol gone, the wand on the table.
#[test]
fn provoked_and_caught_you_are_jailed() {
    let mut g = town(1);
    let (held, jailed) = caught(&mut g);
    let id = g.players[0].id;
    let cell = g.base.jailed.get(&id).copied();
    let table = g.city.base.as_ref().unwrap().table;
    let on_table = g
        .loose
        .iter()
        .any(|w| g.body_at(w.body).distance(table) < 0.6);
    println!(
        "BASE CAUGHT: held at {held:?} s, jailed at {jailed:?} s in cell {cell:?}; gun {:?}, slung {:?}, wand in hand {}, a wand on the table {on_table}",
        g.players[0].gun.map(|g| g.kind),
        g.players[0].arms.slung.map(|g| g.kind),
        g.players[0].has_wand
    );
    for (t, w, what) in &g.base.log {
        println!("BASE LOG {:.1} s: player {w}: {what}", *t as f32 * DT);
    }
    assert!(held.is_some(), "a robot caught them in its bubble");
    assert!(jailed.is_some(), "jailed");
    let c = cell.unwrap();
    assert!(g.base.doors[c].latched, "the cell's door latched");
    assert!(g.players[0].gun.is_none() && g.players[0].arms.slung.is_none());
    assert!(!g.players[0].has_wand, "the wand taken");
    assert!(on_table, "the wand lies on the table");
}

/// Player `k` put in cell `c`, its door shut and latched on them, standing a little in from its
/// door facing it.
fn in_cell(g: &mut Game, k: usize, c: usize) {
    let b = g.city.base.clone().unwrap();
    let cell = &b.cells[c];
    let at = Vec3::new(cell.inside[2] - 0.65, 0.0, cell.front.z);
    put(g, k, at);
    g.players[k].input.yaw = -std::f32::consts::FRAC_PI_2;
    for _ in 0..30 {
        g.step();
    }
    assert!(g.base.doors[c].latched, "the cell's door latched");
}

/// D-189: a cell's door holds what pushes on it from inside and one hand pulling it; both hands
/// pulling back on it force it; E from outside (a friend) opens it, from inside does nothing.
#[test]
fn a_cells_door_holds_and_can_be_forced() {
    let mut rows = Vec::new();
    for how in ["walk into it", "one hand", "both hands"] {
        let mut g = town(1);
        in_cell(&mut g, 0, 0);
        let mut gave = None;
        for i in 0..(6.0 / DT) as usize {
            let p = &mut g.players[0];
            p.input = Input {
                yaw: -std::f32::consts::FRAC_PI_2,
                pitch: -0.62,
                slot: 1,
                ..Input::default()
            };
            p.slot = 1;
            match how {
                "walk into it" => p.input.f = 1.0,
                "one hand" => {
                    p.input.grab = i > 5;
                    p.input.f = if i > 30 { -1.0 } else { 0.0 };
                }
                _ => {
                    p.input.grab = i > 5;
                    p.input.rgrab = i > 5;
                    p.input.f = if i > 30 { -1.0 } else { 0.0 };
                }
            }
            g.step();
            if i % 60 == 30 {
                let hs = g.players[0].bare.hands;
                let door = g.base.doors[0].body;
                println!(
                    "CELL DOOR {how} {:.1} s: hands hold the door {} {}, gaps {:.2} {:.2}, strain {:.2} {:.2}; feet {:?}; angle {:?}",
                    i as f32 * DT,
                    hs[0].held == Some(door),
                    hs[1].held == Some(door),
                    hs[0].gap,
                    hs[1].gap,
                    hs[0].strain,
                    hs[1].strain,
                    feet(&g, 0),
                    g.base_door_angle(0)
                );
            }
            if gave.is_none() && g.base.doors[0].given.is_some() {
                gave = Some(i as f32 * DT);
            }
        }
        let peak = g.base.doors[0].peak;
        let (hf, hm) = g.base.doors[0].hinge_peak;
        println!(
            "CELL DOOR {how}: forced {}, its latch's most {peak:.0} N·m (gives past {:.0}); its hinge's most {hf:.0} N, {hm:.0} N·m, bent {:.1}, torn {}",
            gave.map_or("no".into(), |s| format!("at {s:.2} s")),
            crate::base::LATCH_HOLDS,
            g.base.doors[0].bend,
            g.base.doors[0].torn.is_some()
        );
        assert!(
            g.base.doors[0].torn.is_none(),
            "hands never tear it off (D-194)"
        );
        rows.push((how, gave));
    }
    // E from inside: nothing; from outside: it opens
    let mut g = town(2);
    in_cell(&mut g, 0, 0);
    let b = g.city.base.clone().unwrap();
    let front = b.cells[0].front;
    put(&mut g, 1, front + Vec3::X * 0.2);
    g.players[1].input.yaw = std::f32::consts::FRAC_PI_2;
    g.players[1].input.pitch = -0.35;
    g.players[0].input.pitch = -0.35;
    crate::seats::tests::press_e(&mut g, 0);
    for _ in 0..60 {
        g.step();
    }
    let inside_opened = g.base_door_angle(0).unwrap_or(0.0);
    crate::seats::tests::press_e(&mut g, 1);
    for _ in 0..60 {
        g.step();
    }
    let outside_opened = g.base_door_angle(0).unwrap_or(0.0);
    println!(
        "CELL DOOR E: from inside {inside_opened:.1} degrees open, then from outside {outside_opened:.1}"
    );
    assert!(rows[0].1.is_none(), "walking into it does not force it");
    assert!(rows[1].1.is_none(), "one hand does not force it");
    assert!(rows[2].1.is_some(), "both hands force it");
    assert!(inside_opened < 5.0, "E from inside does nothing");
    assert!(outside_opened > 45.0, "E from outside opens it");
}

/// D-189, the owner: "They clear zombies in their way or at the base entrances." A zombie let in at
/// the main gate coming for a player standing behind the gate's west guard: what the guards did to
/// it, and when.
#[test]
fn the_gate_guards_smash_a_zombie() {
    let mut rows = Vec::new();
    let only: Option<usize> = std::env::var("GATE_ONLY").ok().and_then(|v| v.parse().ok());
    for (k, dx) in [0.0f32, -0.6, 0.6].into_iter().enumerate() {
        if only.is_some_and(|o| o != k) {
            continue;
        }
        let mut g = town(1);
        let b = g.city.base.clone().unwrap();
        put(&mut g, 0, Vec3::new(121.0, 0.0, 150.0));
        for _ in 0..60 {
            g.step();
        }
        // (in line with the gate's west guard, as the pictures have it, and a little either side)
        let at = Vec3::new(
            b.posts[0].0.x + dx,
            0.0,
            b.gates[0].0.z + b.gates[0].1.z * 7.0,
        );
        let feet = Vec3::new(at.x, g.floor_at(at.x, at.z, 2.0), at.z);
        g.spawn_zombie_of(0, feet, 0.0).expect("a zombie");
        let z = g.zombies.len() - 1;
        let mut gone = None;
        for i in 0..(40.0 / DT) as usize {
            g.players[0].input = Input::default();
            g.step();
            if std::env::var_os("BASE_TRACE").is_some() && i % 30 == 0 && z < g.zombies.len() {
                let zp = g.body_at(g.zombies[z].body.parts[h::PELVIS]);
                for t in 0..2.min(g.troopers.list.len()) {
                    let tr = &g.troopers.list[t];
                    let b = tr.brain.as_deref().unwrap();
                    let p = pelvis(&g, t);
                    println!(
                        "GATE TRACE {:.1} s robot {t}: at {:.1},{:.1} {:?} {:?} strike {:?}; zombie at {:.1},{:.1}, {:.2} m off",
                        i as f32 * DT,
                        p.x,
                        p.z,
                        tr.life,
                        b.task,
                        b.strike.map(|s| (s.armed, s.left, s.from)),
                        zp.x,
                        zp.z,
                        (zp - p).with_y(0.0).length()
                    );
                }
            }
            if gone.is_none() && !g.zombie_alive(z) {
                gone = Some(i as f32 * DT);
                break;
            }
        }
        let up = g
            .troopers
            .list
            .iter()
            .filter(|t| t.life == Life::Up)
            .count();
        for (t, tr) in g.troopers.list.iter().enumerate() {
            let b = tr.brain.as_deref().unwrap();
            println!(
                "GATE ZOMBIE {k} robot {t} ({}, {:?}): {:?}, {:?}",
                b.walk, b.duty, tr.life, b.task
            );
        }
        println!(
            "GATE ZOMBIE {k} (let in {dx:+.1} m off the west guard's line): dead at {}, heads off {}, parts off {}, the player {}, robots up {up} of {}",
            gone.map_or("never (40 s)".into(), |s| format!("{s:.1} s")),
            g.base.zombie_heads,
            g.base.zombie_parts,
            if matches!(g.players[0].mode, Mode::Dead { .. }) {
                "dead"
            } else {
                "alive"
            },
            g.troopers.list.len()
        );
        rows.push(gone);
    }
    let killed = rows.iter().filter(|r| r.is_some()).count();
    assert!(
        killed >= 2,
        "the guards killed the zombie in at least 2 of 3: {rows:?}"
    );
}

/// D-189, the owner: "i think the robots can have different walks". The base's robots awake at their
/// work for 120 s with a player in the yard and a zombie let in at the gate every 20 s: which fell,
/// and when, by walk. `BASE_WALK=march` gives every robot that walk instead of its role's.
#[test]
#[ignore = "a measure: cargo test -p play --release base_walks_measured -- --ignored --nocapture"]
fn base_walks_measured() {
    let mut g = town(1);
    let b = g.city.base.clone().unwrap();
    if let Ok(w) = std::env::var("BASE_WALK") {
        let style = Style::named(&w).expect("a walk");
        for t in 0..g.troopers.list.len() {
            let tr = &mut g.troopers.list[t];
            let tune = lab::march::Tune::for_style(style.name);
            let mut walker = lab::march::Walker::new(&g.world, &tr.body, style);
            walker.set_tune(tune);
            tr.walker = walker;
            if let Some(br) = tr.brain.as_deref_mut() {
                br.walk = style.name;
            }
        }
    }
    put(&mut g, 0, Vec3::new(110.0, 0.0, 158.0));
    let mut fell: Vec<Option<f32>> = vec![None; g.troopers.list.len()];
    for i in 0..(120.0 / DT) as usize {
        if i % (20.0 / DT) as usize == (2.0 / DT) as usize {
            let at = b.gates[0].0 + b.gates[0].1 * 9.0;
            let feet = Vec3::new(at.x, g.floor_at(at.x, at.z, 2.0), at.z);
            let _ = g.spawn_zombie_of(0, feet, 0.0);
        }
        g.players[0].input = Input::default();
        g.step();
        for (t, tr) in g.troopers.list.iter().enumerate().take(fell.len()) {
            if fell[t].is_none() && tr.life != Life::Up {
                fell[t] = Some(i as f32 * DT);
            }
        }
    }
    for (t, tr) in g.troopers.list.iter().enumerate().take(fell.len()) {
        let br = tr.brain.as_deref().unwrap();
        println!(
            "BASE WALKS robot {t} ({}, {:?}): first down at {:?}, zapped {} times, {:?} at the end",
            br.walk, br.duty, fell[t], br.zaps, tr.life
        );
    }
    let zaps: u32 = g
        .troopers
        .list
        .iter()
        .filter_map(|t| t.brain.as_deref())
        .map(|b| b.zaps)
        .sum();
    let up = g
        .troopers
        .list
        .iter()
        .filter(|t| t.life == Life::Up)
        .count();
    println!(
        "BASE WALKS: {zaps} zaps in 120 s among {} robots, {up} up at the end",
        g.troopers.list.len()
    );
    println!(
        "BASE WALKS: {} of {} fell in 120 s; zombies' heads off {}, parts {}",
        fell.iter().filter(|f| f.is_some()).count(),
        fell.len(),
        g.base.zombie_heads,
        g.base.zombie_parts
    );
}

/// D-189, the owner: "Robot termination mode: triggered if you ever kill a black robot (not the
/// Trump dummies) or escape jail". Jailed, let out by a friend's E at the door, and walked out: the
/// skull on their screen, the robots after them to kill, their eyes lit.
#[test]
fn getting_out_of_a_cell_dooms_you() {
    let mut g = town(2);
    let b = g.city.base.clone().unwrap();
    in_cell(&mut g, 0, 0);
    let id = g.players[0].id;
    g.base.jailed.insert(id, 0);
    let (tx, rx) = mpsc::channel();
    g.players[0].tx = tx.into();
    put(&mut g, 1, b.cells[0].front + Vec3::X * 0.2);
    g.players[1].input.yaw = std::f32::consts::FRAC_PI_2;
    g.players[1].input.pitch = -0.35;
    // (at the cell's back, out of the leaf's way as it swings in)
    put(
        &mut g,
        0,
        Vec3::new(b.cells[0].inside[0] + 1.0, 0.0, b.cells[0].front.z + 0.2),
    );
    crate::seats::tests::press_e(&mut g, 1);
    for _ in 0..90 {
        g.step();
    }
    // out through the door
    for _ in 0..(4.0 / DT) as usize {
        g.players[0].input = Input {
            yaw: -std::f32::consts::FRAC_PI_2,
            f: 1.0,
            ..Input::default()
        };
        g.step();
    }
    let skull = rx
        .try_iter()
        .filter_map(|m| match m {
            Out::Text(t) => Some(t),
            _ => None,
        })
        .any(|t| t.contains("skull") && t.contains("true"));
    for _ in 0..60 {
        g.step();
    }
    let red = g
        .troopers
        .list
        .iter()
        .filter(|t| t.mood == crate::trooper::Mood::Berserk)
        .count();
    println!(
        "BASE ESCAPE: out at {:?}, doomed {}, the skull sent {skull}, robots with red eyes {red}",
        feet(&g, 0),
        g.base.doomed.contains(&id)
    );
    assert!(g.base.doomed.contains(&id), "doomed");
    assert!(skull, "the skull on their screen");
    assert!(red >= 1, "some robot's eyes red");
}

/// D-189's addition (the owner: "maybe in terminator mode they could run"): a robot told to walk 25 m
/// down the far floor at a pace, on march's walk and on the run: whether it stays up and how fast it
/// goes.
#[test]
#[ignore = "a measure: cargo test -p play --release robot_paces_measured -- --ignored --nocapture"]
fn robot_paces_measured() {
    for (style, tune) in [(Style::MARCH, "march"), (Style::RUN, "march")] {
        for pace in [1.2f32, 1.6, 2.0, 2.5, 3.0] {
            let mut g = floor(0);
            let t = g.spawn_trooper(AT, 0.0, Style::MARCH).expect("a robot");
            {
                let tr = &mut g.troopers.list[t];
                let mut w = lab::march::Walker::new(&g.world, &tr.body, style);
                w.set_tune(lab::march::Tune::for_style(tune));
                tr.walker = w;
                tr.pace = Some(pace);
            }
            for _ in 0..60 {
                g.step();
            }
            let from = pelvis(&g, t);
            g.troopers.list[t].route = vec![AT + Vec3::Z * 40.0];
            let (mut fell, mut at20) = (None, None);
            for i in 0..(30.0 / DT) as usize {
                g.step();
                if g.troopers.list[t].life != Life::Up {
                    fell = Some(i as f32 * DT);
                    break;
                }
                if at20.is_none() && pelvis(&g, t).z - from.z > 20.0 {
                    at20 = Some(i as f32 * DT);
                    break;
                }
            }
            let went = pelvis(&g, t).z - from.z;
            println!(
                "ROBOT PACE {} at {pace:.1} m/s asked: {}, went {went:.1} m{}",
                style.name,
                fell.map_or("up".into(), |s| format!("fell at {s:.1} s")),
                at20.map_or(String::new(), |s| format!(
                    ", 20 m in {s:.1} s ({:.2} m/s, {:.1} mph)",
                    20.0 / s,
                    20.0 / s * 2.237
                ))
            );
        }
    }
}

/// D-189's addition, the zap: a base robot on the far floor shoved over lies, then zaps to a
/// standing place near by and is up there at once; when, how far, and the flash and crack sent.
#[test]
fn a_fallen_robot_zaps_back_upright() {
    let mut g = floor(1);
    put(&mut g, 0, AT + Vec3::new(0.0, 0.0, 20.0));
    let t = guard(&mut g, AT, 0.0);
    let chest = g.troopers.list[t].body.parts[h::CHEST];
    let at = g.body_at(chest);
    g.knock(chest, at, Vec3::Z * 400.0);
    let (mut down, mut zapped, mut event) = (None, None, false);
    let from = pelvis(&g, t);
    for i in 0..(10.0 / DT) as usize {
        g.step();
        let tr = &g.troopers.list[t];
        if down.is_none() && tr.life != Life::Up {
            down = Some(i as f32 * DT);
        }
        if g.events.iter().any(|e| e["k"] == "robot_zap") {
            event = true;
        }
        g.events.clear();
        if zapped.is_none() && tr.brain.as_deref().is_some_and(|b| b.zaps > 0) {
            zapped = Some(i as f32 * DT);
        }
    }
    let to = pelvis(&g, t);
    let life = g.troopers.list[t].life;
    println!(
        "ROBOT ZAP: down at {down:?} s, zapped at {zapped:?} s, {:.2} m from where it stood, {life:?} 10 s on, the zap sent {event}",
        (to - from).with_y(0.0).length()
    );
    assert!(down.is_some(), "it went down");
    assert!(zapped.is_some() && event, "it zapped");
    assert_eq!(life, Life::Up, "up after the zap");
}

/// D-189's addition, the zap up a ledge: a guard whose post is on a platform 0.8 m high (too high to
/// step up) walks to its edge and is stopped there, or falls against it, and zaps onto its top
/// within 40 s (fallen, a zap takes the nearest ring first, 1.5 m, so it may take more than one).
#[test]
fn a_stopped_robot_zaps_up_onto_a_ledge() {
    let mut g = floor(1);
    put(&mut g, 0, AT + Vec3::new(6.0, 0.0, 0.0));
    g.world
        .create_body(
            &oxijolt::Shape::new_box(Vec3::new(4.0, 0.4, 3.0).into()).expect("a box"),
            &oxijolt::BodySettings::new_static()
                .position(v3(AT + Vec3::new(0.0, 0.4, 4.5)))
                .friction(0.8),
        )
        .expect("the platform");
    let t = guard(&mut g, AT, 0.0);
    if let Some(b) = g.troopers.list[t].brain.as_deref_mut() {
        b.duty = Duty::Guard {
            at: AT + Vec3::new(0.0, 0.0, 4.0),
            facing: 0.0,
        };
    }
    let mut zapped = None;
    for i in 0..(40.0 / DT) as usize {
        g.step();
        if zapped.is_none()
            && g.troopers.list[t]
                .brain
                .as_deref()
                .is_some_and(|b| b.zaps > 0)
        {
            zapped = Some(i as f32 * DT);
        }
    }
    let p = pelvis(&g, t);
    let life = g.troopers.list[t].life;
    println!(
        "ROBOT LEDGE: first zapped at {zapped:?} s, zapped {} times, its pelvis at ({:.2}, {:.2}, {:.2}) 40 s on, {life:?}",
        g.troopers.list[t].brain.as_deref().map_or(0, |b| b.zaps),
        p.x - AT.x,
        p.y,
        p.z - AT.z
    );
    assert!(zapped.is_some(), "it zapped");
    assert!(p.y > 1.3 && p.z - AT.z > 1.5, "on the platform");
    assert_eq!(life, Life::Up, "up there");
}

/// The robots on the base's paving (D-189's addition, where they fell in the chase): a robot on
/// each of six legs across the north yard (each alone in a game of its own), walking it back and
/// forth 120 s without a mind (no zap), at its own pace and at termination's: when each first
/// fell. `YARD_FAR=1` the same legs on the far floor, `YARD_LONG=1` six straight 90 m legs there,
/// `YARD_TRACE=N` leg N's walk every 0.1 s, `PLAY_TURN_AT_ONCE=1` the old turning.
#[test]
#[ignore = "a measure: cargo test -p play --release yard_walks_measured -- --ignored --nocapture"]
fn yard_walks_measured() {
    let legs = [
        (Vec3::new(121.0, 0.0, 141.0), Vec3::new(110.0, 0.0, 148.0)),
        (Vec3::new(126.0, 0.0, 141.0), Vec3::new(112.0, 0.0, 146.0)),
        (Vec3::new(138.0, 0.0, 152.0), Vec3::new(112.0, 0.0, 147.0)),
        (Vec3::new(108.0, 0.0, 160.0), Vec3::new(118.0, 0.0, 156.0)),
        (Vec3::new(95.0, 0.0, 150.0), Vec3::new(130.0, 0.0, 150.0)),
        (Vec3::new(124.0, 0.0, 132.0), Vec3::new(124.0, 0.0, 152.0)),
    ];
    // (`YARD_LONG=1`: six straight legs 90 m long instead, at six headings: walking on, no turn)
    let legs: Vec<(Vec3, Vec3)> = if std::env::var_os("YARD_LONG").is_some() {
        (0..6)
            .map(|k| {
                // (15 m apart, headed up or down the floor and a little across, never crossing)
                let a = if k % 2 == 0 {
                    0.0
                } else {
                    std::f32::consts::PI
                } + (k / 2) as f32 * 0.12;
                let c = Vec3::new(115.0 + (k as f32 - 2.5) * 15.0, 0.0, 150.0);
                (c, c + Vec3::new(a.sin(), 0.0, a.cos()) * 90.0)
            })
            .collect()
    } else {
        legs.to_vec()
    };
    // (`YARD_FAR=1`: the same legs on the far floor, one flat body, to tell the paving from the walk)
    let far = std::env::var_os("YARD_FAR").is_some() || std::env::var_os("YARD_LONG").is_some();
    let shift = if far {
        AT - Vec3::new(115.0, 0.0, 150.0)
    } else {
        Vec3::ZERO
    };
    // (each robot alone in a game of its own: some legs cross, and robots met there)
    let all_legs = legs;
    // (`YARD_PACE`: the second pace other than termination's)
    let fast: f32 = std::env::var("YARD_PACE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(crate::base::terminate_pace());
    for pace in [None, Some(fast)] {
        let mut downs = 0;
        for (n, leg) in all_legs.iter().enumerate() {
            let legs = [*leg];
            let mut g = if far {
                floor(0)
            } else {
                let mut g = Game::new(1987, &repo_root()).expect("a game");
                crate::tests::smart::clear(&mut g);
                g.step();
                g
            };
            let ts: Vec<usize> = legs
                .iter()
                .map(|&(a, b)| (a + shift, b + shift))
                .map(|(a, b)| {
                    let a = a.with_y(g.floor_at(a.x, a.z, 3.0));
                    let d = b - a;
                    let t = g
                        .spawn_trooper(a, d.x.atan2(d.z), Style::MARCH)
                        .expect("a robot");
                    let tr = &mut g.troopers.list[t];
                    tr.route = vec![b.with_y(0.0), a.with_y(0.0)];
                    tr.next = 0;
                    tr.lap = true;
                    tr.pace = pace;
                    t
                })
                .collect();
            let mut fell: Vec<Option<(f32, Vec3)>> = vec![None; ts.len()];
            let mut went = vec![0.0f32; ts.len()];
            let mut last: Vec<Vec3> = ts.iter().map(|&t| pelvis(&g, t)).collect();
            for i in 0..(120.0 / DT) as usize {
                g.step();
                for (k, &t) in ts.iter().enumerate() {
                    if fell[k].is_some() {
                        continue;
                    }
                    let p = pelvis(&g, t);
                    if std::env::var("YARD_TRACE")
                        .ok()
                        .and_then(|v| v.parse::<usize>().ok())
                        == Some(n)
                        && i % 6 == 0
                    {
                        let tr = &g.troopers.list[t];
                        let s = lab::humanoid::State::read(&g.world, &tr.body);
                        println!(
                            "TRACE {:5.1} {:?} cmd {:.2} head {:.2} pelvis-yaw {:.2} feet {:.2} at {:.1},{:.1} v {:.2} up {:.2} next {}",
                            i as f32 * DT,
                            tr.walker.mode,
                            tr.cmd.speed,
                            tr.cmd.heading,
                            lab::march::yaw_of(s.rot[lab::humanoid::PELVIS]),
                            tr.walker.feet_facing(),
                            p.x - shift.x,
                            p.z - shift.z,
                            s.com_velocity().with_y(0.0).length(),
                            s.upright(),
                            tr.next
                        );
                    }
                    went[k] += p.with_y(0.0).distance(last[k].with_y(0.0));
                    last[k] = p;
                    if g.troopers.list[t].life != Life::Up {
                        fell[k] = Some((i as f32 * DT, p));
                    }
                }
            }
            downs += fell.iter().filter(|f| f.is_some()).count();
            for (_, f) in fell.iter().enumerate() {
                let k = n;
                println!(
                    "YARD WALK {} leg {k}: {}, walked {:.0} m",
                    pace.map_or("own pace".into(), |p| format!("pace {p:.1}")),
                    f.map_or("up 120 s".into(), |(s, p)| format!(
                        "fell at {s:.1} s at ({:.1}, {:.1})",
                        p.x, p.z
                    )),
                    went[0]
                );
            }
        }
        println!(
            "YARD WALKS {}: {downs} of {} fell in 120 s, each alone",
            pace.map_or("own pace".into(), |p| format!("pace {p:.1}")),
            all_legs.len()
        );
    }
}

/// A base robot's mind walking it between posts (D-189's addition, why robots with minds fall
/// where robots without do not): on the far floor, the player 20 m off, a guard whose post moves
/// 14 m every 20 s for 120 s; how often it went down (each a zap). `POSTS_TRACE=1` its walk.
#[test]
#[ignore = "a measure: cargo test -p play --release posts_walked_measured -- --ignored --nocapture"]
fn posts_walked_measured() {
    for k in 0..3u32 {
        let mut g = floor(1);
        put(&mut g, 0, AT + Vec3::new(-20.0, 0.0, 0.0));
        let t = guard(&mut g, AT, 0.0);
        let posts = [AT, AT + Vec3::new(8.0 + k as f32, 0.0, 11.0)];
        let (mut downs, mut was_up) = (0, true);
        for i in 0..(120.0 / DT) as usize {
            if i % (20.0 / DT) as usize == 0 {
                let at = posts[(i / (20.0 / DT) as usize + 1) % 2];
                if let Some(b) = g.troopers.list[t].brain.as_deref_mut() {
                    b.duty = Duty::Guard { at, facing: 0.0 };
                }
            }
            g.step();
            let tr = &g.troopers.list[t];
            let up = tr.life == Life::Up;
            if was_up && !up {
                downs += 1;
            }
            was_up = up;
            if std::env::var_os("POSTS_TRACE").is_some() && i % 6 == 0 && k == 0 {
                let s = lab::humanoid::State::read(&g.world, &tr.body);
                let p = s.pos[lab::humanoid::PELVIS];
                println!(
                    "POSTS {:5.1} {:?} {:?} task {:?} cmd {:.2} head {:.2} pelvis-yaw {:.2} feet {:.2} at {:.1},{:.1} v {:.2} up {:.2} spot {} route {}",
                    i as f32 * DT,
                    tr.life,
                    tr.walker.mode,
                    tr.brain.as_deref().map(|b| b.task),
                    tr.cmd.speed,
                    tr.cmd.heading,
                    lab::march::yaw_of(s.rot[lab::humanoid::PELVIS]),
                    tr.walker.feet_facing(),
                    p.x - AT.x,
                    p.z - AT.z,
                    s.com_velocity().with_y(0.0).length(),
                    s.upright(),
                    tr.spot_turning,
                    tr.route.len()
                );
            }
        }
        let b = g.troopers.list[t].brain.as_deref().unwrap();
        println!(
            "POSTS WALKED {k}: down {downs} times, zapped {} times in 120 s",
            b.zaps
        );
    }
}

/// The chase in the north yard (D-189's addition; `doom.mp4`'s): the town's base, player 0
/// standing at (110, 148), targeted 10 s in, 60 s; at each robot's fall, what was nearest it (the
/// nearest other robot, the player) and what it was doing.
#[test]
#[ignore = "a measure: cargo test -p play --release yard_chase_measured -- --ignored --nocapture"]
fn yard_chase_measured() {
    let mut g = town(1);
    put(&mut g, 0, Vec3::new(110.0, 0.0, 148.0));
    let mut was: Vec<bool> = vec![true; g.troopers.list.len()];
    let mut falls = 0;
    for i in 0..(60.0 / DT) as usize {
        if i == (10.0 / DT) as usize {
            let id = g.players[0].id;
            g.doom(id, "a measure");
        }
        g.players[0].input = Input::default();
        g.step();
        let me = feet(&g, 0);
        if let Some(t) = std::env::var("CHASE_TRACE")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            && i % 6 == 0
        {
            let tr = &g.troopers.list[t];
            let s = lab::humanoid::State::read(&g.world, &tr.body);
            let p = s.pos[lab::humanoid::PELVIS];
            println!(
                "CHASE {:5.1} {:?} {:?} task {:?} cmd {:.2} head {:.2} pelvis-yaw {:.2} feet {:.2} at {:.1},{:.1} v {:.2} up {:.2} spot {} steer {:.2} pace {:?}",
                i as f32 * DT,
                tr.life,
                tr.walker.mode,
                tr.brain.as_deref().map(|b| b.task),
                tr.cmd.speed,
                tr.cmd.heading,
                lab::march::yaw_of(s.rot[lab::humanoid::PELVIS]),
                tr.walker.feet_facing(),
                p.x,
                p.z,
                s.com_velocity().with_y(0.0).length(),
                s.upright(),
                tr.spot_turning,
                tr.steer,
                tr.pace
            );
        }
        for t in 0..g.troopers.list.len() {
            let up = g.troopers.list[t].life == Life::Up;
            if t < was.len() && was[t] && !up {
                falls += 1;
                let p = pelvis(&g, t);
                let near = (0..g.troopers.list.len())
                    .filter(|&o| o != t)
                    .map(|o| (o, pelvis(&g, o).with_y(0.0).distance(p.with_y(0.0))))
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                let b = g.troopers.list[t].brain.as_deref();
                println!(
                    "YARD CHASE {:5.1} s robot {t} fell at ({:.1}, {:.1}): nearest robot {:?}, the player {:.1} m off, task {:?}, striking {}",
                    i as f32 * DT,
                    p.x,
                    p.z,
                    near.map(|(o, d)| format!("{o} at {d:.1} m")),
                    p.with_y(0.0).distance(me.with_y(0.0)),
                    b.map(|b| b.task),
                    b.is_some_and(|b| b.strike.is_some())
                );
            }
            if t < was.len() {
                was[t] = up;
            }
        }
    }
    let zaps: u32 = g
        .troopers
        .list
        .iter()
        .filter_map(|t| t.brain.as_deref())
        .map(|b| b.zaps)
        .sum();
    println!(
        "YARD CHASE: {falls} falls, {zaps} zaps in 60 s, the player dead {}",
        matches!(g.players[0].mode, Mode::Dead { .. })
    );
}

/// A static box for the zap's tests: its middle and half sides.
fn zap_box(g: &mut Game, mid: Vec3, half: Vec3) {
    g.world
        .create_body(
            &oxijolt::Shape::new_box(half.into()).expect("a box"),
            &oxijolt::BodySettings::new_static()
                .position(v3(mid))
                .friction(0.8),
        )
        .expect("the box");
}

/// D-189's addition (zap3; the owner: "i like the idea of zapping anywhere, even out of sight"): a
/// guard stopped against a wall 3 m high with its post behind it finds its place past the wall,
/// out of its sight; with its post on its own side, a place on its own side.
#[test]
fn a_stopped_robot_zaps_through_a_wall_toward_its_post() {
    let mut g = floor(1);
    put(&mut g, 0, AT + Vec3::new(20.0, 0.0, 0.0));
    zap_box(
        &mut g,
        AT + Vec3::new(0.0, 1.5, 2.5),
        Vec3::new(6.0, 1.5, 0.2),
    );
    let t = guard(&mut g, AT + Vec3::Z * 1.7, 0.0);
    let at = pelvis(&g, t);
    let past = g.zap_place(t, at, AT + Vec3::Z * 7.0, false);
    let back = g.zap_place(t, at, AT - Vec3::Z * 7.0, false);
    println!(
        "ROBOT ZAP THROUGH A WALL: post behind the wall, to {past:?}; post on its side, to {back:?}"
    );
    assert!(
        past.is_some_and(|p| p.z > AT.z + 2.7),
        "through the wall toward its post"
    );
    assert!(
        back.is_some_and(|p| p.z < AT.z + 2.3),
        "its own side, its post there"
    );
}

/// D-189's addition (zap3): a place out of a robot's sight only when it gets it on toward its
/// goal: not shut in a pen (unless the goal is in there), not up on a roof (unless the goal is up
/// there), not in a cell, and nearer the goal by `ZAP_GAIN`.
#[test]
fn a_zap_out_of_sight_only_gets_it_on() {
    let mut g = floor(0);
    // (a pen, 3 m square inside, walls 3 m high, no roof)
    let pen = AT + Vec3::new(10.0, 0.0, 0.0);
    for (d, half) in [
        (Vec3::new(1.7, 1.5, 0.0), Vec3::new(0.2, 1.5, 1.9)),
        (Vec3::new(-1.7, 1.5, 0.0), Vec3::new(0.2, 1.5, 1.9)),
        (Vec3::new(0.0, 1.5, 1.7), Vec3::new(1.9, 1.5, 0.2)),
        (Vec3::new(0.0, 1.5, -1.7), Vec3::new(1.9, 1.5, 0.2)),
    ] {
        zap_box(&mut g, pen + d, half);
    }
    // (a roof 2 m up, 4 m square)
    let roof = AT + Vec3::new(-10.0, 0.0, 0.0);
    zap_box(&mut g, roof + Vec3::Y, Vec3::new(2.0, 1.0, 2.0));
    for _ in 0..5 {
        g.step();
    }
    let open = AT + Vec3::new(0.0, 0.0, -10.0);
    let cell = {
        let r = g.city.base.as_ref().expect("the base").cells[0].inside;
        Vec3::new((r[0] + r[2]) / 2.0, 0.0, (r[1] + r[3]) / 2.0)
    };
    let cases = [
        (
            "shut in a pen, the goal beyond",
            pen,
            pen + Vec3::Z * 12.0,
            20.0,
            0.0,
            false,
        ),
        (
            "in a pen with the goal",
            pen,
            pen + Vec3::X * 0.5,
            20.0,
            0.0,
            true,
        ),
        (
            "up on a roof, the goal down beyond",
            roof + Vec3::Y * 2.0,
            roof + Vec3::Z * 10.0,
            20.0,
            0.0,
            false,
        ),
        (
            "up on a roof with the goal",
            roof + Vec3::Y * 2.0,
            roof + Vec3::new(0.5, 2.0, 0.0),
            20.0,
            2.0,
            true,
        ),
        (
            "open ground toward the goal",
            open,
            open - Vec3::Z * 10.0,
            20.0,
            0.0,
            true,
        ),
        (
            "open ground, too little nearer",
            open,
            open - Vec3::Z * 10.0,
            11.0,
            0.0,
            false,
        ),
        ("in a cell", cell, cell + Vec3::X * 0.5, 100.0, 0.0, false),
    ];
    let mut wrong = Vec::new();
    for (name, top, toward, now, floor_y, want) in cases {
        let got = g.zap_onward(top, 0.0, toward, now, floor_y);
        println!("ZAP ONWARD {name}: {got}");
        if got != want {
            wrong.push(name);
        }
    }
    assert!(wrong.is_empty(), "wrong: {wrong:?}");
}

/// Player `k` looks at `at` from their eye.
fn look_at(g: &mut Game, k: usize, at: Vec3) {
    let eye = feet(g, k) + Vec3::Y * (HEIGHT - 0.18);
    let d = at - eye;
    g.players[k].input.yaw = (-d.x).atan2(-d.z);
    g.players[k].input.pitch = d.y.atan2(d.with_y(0.0).length());
}

/// The cell's door's leaf, its middle.
fn leaf(g: &Game, c: usize) -> Vec3 {
    g.body_at(g.base.doors[c].body)
}

/// A jailbreak (D-194): player 0 in cell 0, its door latched, the wand back in hand; `how`:
/// "pull" (the wand's grab on the leaf, walking back from it 4 s), "blast" (the wand's tap at the
/// leaf every 0.4 s, 12 times), "friend blast" (player 1 outside before its door doing the same) or
/// "friend pull" (player 1 outside, the grab and walking back). Whether its latch gave, its hinge
/// tore, its latch's and hinge's most, and whether player 0 walked out after.
fn jailbreak(how: &str) -> (Option<f32>, Option<f32>, f32, (f32, f32), Game) {
    let mut g = town(2);
    in_cell(&mut g, 0, 0);
    let b = g.city.base.clone().unwrap();
    // (jailed there: its wand back in hand, as taken off the table, D-189)
    g.jail(0, 0, &b);
    let k = if how.starts_with("friend") { 1 } else { 0 };
    if k == 1 {
        put(&mut g, 1, b.cells[0].front + Vec3::X * 1.0);
        for _ in 0..30 {
            g.step();
        }
    }
    g.give_wand(k, Tool::Beam);
    let (mut gave, mut tore) = (None, None);
    let secs = if how.ends_with("blast") { 5.2 } else { 5.0 };
    for i in 0..(secs / DT) as usize {
        let s = i as f32 * DT;
        let at = leaf(&g, 0);
        let p = &mut g.players[k].input;
        p.f = 0.0;
        if how.ends_with("blast") {
            // a tap: down one tick, up the next, every 0.4 s
            p.grab = i % 24 == 0;
            look_at(&mut g, k, at);
        } else {
            p.grab = s > 0.2;
            if s < 0.2 {
                look_at(&mut g, k, at);
            }
            g.players[k].input.f = if s > 1.0 { -1.0 } else { 0.0 };
        }
        g.step();
        if gave.is_none() && g.base.doors[0].given.is_some() {
            gave = Some(s);
        }
        if tore.is_none() && g.base.doors[0].torn.is_some() {
            tore = Some(s);
        }
    }
    let d = &g.base.doors[0];
    (gave, tore, d.peak, d.hinge_peak, g)
}

/// What a jailbreak's ways put on a cell's door (D-194, a measure): its latch's most (N·m), its
/// hinge's most pull (N) and wrench (N·m), and when each gave.
#[test]
#[ignore = "a measure: cargo test -p play --release jailbreak_measured -- --ignored --nocapture"]
fn jailbreak_measured() {
    for how in ["pull", "blast", "friend blast", "friend pull"] {
        let (gave, tore, latch, hinge, g) = jailbreak(how);
        println!(
            "JAILBREAK {how}: latch gave {gave:?} (its most {latch:.0} N·m), hinge tore {tore:?} (its most {:.0} N, {:.0} N·m, bent {:.0} N·m·s), the door {:?} degrees open",
            hinge.0,
            hinge.1,
            g.base.doors[0].bend,
            g.base_door_angle(0)
        );
    }
}

/// D-194's jailbreak, the owner (2026-11-18): "i think the player can blast or bend the cell door or
/// window bars out with it"; "or even breaking you out of jail". From inside, the wand's grab pulling
/// on the door tears it off its hinge; the wand's taps on it from inside bend it off in a few; a
/// friend's taps on it from outside force its latch and it swings in. Walked out after the first,
/// they are targeted for termination (D-189).
#[test]
fn a_cell_door_is_torn_off_or_blasted_open_with_the_wand() {
    let (_, tore, _, (hf, hm), mut g) = jailbreak("pull");
    println!("JAILBREAK pull: torn at {tore:?} s ({hf:.0} N, {hm:.0} N·m at most)");
    assert!(tore.is_some(), "the wand's pull tears the door off");
    // out through the doorway
    let b = g.city.base.clone().unwrap();
    let out = b.cells[0].front + Vec3::X * 1.5;
    let id = g.players[0].id;
    g.players[0].input = Input::default();
    for _ in 0..(6.0 / DT) as usize {
        let f = feet(&g, 0);
        let d = out - f;
        g.players[0].input.yaw = (-d.x).atan2(-d.z);
        g.players[0].input.f = if d.with_y(0.0).length() > 0.4 {
            1.0
        } else {
            0.0
        };
        g.step();
    }
    let f = feet(&g, 0);
    println!(
        "JAILBREAK out: at ({:.1}, {:.1}), in a cell {:?}, doomed {}",
        f.x,
        f.z,
        b.cell_at(f),
        g.base.doomed.contains(&id)
    );
    assert!(b.cell_at(f).is_none(), "walked out");
    assert!(
        g.base.doomed.contains(&id),
        "targeted for termination (D-189)"
    );
    let (_, tore, _, _, _) = jailbreak("blast");
    println!("JAILBREAK blast: torn at {tore:?} s");
    assert!(tore.is_some(), "the wand's taps bend it off");
    let (gave, _, latch, _, g) = jailbreak("friend blast");
    let open = g.base_door_angle(0).unwrap_or(0.0);
    println!(
        "JAILBREAK friend blast: forced at {gave:?} s ({latch:.0} N·m), {open:.0} degrees open"
    );
    assert!(
        gave.is_some() && open > 45.0,
        "a friend's taps from outside blast it open"
    );
}

/// Cell `c`'s window's bars still in it (either weld holding).
fn bars_in(g: &Game, c: usize) -> Vec<usize> {
    (0..g.base.bars.len())
        .filter(|&i| g.base.bars[i].cell == c && g.base.bars[i].welds.iter().any(Option::is_some))
        .collect()
}

/// A window break (D-194's addition, Q209): player 0 jailed in cell 0 with the wand back; `how`:
/// "pull" (the wand's grab on each bar left in turn, walking back 0.6 s), "blast" (the wand's tap
/// at the nearest bar every 0.4 s), "friend pull" (player 1 outside the wall doing the same as
/// "pull"), or "hands" (both hands on a bar, pulling back 4 s). How many bars came out, when the
/// third did, the most a weld carried.
fn window_break(how: &str, secs: f32) -> (usize, Option<f32>, f32, Game) {
    let mut g = town(2);
    in_cell(&mut g, 0, 0);
    let b = g.city.base.clone().unwrap();
    g.jail(0, 0, &b);
    let w = b.cells[0].window;
    let inside = Vec3::new(w.x + 1.0, 0.0, w.z);
    put(&mut g, 0, inside);
    let k = if how.starts_with("friend") { 1 } else { 0 };
    if k == 1 {
        put(
            &mut g,
            1,
            Vec3::new(w.x - b.cells[0].window_deep - 1.0, 0.0, w.z),
        );
    }
    if how != "hands" {
        g.give_wand(k, Tool::Beam);
    }
    for _ in 0..30 {
        g.step();
    }
    let before = bars_in(&g, 0).len();
    let mut third = None;
    let mut phase = 0usize;
    for i in 0..(secs / DT) as usize {
        let s = i as f32 * DT;
        let left = bars_in(&g, 0);
        if before - left.len() >= 3 && third.is_none() {
            third = Some(s);
        }
        let Some(&bar) = left.first() else {
            g.step();
            continue;
        };
        let at = g.body_at(g.base.bars[bar].body) + Vec3::Y * 0.3;
        let p = &mut g.players[k].input;
        p.f = 0.0;
        match how {
            "blast" => {
                p.grab = i % 24 == 0;
                look_at(&mut g, k, at);
            }
            "hands" => {
                g.players[k].slot = 1;
                let p = &mut g.players[k].input;
                p.slot = 1;
                p.grab = s > 0.2;
                p.rgrab = s > 0.2;
                if s < 0.2 {
                    look_at(&mut g, k, at);
                } else {
                    g.players[k].input.f = if s > 0.6 { -1.0 } else { 0.0 };
                }
            }
            _ => {
                // a 1.8 s round: aim and take hold, walk back 0.6 s (a cell is 5.4 m deep), let go
                // and step in again
                let t = s - phase as f32 * 1.8;
                if t >= 1.8 {
                    phase += 1;
                }
                // (let go standing still, so what it holds is not flung)
                p.grab = t > 0.15 && t < 1.2;
                if t < 0.15 {
                    look_at(&mut g, k, at);
                }
                g.players[k].input.f = if t > 0.4 && t < 1.0 {
                    -1.0
                } else if (1.2..1.75).contains(&t) {
                    1.0
                } else {
                    0.0
                };
            }
        }
        g.step();
    }
    let out = before - bars_in(&g, 0).len();
    let peak = g
        .base
        .bars
        .iter()
        .filter(|b| b.cell == 0)
        .map(|b| b.peak)
        .fold(0.0f32, f32::max);
    (out, third, peak, g)
}

/// What breaking a cell's window takes (D-194's addition, a measure).
#[test]
#[ignore = "a measure: cargo test -p play --release window_bars_measured -- --ignored --nocapture"]
fn window_bars_measured() {
    for how in ["pull", "blast", "friend pull", "hands"] {
        let (out, third, peak, g) = window_break(how, 12.0);
        let bend = g
            .base
            .bars
            .iter()
            .filter(|b| b.cell == 0)
            .flat_map(|b| b.bend)
            .fold(0.0f32, f32::max);
        let raw = g
            .base
            .bars
            .iter()
            .filter(|b| b.cell == 0)
            .map(|b| b.raw_peak)
            .fold(0.0f32, f32::max);
        println!(
            "WINDOW {how}: {out} of {} bars out, the third at {third:?} s; a weld's most {peak:.0} N (gives past {:.0}), bent at most {bend:.0} N·s (gives past {:.0}), in one tick at most {raw:.0} N",
            crate::base::WINDOW_BARS,
            crate::base::BAR_HOLDS,
            crate::base::BAR_BEND
        );
    }
}

/// D-194's addition, the owner (Q209): "yes let's add barred windows". Jailed with the wand back,
/// its grab pulls three of the window's four bars out; through the gap and out of the base, they
/// are targeted for termination (D-189: out of a cell). Both hands on a bar do not pull it out.
#[test]
fn a_cell_window_s_bars_come_out_and_you_climb_through() {
    let (out, third, _, mut g) = window_break("pull", 12.0);
    println!("WINDOW pull: {out} bars out, the third at {third:?} s");
    assert!(out >= 3, "the wand pulls the bars out");
    let b = g.city.base.clone().unwrap();
    let w = b.cells[0].window;
    let id = g.players[0].id;
    let goal = Vec3::new(w.x - b.cells[0].window_deep - 1.2, 0.0, w.z);
    g.players[0].input = Input::default();
    // (through the gap: the side the bars left)
    let gap = {
        let left: Vec<f32> = bars_in(&g, 0)
            .iter()
            .map(|&i| g.body_at(g.base.bars[i].body).z - w.z)
            .collect();
        if left.iter().any(|&z| z < 0.0) {
            0.12
        } else if left.is_empty() {
            0.0
        } else {
            -0.12
        }
    };
    let mut target = Vec3::new(w.x + 0.6, 0.0, w.z + gap);
    for n in 0..(8.0 / DT) as usize {
        let f = feet(&g, 0);
        if (f - target).with_y(0.0).length() < 0.3 && n > 0 {
            target = goal.with_z(w.z + gap);
        }
        let d = target - f;
        g.players[0].input.yaw = (-d.x).atan2(-d.z);
        g.players[0].input.f = if d.with_y(0.0).length() > 0.25 {
            1.0
        } else {
            0.0
        };
        g.step();
    }
    let f = feet(&g, 0);
    for bar in g.base.bars.iter().filter(|b| b.cell == 0) {
        let (c, r) = pose(&g.world, bar.body).unwrap();
        println!("WINDOW bar at {c:.2}, up {:.2}", (r * Vec3::Y).y);
    }
    println!(
        "WINDOW out: at ({:.2}, {:.2}, {:.2}), in a cell {:?}, outside the wall {}, targeted {}",
        f.x,
        f.y,
        f.z,
        b.cell_at(f),
        f.x < w.x - b.cells[0].window_deep,
        g.base.doomed.contains(&id)
    );
    assert!(f.x < w.x - b.cells[0].window_deep, "out through the window");
    assert!(g.base.doomed.contains(&id), "escaped: termination");
    let (out, _, peak, _) = window_break("hands", 5.0);
    println!("WINDOW hands: {out} bars out (a weld's most {peak:.0} N)");
    assert_eq!(out, 0, "hands do not pull a bar out");
}

/// D-177's third addition (the owner, 2026-11-25: "keep robot chase give up at 60s"): a robot knows
/// where a wanted player is and goes after them seen or not (D-177's second addition), but the chase
/// gives up `base::COOL` s after any robot last saw them, though one stands near: the player shut in
/// walls 3 m tall the robot cannot see over or through, 10 m from it, provoked once; wanted, chased,
/// then let go and the robot back to its work.
#[test]
fn the_robots_give_up_a_minute_after_they_last_saw_you() {
    let mut g = floor(1);
    let t = guard(&mut g, AT, 0.0);
    // (a pen round the player: four walls 3 m tall, 3 m across, 10 m from the robot)
    let pen = AT + Vec3::new(0.0, 0.0, 10.0);
    for (c, half) in [
        (Vec3::new(1.6, 1.5, 0.0), Vec3::new(0.1, 1.5, 1.7)),
        (Vec3::new(-1.6, 1.5, 0.0), Vec3::new(0.1, 1.5, 1.7)),
        (Vec3::new(0.0, 1.5, 1.6), Vec3::new(1.7, 1.5, 0.1)),
        (Vec3::new(0.0, 1.5, -1.6), Vec3::new(1.7, 1.5, 0.1)),
    ] {
        g.world
            .create_body(
                &Shape::new_box(half.into()).unwrap(),
                &BodySettings::new_static().position(v3(pen + c)),
            )
            .unwrap();
    }
    put(&mut g, 0, pen);
    for _ in 0..30 {
        g.step();
    }
    let id = g.players[0].id;
    let start = g.tick;
    g.provoke(id, "a test", pen);
    let (mut chased, mut let_go) = (None, None);
    while g.tick < start + (90.0 / DT) as u64 {
        g.step();
        let task = g.troopers.list[t].brain.as_deref().map(|b| b.task);
        if chased.is_none() && task == Some(Task::Chase { who: id }) {
            chased = Some(g.tick);
        }
        if let_go.is_none() && !g.base.wanted.contains_key(&id) {
            let_go = Some(g.tick);
        }
    }
    let task = g.troopers.list[t].brain.as_deref().map(|b| b.task);
    let near = g
        .body_at(g.troopers.list[t].body.parts[h::PELVIS])
        .distance(pen);
    let secs = |x: Option<u64>| x.map(|x| (x - start) as f32 * DT);
    println!(
        "BASE GIVE UP: chasing from {:?} s, let go at {:?} s, the robot {near:.1} m from the pen, its task then {task:?}",
        secs(chased),
        secs(let_go)
    );
    assert!(chased.is_some(), "it went after them unseen");
    let l = secs(let_go).expect("let go");
    assert!(
        (crate::base::COOL..crate::base::COOL + 1.0).contains(&l),
        "let go {l:.1} s on"
    );
    assert!(
        !matches!(task, Some(Task::Chase { .. })),
        "back to its work"
    );
}
