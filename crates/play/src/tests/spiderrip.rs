//! A berserk spider tears the door off a car to get at whoever sits by it (D-208, `tear`; the
//! owner, 2026-11-27: "it would be cool if the spider just rips apart the car driven by players:
//! rips the door off, rips the roof off if needed, rips anything to get to the player").

use super::*;
use crate::spider::tests::{AT, far_game};
use crate::tests::spiders3::{berserk_at, car_at};

/// What one tear came to: when the door by the driver was unlatched, when it came off, when the
/// roof came off and when the driver was bitten (s), what each tear noted, how many of the car's
/// ratings changed (panels' `breaks` and `twist`), and a line a second.
#[derive(Clone, Debug, Default)]
pub(crate) struct Run {
    pub(crate) door: String,
    pub(crate) unlatched: Option<f32>,
    pub(crate) door_off: Option<f32>,
    pub(crate) roof_off: Option<f32>,
    pub(crate) bitten: Option<f32>,
    pub(crate) torn: Vec<crate::tear::Torn>,
    pub(crate) ratings_changed: usize,
    pub(crate) off: (usize, usize),
    pub(crate) moved: f32,
    pub(crate) ms: f32,
    pub(crate) rows: Vec<String>,
    /// What each drag came to (D-208's sixth addition), and how far past the car's hull across the
    /// ground the driver died (m, 0 over its plan), and the kill's move if a move killed them.
    pub(crate) dragged: Vec<crate::drag::Dragged>,
    pub(crate) died_past: Option<f32>,
    pub(crate) quarries: Vec<(u32, &'static str)>,
    /// What it did at a car whose door held (D-208's ninth addition).
    pub(crate) persisted: Vec<crate::persist::Persisted>,
}

/// `model` stopped on the far floor, its hand brake on (`brake`), someone at its wheel (`peopled`),
/// the town's spider set down `out` m out from the driver's side at one of five places 0.8 m apart
/// along it and turned 0.3 rad apart about square on (`start`), berserk at it (when peopled), the
/// den as the game has it; `held`: the door by the driver unbreakable (a door that holds, for the
/// roof's turn); `secs`.
pub(crate) fn tear_run(
    model: &'static str,
    start: usize,
    out: f32,
    secs: f32,
    peopled: bool,
    held: bool,
    brake: bool,
) -> Run {
    let mut g = far_game();
    let slot = car_at(&mut g, model, AT + Vec3::new(0.0, 0.6, 0.0), 0.0);
    for _ in 0..30 {
        g.step();
    }
    if peopled {
        g.enter_running(0, slot).expect("in the car");
    }
    let (c, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let half = g.vehs[slot].file.chassis.size[0] / 2.0;
    let k = start as f32 - 2.0;
    let face = r * -Vec3::X;
    g.spawn_spider(
        (c + r * Vec3::new(half + out, 0.0, k * 0.8)).with_y(AT.y),
        face.x.atan2(face.z) + k * 0.3,
    )
    .expect("a spider");
    for _ in 0..20 {
        g.players[0].input.hb = brake;
        g.step();
    }
    if peopled {
        berserk_at(&mut g, 0, slot);
    }
    let head = g
        .body_points(0)
        .into_iter()
        .max_by(|a, b| a.y.total_cmp(&b.y))
        .unwrap_or(c);
    let door = if peopled {
        g.car_door(slot, head)
    } else {
        g.car_door(slot, c + r * Vec3::X)
    };
    let roof = g.vehs[slot]
        .built
        .panels
        .iter()
        .position(|p| p.id.starts_with("roof"));
    // (`TEAR_DOOR_OFF=1`: the door by the driver off before it comes, for the drag alone, D-208's
    // eighth addition)
    if std::env::var_os("TEAR_DOOR_OFF").is_some()
        && let Some(d) = door
    {
        let p = &mut g.vehs[slot].built.panels[d];
        p.detach(&mut g.world);
    }
    if held && let Some(d) = door {
        let p = &mut g.vehs[slot].built.panels[d];
        p.breaks = f32::INFINITY;
        p.twist = f32::INFINITY;
    }
    let ratings: Vec<(f32, f32)> = g.vehs[slot]
        .built
        .panels
        .iter()
        .map(|p| (p.breaks, p.twist))
        .collect();
    let mut a = Run {
        door: door.map_or(String::new(), |d| g.vehs[slot].built.panels[d].id.clone()),
        ..Run::default()
    };
    let every: u64 = std::env::var("TEAR_EVERY")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60);
    let began = std::time::Instant::now();
    let mut steps = 0;
    for t in 0..(secs / DT) as u64 {
        g.players[0].input.hb = brake;
        g.step();
        g.events.clear();
        steps += 1;
        let now = (t + 1) as f32 * DT;
        if let Some(d) = door {
            let p = &g.vehs[slot].built.panels[d];
            if a.unlatched.is_none() && p.latch_load().is_none() {
                a.unlatched = Some(now);
            }
            if a.door_off.is_none() && p.weld.is_none() {
                a.door_off = Some(now);
            }
        }
        if a.roof_off.is_none() && roof.is_some_and(|r| g.vehs[slot].built.panels[r].weld.is_none())
        {
            a.roof_off = Some(now);
        }
        if a.bitten.is_none() && matches!(g.players[0].mode, Mode::Dead { .. }) {
            a.bitten = Some(now);
            // (dead in the car: their body in its seat or thrown about in it, D-171; else lying)
            a.died_past = if g.crash.seated.iter().any(|s| s.slot == slot) {
                Some(0.0)
            } else {
                g.corpses
                    .last()
                    .and_then(|c| pose(&g.world, c.parts[h::PELVIS]))
                    .map(|(at, _)| g.past_hull(slot, at))
            };
        }
        if t % every == every - 1 || (a.bitten.is_some() && peopled) {
            let s = &g.spiders[0];
            let (p, _, _, _) = s.spider.torso_state(&g.world);
            let (latch, hinge) = door.map_or((None, (0.0, 0.0)), |d| {
                let p = &g.vehs[slot].built.panels[d];
                let l = p.load();
                (p.latch_load().map(|l| l.0), (l.0, l.1))
            });
            a.rows.push(format!(
                "{now:.0} s: {} dir {:.2?} speed {:.2} move {:?} drag {:?} quarry {:?} player {} (vel {:.2?} f {} transit {}) at {:?} (spider {:?}) sensed {:?} heard {:?} search {}; tear {:?}, rip {:?}, middle {:.2} m up {:.2} m off the hull, {} feet stuck, poised {}, latch {:?} N, hinge {:.1} kN {:.1} kN·m, door {} roof {}; {}; car: {}",
                s.rage.way,
                s.dir,
                s.speed,
                s.moves.act.as_ref().map(|m| (m.kind.word(), m.phase, m.holds.len())),
                s.rage.drag.as_ref().map(|d| (d.phase, d.tries)),
                s.rage.quarry,
                match g.players[0].mode {
                    Mode::Walk => "walking",
                    Mode::Thrown { .. } => "thrown",
                    Mode::Drive { .. } => "driving",
                    Mode::Dead { .. } => "dead",
                    _ => "other",
                },
                g.players[0].vel,
                g.players[0].input.f,
                g.players[0].transit.is_some(),
                {
                    let (cc, cq) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
                    let at = match g.players[0].mode {
                        Mode::Thrown { body, .. } => pose(&g.world, body).map(|p| p.0),
                        _ => g.player_spot(0),
                    };
                    at.map(|a| cq.inverse() * (a - cc))
                },
                {
                    let (cc, cq) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
                    cq.inverse() * (s.spider.torso_state(&g.world).0 - cc)
                },
                s.wits.sensed,
                s.wits.heard.map(|h| h.0),
                s.wits.search.is_some(),
                (
                    s.rage.tear.map(|t| (t.phase, t.tries)),
                    s.rage.persist.as_ref().map(|p| (p.way, p.phase, p.blows, p.target)),
                ),
                s.rage.rip.map(|r| (r.phase, r.tries)),
                p.y - AT.y,
                g.off_car(slot, p),
                s.climb.stuck,
                s.poise.is_some(),
                latch.map(|l| l.round()),
                hinge.0 / 1000.0,
                hinge.1 / 1000.0,
                if a.door_off.is_some() { "off" } else if a.unlatched.is_some() { "open" } else { "shut" },
                if a.roof_off.is_some() { "off" } else { "on" },
                {
                    let (tp, tq, _, _) = s.spider.torso_state(&g.world);
                    let jaws = tp + tq * crate::poise::jaws();
                    let (cc, cq) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
                    let jl = cq.inverse() * (jaws - cc);
                    let fwd = cq.inverse() * (tq * Vec3::Z);
                    let them = g
                        .body_points(0)
                        .into_iter()
                        .max_by(|a, b| a.y.total_cmp(&b.y))
                        .map(|h| cq.inverse() * (h - cc));
                    format!(
                        "them {:?} aboard {:?}; {} jaws in the car's frame ({:.2}, {:.2}, {:.2}) facing ({:.2}, {:.2}, {:.2}), {:.2} m from its aim {:?}, reach_in {:?}, tries {}, opening {:?}, wait from {:?}",
                        them,
                        g.aboard(0).is_some(),
                        g.tear_said(0, slot),
                        jl.x, jl.y, jl.z, fwd.x, fwd.y, fwd.z,
                        s.rage.reach.map_or(-1.0, |r| r.distance(jaws)),
                        s.rage.reach.map(|r| cq.inverse() * (r - cc)),
                        s.rage.reach_in,
                        s.rage.tries,
                        s.rage.window.map(|w| (cq.inverse() * (w.0 - cc), w.1)),
                        s.rage.at_car.map(|a| a.1 as f32 * DT),
                    )
                },
                crate::tests::spiders2::car_state(&g, slot)
            ));
        }
        if a.bitten.is_some() && peopled {
            break;
        }
    }
    a.ms = began.elapsed().as_secs_f32() * 1000.0 / steps.max(1) as f32;
    a.dragged = g.spiders[0].rage.dragged.clone();
    if let Some(d) = &g.spiders[0].rage.drag {
        a.dragged.push(d.note.clone());
    }
    a.quarries = g.spiders[0].rage.quarries.clone();
    a.persisted = g.spiders[0].rage.persisted.clone();
    if let Some(p) = &g.spiders[0].rage.persist {
        a.persisted.push(p.note.clone());
    }
    a.torn = g.spiders[0].rage.torn.clone();
    if let Some(t) = g.spiders[0].rage.tear {
        a.torn.push(t.note);
    }
    let v = &g.vehs[slot];
    a.ratings_changed = v
        .built
        .panels
        .iter()
        .zip(&ratings)
        .filter(|(p, r)| (p.breaks, p.twist) != **r)
        .count();
    let on = v.built.panels.iter().filter(|p| p.weld.is_some()).count();
    a.off = (v.built.panels.len() - on, v.built.panels.len());
    a.moved = pose(&g.world, v.built.chassis).map_or(0.0, |p| (p.0 - c).with_y(0.0).length());
    a
}

/// What it did at a car whose door held, said in a line (D-208's ninth addition).
pub(crate) fn persisted(p: &crate::persist::Persisted) -> String {
    format!(
        "persist: {} glass {:?} opened {:?} (s), {} blows, {:.1} kN at most{}",
        p.ways
            .iter()
            .map(|w| format!("{} {} {:.1} s", w.0, w.1, w.2))
            .collect::<Vec<_>>()
            .join(", "),
        p.glass,
        p.opened,
        p.blows,
        p.most / 1000.0,
        p.club
            .map_or(String::new(), |m| format!(", a club of {m:.0} kg"))
    )
}

/// A drag said in a line (D-208's sixth addition).
pub(crate) fn dragged(d: &crate::drag::Dragged) -> String {
    format!(
        "drag ({}{}): gripped {:?} loose {:?} out {:?} (s), seat weld {:.1} kN, grip {:.1} kN, {} strikes {} tries {} grips lost, {:.2} m past the hull, then {:?}{}",
        d.through,
        d.stabbed
            .map_or(String::new(), |t| format!(", stabbed at {t:.1} s")),
        d.gripped,
        d.loose,
        d.out,
        d.weld / 1000.0,
        d.grip / 1000.0,
        d.strikes,
        d.tries,
        d.lost,
        d.furthest,
        d.then.map(|k| k.word()),
        if d.why.is_empty() {
            String::new()
        } else {
            format!(", given up: {}", d.why)
        }
    )
}

fn kn(t: &crate::tear::Torn) -> String {
    format!(
        "latch {:.1} of {:.1} kN, hinge {:.1} of {:.1} kN and {:.1} of {:.1} kN·m, grip {:.1} kN, unlatched {:?} off {:?}, {} pulls in {:.1} s, {} feet pulling at the end",
        t.most.0 / 1000.0,
        t.rating.0 / 1000.0,
        t.most.1 / 1000.0,
        t.rating.1 / 1000.0,
        t.most.2 / 1000.0,
        t.rating.2 / 1000.0,
        t.grip / 1000.0,
        t.unlatched,
        t.off,
        t.tries,
        t.secs,
        t.feet
    )
}

type Job = Box<dyn FnOnce() -> Run + Send>;

/// The door by the driver of a stopped sedan comes off its hinges by the spider's pull and the
/// driver is bitten in most of five starts (through the doorway, or once the roof is off too); no
/// rating of the car's is changed.
#[test]
fn a_spider_tears_the_door_off_a_sedan_and_bites_whoever_sits_by_it() {
    const DOOR_BAR: f32 = 20.0;
    const BITE_BAR: f32 = 40.0;
    const BITTEN_BAR: usize = 3;
    let jobs: Vec<Job> = (0..5)
        .map(|k| Box::new(move || tear_run("sedan", k, 2.0, BITE_BAR, true, false, true)) as Job)
        .collect();
    let runs = crate::tests::prowl::three_at_a_time(jobs);
    for (k, a) in runs.iter().enumerate() {
        println!(
            "TEAR sedan start {k}: {} unlatched {:?} off {:?}, bitten {:?}, roof off {:?}; {}",
            a.door,
            a.unlatched,
            a.door_off,
            a.bitten,
            a.roof_off,
            a.torn.iter().map(kn).collect::<Vec<_>>().join("; ")
        );
    }
    for (k, a) in runs.iter().enumerate() {
        assert_eq!(a.ratings_changed, 0, "start {k}: a rating changed");
        assert!(
            a.door_off.is_some_and(|t| t <= DOOR_BAR),
            "start {k}: the door still on at {DOOR_BAR} s: {:#?}",
            a.rows
        );
    }
    // (measured 4 of 5, each after the roof had come off too, 23.2 to 33.8 s; the fifth start's roof
    // was knocked off as it walked up and its driver was not reached in 40 s)
    let bitten = runs.iter().filter(|a| a.bitten.is_some()).count();
    assert!(
        bitten >= BITTEN_BAR,
        "bitten in {bitten} of 5 within {BITE_BAR} s"
    );
}

/// The door off, the driver of the caged sedan is gripped through the doorway by a front foot,
/// dragged out through it and killed outside, in most of five starts (D-208's sixth addition; the
/// measure across the sedan, the police car and the wagon is `spiderrip_families` with
/// `TEAR_CASES=sedan,police,wagon TEAR_STARTS=0,1,2,3,4 TEAR_SECS=40`).
#[test]
fn a_driver_is_dragged_out_through_the_doorway_and_killed_outside() {
    const SECS: f32 = 40.0;
    const OUT_BAR: usize = 4;
    const KILLED_BAR: usize = 4;
    // (killed outside: their body lies this far past the car's hull across the ground, m)
    const OUTSIDE: f32 = 0.5;
    let jobs: Vec<Job> = (0..5)
        .map(|k| Box::new(move || tear_run("sedan", k, 2.0, SECS, true, false, true)) as Job)
        .collect();
    let runs = crate::tests::prowl::three_at_a_time(jobs);
    for (k, a) in runs.iter().enumerate() {
        println!(
            "DRAG sedan start {k}: door off {:?}, dead {:?} ({:?} m past the hull); {}",
            a.door_off,
            a.bitten,
            a.died_past,
            a.dragged.iter().map(dragged).collect::<Vec<_>>().join("; ")
        );
    }
    let out = runs
        .iter()
        .filter(|a| a.dragged.iter().any(|d| d.out.is_some()))
        .count();
    let killed = runs
        .iter()
        .filter(|a| a.dragged.iter().any(|d| d.out.is_some()))
        .filter(|a| a.died_past.is_some_and(|p| p > OUTSIDE))
        .count();
    for (k, a) in runs.iter().enumerate() {
        assert_eq!(a.ratings_changed, 0, "start {k}: a rating changed");
    }
    assert!(out >= OUT_BAR, "dragged out in {out} of 5");
    assert!(
        killed >= KILLED_BAR,
        "dragged out and killed outside in {killed} of 5 within {SECS} s"
    );
}

/// A door that holds is given up and the roof is pulled off instead.
#[test]
fn a_door_that_holds_sends_it_for_the_roof() {
    const ROOF_BAR: f32 = 60.0;
    let jobs: Vec<Job> = (1..4)
        .map(|k| Box::new(move || tear_run("sedan", k, 2.0, ROOF_BAR, true, true, true)) as Job)
        .collect();
    let runs = crate::tests::prowl::three_at_a_time(jobs);
    for (k, a) in runs.iter().enumerate() {
        println!(
            "TEAR held door start {}: door off {:?}, roof off {:?}, bitten {:?}; {}",
            k + 1,
            a.door_off,
            a.roof_off,
            a.bitten,
            a.torn.iter().map(kn).collect::<Vec<_>>().join("; ")
        );
    }
    for (k, a) in runs.iter().enumerate() {
        assert!(a.door_off.is_none(), "start {}: the door came off", k + 1);
        assert!(
            a.roof_off.is_some(),
            "start {}: the roof still on at {ROOF_BAR} s: {:#?}",
            k + 1,
            a.rows
        );
    }
}

/// A semi whose door holds is not given up (D-208's ninth addition; the owner, 2026-12-02: "i don't
/// like the idea of giving up"): from its first way past the door to the end or their death, every
/// second it is at one of its ways (a stab, a kick, a club), dragging or stabbing through what it
/// opened, or at a move on them.
#[test]
fn a_semi_whose_door_holds_is_not_given_up() {
    const SECS: f32 = 80.0;
    let jobs: Vec<Job> = (1..4)
        .map(|k| Box::new(move || tear_run("semi", k, 2.0, SECS, true, true, true)) as Job)
        .collect();
    let runs = crate::tests::prowl::three_at_a_time(jobs);
    for (k, a) in runs.iter().enumerate() {
        println!(
            "TEAR held semi start {}: door off {:?}, dead {:?}; {}; {}",
            k + 1,
            a.door_off,
            a.bitten,
            a.dragged.iter().map(dragged).collect::<Vec<_>>().join("; "),
            a.persisted
                .iter()
                .map(persisted)
                .collect::<Vec<_>>()
                .join("; ")
        );
    }
    for (k, a) in runs.iter().enumerate() {
        assert!(a.door_off.is_none(), "start {}: the door came off", k + 1);
        let first = a.rows.iter().position(|r| r.contains(" s: persist "));
        assert!(
            first.is_some() || a.bitten.is_some(),
            "start {}: no way past the held door in {SECS} s: {:#?}",
            k + 1,
            a.rows
        );
        for r in &a.rows[first.unwrap_or(a.rows.len())..] {
            let busy = r.contains(" s: persist ")
                || r.contains(" s: drag ")
                || r.contains(" move Some")
                || r.contains(" player dead ");
            assert!(busy, "start {}: given up: {r}", k + 1);
        }
    }
}

/// A car with nobody in it is left alone: nothing torn off it, never gone for.
#[test]
fn a_car_with_nobody_in_it_is_left_whole() {
    let a = tear_run("sedan", 2, 2.0, 20.0, false, false, false);
    println!(
        "TEAR empty sedan: door off {:?}, roof off {:?}, panels off {} of {}, tears {}, moved {:.2} m",
        a.door_off,
        a.roof_off,
        a.off.0,
        a.off.1,
        a.torn.len(),
        a.moved
    );
    assert!(a.torn.is_empty(), "it went for an empty car's door");
    assert!(a.door_off.is_none() && a.roof_off.is_none() && a.unlatched.is_none());
    assert_eq!(a.off.0, 0, "panels came off an empty car: {:#?}", a.rows);
}

/// One run said in full (`TEAR_CASE` sedan, `TEAR_START` 2, `TEAR_SECS` 40, `TEAR_HELD`,
/// `TEAR_BRAKE` 1).
#[test]
#[ignore]
fn spiderrip_trace() {
    let model: &'static str = Box::leak(
        std::env::var("TEAR_CASE")
            .unwrap_or("sedan".into())
            .into_boxed_str(),
    );
    let num = |k: &str, d: f32| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let a = tear_run(
        model,
        num("TEAR_START", 2.0) as usize,
        num("TEAR_OUT", 2.0),
        num("TEAR_SECS", 40.0),
        true,
        num("TEAR_HELD", 0.0) > 0.5,
        num("TEAR_BRAKE", 1.0) > 0.5,
    );
    for r in &a.rows {
        println!("{r}");
    }
    println!(
        "TEAR {model}: {} unlatched {:?} off {:?}, bitten {:?} ({:?} m past the hull), roof off {:?}, moved {:.2} m, {:.2} ms a step; {}; {}; {}",
        a.door,
        a.unlatched,
        a.door_off,
        a.bitten,
        a.died_past,
        a.roof_off,
        a.moved,
        a.ms,
        a.torn.iter().map(kn).collect::<Vec<_>>().join("; "),
        a.dragged.iter().map(dragged).collect::<Vec<_>>().join("; "),
        a.persisted
            .iter()
            .map(persisted)
            .collect::<Vec<_>>()
            .join("; ")
    );
}

