//! Flat tyres (D-165; the owner, 2026-11-12: "i'm thinking a fun addition might be flat tires -
//! caused by bullets or melee to tires - maaaybe some debris but certainly not all debris / auto
//! shops can fix flat tires, but also getting out of your car and holding E on the tire for 10s
//! should fix it too").
//!
//! - **What punctures.** A round (`round_path`, as a robot is met: the tyre's own cylinder, the
//!   wheel as Jolt has it now, nearer than whatever else the ray meets) and the sword's blade
//!   (each point's sweep since the last tick, as it meets the world) puncture a whole tyre at once.
//!   Of the debris, only the glass a car's window leaves on the road when it breaks (`Glass`, a
//!   patch where it fell); a torn-off metal panel (`sharp_panel`: not a seat, a lamp, glass or a
//!   rubber bumper) only if `METAL_CHANCE` is raised from 0. A tyre rolling onto one at
//!   `SHARP_FROM` m/s or more is a pass, and a pass punctures it at `GLASS_CHANCE` (times the
//!   world's `tyre_debris`), once a pass however long it stays on it. Crates, barrels, the dead, zombie
//!   parts and soft things never do.
//! - **What a flat is.** Jolt's wheel made a flat tyre (`gmat::vehicle::Built::set_tyre`): a
//!   smaller rolling radius (the corner sits that much lower), much less grip and much more rolling
//!   resistance; the pull to its side is what those do. A flat at speed whose sideways load passes
//!   `RIM_SIDE` of the weight on it `RIM_TICKS` ticks running comes off its rim.
//! - **Fixing.** The repair bay's rebuild (D-36, D-44: a flat is wear); or on foot, looking at a
//!   flat (E's look, D-115) and holding E `FIX_SECS` without moving `FIX_STRAY` from where you
//!   started; letting go, looking away or moving off cancels. Any car's. A vehicle a robot drives
//!   (D-154) pulls over by itself, stops, and its robot fixes it in `ROBOT_FIX_SECS`.
//! - **What players see.** The snapshot's flats section (`flats_sent`, after the robots'), a
//!   `puncture` event (a bang and a puff where it went), a `tyre_fixed` one, the glass's patches in
//!   the welcome and as `glass` events.

use super::*;
use gmat::vehicle::TyreState;

/// Holding E on a flat this long fixes it (s); moving this far from where you started cancels (m).
pub(crate) const FIX_SECS: f32 = 10.0;
pub(crate) const FIX_STRAY: f32 = 0.5;
/// A robot's fix, from when its car stands still (s); still is under this (m/s).
pub(crate) const ROBOT_FIX_SECS: f32 = 10.0;
const ROBOT_STILL: f32 = 0.4;
/// A tyre rolling over sharp debris at this or faster is a pass (m/s).
pub(crate) const SHARP_FROM: f32 = 2.0;
/// A pass's chance of a puncture: a patch of broken glass, a torn metal panel. Torn metal at 0.2
/// punctured the dually's own tyres 40 times in its plow street's 33 runs, and it cleared 29 of
/// them where it cleared 32 without (D-165): torn metal punctures nothing unless the owner asks
/// for it back.
pub(crate) const GLASS_CHANCE: f32 = 0.1;
/// A tyre off glassy ground less than this (s) and on it again is still on the same crossing, and
/// rolls no new chance (D-202's addition): four windows broken in one spot leave patches that only
/// just touch, and a tyre along their edge, its contact wandering across its width, left and came
/// back a tick or two later and rolled twice in a pass.
pub(crate) const GLASS_CLEAR: f32 = 1.0;
pub(crate) const METAL_CHANCE: f32 = 0.0;
/// A car's broken window leaves its glass in a patch this wide on the ground (m, its radius), for
/// this long (s); at most this many patches at once (the oldest goes).
pub(crate) const GLASS_R: f32 = 0.6;
pub(crate) const GLASS_LIES: f32 = 600.0;
pub(crate) const GLASS_MOST: usize = 64;
/// A flat comes off its rim at this speed or faster (m/s) when its sideways load passes this share
/// of the weight on it this many ticks running.
pub(crate) const RIM_FROM: f32 = 60.0 / 3.6;
pub(crate) const RIM_SIDE: f32 = 0.3;
pub(crate) const RIM_TICKS: u32 = 15;
/// A torn panel within this of a tyre's contact (3 cm up from the road; m past its own box) is
/// under it.
const UNDER: f32 = 0.06;

