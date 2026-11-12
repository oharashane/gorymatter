//! The sun switch (D-125). Asked how day and night should work, the owner (2026-11-07): "add a
//! light switch near center for the sun to come out lol, on means 5min sun. off means normal
//! moon cycle". Then (2026-11-10, D-146): "so the sun switch should get moved to the court house
//! (include a window or sunroof nearby to see)".
//!
//! A post in the court house's hall (`city::court`), under its sunroof, its face to the doors: a
//! steel box with a red lever on it, and a small lit board over it saying what it is. (From D-125
//! to D-146 it stood on the sidewalk of the middle block's west side, by the crossing players
//! started at, its face to the street: at (-31.5, 0.15, -23.0) in seed 1987's town, across that
//! street from where the court house stands.) E on it (looking at it within reach, as everything
//! is used, D-115) turns the sun on, whoever presses it: the switch's state is the server's
//! (`Switch::on_at`, the tick it was turned on), goes to every page in every snapshot
//! (`sun_sent`: the seconds of sun left, after the players' block) and with the sky, and the
//! flip is an event (`sun`), so a replay carries it (D-14). The sun stays up `sun_secs` (a world
//! setting, D-76; 300 s, "5min") and then sets; E again while it is up puts it out early. The
//! moon's clock runs on underneath, so the night comes back where it would have been: "normal
//! moon cycle". The sun is light only, drawn by the page: nothing in the world behaves any
//! differently under it, and the spiders' dark (`dark.rs`) is the lamps' as before.
//!
//! The switch stands where the court house leaves room for it (`place_sun_switch`), chosen as the
//! game is made, so its board is in the town the pages are sent; its solid is made at the first
//! step in the turn it always had (`make_sun_switch`), so every body made before and after it is
//! made as it was (the rule of D-66 and D-116); the court house's own solids come at the end of
//! that step. The lever is its own object, posed by hand, so the switch shows which way it is set.

use super::*;

/// How long the sun lasts, s: the setting's default (the owner: "on means 5min sun").
pub(crate) const SUN_SECS: f32 = 300.0;

/// The post's half width and its top over its foot, m.
const POST_HALF: f32 = 0.05;
const POST_TOP: f32 = 1.6;
/// The plinth's half width and height.
const PLINTH: [f32; 2] = [0.17, 0.08];
/// The switch box: its middle's height over the foot, and its half sizes (out from the post,
/// up, across).
const BOX_UP: f32 = 1.15;
const BOX_HALF: [f32; 3] = [0.07, 0.16, 0.12];
/// The lever: its half length and thickness, its knob's half size, and how far it tilts up or
/// down from straight out, radians.
const LEVER: [f32; 3] = [0.07, 0.02, 0.035];
const LEVER_TILT: f32 = 0.55;
/// The board over the post: its middle's height, its half sizes, and the sign's width and height.
const BOARD_UP: f32 = POST_TOP + 0.22;
const BOARD_HALF: [f32; 3] = [0.03, 0.17, 0.46];
const SIGN: [f32; 2] = [0.9, 0.34];
/// The box E looks at: the switch box and its lever, with a little room (half sizes).
const USE_HALF: [f32; 3] = [0.2, 0.2, 0.17];
/// How much room it needs (half sizes of the box it must have to itself).
const ROOM: [f32; 3] = [0.5, 1.05, 0.5];

/// The switch: where it stands, which way its face looks, its solid and its lever once made, and
/// when it was turned on.
pub(crate) struct Switch {
    /// Its foot, on the sidewalk's top.
    pub at: Vec3,
    /// Unit, along the ground: the way its face (the box, the lever, the board) looks.
    pub face: Vec3,
    pub body: Option<BodyId>,
    /// The lever's object (posed by hand), and the switch's own.
    pub lever: Option<usize>,
    pub obj: Option<usize>,
    /// The tick it was turned on; none, off.
    pub on_at: Option<u64>,
    /// Its board's words, their second line and colour (the race track's switches share the
    /// switch, D-136).
    pub text: &'static str,
    pub sub: &'static str,
    pub color: &'static str,
}

