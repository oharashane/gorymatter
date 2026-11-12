//! Bolt-on kits (D-158): fitted at the auto shop's station and taken off, kept through the repair
//! bay; and each kit at work on a car on the fishtail pad, measured: the plow through crates, the
//! hydraulics' hop, the hitch towing its trailer, the winch dragging a wreck, the saw cutting, the
//! cow-catcher throwing what it meets.
//!
//! `cargo test -p play --release kits_measured -- --ignored --nocapture --test-threads=1` prints
//! every measure.

use super::fishtail::Rig;
use super::*;
use crate::kits::{COUPLER, KEY_G, KEY_T, KEY_Y, SAW_SPEED, TRAILER};

/// A town game with player 0 joined, its first step taken (the stations made).
fn town() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.step();
    g
}

/// Player 0 set down beside station `s`'s terminal, on foot.
fn at_terminal(g: &mut Game, s: usize) {
    let st = g.stations[s].clone();
    let at = st.screen + Vec3::new(0.9, 0.0, 0.0);
    let floor = g.floor_at(at.x, at.z, 3.0);
    let cid = g.players[0].character.expect("a character");
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(at.with_y(floor + 0.05)))
        .unwrap();
    g.players[0].vel = Vec3::ZERO;
    for _ in 0..10 {
        g.step();
    }
}

fn order(g: &mut Game, what: &str, kit: &str) {
    let id = g.players[0].id;
    g.order(
        id,
        shop::Order {
            order: what.to_string(),
            model: Some(kit.to_string()),
            paint: None,
        },
    );
}

fn kit_ids(g: &Game, slot: usize) -> Vec<String> {
    g.vehs[slot].kits.iter().map(|f| f.id.clone()).collect()
}

fn has_panel(g: &Game, slot: usize, id: &str) -> bool {
    g.vehs[slot].built.panels.iter().any(|p| p.id == id)
}

/// Mass of a vehicle's chassis and its panels still on it (kg).
fn mass_of(g: &Game, slot: usize) -> f32 {
    let v = &g.vehs[slot];
    let m = |b: BodyId| g.world.body(b).ok().and_then(|b| b.mass()).unwrap_or(0.0);
    m(v.built.chassis)
        + v.built
            .panels
            .iter()
            .filter(|p| p.weld.is_some())
            .map(|p| m(p.body))
            .sum::<f32>()
}

