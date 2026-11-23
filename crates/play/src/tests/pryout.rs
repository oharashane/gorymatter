//! Prying your way out of a wrecked car (D-196): measures and tests.

use super::*;
use crate::seats::Car;
use crate::tests::crash::{What, set_up};
use gmat::vehicle::Mount;

/// Every body of car `slot` and whoever sits in it set moving as one rigid thing: `v` at the
/// chassis's centre and turning at `w` about it.
pub(super) fn spin_launch(g: &mut Game, slot: usize, v: Vec3, w: Vec3) {
    let veh = &g.vehs[slot];
    let c = pose(&g.world, veh.built.chassis).unwrap().0;
    let bodies: Vec<BodyId> = std::iter::once(veh.built.chassis)
        .chain(veh.built.panels.iter().map(|p| p.body))
        .chain(veh.seat.as_ref().map(|s| s.body))
        .chain(
            g.riders
                .iter()
                .filter(|r| r.car == Car::Jolt(slot))
                .filter_map(|r| r.seat.as_ref().map(|s| s.body)),
        )
        .collect();
    for b in bodies {
        let p = pose(&g.world, b).map(|p| p.0).unwrap_or(c);
        if let Ok(mut b) = g.world.body_mut(b) {
            b.activate();
            let _ = b.set_linear_velocity((v + w.cross(p - c)).into());
            let _ = b.set_angular_velocity(w.into());
        }
    }
}

/// How a car's doors, glass and roof stand.
pub(super) fn doors_line(g: &Game, slot: usize) -> String {
    let v = &g.vehs[slot];
    let mut out = Vec::new();
    for (i, p) in v.built.panels.iter().enumerate() {
        if !(p.id.starts_with("door") || p.id.starts_with("wind") || p.id == "roof") {
            continue;
        }
        let state = match (p.weld, p.latch.is_some()) {
            (None, _) => "off".to_string(),
            (Some(Mount::Weld(_)), true) => format!(
                "latched (load {:.0}%)",
                p.latch_load().map_or(0.0, |(l, b)| 100.0 * l / b)
            ),
            (Some(Mount::Weld(_)), false) => "on".to_string(),
            (Some(Mount::Hinge(_)), _) => format!(
                "on its hinge {:.0}°",
                p.hinge_angle(&g.world).unwrap_or(0.0).to_degrees()
            ),
            _ => "other".into(),
        };
        out.push(format!("{}[{i}] {state}", p.id));
    }
    out.join(", ")
}

/// The chassis's up against the world's (1 upright, -1 on its roof).
pub(super) fn up_of(g: &Game, slot: usize) -> f32 {
    let r = pose(&g.world, g.vehs[slot].built.chassis).unwrap().1;
    (r * Vec3::Y).y
}

