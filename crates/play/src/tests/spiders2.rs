//! Spiders v2 (D-182), measured: where and how long the town's two spiders stand stuck while
//! they hunt, their walk's speed, and what they do.
//!
//!     cargo test -p play --release spiders2_ -- --ignored --nocapture

use super::*;
use crate::tests::prowl::{places_near, town, tune_of, warm};
use crate::tests::smart::{feet, put};
use std::collections::BTreeMap;

/// Stuck: hunting, told to go (`GO` of its top speed at least), out of reach of its prey and not
/// hiding on purpose, its middle not `MOVED` m from where it was `FOR` s ago. A stuck stretch ends
/// when it has gone `FREED` m from where it began, or stops hunting.
const GO: f32 = 0.2;
const MOVED: f32 = 1.0;
const FOR: f32 = 3.0;
const FREED: f32 = 3.0;
/// What touches a stuck spider: within this of its parts (m).
const TOUCH: f32 = 0.08;
/// Within this of its prey (m, its middle to their feet) it is at them, not stuck: its feet stand
/// over 2 m out and it turns about them to bring its front on (D-38).
const AT_THEM: f32 = 4.5;
/// Turning more than this over the `FOR` s (rad) it is turning, not stuck.
const TURNING: f32 = 0.8;

/// What a body is, for a stuck spider's account: a car, a kerb or step, an alley's wall, a
/// building's wall, a fence or a thin wall, a post or a pole, a prop by its kind, a zombie,
/// the other spider, the ground.
pub(crate) fn kind_of(g: &Game, b: BodyId) -> String {
    if b == g.ground {
        return "ground".into();
    }
    if g.vehs.iter().any(|v| {
        v.built.chassis == b
            || v.seat.as_ref().is_some_and(|s| s.body == b)
            || v.built.panels.iter().any(|p| p.body == b)
    }) {
        return "car".into();
    }
    if g.zombies.iter().any(|z| z.body.parts.contains(&b)) {
        return "zombie".into();
    }
    if g.spiders
        .iter()
        .any(|s| s.spider.torso == b || s.spider.abdomen == b || s.spider.segments.contains(&b))
    {
        return "spider".into();
    }
    if g.posts.iter().any(|p| p.body == b) {
        return "post".into();
    }
    if let Some(f) = g.things.iter().find(|f| f.body == b) {
        return format!("prop {}", f.kind.name());
    }
    if let Some((&j, _)) = g.town.bodies.iter().find(|(_, x)| **x == b) {
        let n = g.city.parts.len() - g.city.track_parts - g.city.last_parts - g.city.raised_parts;
        let alley = (n - g.city.alley_parts..n).contains(&j);
        if alley {
            return "alley wall".into();
        }
        let raised = (n..n + g.city.raised_parts).contains(&j);
        if raised {
            return "raised step".into();
        }
        return match &g.city.parts[j] {
            city::Part::Box { b: bx, s, .. } => {
                let (w, h, d) = (bx[3] - bx[0], bx[4] - bx[1], bx[5] - bx[2]);
                let ground = g.floor_at((bx[0] + bx[3]) / 2.0, (bx[2] + bx[5]) / 2.0, bx[1]);
                if bx[4] - ground.min(bx[1]) < 0.45 || h < 0.45 {
                    format!("kerb or step ({s})")
                } else if w.min(d) < 0.6 && w.max(d) < 0.6 {
                    format!("pole ({s})")
                } else if w.min(d) < 0.35 {
                    format!("fence or thin wall ({s})")
                } else {
                    format!("building or wall ({s})")
                }
            }
            city::Part::Cyl { .. } => "pole (cylinder)".into(),
            _ => "town (other)".into(),
        };
    }
    if g.objs.iter().any(|o| o.alive && o.body == Some(b)) {
        return "loose thing".into();
    }
    if g.world
        .body(b)
        .is_ok_and(|x| x.motion_type() == oxijolt::MotionType::Static)
    {
        return "static (other)".into();
    }
    "moving (other)".into()
}

/// One stuck stretch: its spider, when it began (s), how long it lasted (s), where, what its
/// parts touched (by kind, its body or a leg), and the wits' mode then.
#[derive(Clone, Debug)]
pub(crate) struct Stretch {
    pub(crate) spider: usize,
    pub(crate) from: f32,
    pub(crate) secs: f32,
    pub(crate) at: Vec3,
    pub(crate) touched: Vec<String>,
    pub(crate) mode: String,
    pub(crate) light: f32,
    pub(crate) gap: f32,
}

/// The stuck watcher: each spider's places over the last `FOR` s, its open stretch.
pub(crate) struct Stuck {
    trail: Vec<VecDeque<(u64, Vec3, Vec3)>>,
    open: Vec<Option<Stretch>>,
    pub(crate) done: Vec<Stretch>,
    /// Spider-seconds hunting, told to go, holding where its way ends, and in each mode.
    pub(crate) hunt: f32,
    pub(crate) going: f32,
    /// Pinned: going, out of reach, its middle not `MOVED` m from where it was `FOR` s ago,
    /// whatever its heading did (seconds, every tick so counted); each spider's run of such ticks
    /// now (s), and the longest run (s).
    pub(crate) pinned: f32,
    pinned_run: Vec<f32>,
    pub(crate) pinned_longest: f32,
    pub(crate) hold: f32,
    pub(crate) modes: BTreeMap<String, f32>,
    /// Its speed along the ground while told full speed and not stuck: the sum and the seconds.
    pub(crate) fast: (f32, f32),
    pub(crate) bites: u32,
    bitten: Vec<u32>,
    said: usize,
    pub(crate) deaths: u32,
    righted: Vec<u32>,
    pub(crate) rights: u32,
}

impl Stuck {
    pub(crate) fn new(g: &Game) -> Self {
        let n = g.spiders.len();
        Stuck {
            trail: vec![VecDeque::new(); n],
            open: vec![None; n],
            done: Vec::new(),
            hunt: 0.0,
            going: 0.0,
            pinned: 0.0,
            pinned_run: vec![0.0; n],
            pinned_longest: 0.0,
            hold: 0.0,
            modes: BTreeMap::new(),
            fast: (0.0, 0.0),
            bites: 0,
            bitten: g.spiders.iter().map(|s| s.bitten).collect(),
            said: g.watch.said.len(),
            deaths: 0,
            righted: g.spiders.iter().map(|s| s.righted).collect(),
            rights: 0,
        }
    }

