//! The guns: the pistol (D-22, D-35; its aim, D-65), the rifle and the shotgun (D-66).
//!
//! The owner, 2026-11-03: "a new rifle gun (still semi automatic, more kick back, better
//! scope). and a shotgun (manual reload each shot, most kick back)"; then "the rifle should
//! shoot more powerful bullets and have more per round, but be heavier, walk more slowly, no
//! running at all", and "shotgun should insta gib a zombie close up".
//!
//! Each is a `Spec`: its rounds, its timing, what a round carries and how far, how you walk
//! with it. You carry one gun at most (D-174, the owner: "i'm starting to think you should only
//! carry one gun at a time then, either pistol on the waist or rifle or shotgun on the back / so
//! you should always be able to see what someone holds"; "for now just e to swap one gun for
//! another"): E on a gun lying there takes it into your hand and lets the one you carried fall
//! where you stand, each keeping its own rounds. It is slot 1's (D-22), and 1 again goes between
//! it and the bare hands (D-172). Not in hand it is worn, drawn on your body for everyone: the
//! pistol in a holster on the right hip, the rifle or the shotgun across the back (`wears`). The
//! shotgun is pumped by hand and the rifle's bolt worked by hand (D-70: "i think
//! rifle might need manual bolt action reload after each fire as well"): R works the gun (a pump
//! or the bolt when its chamber is empty or holds a spent case, else a shell at a time into
//! the shotgun's tube until it is full or you press R or fire, or the rifle's magazine filled).
//!
//! Seven rounds in every gun (D-91, the owner: "maybe lower amounts too so its easier to track
//! in ones head. maybe 7 for every gun?"): a full gun fires seven before it is dry, the round in
//! the rifle's or the shotgun's chamber counted with those in its magazine or tube. The page
//! draws them on the gun itself (no HUD, D-19).
//!
//! What a round does to a zombie (D-84): any round or pellet to its head takes the head off and
//! kills it; nothing else kills it. A limb comes off once the rounds it has taken add up to
//! what it takes (D-88, `gore::wears_off`: an upper arm or a thigh two pistol rounds or a rifle
//! round, a forearm, a shin or a foot one pistol round), and a shot of `GIB_MOMENTUM` or more
//! (the shotgun close up; the thrown crate's momentum that gibs one, D-29) tears off every limb
//! it strikes; the rest is knocked back. A dead player's body loses limbs and its head by the
//! same rules (D-88). To a player, where it
//! strikes (`wounds.rs`): the head or the chest kills, an arm or a leg injures. Whatever is struck is pushed by each round where it struck, and the shooter is pushed back
//! by all of it (`PLAYER_MASS`): what the rounds carry away, the gun gives you; the shotgun far
//! more, on foot (`SHOTGUN_SHOVE`, D-106's addition).
//!
//! Test hooks, for a server started by hand to measure the guns from the page:
//! `PLAY_START=x,z` starts each player who joins there (else at the start), and
//! `PLAY_GUNS=rifle` gives them that gun in hand (one gun a player, D-174: of a list, the first).

use super::*;

/// Which gun.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Pistol,
    Rifle,
    Shotgun,
}

/// What a gun is.
pub(crate) struct Spec {
    pub(crate) name: &'static str,
    /// The snapshot's code for it in hand (the page draws by it).
    pub(crate) tool: u8,
    /// Rounds the gun holds full (D-91: seven; the round in a chamber worked by hand counted,
    /// so the rifle's magazine and the shotgun's tube take one fewer while one is chambered),
    /// and the spares a found one comes with; a reload needs no spares when `endless` (the
    /// pistol, D-24: "rounds without end for now").
    pub(crate) mag: u32,
    pub(crate) spare: u32,
    pub(crate) endless: bool,
    /// Least ticks between rounds; a reload (the shotgun's: one shell into the tube); working
    /// the action by hand after each shot, a pump or the bolt (0: it works itself).
    pub(crate) fire: u64,
    pub(crate) reload: u64,
    pub(crate) cycle: u64,
    /// How far a round reaches (m), the momentum it carries (N·s; a pellet's), the pellets a
    /// shot, the half angle of their cone (rad), the spread from the hip (rad either way).
    pub(crate) reach: f32,
    pub(crate) push: f32,
    pub(crate) pellets: u32,
    /// The speed a shot gives you, away from where it went (m/s; 0: what its rounds carry away,
    /// over your mass). The shotgun's is far more (D-106's addition, the owner: "shotgun needs
    /// more kick back too, like it actually pushed you backwards when you use it").
    pub(crate) shove: f32,
    pub(crate) cone: f32,
    pub(crate) hip: f32,
    /// What a shot counts toward a barrel's `BARREL_SHOTS` and a car's nose's `ENGINE_SHOTS`.
    pub(crate) counts: u32,
    /// Your pace with it in hand, m/s: walking, with run held, down the sights.
    pub(crate) walk: f32,
    pub(crate) run: f32,
    pub(crate) aim: f32,
    /// Lying about: its box's half sizes (its length along z, its muzzle toward -z) and mass.
    pub(crate) lies: [f32; 3],
    pub(crate) mass: f32,
    /// Rounds that fly (D-198): the muzzle speed (m/s, real ones: the owner's Q204), and the
    /// distance its sights are zeroed at (m): the round, launched a little over the line of the
    /// sights, falls back through it there.
    pub(crate) speed: f32,
    pub(crate) zero: f32,
    /// The view's kick from the recoil (D-198): the bore's height over what the gun turns about
    /// (the grip's web for the pistol, the shoulder's pocket for the long guns, m) and what turns
    /// with it (the gun and the arms holding it about there, kg·m²).
    pub(crate) lever: f32,
    pub(crate) hold: f32,
}

pub(crate) const PISTOL: Spec = Spec {
    name: "pistol",
    tool: 3,
    mag: MAG,
    spare: SPARE,
    endless: true,
    fire: FIRE_TICKS,
    reload: RELOAD_TICKS,
    cycle: 0,
    reach: SHOT_REACH,
    push: SHOT_PUSH,
    pellets: 1,
    shove: 0.0,
    cone: 0.0,
    hip: HIP_SPREAD,
    counts: 1,
    walk: WALK,
    run: RUN,
    aim: AIM_PACE,
    lies: [0.02, 0.07, 0.11],
    mass: 1.0,
    speed: 360.0,
    zero: 25.0,
    lever: 0.035,
    hold: 1.6,
};

/// Heavier rounds that reach further; a heavier gun: no running with it. A bolt action (D-70):
/// up, back (the case out), forward, down, 0.7 s after each shot.
pub(crate) const RIFLE: Spec = Spec {
    name: "rifle",
    tool: 13,
    mag: 7,
    spare: 30,
    endless: false,
    fire: 15,
    reload: 150,
    cycle: 42,
    reach: 500.0,
    push: 160.0,
    pellets: 1,
    shove: 0.0,
    cone: 0.0,
    hip: 0.05,
    counts: 3,
    walk: 3.2,
    run: 3.2,
    aim: 1.3,
    lies: [0.035, 0.09, 0.56],
    mass: 4.5,
    speed: 850.0,
    zero: 100.0,
    lever: 0.02,
    hold: 1.2,
};

/// Twelve pellets a shell in a cone; pumped by hand, a heavy 0.55 s shuck, back and forward;
/// a shell into the tube 0.55 s (D-70: "probably longer reload time too"; they were 0.45 and
/// 0.5 s).
pub(crate) const SHOTGUN: Spec = Spec {
    name: "shotgun",
    tool: 14,
    mag: 7,
    spare: 18,
    endless: false,
    fire: 6,
    reload: 33,
    cycle: 33,
    reach: 80.0,
    push: 20.0,
    pellets: 12,
    shove: SHOTGUN_SHOVE,
    cone: 0.03,
    hip: 0.03,
    counts: 2,
    walk: WALK,
    run: RUN,
    aim: AIM_PACE,
    lies: [0.035, 0.08, 0.52],
    mass: 3.6,
    speed: 400.0,
    zero: 25.0,
    lever: 0.025,
    hold: 1.3,
};

/// What a shell gives you (m/s): standing, you slide back 0.8 m or so (the ground's friction,
/// D-26, takes it); in the air nothing holds you, and fired at your feet it lifts you.
pub(crate) const SHOTGUN_SHOVE: f32 = 6.5;

/// The momentum a shot must bring a zombie to tear off every limb it strikes: the thrown
/// crate's that gibs one (D-29).
pub(crate) const GIB_MOMENTUM: f32 = GIB_THROWN_MASS * GIB_THROWN_SPEED;
/// Where a snapshot's sections before what the players wear end (it is the snapshot's last,
/// D-174): the tests that read the sections back from the end start here.
#[cfg(test)]
pub(crate) fn before_wears(snap: &[u8]) -> usize {
    snap.len() - 2 - u16::from_le_bytes([snap[snap.len() - 2], snap[snap.len() - 1]]) as usize
}

/// Ticks to take out the gun with 1, before it fires.
pub(crate) const SWAP_TICKS: u64 = 18;
/// How high over your feet a gun you let go of is let go (m): from the waist (D-174's swap).
pub(crate) const DROP_UP: f32 = 0.7;

impl Player {
    /// The one gun carried (D-174), in hand or put away for the bare hands.
    pub(crate) fn carried_gun(&self) -> Option<Gun> {
        self.gun.or(self.arms.slung)
    }
}

impl Kind {
    pub(crate) const ALL: [Kind; 3] = [Kind::Pistol, Kind::Rifle, Kind::Shotgun];

    pub(crate) fn spec(self) -> &'static Spec {
        match self {
            Kind::Pistol => &PISTOL,
            Kind::Rifle => &RIFLE,
            Kind::Shotgun => &SHOTGUN,
        }
    }

    pub(crate) fn named(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.spec().name == name)
    }
}

/// A gun's rounds: in the magazine (the shotgun's tube) and spare; the shotgun's chamber, a
/// shell ready in it, or the hull of the last one fired.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Gun {
    pub(crate) kind: Kind,
    pub(crate) mag: u32,
    pub(crate) spare: u32,
    pub(crate) ready: bool,
    pub(crate) spent: bool,
}

impl Gun {
    /// One as found: full, a round in the chamber of one worked by hand (counted in its seven).
    pub(crate) fn full(kind: Kind) -> Gun {
        let s = kind.spec();
        Gun {
            kind,
            mag: s.mag - u32::from(s.cycle > 0),
            spare: s.spare,
            ready: true,
            spent: false,
        }
    }

    /// The rounds in it: its magazine (tube) and, worked by hand, the live one in its chamber.
    pub(crate) fn rounds(&self) -> u32 {
        self.mag + u32::from(self.ready && self.kind.spec().cycle > 0)
    }

    pub(crate) fn pistol() -> Gun {
        Gun::full(Kind::Pistol)
    }
}

/// The gun put away while the bare hands are out, and the shotgun's working.
#[derive(Default)]
pub(crate) struct Arms {
    /// The one gun carried (D-174) while the bare hands are out on 1 (D-172): in its holster or
    /// on the back. Never one here and one in hand too (`Player::gun`): a player carries one gun.
    pub(crate) slung: Option<Gun>,
    /// Presses of 1 seen.
    pub(crate) swaps: u32,
    /// When a pump ends (0: none); whether shells go on into the tube one after another.
    pub(crate) pump_at: u64,
    pub(crate) loading: bool,
    /// When the shotgun last fired (its kick in the hands, `arms::KICK`).
    pub(crate) shot_at: u64,
    /// R (D-195): the tick its last press was seen, and whether that press may still start a
    /// reload once it has been held `HOLD_TICKS` (one reload a press).
    pub(crate) r_from: u64,
    pub(crate) r_open: bool,
    /// A reload let go of part way, undone in the hands for everyone to see: the act's phase when
    /// it was let go, the tick the undoing ends and how long it takes (`UNDO_SHARE` of the way it
    /// had come).
    pub(crate) undo_q: f32,
    pub(crate) undo_at: u64,
    pub(crate) undo_len: u64,
}

/// R held this long before a reload starts (D-195, 0.2 s): a shorter press is a tap, which works
/// the bolt or the pump and never starts a reload.
pub(crate) const HOLD_TICKS: u64 = 12;
/// A reload let go of goes back the way it came at twice its speed: the magazine back in, the shell
/// back out of the port (`Arms::undo_at`).
pub(crate) const UNDO_SHARE: f32 = 0.5;

/// Your pace with what is in hand: walking, running, down the sights (m/s). `foot` is the
/// world's walking and running pace (D-75); a gun's own paces go with it, in step (the pistol
/// and the shotgun are the pace on foot, the rifle slower by as much as it was).
pub(crate) fn paces(slot: u8, gun: Option<Gun>, foot: (f32, f32)) -> (f32, f32, f32) {
    let (kw, kr) = (foot.0 / WALK, foot.1 / RUN);
    match gun.filter(|_| slot == 1) {
        Some(g) => {
            let s = g.kind.spec();
            (s.walk * kw, s.run * kr, s.aim)
        }
        None => (foot.0, foot.1, AIM_PACE),
    }
}

/// Where the gun pointed at the click that fired, as the page saw it (D-65): it sends the
/// look with the kick of that click's own round already thrown into it, and the round went
/// there (42 cm over the front sight at 10 m, 135 cm at 25 m). `None` when the page did not
/// say (it fires along the look sent).
pub(crate) fn at_the_click(input: &Input) -> Option<Vec3> {
    let [yaw, pitch] = input.aimed?;
    if !(yaw.is_finite() && pitch.is_finite()) {
        return None;
    }
    let pitch = pitch.clamp(-1.5, 1.5);
    Some(Vec3::new(
        -yaw.sin() * pitch.cos(),
        pitch.sin(),
        -yaw.cos() * pitch.cos(),
    ))
}

/// Where the thing in hand points: the look sent, swung off it as the page swings it (the
/// hands' `swung`).
fn pointing(input: &Input) -> Vec3 {
    let off = |v: f32| {
        if v.is_finite() {
            v.clamp(-SWAY_MOST, SWAY_MOST)
        } else {
            0.0
        }
    };
    let pitch = input.pitch.clamp(-1.5, 1.5);
    let (sy, sp) = (
        input.yaw + off(input.sway[0]),
        (pitch + off(input.sway[1])).clamp(-1.5, 1.5),
    );
    Vec3::new(-sy.sin() * sp.cos(), sp.sin(), -sy.cos() * sp.cos())
}

/// The two directions across `look`: right, and up (the pitch stops short of straight up or
/// down, so neither is zero).
fn across(look: Vec3) -> (Vec3, Vec3) {
    let right = look.cross(Vec3::Y).normalize_or_zero();
    (right, right.cross(look))
}

use crate::gore::limb;

