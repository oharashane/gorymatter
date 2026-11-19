//! The auto shop and the burger place at work (D-36), and the dealership's terminal (D-128).
//!
//! The owner, 2026-11-02: "an auto shop building, where we can drive in a car to get fixed,
//! and also have a little computer or buttons or something to just have it build a new car /
//! could be cool to customize colors as well"; "a mcdonalds restaurant with a drive thru, and
//! have a character that looks like donald trump operating the drive thru and handing you a
//! cheeseburger as you drive thru".
//!
//! The one at the window is drawn, not a body: nothing hits him, nothing he does is physics,
//! and nothing can hurt him (he is not a target).
//!
//! Since D-128 (the owner, 2026-11-07: "autoshop should change to fix and color only, dealership
//! can create on demand though") the auto shop's terminal paints the car standing in its paint
//! bay (the pad it built on, until then) or its repair bay, and nothing more; the terminal that
//! builds a car stands in the dealership's showroom on the outskirts (`city::Dealer`), with its
//! own pad facing out of its door, the same list and the same limits.

use super::*;

/// Whether a body's middle at `p` stands on a terminal's pad at `pad` (its floor's middle): within
/// 3 m of its middle across, and on its floor, not over or under it (the helicopter on the
/// dealership's roof over the showroom's pad since D-152 is 7 m up).
fn on_pad(p: Vec3, pad: Vec3) -> bool {
    (p - pad).with_y(0.0).length() < 3.0 && (p.y - pad.y).abs() < 3.0
}
use std::collections::HashSet;

/// What the dealership's terminal builds (D-128; the auto shop's, until then): the model and what
/// the menu calls it.
/// (The owner, 2026-11-03: "i want to build the dualie in the auto shop too", "and jeep4". And
/// D-113, 2026-11-05: "the garage needs to be able to create the tuktuk, challenger, honda,
/// station wagon, but not the track car or the 18 wheeler", and "garage should build the mini,
/// but not the bus". And D-137, 2026-11-08: "dealership should stop producing police cars but not
/// plow trucks / no monster trucks, dump trucks, 18 wheelers, helicopters at dealership". And D-141's
/// addition, 2026-11-10: "the dealership should be able to make one", the lowrider. And D-155: the
/// stretch limo, built with its back half welded on, as the lowrider was added.)
pub(crate) const SHOP_MODELS: [(&str, &str); 20] = [
    ("jeep", "jeep"),
    ("jeep2", "jeep, v2"),
    ("jeep3", "jeep, v3 (beams)"),
    ("jeep4", "jeep, v4 (beams)"),
    ("sedan", "sedan"),
    ("motorbike", "motorbike"),
    ("cyber", "cyber truck"),
    ("dually", "dually"),
    ("tuktuk", "tuk tuk"),
    ("muscle", "muscle car"),
    ("hatch", "hatchback"),
    ("wagon", "station wagon"),
    ("mini", "mini"),
    // (D-117: the sports saloon and the rally car, as the lot's cars)
    ("saloon", "sports saloon"),
    ("rally", "rally car"),
    // (D-118: the work trucks, as the lot's)
    ("pickup", "pickup"),
    ("van", "cargo van"),
    // (D-141's addition: the lowrider)
    ("lowrider", "lowrider"),
    // (D-155: the stretch limo)
    ("limo", "stretch limo"),
    // (D-145: the roadster, the showroom's own)
    ("roadster", "roadster"),
];
/// What the race track's pit garage's terminal builds (D-136; the owner: "the garage should be
/// able to create cars, including track cars and rally cars, and 18 wheelers (maybe)", and "no
/// racing helicopters"): the track car and the rally car first, the dealership's list, and the
/// 18-wheeler (`semi`, built with its trailer coupled). Never the helicopter.
pub(crate) const PIT_MODELS: [(&str, &str); 21] = [
    ("trackcar", "track car"),
    ("rally", "rally car"),
    ("muscle", "muscle car"),
    ("saloon", "sports saloon"),
    ("sedan", "sedan"),
    ("hatch", "hatchback"),
    ("mini", "mini"),
    ("wagon", "station wagon"),
    ("police", "police car"),
    ("cyber", "cyber truck"),
    ("pickup", "pickup"),
    ("van", "cargo van"),
    ("dually", "dually"),
    ("tuktuk", "tuk tuk"),
    ("motorbike", "motorbike"),
    ("jeep", "jeep"),
    ("jeep2", "jeep, v2"),
    ("jeep3", "jeep, v3 (beams)"),
    ("jeep4", "jeep, v4 (beams)"),
    ("semi", "18-wheeler"),
    // (D-145's addition, the owner: "yes let's see a police roadster, and pit garage can create
    // roadsters")
    ("roadster", "roadster"),
];
/// Where a terminal builds: its pad's middle on the floor, the way a car built there faces
/// (degrees), what it builds, and what to call it.
#[derive(Clone)]
pub(crate) struct Pad {
    pub at: [f32; 3],
    pub heading: f32,
    pub models: &'static [(&'static str, &'static str)],
    pub place: &'static str,
}
/// A vehicle still in the repair bay this long is made new (ticks); still: slower than
/// `REPAIR_STILL` m/s to begin, held there by its brakes while it is fixed.
const REPAIR_TICKS: u32 = 150;
const REPAIR_STILL: f32 = 0.6;
/// A vehicle is fixed only when it is worn (`worn`), by what a knock leaves in it: a crush
/// mount given more than `WORN_CRUSH` m, a frame's end bent more than `WORN_BEND` degrees, a
/// hinged panel turned more than `WORN_FOLD` degrees. New ones of each kind standing in the
/// bay (the test, 30 s, slower than `REPAIR_STILL`): crushed 0.0000 m, a frame's end at most
/// 1.41° (jeep2's), a hinged panel at most 2.54° (the police car's boot lid, sagging). Not a
/// welded piece's place: it springs on its weld as the car lands.
const WORN_CRUSH: f32 = 0.01;
const WORN_BEND: f32 = 3.0;
const WORN_FOLD: f32 = 5.0;
/// A beam car (D-39) is worn when its beams are bent from their lengths as made by more than
/// this, summed (m), one is torn, or its engine is hurt. A new one standing in the bay 30 s
/// (the test): bent 0.00000 m, none torn, its engine whole.
pub(crate) const WORN_BENT: f32 = 0.01;
/// Beam car `c` is `BEAM_KEY + c` in `repairing`, apart from the vehicles' slots.
const BEAM_KEY: usize = 1 << 20;
/// The most cars the dealership's terminal has built that are kept: building another takes away
/// the oldest nobody is in; with every one of them driven, it builds none (D-159).
const BUILT_MOST: usize = 6;
/// A player's orders (a build, a paint) are worked one every `ORDER_GAP` ticks (1 s; a page's
/// socket passes one every 2 s, `net`), and the terminals work one from anyone every
/// `ORDER_BUSY` (0.25 s): D-159 (each takes a vehicle away, reads its file and makes it anew,
/// 21 ms a build measured on a loaded machine; 3,000 orders sent at once stopped the step for
/// 10 s and the server with it).
pub(crate) const ORDER_GAP: u64 = 60;
pub(crate) const ORDER_BUSY: u64 = 15;
/// How far behind the pad's middle a stretch limo built there reaches (m: its back half's bumper
/// 8.08 m behind its front half's frame's middle, D-155), with room.
const LIMO_BEHIND: f32 = 8.6;
/// How far behind the pad's middle an 18-wheeler built there reaches (m: the tractor's rear and
/// the 53 ft trailer behind it, D-112), with room.
const RIG_BEHIND: f32 = 22.0;
/// The most beam cars (D-39) the terminal's built that are kept: building another uses again
/// the oldest nobody is in.
const BUILT_BEAMS_MOST: usize = 2;
/// A terminal (the auto shop's, the dealership's) answers within this far of it (m).
pub(crate) const KIOSK_REACH: f32 = 2.2;
/// A vehicle in the serving stretch slower than this (m/s) is served.
const SERVE_SLOW: f32 = 4.0;

