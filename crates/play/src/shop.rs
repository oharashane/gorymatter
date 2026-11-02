//! The auto shop and the burger place at work (D-36).
//!
//! The owner, 2026-11-02: "an auto shop building, where we can drive in a car to get fixed,
//! and also have a little computer or buttons or something to just have it build a new car /
//! could be cool to customize colors as well"; "a mcdonalds restaurant with a drive thru, and
//! have a character that looks like donald trump operating the drive thru and handing you a
//! cheeseburger as you drive thru".
//!
//! The one at the window is drawn, not a body: nothing hits him, nothing he does is physics,
//! and nothing can hurt him (he is not a target).

use super::*;
use std::collections::HashSet;

/// What the terminal builds: the model and what the menu calls it.
pub(crate) const SHOP_MODELS: [(&str, &str); 6] = [
    ("jeep", "jeep"),
    ("jeep2", "jeep, v2"),
    ("jeep3", "jeep, v3 (beams)"),
    ("sedan", "sedan"),
    ("police", "police car"),
    ("motorbike", "motorbike"),
];
/// A vehicle still in the repair bay this long is made new (ticks); still: slower than
/// `REPAIR_STILL` m/s to begin, held there by its brakes while it is fixed.
const REPAIR_TICKS: u32 = 150;
const REPAIR_STILL: f32 = 0.6;
/// The most cars the terminal's built that are kept: building another takes away the oldest
/// nobody is in.
const BUILT_MOST: usize = 6;
/// The most beam cars (D-39) the terminal's built that are kept: building another uses again
/// the oldest nobody is in.
const BUILT_BEAMS_MOST: usize = 2;
/// The terminal answers within this far of it (m).
const KIOSK_REACH: f32 = 2.2;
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
const HAND: [&str; 4] = [
    "Here's your cheeseburger. The best.",
    "A beautiful cheeseburger. Nobody makes them like this.",
    "Tremendous cheeseburger. Enjoy!",
    "Big, beautiful burger. You're welcome.",
];

