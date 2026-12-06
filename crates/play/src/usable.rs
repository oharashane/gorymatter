//! What E uses (D-115). The owner, 2026-11-06: "you should interact with the world by pressing E
//! on things you are looking at (within close range), not just standing near. / so for the bus,
//! where you are looking should determine whether to drive or use the doors".
//!
//! On foot, E acts on the first usable thing your look meets within `USE_REACH` of your eyes; if
//! it meets none, on the one it passes nearest within `USE_SLACK`; with nothing in your look, E
//! does nothing. The look is your body's (`view_of`: the eyes and the view everyone draws), and
//! anything else it meets first (a wall, a zombie, another car) hides what is behind. What it
//! finds:
//! - a car or a beam car: where the look first comes into its box decides the seat, the one
//!   nearest that point: the driver's to drive; a passenger's to ride beside someone driving
//!   (D-82), or, with nobody driving, to get in and drive; a seat that is taken, nothing;
//! - the school bus by its parts alone (D-111): its folding door's doorway opens or shuts it; its
//!   driver's seat and wheel take the wheel when nobody drives, from in the bus or at its door;
//!   its emergency door lets its latch go. Within reach of its middle its riders stand, and
//!   looking anywhere else they are never put in the seat;
//! - a gun you can take (D-66), a wand lying loose while you hold none (D-169: your sword where it
//!   fell, D-95, is one), the wand machine's button (D-169), the auto shop's terminal (D-36), a
//!   bay's painted square (D-41), a lane's board at the range (D-70), the garage door (D-110).
//!
//! Seated, the looking rules of D-96: the driver's E turns the key, or, the engine off or stalled,
//! looking at the door (more than `ignition::DOOR_FROM` to the left; a ride with no door, either
//! side) gets them out; the bus's driver looking right works its folding door; a passenger looking
//! toward their own side gets out, and looking elsewhere their E does nothing.
//!
//! What E would use is told to the page as it changes (`tell_uses`), and the page glows on that
//! (D-103's addition): one rule, the server's, so the glow and E never disagree.

use super::*;
use ignition::Run;
use seats::Car;

/// How far from your eyes E reaches along your look to where it meets a thing, m: an arm's length
/// and a step (a pistol on flat ground is taken from about as far along the ground, measured by
/// `how_far_the_look_reaches`).
pub(crate) const USE_REACH: f32 = 2.0;
/// A look that meets nothing still finds what it passes within this of, m.
pub(crate) const USE_SLACK: f32 = 0.15;
/// Something else met this much nearer than a thing hides it, m.
const HIDES: f32 = 0.3;
/// A small thing (a gun, a sword's hilt) is looked at as a box at least this big each way from
/// its middle, m.
const SMALL: f32 = 0.15;

/// What E would do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Use {
    /// Into Jolt vehicle `slot`'s driver's seat, by its driver's door (`door` none) or, nobody
    /// driving, by passenger seat `n`'s (`Some(n)`).
    Drive {
        slot: usize,
        door: Option<usize>,
    },
    /// Into beam car `car`'s driver's seat, the same.
    Beam {
        car: usize,
        door: Option<usize>,
    },
    /// Into passenger seat `n` of a car someone drives (D-82).
    Shotgun {
        car: Car,
        n: usize,
    },
    /// Jolt car `slot`'s shut door, its panel `panel` (in `built.panels`), opened (D-172): the seat
    /// behind it is got into by E again, once the door is open.
    CarDoor {
        slot: usize,
        panel: usize,
    },
    /// A bus's folding door opened or shut, on foot or from its seat.
    BusDoor(usize),
    /// A bus's wheel taken.
    BusWheel(usize),
    /// A bus's emergency door's latch let go.
    BusRear(usize),
    /// A cargo van's side door or back doors opened or shut (D-118).
    VanDoor(usize, crate::van::VanDoor),
    /// A stretch limo's riders' door opened or shut (D-155): its back half's slot and the side (0
    /// its left, 1 its right).
    LimoDoor(usize, usize),
    /// The gun lying at this place in `guns` taken.
    Gun(usize),
    /// A wand lying loose, this one in `loose` (D-169), taken while you hold none.
    Wand(usize),
    /// The wand machine's button by the hospital's doors (D-169).
    Vend,
    /// The auto shop's terminal.
    Kiosk,
    /// The dealership's terminal (D-128).
    Dealer,
    /// The race track's pit garage's terminal (D-136).
    Pits,
    /// The factory's order console by its line (D-149).
    Factory,
    /// The factory's crane's pendant (D-149).
    Crane,
    /// The race track's switches (D-136): clearing the track, starting a race.
    RaceClear,
    RaceStart,
    /// The race's lap buttons (D-136's addition): one lap less, one more.
    RaceLess,
    RaceMore,
    /// The robot race's board by the pit lane (D-173): the level picked, the race set.
    Rival,
    /// A help point on the race track's side of the sound wall (D-136's addition): to the pits.
    Help(usize),
    /// The hospital's button to the race track's pits (D-136's addition).
    HospitalPits,
    /// The car lot's bay `i`'s painted square: a fresh one in it.
    Spot(usize),
    /// The garage door opened or shut.
    Garage,
    /// A race track gate's leaves swung open or shut (D-129): gate `i`, by its leaf `l`.
    Gate(usize, usize),
    /// A door of the robots' base (D-189): a cell's (from outside) or the command tower's.
    BaseDoor(usize),
    /// A zombie source's manhole cover swung shut or open (D-140's addition).
    Cover(usize),
    /// The range's lane `i`'s board cleared.
    Lane(usize),
    /// The sun switch in the court house flipped (D-125, D-146).
    Sun,
    /// The court house's kiosk `i`: its part of the world's settings (D-146).
    Court(usize),
    /// Bolt-on station `i`'s terminal (D-158, `kits`).
    Kits(usize),
    /// Car `slot`'s tow ball, on foot: its trailer coupled or uncoupled (D-158).
    Hitch(usize),
    /// The driver's key: the engine on or off.
    Key,
    /// The driver out by the door (a ride with no door, on the side looked at).
    Out,
    /// A passenger out on their side.
    Leave,
    /// A motorbike down with its rider on it stood up again.
    StandBike,
    /// A flat tyre on foot (D-165): held, E fixes it (`puncture`); a press alone does nothing.
    Tyre {
        slot: usize,
        wheel: usize,
    },
    /// A loose wheel carried to a bare hub of its size (D-200): held, E fits it (`axle`); a press
    /// alone does nothing.
    Wheel {
        slot: usize,
        wheel: usize,
    },
}

/// The form a look is tested against: a ball (middle, radius) or a box (middle, turn, half sizes).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Form {
    Ball(Vec3, f32),
    Block(Vec3, Quat, Vec3),
}

impl Form {
    /// Where a look from `eye` along unit `dir` comes into it, m along, within `reach`; with the
    /// eye already inside, 0 and true.
    pub(crate) fn enter(self, eye: Vec3, dir: Vec3, reach: f32) -> Option<(f32, bool)> {
        match self {
            Form::Ball(c, r) => {
                let oc = eye - c;
                let cc = oc.length_squared() - r * r;
                if cc <= 0.0 {
                    return Some((0.0, true));
                }
                let b = oc.dot(dir);
                let disc = b * b - cc;
                if disc < 0.0 {
                    return None;
                }
                let t = -b - disc.sqrt();
                (0.0..=reach).contains(&t).then_some((t, false))
            }
            Form::Block(c, q, h) => {
                let inv = q.inverse();
                let o = inv * (eye - c);
                let d = inv * dir;
                let (mut lo, mut hi) = (f32::NEG_INFINITY, f32::INFINITY);
                for i in 0..3 {
                    if d[i].abs() < 1e-9 {
                        if o[i].abs() > h[i] {
                            return None;
                        }
                        continue;
                    }
                    let (a, b) = ((-h[i] - o[i]) / d[i], (h[i] - o[i]) / d[i]);
                    lo = lo.max(a.min(b));
                    hi = hi.min(a.max(b));
                }
                if hi < lo || hi < 0.0 {
                    return None;
                }
                if lo <= 0.0 {
                    return Some((0.0, true));
                }
                (lo <= reach).then_some((lo, false))
            }
        }
    }

    /// How far `p` is from it (0 inside), m.
    fn gap(self, p: Vec3) -> f32 {
        match self {
            Form::Ball(c, r) => (p.distance(c) - r).max(0.0),
            Form::Block(c, q, h) => {
                let l = q.inverse() * (p - c);
                (l.abs() - h).max(Vec3::ZERO).length()
            }
        }
    }

    /// How near the look passes it within `reach`: the gap, and how far along (the gap from a
    /// line to a convex shape changes one way then the other along it, so a narrowing search
    /// finds its least).
    pub(crate) fn nearest(self, eye: Vec3, dir: Vec3, reach: f32) -> (f32, f32) {
        let at = |t: f32| self.gap(eye + dir * t);
        let (mut a, mut b) = (0.0f32, reach);
        for _ in 0..24 {
            let (m1, m2) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
            if at(m1) <= at(m2) {
                b = m2;
            } else {
                a = m1;
            }
        }
        let t = (a + b) / 2.0;
        (at(t), t)
    }
}

/// Whose bodies may stand in front of a thing without hiding it: its own.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Owner {
    Veh(usize),
    Beam(usize),
    Body(BodyId),
    /// A thing the dead left lying in Jolt car `slot` (D-174, `crash::Aboard`): hidden by its car's
    /// glass, doors and roof, not by the chassis it lies in nor by the seats beside it.
    Aboard(BodyId, usize),
    Ground,
}

/// A look: the eyes, the way, the first body the world's ray meets (and how far), and the first
/// beam car.
struct Sight {
    eye: Vec3,
    dir: Vec3,
    first: Option<(BodyId, f32)>,
    beam: Option<(usize, f32)>,
}

/// The best found so far: the nearest thing met along the look, and the thing passed nearest.
#[derive(Default)]
struct Pick {
    hit: Option<(f32, Use)>,
    near: Option<(f32, f32, Use)>,
    /// A thing lying in a car looked at squarely (D-174): first, before the car's own uses, whose
    /// seats and doors stand nearer along any look into it.
    aboard: Option<(f32, Use)>,
}

impl Pick {
    fn aboard(&mut self, along: f32, what: Use) {
        if self.aboard.is_none_or(|h| along < h.0) {
            self.aboard = Some((along, what));
        }
    }
    fn hit(&mut self, along: f32, what: Use) {
        if self.hit.is_none_or(|h| along < h.0) {
            self.hit = Some((along, what));
        }
    }
    fn near(&mut self, gap: f32, along: f32, what: Use) {
        if self.near.is_none_or(|n| (gap, along) < (n.0, n.1)) {
            self.near = Some((gap, along, what));
        }
    }
    fn best(self) -> Option<Use> {
        self.aboard
            .map(|h| h.1)
            .or(self.hit.map(|h| h.1))
            .or(self.near.map(|n| n.2))
    }
}

/// A vehicle file's box in its chassis's frame (low and high corners): the chassis's and every
/// panel's, as built.
pub(crate) fn file_bounds(file: &VehicleFile) -> (Vec3, Vec3) {
    let h = Vec3::from(file.chassis.size) / 2.0;
    let (mut lo, mut hi) = (-h, h);
    for p in &file.panels {
        let (at, half) = (Vec3::from(p.at), Vec3::from(p.size) / 2.0);
        lo = lo.min(at - half);
        hi = hi.max(at + half);
    }
    if let Some(hull) = &file.chassis.hull {
        for q in hull {
            lo.z = lo.z.min(q[0]);
            hi.z = hi.z.max(q[0]);
        }
    }
    (lo, hi)
}

