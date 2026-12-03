//! A zombie's bite is contact (D-185). The owner, 2026-11-15: "zombies need the same physical
//! attack too, no kill by distance. i think they should move their head toward any part of you,
//! and if they get a 'bite' on you, 1-2 seconds? then it [goes] red like usual, i just want to make
//! sure it isn't just proximity, i want contact. either on the ground at your feet, or lunging
//! head first at your body". The spiders' bite went the same way in D-182.
//!
//! Before, a zombie took hold of you when its head came within the world's `grab_range` (0.75 m)
//! of a line from your shins to your head, kept hold to 1.5 m, and bit after `bite_after` (1.2 s);
//! seated, its head within 0.75 m of your body's drawn middles; behind a broken window its head,
//! or its fist, within reach through the hole. Lying down, motors off, it bit as well.
//!
//! - **Contact**: its head (its mouth: the head's own body, as its spec shapes it) touches your
//!   body: on foot your body as drawn (the posed parts everyone sees and rounds hit: the capsule
//!   you walk in is 0.3 m round, fatter than you are drawn, and a zombie's head pressed on it stood
//!   0.2 to 0.3 m off your drawn body, so your character does not collide with zombies' heads,
//!   `heads`, and its head goes in to you; its body stays out); in a seat the body that sits there
//!   for you (D-171); on a bike with no seat body, your drawn parts. Touching is the
//!   two surfaces within `CONTACT` m (`head_gap`): Jolt keeps them apart, so a head pressed to you
//!   stands at about nothing. Through a closed car only where its head gets in: the glass is a
//!   panel, so only a broken window lets it.
//! - **The hold**: its head on you, and `bite_after` s (the world's) later, its head on you within
//!   the last `GRACE` s, bites, and you go red as before (`injure`, D-84). The hold is the time
//!   since its head first touched you; it is kept while its head or its body is on you (its hold,
//!   below), and lost when neither has been for `GRACE` s (you pull away, punch it off, shove it):
//!   then it starts again from nothing. A head going in at you comes on and off as both move (on a
//!   few tenths of a second at a time, off for up to half a second, a standing zombie's head back
//!   off you for good a second in), so its head on you the whole hold was not the rule.
//! - **Its hold on you**: its chest, an arm or a hand of its touching you (the same `CONTACT`) has
//!   hold of you: slowed and drawn toward its head as D-18's grab had you, while its body or its
//!   head is on you (lost after `GRACE`). Its head pressed on a standing player otherwise came and went off them (2.5 to
//!   17 cm, a tick or two at its nearest) and never held: the character keeps itself off what
//!   presses into it.
//! - **The lunge**: a zombie with hold of you, or after you in a vehicle (it sees or feels you,
//!   D-179) with its head within twice the world's `grab_range` of the nearest part of you (not
//!   while you are shut in a closed car with its glass whole), turns its trunk, its face and its
//!   arms toward that part (D-88's lean, `gore::lean_by`), eased in over `LUNGE_IN` s and held
//!   while it holds you or its head is on you (on foot, leaning as it walked in from
//!   `grab_range`, the zombies fell: it lunges once its body is on you): standing, head first at
//!   your body, its trunk bending up to `LUNGE_BEND`; crawling, at your feet and legs from the
//!   ground, its trunk and face turned up to them. One lying down, its motors off, bites only if
//!   its head lies against you.
//!
//! No distance decides a bite (`grab_range` decides only when it lunges). It drives only its own
//! joints (D-03); nothing is placed.

use super::*;
use crate::seats::Car;

/// Its head touches you within this (m): the spiders' 2 cm (D-182) and 3 cm for the character's
/// padding and its recovery (Jolt keeps a character 2 cm off what it meets, and moves it out of
/// what presses into it: a head pressed to a standing player's capsule came no nearer than 2.5 to
/// 4.1 cm, D-185).
pub(crate) const CONTACT: f32 = 0.05;
/// Its head off you no longer than this (s) keeps the hold (a head pressed on a body comes off and
/// on as both move: a standing zombie's head on a player standing still touched them a tenth or two
/// of a second at a time, off between for up to half a second, as its idle and its lean swing it,
/// and its hold never reached the bite at 0.15 or 0.3 s); longer, the hold starts again from
/// nothing. The hold is the time since its head first touched them, and the bite lands at the end
/// of it with its head on them.
pub(crate) const GRACE: f32 = 0.6;
/// Breaking free (the owner, 2026-11-16: "yes fighting or running to break free"): held, running
/// away from its head this long breaks its hold (s); a zombie struck (a fist, a round, the sword,
/// the wand's shove or its shock) or run from holds nobody for `SHAKEN` s.
pub(crate) const BREAK_RUN: f32 = 0.3;
pub(crate) const SHAKEN: f32 = 0.6;
/// The lunge eases in over this (s); its trunk bends at most `LUNGE_BEND` degrees, all of it from
/// `LUNGE_FROM` m away across the ground (D-88's bite bent 20 from 0.5 m: pressed on a player's
/// capsule its head stood 0.2 to 0.3 m off them, the spot it went for inside the capsule). At 35
/// it bit 5 of 5 players standing side on to it and 1 of 5 facing it (2.5 m off, five ways round);
/// at 50, 4 and 4 with fewer falls (45: 3 and 2; 55: 4 and 4; 60: 4 and 2), `bite_today_measured`.
pub(crate) const LUNGE_IN: f32 = 0.5;
pub(crate) const LUNGE_BEND: f32 = 50.0;
pub(crate) const LUNGE_FROM: f32 = 0.3;
/// A head lower than this over your feet (m) is low (a crawler's, one on the ground), and holding you
/// draws your feet to within `PULL_LOW` of it (D-18's grab stood you `gore::PULL_STANDS_OFF` off
/// a head, which there kept your legs from its mouth).
pub(crate) const LOW_HEAD: f32 = 0.6;
pub(crate) const PULL_LOW: f32 = 0.2;
/// Held by one standing, you are drawn to within this of its head (m, across the ground), D-18's
/// 0.55 m. Drawn in to 0.25 m (a player facing it has their drawn chest about 0.13 m before their
/// middle), it bit 2 of the 10 players it bit 6 of, and fell in 9 of the 10: the player pulled
/// into it shoved it over, as D-88 found.
pub(crate) const PULL_IN: f32 = 0.55;
/// Its arms' pull on its chest (N), off since grippy hands (`PLAY_ARM_PULL=1` this, a number that many):
/// while its hands hold someone after its head has held them and come off, on its feet, until its
/// chest is within `ARM_PULL_TO` (m) of the spot (bite5).
pub(crate) const ARM_PULL: f32 = 120.0;
pub(crate) const ARM_PULL_TO: f32 = 0.3;
/// A holding zombie whose head has been off them `GRACE` steps in for this long (s), at most
/// once in `SHUFFLE_EVERY` (bite5).
pub(crate) const SHUFFLE: f32 = 0.4;
pub(crate) const SHUFFLE_EVERY: f32 = 2.0;

/// `SHUFFLE` and `SHUFFLE_EVERY`, or `PLAY_SHUFFLE=secs,every` for a measure.
pub(crate) fn shuffle_secs() -> (f32, f32) {
    static K: std::sync::OnceLock<(f32, f32)> = std::sync::OnceLock::new();
    *K.get_or_init(|| {
        std::env::var("PLAY_SHUFFLE")
            .ok()
            .and_then(|v| {
                let (a, b) = v.split_once(',')?;
                Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
            })
            .unwrap_or((SHUFFLE, SHUFFLE_EVERY))
    })
}
/// A player's character's mass (kg, `CharacterSettings::mass` in `Game::join`).
const PLAYER_MASS: f32 = 75.0;
/// Grippy hands (bite5; the owner, 2026-11-23: "can the zombie arms pull its head closer to the
/// player when trying to bite, with grippy hands? could also help with stability from falling
/// over"): a hand that touches a player on foot holds where it touched them, a spring between
/// the hand and that point of them (`HAND_K` N/m, `HAND_C` N·s/m), at most `HAND_MOST` N, the
/// player pulled the other way; stretched past `HAND_BREAK` m it lets go. Its arms then curl
/// toward its chest on their own motors (`gore::grip_pull`), drawing it in to them by the hands.
pub(crate) const HAND_K: f32 = 1500.0;
pub(crate) const HAND_C: f32 = 60.0;
pub(crate) const HAND_MOST: f32 = 250.0;
pub(crate) const HAND_BREAK: f32 = 0.3;

