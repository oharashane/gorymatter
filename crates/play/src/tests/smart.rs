//! Smart zombies, measured (D-89): what a zombie cannot get over now (the climbing question),
//! the walled-off zombie dumb and smart, a trip hazard watched and not, the weak point in a row
//! of crates, and the town as a whole with none, a quarter and all of the horde smart.
//!
//! Every scene is on the far floor (`spider::tests::far_game`, flat and empty, 1 km east of the
//! town) with the town's horde taken away and its spider told to stand, the player standing still
//! and put back where they stood after a bite, unless it says otherwise.
//!
//!     cargo test -p play --release climb_measured -- --ignored --nocapture
//!     cargo test -p play --release smart_measured -- --ignored --nocapture

use super::*;
use crate::spider::tests::{AT, far_game};

/// Every zombie of the horde taken away, none to rise in their place, every spider told to
/// stand where it is (as `mix`'s `clear`).
pub(crate) fn clear(g: &mut Game) {
    for z in std::mem::take(&mut g.zombies) {
        for &part in &z.body.parts {
            if let Some(o) = g.objs.iter().position(|o| o.alive && o.body == Some(part)) {
                g.objs[o].alive = false;
                g.removed.push(o);
            }
        }
        let _ = g.world.remove_ragdoll(z.body.id);
    }
    g.horde = 0;
    for s in &mut g.spiders {
        s.told = Some((Vec3::Z, 0.0));
    }
}

/// The far floor, quiet: one player, nobody else.
pub(crate) fn quiet() -> Game {
    let mut g = far_game();
    clear(&mut g);
    g
}

/// Player 0 stood at `at` on what is under it.
pub(crate) fn put(g: &mut Game, at: Vec3) {
    let floor = g.floor_at(at.x, at.z, at.y + 3.0);
    if let Some(cid) = g.players[0].character {
        let _ = g
            .world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(at.with_y(floor + 0.05)));
    }
}

/// Player 0's feet.
pub(crate) fn feet(g: &Game) -> Option<Vec3> {
    g.players[0]
        .character
        .and_then(|c| g.world.character(c).ok())
        .map(|c| Vec3::from(c.position()))
}

/// The city zombie's walk by name, as an index into its kit's walks; a `.gmpl` path under the
/// repo is loaded and added to them (as `mix`'s entries are), so a training snapshot can be
/// measured (D-98's `train/runs/climb/measure.sh`).
pub(crate) fn walk_of(g: &mut Game, name: &str) -> usize {
    if let Some(i) = g.kits[0].walks.iter().position(|w| w.0 == name) {
        return i;
    }
    assert!(name.ends_with(".gmpl"), "no walk {name}");
    let path = repo_root().join(name);
    let p = Policy::load(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    g.kits[0]
        .walks
        .push((name.to_string(), Box::leak(Box::new(p))));
    g.kits[0].walks.len() - 1
}

/// A plain city zombie (size 1, its clip's own rate, not a runner) on `walk` at `at` facing
/// `yaw`; its index.
pub(crate) fn zombie(g: &mut Game, at: Vec3, yaw: f32, walk: &str) -> usize {
    let w = walk_of(g, walk);
    g.spawn_zombie_as(0, w, Variant::default(), false, at, yaw)
        .expect("a zombie");
    g.zombies.len() - 1
}

/// As `zombie`, of the kind a measure names (`ZOMBIE_KIND`: unset or `city-zombie` the plain city
/// zombie; `city-zombie-strong` the strong zombie, at `STRONG_SIZE` in `STRONG_TINT` as the town
/// builds it, D-92), on `walk` given to that kind's kit (a name it has or a `.gmpl` path under the
/// repo, added to its walks).
pub(crate) fn zombie_measured(g: &mut Game, at: Vec3, yaw: f32, walk: &str) -> usize {
    let kind = std::env::var("ZOMBIE_KIND").unwrap_or_default();
    if kind.is_empty() || kind == "city-zombie" {
        return zombie(g, at, yaw, walk);
    }
    let k = g
        .kits
        .iter()
        .position(|kit| kit.model == kind)
        .unwrap_or_else(|| panic!("no kind {kind}"));
    let w = match g.kits[k].walks.iter().position(|w| w.0 == walk) {
        Some(i) => i,
        None => {
            assert!(walk.ends_with(".gmpl"), "no walk {walk} for {kind}");
            let path = repo_root().join(walk);
            let p = Policy::load(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            g.kits[k]
                .walks
                .push((walk.to_string(), Box::leak(Box::new(p))));
            g.kits[k].walks.len() - 1
        }
    };
    let var = if kind == "city-zombie-strong" {
        Variant {
            size: STRONG_SIZE,
            tint: STRONG_TINT,
            ..Variant::default()
        }
    } else {
        Variant::default()
    };
    g.spawn_zombie_as(k, w, var, false, at, yaw)
        .expect("a zombie");
    g.zombies.len() - 1
}

/// A static box: its middle and half sizes.
pub(crate) fn block(g: &mut Game, centre: Vec3, half: Vec3) -> BodyId {
    g.world
        .create_body(
            &Shape::new_box(half.into()).unwrap(),
            &BodySettings::new_static()
                .position(v3(centre))
                .friction(0.9),
        )
        .unwrap()
}

/// A loose crate a metre on a side (as the town's: swept, friction 0.8) of `mass` kg, its middle
/// at `at`.
pub(crate) fn crate_at(g: &mut Game, at: Vec3, mass: f32) -> BodyId {
    let body = g
        .world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(0.5, 0.5, 0.5)).unwrap(),
            &BodySettings::new_dynamic()
                .position(v3(at))
                .mass(mass)
                .friction(0.8)
                .motion_quality(MotionQuality::LinearCast),
        )
        .unwrap();
    let id = g.add_obj(
        Some(body),
        None,
        vec![Vis {
            kind: "box",
            dims: [0.5, 0.5, 0.5],
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            colour: json!({"s": "crate"}),
        }],
    );
    g.objs[id].mat = "wood";
    body
}

/// A parked sedan (hand brake on, neutral) with its middle at `at`, heading `heading` degrees: one of the
/// town's taken from where it stood and made again there.
pub(crate) fn sedan_at(g: &mut Game, at: Vec3, heading: f32) -> usize {
    let slot = g.vehs.iter().position(|v| v.model == "sedan").unwrap();
    let group = g.vehs[slot].group;
    let mut file = vehicle::load(&repo_root().join(vehicle::model_path("sedan"))).unwrap();
    tune(&mut file);
    g.despawn_vehicle(slot);
    g.spawn_vehicle("sedan", file, group, at.with_y(0.5), heading, false, None)
        .unwrap()
}

/// Whether zombie `z` holds player 0.
pub(crate) fn holds(g: &Game, z: usize) -> bool {
    let head = State::read(&g.world, &g.zombies[z].body).pos[h::HEAD];
    g.players[0].grabbed > 0.0 && g.players[0].grabber.is_some_and(|w| w.distance(head) < 0.3)
}

pub(crate) fn pelvis(g: &Game, z: usize) -> Vec3 {
    pose(&g.world, g.zombies[z].body.parts[h::PELVIS]).map_or(Vec3::ZERO, |p| p.0)
}

pub(crate) fn list<T: std::str::FromStr>(var: &str, default: &str) -> Vec<T> {
    std::env::var(var)
        .unwrap_or_else(|_| default.into())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect()
}

/// Runs `jobs` on `MIX_THREADS` (3) threads, each job's result kept in its place.
pub(crate) fn pool<J: Sync, R: Send>(jobs: &[J], f: impl Fn(&J) -> R + Sync) -> Vec<R> {
    let threads: usize = list("MIX_THREADS", "3")[0];
    let next = std::sync::Mutex::new(0usize);
    let out = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| {
                loop {
                    let i = {
                        let mut n = next.lock().unwrap();
                        *n += 1;
                        *n - 1
                    };
                    let Some(j) = jobs.get(i) else { break };
                    let r = f(j);
                    out.lock().unwrap().push((i, r));
                }
            });
        }
    });
    let mut out = out.into_inner().unwrap();
    out.sort_by_key(|o| o.0);
    out.into_iter().map(|o| o.1).collect()
}