/// A rollover measured: the car launched, settled, then each door that is still latched opened
/// by its motor as E would, and its gap after a second (its length times the sine of its angle).
fn roll_measure(model: &str, how: &str) -> String {
    let (mut g, slot) = set_up(model, What::Brake, false);
    let mut peak = vec![0.0f32; g.vehs[slot].built.panels.len()];
    match how {
        "flip" => spin_launch(
            &mut g,
            slot,
            Vec3::new(0.0, 5.0, 0.0),
            Vec3::new(0.0, 0.0, 3.4),
        ),
        "flip_fast" => spin_launch(
            &mut g,
            slot,
            Vec3::new(-6.0, 4.0, 0.0),
            Vec3::new(0.0, 0.0, 6.0),
        ),
        "roll_side" => spin_launch(
            &mut g,
            slot,
            Vec3::new(0.0, 3.0, 0.0),
            Vec3::new(0.0, 0.0, 2.2),
        ),
        "drop_roof" => spin_launch(
            &mut g,
            slot,
            Vec3::new(0.0, 7.0, 0.0),
            Vec3::new(0.0, 0.0, 2.3),
        ),
        _ => {}
    }
    for _ in 0..300 {
        g.step();
        for (i, p) in g.vehs[slot].built.panels.iter().enumerate() {
            if let Some((l, b)) = p.latch_load() {
                peak[i] = peak[i].max(l / b);
            }
        }
    }
    let up = up_of(&g, slot);
    let before = doors_line(&g, slot);
    let peaks: Vec<String> = g.vehs[slot]
        .built
        .panels
        .iter()
        .enumerate()
        .filter(|(_, p)| p.id.starts_with("door"))
        .map(|(i, p)| format!("{} {:.0}%", p.id, 100.0 * peak[i]))
        .collect();
    let mut gaps = Vec::new();
    let doors: Vec<usize> = (0..g.vehs[slot].built.panels.len())
        .filter(|&i| g.vehs[slot].built.panels[i].id.starts_with("door"))
        .collect();
    for &i in &doors {
        let opened = g.open_door(slot, i, None);
        gaps.push((i, opened));
    }
    for _ in 0..60 {
        g.step();
    }
    let gap_line: Vec<String> = gaps
        .iter()
        .map(|&(i, opened)| {
            let p = &g.vehs[slot].built.panels[i];
            let a = p.hinge_angle(&g.world).unwrap_or(0.0);
            format!(
                "{} {} {:.0}° gap {:.2} m",
                p.id,
                if opened { "opened" } else { "not opened" },
                a.to_degrees(),
                p.half.z * 2.0 * a.abs().sin()
            )
        })
        .collect();
    format!(
        "{model} {how}: up {up:+.2}, mode {}\n  after: {before}\n  latch peaks: {}\n  E: {}",
        match g.players[0].mode {
            Mode::Drive { .. } => "at the wheel",
            Mode::Thrown { .. } => "thrown",
            Mode::Dead { .. } => "dead",
            Mode::Walk => "on foot",
            _ => "other",
        },
        peaks.join(", "),
        gap_line.join(", ")
    )
}

#[test]
#[ignore = "a measure: cargo test -p play --release pryout_rolls -- --ignored --nocapture"]
fn pryout_rolls() {
    let models = std::env::var("PRY_MODELS").unwrap_or("sedan".into());
    for m in models.split(',') {
        for how in ["flip", "flip_fast", "roll_side", "drop_roof"] {
            println!("{}", roll_measure(m, how));
        }
    }
}

/// The doors of car `slot`: each one's id, whether it is on, latched and jammed.
pub(super) fn doors_of(g: &Game, slot: usize) -> Vec<(String, bool, bool, bool)> {
    g.vehs[slot]
        .built
        .panels
        .iter()
        .filter(|p| p.id.starts_with("door"))
        .map(|p| {
            (
                p.id.clone(),
                p.weld.is_some(),
                p.latch.is_some(),
                p.jammed(),
            )
        })
        .collect()
}

/// A roll: `model` with its driver launched up at `up` m/s turning `w` rad/s about its length and
/// moving `side` m/s to its right, 5 s to settle.
pub(super) fn rolled(model: &str, up: f32, w: f32, side: f32) -> (Game, usize) {
    let (mut g, slot) = set_up(model, What::Brake, false);
    spin_launch(
        &mut g,
        slot,
        Vec3::new(-side, up, 0.0),
        Vec3::new(0.0, 0.0, w),
    );
    for _ in 0..300 {
        g.step();
    }
    (g, slot)
}