/// A drawn part of the one at the window: where it sits in his frame (feet at the origin,
/// facing -Z), what it is, and what moves it.
#[derive(Clone, Copy, PartialEq)]
enum Limb {
    Body,
    Head,
    /// The right arm, this far down it from the shoulder.
    Arm(f32),
    /// The cheeseburger, held in the right hand (this high above it) or thrown.
    Burger(f32),
}

pub(crate) struct Worker {
    feet: Vec3,
    facing: f32,
    parts: Vec<(usize, Vec3, Limb)>,
    serving: Option<Serve>,
    /// Vehicles served and still in the stretch (served once a visit).
    served: HashSet<usize>,
    said: usize,
}

struct Serve {
    veh: usize,
    by: u32,
    start: u64,
    handed: bool,
}

/// What he says (no politics; a cheeseburger).
const GREET: [&str; 3] = [
    "Welcome! Cheeseburger coming right up.",
    "Hello, hello. You want a cheeseburger. Everybody does.",
    "Great car. Tremendous car. Cheeseburger?",
];
/// (handed over: "your burger is ready", the owner's D-154 addition, among D-36's)
const HAND: [&str; 6] = [
    "Your burger is ready! Hot and cheesy.",
    "Here's your cheeseburger. The best.",
    "One cheeseburger! The greatest cheeseburger.",
    "A beautiful cheeseburger. Nobody makes them like this.",
    "Burger's up! Enjoy, enjoy!",
    "Big, beautiful burger. You're welcome.",
];

/// A colour for the page: `{"hex": "#rrggbb"}`.
fn hex(c: &str) -> Value {
    json!({ "hex": c })
}

/// The paints every terminal offers (the page's `SHOP_PAINTS`, the same order); a colour of one's
/// own, and the metal paints, only at the factory's own console (D-164; the owner, 2026-11-12: "the
/// full color picker only from factory too otherwise just the presets").
pub(crate) const PRESETS: [&str; 11] = [
    "#b3261e", "#e8731c", "#e8c21c", "#2f8f3a", "#1f9f9a", "#1f5fbf", "#6a3fa0", "#ff5fb0",
    "#e8e8e8", "#7a7f87", "#202020",
];

/// A paint from the presets alone.
pub(crate) fn preset_paint(p: &str) -> Option<String> {
    clean_paint(p).filter(|c| PRESETS.contains(&c.as_str()))
}

/// A paint the factory's own console takes: any colour, or a metal paint (`paint::METALS`).
pub(crate) fn factory_paint(p: &str) -> Option<String> {
    clean_paint(p).or_else(|| crate::paint::metal(p).map(|_| p.to_string()))
}

/// A paint of the player's own: `#` and six hex digits.
pub(crate) fn clean_paint(p: &str) -> Option<String> {
    let ok = p.len() == 7 && p.starts_with('#') && p[1..].chars().all(|c| c.is_ascii_hexdigit());
    ok.then(|| p.to_ascii_lowercase())
}

/// The cheeseburger as a thing to carry: a bun, the patty, the cheese and the bun's top on
/// one body.
fn cheeseburger() -> Stored {
    let part = |half: [f32; 3], y: f32, c: &str, turn: f32| Vis {
        kind: "box",
        dims: half,
        at: Vec3::new(0.0, y, 0.0),
        rot: Quat::from_rotation_y(turn),
        colour: hex(c),
    };
    let bun = part([0.06, 0.018, 0.06], -0.03, "#c98a3e", 0.0);
    Stored {
        name: "cheeseburger".into(),
        pieces: vec![Piece {
            vis: bun,
            mass: 0.25,
            mat: "flesh",
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            dress: vec![
                part([0.062, 0.014, 0.062], 0.0, "#5a3020", 0.0),
                part([0.066, 0.005, 0.066], 0.018, "#f2c230", 0.785),
                part([0.06, 0.024, 0.06], 0.045, "#d0944a", 0.0),
            ],
        }],
        ties: Vec::new(),
        template: false,
    }
}

impl Game {
    /// The auto shop and the burger place, every few ticks.
    pub(crate) fn places(&mut self) {
        if self.tick % 10 == 0 {
            self.repair_bay();
        }
        if self.tick % 2 == 0 {
            self.drive_through();
        }
        // (and the charging posts, one here and one at the car lot, D-74)
        self.chargers();
    }

    /// Whether `at` is on the floor of a box (x0, z0, x1, z1).
    fn inside(r: [f32; 4], at: Vec3) -> bool {
        at.x >= r[0] && at.x <= r[2] && at.z >= r[1] && at.z <= r[3]
    }

    // ------------------------------------------------------------ the repair bay
    /// A worn vehicle standing still in the repair bay is made new after `REPAIR_TICKS`; its
    /// driver is told how far along it is (a beam car, D-39, as `vehs.len() + car`, as the page
    /// knows its driver). One that is not worn is left alone: before this asked, a car standing
    /// in the bay was made new again and again, worn or not, for as long as it stood there.
    fn repair_bay(&mut self) {
        // (the auto shop's repair bay, and the race track's pit boxes, D-136)
        let zones: Vec<[f32; 4]> = self
            .city
            .shop
            .iter()
            .map(|s| s.repair)
            .chain(self.city.pits.iter().flat_map(|p| p.boxes.clone()))
            .collect();
        if zones.is_empty() {
            return;
        }
        let inside = |at: Vec3| zones.iter().any(|r| Self::inside(*r, at));
        let mut now: Vec<usize> = Vec::new();
        for (slot, v) in self.vehs.iter().enumerate() {
            let Ok(b) = self.world.body(v.built.chassis) else {
                continue;
            };
            let at = Vec3::from(b.position());
            // (stopped to start; once begun it holds the car, which may still roll a little)
            let speed = Vec3::from(b.linear_velocity()).length();
            let begun = self.repairing.contains_key(&slot);
            let still = speed < REPAIR_STILL || (begun && speed < 2.5 * REPAIR_STILL);
            if inside(at) && at.y < 2.5 && still && (begun || self.worn(slot)) {
                now.push(slot);
            }
        }
        for (car, c) in self.beams.iter().enumerate() {
            let at = c.body.frame().0;
            let speed = c.body.velocity().length();
            let begun = self.repairing.contains_key(&(BEAM_KEY + car));
            let still = speed < REPAIR_STILL || (begun && speed < 2.5 * REPAIR_STILL);
            if inside(at) && at.y < 2.5 && still && (begun || self.beam_worn(car)) {
                now.push(BEAM_KEY + car);
            }
        }
        self.repairing.retain(|s, _| now.contains(s));
        let mut done = Vec::new();
        for slot in now {
            let t = {
                let t = self.repairing.entry(slot).or_insert(0);
                *t += 10;
                *t
            };
            let k = (t as f32 / REPAIR_TICKS as f32).min(1.0);
            let (at, veh) = match slot.checked_sub(BEAM_KEY) {
                Some(car) => (self.beams[car].body.frame().0, self.vehs.len() + car),
                None => (self.body_at(self.vehs[slot].built.chassis), slot),
            };
            self.event("repair", at, json!({"veh": veh, "done": k}));
            if t >= REPAIR_TICKS {
                done.push(slot);
            }
        }
        for slot in done {
            self.repairing.remove(&slot);
            if let Some(car) = slot.checked_sub(BEAM_KEY) {
                let at = self.beams[car].body.frame().0;
                self.rebuild_beam(car);
                println!(
                    "play: the {} in the repair bay made new",
                    self.beams[car].model
                );
                let veh = self.vehs.len() + car;
                self.event("repaired", at, json!({"veh": veh}));
                continue;
            }
            let at = self.body_at(self.vehs[slot].built.chassis);
            match self.rebuild_vehicle(slot, None) {
                Ok(()) => {
                    println!(
                        "play: the {} in the repair bay made new",
                        self.vehs[slot].model
                    );
                    self.event("repaired", at, json!({"veh": slot}));
                }
                Err(e) => eprintln!("play: repairing slot {slot}: {e}"),
            }
        }
    }

