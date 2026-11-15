//! Falls (D-175; the owner, 2026-11-14: "oh players should die when jumping off of large heights
//! ... medium heights you fall and roll like coming off the motorbike"): a player dropped from a
//! height onto the floor, a car's roof or a slope, and how they came down.

use super::*;

/// Where these measures stand: the far floor east of the town (its top at 0).
const AT: Vec3 = Vec3::new(1000.0, 0.0, 0.0);

/// What a fall comes down onto.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Onto {
    /// The far floor.
    Floor,
    /// A parked sedan's roof.
    Roof,
    /// A slab sloping this many degrees, its top at the floor's height plus 1 m where they land.
    Slope(f32),
}

/// How one fall went.
#[derive(Debug, Default, Clone)]
pub(super) struct Fall {
    /// The fastest they went down (m/s), and the fastest into what they landed on along its face's
    /// normal (m/s), the tick they met it.
    pub down: f32,
    pub into: f32,
    /// What they were at the end ("walk", "thrown", "dead"), whether they were thrown (rolled) at
    /// all and for how long (s), and how far they went across the ground from where they landed (m).
    pub end: &'static str,
    pub rolled: Option<f32>,
    pub across: f32,
    /// Whether they died, and of what.
    pub died: bool,
}

fn mode_word(m: Mode) -> &'static str {
    match m {
        Mode::Walk => "walk",
        Mode::Thrown { .. } => "thrown",
        Mode::Dead { .. } => "dead",
        _ => "other",
    }
}

/// Player 0's body: their feet on foot, their thrown body, their corpse's head dead.
fn body_at(g: &Game) -> Option<Vec3> {
    match g.players[0].mode {
        Mode::Walk => g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position())),
        Mode::Thrown { body, .. } => pose(&g.world, body).map(|p| p.0),
        Mode::Dead { obj, .. } => g
            .objs
            .get(obj)
            .and_then(|o| o.body)
            .and_then(|b| pose(&g.world, b))
            .map(|p| p.0),
        _ => None,
    }
}

/// A game on the far floor with one player (the horde and the spiders sent away), `onto` set up
/// there, a step taken; where to land (on its top).
pub(super) fn set_up(onto: Onto) -> (Game, Vec3) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 60.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(AT.x, -1.0, AT.z))
                .friction(0.9),
        )
        .unwrap();
    let land = match onto {
        Onto::Floor => AT,
        Onto::Slope(deg) => {
            // (a slab 12 m by 12 m, 1 m thick, turned about x; its top's middle 1 m up)
            let r = Quat::from_rotation_x(deg.to_radians());
            let top = Vec3::new(0.0, 1.0, 0.0);
            let centre = AT + top - r * Vec3::new(0.0, 0.5, 0.0);
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(6.0, 0.5, 6.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(v3(centre))
                        .rotation(r.into())
                        .friction(0.9),
                )
                .unwrap();
            AT + top
        }
        Onto::Roof => AT,
    };
    crate::tests::smart::clear(&mut g);
    g.step();
    let land = if onto == Onto::Roof {
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "sedan")
            .expect("a sedan");
        let group = g.vehs[slot].group;
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        let slot = g
            .spawn_vehicle("sedan", file, group, AT, 0.0, false, None)
            .unwrap();
        for _ in 0..90 {
            g.step();
        }
        // (the roof's top, by a ray down over its middle)
        let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let over = cp + cr * Vec3::new(0.0, 0.0, -0.18) + Vec3::Y * 5.0;
        let hit = g
            .world
            .cast_ray(
                &oxijolt::RayCast::new(v3(over), oxijolt::Vec3::new(0.0, -6.0, 0.0)),
                &QueryFilter::new(),
            )
            .ok()
            .flatten()
            .expect("the roof");
        over - Vec3::Y * hit.distance
    } else {
        land
    };
    (g, land)
}

