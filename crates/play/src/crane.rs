//! The factory's build bay and its overhead crane (D-149; the owner: "the factory needs to be big
//! and used for building other contraptions", "real industrial stuff that does real physics
//! things").
//!
//! - **The bay** is the factory's floor east of the line (`BAY`), open, its big doors on three sides
//!   (north-east, east, south) to bring things in.
//! - **The crane** runs over it on two runway beams along the long walls: a box girder bridge
//!   spanning the bay (`BRIDGE`), a body on a slider joint to the building along its length; a trolley
//!   (`TROLLEY`), a body on a slider joint along the bridge; and a hook block with a lifting magnet
//!   (`HOOK`), a body hung from the trolley on a rope (a distance joint, slack allowed) that the hoist
//!   winds in and pays out. Each slider's motor drives it with no more than its push
//!   (`BRIDGE_PUSH`, `TROLLEY_PUSH`); the hoist winds no faster than `WIND` and stalls while the rope
//!   carries more than `CAPACITY`. The hook swings as a hook on a rope does.
//! - **The controls**: E at the pendant (`PENDANT`) takes them, E again lets go (or walk off). While
//!   you hold them you stand, and the keys you walk with move the crane the way you look (the bridge
//!   along the bay, the trolley across it); Z pays the hook out, X winds it in (as the works yard's
//!   levers, D-142); L switches the magnet on or off. On, it glows and holds what its face touches
//!   or comes to touch (a body that moves: a car, a crate, a panel torn off, a thing; not flesh,
//!   which Jolt's joints refuse) by a point joint, so a load hangs and swings from where it was
//!   picked up; a car by the point on its body it touched, the pull taken to its chassis (its
//!   panels' welds are rated for crashes). Off, it lets go. A load-positioning laser on the hook
//!   block puts a red spot where it would come down. `PLAY_CRANE_TRACE=1` prints where it is and
//!   the keys it gets once a second.
//!
//! The contraption wand (wand 4, D-23) is what builds: the crane lifts and holds things while it
//! picks them out and freezes them together. Made with the factory's line (`make_crane`), last.

use super::*;
use oxijolt::{
    DistanceConstraint, DistanceConstraintSettings, DistanceRange, MotorSettings, MotorState,
    PointConstraint, PointConstraintSettings, SliderConstraint, SliderConstraintSettings,
};

/// The bay's floor (x0, z0, x1, z1): east of the line to the factory's east wall.
pub(crate) const BAY: [f32; 4] = [104.0, 196.0, 161.0, 242.0];
/// The bridge: its middle's height, its half sizes (a girder spanning the bay across, z), its mass
/// (kg), the most its drive pushes (N) and its speed (m/s).
const BRIDGE_Y: f32 = 7.3;
const BRIDGE: [f32; 3] = [0.45, 0.35, 21.6];
const BRIDGE_MASS: f32 = 6000.0;
const BRIDGE_PUSH: f32 = 80_000.0;
const BRIDGE_SPEED: f32 = 1.2;
/// The trolley: its half sizes, its mass, its push and speed; it hangs under the bridge.
const TROLLEY: [f32; 3] = [1.1, 0.3, 0.9];
const TROLLEY_MASS: f32 = 1500.0;
const TROLLEY_PUSH: f32 = 40_000.0;
const TROLLEY_SPEED: f32 = 1.0;
/// The hook block and its magnet: half sizes, mass (kg).
const HOOK: [f32; 3] = [0.35, 0.3, 0.35];
const HOOK_MASS: f32 = 250.0;
/// The rope: its shortest and longest (m), how fast the hoist winds it (m/s), and the most it lifts
/// (N: ten tonnes).
const ROPE_MIN: f32 = 0.8;
const ROPE_MAX: f32 = 6.2;
const WIND: f32 = 0.6;
pub(crate) const CAPACITY: f32 = 100_000.0;
/// How fast the bridge and the trolley ease on and off (m/s²).
const EASE: f32 = 0.6;
/// The pendant: its screen's middle; how far from it whoever holds the controls may stand.
pub(crate) const PENDANT: [f32; 3] = [104.6, 1.1, 210.0];
const PENDANT_REACH: f32 = 3.0;
/// The laser's spot's radius (m).
const SPOT_R: f32 = 0.2;
/// The rope drawn as this many short pieces of `ROPE_MAX` / `ROPE_PIECES` each, packed when it is
/// short.
const ROPE_PIECES: usize = 12;

