//! The robots' fire dog (D-207).

use super::*;
use crate::dog::{self, Input, Job, Life, Prey};
use crate::fire::Key;

/// Where these measures stand: the far floor east of the town (its top at 0).
const AT: Vec3 = Vec3::new(1000.0, 0.0, -600.0);

/// The far floor with `n` players joined, the horde and the spiders sent away, a step taken; the
/// dogs walk straight (no walk grid out there).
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
    g.dogs.straight = true;
    g.step();
    g
}

fn steps(g: &mut Game, n: u64) {
    for _ in 0..n {
        g.step();
    }
}

fn secs(g: &mut Game, s: f32) {
    steps(g, (s / DT) as u64);
}

/// A dog on the far floor at `at` facing `yaw`, held (driven by the test's `Input`), settled.
fn held(g: &mut Game, at: Vec3, yaw: f32) -> usize {
    let d = g.spawn_dog(at, yaw).expect("a dog");
    g.dogs.list[d].brain.held = true;
    secs(g, 1.0);
    d
}

fn at(g: &Game, d: usize) -> Vec3 {
    g.dog_state(d).expect("a dog").0
}

fn up(g: &Game, d: usize) -> f32 {
    (g.dog_state(d).expect("a dog").1 * Vec3::Y).y
}

/// A probe: prints what it does told `DOG_AHEAD`, `DOG_LEFT`, `DOG_TURN` for `DOG_SECS`.
#[test]
#[ignore]
fn dog_probe() {
    let env = |k: &str, d: f32| {
        std::env::var(k)
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(d)
    };
    let mut g = floor(0);
    g.dogs.no_assist = std::env::var_os("DOG_NO_ASSIST").is_some();
    let t = &mut g.dogs.tune;
    t.cycle = env("DOG_CYCLE", t.cycle);
    t.duty = env("DOG_DUTY", t.duty);
    t.lift = env("DOG_LIFT", t.lift);
    t.place = env("DOG_PLACE", t.place);
    t.level = env("DOG_LEVEL", t.level);
    t.cap = env("DOG_CAP", t.cap);
    t.hold = (env("DOG_HOLD_YAW", t.hold.0), env("DOG_HOLD_V", t.hold.1));
    t.assist = (env("DOG_K", t.assist.0), env("DOG_D", t.assist.1));
    t.stiff = env("DOG_STIFF", t.stiff);
    t.damp = env("DOG_DAMP", t.damp);
    t.torque = env("DOG_TORQUE", t.torque);
    t.steps = (
        env("DOG_STEPS", t.steps.0 as f32) as u32,
        env("DOG_STEPS_P", t.steps.1 as f32) as u32,
    );
    let d = held(&mut g, AT, 0.0);
    println!("settled: at {:?} up {:.3}", at(&g, d) - AT, up(&g, d));
    g.dogs.list[d].input = Input {
        ahead: env("DOG_AHEAD", 1.6),
        left: env("DOG_LEFT", 0.0),
        turn: env("DOG_TURN", 0.0),
        flame: env("DOG_FLAME", 0.0) > 0.5,
    };
    let shove = env("DOG_SHOVE", 0.0);
    if shove != 0.0 {
        let torso = g.dogs.list[d].torso;
        let mut b = g.world.body_mut(torso).unwrap();
        let _ = b.add_impulse(oxijolt::Vec3::new(shove, 0.0, 0.0));
        let _ = b.add_angular_impulse(oxijolt::Vec3::new(0.0, 0.0, -env("DOG_SPIN", 0.0)));
    }
    let n = (env("DOG_SECS", 8.0) * 2.0) as usize;
    for i in 0..n {
        secs(&mut g, 0.5);
        let (p, q, v, _) = g.dog_state(d).unwrap();
        let nose = q * Vec3::Z;
        let lx = q * Vec3::X;
        print!(
            "{} roll {:+.2} pitch {:+.2} ",
            if g.dogs.list[d].stepping() { "S" } else { "-" },
            lx.y,
            -nose.y
        );
        println!(
            "t={:.1} at ({:.2}, {:.2}, {:.2}) v ({:.2}, {:.2}) up {:.3} yaw {:.2} life {:?}",
            (i + 1) as f32 * 0.5,
            p.x - AT.x,
            p.y,
            p.z - AT.z,
            v.x,
            v.z,
            up(&g, d),
            nose.x.atan2(nose.z),
            g.dogs.list[d].life
        );
    }
    println!(
        "falls {} far {:.2} lit {} splashed {} spent {} fires {}",
        g.dogs.list[d].falls,
        g.dogs.far,
        g.dogs.lit,
        g.dogs.splashed,
        g.dogs.spent,
        g.fire.burning()
    );
}