#[test]
#[ignore = "a measure: cargo test -p play --release pryout_sweep -- --ignored --nocapture"]
fn pryout_sweep() {
    let models = std::env::var("PRY_MODELS").unwrap_or("sedan,police,saloon,wagon,hatch".into());
    for m in models.split(',') {
        let sides: Vec<f32> = std::env::var("PRY_SIDES").ok().map_or(vec![0.0], |v| {
            v.split(',').filter_map(|x| x.parse().ok()).collect()
        });
        let ups: Vec<f32> = std::env::var("PRY_UPS")
            .ok()
            .map_or(vec![2.0, 3.0, 4.0, 5.0], |v| {
                v.split(',').filter_map(|x| x.parse().ok()).collect()
            });
        let ws: Vec<f32> = std::env::var("PRY_WS")
            .ok()
            .map_or(vec![1.6, 2.2, 2.8, 3.4], |v| {
                v.split(',').filter_map(|x| x.parse().ok()).collect()
            });
        for &side in &sides {
            for &up in &ups {
                for &w in &ws {
                    let (mut g, slot) = rolled(m, up, w, side);
                    let roof = g.vehs[slot]
                        .built
                        .panels
                        .iter()
                        .any(|p| p.id == "roof" && p.weld.is_some());
                    let d = doors_of(&g, slot);
                    let jams = d.iter().filter(|x| x.3).count();
                    if !roof || jams == 0 {
                        continue;
                    }
                    let stuck = g.try_to_get_out(0);
                    println!(
                        "{m} side {side} up {up} w {w}: up {:+.2} roof {} doors {:?} jammed {jams} at the wheel {} stuck {stuck}",
                        up_of(&g, slot),
                        if roof { "on" } else { "off" },
                        d.iter()
                            .map(|x| format!(
                                "{}{}{}",
                                x.0,
                                if !x.1 {
                                    " off"
                                } else if x.3 {
                                    " jammed"
                                } else if x.2 {
                                    " latched"
                                } else {
                                    " hinge"
                                },
                                ""
                            ))
                            .collect::<Vec<_>>(),
                        matches!(g.players[0].mode, Mode::Drive { .. }),
                    );
                }
            }
        }
    }
}

/// A parked `model` (the far floor, its engine running) with player 0 at its wheel carrying the
/// wand (`wand`) or not, both its doors jammed (as a crash jams them, `PanelBody::jam`), and the
/// getting out tried: stuck.
pub(super) fn stuck_in(model: &str) -> (Game, usize) {
    stuck_with(model, true)
}

pub(super) fn stuck_with(model: &str, wand: bool) -> (Game, usize) {
    let (mut g, slot) = set_up(model, What::Brake, false);
    if wand {
        g.give_wand(0, Tool::Beam);
        g.players[0].slot = 1;
        g.players[0].wand = None;
    }
    for p in g.vehs[slot].built.panels.iter_mut() {
        if p.id.starts_with("door") {
            p.jam();
        }
    }
    assert!(
        g.try_to_get_out(0),
        "the getting out finds every door jammed"
    );
    assert!(g.is_stuck(0));
    (g, slot)
}

/// Player 0, stuck at the wheel, looking at `at` (the look from the seat the page sends).
pub(super) fn look_at(g: &mut Game, slot: usize, at: Vec3) {
    let seat = g.vehs[slot].seat.as_ref().unwrap().body;
    let (c, r) = pose(&g.world, seat).unwrap();
    let eye = c + r * crate::seats::eye_on_seat(g.vehs[slot].model);
    let d = r.inverse() * (at - eye).normalize();
    g.players[0].input.look = [d.x.atan2(d.z), d.y.clamp(-1.0, 1.0).asin()];
}

/// Player 0's tap of the wand at `at` (pressed 4 ticks, let go), then `after` ticks.
pub(super) fn tap_at(g: &mut Game, slot: usize, at: Vec3, after: usize) {
    look_at(g, slot, at);
    g.players[0].input.grab = true;
    for _ in 0..4 {
        g.step();
    }
    g.players[0].input.grab = false;
    for _ in 0..after {
        look_at(g, slot, at);
        g.step();
    }
}

/// Q pressed, then the crawl's time and a little: whether player 0 is on foot outside the car
/// (their feet beyond its outline), and how many ticks they took.
pub(super) fn q_and_out(g: &mut Game, slot: usize) -> (bool, u64) {
    g.players[0].input.quits += 1;
    let from = g.tick;
    for _ in 0..(crate::pryout::CRAWL_TICKS + 30) {
        g.step();
        if g.players[0].mode == Mode::Walk {
            break;
        }
    }
    let took = g.tick - from;
    if g.players[0].mode != Mode::Walk {
        return (false, took);
    }
    let c = g.world.character(g.players[0].character.unwrap()).unwrap();
    let feet = Vec3::from(c.position());
    let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let local = cr.inverse() * (feet - cp);
    let (lo, hi) = g.vehs[slot].bounds;
    let inside = local.x > lo.x && local.x < hi.x && local.z > lo.z && local.z < hi.z;
    (!inside, took)
}

