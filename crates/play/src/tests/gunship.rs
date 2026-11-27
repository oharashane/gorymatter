//! The robots' attack helicopter (D-205): made on its pad asleep, up after whoever is targeted,
//! its guns, brought down, taken, home again; measured.

use super::*;
use crate::guns::{Gun, Kind};
use crate::gunship::Job;

/// The town with the base and the attack helicopter made, `n` players joined, the horde and the
/// spiders away, the first step taken; its slot.
pub(super) fn ship_town(n: usize) -> (Game, usize) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.base.on = true;
    g.gunship.on = true;
    for _ in 0..n {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
    }
    crate::tests::smart::clear(&mut g);
    g.smart_tune.telepathy = true;
    g.step();
    let slot = g.gunship.ship.as_ref().expect("the attack helicopter").slot;
    (g, slot)
}

/// Player `k` standing at `at` (on what is under it there).
pub(super) fn put(g: &mut Game, k: usize, at: Vec3) {
    let cid = g.players[k].character.expect("standing");
    let y = g.floor_at(at.x, at.z, at.y + 2.5);
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(RVec3::new(at.x, y + 0.05, at.z))
        .unwrap();
    g.players[k].vel = Vec3::ZERO;
}

/// Its chassis's place, velocity and turn.
pub(super) fn state(g: &Game, slot: usize) -> (Vec3, Vec3, Quat) {
    let b = g.world.body(g.vehs[slot].built.chassis).unwrap();
    (
        Vec3::from(b.position()),
        Vec3::from(b.linear_velocity()),
        Quat::from(b.rotation()),
    )
}

fn feet(g: &Game, k: usize) -> Option<Vec3> {
    g.base_player_at(k)
}

fn dead(g: &Game, k: usize) -> bool {
    matches!(g.players[k].mode, Mode::Dead { .. })
}

fn job(g: &Game) -> Option<Job> {
    g.gunship.ship.as_ref().map(|s| s.job)
}

/// Made at the end of the first step on its pad in the base, its robots in it, and asleep there
/// (D-168) until it is used.
#[test]
fn it_waits_on_its_pad_asleep_its_robots_aboard() {
    let (mut g, slot) = ship_town(1);
    let pad = g.city.base.as_ref().unwrap().pad.0;
    for _ in 0..(8.0 / DT) as usize {
        g.step();
    }
    let (p, v, r) = state(&g, slot);
    let s = g.gunship.ship.as_ref().unwrap();
    println!(
        "GUNSHIP on its pad: {:.2} m from its middle, {:.3} m/s, up {:.3}, {} robot parts drawn, asleep {}",
        p.with_y(0.0).distance(pad.with_y(0.0)),
        v.length(),
        (r * Vec3::Y).y,
        s.shown.len(),
        !g.world
            .body(g.vehs[slot].built.chassis)
            .unwrap()
            .is_active()
    );
    assert!(matches!(s.job, Job::Parked { .. }));
    assert!(p.with_y(0.0).distance(pad.with_y(0.0)) < 0.5);
    assert_eq!(s.shown.len(), 2 * h::PART_COUNT, "its two robots drawn");
    assert!(
        !g.world
            .body(g.vehs[slot].built.chassis)
            .unwrap()
            .is_active(),
        "asleep on its pad"
    );
    assert!(!g.vehs[slot].ign.running());
}

/// Nobody targeted, it stays down; off by default, the world makes none.
#[test]
fn off_by_default_and_down_with_nobody_to_hunt() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    g.base.on = true;
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.step();
    assert!(g.gunship.ship.is_none());
    assert!(!g.vehs.iter().any(|v| v.model == crate::gunship::MODEL));
    let (mut g, _) = ship_town(1);
    for _ in 0..(20.0 / DT) as usize {
        g.step();
    }
    assert!(matches!(job(&g), Some(Job::Parked { .. })));
    assert_eq!(g.gunship.sorties, 0);
}

/// Where the hunts' player stands: a street in the town about 300 m from the pad.
fn street(g: &Game) -> Vec3 {
    let s = Vec3::from(g.city.spawn);
    Vec3::new(s.x, 0.0, s.z)
}

