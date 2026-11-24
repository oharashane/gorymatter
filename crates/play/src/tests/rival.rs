//! The robot rival on the race track (D-173): its racing line, its laps at each level in the
//! sedan, the roadster and the cyber truck, easy's mistakes, an electric's charge in the pit lane,
//! the board by the pit lane out of every car's way, a race against it from the board to the
//! finish, and what one robot racing costs the step.
//!
//!     cargo test -p play --release rival -- --test-threads=3
//!     RIVAL_MODELS=sedan,roadster,cyber RIVAL_LAPS=3 cargo test -p play --release rival_laps -- --ignored --nocapture

use super::*;
use crate::rival::{Level, ROBOT_ID};

/// A game stepped once (the track made) with a named player standing at the town's start.
fn game() -> (Game, u32) {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let id = crate::laps::tests::joined(&mut g, "Ann");
    g.step();
    (g, id)
}

/// The robot in a `model` of its own in the grid's second box at `level`, its racer set: its slot.
pub(crate) fn robot_on_grid(g: &mut Game, model: &'static str, level: Level) -> usize {
    let track = g.city.track.clone().unwrap();
    let (at, way) = track.grid[1];
    let slot = g
        .spawn_race_car(
            model,
            at,
            way.x.atan2(way.z).to_degrees(),
            Some("metal:gold".into()),
            None,
            true,
        )
        .expect("the robot's car");
    g.give_robot(slot);
    if let Some(i) = g.robots.in_seat(slot) {
        g.robots.list[i].role = crate::robot::Role::Racer;
    }
    g.rival.robot_slot = Some(slot);
    let r = g.racer(slot, level);
    g.rival.racer = Some(r);
    slot
}

/// The racing line: round the track's middle, inside its edges with the margins, its apexes at
/// the inner edge, its bends no tighter than the middle's, and the speeds a sedan's grip gives.
#[test]
fn the_racing_line_keeps_inside_the_track_and_bends_less_than_its_middle() {
    let (mut g, _) = game();
    let line = g.rival.line_for(&g.city, 0.95);
    let n = line.len();
    let h0 = g.city.half + city::HW_VERGE;
    let (mut inside, mut most_in, mut most_out) = (true, f32::MAX, f32::MIN);
    for i in 0..n {
        let d = city::out_of(line.at(i, 0.0), h0);
        most_in = most_in.min(d - city::TRACK_IN);
        most_out = most_out.max(d - city::TRACK_IN);
        inside &= d >= city::TRACK_IN + line.margins[0] - 0.05
            && d <= city::TRACK_OUT - line.margins[1] + 0.05;
    }
    let tightest = line.bend.iter().copied().fold(0.0f32, f32::max);
    let middle_r = city::TRACK_RADIUS + city::TRACK_WIDTH / 2.0;
    let len: f32 = (0..n)
        .map(|i| (line.at(i + 1, 0.0) - line.at(i, 0.0)).length())
        .sum();
    let s = g.racer(0, Level::Hard);
    let best = crate::rival::style(1.0);
    let speeds = line.speeds(g.grip_of(0) * best.grip, best.brake, 120.0);
    let slowest = speeds.iter().copied().fold(f32::MAX, f32::min);
    println!(
        "RIVAL line: {n} points {:.3} m apart, {len:.1} m round (the middle {:.1} m), {most_in:.2} to {most_out:.2} m out of the inner edge, tightest bend radius {:.1} m (the middle's {middle_r:.1} m); slowest {:.1} m/s ({:.1} mph) at the {}'s grip {:.3}; racer {} points",
        line.step,
        g.city.track.as_ref().unwrap().lap,
        1.0 / tightest,
        slowest,
        slowest * 2.23694,
        g.vehs[0].model,
        g.grip_of(0),
        s.line.len()
    );
    assert!(inside, "the line leaves the track");
    assert!(
        1.0 / tightest > middle_r * 1.15,
        "the line bends as tight as the middle"
    );
    assert!(
        (1.0 / tightest - line.radius).abs() < 3.0,
        "its corners not the arcs it was measured with"
    );
    assert!(
        most_in < line.margins[0] + 0.3 && most_out > city::TRACK_WIDTH - line.margins[1] - 0.3
    );
}

