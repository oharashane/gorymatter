//! Gore (D-88; the owner, 2026-11-04: "also let's dial up the blood and gore a bit, losing
//! limbs, blood trails, gibs, spurts / zombies who get a player should really get in with their
//! mouth and bite and leave blood / comical is good").
//!
//! - **Limbs come off more readily.** A round's momentum stays on the part it struck (`wear`),
//!   so shots add up: an upper arm or a thigh comes off at `limb_takes` N·s all told (two pistol
//!   rounds, one rifle round), a forearm, a shin or a foot at `THIN` of it (one pistol round).
//!   A vehicle faster than `CAR_LIMB_KMH`, slower than the gib speed, that jolts a zombie's limb
//!   takes that limb off. The head is as it was: any round or the blade takes it, and only that
//!   kills a zombie (D-84). A dead player's body loses limbs to rounds and the blade by the same
//!   rules, and a player killed by a round or the blade at the head loses the head.
//! - **Stumps and spurts** are the page's: every cut tells it the stump and the cut end (the
//!   drawn object each is on, where on it, which way out, `stump_news`), and the floor under it,
//!   so drops and chunks land and stain there; a strike tells the way the hit went.
//! - **The bite** (`lean_in`): a zombie holding someone turns its own joints toward the spot it
//!   bites (the neck, a shoulder or an arm, whichever its head is nearest), its trunk bending
//!   and its face going in as the bite comes, its arms reaching either side of it. These are
//!   the targets its motors are aimed at, on top of what its skill asked this tick (D-03: the
//!   head is not put anywhere). At the bite, blood sprays from that spot (`chomp`), and the
//!   part bitten is bloody as everyone sees it until they are healed or start again (`bloody`).
//!   Injured by a round or the blade, the part struck is bloody too.
//! - **How much the page draws** is the world's `gore` (0 none; limbs still come off).

use super::*;

/// What an upper arm or a thigh takes before it comes off, all its rounds' momentum together,
/// N·s (the world's `limb_takes`): two pistol rounds (45 each) or a rifle round (160). D-84 took a
/// limb off only to one shot of 120 or more, nothing added up, so a pistol never took one.
pub(crate) const LIMB_TAKES: f32 = 85.0;
/// A forearm's, a shin's or a foot's share of `limb_takes`: one pistol round takes one.
pub(crate) const THIN: f32 = 0.5;
/// A vehicle faster than this (km/h) that jolts a zombie's arm or leg by more than
/// `CAR_LIMB_DV` m/s in a tick takes that limb off (the hardest jolted); from the gib speed it
/// takes the zombie apart as before (D-21).
pub(crate) const CAR_LIMB_KMH: f32 = 15.0;
pub(crate) const CAR_LIMB_DV: f32 = 4.0;
/// The bite's lean, at its fullest: the share of the way the chest's line to the head turns
/// toward the spot, the abdomen's, the arms' and the face's. The lean grows with the hold, from
/// nothing as it takes hold to all of it `LEAN_BY` of the way to the bite, and holds there until
/// it bites. Leaning further (the chest 0.9, the face all the way, the arms 0.4 to 0.8), the
/// head came no nearer and the zombie fell more after biting (`bite_lean_measured`).
const LEAN_CHEST: f32 = 0.45;
const LEAN_WAIST: f32 = 0.3;
const LEAN_ARMS: f32 = 0.2;
const LEAN_FACE: f32 = 0.7;
const LEAN_BY: f32 = 0.5;
/// How fast the lean eases off, of all of it a second.
const LEAN_OUT: f32 = 1.2;
/// The most the chest leans from upright in the bite, degrees (the abdomen six tenths of it).
const BEND_MOST: f32 = 20.0;
/// The head's distance from the spot across the ground (m) from which the trunk bends all of
/// `BEND_MOST`, and within which it does not bend at all.
const BEND_FROM: f32 = 0.5;
const BEND_NONE: f32 = 0.15;
/// A zombie holding you pulls you toward its head (D-18) until your feet are this near it across
/// the ground (m): pulled all the way, you walked into it and shoved it over (8 of the 9 that
/// bit fell within 1.5 s of the bite, `bite_lean_measured`).
pub(crate) const PULL_STANDS_OFF: f32 = 0.55;
/// How far either side of the bitten spot a zombie's hands reach, m.
const GRIP_WIDE: f32 = 0.16;

/// What gore keeps between ticks.
#[derive(Default)]
pub(crate) struct Gore {
    /// The rounds' momentum each part has taken so far (D-88's adding up), by its body.
    wear: HashMap<BodyId, f32>,
    /// Each player's bloody parts, a bit a part, by their id.
    blood: std::collections::BTreeMap<u32, u16>,
    /// Each zombie's bite lean now and the spot it leans at, by its pelvis.
    pub(crate) leans: HashMap<BodyId, (f32, Vec3)>,
    /// The bite's lean left out, and the pull all the way in (D-84's bite, to measure against).
    pub(crate) lean_off: bool,
    pub(crate) pull_all: bool,
}

impl Gore {
    /// The parts of a body taken out of the world (D-130) forget what they had taken.
    pub(crate) fn forget(&mut self, parts: &[BodyId]) {
        for p in parts {
            self.wear.remove(p);
            self.leans.remove(p);
        }
    }

    /// The parts of a body rebuilt (a cut, `cut_body`) keep what they had taken.
    pub(crate) fn rebuilt(&mut self, old: &[BodyId], new: &[BodyId]) {
        for (o, n) in old.iter().zip(new) {
            if let Some(w) = self.wear.remove(o) {
                self.wear.insert(*n, w);
            }
        }
    }

    /// Player `id`'s bloody parts, a bit a part.
    pub(crate) fn bled(&self, id: u32) -> u16 {
        self.blood.get(&id).copied().unwrap_or(0)
    }
}

/// Whether a part is a forearm, a shin or a foot.
fn thin(part: usize) -> bool {
    matches!(
        part,
        h::FOREARM_L | h::FOREARM_R | h::SHIN_L | h::SHIN_R | h::FOOT_L | h::FOOT_R
    )
}

/// A part a round, a blade or a car can take off as a limb: not the head, not the trunk.
pub(crate) fn limb(part: usize) -> bool {
    !matches!(part, h::HEAD | h::PELVIS | h::ABDOMEN | h::CHEST)
}

/// Where part `child` of `body` joins its parent, in the world: the end of the child's shape
/// nearer the parent's middle (its axis is Y).
fn joint_at(world: &PhysicsWorld, body: &h::Body, child: usize) -> Option<Vec3> {
    let parent = h::PARTS[child].parent? as usize;
    let (cp, cr) = pose(world, *body.parts.get(child)?)?;
    let (pp, _) = pose(world, *body.parts.get(parent)?)?;
    let half = match body.spec.parts[child].geometry {
        h::Geometry::Capsule {
            half_height,
            radius,
        } => half_height + radius * 0.5,
        h::Geometry::Box(b) => b.y,
    };
    let (a, b) = (cp + cr * Vec3::Y * half, cp - cr * Vec3::Y * half);
    Some(if a.distance(pp) < b.distance(pp) {
        a
    } else {
        b
    })
}

/// Turns `want` (a part's wanted world rotation) so that its own axis `local` points toward
/// `to`, by `share` of the way.
pub(crate) fn turn_toward(want: Quat, local: Vec3, to: Vec3, share: f32) -> Quat {
    let (now, to) = ((want * local).normalize_or_zero(), to.normalize_or_zero());
    if now == Vec3::ZERO || to == Vec3::ZERO || share <= 0.0 {
        return want;
    }
    (Quat::IDENTITY.slerp(Quat::from_rotation_arc(now, to), share.min(1.0)) * want).normalize()
}

/// `want` tipped back toward upright, if need be, so that its own axis `local` leans no more
/// than `most` radians from straight up.
fn bent(want: Quat, local: Vec3, most: f32) -> Quat {
    let up = (want * local).normalize_or_zero();
    let tilt = up.dot(Vec3::Y).clamp(-1.0, 1.0).acos();
    if up == Vec3::ZERO || tilt <= most {
        return want;
    }
    let back = Quat::from_rotation_arc(up, Vec3::Y);
    (Quat::IDENTITY.slerp(back, (tilt - most) / tilt) * want).normalize()
}

/// A zombie's wanted rotations (`want`, what its skill asked) turned to bite at `spot`, by
/// `share` (0 as it takes hold, 1 at the bite): the trunk bending toward it, the face going in,
/// the arms reaching either side of it. Each part's own axis is read from the body as it stands
/// (the chest's line to the head, an arm's toward its hand), so no bind pose is assumed.
pub(crate) fn lean(want: &mut [Quat], s: &State, spot: Vec3, share: f32) {
    lean_by(want, s, spot, share, BEND_MOST, BEND_FROM);
}

/// `lean`, the trunk bending at most `most` degrees, all of it from `from` m away across the
/// ground (D-185's lunge at a body it holds: `bite::LUNGE_BEND`, `bite::LUNGE_FROM`).
pub(crate) fn lean_by(want: &mut [Quat], s: &State, spot: Vec3, share: f32, most: f32, from: f32) {
    lean_how(want, s, spot, share, most, from, false);
}