/// Targeted for termination, a player in the open in town: it lifts off, comes to them and its guns
/// kill them; how long each took.
#[test]
fn up_after_whoever_is_targeted_and_its_guns_kill_them() {
    let (mut g, slot) = ship_town(1);
    let at = street(&g);
    put(&mut g, 0, at);
    let pad = g.city.base.as_ref().unwrap().pad.0;
    let id = g.players[0].id;
    g.doom(id, "a test");
    let (mut up, mut near, mut first, mut died) = (None, None, None, None);
    let mut most_up = 0.0f32;
    for i in 0..(150.0 / DT) as usize {
        if let Some(p) = feet(&g, 0)
            && !dead(&g, 0)
        {
            put(&mut g, 0, p.with_y(at.y));
        }
        g.step();
        let t = i as f32 * DT;
        let (p, _, _) = state(&g, slot);
        most_up = most_up.max(p.y);
        if up.is_none() && p.y > pad.y + 3.0 {
            up = Some(t);
        }
        if near.is_none() && p.with_y(0.0).distance(at.with_y(0.0)) < crate::gunship::STANDOFF * 1.3
        {
            near = Some(t);
        }
        if first.is_none() && g.gunship.fired > 0 {
            first = Some(t);
        }
        if died.is_none() && dead(&g, 0) {
            died = Some(t);
            break;
        }
    }
    println!(
        "GUNSHIP hunt: {:.0} m from the pad; up at {up:?} s, within {:.0} m at {near:?} s, first round at {first:?} s, dead at {died:?} s; {} rounds, {} on the player; highest {most_up:.1} m",
        pad.with_y(0.0).distance(at.with_y(0.0)),
        crate::gunship::STANDOFF * 1.3,
        g.gunship.fired,
        g.gunship.on_players
    );
    assert!(up.is_some(), "it lifted off");
    assert!(near.is_some_and(|t| t < 90.0), "it came to them");
    assert!(died.is_some(), "its guns killed them");
}