impl Game {
    /// Where player `k` looks from and which way (unit): their body's eyes and view, as everyone
    /// draws them (`view_of`). None but on foot or riding.
    pub(crate) fn look_of(&self, k: usize) -> Option<(Vec3, Vec3)> {
        let (_, sent) = self.hands_now(k);
        let (eye, turn) = self.view_of(k, sent)?;
        Some((eye, (turn * Vec3::NEG_Z).normalize()))
    }

    /// What E would do for player `k` now (none: nothing).
    pub(crate) fn usable(&self, k: usize) -> Option<Use> {
        // (nothing while getting in or out, D-193)
        if self.players.get(k)?.transit.is_some() {
            return None;
        }
        match self.players.get(k)?.mode {
            Mode::Walk => self.usable_on_foot(k),
            Mode::Thrown { .. } | Mode::Dead { .. } => None,
            _ => self.usable_seated(k),
        }
    }

    /// E pressed by player `k`: whatever `usable` finds, done.
    pub(crate) fn use_it(&mut self, k: usize, u: Use) {
        let id = self.players[k].id;
        match u {
            Use::Drive { slot, door } => {
                // (not one on the factory's line until it drives off it, D-149)
                if self.on_line(slot) {
                    return self.tell(id, "It's still on the line.");
                }
                // (walked to the doorway and squeezed into the seat, D-193)
                if self.begin_in(k, slot, None, door, self.seat_door(slot, door)) {
                    return;
                }
                // (eased into the seat, the door swung shut after, D-172)
                let from = self.entry_from(k, Car::Jolt(slot));
                if let Err(e) = self.enter_vehicle(k, slot) {
                    eprintln!("play: getting in: {e}");
                }
                self.got_in(k, slot, door, from);
            }
            Use::BusWheel(slot) => {
                // (from where they stand in the bus, down into its seat, D-193)
                if self.begin_in(k, slot, None, None, None) {
                    return;
                }
                if let Err(e) = self.enter_vehicle(k, slot) {
                    eprintln!("play: getting in: {e}");
                }
            }
            Use::Beam { car, .. } => {
                // (walked to its side and over it into the seat, D-193)
                if !self.begin_in_beam(k, car) {
                    self.enter_beam(k, car);
                }
            }
            Use::Shotgun { car, n } => {
                if let Car::Jolt(slot) = car {
                    let door = self.seat_door(slot, Some(n));
                    if self.begin_in(k, slot, Some(n), Some(n), door) {
                        return;
                    }
                }
                let from = self.entry_from(k, car);
                if let Err(e) = self.ride_shotgun_in(k, car, n) {
                    eprintln!("play: riding shotgun: {e}");
                }
                if let Car::Jolt(slot) = car {
                    self.got_in(k, slot, Some(n), from);
                }
            }
            Use::CarDoor { slot, panel } => {
                self.open_door(slot, panel, Some(id));
            }
            Use::BusDoor(slot) => self.fold_door(k, slot),
            Use::BusRear(slot) => {
                self.open_rear_door(k, slot);
            }
            Use::VanDoor(slot, which) => self.van_door(k, slot, which),
            Use::LimoDoor(slot, side) => self.limo_door(k, slot, side),
            Use::Gun(i) => self.take_gun(k, i),
            Use::Wand(i) => self.take_wand(k, i),
            Use::Vend => self.vend(k),
            Use::Kiosk => self.open_kiosk(k),
            Use::Dealer => self.open_dealer(k),
            Use::Pits => self.open_pits(k),
            Use::Factory => self.open_factory(k),
            Use::Crane => self.crane_use(k),
            Use::RaceClear => self.race_clear(k),
            Use::RaceStart => self.race_start(k),
            Use::RaceLess => self.race_laps_button(k, false),
            Use::RaceMore => self.race_laps_button(k, true),
            Use::Rival => self.rival_use(k),
            Use::Help(_) | Use::HospitalPits => {
                self.send_to_pits(k);
            }
            Use::Spot(i) => self.bay_spot(k, i),
            Use::Garage => self.garage_door(k),
            Use::Gate(i, _) => self.gate_use(k, i),
            Use::BaseDoor(i) => self.base_door_use(k, i),
            Use::Cover(i) => self.cover_use(k, i),
            Use::Lane(i) => self.clear_lane(i, Some(id)),
            Use::Sun => self.flip_sun(k),
            Use::Court(i) => self.open_court(k, i),
            Use::Kits(i) => self.open_kits(k, i),
            Use::Hitch(slot) => self.hitch_use(k, slot),
            Use::Key => self.turn_key(k),
            // (out of a moving cybercab once it has pulled over, D-148; by the door on the side
            // you get out, D-172; out of a car going faster than a walk, you tumble out as fast as
            // it, D-171)
            Use::Out | Use::Leave => {
                let was = match self.players[k].mode {
                    Mode::Drive { veh } => Some(veh),
                    Mode::Ride {
                        car: Car::Jolt(slot),
                    } => Some(slot),
                    _ => None,
                };
                if !self.cab_let_out(k) {
                    // (below the bail's speed, out along a path, D-193)
                    if !self.bails_now(k) && self.begin_out(k) {
                        return;
                    }
                    if u == Use::Out {
                        self.quit_vehicle(k);
                    } else if !self.bail(k) {
                        self.leave_shotgun(k);
                    }
                }
                if let Some(slot) = was.filter(|_| self.players[k].mode == Mode::Walk) {
                    self.door_on_the_way_out(k, slot);
                }
            }
            // (held, it fixes the tyre, `puncture::hands_on_flats`; or fits the wheel,
            // `axle::hands_on_wheels`, D-200)
            Use::Tyre { .. } | Use::Wheel { .. } => {}
            Use::StandBike => {
                // Down with you still on it: stand it up again, you on it.
                if let Mode::Drive { veh } = self.players[k].mode {
                    self.vehs[veh].driver = None;
                    if let Err(e) = self.enter_vehicle(k, veh) {
                        eprintln!("play: standing the bike up: {e}");
                    }
                }
            }
        }
    }

    /// On foot: the first usable thing along the look within reach, or the one passed nearest.
    fn usable_on_foot(&self, k: usize) -> Option<Use> {
        // (a wheel in your hands at a bare hub of its size first, D-200)
        if let Some((slot, wheel, _)) = self.hub_to_fit(k) {
            return Some(Use::Wheel { slot, wheel });
        }
        // (a flat tyre looked at first, before its car's door, D-165)
        if let Some((slot, wheel, _)) = self.flat_looked_at(k) {
            return Some(Use::Tyre { slot, wheel });
        }
        let (eye, dir) = self.look_of(k)?;
        let far = USE_REACH + USE_SLACK + HIDES;
        let first = self
            .world
            .cast_ray(
                &oxijolt::RayCast::new(v3(eye), (dir * far).into()),
                &QueryFilter::new(),
            )
            .ok()
            .flatten()
            .map(|h| (h.body, h.distance));
        let beam =
            seats::nearest_beam_but(&self.beams, None, eye, dir * far).map(|(c, d, _)| (c, d));
        let s = Sight {
            eye,
            dir,
            first,
            beam,
        };
        let mut pick = Pick::default();
        self.cars_seen(&s, &mut pick);
        self.beams_seen(&s, &mut pick);
        self.buses_seen(&s, &mut pick);
        self.vans_seen(&s, &mut pick);
        self.limos_seen(&s, &mut pick);
        self.things_seen(k, &s, &mut pick);
        self.places_seen(&s, &mut pick);
        self.kits_seen(&s, &mut pick);
        pick.best()
    }

    /// Whether body `b` is something of Jolt vehicle `slot`: its chassis, a panel, a seat in it.
    fn veh_body(&self, slot: usize, b: BodyId) -> bool {
        let v = &self.vehs[slot];
        v.built.chassis == b
            || v.by_body.contains_key(&b)
            || v.seat.as_ref().is_some_and(|s| s.body == b)
            || self
                .riders
                .iter()
                .any(|r| r.car == Car::Jolt(slot) && r.seat.as_ref().is_some_and(|s| s.body == b))
    }

    /// Whether something not `own`'s stands nearer along the look than `along`, hiding it.
    fn hidden(&self, s: &Sight, along: f32, own: Owner) -> bool {
        let jolt = s.first.is_some_and(|(b, d)| {
            d + HIDES < along
                && match own {
                    Owner::Veh(slot) => !self.veh_body(slot, b),
                    Owner::Body(x) => x != b,
                    Owner::Aboard(x, slot) => x != b && !self.seen_through_aboard(slot, b),
                    Owner::Beam(_) | Owner::Ground => true,
                }
        });
        let beam = s
            .beam
            .is_some_and(|(c, d)| d + HIDES < along && own != Owner::Beam(c));
        jolt || beam
    }

    /// What of Jolt car `slot` a thing lying in it is seen through (D-174): all of the car but its
    /// glass and its doors, as a hand reaches the seated through the open door or a gone window
    /// (D-172). Its chassis's box stands round the cabin's floor, and over an open door the roof's
    /// edge stands between a standing player's eyes and the floor between the seats; the seats and
    /// whoever sits in them (the dead too) are beside it.
    fn seen_through_aboard(&self, slot: usize, b: BodyId) -> bool {
        let Some(v) = self.vehs.get(slot) else {
            return false;
        };
        if let Some(p) = v.built.panels.iter().find(|p| p.body == b) {
            return !(p.id.contains("windscreen") || p.id.starts_with("door"));
        }
        v.built.chassis == b
            || v.seat.as_ref().is_some_and(|s| s.body == b)
            || self
                .riders
                .iter()
                .any(|r| r.car == Car::Jolt(slot) && r.seat.as_ref().is_some_and(|s| s.body == b))
            || self
                .crash
                .seated
                .iter()
                .any(|s| s.slot == slot && s.body == b)
    }

    /// A shape looked at, for `what`: met (not hidden), or passed within the slack. A thing lying
    /// in a car met squarely is picked before the car's own uses (`Pick::aboard`).
    fn see(&self, s: &Sight, shape: Form, own: Owner, what: Use, pick: &mut Pick) {
        match shape.enter(s.eye, s.dir, USE_REACH) {
            // (not what you stand in)
            Some((_, true)) => {}
            Some((t, false)) => {
                if !self.hidden(s, t, own) {
                    if matches!(own, Owner::Aboard(..)) {
                        pick.aboard(t, what);
                    } else {
                        pick.hit(t, what);
                    }
                }
            }
            None => {
                let (gap, t) = shape.nearest(s.eye, s.dir, USE_REACH);
                if gap <= USE_SLACK && !self.hidden(s, t, own) {
                    pick.near(gap, t, what);
                }
            }
        }
    }

    /// A car looked at by its box (`mid`, `turn`, `half`), `met` how far along the look first
    /// meets the car itself if it does within reach: where the look comes into its box (or
    /// passes nearest it), in its frame, and how it ranks (along, gap, met).
    fn car_look(
        &self,
        s: &Sight,
        mid: Vec3,
        turn: Quat,
        half: Vec3,
        met: Option<f32>,
    ) -> Option<(Vec3, f32, f32, bool)> {
        let block = Form::Block(mid, turn, half);
        if mid.distance(s.eye) > USE_REACH + USE_SLACK + half.length() {
            return None;
        }
        let (at, along, gap, hit) = match block.enter(s.eye, s.dir, USE_REACH) {
            // (where you stand when you are in its box: by a tall truck's mirror)
            Some((t, _)) => (s.eye + s.dir * t, met.unwrap_or(t), 0.0, met.is_some()),
            None => {
                let (gap, t) = block.nearest(s.eye, s.dir, USE_REACH);
                if gap > USE_SLACK {
                    return None;
                }
                (s.eye + s.dir * t, t, gap, false)
            }
        };
        Some((at, along, gap, hit))
    }

