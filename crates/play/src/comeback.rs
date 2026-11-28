//! The track car, the 18-wheeler and the school bus come home (D-113; the owner: "the garage
//! needs to be able to create the tuktuk, challenger, honda, station wagon, but not the track car
//! or the 18 wheeler, but those should perhaps respawn in their place after a minute if they are
//! taken", and "garage should build the mini, but not the bus, the bus shoudl respawn like the
//! 18wheeler and track car").
//!
//! Each has a home: the track car's the floor of its lock-up garage (D-110), the rig's its place
//! in the freight yard (D-112), the bus's its bay in the car lot (D-111) and its bus stop since
//! D-131; and since D-131 the plow's in the freight yard and the showroom's two cars' on its floor
//! (`Kind::Car`, a home each), since D-132 the monster truck's on the race track's grass, and since
//! D-133 the dump truck's in the freight yard between its sheds (`Kind::Car`, `dump::make_dump`), and
//! since D-134 the helicopter's on its pad north of the town (`Kind::Car`, made last of all,
//! `heli::make_heli`), and since D-155 the stretch limo's outside the court house (`Kind::Limo`, its
//! two halves). The one at home driven
//! or pushed more than `AWAY` m from it (along the ground), or wrecked, for `AFTER` s, a fresh one
//! is made there, parked: off, in first, its hand brake on, the rig's trailer hitched, the bus's
//! doors shut. Not into anything: while anything that moves (a car, a zombie, a crate, a player)
//! stands where it would go, it waits.
//!
//! **At most `MOST` of each** (the owner's rule, asked what happens when the second one is taken):
//! when a fresh one is due and there are already two in the world, the oldest with nobody in it
//! or on it (driving, riding, standing on its floor as in the bus) is taken away as the fresh one
//! comes (its slots used again), but only with no player within `NEAR` m of it, so it never
//! vanishes before anyone's eyes; until it can be, none comes (looked at again every half second).
//! Both in use, nothing goes and nothing comes until one is left empty. A wreck of theirs is taken
//! away by the same rule when its fresh one is due, so a wreck at home does not hold the place for
//! good.
//!
//! **Erased** (D-95): the one at home comes back home as every erased vehicle does
//! (`cars_back`, the rig whole by `rig_back`), and no fresh one is made meanwhile; a taken one
//! erased does not come back, as a fresh one already stands at home.
//!
//! Nothing here makes a body at the start: the town is made as it was.

use super::*;

/// Further than this from home along the ground (m), the one at home is taken.
pub(crate) const AWAY: f32 = 5.0;
/// Taken this long (s), a fresh one is made at home.
pub(crate) const AFTER: f32 = 60.0;
/// The most of each in the world.
pub(crate) const MOST: usize = 2;
/// One is taken away only with no player within this far of it (m).
pub(crate) const NEAR: f32 = 30.0;
/// Looked at every so many ticks.
const EVERY: u64 = 30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kind {
    /// The track car (one vehicle).
    Track,
    /// The 18-wheeler: the tractor and its trailer.
    Rig,
    /// The school bus (one vehicle, its home a bus stop's kerb since D-131).
    Bus,
    /// A single car with a home of its own (D-131: the plow in the freight yard, the showroom's
    /// two; D-132: the monster truck by the race track's grid), a home each.
    Car,
    /// An e-bike, its home a rack (D-119): `ebike::RACK_AFTER` s, `ebike::RACK_MOST` of a rack's.
    Ebike,
    /// A car standing ready in the pit garage (D-156, `ready.rs`): `ready::AFTER` s, a home each,
    /// each fresh one in the next of its spot's paints.
    Ready,
    /// The stretch limo (D-155): its front half and its back half, welded, outside the court house.
    Limo,
}

impl Kind {
    /// How long one is taken before a fresh one comes (s).
    fn after(self) -> f32 {
        match self {
            Kind::Ebike => crate::ebike::RACK_AFTER,
            Kind::Ready => crate::ready::AFTER,
            _ => AFTER,
        }
    }

    /// The most of one home's in the world.
    fn most(self) -> usize {
        match self {
            Kind::Ebike => crate::ebike::RACK_MOST,
            _ => MOST,
        }
    }
}

