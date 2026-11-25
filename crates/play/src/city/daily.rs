//! A town that changes every day (D-176; the owner, 2026-11-14: "i just want the city to be
//! different each day").
//!
//! - **Plots.** The town's generated blocks (the seven of the nine between the streets that are
//!   not the court house's and the diner's block nor the middle block) are cut into quarters,
//!   `PLOT` m a side: 28 plots, each with two sides on a street (`fronts`). A plot is the unit the
//!   day changes.
//! - **As generated.** Day 0 is the town the generator has always made, lot by lot (`split`,
//!   `build_lot`); each lot and everything it placed is marked (`LotMark`, `Owner::Lot`), which
//!   draws none of the town's random numbers, so the town and its prints are as they were.
//! - **Re-made.** A plot re-made takes away every lot of the town as generated that touches it
//!   (whole: a building is never cut), and stands its own town there (`plot_town`): from a seed of
//!   its own, inside its quarter, a metre in from the street and clear of the block's corner where
//!   a signal stands. Towers and slabs turned off the street's square, stepped towers, set-backs, an
//!   L of two wings round a court, two buildings with an alley between (a spider's, when it is wide
//!   enough), shops with an alley behind them, a plaza with a pavilion, a park, a car park, ruins.
//! - **The plan.** Which plots are re-made and from what seed is `Plan`: `PER_DAY` plots a day,
//!   the oldest first (ties in an order drawn from the town's seed and the day, so the change
//!   wanders the town), so all 28 are new in 14 days, and then they turn over again. A plot that
//!   cannot change today (someone in it, a pinned thing) keeps its place and goes first the next
//!   day. Nothing here reads a clock: the game hands it the day.

use super::*;
use serde::Deserialize;

/// A plot's side at its most even (m): a quarter of a generated block. Each block is cut a little
/// off its middle each way (`CUT`, drawn from the town's seed), so its four plots differ in size.
pub const PLOT: f32 = 30.0;
/// How far off a block's middle its plots' cut may fall, each way (a share of the block).
const CUT: f32 = 0.14;
/// How many plots are re-made a day: 28 plots, all new in 14 days (the owner: "the whole town
/// different in about two weeks").
pub const PER_DAY: usize = 2;
/// Kept clear at the block's corner in a plot (m, a square): the corner's signal stands 1.2 m in.
const CORNER_KEEP: f32 = 3.4;
/// Kept clear round a place the town keeps on a plot (the spell circle, m).
const KEEP_R: f32 = 4.5;

/// What placed something in the town (D-176): a lot as generated (its index in `City::lots`) or
/// a plot re-made (its index among `plots`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Owner {
    Lot(u16),
    Plot(u16),
}

/// A lot as generated (D-176): its rect, its block's, and what it added to the town (indices
/// after `take_props` once the props are lifted out); `gone` once a plot re-made took it away.
#[derive(Clone, Debug)]
pub struct LotMark {
    pub rect: [f32; 4],
    pub block: [f32; 4],
    pub made: Made,
    pub gone: bool,
}

/// A re-made plot's town as the page draws it: its parts, glowing triangles, halos and signs.
#[derive(Serialize, Clone, Default)]
pub struct Frag {
    pub parts: Vec<Part>,
    pub emis: Vec<Glow>,
    pub halos: Vec<Halos>,
    pub signs: Vec<Sign>,
}

/// Whether two rects (x0, z0, x1, z1) overlap by more than a hair.
pub fn overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[2] - 0.01 && a[2] > b[0] + 0.01 && a[1] < b[3] - 0.01 && a[3] > b[1] + 0.01
}

/// Whether `p` (x, z) is inside rect `r`.
pub fn inside(r: [f32; 4], x: f32, z: f32) -> bool {
    x >= r[0] && x <= r[2] && z >= r[1] && z <= r[3]
}

/// The plots: each generated block's four quarters (x0, z0, x1, z1), block by block, each block's
/// south-west, south-east, north-west and north-east in turn; the cut between them off the block's
/// middle by up to `CUT` of it each way, drawn from the town's seed and the block (never its
/// random numbers).
pub fn plots(c: &City) -> Vec<[f32; 4]> {
    let mut out = Vec::new();
    for (i, b) in c.gen_blocks.iter().enumerate() {
        let off = |n: u64| {
            (((mix(c.seed as u64, i as u64, n) >> 11) % 1001) as f32 / 1000.0 - 0.5) * 2.0 * CUT
        };
        let mx = b[0] + (b[2] - b[0]) * (0.5 + off(1));
        let mz = b[1] + (b[3] - b[1]) * (0.5 + off(2));
        let (mx, mz) = ((mx * 2.0).round() / 2.0, (mz * 2.0).round() / 2.0);
        out.push([b[0], b[1], mx, mz]);
        out.push([mx, b[1], b[2], mz]);
        out.push([b[0], mz, mx, b[3]]);
        out.push([mx, mz, b[2], b[3]]);
    }
    out
}

/// The block plot `k` is a quarter of.
pub fn block_of(c: &City, k: usize) -> [f32; 4] {
    c.gen_blocks[k / 4]
}

/// A plot in a frame of its own (D-180's layouts): its rect and its block's rect in that frame (x
/// along its block's long side, z in from it), where the frame's corner stands and its turn (radians
/// from +x toward +z); the outline of the block it stands in among `City::layout_blocks`, if a
/// layout's. The grid's plots stand square, their frame the world's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plot {
    pub rect: [f32; 4],
    pub block: [f32; 4],
    pub origin: Vec3,
    pub turn: f32,
    pub outline: Option<usize>,
}

impl Plot {
    /// A grid plot: square, in the world's frame.
    pub fn square(rect: [f32; 4], block: [f32; 4]) -> Plot {
        Plot {
            rect,
            block,
            origin: Vec3::ZERO,
            turn: 0.0,
            outline: None,
        }
    }

    /// Whether it stands in the world's frame.
    pub fn is_square(&self) -> bool {
        self.turn == 0.0 && self.origin == Vec3::ZERO
    }

    /// Its frame's point (x, z) in the world.
    pub fn world(&self, x: f32, z: f32) -> Vec3 {
        let (c, s) = (self.turn.cos(), self.turn.sin());
        self.origin + Vec3::new(x * c - z * s, 0.0, x * s + z * c)
    }

    /// The world's point `p` in its frame (x, z).
    pub fn local(&self, p: Vec3) -> [f32; 2] {
        let d = p - self.origin;
        let (c, s) = (self.turn.cos(), self.turn.sin());
        [d.x * c + d.z * s, -d.x * s + d.z * c]
    }

    /// Whether `p` stands on it.
    pub fn contains(&self, p: Vec3) -> bool {
        let l = self.local(p);
        inside(self.rect, l[0], l[1])
    }

    /// Its corners in the world (x, z), anticlockwise.
    pub fn outline(&self) -> Vec<[f32; 2]> {
        let r = self.rect;
        [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])]
            .iter()
            .map(|&(x, z)| {
                let p = self.world(x, z);
                [p.x, p.z]
            })
            .collect()
    }

    /// Its middle in the world.
    pub fn middle(&self) -> Vec3 {
        self.world(
            (self.rect[0] + self.rect[2]) / 2.0,
            (self.rect[1] + self.rect[3]) / 2.0,
        )
    }
}

/// Every plot of the town: the grid's quarters square, a layout's in their frames.
pub fn plot_list(c: &City) -> Vec<Plot> {
    if !c.layout_plots.is_empty() {
        return c.layout_plots.clone();
    }
    plots(c)
        .into_iter()
        .enumerate()
        .map(|(k, r)| Plot::square(r, block_of(c, k)))
        .collect()
}