// ---------------------------------------------------------------- step 5: what they cannot get over

/// Something across a zombie's way, 8 m across, its near face on the line `AT.z`.
#[derive(Clone, Copy, Debug)]
enum Across {
    /// A step up this high that stays up (a kerb, a platform): the player stands on it.
    Step(f32),
    /// A bar this high and 0.3 m deep (something low across the street, a low wall).
    Bar(f32),
    /// A static block this high and a metre deep (a row of crates that do not move).
    Block(f32),
    /// A row of eight loose crates a metre on a side, this heavy each (kg).
    Crates(f32),
    /// A parked sedan broadside.
    Sedan,
    /// A drop this deep (D-108): the zombie starts on a platform 10 m deep whose far edge is the
    /// line, the player on the floor past it.
    Drop(f32),
}

impl Across {
    fn parse(s: &str) -> Option<Self> {
        let (k, v) = s.split_once(':').unwrap_or((s, "0"));
        let v: f32 = v.parse().ok()?;
        Some(match k {
            "step" => Across::Step(v),
            "bar" => Across::Bar(v),
            "block" => Across::Block(v),
            "crates" => Across::Crates(v),
            "sedan" => Across::Sedan,
            "drop" => Across::Drop(v),
            _ => return None,
        })
    }

    /// How far it reaches either side of the way (m): crossing farther out is going round.
    fn half(self) -> f32 {
        match self {
            Across::Sedan => 2.4,
            _ => 4.0,
        }
    }

    /// Made in `g`; how far past `AT.z` its far side is (m).
    fn make(self, g: &mut Game) -> f32 {
        match self {
            Across::Step(h) => {
                block(
                    g,
                    AT + Vec3::new(0.0, h / 2.0, 5.0),
                    Vec3::new(4.0, h / 2.0, 5.0),
                );
                0.5
            }
            Across::Bar(h) => {
                block(
                    g,
                    AT + Vec3::new(0.0, h / 2.0, 0.15),
                    Vec3::new(4.0, h / 2.0, 0.15),
                );
                0.3
            }
            Across::Block(h) => {
                block(
                    g,
                    AT + Vec3::new(0.0, h / 2.0, 0.5),
                    Vec3::new(4.0, h / 2.0, 0.5),
                );
                1.0
            }
            Across::Crates(m) => {
                for i in 0..8 {
                    crate_at(g, AT + Vec3::new(i as f32 - 3.5, 0.5, 0.5), m);
                }
                1.0
            }
            Across::Sedan => {
                // (broadside: its heading in degrees, its length across the way)
                let slot = sedan_at(g, AT + Vec3::Z * 1.0, 90.0);
                let e = g
                    .world
                    .body_bounds(g.vehs[slot].built.chassis)
                    .map(|(a, b)| (Vec3::from(b) - Vec3::from(a)).abs())
                    .unwrap_or(Vec3::ZERO);
                eprintln!(
                    "CLIMB the sedan's chassis spans {:.2} m across, {:.2} m along, {:.2} m high",
                    e.x, e.z, e.y
                );
                1.0 + e.z / 2.0
            }
            Across::Drop(h) => {
                block(
                    g,
                    AT + Vec3::new(0.0, h / 2.0, -5.0),
                    Vec3::new(4.0, h / 2.0, 5.0),
                );
                0.0
            }
        }
    }

    /// How high the zombie starts (m): on the platform of a drop.
    fn start_y(self) -> f32 {
        match self {
            Across::Drop(h) => h,
            _ => 0.0,
        }
    }
}

/// What one zombie did at something across its way.
#[derive(Clone, Copy, Debug, Default)]
struct Crossing {
    /// Seconds to get its middle 0.3 m past the far side within 4 m of the middle (over, not
    /// round), if it did.
    over: Option<f32>,
    /// Went round an end instead.
    round: bool,
    took: Option<f32>,
    falls: u32,
    /// The stuck rule took it (D-61).
    stuck_died: bool,
    /// The highest its pelvis rose over the floor, and how far what was across moved (m).
    high: f32,
    moved: f32,
    /// Its step-ups (D-108): begun, ended up on the step upright, ended in a fall.
    steps: u32,
    stepped: u32,
    step_falls: u32,
    /// The longest it lay or was getting up at a time (s).
    down_most: f32,
}

/// The world's `Climbers` setting from `CLIMBERS` (0 none, 1 the smart ones, 2 every zombie;
/// unset: the game's default), and zombie `z` made smart with `CLIMB_SMART=1` (D-108).
pub(crate) fn climb_knobs(g: &mut Game, z: usize) {
    if let Some(&c) = list::<f32>("CLIMBERS", "").first() {
        g.settings.set_for_test(settings::K::Climbers, c);
    }
    if std::env::var("CLIMB_SMART").is_ok_and(|v| v == "1") {
        make_smart(g, z);
    }
}

/// A zombie 6 m before `what` walking to the player 6 m past it, `secs` s.
fn cross(what: Across, walk: &str, aside: f32, secs: f32) -> Crossing {
    let mut g = quiet();
    // (`GETUP_FRONT`, `GETUP_BACK`: other get-ups in its brain, D-116's addition)
    super::stepup::try_getups(&mut g);
    let bodies0 = g.world.body_count();
    let far = what.make(&mut g);
    let you = AT + Vec3::Z * (far + 5.0);
    // (what was made, to see whether it moved: a car's chassis, the crates)
    let made: Vec<(BodyId, Vec3)> = match what {
        Across::Sedan => g
            .vehs
            .iter()
            .find(|v| {
                v.model == "sedan"
                    && pose(&g.world, v.built.chassis).is_some_and(|p| p.0.distance(AT) < 5.0)
            })
            .and_then(|v| pose(&g.world, v.built.chassis).map(|p| (v.built.chassis, p.0)))
            .into_iter()
            .collect(),
        Across::Crates(_) => g
            .objs
            .iter()
            .filter(|o| o.alive && o.mat == "wood")
            .filter_map(|o| o.body.and_then(|b| pose(&g.world, b).map(|p| (b, p.0))))
            .filter(|(_, p)| p.distance(AT) < 6.0)
            .collect(),
        _ => Vec::new(),
    };
    let _ = bodies0;
    put(&mut g, you);
    let start = AT + Vec3::new(aside, what.start_y(), -6.0);
    // (`CLIMB_KIND`: a kind of the town's other than the city zombie, on its own walk, built as
    // the game builds it; D-108's strong zombie)
    let z = match std::env::var("CLIMB_KIND") {
        Ok(k) if !k.is_empty() => {
            let kind = g.kit_for(&repo_root(), &k).expect("the kind");
            let var = g.variant_draw(kind, 0);
            g.spawn_zombie_as(kind, 0, var, false, start, 0.0)
                .expect("a zombie");
            g.zombies.len() - 1
        }
        _ => zombie(&mut g, start, 0.0, walk),
    };
    climb_knobs(&mut g, z);
    let mut c = Crossing::default();
    let mut down = 0.0f32;
    for t in 1..=(secs / DT) as u64 {
        g.step();
        if feet(&g).is_some_and(|p| p.distance(you) > 1.0) && g.players[0].mode == Mode::Walk {
            put(&mut g, you);
        }
        let Some(br) = g.zombies[z].brain.as_ref() else {
            c.stuck_died = true;
            break;
        };
        c.falls = br.falls;
        (c.steps, c.stepped, c.step_falls) = (br.steps, br.stepped, br.step_falls);
        down = if br.now == brain::Now::Skill {
            0.0
        } else {
            down + DT
        };
        c.down_most = c.down_most.max(down);
        let p = pelvis(&g, z);
        if (p.z - AT.z).abs() < far + 0.5 {
            c.high = c.high.max(p.y);
        }
        c.moved = made
            .iter()
            .filter_map(|(b, p0)| pose(&g.world, *b).map(|q| (q.0 - *p0).with_y(0.0).length()))
            .fold(0.0, f32::max);
        if c.over.is_none() && !c.round && p.z > AT.z + far + 0.3 {
            if (p.x - AT.x).abs() < what.half() {
                c.over = Some(t as f32 * DT);
            } else {
                c.round = true;
            }
        }
        if holds(&g, z) {
            c.took = Some(t as f32 * DT);
            break;
        }
    }
    c
}

