//! The sword cuts along the line it takes through the body (realism proposal 3; the owner,
//! 2026-11-18: "i wonder what it would take to actually follow the swords path through a zombie
//! and actually cut the model appropriately"; 2026-11-19: "i don't want to divide as halves, i
//! want to follow the line the sword takes through the body in any shape").
//!
//! - **The plane** is the blade's this tick: its line from the hand to the tip and the way the
//!   point that met went, through where it met (`Blade::through`). A thrust along its own line
//!   has no plane, and cuts square across the part.
//! - **The part** is cut through there (`h::PartSpec::trimmed`): the side that holds its joint
//!   (the trunk's: the side toward the head) stays on the zombie, its capsule shortened to what it
//!   keeps; each keeps its share of the part's mass and muscle by length. The plane leans no more
//!   than `h::TRIM_LEAN` from square across the part's axis and leaves either side
//!   `h::TRIM_MARGIN` of it, as a capsule can only be shortened.
//! - **What goes where** (`sort_sides`): each joint stays on the side of the plane its point is on,
//!   so whatever is still joined to the near side goes on as the zombie and every other set joined
//!   together falls as a piece of its own (`rebuild`): a forearm's hand end alone; the trunk's
//!   lower side with the pelvis and the legs, and an arm whose shoulder is below the cut with it.
//!   Cut through at the trunk, the top goes on: a legless crawl if it has an arm, else it dies.
//! - **One stroke, one plane**: a stroke that has cut a zombie cuts what it meets of it next on
//!   the plane it first cut on (`Strokes`, for `STROKE_KEEPS` ticks), so the line runs on through
//!   an arm and the chest together, each cut where that plane crosses it as the blade reaches it.
//! - **The page** cuts its own copy of the part's mesh: both sides' objects are sent again with
//!   the planes they keep (`cut`, in the mesh's own frame at size 1) and the bone's girth
//!   (`bone`), and it caps each cut face in flesh with a bone in its middle. That is a few dozen
//!   bytes on an object it is sent anyway; the meshes themselves are never sent again. The
//!   `cut` event says where the cap is on each side (`stump`, `end`), so D-88's spurts pump from
//!   the cap, and the weird report's record of the frames keeps it all.
//! - **The brain**: a limb cut through anywhere is lost for the crawl's rules (`lost`); the head
//!   cut through anywhere kills.

use super::*;

/// The blade's cut: where it met, and the plane's normal (its line across its way); none for a
/// thrust along its own line.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Blade {
    pub(crate) at: Vec3,
    pub(crate) normal: Option<Vec3>,
}

/// Below this sine between the blade's line and its way the blade is thrust along itself.
const THRUST_SINE: f32 = 0.15;

impl Blade {
    /// The plane through `at` that holds the blade's `line` (hand to tip) and its `way` (the
    /// sweep of the point that met).
    pub(crate) fn through(at: Vec3, line: Vec3, way: Vec3) -> Blade {
        let (l, w) = (line.normalize_or_zero(), way.normalize_or_zero());
        let n = l.cross(w);
        Blade {
            at,
            normal: (n.length() > THRUST_SINE).then(|| n.normalize()),
        }
    }
}

/// Whether `part` is cut through along the blade: the limbs, the head and the trunk (a foot, a
/// box, still comes off at its ankle).
pub(crate) fn cuts_through(part: usize) -> bool {
    matches!(
        part,
        h::PELVIS
            | h::ABDOMEN
            | h::CHEST
            | h::HEAD
            | h::UPPER_ARM_L
            | h::FOREARM_L
            | h::UPPER_ARM_R
            | h::FOREARM_R
            | h::THIGH_L
            | h::SHIN_L
            | h::THIGH_R
            | h::SHIN_R
    )
}

/// Where part `i`'s joint to its parent is in its own frame.
fn joint_local(spec: &h::Spec, i: usize) -> Vec3 {
    let p = &spec.parts[i];
    h::bind_rotation(i).inverse() * (p.joint - p.centre)
}

/// Where part `child`'s joint to its parent `of` is, in `of`'s frame.
fn child_joint(spec: &h::Spec, of: usize, child: usize) -> Vec3 {
    h::bind_rotation(of).inverse() * (spec.parts[child].joint - spec.parts[of].centre)
}