/// One home and what belongs to it.
pub(crate) struct Comeback {
    pub(crate) kind: Kind,
    /// Its ground point and heading (degrees), as the vehicle (the tractor) was made there.
    pub(crate) at: Vec3,
    pub(crate) heading: f32,
    /// The slots of the one at home ([car], or [tractor, trailer]).
    pub(crate) home: Vec<usize>,
    /// The ones taken and still in the world, oldest first.
    pub(crate) taken: Vec<Vec<usize>>,
    /// The tick the one at home was first seen taken.
    pub(crate) away_since: Option<u64>,
    /// Fresh ones made, and the ticks a due one waited for its place to clear (for the tests).
    pub(crate) made: u32,
    pub(crate) waited: u64,
    /// Half its footprint across and along (m), as made: what must be clear.
    foot: Vec<(Vec3, Vec3)>,
    /// What a single one is made from (the track car's, the bus's and a car's: model, place,
    /// heading).
    bay: Option<city::Bay>,
    /// The paints a fresh one comes in, in turn, and how many have come (D-156: the pit garage's
    /// ready cars; none, each in its own paint).
    pub(crate) paints: Vec<String>,
    pub(crate) turn: usize,
    /// The factory's numbers a fresh one is made with (D-156's addition: the pit garage's track
    /// cars, as the owner ordered his); none, as its file has it.
    pub(crate) spec: Option<crate::factory::Spec>,
}

impl Game {
    /// What stands at home is watched from now: the track car in `slots` ([car]) or the rig
    /// ([tractor, trailer]), its home `at` (the ground point it was made at) facing `heading`.
    pub(crate) fn watch_home(&mut self, kind: Kind, slots: Vec<usize>, at: Vec3, heading: f32) {
        let model = self.vehs[slots[0]].model;
        let bay = (!matches!(kind, Kind::Rig | Kind::Limo)).then(|| city::Bay {
            model,
            name: model,
            at: [at.x, at.y, at.z],
            heading,
            spot: [at.x, at.y, at.z],
            lines: None,
        });
        // what must be clear: each vehicle's outline at its place, half sizes and middle in
        // the home's frame, a little over
        let q = Quat::from_rotation_y(heading.to_radians());
        let mut foot = Vec::new();
        for &s in &slots {
            let Some((p, _)) = pose(&self.world, self.vehs[s].built.chassis) else {
                continue;
            };
            let f = &self.vehs[s].file;
            let (mut hx, mut hz) = (f.chassis.size[0] / 2.0, f.chassis.size[2] / 2.0);
            for p in &f.panels {
                hx = hx.max(p.at[0].abs() + p.size[0] / 2.0);
                hz = hz.max(p.at[2].abs() + p.size[2] / 2.0);
            }
            let mid = q.inverse() * (p - at).with_y(0.0);
            foot.push((
                Vec3::new(mid.x, 0.0, mid.z),
                Vec3::new(hx + 0.3, 0.7, hz + 0.3),
            ));
        }
        // (an erased one comes back here, D-95)
        for &s in &slots {
            if self.homes.len() <= s {
                self.homes.resize(s + 1, None);
            }
            self.homes[s] = Some((at, heading));
        }
        // (one home of a kind, but the e-bikes' racks and the single cars', each its own, D-119,
        // D-131)
        let each = matches!(kind, Kind::Ebike | Kind::Car | Kind::Ready);
        self.comebacks
            .retain(|c| c.kind != kind || (each && c.at.distance(at) > 0.01));
        self.comebacks.push(Comeback {
            kind,
            at,
            heading,
            home: slots,
            taken: Vec::new(),
            away_since: None,
            made: 0,
            waited: 0,
            foot,
            bay,
            paints: Vec::new(),
            turn: 0,
            spec: None,
        });
    }

    /// Whether vehicle `s` stands in the world (its chassis is there).
    pub(crate) fn standing(&self, s: usize) -> bool {
        self.vehs
            .get(s)
            .is_some_and(|v| pose(&self.world, v.built.chassis).is_some())
    }