/// It stands as built: its back level, its middle at its standing height.
#[test]
fn it_stands() {
    let mut g = floor(0);
    let d = held(&mut g, AT, 0.7);
    secs(&mut g, 3.0);
    let p = at(&g, d);
    println!(
        "dog: standing, its middle {:.3} m up, up {:.3}",
        p.y,
        up(&g, d)
    );
    assert!(up(&g, d) > 0.995, "level: {}", up(&g, d));
    assert!((p.y - (0.03 + dog::STAND)).abs() < 0.03, "height {}", p.y);
    assert!((p - AT).with_y(0.0).length() < 0.25, "it wandered: {p:?}");
    let before = at(&g, d);
    secs(&mut g, 3.0);
    assert!((at(&g, d) - before).length() < 0.01, "standing, it moved");
    assert_eq!(g.dogs.list[d].life, Life::Up);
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

fn thing(g: &mut Game, name: &str, at: Vec3) -> usize {
    g.spawn_loose(name, at, Quat::IDENTITY, &[], false)
        .expect("a thing")
}

fn burning(g: &Game, key: Key) -> bool {
    g.fire.get(key).is_some_and(|e| e.burning())
}

/// Told to trot, it covers the ground without falling: its pace measured over 10 s after 2 s.
#[test]
fn it_trots_a_measured_distance() {
    let mut g = floor(0);
    let d = held(&mut g, AT, 0.0);
    g.dogs.list[d].input.ahead = dog::TROT;
    secs(&mut g, 2.0);
    let a = at(&g, d);
    secs(&mut g, 10.0);
    let b = at(&g, d);
    let went = (b - a).with_y(0.0);
    let pace = went.length() / 10.0;
    println!(
        "dog: told {:.1} m/s it trotted {:.2} m in 10 s: {:.2} m/s ({:.1} mph), {:.2} m off its line, falls {}",
        dog::TROT,
        went.length(),
        pace,
        pace * 2.237,
        went.x.abs(),
        g.dogs.list[d].falls
    );
    assert_eq!(g.dogs.list[d].falls, 0, "it fell");
    assert!(went.z > 10.0, "it went {} m in 10 s", went.z);
    assert!(went.x.abs() < 2.0, "off its line by {}", went.x);
    // and it stops when told to
    g.dogs.list[d].input.ahead = 0.0;
    secs(&mut g, 3.0);
    let (_, _, v, _) = g.dog_state(d).unwrap();
    println!("dog: told to stop, 3 s on it goes {:.3} m/s", v.length());
    assert!(v.length() < 0.3, "still going at {}", v.length());
    assert!(up(&g, d) > 0.97);
}

/// Told to turn, it turns on the spot; told to turn while it trots, it goes round.
#[test]
fn it_turns() {
    let mut g = floor(0);
    let d = held(&mut g, AT, 0.0);
    g.dogs.list[d].input.turn = 1.2;
    let (mut turned, mut last) = (0.0f32, 0.0f32);
    for _ in 0..(5.0 / DT) as u64 {
        g.step();
        let nose = g.dog_state(d).unwrap().1 * Vec3::Z;
        let yaw = nose.x.atan2(nose.z);
        let mut dy = yaw - last;
        if dy > std::f32::consts::PI {
            dy -= std::f32::consts::TAU;
        } else if dy < -std::f32::consts::PI {
            dy += std::f32::consts::TAU;
        }
        turned += dy;
        last = yaw;
    }
    let off = (at(&g, d) - AT).with_y(0.0).length();
    println!(
        "dog: told 1.2 rad/s it turned {:.2} rad in 5 s ({:.2} rad/s), {:.2} m off its spot, falls {}",
        turned,
        turned / 5.0,
        off,
        g.dogs.list[d].falls
    );
    assert_eq!(g.dogs.list[d].falls, 0);
    assert!(turned > 3.0, "it turned {turned} rad");
    assert!(off < 1.0, "it wandered {off} m");
    // round a bend at a trot
    g.dogs.list[d].input = Input {
        ahead: 1.2,
        left: 0.0,
        turn: 0.8,
        flame: false,
    };
    secs(&mut g, 6.0);
    assert_eq!(g.dogs.list[d].falls, 0, "it fell in the bend");
    assert!(up(&g, d) > 0.9);
}

/// A shove on its side: a light one it rides out on its feet; a hard one floors it, and it gets up
/// again or, unable to, destroys itself (the owner's two ends for it).
#[test]
fn a_shove_it_rides_out_and_a_hard_one_floors_it() {
    let mut g = floor(0);
    let d = held(&mut g, AT, 0.0);
    let torso = g.dogs.list[d].torso;
    let shove = |g: &mut Game, ns: f32| {
        let mut b = g.world.body_mut(torso).unwrap();
        let _ = b.add_impulse(oxijolt::Vec3::new(ns, 0.0, 0.0));
    };
    shove(&mut g, 20.0);
    secs(&mut g, 4.0);
    println!(
        "dog: a 20 N·s shove on its side: falls {}, up {:.3}, {:.2} m from its spot",
        g.dogs.list[d].falls,
        up(&g, d),
        (at(&g, d) - AT).with_y(0.0).length()
    );
    assert_eq!(g.dogs.list[d].falls, 0, "a light shove floored it");
    assert!(up(&g, d) > 0.97);
    shove(&mut g, 120.0);
    let mut t = 0.0;
    let mut down_at = None;
    let mut up_at = None;
    while t < 40.0 {
        g.step();
        t += DT;
        let dog = &g.dogs.list[d];
        if down_at.is_none() && dog.falls > 0 {
            down_at = Some(t);
        }
        if down_at.is_some() && up_at.is_none() && dog.life == Life::Up && dog.rose > 0 {
            up_at = Some(t);
        }
        if dog.blown || (up_at.is_some_and(|u| t > u + 4.0)) {
            break;
        }
    }
    let dog = &g.dogs.list[d];
    println!(
        "dog: a 120 N·s shove on its side: down at {:?} s, up again at {:?} s, blown {} at {:.1} s",
        down_at, up_at, dog.blown, t
    );
    assert!(down_at.is_some(), "a hard shove did not floor it");
    assert!(
        dog.blown || (dog.life == Life::Up && up(&g, d) > 0.9),
        "neither up again nor destroyed: {:?}",
        dog.life
    );
}

/// Its flame: with nothing before it the burning fuel lands 5 to 9 m out and burns there; a crate
/// 5 m before it catches.
#[test]
fn its_flame_reaches_and_sets_a_crate_alight() {
    let mut g = floor(0);
    let d = held(&mut g, AT, 0.0);
    g.dogs.list[d].input.flame = true;
    secs(&mut g, 2.0);
    g.dogs.list[d].input.flame = false;
    secs(&mut g, 3.0);
    let far = g.dogs.far;
    println!(
        "dog: 2 s of flame: {} blobs, the furthest landed {:.2} m out, {} landed as burning fuel, {} fires burning",
        g.dogs.list[d].thrown,
        far,
        g.dogs.splashed,
        g.fire.burning()
    );
    assert!((5.0..=9.0).contains(&far), "its flame reached {far} m");
    assert!(g.fire.burning() > 0, "nothing burning where it landed");
    // a crate 5 m before another dog
    let at2 = AT + Vec3::new(40.0, 0.0, 0.0);
    let d2 = held(&mut g, at2, 0.0);
    let o = thing(&mut g, "crate", at2 + Vec3::new(0.0, 0.5, 5.0));
    secs(&mut g, 1.0);
    g.dogs.list[d2].input.flame = true;
    let mut t = 0.0;
    while t < 6.0 && !burning(&g, Key::Obj(o)) {
        g.step();
        t += DT;
    }
    println!("dog: a crate 5 m before it alight after {t:.2} s of flame");
    assert!(burning(&g, Key::Obj(o)), "the crate did not catch");
    assert_eq!(g.dogs.list[d2].falls + g.dogs.list[d].falls, 0);
}

/// Left to itself it burns a zombie it sees and leaves a player alone; shot by that player, it
/// goes after them and sets them alight.
#[test]
fn it_burns_a_zombie_and_only_a_player_who_provokes_it() {
    let mut g = floor(1);
    let id = g.players[0].id;
    let d = g.spawn_dog(AT, 0.0).expect("a dog");
    stand_at(&mut g, 0, AT + Vec3::new(-7.0, 0.05, 2.0));
    g.spawn_zombie_of(0, AT + Vec3::new(0.0, 0.05, 12.0), std::f32::consts::PI)
        .expect("a zombie");
    let z = g.zombies.len() - 1;
    let first = g.zombies[z].body.parts[0];
    let mut t = 0.0;
    let mut hunted_player = false;
    while t < 30.0 && !burning(&g, Key::Flesh(first)) {
        g.step();
        t += DT;
        hunted_player |= matches!(g.dogs.list[d].brain.job, Job::Hunt(Prey::Player(_)));
    }
    println!(
        "dog: a zombie 12 m before it alight after {t:.1} s; the player 7 m beside it burning: {}",
        burning(&g, Key::Player(id))
    );
    assert!(burning(&g, Key::Flesh(first)), "the zombie did not catch");
    assert!(!hunted_player, "it went after a player who did nothing");
    assert!(!burning(&g, Key::Player(id)));
    // the zombie gone, the player shoots it (a pistol round in its body)
    g.zombies[z].gibbed = true;
    let beside = at(&g, d) + Vec3::new(-9.0, 0.0, 0.0) - Vec3::Y * (dog::STAND - 0.05);
    stand_at(&mut g, 0, beside);
    let torso = g.dogs.list[d].torso;
    let p = g.body_at(torso);
    assert!(g.dog_struck(torso, p, guns::PISTOL.counts, id));
    let mut t = 0.0;
    while t < 30.0 && !burning(&g, Key::Player(id)) {
        g.step();
        t += DT;
    }
    println!(
        "dog: shot by the player 9 m off, it set them alight {t:.1} s after (job {:?})",
        g.dogs.list[d].brain.job
    );
    assert!(burning(&g, Key::Player(id)), "it did not flame its shooter");
}

/// Whoever the robots are after, the dog is after too (D-207's second addition; the owner,
/// 2026-11-28: "robot dog should be engaged when robots are after you", which turns round his
/// "not already out to kill you" of the day before): a player targeted for termination, and one
/// only wanted, each 9 m from a dog, is gone after and set alight; one the robots do not want is
/// left alone.
#[test]
fn the_dog_joins_when_the_robots_are_after_a_player() {
    for how in ["nothing", "termination", "wanted"] {
        let mut g = floor(1);
        let id = g.players[0].id;
        let d = g.spawn_dog(AT, 0.0).expect("a dog");
        stand_at(&mut g, 0, AT + Vec3::new(-9.0, 0.05, 2.0));
        let tick = g.tick;
        match how {
            "termination" => {
                g.base.doomed.insert(id);
            }
            "wanted" => {
                g.base.wanted.insert(
                    id,
                    crate::base::Wanted {
                        since: tick,
                        seen: tick,
                        at: AT,
                    },
                );
            }
            _ => {}
        }
        let (mut t, mut hunted) = (0.0, false);
        while t < 20.0 && !burning(&g, Key::Player(id)) {
            g.step();
            t += DT;
            hunted |= matches!(g.dogs.list[d].brain.job, Job::Hunt(Prey::Player(_)));
        }
        println!(
            "dog: a player 9 m from it, the robots' {how}: gone after {hunted}, alight {} ({t:.1} s)",
            burning(&g, Key::Player(id))
        );
        if how == "nothing" {
            assert!(
                !hunted && !burning(&g, Key::Player(id)),
                "it went for someone nobody wants"
            );
            assert_eq!(g.dogs.list[d].thrown, 0);
        } else {
            assert!(hunted, "{how}: the dog did not join");
            assert!(burning(&g, Key::Player(id)), "{how}: not flamed");
        }
    }
}

/// The town with its base and its dog, one player joined at `start`, the horde away, a step
/// taken; the dog does not rest.
fn town_with_dog() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.base.on = true;
    g.dogs.on = true;
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    g.step();
    g.dogs.rest = false;
    g
}

