//! Bolt-on kits at a station (D-158; the owner, 2026-11-10: "the factory needs to be big and used
//! for building other contraptions", and 2026-11-11: "im not sure yet what contraptions, give some
//! suggestions, try some things out, maybe stuff that we already have code for (like adding blades
//! or cold air boosters to other cars? or plows, or trailer hitches?), maybe stuff we dont have
//! yet?"). He would rather not have money, mining or crafting: a kit costs nothing and goes on at
//! once.
//!
//! - **A station** (`Station`): a pad on the floor and a terminal beside it. Drive a car onto the
//!   pad and stop; E at the terminal lists the kits (`kits/*.toml`, `gmat::kit`) that fit it, those
//!   on it, and why the others do not; pick one and it is fitted, pick one on it and it comes off.
//!   The first stands in the auto shop: its paint bay is the pad, its terminal at the bay's back
//!   end; the second in the factory's build bay by the crane's pendant (`BAY_PAD`), when the
//!   factory is made (`make_stations`). Another is a `Station` more: a pad and a terminal anywhere.
//! - **Fitting is a rebuild** (`refit`): `gmat::vehicle::spawn` welds every panel as it builds a
//!   vehicle, and a kit's rams and springs are Jolt's vehicle's own, made then too, so the car is
//!   built again where it stands with the kit's panels at the end of its file's list, as the auto
//!   shop's painting and its repair bay build it (D-36, D-128): fixed while it is in. Its kits stay
//!   on through every rebuild after (`Veh::kits`), the repair bay's and the painting's.
//! - **What a kit does once on** is the code its panels came from or code of its own here: the plow
//!   rises on L (`plow.rs`, any vehicle with a `plow_frame`); the rams are the lowrider's switches
//!   (`lowrider.rs`, any vehicle with rams; L is the plow's when both are on); the trailer hitch's
//!   ball joint to a small trailer (`Tow`, E at the ball); the winch's hook on a rope (`Winch`: T,
//!   G, V); the roof saw spun by its motor and cutting what it sweeps through (`Saw`: Y).

use super::*;
use gmat::kit::{Fitted, KitFile};
use oxijolt::{ObjectLayer, PointConstraint, PointConstraintSettings};

/// The kit keys the page sends while you drive (`Input::kit`): T, G, V and Y held.
pub(crate) const KEY_T: u8 = 1;
pub(crate) const KEY_G: u8 = 2;
pub(crate) const KEY_V: u8 = 4;
pub(crate) const KEY_Y: u8 = 8;
/// A vehicle on a station's pad is fitted only slower than this (m/s).
const STILL: f32 = 1.0;
/// The small trailer the hitch tows, and its coupler against its bed's middle (`vehicles/utility.toml`).
pub(crate) const TRAILER: &str = "utility";
pub(crate) const COUPLER: Vec3 = Vec3::new(0.0, 0.085, 2.4);
/// E at the ball couples a trailer whose coupler is within this of it (m).
pub(crate) const COUPLE_REACH: f32 = 0.6;
/// The coupling tears off past this force (N), averaged over `TOW_WINDOW` s: a 2-inch ball is
/// rated for 3,500 kg on it, and a hitch fails at several times its rating.
pub(crate) const TOW_BREAKS: f32 = 120_000.0;
const TOW_WINDOW: f32 = 0.1;
/// The winch: the longest it pays out (m), its speed in and out (m/s), the most it pulls (N, a
/// 9,000 lb winch's), what its wire rope holds (N), and the hook (half sizes, kg).
pub(crate) const WINCH_LONGEST: f32 = 12.0;
pub(crate) const WINCH_SPEED: f32 = 1.0;
pub(crate) const WINCH_PULL: f32 = 40_000.0;
pub(crate) const WINCH_BREAKS: f32 = 120_000.0;
const HOOK: [f32; 3] = [0.06, 0.09, 0.05];
const HOOK_MASS: f32 = 12.0;
/// The rope drawn in up to this many pieces of `PIECE` m each, as many as its length takes, packed
/// along it (the factory's crane's way, D-149).
const ROPE_PIECES: usize = 26;
const PIECE: f32 = 0.5;
/// The saw's speed spun up (rad/s: 300 rpm) and its motor's most torque (N·m); what it struck it
/// strikes again only after `SAW_AGAIN` ticks (one pass, one stroke, as the rotor's).
pub(crate) const SAW_SPEED: f32 = 31.4;
const SAW_TORQUE: f32 = 400.0;
const SAW_AGAIN: u32 = 15;

/// The factory's build bay's station's pad (x0, z0, x1, z1), by the crane's pendant (`crane::PENDANT`)
/// inside its bay (`crane::BAY`).
pub(crate) const BAY_PAD: [f32; 4] = [108.0, 212.0, 114.0, 224.0];

/// A station: a pad (x0, z0, x1, z1) a vehicle stands on to be fitted, and its terminal's screen.
#[derive(Clone, Debug)]
pub(crate) struct Station {
    pub(crate) name: &'static str,
    pub(crate) pad: [f32; 4],
    pub(crate) screen: Vec3,
}

/// A trailer held to a car's ball by a ball joint, and the forces it carried the last `TOW_WINDOW`.
pub(crate) struct Tow {
    pub(crate) car: usize,
    pub(crate) trailer: usize,
    pub(crate) joint: ConstraintId<PointConstraint>,
    recent: VecDeque<f32>,
    pub(crate) most: f32,
}

/// A winch's hook on its rope from the fairlead, what the hook holds, and its drawn pieces.
pub(crate) struct Winch {
    pub(crate) car: usize,
    pub(crate) drum: BodyId,
    pub(crate) hook: BodyId,
    hook_obj: usize,
    pub(crate) rope: Rope,
    pieces: Vec<usize>,
    pub(crate) held: Option<(BodyId, ConstraintId<PointConstraint>)>,
    keys: u8,
}

/// A roof saw: whether it is asked to spin, its blade's pose last tick, what it struck lately, the
/// keys held last tick, and what it took off (for the measures).
pub(crate) struct Saw {
    pub(crate) car: usize,
    pub(crate) on: bool,
    last: Option<(Vec3, Quat)>,
    recent: Vec<(BodyId, u32)>,
    keys: u8,
    pub(crate) strikes: u32,
}

impl Game {
    /// The kits' files read again (`kits/*.toml`): at the start and whenever a terminal's menu
    /// opens or takes an order, so an edit on the dev server shows at the next.
    pub(crate) fn load_kits(&mut self) {
        let (lib, errors) = gmat::kit::library(&self.root);
        for e in errors {
            eprintln!("play: a kit: {e}");
        }
        self.kit_lib = lib;
    }

    /// The stations, at the first step after everything (their terminals are drawn, not bodies, so
    /// nothing made before them moves): the auto shop's, its paint bay the pad and its terminal at
    /// the bay's back end by the wall.
    pub(crate) fn make_stations(&mut self) {
        self.load_kits();
        let Some(shop) = self.city.shop.clone() else {
            return;
        };
        let pad = shop.paint;
        // (at the back end of the paint bay, a metre short of it, level with the shop's terminal)
        let screen = Vec3::new(pad[0] - 1.0, shop.kiosk[1], shop.kiosk[2]);
        self.add_station(Station {
            name: "the auto shop",
            pad,
            screen,
        });
        // the factory's build bay (D-149), when the crane is over it: a pad by the crane's pendant,
        // under the crane's reach, so it can lift a part onto the car on it, the terminal at the
        // pad's west end
        if self.crane.is_some() {
            let pad = BAY_PAD;
            let (x, z) = (pad[0] - 1.2, (pad[1] + pad[3]) / 2.0);
            let floor = self.floor_at(x, z, 4.0);
            self.add_station(Station {
                name: "the factory's build bay",
                pad,
                screen: Vec3::new(x, floor + 1.07, z),
            });
        }
    }

