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
/// of five places along it 0.8 m apart, turned 0.3 rad apart about square on, its wait `after` s (0:
/// it goes for the roof at once): when the roof came off (s) and when the driver was bitten, within
/// `secs`, what its pulls came to, and a line a second.
pub(crate) fn pull_run(
    model: &'static str,
    start: usize,
    out: f32,
    after: f32,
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
    g.den.tune.pull_after = after;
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
/// (0..5), `S4_OUT` (2.0) m out, `S4_AFTER` (0) s its wait, `S4_SECS` (40) s; `S4K_*` turn the pull's
/// numbers (`S4K_WAY=0`: round to the nearer end first).
#[test]
#[ignore]
fn spiders4_pull() {
    let num = |k: &str, d: f32| {
        std::env::var(k)
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(d)
    };
    let (out, secs, after) = (
        num("S4_OUT", 2.0),
        num("S4_SECS", 40.0),
        num("S4_AFTER", 0.0),
    );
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
                Box::new(move || pull_run(model, k, out, after, secs, say))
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

// ---------------------------------------------------------------- what D-187's addition holds to

/// D-187's addition (the owner, 2026-11-16: "spiders only need to deliberately pull a roof off if
/// they didn't already unintentionally while climbing on it"): a sedan stopped on the far floor, its
/// hand brake on, someone at its wheel, its roof on; the town's spider set down berserk 2 m out from
/// the driver's side, at five places 0.8 m apart along it and turned 0.3 rad apart, its wait at the
/// car over: it climbs at the roof's middle with its feet stuck, and its legs tear the roof off its
/// seam within `ROOF_BAR` s every time (measured 2.1 to 6.0 s).
#[test]
fn a_roof_left_on_is_pulled_off_on_purpose() {
    const ROOF_BAR: f32 = 12.0;
    type Got = (
        Option<f32>,
        Option<f32>,
        Vec<crate::rip::Ripped>,
        Vec<String>,
    );
    let jobs: Vec<Box<dyn FnOnce() -> Got + Send>> = (0..5)
        .map(|k| {
            Box::new(move || pull_run("sedan", k, 2.0, 0.0, ROOF_BAR, false))
                as Box<dyn FnOnce() -> Got + Send>
        })
        .collect();
    let runs = crate::tests::prowl::three_at_a_time(jobs);
    let times: Vec<Option<f32>> = runs.iter().map(|r| r.0).collect();
    println!("ROOF pulled off on purpose, five starts: {times:?}");
    for (k, (off, _, _, rows)) in runs.iter().enumerate() {
        assert!(
            off.is_some_and(|t| t <= ROOF_BAR),
            "start {k}: the roof still on at {ROOF_BAR} s: {rows:?}"
        );
    }
}

/// What tears a roof, tick by tick (D-187's addition, the coordinator's question): one attack as
/// `attack4` sets it (`S4_CASE` sedan, `S4_START` 3, `S4_WAY` after), from `S4_FROM` s (or when it
/// goes for the roof) until the roof is off or `S4_FOR` (3) s more: each tick the seam's load (its
/// window's average, N and N·m), and for each foot stuck to the roof its leg, how far its tip is
/// off the roof's surface (m, the tibia's radius taken off; under 0 pressed in) and the pull its
/// sticky foot puts on the roof there (outward, `STICK` of the spider's weight, less what a contact
/// pushes back); every part of the spider touching the roof (within `S4_GAP`, 5 mm); what else is
/// within 5 mm of the roof, how hard the chassis and the roof were accelerated, what of the car the
/// spider touches, the loads on the panels next to the roof and what each stuck foot holds.
#[test]
#[ignore]
fn spiders4_tear_trace() {
    let model: &'static str = Box::leak(
        std::env::var("S4_CASE")
            .unwrap_or("sedan".into())
            .into_boxed_str(),
    );
    let start: usize = std::env::var("S4_START")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3);
    let way: &'static str = Box::leak(
        std::env::var("S4_WAY")
            .unwrap_or("after".into())
            .into_boxed_str(),
    );
    let from: Option<f32> = std::env::var("S4_FROM").ok().and_then(|s| s.parse().ok());
    let span: f32 = std::env::var("S4_FOR")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3.0);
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
    let r = g.vehs[slot]
        .built
        .panels
        .iter()
        .position(|p| p.id.starts_with("roof"))
        .expect("a roof");
    let roof = g.vehs[slot].built.panels[r].body;
    let half = g.vehs[slot]
        .file
        .panels
        .iter()
        .find(|p| p.id.starts_with("roof"))
        .map(|p| Vec3::from(p.size) / 2.0)
        .unwrap();
    let b = g.spiders[0].spider.build;
    eprintln!(
        "TEAR {model} {way} start {start}: the roof's seam {:.1} kN, {:.1} kN·m; a stuck foot's pull {:.1} kN; the spider {:.0} kg, its hips' lift {:.0} N·m and knees {:.0} N·m at most",
        g.vehs[slot].built.panels[r].breaks / 1000.0,
        g.vehs[slot].built.panels[r].twist / 1000.0,
        lab::spider_climb::STICK * b.mass() * 9.81 / 1000.0,
        b.mass(),
        b.torques[1],
        b.torques[2]
    );
    let mut began: Option<f32> = None;
    let roof_shape = Shape::new_box(half.into()).expect("the roof's box");
    let chassis = g.vehs[slot].built.chassis;
    let vel = |g: &Game, b: BodyId| {
        g.world.body(b).map_or((Vec3::ZERO, Vec3::ZERO), |b| {
            (
                Vec3::from(b.linear_velocity()),
                Vec3::from(b.angular_velocity()),
            )
        })
    };
    let mut last = (vel(&g, chassis), vel(&g, roof));
    for t in 0..(60.0 / DT) as u64 {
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
        if began.is_none() {
            let go = match from {
                Some(f) => now >= f,
                None => g.spiders[0].rage.rip.is_some(),
            };
            if go {
                began = Some(now);
            }
        }
        let on = g.vehs[slot].built.panels[r].weld.is_some();
        let now_v = (vel(&g, chassis), vel(&g, roof));
        let then_v = last;
        last = now_v;
        if let Some(b0) = began {
            let s = &g.spiders[0];
            let (rp, rq) = pose(&g.world, roof).unwrap_or((Vec3::ZERO, Quat::IDENTITY));
            let feet = s.spider.feet(&g.world);
            let mut stuck = Vec::new();
            for (leg, f) in s.climb.feet.iter().enumerate() {
                if let Some((_, n, body)) = f
                    && *body == roof
                {
                    let l = rq.inverse() * (feet[leg] - rp);
                    let out = (l.abs() - half).max(Vec3::ZERO);
                    let inside = (l.abs() - half).max_element().min(0.0);
                    let gap = out.length() + inside - b.tibia.1;
                    stuck.push(format!(
                        "leg {leg} {gap:+.3} m (way out {:.2},{:.2},{:.2})",
                        n.x, n.y, n.z
                    ));
                }
            }
            let gap: f32 = std::env::var("S4_GAP")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.005);
            let touching: Vec<String> = g
                .spider_touching(0, gap)
                .into_iter()
                .filter(|(_, o)| *o == roof)
                .map(|(p, _)| {
                    let s = &g.spiders[0].spider;
                    if p == s.torso {
                        "cephalothorax".to_string()
                    } else if p == s.abdomen {
                        "abdomen".to_string()
                    } else {
                        let j = s.segments.iter().position(|b| *b == p).unwrap_or(99);
                        format!("leg {} {}", j / 3, ["coxa", "femur", "tibia"][j % 3])
                    }
                })
                .collect();
            // (everything within 5 mm of the roof's box, and how hard the chassis and the roof were
            // accelerated this tick, m/s² and rad/s²)
            let near: Vec<String> = {
                let query = oxijolt::CollideShape::new(&roof_shape, v3(rp), rq.into())
                    .max_separation_distance(0.005);
                let hits = g
                    .world
                    .collide_shape(&query, &QueryFilter::new().exclude_bodies(&[roof]))
                    .unwrap_or_default();
                let mut names: Vec<String> = hits
                    .iter()
                    .map(|h| {
                        let b = h.body;
                        let s = &g.spiders[0].spider;
                        if b == chassis {
                            "chassis".to_string()
                        } else if b == s.torso || b == s.abdomen || s.segments.contains(&b) {
                            "spider".to_string()
                        } else if let Some(p) =
                            g.vehs[slot].built.panels.iter().find(|p| p.body == b)
                        {
                            format!("panel {}", p.id)
                        } else if b == g.ground {
                            "ground".to_string()
                        } else {
                            format!("body {}", b.index())
                        }
                    })
                    .collect();
                names.sort();
                names.dedup();
                names
            };
            let now_v = (vel(&g, chassis), vel(&g, roof));
            let acc = |a: (Vec3, Vec3), b: (Vec3, Vec3)| {
                ((b.0 - a.0).length() / DT, (b.1 - a.1).length() / DT)
            };
            let (ca, cw) = acc(then_v.0, now_v.0);
            let (ra, rw) = acc(then_v.1, now_v.1);
            // (what of the car the spider touches, and the loads on the welds of the panels next to
            // the roof)
            let name = |b: BodyId| -> String {
                if b == chassis {
                    "chassis".to_string()
                } else if let Some(p) = g.vehs[slot].built.panels.iter().find(|p| p.body == b) {
                    p.id.clone()
                } else if b == g.ground {
                    "ground".to_string()
                } else {
                    format!("body {}", b.index())
                }
            };
            let mut on_car: Vec<String> = g
                .spider_touching(0, 0.005)
                .into_iter()
                .map(|(_, o)| name(o))
                .filter(|n| n != "ground")
                .collect();
            on_car.sort();
            on_car.dedup();
            let next: Vec<String> = g.vehs[slot]
                .built
                .panels
                .iter()
                .filter(|p| p.id.starts_with("pillar") || p.id == "windscreen")
                .filter(|p| p.weld.is_some())
                .map(|p| {
                    let l = p.load();
                    format!("{} {:.1} kN {:.1} kN·m", p.id, l.0 / 1000.0, l.1 / 1000.0)
                })
                .collect();
            // (what each stuck foot holds, and how far its tip is from the roof's box)
            let feet_now = g.spiders[0].spider.feet(&g.world);
            let holds: Vec<String> = g.spiders[0]
                .climb
                .feet
                .iter()
                .enumerate()
                .filter_map(|(leg, f)| {
                    let (_, n, b) = (*f)?;
                    let l = rq.inverse() * (feet_now[leg] - rp);
                    let off = (l.abs() - half).max(Vec3::ZERO).length();
                    Some(format!(
                        "leg {leg} on {} (way out {:.1},{:.1},{:.1}; {off:.2} m from the roof)",
                        name(b),
                        n.x,
                        n.y,
                        n.z
                    ))
                })
                .collect();
            eprintln!(
                "TEAR {now:.3} s: within 5 mm of the roof: [{}]; the chassis accelerated {ca:.0} m/s² and {cw:.0} rad/s², the roof {ra:.0} m/s² and {rw:.0} rad/s²; the spider touches [{}]; next to the roof [{}]; its feet hold [{}]",
                near.join(", "),
                on_car.join(", "),
                next.join("; "),
                holds.join("; ")
            );
            let load = g.vehs[slot].built.panels[r].load();
            // (where it stands: its middle's height, how far off the hull and on which side and end
            // of the car, in the car's frame; how many feet stuck to anything)
            let s = &g.spiders[0];
            let (sp, _, _, _) = s.spider.torso_state(&g.world);
            let (cp, cq) =
                pose(&g.world, g.vehs[slot].built.chassis).unwrap_or((Vec3::ZERO, Quat::IDENTITY));
            let lc = cq.inverse() * (sp - cp);
            eprintln!(
                "TEAR {:.3} s: roof {}, the seam's load {:.1} kN {:.1} kN·m; stuck to the roof: [{}]; touching it: [{}]; pull {:?}, poised {}; its middle {:.2} m up, {:.2} m off the hull, at ({:.2} across, {:.2} along) the car, {} feet stuck",
                now,
                if on { "on" } else { "OFF" },
                load.0 / 1000.0,
                load.1 / 1000.0,
                stuck.join("; "),
                touching.join(", "),
                s.rage.rip.map(|r| r.phase),
                s.poise.is_some(),
                sp.y - AT.y,
                g.off_car(slot, sp),
                lc.x,
                lc.z,
                s.climb.stuck
            );
            if !on || now > b0 + span {
                break;
            }
        }
    }
}