/// A player inside the base's fence has provoked the robots (wanted) and the dog, which comes
/// in by the gate and flames them (the robots' minds taken out, so none catches them first).
#[test]
fn an_intruder_in_the_base_is_flamed() {
    let mut g = town_with_dog();
    let id = g.players[0].id;
    for t in g.troopers.list.iter_mut() {
        t.brain = None;
    }
    // outside the fence first: nothing
    stand_at(&mut g, 0, Vec3::new(100.0, 0.05, 126.0));
    secs(&mut g, 3.0);
    assert!(g.base.wanted.is_empty(), "wanted outside the fence");
    assert!(g.dogs.list[0].brain.angry.is_empty());
    stand_at(&mut g, 0, Vec3::new(118.0, 0.05, 150.0));
    secs(&mut g, 0.5);
    assert!(g.base.wanted.contains_key(&id), "inside, not wanted");
    assert!(g.base.log.iter().any(|l| l.2.contains("entered the base")));
    let mut t = 0.0;
    while t < 120.0 && !burning(&g, Key::Player(id)) {
        g.step();
        t += DT;
    }
    let p = at(&g, 0);
    println!(
        "dog: an intruder 12 m inside the fence: wanted at once, alight {t:.1} s after (the dog at ({:.1}, {:.1}), job {:?}, falls {})",
        p.x, p.z, g.dogs.list[0].brain.job, g.dogs.list[0].falls
    );
    assert!(burning(&g, Key::Player(id)), "the intruder was not flamed");
}