    /// A station added where it says, its terminal drawn: a post, a head facing the pad and a lit
    /// screen, an amber lamp over it.
    pub(crate) fn add_station(&mut self, st: Station) {
        let mid = Vec3::new(
            (st.pad[0] + st.pad[2]) / 2.0,
            0.0,
            (st.pad[1] + st.pad[3]) / 2.0,
        );
        let toward = (mid - st.screen).with_y(0.0).normalize_or(Vec3::X);
        let turn = Quat::from_rotation_y(toward.x.atan2(toward.z));
        let floor = st.screen.y - 1.07;
        let b = |at: Vec3, half: [f32; 3], colour: Value| Vis {
            kind: "box",
            dims: half,
            at,
            rot: Quat::IDENTITY,
            colour,
        };
        let parts = vec![
            b(
                Vec3::new(0.0, floor + 0.45, -0.05),
                [0.16, 0.45, 0.12],
                json!({"hex": "#2a2f3a"}),
            ),
            b(
                Vec3::new(0.0, st.screen.y, 0.0),
                [0.34, 0.24, 0.1],
                json!({"hex": "#3a4252"}),
            ),
            b(
                Vec3::new(0.0, st.screen.y, 0.105),
                [0.28, 0.18, 0.01],
                json!({"glow": "#ffb347"}),
            ),
            b(
                Vec3::new(0.0, st.screen.y + 0.42, 0.0),
                [0.36, 0.07, 0.04],
                json!({"glow": "#ff8a1a"}),
            ),
        ];
        let id = self.add_obj(None, None, parts);
        self.objs[id].fixed = Some((st.screen.with_y(0.0), turn));
        self.stations.push(st);
    }

