//! One wand (D-169). The owner, 2026-11-14: "it's just one wand for all spells, if you lose your
//! wand (sword boomerang throw) you lose it for all the other spell stuff / you should spawn with no
//! wand / but there should be a vending machine by the hospital where you get a free wand".
//!
//! - **Held or not** (`Player::has_wand`). The number keys pick the wand's power (D-22: "the wand's
//!   power follows the slot"), but only in a hand that holds it: without it 2 to 5 do nothing and
//!   nothing is drawn in the hand; 1 (hands and guns) is as it was. Joiners and the dead starting
//!   again hold none. Riding in a car keeps it.
//! - **The machine** (`Machine`, made at the end of the first step): a vending machine against the
//!   hospital's front wall, its back to the wall `FROM_DOORS` m south of the doors, under the
//!   canopy, where the dead come out. E on its button (the glow on it) drops a wand into its tray
//!   for one who holds none: a real small body that falls onto the tray's floor, picked up with E
//!   as anything lying is (looking anywhere into the tray will do). One who holds a wand, or whose
//!   last one from it still lies unpicked, or who had one less than `VEND_GAP` ago, gets a buzz.
//! - **Loose wands** (`Loose`): a thrown sword that does not make it back (a wall, a car, spent past
//!   you, flown too long, its thrower gone) is the wand itself lying where it stopped; the dead drop
//!   theirs where their body falls. Anyone holding none picks one up with E, and it is drawn in the
//!   new holder's colour; one holding a wand cannot take a second. Past `LOOSE_MOST` lying at once
//!   the oldest nobody has in hand goes, and one left `LOOSE_LIES` untouched goes (D-159: anything
//!   a player can make is capped).

use super::*;

/// The machine's place: its middle this far along the hospital's front from the doors' middle,
/// toward the south (the left, facing the doors from outside), its back a centimetre off the
/// wall.
pub(crate) const FROM_DOORS: f32 = 3.1;
const OFF_WALL: f32 = 0.01;
/// Its cabinet: half its width (along the wall), its depth, its height (m); the crown over it.
const HALF_W: f32 = 0.5;
const DEPTH: f32 = 0.8;
const HEIGHT: f32 = 1.95;
const CROWN: f32 = 0.18;
/// The tray's mouth in its front, low (the machine's frame: x to its right as you face it, y up,
/// z out of its front, 0 at its face): x0, y0 (its floor), x1, y1, and how deep.
const TRAY: [f32; 5] = [-0.3, 0.22, 0.3, 0.5, 0.3];
/// The button: its middle on the face (x, y), half its side.
const BUTTON: [f32; 3] = [0.33, 1.15, 0.065];
/// The display window (x0, y0, x1, y1).
const WINDOW: [f32; 4] = [-0.42, 0.75, 0.16, 1.75];

/// A loose wand's body: half its size each way (its crystal toward +z), its mass (kg).
pub(crate) const WAND_HALF: [f32; 3] = [0.03, 0.03, 0.2];
pub(crate) const WAND_MASS: f32 = 0.8;
/// How big the page draws the wand model for that body (the model in the hand is 0.33 m).
const WAND_SCALE: f32 = 1.25;
/// Loose wands at once (D-159), and how long one lies untouched before it goes (ticks, 5 min).
pub(crate) const LOOSE_MOST: usize = 12;
pub(crate) const LOOSE_LIES: u64 = 5 * 60 * 60;
/// One wand from the machine a player every this many ticks at most (2 s).
pub(crate) const VEND_GAP: u64 = 120;

/// The vending machine by the hospital.
pub(crate) struct Machine {
    pub(crate) body: BodyId,
    pub(crate) obj: usize,
    /// The middle of its face at the floor, and its turn (its local +z out of its face).
    pub(crate) at: Vec3,
    pub(crate) turn: Quat,
}

impl Machine {
    /// A point in its frame, in the world's.
    pub(crate) fn world(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.at + self.turn * Vec3::new(x, y, z)
    }

    /// Its button's middle, a little proud of the face.
    pub(crate) fn button(&self) -> Vec3 {
        self.world(BUTTON[0], BUTTON[1], 0.03)
    }

    /// The button as E looks at it: a box round it.
    pub(crate) fn button_form(&self) -> usable::Form {
        usable::Form::Block(self.button(), self.turn, Vec3::new(0.12, 0.12, 0.06))
    }

    /// The tray's room (middle, turn, half sizes): its mouth to its back, its floor to its top.
    pub(crate) fn tray(&self) -> (Vec3, Quat, Vec3) {
        let [x0, y0, x1, y1, d] = TRAY;
        let mid = self.world((x0 + x1) / 2.0, (y0 + y1) / 2.0, -d / 2.0);
        (
            mid,
            self.turn,
            Vec3::new((x1 - x0) / 2.0, (y1 - y0) / 2.0, d / 2.0),
        )
    }

    /// Whether `p` is in its tray (a few centimetres of slack out of its mouth).
    pub(crate) fn in_tray(&self, p: Vec3) -> bool {
        let (mid, turn, half) = self.tray();
        let l = turn.inverse() * (p - mid);
        l.x.abs() <= half.x && l.y.abs() <= half.y + 0.05 && l.z.abs() <= half.z + 0.05
    }
}