/// The shooting range is not the base (D-207's second addition; the owner, 2026-11-28: "using
/// shooting range should not be trespassing on robot base"): a player in the range's yard is not
/// wanted and the dog is not after them.
#[test]
fn the_shooting_range_is_not_trespass() {
    let mut g = town_with_dog();
    let id = g.players[0].id;
    let r = crate::city::base::RANGE_YARD;
    let spot = Vec3::new((r[0] + r[2]) / 2.0, 0.05, (r[1] + r[3]) / 2.0);
    let base = g.city.base.clone().expect("a base");
    assert!(base.inside(spot), "not in the range's yard");
    stand_at(&mut g, 0, spot);
    secs(&mut g, 8.0);
    println!(
        "dog: a player in the range's yard 8 s: wanted {}, the dog's provocations {}, its job {:?}",
        g.base.wanted.contains_key(&id),
        g.dogs.list[0].brain.angry.len(),
        g.dogs.list[0].brain.job
    );
    assert!(g.base.wanted.is_empty(), "the range is trespass");
    assert!(g.dogs.list[0].brain.angry.is_empty());
    assert!(!g.base.log.iter().any(|l| l.2.contains("entered the base")));
}

/// With nobody within 60 m it sleeps where it stands, every body of it asleep in Jolt; a player
/// coming near wakes it and it walks on; asleep again, a provocation wakes it.
#[test]
fn it_sleeps_with_nobody_near_and_wakes() {
    let mut g = town_with_dog();
    g.dogs.rest = true;
    let id = g.players[0].id;
    let asleep = |g: &Game| {
        g.dogs.list[0]
            .bodies()
            .iter()
            .all(|&b| g.world.body(b).is_ok_and(|b| !b.is_active()))
    };
    // far away: 200 m south of its round
    stand_at(&mut g, 0, Vec3::new(100.0, 0.05, -70.0));
    let mut t = 0.0;
    while t < 20.0 && !(g.dogs.list[0].brain.resting && asleep(&g)) {
        g.step();
        t += DT;
    }
    let fell_asleep = t;
    assert!(g.dogs.list[0].brain.resting && asleep(&g), "it never slept");
    let p0 = at(&g, 0);
    secs(&mut g, 10.0);
    assert!(asleep(&g), "it woke by itself");
    assert!((at(&g, 0) - p0).length() < 0.005, "asleep, it moved");
    // someone comes within 60 m: awake, and on its round again
    stand_at(
        &mut g,
        0,
        p0 + Vec3::new(0.0, 0.0, -40.0) - Vec3::Y * (dog::STAND - 0.05),
    );
    secs(&mut g, 8.0);
    let walked = (at(&g, 0) - p0).with_y(0.0).length();
    assert!(!g.dogs.list[0].brain.resting && !asleep(&g), "it slept on");
    assert!(walked > 2.0, "awake, it went {walked} m in 8 s");
    // far again, asleep again; a provocation wakes it
    stand_at(&mut g, 0, Vec3::new(100.0, 0.05, -70.0));
    let mut t = 0.0;
    while t < 20.0 && !(g.dogs.list[0].brain.resting && asleep(&g)) {
        g.step();
        t += DT;
    }
    assert!(asleep(&g), "it did not sleep again");
    let here = at(&g, 0);
    g.dog_provoked(id, here, Some(0));
    g.step();
    println!(
        "dog: nobody within 60 m, asleep {fell_asleep:.1} s on, still for 10 s; a player 40 m off, awake and {walked:.1} m on in 8 s; asleep again, a provocation woke it: {}",
        !g.dogs.list[0].brain.resting
    );
    assert!(
        !g.dogs.list[0].brain.resting && !asleep(&g),
        "a provocation did not wake it"
    );
    assert_eq!(g.dogs.list[0].falls, 0);
}

