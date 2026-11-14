//! The race track at work (D-129; the owner, 2026-11-07: "race track, outside around the highway
//! loop with gated entrances NSWE"). The city lays it out (`city/track.rs`); the game makes it at
//! the first step after everything else (`make_track`), so every body made before is made as it
//! was: the highway's parts as they stood where the gates cut it and the fence over its sound
//! wall are taken away, the cut parts, the track, its closing wall and the fence over that, the
//! ground out past it and the gates are made.
//!
//! - **The gates**: two steel leaves in each opening in the sound wall, each hung on a post by
//!   a hinge with a torque-limited motor, swinging out toward the track (`SWING`). Shut, a
//!   latch holds each leaf both ways (its hinge's stops close round it, `LATCH`); E looking at a
//!   leaf (D-115) lifts the latches and swings both open, E again swings them shut, and each
//!   latches as it comes shut. What a car does to a shut gate is the physics': the latch gives
//!   when what it holds against opening passes `LATCH_GIVES` (the leaf swings on its motor alone
//!   after that, and never latches again), and a leaf tears off its hinge past `HINGE_TEARS`, as
//!   the garage door does (D-110). Zombies go through an open gate like anyone.
//! - `PLAY_NO_TRACK=1` leaves all of it out (the highway as it stood, its fence, no track), for
//!   comparing a scene whose dice the track's bodies turn, as `PLAY_NO_DEALER` does (D-128).
//! - Lap timing hangs on `city::Track::crossed` (D-124, item 5, later).

use super::*;
use oxijolt::{ConstraintId, HingeConstraint, HingeConstraintSettings, MotorSettings, MotorState};
use std::collections::BTreeMap;

/// A leaf: how far it swings open (degrees) and the motor that swings it there or back (N·m,
/// rad/s); its mass is its gate's (`city::Gate::mass`).
const SWING: f32 = 90.0;
const SWING_TORQUE: f32 = 4000.0;
const SWING_SPEED: f32 = 0.8;
/// Latched, its hinge's stops close to this (radians: Jolt wants a hard pair of stops apart).
const LATCH: f32 = 0.002;
/// It latches coming shut within this of shut (radians).
const LATCHES: f32 = 0.01;
/// What the latch holds against opening (N·m at the hinge) and what tears the hinge off (N),
/// each averaged over `TEAR_TICKS` (a tenth of a second, as the garage door's, D-110): a 20 mm
/// steel drop bolt at the leaf's free end shears at about 75 kN (0.6 of 400 MPa over its 314
/// mm²), which is 370 kN·m about the hinge a leaf's length away; two such pins hang a leaf, 150
/// kN between them. Written from the steel, not tuned to an outcome; what a car does to the gate
/// at each speed is measured (`gate_rammed`).
pub(crate) const LATCH_GIVES: f32 = 370_000.0;
pub(crate) const HINGE_TEARS: f32 = 150_000.0;
const TEAR_TICKS: usize = 6;
/// The track's static bodies are made a square of ground this wide at a time (m; `compounds`).
const CELL: f32 = 48.0;
/// Each gate's collision group (its posts and leaves never meet each other); the vehicles' are
/// `1 + slot`, the garage's `0x7fff_0110`.
const GROUP: u32 = 0x7fff_0120;

/// A gate as hung: its city mark's place, its posts and its two leaves, and whether it was last
/// told open.
pub(crate) struct GateLeaves {
    pub name: &'static str,
    pub mid: Vec3,
    #[cfg_attr(not(test), allow(dead_code))]
    pub out: Vec3,
    /// Its leaves' size (long, high, thick).
    pub leaf: [f32; 3],
    pub leaves: [Leaf; 2],
    pub open: bool,
}

