//! A census of the awake and the step's time by phase, for a diagnosis (the freeze of 2026-12-04:
//! an empty world left running went from about 700 awake bodies and 5 ms a step to 3,800 and
//! 16 ms). Nothing here changes a step: it reads, counts and prints.
//!
//! - `PLAY_CENSUS=secs`: every that many seconds a line `census {json}`: the awake bodies by what
//!   they are (and how many of each are going anywhere, past 5 cm/s), the awake vehicles by model
//!   and by what the sleep rule last made of each (`sleep::Rest::why`), and the step's phases by
//!   time since the last line (`ms` a step each, the twenty dearest; `jolt` is Jolt's own step).
//! - `PLAY_CENSUS_SLOW=ms` (100 unless set, with the census on): a step that took longer prints
//!   its own dearest phases at once.
//! - Always: the phase the step is in is kept (`PHASE`), for the watchdog to say where a step
//!   that never ended was.

use super::*;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// The phase the game's step is in now (the watchdog reads it), and the tick.
pub(crate) static PHASE: Mutex<(&'static str, u64)> = Mutex::new(("", 0));

pub(crate) fn phase_now() -> (&'static str, u64) {
    PHASE.lock().map_or(("?", 0), |p| *p)
}

#[derive(Default)]
pub(crate) struct Census {
    /// Ticks between lines; 0 off.
    every: u64,
    slow_ns: u64,
    /// This step's phases, and since the last line: each phase's whole time and its longest.
    cur: Vec<(&'static str, u64)>,
    sum: HashMap<&'static str, (u64, u64)>,
    steps: u64,
    step_ns: u64,
    step_most: u64,
    /// Steps since the last line over the tick's own 16.7 ms, over two ticks', over 100 ms.
    over: [u32; 3],
    /// `PLAY_CENSUS_DRAG=ms`: every step made that much longer (the thread asleep), to see what a
    /// server past its step's time does to a page.
    drag: Duration,
    step_from: Option<Instant>,
    /// Since the last line, each time the sleep rule found something near a resting vehicle
    /// (a vehicle and a tick each): the body that came near and whether the vehicle was asleep;
    /// and the times it was a vehicle under way or a player on foot (awake, asleep).
    pub(crate) near: Vec<(BodyId, bool)>,
    pub(crate) near_way: [u32; 2],
    /// The vehicles under way that came near resting ones (model, slot): vehicle-ticks, and the
    /// most of its box's diagonal (m), its speed (m/s), its turning (rad/s), its reach (m).
    pub(crate) way: HashMap<(&'static str, usize), [f32; 5]>,
    /// Objects made since the last line, by where `add_obj` was asked for.
    pub(crate) made: HashMap<(&'static str, u32), u32>,
    /// `PLAY_CENSUS_END=secs`: the server stops itself at that second of the world (a run's end).
    end: u64,
}

impl Census {
    pub(crate) fn made() -> Self {
        let secs = std::env::var("PLAY_CENSUS")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .unwrap_or(0.0);
        let slow = std::env::var("PLAY_CENSUS_SLOW")
            .ok()
            .and_then(|v| v.trim().parse::<f64>().ok())
            .unwrap_or(100.0);
        Census {
            every: (secs / DT) as u64,
            slow_ns: (slow * 1e6) as u64,
            drag: std::env::var("PLAY_CENSUS_DRAG")
                .ok()
                .and_then(|v| v.trim().parse::<f32>().ok())
                .map_or(Duration::ZERO, |ms| Duration::from_secs_f32(ms / 1000.0)),
            end: std::env::var("PLAY_CENSUS_END")
                .ok()
                .and_then(|v| v.trim().parse::<f32>().ok())
                .map_or(0, |s| (s / DT) as u64),
            ..Census::default()
        }
    }

    pub(crate) fn on(&self) -> bool {
        self.every > 0
    }

    /// A phase begins: its name kept for the watchdog; the time, with the census on.
    #[inline]
    pub(crate) fn start(&self, name: &'static str, tick: u64) -> Option<Instant> {
        if let Ok(mut p) = PHASE.lock() {
            *p = (name, tick);
        }
        self.on().then(Instant::now)
    }

    #[inline]
    pub(crate) fn stop(&mut self, name: &'static str, from: Option<Instant>) {
        if let Some(t) = from {
            self.cur.push((name, t.elapsed().as_nanos() as u64));
        }
    }
}

/// `timed!(self, "name", expr)`: `expr` as a phase of the step.
macro_rules! timed {
    ($s:ident, $name:literal, $e:expr) => {{
        let from = $s.census.start($name, $s.tick);
        let r = $e;
        $s.census.stop($name, from);
        r
    }};
}
pub(crate) use timed;

impl Game {
    pub(crate) fn census_begin(&mut self) {
        if self.census.on() {
            self.census.step_from = Some(Instant::now());
            self.census.cur.clear();
        }
    }

    /// The step's end: its phases counted, a slow one printed, the census when it is due.
    pub(crate) fn census_end(&mut self) {
        if let Ok(mut p) = census::PHASE.lock() {
            *p = ("between steps", self.tick);
        }
        if !self.census.drag.is_zero() {
            std::thread::sleep(self.census.drag);
        }
        let Some(from) = self.census.step_from.take() else {
            return;
        };
        let took = from.elapsed().as_nanos() as u64;
        let c = &mut self.census;
        c.steps += 1;
        for (k, ms) in [16.667f64, 33.333, 100.0].into_iter().enumerate() {
            c.over[k] += (took as f64 > ms * 1e6) as u32;
        }
        c.step_ns += took;
        c.step_most = c.step_most.max(took);
        let named: u64 = c.cur.iter().map(|x| x.1).sum();
        c.cur.push(("(unnamed)", took.saturating_sub(named)));
        if took > c.slow_ns && self.tick > 2 {
            let mut top = c.cur.clone();
            top.sort_by(|a, b| b.1.cmp(&a.1));
            let top: Vec<String> = top
                .iter()
                .take(6)
                .map(|(n, ns)| format!("{n} {:.1}", *ns as f64 / 1e6))
                .collect();
            println!(
                "census-slow tick {} t {:.0} s: {:.1} ms: {}",
                self.tick,
                self.tick as f32 * DT,
                took as f64 / 1e6,
                top.join(", ")
            );
        }
        for &(n, ns) in &c.cur {
            let e = c.sum.entry(n).or_default();
            e.0 += ns;
            e.1 = e.1.max(ns);
        }
        if self.tick % self.census.every == 0 {
            self.census_print();
        }
        if self.census.end > 0 && self.tick >= self.census.end {
            println!("census: the run's end at tick {}", self.tick);
            std::process::exit(0);
        }
    }

    /// What every body is, for the census.
    fn census_kinds(&self) -> HashMap<BodyId, String> {
        let mut m: HashMap<BodyId, String> = HashMap::new();
        let obj = |o: usize| self.objs.get(o).and_then(|o| o.body);
        let put = |m: &mut HashMap<BodyId, String>, b: BodyId, k: &str| {
            m.entry(b).or_insert_with(|| k.to_string());
        };
        for v in &self.vehs {
            put(&mut m, v.built.chassis, "veh chassis");
            for p in &v.built.panels {
                let k = if p.weld.is_some() {
                    "veh panel on"
                } else {
                    "veh panel off"
                };
                put(&mut m, p.body, k);
            }
            for &b in v.by_body.keys() {
                put(&mut m, b, "veh other");
            }
            for &o in &v.objs {
                if let Some(b) = obj(o) {
                    put(&mut m, b, "veh other");
                }
            }
        }
        for c in &self.cagecars {
            for f in &c.frames {
                put(&mut m, f.ghost, "veh cage frame");
            }
        }
        for z in &self.zombies {
            let k = match (z.died > 0, z.brain.is_some()) {
                (true, _) => "zombie dead",
                (false, true) => "zombie alive",
                (false, false) => "zombie headless",
            };
            for &b in &z.body.parts {
                put(&mut m, b, k);
            }
        }
        for h in &self.pieces {
            for &b in &h.parts {
                put(&mut m, b, "zombie piece");
            }
        }
        for h in &self.corpses {
            for &b in &h.parts {
                put(&mut m, b, "corpse");
            }
        }
        for s in &self.spiders {
            put(&mut m, s.spider.torso, "spider");
            put(&mut m, s.spider.abdomen, "spider");
            for &b in &s.spider.segments {
                put(&mut m, b, "spider");
            }
        }
        for p in &self.posts {
            let k = if p.weld.is_some() {
                "lamp post standing"
            } else {
                "lamp post down"
            };
            put(&mut m, p.body, k);
        }
        for b in &self.barrels {
            put(&mut m, b.body, "barrel");
        }
        for f in &self.things {
            let k = format!(
                "thing {}{}",
                f.kind.name(),
                if f.weld.is_some() { "" } else { " (loose)" }
            );
            put(&mut m, f.body, &k);
        }
        for t in &self.troopers.list {
            for &b in &t.body.parts {
                put(&mut m, b, "robot trooper");
            }
        }
        for &(o, _) in &self.troopers.wrecks {
            if let Some(b) = obj(o) {
                put(&mut m, b, "robot wreck part");
            }
        }
        for bit in &self.robots.bits {
            if let Some(b) = obj(bit.obj) {
                put(&mut m, b, "robot driver bit");
            }
        }
        for bat in &self.bats.list {
            if let Some(b) = bat.body {
                put(&mut m, b, "bat");
            }
        }
        for d in &self.dogs.list {
            put(&mut m, d.torso, "dog");
            put(&mut m, d.tank, "dog");
            for l in &d.legs {
                for &b in &l.parts {
                    put(&mut m, b, "dog");
                }
            }
            for &o in &d.objs {
                if let Some(b) = obj(o) {
                    put(&mut m, b, "dog");
                }
            }
        }
        if let Some(w) = &self.witch.witch {
            for &b in &w.body.parts {
                put(&mut m, b, "witch");
            }
            for &o in &w.objs {
                if let Some(b) = obj(o) {
                    put(&mut m, b, "witch");
                }
            }
        }
        for b in &self.bubbles.list {
            put(&mut m, b.body, "bubble");
        }
        for s in &self.crash.seated {
            put(&mut m, s.body, "seated dead");
        }
        for a in &self.crash.aboard {
            put(&mut m, a.body, "aboard item");
        }
        for d in &self.trash.debris {
            put(&mut m, d.body, "debris");
        }
        for c in &self.covers {
            put(&mut m, c.body, "manhole cover");
        }
        for w in &self.loose {
            put(&mut m, w.body, "loose wand");
        }
        for &(o, _) in &self.guns {
            if let Some(b) = obj(o) {
                put(&mut m, b, "gun lying");
            }
        }
        for w in &self.wheels.loose {
            put(&mut m, w.body, "loose wheel");
        }
        for t in &self.thrown {
            put(&mut m, t.body, "thrown");
        }
        for t in &self.balls {
            put(&mut m, t.body, "eraser ball");
        }
        // (whatever is left that the page draws: by what it sounds like)
        for o in &self.objs {
            if let Some(b) = o.body {
                let k = if o.puppet.is_some() {
                    "player part".to_string()
                } else {
                    format!(
                        "other obj ({}{})",
                        o.mat,
                        if o.thing { ", thing" } else { "" }
                    )
                };
                m.entry(b).or_insert(k);
            }
        }
        m
    }

    /// The census: who is awake, and where the step's time went since the last one.
    pub(crate) fn census_print(&mut self) {
        let kinds = self.census_kinds();
        let poses = self.world.active_body_poses();
        // (kind: awake, going anywhere)
        let mut by: BTreeMap<String, (u32, u32)> = BTreeMap::new();
        let mut far = 0u32;
        let mut fast: Vec<String> = Vec::new();
        for p in &poses {
            let k = kinds
                .get(&p.id)
                .cloned()
                .unwrap_or_else(|| "unknown".to_string());
            let (moving, sensor) = self.world.body(p.id).map_or((false, false), |b| {
                (
                    Vec3::from(b.linear_velocity()).length() > 0.05,
                    b.is_sensor(),
                )
            });
            let k = if sensor { format!("{k} [sensor]") } else { k };
            let e = by.entry(k).or_default();
            e.0 += 1;
            e.1 += moving as u32;
            let at = Vec3::new(
                p.position.x as f32,
                p.position.y as f32,
                p.position.z as f32,
            );
            if !at.is_finite() || at.length() > 5000.0 || at.y < -50.0 {
                far += 1;
            }
            let speed = self
                .world
                .body(p.id)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
            if !(speed < 80.0) {
                fast.push(format!(
                    "{} at ({:.0}, {:.0}, {:.0}) {speed:.0} m/s",
                    kinds.get(&p.id).map_or("unknown", |s| s.as_str()),
                    at.x,
                    at.y,
                    at.z
                ));
            }
        }
        // (the vehicles any body of which is awake: by model, and by the sleep rule's last word)
        let awake: std::collections::HashSet<BodyId> = poses.iter().map(|p| p.id).collect();
        let mut models: BTreeMap<String, (u32, u32)> = BTreeMap::new();
        let mut whys: BTreeMap<String, u32> = BTreeMap::new();
        for v in &self.vehs {
            let n = std::iter::once(v.built.chassis)
                .chain(v.built.panels.iter().map(|p| p.body))
                .filter(|b| awake.contains(b))
                .count() as u32;
            let e = models.entry(v.model.to_string()).or_default();
            if n > 0 {
                e.0 += 1;
                e.1 += n;
                let why = match v.rest.why {
                    0 => "0 never looked at",
                    1 => "1 in use",
                    2 => "2 not staying put",
                    3 => "3 moved from its rest",
                    4 => "4 waiting",
                    5 => "5 calm not long enough",
                    6 => "6 a part strayed",
                    7 => "7 something near",
                    8 => "8 put to sleep",
                    9 => "9 asleep",
                    _ => "other",
                };
                *whys
                    .entry(format!(
                        "{why}{}",
                        if v.driver.is_some() { " (player)" } else { "" }
                    ))
                    .or_default() += 1;
            }
        }
        models.retain(|_, v| v.0 > 0);
        // (what came near resting vehicles since the last line: vehicle-ticks by kind, and of
        // those the ones that woke a sleeping vehicle)
        let mut near: BTreeMap<String, (u32, u32)> = BTreeMap::new();
        for (b, asleep) in self.census.near.drain(..) {
            let k = kinds.get(&b).map_or("gone since", |s| s.as_str());
            let e = near.entry(k.to_string()).or_default();
            e.0 += 1;
            e.1 += asleep as u32;
        }
        let way = std::mem::take(&mut self.census.near_way);
        if way != [0, 0] {
            near.insert(
                "(a vehicle under way or a player)".to_string(),
                (way[0] + way[1], way[1]),
            );
        }
        let mut made: Vec<((&'static str, u32), u32)> = self.census.made.drain().collect();
        made.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let made: Vec<Value> = made
            .iter()
            .take(8)
            .map(|((f, l), n)| json!([format!("{}:{l}", f.rsplit('/').next().unwrap_or(f)), n]))
            .collect();
        let mut way: Vec<((&'static str, usize), [f32; 5])> = self.census.way.drain().collect();
        way.sort_by(|a, b| b.1[0].total_cmp(&a.1[0]).then(a.0.cmp(&b.0)));
        let way: Vec<Value> = way
            .iter()
            .take(6)
            .map(|((m, s), e)| {
                json!({"model": m, "slot": s, "vehicle_ticks": e[0], "box_m": e[1].round(),
                    "speed": (e[2] * 10.0).round() / 10.0, "turning": (e[3] * 10.0).round() / 10.0,
                    "reach_m": (e[4] * 10.0).round() / 10.0})
            })
            .collect();
        // (the widest vehicles as the sleep rule measures them, chassis and welded panels and cage
        // frames in one box: which body of each lies farthest from its chassis, and how far)
        let mut wide: Vec<(f32, Value)> = Vec::new();
        for s in 0..self.vehs.len() {
            let v = &self.vehs[s];
            let Some((at, _)) = crate::pose(&self.world, v.built.chassis) else {
                continue;
            };
            let mut far: (f32, String) = (0.0, String::new());
            // (the panels the sleep rule counts as the car's, `Game::whole`)
            let on = v.built.on_car();
            for (p, _) in v
                .built
                .panels
                .iter()
                .zip(on)
                .filter(|(p, on)| p.weld.is_some() && *on)
            {
                if let Some((q, _)) = crate::pose(&self.world, p.body) {
                    if q.distance(at) > far.0 {
                        far = (
                            q.distance(at),
                            format!(
                                "welded panel {} at ({:.0}, {:.0}, {:.0}), asleep {}, its chassis asleep {}",
                                p.id,
                                q.x,
                                q.y,
                                q.z,
                                self.world.body(p.body).is_ok_and(|b| b.is_sleeping()),
                                self.world
                                    .body(v.built.chassis)
                                    .is_ok_and(|b| b.is_sleeping())
                            ),
                        );
                    }
                }
            }
            let cages = self.cagecars.iter().filter(|c| c.slot == s).count();
            for (k, c) in self.cagecars.iter().filter(|c| c.slot == s).enumerate() {
                for (i, f) in c.frames.iter().enumerate() {
                    if let Some((q, _)) = crate::pose(&self.world, f.ghost) {
                        if q.distance(at) > far.0 {
                            let same = c.chassis == v.built.chassis;
                            far = (
                                q.distance(at),
                                format!(
                                    "cage {k} of {cages} frame {i} at ({:.0}, {:.0}, {:.0}), \
                                     its cage's chassis this one: {same}",
                                    q.x, q.y, q.z
                                ),
                            );
                        }
                    }
                }
            }
            if far.0 > 15.0 {
                wide.push((
                    far.0,
                    json!({"model": v.model, "slot": s, "far_m": far.0.round(), "what": far.1,
                        "chassis_at": [at.x.round(), at.y.round(), at.z.round()]}),
                ));
            }
        }
        wide.sort_by(|a, b| b.0.total_cmp(&a.0));
        let wide: Vec<Value> = wide.into_iter().take(4).map(|w| w.1).collect();
        let woke = self.sleep.woke;
        let put = self.sleep.put;
        let c = &mut self.census;
        let steps = c.steps.max(1) as f64;
        let mut phases: Vec<(&'static str, (u64, u64))> = c.sum.drain().collect();
        phases.sort_by(|a, b| b.1.0.cmp(&a.1.0));
        let phases: Vec<Value> = phases
            .iter()
            .take(24)
            .map(|(n, (sum, most))| {
                json!([
                    n,
                    (*sum as f64 / steps / 1e3).round() / 1e3,
                    (*most as f64 / 1e4).round() / 1e2
                ])
            })
            .collect();
        let line = json!({
            "t": (self.tick as f64 * DT as f64).round(),
            "tick": self.tick,
            "bodies": self.world.body_count(),
            "awake": poses.len(),
            "far": far,
            "fast": fast,
            "over": c.over,
            "step_ms": (c.step_ns as f64 / steps / 1e4).round() / 1e2,
            "step_most_ms": (c.step_most as f64 / 1e4).round() / 1e2,
            "kinds": by.iter().map(|(k, v)| (k.clone(), json!([v.0, v.1]))).collect::<serde_json::Map<_, _>>(),
            "veh_models": models.iter().map(|(k, v)| (k.clone(), json!([v.0, v.1]))).collect::<serde_json::Map<_, _>>(),
            "veh_why": whys,
            "objs_made": made,
            "near_under_way": way,
            "wide": wide,
            "near": near.iter().map(|(k, v)| (k.clone(), json!([v.0, v.1]))).collect::<serde_json::Map<_, _>>(),
            "woke_total": {"near": woke[0], "a part awake": woke[1], "the ground": woke[2], "put to sleep by the rule": put},
            "counts": {
                "vehs": self.vehs.len(), "zombies": self.zombies.len(), "pieces": self.pieces.len(),
                "corpses": self.corpses.len(), "spiders": self.spiders.len(), "troopers": self.troopers.list.len(),
                "debris": self.trash.debris.len(), "things": self.things.len(), "objs": self.objs.len(),
                "webs": self.webs.list.len(), "bats": self.bats.list.len(), "players": self.players.len(),
            },
            "phases": phases,
        });
        println!("census {line}");
        c.steps = 0;
        c.step_ns = 0;
        c.step_most = 0;
        c.over = [0; 3];
    }
}

unsafe extern "C" {
    fn prctl(option: i32, ...) -> i32;
}

/// Every thread's stack to the journal, by gdb if it is installed (the watchdog calls this before
/// it stops a server whose step never ended; `PLAY_NO_STACKS=1` leaves it out). The kernel here
/// lets only a parent trace (`ptrace_scope` 1), so the process first names anyone its tracer
/// (`PR_SET_PTRACER`, any); gdb is given 30 s and then left.
pub(crate) fn dump_stacks() {
    if std::env::var_os("PLAY_NO_STACKS").is_some() {
        return;
    }
    const PR_SET_PTRACER: i32 = 0x59616d61;
    // SAFETY: prctl with PR_SET_PTRACER takes one unsigned long and touches no memory of ours.
    unsafe {
        prctl(PR_SET_PTRACER, u64::MAX);
    }
    let pid = std::process::id().to_string();
    let child = std::process::Command::new("gdb")
        .args([
            "-p",
            &pid,
            "-batch",
            "-nx",
            "-ex",
            "set pagination off",
            "-ex",
            "thread apply all bt 48",
        ])
        .stdin(std::process::Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        eprintln!("play: no stacks: gdb did not start");
        return;
    };
    let from = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) | Err(_) => break,
            Ok(None) if from.elapsed() > Duration::from_secs(30) => {
                let _ = child.kill();
                break;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
}