/// The trunk part's child toward the head.
fn up_of(part: usize) -> Option<usize> {
    match part {
        h::PELVIS => Some(h::ABDOMEN),
        h::ABDOMEN => Some(h::CHEST),
        h::CHEST => Some(h::HEAD),
        _ => None,
    }
}

/// How long a blade's stroke keeps the plane it first cut a zombie on (ticks): what it cuts of
/// that zombie after, in the same stroke, it cuts on the same plane, so the line runs on through
/// the body (`STRIKE_AGAIN`, a stroke's blade not striking a part twice).
const STROKE_KEEPS: u64 = STRIKE_AGAIN;

/// The planes strokes are cutting on: by whom, which zombie, the plane in the world (`n·x = d`),
/// and when it last cut.
#[derive(Default)]
pub(crate) struct Strokes {
    list: Vec<(Option<u32>, usize, Vec3, f32, u64)>,
}

/// A body rebuilt as `spec` in the pose it is in, moving as it moved, motors off, and each of
/// `pieces` (a spec of the whole skeleton with the parts it does not keep cut) made a ragdoll of
/// its own the same way (`cut_body`'s, the pieces given).
fn rebuild(
    world: &mut PhysicsWorld,
    old: &h::Body,
    spec: Arc<h::Spec>,
    pieces: Vec<h::Spec>,
) -> Result<(h::Body, Vec<h::Body>), Box<dyn std::error::Error>> {
    let pose = world.ragdoll(old.id)?.pose();
    let mut moving = Vec::with_capacity(old.parts.len());
    for &p in &old.parts {
        let b = world.body(p)?;
        moving.push((
            Vec3::from(b.linear_velocity()),
            Vec3::from(b.angular_velocity()),
        ));
    }
    world.remove_ragdoll(old.id)?;
    let make = |world: &mut PhysicsWorld,
                spec: Arc<h::Spec>|
     -> Result<h::Body, Box<dyn std::error::Error>> {
        let settings = h::settings_on_layer(&spec, 1.0, true, vehicle::FLESH);
        let body = h::spawn_posed(world, spec, &settings, &pose)?;
        for (&p, (v, w)) in body.parts.iter().zip(&moving) {
            if let Ok(mut b) = world.body_mut(p) {
                let _ = b.set_linear_velocity((*v).into());
                let _ = b.set_angular_velocity((*w).into());
            }
        }
        Ok(body)
    };
    let body = make(world, spec)?;
    let mut fallen = Vec::new();
    for piece in pieces {
        fallen.push(make(world, Arc::new(piece))?);
    }
    Ok((body, fallen))
}

/// A part's cut, `Spec::cut`'s (the pelvis too: a body cut through at the waist goes on without
/// it).
fn cut_part(q: &mut h::PartSpec) {
    if !q.cut {
        q.cut = true;
        q.mesh = None;
        q.mass_fraction *= h::CUT_SHARE;
        q.strength *= h::CUT_SHARE;
    }
}

/// The parts of a body cut through at `part` by a plane, sorted into the bodies they make: each
/// joint holds where it is, on the side of the plane its point is on, so the side of `part` that
/// keeps its joint (the trunk's, the side toward the head) and all still joined to it go on as
/// the body; every other set joined together falls as a piece. `joined[c]` says, for each part
/// `c` not cut with a parent not cut, whether its joint to its parent is on the near side of the
/// plane (only `part`'s own sides care). Node `PART_COUNT` is `part`'s far side. The body's nodes,
/// and each piece's, in part order.
fn sort_sides(spec: &h::Spec, part: usize, joined: &[bool]) -> (Vec<usize>, Vec<Vec<usize>>) {
    let n = h::PART_COUNT + 1;
    let mut root: Vec<usize> = (0..n).collect();
    fn find(r: &mut [usize], mut i: usize) -> usize {
        while r[i] != i {
            r[i] = r[r[i]];
            i = r[i];
        }
        i
    }
    let node = |i: usize, near: bool| if i == part && !near { h::PART_COUNT } else { i };
    for c in 0..h::PART_COUNT {
        let Some(p) = h::PARTS[c].parent.map(|q| q as usize) else {
            continue;
        };
        if spec.parts[c].cut || spec.parts[p].cut {
            continue;
        }
        let (a, b) = (
            find(&mut root, node(p, joined[c])),
            find(&mut root, node(c, joined[c])),
        );
        let (lo, hi) = (a.min(b), a.max(b));
        root[hi] = lo;
    }
    let live: Vec<usize> = (0..n)
        .filter(|&i| i == h::PART_COUNT || !spec.parts[i].cut)
        .collect();
    let keep = find(&mut root, part);
    let mut body = Vec::new();
    let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
    for &i in &live {
        let r = find(&mut root, i);
        if r == keep {
            body.push(i);
        } else if let Some(g) = groups.iter_mut().find(|g| g.0 == r) {
            g.1.push(i);
        } else {
            groups.push((r, vec![i]));
        }
    }
    (body, groups.into_iter().map(|g| g.1).collect())
}