/// A colour for the page: `{"hex": "#rrggbb"}`.
fn hex(c: &str) -> Value {
    json!({ "hex": c })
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
    }

    /// Whether `at` is on the floor of a box (x0, z0, x1, z1).
    fn inside(r: [f32; 4], at: Vec3) -> bool {
        at.x >= r[0] && at.x <= r[2] && at.z >= r[1] && at.z <= r[3]
    }

    // ------------------------------------------------------------ the repair bay
    /// A vehicle standing still in the repair bay is made new after `REPAIR_TICKS`; its driver
    /// is told how far along it is.
    fn repair_bay(&mut self) {
        let Some(shop) = self.city.shop.clone() else {
            return;
        };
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
            if Self::inside(shop.repair, at) && at.y < 2.5 && still {
                now.push(slot);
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
            let at = self.body_at(self.vehs[slot].built.chassis);
            self.event("repair", at, json!({"veh": slot, "done": k}));
            if t >= REPAIR_TICKS {
                done.push(slot);
            }
        }
        for slot in done {
            self.repairing.remove(&slot);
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

    /// A vehicle made again where it stands, new, in its paint or `paint`; whoever drove it
    /// still in it.
    pub(crate) fn rebuild_vehicle(
        &mut self,
        slot: usize,
        paint: Option<String>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let driver = self
            .players
            .iter()
            .position(|p| p.mode == Mode::Drive { veh: slot });
        if let Some(k) = driver {
            self.exit_vehicle(k);
        }
        let (p, r) = pose(&self.world, self.vehs[slot].built.chassis).ok_or("no chassis")?;
        let fwd = r * Vec3::Z;
        let heading = fwd.x.atan2(fwd.z).to_degrees();
        let (model, group) = (self.vehs[slot].model, self.vehs[slot].group);
        let paint = paint.or_else(|| self.vehs[slot].paint.clone());
        let mut file =
            vehicle::load(&self.root.join(vehicle::model_path(model))).map_err(|e| e.join("; "))?;
        tune(&mut file);
        self.despawn_vehicle(slot);
        let floor = self.floor_at(p.x, p.z, p.y + 1.5);
        self.spawn_vehicle(
            model,
            file,
            group,
            Vec3::new(p.x, floor, p.z),
            heading,
            false,
            paint,
        )?;
        if model == "police" {
            self.vehs[slot].siren = false;
        }
        if let Some(k) = driver {
            self.enter_vehicle(k, slot)?;
        }
        Ok(())
    }

    // ------------------------------------------------------------ the terminal
    /// F at the terminal: its menu, to you alone.
    pub(crate) fn at_kiosk(&mut self, k: usize, at: Vec3) -> bool {
        let Some(shop) = self.city.shop.as_ref() else {
            return false;
        };
        let kiosk = Vec3::from(shop.kiosk);
        if (kiosk - at).with_y(0.0).length() > KIOSK_REACH {
            return false;
        }
        let models: Vec<Value> = SHOP_MODELS
            .iter()
            .map(|(m, name)| json!([m, name]))
            .collect();
        let bay = self.in_bay().map(|s| self.vehs[s].model);
        let msg = json!({"t": "shop", "models": models, "bay": bay}).to_string();
        let _ = self.players[k].tx.send(Out::Text(msg));
        true
    }

    /// The vehicle in the repair bay, if one is.
    fn in_bay(&self) -> Option<usize> {
        let shop = self.city.shop.as_ref()?;
        self.vehs.iter().position(|v| {
            pose(&self.world, v.built.chassis)
                .is_some_and(|(p, _)| Self::inside(shop.repair, p) && p.y < 2.5)
        })
    }

    /// Says `text` to player `id` alone.
    pub(crate) fn tell(&self, id: u32, text: &str) {
        if let Some(p) = self.players.iter().find(|p| p.id == id) {
            let _ =
                p.tx.send(Out::Text(json!({"t": "said", "text": text}).to_string()));
        }
    }

    /// An order at the terminal: build a car on the pad, or paint the one in the bay.
    pub(crate) fn order(&mut self, id: u32, o: Order) {
        let Some(shop) = self.city.shop.clone() else {
            return;
        };
        let Some(k) = self.players.iter().position(|p| p.id == id) else {
            return;
        };
        let near = self.players[k]
            .character
            .and_then(|c| self.world.character(c).ok())
            .is_some_and(|c| {
                (Vec3::from(c.position()) - Vec3::from(shop.kiosk))
                    .with_y(0.0)
                    .length()
                    < KIOSK_REACH + 1.0
            });
        if !near {
            return self.tell(id, "Walk up to the terminal first.");
        }
        let paint = o.paint.as_deref().and_then(clean_paint);
        match o.order.as_str() {
            "paint" => {
                let Some(slot) = self.in_bay() else {
                    return self.tell(id, "Drive a car into the repair bay to paint it.");
                };
                let Some(paint) = paint else {
                    return self.tell(id, "Pick a colour first.");
                };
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
                let Some(&(model, name)) = SHOP_MODELS
                    .iter()
                    .find(|(m, _)| Some(*m) == o.model.as_deref())
                else {
                    return;
                };
                if model == "jeep3" {
                    return self.build_beam(id, name, &shop);
                }
                let pad = Vec3::from(shop.pad);
                // (a beam car on the pad waits to be driven off: it cannot be taken away)
                if self
                    .beams
                    .iter()
                    .any(|c| (c.body.frame().0 - pad).with_y(0.0).length() < 3.0)
                {
                    return self.tell(id, "Something's on the pad: move it off first.");
                }
                // the pad clear: a car the terminal built and nobody is in is taken away; any
                // other, and it waits
                let on_pad: Vec<usize> = (0..self.vehs.len())
                    .filter(|&s| {
                        pose(&self.world, self.vehs[s].built.chassis)
                            .is_some_and(|(p, _)| (p - pad).with_y(0.0).length() < 3.0)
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
                    self.built.iter().map(|b| b.0).find(|&s| !driven(self, s))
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
                let paint = paint.or_else(|| (model == "police").then(|| "copblack".to_string()));
                let floor = self.floor_at(pad.x, pad.z, 3.0);
                match self.spawn_vehicle(
                    model,
                    file,
                    slot as u32 + 1,
                    Vec3::new(pad.x, floor, pad.z),
                    shop.heading,
                    false,
                    paint,
                ) {
                    Ok(slot) => {
                        if model == "police" {
                            self.vehs[slot].siren = false;
                        }
                        self.built.push((slot, self.tick));
                        println!("play: player {id} built a {model} at the shop (slot {slot})");
                        self.event("built", pad, json!({"veh": slot, "model": model}));
                        self.tell(id, &format!("Your {name} is on the pad."));
                    }
                    Err(e) => eprintln!("play: building a {model}: {e}"),
                }
            }
            _ => {}
        }
    }

    /// A v3 jeep (D-39) built on the pad: the beam car the terminal built standing there made
    /// new, else the oldest it built nobody is in once there are `BUILT_BEAMS_MOST`, else a new
    /// one. A vehicle the terminal built on the pad, nobody in it, is taken away; anything else
    /// there waits. It comes in its own colours.
    fn build_beam(&mut self, id: u32, name: &str, shop: &city::AutoShop) {
        let pad = Vec3::from(shop.pad);
        let on = |p: Vec3| (p - pad).with_y(0.0).length() < 3.0;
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
        let again = if let Some(&c) = beams_on.first() {
            Some(c)
        } else if self.built_beams.len() >= BUILT_BEAMS_MOST {
            self.built_beams
                .iter()
                .map(|b| b.0)
                .find(|&c| self.beams[c].driver.is_none())
        } else {
            None
        };
        if again.is_none() && self.built_beams.len() >= BUILT_BEAMS_MOST {
            return self.tell(id, "Both v3 jeeps it built are being driven.");
        }
        for s in vehs_on {
            self.despawn_vehicle(s);
            self.built.retain(|b| b.0 != s);
        }
        let floor = self.floor_at(pad.x, pad.z, 3.0);
        let at = Vec3::new(pad.x, floor + 0.02, pad.z);
        let heading = shop.heading.to_radians();
        let car = match again {
            Some(c) => {
                self.reset_beam(c, at, heading);
                self.built_beams.retain(|b| b.0 != c);
                c
            }
            None => self.spawn_beam("jeep3", at, heading),
        };
        self.built_beams.push((car, self.tick));
        println!("play: player {id} built a jeep3 at the shop (beam car {car})");
        self.event("built", pad, json!({"beam": car, "model": "jeep3"}));
        self.tell(
            id,
            &format!("Your {name} is on the pad (in its own colours)."),
        );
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
            let vis = Vis {
                kind: "box",
                dims: half,
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: hex(colour),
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
        let head_at = w.feet + Vec3::Y * 1.9;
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
                self.event("say", head_at, json!({"text": line}));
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
                        println!("play: player {by} was handed a cheeseburger");
                        HAND[w.said % HAND.len()]
                    } else {
                        "Your hands are full! Come back hungry."
                    };
                    self.event("say", head_at, json!({"text": line}));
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
        self.worker = Some(w);
    }
}

/// An order at the terminal, from the page: `{"order": "build", "model": "jeep2", "paint":
/// "#c0392b"}` or `{"order": "paint", "paint": "#c0392b"}`.
#[derive(Deserialize)]
pub(crate) struct Order {
    pub order: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub paint: Option<String>,
}
