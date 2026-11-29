//! Relentless (D-208's sixth addition; the owner, 2026-11-29: "yes, if player is still alive, it
//! should be relentless"): a spider berserk at a car keeps whoever sat in it as its quarry through
//! everything that happens after, thrown out, running, into another car, by sight and sound, until
//! they are dead or lost.

use super::*;
use crate::spider::tests::{AT, far_game};
use crate::tests::spiders3::{berserk_at, car_at};

/// What one chase came to: when the driver was out of the car (thrown or on their feet), when they
/// died, the spider-seconds it spent at the car after they were out, the nearest it came to them
/// after they were out (m), the car it went for last, each quarry it let go, a line a second.
#[derive(Clone, Debug, Default)]
pub(crate) struct Chase {
    pub(crate) out: Option<f32>,
    pub(crate) dead: Option<f32>,
    pub(crate) at_car: f32,
    pub(crate) nearest: f32,
    pub(crate) car: Option<usize>,
    pub(crate) second: Option<usize>,
    pub(crate) second_at: Option<f32>,
    pub(crate) let_go: Vec<(u32, &'static str)>,
    pub(crate) moves: Vec<&'static str>,
    pub(crate) rows: Vec<String>,
}

/// How the driver leaves: bailing out at speed (thrown, tumbling), or getting out of the stopped car
/// and running (`run` s, then standing), or getting out and into another sedan 9 m off (`other`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Leave {
    Bail,
    Run(f32),
    Other,
}

/// Where player `k` is now (their feet, their thrown body, or their car).
fn where_is(g: &Game, k: usize) -> Option<Vec3> {
    match g.players[k].mode {
        Mode::Thrown { body, .. } => pose(&g.world, body).map(|p| p.0),
        _ => g.player_spot(k),
    }
}