#[test]
#[ignore = "slow: CLIMB=step:0.2,bar:0.3 cargo test --release climb_measured -- --ignored --nocapture"]
fn climb_measured() {
    // (`CLIMB_WALKS`: the walks, by name or a `.gmpl` path under the repo, comma-separated;
    // the town's two when unset)
    let things: Vec<String> = std::env::var("CLIMB")
        .unwrap_or_else(|_| {
            "step:0.1,step:0.15,step:0.2,step:0.25,step:0.3,step:0.4,bar:0.1,bar:0.15,bar:0.2,\
             bar:0.3,bar:0.4,bar:0.5,bar:0.7,block:0.5,block:1,crates:30,sedan"
                .into()
        })
        .split(',')
        .map(|s| s.trim().to_string())
        .collect();
    let walks: Vec<String> = std::env::var("CLIMB_WALKS")
        .unwrap_or_else(|_| "walk-16_15-kerb,walk-104_02-r100-slope".into())
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let asides: Vec<f32> = list("CLIMB_ASIDES", "-1,0,1");
    let secs: f32 = list("CLIMB_SECS", "40")[0];
    let mut jobs = Vec::new();
    for t in &things {
        let what = Across::parse(t).unwrap_or_else(|| panic!("CLIMB: {t}?"));
        for w in &walks {
            for &a in &asides {
                jobs.push((t.clone(), what, w.as_str(), a));
            }
        }
    }
    let out = pool(&jobs, |(t, what, w, a)| {
        let c = cross(*what, w, *a, secs);
        eprintln!(
            "CLIMBRUN: {t} {w} aside {a}: over {:?}, round {}, took hold {:?}, falls {}, died stuck {}, pelvis at most {:.2} m over it, what was across moved {:.2} m, step-ups {} (up {}, fell {}), down {:.1} s at most",
            c.over,
            c.round,
            c.took,
            c.falls,
            c.stuck_died,
            c.high,
            c.moved,
            c.steps,
            c.stepped,
            c.step_falls,
            c.down_most
        );
        c
    });
    eprintln!(
        "CLIMB: what | runs | over | round | took hold | s to get over (mean) | falls | died stuck | step-ups | up | fell stepping | down 15 s or more at a time"
    );
    for t in &things {
        let c: Vec<&Crossing> = jobs
            .iter()
            .zip(&out)
            .filter(|(j, _)| j.0 == *t)
            .map(|(_, c)| c)
            .collect();
        let over: Vec<f32> = c.iter().filter_map(|c| c.over).collect();
        eprintln!(
            "CLIMB: {t} | {} | {} | {} | {} | {:.1} | {} | {} | {} | {} | {} | {}",
            c.len(),
            over.len(),
            c.iter().filter(|c| c.round).count(),
            c.iter().filter(|c| c.took.is_some()).count(),
            over.iter().sum::<f32>() / over.len().max(1) as f32,
            c.iter().map(|c| c.falls).sum::<u32>(),
            c.iter().filter(|c| c.stuck_died).count(),
            c.iter().map(|c| c.steps).sum::<u32>(),
            c.iter().map(|c| c.stepped).sum::<u32>(),
            c.iter().map(|c| c.step_falls).sum::<u32>(),
            c.iter().filter(|c| c.down_most >= 15.0).count(),
        );
    }
}

// ---------------------------------------------------------------- the scenes, dumb and smart

/// Zombie `z` made smart (D-89), with the knobs `SMART_TURN` (rad/s; `inf` at once),
/// `SMART_LOOK`, `SMART_LEARN`, `SMART_PROBE` (0 off) as set.
pub(crate) fn make_smart(g: &mut Game, z: usize) {
    g.zombies[z].wits = crate::smart::Wits::smart();
    knobs(g);
}

/// The smart ones' knobs from the environment.
pub(crate) fn knobs(g: &mut Game) {
    if let Some(&t) = list::<f32>("SMART_TURN", "").first() {
        g.smart_tune.turn = t;
    }
    let off = |k: &str| std::env::var(k).is_ok_and(|v| v == "0");
    g.smart_tune.look = !off("SMART_LOOK");
    g.smart_tune.learn = !off("SMART_LEARN");
    g.smart_tune.probe = !off("SMART_PROBE");
    g.smart_tune.reach = !off("SMART_REACH");
}

/// How one zombie went in a scene.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Went {
    /// Seconds to take hold of the player, if it did.
    pub(crate) took: Option<f32>,
    /// Seconds to its death by the stuck rule, if it died so.
    pub(crate) died: Option<f32>,
    pub(crate) falls: u32,
    /// Seconds watched (to taking hold, its death, or the end).
    pub(crate) secs: f32,
    /// A smart one's plans, looks, falls it learned from, probes begun.
    pub(crate) plans: u32,
    pub(crate) looks: u32,
    pub(crate) learned: u32,
    pub(crate) probes: u32,
    /// The most its wish turned in a tick, as rad/s.
    pub(crate) turn_most: f32,
    /// In the pen: the place it chose to push at was the light crate's (within 1 m of it across),
    /// when it chose; when (s); and how far the light crate moved by the end (m).
    pub(crate) chose_light: Option<bool>,
    pub(crate) chose_at: Option<f32>,
    pub(crate) light_moved: f32,
}

/// Steps `g` up to `secs` s with zombie `z` after the player at `you` (put back there after a
/// bite), until it takes hold or dies; `each` sees every tick. `TRACE` prints it each second.
pub(crate) fn run(
    g: &mut Game,
    z: usize,
    you: Vec3,
    secs: f32,
    mut each: impl FnMut(&mut Game, u64),
) -> Went {
    let trace = std::env::var("TRACE").is_ok();
    let mut w = Went::default();
    let mut wish = g.zombies[z].brain.as_ref().map_or(Vec3::Z, |b| b.wish);
    let mut was_walking = false;
    for t in 1..=(secs / DT) as u64 {
        each(g, t);
        g.step();
        w.secs = t as f32 * DT;
        if feet(g).is_some_and(|p| p.distance(you) > 1.0) && g.players[0].mode == Mode::Walk {
            put(g, you);
        }
        let Some(br) = g.zombies[z].brain.as_ref() else {
            w.died = Some(t as f32 * DT);
            break;
        };
        w.falls = br.falls;
        // (the wish's turn walking on, away from them: not setting off, not at them)
        let walking = br.now == brain::Now::Skill
            && br.want != Gait::Idle
            && (pelvis(g, z) - you).with_y(0.0).length() > 3.0;
        if walking && was_walking {
            let a = wish.with_y(0.0).normalize_or_zero();
            let b = br.wish.with_y(0.0).normalize_or_zero();
            w.turn_most = w.turn_most.max(a.dot(b).clamp(-1.0, 1.0).acos() / DT);
        }
        was_walking = walking;
        wish = br.wish;
        if let Some(m) = g.zombies[z].wits.mind.as_ref() {
            w.plans = m.plans;
            w.looks = m.looks;
            w.learned = m.learned;
            w.probes = m.probes;
        }
        if trace && t % 60 == 0 {
            let p = pelvis(g, z);
            let m = g.zombies[z].wits.mind.as_ref();
            eprintln!(
                "TRACE {:.0} s: pelvis ({:.2}, {:.2}, {:.2}) {:?} {:?} falls {} wish ({:.2}, {:.2}) order {:?} route {:?} probe {:?}",
                t as f32 * DT,
                p.x - AT.x,
                p.y,
                p.z - AT.z,
                br.want,
                br.now,
                br.falls,
                br.wish.x,
                br.wish.z,
                m.map(|m| m.order),
                m.map(|m| m
                    .route
                    .points
                    .iter()
                    .map(|q| ((q.x - AT.x) * 10.0).round() / 10.0)
                    .zip(
                        m.route
                            .points
                            .iter()
                            .map(|q| ((q.z - AT.z) * 10.0).round() / 10.0)
                    )
                    .collect::<Vec<_>>()),
                m.and_then(|m| m.probe.as_ref().map(|p| (p.at, p.chose, p.gave.clone()))),
            );
        }
        if holds(g, z) {
            w.took = Some(t as f32 * DT);
            break;
        }
    }
    w
}