    /// The station whose terminal player `k` stands within reach of.
    fn station_near(&self, k: usize) -> Option<usize> {
        let at = self.players[k]
            .character
            .and_then(|c| self.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))?;
        self.stations
            .iter()
            .position(|s| (at - s.screen).with_y(0.0).length() < shop::KIOSK_REACH + 1.0)
    }

    /// The vehicle standing on station `s`'s pad, if any.
    pub(crate) fn on_station(&self, s: usize) -> Option<usize> {
        let pad = self.stations.get(s)?.pad;
        self.vehs.iter().position(|v| {
            v.model != TRAILER
                && pose(&self.world, v.built.chassis).is_some_and(|(p, _)| {
                    p.x >= pad[0] && p.x <= pad[2] && p.z >= pad[1] && p.z <= pad[3] && p.y < 2.5
                })
        })
    }

    /// The menu of station `s` for the vehicle on its pad: each kit's id, name, about, keys,
    /// whether it is on, and why it does not fit if it does not.
    pub(crate) fn kits_menu(&self, s: usize) -> Value {
        let st = &self.stations[s];
        let Some(slot) = self.on_station(s) else {
            return json!({"t": "kits", "station": st.name, "veh": Value::Null, "kits": []});
        };
        let v = &self.vehs[slot];
        let on: Vec<&str> = v.kits.iter().map(|f| f.id.as_str()).collect();
        // (whether a kit fits is asked of the vehicle's own file, without its kits)
        let plain = vehicle::load(&self.root.join(vehicle::model_path(v.model))).ok();
        let others: Vec<&KitFile> = self
            .kit_lib
            .iter()
            .filter(|(id, _)| on.contains(&id.as_str()))
            .map(|(_, k)| k)
            .collect();
        let kits: Vec<Value> = self
            .kit_lib
            .iter()
            .map(|(id, k)| {
                let fitted = on.contains(&id.as_str());
                let why = if fitted {
                    None
                } else {
                    match &plain {
                        Some(f) => gmat::kit::misfit(k, v.model, f, &others),
                        None => Some("cannot read its file".into()),
                    }
                };
                json!({"id": id, "name": k.name, "about": k.about, "keys": k.keys,
                       "on": fitted, "why": why})
            })
            .collect();
        let speed = self
            .world
            .body(v.built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        json!({"t": "kits", "station": st.name, "veh": slot, "model": v.model,
               "name": v.file.name, "moving": speed >= STILL, "kits": kits})
    }

    /// E at a station's terminal: its menu, to you alone.
    pub(crate) fn open_kits(&mut self, k: usize, s: usize) {
        self.load_kits();
        let msg = self.kits_menu(s).to_string();
        let _ = self.players[k].tx.send(Out::Text(msg));
    }

    /// An order at a station's terminal (`fit` or `unfit`, the kit's id in `model`).
    pub(crate) fn kit_order(&mut self, id: u32, o: &shop::Order) {
        let Some(k) = self.players.iter().position(|p| p.id == id) else {
            return;
        };
        let Some(s) = self.station_near(k) else {
            return self.tell(id, "Walk up to the bolt-on terminal first.");
        };
        self.load_kits();
        let Some(slot) = self.on_station(s) else {
            return self.tell(id, "Drive a car onto the pad and stop first.");
        };
        let Some(kit) = o.model.clone() else {
            return;
        };
        let Some((_, file)) = self.kit_lib.iter().find(|(i, _)| *i == kit).cloned() else {
            return;
        };
        let speed = self
            .world
            .body(self.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length());
        if speed >= STILL {
            return self.tell(id, "Stop on the pad first.");
        }
        let mut ids: Vec<String> = self.vehs[slot].kits.iter().map(|f| f.id.clone()).collect();
        let fit = o.order == "fit";
        if fit {
            if ids.contains(&kit) {
                return;
            }
            ids.push(kit.clone());
        } else {
            if !ids.contains(&kit) {
                return;
            }
            ids.retain(|i| *i != kit);
        }
        let before = self.vehs[slot].kits.len();
        match self.refit(slot, None, Some(ids)) {
            Ok(()) => {
                let now = &self.vehs[slot].kits;
                if fit && now.len() == before {
                    return self.tell(id, &format!("The {} does not fit it.", file.name));
                }
                let mass = now.iter().find(|f| f.id == kit).map_or(0.0, |f| f.mass);
                if fit && kit == "hitch" {
                    if let Err(e) = self.trailer_for(slot) {
                        eprintln!("play: a trailer for slot {slot}: {e}");
                    }
                }
                let at = self.body_at(self.vehs[slot].built.chassis);
                self.event("kit", at, json!({"veh": slot, "kit": kit, "on": fit}));
                println!(
                    "play: player {id} {} the {} {} the {} (slot {slot}, {mass:.0} kg)",
                    if fit { "fitted" } else { "took" },
                    file.name,
                    if fit { "to" } else { "off" },
                    self.vehs[slot].model
                );
                let keys: Vec<String> = file
                    .keys
                    .iter()
                    .map(|[key, what]| format!("{key}: {what}"))
                    .collect();
                if fit {
                    self.tell(
                        id,
                        &format!(
                            "The {} is on ({mass:.0} kg). {}",
                            file.name,
                            keys.join("; ")
                        ),
                    );
                } else {
                    self.tell(id, &format!("The {} is off.", file.name));
                }
                let msg = self.kits_menu(s).to_string();
                let _ = self.players[k].tx.send(Out::Text(msg));
            }
            Err(e) => eprintln!("play: fitting slot {slot}: {e}"),
        }
    }

    /// Vehicle `slot` made again where it stands, new, in its paint or `paint`, with its kits or
    /// `kits` (their ids, in the order they went on); whoever drove it still in it; a trailer that
    /// was coupled to it coupled again.
    pub(crate) fn refit(
        &mut self,
        slot: usize,
        paint: Option<String>,
        kits: Option<Vec<String>>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let ids =
            kits.unwrap_or_else(|| self.vehs[slot].kits.iter().map(|f| f.id.clone()).collect());
        let trailer = self.tows.iter().find(|t| t.car == slot).map(|t| t.trailer);
        let saw_on = self.saws.iter().any(|s| s.car == slot && s.on);
        let driver = self
            .players
            .iter()
            .position(|p| p.mode == Mode::Drive { veh: slot });
        if let Some(k) = driver {
            self.exit_vehicle(k);
        }
        // (its engine and gear as they were: made new, not parked anew, D-96)
        let (run, gear, parked) = (
            self.vehs[slot].ign.run,
            self.vehs[slot].gear,
            self.vehs[slot].ign.parked,
        );
        let (p, r) = pose(&self.world, self.vehs[slot].built.chassis).ok_or("no chassis")?;
        let fwd = r * Vec3::Z;
        let heading = fwd.x.atan2(fwd.z).to_degrees();
        let (model, group) = (self.vehs[slot].model, self.vehs[slot].group);
        let paint = paint.or_else(|| self.vehs[slot].paint.clone());
        let mut file =
            vehicle::load(&self.root.join(vehicle::model_path(model))).map_err(|e| e.join("; "))?;
        let (fitted, refused) = gmat::kit::fit_all(&self.kit_lib, &ids, model, &mut file);
        for why in refused {
            println!("play: a kit left off the {model}: {why}");
        }
        tune(&mut file);
        // (the numbers it was ordered with at the factory, D-149, after the tune as it has them)
        let spec = self.vehs[slot].spec;
        if let Some(s) = spec {
            s.apply(&mut file);
        }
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
        self.vehs[slot].ign.run = run;
        self.vehs[slot].ign.parked = parked;
        self.vehs[slot].gear = gear;
        self.vehs[slot].want = gear;
        self.vehs[slot].kits = fitted;
        self.vehs[slot].spec = spec;
        self.kit_parts_in(slot);
        if saw_on {
            for s in self.saws.iter_mut().filter(|s| s.car == slot) {
                s.on = true;
            }
        }
        if let Some(t) = trailer
            && self.vehs[slot]
                .kits
                .iter()
                .any(|f| f.points.contains_key("ball"))
        {
            let _ = self.couple_tow(slot, t, COUPLE_REACH * 2.0);
        }
        if let Some(k) = driver {
            self.enter_vehicle(k, slot)?;
        }
        Ok(())
    }

    /// What vehicle `slot`'s kits need beyond their panels, made: a winch's hook on its rope, a
    /// saw's state.
    fn kit_parts_in(&mut self, slot: usize) {
        let kits = self.vehs[slot].kits.clone();
        for f in &kits {
            // (a mounted gun, D-163)
            let gun = self
                .kit_lib
                .iter()
                .find(|(i, _)| *i == f.id)
                .and_then(|(_, k)| k.gun.clone());
            if let (Some(spec), Some(&muzzle)) = (gun, f.points.get("muzzle")) {
                self.make_mounted(slot, &f.id, spec, muzzle);
            }
            if let Some(&fairlead) = f.points.get("fairlead") {
                if let Err(e) = self.make_winch(slot, fairlead) {
                    eprintln!("play: a winch on slot {slot}: {e}");
                }
            }
            if f.points.contains_key("hub") {
                self.saws.push(Saw {
                    car: slot,
                    on: false,
                    last: None,
                    recent: Vec::new(),
                    keys: 0,
                    strikes: 0,
                });
            }
        }
    }

    /// What vehicle `slot`'s kits made beyond their panels, taken away (it leaves the world, or is
    /// built again): its winch's hook and rope, its saw, a coupling it is either end of.
    pub(crate) fn kit_parts_out(&mut self, slot: usize) {
        let (gone, kept): (Vec<Winch>, Vec<Winch>) = std::mem::take(&mut self.winches)
            .into_iter()
            .partition(|w| w.car == slot);
        self.winches = kept;
        for mut w in gone {
            if let Some((_, j)) = w.held.take() {
                let _ = self.world.remove_constraint(j);
            }
            w.rope.cut(&mut self.world);
            for o in w.pieces.iter().copied().chain([w.hook_obj]) {
                self.remove_obj(o);
            }
            let _ = self.world.remove_body(w.hook);
        }
        self.saws.retain(|s| s.car != slot);
        self.mounteds.retain(|m| m.car != slot);
        let (gone, kept): (Vec<Tow>, Vec<Tow>) = std::mem::take(&mut self.tows)
            .into_iter()
            .partition(|t| t.car == slot || t.trailer == slot);
        self.tows = kept;
        for t in gone {
            let _ = self.world.remove_constraint(t.joint);
        }
    }

    // ------------------------------------------------------------ the hitch
    /// Car `slot`'s tow ball in the world, if it has one still on it.
    pub(crate) fn ball_of(&self, slot: usize) -> Option<Vec3> {
        let v = self.vehs.get(slot)?;
        let ball = v.kits.iter().find_map(|f| f.points.get("ball"))?;
        if !v
            .built
            .panels
            .iter()
            .any(|p| p.id == "kit_hitch_ball" && p.weld.is_some())
        {
            return None;
        }
        let (p, r) = pose(&self.world, v.built.chassis)?;
        Some(p + r * *ball)
    }

    /// Trailer `slot`'s coupler in the world.
    pub(crate) fn coupler_of(&self, slot: usize) -> Option<Vec3> {
        let v = self.vehs.get(slot)?;
        if v.model != TRAILER
            || !v
                .built
                .panels
                .iter()
                .any(|p| p.id == "tongue" && p.weld.is_some())
        {
            return None;
        }
        let (p, r) = pose(&self.world, v.built.chassis)?;
        Some(p + r * COUPLER)
    }

    /// Car `car`'s trailer made behind it, coupled: the one it had, made again there, or a new one.
    pub(crate) fn trailer_for(&mut self, car: usize) -> Result<usize, Box<dyn std::error::Error>> {
        let ball = self.ball_of(car).ok_or("no ball")?;
        let (_, r) = pose(&self.world, self.vehs[car].built.chassis).ok_or("no chassis")?;
        let fwd = r * Vec3::Z;
        let heading = fwd.with_y(0.0).x.atan2(fwd.with_y(0.0).z);
        let turn = Quat::from_rotation_y(heading);
        let mut file = vehicle::load(&self.root.join(vehicle::model_path(TRAILER)))
            .map_err(|e| e.join("; "))?;
        tune(&mut file);
        let w = &file.wheels;
        let rise = w.radius + w.suspension[1] - w.attach + 0.02;
        let centre = ball - turn * COUPLER;
        let slot = match self.trailer_of.get(&car).copied() {
            Some(s) if s < self.vehs.len() && self.vehs[s].model == TRAILER => {
                self.despawn_vehicle(s);
                s
            }
            _ => self.vehs.len(),
        };
        let slot = self.spawn_vehicle(
            TRAILER,
            file,
            slot as u32 + 1,
            centre - Vec3::Y * rise,
            heading.to_degrees(),
            false,
            None,
        )?;
        self.trailer_of.insert(car, slot);
        self.couple_tow(car, slot, COUPLE_REACH * 2.0)?;
        Ok(slot)
    }

    /// Trailer `trailer`'s coupler held to car `car`'s ball by a ball joint, if they are within
    /// `reach` of each other (the joint draws them together).
    pub(crate) fn couple_tow(
        &mut self,
        car: usize,
        trailer: usize,
        reach: f32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let ball = self.ball_of(car).ok_or("no ball")?;
        let coupler = self.coupler_of(trailer).ok_or("no coupler")?;
        if ball.distance(coupler) > reach {
            return Err("too far".into());
        }
        let (a, b) = (
            self.vehs[car].built.chassis,
            self.vehs[trailer].built.chassis,
        );
        let joint = self.world.create_constraint(
            a,
            b,
            &PointConstraintSettings::new(v3(ball))
                .point1(v3(ball))
                .point2(v3(coupler)),
        )?;
        self.tows.retain(|t| t.car != car && t.trailer != trailer);
        self.tows.push(Tow {
            car,
            trailer,
            joint,
            recent: VecDeque::new(),
            most: 0.0,
        });
        self.trailer_of.insert(car, trailer);
        self.wake_vehicle(car);
        self.wake_vehicle(trailer);
        Ok(())
    }

    /// E at car `slot`'s ball, on foot: its trailer uncoupled, or the trailer whose coupler is
    /// within reach of the ball coupled.
    pub(crate) fn hitch_use(&mut self, k: usize, slot: usize) {
        let id = self.players[k].id;
        let Some(ball) = self.ball_of(slot) else {
            return;
        };
        if let Some(i) = self.tows.iter().position(|t| t.car == slot) {
            let t = self.tows.remove(i);
            let _ = self.world.remove_constraint(t.joint);
            self.wake_vehicle(t.trailer);
            println!("play: player {id} uncoupled a trailer");
            self.event("hitch", ball, json!({"on": false}));
            return;
        }
        let near = (0..self.vehs.len())
            .filter_map(|s| self.coupler_of(s).map(|c| (s, c.distance(ball))))
            .filter(|&(s, d)| d <= COUPLE_REACH && !self.tows.iter().any(|t| t.trailer == s))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        match near {
            Some((t, _)) => {
                if self.couple_tow(slot, t, COUPLE_REACH).is_ok() {
                    println!("play: player {id} coupled a trailer");
                    self.event("hitch", ball, json!({"on": true}));
                }
            }
            None => self.tell(id, "Back the ball up under a trailer's coupler first."),
        }
    }

    // ------------------------------------------------------------ the winch
    /// Car `slot`'s winch: its hook hung under the fairlead (`fairlead`, in the chassis's frame) on
    /// its rope, tied to the drum.
    fn make_winch(
        &mut self,
        slot: usize,
        fairlead: Vec3,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let v = &self.vehs[slot];
        let drum = v
            .built
            .panels
            .iter()
            .find(|p| p.id == "kit_winch_drum")
            .map(|p| p.body)
            .ok_or("no drum")?;
        let collision = v.built.collision.clone();
        let (cp, cr) = pose(&self.world, v.built.chassis).ok_or("no chassis")?;
        let lead = cp + cr * fairlead;
        let hook_at = lead - Vec3::Y * 0.35;
        let hook = self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::from(HOOK))?,
            &BodySettings::new_dynamic()
                .position(v3(hook_at))
                .rotation(cr.into())
                .mass(HOOK_MASS)
                .friction(0.7)
                .angular_damping(0.5)
                .allow_sleeping(false)
                .collision_group(collision),
        )?;
        let dark = json!({"p": 6});
        let hook_obj = self.add_obj(
            Some(hook),
            None,
            vec![
                Vis {
                    kind: "box",
                    dims: [HOOK[0], HOOK[1] * 0.5, HOOK[2]],
                    at: Vec3::new(0.0, HOOK[1] * 0.5, 0.0),
                    rot: Quat::IDENTITY,
                    colour: json!({"hex": "#d8a21a"}),
                },
                Vis {
                    kind: "box",
                    dims: [0.02, HOOK[1] * 0.5, HOOK[2] * 0.8],
                    at: Vec3::new(0.0, -HOOK[1] * 0.5, 0.0),
                    rot: Quat::IDENTITY,
                    colour: dark.clone(),
                },
            ],
        );
        self.objs[hook_obj].mat = "metal";
        let (dp, dr) = pose(&self.world, drum).ok_or("no drum")?;
        let mut rec = Recorder::new(DT, 0.002);
        let rope = Rope::tie(
            &mut self.world,
            &mut rec,
            "winch",
            [
                Anchor::On(drum, dr.inverse() * (lead - dp)),
                Anchor::On(hook, Vec3::new(0.0, HOOK[1], 0.0)),
            ],
            Some(0.4),
            Some(WINCH_BREAKS),
            WINCH_PULL,
        )?;
        let mut pieces = Vec::new();
        for _ in 0..ROPE_PIECES {
            let o = self.add_obj(
                None,
                None,
                vec![Vis {
                    kind: "cyl",
                    dims: [PIECE / 2.0 + 0.01, 0.016, 0.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour: json!({"hex": "#9aa0a8"}),
                }],
            );
            self.objs[o].fixed = Some((hook_at, Quat::IDENTITY));
            pieces.push(o);
        }
        self.winches.push(Winch {
            car: slot,
            drum,
            hook,
            hook_obj,
            rope,
            pieces,
            held: None,
            keys: 0,
        });
        Ok(())
    }

    /// Winch `i`'s hook takes hold of the moving body nearest its tip (not its own car, nor flesh,
    /// which Jolt's joints refuse on a ragdoll), or lets go of what it held.
    pub(crate) fn winch_grab(&mut self, i: usize) {
        if let Some((_, j)) = self.winches[i].held.take() {
            let _ = self.world.remove_constraint(j);
            let at = self.body_at(self.winches[i].hook);
            println!("play: a winch's hook let go");
            self.event("hook", at, json!({"on": false}));
            return;
        }
        let (hook, car) = (self.winches[i].hook, self.winches[i].car);
        let Some((hp, hr)) = pose(&self.world, hook) else {
            return;
        };
        let tip = hp + hr * Vec3::new(0.0, -HOOK[1], 0.0);
        let Some((body, point)) = self.under_hook(tip, hook, car) else {
            return;
        };
        // (a car's panel: held by its chassis, as the crane's magnet takes a car, D-149)
        let body = self
            .vehs
            .iter()
            .find(|v| {
                v.built
                    .panels
                    .iter()
                    .any(|p| p.body == body && p.weld.is_some())
            })
            .map_or(body, |v| v.built.chassis);
        let Ok(j) =
            self.world
                .create_constraint(hook, body, &PointConstraintSettings::new(v3(point)))
        else {
            return;
        };
        if let Ok(mut b) = self.world.body_mut(body) {
            b.activate();
        }
        let mass = self
            .world
            .body(body)
            .ok()
            .and_then(|b| b.mass())
            .unwrap_or(0.0);
        println!("play: a winch's hook took hold of a body of {mass:.0} kg");
        self.event("hook", point, json!({"on": true}));
        self.winches[i].held = Some((body, j));
    }

    /// The moving body nearest the hook's tip at `tip`, within a hand's breadth, that is not of car
    /// `car` nor flesh, and where on it.
    fn under_hook(&self, tip: Vec3, hook: BodyId, car: usize) -> Option<(BodyId, Vec3)> {
        let shape = Shape::new_box(oxijolt::Vec3::new(0.3, 0.3, 0.3)).ok()?;
        let q = oxijolt::CollideShape::new(&shape, v3(tip), Quat::IDENTITY.into());
        let layers = [ObjectLayer::MOVING, vehicle::PANEL, vehicle::CABIN];
        let v = &self.vehs[car];
        let mut mine: Vec<BodyId> = vec![hook, v.built.chassis];
        mine.extend(v.built.panels.iter().map(|p| p.body));
        let filter = QueryFilter::new()
            .object_layers(&layers)
            .exclude_bodies(&mine);
        let flesh = |b: BodyId| {
            self.zombies.iter().any(|z| z.body.parts.contains(&b))
                || self.corpses.iter().any(|z| z.parts.contains(&b))
                || self.pieces.iter().any(|z| z.parts.contains(&b))
        };
        let mut best: Option<(f32, BodyId, Vec3)> = None;
        for hit in self.world.collide_shape(&q, &filter).unwrap_or_default() {
            let Ok(b) = self.world.body(hit.body) else {
                continue;
            };
            if b.motion_type() != MotionType::Dynamic || b.is_sensor() || flesh(hit.body) {
                continue;
            }
            let p = Vec3::from(hit.point_on_body);
            let d = (p - tip).length();
            if best.is_none_or(|(bd, _, _)| d < bd) {
                best = Some((d, hit.body, p));
            }
        }
        best.map(|(_, b, p)| (b, p))
    }

    // ------------------------------------------------------------ each tick
    /// Before the world's step: the kit keys of each kitted vehicle's driver (T, G, V and Y: the
    /// winch and the saw), the winches' reels, the saws' motors, and the trailers' brakes.
    pub(crate) fn kits_tick(&mut self) {
        let held = |g: &Game, slot: usize| -> u8 {
            g.vehs[slot]
                .driver
                .and_then(|id| g.players.iter().find(|p| p.id == id))
                .map_or(0, |p| p.input.kit)
        };
        for i in 0..self.winches.len() {
            let car = self.winches[i].car;
            let keys = held(self, car) | self.kit_forced.get(&car).copied().unwrap_or(0);
            let was = self.winches[i].keys;
            self.winches[i].keys = keys;
            if keys & KEY_T != 0 && was & KEY_T == 0 {
                self.winch_grab(i);
            }
            let w = &mut self.winches[i];
            w.rope.speed = if keys & KEY_G != 0 {
                -WINCH_SPEED
            } else if keys & KEY_V != 0 && w.rope.length < WINCH_LONGEST {
                WINCH_SPEED
            } else {
                0.0
            };
        }
        for i in 0..self.saws.len() {
            let car = self.saws[i].car;
            let keys = held(self, car) | self.kit_forced.get(&car).copied().unwrap_or(0);
            let was = self.saws[i].keys;
            self.saws[i].keys = keys;
            if keys & KEY_Y != 0 && was & KEY_Y == 0 {
                self.saws[i].on = !self.saws[i].on;
                let on = self.saws[i].on;
                let at = self.body_at(self.vehs[car].built.chassis);
                self.event("saw", at, json!({"veh": car, "on": on}));
            }
            // (spun by the engine: off, it runs down)
            let running = !matches!(
                self.vehs[car].ign.run,
                ignition::Run::Off | ignition::Run::Stalled
            ) || self.kit_forced.contains_key(&car);
            let on = self.saws[i].on && running;
            if let Some(h) = self.vehs[car].built.powered("kit_saw_blade") {
                if on {
                    h.spin(SAW_SPEED, SAW_TORQUE);
                } else {
                    h.free();
                }
            }
            if on {
                self.wake_vehicle(car);
            }
        }
        // (a small trailer coupled rolls free; standing on its own, its hand brake is on)
        for slot in 0..self.vehs.len() {
            if self.vehs[slot].model != TRAILER {
                continue;
            }
            let towed = self.tows.iter().any(|t| t.trailer == slot);
            self.vehs[slot].built.set_input(
                &mut self.world,
                DriverInput {
                    hand_brake: if towed { 0.0 } else { 1.0 },
                    ..DriverInput::default()
                },
            );
            if let Ride::Car(id) = self.vehs[slot].built.vehicle {
                let _ = self.world.vehicle_mut(id).map(|mut c| c.set_gear(0, 0.0));
            }
        }
        // (the mounted guns aimed and fired, D-163)
        self.mounted_tick();
        // (a coupling whose ball or tongue is torn off goes with it)
        let loose: Vec<usize> = self
            .tows
            .iter()
            .enumerate()
            .filter(|(_, t)| self.ball_of(t.car).is_none() || self.coupler_of(t.trailer).is_none())
            .map(|(i, _)| i)
            .collect();
        for i in loose.into_iter().rev() {
            let t = self.tows.remove(i);
            let _ = self.world.remove_constraint(t.joint);
        }
    }

    /// After the world's step: each winch's rope (its tension, a snap, its length for the next
    /// step) and its pieces drawn; each saw's sweep through flesh; each coupling's force, torn off
    /// past its rating.
    pub(crate) fn kits_after(&mut self) {
        let mut snapped = Vec::new();
        for (i, w) in self.winches.iter_mut().enumerate() {
            if w.rope.after_step(&mut self.world).is_some() {
                snapped.push(i);
            }
            w.rope.speed = 0.0;
        }
        for i in snapped {
            let at = self.body_at(self.winches[i].hook);
            println!(
                "play: a winch's rope snapped ({:.0} kN)",
                self.winches[i].rope.tension / 1000.0
            );
            self.event("snap", at, json!({}));
        }
        for i in 0..self.winches.len() {
            self.draw_winch(i);
        }
        for i in 0..self.saws.len() {
            self.saw_sweep(i);
        }
        let window = ((TOW_WINDOW / DT).round() as usize).max(1);
        let mut torn = Vec::new();
        for (i, t) in self.tows.iter_mut().enumerate() {
            let Ok(c) = self.world.constraint(t.joint) else {
                torn.push((i, 0.0));
                continue;
            };
            let f = Vec3::from(c.total_lambda_position()).length() / DT;
            t.recent.push_back(f);
            if t.recent.len() > window {
                t.recent.pop_front();
            }
            let mean = t.recent.iter().sum::<f32>() / t.recent.len() as f32;
            t.most = t.most.max(mean);
            if mean > TOW_BREAKS {
                torn.push((i, mean));
            }
        }
        for (i, f) in torn.into_iter().rev() {
            let t = self.tows.remove(i);
            let _ = self.world.remove_constraint(t.joint);
            let at = self.coupler_of(t.trailer).unwrap_or(Vec3::ZERO);
            println!("play: a trailer tore off its hitch ({:.0} kN)", f / 1000.0);
            self.event("tear", at, json!({"panel": "hitch"}));
        }
    }

    /// Winch `i`'s rope drawn in its pieces from the fairlead to the hook: straight taut, hanging
    /// in a parabola of its length slack (`gmat::rope`'s), out of sight snapped.
    fn draw_winch(&mut self, i: usize) {
        let w = &self.winches[i];
        let ends = w.rope.ends();
        let (a, b) = (ends[0].point(&self.world), ends[1].point(&self.world));
        let gone = w.rope.broken() || !a.is_finite() || !b.is_finite();
        let span = a.distance(b);
        let sag = (3.0 * span * (w.rope.length - span).max(0.0) / 8.0).sqrt();
        let at = |u: f32| a.lerp(b, u) - Vec3::Y * (4.0 * sag * u * (1.0 - u));
        let used = ((span.max(w.rope.length.min(span + 2.0 * sag)) / PIECE).ceil() as usize)
            .clamp(1, w.pieces.len());
        let pieces = w.pieces.clone();
        for (k, o) in pieces.into_iter().enumerate() {
            let place = if gone || k >= used {
                (Vec3::new(0.0, -100.0, 0.0), Quat::IDENTITY)
            } else {
                // (each piece at its share of the way, along the rope there)
                let u = (k as f32 + 0.5) / used as f32;
                let du = 0.5 / used as f32;
                let d = at(u + du) - at(u - du);
                (
                    at(u),
                    Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y)),
                )
            };
            if let Some(ob) = self.objs.get_mut(o) {
                ob.fixed = Some(place);
            }
        }
    }

    /// Saw `i`'s blade's sweep through the tick against flesh: its line from tip to tip at every
    /// step of its turn (`gmat::heli::blade_lines`, the rotor's), a ray against flesh's layer and each
    /// player's body as drawn; what it meets it cuts as the rotor's blade does (`blade_through`),
    /// and what it gave, the blade gives up.
    fn saw_sweep(&mut self, i: usize) {
        let car = self.saws[i].car;
        let v = &self.vehs[car];
        let Some(blade) = v
            .built
            .panels
            .iter()
            .find(|p| p.id == "kit_saw_blade" && p.weld.is_some())
        else {
            self.saws[i].last = None;
            return;
        };
        let (body, reach) = (blade.body, blade.half.x);
        let mass_blade = v
            .file
            .panels
            .iter()
            .find(|p| p.id == "kit_saw_blade")
            .map_or(18.0, |p| p.mass);
        let by = v.driver;
        let Some(now) = pose(&self.world, body) else {
            return;
        };
        let (rv, rw) = self
            .world
            .body(body)
            .map(|b| {
                (
                    Vec3::from(b.linear_velocity()),
                    Vec3::from(b.angular_velocity()),
                )
            })
            .unwrap_or_default();
        let last = self.saws[i].last.replace(now);
        for r in self.saws[i].recent.iter_mut() {
            r.1 = r.1.saturating_sub(1);
        }
        self.saws[i].recent.retain(|r| r.1 > 0);
        let Some(last) = last else {
            return;
        };
        // (turning slower than a blade cuts at its tip, it only knocks: nothing to sweep)
        let spin = (rw
            - self
                .world
                .body(v.built.chassis)
                .map_or(Vec3::ZERO, |b| Vec3::from(b.angular_velocity())))
        .length();
        if spin * reach < GIB_THROWN_SPEED * 0.5 {
            return;
        }
        let inertia = mass_blade * (2.0 * reach).powi(2) / 12.0;
        let recent: Vec<BodyId> = self.saws[i].recent.iter().map(|r| r.0).collect();
        let lines = gmat::heli::blade_lines(last, now, reach);
        let mut segments = Vec::new();
        for (hub, tips) in &lines {
            segments.push((*hub, tips[0]));
            segments.push((*hub, tips[1]));
        }
        let layers = [vehicle::FLESH];
        let filter = QueryFilter::new().object_layers(&layers);
        let mut met: Vec<(BodyId, Vec3, Vec3, f32, f32)> = Vec::new();
        for &(a, b) in &segments {
            let d = b - a;
            if let Ok(Some(hit)) = self
                .world
                .cast_ray(&oxijolt::RayCast::new(v3(a), d.into()), &filter)
            {
                if !recent.contains(&hit.body) && !met.iter().any(|m| m.0 == hit.body) {
                    let at = a + d * hit.fraction;
                    let other = self
                        .world
                        .body(hit.body)
                        .map(|b| Vec3::from(b.linear_velocity()))
                        .unwrap_or_default();
                    let vel = rv + rw.cross(at - now.0) - other;
                    met.push((
                        hit.body,
                        at,
                        vel.normalize_or_zero(),
                        vel.length(),
                        hit.fraction * reach,
                    ));
                }
            }
        }
        // the players, as drawn (not the one at its wheel)
        let mut hurt = Vec::new();
        for j in 0..self.players.len() {
            if !self.struck_able(j)
                || matches!(self.players[j].mode, Mode::Drive { veh } if veh == car)
                || matches!(self.players[j].mode, Mode::Ride { car: seats::Car::Jolt(c) } if c == car)
            {
                continue;
            }
            let pieces = self.body_of(j, None);
            let mut best: Option<(f32, Vec3, wounds::Zone, Vec3, f32)> = None;
            for &(a, b) in &segments {
                if let Some((s, at, zone)) = wounds::segment_worst(&pieces, a, b) {
                    let vel = rv + rw.cross(at - now.0);
                    if best.is_none_or(|q| s < q.0) {
                        best = Some((s, at, zone, vel.normalize_or_zero(), vel.length()));
                    }
                }
            }
            if let Some((_, at, zone, along, speed)) = best {
                hurt.push((j, at, zone, along, speed));
            }
        }
        let mut fresh = Vec::new();
        for (flesh, at, along, speed, r) in met {
            let pieces = self.pieces.len();
            let z = self
                .zombies
                .iter()
                .position(|z| z.body.parts.contains(&flesh));
            let given = self.blade_through(
                car,
                flesh,
                at,
                along,
                speed,
                inertia / (r * r).max(1e-3),
                by,
            );
            if given > 0.0 {
                self.saws[i].strikes += 1;
                // (what it gave, the blade gives up: its spin, and the car its push)
                if let Ok(mut b) = self.world.body_mut(body) {
                    let _ = b.add_impulse_at_point((-along * given).into(), v3(at));
                }
            }
            fresh.push(flesh);
            fresh.extend(
                self.pieces[pieces.min(self.pieces.len())..]
                    .iter()
                    .flat_map(|p| p.parts.iter().copied()),
            );
            if let Some(z) = z.filter(|&z| z < self.zombies.len()) {
                fresh.extend(self.zombies[z].body.parts.iter().copied());
            }
        }
        self.saws[i]
            .recent
            .extend(fresh.into_iter().map(|b| (b, SAW_AGAIN)));
        for (j, at, zone, along, speed) in hurt {
            if speed < GIB_THROWN_SPEED || !self.struck_able(j) {
                continue;
            }
            let who = self.players[j].id;
            println!(
                "play: a roof saw through player {who}'s {} at {speed:.0} m/s",
                zone.word()
            );
            self.event(
                "blade_hit",
                at,
                json!({"by": by, "who": who, "head": zone == wounds::Zone::Head, "zone": zone.word(), "rotor": true}),
            );
            self.wound(j, zone, at, along * 0.5, by, Cause::Car, wounds::Hit::Blade);
        }
    }

    /// What vehicle `slot`'s kits are, for the pages: each one's id and keys.
    pub(crate) fn kits_json(&self, slot: usize) -> Value {
        let v = &self.vehs[slot];
        let list: Vec<Value> = v
            .kits
            .iter()
            .filter_map(|f| {
                let (_, k) = self.kit_lib.iter().find(|(i, _)| *i == f.id)?;
                Some(json!({"id": f.id, "name": k.name, "keys": k.keys,
                            "gun": k.gun.is_some(), "turret": k.gun.as_ref().is_some_and(|g| g.turret.is_some())}))
            })
            .collect();
        Value::Array(list)
    }
}

