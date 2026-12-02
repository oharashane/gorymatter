//! The spider's learned climb onto a wall in the game (D-187's second addition): the night's pick
//! (`wall::CLIMB_POLICY`) on `lab::spider_wall`'s hand-written climb (`wall::Learn`), on
//! the far floor's walls as `spiders3_floor_to_wall` set them, and on the town's buildings.
//!
//! Since D-187's ninth addition the game's defaults are the roof climb (`policies/spider/climb-roof.gmpl`,
//! the move over the top on). The numbers recorded before it (D-187's second to sixth additions:
//! the floor's walls, the town's, someone up high, the knock) were taken with climb-i and the move
//! off: `PLAY_SPIDER_CREST=0 PLAY_SPIDER_CLIMB=policies/spider/climb.gmpl` for those again. Since the
//! tenth the roof climb's policy is round five's crest-l (the ninth's crest-h:
//! `PLAY_SPIDER_CLIMB=policies/spider/climb-roof-h.gmpl`); `climbship_town_roofs` takes `CS_SEED` for
//! another town's low roofs.
//!
//!     cargo test -p play --release climbship_ -- --ignored --nocapture

use super::*;
use crate::spider::tests::AT;

/// What one learned climb came to: when it was first on the face (s after it set out), the most its
/// middle rose over its standing height (m), whether it was on the face at the end, whether the
/// scripted mount gave up, and a line a second.
#[derive(Clone, Debug, Default)]
pub(crate) struct Climbed {
    pub(crate) on_at: Option<f32>,
    pub(crate) most: f32,
    pub(crate) on_end: bool,
    pub(crate) fell: bool,
    pub(crate) rows: Vec<String>,
    /// The honest measure (the coordinator, after the owner's "it started strong, fell and crumbled
    /// on the ground"): its whole body's height over the ground (the lower of its two parts'
    /// middles, `lab::spider_wall::body_low`) each second, the seconds it was `HIGH_UP` m or more,
    /// and whether it was under `DOWN_AT` m at the end.
    pub(crate) trace: Vec<f32>,
    pub(crate) high_secs: f32,
    pub(crate) down: bool,
}

/// The town's first spider set down at `at` facing the face whose way out is `n`, settled a second,
/// then climbing it the learned way for `secs`.
pub(crate) fn learned_climb(g: &mut Game, at: Vec3, n: Vec3, secs: f32, say: &str) -> Climbed {
    let look = -n.with_y(0.0).normalize_or_zero();
    let yaw = look.x.atan2(look.z);
    if g.spiders.is_empty() {
        g.spawn_spider(at, yaw).expect("a spider");
    }
    g.place_spider(0, at, yaw, true);
    g.spiders[0].told = Some((look, 0.0));
    for _ in 0..60 {
        g.step();
        g.events.clear();
    }
    g.learn_begin(0, n);
    let ground = at.y;
    let mut c = Climbed::default();
    let failed = g.spiders[0].mount_failed;
    for t in 0..(secs / DT) as u64 {
        g.step();
        g.events.clear();
        let s = &g.spiders[0];
        let (p, r, _, _) = s.spider.torso_state(&g.world);
        c.most = c.most.max(p.y - ground - s.spider.build.rest_height);
        let on = g.learn_on_face(0);
        let low = lab::spider_wall::body_low(&g.world, &s.spider) - ground;
        if low >= lab::spider_wall::HIGH_UP {
            c.high_secs += DT;
        }
        if t % 60 == 59 {
            c.trace.push(low);
        }
        if on && c.on_at.is_none() {
            c.on_at = Some((t + 1) as f32 * DT);
        }
        if t % 60 == 59 {
            let line = format!(
                "{:.0} s: {:?}, middle {:.2} m up, {:.2} m from the face, its back's up ({:.2}, {:.2}, {:.2}), {} feet stuck ({} on the face), on {on}",
                (t + 1) as f32 * DT,
                s.learn.as_ref().map(|l| l.phase),
                p.y - ground,
                (p - at).dot(-n) * -1.0 + 3.2,
                (r * Vec3::Y).x,
                (r * Vec3::Y).y,
                (r * Vec3::Y).z,
                s.climb.stuck,
                s.climb.stuck_on(n),
            );
            if !say.is_empty() {
                eprintln!("{say}: {line}");
            }
            c.rows.push(line);
        }
    }
    c.on_end = g.learn_on_face(0);
    c.down = lab::spider_wall::body_low(&g.world, &g.spiders[0].spider) - ground
        < lab::spider_wall::DOWN_AT;
    c.fell = g.spiders[0].mount_failed > failed;
    c
}