impl Switch {
    /// The switch box's middle.
    fn box_at(&self) -> Vec3 {
        self.at + self.face * (POST_HALF + BOX_HALF[0]) + Vec3::Y * BOX_UP
    }

    /// Where the lever pivots: the middle of the box's face.
    pub(crate) fn pivot(&self) -> Vec3 {
        self.box_at() + self.face * BOX_HALF[0]
    }

    /// The lever's pose, up (on) or down (off): where it pivots, and its length's turn from Y.
    pub(crate) fn lever_pose(&self, on: bool) -> (Vec3, Quat) {
        let tilt = if on { LEVER_TILT } else { -LEVER_TILT };
        let dir = (self.face * tilt.cos() + Vec3::Y * tilt.sin()).normalize();
        (self.pivot(), Quat::from_rotation_arc(Vec3::Y, dir))
    }

    /// The box E looks at (D-115).
    pub(crate) fn form(&self) -> usable::Form {
        usable::Form::Block(self.box_at(), Quat::IDENTITY, Vec3::from(USE_HALF))
    }

    /// The board's sign, a centimetre off its face (D-94).
    pub(crate) fn sign(&self) -> city::Sign {
        let p = self.at + self.face * (BOARD_HALF[0] + 0.01) + Vec3::Y * BOARD_UP;
        city::Sign {
            x: p.x,
            y: p.y,
            z: p.z,
            nx: self.face.x,
            nz: self.face.z,
            w: SIGN[0],
            h: SIGN[1],
            text: self.text.into(),
            color: self.color.into(),
            state: "board".into(),
            ch: city::STEADY,
            sub: self.sub.into(),
            screen: None,
        }
    }

    /// Its boxes, from its foot: middle, half sizes, colour slot.
    pub(crate) fn pieces(&self) -> Vec<(Vec3, Vec3, &'static str)> {
        // (its face along x or z: the box's and the board's half sizes turned to suit)
        let along = |out: f32, up: f32, across: f32| {
            if self.face.x != 0.0 {
                Vec3::new(out, up, across)
            } else {
                Vec3::new(across, up, out)
            }
        };
        vec![
            (
                Vec3::Y * (PLINTH[1] / 2.0),
                Vec3::new(PLINTH[0], PLINTH[1] / 2.0, PLINTH[0]),
                "concrete",
            ),
            (
                Vec3::Y * ((POST_TOP + PLINTH[1]) / 2.0),
                Vec3::new(POST_HALF, (POST_TOP - PLINTH[1]) / 2.0, POST_HALF),
                "metal",
            ),
            (
                self.face * (POST_HALF + BOX_HALF[0]) + Vec3::Y * BOX_UP,
                along(BOX_HALF[0], BOX_HALF[1], BOX_HALF[2]),
                "steel",
            ),
            (
                Vec3::Y * BOARD_UP,
                along(BOARD_HALF[0], BOARD_HALF[1], BOARD_HALF[2]),
                "signboard",
            ),
        ]
    }
}

impl Game {
    /// Where the switch stands, chosen as the game is made (before the town goes to the pages):
    /// in the court house's hall under its sunroof, its face to the doors (D-146), if it has `ROOM`
    /// to itself there; no court house or no room, no switch (the server says so).
    pub(crate) fn place_sun_switch(&mut self) {
        let Some(court) = self.city.court.as_ref() else {
            eprintln!("play: the town has no court house, so no sun switch");
            return;
        };
        let (at, face) = (court.switch, court.face);
        let room = Vec3::from(ROOM);
        if !self.room_for(at + Vec3::Y * (room.y + 0.1), room) {
            eprintln!("play: no room for the sun switch in the court house; the town has none");
            return;
        }
        let sw = Switch {
            at,
            face,
            body: None,
            lever: None,
            obj: None,
            on_at: None,
            text: "SUN SWITCH",
            sub: "E · ON / OFF",
            color: "#ffb020",
        };
        self.city.signs.push(sw.sign());
        println!(
            "play: the sun switch stands at ({:.1}, {:.2}, {:.1}) in the court house, under its sunroof",
            at.x, at.y, at.z
        );
        self.sun = Some(sw);
    }

