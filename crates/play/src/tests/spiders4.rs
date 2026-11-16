//! Spiders, stage 4 (D-187's addition): the roof pulled off on purpose when the climbing did not
//! tear it off; the climb onto walls learned (`lab::spider_wall`).
//!
//!     cargo test -p play --release spiders4_ -- --ignored --nocapture

use super::*;
use crate::spider::tests::{AT, far_game};
use crate::tests::spiders3::{berserk_at, car_at};

/// What one attack on a driven car came to (D-187's addition): when it was bitten, when the spider
/// first came within `rage::ON_IT` of the car, when it went for the roof on purpose, when the roof
/// came off and how (`by_pull`: after it went for it), the most the seam carried while on, its
/// windows broken and panels off, and what each pull came to.
#[derive(Clone, Debug, Default)]
pub(crate) struct Attack4 {
    pub(crate) bitten: Option<f32>,
    pub(crate) at_car: Option<f32>,
    pub(crate) pulled: Option<f32>,
    pub(crate) roof_off: Option<f32>,
    pub(crate) roof_most: (f32, f32),
    pub(crate) roof_rating: (f32, f32),
    pub(crate) broken: usize,
    pub(crate) off: (usize, usize),
    pub(crate) ripped: Vec<crate::rip::Ripped>,
}

/// One berserk attack as D-182's `attack_run` set it (on the far floor `model` with someone at its
/// wheel comes past the spider 12 m off at 20 km/h, braking at 4 s and its hand brake on from 7 s; the
/// spider at one of five places along the car's way, turned differently; `secs`). `way`: `before`,
/// the spider as D-187 left it (no deliberate pull); `after`, as the den has it now (the pull after
/// `rip::PULL_AFTER` s at the car); `held`, as the den has it with the roof's seam unbreakable until
/// the pull begins and its rating then (a roof that survived the climbing, for what the pull does
/// to one).
pub(crate) fn attack4(model: &'static str, start: usize, way: &str, secs: f32) -> Attack4 {
    let mut g = far_game();
    g.den.tune.rip = way != "before";
    let slot = car_at(&mut g, model, AT + Vec3::new(-12.0, 0.6, -30.0), 0.0);
    let k = start as f32 - 2.0;
    g.spawn_spider(
        AT + Vec3::new(0.0, 0.0, k * 4.0),
        -std::f32::consts::FRAC_PI_2 + k * 0.6,
    )
    .expect("a spider");
    for _ in 0..30 {
        g.step();
    }
    g.enter_running(0, slot).expect("in the car");
    crate::tests::crash::launch(&mut g, slot, Vec3::Z * 20.0 / 3.6);
    let roof = g.vehs[slot]
        .built
        .panels
        .iter()
        .position(|p| p.id.starts_with("roof"));
    let rating = roof.map_or((0.0, 0.0), |r| {
        (
            g.vehs[slot].built.panels[r].breaks,
            g.vehs[slot].built.panels[r].twist,
        )
    });
    let held = way == "held";
    if held && let Some(r) = roof {
        g.vehs[slot].built.panels[r].breaks = f32::INFINITY;
        g.vehs[slot].built.panels[r].twist = f32::INFINITY;
    }
    let mut a = Attack4 {
        roof_rating: rating,
        ..Attack4::default()
    };
    for t in 0..(secs / DT) as u64 {
        let p = &mut g.players[0];
        p.input.f = if t < (4.0 / DT) as u64 {
            0.35
        } else if t < (7.0 / DT) as u64 {
            -1.0
        } else {
            0.0
        };
        p.input.hb = t >= (7.0 / DT) as u64;
        g.step();
        g.events.clear();
        let now = (t + 1) as f32 * DT;
        let r = &g.spiders[0].rage;
        if a.at_car.is_none() && r.at_car.is_some_and(|c| c.0 == slot) {
            a.at_car = Some(now);
        }
        if a.pulled.is_none() && r.rip.is_some() {
            a.pulled = Some(now);
            // (the roof survived the climbing: its seam as rated from here)
            if held && let Some(r) = roof {
                g.vehs[slot].built.panels[r].breaks = rating.0;
                g.vehs[slot].built.panels[r].twist = rating.1;
            }
        }
        if let Some(r) = roof {
            let p = &g.vehs[slot].built.panels[r];
            if p.weld.is_some() {
                let l = p.load();
                a.roof_most = (a.roof_most.0.max(l.0), a.roof_most.1.max(l.1));
            } else if a.roof_off.is_none() {
                a.roof_off = Some(now);
            }
        }
        if matches!(g.players[0].mode, Mode::Dead { .. }) {
            a.bitten = Some(now);
            break;
        }
    }
    let v = &g.vehs[slot];
    let on = v.built.panels.iter().filter(|p| p.weld.is_some()).count();
    a.broken = g.panes(slot).iter().filter(|p| !p.whole).count();
    a.off = (v.built.panels.len() - on, v.built.panels.len());
    a.ripped = g.spiders[0].rage.ripped.clone();
    a
}

