//! D-153: what the driver sees. The owner: "we need to have tests for driving each car that the
//! view of the road, view of the guages, view of the gears are unobstructed, and you can see the
//! top of the steering wheel too (the one exception is a smashed hood, it can properly obstruct
//! your vision until you drive fast enough that the hood flies off)".
//!
//! Every vehicle a player can drive (each file in `vehicles/` with an engine, and the beam cars)
//! is made new on a floor of its own, settled, and driven: a player gets in as the game puts one
//! in (`enter_running`), and the camera is placed as the page places it in first person (the
//! eye object's pose, the page's `EYE` on it, turned by `VIEW_DIP`, read from the page). From
//! there rays go to what the driver must see, and each is tested against what is drawn of the
//! vehicle: its objects' parts exactly as the server sends them to the page (boxes, cylinders,
//! sheets, faces), glass and hidden parts left out, and its dash as the page builds it from its
//! `DASH` (the cluster's housing and visor, the shelf, the steering wheel's rim, spokes, hub and
//! column, the bars' clamp and grips). A part nearer the eye than the camera's near plane is not
//! drawn, and a box's inside is not drawn (the page's materials are one-sided), so neither hides
//! anything.
//!
//! The bars (`sightlines_every_driver_sees_the_road_the_dials_and_the_wheel`):
//! - **The road**: rays every degree across 25 degrees either side of straight ahead, every half
//!   degree from level down to the road 7 m ahead of the eye (no further than 20 degrees down,
//!   `ROAD_LOWEST`). A thin pillar is normal, a bar across the view is not:
//!   - once the vehicle's own body hides more than a fifth of a height of the fan (`ROW_MOST`), it
//!     hides more than a fifth of every height under it: its nose, not a bar with the road in
//!     sight under it;
//!   - its body leaves the road in sight down to 3 degrees below level (`HORIZON`);
//!   - its dash hides no more of any height of the fan, where the body leaves the road in sight,
//!     than its version before D-144 hid (`CLUSTER_WAS`; half for a vehicle with none, `DASH_MOST`).
//!     The owner: "the gauge cluster can obscure part of the road if it's no more than it was in
//!     earlier versions of the cars".
//! - **The dials, the battery and the gear**: each dial's middle and eight points round it, the
//!   battery's and the gear window's middle and corners, every one in plain sight (the driver's
//!   own arms and hands, drawn holding the wheel, count) and in the view's height, and none seen
//!   through the vehicle's glass (a cluster poking out past the windscreen).
//! - **The wheel**: the rim's top and 12 degrees either side of it in plain sight and in the view's
//!   height, at least the top 15% of its height on the screen above its bottom edge (`WHEEL_SHOWN`;
//!   the owner: "we need to see at least the top 25% of the steering wheel above the bottom of the
//!   screen", then "if you want to move the steering wheel visible minimum to 15% then fine"), and
//!   no point of the rim on the screen behind the cluster (the owner: "it seems like gauges are
//!   being drawn as a layer over the steering wheel though, that isn't right"), where the vehicle
//!   has a wheel.
//! - **Headroom**: the top of the driver's drawn head (its mesh as posed) under whatever of the
//!   vehicle stands over it, glass too, along the vehicle's up through the eye and through the
//!   head's middle, from under the chin (`NECK`): a head through a roof fails.
//!
//! The vehicle is new: a smashed bonnet folded up into the view is physical and may hide the
//! road until it tears off (D-45).
//!
//! `cargo test -p play --release sightlines -- --nocapture` prints each vehicle's view.

use super::*;
use glam::Mat4;
use std::collections::BTreeMap;
use std::f32::consts::PI;

/// The page's camera's near plane (`PerspectiveCamera(72, 1, 0.25, 1400)`) and its height, degrees.
const NEAR: f32 = 0.25;
const FOV: f32 = 72.0;
/// The road fan: this far either side, degrees, down to the road this far ahead of the eye, m.
const ROAD_SIDE: i32 = 25;
const ROAD_AHEAD: f32 = 7.0;
/// ...but no further down than this, degrees (from a high cab the road 7 m ahead is far down,
/// under its nose: 25 degrees from the monster truck's).
const ROAD_LOWEST: f32 = 20.0;
/// The most of one height of the fan that may be hidden: pillars, not bars.
const ROW_MOST: f32 = 0.2;
/// The most of one height of the fan the dash may hide where the body leaves the road in sight:
/// a cluster before the driver (D-81 stood each one on the dash, in the lower windscreen), not a
/// wall across the road.
const DASH_MOST: f32 = 0.5;
/// The most of one height of the road fan each vehicle's cluster hid in its version before D-144
/// (the owner: "the gauge cluster can obscure part of the road if it's no more than it was in
/// earlier versions of the cars"): rays of the fan's 51, measured by this test on master's
/// 3a35efc (D-141: its page and its vehicle files, run from a copy of the repo by
/// `GORYMATTER_ROOT`); the trash trucks and the works yard's machines, which came after, on
/// 41ea798, their first. A vehicle not here may hide no more than half (`DASH_MOST`).
const CLUSTER_WAS: &[(&str, u32)] = &[
    ("bus", 41),
    ("cyber", 0),
    ("dually", 24),
    ("dump", 14),
    ("ebike", 0),
    ("hatch", 23),
    ("heli", 0),
    ("jeep", 0),
    ("jeep2", 0),
    ("lowrider", 0),
    ("mini", 23),
    ("monster", 31),
    ("motorbike", 0),
    ("muscle", 21),
    ("pickup", 25),
    ("police", 23),
    ("rally", 21),
    ("saloon", 23),
    ("sedan", 23),
    ("semi", 0),
    ("trackcar", 0),
    ("tuktuk", 0),
    ("van", 41),
    ("wagon", 23),
    ("jeep3", 0),
    ("jeep4", 0),
    ("trash", 14),
    ("loader", 14),
    ("dozer", 0),
    ("roller", 27),
];

/// A vehicle's `CLUSTER_WAS`, as a share of the fan's width.
fn cluster_was(model: &str) -> Option<f32> {
    CLUSTER_WAS
        .iter()
        .find(|(m, _)| *m == model)
        .map(|(_, n)| *n as f32 / (2 * ROAD_SIDE + 1) as f32)
}
/// The body leaves the road in sight down to this far below level at least, degrees.
const HORIZON: f32 = 3.0;
/// The share of the steering wheel's height that must be on the screen, from its top down (the
/// owner: "we need to see at least the top 25% of the steering wheel above the bottom of the
/// screen"; then, 2026-11-12, "if you want to move the steering wheel visible minimum to 15% then
/// fine").
const WHEEL_SHOWN: f32 = 0.15;
/// The rim's top and either side of it, degrees round the wheel.
const RIM_SPREAD: f32 = 12.0;
/// The headroom's lines start this far under the eye (m): the chin, under a roof the eyes are over.
const NECK: f32 = 0.15;
/// Where the measures stand: a floor of their own, far from the town.
const FLOOR: Vec3 = Vec3::new(1000.0, 0.0, -1200.0);

// ------------------------------------------------------------------ the page's numbers