/// A drawn part's `cut` planes for the page: in its mesh's own frame at size 1 (`size` the
/// body's, D-87), rounded to the millimetre and the thousandth.
fn planes_json(trim: &[[f32; 4]], size: f32) -> Value {
    let r = |x: f32| (x * 1000.0).round() / 1000.0;
    json!(
        trim.iter()
            .map(|t| [r(t[0]), r(t[1]), r(t[2]), r(t[3] / size)])
            .collect::<Vec<_>>()
    )
}

impl Game {
    /// Which zombie `b` is a part of, and which part.
    pub(crate) fn zombie_part(&self, b: BodyId) -> Option<(usize, usize)> {
        self.zombies
            .iter()
            .enumerate()
            .find_map(|(z, zb)| zb.body.parts.iter().position(|&p| p == b).map(|i| (z, i)))
    }

    /// The bodies a blade's stroke at zombie part `zp` made by cutting it (`pieces_before`: how
    /// many pieces there were): the part's near side and every part of the pieces made, held as
    /// struck with it, so one stroke cuts a part once as it goes on through it (its body is new
    /// after the cut, and the blade still in it the next tick).
    /// `was` is the zombie's parts' bodies before the cut and `struck` what the blade has struck
    /// lately: a part struck earlier in the stroke is a new body too after the rebuild, and stays
    /// struck.
    pub(crate) fn cut_made(
        &self,
        zp: Option<(usize, usize)>,
        pieces_before: usize,
        was: &[BodyId],
        struck: &[BodyId],
    ) -> Vec<BodyId> {
        let mut out: Vec<BodyId> = self
            .pieces
            .iter()
            .skip(pieces_before)
            .flat_map(|p| p.parts.iter().copied())
            .collect();
        if let Some((z, i)) = zp
            && let Some(zb) = self.zombies.get(z)
        {
            out.extend(zb.body.parts.get(i).copied());
            for (k, b) in was.iter().enumerate() {
                if struck.contains(b)
                    && let Some(&n) = zb.body.parts.get(k)
                {
                    out.push(n);
                }
            }
        }
        out
    }

    /// Zombie part `zp`'s zombie's parts' bodies now (none for none).
    pub(crate) fn zombie_bodies(&self, zp: Option<(usize, usize)>) -> Vec<BodyId> {
        zp.and_then(|(z, _)| self.zombies.get(z))
            .map(|zb| zb.body.parts.clone())
            .unwrap_or_default()
    }

    /// Whether the blade cuts part `part` of zombie `z` through along its plane.
    pub(crate) fn slices(&self, z: usize, part: usize) -> bool {
        let Some(zb) = self.zombies.get(z) else {
            return false;
        };
        !zb.gibbed
            && cuts_through(part)
            && zb
                .body
                .spec
                .parts
                .get(part)
                .is_some_and(|p| !p.cut && matches!(p.geometry, h::Geometry::Capsule { .. }))
    }