/// D-158: a sedan driven onto the auto shop's station's pad has the plow and the hydraulics fitted
/// from the terminal, its mass up by theirs, standing where it stood; the trailer hitch is not
/// offered it; the repair bay's rebuild keeps both; the plow taken off leaves the hydraulics.
#[test]
fn a_kit_goes_on_at_the_station_and_comes_off() {
    let mut g = town();
    assert_eq!(g.stations.len(), 1, "the auto shop's station");
    let st = g.stations[0].clone();
    let mid = Vec3::new(
        (st.pad[0] + st.pad[2]) / 2.0,
        0.0,
        (st.pad[1] + st.pad[3]) / 2.0,
    );
    let slot = g.demo_car("sedan", mid, -90.0).unwrap();
    for _ in 0..90 {
        g.step();
    }
    at_terminal(&mut g, 0);
    assert_eq!(g.on_station(0), Some(slot));
    let menu = g.kits_menu(0);
    let row = |id: &str| {
        menu["kits"]
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k["id"] == id)
            .cloned()
            .unwrap()
    };
    assert!(row("plow")["why"].is_null(), "{menu}");
    assert!(row("hitch")["why"].is_string(), "{menu}");
    assert!(row("boosters")["why"].is_string(), "{menu}");
    let before = mass_of(&g, slot);
    let (p0, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let t0 = std::time::Instant::now();
    order(&mut g, "fit", "plow");
    let fit_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let (p1, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    assert_eq!(kit_ids(&g, slot), ["plow"]);
    assert!(has_panel(&g, slot, "plow_frame"));
    let with_plow = mass_of(&g, slot);
    order(&mut g, "fit", "hydraulics");
    assert_eq!(kit_ids(&g, slot), ["plow", "hydraulics"]);
    assert_eq!(g.vehs[slot].built.rams.len(), 4);
    let with_both = mass_of(&g, slot);
    for _ in 0..60 {
        g.step();
    }
    let (p2, _) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    // (the repair bay's rebuild, and the auto shop's painting, keep them)
    g.rebuild_vehicle(slot, Some("#3fa0ff".into())).unwrap();
    assert_eq!(kit_ids(&g, slot), ["plow", "hydraulics"]);
    assert!(has_panel(&g, slot, "plow_frame") && g.vehs[slot].built.rams.len() == 4);
    order(&mut g, "unfit", "plow");
    assert_eq!(kit_ids(&g, slot), ["hydraulics"]);
    assert!(!has_panel(&g, slot, "plow_frame"));
    println!(
        "STATION the sedan {before:.0} kg, with the plow {with_plow:.0} kg, with the hydraulics too \
         {with_both:.0} kg; the fitting took {fit_ms:.1} ms; its chassis moved {:.3} m by it \
         ({:.3} m up), and {:.3} m in the second after",
        (p1 - p0).with_y(0.0).length(),
        p1.y - p0.y,
        (p2 - p1).length()
    );
    assert!(with_plow > before + 100.0 && with_both > with_plow + 100.0);
    assert!((p1 - p0).with_y(0.0).length() < 0.05);
}

/// A car on the fishtail pad, player 0 at its wheel, its engine running, with `kits` fitted as the
/// station fits them.
fn rig(model: &'static str, kits: &[&str]) -> Rig {
    let mut r = Rig::new(model);
    let ids: Vec<String> = kits.iter().map(|s| s.to_string()).collect();
    r.g.refit(r.slot, None, Some(ids)).unwrap();
    if kits.contains(&"hitch") {
        r.g.trailer_for(r.slot).unwrap();
    }
    for _ in 0..60 {
        r.g.step();
    }
    r
}

/// The plow on a sedan: L lifts its wings' lowest corner, and at 30 km/h into a row of five
/// crates across its way it puts them aside; the same row met by the sedan as it comes.
fn plow_measure() -> String {
    let mut out = String::new();
    for kits in [&["plow"][..], &[][..]] {
        let mut r = rig("sedan", kits);
        let slot = r.slot;
        let low = |r: &Rig| -> f32 {
            let v = &r.g.vehs[r.slot];
            v.built
                .panels
                .iter()
                .filter(|p| p.id == "plow_l" || p.id == "plow_r")
                .filter_map(|p| pose(&r.g.world, p.body).map(|(x, q)| (x, q, p.half)))
                .map(|(x, q, h)| {
                    let mut lo = f32::MAX;
                    for sx in [-1.0, 1.0] {
                        for sy in [-1.0, 1.0] {
                            for sz in [-1.0, 1.0] {
                                lo = lo.min((x + q * (h * Vec3::new(sx, sy, sz))).y);
                            }
                        }
                    }
                    lo
                })
                .fold(f32::MAX, f32::min)
        };
        let mut lift = String::new();
        if !kits.is_empty() {
            let down = low(&r);
            r.g.plow_lift(slot, true);
            for _ in 0..180 {
                r.g.step();
            }
            let up = low(&r);
            r.g.plow_lift(slot, false);
            for _ in 0..180 {
                r.g.step();
            }
            lift =
                format!("its wings' lowest corner {down:.3} m over the floor down, {up:.3} m up; ");
        }
        r.up_to(30.0, 20.0);
        let (at, heading, _) = r.pose();
        let fwd = Vec3::new(heading.sin(), 0.0, heading.cos());
        let left = Vec3::new(heading.cos(), 0.0, -heading.sin());
        let ahead = at + fwd * 14.0;
        let mut crates = Vec::new();
        for i in -2..=2 {
            let p = ahead + left * (i as f32 * 0.8) + Vec3::Y * 0.4;
            if let Ok(o) = r.g.spawn_loose("crate", p, Quat::IDENTITY, &[], true) {
                crates.push(r.g.objs[o].body.unwrap());
            }
        }
        let mut kmh_after = 0.0;
        for k in 0..(4.0 / DT) as usize {
            let t = r.step(if r.forward() * 3.6 < 30.0 { 0.6 } else { 0.0 }, 0.0);
            if k == (2.5 / DT) as usize {
                kmh_after = t.kmh;
            }
        }
        let (at2, _, _) = r.pose();
        let aside: Vec<f32> = crates
            .iter()
            .filter_map(|&b| pose(&r.g.world, b))
            .map(|(p, _)| (p - at2).dot(left).abs())
            .collect();
        let cleared = aside.iter().filter(|&&d| d > 1.2).count();
        out += &format!(
            "PLOW {}: {lift}into five crates at 30 km/h, {cleared} of {} put more than 1.2 m to a \
             side of its way (sideways {:?} m), {kmh_after:.1} km/h 2.5 s on\n",
            if kits.is_empty() {
                "none (the sedan)"
            } else {
                "the sedan's"
            },
            aside.len(),
            aside
                .iter()
                .map(|d| (d * 100.0).round() / 100.0)
                .collect::<Vec<_>>()
        );
    }
    out
}

/// The hydraulics on a sedan: L held 2 s lifts its frame, F tapped from laid throws its front
/// tyres off the floor; the lowrider's own for its measure beside it.
fn hydraulics_measure() -> String {
    let mut out = String::new();
    for model in ["sedan", "wagon"] {
        let mut r = rig(model, &["hydraulics"]);
        let slot = r.slot;
        let frame = |r: &Rig| {
            pose(&r.g.world, r.g.vehs[r.slot].built.chassis)
                .unwrap()
                .0
                .y
        };
        let laid = frame(&r);
        r.g.players[0].input.hyd = crate::lowrider::ALL;
        for _ in 0..120 {
            r.g.step();
        }
        r.g.players[0].input.hyd = 0;
        for _ in 0..60 {
            r.g.step();
        }
        let up = frame(&r);
        // (let down: pressed again and let go)
        r.g.players[0].input.hyd = crate::lowrider::ALL;
        r.g.step();
        r.g.step();
        r.g.players[0].input.hyd = 0;
        for _ in 0..240 {
            r.g.step();
        }
        let down = frame(&r);
        // a tap at the front: its front tyres' lowest over the floor
        let tyres = |r: &Rig| -> (f32, bool) {
            let v = &r.g.vehs[r.slot];
            let Ride::Car(id) = v.built.vehicle else {
                return (0.0, false);
            };
            let c = r.g.world.vehicle(id).unwrap();
            let mut lo = f32::MAX;
            let mut off = true;
            for i in 0..2u32 {
                let (q, _) = c.wheel_world_transform(i).unwrap();
                lo = lo.min(q.y as f32 - v.file.wheels.radius);
                off &= c.wheel(i).is_none_or(|w| w.contact.is_none());
            }
            (lo, off)
        };
        r.g.players[0].input.hyd = crate::lowrider::FRONT;
        for _ in 0..12 {
            r.g.step();
        }
        r.g.players[0].input.hyd = 0;
        let (mut most, mut off_for) = (0.0f32, 0.0f32);
        for _ in 0..180 {
            r.g.step();
            let (lo, off) = tyres(&r);
            most = most.max(lo);
            if off {
                off_for += DT;
            }
        }
        out += &format!(
            "HYDRAULICS the {model} ({:.0} kg on its rams): L held 2 s lifted its frame {:.3} m, let \
             down it came back to {:+.3} m; F tapped 0.2 s threw its front tyres {most:.3} m off \
             the floor, both off for {off_for:.2} s\n",
            mass_of(&r.g, slot),
            up - laid,
            down - laid
        );
    }
    out
}

/// The hitch: a pickup pulls its trailer from a standstill to 40 km/h, through a held turn and to
/// a stop; the coupler stays on the ball. E at the ball uncouples it, and with the ball backed
/// under the coupler couples it again.
fn hitch_measure() -> String {
    let mut r = rig("pickup", &["hitch"]);
    let slot = r.slot;
    let trailer = *r.g.trailer_of.get(&slot).expect("a trailer");
    let gap = |r: &Rig| {
        r.g.ball_of(r.slot)
            .zip(r.g.coupler_of(trailer))
            .map_or(f32::NAN, |(a, b)| a.distance(b))
    };
    let mut worst = 0.0f32;
    let t0 = r.pose().0;
    let tr0 = pose(&r.g.world, r.g.vehs[trailer].built.chassis).unwrap().0;
    let mut top = 0.0f32;
    let mut tick = |r: &mut Rig, f: f32, s: f32, worst: &mut f32, top: &mut f32| {
        let t = r.step(f, s);
        *worst = worst.max(gap(r));
        *top = top.max(t.kmh);
    };
    for _ in 0..(12.0 / DT) as usize {
        let k = r.forward() * 3.6;
        tick(
            &mut r,
            if k < 40.0 { 1.0 } else { 0.0 },
            0.0,
            &mut worst,
            &mut top,
        );
    }
    for _ in 0..(5.0 / DT) as usize {
        let k = r.forward() * 3.6;
        tick(
            &mut r,
            if k < 30.0 { 0.5 } else { 0.0 },
            0.5,
            &mut worst,
            &mut top,
        );
    }
    for _ in 0..(5.0 / DT) as usize {
        tick(&mut r, -1.0, 0.0, &mut worst, &mut top);
    }
    let coupled =
        r.g.tows
            .iter()
            .any(|t| t.car == slot && t.trailer == trailer);
    let moved = pose(&r.g.world, r.g.vehs[trailer].built.chassis).unwrap().0 - tr0;
    let most = r.g.tows.first().map_or(0.0, |t| t.most);
    // E at the ball, on foot: off; then on again where it stands
    let k = 0;
    g_out(&mut r.g, k);
    r.g.hitch_use(k, slot);
    let off = !r.g.tows.iter().any(|t| t.car == slot);
    for _ in 0..60 {
        r.g.step();
    }
    let rest = gap(&r);
    r.g.hitch_use(k, slot);
    let again = r.g.tows.iter().any(|t| t.car == slot);
    format!(
        "HITCH the pickup and its trailer ({:.0} kg): to {top:.1} km/h, a held turn at 30 and a stop, \
         the trailer {:.1} m along (the pickup {:.1} m), coupled at the end {coupled}, the coupler \
         at most {worst:.3} m off the ball, the joint at most {:.1} kN; E at the ball uncoupled it \
         {off}, the coupler then {rest:.3} m from the ball resting on its jack, and E coupled it \
         again {again}\n",
        mass_of(&r.g, trailer),
        moved.with_y(0.0).length(),
        (r.pose().0 - t0).with_y(0.0).length(),
        most / 1000.0
    )
}

/// Player `k` out of what they drive, on foot where they are.
fn g_out(g: &mut Game, k: usize) {
    if matches!(g.players[k].mode, Mode::Drive { .. }) {
        g.exit_vehicle(k);
    }
    for _ in 0..5 {
        g.step();
    }
}

/// The winch on a pickup: a sedan left 6 m behind it, the hook set on the sedan's bonnet, T, and
/// the pickup driven off: how far the sedan was dragged and the rope's pull; then G reels it in.
fn winch_measure() -> (String, f32, bool) {
    let mut r = rig("pickup", &["winch"]);
    let slot = r.slot;
    let (at, heading, _) = r.pose();
    let fwd = Vec3::new(heading.sin(), 0.0, heading.cos());
    let wreck =
        r.g.demo_car("sedan", at - fwd * 8.0, heading.to_degrees())
            .unwrap();
    for _ in 0..90 {
        r.g.step();
    }
    let i =
        r.g.winches
            .iter()
            .position(|w| w.car == slot)
            .expect("a winch");
    // (the hook carried to the sedan's bonnet, as someone on foot would put it there)
    let (wp, wr) = pose(&r.g.world, r.g.vehs[wreck].built.chassis).unwrap();
    let on = wp + wr * Vec3::new(0.0, 0.62, 1.2);
    let hook = r.g.winches[i].hook;
    r.g.winches[i]
        .rope
        .set_length(&mut r.g.world, crate::kits::WINCH_LONGEST);
    if let Ok(mut b) = r.g.world.body_mut(hook) {
        let _ = b.set_position(v3(on), oxijolt::Activation::Activate);
        let _ = b.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, 0.0));
    }
    r.g.step();
    r.g.players[0].input.kit = KEY_T;
    r.g.step();
    r.g.players[0].input.kit = 0;
    let held = r.g.winches[i].held.is_some();
    // reel in until taut
    r.g.players[0].input.kit = KEY_G;
    let mut reel_t = 0.0;
    for _ in 0..(8.0 / DT) as usize {
        r.g.step();
        reel_t += DT;
        if r.g.winches[i].rope.tension > 1000.0 {
            break;
        }
    }
    r.g.players[0].input.kit = 0;
    let reeled = r.g.winches[i].rope.length;
    let w0 = pose(&r.g.world, r.g.vehs[wreck].built.chassis).unwrap().0;
    let mut most = 0.0f32;
    for _ in 0..(8.0 / DT) as usize {
        let k = r.forward() * 3.6;
        r.step(if k < 15.0 { 0.8 } else { 0.0 }, 0.0);
        most = most.max(r.g.winches[i].rope.tension);
    }
    let dragged = (pose(&r.g.world, r.g.vehs[wreck].built.chassis).unwrap().0 - w0)
        .with_y(0.0)
        .length();
    let still = r.g.winches[i].held.is_some() && !r.g.winches[i].rope.broken();
    let line = format!(
        "WINCH the pickup's hook set on a parked sedan's bonnet 8 m behind, taken hold {held}; G \
         held {reel_t:.2} s reeled the rope from 12 m to {reeled:.1} m; driven off 8 s at up to 15 km/h it dragged the \
         sedan ({:.0} kg, its hand brake on) {dragged:.1} m, the rope pulling at most {:.1} kN, \
         still held {still}\n",
        mass_of(&r.g, wreck),
        most / 1000.0
    );
    (line, dragged, held && still)
}