/// Car `slot`'s panel by id: its index.
pub(super) fn panel(g: &Game, slot: usize, id: &str) -> usize {
    g.vehs[slot]
        .built
        .panels
        .iter()
        .position(|p| p.id == id)
        .unwrap()
}

/// A point of panel `i` of car `slot`, in the panel's frame.
pub(super) fn on_panel(g: &Game, slot: usize, i: usize, local: Vec3) -> Vec3 {
    let (p, r) = pose(&g.world, g.vehs[slot].built.panels[i].body).unwrap();
    p + r * local
}

/// D-196: stuck, the car is no longer driven (W held, it stays), your own wand is out in your hand
/// (it was on 1, the hands), and nothing gets them out while every door is jammed; Q only strains.
#[test]
fn stuck_lets_go_of_the_wheel_and_takes_out_your_wand() {
    let (mut g, slot) = stuck_in("sedan");
    assert!(g.players[0].has_wand, "the wand is out");
    assert!(
        g.players[0].wand == Some(Tool::Beam),
        "the gravity wand in hand"
    );
    assert_eq!(g.players[0].slot, 3, "on the gravity wand's key");
    let at = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
    g.players[0].input.f = 1.0;
    for _ in 0..120 {
        g.step();
    }
    let moved = pose(&g.world, g.vehs[slot].built.chassis)
        .unwrap()
        .0
        .distance(at);
    g.players[0].input.f = 0.0;
    println!("stuck: W held 2 s, the car moved {moved:.3} m");
    assert!(
        moved < 0.2,
        "the car is not driven while stuck ({moved:.3} m)"
    );
    let (out, _) = q_and_out(&mut g, slot);
    assert!(
        !out && g.is_stuck(0),
        "Q with every way shut leaves you stuck"
    );
}

/// D-196: taps of the wand crack the windscreen and break it (D-101's blow count); Q then crawls out
/// through it, on foot clear of the car after the crawl, the lent wand taken back.
#[test]
fn the_windscreen_blasted_out_and_crawled_through() {
    let (mut g, slot) = stuck_in("sedan");
    let w = panel(&g, slot, "windscreen");
    let mut taps = 0;
    while g.vehs[slot].built.panels[w].weld.is_some() && taps < 12 {
        let at = on_panel(&g, slot, w, Vec3::new(0.2, 0.0, 0.0));
        tap_at(&mut g, slot, at, 20);
        taps += 1;
    }
    println!("windscreen: broken after {taps} taps");
    assert!(
        g.vehs[slot].built.panels[w].weld.is_none(),
        "the windscreen breaks"
    );
    let (out, took) = q_and_out(&mut g, slot);
    println!("windscreen: out after {took} ticks");
    assert!(out, "crawled out through the windscreen");
    assert!(
        !g.is_stuck(0) && g.players[0].has_wand,
        "out, with your own wand"
    );
}

/// D-196: taps on a jammed door spring its latch and then take it off its hinges; Q crawls out
/// through the doorway.
#[test]
fn a_jammed_door_blasted_off_its_hinges() {
    let (mut g, slot) = stuck_in("sedan");
    let d = panel(&g, slot, "door_l");
    let mut taps = 0;
    let mut sprung = None;
    while g.vehs[slot].built.panels[d].weld.is_some() && taps < 12 {
        let at = on_panel(&g, slot, d, Vec3::new(0.0, 0.1, -0.3));
        tap_at(&mut g, slot, at, 20);
        taps += 1;
        if sprung.is_none() && g.vehs[slot].built.panels[d].latch.is_none() {
            sprung = Some(taps);
        }
    }
    println!("door: latch sprung after {sprung:?} taps, off after {taps}");
    assert_eq!(sprung, Some(crate::pryout::JAM_BLOWS));
    assert!(
        g.vehs[slot].built.panels[d].weld.is_none(),
        "the door is off"
    );
    let (out, took) = q_and_out(&mut g, slot);
    println!("door: out after {took} ticks");
    assert!(out, "crawled out through the doorway");
}

