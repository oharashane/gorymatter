//! Where a blade or a round strikes a player, and what that does (D-84; the owner, 2026-11-04:
//! "blade or bullet to the head or chest: instant death / blade or bullet to legs or arms:
//! injury, slower and red for 10s and then death / zombie bite: injury and turn into zombie in
//! 10s / zaps just knock back except to the head, which injure (10s to death) / if you get to
//! the hospital while injured, you are healed"; and "in a real physical game, no one is safe, if
//! you are hit then you are hit").
//!
//! - **The body is the one drawn** (`body_of`): each of its fourteen parts where the page draws
//!   it this tick (D-27's pose: walking, or seated at a wheel or riding), its own capsule or box
//!   from the body file. The head is the head; the chest and the abdomen are the chest; the
//!   upper arms and forearms are the arms; the hips, thighs, shins and feet are the legs. A
//!   bike's rider is the body drawn astride it (D-192; its three panels, head, torso and legs,
//!   the torso's outer 7 cm a side its arms, only without a drawn body). Without a pose, the
//!   capsule they walk in, cut by height.
//! - **What it does** (`wound`): a round, a pellet or the lit blade (any speed) to the head or
//!   the chest kills; to an arm or a leg injures. A zap knocks back, and injures at the head.
//!   An injury is `INJURY_SECS` (a bite the world's `turn_secs`, D-139) with the view's edges red, then death,
//!   counted under what injured; another limb hit does not start it again, and the head or the
//!   chest still kills. A zombie's bite injures too, and at its end the bitten one dies
//!   (creature) without the gore of a death, their body lies a moment darkening, and a city
//!   zombie made where it lay gets up (`turn`, `rise_turned`; D-84's addition).
//! - **The hospital heals**: injured and in its lobby (`city::Hospital::lobby`, the floor
//!   inside the glass doors), the injury is gone, the red clears and a chime plays.
//! - **No one is safe**: a rider's rounds, blade and zaps reach the driver and the other riders.
//!   Seated in a car you are struck as the round or the blade finds you: a round through a
//!   vehicle's glass (its windscreen panels) breaks it and goes on into the car (`round_path`);
//!   one into a door, a bonnet or the chassis stops there. In a car (not the motorbike) the legs
//!   and hips are below the dash, shielded by its body from anyone outside it. The bodies that
//!   stand for seated people (the seats, the bike's rider) are not things a round meets: the
//!   drawn body is.

use super::*;
use crate::seats::Car;

/// An injury's time to death, s.
pub(crate) const INJURY_SECS: f32 = 10.0;
/// A bite's time to the turn, s, the world's `turn_secs` as the game starts (D-139; the owner:
/// "time to become a zombie should be extended to 20s with increasingly reddening and distortion
/// of the first pov"; it was `INJURY_SECS`).
pub(crate) const TURN_SECS: f32 = 20.0;
/// A bitten one's body lies this long, s, darkening, before it rises as a zombie (D-84's
/// addition): long enough to slump to the ground, and short enough that its player, watching
/// for `DEAD_FOR`, sees the zombie it became begin to get up.
pub(crate) const TURN_LIE: f32 = 1.2;
/// How red the injured one's view is at its edges (the page's share, as held by a zombie).
const INJURY_RED: f32 = 0.7;
/// The motorbike's rider's torso: this much of each side is an arm, m.
const BIKE_ARM: f32 = 0.07;
/// The capsule's head and the chest's bottom, without a pose: heights over the feet, m.
const HEAD_FROM: f32 = HEIGHT - 0.3;
const CHEST_FROM: f32 = 0.95;

/// Where on a body.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Zone {
    Head,
    Chest,
    Arm,
    Leg,
}

impl Zone {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Zone::Head => "head",
            Zone::Chest => "chest",
            Zone::Arm => "arm",
            Zone::Leg => "leg",
        }
    }
}

/// What struck.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Hit {
    Round,
    Blade,
    Zap,
}

/// A bitten one's body lying before it rises (D-84's addition): whose it was, the object its
/// pelvis is drawn by (the body is found by it, as a cut rebuilds it), when it rises, which way
/// they faced and where they stood.
pub(crate) struct Turning {
    id: u32,
    pelvis: usize,
    at: u64,
    yaw: f32,
    feet: Vec3,
}

impl Turning {
    /// The object its body's pelvis is drawn by (D-130 leaves a body that will rise alone).
    pub(crate) fn pelvis(&self) -> usize {
        self.pelvis
    }
}

/// An injury: the tick it kills, what caused it, and whether it is a bite (it turns them).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Injury {
    pub(crate) until: u64,
    pub(crate) cause: Cause,
    pub(crate) bite: bool,
}

/// A piece of a body: its zone, its middle and turn, its shape.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Piece {
    pub(crate) zone: Zone,
    at: Vec3,
    rot: Quat,
    shape: Form,
}

#[derive(Clone, Copy, Debug)]
enum Form {
    /// Along its Y axis, half its length between the ends' middles, its radius.
    Capsule(f32, f32),
    /// Half extents.
    Box(Vec3),
    /// The part's drawn triangles, in its own frame (D-104: the arms, so a round at a drawn
    /// forearm strikes the forearm).
    Mesh(&'static [[Vec3; 3]]),
}

/// Where a segment from `o` along `d` first meets a triangle (either face), as a share of it.
fn triangle(o: Vec3, d: Vec3, t: &[Vec3; 3]) -> Option<f32> {
    let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
    let pv = d.cross(e2);
    let det = e1.dot(pv);
    if det.abs() < 1e-12 {
        return None;
    }
    let tv = o - t[0];
    let u = tv.dot(pv) / det;
    let qv = tv.cross(e1);
    let w = d.dot(qv) / det;
    if !(0.0..=1.0).contains(&u) || w < 0.0 || u + w > 1.0 {
        return None;
    }
    let s = e2.dot(qv) / det;
    (0.0..=1.0).contains(&s).then_some(s)
}

/// A part's drawn triangles in its own frame, kept for the life of the server (D-104).
pub(crate) fn drawn_triangles(part: &h::PartSpec) -> Option<&'static [[Vec3; 3]]> {
    let m = part.mesh.as_ref()?;
    let tris: Vec<[Vec3; 3]> = m
        .faces
        .iter()
        .map(|f| f.map(|i| m.vertices[i as usize].0))
        .collect();
    (!tris.is_empty()).then(|| &*Box::leak(tris.into_boxed_slice()))
}

/// The zone of a body part.
pub(crate) fn part_zone(i: usize) -> Zone {
    match i {
        h::HEAD => Zone::Head,
        h::CHEST | h::ABDOMEN => Zone::Chest,
        h::UPPER_ARM_L | h::FOREARM_L | h::UPPER_ARM_R | h::FOREARM_R => Zone::Arm,
        _ => Zone::Leg,
    }
}

/// Where a box of half extents `b` at the origin is first met by a segment from `o` along `d`
/// (all of it), as a share of it.
fn slab(o: Vec3, d: Vec3, b: Vec3) -> Option<f32> {
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for i in 0..3 {
        let (oi, di, bi) = (o[i], d[i], b[i]);
        if di.abs() < 1e-9 {
            if oi.abs() > bi {
                return None;
            }
            continue;
        }
        let (a, c) = ((-bi - oi) / di, (bi - oi) / di);
        let (a, c) = if a > c { (c, a) } else { (a, c) };
        t0 = t0.max(a);
        t1 = t1.min(c);
        if t0 > t1 {
            return None;
        }
    }
    Some(t0)
}

/// Where a segment from `p` along `d` first meets `piece`, as a share of it.
fn meets(piece: &Piece, p: Vec3, d: Vec3) -> Option<f32> {
    let inv = piece.rot.inverse();
    let (o, dl) = (inv * (p - piece.at), inv * d);
    match piece.shape {
        Form::Capsule(half, r) => {
            pvp::meets_capsule(o, dl, Vec3::Y * -half, Vec3::Y * half, r).map(|m| m.0)
        }
        Form::Box(b) => slab(o, dl, b),
        Form::Mesh(tris) => tris
            .iter()
            .filter_map(|t| triangle(o, dl, t))
            .min_by(|a, b| a.total_cmp(b)),
    }
}

