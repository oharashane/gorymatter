//! Mounted guns (D-163; the owner: "i think some fun contraptions would be guns you can mount on the
//! hood or roof of your car, automatic chain gun style (driver controlled), also maybe a turret you
//! can mount on top that a passenger can get in and control and shoot"). Two bolt-on kits
//! (`kits/chaingun.toml`, `kits/turret.toml`, D-158's station) whose file carries a `[gun]`
//! (`gmat::kit::GunSpec`): a barrel panel on a powered hinge that elevates it, on a panel on a
//! powered hinge that turns it.
//!
//! - **Who works it**: the chain gun its driver, the turret the passenger in its seat (`turret`, a
//!   passenger seat panel, which E takes looking at the roof whether or not anyone drives).
//! - **Aiming is the motors'**: each tick the hinges are asked for the angles of where its worker
//!   looks (the driver's look against the nose, which the mouse moves in the M mode, else ahead; the
//!   gunner's view), within their stops, and get there at their motors' speed and torque. A round
//!   goes from the muzzle along the barrel as it stands, not along the look.
//! - **Firing**: the left button held (`Input::fire`, the one key, `FIRE`) spins it up over its
//!   `spin_up`, then it fires at its `rpm`, each round the pistol's through `guns.rs`'s round path
//!   and hits (D-84's: a head off, limbs off, a window broken, a player struck by the PvP rules of
//!   D-77, no reward), the gun pushed back by each. No ammunition: each round heats it, a second
//!   cools it (a fifth as much while it fires), and at 1 it stops until it has cooled to `resume` (no money, no crafting).
//! - **Heard and seen**: a `burst` event a round (a tracer, the muzzle's flash, a casing, the
//!   report; the zombies hear it as a shot), `overheat` when it stops and `cooled` when it can fire
//!   again.

use super::*;
use gmat::kit::GunSpec;

/// The key that fires a mounted gun, as the page sends it: the left button held (`Input::fire`).
/// Kept here, the one place, for the in-car key scheme to remap.
pub(crate) const FIRE: &str = "left click";
/// A gun cools at this share of its `cool` while its trigger is held.
pub(crate) const COOL_FIRING: f32 = 0.2;

/// A mounted gun on a car: its kit, its numbers, the muzzle in its barrel panel's frame, how far
/// spun up (0 to 1), its heat (0 to 1) and whether it is cooling from an overheat, the rounds due
/// this tick's fraction, and what it has done (for the measures).
pub(crate) struct Mounted {
    pub(crate) car: usize,
    pub(crate) kit: String,
    pub(crate) spec: GunSpec,
    local: Vec3,
    pub(crate) spin: f32,
    pub(crate) heat: f32,
    pub(crate) hot: bool,
    due: f32,
    pub(crate) rounds: u32,
    pub(crate) struck: u32,
    /// For pictures and measures: fired and aimed (yaw, pitch against the car, rad) in place of a
    /// worker's.
    pub(crate) forced: Option<(bool, [f32; 2])>,
}

impl Game {
    /// Car `slot`'s gun from kit `kit` (its numbers `spec`, its muzzle `muzzle` in the chassis's frame
    /// as built), made ready.
    pub(crate) fn make_mounted(&mut self, slot: usize, kit: &str, spec: GunSpec, muzzle: Vec3) {
        let v = &self.vehs[slot];
        let (Some(barrel), Some((cp, cr))) = (
            v.built.panels.iter().find(|p| p.id == spec.pitch),
            pose(&self.world, v.built.chassis),
        ) else {
            return;
        };
        let Some((bp, br)) = pose(&self.world, barrel.body) else {
            return;
        };
        let local = br.inverse() * (cp + cr * muzzle - bp);
        self.mounteds.push(Mounted {
            car: slot,
            kit: kit.to_string(),
            spec,
            local,
            spin: 0.0,
            heat: 0.0,
            hot: false,
            due: 0.0,
            rounds: 0,
            struck: 0,
            forced: None,
        });
    }

    /// The player who works gun `i`: its car's driver, or the passenger in its turret's seat.
    pub(crate) fn gunner(&self, i: usize) -> Option<usize> {
        let m = &self.mounteds[i];
        match &m.spec.turret {
            None => {
                let id = self.vehs[m.car].driver?;
                self.players.iter().position(|p| p.id == id)
            }
            Some(seat) => {
                let n = self.turret_seat(m.car, seat)?;
                let r = self
                    .riders
                    .iter()
                    .find(|r| r.car == seats::Car::Jolt(m.car) && r.n == n)?;
                self.players.iter().position(|p| p.id == r.id)
            }
        }
    }