/// A leaf: its body and the object drawing it, its hinge (gone once torn off), its latch down,
/// its latch given (bent: it never latches again), what its latch and its hinge carried the last
/// few ticks.
pub(crate) struct Leaf {
    pub body: BodyId,
    pub obj: usize,
    pub hinge: Option<ConstraintId<HingeConstraint>>,
    pub latched: bool,
    pub given: bool,
    pub carried: VecDeque<(f32, f32)>,
    /// The most its latch and its hinge carried, averaged so (N·m, N): for the log and the
    /// tests' measures.
    pub peak: (f32, f32),
}

impl Game {
    /// The race track (`city::City::track_parts`, the town's last), made at the first step after
    /// everything else, the dealership's included (see the module's note).
    pub(crate) fn make_track(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if std::env::var_os("PLAY_NO_TRACK").is_some() {
            return Ok(());
        }
        let Some(track) = self.city.track.clone() else {
            return Ok(());
        };
        // the highway as it stood where the gates go through it, and the fence over its wall
        let gone = self.uncut_bodies.len();
        for b in std::mem::take(&mut self.uncut_bodies) {
            self.world.remove_body(b)?;
        }
        let statics = |world: &mut PhysicsWorld,
                       p: &city::Part|
         -> Result<bool, Box<dyn std::error::Error>> {
            Ok(match breakables::static_shape(p)? {
                Some((shape, c, q)) => {
                    world.create_body(
                        &shape,
                        &BodySettings::new_static()
                            .position(v3(c))
                            .rotation(q.into())
                            .friction(0.8),
                    )?;
                    true
                }
                None => false,
            })
        };
        // the highway's cut parts
        let mut cut = 0;
        for u in self.city.uncut.clone() {
            for p in &self.city.parts[u.at..u.at + u.now] {
                cut += statics(&mut self.world, p)? as usize;
            }
        }
        // the track's parts: what stands (the closing wall, its blocks, the masts) as compounds
        // of up to 64 shapes; its surfaces each a mesh, gripping as the ground it is
        // (but the pit stop's charging posts, its last: made after everything, D-167,
        // `make_pit_charger`)
        let len = self.city.parts.len();
        let mut shapes = Vec::new();
        let mut meshes = 0;
        for p in &self.city.parts[len - self.city.track_parts..len - self.city.pit_charger_parts] {
            match p {
                city::Part::Surface { v, t, s, .. } => {
                    // (the track as the town's ground, the kerbs as its kerbs, the grass and the
                    // gravel as the off-road ground's; the ground past the wall and the shelves'
                    // faces are only drawn)
                    let grip = match s.as_str() {
                        "track" => 0.9,
                        "kerbred" | "kerbwhite" => 0.8,
                        "grass" | "gravel" => city::grip(s).unwrap_or(0.9),
                        _ => continue,
                    };
                    // (a mesh for each square of ground its triangles' middles fall in, as the
                    // standing parts' compounds below)
                    let mut cells: BTreeMap<(i32, i32), Vec<[u32; 3]>> = BTreeMap::new();
                    for tri in t {
                        let m = tri
                            .iter()
                            .fold(Vec3::ZERO, |a, &i| a + Vec3::from(v[i as usize]))
                            / 3.0;
                        cells.entry(cell_of(m)).or_default().push(*tri);
                    }
                    for tris in cells.into_values() {
                        let mut map = vec![u32::MAX; v.len()];
                        let mut used: Vec<Vec3> = Vec::new();
                        let tris: Vec<[u32; 3]> = tris
                            .iter()
                            .map(|tri| {
                                tri.map(|i| {
                                    if map[i as usize] == u32::MAX {
                                        map[i as usize] = used.len() as u32;
                                        used.push(Vec3::from(v[i as usize]));
                                    }
                                    map[i as usize]
                                })
                            })
                            .collect();
                        let o = used.iter().fold(Vec3::ZERO, |a, p| a + *p) / used.len() as f32;
                        let pts: Vec<oxijolt::Vec3> =
                            used.iter().map(|p| (*p - o).into()).collect();
                        let (shape, dropped) = Shape::new_mesh(&pts, &tris)?;
                        if !dropped.is_empty() {
                            eprintln!(
                                "play: the track's {s} lost {} of {} triangles",
                                dropped.count(),
                                tris.len()
                            );
                        }
                        self.world.create_body(
                            &shape,
                            &BodySettings::new_static().position(v3(o)).friction(grip),
                        )?;
                        meshes += 1;
                    }
                }
                _ => {
                    if let Some(s) = breakables::static_shape(p)? {
                        shapes.push(s);
                    }
                }
            }
        }
        let standing = shapes.len();
        self.compounds(shapes)?;
        // solid under its banked corners: convex hulls, 64 to a compound
        let mut hulls = Vec::new();
        for pts in &self.city.track_solids {
            let o = pts.iter().fold(Vec3::ZERO, |a, p| a + Vec3::from(*p)) / pts.len() as f32;
            let local: Vec<oxijolt::Vec3> =
                pts.iter().map(|p| (Vec3::from(*p) - o).into()).collect();
            hulls.push((
                Shape::new_convex_hull_with_convex_radius(&local, 0.02)?,
                o,
                Quat::IDENTITY,
            ));
        }
        let solids = hulls.len();
        self.compounds(hulls)?;
        // the fence over the closing wall: it collides, and is never drawn
        let mut fence = Vec::new();
        for (c, h, q) in &self.city.fences {
            fence.push((
                Shape::new_box(Vec3::from(*h).into())?,
                Vec3::from(*c),
                Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize(),
            ));
        }
        let fences = fence.len();
        self.compounds(fence)?;
        // the ground out past the band's, under the track and past its closing wall: four boxes
        // round it (the band's and the town's as they were, `make_outskirts`)
        let (a, b) = (
            self.city.half + city::GROUND_PAST,
            self.city.half + city::TRACK_GROUND,
        );
        let (m, w) = ((a + b) / 2.0, (b - a) / 2.0);
        for (c, h) in [
            (Vec3::new(m, -1.0, 0.0), Vec3::new(w, 1.0, b)),
            (Vec3::new(-m, -1.0, 0.0), Vec3::new(w, 1.0, b)),
            (Vec3::new(0.0, -1.0, m), Vec3::new(a, 1.0, w)),
            (Vec3::new(0.0, -1.0, -m), Vec3::new(a, 1.0, w)),
        ] {
            self.world.create_body(
                &Shape::new_box(h.into())?,
                &BodySettings::new_static().position(v3(c)).friction(0.9),
            )?;
        }
        // the gates, and the factory's doors, hung as they are (D-140)
        let doors = self
            .city
            .outskirts
            .as_ref()
            .map_or(Vec::new(), |o| o.gates.clone());
        for (i, g) in track.gates.iter().chain(doors.iter()).enumerate() {
            self.hang_gate(i, g)?;
        }
        println!(
            "play: the race track: {gone} bodies of the highway as it stood and its fence taken away, {cut} cut parts, {meshes} surfaces, {standing} standing parts, {solids} hulls under its corners, {fences} fence boxes, {} gates",
            self.gates.len()
        );
        Ok(())
    }