/// A wand lying in the world: its object and body, the tick it last lay untouched, whose it was
/// last (none: the machine's), why it lies there, and for whom the machine dropped it while it is
/// still to be picked up.
pub(crate) struct Loose {
    pub(crate) obj: usize,
    pub(crate) body: BodyId,
    pub(crate) since: u64,
    pub(crate) by: Option<u32>,
    pub(crate) why: &'static str,
    pub(crate) vend: Option<u32>,
}

/// The wand's power on a number key (D-22).
pub(crate) fn tool_of(slot: u8) -> Option<Tool> {
    match slot {
        2 => Some(Tool::Sword),
        3 => Some(Tool::Beam),
        4 => Some(Tool::Contraption),
        5 => Some(Tool::Connect),
        6 => Some(Tool::Spell),
        _ => None,
    }
}

/// The number key of a power.
pub(crate) fn slot_of(t: Tool) -> u8 {
    match t {
        Tool::Sword => 2,
        Tool::Beam => 3,
        Tool::Contraption => 4,
        Tool::Connect => 5,
        Tool::Spell => 6,
    }
}

impl Player {
    /// The wand's power in their hand as the others see it: none without the wand, and none but
    /// the sword's empty hand while it is thrown and not back (it is the one wand).
    pub(crate) fn wand_in_hand(&self) -> Option<Tool> {
        match self.wand {
            Some(t) if self.has_wand && (!self.sword_away || t == Tool::Sword) => Some(t),
            _ => None,
        }
    }

    /// Whether they may take a wand: on foot, holding none, none of theirs in flight.
    pub(crate) fn wandless(&self) -> bool {
        !self.has_wand && !self.sword_away
    }
}

impl Game {
    /// The vending machine against the hospital's front wall south of its doors, a static body
    /// of solid pieces round its tray, drawn in the retro-future look (D-144): an indigo cabinet,
    /// chrome trim, cyan neon up its edges, a smoked window onto rows of wands, a lit button, WANDS
    /// on its crown. Made at the end of the first step, after every other body (none moves).
    pub(crate) fn make_vending(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let Some(h) = self.city.hospital.as_ref() else {
            return Ok(());
        };
        let f = h.facing;
        let doors = Vec3::from(h.doors);
        // (out of the doors, and to the right of one facing them from outside)
        let out = Vec3::new(-f.sin(), 0.0, -f.cos());
        let across = Vec3::new(-f.cos(), 0.0, f.sin());
        let turn = Quat::from_rotation_y(f + std::f32::consts::PI);
        let foot = doors - across * FROM_DOORS + out * (DEPTH + OFF_WALL);
        let floor = self.floor_at(foot.x, foot.z, 1.2);
        let at = foot.with_y(floor);
        // the solid pieces (x0, y0, z0, x1, y1, z1 in its frame)
        let [tx0, ty0, tx1, ty1, td] = TRAY;
        let solid: [[f32; 6]; 7] = [
            [-HALF_W, 0.0, -DEPTH, HALF_W, ty0, 0.0],
            [-HALF_W, ty1, -DEPTH, HALF_W, HEIGHT, 0.0],
            [-HALF_W, ty0, -DEPTH, HALF_W, ty1, -td],
            [-HALF_W, ty0, -td, tx0, ty1, 0.0],
            [tx1, ty0, -td, HALF_W, ty1, 0.0],
            [tx0, ty0, -0.03, tx1, ty0 + 0.04, 0.0],
            [
                -HALF_W - 0.03,
                HEIGHT,
                -DEPTH,
                HALF_W + 0.03,
                HEIGHT + CROWN,
                0.06,
            ],
        ];
        let mid = |b: &[f32; 6]| Vec3::new(b[0] + b[3], b[1] + b[4], b[2] + b[5]) / 2.0;
        let half = |b: &[f32; 6]| Vec3::new(b[3] - b[0], b[4] - b[1], b[5] - b[2]) / 2.0;
        let shapes: Vec<Shape> = solid
            .iter()
            .map(|b| Shape::new_box(half(b).into()))
            .collect::<Result<_, _>>()?;
        let children: Vec<oxijolt::CompoundChild> = solid
            .iter()
            .zip(&shapes)
            .map(|(b, shape)| oxijolt::CompoundChild {
                shape,
                position: mid(b).into(),
                rotation: Quat::IDENTITY.into(),
                user_data: 0,
            })
            .collect();
        let body = self.world.create_body(
            &Shape::new_compound(&children)?,
            &BodySettings::new_static()
                .position(v3(at))
                .rotation(turn.into())
                .friction(0.7),
        )?;
        let vis = machine_look(self.nearest_light(at + turn * Vec3::new(0.0, 2.0, 1.0)));
        let obj = self.add_obj(Some(body), None, vis);
        self.objs[obj].mat = "metal";
        self.machine = Some(Machine {
            body,
            obj,
            at,
            turn,
        });
        Ok(())
    }