/// E's glow and look for the kits (`usable.rs`): the stations' terminals and the tow balls.
impl Game {
    /// Station `s`'s terminal's box, for E's look: its middle, its half sizes.
    pub(crate) fn station_box(&self, s: usize) -> (Vec3, Vec3) {
        let st = &self.stations[s];
        let (bottom, top) = (st.screen.y - 1.07, st.screen.y + 0.5);
        (
            st.screen.with_y((bottom + top) / 2.0),
            Vec3::new(0.36, (top - bottom) / 2.0, 0.36),
        )
    }
}

impl Game {
    /// For pictures, `PLAY_KIT_DEMO=kit[+kit...]@model[,secs[,again]]`: at `secs` s in (5 by
    /// default), and every `again` s after if given, a `model` is made where `PLAY_KIT_AT` says (`shop`,
    /// the auto shop's station's pad facing into the shop, the default; `bay`, the factory's build
    /// bay's pad facing north; `track`, the race track's
    /// first grid box facing up the straight; or `x,z,heading`) and the kits fitted, as the terminal
    /// fits them, the last round's car, trailer and wreck taken away first. Seconds after that:
    /// - `PLAY_KIT_DRIVE=f,s@from-to[;...]`: its driver's pedal (W 1, S -1; `k25` holds 25 km/h) and
    ///   wheel over those seconds, its engine running, in first;
    /// - `PLAY_KIT_KEYS=bits@from-to[;...]`: kit keys held (T 1, G 2, V 4, Y 8);
    /// - `PLAY_KIT_HYD=bits@from-to[;...]`: the hydraulics' switches held (L 1, F 2, B 4, Z 8, X 16);
    /// - `PLAY_KIT_PLOW=up@secs[;...]` or `down@secs`: the plow raised or lowered;
    /// - `PLAY_KIT_CRATES=n,ahead`: a row of `n` crates across its way `ahead` m in front of it;
    /// - `PLAY_KIT_ZOMBIES=n,ahead,gap,side`: `n` zombies standing in its way from `ahead` m on, `gap`
    ///   m apart, `side` m off its middle to the left and right in turn;
    /// - `PLAY_KIT_FIRE=yaw,pitch@from-to[;...]` or `auto@from-to`: its mounted guns fired at that aim
    ///   (rad, against its nose) or at the nearest zombie standing (D-163);
    /// - `PLAY_KIT_GUNNER=secs`: the first player into its turret's seat;
    /// - `PLAY_KIT_MENU=secs`: the menu of the station it stands on sent to every page;
    /// - `PLAY_KIT_WRECK=behind`: a sedan parked `behind` m behind it, the winch's hook on its bonnet
    ///   and holding it.
    pub(crate) fn kit_demo(&mut self) {
        let Ok(spec) = std::env::var("PLAY_KIT_DEMO") else {
            return;
        };
        let mut parts = spec.split(',');
        let what = parts.next().unwrap_or_default().to_string();
        let secs = parts
            .next()
            .and_then(|s| s.trim().parse::<f32>().ok())
            .unwrap_or(5.0);
        let again = parts
            .next()
            .and_then(|s| s.trim().parse::<f32>().ok())
            .unwrap_or(0.0);
        let Some((kits, model)) = what.split_once('@') else {
            return;
        };
        let start = (secs / DT).round() as u64;
        let every = (again / DT).round() as u64;
        let round_start = match every {
            0 => (self.tick >= start).then_some(start),
            e => (self.tick >= start).then(|| start + (self.tick - start) / e * e),
        };
        let Some(t0) = round_start else {
            return;
        };
        let t = (self.tick - t0) as f32 * DT;
        let env = |k: &str| std::env::var(k).ok();
        if self.tick == t0 {
            // (the last round's car, its trailer and its wreck away)
            if let Some(old) = self.kit_demo_slot.take() {
                let trailer = self.trailer_of.remove(&old);
                for s in [Some(old), trailer, self.kit_demo_wreck.take()]
                    .into_iter()
                    .flatten()
                {
                    if pose(&self.world, self.vehs[s].built.chassis).is_some() {
                        self.despawn_vehicle(s);
                    }
                }
            }
            let (at, heading) = match env("PLAY_KIT_AT").as_deref() {
                Some("bay") => match self.stations.iter().find(|s| s.name.contains("factory")) {
                    Some(st) => (
                        Vec3::new(
                            (st.pad[0] + st.pad[2]) / 2.0,
                            0.0,
                            (st.pad[1] + st.pad[3]) / 2.0,
                        ),
                        0.0,
                    ),
                    None => return,
                },
                Some("track") => match self
                    .city
                    .track
                    .as_ref()
                    .and_then(|tr| tr.grid.first().copied())
                {
                    Some((p, f)) => (p, f.x.atan2(f.z).to_degrees()),
                    None => return,
                },
                Some(xs) if xs.contains(',') => {
                    let n: Vec<f32> = xs
                        .split(',')
                        .filter_map(|v| v.trim().parse().ok())
                        .collect();
                    if n.len() < 3 {
                        return;
                    }
                    (Vec3::new(n[0], 0.0, n[1]), n[2])
                }
                _ => {
                    let Some(st) = self.stations.first() else {
                        return;
                    };
                    (
                        Vec3::new(
                            (st.pad[0] + st.pad[2]) / 2.0,
                            0.0,
                            (st.pad[1] + st.pad[3]) / 2.0,
                        ),
                        -90.0,
                    )
                }
            };
            let model: &'static str = Box::leak(model.to_string().into_boxed_str());
            let slot = match self.demo_car(model, at, heading) {
                Ok(s) => s,
                Err(e) => return eprintln!("play: PLAY_KIT_DEMO: {e}"),
            };
            let ids: Vec<String> = kits
                .split('+')
                .filter(|k| !k.is_empty())
                .map(str::to_string)
                .collect();
            if let Err(e) = self.refit(slot, None, Some(ids.clone())) {
                eprintln!("play: PLAY_KIT_DEMO: {e}");
            }
            if ids.iter().any(|i| i == "hitch") {
                let _ = self.trailer_for(slot);
            }
            self.kit_demo_slot = Some(slot);
            println!("play: PLAY_KIT_DEMO: a {model} with {kits} (slot {slot})");
            let turn = Quat::from_rotation_y(heading.to_radians());
            let (fwd, left) = (turn * Vec3::Z, turn * Vec3::X);
            if let Some(c) = env("PLAY_KIT_CRATES") {
                let n: Vec<f32> = c.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                if n.len() == 2 {
                    let k = n[0] as i32;
                    for i in 0..k {
                        let off = (i as f32 - (k - 1) as f32 / 2.0) * 0.8;
                        let p = at + fwd * n[1] + left * off;
                        let p = p.with_y(self.floor_at(p.x, p.z, 3.0) + 0.4);
                        let _ = self.spawn_loose("crate", p, turn, &[], true);
                    }
                }
            }
            if let Some(c) = env("PLAY_KIT_ZOMBIES") {
                let n: Vec<f32> = c.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                if n.len() == 4 {
                    for i in 0..n[0] as usize {
                        let side = if i % 2 == 0 { n[3] } else { -n[3] };
                        let p = at + fwd * (n[1] + n[2] * i as f32) + left * side;
                        let p = p.with_y(self.floor_at(p.x, p.z, 3.0));
                        let _ =
                            self.spawn_zombie_of(0, p, heading.to_radians() + std::f32::consts::PI);
                    }
                }
            }
            if let Some(behind) = env("PLAY_KIT_WRECK").and_then(|b| b.parse::<f32>().ok())
                && let Ok(w) = self.demo_car("sedan", at - fwd * behind, heading)
            {
                self.kit_demo_wreck = Some(w);
                if let (Some(i), Some((wp, wr))) = (
                    self.winches.iter().position(|x| x.car == slot),
                    pose(&self.world, self.vehs[w].built.chassis),
                ) {
                    let on = wp + wr * Vec3::new(0.0, 0.62, 1.2);
                    let hook = self.winches[i].hook;
                    let len = (behind - 1.0).clamp(1.0, WINCH_LONGEST);
                    self.winches[i].rope.set_length(&mut self.world, len);
                    if let Ok(mut b) = self.world.body_mut(hook) {
                        let _ = b.set_position(v3(on), oxijolt::Activation::Activate);
                    }
                    self.kit_demo_grab = true;
                }
            }
            return;
        }
        let Some(slot) = self.kit_demo_slot else {
            return;
        };
        // (`PLAY_KIT_MENU=secs`: the menu of the station it stands on sent to everyone then, as E at its
        // terminal sends it to whoever pressed it)
        if let Some(m) = env("PLAY_KIT_MENU").and_then(|m| m.parse::<f32>().ok())
            && (t - m).abs() < DT * 0.5
            && let Some(st) = (0..self.stations.len()).find(|&s| self.on_station(s) == Some(slot))
        {
            let msg = self.kits_menu(st).to_string();
            for p in &self.players {
                let _ = p.tx.send(Out::Text(msg.clone()));
            }
        }
        // (the hook takes hold a tick after it was set on the wreck)
        if std::mem::take(&mut self.kit_demo_grab)
            && let Some(i) = self.winches.iter().position(|x| x.car == slot)
        {
            self.winch_grab(i);
        }
        let spans = |k: &str| -> Vec<(String, f32, f32)> {
            env(k).map_or(Vec::new(), |v| {
                v.split(';')
                    .filter_map(|part| {
                        let (val, span) = part.split_once('@')?;
                        let (a, z) = span.split_once('-').unwrap_or((span, span));
                        Some((val.to_string(), a.parse().ok()?, z.parse().ok()?))
                    })
                    .collect()
            })
        };
        let now = |a: f32, z: f32| t >= a && t < z.max(a + DT * 0.5);
        let mut bits = 0u8;
        for (b, a, z) in spans("PLAY_KIT_KEYS") {
            if now(a, z) {
                bits |= b.parse::<u8>().unwrap_or(0);
            }
        }
        if bits != 0 {
            self.kit_forced.insert(slot, bits);
        } else {
            self.kit_forced.remove(&slot);
        }
        let mut hyd = None;
        for (b, a, z) in spans("PLAY_KIT_HYD") {
            if now(a, z) {
                hyd = Some(hyd.unwrap_or(0) | b.parse::<u8>().unwrap_or(0));
            }
        }
        if env("PLAY_KIT_HYD").is_some() {
            self.vehs[slot].hyd.forced = Some(hyd.unwrap_or(0));
        }
        for (w, a, _) in spans("PLAY_KIT_PLOW") {
            if (t - a).abs() < DT * 0.5 {
                self.plow_lift(slot, w == "up");
            }
        }
        // (a mounted gun fired at an aim, or at the nearest zombie standing within its reach: `auto`,
        // D-163; for pictures, the aim a gunner would take)
        let mut fire: Option<String> = None;
        for (aim, a, z) in spans("PLAY_KIT_FIRE") {
            if now(a, z) {
                fire = Some(aim);
            }
        }
        if env("PLAY_KIT_FIRE").is_some() {
            let guns: Vec<usize> = (0..self.mounteds.len())
                .filter(|&i| self.mounteds[i].car == slot)
                .collect();
            for i in guns {
                let aim = match fire.as_deref() {
                    Some("auto") => self.aim_at_nearest(i),
                    Some(a) => {
                        let n: Vec<f32> = a.split(',').filter_map(|v| v.parse().ok()).collect();
                        (n.len() == 2).then(|| [n[0], n[1]])
                    }
                    None => None,
                };
                let last = self.mounteds[i].forced.map_or([0.0, 0.0], |f| f.1);
                self.mounteds[i].forced =
                    Some((fire.is_some() && aim.is_some(), aim.unwrap_or(last)));
            }
        }
        // (the first player into the turret's seat, D-163)
        if let Some(at) = env("PLAY_KIT_GUNNER").and_then(|v| v.parse::<f32>().ok())
            && (t - at).abs() < DT * 0.5
            && !self.players.is_empty()
            && let Some(seat) = self
                .mounteds
                .iter()
                .find(|m| m.car == slot)
                .and_then(|m| m.spec.turret.clone())
            && let Some(n) = self.turret_seat(slot, &seat)
        {
            let _ = self.ride_shotgun_in(0, seats::Car::Jolt(slot), n);
        }
        for (fs, a, z) in spans("PLAY_KIT_DRIVE") {
            if !now(a, z) {
                continue;
            }
            let (f, s) = fs.split_once(',').unwrap_or((&fs, "0"));
            // (`k25` holds 25 km/h by the pedal, as a driver does)
            let f = match f.strip_prefix('k').and_then(|k| k.parse::<f32>().ok()) {
                Some(kmh) => {
                    let v = self
                        .world
                        .body(self.vehs[slot].built.chassis)
                        .map_or(0.0, |b| {
                            Vec3::from(b.linear_velocity()).with_y(0.0).length()
                        });
                    ((kmh - v * 3.6) * 0.15).clamp(-0.3, 1.0)
                }
                None => f.parse().unwrap_or(0.0),
            };
            let input = Input {
                f,
                s: s.parse().unwrap_or(0.0),
                ..Input::default()
            };
            let v = &mut self.vehs[slot];
            if v.ign.parked {
                v.ign.parked = false;
                v.ign.run = ignition::Run::On;
                v.gear = 1;
                v.want = 1;
            }
            let (mut shifted, mut grind) = (None, false);
            self.drive_with(None, slot, input, &mut shifted, &mut grind);
        }
    }

    /// A vehicle of `model` made at `at` facing `heading` degrees, in a new slot, parked.
    pub(crate) fn demo_car(
        &mut self,
        model: &'static str,
        at: Vec3,
        heading: f32,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let mut file =
            vehicle::load(&self.root.join(vehicle::model_path(model))).map_err(|e| e.join("; "))?;
        tune(&mut file);
        let floor = self.floor_at(at.x, at.z, at.y + 3.0);
        let group = self.vehs.len() as u32 + 1;
        self.spawn_vehicle(
            model,
            file,
            group,
            Vec3::new(at.x, floor, at.z),
            heading,
            false,
            None,
        )
    }
}

/// The fitted kits a vehicle has (`Veh::kits`) that carry point `name`.
pub(crate) fn point_of(kits: &[Fitted], name: &str) -> Option<Vec3> {
    kits.iter().find_map(|f| f.points.get(name).copied())
}