/// The cost of the town's dog asleep and awake: the step's wall clock and the dogs' own code, the
/// town with no dog, with its dog asleep (the player 200 m off), and awake on its round.
#[test]
#[ignore]
fn dog_sleep_cost_measured() {
    let run = |dog: bool, rest: bool| {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        g.base.on = true;
        g.dogs.on = dog;
        let (tx, rx) = mpsc::channel();
        drop(rx);
        g.join(tx);
        crate::tests::smart::clear(&mut g);
        g.step();
        g.dogs.rest = rest;
        stand_at(&mut g, 0, Vec3::new(100.0, 0.05, -70.0));
        secs(&mut g, 15.0);
        g.dogs.cost = (0.0, 0);
        let from = Instant::now();
        let ticks = 1800;
        steps(&mut g, ticks);
        let ms = from.elapsed().as_secs_f64() * 1000.0 / ticks as f64;
        let own = g.dogs.cost.0 / g.dogs.cost.1.max(1) as f64;
        let active = g.dogs.list.first().map_or(0, |d| {
            d.bodies()
                .iter()
                .filter(|&&b| g.world.body(b).is_ok_and(|b| b.is_active()))
                .count()
        });
        (ms, own, active)
    };
    let mut rows = Vec::new();
    for _ in 0..3 {
        rows.push((run(false, true), run(true, true), run(true, false)));
    }
    for (none, asleep, awake) in rows {
        println!(
            "DOG sleep cost: the town's step {:.3} ms with no dog; {:.3} ms with it asleep ({} of its bodies active, its own code {:.1} µs a tick); {:.3} ms with it awake on its round ({} active, {:.1} µs)",
            none.0, asleep.0, asleep.2, asleep.1, awake.0, awake.2, awake.1
        );
    }
}

