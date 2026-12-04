//! Webs (D-184; the owner, 2026-11-14: spiders "spin webs to catch and eat bats"; webs "slow
//! players, the sword cuts you free, cars tear through, bikes don't, a helicopter maybe gets
//! stuck"; and of the spiders, "not just the typical programmatic shortcuts done with video games").
//!
//! - **A web** is strands of silk, each between two points it is stuck to on what it was spun across
//!   (an alley's walls and the ground between them), straight and slack-free as spun (`rest` its
//!   length then). Each strand is a spring along itself: stretched, it pulls back by `STRAND_K` N a
//!   metre of stretch and `STRAND_C` N·s a metre of its speed of stretching (going slack, its spring
//!   gives back `STRAND_RETURN` of that: silk's hysteresis), and it parts when it pulls with more
//!   than `STRAND_BREAKS` N. Nothing pushes on it: it is a thread.
//! - **Sticky**: whatever comes within `STICK_R` of a strand (a player, a zombie's limb, a car's
//!   panel, a bike, a bat, a helicopter's blade: any body that moves but a spider's) is stuck to it
//!   at that point, and the strand then runs from its one end to that point to its other; its pull
//!   on what holds it is the tension along both halves, a force at that point each tick (on a
//!   player's walk, as the force of their legs against it: `web_walk`). What tears it parts it, and
//!   its part stuck to the car trails a while (`TRAIL`). The glue creeps: what a strand holds
//!   slips through it at its pull over `GLUE_ETA`, and let go after `PEEL` m.
//! - **The sword** cuts every strand its blade sweeps through, at once (`blade_on_webs`).
//! - **Felt**: a strand taking hold of something or parting shakes its web; its spider, not after
//!   anyone, comes to it, up to a bat stuck there first, and eats the bat its head touches.
//! - **Spun** (`spider_webs`): a spider after nobody, with fewer than `WEBS_MOST` webs standing,
//!   goes to a place across its alley (`web_sites`) and spins there, `SPIN_SECS`, a strand laid
//!   every so often from its spinneret; what it spun stays when it is called off, and it comes back
//!   to finish it. A web torn half or more is no longer one of its: it spins another in its place.
//!   A plot re-made (D-176) takes the webs on it; a town made again (D-180) starts with none.
//! - **Asleep**: a web with nothing near it (a box about it with no moving body in it, no player
//!   within) costs one query a tick and no more.

use super::*;

/// A strand's spring along itself (N/m of stretch, N·s/m of stretching), the pull it parts at
/// (N), and how near it catches what passes (m). A measure may try others by `WEB_K`, `WEB_C` and
/// `WEB_BREAKS` (tests only).
pub(crate) const STRAND_K: f32 = 250.0;
pub(crate) const STRAND_C: f32 = 20.0;
pub(crate) const STRAND_BREAKS: f32 = 1000.0;
pub(crate) const STICK_R: f32 = 0.05;
/// Silk gives back only part of the work that stretched it (spider silk's hysteresis: most of an
/// impact's energy goes into it, so what flies into a web is not thrown back out): going slack
/// faster than `RELAX_FROM` m/s, a strand pulls with this share of its spring (`WEB_RETURN`, tests).
pub(crate) const STRAND_RETURN: f32 = 0.35;
const RELAX_FROM: f32 = 0.05;

/// A strand's number, or a measure's (tests: the environment's `name`).
fn tuned(name: &'static str, v: f32) -> f32 {
    #[cfg(test)]
    {
        static ASKED: std::sync::OnceLock<HashMap<&'static str, f32>> = std::sync::OnceLock::new();
        let asked = ASKED.get_or_init(|| {
            ["WEB_K", "WEB_C", "WEB_BREAKS", "WEB_RETURN"]
                .into_iter()
                .filter_map(|n| Some((n, std::env::var(n).ok()?.parse().ok()?)))
                .collect()
        });
        if let Some(x) = asked.get(name) {
            return *x;
        }
    }
    let _ = name;
    v
}
pub(crate) fn strand_k() -> f32 {
    tuned("WEB_K", STRAND_K)
}
pub(crate) fn strand_c() -> f32 {
    tuned("WEB_C", STRAND_C)
}
pub(crate) fn strand_breaks() -> f32 {
    tuned("WEB_BREAKS", STRAND_BREAKS)
}
pub(crate) fn strand_return() -> f32 {
    tuned("WEB_RETURN", STRAND_RETURN)
}

