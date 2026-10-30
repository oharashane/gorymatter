//! The scenario file: a small world, what happens in it and when, and what must hold. TOML,
//! so a person or a model can write one from the example in `scenarios/README.md`; `check`
//! says everything wrong with a file at once, by field, before anything is simulated.

use std::collections::HashSet;
use std::path::Path;

use serde::Deserialize;

use crate::expr::{Expr, When};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    /// A short name, the page's title.
    pub name: String,
    /// What the scenario is about, a sentence or two.
    #[serde(default)]
    pub about: String,
    /// How long it runs, seconds.
    pub seconds: f32,
    /// A question for the owner. A run whose checks pass ends `review`, not `pass`, until
    /// someone has watched it.
    #[serde(default)]
    pub review: Option<String>,
    /// A flat floor at y = 0 (on unless `floor = false`).
    #[serde(default = "yes")]
    pub floor: bool,
    #[serde(default, rename = "box")]
    pub boxes: Vec<BoxSpec>,
    #[serde(default, rename = "ball")]
    pub balls: Vec<BallSpec>,
    #[serde(default, rename = "body")]
    pub bodies: Vec<BodySpec>,
    #[serde(default, rename = "vehicle")]
    pub vehicles: Vec<VehicleSpec>,
    #[serde(default, rename = "rope")]
    pub ropes: Vec<RopeSpec>,
    #[serde(default, rename = "do")]
    pub actions: Vec<Action>,
    #[serde(default, rename = "expect")]
    pub expects: Vec<Expect>,
    #[serde(default)]
    pub camera: Option<Camera>,
}

fn yes() -> bool {
    true
}

/// A box: `size` is its full extent, metres; `mass` 0 (the default) makes it static.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoxSpec {
    pub id: String,
    pub at: [f32; 3],
    pub size: [f32; 3],
    #[serde(default)]
    pub mass: f32,
    /// Turned about the vertical, degrees.
    #[serde(default)]
    pub turn: f32,
    #[serde(default)]
    pub velocity: [f32; 3],
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BallSpec {
    pub id: String,
    pub at: [f32; 3],
    pub radius: f32,
    #[serde(default)]
    pub mass: f32,
    #[serde(default)]
    pub velocity: [f32; 3],
}

/// A body from `bodies/<model>.gmbd`, standing at `at` facing `heading` (degrees, 0 is +Z,
/// 90 is +X, which is to the left of +Z). `drive` is `limp` (motors off), `stand` (the hand-written standing
/// controller), a policy in `policies/<model>/`, by name, which walks toward `walk`
/// (degrees; the body's heading when left out), or `brain` (`brain`: the model's skills,
/// switched between, starting in `mode`, idle when left out).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodySpec {
    pub id: String,
    pub model: String,
    #[serde(default = "stand")]
    pub drive: String,
    #[serde(default)]
    pub at: [f32; 3],
    #[serde(default)]
    pub heading: f32,
    #[serde(default)]
    pub walk: Option<f32>,
    #[serde(default)]
    pub mode: Option<String>,
}

/// A vehicle from `vehicles/<model>.toml`, on the ground at `at` (the point under its
/// chassis's centre), facing `heading` degrees as a body does. It starts with no input.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VehicleSpec {
    pub id: String,
    pub model: String,
    #[serde(default)]
    pub at: [f32; 3],
    #[serde(default)]
    pub heading: f32,
    /// A bike's rider on it (the default) or not: a bike nobody rides falls over.
    #[serde(default = "yes")]
    pub rider: bool,
}

/// A rope from a point on one thing to a point on another, each in the thing's own frame
/// (`from_at`, `to_at`; a body's is its chest's), or `world` for a fixed point (then the
/// `_at` is in the world). Tied at time 0, `length` long (its span then when left out); it
/// snaps above `breaks` N (never when left out), and its winch pulls at most `pull` N.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RopeSpec {
    pub id: String,
    pub from: String,
    #[serde(default)]
    pub from_at: [f32; 3],
    pub to: String,
    #[serde(default)]
    pub to_at: [f32; 3],
    #[serde(default)]
    pub length: Option<f32>,
    #[serde(default)]
    pub breaks: Option<f32>,
    #[serde(default = "winch_pull")]
    pub pull: f32,
}