/// Player 0 let go `height` m over `land` (their feet), drifting `drift` m/s along +x, followed
/// `secs` s.
pub(super) fn fall(onto: Onto, height: f32, drift: f32, secs: f32) -> Fall {
    let (mut g, land) = set_up(onto);
    let cid = g.players[0].character.expect("standing");
    // (from `drift`'s run-up, so they land over `land`: t = sqrt(2h/g))
    let gravity = g.settings.foot().gravity;
    let t = (2.0 * height / gravity).sqrt();
    let from = land - Vec3::X * drift * t + Vec3::Y * height;
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(from))
        .unwrap();
    g.players[0].vel = Vec3::X * drift;
    g.players[0].flying = true;
    let mut f = Fall {
        end: "walk",
        ..Default::default()
    };
    let mut landed: Option<Vec3> = None;
    let mut thrown_at: Option<usize> = None;
    let mut last_vel = Vec3::X * drift;
    for i in 0..(secs / DT) as usize {
        g.step();
        let p = &g.players[0];
        if p.mode == Mode::Walk {
            let v = p.vel;
            f.down = f.down.max(-v.y);
            // (the tick they met the ground: what the walk asked against what it kept)
            if let Some(c) = p.character.and_then(|c| g.world.character(c).ok())
                && landed.is_none()
                && c.ground_state() == oxijolt::GroundState::OnGround
                && last_vel.y < -1.0
            {
                let n = Vec3::from(c.ground_normal()).normalize_or_zero();
                let n = if n.length() > 0.5 { n } else { Vec3::Y };
                let under = Vec3::from(c.ground_velocity());
                f.into = f.into.max(-((last_vel - under).dot(n)));
                landed = body_at(&g);
            }
            last_vel = v;
        }
        if matches!(p.mode, Mode::Thrown { .. }) && thrown_at.is_none() {
            thrown_at = Some(i);
            landed = landed.or(body_at(&g));
        }
        if thrown_at.is_some() && f.rolled.is_none() && p.mode == Mode::Walk {
            f.rolled = Some((i - thrown_at.unwrap()) as f32 * DT);
        }
        f.died |= matches!(p.mode, Mode::Dead { .. });
        if f.died && landed.is_none() {
            landed = body_at(&g);
        }
    }
    if thrown_at.is_some() && f.rolled.is_none() {
        f.rolled = Some(secs);
    }
    f.end = mode_word(g.players[0].mode);
    if let (Some(a), Some(b)) = (landed, body_at(&g)) {
        f.across = (b - a).with_y(0.0).length();
    }
    f
}

fn list(k: &str, or: &str) -> Vec<f32> {
    std::env::var(k)
        .unwrap_or_else(|_| or.to_string())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect()
}

/// `cargo test -p play --release falls_measured -- --ignored --nocapture`: player 0 dropped from
/// each height (`FALL_HEIGHTS`, m) onto the floor, straight down and drifting (`FALL_DRIFTS`, m/s),
/// and from `FALL_ONTO_HEIGHTS` onto a sedan's roof and a 30° and a 45° slope.
#[test]
#[ignore]
fn falls_measured() {
    let secs = 5.0;
    for drift in list("FALL_DRIFTS", "0,6") {
        for h in list("FALL_HEIGHTS", "2,3,4,5,6,8,9.5,10,10.5,12,15,25") {
            let f = fall(Onto::Floor, h, drift, secs);
            println!(
                "FALL floor from {h} m ({:.0} ft) drifting {drift} m/s: down at {:.1} m/s, {:.1} into the floor; rolled {:?} s; ends {} {:.2} m on; died {}",
                h * 3.281,
                f.down,
                f.into,
                f.rolled,
                f.end,
                f.across,
                f.died
            );
        }
    }
    for onto in [Onto::Roof, Onto::Slope(30.0), Onto::Slope(45.0)] {
        for h in list("FALL_ONTO_HEIGHTS", "5,8,12,15") {
            let f = fall(onto, h, 0.0, secs);
            println!(
                "FALL {onto:?} from {h} m ({:.0} ft): down at {:.1} m/s, {:.1} into it along its normal; rolled {:?} s; ends {} {:.2} m on; died {}",
                h * 3.281,
                f.down,
                f.into,
                f.rolled,
                f.end,
                f.across,
                f.died
            );
        }
    }
}