/// `lean_by`; with `deep` (bite5: its hands hold them, braced) the head's height over the spot
/// counts as distance to go too (held from behind, its head over their shoulder, it bent none
/// and its head stayed 0.1 to 0.3 m off them), the trunk turns all the way toward the spot,
/// bends to `DEEP_BEND`, and the hips bow toward it (`HIP_BOW`): held up by its hands, it draws
/// its head down and in, a bend at the hips.
pub(crate) fn lean_how(
    want: &mut [Quat],
    s: &State,
    spot: Vec3,
    share: f32,
    most: f32,
    from: f32,
    deep: bool,
) {
    let k = share.clamp(0.0, 1.0);
    if k <= 0.0 || want.len() < h::PART_COUNT {
        return;
    }
    // (the trunk bends only as far as the head has to go: none with the spot under its chin,
    // all of `BEND_MOST` from `BEND_FROM` m away across the ground)
    let to = spot - s.pos[h::HEAD];
    let gap = if deep {
        to.with_y(0.0).length().hypot((-to.y).max(0.0))
    } else {
        to.with_y(0.0).length()
    };
    let need = ((gap - BEND_NONE) / (from - BEND_NONE).max(0.01)).clamp(0.0, 1.0);
    let (lc, lw, la, lh, bend) = if deep {
        (
            DEEP_CHEST,
            DEEP_WAIST,
            LEAN_ARMS,
            LEAN_FACE,
            DEEP_BEND.max(most) * need,
        )
    } else {
        (LEAN_CHEST, LEAN_WAIST, LEAN_ARMS, LEAN_FACE, most * need)
    };
    if deep {
        // (the hips bowed toward the spot: the pelvis wanted tipped, so the hips flex, the feet
        // planted)
        let way = (spot - s.pos[h::PELVIS]).with_y(0.0).normalize_or_zero();
        let axis = Vec3::Y.cross(way).normalize_or_zero();
        if axis != Vec3::ZERO {
            let bow = Quat::from_axis_angle(axis, (HIP_BOW * need * k).to_radians());
            want[h::PELVIS] = (bow * want[h::PELVIS]).normalize();
        }
    }
    let local = |part: usize, d: Vec3| (s.rot[part].inverse() * d).normalize_or_zero();
    let up_chest = local(h::CHEST, s.pos[h::HEAD] - s.pos[h::CHEST]);
    want[h::CHEST] = bent(
        turn_toward(want[h::CHEST], up_chest, spot - s.pos[h::CHEST], lc * k),
        up_chest,
        bend.to_radians(),
    );
    let up_waist = local(h::ABDOMEN, s.pos[h::CHEST] - s.pos[h::ABDOMEN]);
    want[h::ABDOMEN] = bent(
        turn_toward(want[h::ABDOMEN], up_waist, spot - s.pos[h::ABDOMEN], lw * k),
        up_waist,
        (bend * 0.6).to_radians(),
    );
    // (the face: the head's forward, its own +z as the walkers face +z)
    want[h::HEAD] = turn_toward(want[h::HEAD], Vec3::Z, spot - s.pos[h::HEAD], lh * k);
    let left = (s.pos[h::UPPER_ARM_L] - s.pos[h::UPPER_ARM_R]).normalize_or_zero();
    for (upper, fore, side) in [
        (h::UPPER_ARM_L, h::FOREARM_L, 1.0f32),
        (h::UPPER_ARM_R, h::FOREARM_R, -1.0),
    ] {
        let grip = spot + left * side * GRIP_WIDE - Vec3::Y * 0.1;
        let along = local(upper, s.pos[fore] - s.pos[upper]);
        want[upper] = turn_toward(want[upper], along, grip - s.pos[upper], la * k);
        let along = local(fore, s.pos[fore] - s.pos[upper]);
        want[fore] = turn_toward(want[fore], along, grip - s.pos[fore], la * k);
    }
}

/// How much of a lunge a zombie makes at `spot` by where it is from the way its hips face
/// (bite5): all of it within `AHEAD_ALL` degrees, none past `AHEAD_NONE`.
pub(crate) fn ahead_share(s: &State, spot: Vec3) -> f32 {
    let fwd = (s.rot[h::PELVIS] * Vec3::Z).with_y(0.0).normalize_or_zero();
    let to = (spot - s.pos[h::PELVIS]).with_y(0.0);
    // (a spot about under it is no way round: pressed on them it was the bite itself)
    if to.length() < AHEAD_NEAR {
        return 1.0;
    }
    let to = to.normalize_or_zero();
    if fwd == Vec3::ZERO || to == Vec3::ZERO {
        return 0.0;
    }
    let (all, none) = (AHEAD_ALL.to_radians().cos(), AHEAD_NONE.to_radians().cos());
    ((fwd.dot(to) - none) / (all - none)).clamp(0.0, 1.0)
}

/// Braced on its hands (bite5, `lean_how`'s `deep`): how far the chest and the waist turn toward
/// the spot (of the way), the most they lean from upright (degrees), and how far the hips bow.
const DEEP_CHEST: f32 = 0.45;
const DEEP_WAIST: f32 = 0.3;
const DEEP_BEND: f32 = 50.0;
const HIP_BOW: f32 = 0.0;

/// The lunge's whole within this of the hips' facing (degrees), none past that.
const AHEAD_ALL: f32 = 60.0;
const AHEAD_NONE: f32 = 105.0;
/// Within this of its hips across the ground (m) a spot is ahead whichever way.
const AHEAD_NEAR: f32 = 0.35;
/// A hold within this of the hips' facing (degrees) is in front of it (`grip_pull`).
const HOLD_FRONT: f32 = 45.0;
/// How far a gripping arm's forearm turns toward its chest (of the way) to curl it in.
const GRIP_CURL: f32 = 0.7;
/// How far a gripping arm's upper arm turns toward its hips (of the way), drawing the elbow down.
const GRIP_DRAW: f32 = 0.6;

/// Grippy hands' pull (bite5): the arm whose forearm is `fore` holding at `held`, its upper arm
/// drawn down toward its hips and its forearm turned toward its chest, so its elbow bends and,
/// the hand held, its own motors draw the body to it.
pub(crate) fn grip_pull(want: &mut [Quat], s: &State, fore: usize, held: Vec3) {
    let upper = fore - 1;
    let local = |part: usize, d: Vec3| (s.rot[part].inverse() * d).normalize_or_zero();
    // (its upper arm aimed at where it holds; or, `PLAY_GRIP_ARM=down`, its elbow drawn down
    // beside its trunk, as one pulls oneself to a hold)
    let how = std::env::var("PLAY_GRIP_ARM").unwrap_or_default();
    if how == "none" {
        return;
    }
    // (by where the hold is, the coordinator's, bite5: in front of its chest the hold is drawn
    // toward its mouth; to its side or behind, the curl to its chest, each the better on its own
    // side)
    let fwd = (s.rot[h::PELVIS] * Vec3::Z).with_y(0.0).normalize_or_zero();
    let to_hold = (held - s.pos[h::CHEST]).with_y(0.0).normalize_or_zero();
    // (`PLAY_GRIP_ARM=front`: measured, the blood test and spawnzs failed with it, so the curl
    // is used on every side unless asked)
    let in_front = how == "front" && fwd.dot(to_hold) >= HOLD_FRONT.to_radians().cos();
    if how == "mouth" || in_front {
        // (`PLAY_GRIP_ARM=mouth`, the coordinator's, bite5, measured worse: draw the hold toward its mouth, wherever its head is: the
        // forearm turned from its elbow toward its head, so with the hand held the head comes
        // to the hand, from in front drawing them in and its head down, from behind still
        // pulling; the upper arm left as the lunge reaches it)
        let along = local(fore, s.pos[fore] - s.pos[upper]);
        let curl = std::env::var("PLAY_GRIP_CURL")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(GRIP_CURL);
        let _ = held;
        want[fore] = turn_toward(want[fore], along, s.pos[h::HEAD] - s.pos[fore], curl);
        return;
    }
    let along = local(upper, s.pos[fore] - s.pos[upper]);
    if how == "curl" {
        // (the elbow alone: the upper arm left as the lunge reaches it)
    } else if how == "down" {
        let down = (s.pos[h::PELVIS] - s.pos[upper]).normalize_or_zero();
        want[upper] = turn_toward(want[upper], along, down, GRIP_DRAW);
    } else {
        want[upper] = turn_toward(want[upper], along, held - s.pos[upper], 1.0);
    }
    let along = local(fore, s.pos[fore] - s.pos[upper]);
    let curl = std::env::var("PLAY_GRIP_CURL")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(GRIP_CURL);
    want[fore] = turn_toward(want[fore], along, s.pos[h::CHEST] - s.pos[fore], curl);
}

impl Game {
    /// What a part takes before it comes off (`limb_takes`, a thin part `THIN` of it).
    pub(crate) fn limb_takes(&self, part: usize) -> f32 {
        let all = self.settings.get(settings::K::LimbTakes);
        if thin(part) { all * THIN } else { all }
    }

    /// A round's `push` (N·s) on part `part` (its body `b`): whether the part comes off now, all
    /// it has taken together (D-88). The head always does; the trunk never.
    pub(crate) fn wears_off(&mut self, b: BodyId, part: usize, push: f32) -> bool {
        if part == h::HEAD {
            return true;
        }
        if !limb(part) {
            return false;
        }
        let w = self.gore.wear.entry(b).or_insert(0.0);
        *w += push;
        let w = *w;
        w >= self.limb_takes(part)
    }

    /// The floor under `at` (from just above it).
    pub(crate) fn floor_under(&self, at: Vec3) -> f32 {
        self.floor_at(at.x, at.z, at.y + 0.3)
    }

    /// Where `child` comes off `body`, for the page: the stump (its parent's drawn object, the
    /// joint in that object's frame and the way out of it) and the cut end (the same on the
    /// child's object); either none if it is not drawn.
    pub(crate) fn stump_news(&self, body: &h::Body, child: usize) -> Value {
        let Some(j) = joint_at(&self.world, body, child) else {
            return Value::Null;
        };
        let end = |part: usize| -> Value {
            let Some(&b) = body.parts.get(part) else {
                return Value::Null;
            };
            let Some(o) = self.objs.iter().position(|o| o.alive && o.body == Some(b)) else {
                return Value::Null;
            };
            let Some((p, r)) = pose(&self.world, b) else {
                return Value::Null;
            };
            let at = r.inverse() * (j - p);
            let out = at.normalize_or_zero();
            json!({"obj": o, "at": [at.x, at.y, at.z], "dir": [out.x, out.y, out.z]})
        };
        let parent = h::PARTS[child].parent.map_or(0, |p| p as usize);
        json!({"stump": end(parent), "end": end(child), "joint": [j.x, j.y, j.z]})
    }

