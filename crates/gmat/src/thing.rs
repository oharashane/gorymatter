//! Things as data (D-127): a TOML file in `things/` is a prop, the first family of the kit's
//! "every kind of thing a text file". A file lists four kinds of entry: parts (a shape, its
//! size, where it sits, its colour; the thing's mass, or a density over its parts), joints (a
//! weld to the world or between parts, with the force and torque that tear it; hinges, sliders
//! and ropes come with the next families), behaviours from a fixed menu written here (a lamp
//! that goes dark when its hold gives, a fire, an explosion, a screen of so many characters),
//! and the numbers each behaviour takes. Files are read when a thing spawns, never every tick; the `Library` reads a file
//! again when it has changed on disk, so an edit shows at the next spawn.
//!
//! A file may name `[dimensions]` a placer sets (a mast's height, a block's three sizes); a
//! part's size, place, offset and turn may then be expressions over them (`"height / 2"`),
//! so one file is every mast, and the town's generator places a file with the numbers it drew.
//!
//! `gmat check things/<name>.toml` lists every problem in a file, then builds it, drops it
//! free from 2 m onto a floor and reports how it landed and how long it took to settle.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use glam::{EulerRot, Quat, Vec3};
use oxijolt::{BodySettings, RVec3, Shape};
use serde::Deserialize;

use lab::world::DT;

/// The materials a thing may be made of: what it sounds like when struck, and how it is met.
pub const MATERIALS: [&str; 5] = ["metal", "wood", "concrete", "glass", "flesh"];

/// What a thing may burn as (D-188), if it burns at all: play's `fire` holds each one's numbers
/// (its ignition temperature, heat of combustion, burning rate). A thing with no `fuel` does not
/// burn; its `material` is what it sounds like.
pub const FUELS: [&str; 7] = [
    "wood", "paper", "cloth", "rubber", "plastic", "petrol", "flesh",
];

/// A thing's file.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThingFile {
    pub name: String,
    #[serde(default)]
    pub about: String,
    /// One of `MATERIALS`.
    pub material: String,
    /// What it burns as, one of `FUELS` (D-188); none, and it does not burn.
    #[serde(default)]
    pub fuel: Option<String>,
    /// Its surface's friction (0.6 unless given, a vehicle panel's).
    #[serde(default = "friction")]
    pub friction: f32,
    /// Its mass, kg, the whole thing; or `density`, kg/m³ over its parts as built (a block of
    /// rubble whose size the placer draws); or neither, and each part gives its own.
    #[serde(default)]
    pub mass: Option<f32>,
    #[serde(default)]
    pub density: Option<f32>,
    /// How much it bounces (Jolt's restitution, 0 to 0.95; D-203, a field dark magic may
    /// change). None: Jolt's 0, as every thing before it.
    #[serde(default)]
    pub restitution: Option<f32>,
    /// What a placer may set, each with its default: the numbers a part's expressions use.
    #[serde(default)]
    pub dimensions: BTreeMap<String, f64>,
    #[serde(default, rename = "part")]
    pub parts: Vec<Part>,
    #[serde(default, rename = "joint")]
    pub joints: Vec<Joint>,
    #[serde(default, rename = "behaviour")]
    pub behaviours: Vec<Behaviour>,
}

fn friction() -> f32 {
    0.6
}
fn box_shape() -> String {
    "box".into()
}
fn weld() -> String {
    "weld".into()
}
fn world() -> String {
    "world".into()
}
fn zeros() -> [Num; 3] {
    [Num::Given(0.0), Num::Given(0.0), Num::Given(0.0)]
}

/// A number in a thing file: given, or an expression over the file's dimensions
/// (`"height / 2"`, `"-(reach + 0.06)"`: numbers, dimension names, + - * / and brackets).
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Num {
    Given(f64),
    Expr(String),
}

/// A part: a box or an upright cylinder.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub id: String,
    /// `box` (the default) or `cylinder`.
    #[serde(default = "box_shape")]
    pub shape: String,
    /// Full extents, metres; a cylinder's `[diameter, height, diameter]`.
    pub size: [Num; 3],
    /// Its middle against the thing's origin; with `offset`, the point it is placed about.
    #[serde(default = "zeros")]
    pub at: [Num; 3],
    /// From `at` to its middle in its own turned frame (a branch along its length from where it
    /// meets the trunk).
    #[serde(default = "zeros")]
    pub offset: [Num; 3],
    /// Degrees it is turned about its own x (pitch), y (yaw) and z (roll): the yaw first, then
    /// the pitch, then the roll.
    #[serde(default = "zeros")]
    pub turn: [Num; 3],
    /// The page's colour slot (the material's name unless given).
    #[serde(default)]
    pub colour: String,
    /// A cylinder's drawn sides in the town (8 unless given).
    #[serde(default)]
    pub sides: Option<u32>,
    /// Its own mass, kg, when the thing gives neither `mass` nor `density`.
    #[serde(default)]
    pub mass: Option<f32>,
}

/// A joint: a weld from `part` to the world (or to another part) at `at` (against the thing's
/// origin), torn when the force it carries, averaged over three ticks, passes `breaks` N or its
/// torque `twist` N·m (a third of `breaks` unless given).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Joint {
    #[serde(default = "weld")]
    pub kind: String,
    pub part: String,
    #[serde(default = "world")]
    pub to: String,
    #[serde(default = "zeros")]
    pub at: [Num; 3],
    pub breaks: f32,
    #[serde(default)]
    pub twist: Option<f32>,
}