    /// Which of car `slot`'s passenger seats is its turret's seat `id`.
    pub(crate) fn turret_seat(&self, slot: usize, id: &str) -> Option<usize> {
        Self::passenger_panels(&self.vehs.get(slot)?.file)
            .iter()
            .position(|p| p.id == id)
    }

    /// Whether passenger seat `n` of car `slot` is a turret's (D-163): E takes it whether or not
    /// anyone drives.
    pub(crate) fn is_turret_seat(&self, slot: usize, n: usize) -> bool {
        let Some(v) = self.vehs.get(slot) else {
            return false;
        };
        let Some(p) = Self::passenger_panels(&v.file).get(n).map(|p| p.id.clone()) else {
            return false;
        };
        self.mounteds
            .iter()
            .any(|m| m.car == slot && m.spec.turret.as_deref() == Some(p.as_str()))
    }

    /// Whether player `k` rides in a turret's seat (their hands' tools are not theirs there: the
    /// left button fires the turret).
    pub(crate) fn in_turret(&self, k: usize) -> bool {
        (0..self.mounteds.len())
            .any(|i| self.mounteds[i].spec.turret.is_some() && self.gunner(i) == Some(k))
    }

    /// Before the world's step: each gun aimed where its worker looks and fired while they hold the
    /// left button (or as a picture forces it).
    pub(crate) fn mounted_tick(&mut self) {
        // (a page told when its player sits into a turret's seat or leaves it: its left button is
        // the turret's then)
        let now: Vec<u32> = (0..self.players.len())
            .filter(|&k| self.in_turret(k))
            .map(|k| self.players[k].id)
            .collect();
        if now != self.gunners {
            for p in &self.players {
                let (was, is) = (self.gunners.contains(&p.id), now.contains(&p.id));
                if was != is {
                    let _ =
                        p.tx.send(Out::Text(json!({"t": "turret", "on": is}).to_string()));
                }
            }
            self.gunners = now;
        }
        for i in 0..self.mounteds.len() {
            let car = self.mounteds[i].car;
            let Some((_, cr)) = pose(&self.world, self.vehs[car].built.chassis) else {
                continue;
            };
            let k = self.gunner(i);
            // (what it is asked: fired, and the aim against the car's nose, yaw left and pitch up)
            let asked = match (self.mounteds[i].forced, k) {
                (Some(f), _) => Some(f),
                (None, Some(k)) => {
                    let input = self.players[k].input;
                    let aim = if self.mounteds[i].spec.turret.is_some() {
                        let look = wand::view(input.yaw, input.pitch) * Vec3::NEG_Z;
                        let d = cr.inverse() * look;
                        [d.x.atan2(d.z), d.y.clamp(-1.0, 1.0).asin()]
                    } else {
                        input.look
                    };
                    Some((input.fire, aim))
                }
                (None, None) => None,
            };
            let (fire, aim) = asked.unwrap_or((false, [0.0, 0.0]));
            self.aim_mounted(i, aim);
            // spun up while held, down when let go (half as fast); heat off by the second
            let dt_up = DT / self.mounteds[i].spec.spin_up.max(DT);
            let m = &mut self.mounteds[i];
            m.spin = if fire {
                (m.spin + dt_up).min(1.0)
            } else {
                (m.spin - dt_up * 0.5).max(0.0)
            };
            // (cooled a fifth as fast while it fires: the air over hot barrels, not their rest)
            let cool = if fire { COOL_FIRING } else { 1.0 };
            m.heat = (m.heat - m.spec.cool * cool * DT).max(0.0);
            if m.hot && m.heat <= m.spec.resume {
                m.hot = false;
                let at = self.body_at(self.vehs[car].built.chassis);
                self.event("cooled", at, json!({"veh": car}));
            }
            let m = &mut self.mounteds[i];
            if !(fire && m.spin >= 1.0 && !m.hot) {
                m.due = 0.0;
                continue;
            }
            m.due += m.spec.rpm / 60.0 * DT;
            while self.mounteds[i].due >= 1.0 && !self.mounteds[i].hot {
                self.mounteds[i].due -= 1.0;
                self.fire_mounted(i, k);
            }
            if fire || self.mounteds[i].spin > 0.0 {
                self.wake_vehicle(car);
            }
        }
    }