/// The saw on a sedan: Y spins it up (its speed after 1 and 3 s); four zombies standing beside the
/// way, the sedan driven past them at 20 km/h with the blade at their heads: what it cut.
fn saw_measure() -> String {
    let mut r = rig("sedan", &["saw"]);
    let slot = r.slot;
    let blade = r.g.vehs[slot]
        .built
        .panels
        .iter()
        .find(|p| p.id == "kit_saw_blade")
        .map(|p| p.body)
        .unwrap();
    let spin = |r: &Rig| {
        let c = r.g.vehs[r.slot].built.chassis;
        let w = |b| {
            r.g.world
                .body(b)
                .map_or(Vec3::ZERO, |b| Vec3::from(b.angular_velocity()))
        };
        (w(blade) - w(c)).length()
    };
    let (hub_y, reach) = {
        let p = r.g.vehs[slot]
            .built
            .panels
            .iter()
            .find(|p| p.id == "kit_saw_blade")
            .unwrap();
        (pose(&r.g.world, p.body).unwrap().0.y, p.half.x)
    };
    r.g.players[0].input.kit = KEY_Y;
    r.g.step();
    r.g.players[0].input.kit = 0;
    for _ in 0..60 {
        r.g.step();
    }
    let at1 = spin(&r);
    for _ in 0..120 {
        r.g.step();
    }
    let at3 = spin(&r);
    let (at, heading, _) = r.pose();
    let fwd = Vec3::new(heading.sin(), 0.0, heading.cos());
    let left = Vec3::new(heading.cos(), 0.0, -heading.sin());
    // parked, spinning: a zombie set beside it, out of reach of its body, within the blade's
    let beside = at + left * (reach * 0.85) + fwd * 0.2;
    let z0 = r.g.zombies.len();
    let _ =
        r.g.spawn_zombie(beside.with_y(0.0), heading + std::f32::consts::FRAC_PI_2);
    let strikes0 = r.g.saws[0].strikes;
    for _ in 0..120 {
        r.g.step();
    }
    let parked_cut: Vec<&str> =
        r.g.zombies
            .get(z0)
            .map(|z| {
                (0..h::PART_COUNT)
                    .filter(|&p| z.body.spec.parts[p].cut)
                    .map(|p| h::PARTS[p].name)
                    .collect()
            })
            .unwrap_or_default();
    let parked_strikes = r.g.saws[0].strikes - strikes0;
    let (at, heading, _) = r.pose();
    let fwd = Vec3::new(heading.sin(), 0.0, heading.cos());
    let left = Vec3::new(heading.cos(), 0.0, -heading.sin());
    let zombies0 = r.g.zombies.len();
    for (k, side) in [(0, 1.0f32), (1, -1.0), (2, 1.0), (3, -1.0)] {
        let p = at + fwd * (25.0 + 6.0 * k as f32) + left * side * (reach * 0.9);
        let _ =
            r.g.spawn_zombie(p.with_y(0.0), heading + std::f32::consts::PI);
    }
    let made = r.g.zombies.len() - zombies0;
    let cuts0 = r.g.saws[0].strikes;
    for _ in 0..(10.0 / DT) as usize {
        let k = r.forward() * 3.6;
        r.step(if k < 20.0 { 0.6 } else { 0.0 }, 0.0);
    }
    let strikes = r.g.saws[0].strikes - cuts0;
    let ours = on_pad_zombies(&r.g);
    let headless = ours
        .iter()
        .filter(|&&z| r.g.zombies[z].body.spec.parts[h::HEAD].cut)
        .count();
    let limbless = ours
        .iter()
        .filter(|&&z| r.g.zombies[z].body.spec.parts.iter().any(|p| p.cut))
        .count();
    format!(
        "SAW parked, a zombie set {:.2} m to its side (its blade reaching {reach:.2} m): it struck \
         {parked_strikes} times in 2 s and the zombie lost {parked_cut:?}\nSAW on the sedan, its hub {hub_y:.2} m up, its blade {:.2} m tip to tip: Y spun it to \
         {:.0} rpm in 1 s and {:.0} rpm in 3 s ({:.0} asked); driven past {made} zombies standing \
         beside its way at 20 km/h it struck {strikes} times; of the {} still zombies, {headless} \
         headless and {limbless} missing a part\n",
        reach * 0.85,
        reach * 2.0,
        at1 * 60.0 / std::f32::consts::TAU,
        at3 * 60.0 / std::f32::consts::TAU,
        SAW_SPEED * 60.0 / std::f32::consts::TAU,
        ours.len()
    )
}