impl Joint {
    pub fn twist(&self) -> f32 {
        self.twist.unwrap_or(self.breaks / 3.0)
    }
}

/// The behaviours a thing may have: the fixed menu, written in Rust. A file picks from it and
/// gives each one's numbers.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Behaviour {
    /// It carries lights: in the town they are baked into the city until its hold gives, then
    /// they go out. `part` is the part that glows, drawn as a glowing box when lit.
    Lamp {
        #[serde(default)]
        part: Option<String>,
    },
    /// It burns: its fire goes out after `out_after` s lying tipped over, and moved `moved` m
    /// from where it stood its fire's light leaves the town's baking and rides on it.
    Burns { out_after: f32, moved: f32 },
    /// It blows up, a blast reaching `reach` m: when its speed changes by more than
    /// `burst_dv` m/s in a tick (`armed_dv` once it has been thrown), or shot enough (a world
    /// setting).
    Explodes {
        reach: f32,
        burst_dv: f32,
        armed_dv: f32,
    },
    /// It carries a screen of `cols` by `lines` characters (D-126): what it shows is a feed the
    /// game keeps in Rust (`play::screen`) and the page draws from the rows it is sent.
    Screen { cols: u32, lines: u32 },
}

impl Behaviour {
    pub fn name(&self) -> &'static str {
        match self {
            Behaviour::Lamp { .. } => "lamp",
            Behaviour::Burns { .. } => "burns",
            Behaviour::Explodes { .. } => "explodes",
            Behaviour::Screen { .. } => "screen",
        }
    }
}

/// A part built: its shape about the thing's origin, as a placer gets it.
#[derive(Debug, Clone)]
pub struct Built {
    pub id: String,
    pub cyl: bool,
    /// A box's half extents; a cylinder's radius, half height, radius.
    pub half: Vec3,
    pub centre: Vec3,
    pub rot: Quat,
    pub colour: String,
    pub sides: u32,
}

impl Built {
    /// Its volume, m³.
    pub fn volume(&self) -> f32 {
        if self.cyl {
            std::f32::consts::PI * self.half.x * self.half.x * 2.0 * self.half.y
        } else {
            8.0 * self.half.x * self.half.y * self.half.z
        }
    }
    /// Its collision shape, drawn in `inset` m on every side (never under 2 cm).
    pub fn collision(&self, inset: f32) -> Result<Shape, oxijolt::ShapeError> {
        let half = (self.half - Vec3::splat(inset)).max(Vec3::splat(0.02));
        if self.cyl {
            Shape::new_cylinder(half.y, half.x)
        } else {
            Shape::new_box(half.into())
        }
    }
}

/// The thing file a name names: `things/<name>.toml`, or the path itself.
pub fn model_path(name: &str) -> String {
    if name.ends_with(".toml") {
        name.to_string()
    } else {
        format!("things/{name}.toml")
    }
}

/// Reads and checks a thing file, returning every problem found, each naming the file and the
/// key.
pub fn load(path: &Path) -> Result<ThingFile, Vec<String>> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| vec![format!("{}: cannot read: {e}", path.display())])?;
    parse(&text).map_err(|errors| {
        errors
            .into_iter()
            .map(|e| format!("{}: {e}", path.display()))
            .collect()
    })
}

/// A thing file's text, parsed and checked as `load` does.
pub fn parse(text: &str) -> Result<ThingFile, Vec<String>> {
    let t: ThingFile = toml::from_str(text).map_err(|e| vec![e.to_string()])?;
    let errors = problems(&t);
    if errors.is_empty() {
        Ok(t)
    } else {
        Err(errors)
    }
}