/// D-196: the grab on the roof tears its seam and folds it back about its far edge, paced by the
/// metal; once its free edge is clear enough Q climbs out over it.
#[test]
fn the_roof_bent_back_and_climbed_over() {
    let (mut g, slot) = stuck_in("sedan");
    let r = panel(&g, slot, "roof");
    let grab = on_panel(&g, slot, r, Vec3::new(0.0, -0.03, 0.7));
    look_at(&mut g, slot, grab);
    g.players[0].input.grab = true;
    let from = g.tick;
    let mut seam = None;
    let mut open = None;
    for t in 0..600u64 {
        // (looking up and back as it folds: at the point above the roof's back edge)
        let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let aim = cp + cr * Vec3::new(0.0, 2.6, -0.4);
        if t > 20 {
            look_at(&mut g, slot, aim);
        }
        g.step();
        if std::env::var("PRY_TRACE").is_ok() {
            let p = &g.vehs[slot].built.panels[r];
            println!(
                "t {t} mode {} angle {:?} gap {:?} folds {:?}",
                matches!(g.players[0].mode, Mode::Drive { .. }),
                p.hinge_angle(&g.world).map(f32::to_degrees),
                g.roof_gap(slot, r),
                g.pry.folds.first().map(|f| f.reach)
            );
            if !matches!(g.players[0].mode, Mode::Drive { .. }) {
                break;
            }
        }
        if g.vehs[slot].seat.is_none() {
            panic!("thrown from the seat at {t}");
        }
        let p = &g.vehs[slot].built.panels[r];
        if seam.is_none() && matches!(p.weld, Some(gmat::vehicle::Mount::Hinge(_))) {
            seam = Some(g.tick - from);
        }
        if let Some(gap) = g.roof_gap(slot, r)
            && gap >= crate::pryout::ROOF_GAP + 0.1
            && open.is_none()
        {
            open = Some(g.tick - from);
            break;
        }
    }
    g.players[0].input.grab = false;
    for _ in 0..30 {
        g.step();
    }
    let gap = g.roof_gap(slot, r);
    println!(
        "roof: seam torn after {seam:?} ticks, its edge 0.65 m up after {open:?} ticks, {:.2} m half a second after let go, on {}",
        gap.unwrap_or(0.0),
        g.vehs[slot].built.panels[r].weld.is_some()
    );
    assert!(
        seam.is_some() && open.is_some(),
        "the roof folds back far enough"
    );
    assert!(
        g.vehs[slot].built.panels[r].weld.is_some(),
        "folded, not torn off"
    );
    let (out, took) = q_and_out(&mut g, slot);
    println!("roof: out after {took} ticks");
    assert!(out, "climbed out over the roof");
}

/// D-196: a car that can be got out of normally never goes stuck: a parked sedan, and one rolled
/// gently onto its side and back (its latches loaded under the jam).
#[test]
fn a_car_you_can_get_out_of_never_goes_stuck() {
    let (mut g, _) = set_up("sedan", What::Brake, false);
    assert!(!g.try_to_get_out(0), "the parked sedan lets you out");
    let (mut g, slot) = rolled("sedan", 3.0, 2.2, 0.0);
    println!("gentle roll: {:?}", doors_of(&g, slot));
    assert!(!g.try_to_get_out(0), "the gently rolled sedan lets you out");
    assert!(!g.is_stuck(0));
}