/// The cow-catcher on a sedan at 40 km/h into three zombies standing in its way; and the sedan as
/// it comes: what each did to them and its nose.
fn cowcatcher_measure() -> String {
    let mut out = String::new();
    for kits in [&["cowcatcher"][..], &[][..]] {
        let mut r = rig("sedan", kits);
        r.up_to(40.0, 20.0);
        let (at, heading, _) = r.pose();
        let fwd = Vec3::new(heading.sin(), 0.0, heading.cos());
        let left = Vec3::new(heading.cos(), 0.0, -heading.sin());
        for i in -1..=1 {
            let p = at + fwd * (18.0 + 2.0 * i as f32) + left * (0.5 * i as f32);
            let _ =
                r.g.spawn_zombie(p.with_y(0.0), heading + std::f32::consts::PI);
        }
        let panels0 = r.g.vehs[r.slot]
            .built
            .panels
            .iter()
            .filter(|p| p.weld.is_some())
            .count();
        let mut kmh = 0.0;
        for k in 0..(4.0 / DT) as usize {
            let t = r.step(if r.forward() * 3.6 < 40.0 { 0.6 } else { 0.0 }, 0.0);
            if k == (2.0 / DT) as usize {
                kmh = t.kmh;
            }
        }
        let alive = on_pad_zombies(&r.g)
            .into_iter()
            .filter(|&z| r.g.zombie_alive(z))
            .count();
        let lost = panels0
            - r.g.vehs[r.slot]
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .count();
        let (_, worn_bend, _) = r.g.wear(r.slot);
        let (crush, _, _) = r.g.wear(r.slot);
        out += &format!(
            "COW-CATCHER {}: into three zombies at 40 km/h, {alive} of them still alive after, \
             {lost} panels off it, its crush mounts in {crush:.3} m, a frame end bent {worn_bend:.1}°, \
             {kmh:.1} km/h 2 s on\n",
            if kits.is_empty() {
                "none (the sedan)"
            } else {
                "on the sedan"
            }
        );
    }
    out
}