    /// Zombie `z`'s part `part` cut through on the blade's plane `cut` (struck along `along` by
    /// `by`): the module's note. False if the part could not be cut so (what is left of it too
    /// short), and nothing was done. A stroke that has cut this zombie in the last
    /// `STROKE_KEEPS` ticks cuts it on the plane it first cut it on.
    pub(crate) fn slice_zombie(
        &mut self,
        z: usize,
        part: usize,
        cut: Blade,
        along: Vec3,
        by: Option<u32>,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        let old = &self.zombies[z].body;
        let old_spec = old.spec.clone();
        let size = self.zombies[z].var.size;
        let (p, r) = pose(&self.world, old.parts[part]).ok_or("no pose")?;
        // the plane in the world: the stroke's, if it crosses this part where the part is (the
        // line running on through the body), or else this blade's through where it met
        let tick = self.tick;
        self.strokes
            .list
            .retain(|s| tick < s.4 + STROKE_KEEPS && s.1 < self.zombies.len());
        let local = |wn: Vec3, wd: f32| {
            let n = r.inverse() * wn;
            [n.x, n.y, n.z, wd - wn.dot(p)]
        };
        let crosses = |pl: [f32; 4]| {
            let (lo, hi) = old_spec.parts[part].span();
            pl[1].abs() >= h::TRIM_LEAN.cos() && {
                let y = pl[3] / pl[1];
                y > lo + h::TRIM_MARGIN && y < hi - h::TRIM_MARGIN
            }
        };
        let own = cut.normal.unwrap_or(r * Vec3::Y).normalize_or_zero();
        let stroke = self.strokes.list.iter().position(|s| s.0 == by && s.1 == z);
        let mut plane = match stroke {
            Some(k) if crosses(local(self.strokes.list[k].2, self.strokes.list[k].3)) => {
                self.strokes.list[k].4 = tick;
                local(self.strokes.list[k].2, self.strokes.list[k].3)
            }
            _ => {
                if stroke.is_none() {
                    self.strokes.list.push((by, z, own, own.dot(cut.at), tick));
                }
                local(own, own.dot(cut.at))
            }
        };
        // in the part's own frame, the side its joint is on kept (the trunk's: the side toward
        // the head)
        let n = Vec3::new(plane[0], plane[1], plane[2]);
        let j = match up_of(part) {
            Some(up) => child_joint(&old_spec, part, up),
            None => joint_local(&old_spec, part),
        };
        if n.dot(j) > plane[3] {
            plane = [-plane[0], -plane[1], -plane[2], -plane[3]];
        }
        let mut near = old_spec.parts[part].clone();
        let Some(used) = near.trimmed(plane) else {
            return Ok(false);
        };
        let far_plane = [-used[0], -used[1], -used[2], -used[3]];
        // each joint's side of the cut, where it is now (only the part's own joints care)
        let un = Vec3::new(used[0], used[1], used[2]);
        let mut joined = [true; h::PART_COUNT];
        for (c, j) in joined.iter_mut().enumerate() {
            let Some(q) = h::PARTS[c].parent.map(|q| q as usize) else {
                continue;
            };
            if c != part && q != part {
                continue;
            }
            let at = if c == part {
                joint_local(&old_spec, part)
            } else {
                child_joint(&old_spec, part, c)
            };
            *j = un.dot(at) <= used[3];
        }
        // (the side kept is the one with the part's own joint, the trunk's toward the head, by
        // definition: the plane as fitted may have passed just beyond it)
        match up_of(part) {
            Some(up) => joined[up] = true,
            None => joined[part] = true,
        }
        let (keep, groups) = sort_sides(&old_spec, part, &joined);
        let mut spec = (*old_spec).clone();
        for i in 0..h::PART_COUNT {
            if !keep.contains(&i) {
                cut_part(&mut spec.parts[i]);
            }
        }
        spec.parts[part] = near;
        let pieces: Vec<h::Spec> = groups
            .iter()
            .map(|g| {
                let mut rest = (*old_spec).clone();
                for i in 0..h::PART_COUNT {
                    let far_side = i == part && g.contains(&h::PART_COUNT);
                    if !g.contains(&i) && !far_side {
                        cut_part(&mut rest.parts[i]);
                    }
                }
                if g.contains(&h::PART_COUNT) {
                    rest.parts[part].cut = false;
                    rest.parts[part].trim_by(far_plane);
                }
                rest
            })
            .collect();
        let old_parts = old.parts.clone();
        let (body, fallen) = rebuild(
            &mut self.world,
            &self.zombies[z].body,
            Arc::new(spec),
            pieces,
        )?;
        self.gore.rebuilt(&old_parts, &body.parts);
        let far = groups
            .iter()
            .position(|g| g.contains(&h::PART_COUNT))
            .ok_or("no far side")?;
        let far_body = fallen[far].parts[part];
        let far_trim = fallen[far].spec.parts[part].trim.clone();
        // the drawn parts follow: what stays to the new body, what fell to its piece; the part
        // cut through drawn on both, each side cut by the planes it keeps
        let mut near_obj = None;
        for (i, &from) in old_parts.iter().enumerate() {
            let to = if keep.contains(&i) {
                Some(body.parts[i])
            } else {
                groups
                    .iter()
                    .position(|g| g.contains(&i))
                    .map(|k| fallen[k].parts[i])
            };
            if let (Some(to), Some(o)) = (
                to,
                self.objs
                    .iter()
                    .position(|o| o.alive && o.body == Some(from)),
            ) {
                self.objs[o].body = Some(to);
                if i == part {
                    near_obj = Some(o);
                }
            }
        }
        let bone = old_spec.parts[part].bone_radius() / size;
        let mut far_obj = None;
        if let Some(o) = near_obj {
            let mut parts: Vec<Vis> = self.objs[o]
                .parts
                .iter()
                .map(|v| Vis {
                    kind: v.kind,
                    dims: v.dims,
                    at: v.at,
                    rot: v.rot,
                    colour: v.colour.clone(),
                })
                .collect();
            for v in self.objs[o].parts.iter_mut() {
                v.colour["cut"] = planes_json(&body.spec.parts[part].trim, size);
                v.colour["bone"] = json!((bone * 1000.0).round() / 1000.0);
            }
            self.added.push(o);
            for v in parts.iter_mut() {
                v.colour["cut"] = planes_json(&far_trim, size);
                v.colour["bone"] = json!((bone * 1000.0).round() / 1000.0);
            }
            let f = self.add_obj(Some(far_body), None, parts);
            self.objs[f].mat = "flesh";
            far_obj = Some(f);
        }
        // the cut: the cap's middle on each side (where the plane crosses the part's axis), the
        // way out of it, for the page's spray and its spurts (D-88)
        let ny = used[1];
        let mid = Vec3::new(0.0, used[3] / ny, 0.0);
        let out = Vec3::new(used[0], used[1], used[2]);
        let world_at = p + r * mid;
        let world_n = r * out;
        let side = |o: Option<usize>, dir: Vec3| -> Value {
            o.map_or(
                Value::Null,
                |o| json!({"obj": o, "at": [mid.x, mid.y, mid.z], "dir": [dir.x, dir.y, dir.z]}),
            )
        };
        let mut e = json!({
            "part": h::PARTS[part].name,
            "dir": [along.x, along.y, along.z],
            "floor": self.floor_under(world_at),
            "through": [world_n.x, world_n.y, world_n.z],
            "bone": part != h::ABDOMEN,
            "stump": side(near_obj, out),
            "end": side(far_obj, -out),
        });
        if let Some(by) = by {
            e["by"] = json!(by);
        }
        self.event("cut", world_at, e);
        let brain = self.brain_after_cut(z, &body.spec, part == h::HEAD)?;
        self.zombies[z].body = body;
        self.zombies[z].brain = brain;
        self.zombies[z].settle = 0;
        self.zombies[z].last.clear();
        self.pieces.extend(fallen);
        Ok(true)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::guns::tests as gt;

    /// A game with one player holding the sword, a zombie set down `ahead` m in front of them
    /// facing `facing` (radians), looking at height `y` on it (as gore's `sword_at`).
    pub(crate) fn sword_at(ahead: f32, y: f32, facing: f32) -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
        g.give_wand(0, crate::Tool::Sword);
        let feet = gt::feet(&g);
        g.spawn_zombie(feet - Vec3::Z * ahead, facing)
            .expect("a zombie");
        g.players[0].input.yaw = 0.0;
        g.players[0].input.pitch = (y - (HEIGHT - 0.18)).atan2(ahead);
        for _ in 0..60 {
            g.step();
        }
        g
    }