/// D-196: a sedan rolled onto its side keeps its roof; the door under it is jammed (its latch loaded
/// past `JAM_SHARE` and held) and the one over it, pushed up by E's motor against its weight, opens
/// too little, so the getting out leaves its driver stuck; taps take the door over it off its hinges
/// and they crawl out through the doorway, up out of the car and down beside it.
#[test]
#[ignore = "owner 2026-11-22: trapped in a wreck is an edge case, later; see D-202"]
fn a_rolled_car_with_jammed_doors_is_stuck() {
    let (mut g, slot) = rolled("sedan", 4.0, 2.8, 0.0);
    g.give_wand(0, Tool::Beam);
    let roof = g.vehs[slot]
        .built
        .panels
        .iter()
        .any(|p| p.id == "roof" && p.weld.is_some());
    let d = doors_of(&g, slot);
    println!(
        "rolled: up {:+.2}, roof on {roof}, doors {d:?}",
        up_of(&g, slot)
    );
    assert!(roof, "the roll keeps its roof");
    assert!(d.iter().any(|x| x.3), "a door is jammed");
    assert!(g.try_to_get_out(0), "no door lets the driver out");
    assert!(g.is_stuck(0));
    // the door over it (the one under it, jammed or not, opens onto the ground) blasted off
    let j = (0..g.vehs[slot].built.panels.len())
        .filter(|&i| g.vehs[slot].built.panels[i].id.starts_with("door"))
        .max_by(|&a, &b| {
            let y = |i: usize| g.opening(slot, i).unwrap().0.y;
            y(a).total_cmp(&y(b))
        })
        .unwrap();
    println!(
        "rolled: the door over it {}, jammed {}",
        g.vehs[slot].built.panels[j].id,
        g.vehs[slot].built.panels[j].jammed()
    );
    let mut taps = 0;
    while g.vehs[slot].built.panels[j].weld.is_some() && taps < 12 {
        let at = on_panel(&g, slot, j, Vec3::new(0.0, 0.1, -0.3));
        tap_at(&mut g, slot, at, 20);
        taps += 1;
    }
    println!("rolled: the door over it off after {taps} taps");
    assert!(g.vehs[slot].built.panels[j].weld.is_none());
    println!("rolled: the way out {:?}", g.way_out(0));
    let (out, took) = q_and_out(&mut g, slot);
    println!("rolled: out through the doorway after {took} ticks");
    assert!(out, "crawled out of the rolled car");
}

/// D-196: a roll that keeps its roof and jams both doors (found by `pryout_sweep`): the hatch sliding
/// sideways at 4 m/s, launched up at 6.5 m/s turning 4.8 rad/s, lands back on its wheels with its roof
/// on and both latches jammed; its driver is stuck. (Swept again for D-204's addition, the hatch on
/// springs that carry it: the launch D-196 found, 8 m/s sideways, 4.5 m/s up, 4.2 rad/s, left its roof
/// off.)
#[test]
#[ignore = "owner 2026-11-22: trapped in a wreck is an edge case, later; see D-202"]
fn a_roll_that_jams_both_doors_keeps_its_roof() {
    let (mut g, slot) = rolled("hatch", 6.5, 4.8, 4.0);
    let roof = g.vehs[slot]
        .built
        .panels
        .iter()
        .any(|p| p.id == "roof" && p.weld.is_some());
    let d = doors_of(&g, slot);
    println!(
        "hatch rolled: up {:+.2}, roof on {roof}, doors {d:?}",
        up_of(&g, slot)
    );
    assert!(roof, "the roll keeps its roof");
    assert!(d.iter().all(|x| x.1 && x.3), "both doors on and jammed");
    assert!(g.try_to_get_out(0), "no door lets the driver out");
    assert!(g.is_stuck(0));
}

/// The ticks from a wreck's driver getting stuck to its engine bay alight, and to their death (or none
/// within `secs`), its engine first smoking at the third.
fn burn_times(g: &mut Game, slot: usize, secs: f32) -> (Option<f32>, Option<f32>, Option<f32>) {
    let (mut caught, mut died, mut smoked) = (None, None, None);
    for t in 0..(secs / DT) as u64 {
        g.step();
        let now = t as f32 * DT;
        if smoked.is_none() && g.vehs[slot].heat.smoked.is_some() {
            smoked = Some(now);
        }
        if caught.is_none() && g.engine_alight(slot) {
            caught = Some(now);
        }
        if died.is_none() && matches!(g.players[0].mode, Mode::Dead { .. }) {
            died = Some(now);
            break;
        }
    }
    (smoked, caught, died)
}