/// The first of `body` a segment from `p` to `q` meets: the share along it, where, the zone.
pub(crate) fn segment_meets(body: &[Piece], p: Vec3, q: Vec3) -> Option<(f32, Vec3, Zone)> {
    body.iter()
        .filter_map(|pc| meets(pc, p, q - p).map(|s| (s, pc.zone)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(s, z)| (s, p + (q - p) * s, z))
}

/// The worst of `body` a segment from `p` to `q` passes through (the head, then the chest, an
/// arm, a leg; a blade's sweep goes through an arm and on into the chest in one tick): the share
/// along it where it meets that piece, where, the zone.
pub(crate) fn segment_worst(body: &[Piece], p: Vec3, q: Vec3) -> Option<(f32, Vec3, Zone)> {
    let rank = |z: Zone| match z {
        Zone::Head => 0,
        Zone::Chest => 1,
        Zone::Arm => 2,
        Zone::Leg => 3,
    };
    body.iter()
        .filter_map(|pc| meets(pc, p, q - p).map(|s| (s, pc.zone)))
        .min_by(|a, b| rank(a.1).cmp(&rank(b.1)).then(a.0.total_cmp(&b.0)))
        .map(|(s, z)| (s, p + (q - p) * s, z))
}

/// How a round's way ended (`round_path`).
pub(crate) enum End {
    /// A player: who, the share of the reach, where, the zone.
    Player(usize, f32, Vec3, Zone),
    /// Something of the world, at this share, the face's outward normal there.
    Thing(BodyId, f32, Vec3),
    /// Nothing within reach.
    Nothing,
    /// A robot (D-154): which, the share of the reach, where, and whether at its head.
    Robot(usize, f32, Vec3, bool),
    /// A tyre (D-165): the car, the wheel, the share of the reach, where.
    Tyre(usize, usize, f32, Vec3),
}

impl Game {
    /// Whether player `j` can be struck now: on foot, at a wheel or riding (not thrown or dead).
    pub(crate) fn struck_able(&self, j: usize) -> bool {
        matches!(
            self.players[j].mode,
            Mode::Walk | Mode::Drive { .. } | Mode::Beam { .. } | Mode::Ride { .. }
        )
    }

    /// Whether player `j`'s legs are out of reach of player `by`: in a car (not on the
    /// motorbike) that `by` is not in, below its dash and inside its body.
    fn legs_shielded(&self, j: usize, by: Option<usize>) -> bool {
        let Some(car) = self.aboard(j) else {
            return false;
        };
        // (nor the track car's, among its tubes, D-110)
        if let Car::Jolt(slot) = car {
            if matches!(self.vehs[slot].model, "motorbike" | "trackcar" | "ebike") {
                return false;
            }
        }
        by.is_none_or(|k| !self.same_car(j, k))
    }

    /// Player `j`'s body as a blade or round from player `by` meets it (the module's note).
    pub(crate) fn body_of(&self, j: usize, by: Option<usize>) -> Vec<Piece> {
        let p = &self.players[j];
        let mut out = Vec::new();
        // the motorbike's rider without a drawn body (no players' kit): its panels; with one, the
        // body drawn astride (D-192)
        if let Mode::Drive { veh } = p.mode {
            let v = &self.vehs[veh];
            if v.file.kind == "bike" && p.stride.pose.is_none() {
                for panel in v.built.panels.iter().filter(|q| q.weld.is_some()) {
                    let zone = match panel.id.as_str() {
                        "rider_head" => Zone::Head,
                        "rider" => Zone::Chest,
                        "rider_legs" => Zone::Leg,
                        _ => continue,
                    };
                    let (Some((at, rot)), Some(spec)) = (
                        pose(&self.world, panel.body),
                        v.file.panels.iter().find(|s| s.id == panel.id),
                    ) else {
                        continue;
                    };
                    let half = Vec3::from(spec.size) / 2.0;
                    if zone == Zone::Chest {
                        let side = half.x - BIKE_ARM / 2.0;
                        let arm = Vec3::new(BIKE_ARM / 2.0, half.y, half.z);
                        let chest = Vec3::new(half.x - BIKE_ARM, half.y, half.z);
                        out.push(Piece {
                            zone,
                            at,
                            rot,
                            shape: Form::Box(chest),
                        });
                        for s in [-side, side] {
                            out.push(Piece {
                                zone: Zone::Arm,
                                at: at + rot * Vec3::new(s, 0.0, 0.0),
                                rot,
                                shape: Form::Box(arm),
                            });
                        }
                    } else {
                        out.push(Piece {
                            zone,
                            at,
                            rot,
                            shape: Form::Box(half),
                        });
                    }
                }
                return out;
            }
        }
        // (the cyber truck's cabin is sealed, its glass bulletproof: nothing from outside it
        // reaches anyone in it, D-86; while its doors are shut, D-172's addition: an open one
        // leaves its doorway open)
        if let Some(Car::Jolt(slot)) = self.aboard(j) {
            if matches!(self.vehs[slot].model, "cyber" | "cybercop")
                && by.is_none_or(|k| !self.same_car(j, k))
                && self.doors_all_shut(slot)
            {
                return out;
            }
        }
        let shielded = self.legs_shielded(j, by);
        // the drawn pose
        if let (Some(posed), Some(kit)) = (p.stride.pose.as_ref(), self.pkit.as_ref()) {
            for (i, &(at, rot)) in posed.iter().enumerate().take(h::PART_COUNT) {
                let zone = part_zone(i);
                if (shielded && zone == Zone::Leg) || !at.is_finite() || kit.spec.parts[i].cut {
                    continue;
                }
                let shape = match (
                    kit.spec.parts[i].geometry,
                    kit.tris.get(i).copied().flatten(),
                ) {
                    // (an arm as it is drawn, D-104)
                    (_, Some(tris)) if zone == Zone::Arm => Form::Mesh(tris),
                    (
                        h::Geometry::Capsule {
                            half_height,
                            radius,
                        },
                        _,
                    ) => Form::Capsule(half_height, radius),
                    (h::Geometry::Box(b), _) => Form::Box(b),
                };
                out.push(Piece {
                    zone,
                    at,
                    rot,
                    shape,
                });
            }
            return out;
        }
        // the capsule they walk in, by height
        let Some(feet) = p
            .character
            .and_then(|c| self.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
        else {
            return out;
        };
        let r = pvp::HIT_RADIUS;
        let seg = |zone, lo: f32, hi: f32, r: f32| Piece {
            zone,
            at: feet + Vec3::Y * (lo + hi) / 2.0,
            rot: Quat::IDENTITY,
            shape: Form::Capsule(((hi - lo) / 2.0 - r).max(0.0), r),
        };
        out.push(seg(Zone::Head, HEAD_FROM, HEIGHT, 0.15));
        out.push(seg(Zone::Chest, CHEST_FROM, HEAD_FROM, 0.15));
        // (the arms: either side of the chest)
        for s in [-1.0f32, 1.0] {
            let mut a = seg(Zone::Arm, CHEST_FROM, HEAD_FROM, 0.06);
            a.at += Vec3::X * s * 0.21;
            out.push(a);
        }
        if !shielded {
            out.push(seg(Zone::Leg, 0.0, CHEST_FROM, r));
        }
        out
    }

    /// The nearest player (not `k`) a round from `eye` along `ray` (its whole reach) meets
    /// before `upto` of it: them, the share of the reach, where, the zone.
    pub(crate) fn round_meets_player(
        &self,
        k: usize,
        eye: Vec3,
        ray: Vec3,
        upto: f32,
    ) -> Option<(usize, f32, Vec3, Zone)> {
        self.round_meets_player_by(Some(k), eye, ray, upto)
    }

    /// `round_meets_player` for a round from player `k`, or nobody (D-163).
    pub(crate) fn round_meets_player_by(
        &self,
        k: Option<usize>,
        eye: Vec3,
        ray: Vec3,
        upto: f32,
    ) -> Option<(usize, f32, Vec3, Zone)> {
        let end = eye + ray * upto;
        (0..self.players.len())
            .filter(|&j| Some(j) != k && self.struck_able(j))
            .filter_map(|j| {
                segment_meets(&self.body_of(j, k), eye, end)
                    .map(|(s, at, zone)| (j, s * upto, at, zone))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The bodies that stand for seated people (each car's driver's seat, each passenger's,
    /// the motorbike's rider's panels): a round passes them and meets the drawn body instead.
    pub(crate) fn sitters(&self) -> Vec<BodyId> {
        let mut out: Vec<BodyId> = Vec::new();
        for v in &self.vehs {
            out.extend(v.seat.as_ref().map(|s| s.body));
            out.extend(
                v.built
                    .panels
                    .iter()
                    .filter(|p| p.id.starts_with("rider"))
                    .map(|p| p.body),
            );
        }
        out.extend(
            self.riders
                .iter()
                .filter_map(|r| r.seat.as_ref().map(|s| s.body)),
        );
        out
    }

    /// The vehicle and panel a body is the glass of (a windscreen panel still on).
    pub(crate) fn glass_of(&self, b: BodyId) -> Option<(usize, usize)> {
        self.vehs.iter().enumerate().find_map(|(slot, v)| {
            v.built
                .panels
                .iter()
                .position(|p| p.body == b && p.weld.is_some() && p.id.contains("windscreen"))
                .map(|i| (slot, i))
        })
    }

    /// A round's (or a zap's) way from player `k`'s `eye` along `ray` (its whole reach): out of
    /// the car they sit in; past the bodies standing for seated people; through glass, which it
    /// breaks, into the car behind it; to the first player it meets, or the thing that stops
    /// it.
    pub(crate) fn round_path(&mut self, k: usize, eye: Vec3, ray: Vec3) -> End {
        let skip = self.own_bodies(k);
        self.round_path_by(Some(k), skip, eye, ray)
    }

    /// `round_path` for a round from player `k` (or nobody: a mounted gun nobody works, D-163),
    /// passing the bodies in `skip` (the car it is fired from).
    pub(crate) fn round_path_by(
        &mut self,
        k: Option<usize>,
        mut skip: Vec<BodyId>,
        eye: Vec3,
        ray: Vec3,
    ) -> End {
        self.round_way(k, &mut skip, eye, ray)
    }

    /// `round_path_by` keeping what it passes in `skip`: the car it is fired from and, after glass
    /// it broke, the car behind the glass (a round in flight goes on from there next tick, D-198).
    pub(crate) fn round_way(
        &mut self,
        k: Option<usize>,
        skip: &mut Vec<BodyId>,
        eye: Vec3,
        ray: Vec3,
    ) -> End {
        // (not the tyres of the car it is fired from, which `skip` passes: the one you sit in, a
        // mounted gun's, D-165)
        let seated = (0..self.vehs.len()).find(|&s| skip.contains(&self.vehs[s].built.chassis));
        let mut all = skip.clone();
        match self.flight.sitters() {
            Some(s) => all.extend_from_slice(s),
            None => all.extend(self.sitters()),
        }
        let mut from = 0.0f32;
        for _ in 0..4 {
            let start = eye + ray * from;
            let cast = oxijolt::RayCast::new(v3(start), (ray * (1.0 - from)).into());
            let hit = self
                .world
                .cast_ray(&cast, &seats::tool_filter(&all))
                .ok()
                .flatten();
            let met = hit.map_or(1.0, |h| from + (1.0 - from) * h.fraction);
            // (a tyre nearer than what the ray met, or that car's own body where its tyre is: a
            // wheel is Jolt's cast, no body, D-165)
            let tyre = self
                .tyre_on_ray(start, ray * (1.0 - from), seated)
                .map(|(s, i, t)| (s, i, from + (1.0 - from) * t))
                .filter(|&(s, i, t)| {
                    t <= met
                        || hit.is_some_and(|h| {
                            let v = &self.vehs[s];
                            (h.body == v.built.chassis || v.by_body.contains_key(&h.body))
                                && self.in_tyre(s, i, eye + ray * met, 0.05)
                        })
                });
            let upto = tyre.map_or(met, |t| t.2.min(met));
            // (a robot nearer than a player and whatever the ray met, D-154)
            let robot = self.round_meets_robot(eye, ray, from, upto);
            if let Some((j, s, at, zone)) = self.round_meets_player_by(k, eye, ray, upto)
                && robot.is_none_or(|r| s <= r.1)
            {
                return End::Player(j, s, at, zone);
            }
            if let Some((i, s, at, head)) = robot {
                return End::Robot(i, s, at, head);
            }
            if let Some((slot, i, _)) = tyre {
                return End::Tyre(slot, i, upto, eye + ray * upto);
            }
            let Some(h) = hit else {
                return End::Nothing;
            };
            let Some((slot, i)) = self.glass_of(h.body) else {
                return End::Thing(h.body, upto, Vec3::from(h.normal));
            };
            // the glass breaks (to pieces, D-101), and the round goes on into the car
            let at = eye + ray * upto;
            let by = k.map(|k| self.players[k].id);
            self.shatter(slot, i, at, json!({"by": by}));
            let v = &self.vehs[slot];
            let car: Vec<BodyId> = std::iter::once(v.built.chassis)
                .chain(v.built.panels.iter().map(|p| p.body))
                .collect();
            all.extend(car.iter().copied());
            skip.extend(car);
            from = upto;
        }
        End::Nothing
    }

    /// One shot's rounds that met players: (the player, where, along what, the zone), from the
    /// player with id `by`, each round carrying `push` (N·s). Each player struck takes the worst
    /// of what struck them (D-84): dead at the head or the chest, else injured; pushed by it all.
    pub(crate) fn rounds_on_players(
        &mut self,
        hits: &[(usize, Vec3, Vec3, Zone)],
        by: u32,
        push: f32,
    ) {
        let rank = |z: Zone| match z {
            Zone::Head => 0,
            Zone::Chest => 1,
            Zone::Arm => 2,
            Zone::Leg => 3,
        };
        let mut took: Vec<(usize, Zone, Vec3, Vec3)> = Vec::new();
        for &(j, at, dir, zone) in hits {
            match took.iter_mut().find(|t| t.0 == j) {
                Some(t) => {
                    t.3 += dir * push;
                    if rank(zone) < rank(t.1) {
                        (t.1, t.2) = (zone, at);
                    }
                }
                None => took.push((j, zone, at, dir * push)),
            }
        }
        // (each by its id: one dying may move the others' places)
        let took: Vec<(u32, Zone, Vec3, Vec3)> = took
            .into_iter()
            .map(|(j, z, at, m)| (self.players[j].id, z, at, m))
            .collect();
        for (id, zone, at, m) in took {
            if let Some(j) = self.players.iter().position(|p| p.id == id) {
                self.wound(
                    j,
                    zone,
                    at,
                    m / PLAYER_MASS,
                    Some(by),
                    Cause::Gun,
                    Hit::Round,
                );
            }
        }
    }

    /// Player `j` struck in `zone` by `hit` (from the player with id `by`, `cause` if it kills):
    /// dead at the head or the chest, injured at an arm or a leg; a zap only knocks back, and
    /// injures at the head. Pushed by `push` (m/s) if they live, on foot. Whether they died.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn wound(
        &mut self,
        j: usize,
        zone: Zone,
        at: Vec3,
        push: Vec3,
        by: Option<u32>,
        cause: Cause,
        hit: Hit,
    ) -> bool {
        let id = self.players[j].id;
        // (along the hit, for the page's spray, and the floor its blood lands on, D-88)
        let dir = push.normalize_or_zero();
        let mut e = json!({"flesh": true, "player": id, "zone": zone.word(),
                           "dir": [dir.x, dir.y, dir.z], "floor": self.floor_under(at)});
        if let Some(by) = by {
            e["by"] = json!(by);
        }
        self.event("strike", at, e);
        let deadly = hit != Hit::Zap && matches!(zone, Zone::Head | Zone::Chest);
        let injures = match hit {
            Hit::Zap => zone == Zone::Head,
            _ => matches!(zone, Zone::Arm | Zone::Leg),
        };
        println!(
            "play: player {id} struck in the {} ({hit:?}, {})",
            zone.word(),
            cause.word()
        );
        // (where it went in is bloody, on them and on their body if it kills, D-88)
        if deadly || injures {
            if let Some(part) = self.part_struck(j, at, zone) {
                self.bloody(j, part, at);
            }
        }
        if deadly {
            let bodies = self.corpses.len();
            self.kill_aboard(j, cause);
            // (a round or the blade at the head takes their body's head off, D-88)
            if zone == Zone::Head {
                self.pop_head(bodies, at, dir, by);
            }
            return true;
        }
        if self.players[j].mode == Mode::Walk {
            self.players[j].vel += push;
        }
        if injures {
            self.injure(j, cause, false);
        }
        false
    }

    /// Player `j` injured by `cause` (a bite if `bite`): dead in `INJURY_SECS`, or turned in the
    /// world's `turn_secs` (D-139), unless healed at the hospital; already injured, the clock runs
    /// on as it was. A bite's message tells the page to redden and warp the view as the turn comes.
    pub(crate) fn injure(&mut self, j: usize, cause: Cause, bite: bool) {
        let id = self.players[j].id;
        let secs = if bite {
            self.settings.get(settings::K::TurnSecs)
        } else {
            INJURY_SECS
        };
        let until = self.tick + (secs / DT).round() as u64;
        let h = self.pvp.entry(id).or_default();
        if h.injury.is_some() {
            return;
        }
        h.injury = Some(Injury { until, cause, bite });
        println!(
            "play: player {id} injured ({}{}): {secs} s unless healed at the hospital or landed on its roof",
            cause.word(),
            if bite { ", bitten" } else { "" }
        );
        let msg = json!({"t": "hurt", "v": INJURY_RED, "for": secs, "bite": bite});
        let _ = self.players[j].tx.send(Out::Text(msg.to_string()));
    }

    /// Whether player `j` sits in an open vehicle (every jeep, the beam jeeps among them, the
    /// motorbike and the track car, D-110): within a zombie's or a spider's reach (D-86). A
    /// closed car (the sedan, the police car, the muscle car, the dually, the cyber truck) keeps
    /// them out of a spider's; a zombie reaches in through a broken window (D-101,
    /// `open_bites`).
    pub(crate) fn open_seat(&self, j: usize) -> bool {
        match self.aboard(j) {
            Some(Car::Jolt(slot)) => {
                matches!(
                    self.vehs[slot].model,
                    "jeep" | "jeep2" | "motorbike" | "trackcar" | "ebike"
                )
            }
            Some(Car::Beam(c)) => self.beams[c].model.starts_with("jeep"),
            None => false,
        }
    }

    /// The middles of player `j`'s body as drawn (in a car: where it sits).
    pub(crate) fn body_points(&self, j: usize) -> Vec<Vec3> {
        self.body_of(j, None).iter().map(|p| p.at).collect()
    }

    /// Each tick: zombies take hold of those in open vehicles they reach, as they do those on
    /// foot (D-18, from the head to the nearest of you), and bite them when held long enough
    /// (D-84's bite); and of those in a closed car the same way through a broken window
    /// (D-101): only a point of them with nothing of the car between it and the zombie's head
    /// counts, so an intact pane or the body keeps them out.
    pub(crate) fn open_bites(&mut self) {
        // (since D-185 the bite is contact wherever they are, `bite::contact_bites`; but seated in
        // an open vehicle or behind a broken window, the owner, 2026-11-24: "attempt reach to
        // bite": a zombie attempting the reach there, its head and arms going in, bites by this
        // rule too, bite5)
        let today = self.bite.today;
        let grab = self.settings.get(settings::K::GrabRange);
        let after = self.settings.get(settings::K::BiteAfter);
        let heads: Vec<(BodyId, Vec3)> = self
            .zombies
            .iter()
            .filter(|z| z.settle == 0 && z.brain.is_some() && !z.body.spec.parts[h::HEAD].cut)
            .map(|z| {
                (
                    z.body.parts[h::PELVIS],
                    State::read(&self.world, &z.body).pos[h::HEAD],
                )
            })
            .collect();
        let mut bitten = Vec::new();
        for j in 0..self.players.len() {
            let id = self.players[j].id;
            // (nor in the hospital's refuge, D-86)
            let refuge = self.refuge();
            let sheltered = refuge.is_some_and(|r| r.has(self.body_at_feet(j)));
            let open = self.open_seat(j);
            let closed = match self.aboard(j) {
                Some(Car::Jolt(slot)) if !open && self.closed_car(slot) => Some(slot),
                _ => None,
            };
            if (!open && closed.is_none()) || sheltered {
                if today && let Some(h) = self.pvp.get_mut(&id) {
                    h.held = 0.0;
                }
                self.bite.reach_held.remove(&id);
                continue;
            }
            let pts = self.body_points(j);
            // (contact's rule: only the zombies attempting the reach at them, `bite::lunges`)
            let attempting: Option<Vec<BodyId>> = (!today).then(|| {
                self.bite
                    .lunges
                    .iter()
                    .filter(|l| l.1 == id)
                    .map(|l| l.0)
                    .collect()
            });
            // (in a closed car, only through a gap in it, a broken window: its head, or a fist
            // come in through it, D-101)
            let holding = if today {
                self.pvp.get(&id).is_some_and(|h| h.held > 0.0)
            } else {
                self.bite.reach_held.get(&id).is_some_and(|h| *h > 0.0)
            };
            let reached = match closed {
                Some(slot) => self.reached_in_by(slot, j, grab, holding, attempting.as_deref()),
                None => {
                    heads
                        .iter()
                        .filter(|(k, _)| attempting.as_ref().is_none_or(|a| a.contains(k)))
                        .flat_map(|(_, z)| pts.iter().map(move |p| z.distance(*p)))
                        .fold(f32::MAX, f32::min)
                        < grab
                }
            };
            #[cfg(test)]
            if self.tick.is_multiple_of(15) && std::env::var_os("BITE_TRACE").is_some() {
                let near = heads
                    .iter()
                    .filter(|(k, _)| attempting.as_ref().is_none_or(|a| a.contains(k)))
                    .flat_map(|(_, z)| pts.iter().map(move |p| z.distance(*p)))
                    .fold(f32::MAX, f32::min);
                eprintln!(
                    "REACHTRACE {:.2} s player {j}: attempting {:?}, the nearest head to their body's middles {near:.2} m (reach {grab:.2}), reached {reached}, held {:.2}",
                    self.tick as f32 * DT,
                    attempting.as_ref().map(|a| a.len()),
                    self.bite.reach_held.get(&id).copied().unwrap_or(0.0)
                );
            }
            // (contact's own hold runs in `pvp.held`, so the reach keeps its own, bite5)
            let held = if today {
                &mut self.pvp.entry(id).or_default().held
            } else {
                self.bite.reach_held.entry(id).or_default()
            };
            if reached {
                *held += DT;
                if *held >= after {
                    *held = 0.0;
                    // (the head it bit with: the nearest of those attempting, bite5)
                    let d = |z: &Vec3| pts.iter().map(|p| z.distance(*p)).fold(f32::MAX, f32::min);
                    let by = heads
                        .iter()
                        .filter(|(k, _)| attempting.as_ref().is_none_or(|a| a.contains(k)))
                        .min_by(|a, b| d(&a.1).total_cmp(&d(&b.1)))
                        .copied();
                    // (logged as contact's bites are, for the tests: the head's distance to the
                    // nearest middle of them, the reach's hold)
                    #[cfg(test)]
                    if let (false, Some((k, z))) = (today, by) {
                        self.bite.log.push((self.tick, id, k, d(&z), after, false));
                    }
                    bitten.push((j, by.map(|b| b.1).filter(|_| !today)));
                }
            } else {
                *held = (*held - 2.0 * DT).max(0.0);
            }
        }
        for (j, by) in bitten {
            println!(
                "play: player {} bitten in a {}",
                self.players[j].id,
                match self.aboard(j) {
                    Some(Car::Jolt(s)) if self.closed_car(s) => "closed car, through its window",
                    _ => "open vehicle",
                }
            );
            let at = self.body_at_feet(j) + Vec3::Y * 1.2;
            self.event("grab", at, json!({}));
            // (blood from where its head went in, D-88)
            self.chomp_by(j, by);
            self.injure(j, Cause::Creature, true);
        }
    }

    /// Whether player `j` is injured.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn injured(&self, j: usize) -> bool {
        self.pvp
            .get(&self.players[j].id)
            .is_some_and(|h| h.injury.is_some())
    }

    /// Whether player `j` stands in the hospital's lobby.
    pub(crate) fn in_lobby(&self, j: usize) -> bool {
        let (Some(hosp), Some(feet)) = (
            self.city.hospital.as_ref(),
            self.players[j]
                .character
                .and_then(|c| self.world.character(c).ok())
                .map(|c| Vec3::from(c.position())),
        ) else {
            return false;
        };
        let [x0, z0, x1, z1] = hosp.lobby;
        let (lx, hx, lz, hz) = (x0.min(x1), x0.max(x1), z0.min(z1), z0.max(z1));
        feet.x >= lx && feet.x <= hx && feet.z >= lz && feet.z <= hz && feet.y < 2.5
    }

    /// Each tick: the injured in the hospital's lobby healed; those whose time is up dead, the
    /// bitten turned. (A test hook, as `PLAY_START`: `PLAY_ZOMBIE_AT=x,z` sets a city zombie
    /// down there the first tick someone is on; `x,z,s`, not before the server's `s`th second, so
    /// a page that takes a while to load is there for it, D-88; several, `;` between, all at the
    /// first one's second, for D-97's pictures.)
    pub(crate) fn tend_wounds(&mut self) {
        let tick = self.tick;
        self.open_bites();
        self.rise_turned();
        let hook: Option<Vec<Vec<Option<f32>>>> = std::env::var("PLAY_ZOMBIE_AT").ok().map(|v| {
            v.split(';')
                .map(|one| {
                    one.split(',')
                        .map(|x| x.trim().parse::<f32>().ok())
                        .collect::<Vec<_>>()
                })
                .collect()
        });
        let due = hook
            .as_ref()
            .and_then(|h| h.first())
            .and_then(|h| h.get(2).copied().flatten())
            .is_none_or(|s| tick as f32 * DT >= s);
        if !self.players.is_empty() && !self.zombie_hook && due {
            self.zombie_hook = true;
            for h in hook.unwrap_or_default() {
                let Some(at) = (match (h.first(), h.get(1)) {
                    (Some(Some(x)), Some(Some(z))) => Some((*x, *z)),
                    _ => None,
                }) else {
                    continue;
                };
                let floor = self.floor_at(at.0, at.1, 2.5);
                let _ = self.spawn_zombie_of(0, Vec3::new(at.0, floor, at.1), 0.0);
                println!(
                    "play: PLAY_ZOMBIE_AT: a zombie at ({:.1}, {:.1})",
                    at.0, at.1
                );
            }
        }
        let mut healed = Vec::new();
        let mut ended = Vec::new();
        for j in 0..self.players.len() {
            let id = self.players[j].id;
            let Some(injury) = self.pvp.get(&id).and_then(|h| h.injury) else {
                continue;
            };
            if matches!(self.players[j].mode, Mode::Dead { .. }) {
                self.pvp.entry(id).or_default().injury = None;
            } else if self.in_lobby(j) || self.driven_in(j) {
                healed.push((j, "at the hospital"));
            } else if let Some(pad) = self
                .landed_aboard(j)
                .filter(|&p| self.city.helipads[p].heals)
            {
                // (landed on the hospital's roof in the helicopter, its pilot and its passenger,
                // D-138; the other pads heal nobody)
                healed.push((j, self.city.helipads[pad].name));
            } else if tick >= injury.until {
                ended.push((j, injury));
            }
        }
        for (j, place) in healed {
            let id = self.players[j].id;
            self.pvp.entry(id).or_default().injury = None;
            // (and washed, D-88)
            self.clean(j);
            let at = self.body_at_feet(j);
            println!("play: player {id} healed {place}");
            self.event("healed", at + Vec3::Y * 1.2, json!({"by": id}));
            let _ = self.players[j]
                .tx
                .send(Out::Text(json!({"t": "healed"}).to_string()));
        }
        for (j, injury) in ended {
            self.pvp.entry(self.players[j].id).or_default().injury = None;
            if injury.bite {
                self.turn(j);
            } else {
                println!(
                    "play: player {} died of an injury ({})",
                    self.players[j].id,
                    injury.cause.word()
                );
                self.kill_aboard(j, injury.cause);
            }
        }
    }

    /// The helipad the helicopter player `j` is aboard (flying it or riding in it) is down on
    /// (`heli::landed_on`, D-138).
    pub(crate) fn landed_aboard(&self, j: usize) -> Option<usize> {
        match self.aboard(j)? {
            Car::Jolt(slot) => self.landed_on(slot),
            Car::Beam(_) => None,
        }
    }

    /// Where player `j`'s feet are (their body's, in a car).
    pub(crate) fn body_at_feet(&self, j: usize) -> Vec3 {
        self.players[j]
            .character
            .and_then(|c| self.world.character(c).ok())
            .map(|c| Vec3::from(c.position()))
            .or_else(|| {
                self.players[j]
                    .stride
                    .pose
                    .as_ref()
                    .map(|p| p[h::PELVIS].0 - Vec3::Y * 0.9)
            })
            .unwrap_or(Vec3::ZERO)
    }

    /// Player `j`'s bite has run its time: they die (creature) without the gore of a death
    /// (D-84's addition, the owner: "if you get turned into a zombie, you shouldn't get the gore
    /// animation"): their body slumps where they stood and lies `TURN_LIE` s, darkening on the
    /// page, then a city zombie takes its place as it lies and gets up (`rise_turned`).
    pub(crate) fn turn(&mut self, j: usize) {
        let id = self.players[j].id;
        let yaw = self.players[j].input.yaw;
        let feet = self.body_at_feet(j);
        let bodies = self.corpses.len();
        self.kill_aboard_as(j, Cause::Creature, true);
        let pelvis = (self.corpses.len() > bodies)
            .then(|| self.corpses.last().map(|b| b.parts[h::PELVIS]))
            .flatten()
            .and_then(|b| self.objs.iter().position(|o| o.alive && o.body == Some(b)));
        match pelvis {
            Some(pelvis) => {
                println!("play: player {id} is turning");
                let at = self.tick + (TURN_LIE / DT).round() as u64;
                self.turnings.push(Turning {
                    id,
                    pelvis,
                    at,
                    yaw,
                    feet,
                });
            }
            None => {
                if let Err(e) = self.spawn_zombie_of(0, feet, yaw) {
                    eprintln!("play: a turned player's zombie: {e}");
                }
            }
        }
    }

    /// Each tick: a bitten one's body that has lain `TURN_LIE` s is taken away and a city zombie
    /// is made in its place, each part where the body's is and turned as it is (the zombie's own
    /// build, laid out from the pelvis by its own joints), still and with its motors off, its
    /// brain told it is down: it lies a moment and gets up with its get-up skill, as a zombie
    /// knocked down does. Their player, still watching, watches it. A body moved into the
    /// hospital's refuge (D-86), or gone (erased), stands a zombie up just outside it, or where
    /// they stood, as before.
    pub(crate) fn rise_turned(&mut self) {
        if self.turnings.is_empty() {
            return;
        }
        let tick = self.tick;
        let (due, wait): (Vec<Turning>, Vec<Turning>) = std::mem::take(&mut self.turnings)
            .into_iter()
            .partition(|t| tick >= t.at);
        self.turnings = wait;
        for t in due {
            let body = self
                .objs
                .get(t.pelvis)
                .filter(|o| o.alive)
                .and_then(|o| o.body)
                .and_then(|b| self.corpses.iter().position(|c| c.parts.contains(&b)))
                .map(|c| self.corpses.remove(c));
            let (stand, lying) = match body {
                Some(body) => {
                    let s = State::read(&self.world, &body);
                    for &part in &body.parts {
                        if let Some(o) = self
                            .objs
                            .iter()
                            .position(|o| o.alive && o.body == Some(part))
                        {
                            self.remove_obj(o);
                        }
                    }
                    if let Err(e) = self.world.remove_ragdoll(body.id) {
                        eprintln!("play: a turned body: {e}");
                    }
                    let at = s.pos[h::PELVIS];
                    let out = self.outside_refuge(at);
                    let floor = self.floor_at(out.x, out.z, out.y + 1.0);
                    let lies = (out - at).with_y(0.0).length() < 1e-3;
                    (out.with_y(floor), lies.then_some((s, body.spec.clone())))
                }
                None => {
                    let out = self.outside_refuge(t.feet);
                    (out.with_y(self.floor_at(out.x, out.z, out.y + 1.0)), None)
                }
            };
            if let Err(e) = self.spawn_zombie_of(0, stand, t.yaw) {
                eprintln!("play: a turned player's zombie: {e}");
                continue;
            }
            let z = self.zombies.len() - 1;
            if let Some((s, spec)) = lying {
                self.lay_as(z, &s, &spec);
            }
            let zs = State::read(&self.world, &self.zombies[z].body);
            let head = self.zombies[z].body.parts[h::HEAD];
            println!(
                "play: player {} turned: a zombie {} at ({:.1}, {:.1})",
                t.id,
                if self.zombies[z].settle == 0 {
                    "lies"
                } else {
                    "stands"
                },
                zs.pos[h::PELVIS].x,
                zs.pos[h::PELVIS].z
            );
            self.event(
                "turned",
                zs.pos[h::CHEST],
                json!({"by": t.id, "lies": self.zombies[z].settle == 0}),
            );
            // (their player, still watching, watches the zombie they became)
            let obj = self
                .objs
                .iter()
                .rposition(|o| o.alive && o.body == Some(head));
            if let (Some(k), Some(obj)) = (self.players.iter().position(|p| p.id == t.id), obj) {
                if let Mode::Dead { t, .. } = self.players[k].mode {
                    self.players[k].mode = Mode::Dead { obj, t };
                }
            }
        }
    }

    /// Zombie `z` (just made) laid out as the body `s` (built to `spec`) lies: its pelvis where
    /// that one's is, each part turned as that one's is and placed by the zombie's own joints
    /// out from it, lifted so it reaches no lower than that body did; still, motors off, down.
    fn lay_as(&mut self, z: usize, s: &State, spec: &h::Spec) {
        let zs = self.zombies[z].body.spec.clone();
        let mut at = [Vec3::ZERO; h::PART_COUNT];
        at[h::PELVIS] = s.pos[h::PELVIS];
        for i in 1..h::PART_COUNT {
            let p = h::PARTS[i].parent.expect("a part with a parent") as usize;
            let joint = at[p]
                + s.rot[p]
                    * (h::bind_rotation(p).inverse() * (zs.parts[i].joint - zs.parts[p].centre));
            at[i] = joint
                + s.rot[i]
                    * (h::bind_rotation(i).inverse() * (zs.parts[i].centre - zs.parts[i].joint));
        }
        let low = |pos: &[Vec3], sp: &h::Spec| {
            (0..h::PART_COUNT)
                .map(|i| pos[i].y - lab::learn::part_reach(sp, i))
                .fold(f32::INFINITY, f32::min)
        };
        let lift = (low(&s.pos, spec) - low(&at, &zs)).max(0.0) + 0.01;
        let parts = self.zombies[z].body.parts.clone();
        for (i, &part) in parts.iter().enumerate() {
            if let Ok(mut b) = self.world.body_mut(part) {
                let _ = b.set_position(v3(at[i] + Vec3::Y * lift), oxijolt::Activation::Activate);
                let _ = b.set_rotation(s.rot[i].into(), oxijolt::Activation::Activate);
                let _ = b.set_linear_velocity(Vec3::ZERO.into());
                let _ = b.set_angular_velocity(Vec3::ZERO.into());
            }
        }
        if let Ok(mut r) = self.world.ragdoll_mut(self.zombies[z].body.id) {
            r.stop_motors();
        }
        let zb = &mut self.zombies[z];
        zb.settle = 0;
        if let Some(br) = zb.brain.as_mut() {
            br.down();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guns::{Gun, Kind};

    /// A game with `n` players on a floor of their own at x = 1000, away from the horde.
    fn far(n: usize) -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..n {
            let (tx, rx) = mpsc::channel();
            std::mem::forget(rx);
            g.join(tx);
        }
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(400.0, 1.0, 400.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        g
    }

    fn put(g: &mut Game, k: usize, at: Vec3) {
        let cid = g.players[k].character.expect("on foot");
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(at.with_y(0.05)))
            .unwrap();
        g.players[k].vel = Vec3::ZERO;
    }

    fn feet_of(g: &Game, k: usize) -> Vec3 {
        Vec3::from(
            g.world
                .character(g.players[k].character.expect("on foot"))
                .unwrap()
                .position(),
        )
    }

    fn dead(g: &Game, k: usize) -> bool {
        matches!(g.players[k].mode, Mode::Dead { .. })
    }

    /// Where player `k`'s part `part` is drawn now.
    fn part_at(g: &Game, k: usize, part: usize) -> Vec3 {
        g.players[k].stride.pose.as_ref().expect("a pose")[part].0
    }

    /// Player `k` fires their gun once, down the sights at `at` (ready, no wait).
    fn shoot(g: &mut Game, k: usize, at: Vec3) {
        if let Some(gun) = g.players[k].gun.as_mut() {
            gun.ready = true;
            gun.mag = gun.mag.max(1);
        }
        g.players[k].fire_at = 0;
        g.players[k].reload_at = 0;
        g.players[k].arms.pump_at = 0;
        let eye = feet_of(g, k) + Vec3::Y * (HEIGHT - 0.18);
        let d = at - eye;
        let (yaw, pitch) = ((-d.x).atan2(-d.z), d.y.atan2(d.with_y(0.0).length()));
        let i = &mut g.players[k].input;
        i.aim = true;
        i.yaw = yaw;
        i.pitch = pitch;
        i.aimed = Some([yaw, pitch]);
        i.clicks += 1;
        g.step();
        // (a round that flies: until it is down, D-198)
        g.land_rounds(60);
    }

    const ZONES: [(&str, usize); 4] = [
        ("head", h::HEAD),
        ("chest", h::CHEST),
        ("arm", h::UPPER_ARM_L),
        ("leg", h::THIGH_L),
    ];

    /// D-84: each gun at each zone of a player standing `d` m off: the head and the chest kill,
    /// an arm or a leg injures. Four players in a row, one a zone, each shot once at the middle
    /// of that part as drawn.
    #[test]
    fn each_gun_at_each_zone_of_a_player() {
        let mut out = Vec::new();
        for (kind, d) in [
            (Kind::Pistol, 8.0),
            (Kind::Rifle, 30.0),
            (Kind::Shotgun, 4.0),
        ] {
            let mut g = far(5);
            put(&mut g, 0, Vec3::new(1000.0, 0.0, 0.0));
            for k in 1..5 {
                put(
                    &mut g,
                    k,
                    Vec3::new(1000.0 + (k as f32 - 2.5) * 3.0, 0.0, -d),
                );
                g.players[k].input.yaw = std::f32::consts::PI;
            }
            g.players[0].gun = Some(Gun::full(kind));
            g.players[0].slot = 1;
            for _ in 0..30 {
                g.step();
            }
            for (k, (name, part)) in ZONES.iter().enumerate() {
                let k = k + 1;
                g.events.clear();
                let at = part_at(&g, k, *part);
                shoot(&mut g, 0, at);
                let zone = g
                    .events
                    .iter()
                    .find(|e| e["k"] == "strike" && e["player"] == g.players[k].id)
                    .and_then(|e| e["zone"].as_str().map(str::to_string));
                let (died, hurt) = (dead(&g, k), g.injured(k));
                println!(
                    "WOUND the {} at {d} m, aimed at the {name}: struck in the {zone:?}; dead {died}, injured {hurt}",
                    kind.spec().name
                );
                out.push((kind, *name, died, hurt));
            }
        }
        for (kind, name, d, i) in out {
            let deadly = name == "head" || name == "chest";
            assert!(d == deadly && i == !deadly, "{kind:?} at the {name}");
        }
    }

    /// D-84: shot in the leg, injured, still running (the owner took back the slowing: "if you are
    /// injured i think you still need to be able to run, (and bhop) to the hospital"), and dead
    /// 10 s on, counted under gun; a second limb hit does not start the clock again.
    #[test]
    fn a_leg_shot_injures_and_kills_in_ten_seconds() {
        let mut g = far(2);
        let id = g.players[1].id;
        g.set_name(id, "Bo", None);
        put(&mut g, 0, Vec3::new(1000.0, 0.0, 0.0));
        put(&mut g, 1, Vec3::new(1000.0, 0.0, -8.0));
        g.players[0].gun = Some(Gun::full(Kind::Pistol));
        g.players[0].slot = 1;
        // Bo's pace running across (+x), before and after
        let pace = |g: &mut Game| {
            let i = &mut g.players[1].input;
            (i.yaw, i.f, i.run) = (-std::f32::consts::FRAC_PI_2, 1.0, true);
            for _ in 0..40 {
                g.step();
            }
            let a = feet_of(g, 1);
            for _ in 0..60 {
                g.step();
            }
            let b = feet_of(g, 1);
            g.players[1].input.f = 0.0;
            for _ in 0..30 {
                g.step();
            }
            put(g, 1, Vec3::new(1000.0, 0.0, -8.0));
            for _ in 0..10 {
                g.step();
            }
            (b - a).with_y(0.0).length()
        };
        let before = pace(&mut g);
        let at = part_at(&g, 1, h::THIGH_L);
        shoot(&mut g, 0, at);
        let shot = g.tick;
        assert!(g.injured(1) && !dead(&g, 1));
        let after = pace(&mut g);
        // another limb hit, 3 s on, does not start it again
        for _ in 0..60 {
            g.step();
        }
        let arm = part_at(&g, 1, h::UPPER_ARM_R);
        shoot(&mut g, 0, arm);
        let mut died = None;
        while died.is_none() && g.tick < shot + 900 {
            g.step();
            if dead(&g, 1) {
                died = Some((g.tick - shot) as f32 * DT);
            }
        }
        let bo = g
            .stats
            .board(&[])
            .into_iter()
            .find(|r| r.0 == "Bo")
            .map(|r| r.1)
            .unwrap_or_default();
        println!(
            "WOUND a leg shot: running {before:.2} m/s before, {after:.2} m/s injured; an arm shot 3 s later; dead {died:?} s after the first; Bo's deaths {bo:?}"
        );
        assert!(after > before * 0.9, "the injured still run");
        let died = died.expect("dead");
        assert!(
            (died - INJURY_SECS).abs() < 0.1,
            "dead at 10 s from the first"
        );
        assert_eq!((bo.gun, bo.total()), (1, 1));
    }

    /// D-84: injured, then in the hospital's lobby: healed (the red cleared on their page, a
    /// chime), and alive past the 10 s.
    #[test]
    fn the_hospital_heals() {
        let mut g = far(1);
        let (tx, rx) = mpsc::channel();
        g.players[0].tx = tx.into();
        g.injure(0, Cause::Gun, false);
        let spot = g.lobby_spot().expect("the lobby");
        let cid = g.players[0].character.unwrap();
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(v3(spot + Vec3::Y * 0.05))
            .unwrap();
        g.events.clear();
        g.step();
        let healed = !g.injured(0);
        let chime = g.events.iter().any(|e| e["k"] == "healed");
        let told: Vec<String> = rx
            .try_iter()
            .filter_map(|o| match o {
                Out::Text(t) => Some(t),
                Out::Bin(_) => None,
            })
            .filter(|t| t.contains("\"hurt\"") || t.contains("\"healed\""))
            .collect();
        for _ in 0..((INJURY_SECS + 1.0) / DT) as u32 {
            g.step();
        }
        println!(
            "WOUND injured, then in the lobby: healed {healed}, chime {chime}, told {told:?}; alive 11 s on {}",
            !dead(&g, 0)
        );
        assert!(healed && chime && !dead(&g, 0));
        assert!(told.len() == 2 && told[1].contains("healed"));
    }

    /// D-84: a zombie's bite injures; 10 s on the bitten one dies (creature), a city zombie
    /// stands up where they stood, their body is not left, and they start again in the lobby.
    /// (D-84's addition: their body lies `TURN_LIE` s first, and the zombie rises from it.)
    #[test]
    fn a_bite_turns_a_player() {
        let mut g = far(1);
        let id = g.players[0].id;
        g.set_name(id, "Cy", None);
        let at = Vec3::new(1000.0, 0.0, 0.0);
        put(&mut g, 0, at);
        g.spawn_zombie(at - Vec3::Z * 0.9, 0.0).expect("a zombie");
        let mut bitten = None;
        for t in 0..900 {
            g.step();
            if g.injured(0) {
                bitten = Some(t);
                break;
            }
        }
        assert!(bitten.is_some(), "bitten in 15 s");
        // away from it: it may hold you, it bites once
        let zombies = g.zombies.len();
        let corpses = g.corpses.len();
        let (mut died, mut rose, mut spot, mut standing) = (None, None, Vec3::ZERO, f32::MAX);
        for t in 0..((TURN_SECS + TURN_LIE + 1.0) / DT) as u32 {
            if !dead(&g, 0) {
                spot = feet_of(&g, 0);
            }
            g.step();
            if died.is_none() && dead(&g, 0) {
                died = Some(t as f32 * DT);
            }
            if rose.is_none() && g.zombies.len() > zombies {
                rose = Some(t as f32 * DT);
                standing = g
                    .zombies
                    .last()
                    .map(|z| State::read(&g.world, &z.body).pos[h::PELVIS])
                    .map_or(f32::MAX, |p| (p - spot).with_y(0.0).length());
            }
        }
        let new = g.zombies.len() == zombies + 1;
        let cy = g
            .stats
            .board(&[])
            .into_iter()
            .find(|r| r.0 == "Cy")
            .map(|r| r.1)
            .unwrap_or_default();
        for _ in 0..((DEAD_FOR + 1.0) / DT) as u32 {
            g.step();
        }
        let lobby = g.in_lobby(0);
        println!(
            "WOUND bitten {:.2} s in; dead {died:?} s later; a new zombie {new} at {rose:?} s, {standing:.2} m from where they stood; bodies left {} more; Cy's deaths {cy:?}; then in the lobby {lobby}",
            bitten.unwrap() as f32 * DT,
            g.corpses.len() as i64 - corpses as i64
        );
        assert!(died.is_some() && new && standing < 1.5 && g.corpses.len() == corpses);
        // (D-139: a bite turns in the world's `turn_secs`, 20 s, no longer `INJURY_SECS`)
        assert!(
            (died.unwrap() - TURN_SECS).abs() < 0.1,
            "turned {died:?} s after the bite"
        );
        let lay = rose.unwrap() - died.unwrap();
        assert!((lay - TURN_LIE).abs() < 0.1, "lay {lay:.2} s");
        assert_eq!((cy.creature, cy.total()), (1, 1));
        assert!(lobby);
    }

    /// D-84's addition, the owner: "if you get turned into a zombie, you shouldn't get the gore
    /// animation". A bitten player's ten seconds run out: from their death until the zombie they
    /// became is up, no gore is sent (no death's burst, no pool, no gib, no cut, no spray), only
    /// the turning and the turned; their body's parts are told to darken; the zombie rises from
    /// the body as it lay and gets up; their view watches it. A rifle round through another
    /// player's chest still sends the death's burst and the pool.
    /// Where the zombie that bites is set down against the bitten, roll `k` of twenty: its spot
    /// 0.9 m behind them, then nineteen within 0.3 m of it (a fixed scatter, angle steps of 137.5
    /// degrees), for the turning's rolls.
    fn turn_spot(k: usize) -> Vec3 {
        let a = k as f32 * 2.399_963;
        let d = 0.3 * (k as f32 / 19.0);
        Vec3::new(d * a.cos(), 0.0, d * a.sin())
    }

    /// One roll of the turning: player 0 at `at` on a floor of their own, a zombie set down 0.9 m
    /// behind them and `off` more; bitten, dead, risen: how long after rising it got up, or none
    /// in the test's time.
    fn turn_roll(at: Vec3, off: Vec3) -> Option<f32> {
        let mut g = far(1);
        put(&mut g, 0, at);
        g.spawn_zombie(at - Vec3::Z * 0.9 + off, 0.0)
            .expect("a zombie");
        for _ in 0..900 {
            g.step();
            if g.injured(0) {
                break;
            }
        }
        if !g.injured(0) {
            return None;
        }
        let zombies = g.zombies.len();
        let mut rose = None;
        for t in 0..((TURN_SECS + TURN_LIE + 30.0) / DT) as u32 {
            g.step();
            let now = t as f32 * DT;
            if rose.is_none() && g.zombies.len() > zombies {
                rose = Some(now);
            }
            if let Some(r) = rose
                && g.zombies[zombies].brain.as_ref().is_some_and(|b| b.ups > 0)
            {
                return Some(now - r);
            }
        }
        None
    }

    /// The turning's dice (D-128): twenty rolls (`turn_spot`), when each risen zombie got up.
    /// Run with the dealership's bodies in and out (`PLAY_NO_DEALER=1`).
    #[test]
    #[ignore = "a measure: cargo test -p play --release turning_dice -- --ignored --nocapture"]
    fn turning_dice() {
        let at = Vec3::new(1000.0, 0.0, 0.0);
        let rolls: Vec<Option<f32>> = (0..20).map(|k| turn_roll(at, turn_spot(k))).collect();
        let up: Vec<f32> = rolls.iter().flatten().copied().collect();
        println!(
            "TURNING DICE (PLAY_NO_DEALER {}): {} of 20 up within the test's time; each {:?}",
            std::env::var_os("PLAY_NO_DEALER").is_some(),
            up.len(),
            rolls
                .iter()
                .map(|u| u.map_or("-".to_string(), |t| format!("{t:.2}")))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_turning_plays_no_gore() {
        const GORE: [&str; 9] = [
            "bite", "dead", "gib", "cut", "chomp", "spatter", "crush", "instagib", "blood",
        ];
        let mut g = far(1);
        let at = Vec3::new(1000.0, 0.0, 0.0);
        put(&mut g, 0, at);
        g.spawn_zombie(at - Vec3::Z * 0.9, 0.0).expect("a zombie");
        for _ in 0..900 {
            g.step();
            if g.injured(0) {
                break;
            }
        }
        assert!(g.injured(0), "bitten in 15 s");
        // (the zombie that bit taken away, as remains are, so the turning is watched alone: since
        // a zombie comes back to where it last saw someone (D-177's memory, `Heard::seen`), this
        // one, up again 1.9 m from them and not seeing them, went back to them, fell beside the
        // body as it turned, lay there and died stuck (D-61) 24 s later, its pool's `dead` among
        // the turning's events; before, it searched round a point 5 m off and was gone)
        let biter = (0..g.zombies.len()).min_by(|&a, &b| {
            let d = |z: usize| {
                pose(&g.world, g.zombies[z].body.parts[h::PELVIS])
                    .map_or(f32::MAX, |p| (p.0 - at).with_y(0.0).length())
            };
            d(a).total_cmp(&d(b))
        });
        if let Some(z) = biter.map(|i| g.zombies.remove(i)) {
            for &part in &z.body.parts {
                if let Some(o) = g.objs.iter().position(|o| o.alive && o.body == Some(part)) {
                    g.objs[o].alive = false;
                    g.removed.push(o);
                }
            }
            g.world
                .remove_ragdoll(z.body.id)
                .expect("the biter taken away");
        }
        let zombies = g.zombies.len();
        let mut seen: Vec<Value> = Vec::new();
        let (mut died, mut rose, mut up) = (None, None, None);
        let mut turn_told = 0;
        let mut watching = false;
        for t in 0..((TURN_SECS + TURN_LIE + 30.0) / DT) as u32 {
            g.events.clear();
            g.step();
            let now = t as f32 * DT;
            if died.is_none() && dead(&g, 0) {
                died = Some(now);
                // (the body's parts as the pages are told them)
                turn_told = g
                    .corpses
                    .last()
                    .map(|b| {
                        b.parts
                            .iter()
                            .filter(|&&p| {
                                g.objs.iter().any(|o| {
                                    o.alive
                                        && o.body == Some(p)
                                        && o.parts[0].colour["turn"].as_f64()
                                            == Some(TURN_LIE as f64)
                                })
                            })
                            .count()
                    })
                    .unwrap_or(0);
            }
            if died.is_some() {
                seen.extend(g.events.iter().cloned());
            }
            if rose.is_none() && g.zombies.len() > zombies {
                rose = Some(now);
                let head = g.zombies[zombies].body.parts[h::HEAD];
                watching = matches!(g.players[0].mode, Mode::Dead { obj, .. }
                    if g.objs.get(obj).and_then(|o| o.body) == Some(head));
            }
            if rose.is_some()
                && up.is_none()
                && g.zombies[zombies].brain.as_ref().is_some_and(|b| b.ups > 0)
            {
                up = Some(now);
                break;
            }
        }
        let gore: Vec<&str> = seen
            .iter()
            .filter_map(|e| e["k"].as_str())
            .filter(|k| GORE.contains(k))
            .collect();
        let kinds = |k: &str| seen.iter().filter(|e| e["k"] == k).count();
        let lies = seen
            .iter()
            .find(|e| e["k"] == "turned")
            .and_then(|e| e["lies"].as_bool());
        let (d, r) = (died.expect("died"), rose.expect("rose"));
        println!(
            "TURNING dead at {d:.2} s; the zombie made {:.2} s later, lying {lies:?}, up {:?} s after that; their view on it {watching}; parts told to darken {turn_told} of {}; turning {} turned {}; gore sent {gore:?}",
            r - d,
            up.map(|u| u - r),
            h::PART_COUNT,
            kinds("turning"),
            kinds("turned")
        );
        assert!(gore.is_empty(), "gore at a turning: {gore:?}");
        assert_eq!((kinds("turning"), kinds("turned")), (1, 1));
        assert_eq!(lies, Some(true));
        assert_eq!(turn_told, h::PART_COUNT);
        assert!(watching);
        // (whether the risen zombie gets up within the time is a roll of its dice: any body made
        // before it turns them, the dealership's made at the first step among them, D-128. Over
        // twenty rolls, `turning_dice`, with the dealership's bodies in and out (`PLAY_NO_DEALER`),
        // see D-128. So its spot first, then up to two more within 0.3 m of it, each a game of
        // its own, and one of the three getting up is the claim: three rolls are not a loosening)
        let mut ups = vec![up];
        for k in 1..3 {
            if ups.iter().any(|u| u.is_some()) {
                break;
            }
            ups.push(turn_roll(at, turn_spot(k)));
        }
        println!("TURNING up after rising, roll by roll: {ups:?}");
        assert!(ups.iter().any(|u| u.is_some()), "the zombie got up");

        // (and a death by gun keeps its gore: the burst and the pool)
        let mut g = far(2);
        put(&mut g, 0, at);
        put(&mut g, 1, at - Vec3::Z * 8.0);
        g.players[1].input.yaw = std::f32::consts::PI;
        g.players[0].gun = Some(Gun::full(Kind::Pistol));
        g.players[0].slot = 1;
        for _ in 0..30 {
            g.step();
        }
        g.events.clear();
        let chest = part_at(&g, 1, h::CHEST);
        shoot(&mut g, 0, chest);
        let shot: Vec<&str> = g.events.iter().filter_map(|e| e["k"].as_str()).collect();
        println!(
            "TURNING a pistol round to the chest: dead {}; sent {shot:?}",
            dead(&g, 1)
        );
        assert!(dead(&g, 1) && shot.contains(&"bite") && shot.contains(&"dead"));
        assert!(!shot.contains(&"turning"));
    }

    /// D-84's addition, measured: turnings from twelve starts, each its body's fall and the
    /// zombie's rise from it, timed: a zombie set down 0.9 m ahead of, behind and to either side
    /// of a player, who turns at its first bite (not ten seconds on: the same hold); then with no
    /// zombie, standing, running ahead and running to the side, each two headings. For each: how
    /// far the body's pelvis lay from where they stood, whether the zombie made lay where the
    /// body lay, how long from it being made to up (the brain's), and its get-ups begun.
    #[test]
    #[ignore]
    fn turning_rise_measured() {
        let mut rows = Vec::new();
        let starts: Vec<(&str, Option<Vec3>, f32, Vec3)> = vec![
            ("bitten from ahead", Some(-Vec3::Z * 0.9), 0.0, Vec3::ZERO),
            ("bitten from behind", Some(Vec3::Z * 0.9), 0.0, Vec3::ZERO),
            (
                "bitten from the left",
                Some(-Vec3::X * 0.9),
                0.0,
                Vec3::ZERO,
            ),
            (
                "bitten from the right",
                Some(Vec3::X * 0.9),
                0.0,
                Vec3::ZERO,
            ),
            ("standing, facing -z", None, 0.0, Vec3::ZERO),
            (
                "standing, facing +x",
                None,
                -std::f32::consts::FRAC_PI_2,
                Vec3::ZERO,
            ),
            ("running ahead, -z", None, 0.0, Vec3::new(0.0, 0.0, 1.0)),
            (
                "running ahead, +x",
                None,
                -std::f32::consts::FRAC_PI_2,
                Vec3::new(0.0, 0.0, 1.0),
            ),
            (
                "running to the side, -z",
                None,
                0.0,
                Vec3::new(1.0, 0.0, 0.0),
            ),
            (
                "running to the side, +x",
                None,
                -std::f32::consts::FRAC_PI_2,
                Vec3::new(1.0, 0.0, 0.0),
            ),
            ("walking back, -z", None, 0.0, Vec3::new(0.0, 0.0, -1.0)),
            (
                "walking back, +x",
                None,
                -std::f32::consts::FRAC_PI_2,
                Vec3::new(0.0, 0.0, -1.0),
            ),
        ];
        for (name, zombie, yaw, go) in starts {
            let mut g = far(1);
            let at = Vec3::new(1000.0, 0.0, 0.0);
            put(&mut g, 0, at);
            g.players[0].input.yaw = yaw;
            if let Some(off) = zombie {
                g.spawn_zombie(at + off, 0.0).expect("a zombie");
                for _ in 0..900 {
                    g.step();
                    if g.injured(0) {
                        break;
                    }
                }
            } else {
                let i = &mut g.players[0].input;
                (i.s, i.f, i.run) = (go.x, go.z, go.z > 0.5);
                for _ in 0..90 {
                    g.step();
                }
            }
            let spot = feet_of(&g, 0);
            let zombies = g.zombies.len();
            g.turn(0);
            let pelvis = g.corpses.last().map(|b| b.parts[h::PELVIS]);
            let (mut lay, mut made, mut up, mut tries, mut was) = (f32::NAN, None, None, 0, 0.0);
            let mut gap = f32::NAN;
            for t in 0..((TURN_LIE + 30.0) / DT) as u32 {
                if g.zombies.len() == zombies {
                    if let Some(p) = pelvis.and_then(|p| pose(&g.world, p)) {
                        lay = (p.0 - spot).with_y(0.0).length();
                        gap = p.0.y;
                    }
                }
                g.step();
                let now = t as f32 * DT;
                if made.is_none() && g.zombies.len() > zombies {
                    made = Some(now);
                    let zp = State::read(&g.world, &g.zombies[zombies].body).pos[h::PELVIS];
                    gap = zp.distance(Vec3::new(zp.x, gap, zp.z));
                }
                if let Some(b) = g.zombies.get(zombies).and_then(|z| z.brain.as_ref()) {
                    if b.code() == 4.0 && was != 4.0 {
                        tries += 1;
                    }
                    was = b.code();
                    if b.ups > 0 {
                        up = made.map(|m| now - m);
                        break;
                    }
                }
            }
            println!(
                "RISE {name}: the body's pelvis {lay:.2} m from where they stood; the zombie made {made:?} s on, its pelvis {gap:.2} m off the body's height; up {up:?} s after, {tries} get-ups begun",
            );
            rows.push((name, up, tries));
        }
        let up = rows.iter().filter(|r| r.1.is_some()).count();
        let first = rows.iter().filter(|r| r.1.is_some() && r.2 == 1).count();
        let mut times: Vec<f32> = rows.iter().filter_map(|r| r.1).collect();
        times.sort_by(f32::total_cmp);
        println!(
            "RISE up in 30 s {up} of {}, at the first get-up {first}; times {:?}",
            rows.len(),
            times
        );
    }

    /// D-84 (no one is safe): a rifle round through a sedan's windscreen at its driver's abdomen
    /// (the chest zone) breaks it and kills him; one into its door stops there and leaves him
    /// driving.
    #[test]
    fn through_the_windscreen_not_the_door() {
        let run = |door: bool| {
            let mut g = far(2);
            let slot = g.vehs.iter().position(|v| v.model == "sedan").expect("one");
            let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
            let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
            tune(&mut file);
            g.despawn_vehicle(slot);
            let car = Vec3::new(1000.0, 0.0, 0.0);
            let slot = g
                .spawn_vehicle(model, file, group, car, 0.0, false, None)
                .unwrap();
            for _ in 0..30 {
                g.step();
            }
            g.enter_running(0, slot).expect("in");
            for _ in 0..30 {
                g.step();
            }
            let (p, r) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            // (his chest, behind the glass: seated under the roof since D-81's playtest fix, his
            // abdomen is under the windscreen's foot, his chest and head behind it)
            let driver_head = part_at(&g, 0, h::CHEST);
            let panel = |g: &Game, name: &str| {
                g.vehs[slot]
                    .built
                    .panels
                    .iter()
                    .filter(|q| q.id.contains(name) && q.weld.is_some())
                    .map(|q| g.body_at(q.body))
                    .min_by(|a, b| a.distance(driver_head).total_cmp(&b.distance(driver_head)))
            };
            let (from, aim) = if door {
                // from the driver's side, at the door's middle
                let d = panel(&g, "door")
                    .or_else(|| panel(&g, "side"))
                    .expect("a door");
                let out = (d - p).with_y(0.0).normalize();
                (d + out * 5.0, d)
            } else {
                // from ahead (+z), at his chest
                (p + r * Vec3::new(0.0, 0.0, 8.0), driver_head)
            };
            put(&mut g, 1, from);
            g.players[1].gun = Some(Gun::full(Kind::Rifle));
            g.players[1].slot = 1;
            for _ in 0..20 {
                g.step();
            }
            g.events.clear();
            shoot(&mut g, 1, aim);
            let tore: Vec<String> = g
                .events
                .iter()
                .filter(|e| e["k"] == "tear")
                .filter_map(|e| e["panel"].as_str().map(str::to_string))
                .collect();
            (dead(&g, 0), g.injured(0), tore)
        };
        let (glass_dead, _, glass_tore) = run(false);
        let (door_dead, door_hurt, door_tore) = run(true);
        println!(
            "WOUND a rifle round at a sedan's driver through its windscreen: dead {glass_dead}, glass broken {glass_tore:?}; into its door: dead {door_dead}, injured {door_hurt}, broken {door_tore:?}"
        );
        assert!(glass_dead && glass_tore.iter().any(|t| t.contains("windscreen")));
        assert!(!door_dead && !door_hurt);
    }

    /// D-84: zombies by gun and blade: only the head kills. A pistol round to its chest or its
    /// thigh, a rifle round to its thigh (the leg comes off), the shotgun close up at its legs
    /// (torn off) and the blade through an arm (off) or its chest: it lives; a pellet or a round
    /// to the head, or the blade through it: dead.
    #[test]
    fn only_the_head_kills_a_zombie() {
        let mut out = Vec::new();
        let cases: [(&str, Option<Kind>, usize); 9] = [
            ("pistol, chest", Some(Kind::Pistol), h::CHEST),
            ("pistol, thigh", Some(Kind::Pistol), h::THIGH_L),
            ("pistol, head", Some(Kind::Pistol), h::HEAD),
            ("rifle, thigh", Some(Kind::Rifle), h::THIGH_L),
            ("rifle, head", Some(Kind::Rifle), h::HEAD),
            ("shotgun, legs", Some(Kind::Shotgun), h::SHIN_L),
            ("shotgun, chest", Some(Kind::Shotgun), h::CHEST),
            ("blade, arm", None, h::UPPER_ARM_L),
            ("blade, chest", None, h::CHEST),
        ];
        for (name, kind, part) in cases {
            let mut g = crate::guns::tests::armed(Gun::full(kind.unwrap_or(Kind::Pistol)), 3.0);
            let z = g.zombies.len() - 1;
            let body = g.zombies[z].body.parts[part];
            match kind {
                Some(_) => {
                    let at = State::read(&g.world, &g.zombies[z].body).pos[part];
                    crate::guns::tests::shoot_at(&mut g, at);
                }
                None => {
                    let by = g.players[0].id;
                    g.strike(body, Vec3::X, by);
                }
            }
            for _ in 0..5 {
                g.step();
            }
            let off: Vec<&str> = (0..h::PART_COUNT)
                .filter(|&i| g.zombies[z].body.spec.parts[i].cut)
                .map(|i| h::PARTS[i].name)
                .collect();
            let alive = g.zombie_alive(z);
            println!("WOUND zombie, {name}: alive {alive}, off {off:?}");
            out.push((name, alive));
        }
        let mut g = crate::guns::tests::armed(Gun::pistol(), 3.0);
        let z = g.zombies.len() - 1;
        let by = g.players[0].id;
        let head = g.zombies[z].body.parts[h::HEAD];
        g.strike(head, Vec3::X, by);
        println!("WOUND zombie, blade, head: alive {}", g.zombie_alive(z));
        out.push(("blade, head", g.zombie_alive(z)));
        for (name, alive) in out {
            assert_eq!(alive, !name.ends_with("head"), "{name}");
        }
    }

    /// `model` set down at x = 1000 with player 0 at its wheel (a Jolt one).
    fn at_wheel(g: &mut Game, model: &str, at: Vec3) -> usize {
        let slot = g.vehs.iter().position(|v| v.model == model).expect("one");
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        let slot = g
            .spawn_vehicle(model, file, group, at, 0.0, false, None)
            .unwrap();
        for _ in 0..30 {
            g.step();
        }
        g.enter_running(0, slot).expect("in");
        for _ in 0..10 {
            g.step();
        }
        slot
    }

    /// D-86: a zombie set down beside the driver's seat of an open jeep bites him (injured, a
    /// bite); beside a closed sedan's it must break a window first (D-101): no bite while the
    /// glass between them is whole.
    #[test]
    fn zombies_bite_in_open_vehicles_not_closed() {
        let mut out = Vec::new();
        for model in ["jeep2", "sedan"] {
            let mut g = far(1);
            at_wheel(&mut g, model, Vec3::new(1000.0, 0.0, 0.0));
            let chest = part_at(&g, 0, h::CHEST);
            let (p, r) = g.car_pose(g.aboard(0).unwrap()).unwrap();
            // (outside, on the driver's side, facing him)
            let side = (chest - p).dot(r * Vec3::X).signum();
            let at = chest.with_y(0.0) + r * Vec3::X * side * 0.9;
            g.spawn_zombie(at, 0.0).expect("a zombie");
            let (mut bitten, mut broke) = (None, None);
            for t in 0..600 {
                g.step();
                if broke.is_none() && g.windows.log.iter().any(|b| b.broke) {
                    broke = Some(t as f32 * DT);
                }
                if g.injured(0) {
                    bitten = Some(t as f32 * DT);
                    break;
                }
            }
            println!(
                "WOUND a zombie beside the driver of a {model}: bitten {bitten:?} s on, a window broken {broke:?} s on"
            );
            out.push((bitten, broke));
        }
        assert!(out[0].0.is_some());
        let (bitten, broke) = out[1];
        assert!(bitten.is_none_or(|b| broke.is_some_and(|k| k < b)));
    }

    /// D-86: a spider beside a motorbike's rider bites him (dead, creature); the cyber truck's
    /// driver is out of reach of a rifle round at his chest through its glass (it stops there),
    /// and of the blade.
    #[test]
    fn a_spider_bites_a_rider_and_the_cyber_is_sealed() {
        let mut g = far(1);
        let id = g.players[0].id;
        g.set_name(id, "Di", None);
        at_wheel(&mut g, "motorbike", Vec3::new(1000.0, 0.0, 0.0));
        let chest = g
            .body_points(0)
            .iter()
            .copied()
            .fold(Vec3::ZERO, |a, p| a + p)
            / g.body_points(0).len().max(1) as f32;
        g.spawn_spider(chest.with_y(0.0) + Vec3::Z * 1.2, std::f32::consts::PI)
            .expect("a spider");
        let mut died = None;
        for t in 0..600 {
            g.step();
            if dead(&g, 0) {
                died = Some(t as f32 * DT);
                break;
            }
        }
        let di = g
            .stats
            .board(&[])
            .into_iter()
            .find(|r| r.0 == "Di")
            .map(|r| r.1)
            .unwrap_or_default();
        // the cyber truck
        let mut c = far(2);
        let slot = at_wheel(&mut c, "cyber", Vec3::new(1000.0, 0.0, 0.0));
        let (p, r) = pose(&c.world, c.vehs[slot].built.chassis).unwrap();
        let target = part_at(&c, 0, h::CHEST);
        put(&mut c, 1, p + r * Vec3::new(0.0, 0.0, 8.0));
        c.players[1].gun = Some(Gun::full(Kind::Rifle));
        c.players[1].slot = 1;
        for _ in 0..20 {
            c.step();
        }
        c.events.clear();
        shoot(&mut c, 1, target);
        let sparks = crate::flight::tests::sparks_in(&c.events) > 0;
        let tore = c.events.iter().any(|e| e["k"] == "tear");
        let reach = c.body_of(0, Some(1)).len();
        println!(
            "WOUND a spider beside a motorbike's rider: dead {died:?} s on, Di's deaths {di:?}; a rifle round at a cyber truck's driver through its glass: his state dead {} injured {}, sparks {sparks}, glass broken {tore}; his body within reach from outside: {reach} pieces",
            dead(&c, 0),
            c.injured(0)
        );
        assert!(died.is_some() && di.creature == 1);
        assert!(!dead(&c, 0) && !c.injured(0) && sparks && !tore && reach == 0);
    }
}