fn winch_pull() -> f32 {
    20000.0
}

fn stand() -> String {
    "stand".into()
}

/// One thing that happens at `at` seconds: exactly one of the verbs.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub at: f32,
    /// An impulse on a body's chest, a prop's centre or a vehicle's chassis, N·s, by
    /// `impulse`; at `point` (in the thing's own frame, from its centre) when given.
    #[serde(default)]
    pub shove: Option<String>,
    #[serde(default)]
    pub impulse: Option<[f32; 3]>,
    #[serde(default)]
    pub point: Option<[f32; 3]>,
    /// A body's motors off for good.
    #[serde(default)]
    pub limp: Option<String>,
    /// A walking body's new heading, degrees, by `heading`.
    #[serde(default)]
    pub turn: Option<String>,
    #[serde(default)]
    pub heading: Option<f32>,
    /// A body loses parts: it becomes the body `into` (a model cut from its own, with more
    /// parts cut off), in the pose it is in, and the parts it lost fall free. A brain takes
    /// up the new model's skills, from the floor.
    #[serde(default)]
    pub cut: Option<String>,
    #[serde(default)]
    pub into: Option<String>,
    /// A brain's new mode (idle, walk, run or crawl), by `to`.
    #[serde(default)]
    pub switch: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
    /// A line on the replay.
    #[serde(default)]
    pub caption: Option<String>,
    /// A vehicle's controls from now on: `throttle` -1 (reverse) to 1, `steer` -1 (full
    /// left) to 1 (full right), `brake` and `hand_brake` 0 to 1; any left out keep their
    /// value. A bike's rider takes `steer` as the lean it is asked for, of its most.
    #[serde(default)]
    pub drive: Option<String>,
    #[serde(default)]
    pub throttle: Option<f32>,
    /// Instead of a `throttle`, a speed to hold, km/h: the driver works the throttle and
    /// brake for it (as long as it can: a thrown rider holds nothing).
    #[serde(default)]
    pub kmh: Option<f32>,
    #[serde(default)]
    pub steer: Option<f32>,
    #[serde(default)]
    pub brake: Option<f32>,
    #[serde(default)]
    pub hand_brake: Option<f32>,
    /// A rope's winch runs at `speed` m/s from now: negative reels in, 0 stops it.
    #[serde(default)]
    pub winch: Option<String>,
    #[serde(default)]
    pub speed: Option<f32>,
}

/// A condition (`that`, see `expr`) and when it must hold (`when`: `end`, the default,
/// `always`, `ever`, `at T`, `by T`, `from T`).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expect {
    pub that: String,
    #[serde(default)]
    pub when: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    pub target: [f32; 3],
    pub distance: f32,
    pub height: f32,
    #[serde(default)]
    pub follow: bool,
}

/// What a scenario's ids name: a body or a prop.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Thing {
    Body,
    Prop,
    Vehicle,
    Rope,
}

/// A checked scenario and its expectations, parsed.
pub struct Checked {
    pub scenario: Scenario,
    pub expects: Vec<(Expr, When)>,
}

impl Scenario {
    pub fn thing(&self, id: &str) -> Option<Thing> {
        if self.bodies.iter().any(|b| b.id == id) {
            Some(Thing::Body)
        } else if self.vehicles.iter().any(|v| v.id == id) {
            Some(Thing::Vehicle)
        } else if self.ropes.iter().any(|r| r.id == id) {
            Some(Thing::Rope)
        } else if self.boxes.iter().any(|b| b.id == id) || self.balls.iter().any(|b| b.id == id) {
            Some(Thing::Prop)
        } else {
            None
        }
    }
}