/// Floor to wall, learned, as `spiders3_floor_to_wall` set it (D-187: the scripted mount on in 0
/// of 9): a wall `high` m tall, 14 m across and a metre thick on the far floor, its face 3.5 m ahead
/// of the spider, which faces `angle` rad off square to it.
pub(crate) fn far_wall(high: f32, angle: f32, secs: f32, say: bool) -> Climbed {
    let mut g = crate::tests::smart::quiet();
    let ahead = 3.5;
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(7.0, high / 2.0, 0.5)).unwrap(),
            &BodySettings::new_static()
                .position(v3(AT + Vec3::new(0.0, high / 2.0, ahead + 0.5)))
                .friction(0.9),
        )
        .unwrap();
    // (turned `angle` off square: its face's way out seen from the spider turned the other way)
    let n = Quat::from_rotation_y(-angle) * -Vec3::Z;
    let tag = if say {
        format!("FAR {high} m {angle:.2}")
    } else {
        String::new()
    };
    learned_climb(&mut g, AT, n, secs, &tag)
}

fn line(c: &Climbed) -> String {
    format!(
        "the whole body each second {}; {:.1} s at {} m or more, the most held 3 s {:.2} m, {} at the end (the loose measure: on the face {}, its middle rose {:.2} m, on at the end {}, the mount gave up {})",
        c.trace
            .iter()
            .map(|h| format!("{h:.1}"))
            .collect::<Vec<_>>()
            .join(" "),
        c.high_secs,
        lab::spider_wall::HIGH_UP,
        lab::spider_wall::held_for(&c.trace, 3),
        if c.down { "down" } else { "up" },
        c.on_at.map_or("never".into(), |t| format!("at {t:.1} s")),
        c.most,
        c.on_end,
        c.fell
    )
}

/// The honest summary of `runs`: in how many the whole body was ever `HIGH_UP` m up, its mean
/// seconds there, in how many it held that 3 s running, and how many ended down.
fn honest(runs: &[Climbed]) -> String {
    let n = runs.len().max(1) as f32;
    let up = lab::spider_wall::HIGH_UP;
    format!(
        "the whole body {up} m up in {} of {} ({:.1} s on average), held there 3 s in {}, down at the end in {}; the loose measure on the face in {}",
        runs.iter().filter(|c| c.high_secs > 0.0).count(),
        runs.len(),
        runs.iter().map(|c| c.high_secs).sum::<f32>() / n,
        runs.iter()
            .filter(|c| lab::spider_wall::held_for(&c.trace, 3) >= up)
            .count(),
        runs.iter().filter(|c| c.down).count(),
        runs.iter().filter(|c| c.on_at.is_some()).count()
    )
}