    /// Whether vehicle `slot` is worn: a piece off it, a latch or a pin holding a piece given, a
    /// crush mount, a frame's end or a hinged panel given past its mark (`wear`), a sheet of it
    /// set in a new shape, burning, shot, or a tyre flat (D-165).
    pub(crate) fn worn(&self, slot: usize) -> bool {
        let v = &self.vehs[slot];
        let given = v.built.panels.iter().any(|p| {
            let made = v.file.panels.iter().find(|q| q.id == p.id);
            let latched = made
                .and_then(|q| q.hinge.as_ref())
                .is_some_and(|h| h.latch.is_some());
            let pinned = made.is_some_and(|q| q.pin.is_some());
            p.weld.is_none() || (latched && p.latch.is_none()) || (pinned && p.pin.is_none())
        });
        let (crush, bend, fold) = self.wear(slot);
        // (an electric motor's battery not full: the bay fills it, D-74)
        let flat = v.file.engine.electric && v.battery.charge < 0.999;
        // (a flat tyre, D-165)
        let tyre = v
            .built
            .tyres
            .iter()
            .any(|t| *t != gmat::vehicle::TyreState::Whole);
        v.burning
            || tyre
            // (an axle bent, D-200: the bay straightens it; a wheel off is a tyre not whole)
            || v.axles.bent()
            || v.shots > 0
            || flat
            || given
            || crush > WORN_CRUSH
            || bend > WORN_BEND
            || fold > WORN_FOLD
            || v.built
                .sheets
                .iter()
                .any(|s| s.sheet.as_ref().is_some_and(|sh| sh.sets > 0))
    }

    /// What vehicle `slot` keeps from its knocks: the most a crush mount has given (m), a
    /// frame's end has bent (degrees) and a hinged panel has turned (degrees).
    pub(crate) fn wear(&self, slot: usize) -> (f32, f32, f32) {
        let v = &self.vehs[slot];
        let (mut crush, mut bend, mut fold) = (0.0f32, 0.0f32, 0.0f32);
        for p in &v.built.panels {
            crush = crush.max(p.crushed(&self.world));
            if p.bend_hold.is_some() {
                if let Some(q) = p.bent(&self.world) {
                    let a = q.to_axis_angle().1.to_degrees();
                    bend = bend.max(a.min(360.0 - a));
                }
            }
            if matches!(p.weld, Some(vehicle::Mount::Hinge(_))) {
                fold = fold.max(p.turned(&self.world).abs().to_degrees());
            }
        }
        (crush, bend, fold)
    }

    /// Whether beam car `car` is worn: bent more than `WORN_BENT`, a beam torn, or its engine
    /// hurt.
    pub(crate) fn beam_worn(&self, car: usize) -> bool {
        let b = &self.beams[car].body;
        b.bent() > WORN_BENT || b.broken > 0 || b.engine() < 1.0
    }

    /// Beam car `car` made again where it stands, new, facing the way it faces; whoever drove
    /// it still in it.
    fn rebuild_beam(&mut self, car: usize) {
        let driver = self
            .players
            .iter()
            .position(|p| p.mode == Mode::Beam { car });
        if let Some(k) = driver {
            self.exit_beam(k);
        }
        // (its engine and gear as they were: made new, not parked anew, D-96)
        let (run, gear, parked) = (
            self.beams[car].ign.run,
            self.beams[car].body.gear,
            self.beams[car].ign.parked,
        );
        let (p, r) = self.beams[car].body.frame();
        let fwd = r * Vec3::Z;
        let heading = fwd.x.atan2(fwd.z);
        // (its frame's middle against the point it is made at, facing +z)
        let mid = crate::beamcar::build_beam(self.beams[car].model, Vec3::ZERO, 0.0)
            .frame()
            .0;
        let at = p - Quat::from_rotation_y(heading) * mid;
        let floor = self.floor_at(at.x, at.z, p.y + 1.0);
        self.reset_beam(car, at.with_y(floor + 0.02), heading);
        self.beams[car].ign.run = run;
        self.beams[car].ign.parked = parked;
        self.beams[car].body.set_gear(gear);
        self.beams[car].want = gear;
        if let Some(k) = driver {
            self.enter_beam(k, car);
        }
    }

    /// A vehicle made again where it stands, new, in its paint or `paint`, its bolt-on kits on it
    /// (D-158, `kits::refit`); whoever drove it still in it.
    pub(crate) fn rebuild_vehicle(
        &mut self,
        slot: usize,
        paint: Option<String>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // (a limo half: the whole limo, welded again, D-155)
        if self.limo_of(slot).is_some() {
            return self.rebuild_limo(slot, paint);
        }
        // (an 18-wheeler coupled is made again whole, in its paint, still coupled, D-156)
        if let Some((t, r)) = self.coupled(slot) {
            return self.rebuild_rig(t, r, paint);
        }
        self.refit(slot, paint, None)
    }

    // ------------------------------------------------------------ the terminals
    /// E looking at the auto shop's terminal (`usable`, D-115): its menu, to you alone: the
    /// paints, and what stands in its bays (D-128: it paints and fixes, and builds nothing).
    pub(crate) fn open_kiosk(&mut self, k: usize) {
        if self.city.shop.is_none() {
            return;
        }
        let bay = self.in_bay().map(|(s, b)| json!([self.vehs[s].model, b]));
        let msg = json!({"t": "shop", "kind": "paint", "bay": bay}).to_string();
        let _ = self.players[k].tx.send(Out::Text(msg));
    }

    /// E looking at the dealership's terminal (D-128): its menu, to you alone: the models it
    /// builds and the paints. With the factory's line running (D-149), the order console: a car
    /// ordered from the line, delivered here by default; the beam jeeps still built on the pad.
    pub(crate) fn open_dealer(&mut self, k: usize) {
        if self.city.dealer.is_none() {
            return;
        }
        if self.factory.line.is_some() {
            let pad: Vec<(&str, &str)> = SHOP_MODELS
                .iter()
                .copied()
                .filter(|(m, _)| crate::factory::pad_only(m))
                .collect();
            return self.open_order(k, crate::factory::Place::Dealer, "AUTO SALES", &pad, false);
        }
        let models: Vec<Value> = SHOP_MODELS
            .iter()
            .map(|(m, name)| json!([m, name]))
            .collect();
        let msg = json!({"t": "shop", "kind": "build", "models": models}).to_string();
        let _ = self.players[k].tx.send(Out::Text(msg));
    }

    /// E looking at the race track's pit garage's terminal (D-136): its menu, to you alone: the
    /// models it builds (`PIT_MODELS`) and the paints.
    pub(crate) fn open_pits(&mut self, k: usize) {
        if self.city.pits.is_none() {
            return;
        }
        if self.factory.line.is_some() {
            let pad: Vec<(&str, &str)> = PIT_MODELS
                .iter()
                .copied()
                .filter(|(m, _)| crate::factory::pad_only(m))
                .collect();
            return self.open_order(k, crate::factory::Place::Garage, "PIT GARAGE", &pad, false);
        }
        let models: Vec<Value> = PIT_MODELS
            .iter()
            .map(|(m, name)| json!([m, name]))
            .collect();
        let msg = json!({"t": "shop", "kind": "build", "title": "PIT GARAGE", "models": models})
            .to_string();
        let _ = self.players[k].tx.send(Out::Text(msg));
    }

