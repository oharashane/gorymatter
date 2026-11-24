//! Where a walker's feet find footing (D-56): a wall never holds you up. Off the wand's line,
//! Jolt's steep ground (a contact steeper than the character's 50 degree slope, a wall) held
//! a player pressed into it as if stood on it; now only ground you could stand on holds you.
//! The tests measure the walls and slopes it changes and the town's footing it must not: kerbs,
//! ramps, steps, the outskirts' rough ground and rocks, a car's roof, a crate, a ledge's edge.
//!
//! The wall jump (D-59; the owner: "let's add wall jump, if you are alongside a wall, even
//! above ground, and hit jump, it should jump even higher (but away from the wall somewhat)"):
//! a press of jump (not jump held) with a wall beside you, on the ground or in the air, sends
//! you up at `WALL_JUMP` and away from the wall at `WALL_PUSH`, at least (what you already have
//! that way is kept, not added to). A wall is a face of the static world steeper than 50
//! degrees, its side within `WALL_REACH` of yours, looked for by rays all round you at two
//! heights only on the tick you press.

use crate::{Game, RADIUS, v3};
use glam::Vec3;
use oxijolt::{ObjectLayer, PhysicsWorld, QueryFilter, RayCast};

/// How near a wall must be to jump off it: from your side to its face, m.
pub const WALL_REACH: f32 = 0.3;
/// A wall jump's speed up and away from the wall, at least, m/s (a jump's is 6.8 up).
pub const WALL_JUMP: f32 = 9.0;
pub const WALL_PUSH: f32 = 4.0;
/// Steeper than this (degrees from level) is a wall, as the walk counts steep ground.
const STEEP: f32 = 50.0;
/// The heights over your feet the rays look from, m.
const LOOK_AT: [f32; 2] = [0.5, 1.3];

impl Game {
    /// The wall beside player `k` as they press jump this tick (D-59): the outward way its face
    /// looks, level. None without a press, a character, or a wall in reach.
    pub(crate) fn wall_kick(&self, k: usize) -> Option<Vec3> {
        let p = &self.players[k];
        if p.input.jump == p.jumps {
            return None;
        }
        let feet = Vec3::from(self.world.character(p.character?).ok()?.position());
        let layers = [ObjectLayer::NON_MOVING];
        let filter = QueryFilter::new().object_layers(&layers);
        let reach = RADIUS + WALL_REACH;
        let mut best: Option<(f32, Vec3)> = None;
        for h in LOOK_AT {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let d = Vec3::new(a.cos(), 0.0, a.sin());
                let ray = RayCast::new(v3(feet + Vec3::Y * h), (d * reach).into());
                let Ok(Some(hit)) = self.world.cast_ray(&ray, &filter) else {
                    continue;
                };
                let n = Vec3::from(hit.normal);
                let near = hit.fraction * reach;
                if n.y < STEEP.to_radians().cos()
                    && n.dot(d) < 0.0
                    && best.is_none_or(|b| near < b.0)
                {
                    best = Some((near, n));
                }
            }
        }
        best.map(|(_, n)| n.with_y(0.0).normalize_or_zero())
            .filter(|n| *n != Vec3::ZERO)
    }
}

/// Sneaking, a step down no deeper than this is ground (m): what Jolt's stick to the floor follows
/// down (`ExtendedUpdateSettings::stick_to_floor_step_down`), a kerb or a stair; deeper is an edge.
pub const LEDGE_DROP: f32 = 0.5;
/// Ground up to this over the feet is a step up, not a drop (m: Jolt's walk stairs step up).
const LEDGE_UP: f32 = 0.4;

/// The ledge guard (D-190; the owner: "shift is walking/sneaking (and avoid falling off
/// ledges...)"): sneaking on the ground with your feet at `feet`, your walk `h` (level, m/s) for
/// a tick of `dt` s is taken only where there is ground under your middle after it, within
/// `LEDGE_DROP` under your feet (and up to `LEDGE_UP` over them); else only its x or its z, the
/// longer that keeps ground under you, so you slide along an edge as Minecraft's sneak does;
/// else none. Ground is anything you stand on: the town, loose things, a car's panels.
pub fn ledge(world: &PhysicsWorld, feet: Vec3, h: Vec3, dt: f32) -> Vec3 {
    let layers = [
        ObjectLayer::NON_MOVING,
        ObjectLayer::MOVING,
        gmat::vehicle::PANEL,
        gmat::vehicle::CABIN,
    ];
    let filter = QueryFilter::new().object_layers(&layers);
    let ground = |d: Vec3| {
        let from = feet + d * dt + Vec3::Y * LEDGE_UP;
        let ray = RayCast::new(v3(from), (Vec3::NEG_Y * (LEDGE_UP + LEDGE_DROP)).into());
        matches!(world.cast_ray(&ray, &filter), Ok(Some(_)))
    };
    if h.length_squared() < 1e-8 || ground(h) {
        return h;
    }
    let (x, z) = (Vec3::new(h.x, 0.0, 0.0), Vec3::new(0.0, 0.0, h.z));
    let (long, short) = if h.x.abs() >= h.z.abs() {
        (x, z)
    } else {
        (z, x)
    };
    [long, short]
        .into_iter()
        .find(|&d| d.length_squared() > 1e-8 && ground(d))
        .unwrap_or(Vec3::ZERO)
}

/// Your velocity `vel` after a wall jump off a face looking `n` (level): up at `WALL_JUMP` and
/// away at `WALL_PUSH` at least.
pub fn kick(vel: Vec3, n: Vec3) -> Vec3 {
    let mut v = vel + n * (WALL_PUSH - vel.dot(n)).max(0.0);
    v.y = v.y.max(WALL_JUMP);
    v
}

#[cfg(test)]
mod tests {
    use crate::{Game, Mode, pose, v3};
    use glam::{Quat, Vec3};
    use lab::motion::repo_root;
    use lab::world::DT;
    use oxijolt::{BodySettings, Shape};
    use std::sync::mpsc;