    /// Gun `i`'s hinges asked for `aim` (yaw left, pitch up, rad, against its car's nose), within
    /// their stops; a turret's turning hinge, a whole turn round, takes the short way.
    fn aim_mounted(&mut self, i: usize, aim: [f32; 2]) {
        let (car, yaw, pitch) = {
            let m = &self.mounteds[i];
            (m.car, m.spec.yaw.clone(), m.spec.pitch.clone())
        };
        for (id, want) in [(yaw, aim[0]), (pitch, aim[1])] {
            let limits = self.vehs[car]
                .file
                .panels
                .iter()
                .find(|p| p.id == id)
                .and_then(|p| p.hinge.as_ref())
                .map_or([0.0, 0.0], |h| h.limits);
            let whole = limits[1] - limits[0] >= 360.0;
            let Some(h) = self.vehs[car].built.powered(&id) else {
                continue;
            };
            let target = if whole {
                let now = h.angle(&self.world).unwrap_or(0.0);
                let mut d = want - now;
                while d > std::f32::consts::PI {
                    d -= std::f32::consts::TAU;
                }
                while d < -std::f32::consts::PI {
                    d += std::f32::consts::TAU;
                }
                now + d
            } else {
                want.clamp(limits[0].to_radians(), limits[1].to_radians())
            };
            if h.target().is_none_or(|t| (t - target).abs() > 1e-3) {
                h.aim(target);
            }
        }
    }

    /// One round from gun `i`, worked by player `k` (or nobody), from its muzzle along its barrel.
    fn fire_mounted(&mut self, i: usize, k: Option<usize>) {
        let (car, pitch, local, reach, spread, heat) = {
            let m = &self.mounteds[i];
            (
                m.car,
                m.spec.pitch.clone(),
                m.local,
                m.spec.reach,
                m.spec.spread,
                m.spec.heat,
            )
        };
        let (a, b) = (self.draw(), self.draw());
        let v = &self.vehs[car];
        let Some(barrel) = v
            .built
            .panels
            .iter()
            .find(|p| p.id == pitch && p.weld.is_some())
        else {
            return;
        };
        let body = barrel.body;
        let Some((bp, br)) = pose(&self.world, body) else {
            return;
        };
        let muzzle = bp + br * local;
        let (right, up) = (br * Vec3::X, br * Vec3::Y);
        let dir = (br * Vec3::Z + right * (a * spread) + up * (b * spread)).normalize();
        // (nothing of the car it is fired from, nor whoever sits in it)
        let mut skip = vec![v.built.chassis];
        skip.extend(
            v.built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .map(|p| p.body),
        );
        skip.extend(v.seat.as_ref().map(|s| s.body));
        skip.extend(
            self.riders
                .iter()
                .filter(|r| r.car == seats::Car::Jolt(car))
                .filter_map(|r| r.seat.as_ref().map(|s| s.body)),
        );
        let by = k.map(|k| self.players[k].id);
        let push = guns::PISTOL.push;
        // rounds that fly (D-198): the pistol's round from the muzzle at its speed, flown from this
        // same tick (`flight::rounds_tick`); the barrel pushed back by it and its gases
        if self.flying() {
            let speed = guns::PISTOL.speed;
            let (s, vels) = self.launch(
                k,
                muzzle,
                &[dir],
                guns::Kind::Pistol,
                skip,
                Some((i, reach, speed)),
            );
            if let Some(id) = by {
                self.tally(Some(id), "shots", 1.0);
            }
            self.knock(body, muzzle, -dir * push * crate::flight::GAS);
            let r = |p: Vec3| [p.x, p.y, p.z];
            let v = vels[0];
            let mut news =
                json!({"veh": car, "by": by, "s": s, "o": r(muzzle), "v": r(v), "dir": r(dir)});
            // (with air drag, D-198's addition: its constant, for the pages' tracers)
            if self.dragging() {
                news["drag"] = json!(crate::flight::ballistics(guns::Kind::Pistol).k());
            }
            self.mounted_fired(i, car, muzzle, br, news);
            return;
        }
        let to = match self.round_path_by(k, skip, muzzle, dir * reach) {
            wounds::End::Player(j, f, at, zone) => {
                self.rounds_on_players(&[(j, at, dir, zone)], by.unwrap_or(u32::MAX), push);
                self.mounteds[i].struck += 1;
                muzzle + dir * reach * f
            }
            wounds::End::Robot(r, f, at, head) => {
                self.rounds_on_robots(&[(r, at, dir, head)], by.unwrap_or(u32::MAX));
                self.mounteds[i].struck += 1;
                muzzle + dir * reach * f
            }
            wounds::End::Thing(hit, f, _) => {
                let at = muzzle + dir * reach * f;
                if self.alive_or_target(hit) {
                    self.mounteds[i].struck += 1;
                }
                self.round_hits(
                    &[(hit, at, dir)],
                    by.unwrap_or(u32::MAX),
                    guns::Kind::Pistol,
                );
                at
            }
            // (a tyre: it goes flat, D-165)
            wounds::End::Tyre(slot, w, f, at) => {
                self.puncture(slot, w, "round", at, by);
                let chassis = self.vehs[slot].built.chassis;
                self.knock(chassis, at, dir * push);
                muzzle + dir * reach * f
            }
            wounds::End::Nothing => muzzle + dir * reach,
        };
        self.rounds_past_spiders(muzzle, &[to]);
        if let Some(id) = by {
            self.tally(Some(id), "shots", 1.0);
        }
        // (the round's push, the gun gives back to its barrel)
        self.knock(body, muzzle, -dir * push);
        let r = |p: Vec3| [p.x, p.y, p.z];
        self.mounted_fired(
            i,
            car,
            muzzle,
            br,
            json!({"veh": car, "by": by, "to": r(to), "dir": r(dir)}),
        );
        let _ = heat;
    }