/// A part's thickness about its long axis (m): a capsule's radius, a box's second half extent.
pub(crate) fn geometry_half_radius(g: &h::Geometry) -> f32 {
    match *g {
        h::Geometry::Capsule { radius, .. } => radius,
        h::Geometry::Box(b) => {
            let mut e = [b.x, b.y, b.z];
            e.sort_by(|p, q| q.total_cmp(p));
            e[1]
        }
    }
}

/// Grippy hands on (`PLAY_GRIPPY`: unset or 1 on, 0 off).
pub(crate) fn grippy() -> bool {
    std::env::var("PLAY_GRIPPY").map_or(true, |v| v.trim() != "0")
}

/// A zombie's hand holding a player (bite5): the zombie (its pelvis), which forearm, the player,
/// and where it holds them (from their feet, m).
#[derive(Clone, Copy, Debug)]
pub(crate) struct HandGrip {
    pub(crate) zombie: BodyId,
    pub(crate) part: usize,
    pub(crate) player: u32,
    pub(crate) at: Vec3,
}

/// The chest pull (`PLAY_ARM_PULL`: unset or 0 none, 1 `ARM_PULL`, else N).
pub(crate) fn arm_pull() -> f32 {
    match std::env::var("PLAY_ARM_PULL")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
    {
        Some(v) if v == 1.0 => ARM_PULL,
        Some(v) if v >= 0.0 => v,
        _ => 0.0,
    }
}
/// At someone in a vehicle a zombie lunges from this many times the world's `grab_range` (its head
/// outside a car's window stood about 0.9 m from its driver's shoulder, past the 0.75 m reach).
const SEATED_REACH: f32 = 2.0;
/// A head farther than this from a player's feet (m) is not looked at.
const NEAR: f32 = 3.0;
/// The parts whose touch holds you (its chest walked into you, its arms or hands on you): held, you
/// are slowed and drawn toward its head, and it stands at you, its head going in.
const GRIP_PARTS: [usize; 5] = [
    h::CHEST,
    h::UPPER_ARM_L,
    h::UPPER_ARM_R,
    h::FOREARM_L,
    h::FOREARM_R,
];
/// A drawn part's half thickness (m), for a rider with no body in their seat.
const DRAWN: f32 = 0.12;

/// A zombie's head on a player: the player, the zombie (its pelvis), how long it has been on them
/// and how long off (s), where its head is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hold {
    pub(crate) player: u32,
    pub(crate) zombie: BodyId,
    pub(crate) held: f32,
    lost: f32,
    pub(crate) head: Vec3,
    /// Its head on them this tick, and how long since it last was (s).
    pub(crate) on: bool,
    pub(crate) head_off: f32,
}

/// The bites going on.
#[derive(Default)]
pub(crate) struct Bites {
    pub(crate) holds: Vec<Hold>,
    /// Each zombie's hands on a player: the player, the zombie (its pelvis), how long off (s).
    pub(crate) grips: Vec<(u32, BodyId, f32)>,
    /// Each zombie lunging: its pelvis, at whom, how long (s).
    pub(crate) lunges: Vec<(BodyId, u32, f32)>,
    /// The game before D-185, for a test's comparison: a grab by distance.
    pub(crate) today: bool,
    /// A test's knob: lunging from the world's `grab_range` before anything of it touches them
    /// (walking into them leaning, the zombies fell); off, it lunges once its hands or its head
    /// are on them, as D-88's lean went with the hold.
    pub(crate) early: bool,
    /// Tests' knobs (D-185's measures): the lunge's most bend (degrees) and the stand-off it draws
    /// one it holds to (m), when set; else `LUNGE_BEND` and `PULL_IN`.
    pub(crate) bend: Option<f32>,
    pub(crate) pull: Option<f32>,
    /// Its arms' pull while its hands hold someone and its head is not on them (N, bite5; 0 none,
    /// `arm_pull`).
    pub(crate) arm_pull: f32,
    /// Grippy hands on (bite5, `grippy`), and the hands holding someone now.
    pub(crate) grippy: bool,
    pub(crate) hands: Vec<HandGrip>,
    /// The reach's hold on each seated player (s, by id), the owner's "attempt reach to bite"
    /// (`wounds::open_bites`, bite5).
    pub(crate) reach_held: HashMap<u32, f32>,
    /// Each holding zombie's shuffle in: until when it steps, and when it may step again (ticks,
    /// by its pelvis; bite5).
    pub(crate) shuffle: HashMap<BodyId, (u64, u64)>,
    /// The learned bite (D-185's night, `lab::bite`), when switched on (`PLAY_BITE_POLICY`, a GMPL
    /// path under the repo; off by default until a policy is good): the brains of whole zombies
    /// made from then on hand their bodies to it near whoever they are after.
    pub(crate) learned: Option<&'static Policy>,
    /// Zombies shaken off (struck, or run from): their pelvis and the tick they may hold again.
    pub(crate) shaken: Vec<(BodyId, u64)>,
    /// Each held player running from it, and for how long (s).
    pub(crate) breaking: Vec<(u32, f32)>,
    /// Each bite, for the tests: the tick, the player, the zombie, its head's gap to them at the
    /// bite (m), the hold (s), from low (its head under their hips).
    #[cfg(test)]
    pub(crate) log: Vec<(u64, u32, BodyId, f32, f32, bool)>,
}