/// D-61's walled-off zombie: the player at `AT`, a wall 20 m across 4 m off, the zombie 8 m off
/// behind it (`aside` m to one side), on `walk`, smart or not, `secs` s.
pub(crate) fn walled(walk: &str, aside: f32, smart: bool, secs: f32) -> Went {
    let mut g = quiet();
    put(&mut g, AT);
    // (after the player as D-61 and D-89 had it, through the wall: since D-179 it would not know
    // they are there; the way round is what this scene measures)
    g.smart_tune.telepathy = true;
    block(
        &mut g,
        AT + Vec3::new(0.0, 1.5, 4.0),
        Vec3::new(10.0, 1.5, 0.25),
    );
    let z = zombie(
        &mut g,
        AT + Vec3::new(aside, 0.0, 8.0),
        std::f32::consts::PI,
        walk,
    );
    if smart {
        make_smart(&mut g, z);
    }
    run(&mut g, z, AT, secs, |_, _| {})
}

/// A table row: how many took hold, mean seconds to, died stuck, falls a minute.
pub(crate) fn row(name: &str, w: &[Went]) -> String {
    let took: Vec<f32> = w.iter().filter_map(|w| w.took).collect();
    let died: Vec<f32> = w.iter().filter_map(|w| w.died).collect();
    let secs: f32 = w.iter().map(|w| w.secs).sum();
    let falls: u32 = w.iter().map(|w| w.falls).sum();
    format!(
        "{name} | {} | {} | {:.1} | {} | {:.1} | {} | {:.2} | {:.2} | plans {} looks {} learned {} probes {} | turn most {:.1} rad/s",
        w.len(),
        took.len(),
        took.iter().sum::<f32>() / took.len().max(1) as f32,
        died.len(),
        died.iter().sum::<f32>() / died.len().max(1) as f32,
        falls,
        falls as f32 / (secs / 60.0),
        secs / w.len().max(1) as f32,
        w.iter().map(|w| w.plans).sum::<u32>(),
        w.iter().map(|w| w.looks).sum::<u32>(),
        w.iter().map(|w| w.learned).sum::<u32>(),
        w.iter().map(|w| w.probes).sum::<u32>(),
        w.iter().map(|w| w.turn_most).fold(0.0, f32::max),
    )
}

const ROW_HEAD: &str = "what | runs | took hold | s to (mean) | died stuck | s to die (mean) | falls | falls a minute | s watched (mean)";

const WALKS: [&str; 2] = ["walk-16_15-kerb", "walk-104_02-r100-slope"];

#[test]
#[ignore = "slow: cargo test --release smart_walled -- --ignored --nocapture"]
fn smart_walled() {
    let asides: Vec<f32> = list("SMART_ASIDES", "-2,-1,0,1,2");
    let secs: f32 = list("SMART_SECS", "90")[0];
    let kinds: Vec<String> = list("SMART_KINDS", "dumb,smart");
    let mut jobs = Vec::new();
    for k in &kinds {
        for w in WALKS {
            for &a in &asides {
                jobs.push((k.clone(), w, a));
            }
        }
    }
    let out = pool(&jobs, |(k, w, a)| {
        let r = walled(w, *a, k == "smart", secs);
        eprintln!("WALLRUN: {k} {w} aside {a}: {r:?}");
        r
    });
    eprintln!("WALL: {ROW_HEAD}");
    for k in &kinds {
        let w: Vec<Went> = jobs
            .iter()
            .zip(&out)
            .filter(|(j, _)| j.0 == *k)
            .map(|(_, r)| *r)
            .collect();
        eprintln!("WALL: {}", row(k, &w));
    }
}

/// The walk grid about a place, as text (`SMART_AT` x,z, the town's start unless set; `SMART_HALF`
/// m each way, 20).
#[test]
#[ignore = "a look: cargo test --release nav_picture -- --ignored --nocapture"]
fn nav_picture() {
    let mut g = quiet();
    block(
        &mut g,
        AT + Vec3::new(0.0, 1.5, 4.0),
        Vec3::new(10.0, 1.5, 0.25),
    );
    block(
        &mut g,
        AT + Vec3::new(0.0, 0.075, -6.0),
        Vec3::new(8.0, 0.075, 0.15),
    );
    g.step();
    let half: f32 = list("SMART_HALF", "14")[0];
    let (pic, us) = g.nav.picture(&g.world, AT, half, 1);
    eprintln!("NAV the wall and a bar on the far floor ({us:.0} µs a tile):\n{pic}");
    let at: Vec<f32> = list("SMART_AT", "");
    let start = feet(
        &Game::new(1987, &repo_root())
            .map(|mut g| {
                let (tx, rx) = mpsc::channel();
                std::mem::forget(rx);
                g.join(tx);
                g
            })
            .unwrap(),
    )
    .unwrap();
    let at = if at.len() == 2 {
        Vec3::new(at[0], 0.0, at[1])
    } else {
        start
    };
    let mut t = Game::new(1987, &repo_root()).unwrap();
    t.step();
    let half: f32 = list("SMART_HALF", "20")[0];
    let stride: usize = list("SMART_STRIDE", "1")[0];
    let (pic, us) = t.nav.picture(&t.world, at, half, stride);
    eprintln!(
        "NAV the town about ({:.1}, {:.1}) ({us:.0} µs a tile):\n{pic}",
        at.x, at.z
    );
}

/// What a cell's look costs, by kind of query (µs each), at 4,000 points about the town's start.
#[test]
#[ignore = "a measure: cargo test --release nav_query_cost -- --ignored --nocapture"]
fn nav_query_cost() {
    let mut g = Game::new(1987, &repo_root()).unwrap();
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    // (a step first: the broad phase is tidied in a step)
    if std::env::var("NAVCOST_NOSTEP").is_err() {
        g.step();
    }
    let at = feet(&g).unwrap();
    let statics = [oxijolt::ObjectLayer::NON_MOVING];
    let filter = QueryFilter::new().object_layers(&statics);
    let pts: Vec<Vec3> = (0..4000)
        .map(|i| {
            at + Vec3::new(
                (i % 80) as f32 * 0.5 - 20.0,
                0.0,
                (i / 80) as f32 * 0.5 - 12.0,
            )
        })
        .collect();
    let slab = Shape::new_box(oxijolt::Vec3::new(0.249, 0.02, 0.249)).unwrap();
    let col = Shape::new_box(oxijolt::Vec3::new(0.249, 0.85, 0.249)).unwrap();
    let t0 = Instant::now();
    let mut inside = 0;
    for p in &pts {
        let ray = oxijolt::RayCast::new(
            RVec3::new(p.x, 2.0, p.z),
            oxijolt::Vec3::new(0.0, -5.0, 0.0),
        );
        if g.world
            .cast_ray(&ray, &filter)
            .ok()
            .flatten()
            .is_some_and(|h| h.fraction <= 0.0)
        {
            inside += 1;
        }
    }
    let ray_us = t0.elapsed().as_secs_f64() * 1e6 / pts.len() as f64;
    let t0 = Instant::now();
    let mut slab_in = 0;
    for p in &pts {
        let c = oxijolt::ShapeCast::new(
            &slab,
            RVec3::new(p.x, 2.0, p.z),
            Quat::IDENTITY.into(),
            oxijolt::Vec3::new(0.0, -5.0, 0.0),
        );
        if g.world
            .cast_shape(&c, &filter)
            .ok()
            .flatten()
            .is_some_and(|h| h.fraction <= 0.0)
        {
            slab_in += 1;
        }
    }
    let slab_us = t0.elapsed().as_secs_f64() * 1e6 / pts.len() as f64;
    let t0 = Instant::now();
    let mut col_hit = 0;
    for p in &pts {
        let q = oxijolt::CollideShape::new(&col, RVec3::new(p.x, 1.1, p.z), Quat::IDENTITY.into());
        if g.world
            .collide_shape(&q, &filter)
            .is_ok_and(|h| !h.is_empty())
        {
            col_hit += 1;
        }
    }
    let col_us = t0.elapsed().as_secs_f64() * 1e6 / pts.len() as f64;
    eprintln!(
        "NAVCOST: a ray {ray_us:.1} µs ({inside} start inside), a slab cast {slab_us:.1} µs ({slab_in} at 0), a column overlap {col_us:.1} µs ({col_hit} hit), {} points",
        pts.len()
    );
}