/// A round into the dog is an attack on a robot: its shooter is wanted and the robots near go
/// after them (D-189's chase); wrecking it is termination.
#[test]
fn attacking_the_dog_raises_the_robots() {
    let mut g = town_with_dog();
    let id = g.players[0].id;
    stand_at(&mut g, 0, Vec3::new(104.0, 0.05, 126.0));
    secs(&mut g, 1.0);
    assert!(g.base.wanted.is_empty());
    let torso = g.dogs.list[0].torso;
    let p = g.body_at(torso);
    g.round_hits(&[(torso, p, Vec3::X)], id, guns::Kind::Pistol);
    g.step();
    let chasing = g
        .troopers
        .list
        .iter()
        .filter(|t| {
            t.brain
                .as_deref()
                .is_some_and(|b| b.task == (crate::base::Task::Chase { who: id }))
        })
        .count();
    println!(
        "dog: a pistol round in it: its shooter wanted {}, robots after them {}, the dog's job {:?}",
        g.base.wanted.contains_key(&id),
        chasing,
        g.dogs.list[0].brain.job
    );
    assert!(g.base.wanted.contains_key(&id), "its shooter is not wanted");
    assert!(chasing > 0, "no robot went after its shooter");
    assert!(!g.base.doomed.contains(&id));
    // its tank shot through: a robot killed
    let tank = g.dogs.list[0].tank;
    let p = g.body_at(tank);
    stand_at(&mut g, 0, Vec3::new(60.0, 0.05, 100.0));
    g.round_hits(&[(tank, p, Vec3::X)], id, guns::Kind::Rifle);
    assert!(g.dogs.list[0].blown);
    assert!(
        g.base.doomed.contains(&id),
        "wrecking it is not termination"
    );
}

/// A pistol round in its tank does nothing; a rifle round blows it up: the blast's kick on crates
/// at 2, 4, 6 and 9 m, a player 3 m off dead and one 12 m off alive, its fuel burning about.
#[test]
fn one_rifle_round_in_its_tank_blows_it_up() {
    let mut g = floor(3);
    let d = held(&mut g, AT, 0.0);
    let (near, far, shooter) = (g.players[0].id, g.players[1].id, g.players[2].id);
    stand_at(&mut g, 0, AT + Vec3::new(3.0, 0.05, 0.0));
    stand_at(&mut g, 1, AT + Vec3::new(0.0, 0.05, -12.0));
    stand_at(&mut g, 2, AT + Vec3::new(-40.0, 0.05, 0.0));
    let gaps = [2.0f32, 4.0, 6.0, 9.0];
    let crates: Vec<usize> = gaps
        .iter()
        .map(|&x| thing(&mut g, "crate", AT + Vec3::new(-x, 0.5, 1.5)))
        .collect();
    secs(&mut g, 1.5);
    let tank = g.dogs.list[d].tank;
    let p = g.body_at(tank);
    g.round_hits(&[(tank, p, Vec3::X)], shooter, guns::Kind::Pistol);
    secs(&mut g, 0.5);
    assert!(!g.dogs.list[d].blown, "a pistol round blew its tank");
    let before = g.fire.burning();
    g.round_hits(&[(tank, p, Vec3::X)], shooter, guns::Kind::Rifle);
    assert!(g.dogs.list[d].blown, "a rifle round did not");
    assert!(g.dogs.list[d].dead());
    g.step();
    let kicks: Vec<f32> = crates
        .iter()
        .map(|&o| {
            let b = g.objs[o].body.unwrap();
            let body = g.world.body(b).unwrap();
            Vec3::from(body.linear_velocity()).length() * body.mass().unwrap_or(0.0)
        })
        .collect();
    let speeds: Vec<f32> = crates
        .iter()
        .map(|&o| {
            let b = g.objs[o].body.unwrap();
            Vec3::from(g.world.body(b).unwrap().linear_velocity()).length()
        })
        .collect();
    secs(&mut g, 4.0);
    let dead = |g: &Game, id: u32| {
        g.players
            .iter()
            .find(|p| p.id == id)
            .is_none_or(|p| matches!(p.mode, Mode::Dead { .. }))
    };
    let fires = g.fire.burning();
    println!(
        "dog: its tank blown by one rifle round: blast reach {} m; crates at {:?} m kicked to {:?} m/s ({:?} N·s); the player 3 m off dead: {}, the one 12 m off dead: {}; fires burning {} (before {}), its furthest burning fuel {:.1} m out",
        dog::BLAST,
        gaps,
        speeds
            .iter()
            .map(|v| (v * 10.0).round() / 10.0)
            .collect::<Vec<_>>(),
        kicks.iter().map(|v| v.round()).collect::<Vec<_>>(),
        dead(&g, near),
        dead(&g, far),
        fires,
        before,
        g.dogs.far
    );
    assert!(dead(&g, near), "the player 3 m off lived");
    assert!(!dead(&g, far), "the player 12 m off died");
    assert!(
        speeds[0] > 5.0 && speeds[1] > 1.0,
        "a weak blast: {speeds:?}"
    );
    assert!(speeds[3] < 0.01, "past its reach: {speeds:?}");
    assert!(fires > before, "nothing burning after it");
}