    /// Whether a box (`centre`, `half`, upright) meets no body but the ground, and no part of the
    /// town not yet made solid (as the e-bike racks ask, D-119).
    fn room_for(&self, centre: Vec3, half: Vec3) -> bool {
        let Ok(shape) = Shape::new_box(half.into()) else {
            return false;
        };
        let probe = oxijolt::CollideShape::new(&shape, v3(centre), Quat::IDENTITY.into());
        let hits = self
            .world
            .collide_shape(&probe, &QueryFilter::new())
            .unwrap_or_default();
        if hits.iter().any(|h| h.body != self.ground) {
            return false;
        }
        let (lo, hi) = (centre - half, centre + half);
        let meets = |a: Vec3, b: Vec3| {
            a.x < hi.x && b.x > lo.x && a.y < hi.y && b.y > lo.y && a.z < hi.z && b.z > lo.z
        };
        if self.city.parts.iter().any(|p| match p {
            city::Part::Box { b, .. } => {
                meets(Vec3::new(b[0], b[1], b[2]), Vec3::new(b[3], b[4], b[5]))
            }
            _ => false,
        }) {
            return false;
        }
        // (and the billboard, D-126, whose body is made at the first step after this is chosen:
        // each of its shapes by the box round it)
        !self.billboard.iter().any(|t| {
            t.shapes.iter().any(|sh| {
                let m = glam::Mat3::from_quat(sh.rot);
                let reach = Vec3::new(
                    m.x_axis.x.abs() * sh.half.x
                        + m.y_axis.x.abs() * sh.half.y
                        + m.z_axis.x.abs() * sh.half.z,
                    m.x_axis.y.abs() * sh.half.x
                        + m.y_axis.y.abs() * sh.half.y
                        + m.z_axis.y.abs() * sh.half.z,
                    m.x_axis.z.abs() * sh.half.x
                        + m.y_axis.z.abs() * sh.half.y
                        + m.z_axis.z.abs() * sh.half.z,
                );
                meets(sh.centre - reach, sh.centre + reach)
            })
        })
    }

    /// The switch's solid and its drawn parts, made at the first step after everything else
    /// (every body made before it is made as it was), and its lever, down.
    pub(crate) fn make_sun_switch(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // (`PLAY_NO_SUN=1` leaves the switch's solid out, for comparing a scene whose dice it turns:
        // the refuge's lobby zombie, D-125)
        if std::env::var_os("PLAY_NO_SUN").is_some() {
            return Ok(());
        }
        let Some(sw) = self.sun.as_ref() else {
            return Ok(());
        };
        if sw.body.is_some() {
            return Ok(());
        }
        let (body, obj, lever) = self.build_switch(sw.at, sw.pieces())?;
        if let Some(sw) = self.sun.as_mut() {
            sw.body = Some(body);
            sw.obj = Some(obj);
            sw.lever = Some(lever);
        }
        self.pose_lever();
        Ok(())
    }