    /// Static compounds of `shapes` (each with its middle and turn in the world): one for each
    /// square of ground their middles fall in (`CELL`), 64 shapes to one at most, so each one's
    /// bounds stay about its own stretch of the ring (compounds of 64 in the list's order spanned
    /// a side and its corners, the masts' the whole of a side, and every body awake in the town
    /// within such bounds was met by them each step: they cost the step 0.56 ms).
    pub(crate) fn compounds(
        &mut self,
        shapes: Vec<(Shape, Vec3, Quat)>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut cells: BTreeMap<(i32, i32), Vec<(Shape, Vec3, Quat)>> = BTreeMap::new();
        for s in shapes {
            cells.entry(cell_of(s.1)).or_default().push(s);
        }
        for chunk in cells.values().flat_map(|c| c.chunks(64)) {
            let centre = chunk.iter().fold(Vec3::ZERO, |a, s| a + s.1) / chunk.len() as f32;
            let children: Vec<oxijolt::CompoundChild> = chunk
                .iter()
                .map(|(shape, o, q)| oxijolt::CompoundChild {
                    shape,
                    position: (*o - centre).into(),
                    rotation: (*q).into(),
                    user_data: 0,
                })
                .collect();
            self.world.create_body(
                &Shape::new_compound(&children)?,
                &BodySettings::new_static()
                    .position(v3(centre))
                    .friction(0.8),
            )?;
        }
        Ok(())
    }