    /// E looking at the factory's order console by its line (D-149).
    pub(crate) fn open_factory(&mut self, k: usize) {
        if self.factory.line.is_none() {
            return;
        }
        self.open_order(k, crate::factory::Place::Garage, "THE FACTORY", &[], true);
    }

    /// The order console's menu, to player `k` alone (D-149): the models the line builds (and
    /// whether each can drive itself to a place: a bike cannot), the paints, the engines, the
    /// gearing and the springs, the places it delivers to (`to` first chosen), what this terminal
    /// still builds on its pad (`pad`), and the line's state.
    pub(crate) fn open_order(
        &mut self,
        k: usize,
        to: crate::factory::Place,
        title: &str,
        pad: &[(&str, &str)],
        full: bool,
    ) {
        use crate::factory::{ENGINES, GEARING, PLACES, POWER, RIDE, SPRINGS, TYRES, line_models};
        let models: Vec<Value> = line_models()
            .iter()
            .map(|(m, name)| {
                let bike = vehicle::load(&self.root.join(vehicle::model_path(m)))
                    .is_ok_and(|f| !crate::factory::delivers(&f));
                json!([m, name, bike])
            })
            .collect();
        let pick = |xs: &[(&str, &str, f32)]| -> Vec<Value> {
            xs.iter().map(|(id, name, _)| json!([id, name])).collect()
        };
        // (picking it up at the factory's door is the factory's console's: "i might take it now-
        // as soon as it's ready from the factory line, not skipping the assembly")
        let places: Vec<Value> = PLACES
            .iter()
            .filter(|(p, _, _)| full || *p != crate::factory::Place::Factory)
            .map(|(p, id, name)| {
                if *p == crate::factory::Place::Factory {
                    json!([id, "pick it up here, at the factory's door"])
                } else {
                    json!([id, name])
                }
            })
            .collect();
        let pad: Vec<Value> = pad.iter().map(|(m, name)| json!([m, name])).collect();
        let msg = json!({
            "t": "shop",
            "kind": "order",
            "title": title,
            "models": models,
            // (the factory's console alone, D-149's addition: everything but the paint)
            "full": full,
            "engines": if full { pick(&ENGINES) } else { Vec::new() },
            "gearing": if full { pick(&GEARING) } else { Vec::new() },
            "springs": if full { pick(&SPRINGS) } else { Vec::new() },
            "ride": if full { pick(&RIDE) } else { Vec::new() },
            "tyres": if full { pick(&TYRES) } else { Vec::new() },
            "power": if full {
                POWER.iter().map(|(id, name)| json!([id, name])).collect::<Vec<_>>()
            } else {
                Vec::new()
            },
            "places": places,
            "to": to.id(),
            "pad": pad,
            "line": self.line_status(),
        })
        .to_string();
        let _ = self.players[k].tx.send(Out::Text(msg));
    }

    /// The vehicle the auto shop's terminal paints, and which bay it stands in: the one in the
    /// paint bay, else the one in the repair bay (D-128).
    fn in_bay(&self) -> Option<(usize, &'static str)> {
        let shop = self.city.shop.as_ref()?;
        for (r, name) in [(shop.paint, "paint"), (shop.repair, "repair")] {
            let found = self.vehs.iter().position(|v| {
                pose(&self.world, v.built.chassis)
                    .is_some_and(|(p, _)| Self::inside(r, p) && p.y < 2.5)
            });
            if let Some(s) = found {
                return Some((s, name));
            }
        }
        None
    }

    /// Whether player `k` stands within reach of the terminal whose screen is at `kiosk`.
    fn near_kiosk(&self, k: usize, kiosk: [f32; 3]) -> bool {
        self.players[k]
            .character
            .and_then(|c| self.world.character(c).ok())
            .is_some_and(|c| {
                (Vec3::from(c.position()) - Vec3::from(kiosk))
                    .with_y(0.0)
                    .length()
                    < KIOSK_REACH + 1.0
            })
    }

    /// Says `text` to player `id` alone.
    pub(crate) fn tell(&self, id: u32, text: &str) {
        if let Some(p) = self.players.iter().find(|p| p.id == id) {
            let _ =
                p.tx.send(Out::Text(json!({"t": "said", "text": text}).to_string()));
        }
    }

    /// Whether player `k` may have an order worked now (`ORDER_GAP`, `ORDER_BUSY`; D-159), told
    /// why not; taken if so.
    fn order_turn(&mut self, k: usize) -> bool {
        let (tick, id) = (self.tick, self.players[k].id);
        if self.players[k]
            .ordered_at
            .is_some_and(|t| tick < t + ORDER_GAP)
        {
            self.tell(id, "One at a time: give it a moment.");
            return false;
        }
        if self.ordered_last.is_some_and(|t| tick < t + ORDER_BUSY) {
            self.tell(id, "The terminal is busy: try again in a moment.");
            return false;
        }
        self.players[k].ordered_at = Some(tick);
        self.ordered_last = Some(tick);
        true
    }