/// One robot's laps at `level` in `model`, from a standstill in the grid's second box, `laps` laps
/// (an electric's battery filled at each line crossing when `fill`): each lap's ticks, easy's
/// mistakes, ticks off the track, and its pit stops.
thread_local! {
    /// The robot's motor at its hottest in the last `robot_laps_with` (°C, fire4).
    static LAST_MOTOR: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
    /// A petrol car's engine at its hottest in the last `robot_laps_with` (its share of the way to
    /// failing, D-188's fourth addition).
    static LAST_ENGINE: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

/// fire4: a robot never overheats its car (the coordinator: "robots are perfect"; the owner's
/// motor overheats at 95% of the pedal in about 30 s): racing hard three laps from the grid, its
/// battery kept full, the roadster's and the cyber truck's motors stay under the warning; and the
/// sedan's engine (D-188's fourth addition) under its smoke.
#[test]
fn a_robot_never_overheats_its_car() {
    for model in ["roadster", "cyber", "sedan"] {
        let (ticks, _, _, _, _, upright) = robot_laps(model, Level::Hard, 3, true);
        if model == "sedan" {
            let most = LAST_ENGINE.with(|m| m.get());
            println!(
                "RIVAL hard {model}: laps {:?} s, its engine at most {most:.2} of the way to failing (the smoke from {:.2})",
                ticks
                    .iter()
                    .map(|t| (*t as f32 * DT * 100.0).round() / 100.0)
                    .collect::<Vec<_>>(),
                crate::overheat::SMOKE_FROM
            );
            assert!(upright && ticks.len() >= 3, "{model} did not finish");
            assert!(
                most < crate::overheat::SMOKE_FROM,
                "{model}'s engine at {most}"
            );
            continue;
        }
        let most = LAST_MOTOR.with(|m| m.get());
        println!(
            "RIVAL hard {model}: laps {:?} s, its motor at most {most:.0} °C (the warning {:.0} °C)",
            ticks
                .iter()
                .map(|t| (*t as f32 * DT * 100.0).round() / 100.0)
                .collect::<Vec<_>>(),
            crate::battery::MOTOR_WARN
        );
        assert!(upright && ticks.len() >= 3, "{model} did not finish");
        assert!(
            most < crate::battery::MOTOR_WARN,
            "{model}'s motor at {most} °C"
        );
    }
}

fn robot_laps(
    model: &'static str,
    level: Level,
    laps: usize,
    fill: bool,
) -> (Vec<u64>, u32, u32, u32, u32, bool) {
    robot_laps_with(model, level, laps, fill, None, None, None).0
}

/// `robot_laps` with the car's lap record set (s, as the records file would hold it), the
/// robot's own best in it known (s) and what its laps said its best would be (s): the laps, and
/// the robot's target, its pace at the end and its best and guess afterwards.
#[allow(clippy::type_complexity)]
fn robot_laps_with(
    model: &'static str,
    level: Level,
    laps: usize,
    fill: bool,
    record: Option<f32>,
    best: Option<f32>,
    guess: Option<f32>,
) -> (
    (Vec<u64>, u32, u32, u32, u32, bool),
    Option<f32>,
    f32,
    (Option<f32>, Option<f32>),
) {
    let (mut g, _) = game();
    if let Some(r) = record {
        let (date, at) = crate::laps::today();
        g.records.lap(
            crate::laps::Lap {
                name: "Owner".into(),
                model: model.into(),
                ticks: (r / DT).round() as u64,
                date,
                at,
            },
            false,
        );
    }
    if let Some(b) = best {
        g.rival.best.insert(model, b);
    }
    if let Some(b) = guess {
        g.rival.guess.insert(model, b);
    }
    let slot = robot_on_grid(&mut g, model, level);
    for _ in 0..60 {
        g.step();
    }
    // (an electric's battery left to run down: a race of `laps` laps, so it charges as it must)
    if !fill {
        g.race.robot = true;
        g.race.next_laps = Some(laps as u32);
        g.race.phase = Some(crate::race::Phase::Lights(
            g.tick - crate::race::LAMPS * crate::race::LAMP,
        ));
        g.step();
    }
    if let Some(r) = g.rival.racer.as_mut() {
        r.go = true;
        r.charge_at_go = Some(1.0);
    }
    let mut seen = 0usize;
    let mut upright = true;
    for _ in 0..((laps as f32 * 140.0 + 30.0) / DT) as usize {
        g.step();
        let Some(r) = g.rival.racer.as_ref() else {
            break;
        };
        if r.lap_ticks.len() > seen {
            seen = r.lap_ticks.len();
            if fill {
                g.vehs[slot].battery.charge = 1.0;
                g.vehs[slot].battery.limp = false;
            }
        }
        if seen >= laps {
            break;
        }
        if g.tilt(seats::Car::Jolt(slot)) > 60.0 {
            upright = false;
            println!(
                "RIVAL {model}: tipped over {:.1} s in, {seen} laps done, its motor at {:.0} °C",
                g.tick as f32 * DT,
                g.vehs[slot].battery.motor
            );
            break;
        }
    }
    // (the robot's motor at its hottest, fire4: a robot never overheats its car)
    let most = g.vehs[slot].battery.motor_most;
    LAST_MOTOR.with(|m| m.set(most));
    let engine = crate::overheat::share_of(g.vehs[slot].heat.most, crate::overheat::ENGINE_FAILS);
    LAST_ENGINE.with(|m| m.set(engine));
    if !g.vehs[slot].file.engine.electric {
        println!("RIVAL {model}: its engine at most {engine:.2} of the way to failing");
    }
    if g.vehs[slot].file.engine.electric {
        println!("RIVAL {model}: its motor at most {most:.0} °C");
    }
    let r = g.rival.racer.as_ref().unwrap();
    (
        (
            r.lap_ticks.clone(),
            r.mistakes,
            r.corners,
            r.off_track,
            r.pits,
            upright,
        ),
        r.target,
        r.pace,
        (
            g.rival.best.get(model).copied(),
            g.rival.guess.get(model).copied(),
        ),
    )
}

/// The measure: each model's laps at each level (`RIVAL_MODELS`, `RIVAL_LEVELS`, `RIVAL_LAPS`;
/// `RIVAL_FILL=0` lets an electric's battery run down as it would).
#[test]
#[ignore = "a measure: cargo test -p play --release rival_laps -- --ignored --nocapture"]
fn rival_laps() {
    let models = std::env::var("RIVAL_MODELS").unwrap_or_else(|_| "sedan,roadster,cyber".into());
    let levels = std::env::var("RIVAL_LEVELS").unwrap_or_else(|_| "hard,medium,easy".into());
    let laps: usize = std::env::var("RIVAL_LAPS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let fill = std::env::var("RIVAL_FILL").map_or(true, |v| v != "0");
    let lap_m = {
        let (g, _) = game();
        g.city.track.as_ref().unwrap().lap
    };
    for m in models.split(',') {
        let model: &'static str = Box::leak(m.to_string().into_boxed_str());
        for l in levels.split(',') {
            let level = Level::parse(l).unwrap();
            let (ticks, mistakes, corners, off, pits, upright) =
                robot_laps(model, level, laps, fill);
            let secs: Vec<f32> = ticks.iter().map(|t| *t as f32 * DT).collect();
            let flying: Vec<f32> = secs.iter().skip(1).copied().collect();
            let best = flying.iter().copied().fold(f32::INFINITY, f32::min);
            let mean = if flying.is_empty() {
                f32::NAN
            } else {
                flying.iter().sum::<f32>() / flying.len() as f32
            };
            println!(
                "RIVAL {model} {}: laps {:?} s (the first from a standstill), best flying {best:.2} s, mean flying {mean:.2} s = {:.1} mph on the middle line's {lap_m:.0} m; mistakes {mistakes} in {corners} corners; {:.1} s off the track; {pits} pit stops; upright {upright}",
                level.name(),
                secs.iter()
                    .map(|t| (t * 100.0).round() / 100.0)
                    .collect::<Vec<_>>(),
                lap_m / mean * 2.23694,
                off as f32 * DT,
            );
        }
    }
}

/// The measure behind `rival::PAD_PULL` and `PAD_POWER`: each model's pull round the 30 m skid
/// pad, its run on the flat and its stop from 100 km/h (trackspec's pad and straight), against its
/// file's grip.
#[test]
#[ignore = "a measure: cargo test -p play --release rival_grip -- --ignored --nocapture"]
fn rival_grip() {
    let models = std::env::var("RIVAL_MODELS").unwrap_or_else(|_| "sedan,roadster,cyber".into());
    for m in models.split(',') {
        let model: &'static str = Box::leak(m.to_string().into_boxed_str());
        let (g30, kmh) = super::trackspec::skid_pad(model, false, 30.0);
        let (to100, top) = super::trackspec::straight(model, false);
        // braking from 100 km/h, the brake full, steering nothing: its mean deceleration
        let mut rig = super::fishtail::Rig::new(model);
        rig.up_to(100.0, 40.0);
        let (p0, _, _) = rig.pose();
        let v0 = rig.forward();
        let mut t = 0.0f32;
        while rig.forward() > 1.0 && t < 20.0 {
            rig.step(-1.0, 0.0);
            t += DT;
        }
        let (p1, _, _) = rig.pose();
        let stop = (p1 - p0).with_y(0.0).length();
        let decel = v0 * v0 / (2.0 * stop.max(0.1));
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        println!(
            "RIVAL grip {model}: the 30 m pad {g30:.3} g at {kmh:.1} km/h; its file's grip {:.3} (rear {:.3}): {:.3} of it; 0-100 km/h {to100:.2} s, top {top:.1} km/h ({:.1} mph); from {:.1} km/h braked to a stop in {stop:.1} m, {t:.2} s: {decel:.2} m/s²",
            file.wheels.grip,
            file.wheels.rear_grip,
            g30 / file.wheels.grip,
            top / 1.609,
            v0 * 3.6
        );
    }
}

/// A way cars go: its points every half metre, and how far either side of them a car's middle
/// may be (m).
struct Way {
    name: String,
    points: Vec<Vec3>,
    across: f32,
}

/// Points every half metre from `a` to `b` (flat).
fn line(a: Vec3, b: Vec3) -> Vec<Vec3> {
    let n = ((b - a).with_y(0.0).length() / 0.5).ceil().max(1.0) as usize;
    (0..=n)
        .map(|i| a.lerp(b, i as f32 / n as f32).with_y(0.0))
        .collect()
}

/// The ways cars go near the board: down the pit lane its whole width and out past the pit wall's
/// west end onto the track (the lane's way out reaches the track's inner edge), and back up it;
/// the pit wall's west end's taper; the robot's own way to each charging post and out; the
/// 18-wheeler leaving its pad; the north-west street's gate under the deck up to the lane and
/// turning down it either way at every radius from 6 to 20 m; every road a driver of the game's
/// keeps to (the whole town's, the trash trucks', the factory's deliveries'); and the track itself
/// across its width.
fn ways_near_the_board(g: &Game) -> Vec<Way> {
    let mut ways = Vec::new();
    let (lane, inner, edge) = g.pit_lane().unwrap();
    let wall = g.city.pits.as_ref().unwrap().charge[0][3] + city::CHARGE_WALL;
    let run = city::PIT_WALL_RUN;
    let half = city::PITS_HALF;
    // the lane between the boxes' line and the pit wall, its whole width, from its east end out
    // past its west end and back
    let wide = (wall - inner) / 2.0;
    for (a, b) in [(run + 10.0, -run), (-run, run + 10.0)] {
        ways.push(Way {
            name: format!("the pit lane from x {a} to {b}"),
            points: line(Vec3::new(a, 0.0, lane), Vec3::new(b, 0.0, lane)),
            across: wide,
        });
    }
    // past the pit wall's end the lane runs out to the track's inner edge: anywhere between its
    // inner line and the track, out to the track and on along it
    let out_mid = (inner + edge) / 2.0;
    ways.push(Way {
        name: "the lane's way out past the pit wall's west end".into(),
        points: line(
            Vec3::new(-run, 0.0, out_mid),
            Vec3::new(-half - 30.0, 0.0, out_mid),
        ),
        across: (edge - inner) / 2.0,
    });
    for z in [inner + 1.3, lane, wall - 1.3] {
        ways.push(Way {
            name: format!("off the lane at z {z:.1} onto the track at its west end"),
            points: line(
                Vec3::new(-run, 0.0, z),
                Vec3::new(-half - 6.0, 0.0, edge + 4.0),
            ),
            across: 0.0,
        });
    }
    // the robot's way to each post and out
    for bay in 0..2 {
        let (_, path, _) = g
            .pit_path(bay, Vec3::new(half + 60.0, 0.0, edge + 6.0))
            .unwrap();
        let mut pts = Vec::new();
        for w in path.windows(2) {
            pts.extend(line(w[0], w[1]));
        }
        ways.push(Way {
            name: format!("the robot's way to charging bay {bay} and out"),
            points: pts,
            across: 0.0,
        });
    }
    // the 18-wheeler from its pad out of the lane (`rig_demo`'s marks)
    let p = g.city.pits.as_ref().unwrap();
    let mid = edge + city::TRACK_WIDTH / 2.0;
    let marks = [
        Vec3::new(p.rig_pad[0], 0.0, p.rig_pad[2]),
        Vec3::new(-run, 0.0, p.rig_pad[2]),
        Vec3::new(-half + 2.0, 0.0, mid),
    ];
    let mut pts = Vec::new();
    for w in marks.windows(2) {
        pts.extend(line(w[0], w[1]));
    }
    ways.push(Way {
        name: "the 18-wheeler from its pad out of the lane".into(),
        points: pts,
        across: 1.5,
    });
    // the north-west street's gate under the deck, up to the lane and down it either way
    let gate = g
        .city
        .track
        .as_ref()
        .unwrap()
        .gates
        .iter()
        .find(|q| q.name == "north-west street")
        .expect("the north-west street's gate");
    let (gate_x, gate_z) = (gate.mid.x, gate.mid.z);
    for from in [-6.0f32, 0.0, 6.0] {
        ways.push(Way {
            name: format!("up from the north-west gate, {from} m off its middle"),
            points: line(
                Vec3::new(gate_x + from, 0.0, gate_z - 10.0),
                Vec3::new(gate_x + from, 0.0, lane),
            ),
            across: 0.0,
        });
    }
    for west in [1.0f32, -1.0] {
        for r in [6.0f32, 10.0, 15.0, 20.0] {
            let start = Vec3::new(gate_x, 0.0, lane - r);
            let centre = start + Vec3::X * (-west * r);
            let pts: Vec<Vec3> = (0..=40)
                .map(|i| {
                    let a = std::f32::consts::FRAC_PI_2 * i as f32 / 40.0;
                    centre + Vec3::new(west * a.cos() * r, 0.0, a.sin() * r)
                })
                .collect();
            let last = *pts.last().unwrap();
            let mut all = pts.clone();
            all.extend(line(last, last + Vec3::X * (-west * 60.0)));
            ways.push(Way {
                name: format!(
                    "from the north-west gate turning {} down the lane, radius {r} m",
                    if west > 0.0 { "west" } else { "east" }
                ),
                points: all,
                across: 0.0,
            });
        }
    }
    for (name, roads) in [
        (
            "the whole town's roads",
            crate::autodrive::Roads::whole(&g.city, crate::cab::HIGHWAY),
        ),
        ("the trash trucks' roads", crate::trash::roads(&g.city)),
        ("the factory's roads", crate::factory::roads(&g.city)),
    ] {
        for (e, [a, b]) in roads.edges.iter().enumerate() {
            ways.push(Way {
                name: format!("{name}, edge {e}"),
                points: line(roads.nodes[*a], roads.nodes[*b]),
                across: roads.half[e],
            });
        }
    }
    // the track's north straight across its width
    ways.push(Way {
        name: "the track's north straight".into(),
        points: line(Vec3::new(60.0, 0.0, mid), Vec3::new(-160.0, 0.0, mid)),
        across: city::TRACK_WIDTH / 2.0,
    });
    ways
}

/// The owner, 2026-11-14, of a sign at the loop: "make sure signs are not possibly in the way of
/// cars" (D-145's addition), and the brief for this board: out of every car's way. The board is a
/// real body; a box the size of a car as tall as a truck (2.6 m across, 0.1 to 4.1 m up, 5 m long,
/// along its way) swept every 0.5 m along every way a car goes near it, across each way's width,
/// never meets it.
#[test]
fn the_rival_board_is_out_of_every_cars_way() {
    let (g, _) = game();
    let b = g.rival.board.as_ref().expect("the board");
    let (board, face) = (b.body, b.face);
    // (its footprint's corners)
    let w = crate::rival::SCREEN_WH[0] / 2.0 + 0.2;
    let corners: Vec<Vec3> = [(-1.0f32, 0.0f32), (1.0, 0.0), (1.0, -0.5), (-1.0, -0.5)]
        .iter()
        .map(|&(a, c)| face.with_y(0.0) + Vec3::new(a * w, 0.0, c))
        .collect();
    let car = Shape::new_box(oxijolt::Vec3::new(1.3, 2.0, 2.5)).unwrap();
    let (mut met, mut swept) = (Vec::new(), 0usize);
    let mut nearest: Vec<(f32, String)> = Vec::new();
    for way in ways_near_the_board(&g) {
        let room = way
            .points
            .iter()
            .flat_map(|p| corners.iter().map(move |c| (*c - *p).with_y(0.0).length()))
            .fold(f32::MAX, f32::min)
            - way.across
            - 1.3;
        nearest.push((room, way.name.clone()));
        if room > 40.0 {
            continue;
        }
        let offsets: Vec<f32> = if way.across > 1.3 {
            let k = ((way.across - 1.3) / 1.3).ceil() as i32;
            (-k..=k)
                .map(|i| i as f32 * (way.across - 1.3) / k as f32)
                .collect()
        } else {
            vec![0.0]
        };
        for wp in way.points.windows(2) {
            let d = (wp[1] - wp[0]).with_y(0.0);
            if d.length() < 1e-4 {
                continue;
            }
            let d = d.normalize();
            let side = Vec3::new(d.z, 0.0, -d.x);
            let rot = Quat::from_rotation_y(d.x.atan2(d.z));
            for off in &offsets {
                let p = wp[0] + side * *off;
                let y = g.floor_at(p.x, p.z, 3.0);
                let q = oxijolt::CollideShape::new(&car, v3(p.with_y(y + 2.1)), rot.into());
                swept += 1;
                let hits = g.world.collide_shape(&q, &QueryFilter::new()).unwrap();
                if hits.iter().any(|h| h.body == board) {
                    met.push(format!("{} at ({:.1}, {:.1})", way.name, p.x, p.z));
                    break;
                }
            }
        }
    }
    let (_, inner, _) = g.pit_lane().unwrap();
    nearest.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (room, name) in nearest.iter().take(10) {
        println!("RIVAL board: room {room:.1} m to the side of a car on {name}");
    }
    println!(
        "RIVAL board at ({:.1}, {:.1}), its face {:.1} m inside the lane's inner line, its screen's middle {:.2} m up: {swept} sweeps, met by {}: {met:?}",
        face.x,
        face.z,
        inner - face.z,
        face.y - g.floor_at(face.x, face.z + 2.0, 3.0),
        met.len()
    );
    assert!(met.is_empty(), "{met:?}");
}

/// A sedan as the game tunes it, made for a test at `at` facing `heading` (degrees), its engine
/// running, player `k` at its wheel: its slot.
fn seat_in_sedan(g: &mut Game, k: usize, at: Vec3, heading: f32) -> usize {
    let slot = g.vehs.len();
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
    tune(&mut file);
    let y = g.floor_at(at.x, at.z, 3.0);
    let s = g
        .spawn_vehicle(
            "sedan",
            file,
            slot as u32 + 1,
            at.with_y(y),
            heading,
            false,
            None,
        )
        .unwrap();
    g.enter_running(k, s).expect("in it");
    s
}

/// A car set down at `at` facing `heading` (degrees), still, its bodies with it.
fn set_car(g: &mut Game, slot: usize, at: Vec3, heading: f32) {
    let (p0, r0) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
    let y = g.floor_at(at.x, at.z, 3.0) + (p0.y - g.floor_at(p0.x, p0.z, p0.y + 1.0));
    let r1 = Quat::from_rotation_y(heading.to_radians());
    let to = |p: Vec3| at.with_y(y) + r1 * (r0.inverse() * (p - p0));
    let mut bodies = vec![g.vehs[slot].built.chassis];
    bodies.extend(
        g.vehs[slot]
            .built
            .panels
            .iter()
            .filter(|p| p.weld.is_some())
            .map(|p| p.body),
    );
    // (and whoever sits in it, the driver's seat body and the riders': a teleport moves everything;
    // left behind, a seat body was dragged after the car into its cabin and its weld broke under
    // the cabin cage's stiff panels, D-202 step two)
    bodies.extend(g.vehs[slot].seat.as_ref().map(|s| s.body));
    bodies.extend(
        g.riders
            .iter()
            .filter(|r| r.car == crate::seats::Car::Jolt(slot))
            .filter_map(|r| r.seat.as_ref().map(|s| s.body)),
    );
    for b in bodies {
        let Some((p, q)) = pose(&g.world, b) else {
            continue;
        };
        let mut body = g.world.body_mut(b).unwrap();
        let _ = body.set_position(v3(to(p)), oxijolt::Activation::Activate);
        let _ = body.set_rotation(
            (r1 * r0.inverse() * q).into(),
            oxijolt::Activation::Activate,
        );
        body.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, 0.0));
        body.set_angular_velocity(oxijolt::Vec3::new(0.0, 0.0, 0.0));
    }
}