/// D-196 (the owner: "a wreck (bad enough to trap you in) catches fire after a minute"): stuck, with a
/// wand or without, the wreck smokes from 48 s and catches at a minute; how long the fire takes to end
/// its driver. No wand is given.
#[test]
fn a_wreck_that_traps_you_burns_at_a_minute() {
    let secs = crate::pryout::STUCK_FIRE;
    for wand in [false, true] {
        let (mut g, slot) = stuck_with("sedan", wand);
        assert_eq!(g.players[0].has_wand, wand, "no wand is given");
        let (smoked, caught, died) = burn_times(&mut g, slot, secs + 60.0);
        println!(
            "burns (wand {wand}): smoke at {smoked:?} s, alight at {caught:?} s, its driver dead at {died:?} s"
        );
        let c = caught.expect("the wreck catches fire");
        assert!((c - secs).abs() < 1.0, "it catches a minute on ({c:.2} s)");
        assert!(smoked.is_some_and(|s| s < c - 5.0), "it smokes first");
    }
}

/// D-196 (the owner: "you should be able to use your fists to punch crack and eventually break the
/// glass on windows and attempt to get out that way"; then "breaking window with fist should take only
/// a few punches, 2-5 or so"): stuck without a wand, jabs of both hands taken in turn at the driver's
/// side window (tempered) break it at the third, each before it cracking it; at the windscreen
/// (laminated) at the fifth; Q crawls out; out, the clock stops: the wreck does not catch at the
/// minute.
#[test]
fn fists_break_the_glass_and_you_crawl_out() {
    for (id, most) in [
        ("windscreen_fl", crate::pryout::FIST_TEMPERED),
        ("windscreen", crate::pryout::FIST_LAMINATED),
    ] {
        let (mut g, slot) = stuck_with("sedan", false);
        g.players[0].slot = 1;
        let w = panel(&g, slot, id);
        let body = g.vehs[slot].built.panels[w].body;
        let from = g.tick;
        let mut t = 0u64;
        let mut cracks = Vec::new();
        while g.vehs[slot].built.panels[w].weld.is_some() && t < 60 * 60 {
            if t % 11 == 0 {
                let at = on_panel(&g, slot, w, Vec3::new(0.0, 0.0, 0.0));
                look_at(&mut g, slot, at);
                if (t / 11) % 2 == 0 {
                    g.players[0].input.clicks += 1;
                } else {
                    g.players[0].input.rclicks += 1;
                }
            }
            g.step();
            t += 1;
            let n = g.pry.fists.get(&body).copied().unwrap_or(0);
            if n > 0 && cracks.last() != Some(&n) && g.vehs[slot].built.panels[w].weld.is_some() {
                cracks.push(n);
            }
        }
        let jabs = g.pry.fists.get(&body).copied().unwrap_or(0);
        let broke = (g.tick - from) as f32 * DT;
        println!(
            "fists ({id}): the pane cracked at jabs {cracks:?}, broke at jab {jabs}, {broke:.2} s of jabbing"
        );
        assert!(
            g.vehs[slot].built.panels[w].weld.is_none(),
            "the pane breaks"
        );
        assert_eq!(jabs, most, "it breaks at the jab it is rated for");
        assert!((2..=5).contains(&jabs), "the owner's 2 to 5 punches");
        let (out, took) = q_and_out(&mut g, slot);
        println!("fists ({id}): out through it {took} ticks after Q");
        assert!(out, "crawled out through the pane");
        let since = (g.tick - from) as f32 * DT;
        for _ in 0..((crate::pryout::STUCK_FIRE + 10.0 - since).max(0.0) / DT) as u64 {
            g.step();
        }
        println!(
            "fists ({id}): 10 s past the minute the engine alight {}",
            g.engine_alight(slot)
        );
        assert!(!g.engine_alight(slot), "out, the clock stops");
    }
}