/// Everything wrong with a parsed file.
pub fn problems(t: &ThingFile) -> Vec<String> {
    let mut errors = Vec::new();
    if t.name.is_empty() {
        errors.push("name: wanted".into());
    }
    // (every field a spell may change inside its range, D-203)
    let values: Vec<(&str, f32)> = crate::cast::thing_fields(t)
        .iter()
        .filter_map(|f| crate::cast::thing_get(t, f.key).map(|x| (f.key, x)))
        .collect();
    errors.extend(crate::cast::range_problems(
        crate::cast::Format::Thing,
        &values,
    ));
    if !MATERIALS.contains(&t.material.as_str()) {
        errors.push(format!(
            "material {:?}: one of {}",
            t.material,
            MATERIALS.join(", ")
        ));
    }
    if let Some(f) = &t.fuel {
        if !FUELS.contains(&f.as_str()) {
            errors.push(format!("fuel {f:?}: one of {}", FUELS.join(", ")));
        }
    }
    if !(t.friction >= 0.0 && t.friction <= 2.0) {
        errors.push(format!("friction {}: 0 to 2", t.friction));
    }
    match (t.mass, t.density) {
        (Some(_), Some(_)) => errors.push("mass and density: one or the other".into()),
        (Some(m), None) if !(m > 0.0 && m.is_finite()) => {
            errors.push(format!("mass {m}: kg, more than 0"))
        }
        (None, Some(d)) if !(d > 0.0 && d.is_finite()) => {
            errors.push(format!("density {d}: kg/m³, more than 0"))
        }
        (None, None) => {
            for p in &t.parts {
                match p.mass {
                    Some(m) if m > 0.0 && m.is_finite() => {}
                    Some(m) => errors.push(format!("part {}.mass {m}: kg, more than 0", p.id)),
                    None => errors.push(format!(
                        "part {}.mass: wanted, with no mass or density for the whole thing",
                        p.id
                    )),
                }
            }
        }
        _ => {}
    }
    for (k, v) in &t.dimensions {
        if !v.is_finite() {
            errors.push(format!("dimensions.{k}: a number"));
        }
        if k.is_empty() || !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            errors.push(format!("dimensions.{k:?}: letters, digits and _ only"));
        }
    }
    if t.parts.is_empty() {
        errors.push("part: one or more".into());
    }
    let mut ids = std::collections::HashSet::new();
    for p in &t.parts {
        if p.id.is_empty() || !p.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            errors.push(format!("part id {:?}: letters, digits and _ only", p.id));
        }
        if !ids.insert(&p.id) {
            errors.push(format!("part {:?} twice", p.id));
        }
        if !matches!(p.shape.as_str(), "box" | "cylinder") {
            errors.push(format!(
                "part {}.shape {:?}: box or cylinder",
                p.id, p.shape
            ));
        }
        for (what, nums) in [
            ("size", &p.size),
            ("at", &p.at),
            ("offset", &p.offset),
            ("turn", &p.turn),
        ] {
            for (i, n) in nums.iter().enumerate() {
                match eval(n, &t.dimensions) {
                    Ok(v) if what == "size" && !(v > 0.0) => errors.push(format!(
                        "part {}.size[{i}]: {v} with the dimensions as given; wanted more than 0",
                        p.id
                    )),
                    Ok(_) => {}
                    Err(e) => errors.push(format!("part {}.{what}[{i}]: {e}", p.id)),
                }
            }
        }
        if p.shape == "cylinder" {
            if let (Ok(a), Ok(b)) = (
                eval(&p.size[0], &t.dimensions),
                eval(&p.size[2], &t.dimensions),
            ) {
                if (a - b).abs() > 1e-6 {
                    errors.push(format!(
                        "part {}.size: a cylinder's is [diameter, height, diameter]",
                        p.id
                    ));
                }
            }
        }
        if p.sides.is_some_and(|s| !(3..=64).contains(&s)) {
            errors.push(format!("part {}.sides: 3 to 64", p.id));
        }
    }
    let mut to_world = 0;
    for (i, j) in t.joints.iter().enumerate() {
        if j.kind != "weld" {
            errors.push(format!(
                "joint[{i}].kind {:?}: weld (hinge, slider and rope come with the next families)",
                j.kind
            ));
        }
        if !ids.contains(&j.part) {
            errors.push(format!("joint[{i}].part {:?}: no part of that id", j.part));
        }
        if j.to == "world" {
            to_world += 1;
        } else if !ids.contains(&j.to) {
            errors.push(format!(
                "joint[{i}].to {:?}: world, or a part of that id",
                j.to
            ));
        } else if j.to == j.part {
            errors.push(format!("joint[{i}]: a part welded to itself"));
        }
        if !(j.breaks > 0.0 && j.breaks.is_finite()) {
            errors.push(format!("joint[{i}].breaks {}: N, more than 0", j.breaks));
        }
        if j.twist.is_some_and(|w| !(w > 0.0 && w.is_finite())) {
            errors.push(format!("joint[{i}].twist: N·m, more than 0"));
        }
        for (k, n) in j.at.iter().enumerate() {
            if let Err(e) = eval(n, &t.dimensions) {
                errors.push(format!("joint[{i}].at[{k}]: {e}"));
            }
        }
    }
    if to_world > 1 {
        errors.push("joint: one weld to the world at most (it is one body)".into());
    }
    let mut seen = std::collections::HashSet::new();
    for b in &t.behaviours {
        if !seen.insert(b.name()) {
            errors.push(format!("behaviour {:?} twice", b.name()));
        }
        match b {
            Behaviour::Lamp { part: Some(p) } if !ids.contains(p) => {
                errors.push(format!("behaviour lamp.part {p:?}: no part of that id"))
            }
            Behaviour::Burns { out_after, moved } => {
                if !(*out_after > 0.0) {
                    errors.push("behaviour burns.out_after: seconds, more than 0".into());
                }
                if !(*moved > 0.0) {
                    errors.push("behaviour burns.moved: metres, more than 0".into());
                }
            }
            Behaviour::Explodes {
                reach,
                burst_dv,
                armed_dv,
            } => {
                for (k, v) in [
                    ("reach", reach),
                    ("burst_dv", burst_dv),
                    ("armed_dv", armed_dv),
                ] {
                    if !(*v > 0.0) {
                        errors.push(format!("behaviour explodes.{k}: more than 0"));
                    }
                }
            }
            Behaviour::Screen { cols, lines } => {
                if !(1..=200).contains(cols) || !(1..=100).contains(lines) {
                    errors.push("behaviour screen: cols 1 to 200, lines 1 to 100".into());
                }
            }
            _ => {}
        }
    }
    errors
}