    /// The seat of `car` nearest `local` (its frame) across the ground, and what E there does.
    fn car_use(&self, car: Car, local: Vec3) -> Option<Use> {
        let flat = |p: Vec3| (p - local).with_y(0.0).length();
        // the driver's seat, then each passenger's
        let (driver, passengers): (Vec3, Vec<Vec3>) = match car {
            Car::Jolt(slot) => {
                let f = &self.vehs[slot].file;
                let d = f
                    .panels
                    .iter()
                    .find(|p| p.id == "seat_l")
                    .map_or(Vec3::from(SEAT), |p| Vec3::from(p.at));
                let ps = (0..self.passenger_seats(car))
                    .filter_map(|n| {
                        f.panels
                            .iter()
                            .filter(|p| {
                                p.id.strip_prefix("seat_r")
                                    .is_some_and(|m| m.is_empty() || m.parse::<u32>().is_ok())
                            })
                            .nth(n)
                            .map(|p| Vec3::from(p.at))
                    })
                    .collect();
                (d, ps)
            }
            // (a beam car's driver on its left, the passenger on its right)
            Car::Beam(_) => (Vec3::X * 0.4, vec![Vec3::X * -0.4]),
        };
        let seat = passengers
            .iter()
            .enumerate()
            .map(|(n, &p)| (Some(n), flat(p)))
            .fold((None, flat(driver)), |a, b| if b.1 < a.1 { b } else { a })
            .0;
        // (a shut door first, whoever sits behind it: E opens it, D-172; a roof turret's seat has
        // none, D-163)
        if let Car::Jolt(slot) = car
            && seat.is_none_or(|n| !self.is_turret_seat(slot, n))
            && let Some(panel) = self.seat_door(slot, seat)
            && self.door_shut(slot, panel)
        {
            return Some(Use::CarDoor { slot, panel });
        }
        // (taken: someone in it, or a body left in it; never emptied by E, D-172)
        let driven = !self.seat_free(car, None);
        let burning = matches!(car, Car::Jolt(slot) if self.vehs[slot].burning);
        match (seat, driven) {
            (None, true) => None,
            (Some(n), true) => {
                let taken = !self.seat_free(car, Some(n));
                (!taken && !burning).then_some(Use::Shotgun { car, n })
            }
            // (a turret's seat is taken whether or not anyone drives, D-163)
            (Some(n), false) if matches!(car, Car::Jolt(slot) if self.is_turret_seat(slot, n)) => {
                let taken = !self.seat_free(car, Some(n));
                (!taken && !burning).then_some(Use::Shotgun { car, n })
            }
            (door, false) => Some(match car {
                Car::Jolt(slot) => Use::Drive { slot, door },
                Car::Beam(c) => Use::Beam { car: c, door },
            }),
        }
    }

    /// The cars (not the bus, D-111, nor the trailer, which nobody drives, D-112).
    fn cars_seen(&self, s: &Sight, pick: &mut Pick) {
        for slot in 0..self.vehs.len() {
            let v = &self.vehs[slot];
            if matches!(v.model, "bus" | "trailer" | crate::kits::TRAILER) {
                continue;
            }
            // (riders in a van's cargo box are never put in a seat by their look, D-118)
            if v.model == "van" && self.in_van_back(slot, s.eye) {
                continue;
            }
            // (a limo's back half has no wheel to take, its seats are `limos_seen`'s; from its
            // riders' room nobody's look takes the front half's wheel, D-155)
            if v.model == crate::limo::REAR
                || (v.model == crate::limo::FRONT
                    && self.limos.iter().any(|l| {
                        self.in_limo_room(l.front, s.eye) || self.in_limo_room(l.rear, s.eye)
                    }))
            {
                continue;
            }
            let Some((cp, cr)) = pose(&self.world, v.built.chassis) else {
                continue;
            };
            let (lo, hi) = v.bounds;
            let met = s
                .first
                .filter(|&(b, d)| d <= USE_REACH && self.veh_body(slot, b))
                .map(|(_, d)| d);
            let Some((at, along, gap, hit)) =
                self.car_look(s, cp + cr * ((lo + hi) / 2.0), cr, (hi - lo) / 2.0, met)
            else {
                continue;
            };
            if self.hidden(s, along, Owner::Veh(slot)) {
                continue;
            }
            let local = cr.inverse() * (at - cp);
            // (a van's sides and back behind its cab are its doors' and walls', D-118)
            if v.model == "van" && local.z < crate::van::CAB_FROM {
                continue;
            }
            // (and a limo's behind its front seats are the riders' room's walls, D-155)
            if v.model == crate::limo::FRONT && local.z < crate::limo::CAB_FROM {
                continue;
            }
            let Some(what) = self.car_use(Car::Jolt(slot), local) else {
                continue;
            };
            if hit {
                pick.hit(along, what);
            } else {
                pick.near(gap, along, what);
            }
        }
    }

    /// The beam cars (D-39), met by their own faces and rods.
    fn beams_seen(&self, s: &Sight, pick: &mut Pick) {
        for c in 0..self.beams.len() {
            let body = &self.beams[c].body;
            let (o, r) = body.frame();
            if !o.is_finite() || o.distance(s.eye) > USE_REACH + 4.0 {
                continue;
            }
            let pts = body.local_points();
            let lo = pts
                .iter()
                .filter(|p| p.is_finite())
                .fold(Vec3::splat(f32::INFINITY), |a, &p| a.min(p));
            let hi = pts
                .iter()
                .filter(|p| p.is_finite())
                .fold(Vec3::splat(f32::NEG_INFINITY), |a, &p| a.max(p));
            if !lo.is_finite() || !hi.is_finite() {
                continue;
            }
            let met = body
                .ray(s.eye, s.dir * USE_REACH)
                .map(|(f, _)| f * USE_REACH);
            let Some((at, along, gap, hit)) =
                self.car_look(s, o + r * ((lo + hi) / 2.0), r, (hi - lo) / 2.0, met)
            else {
                continue;
            };
            if self.hidden(s, along, Owner::Beam(c)) {
                continue;
            }
            let Some(what) = self.car_use(Car::Beam(c), r.inverse() * (at - o)) else {
                continue;
            };
            if hit {
                pick.hit(along, what);
            } else {
                pick.near(gap, along, what);
            }
        }
    }

    /// The buses, by their parts (`bus.rs`).
    fn buses_seen(&self, s: &Sight, pick: &mut Pick) {
        for slot in 0..self.vehs.len() {
            if self.vehs[slot].model != "bus" {
                continue;
            }
            let Some((cp, _)) = pose(&self.world, self.vehs[slot].built.chassis) else {
                continue;
            };
            if cp.distance(s.eye) > USE_REACH + 8.0 {
                continue;
            }
            let own = Owner::Veh(slot);
            if let Some((c, q, h)) = self.bus_doorway(slot) {
                self.see(s, Form::Block(c, q, h), own, Use::BusDoor(slot), pick);
            }
            if self.vehs[slot].driver.is_none()
                && self.in_or_at_bus(slot, s.eye)
                && let Some((c, q, h)) = self.bus_wheel(slot)
            {
                self.see(s, Form::Block(c, q, h), own, Use::BusWheel(slot), pick);
            }
            if let Some((c, q, h)) = self.bus_rear_door(slot) {
                self.see(s, Form::Block(c, q, h), own, Use::BusRear(slot), pick);
            }
        }
    }

    /// The cargo vans' doors (D-118, `van.rs`): the side door, and either of the back pair for
    /// both, open or shut, from outside or from its cargo box.
    fn vans_seen(&self, s: &Sight, pick: &mut Pick) {
        use crate::van::VanDoor;
        for slot in 0..self.vehs.len() {
            if self.vehs[slot].model != "van" {
                continue;
            }
            let Some((cp, _)) = pose(&self.world, self.vehs[slot].built.chassis) else {
                continue;
            };
            if cp.distance(s.eye) > USE_REACH + 6.0 {
                continue;
            }
            for (id, which) in [
                ("side_door", VanDoor::Side),
                ("back_door_l", VanDoor::Back),
                ("back_door_r", VanDoor::Back),
            ] {
                if let Some((c, q, h)) = self.van_door_box(slot, id) {
                    let what = Use::VanDoor(slot, which);
                    self.see(s, Form::Block(c, q, h), Owner::Veh(slot), what, pick);
                }
            }
        }
    }

    /// The stretch limos' riders' doors, open or shut, from outside or from the riders' room, and the
    /// seats of the bench across the back (D-155, `limo.rs`).
    fn limos_seen(&self, s: &Sight, pick: &mut Pick) {
        for slot in 0..self.vehs.len() {
            if self.vehs[slot].model != crate::limo::REAR {
                continue;
            }
            let Some((cp, cr)) = pose(&self.world, self.vehs[slot].built.chassis) else {
                continue;
            };
            if cp.distance(s.eye) > USE_REACH + 6.0 {
                continue;
            }
            let own = Owner::Veh(slot);
            for side in 0..2 {
                if let Some((c, q, h)) = self.limo_door_box(slot, side) {
                    self.see(
                        s,
                        Form::Block(c, q, h),
                        own,
                        Use::LimoDoor(slot, side),
                        pick,
                    );
                }
            }
            // (each seat by its cushion and the room over it, as far as a sitter's head)
            for (n, p) in Self::passenger_panels(&self.vehs[slot].file)
                .iter()
                .enumerate()
            {
                let local = Vec3::from(p.at) + Vec3::Y * 0.4;
                let half = Vec3::new(p.size[0] / 2.0, 0.48, p.size[2] / 2.0);
                if self.limo_seat(slot, Vec3::from(p.at)) == Some(n) {
                    let what = Use::Shotgun {
                        car: Car::Jolt(slot),
                        n,
                    };
                    self.see(s, Form::Block(cp + cr * local, cr, half), own, what, pick);
                }
            }
        }
    }

    /// Guns you can take (with one carried, E swaps it for the one lying, D-174; not a pistol for
    /// your pistol, D-66: its rounds are without end, so they are the same), and the wands lying
    /// loose while you hold none (D-169; your sword where it fell, D-95, is one): one in the
    /// machine's tray by the whole tray's mouth, so looking anywhere into it takes it.
    fn things_seen(&self, k: usize, s: &Sight, pick: &mut Pick) {
        let p = &self.players[k];
        let carried = p.carried_gun().map(|g| g.kind);
        for (i, &(o, g)) in self.guns.iter().enumerate() {
            if carried == Some(g.kind) && g.kind.spec().endless {
                continue;
            }
            let Some(b) = self.objs[o].body else {
                continue;
            };
            let Some((at, q)) = pose(&self.world, b) else {
                continue;
            };
            if at.distance(s.eye) > USE_REACH + 1.5 {
                continue;
            }
            let half = Vec3::from(g.kind.spec().lies).max(Vec3::splat(SMALL));
            self.see(
                s,
                Form::Block(at, q, half),
                self.owner_of_lying(b),
                Use::Gun(i),
                pick,
            );
        }
        if !p.wandless() {
            return;
        }
        for (i, w) in self.loose.iter().enumerate() {
            let Some((at, q)) = pose(&self.world, w.body) else {
                continue;
            };
            if at.distance(s.eye) > USE_REACH + 1.5 {
                continue;
            }
            let form = match self.machine.as_ref() {
                Some(m) if m.in_tray(at) => {
                    let (mid, turn, half) = m.tray();
                    Form::Block(mid, turn, half)
                }
                _ => Form::Block(at, q, Vec3::from(wands::WAND_HALF).max(Vec3::splat(SMALL))),
            };
            self.see(s, form, self.owner_of_lying(w.body), Use::Wand(i), pick);
        }
    }