/// The keys from its pilot only: a test that puts it in the air and watches the assist hold it.
#[test]
#[ignore]
fn gunship_probe() {
    let far = std::env::var_os("PROBE_FLOOR").is_some();
    let (mut g, slot) = if far { floor_town(1) } else { ship_town(1) };
    let at = if far { open_spot(&g) } else { street(&g) };
    put(&mut g, 0, at);
    let id = g.players[0].id;
    g.doom(id, "a probe");
    let secs: f32 = std::env::var("PROBE_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(200.0);
    for i in 0..(secs / DT) as usize {
        if let Some(p) = feet(&g, 0)
            && !dead(&g, 0)
        {
            put(&mut g, 0, p.with_y(at.y));
        }
        g.step();
        if i % 60 == 0 {
            let (p, v, r) = state(&g, slot);
            let o = g.vehs[slot].built.heli.as_ref().unwrap().out;
            let s = g.gunship.ship.as_ref().unwrap();
            let fwd = r * Vec3::Z;
            println!(
                "PROBE t {:5.1} {:?} p ({:7.1},{:5.1},{:7.1}) v {:5.1} vy {:5.1} yaw {:6.1} up {:.2} rpm {:4.0} kW {:5.0} keys f {:.2} s {:.2} stick {:.2?} clear {:?} to target {:5.1} fired {} hits {} dead {}",
                i as f32 * DT,
                s.job,
                p.x,
                p.y,
                p.z,
                v.with_y(0.0).length(),
                v.y,
                fwd.x.atan2(fwd.z).to_degrees(),
                (r * Vec3::Y).y,
                o.omega * 60.0 / std::f32::consts::TAU,
                o.power / 1000.0,
                s.keys.f,
                s.keys.s,
                s.keys.stick,
                o.clearance.map(|c| (c * 10.0).round() / 10.0),
                feet(&g, 0).map_or(-1.0, |f| f.with_y(0.0).distance(p.with_y(0.0))),
                g.gunship.fired,
                g.gunship.on_players,
                dead(&g, 0)
            );
        }
    }
    let _ = Gun::full(Kind::Rifle);
}

/// Steps `secs`, watching each tick.
fn run(g: &mut Game, secs: f32, mut each: impl FnMut(&mut Game, f32)) {
    for i in 0..(secs / DT).round() as usize {
        g.step();
        each(g, i as f32 * DT);
    }
}

/// Its numbers in flight, flown by its own pilot through the assist (`test_goal`): the hover's hold
/// 30 m over its pad, its climb asked and at its best, its top speed level, and what a step costs
/// parked and flying.
#[test]
#[ignore]
fn gunship_specs() {
    // ---- what a step costs without it (the same town, its base made)
    let mut plain = Game::new(1987, &repo_root()).expect("a game");
    plain.base.on = true;
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    plain.join(tx);
    crate::tests::smart::clear(&mut plain);
    plain.step();
    run(&mut plain, 2.0, |_, _| {});
    let t0 = Instant::now();
    run(&mut plain, 10.0, |_, _| {});
    let without = t0.elapsed().as_secs_f64() * 1000.0 / (10.0 / DT as f64);
    drop(plain);
    let (mut g, slot) = ship_town(1);
    run(&mut g, 2.0, |_, _| {});
    // (the player out of the way, where players start)
    let pad = g.city.base.as_ref().unwrap().pad.0;
    let floor = g.floor_at(pad.x, pad.z, 3.0);
    // ---- what a step costs parked
    let t0 = Instant::now();
    run(&mut g, 10.0, |_, _| {});
    let parked = t0.elapsed().as_secs_f64() * 1000.0 / (10.0 / DT as f64);
    // ---- up, and held 30 m over the pad
    let hold = pad.with_y(floor + 30.0);
    g.gunship.test_goal = Some((hold, Some(pad + Vec3::new(0.0, 0.0, -50.0))));
    let mut lifted = None;
    let mut spun = None;
    run(&mut g, 40.0, |g, t| {
        let o = g.vehs[slot].built.heli.as_ref().unwrap().out;
        if spun.is_none() && o.omega >= 0.95 * 400.0 * std::f32::consts::TAU / 60.0 {
            spun = Some(t);
        }
        if lifted.is_none() && state(g, slot).0.y > floor + 3.0 {
            lifted = Some(t);
        }
    });
    let t0 = Instant::now();
    let (mut most_off, mut most_dy, mut kw) = (0.0f32, 0.0f32, 0.0f32);
    run(&mut g, 20.0, |g, _| {
        let (p, _, _) = state(g, slot);
        most_off = most_off.max(p.with_y(0.0).distance(hold.with_y(0.0)));
        most_dy = most_dy.max((p.y - hold.y).abs());
        kw = kw.max(g.vehs[slot].built.heli.as_ref().unwrap().out.power / 1000.0);
    });
    let hovering = t0.elapsed().as_secs_f64() * 1000.0 / (20.0 / DT as f64);
    // ---- climbs: as its pilot asks (8 m/s), then its best (asked 25 m/s)
    let climb = |g: &mut Game, ask: Option<f32>| {
        if let Some(a) = ask {
            g.gunship.measuring = true;
            let h = g.vehs[slot].built.heli.as_mut().unwrap();
            h.pilot.ask_climb = Some(a);
            h.pilot.ask_tilt = Some(crate::gunship::TILT_MOST);
        }
        let (p, _, _) = state(g, slot);
        g.gunship.test_goal = Some((p.with_y(p.y + 600.0), None));
        let mut vys = Vec::new();
        run(g, 14.0, |g, t| {
            if t > 8.0 {
                vys.push(state(g, slot).1.y);
            }
        });
        let (p, _, _) = state(g, slot);
        g.gunship.test_goal = Some((p, None));
        g.gunship.measuring = false;
        run(g, 15.0, |_, _| {});
        vys.iter().sum::<f32>() / vys.len().max(1) as f32
    };
    let climb_asked = climb(&mut g, None);
    let climb_best = climb(&mut g, Some(25.0));
    // ---- top speed: level, east and on, nose along its way
    let (p, _, _) = state(&g, slot);
    let to = p + Vec3::new(3000.0, 0.0, 0.0);
    g.gunship.test_goal = Some((to, Some(to)));
    let t0 = Instant::now();
    let mut speeds = Vec::new();
    let mut dy = 0.0f32;
    run(&mut g, 40.0, |g, t| {
        let (q, v, _) = state(g, slot);
        if t > 30.0 {
            speeds.push(v.with_y(0.0).length());
            dy = dy.max((q.y - p.y).abs());
        }
    });
    let flying = t0.elapsed().as_secs_f64() * 1000.0 / (40.0 / DT as f64);
    let top = speeds.iter().sum::<f32>() / speeds.len().max(1) as f32;
    println!(
        "GUNSHIP specs: spun up {spun:?} s, off the pad {lifted:?} s after the start; hover over its pad 30 m up for 20 s: at most {most_off:.2} m off across, {most_dy:.3} m up or down, {kw:.0} kW at most; climb {climb_asked:.2} m/s as its pilot asks, {climb_best:.2} m/s at its best; top speed level {top:.1} m/s ({:.0} mph), its height held within {dy:.2} m; a step {without:.2} ms without it, {parked:.2} ms parked, {hovering:.2} ms hovering, {flying:.2} ms flying flat out",
        top * 2.23694
    );
}

/// The open ground the guns' measures stand on: the middle of the race track's start line (the
/// track, its grass and its run-off open round it; the world's edge stops anything past it).
fn open_spot(g: &Game) -> Vec3 {
    let l = g.city.track.as_ref().expect("the race track").line;
    let m = (l[0] + l[1]) / 2.0;
    Vec3::new(m.x, 0.0, m.z)
}

fn floor_town(n: usize) -> (Game, usize) {
    ship_town(n)
}

/// How a run on the far floor went: from its first round at them to their death (s, none if they
/// lived), rounds fired at them and rounds that met them.
struct Bout {
    first: Option<f32>,
    died: Option<f32>,
    fired: u32,
    hit: u32,
}

/// Player 0 targeted on the far floor at `at` doing `how` ("stand", "run": running, turning
/// a new way every 2 to 4 s, "car": driving a sedan, weaving), until they die or
/// `most` s; `seed` turns the runner's turns and the guns' scatter.
fn bout(how: &str, at: Vec3, seed: u64, most: f32) -> Bout {
    let (mut g, _) = floor_town(1);
    g.gunship.rng = 0x1234_5678 ^ seed.wrapping_mul(0x9e37_79b9);
    let home = open_spot(&g);
    let at = home + at;
    put(&mut g, 0, at);
    if how == "car" {
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
        tune(&mut file);
        let n = g.vehs.len() as u32 + 1;
        let slot = g
            .spawn_vehicle(
                "sedan",
                file,
                n,
                at + Vec3::new(4.0, 0.0, 0.0),
                0.0,
                false,
                None,
            )
            .unwrap();
        g.enter_running(0, slot).unwrap();
    }
    let id = g.players[0].id;
    g.doom(id, "a measure");
    let mut rng = seed.wrapping_mul(2654435761).max(1);
    let mut draw = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        (rng % 10_000) as f32 / 10_000.0
    };
    let (mut first, mut died) = (None, None);
    let mut turn_at = 0.0;
    let fired0 = g.gunship.fired;
    for i in 0..(most / DT) as usize {
        let t = i as f32 * DT;
        match how {
            "run" => {
                if t >= turn_at {
                    turn_at = t + 2.0 + 2.0 * draw();
                    g.players[0].input.yaw = draw() * std::f32::consts::TAU;
                }
                // (kept on the floor: turned back toward its middle near its edge)
                if let Some(f) = feet(&g, 0)
                    && f.with_y(0.0).distance(home) > 40.0
                {
                    let d = home - f;
                    g.players[0].input.yaw = (-d.x).atan2(-d.z);
                }
                g.players[0].input.f = 1.0;
                g.players[0].input.run = true;
            }
            "car" => {
                g.players[0].input.f = 0.35;
                g.players[0].input.s = if (t / 8.0) as i32 % 2 == 0 {
                    0.12
                } else {
                    -0.12
                };
            }
            _ => {}
        }
        g.step();
        if first.is_none() && g.gunship.fired > fired0 {
            first = Some(t);
        }
        if dead(&g, 0) {
            died = Some(t);
            break;
        }
        // (driving: counted while they drive, thrown out or out of the car ends it)
        if how == "car" && !matches!(g.players[0].mode, Mode::Drive { .. }) {
            println!(
                "GUNSHIP guns, car: out of the car at {t:.1} s ({:?})",
                std::mem::discriminant(&g.players[0].mode)
            );
            break;
        }
    }
    Bout {
        first,
        died,
        fired: g.gunship.fired - fired0,
        hit: g.gunship.on_players
            + if how == "car" {
                g.gunship.on_vehicles
            } else {
                0
            },
    }
}