    /// A game with one player on foot.
    fn game() -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, _rx) = mpsc::channel();
        std::mem::forget(_rx);
        g.join(tx);
        g
    }

    /// The open spot south of the car lot (the wand's tests use it): the floor there.
    fn spot(g: &Game) -> Vec3 {
        let s = Vec3::new(-15.0, 0.0, 10.0);
        s.with_y(g.floor_at(s.x, s.z, 2.0))
    }

    /// A static box, `half` its half sizes, at `at` turned `rot`.
    fn add_box(g: &mut Game, at: Vec3, half: Vec3, rot: Quat) {
        g.world
            .create_body(
                &Shape::new_box(half.into()).expect("a box"),
                &BodySettings::new_static()
                    .position(v3(at))
                    .rotation(rot.into())
                    .friction(0.8),
            )
            .expect("a static box");
    }

    fn feet(g: &Game) -> Vec3 {
        g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .expect("the player stands")
    }

    /// Where the player's lowest point is: their feet on foot, or, thrown down by a fall they landed
    /// from hard enough to roll (D-175), the lowest corner of the body they tumble as. The falls here
    /// (6 m by the wall, a slide from 3 m up a steep face) land them hard enough to roll; they are
    /// about the wall and the face not holding them, which the thrown body's way down still shows.
    fn lowest(g: &Game) -> Vec3 {
        if let Mode::Thrown { body, .. } = g.players[0].mode
            && let Some((p, r)) = pose(&g.world, body)
        {
            let half = Vec3::from(crate::DRIVER_HALF);
            return (0..8)
                .map(|i| {
                    p + r * Vec3::new(
                        if i & 1 == 0 { -half.x } else { half.x },
                        if i & 2 == 0 { -half.y } else { half.y },
                        if i & 4 == 0 { -half.z } else { half.z },
                    )
                })
                .min_by(|a, b| a.y.total_cmp(&b.y))
                .unwrap_or(p);
        }
        feet(g)
    }

    /// The player put at `at` (their feet), still, no keys held, facing `yaw`.
    fn put(g: &mut Game, at: Vec3, yaw: f32) {
        let cid = g.players[0].character.expect("a character");
        g.world
            .character_mut(cid)
            .expect("its character")
            .set_position(v3(at))
            .expect("set down");
        let p = &mut g.players[0];
        p.vel = Vec3::ZERO;
        p.flying = false;
        p.input.f = 0.0;
        p.input.s = 0.0;
        p.input.run = false;
        p.input.hb = false;
        p.input.yaw = yaw;
        p.input.pitch = 0.0;
    }

    /// What a fall or a slide did: the feet's height over `floor` at the end, when they came within
    /// 5 cm of it (s), and the longest they stood still (under 0.05 m/s) higher than 0.2 m up (s);
    /// thrown down to roll by the landing (D-175), their body's lowest point stands for the feet.
    #[derive(Debug)]
    struct Fall {
        end: f32,
        down: Option<f32>,
        held: f32,
        top: f32,
    }

    fn fall_for(
        g: &mut Game,
        floor: f32,
        secs: f32,
        mut each: impl FnMut(&mut Game, usize),
    ) -> Fall {
        let (mut down, mut still, mut held, mut top) = (None, 0usize, 0usize, f32::MIN);
        let mut last = lowest(g);
        for t in 0..(secs / DT).round() as usize {
            each(g, t);
            g.step();
            let f = lowest(g);
            let h = f.y - floor;
            top = top.max(h);
            if down.is_none() && h < 0.05 {
                down = Some((t + 1) as f32 * DT);
            }
            if (f - last).length() / DT < 0.05 && h > 0.2 {
                still += 1;
                held = held.max(still);
            } else {
                still = 0;
            }
            last = f;
        }
        Fall {
            end: lowest(g).y - floor,
            down,
            held: held as f32 * DT,
            top,
        }
    }

    fn said(f: &Fall) -> String {
        format!(
            "{:.2} m up at the end, on the floor {}, stood still up there at most {:.2} s",
            f.end,
            f.down.map_or("never".into(), |t| format!("at {t:.2} s")),
            f.held
        )
    }

    /// A wall 15 m high and 50 m along, its face 2.3 m south of the spot (as the wand's tests).
    fn wall_world() -> (Game, Vec3) {
        let mut g = game();
        let floor = spot(&g);
        add_box(
            &mut g,
            floor + Vec3::new(0.0, 7.5, 2.45),
            Vec3::new(25.0, 7.5, 0.15),
            Quat::IDENTITY,
        );
        put(&mut g, floor + Vec3::Y * 0.05, 0.0);
        for _ in 0..30 {
            g.step();
        }
        (g, floor)
    }

    /// Facing the wall (south, +z).
    const SOUTH: f32 = std::f32::consts::PI;

    /// Let go `up` m over the floor, 5 cm off the wall's face, facing it, W held into it or not,
    /// for `secs`.
    fn by_the_wall(up: f32, push: bool, secs: f32) -> Fall {
        let (mut g, floor) = wall_world();
        put(&mut g, floor + Vec3::new(0.0, up, 2.3 - 0.3 - 0.05), SOUTH);
        fall_for(&mut g, floor.y, secs, |g, _| {
            g.players[0].input.f = if push { 1.0 } else { 0.0 };
        })
    }

    #[test]
    fn falling_by_a_wall_pushed_into_it() {
        let mut held = Vec::new();
        for up in [3.0, 6.0] {
            let (free, pushed) = (by_the_wall(up, false, 2.0), by_the_wall(up, true, 2.0));
            eprintln!(
                "FOOTING by a wall, let go {up} m up, 2 s: alone {}; W held into it {}",
                said(&free),
                said(&pushed)
            );
            held.push(pushed);
        }
        assert!(
            held.iter().all(|f| f.down.is_some() && f.held < 0.1),
            "the wall held you"
        );
    }

    #[test]
    fn a_running_jump_into_a_wall() {
        // running at it from 5.3 m off its face, a jump 1.2 m short of it, W held after; and the
        // same with Space held (a hop the tick you land)
        let mut runs = Vec::new();
        for hold in [false, true] {
            let (mut g, floor) = wall_world();
            put(&mut g, floor + Vec3::new(0.0, 0.05, -3.0), SOUTH);
            let mut jumped = false;
            let f = fall_for(&mut g, floor.y, 4.0, |g, _| {
                let p = &mut g.players[0];
                p.input.f = 1.0;
                p.input.run = true;
                p.input.hb = hold && jumped;
                if !jumped && feet(g).z > floor.z + 2.3 - 1.2 {
                    g.players[0].input.jump += 1;
                    jumped = true;
                }
            });
            eprintln!(
                "FOOTING a running jump into a wall{}, 4 s: at most {:.2} m up; {}",
                if hold { ", Space held" } else { "" },
                f.top,
                said(&f)
            );
            runs.push(f);
        }
        assert!(
            runs.iter().all(|f| f.held < 0.1 && f.top < 2.0),
            "the wall held you or you climbed it"
        );
    }

    /// A face `deg` degrees steep (a static slab 12 m along it), the player let go 0.6 m over it
    /// 1 m up the face from where it is 3 m up, W held up it or not, 3 s.
    fn slide(deg: f32, push: bool) -> Fall {
        let mut g = game();
        let floor = spot(&g);
        let th = deg.to_radians();
        // rotated about x: its top faces up and south, rising to the north
        let q = Quat::from_rotation_x(th);
        let top = floor + Vec3::new(0.0, 3.0, 0.0);
        add_box(&mut g, top - q * Vec3::Y * 0.5, Vec3::new(4.0, 0.5, 6.0), q);
        put(&mut g, floor + Vec3::Y * 0.05, 0.0);
        for _ in 0..10 {
            g.step();
        }
        let on = top + q * Vec3::NEG_Z * 1.0;
        put(&mut g, on + Vec3::Y * 0.6, 0.0);
        fall_for(&mut g, floor.y, 3.0, |g, _| {
            g.players[0].input.f = if push { 1.0 } else { 0.0 };
        })
    }

    #[test]
    fn sliding_down_a_steep_face() {
        let mut ok = true;
        for deg in [40.0, 55.0, 70.0] {
            let (free, pushed) = (slide(deg, false), slide(deg, true));
            eprintln!(
                "FOOTING a face {deg} degrees steep, let go on it 3 m up and more, 3 s: alone {}; W held up it {} (at most {:.2} m up)",
                said(&free),
                said(&pushed),
                pushed.top
            );
            ok &= if deg > 50.0 {
                free.down.is_some() && pushed.down.is_some()
            } else {
                free.down.is_none()
            };
        }
        assert!(ok, "held on a steep face, or slid off one you can stand on");
    }

    /// What a walk to a point did.
    #[derive(Debug)]
    struct Walked {
        /// When the feet came within `NEAR` of it (flat), s.
        reached: Option<f32>,
        /// The longest the feet were slower than 0.3 m/s along the ground on the way, s.
        stalled: f32,
        /// The highest the feet rose over where they started, and where they ended.
        top: f32,
        end: Vec3,
    }

    const NEAR: f32 = 0.5;

    /// From where the player is, W held toward `to` (running or not) until within `NEAR` of it
    /// or `secs` gone.
    fn walk_to(g: &mut Game, to: Vec3, run: bool, secs: f32) -> Walked {
        let start = feet(g);
        let (mut reached, mut slow, mut stalled, mut top) = (None, 0usize, 0usize, 0.0f32);
        let mut last = start;
        for t in 0..(secs / DT).round() as usize {
            let d = (to - last).with_y(0.0);
            if d.length() < NEAR {
                reached = Some(t as f32 * DT);
                break;
            }
            let p = &mut g.players[0];
            p.input.yaw = (-d.x).atan2(-d.z);
            p.input.f = 1.0;
            p.input.run = run;
            g.step();
            let f = feet(g);
            if (f - last).with_y(0.0).length() / DT < 0.3 {
                slow += 1;
                stalled = stalled.max(slow);
            } else {
                slow = 0;
            }
            top = top.max(f.y - start.y);
            last = f;
        }
        g.players[0].input.f = 0.0;
        g.players[0].input.run = false;
        Walked {
            reached,
            stalled: stalled as f32 * DT,
            top,
            end: feet(g),
        }
    }

    fn went(w: &Walked) -> String {
        format!(
            "{}, slowest stretch {:.2} s, rose {:.2} m",
            w.reached
                .map_or("not there".into(), |t| format!("there in {t:.2} s")),
            w.stalled,
            w.top
        )
    }

    /// Walks (and runs) from `from` to `to`, set down on the ground at `from` first: each said.
    fn both_paces(g: &mut Game, from: Vec3, to: Vec3, secs: f32) -> [Walked; 2] {
        [false, true].map(|run| {
            let at = from.with_y(g.floor_at(from.x, from.z, from.y + 3.0) + 0.05);
            let d = to - at;
            put(g, at, (-d.x).atan2(-d.z));
            for _ in 0..20 {
                g.step();
            }
            walk_to(g, to, run, secs)
        })
    }

    #[test]
    fn the_town_underfoot() {
        let mut g = game();
        let mut lines = Vec::new();
        let mut ok = true;
        let mut note = |what: &str, w: &[Walked; 2], lines: &mut Vec<String>| {
            ok &= w.iter().all(|w| w.reached.is_some());
            lines.push(format!(
                "FOOTING {what}: walking {}; running {}",
                went(&w[0]),
                went(&w[1])
            ));
        };
        // the kerb east of the start: up it square on and at 30 degrees, and down it again
        let start = feet(&g);
        let height = |g: &Game, x: f32, z: f32| g.floor_at(x, z, 2.0);
        let kerb = (0..400)
            .map(|i| start.x + i as f32 * 0.05)
            .find(|&x| height(&g, x, start.z) > 0.1)
            .expect("a kerb");
        let up = height(&g, kerb + 3.0, start.z);
        let w = both_paces(
            &mut g,
            Vec3::new(kerb - 3.0, 0.0, start.z),
            Vec3::new(kerb + 3.0, up, start.z),
            6.0,
        );
        note(
            &format!("up the kerb ({up:.2} m) square on"),
            &w,
            &mut lines,
        );
        let w = both_paces(
            &mut g,
            Vec3::new(kerb - 3.0, 0.0, start.z),
            Vec3::new(kerb + 3.0, up, start.z + 6.0 / 3f32.sqrt()),
            6.0,
        );
        note("up the kerb at 30 degrees", &w, &mut lines);
        let w = both_paces(
            &mut g,
            Vec3::new(kerb + 3.0, up, start.z),
            Vec3::new(kerb - 3.0, 0.0, start.z),
            6.0,
        );
        note("down the kerb", &w, &mut lines);
        // a jump ramp, up it and off its lip
        let (at, way) = g.city.ramps[0];
        let w = both_paces(&mut g, at - way * 8.0, at + way * 6.0, 8.0);
        note("up a jump ramp and off its lip", &w, &mut lines);
        // the factory dock's outside ramp, up onto the dock (as the sedan drives it; the warehouse's,
        // moved north and grown, D-140)
        let [fx0, fz0, _, _] = g.city.outskirts.as_ref().expect("the outskirts").factory;
        let w = both_paces(
            &mut g,
            Vec3::new(fx0 + 52.0, 0.0, fz0 - 2.3),
            Vec3::new(fx0 + 25.0, 1.2, fz0 - 2.3),
            12.0,
        );
        note(
            &format!(
                "up the dock's ramp (onto it: {:.2} m up)",
                w[0].end.y.min(w[1].end.y)
            ),
            &w,
            &mut lines,
        );
        // the outskirts: up the mesa's steep north face, through the rock garden, along the track
        let o = g.city.outskirts.clone().expect("the outskirts");
        let w = both_paces(&mut g, o.climb.0, o.climb.1, 20.0);
        note("up the mesa's north face", &w, &mut lines);
        let w = both_paces(
            &mut g,
            Vec3::new(231.0, 0.0, -50.0),
            Vec3::new(226.0, 0.0, -22.0),
            20.0,
        );
        note("through the rock garden", &w, &mut lines);
        let w = both_paces(
            &mut g,
            Vec3::new(o.track[0][0], 0.0, o.track[0][1]),
            Vec3::new(o.track[1][0], 0.0, o.track[1][1]),
            20.0,
        );
        note("along the track's first 23 m", &w, &mut lines);
        // straight across rough ground off the track, 40 m east from the creek's west bank
        let w = both_paces(
            &mut g,
            Vec3::new(190.0, 0.0, -120.0),
            Vec3::new(205.0, 0.0, -160.0),
            20.0,
        );
        note("across the rough ground off the track", &w, &mut lines);
        for l in &lines {
            eprintln!("{l}");
        }
        assert!(ok, "a walk did not get there");
    }

    #[test]
    fn steps_and_a_staircase() {
        // the town has no stairs: steps of their own at the open spot, each from 3 m short
        let mut lines = Vec::new();
        let mut ok = true;
        for rise in [0.15, 0.3, 0.4, 0.45] {
            let mut g = game();
            let floor = spot(&g);
            add_box(
                &mut g,
                floor + Vec3::new(0.0, rise / 2.0, 3.0),
                Vec3::new(3.0, rise / 2.0, 2.0),
                Quat::IDENTITY,
            );
            let w = both_paces(
                &mut g,
                floor + Vec3::new(0.0, 0.0, -1.0),
                floor + Vec3::new(0.0, rise, 4.0),
                5.0,
            );
            if rise <= 0.4 {
                ok &= w.iter().all(|w| w.reached.is_some());
            }
            lines.push(format!(
                "FOOTING a step {rise} m high: walking {}; running {}",
                went(&w[0]),
                went(&w[1])
            ));
        }
        // eight steps of 0.18 m on treads of 0.28 m
        let mut g = game();
        let floor = spot(&g);
        for i in 0..8 {
            let h = 0.18 * (i + 1) as f32;
            add_box(
                &mut g,
                floor + Vec3::new(0.0, h / 2.0, 1.0 + 0.28 * i as f32 + 2.0),
                Vec3::new(1.5, h / 2.0, 2.0),
                Quat::IDENTITY,
            );
        }
        let w = both_paces(
            &mut g,
            floor + Vec3::new(0.0, 0.0, -2.0),
            floor + Vec3::new(0.0, 1.44, 4.6),
            6.0,
        );
        ok &= w
            .iter()
            .all(|w| w.reached.is_some() && w.end.y > floor.y + 1.4);
        lines.push(format!(
            "FOOTING up a staircase (8 steps of 0.18 m): walking {}; running {}",
            went(&w[0]),
            went(&w[1])
        ));
        for l in &lines {
            eprintln!("{l}");
        }
        assert!(ok, "a step or the staircase stopped you");
    }

    /// Stood on something at `at` (feet) for 3 s, still: how far the feet moved and how far they
    /// sank.
    fn stand(g: &mut Game, at: Vec3) -> (f32, f32) {
        put(g, at + Vec3::Y * 0.05, 0.0);
        for _ in 0..30 {
            g.step();
        }
        let a = feet(g);
        for _ in 0..180 {
            g.step();
        }
        let b = feet(g);
        ((b - a).with_y(0.0).length(), a.y - b.y)
    }

    /// Straight down onto whatever is under `x, z` from `from` m up: where it meets it.
    fn top_at(g: &Game, x: f32, z: f32, from: f32) -> Vec3 {
        let ray = oxijolt::RayCast::new(
            oxijolt::RVec3::new(x, from, z),
            oxijolt::Vec3::new(0.0, -from - 2.0, 0.0),
        );
        let hit = g
            .world
            .cast_ray(&ray, &oxijolt::QueryFilter::new())
            .ok()
            .flatten()
            .expect("something under it");
        Vec3::new(x, from - (from + 2.0) * hit.fraction, z)
    }

    #[test]
    fn a_car_roof_and_a_crate_hold_you() {
        let mut g = game();
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "sedan")
            .expect("a sedan");
        let chassis = g.vehs[slot].built.chassis;
        // (parked asleep: woken and settled on its springs first)
        if let Ok(mut b) = g.world.body_mut(chassis) {
            b.activate();
        }
        for _ in 0..120 {
            g.step();
        }
        let (c, r) = pose(&g.world, chassis).expect("the sedan");
        let roof = top_at(&g, c.x, c.z, c.y + 4.0);
        let (moved, sank) = stand(&mut g, roof);
        let on_roof = feet(&g).y > roof.y - 0.1;
        // a step along it toward its nose, then still: still on it?
        let nose = r * Vec3::Z;
        let w = walk_to(&mut g, roof + nose * 0.6, false, 2.0);
        for _ in 0..120 {
            g.step();
        }
        let after = feet(&g);
        let still_on = after.y > roof.y - 0.25;
        eprintln!(
            "FOOTING on a sedan's roof ({:.2} m up), 3 s still: moved {moved:.3} m, sank {sank:.3} m, on it {on_roof}; 0.6 m along it {}, 2 s on: {:.2} m over the roof, on it {still_on}",
            roof.y - g.floor_at(c.x + 3.0, c.z, 2.0),
            went(&w),
            after.y - roof.y
        );
        // a crate at the open spot
        let floor = spot(&g);
        let i = g
            .objs
            .iter()
            .position(|o| o.alive && o.mat == "wood")
            .expect("a crate");
        let body = g.objs[i].body.expect("its body");
        if let Ok(mut b) = g.world.body_mut(body) {
            let _ = b.set_position_and_rotation(
                v3(floor + Vec3::new(0.0, 0.52, 3.0)),
                oxijolt::Quat::IDENTITY,
                oxijolt::Activation::Activate,
            );
            let _ = b.set_linear_velocity(oxijolt::Vec3::ZERO);
        }
        put(&mut g, floor + Vec3::new(4.0, 0.05, 0.0), 0.0);
        for _ in 0..60 {
            g.step();
        }
        let (at, _) = pose(&g.world, body).expect("the crate");
        let top = top_at(&g, at.x, at.z, at.y + 2.0);
        let (cmoved, csank) = stand(&mut g, top);
        let on_crate = feet(&g).y > top.y - 0.1;
        let (at2, _) = pose(&g.world, body).expect("the crate");
        eprintln!(
            "FOOTING on a crate ({:.2} m up), 3 s still: moved {cmoved:.3} m, sank {csank:.3} m, on it {on_crate} (the crate moved {:.3} m)",
            top.y - floor.y,
            (at2 - at).length()
        );
        assert!(on_roof && on_crate && moved < 0.05 && cmoved < 0.05);
        assert!(matches!(g.players[0].mode, Mode::Walk));
    }

    #[test]
    fn at_a_ledge_s_edge() {
        // a block 1.2 m high (the dock's height) with its north edge at the spot: stood still
        // with your middle `d` m past the edge, 2 s: still on it?
        let mut lines = Vec::new();
        let mut stayed = Vec::new();
        for d in [0.0f32, 0.1, 0.2, 0.25, 0.3] {
            let mut g = game();
            let floor = spot(&g);
            add_box(
                &mut g,
                floor + Vec3::new(0.0, 0.6, 3.0),
                Vec3::new(3.0, 0.6, 3.0),
                Quat::IDENTITY,
            );
            put(&mut g, floor + Vec3::new(0.0, 1.25, -d), 0.0);
            for _ in 0..120 {
                g.step();
            }
            let on = feet(&g).y > floor.y + 1.1;
            stayed.push((d, on));
            lines.push(format!("{d} m past: {}", if on { "on it" } else { "fell" }));
        }
        // walked toward the edge from 3 m back, W let go with your middle 1 m short of it
        let mut g = game();
        let floor = spot(&g);
        add_box(
            &mut g,
            floor + Vec3::new(0.0, 0.6, 3.0),
            Vec3::new(3.0, 0.6, 3.0),
            Quat::IDENTITY,
        );
        put(&mut g, floor + Vec3::new(0.0, 1.25, 3.0), 0.0);
        for _ in 0..20 {
            g.step();
        }
        let mut short = false;
        for _ in 0..240 {
            let z = feet(&g).z - floor.z;
            short |= z <= 1.0;
            g.players[0].input.f = if short { 0.0 } else { 1.0 };
            g.step();
        }
        let f = feet(&g);
        let walked_on = f.y > floor.y + 1.1;
        eprintln!(
            "FOOTING at a ledge's edge 1.2 m up, still 2 s with your middle past it: {}; walked at it and W let go 1 m short: stopped {:.2} m short of it, {}",
            lines.join(", "),
            f.z - floor.z,
            if walked_on { "on it" } else { "fell" }
        );
        assert!(
            walked_on && stayed.iter().filter(|s| s.0 <= 0.1).all(|s| s.1),
            "fell from on it"
        );
    }

    /// W held facing `yaw` for `secs` s, sneaking (Shift, D-190) or walking, then 1 s with nothing
    /// held: where the feet are and how far they went along the ground, or None when they are no
    /// longer on their feet (a fall that threw them down to roll, or killed them, D-175).
    fn sneak_for(g: &mut Game, yaw: f32, sneak: bool, secs: f32) -> Option<(Vec3, f32)> {
        let on_foot = |g: &Game| {
            matches!(g.players[0].mode, Mode::Walk)
                .then(|| g.players[0].character)
                .flatten()
                .and_then(|c| g.world.character(c).ok())
                .map(|c| Vec3::from(c.position()))
        };
        let mut last = on_foot(g)?;
        let mut went = 0.0;
        for t in 0..((secs + 1.0) / DT).round() as usize {
            let held = (t as f32) < secs / DT;
            let p = &mut g.players[0];
            p.input.yaw = yaw;
            p.input.f = if held { 1.0 } else { 0.0 };
            p.input.sneak = held && sneak;
            p.input.run = false;
            g.step();
            let f = on_foot(g)?;
            went += (f - last).with_y(0.0).length();
            last = f;
        }
        g.players[0].input.sneak = false;
        Some((last, went))
    }

    /// A roof of the town with an edge you can walk off: its top `y` over (x, z) flat for 4 m to
    /// the edge east of it (x `edge`), and more than 2 m down past it.
    fn a_roof_edge(g: &Game, around: Vec3) -> (f32, f32, f32, f32) {
        // (from 40 m: a ray that starts inside something says 40)
        let top = |x: f32, z: f32| g.floor_at(x, z, 40.0);
        for i in 0..150 {
            for j in 0..150 {
                let (x, z) = (
                    around.x - 150.0 + i as f32 * 2.0,
                    around.z - 150.0 + j as f32 * 2.0,
                );
                let y = top(x, z);
                if !(3.0..39.0).contains(&y) {
                    continue;
                }
                // (east along it to where it drops away, flat all the way and 1 m to either side)
                let flat = |x: f32| (-1..=1).all(|k| (top(x, z + k as f32) - y).abs() < 0.05);
                let Some(n) = (1..200).find(|&n| !flat(x + n as f32 * 0.05)) else {
                    continue;
                };
                let edge = x + n as f32 * 0.05;
                if n < 80 || top(edge + 0.3, z) > y - 2.0 || top(edge - 0.05, z) < y - 0.05 {
                    continue;
                }
                // (to the cm)
                let edge = (0..5)
                    .map(|k| edge - 0.05 + k as f32 * 0.01)
                    .find(|&e| top(e, z) < y - 2.0)
                    .unwrap_or(edge);
                return (x, y, z, edge);
            }
        }
        panic!("no roof with an edge to walk off");
    }

    /// What a walk at an edge came to: on it (and how far in from the edge, by `inside`), or fell
    /// (landed on their feet below, or thrown down or killed by the landing).
    fn at_edge(r: Option<(Vec3, f32)>, on: bool, inside: impl Fn(Vec3) -> f32) -> String {
        match r {
            Some((f, went)) if on => {
                format!(
                    "on it, {:.2} m in from its edge, {went:.2} m gone",
                    inside(f)
                )
            }
            Some((_, went)) => format!("fell, landing on their feet, {went:.2} m gone"),
            None => "fell, thrown down or killed by the landing".into(),
        }
    }

    #[test]
    fn sneaking_stops_at_an_edge() {
        // The ledge guard (D-190): Shift held on foot, you stop at an edge rather than walk off it,
        // and still step down a kerb. Each edge sneaked at from 1.5 to 3 m back, and the same
        // walked at, which must fall (or the place is no edge)
        let mut lines = Vec::new();
        let mut ok = true;
        let east = -std::f32::consts::FRAC_PI_2;
        let pace = |sneak: bool| if sneak { "sneaking" } else { "walking" };
        // a block 1.2 m high (the dock's height), its north edge at the spot: at it square on, and
        // at 45 degrees (sliding along it)
        let block = |g: &mut Game| {
            let floor = spot(g);
            add_box(
                g,
                floor + Vec3::new(0.0, 0.6, 3.0),
                Vec3::new(3.0, 0.6, 3.0),
                Quat::IDENTITY,
            );
            floor
        };
        for sneak in [true, false] {
            let mut g = game();
            let floor = block(&mut g);
            put(&mut g, floor + Vec3::new(0.0, 1.25, 3.0), 0.0);
            for _ in 0..20 {
                g.step();
            }
            let r = sneak_for(&mut g, 0.0, sneak, 4.0);
            let on = r.is_some_and(|(f, _)| f.y > floor.y + 1.1);
            ok &= on == sneak;
            lines.push(format!(
                "a ledge 1.2 m up, square on from 3 m back, {}: {}",
                pace(sneak),
                at_edge(r, on, |f| f.z - floor.z)
            ));
        }
        {
            let mut g = game();
            let floor = block(&mut g);
            put(&mut g, floor + Vec3::new(-2.5, 1.25, 1.5), 0.0);
            for _ in 0..20 {
                g.step();
            }
            let r = sneak_for(&mut g, -std::f32::consts::FRAC_PI_4, true, 4.0);
            let on = r.is_some_and(|(f, _)| f.y > floor.y + 1.1);
            let along = r.map_or(0.0, |(f, _)| f.x - (floor.x - 2.5));
            ok &= on && along > 2.0;
            lines.push(format!(
                "the same ledge at 45 degrees from 1.5 m back, sneaking: {}, {along:.2} m along it",
                at_edge(r, on, |f| f.z - floor.z)
            ));
        }
        // the first kerb east of the start (a step 0.1 to 0.3 m, level 2 m either side of it), sneaked down onto the
        // road from 3 m back
        {
            let mut g = game();
            let start = feet(&g);
            let height = |g: &Game, x: f32| g.floor_at(x, start.z, 2.0);
            let kerb = (1..2000)
                .map(|i| start.x + i as f32 * 0.05)
                .find(|&x| {
                    let (a, b) = (height(&g, x - 0.15), height(&g, x + 0.15));
                    (0.1..0.3).contains(&(a - b).abs())
                        && (height(&g, x - 2.0) - a).abs() < 0.02
                        && (height(&g, x + 2.0) - b).abs() < 0.02
                })
                .expect("a kerb");
            // (down it the way it steps down: east or west)
            let way = if height(&g, kerb - 0.15) > height(&g, kerb + 0.15) {
                1.0
            } else {
                -1.0
            };
            let (up, road) = (height(&g, kerb - way * 3.0), height(&g, kerb + way * 3.0));
            put(&mut g, Vec3::new(kerb - way * 3.0, up + 0.05, start.z), 0.0);
            for _ in 0..20 {
                g.step();
            }
            let r = sneak_for(&mut g, -way * std::f32::consts::FRAC_PI_2, true, 4.0);
            let down = r.is_some_and(|(f, _)| (f.x - kerb) * way > 1.0 && f.y < road + 0.05);
            ok &= down;
            lines.push(format!(
                "a kerb ({:.2} m, at x {kerb:.2} z {:.1}) from 3 m back, sneaking down it: {}",
                up - road,
                start.z,
                match r {
                    Some((f, went)) => format!(
                        "{}, {:.2} m past it, {went:.2} m gone",
                        if down { "down on the road" } else { "held" },
                        (f.x - kerb) * way
                    ),
                    None => "thrown down".into(),
                }
            ));
        }
        // a roof's edge, from 3 m back
        for sneak in [true, false] {
            let mut g = game();
            let start = feet(&g);
            let (x, y, z, edge) = a_roof_edge(&g, start);
            put(&mut g, Vec3::new(edge - 3.0, y + 0.05, z), east);
            for _ in 0..20 {
                g.step();
            }
            let r = sneak_for(&mut g, east, sneak, 4.0);
            let on = r.is_some_and(|(f, _)| f.y > y - 0.1);
            ok &= on == sneak;
            lines.push(format!(
                "a roof's edge ({y:.2} m up, at x {edge:.2} z {z:.1}, found from x {x:.1}), from 3 m back, {}: {}",
                pace(sneak),
                at_edge(r, on, |f| edge - f.x)
            ));
        }
        // the bridge (D-140): on its inner barrier over the open span, toward the town's side
        // (past the barrier 1 m down to the deck's edge, its 2 cm, then the ground)
        for sneak in [true, false] {
            let mut g = game();
            let half = crate::city::HW_BARRIER.0 / 2.0;
            let h0 = g.city.half + crate::city::HW_VERGE;
            let (x, z) = (0.0, h0 + half + 0.02);
            let top = g.floor_at(x, z, 30.0);
            let ground = g.floor_at(x, z - 2.0, 30.0);
            put(&mut g, Vec3::new(x, top + 0.05, z), 0.0);
            for _ in 0..20 {
                g.step();
            }
            let r = sneak_for(&mut g, 0.0, sneak, 3.0);
            let on = r.is_some_and(|(f, _)| f.y > top - 0.1);
            ok &= on == sneak;
            lines.push(format!(
                "the bridge's barrier ({top:.2} m up, the ground beside {ground:.2}), from its middle {half:.2} m from its town side, {}: {}",
                pace(sneak),
                at_edge(r, on, |f| f.z - (z - half))
            ));
        }
        for l in &lines {
            eprintln!("LEDGE {l}");
        }
        assert!(
            ok,
            "a sneak walked off an edge, or a walk did not, or a kerb held"
        );
    }

    #[test]
    fn on_top_of_the_rocks() {
        // every rock of the outskirts (D-54): set down on its highest point, 3 s still; and
        // stepped onto from 2 m off, walking at it
        let mut g = game();
        let tops: Vec<Vec3> = g
            .city
            .parts
            .iter()
            .filter_map(|p| match p {
                crate::city::Part::Surface { v, s, .. } if s == "rock" => v
                    .iter()
                    .map(|p| Vec3::from(*p))
                    .reduce(|a, b| if b.y > a.y { b } else { a }),
                _ => None,
            })
            .collect();
        let (mut stood, mut low, mut low_stood, mut walked_on) = (0, 0, 0, 0);
        let mut heights = Vec::new();
        for top in &tops {
            let ground = g.floor_at(top.x + 3.0, top.z, top.y + 1.0);
            let up = top.y - ground;
            put(&mut g, *top + Vec3::Y * 0.1, 0.0);
            for _ in 0..180 {
                g.step();
            }
            let on = feet(&g).y > top.y - 0.25;
            stood += on as usize;
            if up < 0.5 {
                low += 1;
                low_stood += on as usize;
            }
            heights.push(up);
            // from 2 m west of it, W held at its top for 2 s
            let from = Vec3::new(top.x - 2.0, 0.0, top.z);
            let at = from.with_y(g.floor_at(from.x, from.z, top.y + 1.0) + 0.05);
            put(&mut g, at, (-(top.x - at.x)).atan2(-(top.z - at.z)));
            for _ in 0..10 {
                g.step();
            }
            let w = walk_to(&mut g, *top, false, 2.0);
            walked_on += (w.end.y > top.y - 0.35) as usize;
        }
        let most = heights.iter().copied().fold(0.0f32, f32::max);
        eprintln!(
            "FOOTING the rocks: {} of them (the highest {most:.2} m), set down on top and still 3 s: on it {stood}; of the {low} under 0.5 m, {low_stood}; walked onto from 2 m off, on top after 2 s: {walked_on}",
            tops.len()
        );
        assert!(tops.len() >= 40);
    }

    // ---- the wall jump (D-59) --------------------------------------------------------------

    use super::{WALL_JUMP, WALL_PUSH, WALL_REACH};

    /// What a jump did: the feet's highest over `floor`, how far they had gone from the wall's
    /// face (or from where they were, out in the open) then and when they came down to
    /// where they were, and when that was (s).
    #[derive(Debug)]
    struct Leap {
        top: f32,
        out_top: f32,
        out_down: f32,
        down: Option<f32>,
    }

    /// Jump pressed now, then `secs` with W held as `push` is, the feet watched against
    /// `floor` and a face at z = `face` (the wall south of the spot) or none.
    fn leap(g: &mut Game, floor: f32, face: Option<f32>, push: bool, secs: f32) -> Leap {
        let from = feet(g);
        let out = |f: Vec3| face.map_or((f - from).with_y(0.0).length(), |z| z - f.z - 0.3);
        let start = from.y;
        g.players[0].input.jump += 1;
        let (mut top, mut out_top, mut down) = (f32::MIN, 0.0, None);
        for t in 0..(secs / DT) as usize {
            g.players[0].input.f = if push { 1.0 } else { 0.0 };
            g.step();
            let f = feet(g);
            if f.y - floor > top {
                top = f.y - floor;
                out_top = out(f);
            }
            if down.is_none() && t > 3 && f.y <= start + 0.01 {
                down = Some((t + 1) as f32 * DT);
                break;
            }
        }
        Leap {
            top,
            out_top,
            out_down: out(feet(g)),
            down,
        }
    }

    fn said_leap(l: &Leap) -> String {
        format!(
            "at most {:.2} m up, {:.2} m out then; down {} {:.2} m out",
            l.top,
            l.out_top,
            l.down.map_or("never".into(), |t| format!("at {t:.2} s,")),
            l.out_down
        )
    }

    /// Jump pressed every `every` ticks for `secs`, W held as `push` is: the feet's highest
    /// over `floor`, their height at the end, and their lowest in the last 2 s.
    fn presses(g: &mut Game, floor: f32, every: usize, push: bool, secs: f32) -> (f32, f32, f32) {
        let (mut top, mut low) = (f32::MIN, f32::MAX);
        let n = (secs / DT) as usize;
        for t in 0..n {
            let p = &mut g.players[0];
            p.input.f = if push { 1.0 } else { 0.0 };
            if t % every == 0 {
                p.input.jump += 1;
            }
            g.step();
            let h = feet(g).y - floor;
            top = top.max(h);
            if t + 120 >= n {
                low = low.min(h);
            }
        }
        (top, feet(g).y - floor, low)
    }

    #[test]
    fn a_wall_jump_beside_a_wall() {
        // a jump in the open
        let mut g = game();
        let floor = spot(&g);
        put(&mut g, floor + Vec3::Y * 0.05, 0.0);
        for _ in 0..20 {
            g.step();
        }
        let open = leap(&mut g, floor.y, None, false, 3.0);
        // beside the wall on the ground, its face 5 cm, 0.25 m and 0.35 m from your side
        let mut by = Vec::new();
        for gap in [0.05, 0.25, 0.35] {
            let (mut g, floor) = wall_world();
            put(&mut g, floor + Vec3::new(0.0, 0.05, 2.3 - 0.3 - gap), SOUTH);
            for _ in 0..20 {
                g.step();
            }
            by.push((gap, leap(&mut g, floor.y, Some(floor.z + 2.3), false, 3.0)));
        }
        // falling beside it from 4 m up, pressed as the feet pass 3 m
        drop(g);
        let (mut g, floor) = wall_world();
        put(&mut g, floor + Vec3::new(0.0, 4.0, 2.3 - 0.3 - 0.05), SOUTH);
        while feet(&g).y - floor.y > 3.0 {
            g.step();
        }
        let air = leap(&mut g, floor.y, Some(floor.z + 2.3), false, 3.0);
        eprintln!(
            "WALL JUMP: in the open {}; beside the wall on the ground, its face {}; falling past 3 m up 5 cm off it: {}",
            said_leap(&open),
            by.iter()
                .map(|(gap, l)| format!("{gap} m off: {}", said_leap(l)))
                .collect::<Vec<_>>()
                .join("; "),
            said_leap(&air)
        );
        assert!(by[0].1.top > open.top + 0.5 && by[1].1.top > open.top + 0.5);
        assert!(
            (by[2].1.top - open.top).abs() < 0.05,
            "a wall jump beyond the reach"
        );
        assert!(air.top > 3.5 && by[0].1.out_top > 0.5);
        let _ = (WALL_JUMP, WALL_PUSH, WALL_REACH);
    }

    #[test]
    fn climbing_walls_by_wall_jumps() {
        // one wall: W held into it, jump pressed ten times a second, 5 s
        let (mut g, floor) = wall_world();
        put(
            &mut g,
            floor + Vec3::new(0.0, 0.05, 2.3 - 0.3 - 0.05),
            SOUTH,
        );
        for _ in 0..20 {
            g.step();
        }
        let one = presses(&mut g, floor.y, 6, true, 5.0);
        // an alley of two walls 30 m high, 2 and 3 m apart, you between them: pressed ten
        // times a second, no keys
        let mut alleys = Vec::new();
        for apart in [2.0f32, 3.0] {
            let mut g = game();
            let floor = spot(&g);
            for side in [-1.0f32, 1.0] {
                add_box(
                    &mut g,
                    floor + Vec3::new(0.0, 15.0, side * (apart / 2.0 + 0.15)),
                    Vec3::new(10.0, 15.0, 0.15),
                    Quat::IDENTITY,
                );
            }
            put(
                &mut g,
                floor + Vec3::new(0.0, 0.05, -(apart / 2.0) + 0.35),
                SOUTH,
            );
            for _ in 0..20 {
                g.step();
            }
            alleys.push((apart, presses(&mut g, floor.y, 6, false, 5.0)));
        }
        eprintln!(
            "WALL JUMP climbing: one wall, W held, ten presses a second for 5 s: at most {:.2} m up, {:.2} m at the end, at least {:.2} m in the last 2 s; {}",
            one.0,
            one.1,
            one.2,
            alleys
                .iter()
                .map(|(a, (top, end, _))| format!(
                    "an alley {a} m wide, the same without keys: at most {top:.2} m up, {end:.2} m at the end"
                ))
                .collect::<Vec<_>>()
                .join("; ")
        );
        assert!(
            alleys.iter().any(|a| a.1.0 > one.0),
            "no alley climbed higher"
        );
    }

    #[test]
    fn a_wall_jump_at_the_factory() {
        let mut g = game();
        let ray = |g: &Game, from: Vec3, d: Vec3| {
            let r = oxijolt::RayCast::new(v3(from), d.into());
            g.world
                .cast_ray(&r, &oxijolt::QueryFilter::new())
                .ok()
                .flatten()
                .map(|h| (from + d * h.fraction, Vec3::from(h.normal)))
        };
        // the dock's outside face, from the truck court: W held into it, jump pressed once (the
        // factory's since D-140: the warehouse moved north and grown, its dock as it was along its
        // south wall)
        let [fx0, fz0, _, _] = g.city.outskirts.as_ref().expect("the outskirts").factory;
        let x = fx0 + 30.0;
        let (face, n) = ray(&g, Vec3::new(x, 0.6, fz0 - 14.0), Vec3::Z * 20.0).expect("the dock");
        let court = g.floor_at(x, face.z - 1.0, 1.0);
        put(&mut g, Vec3::new(x, court + 0.05, face.z - 0.35), SOUTH);
        for _ in 0..20 {
            g.step();
        }
        let l = leap(&mut g, court, None, true, 2.0);
        let f = feet(&g);
        let on_dock = f.y > court + 1.1 && f.z > face.z;
        // the factory's wall over the dock, stood on the dock beside it between its doors:
        // W held into it, jump pressed ten times a second for 5 s
        let mut wall = None;
        for wx in [40.0, 34.0, 28.0, 22.0, 16.0, 10.0].map(|d| fx0 + d) {
            if let Some((w, wn)) = ray(&g, Vec3::new(wx, 2.6, face.z + 1.0), Vec3::Z * 6.0)
                && wn.y.abs() < 0.2
                && ray(&g, Vec3::new(wx, 5.0, face.z + 1.0), Vec3::Z * 6.0).is_some()
            {
                wall = Some(w);
                break;
            }
        }
        let w = wall.expect("the factory's wall over the dock");
        let deck = g.floor_at(w.x, w.z - 0.6, 3.0);
        put(&mut g, Vec3::new(w.x, deck + 0.05, w.z - 0.35), SOUTH);
        for _ in 0..20 {
            g.step();
        }
        let (top, end, low) = presses(&mut g, deck, 6, true, 5.0);
        eprintln!(
            "WALL JUMP at the factory: the dock's face ({:.2} m high, facing {:?}), W held into it, one press: {}; on the dock after 2 s {on_dock}; its wall over the dock (x {:.0}), W held into it, ten presses a second for 5 s: at most {top:.2} m over the dock, {end:.2} m at the end, at least {low:.2} m in the last 2 s",
            g.floor_at(x, face.z + 1.0, 3.0) - court,
            n,
            said_leap(&l),
            w.x
        );
    }

    #[test]
    fn a_wall_jump_on_the_wand_s_line() {
        // the wand's line on the wall 12 m up and 8 m along (D-50's swing), reeled in 6
        // notches; at 2 s jump pressed, or not: the feet's highest over the next 2 s
        let mut tops = Vec::new();
        for jump in [false, true] {
            let (mut g, floor) = wall_world();
            g.give_wand(0, crate::Tool::Beam);
            let anchor = floor + Vec3::new(-8.0, 12.0, 2.3);
            let eye = feet(&g) + Vec3::Y * (crate::HEIGHT - 0.18);
            let d = anchor - eye;
            g.players[0].input.yaw = (-d.x).atan2(-d.z);
            g.players[0].input.pitch = d.y.atan2(d.with_y(0.0).length());
            g.step();
            g.players[0].input.grab = true;
            // (held past a tap, the grab takes the world: the line, D-95)
            for _ in 0..=crate::wand::TAP {
                g.step();
            }
            assert!(g.players[0].line.is_some(), "no line on the wall");
            let mut top = f32::MIN;
            let mut near = f32::MAX;
            for t in 0..240 {
                if t < 24 && t % 4 == 0 {
                    g.players[0].input.reel = -1.0;
                }
                if jump && t == 120 {
                    g.players[0].input.jump += 1;
                }
                g.step();
                if t >= 120 {
                    let f = feet(&g);
                    top = top.max(f.y - floor.y);
                    near = near.min(floor.z + 2.3 - f.z - 0.3);
                }
            }
            tops.push((top, near, g.players[0].line.is_some()));
        }
        eprintln!(
            "WALL JUMP on the wand's line (D-50's wall swing), the 2 s after 2 s: left alone the feet at most {:.2} m up (your side at least {:.2} m off the wall); jump pressed at 2 s: {:.2} m ({:.2} m off), the line still held {}",
            tops[0].0, tops[0].1, tops[1].0, tops[1].1, tops[1].2
        );
    }
}