    /// After a step.
    pub(crate) fn tick(&mut self, g: &mut Game) {
        let lights: Vec<f32> = (0..g.spiders.len())
            .map(|i| {
                let p = g.spiders[i].spider.torso_state(&g.world).0;
                if p.is_finite() {
                    g.den.light.at(p)
                } else {
                    0.0
                }
            })
            .collect();
        let g = &*g;
        let now = g.tick;
        let t = now as f32 * DT;
        let prey = g.player_spots();
        for i in 0..g.spiders.len() {
            let s = &g.spiders[i];
            if s.bitten > self.bitten[i] {
                self.bites += s.bitten - self.bitten[i];
                self.bitten[i] = s.bitten;
            }
            if s.righted > self.righted[i] {
                self.rights += s.righted - self.righted[i];
                self.righted[i] = s.righted;
            }
            if s.dead.is_some() {
                self.trail[i].clear();
                self.close(i, t);
                continue;
            }
            let (pos, rot, vel, _) = s.spider.torso_state(&g.world);
            let facing = (rot * Vec3::Z).with_y(0.0).normalize_or_zero();
            let mode = format!("{:?}", s.wits.mode);
            let mode = mode.split('(').next().unwrap_or("").to_string();
            *self.modes.entry(mode.clone()).or_default() += DT;
            let q = &mut self.trail[i];
            q.push_back((now, pos, facing));
            while q.front().is_some_and(|f| f.0 + ((FOR / DT) as u64) < now) {
                q.pop_front();
            }
            let gap = prey
                .iter()
                .map(|p| (*p - pos).with_y(0.0).length())
                .fold(f32::INFINITY, f32::min);
            let going = s.hunting && s.speed >= GO && !s.wits.mode.hiding();
            if s.hunting {
                self.hunt += DT;
            }
            if matches!(s.wits.mode, crate::prowl::Mode::Hold(_)) {
                self.hold += DT;
            }
            let full = q.len() as u64 >= (FOR / DT) as u64;
            let still = full
                && q.front().is_some_and(|f| {
                    (f.1 - pos).with_y(0.0).length() < MOVED && f.2.angle_between(facing) < TURNING
                });
            let in_reach = gap < AT_THEM;
            // (stuck this tick: going, out of reach, its middle still and its heading kept over the
            // last `FOR` s; a stretch is a run of such ticks, its time counted from when it was
            // seen, so never more than the time it was going)
            let stuck_now = going && still && !in_reach;
            if going {
                self.going += DT;
            }
            let moved_little = full
                && q.front()
                    .is_some_and(|f| (f.1 - pos).with_y(0.0).length() < MOVED);
            if going && moved_little && !in_reach {
                self.pinned += DT;
                self.pinned_run[i] += DT;
                self.pinned_longest = self.pinned_longest.max(self.pinned_run[i]);
            } else if !going || !moved_little {
                self.pinned_run[i] = 0.0;
            }
            match (&mut self.open[i], stuck_now) {
                (Some(_), true) => {}
                (Some(_), false) => self.close(i, t),
                (None, true) => {
                    let touched: Vec<String> = {
                        // (what blocks: anything its body touches, and the faces its legs press
                        // on, not what they stand on)
                        let mut v: Vec<String> = g
                            .spider_contacts(i, TOUCH)
                            .into_iter()
                            .filter_map(|c| {
                                let body = c.part == s.spider.torso || c.part == s.spider.abdomen;
                                (body || c.normal.y.abs() < 0.7).then(|| {
                                    format!(
                                        "{} by {}",
                                        kind_of(g, c.other),
                                        if body { "body" } else { "leg" }
                                    )
                                })
                            })
                            .collect();
                        v.sort();
                        v.dedup();
                        v
                    };
                    self.open[i] = Some(Stretch {
                        spider: i,
                        from: t,
                        secs: 0.0,
                        at: pos,
                        touched,
                        mode,
                        light: lights[i],
                        gap,
                    });
                }
                (None, false) => {
                    if going && s.speed >= 0.95 && matches!(s.wits.mode, crate::prowl::Mode::Hunt) {
                        self.fast.0 += vel.with_y(0.0).length() * DT;
                        self.fast.1 += DT;
                    }
                }
            }
        }
        for v in g.watch.said.iter().skip(self.said) {
            if matches!(v.who, stuck::Who::Spider(_)) {
                self.deaths += 1;
            }
        }
        self.said = g.watch.said.len();
    }

    fn close(&mut self, i: usize, t: f32) {
        if let Some(mut st) = self.open[i].take() {
            st.secs = t - st.from;
            self.done.push(st);
        }
    }

    /// The run's end: open stretches closed.
    pub(crate) fn end(&mut self, g: &Game) {
        let t = g.tick as f32 * DT;
        for i in 0..self.open.len() {
            self.close(i, t);
        }
    }

    /// Its account: stretches by what they touched, the longest, the share of the hunt.
    pub(crate) fn report(&self, label: &str, secs: f32) {
        let all: f32 = self.done.iter().map(|s| s.secs).sum();
        eprintln!(
            "STUCK {label}: {secs:.0} s, two spiders: hunting {:.0} spider-s, going {:.0}; stuck {} \
             times, {:.0} spider-s after {FOR} s still ({:.1}% of the going), the longest {:.1} s; \
             holding where the way ends {:.0} spider-s; bites {}, stuck deaths {}, stood up again {}; \
             told full speed in a hunt: {:.2} m/s over {:.0} s; PINNED {:.0} spider-s ({:.1}% of \
             the going), the longest {:.1} s",
            self.hunt,
            self.going,
            self.done.len(),
            all,
            100.0 * all / self.going.max(1e-6),
            self.done.iter().map(|s| s.secs).fold(0.0, f32::max),
            self.hold,
            self.bites,
            self.deaths,
            self.rights,
            self.fast.0 / self.fast.1.max(1e-6),
            self.fast.1,
            self.pinned,
            100.0 * self.pinned / self.going.max(1e-6),
            self.pinned_longest
        );
        let mut by: BTreeMap<String, (u32, f32)> = BTreeMap::new();
        for s in &self.done {
            let key = if s.touched.is_empty() {
                "nothing touching".to_string()
            } else {
                s.touched.join(", ")
            };
            let e = by.entry(key).or_default();
            e.0 += 1;
            e.1 += s.secs;
        }
        let mut rows: Vec<_> = by.into_iter().collect();
        rows.sort_by(|a, b| b.1.1.total_cmp(&a.1.1));
        for (k, (n, s)) in rows {
            eprintln!("STUCK {label} by: {k}: {n} times, {s:.1} s");
        }
        let modes: Vec<String> = self
            .modes
            .iter()
            .map(|(k, v)| format!("{k} {v:.0} s"))
            .collect();
        eprintln!("STUCK {label} modes: {}", modes.join(", "));
        let mut long = self.done.clone();
        long.sort_by(|a, b| b.secs.total_cmp(&a.secs));
        for s in long.iter().take(12) {
            eprintln!(
                "STUCK {label} stretch: spider {} at {:.0} s for {:.1} s at ({:.1}, {:.1}) lit {:.2}, \
                 {:.1} m from its prey, {}: {}",
                s.spider,
                s.from,
                s.secs,
                s.at.x,
                s.at.z,
                s.light,
                s.gap,
                s.mode,
                if s.touched.is_empty() {
                    "nothing touching".to_string()
                } else {
                    s.touched.join(", ")
                }
            );
        }
    }
}