    /// An order at a terminal: paint the car in the auto shop's bay (its terminal), or build a
    /// car on the dealership's pad (its terminal, D-128).
    pub(crate) fn order(&mut self, id: u32, o: Order) {
        let Some(k) = self.players.iter().position(|p| p.id == id) else {
            return;
        };
        // (the presets alone at a terminal: the auto shop's, the dealership's, the pit garage's)
        let paint = o.paint.as_deref().and_then(preset_paint);
        match o.order.as_str() {
            // (a station's terminal: a bolt-on kit fitted or taken off, D-158)
            "fit" | "unfit" => self.kit_order(id, &o),
            "paint" => {
                let Some(shop) = self.city.shop.clone() else {
                    return;
                };
                if !self.near_kiosk(k, shop.kiosk) {
                    return self.tell(id, "Walk up to the auto shop's terminal first.");
                }
                let Some((slot, _)) = self.in_bay() else {
                    return self.tell(
                        id,
                        "Drive a car into the paint bay or the repair bay to paint it.",
                    );
                };
                let Some(paint) = paint else {
                    return self.tell(id, "Pick a colour first.");
                };
                if !self.order_turn(k) {
                    return;
                }
                match self.rebuild_vehicle(slot, Some(paint)) {
                    Ok(()) => {
                        let at = self.body_at(self.vehs[slot].built.chassis);
                        self.event("repaired", at, json!({"veh": slot}));
                        self.tell(id, "Painted, and fixed while it was in.");
                    }
                    Err(e) => eprintln!("play: painting slot {slot}: {e}"),
                }
            }
            "build" => {
                // (the terminal walked up to: the dealership's, or the pit garage's, D-136)
                let dealer = self.city.dealer.clone().map(|d| {
                    (
                        d.kiosk,
                        Pad {
                            at: d.pad,
                            heading: d.heading,
                            models: &SHOP_MODELS,
                            place: "the dealership",
                        },
                    )
                });
                let pits = self.city.pits.clone().map(|p| {
                    (
                        p.kiosk,
                        Pad {
                            at: p.pad,
                            heading: p.heading,
                            models: &PIT_MODELS,
                            place: "the pit garage",
                        },
                    )
                });
                let Some(dealer) = dealer
                    .into_iter()
                    .chain(pits)
                    .find(|(kiosk, _)| self.near_kiosk(k, *kiosk))
                    .map(|(_, pad)| pad)
                else {
                    return self.tell(id, "Walk up to a terminal first.");
                };
                // (and one not on the list: a terminal that builds the roadster builds the police
                // one too, asked for by name, D-145's addition)
                let hidden = (o.model.as_deref() == Some(crate::roadster::POLICE)
                    && dealer
                        .models
                        .iter()
                        .any(|(m, _)| *m == crate::roadster::MODEL))
                .then_some((crate::roadster::POLICE, "police roadster"));
                let Some((model, name)) = dealer
                    .models
                    .iter()
                    .find(|(m, _)| Some(*m) == o.model.as_deref())
                    .copied()
                    .or(hidden)
                else {
                    return;
                };
                if !self.order_turn(k) {
                    return;
                }
                // (in the paint picked, the beam jeeps and the 18-wheeler too, D-156)
                if crate::beamcar::BEAM_MODELS.contains(&model) {
                    return self.build_beam(id, model, name, &dealer, paint);
                }
                if model == "semi" {
                    // (the pit garage's on its rig pad in the pit lane, facing down it: a rig is
                    // longer than its bay, D-140's fifth addition)
                    let pad = match &self.city.pits {
                        Some(p) if dealer.place == "the pit garage" => Pad {
                            at: p.rig_pad,
                            heading: 270.0,
                            ..dealer.clone()
                        },
                        _ => dealer.clone(),
                    };
                    return self.build_rig(id, &pad, paint);
                }
                if model == crate::limo::FRONT {
                    return self.build_limo(id, &dealer, paint);
                }
                let pad = Vec3::from(dealer.at);
                // (a beam car on the pad waits to be driven off: it cannot be taken away)
                if self.beams.iter().any(|c| on_pad(c.body.frame().0, pad)) {
                    return self.tell(id, "Something's on the pad: move it off first.");
                }
                // the pad clear: a car the terminal built and nobody is in is taken away; any
                // other, and it waits
                let on_pad: Vec<usize> = (0..self.vehs.len())
                    .filter(|&s| {
                        pose(&self.world, self.vehs[s].built.chassis)
                            .is_some_and(|(p, _)| on_pad(p, pad))
                    })
                    .collect();
                let driven =
                    |g: &Game, s: usize| g.players.iter().any(|p| p.mode == Mode::Drive { veh: s });
                for &s in &on_pad {
                    if driven(self, s) || !self.built.iter().any(|b| b.0 == s) {
                        return self.tell(id, "Something's on the pad: move it off first.");
                    }
                }
                // a slot: one taken off the pad, else the oldest built nobody is in once
                // there are `BUILT_MOST`, else a new one
                let slot = if let Some(&s) = on_pad.first() {
                    Some(s)
                } else if self.built.len() >= BUILT_MOST {
                    // (every one driven: none built, D-159; a new slot here grew the world
                    // without end)
                    match self.built.iter().map(|b| b.0).find(|&s| !driven(self, s)) {
                        Some(s) => Some(s),
                        None => {
                            return self.tell(
                                id,
                                &format!("All {BUILT_MOST} cars it built are being driven."),
                            );
                        }
                    }
                } else {
                    None
                };
                let Ok(mut file) = vehicle::load(&self.root.join(vehicle::model_path(model)))
                else {
                    return;
                };
                tune(&mut file);
                let slot = match slot {
                    Some(s) => {
                        self.despawn_vehicle(s);
                        self.built.retain(|b| b.0 != s);
                        s
                    }
                    None => self.vehs.len(),
                };
                // (in its own paint, as the town makes it: the police car's black and white, the
                // muscle car's orange, D-110)
                let paint = paint.or_else(|| crate::fastcars::paint_of(model));
                let floor = self.floor_at(pad.x, pad.z, 3.0);
                match self.spawn_vehicle(
                    model,
                    file,
                    slot as u32 + 1,
                    Vec3::new(pad.x, floor, pad.z),
                    dealer.heading,
                    false,
                    paint,
                ) {
                    Ok(slot) => {
                        if model == "police" {
                            self.vehs[slot].siren = false;
                        }
                        self.built.push((slot, self.tick));
                        println!(
                            "play: player {id} built a {model} at {} (slot {slot})",
                            dealer.place
                        );
                        self.event("built", pad, json!({"veh": slot, "model": model}));
                        self.tell(id, &format!("Your {name} is on the pad."));
                    }
                    Err(e) => eprintln!("play: building a {model}: {e}"),
                }
            }
            _ => {}
        }
    }

    /// An order at an order console (D-149): onto the factory's line, for where it asks or the
    /// console's own place.
    pub(crate) fn order_factory(&mut self, id: u32, o: FactoryOrder) {
        use crate::factory::{CONSOLE, Job, Place, Spec, line_models};
        let Some(k) = self.players.iter().position(|p| p.id == id) else {
            return;
        };
        if o.order != "factory" {
            return;
        }
        // (the console walked up to: the factory's by its line, the dealership's, the pit
        // garage's; each delivers to its own place unless told another)
        let consoles = [
            self.factory.line.as_ref().map(|_| (CONSOLE, Place::Garage)),
            self.city.dealer.as_ref().map(|d| (d.kiosk, Place::Dealer)),
            self.city.pits.as_ref().map(|p| (p.kiosk, Place::Garage)),
        ];
        let Some((at, here)) = consoles.into_iter().enumerate().find_map(|(i, c)| {
            c.filter(|(kiosk, _)| self.near_kiosk(k, *kiosk))
                .map(|c| (i, c.1))
        }) else {
            return self.tell(id, "Walk up to an order console first.");
        };
        // (D-149's addition, the owner: "all the console options except color should only be
        // available in the factory itself": elsewhere a model, its paint and where it goes)
        let factory = at == 0;
        // (any colour, and gold and silver metal, at the factory's own console; the presets at the
        // others, D-164)
        let paint = o
            .paint
            .as_deref()
            .and_then(if factory { factory_paint } else { preset_paint });
        let models = line_models();
        // (and one not on the list: where the line builds the roadster it builds the police one
        // too, asked for by name, D-145's addition)
        let hidden = (o.model.as_deref() == Some(crate::roadster::POLICE)
            && models.iter().any(|(m, _)| *m == crate::roadster::MODEL))
        .then_some((crate::roadster::POLICE, "police roadster"));
        let Some((model, name)) = models
            .iter()
            .find(|(m, _)| Some(*m) == o.model.as_deref())
            .copied()
            .or(hidden)
        else {
            return self.tell(id, "The line doesn't build that one.");
        };
        let to =
            o.to.as_deref()
                .and_then(Place::named)
                .filter(|p| factory || *p != Place::Factory)
                .unwrap_or(here);
        let job = Job {
            by: id,
            model,
            name,
            paint,
            spec: if factory {
                Spec::named(
                    o.engine.as_deref(),
                    o.gearing.as_deref(),
                    o.springs.as_deref(),
                )
                .with(o.ride.as_deref(), o.tyres.as_deref(), o.power.as_deref())
            } else {
                Spec::plain()
            },
            to,
            placed: self.tick,
        };
        match self.factory_order(id, job) {
            Ok(said) | Err(said) => self.tell(id, &said),
        }
    }