    /// The index of the town's light nearest `p` within 12 m (a sign on the machine is lit while
    /// it is), if any.
    fn nearest_light(&self, p: Vec3) -> Option<usize> {
        self.city
            .lights
            .iter()
            .enumerate()
            .map(|(i, l)| (i, Vec3::new(l.x, l.y, l.z).distance(p)))
            .filter(|&(_, d)| d < 12.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Player `k` now holds the wand: its power the one their number key picks.
    pub(crate) fn hold_wand(&mut self, k: usize) {
        let p = &mut self.players[k];
        p.has_wand = true;
        p.sword_away = false;
        p.wand = tool_of(p.slot);
        self.tell_wand(k);
    }

    /// Player `k`'s page told whether they hold the wand (its reminder says where one is).
    fn tell_wand(&self, k: usize) {
        let p = &self.players[k];
        let msg = json!({"t": "wand", "has": p.has_wand}).to_string();
        let _ = p.tx.send(Out::Text(msg));
    }

    /// Whatever the wand was doing let go: a carry, a selection's end, the grab, its current, its
    /// line and its eraser (a change of power, or the wand gone).
    pub(crate) fn wand_let_go(&mut self, k: usize) {
        let p = &mut self.players[k];
        p.first_end = None;
        p.carry = None;
        p.held = None;
        p.released = None;
        p.grip = None;
        p.let_go = None;
        p.line = None;
        p.rigid = false;
        p.reload_at = 0;
        p.arms.pump_at = 0;
        p.arms.loading = false;
        p.ext = 0.0;
        p.blade = None;
        // (the wand's grab and its eraser let go, D-95)
        p.hand.down = None;
        p.hand.erase_from = None;
        if let Some(s) = p.hand.shock.take() {
            self.shock_off(k, s);
        }
    }

    /// Player `k` no longer holds the wand (lost, or dropped dying): no power on any key.
    pub(crate) fn lose_wand(&mut self, k: usize) {
        let (had, held) = (self.players[k].wand.is_some(), self.players[k].has_wand);
        self.players[k].has_wand = false;
        self.players[k].wand = None;
        if had {
            self.wand_let_go(k);
        }
        if held {
            self.tell_wand(k);
        }
    }

    /// A wand lying at `at` turned `rot` (its crystal along its +z), moving as given; whose it was
    /// (`by`), why, and for whom the machine dropped it. Past `LOOSE_MOST` the oldest nobody has
    /// in hand goes first; the index in `loose`, or none (the cap could not make room).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn lay_wand(
        &mut self,
        at: Vec3,
        rot: Quat,
        vel: Vec3,
        spin: Vec3,
        by: Option<u32>,
        why: &'static str,
        vend: Option<u32>,
    ) -> Option<usize> {
        if self.loose.len() >= LOOSE_MOST {
            let held = self.bodies_in_hand();
            match self
                .loose
                .iter()
                .position(|w| held.binary_search(&w.body).is_err())
            {
                Some(i) => self.wand_gone(i, "cap"),
                // (a vend is refused; a wand lost or dropped is laid all the same: it was held,
                // so the wands there are stay bounded by the players)
                None if vend.is_some() => return None,
                None => {}
            }
        }
        let shape = Shape::new_box(Vec3::from(WAND_HALF).into()).ok()?;
        let body = self
            .world
            .create_body(
                &shape,
                &BodySettings::new_dynamic()
                    .position(v3(at))
                    .rotation(rot.into())
                    .linear_velocity(vel.into())
                    .angular_velocity(spin.into())
                    .mass(WAND_MASS)
                    .friction(0.8)
                    .motion_quality(MotionQuality::LinearCast),
            )
            .ok()?;
        let obj = self.add_obj(
            Some(body),
            None,
            vec![Vis {
                kind: "box",
                dims: WAND_HALF,
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"wand": true, "scale": WAND_SCALE}),
            }],
        );
        self.objs[obj].mat = "metal";
        self.loose.push(Loose {
            obj,
            body,
            since: self.tick,
            by,
            why,
            vend,
        });
        self.event(
            "wand_drop",
            at,
            json!({"by": by, "obj": obj, "why": why, "vend": vend.is_some()}),
        );
        Some(self.loose.len() - 1)
    }

    /// Loose wand `i` taken out of the world (left long, past the cap, fallen out of it).
    pub(crate) fn wand_gone(&mut self, i: usize, why: &str) {
        let w = self.loose.remove(i);
        let at = self.body_at(w.body);
        self.remove_obj(w.obj);
        self.event("wand_gone", at, json!({"why": why}));
        println!("play: a loose wand went ({why})");
    }

    /// E looking at loose wand `i` (`usable`, D-115): in player `k`'s hand, if they hold none.
    pub(crate) fn take_wand(&mut self, k: usize, i: usize) {
        if i >= self.loose.len() || !self.players[k].wandless() {
            return;
        }
        let id = self.players[k].id;
        let w = self.loose.remove(i);
        let at = self.body_at(w.body);
        self.remove_obj(w.obj);
        self.hold_wand(k);
        self.event("wand_take", at, json!({"by": id}));
        println!("play: player {id} picked up a wand ({})", w.why);
    }

    /// E on the machine's button by player `k`: a wand into its tray if they hold none (and none
    /// it dropped for them still lies there, and their last was `VEND_GAP` ago); else a buzz.
    pub(crate) fn vend(&mut self, k: usize) {
        let Some(m) = self.machine.as_ref() else {
            return;
        };
        let (button, turn) = (m.button(), m.turn);
        let drop_at = m.world(0.0, TRAY[1] + 0.16, -TRAY[4] / 2.0);
        let id = self.players[k].id;
        let p = &self.players[k];
        let waiting = self.loose.iter().any(|w| w.vend == Some(id));
        let soon = p.vended_at.is_some_and(|t| self.tick < t + VEND_GAP);
        let why = if !p.wandless() {
            Some("held")
        } else if waiting {
            Some("waiting")
        } else if soon {
            Some("soon")
        } else {
            None
        };
        if let Some(why) = why {
            self.event("vend_buzz", button, json!({"by": id, "why": why}));
            return;
        }
        // (across the tray, its crystal to the button's side, tipped a little as it falls)
        let rot =
            turn * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_x(0.15);
        if self
            .lay_wand(
                drop_at,
                rot,
                Vec3::new(0.0, -0.6, 0.0),
                Vec3::ZERO,
                None,
                "vend",
                Some(id),
            )
            .is_none()
        {
            self.event("vend_buzz", button, json!({"by": id, "why": "full"}));
            return;
        }
        self.players[k].vended_at = Some(self.tick);
        self.event(
            "vend",
            button,
            json!({"by": id, "tray": [drop_at.x, drop_at.y, drop_at.z]}),
        );
        println!("play: the machine dropped a wand for player {id}");
    }

    /// Player `k` dies on foot at `feet`: the wand in their hand falls beside their body (one
    /// thrown and in flight falls where it is, `sword_tick`), and they hold none.
    pub(crate) fn drop_wand(&mut self, k: usize, feet: Vec3) {
        let p = &self.players[k];
        let id = p.id;
        if p.has_wand && !p.sword_away {
            let yaw = p.input.yaw;
            let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
            let rot = Quat::from_rotation_y(yaw + 1.1);
            self.lay_wand(
                feet + right * 0.35 + Vec3::Y * 0.3,
                rot,
                Vec3::ZERO,
                Vec3::ZERO,
                Some(id),
                "died",
                None,
            );
        }
        self.lose_wand(k);
    }

    /// Thrown sword `t` went out and fell (`throw::Flight::Down`): it is the wand, lying where it
    /// stopped, and its thrower holds none.
    pub(crate) fn sword_lost(&mut self, t: throw::Thrown) {
        let (at, rot) = pose(&self.world, t.body).unwrap_or((t.start, Quat::IDENTITY));
        let (vel, spin) = self
            .world
            .body(t.body)
            .map_or((Vec3::ZERO, Vec3::ZERO), |b| {
                (
                    Vec3::from(b.linear_velocity()),
                    Vec3::from(b.angular_velocity()),
                )
            });
        self.remove_obj(t.obj);
        // (the hilt's +y is its blade's way: the wand's crystal end)
        let rot = rot * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        if let Some(k) = self.players.iter().position(|p| p.id == t.by)
            && self.players[k].sword_away
        {
            self.players[k].sword_away = false;
            self.lose_wand(k);
        }
        self.lay_wand(at, rot, vel, spin * 0.3, Some(t.by), t.why, None);
    }

    /// Each tick: loose wands gone from the world forgotten; their clocks started again while in
    /// someone's hands or grab; one left `LOOSE_LIES` untouched, or fallen out of the world, goes;
    /// the machine's mark on one picked up or gone cleared with it.
    pub(crate) fn tend_wands(&mut self) {
        if self.loose.is_empty() {
            return;
        }
        let tick = self.tick;
        let world = &self.world;
        self.loose.retain(|w| world.body(w.body).is_ok());
        if tick % tidy::EVERY != 0 {
            return;
        }
        let held = self.bodies_in_hand();
        let mut i = 0;
        while i < self.loose.len() {
            let w = &mut self.loose[i];
            if held.binary_search(&w.body).is_ok() {
                w.since = tick;
            }
            let (since, body) = (w.since, w.body);
            if tick >= since + LOOSE_LIES {
                self.wand_gone(i, "left");
            } else if self.body_at(body).y < -20.0 {
                self.wand_gone(i, "fell");
            } else {
                i += 1;
            }
        }
    }

    /// The loose wands' bodies (the eraser and the race's clearing leave them, as guns lying).
    pub(crate) fn loose_bodies(&self) -> impl Iterator<Item = BodyId> + '_ {
        self.loose.iter().map(|w| w.body)
    }

    /// For pictures and scenes, `PLAY_WAND=1`: every joiner holds a wand, as `PLAY_GUNS` gives
    /// them guns.
    pub(crate) fn test_wand(&mut self, k: usize) {
        if std::env::var("PLAY_WAND").is_ok_and(|v| v == "1") {
            self.hold_wand(k);
        }
    }

    /// Tests and pictures (the webs' demo player, D-184): player `k` holds the wand, its power `t`
    /// picked (as the machine and E give it).
    pub(crate) fn give_wand(&mut self, k: usize, t: Tool) {
        self.players[k].slot = slot_of(t);
        self.hold_wand(k);
    }
}