    /// The sword lit and swung from `from` to `to` (yaw, pitch offsets from the look, radians)
    /// over `ticks`, then let go.
    pub(crate) fn stroke(g: &mut Game, from: [f32; 2], to: [f32; 2], ticks: u32) {
        let (yaw, pitch) = (g.players[0].input.yaw, g.players[0].input.pitch);
        g.players[0].input.grab = true;
        g.players[0].input.yaw = yaw + from[0];
        g.players[0].input.pitch = pitch + from[1];
        for _ in 0..10 {
            g.step();
        }
        for i in 0..=ticks {
            let t = i as f32 / ticks as f32;
            g.players[0].input.yaw = yaw + from[0] + (to[0] - from[0]) * t;
            g.players[0].input.pitch = pitch + from[1] + (to[1] - from[1]) * t;
            g.step();
        }
        g.players[0].input.grab = false;
        g.players[0].input.yaw = yaw;
        g.players[0].input.pitch = pitch;
        for _ in 0..8 {
            g.step();
        }
    }

    /// The blade swung across a zombie's arms and down through its legs cuts the parts it meets
    /// through along its plane: each such part stays on the zombie shortened, its far side lies
    /// in a piece cut by the opposite plane, the two sides together weigh what the part did,
    /// both are drawn cut, and every `cut` event says the plane and both caps. Three seconds on,
    /// nothing of it has flown off.
    #[test]
    fn the_sword_cuts_through() {
        let mut through = 0;
        for (y, ahead, from, to) in [
            (1.15f32, 1.0f32, [-0.6f32, 0.25f32], [0.6, -0.25]),
            (0.45, 1.0, [-0.6, -0.2], [0.6, 0.2]),
        ] {
            let mut g = sword_at(ahead, y, 0.0);
            let z = g.zombies.len() - 1;
            let whole = g.zombies[z].body.spec.clone();
            g.events.clear();
            stroke(&mut g, from, to, 16);
            let spec = g.zombies[z].body.spec.clone();
            for (i, part) in spec.parts.iter().enumerate() {
                if part.cut || part.trim.is_empty() {
                    continue;
                }
                through += 1;
                let near = part.trim.last().expect("a plane");
                let far = g
                    .pieces
                    .iter()
                    .find(|f| {
                        !f.spec.parts[i].cut
                            && f.spec.parts[i]
                                .trim
                                .last()
                                .is_some_and(|t| (0..4).all(|k| (t[k] + near[k]).abs() < 1e-6))
                    })
                    .unwrap_or_else(|| panic!("no far side of the {}", h::PARTS[i].name));
                let m = part.mass_fraction + far.spec.parts[i].mass_fraction;
                assert!(
                    (m - whole.parts[i].mass_fraction).abs() < 1e-4,
                    "the {}'s sides weigh {m} of {}",
                    h::PARTS[i].name,
                    whole.parts[i].mass_fraction
                );
                for b in [g.zombies[z].body.parts[i], far.parts[i]] {
                    let o = g
                        .objs
                        .iter()
                        .find(|o| o.alive && o.body == Some(b))
                        .expect("drawn");
                    assert!(o.parts[0].colour["cut"].is_array(), "drawn cut");
                }
                eprintln!(
                    "THROUGH the {} at y {:.3} (its axis {:.3} to {:.3}), plane ({:.2}, {:.2}, {:.2}), kept {:.0}%",
                    h::PARTS[i].name,
                    near[3] / near[1],
                    whole.parts[i].full_span().0,
                    whole.parts[i].full_span().1,
                    near[0],
                    near[1],
                    near[2],
                    100.0 * part.mass_fraction / whole.parts[i].mass_fraction
                );
            }
            let cuts: Vec<Value> = g
                .events
                .iter()
                .filter(|e| e["k"] == "cut" && e["through"].is_array())
                .cloned()
                .collect();
            for e in &cuts {
                assert!(
                    e["stump"]["obj"].is_number() && e["end"]["obj"].is_number(),
                    "{e}"
                );
            }
            for _ in 0..180 {
                g.step();
            }
            // (the parts drawn: a cut part is a sensor that touches nothing; the pieces lie
            // still, and the zombie, crawling or not, has not come apart)
            let mut fastest = [0.0f32; 2];
            for (w, b) in g
                .pieces
                .iter()
                .map(|f| (0, f))
                .chain(std::iter::once((1, &g.zombies[z].body)))
            {
                for (i, &p) in b.parts.iter().enumerate() {
                    if b.spec.parts[i].cut {
                        continue;
                    }
                    let Ok(x) = g.world.body(p) else { continue };
                    let v = Vec3::from(x.linear_velocity()).length();
                    fastest[w] = fastest[w].max(v);
                }
            }
            eprintln!(
                "THROUGH at {y} m: {} cut events through; 3 s on the fastest piece at {:.2} m/s, the zombie's fastest part at {:.2} m/s",
                cuts.len(),
                fastest[0],
                fastest[1]
            );
            assert!(fastest[0] < 1.0, "a piece moves at {} m/s", fastest[0]);
            assert!(fastest[1] < 10.0, "the zombie's part at {} m/s", fastest[1]);
        }
        assert!(through >= 2, "only {through} parts cut through");
    }