    /// A v3 jeep (D-39) built on the pad: the beam car the terminal built standing there made
    /// new, else the oldest it built nobody is in once there are `BUILT_BEAMS_MOST`, else a new
    /// one. A vehicle the terminal built on the pad, nobody in it, is taken away; anything else
    /// there waits. It comes in its own colours.
    /// A beam car of `model` on the pad: one the terminal built of the same model is used
    /// again (each its own slot, `BUILT_BEAMS_MOST` of each model kept).
    fn build_beam(
        &mut self,
        id: u32,
        model: &'static str,
        name: &str,
        dealer: &Pad,
        paint: Option<String>,
    ) {
        let pad = Vec3::from(dealer.at);
        let on = |p: Vec3| on_pad(p, pad);
        let driven =
            |g: &Game, s: usize| g.players.iter().any(|p| p.mode == Mode::Drive { veh: s });
        let vehs_on: Vec<usize> = (0..self.vehs.len())
            .filter(|&s| self.vehs[s].objs.iter().any(|&o| self.objs[o].alive))
            .filter(|&s| pose(&self.world, self.vehs[s].built.chassis).is_some_and(|(p, _)| on(p)))
            .collect();
        for &s in &vehs_on {
            if driven(self, s) || !self.built.iter().any(|b| b.0 == s) {
                return self.tell(id, "Something's on the pad: move it off first.");
            }
        }
        let beams_on: Vec<usize> = (0..self.beams.len())
            .filter(|&c| on(self.beams[c].body.frame().0))
            .collect();
        for &c in &beams_on {
            if self.beams[c].driver.is_some() || !self.built_beams.iter().any(|b| b.0 == c) {
                return self.tell(id, "Something's on the pad: move it off first.");
            }
        }
        // (one of another model on the pad stays where it is: it waits to be driven off)
        if beams_on.iter().any(|&c| self.beams[c].model != model) {
            return self.tell(id, "Something's on the pad: move it off first.");
        }
        let built_of: Vec<usize> = self
            .built_beams
            .iter()
            .map(|b| b.0)
            .filter(|&c| self.beams[c].model == model)
            .collect();
        let again = if let Some(&c) = beams_on.first() {
            Some(c)
        } else if built_of.len() >= BUILT_BEAMS_MOST {
            built_of
                .iter()
                .copied()
                .find(|&c| self.beams[c].driver.is_none())
        } else {
            None
        };
        if again.is_none() && built_of.len() >= BUILT_BEAMS_MOST {
            return self.tell(id, &format!("Both {name}s it built are being driven."));
        }
        for s in vehs_on {
            self.despawn_vehicle(s);
            self.built.retain(|b| b.0 != s);
        }
        let floor = self.floor_at(pad.x, pad.z, 3.0);
        let at = Vec3::new(pad.x, floor + 0.02, pad.z);
        let heading = dealer.heading.to_radians();
        let car = match again {
            Some(c) => {
                self.reset_beam(c, at, heading);
                self.repaint_beam(c, paint.clone());
                self.built_beams.retain(|b| b.0 != c);
                c
            }
            None => self.spawn_beam_painted(model, at, heading, paint.clone()),
        };
        self.built_beams.push((car, self.tick));
        println!(
            "play: player {id} built a {model} at {} (beam car {car})",
            dealer.place
        );
        self.event("built", pad, json!({"beam": car, "model": model}));
        let colours = if paint.is_some() {
            ""
        } else {
            " (in its own colours)"
        };
        self.tell(id, &format!("Your {name} is on the pad{colours}."));
    }

    /// The 18-wheeler built on the pit garage's pad (D-136): the tractor on the pad facing down
    /// the pit lane, its trailer coupled behind it. The rig it built before, nobody in it, is
    /// taken away first; one being driven, or anything else where the rig would stand, waits.
    fn build_rig(&mut self, id: u32, pad: &Pad, paint: Option<String>) {
        let at = Vec3::from(pad.at);
        let way = Vec3::new(
            pad.heading.to_radians().sin(),
            0.0,
            pad.heading.to_radians().cos(),
        );
        // (the rig's length behind the pad's middle, and its half width with room)
        let (behind, ahead, half) = (RIG_BEHIND, 4.0, 2.2);
        let on = |p: Vec3| {
            let d = (p - at).with_y(0.0);
            let along = d.dot(way);
            (-behind..=ahead).contains(&along) && d.cross(way).y.abs() < half
        };
        let driven =
            |g: &Game, s: usize| g.players.iter().any(|p| p.mode == Mode::Drive { veh: s });
        let mine = self
            .pit_rig
            .filter(|&(t, r)| t < self.vehs.len() && r < self.vehs.len());
        if let Some((t, r)) = mine {
            if driven(self, t) || driven(self, r) {
                return self.tell(id, "The 18-wheeler it built is being driven.");
            }
        }
        let theirs = |s: usize| mine.is_some_and(|(t, r)| s == t || s == r);
        let in_the_way = (0..self.vehs.len()).any(|s| {
            !theirs(s)
                && self.vehs[s].objs.iter().any(|&o| self.objs[o].alive)
                && pose(&self.world, self.vehs[s].built.chassis).is_some_and(|(p, _)| on(p))
        }) || self.beams.iter().any(|c| on(c.body.frame().0));
        if in_the_way {
            return self.tell(id, "Something's where the rig goes: move it off first.");
        }
        let floor = self.floor_at(at.x, at.z, 3.0);
        let made = match mine {
            Some((t, r)) => {
                self.unhitch(t);
                self.despawn_vehicle(r);
                self.despawn_vehicle(t);
                Ok(self.respawn_rig_at_painted(
                    t,
                    r,
                    Vec3::new(at.x, floor, at.z),
                    pad.heading,
                    paint,
                ))
            }
            None => self.spawn_rig_painted(Vec3::new(at.x, floor, at.z), pad.heading, paint),
        };
        match made {
            Ok((t, r)) => {
                self.pit_rig = Some((t, r));
                println!(
                    "play: player {id} built an 18-wheeler at {} (slots {t} and {r})",
                    pad.place
                );
                self.event("built", at, json!({"veh": t, "model": "semi"}));
                self.tell(id, "Your 18-wheeler is on the pad, its trailer coupled.");
            }
            Err(e) => eprintln!("play: building an 18-wheeler: {e}"),
        }
    }

    /// The stretch limo built on the dealership's pad (D-155): its front half on the pad facing
    /// out, its back half welded on behind, in the paint picked (its own pearl white if none). The
    /// limo it built before, nobody in it, is taken away first; one being driven, or anything else
    /// where the limo would stand, waits.
    fn build_limo(&mut self, id: u32, pad: &Pad, paint: Option<String>) {
        let at = Vec3::from(pad.at);
        let way = Vec3::new(
            pad.heading.to_radians().sin(),
            0.0,
            pad.heading.to_radians().cos(),
        );
        // (its length behind and ahead of its front half's frame's middle, and its half width
        // with room)
        let (behind, ahead, half) = (LIMO_BEHIND, 3.0, 1.6);
        let on = |p: Vec3| {
            let d = (p - at).with_y(0.0);
            let along = d.dot(way);
            (-behind..=ahead).contains(&along) && d.cross(way).y.abs() < half
        };
        let driven =
            |g: &Game, s: usize| g.players.iter().any(|p| p.mode == Mode::Drive { veh: s });
        let mine = self
            .dealer_limo
            .filter(|&(f, r)| f < self.vehs.len() && r < self.vehs.len());
        if let Some((f, r)) = mine {
            if driven(self, f) || self.occupied(f) || self.occupied(r) {
                return self.tell(id, "The limo it built is in use.");
            }
        }
        let theirs = |s: usize| mine.is_some_and(|(f, r)| s == f || s == r);
        let in_the_way = (0..self.vehs.len()).any(|s| {
            !theirs(s)
                && self.vehs[s].objs.iter().any(|&o| self.objs[o].alive)
                && pose(&self.world, self.vehs[s].built.chassis).is_some_and(|(p, _)| on(p))
        }) || self.beams.iter().any(|c| on(c.body.frame().0));
        if in_the_way {
            return self.tell(id, "Something's where the limo goes: move it off first.");
        }
        let floor = self.floor_at(at.x, at.z, 3.0);
        let place = Vec3::new(at.x, floor, at.z);
        let made = match mine {
            Some((f, r)) => {
                self.despawn_vehicle(r);
                self.despawn_vehicle(f);
                self.limo_painted(f, r, place, pad.heading, paint)
            }
            None => {
                let (f, r) = (self.vehs.len(), self.vehs.len() + 1);
                self.limo_painted(f, r, place, pad.heading, paint)
            }
        };
        match made {
            Ok((f, r)) => {
                self.dealer_limo = Some((f, r));
                println!(
                    "play: player {id} built a stretch limo at {} (slots {f} and {r})",
                    pad.place
                );
                self.event("built", at, json!({"veh": f, "model": crate::limo::FRONT}));
                self.tell(id, "Your stretch limo is on the pad.");
            }
            Err(e) => eprintln!("play: building a stretch limo: {e}"),
        }
    }