/// A rifle round in a leg takes it off and it goes on three; two legs off, it cannot move, and
/// destroys itself `SELF_DESTRUCT` s on.
#[test]
fn legs_shot_off_it_limps_then_destroys_itself() {
    let mut g = floor(1);
    let id = g.players[0].id;
    stand_at(&mut g, 0, AT + Vec3::new(-60.0, 0.05, 0.0));
    let d = held(&mut g, AT, 0.0);
    let shin = g.dogs.list[d].legs[1].parts[2];
    let p = g.body_at(shin);
    g.round_hits(&[(shin, p, Vec3::X)], id, guns::Kind::Rifle);
    assert_eq!(g.dogs.list[d].legs_on(), 3, "the leg stayed on");
    g.dogs.list[d].input.ahead = dog::TROT;
    let a = at(&g, d);
    secs(&mut g, 8.0);
    let went = (at(&g, d) - a).with_y(0.0).length();
    println!(
        "dog: a rifle round in its front right shin: on three legs it went {:.2} m in 8 s told to trot, falls {}, life {:?}",
        went, g.dogs.list[d].falls, g.dogs.list[d].life
    );
    let thigh = g.dogs.list[d].legs[2].parts[1];
    let p = g.body_at(thigh);
    g.round_hits(&[(thigh, p, Vec3::X)], id, guns::Kind::Rifle);
    assert_eq!(g.dogs.list[d].legs_on(), 2);
    let from = g.tick;
    let mut t = 0.0;
    while t < dog::SELF_DESTRUCT + 12.0 && !g.dogs.list[d].blown {
        g.step();
        t += DT;
    }
    let since = g.dogs.list[d].helpless.map(|s| (g.tick - s) as f32 * DT);
    println!(
        "dog: two legs off, it destroyed itself {:.1} s after the second came off (unable to move {:?} s; ticks {})",
        t,
        since,
        g.tick - from
    );
    assert!(g.dogs.list[d].blown, "it never destroyed itself");
    assert!(
        t >= dog::SELF_DESTRUCT - 9.0 && t <= dog::SELF_DESTRUCT + 2.0,
        "after {t} s"
    );
}

/// On by default since the owner's word of 2026-11-28 (the setting's default 1), and still no
/// part of a test's world that does not ask: a town with its base made has no dog and no body
/// of one; with `dogs.on` it has one, outside the fence.
#[test]
fn on_by_default_and_on_its_round_outside_the_fence() {
    let spec = crate::settings::SPECS
        .iter()
        .find(|s| s.key == "firedog")
        .expect("the setting");
    assert_eq!(spec.default, 1.0, "off by default");
    let mut g = crate::tests::base::town(1);
    steps(&mut g, 5);
    assert!(g.dogs.list.is_empty() && g.dogs.blobs.is_empty());
    let bodies = g.objs.len();
    let mut on = Game::new(1987, &repo_root()).expect("a game");
    on.base.on = true;
    on.dogs.on = true;
    let (tx, rx) = mpsc::channel();
    drop(rx);
    on.join(tx);
    crate::tests::smart::clear(&mut on);
    on.step();
    steps(&mut on, 4);
    assert_eq!(on.dogs.list.len(), 1);
    assert_eq!(
        on.objs.len(),
        bodies + 14,
        "its fourteen bodies, last of all"
    );
    let p = at(&on, 0);
    let [x0, z0, x1, z1] = crate::city::base::YARD;
    let inside = p.x > x0 && p.x < x1 && p.z > z0 && p.z < z1;
    println!(
        "dog: the setting on by default; asked for, one dog at ({:.1}, {:.1}), outside the yard: {}",
        p.x, p.z, !inside
    );
    assert!(!inside);
}