    /// Gate `i` (`g`): its two posts either side of the opening, and a leaf on each, hinged at
    /// the post's outer face, shut and latched, its motor holding it so.
    pub(crate) fn hang_gate(
        &mut self,
        i: usize,
        g: &city::Gate,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let table = oxijolt::GroupFilterTableBuilder::new(1)?.build();
        let group = oxijolt::CollisionGroup::new(&table, GROUP + i as u32, 0)?;
        let (n, t) = (g.out, g.along);
        let half = g.wide / 2.0;
        let post = g.post;
        // the posts, in the wall's line: one body, drawn as a thing
        let turn = Quat::from_mat3(&glam::Mat3::from_cols(t, Vec3::Y, t.cross(Vec3::Y)));
        let post_at = |side: f32| g.mid + t * (side * (half + post[0])) + Vec3::Y * post[1];
        let post_shape = Shape::new_box(Vec3::from(post).into())?;
        let children: Vec<oxijolt::CompoundChild> = [-1.0, 1.0]
            .iter()
            .map(|&side| oxijolt::CompoundChild {
                shape: &post_shape,
                position: (post_at(side) - g.mid).into(),
                rotation: turn.into(),
                user_data: 0,
            })
            .collect();
        let posts = self.world.create_body(
            &Shape::new_compound(&children)?,
            &BodySettings::new_static()
                .position(v3(g.mid))
                .friction(0.8)
                .collision_group(group.clone()),
        )?;
        let vis = [-1.0, 1.0]
            .iter()
            .map(|&side| Vis {
                kind: "box",
                dims: post,
                at: post_at(side) - g.mid,
                rot: turn,
                colour: json!({"s": "hazard"}),
            })
            .collect();
        let id = self.add_obj(Some(posts), None, vis);
        self.objs[id].mat = "metal";
        // the leaves: each from its hinge at its post's outer face toward the middle, a little
        // out of the wall's line so it swings clear of it
        let [long, high, thick] = g.leaf;
        let face = post[2] + 0.02 + thick / 2.0;
        let mut leaves = Vec::new();
        for side in [-1.0f32, 1.0] {
            // along the leaf from its hinge to its free end
            let along = t * -side;
            let hinge_at = g.mid + t * (side * half) + n * face;
            let mid = hinge_at + along * (long / 2.0 + 0.03) + Vec3::Y * (0.08 + high / 2.0);
            let rot = Quat::from_mat3(&glam::Mat3::from_cols(along, Vec3::Y, along.cross(Vec3::Y)));
            let body = self.world.create_body(
                &Shape::new_box(Vec3::new(long / 2.0, high / 2.0, thick / 2.0).into())?,
                &BodySettings::new_dynamic()
                    .position(v3(mid))
                    .rotation(rot.into())
                    .mass(g.mass)
                    .friction(0.5)
                    .collision_group(group.clone()),
            )?;
            let obj = self.add_obj(Some(body), None, leaf_vis(long, high, thick));
            self.objs[obj].mat = "metal";
            // opening: the free end out toward the track (a turn about `axis` takes `along` to `n`)
            let axis = along.cross(n);
            let hinge = self.world.create_constraint(
                posts,
                body,
                &HingeConstraintSettings::new(
                    v3(hinge_at + Vec3::Y * (0.08 + high / 2.0)),
                    axis.into(),
                    along.into(),
                )
                .limits(0.0, LATCH),
            )?;
            if let Ok(mut h) = self.world.constraint_mut(hinge) {
                let _ = h.set_motor_settings(
                    MotorSettings::default().torque_limits(-SWING_TORQUE, SWING_TORQUE),
                );
                let _ = h.set_target_angular_velocity(-SWING_SPEED);
                h.set_motor_state(MotorState::Velocity);
            }
            leaves.push(Leaf {
                body,
                obj,
                hinge: Some(hinge),
                latched: true,
                given: false,
                carried: VecDeque::new(),
                peak: (0.0, 0.0),
            });
        }
        let [a, b] = <[Leaf; 2]>::try_from(leaves).map_err(|_| "two leaves")?;
        self.gates.push(GateLeaves {
            name: g.name,
            mid: g.mid,
            out: n,
            leaf: g.leaf,
            leaves: [a, b],
            open: false,
        });
        Ok(())
    }