/// The player's tour: places round each spider's alley (15 to 45 m from it, as `places_near`
/// finds them: open, outdoors), the start, in a fixed order mixing the two alleys.
pub(crate) fn tour(g: &mut Game) -> Vec<Vec3> {
    let lairs: Vec<Vec3> = g.spiders.iter().map(|s| s.wits.lair).collect();
    let mut per: Vec<Vec<Vec3>> = Vec::new();
    for &l in &lairs {
        let mut p = places_near(g, l, &[18.0, 30.0, 42.0]);
        // (spread: every third first)
        let mut spread: Vec<Vec3> = Vec::new();
        for k in 0..3 {
            spread.extend(p.iter().skip(k).step_by(3).copied());
        }
        p = spread;
        per.push(p);
    }
    let mut out = Vec::new();
    let most = per.iter().map(Vec::len).max().unwrap_or(0);
    for k in 0..most {
        for p in &per {
            if let Some(q) = p.get(k) {
                out.push(*q);
            }
        }
    }
    out
}

/// A long run in the town (seed `seed`, the horde away unless `horde`), its two spiders made as
/// the game makes them, the player walking a tour (to each place, at a walk, then standing there
/// `stand` s; put back where they were after a bite once they start again): the stuck watcher.
pub(crate) fn town_run(seed: u32, tune: &str, horde: bool, secs: f32, stand: f32) -> Stuck {
    let mut g = town(seed, tune_of(tune), horde);
    g.make_n_spiders(2);
    for i in 0..g.spiders.len() {
        let l = g.spiders[i].wits.lair;
        warm(&mut g, l, 72.0);
    }
    let places = tour(&mut g);
    assert!(!places.is_empty(), "nowhere to stand");
    let mut w = Stuck::new(&g);
    let ticks = (secs / DT) as u64;
    let (mut k, mut standing, mut last) = (0usize, 0u64, feet(&g).unwrap_or(places[0]));
    let walk_most = (60.0 / DT) as u64;
    let mut walking = 0u64;
    for _ in 0..ticks {
        let goal = places[k % places.len()];
        match feet(&g) {
            Some(f) if g.players[0].mode == Mode::Walk => {
                // (dead and started again elsewhere: back where they were)
                if f.with_y(0.0).distance(last.with_y(0.0)) > 3.0 {
                    put(&mut g, last);
                }
                let d = (goal - f).with_y(0.0);
                if d.length() > 1.0 && walking < walk_most {
                    let p = &mut g.players[0];
                    p.input.yaw = (-d.x).atan2(-d.z);
                    p.input.f = 1.0;
                    walking += 1;
                } else {
                    g.players[0].input.f = 0.0;
                    standing += 1;
                    if standing >= (stand / DT) as u64 {
                        standing = 0;
                        walking = 0;
                        k += 1;
                        // (a place it could not walk to: set down there)
                        if d.length() > 1.0 {
                            put(&mut g, goal);
                        }
                    }
                }
                last = feet(&g).unwrap_or(f);
            }
            _ => g.players[0].input.f = 0.0,
        }
        g.step();
        g.events.clear();
        w.tick(&mut g);
    }
    w.end(&g);
    w
}

