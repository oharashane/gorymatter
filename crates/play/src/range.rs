//! The shooting range in the game (D-66, D-70; `city/range.rs` lays it out): its steel, bodies
//! on hinges and carriages, the guns on its rack (they come back as the spell circle's pistol
//! does, D-29), and each lane's count of its shooting, shown on its board.
//!
//! A gong hangs from its crossbar on a hinge along its top edge and swings when struck. A
//! popper stands on a hinge along its foot, held up by the hinge's motor with no more torque
//! than its own weight brings to bear tipped `HOLD_TIP` rad: tipped further, its weight wins and
//! it falls back onto its stop. Lying there `LIES` ticks, the motor raises it again with `RAISE`
//! times the most its weight brings to bear, and once it is up holds it as before. A mover rides
//! a carriage on a slider across its lane, its motor driving it at its speed and turning it back
//! at each end. The one that pops up is a popper whose motor lays it down and raises it by turns
//! (`POP_UP`, `POP_DOWN` ticks), strong enough to hold it against a round. Nothing is set or
//! moved but by those forces and torques. The movers and the one that pops up run only while
//! someone is within `AWAKE` m of the range; else they are left asleep, so the rest of the world
//! is stepped as it was before them (the town's tests measure it).
//!
//! The count (the owner, 2026-11-03: "i think there needs to be a better hit and accuracy
//! measuring system"): a lane counts the shots fired by whoever stands on it, since they
//! stepped onto it or cleared it (E at its board): a shot hits if any of its rounds struck one
//! of the lane's targets; each hole in its paper scores its ring; a round on its steel is a
//! hit. Its board shows the shots, the hits and their share, the score, the holes by ring, the
//! last hit and how far it was, and the group: the widest spread of the last five hits on the
//! target struck last.

use super::*;
use oxijolt::{
    HingeConstraint, HingeConstraintSettings, MotorSettings, MotorState, SliderConstraint,
    SliderConstraintSettings, SpringSettings,
};

/// A popper's motor holds it against its weight tipped this far (rad), and no further.
const HOLD_TIP: f32 = 0.12;
/// How long a fallen popper lies before it is raised (ticks), and what the motor raises it
/// with against the most its weight brings to bear.
const LIES: u64 = 300;
const RAISE: f32 = 1.6;
/// Tipped past this a popper is down; under this it is up again (rad).
const DOWN: f32 = 1.2;
const UP: f32 = 0.05;
/// What a gong's hinge drags with, N·m (so it comes to rest), and how far it may swing.
const GONG_FRICTION: f32 = 0.6;
const GONG_SWING: f32 = 1.5;
/// The target that pops up: up so long, down so long (ticks), laid down this far (rad), and its
/// motor's torque against the most its weight brings to bear.
const POP_UP: u64 = 180;
const POP_DOWN: u64 = 120;
const POP_LAID: f32 = 1.45;
const POP_HOLD: f32 = 3.0;
/// A mover's carriage: its half sizes and mass, and the most its motor pushes with (N).
const CARRIAGE_HALF: [f32; 3] = [0.12, 0.08, 0.22];
const CARRIAGE_MASS: f32 = 15.0;
const MOVER_FORCE: f32 = 600.0;
/// The range's middle, and how near someone must be for its moving targets to run, m.
const MIDDLE: Vec3 = Vec3::new(195.0, 0.0, 80.0);
const AWAKE: f32 = 180.0;
/// The hits a lane's group is measured over.
const GROUP: usize = 5;

/// How a plate is held in the game.
pub(crate) enum Joint {
    Hinge(ConstraintId<HingeConstraint>),
    Slider(ConstraintId<SliderConstraint>),
}