    /// E looking at gate `i`'s leaf (`usable`, D-115): both its leaves swing open, the latches
    /// lifted, or shut again, latching as they come shut.
    pub(crate) fn gate_use(&mut self, k: usize, i: usize) {
        let Some(g) = self.gates.get(i) else {
            return;
        };
        if g.leaves.iter().all(|l| l.hinge.is_none()) {
            return;
        }
        let open = !g.open;
        self.set_gate(i, open);
        println!(
            "play: player {} {} the {} gate",
            self.players[k].id,
            if open { "opened" } else { "shut" },
            self.gates[i].name
        );
    }

    /// Gate `i`'s leaves swung open (their latches lifted) or shut.
    pub(crate) fn set_gate(&mut self, i: usize, open: bool) {
        let Some(g) = self.gates.get_mut(i) else {
            return;
        };
        g.open = open;
        let mut bodies = Vec::new();
        for l in g.leaves.iter_mut() {
            let Some(h) = l.hinge else {
                continue;
            };
            if let Ok(mut c) = self.world.constraint_mut(h) {
                if open {
                    l.latched = false;
                    let _ = c.set_limits(0.0, SWING.to_radians());
                }
                let _ =
                    c.set_target_angular_velocity(if open { SWING_SPEED } else { -SWING_SPEED });
            }
            bodies.push(l.body);
        }
        for b in bodies {
            if let Ok(mut b) = self.world.body_mut(b) {
                b.activate();
            }
        }
        let at = self.gates[i].mid + Vec3::Y;
        let name = self.gates[i].name;
        self.event("gate", at, json!({"open": open, "name": name}));
    }

    /// How far gate `i`'s leaf `l` stands open (degrees), none torn off.
    #[cfg(test)]
    pub(crate) fn gate_angle(&self, i: usize, l: usize) -> Option<f32> {
        let h = self.gates.get(i)?.leaves[l].hinge?;
        self.world
            .constraint(h)
            .ok()
            .map(|c| c.current_angle().to_degrees())
    }