/// A JavaScript literal as the page writes its tables: numbers, arrays, objects, booleans, and a
/// name (another table's entry).
#[derive(Clone, Debug)]
pub(crate) enum Lit {
    Num(f32),
    Bool(bool),
    Arr(Vec<Lit>),
    Obj(Vec<(String, Lit)>),
    Name(#[allow(dead_code)] String),
}

impl Lit {
    fn get(&self, key: &str) -> Option<&Lit> {
        match self {
            Lit::Obj(kv) => kv.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    fn num(&self) -> Option<f32> {
        match self {
            Lit::Num(n) => Some(*n),
            _ => None,
        }
    }
    fn nums(&self) -> Option<Vec<f32>> {
        match self {
            Lit::Arr(a) => a.iter().map(Lit::num).collect(),
            _ => None,
        }
    }
    fn v3(&self) -> Option<Vec3> {
        let n = self.nums()?;
        (n.len() == 3).then(|| Vec3::new(n[0], n[1], n[2]))
    }
    fn truthy(&self) -> bool {
        matches!(self, Lit::Bool(true)) || matches!(self, Lit::Num(n) if *n != 0.0)
    }
}

/// `s` past its leading spaces and comments.
fn skip(mut s: &str) -> &str {
    loop {
        s = s.trim_start();
        if let Some(r) = s.strip_prefix("//") {
            s = r.find('\n').map_or("", |n| &r[n..]);
        } else if let Some(r) = s.strip_prefix("/*") {
            s = r.find("*/").map_or("", |n| &r[n + 2..]);
        } else {
            return s;
        }
    }
}

/// Reads one literal from the front of `s`, and what is left after it.
fn lit(s: &str) -> Option<(Lit, &str)> {
    let s = skip(s);
    let c = s.chars().next()?;
    if c == '[' || c == '{' {
        let obj = c == '{';
        let close = if obj { '}' } else { ']' };
        let mut rest = &s[1..];
        let (mut arr, mut kv) = (Vec::new(), Vec::new());
        loop {
            rest = skip(rest);
            if let Some(r) = rest.strip_prefix(close) {
                let v = if obj { Lit::Obj(kv) } else { Lit::Arr(arr) };
                return Some((v, r));
            }
            if obj {
                let colon = rest.find(':')?;
                let key = rest[..colon].trim().trim_matches(|c| c == '\'' || c == '"');
                let (v, r) = lit(&rest[colon + 1..])?;
                kv.push((key.to_string(), v));
                rest = r;
            } else {
                let (v, r) = lit(rest)?;
                arr.push(v);
                rest = r;
            }
            rest = skip(rest);
            rest = rest.strip_prefix(',').unwrap_or(rest);
        }
    }
    let end = s
        .find(|c: char| matches!(c, ',' | ']' | '}' | ';' | ')') || c.is_whitespace())
        .unwrap_or(s.len());
    let word = &s[..end];
    let v = match word {
        "true" => Lit::Bool(true),
        "false" => Lit::Bool(false),
        w => match w.parse::<f32>() {
            Ok(n) => Lit::Num(n),
            // (a product such as `Math.PI / 2` is not in the tables read here)
            Err(_) => Lit::Name(w.to_string()),
        },
    };
    Some((v, &s[end..]))
}

/// The page's tables read: the view's, and the dash atlas's (each model's cell, and what its
/// cluster's dials read to).
const TABLES: [&str; 6] = [
    "EYE",
    "VIEW_DIP",
    "DASH",
    "DASH_FACES",
    "RED_RPM",
    "MPH_TOP",
];

/// The page's tables a driver's view is placed by: `EYE`, `VIEW_DIP` and `DASH`, with the
/// entries added to each after it (`EYE.heli = [...]`, `DASH.police = DASH.sedan`), and the
/// cluster's layout in its picture's pixels.
pub(crate) struct Page {
    tables: BTreeMap<String, BTreeMap<String, Lit>>,
    consts: BTreeMap<String, Lit>,
    /// How many glyphs the atlas holds after its clusters (`GLYPHS`).
    glyphs: usize,
}

impl Page {
    pub(crate) fn read() -> Page {
        let text = std::fs::read_to_string(repo_root().join("crates/play/web/index.html"))
            .expect("the page");
        Page::from(&text)
    }

    fn from(text: &str) -> Page {
        let mut tables: BTreeMap<String, BTreeMap<String, Lit>> = BTreeMap::new();
        for name in TABLES {
            let head = format!("const {name} = ");
            let at = text
                .find(&head)
                .unwrap_or_else(|| panic!("the page's {name}"))
                + head.len();
            let (v, _) = lit(&text[at..]).unwrap_or_else(|| panic!("the page's {name} read"));
            let Lit::Obj(kv) = v else {
                panic!("the page's {name} is a table");
            };
            tables.insert(name.to_string(), kv.into_iter().collect());
        }
        // the entries set after each table: `NAME.model = literal;` or `= NAME.other;`, several
        // to a line
        for line in text.lines() {
            for stmt in line.split(';') {
                let stmt = stmt.trim();
                for name in TABLES {
                    let Some(rest) = stmt.strip_prefix(&format!("{name}.")) else {
                        continue;
                    };
                    let Some((key, value)) = rest.split_once(" = ") else {
                        continue;
                    };
                    if !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                        continue;
                    }
                    let value = value.trim();
                    let v = match value.strip_prefix(&format!("{name}.")) {
                        Some(other) => tables[name].get(other.trim()).cloned(),
                        None => lit(value).map(|(v, _)| v),
                    };
                    if let Some(v) = v {
                        tables.get_mut(name).unwrap().insert(key.to_string(), v);
                    }
                }
            }
        }
        let mut consts = BTreeMap::new();
        for name in [
            "DIAL_L",
            "DIAL_R",
            "DIAL_PX",
            "GEAR_WIN",
            "BATT_BOX",
            "CELL_W",
            "CELL_H",
            "EB_DIGITS",
            "EB_DIGIT_Y",
            "EB_BATT_AT",
            "EB_BATT",
            "SPEED_DIAL",
            "DASH_PX",
            "DASH_H",
            "VARIANT_CELLS",
            "GLYPH",
            "GLYPH_Y",
        ] {
            let key = format!(" {name} = ");
            let at = text
                .find(&key)
                .unwrap_or_else(|| panic!("the page's {name}"))
                + key.len();
            consts.insert(name.to_string(), lit(&text[at..]).expect("a literal").0);
        }
        let head = "const GLYPHS = [";
        let at = text.find(head).expect("the page's GLYPHS") + head.len();
        let list = &text[at..at + text[at..].find(']').expect("the glyphs' end")];
        let glyphs = list.split(',').filter(|g| !g.trim().is_empty()).count();
        Page {
            tables,
            consts,
            glyphs,
        }
    }

    /// Your eyes on the body you drive with (the seat body, a bike's rider's head): the page's
    /// `EYE`, or the jeep's for a model it does not name, as the page falls back.
    pub(crate) fn eye(&self, model: &str) -> (Vec3, bool) {
        let t = &self.tables["EYE"];
        match t.get(model).and_then(Lit::v3) {
            Some(e) => (e, true),
            None => (t["jeep"].v3().expect("the jeep's eye"), false),
        }
    }

    /// How far your view looks down as you sit (rad), 0 for a model it does not name.
    pub(crate) fn dip(&self, model: &str) -> f32 {
        self.tables["VIEW_DIP"]
            .get(model)
            .and_then(Lit::num)
            .unwrap_or(0.0)
    }

    pub(crate) fn dash(&self, model: &str) -> Option<&Lit> {
        self.tables["DASH"].get(model)
    }

    fn c(&self, name: &str) -> Vec<f32> {
        let v = &self.consts[name];
        v.nums()
            .or_else(|| v.num().map(|n| vec![n]))
            .expect("numbers")
    }
}

// ------------------------------------------------------------------ what is drawn

/// One drawn piece, in the world: a box (middle, turn, half sizes), a cylinder or capsule along
/// its y (middle, turn, half length, radius), or a triangle (both faces drawn).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Solid {
    Box(Vec3, Quat, Vec3),
    Cyl(Vec3, Quat, f32, f32),
    Cap(Vec3, Quat, f32, f32),
    Tri(Vec3, Vec3, Vec3),
}

/// What a drawn piece is to the view: the vehicle's own, the dash's dials and glyphs (what is
/// looked at), the wheel's rim and its mark, or the rest of the dash (its housing, visor,
/// shelf, the wheel's spokes, hub and column, the bars' clamp and grips).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Vehicle,
    Dial,
    Rim,
    Dash,
    /// The driver's own arms and hands, drawn holding the wheel (D-104): they may hide the
    /// dials and the rim, never counted against the road.
    Arms,
}

#[derive(Clone, Debug)]
pub(crate) struct Piece {
    pub solid: Solid,
    pub role: Role,
    pub what: String,
    /// Glass: seen through, but a head does not go through it.
    pub glass: bool,
}

/// Where the ray from `o` along unit `d` first meets the outside of `s` (one-sided pieces: from
/// inside, nothing), and how far along it.
fn meets(s: &Solid, o: Vec3, d: Vec3) -> Option<f32> {
    match *s {
        Solid::Box(c, r, h) => {
            let inv = r.inverse();
            let (lo, ld) = (inv * (o - c), inv * d);
            let (mut t0, mut t1) = (f32::MIN, f32::MAX);
            for k in 0..3 {
                if ld[k].abs() < 1e-9 {
                    if lo[k].abs() > h[k] {
                        return None;
                    }
                    continue;
                }
                let a = (-h[k] - lo[k]) / ld[k];
                let b = (h[k] - lo[k]) / ld[k];
                t0 = t0.max(a.min(b));
                t1 = t1.min(a.max(b));
            }
            (t0 <= t1 && t0 > 0.0).then_some(t0)
        }
        Solid::Cyl(c, r, half, rad) => {
            let inv = r.inverse();
            let (lo, ld) = (inv * (o - c), inv * d);
            // the round side: x and z within the radius; the ends: y within the half length
            let a = ld.x * ld.x + ld.z * ld.z;
            let (mut t0, mut t1);
            if a < 1e-12 {
                if lo.x * lo.x + lo.z * lo.z > rad * rad {
                    return None;
                }
                t0 = f32::MIN;
                t1 = f32::MAX;
            } else {
                let b = 2.0 * (lo.x * ld.x + lo.z * ld.z);
                let cc = lo.x * lo.x + lo.z * lo.z - rad * rad;
                let disc = b * b - 4.0 * a * cc;
                if disc < 0.0 {
                    return None;
                }
                let q = disc.sqrt();
                t0 = (-b - q) / (2.0 * a);
                t1 = (-b + q) / (2.0 * a);
            }
            if ld.y.abs() < 1e-9 {
                if lo.y.abs() > half {
                    return None;
                }
            } else {
                let a = (-half - lo.y) / ld.y;
                let b = (half - lo.y) / ld.y;
                t0 = t0.max(a.min(b));
                t1 = t1.min(a.max(b));
            }
            (t0 <= t1 && t0 > 0.0).then_some(t0)
        }
        Solid::Cap(c, r, half, rad) => {
            let axis = r * Vec3::Y;
            let mut best: Option<f32> = None;
            let mut take = |t: Option<f32>| {
                if let Some(t) = t {
                    best = Some(best.map_or(t, |b: f32| b.min(t)));
                }
            };
            take(meets(&Solid::Cyl(c, r, half, rad), o, d));
            for end in [c + axis * half, c - axis * half] {
                let oc = o - end;
                let b = oc.dot(d);
                let disc = b * b - (oc.length_squared() - rad * rad);
                if disc >= 0.0 {
                    let t = -b - disc.sqrt();
                    take((t > 0.0).then_some(t));
                }
            }
            best
        }
        Solid::Tri(a, b, c) => {
            let (e1, e2) = (b - a, c - a);
            let p = d.cross(e2);
            let det = e1.dot(p);
            if det.abs() < 1e-12 {
                return None;
            }
            let inv = 1.0 / det;
            let s = o - a;
            let u = s.dot(p) * inv;
            if !(0.0..=1.0).contains(&u) {
                return None;
            }
            let q = s.cross(e1);
            let v = d.dot(q) * inv;
            if v < 0.0 || u + v > 1.0 {
                return None;
            }
            let t = e2.dot(q) * inv;
            (t > 0.0).then_some(t)
        }
    }
}