/// A steel target in the game: its object and body, how it is held and on what, its face's
/// area (m², the page's ring), what its weight brings to bear on its hinge at most (N·m), a
/// popper's state (when it went down, whether it is being raised), its lane.
pub(crate) struct PlateState {
    pub(crate) obj: usize,
    pub(crate) body: BodyId,
    pub(crate) joint: Joint,
    pub(crate) mount: city::Mount,
    pub(crate) area: f32,
    weight: f32,
    pub(crate) down: Option<u64>,
    raising: bool,
    /// Times it has gone down.
    pub(crate) falls: u32,
    pub(crate) lane: usize,
}

impl PlateState {
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn hangs(&self) -> bool {
        self.mount == city::Mount::Hangs
    }
}

/// A spot on the rack and its gun: where it lies, which, and when one is due there again.
pub(crate) struct RackSpot {
    pub(crate) at: Vec3,
    pub(crate) kind: guns::Kind,
    due: u64,
}

/// A lane's count since it was last cleared: whose, the shots and those that hit, the score,
/// the holes in its paper by ring (0: on the paper, off the rings), the rounds on its steel,
/// the last hit (its ring, 0 for steel, and how far), and the last hits' places on what they
/// struck (which, and where on its face, m).
#[derive(Clone, Default)]
pub(crate) struct Count {
    pub(crate) shooter: Option<u32>,
    pub(crate) shots: u32,
    pub(crate) hits: u32,
    pub(crate) score: u32,
    pub(crate) rings: [u32; 11],
    pub(crate) steel: u32,
    pub(crate) last: Option<(u32, f32)>,
    pub(crate) marks: VecDeque<(usize, [f32; 2])>,
}