/// From the board to the finish: Ann in a sedan beside the board looks at it and E picks easy,
/// medium, hard; 4 s on the robot's sedan is made in the grid's second box, a robot at its wheel;
/// Ann stopped in the pole box starts the count; at the go both are entered; Ann leaves the track
/// and is out 2 s later; the robot laps on and wins; the photo and the board say so, and the
/// track's boards play its one lap's count, its finish and its results (D-178); no record is kept
/// of its lap; its car goes 12 s after the race.
#[test]
fn a_robot_race_from_the_board_to_the_finish() {
    let (mut g, ann) = game();
    let k = g.players.iter().position(|p| p.id == ann).unwrap();
    let (lane, _, _) = g.pit_lane().unwrap();
    let face = g.rival.board.as_ref().unwrap().face;
    // beside the board in the lane, facing west, looking right at it
    let car = seat_in_sedan(&mut g, k, Vec3::new(face.x, 0.0, lane - 2.5), -90.0);
    for _ in 0..30 {
        g.step();
    }
    g.players[k].input.look = [-1.2, 0.0];
    assert_eq!(
        g.usable(k),
        Some(usable::Use::Rival),
        "E beside the board looking at it"
    );
    g.players[k].input.look = [0.0, 0.0];
    assert_ne!(
        g.usable(k),
        Some(usable::Use::Rival),
        "E looking ahead is the key's"
    );
    // (one lap, the robot race's own unless the lap buttons say otherwise: none pressed)
    assert_eq!(g.race.next_laps, None);
    for _ in 0..3 {
        g.use_it(k, usable::Use::Rival);
        g.step();
    }
    let picked = g.rival.state.clone();
    println!("RIVAL picked: {picked:?}");
    assert!(matches!(
        picked,
        crate::rival::State::Picking {
            level: Level::Hard,
            ..
        }
    ));
    let rows = g.rival_pages()[0].clone();
    assert!(rows.iter().any(|r| r.1.contains("[HARD]")), "{rows:?}");
    for _ in 0..((crate::rival::COMMIT + 0.5) / DT) as usize {
        g.step();
    }
    assert!(
        matches!(g.rival.state, crate::rival::State::Grid { .. }),
        "{:?}",
        g.rival.state
    );
    let robot = g.rival.robot_slot.expect("the robot's car");
    let track = g.city.track.clone().unwrap();
    let (box2, _) = track.grid[1];
    let at = pose(&g.world, g.vehs[robot].built.chassis).unwrap().0;
    println!(
        "RIVAL the robot's {} at ({:.1}, {:.1}), box 2 at ({:.1}, {:.1}), its robot {:?}, paint {:?}",
        g.vehs[robot].model,
        at.x,
        at.z,
        box2.x,
        box2.z,
        g.robots
            .in_seat(robot)
            .map(|i| g.robots.list[i].role.clone()),
        g.vehs[robot].paint
    );
    assert_eq!(g.vehs[robot].model, "sedan");
    assert!((at - box2).with_y(0.0).length() < 1.0);
    assert!(matches!(
        g.robots
            .in_seat(robot)
            .map(|i| g.robots.list[i].role.clone()),
        Some(crate::robot::Role::Racer)
    ));
    // Ann into the pole box (set there), still: the count
    let (pole, way) = track.grid[0];
    set_car(&mut g, car, pole, way.x.atan2(way.z).to_degrees());
    let mut counted = None;
    for _ in 0..120 {
        g.step();
        if matches!(g.race.phase(), crate::race::Phase::Waiting(_)) {
            counted = Some(g.tick);
            break;
        }
    }
    assert!(counted.is_some(), "no count with Ann in the pole box");
    assert!(g.race.robot);
    // the track's boards say its one lap as the count begins (the leaderboard for them all)
    g.step();
    let lb = g
        .screens
        .iter()
        .position(|s| s.feed == crate::screen::Feed::Laps)
        .expect("the leaderboard");
    let ready = g.screens[lb].play.clone().expect("the count's card");
    println!(
        "RIVAL the boards at the count: {} {:?}",
        ready.anim, ready.vars
    );
    assert_eq!(ready.anim, "race-ready");
    assert!(ready.vars.contains(&("laps".into(), "1 LAP".into())));
    let mut go = None;
    for _ in 0..((crate::race::WAIT + crate::race::LAMPS * crate::race::LAMP + 10) as usize) {
        g.step();
        if let crate::race::Phase::Racing(t) = g.race.phase() {
            go = Some(t);
            break;
        }
    }
    let go = go.expect("the go");
    let names: Vec<String> = g.race.entrants.iter().map(|e| e.name.clone()).collect();
    println!("RIVAL go at {go}: entered {names:?}, {} laps", g.race.laps);
    assert!(g.race.entrants.iter().any(|e| e.id == ann));
    assert!(
        g.race
            .entrants
            .iter()
            .any(|e| e.id == ROBOT_ID && e.name == "ROBOT")
    );
    assert_eq!(g.race.laps, 1);
    // Ann leaves the track: onto the highway beside the grid
    for _ in 0..120 {
        g.step();
    }
    // (on the highway's north straight past the pits' west end, off the track's grounds)
    let h0 = g.city.half + city::HW_VERGE;
    set_car(&mut g, car, Vec3::new(-150.0, 0.0, h0 + 10.0), -90.0);
    let left_at = g.tick;
    let mut out_at = None;
    for _ in 0..(5.0 / DT) as usize {
        g.step();
        if g.race.entrants.iter().any(|e| e.id == ann && e.out) {
            out_at = Some(g.tick);
            break;
        }
    }
    println!(
        "RIVAL Ann out {:?} s after leaving the track",
        out_at.map(|t| (t - left_at) as f32 * DT)
    );
    assert!(out_at.is_some(), "Ann left the track and raced on");
    // the robot laps and wins
    let mut done = None;
    for _ in 0..(120.0 / DT) as usize {
        g.step();
        if let crate::race::Phase::Done(t) = g.race.phase() {
            done = Some(t);
            break;
        }
    }
    let done = done.expect("the race over");
    let robot_e = g
        .race
        .entrants
        .iter()
        .find(|e| e.id == ROBOT_ID)
        .unwrap()
        .clone();
    println!(
        "RIVAL over at {done}: the robot {:?} ticks ({:?}), {} laps; Ann out; records {}",
        robot_e.finish,
        robot_e
            .finish
            .map(|f| crate::laps::lap_time(f.round() as u64)),
        robot_e.laps,
        g.records.by_model().len()
    );
    assert!(robot_e.finish.is_some(), "the robot did not finish");
    assert!(
        g.records.by_model().is_empty(),
        "the robot's lap kept as a record"
    );
    g.step();
    // the boards play its finish: the robot the winner, its car, its time
    let fin = g.screens[lb].play.clone().expect("the finish");
    println!(
        "RIVAL the boards at the finish: {} {:?}",
        fin.anim, fin.vars
    );
    assert_eq!(fin.anim, "race-finish");
    let time = crate::laps::lap_time(robot_e.finish.unwrap().round() as u64);
    assert!(fin.vars.contains(&("winner".into(), "ROBOT".into())));
    assert!(fin.vars.contains(&("car".into(), "SEDAN".into())));
    assert!(fin.vars.contains(&("time".into(), time.clone())));
    let last = g.rival.last.clone().expect("the result");
    assert!(last.robot.is_some() && last.you.is_none());
    let rows = g.rival_pages()[0].clone();
    println!(
        "RIVAL board after: {:?}",
        rows.iter().map(|r| r.1.trim_end()).collect::<Vec<_>>()
    );
    assert!(rows.iter().any(|r| r.1.contains("THE ROBOT WON")));
    let photo = g.photo_pages(true)[0].clone();
    assert!(photo.iter().any(|r| r.1.contains("ROBOT")), "{photo:?}");
    // its car goes 12 s after; the boards' results meanwhile, the robot first
    let mut first = None;
    for _ in 0..(13.0 / DT) as usize {
        g.step();
        if let Some(p) = g.screens[lb]
            .play
            .as_ref()
            .filter(|p| p.anim == "race-results")
        {
            first = p
                .vars
                .iter()
                .find(|(k, _)| k == "p1")
                .map(|(_, v)| v.clone());
        }
    }
    println!("RIVAL the boards' results: {first:?}");
    let first = first.expect("the results on the boards");
    assert!(
        first.starts_with("1 ROBOT") && first.contains("SEDAN") && first.ends_with(&time),
        "{first:?}"
    );
    assert!(
        pose(&g.world, g.vehs[robot].built.chassis).is_none(),
        "the robot's car stayed"
    );
    assert_eq!(g.rival.state, crate::rival::State::Idle);
}