/// A number's value under `dims`.
pub fn eval(n: &Num, dims: &BTreeMap<String, f64>) -> Result<f64, String> {
    match n {
        Num::Given(v) if v.is_finite() => Ok(*v),
        Num::Given(v) => Err(format!("{v} is not a number")),
        Num::Expr(s) => {
            let mut p = Parser {
                s: s.as_bytes(),
                i: 0,
                dims,
            };
            let v = p.expr()?;
            p.skip();
            if p.i != p.s.len() {
                return Err(format!("{s:?}: unexpected {:?}", &s[p.i..]));
            }
            if !v.is_finite() {
                return Err(format!("{s:?}: not a number"));
            }
            Ok(v)
        }
    }
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    dims: &'a BTreeMap<String, f64>,
}

impl Parser<'_> {
    fn skip(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn peek(&mut self) -> Option<u8> {
        self.skip();
        self.s.get(self.i).copied()
    }
    fn expr(&mut self) -> Result<f64, String> {
        let mut v = self.term()?;
        loop {
            match self.peek() {
                Some(b'+') => {
                    self.i += 1;
                    v += self.term()?;
                }
                Some(b'-') => {
                    self.i += 1;
                    v -= self.term()?;
                }
                _ => return Ok(v),
            }
        }
    }
    fn term(&mut self) -> Result<f64, String> {
        let mut v = self.factor()?;
        loop {
            match self.peek() {
                Some(b'*') => {
                    self.i += 1;
                    v *= self.factor()?;
                }
                Some(b'/') => {
                    self.i += 1;
                    let d = self.factor()?;
                    if d == 0.0 {
                        return Err("divided by 0".into());
                    }
                    v /= d;
                }
                _ => return Ok(v),
            }
        }
    }
    fn factor(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(b'-') => {
                self.i += 1;
                Ok(-self.factor()?)
            }
            Some(b'(') => {
                self.i += 1;
                let v = self.expr()?;
                if self.peek() != Some(b')') {
                    return Err("a bracket not closed".into());
                }
                self.i += 1;
                Ok(v)
            }
            Some(c) if c.is_ascii_digit() || c == b'.' => {
                let a = self.i;
                while self.i < self.s.len()
                    && (self.s[self.i].is_ascii_digit() || self.s[self.i] == b'.')
                {
                    self.i += 1;
                }
                let w = std::str::from_utf8(&self.s[a..self.i]).unwrap_or("");
                w.parse().map_err(|_| format!("{w:?} is not a number"))
            }
            Some(c) if c.is_ascii_alphabetic() || c == b'_' => {
                let a = self.i;
                while self.i < self.s.len()
                    && (self.s[self.i].is_ascii_alphanumeric() || self.s[self.i] == b'_')
                {
                    self.i += 1;
                }
                let w = std::str::from_utf8(&self.s[a..self.i]).unwrap_or("");
                self.dims.get(w).copied().ok_or_else(|| {
                    let known: Vec<&str> = self.dims.keys().map(String::as_str).collect();
                    if known.is_empty() {
                        format!("no dimension {w:?} (the file names none)")
                    } else {
                        format!("no dimension {w:?} (the file's: {})", known.join(", "))
                    }
                })
            }
            Some(c) => Err(format!("unexpected {:?}", c as char)),
            None => Err("an expression ends early".into()),
        }
    }
}

impl ThingFile {
    /// The file's dimensions with `dims` over them.
    pub fn dims(&self, dims: &[(&str, f32)]) -> Result<BTreeMap<String, f64>, String> {
        let mut d = self.dimensions.clone();
        for (k, v) in dims {
            if !d.contains_key(*k) {
                return Err(format!(
                    "{}: no dimension {k:?} to set (the file's: {})",
                    self.name,
                    d.keys().cloned().collect::<Vec<_>>().join(", ")
                ));
            }
            d.insert(k.to_string(), *v as f64);
        }
        Ok(d)
    }

    /// Its parts built with `dims` set over the file's own: each shape about the thing's
    /// origin.
    pub fn build(&self, dims: &[(&str, f32)]) -> Result<Vec<Built>, String> {
        let d = self.dims(dims)?;
        let v3 = |n: &[Num; 3], what: &str, id: &str| -> Result<Vec3, String> {
            let mut out = [0.0f32; 3];
            for (i, x) in n.iter().enumerate() {
                out[i] = eval(x, &d)
                    .map_err(|e| format!("{}: part {id}.{what}[{i}]: {e}", self.name))?
                    as f32;
            }
            Ok(Vec3::from(out))
        };
        let mut built = Vec::with_capacity(self.parts.len());
        for p in &self.parts {
            let size = v3(&p.size, "size", &p.id)?;
            let at = v3(&p.at, "at", &p.id)?;
            let offset = v3(&p.offset, "offset", &p.id)?;
            let turn = v3(&p.turn, "turn", &p.id)?;
            let rot = if turn == Vec3::ZERO {
                Quat::IDENTITY
            } else {
                Quat::from_euler(
                    EulerRot::YXZ,
                    turn.y.to_radians(),
                    turn.x.to_radians(),
                    turn.z.to_radians(),
                )
            };
            let cyl = p.shape == "cylinder";
            built.push(Built {
                id: p.id.clone(),
                cyl,
                half: if cyl {
                    Vec3::new(size.x / 2.0, size.y / 2.0, size.x / 2.0)
                } else {
                    size / 2.0
                },
                centre: at + rot * offset,
                rot,
                colour: if p.colour.is_empty() {
                    self.material.clone()
                } else {
                    p.colour.clone()
                },
                sides: p.sides.unwrap_or(8),
            });
        }
        Ok(built)
    }