/// Everything in city `c` turned by `turn` (radians from +x toward +z) about the world's origin and
/// moved to `origin` (D-180: a plot's town made square in its frame, set down in the world): its
/// boxes turned boxes, its flats and surfaces and lights and glow and signs turned, its things'
/// anchors, its cars, barrels, alleys and raised places with them.
pub fn turn_city(c: &mut City, origin: Vec3, turn: f32) {
    let q = Quat::from_rotation_y(-turn);
    let pt = |p: Vec3| origin + q * p;
    let v3 = |a: [f32; 3]| Vec3::from(a);
    let aabb = |lo: Vec3, hi: Vec3| -> (Vec3, Vec3) {
        let mut a = Vec3::splat(f32::MAX);
        let mut b = Vec3::splat(f32::MIN);
        for k in 0..8 {
            let p = Vec3::new(
                if k & 1 == 0 { lo.x } else { hi.x },
                if k & 2 == 0 { lo.y } else { hi.y },
                if k & 4 == 0 { lo.z } else { hi.z },
            );
            let w = pt(p);
            a = a.min(w);
            b = b.max(w);
        }
        (a, b)
    };
    for part in c.parts.iter_mut() {
        match part {
            Part::Box { b, s, .. } => {
                let lo = Vec3::new(b[0], b[1], b[2]);
                let hi = Vec3::new(b[3], b[4], b[5]);
                let half = (hi - lo).abs() / 2.0;
                *part = Part::Rbox {
                    c: pt((lo + hi) / 2.0).into(),
                    h: half.into(),
                    q: [q.x, q.y, q.z, q.w],
                    s: std::mem::take(s),
                    skin: [0.0; 3],
                };
            }
            Part::Rbox { c: cc, q: qq, .. } => {
                *cc = pt(v3(*cc)).into();
                let n = q * Quat::from_xyzw(qq[0], qq[1], qq[2], qq[3]);
                *qq = [n.x, n.y, n.z, n.w];
            }
            Part::Quad { p0, u, v, n, .. } => {
                *p0 = pt(v3(*p0)).into();
                *u = (q * v3(*u)).into();
                *v = (q * v3(*v)).into();
                *n = (q * v3(*n)).into();
            }
            Part::Cyl { x, y, z, .. } | Part::Cone { x, y, z, .. } => {
                let p = pt(Vec3::new(*x, *y, *z));
                (*x, *y, *z) = (p.x, p.y, p.z);
            }
            Part::Surface { v, .. } => {
                for p in v.iter_mut() {
                    *p = pt(v3(*p)).into();
                }
            }
            Part::Corner { x, z, a0, .. } => {
                let p = pt(Vec3::new(*x, 0.0, *z));
                (*x, *z) = (p.x, p.z);
                *a0 += turn;
            }
            Part::Gone => {}
        }
    }
    for l in c.lights.iter_mut() {
        let p = pt(Vec3::new(l.x, l.y, l.z));
        (l.x, l.y, l.z) = (p.x, p.y, p.z);
        if let Some(d) = l.dir.as_mut() {
            *d = (q * v3(*d)).into();
        }
    }
    for e in c.emis.iter_mut() {
        for p in e.p.chunks_mut(3) {
            let w = pt(Vec3::new(p[0], p[1], p[2]));
            (p[0], p[1], p[2]) = (w.x, w.y, w.z);
        }
    }
    for h in c.halos.iter_mut() {
        for p in h.p.chunks_mut(3) {
            let w = pt(Vec3::new(p[0], p[1], p[2]));
            (p[0], p[1], p[2]) = (w.x, w.y, w.z);
        }
    }
    for s in c.signs.iter_mut() {
        let p = pt(Vec3::new(s.x, s.y, s.z));
        (s.x, s.y, s.z) = (p.x, p.y, p.z);
        let n = q * Vec3::new(s.nx, 0.0, s.nz);
        (s.nx, s.nz) = (n.x, n.z);
    }
    for g in c.glow_boxes.iter_mut() {
        let (a, b) = aabb(Vec3::new(g[0], g[1], g[2]), Vec3::new(g[3], g[4], g[5]));
        *g = [a.x, a.y, a.z, b.x, b.y, b.z];
    }
    for f in c.foot.iter_mut() {
        let (a, b) = aabb(Vec3::new(f[0], 0.0, f[1]), Vec3::new(f[2], 0.0, f[3]));
        *f = [a.x, a.z, b.x, b.z];
    }
    for t in c.things.iter_mut() {
        t.anchor = t.anchor.map(pt);
    }
    for k in c.cars.iter_mut() {
        k.at = pt(k.at);
        k.yaw -= turn;
    }
    for b in c.barrels.iter_mut() {
        b.at = pt(b.at);
    }
    for a in c.alleys.iter_mut() {
        a.ends = a.ends.map(pt);
        for w in a.walls.iter_mut() {
            let (lo, hi) = aabb(Vec3::new(w[0], w[1], w[2]), Vec3::new(w[3], w[4], w[5]));
            *w = [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z];
        }
    }
    for r in c.raised.iter_mut() {
        let (lo, hi) = aabb(
            Vec3::new(r.rect[0], 0.0, r.rect[1]),
            Vec3::new(r.rect[2], 0.0, r.rect[3]),
        );
        r.rect = [lo.x, lo.z, hi.x, hi.z];
        r.face = pt(r.face);
        r.out = q * r.out;
    }
    // (the rooms keep their rects in their frame, D-186's addition)
    for r in c.rooms.iter_mut() {
        r.frame = Some((origin, turn));
        for d in r.doors.iter_mut() {
            d.at = pt(d.at);
            d.out = q * d.out;
        }
    }
}

/// The sides of plot `p` on its block `b`'s edge, a street before each.
pub fn fronts(p: [f32; 4], b: [f32; 4]) -> Vec<&'static str> {
    let mut f = Vec::new();
    if (p[1] - b[1]).abs() < 0.01 {
        f.push("-z");
    }
    if (p[3] - b[3]).abs() < 0.01 {
        f.push("+z");
    }
    if (p[0] - b[0]).abs() < 0.01 {
        f.push("-x");
    }
    if (p[2] - b[2]).abs() < 0.01 {
        f.push("+x");
    }
    f
}

/// The lots as generated that touch plot rect `p` and still stand.
pub fn lots_on(c: &City, p: [f32; 4]) -> Vec<usize> {
    (0..c.lots.len())
        .filter(|&i| !c.lots[i].gone && overlap(c.lots[i].rect, p))
        .collect()
}

/// What the town keeps standing on plot `p` whatever it becomes, in its frame: the spell circle
/// (its middle).
pub fn keeps(c: &City, p: &Plot) -> Vec<Vec3> {
    c.crystal
        .map(|m| Vec3::new(m[0], 0.0, m[2]))
        .filter(|m| p.contains(*m))
        .map(|m| {
            let l = p.local(m);
            Vec3::new(l[0], 0.0, l[1])
        })
        .into_iter()
        .collect()
}

/// A number mixed from three (splitmix64): the plan's seeds and its order.
fn mix(a: u64, b: u64, c: u64) -> u64 {
    let mut h = a
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .wrapping_add(b.wrapping_mul(0xbf58_476d_1ce4_e5b9))
        .wrapping_add(c.wrapping_mul(0x94d0_49bb_1331_11eb))
        .wrapping_add(0x2545_f491_4f6c_dd1d);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^ (h >> 31)
}

/// A plot as it stands today: the seed it was last re-made from (0: as generated) and the day.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlotDay {
    pub seed: u32,
    pub since: u32,
}

/// The town's days (D-176): how many times it has changed, the clock's day of the last change
/// (days since 1970 begun at 4 am, the game's), and each plot's seed; kept in the state folder
/// (`town.json`) so today's town survives a restart.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Plan {
    /// The town's seed this plan is for: another seed's town starts again from day 0.
    pub town: u32,
    pub day: u32,
    #[serde(default)]
    pub clock: Option<i64>,
    pub plots: Vec<PlotDay>,
    /// Plots pinned against the change (dark magic's curses will set it): skipped every day.
    #[serde(default)]
    pub pinned: Vec<usize>,
    /// The town's layout (D-180), when it began (seconds since 1970) and when anyone was last on;
    /// a full regeneration makes the next layout from a fresh seed (`regen_due`).
    #[serde(default)]
    pub layout: layouts::Layout,
    #[serde(default)]
    pub since: i64,
    #[serde(default)]
    pub seen: i64,
    /// The world's seed the rotation began from: another set in the world's settings begins it again.
    #[serde(default)]
    pub base: u32,
    /// The town's quarter turns inside the ring (D-180's stage 4b): a full regeneration turns it
    /// on (`regen_turn`).
    #[serde(default)]
    pub turn: u8,
    /// The hospital's site (`sites::HOSPITAL_SITES`, D-180's stage 4b addition): a full
    /// regeneration moves it on (`regen_hospital`).
    #[serde(default)]
    pub hospital: u8,
}

/// How long a layout stands at most (a week), and how long nobody may have been on before the town
/// is fair game sooner (48 hours): the owner, "every week, or if it's been 48+ hours since some one
/// joined, then the server is fair game to completely clear out and regenerate".
pub const REGEN_AFTER: i64 = 7 * 86_400;
pub const REGEN_EMPTY: i64 = 48 * 3_600;

/// Whether the town of `plan` is due its full regeneration at `now` (seconds since 1970): a week on
/// from when it began, or 48 hours on from when anyone was last on. Only ever done with nobody on.
pub fn regen_due(plan: &Plan, now: i64) -> bool {
    plan.since > 0
        && (now - plan.since >= REGEN_AFTER || now - plan.seen.max(plan.since) >= REGEN_EMPTY)
}

/// The seed of the town a full regeneration makes after the town of `seed`, at `now`.
pub fn regen_seed(seed: u32, now: i64) -> u32 {
    ((mix(seed as u64, now as u64, 0x7265_6765) % 16_000_000) as u32).max(1)
}

/// The town's turn after a full regeneration makes the town of `seed` (D-180's stage 4b): never the
/// turn it had (`turn`), one, two or three quarters on from it by the seed, so the ring's places
/// stand on another side of the town every time.
pub fn regen_turn(turn: u8, seed: u32) -> u8 {
    (turn + 1 + (mix(seed as u64, 0, 0x7475_726e) % 3) as u8) % 4
}

/// The hospital's site after a full regeneration makes the town of `seed` (D-180's stage 4b
/// addition): never the site it had (`hospital`); since its second addition the nearest valid site
/// to home (`sites::hospital_after`; the owner: "hospital should be near home"), so `seed` no longer
/// picks it.
pub fn regen_hospital(hospital: u8, seed: u32) -> u8 {
    let _ = seed;
    sites::hospital_after(hospital)
}

/// The hospital's site as stage 4b's addition chose it, by the seed (kept for the measure of
/// before and after, `layout_the_hospital_stays_near_home`).
#[cfg(test)]
pub fn regen_hospital_by_seed(hospital: u8, seed: u32) -> u8 {
    let n = sites::HOSPITAL_SITES.len() as u8;
    (hospital + 1 + (mix(seed as u64, 1, 0x686f_7370) % (n as u64 - 1)) as u8) % n
}

impl Plan {
    /// The town as generated: day 0, every plot as it was.
    pub fn new(town: u32, n: usize) -> Plan {
        Plan {
            town,
            day: 0,
            clock: None,
            plots: vec![PlotDay::default(); n],
            pinned: Vec::new(),
            layout: layouts::Layout::Grid,
            since: 0,
            seen: 0,
            base: 0,
            turn: 0,
            hospital: 0,
        }
    }

    /// The plots in the order they are due: the longest unchanged first, ties in an order drawn
    /// from the town's seed and the day they last changed.
    pub fn order(&self) -> Vec<usize> {
        let mut k: Vec<usize> = (0..self.plots.len()).collect();
        k.sort_by_key(|&i| {
            let p = self.plots[i];
            (p.since, mix(self.town as u64, i as u64, p.since as u64 + 1))
        });
        k
    }