/// On foot at the board: E, and 4 s on a sedan is made for you in the pole box and you are put at
/// its wheel, the robot's sedan beside it, and the count begins.
#[test]
fn on_foot_at_the_board_a_sedan_each() {
    let (mut g, ann) = game();
    let k = g.players.iter().position(|p| p.id == ann).unwrap();
    let b = g.rival.board.as_ref().unwrap();
    let (face, out) = (b.face, b.out);
    let spot = face.with_y(0.0) + out * 1.6;
    g.set_down(k, spot + Vec3::Y * (g.floor_at(spot.x, spot.z, 3.0) + 0.05));
    for _ in 0..30 {
        g.step();
    }
    g.look_at(k, face);
    assert_eq!(
        g.usable(k),
        Some(usable::Use::Rival),
        "on foot looking at the board"
    );
    g.use_it(k, usable::Use::Rival);
    for _ in 0..((crate::rival::COMMIT + 0.5) / DT) as usize {
        g.step();
    }
    // (zapped beside the sedan's door and in by it, D-193: waited out)
    let zapped = g.players[k]
        .transit
        .as_ref()
        .is_some_and(|t| t.way == crate::transit::Way::Zap);
    g.settle_transits();
    assert!(zapped, "zapped to the sedan, not put in it");
    let track = g.city.track.clone().unwrap();
    let (pole, _) = track.grid[0];
    let mine = match g.players[k].mode {
        Mode::Drive { veh } => veh,
        m => panic!("not driving: {:?}", matches!(m, Mode::Walk)),
    };
    let at = pose(&g.world, g.vehs[mine].built.chassis).unwrap().0;
    let robot = g.rival.robot_slot.unwrap();
    println!(
        "RIVAL on foot: Ann at the wheel of a {} at ({:.1}, {:.1}) (the pole box ({:.1}, {:.1})), the robot's {}",
        g.vehs[mine].model, at.x, at.z, pole.x, pole.z, g.vehs[robot].model
    );
    assert_eq!(g.vehs[mine].model, "sedan");
    assert_eq!(g.vehs[robot].model, "sedan");
    assert!((at - pole).with_y(0.0).length() < 1.0);
    // (still in the pole box, the count begins at once)
    assert!(
        matches!(
            g.rival.state,
            crate::rival::State::Race {
                level: Level::Easy,
                ..
            }
        ),
        "{:?}",
        g.rival.state
    );
    assert!(matches!(g.race.phase(), crate::race::Phase::Waiting(_)));
}