    /// Its mass over shapes of these volumes (m³, one a part, in the file's order): the
    /// file's mass, its density over them, or the parts' own.
    pub fn mass_over(&self, volumes: &[f32]) -> f32 {
        if let Some(m) = self.mass {
            m
        } else if let Some(d) = self.density {
            (d * volumes.iter().sum::<f32>()).max(1.0)
        } else {
            self.parts
                .iter()
                .filter_map(|p| p.mass)
                .sum::<f32>()
                .max(1.0)
        }
    }

    /// Its mass as built.
    pub fn mass_of(&self, built: &[Built]) -> f32 {
        let v: Vec<f32> = built.iter().map(Built::volume).collect();
        self.mass_over(&v)
    }

    /// The weld that holds it to the world, if any: what tears it, N and N·m.
    pub fn hold(&self) -> Option<(f32, f32)> {
        self.joints
            .iter()
            .find(|j| j.to == "world")
            .map(|j| (j.breaks, j.twist()))
    }

    /// Where its weld to the world is, against its origin, with `dims`.
    pub fn hold_at(&self, dims: &[(&str, f32)]) -> Result<Option<Vec3>, String> {
        let Some(j) = self.joints.iter().find(|j| j.to == "world") else {
            return Ok(None);
        };
        let d = self.dims(dims)?;
        let mut out = [0.0f32; 3];
        for (i, x) in j.at.iter().enumerate() {
            out[i] = eval(x, &d).map_err(|e| format!("{}: joint.at[{i}]: {e}", self.name))? as f32;
        }
        Ok(Some(Vec3::from(out)))
    }

    pub fn lamp(&self) -> Option<Option<&str>> {
        self.behaviours.iter().find_map(|b| match b {
            Behaviour::Lamp { part } => Some(part.as_deref()),
            _ => None,
        })
    }
    pub fn burns(&self) -> Option<(f32, f32)> {
        self.behaviours.iter().find_map(|b| match b {
            Behaviour::Burns { out_after, moved } => Some((*out_after, *moved)),
            _ => None,
        })
    }
    /// Its screen's columns and lines, if it carries one.
    pub fn screen(&self) -> Option<(usize, usize)> {
        self.behaviours.iter().find_map(|b| match b {
            Behaviour::Screen { cols, lines } => Some((*cols as usize, *lines as usize)),
            _ => None,
        })
    }
    pub fn explodes(&self) -> Option<(f32, f32, f32)> {
        self.behaviours.iter().find_map(|b| match b {
            Behaviour::Explodes {
                reach,
                burst_dv,
                armed_dv,
            } => Some((*reach, *burst_dv, *armed_dv)),
            _ => None,
        })
    }

    /// What it burns as (`FUELS`, checked by `load`), if it burns (D-188).
    pub fn fuel(&self) -> Option<&'static str> {
        let f = self.fuel.as_deref()?;
        FUELS.iter().find(|x| **x == f).copied()
    }

    /// Its material as the game names one (`MATERIALS`, checked by `load`).
    pub fn material(&self) -> &'static str {
        MATERIALS
            .iter()
            .find(|m| **m == self.material)
            .copied()
            .unwrap_or("metal")
    }

    /// A line about it: its mass as built, its parts, its hold, its behaviours.
    pub fn summary(&self) -> String {
        let mass = self
            .build(&[])
            .map(|b| self.mass_of(&b))
            .unwrap_or(f32::NAN);
        let hold = match self.hold() {
            Some((b, t)) => format!(", welded to the world until {b:.0} N or {t:.0} N·m"),
            None => ", free".into(),
        };
        let b: Vec<&str> = self.behaviours.iter().map(Behaviour::name).collect();
        format!(
            "{mass:.0} kg, {} part{}{hold}{}",
            self.parts.len(),
            if self.parts.len() == 1 { "" } else { "s" },
            if b.is_empty() {
                String::new()
            } else {
                format!("; {}", b.join(", "))
            }
        )
    }
}

/// The thing files, read by name when a thing spawns and read again when one has changed on
/// disk (a cheap check of its modification time each time): an edit shows at the next spawn.
pub struct Library {
    root: PathBuf,
    cache: Mutex<HashMap<String, (Option<SystemTime>, Arc<ThingFile>)>>,
}