    /// The blade's plane holds its line and its way; a thrust has none.
    #[test]
    fn the_blade_plane() {
        let b = Blade::through(Vec3::ZERO, Vec3::X, Vec3::Z);
        assert!((b.normal.expect("a plane") - Vec3::new(0.0, -1.0, 0.0)).length() < 1e-5);
        assert!(
            Blade::through(Vec3::ZERO, Vec3::X, Vec3::X * 2.0)
                .normal
                .is_none()
        );
    }

    /// A part cut through: its two sides share its mass, each keeps what its plane keeps, the
    /// plane leans no more than allowed and leaves either side its margin.
    #[test]
    fn a_part_cut_through() {
        let spec = h::Spec::capsule();
        let whole = spec.parts[h::FOREARM_L].clone();
        let (lo, hi) = whole.full_span();
        // square across, a third of the way along
        let y = lo + (hi - lo) / 3.0;
        let mut near = whole.clone();
        let used = near.trimmed([0.0, -1.0, 0.0, -y]).expect("cut");
        let mut far = whole.clone();
        far.trim_by([-used[0], -used[1], -used[2], -used[3]]);
        assert!((near.mass_fraction + far.mass_fraction - whole.mass_fraction).abs() < 1e-6);
        let (a, b) = (near.span(), far.span());
        assert!((a.0 - y).abs() < 1e-5 && (a.1 - hi).abs() < 1e-5, "{a:?}");
        assert!((b.0 - lo).abs() < 1e-5 && (b.1 - y).abs() < 1e-5, "{b:?}");
        // along the limb: leant back to the most allowed
        let mut slant = whole.clone();
        let used = slant.trimmed([1.0, 0.05, 0.0, 0.0]).expect("cut");
        let lean = used[1].abs().acos();
        assert!((lean - h::TRIM_LEAN).abs() < 1e-3, "leant {lean}");
        // past the end: kept inside the margin
        let mut end = whole.clone();
        let used = end.trimmed([0.0, 1.0, 0.0, hi + 0.5]).expect("cut");
        assert!((used[3] - (hi - h::TRIM_MARGIN)).abs() < 1e-5);
    }