    /// A gun or a wand lying, as what hides it goes: one the dead left in their car (D-174) is seen
    /// through the car it lies in but its glass, doors and roof.
    fn owner_of_lying(&self, b: BodyId) -> Owner {
        match self.crash.aboard.iter().find(|a| a.body == b) {
            Some(a) => Owner::Aboard(b, a.slot),
            None => Owner::Body(b),
        }
    }

    /// The bolt-on stations' terminals and the tow balls (D-158).
    fn kits_seen(&self, s: &Sight, pick: &mut Pick) {
        for i in 0..self.stations.len() {
            let (mid, half) = self.station_box(i);
            if mid.distance(s.eye) > USE_REACH + 2.0 {
                continue;
            }
            self.see(
                s,
                Form::Block(mid, Quat::IDENTITY, half),
                Owner::Ground,
                Use::Kits(i),
                pick,
            );
        }
        for slot in 0..self.vehs.len() {
            let Some(ball) = self.ball_of(slot) else {
                continue;
            };
            if ball.distance(s.eye) > USE_REACH + 1.0 {
                continue;
            }
            self.see(
                s,
                Form::Ball(ball, 0.3),
                Owner::Veh(slot),
                Use::Hitch(slot),
                pick,
            );
        }
    }

    /// The terminals, the lot's painted squares, the range's boards, the garage door.
    fn places_seen(&self, s: &Sight, pick: &mut Pick) {
        // (each its post from the floor and its head over it, tilted back: D-36's terminal, and
        // the dealership's like it, D-128)
        let kiosks = [
            self.city.shop.as_ref().map(|t| (t.kiosk, Use::Kiosk)),
            self.city.dealer.as_ref().map(|t| (t.kiosk, Use::Dealer)),
            self.city.pits.as_ref().map(|t| (t.kiosk, Use::Pits)),
        ];
        // (and the factory's order console by its line, D-149: the same post and head)
        let factory = self
            .factory
            .line
            .as_ref()
            .map(|_| (crate::factory::CONSOLE, Use::Factory));
        for (kiosk, what) in kiosks.into_iter().chain([factory]).flatten() {
            let k = Vec3::from(kiosk);
            let (bottom, top) = (k.y - 1.07, k.y + 0.26);
            let mid = k.with_y((bottom + top) / 2.0);
            let half = Vec3::new(0.36, (top - bottom) / 2.0, 0.18);
            self.see(
                s,
                Form::Block(mid, Quat::IDENTITY, half),
                Owner::Ground,
                what,
                pick,
            );
        }
        if let Some(lot) = &self.city.lot {
            for (i, b) in lot.bays.iter().enumerate() {
                let at = Vec3::from(b.spot);
                if at.distance(s.eye) > USE_REACH + 1.0 {
                    continue;
                }
                // (the square painted 0.9 m across, D-41)
                let half = Vec3::new(0.45, 0.04, 0.45);
                self.see(
                    s,
                    Form::Block(at, Quat::IDENTITY, half),
                    Owner::Ground,
                    Use::Spot(i),
                    pick,
                );
            }
        }
        for (i, l) in self.range.lanes.iter().enumerate() {
            if l.board.distance(s.eye) > USE_REACH + 2.0 {
                continue;
            }
            // (it faces -x, D-70: its width along z)
            let half = Vec3::new(0.06, l.size[1] / 2.0, l.size[0] / 2.0);
            self.see(
                s,
                Form::Block(l.board, Quat::IDENTITY, half),
                Owner::Ground,
                Use::Lane(i),
                pick,
            );
        }
        if let Some(g) = &self.garage
            && g.hinge.is_some()
        {
            let inward = -g.out;
            let turn = Quat::from_rotation_y(inward.x.atan2(inward.z));
            let mid = g.door_at + turn * Vec3::new(0.0, 1.15, 0.1);
            let half = Vec3::new(1.5, 1.15, 0.2);
            self.see(
                s,
                Form::Block(mid, turn, half),
                Owner::Body(g.door),
                Use::Garage,
                pick,
            );
        }
        // (the race track's gates by their leaves, D-129, and the factory's doors, D-140)
        for (i, g) in self.gates.iter().enumerate() {
            if g.mid.distance(s.eye) > 2.0 * g.leaf[0] + g.leaf[1] + USE_REACH + 1.0 {
                continue;
            }
            for (l, leaf) in g.leaves.iter().enumerate() {
                if leaf.hinge.is_none() {
                    continue;
                }
                let Some((at, turn)) = pose(&self.world, leaf.body) else {
                    continue;
                };
                let [long, high, thick] = g.leaf;
                let half = Vec3::new(long / 2.0, high / 2.0, thick / 2.0 + 0.05);
                self.see(
                    s,
                    Form::Block(at, turn, half),
                    Owner::Body(leaf.body),
                    Use::Gate(i, l),
                    pick,
                );
            }
        }
        // (the robots' base's doors by their leaves: a cell's only from outside, D-189)
        for (i, d) in self.base.doors.iter().enumerate() {
            if d.hinge.is_none() || d.spec.hinge.distance(s.eye) > d.spec.wide + USE_REACH + 2.0 {
                continue;
            }
            if d.spec
                .bolt
                .is_some_and(|b| (s.eye - d.spec.hinge).dot(b) < 0.0)
            {
                continue;
            }
            let Some((at, turn)) = pose(&self.world, d.body) else {
                continue;
            };
            let half = Vec3::new(d.spec.wide / 2.0, d.spec.high / 2.0, 0.08);
            self.see(
                s,
                Form::Block(at, turn, half),
                Owner::Body(d.body),
                Use::BaseDoor(i),
                pick,
            );
        }
        // (the factory's crane's pendant, D-149)
        if self.crane.is_some() {
            let c = Vec3::from(crate::crane::PENDANT);
            if c.distance(s.eye) <= USE_REACH + 2.0 {
                self.see(
                    s,
                    Form::Block(c, Quat::IDENTITY, Vec3::new(0.2, 0.3, 0.25)),
                    Owner::Ground,
                    Use::Crane,
                    pick,
                );
            }
        }
        // (the zombie sources' manhole covers, D-140's addition)
        for (i, c) in self.covers.iter().enumerate() {
            if c.at.distance(s.eye) > USE_REACH + 2.0 {
                continue;
            }
            let Some((at, turn)) = pose(&self.world, c.body) else {
                continue;
            };
            self.see(
                s,
                Form::Block(at, turn, Vec3::new(0.45, 0.08, 0.45)),
                Owner::Body(c.body),
                Use::Cover(i),
                pick,
            );
        }
        // (the court house's kiosks, as the terminals: each its post from the floor and its head
        // over it, D-146)
        if let Some(court) = &self.city.court {
            for (i, kiosk) in court.kiosks.iter().enumerate() {
                let k = Vec3::from(kiosk.screen);
                if k.distance(s.eye) > USE_REACH + 1.5 {
                    continue;
                }
                let (bottom, top) = (k.y - 1.07, k.y + 0.26);
                let mid = k.with_y((bottom + top) / 2.0);
                let half = Vec3::new(0.36, (top - bottom) / 2.0, 0.18);
                self.see(
                    s,
                    Form::Block(mid, Quat::IDENTITY, half),
                    Owner::Ground,
                    Use::Court(i),
                    pick,
                );
            }
        }
        // (the sun switch's box and lever, D-125)
        if let Some(sw) = &self.sun
            && let Some(body) = sw.body
            && sw.at.distance(s.eye) <= USE_REACH + 2.0
        {
            self.see(s, sw.form(), Owner::Body(body), Use::Sun, pick);
        }
        // (the race track's two switches, D-136)
        for (sw, what) in [
            (&self.race.clear, Use::RaceClear),
            (&self.race.start, Use::RaceStart),
            (&self.race.less, Use::RaceLess),
            (&self.race.more, Use::RaceMore),
        ] {
            if let Some(sw) = sw
                && let Some(body) = sw.body
                && sw.at.distance(s.eye) <= USE_REACH + 2.0
            {
                self.see(s, sw.form(), Owner::Body(body), what, pick);
            }
        }
        // (the robot race's board by the pit lane, D-173)
        if let Some((form, body, face)) = self.rival_form()
            && face.distance(s.eye) <= USE_REACH + 3.0
        {
            self.see(s, form, Owner::Body(body), Use::Rival, pick);
        }
        // (the help points by the race track's wall by their boxes and the hospital's button to the
        // pits, D-136's addition)
        if self.city.track.is_some() {
            let [w, h, d] = city::HELP_BOX;
            for (i, &(b, n)) in self.city.help.iter().enumerate() {
                if b.distance(s.eye) > USE_REACH + 1.0 {
                    continue;
                }
                let turn = Quat::from_rotation_y(n.x.atan2(n.z));
                let mid = b - n * (d / 2.0) - Vec3::Y * 0.05;
                let half = Vec3::new(w / 2.0, h / 2.0, d / 2.0 + 0.01);
                self.see(
                    s,
                    Form::Block(mid, turn, half),
                    Owner::Ground,
                    Use::Help(i),
                    pick,
                );
            }
        }
        // (the wand machine's button by the hospital's doors, D-169)
        if let Some(m) = &self.machine
            && m.button().distance(s.eye) <= USE_REACH + 1.0
        {
            self.see(s, m.button_form(), Owner::Body(m.body), Use::Vend, pick);
        }
        if let Some(hp) = &self.city.hospital {
            // (its lift's doors are gone: the stairs go up to the roof, D-193's round two)
            let b = hp.pits_button;
            if b.distance(s.eye) <= USE_REACH + 1.0 {
                let half = Vec3::new(0.06, 0.25, 0.22);
                self.see(
                    s,
                    Form::Block(b, Quat::IDENTITY, half),
                    Owner::Ground,
                    Use::HospitalPits,
                    pick,
                );
            }
        }
    }