/// A sedan on the far floor with someone at its wheel and the town's spider set down berserk at it
/// (`start` of three places, D-208's test's middle three, 2 m out from the driver's side); the driver
/// leaves as `how` says; `secs` from then. Relentless as the game has it unless `PLAY_SPIDER_RELENTLESS=0`.
pub(crate) fn chase_run(how: Leave, start: usize, secs: f32) -> Chase {
    let mut g = far_game();
    let slot = car_at(&mut g, "sedan", AT + Vec3::new(0.0, 0.6, 0.0), 0.0);
    // (another sedan 9 m off its right, for the driver who runs to it)
    let other = (how == Leave::Other)
        .then(|| car_at_too(&mut g, AT + Vec3::new(-9.0, 0.6, 0.0)))
        .flatten();
    for _ in 0..30 {
        g.step();
    }
    g.enter_running(0, slot).expect("in the car");
    if std::env::var_os("CHASE_SAY").is_some() {
        println!("CHASE the car {slot}, the other {other:?}");
    }
    let (c, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let half = g.vehs[slot].file.chassis.size[0] / 2.0;
    let k = start as f32 - 1.0;
    let face = r * -Vec3::X;
    // (bailing: set down further out and behind, so it charges the moving car)
    let (out, along) = match how {
        Leave::Bail => (6.0, -4.0 + k * 2.0),
        _ => (2.0, k * 0.8),
    };
    g.spawn_spider(
        (c + r * Vec3::new(half + out, 0.0, along)).with_y(AT.y),
        face.x.atan2(face.z) + k * 0.3,
    )
    .expect("a spider");
    for _ in 0..20 {
        g.players[0].input.hb = how != Leave::Bail;
        g.step();
    }
    berserk_at(&mut g, 0, slot);
    let mut a = Chase {
        nearest: f32::INFINITY,
        ..Chase::default()
    };
    // (bailing: driven off at full throttle 2.5 s, then Q)
    if how == Leave::Bail {
        g.players[0].input.hb = false;
        for _ in 0..(2.5 / DT) as usize {
            g.players[0].input.f = 1.0;
            g.step();
        }
        g.players[0].input.f = 0.0;
        g.players[0].input.quits += 1;
        g.step();
    } else {
        // (stopped, 3 s with the spider at it, then out by Q along the path out, D-193)
        for _ in 0..(3.0 / DT) as usize {
            g.players[0].input.hb = true;
            g.step();
        }
        g.players[0].input.hb = false;
        g.players[0].input.quits += 1;
        g.step();
        g.settle_transits();
    }
    if g.aboard(0).is_none() {
        a.out = Some(0.0);
    }
    for t in 0..(secs / DT) as u64 {
        let now = (t + 1) as f32 * DT;
        let spider = g.spiders[0].spider.torso_state(&g.world).0;
        // (on their feet: running away from the spider, then standing; or to the other car and in)
        if g.players[0].mode == Mode::Walk
            && let Some(me) = g.player_spot(0)
        {
            match how {
                Leave::Run(run) if now < run => {
                    let away = (me - spider).with_y(0.0).normalize_or(Vec3::Z);
                    g.players[0].input.yaw = (-away.x).atan2(-away.z);
                    g.players[0].input.f = 1.0;
                    g.players[0].input.run = true;
                }
                Leave::Other => {
                    let to = other
                        .and_then(|s| pose(&g.world, g.vehs[s].built.chassis))
                        .map(|p| p.0)
                        .unwrap_or(me);
                    let d = (to - me).with_y(0.0);
                    if d.length() < 2.2 {
                        if let Some(s) = other {
                            g.players[0].input.f = 0.0;
                            g.enter_running(0, s).expect("in the other car");
                        }
                    } else {
                        let d = d.normalize_or(Vec3::Z);
                        g.players[0].input.yaw = (-d.x).atan2(-d.z);
                        g.players[0].input.f = 1.0;
                        g.players[0].input.run = true;
                    }
                }
                _ => {
                    g.players[0].input.f = 0.0;
                    g.players[0].input.run = false;
                }
            }
        }
        if how == Leave::Other && g.aboard(0).is_some() {
            g.players[0].input.hb = true;
        }
        g.step();
        g.events.clear();
        let s = &g.spiders[0];
        if a.out.is_none() && g.aboard(0).is_none() {
            a.out = Some(now);
        }
        let out_of_car = g.aboard(0) != Some(crate::seats::Car::Jolt(slot));
        if out_of_car && s.rage.car == Some(slot) {
            a.at_car += DT;
        }
        if let Some(o) = other
            && a.second.is_none()
            && s.rage.car == Some(o)
        {
            a.second = Some(o);
            a.second_at = Some(now);
        }
        if let Some(me) = where_is(&g, 0)
            && out_of_car
        {
            a.nearest = a.nearest.min((me - spider).with_y(0.0).length());
        }
        if a.dead.is_none() && matches!(g.players[0].mode, Mode::Dead { .. }) {
            a.dead = Some(now);
        }
        if t % 60 == 59 || a.dead == Some(now) {
            a.rows.push(format!(
                "{now:.0} s: {} {:?}, way {}, quarry {:?}, car {:?}, move {:?}, drag {:?}, sensed {:?} heard {:?} search {:?}, {:.1} m from them",
                match g.players[0].mode {
                    Mode::Walk => "walking",
                    Mode::Thrown { .. } => "thrown",
                    Mode::Drive { .. } => "driving",
                    Mode::Dead { .. } => "dead",
                    _ => "other",
                },
                where_is(&g, 0).map(|p| (p - AT).with_y(0.0)),
                s.rage.way,
                s.rage.quarry,
                s.rage.car,
                s.moves.act.as_ref().map(|m| (m.kind.word(), m.phase)),
                s.rage.drag.as_ref().map(|d| d.phase),
                s.wits.sensed,
                s.wits.heard.map(|h| (h.0 - AT).with_y(0.0)),
                s.wits.search.is_some(),
                where_is(&g, 0).map_or(-1.0, |p| (p - spider).with_y(0.0).length()),
            ));
        }
        if a.dead.is_some() {
            break;
        }
    }
    a.car = g.spiders[0].rage.car;
    a.let_go = g.spiders[0].rage.quarries.clone();
    a.moves = g.spiders[0]
        .moves
        .done
        .iter()
        .map(|d| d.kind.word())
        .collect();
    a
}

/// A second sedan at `at`, its hand brake on, nobody in it.
fn car_at_too(g: &mut Game, at: Vec3) -> Option<usize> {
    // (a slot of its own: a vehicle's slot is its group's)
    let group = g.vehs.len() as u32 + 1;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).ok()?;
    crate::tune(&mut file);
    g.spawn_vehicle("sedan", file, group, at, 0.0, false, None)
        .ok()
}