/// With the world's `web_creep` on (off unless the owner turns it on; the owner, 2026-11-15: "if
/// you find a way to get the creeping glue idea working then maybe"), the glue that holds a thing
/// to a strand creeps (the coordinator, 2026-11-15: "real viscous adhesive peels at a speed that
/// grows with the pull"): what a strand pulls on slips through its glue at its pull over
/// `GLUE_ETA` m/s, and once it has slipped `PEEL` m the glue lets go, the strand whole, and does
/// not take that thing again for `PEEL_HOLD` s. Off, a web holds what it caught until a strand is
/// cut or torn.
pub(crate) const GLUE_ETA: f32 = 500.0;
pub(crate) const PEEL: f32 = 1.2;
const PEEL_HOLD: f32 = 1.5;
/// A player's legs push this hard against what holds them (N), and going against it they make at
/// most `CRAWL` m/s: their pace in a web is the force left over by that measure.
pub(crate) const PLAYER_PUSH: f32 = 600.0;
pub(crate) const CRAWL: f32 = 0.6;
/// A spider keeps this many webs, spins each over this long (s); a strand torn off a car trails
/// from it this long (s); a web felt shaking calls its spider for this long (s).
pub(crate) const WEBS_MOST: usize = 2;
pub(crate) const SPIN_SECS: f32 = 20.0;
const TRAIL: f32 = 8.0;
const CALL_FOR: f32 = 20.0;
/// A spider eats a bat stuck in its web its head touches (within this, m), coming up to it the
/// last 3 m at this share of its speed.
const EAT_TOUCH: f32 = 0.08;
const EAT_PACE: f32 = 0.3;

/// What a strand is stuck to besides its two ends: a body, or a player (by id).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Holder {
    Body(BodyId),
    Player(u32),
}

/// A strand: its two ends, its length as spun, what holds it (and where on it: in a body's own
/// frame, or from a player's feet), its length last tick, when it parted, whether it is laid yet.
#[derive(Clone, Debug)]
pub(crate) struct Strand {
    pub(crate) a: Vec3,
    pub(crate) b: Vec3,
    pub(crate) rest: f32,
    pub(crate) on: Option<(Holder, Vec3)>,
    pub(crate) last: f32,
    pub(crate) parted: Option<u64>,
    pub(crate) laid: bool,
    /// How far what holds it has slipped through its glue, and what it last let go of and when.
    pub(crate) slip: f32,
    pub(crate) peeled: Option<(Holder, u64)>,
}

/// A web: its id, its spider, its strands, the box it fills, when its spider last felt it shake.
#[derive(Clone, Debug)]
pub(crate) struct Web {
    pub(crate) id: u32,
    pub(crate) spider: usize,
    pub(crate) strands: Vec<Strand>,
    pub(crate) lo: Vec3,
    pub(crate) hi: Vec3,
    pub(crate) shook: Option<u64>,
}

impl Web {
    pub(crate) fn centre(&self) -> Vec3 {
        (self.lo + self.hi) / 2.0
    }

    /// Torn: half its strands or more parted. Its spider no longer counts it and spins another
    /// in its place.
    pub(crate) fn torn(&self) -> bool {
        2 * self.strands.iter().filter(|s| s.parted.is_some()).count() >= self.strands.len()
    }
}