/// The shortest distance between segments `a0`–`a1` and `b0`–`b1`.
pub(crate) fn segments(a0: Vec3, a1: Vec3, b0: Vec3, b1: Vec3) -> f32 {
    let (d1, d2, r) = (a1 - a0, b1 - b0, a0 - b0);
    let (a, e, f) = (d1.dot(d1), d2.dot(d2), d2.dot(r));
    let (s, t) = if a <= 1e-9 && e <= 1e-9 {
        (0.0, 0.0)
    } else if a <= 1e-9 {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = d1.dot(r);
        if e <= 1e-9 {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = d1.dot(d2);
            let den = a * e - b * b;
            let mut s = if den > 1e-9 {
                ((b * f - c * e) / den).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
            (s, t)
        }
    };
    (a0 + d1 * s).distance(b0 + d2 * t)
}

/// A part's shape as a capsule: its segment's two ends about its middle and its radius (a box by
/// its longest axis, its radius the next).
pub(crate) fn capsule_of(geometry: &h::Geometry, at: Vec3, rot: Quat) -> (Vec3, Vec3, f32) {
    match *geometry {
        h::Geometry::Capsule {
            half_height,
            radius,
        } => {
            let up = rot * Vec3::Y * half_height;
            (at - up, at + up, radius)
        }
        h::Geometry::Box(half) => {
            let mut axes = [(half.x, Vec3::X), (half.y, Vec3::Y), (half.z, Vec3::Z)];
            axes.sort_by(|a, b| b.0.total_cmp(&a.0));
            let along = rot * axes[0].1 * (axes[0].0 - axes[1].0).max(0.0);
            (at - along, at + along, axes[1].0)
        }
    }
}

impl Game {
    /// The gap between zombie `zi`'s head and player `j`'s body (m; at most `CONTACT` is touching):
    /// on foot, its head's shape to the character's capsule; in a seat with a body, Jolt's own
    /// distance between its head's shape and that body; on a bike with none, its head to their
    /// drawn parts. None: no body of theirs, or its head is far.
    pub(crate) fn head_gap(&self, zi: usize, j: usize) -> Option<f32> {
        let z = &self.zombies[zi];
        let (head, rot) = pose(&self.world, z.body.parts[h::HEAD])?;
        let geometry = &z.body.spec.parts[h::HEAD].geometry;
        let (h0, h1, hr) = capsule_of(geometry, head, rot);
        let p = &self.players[j];
        if let Some(c) = p.character.and_then(|c| self.world.character(c).ok()) {
            let feet = Vec3::from(c.position());
            if head.distance(feet) > NEAR {
                return None;
            }
            // (your body as drawn, the parts everyone sees and rounds hit: a zombie's head goes
            // into the capsule you walk in, which keeps its body off you, `bite::heads`)
            if let (Some(posed), Some(kit)) = (p.stride.pose.as_ref(), self.pkit.as_ref()) {
                return posed
                    .iter()
                    .enumerate()
                    .take(h::PART_COUNT)
                    .filter(|(i, (at, _))| at.is_finite() && !kit.spec.parts[*i].cut)
                    .map(|(i, &(at, rot))| {
                        let (b0, b1, br) = capsule_of(&kit.spec.parts[i].geometry, at, rot);
                        segments(h0, h1, b0, b1) - hr - br
                    })
                    .reduce(f32::min);
            }
            let (b0, b1) = (feet + Vec3::Y * RADIUS, feet + Vec3::Y * (HEIGHT - RADIUS));
            return Some(segments(h0, h1, b0, b1) - hr - RADIUS);
        }
        let seat = self.seat_of_player(j).and_then(|(car, seat)| match car {
            Car::Jolt(slot) => match seat {
                None => self.vehs.get(slot)?.seat.as_ref().map(|s| s.body),
                Some(n) => self
                    .riders
                    .iter()
                    .find(|r| r.car == car && r.n == n)
                    .and_then(|r| r.seat.as_ref().map(|s| s.body)),
            },
            Car::Beam(_) => None,
        });
        if let Some(body) = seat {
            let at = pose(&self.world, body)?.0;
            if head.distance(at) > NEAR {
                return None;
            }
            let shape = Shape::new_capsule((geometry_half(geometry)).max(0.001), hr).ok()?;
            let mid = (h0 + h1) * 0.5;
            let up = (h1 - h0).normalize_or(Vec3::Y);
            let q = Quat::from_rotation_arc(Vec3::Y, up);
            let query =
                oxijolt::CollideShape::new(&shape, v3(mid), q.into()).max_separation_distance(NEAR);
            let hits = self.world.collide_shape(&query, &QueryFilter::new()).ok()?;
            return hits
                .iter()
                .filter(|h| h.body == body)
                .map(|h| -h.penetration_depth)
                .reduce(f32::min);
        }
        // (a rider with no body in their seat: their drawn parts, each this thick)
        self.body_points(j)
            .iter()
            .map(|q| segments(h0, h1, *q, *q) - hr - DRAWN)
            .reduce(f32::min)
            .filter(|g| *g < NEAR)
    }

    /// The gap between the nearest of zombie `zi`'s chest, upper arms and forearms (`GRIP_PARTS`)
    /// and player `j`'s body on foot, the character's capsule (m); none in a seat.
    pub(crate) fn grip_gap(&self, zi: usize, j: usize) -> Option<f32> {
        let z = &self.zombies[zi];
        let c = self.players[j]
            .character
            .and_then(|c| self.world.character(c).ok())?;
        let feet = Vec3::from(c.position());
        let (b0, b1) = (feet + Vec3::Y * RADIUS, feet + Vec3::Y * (HEIGHT - RADIUS));
        GRIP_PARTS
            .into_iter()
            .filter(|&part| !z.body.spec.parts[part].cut)
            .filter_map(|part| {
                let (at, rot) = pose(&self.world, z.body.parts[part])?;
                if at.distance(feet) > NEAR {
                    return None;
                }
                let (a0, a1, r) = capsule_of(&z.body.spec.parts[part].geometry, at, rot);
                Some(segments(a0, a1, b0, b1) - r - RADIUS)
            })
            .reduce(f32::min)
    }

    /// Each tick (`bites`, D-185): every zombie's head on anyone (on foot, in a seat, through a
    /// broken window: wherever it touches them), each hold kept or lost, the bite at the end of it,
    /// and who lunges at whom.
    pub(crate) fn contact_bites(&mut self) {
        let after = self.settings.get(settings::K::BiteAfter).max(DT);
        let lunge = self.settings.get(settings::K::GrabRange);
        let refuge = self.refuge();
        let tick = self.tick;
        // (with its arms pulling, through the tick `SHAKEN` s after: one struck was held again on
        // the very tick its shake ended, bite5)
        let late = u64::from(self.bite.arm_pull > 0.0 || self.bite.grippy);
        self.bite.shaken.retain(|s| s.1 + late > tick);
        // who can be bitten: a body of theirs, not in the refuge (D-86)
        let open: Vec<usize> = (0..self.players.len())
            .filter(|&j| {
                let p = &self.players[j];
                (p.character.is_some()
                    || self.seat_of_player(j).is_some()
                    || self.aboard(j).is_some())
                    && !refuge.is_some_and(|r| r.has(self.body_at_feet(j)))
            })
            .collect();
        // every head on someone this tick, and every head lunging
        let mut touching: Vec<(usize, usize, f32, Vec3)> = Vec::new();
        let mut gripping: Vec<(usize, usize, Vec3)> = Vec::new();
        let mut lunging: Vec<(BodyId, u32)> = Vec::new();
        for zi in 0..self.zombies.len() {
            let z = &self.zombies[zi];
            if z.settle != 0 || z.brain.is_none() || z.body.spec.parts[h::HEAD].cut {
                continue;
            }
            let Some((head, _)) = pose(&self.world, z.body.parts[h::HEAD]) else {
                continue;
            };
            // (shaken off, struck or run from: it holds nobody a moment)
            let key = z.body.parts[h::PELVIS];
            let shaken = self
                .bite
                .shaken
                .iter()
                .any(|s| s.0 == key && s.1 + late > tick);
            // (held by a caster, it spares them, D-211)
            let spares = self.herd_owner(zi);
            for &j in open.iter().filter(|&&j| !shaken && Some(j) != spares) {
                let g = self.head_gap(zi, j);
                #[cfg(test)]
                if std::env::var("BITE_DEBUG").is_ok() && g.is_some_and(|g| g < 0.3) {
                    eprintln!("BITEDBG tick {tick}: zombie {zi} player {j} gap {g:?}");
                }
                if let Some(gap) = g.filter(|g| *g <= CONTACT) {
                    touching.push((zi, j, gap, head));
                }
                if self.grip_gap(zi, j).is_some_and(|g| g <= CONTACT) {
                    gripping.push((zi, j, head));
                }
            }
            // (lunging: on its feet, after someone it sees or feels, its head within reach of the
            // nearest part of them)
            let z = &self.zombies[zi];
            let on_feet = z
                .brain
                .as_ref()
                .is_some_and(|b| b.now == brain::Now::Skill && b.want != Gait::Crawl);
            // (at someone in a vehicle, through its window or over its side, from its reach as
            // D-88 leaned: nothing of it holds them there; on foot only once it does, unless a
            // test asks, `early`)
            // (not at one shut in a closed car, its glass all whole: leaning in at the glass as it
            // beat on it, it broke a sedan's window at fewer of D-101's places, and later)
            let seated = z.eyes.on.is_some_and(|on| match self.aboard(on.k) {
                Some(Car::Jolt(s)) if self.closed_car(s) => self.panes(s).iter().any(|p| !p.whole),
                Some(_) => true,
                None => false,
            });
            if let (true, Some(on), true) = (on_feet, z.eyes.on, self.bite.early || seated) {
                if open.contains(&on.k) {
                    let (spot, _) = self.bite_spot(on.k, head);
                    // (in a vehicle, from `SEATED_REACH` times as far: at a car's window its head
                    // is half a metre outside and their shoulder as far inside)
                    let reach = if seated { lunge * SEATED_REACH } else { lunge };
                    if spot.distance(head) <= reach {
                        lunging.push((z.body.parts[h::PELVIS], self.players[on.k].id));
                    }
                }
            }
        }
        // the holds: kept while its head is on them, lost after `GRACE` off
        let mut holds = std::mem::take(&mut self.bite.holds);
        let mut started: Vec<usize> = Vec::new();
        for &(zi, j, _, head) in &touching {
            let (pid, key) = (self.players[j].id, self.zombies[zi].body.parts[h::PELVIS]);
            match holds
                .iter_mut()
                .find(|h| h.player == pid && h.zombie == key)
            {
                Some(h) => {
                    h.held += DT;
                    h.lost = 0.0;
                    h.head = head;
                    h.on = true;
                    h.head_off = 0.0;
                }
                None => {
                    if !holds.iter().any(|h| h.player == pid) {
                        started.push(j);
                    }
                    holds.push(Hold {
                        player: pid,
                        zombie: key,
                        held: DT,
                        lost: 0.0,
                        head,
                        on: true,
                        head_off: 0.0,
                    });
                }
            }
        }
        for h in holds.iter_mut() {
            if !touching.iter().any(|&(zi, j, _, _)| {
                self.players[j].id == h.player && self.zombies[zi].body.parts[h::PELVIS] == h.zombie
            }) {
                // (its head off them: kept while its body holds them, else for `GRACE`; the time
                // runs on, the time since its head first touched them)
                let gripped = gripping.iter().any(|&(zi, j, _)| {
                    self.players[j].id == h.player
                        && self.zombies[zi].body.parts[h::PELVIS] == h.zombie
                });
                h.lost = if gripped { 0.0 } else { h.lost + DT };
                h.held += DT;
                h.on = false;
                h.head_off += DT;
            }
        }
        holds.retain(|h| {
            h.lost <= GRACE
                && self.players.iter().any(|p| p.id == h.player)
                && self
                    .zombies
                    .iter()
                    .any(|z| z.body.parts[h::PELVIS] == h.zombie)
        });
        // the hands on them: kept while a forearm touches them, lost after `GRACE` off
        let mut grips = std::mem::take(&mut self.bite.grips);
        let mut grip_heads: Vec<(u32, BodyId, Vec3)> = Vec::new();
        for &(zi, j, head) in &gripping {
            let (pid, key) = (self.players[j].id, self.zombies[zi].body.parts[h::PELVIS]);
            grip_heads.push((pid, key, head));
            match grips.iter_mut().find(|g| g.0 == pid && g.1 == key) {
                Some(g) => g.2 = 0.0,
                None => {
                    if !grips.iter().any(|g| g.0 == pid) && !holds.iter().any(|h| h.player == pid) {
                        started.push(j);
                    }
                    grips.push((pid, key, 0.0));
                }
            }
        }
        for g in grips.iter_mut() {
            if !grip_heads.iter().any(|q| q.0 == g.0 && q.1 == g.1) {
                g.2 += DT;
            }
        }
        grips.retain(|g| {
            g.2 <= GRACE
                && self.players.iter().any(|p| p.id == g.0)
                && self.zombies.iter().any(|z| z.body.parts[h::PELVIS] == g.1)
        });
        // (a caster's own herd holds them never, D-211)
        if !self.herd.held.is_empty() {
            holds.retain(|h| !self.herd_spares(h.zombie, h.player));
            grips.retain(|g| !self.herd_spares(g.1, g.0));
        }
        // running from it breaks its hold (the owner: "yes fighting or running to break free"):
        // held, running away from its head `BREAK_RUN` s, it lets go and holds nobody `SHAKEN` s
        let mut broke: Vec<(u32, Vec<BodyId>)> = Vec::new();
        for j in 0..self.players.len() {
            let pid = self.players[j].id;
            let holders: Vec<(BodyId, Vec3)> = holds
                .iter()
                .filter(|h| h.player == pid)
                .map(|h| (h.zombie, h.head))
                .chain(grips.iter().filter(|g| g.0 == pid).filter_map(|g| {
                    let z = self
                        .zombies
                        .iter()
                        .find(|z| z.body.parts[h::PELVIS] == g.1)?;
                    pose(&self.world, z.body.parts[h::HEAD]).map(|p| (g.1, p.0))
                }))
                .collect();
            let p = &self.players[j];
            let fwd = Vec3::new(-p.input.yaw.sin(), 0.0, -p.input.yaw.cos());
            let right = Vec3::new(-fwd.z, 0.0, fwd.x);
            let way = (fwd * p.input.f + right * p.input.s).normalize_or_zero();
            let feet = self.body_at_feet(j);
            let running_off = p.mode == Mode::Walk
                && p.input.run
                && way != Vec3::ZERO
                && holders
                    .iter()
                    .any(|&(_, head)| way.dot((feet - head).with_y(0.0)) > 0.0);
            let was = self
                .bite
                .breaking
                .iter()
                .find(|b| b.0 == pid)
                .map_or(0.0, |b| b.1);
            self.bite.breaking.retain(|b| b.0 != pid);
            if holders.is_empty() || !running_off {
                continue;
            }
            if was + DT >= BREAK_RUN {
                broke.push((pid, holders.iter().map(|h| h.0).collect()));
            } else {
                self.bite.breaking.push((pid, was + DT));
            }
        }
        for (pid, keys) in broke {
            println!("play: player {pid} ran and broke free");
            holds.retain(|h| h.player != pid);
            grips.retain(|g| g.0 != pid);
            for key in keys {
                self.bite.shaken.push((key, tick + (SHAKEN / DT) as u64));
            }
        }
        // each player's longest hold: held so (slowed and drawn toward its head, D-18); at the
        // end of it, bitten
        let mut bitten: Vec<(usize, Hold)> = Vec::new();
        for j in 0..self.players.len() {
            let pid = self.players[j].id;
            let best = holds
                .iter()
                .filter(|h| h.player == pid)
                .max_by(|a, b| a.held.total_cmp(&b.held))
                .copied();
            // (a gripping zombie's head, where its hands are on them and its head is not)
            let grip = grips.iter().find(|g| g.0 == pid).and_then(|g| {
                self.zombies
                    .iter()
                    .find(|z| z.body.parts[h::PELVIS] == g.1)
                    .and_then(|z| pose(&self.world, z.body.parts[h::HEAD]).map(|p| p.0))
            });
            let p = &mut self.players[j];
            match best {
                Some(h) => {
                    p.grabber = Some(h.head);
                    p.grabbed = h.held;
                    // (at the end of the hold, its head on them within the last `GRACE`)
                    if h.held >= after && h.head_off <= GRACE {
                        bitten.push((j, h));
                    }
                }
                None => {
                    p.grabber = grip;
                    p.grabbed = 0.0;
                }
            }
            if let Some(harm) = self.pvp.get_mut(&pid) {
                harm.held = best.map_or(0.0, |h| h.held);
            }
        }
        self.bite.holds = holds;
        self.bite.grips = grips;
        // its arms pull on its chest (bite5, `PLAY_ARM_PULL`, off since grippy hands): a zombie whose hands are
        // on someone while its head is not draws its chest toward the spot it bites and them toward
        // it, as an arm pull would, `Bites::arm_pull` N each way (the coordinator's ask, as D-189's
        // robot grip draws a player in), until its chest is within `ARM_PULL_TO` of the spot
        if self.bite.arm_pull > 0.0 {
            for &(zi, j, head) in &gripping {
                if touching.iter().any(|t| t.0 == zi && t.1 == j) {
                    continue;
                }
                // (only to bring its head back: once its head has held them and come off, and on
                // its feet; pulling from its hands' first touch pitched it over before its head
                // got there, and pulling as it got up dragged its get-up, gore's
                // `a_bite_leaves_blood_and_the_body_keeps_it`)
                let (pid, key) = (self.players[j].id, self.zombies[zi].body.parts[h::PELVIS]);
                let head_came_off = self
                    .bite
                    .holds
                    .iter()
                    .any(|x| x.player == pid && x.zombie == key && x.head_off > 0.0);
                let up = self.zombies[zi]
                    .brain
                    .as_ref()
                    .is_some_and(|b| b.now == brain::Now::Skill && b.want != Gait::Crawl);
                if !head_came_off || !up {
                    continue;
                }
                let spot = self.bite_spot(j, head).0;
                let chest_body = self.zombies[zi].body.parts[h::CHEST];
                let Some((chest, _)) = pose(&self.world, chest_body) else {
                    continue;
                };
                let to = (spot - chest).with_y(0.0);
                if to.length() <= ARM_PULL_TO {
                    continue;
                }
                let f = to.normalize_or_zero() * self.bite.arm_pull;
                if let Ok(mut b) = self.world.body_mut(chest_body) {
                    let _ = b.add_force(f.into());
                }
                // (the player, their character's mass, the other way)
                if self.players[j].character.is_some() {
                    self.players[j].vel -= f / PLAYER_MASS * DT;
                }
                #[cfg(test)]
                if std::env::var_os("BITE_TRACE").is_some() && tick.is_multiple_of(15) {
                    eprintln!(
                        "ARMPULL {:.2} s zombie {zi} player {j}: its chest {:.2} m from the spot across the ground, pulled toward ({:.2}, {:.2})",
                        tick as f32 * DT,
                        to.length(),
                        f.x,
                        f.z
                    );
                }
            }
        }
        // the lunges: each on its feet with its hands or its head on someone, and how long each
        // has been at it
        let held: Vec<(u32, BodyId)> = self.bite.grips.iter().map(|g| (g.0, g.1)).collect();
        for (pid, key) in held
            .into_iter()
            .chain(self.bite.holds.iter().map(|h| (h.player, h.zombie)))
        {
            // (on its feet or crawling, its motors on: one lying down does not lunge)
            let on_feet = self.zombies.iter().any(|z| {
                z.body.parts[h::PELVIS] == key
                    && z.brain.as_ref().is_some_and(|b| b.now == brain::Now::Skill)
            });
            if on_feet && !lunging.contains(&(key, pid)) {
                lunging.push((key, pid));
            }
        }
        let was = std::mem::take(&mut self.bite.lunges);
        self.bite.lunges = lunging
            .into_iter()
            .map(|(key, pid)| {
                let t = was
                    .iter()
                    .find(|l| l.0 == key && l.1 == pid)
                    .map_or(0.0, |l| l.2);
                (key, pid, t + DT)
            })
            .collect();
        // (bite5's trace for a test run, `BITE_TRACE`: every quarter second each zombie within a
        // metre of a player by its head, its hold, its grip, its mode and falls)
        #[cfg(test)]
        if tick.is_multiple_of(15) && std::env::var_os("BITE_TRACE").is_some() {
            for zi in 0..self.zombies.len() {
                for j in 0..self.players.len() {
                    let Some(gap) = self.head_gap(zi, j).filter(|g| *g < 1.0) else {
                        continue;
                    };
                    let z = &self.zombies[zi];
                    let key = z.body.parts[h::PELVIS];
                    let pid = self.players[j].id;
                    let hold = self
                        .bite
                        .holds
                        .iter()
                        .find(|x| x.zombie == key && x.player == pid)
                        .map(|x| format!("{:.2}/{:.2}", x.held, x.head_off));
                    let grip = self.bite.grips.iter().any(|g| g.0 == pid && g.1 == key);
                    let up = h::State::read(&self.world, &z.body).upright();
                    let (mode, falls) = z.brain.as_ref().map_or((-1.0, 0), |b| (b.code(), b.falls));
                    eprintln!(
                        "BITETRACE {:.2} s zombie {zi} player {j}: gap {gap:.2}, hold {hold:?}, grip {grip}, mode {mode:.0}, up {up:.2}, falls {falls}",
                        tick as f32 * DT
                    );
                }
            }
        }
        for j in started {
            let at = self.body_at_feet(j) + Vec3::Y * 1.2;
            self.event("grab", at, json!({}));
        }
        for (j, h) in bitten {
            let pid = self.players[j].id;
            #[cfg(test)]
            {
                let zi = self
                    .zombies
                    .iter()
                    .position(|z| z.body.parts[h::PELVIS] == h.zombie);
                let gap = zi.and_then(|zi| self.head_gap(zi, j)).unwrap_or(f32::NAN);
                let low = h.head.y < self.body_at_feet(j).y + 0.9;
                self.bite.log.push((tick, pid, h.zombie, gap, h.held, low));
            }
            // (which zombie, and whose herd it is in if held, D-211's first addition: the two
            // players' herd check tells a caster bitten by their own from one bitten by another's)
            let who = self
                .zombies
                .iter()
                .find(|z| z.body.parts[h::PELVIS] == h.zombie)
                .map_or(String::new(), |z| match self.herd.held.get(&z.serial) {
                    Some(hh) => format!(", zombie {} (player {}'s herd)", z.serial, hh.id),
                    None => format!(", zombie {}", z.serial),
                });
            println!(
                "play: player {pid} bitten by a zombie's mouth, its head on them {:.2} s ({}){who}",
                h.held,
                match self.aboard(j) {
                    Some(Car::Jolt(s)) if self.closed_car(s) =>
                        "in a closed car, through its window",
                    Some(_) => "in a vehicle",
                    None => "on foot",
                }
            );
            // (blood from where its head went in, D-88)
            self.chomp(j);
            self.bite.holds.retain(|q| q.player != pid);
            self.players[j].grabbed = 0.0;
            self.players[j].grabber = None;
            if let Some(harm) = self.pvp.get_mut(&pid) {
                harm.held = 0.0;
            }
            self.injure(j, Cause::Creature, true);
            // (the learned bite hands the body back after the bite, D-185)
            if let Some(b) = self
                .zombies
                .iter_mut()
                .find(|z| z.body.parts[h::PELVIS] == h.zombie)
                .and_then(|z| z.brain.as_mut())
            {
                b.stop_bite();
            }
        }
        if self.bite.grippy && !self.bite.today {
            self.grip_hands();
        } else {
            self.bite.hands.clear();
        }
        let _ = tick;
    }

    /// The gap (m) from a ball at `at` of radius `r` to player `j`'s body as drawn on foot (their
    /// posed parts), if they are drawn so. (Holding only their shoulders and upper arms, at 400 N,
    /// measured worse, bite5.)
    pub(crate) fn drawn_gap(&self, j: usize, at: Vec3, r: f32) -> Option<f32> {
        let (posed, kit) = (self.players[j].stride.pose.as_ref()?, self.pkit.as_ref()?);
        posed
            .iter()
            .enumerate()
            .take(h::PART_COUNT)
            .filter(|(i, (p, _))| p.is_finite() && !kit.spec.parts[*i].cut)
            .map(|(i, &(p, rot))| {
                let (b0, b1, br) = capsule_of(&kit.spec.parts[i].geometry, p, rot);
                segments(at, at, b0, b1) - br - r
            })
            .reduce(f32::min)
    }

    /// Where zombie `zi`'s hand is: the end of its forearm `part` away from its elbow.
    pub(crate) fn hand_point(&self, zi: usize, part: usize) -> Option<Vec3> {
        let z = &self.zombies[zi];
        if z.body.spec.parts[part].cut {
            return None;
        }
        let (at, rot) = pose(&self.world, z.body.parts[part])?;
        let (elbow, _) = pose(&self.world, z.body.parts[part - 1])?;
        let (a0, a1, _) = capsule_of(&z.body.spec.parts[part].geometry, at, rot);
        Some(if a0.distance(elbow) > a1.distance(elbow) {
            a0
        } else {
            a1
        })
    }

    /// Grippy hands, each tick (bite5): holds let go (the zombie gone, down, shaken off or run
    /// from; the player gone or off their feet; stretched past `HAND_BREAK`), new ones taken where
    /// a hand of a zombie on its feet touches a player on foot, and each held by its spring.
    fn grip_hands(&mut self) {
        let tick = self.tick;
        let feet_of = |g: &Game, pid: u32| -> Option<(usize, Vec3)> {
            let j = g.players.iter().position(|p| p.id == pid)?;
            let c = g.players[j].character?;
            g.world
                .character(c)
                .ok()
                .map(|c| (j, Vec3::from(c.position())))
        };
        let zombie_of = |g: &Game, key: BodyId| -> Option<usize> {
            g.zombies.iter().position(|z| {
                z.body.parts[h::PELVIS] == key
                    && z.brain
                        .as_ref()
                        .is_some_and(|b| b.now == brain::Now::Skill && b.want != Gait::Crawl)
            })
        };
        let shaken =
            |g: &Game, key: BodyId| g.bite.shaken.iter().any(|s| s.0 == key && s.1 + 1 > tick);
        let hands = std::mem::take(&mut self.bite.hands);
        let mut kept = Vec::new();
        for hg in hands {
            let (Some(zi), Some((_, feet))) =
                (zombie_of(self, hg.zombie), feet_of(self, hg.player))
            else {
                continue;
            };
            if shaken(self, hg.zombie) {
                continue;
            }
            let Some(hand) = self.hand_point(zi, hg.part) else {
                continue;
            };
            if hand.distance(feet + hg.at) > HAND_BREAK {
                continue;
            }
            kept.push(hg);
        }
        // new holds: a hand on a player's capsule (the same 5 cm)
        for zi in 0..self.zombies.len() {
            let z = &self.zombies[zi];
            let key = z.body.parts[h::PELVIS];
            if z.settle != 0 || zombie_of(self, key).is_none() || shaken(self, key) {
                continue;
            }
            for part in [h::FOREARM_L, h::FOREARM_R] {
                if kept.iter().any(|g| g.zombie == key && g.part == part) {
                    continue;
                }
                let Some(hand) = self.hand_point(zi, part) else {
                    continue;
                };
                for j in 0..self.players.len() {
                    // (held by a caster, its hands spare them, D-211)
                    if self.herd_owner(zi) == Some(j) {
                        continue;
                    }
                    let Some(c) = self.players[j]
                        .character
                        .and_then(|c| self.world.character(c).ok())
                    else {
                        continue;
                    };
                    let feet = Vec3::from(c.position());
                    // (its hand's surface, the forearm's own thickness off its end, on their body
                    // as drawn, the posed parts everyone sees: the capsule they walk in is 0.3 m
                    // round, fatter than they are drawn)
                    let r = geometry_half_radius(&self.zombies[zi].body.spec.parts[part].geometry);
                    if self.drawn_gap(j, hand, r).is_some_and(|g| g <= CONTACT) {
                        kept.push(HandGrip {
                            zombie: key,
                            part,
                            player: self.players[j].id,
                            at: hand - feet,
                        });
                        break;
                    }
                }
            }
        }
        #[cfg(test)]
        if tick.is_multiple_of(15) && std::env::var_os("BITE_TRACE").is_some() {
            for zi in 0..self.zombies.len() {
                for part in [h::FOREARM_L, h::FOREARM_R] {
                    let Some(hand) = self.hand_point(zi, part) else {
                        continue;
                    };
                    for j in 0..self.players.len() {
                        let Some(c) = self.players[j]
                            .character
                            .and_then(|c| self.world.character(c).ok())
                        else {
                            continue;
                        };
                        let feet = Vec3::from(c.position());
                        let d = segments(
                            hand,
                            hand,
                            feet + Vec3::Y * RADIUS,
                            feet + Vec3::Y * (HEIGHT - RADIUS),
                        ) - RADIUS;
                        if d < 0.5 {
                            eprintln!(
                                "HANDTRACE {:.2} s zombie {zi} part {part} player {j}: hand {d:.2} m off their capsule, holding {}",
                                tick as f32 * DT,
                                kept.iter().any(|g| g.part == part
                                    && g.zombie == self.zombies[zi].body.parts[h::PELVIS])
                            );
                        }
                    }
                }
            }
        }
        // each held by its spring, the player pulled the other way
        for hg in &kept {
            let (Some(zi), Some((j, feet))) =
                (zombie_of(self, hg.zombie), feet_of(self, hg.player))
            else {
                continue;
            };
            let Some(hand) = self.hand_point(zi, hg.part) else {
                continue;
            };
            let b = self.zombies[zi].body.parts[hg.part];
            let v = self
                .world
                .body(b)
                .map(|x| Vec3::from(x.linear_velocity()))
                .unwrap_or(Vec3::ZERO);
            let f = (feet + hg.at - hand) * HAND_K - (v - self.players[j].vel) * HAND_C;
            let f = f.clamp_length_max(HAND_MOST);
            if let Ok(mut body) = self.world.body_mut(b) {
                let _ = body.add_force_at_point(f.into(), v3(hand));
            }
            self.players[j].vel -= f.with_y(0.0) / PLAYER_MASS * DT;
        }
        self.bite.hands = kept;
    }

    /// Every zombie's head (its body), which the players' characters do not collide with (D-185):
    /// its head goes into the capsule you walk in, to your body as drawn; the rest of it stays out.
    pub(crate) fn heads(&self) -> Vec<BodyId> {
        if self.bite.today {
            return Vec::new();
        }
        // (bite5, grippy hands: its arms and upper chest go in too, as its head does, so its hands
        // hold you as you are drawn and its chest comes in past them; its hips and legs still
        // meet you, and push)
        let parts: &[usize] = if self.bite.grippy {
            &[
                h::HEAD,
                h::CHEST,
                h::UPPER_ARM_L,
                h::FOREARM_L,
                h::UPPER_ARM_R,
                h::FOREARM_R,
            ]
        } else {
            &[h::HEAD]
        };
        self.zombies
            .iter()
            .flat_map(|z| {
                parts
                    .iter()
                    .filter(|&&p| !z.body.spec.parts[p].cut)
                    .map(|&p| z.body.parts[p])
            })
            .collect()
    }

    /// `body` struck (a fist, a round, the sword, the wand's shove or shock): if it is a zombie's,
    /// it lets go of whoever it holds and holds nobody for `SHAKEN` s (the owner: "yes fighting
    /// or running to break free").
    pub(crate) fn shake_off(&mut self, body: BodyId) {
        let Some(z) = self
            .zombies
            .iter()
            .position(|z| z.body.parts.contains(&body))
        else {
            return;
        };
        let key = self.zombies[z].body.parts[h::PELVIS];
        let held: Vec<u32> = self
            .bite
            .holds
            .iter()
            .filter(|h| h.zombie == key)
            .map(|h| h.player)
            .chain(self.bite.grips.iter().filter(|g| g.1 == key).map(|g| g.0))
            .collect();
        self.bite.holds.retain(|h| h.zombie != key);
        self.bite.grips.retain(|g| g.1 != key);
        let until = self.tick + (SHAKEN / DT) as u64;
        self.bite.shaken.retain(|s| s.0 != key);
        self.bite.shaken.push((key, until));
        for pid in held {
            if let Some(p) = self.players.iter_mut().find(|p| p.id == pid) {
                p.grabbed = 0.0;
                p.grabber = None;
            }
        }
    }

    /// Each zombie's learned bite this tick (D-185), by its place in the list: none unless the
    /// learned bite is on, its brain has it, and it is after someone it can reach with its head
    /// (on foot, in an open vehicle, behind a closed car's broken window).
    pub(crate) fn lunge_aims(&self) -> Vec<Option<Lunge>> {
        let mut out = vec![None; self.zombies.len()];
        if self.bite.learned.is_none() || self.bite.today {
            return out;
        }
        for (zi, z) in self.zombies.iter().enumerate() {
            let (Some(br), Some(on)) = (z.brain.as_ref(), z.eyes.on) else {
                continue;
            };
            if z.settle != 0 || !(br.biting() || br.can_bite()) || on.k >= self.players.len() {
                continue;
            }
            let j = on.k;
            let Some((kind, aim, hole)) = self.lunge_target(j) else {
                continue;
            };
            let state = State::read(&self.world, &z.body);
            let pelvis = state.pos[h::PELVIS];
            let dist = (aim - pelvis).with_y(0.0).length();
            if dist > HAND_BACK + 0.5 {
                continue;
            }
            let Some((nearest, gap)) = self.zombie_head_near(zi, j) else {
                continue;
            };
            let (dir, speed) = lab::bite::command_to(aim, pelvis, lab::bite::stop(kind));
            let to_heading = lab::control::heading(&state).inverse();
            let extra =
                lab::bite::target_obs(state.pos[h::HEAD], nearest, gap, hole, kind, to_heading);
            out[zi] = Some(Lunge {
                dir,
                speed,
                dist,
                extra,
            });
        }
        out
    }

    #[cfg(test)]
    pub(crate) fn lunge_target_probe(
        &self,
        j: usize,
    ) -> Option<(lab::bite::Kind, Vec3, Option<Vec3>)> {
        self.lunge_target(j)
    }

    /// Player `j` as the learned bite sees them: the kind, where it is told to go (on the ground),
    /// and a closed car's broken window's middle; none where its head cannot reach them (a closed
    /// car with its glass whole, the refuge).
    fn lunge_target(&self, j: usize) -> Option<(lab::bite::Kind, Vec3, Option<Vec3>)> {
        use lab::bite::Kind;
        let p = &self.players[j];
        if let Some(c) = p.character.and_then(|c| self.world.character(c).ok()) {
            return Some((Kind::Standing, Vec3::from(c.position()).with_y(0.0), None));
        }
        if let Some(Car::Jolt(slot)) = self.aboard(j)
            && self.closed_car(slot)
        {
            let seat = self.seat_body_point(j)?;
            let pane = self
                .panes(slot)
                .into_iter()
                .filter(|q| !q.whole)
                .min_by(|a, b| a.c.distance(seat).total_cmp(&b.c.distance(seat)))?;
            return Some((Kind::Window, pane.c.with_y(0.0), Some(pane.c)));
        }
        let at = self
            .seat_body_point(j)
            .or_else(|| self.body_points(j).first().copied())?;
        let kind = if self.seat_body_of(j).is_some() {
            Kind::Jeep
        } else {
            Kind::Bike
        };
        Some((kind, at.with_y(0.0), None))
    }

    /// The body that sits in player `j`'s seat (D-171), if any.
    fn seat_body_of(&self, j: usize) -> Option<BodyId> {
        self.seat_of_player(j).and_then(|(car, seat)| match car {
            Car::Jolt(slot) => match seat {
                None => self.vehs.get(slot)?.seat.as_ref().map(|s| s.body),
                Some(n) => self
                    .riders
                    .iter()
                    .find(|r| r.car == car && r.n == n)
                    .and_then(|r| r.seat.as_ref().map(|s| s.body)),
            },
            Car::Beam(_) => None,
        })
    }

    /// Where player `j`'s seat body is, if they sit on one.
    fn seat_body_point(&self, j: usize) -> Option<Vec3> {
        self.seat_body_of(j)
            .and_then(|b| pose(&self.world, b))
            .map(|p| p.0)
    }

    /// Zombie `zi`'s head's nearest point of player `j`'s body and the gap (m), as `head_gap`
    /// measures it.
    pub(crate) fn zombie_head_near(&self, zi: usize, j: usize) -> Option<(Vec3, f32)> {
        let z = &self.zombies[zi];
        let (head, rot) = pose(&self.world, z.body.parts[h::HEAD])?;
        let geometry = &z.body.spec.parts[h::HEAD].geometry;
        let (h0, h1, hr) = capsule_of(geometry, head, rot);
        let p = &self.players[j];
        let near = |b0: Vec3, b1: Vec3, br: f32| {
            let (a, q) = lab::bite::nearest_points(h0, h1, b0, b1);
            let d = q - a;
            (q - d.normalize_or_zero() * br, d.length() - hr - br)
        };
        if let Some(c) = p.character.and_then(|c| self.world.character(c).ok()) {
            let feet = Vec3::from(c.position());
            if let (Some(posed), Some(kit)) = (p.stride.pose.as_ref(), self.pkit.as_ref()) {
                return posed
                    .iter()
                    .enumerate()
                    .take(h::PART_COUNT)
                    .filter(|(i, (at, _))| at.is_finite() && !kit.spec.parts[*i].cut)
                    .map(|(i, &(at, rot))| {
                        let (b0, b1, br) = capsule_of(&kit.spec.parts[i].geometry, at, rot);
                        near(b0, b1, br)
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1));
            }
            return Some(near(
                feet + Vec3::Y * RADIUS,
                feet + Vec3::Y * (HEIGHT - RADIUS),
                RADIUS,
            ));
        }
        if let Some(body) = self.seat_body_of(j) {
            let shape = Shape::new_capsule((geometry_half(geometry)).max(0.001), hr).ok()?;
            let mid = (h0 + h1) * 0.5;
            let up = (h1 - h0).normalize_or(Vec3::Y);
            let q = Quat::from_rotation_arc(Vec3::Y, up);
            let query =
                oxijolt::CollideShape::new(&shape, v3(mid), q.into()).max_separation_distance(NEAR);
            let hits = self.world.collide_shape(&query, &QueryFilter::new()).ok()?;
            return hits
                .iter()
                .filter(|c| c.body == body)
                .map(|c| (Vec3::from(c.point_on_body), -c.penetration_depth))
                .min_by(|a, b| a.1.total_cmp(&b.1));
        }
        self.body_points(j)
            .iter()
            .map(|q| near(*q, *q, DRAWN))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The zombie whose head is on player `j` now (the longest hold), and where its head is.
    pub(crate) fn biter(&self, j: usize) -> Option<(usize, Vec3)> {
        let pid = self.players.get(j)?.id;
        let h = self
            .bite
            .holds
            .iter()
            .filter(|h| h.player == pid)
            .max_by(|a, b| a.held.total_cmp(&b.held))?;
        let zi = self
            .zombies
            .iter()
            .position(|z| z.body.parts[h::PELVIS] == h.zombie)?;
        Some((zi, h.head))
    }
}

/// The learned bite takes the body within this of where it goes (m, across the ground: a
/// standing player's feet, a seat body, a window's hole), and gives it back beyond this.
pub(crate) const HAND_OVER: f32 = 1.5;
pub(crate) const HAND_BACK: f32 = 2.5;

/// What a zombie's learned bite is told and sees this tick: the way, the speed (a share of its
/// walk's), how far it is to go (m, across the ground), its target's numbers.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lunge {
    pub(crate) dir: Vec3,
    pub(crate) speed: f32,
    pub(crate) dist: f32,
    pub(crate) extra: [f32; lab::bite::TARGET_OBS],
}

/// The learned bite's policy at `PLAY_BITE_POLICY` (a GMPL under `root`), when set and it
/// reads as the bite's (its observation the steer task's and the target's).
pub(crate) fn learned(root: &std::path::Path) -> Option<&'static Policy> {
    let name = std::env::var("PLAY_BITE_POLICY").ok()?;
    let path = root.join(&name);
    match Policy::load(&path) {
        Ok(p) if p.obs_len == lab::motion::TRACK_OBS_LEN + lab::bite::TARGET_OBS => {
            println!("play: the learned bite on, {name}");
            Some(Box::leak(Box::new(p)))
        }
        Ok(p) => {
            eprintln!("play: {name} is not a bite policy ({} wide)", p.obs_len);
            None
        }
        Err(e) => {
            eprintln!("play: no learned bite at {name}: {e}");
            None
        }
    }
}