/// D-175: onto the floor, straight down, from 3.5 m they land on their feet; from 4.5 m and 9.5 m
/// they are thrown down, roll and get up, alive; from 10.5 m they die where they land. Drifting
/// 6 m/s from 6 m they roll on across the ground.
#[test]
fn a_fall_kills_from_ten_metres_and_rolls_from_four() {
    let mut rows = Vec::new();
    for (h, drift) in [
        (3.5f32, 0.0f32),
        (4.5, 0.0),
        (9.5, 0.0),
        (10.5, 0.0),
        (6.0, 6.0),
    ] {
        let f = fall(Onto::Floor, h, drift, 5.0);
        println!(
            "FALLS floor from {h} m ({:.0} ft) drifting {drift} m/s: down at {:.1} m/s; rolled {:?} s; ends {} {:.2} m on; died {}",
            h * 3.281,
            f.down,
            f.rolled,
            f.end,
            f.across,
            f.died
        );
        rows.push((h, drift, f));
    }
    for (h, drift, f) in rows {
        match h {
            h if h < 4.0 => assert!(
                f.rolled.is_none() && !f.died && f.end == "walk",
                "{h} m: on their feet"
            ),
            h if h < 10.0 => {
                assert!(
                    f.rolled.is_some() && !f.died && f.end == "walk",
                    "{h} m: rolled and up"
                );
                if drift > 0.0 {
                    assert!(
                        f.across > 2.0,
                        "rolled on across the ground: {:.2} m",
                        f.across
                    );
                }
            }
            _ => assert!(
                f.died && f.rolled.is_none(),
                "{h} m: dead where they landed"
            ),
        }
    }
}

/// D-175: onto a parked sedan's roof and onto slopes, by the speed into the face along its normal:
/// the roof from 8 m rolls them, from 12 m kills; a 45° slope from 12 m only rolls them (its normal
/// takes 0.71 of the speed), a 30° one from 15 m kills.
#[test]
fn onto_a_roof_or_a_slope_by_the_speed_into_its_face() {
    let roof8 = fall(Onto::Roof, 8.0, 0.0, 4.0);
    let roof12 = fall(Onto::Roof, 12.0, 0.0, 4.0);
    let slope45 = fall(Onto::Slope(45.0), 12.0, 0.0, 4.0);
    let slope30 = fall(Onto::Slope(30.0), 15.0, 0.0, 4.0);
    for (what, f) in [
        ("the roof from 8 m", &roof8),
        ("the roof from 12 m", &roof12),
        ("a 45° slope from 12 m", &slope45),
        ("a 30° slope from 15 m", &slope30),
    ] {
        println!(
            "FALLS onto {what}: down at {:.1} m/s; rolled {:?} s; ends {}; died {}",
            f.down, f.rolled, f.end, f.died
        );
    }
    assert!(roof8.rolled.is_some() && !roof8.died);
    assert!(roof12.died);
    assert!(slope45.rolled.is_some() && !slope45.died);
    assert!(slope30.died);
}

/// The town with one player, the horde and the spiders sent away, a step taken.
fn town() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    crate::tests::smart::clear(&mut g);
    g.step();
    g
}

/// The first solid a ray straight down from `over` meets: where.
fn down_to(g: &Game, over: Vec3) -> Option<Vec3> {
    let ray = oxijolt::RayCast::new(v3(over), oxijolt::Vec3::new(0.0, -60.0, 0.0));
    g.world
        .cast_ray(&ray, &QueryFilter::new())
        .ok()
        .flatten()
        .map(|h| over - Vec3::Y * h.distance)
}

/// Player 0 set standing at `at`, then walking along `way` (run held) for up to `secs` s: how high
/// they started over where they ended, how they ended, whether they rolled or died.
fn walk_off(g: &mut Game, at: Vec3, way: Vec3, secs: f32) -> (f32, &'static str, bool, bool) {
    let cid = g.players[0].character.expect("standing");
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(at + Vec3::Y * 0.05))
        .unwrap();
    g.players[0].vel = Vec3::ZERO;
    for _ in 0..10 {
        g.step();
    }
    let top = body_at(g).map_or(at.y, |b| b.y);
    let yaw = (-way.x).atan2(-way.z);
    let (mut rolled, mut died) = (false, false);
    // (where they came down: their body as they rolled or died, else where they stand at the end)
    let mut down: Option<f32> = None;
    for i in 0..(secs / DT) as usize {
        let p = &mut g.players[0];
        p.input.yaw = yaw;
        p.input.f = if i < 300 { 1.0 } else { 0.0 };
        p.input.run = true;
        g.step();
        if std::env::var_os("FALLS_TRACE").is_some() && i % 15 == 0 {
            println!(
                "FALLSTRACE {i}: {:?} {}",
                body_at(g),
                mode_word(g.players[0].mode)
            );
        }
        rolled |= matches!(g.players[0].mode, Mode::Thrown { .. });
        died |= matches!(g.players[0].mode, Mode::Dead { .. });
        if (rolled || died) && down.is_none() {
            down = body_at(g).map(|b| b.y);
        }
    }
    g.players[0].input.f = 0.0;
    let bottom = down.or(body_at(g).map(|b| b.y)).unwrap_or(f32::NAN);
    (top - bottom, mode_word(g.players[0].mode), rolled, died)
}