    /// Whether anyone is in vehicle `s` or on it: driving, riding, or standing on it (the bus's
    /// riders on its floor, D-111).
    pub(crate) fn occupied(&self, s: usize) -> bool {
        self.players.iter().any(|p| {
            p.mode == Mode::Drive { veh: s } || (p.mode == Mode::Walk && p.aboard == Some(s))
        }) || self.riders.iter().any(|r| r.car == seats::Car::Jolt(s))
    }

    /// Where player `k` is: on foot, or the vehicle they are in (none dead).
    pub(crate) fn player_at(&self, k: usize) -> Option<Vec3> {
        let p = &self.players[k];
        match p.mode {
            Mode::Walk => p
                .character
                .and_then(|c| self.world.character(c).ok())
                .map(|c| Vec3::from(c.position())),
            Mode::Drive { veh } => {
                pose(&self.world, self.vehs.get(veh)?.built.chassis).map(|p| p.0)
            }
            Mode::Beam { car } => Some(self.beams.get(car)?.body.frame().0),
            Mode::Ride { car } => self.car_pose(car).map(|p| p.0),
            Mode::Thrown { body, .. } | Mode::Bubble { body, .. } => {
                pose(&self.world, body).map(|p| p.0)
            }
            Mode::Dead { .. } => None,
        }
    }

    /// Whether anyone is in or on vehicles `group`.
    fn in_use(&self, group: &[usize]) -> bool {
        group.iter().any(|&s| self.occupied(s))
    }

    /// Whether a player is within `NEAR` m of one of vehicles `group`.
    fn watched(&self, group: &[usize]) -> bool {
        let at: Vec<Vec3> = group
            .iter()
            .filter(|&&s| self.standing(s))
            .map(|&s| self.body_at(self.vehs[s].built.chassis))
            .collect();
        (0..self.players.len()).any(|k| {
            self.player_at(k)
                .is_some_and(|p| at.iter().any(|a| a.distance(p) < NEAR))
        })
    }

    /// Whether home `i`'s place is clear of everything that moves (and of players on foot).
    pub(crate) fn home_clear(&self, i: usize) -> bool {
        let c = &self.comebacks[i];
        let q = Quat::from_rotation_y(c.heading.to_radians());
        let floor = self.floor_at(c.at.x, c.at.z, c.at.y + 2.0);
        for &(mid, half) in &c.foot {
            let centre = c.at.with_y(floor) + q * mid + Vec3::Y * (half.y + 0.15);
            let Ok(shape) = Shape::new_box(half.into()) else {
                return false;
            };
            let probe = oxijolt::CollideShape::new(&shape, v3(centre), q.into());
            let hits = self
                .world
                .collide_shape(&probe, &QueryFilter::new())
                .unwrap_or_default();
            if let Some(h) = hits.iter().find(|h| {
                self.world
                    .body(h.body)
                    .is_ok_and(|b| b.motion_type() != MotionType::Static)
            }) {
                if std::env::var_os("COMEBACK_TRACE").is_some() {
                    let owner = self.vehs.iter().enumerate().find(|(_, v)| {
                        v.built.chassis == h.body || v.built.panels.iter().any(|p| p.body == h.body)
                    });
                    eprintln!(
                        "COMEBACK {:?} home not clear: {:?} of {:?} at {:?}",
                        c.kind,
                        h.body,
                        owner.map(|(k, v)| (k, v.model.clone())),
                        self.world
                            .body(h.body)
                            .ok()
                            .map(|b| Vec3::from(b.position()))
                    );
                }
                return false;
            }
            // (players on foot are not bodies)
            for p in &self.players {
                let Some(feet) = p
                    .character
                    .and_then(|ch| self.world.character(ch).ok())
                    .map(|ch| Vec3::from(ch.position()))
                else {
                    continue;
                };
                let l = q.inverse() * (feet - centre);
                if l.x.abs() < half.x + 0.4 && l.z.abs() < half.z + 0.4 && l.y.abs() < 2.0 {
                    return false;
                }
            }
        }
        true
    }