    // ------------------------------------------------------------ the drive-through
    /// The one at the window, drawn: a big man in a dark suit, a long red tie, a swoop of
    /// yellow hair, an orange face pale round the eyes.
    pub(crate) fn make_worker(&mut self) {
        let Some(d) = self.city.diner.clone() else {
            return;
        };
        let navy = "#1f2638";
        let skin = "#e3a06a";
        let face = "#ff7a1c";
        let hair = "#e9c766";
        // (centre in his frame, half sizes, colour, what moves it, a turn about z)
        let parts: Vec<(Vec3, [f32; 3], &str, Limb)> = vec![
            (
                Vec3::new(-0.12, 0.42, 0.0),
                [0.09, 0.42, 0.1],
                navy,
                Limb::Body,
            ),
            (
                Vec3::new(0.12, 0.42, 0.0),
                [0.09, 0.42, 0.1],
                navy,
                Limb::Body,
            ),
            (
                Vec3::new(-0.12, 0.04, -0.03),
                [0.09, 0.04, 0.14],
                "#111111",
                Limb::Body,
            ),
            (
                Vec3::new(0.12, 0.04, -0.03),
                [0.09, 0.04, 0.14],
                "#111111",
                Limb::Body,
            ),
            (
                Vec3::new(0.0, 1.15, 0.0),
                [0.27, 0.32, 0.17],
                navy,
                Limb::Body,
            ),
            (
                Vec3::new(0.0, 1.0, -0.18),
                [0.24, 0.16, 0.06],
                navy,
                Limb::Body,
            ),
            (
                Vec3::new(0.0, 1.34, -0.175),
                [0.07, 0.12, 0.01],
                "#e8e8e8",
                Limb::Body,
            ),
            (
                Vec3::new(0.0, 1.1, -0.245),
                [0.04, 0.24, 0.012],
                "#c0201c",
                Limb::Body,
            ),
            (
                Vec3::new(0.0, 1.5, 0.0),
                [0.07, 0.05, 0.07],
                face,
                Limb::Body,
            ),
            (
                Vec3::new(-0.34, 1.27, 0.0),
                [0.065, 0.17, 0.065],
                navy,
                Limb::Body,
            ),
            (
                Vec3::new(-0.34, 0.95, 0.0),
                [0.06, 0.15, 0.06],
                navy,
                Limb::Body,
            ),
            (
                Vec3::new(-0.34, 0.76, 0.0),
                [0.05, 0.05, 0.05],
                skin,
                Limb::Body,
            ),
            // the head, about the neck: the face, the hair over it and its swoop
            (
                Vec3::new(0.0, 0.19, 0.0),
                [0.12, 0.15, 0.13],
                face,
                Limb::Head,
            ),
            (
                Vec3::new(0.0, 0.36, 0.005),
                [0.135, 0.045, 0.145],
                hair,
                Limb::Head,
            ),
            (
                Vec3::new(0.015, 0.335, -0.135),
                [0.13, 0.035, 0.05],
                hair,
                Limb::Head,
            ),
            (
                Vec3::new(0.0, 0.26, 0.13),
                [0.13, 0.08, 0.04],
                hair,
                Limb::Head,
            ),
            // pale round the eyes, where the tan stops
            (
                Vec3::new(-0.05, 0.21, -0.132),
                [0.034, 0.02, 0.003],
                "#f3dcc0",
                Limb::Head,
            ),
            (
                Vec3::new(0.05, 0.21, -0.132),
                [0.034, 0.02, 0.003],
                "#f3dcc0",
                Limb::Head,
            ),
            (
                Vec3::new(-0.05, 0.21, -0.136),
                [0.02, 0.01, 0.003],
                "#2a2a2a",
                Limb::Head,
            ),
            (
                Vec3::new(0.05, 0.21, -0.136),
                [0.02, 0.01, 0.003],
                "#2a2a2a",
                Limb::Head,
            ),
            (
                Vec3::new(0.0, 0.12, -0.131),
                [0.035, 0.008, 0.005],
                "#8a3a32",
                Limb::Head,
            ),
            // the right arm, down from the shoulder
            (
                Vec3::new(0.0, 0.0, 0.0),
                [0.065, 0.17, 0.065],
                navy,
                Limb::Arm(0.17),
            ),
            (
                Vec3::new(0.0, 0.0, 0.0),
                [0.06, 0.15, 0.06],
                navy,
                Limb::Arm(0.49),
            ),
            (
                Vec3::new(0.0, 0.0, 0.0),
                [0.05, 0.05, 0.05],
                skin,
                Limb::Arm(0.68),
            ),
        ];
        let burger = cheeseburger();
        let mut made = Vec::new();
        for (c, half, colour, limb) in parts {
            // (not drawn since D-154: the robot behind the window is drawn in his place, his
            // parts kept so every object is numbered as it was)
            let mut colour = hex(colour);
            colour["hidden"] = json!(true);
            let vis = Vis {
                kind: "box",
                dims: half,
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour,
            };
            let id = self.add_obj(None, None, vec![vis]);
            made.push((id, c, limb));
        }
        let mut vis = vec![burger.pieces[0].vis.clone()];
        vis.extend(burger.pieces[0].dress.iter().cloned());
        let id = self.add_obj(None, None, vis);
        made.push((id, Vec3::ZERO, Limb::Burger(0.08)));
        let mut w = Worker {
            feet: Vec3::from(d.worker),
            facing: d.facing,
            parts: made,
            serving: None,
            served: HashSet::new(),
            said: 0,
        };
        Self::pose_worker(&mut self.objs, &mut w, 0.0, 0.0, 0.0, None);
        // the robot at the window (D-154), where he stood, facing the window
        self.window_robot(w.feet, w.facing + std::f32::consts::PI);
        self.worker = Some(w);
    }