/// D-196: the pause screen's Respawn kills you where you are, a death by "other", and you start again
/// on foot after the world's dead time; stuck in a wreck, your body stays in the seat (D-171).
#[test]
fn respawn_from_the_pause_screen() {
    let (mut g, slot) = stuck_with("sedan", false);
    let id = g.players[0].id;
    g.players[0].input.respawns += 1;
    g.step();
    assert!(
        matches!(g.players[0].mode, Mode::Dead { .. }),
        "dead at once"
    );
    assert!(!g.is_stuck(0) || matches!(g.players[0].mode, Mode::Dead { .. }));
    let dead_for = g.settings.get(crate::settings::K::DeadFor);
    for _ in 0..((dead_for + 1.0) / DT) as u64 {
        g.step();
    }
    println!(
        "respawn: on foot again {} after {dead_for:.1} s",
        g.players[0].mode == Mode::Walk
    );
    assert!(g.players[0].mode == Mode::Walk, "started again");
    assert!(!g.is_stuck(0));
    let _ = (slot, id);
}

/// D-196 (the owner: "you shouldn't just telepathically control a wand while still on the steering
/// wheel"): stuck, the hands leave the wheel; the trunk turns toward where you look; the wand's hand
/// is where the view holds it, as riding.
#[test]
fn stuck_you_are_free_in_the_seat() {
    let (mut g, slot) = stuck_in("sedan");
    let wheel = |g: &Game| {
        let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let (c, _, _) = crate::arms::wheel_of("sedan").unwrap();
        cp + cr * c
    };
    let chest_yaw = |g: &Game| {
        let posed = g.players[0].stride.pose.as_ref().unwrap();
        let (_, cr) = pose(&g.world, g.vehs[slot].seat.as_ref().unwrap().body).unwrap();
        let f = cr.inverse() * (posed[h::CHEST].1 * Vec3::Z);
        f.x.atan2(f.z)
    };
    g.players[0].input.look = [0.0, 0.0];
    for _ in 0..10 {
        g.step();
    }
    let ahead = chest_yaw(&g);
    let posed = g.players[0].stride.pose.clone().unwrap();
    let w = wheel(&g);
    let off: Vec<f32> = [h::FOREARM_L, h::FOREARM_R]
        .iter()
        .map(|&p| posed[p].0.distance(w))
        .collect();
    g.players[0].input.look = [0.8, -0.2];
    for _ in 0..10 {
        g.step();
    }
    let turned = chest_yaw(&g);
    println!(
        "free: forearms {:.2} and {:.2} m from the wheel's middle; the chest turned {:.2} rad looking 0.8 left",
        off[0],
        off[1],
        turned - ahead
    );
    assert!(off.iter().any(|&d| d > 0.3), "a hand off the wheel");
    assert!((turned - ahead) > 0.3, "the trunk turns toward the look");
}

/// D-196 round two: jabs at the window over you in the rolled sedan (on its side), as the picture
/// does them: how many land on the glass.
#[test]
#[ignore = "a measure: cargo test -p play --release pryout_fists_rolled -- --ignored --nocapture"]
fn pryout_fists_rolled() {
    let (mut g, slot) = rolled("sedan", 4.0, 2.8, 0.0);
    assert!(g.try_to_get_out(0));
    g.players[0].slot = 1;
    let w = panel(&g, slot, "windscreen_fl");
    let body = g.vehs[slot].built.panels[w].body;
    let eye = g.hand_eye(0).unwrap();
    let at = on_panel(&g, slot, w, Vec3::ZERO);
    let mut t = 0u64;
    while g.vehs[slot].built.panels[w].weld.is_some() && t < 6 * 60 {
        if t % 11 == 0 {
            let at = on_panel(&g, slot, w, Vec3::ZERO);
            look_at(&mut g, slot, at);
            if (t / 11) % 2 == 0 {
                g.players[0].input.clicks += 1;
            } else {
                g.players[0].input.rclicks += 1;
            }
        }
        g.step();
        t += 1;
    }
    println!(
        "fists rolled: jabs on the glass {}, the window broken {} after {:.2} s, the window {:.2} m from the eye",
        g.pry.fists.get(&body).copied().unwrap_or(0),
        g.vehs[slot].built.panels[w].weld.is_none(),
        t as f32 * DT,
        eye.distance(at)
    );
}