impl Library {
    pub fn new(root: PathBuf) -> Library {
        Library {
            root,
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// The file `name` names (`things/<name>.toml` under the root), checked; the problems if
    /// it has any, one line each.
    pub fn get(&self, name: &str) -> Result<Arc<ThingFile>, String> {
        let path = self.root.join(model_path(name));
        let stamp = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        if let Some((seen, file)) = self.cache.lock().unwrap().get(name) {
            if *seen == stamp && stamp.is_some() {
                return Ok(file.clone());
            }
        }
        let file = Arc::new(load(&path).map_err(|e| e.join("\n"))?);
        self.cache
            .lock()
            .unwrap()
            .insert(name.to_string(), (stamp, file.clone()));
        Ok(file)
    }

    /// Every file in `things/`, by name.
    pub fn names(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(self.root.join("things"))
            .map(|d| {
                d.flatten()
                    .filter_map(|e| {
                        let n = e.file_name().to_string_lossy().into_owned();
                        n.strip_suffix(".toml").map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v
    }
}

/// The library at the repo's root (`GORYMATTER_ROOT` for a release, D-33), one a process.
pub fn library() -> &'static Library {
    static LIB: OnceLock<Library> = OnceLock::new();
    LIB.get_or_init(|| Library::new(lab::motion::repo_root()))
}

/// How a thing dropped free from 2 m fared (`trial`).
#[derive(Debug, Clone)]
pub struct Trial {
    pub mass: f32,
    /// When it first met the floor, s.
    pub landed: Option<f32>,
    /// When it had come to rest (asleep, or still for half a second), s; none within the trial.
    pub settled: Option<f32>,
    /// Its up at the end: 1 upright, 0 on its side, -1 upside down.
    pub up: f32,
    /// How far its origin moved along the floor from where it fell, m.
    pub travelled: f32,
    /// How high its lowest point got back up after first touching the floor, m.
    pub bounced: f32,
    pub seconds: f32,
}

impl Trial {
    pub fn landing(&self) -> &'static str {
        if self.up > 0.9 {
            "upright"
        } else if self.up > 0.5 {
            "leaning"
        } else if self.up > -0.5 {
            "on its side"
        } else {
            "upside down"
        }
    }
    pub fn words(&self) -> String {
        format!(
            "dropped free from 2 m: {}, {}, {} (its up {:.2}), bounced {:.2} m, {:.2} m from where it fell",
            match self.landed {
                Some(t) => format!("landed at {t:.2} s"),
                None => "never landed".into(),
            },
            match self.settled {
                Some(t) => format!("settled at {t:.2} s"),
                None => format!("still moving at {:.0} s", self.seconds),
            },
            self.landing(),
            self.up,
            self.bounced,
            self.travelled
        )
    }
}

/// How long a trial runs at most, s.
const TRIAL_SECONDS: f32 = 15.0;

/// Builds the thing with its default dimensions, drops it free (no weld) with its lowest point
/// 2 m over a floor, and steps until it sleeps or `TRIAL_SECONDS` pass.
pub fn trial(t: &ThingFile) -> Result<Trial, String> {
    let built = t.build(&[])?;
    let mass = t.mass_of(&built);
    let mut world = lab::world::new_world(1).map_err(|e| e.to_string())?;
    lab::world::floor(&mut world).map_err(|e| e.to_string())?;
    let shape = compound(&built, 0.0).map_err(|e| e.to_string())?;
    // (its lowest point: the least y of any part's corners)
    let lowest = built
        .iter()
        .map(|b| b.centre.y - reach_down(b))
        .fold(f32::MAX, f32::min);
    let origin = Vec3::new(0.0, 2.0 - lowest, 0.0);
    let body = world
        .create_body(
            &shape,
            &BodySettings::new_dynamic()
                .position(RVec3::new(origin.x, origin.y, origin.z))
                .mass(mass)
                .friction(t.friction),
        )
        .map_err(|e| e.to_string())?;
    let (mut landed, mut settled) = (None, None);
    let (mut bounced, mut rest_low) = (0.0f32, f32::MAX);
    let mut quiet = 0;
    let mut tick = 0u32;
    let most = (TRIAL_SECONDS / DT) as u32;
    let mut low_after_landing = f32::MAX;
    while tick < most {
        let _ = world.step(DT).map_err(|e| e.to_string())?;
        tick += 1;
        let b = world.body(body).map_err(|e| e.to_string())?;
        let p = Vec3::from(b.position());
        let q = Quat::from(b.rotation());
        let low = built
            .iter()
            .map(|s| (p + q * s.centre).y - reach_down_turned(s, q))
            .fold(f32::MAX, f32::min);
        let v = Vec3::from(b.linear_velocity());
        let w = Vec3::from(b.angular_velocity());
        if landed.is_none() && low < 0.03 {
            landed = Some(tick as f32 * DT);
            low_after_landing = low;
        }
        if landed.is_some() {
            low_after_landing = low_after_landing.min(low);
            bounced = bounced.max(low - rest_low.min(low));
            rest_low = rest_low.min(low);
        }
        let still = v.length() < 0.01 && w.length() < 0.01;
        quiet = if still || !b.is_active() {
            quiet + 1
        } else {
            0
        };
        if settled.is_none() && landed.is_some() && (quiet >= 30 || !b.is_active()) {
            settled = Some(tick as f32 * DT);
            break;
        }
    }
    let b = world.body(body).map_err(|e| e.to_string())?;
    let p = Vec3::from(b.position());
    let q = Quat::from(b.rotation());
    Ok(Trial {
        mass,
        landed,
        settled,
        up: (q * Vec3::Y).y,
        travelled: (p - origin).with_y(0.0).length(),
        bounced,
        seconds: tick as f32 * DT,
    })
}

/// How far a built part reaches below its middle, unturned beyond its own turn.
fn reach_down(b: &Built) -> f32 {
    reach_down_turned(b, Quat::IDENTITY)
}

fn reach_down_turned(b: &Built, q: Quat) -> f32 {
    let m = glam::Mat3::from_quat(q * b.rot);
    if b.cyl {
        let up = m.y_axis.y.abs().min(1.0);
        up * b.half.y + (1.0 - up * up).sqrt() * b.half.x
    } else {
        m.x_axis.y.abs() * b.half.x + m.y_axis.y.abs() * b.half.y + m.z_axis.y.abs() * b.half.z
    }
}

/// The parts as one shape about the thing's origin (one part at the origin: itself), each
/// drawn in `inset`.
pub fn compound(built: &[Built], inset: f32) -> Result<Shape, oxijolt::ShapeError> {
    if built.len() == 1 && built[0].centre.length() < 1e-6 && built[0].rot == Quat::IDENTITY {
        return built[0].collision(inset);
    }
    let shapes: Vec<Shape> = built
        .iter()
        .map(|b| b.collision(inset))
        .collect::<Result<_, _>>()?;
    let children: Vec<oxijolt::CompoundChild> = built
        .iter()
        .zip(&shapes)
        .map(|(b, s)| oxijolt::CompoundChild {
            shape: s,
            position: b.centre.into(),
            rotation: b.rot.into(),
            user_data: 0,
        })
        .collect();
    Shape::new_compound(&children)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> ThingFile {
        toml::from_str(s).expect("parses")
    }

    #[test]
    fn expressions_over_dimensions() {
        let mut d = BTreeMap::new();
        d.insert("height".to_string(), 7.0);
        d.insert("reach".to_string(), 1.5);
        let e = |s: &str| eval(&Num::Expr(s.into()), &d);
        assert_eq!(e("height / 2").unwrap(), 3.5);
        assert_eq!(e("-(reach + 0.06)").unwrap(), -1.56);
        assert_eq!(e("2 * height - reach * 2").unwrap(), 11.0);
        assert_eq!(e(" height ").unwrap(), 7.0);
        assert!(
            e("hieght")
                .unwrap_err()
                .contains("no dimension \"hieght\" (the file's: height, reach)")
        );
        assert!(e("height / 0").unwrap_err().contains("divided by 0"));
        assert!(e("height +").is_err());
        assert!(e("(height").is_err());
        assert_eq!(eval(&Num::Given(3.0), &d).unwrap(), 3.0);
    }

    #[test]
    fn a_file_parses_builds_and_weighs() {
        let t = parse(
            r#"
name = "mast"
material = "metal"
mass = 60
[dimensions]
height = 7
[[part]]
id = "pole"
size = [0.2, "height", 0.2]
at = [0, "height / 2", 0]
[[part]]
id = "lamp"
size = [0.44, 0.36, 0.44]
at = [0, "height + 0.18", 0]
[[joint]]
part = "pole"
breaks = 6000
twist = 4000
[[behaviour]]
kind = "lamp"
part = "lamp"
"#,
        );
        assert!(problems(&t).is_empty(), "{:?}", problems(&t));
        let b = t.build(&[]).unwrap();
        assert_eq!(b.len(), 2);
        assert_eq!(b[0].half, Vec3::new(0.1, 3.5, 0.1));
        assert_eq!(b[0].centre, Vec3::new(0.0, 3.5, 0.0));
        assert_eq!(b[1].centre.y, 7.18);
        let b = t.build(&[("height", 9.0)]).unwrap();
        assert_eq!(b[0].half.y, 4.5);
        assert!((b[1].centre.y - 9.18).abs() < 1e-5);
        assert_eq!(t.mass_of(&b), 60.0);
        assert_eq!(t.hold(), Some((6000.0, 4000.0)));
        assert_eq!(t.lamp(), Some(Some("lamp")));
        assert!(
            t.build(&[("width", 1.0)])
                .unwrap_err()
                .contains("no dimension \"width\"")
        );
        assert_eq!(b[0].colour, "metal");
    }

    #[test]
    fn a_turned_part_is_placed_about_its_pivot() {
        let t = parse(
            r#"
name = "tree"
material = "wood"
density = 600
[dimensions]
len = 2
yaw = 90
tilt = 30
[[part]]
id = "branch"
size = ["len", 0.14, 0.14]
at = [0, 3, 0]
offset = ["len / 2", 0, 0]
turn = [0, "yaw", "tilt"]
"#,
        );
        assert!(problems(&t).is_empty(), "{:?}", problems(&t));
        let b = t.build(&[]).unwrap();
        // yawed a quarter turn (+x to -z), then rolled 30 degrees up: the middle a metre out
        let c = b[0].centre;
        assert!((c.y - (3.0 + 30f32.to_radians().sin())).abs() < 1e-5, "{c}");
        assert!((c.z + 30f32.to_radians().cos()).abs() < 1e-5, "{c}");
        assert!(c.x.abs() < 1e-5, "{c}");
        // as the generator turns a branch: yaw about y, then its tilt about z
        let q = Quat::from_euler(EulerRot::YXZ, 90f32.to_radians(), 0.0, 30f32.to_radians());
        assert!((b[0].rot - q).length() < 1e-5);
        let m = t.mass_of(&b);
        assert!((m - 600.0 * 2.0 * 0.14 * 0.14).abs() < 1e-3, "{m}");
    }

    #[test]
    fn every_problem_is_named() {
        let t = parse(
            r#"
name = ""
material = "cheese"
fuel = "coal"
friction = 3
mass = 10
density = 5
[dimensions]
h = 1
[[part]]
id = "a"
shape = "ball"
size = [1, "hh", 0]
[[part]]
id = "a"
shape = "cylinder"
size = [1, 1, 2]
[[joint]]
kind = "rope"
part = "b"
to = "c"
breaks = 0
[[joint]]
part = "a"
breaks = 10
[[joint]]
part = "a"
breaks = 10
[[behaviour]]
kind = "burns"
out_after = 0
moved = 0
[[behaviour]]
kind = "lamp"
part = "zz"
"#,
        );
        let p = problems(&t);
        let has = |w: &str| p.iter().any(|e| e.contains(w));
        assert!(has("name: wanted"), "{p:?}");
        assert!(has("material \"cheese\""), "{p:?}");
        assert!(has("fuel \"coal\""), "{p:?}");
        assert!(has("friction 3"), "{p:?}");
        assert!(has("mass and density"), "{p:?}");
        assert!(has("part a.shape \"ball\""), "{p:?}");
        assert!(has("part a.size[1]: no dimension \"hh\""), "{p:?}");
        assert!(has("part a.size[2]: 0"), "{p:?}");
        assert!(has("part \"a\" twice"), "{p:?}");
        assert!(has("a cylinder's is [diameter, height, diameter]"), "{p:?}");
        assert!(has("joint[0].kind \"rope\""), "{p:?}");
        assert!(has("joint[0].part \"b\""), "{p:?}");
        assert!(has("joint[0].to \"c\""), "{p:?}");
        assert!(has("joint[0].breaks 0"), "{p:?}");
        assert!(has("one weld to the world at most"), "{p:?}");
        assert!(has("burns.out_after"), "{p:?}");
        assert!(has("burns.moved"), "{p:?}");
        assert!(has("lamp.part \"zz\""), "{p:?}");
    }

    #[test]
    fn an_unknown_key_or_behaviour_is_refused() {
        let bad: Result<ThingFile, _> = toml::from_str(
            r#"
name = "x"
material = "metal"
mass = 1
[[part]]
id = "a"
size = [1, 1, 1]
colur = "red"
"#,
        );
        assert!(bad.unwrap_err().to_string().contains("colur"));
        let bad: Result<ThingFile, _> = toml::from_str(
            r#"
name = "x"
material = "metal"
mass = 1
[[part]]
id = "a"
size = [1, 1, 1]
[[behaviour]]
kind = "flies"
"#,
        );
        assert!(bad.is_err());
        let bad: Result<ThingFile, _> = toml::from_str(
            r#"
name = "x"
material = "metal"
mass = 1
[[part]]
id = "a"
size = [1, 1, 1]
[[behaviour]]
kind = "burns"
out_after = 10
moved = 0.4
wings = 2
"#,
        );
        assert!(bad.unwrap_err().to_string().contains("wings"));
    }

    #[test]
    fn the_files_load_and_a_box_lands_flat() {
        let root = lab::motion::repo_root();
        let lib = Library::new(root.clone());
        let names = lib.names();
        assert!(names.len() >= 12, "{names:?}");
        for n in &names {
            let t = lib.get(n).unwrap_or_else(|e| panic!("{n}: {e}"));
            assert_eq!(&t.name, n, "{n}: its name is its file's");
            let b = t.build(&[]).unwrap();
            assert!(t.mass_of(&b) > 0.0);
        }
        // the same file twice is read once
        let a = lib.get("crate").unwrap();
        let b = lib.get("crate").unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        let tr = trial(&a).unwrap();
        println!("TRIAL crate: {}", tr.words());
        assert!(tr.landed.is_some() && tr.settled.is_some());
        assert!(tr.up > 0.9, "a crate dropped flat lands flat: {}", tr.up);
        assert!(tr.travelled < 0.2);
    }

    #[test]
    fn a_changed_file_is_read_again() {
        let dir = std::env::temp_dir().join(format!("gmat-things-{}", std::process::id()));
        let _ = std::fs::create_dir_all(dir.join("things"));
        let path = dir.join("things/box.toml");
        let write = |mass: u32| {
            std::fs::write(
                &path,
                format!(
                    "name = \"box\"\nmaterial = \"wood\"\nmass = {mass}\n[[part]]\nid = \"a\"\nsize = [1, 1, 1]\n"
                ),
            )
            .unwrap();
        };
        write(10);
        let lib = Library::new(dir.clone());
        assert_eq!(lib.get("box").unwrap().mass, Some(10.0));
        // (its modification time set apart by hand: a rewrite within the same second would
        // read the same on a coarse file system)
        let stamp = |secs_ago: u64| {
            let t = std::time::SystemTime::now() - std::time::Duration::from_secs(secs_ago);
            std::fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(t)
                .unwrap();
        };
        write(20);
        stamp(5);
        assert_eq!(lib.get("box").unwrap().mass, Some(20.0));
        write(0);
        stamp(10);
        assert!(lib.get("box").unwrap_err().contains("mass 0"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