    /// The seed plot `k` is re-made from on day `day` (never 0, which means as generated).
    pub fn seed_for(town: u32, day: u32, k: usize) -> u32 {
        (mix(town as u64 ^ 0x7369_7479, day as u64, k as u64) as u32).max(1)
    }

    /// The next day: up to `PER_DAY` plots re-made, the oldest first, each one `can` allows and
    /// not pinned; those that cannot keep their place. The plots changed, in the order chosen.
    pub fn step(&mut self, mut can: impl FnMut(usize) -> bool) -> Vec<usize> {
        let day = self.day + 1;
        let mut changed = Vec::new();
        for k in self.order() {
            if changed.len() == PER_DAY {
                break;
            }
            if self.pinned.contains(&k) || !can(k) {
                continue;
            }
            changed.push(k);
        }
        for &k in &changed {
            self.plots[k] = PlotDay {
                seed: Plan::seed_for(self.town, day, k),
                since: day,
            };
        }
        self.day = day;
        changed
    }

    /// The plan `days` days on from the town as generated, nothing in the way (a frozen day's).
    pub fn after(town: u32, n: usize, days: u32) -> Plan {
        let mut p = Plan::new(town, n);
        for _ in 0..days {
            p.step(|_| true);
        }
        p
    }
}

/// Plot `k`'s own town from `seed` (D-176): a city holding only what it stands, every piece
/// marked as the plot's, its lights and things indexed in it alone. Generated off the town's own
/// random numbers, from the plot's place and seed alone, so a restart makes it again the same.
pub fn plot_town(c: &City, k: usize, seed: u32) -> City {
    let p = plot_list(c)[k];
    let (r, blk) = (p.rect, p.block);
    let keep = keeps(c, &p);
    let mut g = Gen {
        r: Rng(seed),
        c: City {
            seed: c.seed,
            half: c.half,
            streets: c.streets.clone(),
            bank: c.bank,
            // (its layout's mix of kinds, D-180's stage 4 addition)
            layout: c.layout,
            emis: vec![Glow::default(); CHANNELS],
            halos: vec![Halos::default(); CHANNELS],
            ..City::default()
        },
        // (a few lit windows and one shop's TVs at most a plot: the town as generated caps
        // its whole at 46 windows and 2 TVs; no second petrol station nor mech)
        windows: 34,
        gas: true,
        mech: true,
        tvs: 1,
        park: None,
        insides: true,
        last: false,
        owner: Some(Owner::Plot(k as u16)),
    };
    g.plot(r, blk, &keep);
    // (on the town's ground, if it has hills, D-186: in its frame, each building on its own
    // footprint, before it is turned)
    if let Some(hills) = &c.hills {
        g.drape_plot(&if p.is_square() {
            hills.clone()
        } else {
            hills.framed(p.origin, p.turn)
        });
    }
    // (a layout's plot made square in its frame, set down turned in the world, D-180)
    if !p.is_square() {
        turn_city(&mut g.c, p.origin, p.turn);
        // (and the hulls the hills laid under its flats with it)
        let q = Quat::from_rotation_y(-p.turn);
        for s in g.c.solids.iter_mut() {
            for pt in s.iter_mut() {
                *pt = (p.origin + q * Vec3::from(*pt)).into();
            }
        }
    }
    g.c
}

/// What a plot became, for the pictures and the log.
pub fn kind_name(i: usize) -> &'static str {
    KINDS.get(i).map_or("?", |k| k.0)
}

/// The kinds of plot and how often each comes up (of 100) in the grid, the avenue, the crescent and
/// the old town (houses and terraces since D-180's stage 4 addition, in its two layouts only).
const KINDS: [(&str, u32); 13] = [
    ("tower", 14),
    ("pair", 12),
    ("wings", 10),
    ("turned slab", 12),
    ("shops and alley", 10),
    ("plaza", 8),
    ("car park", 7),
    ("park", 7),
    ("ruins", 6),
    ("cluster", 14),
    ("houses", 0),
    ("terrace", 0),
    ("high block", 0),
];

/// How often each kind comes up in a layout's plots (D-180's stage 4 addition): the diagonal a
/// business district, towers and slabs, a high block filling its plot now and then; the quarter low and close, houses and
/// terraces, shops, a park now and then; every other layout as `KINDS` has it.
fn kind_weights(layout: layouts::Layout) -> [u32; 13] {
    match layout {
        layouts::Layout::Diagonal => [22, 11, 6, 14, 8, 5, 4, 3, 4, 9, 0, 6, 8],
        layouts::Layout::Quarter => [2, 8, 4, 0, 10, 4, 4, 8, 6, 8, 26, 20, 0],
        _ => KINDS.map(|k| k.1),
    }
}

impl Gen {
    /// The plot `r` of block `blk` built from this generator's numbers (`keep`: places the town
    /// keeps on it, a plaza round each).
    fn plot(&mut self, r: [f32; 4], blk: [f32; 4], keep: &[Vec3]) {
        let fr = fronts(r, blk);
        // (its inside: a metre in from its streets, as the town's buildings stand in their lots,
        // and less from the plots beside it, so the next plot's building may stand near)
        let m = |s: &str| if fr.contains(&s) { 1.0 } else { 0.4 };
        let inn = [
            r[0] + m("-x"),
            r[1] + m("-z"),
            r[2] - m("+x"),
            r[3] - m("+z"),
        ];
        // the block's corner this plot holds, where a signal may stand, kept clear
        let cx = if fr.contains(&"-x") { r[0] } else { r[2] };
        let cz = if fr.contains(&"-z") { r[1] } else { r[3] };
        let corner = [
            cx.min(
                cx + if cx == r[0] {
                    CORNER_KEEP
                } else {
                    -CORNER_KEEP
                },
            ),
            cz.min(
                cz + if cz == r[1] {
                    CORNER_KEEP
                } else {
                    -CORNER_KEEP
                },
            ),
            cx.max(
                cx + if cx == r[0] {
                    CORNER_KEEP
                } else {
                    -CORNER_KEEP
                },
            ),
            cz.max(
                cz + if cz == r[1] {
                    CORNER_KEEP
                } else {
                    -CORNER_KEEP
                },
            ),
        ];
        let kind = if keep.is_empty() {
            let weights = kind_weights(self.c.layout);
            let total: u32 = weights.iter().sum();
            let mut roll = (self.rnd() * total as f64) as u32;
            weights
                .iter()
                .position(|&k| {
                    if roll < k {
                        true
                    } else {
                        roll -= k;
                        false
                    }
                })
                .unwrap_or(0)
        } else {
            5
        };
        // (wings and shops need a street to stand along: a plot fronting none, a layout's second
        // row, D-180, a cluster instead)
        let kind = if (kind == 2 || kind == 4) && fr.is_empty() {
            9
        } else {
            kind
        };
        self.c.plot_kind = Some(kind);
        match kind {
            0 => self.plot_tower(inn, &fr, corner),
            1 => self.plot_pair(inn, &fr, corner),
            2 => self.plot_wings(inn, &fr, corner),
            3 => self.plot_slab(inn, corner),
            4 => self.plot_shops(inn, &fr, corner),
            5 => self.plot_plaza(inn, corner, keep),
            6 => self.parking(cut_corner(inn, corner, &fr)),
            7 => self.park(cut_corner(inn, corner, &fr)),
            8 => self.collapsed(cut_corner(inn, corner, &fr)),
            10 => self.plot_houses(inn, &fr, corner),
            11 => self.plot_terrace(inn, &fr, corner),
            12 => self.plot_high_block(inn, &fr, corner),
            _ => self.plot_cluster(inn, &fr, corner),
        }
    }