/// Whether a zombie standing (idle) turns toward its wish, and how a walker turns told 90° off at
/// once and at `smart::TURN`: the chest's facing each half second (`cargo test --release
/// idle_turns -- --ignored --nocapture`).
#[test]
#[ignore = "a look: cargo test --release idle_turns -- --ignored --nocapture"]
fn idle_turns() {
    for walk in WALKS {
        for (name, gait, rate) in [
            ("idle, wished 90° at once", Gait::Idle, f32::INFINITY),
            ("walking, wished 90° at once", Gait::Walk, f32::INFINITY),
            ("walking, wished 90° at 1.5 rad/s", Gait::Walk, 1.5),
        ] {
            let mut g = quiet();
            put(&mut g, AT + Vec3::new(200.0, 0.0, 0.0));
            let z = zombie(&mut g, AT, 0.0, walk);
            for _ in 0..60 {
                g.step();
            }
            // (driven here, not by the game: out of its list, its brain ticked by hand)
            let mut zb = g.zombies.remove(z);
            let head_up = g.kits[0].head_up;
            let ground = [g.ground];
            let drive = |g: &mut Game, zb: &mut Zombie, wish: Vec3, gait: Gait| {
                let st = State::read(&g.world, &zb.body);
                let b = zb.brain.as_mut().unwrap();
                b.wish = wish;
                b.ask(gait);
                let _ = b.tick(&mut g.world, &zb.body, &st, &ground, head_up);
                g.step();
            };
            if gait == Gait::Walk {
                for _ in 0..120 {
                    drive(&mut g, &mut zb, Vec3::Z, Gait::Walk);
                }
            }
            let start = State::read(&g.world, &zb.body).pos[h::PELVIS];
            let mut line = String::new();
            let mut wish = Vec3::Z;
            for t in 0..240 {
                wish = crate::smart::turned(wish, Vec3::X, rate * DT);
                drive(&mut g, &mut zb, wish, gait);
                if t % 30 == 29 {
                    let st = State::read(&g.world, &zb.body);
                    let f = st.rot[h::CHEST] * Vec3::Z;
                    let p = st.pos[h::PELVIS] - start;
                    line += &format!(
                        " {:.0}°({:.1},{:.1})",
                        f.x.atan2(f.z).to_degrees(),
                        p.x,
                        p.z
                    );
                }
            }
            g.zombies.push(zb);
            let z = g.zombies.len() - 1;
            let falls = g.zombies[z].brain.as_ref().map_or(0, |b| b.falls);
            eprintln!("TURNS {walk} {name}: facing (where) each half second:{line}; falls {falls}");
        }
    }
}

// ---------------------------------------------------------------- the trip hazard

/// The shove that stages a dumb one's fall at the bar (N·s at its chest; D-61's tests shove a
/// zombie over with 200).
const SHOVE: f32 = 150.0;

/// A street (two building fronts 12 m apart, 3 m tall, 40 m long) with a bar `TRIP_BAR` m high
/// (0.15: the kerb's height, sharp, 0.3 m deep) across it from one front to 2.5 m short of the
/// other; the player 8 m past it. A dumb zombie walks ahead of a smart one (`watched`) or the
/// smart one comes alone. How the smart one went, its falls within 2 m of the bar, whether it
/// crossed through the gap, and whether the dumb one fell at the bar where it could be seen.
#[derive(Clone, Copy, Debug, Default)]
struct Trip {
    went: Went,
    bar_falls: u32,
    through_gap: bool,
    over_bar: bool,
    dumb_fell_at_bar: bool,
    learned: u32,
}

/// `shove`: the dumb one is shoved over at the chest (150 N·s ahead) as its middle passes 0.4 m
/// beyond the bar, if it has not fallen there of itself: its fall at the bar staged, as D-61's
/// tests shove a zombie, where whether it trips is chance (D-87: the same zombie a hundredth
/// bigger falls half again as often; after D-93's merge the dumb one at 3 m aside stepped over).
fn trip(walk: &str, aside: f32, watched: bool, shove: bool, secs: f32) -> Trip {
    let bar_h: f32 = list("TRIP_BAR", "0.15")[0];
    let mut g = quiet();
    for x in [-6.25f32, 6.25] {
        block(
            &mut g,
            AT + Vec3::new(x, 1.5, 0.0),
            Vec3::new(0.25, 1.5, 20.0),
        );
    }
    // (the bar from the west front to 2.5 m short of the east one)
    let (b0, b1) = (-6.0f32, 3.5f32);
    block(
        &mut g,
        AT + Vec3::new((b0 + b1) / 2.0, bar_h / 2.0, 0.15),
        Vec3::new((b1 - b0) / 2.0, bar_h / 2.0, 0.15),
    );
    let you = AT + Vec3::Z * 8.0;
    put(&mut g, you);
    let z = zombie(&mut g, AT + Vec3::new(aside, 0.0, -11.0), 0.0, walk);
    make_smart(&mut g, z);
    let mut dumb = None;
    if watched {
        dumb = Some(zombie(&mut g, AT + Vec3::new(aside, 0.0, -4.0), 0.0, walk));
    }
    let mut t = Trip::default();
    let mut falls_seen = 0;
    let mut gone_at: Option<u64> = None;
    let mut shoved = false;
    let w = run(&mut g, z, you, secs, |g, tick| {
        // (the dumb one taken away half a second after it falls at the bar, or once it is past
        // it: it would take hold of the player first)
        if let Some(d) = dumb {
            let Some(br) = g.zombies[d].brain.as_ref() else {
                return;
            };
            let p = pelvis(g, d);
            if shove && !shoved && br.falls == 0 && br.now == brain::Now::Skill && p.z > AT.z + 0.4
            {
                shoved = true;
                let chest = g.zombies[d].body.parts[h::CHEST];
                if let Ok(mut b) = g.world.body_mut(chest) {
                    let _ = b.add_impulse((Vec3::Z * SHOVE).into());
                }
            }
            if br.falls > 0 && (p.z - AT.z).abs() < 2.0 && !t.dumb_fell_at_bar {
                t.dumb_fell_at_bar = true;
                gone_at = Some(tick + 30);
            }
            if p.z > AT.z + 2.0 && gone_at.is_none() {
                gone_at = Some(tick);
            }
            if gone_at.is_some_and(|at| tick >= at) {
                // (taken out of the world: made after the smart one, its going moves no index)
                let zd = g.zombies.remove(d);
                for &part in &zd.body.parts {
                    if let Some(o) = g.objs.iter().position(|o| o.alive && o.body == Some(part)) {
                        g.objs[o].alive = false;
                        g.removed.push(o);
                    }
                }
                let _ = g.world.remove_ragdoll(zd.body.id);
                dumb = None;
            }
        }
        let _ = falls_seen;
        if let Some(br) = g.zombies[z].brain.as_ref() {
            let p = pelvis(g, z);
            if br.falls > falls_seen {
                falls_seen = br.falls;
                if (p.z - AT.z).abs() < 2.0 {
                    t.bar_falls += 1;
                }
            }
            if p.z > AT.z + 0.5 && !t.through_gap && !t.over_bar {
                if p.x - AT.x > b1 {
                    t.through_gap = true;
                } else {
                    t.over_bar = true;
                }
            }
        }
    });
    t.went = w;
    t.learned = w.learned;
    t
}