/// A patch of broken glass on the ground (D-165): its number, where (its middle on the floor), how
/// wide and the tick it fell.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Glass {
    pub(crate) id: u32,
    pub(crate) at: Vec3,
    pub(crate) r: f32,
    pub(crate) made: u64,
}

/// One player's hand on a flat (D-165): the car and wheel, the tick they began, where they stood.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fix {
    pub(crate) who: u32,
    pub(crate) slot: usize,
    pub(crate) wheel: usize,
    pub(crate) since: u64,
    pub(crate) feet: Vec3,
}

/// The game's flats between ticks (D-165).
#[derive(Default)]
pub(crate) struct Punctures {
    /// The glass lying about, and the next patch's number.
    pub(crate) glass: Vec<Glass>,
    next: u32,
    /// What each tyre is on now (car, wheel, what): a pass is rolled once, as it comes onto it.
    on: Vec<(usize, usize, u64)>,
    /// Each tyre's last tick on glassy ground (car, wheel, tick): within `GLASS_CLEAR` of it, the
    /// same crossing.
    glassy: Vec<(usize, usize, u64)>,
    /// The hands on flats.
    pub(crate) fixes: Vec<Fix>,
    /// Robot-driven cars with a flat: the tick each stood still to be fixed (none: pulling over).
    pub(crate) robot: Vec<(usize, Option<u64>)>,
    /// Each flat's ticks over its rim's sideways load running (car, wheel, ticks).
    side: Vec<(usize, usize, u32)>,
    /// Punctures so far by cause (rounds, the blade, glass, metal), and fixes by hand, by a
    /// robot: for the measures.
    pub(crate) counts: [u32; 6],
    /// The passes rolled so far, for the measures.
    pub(crate) rolls: u32,
}

/// Where a ray from `o` along `d` (not unit; its length the reach) first meets a cylinder (middle
/// `c`, unit axis `a`, radius `r`, half its length `h`), as a share of `d` in 0..1.
pub(crate) fn ray_cylinder(o: Vec3, d: Vec3, c: Vec3, a: Vec3, r: f32, h: f32) -> Option<f32> {
    let m = o - c;
    let (md, dd) = (m.dot(a), d.dot(a));
    let (mp, dp) = (m - a * md, d - a * dd);
    let mut best: Option<f32> = None;
    let mut keep = |t: f32| {
        if (0.0..=1.0).contains(&t) && best.is_none_or(|b| t < b) {
            best = Some(t);
        }
    };
    // (inside it to start: met at once)
    if mp.length_squared() <= r * r && md.abs() <= h {
        return Some(0.0);
    }
    // its round face
    let qa = dp.length_squared();
    if qa > 1e-12 {
        let qb = 2.0 * mp.dot(dp);
        let qc = mp.length_squared() - r * r;
        let disc = qb * qb - 4.0 * qa * qc;
        if disc >= 0.0 {
            let s = disc.sqrt();
            for t in [(-qb - s) / (2.0 * qa), (-qb + s) / (2.0 * qa)] {
                if (md + dd * t).abs() <= h {
                    keep(t);
                }
            }
        }
    }
    // its two flat faces
    if dd.abs() > 1e-9 {
        for side in [-h, h] {
            let t = (side - md) / dd;
            if (mp + dp * t).length_squared() <= r * r {
                keep(t);
            }
        }
    }
    best
}

/// `PLAY_NO_PUNCTURES=1`: no debris punctures a tyre, for a dice comparison (a plow tearing a
/// street's cars apart rolls over their glass and their panels).
fn no_debris() -> bool {
    static NO: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *NO.get_or_init(|| std::env::var_os("PLAY_NO_PUNCTURES").is_some())
}