    /// Houses (D-180's stage 4 addition): two to four small ones side by side along the plot's
    /// street, each a box of one or two storeys under a pitched roof (two slabs on a ridge along
    /// the street, its gable filled in steps), a front garden with a low fence and a gap for the
    /// path to its door, a porch light now and then, a tree behind where there is room.
    fn plot_houses(&mut self, inn: [f32; 4], fr: &[&'static str], corner: [f32; 4]) {
        let inn = clear_of(inn, corner);
        let side = fr.first().copied().unwrap_or("-z");
        let f = face_of(inn[0], inn[1], inn[2], inn[3], side);
        let deep = if side.ends_with('z') {
            inn[3] - inn[1]
        } else {
            inn[2] - inn[0]
        };
        if f.len < 8.0 || deep < 10.0 {
            return self.park(inn);
        }
        let n = ((f.len / 10.5).floor() as usize).clamp(1, 4);
        let each = f.len / n as f32;
        let rect = |a0: f32, a1: f32, d0: f32, d1: f32| {
            let (p, q) = (at(&f, a0, -d0), at(&f, a1, -d1));
            [
                p[0].min(q[0]),
                p[1].min(q[1]),
                p[0].max(q[0]),
                p[1].max(q[1]),
            ]
        };
        for i in 0..n {
            let (s0, s1) = (i as f32 * each + 1.0, (i + 1) as f32 * each - 1.0);
            let yard = self.rf(3.0, 5.5);
            let d = self.rf(7.0, 10.0).min(deep - yard - 1.0);
            if d < 5.5 || s1 - s0 < 5.5 {
                continue;
            }
            let floors = if self.chance(0.4) { 2 } else { 1 };
            let fi = self.ri(0, 7);
            let fs = format!("facade{fi}");
            let wall = KERB_HEIGHT + floors as f32 * 3.0;
            let r = rect(s0, s1, yard, yard + d);
            self.solid(r[0], KERB_HEIGHT, r[1], r[2], wall, r[3], &fs, true);
            // the roof: a ridge along the street, 26 to 34 degrees, an overhang all round
            let pitch = self.rf(26.0, 34.0).to_radians();
            let along_x = side.ends_with('z');
            let (w, dd) = if along_x {
                (r[2] - r[0], r[3] - r[1])
            } else {
                (r[3] - r[1], r[2] - r[0])
            };
            let rise = dd / 2.0 * pitch.tan();
            let slab = (dd / 2.0 / pitch.cos() + 0.5) / 2.0;
            let m = Vec3::new((r[0] + r[2]) / 2.0, wall, (r[1] + r[3]) / 2.0);
            let roof = if self.chance(0.5) { "roof" } else { "trim7" };
            for sgn in [-1.0f32, 1.0] {
                // (each slab's middle a quarter of the depth either side of the ridge)
                let off = sgn * dd / 4.0;
                let (c, q) = if along_x {
                    (
                        m + Vec3::new(0.0, rise / 2.0 + 0.1, off),
                        Quat::from_rotation_x(sgn * pitch),
                    )
                } else {
                    (
                        m + Vec3::new(off, rise / 2.0 + 0.1, 0.0),
                        Quat::from_rotation_z(-sgn * pitch),
                    )
                };
                let h = if along_x {
                    [w / 2.0 + 0.35, 0.1, slab]
                } else {
                    [slab, 0.1, w / 2.0 + 0.35]
                };
                self.rbox(c, h, q, roof);
            }
            // (the gable filled in three steps under the slabs)
            for k in 0..3 {
                let t = (k as f32 + 0.5) / 3.0;
                let (y0, y1) = (
                    wall + rise * k as f32 / 3.0,
                    wall + rise * (k + 1) as f32 / 3.0,
                );
                let inset = dd / 2.0 * t;
                let b = if along_x {
                    [r[0] + 0.1, r[1] + inset, r[2] - 0.1, r[3] - inset]
                } else {
                    [r[0] + inset, r[1] + 0.1, r[2] - inset, r[3] - 0.1]
                };
                if b[2] - b[0] > 0.4 && b[3] - b[1] > 0.4 {
                    self.bx(b[0], y0, b[1], b[2], y1 - 0.05, b[3], &fs, 3.0);
                }
            }
            // the front garden: grass, a low fence along the street with a gap, the path
            let g = rect(s0, s1, 0.3, yard);
            self.flat(g[0], g[1], g[2], g[3], 0.172, "grass", 3.0);
            let mid = (s0 + s1) / 2.0;
            for (a0, a1) in [(s0, mid - 0.7), (mid + 0.7, s1)] {
                let fence = rect(a0, a1, 0.25, 0.35);
                self.solid(
                    fence[0],
                    KERB_HEIGHT,
                    fence[1],
                    fence[2],
                    KERB_HEIGHT + 0.9,
                    fence[3],
                    "trim5",
                    false,
                );
            }
            let path = rect(mid - 0.6, mid + 0.6, 0.3, yard);
            self.flat(path[0], path[1], path[2], path[3], 0.176, "terrazzo", 3.0);
            // a door, and a porch light over it now and then
            let door = rect(mid - 0.55, mid + 0.55, yard - 0.06, yard);
            self.bx(
                door[0],
                KERB_HEIGHT,
                door[1],
                door[2],
                KERB_HEIGHT + 2.1,
                door[3],
                "trim3",
                3.0,
            );
            if self.chance(0.45) {
                let p = at(&f, mid + 0.9, -(yard - 0.3));
                let ch = if self.chance(0.8) { STEADY } else { BUZZ };
                self.light(
                    p[0],
                    2.5,
                    p[1],
                    "#ffcf8a",
                    0.7,
                    7.0,
                    ch,
                    Lo {
                        halo: Some(1.2),
                        ..Lo::default()
                    },
                );
            }
            let fw = face_of(r[0], r[1], r[2], r[3], side);
            let lit = self.ri(0, 1);
            self.lit_windows(&fw, KERB_HEIGHT, floors, lit);
            // a tree in the back garden
            let back = deep - yard - d;
            if back > 4.5 && self.chance(0.7) {
                let p = at(&f, mid + self.rf(-1.5, 1.5), -(yard + d + back / 2.0));
                self.tree(p[0], p[1]);
            }
        }
    }

    /// A high block (D-180's stage 4 addition, the diagonal's): a tower of 10 to 24 storeys in
    /// stepped tiers over as much of the plot as its set-backs leave, clear of the block's corner.
    fn plot_high_block(&mut self, inn: [f32; 4], fr: &[&'static str], corner: [f32; 4]) {
        // (set back from its streets as a tower is, so its rubble if it is a ruin falls on its
        // plot)
        let (w, d) = (inn[2] - inn[0], inn[3] - inn[1]);
        let lot = self.set_back(inn, fr, w, d, corner);
        let floors = self.ri(10, 24);
        self.building(lot, fr, floors, floors, true);
    }

    /// A terrace (D-180's stage 4 addition): a row of narrow houses wall to wall along the plot's
    /// street, each 5 to 7 m wide and two to four storeys, its own colour and height and cornice,
    /// stood a metre or two back; small yards behind, a tree in one now and then.
    fn plot_terrace(&mut self, inn: [f32; 4], fr: &[&'static str], corner: [f32; 4]) {
        let inn = clear_of(inn, corner);
        let side = fr.first().copied().unwrap_or("-z");
        let f = face_of(inn[0], inn[1], inn[2], inn[3], side);
        let deep = if side.ends_with('z') {
            inn[3] - inn[1]
        } else {
            inn[2] - inn[0]
        };
        if f.len < 10.0 || deep < 11.0 {
            return self.plot_cluster(inn, fr, corner);
        }
        let rect = |a0: f32, a1: f32, d0: f32, d1: f32| {
            let (p, q) = (at(&f, a0, -d0), at(&f, a1, -d1));
            [
                p[0].min(q[0]),
                p[1].min(q[1]),
                p[0].max(q[0]),
                p[1].max(q[1]),
            ]
        };
        let back = self.rf(0.0, 2.0);
        let d = self.rf(9.0, 12.0).min(deep - back - 1.0);
        let base = self.ri(2, 3);
        let mut a = 0.0;
        while a < f.len - 4.0 {
            let w = self.rf(5.0, 7.0).min(f.len - a);
            if w < 4.0 {
                break;
            }
            let floors = (base + self.ri(0, 1)).min(4);
            let fi = self.ri(0, 7);
            let (fs, ts) = (format!("facade{fi}"), format!("trim{fi}"));
            let hh = KERB_HEIGHT + floors as f32 * 3.1;
            let r = rect(a, a + w, back, back + d);
            self.solid(r[0], KERB_HEIGHT, r[1], r[2], hh, r[3], &fs, true);
            self.bx(
                r[0] - 0.1,
                hh - 0.35,
                r[1] - 0.1,
                r[2] + 0.1,
                hh + 0.05,
                r[3] + 0.1,
                &ts,
                3.0,
            );
            let door = rect(a + w / 2.0 - 0.5, a + w / 2.0 + 0.5, back - 0.06, back);
            self.bx(
                door[0],
                KERB_HEIGHT,
                door[1],
                door[2],
                KERB_HEIGHT + 2.2,
                door[3],
                &ts,
                3.0,
            );
            let fw = face_of(r[0], r[1], r[2], r[3], side);
            let lit = self.ri(0, 1);
            self.lit_windows(&fw, KERB_HEIGHT, floors, lit);
            let yard = deep - back - d;
            if yard > 4.5 && self.chance(0.25) {
                let p = at(&f, a + w / 2.0, -(back + d + yard / 2.0));
                self.tree(p[0], p[1]);
            }
            a += w;
        }
    }

    /// A tower: square on the street with set-backs, or turned off it on a forecourt.
    fn plot_tower(&mut self, inn: [f32; 4], fr: &[&'static str], corner: [f32; 4]) {
        let floors = self.ri(9, 20);
        if self.chance(0.45) {
            let yaw = self.rf(0.2, 0.75) * if self.chance(0.5) { 1.0 } else { -1.0 };
            let (hw, hd) = (self.rf(6.0, 9.5), self.rf(6.0, 9.5));
            if self.chance(0.6) {
                self.plaza_ground(inn, "terrazzo");
            }
            if let Some((x, z)) = self.turned_spot(inn, corner, hw, hd, yaw) {
                self.turned(x, z, hw, hd, yaw, floors, true);
                self.forecourt(inn, corner, [x, z], (hw.max(hd) * 1.42) + 1.0);
            }
            return;
        }
        let (w, d) = (self.rf(13.0, 22.0), self.rf(13.0, 22.0));
        let lot = self.set_back(inn, fr, w, d, corner);
        self.building(lot, fr, floors, floors, true);
    }

    /// Two buildings side by side, the way between them anything from a gap to an alley.
    fn plot_pair(&mut self, inn: [f32; 4], fr: &[&'static str], corner: [f32; 4]) {
        let along_x = self.chance(0.5);
        let (a0, a1) = if along_x {
            (inn[0], inn[2])
        } else {
            (inn[1], inn[3])
        };
        let gap = *[0.0f32, 2.0, 7.0, 7.5]
            .get((self.rnd() * 4.0) as usize)
            .unwrap_or(&0.0);
        let cut = a0 + (a1 - a0 - gap) * self.rf(0.38, 0.62);
        let halves = if along_x {
            [
                [inn[0], inn[1], cut, inn[3]],
                [cut + gap, inn[1], inn[2], inn[3]],
            ]
        } else {
            [
                [inn[0], inn[1], inn[2], cut],
                [inn[0], cut + gap, inn[2], inn[3]],
            ]
        };
        let mut built: Vec<[f32; 4]> = Vec::new();
        for h in halves {
            // (each its own set-back from its streets, and clear of the corner)
            let sides: Vec<&'static str> = fr
                .iter()
                .copied()
                .filter(|s| match *s {
                    "-x" => (h[0] - inn[0]).abs() < 0.01,
                    "+x" => (h[2] - inn[2]).abs() < 0.01,
                    "-z" => (h[1] - inn[1]).abs() < 0.01,
                    _ => (h[3] - inn[3]).abs() < 0.01,
                })
                .collect();
            let mut lot = h;
            for s in &sides {
                let back = self.rf(0.0, 3.5);
                match *s {
                    "-x" => lot[0] += back,
                    "+x" => lot[2] -= back,
                    "-z" => lot[1] += back,
                    _ => lot[3] -= back,
                }
            }
            let lot = clear_of(lot, corner);
            // (a building stands a metre inside its lot: the lot is grown back to the line)
            let lot = [lot[0] - 1.0, lot[1] - 1.0, lot[2] + 1.0, lot[3] + 1.0];
            if sides.is_empty() || self.chance(0.6) {
                let lo = self.ri(3, 7);
                self.building(lot, &sides, lo, lo + 2, false);
            } else {
                self.shops(lot, &sides);
            }
            built.push([lot[0] + 1.0, lot[1] + 1.0, lot[2] - 1.0, lot[3] - 1.0]);
        }
        if gap >= alleys::ALLEY_WIDE {
            // (wide enough for a spider: an alley, its two ends the gap's on the plot's edges)
            let ends = if along_x {
                let x = cut + gap / 2.0;
                [
                    Vec3::new(x, KERB_HEIGHT, inn[1]),
                    Vec3::new(x, KERB_HEIGHT, inn[3]),
                ]
            } else {
                let z = cut + gap / 2.0;
                [
                    Vec3::new(inn[0], KERB_HEIGHT, z),
                    Vec3::new(inn[2], KERB_HEIGHT, z),
                ]
            };
            self.c.alleys.push(alleys::AlleyMark {
                ends,
                walls: built
                    .iter()
                    .map(|b| [b[0], KERB_HEIGHT, b[1], b[2], KERB_HEIGHT + 4.0, b[3]])
                    .collect(),
            });
        }
    }

    /// Two wings along the plot's streets, an L round a court behind them.
    fn plot_wings(&mut self, inn: [f32; 4], fr: &[&'static str], corner: [f32; 4]) {
        let (da, db) = (self.rf(9.0, 13.0), self.rf(9.0, 13.0));
        let floors = self.ri(4, 8);
        let back_a = self.rf(0.0, 3.0);
        let back_b = self.rf(0.0, 3.0);
        let (sa, sb) = (fr[0], fr.get(1).copied().unwrap_or(fr[0]));
        // wing A along street A, the full length; wing B along street B, from wing A's back on
        let strip = |s: &str, from: f32, depth: f32| match s {
            "-x" => [inn[0] + from, inn[1], inn[0] + from + depth, inn[3]],
            "+x" => [inn[2] - from - depth, inn[1], inn[2] - from, inn[3]],
            "-z" => [inn[0], inn[1] + from, inn[2], inn[1] + from + depth],
            _ => [inn[0], inn[3] - from - depth, inn[2], inn[3] - from],
        };
        let a = clear_of(strip(sa, back_a, da), corner);
        let mut b = strip(sb, back_b, db);
        // (wing B stops short of wing A's back by the passage the two lots' metres leave)
        match sa {
            "-x" => b[0] = b[0].max(a[2]),
            "+x" => b[2] = b[2].min(a[0]),
            "-z" => b[1] = b[1].max(a[3]),
            _ => b[3] = b[3].min(a[1]),
        }
        let b = clear_of(b, corner);
        let grow = |l: [f32; 4]| [l[0] - 1.0, l[1] - 1.0, l[2] + 1.0, l[3] + 1.0];
        self.building(grow(a), &[sa], floors, floors + 1, false);
        self.building(grow(b), &[sb], floors - 1, floors + 1, false);
        // the court behind: grass, a tree or two
        let free = court_of(inn, a, b);
        if (free[2] - free[0]).min(free[3] - free[1]) > 5.0 {
            self.flat(
                free[0] + 1.0,
                free[1] + 1.0,
                free[2] - 1.0,
                free[3] - 1.0,
                0.17,
                "grass",
                3.0,
            );
            let n = self.ri(1, 2);
            for _ in 0..n {
                let (x, z) = (
                    self.rf(free[0] + 2.5, free[2] - 2.5),
                    self.rf(free[1] + 2.5, free[3] - 2.5),
                );
                self.tree(x, z);
            }
        }
    }

    /// A slab of a building turned off the street's square on a paved plaza.
    fn plot_slab(&mut self, inn: [f32; 4], corner: [f32; 4]) {
        let floors = self.ri(4, 9);
        let yaw = self.rf(0.3, 1.25) * if self.chance(0.5) { 1.0 } else { -1.0 };
        let (hw, hd) = (self.rf(6.0, 9.0), self.rf(3.5, 5.0));
        let ground = if self.chance(0.5) {
            "terrazzo"
        } else {
            "concrete"
        };
        if self.chance(0.7) {
            self.plaza_ground(inn, ground);
        }
        if let Some((x, z)) = self.turned_spot(inn, corner, hw, hd, yaw) {
            self.turned(x, z, hw, hd, yaw, floors, false);
            self.forecourt(inn, corner, [x, z], hw.max(hd) + 1.5);
        }
    }

    /// Shops along one street, an alley behind them and a wall or a low building at its back.
    fn plot_shops(&mut self, inn: [f32; 4], fr: &[&'static str], corner: [f32; 4]) {
        let s = fr[if fr.len() > 1 && self.chance(0.5) {
            1
        } else {
            0
        }];
        let room = if s.ends_with('x') {
            inn[2] - inn[0]
        } else {
            inn[3] - inn[1]
        };
        let wide = self.rf(alleys::ALLEY_WIDE, alleys::ALLEY_WIDE + 1.5);
        // (the shops as deep as leaves the alley and its wall room)
        let depth = self.rf(11.0, 13.0).min(room - wide - 0.9);
        if depth < 8.0 {
            let lot = clear_of(inn, corner);
            self.shops(
                [lot[0] - 1.0, lot[1] - 1.0, lot[2] + 1.0, lot[3] + 1.0],
                &[s],
            );
            return;
        }
        let strip = |from: f32, d: f32| match s {
            "-x" => [inn[0] + from, inn[1], inn[0] + from + d, inn[3]],
            "+x" => [inn[2] - from - d, inn[1], inn[2] - from, inn[3]],
            "-z" => [inn[0], inn[1] + from, inn[2], inn[1] + from + d],
            _ => [inn[0], inn[3] - from - d, inn[2], inn[3] - from],
        };
        let shop = clear_of(strip(0.0, depth), corner);
        self.shops(
            [shop[0] - 1.0, shop[1] - 1.0, shop[2] + 1.0, shop[3] + 1.0],
            &[s],
        );
        let alley = strip(depth, wide);
        let back = strip(depth + wide, 1e3);
        let back = [
            back[0].max(inn[0]),
            back[1].max(inn[1]),
            back[2].min(inn[2]),
            back[3].min(inn[3]),
        ];
        let deep = (back[2] - back[0]).min(back[3] - back[1]);
        let mut walls = vec![[shop[0], KERB_HEIGHT, shop[1], shop[2], 4.0, shop[3]]];
        if deep > 7.0 && self.chance(0.6) {
            let lo = self.ri(2, 4);
            let lot = [back[0] - 1.0, back[1] - 1.0, back[2] + 1.0, back[3] + 1.0];
            self.building(lot, &[], lo, lo + 1, false);
            walls.push([back[0], KERB_HEIGHT, back[1], back[2], 4.0, back[3]]);
        } else {
            // a brick wall across the alley's far side
            let w = match s {
                "-x" => [back[0], back[1], back[0] + 0.8, back[3]],
                "+x" => [back[2] - 0.8, back[1], back[2], back[3]],
                "-z" => [back[0], back[1], back[2], back[1] + 0.8],
                _ => [back[0], back[3] - 0.8, back[2], back[3]],
            };
            self.solid(
                w[0],
                KERB_HEIGHT,
                w[1],
                w[2],
                KERB_HEIGHT + 4.4,
                w[3],
                "brick",
                false,
            );
            walls.push([w[0], KERB_HEIGHT, w[1], w[2], KERB_HEIGHT + 4.4, w[3]]);
            if deep > 4.0 {
                self.flat(
                    back[0] + 1.0,
                    back[1] + 1.0,
                    back[2] - 1.0,
                    back[3] - 1.0,
                    0.17,
                    "dirt",
                    3.0,
                );
            }
        }
        // (a barrel burning in it, now and then, along it)
        if self.chance(0.4) {
            let (x, z) = ((alley[0] + alley[2]) / 2.0, (alley[1] + alley[3]) / 2.0);
            let along = self.rf(-3.0, 3.0);
            let (x, z) = if s.ends_with('z') {
                (x + along, z)
            } else {
                (x, z + along)
            };
            self.barrel(x, z, KERB_HEIGHT);
        }
        let ends = match s {
            "-x" | "+x" => {
                let x = (alley[0] + alley[2]) / 2.0;
                [
                    Vec3::new(x, KERB_HEIGHT, alley[1]),
                    Vec3::new(x, KERB_HEIGHT, alley[3]),
                ]
            }
            _ => {
                let z = (alley[1] + alley[3]) / 2.0;
                [
                    Vec3::new(alley[0], KERB_HEIGHT, z),
                    Vec3::new(alley[2], KERB_HEIGHT, z),
                ]
            }
        };
        self.c.alleys.push(alleys::AlleyMark { ends, walls });
    }

    /// A paved plaza: a pavilion (square or turned), benches, trees, a planter or two; round a
    /// place the town keeps (the spell circle), only open paving and what stands clear of it.
    fn plot_plaza(&mut self, inn: [f32; 4], corner: [f32; 4], keep: &[Vec3]) {
        let ground = if self.chance(0.5) {
            "terrazzo"
        } else {
            "marble"
        };
        self.plaza_ground(inn, ground);
        let clear = |x: f32, z: f32, r: f32| {
            keep.iter()
                .all(|k| Vec3::new(x, 0.0, z).distance(*k) > KEEP_R + r)
                && !overlap([x - r, z - r, x + r, z + r], corner)
        };
        let (mx, mz) = ((inn[0] + inn[2]) / 2.0, (inn[1] + inn[3]) / 2.0);
        // the pavilion: four columns and a roof, lit under it
        let (px, pz) = (mx + self.rf(-3.0, 3.0), mz + self.rf(-3.0, 3.0));
        let yaw = if self.chance(0.5) {
            std::f32::consts::FRAC_PI_4
        } else {
            self.rf(0.0, 0.6)
        };
        let half = self.rf(2.6, 3.6);
        if clear(px, pz, half * 1.5) {
            let q = Quat::from_rotation_y(yaw);
            let top = KERB_HEIGHT + self.rf(3.4, 4.2);
            for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let c = Vec3::new(px, 0.0, pz) + q * Vec3::new(sx * half, 0.0, sz * half);
                self.cyl(
                    c.x,
                    KERB_HEIGHT,
                    c.z,
                    0.22,
                    top - KERB_HEIGHT,
                    8,
                    "marble",
                    true,
                );
            }
            self.rbox(
                Vec3::new(px, top + 0.2, pz),
                [half + 0.6, 0.2, half + 0.6],
                q,
                "roof",
            );
            self.light(
                px,
                top - 0.4,
                pz,
                "#ffd9a0",
                1.4,
                12.0,
                STEADY,
                Lo {
                    dir: Some([0.0, -1.0, 0.0]),
                    co: 0.2,
                    ci: 0.7,
                    halo: Some(2.5),
                    ..Lo::default()
                },
            );
        }
        // planters (concrete, waist high, a tree's soil proud of the rim)
        let n = self.ri(0, 2);
        for _ in 0..n {
            let (x, z) = (
                self.rf(inn[0] + 2.0, inn[2] - 2.0),
                self.rf(inn[1] + 2.0, inn[3] - 2.0),
            );
            if !clear(x, z, 1.4)
                || Vec3::new(x, 0.0, z).distance(Vec3::new(px, 0.0, pz)) < half * 1.5 + 2.0
            {
                continue;
            }
            self.solid(
                x - 0.9,
                KERB_HEIGHT,
                z - 0.9,
                x + 0.9,
                KERB_HEIGHT + 0.5,
                z + 0.9,
                "concrete",
                false,
            );
            self.flat(
                x - 0.75,
                z - 0.75,
                x + 0.75,
                z + 0.75,
                KERB_HEIGHT + 0.52,
                "earth",
                3.0,
            );
        }
        // benches and trees, round the edges
        let trees = self.ri(2, 4);
        for _ in 0..trees {
            let (x, z) = (
                self.rf(inn[0] + 2.0, inn[2] - 2.0),
                self.rf(inn[1] + 2.0, inn[3] - 2.0),
            );
            if clear(x, z, 1.5)
                && Vec3::new(x, 0.0, z).distance(Vec3::new(px, 0.0, pz)) > half * 1.5 + 2.0
            {
                self.tree(x, z);
            }
        }
        let benches = self.ri(1, 3);
        for _ in 0..benches {
            let (x, z) = (
                self.rf(inn[0] + 2.0, inn[2] - 2.0),
                self.rf(inn[1] + 2.0, inn[3] - 2.0),
            );
            if !clear(x, z, 1.5)
                || Vec3::new(x, 0.0, z).distance(Vec3::new(px, 0.0, pz)) < half * 1.5 + 1.5
            {
                continue;
            }
            let start = self.mark();
            let rot = Quat::from_rotation_y(self.rf(0.0, std::f32::consts::TAU));
            self.place("bench", Vec3::new(x, KERB_HEIGHT, z), rot, &[], None, None);
            self.thing(start, Thing::Bench, None);
        }
    }

    /// A cluster: a footprint cut into two to four pieces standing wall to wall, each its own
    /// height, so the plot's skyline steps; set back from the streets by a few metres, sometimes a
    /// small court left open in it.
    fn plot_cluster(&mut self, inn: [f32; 4], fr: &[&'static str], corner: [f32; 4]) {
        let (w, d) = (
            self.rf(0.7, 1.0) * (inn[2] - inn[0]),
            self.rf(0.7, 1.0) * (inn[3] - inn[1]),
        );
        let lot = self.set_back(inn, fr, w, d, corner);
        let foot = [lot[0] + 1.0, lot[1] + 1.0, lot[2] - 1.0, lot[3] - 1.0];
        let mut pieces = vec![foot];
        let cuts = self.ri(1, 3);
        for _ in 0..cuts {
            // (the biggest piece cut across its longer way)
            let i = (0..pieces.len())
                .max_by(|&a, &b| {
                    let s = |r: [f32; 4]| (r[2] - r[0]) * (r[3] - r[1]);
                    s(pieces[a]).total_cmp(&s(pieces[b]))
                })
                .unwrap();
            let r = pieces.remove(i);
            let (w, d) = (r[2] - r[0], r[3] - r[1]);
            if w.max(d) < 10.0 {
                pieces.push(r);
                break;
            }
            if w >= d {
                let x = r[0] + w * self.rf(0.35, 0.65);
                pieces.push([r[0], r[1], x, r[3]]);
                pieces.push([x, r[1], r[2], r[3]]);
            } else {
                let z = r[1] + d * self.rf(0.35, 0.65);
                pieces.push([r[0], r[1], r[2], z]);
                pieces.push([r[0], z, r[2], r[3]]);
            }
        }
        let fi = self.ri(0, 7);
        let court = (pieces.len() >= 3 && self.chance(0.3))
            .then(|| self.ri(0, pieces.len() as i32 - 1) as usize);
        let tall = self.ri(0, pieces.len() as i32 - 1) as usize;
        for (i, p) in pieces.iter().enumerate() {
            if Some(i) == court {
                self.flat(p[0], p[1], p[2], p[3], 0.17, "terrazzo", 3.0);
                let (x, z) = ((p[0] + p[2]) / 2.0, (p[1] + p[3]) / 2.0);
                if (p[2] - p[0]).min(p[3] - p[1]) > 5.0 {
                    self.tree(x, z);
                }
                continue;
            }
            // (one of them taller, the rest low to middling)
            let floors = if i == tall {
                self.ri(7, 15)
            } else {
                self.ri(2, 7)
            };
            let sides: Vec<&'static str> = fr
                .iter()
                .copied()
                .filter(|s| match *s {
                    "-x" => (p[0] - foot[0]).abs() < 0.01,
                    "+x" => (p[2] - foot[2]).abs() < 0.01,
                    "-z" => (p[1] - foot[1]).abs() < 0.01,
                    _ => (p[3] - foot[3]).abs() < 0.01,
                })
                .collect();
            let f = if self.chance(0.7) { fi } else { self.ri(0, 7) };
            self.piece(*p, floors, f, &sides);
        }
    }

    /// One piece of a cluster: a box `floors` storeys tall on the slab, a cornice round its top, a
    /// few lit windows on its street faces, what stands on its roof.
    fn piece(&mut self, r: [f32; 4], floors: i32, fi: i32, fr: &[&'static str]) {
        let hh = KERB_HEIGHT + floors as f32 * 3.2;
        let (fs, ts) = (format!("facade{fi}"), format!("trim{fi}"));
        self.solid(r[0], KERB_HEIGHT, r[1], r[2], hh, r[3], &fs, true);
        self.bx(
            r[0] - 0.12,
            hh - 0.4,
            r[1] - 0.12,
            r[2] + 0.12,
            hh - 0.02,
            r[3] + 0.12,
            &ts,
            3.0,
        );
        for side in fr {
            let f = face_of(r[0], r[1], r[2], r[3], side);
            let n = self.ri(0, 2);
            self.lit_windows(&f, KERB_HEIGHT, floors, n);
        }
        if (r[2] - r[0]).min(r[3] - r[1]) > 5.0 && self.chance(0.6) {
            self.roof_stuff(r[0], r[1], r[2], r[3], hh, floors >= 10);
        }
    }

    /// The plot's ground paved (a flat a few centimetres over the block's slab).
    fn plaza_ground(&mut self, inn: [f32; 4], s: &str) {
        self.flat(inn[0], inn[1], inn[2], inn[3], 0.17, s, 3.0);
    }

    /// Where a box `hw` by `hd` turned `yaw` stands in `inn` clear of `corner` (its middle), if
    /// anywhere: a few tries from a place drawn toward the middle.
    fn turned_spot(
        &mut self,
        inn: [f32; 4],
        corner: [f32; 4],
        hw: f32,
        hd: f32,
        yaw: f32,
    ) -> Option<(f32, f32)> {
        let (c, s) = (yaw.cos().abs(), yaw.sin().abs());
        let (ex, ez) = (c * hw + s * hd, s * hw + c * hd);
        for _ in 0..12 {
            let (lx, hx) = (inn[0] + ex, inn[2] - ex);
            let (lz, hz) = (inn[1] + ez, inn[3] - ez);
            if lx > hx || lz > hz {
                return None;
            }
            let (x, z) = (self.rf(lx, hx), self.rf(lz, hz));
            if !overlap([x - ex, z - ez, x + ex, z + ez], corner) {
                return Some((x, z));
            }
        }
        None
    }

    /// A lot for a building `w` by `d` set back from the plot's streets by a few metres each (one
    /// of them far enough that the block's corner stays clear), grown by the metre a building
    /// stands inside its lot.
    fn set_back(
        &mut self,
        inn: [f32; 4],
        fr: &[&'static str],
        w: f32,
        d: f32,
        corner: [f32; 4],
    ) -> [f32; 4] {
        let w = w.min(inn[2] - inn[0]);
        let d = d.min(inn[3] - inn[1]);
        let (mut bx, mut bz) = (self.rf(0.0, 5.0), self.rf(0.0, 5.0));
        if bx < CORNER_KEEP && bz < CORNER_KEEP {
            if self.chance(0.5) {
                bx = CORNER_KEEP;
            } else {
                bz = CORNER_KEEP;
            }
        }
        let (x0, x1) = if fr.contains(&"-x") {
            let x0 = (inn[0] + bx).min(inn[2] - w);
            (x0, x0 + w)
        } else {
            let x1 = (inn[2] - bx).max(inn[0] + w);
            (x1 - w, x1)
        };
        let (z0, z1) = if fr.contains(&"-z") {
            let z0 = (inn[1] + bz).min(inn[3] - d);
            (z0, z0 + d)
        } else {
            let z1 = (inn[3] - bz).max(inn[1] + d);
            (z1 - d, z1)
        };
        let b = clear_of([x0, z0, x1, z1], corner);
        [b[0] - 1.0, b[1] - 1.0, b[2] + 1.0, b[3] + 1.0]
    }

    /// Benches and a tree or two on the paving about a turned building (its middle `m`, `r` its
    /// reach), clear of the block's corner.
    fn forecourt(&mut self, inn: [f32; 4], corner: [f32; 4], m: [f32; 2], r: f32) {
        let n = self.ri(1, 3);
        for i in 0..n {
            let (x, z) = (
                self.rf(inn[0] + 1.5, inn[2] - 1.5),
                self.rf(inn[1] + 1.5, inn[3] - 1.5),
            );
            if Vec3::new(x - m[0], 0.0, z - m[1]).length() < r + 1.5
                || overlap([x - 1.5, z - 1.5, x + 1.5, z + 1.5], corner)
            {
                continue;
            }
            if i % 2 == 0 {
                self.tree(x, z);
            } else {
                let start = self.mark();
                let rot = Quat::from_rotation_y(self.rf(0.0, std::f32::consts::TAU));
                self.place("bench", Vec3::new(x, KERB_HEIGHT, z), rot, &[], None, None);
                self.thing(start, Thing::Bench, None);
            }
        }
    }

    /// A building turned `yaw` off the street's square: its middle (x, z) on the block's slab, half
    /// `hw` by `hd`, `floors` storeys (a tower in three stepped tiers), its trims, a few lit
    /// windows, what stands on its roof.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn turned(
        &mut self,
        x: f32,
        z: f32,
        hw: f32,
        hd: f32,
        yaw: f32,
        floors: i32,
        tower: bool,
    ) {
        let q = Quat::from_rotation_y(yaw);
        let base = KERB_HEIGHT;
        let top = base + floors as f32 * 3.2;
        let fi = self.ri(0, 7);
        let (fs, ts) = (format!("facade{fi}"), format!("trim{fi}"));
        let mut tiers: Vec<(f32, f32, f32, f32)> = Vec::new();
        if tower && hw.min(hd) > 6.0 {
            let h1 = base + (floors as f32 * self.rf(0.4, 0.55)).floor() * 3.2;
            let h2 = base + (floors as f32 * self.rf(0.7, 0.85)).floor() * 3.2;
            tiers.push((hw, hd, base, h1));
            tiers.push((hw - 2.0, hd - 2.0, h1, h2));
            tiers.push((hw - 4.0, hd - 4.0, h2, top));
        } else {
            tiers.push((hw, hd, base, top));
        }
        for &(w, d, y0, y1) in &tiers {
            if y1 - y0 < 0.5 {
                continue;
            }
            self.rbox(
                Vec3::new(x, (y0 + y1) / 2.0, z),
                [w, (y1 - y0) / 2.0, d],
                q,
                &fs,
            );
            let every = if tower { 2 } else { 1 };
            let mut f = every;
            loop {
                let y = base + f as f32 * 3.2;
                f += every;
                if y <= y0 + 0.5 {
                    continue;
                }
                if y >= y1 - 0.4 {
                    break;
                }
                self.rbox(Vec3::new(x, y, z), [w + 0.14, 0.15, d + 0.14], q, &ts);
            }
        }
        // a few lit windows on its faces
        let (w0, d0) = (tiers[0].0, tiers[0].1);
        let lit_floors = ((tiers[0].3 - base) / 3.2).floor() as i32;
        let n = self.ri(1, if tower { 4 } else { 3 });
        for _ in 0..n {
            if self.windows >= 46 || lit_floors < 2 {
                break;
            }
            let side = self.ri(0, 3);
            let (nl, ul, half_n, half_u) = match side {
                0 => (Vec3::X, Vec3::Z, w0, d0),
                1 => (Vec3::NEG_X, Vec3::Z, w0, d0),
                2 => (Vec3::Z, Vec3::X, d0, w0),
                _ => (Vec3::NEG_Z, Vec3::X, d0, w0),
            };
            if half_u < 2.5 {
                continue;
            }
            let (n, u) = (q * nl, q * ul);
            let a = self.rf(-half_u + 1.5, half_u - 1.5);
            let fl = self.ri(0, lit_floors - 1);
            let y = base + fl as f32 * 3.2 + 1.7;
            let r = self.rnd();
            let (color, ch, i) = if r < 0.6 {
                ("#ffbd6a", STEADY, 0.8)
            } else if r < 0.85 {
                ("#7fb4ff", BUZZ, 0.7)
            } else {
                ("#d6ffe6", STEADY, 0.7)
            };
            let c = Vec3::new(x, y, z) + n * (half_n + 0.05) + u * a;
            self.e_quad(ch, c.into(), (u * 0.6).into(), [0.0, 0.7, 0.0], color);
            let l = c + n * 0.65;
            self.light(
                l.x,
                y,
                l.z,
                color,
                i,
                9.0,
                ch,
                Lo {
                    halo: Some(1.8),
                    ..Lo::default()
                },
            );
            self.windows += 1;
        }
        // its roof: boxes, and a mast with its red lamp on a tower
        let (tw, td, _, ty) = *tiers.last().unwrap();
        let boxes = self.ri(1, 2);
        for _ in 0..boxes {
            let o = q * Vec3::new(
                self.rf(-tw + 1.5, tw - 1.5),
                0.0,
                self.rf(-td + 1.5, td - 1.5),
            );
            let h = self.rf(0.8, 1.4);
            let start = self.mark();
            self.place(
                "roof-box",
                Vec3::new(x + o.x, ty, z + o.z),
                q,
                &[("height", h)],
                None,
                None,
            );
            self.thing(start, Thing::RoofBox, None);
        }
        if tower {
            let h = self.rf(5.0, 9.0);
            let start = self.mark();
            self.place(
                "mast",
                Vec3::new(x, ty, z),
                Quat::IDENTITY,
                &[("height", h)],
                None,
                None,
            );
            self.e_box(
                BLINK,
                x - 0.22,
                ty + h,
                z - 0.22,
                x + 0.22,
                ty + h + 0.36,
                z + 0.22,
                "#ff2020",
            );
            self.light(
                x,
                ty + h + 0.6,
                z,
                "#ff2020",
                0.9,
                12.0,
                BLINK,
                Lo {
                    halo: Some(3.2),
                    ..Lo::default()
                },
            );
            self.thing(start, Thing::Mast, Some(Vec3::new(x, ty, z)));
        }
    }
}

/// `r` shrunk on the side that keeps it clear of `corner` (the least taken off), if it overlaps.
fn clear_of(r: [f32; 4], corner: [f32; 4]) -> [f32; 4] {
    if !overlap(r, corner) {
        return r;
    }
    let mut best = r;
    let mut least = f32::MAX;
    for k in 0..4 {
        let mut t = r;
        match k {
            0 => t[0] = corner[2],
            1 => t[2] = corner[0],
            2 => t[1] = corner[3],
            _ => t[3] = corner[1],
        }
        if t[2] - t[0] < 3.0 || t[3] - t[1] < 3.0 {
            continue;
        }
        let lost = (r[2] - r[0]) * (r[3] - r[1]) - (t[2] - t[0]) * (t[3] - t[1]);
        if lost < least {
            least = lost;
            best = t;
        }
    }
    best
}

/// The plot's inside with the block's corner kept: the inside shrunk away from the corner on the
/// street side that loses least (a car park, a park or a ruin fills a rect).
fn cut_corner(inn: [f32; 4], corner: [f32; 4], _fr: &[&'static str]) -> [f32; 4] {
    clear_of(inn, corner)
}

/// The court the two wings `a` and `b` leave in `inn`: the largest rect of it neither wing covers.
fn court_of(inn: [f32; 4], a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let mut best = [0.0; 4];
    let mut most = 0.0;
    let xs = [inn[0], inn[2], a[0], a[2], b[0], b[2]];
    let zs = [inn[1], inn[3], a[1], a[3], b[1], b[3]];
    for &x0 in &xs {
        for &x1 in &xs {
            for &z0 in &zs {
                for &z1 in &zs {
                    let r = [x0, z0, x1, z1];
                    if x1 - x0 < 1.0 || z1 - z0 < 1.0 {
                        continue;
                    }
                    if r[0] < inn[0] - 0.01
                        || r[2] > inn[2] + 0.01
                        || r[1] < inn[1] - 0.01
                        || r[3] > inn[3] + 0.01
                    {
                        continue;
                    }
                    if overlap(r, a) || overlap(r, b) {
                        continue;
                    }
                    let area = (x1 - x0) * (z1 - z0);
                    if area > most {
                        most = area;
                        best = r;
                    }
                }
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box's footprint, if it stands over the slab (what a plot's own town stands on it).
    fn standing(p: &Part) -> Option<[f32; 4]> {
        match p {
            Part::Box { b, .. } if b[4] > 0.25 => Some([b[0], b[2], b[3], b[5]]),
            Part::Rbox { c, h, q, .. } if c[1] + h[1] > 0.25 => {
                let m = glam::Mat3::from_quat(Quat::from_xyzw(q[0], q[1], q[2], q[3]));
                let e = Vec3::new(
                    m.x_axis.x.abs() * h[0] + m.y_axis.x.abs() * h[1] + m.z_axis.x.abs() * h[2],
                    0.0,
                    m.x_axis.z.abs() * h[0] + m.y_axis.z.abs() * h[1] + m.z_axis.z.abs() * h[2],
                );
                Some([c[0] - e.x, c[2] - e.z, c[0] + e.x, c[2] + e.z])
            }
            Part::Cyl { x, z, r, y, h, .. } if y + h > 0.25 => Some([x - r, z - r, x + r, z + r]),
            _ => None,
        }
    }

    /// D-176: the town's plots are its seven generated blocks' quarters, each about 30 m a side (the
    /// cut a little off the block's middle) with two sides on a street; every lot as generated is marked, lies in its block, and the lots of a
    /// block cover it; what each lot placed is marked as its own.
    #[test]
    fn the_town_is_28_plots_and_its_lots_are_marked() {
        for seed in [1987, 7] {
            let c = generate(seed);
            let ps = plots(&c);
            assert_eq!(c.gen_blocks.len(), 7, "seed {seed}");
            assert_eq!(ps.len(), 28);
            let (lo, hi) = (
                2.0 * PLOT * (0.5 - CUT) - 0.5,
                2.0 * PLOT * (0.5 + CUT) + 0.5,
            );
            let mut sizes = Vec::new();
            for (k, p) in ps.iter().enumerate() {
                let (w, d) = (p[2] - p[0], p[3] - p[1]);
                assert!(w > lo && w < hi && d > lo && d < hi, "plot {k}: {w} by {d}");
                sizes.push(w * d);
                // (a block's four cover it)
                let b = block_of(&c, k);
                assert!(p[0] >= b[0] && p[2] <= b[2] && p[1] >= b[1] && p[3] <= b[3]);
                assert_eq!(fronts(*p, block_of(&c, k)).len(), 2, "plot {k}");
                // (not the court house's block nor the middle block)
                assert!(!overlap(*p, PLACES_BLOCK) && !overlap(*p, CAR_LOT));
            }
            let total: f32 = sizes.iter().sum();
            assert!(
                (total - 7.0 * 3600.0).abs() < 1.0,
                "the plots cover the blocks: {total}"
            );
            println!(
                "TOWN seed {seed}: plots from {:.0} to {:.0} m²",
                sizes.iter().copied().fold(f32::MAX, f32::min),
                sizes.iter().copied().fold(0.0, f32::max)
            );
            let mut area = 0.0;
            for (i, l) in c.lots.iter().enumerate() {
                let b = l.block;
                assert!(
                    l.rect[0] >= b[0] - 0.01 && l.rect[2] <= b[2] + 0.01,
                    "lot {i}"
                );
                assert!(l.made.parts.0 <= l.made.parts.1);
                if i > 0 {
                    assert!(
                        c.lots[i - 1].made.parts.1 <= l.made.parts.0,
                        "lots' parts overlap"
                    );
                }
                area += (l.rect[2] - l.rect[0]) * (l.rect[3] - l.rect[1]);
            }
            assert!(
                (area - 7.0 * 3600.0).abs() < 1.0,
                "the lots cover the blocks: {area}"
            );
            // every thing, car and barrel a lot placed is marked as that lot's, and stands on it
            let marked = c
                .things
                .iter()
                .filter_map(|t| match t.owner {
                    Some(Owner::Lot(i)) => Some((i as usize, t.made.parts.0)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert!(!marked.is_empty());
            for (i, at) in marked {
                let m = &c.lots[i].made;
                assert!(
                    at >= m.parts.0 && at <= m.parts.1,
                    "a thing outside its lot's run"
                );
            }
            let cars = c.cars.iter().filter(|k| k.owner.is_some()).count();
            println!(
                "TOWN seed {seed}: {} lots, {} lot things, {cars} lot cars, {} barrels on lots",
                c.lots.len(),
                c.things.iter().filter(|t| t.owner.is_some()).count(),
                c.barrels.iter().filter(|b| b.owner.is_some()).count()
            );
        }
    }

    /// D-176: the plan re-makes two plots a day, the longest unchanged first, so every plot is
    /// new on day 14 and the first ones go again on day 15; a plot that cannot change waits and
    /// goes first the next day; a pinned plot never goes.
    #[test]
    fn the_town_turns_over_in_14_days() {
        let mut p = Plan::new(1987, 28);
        let mut seen = std::collections::BTreeSet::new();
        let mut first = Vec::new();
        for day in 1..=14 {
            let changed = p.step(|_| true);
            assert_eq!(changed.len(), PER_DAY, "day {day}");
            for k in &changed {
                assert!(seen.insert(*k), "plot {k} twice in the first fortnight");
                assert_eq!(p.plots[*k].since, day);
                assert_ne!(p.plots[*k].seed, 0);
            }
            if day == 1 {
                first = changed;
            }
        }
        assert_eq!(seen.len(), 28);
        let mut again = p.step(|_| true);
        again.sort();
        first.sort();
        assert_eq!(again, first, "day 15 turns the first again");
        assert_eq!(p, Plan::after(1987, 28, 15));
        // (another town's order is another)
        assert_ne!(
            Plan::after(7, 28, 1).order(),
            Plan::after(1987, 28, 1).order()
        );
        // a plot held one day goes first the next
        let mut q = Plan::after(1987, 28, 3);
        let due = q.order()[0];
        let changed = q.step(|k| k != due);
        assert!(!changed.contains(&due) && changed.len() == PER_DAY);
        assert_eq!(q.order()[0], due);
        assert!(q.step(|_| true).contains(&due));
        // a pinned plot is skipped every day
        let mut r = Plan::new(1987, 28);
        r.pinned.push(r.order()[0]);
        for _ in 0..30 {
            r.step(|_| true);
        }
        assert_eq!(r.plots[r.pinned[0]].seed, 0);
        // kept and read back the same
        let text = serde_json::to_string(&q).unwrap();
        assert_eq!(serde_json::from_str::<Plan>(&text).unwrap(), q);
    }

    /// D-176: what a plot re-made stands stays on it: every solid over the slab inside its quarter,
    /// a metre in from the street, clear of the block's corner (the signal's); its things on it;
    /// its alleys a spider's width; the same seed gives the same plot. Over 28 plots × 12 seeds,
    /// every kind comes up.
    #[test]
    fn a_town_plot_stands_on_its_plot() {
        let mut kinds = [0usize; KINDS.len()];
        let mut turned = 0;
        // (the grid's plots drawn as the grid draws them, then as the quarter and the diagonal draw
        // theirs, so their kinds stand on the same plots under the same checks, D-180's stage 4
        // addition)
        for layout in [
            layouts::Layout::Grid,
            layouts::Layout::Quarter,
            layouts::Layout::Diagonal,
        ] {
            let mut c = generate(1987);
            c.layout = layout;
            let ps = plots(&c);
            for (k, r) in ps.iter().enumerate() {
                let blk = block_of(&c, k);
                for s in 1..=12u32 {
                    let seed = Plan::seed_for(1987, s, k);
                    let mut f = plot_town(&c, k, seed);
                    // (as the quarter and the diagonal draw: only their own kinds checked here, the
                    // grid's checked as the grid draws them)
                    if layout != layouts::Layout::Grid && f.plot_kind.unwrap() < 10 {
                        continue;
                    }
                    kinds[f.plot_kind.unwrap()] += 1;
                    for t in &f.things {
                        assert_eq!(t.owner, Some(Owner::Plot(k as u16)));
                    }
                    // (what stands still: the things lifted out, as the game does)
                    let props = take_props(&mut f);
                    assert!(
                        props
                            .things
                            .iter()
                            .all(|t| t.owner == Some(Owner::Plot(k as u16)))
                    );
                    let grown = [r[0] - 0.05, r[1] - 0.05, r[2] + 0.05, r[3] + 0.05];
                    for p in &f.parts {
                        let Some(fp) = standing(p) else { continue };
                        assert!(
                            fp[0] >= grown[0]
                                && fp[2] <= grown[2]
                                && fp[1] >= grown[1]
                                && fp[3] <= grown[3],
                            "plot {k} seed {seed} ({}): a part out of its plot {fp:?} {r:?}",
                            kind_name(f.plot_kind.unwrap())
                        );
                        // (a metre in from the streets, as the town's buildings stand)
                        for side in fronts(*r, blk) {
                            let ok = match side {
                                "-x" => fp[0] >= blk[0] + 0.85,
                                "+x" => fp[2] <= blk[2] - 0.85,
                                "-z" => fp[1] >= blk[1] + 0.85,
                                _ => fp[3] <= blk[3] - 0.85,
                            };
                            assert!(
                                ok,
                                "plot {k} seed {seed} ({}): a part on the sidewalk {fp:?} {r:?} {blk:?}",
                                kind_name(f.plot_kind.unwrap())
                            );
                        }
                        if matches!(p, Part::Rbox { q, .. } if q[1].abs() > 0.05 && q[1].abs() < 0.70)
                        {
                            turned += 1;
                        }
                    }
                    for a in &f.alleys {
                        for e in a.ends {
                            assert!(inside(grown, e.x, e.z), "plot {k}: an alley's end off it");
                        }
                    }
                    let mut again = plot_town(&c, k, seed);
                    take_props(&mut again);
                    assert_eq!(
                        serde_json::to_string(&again.parts).unwrap(),
                        serde_json::to_string(&f.parts).unwrap()
                    );
                }
            }
        }
        println!(
            "TOWN KINDS {:?}, turned boxes {turned}",
            KINDS.iter().map(|k| k.0).zip(kinds).collect::<Vec<_>>()
        );
        assert!(kinds.iter().all(|&n| n > 0), "every kind comes up");
        assert!(turned > 0);
    }
}