#[test]
#[ignore = "slow: cargo test --release smart_trip -- --ignored --nocapture"]
fn smart_trip() {
    let shove = std::env::var("TRIP_SHOVE").is_ok_and(|v| v == "1");
    let asides: Vec<f32> = list("SMART_ASIDES", "-3,-1.5,0,1.5,3");
    let secs: f32 = list("SMART_SECS", "60")[0];
    let mut jobs = Vec::new();
    for watched in [false, true] {
        for w in WALKS {
            for &a in &asides {
                jobs.push((watched, w, a));
            }
        }
    }
    let out = pool(&jobs, |(watched, w, a)| {
        let r = trip(w, *a, *watched, shove, secs);
        eprintln!("TRIPRUN: watched {watched} {w} aside {a}: {r:?}");
        r
    });
    eprintln!(
        "TRIP: smart one | runs | the dumb one fell at the bar | falls at the bar | over the bar | through the gap | took hold | s to (mean) | learned"
    );
    for watched in [false, true] {
        for only_seen in [false, true] {
            if only_seen && !watched {
                continue;
            }
            let r: Vec<Trip> = jobs
                .iter()
                .zip(&out)
                .filter(|(j, r)| j.0 == watched && (!only_seen || r.dumb_fell_at_bar))
                .map(|(_, r)| *r)
                .collect();
            let took: Vec<f32> = r.iter().filter_map(|r| r.went.took).collect();
            eprintln!(
                "TRIP: {} | {} | {} | {} | {} | {} | {} | {:.1} | {}",
                match (watched, only_seen) {
                    (false, _) => "alone",
                    (true, false) => "behind a dumb one",
                    (true, true) => "behind a dumb one that fell at the bar",
                },
                r.len(),
                r.iter().filter(|r| r.dumb_fell_at_bar).count(),
                r.iter().map(|r| r.bar_falls).sum::<u32>(),
                r.iter().filter(|r| r.over_bar).count(),
                r.iter().filter(|r| r.through_gap).count(),
                took.len(),
                took.iter().sum::<f32>() / took.len().max(1) as f32,
                r.iter().map(|r| r.learned).sum::<u32>(),
            );
        }
    }
}

// ---------------------------------------------------------------- probing

/// The player in a pen (static walls 3 m tall on three sides, 8 m across) closed by a row of
/// eight crates a metre on a side, `PROBE_HEAVY` kg each (200) but one at `light` of
/// `PROBE_LIGHT` kg (10); the zombie 12 m out, `aside` m along.
fn pen(walk: &str, aside: f32, light: usize, smart: bool, secs: f32) -> Went {
    let heavy: f32 = list("PROBE_HEAVY", "200")[0];
    let lightw: f32 = list("PROBE_LIGHT", "10")[0];
    let mut g = quiet();
    let mut light_body = None;
    for (c, h) in [
        (Vec3::new(-4.25, 1.5, 0.0), Vec3::new(0.25, 1.5, 3.5)),
        (Vec3::new(4.25, 1.5, 0.0), Vec3::new(0.25, 1.5, 3.5)),
        (Vec3::new(0.0, 1.5, -3.75), Vec3::new(4.5, 1.5, 0.25)),
    ] {
        block(&mut g, AT + c, h);
    }
    for i in 0..8 {
        let m = if i == light { lightw } else { heavy };
        let b = crate_at(&mut g, AT + Vec3::new(i as f32 - 3.5, 0.5, 3.0), m);
        if i == light {
            light_body = Some(b);
        }
    }
    let light_at = AT + Vec3::new(light as f32 - 3.5, 0.5, 3.0);
    put(&mut g, AT);
    let z = zombie(
        &mut g,
        AT + Vec3::new(aside, 0.0, 12.0),
        std::f32::consts::PI,
        walk,
    );
    if smart {
        make_smart(&mut g, z);
    }
    let mut chose: Option<(bool, f32)> = None;
    let mut w = run(&mut g, z, AT, secs, |g, t| {
        if chose.is_none() {
            if let Some(pr) = g.zombies[z]
                .wits
                .mind
                .as_ref()
                .and_then(|m| m.probe.as_ref())
            {
                if let Some((k, _)) = pr.chose {
                    let at_light = (pr.spots[k].point.x - light_at.x).abs() < 1.0;
                    chose = Some((at_light, t as f32 * DT));
                }
            }
        }
    });
    w.chose_light = chose.map(|c| c.0);
    w.chose_at = chose.map(|c| c.1);
    w.light_moved = light_body
        .and_then(|b| pose(&g.world, b))
        .map_or(0.0, |p| (p.0 - light_at).with_y(0.0).length());
    w
}

#[test]
#[ignore = "slow: cargo test --release smart_probe -- --ignored --nocapture"]
fn smart_probe() {
    let lights: Vec<usize> = list("PROBE_AT", "0,2,5,7");
    let asides: Vec<f32> = list("SMART_ASIDES", "-1,1");
    let secs: f32 = list("SMART_SECS", "90")[0];
    let kinds: Vec<String> = list("SMART_KINDS", "dumb,smart");
    let mut jobs = Vec::new();
    for k in &kinds {
        for w in WALKS {
            for &l in &lights {
                for &a in &asides {
                    jobs.push((k.clone(), w, l, a));
                }
            }
        }
    }
    let out = pool(&jobs, |(k, w, l, a)| {
        let r = pen(w, *a, *l, k == "smart", secs);
        eprintln!("PROBERUN: {k} {w} light crate {l} aside {a}: {r:?}");
        r
    });
    eprintln!("PROBE: {ROW_HEAD}");
    for k in &kinds {
        let w: Vec<Went> = jobs
            .iter()
            .zip(&out)
            .filter(|(j, _)| j.0 == *k)
            .map(|(_, r)| *r)
            .collect();
        eprintln!("PROBE: {}", row(k, &w));
        let chose: Vec<f32> = w.iter().filter_map(|w| w.chose_at).collect();
        eprintln!(
            "PROBE: {k}: chose a place {} times, the light crate's {} (s to choose, mean {:.1}); the light crate moved 0.5 m or more {} times",
            chose.len(),
            w.iter().filter(|w| w.chose_light == Some(true)).count(),
            chose.iter().sum::<f32>() / chose.len().max(1) as f32,
            w.iter().filter(|w| w.light_moved >= 0.5).count(),
        );
    }
}

// ---------------------------------------------------------------- the town as a whole, and its cost

/// The share of zombies smart set to `share`, and the horde already standing dealt again by it
/// (as each would have been drawn).
pub(crate) fn set_share(g: &mut Game, share: f32) {
    g.settings.v.0[settings::K::SmartShare as usize] = share;
    for i in 0..g.zombies.len() {
        let smart = g.smart_draw();
        g.zombies[i].wits = if smart {
            crate::smart::Wits::smart()
        } else {
            crate::smart::Wits::default()
        };
    }
}