/// An electric's charge: the robot in a cyber truck, its battery at 60% at the go, two laps; it
/// pits at the end of the first, stops at a post, charges and goes on, and finishes.
#[test]
fn an_electric_robot_charges_in_the_pit_lane() {
    let (mut g, _) = game();
    let slot = robot_on_grid(&mut g, "cyber", Level::Hard);
    for _ in 0..60 {
        g.step();
    }
    // the race's go, as the lights' last tick leaves it (the robot on the grid entered by it),
    // two laps, the battery at 60%
    g.race.robot = true;
    g.race.next_laps = Some(2);
    g.race.phase = Some(crate::race::Phase::Lights(
        g.tick - crate::race::LAMPS * crate::race::LAMP,
    ));
    g.vehs[slot].battery.charge = 0.6;
    g.step();
    assert!(matches!(g.race.phase(), crate::race::Phase::Racing(_)));
    assert_eq!(g.race.laps, 2);
    if let Some(r) = g.rival.racer.as_mut() {
        r.go = true;
        r.charge_at_go = Some(g.vehs[slot].battery.charge);
    }
    let mut charged_at = None;
    let mut lowest = 1.0f32;
    let t0 = g.tick;
    for _ in 0..(260.0 / DT) as usize {
        g.step();
        let r = g.rival.racer.as_ref().unwrap();
        lowest = lowest.min(g.vehs[slot].battery.charge);
        if charged_at.is_none() && r.pit.as_ref().is_some_and(|p| p.charged) {
            charged_at = Some((g.tick, g.vehs[slot].battery.charge));
        }
        // (its laps counted into the entrant, as the race does)
        if r.lap_ticks.len() >= 2 {
            break;
        }
    }
    let r = g.rival.racer.as_ref().unwrap();
    println!(
        "RIVAL cyber's charge: laps {:?} s, pit stops {}, charged {:?} ({} s in), its battery at least {:.0}%, now {:.0}%",
        r.lap_ticks
            .iter()
            .map(|t| (*t as f32 * DT * 100.0).round() / 100.0)
            .collect::<Vec<_>>(),
        r.pits,
        charged_at.map(|(_, c)| (c * 100.0).round()),
        charged_at.map_or(0.0, |(t, _)| (t - t0) as f32 * DT),
        lowest * 100.0,
        g.vehs[slot].battery.charge * 100.0
    );
    assert_eq!(r.pits, 1, "no stop for a charge");
    assert!(charged_at.is_some(), "it never charged");
    assert_eq!(r.lap_ticks.len(), 2, "it did not finish its laps");
    assert!(lowest > crate::battery::LIMP, "it ran flat");
}