    /// Poses him: the arm raised `arm` (0 down, 1 straight out), leant toward the window
    /// `lean` (0 to 1), his head turned `look` radians; the burger in hand, or at `thrown`.
    fn pose_worker(
        objs: &mut [Obj],
        w: &mut Worker,
        arm: f32,
        lean: f32,
        look: f32,
        thrown: Option<Option<Vec3>>,
    ) {
        let facing = Quat::from_rotation_y(w.facing);
        let feet = w.feet + facing * Vec3::new(0.0, 0.0, -0.18 * lean);
        let tip = Quat::from_rotation_x(-0.12 * lean);
        let shoulder = Vec3::new(0.34, 1.43, 0.0);
        let raise = Quat::from_rotation_x(arm * std::f32::consts::FRAC_PI_2);
        let head = Quat::from_rotation_y(look);
        for &(id, c, limb) in &w.parts {
            let (p, r) = match limb {
                Limb::Body => (tip * c, tip),
                Limb::Head => (tip * (Vec3::new(0.0, 1.52, 0.0) + head * c), tip * head),
                Limb::Arm(down) => (
                    tip * (shoulder + raise * Vec3::new(0.0, -down, 0.0)),
                    tip * raise,
                ),
                Limb::Burger(up) => match thrown {
                    Some(Some(at)) => {
                        if let Some(o) = objs.get_mut(id) {
                            o.fixed = Some((at, facing));
                        }
                        continue;
                    }
                    Some(None) => {
                        if let Some(o) = objs.get_mut(id) {
                            o.fixed = Some((Vec3::splat(f32::NAN), Quat::IDENTITY));
                        }
                        continue;
                    }
                    None => {
                        let hand = shoulder + raise * Vec3::new(0.0, -0.68, 0.0);
                        // (on his palm, upright whichever way the arm points)
                        (tip * (hand + Vec3::new(0.0, up, 0.0)), Quat::IDENTITY)
                    }
                },
            };
            if let Some(o) = objs.get_mut(id) {
                o.fixed = Some((feet + facing * p, facing * r));
            }
        }
    }

    /// A vehicle slowing past the window is greeted, handed a cheeseburger (into its driver's
    /// things), and wished well.
    fn drive_through(&mut self) {
        let Some(d) = self.city.diner.clone() else {
            return;
        };
        let Some(mut w) = self.worker.take() else {
            return;
        };
        // who is in the stretch now
        let mut there: Vec<(usize, u32)> = Vec::new();
        for (slot, v) in self.vehs.iter().enumerate() {
            let Ok(b) = self.world.body(v.built.chassis) else {
                continue;
            };
            let at = Vec3::from(b.position());
            if !Self::inside(d.serve, at) || at.y > 3.0 {
                continue;
            }
            let slow = Vec3::from(b.linear_velocity()).length() < SERVE_SLOW;
            let by = self
                .players
                .iter()
                .find(|p| p.mode == Mode::Drive { veh: slot })
                .map(|p| p.id);
            if let (true, Some(by)) = (slow, by) {
                there.push((slot, by));
            }
        }
        let in_lane: Vec<usize> = there.iter().map(|t| t.0).collect();
        let tick = self.tick;
        // left the stretch: served again next time round
        w.served
            .retain(|s| in_lane.contains(s) || w.serving.as_ref().is_some_and(|sv| sv.veh == *s));
        // (PLAY_DINER_DEMO: he serves nobody every 8 s, for pictures)
        if w.serving.is_none() && tick % 480 == 0 && std::env::var("PLAY_DINER_DEMO").is_ok() {
            w.serving = Some(Serve {
                veh: usize::MAX,
                by: 0,
                start: tick,
                handed: false,
            });
        }
        if w.serving.is_none() {
            if let Some(&(veh, by)) = there.iter().find(|(s, _)| !w.served.contains(s)) {
                w.served.insert(veh);
                w.serving = Some(Serve {
                    veh,
                    by,
                    start: tick,
                    handed: false,
                });
                let line = GREET[w.said % GREET.len()];
                self.window_says(line);
            }
        }
        // the serve: a moment to greet, the arm out with the burger, a toss to the driver,
        // the arm back down
        let (mut arm, mut lean, mut look, mut thrown) = (0.0f32, 0.0f32, 0.0f32, None);
        let mut finished = false;
        if let Some(sv) = w.serving.as_mut() {
            let t = (tick - sv.start) as f32;
            let ease = |x: f32| {
                let x = x.clamp(0.0, 1.0);
                x * x * (3.0 - 2.0 * x)
            };
            let up = ease((t - 30.0) / 30.0);
            let down = ease((t - 100.0) / 30.0);
            arm = up - down;
            lean = arm;
            // his head toward the car
            let car = self
                .vehs
                .get(sv.veh)
                .and_then(|v| pose(&self.world, v.built.chassis))
                .map(|(p, r)| p + r * Vec3::new(0.3, 0.6, 0.0));
            if let Some(c) = car {
                let to = (c - w.feet).with_y(0.0);
                let fwd = Quat::from_rotation_y(w.facing) * Vec3::NEG_Z;
                look = fwd.cross(to.normalize_or_zero()).y.clamp(-0.8, 0.8).asin();
            }
            // thrown at 75, in the car's window by 95
            if t >= 75.0 {
                let facing = Quat::from_rotation_y(w.facing);
                let hand = w.feet + facing * Vec3::new(0.34, 1.43 + 0.08, -0.68 - 0.18);
                let s = ((t - 75.0) / 20.0).min(1.0);
                thrown = Some(match car {
                    Some(c) if s < 1.0 => Some(hand.lerp(c, s) + Vec3::Y * (0.5 * s * (1.0 - s))),
                    _ => None,
                });
            }
            if t >= 95.0 && !sv.handed {
                sv.handed = true;
                let by = sv.by;
                if let Some(k) = self.players.iter().position(|p| p.id == by) {
                    let line = if self.players[k].inventory.len() < INVENTORY {
                        self.players[k].inventory.push(cheeseburger());
                        let at = d.window.into();
                        self.send_inventory(k, at);
                        self.tally(Some(by), "cheeseburgers", 1.0);
                        println!("play: player {by} was handed a cheeseburger");
                        HAND[w.said % HAND.len()]
                    } else {
                        "Your hands are full! Come back hungry."
                    };
                    self.window_says(line);
                    self.event("burger", d.window.into(), json!({"by": by}));
                }
                w.said += 1;
            }
            if t >= 135.0 {
                finished = true;
            }
        } else {
            // idle: a slow look about
            look = 0.25 * ((tick as f32) * 0.01).sin();
        }
        if finished {
            w.serving = None;
            thrown = None;
        }
        // (the burger shows in his hand while he holds it out, nowhere else)
        let shown = w
            .serving
            .as_ref()
            .is_some_and(|s| tick - s.start < 75 && arm > 0.05);
        let burger = match thrown {
            Some(at) => Some(at),
            None if shown => None,
            None => Some(None),
        };
        Self::pose_worker(&mut self.objs, &mut w, arm, lean, look, burger);
        // (the robot in his place holds the burger out as he would have, D-154)
        let serving = w.serving.is_some();
        self.worker = Some(w);
        self.window_pose(arm, serving.then_some(look));
    }
}

/// An order at a terminal, from the page: `{"order": "build", "model": "jeep2", "paint":
/// "#c0392b"}` at the dealership's, or `{"order": "paint", "paint": "#c0392b"}` at the auto shop's.
#[derive(Deserialize, Clone)]
pub(crate) struct Order {
    pub order: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub paint: Option<String>,
}

/// An order at the factory's order console (D-149), from the page: `{"order": "factory", "model":
/// "sedan", "paint": "#c0392b", "engine": "sport", "gearing": "short", "springs": "stiff", "to":
/// "dealer"}`: the engine, the gearing, the springs (their ids, `factory::ENGINES` ...) and where
/// it goes (`factory::PLACES`), each left out stock or this console's place.
#[derive(Deserialize, Clone, Default)]
pub(crate) struct FactoryOrder {
    pub order: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub paint: Option<String>,
    #[serde(default)]
    pub engine: Option<String>,
    #[serde(default)]
    pub gearing: Option<String>,
    #[serde(default)]
    pub springs: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
    /// The factory's console alone (D-149's addition): the ride height, the tyres and the power
    /// unit (`factory::RIDE`, `TYRES`, `POWER`).
    #[serde(default)]
    pub ride: Option<String>,
    #[serde(default)]
    pub tyres: Option<String>,
    #[serde(default)]
    pub power: Option<String>,
}