fn list(k: &str, d: &str) -> Vec<&'static str> {
    std::env::var(k)
        .unwrap_or(d.into())
        .split(',')
        .map(|m| &*Box::leak(m.trim().to_string().into_boxed_str()))
        .collect()
}

/// Kill rates and roofs, before and after the deliberate pull (D-187's addition): `S4_CASES`
/// (sedan,mini,wagon), five starts each, `S4_SECS` (60) s, `S4_WAYS` (before,after,held; above).
#[test]
#[ignore]
fn spiders4_kill_rates() {
    let secs: f32 = std::env::var("S4_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60.0);
    let starts: Vec<usize> = std::env::var("S4_STARTS")
        .unwrap_or("0,1,2,3,4".into())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    for model in list("S4_CASES", "sedan,mini,wagon") {
        for way in list("S4_WAYS", "before,after,held") {
            let jobs: Vec<Box<dyn FnOnce() -> Attack4 + Send>> = starts
                .iter()
                .map(|&k| {
                    Box::new(move || attack4(model, k, way, secs))
                        as Box<dyn FnOnce() -> Attack4 + Send>
                })
                .collect();
            let runs = crate::tests::prowl::three_at_a_time(jobs);
            let t = |x: Option<f32>| x.map_or("-".to_string(), |s| format!("{s:.1} s"));
            for (k, a) in starts.iter().zip(&runs) {
                eprintln!(
                    "KILL4 {model} {way} start {k}: {}; at the car {}, went for the roof {}, roof {} (its seam {:.1} kN, {:.1} kN·m; it carried {:.1} kN, {:.1} kN·m at most while on); windows broken {}, panels off {} of {}; pulls {:?}",
                    a.bitten
                        .map_or(format!("alive at {secs:.0} s"), |t| format!(
                            "bitten at {t:.1} s"
                        )),
                    t(a.at_car),
                    t(a.pulled),
                    a.roof_off
                        .map_or("on".to_string(), |t| format!("off at {t:.1} s")),
                    a.roof_rating.0 / 1000.0,
                    a.roof_rating.1 / 1000.0,
                    a.roof_most.0 / 1000.0,
                    a.roof_most.1 / 1000.0,
                    a.broken,
                    a.off.0,
                    a.off.1,
                    a.ripped
                        .iter()
                        .map(|r| format!(
                            "{} after {:.1} s and {} pulls, {:.1} kN {:.1} kN·m",
                            if r.off { "off" } else { "held" },
                            r.secs,
                            r.tries,
                            r.most.0 / 1000.0,
                            r.most.1 / 1000.0
                        ))
                        .collect::<Vec<_>>()
                );
            }
            let kills: Vec<f32> = runs.iter().filter_map(|a| a.bitten).collect();
            let roofs = runs.iter().filter(|a| a.roof_off.is_some()).count();
            let went = runs.iter().filter(|a| a.pulled.is_some()).count();
            let by_pull = runs
                .iter()
                .filter(|a| a.pulled.is_some_and(|p| a.roof_off.is_some_and(|o| o >= p)))
                .count();
            let at: Vec<f32> = runs.iter().filter_map(|a| a.at_car).collect();
            eprintln!(
                "KILLS4 {model} {way}: bitten {} of {} at {kills:?} s; roof off in {roofs}; went for the roof in {went}, off after it went in {by_pull}; at the car at {at:?} s",
                kills.len(),
                runs.len()
            );
        }
    }
}

/// The deliberate pull alone (D-187's addition): on the far floor `model` stopped, its hand brake on,
/// someone at its wheel; the town's spider set down berserk `out` m out from the driver's side at one
/// of five places along it 0.8 m apart, turned 0.3 rad apart about square on, its wait already over
/// (`S4K_AFTER`, 0 here unless set): when the roof came off (s) and when the driver was bitten, within
/// `secs`, what its pulls came to, and a line a second.
pub(crate) fn pull_run(
    model: &'static str,
    start: usize,
    out: f32,
    secs: f32,
    say: bool,
) -> (
    Option<f32>,
    Option<f32>,
    Vec<crate::rip::Ripped>,
    Vec<String>,
) {
    let mut g = far_game();
    g.den.tune.rip = true;
    let slot = car_at(&mut g, model, AT + Vec3::new(0.0, 0.6, 0.0), 0.0);
    for _ in 0..30 {
        g.step();
    }
    g.enter_running(0, slot).expect("in the car");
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
        g.players[0].input.hb = true;
        g.step();
    }
    berserk_at(&mut g, 0, slot);
    let roof = g.vehs[slot]
        .built
        .panels
        .iter()
        .position(|p| p.id.starts_with("roof"));
    let (mut off, mut bitten) = (None, None);
    let mut rows = Vec::new();
    for t in 0..(secs / DT) as u64 {
        g.players[0].input.hb = true;
        g.step();
        g.events.clear();
        let now = (t + 1) as f32 * DT;
        if off.is_none() && roof.is_some_and(|r| g.vehs[slot].built.panels[r].weld.is_none()) {
            off = Some(now);
        }
        if matches!(g.players[0].mode, Mode::Dead { .. }) {
            bitten = Some(now);
        }
        if t % 60 == 59 || bitten.is_some() {
            let s = &g.spiders[0];
            let (p, rot, _, _) = s.spider.torso_state(&g.world);
            let on_roof = roof.map_or(0, |r| {
                let b = g.vehs[slot].built.panels[r].body;
                s.climb.feet.iter().flatten().filter(|f| f.2 == b).count()
            });
            let load = roof.map_or((0.0, 0.0), |r| {
                let l = g.vehs[slot].built.panels[r].load();
                (l.0, l.1)
            });
            let line = format!(
                "{now:.0} s: pull {:?}, middle {:.2} m up, {:.2} m off the hull, its back's up {:.2}, {} feet stuck ({on_roof} on the roof), poised {}, the seam carrying {:.1} kN {:.1} kN·m, roof {}; car: {}",
                s.rage.rip.map(|r| (r.phase, r.tries)),
                p.y - AT.y,
                g.off_car(slot, p),
                (rot * Vec3::Y).y,
                s.climb.stuck,
                s.poise.is_some(),
                load.0 / 1000.0,
                load.1 / 1000.0,
                if off.is_some() { "off" } else { "on" },
                crate::tests::spiders2::car_state(&g, slot)
            );
            if say {
                eprintln!("PULL {model} {start}: {line}");
            }
            rows.push(line);
        }
        if bitten.is_some() {
            break;
        }
    }
    (off, bitten, g.spiders[0].rage.ripped.clone(), rows)
}