    /// Seated: D-96's looking rules, the bus's door from its seat (D-111), a passenger's door.
    fn usable_seated(&self, k: usize) -> Option<Use> {
        // (a help point by the race track's wall within reach, looked at, D-136's addition: E
        // gets you out and to the pits)
        // (seated, the look turned from the vehicle's nose by the look's yaw, from over its middle)
        let frame = match self.players[k].mode {
            Mode::Drive { veh } => pose(&self.world, self.vehs[veh].built.chassis),
            Mode::Beam { car } => Some(self.beams[car].body.frame()),
            Mode::Ride { car } => self.car_pose(car),
            _ => None,
        };
        // (only looking to a side, as for a door: ahead, E is the key's)
        if self.city.track.is_some()
            && self.players[k].input.look[0].abs() > ignition::DOOR_FROM
            && let Some((at, turn)) = frame
        {
            let eye = at + Vec3::Y * 0.8;
            let f = (turn * Vec3::Z).with_y(0.0).normalize_or_zero();
            let dir = Quat::from_rotation_y(self.players[k].input.look[0]) * f;
            if let Some(i) = self.city.help.iter().position(|&(b, _)| {
                let to = (b - eye).with_y(0.0);
                to.length() < USE_REACH + 1.5 && dir.dot(to.normalize_or_zero()) > 0.6
            }) {
                return Some(Use::Help(i));
            }
        }
        let p = &self.players[k];
        let look = p.input.look[0];
        match p.mode {
            // (in the pole box's car looking right, at the race's start switch, D-136)
            Mode::Drive { .. } | Mode::Beam { .. } if self.pole_seat_sees_start(k) => {
                Some(Use::RaceStart)
            }
            // (beside the robot race's board looking at it, D-173)
            Mode::Drive { .. } | Mode::Beam { .. } if self.rival_seat_sees(k) => Some(Use::Rival),
            Mode::Drive { veh } => {
                let v = &self.vehs[veh];
                if v.file.kind == "bike" && v.built.lean(&self.world).0.abs() > FALLEN_LEAN {
                    return Some(Use::StandBike);
                }
                // (the e-bike has no key, D-119: E looking to either side gets you off, and
                // looking elsewhere it does nothing)
                if v.model == "ebike" {
                    return (look.abs() > ignition::DOOR_FROM).then_some(Use::Out);
                }
                // (the helicopter's mouse is its cyclic and never looks, D-134: E stops its
                // engine, and with it stopped gets you out, wherever you look; getting in starts it)
                if v.model == crate::heli::MODEL {
                    return Some(match v.ign.run {
                        Run::On | Run::Cranking { .. } => Use::Key,
                        Run::Off | Run::Stalled => Use::Out,
                    });
                }
                // (the cybercab has no key and no wheel, D-148: E wherever you look gets you out,
                // once it has stopped)
                if v.model == crate::cab::MODEL {
                    return Some(Use::Out);
                }
                // (the bus's driver looking right, at its folding door, works the door, the
                // engine on or off; the owner: "school bus should use E for the door, always E
                // for all doors")
                if v.model == "bus" && look < -ignition::DOOR_FROM {
                    return Some(Use::BusDoor(veh));
                }
                Some(self.key_or_door(Car::Jolt(veh), look))
            }
            Mode::Beam { car } => Some(self.key_or_door(Car::Beam(car), look)),
            // (riding in a cybercab, E wherever you look, D-148)
            Mode::Ride {
                car: Car::Jolt(slot),
            } if self.vehs[slot].model == crate::cab::MODEL => Some(Use::Leave),
            Mode::Ride { car } => {
                let side = self.rider_side(k)?;
                let (_, r) = self.car_pose(car)?;
                let f = r * Vec3::Z;
                let ahead = (-f.x).atan2(-f.z);
                let mut turned = p.input.yaw - ahead;
                turned -= (turned / std::f32::consts::TAU).round() * std::f32::consts::TAU;
                (turned * side > ignition::DOOR_FROM).then_some(Use::Leave)
            }
            _ => None,
        }
    }

    /// The driver's E (D-96): the key, unless the engine is off or stalled and they look at their
    /// door (a ride with no door, either side), which gets them out.
    fn key_or_door(&self, car: Car, look: f32) -> Use {
        match self.ign(car).run {
            Run::On | Run::Cranking { .. } => Use::Key,
            Run::Off | Run::Stalled => {
                let out = match car {
                    Car::Jolt(slot) if ignition::doorless(self.vehs[slot].model) => {
                        look.abs() > ignition::DOOR_FROM
                    }
                    _ => look > ignition::DOOR_FROM,
                };
                if out { Use::Out } else { Use::Key }
            }
        }
    }

    /// The top of seat `seat` (none: the driver's) of Jolt car `slot` in its frame, where E's glow
    /// is once the door to it is open; none for a car without doors (its glow stays on its side).
    fn seat_glow(&self, slot: usize, seat: Option<usize>) -> Option<[f32; 3]> {
        let v = self.vehs.get(slot)?;
        if ignition::doorless(v.model) || v.file.kind == "bike" {
            return None;
        }
        let p = match seat {
            None => v.file.panels.iter().find(|p| p.id == "seat_l")?,
            Some(n) => *Self::passenger_panels(&v.file).get(n)?,
        };
        Some((Vec3::from(p.at) + Vec3::Y * (p.size[1] / 2.0 + 0.05)).to_array())
    }

    /// What the page draws the glow on for `u` (D-103's addition), for player `k`: none for the
    /// key.
    pub(crate) fn use_json(&self, k: usize, u: Option<Use>) -> Value {
        let Some(u) = u else {
            return Value::Null;
        };
        let door = |veh: usize, door: Option<usize>| match door {
            None => json!({"k": "handle", "veh": veh, "side": 1}),
            Some(n) => json!({"k": "handle", "veh": veh, "side": -1, "n": n}),
        };
        // (a seat behind a door: E there gets you in only once its door is open, D-172, so the
        // glow is on the seat, its cushion's top in the car's frame, not where the shut door's
        // handle was)
        let on_seat = |mut j: Value, slot: usize, seat: Option<usize>| {
            if let Some(at) = self.seat_glow(slot, seat) {
                j["seat"] = json!(at);
            }
            j
        };
        match u {
            Use::Drive { slot, door: d } => on_seat(door(slot, d), slot, d),
            Use::Beam { car, door: d } => door(self.vehs.len() + car, d),
            Use::Shotgun { car, n } => {
                let j = json!({"k": "handle", "veh": self.car_index(car), "side": -1, "n": n});
                match car {
                    Car::Jolt(slot) => on_seat(j, slot, Some(n)),
                    _ => j,
                }
            }
            // (on the door's own handle, so it swings with it, D-172)
            Use::CarDoor { slot, panel } => self.door_handle(slot, panel),
            Use::BusDoor(slot) => {
                let inside = match self.players[k].mode {
                    Mode::Walk => self
                        .look_of(k)
                        .is_some_and(|(eye, _)| self.in_bus(slot, eye)),
                    _ => true,
                };
                json!({"k": if inside { "inside" } else { "handle" }, "veh": slot, "side": -1})
            }
            Use::BusWheel(slot) => json!({"k": "wheel", "veh": slot}),
            Use::BusRear(slot) => json!({"k": "rear", "veh": slot}),
            Use::LimoDoor(slot, side) => match self.look_of(k) {
                Some((eye, _)) => self.limo_handle(slot, side, eye),
                None => Value::Null,
            },
            Use::VanDoor(slot, which) => match self.look_of(k) {
                Some((eye, _)) => self.van_handle(slot, which, eye),
                None => Value::Null,
            },
            Use::Gun(i) => json!({"k": "thing", "obj": self.guns[i].0}),
            Use::Wand(i) => json!({"k": "thing", "obj": self.loose[i].obj}),
            // (the glow on the machine's button, D-169)
            Use::Vend => self.machine.as_ref().map_or(Value::Null, |m| {
                let b = m.button();
                json!({"k": "switch", "at": [b.x, b.y, b.z]})
            }),
            Use::Kiosk => json!({"k": "screen"}),
            Use::Dealer => json!({"k": "dealer"}),
            Use::Pits => json!({"k": "pits"}),
            Use::Factory => {
                let c = crate::factory::CONSOLE;
                json!({"k": "switch", "at": [c[0] - 0.07, c[1], c[2]]})
            }
            Use::Crane => {
                let c = crate::crane::PENDANT;
                json!({"k": "switch", "at": [c[0] - 0.13, c[1], c[2]]})
            }
            Use::Spot(i) => self
                .city
                .lot
                .as_ref()
                .and_then(|l| l.bays.get(i))
                .map_or(Value::Null, |b| json!({"k": "spot", "at": b.spot})),
            Use::Garage => self.garage.as_ref().map_or(Value::Null, |g| {
                let h = g.handle();
                json!({"k": "door", "at": [h.x, h.y, h.z]})
            }),
            // (on the leaf looked at, by its latch, D-129)
            Use::Gate(i, l) => self.gate_glow(i, l),
            Use::BaseDoor(i) => self.base.doors.get(i).map_or(
                Value::Null,
                |d| json!({"k": "part", "obj": d.obj, "at": [d.spec.wide / 2.0 - 0.1, 0.0, 0.0]}),
            ),
            Use::Cover(i) => self.cover_glow(i),
            Use::Lane(i) => self.range.lanes.get(i).map_or(
                Value::Null,
                |l| json!({"k": "board", "at": [l.board.x, l.board.y, l.board.z], "size": l.size}),
            ),
            // (the glow on the switch's lever, D-125)
            Use::Sun => self.sun.as_ref().map_or(Value::Null, |sw| {
                let p = sw.pivot();
                json!({"k": "switch", "at": [p.x, p.y, p.z]})
            }),
            // (the glow on a bolt-on station's screen, and on a tow ball, D-158)
            Use::Kits(i) => self.stations.get(i).map_or(
                Value::Null,
                |st| json!({"k": "door", "at": [st.screen.x, st.screen.y, st.screen.z]}),
            ),
            Use::Hitch(slot) => self.ball_of(slot).map_or(
                Value::Null,
                |b| json!({"k": "switch", "at": [b.x, b.y, b.z]}),
            ),
            // (the glow on the kiosk's screen, D-146)
            Use::Court(i) => self
                .city
                .court
                .as_ref()
                .and_then(|c| c.kiosks.get(i))
                .map_or(Value::Null, |q| json!({"k": "door", "at": q.screen})),
            // (the glow on the button or the door's middle, D-136's addition)
            Use::Help(i) => self.city.help.get(i).map_or(
                Value::Null,
                |(b, _)| json!({"k": "switch", "at": [b.x, b.y, b.z]}),
            ),
            Use::HospitalPits => self.city.hospital.as_ref().map_or(Value::Null, |h| {
                let b = h.pits_button;
                json!({"k": "switch", "at": [b.x, b.y, b.z]})
            }),
            Use::RaceClear | Use::RaceStart | Use::RaceLess | Use::RaceMore => {
                let sw = match u {
                    Use::RaceClear => &self.race.clear,
                    Use::RaceStart => &self.race.start,
                    Use::RaceLess => &self.race.less,
                    _ => &self.race.more,
                };
                sw.as_ref().map_or(Value::Null, |sw| {
                    let p = sw.pivot();
                    json!({"k": "switch", "at": [p.x, p.y, p.z]})
                })
            }
            // (the glow on the robot race's board, D-173)
            Use::Rival => self.rival.board.as_ref().map_or(Value::Null, |b| {
                let p = b.face;
                json!({"k": "switch", "at": [p.x, p.y, p.z]})
            }),
            Use::Key | Use::StandBike => Value::Null,
            // (the tyre's middle, and how far along a hand on it is, in twentieths, D-165)
            Use::Tyre { slot, wheel } => {
                let at = self.wheel_now(slot, wheel).map_or(Vec3::ZERO, |w| w.0);
                let p = self
                    .fix_progress(k)
                    .map_or(0.0, |p| (p * 20.0).floor() / 20.0);
                json!({"k": "tyre", "veh": slot, "wheel": wheel, "at": [at.x, at.y, at.z], "p": p})
            }
            // (the hub's middle, and how far along the fitting is, in twentieths, D-200)
            Use::Wheel { slot, wheel } => {
                let at = self.wheel_now(slot, wheel).map_or(Vec3::ZERO, |w| w.0);
                let p = self
                    .fit_progress(k)
                    .map_or(0.0, |p| (p * 20.0).floor() / 20.0);
                json!({"k": "hub", "veh": slot, "wheel": wheel, "at": [at.x, at.y, at.z], "p": p})
            }
            Use::Out => match self.players[k].mode {
                Mode::Drive { veh } if ignition::doorless(self.vehs[veh].model) => {
                    let side = if self.players[k].input.look[0] < -ignition::DOOR_FROM {
                        -1
                    } else {
                        1
                    };
                    json!({"k": "peg", "veh": veh, "side": side})
                }
                Mode::Drive { veh } => json!({"k": "inside", "veh": veh, "side": 1}),
                Mode::Beam { car } => {
                    json!({"k": "inside", "veh": self.vehs.len() + car, "side": 1})
                }
                _ => Value::Null,
            },
            Use::Leave => {
                let (Some(car), Some(side)) = (self.riding(k), self.rider_side(k)) else {
                    return Value::Null;
                };
                let id = self.players[k].id;
                let n = self.riders.iter().find(|r| r.id == id).map_or(0, |r| r.n);
                let open =
                    matches!(car, Car::Jolt(slot) if ignition::doorless(self.vehs[slot].model));
                json!({"k": if open { "peg" } else { "inside" }, "veh": self.car_index(car), "side": side, "n": n})
            }
        }
    }