impl Count {
    /// The widest spread of the last `GROUP` hits on what was struck last, m (at least two).
    pub(crate) fn group(&self) -> Option<f32> {
        let &(what, _) = self.marks.back()?;
        let pts: Vec<[f32; 2]> = self
            .marks
            .iter()
            .rev()
            .filter(|m| m.0 == what)
            .take(GROUP)
            .map(|m| m.1)
            .collect();
        if pts.len() < 2 {
            return None;
        }
        let mut most = 0.0f32;
        for a in &pts {
            for b in &pts {
                most = most.max(((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt());
            }
        }
        Some(most)
    }

    fn mark(&mut self, what: usize, at: [f32; 2]) {
        self.marks.push_back((what, at));
        if self.marks.len() > 4 * GROUP {
            self.marks.pop_front();
        }
    }
}

/// The shot being counted: the lane its shooter stands on, from where, and whether a round of
/// it has struck one of the lane's targets yet.
#[derive(Clone, Copy)]
pub(crate) struct Tally {
    pub(crate) lane: usize,
    pub(crate) eye: Vec3,
    pub(crate) hit: bool,
}

#[derive(Default)]
pub(crate) struct Range {
    pub(crate) plates: Vec<PlateState>,
    pub(crate) papers: Vec<city::Paper>,
    pub(crate) lanes: Vec<city::Lane>,
    pub(crate) counts: Vec<Count>,
    pub(crate) rack: Vec<RackSpot>,
    /// Each player's lane at the last look (by id).
    on: Vec<(u32, Option<usize>)>,
    /// Whether someone is near enough for the moving targets to run.
    pub(crate) awake: bool,
    pub(crate) tally: Option<Tally>,
}

/// A popper's motor holding it up with at most `torque` N·m.
fn motor(torque: f32) -> MotorSettings {
    MotorSettings::default()
        .spring(SpringSettings::FrequencyAndDamping {
            frequency: 4.0,
            damping: 1.0,
        })
        .torque_limits(-torque, torque)
}

impl Game {
    /// The range's solids, steel, paper, lanes and rack (`city::range_layout`).
    pub(crate) fn make_range(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.city.range_parts == 0 {
            return Ok(());
        }
        // its solid parts, static, as the city's are (its boxes; its berms' hulls), made after
        // everything else so the town's bodies are made as they were
        let mut solids = Vec::new();
        // (its parts lie before the alleys' walls, the town's last, D-100)
        let end = self.city.parts.len()
            - self.city.track_parts
            - self.city.last_parts
            - self.city.raised_parts
            - self.city.alley_parts;
        // (the robots' base's, the last of them, are made at the first step, D-189)
        for p in &self.city.parts[end - self.city.range_parts..end - self.city.base_parts] {
            match p {
                city::Part::Box { b, .. } => {
                    let half = Vec3::new(b[3] - b[0], b[4] - b[1], b[5] - b[2]) / 2.0;
                    let c = Vec3::new(b[0] + b[3], b[1] + b[4], b[2] + b[5]) / 2.0;
                    solids.push((
                        Shape::new_box(half.max(Vec3::splat(0.02)).into())?,
                        c,
                        Quat::IDENTITY,
                    ));
                }
                city::Part::Rbox { c, h, q, .. } => solids.push((
                    Shape::new_box(Vec3::from(*h).max(Vec3::splat(0.02)).into())?,
                    Vec3::from(*c),
                    Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize(),
                )),
                _ => {}
            }
        }
        for pts in &self.city.range_solids {
            let o = pts.iter().fold(Vec3::ZERO, |a, p| a + Vec3::from(*p)) / pts.len() as f32;
            let local: Vec<oxijolt::Vec3> =
                pts.iter().map(|p| (Vec3::from(*p) - o).into()).collect();
            solids.push((
                Shape::new_convex_hull_with_convex_radius(&local, 0.02)?,
                o,
                Quat::IDENTITY,
            ));
        }
        // (as a few static compounds, 64 a body as the city's solids are: few bodies in the
        // broad phase, which the town's own contacts are found through)
        for chunk in solids.chunks(64) {
            let centre = chunk.iter().fold(Vec3::ZERO, |a, s| a + s.1) / chunk.len() as f32;
            let children: Vec<oxijolt::CompoundChild> = chunk
                .iter()
                .map(|(shape, c, q)| oxijolt::CompoundChild {
                    shape,
                    position: (*c - centre).into(),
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
        let lay = city::range_layout();
        for p in &lay.plates {
            self.make_plate(p)?;
        }
        self.range.papers = lay.papers.clone();
        self.range.counts = vec![Count::default(); lay.lanes.len()];
        self.range.lanes = lay.lanes.clone();
        for &(at, name) in &lay.rack {
            let kind = guns::Kind::named(name).ok_or("a rack gun")?;
            self.range.rack.push(RackSpot { at, kind, due: 0 });
            self.lay_rack_gun(at, kind)?;
        }
        Ok(())
    }

    /// One steel target: its body (a round plate a disc with its face along x, a man's outline
    /// two boxes; a mover's carriage under it), asleep until struck but for the movers, and
    /// what holds it.
    fn make_plate(&mut self, p: &city::Plate) -> Result<(), Box<dyn std::error::Error>> {
        let round = p.form == city::Form::Round;
        let slides = matches!(p.mount, city::Mount::Slides { .. });
        // (a round plate's disc turned so its face looks along x; a mover's origin is its
        // carriage, the outline over it)
        let origin = if slides { p.hinge } else { p.at };
        let turn = if round {
            Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)
        } else {
            Quat::IDENTITY
        };
        // (each part: its shape's kind, its middle on the body, its half sizes; a disc's are
        // its half thickness and radius)
        let mut parts: Vec<(&str, Vec3, [f32; 3])> = p
            .parts()
            .iter()
            .map(|(c, h)| {
                if round {
                    ("cyl", turn.inverse() * *c, [h[0], h[1], 0.0])
                } else {
                    ("box", *c + (p.at - origin), *h)
                }
            })
            .collect();
        if slides {
            parts.push(("carriage", Vec3::ZERO, CARRIAGE_HALF));
        }
        let mut shapes = Vec::new();
        for (k, _, h) in &parts {
            shapes.push(if *k == "cyl" {
                Shape::new_cylinder(h[0], h[1])?
            } else {
                Shape::new_box(oxijolt::Vec3::from(*h))?
            });
        }
        let shape = if parts.len() == 1 && parts[0].1 == Vec3::ZERO {
            shapes.remove(0)
        } else {
            let children: Vec<oxijolt::CompoundChild> = shapes
                .iter()
                .zip(&parts)
                .map(|(s, (_, c, _))| oxijolt::CompoundChild {
                    shape: s,
                    position: (*c).into(),
                    rotation: Quat::IDENTITY.into(),
                    user_data: 0,
                })
                .collect();
            Shape::new_compound(&children)?
        };
        let mass = p.mass + if slides { CARRIAGE_MASS } else { 0.0 };
        let body = self.world.create_body(
            &shape,
            &BodySettings::new_dynamic()
                .position(v3(origin))
                .rotation(turn.into())
                .mass(mass)
                .friction(0.5)
                // (not swept: a rifle round flung a 5 kg plate so fast that the sweep stopped it
                // dead on its base 12 mm below; on its hinge it cannot fly through anything)
                .motion_quality(MotionQuality::Discrete)
                .activation(oxijolt::Activation::DontActivate),
        )?;
        let weight = p.mass * GRAVITY * p.size[1] / 2.0;
        let joint = match p.mount {
            city::Mount::Slides { travel, speed } => {
                let settings =
                    SliderConstraintSettings::new(v3(p.hinge), Vec3::Z.into(), Vec3::Y.into())
                        .limits(-travel, travel)
                        .motor(MotorSettings::default().force_limits(-MOVER_FORCE, MOVER_FORCE));
                let id = self.world.create_constraint(self.ground, body, &settings)?;
                if let Ok(mut c) = self.world.constraint_mut(id) {
                    c.set_motor_state(MotorState::Velocity);
                    let _ = c.set_target_velocity(speed);
                }
                Joint::Slider(id)
            }
            mount => {
                // a gong turns freely about its top edge; a popper about its foot, falling back
                // (+x, away from the line) as its hinge's angle grows
                let hangs = mount == city::Mount::Hangs;
                let axis = if hangs { Vec3::Z } else { -Vec3::Z };
                let settings =
                    HingeConstraintSettings::new(v3(p.hinge), axis.into(), Vec3::X.into());
                let settings = match mount {
                    city::Mount::Hangs => settings
                        .limits(-GONG_SWING, GONG_SWING)
                        .max_friction_torque(GONG_FRICTION),
                    city::Mount::PopsUp => {
                        settings.limits(-0.05, 1.5).motor(motor(weight * POP_HOLD))
                    }
                    _ => settings
                        .limits(-0.05, 1.5)
                        .motor(motor(weight * HOLD_TIP.sin())),
                };
                let id = self.world.create_constraint(self.ground, body, &settings)?;
                if !hangs {
                    if let Ok(mut c) = self.world.constraint_mut(id) {
                        c.set_motor_state(MotorState::Position);
                        let _ = c.set_target_angle(0.0);
                    }
                }
                Joint::Hinge(id)
            }
        };
        // drawn plain: round plates white, outlines orange, a carriage dark
        let paint = if round { "#e4dfd2" } else { "#d8642a" };
        let vis: Vec<Vis> = parts
            .iter()
            .map(|(k, c, h)| Vis {
                kind: if *k == "cyl" { "cyl" } else { "box" },
                dims: *h,
                at: *c,
                rot: Quat::IDENTITY,
                colour: json!({"hex": if *k == "carriage" { "#3b3c3e" } else { paint }}),
            })
            .collect();
        let obj = self.add_obj(Some(body), None, vis);
        self.objs[obj].mat = "metal";
        let area = p.size[0]
            * p.size[1]
            * if round {
                std::f32::consts::FRAC_PI_4
            } else {
                0.8
            };
        self.range.plates.push(PlateState {
            obj,
            body,
            joint,
            mount: p.mount,
            area,
            weight,
            down: None,
            raising: false,
            falls: 0,
            lane: p.lane,
        });
        Ok(())
    }

    /// A full gun of `kind` on the rack at `at`, along z, on its side, asleep.
    fn lay_rack_gun(
        &mut self,
        at: Vec3,
        kind: guns::Kind,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let s = kind.spec();
        let lie = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        self.lay_gun(
            at + Vec3::Y * (s.lies[0] + 0.005),
            lie,
            guns::Gun::full(kind),
            false,
        )
    }

    /// The range's plate `body`, if it is one: its index.
    pub(crate) fn plate_of(&self, body: BodyId) -> Option<usize> {
        self.range.plates.iter().position(|p| p.body == body)
    }

    /// The face area of the range's plate `body`, if it is one.
    pub(crate) fn plate_size(&self, body: BodyId) -> Option<f32> {
        self.plate_of(body).map(|i| self.range.plates[i].area)
    }

    /// The hinge's angle of plate `i` (a mover: its place along its rail).
    pub(crate) fn plate_angle(&self, i: usize) -> f32 {
        match self.range.plates[i].joint {
            Joint::Hinge(h) => self.world.constraint(h).map_or(0.0, |c| c.current_angle()),
            Joint::Slider(s) => self
                .world
                .constraint(s)
                .map_or(0.0, |c| c.current_position()),
        }
    }

    /// The lane whose stand `at` (your feet) is on.
    pub(crate) fn lane_at(&self, at: Vec3) -> Option<usize> {
        self.range.lanes.iter().position(|l| {
            at.x >= l.stand[0] && at.x <= l.stand[2] && at.z >= l.stand[1] && at.z <= l.stand[3]
        })
    }

    /// Player `k`'s lane now.
    pub(crate) fn lane_of(&self, k: usize) -> Option<usize> {
        let c = self.players[k].character?;
        let at = Vec3::from(self.world.character(c).ok()?.position());
        self.lane_at(at)
    }

    /// Lane `i`'s count, to everyone (its board).
    pub(crate) fn lane_news(&mut self, i: usize) {
        let c = &self.range.counts[i];
        let rings: Vec<u32> = (0..=10).rev().map(|r| c.rings[r]).collect();
        let news = json!({
            "i": i,
            "shots": c.shots,
            "hits": c.hits,
            "score": c.score,
            "rings": rings,
            "steel": c.steel,
            "last": c.last.map(|(r, d)| json!([r, d])),
            "group": c.group(),
        });
        let at = self.range.lanes[i].board;
        self.event("lane", at, news);
    }

    /// Every lane's board, to whoever joins.
    pub(crate) fn lanes_news(&mut self) {
        for i in 0..self.range.lanes.len() {
            self.lane_news(i);
        }
    }

    /// Lane `i` cleared, for `who`: its count from nothing, its paper's holes gone.
    pub(crate) fn clear_lane(&mut self, i: usize, who: Option<u32>) {
        self.range.counts[i] = Count {
            shooter: who,
            ..Count::default()
        };
        let at = self.range.lanes[i].board;
        self.event("lane_clear", at, json!({"i": i}));
        self.lane_news(i);
    }

    /// A shot about to be fired by player `k` from `eye`: counted for their lane, if they stand
    /// on one (a lane another was counting starts again for them).
    pub(crate) fn tally_start(&mut self, k: usize, eye: Vec3) {
        self.range.tally = self.lane_of(k).map(|lane| Tally {
            lane,
            eye,
            hit: false,
        });
        if let Some(t) = self.range.tally {
            let id = self.players[k].id;
            if self.range.counts[t.lane].shooter != Some(id) {
                self.range.counts[t.lane] = Count {
                    shooter: Some(id),
                    ..Count::default()
                };
            }
        }
    }

    /// The shot counted: one more fired, and hit if a round of it struck the lane's targets.
    pub(crate) fn tally_end(&mut self) {
        let Some(t) = self.range.tally.take() else {
            return;
        };
        let c = &mut self.range.counts[t.lane];
        c.shots += 1;
        if t.hit {
            c.hits += 1;
        }
        self.lane_news(t.lane);
    }

    /// A flown shot (D-198) leaving the gun: one more fired on its lane now; whether it hit is
    /// counted when its rounds are down (`tally_landed`).
    pub(crate) fn tally_fired(&mut self, t: &Tally) {
        self.range.counts[t.lane].shots += 1;
        self.lane_news(t.lane);
    }

    /// A flown shot's rounds all down: a hit if one of them struck the lane's targets.
    pub(crate) fn tally_landed(&mut self, t: &Tally) {
        if t.hit {
            self.range.counts[t.lane].hits += 1;
        }
        self.lane_news(t.lane);
    }

    /// A round through paper `i` at `at`: its ring, counted if the shot is its lane's.
    pub(crate) fn tally_paper(&mut self, i: usize, at: Vec3) -> u32 {
        let p = &self.range.papers[i];
        let ring = p.ring(at);
        let (lane, face) = (p.lane, [at.z - p.at.z, at.y - p.at.y]);
        if let Some(t) = self.range.tally.as_mut().filter(|t| t.lane == lane) {
            let d = t.eye.distance(at);
            t.hit |= ring > 0;
            let c = &mut self.range.counts[lane];
            c.rings[ring as usize] += 1;
            c.score += ring;
            if ring > 0 {
                c.last = Some((ring, d));
                c.mark(i, face);
            }
        }
        ring
    }

    /// A round on plate `i` at `at`: a hit, if the shot is its lane's (where on its face, in
    /// its own frame; `first`: the shot's first round on it).
    pub(crate) fn tally_steel(&mut self, i: usize, at: Vec3, first: bool) {
        let lane = self.range.plates[i].lane;
        let Some(t) = self.range.tally.as_mut().filter(|t| t.lane == lane) else {
            return;
        };
        t.hit = true;
        let d = t.eye.distance(at);
        let (p, q) = pose(&self.world, self.range.plates[i].body).unwrap_or((at, Quat::IDENTITY));
        let local = q.inverse() * (at - p);
        let c = &mut self.range.counts[lane];
        if first {
            c.steel += 1;
        }
        c.last = Some((0, d));
        c.mark(1000 + i, [local.z, local.y]);
    }

    /// Each tick: the poppers fall and are raised, the one that pops up goes up and down, the
    /// movers turn back at their rails' ends; a player stepping onto a lane starts its count
    /// again; the rack's guns come back `GUN_AGAIN` s after none of their kind lies at their
    /// spot.
    pub(crate) fn range_step(&mut self) {
        let tick = self.tick;
        let mut news = Vec::new();
        // (the moving targets run while someone is near: woken, or let sleep)
        if tick % 30 == 0 && !self.range.plates.is_empty() {
            let near = self
                .player_spots()
                .iter()
                .any(|p| p.with_y(0.0).distance(MIDDLE) < AWAKE);
            let was = std::mem::replace(&mut self.range.awake, near);
            for i in 0..self.range.plates.len() {
                if !matches!(self.range.plates[i].mount, city::Mount::Slides { .. }) {
                    continue;
                }
                if let Ok(mut b) = self.world.body_mut(self.range.plates[i].body) {
                    if near {
                        b.activate();
                    } else if was {
                        let _ = b.deactivate();
                    }
                }
            }
        }
        let awake = self.range.awake;
        for i in 0..self.range.plates.len() {
            let angle = self.plate_angle(i);
            let p = &mut self.range.plates[i];
            match (p.mount, &p.joint) {
                (city::Mount::Slides { travel, speed }, Joint::Slider(s)) if awake => {
                    let want = if angle >= travel - 0.03 {
                        -speed
                    } else if angle <= -travel + 0.03 {
                        speed
                    } else {
                        continue;
                    };
                    let s = *s;
                    let now = self
                        .world
                        .constraint(s)
                        .map_or(0.0, |c| c.target_velocity());
                    if (now - want).abs() > 1e-3 {
                        if let Ok(mut c) = self.world.constraint_mut(s) {
                            let _ = c.set_target_velocity(want);
                        }
                    }
                }
                (city::Mount::PopsUp, Joint::Hinge(h)) if awake => {
                    let phase = tick % (POP_UP + POP_DOWN);
                    if phase == 0 || phase == POP_UP {
                        let target = if phase == 0 { 0.0 } else { POP_LAID };
                        if let Ok(mut c) = self.world.constraint_mut(*h) {
                            let _ = c.set_target_angle(target);
                        }
                        if let Ok(mut b) = self.world.body_mut(p.body) {
                            b.activate();
                        }
                        news.push((if phase == 0 { "pop_up" } else { "pop_down" }, i));
                    }
                }
                (city::Mount::Stands, Joint::Hinge(h)) => {
                    let h = *h;
                    if p.down.is_none() && angle > DOWN {
                        p.down = Some(tick);
                        p.falls += 1;
                        news.push(("plate_down", i));
                    }
                    if let (Some(t), false) = (p.down, p.raising) {
                        if tick >= t + LIES {
                            p.raising = true;
                            if let Ok(mut c) = self.world.constraint_mut(h) {
                                let _ = c.set_motor_settings(motor(p.weight * RAISE));
                            }
                            if let Ok(mut b) = self.world.body_mut(p.body) {
                                b.activate();
                            }
                            news.push(("plate_up", i));
                        }
                    }
                    if p.raising && angle < UP {
                        p.raising = false;
                        p.down = None;
                        if let Ok(mut c) = self.world.constraint_mut(h) {
                            let _ = c.set_motor_settings(motor(p.weight * HOLD_TIP.sin()));
                        }
                    }
                }
                _ => {}
            }
        }
        for (kind, i) in news {
            let body = self.range.plates[i].body;
            if let Some((at, _)) = pose(&self.world, body) {
                self.event(kind, at, json!({"obj": self.range.plates[i].obj}));
            }
        }
        // who stands on which lane: stepping onto one starts its count again, for you
        if tick % 6 == 0 && !self.range.lanes.is_empty() {
            let mut stepped = Vec::new();
            for k in 0..self.players.len() {
                let id = self.players[k].id;
                let now = if self.players[k].mode == Mode::Walk {
                    self.lane_of(k)
                } else {
                    None
                };
                let was = match self.range.on.iter_mut().find(|o| o.0 == id) {
                    Some(o) => std::mem::replace(&mut o.1, now),
                    None => {
                        self.range.on.push((id, now));
                        None
                    }
                };
                if let Some(l) = now.filter(|&l| Some(l) != was) {
                    stepped.push((l, id));
                }
            }
            for (l, id) in stepped {
                if self.range.counts[l].shooter != Some(id) || self.range.counts[l].shots > 0 {
                    self.clear_lane(l, Some(id));
                }
            }
        }
        if tick % 30 != 0 {
            return;
        }
        for s in 0..self.range.rack.len() {
            let (at, kind) = (self.range.rack[s].at, self.range.rack[s].kind);
            let lies = self.guns.iter().any(|(o, g)| {
                g.kind == kind
                    && self.objs[*o]
                        .body
                        .and_then(|b| pose(&self.world, b))
                        .is_some_and(|(p, _)| p.distance(at) < 1.0)
            });
            let spot = &mut self.range.rack[s];
            if lies {
                spot.due = 0;
            } else if spot.due == 0 {
                spot.due = tick + self.settings.ticks(crate::settings::K::GunAgain);
            } else if tick >= spot.due {
                spot.due = 0;
                if let Err(e) = self.lay_rack_gun(at, kind) {
                    eprintln!("play: a {} on the rack: {e}", kind.spec().name);
                }
            }
        }
    }
}