    /// The `cut` event of part `part` coming off `body` at `at`, struck along `dir` by player
    /// `by` (none: a car): its stump and cut end, the floor under it.
    pub(crate) fn cut_news(
        &self,
        body: &h::Body,
        part: usize,
        at: Vec3,
        dir: Vec3,
        by: Option<u32>,
    ) -> Value {
        let s = self.stump_news(body, part);
        let mut e = json!({
            "part": h::PARTS[part].name,
            "dir": [dir.x, dir.y, dir.z],
            "floor": self.floor_under(at),
        });
        if let Some(by) = by {
            e["by"] = json!(by);
        }
        if !s.is_null() {
            e["stump"] = s["stump"].clone();
            e["end"] = s["end"].clone();
        }
        e
    }

    /// A `strike` on flesh at `at`, along `dir`, by `by`: the page sprays along the hit.
    pub(crate) fn flesh_strike(&mut self, at: Vec3, dir: Vec3, by: Option<u32>) {
        let mut e =
            json!({"flesh": true, "dir": [dir.x, dir.y, dir.z], "floor": self.floor_under(at)});
        if let Some(by) = by {
            e["by"] = json!(by);
        }
        self.event("strike", at, e);
    }

    /// Whether `b` is flesh: a zombie's, a body's, a piece of one (drawn as flesh).
    pub(crate) fn is_flesh(&self, b: BodyId) -> bool {
        self.objs
            .iter()
            .any(|o| o.alive && o.body == Some(b) && o.mat == "flesh")
    }

    /// The dead player's body `body` is part of, and which part.
    pub(crate) fn corpse_part(&self, b: BodyId) -> Option<(usize, usize)> {
        self.corpses.iter().enumerate().find_map(|(c, body)| {
            body.parts
                .iter()
                .position(|&p| p == b)
                .filter(|&i| !body.spec.parts[i].cut)
                .map(|i| (c, i))
        })
    }

    /// Part `part` of dead player's body `c` cut off, with what hangs from it (as a zombie's,
    /// `cut_zombie`, with no brain to change): the drawn parts follow, the piece lies with the
    /// remains.
    pub(crate) fn cut_corpse(
        &mut self,
        c: usize,
        part: usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if !limb(part) && part != h::HEAD {
            return Ok(());
        }
        let old_spec = self.corpses[c].spec.clone();
        if old_spec.parts[part].cut {
            return Ok(());
        }
        let below = |mut i: usize| loop {
            if i == part {
                return true;
            }
            match h::PARTS[i].parent {
                Some(p) => i = p as usize,
                None => return false,
            }
        };
        let lost: Vec<usize> = (0..h::PART_COUNT)
            .filter(|&i| below(i) && !old_spec.parts[i].cut)
            .collect();
        let mut spec = (*old_spec).clone();
        let names: Vec<&str> = lost.iter().map(|&i| h::PARTS[i].name).collect();
        spec.cut(&names)?;
        let old_parts = self.corpses[c].parts.clone();
        let (body, fallen) = cut_body(&mut self.world, &self.corpses[c], Arc::new(spec), &lost)?;
        for (i, &from) in old_parts.iter().enumerate() {
            let to = if lost.contains(&i) {
                fallen
                    .iter()
                    .find(|f| !f.spec.parts[i].cut)
                    .map(|f| f.parts[i])
            } else {
                Some(body.parts[i])
            };
            if let (Some(to), Some(o)) = (
                to,
                self.objs
                    .iter_mut()
                    .find(|o| o.alive && o.body == Some(from)),
            ) {
                o.body = Some(to);
            }
        }
        self.gore.rebuilt(&old_parts, &body.parts);
        self.corpses[c] = body;
        self.pieces.extend(fallen);
        Ok(())
    }

    /// A blade or rounds take `part` off dead player's body `c` at `at`, along `dir`, by `by`.
    pub(crate) fn corpse_loses(
        &mut self,
        c: usize,
        part: usize,
        at: Vec3,
        dir: Vec3,
        by: Option<u32>,
    ) {
        let e = self.cut_news(&self.corpses[c], part, at, dir, by);
        self.event("cut", at, e);
        if let Err(e) = self.cut_corpse(c, part) {
            eprintln!("play: cutting a body: {e}");
        }
    }

    /// A player just killed by a round or the blade at the head: their body's head comes off
    /// (the newest body, if their death made one).
    pub(crate) fn pop_head(&mut self, bodies_before: usize, at: Vec3, dir: Vec3, by: Option<u32>) {
        if self.corpses.len() <= bodies_before {
            return;
        }
        let c = self.corpses.len() - 1;
        let head = State::read(&self.world, &self.corpses[c]).pos[h::HEAD];
        let at = if at.distance(head) < 0.6 { at } else { head };
        self.corpse_loses(c, h::HEAD, at, dir, by);
    }

    /// Player `j`'s part `part` bloody, as everyone sees their body (the page tints it), until
    /// they are healed or start again; told at `at`.
    pub(crate) fn bloody(&mut self, j: usize, part: usize, at: Vec3) {
        let id = self.players[j].id;
        let bits = self.gore.blood.entry(id).or_insert(0);
        *bits |= 1 << part;
        // (in its object's colour too, for whoever joins later)
        if let Some(&o) = self.players[j].puppet.get(part) {
            if let Some(v) = self.objs.get_mut(o).and_then(|o| o.parts.get_mut(0)) {
                v.colour["blood"] = json!(1);
            }
        }
        self.event("blood", at, json!({"who": id, "part": h::PARTS[part].name}));
    }

    /// Player `j`'s blood washed off (healed, or dead: their body keeps it).
    pub(crate) fn clean(&mut self, j: usize) {
        let id = self.players[j].id;
        if self.gore.blood.remove(&id).is_none() {
            return;
        }
        for &o in &self.players[j].puppet {
            if let Some(Value::Object(c)) = self
                .objs
                .get_mut(o)
                .and_then(|o| o.parts.get_mut(0))
                .map(|v| &mut v.colour)
            {
                c.remove("blood");
            }
        }
        let at = self.body_points(j).first().copied().unwrap_or(Vec3::ZERO);
        self.event("clean", at, json!({"who": id}));
    }

    /// Player `j`'s part nearest `at` among those in `zone` as their body is drawn (none
    /// without a pose).
    pub(crate) fn part_struck(&self, j: usize, at: Vec3, zone: wounds::Zone) -> Option<usize> {
        let posed = self.players[j].stride.pose.as_ref()?;
        posed
            .iter()
            .enumerate()
            .take(h::PART_COUNT)
            .filter(|(i, (p, _))| wounds::part_zone(*i) == zone && p.is_finite())
            .min_by(|a, b| a.1.0.distance(at).total_cmp(&b.1.0.distance(at)))
            .map(|(i, _)| i)
    }

    /// Where on player `j` a zombie's head at `head` bites: the neck, a shoulder or an arm (or,
    /// from a head low by the legs, a leg), whichever is nearest; and the part that is.
    pub(crate) fn bite_spot(&self, j: usize, head: Vec3) -> (Vec3, usize) {
        let Some(p) = self.players[j]
            .stride
            .pose
            .as_ref()
            .filter(|p| p.len() >= h::PART_COUNT)
        else {
            let at = self.body_points(j).first().copied().unwrap_or(head);
            return (at, h::CHEST);
        };
        let at = |i: usize| p[i].0;
        let spots = [
            (at(h::CHEST).lerp(at(h::HEAD), 0.55), h::CHEST),
            (at(h::UPPER_ARM_L).lerp(at(h::CHEST), 0.3), h::UPPER_ARM_L),
            (at(h::UPPER_ARM_R).lerp(at(h::CHEST), 0.3), h::UPPER_ARM_R),
            (at(h::FOREARM_L), h::FOREARM_L),
            (at(h::FOREARM_R), h::FOREARM_R),
            (at(h::THIGH_L), h::THIGH_L),
            (at(h::THIGH_R), h::THIGH_R),
            (at(h::SHIN_L), h::SHIN_L),
            (at(h::SHIN_R), h::SHIN_R),
        ];
        // (in a closed car the legs are under its dash, D-84: one reaching in through a broken
        // window bit a driver's thigh, D-101)
        let closed =
            matches!(self.aboard(j), Some(crate::seats::Car::Jolt(s)) if self.closed_car(s));
        spots
            .into_iter()
            .filter(|(s, _)| s.is_finite())
            .filter(|&(_, part)| !closed || wounds::part_zone(part) != wounds::Zone::Leg)
            .min_by(|a, b| a.0.distance(head).total_cmp(&b.0.distance(head)))
            .unwrap_or((head, h::CHEST))
    }