/// Today's spiders in the town over a long run (`S2_SECS`, 1200 s; `S2_SEED`, 1987; `S2_TUNE`,
/// as the prowl tests read it; `S2_HORDE` set: the horde too; `S2_STAND` s at each place, 20).
#[test]
#[ignore]
fn spiders2_stuck_town() {
    let secs: f32 = std::env::var("S2_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1200.0);
    let stand: f32 = std::env::var("S2_STAND")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(20.0);
    let seeds: Vec<u32> = std::env::var("S2_SEED")
        .unwrap_or("1987".into())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    let tune = std::env::var("S2_TUNE").unwrap_or("after".into());
    let horde = std::env::var("S2_HORDE").is_ok();
    for seed in seeds {
        let w = town_run(seed, &tune, horde, secs, stand);
        w.report(&format!("seed {seed} {tune}"), secs);
    }
}

/// The town's spider's walk on the far floor: told straight ahead at each speed, its speed over
/// the last 6 of 10 s (m/s), its body's height and tilt.
#[test]
#[ignore]
fn spiders2_walk_speed() {
    for speed in [0.25f32, 0.5, 0.75, 1.0] {
        let mut g = crate::tests::smart::quiet();
        g.spawn_spider(crate::spider::tests::AT, 0.0)
            .expect("a spider");
        g.spiders[0].told = Some((Vec3::Z, 0.0));
        for _ in 0..60 {
            g.step();
        }
        g.spiders[0].told = Some((Vec3::Z, speed));
        let mut at4 = Vec3::ZERO;
        let (mut hi, mut tilt) = (0.0f32, 0.0f32);
        for t in 0..600 {
            g.step();
            let (p, r, _, _) = g.spiders[0].spider.torso_state(&g.world);
            if t == 240 {
                at4 = p;
            }
            if t >= 240 {
                hi += p.y / 360.0;
                tilt = tilt.max((r * Vec3::Y).angle_between(Vec3::Y).to_degrees());
            }
        }
        let p = g.spiders[0].spider.torso_state(&g.world).0;
        eprintln!(
            "WALK asked {:.2} m/s: {:.2} m/s, body {:.2} m up, tilted {:.1} degrees at most",
            speed * lab::spider::TOP_SPEED,
            (p - at4).with_y(0.0).length() / 6.0,
            hi,
            tilt
        );
    }
}

/// Two walls 3 m tall and 8 m long either side of a gap `w` m wide on the far floor (its middle
/// at `AT` + 10 m ahead), and the town's spider at `AT` facing it, told through at `speed`, toward
/// the middle of the far side (its legs held pulled in `tuck`, or as it decides with squeezing
/// `squeeze`): the seconds
/// until its middle is 3 m past the walls' far end (none in `secs`), how far its middle strayed
/// across, and the most it pulled its legs in.
pub(crate) fn through_gap(
    w: f32,
    tuck: Option<f32>,
    squeeze: bool,
    speed: f32,
    secs: f32,
) -> (Option<f32>, f32, f32) {
    let mut g = crate::tests::smart::quiet();
    g.den.tune.squeeze = squeeze;
    let at = crate::spider::tests::AT;
    let (len, high, thick) = (8.0f32, 3.0f32, 0.4f32);
    for side in [1.0f32, -1.0] {
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(thick / 2.0, high / 2.0, len / 2.0)).unwrap(),
                &BodySettings::new_static()
                    .position(v3(at
                        + Vec3::new(
                            side * (w / 2.0 + thick / 2.0),
                            high / 2.0,
                            10.0 + len / 2.0,
                        )))
                    .friction(0.8),
            )
            .unwrap();
    }
    g.spawn_spider(at, 0.0).expect("a spider");
    g.spiders[0].told = Some((Vec3::Z, 0.0));
    g.spiders[0].tuck_held = tuck;
    for _ in 0..60 {
        g.step();
    }
    g.spiders[0].told = Some((Vec3::Z, speed));
    let (mut across, mut most) = (0.0f32, 0.0f32);
    // (steered as its route would: at the middle of the far side, past the walls)
    let aim = at + Vec3::Z * (10.0 + len + 6.0);
    for t in 0..(secs / DT) as u64 {
        let p = g.spiders[0].spider.torso_state(&g.world).0;
        g.spiders[0].told = Some(((aim - p).with_y(0.0).normalize_or(Vec3::Z), speed));
        g.step();
        g.events.clear();
        let p = g.spiders[0].spider.torso_state(&g.world).0;
        across = across.max((p.x - at.x).abs());
        most = most.max(g.spiders[0].tuck());
        if p.z - at.z > 10.0 + len + 3.0 {
            return (Some(t as f32 * DT), across, most);
        }
    }
    (None, across, most)
}

/// How narrow a gap the town's spider walks through: walls `S2_GAPS` m apart (5 to 2.5), its legs
/// as they were, pulled in as it decides (squeezing), and held all the way in.
#[test]
#[ignore]
fn spiders2_gaps() {
    let gaps: Vec<f32> = std::env::var("S2_GAPS")
        .unwrap_or("5,4.5,4,3.5,3.25,3,2.75,2.5".into())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    let speed: f32 = std::env::var("S2_SPEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.5);
    for &w in &gaps {
        let jobs: Vec<Box<dyn FnOnce() -> (Option<f32>, f32, f32) + Send>> = vec![
            Box::new(move || through_gap(w, None, false, speed, 40.0)),
            Box::new(move || through_gap(w, None, true, speed, 40.0)),
            Box::new(move || through_gap(w, Some(1.0), true, speed, 40.0)),
        ];
        let r = crate::tests::prowl::three_at_a_time(jobs);
        let said = |x: &(Option<f32>, f32, f32)| {
            format!(
                "{} (strayed {:.2} m, tucked {:.2})",
                x.0.map_or("not through in 40 s".into(), |t| format!(
                    "through in {t:.1} s"
                )),
                x.1,
                x.2
            )
        };
        eprintln!(
            "GAP {w:.2} m at {speed}: legs out {}; squeezing {}; all the way in {}",
            said(&r[0]),
            said(&r[1]),
            said(&r[2])
        );
    }
}

/// A wall `high` m tall, 14 m across and a metre thick on the far floor, its face `ahead` m before
/// the town's spider standing at `AT` facing it; the spider sticking its feet (held) and told
/// toward the wall and up it at `speed`, `secs`: each second its middle's height, how far from the
/// wall's face, its back's way up, the feet stuck. The game for more.
pub(crate) fn climb_wall(
    high: f32,
    ahead: f32,
    speed: f32,
    secs: f32,
    say: bool,
) -> (Game, Vec<(f32, f32, Vec3, u32)>) {
    let mut g = crate::tests::smart::quiet();
    let at = crate::spider::tests::AT;
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(7.0, high / 2.0, 0.5)).unwrap(),
            &BodySettings::new_static()
                .position(v3(at + Vec3::new(0.0, high / 2.0, ahead + 0.5)))
                .friction(0.9),
        )
        .unwrap();
    g.spawn_spider(at, 0.0).expect("a spider");
    g.spiders[0].told = Some((Vec3::Z, 0.0));
    for _ in 0..60 {
        g.step();
    }
    g.spiders[0].climb.held = Some(true);
    g.spiders[0].told = Some((Vec3::new(0.0, 1.0, 1.0).normalize(), speed));
    let mut out = Vec::new();
    for t in 0..(secs / DT) as u64 {
        g.step();
        g.events.clear();
        if t % 60 == 59 {
            let (p, r, _, _) = g.spiders[0].spider.torso_state(&g.world);
            let row = (
                p.y - at.y,
                at.z + ahead - p.z,
                r * Vec3::Y,
                g.spiders[0].climb.stuck,
            );
            if say {
                eprintln!(
                    "CLIMB {:.0} s: middle {:.2} m up, {:.2} m from the face, its back's up ({:.2}, {:.2}, {:.2}), {} feet stuck, leaning to ({:.2}, {:.2}, {:.2}), bent {:.1}",
                    (t + 1) as f32 * DT,
                    row.0,
                    row.1,
                    row.2.x,
                    row.2.y,
                    row.2.z,
                    row.3,
                    g.spiders[0].climb.want.x,
                    g.spiders[0].climb.want.y,
                    g.spiders[0].climb.want.z,
                    g.spiders[0].spider.bend(&g.world)
                );
            }
            out.push(row);
        }
    }
    (g, out)
}

