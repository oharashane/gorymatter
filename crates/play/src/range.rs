//! The shooting range in the game (D-66; `city/range.rs` lays it out): its steel plates,
//! bodies on hinges, and the guns on its rack, which come back as the spell circle's pistol
//! does (D-29).
//!
//! A gong hangs from its crossbar on a hinge along its top edge and swings when struck. A
//! popper stands on a hinge along its foot, held up by the hinge's motor with no more torque
//! than `HOLD` times what its own weight brings to bear tipped `HOLD_TIP` rad: tipped further,
//! its weight wins and it falls back onto its stop. Lying there `LIES` ticks, the motor raises
//! it again with `RAISE` times the most its weight brings to bear, and once it is up holds it
//! as before. Nothing is set or moved but by those torques.

use super::*;
use oxijolt::{
    HingeConstraint, HingeConstraintSettings, MotorSettings, MotorState, SpringSettings,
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

/// A steel plate in the game: its object and body, its hinge, whether it hangs (a gong),
/// its face's area (m², the page's ring), what its weight brings to bear on its hinge at
/// most (N·m), and a popper's state: when it went down, and whether it is being raised.
pub(crate) struct PlateState {
    pub(crate) obj: usize,
    pub(crate) body: BodyId,
    pub(crate) hinge: ConstraintId<HingeConstraint>,
    pub(crate) hangs: bool,
    pub(crate) area: f32,
    weight: f32,
    pub(crate) down: Option<u64>,
    raising: bool,
    /// Times it has gone down.
    pub(crate) falls: u32,
}

/// A spot on the rack and its gun: where it lies, which, and when one is due there again.
pub(crate) struct RackSpot {
    pub(crate) at: Vec3,
    pub(crate) kind: guns::Kind,
    due: u64,
}

#[derive(Default)]
pub(crate) struct Range {
    pub(crate) plates: Vec<PlateState>,
    pub(crate) papers: Vec<city::Paper>,
    pub(crate) rack: Vec<RackSpot>,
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
    /// The range's steel, paper and rack (`city::range_layout`).
    pub(crate) fn make_range(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.city.range_parts == 0 {
            return Ok(());
        }
        // its solid parts, static, as the city's are (its boxes; its berms' hulls), made after
        // everything else so the town's bodies are made as they were
        let mut solids = Vec::new();
        for p in &self.city.parts[self.city.parts.len() - self.city.range_parts..] {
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
        for (shape, c, q) in solids {
            self.world.create_body(
                &shape,
                &BodySettings::new_static()
                    .position(v3(c))
                    .rotation(q.into())
                    .friction(0.8),
            )?;
        }
        let lay = city::range_layout();
        for p in &lay.plates {
            let half = Vec3::from(p.half);
            let body = self.world.create_body(
                &Shape::new_box(half.into())?,
                &BodySettings::new_dynamic()
                    .position(v3(p.at))
                    .mass(p.mass)
                    .friction(0.5)
                    .motion_quality(MotionQuality::LinearCast)
                    .activation(oxijolt::Activation::DontActivate),
            )?;
            // a gong turns freely about its top edge; a popper about its foot, falling back
            // (+x, away from the line) as its hinge's angle grows
            let axis = if p.hangs { Vec3::Z } else { -Vec3::Z };
            let half_h = half.y;
            let weight = p.mass * GRAVITY * half_h;
            let mut settings =
                HingeConstraintSettings::new(v3(p.hinge), axis.into(), Vec3::X.into());
            settings = if p.hangs {
                settings
                    .limits(-GONG_SWING, GONG_SWING)
                    .max_friction_torque(GONG_FRICTION)
            } else {
                settings
                    .limits(-0.05, 1.5)
                    .motor(motor(weight * HOLD_TIP.sin()))
            };
            let hinge = self.world.create_constraint(self.ground, body, &settings)?;
            if !p.hangs {
                if let Ok(mut c) = self.world.constraint_mut(hinge) {
                    c.set_motor_state(MotorState::Position);
                    let _ = c.set_target_angle(0.0);
                }
            }
            let colour = if p.hangs {
                json!({"hex": "#d9d4c4"})
            } else {
                json!({"hex": "#d8642a"})
            };
            let obj = self.add_obj(
                Some(body),
                None,
                vec![Vis {
                    kind: "box",
                    dims: p.half,
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour,
                }],
            );
            self.objs[obj].mat = "metal";
            self.range.plates.push(PlateState {
                obj,
                body,
                hinge,
                hangs: p.hangs,
                area: 4.0 * p.half[1] * p.half[2],
                weight,
                down: None,
                raising: false,
                falls: 0,
            });
        }
        self.range.papers = lay.papers.clone();
        for &(at, name) in &lay.rack {
            let kind = guns::Kind::named(name).ok_or("a rack gun")?;
            self.range.rack.push(RackSpot { at, kind, due: 0 });
            self.lay_rack_gun(at, kind)?;
        }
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

    /// The face area of the range's plate `body`, if it is one.
    pub(crate) fn plate_size(&self, body: BodyId) -> Option<f32> {
        self.range
            .plates
            .iter()
            .find(|p| p.body == body)
            .map(|p| p.area)
    }

    /// Each tick: the poppers fall and are raised; the rack's guns come back `GUN_AGAIN` s
    /// after none of their kind lies at their spot.
    pub(crate) fn range_step(&mut self) {
        let tick = self.tick;
        let mut news = Vec::new();
        for (i, p) in self.range.plates.iter_mut().enumerate() {
            if p.hangs {
                continue;
            }
            let Ok(angle) = self.world.constraint(p.hinge).map(|c| c.current_angle()) else {
                continue;
            };
            if p.down.is_none() && angle > DOWN {
                p.down = Some(tick);
                p.falls += 1;
                news.push(("plate_down", i));
            }
            if let (Some(t), false) = (p.down, p.raising) {
                if tick >= t + LIES {
                    p.raising = true;
                    if let Ok(mut c) = self.world.constraint_mut(p.hinge) {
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
                if let Ok(mut c) = self.world.constraint_mut(p.hinge) {
                    let _ = c.set_motor_settings(motor(p.weight * HOLD_TIP.sin()));
                }
            }
        }
        for (kind, i) in news {
            let body = self.range.plates[i].body;
            if let Some((at, _)) = pose(&self.world, body) {
                self.event(kind, at, json!({"obj": self.range.plates[i].obj}));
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
                spot.due = tick + (GUN_AGAIN / DT) as u64;
            } else if tick >= spot.due {
                spot.due = 0;
                if let Err(e) = self.lay_rack_gun(at, kind) {
                    eprintln!("play: a {} on the rack: {e}", kind.spec().name);
                }
            }
        }
    }
}