type Job = Box<dyn FnOnce() -> Chase + Send>;

fn said(how: &str, k: usize, a: &Chase) {
    println!(
        "RELENTLESS {how} start {k}: out {:?}, dead {:?}, {:.1} s at the car after they were out, nearest {:.1} m, other car gone for {:?} at {:?}, let go {:?}, moves {:?}",
        a.out, a.dead, a.at_car, a.nearest, a.second, a.second_at, a.let_go, a.moves
    );
}

/// A driver who bails out of the sedan the berserk spider charges is chased and killed: it lets the
/// empty car go and goes after them, three starts.
#[test]
fn a_driver_thrown_out_is_chased_and_killed() {
    const DEAD_BAR: f32 = 30.0;
    const AT_CAR_BAR: f32 = 2.0;
    let jobs: Vec<Job> = (0..3)
        .map(|k| Box::new(move || chase_run(Leave::Bail, k, DEAD_BAR)) as Job)
        .collect();
    let runs = crate::tests::prowl::three_at_a_time(jobs);
    for (k, a) in runs.iter().enumerate() {
        said("bail", k, a);
    }
    for (k, a) in runs.iter().enumerate() {
        assert!(a.out.is_some(), "start {k}: never out of the car");
        assert!(
            a.at_car <= AT_CAR_BAR,
            "start {k}: {:.1} s at the empty car: {:#?}",
            a.at_car,
            a.rows
        );
        assert!(
            a.dead.is_some(),
            "start {k}: alive at {DEAD_BAR} s: {:#?}",
            a.rows
        );
    }
}

/// A driver who gets out of the stopped sedan and runs 4 s (about 30 m, within its sight) is
/// followed and killed, three starts. (Run 8 s, about 65 m, past the 50 m it sees: 2 of 3 killed, the
/// third lost while it searched where it last saw them.)
#[test]
fn a_player_who_runs_is_followed() {
    const RUN: f32 = 4.0;
    const DEAD_BAR: f32 = 40.0;
    let jobs: Vec<Job> = (0..3)
        .map(|k| Box::new(move || chase_run(Leave::Run(RUN), k, DEAD_BAR)) as Job)
        .collect();
    let runs = crate::tests::prowl::three_at_a_time(jobs);
    for (k, a) in runs.iter().enumerate() {
        said("run", k, a);
    }
    for (k, a) in runs.iter().enumerate() {
        assert!(a.out.is_some(), "start {k}: never out of the car");
        assert!(
            a.let_go.is_empty() || a.let_go.iter().all(|l| l.1 == "dead"),
            "start {k}: let them go: {:?}: {:#?}",
            a.let_go,
            a.rows
        );
        assert!(
            a.dead.is_some(),
            "start {k}: alive at {DEAD_BAR} s: {:#?}",
            a.rows
        );
    }
}

/// One chase said in full (`CHASE_HOW` bail, run or other; `CHASE_START` 1; `CHASE_SECS` 40).
#[test]
#[ignore]
fn relentless_trace() {
    let how = match std::env::var("CHASE_HOW").as_deref() {
        Ok("run") => Leave::Run(8.0),
        Ok("other") => Leave::Other,
        _ => Leave::Bail,
    };
    let num = |k: &str, d: f32| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let a = chase_run(
        how,
        num("CHASE_START", 1.0) as usize,
        num("CHASE_SECS", 40.0),
    );
    for r in &a.rows {
        println!("{r}");
    }
    said(&format!("{how:?}"), 0, &a);
}

/// Every way of leaving, three starts each (`CHASE_SECS` 40): when they died, the time at the car.
#[test]
#[ignore]
fn relentless_measure() {
    let secs: f32 = std::env::var("CHASE_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(40.0);
    let run: f32 = std::env::var("CHASE_RUN")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4.0);
    let hows = [Leave::Bail, Leave::Run(run), Leave::Other];
    let mut jobs: Vec<Job> = Vec::new();
    for how in hows {
        for k in 0..3 {
            jobs.push(Box::new(move || chase_run(how, k, secs)));
        }
    }
    let runs = crate::tests::prowl::three_at_a_time(jobs);
    for (n, a) in runs.iter().enumerate() {
        said(&format!("{:?}", hows[n / 3]), n % 3, a);
    }
}