/// Climbing a wall (D-182): `S2_HIGH` m tall (6), its face `S2_AHEAD` m ahead (3), told at
/// `S2_SPEED` (0.5) for `S2_SECS` (20).
#[test]
#[ignore]
fn spiders2_climb_wall() {
    let num = |k: &str, d: f32| {
        std::env::var(k)
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(d)
    };
    climb_wall(
        num("S2_HIGH", 6.0),
        num("S2_AHEAD", 3.0),
        num("S2_SPEED", 0.5),
        num("S2_SECS", 20.0),
        true,
    );
}

/// On a wall or under a ceiling (D-182): a slab on the far floor, the town's spider set on it as
/// if it had climbed there (its back to the slab's face's way out, `up`, its front `ahead`), its
/// feet stuck and told along `ahead` at `speed`, `secs`: each second where its middle is, its gap
/// to the face, the feet stuck. `under` (a ceiling) lets go at `drop` s, over a sedan parked under
/// it when `car`: what the car took.
pub(crate) fn on_a_face(
    ceiling: bool,
    speed: f32,
    secs: f32,
    drop: Option<f32>,
    car: bool,
) -> (Game, Vec<(f32, Vec3, f32, u32)>) {
    let mut g = crate::tests::smart::quiet();
    let at = crate::spider::tests::AT;
    let (face, up, ahead, centre) = if ceiling {
        // (a deck 6 m up, 20 m long and 10 across, on two walls at its ends)
        let under = 5.2;
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(5.0, 0.4, 10.0)).unwrap(),
                &BodySettings::new_static()
                    .position(v3(at + Vec3::new(0.0, under + 0.4, 6.0)))
                    .friction(0.9),
            )
            .unwrap();
        for end in [-1.0f32, 1.0] {
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(5.0, under / 2.0, 0.4)).unwrap(),
                    &BodySettings::new_static()
                        .position(v3(at + Vec3::new(0.0, under / 2.0, 6.0 + end * 10.4)))
                        .friction(0.9),
                )
                .unwrap();
        }
        (
            under,
            -Vec3::Y,
            Vec3::Z,
            at + Vec3::new(0.0, under - 0.69, 0.0),
        )
    } else {
        // (a wall 12 m tall, 14 across, its face to -z at z = AT + 3)
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(7.0, 6.0, 0.5)).unwrap(),
                &BodySettings::new_static()
                    .position(v3(at + Vec3::new(0.0, 6.0, 3.5)))
                    .friction(0.9),
            )
            .unwrap();
        (3.0, -Vec3::Z, Vec3::Y, at + Vec3::new(0.0, 2.5, 3.0 - 0.69))
    };
    let mut parked = None;
    if car {
        parked = Some(crate::tests::prowl::park(
            &mut g,
            at + Vec3::new(0.0, 0.0, 6.0),
            0.0,
        ));
    }
    g.spawn_spider(at + Vec3::new(8.0, 0.0, -8.0), 0.0)
        .expect("a spider");
    g.spiders[0].told = Some((ahead, 0.0));
    g.spiders[0].climb.held = Some(true);
    // (its back to the face's way out, its front along `ahead`)
    let rot = Quat::from_mat3(&glam::Mat3::from_cols(up.cross(ahead), up, ahead));
    g.pose_spider(0, centre, rot);
    for k in 0..30 {
        g.step();
        if std::env::var("S2_DEBUG").is_ok() && k % 3 == 0 {
            let p = g.spiders[0].spider.torso_state(&g.world).0;
            let feet = g.spiders[0].spider.feet(&g.world);
            eprintln!(
                "FACE settle {k}: middle y {:.3}, {} stuck, feet y {:?}",
                p.y - at.y,
                g.spiders[0].climb.stuck,
                feet.iter()
                    .map(|f| ((f.y - at.y) * 100.0).round() / 100.0)
                    .collect::<Vec<_>>()
            );
        }
    }
    g.spiders[0].told = Some((ahead, speed));
    let mut out = Vec::new();
    let car_was = parked.map(|slot| car_state(&g, slot));
    for t in 0..(secs / DT) as u64 {
        if drop.is_some_and(|d| t == (d / DT) as u64) {
            g.spiders[0].climb.held = Some(false);
            g.spiders[0].told = Some((ahead, 0.0));
        }
        g.step();
        g.events.clear();
        if std::env::var("S2_DEBUG").is_ok() && t < 90 && t % 3 == 0 {
            let p = g.spiders[0].spider.torso_state(&g.world).0;
            let s = &g.spiders[0];
            let planted: Vec<u8> = (0..8).map(|l| u8::from(s.gait_planted(l))).collect();
            eprintln!(
                "FACE walk {t}: middle y {:.3}, {} stuck, planted {planted:?}, amp {:.2}",
                p.y - at.y,
                s.climb.stuck,
                s.gait_amp()
            );
        }
        if t % 60 == 59 {
            let p = g.spiders[0].spider.torso_state(&g.world).0;
            let gap = if ceiling {
                face - p.y
            } else {
                at.z + face - p.z
            };
            out.push(((t + 1) as f32 * DT, p - at, gap, g.spiders[0].climb.stuck));
        }
    }
    if let (Some(slot), Some(was)) = (parked, car_was) {
        let now = car_state(&g, slot);
        eprintln!("FACE the car under it: before {was}; after {now}");
    }
    (g, out)
}

/// On a wall and under a ceiling (D-182): walking up a wall set on it, walking upside down under a
/// deck set under it, and letting go over a parked sedan.
#[test]
#[ignore]
fn spiders2_faces() {
    for (name, ceiling, drop, car) in [
        ("wall", false, None, false),
        ("ceiling", true, None, false),
        ("ceiling, let go over a sedan", true, Some(6.0), true),
    ] {
        let (_, rows) = on_a_face(ceiling, 0.5, 10.0, drop, car);
        for (t, p, gap, n) in rows {
            eprintln!(
                "FACE {name} {t:.0} s: middle at ({:.2}, {:.2}, {:.2}) from the start, {gap:.2} m off the face, {n} feet stuck",
                p.x, p.y, p.z
            );
        }
    }
}