/// It does not drive through you: a sedan stopped on the robot's line on the north straight, and
/// one going a third of its speed there: the robot on hard passes both, its body never within
/// 0.3 m of theirs, and neither is struck.
#[test]
fn the_robot_passes_a_car_on_its_line() {
    let (mut g, ann) = game();
    let k = g.players.iter().position(|p| p.id == ann).unwrap();
    let slot = robot_on_grid(&mut g, "sedan", Level::Hard);
    let line = g.rival.racer.as_ref().unwrap().line.clone();
    // the stopped one a quarter of the way round, on the line, the slow one an eighth on, Ann in it
    let n = line.len();
    let start = line.nearest(pose(&g.world, g.vehs[slot].built.chassis).unwrap().0, None);
    let put = |g: &mut Game, i: usize| {
        let p = line.at(i, 0.0);
        let q = line.at(i + 5, 0.0);
        let d = (q - p).normalize();
        (p, d.x.atan2(d.z).to_degrees())
    };
    let (sp, sh) = put(&mut g, (start + n / 8) % n);
    let slow = seat_in_sedan(&mut g, k, sp, sh);
    let (tp, th) = put(&mut g, (start + n / 4) % n);
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
    tune(&mut file);
    let stopped_slot = g.vehs.len();
    let y = g.floor_at(tp.x, tp.z, 3.0);
    let stopped = g
        .spawn_vehicle(
            "sedan",
            file,
            stopped_slot as u32 + 1,
            tp.with_y(y),
            th,
            false,
            None,
        )
        .unwrap();
    for _ in 0..60 {
        g.step();
    }
    let settled = pose(&g.world, g.vehs[stopped].built.chassis).unwrap().0;
    if let Some(r) = g.rival.racer.as_mut() {
        r.go = true;
    }
    let mut closest = [f32::MAX; 2];
    let mut passed = [false; 2];
    let gap = |g: &Game, a: usize, b: usize| {
        let (pa, ra) = pose(&g.world, g.vehs[a].built.chassis).unwrap();
        let (pb, rb) = pose(&g.world, g.vehs[b].built.chassis).unwrap();
        // (the gap between their boxes, roughly: corners of each against the other's box)
        let boxed = |p: Vec3, r: Quat, lo: Vec3, hi: Vec3, q: Vec3| {
            let l = r.inverse() * (q - p);
            let c = l.clamp(lo, hi);
            Vec3::new(l.x - c.x, 0.0, l.z - c.z).length()
        };
        let (lo, hi) = g.vehs[b].bounds;
        let (alo, ahi) = g.vehs[a].bounds;
        let mut m = f32::MAX;
        for x in [alo.x, ahi.x] {
            for z in [alo.z, ahi.z] {
                m = m.min(boxed(pb, rb, lo, hi, pa + ra * Vec3::new(x, 0.0, z)));
            }
        }
        m
    };
    for _ in 0..(70.0 / DT) as usize {
        // Ann's sedan held at a third of the robot's top (13.5 m/s) on its line by a test driver
        if let Some((p, r)) = pose(&g.world, g.vehs[slow].built.chassis) {
            let i = line.nearest(p, None);
            let ahead = line.at(i + 15, 0.0);
            let nose = (r * Vec3::Z).with_y(0.0).normalize();
            let want = (ahead - p).with_y(0.0).normalize();
            let err = nose.cross(want).y.atan2(nose.dot(want));
            let v = g
                .world
                .body(g.vehs[slow].built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).dot(r * Vec3::Z));
            g.players[k].input.s = (-err / 0.35).clamp(-1.0, 1.0);
            g.players[k].input.f = ((13.5 - v) * 0.3).clamp(-1.0, 1.0);
        }
        g.step();
        for (j, other) in [slow, stopped].into_iter().enumerate() {
            closest[j] = closest[j].min(gap(&g, slot, other));
            let rp = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
            let op = pose(&g.world, g.vehs[other].built.chassis).unwrap().0;
            let (ri, oi) = (line.nearest(rp, None), line.nearest(op, None));
            if (ri + n - oi) % n < n / 2 && (ri + n - oi) % n > 10 {
                passed[j] = true;
            }
        }
        if passed.iter().all(|p| *p) {
            break;
        }
    }
    let moved = (pose(&g.world, g.vehs[stopped].built.chassis).unwrap().0 - settled)
        .with_y(0.0)
        .length();
    println!(
        "RIVAL passing: the slow car passed {} (closest {:.2} m), the stopped one passed {} (closest {:.2} m, moved {moved:.2} m)",
        passed[0], closest[0], passed[1], closest[1]
    );
    assert!(passed[0] && passed[1], "it did not pass");
    assert!(closest[0] > 0.3 && closest[1] > 0.3, "it came within 0.3 m");
    assert!(moved < 0.2, "the stopped car was struck");
}