    /// The head of the zombie nearest player `j`'s body (on its feet or not, its head on),
    /// within `reach`: which zombie, and where its head is.
    fn holder(&self, j: usize, reach: f32) -> Option<(usize, Vec3)> {
        let pts = self.body_points(j);
        self.zombies
            .iter()
            .enumerate()
            .filter(|(_, z)| z.settle == 0 && z.brain.is_some() && !z.body.spec.parts[h::HEAD].cut)
            .map(|(i, z)| {
                let head = pose(&self.world, z.body.parts[h::HEAD]).map_or(Vec3::NAN, |p| p.0);
                let d = pts
                    .iter()
                    .map(|p| p.distance(head))
                    .fold(f32::MAX, f32::min);
                (i, head, d)
            })
            .filter(|t| t.2 < reach)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(i, head, _)| (i, head))
    }

    /// A zombie's bite on player `j`: blood sprays from the spot its head is nearest (out of the
    /// wound, toward the zombie and up), and that part is bloody.
    pub(crate) fn chomp(&mut self, j: usize) {
        self.chomp_by(j, None);
    }

    /// `chomp`, from the head at `by` when given (bite5: the zombie whose reach bit a seated
    /// rider, which has no head hold).
    pub(crate) fn chomp_by(&mut self, j: usize, by: Option<Vec3>) {
        // (the zombie whose head is on them, D-185; before, the nearest within reach)
        let head = by
            .or_else(|| {
                if self.bite.today {
                    self.holder(j, LET_GO).map(|h| h.1)
                } else {
                    self.biter(j).map(|h| h.1)
                }
            })
            .or(self.players[j].grabber);
        let Some(head) = head else {
            return;
        };
        let (spot, part) = self.bite_spot(j, head);
        let middle = self.players[j]
            .stride
            .pose
            .as_ref()
            .and_then(|p| p.get(h::CHEST).map(|q| q.0))
            .filter(|p| p.is_finite())
            .unwrap_or(spot - Vec3::Y * 0.3);
        let out = ((spot - middle).normalize_or_zero() * 0.6
            + (head - spot).normalize_or_zero() * 0.4
            + Vec3::Y * 0.5)
            .normalize_or_zero();
        let id = self.players[j].id;
        let floor = self.floor_under(spot);
        println!(
            "play: player {id} bitten at the {} ({:.2} m from the zombie's head)",
            h::PARTS[part].name,
            spot.distance(head)
        );
        self.event(
            "chomp",
            spot,
            json!({"who": id, "part": h::PARTS[part].name, "dir": [out.x, out.y, out.z],
                   "floor": floor, "gap": spot.distance(head)}),
        );
        self.bloody(j, part, spot);
    }

    /// Each tick, after the zombies have driven their bodies: each one holding someone (on foot,
    /// D-18; in an open vehicle, D-86) turns its joints toward the spot it will bite, more as the
    /// bite comes, and drives them again (`lean`); its skill's targets for the rest of it stand.
    /// The lean eases in and out (`LEAN_OUT` a second): at the bite the hold starts again from
    /// nothing, and a zombie let straight back to its skill's pose snapped upright and fell over
    /// backwards; so its head comes back a little after each bite and goes in again, and when it
    /// lets go it straightens over a second.
    pub(crate) fn lean_in(&mut self) {
        let after = self.settings.get(settings::K::BiteAfter).max(DT);
        // what each zombie holding someone is after: which zombie, the spot, how far in
        let mut aims: Vec<(usize, Vec3, f32)> = Vec::new();
        // (D-185: each zombie lunging at someone, eased in over `bite::LUNGE_IN`, and each whose
        // head is on someone, all the way, toward the nearest part of them)
        let lunges = if self.bite.today {
            Vec::new()
        } else {
            self.bite.lunges.clone()
        };
        for (key, pid, t) in lunges {
            let (Some(z), Some(j)) = (
                self.zombies
                    .iter()
                    .position(|z| z.body.parts[h::PELVIS] == key),
                self.players.iter().position(|p| p.id == pid),
            ) else {
                continue;
            };
            let Some((head, _)) = pose(&self.world, self.zombies[z].body.parts[h::HEAD]) else {
                continue;
            };
            let on = self
                .bite
                .holds
                .iter()
                .any(|h| h.zombie == key && h.player == pid)
                || self.bite.grips.iter().any(|g| g.1 == key && g.0 == pid);
            let share = if on {
                1.0
            } else {
                (t / bite::LUNGE_IN).min(1.0)
            };
            let spot = self.bite_spot(j, head).0;
            // (forward only, head first: bite5, the owner, 2026-11-23, "zombies lunging backwards
            // is no good though"; a spot behind or beside it, as when it walked on past whoever it
            // held, leaned its trunk back over its hips; eased off as any lean is, `LEAN_OUT`)
            let ahead = ahead_share(&State::read(&self.world, &self.zombies[z].body), spot);
            aims.push((z, spot, share * ahead));
        }
        for j in 0..self.players.len() {
            if !self.bite.today {
                break;
            }
            let held = if self.players[j].grabber.is_some() {
                self.players[j].grabbed
            } else if self.aboard(j).is_some() {
                // (in an open vehicle, D-86, or through a closed car's broken window, D-101)
                self.pvp.get(&self.players[j].id).map_or(0.0, |h| h.held)
            } else {
                0.0
            };
            if held <= 0.0 {
                continue;
            }
            let Some((z, head)) = self.holder(j, LET_GO) else {
                continue;
            };
            if !aims.iter().any(|a| a.0 == z) {
                let (spot, _) = self.bite_spot(j, head);
                aims.push((z, spot, (held / (after * LEAN_BY)).min(1.0)));
            }
        }
        for z in 0..self.zombies.len() {
            let key = self.zombies[z].body.parts[h::PELVIS];
            let was = self.gore.leans.get(&key).copied();
            let (target, spot) = match (aims.iter().find(|a| a.0 == z), was) {
                (Some(a), _) => (a.2, a.1),
                (None, Some((_, spot))) => (0.0, spot),
                (None, None) => continue,
            };
            let now = was.map_or(0.0, |w| w.0);
            let share = if target >= now {
                target
            } else {
                (now - LEAN_OUT * DT).max(target)
            };
            if share <= 0.0 {
                self.gore.leans.remove(&key);
                continue;
            }
            self.gore.leans.insert(key, (share, spot));
            if self.gore.lean_off || self.tick < self.zombies[z].stunned {
                continue;
            }
            let state = State::read(&self.world, &self.zombies[z].body);
            let Some(mut want) = self.zombies[z].brain.as_ref().and_then(|b| b.asked(&state))
            else {
                continue;
            };
            if self.bite.today {
                lean(&mut want, &state, spot, share);
            } else {
                let most = self.bite.bend.unwrap_or(bite::LUNGE_BEND);
                let ahead = ahead_share(&state, spot);
                #[cfg(test)]
                if self.tick.is_multiple_of(15) && std::env::var_os("BITE_TRACE").is_some() {
                    eprintln!(
                        "LEANTRACE {:.2} s zombie {z}: share {share:.2}, ahead {ahead:.2}, spot {:.2} m from its hips across the ground, chest up {:.2}",
                        self.tick as f32 * DT,
                        (spot - state.pos[h::PELVIS]).with_y(0.0).length(),
                        state.upright()
                    );
                }
                let key = self.zombies[z].body.parts[h::PELVIS];
                let deep = self.bite.hands.iter().any(|g| g.zombie == key);
                lean_how(
                    &mut want,
                    &state,
                    spot,
                    share * ahead,
                    most,
                    bite::LUNGE_FROM,
                    deep,
                );
                // (grippy hands: each arm whose hand holds them reaches to where it holds and
                // curls toward the chest on its own motors, drawing it in by the hands)
                let key = self.zombies[z].body.parts[h::PELVIS];
                for hg in self.bite.hands.iter().filter(|g| g.zombie == key) {
                    let Some(j) = self.players.iter().position(|p| p.id == hg.player) else {
                        continue;
                    };
                    let Some(feet) = self.players[j]
                        .character
                        .and_then(|c| self.world.character(c).ok())
                        .map(|c| Vec3::from(c.position()))
                    else {
                        continue;
                    };
                    grip_pull(&mut want, &state, hg.part, feet + hg.at);
                }
            }
            if let Err(e) = control::drive(&mut self.world, &self.zombies[z].body, &state, &want) {
                eprintln!("play: a zombie's bite: {e}");
            }
        }
        // (none kept for a zombie gone or rebuilt)
        if self.tick % 60 == 0 {
            let alive: HashSet<BodyId> = self
                .zombies
                .iter()
                .map(|z| z.body.parts[h::PELVIS])
                .collect();
            self.gore.leans.retain(|k, _| alive.contains(k));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::guns::tests as gt;
    use crate::guns::{Gun, Kind};

    /// The arms' and legs' parts a round or a blade can take off (the feet hang off the shins).
    pub(crate) const LIMBS: [usize; 8] = [
        h::UPPER_ARM_L,
        h::FOREARM_L,
        h::UPPER_ARM_R,
        h::FOREARM_R,
        h::THIGH_L,
        h::SHIN_L,
        h::THIGH_R,
        h::SHIN_R,
    ];

    /// The zombie part a ray from player 0's eye to `at` first meets, if any.
    fn first_part(g: &Game, z: usize, at: Vec3) -> Option<usize> {
        let eye = gt::feet(g) + Vec3::Y * (HEIGHT - 0.18);
        let d = (at - eye).normalize() * 60.0;
        let ray = oxijolt::RayCast::new(v3(eye), d.into());
        let hit = g.world.cast_ray(&ray, &QueryFilter::new()).ok().flatten()?;
        g.zombies[z].body.parts.iter().position(|&p| p == hit.body)
    }

    /// One row of the gun table: `kind` from `d` m, down the sights, at each limb of a fresh
    /// zombie standing there: the rounds it took to come off (up to `most`), or none; which part
    /// the first round met, if not the one aimed at.
    fn gun_row(kind: Kind, d: f32, most: usize) -> Vec<(usize, Option<usize>, Option<usize>)> {
        gun_row_met(kind, d, most, false)
    }

    /// As `gun_row`, with what each round met first when `every` (D-186's addition): the part
    /// another stood in front of at any round, not only the first.
    fn gun_row_met(
        kind: Kind,
        d: f32,
        most: usize,
        every: bool,
    ) -> Vec<(usize, Option<usize>, Option<usize>)> {
        let mut out = Vec::new();
        for &part in &LIMBS {
            let mut g = gt::armed(Gun::full(kind), d);
            let z = g.zombies.len() - 1;
            let mut took = None;
            let mut met = None;
            for n in 1..=most {
                if g.zombies[z].gibbed || g.zombies[z].body.spec.parts[part].cut {
                    break;
                }
                let at = State::read(&g.world, &g.zombies[z].body).pos[part];
                if (n == 1 || every) && met.is_none() {
                    met = first_part(&g, z, at).filter(|&p| p != part);
                }
                gt::shoot_at(&mut g, at);
                for _ in 0..20 {
                    g.step();
                }
                if g.zombies[z].body.spec.parts[part].cut {
                    took = Some(n);
                    break;
                }
            }
            out.push((part, took, met));
        }
        out
    }

    /// D-88: how readily a zombie's arms and legs come off to each gun: rounds down the sights
    /// at each limb in turn until it comes off, four at most.
    #[test]
    #[ignore = "a measure: cargo test limb_loss_guns -- --ignored --nocapture"]
    fn limb_loss_guns() {
        for (kind, d) in [
            (Kind::Pistol, 6.0f32),
            (Kind::Rifle, 15.0),
            (Kind::Shotgun, 4.0),
            (Kind::Shotgun, 10.0),
        ] {
            let row = gun_row(kind, d, 4);
            let first = row.iter().filter(|r| r.1 == Some(1)).count();
            let cells: Vec<String> = row
                .iter()
                .map(|(p, took, met)| {
                    format!(
                        "{} {}{}",
                        h::PARTS[*p].name,
                        took.map_or("-".to_string(), |n| n.to_string()),
                        met.map_or(String::new(), |m| format!(" (met {})", h::PARTS[m].name))
                    )
                })
                .collect();
            eprintln!(
                "LIMBS {} at {d} m: off on the first round {first} of 8; rounds to take each: {}",
                kind.spec().name,
                cells.join(", ")
            );
        }
    }

    /// A jeep at `kmh` into a zombie standing 4.5 m ahead (as `run_into_zombie`), held at that
    /// speed until its middle is 3.2 m from the zombie (its nose about a metre off), then let
    /// go: the parts that came off, whether it came apart, the jeep's speed as the zombie was
    /// first jolted (km/h) and the hardest jolt of a limb (m/s), over the next two seconds.
    pub(crate) fn car_into_zombie(kmh: f32) -> (Vec<String>, bool, f32, f32) {
        let speed = kmh / 3.6;
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        // (the first jeep, set back where it was parked in the street where players started
        // until it went to the fountain, D-140: 4.4 m east of the old start and 6 m north, at the
        // kerb, facing up the street)
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "jeep")
            .expect("a jeep");
        let s = g.city.spawn;
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        g.spawn_vehicle(
            model,
            file,
            group,
            Vec3::new(s[0] + 4.4, 0.0, s[2] + 6.0),
            0.0,
            false,
            None,
        )
        .unwrap();
        g.enter_running(0, slot).expect("in the jeep");
        let (c, r) = pose(&g.world, g.vehs[slot].built.chassis).expect("a chassis");
        let fwd = (r * Vec3::Z).with_y(0.0).normalize();
        g.spawn_zombie(c.with_y(0.0) + fwd * 4.5, 0.0)
            .expect("a zombie");
        for _ in 0..60 {
            g.step();
        }
        g.events.clear();
        let z = g.zombies.len() - 1;
        let bodies: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
            .chain(
                g.vehs[slot]
                    .built
                    .panels
                    .iter()
                    .filter(|p| p.weld.is_some())
                    .map(|p| p.body),
            )
            .collect();
        let (mut at_hit, mut jolt) = (None, 0.0f32);
        let mut last: Option<Vec<Vec3>> = None;
        for _ in 0..120 {
            let chassis = pose(&g.world, g.vehs[slot].built.chassis).map_or(Vec3::ZERO, |p| p.0);
            let zombie = State::read(&g.world, &g.zombies[z].body).pos[h::PELVIS];
            if chassis.with_y(0.0).distance(zombie.with_y(0.0)) > 3.2 && at_hit.is_none() {
                for &b in &bodies {
                    if let Ok(mut b) = g.world.body_mut(b) {
                        b.activate();
                        let _ = b.set_linear_velocity((fwd * speed).into());
                    }
                }
            }
            let car = g
                .world
                .body(g.vehs[slot].built.chassis)
                .map_or(0.0, |b| Vec3::from(b.linear_velocity()).length() * 3.6);
            g.step();
            if g.zombies[z].gibbed {
                at_hit.get_or_insert(car);
                break;
            }
            let now = State::read(&g.world, &g.zombies[z].body).vel;
            if let Some(was) = last.as_ref().filter(|w| w.len() == now.len()) {
                let most = LIMBS
                    .iter()
                    .map(|&i| (now[i] - was[i]).length())
                    .fold(0.0f32, f32::max);
                let any = (0..now.len())
                    .map(|i| (now[i] - was[i]).length())
                    .fold(0.0f32, f32::max);
                if any > 2.0 {
                    at_hit.get_or_insert(car);
                }
                jolt = jolt.max(most);
            }
            last = Some(now);
        }
        // (each piece off by its top part, a foot among them: the car takes any limb part, D-88)
        let spec = &g.zombies[z].body.spec;
        let gone: Vec<String> = (0..h::PART_COUNT)
            .filter(|&p| spec.parts[p].cut)
            .filter(|&p| {
                h::PARTS[p]
                    .parent
                    .is_none_or(|q| !spec.parts[q as usize].cut)
            })
            .map(|p| h::PARTS[p].name.to_string())
            .collect();
        (gone, g.zombies[z].gibbed, at_hit.unwrap_or(0.0), jolt)
    }

    /// D-88: what a jeep does to a zombie it runs into, by its speed.
    #[test]
    #[ignore = "a measure: cargo test limb_loss_cars -- --ignored --nocapture"]
    fn limb_loss_cars() {
        for kmh in [10.0f32, 15.0, 20.0, 25.0, 30.0, 40.0] {
            let (gone, apart, hit, jolt) = car_into_zombie(kmh);
            eprintln!(
                "CAR a jeep at {kmh} km/h (at the hit {hit:.1} km/h, a limb jolted {jolt:.1} m/s at most): {}",
                if apart {
                    "apart".to_string()
                } else if gone.is_empty() {
                    "nothing off".to_string()
                } else {
                    format!("off: {}", gone.join(", "))
                }
            );
        }
    }

    /// A game with one player holding the sword, a zombie set down `ahead` m in front of them,
    /// looking at height `y` on it (as `face_to_face`).
    fn sword_at(ahead: f32, y: f32) -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        g.give_wand(0, crate::Tool::Sword);
        let feet = gt::feet(&g);
        g.spawn_zombie(feet - Vec3::Z * ahead, 0.0)
            .expect("a zombie");
        g.players[0].input.yaw = 0.0;
        g.players[0].input.pitch = (y - (HEIGHT - 0.18)).atan2(ahead);
        for _ in 0..60 {
            g.step();
        }
        g
    }

    /// The sword lit aside and waved across `half` radians either side of the look over
    /// `ticks`, then let go (as `wave`).
    fn sweep(g: &mut Game, half: f32, ticks: u32) {
        let yaw = g.players[0].input.yaw;
        g.players[0].input.grab = true;
        g.players[0].input.yaw = yaw - half;
        for _ in 0..10 {
            g.step();
        }
        for i in 0..=ticks {
            g.players[0].input.yaw = yaw - half + 2.0 * half * i as f32 / ticks as f32;
            g.step();
        }
        g.players[0].input.grab = false;
        g.players[0].input.yaw = yaw;
        for _ in 0..8 {
            g.step();
        }
    }

    /// D-88: the sword waved at a zombie's arms and at its legs: the limbs its blade met, and
    /// those that came off.
    #[test]
    #[ignore = "a measure: cargo test limb_loss_sword -- --ignored --nocapture"]
    fn limb_loss_sword() {
        let (mut met, mut off) = (0, 0);
        for (y, ahead) in [(1.1f32, 1.0f32), (1.2, 1.2), (0.5, 1.0), (0.35, 1.2)] {
            let mut g = sword_at(ahead, y);
            let z = g.zombies.len() - 1;
            g.events.clear();
            sweep(&mut g, 0.7, 16);
            let limb = |name: &str| {
                LIMBS.iter().any(|&p| h::PARTS[p].name == name) || name.starts_with("foot")
            };
            let cut: Vec<String> = g
                .events
                .iter()
                .filter(|e| e["k"] == "cut")
                .filter_map(|e| e["part"].as_str().map(str::to_string))
                .filter(|n| limb(n))
                .collect();
            // (off, or cut through along the blade: the sword's plane)
            let gone = LIMBS
                .iter()
                .filter(|&&p| g.zombies[z].body.spec.parts[p].lost())
                .count();
            met += cut.len();
            off += cut
                .iter()
                .filter(|n| {
                    h::PARTS
                        .iter()
                        .position(|p| p.name == n.as_str())
                        .is_some_and(|i| g.zombies[z].body.spec.parts[i].lost())
                })
                .count();
            eprintln!(
                "SWORD at {y} m high, {ahead} m off: the blade met {cut:?}; {gone} limb parts gone"
            );
        }
        eprintln!("SWORD limbs met {met}, off {off}");
    }

    /// The process's CPU time so far, ms (user, kernel), from /proc/self/stat.
    fn cpu() -> (f64, f64) {
        std::fs::read_to_string("/proc/self/stat").map_or((0.0, 0.0), |s| {
            let f: Vec<&str> = s
                .rsplit(')')
                .next()
                .unwrap_or("")
                .split_whitespace()
                .collect();
            let tick = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            (tick(11) * 10.0, tick(12) * 10.0)
        })
    }

    /// Steps `n` ticks: ms a step by the clock and by the process's CPU (user and kernel), and
    /// the slowest step.
    fn timed(g: &mut Game, n: usize) -> (f64, f64, f64) {
        let (t0, c0) = (Instant::now(), cpu());
        let mut worst = 0.0f64;
        for _ in 0..n {
            let t = Instant::now();
            g.step();
            worst = worst.max(t.elapsed().as_secs_f64() * 1000.0);
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / n as f64;
        let c1 = cpu();
        (ms, ((c1.0 - c0.0) + (c1.1 - c0.1)) / n as f64, worst)
    }

    /// D-88: the server's step in a gory scene: twelve zombies set down round a player, then
    /// four taken apart, four with limbs cut off, and one at the player biting; a step's cost
    /// before the gore and in the ten seconds after.
    #[test]
    #[ignore = "a measure: cargo test gory_step_time -- --ignored --nocapture"]
    fn gory_step_time() {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        let feet = gt::feet(&g);
        let first = g.zombies.len();
        for i in 0..12 {
            let a = i as f32 * std::f32::consts::TAU / 12.0;
            let r = if i == 0 { 0.9 } else { 4.0 + (i % 3) as f32 };
            g.spawn_zombie(feet + Vec3::new(a.sin(), 0.0, a.cos()) * r, a)
                .expect("a zombie");
        }
        for _ in 0..120 {
            g.step();
        }
        let calm = timed(&mut g, 600);
        let bodies_calm = g.world.body_count();
        for z in first + 1..first + 5 {
            let along = Vec3::new(8.0, 1.0, 3.0);
            g.gib_zombie(z, along, None).expect("apart");
        }
        for z in first + 5..first + 9 {
            for part in [h::FOREARM_L, h::SHIN_R] {
                g.cut_zombie(z, part).expect("cut");
            }
        }
        let gory = timed(&mut g, 600);
        eprintln!(
            "GORY STEP: calm {:.2} ms a step ({:.2} ms CPU, slowest {:.1}), {} bodies; after four apart and eight limbs off {:.2} ms ({:.2} ms CPU, slowest {:.1}), {} bodies",
            calm.0,
            calm.1,
            calm.2,
            bodies_calm,
            gory.0,
            gory.1,
            gory.2,
            g.world.body_count(),
        );
    }

    /// D-88: a pistol takes a forearm or a shin in one round and an upper arm or a thigh in two
    /// (D-84: never); the rifle and the shotgun close up as before; the zombie lives. D-186's
    /// addition: a limb is left out when anything stood in front of it at any round, not only the
    /// first (the owner, 2026-11-19, Q218: "sound like flaky tests that should either be dropped or
    /// rewritten": on the 104_02 walk trained on slopes the left forearm swings across the left
    /// thigh at the second round, and that round took the forearm's hit).
    #[test]
    fn a_pistol_takes_limbs_now() {
        let row = gun_row_met(Kind::Pistol, 6.0, 4, true);
        for (part, took, met) in &row {
            eprintln!(
                "PISTOL at its {}: {}{}",
                h::PARTS[*part].name,
                took.map_or("not off in 4".to_string(), |n| format!("off at round {n}")),
                met.map_or(String::new(), |m| format!(
                    " (a round met its {} first)",
                    h::PARTS[m].name
                ))
            );
        }
        // (a part another stood in front of at any round is left out: the round met that one)
        let clear: Vec<_> = row.iter().filter(|r| r.2.is_none()).collect();
        assert!(clear.len() >= 6, "most limbs in the open: {row:?}");
        for (part, took, _) in clear {
            let most = if thin(*part) { 1 } else { 2 };
            assert!(
                took.is_some_and(|n| n <= most),
                "the {} came off at {took:?}, wanted by round {most}",
                h::PARTS[*part].name
            );
        }
    }

    /// D-88: a limb off by rounds lives on (only the head kills), and its stump and cut end are
    /// told: the drawn things each is on, both alive, not the same.
    #[test]
    fn a_limb_shot_off_tells_its_stump() {
        let mut g = gt::armed(Gun::full(Kind::Pistol), 6.0);
        let z = g.zombies.len() - 1;
        let at = State::read(&g.world, &g.zombies[z].body).pos[h::SHIN_R];
        g.events.clear();
        gt::shoot_at(&mut g, at);
        let cut = g
            .events
            .iter()
            .find(|e| e["k"] == "cut")
            .cloned()
            .expect("a cut");
        let (s, e) = (cut["stump"]["obj"].as_u64(), cut["end"]["obj"].as_u64());
        eprintln!(
            "STUMP cut {}: stump on {s:?} at {}, end on {e:?} at {}, floor {}",
            cut["part"], cut["stump"]["at"], cut["end"]["at"], cut["floor"]
        );
        let alive =
            |o: Option<u64>| o.is_some_and(|o| g.objs.get(o as usize).is_some_and(|o| o.alive));
        assert!(alive(s) && alive(e) && s != e, "{cut}");
        assert!(g.zombies[z].brain.is_some(), "a shin off does not kill");
        // (each object's joint within a part's length of its middle)
        for k in ["stump", "end"] {
            let v = &cut[k]["at"];
            let l = (0..3)
                .map(|i| v[i].as_f64().unwrap_or(9.0).powi(2))
                .sum::<f64>()
                .sqrt();
            assert!(l < 0.5, "{k} at {l:.2} m from its middle");
        }
    }

    /// D-88: a jeep at 20 km/h takes off a limb it meets and leaves the zombie in one piece, at
    /// 10 km/h nothing comes off, at 40 km/h it comes apart as before (D-21).
    #[test]
    fn a_jeep_takes_a_limb_from_fifteen() {
        let (slow, apart_slow, ..) = car_into_zombie(10.0);
        let (mid, apart_mid, ..) = car_into_zombie(20.0);
        let (_, apart_fast, ..) = car_into_zombie(40.0);
        eprintln!(
            "JEEP 10 km/h: {slow:?} {apart_slow}; 20 km/h: {mid:?} {apart_mid}; 40 km/h apart {apart_fast}"
        );
        assert!(slow.is_empty() && !apart_slow, "at 10 km/h: {slow:?}");
        assert!(!mid.is_empty() && !apart_mid, "at 20 km/h: {mid:?}");
        assert!(
            !mid.contains(&"head".to_string()),
            "a car under the gib speed takes no head"
        );
        assert!(apart_fast, "at 40 km/h it comes apart");
    }

    /// A game with one player on a floor of their own at x = 1000 (away from the horde) and a
    /// zombie set down `gap` m in front of them, facing them.
    fn bitten_scene(gap: f32) -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(40.0, 1.0, 40.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let cid = g.players[0].character.expect("on foot");
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(1000.0, 0.05, 0.0))
            .unwrap();
        g.players[0].vel = Vec3::ZERO;
        g.players[0].input.yaw = 0.0;
        g.spawn_zombie(Vec3::new(1000.0, 0.0, -gap), 0.0)
            .expect("a zombie");
        g
    }

    /// D-88: a zombie holding you goes in with its mouth: from four places round a player standing
    /// still it bites every time, its head on average within `NEAR` of the spot it bites at the
    /// first bite. D-186's addition: judged on D-88's bite alone (the owner, 2026-11-19, Q217:
    /// "only test what we use"); before, D-84's bite (pulled all the way in, no lean) in the same
    /// scenes was the yardstick, the head nearer than its by 0.1 m and no more than one fall more,
    /// and on the 104_02 walk trained on slopes D-84's bite seldom bites at all.
    #[test]
    fn a_zombie_bites_with_its_mouth() {
        // (the head's mean distance from the spot at the bite, m: D-84's bite measured 0.72 in these
        // four scenes on D-186's day, less the 0.1 the comparison asked)
        const NEAR: f32 = 0.6;
        let with: Vec<Option<(f32, String, f32, f32, u32)>> = [0.0f32, 0.8, -0.8, 3.1]
            .iter()
            .map(|&side| first_bite(0.9, side, true))
            .collect();
        let gw: Vec<f32> = with.iter().flatten().map(|r| r.2).collect();
        let falls: u32 = with.iter().flatten().map(|r| r.4).sum();
        let mean = gw.iter().sum::<f32>() / gw.len().max(1) as f32;
        eprintln!(
            "BITE D-88: {} of 4 bitten, the head {mean:.2} m from the spot at the bite on average ({gw:.2?}), falls up to 1.5 s after it {falls}",
            gw.len(),
        );
        assert_eq!(gw.len(), 4, "it bit from every place");
        assert!(
            mean < NEAR,
            "the head {mean:.2} m from the spot, wanted under {NEAR}"
        );
    }

    /// D-88: a bite sprays from the spot bitten and leaves that part bloody, as the others see
    /// the bitten one's body (and as late joiners are told); dead, their body keeps the blood
    /// and the living body is washed for the next life.
    #[test]
    fn a_bite_leaves_blood_and_the_body_keeps_it() {
        let mut g = bitten_scene(0.9);
        let mut chomp = None;
        for _ in 0..600 {
            g.events.clear();
            g.step();
            if let Some(e) = g.events.iter().find(|e| e["k"] == "chomp") {
                chomp = Some((e.clone(), g.events.clone()));
                break;
            }
        }
        let (e, all) = chomp.expect("a bite within 10 s");
        let id = g.players[0].id;
        let part = h::PARTS
            .iter()
            .position(|p| p.name == e["part"].as_str().unwrap_or(""))
            .expect("a part");
        eprintln!("CHOMP {e}");
        assert!(
            all.iter()
                .any(|b| b["k"] == "blood" && b["who"] == id && b["part"] == e["part"])
        );
        assert!(g.gore.bled(id) & (1 << part) != 0);
        let puppet = g.players[0].puppet[part];
        assert_eq!(
            g.obj_json(puppet)["parts"][0]["c"]["blood"],
            1,
            "told to whoever joins"
        );
        let bodies = g.corpses.len();
        g.events.clear();
        g.kill_aboard(0, Cause::Creature);
        assert_eq!(g.corpses.len(), bodies + 1);
        let corpse_part = g.corpses[bodies].parts[part];
        let o = g
            .objs
            .iter()
            .position(|o| o.alive && o.body == Some(corpse_part))
            .expect("the body's part drawn");
        assert_eq!(
            g.obj_json(o)["parts"][0]["c"]["blood"],
            1,
            "the body keeps it"
        );
        assert!(
            g.obj_json(puppet)["parts"][0]["c"]["blood"].is_null(),
            "washed"
        );
        assert!(g.events.iter().any(|e| e["k"] == "clean" && e["who"] == id));
    }

    /// D-88: a player killed by a round at the head loses their body's head, its stump told; at
    /// the chest it stays on.
    #[test]
    fn a_head_shot_takes_the_bodys_head() {
        let mut g = bitten_scene(30.0);
        for _ in 0..10 {
            g.step();
        }
        let head = g.players[0].stride.pose.as_ref().expect("a pose")[h::HEAD].0;
        let bodies = g.corpses.len();
        g.events.clear();
        g.wound(
            0,
            wounds::Zone::Head,
            head,
            Vec3::Z,
            Some(7),
            Cause::Gun,
            wounds::Hit::Round,
        );
        let c = &g.corpses[bodies];
        let cut = g.events.iter().find(|e| e["k"] == "cut").cloned();
        eprintln!("HEADSHOT cut {cut:?}");
        assert!(c.spec.parts[h::HEAD].cut, "the body's head is off");
        assert!(cut.is_some_and(|e| e["part"] == "head" && e["stump"]["obj"].is_u64()));
        // (the chest: dead, the head on)
        let mut g = bitten_scene(30.0);
        for _ in 0..10 {
            g.step();
        }
        let chest = g.players[0].stride.pose.as_ref().expect("a pose")[h::CHEST].0;
        let bodies = g.corpses.len();
        g.wound(
            0,
            wounds::Zone::Chest,
            chest,
            Vec3::Z,
            Some(7),
            Cause::Gun,
            wounds::Hit::Round,
        );
        assert!(!g.corpses[bodies].spec.parts[h::HEAD].cut);
    }

    /// D-88: the gore setting goes to the pages with the sky, 1 unless changed.
    #[test]
    fn the_gore_setting_goes_with_the_sky() {
        let g = Game::new(1987, &repo_root()).expect("a game");
        let sky: Value = serde_json::from_str(&g.sky_message()).expect("json");
        assert_eq!(sky["gore"], 1.0);
        assert_eq!(g.settings.get(settings::K::LimbTakes), LIMB_TAKES);
    }

    /// One bite scene: a zombie set down `gap` m from a player standing still, `side` radians
    /// round from straight ahead of them; the lean in or left out. The first bite: when (s),
    /// the part, the gap from the zombie's head to the spot bitten at the bite, and the closest
    /// its head came to that spot over the hold; the zombie's falls up to 1.5 s after it.
    fn first_bite(gap: f32, side: f32, lean: bool) -> Option<(f32, String, f32, f32, u32)> {
        let mut g = bitten_scene(30.0);
        let z = g.zombies.len() - 1;
        let at = Vec3::new(1000.0 + side.sin() * gap, 0.0, -side.cos() * gap);
        let yaw = (1000.0 - at.x).atan2(-at.z);
        let pose: Vec<(Vec3, Quat)> = {
            let b = h::spawn_with(
                &mut g.world,
                g.zombies[z].body.spec.clone(),
                &h::settings_for(&g.zombies[z].body.spec, 1.0, true),
                at,
                yaw,
            )
            .expect("a body");
            let out = b
                .parts
                .iter()
                .map(|&p| pose(&g.world, p).expect("a part"))
                .collect();
            g.world.remove_ragdoll(b.id).expect("gone");
            out
        };
        for (&part, (p, r)) in g.zombies[z].body.parts.iter().zip(&pose) {
            if let Ok(mut b) = g.world.body_mut(part) {
                let _ = b.set_position(v3(*p), oxijolt::Activation::Activate);
                let _ = b.set_rotation((*r).into(), oxijolt::Activation::Activate);
            }
        }
        g.gore.lean_off = !lean;
        g.gore.pull_all = !lean;
        let mut near = f32::MAX;
        for t in 0..(8.0 / DT) as usize {
            g.events.clear();
            g.step();
            if g.players[0].grabbed > 0.0 {
                let head = State::read(&g.world, &g.zombies[z].body).pos[h::HEAD];
                near = near.min(g.bite_spot(0, head).0.distance(head));
            }
            if let Some(e) = g.events.iter().find(|e| e["k"] == "chomp").cloned() {
                // (and its falls over the 1.5 s after the bite too)
                for _ in 0..(1.5 / DT) as usize {
                    g.step();
                }
                let falls = g.zombies[z].brain.as_ref().map_or(0, |b| b.falls);
                return Some((
                    t as f32 * DT,
                    e["part"].as_str().unwrap_or("?").to_string(),
                    e["gap"].as_f64().unwrap_or(9.0) as f32,
                    near,
                    falls,
                ));
            }
        }
        None
    }

    /// One bite fall (D-186's sixth addition): a zombie of `kind` on `walk` posed `gap` m from a
    /// player standing still, `side` round them, as `first_bite` poses it, on `ground` ("level";
    /// "kerb": the player on a 0.15 m kerb whose face is 0.2 m before them; "hills": the floor
    /// tilted 2.25%, the steepest of the town's 1 m hills, up toward the player). Whether it bit
    /// within 8 s, whether it fell within 1.5 s of the bite, the seconds from that fall to its
    /// brain's next up (watched 20 s), and which way it lay as that get-up began.
    fn bite_fall(
        ground: &str,
        kind: &str,
        walk: &str,
        gap: f32,
        side: f32,
    ) -> (bool, bool, Option<f32>, Option<gmat::brain::Lie>) {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        let tilt = if ground == "hills" {
            0.0225f32.atan()
        } else {
            0.0
        };
        g.world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(40.0, 1.0, 40.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(1000.0, -1.0, 0.0))
                    .rotation(Quat::from_rotation_x(tilt).into())
                    .friction(0.9),
            )
            .unwrap();
        if ground == "kerb" {
            g.world
                .create_body(
                    &Shape::new_box(oxijolt::Vec3::new(4.0, 0.075, 2.0)).unwrap(),
                    &BodySettings::new_static()
                        .position(RVec3::new(1000.0, 0.075, 1.8))
                        .friction(0.9),
                )
                .unwrap();
        }
        let you = g.floor_at(1000.0, 0.0, 3.0);
        let cid = g.players[0].character.expect("on foot");
        g.world
            .character_mut(cid)
            .unwrap()
            .set_position(RVec3::new(1000.0, you + 0.05, 0.0))
            .unwrap();
        g.players[0].vel = Vec3::ZERO;
        g.players[0].input.yaw = 0.0;
        let k = g
            .kits
            .iter()
            .position(|kit| kit.model == kind)
            .unwrap_or_else(|| panic!("no kind {kind}"));
        let w = match g.kits[k].walks.iter().position(|x| x.0 == walk) {
            Some(i) => i,
            None => {
                let path = repo_root().join(walk);
                let pol = Policy::load(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                g.kits[k]
                    .walks
                    .push((walk.to_string(), Box::leak(Box::new(pol))));
                g.kits[k].walks.len() - 1
            }
        };
        let var = if kind == "city-zombie-strong" {
            Variant {
                size: STRONG_SIZE,
                tint: STRONG_TINT,
                ..Variant::default()
            }
        } else {
            Variant::default()
        };
        let far = Vec3::new(1000.0, g.floor_at(1000.0, -30.0, 3.0), -30.0);
        g.spawn_zombie_as(k, w, var, false, far, 0.0)
            .expect("a zombie");
        let z = g.zombies.len() - 1;
        let (x, zz) = (1000.0 + side.sin() * gap, -side.cos() * gap);
        let at = Vec3::new(x, g.floor_at(x, zz, 3.0), zz);
        let yaw = (1000.0 - at.x).atan2(-at.z);
        let posed: Vec<(Vec3, Quat)> = {
            let b = h::spawn_with(
                &mut g.world,
                g.zombies[z].body.spec.clone(),
                &h::settings_for(&g.zombies[z].body.spec, 1.0, true),
                at,
                yaw,
            )
            .expect("a body");
            let out = b
                .parts
                .iter()
                .map(|&p| pose(&g.world, p).expect("a part"))
                .collect();
            g.world.remove_ragdoll(b.id).expect("gone");
            out
        };
        for (&part, (p, r)) in g.zombies[z].body.parts.iter().zip(&posed) {
            if let Ok(mut b) = g.world.body_mut(part) {
                let _ = b.set_position(v3(*p), oxijolt::Activation::Activate);
                let _ = b.set_rotation((*r).into(), oxijolt::Activation::Activate);
            }
        }
        let key = g.zombies[z].body.parts[h::PELVIS];
        let brain = |g: &Game| {
            g.zombies
                .iter()
                .find(|q| q.body.parts[h::PELVIS] == key)
                .and_then(|q| q.brain.as_ref())
                .map(|b| (b.falls, b.ups, b.now, b.lay))
        };
        let mut bit = None;
        for t in 0..(8.0 / DT) as u64 {
            g.events.clear();
            g.step();
            if g.events.iter().any(|e| e["k"] == "chomp") {
                bit = Some(t);
                break;
            }
        }
        let Some(_) = bit else {
            return (false, false, None, None);
        };
        let Some((falls0, _, _, _)) = brain(&g) else {
            return (true, false, None, None);
        };
        let mut fell_at = None;
        for t in 0..(1.5 / DT) as u64 {
            g.step();
            if brain(&g).is_some_and(|b| b.0 > falls0) {
                fell_at = Some(t);
                break;
            }
        }
        let Some(_) = fell_at else {
            return (true, false, None, None);
        };
        let ups0 = brain(&g).map_or(0, |b| b.1);
        // (`BITE_FALL_AWAY=1`: the one bitten taken 10 m off as it falls, to see what they cost)
        if std::env::var("BITE_FALL_AWAY").is_ok_and(|v| v == "1") {
            let away = g.floor_at(1012.0, 0.0, 3.0);
            let _ = g.world.character_mut(cid).unwrap().set_position(RVec3::new(
                1012.0,
                away + 0.05,
                0.0,
            ));
        }
        let (mut up, mut lay) = (None, None);
        for t in 0..(20.0 / DT) as u64 {
            g.step();
            let Some(b) = brain(&g) else { break };
            if lay.is_none() && b.2 == gmat::brain::Now::GettingUp {
                lay = b.3;
            }
            if b.1 > ups0 {
                up = Some(t as f32 * DT);
                break;
            }
        }
        (true, true, up, lay)
    }

    /// D-186's sixth addition, measured: the bite falls of every walk the town deals (the city
    /// zombie's three, `BITE_FALL_WALKS`, and the strong zombie on its two), at the bite test's
    /// twelve places, on the level, at a kerb and on a 1 m hill's slope (`bite_fall`): of those
    /// that fell within 1.5 s of their bite, how many were up again within 15 s and within 20 s of
    /// the fall, and by the way they lay.
    #[test]
    #[ignore = "a measure: cargo test --release bite_fall_measured -- --ignored --nocapture"]
    fn bite_fall_measured() {
        let walks: Vec<(String, String)> = std::env::var("BITE_FALL_WALKS")
            .unwrap_or_else(|_| {
                "city-zombie:walk-16_15-kerb,city-zombie:walk-104_02-r100-kerb,\
                 city-zombie:walk-104_02-r100-slope,\
                 city-zombie-strong:policies/city-zombie/walk-104_02-r100-kerb.gmpl,\
                 city-zombie-strong:policies/city-zombie/walk-104_02-r100-slope.gmpl"
                    .into()
            })
            .split(',')
            .filter_map(|e| e.trim().split_once(':'))
            .map(|(k, w)| (k.to_string(), w.to_string()))
            .collect();
        let grounds = ["level", "kerb", "hills"];
        let mut jobs = Vec::new();
        for (k, w) in &walks {
            for ground in grounds {
                for gap in [0.9f32, 1.5, 2.5] {
                    for side in [0.0f32, 0.8, -0.8, 3.1] {
                        jobs.push((k.as_str(), w.as_str(), ground, gap, side));
                    }
                }
            }
        }
        let res = crate::tests::smart::pool(&jobs, |&(k, w, ground, gap, side)| {
            bite_fall(ground, k, w, gap, side)
        });
        let line = |name: &str, rows: &[&(bool, bool, Option<f32>, Option<gmat::brain::Lie>)]| {
            let fell: Vec<_> = rows.iter().filter(|r| r.1).collect();
            let up15 = fell
                .iter()
                .filter(|r| r.2.is_some_and(|t| t < 15.0))
                .count();
            let up20 = fell.iter().filter(|r| r.2.is_some()).count();
            let by = |l: gmat::brain::Lie| {
                let f: Vec<_> = fell.iter().filter(|r| r.3 == Some(l)).collect();
                format!(
                    "{} {} (up within 15 s {}, 20 s {})",
                    l.word(),
                    f.len(),
                    f.iter().filter(|r| r.2.is_some_and(|t| t < 15.0)).count(),
                    f.iter().filter(|r| r.2.is_some()).count()
                )
            };
            eprintln!(
                "BITEFALL {name}: {} bit of {}, fell {}, up within 15 s {up15}, within 20 s {up20}; {}, {}, {}, no get-up begun {}",
                rows.iter().filter(|r| r.0).count(),
                rows.len(),
                fell.len(),
                by(gmat::brain::Lie::Back),
                by(gmat::brain::Lie::Front),
                by(gmat::brain::Lie::Side),
                fell.iter().filter(|r| r.3.is_none()).count(),
            );
        };
        for (k, w) in &walks {
            for ground in grounds {
                let rows: Vec<_> = jobs
                    .iter()
                    .zip(&res)
                    .filter(|(j, _)| j.0 == k.as_str() && j.1 == w.as_str() && j.2 == ground)
                    .map(|(_, r)| r)
                    .collect();
                line(&format!("{k}:{w} {ground}"), &rows);
            }
            let rows: Vec<_> = jobs
                .iter()
                .zip(&res)
                .filter(|(j, _)| j.0 == k.as_str() && j.1 == w.as_str())
                .map(|(_, r)| r)
                .collect();
            line(&format!("{k}:{w} all"), &rows);
        }
    }

    /// D-88: the bite's lean against none, from twelve places round a player standing still.
    #[test]
    #[ignore = "a measure: cargo test bite_lean_measured -- --ignored --nocapture"]
    fn bite_lean_measured() {
        for lean in [false, true] {
            let mut rows = Vec::new();
            for gap in [0.9f32, 1.5, 2.5] {
                for side in [0.0f32, 0.8, -0.8, 3.1] {
                    rows.push(first_bite(gap, side, lean));
                }
            }
            let bit: Vec<_> = rows.iter().flatten().collect();
            let mean = |f: &dyn Fn(&(f32, String, f32, f32, u32)) -> f32| {
                bit.iter().map(|r| f(r)).sum::<f32>() / bit.len().max(1) as f32
            };
            let mut parts: Vec<&str> = bit.iter().map(|r| r.1.as_str()).collect();
            parts.sort();
            eprintln!(
                "BITELEAN {}: bitten {} of {}; first bite at {:.2} s on average; the head {:.2} m from the spot at the bite on average (each {:?}); closest over the hold {:.2} m; falls up to 1.5 s after it {}; parts {:?}",
                if lean {
                    "D-88's bite"
                } else {
                    "D-84's bite (pulled all the way in, no lean)"
                },
                bit.len(),
                rows.len(),
                mean(&|r| r.0),
                mean(&|r| r.2),
                bit.iter()
                    .map(|r| (r.2 * 100.0).round() / 100.0)
                    .collect::<Vec<_>>(),
                mean(&|r| r.3),
                bit.iter().map(|r| r.4).sum::<u32>(),
                parts
            );
        }
    }

    /// Bite5's probe of the jeep film's stagger: the jeep's driver and a zombie set down 0.9 m
    /// off their side facing them, as `PLAY_BITE_DEMO=..,jeep` does; every quarter second its
    /// hips, its gait asked and driving, its wish, whom it is after and where, its lean.
    #[test]
    #[ignore = "a probe: cargo test -p play --release jeep_stagger_probe -- --ignored --nocapture"]
    fn jeep_stagger_probe() {
        let mut g = bitten_scene(200.0);
        let slot = g.vehs.iter().position(|v| v.model == "jeep2").expect("one");
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        g.despawn_vehicle(slot);
        let slot = g
            .spawn_vehicle(
                model,
                file,
                group,
                Vec3::new(1000.0, 0.0, 0.0),
                0.0,
                false,
                None,
            )
            .unwrap();
        for _ in 0..30 {
            g.step();
        }
        g.enter_running(0, slot).expect("in");
        for _ in 0..60 {
            g.step();
        }
        let chest = g.players[0].stride.pose.as_ref().expect("a pose")[h::CHEST].0;
        let (p, r) = g.car_pose(g.aboard(0).unwrap()).unwrap();
        let side = (chest - p).dot(r * Vec3::X).signum();
        let zat = chest.with_y(0.0) + r * Vec3::X * side * 0.9;
        let to = (chest - zat).with_y(0.0).normalize_or(Vec3::Z);
        g.spawn_zombie_as(
            0,
            0,
            crate::Variant::default(),
            false,
            zat,
            to.x.atan2(to.z),
        )
        .expect("a zombie");
        let z = g.zombies.len() - 1;
        for t in 0..600 {
            g.step();
            if t % 15 != 0 {
                continue;
            }
            let zz = &g.zombies[z];
            let st = State::read(&g.world, &zz.body);
            let b = zz.brain.as_ref().expect("a brain");
            let key = zz.body.parts[h::PELVIS];
            println!(
                "JEEPPROBE {:.2} s: hips {:.2} m from the driver's chest across the ground, gait asked {:?} driving {:.0}, wish ({:.2}, {:.2}) against the way to them ({:.2}, {:.2}), after {:?}, chest up {:.2}, lean {:?}, falls {}, bitten {}",
                t as f32 * DT,
                (st.pos[h::PELVIS] - chest).with_y(0.0).length(),
                b.want,
                b.code(),
                b.wish.x,
                b.wish.z,
                (chest - st.pos[h::PELVIS])
                    .with_y(0.0)
                    .normalize_or_zero()
                    .x,
                (chest - st.pos[h::PELVIS])
                    .with_y(0.0)
                    .normalize_or_zero()
                    .z,
                zz.eyes
                    .on
                    .map(|o| (o.k, (o.at - st.pos[h::PELVIS]).with_y(0.0).length())),
                st.upright(),
                g.gore
                    .leans
                    .get(&key)
                    .map(|l| (l.0 * 100.0).round() / 100.0),
                b.falls,
                g.injured(0)
            );
        }
    }

    /// D-88 and D-86: a zombie beside the driver of an open jeep leans in and bites him there as
    /// on foot: the spray from the spot bitten, that part bloody.
    #[test]
    fn a_bite_in_an_open_jeep_bleeds_too() {
        let mut g = bitten_scene(200.0);
        let slot = g.vehs.iter().position(|v| v.model == "jeep2").expect("one");
        let (model, group) = (g.vehs[slot].model, g.vehs[slot].group);
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        g.despawn_vehicle(slot);
        let slot = g
            .spawn_vehicle(
                model,
                file,
                group,
                Vec3::new(1000.0, 0.0, 0.0),
                0.0,
                false,
                None,
            )
            .unwrap();
        for _ in 0..30 {
            g.step();
        }
        g.enter_running(0, slot).expect("in");
        for _ in 0..10 {
            g.step();
        }
        let chest = g.players[0].stride.pose.as_ref().expect("a pose")[h::CHEST].0;
        let (p, r) = g.car_pose(g.aboard(0).unwrap()).unwrap();
        let side = (chest - p).dot(r * Vec3::X).signum();
        g.spawn_zombie(chest.with_y(0.0) + r * Vec3::X * side * 0.9, 0.0)
            .expect("a zombie");
        let (mut chomp, mut leaned) = (None, false);
        for _ in 0..600 {
            g.events.clear();
            g.step();
            leaned |= !g.gore.leans.is_empty();
            if let Some(e) = g.events.iter().find(|e| e["k"] == "chomp") {
                chomp = Some(e.clone());
                break;
            }
        }
        let e = chomp.expect("bitten in the jeep within 10 s");
        eprintln!("JEEP CHOMP {e}; leaned {leaned}");
        let id = g.players[0].id;
        assert_eq!(e["who"], id);
        assert!(g.gore.bled(id) != 0 && leaned, "bloody, and it leaned in");
        assert!(g.aboard(0).is_some(), "still in the jeep");
    }
}