    /// Each player told what E would use for them now, when it changed (the page glows on it).
    pub(crate) fn tell_uses(&mut self) {
        for k in 0..self.players.len() {
            let now = self.use_json(k, self.usable(k));
            if now != self.players[k].use_told {
                let msg = json!({"t": "use", "u": now}).to_string();
                let _ = self.players[k].tx.send(Out::Text(msg));
                self.players[k].use_told = now;
            }
        }
    }
}

#[cfg(test)]
impl Game {
    /// Player `k` turned to look at `at` from their eyes (tests, D-115).
    pub(crate) fn look_at(&mut self, k: usize, at: Vec3) {
        let Some((eye, _)) = self.look_of(k) else {
            return;
        };
        let d = at - eye;
        self.players[k].input.yaw = (-d.x).atan2(-d.z);
        self.players[k].input.pitch = d.y.atan2(d.with_y(0.0).length());
    }

    /// Where a door of `car` is (tests): its box's side by the driver's seat (`n` none) or
    /// passenger seat `n`, a little over the seat.
    pub(crate) fn door_at(&self, car: Car, n: Option<usize>) -> Vec3 {
        match car {
            Car::Jolt(slot) => {
                let v = &self.vehs[slot];
                let (lo, hi) = v.bounds;
                let seat = match n {
                    None => v
                        .file
                        .panels
                        .iter()
                        .find(|p| p.id == "seat_l")
                        .map_or(Vec3::from(SEAT), |p| Vec3::from(p.at)),
                    Some(n) => Self::passenger_panels(&v.file)
                        .get(n)
                        .map_or(Vec3::ZERO, |p| Vec3::from(p.at)),
                };
                let x = if seat.x >= 0.0 && n.is_none() || seat.x > 0.0 {
                    hi.x
                } else {
                    lo.x
                };
                let y = (seat.y + 0.3).clamp(lo.y + 0.1, hi.y - 0.1);
                let (cp, cr) = pose(&self.world, v.built.chassis).expect("the car");
                cp + cr * Vec3::new(x * 0.98, y, seat.z)
            }
            Car::Beam(c) => {
                let body = &self.beams[c].body;
                let (o, r) = body.frame();
                let pts = body.local_points();
                let lo = pts
                    .iter()
                    .fold(Vec3::splat(f32::INFINITY), |a, &p| a.min(p));
                let hi = pts
                    .iter()
                    .fold(Vec3::splat(f32::NEG_INFINITY), |a, &p| a.max(p));
                let z = r.inverse() * (body.at("seatr") - o);
                let z = if z.z.is_finite() { z.z } else { 0.0 };
                let x = if n.is_none() { hi.x } else { lo.x };
                o + r * Vec3::new(x * 0.98, (lo.y + hi.y) / 2.0, z)
            }
        }
    }

    /// Passenger `k` out by looking toward their door and E (tests, D-115).
    pub(crate) fn leave_by_door(&mut self, k: usize) {
        let (Some(car), Some(side)) = (self.riding(k), self.rider_side(k)) else {
            return;
        };
        let Some((_, r)) = self.car_pose(car) else {
            return;
        };
        let f = r * Vec3::Z;
        let yaw = self.players[k].input.yaw;
        self.players[k].input.yaw = (-f.x).atan2(-f.z) + side * 1.2;
        self.players[k].input.act += 1;
        self.step();
        self.players[k].input.yaw = yaw;
        // (out along a path walked to its end, D-193)
        self.settle_transits();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seats::tests::{in_by_e, press_e, put, two_aboard};

    fn game(n: usize) -> (Game, Vec<Receiver<Out>>) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let mut rxs = Vec::new();
        for _ in 0..n {
            let (tx, rx) = mpsc::channel();
            g.join(tx);
            rxs.push(rx);
        }
        // (the muscle car, the garage, the lot's small cars and the bus are made at the first
        // step, D-110, D-109, D-111)
        g.step();
        (g, rxs)
    }

    /// Player `k` stood at `at` (on the floor there), still, a few ticks.
    fn stand(g: &mut Game, k: usize, at: Vec3) {
        put(g, k, at);
        for _ in 0..10 {
            g.step();
        }
    }

    fn eye(g: &Game, k: usize) -> Vec3 {
        g.look_of(k).expect("on foot").0
    }

    /// Player `k` looking straight up, standing where they are.
    fn look_up(g: &mut Game, k: usize) {
        g.players[k].input.pitch = 1.4;
    }

    /// Whether `rx` was sent text with `what` in it since last drained.
    fn told(rx: &Receiver<Out>, what: &str) -> bool {
        std::iter::from_fn(|| rx.try_recv().ok()).any(|m| match m {
            Out::Text(t) => t.contains(what),
            _ => false,
        })
    }

    fn drain(rx: &Receiver<Out>) {
        while rx.try_recv().is_ok() {}
    }

    /// The lot's sedan: its slot.
    fn sedan(g: &Game) -> usize {
        g.lot_slots()
            .into_iter()
            .find(|&s| g.vehs[s].model == "sedan")
            .expect("the lot's sedan")
    }

    /// A point `out` m out from car `slot`'s side `side` (its left 1), at its middle along, on
    /// the floor.
    fn beside(g: &Game, slot: usize, side: f32, out: f32) -> Vec3 {
        let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let (lo, hi) = g.vehs[slot].bounds;
        let edge = if side > 0.0 { hi.x } else { lo.x };
        p + r * Vec3::new(edge + side * out, 0.0, 0.0)
    }

    /// The bus parked on a floor of its own, its door shut: the game and its slot.
    fn bus_alone() -> (Game, usize, Vec<Receiver<Out>>) {
        let (mut g, rxs) = game(2);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(150.0, 1.0, 1500.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let slot = g.vehs.iter().position(|v| v.model == "bus").unwrap();
        let group = g.vehs[slot].group;
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path("bus"))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(
            "bus",
            file,
            group,
            Vec3::new(1000.0, 0.0, -1400.0),
            0.0,
            false,
            None,
        )
        .unwrap();
        g.bus_doors(slot, false);
        for _ in 0..120 {
            g.step();
        }
        (g, slot, rxs)
    }

    /// Player `k` stood in bus `slot` at `at` (its frame, on its floor).
    fn in_bus_at(g: &mut Game, slot: usize, k: usize, at: Vec3) {
        let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let feet = p + r * Vec3::new(at.x, 0.19, at.z);
        let cid = g.players[k].character.unwrap();
        let _ = g.world.character_mut(cid).unwrap().set_position(v3(feet));
        let _ = g.world.refresh_character_contacts(cid, &QueryFilter::new());
        g.players[k].vel = Vec3::ZERO;
        for _ in 0..10 {
            g.step();
        }
    }

    fn leaf_mid(g: &Game, slot: usize) -> Vec3 {
        g.bus_doorway(slot).expect("its door").0
    }

    /// D-115: each kind of thing E uses, used by looking at it within reach, and nothing done
    /// looking away (straight up) from where you stand just as near: a car's driver's door, the
    /// passenger door of a car someone drives, a beam car, a gun on the ground, the terminal, a
    /// bay's painted square, the garage door and a lane's board at the range.
    #[test]
    fn e_uses_what_you_look_at() {
        let (mut g, rxs) = game(2);
        let mut rows = Vec::new();
        // a car: its driver's door
        let s = sedan(&g);
        let at = beside(&g, s, 1.0, 0.9);
        stand(&mut g, 0, at);
        look_up(&mut g, 0);
        let away = g.usable(0);
        press_e(&mut g, 0);
        let away_did = g.players[0].mode != Mode::Walk;
        let door = g.door_at(Car::Jolt(s), None);
        g.look_at(0, door);
        let at = g.usable(0);
        let d = eye(&g, 0).distance(door);
        // (its door shut: E opens it, and E again gets you in, D-172)
        in_by_e(&mut g, 0);
        let did = g.players[0].mode == Mode::Drive { veh: s };
        rows.push(("a sedan's driver's door", d, away, away_did, at, did));
        // (driving it now) the passenger door, for the other
        g.vehs[s].ign.run = Run::On;
        let at = beside(&g, s, -1.0, 0.9);
        stand(&mut g, 1, at);
        look_up(&mut g, 1);
        let away = g.usable(1);
        press_e(&mut g, 1);
        let away_did = g.riding(1).is_some();
        let door = g.door_at(Car::Jolt(s), Some(0));
        g.look_at(1, door);
        let at = g.usable(1);
        let d = eye(&g, 1).distance(door);
        in_by_e(&mut g, 1);
        let did = g.riding(1) == Some(Car::Jolt(s));
        rows.push(("its passenger door, it driven", d, away, away_did, at, did));
        g.leave_by_door(1);
        g.out_by_door(0);
        assert!(g.players[0].mode == Mode::Walk && g.players[1].mode == Mode::Walk);
        // a beam car (the v4 jeep)
        let c = g.beams.iter().position(|b| b.model == "jeep4").unwrap();
        let (o, r) = g.beams[c].body.frame();
        stand(&mut g, 0, o + r * Vec3::new(1.7, 0.0, 0.0));
        look_up(&mut g, 0);
        let away = g.usable(0);
        press_e(&mut g, 0);
        let away_did = g.players[0].mode != Mode::Walk;
        let door = g.door_at(Car::Beam(c), None);
        g.look_at(0, door);
        let at = g.usable(0);
        let d = eye(&g, 0).distance(door);
        press_e(&mut g, 0);
        let did = g.players[0].mode == Mode::Beam { car: c };
        rows.push(("the v4 jeep's driver's side", d, away, away_did, at, did));
        g.out_by_door(0);
        // a gun on the ground (the spell circle's pistol, D-29)
        let gun = g.gun_spot();
        let gun_at = |g: &Game| {
            g.guns
                .iter()
                .filter_map(|&(o, _)| g.objs[o].body.and_then(|b| pose(&g.world, b)))
                .map(|p| p.0)
                .min_by(|a, b| a.distance(gun).total_cmp(&b.distance(gun)))
                .unwrap()
        };
        let lies = gun_at(&g);
        stand(&mut g, 0, lies + Vec3::new(1.2, 0.0, 0.0));
        look_up(&mut g, 0);
        let away = g.usable(0);
        press_e(&mut g, 0);
        let away_did = g.players[0].gun.is_some();
        g.look_at(0, lies);
        let at = g.usable(0);
        let d = eye(&g, 0).distance(lies);
        press_e(&mut g, 0);
        let did = g.players[0].gun.is_some();
        rows.push(("a pistol on the ground", d, away, away_did, at, did));
        // the auto shop's terminal (D-36)
        let shop = g.city.shop.clone().unwrap();
        let k = Vec3::from(shop.kiosk);
        stand(&mut g, 0, Vec3::new(k.x, 0.2, k.z - 1.0));
        look_up(&mut g, 0);
        let away = g.usable(0);
        drain(&rxs[0]);
        press_e(&mut g, 0);
        let away_did = told(&rxs[0], "\"t\":\"shop\"");
        g.look_at(0, k);
        let at = g.usable(0);
        let d = eye(&g, 0).distance(k);
        press_e(&mut g, 0);
        let did = told(&rxs[0], "\"t\":\"shop\"");
        rows.push(("the terminal", d, away, away_did, at, did));
        // a bay's painted square (D-41): the v4 jeep's, which the lot answers
        let lot = g.city.lot.clone().unwrap();
        let b = &lot.bays[3];
        let spot = Vec3::from(b.spot);
        let toward = if b.heading == 0.0 { 1.0 } else { -1.0 };
        stand(&mut g, 0, spot + Vec3::Z * toward * 1.0);
        look_up(&mut g, 0);
        let away = g.usable(0);
        drain(&rxs[0]);
        press_e(&mut g, 0);
        let away_did = told(&rxs[0], "\"t\":\"said\"");
        g.look_at(0, spot);
        let at = g.usable(0);
        let d = eye(&g, 0).distance(spot);
        press_e(&mut g, 0);
        let did = told(&rxs[0], "\"t\":\"said\"");
        rows.push(("a bay's painted square", d, away, away_did, at, did));
        // the garage door (D-110)
        let (door_at, out) = {
            let gar = g.garage.as_ref().expect("a garage");
            (gar.door_at, gar.out)
        };
        stand(&mut g, 0, door_at + out * 1.4);
        look_up(&mut g, 0);
        let away = g.usable(0);
        press_e(&mut g, 0);
        let away_did = g.garage.as_ref().unwrap().open;
        let handle = door_at + Vec3::Y * 1.0;
        g.look_at(0, handle);
        let at = g.usable(0);
        let d = eye(&g, 0).distance(handle);
        press_e(&mut g, 0);
        let did = g.garage.as_ref().unwrap().open;
        rows.push(("the garage door", d, away, away_did, at, did));
        // a lane's board at the range (D-70), a count on it first
        let board = g.range.lanes[0].board;
        stand(&mut g, 0, Vec3::new(board.x - 1.2, 0.0, board.z));
        // (stepping onto a lane clears its count, D-70: a count on it once there)
        g.range.counts[0].shots = 3;
        look_up(&mut g, 0);
        g.players[0].input.yaw = std::f32::consts::FRAC_PI_2;
        let away = g.usable(0);
        press_e(&mut g, 0);
        let away_did = g.range.counts[0].shots == 0;
        g.look_at(0, board);
        let at = g.usable(0);
        let d = eye(&g, 0).distance(board);
        press_e(&mut g, 0);
        let did = g.range.counts[0].shots == 0;
        rows.push(("a lane's board", d, away, away_did, at, did));
        for (what, d, away, away_did, at, did) in &rows {
            println!(
                "LOOK E: {what}: looked at from {d:.2} m, E would {at:?}, did it {did}; looking up, E would {away:?}, did it {away_did}"
            );
        }
        for (what, _, away, away_did, at, did) in rows {
            assert!(at.is_some() && did, "{what}: looked at, E did nothing");
            assert!(
                away.is_none() && !away_did,
                "{what}: looked away, E did something"
            );
        }
    }