/// The zombies on the fishtail pad (far east of the town).
fn on_pad_zombies(g: &Game) -> Vec<usize> {
    (0..g.zombies.len())
        .filter(|&z| {
            pose(&g.world, g.zombies[z].body.parts[h::PELVIS]).is_some_and(|(p, _)| p.x > 2400.0)
        })
        .collect()
}

/// Every kit's measure (`--ignored --nocapture`).
#[test]
#[ignore]
fn kits_measured() {
    let only = std::env::var("KITS").unwrap_or_default();
    let want = |k: &str| only.is_empty() || only.split(',').any(|o| o == k);
    let mut out = String::new();
    if want("plow") {
        out += &plow_measure();
    }
    if want("hydraulics") {
        out += &hydraulics_measure();
    }
    if want("hitch") {
        out += &hitch_measure();
    }
    if want("winch") {
        out += &winch_measure().0;
    }
    if want("saw") {
        out += &saw_measure();
    }
    if want("cowcatcher") {
        out += &cowcatcher_measure();
    }
    println!("{out}");
}

/// D-158: the trailer hitch tows: from a standstill to 40 km/h, a held turn and a stop, the trailer
/// stays on the ball; E at the ball uncouples it and couples it again.
#[test]
fn the_hitch_tows_its_trailer() {
    let line = hitch_measure();
    println!("{line}");
    assert!(line.contains("coupled at the end true"), "{line}");
    assert!(
        line.contains("uncoupled it true") && line.contains("again true"),
        "{line}"
    );
    let _ = (COUPLER, TRAILER);
}

/// D-158: the winch's hook takes hold of a parked sedan and the pickup drags it.
#[test]
fn the_winch_drags_a_wreck() {
    let (line, dragged, held) = winch_measure();
    println!("{line}");
    assert!(held && dragged > 3.0, "{line}");
}

/// D-158: the roof saw spins up to its speed when Y is pressed.
#[test]
fn the_saw_spins_up() {
    let mut r = rig("sedan", &["saw"]);
    let blade = r.g.vehs[r.slot]
        .built
        .panels
        .iter()
        .find(|p| p.id == "kit_saw_blade")
        .map(|p| p.body)
        .unwrap();
    r.g.players[0].input.kit = KEY_Y;
    r.g.step();
    r.g.players[0].input.kit = 0;
    for _ in 0..180 {
        r.g.step();
    }
    let c = r.g.vehs[r.slot].built.chassis;
    let w = |b| {
        r.g.world
            .body(b)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.angular_velocity()))
    };
    let spin = (w(blade) - w(c)).length();
    println!("SAW spun to {spin:.1} rad/s ({SAW_SPEED} asked)");
    assert!(spin > SAW_SPEED * 0.9, "{spin}");
}