/// A capsule's half height (none for a box's: its longest axis less its next).
fn geometry_half(g: &h::Geometry) -> f32 {
    match *g {
        h::Geometry::Capsule { half_height, .. } => half_height,
        h::Geometry::Box(half) => {
            let mut v = [half.x, half.y, half.z];
            v.sort_by(|a, b| b.total_cmp(a));
            (v[0] - v[1]).max(0.0)
        }
    }
}

/// The picture's scene (`bite_demo`, D-185).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct BiteDemo {
    first_in: Option<u64>,
    made: bool,
    /// (bite5) The bitten player's index, the jeep's slot and when it was set down (its zombie
    /// comes a second later), and when a held player started running off.
    who: Option<usize>,
    jeep: Option<(usize, u64)>,
    ran: Option<u64>,
}

/// What `PLAY_BITE_DEMO` asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum DemoKind {
    Lunge,
    Crawl,
    Jeep,
    Run,
}

impl Game {
    /// For pictures (D-185), `PLAY_BITE_DEMO=secs,lunge|crawl|jeep|run[,m]`: `secs` s after the
    /// first player is in (the page that films it), on the race track's straight, a player of the
    /// server's own ("bitten") standing, and a zombie `m` (3) m in front of them facing them
    /// (`crawl`: with a leg off, 2 m off, so it crawls; `jeep`: the player at the wheel of an open
    /// jeep set down there, the zombie `m` (0.9) m off its driver's side a second later; `run`:
    /// once its head has held them 0.6 s the player runs straight away from it for 2 s, as the
    /// run key does). Says where.
    pub(crate) fn bite_demo(&mut self) {
        static ASKED: std::sync::OnceLock<Option<(f32, DemoKind, Option<f32>)>> =
            std::sync::OnceLock::new();
        let Some((secs, kind, off)) = *ASKED.get_or_init(|| {
            let v = std::env::var("PLAY_BITE_DEMO").ok()?;
            let mut f = v.split(',').map(str::trim);
            let secs = f.next()?.parse().ok()?;
            let kind = match f.next() {
                Some("crawl") => DemoKind::Crawl,
                Some("jeep") => DemoKind::Jeep,
                Some("run") => DemoKind::Run,
                _ => DemoKind::Lunge,
            };
            Some((secs, kind, f.next().and_then(|d| d.parse().ok())))
        }) else {
            return;
        };
        if self.bite_demo.made {
            self.bite_demo_after(kind, off);
            return;
        }
        if self.players.is_empty() {
            return;
        }
        let first = *self.bite_demo.first_in.get_or_insert(self.tick);
        if ((self.tick - first) as f32) < secs / DT || self.kits.is_empty() {
            return;
        }
        self.bite_demo.made = true;
        let Some(tr) = self.city.track.as_ref() else {
            println!("play: the bite demo found no place");
            return;
        };
        let mid = (tr.line[0] + tr.line[1]) / 2.0;
        let way = tr.forward.with_y(0.0).normalize_or_zero();
        let at = mid - way * 40.0;
        let at = at.with_y(self.floor_at(at.x, at.z, 3.0));
        let (tx, rx) = mpsc::channel();
        drop(rx);
        let id = self.join(tx);
        self.set_name(id, "bitten", None);
        let k = self.players.iter().position(|p| p.id == id);
        self.bite_demo.who = k;
        if let Some(k) = k
            && let Some(c) = self.players[k].character
            && let Ok(mut ch) = self.world.character_mut(c)
        {
            let _ = ch.set_position(v3(at.with_y(at.y + 0.05)));
            self.players[k].input.yaw = (-way.x).atan2(-way.z);
        }
        if kind == DemoKind::Jeep {
            // (the jeep across the way, its driver's side toward the camera's)
            let Ok(file) = vehicle::load(&self.root.join(vehicle::model_path("jeep2"))) else {
                println!("play: the bite demo has no jeep");
                return;
            };
            let group = self.vehs.len() as u32 + 1;
            let heading = (-way.x).atan2(-way.z).to_degrees() + 90.0;
            match self.spawn_vehicle("jeep2", file, group, at, heading, false, None) {
                Ok(slot) => self.bite_demo.jeep = Some((slot, self.tick)),
                Err(e) => println!("play: the bite demo's jeep: {e}"),
            }
            return;
        }
        let zat = at + way * off.unwrap_or(if kind == DemoKind::Crawl { 2.0 } else { 3.0 });
        let yaw = (-way.x).atan2(-way.z);
        if self
            .spawn_zombie_as(0, 0, Variant::default(), false, zat, yaw)
            .is_err()
        {
            return;
        }
        let z = self.zombies.len() - 1;
        if kind == DemoKind::Crawl {
            let _ = self.cut_zombie(z, h::THIGH_L);
        }
        println!(
            "play: bite demo ({}): player {id} at ({:.2}, {:.2}, {:.2}), the zombie at ({:.2}, {:.2}), along ({:.3}, {:.3})",
            match kind {
                DemoKind::Crawl => "crawl",
                DemoKind::Run => "run",
                _ => "lunge",
            },
            at.x,
            at.y,
            at.z,
            zat.x,
            zat.z,
            way.x,
            way.z
        );
    }