    /// Gun `i` (on car `car`, its barrel turned `br`) fired a round from `muzzle`: heated, counted,
    /// its `burst` (`news`, with the side its case goes and its heat) sent, overheated at 1.
    fn mounted_fired(&mut self, i: usize, car: usize, muzzle: Vec3, br: Quat, mut news: Value) {
        let heat = self.mounteds[i].spec.heat;
        let m = &mut self.mounteds[i];
        m.rounds += 1;
        m.heat = (m.heat + heat).min(1.0);
        let hot = m.heat >= 1.0;
        let h = (m.heat * 100.0).round() / 100.0;
        let side = br * Vec3::NEG_X;
        news["side"] = json!([side.x, side.y, side.z]);
        news["heat"] = json!(h);
        self.event("burst", muzzle, news);
        if hot {
            self.mounteds[i].hot = true;
            println!(
                "play: a mounted gun overheated after {} rounds",
                self.mounteds[i].rounds
            );
            self.event("overheat", muzzle, json!({"veh": car}));
        }
    }

    /// For pictures: the aim (yaw, pitch against its car, rad) at the chest of the nearest zombie
    /// standing within gun `i`'s reach and its yaw stops, if any.
    pub(crate) fn aim_at_nearest(&self, i: usize) -> Option<[f32; 2]> {
        let m = &self.mounteds[i];
        let v = &self.vehs[m.car];
        let b = v.built.panels.iter().find(|p| p.id == m.spec.pitch)?;
        let (bp, _) = pose(&self.world, b.body)?;
        let (_, cr) = pose(&self.world, v.built.chassis)?;
        let lim = v
            .file
            .panels
            .iter()
            .find(|p| p.id == m.spec.yaw)
            .and_then(|p| p.hinge.as_ref())
            .map_or([-180.0, 180.0], |h| h.limits);
        (0..self.zombies.len())
            .filter(|&z| self.zombie_alive(z))
            .filter_map(|z| {
                let (pp, _) = pose(&self.world, self.zombies[z].body.parts[h::PELVIS])?;
                let d = cr.inverse() * (pp + Vec3::Y * 0.35 - bp);
                let yaw = d.x.atan2(d.z);
                let ok = d.length() < m.spec.reach.min(60.0)
                    && yaw.to_degrees() >= lim[0]
                    && yaw.to_degrees() <= lim[1];
                ok.then(|| (d.length(), [yaw, (d.y / d.with_y(0.0).length()).atan()]))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, a)| a)
    }
}