/// Every web, and what the players stuck in them feel (each player's id: the pull, the strands).
#[derive(Default)]
pub(crate) struct Webs {
    pub(crate) list: Vec<Web>,
    next: u32,
    pub(crate) held: HashMap<u32, (Vec3, u32)>,
    /// Webs a test or a scene turns off; strands parted and their causes, for tests.
    pub(crate) off: bool,
    pub(crate) parted: Vec<(u32, &'static str, f32)>,
    /// The step's cost of `webs_tick` (µs, tests): all and ticks.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) cost: (f64, u32),
    /// Each player's blade last tick (the tick, its points).
    blades: HashMap<u32, (u64, Vec<Vec3>)>,
}

/// A player's walk this tick in a web (`held`: the strands' pull on them and how many; `vel` as
/// their legs would have it): their legs push with `PLAYER_PUSH` against what the strands pull, and
/// they go at what is left over by the measure of `CRAWL` (pulled back when the strands pull
/// harder); their fall as it was.
pub(crate) fn web_walk(held: Option<(Vec3, u32)>, vel: Vec3) -> Vec3 {
    let Some((pull, _)) = held else {
        return vel;
    };
    let flat = vel.with_y(0.0);
    let push = if flat.length() > 0.1 {
        flat.normalize() * PLAYER_PUSH
    } else {
        Vec3::ZERO
    };
    let net = (push + pull.with_y(0.0)) / (PLAYER_PUSH / CRAWL);
    let most = flat.length().max(CRAWL);
    let net = if net.length() > most {
        net.normalize() * most
    } else {
        net
    };
    net + Vec3::Y * vel.y
}

/// The heights a web is anchored at on each side (m over the ground).
pub(crate) const WEB_HEIGHTS: [f32; 4] = [0.6, 1.4, 2.2, 3.0];

/// The strands of a web spun across a gap, from `l` to `r` (its two sides' anchors at
/// `WEB_HEIGHTS`, the ground at `ground`): four across, four crossing, and two from the ground
/// between up to the far sides' tops.
pub(crate) fn web_pattern(l: &[Vec3], r: &[Vec3], ground: f32) -> Vec<(Vec3, Vec3)> {
    let mut s = Vec::new();
    for h in 0..4 {
        s.push((l[h], r[h]));
    }
    for (x, y) in [(0, 2), (2, 0), (1, 3), (3, 1)] {
        s.push((l[x], r[y]));
    }
    // (from the ground between to the walls high up)
    let mid = (l[0] + r[0]) / 2.0;
    for (side, top) in [(-0.25f32, r[3]), (0.25, l[3])] {
        let g = (mid + (r[0] - l[0]) * side).with_y(ground + 0.02);
        s.push((g, top));
    }
    s
}

/// Whether segment `p`–`q` passes through triangle `a`, `b`, `c`.
pub(crate) fn crosses(p: Vec3, q: Vec3, a: Vec3, b: Vec3, c: Vec3) -> bool {
    let d = q - p;
    let (e1, e2) = (b - a, c - a);
    let h = d.cross(e2);
    let det = e1.dot(h);
    if det.abs() < 1e-9 {
        return false;
    }
    let f = 1.0 / det;
    let s = p - a;
    let u = f * s.dot(h);
    if !(0.0..=1.0).contains(&u) {
        return false;
    }
    let qv = s.cross(e1);
    let v = f * d.dot(qv);
    if v < 0.0 || u + v > 1.0 {
        return false;
    }
    let t = f * e2.dot(qv);
    (0.0..=1.0).contains(&t)
}

/// The nearest points of segments `p0`–`p1` and `q0`–`q1`: on each, and their distance.
pub(crate) fn segments(p0: Vec3, p1: Vec3, q0: Vec3, q1: Vec3) -> (Vec3, Vec3, f32) {
    let d1 = p1 - p0;
    let d2 = q1 - q0;
    let r = p0 - q0;
    let a = d1.length_squared();
    let e = d2.length_squared();
    let f = d2.dot(r);
    let (s, t) = if a < 1e-9 && e < 1e-9 {
        (0.0, 0.0)
    } else if a < 1e-9 {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = d1.dot(r);
        if e < 1e-9 {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = d1.dot(d2);
            let den = a * e - b * b;
            let mut s = if den > 1e-9 {
                ((b * f - c * e) / den).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
            (s, t)
        }
    };
    let (cp, cq) = (p0 + d1 * s, q0 + d2 * t);
    (cp, cq, cp.distance(cq))
}

impl Game {
    /// Where strand `s`'s holder holds it now, if anything does.
    fn strand_hold(&self, s: &Strand) -> Option<Vec3> {
        let (h, local) = s.on?;
        match h {
            Holder::Body(b) => pose(&self.world, b).map(|(p, q)| p + q * local),
            Holder::Player(id) => {
                let k = self.players.iter().position(|p| p.id == id)?;
                let c = self.players[k].character?;
                let feet = Vec3::from(self.world.character(c).ok()?.position());
                Some(feet + local)
            }
        }
    }

    /// Strand `s`'s points as it runs now: its ends, and where it is held between them.
    pub(crate) fn strand_path(&self, s: &Strand) -> Vec<Vec3> {
        match self.strand_hold(s) {
            Some(p) => vec![s.a, p, s.b],
            None => vec![s.a, s.b],
        }
    }

    /// A web of `strands` (each its two ends) for spider `i`, laid or to be laid as it spins: its id.
    pub(crate) fn make_web(&mut self, i: usize, strands: &[(Vec3, Vec3)], laid: bool) -> u32 {
        let id = self.webs.next;
        self.webs.next += 1;
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for &(a, b) in strands {
            lo = lo.min(a).min(b);
            hi = hi.max(a).max(b);
        }
        let web = Web {
            id,
            spider: i,
            strands: strands
                .iter()
                .map(|&(a, b)| Strand {
                    a,
                    b,
                    rest: a.distance(b),
                    on: None,
                    last: a.distance(b),
                    parted: None,
                    laid,
                    slip: 0.0,
                    peeled: None,
                })
                .collect(),
            lo,
            hi,
            shook: None,
        };
        self.webs.list.push(web);
        self.send_web(self.webs.list.len() - 1);
        id
    }

    /// Web `w` as the page draws it: its strands' ends, which are laid and whole, and what holds
    /// each (an object of the town's, or a player, and where on it).
    pub(crate) fn web_json(&self, w: usize) -> Value {
        let web = &self.webs.list[w];
        let r = |v: Vec3| {
            [
                (v.x * 100.0).round() / 100.0,
                (v.y * 100.0).round() / 100.0,
                (v.z * 100.0).round() / 100.0,
            ]
        };
        let strands: Vec<Value> = web
            .strands
            .iter()
            .filter(|s| s.laid)
            .map(|s| {
                let on = s.on.map(|(h, local)| match h {
                    Holder::Body(b) => {
                        let obj = self.objs.iter().position(|o| o.alive && o.body == Some(b));
                        json!({"obj": obj, "at": r(local)})
                    }
                    Holder::Player(id) => json!({"who": id, "at": r(local)}),
                });
                json!({"a": r(s.a), "b": r(s.b), "on": on, "gone": s.parted.is_some()})
            })
            .collect();
        json!({"id": web.id, "s": strands})
    }

    /// Every web, for a page joining.
    pub(crate) fn webs_json(&self) -> Value {
        Value::Array(
            (0..self.webs.list.len())
                .map(|w| self.web_json(w))
                .collect(),
        )
    }

    /// Web `w` as it stands now, to every page.
    fn send_web(&mut self, w: usize) {
        let at = self.webs.list[w].centre();
        let j = self.web_json(w);
        self.event("web", at, j);
    }

    /// Before the step: every web awake (something moving near it) catches what touches its strands
    /// and pulls on what holds them; strands that pull past their strength part.
    /// Webs off: a test's (`webs.off`), or the world's `webs` setting off (triage, D-214).
    pub(crate) fn webs_off(&self) -> bool {
        self.webs.off || !self.settings.on(crate::settings::K::Webs)
    }

    pub(crate) fn webs_tick(&mut self) {
        self.webs.held.clear();
        if self.webs.list.is_empty() || self.webs_off() {
            return;
        }
        #[cfg(test)]
        let t0 = Instant::now();
        let tick = self.tick;
        let spiders: HashSet<BodyId> = self
            .spiders
            .iter()
            .flat_map(|s| {
                s.spider
                    .segments
                    .iter()
                    .copied()
                    .chain([s.spider.torso, s.spider.abdomen])
            })
            .collect();
        let feet: Vec<(u32, Vec3)> = self
            .players
            .iter()
            .filter_map(|p| {
                let c = p.character?;
                Some((p.id, Vec3::from(self.world.character(c).ok()?.position())))
            })
            .collect();
        let probe = Shape::new_capsule(0.5, STICK_R).ok();
        let (k, c, breaks, back) = (strand_k(), strand_c(), strand_breaks(), strand_return());
        let creeps = self.settings.get(crate::settings::K::WebCreep) >= 0.5;
        for w in 0..self.webs.list.len() {
            let (lo, hi) = (self.webs.list[w].lo, self.webs.list[w].hi);
            let held_any = self.webs.list[w]
                .strands
                .iter()
                .any(|s| s.on.is_some() && s.parted.is_none());
            // (asleep: nothing moving in a box about it, no player in it)
            let near_players: Vec<(u32, Vec3)> = feet
                .iter()
                .copied()
                .filter(|(_, f)| {
                    f.x > lo.x - 1.0
                        && f.x < hi.x + 1.0
                        && f.z > lo.z - 1.0
                        && f.z < hi.z + 1.0
                        && f.y < hi.y + 0.5
                        && f.y > lo.y - 2.0
                })
                .collect();
            let half = ((hi - lo) / 2.0 + Vec3::splat(0.6)).max(Vec3::splat(0.1));
            let movers: Vec<BodyId> = Shape::new_box(half.into())
                .ok()
                .and_then(|shape| {
                    let q = oxijolt::CollideShape::new(
                        &shape,
                        v3((lo + hi) / 2.0),
                        Quat::IDENTITY.into(),
                    );
                    // (what moves: loose things, the cars' panels, flesh (zombies, the dead, D-93)
                    // and a helicopter's rotor, which in Jolt meets nothing, D-134)
                    let layers = [
                        oxijolt::ObjectLayer::MOVING,
                        vehicle::PANEL,
                        vehicle::CABIN,
                        vehicle::FLESH,
                        vehicle::BLADE,
                    ];
                    self.world
                        .collide_shape(&q, &QueryFilter::new().object_layers(&layers))
                        .ok()
                })
                .map(|hits| {
                    let mut v: Vec<BodyId> = hits
                        .into_iter()
                        .map(|h| h.body)
                        .filter(|b| !spiders.contains(b))
                        .collect();
                    v.sort_by_key(|b| b.to_raw());
                    v.dedup();
                    v
                })
                .unwrap_or_default();
            if near_players.is_empty() && movers.is_empty() && !held_any {
                continue;
            }
            let mut changed = false;
            let n = self.webs.list[w].strands.len();
            for j in 0..n {
                let s = self.webs.list[w].strands[j].clone();
                if !s.laid || s.parted.is_some() {
                    continue;
                }
                // (catching: the first thing within its reach takes hold of it)
                if s.on.is_none() {
                    let mut hold: Option<(Holder, Vec3)> = None;
                    let fresh = |h: Holder| {
                        !s.peeled
                            .is_some_and(|(p, t)| p == h && tick < t + (PEEL_HOLD / DT) as u64)
                    };
                    for &(id, f) in &near_players {
                        let (cp, _, d) =
                            segments(s.a, s.b, f + Vec3::Y * 0.3, f + Vec3::Y * (HEIGHT - 0.1));
                        if d < RADIUS + STICK_R && fresh(Holder::Player(id)) {
                            hold = Some((Holder::Player(id), cp - f));
                            break;
                        }
                    }
                    if hold.is_none() && !movers.is_empty() {
                        if let Some(shape) = &probe {
                            // (a thin capsule along it, its own length)
                            let len = s.a.distance(s.b);
                            let shape_len = Shape::new_capsule((len / 2.0).max(0.01), STICK_R).ok();
                            let shape = shape_len.as_ref().unwrap_or(shape);
                            let rot =
                                Quat::from_rotation_arc(Vec3::Y, (s.b - s.a).normalize_or(Vec3::Y));
                            let q = oxijolt::CollideShape::new(
                                shape,
                                v3((s.a + s.b) / 2.0),
                                rot.into(),
                            );
                            if let Ok(hits) = self.world.collide_shape(&q, &QueryFilter::new()) {
                                if let Some(h) = hits.iter().find(|h| {
                                    movers.contains(&h.body) && fresh(Holder::Body(h.body))
                                }) {
                                    let p = Vec3::new(
                                        h.point_on_body.x as f32,
                                        h.point_on_body.y as f32,
                                        h.point_on_body.z as f32,
                                    );
                                    if let Some((bp, bq)) = pose(&self.world, h.body) {
                                        hold =
                                            Some((Holder::Body(h.body), bq.inverse() * (p - bp)));
                                    }
                                }
                            }
                        }
                    }
                    if let Some(h) = hold {
                        let st = &mut self.webs.list[w].strands[j];
                        st.on = Some(h);
                        st.last = st.rest;
                        st.slip = 0.0;
                        changed = true;
                    }
                    continue;
                }
                // (held: its pull on what holds it, along both halves)
                let Some(p) = self.strand_hold(&s) else {
                    // (what held it is gone: it hangs whole again)
                    self.webs.list[w].strands[j].on = None;
                    changed = true;
                    continue;
                };
                let (da, db) = (s.a - p, s.b - p);
                let len = da.length() + db.length();
                let stretch = len - s.rest;
                let rate = (len - s.last) / DT;
                // (its damping on a light thing, a bat, kept to what takes at most a fifth of its
                // speed along it a tick: the force is given a tick at a time, and a stiffer damper
                // on a few grams flings it back, its pull at a V's point up to four times as hard)
                let damp = match s.on.map(|o| o.0) {
                    Some(Holder::Body(b)) => self
                        .world
                        .body(b)
                        .ok()
                        .and_then(|bb| bb.mass())
                        .map_or(c, |m| c.min(0.2 * m / DT)),
                    _ => c,
                };
                let spring = if rate < -RELAX_FROM { back } else { 1.0 } * k * stretch;
                let pull = (spring + damp * rate).max(0.0);
                self.webs.list[w].strands[j].last = len;
                if pull > breaks {
                    self.webs.list[w].strands[j].parted = Some(tick);
                    let why = match s.on.map(|o| o.0) {
                        Some(Holder::Player(_)) => "player",
                        _ => "body",
                    };
                    self.webs.parted.push((self.webs.list[w].id, why, pull));
                    changed = true;
                    continue;
                }
                let force = (da.normalize_or_zero() + db.normalize_or_zero()) * pull;
                // (the glue creeps, the world's `web_creep` on: what it holds slips through it at
                // the pull over its viscosity, and slipped `PEEL` m it lets go, the strand whole)
                let creep = force * (DT / GLUE_ETA);
                if creeps {
                    let st = &mut self.webs.list[w].strands[j];
                    st.slip += creep.length();
                    if let Some((h, local)) = st.on {
                        let local = match h {
                            Holder::Body(b) => pose(&self.world, b)
                                .map_or(local, |(_, q)| local + q.inverse() * creep),
                            Holder::Player(_) => local + creep,
                        };
                        st.on = Some((h, local));
                    }
                    if st.slip > PEEL {
                        st.peeled = st.on.map(|o| (o.0, tick));
                        st.on = None;
                        st.last = st.rest;
                        changed = true;
                        continue;
                    }
                }
                match s.on.map(|o| o.0) {
                    Some(Holder::Body(b)) => {
                        if let Ok(mut body) = self.world.body_mut(b) {
                            body.activate();
                            let _ = body.add_force_at_point(force.into(), v3(p));
                        }
                    }
                    Some(Holder::Player(id)) => {
                        let e = self.webs.held.entry(id).or_insert((Vec3::ZERO, 0));
                        e.0 += force;
                        e.1 += 1;
                    }
                    None => {}
                }
            }
            // (a strand parted long enough ago no longer trails from what tore it)
            for st in &mut self.webs.list[w].strands {
                if st.parted.is_some_and(|t| tick > t + (TRAIL / DT) as u64) && st.on.is_some() {
                    st.on = None;
                    changed = true;
                }
            }
            if changed {
                self.webs.list[w].shook = Some(tick);
                self.send_web(w);
            }
        }
        #[cfg(test)]
        {
            let us = t0.elapsed().as_secs_f64() * 1e6;
            self.webs.cost.0 += us;
            self.webs.cost.1 += 1;
        }
    }

    /// Player `k`'s blade (D-95) through the webs: every strand (or the half of one held) it swept
    /// through since last tick parts at once.
    pub(crate) fn blade_on_webs(&mut self, k: usize) {
        if self.webs.list.is_empty() {
            return;
        }
        let id = self.players[k].id;
        let Some(now) = self.players[k].blade.clone() else {
            self.webs.blades.remove(&id);
            return;
        };
        let was = self
            .webs
            .blades
            .insert(id, (self.tick, now.clone()))
            .filter(|w| w.0 + 1 == self.tick && w.1.len() == now.len())
            .map(|w| w.1)
            .unwrap_or_else(|| now.clone());
        if now.len() < 2 {
            return;
        }
        self.cut_webs(&was, &now, id);
    }

    /// A blade swept from `was` to `now` (its points, root to tip) by player `by`: every strand it
    /// passed through parts.
    pub(crate) fn cut_webs(&mut self, was: &[Vec3], now: &[Vec3], by: u32) {
        if now.len() < 2 || was.len() != now.len() {
            return;
        }
        let tick = self.tick;
        let lines: Vec<(Vec3, Vec3)> = (0..=4)
            .map(|t| {
                let t = t as f32 / 4.0;
                (
                    was[0].lerp(now[0], t),
                    was[was.len() - 1].lerp(now[now.len() - 1], t),
                )
            })
            .collect();
        let (bl, bh) = lines.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(l, h), (a, b)| (l.min(*a).min(*b), h.max(*a).max(*b)),
        );
        for w in 0..self.webs.list.len() {
            let (lo, hi) = (self.webs.list[w].lo, self.webs.list[w].hi);
            if bh.x < lo.x - 1.5 || bl.x > hi.x + 1.5 || bh.z < lo.z - 1.5 || bl.z > hi.z + 1.5 {
                continue;
            }
            let mut cut = 0;
            for j in 0..self.webs.list[w].strands.len() {
                let s = self.webs.list[w].strands[j].clone();
                if !s.laid || s.parted.is_some() {
                    continue;
                }
                let path = self.strand_path(&s);
                // (through the surface the blade swept: the quad between each two of its places)
                let hit = path.windows(2).any(|seg| {
                    lines.windows(2).any(|q| {
                        let (r0, t0, r1, t1) = (q[0].0, q[0].1, q[1].0, q[1].1);
                        crosses(seg[0], seg[1], r0, t0, t1) || crosses(seg[0], seg[1], r0, t1, r1)
                    }) || lines
                        .iter()
                        .any(|(a, b)| segments(seg[0], seg[1], *a, *b).2 < 0.04)
                });
                if hit {
                    let st = &mut self.webs.list[w].strands[j];
                    st.parted = Some(tick);
                    st.on = None;
                    self.webs.parted.push((self.webs.list[w].id, "blade", 0.0));
                    cut += 1;
                }
            }
            if cut > 0 {
                self.webs.list[w].shook = Some(tick);
                self.send_web(w);
                let at = self.webs.list[w].centre();
                self.event("web_cut", at, json!({"n": cut, "by": by}));
            }
        }
    }

    /// The strands of the webs that segment `p`–`q` passes within `STICK_R` of (the half of one
    /// held, if that is what it passes): each web's index and its strands', and the strand's
    /// stretch now (m).
    fn strands_met(&self, p: Vec3, q: Vec3) -> Vec<(usize, usize, f32)> {
        let (bl, bh) = (p.min(q), p.max(q));
        let mut out = Vec::new();
        for w in 0..self.webs.list.len() {
            let (lo, hi) = (self.webs.list[w].lo, self.webs.list[w].hi);
            let m = 1.5;
            if bh.x < lo.x - m || bl.x > hi.x + m || bh.z < lo.z - m || bl.z > hi.z + m {
                continue;
            }
            if bh.y < lo.y - m || bl.y > hi.y + m {
                continue;
            }
            for (j, s) in self.webs.list[w].strands.iter().enumerate() {
                if !s.laid || s.parted.is_some() {
                    continue;
                }
                let path = self.strand_path(s);
                if path
                    .windows(2)
                    .any(|seg| segments(seg[0], seg[1], p, q).2 < STICK_R)
                {
                    let len: f32 = path.windows(2).map(|seg| seg[0].distance(seg[1])).sum();
                    out.push((w, j, (len - s.rest).max(0.0)));
                }
            }
        }
        out
    }

    /// Strands parted by something not a pull (a round, a fist): each (web, strand), why, by whom.
    fn part_strands(&mut self, which: &[(usize, usize)], why: &'static str, by: u32) {
        let tick = self.tick;
        let mut webs: Vec<(usize, u32)> = Vec::new();
        for &(w, j) in which {
            let st = &mut self.webs.list[w].strands[j];
            st.parted = Some(tick);
            st.on = None;
            self.webs.parted.push((self.webs.list[w].id, why, 0.0));
            match webs.iter_mut().find(|x| x.0 == w) {
                Some(x) => x.1 += 1,
                None => webs.push((w, 1)),
            }
        }
        for (w, n) in webs {
            self.webs.list[w].shook = Some(tick);
            self.send_web(w);
            let at = self.webs.list[w].centre();
            self.event("web_cut", at, json!({"n": n, "by": by, "with": why}));
        }
    }

    /// A shot's rounds through the webs (D-184), from `from` to each round's end: a strand a round
    /// passes within `STICK_R` of is cut, as the blade cuts it (a round goes hundreds of metres a
    /// second, far faster than silk can stretch out of its way: it shears). The strands cut.
    pub(crate) fn rounds_on_webs(&mut self, from: Vec3, ends: &[Vec3], by: u32) -> usize {
        if self.webs.list.is_empty() {
            return 0;
        }
        let mut cut: Vec<(usize, usize)> = Vec::new();
        for &to in ends {
            for (w, j, _) in self.strands_met(from, to) {
                if !cut.contains(&(w, j)) {
                    cut.push((w, j));
                }
            }
        }
        self.part_strands(&cut, "round", by);
        cut.len()
    }

    /// A fist from `from` to `to` through the webs (D-184): a strand it meets takes the fist's
    /// energy (`hands::FIST_MASS` at `hands::FIST_SPEED`, stopping as it stretches), and parts if
    /// that is more than the strand takes to stretch from where it is to where it parts. The
    /// strands parted.
    pub(crate) fn fist_on_webs(&mut self, from: Vec3, to: Vec3, by: u32) -> usize {
        if self.webs.list.is_empty() {
            return 0;
        }
        let fist = 0.5 * crate::hands::FIST_MASS * crate::hands::FIST_SPEED.powi(2);
        let (k, most) = (strand_k(), strand_breaks() / strand_k());
        let parted: Vec<(usize, usize)> = self
            .strands_met(from, to)
            .into_iter()
            .filter(|&(_, _, s)| fist >= 0.5 * k * (most * most - s.min(most).powi(2)))
            .map(|(w, j, _)| (w, j))
            .collect();
        self.part_strands(&parted, "punch", by);
        parted.len()
    }

    /// The places across spider `i`'s alley a web can be spun (each its strands' ends): two across
    /// it, a third and two thirds along, each between its two walls (found by rays across at four
    /// heights) and the ground between them.
    pub(crate) fn web_sites(&self, i: usize) -> Vec<Vec<(Vec3, Vec3)>> {
        let lair = self.spiders[i].wits.lair;
        let Some(alley) = self
            .city
            .alleys
            .iter()
            .min_by(|a, b| {
                a.middle()
                    .distance(lair)
                    .total_cmp(&b.middle().distance(lair))
            })
            .filter(|a| a.middle().distance(lair) < 30.0)
        else {
            return Vec::new();
        };
        let along = (alley.ends[1] - alley.ends[0]).with_y(0.0);
        let across = Vec3::new(-along.z, 0.0, along.x).normalize_or_zero();
        let mine: Vec<BodyId> = self
            .spiders
            .iter()
            .flat_map(|s| {
                s.spider
                    .segments
                    .iter()
                    .copied()
                    .chain([s.spider.torso, s.spider.abdomen])
            })
            .collect();
        let filter = QueryFilter::new().exclude_bodies(&mine);
        let mut out = Vec::new();
        for f in [0.33f32, 0.67] {
            let c = alley.ends[0] + along * f;
            let ground = self.floor_at(c.x, c.z, 3.0);
            let wall = |side: f32, h: f32| -> Option<Vec3> {
                let from = c.with_y(ground + h);
                let ray = oxijolt::RayCast::new(v3(from), (across * side * 9.0).into());
                let hit = self.world.cast_ray(&ray, &filter).ok().flatten()?;
                Some(from + across * side * hit.distance)
            };
            let left: Option<Vec<Vec3>> = WEB_HEIGHTS.iter().map(|&h| wall(-1.0, h)).collect();
            let right: Option<Vec<Vec3>> = WEB_HEIGHTS.iter().map(|&h| wall(1.0, h)).collect();
            let (Some(l), Some(r)) = (left, right) else {
                continue;
            };
            if l[0].distance(r[0]) > 9.0 || l[0].distance(r[0]) < 1.5 {
                continue;
            }
            out.push(web_pattern(&l, &r, ground));
        }
        out
    }

    /// After the spiders decide: each spider after nobody goes to a web of its felt shaking and
    /// eats a bat stuck there that its head reaches; else goes back to a web of its left half spun
    /// and spins on; else, with room for a web, goes to a place across its alley and spins it (its
    /// `spin`), a strand laid each `SPIN_SECS / n`. Its way and its pace for this tick, if webs
    /// have it doing anything.
    pub(crate) fn spider_webs(&mut self, i: usize, pos: Vec3) -> Option<(Vec3, f32)> {
        if self.webs_off() || self.spiders[i].dead.is_some() {
            return None;
        }
        let tick = self.tick;
        // (a web of its felt shaking: it goes to it, to a bat stuck there first, and eats it)
        let called = self.webs.list.iter().position(|w| {
            w.spider == i && w.shook.is_some_and(|t| tick < t + (CALL_FOR / DT) as u64)
        });
        if let Some(w) = called {
            self.spiders[i].spin = None;
            let prey = self
                .bats_stuck_in(w)
                .into_iter()
                .min_by(|a, b| a.2.distance(pos).total_cmp(&b.2.distance(pos)));
            if let Some((bat, body, at)) = prey {
                if self.head_near(i, body, EAT_TOUCH) {
                    println!("play: a spider ate a bat in its web");
                    self.bat_dies(bat, "eaten");
                    return Some((self.spiders[i].dir, 0.0));
                }
                // (up to it, slowly the last few metres, its head to it)
                let to = (at - pos).with_y(0.0);
                let speed = if to.length() > 3.0 {
                    0.7
                } else if to.length() > 0.2 {
                    EAT_PACE
                } else {
                    0.0
                };
                return Some((to.normalize_or(self.spiders[i].dir), speed));
            }
            let to = (self.webs.list[w].centre() - pos).with_y(0.0);
            if to.length() > 1.5 {
                return Some((to.normalize(), 0.7));
            }
            return Some((to.normalize_or(self.spiders[i].dir), 0.0));
        }
        // (spinning: a strand laid each so often; done, or called off, the web stays as it is)
        if let Some(spin) = self.spiders[i].spin {
            let Some(w) = self
                .webs
                .list
                .iter()
                .position(|w| w.spider == i && !w.torn() && w.strands.iter().any(|s| !s.laid))
            else {
                self.spiders[i].spin = None;
                return None;
            };
            let n = self.webs.list[w].strands.len();
            let due = ((tick - spin.since) as f32 * DT / (SPIN_SECS / n as f32)) as usize;
            let laid = self.webs.list[w].strands.iter().filter(|s| s.laid).count();
            if due > laid {
                self.webs.list[w].strands[laid].laid = true;
                self.send_web(w);
                if laid + 1 == n {
                    self.spiders[i].spin = None;
                    println!("play: a spider spun a web of {n} strands");
                }
            }
            return Some((self.spiders[i].dir, 0.0));
        }
        // (a web of its left half spun, called off it: back to it, and on with it where it left off)
        if let Some(w) = self
            .webs
            .list
            .iter()
            .position(|w| w.spider == i && !w.torn() && w.strands.iter().any(|s| !s.laid))
        {
            let to = (self.webs.list[w].centre() - pos).with_y(0.0);
            if to.length() > 1.8 {
                return Some((to.normalize(), 0.5));
            }
            let n = self.webs.list[w].strands.len();
            let laid = self.webs.list[w].strands.iter().filter(|s| s.laid).count();
            let back = (laid as f32 * SPIN_SECS / n as f32 / DT) as u64;
            let from = self.spiders[i].spinneret(&self.world).unwrap_or(pos);
            self.spiders[i].spin = Some(crate::spider::Spin {
                since: tick.saturating_sub(back),
                anchor: from,
            });
            return Some((self.spiders[i].dir, 0.0));
        }
        // (a web torn half or more is no longer one of its; it spins another in its place)
        let mine = self
            .webs
            .list
            .iter()
            .filter(|w| w.spider == i && !w.torn())
            .count();
        if mine >= WEBS_MOST || self.spiders[i].hunting {
            return None;
        }
        let sites = self.web_sites(i);
        let middle = |s: &[(Vec3, Vec3)]| {
            s.iter().fold(Vec3::ZERO, |a, (p, q)| a + *p + *q) / (2.0 * s.len() as f32)
        };
        // (a place no web stands at yet, but a torn one)
        let site = sites.into_iter().find(|s| {
            let c = middle(s);
            !self
                .webs
                .list
                .iter()
                .any(|w| !w.torn() && w.centre().distance(c) < 2.0)
        })?;
        let c = middle(&site);
        let to = (c - pos).with_y(0.0);
        if to.length() > 1.8 {
            return Some((to.normalize(), 0.5));
        }
        // there: what is left of a torn web there goes, and it spins
        while let Some(w) = self
            .webs
            .list
            .iter()
            .position(|w| w.torn() && w.centre().distance(c) < 2.0)
        {
            self.drop_web(w);
        }
        self.make_web(i, &site, false);
        let from = self.spiders[i].spinneret(&self.world).unwrap_or(pos);
        self.spiders[i].spin = Some(crate::spider::Spin {
            since: tick,
            anchor: from,
        });
        Some((self.spiders[i].dir, 0.0))
    }

    /// The bats stuck in web `w` alive (on the wing, or holding on): each bat, its body, where it
    /// is.
    fn bats_stuck_in(&self, w: usize) -> Vec<(usize, BodyId, Vec3)> {
        let mut out: Vec<(usize, BodyId, Vec3)> = Vec::new();
        for s in &self.webs.list[w].strands {
            let (None, Some((Holder::Body(b), _))) = (s.parted, s.on) else {
                continue;
            };
            let Some(bat) = self.bat_of_body(b) else {
                continue;
            };
            if !matches!(
                self.bats.list[bat].doing,
                crate::bats::Doing::Fly | crate::bats::Doing::Hang
            ) || out.iter().any(|o| o.0 == bat)
            {
                continue;
            }
            if let Some((p, _)) = pose(&self.world, b) {
                out.push((bat, b, p));
            }
        }
        out
    }

    /// Web `w` gone: off every page and out of the list.
    pub(crate) fn drop_web(&mut self, w: usize) {
        let web = self.webs.list.remove(w);
        self.event("web", web.centre(), json!({"id": web.id, "s": []}));
    }

    /// A plot re-made (D-176) takes the webs anchored on it.
    pub(crate) fn webs_plot_gone(&mut self, area: &[Vec<[f32; 2]>]) {
        let inside = |p: Vec3| area.iter().any(|a| city::streets::in_poly(a, [p.x, p.z]));
        while let Some(w) = self
            .webs
            .list
            .iter()
            .position(|w| w.strands.iter().any(|s| inside(s.a) || inside(s.b)))
        {
            self.drop_web(w);
        }
    }
}