    /// The demo's later steps (bite5): the jeep's driver in and their zombie set down; the run
    /// from a hold.
    fn bite_demo_after(&mut self, kind: DemoKind, off: Option<f32>) {
        let Some(k) = self.bite_demo.who.filter(|&k| k < self.players.len()) else {
            return;
        };
        match kind {
            DemoKind::Jeep => {
                let Some((slot, since)) = self.bite_demo.jeep else {
                    return;
                };
                let t = self.tick - since;
                if t == 30 {
                    if let Err(e) = self.enter_vehicle(k, slot) {
                        println!("play: the bite demo's driver did not get in: {e}");
                    }
                    self.vehs[slot].ign.run = crate::ignition::Run::On;
                }
                if t == 90 {
                    let Some(chest) = self.players[k].stride.pose.as_ref().map(|p| p[h::CHEST].0)
                    else {
                        return;
                    };
                    let Some((p, r)) = self.aboard(k).and_then(|car| self.car_pose(car)) else {
                        return;
                    };
                    let side = (chest - p).dot(r * Vec3::X).signum();
                    let zat = chest.with_y(0.0) + r * Vec3::X * side * off.unwrap_or(0.9);
                    let zat = zat.with_y(self.floor_at(zat.x, zat.z, chest.y));
                    // (facing them: a walker faces its own +z at yaw 0; the first jeep films had
                    // it set down facing away, and it walked off as it turned, bite5)
                    let to = (chest - zat).with_y(0.0).normalize_or(Vec3::Z);
                    let yaw = to.x.atan2(to.z);
                    if self
                        .spawn_zombie_as(0, 0, Variant::default(), false, zat, yaw)
                        .is_err()
                    {
                        return;
                    }
                    let way = to;
                    println!(
                        "play: bite demo (jeep): player {} at ({:.2}, {:.2}, {:.2}), the zombie at ({:.2}, {:.2}), along ({:.3}, {:.3})",
                        self.players[k].id,
                        chest.x,
                        chest.y - 1.25,
                        chest.z,
                        zat.x,
                        zat.z,
                        -way.x,
                        -way.z
                    );
                }
            }
            DemoKind::Run => {
                let p = &mut self.players[k];
                if self.bite_demo.ran.is_none() && p.grabbed >= 0.6 {
                    self.bite_demo.ran = Some(self.tick);
                    println!("play: bite demo: held {:.2} s, runs off", p.grabbed);
                }
                if let Some(t0) = self.bite_demo.ran {
                    let away = ((self.tick - t0) as f32) < 2.0 / DT;
                    // (facing it is `input.yaw`; away is that turned half round)
                    if self.tick == t0 {
                        p.input.yaw += std::f32::consts::PI;
                    }
                    p.input.f = if away { 1.0 } else { 0.0 };
                    p.input.run = away;
                }
            }
            _ => {}
        }
    }
}