/// A number in 0..1 from these, the same every run (no random numbers of the game's: a pass rolled
/// changes nothing else's dice).
fn roll(tick: u64, slot: usize, wheel: usize, what: u64) -> f32 {
    let mut x = tick
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .wrapping_add((slot as u64) << 40)
        .wrapping_add((wheel as u64) << 32)
        .wrapping_add(what.wrapping_mul(0xbf58_476d_1ce4_e5b9));
    x ^= x >> 31;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 29;
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// Whether a torn panel `id` has edges that cut: metal, not a seat, a lamp, glass, a rubber or
/// plastic part, a cushion or a rider's part.
pub(crate) fn sharp_panel(id: &str) -> bool {
    const SOFT: [&str; 14] = [
        "seat",
        "lamp",
        "light",
        "glass",
        "windscreen",
        "window",
        "mirror",
        "bumper",
        "tyre",
        "tire",
        "mud",
        "cushion",
        "rider",
        "robot",
    ];
    !SOFT.iter().any(|s| id.contains(s))
}

impl Game {
    /// Whether vehicle `slot` has tyres a round, a blade or debris can puncture (D-165): Jolt's
    /// wheeled ones; not a tracked machine, nor the helicopter's hidden wheels.
    pub(crate) fn has_tyres(&self, slot: usize) -> bool {
        let v = &self.vehs[slot];
        !matches!(v.built.vehicle, Ride::Tracked(_))
            && !heli::is_heli(v.model)
            && self.world.body(v.built.chassis).is_ok()
    }

    /// Vehicle `slot`'s wheel `i` now: its middle, its axle (unit) and its radius and half width
    /// as built (a flat's carcass is still there to strike).
    pub(crate) fn wheel_now(&self, slot: usize, i: usize) -> Option<(Vec3, Vec3, f32, f32)> {
        let v = &self.vehs[slot];
        let (p, q) = match v.built.vehicle {
            Ride::Car(id) => self
                .world
                .vehicle(id)
                .ok()?
                .wheel_world_transform(i as u32)?,
            Ride::Bike(id) => self
                .world
                .vehicle(id)
                .ok()?
                .wheel_world_transform(i as u32)?,
            Ride::Tracked(_) => return None,
        };
        let (r, w) = v.file.wheel_size(i);
        let q: Quat = q.into();
        Some((Vec3::from(p), q * Vec3::Y, r, w / 2.0))
    }

    /// The first tyre a ray from `o` along `d` meets (the car, the wheel, the share of `d`), but
    /// the car `skip`'s.
    pub(crate) fn tyre_on_ray(
        &self,
        o: Vec3,
        d: Vec3,
        skip: Option<usize>,
    ) -> Option<(usize, usize, f32)> {
        let len = d.length();
        if len <= 0.0 {
            return None;
        }
        let u = d / len;
        let mut best: Option<(usize, usize, f32)> = None;
        // (the cars with tyres and where they are, once a tick while rounds fly, D-198)
        let cached = self.flight.cars();
        let all: Vec<(usize, Vec3, f32)>;
        let cars = match cached {
            Some(c) => c,
            None => {
                all = self.cars_with_tyres();
                &all
            }
        };
        for &(slot, cp, reach) in cars {
            if Some(slot) == skip {
                continue;
            }
            let v = &self.vehs[slot];
            // (a quick look first: the car nowhere near the line, none of its wheels)
            let along = (cp - o).dot(u).clamp(0.0, len);
            if (o + u * along).distance(cp) > reach {
                continue;
            }
            for i in 0..v.built.tyres.len() {
                // (a wheel knocked off is not there to strike: its loose body is, D-200)
                if v.built.tyres[i] == TyreState::Off {
                    continue;
                }
                let Some((c, a, r, h)) = self.wheel_now(slot, i) else {
                    continue;
                };
                if let Some(t) = ray_cylinder(o, d, c, a, r, h)
                    && best.is_none_or(|b| t < b.2)
                {
                    best = Some((slot, i, t));
                }
            }
        }
        best
    }

    /// Every vehicle with tyres: its slot, its chassis's place, and how far from it a tyre may be.
    pub(crate) fn cars_with_tyres(&self) -> Vec<(usize, Vec3, f32)> {
        (0..self.vehs.len())
            .filter(|&slot| self.has_tyres(slot))
            .filter_map(|slot| {
                let v = &self.vehs[slot];
                let (cp, _) = pose(&self.world, v.built.chassis)?;
                Some((slot, cp, (v.bounds.1 - v.bounds.0).length() * 0.5 + 1.5))
            })
            .collect()
    }

    /// Whether `at` is in or on vehicle `slot`'s wheel `i`'s tyre (m of slack).
    pub(crate) fn in_tyre(&self, slot: usize, i: usize, at: Vec3, slack: f32) -> bool {
        let Some((c, a, r, h)) = self.wheel_now(slot, i) else {
            return false;
        };
        let m = at - c;
        let along = m.dot(a);
        along.abs() <= h + slack && (m - a * along).length() <= r + slack
    }

    /// Vehicle `slot`'s wheel `i` punctured (D-165) by `cause` ("round", "blade", "glass",
    /// "metal") at `at`: flat if it was whole (a round or the blade on a flat does no more).
    /// Whether it went flat.
    pub(crate) fn puncture(
        &mut self,
        slot: usize,
        i: usize,
        cause: &str,
        at: Vec3,
        by: Option<u32>,
    ) -> bool {
        if !self.has_tyres(slot) || self.vehs[slot].built.tyres.get(i) != Some(&TyreState::Whole) {
            return false;
        }
        let v = &mut self.vehs[slot];
        if !v
            .built
            .set_tyre(&mut self.world, &v.file, i, TyreState::Flat)
        {
            return false;
        }
        // (it may lie asleep: woken, so it settles onto its rim)
        if let Ok(mut b) = self.world.body_mut(self.vehs[slot].built.chassis) {
            b.activate();
        }
        let n = match cause {
            "round" => 0,
            "blade" => 1,
            "glass" => 2,
            _ => 3,
        };
        self.punctures.counts[n] += 1;
        println!(
            "play: the {}'s tyre {i} punctured ({cause})",
            self.vehs[slot].model
        );
        let mut e = json!({"veh": slot, "wheel": i, "cause": cause});
        if let Some(by) = by {
            e["by"] = json!(by);
        }
        self.event("puncture", at, e);
        true
    }

    /// Vehicle `slot`'s wheel `i` whole again (D-165), by a hand (`who`) or its robot.
    pub(crate) fn fix_tyre(&mut self, slot: usize, i: usize, who: Option<u32>) -> bool {
        if self.vehs[slot]
            .built
            .tyres
            .get(i)
            .is_none_or(|t| matches!(t, TyreState::Whole | TyreState::Off))
        {
            return false;
        }
        let v = &mut self.vehs[slot];
        if !v
            .built
            .set_tyre(&mut self.world, &v.file, i, TyreState::Whole)
        {
            return false;
        }
        if let Ok(mut b) = self.world.body_mut(self.vehs[slot].built.chassis) {
            b.activate();
        }
        self.punctures.counts[if who.is_some() { 4 } else { 5 }] += 1;
        let at = self.wheel_now(slot, i).map_or(Vec3::ZERO, |w| w.0);
        println!(
            "play: the {}'s tyre {i} fixed ({})",
            self.vehs[slot].model,
            if who.is_some() {
                "by hand"
            } else {
                "by its robot"
            }
        );
        let mut e = json!({"veh": slot, "wheel": i});
        match who {
            Some(id) => e["by"] = json!(id),
            None => e["robot"] = json!(true),
        }
        self.event("tyre_fixed", at, e);
        true
    }

    /// Whether a robot drives vehicle `slot` now (D-154), seated at its wheel.
    pub(crate) fn robot_in(&self, slot: usize) -> bool {
        let chassis = self.vehs[slot].built.chassis;
        self.robots.list.iter().any(|r| {
            r.present
                && matches!(r.mount, robot::Mount::Seat { slot: s, chassis: c } if s == slot && c == chassis)
        })
    }

    /// Whether vehicle `slot` has a tyre that is flat or on its bare rim (a wheel knocked off is not
    /// a flat: no hand on it and no robot mends it, D-200).
    pub(crate) fn has_flat(&self, slot: usize) -> bool {
        self.vehs[slot]
            .built
            .tyres
            .iter()
            .any(|t| matches!(t, TyreState::Flat | TyreState::Rim))
    }

    /// A car's window broken (`windows::shatter`): its glass in a patch on the floor under it.
    pub(crate) fn glass_falls(&mut self, at: Vec3) {
        let floor = self.floor_at(at.x, at.z, at.y + 0.2);
        if !floor.is_finite() || at.y - floor > 4.0 {
            return;
        }
        let p = &mut self.punctures;
        let g = Glass {
            id: p.next,
            at: Vec3::new(at.x, floor, at.z),
            r: GLASS_R,
            made: self.tick,
        };
        p.next += 1;
        p.glass.push(g);
        if p.glass.len() > GLASS_MOST {
            let gone = p.glass.remove(0);
            self.event("glass_gone", gone.at, json!({"id": gone.id}));
        }
        self.event("glass", g.at, json!({"id": g.id, "r": g.r}));
    }

    /// The glass lying about, for the welcome: [id, x, y, z, r] each.
    pub(crate) fn glass_json(&self) -> Value {
        json!(
            self.punctures
                .glass
                .iter()
                .map(|g| json!([g.id, g.at.x, g.at.y, g.at.z, g.r]))
                .collect::<Vec<_>>()
        )
    }

    /// After each step (D-165): sharp debris under rolling tyres, flats off their rims, the hands
    /// on flats, and the glass's age.
    pub(crate) fn punctures_after(&mut self) {
        self.sharp_passes();
        self.off_rims();
        self.hands_on_flats();
        if self.tick % 60 == 0 {
            let tick = self.tick;
            let gone: Vec<Glass> = self
                .punctures
                .glass
                .iter()
                .filter(|g| (tick - g.made) as f32 * DT > GLASS_LIES)
                .copied()
                .collect();
            self.punctures
                .glass
                .retain(|g| (tick - g.made) as f32 * DT <= GLASS_LIES);
            for g in gone {
                self.event("glass_gone", g.at, json!({"id": g.id}));
            }
        }
    }

    /// Each rolling tyre's contact against the sharp debris: a pass rolls its chance once.
    fn sharp_passes(&mut self) {
        let share = self.settings.get(settings::K::TyreDebris);
        if share <= 0.0 || no_debris() {
            self.punctures.on.clear();
            return;
        }
        // the torn metal lying about: its body, its middle, turn and half sizes
        let mut metal: Vec<(u64, Vec3, Quat, Vec3)> = Vec::new();
        let any_glass = !self.punctures.glass.is_empty();
        let mut contacts: Vec<(usize, usize, Vec3)> = Vec::new();
        for slot in 0..self.vehs.len() {
            // (the trash trucks', the tow truck's and the monster trucks' tyres: never to debris)
            if !self.has_tyres(slot) || self.vehs[slot].file.wheels.debris_proof {
                continue;
            }
            let v = &self.vehs[slot];
            let speed = self
                .world
                .body(v.built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
            if speed < SHARP_FROM {
                continue;
            }
            let wheels = match v.built.vehicle {
                Ride::Car(id) => self
                    .world
                    .vehicle(id)
                    .map(|c| c.wheels())
                    .unwrap_or_default(),
                Ride::Bike(id) => self
                    .world
                    .vehicle(id)
                    .map(|c| c.wheels())
                    .unwrap_or_default(),
                Ride::Tracked(_) => Vec::new(),
            };
            for (i, w) in wheels.iter().enumerate() {
                if let Some(c) = w.contact
                    && v.built.tyres.get(i) == Some(&TyreState::Whole)
                    && w.angular_velocity.abs() * v.file.wheel_size(i).0 >= SHARP_FROM
                {
                    contacts.push((slot, i, Vec3::from(c.position)));
                }
            }
        }
        if contacts.is_empty() {
            self.punctures.on.clear();
            return;
        }
        // (each torn panel's dice keyed by its vehicle's slot and its place among the panels,
        // never its body's id, which bodies made elsewhere move along, D-160)
        for (s, v) in self.vehs.iter().enumerate().filter(|_| METAL_CHANCE > 0.0) {
            for (k, p) in v.built.panels.iter().enumerate() {
                if p.weld.is_some() || !sharp_panel(&p.id) {
                    continue;
                }
                let Some((at, rot)) = pose(&self.world, p.body) else {
                    continue;
                };
                let half = v
                    .file
                    .panels
                    .iter()
                    .find(|q| q.id == p.id)
                    .map_or(Vec3::splat(0.2), |q| Vec3::from(q.size) / 2.0);
                metal.push((((s as u64) << 16) | k as u64, at, rot, half));
            }
        }
        if metal.is_empty() && !any_glass {
            self.punctures.on.clear();
            return;
        }
        let tick = self.tick;
        let clear = (GLASS_CLEAR / DT).round() as u64;
        self.punctures
            .glassy
            .retain(|&(_, _, t)| tick.saturating_sub(t) <= clear);
        let mut now: Vec<(usize, usize, u64)> = Vec::new();
        let mut flats: Vec<(usize, usize, &'static str, Vec3)> = Vec::new();
        for &(slot, i, c) in &contacts {
            let mut under: Vec<(u64, &'static str)> = Vec::new();
            // (glassy ground is one area however many patches overlap there: one roll a tyre as
            // it comes onto it, the owner's "unless its easy to have ten shards of glass in one
            // area", D-165's addition)
            if self
                .punctures
                .glass
                .iter()
                .any(|g| (c - g.at).with_y(0.0).length() <= g.r && (c.y - g.at.y).abs() < 0.3)
            {
                under.push((1u64 << 40, "glass"));
            }
            for &(key, at, rot, half) in &metal {
                if at.distance(c) > half.length() + 0.5 {
                    continue;
                }
                // (the contact, a little up from the road, in or on it: it lies under the tyre)
                let l = rot.inverse() * (c + Vec3::Y * 0.03 - at);
                if (l.abs() - half).max(Vec3::ZERO).length() <= UNDER {
                    under.push((key, "metal"));
                }
            }
            for (key, kind) in under {
                now.push((slot, i, key));
                // (glass: one crossing of glassy ground, however its patches lie, one roll)
                if kind == "glass" {
                    let last = self
                        .punctures
                        .glassy
                        .iter_mut()
                        .find(|g| g.0 == slot && g.1 == i);
                    match last {
                        Some(g) => {
                            g.2 = tick;
                            continue;
                        }
                        None => self.punctures.glassy.push((slot, i, tick)),
                    }
                }
                if self
                    .punctures
                    .on
                    .iter()
                    .any(|&(s, w, k)| s == slot && w == i && k == key)
                {
                    continue;
                }
                let chance = if kind == "glass" {
                    GLASS_CHANCE
                } else {
                    METAL_CHANCE
                } * share;
                self.punctures.rolls += 1;
                if roll(tick, slot, i, key) < chance {
                    flats.push((slot, i, kind, c));
                }
            }
        }
        self.punctures.on = now;
        for (slot, i, kind, at) in flats {
            self.puncture(slot, i, kind, at, None);
        }
    }

    /// A flat at speed whose sideways load is past `RIM_SIDE` of its weight `RIM_TICKS` ticks
    /// running comes off its rim.
    fn off_rims(&mut self) {
        let mut seen = Vec::new();
        let mut off = Vec::new();
        for slot in 0..self.vehs.len() {
            if !self.has_tyres(slot) {
                continue;
            }
            let v = &self.vehs[slot];
            if !v.built.tyres.contains(&TyreState::Flat) {
                continue;
            }
            let speed = self
                .world
                .body(v.built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
            let wheels = match v.built.vehicle {
                Ride::Car(id) => self
                    .world
                    .vehicle(id)
                    .map(|c| c.wheels())
                    .unwrap_or_default(),
                Ride::Bike(id) => self
                    .world
                    .vehicle(id)
                    .map(|c| c.wheels())
                    .unwrap_or_default(),
                Ride::Tracked(_) => Vec::new(),
            };
            for (i, w) in wheels.iter().enumerate() {
                if v.built.tyres.get(i) != Some(&TyreState::Flat) || w.contact.is_none() {
                    continue;
                }
                let over = speed >= RIM_FROM
                    && w.suspension_lambda > 0.0
                    && w.lateral_lambda.abs() > RIM_SIDE * w.suspension_lambda;
                if !over {
                    continue;
                }
                let n = self
                    .punctures
                    .side
                    .iter()
                    .find(|s| s.0 == slot && s.1 == i)
                    .map_or(0, |s| s.2)
                    + 1;
                seen.push((slot, i, n));
                if n >= RIM_TICKS {
                    off.push((slot, i));
                }
            }
        }
        self.punctures.side = seen;
        for (slot, i) in off {
            let v = &mut self.vehs[slot];
            if v.built
                .set_tyre(&mut self.world, &v.file, i, TyreState::Rim)
            {
                let at = self.wheel_now(slot, i).map_or(Vec3::ZERO, |w| w.0);
                println!(
                    "play: the {}'s flat tyre {i} came off its rim",
                    self.vehs[slot].model
                );
                self.event("rim", at, json!({"veh": slot, "wheel": i}));
            }
        }
    }

    /// The flat tyre player `k` looks at on foot, within E's reach and not hidden (D-115's look):
    /// the car and the wheel.
    pub(crate) fn flat_looked_at(&self, k: usize) -> Option<(usize, usize, f32)> {
        if self.players.get(k)?.mode != Mode::Walk
            || !(0..self.vehs.len()).any(|s| self.has_flat(s))
        {
            return None;
        }
        let (eye, dir) = self.look_of(k)?;
        let far = usable::USE_REACH;
        let (slot, i, t) = self.tyre_on_ray(eye, dir * far, None)?;
        if !matches!(
            self.vehs[slot].built.tyres.get(i),
            Some(TyreState::Flat | TyreState::Rim)
        ) {
            return None;
        }
        // (something else nearer that is not that car's hides it)
        let hit = self
            .world
            .cast_ray(
                &oxijolt::RayCast::new(v3(eye), (dir * far).into()),
                &QueryFilter::new(),
            )
            .ok()
            .flatten();
        if let Some(h) = hit {
            let v = &self.vehs[slot];
            let own = h.body == v.built.chassis || v.by_body.contains_key(&h.body);
            if !own && h.fraction + 0.15 < t {
                return None;
            }
        }
        Some((slot, i, t * far))
    }

    /// The hands on flats, each tick: E held looking at the same flat from where you began, on
    /// foot, counts on; `FIX_SECS` of it and the tyre is whole. Anything else lets it go.
    fn hands_on_flats(&mut self) {
        let tick = self.tick;
        let mut keep: Vec<Fix> = Vec::new();
        let mut done: Vec<(usize, usize, u32)> = Vec::new();
        for k in 0..self.players.len() {
            let p = &self.players[k];
            if !p.input.eh || p.mode != Mode::Walk {
                continue;
            }
            let Some((slot, i, _)) = self.flat_looked_at(k) else {
                continue;
            };
            let Some(feet) = p.character.and_then(|c| {
                self.world
                    .character(c)
                    .ok()
                    .map(|c| Vec3::from(c.position()))
            }) else {
                continue;
            };
            let who = p.id;
            let was = self
                .punctures
                .fixes
                .iter()
                .find(|f| f.who == who && f.slot == slot && f.wheel == i)
                .filter(|f| f.feet.distance(feet) <= FIX_STRAY)
                .copied();
            let f = was.unwrap_or(Fix {
                who,
                slot,
                wheel: i,
                since: tick,
                feet,
            });
            if (tick - f.since) as f32 * DT >= FIX_SECS {
                done.push((slot, i, who));
            } else {
                keep.push(f);
            }
        }
        self.punctures.fixes = keep;
        for (slot, i, who) in done {
            self.fix_tyre(slot, i, Some(who));
        }
    }

    /// Player `k`'s hand on a flat, 0 to 1 of the way to fixing it (none: not fixing).
    pub(crate) fn fix_progress(&self, k: usize) -> Option<f32> {
        let who = self.players.get(k)?.id;
        let f = self.punctures.fixes.iter().find(|f| f.who == who)?;
        Some(((self.tick - f.since) as f32 * DT / FIX_SECS).clamp(0.0, 1.0))
    }

    /// A self-driving vehicle's command (`auto_command`) with a flat (D-165): one a robot drives
    /// pulls over to the right as it slows, stands with its hand brake on, and its robot fixes
    /// every flat on it in `ROBOT_FIX_SECS`; then it drives on as asked. One with no robot (a
    /// cybercab) limps on as asked.
    pub(crate) fn limp(&mut self, slot: usize, c: autodrive::Command) -> autodrive::Command {
        if !self.has_flat(slot) || !self.robot_in(slot) {
            self.punctures.robot.retain(|r| r.0 != slot);
            return c;
        }
        let speed = self
            .world
            .body(self.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        let tick = self.tick;
        let at = match self.punctures.robot.iter_mut().find(|r| r.0 == slot) {
            Some(r) => r,
            None => {
                self.punctures.robot.push((slot, None));
                self.punctures.robot.last_mut().expect("just pushed")
            }
        };
        if at.1.is_none() && speed < ROBOT_STILL {
            at.1 = Some(tick);
        }
        match at.1 {
            None => autodrive::Command {
                // (off the gas, braking, and over to the kerb while it rolls)
                f: if speed > 1.0 { -0.5 } else { -0.2 },
                s: if speed > 2.0 { 0.25 } else { 0.0 },
                hb: false,
                gear: None,
                crank: false,
            },
            Some(t) if (tick - t) as f32 * DT >= ROBOT_FIX_SECS => {
                for i in 0..self.vehs[slot].built.tyres.len() {
                    self.fix_tyre(slot, i, None);
                }
                self.punctures.robot.retain(|r| r.0 != slot);
                c
            }
            Some(_) => autodrive::Command {
                f: 0.0,
                s: 0.0,
                hb: true,
                gear: None,
                crank: false,
            },
        }
    }

    /// The snapshot's flats section (D-165): each vehicle with a tyre not whole, its slot, the
    /// flats' wheels and the bare rims' as bits (a wheel knocked off in both, D-200); then the
    /// section's length (u16), as the robots'.
    pub(crate) fn flats_sent(&self) -> Vec<u8> {
        let mut rows: Vec<u8> = Vec::new();
        let mut n = 0u8;
        for (slot, v) in self.vehs.iter().enumerate() {
            if n == 255 {
                break;
            }
            if !v.built.tyres.iter().any(|t| *t != TyreState::Whole)
                || self.world.body(v.built.chassis).is_err()
            {
                continue;
            }
            let mut flat = 0u16;
            let mut rim = 0u16;
            for (i, t) in v.built.tyres.iter().enumerate().take(16) {
                match t {
                    TyreState::Flat => flat |= 1 << i,
                    TyreState::Rim => rim |= 1 << i,
                    // (a wheel knocked off, D-200: both bits, which no tyre is, the hub drawn)
                    TyreState::Off => {
                        flat |= 1 << i;
                        rim |= 1 << i;
                    }
                    TyreState::Whole => {}
                }
            }
            rows.extend((slot as u16).to_le_bytes());
            rows.extend(flat.to_le_bytes());
            rows.extend(rim.to_le_bytes());
            n += 1;
        }
        let mut out = vec![n];
        out.extend(rows);
        let len = out.len() as u16;
        out.extend(len.to_le_bytes());
        out
    }

    /// For pictures (D-165): `PLAY_FLAT_DEMO=x,z,wheels[,secs[,model,heading]]` puts the listed
    /// wheels (`0+2`) of the vehicle nearest (x, z) flat `secs` s in (2 by default), once; with a
    /// model, a new one of it is set down there first (heading in degrees), at the second step.
    pub(crate) fn flat_demo(&mut self) {
        let Ok(v) = std::env::var("PLAY_FLAT_DEMO") else {
            return;
        };
        let f: Vec<&str> = v.split(',').collect();
        let secs = f.get(3).and_then(|s| s.parse::<f32>().ok()).unwrap_or(2.0);
        if self.tick == 2
            && let (Some(model), Some(x), Some(z)) = (
                f.get(4).copied(),
                f.first().and_then(|s| s.parse::<f32>().ok()),
                f.get(1).and_then(|s| s.parse::<f32>().ok()),
            )
        {
            let heading = f.get(5).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
            let model: &'static str = Box::leak(model.to_string().into_boxed_str());
            match vehicle::load(&self.root.join(vehicle::model_path(model))) {
                Ok(mut file) => {
                    tune(&mut file);
                    let floor = self.floor_at(x, z, 3.0);
                    let group = self.vehs.len() as u32 + 1;
                    let at = Vec3::new(x, floor, z);
                    if let Err(e) = self.spawn_vehicle(model, file, group, at, heading, false, None)
                    {
                        eprintln!("play: PLAY_FLAT_DEMO: {e}");
                    }
                }
                Err(e) => eprintln!("play: PLAY_FLAT_DEMO: {}", e.join("; ")),
            }
        }
        if self.tick != (secs / DT) as u64 {
            return;
        }
        let (Some(x), Some(z)) = (
            f.first().and_then(|s| s.parse::<f32>().ok()),
            f.get(1).and_then(|s| s.parse::<f32>().ok()),
        ) else {
            eprintln!("play: PLAY_FLAT_DEMO is x,z,wheels[,secs], not {v:?}");
            return;
        };
        let at = Vec3::new(x, 0.0, z);
        let Some(slot) = (0..self.vehs.len())
            .filter(|&s| self.has_tyres(s))
            .min_by(|&a, &b| {
                let d = |s: usize| {
                    self.body_at(self.vehs[s].built.chassis)
                        .with_y(0.0)
                        .distance(at)
                };
                d(a).total_cmp(&d(b))
            })
        else {
            return;
        };
        for w in f.get(2).copied().unwrap_or("0").split('+') {
            if let Ok(i) = w.parse::<usize>() {
                let c = self.wheel_now(slot, i).map_or(at, |w| w.0);
                self.puncture(slot, i, "round", c, None);
            }
        }
    }
}