/// Its guns on someone in the open: standing, running and turning, and driving a car round; each
/// how long from its first round to their death and its rounds' hit rate (`BOUTS` runs each,
/// `GUN_HOW` one of them).
#[test]
#[ignore]
fn gunship_guns_measured() {
    let n: u64 = std::env::var("BOUTS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let hows = std::env::var("GUN_HOW").unwrap_or_else(|_| "stand,run,car".into());
    for how in hows.split(',') {
        let mut lines = Vec::new();
        let (mut fired, mut hit) = (0, 0);
        for seed in 0..n {
            let at = Vec3::new(seed as f32 * 7.0, 0.0, 0.0);
            let b = bout(how, at, seed + 1, 150.0);
            fired += b.fired;
            hit += b.hit;
            lines.push(format!(
                "first round {:?} s, dead {:?} s ({:?} s after), {} rounds, {} met",
                b.first.map(|t| (t * 10.0).round() / 10.0),
                b.died.map(|t| (t * 10.0).round() / 10.0),
                b.first
                    .zip(b.died)
                    .map(|(a, d)| ((d - a) * 10.0).round() / 10.0),
                b.fired,
                b.hit
            ));
        }
        println!(
            "GUNSHIP guns, {how}: {hit} of {fired} rounds met ({:.1}%): {}",
            100.0 * hit as f32 / fired.max(1) as f32,
            lines.join("; ")
        );
    }
}

/// Beaten: a player targeted in the hospital's lobby (where you start again) is not fired on; one
/// with a rifle on the far floor brings it down (its guns held, then not): how many rounds and how
/// long, and how it came down. `DOWN_AT` "engine" (default), "tail" or "nose".
#[test]
#[ignore]
fn gunship_beaten_measured() {
    // ---- under a roof
    let (mut g, _) = ship_town(1);
    let lobby = g.lobby_spot().expect("the hospital's lobby");
    put(&mut g, 0, lobby);
    let id = g.players[0].id;
    g.doom(id, "a measure");
    let mut near = None;
    run(&mut g, 120.0, |g, t| {
        if near.is_none()
            && g.gunship.ship.as_ref().is_some_and(|s| {
                state(g, s.slot).0.with_y(0.0).distance(lobby.with_y(0.0))
                    < crate::gunship::STANDOFF * 1.3
            })
        {
            near = Some(t);
        }
    });
    println!(
        "GUNSHIP indoors (the hospital's lobby): there by {near:?} s, {} rounds fired in 120 s, alive {}",
        g.gunship.fired,
        !dead(&g, 0)
    );
    // ---- a rifle on the far floor
    let aim_at = std::env::var("DOWN_AT").unwrap_or_else(|_| "engine".into());
    for hold in [true, false] {
        let (mut g, slot) = floor_town(1);
        g.gunship.hold_fire = hold;
        let spot = open_spot(&g);
        put(&mut g, 0, spot);
        g.players[0].gun = Some(Gun::full(Kind::Rifle));
        g.players[0].slot = 1;
        let id = g.players[0].id;
        g.doom(id, "a measure");
        let part = match aim_at.as_str() {
            "tail" => "tail_rotor",
            "nose" => "nose",
            _ => "engine",
        };
        let (mut first, mut down, mut shots, mut fall) = (None, None, 0u32, (0.0f32, 0.0f32));
        let mut was_y = 0.0;
        let mut reloading = false;
        let spec = Kind::Rifle.spec();
        for i in 0..(200.0 / DT) as usize {
            let t = i as f32 * DT;
            let s = g.gunship.ship.as_ref().unwrap();
            let watched = s
                .seen_since
                .is_some_and(|t0| (g.tick - t0) as f32 * DT > 2.0);
            if watched && s.job != Job::Down && !dead(&g, 0) {
                let target = g.vehs[slot]
                    .built
                    .panels
                    .iter()
                    .find(|p| p.id == part && p.weld.is_some())
                    .map(|p| g.body_at(p.body))
                    .unwrap_or_else(|| g.body_at(g.vehs[slot].built.chassis));
                let eye = feet(&g, 0).unwrap() + Vec3::Y * (HEIGHT - 0.18);
                let v = state(&g, slot).1;
                let d = target.distance(eye);
                let lead =
                    target + v * (d / spec.speed) + Vec3::Y * crate::flight::drop_at(spec, d);
                let look = (lead - eye).normalize();
                let (yaw, pitch) = ((-look.x).atan2(-look.z), look.y.asin());
                let ready = g.players[0].gun.is_some_and(|gun| gun.ready)
                    && g.players[0].reload_at == 0
                    && g.players[0].arms.pump_at == 0
                    && g.tick >= g.players[0].fire_at;
                let i = &mut g.players[0].input;
                i.aim = true;
                i.yaw = yaw;
                i.pitch = pitch;
                i.aimed = Some([yaw, pitch]);
                if ready {
                    i.clicks += 1;
                    shots += 1;
                    first.get_or_insert(t);
                }
                // (the bolt worked after each shot with a tap of R; R held for a new magazine when
                // the last is spent, D-195)
                let gun = g.players[0].gun.unwrap();
                let idle = g.players[0].arms.pump_at == 0 && g.players[0].reload_at == 0;
                let empty = !gun.ready && gun.mag == 0 && gun.spare > 0;
                g.players[0].input.rh = empty;
                if empty && !reloading {
                    reloading = true;
                    g.players[0].input.reloads += 1;
                }
                if gun.ready {
                    reloading = false;
                }
                if !gun.ready && gun.mag > 0 && idle && !ready {
                    g.players[0].input.reloads += 1;
                }
            }
            g.step();
            let (p, vv, _) = state(&g, slot);
            if down.is_none() && g.gunship.ship.as_ref().unwrap().engines_dead
                || g.gunship.ship.as_ref().unwrap().taken[1] >= crate::gunship::TAIL_TAKES
            {
                down.get_or_insert(t);
            }
            if down.is_some()
                && fall.0 == 0.0
                && was_y > p.y + 0.0
                && g.vehs[slot]
                    .built
                    .heli
                    .as_ref()
                    .and_then(|h| h.out.clearance)
                    .is_some_and(|c| c < 0.3)
            {
                fall = (t, vv.length());
            }
            was_y = p.y;
            if job(&g) == Some(Job::Down) || dead(&g, 0) {
                run(&mut g, 3.0, |_, _| {});
                break;
            }
        }
        let s = g.gunship.ship.as_ref();
        let lost = g.vehs[slot]
            .built
            .panels
            .iter()
            .filter(|p| p.weld.is_none())
            .count();
        println!(
            "GUNSHIP a rifle at its {part} (its guns {}): first shot {first:?} s, its {part} out at {down:?} s after {shots} shots ({:?} s of shooting); taken {:?}; on the ground at {:.1} s at {:.1} m/s; wrecked {}, {} panels off, burning {}, the shooter dead {}, targeted {}, its rounds {}",
            if hold { "held" } else { "firing" },
            first
                .zip(down)
                .map(|(a, b)| ((b - a) * 10.0).round() / 10.0),
            s.map(|s| s.taken),
            fall.0,
            fall.1,
            job(&g) == Some(Job::Down),
            lost,
            g.vehs[slot].burning,
            dead(&g, 0),
            g.base.doomed.contains(&id),
            g.gunship.fired
        );
    }
}

/// Crashes: its tail rotor shot off, its tail boom shot off, and flown into the command tower's
/// side; what came of each.
#[test]
#[ignore]
fn gunship_crashes_measured() {
    for how in ["tail_rotor", "tail_boom", "tower"] {
        let (mut g, slot) = ship_town(1);
        let pad = g.city.base.as_ref().unwrap().pad.0;
        let floor = g.floor_at(pad.x, pad.z, 3.0);
        let hold = pad.with_y(floor + 30.0);
        g.gunship.test_goal = Some((hold, None));
        run(&mut g, 35.0, |_, _| {});
        let id = g.players[0].id;
        match how {
            "tower" => {
                let t = g.city.base.as_ref().unwrap().tower;
                let to = Vec3::new((t[0] + t[2]) / 2.0, floor + 15.0, (t[1] + t[3]) / 2.0);
                g.gunship.test_goal = Some((to, Some(to)));
                // (flown straight at it, as a pilot who did not look would: no height kept over roofs)
                g.gunship.no_clear = true;
            }
            part => {
                let body = g.vehs[slot]
                    .built
                    .panels
                    .iter()
                    .find(|p| p.id == part)
                    .unwrap()
                    .body;
                let at = g.body_at(body);
                for _ in 0..20 {
                    g.gunship_struck(body, at, 3, id);
                }
                g.gunship.test_goal = Some((hold, None));
            }
        }
        let (mut most_spin, mut hit) = (0.0f32, None);
        let mut was = Vec3::ZERO;
        run(&mut g, 25.0, |g, t| {
            if g.standing(slot) {
                let b = g.world.body(g.vehs[slot].built.chassis).unwrap();
                let w = Vec3::from(b.angular_velocity());
                most_spin = most_spin.max(w.y.abs());
                let v = Vec3::from(b.linear_velocity());
                if hit.is_none() && (v - was).length() > 4.0 && t > 0.2 {
                    hit = Some((t, was.length()));
                }
                was = v;
            }
        });
        let lost: Vec<String> = g.vehs[slot]
            .built
            .panels
            .iter()
            .filter(|p| p.weld.is_none())
            .map(|p| p.id.clone())
            .collect();
        println!(
            "GUNSHIP crash, {how}: its fastest turn {:.0} deg/s; first hard knock {:?} (s, m/s before it); wrecked {}; its rotor on {}; burning {}; off: {}",
            most_spin.to_degrees(),
            hit,
            job(&g) == Some(Job::Down),
            g.rotor_on(slot),
            g.vehs[slot].burning,
            lost.join(", ")
        );
    }
}

/// Taken on its pad: E at its door, its pilot's seat; its robots out after whoever took it.
#[test]
fn a_player_takes_it_on_its_pad_and_its_robots_come_out() {
    let (mut g, slot) = ship_town(1);
    let id = g.players[0].id;
    let robots = g.troopers.list.len();
    g.enter_vehicle(0, slot).expect("in");
    run(&mut g, 2.0, |_, _| {});
    let out = g.troopers.list.len() - robots;
    println!(
        "GUNSHIP taken: {out} robots out, its job {:?}, wanted {}",
        job(&g),
        g.base.wanted.contains_key(&id)
    );
    assert_eq!(job(&g), Some(Job::Stolen));
    assert_eq!(out, 2, "its two robots out on foot");
    assert!(g.base.wanted.contains_key(&id), "an attack on the robots");
    assert!(
        g.vehs[slot].ign.running()
            || matches!(g.vehs[slot].ign.run, ignition::Run::Cranking { .. })
    );
}

/// Rounds in its tail rotor: torn off, its robots cut its engines (nothing holds its nose against the
/// rotor's torque) and it comes down a wreck; whoever shot it targeted.
#[test]
fn shot_in_its_tail_rotor_it_comes_down_and_its_shooter_is_targeted() {
    let (mut g, slot) = ship_town(1);
    let pad = g.city.base.as_ref().unwrap().pad.0;
    let floor = g.floor_at(pad.x, pad.z, 3.0);
    g.gunship.test_goal = Some((pad.with_y(floor + 25.0), None));
    run(&mut g, 35.0, |_, _| {});
    let up = state(&g, slot).0.y - floor;
    let id = g.players[0].id;
    let tail = g.vehs[slot]
        .built
        .panels
        .iter()
        .find(|p| p.id == "tail_rotor")
        .unwrap()
        .body;
    let at = g.body_at(tail);
    for _ in 0..3 {
        g.gunship_struck(tail, at, Kind::Rifle.spec().counts, id);
    }
    let mut spin = 0.0f32;
    run(&mut g, 30.0, |g, _| {
        if let Ok(b) = g.world.body(g.vehs[slot].built.chassis) {
            spin = spin.max(Vec3::from(b.angular_velocity()).y.abs());
        }
    });
    println!(
        "GUNSHIP tail rotor shot off {up:.1} m up: its fastest turn {:.0} deg/s, wrecked {}, targeted {}",
        spin.to_degrees(),
        job(&g) == Some(Job::Down),
        g.base.doomed.contains(&id)
    );
    assert_eq!(job(&g), Some(Job::Down), "it came down a wreck");
    assert!(g.base.doomed.contains(&id));
}

/// One rifle round into its fuel cell (the owner, 2026-11-27: "only one rifle shot should bring it
/// down, but it should be only the fuel part"): fired by a player on the ground at it hovering, the
/// round flown as every round is; its engines stop, its fuel runs out alight and it comes down a
/// wreck. Its armour elsewhere is as before (one round there takes nothing out).
#[test]
fn one_rifle_round_in_its_fuel_cell_brings_it_down() {
    let (mut g, slot) = ship_town(1);
    g.gunship.hold_fire = true;
    let pad = g.city.base.as_ref().unwrap().pad.0;
    let floor = g.floor_at(pad.x, pad.z, 3.0);
    g.gunship.test_goal = Some((pad.with_y(floor + 25.0), None));
    run(&mut g, 35.0, |_, _| {});
    let up = state(&g, slot).0.y - floor;
    // (the rifleman 20 m off, on the yard)
    put(&mut g, 0, pad + Vec3::new(20.0, 0.0, 0.0));
    let tank = |g: &Game| {
        g.vehs[slot]
            .built
            .panels
            .iter()
            .find(|p| p.id == "fuel_tank" && p.weld.is_some())
            .map(|p| p.body)
    };
    // (a round into its armour first, the nose: nothing out)
    let id = g.players[0].id;
    let nose = g.vehs[slot]
        .built
        .panels
        .iter()
        .find(|p| p.id == "nose")
        .unwrap()
        .body;
    let at = g.body_at(nose);
    g.gunship_struck(nose, at, Kind::Rifle.spec().counts, id);
    let armour_held = {
        let s = g.gunship.ship.as_ref().unwrap();
        !s.engines_dead && !s.fuel_out
    };
    // the one shot, led at the cell
    let spec = Kind::Rifle.spec();
    let aim = g.body_at(tank(&g).expect("its fuel cell"));
    let eye = feet(&g, 0).unwrap() + Vec3::Y * (HEIGHT - 0.18);
    let v = state(&g, slot).1;
    let d = aim.distance(eye);
    let lead = aim + v * (d / spec.speed) + Vec3::Y * crate::flight::drop_at(spec, d);
    let look = (lead - eye).normalize();
    // (aimed down the sights, as a rifleman shoots: no hip spread)
    let (yaw, pitch) = ((-look.x).atan2(-look.z), look.y.asin());
    let i = &mut g.players[0].input;
    i.aim = true;
    i.yaw = yaw;
    i.pitch = pitch;
    i.aimed = Some([yaw, pitch]);
    let gun = Gun::full(Kind::Rifle);
    g.players[0].gun = Some(gun);
    g.players[0].slot = 1;
    g.fire(0, eye, look, gun);
    let mut out_at = None;
    let mut ground = None;
    run(&mut g, 30.0, |g, t| {
        let s = g.gunship.ship.as_ref().unwrap();
        if out_at.is_none() && s.fuel_out {
            out_at = Some(t);
        }
        if ground.is_none()
            && out_at.is_some()
            && g.vehs[slot]
                .built
                .heli
                .as_ref()
                .and_then(|h| h.out.clearance)
                .is_some_and(|c| c < 0.3)
        {
            ground = Some((t, state(g, slot).1.length()));
        }
    });
    let s = g.gunship.ship.as_ref().unwrap();
    println!(
        "GUNSHIP one rifle round at its fuel cell, {up:.1} m up, {d:.1} m off: a nose round took out nothing {armour_held}; its fuel out at {out_at:?} s, on the ground {ground:?} (s, m/s); taken {:?}; engines dead {}, wrecked {}, burning {}, targeted {}",
        s.taken,
        s.engines_dead,
        job(&g) == Some(Job::Down),
        g.vehs[slot].burning,
        g.base.doomed.contains(&id)
    );
    assert!(armour_held, "one round in its armour takes nothing out");
    assert!(out_at.is_some(), "the one round took its fuel out");
    assert!(s.engines_dead);
    assert_eq!(job(&g), Some(Job::Down), "it came down a wreck");
}

/// Only termination brings it up (the owner, 2026-11-27: "super deadly, only used at the max"): a
/// player wanted (not targeted) in a car for a minute leaves it on its pad.
#[test]
fn a_long_chase_by_car_leaves_it_on_its_pad() {
    let (mut g, _) = ship_town(1);
    let car = (0..g.vehs.len())
        .find(|&i| g.vehs[i].model == "sedan")
        .expect("a sedan in the town");
    g.enter_vehicle(0, car).expect("in");
    let id = g.players[0].id;
    let at = feet(&g, 0).unwrap();
    g.provoke(id, "a test", at);
    let mut wanted_driving = 0.0f32;
    run(&mut g, 60.0, |g, _| {
        if g.base.wanted.contains_key(&id)
            && !g.base.doomed.contains(&id)
            && matches!(g.players[0].mode, Mode::Drive { .. })
        {
            wanted_driving += DT;
            assert!(
                matches!(job(g), Some(Job::Parked { .. })),
                "up for a chase: {:?}",
                job(g)
            );
        }
    });
    println!(
        "GUNSHIP a chase by car: wanted and driving {wanted_driving:.1} s, its job {:?}, sorties {}",
        job(&g),
        g.gunship.sorties
    );
    assert!(wanted_driving > 50.0, "the chase went on past the old 45 s");
}