/// The measure: what one robot racing costs the step. Seed 1987's town, its horde, one player at
/// the start; 1,200 steps with the robot racing on hard in a sedan from the grid, against 1,200
/// with no robot, three rounds in turn; and the robot's own driving (its line, traffic, pedals and
/// wheel) timed alone.
#[test]
#[ignore = "a measure: cargo test -p play --release rival_step_cost -- --ignored --nocapture"]
fn rival_step_cost() {
    let run = |robot: bool| -> (f64, f64) {
        let (mut g, _) = game();
        if robot {
            robot_on_grid(&mut g, "sedan", Level::Hard);
        }
        for _ in 0..119 {
            g.step();
        }
        if let Some(r) = g.rival.racer.as_mut() {
            r.go = true;
        }
        for _ in 0..240 {
            g.step();
        }
        let t0 = Instant::now();
        for _ in 0..1200 {
            g.step();
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / 1200.0;
        // the driving alone: its command worked out 10,000 times where it is
        let us = match g.rival.racer.take() {
            Some(mut r) => {
                let t1 = Instant::now();
                for _ in 0..10_000 {
                    let _ = g.race_drive(&mut r);
                    g.tick += 1;
                }
                t1.elapsed().as_secs_f64() * 1e6 / 10_000.0
            }
            None => 0.0,
        };
        (ms, us)
    };
    for round in 0..3 {
        let (none, _) = run(false);
        let (with, us) = run(true);
        println!(
            "RIVAL step cost, round {round}: {none:.3} ms a step with no robot, {with:.3} ms with one racing ({:+.3} ms); its driving alone {us:.1} µs a tick",
            with - none
        );
    }
}

/// The measure: each level's laps against the car's lap record where it has one, else against
/// the robot's own best (`RIVAL_RECORDS=model=secs,...`, the dev server's records; hard is run
/// first in each car, so its best is known to the others), `RIVAL_LAPS` laps from the grid.
#[test]
#[ignore = "a measure: RIVAL_RECORDS=roadster=52.85,cyber=49.48 cargo test -p play --release rival_calibrated -- --ignored --nocapture"]
fn rival_calibrated() {
    let models = std::env::var("RIVAL_MODELS").unwrap_or_else(|_| "sedan,roadster,cyber".into());
    let laps: usize = std::env::var("RIVAL_LAPS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5);
    let records: Vec<(String, f32)> = std::env::var("RIVAL_RECORDS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            Some((k.to_string(), v.parse().ok()?))
        })
        .collect();
    for m in models.split(',') {
        let model: &'static str = Box::leak(m.to_string().into_boxed_str());
        let record = records.iter().find(|(k, _)| k == m).map(|r| r.1);
        let mut best: Option<f32> = None;
        // (what the robot's laps in the car said its best would be, carried from race to race as
        // a server carries it)
        let mut guess: Option<f32> = None;
        for level in [Level::Hard, Level::Medium, Level::Easy] {
            let ((ticks, mistakes, corners, off, _, upright), target, pace, learnt) =
                robot_laps_with(model, level, laps, true, record, best, guess);
            if best.is_none() {
                best = learnt.0;
            }
            guess = learnt.1;
            let secs: Vec<f32> = ticks.iter().map(|t| *t as f32 * DT).collect();
            let tail: Vec<f32> = secs.iter().rev().take(2).copied().collect();
            let mean = tail.iter().sum::<f32>() / tail.len().max(1) as f32;
            println!(
                "RIVAL calibrated {model} {}: record {:?} s, its best {:?} s, target {:?} s; laps {:?} s, the last two {mean:.2} s ({:.1} mph on 2280 m); pace at the end {pace:.3}; mistakes {mistakes} in {corners} corners; {:.1} s off the track; upright {upright}",
                level.name(),
                record,
                best.map(|b| (b * 100.0).round() / 100.0),
                target.map(|t| (t * 100.0).round() / 100.0),
                secs.iter()
                    .map(|t| (t * 100.0).round() / 100.0)
                    .collect::<Vec<_>>(),
                2280.0 / mean * 2.23694,
                off as f32 * DT,
            );
        }
    }
}

/// Player `k`'s car held to `kmh` round the track by a test driver (its wheel at a point 15 m on,
/// 3 m inside the robot's line where there is room, its pedals to the speed), one tick's inputs.
fn drive_along(
    g: &mut Game,
    k: usize,
    slot: usize,
    line: &crate::rival::Line,
    kmh: f32,
    wait: &mut u32,
) {
    let Some((p, r)) = pose(&g.world, g.vehs[slot].built.chassis) else {
        return;
    };
    let i = line.nearest(p, None);
    let v = g
        .world
        .body(g.vehs[slot].built.chassis)
        .map_or(0.0, |b| Vec3::from(b.linear_velocity()).dot(r * Vec3::Z));
    // (3 m inside the robot's line where there is room, out of its way, looking further on the
    // faster it goes)
    let j = i + 10 + (v.max(0.0) * 0.6) as usize;
    let off = (-3.0f32).max(line.room(j).0 + 0.5);
    let ahead = line.at(j, off);
    let nose = (r * Vec3::Z).with_y(0.0).normalize();
    let want = (ahead - p).with_y(0.0).normalize();
    let err = nose.cross(want).y.atan2(nose.dot(want));
    g.players[k].input.s = (-err * 2.0).clamp(-1.0, 1.0);
    g.players[k].input.f = ((kmh / 3.6 - v) * 0.3).clamp(-1.0, 1.0);
    // (the paddles, as a player shifts: up past 85% of the red line, off the gas for it)
    *wait = wait.saturating_sub(1);
    let (gear, top, red) = {
        let f = &g.vehs[slot].file;
        (
            g.vehs[slot].gear,
            f.gearbox.ratios.len() as i32,
            f.engine.rpm[1],
        )
    };
    if *wait == 0 && !g.vehs[slot].file.engine.electric {
        let revs = g.turned_revs(seats::Car::Jolt(slot), gear);
        if gear < 1 || (gear < top && revs > 0.85 * red) {
            g.players[k].input.f = 0.0;
            g.players[k].input.ups += 1;
            *wait = 30;
        }
    }
}

/// Easy stays near you (the owner, 2026-11-15: "maybe it tries to kinda stay near you, slowing
/// down if needed, letting you catch up"): a race of one lap from the grid, the robot on easy in a
/// sedan, Ann in a sedan in the grid's third box driven round at `RIVAL_SLOW_KMH` (90 km/h, 56
/// mph) by a test driver: the robot's lead over her, every second, never more than `EASE_FROM`
/// and its easing's span and a little; it never races away.
#[test]
fn easy_waits_for_a_slow_player() {
    let (mut g, ann) = game();
    let k = g.players.iter().position(|p| p.id == ann).unwrap();
    let slow: f32 = std::env::var("RIVAL_SLOW_KMH")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(90.0);
    let track = g.city.track.clone().unwrap();
    // (Ann in the grid's third box, behind the robot's, so it leads from the go)
    let (third, way) = track.grid[2];
    let car = seat_in_sedan(&mut g, k, third, way.x.atan2(way.z).to_degrees());
    let slot = robot_on_grid(&mut g, "sedan", Level::Easy);
    let line = g.rival.racer.as_ref().unwrap().line.clone();
    for _ in 0..60 {
        g.step();
    }
    g.race.robot = true;
    g.race.next_laps = Some(1);
    g.race.phase = Some(crate::race::Phase::Lights(
        g.tick - crate::race::LAMPS * crate::race::LAMP,
    ));
    g.step();
    assert!(g.race.entrants.iter().any(|e| e.id == ann));
    // (the robot let go as `rival_racing` lets it go at the go, which a race set from the board
    // does)
    g.rival.state = crate::rival::State::Race {
        by: ann,
        level: Level::Easy,
    };
    let mut leads: Vec<f32> = Vec::new();
    let (mut most, mut most_m) = (0.0f32, 0.0f32);
    let t0 = g.tick;
    let mut wait = 0u32;
    for _ in 0..(200.0 / DT) as usize {
        drive_along(&mut g, k, car, &line, slow, &mut wait);
        g.step();
        if g.tick % 60 == 0 {
            // (behind her or level: none)
            let lead = g.rival.racer.as_ref().and_then(|r| r.lead).unwrap_or(0.0);
            leads.push((lead * 10.0).round() / 10.0);
            most = most.max(lead);
            let rp = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
            let ap = pose(&g.world, g.vehs[car].built.chassis).unwrap().0;
            most_m = most_m.max(rp.distance(ap));
            if std::env::var_os("RIVAL_TRACE").is_some() {
                let h0 = g.city.half + city::HW_VERGE;
                println!(
                    "EASY t {:.0} Ann ({:.0}, {:.0}) out {:.1}, the robot ({:.0}, {:.0})",
                    (g.tick - t0) as f32 * DT,
                    ap.x,
                    ap.z,
                    city::out_of(ap, h0) - city::TRACK_IN,
                    rp.x,
                    rp.z
                );
            }
        }
        if matches!(g.race.phase(), crate::race::Phase::Done(_)) {
            break;
        }
    }
    let e = |id: u32| {
        g.race
            .entrants
            .iter()
            .find(|e| e.id == id)
            .cloned()
            .unwrap()
    };
    let (robot, her) = (e(ROBOT_ID), e(ann));
    println!(
        "RIVAL easy waits: Ann at {slow} km/h ({:.0} mph); the robot's lead every second {leads:?} s; the most {most:.1} s, {most_m:.0} m apart at the most; finishes: the robot {:?}, Ann {:?} ({:.0} s in)",
        slow / 1.609,
        robot
            .finish
            .map(|f| crate::laps::lap_time(f.round() as u64)),
        her.finish.map(|f| crate::laps::lap_time(f.round() as u64)),
        (g.tick - t0) as f32 * DT
    );
    assert!(
        most < crate::rival::EASE_FROM + 4.5,
        "easy raced away: {most:.1} s ahead"
    );
}

/// What a hit costs against going round (the owner, 2026-11-15: "if the robot feels it will slow
/// them down by hitting a person then fine they can steer around, but if they think it won't affect
/// them much, then right through they should go"): the robot on hard on the north straight with a
/// player standing on its line, and a zombie, in a sedan and in the cyber truck: whether it went
/// round or through, its speed lost, and what became of them.
#[test]
#[ignore = "a measure: cargo test -p play --release rival_hits -- --ignored --nocapture"]
fn rival_hits() {
    for (model, what) in [
        ("sedan", "player"),
        ("cyber", "player"),
        ("sedan", "zombie"),
        ("cyber", "zombie"),
    ] {
        let (mut g, ann) = game();
        let k = g.players.iter().position(|p| p.id == ann).unwrap();
        let slot = robot_on_grid(&mut g, model, Level::Hard);
        let line = g.rival.racer.as_ref().unwrap().line.clone();
        let n = line.len();
        let start = line.nearest(pose(&g.world, g.vehs[slot].built.chassis).unwrap().0, None);
        // (on its line 330 m on, down the straight past the first corner)
        let i = (start + 330 + 800) % n;
        let at = line.at(i, 0.0);
        let y = g.floor_at(at.x, at.z, 4.0);
        if what == "player" {
            g.set_down(k, at.with_y(y + 0.05));
        } else {
            g.set_down(k, Vec3::new(0.0, 1.0, 0.0));
            g.spawn_zombie(at.with_y(y), 0.0).expect("a zombie");
        }
        for _ in 0..60 {
            g.step();
        }
        if let Some(r) = g.rival.racer.as_mut() {
            r.go = true;
        }
        let (mut before, mut after, mut closest) = (0.0f32, f32::NAN, f32::MAX);
        let mut through = None;
        let mut met_at = None;
        for _ in 0..(60.0 / DT) as usize {
            if what == "player" {
                g.players[k].input = Input::default();
            }
            g.step();
            let (rp, rr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            let v = g
                .world
                .body(g.vehs[slot].built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).dot(rr * Vec3::Z));
            let them = if what == "player" {
                g.players[k]
                    .character
                    .and_then(|c| g.world.character(c).ok())
                    .map(|c| Vec3::from(c.position()))
            } else {
                g.zombies
                    .last()
                    .and_then(|z| z.body.parts.first())
                    .and_then(|&b| pose(&g.world, b))
                    .map(|q| q.0)
            }
            .unwrap_or(at);
            let d = (them - rp).with_y(0.0).length();
            if let Some(t) = g.rival.racer.as_ref().and_then(|r| r.through) {
                through.get_or_insert(t);
            }
            if d < closest {
                closest = d;
            }
            if met_at.is_none() && d < 12.0 {
                before = v;
                met_at = Some(g.tick);
            }
            if met_at.is_some_and(|t| g.tick == t + 60) {
                after = v;
                break;
            }
        }
        let fate = if what == "player" {
            match g.players[k].mode {
                Mode::Walk => "on foot",
                Mode::Thrown { .. } => "thrown",
                Mode::Dead { .. } => "dead",
                _ => "other",
            }
        } else if g.zombies.last().is_some_and(|z| z.brain.is_some()) {
            "standing"
        } else {
            "down"
        };
        println!(
            "RIVAL hit {model} against a {what}: {} (its sums {through:?}); its speed {:.1} m/s 12 m short, {:.1} m/s a second on; nearest {closest:.2} m; the {what} {fate}",
            if through.is_some() {
                "went through"
            } else {
                "went round"
            },
            before,
            after
        );
    }
}

/// The measure: hard in the roadster with its fans, corner thrusters and launch thrusters, from
/// the grid: at its best (no record) and against the dev server's record (52.85 s), 3 laps each.
#[test]
#[ignore = "a measure: cargo test -p play --release rival_roadster_hard -- --ignored --nocapture"]
fn rival_roadster_hard() {
    let model = std::env::var("RIVAL_MODELS").unwrap_or_else(|_| "roadster".into());
    let model: &'static str = Box::leak(model.into_boxed_str());
    let record: Option<f32> = std::env::var("RIVAL_RECORD")
        .ok()
        .and_then(|v| v.parse().ok());
    let laps: usize = std::env::var("RIVAL_LAPS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let only_record = std::env::var_os("RIVAL_ONLY_RECORD").is_some();
    for rec in [None, record] {
        if only_record && rec.is_none() {
            continue;
        }
        // (`RIVAL_RACE=1`: a race from the grid, the battery its own, as a race has it)
        let fill = std::env::var_os("RIVAL_RACE").is_none();
        let ((ticks, _, _, off, _, upright), target, pace, _) =
            robot_laps_with(model, Level::Hard, laps, fill, rec, None, None);
        let secs: Vec<f32> = ticks.iter().map(|t| *t as f32 * DT).collect();
        println!(
            "RIVAL hard {model}, record {rec:?}: laps {:?} s, target {target:?}, pace at the end {pace:.3}, {:.1} s off the track, upright {upright}",
            secs.iter()
                .map(|t| (t * 100.0).round() / 100.0)
                .collect::<Vec<_>>(),
            off as f32 * DT
        );
    }
}