/// Its round in the town: how clear each corner is, and five minutes of it walked (`ROUND_SECS`),
/// a player standing by so it does not rest.
#[test]
#[ignore]
fn dog_round_measured() {
    let secs_for: f32 = std::env::var("ROUND_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(300.0);
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.base.on = true;
    g.dogs.on = true;
    let (tx, rx) = mpsc::channel();
    drop(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    g.step();
    g.dogs.rest = false;
    let round = g.dogs.list[0].brain.round.clone();
    for (i, c) in round.iter().enumerate() {
        println!(
            "corner {i}: ({:.1}, {:.1}) floor {:.2} in solid {}",
            c.x,
            c.z,
            g.floor_at(c.x, c.z, 3.0),
            g.in_solid(Vec3::new(c.x, g.floor_at(c.x, c.z, 3.0) + 0.4, c.z))
        );
    }
    let mut walked = 0.0;
    let mut last = at(&g, 0);
    let mut t = 0.0;
    let mut next = g.dogs.list[0].brain.next;
    let from = Instant::now();
    while t < secs_for && !g.dogs.list[0].dead() {
        g.step();
        t += DT;
        let p = at(&g, 0);
        walked += (p - last).with_y(0.0).length();
        last = p;
        if g.dogs.list[0].brain.next != next {
            next = g.dogs.list[0].brain.next;
            println!(
                "t={t:.1}: at corner, next {next}, walked {walked:.1} m, falls {}",
                g.dogs.list[0].falls
            );
        }
        if (t / DT) as u64 % 1200 == 0 {
            println!(
                "t={t:.1}: at ({:.1}, {:.1}, {:.2}) walked {walked:.1} m falls {} rose {} job {:?} life {:?}",
                p.x,
                p.z,
                p.y,
                g.dogs.list[0].falls,
                g.dogs.list[0].rose,
                g.dogs.list[0].brain.job,
                g.dogs.list[0].life
            );
        }
    }
    let dog = &g.dogs.list[0];
    println!(
        "DOG round: {t:.0} s, walked {walked:.1} m ({:.2} m/s, {:.1} mph), falls {}, got up {}, blown {}, at corner {}; wall clock {:.0} s",
        walked / t,
        walked / t * 2.237,
        dog.falls,
        dog.rose,
        dog.blown,
        dog.brain.next,
        from.elapsed().as_secs_f32()
    );
}

/// The cost: the step on the far floor with no dog, one and four trotting, and four flaming.
#[test]
#[ignore]
fn dog_cost_measured() {
    let run = |n: usize, flame: bool| {
        let mut g = floor(0);
        if let Some(s) = std::env::var("DOG_STEPS").ok().and_then(|s| s.parse().ok()) {
            g.dogs.tune.steps = (s, s / 5);
        }
        let ds: Vec<usize> = (0..n)
            .map(|i| held(&mut g, AT + Vec3::new(4.0 * i as f32, 0.0, 0.0), 0.0))
            .collect();
        for &d in &ds {
            g.dogs.list[d].input = Input {
                ahead: 1.2,
                left: 0.0,
                turn: 0.4,
                flame,
            };
        }
        secs(&mut g, 2.0);
        g.dogs.cost = (0.0, 0);
        let from = Instant::now();
        let ticks = 1200;
        steps(&mut g, ticks);
        let ms = from.elapsed().as_secs_f64() * 1000.0 / ticks as f64;
        let own = g.dogs.cost.0 / g.dogs.cost.1.max(1) as f64;
        let falls: u32 = ds.iter().map(|&d| g.dogs.list[d].falls).sum();
        (ms, own, falls, g.fire.burning())
    };
    let none = run(0, false);
    let one = run(1, false);
    let four = run(4, false);
    let flaming = run(4, true);
    println!(
        "DOG cost: the step {:.3} ms with none; {:.3} ms with one trotting (its own code {:.0} µs a tick); {:.3} ms with four ({:.0} µs); {:.3} ms with four trotting and flaming ({:.0} µs, {} fires burning); falls {} {} {}",
        none.0,
        one.0,
        one.1,
        four.0,
        four.1,
        flaming.0,
        flaming.1,
        flaming.3,
        one.2,
        four.2,
        flaming.2
    );
}

/// The hinges' signs: a dog dropped from 3 m with one leg's hinges aimed off their rest, its
/// foot where `leg_angles`' geometry says, in the torso's frame.
#[test]
fn its_hinges_turn_the_way_its_geometry_says() {
    let mut g = floor(0);
    for (n, (leg, foot)) in [
        (0usize, Vec3::new(0.30, -0.40, 0.37)),
        (1, Vec3::new(-0.12, -0.36, 0.20)),
        (2, Vec3::new(0.22, -0.30, -0.40)),
        (3, Vec3::new(-0.30, -0.42, -0.20)),
    ]
    .into_iter()
    .enumerate()
    {
        let d = g
            .spawn_dog(AT + Vec3::new(3.0 * n as f32, 3.0, 0.0), 0.4)
            .expect("a dog");
        g.dogs.list[d].brain.held = true;
        g.dogs.list[d].life = Life::Down(u64::MAX / 2);
        let q = dog::leg_angles(leg, foot);
        let rest = dog::REST;
        for _ in 0..24 {
            let l = g.dogs.list[d].legs[leg].clone();
            dog::aim_leg(&mut g.world, &l, [q[0], q[1] - rest.0, q[2] - rest.1]);
            g.world.step(DT).unwrap();
        }
        let (p, r, _, _) = g.dog_state(d).unwrap();
        let shin = g.dogs.list[d].legs[leg].parts[2];
        let (sp, sr) = pose(&g.world, shin).unwrap();
        let got = r.inverse() * (sp + sr * Vec3::NEG_Y * (dog::SHIN_LEN / 2.0) - p);
        println!(
            "dog: leg {leg} aimed at {foot:?}: its foot at {got:?} ({:.3} m off)",
            (got - foot).length()
        );
        assert!(
            (got - foot).length() < 0.04,
            "leg {leg}: {got:?} for {foot:?}"
        );
    }
}