/// The middle of the shop floor nearest `from` (D-37's insides), as D-61's town runs have it.
fn shop_near(g: &Game, from: Vec3) -> Vec3 {
    g.city
        .parts
        .iter()
        .filter_map(|p| match p {
            city::Part::Quad { p0, u, v, s, .. } if s == "tile" || s == "shopfloor" => {
                Some(Vec3::from(*p0) + (Vec3::from(*u) + Vec3::from(*v)) * 0.5)
            }
            _ => None,
        })
        .min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))
        .expect("a shop")
}

/// What one run in the town did.
#[derive(Clone, Copy, Debug, Default)]
struct Town {
    bites: u32,
    stuck: u32,
    falls: u32,
    made: u32,
    smart: u32,
    /// Each step's time (ms): mean, the 99th centile, the most; `smart_tick`'s (µs): mean, most.
    step_mean: f64,
    step_p99: f64,
    step_most: f64,
    smart_mean: f64,
    smart_most: f64,
    tiles: u32,
    /// The process's CPU a step, all its threads (ms; one run at a time only).
    cpu_mean: f64,
}

/// The process's CPU time so far, its own and the kernel's for it (ms, in 10 ms ticks).
fn proc_cpu_ms() -> f64 {
    std::fs::read_to_string("/proc/self/stat").map_or(0.0, |s| {
        let f: Vec<&str> = s
            .rsplit(')')
            .next()
            .unwrap_or("")
            .split_whitespace()
            .collect();
        let tick = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        (tick(11) + tick(12)) * 10.0
    })
}

/// A run in the town: seed `seed`, its horde (`horde` to keep), `share` of them smart, you
/// standing `at` ("still": where you start; "shop": in the shop nearest it), `secs` s, the
/// stuck rule live. You are put back where you stood after a bite.
fn town(seed: u32, share: f32, horde: usize, at: &str, secs: f32) -> Town {
    let mut g = Game::new(seed, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    knobs(&mut g);
    g.settings.v.0[settings::K::Horde as usize] = horde as f32;
    g.horde = horde;
    set_share(&mut g, share);
    let start = feet(&g).expect("the player stands");
    let spot = match at {
        "shop" => shop_near(&g, start),
        _ => start,
    };
    put(&mut g, spot);
    let mut o = Town::default();
    let mut seen: HashSet<BodyId> = HashSet::new();
    let mut falls: std::collections::HashMap<BodyId, u32> = std::collections::HashMap::new();
    let mut times = Vec::new();
    crate::smart::cost_taken();
    let said0 = g.watch.said.len();
    let cpu0 = proc_cpu_ms();
    for _ in 0..(secs / DT) as u64 {
        let t0 = Instant::now();
        g.step();
        times.push(t0.elapsed().as_secs_f64() * 1000.0);
        o.bites += g
            .events
            .iter()
            .filter(|e| e["k"] == "bite" || e["k"] == "turning")
            .count() as u32;
        g.events.clear();
        if let Some(p) = feet(&g) {
            if p.distance(spot) > 1.5 && g.players[0].mode == Mode::Walk {
                put(&mut g, spot);
            }
        }
        for z in &g.zombies {
            let pelvis = z.body.parts[h::PELVIS];
            if seen.insert(pelvis) {
                o.made += 1;
                o.smart += z.wits.is_smart() as u32;
            }
            if let Some(b) = z.brain.as_ref() {
                falls.insert(pelvis, b.falls);
            }
        }
    }
    o.cpu_mean = (proc_cpu_ms() - cpu0) / times.len().max(1) as f64;
    o.falls = falls.values().sum();
    o.stuck = g.watch.said[said0.min(g.watch.said.len())..]
        .iter()
        .filter(|v| matches!(v.who, stuck::Who::Zombie(_)))
        .count() as u32;
    let n = times.len().max(1) as f64;
    o.step_mean = times.iter().sum::<f64>() / n;
    o.step_most = times.iter().copied().fold(0.0, f64::max);
    let mut sorted = times.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    o.step_p99 = sorted[((sorted.len() as f64 * 0.99) as usize).min(sorted.len() - 1)];
    let (most, mean) = crate::smart::cost_taken();
    o.smart_mean = mean;
    o.smart_most = most;
    o.tiles = g.nav.tiles_built;
    o
}

/// The town with none, a quarter and all of the horde smart (`cargo test --release smart_town
/// -- --ignored --nocapture`; `TOWN_SEEDS` (1987,7,2026), `TOWN_AT` (still,shop), `TOWN_SHARES`
/// (0,0.25,1), `TOWN_HORDE` (6), `TOWN_SECS` (180)).
#[test]
#[ignore = "slow: cargo test --release smart_town -- --ignored --nocapture"]
fn smart_town() {
    let seeds: Vec<u32> = list("TOWN_SEEDS", "1987,7,2026");
    let ats: Vec<String> = list("TOWN_AT", "still,shop");
    let shares: Vec<f32> = list("TOWN_SHARES", "0,0.25,1");
    let horde: usize = list("TOWN_HORDE", "6")[0];
    let secs: f32 = list("TOWN_SECS", "180")[0];
    let mut jobs = Vec::new();
    for &s in &shares {
        for a in &ats {
            for &seed in &seeds {
                jobs.push((s, a.clone(), seed));
            }
        }
    }
    let out = pool(&jobs, |(s, a, seed)| {
        let r = town(*seed, *s, horde, a, secs);
        eprintln!("TOWNRUN: share {s} at {a} seed {seed}: {r:?}");
        r
    });
    eprintln!(
        "TOWN: share | where | runs | zombies made (smart) | bites | stuck deaths | falls | step ms mean | p99 | most | smart µs a tick mean | most | tiles | process CPU ms a step"
    );
    for &s in &shares {
        for a in ats.iter().map(|a| Some(a.as_str())).chain([None]) {
            let r: Vec<&Town> = jobs
                .iter()
                .zip(&out)
                .filter(|(j, _)| j.0 == s && a.is_none_or(|a| j.1 == a))
                .map(|(_, r)| r)
                .collect();
            let n = r.len().max(1) as f64;
            eprintln!(
                "TOWN: {s} | {} | {} | {} ({}) | {} | {} | {} | {:.2} | {:.2} | {:.1} | {:.0} | {:.0} | {} | {:.2}",
                a.unwrap_or("all"),
                r.len(),
                r.iter().map(|r| r.made).sum::<u32>(),
                r.iter().map(|r| r.smart).sum::<u32>(),
                r.iter().map(|r| r.bites).sum::<u32>(),
                r.iter().map(|r| r.stuck).sum::<u32>(),
                r.iter().map(|r| r.falls).sum::<u32>(),
                r.iter().map(|r| r.step_mean).sum::<f64>() / n,
                r.iter().map(|r| r.step_p99).fold(0.0, f64::max),
                r.iter().map(|r| r.step_most).fold(0.0, f64::max),
                r.iter().map(|r| r.smart_mean).sum::<f64>() / n,
                r.iter().map(|r| r.smart_most).fold(0.0, f64::max),
                r.iter().map(|r| r.tiles).sum::<u32>(),
                r.iter().map(|r| r.cpu_mean).sum::<f64>() / n,
            );
        }
    }
}

/// Places in the town (seed 1987) for a film of a dumb zombie and a smart one from the horde's
/// first place: the player where the straight way from there is shut and a route goes round
/// (`cargo test --release demo_spots -- --ignored --nocapture`).
#[test]
#[ignore = "a look: cargo test --release demo_spots -- --ignored --nocapture"]
fn demo_spots() {
    let mut g = Game::new(1987, &repo_root()).unwrap();
    g.step();
    let (sx, sz) = (g.city.streets[1], g.city.streets[1]);
    let from = Vec3::new(sx - 3.0, 0.0, sz + 55.0);
    let mut found = Vec::new();
    for i in -20..=20 {
        for j in -20..=20 {
            let p = from + Vec3::new(i as f32 * 2.0, 0.0, j as f32 * 2.0);
            let d = (p - from).length();
            if !(14.0..40.0).contains(&d) {
                continue;
            }
            let mut route = None;
            for _ in 0..400 {
                route = crate::smart::plan(
                    &mut g.nav,
                    &g.world,
                    g.tick,
                    from,
                    p,
                    &[],
                    &[],
                    None,
                    12_000,
                    &[],
                );
                if route.is_some() {
                    break;
                }
                g.tick += 1;
            }
            let Some(r) = route else { continue };
            if r.straight || !r.reached {
                continue;
            }
            let mut len = 0.0;
            let mut at = from;
            for q in &r.points {
                len += (*q - at).with_y(0.0).length();
                at = *q;
            }
            let ratio = len / d;
            if (1.2..2.2).contains(&ratio) {
                found.push((ratio, p, d, len, r.points.len()));
            }
        }
    }
    found.sort_by(|a, b| (a.0 - 1.6).abs().total_cmp(&(b.0 - 1.6).abs()));
    for f in found.iter().take(12) {
        eprintln!(
            "SPOT ({:.1}, {:.1}): straight {:.1} m, the route {:.1} m ({:.2}), {} points; from ({:.1}, {:.1})",
            f.1.x, f.1.z, f.2, f.3, f.0, f.4, from.x, from.z
        );
    }
}

// ---------------------------------------------------------------- what the suite checks

/// "Each zombie is born one or the other": a world setting, a quarter to start, drawn from a
/// stream of the seed's own.
#[test]
fn smart_ones_are_the_worlds_share_of_the_horde() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let spec = settings::SPECS
        .iter()
        .find(|s| s.key == "smart_share")
        .expect("the setting");
    assert_eq!(spec.default, 0.25);
    for (share, lo, hi) in [
        (0.0f32, 0usize, 0usize),
        (0.25, 200, 300),
        (1.0, 1000, 1000),
    ] {
        g.settings.v.0[settings::K::SmartShare as usize] = share;
        let n = (0..1000).filter(|_| g.smart_draw()).count();
        eprintln!("SMART SHARE {share}: {n} of 1,000 drawn smart");
        assert!((lo..=hi).contains(&n), "{n} of 1,000 at {share}");
    }
}