    /// A switch's solid at `at` from its `pieces`, drawn, and its lever (an object posed by hand):
    /// its body, its object and its lever's (the sun switch's, D-125; the race track's, D-136).
    pub(crate) fn build_switch(
        &mut self,
        at: Vec3,
        pieces: Vec<(Vec3, Vec3, &'static str)>,
    ) -> Result<(BodyId, usize, usize), Box<dyn std::error::Error>> {
        let shapes: Vec<Shape> = pieces
            .iter()
            .map(|(_, half, _)| Shape::new_box((*half).into()))
            .collect::<Result<_, _>>()?;
        let children: Vec<oxijolt::CompoundChild> = pieces
            .iter()
            .zip(&shapes)
            .map(|((mid, _, _), shape)| oxijolt::CompoundChild {
                shape,
                position: (*mid).into(),
                rotation: Quat::IDENTITY.into(),
                user_data: 0,
            })
            .collect();
        let body = self.world.create_body(
            &Shape::new_compound(&children)?,
            &BodySettings::new_static().position(v3(at)).friction(0.8),
        )?;
        let vis: Vec<Vis> = pieces
            .iter()
            .map(|(mid, half, slot)| Vis {
                kind: "box",
                dims: (*half).into(),
                at: *mid,
                rot: Quat::IDENTITY,
                colour: json!({"s": slot}),
            })
            .collect();
        let obj = self.add_obj(Some(body), None, vis);
        // the lever: its arm from the pivot, a knob at its end
        let lever = self.add_obj(
            None,
            None,
            vec![
                Vis {
                    kind: "box",
                    dims: [LEVER[1], LEVER[0], LEVER[1]],
                    at: Vec3::Y * LEVER[0],
                    rot: Quat::IDENTITY,
                    colour: json!({"s": "metal"}),
                },
                Vis {
                    kind: "box",
                    dims: [LEVER[2]; 3],
                    at: Vec3::Y * (2.0 * LEVER[0] + LEVER[2] * 0.6),
                    rot: Quat::IDENTITY,
                    colour: json!({"s": "mcred"}),
                },
            ],
        );
        Ok((body, obj, lever))
    }

    /// The lever posed as the switch is set.
    fn pose_lever(&mut self) {
        let Some(sw) = self.sun.as_ref() else {
            return;
        };
        let pose = sw.lever_pose(sw.on_at.is_some());
        if let Some(l) = sw.lever {
            self.objs[l].fixed = Some(pose);
        }
    }

    /// How long the sun has left, s (0: night).
    pub(crate) fn sun_left(&self) -> f32 {
        let Some(t0) = self.sun.as_ref().and_then(|s| s.on_at) else {
            return 0.0;
        };
        let secs = self.settings.get(settings::K::SunSecs);
        (secs - self.tick.saturating_sub(t0) as f32 * DT).max(0.0)
    }

    /// E on the switch by player `k`: the sun on, or off again while it is up. An event either way
    /// (`sun`: `on`, `by`), and the sky sent again.
    pub(crate) fn flip_sun(&mut self, k: usize) {
        let Some(sw) = self.sun.as_mut() else {
            return;
        };
        let on = sw.on_at.is_none();
        sw.on_at = on.then_some(self.tick);
        let at = sw.pivot();
        let id = self.players[k].id;
        self.pose_lever();
        self.settings.sky_due = true;
        self.event("sun", at, json!({"on": on, "by": id}));
    }

    /// Once a tick: the sun's time up, it sets (an event with nobody's name, the sky sent again).
    pub(crate) fn sun_tick(&mut self) {
        let Some(sw) = self.sun.as_ref() else {
            return;
        };
        if sw.on_at.is_none() || self.sun_left() > 0.0 {
            return;
        }
        let at = sw.pivot();
        if let Some(sw) = self.sun.as_mut() {
            sw.on_at = None;
        }
        self.pose_lever();
        self.settings.sky_due = true;
        self.event("sun", at, json!({"on": false, "set": true}));
    }

    /// For the snapshot: the sun's seconds left, tenths (0 none), two bytes after the players'
    /// block (the sections past the sheets are found from the snapshot's end by their lengths,
    /// so nothing is added there).
    pub(crate) fn sun_sent(&self) -> Vec<u8> {
        let tenths = (self.sun_left() * 10.0).round().clamp(0.0, 65535.0) as u16;
        tenths.to_le_bytes().to_vec()
    }
}