/// D-175: off the loop's top (its road 39.2 m up), walked off its side: dead where they land. Off
/// the court house's front steps: on their feet. Off its roof's front edge, walked off: thrown down,
/// rolled, up again.
#[test]
fn off_the_loops_top_the_court_house_steps_and_its_roof() {
    use crate::coaster::{AT as LOOP, frame, shift, size};
    let mut g = town();
    let ([x, z], _) = LOOP;
    let (base, turn) = frame(g.floor_at(x, z, 2.0));
    let (high, _, top_z) = size();
    let top = down_to(
        &g,
        base + turn * Vec3::new(-shift() / 2.0, high + 6.0, top_z),
    )
    .expect("the loop's top");
    let (drop, end, rolled, died) = walk_off(&mut g, top, turn * Vec3::X, 8.0);
    println!(
        "FALLS off the loop's top ({:.1} m up): fell {drop:.1} m ({:.0} ft); rolled {rolled}, died {died}, ends {end}",
        top.y,
        drop * 3.281
    );
    assert!(died, "off the loop's top: dead");

    // the court house's front steps (its podium 0.75 m over the street), walked down and off
    use crate::city::COURT;
    let mut g = town();
    let mid = (COURT[1] + COURT[3]) / 2.0;
    let podium = down_to(&g, Vec3::new(COURT[2] + 1.0, 4.0, mid)).expect("the podium");
    let (drop, end, rolled, died) = walk_off(&mut g, podium, Vec3::X, 4.0);
    println!(
        "FALLS off the court house's steps (from {:.2} m up): down {drop:.2} m; rolled {rolled}, died {died}, ends {end}",
        podium.y
    );
    assert!(
        !rolled && !died && end == "walk",
        "off the steps: on their feet"
    );

    // its roof's front edge (over the portico, its fascia's top), walked off it
    let mut g = town();
    let roof = down_to(&g, Vec3::new(-59.8, 30.0, mid)).expect("the roof");
    let (drop, end, rolled, died) = walk_off(&mut g, roof, Vec3::X, 8.0);
    println!(
        "FALLS off the court house's roof ({:.2} m up): fell {drop:.1} m ({:.0} ft); rolled {rolled}, died {died}, ends {end}",
        roof.y,
        drop * 3.281
    );
    assert!(
        rolled && !died && end == "walk",
        "off the roof: rolled and up"
    );
}

/// D-175: a thrown body that comes down as hard as a fall that kills dies as it would: thrown down
/// by a fall from 5 m (rolled), its body set 15 m up as it tumbles (the test's stand-in for going
/// over an edge), it dies where it lands.
#[test]
fn a_thrown_body_that_lands_this_hard_dies() {
    let (mut g, land) = set_up(Onto::Floor);
    let cid = g.players[0].character.expect("standing");
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(land + Vec3::Y * 5.0))
        .unwrap();
    g.players[0].flying = true;
    let mut body = None;
    for _ in 0..120 {
        g.step();
        if let Mode::Thrown { body: b, .. } = g.players[0].mode {
            body = Some(b);
            break;
        }
    }
    let body = body.expect("thrown down by the fall");
    let _ = g
        .world
        .body_mut(body)
        .map(|mut b| b.set_position(v3(land + Vec3::Y * 15.0), oxijolt::Activation::Activate));
    let mut died = false;
    let mut fastest = 0.0f32;
    for i in 0..240 {
        g.step();
        died |= matches!(g.players[0].mode, Mode::Dead { .. });
        if let Mode::Thrown { body, .. } = g.players[0].mode {
            let v = g
                .world
                .body(body)
                .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
            fastest = fastest.max(-v.y);
            if std::env::var_os("FALLS_TRACE").is_some() && i % 5 == 0 {
                println!(
                    "FALLSTRACE thrown {i}: vy {:.2} at {:?}",
                    v.y,
                    pose(&g.world, body).map(|p| p.0)
                );
            }
        }
    }
    println!("FALLS a thrown body from 15 m: down at {fastest:.1} m/s at the most; died {died}");
    assert!(died);
}