/// Floor to wall, learned (`CS_HIGHS` 3,6,12 m; `CS_ANGLES` 0,0.3,-0.3 rad; `CS_SECS` 20 s).
#[test]
#[ignore]
fn climbship_floor_to_wall() {
    let list = |k: &str, d: &str| -> Vec<f32> {
        std::env::var(k)
            .unwrap_or(d.into())
            .split(',')
            .filter_map(|s| s.trim().parse().ok())
            .collect()
    };
    let secs: f32 = std::env::var("CS_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(20.0);
    let say = std::env::var("CS_SAY").is_ok();
    let mut runs = Vec::new();
    for high in list("CS_HIGHS", "3,6,12") {
        for angle in list("CS_ANGLES", "0,0.3,-0.3") {
            let c = far_wall(high, angle, secs, say);
            eprintln!("FLOOR TO WALL {high} m {angle:+.1} rad: {}", line(&c));
            runs.push(c);
        }
    }
    eprintln!("FLOOR TO WALL: {}", honest(&runs));
}

/// The town's buildings (`wall::town_walls`, plain faces 7 m tall or more, the spider 3.2 m out,
/// square; `CS_TOWN` of them, 12; `CS_SECS` 20 s each).
#[test]
#[ignore]
fn climbship_town() {
    let want: usize = std::env::var("CS_TOWN")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(12);
    let secs: f32 = std::env::var("CS_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(20.0);
    let say = std::env::var("CS_SAY").is_ok();
    let mut g = crate::tests::smart::quiet();
    let walls = crate::wall::town_walls(&g, Vec3::ZERO, 3.2, 7.0);
    eprintln!("TOWN: {} plain walls found", walls.len());
    let mut runs = Vec::new();
    for (k, &(at, nrm)) in walls.iter().take(want).enumerate() {
        let tag = if say {
            format!("TOWN {k}")
        } else {
            String::new()
        };
        let c = learned_climb(&mut g, at, nrm, secs, &tag);
        g.learn_end(0);
        eprintln!(
            "TOWN {k} at ({:.1}, {:.1}, {:.1}) facing ({:.0}, {:.0}): {}",
            at.x,
            at.y,
            at.z,
            nrm.x,
            nrm.z,
            line(&c)
        );
        runs.push(c);
    }
    eprintln!("TOWN: {}", honest(&runs));
}

/// The roof of a low building (D-187's fifth addition): `CS_TOWN` (12) of the town's plain faces 3 m
/// tall or more that end under 6.5 m with a roof behind, the spider 3.2 m out, climbing the learned
/// way for `CS_SECS` (35 s); how many went over onto the roof (`Spider::learn_tops` is the brain's;
/// here the move over the top said so) and the honest measure.
#[test]
#[ignore]
fn climbship_town_roofs() {
    let want: usize = std::env::var("CS_TOWN")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(12);
    let secs: f32 = std::env::var("CS_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(35.0);
    let say = std::env::var("CS_SAY").is_ok();
    // (`CS_SEED`: another town's low roofs, a measure the picks were not chosen on; 1987 the tests')
    let seed: Option<u32> = std::env::var("CS_SEED").ok().and_then(|s| s.parse().ok());
    let mut g = match seed {
        Some(s) => {
            let mut g = crate::spider::tests::far_game_seeded(s);
            crate::tests::smart::clear(&mut g);
            g
        }
        None => crate::tests::smart::quiet(),
    };
    let walls = crate::wall::town_low_walls(&g, Vec3::ZERO, 3.2, 3.0, 6.5);
    eprintln!(
        "ROOFS: {} low walls found (town seed {})",
        walls.len(),
        seed.unwrap_or(1987)
    );
    let mut runs = Vec::new();
    let mut tops = 0;
    for (k, &(at, nrm)) in walls.iter().take(want).enumerate() {
        let tag = if say {
            format!("ROOF {k}")
        } else {
            String::new()
        };
        let c = learned_climb(&mut g, at, nrm, secs, &tag);
        // (on the roof at the end: its middle in past the face's plane by 0.3 m or more, its back up,
        // three feet or more stuck to a level surface over its ground)
        let s = &g.spiders[0];
        let (p, r, _, _) = s.spider.torso_state(&g.world);
        let past = (p - at).dot(-nrm) - 3.2;
        // (fully up: a back foot on the roof too, D-187's eighth addition)
        let back_up = [3usize, 7]
            .iter()
            .any(|&l| s.climb.feet[l].is_some_and(|f| f.1.y > 0.8 && f.0.y > at.y + 2.0));
        let on_top = past > 0.3
            && (r * Vec3::Y).y > 0.7
            && back_up
            && s.climb
                .feet
                .iter()
                .flatten()
                .filter(|f| f.1.y > 0.8 && f.0.y > at.y + 2.0)
                .count()
                >= 3;
        let feet_up = s
            .climb
            .feet
            .iter()
            .flatten()
            .filter(|f| f.1.y > 0.8 && f.0.y > at.y + 2.0)
            .count();
        eprintln!(
            "ROOF {k}: middle {past:.2} m past the face, back up {:.2}, {feet_up} feet on the roof",
            (r * Vec3::Y).y
        );
        if on_top {
            tops += 1;
        }
        g.learn_end(0);
        eprintln!(
            "ROOF {k} at ({:.1}, {:.1}, {:.1}): on the roof at the end {on_top}; {}",
            at.x,
            at.y,
            at.z,
            line(&c)
        );
        runs.push(c);
    }
    eprintln!(
        "ROOFS: on the roof at the end in {tops} of {}; {}",
        runs.len(),
        honest(&runs)
    );
}

/// What a hunt for someone up high came to (`up_hunt`): how many learned climbs it set out on,
/// when it was first on a face, whether it got up on top, when it first bit, the most its middle
/// rose over its ground.
#[derive(Clone, Debug, Default)]
pub(crate) struct UpHunt {
    pub(crate) tries: u32,
    pub(crate) on_at: Option<f32>,
    pub(crate) tops: u32,
    pub(crate) bitten: Option<f32>,
    pub(crate) most: f32,
}

/// Player 0 on foot up high on the far floor, the town's spider hunting them (no command): `on`
/// "block", the top of a block `high` m tall, 8 m deep and 14 m across, 2 m in from its face;
/// "car", standing on a parked `model`'s roof. The spider 9 m out from the face (or the car's
/// side), along it by `k` × 1.5 m, facing it; `climb` the den's `climb_up`; `secs`.
pub(crate) fn up_hunt(on: &str, high: f32, k: f32, climb: bool, secs: f32, say: bool) -> UpHunt {
    let mut g = crate::tests::smart::quiet();
    g.den.tune.climb_up = climb;
    let face_z = AT.z + 9.0;
    let top = match on {
        "car" => {
            let slot = crate::tests::spiders3::car_at(
                &mut g,
                "sedan",
                Vec3::new(AT.x, 0.6, face_z + 1.0),
                90.0,
            );
            for _ in 0..60 {
                g.step();
            }
            let c = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
            // (its roof: a ray down onto it from over the car's middle)
            let ray = oxijolt::RayCast::new(
                RVec3::new(c.x, c.y + 4.0, c.z),
                oxijolt::Vec3::new(0.0, -5.0, 0.0),
            );
            let h = g
                .world
                .cast_ray(&ray, &QueryFilter::new())
                .unwrap()
                .unwrap();
            Vec3::new(c.x, c.y + 4.0 - 5.0 * h.fraction, c.z)
        }
        _ => {
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(7.0, high / 2.0, 4.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(v3(Vec3::new(AT.x, high / 2.0, face_z + 4.0)))
                        .friction(0.9),
                )
                .unwrap();
            Vec3::new(AT.x, high, face_z + 2.0)
        }
    };
    crate::tests::smart::put(&mut g, top + Vec3::Y * 0.1);
    let at = AT + Vec3::new(k * 1.5, 0.0, 0.0);
    g.spawn_spider(at, 0.0).expect("a spider");
    g.spiders[0].told = None;
    let mut u = UpHunt::default();
    for t in 0..(secs / DT) as u64 {
        // (they stay where they are)
        if t % 30 == 0 {
            let f = crate::tests::smart::feet(&g);
            if f.is_none_or(|f| f.distance(top) > 1.0) {
                crate::tests::smart::put(&mut g, top + Vec3::Y * 0.1);
            }
        }
        g.step();
        g.events.clear();
        let s = &g.spiders[0];
        let (p, r, _, _) = s.spider.torso_state(&g.world);
        u.most = u.most.max(p.y - s.spider.build.rest_height);
        if u.on_at.is_none() && g.learn_on_face(0) {
            u.on_at = Some((t + 1) as f32 * DT);
        }
        if u.bitten.is_none() && s.bitten > 0 {
            u.bitten = Some((t + 1) as f32 * DT);
        }
        if say && t % 60 == 59 {
            eprintln!(
                "UP {on} {k}: {:.0} s: middle ({:.1}, {:.2}, {:.1}), back's up {:.2}, {:?}, {} stuck, tries {}",
                (t + 1) as f32 * DT,
                p.x - AT.x,
                p.y,
                p.z - AT.z,
                (r * Vec3::Y).y,
                s.learn.as_ref().map(|l| l.phase),
                s.climb.stuck,
                s.learn_tries
            );
        }
    }
    u.tries = g.spiders[0].learn_tries;
    u.tops = g.spiders[0].learn_tops;
    u
}

/// Someone up high, hunted with the learned climb and without (`CS_ON` block,car; the block
/// `CS_HIGH` 3 m; five starts; `CS_SECS` 60 s).
#[test]
#[ignore]
fn climbship_up_high() {
    let secs: f32 = std::env::var("CS_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60.0);
    let high: f32 = std::env::var("CS_HIGH")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3.0);
    let say = std::env::var("CS_SAY").is_ok();
    let ons = std::env::var("CS_ON").unwrap_or("block,car".into());
    for on in ons.split(',') {
        for climb in [true, false] {
            let mut bit = 0;
            let mut tops = 0;
            for k in [-2.0f32, -1.0, 0.0, 1.0, 2.0] {
                let u = up_hunt(on, high, k, climb, secs, say);
                bit += u.bitten.is_some() as u32;
                tops += (u.tops > 0) as u32;
                eprintln!(
                    "UP HIGH {on} climb {climb} start {k}: climbs {}, on a face {}, up on top {}, bit {}, rose {:.2} m",
                    u.tries,
                    u.on_at.map_or("never".into(), |t| format!("at {t:.1} s")),
                    u.tops,
                    u.bitten.map_or("no".into(), |t| format!("at {t:.1} s")),
                    u.most
                );
            }
            eprintln!("UP HIGH {on} climb {climb}: bit in {bit} of 5, up on top in {tops} of 5");
        }
    }
}

/// What knocks a climbing spider off a wall (D-187's fourth addition; the owner, 2026-11-24: "i do
/// want it to be just barely, because i want to be able to knock it off a wall or ceiling"): at each
/// of `CS_TOWN` town walls (6) it climbs the learned way until its whole body is 2.5 m up on the
/// face (25 s at most), settles 1 s, then is struck, the lightest first, until it comes off: a
/// pistol's seven rounds into its cephalothorax, the wand's tap (the pulse's knock), a crate flung at
/// the wand's `FLING` into its body, three taps 0.2 s apart. Off: its whole body 1.5 m below where it
/// was within 4 s (it climbs on meanwhile). The grip as `PLAY_SPIDER_GRIP` says.
#[test]
#[ignore]
fn climbship_knock() {
    let want: usize = std::env::var("CS_TOWN")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(6);
    let mut g = crate::tests::smart::quiet();
    let walls = crate::wall::town_walls(&g, Vec3::ZERO, 3.2, 7.0);
    let crate_body = g
        .objs
        .iter()
        .find(|o| o.alive && o.mat == "wood")
        .and_then(|o| o.body);
    let mut tally: Vec<String> = Vec::new();
    for (k, &(at, n)) in walls.iter().take(want).enumerate() {
        let look = -n.with_y(0.0).normalize_or_zero();
        let yaw = look.x.atan2(look.z);
        if g.spiders.is_empty() {
            g.spawn_spider(at, yaw).expect("a spider");
        }
        g.place_spider(0, at, yaw, true);
        g.spiders[0].told = Some((look, 0.0));
        for _ in 0..60 {
            g.step();
            g.events.clear();
        }
        g.learn_begin(0, n);
        let low = |g: &Game| lab::spider_wall::body_low(&g.world, &g.spiders[0].spider) - at.y;
        let mut up = false;
        for _ in 0..(25.0 / DT) as u32 {
            g.step();
            g.events.clear();
            if low(&g) >= 2.5 && g.learn_on_face(0) {
                up = true;
                break;
            }
        }
        if !up {
            eprintln!("KNOCK wall {k}: never 2.5 m up on the face");
            g.learn_end(0);
            continue;
        }
        for _ in 0..60 {
            g.step();
            g.events.clear();
        }
        let mut off_by = "nothing";
        for knock in ["pistol", "tap", "crate", "three taps"] {
            let before = low(&g);
            let torso = g.spiders[0].spider.torso;
            let abdomen = g.spiders[0].spider.abdomen;
            let (tp, _, _, _) = g.spiders[0].spider.torso_state(&g.world);
            let into = -n;
            match knock {
                "pistol" => {
                    for _ in 0..7 {
                        g.shot_hit(torso, tp + n * 0.1, into, 1);
                        for _ in 0..crate::FIRE_TICKS {
                            g.step();
                            g.events.clear();
                        }
                    }
                }
                "tap" => g.knock_over(torso, tp, n),
                "crate" => {
                    if let Some(c) = crate_body {
                        let ap = g
                            .world
                            .body(abdomen)
                            .map_or(tp, |b| Vec3::from(b.position()));
                        if let Ok(mut b) = g.world.body_mut(c) {
                            let _ = b.set_position(v3(ap + n * 2.2), oxijolt::Activation::Activate);
                            let _ = b.set_linear_velocity((into * crate::FLING).into());
                            let _ = b.set_angular_velocity(oxijolt::Vec3::ZERO);
                        }
                    }
                }
                _ => {
                    for _ in 0..3 {
                        let (tp, _, _, _) = g.spiders[0].spider.torso_state(&g.world);
                        g.knock_over(torso, tp, n);
                        for _ in 0..12 {
                            g.step();
                            g.events.clear();
                        }
                    }
                }
            }
            let mut fell = false;
            for _ in 0..(4.0 / DT) as u32 {
                g.step();
                g.events.clear();
                if low(&g) < before - 1.5 {
                    fell = true;
                    break;
                }
            }
            eprintln!(
                "KNOCK wall {k}: {knock}: {} (its whole body {:.2} m up before, {:.2} m after, {} feet on the face)",
                if fell { "off" } else { "held" },
                before,
                low(&g),
                g.spiders[0].climb.stuck_on(n)
            );
            if fell {
                off_by = knock;
                break;
            }
        }
        tally.push(format!("wall {k} off by {off_by}"));
        g.learn_end(0);
    }
    eprintln!("KNOCK: {}", tally.join("; "));
}
