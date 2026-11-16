//! Webs (D-184), measured: a player held and struggling, the sword cutting them free, a car tearing
//! through, a motorbike caught, a bat caught and eaten, a zombie held, a spider spinning, the cost.
//!
//!     cargo test -p play --release webs -- --nocapture

use super::*;
use crate::spider::tests::{AT, far_game};
use crate::tests::smart::{feet, put};

/// Two walls 4 m tall and 1 m thick on the far floor, `gap` m apart across x, their middle `ahead`
/// m along +z from `AT`, and a web of spider `spider` between them (as `web_sites` lays one across
/// an alley): the web's index.
pub(crate) fn web_between(g: &mut Game, gap: f32, ahead: f32, spider: usize) -> usize {
    let c = AT + Vec3::Z * ahead;
    for side in [1.0f32, -1.0] {
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(0.5, 2.0, 3.0)).unwrap(),
                &BodySettings::new_static()
                    .position(v3(c + Vec3::new(side * (gap / 2.0 + 0.5), 2.0, 0.0)))
                    .friction(0.9),
            )
            .unwrap();
    }
    let l = |h: f32| c + Vec3::new(-gap / 2.0, h, 0.0);
    let r = |h: f32| c + Vec3::new(gap / 2.0, h, 0.0);
    let hs = [0.6f32, 1.4, 2.2, 3.0];
    let mut s: Vec<(Vec3, Vec3)> = hs.iter().map(|&h| (l(h), r(h))).collect();
    for (x, y) in [(0, 2), (2, 0), (1, 3), (3, 1)] {
        s.push((l(hs[x]), r(hs[y])));
    }
    for (gx, top) in [(-gap / 4.0, r(3.0)), (gap / 4.0, l(3.0))] {
        s.push((c + Vec3::new(gx, 0.02, 0.0), top));
    }
    g.make_web(spider, &s, true);
    g.webs.list.len() - 1
}

/// Strands of web `w` holding something, and parted.
fn counts(g: &Game, w: usize) -> (usize, usize) {
    let web = &g.webs.list[w];
    (
        web.strands
            .iter()
            .filter(|s| s.on.is_some() && s.parted.is_none())
            .count(),
        web.strands.iter().filter(|s| s.parted.is_some()).count(),
    )
}

/// A player walking (W) at a web across a 4 m gap from 4 m off, `secs`; `cut_at`: their blade swept
/// across the web then. Each second where they are along +z, and the strands holding and parted.
pub(crate) fn walk_in(secs: f32, cut_at: Option<f32>) -> (Game, Vec<(f32, f32, usize, usize)>) {
    let mut g = far_game();
    let w = web_between(&mut g, 4.0, 4.0, 0);
    put(&mut g, AT);
    let mut out = Vec::new();
    for t in 0..(secs / DT) as u64 {
        let p = &mut g.players[0];
        p.input.yaw = std::f32::consts::PI; // (facing +z)
        p.input.f = 1.0;
        if cut_at.is_some_and(|c| (t as f32 * DT - c).abs() < DT / 2.0) {
            // (the blade swept across the web where they stand, a hand's height, in one tick)
            let f = feet(&g).unwrap_or(AT);
            let a = f + Vec3::new(-1.5, 0.2, 0.6);
            let b = f + Vec3::new(1.5, 0.2, 0.6);
            let id = g.players[0].id;
            g.cut_webs(&[a, a + Vec3::Y * 2.0], &[b, b + Vec3::Y * 2.0], id);
        }
        g.step();
        g.events.clear();
        if t % 60 == 59 {
            let f = feet(&g).unwrap_or(AT);
            let (on, gone) = counts(&g, w);
            out.push(((t + 1) as f32 * DT, f.z - AT.z, on, gone));
        }
    }
    (g, out)
}

/// `model` driven square into a web across a 6 m gap 8 m ahead at `kmh` (someone at its wheel, a
/// quarter of the gas):
/// its speed through it (km/h, 0.5 s before and each half second after), the strands parted and
/// still trailing, and how far it got past.
pub(crate) fn drive_in(model: &'static str, kmh: f32) -> (Vec<f32>, usize, usize, f32) {
    let mut g = far_game();
    let w = web_between(&mut g, 6.0, 8.0, 0);
    let slot = {
        let old = g.vehs.iter().position(|v| v.model == "sedan").unwrap();
        let group = g.vehs[old].group;
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        crate::tune(&mut file);
        g.despawn_vehicle(old);
        g.spawn_vehicle(
            model,
            file,
            group,
            AT + Vec3::new(0.0, 0.6, 0.0),
            0.0,
            false,
            None,
        )
        .unwrap()
    };
    g.enter_running(0, slot).expect("in it");
    crate::tests::crash::launch(&mut g, slot, Vec3::Z * kmh / 3.6);
    let mut speeds = Vec::new();
    for t in 0..(6.0 / DT) as u64 {
        // (a little gas, to hold its pace up to the web)
        g.players[0].input.f = 0.25;
        g.step();
        g.events.clear();
        if t % 30 == 29 {
            let v = g
                .world
                .body(g.vehs[slot].built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).z * 3.6);
            speeds.push(v);
        }
    }
    let (on, gone) = counts(&g, w);
    let z = pose(&g.world, g.vehs[slot].built.chassis).map_or(0.0, |p| p.0.z - AT.z);
    (speeds, gone, on, z - 8.0)
}

/// D-184: walking into a web holds you; you push through slowly, strands parting one by one; the
/// sword cuts you free at once.
#[test]
fn a_web_holds_a_player_and_the_sword_cuts_them_free() {
    let (_, held) = walk_in(10.0, None);
    let (_, cut) = walk_in(6.0, Some(3.0));
    eprintln!("WEB player: {held:?}; cut at 3 s: {cut:?}");
    // (it reaches the web at about 2 s on its 4 m and is held: under the walk's pace after)
    let at3 = held[2].1;
    let at6 = held[5].1;
    assert!(held[2].2 > 0, "nothing held them: {held:?}");
    assert!(at6 - at3 < 3.0, "the web did not slow them: {held:?}");
    let after = cut.last().unwrap();
    assert_eq!(after.2, 0, "the sword did not cut them free: {cut:?}");
}

/// Every web measure (D-184): a player, the sword, cars and bikes, a zombie.
#[test]
#[ignore]
fn webs_measured() {
    let (_, held) = walk_in(16.0, None);
    for (t, z, on, gone) in &held {
        eprintln!(
            "WEB a player walking in, {t:.0} s: {z:.2} m along, {on} strands holding, {gone} parted"
        );
    }
    let (_, cut) = walk_in(6.0, Some(3.0));
    eprintln!("WEB the sword at 3 s: {cut:?}");
    for (model, kmh) in [
        ("sedan", 40.0),
        ("sedan", 20.0),
        ("motorbike", 30.0),
        ("motorbike", 15.0),
        ("ebike", 15.0),
    ] {
        let (speeds, gone, on, past) = drive_in(model, kmh);
        eprintln!(
            "WEB a {model} at {kmh} km/h: speed each half second {speeds:.1?}; strands parted {gone}, still holding it {on}; {past:.1} m past the web"
        );
    }
}