/// What the machine looks like: its parts in its frame (x to its right, y up, z out of its face),
/// the sign on its crown lit with the town's light `light`.
fn machine_look(light: Option<usize>) -> Vec<Vis> {
    let mut v: Vec<Vis> = Vec::new();
    #[allow(clippy::too_many_arguments)]
    fn piece(x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32, colour: Value) -> Vis {
        Vis {
            kind: "box",
            dims: [(x1 - x0) / 2.0, (y1 - y0) / 2.0, (z1 - z0) / 2.0],
            at: Vec3::new(x0 + x1, y0 + y1, z0 + z1) / 2.0,
            rot: Quat::IDENTITY,
            colour,
        }
    }
    macro_rules! b {
        ($($a:expr),* $(,)?) => {
            v.push(piece($($a),*))
        };
    }
    let body = || json!({"hex": "#2b2552"});
    let dark = || json!({"hex": "#15112a"});
    let chrome = || json!({"hex": "#c9d2de"});
    let [tx0, ty0, tx1, ty1, td] = TRAY;
    let [wx0, wy0, wx1, wy1] = WINDOW;
    let back = -0.14;
    // the cabinet: its base, its back over the tray, the tray's sides, the block behind the window,
    // the frame round the window and the panel beside it
    b!(-HALF_W, 0.0, -DEPTH, HALF_W, ty0, 0.0, body());
    b!(-HALF_W, ty0, -DEPTH, HALF_W, ty1, -td, body());
    b!(-HALF_W, ty0, -td, tx0, ty1, 0.0, body());
    b!(tx1, ty0, -td, HALF_W, ty1, 0.0, body());
    b!(-HALF_W, ty1, -DEPTH, HALF_W, HEIGHT, back, body());
    b!(-HALF_W, ty1, back, wx0, HEIGHT, 0.0, body());
    b!(wx1, ty1, back, HALF_W, HEIGHT, 0.0, body());
    b!(wx0, ty1, back, wx1, wy0, 0.0, body());
    b!(wx0, wy1, back, wx1, HEIGHT, 0.0, body());
    // the crown, darker, over the face; WANDS on it in pink neon
    b!(
        -HALF_W - 0.03,
        HEIGHT,
        -DEPTH,
        HALF_W + 0.03,
        HEIGHT + CROWN,
        0.06,
        dark()
    );
    b!(
        -HALF_W - 0.03,
        HEIGHT - 0.02,
        0.0,
        HALF_W + 0.03,
        HEIGHT,
        0.062,
        chrome()
    );
    let sign = |text: &str, colour: &str, w: f32, h: f32| {
        json!({"sign": {"text": text, "color": colour, "state": "lit", "w": w, "h": h, "ch": 0, "sub": ""},
               "lights": light.into_iter().collect::<Vec<_>>()})
    };
    v.push(Vis {
        kind: "box",
        dims: [0.42, 0.075, 0.0],
        at: Vec3::new(0.0, HEIGHT + CROWN / 2.0, 0.064),
        rot: Quat::IDENTITY,
        colour: sign("WANDS", "#ff3fd0", 0.84, 0.15),
    });
    // the window: its dark back, three chrome shelves, four wands on each, their crystals lit in
    // the neon colours, and smoked glass over them
    b!(wx0, wy0, back, wx1, wy1, back + 0.01, dark());
    let tips = ["#3ff0ff", "#ff3fd0", "#9dff3f", "#ffb43f", "#b07bff"];
    for (row, y) in [0.96f32, 1.26, 1.56].into_iter().enumerate() {
        b!(wx0, y - 0.012, back, wx1, y, -0.015, chrome());
        for n in 0..4 {
            let x = wx0 + 0.09 + n as f32 * (wx1 - wx0 - 0.18) / 3.0;
            b!(
                x - 0.012,
                y,
                -0.12,
                x + 0.012,
                y + 0.024,
                -0.035,
                json!({"hex": "#2a2833"})
            );
            let c = tips[(row * 4 + n) % tips.len()];
            b!(
                x - 0.016,
                y + 0.002,
                -0.035,
                x + 0.016,
                y + 0.034,
                -0.02,
                json!({"glow": c})
            );
        }
    }
    b!(
        wx0,
        wy0,
        -0.012,
        wx1,
        wy1,
        -0.004,
        json!({"glass": "tinted"})
    );
    // the panel: a small green screen, FREE over the button, the button lit in a chrome bezel
    b!(
        0.21,
        1.47,
        0.0,
        0.45,
        1.62,
        0.012,
        json!({"glow": "#3ff0a8"})
    );
    v.push(Vis {
        kind: "box",
        dims: [0.13, 0.045, 0.0],
        at: Vec3::new(BUTTON[0], 1.34, 0.016),
        rot: Quat::IDENTITY,
        colour: sign("FREE", "#39ff14", 0.26, 0.09),
    });
    let [bx, by, bh] = BUTTON;
    b!(
        bx - bh - 0.02,
        by - bh - 0.02,
        0.0,
        bx + bh + 0.02,
        by + bh + 0.02,
        0.01,
        chrome()
    );
    b!(
        bx - bh,
        by - bh,
        0.01,
        bx + bh,
        by + bh,
        0.03,
        json!({"glow": "#ff3fd0"})
    );
    // the tray's chrome mouth and its lip, its floor dark
    b!(
        tx0 - 0.02,
        ty1,
        0.0,
        tx1 + 0.02,
        ty1 + 0.025,
        0.012,
        chrome()
    );
    b!(tx0 - 0.02, ty0, 0.0, tx0, ty1, 0.012, chrome());
    b!(tx1, ty0, 0.0, tx1 + 0.02, ty1, 0.012, chrome());
    b!(tx0, ty0, -0.03, tx1, ty0 + 0.04, 0.0, chrome());
    b!(tx0, ty0, -td, tx1, ty0 + 0.004, -0.03, dark());
    // cyan neon up both front edges, a pink line under the crown
    b!(
        -HALF_W,
        0.24,
        0.0,
        -HALF_W + 0.028,
        HEIGHT - 0.04,
        0.012,
        json!({"glow": "#3ff0ff"})
    );
    b!(
        HALF_W - 0.028,
        0.24,
        0.0,
        HALF_W,
        HEIGHT - 0.04,
        0.012,
        json!({"glow": "#3ff0ff"})
    );
    b!(
        -HALF_W,
        0.0,
        0.0,
        HALF_W,
        0.025,
        0.012,
        json!({"glow": "#ff3fd0"})
    );
    // and a soft glow before it at night
    v.push(Vis {
        kind: "box",
        dims: [0.0; 3],
        at: Vec3::ZERO,
        rot: Quat::IDENTITY,
        colour: json!({"halos": [[0.0, 1.2, 0.35, 1.6, 0.9, 0.35, 0.95, 0], [0.0, 2.04, 0.2, 0.9, 1.0, 0.3, 0.85, 0]], "lights": []}),
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wand::tests as wt;
    use std::sync::mpsc;

    /// A game with `n` players on foot, none holding a wand, its first step taken (the machine
    /// made).
    fn game(n: usize) -> Game {
        let mut g = Game::new(1987, &repo_root()).expect("a game");
        for _ in 0..n {
            let (tx, rx) = mpsc::channel();
            std::mem::forget(rx);
            g.join(tx);
        }
        g.step();
        g
    }

    /// The open spot south of the car lot the wand's tests use (`wand::tests::world_of`), on its
    /// floor.
    fn open_spot(g: &Game) -> Vec3 {
        let spot = Vec3::new(-15.0, 0.0, 10.0);
        spot.with_y(g.floor_at(spot.x, spot.z, 2.0))
    }

    /// Player `k` presses E looking at `at`.
    fn e_at(g: &mut Game, k: usize, at: Vec3) {
        g.look_at(k, at);
        g.step();
        g.players[k].input.act += 1;
        g.step();
    }

    /// What the others see in player `k`'s hand (the snapshot's code: 0 nothing, 1 the gravity
    /// wand, 2 the sword).
    fn seen(g: &Game, k: usize) -> u8 {
        let p = &g.players[k];
        arms::held_code(p.slot, p.gun, p.wand_in_hand())
    }

    /// Whether player 0's gravity grab takes a crate 5 m ahead of them at the open spot (let go
    /// after).
    fn grabs_a_crate(g: &mut Game) -> bool {
        let floor = open_spot(g);
        wt::put(g, 0, floor);
        let c = wt::crate_at(g, floor + Vec3::new(0.0, 0.0, -5.0));
        let mid = g.body_at(c);
        wt::aim(g, mid);
        wt::grab(g);
        for _ in 0..20 {
            g.step();
        }
        let took = g.players[0].held == Some(c) || g.players[0].rigid;
        let moved = g.body_at(c).distance(mid);
        g.players[0].input.grab = false;
        for _ in 0..30 {
            g.step();
        }
        println!("WAND grab on 3: held {took}, the crate moved {moved:.3} m while held");
        took
    }

    /// D-169: a joiner holds no wand: 3 picked, the grab takes nothing and nothing is in their hand
    /// for the others. E on the machine's button drops a wand into its tray, E on it there puts it
    /// in their hand, and the grab works; a second E on the button gives nothing but a buzz.
    #[test]
    fn a_joiner_has_no_wand_until_the_machine_gives_one() {
        let mut g = game(1);
        let id = g.players[0].id;
        assert!(
            !g.players[0].has_wand && g.players[0].wand.is_none(),
            "a joiner holds none"
        );
        g.players[0].input.slot = 3;
        let without = grabs_a_crate(&mut g);
        let seen_without = seen(&g, 0);
        // to the machine, a metre before its face
        let (front, button, tray) = {
            let m = g.machine.as_ref().expect("the machine by the hospital");
            (m.world(0.0, 0.0, 1.0), m.button(), m.tray().0)
        };
        let floor = front.with_y(g.floor_at(front.x, front.z, 1.0));
        wt::put(&mut g, 0, floor);
        g.events.clear();
        e_at(&mut g, 0, button);
        let dropped = g.loose.iter().position(|w| w.vend == Some(id));
        for _ in 0..60 {
            g.step();
        }
        let lies = dropped.map(|i| g.body_at(g.loose[i].body));
        let in_tray = lies.is_some_and(|p| g.machine.as_ref().unwrap().in_tray(p));
        // (E at the button again while it lies there: nothing more)
        e_at(&mut g, 0, button);
        let waiting = g.loose.len();
        // E looking into the tray
        g.look_at(0, tray);
        g.step();
        let looked = g.usable(0);
        e_at(&mut g, 0, tray);
        let has = g.players[0].has_wand;
        let left = g.loose.len();
        // a second E on the button: a buzz, nothing dropped
        for _ in 0..VEND_GAP {
            g.step();
        }
        g.events.clear();
        e_at(&mut g, 0, button);
        let buzz = g.events.iter().any(|e| e["k"] == "vend_buzz");
        let more = g.loose.len();
        let with = grabs_a_crate(&mut g);
        let seen_with = seen(&g, 0);
        println!(
            "WAND a joiner: has {} on 3, the grab took {without}, others see code {seen_without}; at the machine E dropped one {}, lying in the tray {in_tray} at {lies:?}; E again: {waiting} lying; looked into the tray {looked:?}; E there: holds {has}, {left} lying; E on the button again: buzz {buzz}, {more} lying; the grab took {with}, others see code {seen_with}",
            false,
            dropped.is_some(),
        );
        assert!(!without && seen_without == 0, "no wand: 3 does nothing");
        assert!(
            dropped.is_some() && in_tray,
            "the machine drops a wand into its tray"
        );
        assert_eq!(waiting, 1, "one at a time from the machine");
        assert!(matches!(looked, Some(usable::Use::Wand(_))));
        assert!(has && left == 0, "E in the tray: in hand");
        assert!(buzz && more == 0, "holding one, the machine gives none");
        assert!(with && seen_with == 1, "the gravity wand works once held");
    }

    /// D-169: the sword thrown at a wall falls there, the wand lying loose: its thrower has no
    /// power on any key (the others see nothing in their hand on 3) until E picks it up, and then
    /// the grab works again. Thrown there again, another player holding a wand cannot take it; one
    /// holding none can, and it is theirs (drawn in their colour: the lying wand carries none).
    #[test]
    fn a_lost_wand_leaves_no_powers_and_anyone_without_one_may_take_it() {
        let mut g = game(3);
        let [x0, _, _, z1] = city::generate(1987)
            .outskirts
            .expect("the outskirts")
            .factory;
        let stand = Vec3::new(x0 + 55.0, 0.0, z1 + 7.0);
        let stand = stand.with_y(g.floor_at(stand.x, stand.z, 2.5));
        let throw_at_wall = |g: &mut Game| {
            g.players[0].input.slot = 2;
            wt::put(g, 0, stand);
            g.players[0].input.yaw = 0.0;
            g.players[0].input.pitch = 0.0;
            g.step();
            g.players[0].input.throws += 1;
            for _ in 0..240 {
                g.step();
            }
        };
        g.give_wand(0, crate::Tool::Sword);
        let id = g.players[0].id;
        throw_at_wall(&mut g);
        let lost = g.loose.iter().position(|w| w.by == Some(id));
        let why = lost.map(|i| g.loose[i].why);
        let holds = g.players[0].has_wand;
        g.players[0].input.slot = 3;
        g.step();
        let seen3 = seen(&g, 0);
        let without = grabs_a_crate(&mut g);
        // E on it where it lies
        let at = g.body_at(g.loose[lost.expect("it lies")].body);
        wt::put(&mut g, 0, at + Vec3::new(0.0, 0.0, 1.2));
        e_at(&mut g, 0, at);
        let back = g.players[0].has_wand && g.players[0].wand == Some(Tool::Beam);
        let with = grabs_a_crate(&mut g);
        // thrown there again: player 1 (a wand of their own) cannot take it, player 2 can
        throw_at_wall(&mut g);
        let i = g
            .loose
            .iter()
            .position(|w| w.by == Some(id))
            .expect("lying again");
        let at = g.body_at(g.loose[i].body);
        let colour = g.objs[g.loose[i].obj].parts[0].colour.clone();
        g.give_wand(1, crate::Tool::Beam);
        wt::put(&mut g, 1, at + Vec3::new(0.0, 0.0, 1.2));
        g.look_at(1, at);
        g.step();
        let second = g.usable(1);
        e_at(&mut g, 1, at);
        let still = g.loose.len();
        wt::put(&mut g, 1, at + Vec3::new(6.0, 0.0, 6.0));
        g.players[2].input.slot = 2;
        wt::put(&mut g, 2, at + Vec3::new(0.0, 0.0, 1.2));
        e_at(&mut g, 2, at);
        let theirs = g.players[2].has_wand;
        let seen2 = seen(&g, 2);
        println!(
            "WAND lost: thrown at a wall it fell ({why:?}); holds {holds}, on 3 others see code {seen3}, the grab took {without}; E on it: holds the gravity wand {back}, the grab took {with}. Lying again (drawn {colour}): player 1 with a wand sees {second:?}, E left {still} lying; player 2 with none: holds {theirs}, others see code {seen2} in their hand"
        );
        assert_eq!(why, Some("wall"));
        assert!(!holds && seen3 == 0 && !without, "lost: no power on 3");
        assert!(back && with, "picked up: the powers are back");
        assert!(
            colour.get("who").is_none(),
            "a wand lying is nobody's colour"
        );
        assert!(
            !matches!(second, Some(usable::Use::Wand(_))) && still == 1,
            "one wand each"
        );
        assert!(theirs && seen2 == 2, "anyone without one may take it");
    }

    /// D-169: dying, the wand falls beside the body, a wand lying loose; starting again they hold
    /// none, and it still lies there for anyone.
    #[test]
    fn dying_drops_the_wand_where_the_body_falls() {
        let mut g = game(1);
        g.give_wand(0, crate::Tool::Beam);
        let floor = open_spot(&g);
        wt::put(&mut g, 0, floor);
        let feet = wt::feet(&g, 0);
        g.kill(0, Cause::Other).expect("dead");
        let i = g.loose.iter().position(|w| w.why == "died");
        let holds = g.players[0].has_wand;
        for _ in 0..60 {
            g.step();
        }
        let lies = i.map(|i| g.body_at(g.loose[i].body));
        let off = lies.map(|p| (p - feet).with_y(0.0).length());
        for _ in 0..((DEAD_FOR / DT) as usize + 60) {
            g.step();
        }
        let back = g.players[0].mode == Mode::Walk;
        let holds_again = g.players[0].has_wand;
        let still = g.loose.iter().any(|w| w.why == "died");
        println!(
            "WAND died: a wand lying {off:?} m from the feet (holding {holds}); started again {back}, holding {holds_again}; it still lies there {still}"
        );
        assert!(i.is_some() && off.is_some_and(|d| d < 1.0) && !holds);
        assert!(back && !holds_again && still);
    }

    /// D-169 with D-159: one wand from the machine at a time (a second E while it lies in the tray
    /// buzzes), one every `VEND_GAP` at most; loose wands at most `LOOSE_MOST`, the oldest first to
    /// go; and those left `LOOSE_LIES` untouched go.
    #[test]
    fn the_machine_and_the_loose_wands_are_capped() {
        let mut g = game(1);
        let (front, button, tray) = {
            let m = g.machine.as_ref().unwrap();
            (m.world(0.0, 0.0, 1.0), m.button(), m.tray().0)
        };
        let floor = front.with_y(g.floor_at(front.x, front.z, 1.0));
        wt::put(&mut g, 0, floor);
        let buzzes = |g: &Game| g.events.iter().filter(|e| e["k"] == "vend_buzz").count();
        g.events.clear();
        e_at(&mut g, 0, button);
        for _ in 0..30 {
            g.step();
        }
        e_at(&mut g, 0, button);
        let (one, waiting) = (g.loose.len(), buzzes(&g));
        e_at(&mut g, 0, tray);
        let feet = wt::feet(&g, 0);
        // (dropped at once: the gap holds)
        g.drop_wand(0, feet + Vec3::new(1.5, 0.0, 0.0));
        g.events.clear();
        e_at(&mut g, 0, button);
        let soon = (g.loose.len(), buzzes(&g));
        for _ in 0..VEND_GAP {
            g.step();
        }
        e_at(&mut g, 0, button);
        let later = g.loose.len();
        // laid past the cap: the oldest go first
        let first = g.loose[0].obj;
        for n in 0..(LOOSE_MOST + 6) {
            g.lay_wand(
                feet + Vec3::new(3.0 + 0.3 * n as f32, 0.3, 2.0),
                Quat::IDENTITY,
                Vec3::ZERO,
                Vec3::ZERO,
                None,
                "test",
                None,
            );
        }
        let capped = g.loose.len();
        let first_gone = !g.loose.iter().any(|w| w.obj == first);
        // left long: none goes before its time, all after
        let oldest = g.loose.iter().map(|w| w.since).min().unwrap();
        g.tick = oldest + LOOSE_LIES - 3 * tidy::EVERY;
        for _ in 0..tidy::EVERY {
            g.step();
        }
        let before = g.loose.len();
        for _ in 0..(4 * tidy::EVERY) {
            g.step();
        }
        let after = g.loose.len();
        println!(
            "WAND caps: E twice: {one} lying, {waiting} buzz; dropped and E at once: {soon:?} (lying, buzzes); after the gap: {later} lying; {} laid: {capped} lying, the oldest gone {first_gone}; left long: {before} lying before their time, {after} after",
            LOOSE_MOST + 6
        );
        assert!(one == 1 && waiting == 1);
        assert_eq!(soon, (1, 1));
        assert_eq!(later, 2);
        assert!(capped == LOOSE_MOST && first_gone);
        assert!(before == LOOSE_MOST && after == 0);
    }

    /// D-169: riding in a car keeps the wand.
    #[test]
    fn riding_keeps_the_wand() {
        let mut g = game(1);
        g.give_wand(0, crate::Tool::Beam);
        let slot = g
            .vehs
            .iter()
            .position(|v| v.model == "sedan")
            .expect("a sedan");
        g.enter_running(0, slot).expect("in");
        for _ in 0..30 {
            g.step();
        }
        g.out_by_door(0);
        for _ in 0..30 {
            g.step();
        }
        let out = g.players[0].mode == Mode::Walk;
        println!(
            "WAND riding: out again {out}, holding {}",
            g.players[0].has_wand
        );
        assert!(out && g.players[0].has_wand && g.players[0].wand == Some(Tool::Beam));
    }
}