/// The parts a body of `model` loses becoming `into`: `into` must be `model` with more parts
/// cut off (every part it has cut, and its parts' shapes, the same).
pub fn cut_into(root: &Path, model: &str, into: &str) -> Result<Vec<usize>, String> {
    let load =
        |m: &str| lab::humanoid::Spec::load(&root.join(model_path(m))).map_err(|e| e.to_string());
    let (from, to) = (load(model)?, load(into)?);
    let mut lost = Vec::new();
    for (i, (a, b)) in from.parts.iter().zip(&to.parts).enumerate() {
        if a.geometry != b.geometry || (a.cut && !b.cut) {
            return Err(format!("{into} is not {model} with parts cut off"));
        }
        if b.cut && !a.cut {
            lost.push(i);
        }
    }
    if lost.is_empty() {
        return Err(format!("{into} has no part cut that {model} has"));
    }
    Ok(lost)
}

/// The body file a model names: `bodies/<model>.gmbd`, or the path itself if it is one.
pub fn model_path(model: &str) -> String {
    if model.ends_with(".gmbd") {
        model.to_string()
    } else {
        format!("bodies/{model}.gmbd")
    }
}

/// The policy file a body's drive names.
pub fn policy_path(model: &str, drive: &str) -> String {
    if drive.ends_with(".gmpl") {
        drive.to_string()
    } else {
        let stem = Path::new(model)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| model.to_string());
        format!("policies/{stem}/{drive}.gmpl")
    }
}