impl Game {
    /// A number from -1 to 1 off the game's own generator.
    pub(crate) fn draw(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng % 2001) as f32 / 1000.0 - 1.0
    }

    /// Each rifle's laser (D-91 addition, the owner: "instead of a dot, lets have a laser sight,
    /// and i think you should actually see a faint line, and a dot wherever you are pointing"):
    /// where a round from your eye along where the rifle points (your look and its swing, as a
    /// shot from the hip goes before its spread) would stop, by the round's own way (out of the
    /// car you sit in, past the seated, through glass, which the laser does not break, to the
    /// first player or thing); its whole reach if nothing is there. For the snapshot: whose,
    /// whether it struck something, the point; the section's length last.
    pub(crate) fn lasers_sent(&self) -> Vec<u8> {
        let mut rows: Vec<(u32, bool, Vec3)> = Vec::new();
        for (k, p) in self.players.iter().enumerate() {
            // (down its scope only, D-106: "only a laser when scope active")
            let rifle = p.slot == 1 && p.gun.is_some_and(|g| g.kind == Kind::Rifle) && p.input.aim;
            if !rifle || !matches!(p.mode, Mode::Walk | Mode::Ride { .. }) {
                continue;
            }
            let Some(eye) = self.hand_eye(k) else {
                continue;
            };
            let look = pointing(&p.input);
            // (rounds that fly: its dot where the round would strike, along its arc, D-198)
            if self.flying() {
                let (hit, at) = self.laser_arc(k, eye, look);
                rows.push((p.id, hit, at));
                continue;
            }
            let ray = look * RIFLE.reach;
            let (hit, s) = self.laser_reach(k, eye, ray);
            rows.push((p.id, hit, eye + ray * s));
        }
        rows.truncate(255);
        let mut out = vec![rows.len() as u8];
        for (id, hit, at) in rows {
            out.extend((id as u16).to_le_bytes());
            out.push(u8::from(hit));
            for f in [at.x, at.y, at.z] {
                out.extend(f.to_le_bytes());
            }
        }
        let n = out.len() as u16;
        out.extend(n.to_le_bytes());
        out
    }

    /// Where a rifle round from player `k`'s `eye` along `look` would stop flying (D-198): its
    /// arc tick by tick as `flight` flies it (its zero's lift, gravity), each tick's chord as
    /// `laser_reach` goes (a longer chord strays from the round's: where the line meets the ground
    /// at a graze, a few millimetres up or down are decimetres along); whether anything stopped
    /// it, and where.
    pub(crate) fn laser_arc(&self, k: usize, eye: Vec3, look: Vec3) -> (bool, Vec3) {
        // (slowing in the air as the round does, D-198's addition)
        let drag = if self.dragging() {
            crate::flight::ballistics(Kind::Rifle).k()
        } else {
            0.0
        };
        let v0 = crate::flight::launched_drag(look, RIFLE.speed, RIFLE.zero, drag) * RIFLE.speed;
        let g = Vec3::NEG_Y * crate::flight::ROUND_G;
        let dt = DT;
        let (mut at, mut vel, mut gone) = (eye, v0, 0.0f32);
        while gone < RIFLE.reach {
            if drag > 0.0 {
                let (to, v) = crate::flight::drag_step(at, vel, drag, dt);
                let (hit, s) = self.laser_reach(k, at, to - at);
                if hit {
                    return (true, at + (to - at) * s);
                }
                gone += (to - at).length();
                (at, vel) = (to, v);
                continue;
            }
            let mut seg = vel * dt + g * (0.5 * dt * dt);
            let left = RIFLE.reach - gone;
            if seg.length() > left {
                seg *= left / seg.length();
            }
            let (hit, s) = self.laser_reach(k, at, seg);
            if hit {
                return (true, at + seg * s);
            }
            gone += seg.length();
            at += seg;
            vel += g * dt;
        }
        (false, at)
    }

    /// The share of `ray` a round from player `k`'s `eye` would go before it stopped (wounds'
    /// `round_path`, breaking nothing), and whether anything stopped it.
    pub(crate) fn laser_reach(&self, k: usize, eye: Vec3, ray: Vec3) -> (bool, f32) {
        let mut skip = self.own_bodies(k);
        skip.extend(self.sitters());
        let mut from = 0.0f32;
        for _ in 0..4 {
            let start = eye + ray * from;
            let cast = oxijolt::RayCast::new(v3(start), (ray * (1.0 - from)).into());
            let hit = self
                .world
                .cast_ray(&cast, &seats::tool_filter(&skip))
                .ok()
                .flatten();
            let upto = hit.map_or(1.0, |h| from + (1.0 - from) * h.fraction);
            // (a robot, D-154, or a player, whichever is nearer)
            let robot = self.round_meets_robot(eye, ray, from, upto).map(|r| r.1);
            let player = self.round_meets_player(k, eye, ray, upto).map(|p| p.1);
            if let Some(s) = robot
                .into_iter()
                .chain(player)
                .min_by(|a, b| a.total_cmp(b))
            {
                return (true, s);
            }
            let Some(h) = hit else {
                return (false, 1.0);
            };
            let Some((slot, _)) = self.glass_of(h.body) else {
                return (true, upto);
            };
            let v = &self.vehs[slot];
            skip.push(v.built.chassis);
            skip.extend(v.built.panels.iter().map(|p| p.body));
            from = upto;
        }
        (false, 1.0)
    }

    /// What player `k`'s page is told of the gun in hand: its kind and rounds (and how many it
    /// holds full, the world's, D-91), the kind carried (one at most, D-174), and the one gun
    /// carried whether in hand or put away (`carry`: its kind, its rounds in it, its spares), for
    /// the inventory.
    pub(crate) fn gun_news(&self, k: usize) -> Value {
        let p = &self.players[k];
        let one = p.carried_gun();
        let carried: Vec<&str> = one.iter().map(|g| g.kind.spec().name).collect();
        let carry = one.map_or(
            Value::Null,
            |g| json!({"kind": g.kind.spec().name, "rounds": g.rounds(), "spare": g.spare}),
        );
        match p.gun {
            Some(g) => {
                let cap = self.settings.mag(g.kind);
                let mut e = json!({"by": p.id, "kind": g.kind.spec().name, "mag": g.mag, "spare": g.spare, "ready": g.ready, "cap": cap, "carried": carried, "carry": carry});
                // (rounds that fly: the view's kick from the recoil, D-198)
                if self.flying() {
                    e["kick"] = json!(crate::flight::kick(g.kind.spec()));
                }
                e
            }
            None => {
                json!({"by": p.id, "kind": Value::Null, "carried": carried, "carry": carry})
            }
        }
    }

    /// What player `k` carries on their body and not in hand (D-174, the owner: "so you should
    /// always be able to see what someone holds"), as others draw it: the one gun's code (the
    /// pistol's 3 in its holster on the right hip, the rifle's 13 or the shotgun's 14 across the
    /// back; 0 none) and whether the wand hangs on the belt. In hand means drawn in a hand: on
    /// foot or riding shotgun (a driver's hands are on the wheel, so a driver's gun is worn). The
    /// dead carry nothing (it fell with them); a sword thrown and not back is no wand on the belt.
    pub(crate) fn wears(&self, k: usize) -> (u8, bool) {
        let p = &self.players[k];
        if matches!(p.mode, Mode::Dead { .. }) {
            return (0, false);
        }
        let drawn = matches!(p.mode, Mode::Walk | Mode::Ride { .. });
        let gun_in_hand = drawn && p.slot == 1 && p.gun.is_some();
        let gun = match p.carried_gun() {
            Some(g) if !gun_in_hand => g.kind.spec().tool,
            _ => 0,
        };
        let wand_in_hand = drawn && p.wand_in_hand().is_some();
        (gun, p.has_wand && !p.sword_away && !wand_in_hand)
    }

    /// For the snapshot (D-174): each player wearing something (`wears`): their id, the gun's code,
    /// 1 if the wand is on the belt; the section's length last.
    pub(crate) fn wears_sent(&self) -> Vec<u8> {
        let rows: Vec<(u32, u8, bool)> = (0..self.players.len())
            .map(|k| {
                let (gun, wand) = self.wears(k);
                (self.players[k].id, gun, wand)
            })
            .filter(|&(_, gun, wand)| gun != 0 || wand)
            .take(255)
            .collect();
        let mut out = vec![rows.len() as u8];
        for (id, gun, wand) in rows {
            out.extend((id as u16).to_le_bytes());
            out.push(gun);
            out.push(u8::from(wand));
        }
        let n = out.len() as u16;
        out.extend(n.to_le_bytes());
        out
    }

    /// The gun in hand (slot 1): 1 again takes out the next one carried; R reloads (the
    /// shotgun: a pump, or shells into the tube); a click fires one shot, at most every
    /// `fire` ticks, if there is a round to fire.
    pub(crate) fn gun_in_hand(&mut self, k: usize, eye: Vec3, swung: Vec3) {
        let input = self.players[k].input;
        let tick = self.tick;
        let id = self.players[k].id;
        let mut events: Vec<(&str, Value)> = Vec::new();
        // (1 again: the next gun carried, or the hands, `Game::swap_on_one`, D-172)
        // (the magazine and whether reloads need spares as the world's settings have them,
        // D-75: from the next reload)
        let held_kind = self.players[k].gun.map(|g| g.kind);
        let mag = held_kind.map_or(0, |kind| self.settings.mag(kind));
        let endless_all = self.settings.on(crate::settings::K::EndlessAmmo);
        let p = &mut self.players[k];
        let Some(mut gun) = p.gun else {
            return;
        };
        let spec = gun.kind.spec();
        let endless = spec.endless || endless_all;
        let shotgun = gun.kind == Kind::Shotgun;
        // (worked by hand: the shotgun's pump, the rifle's bolt; the event the page hears)
        let manual = spec.cycle > 0;
        let work = if shotgun { "pump" } else { "bolt" };
        let state = |g: &Gun| json!({"by": id, "mag": g.mag, "spare": g.spare, "ready": g.ready, "cap": mag});
        // (room for more: seven in all, D-91, the live round in a chamber worked by hand counted)
        let room = |g: &Gun| mag.saturating_sub(g.mag + u32::from(manual && g.ready));
        // R (D-195, the owner: "holding R key to fully reload the cartridge (holding the key until
        // the process is complete, otherwise operation cancels). tapping R still works for rifle
        // and shotgun to trigger the bolt action and pump the next shell into place"). A press
        // works the bolt or the pump if the chamber needs it (a tap does no more); held
        // `HOLD_TICKS`, with the action idle, a reload starts, one a press: the magazine changed
        // (the pistol, the rifle, its bolt run home at the end) or shells fed into the shotgun's
        // tube one at a time until it is full. Let go before it is done and it is cancelled: the
        // magazine as it was, the shell in hand not in, the shells already in staying.
        let pressed = input.reloads != p.reloads;
        p.reloads = input.reloads;
        let down = input.rh || pressed;
        // (let go, or let go and pressed again between two inputs: the reload under way stops)
        // (a reload that ends this tick is done, not let go)
        if p.reload_at != 0 && tick < p.reload_at && (!down || pressed) {
            let len = spec.reload.max(1);
            let q = 1.0 - p.reload_at.saturating_sub(tick) as f32 / len as f32;
            p.reload_at = 0;
            p.arms.loading = false;
            let back = ((q * len as f32 * UNDO_SHARE).round() as u64).max(1);
            p.arms.undo_q = q;
            p.arms.undo_at = tick + back;
            p.arms.undo_len = back;
            events.push((
                "unreload",
                json!({"by": id, "kind": spec.name, "q": q, "back": back as f32 * DT}),
            ));
        }
        if pressed {
            p.arms.r_from = tick;
            p.arms.r_open = true;
            if manual && p.arms.pump_at == 0 && p.reload_at == 0 {
                // (the tap: the case or hull out and the next round in, as R did before)
                if (!gun.ready && gun.mag > 0) || gun.spent {
                    p.arms.pump_at = tick + spec.cycle;
                    events.push((work, json!({"by": id, "hull": gun.spent})));
                    gun.spent = false;
                }
            }
        }
        if !down {
            p.arms.r_open = false;
        } else if p.arms.r_open
            && p.reload_at == 0
            && p.arms.pump_at == 0
            && tick >= p.arms.r_from + HOLD_TICKS
        {
            p.arms.r_open = false;
            if room(&gun) > 0 && (endless || gun.spare > 0) {
                p.reload_at = tick + spec.reload;
                p.arms.undo_at = 0;
                if shotgun {
                    p.arms.loading = true;
                    events.push(("load", json!({"by": id})));
                } else {
                    events.push(("reload", json!({"by": id, "kind": spec.name})));
                }
            }
        }
        if p.arms.pump_at != 0 && tick >= p.arms.pump_at {
            p.arms.pump_at = 0;
            if gun.mag > 0 && !gun.ready {
                gun.mag -= 1;
                gun.ready = true;
            }
            events.push(("pumped", state(&gun)));
        }
        if p.reload_at != 0 && tick >= p.reload_at {
            p.reload_at = 0;
            if shotgun {
                gun.mag += 1;
                if !endless {
                    gun.spare -= 1;
                }
                // (the shell in, then the next one started: the page tells them apart by order)
                events.push(("loaded", state(&gun)));
                // (R still held: the next one, D-195)
                if p.arms.loading && down && room(&gun) > 0 && (endless || gun.spare > 0) {
                    p.reload_at = tick + spec.reload;
                    events.push(("load", json!({"by": id})));
                } else {
                    p.arms.loading = false;
                }
            } else {
                if endless {
                    gun.mag += room(&gun);
                } else {
                    let n = room(&gun).min(gun.spare);
                    gun.mag += n;
                    gun.spare -= n;
                }
                // (the rifle: the bolt run home on a round as the magazine goes in)
                if manual && !gun.ready && gun.mag > 0 {
                    gun.mag -= 1;
                    gun.ready = true;
                }
                events.push(("reloaded", state(&gun)));
            }
        }
        let mut shoot = false;
        if input.clicks != p.clicks {
            p.clicks = input.clicks;
            // (a click while shells go in stops the loading; the one in hand is not in, and the
            // gun comes back to fire)
            if shotgun && p.reload_at != 0 {
                let q = 1.0 - p.reload_at.saturating_sub(tick) as f32 / spec.reload.max(1) as f32;
                p.reload_at = 0;
                p.arms.loading = false;
                p.arms.r_open = false;
                events.push((
                    "unreload",
                    json!({"by": id, "kind": spec.name, "q": q, "back": 0.0}),
                ));
            }
            // (the rifle fires only down its scope, D-106: "there should be no rifle firing from
            // the hip, no point"; a click from the hip does nothing)
            let hip_rifle = gun.kind == Kind::Rifle && !input.aim;
            if p.reload_at == 0 && p.arms.pump_at == 0 && tick >= p.fire_at && !hip_rifle {
                let has = if manual { gun.ready } else { gun.mag > 0 };
                if !has {
                    events.push(("dry", json!({"by": id})));
                } else {
                    if manual {
                        gun.ready = false;
                        gun.spent = true;
                    } else {
                        gun.mag -= 1;
                    }
                    p.fire_at = tick + spec.fire;
                    if shotgun {
                        p.arms.shot_at = tick;
                    }
                    shoot = true;
                }
            }
        }
        p.gun = Some(gun);
        for (kind, more) in events {
            self.event(kind, eye, more);
        }
        if shoot {
            self.fire(k, eye, swung, gun);
        }
    }

    /// One shot of `gun` from `eye`: its rounds (pellets) along where it pointed at the
    /// click, cast to what they meet; the paper they pass through holed; what they strike
    /// struck (`round_hits`); the shooter pushed back by what they carry.
    pub(crate) fn fire(&mut self, k: usize, eye: Vec3, swung: Vec3, gun: Gun) {
        let input = self.players[k].input;
        let id = self.players[k].id;
        let spec = gun.kind.spec();
        // where the gun pointed at the click, not where its kick has thrown your view since
        // (D-65); from the hip, a little either way; down the sights, there
        let look = at_the_click(&input).unwrap_or(swung);
        let look = if input.aim {
            look
        } else {
            let (a, b) = (self.draw() * spec.hip, self.draw() * spec.hip);
            let (right, up) = across(look);
            (look + right * a + up * b).normalize()
        };
        let (right, up) = across(look);
        // (counted for the lane you stand on at the range, D-70)
        self.tally_start(k, eye);
        // rounds that fly (D-198): launched along where each pellet points, flown from the next
        // step on (`flight::rounds_tick`, this same tick)
        if self.flying() {
            let mut dirs = Vec::with_capacity(spec.pellets as usize);
            for _ in 0..spec.pellets {
                dirs.push(if spec.cone > 0.0 {
                    let r = spec.cone * ((self.draw() + 1.0) / 2.0).sqrt();
                    let a = (self.draw() + 1.0) * std::f32::consts::PI;
                    (look + right * (r * a.cos()) + up * (r * a.sin())).normalize()
                } else {
                    look
                });
            }
            let skip = self.own_bodies(k);
            let (s, vels) = self.launch(Some(k), eye, &dirs, gun.kind, skip, None);
            let r = |v: Vec3| vec![v.x, v.y, v.z];
            let cap = self.settings.mag(gun.kind);
            let vs: Vec<Value> = vels.iter().map(|v| Value::from(r(*v))).collect();
            let mut news = json!({"by": id, "kind": spec.name, "s": s, "o": r(eye), "v": vs, "mag": gun.mag, "spare": gun.spare, "ready": gun.ready, "cap": cap});
            // (with air drag, D-198's addition: its constant, for the pages' tracers to slow alike)
            if self.dragging() {
                news["drag"] = json!(crate::flight::ballistics(gun.kind).k());
            }
            self.event("shot", eye + look * 0.4, news);
            self.tally(Some(id), "shots", 1.0);
            // the kick: what leaves the gun, its rounds and their gases, pushes you back (the
            // shotgun the owner's more); on foot only, a seat holds you
            if matches!(self.players[k].mode, Mode::Walk) {
                self.players[k].vel -= look * crate::flight::recoil_speed(spec);
            }
            return;
        }
        let mut ends = Vec::with_capacity(spec.pellets as usize);
        let mut hits = Vec::new();
        // (rounds that met a player first, D-77; and whether any holed a range's paper)
        let mut on_players = Vec::new();
        let mut holed = false;
        let mut on_robots = Vec::new();
        let mut on_tyres = Vec::new();
        for _ in 0..spec.pellets {
            // (pellets spread evenly over the cone's disc)
            let dir = if spec.cone > 0.0 {
                let r = spec.cone * ((self.draw() + 1.0) / 2.0).sqrt();
                let a = (self.draw() + 1.0) * std::f32::consts::PI;
                (look + right * (r * a.cos()) + up * (r * a.sin())).normalize()
            } else {
                look
            };
            // (out of the car you sit in, D-82; through glass into a car, to a player, or what
            // stops it: D-84's `round_path`)
            let (hit, to) = match self.round_path(k, eye, dir * spec.reach) {
                wounds::End::Player(j, f, at, zone) => {
                    holed |= self.paper_holes(eye, at);
                    ends.push(eye + dir * spec.reach * f);
                    on_players.push((j, at, dir, zone));
                    continue;
                }
                wounds::End::Thing(b, f, _) => (Some(b), eye + dir * spec.reach * f),
                wounds::End::Nothing => (None, eye + dir * spec.reach),
                // (a robot: sparks, smoke, bits off it, D-154)
                wounds::End::Robot(i, f, at, head) => {
                    ends.push(eye + dir * spec.reach * f);
                    on_robots.push((i, at, dir, head));
                    continue;
                }
                // (a tyre: it goes flat, D-165)
                wounds::End::Tyre(slot, i, f, at) => {
                    ends.push(eye + dir * spec.reach * f);
                    on_tyres.push((slot, i, at, dir));
                    continue;
                }
            };
            holed |= self.paper_holes(eye, to);
            ends.push(to);
            if let Some(b) = hit {
                hits.push((b, to, dir));
            }
        }
        let r = |v: Vec3| vec![v.x, v.y, v.z];
        let cap = self.settings.mag(gun.kind);
        let mut news = json!({"by": id, "kind": spec.name, "to": r(ends[0]), "mag": gun.mag, "spare": gun.spare, "ready": gun.ready, "cap": cap});
        if ends.len() > 1 {
            news["tos"] = Value::from(ends.iter().map(|e| Value::from(r(*e))).collect::<Vec<_>>());
        }
        self.event("shot", eye + look * 0.4, news);
        // (the strands of a web a round passes through are cut, D-184)
        self.rounds_on_webs(eye, &ends, id);
        // (a spider a round passed near backs off into the dark, D-100)
        self.rounds_past_spiders(eye, &ends);
        // (counted, D-77: a hit is a shot that struck a zombie, a spider, a player or a target)
        let struck = holed
            || !on_players.is_empty()
            || hits.iter().any(|&(b, _, _)| self.alive_or_target(b));
        self.tally(Some(id), "shots", 1.0);
        if struck {
            self.tally(Some(id), "hits", 1.0);
        }
        // (behind a head shot, or the shotgun's pellets in flesh: the blood splatters on, D-97)
        self.spatter_of(&hits, &on_players, spec.pellets);
        // (a rifle round or a pellet at a spider's red joint takes the leg off, D-100)
        self.rounds_on_spider_joints(&hits, id, gun.kind);
        self.round_hits(&hits, id, gun.kind);
        self.rounds_on_players(&on_players, id, spec.push);
        self.rounds_on_robots(&on_robots, id);
        // (each tyre struck goes flat, its car pushed where it struck, D-165)
        for (slot, i, at, dir) in on_tyres {
            self.puncture(slot, i, "round", at, Some(id));
            let chassis = self.vehs[slot].built.chassis;
            self.knock(chassis, at, dir * spec.push);
        }
        self.tally_end();
        // the kick: what the rounds carry away, the gun gives you (the shotgun far more); on
        // foot only, a seat holds you
        let speed = if spec.shove > 0.0 {
            spec.shove
        } else {
            spec.push * spec.pellets as f32 / PLAYER_MASS
        };
        if matches!(self.players[k].mode, Mode::Walk) {
            self.players[k].vel -= look * speed;
        }
    }

    /// One shot's rounds arriving: (the body struck, where, along what). A barrel counts the
    /// shot and bursts at enough (D-30), as a car's nose does; a windscreen breaks; a steel
    /// plate at the range rings; a zombie takes what the shot brought it all together (its
    /// head off, a limb off, or all of it apart: the module's note); everything that moves is
    /// pushed by each round where it struck.
    pub(crate) fn round_hits(&mut self, hits: &[(BodyId, Vec3, Vec3)], by: u32, kind: Kind) {
        let push = kind.spec().push;
        let hits: Vec<(BodyId, Vec3, Vec3, f32)> =
            hits.iter().map(|&(b, at, d)| (b, at, d, push)).collect();
        self.round_hits_with(&hits, by, kind, &mut crate::flight::Carry::default());
    }

    /// `round_hits` with what each round carried (N·s: a round that glanced carries less, D-198)
    /// and what the shot's rounds did before (`carry`: a shot's rounds landing over two ticks).
    pub(crate) fn round_hits_with(
        &mut self,
        hits: &[(BodyId, Vec3, Vec3, f32)],
        by: u32,
        kind: Kind,
        carry: &mut crate::flight::Carry,
    ) {
        let spec = kind.spec();
        // (a wreck's or one of the dead's clock starts again, D-130)
        for &(body, _, _, _) in hits {
            self.tidy.hit(body);
        }
        // (a black robot shot: it lets go of whoever it holds, and is provoked, D-189)
        let robots: Vec<usize> = hits
            .iter()
            .filter_map(|&(body, _, _, _)| self.trooper_of(body).map(|r| r.0))
            .collect();
        if let Some(&t) = robots.first() {
            self.robot_struck_by(t, by, "shot a robot");
        }
        let seen = &mut carry.seen;
        let mut burst: Vec<BodyId> = Vec::new();
        let mut struck: Vec<(usize, Vec<(usize, Vec3, Vec3, f32)>)> = Vec::new();
        let mut sparks: Vec<Vec3> = Vec::new();
        for &(body, at, dir, push) in hits {
            if burst.contains(&body) {
                continue;
            }
            let first = !seen.contains(&body);
            if first {
                seen.push(body);
                // a barrel takes the shot; enough of them and it bursts (D-30)
                if let Some(i) = self.barrels.iter().position(|b| b.body == body) {
                    self.barrels[i].shots += spec.counts;
                    if self.barrels[i].shots >= self.settings.n(crate::settings::K::BarrelShots) {
                        self.burst_barrel(i, Some(by));
                        burst.push(body);
                        continue;
                    }
                }
                // a car's nose (its engine and what is in front of it, or its chassis) too
                if let Some(slot) = self.vehs.iter().position(|v| {
                    v.file.kind != "bike"
                        && (v.built.chassis == body
                            || v.built.panels.iter().any(|p| {
                                p.body == body
                                    && [
                                        "engine",
                                        "bonnet",
                                        "grille",
                                        "radiator",
                                        "front_bumper",
                                        "wing",
                                    ]
                                    .iter()
                                    .any(|n| p.id.starts_with(n))
                            }))
                }) {
                    self.vehs[slot].shots += spec.counts;
                    if self.vehs[slot].shots >= self.settings.n(crate::settings::K::EngineShots)
                        && !self.vehs[slot].burning
                    {
                        self.blow_up_vehicle(slot, Some(by));
                    }
                }
            }
            let zombie = self.zombies.iter().enumerate().find_map(|(z, zb)| {
                zb.body
                    .parts
                    .iter()
                    .position(|&p| p == body)
                    .map(|i| (z, i))
            });
            if let Some((z, part)) = zombie {
                if self.zombies[z].body.spec.parts[part].cut {
                    continue;
                }
                match struck.iter_mut().find(|s| s.0 == z) {
                    Some(s) => s.1.push((part, at, dir, push)),
                    None => struck.push((z, vec![(part, at, dir, push)])),
                }
                continue;
            }
            // (a part this shot has already cut off and rebuilt: gone)
            if self.world.body(body).is_err() {
                continue;
            }
            // a dead player's body: it bleeds, and loses what its rounds add up to (D-88)
            if let Some((c, part)) = self.corpse_part(body) {
                self.knock(body, at, dir * push);
                if self.wears_off(body, part, push) {
                    self.corpse_loses(c, part, at, dir, Some(by));
                } else {
                    self.flesh_strike(at, dir, Some(by));
                }
                continue;
            }
            // (a piece of one, or anything else of flesh: blood, not sparks)
            if self.is_flesh(body) {
                self.knock(body, at, dir * push);
                if first {
                    self.flesh_strike(at, dir, Some(by));
                }
                continue;
            }
            if first {
                // (the billboard's glass is shot out, D-126)
                if self.screen_shot(body, at, by) {
                    self.knock(body, at, dir * push);
                    continue;
                }
                // (a car's glass breaks to pieces, D-101)
                let glass = self.vehs.iter().enumerate().find_map(|(slot, v)| {
                    v.built
                        .panels
                        .iter()
                        .position(|p| p.body == body && p.id.contains("windscreen"))
                        .map(|i| (slot, i))
                });
                if let Some((slot, i)) = glass {
                    self.shatter(slot, i, at, json!({"by": by}));
                    continue;
                } else if let Some(size) = self.plate_size(body) {
                    self.event("ring", at, json!({"by": by, "size": size}));
                } else {
                    sparks.push(at);
                }
            } else if self.plate_size(body).is_none() {
                sparks.push(at);
            }
            if let Some(i) = self.plate_of(body) {
                self.tally_steel(i, at, first);
            }
            self.knock(body, at, dir * push);
        }
        // (a flown round's end sends its own sparks and sound, its `impact`, D-198)
        if self.flight.landing {
            sparks.clear();
        }
        if let Some((&first, more)) = sparks.split_first() {
            let more: Vec<Value> = more
                .iter()
                .map(|p| Value::from(vec![p.x, p.y, p.z]))
                .collect();
            let mut e = json!({"by": by});
            if !more.is_empty() {
                e["more"] = Value::from(more);
            }
            self.event("ricochet", first, e);
        }
        for (z, parts) in struck {
            let was = self.zombie_alive(z);
            self.zombie_struck(z, &parts, by, spec, &mut carry.zombies);
            self.tally_zombie(z, was, "zombies_gun", Some(by));
        }
    }

    /// Pushes `body`, if it moves, with `impulse` at `at`. Oxijolt refuses an impulse that
    /// would spin a body faster than twice Jolt's most (judged about its lightest axis): a rifle
    /// round on a 5 kg plate was refused whole, and the plate never moved (D-70). Such a one goes
    /// whole to the body's middle with as much of its turn as Jolt takes (`gmat::push`, shared
    /// with the beam cars' pushes, D-71); it was halved whole until taken.
    pub(crate) fn knock(&mut self, body: BodyId, at: Vec3, impulse: Vec3) {
        // (a bat takes only what a round or a fist passing through so small a body leaves it, D-181)
        let impulse = self.bat_knock(body, impulse);
        let moves = self
            .world
            .body(body)
            .is_ok_and(|b| b.motion_type() == MotionType::Dynamic);
        if moves {
            if let Ok(mut b) = self.world.body_mut(body) {
                b.activate();
            }
            gmat::push::push_at(&mut self.world, body, impulse, at);
        }
    }

    /// What one shot's rounds (`parts`: the part each struck, where, along what, what it carried)
    /// do to zombie `z`, by the momentum they bring together; `before`, what the shot's rounds
    /// brought each zombie on earlier ticks (by its pelvis: the momentum, the parts struck), so a
    /// shell's pellets landing over two ticks count as one shot (D-198).
    fn zombie_struck(
        &mut self,
        z: usize,
        parts: &[(usize, Vec3, Vec3, f32)],
        by: u32,
        spec: &Spec,
        before: &mut Vec<(BodyId, f32, Vec<usize>)>,
    ) {
        if self.zombies[z].gibbed {
            return;
        }
        let pelvis = self.zombies[z].body.parts[h::PELVIS];
        let prior = before.iter().position(|b| b.0 == pelvis);
        let (was, earlier) =
            prior.map_or((0.0, Vec::new()), |i| (before[i].1, before[i].2.clone()));
        // (D-84, the owner: "blade or bullet to the head: instant death / chest or legs or arms:
        // nothing, just knock back"; limbs still come off: a rifle round's, or the shotgun's
        // close up, which tears off every limb its pellets strike, `GIB_MOMENTUM` and over)
        let total = was + parts.iter().map(|q| q.3).sum::<f32>();
        let tear = total >= GIB_MOMENTUM;
        if tear {
            println!(
                "play: a {} shot tore into a zombie ({total:.0} N·s, {} rounds struck)",
                spec.name,
                parts.len()
            );
        }
        // by part, what each took
        let mut by_part: Vec<(usize, f32, Vec3, Vec3)> = Vec::new();
        for &(part, at, dir, push) in parts {
            match by_part.iter_mut().find(|q| q.0 == part) {
                Some(q) => q.1 += push,
                None => by_part.push((part, push, at, dir)),
            }
        }
        let mut off = Vec::new();
        let mut struck = false;
        for &(part, m, at, dir) in &by_part {
            // (what the part has taken adds up, D-88)
            let b = self.zombies[z].body.parts[part];
            if self.wears_off(b, part, m) || (limb(part) && tear) {
                // (its stump and the cut end, for the page's spurts)
                let e = self.cut_news(&self.zombies[z].body, part, at, dir, Some(by));
                self.event("cut", at, e);
                off.push(part);
                continue;
            }
            if !struck {
                struck = true;
                self.flesh_strike(at, dir, Some(by));
            }
            for &(p, at, dir, push) in parts.iter().filter(|q| q.0 == part) {
                let body = self.zombies[z].body.parts[p];
                self.knock(body, at, dir * push);
            }
        }
        // (torn now by the shot's rounds together: the limbs its earlier rounds struck come off
        // too)
        if tear && was < GIB_MOMENTUM {
            for &part in &earlier {
                if limb(part) && !off.contains(&part) && !self.zombies[z].body.spec.parts[part].cut
                {
                    let b = self.zombies[z].body.parts[part];
                    let at = self.body_at(b);
                    let e = self.cut_news(&self.zombies[z].body, part, at, Vec3::NEG_Z, Some(by));
                    self.event("cut", at, e);
                    off.push(part);
                }
            }
        }
        // (the head first, then the limbs from the trunk out: a thigh takes its shin with it)
        off.sort_by_key(|&p| {
            (
                p != h::HEAD,
                h::PARTS[p].parent.is_some_and(|q| limb(q as usize)),
            )
        });
        for part in off {
            if self.zombies[z].body.spec.parts[part].cut {
                continue;
            }
            if let Err(e) = self.cut_zombie(z, part) {
                eprintln!("play: a {} shot: {e}", spec.name);
            }
        }
        // (what this shot has brought it so far, by its pelvis now: a cut makes its body anew)
        if z < self.zombies.len() {
            let now = self.zombies[z].body.parts[h::PELVIS];
            let mut struck_parts = earlier;
            struck_parts.extend(parts.iter().map(|q| q.0));
            match prior {
                Some(i) => before[i] = (now, total, struck_parts),
                None => before.push((now, total, struck_parts)),
            }
        }
    }

    /// The paper targets at the range a round from `eye` to `to` passes through, holed (each
    /// hole's ring counted for its lane, D-70).
    pub(crate) fn paper_holes(&mut self, eye: Vec3, to: Vec3) -> bool {
        let d = to - eye;
        if d.x.abs() < 1e-6 {
            return false;
        }
        let mut holes = Vec::new();
        for (i, p) in self.range.papers.iter().enumerate() {
            let t = (p.at.x - eye.x) / d.x;
            if !(0.0..=1.0).contains(&t) {
                continue;
            }
            let at = eye + d * t;
            if (at.z - p.at.z).abs() <= p.half[0] && (at.y - p.at.y).abs() <= p.half[1] {
                holes.push((i, at));
            }
        }
        let holed = !holes.is_empty();
        for (i, at) in holes {
            let ring = self.tally_paper(i, at);
            let lane = self.range.papers[i].lane;
            self.event("hole", at, json!({"lane": lane, "ring": ring}));
        }
        holed
    }

    /// Whether `b` is a living zombie's part, a living spider's, or a range's steel (D-77's
    /// hits).
    pub(crate) fn alive_or_target(&self, b: BodyId) -> bool {
        self.zombies
            .iter()
            .enumerate()
            .any(|(z, zb)| zb.body.parts.contains(&b) && self.zombie_alive(z))
            || self.spiders.iter().any(|s| {
                s.dead.is_none() && (s.spider.torso == b || s.spider.segments.contains(&b))
            })
            || self.plate_size(b).is_some()
    }

    /// Lying guns: a gun with `gun`'s rounds lying at `at` (where its holder died), or the
    /// pistol on the spell circle (D-22: you carry the wand from the start; the pistol is what
    /// is found).
    pub(crate) fn place_wand_at(
        &mut self,
        at: Option<Vec3>,
        gun: Gun,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // PLAY_WAND_NEAR puts it beside the start, for tests.
        let c = if let Some(a) = at {
            a
        } else if std::env::var("PLAY_WAND_NEAR").is_ok() {
            // beside the middle of the four places players start
            let s = self.city.spawn;
            Vec3::new(s[0] + 1.35, 0.3, s[2] + 2.4)
        } else {
            let c = self.city.crystal.unwrap_or(self.city.spawn);
            Vec3::new(c[0], 0.3, c[2] + 0.4)
        };
        // (where its holder fell, at their height: made 0.3 m up wherever they stood, the pistol
        // of one who died on a block a metre high was made inside it and came to lie under it)
        self.lay_gun(
            c,
            Quat::from_rotation_y(0.6) * Quat::from_rotation_z(1.5),
            gun,
            true,
        )
    }

    /// A gun lying at `at`, turned `rot` (its muzzle toward -z unturned), awake or asleep
    /// until touched.
    pub(crate) fn lay_gun(
        &mut self,
        at: Vec3,
        rot: Quat,
        gun: Gun,
        awake: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let s = gun.kind.spec();
        let body = self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::from(s.lies))?,
            &BodySettings::new_dynamic()
                .position(v3(at))
                .rotation(rot.into())
                .mass(s.mass)
                .friction(0.8)
                .motion_quality(MotionQuality::LinearCast)
                .activation(if awake {
                    oxijolt::Activation::Activate
                } else {
                    oxijolt::Activation::DontActivate
                }),
        )?;
        let id = self.add_obj(
            Some(body),
            None,
            // drawn as the one in the hand is, its muzzle toward -z
            vec![Vis {
                kind: "box",
                dims: s.lies,
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                // (its rounds, drawn on it as on one in the hand, D-91)
                colour: json!({"p": 6, "gun": true, "kind": s.name, "rounds": gun.rounds()}),
            }],
        );
        self.objs[id].mat = "metal";
        self.guns.push((id, gun));
        Ok(())
    }

    /// E looking at gun `i` lying about (`usable`: one you can take, D-115). One gun a player
    /// (D-174, the owner: "for now just e to swap one gun for another"): the one found comes into
    /// your hand, and the one you carried, in hand or put away, falls where you stand
    /// (`drop_gun`), a real body anyone may take. Each keeps its own rounds: none move from one
    /// gun to the other (D-66 had one of a kind you carried give you its rounds as spares). A
    /// pistol is not offered to one who carries a pistol (`usable`), as before: its rounds are
    /// without end, so the two are the same.
    pub(crate) fn take_gun(&mut self, k: usize, i: usize) {
        if i >= self.guns.len() {
            return;
        }
        let at = self.hand_eye(k).unwrap_or(Vec3::ZERO) - Vec3::Y * 0.72;
        let (w, found) = self.guns.remove(i);
        self.remove_obj(w);
        let mine = {
            let p = &mut self.players[k];
            p.gun.take().or(p.arms.slung.take())
        };
        // (the hands take the gun: whatever the wand or the hands held is let go, D-172)
        if self.players[k].slot != 1 {
            self.wand_let_go(k);
        }
        let p = &mut self.players[k];
        p.gun = Some(found);
        p.slot = 1;
        p.wand = None;
        p.held = None;
        p.bare = crate::hands::Bare::default();
        p.reload_at = 0;
        p.arms.pump_at = 0;
        p.arms.loading = false;
        let (id, name) = (p.id, found.kind.spec().name);
        match mine {
            Some(gun) => {
                println!(
                    "play: player {id} swapped the {} for the {name}",
                    gun.kind.spec().name
                );
                self.drop_gun(k, gun);
            }
            None => println!("play: player {id} has the {name}"),
        }
        let news = self.gun_news(k);
        self.event("gun", at, news);
    }

    /// Gun `gun` let fall by player `k` where they stand (D-174's swap; the grab wrenching it
    /// from them while the one who grabbed carries a gun already): a real body, the one lying
    /// there for anyone to take (`guns`), let go from the waist (`DROP_UP` over their feet)
    /// crosswise before them, else behind them, else along their right side or their left,
    /// wherever it fits clear of every body and every other player; moving as they moved, its
    /// rounds as they were. Lying about it is kept under `tidy::DROPPED_MOST` as the dead's are
    /// (D-159). Where it was let go.
    pub(crate) fn drop_gun(&mut self, k: usize, gun: Gun) -> Vec3 {
        let p = &self.players[k];
        let feet = p
            .character
            .and_then(|c| self.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .or_else(|| self.hand_eye(k).map(|e| e - Vec3::Y * (HEIGHT - 0.18)))
            .unwrap_or(Vec3::from(self.city.spawn));
        let vel = p.vel.with_y(0.0);
        let yaw = p.input.yaw;
        let (ahead, right) = (
            Vec3::new(-yaw.sin(), 0.0, -yaw.cos()),
            Vec3::new(yaw.cos(), 0.0, -yaw.sin()),
        );
        let s = gun.kind.spec();
        // (on its side, as one lies: its height across, its length along z turned by the yaw)
        let side = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let across = Quat::from_rotation_y(yaw - std::f32::consts::FRAC_PI_2) * side;
        let along = Quat::from_rotation_y(yaw) * side;
        let out = RADIUS + s.lies[1] + 0.1;
        let up = Vec3::Y * DROP_UP;
        let tries = [
            (feet + ahead * out + up, across),
            (feet - ahead * out + up, across),
            (feet + right * out + up, along),
            (feet - right * out + up, along),
        ];
        let (at, rot) = tries
            .iter()
            .copied()
            .find(|&(at, rot)| self.gun_fits(k, gun.kind, at, rot))
            .unwrap_or(tries[0]);
        if self.lay_gun(at, rot, gun, true).is_ok()
            && let Some(&(obj, _)) = self.guns.last()
        {
            if let Some(b) = self.objs[obj].body
                && let Ok(mut body) = self.world.body_mut(b)
            {
                let _ = body.set_linear_velocity(vel.into());
            }
            // (lying about: tidied past `tidy::DROPPED_MOST` or left long, D-159)
            self.note_made(obj, None);
        }
        at
    }

    /// Whether a gun of `kind` laid at `at` turned `rot` is clear of every solid body (sensors
    /// aside) and of every player's body but `k`'s.
    fn gun_fits(&self, k: usize, kind: Kind, at: Vec3, rot: Quat) -> bool {
        let s = kind.spec();
        let half = Vec3::from(s.lies) + Vec3::splat(0.01);
        // (the players: a capsule each, against the gun's length as a segment along the ground)
        let along = (rot * Vec3::Z).with_y(0.0) * s.lies[2];
        let near = |c: Vec3| {
            let (a, b) = ((at - along).with_y(0.0), (at + along).with_y(0.0));
            let ab = b - a;
            let t = ((c.with_y(0.0) - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
            (a + ab * t).distance(c.with_y(0.0))
        };
        let crowded = self
            .players
            .iter()
            .enumerate()
            .filter(|&(j, _)| j != k)
            .filter_map(|(_, p)| p.character)
            .filter_map(|c| self.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .any(|c| at.y > c.y - 0.1 && at.y < c.y + HEIGHT && near(c) < RADIUS + s.lies[1]);
        if crowded {
            return false;
        }
        let Ok(shape) = Shape::new_box(oxijolt::Vec3::from(half.to_array())) else {
            return true;
        };
        let q = oxijolt::CollideShape::new(&shape, v3(at), rot.into());
        let hits = self
            .world
            .collide_shape(&q, &QueryFilter::new())
            .unwrap_or_default();
        !hits
            .iter()
            .any(|h| self.world.body(h.body).is_ok_and(|b| !b.is_sensor()))
    }

    /// The gravity wand's grab takes hold of player `j` (D-95's addition; the owner: "if you
    /// grab a player or enemy with the grav wand you should take what they are holding: guns,
    /// ammo, but not the players wand"): the gun they carry, its rounds in it, goes to player
    /// `k` if `k` carries none, put away for `k`'s slot 1 (the wand in `k`'s hand staying in it);
    /// one gun a player (D-174), so if `k` carries one already it is wrenched from `j` and falls
    /// where `j` is (`drop_gun`), and `k` keeps their own. `j` keeps their wand. The page sees a
    /// gun taken fly from `from` to `k`'s hand. Whether `j` lost a gun.
    pub(crate) fn steal_guns(&mut self, k: usize, j: usize, from: Vec3) -> bool {
        let v = &mut self.players[j];
        let Some(found) = v.gun.take().or(v.arms.slung.take()) else {
            return false;
        };
        v.arms.pump_at = 0;
        v.arms.loading = false;
        v.reload_at = 0;
        let names = vec![found.kind.spec().name];
        if self.players[k].carried_gun().is_some() {
            let (by, who) = (self.players[k].id, self.players[j].id);
            let at = self.drop_gun(j, found);
            println!(
                "play: player {by}'s wand wrenched player {who}'s {} from them (carrying one already): it fell",
                names[0]
            );
            self.event(
                "gun_drop",
                at,
                json!({"by": by, "who": who, "kind": names[0]}),
            );
            let news = self.gun_news(j);
            self.event("gun", from, news);
            return true;
        }
        let p = &mut self.players[k];
        if p.slot == 1 && p.gun.is_none() {
            // (the bare hands out: it is put away, as 1 would have it)
            p.arms.slung = Some(found);
        } else {
            p.gun = Some(found);
        }
        let to = p
            .character
            .and_then(|c| self.world.character(c).ok())
            .map_or(from, |c| {
                Vec3::from(c.position()) + Vec3::Y * (HEIGHT - 0.4)
            });
        let (by, who) = (self.players[k].id, self.players[j].id);
        println!("play: player {by}'s wand took player {who}'s {names:?}");
        self.event(
            "gun_steal",
            from,
            json!({"by": by, "who": who, "kinds": names, "from": [from.x, from.y, from.z], "to": [to.x, to.y, to.z]}),
        );
        for x in [k, j] {
            let news = self.gun_news(x);
            self.event("gun", from, news);
        }
        true
    }

    /// The gun player `k` carries falls where they died, with their body (`feet`): beside it on
    /// the left, along the way they faced, its rounds as they were (the wand falls on the right,
    /// `drop_wand`). One gun a player (D-174); where the body is, the gun is.
    pub(crate) fn drop_guns(&mut self, k: usize, feet: Vec3) {
        let p = &mut self.players[k];
        let gun = p.gun.take().or(p.arms.slung.take());
        p.arms.pump_at = 0;
        p.arms.loading = false;
        let yaw = p.input.yaw;
        let Some(gun) = gun else {
            return;
        };
        let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        let at = feet - right * 0.45 + Vec3::Y * 0.3;
        let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(1.5);
        if self.lay_gun(at, rot, gun, true).is_ok()
            && let Some(&(obj, _)) = self.guns.last()
        {
            // (lying about: tidied past `tidy::DROPPED_MOST` or left long, D-159)
            self.note_made(obj, None);
        }
    }

    /// For pictures, `PLAY_GUN_AT=x,z,yaw[,kind]` (yaw in degrees; a rifle unless named): a gun
    /// lying on the ground there from the first step, as one dropped lies (D-115's pictures).
    pub(crate) fn test_gun_at(&mut self) {
        let Ok(v) = std::env::var("PLAY_GUN_AT") else {
            return;
        };
        let parts: Vec<&str> = v.split(',').map(str::trim).collect();
        let num = |i: usize| parts.get(i).and_then(|s| s.parse::<f32>().ok());
        let (Some(x), Some(z)) = (num(0), num(1)) else {
            eprintln!("play: PLAY_GUN_AT is x,z,yaw[,kind], not {v:?}");
            return;
        };
        let yaw = num(2).unwrap_or(0.0).to_radians();
        let kind = parts
            .get(3)
            .and_then(|s| Kind::named(s))
            .unwrap_or(Kind::Rifle);
        let at = Vec3::new(x, self.floor_at(x, z, 2.5) + 0.06, z);
        let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(1.5);
        if let Err(e) = self.lay_gun(at, rot, Gun::full(kind), true) {
            eprintln!("play: PLAY_GUN_AT: {e}");
        }
    }

    /// Where `PLAY_START` starts a player who joins, if it is set.
    pub(crate) fn test_start(&self) -> Option<Vec3> {
        let all = std::env::var("PLAY_START").ok()?;
        // (one spot for each who joins, `;` between, the last for the rest: D-78's two pages)
        let spots: Vec<&str> = all.split(';').collect();
        let v = spots[self.players.len().min(spots.len() - 1)];
        let mut it = v.split(',').map(|s| s.trim().parse::<f32>());
        let (Some(Ok(x)), Some(Ok(z))) = (it.next(), it.next()) else {
            eprintln!("play: PLAY_START is x,z, not {v:?}");
            return None;
        };
        // (from 2.5 m: under a roof, the floor under it)
        Some(Vec3::new(x, self.floor_at(x, z, 2.5) + 0.05, z))
    }

    /// `PLAY_GUNS`: the gun a player who joins carries, in hand (one gun a player, D-174: of a
    /// list, the first).
    pub(crate) fn test_guns(&mut self, k: usize) {
        let Ok(v) = std::env::var("PLAY_GUNS") else {
            return;
        };
        let Some(first) = v.split(',').find_map(|s| Kind::named(s.trim())) else {
            return;
        };
        let p = &mut self.players[k];
        p.gun = Some(Gun::full(first));
        p.arms.slung = None;
        p.slot = 1;
        let at = Vec3::from(self.city.spawn);
        let news = self.gun_news(k);
        self.event("gun", at, news);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A game with one player holding `gun` (in hand, slot 1) and a zombie set down `ahead` m in
    /// front of them (-z), a second on.
    pub(crate) fn armed(gun: Gun, ahead: f32) -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        g.players[0].gun = Some(gun);
        g.players[0].slot = 1;
        let feet = feet(&g);
        g.spawn_zombie(feet - Vec3::Z * ahead, 0.0)
            .expect("a zombie");
        g.players[0].input.yaw = 0.0;
        g.players[0].input.pitch = 0.0;
        for _ in 0..60 {
            g.step();
        }
        g
    }

    pub(crate) fn feet(g: &Game) -> Vec3 {
        g.players[0]
            .character
            .and_then(|c| g.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .expect("the player stands")
    }

    /// The yaw and pitch from player 0's eye to `at`.
    pub(crate) fn look_at(g: &Game, at: Vec3) -> [f32; 2] {
        let d = at - (feet(g) + Vec3::Y * (HEIGHT - 0.18));
        [(-d.x).atan2(-d.z), d.y.atan2(d.with_y(0.0).length())]
    }

    fn heads(g: &Game) -> usize {
        g.events
            .iter()
            .filter(|e| e["k"] == "cut" && e["part"] == "head")
            .count()
    }

    /// D-65: the page sends the look with the click's own kick already in it (0.05 rad up, the
    /// pistol's); the round goes where the sights were at the click, which it sends beside it.
    #[test]
    fn the_round_goes_where_the_sights_were_at_the_click() {
        let shoot = |aimed: bool| {
            let mut g = armed(Gun::pistol(), 6.0);
            let z = g.zombies.len() - 1;
            let head = State::read(&g.world, &g.zombies[z].body).pos[h::HEAD];
            let [yaw, pitch] = look_at(&g, head);
            let input = &mut g.players[0].input;
            input.aim = true;
            input.yaw = yaw;
            input.pitch = pitch + 0.05;
            input.aimed = aimed.then_some([yaw, pitch]);
            input.clicks += 1;
            g.events.clear();
            g.step();
            heads(&g)
        };
        let (with, without) = (shoot(true), shoot(false));
        assert!(
            with == 1 && without == 0,
            "the sights on its head at the click: {with} heads with the click's aim sent, {without} without"
        );
    }

    /// Player 0 put at `at` (on the floor there), still.
    pub(crate) fn put(g: &mut Game, at: Vec3) {
        let cid = g.players[0].character.expect("the player stands");
        // (from 2.5 m: the firing shed's roof is 3 m up)
        let y = g.floor_at(at.x, at.z, 2.5);
        g.world
            .character_mut(cid)
            .expect("a character")
            .set_position(RVec3::new(at.x, y + 0.05, at.z))
            .expect("moved");
        g.players[0].vel = Vec3::ZERO;
    }

    /// A game with one player standing at (x, z) looking along `yaw` (0: -z, -pi/2: +x),
    /// carrying `guns` in hand (one gun a player, D-174: none or one), half a second on.
    pub(crate) fn standing(x: f32, z: f32, yaw: f32, guns: &[Kind]) -> Game {
        assert!(guns.len() <= 1, "one gun a player (D-174)");
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        put(&mut g, Vec3::new(x, 0.0, z));
        if let Some(&kind) = guns.first() {
            g.players[0].gun = Some(Gun::full(kind));
            g.players[0].slot = 1;
        }
        g.players[0].input.yaw = yaw;
        for _ in 0..30 {
            g.step();
        }
        g
    }

    /// One shot down the sights at `at`, the click's aim sent as the page sends it; the gun
    /// made ready for it (a round in, no wait); stepped until its rounds are down (D-198).
    pub(crate) fn shoot_at(g: &mut Game, at: Vec3) {
        click_at(g, at);
        g.land_rounds(60);
    }

    /// `shoot_at`'s shot, one step and no more: its rounds still in the air beyond a tick's way.
    pub(crate) fn click_at(g: &mut Game, at: Vec3) {
        if let Some(gun) = g.players[0].gun.as_mut() {
            gun.ready = true;
            gun.mag = gun.mag.max(1);
        }
        g.players[0].fire_at = 0;
        g.players[0].reload_at = 0;
        g.players[0].arms.pump_at = 0;
        let [yaw, pitch] = look_at(g, at);
        let i = &mut g.players[0].input;
        i.aim = true;
        i.yaw = yaw;
        i.pitch = pitch;
        i.aimed = Some([yaw, pitch]);
        i.clicks += 1;
        g.step();
    }

    fn count(g: &Game, k: &str) -> usize {
        g.events.iter().filter(|e| e["k"] == k).count()
    }

    /// D-66: what one shot of each gun, down the sights from 4 m, does to a zombie struck in
    /// the head, the chest and a thigh: the head comes off at a pistol round's momentum, a
    /// limb at a rifle round's, all of it apart at the shotgun's close up.
    #[test]
    fn what_a_shot_does_to_a_zombie() {
        let mut rows = Vec::new();
        for kind in Kind::ALL {
            for (name, part) in [
                ("head", h::HEAD),
                ("chest", h::CHEST),
                ("thigh", h::THIGH_L),
            ] {
                let mut g = armed(Gun::full(kind), 4.0);
                let z = g.zombies.len() - 1;
                let at = State::read(&g.world, &g.zombies[z].body).pos[part];
                let before = State::read(&g.world, &g.zombies[z].body).vel[h::PELVIS];
                g.events.clear();
                shoot_at(&mut g, at);
                let cuts: Vec<String> = g
                    .events
                    .iter()
                    .filter(|e| e["k"] == "cut")
                    .map(|e| e["part"].as_str().unwrap_or("?").to_string())
                    .collect();
                let gib = count(&g, "gib");
                let after = State::read(&g.world, &g.zombies[z].body).vel[h::PELVIS];
                eprintln!(
                    "ZOMBIE {} at its {name}: off {:?}, apart {gib}, its pelvis's speed changed {:.2} m/s",
                    kind.spec().name,
                    cuts,
                    (after - before).length()
                );
                rows.push((kind, name, cuts, gib));
            }
        }
        let find = |k: Kind, n: &str| rows.iter().find(|r| r.0 == k && r.1 == n).expect("a row");
        assert!(find(Kind::Pistol, "head").2.contains(&"head".to_string()));
        assert!(find(Kind::Pistol, "chest").3 == 0 && find(Kind::Pistol, "thigh").2.is_empty());
        assert!(
            find(Kind::Rifle, "thigh")
                .2
                .contains(&"thigh_l".to_string())
                || !find(Kind::Rifle, "thigh").2.is_empty()
        );
        assert!(find(Kind::Rifle, "chest").3 == 0);
        // (D-84: the shotgun close up tears off the limbs it strikes and no longer takes a
        // zombie apart; at the chest, nothing comes off)
        assert_eq!(
            find(Kind::Shotgun, "chest").3,
            0,
            "the shotgun at 4 m, the chest"
        );
    }

    /// The outdoor range's firing line, in the middle lane, looking down it (+x).
    fn at_the_line(guns: &[Kind]) -> Game {
        let lay = city::range_layout();
        standing(lay.line.x, lay.line.z, -std::f32::consts::FRAC_PI_2, guns)
    }

    /// D-66: how far out one shell takes a zombie apart: five zombies in a fan at each
    /// distance down the middle lane, one shell down the sights at each one's chest.
    #[test]
    #[ignore = "slow: nine games; cargo test shotgun_gibs -- --ignored --nocapture"]
    fn how_far_the_shotgun_gibs() {
        let mut table = Vec::new();
        for d in [2.0f32, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 10.0, 12.0] {
            let mut g = at_the_line(&[Kind::Shotgun]);
            let eye = feet(&g) + Vec3::Y * (HEIGHT - 0.18);
            let first = g.zombies.len();
            for i in 0..5 {
                let a = (i as f32 - 2.0) * 0.35;
                let at = eye.with_y(0.0) + Vec3::new(a.cos(), 0.0, a.sin()) * d;
                g.spawn_zombie(at, 0.0).expect("a zombie");
            }
            for _ in 0..20 {
                g.step();
            }
            g.events.clear();
            let mut struck = Vec::new();
            for z in first..first + 5 {
                let chest = State::read(&g.world, &g.zombies[z].body).pos[h::CHEST];
                let parts: Vec<BodyId> = g.zombies[z].body.parts.clone();
                shoot_at(&mut g, chest);
                let shot = g.events.iter().rev().find(|e| e["k"] == "shot").cloned();
                if std::env::var("GUNS_DEBUG").is_ok() && !g.zombies[z].gibbed {
                    let tos = shot.as_ref().map(|s| s["tos"].clone());
                    eprintln!(
                        "  zombie {z}: chest {chest:.2}, {} parts, the pellets {}",
                        parts.len(),
                        tos.map_or(String::new(), |t| t.to_string())
                    );
                }
                struck.push(g.zombies[z].gibbed);
            }
            let gibbed = struck.iter().filter(|&&b| b).count();
            eprintln!("SHOTGUN at {d} m: {gibbed} of 5 apart");
            table.push((d, gibbed));
        }
        assert!(
            table.iter().take(6).all(|r| r.1 == 5),
            "every zombie apart out to 7 m: {table:?}"
        );
    }

    /// D-66: the shotgun's pellets on the warehouse's flat north wall (as `aim` measures the
    /// pistol, D-65) from 10 and 25 m, five shells each down the sights at one point: how
    /// far they land from it, and across. (The factory's since D-140: the warehouse moved north
    /// and grown, the wall between its north doors.)
    #[test]
    #[ignore = "measures; cargo test shotgun_pattern -- --ignored --nocapture"]
    fn the_shotgun_pattern() {
        let [x0, _, _, z1] = city::generate(1987)
            .outskirts
            .expect("the outskirts")
            .factory;
        for d in [10.0f32, 25.0] {
            let mut g = standing(x0 + 55.0, z1 + d, 0.0, &[Kind::Shotgun]);
            let eye = feet(&g) + Vec3::Y * (HEIGHT - 0.18);
            let aim = Vec3::new(eye.x, eye.y, z1);
            let (mut mean, mut most, mut across, mut on) = (0.0f32, 0.0f32, 0.0f32, 0usize);
            let start = feet(&g);
            for _ in 0..5 {
                // (back where it stood: each shell shoves you back)
                put(&mut g, start);
                for _ in 0..10 {
                    g.step();
                }
                g.events.clear();
                shoot_at(&mut g, aim);
                let shot = g.events.iter().find(|e| e["k"] == "shot").expect("a shot");
                // (where the pellets ended: the instant shot's `tos`, or a flown one's impacts,
                // D-198)
                let ends: Vec<Value> = if shot.get("tos").is_some() {
                    shot["tos"].as_array().expect("pellets").clone()
                } else {
                    g.events
                        .iter()
                        .filter(|e| e["k"] == "impact")
                        .flat_map(|e| e["ends"].as_array().cloned().unwrap_or_default())
                        .collect()
                };
                let tos: Vec<Vec3> = ends
                    .iter()
                    .map(|t| {
                        Vec3::new(
                            t[0].as_f64().unwrap() as f32,
                            t[1].as_f64().unwrap() as f32,
                            t[2].as_f64().unwrap() as f32,
                        )
                    })
                    .collect();
                for t in &tos {
                    if (t.z + 186.0).abs() < 0.05 {
                        on += 1;
                    }
                    let r = (*t - aim).with_z(0.0).length();
                    mean += r / (5.0 * tos.len() as f32);
                    most = most.max(r);
                }
                for a in &tos {
                    for b in &tos {
                        across = across.max((*a - *b).with_z(0.0).length());
                    }
                }
            }
            eprintln!(
                "PATTERN at {d} m: pellets {mean:.3} m from the point on average, {most:.3} m at most, {across:.3} m across the widest shell; {on} of 60 on the wall"
            );
            assert!(on == 60 && most <= d * SHOTGUN.cone * 1.01);
        }
    }

    /// D-66: each gun's kick on you, standing down the sights and in the air (what the rounds
    /// carry, over your mass), how fast it fires as fast as you can click (the shotgun with R
    /// between), and your pace with each in hand against your empty hands.
    #[test]
    #[ignore = "measures; cargo test gun_in_hand -- --ignored --nocapture"]
    fn each_gun_in_hand() {
        // the pace: walking and with run held, 3 s across the range's lanes before the line
        for kind in [
            None,
            Some(Kind::Pistol),
            Some(Kind::Rifle),
            Some(Kind::Shotgun),
        ] {
            let mut speeds = Vec::new();
            for (run, aim) in [(false, false), (true, false), (false, true)] {
                let mut g = standing(
                    149.0,
                    59.0,
                    std::f32::consts::PI,
                    &kind.map_or(vec![], |k| vec![k]),
                );
                g.players[0].input.f = 1.0;
                g.players[0].input.run = run;
                g.players[0].input.aim = aim;
                let mut at = feet(&g);
                let mut v = 0.0;
                for t in 0..180 {
                    g.step();
                    if t >= 120 {
                        let now = feet(&g);
                        v += (now - at).with_y(0.0).length() / DT / 60.0;
                        at = now;
                    } else {
                        at = feet(&g);
                    }
                }
                speeds.push(v);
            }
            eprintln!(
                "PACE {}: walking {:.2} m/s, run held {:.2} m/s, down the sights {:.2} m/s",
                kind.map_or("hands", |k| k.spec().name),
                speeds[0],
                speeds[1],
                speeds[2]
            );
        }
        for kind in Kind::ALL {
            // the shove standing: how far back, how fast at most
            let mut g = at_the_line(&[kind]);
            let start = feet(&g);
            let ahead = start + Vec3::new(20.0, 1.6, 0.0);
            shoot_at(&mut g, ahead);
            let mut fastest = g.players[0].vel.with_y(0.0).length();
            for _ in 0..60 {
                g.step();
                fastest = fastest.max(g.players[0].vel.with_y(0.0).length());
            }
            let back = (feet(&g) - start).with_y(0.0).length();
            // in the air: the speed it gives you
            let mut g = at_the_line(&[kind]);
            g.players[0].input.jump += 1;
            g.step();
            for _ in 0..8 {
                g.step();
            }
            let before = g.players[0].vel;
            let ahead = feet(&g) + Vec3::new(20.0, 1.6, 0.0);
            shoot_at(&mut g, ahead);
            let air = (g.players[0].vel - before).with_y(0.0).length();
            // as fast as you can click for 3 s (the shotgun pumped, the rifle's bolt worked between)
            let mut g = at_the_line(&[kind]);
            g.players[0].input.yaw = -std::f32::consts::FRAC_PI_2;
            g.players[0].input.aimed = None;
            // (down the sights: the rifle fires no other way, D-106)
            g.players[0].input.aim = true;
            let mut shots = Vec::new();
            for t in 0..180 {
                let p = &mut g.players[0];
                let gun = p.gun.expect("a gun");
                if kind.spec().cycle > 0 && !gun.ready {
                    if t % 2 == 0 {
                        p.input.reloads += 1;
                    }
                } else {
                    p.input.clicks += 1;
                }
                g.events.clear();
                g.step();
                if count(&g, "shot") > 0 {
                    shots.push(t);
                }
            }
            let least = shots.windows(2).map(|w| w[1] - w[0]).min().unwrap_or(0);
            eprintln!(
                "KICK {}: standing, pushed back {:.3} m, at most {:.2} m/s; in the air, {:.2} m/s; clicking as fast as it fires: {} shots in 3 s (the magazine {}), {} ticks apart at least ({:.2} a second)",
                kind.spec().name,
                back,
                fastest,
                air,
                shots.len(),
                kind.spec().mag,
                least,
                60.0 / least.max(1) as f32
            );
        }
    }

    /// D-66: the range's steel and paper struck from the line, a lane at a time (the outdoor
    /// line, then the indoor booths): how far a gong swings, a popper going down and being
    /// raised again, the paper holed; and a crate struck by each gun.
    #[test]
    #[ignore = "measures; cargo test range_targets -- --ignored --nocapture"]
    fn the_range_targets_struck() {
        let lay = city::range_layout();
        let mut g = at_the_line(&[Kind::Pistol]);
        // (one gun a player, D-174: each handed over in turn, not changed by 1)
        let hold = |g: &mut Game, kind: Kind| {
            if g.players[0].gun.map(|g| g.kind) != Some(kind) {
                g.players[0].gun = Some(Gun::full(kind));
                for _ in 0..30 {
                    g.step();
                }
            }
        };
        for i in 0..g.range.plates.len() {
            // (the movers and the one that pops up: `the_moving_targets_move`)
            if matches!(
                g.range.plates[i].mount,
                city::Mount::Slides { .. } | city::Mount::PopsUp
            ) {
                continue;
            }
            let body = g.range.plates[i].body;
            let at = pose(&g.world, body).expect("a plate").0;
            let indoor = at.z > city::RANGE_HALL[1];
            let line = if indoor { lay.booth.x } else { lay.line.x };
            put(&mut g, Vec3::new(line, 0.0, at.z));
            for _ in 0..20 {
                g.step();
            }
            for kind in [Kind::Pistol, Kind::Rifle] {
                hold(&mut g, kind);
                let angle = |g: &Game| g.plate_angle(i);
                g.events.clear();
                shoot_at(&mut g, at);
                let rung = count(&g, "ring");
                let mut most = 0.0f32;
                let mut fell = None;
                for t in 0..120 {
                    g.step();
                    most = most.max(angle(&g).abs());
                    if fell.is_none() && g.range.plates[i].down.is_some() {
                        fell = Some(t);
                    }
                }
                let mut up = None;
                if fell.is_some() {
                    for t in 0..900 {
                        g.step();
                        if g.range.plates[i].down.is_none() {
                            up = Some(t + 120);
                            break;
                        }
                    }
                }
                eprintln!(
                    "PLATE {i} ({} at {:.0} m{}, {:.1} kg) by the {}: rang {rung}, swung {:.2} rad at most{}{}",
                    if g.range.plates[i].hangs() {
                        "gong"
                    } else {
                        "popper"
                    },
                    at.x - line,
                    if indoor { ", indoors" } else { "" },
                    g.world
                        .body(body)
                        .ok()
                        .and_then(|b| b.mass())
                        .unwrap_or(0.0),
                    kind.spec().name,
                    most,
                    fell.map_or(String::new(), |t| format!(
                        ", down {:.2} s after",
                        t as f32 * DT
                    )),
                    up.map_or(String::new(), |t| format!(
                        ", up again {:.2} s after",
                        t as f32 * DT
                    )),
                );
                // (back at rest before the next)
                for _ in 0..240 {
                    g.step();
                }
            }
        }
        // the paper: three pistol rounds at each
        hold(&mut g, Kind::Pistol);
        for p in &lay.papers {
            let indoor = p.at.z > city::RANGE_HALL[1];
            let line = if indoor { lay.booth.x } else { lay.line.x };
            put(&mut g, Vec3::new(line, 0.0, p.at.z));
            for _ in 0..20 {
                g.step();
            }
            g.events.clear();
            for k in 0..3 {
                shoot_at(
                    &mut g,
                    p.at + Vec3::new(0.0, 0.05 * k as f32, 0.04 * k as f32),
                );
            }
            eprintln!(
                "PAPER at {:.0} m{}: 3 rounds, {} holes",
                p.at.x - line,
                if indoor { ", indoors" } else { "" },
                count(&g, "hole")
            );
        }
        // a crate (a metre on a side, 30 kg, as the town's) 5 m down the middle lane
        for kind in Kind::ALL {
            let mut g = at_the_line(&[kind]);
            let at = Vec3::new(lay.line.x + 6.0, 0.5, lay.line.z);
            let body = g
                .world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(0.5, 0.5, 0.5)).expect("a box"),
                    &BodySettings::new_dynamic()
                        .position(v3(at))
                        .mass(30.0)
                        .friction(0.8)
                        .motion_quality(MotionQuality::LinearCast),
                )
                .expect("a crate");
            for _ in 0..30 {
                g.step();
            }
            shoot_at(&mut g, at + Vec3::Y * 0.2);
            let v = g
                .world
                .body(body)
                .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
            let w = g
                .world
                .body(body)
                .map_or(Vec3::ZERO, |b| Vec3::from(b.angular_velocity()));
            eprintln!(
                "CRATE by the {}: {:.2} m/s, turning {:.2} rad/s",
                kind.spec().name,
                v.length(),
                w.length()
            );
        }
    }

    /// D-66's rack, one gun a player (D-174): E at the rack takes a gun into your hand; E at
    /// another swaps it, yours falling where you stand, a real body, its rounds as they were; 1
    /// goes between the gun and the hands; 20 s on the rack has all three again; a gun taken
    /// from it keeps its own rounds (none go to the one you carried); dead, your one gun falls.
    #[test]
    fn the_rack_gives_three_guns_and_more_come() {
        let lay = city::range_layout();
        let mut g = standing(141.8, 85.9, std::f32::consts::FRAC_PI_2, &[]);
        let on_rack = |g: &Game, kind: Kind| -> Option<usize> {
            g.guns.iter().position(|(o, gun)| {
                gun.kind == kind
                    && g.objs[*o]
                        .body
                        .and_then(|b| pose(&g.world, b))
                        .is_some_and(|(p, _)| lay.rack.iter().any(|r| r.0.distance(p) < 0.3))
            })
        };
        let racked = |g: &Game| {
            Kind::ALL
                .iter()
                .filter(|&&k| on_rack(g, k).is_some())
                .count()
        };
        assert_eq!(racked(&g), 3, "three on the rack");
        // (E looking at the rack's gun of `kind`: what E would use there, and what was taken)
        let take = |g: &mut Game, kind: Kind| {
            let i = on_rack(g, kind).expect("on the rack");
            let o = g.guns[i].0;
            let at = pose(&g.world, g.objs[o].body.unwrap()).unwrap().0;
            g.look_at(0, at);
            let offered = matches!(g.usable(0), Some(crate::usable::Use::Gun(j)) if j == i);
            g.players[0].input.act += 1;
            g.step();
            offered
        };
        let start = feet(&g);
        // (each gun lying off the rack: its kind, its rounds, where, at rest or not)
        let lying = |g: &Game| -> Vec<(Kind, u32, u32, Vec3, bool)> {
            g.guns
                .iter()
                .filter_map(|(o, gun)| {
                    let b = g.objs[*o].body?;
                    let (p, _) = pose(&g.world, b)?;
                    let still = g.world.body(b).is_ok_and(|b| {
                        b.motion_type() == MotionType::Dynamic
                            && Vec3::from(b.linear_velocity()).length() < 0.05
                    });
                    (p.distance(start) < 3.0 && !lay.rack.iter().any(|r| r.0.distance(p) < 0.3))
                        .then_some((gun.kind, gun.rounds(), gun.spare, p, still))
                })
                .collect()
        };
        let mut rows = Vec::new();
        for kind in [Kind::Rifle, Kind::Shotgun, Kind::Pistol] {
            let offered = take(&mut g, kind);
            for _ in 0..120 {
                g.step();
            }
            let held = g.players[0].gun.map(|g| g.kind);
            rows.push((kind, offered, held, lying(&g)));
        }
        let floor = start.y;
        for (kind, offered, held, lies) in &rows {
            eprintln!(
                "RACK: E at the {}: offered {offered}, now in hand {held:?}; lying by you: {:?}",
                kind.spec().name,
                lies.iter()
                    .map(|l| format!(
                        "{} ({} in it, {} spare) {:.2} m off your feet, {:.2} m up, still {}",
                        l.0.spec().name,
                        l.1,
                        l.2,
                        l.3.with_y(0.0).distance(start.with_y(0.0)),
                        l.3.y - floor,
                        l.4
                    ))
                    .collect::<Vec<_>>()
            );
        }
        assert!(
            rows.iter().all(|r| r.1 && r.2 == Some(r.0)),
            "each taken into the hand"
        );
        assert!(rows[0].3.is_empty(), "nothing dropped carrying nothing");
        let kinds = |l: &[(Kind, u32, u32, Vec3, bool)]| l.iter().map(|l| l.0).collect::<Vec<_>>();
        assert_eq!(
            kinds(&rows[1].3),
            vec![Kind::Rifle],
            "the rifle let fall for the shotgun"
        );
        assert_eq!(kinds(&rows[2].3), vec![Kind::Rifle, Kind::Shotgun]);
        assert!(g.players[0].arms.slung.is_none() && racked(&g) == 0);
        for l in &rows[2].3 {
            let full = Gun::full(l.0);
            assert!(l.4, "a real body come to rest: {l:?}");
            assert!(l.3.y - floor < 0.15, "on the floor: {l:?}");
            assert_eq!(
                (l.1, l.2),
                (full.rounds(), full.spare),
                "its rounds as they were"
            );
        }
        // (1 between the gun and the hands, D-172)
        let mut round = Vec::new();
        for _ in 0..3 {
            g.players[0].input.swaps += 1;
            g.step();
            round.push((
                g.players[0].gun.map(|g| g.kind),
                g.players[0].arms.slung.map(|g| g.kind),
            ));
        }
        eprintln!("RACK: 1 three times: {round:?}");
        assert_eq!(
            round,
            vec![
                (None, Some(Kind::Pistol)),
                (Some(Kind::Pistol), None),
                (None, Some(Kind::Pistol))
            ]
        );
        for _ in 0..((GUN_AGAIN + 1.0) / DT) as usize {
            g.step();
        }
        assert_eq!(racked(&g), 3, "all three back on the rack");
        // (a fresh rifle from the rack keeps its own rounds; the pistol put away falls, with its own)
        let mine = g.players[0].carried_gun().expect("the pistol");
        let before = lying(&g).len();
        assert!(take(&mut g, Kind::Rifle));
        for _ in 0..120 {
            g.step();
        }
        let rifle = g.players[0].gun.expect("the rifle");
        let now = lying(&g);
        eprintln!(
            "RACK: the pistol put away swapped for a rifle: in hand {} in it, {} spare; lying by you now {}",
            rifle.rounds(),
            rifle.spare,
            now.len()
        );
        assert_eq!((rifle.rounds(), rifle.spare), (RIFLE.mag, RIFLE.spare));
        assert_eq!(now.len(), before + 1);
        assert!(
            now.iter()
                .any(|l| l.0 == Kind::Pistol && l.1 == mine.rounds())
        );
        let guns = g.guns.len();
        let feet = feet(&g);
        g.drop_guns(0, feet);
        assert_eq!(g.guns.len(), guns + 1, "dead, your one gun falls");
        assert!(g.players[0].carried_gun().is_none());
    }

    /// Player 0 put on lane `i`'s stand, looking down it, a moment on.
    fn on_lane(g: &mut Game, i: usize) {
        let l = g.range.lanes[i].clone();
        let at = Vec3::new(
            (l.stand[0] + l.stand[2]) / 2.0 + 0.6,
            0.0,
            (l.stand[1] + l.stand[3]) / 2.0,
        );
        put(g, at);
        g.players[0].input.yaw = -std::f32::consts::FRAC_PI_2;
        for _ in 0..20 {
            g.step();
        }
    }

    /// D-70: a lane counts the shots of whoever stands on it: in booth 1 (paper at 5 m), three
    /// pistol rounds at the bullseye's middle, one 9 cm off it, one off the paper: five shots,
    /// four hits, the rings and the score as the paper has them, the group; E at the board clears
    /// it; stepping off and on again starts it again; a round on a lane's steel is a hit.
    #[test]
    fn a_lane_counts_its_shooting() {
        let mut g = standing(146.1, 70.5, 0.0, &[Kind::Pistol]);
        let booth = g
            .range
            .lanes
            .iter()
            .position(|l| l.name == "booth 1")
            .expect("booth 1");
        on_lane(&mut g, booth);
        let paper = g
            .range
            .papers
            .iter()
            .find(|p| p.lane == booth)
            .cloned()
            .expect("its paper");
        let off = paper.at + Vec3::new(0.0, 0.09, 0.0);
        for at in [
            paper.at,
            paper.at + Vec3::new(0.0, 0.004, 0.0),
            paper.at + Vec3::new(0.0, 0.0, -0.004),
            off,
            paper.at + Vec3::new(0.0, 0.0, 0.6),
        ] {
            shoot_at(&mut g, at);
            for _ in 0..10 {
                g.step();
            }
        }
        let c = g.range.counts[booth].clone();
        let ring = paper.ring(off);
        eprintln!(
            "LANE booth 1: {} shots, {} hits, score {}, rings 10..0 {:?}, last {:?}, group {:?} m (the one 9 cm off: ring {ring})",
            c.shots,
            c.hits,
            c.score,
            (0..=10).rev().map(|r| c.rings[r]).collect::<Vec<_>>(),
            c.last,
            c.group()
        );
        assert_eq!((c.shots, c.hits), (5, 4));
        assert_eq!(c.rings[10], 3);
        assert_eq!(c.score, 30 + ring);
        assert!(
            c.group().is_some_and(|g| (g - 0.09).abs() < 0.01),
            "{:?}",
            c.group()
        );
        // E looking at its board (D-115)
        let board = g.range.lanes[booth].board;
        g.look_at(0, board);
        g.players[0].input.act += 1;
        g.step();
        let c = &g.range.counts[booth];
        assert!(c.shots == 0 && c.hits == 0 && c.score == 0, "cleared");
        assert!(g.events.iter().any(|e| e["k"] == "lane_clear"));
        // a shot, off the lane and back on: from nothing again
        shoot_at(&mut g, paper.at);
        assert_eq!(g.range.counts[booth].shots, 1);
        put(&mut g, Vec3::new(143.0, 0.0, 101.0));
        for _ in 0..12 {
            g.step();
        }
        on_lane(&mut g, booth);
        assert_eq!(
            g.range.counts[booth].shots, 0,
            "stepping on again starts it again"
        );
        // steel: lane 2 (25 m), a round on a gong is a hit
        let lane2 = 1;
        on_lane(&mut g, lane2);
        let gong = (0..g.range.plates.len())
            .find(|&i| g.range.plates[i].lane == lane2 && g.range.plates[i].hangs())
            .expect("a gong");
        let at = pose(&g.world, g.range.plates[gong].body).expect("a gong").0;
        shoot_at(&mut g, at);
        // (a round that flies is there a few ticks on, D-198)
        g.land_rounds(60);
        let c = &g.range.counts[lane2];
        assert_eq!((c.shots, c.hits, c.steel), (1, 1, 1));
    }

    /// D-70: the movers slide across their lanes, back and forth, and a round on one is a hit;
    /// the one in the hall pops up and lies down by turns.
    #[test]
    fn the_moving_targets_move() {
        let mut g = standing(146.1, 70.5, 0.0, &[Kind::Rifle]);
        let movers: Vec<usize> = (0..g.range.plates.len())
            .filter(|&i| matches!(g.range.plates[i].mount, city::Mount::Slides { .. }))
            .collect();
        let pop = (0..g.range.plates.len())
            .find(|&i| g.range.plates[i].mount == city::Mount::PopsUp)
            .expect("one that pops up");
        // (along its rail: the least, the most, the fastest, times it turned back)
        let mut span = vec![(f32::MAX, f32::MIN, 0.0f32, 0u32); movers.len()];
        let mut last: Vec<(f32, f32)> = vec![(0.0, 0.0); movers.len()];
        let (mut ups, mut downs, mut state) = (0u32, 0u32, None::<bool>);
        for t in 0..600 {
            g.step();
            for (j, &i) in movers.iter().enumerate() {
                let x = g.plate_angle(i);
                let v = (x - last[j].0) / DT;
                if t > 0 {
                    span[j].0 = span[j].0.min(x);
                    span[j].1 = span[j].1.max(x);
                    span[j].2 = span[j].2.max(v.abs());
                    if t > 1 && v * last[j].1 < 0.0 && v.abs() > 0.2 {
                        span[j].3 += 1;
                    }
                }
                last[j] = (x, if v.abs() > 0.2 { v } else { last[j].1 });
            }
            let a = g.plate_angle(pop);
            let now = if a < 0.1 {
                Some(true)
            } else if a > 1.3 {
                Some(false)
            } else {
                None
            };
            if now.is_some() && now != state {
                match now {
                    Some(true) => ups += 1,
                    _ => downs += 1,
                }
                state = now;
            }
        }
        for (j, &i) in movers.iter().enumerate() {
            let lane = &g.range.lanes[g.range.plates[i].lane];
            eprintln!(
                "MOVER {} ({} m): from {:.2} to {:.2} m along its rail in 10 s, {:.2} m/s at most, turned back {} times",
                lane.name, lane.dist, span[j].0, span[j].1, span[j].2, span[j].3
            );
            assert!(span[j].0 < -1.6 && span[j].1 > 1.6, "across its lane");
        }
        eprintln!("POP: up {ups} times, laid down {downs} times in 10 s");
        assert!(ups >= 2 && downs >= 2);
        // a round on the 25 m mover from its lane is a hit (aimed where it will be a tick on)
        let i = movers[0];
        let lane = g.range.plates[i].lane;
        on_lane(&mut g, lane);
        let at = pose(&g.world, g.range.plates[i].body).expect("a mover").0;
        let v = g
            .world
            .body(g.range.plates[i].body)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        // (a round that flies is led by where the mover will be when it gets there, D-198)
        let eye = g.hand_eye(0).expect("an eye");
        let lead = if g.flying() {
            eye.distance(at) / PISTOL.speed
        } else {
            0.0
        };
        shoot_at(&mut g, at + Vec3::new(0.0, 0.5, 0.0) + v * (DT + lead));
        g.land_rounds(60);
        let c = &g.range.counts[lane];
        eprintln!("MOVER struck: {} shots, {} hits", c.shots, c.hits);
        assert_eq!((c.shots, c.hits), (1, 1));
    }

    /// D-70: the rifle's bolt is worked by hand after each shot (R), the shotgun pumped: a click
    /// before then is dry. How long each takes.
    #[test]
    fn the_rifle_is_a_bolt_action() {
        for kind in [Kind::Rifle, Kind::Shotgun] {
            let mut g = at_the_line(&[kind]);
            let ahead = feet(&g) + Vec3::new(20.0, 1.6, 0.0);
            shoot_at(&mut g, ahead);
            assert!(!g.players[0].gun.expect("a gun").ready);
            for _ in 0..20 {
                g.step();
            }
            g.events.clear();
            g.players[0].input.clicks += 1;
            g.step();
            let dry = count(&g, "dry");
            g.players[0].input.reloads += 1;
            g.step();
            let word = if kind == Kind::Rifle { "bolt" } else { "pump" };
            let worked = g.events.iter().any(|e| e["k"] == word);
            // (from the tick R was read)
            let mut ticks = 0;
            while !g.players[0].gun.expect("a gun").ready && ticks < 200 {
                g.step();
                ticks += 1;
            }
            // (the shotgun: a shell into its tube, R held (D-195), from the shell started to in)
            let mut shell = 0;
            if kind == Kind::Shotgun {
                g.players[0].input.reloads += 1;
                g.players[0].input.rh = true;
                g.events.clear();
                g.step();
                let mut held = 0;
                while count(&g, "load") == 0 && held < 200 {
                    g.events.clear();
                    g.step();
                    held += 1;
                }
                while !g.events.iter().any(|e| e["k"] == "loaded") && shell < 200 {
                    g.events.clear();
                    g.step();
                    shell += 1;
                }
                g.players[0].input.rh = false;
                assert_eq!(held, HOLD_TICKS as usize, "R held before the shell starts");
            }
            eprintln!(
                "ACTION {}: a click before it is worked: {dry} dry; R worked it in {:.2} s{}",
                kind.spec().name,
                ticks as f32 * DT,
                if shell > 0 {
                    format!("; a shell in {:.2} s", shell as f32 * DT)
                } else {
                    String::new()
                }
            );
            assert!(dry == 1 && worked && ticks == kind.spec().cycle as usize);
            assert!(kind != Kind::Shotgun || shell == SHOTGUN.reload as usize);
        }
    }

    /// The gun in hand set to `mag` in its magazine or tube, its chamber live (a case in it none),
    /// rounds not endless (D-195's tests count the spares too).
    fn loaded_with(kind: Kind, mag: u32) -> Game {
        let mut g = at_the_line(&[kind]);
        g.settings
            .set_for_test(crate::settings::K::EndlessAmmo, 0.0);
        if let Some(gun) = g.players[0].gun.as_mut() {
            gun.mag = mag;
            gun.ready = true;
            gun.spent = false;
        }
        for _ in 0..5 {
            g.step();
        }
        g
    }

    /// R pressed (and held, `hold`) this tick.
    fn press_r(g: &mut Game, hold: bool) {
        g.players[0].input.reloads += 1;
        g.players[0].input.rh = hold;
    }

    fn gun_now(g: &Game) -> (u32, u32, bool, bool) {
        let gun = g.players[0].gun.expect("a gun");
        (gun.mag, gun.spare, gun.ready, gun.spent)
    }

    /// D-195: R held until the reload is done fills each gun: the pistol's and the rifle's
    /// magazines changed, the shotgun's shells fed one at a time until it holds seven. How long
    /// from the press, and when the reload started (after `HOLD_TICKS` held).
    #[test]
    fn holding_r_to_the_end_reloads() {
        for (kind, mag) in [(Kind::Pistol, 2), (Kind::Rifle, 1), (Kind::Shotgun, 1)] {
            let mut g = loaded_with(kind, mag);
            let before = g.players[0].gun.expect("a gun").rounds();
            let spare = g.players[0].gun.expect("a gun").spare;
            press_r(&mut g, true);
            let (mut started, mut ticks, mut shells) = (None, 0u64, 0);
            loop {
                g.events.clear();
                g.step();
                ticks += 1;
                if started.is_none() && count(&g, "reload") + count(&g, "load") > 0 {
                    started = Some(ticks);
                }
                shells += count(&g, "loaded");
                let p = &g.players[0];
                let gun = p.gun.expect("a gun");
                let idle = p.reload_at == 0 && p.arms.pump_at == 0 && !p.arms.loading;
                if (idle && gun.rounds() == 7) || ticks > 600 {
                    break;
                }
            }
            g.players[0].input.rh = false;
            let gun = g.players[0].gun.expect("a gun");
            // (counted from the tick the press was read)
            let (start, ticks) = (started.unwrap_or(1) - 1, ticks - 1);
            eprintln!(
                "HELD {}: {before} in it; R held, the reload started {:.2} s after the press, \
                 full ({} in all, {} in the magazine or tube, chambered {}) {:.2} s after it; \
                 shells fed one at a time {shells}; spares {spare} to {}",
                kind.spec().name,
                start as f32 * DT,
                gun.rounds(),
                gun.mag,
                gun.ready && kind.spec().cycle > 0,
                ticks as f32 * DT,
                gun.spare
            );
            assert_eq!(gun.rounds(), 7, "{}", kind.spec().name);
            assert_eq!(start, HOLD_TICKS, "{}", kind.spec().name);
            // (the pistol's rounds are without end, D-24: it spends no spares)
            let spent = if kind.spec().endless { 0 } else { 7 - before };
            assert_eq!(spare - gun.spare, spent);
            let want = if kind == Kind::Shotgun {
                HOLD_TICKS + (7 - before) as u64 * SHOTGUN.reload
            } else {
                HOLD_TICKS + kind.spec().reload
            };
            assert_eq!(ticks, want, "{}", kind.spec().name);
        }
    }

    /// D-195: let go of R half way through a magazine change and it is cancelled, the gun as it
    /// was (its magazine, its spares, its chamber), nothing gained, and others see the hands go
    /// back the way they came (the act run back to its start); held again from nothing, it starts
    /// again from the beginning.
    #[test]
    fn letting_go_of_r_at_half_cancels_the_reload() {
        for (kind, mag) in [(Kind::Pistol, 2), (Kind::Rifle, 3)] {
            let mut g = loaded_with(kind, mag);
            let before = gun_now(&g);
            press_r(&mut g, true);
            let mut ticks = 0;
            while g.players[0].reload_at == 0 && ticks < 100 {
                g.step();
                ticks += 1;
            }
            let half = kind.spec().reload / 2;
            for _ in 0..half {
                g.step();
            }
            let (_, held) = g.hands_now(0);
            g.players[0].input.rh = false;
            g.events.clear();
            g.step();
            let cancelled = g
                .events
                .iter()
                .find(|e| e["k"] == "unreload")
                .map(|e| e["q"].as_f64().unwrap_or(0.0));
            let after_let_go = gun_now(&g);
            // (the hands going back: the phase each tick until they rest)
            let mut phases = vec![g.hands_now(0).1];
            let mut back = 0;
            while phases.last().is_some_and(|s| s.act & 15 == arms::RELOAD) && back < 200 {
                g.events.clear();
                g.step();
                back += 1;
                phases.push(g.hands_now(0).1);
            }
            let falling = phases
                .windows(2)
                .all(|w| w[1].act & 15 != arms::RELOAD || w[1].phase <= w[0].phase);
            // (left alone 5 s more: nothing comes of it)
            let mut more = 0;
            for _ in 0..300 {
                g.events.clear();
                g.step();
                more += count(&g, "reload") + count(&g, "reloaded");
            }
            let later = gun_now(&g);
            eprintln!(
                "LET GO {}: {:?} (magazine, spares, chambered, a case in it) before; R held, let go \
                 {:.2} s into the {:.2} s change (phase {} of 255 in the hands, the server's {:?}): \
                 {:?} after, the hands back at rest in {:.2} s, the phase falling each tick {falling}; \
                 {more} reloads in the 5 s after, {:?} then",
                kind.spec().name,
                before,
                half as f32 * DT,
                kind.spec().reload as f32 * DT,
                held.phase,
                cancelled,
                after_let_go,
                back as f32 * DT,
                later
            );
            assert!(held.act & 15 == arms::RELOAD);
            assert!(cancelled.is_some_and(|q| (q - 0.5).abs() < 0.02));
            assert_eq!(before, after_let_go);
            assert_eq!(before, later);
            assert!(falling && more == 0);
            assert_eq!(back as f32, (half as f32 * UNDO_SHARE).round());
            // held again from nothing: the whole change, then full
            press_r(&mut g, true);
            for _ in 0..HOLD_TICKS + kind.spec().reload + 1 {
                g.step();
            }
            g.players[0].input.rh = false;
            assert_eq!(g.players[0].gun.expect("a gun").rounds(), 7);
        }
    }

    /// D-195: holding R feeds the shotgun shells one at a time; let go part way through the
    /// fourth and the three already in stay, the one in hand is not loaded.
    #[test]
    fn the_shotgun_fed_shell_by_shell_and_let_go() {
        let mut g = loaded_with(Kind::Shotgun, 0);
        let before = gun_now(&g);
        press_r(&mut g, true);
        let mut at = Vec::new();
        let mut ticks = 0;
        while at.len() < 3 && ticks < 400 {
            g.events.clear();
            g.step();
            ticks += 1;
            if count(&g, "loaded") > 0 {
                at.push((ticks - 1, g.players[0].gun.expect("a gun").mag));
            }
        }
        for _ in 0..SHOTGUN.reload / 2 {
            g.step();
        }
        g.players[0].input.rh = false;
        g.events.clear();
        g.step();
        let cancelled = count(&g, "unreload");
        let after = gun_now(&g);
        let mut more = 0;
        for _ in 0..200 {
            g.events.clear();
            g.step();
            more += count(&g, "loaded") + count(&g, "load");
        }
        let later = gun_now(&g);
        eprintln!(
            "SHELLS: {before:?} (tube, spares, chambered, hull) before; R held: in at {:?} (ticks from \
             the press read, in the tube); let go half through the fourth: {cancelled} cancelled, {after:?} after, \
             {more} more shells in 3.3 s, {later:?} then",
            at
        );
        assert_eq!(
            at.iter().map(|a| a.1).collect::<Vec<_>>(),
            vec![1, 2, 3],
            "one at a time"
        );
        // (from the tick the press was read)
        assert_eq!(at[0].0, HOLD_TICKS + SHOTGUN.reload);
        assert!(at.windows(2).all(|w| w[1].0 - w[0].0 == SHOTGUN.reload));
        assert_eq!(cancelled, 1);
        assert_eq!(after, (3, before.1 - 3, true, false));
        assert_eq!((more, later), (0, after));
    }

    /// D-195: a tap of R (a press let go 83 ms later) still works the rifle's bolt and the
    /// shotgun's pump after a shot, and never starts a reload: not on those, nor on any gun with
    /// its chamber live and room in it, the pistol's included.
    #[test]
    fn a_tap_works_the_action_and_starts_no_reload() {
        fn tap(g: &mut Game) -> Vec<String> {
            press_r(g, true);
            let mut seen = Vec::new();
            for t in 0..300 {
                if t == 5 {
                    g.players[0].input.rh = false;
                }
                g.events.clear();
                g.step();
                for e in &g.events {
                    if let Some(k) = e["k"].as_str()
                        && [
                            "reload", "load", "loaded", "reloaded", "bolt", "pump", "unreload",
                        ]
                        .contains(&k)
                    {
                        seen.push(k.to_string());
                    }
                }
            }
            seen
        }
        for kind in [Kind::Rifle, Kind::Shotgun] {
            let mut g = loaded_with(kind, 4);
            g.players[0].input.aim = true;
            let ahead = feet(&g) + Vec3::new(20.0, 1.6, 0.0);
            shoot_at(&mut g, ahead);
            let shot = gun_now(&g);
            let seen = tap(&mut g);
            let after = gun_now(&g);
            eprintln!(
                "TAP {} after a shot: {shot:?} (magazine, spares, chambered, a case in it), \
                 then {seen:?}, {after:?}",
                kind.spec().name
            );
            let word = if kind == Kind::Rifle { "bolt" } else { "pump" };
            assert_eq!(seen, vec![word.to_string()]);
            assert_eq!(after, (3, shot.1, true, false));
        }
        for kind in Kind::ALL {
            let mut g = loaded_with(kind, 3);
            let before = gun_now(&g);
            let seen = tap(&mut g);
            let after = gun_now(&g);
            eprintln!(
                "TAP {} with room and its chamber live: {before:?}, then {seen:?}, {after:?}",
                kind.spec().name
            );
            assert!(seen.is_empty() && before == after);
        }
    }

    /// D-91's addition: the rifle's laser, as the snapshot's last section, ends where a round
    /// fired along it strikes, at the range's targets down each lane; a pistol in hand has none,
    /// nor a rifle from the hip (D-106: "only a laser when scope active").
    #[test]
    fn the_rifles_laser_ends_where_its_round_strikes() {
        let lay = city::range_layout();
        let mut worst = 0.0f32;
        let mut seen = Vec::new();
        for far in [10.0f32, 25.0, 100.0] {
            let mut g = at_the_line(&[Kind::Rifle]);
            // (a point on the berm's face or a target down the middle lane)
            let at = feet(&g) + Vec3::new(far, 1.2, 0.0);
            let [yaw, pitch] = look_at(&g, at);
            g.players[0].input.yaw = yaw;
            g.players[0].input.pitch = pitch;
            g.players[0].input.aim = true;
            for _ in 0..5 {
                g.step();
            }
            let snap = g.snapshot(true);
            let n = crate::robot::before_robots(&snap);
            let len = u16::from_le_bytes([snap[n - 2], snap[n - 1]]) as usize;
            let o = n - 2 - len;
            assert_eq!(snap[o], 1, "one laser");
            let f = |o: usize| f32::from_le_bytes(snap[o..o + 4].try_into().unwrap());
            let (hit, laser) = (snap[o + 3] == 1, Vec3::new(f(o + 4), f(o + 8), f(o + 12)));
            g.events.clear();
            shoot_at(&mut g, at);
            // (a round that flies: where it ended, a few ticks on, D-198)
            g.land_rounds(60);
            let shot = g
                .events
                .iter()
                .find(|e| e["k"] == "shot")
                .expect("a shot")
                .clone();
            let end = g.events.iter().find(|e| e["k"] == "impact").cloned();
            let t = match &end {
                Some(e) => &e["ends"][0],
                None => &shot["to"],
            };
            let to = Vec3::new(
                t[0].as_f64().unwrap() as f32,
                t[1].as_f64().unwrap() as f32,
                t[2].as_f64().unwrap() as f32,
            );
            let off = laser.distance(to);
            let eye = g.hand_eye(0).expect("an eye");
            seen.push(format!(
                "toward a point {far} m down the lane: the laser {} {:.2} m out, the round {:.4} m from its end",
                if hit { "struck" } else { "missed" },
                laser.distance(eye),
                off
            ));
            worst = worst.max(off);
            assert!(hit);
        }
        let _ = lay;
        // the pistol: no laser
        let mut g = at_the_line(&[Kind::Pistol]);
        g.step();
        let snap = g.snapshot(true);
        let n = crate::robot::before_robots(&snap);
        let len = u16::from_le_bytes([snap[n - 2], snap[n - 1]]) as usize;
        let pistol = snap[n - 2 - len];
        // the rifle from the hip: none
        let mut g = at_the_line(&[Kind::Rifle]);
        g.players[0].input.aim = false;
        g.step();
        let snap = g.snapshot(true);
        let n = crate::robot::before_robots(&snap);
        let len = u16::from_le_bytes([snap[n - 2], snap[n - 1]]) as usize;
        let hip = snap[n - 2 - len];
        eprintln!(
            "LASER {}; the pistol in hand: {pistol} lasers; the rifle from the hip: {hip}",
            seen.join("; ")
        );
        assert!(worst < 0.05 && pistol == 0 && hip == 0);
    }

    /// D-106's addition (the owner: "shotgun needs more kick back too, like it actually pushed
    /// you backwards when you use it"): one shell from a standstill on a flat street, open above,
    /// from the hip and down the sights: how far it takes you back and which way, by when you
    /// stop and over 1 s; the hands' kick others see; one shell level at the top of a jump, how
    /// far it carries you; and one straight down there, how much higher it takes you.
    #[test]
    fn the_shotgun_shoves_you_back() {
        let fire = |g: &mut Game, at: Vec3, aim: bool| {
            if let Some(gun) = g.players[0].gun.as_mut() {
                gun.ready = true;
                gun.mag = gun.mag.max(1);
            }
            g.players[0].fire_at = 0;
            g.players[0].arms.pump_at = 0;
            let [yaw, pitch] = look_at(g, at);
            let i = &mut g.players[0].input;
            i.aim = aim;
            i.yaw = yaw;
            i.pitch = pitch;
            i.aimed = Some([yaw, pitch]);
            i.clicks += 1;
            g.step();
        };
        // (a street open above; the range's line has a roof over it)
        let street = || standing(-33.5, 103.5, std::f32::consts::FRAC_PI_2, &[Kind::Shotgun]);
        let mut backs = Vec::new();
        for aim in [false, true] {
            let mut g = street();
            let start = feet(&g);
            let ahead = start + Vec3::new(-20.0, HEIGHT - 0.18, 0.0);
            fire(&mut g, ahead, aim);
            assert_eq!(count(&g, "shot"), 1, "one shell");
            let act = g.hands_now(0).1.act & 15;
            let mut stopped = None;
            for t in 1..60 {
                g.step();
                if stopped.is_none() && g.players[0].vel.with_y(0.0).length() < 0.01 {
                    stopped = Some((t, (feet(&g) - start).with_y(0.0)));
                }
            }
            let moved = (feet(&g) - start).with_y(0.0);
            let way = moved
                .angle_between(start - ahead.with_y(start.y))
                .to_degrees();
            let (t, at_stop) = stopped.expect("it stops");
            println!(
                "SHOVE {}: {:.2} m back by when you stop ({:.2} s), {:.2} m over 1 s, {way:.1}° off straight back; the hands' act {act}",
                if aim {
                    "down the sights"
                } else {
                    "from the hip"
                },
                at_stop.length(),
                t as f32 * DT,
                moved.length()
            );
            assert!(
                (0.5..1.2).contains(&moved.length()),
                "pushed back {:.2} m",
                moved.length()
            );
            assert!(way < 5.0, "{way:.1}° off straight back");
            assert_eq!(act, crate::arms::KICK, "the hands kick");
            backs.push(moved.length());
        }
        assert!(
            (backs[0] - backs[1]).abs() < 0.1 * backs[1],
            "from the hip {:.2} m, down the sights {:.2} m",
            backs[0],
            backs[1]
        );
        // at the top of a jump: level, how far it carries you before you stand still again;
        // straight down, how much higher you go
        let top = |g: &mut Game| {
            let ground = feet(g).y;
            g.players[0].input.jump += 1;
            for _ in 0..120 {
                g.step();
                if g.players[0].vel.y <= 0.0 && feet(g).y > ground + 0.3 {
                    break;
                }
            }
            feet(g)
        };
        let mut g = street();
        let start = top(&mut g);
        fire(&mut g, start + Vec3::new(-20.0, HEIGHT - 0.18, 0.0), false);
        for _ in 0..120 {
            g.step();
        }
        let air = (feet(&g) - start).with_y(0.0).length();
        let mut g = street();
        let start = top(&mut g);
        fire(&mut g, start + Vec3::new(-0.01, -3.0, 0.0), false);
        let mut highest = start.y;
        for t in 0..90 {
            g.step();
            highest = highest.max(feet(&g).y);
        }
        let lift = highest - start.y;
        // standing, straight down at your feet: how high it hops you
        let mut g = street();
        let ground = feet(&g);
        fire(&mut g, ground + Vec3::new(-0.01, -3.0, 0.0), false);
        let mut hop = ground.y;
        for _ in 0..90 {
            g.step();
            hop = hop.max(feet(&g).y);
        }
        let hop = hop - ground.y;
        println!(
            "SHOVE in the air: level at the top of a jump, {air:.2} m back by 2 s; straight down there, {lift:.2} m higher; standing, straight down at your feet, {hop:.2} m up"
        );
        assert!(hop < 3.0, "a shell at your feet hopped you {hop:.2} m");
        assert!(air > 1.5 * backs[1], "in the air {air:.2} m");
        assert!(lift > 0.5, "lifted {lift:.2} m");
    }

    /// D-106: the rifle fires only down its scope (the owner: "there should be no rifle firing
    /// from the hip, no point"). A click from the hip, the rifle ready, fires nothing and spends
    /// nothing; down the scope the same click fires.
    #[test]
    fn a_click_from_the_hip_does_not_fire_the_rifle() {
        let mut g = at_the_line(&[Kind::Rifle]);
        let at = feet(&g) + Vec3::new(25.0, 1.2, 0.0);
        let [yaw, pitch] = look_at(&g, at);
        let before = g.players[0].gun.map(|g| g.rounds());
        g.events.clear();
        let i = &mut g.players[0].input;
        i.aim = false;
        i.yaw = yaw;
        i.pitch = pitch;
        i.aimed = Some([yaw, pitch]);
        i.clicks += 1;
        for _ in 0..20 {
            g.step();
        }
        let (hip_shots, hip_dry) = (count(&g, "shot"), count(&g, "dry"));
        let after = g.players[0].gun.map(|g| g.rounds());
        g.events.clear();
        shoot_at(&mut g, at);
        let scoped = count(&g, "shot");
        eprintln!(
            "HIP a click from the hip: {hip_shots} shots, {hip_dry} dry, rounds {before:?} -> {after:?}; down the scope: {scoped} shot"
        );
        assert!(hip_shots == 0 && hip_dry == 0 && before == after && scoped == 1);
    }

    /// D-91: seven in every gun. Each one as found fires seven (the rifle's bolt and the
    /// shotgun's pump worked between) and then clicks dry; R, pressed again whenever the gun
    /// is idle and not full (the case or hull out, the magazine or the shells in, a round
    /// chambered), fills it to seven again, and it fires seven more. A partly loaded shotgun
    /// (three in all) takes only four shells.
    #[test]
    fn seven_rounds_in_every_gun() {
        // (clicks, each with time to fire and the action worked after, until one is dry)
        fn fire_until_dry(g: &mut Game) -> usize {
            let mut shots = 0;
            // (down the sights: the rifle fires no other way, D-106)
            g.players[0].input.aim = true;
            for _ in 0..20 {
                let spec = g.players[0].gun.expect("a gun").kind.spec();
                g.events.clear();
                g.players[0].input.clicks += 1;
                for _ in 0..spec.fire + 1 {
                    g.step();
                }
                if count(g, "dry") > 0 {
                    return shots;
                }
                shots += count(g, "shot");
                if spec.cycle > 0 {
                    g.players[0].input.reloads += 1;
                    for _ in 0..spec.cycle + 2 {
                        g.step();
                    }
                }
            }
            shots
        }
        // (R pressed and held whenever the gun is idle, let go once the press has done all it
        // will (D-195), until it is full and ready: presses, seconds from the first)
        fn fill(g: &mut Game) -> (u32, f32) {
            let mut presses = 0;
            let mut ticks = 0u64;
            while presses < 12 {
                let p = &g.players[0];
                let gun = p.gun.expect("a gun");
                let manual = gun.kind.spec().cycle > 0;
                let idle = p.reload_at == 0 && p.arms.pump_at == 0 && !p.arms.loading;
                if idle && gun.rounds() == g.settings.mag(gun.kind) && (gun.ready || !manual) {
                    break;
                }
                let held = p.input.rh;
                let open = p.arms.r_open;
                if idle && !held {
                    g.players[0].input.reloads += 1;
                    g.players[0].input.rh = true;
                    presses += 1;
                } else if idle && held && !open {
                    g.players[0].input.rh = false;
                }
                g.step();
                ticks += 1;
            }
            g.players[0].input.rh = false;
            (presses, ticks as f32 * DT)
        }
        for kind in Kind::ALL {
            let mut g = at_the_line(&[kind]);
            let as_found = g.players[0].gun.expect("a gun").rounds();
            let first = fire_until_dry(&mut g);
            let (presses, secs) = fill(&mut g);
            let gun = g.players[0].gun.expect("a gun");
            let filled = gun.rounds();
            let again = fire_until_dry(&mut g);
            eprintln!(
                "SEVEN {}: {as_found} in it as found; {first} shots, then dry; R {presses} times \
                 filled it to {filled} ({} in the {}, chambered {}) in {secs:.2} s; {again} shots again",
                kind.spec().name,
                gun.mag,
                if kind == Kind::Shotgun {
                    "tube"
                } else {
                    "magazine"
                },
                gun.ready && kind.spec().cycle > 0,
            );
            assert!(as_found == 7 && first == 7 && filled == 7 && again == 7);
        }
        // three in the shotgun (two in the tube, one chambered): R loads four shells, no more
        let mut g = at_the_line(&[Kind::Shotgun]);
        if let Some(gun) = g.players[0].gun.as_mut() {
            gun.mag = 2;
        }
        let spare = g.players[0].gun.expect("a gun").spare;
        let (presses, secs) = fill(&mut g);
        let gun = g.players[0].gun.expect("a gun");
        // (spares spent only when rounds are not endless, the world's setting: on by default)
        let endless = g.settings.on(crate::settings::K::EndlessAmmo);
        eprintln!(
            "SEVEN shotgun from three: R {presses} times, {} shells in, {} in it, in {secs:.2} s; spares spent {} (endless {endless})",
            gun.rounds() - 3,
            gun.rounds(),
            spare - gun.spare
        );
        assert!(gun.rounds() == 7);
        assert_eq!(spare - gun.spare, if endless { 0 } else { 4 });
    }

    /// Two players on foot at the open spot south of the car lot (the wand's tests'), the first
    /// at the floor there, the second 4 m east: the game and the floor.
    fn two_in_the_open() -> (Game, Vec3) {
        let (mut g, floor) = crate::wand::tests::world_of(2);
        // (no wand unless a test gives one)
        g.lose_wand(0);
        crate::wand::tests::put(&mut g, 1, floor + Vec3::new(4.0, 0.0, 0.0));
        (g, floor)
    }

    /// A gun of `kind` with `rounds` in it laid on the floor `at`, come to rest: its index in
    /// `guns`.
    fn lay_at(g: &mut Game, at: Vec3, kind: Kind, rounds: u32) -> usize {
        let mut gun = Gun::full(kind);
        gun.mag = rounds.saturating_sub(u32::from(gun.ready && kind.spec().cycle > 0));
        let rot = Quat::from_rotation_y(0.3) * Quat::from_rotation_z(1.5);
        g.lay_gun(at + Vec3::Y * 0.06, rot, gun, true)
            .expect("laid");
        for _ in 0..60 {
            g.step();
        }
        g.guns.len() - 1
    }

    fn gun_at(g: &Game, i: usize) -> Vec3 {
        pose(&g.world, g.objs[g.guns[i].0].body.expect("a body"))
            .expect("posed")
            .0
    }

    /// Player `k` presses E looking at gun `i` lying there: whether E offered to take it.
    fn e_on_gun(g: &mut Game, k: usize, i: usize) -> bool {
        let at = gun_at(g, i);
        g.look_at(k, at);
        let offered = matches!(g.usable(k), Some(crate::usable::Use::Gun(j)) if j == i);
        g.players[k].input.act += 1;
        g.step();
        offered
    }

    fn feet_of(g: &Game, k: usize) -> Vec3 {
        crate::wand::tests::feet(g, k)
    }

    /// The guns lying (not `before` of them, which were there already): kind, rounds in it,
    /// where, and whether at rest as a body that moves.
    fn fallen(g: &Game, before: &[usize]) -> Vec<(Kind, u32, Vec3, bool)> {
        g.guns
            .iter()
            .filter(|(o, _)| !before.contains(o))
            .filter_map(|(o, gun)| {
                let b = g.objs[*o].body?;
                let still = g.world.body(b).is_ok_and(|b| {
                    b.motion_type() == MotionType::Dynamic
                        && Vec3::from(b.linear_velocity()).length() < 0.05
                });
                Some((gun.kind, gun.rounds(), pose(&g.world, b)?.0, still))
            })
            .collect()
    }

    /// D-174, the owner: "you should only carry one gun at a time"; "for now just e to swap one gun
    /// for another". E on a gun lying with one carried, in hand, put away for the bare hands, or
    /// carried behind the wand: the one lying comes into your hand, and yours falls where you
    /// stand, a real body that comes to rest on the floor with its own rounds, which another
    /// player may take; no rounds go from one gun to the other. Facing a wall, it falls behind
    /// you. A pistol is not offered for your pistol.
    #[test]
    fn e_swaps_guns_and_yours_falls_where_you_stand() {
        let (mut g, floor) = two_in_the_open();
        let here: Vec<usize> = g.guns.iter().map(|g| g.0).collect();
        // (a pistol in hand with three in it; a rifle on the floor 1.4 m ahead, -z)
        g.players[0].gun = Some(Gun {
            mag: 3,
            ..Gun::pistol()
        });
        g.players[0].slot = 1;
        let rifle = lay_at(&mut g, floor - Vec3::Z * 1.4, Kind::Rifle, 5);
        let rifle_obj = g.guns[rifle].0;
        let mut before: Vec<usize> = here.clone();
        before.push(rifle_obj);
        let start = feet_of(&g, 0);
        let offered = e_on_gun(&mut g, 0, rifle);
        let in_hand = g.players[0].gun.map(|g| (g.kind, g.rounds()));
        let mut rest_at = None;
        for t in 0..180 {
            g.step();
            if rest_at.is_none() && fallen(&g, &before).iter().any(|f| f.3) {
                rest_at = Some((t + 1) as f32 * DT);
            }
        }
        let fell = fallen(&g, &before);
        let pistol = fell.first().copied();
        eprintln!(
            "SWAP in hand: offered {offered}; in hand now {in_hand:?}; fallen {:?}: {:.2} m from where you stood, {:.3} m over the floor, at rest {rest_at:?} s after E",
            pistol.map(|p| (p.0, p.1)),
            pistol.map_or(f32::NAN, |p| p.2.with_y(0.0).distance(start.with_y(0.0))),
            pistol.map_or(f32::NAN, |p| p.2.y - start.y),
        );
        assert!(
            offered && in_hand == Some((Kind::Rifle, 5)),
            "the rifle in hand, its own rounds"
        );
        let pistol = pistol.expect("the pistol fell");
        assert_eq!(fell.len(), 1);
        assert!(
            pistol.0 == Kind::Pistol && pistol.1 == 3,
            "its own rounds: {pistol:?}"
        );
        assert!(
            pistol.3 && pistol.2.y - start.y < 0.1,
            "at rest on the floor: {pistol:?}"
        );
        assert!(
            pistol.2.with_y(0.0).distance(start.with_y(0.0)) < 1.2,
            "where you stood"
        );
        // the other player takes it, carrying none
        let i = g
            .guns
            .iter()
            .position(|(o, gun)| !before.contains(o) && gun.kind == Kind::Pistol)
            .unwrap();
        let at = gun_at(&g, i);
        crate::wand::tests::put(&mut g, 1, Vec3::new(at.x + 1.0, start.y, at.z));
        let theirs = e_on_gun(&mut g, 1, i);
        let got = g.players[1].gun.map(|g| (g.kind, g.rounds()));
        eprintln!("SWAP the other player, carrying none: offered {theirs}, now in hand {got:?}");
        assert!(theirs && got == Some((Kind::Pistol, 3)));
        assert!(
            fallen(&g, &before).is_empty(),
            "nothing fell for one carrying none"
        );
        // put away for the hands (1), then E on a shotgun: in hand; the rifle falls
        g.players[0].input.swaps += 1;
        g.step();
        assert!(g.players[0].gun.is_none() && g.players[0].arms.slung.is_some());
        let feet = feet_of(&g, 0);
        let shotgun = lay_at(
            &mut g,
            Vec3::new(feet.x + 1.2, floor.y, feet.z + 0.3),
            Kind::Shotgun,
            7,
        );
        before.push(g.guns[shotgun].0);
        let offered2 = e_on_gun(&mut g, 0, shotgun);
        for _ in 0..120 {
            g.step();
        }
        let p = &g.players[0];
        let now = (p.gun.map(|g| g.kind), p.arms.slung.map(|g| g.kind), p.slot);
        let fell2: Vec<(Kind, u32)> = fallen(&g, &before).iter().map(|f| (f.0, f.1)).collect();
        eprintln!(
            "SWAP put away: offered {offered2}; in hand, put away, slot {now:?}; fallen {fell2:?}"
        );
        assert!(offered2 && now == (Some(Kind::Shotgun), None, 1));
        assert_eq!(fell2, vec![(Kind::Rifle, 5)]);
        // carried behind the wand (on 3): E takes it into your hand, the wand put away
        let fell_obj: Vec<usize> = g.guns.iter().map(|g| g.0).collect();
        g.give_wand(0, crate::Tool::Beam);
        g.players[0].input.slot = 3;
        g.step();
        let feet = feet_of(&g, 0);
        let pistol2 = lay_at(
            &mut g,
            Vec3::new(feet.x - 1.2, floor.y, feet.z + 0.3),
            Kind::Pistol,
            7,
        );
        let offered3 = e_on_gun(&mut g, 0, pistol2);
        // (the page told of the gun in hand picks 1, as it does)
        g.players[0].input.slot = 1;
        for _ in 0..120 {
            g.step();
        }
        let p = &g.players[0];
        let now = (p.gun.map(|g| g.kind), p.slot, p.wand.is_some(), p.has_wand);
        let fell3: Vec<(Kind, u32)> = fallen(&g, &fell_obj).iter().map(|f| (f.0, f.1)).collect();
        eprintln!(
            "SWAP behind the wand: offered {offered3}; in hand, slot, the wand's power, holds the wand {now:?}; fallen {fell3:?}"
        );
        assert!(offered3 && now == (Some(Kind::Pistol), 1, false, true));
        assert_eq!(fell3, vec![(Kind::Shotgun, 7)]);
        // a pistol is not offered for your pistol (D-66)
        let feet = feet_of(&g, 0);
        let twin = lay_at(
            &mut g,
            Vec3::new(feet.x, floor.y, feet.z + 1.2),
            Kind::Pistol,
            7,
        );
        let at = gun_at(&g, twin);
        g.look_at(0, at);
        let offered4 = g.usable(0);
        eprintln!("SWAP a pistol for your pistol: E would use {offered4:?}");
        assert!(!matches!(offered4, Some(crate::usable::Use::Gun(j)) if j == twin));
        // facing a wall 0.45 m off: it falls behind you
        let feet = feet_of(&g, 0);
        let wall_at = feet + Vec3::new(0.0, 1.0, -(RADIUS + 0.15 + 0.1));
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(1.5, 1.0, 0.1)).unwrap(),
                &BodySettings::new_static().position(v3(wall_at)),
            )
            .unwrap();
        g.players[0].input.yaw = 0.0;
        g.players[0].input.pitch = 0.0;
        g.step();
        let mine = g.players[0].gun.take().expect("the pistol");
        let start = feet_of(&g, 0);
        let fell_at = g.drop_gun(0, mine);
        let behind = (fell_at - start).dot(Vec3::Z);
        eprintln!("SWAP facing a wall 0.45 m ahead: let go {behind:.2} m behind your feet");
        assert!(behind > RADIUS, "behind you, not in the wall");
    }

    /// The wears section of a snapshot (its last, D-174): each row's id, gun code, wand.
    fn wears_in(snap: &[u8]) -> Vec<(u16, u8, bool)> {
        let start = before_wears(snap);
        let n = snap[start] as usize;
        (0..n)
            .map(|r| {
                let o = start + 1 + r * 4;
                (
                    u16::from_le_bytes([snap[o], snap[o + 1]]),
                    snap[o + 2],
                    snap[o + 3] == 1,
                )
            })
            .collect()
    }

    /// D-174, the owner: "either pistol on the waist or rifle or shotgun on the back / so you should
    /// always be able to see what someone holds", and "you only get available/ready just one gun and
    /// one wand". What each player wears, not in hand, as the snapshot tells every page: the gun put
    /// away (1 to the hands) or behind the wand, by its code; the wand on the belt while a gun or the
    /// hands are out; nothing of the wand while its sword is thrown and away; a driver's gun worn
    /// (the hands on the wheel); the dead nothing.
    #[test]
    fn what_you_carry_is_worn_where_the_others_see_it() {
        let (mut g, floor) = two_in_the_open();
        let id = g.players[0].id as u16;
        let row = |g: &mut Game| {
            let snap = g.snapshot(true);
            wears_in(&snap)
                .into_iter()
                .find(|r| r.0 == id)
                .map_or((0, false), |r| (r.1, r.2))
        };
        let mut seen = Vec::new();
        // nothing carried
        seen.push(("nothing", row(&mut g)));
        // the rifle in hand, the wand carried
        g.players[0].gun = Some(Gun::full(Kind::Rifle));
        g.give_wand(0, crate::Tool::Beam);
        g.players[0].input.slot = 1;
        g.step();
        seen.push(("the rifle in hand, the wand", row(&mut g)));
        g.players[0].input.swaps += 1;
        g.step();
        seen.push(("the hands out (1)", row(&mut g)));
        g.players[0].input.slot = 3;
        g.step();
        seen.push(("the gravity wand out (3)", row(&mut g)));
        g.players[0].input.slot = 1;
        g.step();
        g.players[0].input.swaps += 1;
        g.step();
        g.players[0].arms.slung = None;
        g.players[0].gun = Some(Gun::full(Kind::Shotgun));
        g.players[0].input.slot = 2;
        g.step();
        seen.push(("the shotgun carried, the sword out (2)", row(&mut g)));
        // the sword thrown: away, so no wand on the belt
        let eye = feet_of(&g, 0) + Vec3::Y * (HEIGHT - 0.18);
        g.throw_sword(0, eye, Vec3::new(0.0, 0.3, -1.0).normalize());
        g.step();
        let away = g.players[0].sword_away;
        seen.push(("the shotgun carried, the sword thrown", row(&mut g)));
        for _ in 0..600 {
            g.step();
            if !g.players[0].sword_away {
                break;
            }
        }
        // a pistol, the hands out
        g.players[0].gun = None;
        g.players[0].arms.slung = Some(Gun::pistol());
        g.players[0].input.slot = 1;
        g.step();
        seen.push(("the pistol put away, the hands out", row(&mut g)));
        // driving the sedan with the pistol in hand on 1: worn, the hands on the wheel
        let s = g
            .vehs
            .iter()
            .position(|v| v.model == "sedan")
            .expect("a sedan");
        g.players[0].arms.slung = None;
        g.players[0].gun = Some(Gun::pistol());
        g.enter_vehicle(0, s).expect("in");
        g.step();
        let driving = matches!(g.players[0].mode, Mode::Drive { .. });
        seen.push(("driving, the pistol on 1", row(&mut g)));
        g.exit_vehicle(0);
        g.step();
        crate::wand::tests::put(&mut g, 0, floor);
        g.kill(0, crate::stats::Cause::Other).expect("dead");
        g.step();
        seen.push(("dead", row(&mut g)));
        for (what, r) in &seen {
            eprintln!("WORN {what}: gun {} wand on the belt {}", r.0, r.1);
        }
        let wand = g.players[0].has_wand;
        assert!(away && driving && !wand);
        let rows: Vec<(u8, bool)> = seen.iter().map(|s| s.1).collect();
        assert_eq!(
            rows,
            vec![
                (0, false),
                (0, true),
                (13, true),
                (13, false),
                (14, false),
                (14, false),
                (3, true),
                (3, true),
                (0, false),
            ]
        );
    }

    /// D-174 with D-169: dying, your one gun falls with your body, its rounds in it, and the wand
    /// beside it; started again you carry neither.
    #[test]
    fn dying_drops_the_one_gun_with_the_body() {
        let (mut g, floor) = two_in_the_open();
        let before: Vec<usize> = g.guns.iter().map(|g| g.0).collect();
        g.players[0].gun = None;
        g.players[0].arms.slung = Some(Gun {
            mag: 2,
            ..Gun::full(Kind::Shotgun)
        });
        g.give_wand(0, crate::Tool::Sword);
        g.players[0].input.slot = 1;
        g.step();
        let feet = feet_of(&g, 0);
        g.kill(0, crate::stats::Cause::Other).expect("dead");
        for _ in 0..120 {
            g.step();
        }
        let fell = fallen(&g, &before);
        let wand = g
            .loose
            .iter()
            .find(|w| w.why == "died")
            .map(|w| g.body_at(w.body));
        eprintln!(
            "DIED: the gun {:?} {:.2} m from the feet; the wand {:.2} m; carrying {:?}, the wand {}",
            fell.iter().map(|f| (f.0, f.1, f.3)).collect::<Vec<_>>(),
            fell.first()
                .map_or(f32::NAN, |f| (f.2 - feet).with_y(0.0).length()),
            wand.map_or(f32::NAN, |w| (w - feet).with_y(0.0).length()),
            g.players[0].carried_gun().map(|g| g.kind),
            g.players[0].has_wand
        );
        assert_eq!(fell.len(), 1);
        assert!(fell[0].0 == Kind::Shotgun && fell[0].1 == 3 && fell[0].3);
        assert!((fell[0].2 - feet).with_y(0.0).length() < 1.0);
        assert!(wand.is_some_and(|w| (w - feet).with_y(0.0).length() < 1.0));
        assert!(g.players[0].carried_gun().is_none() && !g.players[0].has_wand);
        let _ = floor;
    }
}