    /// D-115, the bus (the owner: "so for the bus, where you are looking should determine whether
    /// to drive or use the doors"): from beside its seat, looking at the folding door works the
    /// door and looking at the wheel takes it; outside, the door is in the way of the seat and E
    /// there opens it; up its steps, the seat; there, looking at the open doorway shuts it; the
    /// emergency door, from inside; looking up from each, nothing.
    #[test]
    fn the_bus_by_where_you_look() {
        let (mut g, slot, _rxs) = bus_alone();
        // beside the seat, between it and the steps (where its driver stands up, D-111)
        in_bus_at(&mut g, slot, 0, Vec3::new(-0.05, 0.0, 1.9));
        look_up(&mut g, 0);
        let up = g.usable(0);
        let door = leaf_mid(&g, slot);
        g.look_at(0, door);
        let at_door = g.usable(0);
        let (wheel, _, _) = g.bus_wheel(slot).unwrap();
        g.look_at(0, wheel);
        let at_wheel = g.usable(0);
        let (d_door, d_wheel) = (eye(&g, 0).distance(door), eye(&g, 0).distance(wheel));
        // E at the door: it opens, you stay on foot
        g.look_at(0, door);
        press_e(&mut g, 0);
        let opened = g.vehs[slot].doors_open && g.players[0].mode == Mode::Walk;
        for _ in 0..90 {
            g.step();
        }
        // E at the wheel: driving, the door as it was
        g.look_at(0, wheel);
        press_e(&mut g, 0);
        let drove = g.players[0].mode == Mode::Drive { veh: slot } && g.vehs[slot].doors_open;
        println!(
            "LOOK BUS: beside the seat, the door {d_door:.2} m off, the wheel {d_wheel:.2} m: looking at the door {at_door:?}, at the wheel {at_wheel:?}, up {up:?}; E at the door opened it {opened}, E at the wheel drove {drove}"
        );
        assert_eq!(at_door, Some(Use::BusDoor(slot)));
        assert_eq!(at_wheel, Some(Use::BusWheel(slot)));
        assert_eq!(up, None);
        assert!(opened && drove);
        // the driver shuts it looking right (D-111), and out by the door
        g.players[0].input.look = [-1.2, 0.0];
        let seat_door = g.usable(0);
        press_e(&mut g, 0);
        g.players[0].input.look = [0.0, 0.0];
        for _ in 0..90 {
            g.step();
        }
        let shut = !g.vehs[slot].doors_open;
        g.out_by_door(0);
        assert_eq!(seat_door, Some(Use::BusDoor(slot)));
        assert!(shut && g.players[0].mode == Mode::Walk);
        // outside the shut door, looking at the seat through it: the door is met first
        let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let outside = (p + r * Vec3::new(-1.9, 0.0, 1.95)).with_y(p.y - 0.69);
        let cid = g.players[1].character.unwrap();
        let _ = g
            .world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(outside));
        for _ in 0..10 {
            g.step();
        }
        g.look_at(1, wheel);
        let through_shut = g.usable(1);
        press_e(&mut g, 1);
        for _ in 0..90 {
            g.step();
        }
        let opened_outside = g.vehs[slot].doors_open;
        // open, up its steps the seat is seen, the doorway behind
        in_bus_at(&mut g, slot, 1, Vec3::new(-0.3, 0.0, 1.95));
        g.look_at(1, g.bus_wheel(slot).unwrap().0);
        let through_open = g.usable(1);
        let d_out = eye(&g, 1).distance(g.bus_wheel(slot).unwrap().0);
        println!(
            "LOOK BUS: outside the shut door looking at the seat {through_shut:?}; E opened it {opened_outside}; open, at the top of its steps looking at the seat {d_out:.2} m off {through_open:?}"
        );
        assert_eq!(through_shut, Some(Use::BusDoor(slot)));
        assert!(opened_outside);
        assert_eq!(through_open, Some(Use::BusWheel(slot)));
        // and from there, looking at the open doorway: E shuts it
        let doorway = leaf_mid(&g, slot);
        g.look_at(1, doorway);
        let at_open = g.usable(1);
        press_e(&mut g, 1);
        let shut_inside = !g.vehs[slot].doors_open && g.players[1].mode == Mode::Walk;
        println!(
            "LOOK BUS: from there looking at the open doorway {at_open:?}; E shut it {shut_inside}"
        );
        assert_eq!(at_open, Some(Use::BusDoor(slot)));
        assert!(shut_inside);
        // the emergency door from inside
        in_bus_at(&mut g, slot, 1, Vec3::new(0.0, 0.0, -6.0));
        look_up(&mut g, 1);
        let up = g.usable(1);
        press_e(&mut g, 1);
        let latched_up = g.bus_rear_door(slot).is_some();
        let (rear, _, _) = g.bus_rear_door(slot).unwrap();
        g.look_at(1, rear);
        let at_rear = g.usable(1);
        press_e(&mut g, 1);
        let latched = g.bus_rear_door(slot).is_some();
        println!(
            "LOOK BUS: at the back, looking up {up:?} (still latched {latched_up}); at the emergency door {at_rear:?}, latched after E {latched}"
        );
        assert!(up.is_none() && latched_up);
        assert_eq!(at_rear, Some(Use::BusRear(slot)));
        assert!(!latched && g.players[1].mode == Mode::Walk);
    }

    /// D-115: riders standing anywhere along the bus's aisle, looking every way, are offered its
    /// seat only looking at it (its seat and wheel), and from two rows back not at all; what they
    /// are offered, counted.
    #[test]
    fn riders_in_the_aisle_are_never_put_in_the_seat() {
        let (mut g, slot, _rxs) = bus_alone();
        let mut found: std::collections::BTreeMap<String, u32> = Default::default();
        let (mut looks, mut wrong, mut farthest) = (0, 0, f32::NAN);
        for i in 0..=12 {
            let z = 0.6 - i as f32 * 0.55;
            in_bus_at(&mut g, slot, 1, Vec3::new(0.0, 0.0, z));
            for yi in 0..16 {
                for pi in 0..5 {
                    g.players[1].input.yaw = yi as f32 * std::f32::consts::TAU / 16.0;
                    g.players[1].input.pitch = -1.2 + pi as f32 * 0.6;
                    let u = g.usable(1);
                    looks += 1;
                    if u == Some(Use::BusWheel(slot)) {
                        // (looked at: the look passes its seat and wheel within the slack)
                        let (eye, dir) = g.look_of(1).unwrap();
                        let (c, q, h) = g.bus_wheel(slot).unwrap();
                        let (gap, _) = Form::Block(c, q, h).nearest(eye, dir, USE_REACH);
                        if gap > USE_SLACK || z < -0.5 {
                            wrong += 1;
                        }
                        farthest = if farthest.is_nan() {
                            z
                        } else {
                            farthest.min(z)
                        };
                    }
                    let name = match u {
                        None => "nothing".to_string(),
                        Some(u) => format!("{u:?}")
                            .split([' ', '(', '{'])
                            .next()
                            .unwrap()
                            .to_string(),
                    };
                    *found.entry(name).or_default() += 1;
                }
            }
        }
        println!(
            "LOOK AISLE: {looks} looks from 13 places along the aisle (0.6 m ahead of its middle to 6.0 m behind): {found:?}; the seat offered only looking at it, from {farthest:.2} m along at the farthest back; offered otherwise {wrong}"
        );
        assert!(wrong == 0 && !found.contains_key("Drive"));
    }

    /// D-115: of two things within reach, the one looked at: a gun on the ground beside a car's
    /// door, and two cars side by side.
    #[test]
    fn the_one_looked_at_of_two_near() {
        let (mut g, _rxs) = game(1);
        let s = sedan(&g);
        // a pistol 0.5 m out from the sedan's driver's door, you 1.4 m out
        let (p, r) = pose(&g.world, g.vehs[s].built.chassis).unwrap();
        let lies = beside(&g, s, 1.0, 0.5);
        let floor = g.floor_at(lies.x, lies.z, p.y + 1.0);
        g.lay_gun(
            lies.with_y(floor + 0.05),
            r,
            crate::guns::Gun::full(crate::guns::Kind::Rifle),
            true,
        )
        .unwrap();
        for _ in 0..30 {
            g.step();
        }
        let gun_obj = g.guns.last().unwrap().0;
        let gun = g.objs[gun_obj]
            .body
            .and_then(|b| pose(&g.world, b))
            .unwrap()
            .0;
        let at = beside(&g, s, 1.0, 1.4);
        stand(&mut g, 0, at);
        let door = g.door_at(Car::Jolt(s), None);
        g.look_at(0, gun);
        let at_gun = g.usable(0);
        g.look_at(0, door);
        let at_door = g.usable(0);
        let (dg, dd) = (eye(&g, 0).distance(gun), eye(&g, 0).distance(door));
        g.look_at(0, gun);
        press_e(&mut g, 0);
        let took = g.players[0].gun.is_some() && g.players[0].mode == Mode::Walk;
        g.look_at(0, door);
        in_by_e(&mut g, 0);
        let drove = g.players[0].mode == Mode::Drive { veh: s };
        println!(
            "LOOK TWO: a rifle on the ground {dg:.2} m off and the sedan's door {dd:.2} m: looking at the rifle {at_gun:?}, at the door {at_door:?}; E took the rifle {took}, then got in {drove}"
        );
        assert!(matches!(at_gun, Some(Use::Gun(_))));
        // (its driver's door, shut: E opens it, D-172)
        assert!(
            matches!(at_door, Some(Use::CarDoor { slot, .. }) if slot == s),
            "{at_door:?}"
        );
        assert!(took && drove);
        g.out_by_door(0);
        // two cars side by side on a floor of their own, 1.6 m between them, you between them
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 60.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, -1300.0))
                    .friction(0.9),
            )
            .unwrap();
        let mut pair = Vec::new();
        for (model, x) in [("sedan", 998.3), ("police", 1001.7)] {
            let slot = g.vehs.iter().position(|v| v.model == model).unwrap();
            let group = g.vehs[slot].group;
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
            tune(&mut file);
            g.despawn_vehicle(slot);
            g.spawn_vehicle(
                model,
                file,
                group,
                Vec3::new(x, 0.0, -1300.0),
                0.0,
                false,
                None,
            )
            .unwrap();
            pair.push(slot);
        }
        for _ in 0..60 {
            g.step();
        }
        let (a, b) = (pair[0], pair[1]);
        let (pa, pb) = (
            g.body_at(g.vehs[a].built.chassis),
            g.body_at(g.vehs[b].built.chassis),
        );
        stand(&mut g, 0, (pa + pb) / 2.0);
        // (each one's door on the side toward you)
        let toward = |g: &Game, s: usize, other: Vec3| {
            let (p, r) = pose(&g.world, g.vehs[s].built.chassis).unwrap();
            let side = if (r.inverse() * (other - p)).x > 0.0 {
                1.0
            } else {
                -1.0
            };
            let (lo, hi) = g.vehs[s].bounds;
            p + r * Vec3::new(if side > 0.0 { hi.x } else { lo.x }, 0.3, 0.0)
        };
        let (da, db) = (toward(&g, a, pb), toward(&g, b, pa));
        g.look_at(0, da);
        let at_a = g.usable(0);
        g.look_at(0, db);
        let at_b = g.usable(0);
        println!(
            "LOOK TWO: between the {} and the {} ({:.2} m apart, their doors {:.2} and {:.2} m from the eyes): looking at the one {at_a:?}, at the other {at_b:?}",
            g.vehs[a].model,
            g.vehs[b].model,
            (pa - pb).with_y(0.0).length(),
            eye(&g, 0).distance(da),
            eye(&g, 0).distance(db)
        );
        // (its door, shut, or the seat behind it, D-172)
        assert!(
            matches!(at_a, Some(Use::Drive { slot, .. } | Use::CarDoor { slot, .. }) if slot == a)
        );
        assert!(
            matches!(at_b, Some(Use::Drive { slot, .. } | Use::CarDoor { slot, .. }) if slot == b)
        );
    }

    /// D-115: how far E reaches by looking: a pistol on flat ground, walked away from along the
    /// ground looking at it; a sedan's driver's door, walked away from looking at it a little over
    /// its seat.
    #[test]
    fn how_far_the_look_reaches() {
        let (mut g, _rxs) = game(1);
        let s = sedan(&g);
        let door = g.door_at(Car::Jolt(s), None);
        let mut door_far = 0.0f32;
        for i in 0..60 {
            let out = 0.2 + i as f32 * 0.05;
            let at = beside(&g, s, 1.0, out);
            put(&mut g, 0, at);
            g.step();
            g.look_at(0, door);
            // (its door, shut, or the seat behind it, D-172)
            if matches!(g.usable(0), Some(Use::Drive { .. } | Use::CarDoor { .. })) {
                door_far = out;
            }
        }
        let gun = g.gun_spot();
        let lies = g
            .guns
            .iter()
            .filter_map(|&(o, _)| g.objs[o].body.and_then(|b| pose(&g.world, b)))
            .map(|p| p.0)
            .min_by(|a, b| a.distance(gun).total_cmp(&b.distance(gun)))
            .unwrap();
        let mut gun_far = 0.0f32;
        let mut gun_eye = 0.0f32;
        for i in 0..60 {
            let out = 0.3 + i as f32 * 0.05;
            put(&mut g, 0, lies + Vec3::new(out, 0.0, 0.0));
            g.step();
            g.look_at(0, lies);
            if let Some(Use::Gun(i)) = g.usable(0) {
                gun_far = out;
                gun_eye = eye(&g, 0).distance(lies);
                let _ = i;
            }
        }
        println!(
            "LOOK REACH: the sedan's driver's door from up to {door_far:.2} m out from its side; the spell circle's pistol from up to {gun_far:.2} m along the ground ({gun_eye:.2} m from the eyes); reach {USE_REACH} m from the eyes, slack {USE_SLACK} m"
        );
        assert!(door_far > 1.2 && door_far < USE_REACH + 0.3);
        assert!(gun_far > 1.2 && gun_far < USE_REACH + 0.2);
    }

    /// D-115: a passenger gets out looking toward their door; looking ahead, E does nothing.
    #[test]
    fn a_passenger_gets_out_looking_at_their_door() {
        let (mut g, car) = two_aboard("sedan");
        press_e(&mut g, 1);
        assert_eq!(g.riding(1), Some(car), "seated by looking at the door");
        let (_, r) = g.car_pose(car).unwrap();
        let f = r * Vec3::Z;
        g.players[1].input.yaw = (-f.x).atan2(-f.z);
        let ahead = g.usable(1);
        press_e(&mut g, 1);
        let stayed = g.riding(1) == Some(car);
        g.players[1].input.yaw = (-f.x).atan2(-f.z) - 1.2;
        let right = g.usable(1);
        press_e(&mut g, 1);
        let out = g.players[1].mode == Mode::Walk;
        println!(
            "LOOK SEAT: a passenger looking ahead {ahead:?}, stayed {stayed}; looking right {right:?}, out {out}"
        );
        assert!(ahead.is_none() && stayed);
        assert_eq!(right, Some(Use::Leave));
        assert!(out);
    }

    /// The page glows on what the server says E would use (D-115): it keeps no reaches of its
    /// own, it is told on `use`, and it draws every kind the server sends.
    #[test]
    fn the_glow_is_on_what_e_would_use() {
        let page = std::fs::read_to_string(repo_root().join("crates/play/web/index.html"))
            .expect("the page");
        for gone in [
            "const E_REACH",
            "function eTarget",
            "function eDoor",
            "BUS_ENTER",
        ] {
            assert!(!page.contains(gone), "the page still has {gone}");
        }
        assert!(page.contains("m.t === 'use'"), "the page hears `use`");
        let from = &page[page.find("function eFrom(u)").expect("eFrom")..];
        let from = &from[..from.find("\n}\n").unwrap()];
        let show = &page[page.find("function showE(t, now)").expect("showE")..];
        let show = &show[..show.find("\n}\n").unwrap()];
        let (mut g, _rxs) = game(1);
        let s = sedan(&g);
        let b = g.vehs.iter().position(|v| v.model == "bus").unwrap();
        let van = g.vehs.iter().position(|v| v.model == "van").unwrap();
        let mut kinds = Vec::new();
        for u in [
            Use::Drive {
                slot: s,
                door: None,
            },
            Use::Drive {
                slot: s,
                door: Some(0),
            },
            Use::Beam { car: 0, door: None },
            Use::Shotgun {
                car: Car::Jolt(s),
                n: 0,
            },
            Use::BusDoor(b),
            Use::BusWheel(b),
            Use::BusRear(b),
            Use::VanDoor(van, crate::van::VanDoor::Back),
            Use::Gun(0),
            Use::Kiosk,
            Use::Dealer,
            Use::Pits,
            Use::Spot(0),
            Use::Garage,
            Use::Lane(0),
            Use::Sun,
            Use::Court(0),
            Use::RaceClear,
            Use::RaceStart,
            Use::RaceLess,
            Use::RaceMore,
            Use::Rival,
            Use::Help(0),
            Use::HospitalPits,
            Use::Vend,
            Use::Out,
            Use::Leave,
        ] {
            if matches!(u, Use::Out | Use::Leave) {
                continue;
            }
            let j = g.use_json(0, Some(u));
            let k = j["k"]
                .as_str()
                .unwrap_or_else(|| panic!("{u:?}: {j}"))
                .to_string();
            kinds.push(k);
        }
        // (seated: the driver's door, a ride with no door's peg)
        g.enter_vehicle(0, s).unwrap();
        g.players[0].input.look = [1.2, 0.0];
        kinds.push(
            g.use_json(0, g.usable(0))["k"]
                .as_str()
                .unwrap()
                .to_string(),
        );
        for k in kinds.iter().chain(["peg".to_string()].iter()) {
            let quoted = format!("'{k}'");
            assert!(from.contains(&quoted), "eFrom does not take {k}");
            assert!(
                show.contains(&quoted) || k == "spot" || k == "door" || k == "board",
                "showE does not draw {k}"
            );
        }
        kinds.sort();
        kinds.dedup();
        println!("LOOK PAGE: the kinds told and drawn: {kinds:?}");
    }

    /// D-115: what the look costs, on this thread's CPU: E's (`usable`) and the glow's (each
    /// snapshot, `tell_uses`), in the car lot among its cars, in the bus's aisle and in the street.
    #[test]
    fn what_the_look_costs() {
        let (mut g, _rxs) = game(1);
        let s = sedan(&g);
        let mut rows = Vec::new();
        let places: Vec<(&str, Vec3, Vec3)> = {
            let door = g.door_at(Car::Jolt(s), None);
            let bus = g.vehs.iter().position(|v| v.model == "bus").unwrap();
            let (bp, br) = pose(&g.world, g.vehs[bus].built.chassis).unwrap();
            let spawn = Vec3::from(g.city.spawn);
            vec![
                ("by the lot's sedan", beside(&g, s, 1.0, 0.9), door),
                (
                    "in the lot's bus",
                    bp + br * Vec3::new(0.0, 0.19, -1.0),
                    bp + br * Vec3::new(-1.19, 1.0, 1.95),
                ),
                (
                    "where players start",
                    spawn,
                    spawn + Vec3::new(0.0, 0.5, -3.0),
                ),
            ]
        };
        for (name, at, look) in places {
            if name.contains("bus") {
                let cid = g.players[0].character.unwrap();
                let _ = g.world.character_mut(cid).unwrap().set_position(v3(at));
                for _ in 0..10 {
                    g.step();
                }
            } else {
                stand(&mut g, 0, at);
            }
            g.look_at(0, look);
            let what = g.usable(0);
            let n = 2000;
            let t0 = crate::smart::cpu_ns();
            let mut found = 0;
            for _ in 0..n {
                found += std::hint::black_box(g.usable(0)).is_some() as u32;
            }
            let per = (crate::smart::cpu_ns() - t0) as f64 / n as f64 / 1000.0;
            let t0 = crate::smart::cpu_ns();
            for _ in 0..n {
                g.players[0].use_told = Value::Null;
                g.tell_uses();
            }
            let told = (crate::smart::cpu_ns() - t0) as f64 / n as f64 / 1000.0;
            rows.push((name, what, found, per, told));
        }
        for (name, what, found, per, told) in &rows {
            println!(
                "LOOK COST: {name} ({what:?}, found {found} of 2000): E's look {per:.1} µs; the glow's, told each time {told:.1} µs"
            );
        }
        for (_, _, _, per, told) in rows {
            assert!(per < 500.0 && told < 500.0);
        }
    }
}