/// The parts of an object as the page draws them, in the world, named for the report.
fn parts_of(
    g: &Game,
    obj: usize,
    name: &str,
    names: &[String],
    wheels: &[Vec<Option<(Vec3, Quat)>>],
) -> Vec<Piece> {
    let o = &g.objs[obj];
    if !o.alive {
        return Vec::new();
    }
    let sheet = o.sheet.and_then(|(slot, k)| g.sheet_pose(slot, k));
    let mesh_pts = o
        .mesh
        .and_then(|car| g.beams.get(car).map(|c| c.body.drawn_points()));
    let (p, r) = match (o.fixed, &sheet, o.body, o.wheel) {
        (Some(f), _, _, _) => f,
        (None, Some((f, _)), _, _) => *f,
        (None, None, Some(b), _) => match pose(&g.world, b) {
            Some(f) => f,
            None => return Vec::new(),
        },
        (None, None, None, Some((slot, h))) => match wheels.get(slot).and_then(|v| v.get(h)) {
            Some(Some(f)) => *f,
            _ => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    let pts: Option<Vec<Vec3>> = sheet.as_ref().map(|(_, q)| q.clone()).or(mesh_pts);
    let world = |q: Vec3| p + r * q;
    let mut out = Vec::new();
    for (i, v) in o.parts.iter().enumerate() {
        let c = &v.colour;
        if c["hidden"] == true {
            continue;
        }
        let glass = !c["glass"].is_null() && c["glass"] != false;
        let what = match names.get(i) {
            Some(n) => format!("{name}'s {n}"),
            None if i == 0 => name.to_string(),
            None => format!("{name} (drawn {i})"),
        };
        let rot = r * v.rot;
        let mid = world(v.at);
        let mut push = |solid| {
            out.push(Piece {
                solid,
                role: Role::Vehicle,
                what: what.clone(),
                glass,
            })
        };
        match v.kind {
            "box" => push(Solid::Box(mid, rot, Vec3::from(v.dims))),
            "cyl" => push(Solid::Cyl(mid, rot, v.dims[0], v.dims[1])),
            "cap" => push(Solid::Cap(mid, rot, v.dims[0], v.dims[1])),
            "sheet" => {
                let (nu, nv) = (v.dims[0] as usize, v.dims[1] as usize);
                let Some(q) = pts.as_ref().filter(|q| q.len() == nu * nv) else {
                    continue;
                };
                for j in 0..nv - 1 {
                    for i in 0..nu - 1 {
                        let a = j * nu + i;
                        let (b, cc, d) = (a + 1, a + nu, a + nu + 1);
                        push(Solid::Tri(world(q[a]), world(q[cc]), world(q[b])));
                        push(Solid::Tri(world(q[b]), world(q[cc]), world(q[d])));
                    }
                }
            }
            "poly" | "beam" | "rods" => {
                // (a poly's points are its own; a beam car's are the live ones)
                let own: Vec<Vec3> = c["pts"]
                    .as_array()
                    .map(|a| {
                        a.chunks(3)
                            .map(|t| {
                                Vec3::new(
                                    t[0].as_f64().unwrap_or(0.0) as f32,
                                    t.get(1).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                                    t.get(2).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let q = if v.kind == "poly" {
                    own
                } else {
                    pts.clone().unwrap_or(own)
                };
                if v.kind == "rods" {
                    for rod in c["rods"].as_array().into_iter().flatten() {
                        let (a, b, rad) = (
                            rod[0].as_u64().unwrap_or(0) as usize,
                            rod[1].as_u64().unwrap_or(0) as usize,
                            rod[2].as_f64().unwrap_or(0.0) as f32,
                        );
                        let (Some(&a), Some(&b)) = (q.get(a), q.get(b)) else {
                            continue;
                        };
                        let (a, b) = (world(a), world(b));
                        let len = a.distance(b).max(1e-3);
                        let turn = Quat::from_rotation_arc(Vec3::Y, (b - a) / len);
                        push(Solid::Cyl((a + b) / 2.0, turn, len / 2.0, rad));
                    }
                } else {
                    let idx: Vec<usize> = c["idx"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.as_u64())
                                .map(|x| x as usize)
                                .collect()
                        })
                        .unwrap_or_default();
                    for t in idx.chunks(3) {
                        if let [a, b, cc] = *t {
                            if let (Some(&a), Some(&b), Some(&cc)) = (q.get(a), q.get(b), q.get(cc))
                            {
                                push(Solid::Tri(world(a), world(b), world(cc)));
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    out
}

// ------------------------------------------------------------------ the dash as the page builds it

/// Three.js's `Matrix4.lookAt(eye, target, up)`: its z from the target to the eye.
fn look_at(eye: Vec3, target: Vec3) -> Mat4 {
    let mut z = eye - target;
    if z.length_squared() < 1e-12 {
        z = Vec3::Z;
    }
    let z = z.normalize();
    let mut x = Vec3::Y.cross(z);
    if x.length_squared() < 1e-12 {
        x = Vec3::X;
    }
    let x = x.normalize();
    let y = z.cross(x);
    Mat4::from_cols(
        x.extend(0.0),
        y.extend(0.0),
        z.extend(0.0),
        Vec3::ZERO.extend(1.0),
    )
}

fn tv(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(Vec3::new(x, y, z))
}

fn sv(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_scale(Vec3::new(x, y, z))
}

/// A unit box (`BoxGeometry(1, 1, 1)`) placed by `m`, in the world (`frame`): as a solid.
fn unit_box(frame: Mat4, m: Mat4) -> Solid {
    let (scale, rot, at) = (frame * m).to_scale_rotation_translation();
    Solid::Box(at, rot, scale.abs() / 2.0)
}

/// What a vehicle's dash is to the view: its pieces in the world (the chassis's pose `frame`),
/// the points a driver must see on its dials, battery and gear window, and on its wheel's rim's
/// top (none if it has no wheel).
pub(crate) struct Dash {
    pub pieces: Vec<Piece>,
    pub dials: Vec<(String, Vec3)>,
    pub rim: Vec<Vec3>,
    /// The rim's middle line all round (none without a wheel), and its tube's edges.
    pub ring: Vec<Vec3>,
    pub edges: Vec<Vec3>,
}

fn dash(page: &Page, model: &str, d: &Lit, frame: Mat4) -> Dash {
    let v3 = |k: &str| d.get(k).and_then(Lit::v3);
    let n = |k: &str| d.get(k).and_then(Lit::num);
    let (e, c, w) = (
        v3("eye").expect("DASH eye"),
        v3("at").expect("DASH at"),
        n("w").expect("DASH w"),
    );
    let ebike = d.get("ebike").is_some_and(Lit::truthy);
    let bars = v3("bars");
    let ev = d.get("ev").is_some_and(Lit::truthy);
    let bike = model == "motorbike";
    let cell_w = page.c("CELL_W")[0];
    let cell_h = page.c("CELL_H")[0];
    let s = w / cell_w;
    let face = Mat4::from_translation(c) * look_at(e, c);
    // (at the wheel's or the bars' turn 0: the bars' chain `TV(B) * turn * TV(-B) * face` is `face`)
    let mut pieces = Vec::new();
    let mut piece = |solid: Solid, role: Role, what: &str| {
        pieces.push(Piece {
            solid,
            role,
            what: format!("dash: {what}"),
            glass: false,
        })
    };
    let px = |x: f32, y: f32| ((x - cell_w / 2.0) * s, (cell_h / 2.0 - y) * s);
    let on_face = |x: f32, y: f32| {
        let (a, b) = px(x, y);
        frame.transform_point3(face.transform_point3(Vec3::new(a, b, 0.0)))
    };
    // the face itself and its housing
    let face_box = |m: Mat4| unit_box(frame, face * m);
    piece(
        face_box(sv(w, w / 2.0, 0.001)),
        Role::Dial,
        "the cluster's face",
    );
    let mut dials = Vec::new();
    let round = |name: &str, at: [f32; 2], r: f32, out: &mut Vec<(String, Vec3)>| {
        out.push((format!("{name}'s middle"), on_face(at[0], at[1])));
        for k in 0..8 {
            let a = k as f32 * PI / 4.0;
            out.push((
                format!("{name} at {}°", k * 45),
                on_face(at[0] + r * a.sin(), at[1] - r * a.cos()),
            ));
        }
    };
    let rect = |name: &str, at: [f32; 2], size: [f32; 2], out: &mut Vec<(String, Vec3)>| {
        out.push((format!("{name}'s middle"), on_face(at[0], at[1])));
        for (sx, sy, corner) in [
            (-1.0, -1.0, "top left"),
            (1.0, -1.0, "top right"),
            (-1.0, 1.0, "bottom left"),
            (1.0, 1.0, "bottom right"),
        ] {
            out.push((
                format!("{name}'s {corner}"),
                on_face(at[0] + sx * size[0] * 0.5, at[1] + sy * size[1] * 0.5),
            ));
        }
    };
    if ebike {
        let b = bars.expect("the e-bike's bars");
        let dy = page.c("EB_DIGIT_Y")[0];
        for (i, x) in page.c("EB_DIGITS").into_iter().enumerate() {
            rect(
                if i == 0 { "the tens" } else { "the units" },
                [x, dy],
                [92.0, 124.0],
                &mut dials,
            );
        }
        let (at, size) = (page.c("EB_BATT_AT"), page.c("EB_BATT"));
        rect(
            "the battery",
            [at[0], at[1]],
            [size[0], size[1]],
            &mut dials,
        );
        let box_at = |m: Mat4| unit_box(frame, tv(b.x, b.y, b.z) * m);
        piece(box_at(sv(0.05, 0.04, 0.05)), Role::Dash, "the clamp");
        for sx in [-1.0f32, 1.0] {
            piece(
                box_at(tv(sx * 0.27, 0.0, 0.0) * sv(0.11, 0.036, 0.036)),
                Role::Dash,
                "a grip",
            );
        }
        piece(
            box_at(
                tv(0.0, (c.y - b.y) / 2.0, (c.z - b.z) / 2.0) * sv(0.02, (c.y - b.y).abs(), 0.02),
            ),
            Role::Dash,
            "the stalk",
        );
        piece(
            face_box(tv(0.0, 0.0, -0.012) * sv(w + 0.012, w / 2.0 + 0.012, 0.022)),
            Role::Dash,
            "the housing",
        );
        return Dash {
            pieces,
            dials,
            rim: Vec::new(),
            ring: Vec::new(),
            edges: Vec::new(),
        };
    }
    let (dl, dr, dpx) = (page.c("DIAL_L"), page.c("DIAL_R"), page.c("DIAL_PX")[0]);
    let gear = page.c("GEAR_WIN");
    if bike {
        round("the speedometer", [dl[0], dl[1]], dpx * 0.9, &mut dials);
        round("the rev counter", [dr[0], dr[1]], dpx * 0.9, &mut dials);
    } else {
        round("the speedometer", [dr[0], dr[1]], dpx * 0.9, &mut dials);
        if ev {
            let b = page.c("BATT_BOX");
            rect("the battery", [dl[0], dl[1]], [b[0], b[1]], &mut dials);
        } else {
            round("the rev counter", [dl[0], dl[1]], dpx * 0.9, &mut dials);
        }
    }
    // (a speed-only cluster, the cybercab's: its one dial, no revs and no gear, D-153)
    if d.get("speed").is_some_and(Lit::truthy) {
        dials.clear();
        let at = page.c("SPEED_DIAL");
        round("the speedometer", [at[0], at[1]], dpx * 0.9, &mut dials);
    } else {
        rect(
            "the gear",
            [gear[0], gear[1]],
            [gear[2], gear[3]],
            &mut dials,
        );
    }
    let drop = n("drop").unwrap_or(0.0);
    piece(
        face_box(tv(0.0, 0.004 - drop / 2.0, -0.026) * sv(w + 0.03, w / 2.0 + 0.03 + drop, 0.05)),
        Role::Dash,
        "the cluster's housing",
    );
    piece(
        face_box(tv(0.0, w / 4.0 + 0.02, 0.012) * sv(w + 0.03, 0.012, 0.07)),
        Role::Dash,
        "the cluster's visor",
    );
    if let Some(b) = bars {
        let box_at = |m: Mat4| unit_box(frame, tv(b.x, b.y, b.z) * m);
        piece(
            box_at(tv(0.0, -0.005, 0.01) * sv(0.2, 0.045, 0.07)),
            Role::Dash,
            "the clamp",
        );
        for sx in [-1.0f32, 1.0] {
            piece(
                box_at(tv(sx * 0.31, 0.0, 0.0) * sv(0.12, 0.042, 0.042)),
                Role::Dash,
                "a grip",
            );
        }
        piece(
            box_at(tv(0.0, 0.08, -0.01) * sv(0.04, 0.12, 0.03)),
            Role::Dash,
            "the stalk",
        );
        return Dash {
            pieces,
            dials,
            rim: Vec::new(),
            ring: Vec::new(),
            edges: Vec::new(),
        };
    }
    if let Some(Lit::Arr(sh)) = d.get("shelf") {
        let (a, z) = (
            sh[0].v3().expect("shelf at"),
            sh[1].v3().expect("shelf size"),
        );
        piece(
            unit_box(frame, tv(a.x, a.y, a.z) * sv(z.x, z.y, z.z)),
            Role::Dash,
            "the shelf",
        );
    }
    if let Some(st) = v3("stick") {
        piece(
            unit_box(frame, tv(st.x, st.y - 0.17, st.z) * sv(0.03, 0.34, 0.03)),
            Role::Dash,
            "the stick",
        );
        piece(
            unit_box(frame, tv(st.x, st.y + 0.03, st.z) * sv(0.04, 0.1, 0.04)),
            Role::Dash,
            "the stick's grip",
        );
        return Dash {
            pieces,
            dials,
            rim: Vec::new(),
            ring: Vec::new(),
            edges: Vec::new(),
        };
    }
    let (Some(wh), Some(r), Some(tilt)) = (v3("wheel"), n("r"), n("tilt")) else {
        return Dash {
            pieces,
            dials,
            rim: Vec::new(),
            ring: Vec::new(),
            edges: Vec::new(),
        };
    };
    let wm = tv(wh.x, wh.y, wh.z) * Mat4::from_rotation_x(tilt);
    // the rim, a torus (`TorusGeometry(1, 0.1)` scaled r, r, 1.1 r): as 32 capsules round it
    let ring = |a: f32| {
        frame.transform_point3(wm.transform_point3(Vec3::new(r * a.sin(), r * a.cos(), 0.0)))
    };
    const SEGS: usize = 32;
    for k in 0..SEGS {
        let (a, b) = (
            ring(k as f32 * 2.0 * PI / SEGS as f32),
            ring((k + 1) as f32 * 2.0 * PI / SEGS as f32),
        );
        let len = a.distance(b);
        piece(
            Solid::Cap(
                (a + b) / 2.0,
                Quat::from_rotation_arc(Vec3::Y, (b - a) / len),
                len / 2.0,
                0.105 * r,
            ),
            Role::Rim,
            "the wheel's rim",
        );
    }
    for a in [0.0, PI, PI * 1.5] {
        piece(
            unit_box(
                frame,
                wm * Mat4::from_rotation_z(a) * tv(r * 0.5, 0.0, 0.0) * sv(r * 0.95, 0.026, 0.012),
            ),
            Role::Dash,
            "a spoke",
        );
    }
    piece(
        unit_box(frame, wm * sv(0.1, 0.1, 0.04)),
        Role::Dash,
        "the hub",
    );
    piece(
        unit_box(frame, wm * tv(0.0, r, -0.014) * sv(0.02, 0.03, 0.01)),
        Role::Rim,
        "the wheel's mark",
    );
    piece(
        unit_box(frame, wm * tv(0.0, 0.0, 0.17) * sv(0.055, 0.055, 0.3)),
        Role::Dash,
        "the column",
    );
    // the rim's top, its front face toward the eye: the points to see, just off the rim
    let rim = [-RIM_SPREAD, 0.0, RIM_SPREAD]
        .iter()
        .map(|deg| ring(deg.to_radians()))
        .collect();
    // the rim's tube's edges too, outside, inside, toward the driver and away (the torus's tube is
    // 0.1 of its radius across the wheel, 0.11 along its axis)
    let edges = (0..64)
        .flat_map(|k| {
            let a = k as f32 * 2.0 * PI / 64.0;
            [(1.1f32, 0.0f32), (0.9, 0.0), (1.0, -0.11), (1.0, 0.11)].map(|(f, z)| {
                frame.transform_point3(wm.transform_point3(Vec3::new(
                    f * r * a.sin(),
                    f * r * a.cos(),
                    z * r,
                )))
            })
        })
        .collect();
    let ring = (0..64).map(|k| ring(k as f32 * 2.0 * PI / 64.0)).collect();
    Dash {
        pieces,
        dials,
        rim,
        ring,
        edges,
    }
}

// ------------------------------------------------------------------ the view

/// What hides a ray to `to` (or, with `to` none, along `dir` from `eye` to the road at `ground`
/// or forever), among `pieces` whose role is not `except`: the nearest such piece's name.
fn hidden_by<'a>(
    pieces: &'a [Piece],
    eye: Vec3,
    fwd: Vec3,
    dir: Vec3,
    reach: f32,
    except: &[Role],
) -> Option<&'a Piece> {
    let mut best: Option<(f32, &Piece)> = None;
    for p in pieces
        .iter()
        .filter(|p| !p.glass && !except.contains(&p.role))
    {
        let Some(t) = meets(&p.solid, eye, dir) else {
            continue;
        };
        // (nearer than the near plane, not drawn)
        if (dir * t).dot(fwd) < NEAR || t >= reach {
            continue;
        }
        if best.is_none_or(|(b, _)| t < b) {
            best = Some((t, p));
        }
    }
    best.map(|(_, p)| p)
}

/// One height of the road fan: degrees from level (down negative), the share of its width the
/// vehicle's body hides, the share the dash hides where the body leaves the road in sight, what
/// hides most of each, and the fan drawn ('#' the body, 'D' the dash, '.' the road).
#[derive(Debug, Default, Clone)]
pub(crate) struct Row {
    pub el: f32,
    pub body: f32,
    pub dash: f32,
    pub by_body: String,
    pub by_dash: String,
    pub line: String,
}

/// One driver's view, measured.
#[derive(Debug, Default)]
pub(crate) struct View {
    pub model: String,
    pub eye: Vec3,
    pub eye_known: bool,
    /// The page's `DASH.eye` against the eye measured here (m).
    pub dash_eye_off: f32,
    pub height: f32,
    /// The road fan, each height of it.
    pub rows: Vec<Row>,
    /// The road seen from this far ahead of the eye (m), and as the body alone would let it be.
    pub road_from: f32,
    pub road_from_body: f32,
    /// Each point on the dials and gear that is hidden, and by what.
    pub dials_hidden: Vec<(String, String)>,
    pub dials_n: usize,
    /// The dials' lowest and highest place in the view, degrees from its middle (down negative).
    pub dials_in_view: (f32, f32),
    pub rim_hidden: Vec<(String, String)>,
    pub rim_n: usize,
    /// Points of the rim on the screen drawn behind the cluster, and what of it.
    pub rim_behind: Vec<(String, String)>,
    /// Points on the dials and gear seen through the vehicle's glass (the cluster out past the
    /// windscreen), and which glass.
    pub dials_past_glass: Vec<(String, String)>,
    /// The share of the wheel's height on the screen, from its top down to the screen's bottom.
    pub wheel_shown: Option<f32>,
    /// The driver's head's top under whatever stands over it (m; negative, through it), and
    /// how far that top is over the eyes.
    pub head_clear: Option<f32>,
    pub head_under: String,
    pub head_rise: f32,
    /// The rim's top's lowest place in the view, degrees from its middle.
    pub rim_in_view: f32,
    pub no_dash: bool,
}

impl View {
    pub(crate) fn fails(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.eye_known {
            out.push("the page has no EYE for it".to_string());
        }
        if self.no_dash {
            out.push("the page has no DASH for it".to_string());
        }
        // a bar across the view: the body hiding a height of the road with the road in sight
        // under it
        if let Some(i) = self.rows.iter().position(|r| r.body > ROW_MOST) {
            if let Some(open) = self.rows[i..].iter().find(|r| r.body <= ROW_MOST) {
                let r = &self.rows[i];
                out.push(format!(
                    "a bar across the road {:.1}° down ({:.0}% of the fan's width, {}), the road in sight again {:.1}° down",
                    -r.el,
                    r.body * 100.0,
                    r.by_body,
                    -open.el
                ));
            }
        }
        if let Some(r) = self
            .rows
            .iter()
            .find(|r| -r.el <= HORIZON + 1e-4 && r.body > ROW_MOST)
        {
            out.push(format!(
                "the body hides the road {:.1}° down over {:.0}% of the fan's width ({})",
                -r.el,
                r.body * 100.0,
                r.by_body
            ));
        }
        let most = cluster_was(&self.model).unwrap_or(DASH_MOST);
        if let Some(r) = self
            .rows
            .iter()
            .filter(|r| r.dash > most + 1e-4)
            .max_by(|a, b| a.dash.total_cmp(&b.dash))
        {
            out.push(format!(
                "the dash hides the road {:.1}° down over {:.0}% of the fan's width where the body leaves it in sight, more than its {:.0}% ({})",
                -r.el,
                r.dash * 100.0,
                most * 100.0,
                r.by_dash
            ));
        }
        for (what, by) in &self.dials_hidden {
            out.push(format!("{what} hidden by {by}"));
        }
        for (what, by) in &self.rim_hidden {
            out.push(format!("{what} hidden by {by}"));
        }
        if let Some((what, by)) = self.dials_past_glass.first() {
            out.push(format!(
                "the cluster past the glass: {what} seen through {by} ({} points of the dials)",
                self.dials_past_glass.len()
            ));
        }
        if let Some((what, by)) = self.rim_behind.first() {
            out.push(format!(
                "the cluster over the wheel: {what} behind {by} ({} points of the rim)",
                self.rim_behind.len()
            ));
        }
        let half = FOV / 2.0;
        if self.dials_n > 0 && (self.dials_in_view.0 < -half || self.dials_in_view.1 > half) {
            out.push(format!(
                "the dials out of the view ({:.1}° to {:.1}° from its middle, the view ±{half}°)",
                self.dials_in_view.0, self.dials_in_view.1
            ));
        }
        if let Some(c) = self.head_clear.filter(|&c| c < 0.0) {
            out.push(format!(
                "the driver's head {:.3} m through {} (its top {:.3} m over the eyes)",
                -c, self.head_under, self.head_rise
            ));
        }
        if let Some(w) = self.wheel_shown.filter(|&w| w < WHEEL_SHOWN) {
            out.push(format!(
                "{:.0}% of the wheel's height on the screen, under the {:.0}% to see",
                w * 100.0,
                WHEEL_SHOWN * 100.0
            ));
        }
        if self.rim_n > 0 && self.rim_in_view < -half {
            out.push(format!(
                "the wheel's top out of the view ({:.1}° from its middle, the view ±{half}°)",
                self.rim_in_view
            ));
        }
        out
    }
}

/// The driver's view from `eye` (in the world) turned `cam` (the page's camera: it looks along
/// its -z), the vehicle's forward and up from `body` (the eye object's turn), the floor at
/// `floor_y`.
fn measure(
    model: &str,
    pieces: &[Piece],
    dash: Option<&Dash>,
    eye: Vec3,
    cam: Quat,
    body_turn: Quat,
    floor_y: f32,
    quick: bool,
) -> View {
    let fwd = cam * Vec3::NEG_Z;
    let height = eye.y - floor_y;
    let low = (height / ROAD_AHEAD).atan().to_degrees().min(ROAD_LOWEST);
    let mut view = View {
        model: model.to_string(),
        eye,
        height,
        ..View::default()
    };
    // the road: one height of the fan, each ray to the road (or level, forever): hidden by the
    // vehicle's own body, or by the dash where the body leaves it in sight
    const DASH_ROLES: [Role; 4] = [Role::Dial, Role::Rim, Role::Dash, Role::Arms];
    let row = |el: f32| {
        let (mut body, mut dash) = (0, 0);
        let (mut by_body, mut by_dash): (BTreeMap<String, usize>, BTreeMap<String, usize>) =
            Default::default();
        let mut line = String::new();
        for az in -ROAD_SIDE..=ROAD_SIDE {
            let (a, e) = ((az as f32).to_radians(), -el.to_radians());
            // (x is the vehicle's left: the fan from 25 degrees to the driver's left to 25 to
            // their right)
            let local = Vec3::new(-a.sin() * e.cos(), e.sin(), a.cos() * e.cos());
            let dir = (body_turn * local).normalize();
            let reach = if dir.y < -1e-6 {
                (eye.y - floor_y) / -dir.y
            } else {
                1e4
            };
            let hb = hidden_by(pieces, eye, fwd, dir, reach, &DASH_ROLES);
            let hd = hidden_by(pieces, eye, fwd, dir, reach, &[Role::Vehicle, Role::Arms]);
            match (hb, hd) {
                (Some(p), _) => {
                    body += 1;
                    *by_body.entry(p.what.clone()).or_default() += 1;
                    line.push('#');
                }
                (None, Some(p)) => {
                    dash += 1;
                    *by_dash.entry(p.what.clone()).or_default() += 1;
                    line.push('D');
                }
                (None, None) => line.push('.'),
            }
        }
        let most = |m: &BTreeMap<String, usize>| {
            m.iter()
                .max_by_key(|(_, n)| **n)
                .map(|(w, _)| w.clone())
                .unwrap_or_default()
        };
        let n = (2 * ROAD_SIDE + 1) as f32;
        Row {
            el: -el,
            body: body as f32 / n,
            dash: dash as f32 / n,
            by_body: most(&by_body),
            by_dash: most(&by_dash),
            line,
        }
    };
    let mut el = 0.0f32;
    while el <= low + 1e-4 {
        view.rows.push(row(el));
        el += 0.5;
    }
    // how near the road is seen: down from level until a height is hidden over more than
    // `ROW_MOST`, with the dash and by the body alone
    let near = |with_dash: bool| {
        let mut el = 0.25f32;
        while el < 60.0 {
            let r = row(el);
            if r.body + if with_dash { r.dash } else { 0.0 } > ROW_MOST {
                return height / (el - 0.25).max(0.01).to_radians().tan();
            }
            el += 0.25;
        }
        height / 60f32.to_radians().tan()
    };
    if !quick {
        view.road_from = near(true);
        view.road_from_body = near(false);
    }
    let Some(dash) = dash else {
        view.no_dash = true;
        return view;
    };
    // the dials and the gear
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for (what, at) in &dash.dials {
        let to = *at - eye;
        let dir = to.normalize();
        let up = cam * Vec3::Y;
        let deg = dir.dot(up).atan2(dir.dot(fwd)).to_degrees();
        lo = lo.min(deg);
        hi = hi.max(deg);
        if let Some(p) = hidden_by(pieces, eye, fwd, dir, to.length() - 0.003, &[Role::Dial]) {
            view.dials_hidden.push((what.clone(), p.what.clone()));
        }
        // (the cluster inside the cab: no glass between the eye and its dials)
        let glass = pieces.iter().filter(|p| p.glass).find(|p| {
            meets(&p.solid, eye, dir).is_some_and(|t| (dir * t).dot(fwd) >= NEAR && t < to.length())
        });
        if let Some(p) = glass {
            view.dials_past_glass.push((what.clone(), p.what.clone()));
        }
    }
    view.dials_n = dash.dials.len();
    view.dials_in_view = (lo, hi);
    // the wheel's top: the rim's own pieces and its mark are what is looked at
    view.rim_in_view = f32::MAX;
    for (k, at) in dash.rim.iter().enumerate() {
        let to = *at - eye;
        let dir = to.normalize();
        let deg = dir.dot(cam * Vec3::Y).atan2(dir.dot(fwd)).to_degrees();
        view.rim_in_view = view.rim_in_view.min(deg);
        let what = [
            "the rim's top, right of it",
            "the rim's top",
            "the rim's top, left of it",
        ][k.min(2)];
        if let Some(p) = hidden_by(
            pieces,
            eye,
            fwd,
            to.normalize(),
            to.length() - 0.03,
            &[Role::Rim],
        ) {
            view.rim_hidden.push((what.to_string(), p.what.clone()));
        }
    }
    view.rim_n = dash.rim.len();
    // the wheel before the cluster: no point of the rim on the screen that the body leaves in sight
    // is behind the cluster's face, housing or visor (the owner: "it seems like gauges are being
    // drawn as a layer over the steering wheel though, that isn't right")
    let (up, half) = (cam * Vec3::Y, (FOV / 2.0).to_radians().tan());
    let cluster: Vec<Piece> = pieces
        .iter()
        .filter(|p| p.what.starts_with("dash: the cluster's"))
        .cloned()
        .collect();
    let n = dash.ring.len() as f32;
    let points = dash
        .ring
        .iter()
        .enumerate()
        .chain(dash.edges.iter().enumerate().map(|(k, q)| (k / 4, q)));
    for (k, q) in points {
        let to = *q - eye;
        let on_screen = to.dot(fwd) > 0.0 && to.dot(up) / to.dot(fwd) / half >= -1.0;
        let dir = to.normalize();
        let reach = to.length() - 0.03;
        if on_screen
            && hidden_by(
                pieces,
                eye,
                fwd,
                dir,
                reach,
                &[Role::Dial, Role::Rim, Role::Dash, Role::Arms],
            )
            .is_none()
        {
            if let Some(p) = hidden_by(&cluster, eye, fwd, dir, reach, &[]) {
                let deg = (k as f32 * 360.0 / n).round();
                view.rim_behind
                    .push((format!("the rim {deg}° round from its top"), p.what.clone()));
            }
        }
    }
    // how much of the wheel's height is on the screen above its bottom edge (the view's height
    // is the same at any width: the page keeps its 72 degrees up and down)
    view.wheel_shown = wheel_shown(&dash.ring, eye, cam);
    view
}

/// The share of a wheel's own height (its rim's middle line, `ring`, round from its top), from its
/// top down, that is all over the screen's bottom edge, seen from `eye` turned `cam`: the top
/// quarter is the rim within 60 degrees of its top. None without a wheel.
fn wheel_shown(ring: &[Vec3], eye: Vec3, cam: Quat) -> Option<f32> {
    if ring.is_empty() {
        return None;
    }
    let (up, fwd) = (cam * Vec3::Y, cam * Vec3::NEG_Z);
    let half = (FOV / 2.0).to_radians().tan();
    // (the ring runs round from the rim's top; each point's share of the wheel's own height down
    // from its top, and whether it is over the screen's bottom edge)
    let n = ring.len() as f32;
    let shown = ring
        .iter()
        .enumerate()
        .filter(|(_, q)| {
            let d = **q - eye;
            d.dot(fwd) <= 0.0 || d.dot(up) / d.dot(fwd) / half < -1.0
        })
        .map(|(k, _)| (1.0 - (k as f32 * 2.0 * PI / n).cos()) / 2.0)
        .fold(1.0f32, f32::min);
    Some(shown)
}

/// The camera as the page turns it in first person: the eye object's turn, then `VIEW_DIP`
/// down and half a turn (`Euler(dip, PI, 0, 'YXZ')`).
fn camera_turn(body: Quat, dip: f32) -> Quat {
    body * Quat::from_rotation_y(PI) * Quat::from_rotation_x(dip)
}

/// A driver in a vehicle: what is drawn of the vehicle (its dash not yet), its chassis's pose (the
/// frame its dash is posed in, scaled by the size the car was made at), the camera's place and turn, the eye object's turn.
pub(crate) struct Scene {
    pub model: String,
    pub pieces: Vec<Piece>,
    pub frame: Mat4,
    pub eye: Vec3,
    pub cam: Quat,
    pub turn: Quat,
    pub eye_known: bool,
    /// The top of the driver's drawn head (its mesh as posed), and the head's middle.
    pub head: Option<(Vec3, Vec3)>,
}

impl Scene {
    /// Its view with the dash `d` (the page's entry, or another to try).
    fn view(&self, page: &Page, d: Option<&Lit>, quick: bool) -> View {
        let d = d.map(|d| dash(page, &self.model, d, self.frame));
        let mut pieces = self.pieces.clone();
        if let Some(d) = &d {
            pieces.extend(d.pieces.iter().cloned());
        }
        let mut view = measure(
            &self.model,
            &pieces,
            d.as_ref(),
            self.eye,
            self.cam,
            self.turn,
            FLOOR.y,
            quick,
        );
        view.eye_known = self.eye_known;
        let room = self.headroom();
        view.head_clear = room.as_ref().map(|r| r.0);
        view.head_under = room.map(|r| r.1).unwrap_or_default();
        view.head_rise = self
            .head
            .map_or(0.0, |(top, _)| (top - self.eye).dot(self.turn * Vec3::Y));
        view
    }

    /// How far the top of the driver's drawn head is under whatever of the vehicle stands over
    /// it (m; negative, through it): along the vehicle's up through the eye and through the
    /// head's middle, from `NECK` under the eye up, against every drawn part of the vehicle, glass
    /// too, but a bike's rider, which is the driver. `None` with nothing over the head.
    fn headroom(&self) -> Option<(f32, String)> {
        let (top, mid) = self.head?;
        let up = self.turn * Vec3::Y;
        // where the head's top is along each line, from where the line starts
        let head = NECK + (top - self.eye).dot(up).max(0.0);
        let mut least: Option<(f32, String)> = None;
        for at in [self.eye, mid] {
            // (each line starts `NECK` under the eye's height)
            let from = at + up * ((self.eye - at).dot(up) - NECK);
            for p in self
                .pieces
                .iter()
                .filter(|p| !p.what.starts_with("rider") && p.role != Role::Arms)
            {
                if let Some(t) = meets(&p.solid, from, up) {
                    let clear = t - head;
                    if std::env::var("SIGHT_DEBUG").is_ok() {
                        let inv = self.frame.inverse();
                        println!(
                            "ROOF {} {}: from {:?} t {t:.3} head {head:.3}; eye {:?} solid {:?}",
                            self.model,
                            p.what,
                            inv.transform_point3(from),
                            inv.transform_point3(self.eye),
                            p.solid
                        );
                    }
                    if least.as_ref().is_none_or(|(l, _)| clear < *l) {
                        least = Some((clear, p.what.clone()));
                    }
                }
            }
        }
        least
    }
}

/// The models to measure: `SIGHT_MODELS=a,b`, or every one a player can drive.
fn models() -> Vec<String> {
    match std::env::var("SIGHT_MODELS") {
        Ok(s) if !s.trim().is_empty() => s.split(',').map(|m| m.trim().to_string()).collect(),
        _ => crate::seatdemo::drivable(&repo_root()),
    }
}

/// Each drivable model driven as the game puts a player in, its view measured from the eye the
/// page places.
pub(crate) fn views() -> Vec<View> {
    let page = Page::read();
    scenes(&page, &models())
        .iter()
        .map(|sc| {
            let mut v = sc.view(&page, page.dash(&sc.model), false);
            v.dash_eye_off = page
                .dash(&sc.model)
                .and_then(|d| d.get("eye").and_then(Lit::v3))
                .map_or(0.0, |de| sc.frame.transform_point3(de).distance(sc.eye));
            v
        })
        .collect()
}

/// Each of `models` made new on the floor, settled, a player put in as the game puts one in.
pub(crate) fn scenes(page: &Page, models: &[String]) -> Vec<Scene> {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    for _ in 0..models.len() {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        g.join(tx);
    }
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(150.0, 1.0, 150.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(FLOOR.x, -1.0, FLOOR.z))
                .friction(0.9),
        )
        .unwrap();
    g.step();
    // each one on its spot, 30 m apart, facing +z
    enum Made {
        Jolt(usize),
        Beam(usize),
    }
    let mut made = Vec::new();
    for (i, model) in models.iter().enumerate() {
        let at = FLOOR
            + Vec3::new(
                -120.0 + 40.0 * (i % 7) as f32,
                0.0,
                -120.0 + 40.0 * (i / 7) as f32,
            );
        if beamcar::BEAM_MODELS.contains(&model.as_str()) {
            let m: &'static str = Box::leak(model.clone().into_boxed_str());
            made.push(Made::Beam(g.spawn_beam(m, at + Vec3::Y * 0.6, 0.0)));
            continue;
        }
        let mut file =
            vehicle::load(&repo_root().join(vehicle::model_path(model))).expect("a file");
        tune(&mut file);
        let m: &'static str = Box::leak(model.clone().into_boxed_str());
        let slot = g.vehs.len();
        let slot = g
            .spawn_vehicle(m, file, slot as u32 + 1, at, 0.0, false, None)
            .expect("made");
        made.push(Made::Jolt(slot));
    }
    for _ in 0..90 {
        g.step();
    }
    for (k, m) in made.iter().enumerate() {
        match *m {
            Made::Jolt(slot) => g.enter_running(k, slot).expect("in it"),
            Made::Beam(car) => g.enter_beam_running(k, car),
        }
    }
    for _ in 0..30 {
        g.step();
    }
    for v in g.vehs.iter_mut() {
        v.built.pose_wheels(&g.world, &mut v.rec);
    }
    let wheels: Vec<Vec<Option<(Vec3, Quat)>>> = g
        .vehs
        .iter()
        .map(|v| v.rec.tracked().into_iter().map(|t| t.pose).collect())
        .collect();
    let mut out = Vec::new();
    for (k, (model, m)) in models.iter().zip(&made).enumerate() {
        let eye_obj = g.players[k].eye.expect("an eye");
        let (ep, er) = match (g.objs[eye_obj].fixed, g.objs[eye_obj].body) {
            (Some(f), _) => f,
            (None, Some(b)) => pose(&g.world, b).expect("the eye's body"),
            _ => panic!("{model}: the eye has no pose"),
        };
        let (offset, known) = page.eye(model);
        let eye = ep + er * offset;
        let cam = camera_turn(er, page.dip(model));
        // what is drawn of it, and its dash in its chassis's frame (the page's `dashV`)
        let mut pieces = Vec::new();
        let frame = match *m {
            Made::Jolt(slot) => {
                let v = &g.vehs[slot];
                for &o in &v.objs {
                    if Some(o) == g.players[k].eye
                        && g.objs[o].parts.iter().all(|p| p.colour["hidden"] == true)
                    {
                        continue;
                    }
                    let name = match (g.objs[o].body, g.objs[o].wheel, g.objs[o].sheet) {
                        (_, _, Some((_, i))) => format!("sheet {i}"),
                        (Some(b), _, _) if b == v.built.chassis => "the chassis".to_string(),
                        (Some(b), _, _) => v
                            .built
                            .panels
                            .iter()
                            .find(|p| p.body == b)
                            .map_or("a part".to_string(), |p| p.id.clone()),
                        (None, Some(_), _) => "a wheel".to_string(),
                        _ => "a part".to_string(),
                    };
                    pieces.extend(parts_of(&g, o, &name, &[], &wheels));
                }
                let (cp, cr) = pose(&g.world, v.built.chassis).expect("its chassis");
                // (scaled as the page's `dashV` is, by the size the car was made at, carscale)
                Mat4::from_scale_rotation_translation(Vec3::splat(v.file.made_at()), cr, cp)
            }
            Made::Beam(car) => {
                let c = &g.beams[car];
                // (its parts by colour, faces then rods, as `spawn_beam` makes them)
                let mut names = Vec::new();
                for (k, colour) in c.body.colours.iter().enumerate() {
                    if c.body
                        .faces
                        .iter()
                        .chain(&c.body.decals)
                        .any(|f| f.colour as usize == k)
                    {
                        names.push(colour.clone());
                    }
                    if c.body.rods.iter().any(|r| r.colour as usize == k) {
                        names.push(format!("{colour} rods"));
                    }
                }
                pieces.extend(parts_of(&g, c.obj, "its body", &names, &wheels));
                for &w in &c.wheels {
                    pieces.extend(parts_of(&g, w, "a wheel", &[], &wheels));
                }
                for &(s, _) in &c.seats {
                    pieces.extend(parts_of(&g, s, "a seat", &[], &wheels));
                }
                let (fp, fr) = c.body.frame();
                Mat4::from_rotation_translation(fr, fp)
            }
        };
        // the driver's drawn head as posed (as `seats::heads_sit_under_the_roofs` reads it): its
        // mesh's highest point and its middle
        let head = g.players[k].stride.pose.as_ref().and_then(|posed| {
            let (c, r) = posed[h::HEAD];
            let mesh = g.pkit.as_ref()?.meshes[h::HEAD].and_then(|m| g.zrec.mesh(m as usize))?;
            let up = er * Vec3::Y;
            let top = mesh
                .vertices
                .iter()
                .map(|(v, _)| c + r * *v)
                .max_by(|a, b| a.dot(up).total_cmp(&b.dot(up)))?;
            Some((top, c))
        });
        // the driver's arms and hands as the page draws them at a wheel (their meshes as posed)
        if let (Some(posed), Some(kit)) = (g.players[k].stride.pose.as_ref(), g.pkit.as_ref()) {
            for name in ["upper_arm_l", "forearm_l", "upper_arm_r", "forearm_r"] {
                let Some(i) = h::PARTS.iter().position(|p| p.name == name) else {
                    continue;
                };
                let (c, r) = posed[i];
                let Some(mesh) = kit.meshes[i].and_then(|m| g.zrec.mesh(m as usize)) else {
                    continue;
                };
                let at = |n: u32| c + r * mesh.vertices[n as usize].0;
                for f in &mesh.faces {
                    pieces.push(Piece {
                        solid: Solid::Tri(at(f[0]), at(f[1]), at(f[2])),
                        role: Role::Arms,
                        what: format!("the driver's {}", name.replace('_', " ")),
                        glass: false,
                    });
                }
            }
        }
        out.push(Scene {
            model: model.clone(),
            pieces,
            frame,
            eye,
            cam,
            turn: er,
            eye_known: known,
            head,
        });
    }
    out
}

/// D-153: from the driver's seat of every vehicle, new, the road ahead, every dial, the battery
/// and the gear, and the steering wheel's top are in sight (the bars above).
#[test]
fn sightlines_every_driver_sees_the_road_the_dials_and_the_wheel() {
    let views = views();
    let mut failed = Vec::new();
    for v in &views {
        let fails = v.fails();
        let worst_dash = v
            .rows
            .iter()
            .max_by(|a, b| a.dash.total_cmp(&b.dash))
            .cloned()
            .unwrap_or_default();
        println!(
            "SIGHT {:<10} eye {:.3},{:.3},{:.3} ({:.2} m over the road; the page's DASH eye {:.3} m off) the road seen from {:.1} m ahead ({:.1} m by the body alone), the dash hiding at most {:.0}% of the fan's width ({:.1}° down); dials {} of {} hidden, {:.1}° to {:.1}° in the view; rim {} of {} hidden, {:.1}° in the view; the head's top {} under what is over it; the wheel {} on the screen: {}",
            v.model,
            v.eye.x,
            v.eye.y,
            v.eye.z,
            v.height,
            v.dash_eye_off,
            v.road_from,
            v.road_from_body,
            worst_dash.dash * 100.0,
            -worst_dash.el,
            v.dials_hidden.len(),
            v.dials_n,
            v.dials_in_view.0,
            v.dials_in_view.1,
            v.rim_hidden.len(),
            v.rim_n,
            v.rim_in_view,
            v.head_clear.map_or("nothing".to_string(), |c| format!(
                "{c:.3} m ({})",
                v.head_under
            )),
            v.wheel_shown
                .map_or("none".to_string(), |w| format!("{:.0}%", w * 100.0)),
            if fails.is_empty() {
                "clear".to_string()
            } else {
                fails.join("; ")
            }
        );
        if !fails.is_empty() {
            for r in &v.rows {
                println!("  {:>5.1}° {} {} {}", r.el, r.line, r.by_body, r.by_dash);
            }
            failed.push(format!("{}: {}", v.model, fails.join("; ")));
        }
    }
    assert!(failed.is_empty(), "blocked views:\n{}", failed.join("\n"));
}

/// The owner (2026-11-12, on dev): "the roadster dash not lining up or even not appearing at
/// all". The page draws each model's cluster into its cell of one atlas, in turn, so two models
/// given one cell show whichever was drawn last (the cybercab's one dial had taken the
/// roadster's cell). Every model with a dash has a cell of its own on the atlas, clear of the
/// glyphs; models share one only where their clusters are drawn the same (the police car the
/// sedan's).
#[test]
fn sightlines_no_two_clusters_share_an_atlas_cell() {
    let page = Page::read();
    let faces = &page.tables["DASH_FACES"];
    let num = |t: &str, m: &str| page.tables[t].get(m).and_then(Lit::num);
    let flag = |m: &str, k: &str| page.dash(m).and_then(|d| d.get(k)).is_some_and(Lit::truthy);
    // what a model's cluster is drawn with: as `cluster()` reads it
    let face = |m: &str| {
        let bike = m == "motorbike";
        format!(
            "ebike {} bike {bike} red {} mph {} ev {} air {} speed {}",
            flag(m, "ebike"),
            num("RED_RPM", m).unwrap_or(6000.0),
            if bike {
                180.0
            } else {
                num("MPH_TOP", m).unwrap_or(120.0)
            },
            flag(m, "ev"),
            flag(m, "air"),
            flag(m, "speed"),
        )
    };
    let (px, cw, ch) = (
        page.c("DASH_PX")[0],
        page.c("CELL_W")[0],
        page.c("CELL_H")[0],
    );
    let (glyph, glyph_y) = (page.c("GLYPH")[0], page.c("GLYPH_Y")[0]);
    // (the atlas as tall as `DASH_H`; cells `VARIANT_CELLS` kept for factory-built cars' own
    // clusters, drawn as they come, D-153's addition)
    let high = page.c("DASH_H")[0];
    let variants = page.c("VARIANT_CELLS");
    let (v0, v1) = (variants[0] as usize, variants[1] as usize);
    let per_row = (px / cw) as usize;
    let glyph_rows = page.glyphs.div_ceil((px / glyph) as usize) as f32;
    let (glyph_top, glyph_end) = (glyph_y, glyph_y + glyph_rows * glyph);
    let mut problems = Vec::new();
    let mut cells: BTreeMap<usize, Vec<(String, String)>> = BTreeMap::new();
    for model in page.tables["DASH"].keys() {
        match faces.get(model).and_then(Lit::num) {
            None => problems.push(format!("{model}: a dash but no atlas cell")),
            Some(p) if p < 0.0 || p.fract() != 0.0 => problems.push(format!("{model}: cell {p}")),
            Some(p) => {
                let p = p as usize;
                let top = (p / per_row) as f32 * ch;
                if top + ch > high {
                    problems.push(format!("{model}: cell {p} past the atlas"));
                } else if top < glyph_end && top + ch > glyph_top {
                    problems.push(format!("{model}: cell {p} over the glyphs"));
                } else if (v0..v1).contains(&p) {
                    problems.push(format!("{model}: cell {p}, a factory-built car's"));
                }
                cells
                    .entry(p)
                    .or_default()
                    .push((model.clone(), face(model)));
            }
        }
    }
    for (p, models) in &cells {
        let (first, f0) = &models[0];
        for (m, f) in &models[1..] {
            if f != f0 {
                problems.push(format!("cell {p}: {first} ({f0}) and {m} ({f})"));
            }
        }
    }
    let over_glyphs = |p: usize| {
        let top = (p / per_row) as f32 * ch;
        top < glyph_end && top + ch > glyph_top
    };
    if v1 <= v0 || (v1 - 1) / per_row * ch as usize + ch as usize > high as usize {
        problems.push(format!(
            "the factory-built cars' cells {v0} to {v1} past the atlas"
        ));
    }
    if let Some(p) = (v0..v1).find(|&p| over_glyphs(p)) {
        problems.push(format!("the factory-built cars' cell {p} over the glyphs"));
    }
    let free: Vec<usize> = (0..per_row * (high / ch) as usize)
        .filter(|&p| !cells.contains_key(&p) && !over_glyphs(p) && !(v0..v1).contains(&p))
        .collect();
    eprintln!(
        "sightlines: {} clusters in {} atlas cells, {} kept for factory-built cars; cells free: {free:?}",
        cells.values().map(Vec::len).sum::<usize>(),
        cells.len(),
        v1.saturating_sub(v0)
    );
    assert!(
        problems.is_empty(),
        "the dash atlas:\n{}",
        problems.join("\n")
    );
}

/// The owner, of a gold electric track car from the factory (2026-11-13): "the track car dash [was]
/// stick shift ice, not battery electric. so looks like the factory should also reprogram the
/// dash's boards for custom cars". What the server tells the page of a factory-built car's dash
/// (`Spec::dash`): an electric motor put in (the battery and the speedometer, no rev counter), a
/// diesel's red line (a share of the engine's), the speed at the red line in its top gear (a share
/// of the stock car's: the gearing's and the diesel's); nothing for a car as it comes or for
/// numbers that leave the dash alone (the engine's torque, the springs, the ride, the tyres).
#[test]
fn sightlines_a_factory_built_cars_dash_follows_its_spec() {
    use crate::factory::{GEARING, POWER, Spec};
    let named = |power: &str, gearing: &str| {
        Spec::named(None, Some(gearing), None).with(None, None, Some(power))
    };
    assert_eq!(Spec::plain().dash(false), None, "a car as it comes");
    let tuned =
        Spec::named(Some("race"), None, Some("stiff")).with(Some("low"), Some("soft"), None);
    assert_eq!(
        tuned.dash(false),
        None,
        "an engine, springs, ride and tyres alone"
    );
    let mut problems = Vec::new();
    for (power, _) in POWER {
        for (gearing, _, ratio) in GEARING {
            for electric in [false, true] {
                let got = named(power, gearing).dash(electric);
                // (a model with an electric motor of its own is built electric whatever is asked)
                let ev = power == "electric" && !electric;
                let red = if power == "diesel" && !electric {
                    0.65
                } else {
                    1.0
                };
                let top = red / ratio;
                let want = (ev || red != 1.0 || top != 1.0).then_some((ev, red, top));
                let close = match (got, want) {
                    (Some(a), Some(b)) => {
                        a.0 == b.0 && (a.1 - b.1).abs() < 1e-4 && (a.2 - b.2).abs() < 1e-4
                    }
                    (a, b) => a == b,
                };
                if !close {
                    problems.push(format!(
                        "{power}, {gearing} gearing, electric {electric}: {got:?}, want {want:?}"
                    ));
                }
            }
        }
    }
    assert!(
        problems.is_empty(),
        "the factory's dash:\n{}",
        problems.join("\n")
    );
}

/// Every model the factory's line builds, given an electric motor (its cluster a battery and a
/// speedometer, as the cyber truck's, D-153's addition): the battery, the speedometer and the gear
/// window in plain sight from its seat, in the view's height, none through its glass.
#[test]
fn sightlines_a_factory_electric_cars_battery_is_in_sight() {
    let page = Page::read();
    let line: Vec<String> = crate::factory::line_models()
        .iter()
        .map(|(m, _)| m.to_string())
        .filter(|m| {
            page.dash(m).is_some_and(|d| {
                !["ev", "ebike", "speed"]
                    .iter()
                    .any(|k| d.get(k).is_some_and(Lit::truthy))
            })
        })
        .collect();
    let mut failed = Vec::new();
    for sc in scenes(&page, &line) {
        let d = with(page.dash(&sc.model).expect("a dash"), "ev", Lit::Bool(true));
        let v = sc.view(&page, Some(&d), true);
        let half = FOV / 2.0;
        let mut fails: Vec<String> = v
            .dials_hidden
            .iter()
            .map(|(what, by)| format!("{what} hidden by {by}"))
            .collect();
        if v.dials_in_view.0 < -half || v.dials_in_view.1 > half {
            fails.push(format!(
                "the dials out of the view ({:.1}° to {:.1}°)",
                v.dials_in_view.0, v.dials_in_view.1
            ));
        }
        if let Some((what, by)) = v.dials_past_glass.first() {
            fails.push(format!("{what} seen through {by}"));
        }
        eprintln!(
            "SIGHT electric {:<9} dials {} of {} hidden, {:.1}° to {:.1}° in the view",
            sc.model,
            v.dials_hidden.len(),
            v.dials_n,
            v.dials_in_view.0,
            v.dials_in_view.1
        );
        if !fails.is_empty() {
            failed.push(format!("{}: {}", sc.model, fails.join("; ")));
        }
    }
    eprintln!(
        "sightlines: {} models the line builds, electric",
        line.len()
    );
    assert!(
        failed.is_empty(),
        "electric clusters:\n{}",
        failed.join("\n")
    );
}

/// `d` with `key` set to `v`.
fn with(d: &Lit, key: &str, v: Lit) -> Lit {
    let Lit::Obj(kv) = d else {
        return d.clone();
    };
    let mut kv = kv.clone();
    match kv.iter_mut().find(|(k, _)| k == key) {
        Some(e) => e.1 = v,
        None => kv.push((key.to_string(), v)),
    }
    Lit::Obj(kv)
}

fn arr3(v: Vec3) -> Lit {
    Lit::Arr(vec![Lit::Num(v.x), Lit::Num(v.y), Lit::Num(v.z)])
}

/// For placing a dash (D-153): for each model whose view fails by its dash, the least move of its
/// cluster (up or down, nearer or further) and of its wheel (up, down, back) that clears it, printed
/// as the page's numbers. `SIGHT_MODELS` as above.
#[test]
#[ignore]
fn sightlines_place_dashes() {
    let page = Page::read();
    for mut sc in scenes(&page, &models()) {
        // (the arms follow the wheel wherever it goes: the main test sees them where it is)
        sc.pieces.retain(|p| p.role != Role::Arms);
        let Some(d0) = page.dash(&sc.model) else {
            continue;
        };
        let v0 = sc.view(&page, Some(d0), true);
        if v0.fails().is_empty() {
            println!("PLACE {:<10} clear as it is", sc.model);
            continue;
        }
        let at = d0.get("at").and_then(Lit::v3).expect("at");
        let drop = d0.get("drop").and_then(Lit::num).unwrap_or(0.0);
        let wheel = d0.get("wheel").and_then(Lit::v3);
        let mut tries = Vec::new();
        let tilt = d0.get("tilt").and_then(Lit::num);
        // the wheel's moves: up and down, back and on, laid back or up; the least first, and only
        // those that leave its top quarter on the screen
        let mut wheel_moves = vec![(0.0f32, 0.0f32, 0.0f32)];
        if let (Some(w), Some(t)) = (wheel, tilt) {
            wheel_moves.clear();
            // (`SIGHT_PLACE_WIDE`: the wheel down as well, further on, laid back or up more)
            let wide = std::env::var("SIGHT_PLACE_WIDE").is_ok();
            let (kys, wdzs, dts): (Vec<i32>, Vec<f32>, Vec<f32>) = if wide {
                (
                    (-10..=15).collect(),
                    vec![0.0, -0.05, 0.05, -0.1, 0.1, 0.15, 0.2, 0.25, 0.3],
                    vec![0.0, 0.15, 0.25, -0.1, -0.2, -0.25, -0.4],
                )
            } else {
                (
                    (-3..=15).collect(),
                    vec![0.0, -0.05, 0.05, -0.1, 0.1, 0.15],
                    vec![0.0, 0.25, -0.2],
                )
            };
            for &ky in &kys {
                for &wdz in &wdzs {
                    for &dt in &dts {
                        let wdy = 0.02 * ky as f32;
                        let d = with(
                            &with(d0, "wheel", arr3(w + Vec3::new(0.0, wdy, wdz))),
                            "tilt",
                            Lit::Num(t + dt),
                        );
                        let ring = dash(&page, &sc.model, &d, sc.frame).ring;
                        if wheel_shown(&ring, sc.eye, sc.cam).is_some_and(|f| f >= WHEEL_SHOWN) {
                            wheel_moves.push((wdy, wdz, dt));
                        }
                    }
                }
            }
        }
        for &(wdy, wdz, dt) in &wheel_moves {
            for cdz in [0.0f32, -0.05, 0.05, 0.1] {
                for k in -50..=12 {
                    let dy = -0.005 * k as f32;
                    let cost =
                        dy.abs() + cdz.abs() + 2.0 * (wdy.abs() + wdz.abs()) + 0.2 * dt.abs();
                    tries.push((cost, dy, cdz, wdy, wdz, dt));
                }
            }
        }
        tries.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut found = None;
        for &(_, dy, cdz, wdy, wdz, dt) in &tries {
            let mut d = with(d0, "at", arr3(at + Vec3::new(0.0, dy, cdz)));
            // (its housing reaching down as far as it did: its foot is `drop` under the cluster)
            if drop > 0.0 || dy > 0.0 {
                d = with(&d, "drop", Lit::Num((drop + dy).max(0.0)));
            }
            if let Some(w) = wheel {
                d = with(&d, "wheel", arr3(w + Vec3::new(0.0, wdy, wdz)));
            }
            if let Some(t) = tilt {
                d = with(&d, "tilt", Lit::Num(t + dt));
            }
            let v = sc.view(&page, Some(&d), true);
            // (`SIGHT_ROAD_MOST=m`: the road seen, dash and all, from no further than m ahead)
            let road_ok = || {
                std::env::var("SIGHT_ROAD_MOST")
                    .ok()
                    .and_then(|m| m.parse::<f32>().ok())
                    .is_none_or(|m| sc.view(&page, Some(&d), false).road_from <= m)
            };
            if v.fails().is_empty() && road_ok() {
                found = Some((
                    dy,
                    cdz,
                    wdy,
                    wdz,
                    at + Vec3::new(0.0, dy, cdz),
                    (drop + dy).max(0.0),
                    dt,
                ));
                break;
            }
        }
        match found {
            Some((dy, cdz, wdy, wdz, a, dr, dt)) => println!(
                "PLACE {:<10} cluster {:+.3} up {:+.3} on: at [{:.3}, {:.3}, {:.3}] drop {:.3}; wheel {:+.3} up {:+.3} on, tilt {:+.2}{}",
                sc.model,
                dy,
                cdz,
                a.x,
                a.y,
                a.z,
                dr,
                wdy,
                wdz,
                dt,
                wheel.map_or(String::new(), |w| format!(
                    ": [{:.3}, {:.3}, {:.3}]",
                    w.x,
                    w.y + wdy,
                    w.z + wdz
                ))
            ),
            None => println!(
                "PLACE {:<10} none found: {}",
                sc.model,
                v0.fails().join("; ")
            ),
        }
    }
}