/// Every car family with a door (`TEAR_CASES`, the closed cars by default), three starts each
/// (`TEAR_STARTS`),
/// `TEAR_SECS` (45): when the door came off, when the driver was bitten, the pulls against the
/// ratings.
#[test]
#[ignore]
fn spiderrip_families() {
    let cases: Vec<&'static str> = std::env::var("TEAR_CASES")
        .unwrap_or("sedan,police,wagon,saloon,hatch,mini,muscle,rally,cab,lowrider,roadster,van,dually,pickup,monster,semi,bus,limo,cyber".into())
        .split(',')
        .map(|s| &*Box::leak(s.trim().to_string().into_boxed_str()))
        .collect();
    let secs: f32 = std::env::var("TEAR_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(45.0);
    // (`TEAR_STARTS`, the places: 1, 2 and 3 of the five by default)
    let starts: Vec<usize> = std::env::var("TEAR_STARTS")
        .unwrap_or("1,2,3".into())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    let per = starts.len();
    // (`TEAR_OUT`, how far out from the driver's side it is set down: 2.0 m by default)
    let out: f32 = std::env::var("TEAR_OUT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2.0);
    let mut jobs: Vec<Job> = Vec::new();
    for &m in &cases {
        for &k in &starts {
            jobs.push(Box::new(move || {
                tear_run(m, k, out, secs, true, false, true)
            }));
        }
    }
    let runs = crate::tests::prowl::three_at_a_time(jobs);
    for (n, a) in runs.iter().enumerate() {
        println!(
            "TEAR {} start {}: {} unlatched {:?} off {:?}, bitten {:?} ({:?} m past the hull), roof off {:?}, panels off {} of {}, moved {:.2} m, {:.2} ms a step; {}; {}; {}",
            cases[n / per],
            starts[n % per],
            a.door,
            a.unlatched,
            a.door_off,
            a.bitten,
            a.died_past,
            a.roof_off,
            a.off.0,
            a.off.1,
            a.moved,
            a.ms,
            a.torn.iter().map(kn).collect::<Vec<_>>().join("; "),
            a.dragged.iter().map(dragged).collect::<Vec<_>>().join("; "),
            a.persisted
                .iter()
                .map(persisted)
                .collect::<Vec<_>>()
                .join("; ")
        );
    }
}

/// Each car family's heights over the ground as the tear's scene sets it down (D-208's ninth
/// addition): its roof's top, the door by the driver (its bottom and top), and each pane within reach
/// of the driver's head (its middle's height, its size, whether a body goes through its hole).
#[test]
#[ignore]
fn persist_heights() {
    let cases: Vec<&'static str> = std::env::var("TEAR_CASES")
        .unwrap_or("sedan,police,wagon,saloon,hatch,mini,muscle,rally,cab,lowrider,roadster,van,dually,pickup,monster,semi,bus,limo,cyber".into())
        .split(',')
        .map(|s| &*Box::leak(s.trim().to_string().into_boxed_str()))
        .collect();
    for m in cases {
        let mut g = far_game();
        let slot = car_at(&mut g, m, AT + Vec3::new(0.0, 0.6, 0.0), 0.0);
        for _ in 0..30 {
            g.step();
        }
        g.enter_running(0, slot).expect("in the car");
        for _ in 0..20 {
            g.players[0].input.hb = true;
            g.step();
        }
        let (c, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let ground = g.floor_at(c.x, c.z, c.y);
        let head = g
            .body_points(0)
            .into_iter()
            .max_by(|a, b| a.y.total_cmp(&b.y))
            .unwrap_or(c);
        let roof = g.car_roof(slot, c).and_then(|k| {
            let p = &g.vehs[slot].built.panels[k];
            let spec = g.vehs[slot].file.panels.iter().find(|s| s.id == p.id)?;
            pose(&g.world, p.body).map(|(rp, _)| rp.y + spec.size[1] / 2.0 - ground)
        });
        let door = g
            .car_door(slot, head)
            .and_then(|k| g.door(slot, k))
            .map(|d| (d.c.y - d.half_up - ground, d.c.y + d.half_up - ground));
        let panes: Vec<String> = g
            .panes(slot)
            .iter()
            .filter(|p| p.c.distance(head) < 1.6)
            .map(|p| {
                let id = match p.glass {
                    crate::windows::Glass::Panel(k) => g.vehs[slot].built.panels[k].id.clone(),
                    _ => "hull".into(),
                };
                format!(
                    "{id} {:.2} m up, {:.2} by {:.2}, {:.2} from the head, fits {}",
                    p.c.y - ground,
                    2.0 * p.u.length(),
                    2.0 * p.v.length(),
                    p.c.distance(head),
                    Game::hole_fits(p)
                )
            })
            .collect();
        println!(
            "HEIGHTS {m}: roof top {:?} (low {}), head {:.2}, door {:?}; panes: {}",
            roof,
            g.roof_low(slot),
            head.y - ground,
            door,
            panes.join("; ")
        );
    }
}