/// What car `slot` is like now: its engine, its panels still on of all, its windows broken, how
/// far it is rolled and pitched (degrees), where.
pub(crate) fn car_state(g: &Game, slot: usize) -> String {
    let v = &g.vehs[slot];
    let on = v.built.panels.iter().filter(|p| p.weld.is_some()).count();
    let broken = g.panes(slot).iter().filter(|p| !p.whole).count();
    let (p, r) = pose(&g.world, v.built.chassis).unwrap_or((Vec3::ZERO, Quat::IDENTITY));
    let up = r * Vec3::Y;
    let fwd = r * Vec3::Z;
    format!(
        "engine {:.0}%, panels on {on} of {}, windows broken {broken}, rolled {:.0} degrees, pitched {:.0}, at ({:.1}, {:.2}, {:.1})",
        v.engine * 100.0,
        v.built.panels.len(),
        (r * Vec3::X)
            .y
            .asin()
            .to_degrees()
            .abs()
            .max(if up.y < 0.0 { 180.0 } else { 0.0 }),
        fwd.y.asin().to_degrees(),
        p.x,
        p.y,
        p.z
    )
}

/// Why spider3's scramble walks to 0.4 m of the player in `spider_hunt` and never bites (the
/// coordinator's note, 2026-11-15): the same scene, each second the player's feet, the
/// spider's middle and facing, the nearest of the player's points to its cephalothorax and the
/// bite's two tests.
#[test]
#[ignore]
fn spiders2_spider3_bite_trace() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.to_the_street(0);
    if std::env::var("S2_CLEAR").is_ok() {
        crate::tests::smart::clear(&mut g);
    }
    let feet0 = feet(&g).expect("the player stands");
    let clear = |g: &Game, to: Vec3| {
        (0..=40).all(|i| {
            let p = feet0 + (to - feet0) * (i as f32 / 40.0);
            [-3.0f32, 0.0, 3.0].iter().all(|&dx| {
                let side = (to - feet0).cross(Vec3::Y).normalize() * dx;
                g.floor_at(p.x + side.x, p.z + side.z, 3.0) < 0.005
            }) && g.objs.iter().all(|o| {
                !o.alive
                    || o.body
                        .and_then(|b| pose(&g.world, b))
                        .is_none_or(|(q, _)| (q - p).with_y(0.0).length() > 4.0)
            })
        })
    };
    let at = (0..32)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / 32.0;
            feet0.with_y(0.0) + Vec3::new(a.sin(), 0.0, a.cos()) * 20.0
        })
        .find(|to| clear(&g, *to))
        .expect("a clear way to the player");
    let to = feet0 - at;
    for _ in 0..300 {
        g.step();
    }
    let w = crate::spider::Walker::named(
        &std::env::var("S2_WALKER").unwrap_or("policies/spider/walk.gmpl".into()),
    )
    .expect("a walker");
    g.spawn_spider_walked(at, to.x.atan2(to.z), w)
        .expect("a spider");
    let half = lab::spider::CEPH_HALF;
    for t in 1..=60 * 40 {
        g.step();
        if t % 30 == 0 {
            let (p, r, _, _) = g.spiders[0].spider.torso_state(&g.world);
            let f = feet(&g);
            let (near, front) = match f {
                Some(f) => {
                    let inv = r.inverse();
                    (0..6)
                        .map(|n| f.with_y(f.y + 0.3 + (HEIGHT - 0.4) * n as f32 / 5.0))
                        .map(|q| {
                            let local = inv * (q - p);
                            let c = local.clamp(-half, half);
                            (local.distance(c), c.z >= half.z - 1e-3)
                        })
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                        .unwrap_or((f32::INFINITY, false))
                }
                None => (f32::INFINITY, false),
            };
            let zs: Vec<String> = g
                .zombies
                .iter()
                .filter_map(|z| {
                    let q = State::read(&g.world, &z.body).pos[h::PELVIS];
                    let d = f.map_or(f32::INFINITY, |f| (q - f).with_y(0.0).length());
                    (d < 6.0).then(|| format!("{d:.1}"))
                })
                .collect();
            let fw = r * Vec3::Z;
            eprintln!(
                "TRACE3 {:.1} s: player {:?} (mode {:?}, {:.2} m from where they stood), spider at ({:.2}, {:.2}, {:.2}) facing ({:.2}, {:.2}) up {:.2}; nearest point to its head {:.2} m (front face {}), needs < {:.2} touching or < {:.2} at the front; bitten {}; zombies within 6 m {:?}",
                t as f32 / 60.0,
                f.map(|f| (f.x, f.y, f.z)),
                if g.players[0].mode == Mode::Walk {
                    "walk"
                } else {
                    "other"
                },
                f.map_or(f32::NAN, |f| (f - feet0).with_y(0.0).length()),
                p.x,
                p.y,
                p.z,
                fw.x,
                fw.z,
                (r * Vec3::Y).y,
                near,
                front,
                RADIUS + 0.05,
                RADIUS + 0.6,
                g.spiders[0].bitten,
                zs
            );
        }
        if g.spiders[0].bitten > 0 {
            eprintln!("TRACE3 bitten at {:.2} s", t as f32 / 60.0);
            break;
        }
    }
}

/// Berserk at a car with someone in it (D-182): on the far floor a sedan comes past the town's
/// spider 12 m off at `kmh` (someone at its wheel when `peopled`, else empty and rolling), brakes
/// 4 s on and stays, its hand brake on from 7 s (its driver sitting in it); `secs`. Each second: whether it is berserk, its gap
/// to the car's hull, its feet stuck, the car, the driver; at the end the blows it struck.
pub(crate) fn berserk_run(
    model: &'static str,
    peopled: bool,
    kmh: f32,
    secs: f32,
    say: bool,
) -> (Game, usize, Vec<String>) {
    let mut g = crate::spider::tests::far_game();
    let at = crate::spider::tests::AT;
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
            at + Vec3::new(-12.0, 0.6, -30.0),
            0.0,
            false,
            None,
        )
        .unwrap()
    };
    g.spawn_spider(at, -std::f32::consts::FRAC_PI_2)
        .expect("a spider");
    for _ in 0..30 {
        g.step();
    }
    if peopled {
        g.enter_running(0, slot).expect("in the sedan");
    }
    crate::tests::crash::launch(&mut g, slot, Vec3::Z * kmh / 3.6);
    let mut out = Vec::new();
    let mut killed = None;
    for t in 0..(secs / DT) as u64 {
        // (driving on, then braking at 8 s and sitting there)
        if peopled {
            g.players[0].input.f = if t < (4.0 / DT) as u64 {
                0.35
            } else if t < (7.0 / DT) as u64 {
                -1.0
            } else {
                0.0
            };
            // (and then the hand brake held, as anyone sitting there would)
            g.players[0].input.hb = t >= (7.0 / DT) as u64;
        }
        g.step();
        g.events.clear();
        if killed.is_none() && peopled && matches!(g.players[0].mode, Mode::Dead { .. }) {
            killed = Some((t + 1) as f32 * DT);
        }
        if t % 60 == 59 {
            let s = &g.spiders[0];
            let p = s.spider.torso_state(&g.world).0;
            let speed = g
                .world
                .body(g.vehs[slot].built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length() * 3.6);
            let line = format!(
                "{:.0} s: berserk {}, {:.1} m off the car's hull, {} feet stuck, striking {}; the car at {speed:.0} km/h: {}; the driver {}",
                (t + 1) as f32 * DT,
                s.rage.car.is_some(),
                g.off_car(slot, p),
                s.climb.stuck,
                s.rage.strike.is_some(),
                car_state(&g, slot),
                match killed {
                    Some(k) => format!("killed at {k:.1} s"),
                    None if peopled => "alive".into(),
                    None => "none".into(),
                }
            );
            if say {
                eprintln!(
                    "BERSERK {model} {}: {line}",
                    if peopled { "driven" } else { "empty" }
                );
            }
            out.push(line);
        }
    }
    (g, slot, out)
}