    /// Each tick: the homes looked at (every `EVERY` ticks).
    pub(crate) fn comebacks(&mut self) {
        if self.tick % EVERY != 0 || self.comebacks.is_empty() {
            return;
        }
        for i in 0..self.comebacks.len() {
            self.comeback(i);
        }
    }

    fn comeback(&mut self, i: usize) {
        let tick = self.tick;
        // a taken one erased does not come back (a fresh one stands at home): its partner goes
        // with it; one gone from the world is let go
        let taken = std::mem::take(&mut self.comebacks[i].taken);
        let mut keep = Vec::new();
        for group in taken {
            let erased = group.iter().any(|s| self.gone.iter().any(|g| g.slot == *s));
            if erased {
                self.gone.retain(|g| !group.contains(&g.slot));
                for &s in &group {
                    if self.standing(s) {
                        self.despawn_vehicle(s);
                    }
                }
                continue;
            }
            if group.iter().any(|&s| self.standing(s)) {
                keep.push(group);
            }
        }
        self.comebacks[i].taken = keep;
        let c = &self.comebacks[i];
        let home = c.home.clone();
        // the one at home erased: it comes back as every erased one does (`cars_back`)
        if home.iter().any(|s| self.gone.iter().any(|g| g.slot == *s)) {
            self.comebacks[i].away_since = None;
            return;
        }
        let (at, lead) = (c.at, home[0]);
        let away = !self.standing(lead)
            || self.vehs[lead].burning
            || (self.body_at(self.vehs[lead].built.chassis) - at)
                .with_y(0.0)
                .length()
                > AWAY;
        if !away {
            self.comebacks[i].away_since = None;
            return;
        }
        let since = *self.comebacks[i].away_since.get_or_insert(tick);
        if tick < since + (self.comebacks[i].kind.after() / DT).round() as u64 {
            return;
        }
        // due: wrecks of its own that may be taken away go first (one at home would hold its
        // place for good)
        let mut groups: Vec<Vec<usize>> = self.comebacks[i].taken.clone();
        groups.push(home.clone());
        for group in &groups {
            let wreck = group
                .iter()
                .any(|&s| self.standing(s) && self.vehs[s].burning);
            if wreck && !self.in_use(group) && !self.watched(group) {
                for &s in group {
                    if self.standing(s) {
                        self.despawn_vehicle(s);
                    }
                }
            }
        }
        let still: Vec<Vec<usize>> = self.comebacks[i]
            .taken
            .iter()
            .filter(|g| g.iter().any(|&s| self.standing(s)))
            .cloned()
            .collect();
        self.comebacks[i].taken = still;
        // the one that was at home is taken now, if it still stands
        let home_stands = home.iter().any(|&s| self.standing(s));
        // the place clear, or it waits
        if !self.home_clear(i) {
            self.comebacks[i].waited += EVERY;
            return;
        }
        // at most `MOST`: the oldest nobody is in or on (the taken ones, oldest first, then the one
        // that was at home) goes as the fresh one comes, if no player is near it; else none comes
        // yet
        let mut reuse: Option<Vec<usize>> = (!home_stands).then(|| home.clone());
        let others = self.comebacks[i].taken.len() + home_stands as usize;
        let mut home_went = false;
        if others + 1 > self.comebacks[i].kind.most() {
            let mut candidates = self.comebacks[i].taken.clone();
            if home_stands {
                candidates.push(home.clone());
            }
            let Some(k) = candidates.iter().position(|g| !self.in_use(g)) else {
                return;
            };
            if self.watched(&candidates[k]) {
                return;
            }
            let group = candidates[k].clone();
            if k < self.comebacks[i].taken.len() {
                self.comebacks[i].taken.remove(k);
            } else {
                home_went = true;
            }
            for &s in &group {
                if self.standing(s) {
                    self.despawn_vehicle(s);
                }
            }
            reuse = Some(group);
        }
        if home_stands && !home_went {
            self.comebacks[i].taken.push(home.clone());
        }
        let kind = self.comebacks[i].kind;
        let heading = self.comebacks[i].heading;
        let floor = self.floor_at(at.x, at.z, at.y + 2.0);
        let made = match kind {
            Kind::Track | Kind::Bus | Kind::Car | Kind::Ready => {
                let bay = self.comebacks[i].bay.clone().expect("a single one's bay");
                let slot = reuse.map_or(self.vehs.len(), |g| g[0]);
                // (the next of its paints, D-156: red, then orange, then red again...)
                let c = &mut self.comebacks[i];
                let paint = (!c.paints.is_empty()).then(|| {
                    c.turn += 1;
                    c.paints[c.turn % c.paints.len()].clone()
                });
                // (and its numbers, D-156's addition)
                let spec = self.comebacks[i].spec;
                let made = match (paint, spec) {
                    (None, None) => self.lot_vehicle(&bay, slot),
                    (paint, spec) => self.lot_vehicle_spec(&bay, slot, paint, spec),
                };
                match made {
                    Ok(s) => {
                        if kind == Kind::Track {
                            if let Some(g) = self.garage.as_mut() {
                                g.car = Some(s);
                            }
                        } else {
                            if kind == Kind::Bus {
                                // (its doors shut)
                                self.bus_doors(s, false);
                            }
                            // (its home's, D-131)
                            let homes = self.city.homes.clone();
                            for (k, h) in homes.iter().enumerate() {
                                if k < self.home_cars.len()
                                    && Vec3::from(h.at).with_y(0.0).distance(at.with_y(0.0)) < 0.01
                                {
                                    self.home_cars[k] = Some(s);
                                }
                            }
                        }
                        Some(vec![s])
                    }
                    Err(e) => {
                        eprintln!("play: a fresh {}: {e}", bay.model);
                        None
                    }
                }
            }
            Kind::Ebike => {
                let slot = reuse.map_or(self.vehs.len(), |g| g[0]);
                match self.rack_at(at).map(|r| self.rack_bike(r, slot)) {
                    Some(Ok(s)) => Some(vec![s]),
                    Some(Err(e)) => {
                        eprintln!("play: a fresh e-bike: {e}");
                        None
                    }
                    None => None,
                }
            }
            Kind::Limo => {
                let (f, r) = match reuse {
                    Some(g) if g.len() == 2 => (g[0], g[1]),
                    _ => (self.vehs.len(), self.vehs.len() + 1),
                };
                match self.limo_into(f, r, at.with_y(floor), heading) {
                    Ok((f, r)) => {
                        // (its home's, D-155)
                        if let Some(k) = self
                            .city
                            .homes
                            .iter()
                            .position(|h| h.kind == city::HomeKind::Limo)
                            && k < self.home_cars.len()
                        {
                            self.home_cars[k] = Some(f);
                        }
                        Some(vec![f, r])
                    }
                    Err(e) => {
                        eprintln!("play: a fresh limo: {e}");
                        None
                    }
                }
            }
            Kind::Rig => match reuse {
                Some(g) if g.len() == 2 => {
                    let (t, r) = self.respawn_rig_at(g[0], g[1], at.with_y(floor), heading);
                    Some(vec![t, r])
                }
                _ => match self.spawn_rig(at.with_y(floor), heading) {
                    Ok((t, r)) => Some(vec![t, r]),
                    Err(e) => {
                        eprintln!("play: a fresh 18-wheeler: {e}");
                        None
                    }
                },
            },
        };
        let Some(slots) = made else {
            return;
        };
        for &s in &slots {
            if self.homes.len() <= s {
                self.homes.resize(s + 1, None);
            }
            self.homes[s] = Some((at, heading));
        }
        let c = &mut self.comebacks[i];
        c.home = slots.clone();
        c.away_since = None;
        c.made += 1;
        let name = match kind {
            Kind::Track => "trackcar",
            Kind::Rig => "semi",
            Kind::Bus => "bus",
            Kind::Car | Kind::Ready => self.vehs[slots[0]].model,
            Kind::Ebike => "ebike",
            Kind::Limo => crate::limo::FRONT,
        };
        println!(
            "play: a fresh {name} at home (slots {slots:?}), {} taken in the world",
            c.taken.len()
        );
        self.event("car_back", at, json!({"model": name, "slot": slots[0]}));
    }
}