    /// Each tick, each leaf: coming shut it latches; latched, its latch gives past `LATCH_GIVES`
    /// held against opening; its hinge tears off past `HINGE_TEARS`, each averaged over
    /// `TEAR_TICKS`.
    pub(crate) fn tend_gates(&mut self) {
        let mut said = Vec::new();
        for (i, g) in self.gates.iter_mut().enumerate() {
            for l in g.leaves.iter_mut() {
                let Some(h) = l.hinge else {
                    continue;
                };
                let Ok(c) = self.world.constraint(h) else {
                    continue;
                };
                let angle = c.current_angle();
                let force = Vec3::from(c.total_lambda_position()).length() / DT;
                // (latched, against the latch when it stands past the middle of its stops)
                let held = if l.latched && angle > LATCH / 2.0 {
                    c.total_lambda_rotation_limits().abs() / DT
                } else {
                    0.0
                };
                l.carried.push_back((held, force));
                if l.carried.len() > TEAR_TICKS {
                    l.carried.pop_front();
                }
                let full = l.carried.len() == TEAR_TICKS;
                let mean = |f: fn(&(f32, f32)) -> f32| {
                    l.carried.iter().map(f).sum::<f32>() / l.carried.len() as f32
                };
                let (latch, hinge) = (mean(|c| c.0), mean(|c| c.1));
                if full {
                    l.peak = (l.peak.0.max(latch), l.peak.1.max(hinge));
                }
                if full && hinge > HINGE_TEARS {
                    l.hinge = None;
                    let _ = self.world.remove_constraint(h);
                    said.push((i, "torn", hinge));
                    continue;
                }
                if full && l.latched && latch > LATCH_GIVES {
                    l.latched = false;
                    l.given = true;
                    if let Ok(mut c) = self.world.constraint_mut(h) {
                        let _ = c.set_limits(0.0, SWING.to_radians());
                    }
                    said.push((i, "given", latch));
                    continue;
                }
                if !g.open && !l.latched && !l.given && angle < LATCHES {
                    l.latched = true;
                    if let Ok(mut c) = self.world.constraint_mut(h) {
                        let _ = c.set_limits(0.0, LATCH);
                    }
                }
            }
        }
        for (i, what, n) in said {
            let at = self.gates[i].mid + Vec3::Y;
            if what == "torn" {
                println!(
                    "play: a leaf of the {} gate torn off its hinge ({:.0} kN)",
                    self.gates[i].name,
                    n / 1000.0
                );
            } else {
                println!(
                    "play: the {} gate's latch gave ({:.0} kN·m)",
                    self.gates[i].name,
                    n / 1000.0
                );
            }
            self.event("crash", at, json!({"v": 10.0}));
        }
    }

    /// For the page's glow (D-103's addition): leaf `l` of gate `i`, its latch end a metre up, in
    /// its own frame.
    pub(crate) fn gate_glow(&self, i: usize, l: usize) -> Value {
        let Some(leaf) = self.gates.get(i).map(|g| &g.leaves[l]) else {
            return Value::Null;
        };
        let [long, high, _] = self.gates[i].leaf;
        json!({"k": "part", "obj": leaf.obj, "at": [long / 2.0 - 0.15, 1.0 - (0.08 + high / 2.0), 0.0]})
    }
}

/// The square of ground (`CELL` m) a point's middle falls in.
fn cell_of(p: Vec3) -> (i32, i32) {
    ((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32)
}

/// A leaf as drawn, in its own frame (x along it from its hinge to its free end, y up): a top,
/// middle and bottom rail and a stile each end in hazard yellow, steel bars between.
fn leaf_vis(long: f32, high: f32, thick: f32) -> Vec<Vis> {
    let bar = |at: Vec3, dims: [f32; 3], s: &str| Vis {
        kind: "box",
        dims,
        at,
        rot: Quat::IDENTITY,
        colour: json!({ "s": s }),
    };
    let (hl, hh, ht) = (long / 2.0, high / 2.0, thick / 2.0);
    let mut v = vec![
        bar(Vec3::new(0.0, hh - 0.05, 0.0), [hl, 0.05, ht], "hazard"),
        bar(
            Vec3::new(0.0, 0.0, 0.0),
            [hl - 0.1, 0.04, ht * 0.8],
            "hazard",
        ),
        bar(Vec3::new(0.0, -hh + 0.05, 0.0), [hl, 0.05, ht], "hazard"),
        bar(Vec3::new(-hl + 0.05, 0.0, 0.0), [0.05, hh, ht], "hazard"),
        bar(Vec3::new(hl - 0.05, 0.0, 0.0), [0.05, hh, ht], "hazard"),
    ];
    let bars = ((long - 0.2) / 0.4).floor() as usize;
    for k in 1..bars {
        let x = -hl + 0.1 + (long - 0.2) * k as f32 / bars as f32;
        v.push(bar(
            Vec3::new(x, 0.0, 0.0),
            [0.015, hh - 0.1, 0.015],
            "steel",
        ));
    }
    v
}