    /// The blade swung through a zombie's trunk on a slant cuts it in two along its plane, at
    /// whichever trunk part it meets first: the zombie goes on as the top (the part cut through,
    /// its near side, and all above), its pelvis and legs lost; the lower side falls as one piece
    /// with the pelvis, the legs and the part's far side; the sides weigh what the part did.
    /// What the top does next (`TRUNK` lines) is measured, not judged: the legless crawl was
    /// trained on a whole trunk.
    #[test]
    fn the_sword_cuts_the_trunk_through() {
        let mut halves = 0;
        for (y, from, to) in [
            (1.05f32, [-0.5f32, 0.3f32], [0.5, -0.3]),
            (1.25, [0.5, 0.25], [-0.5, -0.25]),
            (0.95, [-0.5, -0.15], [0.5, 0.15]),
        ] {
            let mut g = sword_at(1.0, y, 0.0);
            let z = g.zombies.len() - 1;
            let whole = g.zombies[z].body.spec.clone();
            g.events.clear();
            stroke(&mut g, from, to, 16);
            let spec = g.zombies[z].body.spec.clone();
            let Some(t) = [h::PELVIS, h::ABDOMEN, h::CHEST]
                .into_iter()
                .find(|&i| !spec.parts[i].cut && !spec.parts[i].trim.is_empty())
            else {
                let state: Vec<String> = (0..h::PART_COUNT)
                    .filter(|&i| spec.parts[i].lost())
                    .map(|i| {
                        format!(
                            "{} {}",
                            h::PARTS[i].name,
                            if spec.parts[i].cut { "off" } else { "through" }
                        )
                    })
                    .collect();
                eprintln!(
                    "TRUNK at {y} m: no trunk part cut through on the zombie; lost {state:?}, {} pieces",
                    g.pieces.len()
                );
                continue;
            };
            halves += 1;
            for leg in [h::THIGH_L, h::THIGH_R, h::SHIN_L, h::SHIN_R] {
                assert!(spec.parts[leg].cut, "the {} is lost", h::PARTS[leg].name);
            }
            assert!(!spec.parts[h::HEAD].cut, "the head goes with the top");
            if t != h::PELVIS {
                assert!(spec.parts[h::PELVIS].cut, "the pelvis is lost");
            }
            let near = spec.parts[t].trim.last().expect("a plane");
            let far = g
                .pieces
                .iter()
                .find(|f| {
                    !f.spec.parts[t].cut
                        && f.spec.parts[t]
                            .trim
                            .last()
                            .is_some_and(|q| (0..4).all(|k| (q[k] + near[k]).abs() < 1e-6))
                })
                .expect("the lower side");
            // (the legs lie with the pelvis in a piece: this one, or the lower side of an
            // earlier cut of the same stroke lower down)
            assert!(
                g.pieces
                    .iter()
                    .any(|f| !f.spec.parts[h::THIGH_L].cut && !f.spec.parts[h::PELVIS].cut),
                "the legs lie with the pelvis"
            );
            if spec.parts[t].trim.len() == 1 {
                let m = spec.parts[t].mass_fraction + far.spec.parts[t].mass_fraction;
                assert!((m - whole.parts[t].mass_fraction).abs() < 1e-4, "{m}");
            }
            let cut_too: Vec<&str> = [h::PELVIS, h::ABDOMEN, h::CHEST]
                .into_iter()
                .filter(|&i| {
                    i != t
                        && g.pieces
                            .iter()
                            .any(|f| !f.spec.parts[i].cut && !f.spec.parts[i].trim.is_empty())
                })
                .map(|i| h::PARTS[i].name)
                .collect();
            if !cut_too.is_empty() {
                eprintln!("TRUNK at {y} m: the stroke cut {cut_too:?} through too");
            }
            let top: Vec<&str> = (0..h::PART_COUNT)
                .filter(|&i| !spec.parts[i].cut)
                .map(|i| h::PARTS[i].name)
                .collect();
            let feet = gt::feet(&g);
            let chest = |g: &Game| {
                g.zombies
                    .get(z)
                    .and_then(|zb| pose(&g.world, zb.body.parts[h::CHEST]))
                    .map(|p| p.0)
            };
            let c0 = chest(&g).expect("a chest");
            let brain = g.zombies[z].brain.is_some();
            let plane = format!(
                "the {} cut through, plane ({:.2}, {:.2}, {:.2}) at y {:.3}, the top keeps {top:?}",
                h::PARTS[t].name,
                near[0],
                near[1],
                near[2],
                near[3] / near[1]
            );
            if !brain {
                // (the dead lie 10 s as zombies, then go to the remains: nothing to follow)
                eprintln!("TRUNK at {y} m: {plane}; brain none (dead)");
                continue;
            }
            for _ in 0..600 {
                g.step();
            }
            let c1 = chest(&g).expect("a chest");
            let moved = (c1 - c0).with_y(0.0).length();
            let nearer = (c0 - feet).with_y(0.0).length() - (c1 - feet).with_y(0.0).length();
            eprintln!(
                "TRUNK at {y} m: {plane}; brain a crawl; 10 s on its chest moved {moved:.2} m, {nearer:.2} m nearer the player, {:.2} m up",
                c1.y - feet.y
            );
        }
        assert!(halves >= 2, "only {halves} strokes cut the trunk through");
    }
}