/// The map: a wall's cells shut, the cells by it dearer, the street open; a step a zombie gets
/// over open, one it does not walled off by its edge.
#[test]
fn the_map_shuts_walls_and_steps_too_high() {
    let mut g = quiet();
    block(
        &mut g,
        AT + Vec3::new(0.0, 1.5, 4.0),
        Vec3::new(10.0, 1.5, 0.25),
    );
    block(
        &mut g,
        AT + Vec3::new(-20.0, 0.075, 0.0),
        Vec3::new(2.0, 0.075, 2.0),
    );
    block(
        &mut g,
        AT + Vec3::new(20.0, 0.2, 0.0),
        Vec3::new(2.0, 0.2, 2.0),
    );
    g.step();
    let mut at = |p: Vec3| g.nav.cell_now(&g.world, AT + p);
    let wall = at(Vec3::new(0.0, 0.0, 4.0));
    let by = at(Vec3::new(0.0, 0.0, 4.6));
    let off = at(Vec3::new(0.0, 0.0, 8.0));
    let kerb = at(Vec3::new(-20.0, 0.0, 0.0));
    let step = at(Vec3::new(20.0, 0.0, 0.0));
    let step_foot = at(Vec3::new(17.6, 0.0, 0.0));
    eprintln!(
        "MAP: in the wall {wall:?}, beside it {by:?}, 4 m off {off:?}; on a 0.15 m block {kerb:?}, on a 0.4 m one {step:?}, at its foot {step_foot:?}"
    );
    assert_eq!(wall.1, 0, "the wall is open");
    assert!(by.1 > off.1 && off.1 > 0, "beside the wall costs no more");
    assert!((kerb.0 - 0.15).abs() < 0.02 && kerb.1 > 0);
    assert!((step.0 - 0.4).abs() < 0.02 && step_foot.1 > off.1);
}

/// D-61's walled-off zombie (the wall 20 m across, 4 m from you, the zombie 8 m off behind it,
/// 2 m to one side, on 16_15): dumb, it walks into the wall and never reaches you; smart, it
/// goes round and takes hold of you.
#[test]
fn a_smart_zombie_goes_round_the_wall_a_dumb_one_walks_into() {
    let dumb = walled("walk-16_15-kerb", -2.0, false, 60.0);
    let smart = walled("walk-16_15-kerb", -2.0, true, 60.0);
    eprintln!("WALLED dumb: {dumb:?}\nWALLED smart: {smart:?}");
    assert!(dumb.took.is_none(), "the dumb one reached you");
    assert!(
        smart.took.is_some_and(|t| t < 50.0),
        "the smart one did not reach you in 50 s"
    );
    assert!(smart.plans > 0 && smart.looks > 0);
}

/// What a plan costs in the town (seed 1987): from the horde's first place to points about it,
/// the tiles looked at first (µs a plan, cells opened).
#[test]
#[ignore = "a measure: cargo test --release nav_plan_cost -- --ignored --nocapture"]
fn nav_plan_cost() {
    let mut g = Game::new(1987, &repo_root()).unwrap();
    g.step();
    let (sx, sz) = (g.city.streets[1], g.city.streets[1]);
    let from = Vec3::new(sx - 3.0, 0.0, sz + 55.0);
    let mut times = Vec::new();
    let mut opened = Vec::new();
    let mut k = 0u32;
    for i in 0..12 {
        for r in [15.0f32, 30.0, 60.0] {
            let a = i as f32 * std::f32::consts::TAU / 12.0;
            let to = from + Vec3::new(a.sin(), 0.0, a.cos()) * r;
            let mut route = None;
            for _ in 0..2000 {
                route = crate::smart::plan(
                    &mut g.nav,
                    &g.world,
                    g.tick,
                    from,
                    to,
                    &[],
                    &[],
                    None,
                    24_000,
                    &[],
                );
                if route.is_some() {
                    break;
                }
                g.tick += 1;
            }
            if route.is_none() {
                continue;
            }
            let t0 = Instant::now();
            let r2 = crate::smart::plan(
                &mut g.nav,
                &g.world,
                g.tick,
                from,
                to,
                &[],
                &[],
                None,
                24_000,
                &[],
            )
            .unwrap();
            times.push(t0.elapsed().as_secs_f64() * 1e6);
            opened.push(r2.opened);
            k += r2.reached as u32;
        }
    }
    let n = times.len().max(1) as f64;
    eprintln!(
        "PLANCOST: {} plans ({k} reached their goal): {:.0} µs a plan on average, {:.0} at most; cells opened {:.0} on average, {} at most; {} tiles",
        times.len(),
        times.iter().sum::<f64>() / n,
        times.iter().copied().fold(0.0, f64::max),
        opened.iter().sum::<u32>() as f64 / n,
        opened.iter().max().unwrap_or(&0),
        g.nav.tiles_built
    );
}

/// The trip hazard (`trip`): alone, a smart one walks over the bar the map takes for a kerb;
/// behind a dumb one it saw fall there, it goes round through the gap. (The dumb one's fall is
/// staged, `shove`: whether the dumb one trips is chance. It fell at the bar at 9 of the scene's
/// 14 places before D-93's merge and 8 after, not the same ones; this place was one of the 9.)
#[test]
fn a_smart_zombie_that_saw_one_fall_at_the_bar_goes_round_it() {
    let alone = trip("walk-16_15-kerb", -3.0, false, false, 40.0);
    let watched = trip("walk-16_15-kerb", -3.0, true, true, 40.0);
    eprintln!("TRIP alone: {alone:?}\nTRIP watched: {watched:?}");
    assert!(alone.over_bar && !alone.through_gap, "alone it went round");
    assert!(
        watched.dumb_fell_at_bar && watched.learned > 0,
        "it did not see the dumb one fall at the bar"
    );
    assert!(watched.through_gap, "having seen it, it went over the bar");
}