/// The deliberate pull measured alone (D-187's addition): `S4_CASES` (sedan,mini,wagon), `S4_STARTS`
/// (0..5), `S4_OUT` (2.0) m out, `S4_SECS` (40) s; `S4K_*` turn the pull's numbers.
#[test]
#[ignore]
fn spiders4_pull() {
    if std::env::var("S4K_AFTER").is_err() {
        // SAFETY: tests that read it run in this process alone (an ignored measure, run by name).
        unsafe { std::env::set_var("S4K_AFTER", "0") };
    }
    let num = |k: &str, d: f32| {
        std::env::var(k)
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(d)
    };
    let (out, secs) = (num("S4_OUT", 2.0), num("S4_SECS", 40.0));
    let say = std::env::var("S4_SAY").is_ok();
    let starts: Vec<usize> = std::env::var("S4_STARTS")
        .unwrap_or("0,1,2,3,4".into())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    for model in list("S4_CASES", "sedan,mini,wagon") {
        type Got = (
            Option<f32>,
            Option<f32>,
            Vec<crate::rip::Ripped>,
            Vec<String>,
        );
        let jobs: Vec<Box<dyn FnOnce() -> Got + Send>> = starts
            .iter()
            .map(|&k| {
                Box::new(move || pull_run(model, k, out, secs, say))
                    as Box<dyn FnOnce() -> Got + Send>
            })
            .collect();
        let runs = crate::tests::prowl::three_at_a_time(jobs);
        let mut n_off = 0;
        for (k, (off, bitten, ripped, rows)) in starts.iter().zip(&runs) {
            if off.is_some() {
                n_off += 1;
            }
            eprintln!(
                "PULLS {model} start {k}: roof {}, {}; pulls {:?}; last: {}",
                off.map_or("on".to_string(), |t| format!("off at {t:.1} s")),
                bitten.map_or("not bitten".to_string(), |t| format!("bitten at {t:.1} s")),
                ripped
                    .iter()
                    .map(|r| format!(
                        "{} after {:.1} s, {} pulls, {:.1} kN {:.1} kN·m",
                        if r.off { "off" } else { "held" },
                        r.secs,
                        r.tries,
                        r.most.0 / 1000.0,
                        r.most.1 / 1000.0
                    ))
                    .collect::<Vec<_>>(),
                rows.last().map_or("", |s| s.as_str())
            );
        }
        eprintln!("PULLS {model}: roof off in {n_off} of {}", runs.len());
    }
}