/// Berserk at cars (D-182): a sedan with its driver past the spider at `S2_KMH` (20), and the same
/// sedan empty, rolling.
#[test]
#[ignore]
fn spiders2_berserk() {
    let kmh: f32 = std::env::var("S2_KMH")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(20.0);
    let secs: f32 = std::env::var("S2_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(40.0);
    let models: Vec<&'static str> = std::env::var("S2_MODELS")
        .unwrap_or("sedan".into())
        .split(',')
        .map(|m| &*Box::leak(m.trim().to_string().into_boxed_str()))
        .collect();
    for m in models {
        berserk_run(m, true, kmh, secs, true);
    }
    berserk_run("sedan", false, kmh, secs, true);
}

/// Under the highway's bridge deck in the town (D-182): the spider set upside down under it over
/// the street at x 41, told along `S2_WAY` (z), each half second where it is and each stuck foot's
/// face (what it is, its normal).
#[test]
#[ignore]
fn spiders2_under_the_deck() {
    let mut g = town(1987, tune_of("after"), false);
    let x: f32 = std::env::var("S2_X")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(41.0);
    let h0 = g.city.half + city::HW_VERGE;
    let mut hits = Vec::new();
    for k in 0..120 {
        let z = h0 - 10.0 + k as f32 * 0.5;
        let ray = oxijolt::RayCast::new(RVec3::new(x, 0.5, z), oxijolt::Vec3::new(0.0, 12.0, 0.0));
        if let Ok(Some(h)) = g.world.cast_ray(&ray, &QueryFilter::new()) {
            let y = 0.5 + h.distance;
            if (5.8..6.6).contains(&y) {
                hits.push((z, y, h.body));
            }
        }
    }
    let (z0, y, _) = hits[hits.len() / 2];
    eprintln!(
        "DECK {} places from z {:.1} to {:.1}, underside {y:.2}",
        hits.len(),
        hits[0].0,
        hits[hits.len() - 1].0
    );
    let way = if std::env::var("S2_WAY").is_ok_and(|v| v == "x") {
        Vec3::X
    } else {
        Vec3::Z
    };
    g.spawn_spider(Vec3::new(x + 10.0, 0.0, z0 - 20.0), 0.0)
        .expect("a spider");
    g.spiders[0].told = Some((way, 0.0));
    g.spiders[0].climb.held = Some(true);
    let rot = Quat::from_mat3(&glam::Mat3::from_cols((-Vec3::Y).cross(way), -Vec3::Y, way));
    g.pose_spider(0, Vec3::new(x, y - 0.69, z0 - 6.0), rot);
    for t in 0..(8.0 / DT) as u64 {
        if t == 30 {
            g.spiders[0].told = Some((way, 0.5));
        }
        g.step();
        g.events.clear();
        if t % 15 == 0 {
            let p = g.spiders[0].spider.torso_state(&g.world).0;
            let feet: Vec<String> = g.spiders[0]
                .climb
                .feet
                .iter()
                .enumerate()
                .filter_map(|(l, f)| {
                    f.map(|(_, n, b)| {
                        format!(
                            "{l}: {} ({:.2}, {:.2}, {:.2})",
                            kind_of(&g, b),
                            n.x,
                            n.y,
                            n.z
                        )
                    })
                })
                .collect();
            eprintln!(
                "DECK {:.2} s: at ({:.2}, {:.2}, {:.2}); {}",
                t as f32 * DT,
                p.x,
                p.y,
                p.z,
                feet.join("; ")
            );
        }
    }
}

// ---------------------------------------------------------------- what D-182 holds to

/// D-182: walls 3 m apart, its legs held out it does not get through in 40 s; squeezing (its legs
/// pulled in as they press on the walls) it does.
#[test]
fn a_spider_squeezes_through_where_its_legs_out_cannot() {
    let out = through_gap(3.0, None, false, 0.5, 40.0);
    let squeezed = through_gap(3.0, None, true, 0.5, 40.0);
    eprintln!("SQUEEZE: legs out {out:?}; squeezing {squeezed:?}");
    assert!(
        out.0.is_none(),
        "it went through with its legs out: {out:?}"
    );
    assert!(
        squeezed.0.is_some() && squeezed.2 > 0.9,
        "it did not squeeze through: {squeezed:?}"
    );
}

/// D-182: its feet stuck, it climbs a wall it is set on and walks upside down under a ceiling.
#[test]
fn sticky_feet_hold_it_on_a_wall_and_under_a_ceiling() {
    let (_, wall) = on_a_face(false, 0.5, 9.0, None, false);
    let (_, ceiling) = on_a_face(true, 0.5, 6.0, None, false);
    eprintln!("FACES: wall {wall:?}; ceiling {ceiling:?}");
    let (first, last) = (wall[0], wall[wall.len() - 1]);
    // (it holds on and makes way up, slowly: 0.37 to 1.13 m in 8 s over the builds measured,
    // D-182)
    assert!(last.1.y > first.1.y + 0.3, "it did not climb: {wall:?}");
    assert!(
        wall.iter().all(|r| r.2 < 1.2 && r.3 > 0),
        "it came off the wall: {wall:?}"
    );
    let last = ceiling[ceiling.len() - 1];
    assert!(
        last.2 < 1.2 && last.3 > 0,
        "it fell from the ceiling: {ceiling:?}"
    );
    assert!(
        last.1.z > ceiling[0].1.z + 3.0,
        "it did not walk along it: {ceiling:?}"
    );
}

/// D-182: a sedan with someone at its wheel driven past sends it berserk; the same sedan empty and
/// rolling does not.
#[test]
fn a_car_with_someone_in_it_sends_a_spider_berserk_an_empty_one_does_not() {
    let (g, _, rows) = berserk_run("sedan", true, 20.0, 4.0, false);
    assert!(g.spiders[0].rage.car.is_some(), "not berserk: {rows:?}");
    let (g, _, rows) = berserk_run("sedan", false, 20.0, 4.0, false);
    assert!(
        g.spiders[0].rage.car.is_none(),
        "berserk at an empty car: {rows:?}"
    );
}

/// D-182: drawn as a black widow: glossy black, a red line of eyes glowing with a halo, no
/// hourglass, pointed tibias, solid fangs, the hips black (the page lights them near a sword).
#[test]
fn the_spider_is_drawn_as_a_black_widow() {
    let mut g = crate::tests::smart::quiet();
    g.spawn_spider(crate::spider::tests::AT, 0.0)
        .expect("a spider");
    let s = &g.spiders[0];
    assert!(s.spider.build.fangs, "the town's spider's fangs are solid");
    let looks = crate::spider::looks(&s.spider);
    let head = &looks[0].1;
    assert_eq!(
        head.iter()
            .filter(|v| v.colour["glow"] == crate::spider::EYE_RED)
            .count(),
        2,
        "the eyes and their halo"
    );
    assert_eq!(head[0].colour["metal"], "gloss");
    assert_eq!(
        head.iter().filter(|v| v.kind == "cone").count(),
        2,
        "two fangs"
    );
    let belly = &looks[1].1;
    assert_eq!(belly.len(), 1, "no hourglass");
    for (j, (_, vis)) in looks[2..].iter().enumerate() {
        match j % 3 {
            0 => assert_eq!(vis[0].colour["joint"], true),
            2 => assert_eq!(vis[0].kind, "cone"),
            _ => assert_eq!(vis[0].colour["metal"], "gloss"),
        }
    }
}

/// One berserk attack (D-182): on the far floor `model` with someone at its wheel comes past the
/// spider 12 m off at 20 km/h; `slow`: driven on slowly (a fifth of its throttle) all the way,
/// else braking at 4 s and its hand brake on from 7 s. The spider stands at one of five places
/// (`start`: along the car's way and turned differently). `secs`: when its driver was bitten (s),
/// the windows broken, the panels torn off of all, the times it backed out caught at a hole.
pub(crate) fn attack_run(
    model: &'static str,
    start: usize,
    slow: bool,
    secs: f32,
) -> (Option<f32>, usize, (usize, usize), u32) {
    let mut g = crate::spider::tests::far_game();
    let at = crate::spider::tests::AT;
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
            at + Vec3::new(-12.0, 0.6, -30.0),
            0.0,
            false,
            None,
        )
        .unwrap()
    };
    let k = start as f32 - 2.0;
    g.spawn_spider(
        at + Vec3::new(0.0, 0.0, k * 4.0),
        -std::f32::consts::FRAC_PI_2 + k * 0.6,
    )
    .expect("a spider");
    for _ in 0..30 {
        g.step();
    }
    g.enter_running(0, slot).expect("in the car");
    crate::tests::crash::launch(&mut g, slot, Vec3::Z * 20.0 / 3.6);
    let mut killed = None;
    for t in 0..(secs / DT) as u64 {
        let p = &mut g.players[0];
        if slow {
            p.input.f = 0.2;
        } else {
            p.input.f = if t < (4.0 / DT) as u64 {
                0.35
            } else if t < (7.0 / DT) as u64 {
                -1.0
            } else {
                0.0
            };
            p.input.hb = t >= (7.0 / DT) as u64;
        }
        g.step();
        g.events.clear();
        if matches!(g.players[0].mode, Mode::Dead { .. }) {
            killed = Some((t + 1) as f32 * DT);
            break;
        }
    }
    let v = &g.vehs[slot];
    let on = v.built.panels.iter().filter(|p| p.weld.is_some()).count();
    let broken = g.panes(slot).iter().filter(|p| !p.whole).count();
    (
        killed,
        broken,
        (v.built.panels.len() - on, v.built.panels.len()),
        g.spiders[0].rage.tries,
    )
}