/// The crane as made.
pub(crate) struct Crane {
    pub(crate) bridge: BodyId,
    pub(crate) trolley: BodyId,
    pub(crate) hook: BodyId,
    run: ConstraintId<SliderConstraint>,
    cross: ConstraintId<SliderConstraint>,
    rope: ConstraintId<DistanceConstraint>,
    /// The rope's length now (m), and the bridge's and the trolley's drive as last asked (m/s).
    pub(crate) length: f32,
    v: [f32; 2],
    /// What the magnet holds, and by what.
    pub(crate) held: Option<(BodyId, ConstraintId<PointConstraint>)>,
    /// Who holds the controls (a player's id), and their L presses when they took them.
    pub(crate) by: Option<u32>,
    sirens: u32,
    /// The rope's pieces' objects, and the magnet's glow's.
    pieces: Vec<usize>,
    glow: usize,
    /// The rope's pull last step (N), for the stall and the tests.
    pub(crate) pull: f32,
    /// The magnet switched on (L): it takes hold of what its face comes to touch, and holds it till
    /// it is switched off.
    pub(crate) on: bool,
    /// The load-positioning laser's spot: where a beam straight down from the hook block falls.
    spot: usize,
}

/// What a player may ask of the crane in a test: the keys as `Input` has them.
impl Game {
    /// The crane over the bay and its pendant (see the module's note).
    pub(crate) fn make_crane(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // (`PLAY_NO_FACTORY=1` leaves it out, for comparing what it costs)
        if std::env::var_os("PLAY_NO_FACTORY").is_some()
            || !self.factory.on
            || self.city.outskirts.is_none()
        {
            return Ok(());
        }
        let [x0, z0, x1, z1] = BAY;
        let zm = (z0 + z1) / 2.0;
        let xm = (x0 + x1) / 2.0;
        let yellow = json!({"hex": "#e0a41c"});
        let dark = json!({"hex": "#2b2e33"});
        let steel = json!({"s": "metal"});
        // the runway beams along the long walls, drawn, on corbels
        let mut runway = Vec::new();
        for z in [z0 + 1.0, z1 - 1.0] {
            runway.push(Vis {
                kind: "box",
                dims: [(x1 - x0) / 2.0 + 1.0, 0.18, 0.2],
                at: Vec3::new(0.0, BRIDGE_Y + BRIDGE[1] + 0.18, z - zm),
                rot: Quat::IDENTITY,
                colour: steel.clone(),
            });
            let mut x = x0 + 2.0;
            while x < x1 {
                runway.push(Vis {
                    kind: "box",
                    dims: [0.15, 0.5, 0.3],
                    at: Vec3::new(
                        x - xm,
                        BRIDGE_Y + BRIDGE[1] - 0.15,
                        z - zm + (z - zm).signum() * 0.3,
                    ),
                    rot: Quat::IDENTITY,
                    colour: steel.clone(),
                });
                x += 7.5;
            }
        }
        // (the bay's edge painted on the floor)
        for (cx, cz, hx, hz) in [
            (0.0, z0 + 0.6 - zm, (x1 - x0) / 2.0, 0.05),
            (0.0, z1 - 0.6 - zm, (x1 - x0) / 2.0, 0.05),
            (x0 + 0.4 - xm, 0.0, 0.05, (z1 - z0) / 2.0 - 0.6),
        ] {
            runway.push(Vis {
                kind: "box",
                dims: [hx, 0.006, hz],
                at: Vec3::new(cx, 0.026, cz),
                rot: Quat::IDENTITY,
                colour: json!({"s": "hazard"}),
            });
        }
        let id = self.add_obj(None, None, runway);
        self.objs[id].fixed = Some((Vec3::new(xm, 0.0, zm), Quat::IDENTITY));
        // the bridge on its slider along the bay
        let bridge_at = Vec3::new(xm, BRIDGE_Y, zm);
        let bridge = self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::from(BRIDGE))?,
            &BodySettings::new_dynamic()
                .position(v3(bridge_at))
                .mass(BRIDGE_MASS)
                .sensor(true)
                .allow_sleeping(false),
        )?;
        let mut girder = vec![Vis {
            kind: "box",
            dims: BRIDGE,
            at: Vec3::ZERO,
            rot: Quat::IDENTITY,
            colour: yellow.clone(),
        }];
        // (its end trucks on the runways, and a stripe of hazard along it)
        for end in [-1.0f32, 1.0] {
            girder.push(Vis {
                kind: "box",
                dims: [1.6, 0.25, 0.35],
                at: Vec3::new(0.0, BRIDGE[1] + 0.05, end * (BRIDGE[2] - 0.35)),
                rot: Quat::IDENTITY,
                colour: dark.clone(),
            });
        }
        girder.push(Vis {
            kind: "box",
            dims: [BRIDGE[0] + 0.01, 0.06, BRIDGE[2] - 1.0],
            at: Vec3::new(0.0, -BRIDGE[1] + 0.1, 0.0),
            rot: Quat::IDENTITY,
            colour: json!({"s": "hazard"}),
        });
        let obj = self.add_obj(Some(bridge), None, girder);
        self.objs[obj].mat = "metal";
        let run = self.world.create_constraint(
            self.ground,
            bridge,
            &SliderConstraintSettings::new(v3(bridge_at), Vec3::X.into(), Vec3::Y.into())
                .limits(x0 + 2.5 - xm, x1 - 1.6 - xm),
        )?;
        // the trolley under it, on its slider across the bay
        let trolley_at = bridge_at - Vec3::Y * (BRIDGE[1] + TROLLEY[1] + 0.02);
        let trolley = self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::from(TROLLEY))?,
            &BodySettings::new_dynamic()
                .position(v3(trolley_at))
                .mass(TROLLEY_MASS)
                .sensor(true)
                .allow_sleeping(false),
        )?;
        let obj = self.add_obj(
            Some(trolley),
            None,
            vec![
                Vis {
                    kind: "box",
                    dims: TROLLEY,
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour: dark.clone(),
                },
                Vis {
                    kind: "cyl",
                    dims: [0.7, 0.3, 0.0],
                    at: Vec3::new(0.0, -0.05, 0.0),
                    rot: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                    colour: steel.clone(),
                },
            ],
        );
        self.objs[obj].mat = "metal";
        let reach = BRIDGE[2] - 1.6;
        let cross = self.world.create_constraint(
            bridge,
            trolley,
            &SliderConstraintSettings::new(v3(trolley_at), Vec3::Z.into(), Vec3::Y.into())
                .limits(-reach, reach),
        )?;
        for (c, push) in [(run, BRIDGE_PUSH), (cross, TROLLEY_PUSH)] {
            if let Ok(mut s) = self.world.constraint_mut(c) {
                let _ = s.set_motor_settings(MotorSettings::default().force_limits(-push, push));
                let _ = s.set_target_velocity(0.0);
                s.set_motor_state(MotorState::Velocity);
            }
        }
        // the hook block on its rope, hung up near the top
        let length = 2.0;
        let top = trolley_at - Vec3::Y * TROLLEY[1];
        let hook_at = top - Vec3::Y * (length + HOOK[1]);
        let hook = self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::from(HOOK))?,
            &BodySettings::new_dynamic()
                .position(v3(hook_at))
                .mass(HOOK_MASS)
                .friction(0.8)
                .angular_damping(0.6)
                .allow_sleeping(false),
        )?;
        let obj = self.add_obj(
            Some(hook),
            None,
            vec![
                Vis {
                    kind: "box",
                    dims: [HOOK[0], HOOK[1] - 0.06, HOOK[2]],
                    at: Vec3::new(0.0, 0.06, 0.0),
                    rot: Quat::IDENTITY,
                    colour: yellow,
                },
                Vis {
                    kind: "cyl",
                    dims: [0.06, 0.34, 0.0],
                    at: Vec3::new(0.0, -HOOK[1] + 0.06, 0.0),
                    rot: Quat::IDENTITY,
                    colour: dark.clone(),
                },
            ],
        );
        self.objs[obj].mat = "metal";
        let rope = self.world.create_constraint(
            trolley,
            hook,
            &DistanceConstraintSettings::new(v3(top), v3(hook_at + Vec3::Y * HOOK[1])).range(
                DistanceRange::Range {
                    min: 0.0,
                    max: length,
                },
            ),
        )?;
        let mut pieces = Vec::new();
        for _ in 0..ROPE_PIECES {
            let id = self.add_obj(
                None,
                None,
                vec![Vis {
                    kind: "cyl",
                    dims: [ROPE_MAX / ROPE_PIECES as f32 / 2.0 + 0.02, 0.025, 0.0],
                    at: Vec3::ZERO,
                    rot: Quat::IDENTITY,
                    colour: dark.clone(),
                }],
            );
            pieces.push(id);
        }
        let glow = self.add_obj(
            None,
            None,
            vec![Vis {
                kind: "cyl",
                dims: [0.015, 0.36, 0.0],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"glow": "#ff6a2a"}),
            }],
        );
        self.objs[glow].fixed = Some((Vec3::splat(f32::NAN), Quat::IDENTITY));
        // the laser's spot: a red disc where its beam falls (on a car's roof, the floor), so whoever
        // works the crane from the pendant sees what the hook is over
        let spot = self.add_obj(
            None,
            None,
            vec![Vis {
                kind: "cyl",
                dims: [SPOT_R, 0.004, 0.0],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"glow": "#ff2020"}),
            }],
        );
        self.objs[spot].fixed = Some((Vec3::splat(f32::NAN), Quat::IDENTITY));
        // the pendant: a post and its control box, its face to the west
        let p = Vec3::from(PENDANT);
        let foot = Vec3::new(p.x, 0.0, p.z);
        self.world.create_body(
            &Shape::new_box(oxijolt::Vec3::new(0.08, 0.5, 0.08))?,
            &BodySettings::new_static()
                .position(v3(foot + Vec3::Y * 0.5))
                .friction(0.6),
        )?;
        let id = self.add_obj(
            None,
            None,
            vec![
                Vis {
                    kind: "box",
                    dims: [0.08, 0.5, 0.08],
                    at: Vec3::new(0.0, 0.5, 0.0),
                    rot: Quat::IDENTITY,
                    colour: dark,
                },
                Vis {
                    kind: "box",
                    dims: [0.12, 0.22, 0.16],
                    at: Vec3::new(0.0, 1.1, 0.0),
                    rot: Quat::IDENTITY,
                    colour: json!({"hex": "#e0a41c"}),
                },
                Vis {
                    kind: "cyl",
                    dims: [0.02, 0.035, 0.0],
                    at: Vec3::new(-0.13, 1.18, 0.0),
                    rot: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                    colour: json!({"glow": "#30ff60"}),
                },
                Vis {
                    kind: "cyl",
                    dims: [0.02, 0.035, 0.0],
                    at: Vec3::new(-0.13, 1.02, 0.0),
                    rot: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                    colour: json!({"glow": "#ff3030"}),
                },
            ],
        );
        self.objs[id].fixed = Some((foot, Quat::IDENTITY));
        self.crane = Some(Crane {
            bridge,
            trolley,
            hook,
            run,
            cross,
            rope,
            length,
            v: [0.0, 0.0],
            held: None,
            by: None,
            sirens: 0,
            pieces,
            glow,
            pull: 0.0,
            on: false,
            spot,
        });
        self.draw_rope();
        println!("play: the factory's crane over the build bay made");
        Ok(())
    }

    /// E at the pendant: its controls taken, or let go by whoever holds them.
    pub(crate) fn crane_use(&mut self, k: usize) {
        let id = self.players[k].id;
        let Some(c) = self.crane.as_mut() else {
            return;
        };
        match c.by {
            Some(by) if by == id => self.crane_let_go(),
            Some(_) => self.tell(id, "Someone has the crane's controls."),
            None => {
                c.by = Some(id);
                c.sirens = self.players[k].input.siren;
                self.players[k].crane = true;
                let _ = self.players[k].tx.send(Out::Text(
                    json!({"t": "crane", "on": true, "keys": crate::keys::CRANE}).to_string(),
                ));
                self.tell(
                    id,
                    "The crane: walk keys move it the way you look, Z lowers, X raises, L the magnet, E lets go.",
                );
                println!("play: player {id} took the crane's controls");
            }
        }
    }

    /// The crane's controls let go (its drives stopped, the hook held where it is).
    pub(crate) fn crane_let_go(&mut self) {
        let Some(c) = self.crane.as_mut() else {
            return;
        };
        let Some(by) = c.by.take() else {
            return;
        };
        if let Some(p) = self.players.iter_mut().find(|p| p.id == by) {
            p.crane = false;
            let _ =
                p.tx.send(Out::Text(json!({"t": "crane", "on": false}).to_string()));
        }
    }

    /// Each tick: the crane driven by whoever holds its controls (or held still), its hoist wound,
    /// its magnet turned on or off, its rope drawn.
    pub(crate) fn crane_tick(&mut self) {
        let Some(c) = self.crane.as_ref() else {
            return;
        };
        // who holds the controls, still at the pendant on foot
        let holder =
            c.by.and_then(|by| self.players.iter().position(|p| p.id == by));
        let near = holder.is_some_and(|k| {
            matches!(self.players[k].mode, Mode::Walk)
                && self.players[k]
                    .character
                    .and_then(|ch| self.world.character(ch).ok())
                    .is_some_and(|ch| {
                        (Vec3::from(ch.position()) - Vec3::from(PENDANT))
                            .with_y(0.0)
                            .length()
                            < PENDANT_REACH
                    })
        });
        if c.by.is_some() && !near {
            self.crane_let_go();
        }
        let input = if near {
            holder.map(|k| self.players[k].input)
        } else {
            None
        };
        let (mut want, mut wind, mut toggle) = ([0.0f32; 2], 0.0f32, false);
        if let Some(i) = input {
            let fwd = Vec3::new(-i.yaw.sin(), 0.0, -i.yaw.cos());
            let right = Vec3::new(-fwd.z, 0.0, fwd.x);
            let mut wish = fwd * i.f.clamp(-1.0, 1.0) + right * i.s.clamp(-1.0, 1.0);
            if wish.length() > 1.0 {
                wish = wish.normalize();
            }
            want = [wish.x * BRIDGE_SPEED, wish.z * TROLLEY_SPEED];
            wind = ((i.work & crate::works::KEY_LOWER != 0) as i32
                - (i.work & crate::works::KEY_RAISE != 0) as i32) as f32;
            let c = self.crane.as_mut().unwrap();
            if i.siren != c.sirens {
                c.sirens = i.siren;
                toggle = true;
            }
        }
        // (for finding what a player's keys do, `PLAY_CRANE_TRACE=1`: once a second where it is)
        if self.tick % 60 == 0
            && std::env::var_os("PLAY_CRANE_TRACE").is_some()
            && let Some(c) = self.crane.as_ref()
            && let (Some((b, _)), Some((t, _)), Some((h, _))) = (
                pose(&self.world, c.bridge),
                pose(&self.world, c.trolley),
                pose(&self.world, c.hook),
            )
        {
            let (bx, tz) = (b.x, t.z);
            println!(
                "play: the crane: bridge x {bx:.2}, trolley z {tz:.2}, hook ({:.2}, {:.2}, {:.2}), rope {:.2} m pulling {:.0} N, held {}, by {:?}, keys {:?}",
                h.x,
                h.y,
                h.z,
                c.length,
                c.pull,
                c.held.is_some(),
                c.by,
                input.map(|i| (i.f, i.s, i.work, i.siren))
            );
        }
        if std::env::var_os("PLAY_CRANE_DEMO").is_some() {
            self.crane_demo();
        } else {
            self.crane_drive(want, wind);
            if toggle {
                self.crane_magnet();
            } else if self.tick % 6 == 0 {
                self.crane_grip();
            }
        }
        self.draw_rope();
    }

    /// The bridge and the trolley driven toward `want` (m/s along x and z), easing; the rope paid
    /// out (`wind` 1), wound in (-1, unless it carries more than `CAPACITY`) or held.
    pub(crate) fn crane_drive(&mut self, want: [f32; 2], wind: f32) {
        let Some(c) = self.crane.as_mut() else {
            return;
        };
        let step = EASE * DT;
        for (k, slider) in [c.run, c.cross].into_iter().enumerate() {
            let v = want[k].clamp(c.v[k] - step, c.v[k] + step);
            c.v[k] = v;
            if let Ok(mut s) = self.world.constraint_mut(slider) {
                let _ = s.set_target_velocity(v);
            }
        }
        // the rope's pull last step, and the hoist
        c.pull = self
            .world
            .constraint(c.rope)
            .map_or(0.0, |r| r.total_lambda_position().abs() / DT);
        let lifting = wind < 0.0;
        if wind != 0.0 && !(lifting && c.pull > CAPACITY) {
            c.length = (c.length + wind * WIND * DT).clamp(ROPE_MIN, ROPE_MAX);
            if let Ok(mut r) = self.world.constraint_mut(c.rope) {
                let _ = r.set_distance(0.0, c.length);
            }
        }
        let hook = c.hook;
        if let Ok(mut b) = self.world.body_mut(hook) {
            b.activate();
        }
    }

    /// L: the magnet switched off (what it held let go) or on (what its face touches now, or comes
    /// to touch, held: `crane_grip` each tick). It was a single try at the press: pressed before
    /// the hook came down onto a car, as a player would, it took nothing and said nothing (fcrane).
    pub(crate) fn crane_magnet(&mut self) {
        let Some(c) = self.crane.as_mut() else {
            return;
        };
        if c.on {
            c.on = false;
            if let Some((_, joint)) = c.held.take() {
                let _ = self.world.remove_constraint(joint);
                println!("play: the crane's magnet let go");
            }
            return;
        }
        c.on = true;
        self.crane_grip();
    }

    /// The magnet, on and holding nothing, takes hold of what its face touches.
    pub(crate) fn crane_grip(&mut self) {
        let Some(c) = self.crane.as_mut() else {
            return;
        };
        if !c.on || c.held.is_some() {
            return;
        }
        let hook = c.hook;
        let Some((at, rot)) = pose(&self.world, hook) else {
            return;
        };
        let face = at + rot * Vec3::new(0.0, -HOOK[1], 0.0);
        // what is under the face, within a few centimetres of it: moving bodies, not flesh
        let Some((body, point)) = self.under_magnet(face, hook) else {
            return;
        };
        // (a car's panel: held by its body, the pull taken to its chassis as a car's shell carries
        // it; its panels' welds are rated for crashes, D-25, and a sedan's roof's gives at less than
        // the car weighs, where a real roof bears half again its car's weight)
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
        let joint =
            match self
                .world
                .create_constraint(hook, body, &PointConstraintSettings::new(v3(point)))
            {
                Ok(j) => j,
                Err(e) => {
                    eprintln!("play: the crane's magnet: {e}");
                    return;
                }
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
        println!("play: the crane's magnet took hold of a body of {mass:.0} kg");
        self.event("ring", point, json!({}));
        if let Some(c) = self.crane.as_mut() {
            c.held = Some((body, joint));
        }
    }

    /// The moving body nearest under the magnet's face at `face` (not the crane's own, nor flesh),
    /// and where on it.
    fn under_magnet(&self, face: Vec3, hook: BodyId) -> Option<(BodyId, Vec3)> {
        let shape = Shape::new_box(oxijolt::Vec3::new(0.4, 0.15, 0.4)).ok()?;
        let q =
            oxijolt::CollideShape::new(&shape, v3(face - Vec3::Y * 0.12), Quat::IDENTITY.into());
        // (a vehicle's panels are on a layer of their own, `vehicle::PANEL`: a car is picked up by
        // its roof)
        let layers = [oxijolt::ObjectLayer::MOVING, vehicle::PANEL, vehicle::CABIN];
        let c = self.crane.as_ref()?;
        let mine = [hook, c.trolley, c.bridge];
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
            let d = (p - face).length();
            if best.is_none_or(|(bd, _, _)| d < bd) {
                best = Some((d, hit.body, p));
            }
        }
        best.map(|(_, b, p)| (b, p))
    }

    /// The rope drawn from the trolley to the hook in its pieces, and the magnet's glow while on.
    fn draw_rope(&mut self) {
        let Some(c) = self.crane.as_ref() else {
            return;
        };
        let (Some((t, _)), Some((h, hr))) =
            (pose(&self.world, c.trolley), pose(&self.world, c.hook))
        else {
            return;
        };
        let top = t - Vec3::Y * TROLLEY[1];
        let end = h + hr * Vec3::new(0.0, HOOK[1], 0.0);
        let d = end - top;
        let len = d.length().max(1e-3);
        let turn = Quat::from_rotation_arc(Vec3::Y, d / len);
        let n = c.pieces.len();
        let pieces = c.pieces.clone();
        let glow = c.glow;
        let on = c.on;
        let spot = c.spot;
        let mine = [c.hook, c.trolley, c.bridge];
        for (i, o) in pieces.into_iter().enumerate() {
            let at = top + d * ((i as f32 + 0.5) / n as f32);
            if let Some(ob) = self.objs.get_mut(o) {
                ob.fixed = Some((at, turn));
            }
        }
        if let Some(ob) = self.objs.get_mut(glow) {
            ob.fixed = Some(if on {
                (h + hr * Vec3::new(0.0, -HOOK[1] - 0.02, 0.0), hr)
            } else {
                (Vec3::splat(f32::NAN), Quat::IDENTITY)
            });
        }
        // (the laser's beam from the hook block's middle straight down: its spot where it falls,
        // on what the magnet would come down on)
        let from = h - Vec3::Y * (HOOK[1] + 0.01);
        let hit = self
            .world
            .cast_ray(
                &oxijolt::RayCast::new(v3(from), oxijolt::Vec3::new(0.0, -12.0, 0.0)),
                &QueryFilter::new().exclude_bodies(&mine),
            )
            .ok()
            .flatten()
            .map(|r| from - Vec3::Y * (12.0 * r.fraction - 0.01));
        if let Some(ob) = self.objs.get_mut(spot) {
            ob.fixed = Some(match hit {
                Some(p) => (p, Quat::IDENTITY),
                None => (Vec3::splat(f32::NAN), Quat::IDENTITY),
            });
        }
    }

    /// For pictures, `PLAY_CRANE_DEMO=1`: a sedan set down under the hook, and the crane, as if
    /// someone held its controls, lowers the hook onto its roof, takes hold, lifts it, runs the
    /// bridge along the bay with it hanging, sets it down and lets go; every 40 s again, the other
    /// way along the bay.
    pub(crate) fn crane_demo(&mut self) {
        if std::env::var_os("PLAY_CRANE_DEMO").is_none() || self.crane.is_none() {
            return;
        }
        let t = self.tick as f32 * DT;
        let cycle = 40.0;
        let k = (t / cycle).floor();
        let s = t - k * cycle;
        let tick_in = (s / DT).round() as u64;
        let hook = self.crane.as_ref().unwrap().hook;
        if k == 0.0 && tick_in == (2.0 / DT) as u64 {
            let at = pose(&self.world, hook).map_or(Vec3::ZERO, |(p, _)| p);
            if let Ok(mut file) = vehicle::load(&self.root.join(vehicle::model_path("sedan"))) {
                tune(&mut file);
                let slot = self.vehs.len();
                let made = self.spawn_vehicle(
                    "sedan",
                    file,
                    slot as u32 + 1,
                    Vec3::new(at.x, 0.02, at.z),
                    90.0,
                    false,
                    Some("#2f8f3a".into()),
                );
                if let Err(e) = made {
                    eprintln!("play: the crane demo's sedan: {e}");
                }
            }
        }
        let held = self.crane.as_ref().unwrap().held.is_some();
        let pull = self.crane.as_ref().unwrap().pull;
        let way = if (k as i64) % 2 == 0 { 1.0 } else { -1.0 };
        // (the hook down onto the roof, held, up, along, down, let go; then back for the next)
        let (want, wind, toggle) = if s < 4.0 {
            ([0.0, 0.0], 0.0, false)
        } else if s < 14.0 && !held {
            // (down until it rests on the roof: the rope goes slack)
            if pull < 900.0 && s > 5.0 {
                ([0.0, 0.0], 0.0, true)
            } else {
                ([0.0, 0.0], 1.0, false)
            }
        } else if s < 17.0 {
            ([0.0, 0.0], -1.0, false)
        } else if s < 23.0 {
            // (along the bay one way, the next time the other, so the car comes back)
            ([-BRIDGE_SPEED * way, 0.0], 0.0, false)
        } else if s < 26.0 {
            ([0.0, 0.0], 0.0, false)
        } else if s < 29.0 {
            ([0.0, 0.0], 1.0, false)
        } else if s < 29.5 {
            ([0.0, 0.0], 0.0, held)
        } else if s < 32.0 {
            ([0.0, 0.0], -1.0, false)
        } else {
            ([0.0, 0.0], 0.0, false)
        };
        self.crane_drive(want, wind);
        // (switched on resting on the roof, off over the floor; on and holding nothing, it takes
        // hold when it touches)
        let on = self.crane.as_ref().is_some_and(|c| c.on);
        if toggle && on != (s < 14.0) {
            self.crane_magnet();
        } else if on {
            self.crane_grip();
        }
    }

    /// Where the laser's spot lies, for the tests (none when its beam meets nothing).
    #[cfg(test)]
    pub(crate) fn crane_spot(&self) -> Option<Vec3> {
        let c = self.crane.as_ref()?;
        let (p, _) = self.objs.get(c.spot)?.fixed?;
        p.is_finite().then_some(p)
    }

    /// The crane's places, for the tests: the bridge's along the bay (x), the trolley's across it
    /// (z), and the hook's middle.
    #[cfg(test)]
    pub(crate) fn crane_at(&self) -> Option<(f32, f32, Vec3)> {
        let c = self.crane.as_ref()?;
        Some((
            pose(&self.world, c.bridge)?.0.x,
            pose(&self.world, c.trolley)?.0.z,
            pose(&self.world, c.hook)?.0,
        ))
    }
}