/// Reads and checks a scenario file, returning every problem found, not just the first.
pub fn load(path: &Path) -> Result<Checked, Vec<String>> {
    let text = std::fs::read_to_string(path).map_err(|e| vec![format!("cannot read: {e}")])?;
    let scenario: Scenario = toml::from_str(&text).map_err(|e| vec![e.to_string()])?;
    let mut errors = Vec::new();
    let root = lab::motion::repo_root();
    if !(scenario.seconds > 0.0 && scenario.seconds <= 120.0) {
        errors.push(format!(
            "seconds: {} is not between 0 and 120",
            scenario.seconds
        ));
    }
    let mut ids = HashSet::new();
    let all_ids = scenario
        .bodies
        .iter()
        .map(|b| (&b.id, "body"))
        .chain(scenario.vehicles.iter().map(|v| (&v.id, "vehicle")))
        .chain(scenario.ropes.iter().map(|r| (&r.id, "rope")))
        .chain(scenario.boxes.iter().map(|b| (&b.id, "box")))
        .chain(scenario.balls.iter().map(|b| (&b.id, "ball")));
    for (id, what) in all_ids {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            errors.push(format!(
                "{what} id {id:?}: letters, digits and _ only (it is used in `that`)"
            ));
        }
        if id == "time" || id == "dist" || id == "world" {
            errors.push(format!("{what} id {id:?} is a reserved word"));
        }
        if !ids.insert(id.clone()) {
            errors.push(format!("{what} id {id:?} is used twice"));
        }
    }
    for b in &scenario.boxes {
        if b.size.iter().any(|s| *s <= 0.0) {
            errors.push(format!("box {}: size must be positive", b.id));
        }
        if b.mass < 0.0 {
            errors.push(format!("box {}: mass must be 0 (static) or more", b.id));
        }
    }
    for b in &scenario.balls {
        if b.radius <= 0.0 {
            errors.push(format!("ball {}: radius must be positive", b.id));
        }
        if b.mass < 0.0 {
            errors.push(format!("ball {}: mass must be 0 (static) or more", b.id));
        }
    }
    for b in &scenario.bodies {
        let model = model_path(&b.model);
        if !root.join(&model).exists() {
            errors.push(format!("body {}: no body file {model}", b.id));
        }
        if b.drive == "brain" {
            let skills = match crate::brain::load(&root, &b.model) {
                Ok((file, _)) => file.skills().ok().map(|k| k.map(|_| ())),
                Err(e) => {
                    errors.push(format!("body {}: {e}", b.id));
                    None
                }
            };
            if let Some(m) = &b.mode {
                match crate::brain::Mode::parse(m) {
                    None => errors.push(format!(
                        "body {}: mode {m:?} is not idle, walk, run or crawl",
                        b.id
                    )),
                    Some(mode) if skills.is_some_and(|k| !k.has(mode)) => {
                        errors.push(format!("body {}: its brain has no {m}", b.id))
                    }
                    Some(_) => {}
                }
            }
        } else if b.mode.is_some() {
            errors.push(format!("body {}: mode is for drive = \"brain\"", b.id));
        } else if b.drive != "limp" && b.drive != "stand" {
            let policy = policy_path(&b.model, &b.drive);
            if !root.join(&policy).exists() {
                errors.push(format!(
                    "body {}: drive {:?} is not limp, stand, brain, or a policy ({policy} is missing)",
                    b.id, b.drive
                ));
            }
        }
    }
    for v in &scenario.vehicles {
        let model = crate::vehicle::model_path(&v.model);
        match crate::vehicle::load(&root.join(&model)) {
            Ok(_) => {}
            Err(problems) => {
                for p in problems {
                    errors.push(format!("vehicle {}: {p}", v.id));
                }
            }
        }
    }
    for r in &scenario.ropes {
        for end in [&r.from, &r.to] {
            let ok = end == "world"
                || matches!(
                    scenario.thing(end),
                    Some(Thing::Body | Thing::Prop | Thing::Vehicle)
                );
            if !ok {
                errors.push(format!(
                    "rope {}: {end:?} is not world, a body, a prop or a vehicle",
                    r.id
                ));
            }
        }
        if r.from == "world" && r.to == "world" {
            errors.push(format!("rope {}: both ends in the world", r.id));
        }
        if r.length.is_some_and(|l| !(l > 0.0)) {
            errors.push(format!("rope {}: length must be positive", r.id));
        }
        if r.breaks.is_some_and(|b| !(b > 0.0)) {
            errors.push(format!("rope {}: breaks must be positive", r.id));
        }
        if !(r.pull > 0.0) {
            errors.push(format!("rope {}: pull must be positive", r.id));
        }
    }
    for (i, a) in scenario.actions.iter().enumerate() {
        let at = format!("do #{} (at {} s)", i + 1, a.at);
        if a.at < 0.0 || a.at > scenario.seconds {
            errors.push(format!("{at}: outside 0..{} s", scenario.seconds));
        }
        let verbs = [
            a.shove.is_some(),
            a.limp.is_some(),
            a.turn.is_some(),
            a.caption.is_some(),
            a.drive.is_some(),
            a.winch.is_some(),
            a.switch.is_some(),
            a.cut.is_some(),
        ]
        .iter()
        .filter(|v| **v)
        .count();
        if verbs != 1 {
            errors.push(format!(
                "{at}: one of shove, limp, turn, caption, drive, winch, switch, cut (found {verbs})"
            ));
        }
        if let Some(id) = &a.shove {
            if scenario.thing(id).is_none() {
                errors.push(format!("{at}: shove {id:?}: no such body or prop"));
            }
            if a.impulse.is_none() {
                errors.push(format!("{at}: shove wants impulse = [x, y, z] (N·s)"));
            }
        } else if a.impulse.is_some() || a.point.is_some() {
            errors.push(format!("{at}: impulse or point without shove"));
        }
        if let Some(id) = &a.limp {
            if scenario.thing(id) != Some(Thing::Body) {
                errors.push(format!("{at}: limp {id:?}: no such body"));
            }
        }
        if let Some(id) = &a.turn {
            match scenario.bodies.iter().find(|b| &b.id == id) {
                Some(b) if b.drive == "limp" || b.drive == "stand" => {
                    errors.push(format!("{at}: turn {id:?}: only a walking body turns"))
                }
                Some(_) => {}
                None => errors.push(format!("{at}: turn {id:?}: no such body")),
            }
            if a.heading.is_none() {
                errors.push(format!("{at}: turn wants heading = degrees"));
            }
        } else if a.heading.is_some() {
            errors.push(format!("{at}: heading without turn"));
        }
        if let Some(id) = &a.cut {
            match (scenario.bodies.iter().find(|b| &b.id == id), &a.into) {
                (None, _) => errors.push(format!("{at}: cut {id:?}: no such body")),
                (Some(_), None) => errors.push(format!("{at}: cut wants into = \"<model>\"")),
                (Some(b), Some(into)) => {
                    if let Err(e) = cut_into(&root, &b.model, into) {
                        errors.push(format!("{at}: cut {id:?} into {into:?}: {e}"));
                    }
                    if b.drive == "brain" {
                        if let Err(e) = crate::brain::load(&root, into) {
                            errors.push(format!("{at}: cut {id:?}: {e}"));
                        }
                    }
                    if scenario.ropes.iter().any(|r| &r.from == id || &r.to == id) {
                        errors.push(format!("{at}: cut {id:?}: it is tied to a rope"));
                    }
                }
            }
        } else if a.into.is_some() {
            errors.push(format!("{at}: into without cut"));
        }
        if let Some(id) = &a.switch {
            match scenario.bodies.iter().find(|b| &b.id == id) {
                Some(b) if b.drive != "brain" => errors.push(format!(
                    "{at}: switch {id:?}: only a body with drive = \"brain\""
                )),
                Some(_) => {}
                None => errors.push(format!("{at}: switch {id:?}: no such body")),
            }
            match a.to.as_deref().map(crate::brain::Mode::parse) {
                Some(Some(_)) => {}
                _ => errors.push(format!(
                    "{at}: switch wants to = \"idle\", \"walk\", \"run\" or \"crawl\""
                )),
            }
        } else if a.to.is_some() {
            errors.push(format!("{at}: to without switch"));
        }
        if let Some(id) = &a.winch {
            if scenario.thing(id) != Some(Thing::Rope) {
                errors.push(format!("{at}: winch {id:?}: no such rope"));
            }
            if a.speed.is_none() {
                errors.push(format!("{at}: winch wants speed = m/s (negative reels in)"));
            }
        } else if a.speed.is_some() {
            errors.push(format!("{at}: speed without winch"));
        }
        let controls = [
            ("throttle", a.throttle, -1.0),
            ("steer", a.steer, -1.0),
            ("brake", a.brake, 0.0),
            ("hand_brake", a.hand_brake, 0.0),
        ];
        if let Some(id) = &a.drive {
            if scenario.thing(id) != Some(Thing::Vehicle) {
                errors.push(format!("{at}: drive {id:?}: no such vehicle"));
            }
            for (name, value, low) in controls {
                if let Some(v) = value {
                    if !(low..=1.0).contains(&v) {
                        errors.push(format!("{at}: {name} {v} is outside {low} to 1"));
                    }
                }
            }
            if let Some(k) = a.kmh {
                if !(0.0..=300.0).contains(&k) {
                    errors.push(format!("{at}: kmh {k} is outside 0 to 300"));
                }
                if a.throttle.is_some() || a.brake.is_some() {
                    errors.push(format!("{at}: kmh or throttle and brake, not both"));
                }
            }
        } else if controls.iter().any(|(_, v, _)| v.is_some()) || a.kmh.is_some() {
            errors.push(format!(
                "{at}: throttle, kmh, steer, brake, hand_brake go with drive"
            ));
        }
    }
    let mut expects = Vec::new();
    for (i, e) in scenario.expects.iter().enumerate() {
        let at = format!("expect #{} ({:?})", i + 1, e.that);
        let expr = match Expr::parse(&e.that) {
            Ok(x) => x,
            Err(err) => {
                errors.push(format!("{at}: {err}"));
                continue;
            }
        };
        for problem in expr.problems(&scenario) {
            errors.push(format!("{at}: {problem}"));
        }
        let when = match When::parse(e.when.as_deref().unwrap_or("end")) {
            Ok(w) => w,
            Err(err) => {
                errors.push(format!("{at}: {err}"));
                continue;
            }
        };
        if let Some(t) = when.time() {
            if t < 0.0 || t > scenario.seconds {
                errors.push(format!("{at}: when is outside 0..{} s", scenario.seconds));
            }
        }
        expects.push((expr, when));
    }
    if scenario.expects.is_empty() && scenario.review.is_none() {
        errors.push(
            "no expect and no review: say what must hold, or what to look at, or both".into(),
        );
    }
    if errors.is_empty() {
        Ok(Checked { scenario, expects })
    } else {
        Err(errors)
    }
}