/// How often a berserk spider gets the driver, and how soon (D-182; the coordinator: "Measure the
/// kill rate over several runs each for the mini, the sedan (hand brake on) and the sedan driven
/// slowly, and how long it takes"; and the cyber truck): five starts each, `S2_SECS` (60) s.
#[test]
#[ignore]
fn spiders2_kill_rates() {
    let secs: f32 = std::env::var("S2_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60.0);
    let cases: Vec<(&'static str, bool)> = std::env::var("S2_CASES")
        .unwrap_or("mini,sedan,sedan-slow,cyber".into())
        .split(',')
        .map(|c| match c.trim() {
            "sedan-slow" => ("sedan", true),
            m => (&*Box::leak(m.to_string().into_boxed_str()), false),
        })
        .collect();
    for (model, slow) in cases {
        let jobs: Vec<Box<dyn FnOnce() -> (Option<f32>, usize, (usize, usize), u32) + Send>> = (0
            ..5)
            .map(|k| {
                Box::new(move || attack_run(model, k, slow, secs))
                    as Box<dyn FnOnce() -> (Option<f32>, usize, (usize, usize), u32) + Send>
            })
            .collect();
        let runs = crate::tests::prowl::three_at_a_time(jobs);
        let kills: Vec<f32> = runs.iter().filter_map(|r| r.0).collect();
        for (k, r) in runs.iter().enumerate() {
            eprintln!(
                "KILL {model}{} start {k}: {}; windows broken {}, panels off {} of {}, backed out {} times",
                if slow {
                    " driven slowly"
                } else {
                    " hand brake on"
                },
                r.0.map_or(format!("driver alive at {secs:.0} s"), |t| format!(
                    "bitten at {t:.1} s"
                )),
                r.1,
                r.2.0,
                r.2.1,
                r.3
            );
        }
        eprintln!(
            "KILLS {model}{}: {} of 5, at {:?} s",
            if slow {
                " driven slowly"
            } else {
                " hand brake on"
            },
            kills.len(),
            kills
        );
    }
}
