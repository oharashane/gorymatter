//! What else in the town moves and breaks (D-102; `city.rs` marks them as it makes them): the
//! parking lots' floodlights, the corners' signals, the phone booths, the shops' sign boards and
//! awnings, the tall signs on the buildings' fronts, the parks' benches and trees, the petrol
//! pumps, the masts and boxes on the roofs and the blocks of rubble.
//!
//! The owner, 2026-11-04: "lets look into make more things in the world
//! destructible/physics/able, all lamps/posts, signs, everything sticking or protuding from a
//! wall. some can be very heavy and tight, some can be loose and light, but i want to move
//! toward extreme destructability. like the big blocks of debris in places already in the map,
//! those should definitely be movable".
//!
//! Each is a body with a mass and a hold on the world: a weld at its foot or its back that
//! gives, as a lamp's post's does (D-29), above a force or a torque averaged over three ticks;
//! or none, free and heavy. All start asleep and wake only when something touches them. A lit
//! one's lights are baked in the city until its weld gives; then they go out (`dead_lights`, a
//! `gave` event), and the page draws its glow dark and its halos gone.

use super::*;
use city::{Shaped, Thing, ThingProp};
use gmat::thing::{self, ThingFile};

/// How heavy a kind is: a mass, or a density over what it is drawn as.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Mass {
    Kg(f32),
    PerM3(f32),
}

/// How a kind is made, from its file (D-127): its mass, what its hold gives under (N and N·m,
/// averaged over three ticks; none: free), its friction, what it sounds like, and whether its
/// lights are its own (the `lamp` behaviour: baked in the town until its hold gives).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spec {
    pub(crate) mass: Mass,
    pub(crate) hold: Option<(f32, f32)>,
    pub(crate) friction: f32,
    pub(crate) mat: &'static str,
    pub(crate) lamp: bool,
    /// What it burns as, if it burns (D-188).
    pub(crate) fuel: Option<&'static str>,
}

impl Spec {
    /// A thing file's numbers.
    pub(crate) fn of(file: &ThingFile) -> Spec {
        Spec {
            mass: match (file.mass, file.density) {
                (Some(m), _) => Mass::Kg(m),
                (None, Some(d)) => Mass::PerM3(d),
                // (the parts' own: the file's mass over its parts as built)
                (None, None) => Mass::Kg(file.build(&[]).map(|b| file.mass_of(&b)).unwrap_or(1.0)),
            },
            hold: file.hold(),
            friction: file.friction,
            mat: file.material(),
            lamp: file.lamp().is_some(),
            fuel: file.fuel(),
        }
    }
}

/// A kind's spec, read from its file by name (`things/<file>.toml`, read again when it has
/// changed on disk: D-127, at a spawn and never every tick).
pub(crate) fn spec(k: Thing) -> Result<Spec, String> {
    Ok(Spec::of(&*thing::library().get(k.file())?))
}

/// A thing's collision is drawn this much in on every side (m): what hangs on a wall or stands
/// on the ground never starts touching it.
pub(crate) const INSET: f32 = 0.01;

/// A thing that moves and breaks: its kind, object and body, its weld (none: free, or given
/// way), the weld's force and torque the last three ticks, its lights (baked until it gives).
pub(crate) struct Fixture {
    pub(crate) kind: Thing,
    pub(crate) obj: usize,
    pub(crate) body: BodyId,
    pub(crate) weld: Option<ConstraintId<FixedConstraint>>,
    pub(crate) recent: VecDeque<(f32, f32)>,
    pub(crate) lights: Vec<usize>,
    /// What its weld gives under (N, N·m).
    pub(crate) hold: Option<(f32, f32)>,
    /// A tall one's feet (a pole, a trunk; the billboard's two posts), standing: smart zombies
    /// see it there while it is held, as a lamp's post, not by the bounds of what it holds out
    /// over the street (D-89).
    pub(crate) feet: Vec<Vec3>,
    /// Where it is held (its anchor, unturned), the lights it carries and the box it fills there
    /// (world, low and high corners): what a board that stands itself up again goes back to
    /// (D-157's addition, `MENDS`).
    pub(crate) anchor: Option<Vec3>,
    pub(crate) own_lights: Vec<usize>,
    pub(crate) home_box: (Vec3, Vec3),
    /// The tick it was first seen knocked down or shot out, while it is.
    pub(crate) down_since: Option<u64>,
    /// The lot or the plot it belongs to (D-176): it goes when its plot is re-made.
    pub(crate) owner: Option<city::Owner>,
}

/// What stands itself up again a minute after it is knocked down or its screen shot out (D-157's
/// addition; the owner: "also if the record billboards get knocked over, they should fix
/// themselves after a minute"): the race track's lap records boards and its timing tower, and its
/// start gantry and photo finish board too (asked for after).
pub(crate) const MENDS: [Thing; 8] = [
    Thing::LapBoard,
    Thing::RecordBoard,
    Thing::TimingTower,
    Thing::StartGantry,
    Thing::PhotoBoard,
    // (and the robots' broadcast screens, D-178: they boot as they stand)
    Thing::BroadcastRoof,
    Thing::BroadcastWall,
    Thing::HighwayGantry,
];
/// How long it lies before it is stood up (60 s).
pub(crate) const MEND_TICKS: u64 = 60 * 60;
/// How often the boards are looked at (0.5 s).
const MEND_EVERY: u64 = 30;
/// How far round its box at home nobody may stand for it to be stood up (m).
const MEND_ROOM: f32 = 0.5;

/// A thing's mass, kg, over its shapes as drawn.
pub(crate) fn mass_of(sp: &Spec, shapes: &[Shaped]) -> f32 {
    match sp.mass {
        Mass::Kg(m) => m,
        Mass::PerM3(d) => {
            let v: f32 = shapes
                .iter()
                .map(|s| {
                    if s.cyl {
                        std::f32::consts::PI * s.half.x * s.half.x * 2.0 * s.half.y
                    } else {
                        8.0 * s.half.x * s.half.y * s.half.z
                    }
                })
                .sum();
            (d * v).max(1.0)
        }
    }
}

/// A shape's collision about `origin`: its middle there, drawn in by `INSET`.
fn collision(s: &Shaped) -> Result<Shape, Box<dyn std::error::Error>> {
    let half = (s.half - Vec3::splat(INSET)).max(Vec3::splat(0.02));
    Ok(if s.cyl {
        Shape::new_cylinder(half.y, half.x)?
    } else {
        Shape::new_box(half.into())?
    })
}

/// A thing's shape about its body's origin (its anchor, or its one shape's middle): one
/// shape, or a compound of them.
fn body_shape(
    shapes: &[Shaped],
    origin: Vec3,
    rot: Quat,
) -> Result<Shape, Box<dyn std::error::Error>> {
    if shapes.len() == 1 && (shapes[0].centre - origin).length() < 1e-6 {
        return collision(&shapes[0]);
    }
    let made: Vec<Shape> = shapes.iter().map(collision).collect::<Result<_, _>>()?;
    let inv = rot.inverse();
    let children: Vec<oxijolt::CompoundChild> = shapes
        .iter()
        .zip(&made)
        .map(|(s, shape)| oxijolt::CompoundChild {
            shape,
            position: (inv * (s.centre - origin)).into(),
            rotation: (inv * s.rot).into(),
            user_data: 0,
        })
        .collect();
    Ok(Shape::new_compound(&children)?)
}

/// Where a free thing's body starts: its one shape's middle and turn, or (several) its shapes'
/// middle, unturned.
fn free_origin(shapes: &[Shaped]) -> (Vec3, Quat) {
    if shapes.len() == 1 {
        (shapes[0].centre, shapes[0].rot)
    } else {
        (
            shapes.iter().map(|s| s.centre).sum::<Vec3>() / shapes.len() as f32,
            Quat::IDENTITY,
        )
    }
}

/// A static part of the city as the game makes it solid: its shape, middle and turn (none for
/// what is only drawn).
pub(crate) fn static_shape(
    p: &city::Part,
) -> Result<Option<(Shape, Vec3, Quat)>, Box<dyn std::error::Error>> {
    Ok(match p {
        city::Part::Box { b, .. } => {
            let half = Vec3::new(b[3] - b[0], b[4] - b[1], b[5] - b[2]) / 2.0;
            let c = Vec3::new(b[0] + b[3], b[1] + b[4], b[2] + b[5]) / 2.0;
            Some((
                Shape::new_box(half.max(Vec3::splat(0.02)).into())?,
                c,
                Quat::IDENTITY,
            ))
        }
        city::Part::Rbox { c, h, q, .. } => Some((
            Shape::new_box(Vec3::from(*h).max(Vec3::splat(0.02)).into())?,
            Vec3::from(*c),
            Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize(),
        )),
        city::Part::Cyl { x, y, z, r, h, .. } => Some((
            Shape::new_cylinder(h / 2.0, *r)?,
            Vec3::new(*x, y + h / 2.0, *z),
            Quat::IDENTITY,
        )),
        // the banked road: the surface as drawn, a mesh about its middle (smooth to drive on;
        // the city's `solids` fill under it, so nothing gets beneath); a ramp's surfaces are only
        // drawn (its solid is one hull)
        city::Part::Surface { v, t, s, .. } if s == "asphalt" || s == "dirt" => {
            let o = v.iter().fold(Vec3::ZERO, |a, p| a + Vec3::from(*p)) / v.len() as f32;
            let pts: Vec<oxijolt::Vec3> = v.iter().map(|p| (Vec3::from(*p) - o).into()).collect();
            // (a strip too thin to collide with is only drawn: a hilly town's thin asphalt, D-186)
            let Ok((shape, _dropped)) = Shape::new_mesh(&pts, t) else {
                return Ok(None);
            };
            Some((shape, o, Quat::IDENTITY))
        }
        city::Part::Surface { .. } => None,
        // the corner as drawn: the hull of its flat quarter disc and its slope's foot
        city::Part::Corner {
            x,
            z,
            r,
            w,
            h,
            a0,
            sides,
            span,
            ..
        } => {
            let mut pts = vec![
                oxijolt::Vec3::new(0.0, 0.0, 0.0),
                oxijolt::Vec3::new(0.0, *h, 0.0),
            ];
            for k in 0..=*sides {
                let a = a0 + k as f32 / *sides as f32 * *span;
                let (sn, cs) = a.sin_cos();
                pts.push(oxijolt::Vec3::new(cs * (r - w), *h, sn * (r - w)));
                pts.push(oxijolt::Vec3::new(cs * r, 0.0, sn * r));
            }
            Some((
                Shape::new_convex_hull_with_convex_radius(&pts, 0.01)?,
                Vec3::new(*x, 0.0, *z),
                Quat::IDENTITY,
            ))
        }
        _ => None,
    })
}

/// How long the free things are let fall and settle before the town starts, ticks at most; and
/// how slow (m/s, rad/s) every one of them moves for half a second to have come to rest.
const SETTLE_TICKS: u32 = 600;
const SETTLED_SPEED: f32 = 0.01;

/// The free things' places once settled, by the town they were settled in (a print of where
/// each was put): worked out once a process (the tests make the town many times).
static SETTLED: std::sync::Mutex<Vec<(u64, Vec<(Vec3, Quat)>)>> = std::sync::Mutex::new(Vec::new());

/// Where each free thing (its shapes, its mass) comes to rest. The rubble was put down by the
/// town's numbers, its blocks into each other and into the ground (drawn so, they were never
/// felt); made bodies there they would burst apart. So they fall and settle once in a world of
/// their own, with the town's solid parts round them, the ground, and what already stands there
/// (`obstacles`: the things held where they are, the lamps' posts, crates, barrels, cars), until
/// all are asleep (or `SETTLE_TICKS`), and start in the town where they came to rest, asleep.
fn settle(
    city: &city::City,
    free: &[(&[Shaped], f32, f32)],
    obstacles: &[Shaped],
) -> Result<Vec<(Vec3, Quat)>, Box<dyn std::error::Error>> {
    let print = free
        .iter()
        .flat_map(|(s, m, _)| {
            s.iter()
                .flat_map(|s| [s.centre.x, s.centre.y, s.centre.z, s.half.x, s.rot.x])
                .chain([*m])
        })
        .chain(
            obstacles
                .iter()
                .flat_map(|s| [s.centre.x, s.centre.y, s.centre.z, s.half.y, s.rot.y]),
        )
        .fold(0xcbf2_9ce4_8422_2325u64 ^ city.seed as u64, |h, v| {
            (h ^ v.to_bits() as u64).wrapping_mul(0x0100_0000_01b3)
        });
    if let Some((_, at)) = SETTLED.lock().unwrap().iter().find(|(p, _)| *p == print) {
        return Ok(at.clone());
    }
    let mut world = vehicle::new_world(1)?;
    let ext = city.half + city::TOWN_GROUND;
    world.create_body(
        &Shape::new_box(oxijolt::Vec3::new(ext, 1.0, ext))?,
        &BodySettings::new_static()
            .position(RVec3::new(0.0, -1.0, 0.0))
            .friction(0.9),
    )?;
    // the town's solid parts within 6 m of any of them
    let cell = |x: f32, z: f32| ((x / 6.0).floor() as i32, (z / 6.0).floor() as i32);
    let mut near = HashSet::new();
    for (shapes, _, _) in free {
        for s in shapes.iter() {
            let r = s.half.length() + 6.0;
            let (a, b) = (
                cell(s.centre.x - r, s.centre.z - r),
                cell(s.centre.x + r, s.centre.z + r),
            );
            for i in a.0..=b.0 {
                for j in a.1..=b.1 {
                    near.insert((i, j));
                }
            }
        }
    }
    let mut solids = 0;
    // (the town's own: the places made last, the hospital, the charging posts and the range,
    // stand clear of everything that moves, and a world made without them is the one before
    // them, D-66, D-74, D-80; but the alleys' walls, the very last, stand in a lot's open ground
    // and are made at the first step, so what settles there settles against them, D-100)
    // (the raised places, after the alleys' walls, stand clear of the free things and are not
    // here, so the rubble settles as it did, D-116)
    // (nor the dealership's and the corner building's, D-128, D-131, nor the race track's, the very last, D-129)
    let n = city.parts.len() - city.track_parts - city.last_parts - city.raised_parts;
    let town = n - city.alley_parts - city.range_parts - city.charger_parts - city.hospital_parts;
    for p in city.parts[..town]
        .iter()
        .chain(&city.parts[n - city.alley_parts..n])
    {
        let Some((shape, c, q)) = static_shape(p)? else {
            continue;
        };
        let reach = match p {
            city::Part::Box { b, .. } => (Vec3::new(b[3] - b[0], 0.0, b[5] - b[2]) / 2.0).length(),
            city::Part::Rbox { h, .. } => Vec3::from(*h).length(),
            city::Part::Cyl { r, .. } => *r,
            city::Part::Corner { r, .. } => *r,
            _ => 1e9,
        };
        let r = reach.min(400.0);
        let (a, b) = (cell(c.x - r, c.z - r), cell(c.x + r, c.z + r));
        let hit = (a.0..=b.0).any(|i| (a.1..=b.1).any(|j| near.contains(&(i, j))));
        if !hit {
            continue;
        }
        world.create_body(
            &shape,
            &BodySettings::new_static()
                .position(v3(c))
                .rotation(q.into())
                .friction(0.8),
        )?;
        solids += 1;
    }
    let mut stood = 0;
    for o in obstacles {
        let (a, b) = (
            cell(o.centre.x - o.half.length(), o.centre.z - o.half.length()),
            cell(o.centre.x + o.half.length(), o.centre.z + o.half.length()),
        );
        if !(a.0..=b.0).any(|i| (a.1..=b.1).any(|j| near.contains(&(i, j)))) {
            continue;
        }
        world.create_body(
            &collision(o)?,
            &BodySettings::new_static()
                .position(v3(o.centre))
                .rotation(o.rot.into())
                .friction(0.8),
        )?;
        stood += 1;
    }
    let mut bodies = Vec::new();
    for (shapes, mass, friction) in free {
        let (origin, rot) = free_origin(shapes);
        bodies.push(
            world.create_body(
                &body_shape(shapes, origin, rot)?,
                &BodySettings::new_dynamic()
                    .position(v3(origin))
                    .rotation(rot.into())
                    .mass(*mass)
                    .friction(*friction),
            )?,
        );
    }
    // (until every one is asleep or all but still: a block can rest against another without
    // its island ever falling asleep)
    let still = |world: &PhysicsWorld| {
        bodies.iter().filter_map(|&b| world.body(b).ok()).all(|b| {
            !b.is_active()
                || (Vec3::from(b.linear_velocity()).length() < SETTLED_SPEED
                    && Vec3::from(b.angular_velocity()).length() < SETTLED_SPEED)
        })
    };
    let mut ticks = 0;
    let mut quiet = 0;
    while ticks < SETTLE_TICKS {
        let _ = world.step(DT)?;
        ticks += 1;
        quiet = if still(&world) { quiet + 1 } else { 0 };
        if ticks > 30 && quiet >= 30 {
            break;
        }
    }
    let at: Vec<(Vec3, Quat)> = bodies
        .iter()
        .map(|&b| pose(&world, b).unwrap_or((Vec3::ZERO, Quat::IDENTITY)))
        .collect();
    let awake = world.active_body_poses().len();
    println!(
        "play: {} free things settled in {ticks} ticks among {solids} of the town's solids and {stood} things standing ({awake} still awake, all under {SETTLED_SPEED} m/s: {})",
        free.len(),
        still(&world)
    );
    SETTLED.lock().unwrap().push((print, at.clone()));
    Ok(at)
}

impl Game {
    /// Makes the things that move and break (D-102), asleep: each welded at its anchor to the
    /// ground (the weld holds it where it is, whatever it is welded to) or free where it settled.
    /// Made last, after everything else, so every body before them is made as it was.
    pub(crate) fn make_things(
        &mut self,
        things: Vec<ThingProp>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // (each kind's file read once here, at the spawn)
        let mut specs: std::collections::BTreeMap<Thing, Spec> = Default::default();
        for t in &things {
            if let std::collections::btree_map::Entry::Vacant(e) = specs.entry(t.kind) {
                e.insert(spec(t.kind)?);
            }
        }
        let free: Vec<(&[Shaped], f32, f32)> = things
            .iter()
            .filter(|t| t.anchor.is_none() && !t.shapes.is_empty())
            .map(|t| {
                let sp = &specs[&t.kind];
                (t.shapes.as_slice(), mass_of(sp, &t.shapes), sp.friction)
            })
            .collect();
        // (what stands about already: the things held where they are, and every box and
        // cylinder of what moves, where it is)
        let mut obstacles: Vec<Shaped> = things
            .iter()
            .filter(|t| t.anchor.is_some())
            .flat_map(|t| t.shapes.iter().cloned())
            .collect();
        for o in self.objs.iter().filter(|o| o.alive) {
            let Some((p, q)) = o.body.and_then(|b| pose(&self.world, b)) else {
                continue;
            };
            for v in &o.parts {
                let (half, cyl) = match v.kind {
                    "box" => (Vec3::from(v.dims), false),
                    "cyl" => (Vec3::new(v.dims[1], v.dims[0], v.dims[1]), true),
                    _ => continue,
                };
                if half.min_element() <= 0.0 {
                    continue;
                }
                obstacles.push(Shaped {
                    centre: p + q * v.at,
                    half,
                    rot: q * v.rot,
                    cyl,
                    slot: String::new(),
                });
            }
        }
        let mut settled = settle(&self.city, &free, &obstacles)?.into_iter();
        let mut counts: std::collections::BTreeMap<Thing, usize> = Default::default();
        for t in &things {
            if t.shapes.is_empty() {
                continue;
            }
            let at = match t.anchor {
                Some(_) => None,
                None => settled.next(),
            };
            self.build_thing(t, at)?;
            *counts.entry(t.kind).or_default() += 1;
        }
        println!(
            "play: things that move and break: {}",
            counts
                .iter()
                .map(|(k, n)| format!("{n} {}", k.name()))
                .collect::<Vec<_>>()
                .join(", ")
        );
        Ok(())
    }

    /// Makes one thing (D-102), asleep: welded at its anchor, or free (at `start`, its body's
    /// place and turn, if given). Its index among `things`. Its mass, hold, friction and
    /// material are its file's, read now (D-127): a lab "respawn the props" action would call
    /// this again for each thing, after `remove_obj` on the old one.
    pub(crate) fn build_thing(
        &mut self,
        t: &ThingProp,
        start: Option<(Vec3, Quat)>,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let sp = spec(t.kind)?;
        let mass = mass_of(&sp, &t.shapes);
        // its body's origin and turn as made, and where it starts
        let (origin, rot) = match t.anchor {
            Some(a) => (a, Quat::IDENTITY),
            None => free_origin(&t.shapes),
        };
        let (at, turn) = start.unwrap_or((origin, rot));
        let shape = body_shape(&t.shapes, origin, rot)?;
        // (held, it passes through what it stood in or against when made, the town's solid
        // parts and anything else held where it is: the weld holds it)
        let touching: Vec<BodyId> = if t.anchor.is_some() {
            let q = oxijolt::CollideShape::new(&shape, v3(at), turn.into())
                .max_separation_distance(0.02);
            let held: HashSet<BodyId> = self
                .posts
                .iter()
                .filter(|p| p.weld.is_some())
                .map(|p| p.body)
                .chain(
                    self.things
                        .iter()
                        .filter(|f| f.weld.is_some())
                        .map(|f| f.body),
                )
                .collect();
            let mut hit: Vec<BodyId> = self
                .world
                .collide_shape(&q, &QueryFilter::new())?
                .into_iter()
                .filter(|h| {
                    h.object_layer == oxijolt::ObjectLayer::NON_MOVING || held.contains(&h.body)
                })
                .map(|h| h.body)
                .collect();
            hit.sort();
            hit.dedup();
            hit
        } else {
            Vec::new()
        };
        let body = self.world.create_body(
            &shape,
            &BodySettings::new_dynamic()
                .position(v3(at))
                .rotation(turn.into())
                .mass(mass)
                .friction(sp.friction)
                .activation(oxijolt::Activation::DontActivate),
        )?;
        let weld = match t.anchor {
            Some(a) => Some(self.world.create_constraint(
                self.ground,
                body,
                &FixedConstraintSettings::new(
                    v3(a),
                    oxijolt::Vec3::new(1.0, 0.0, 0.0),
                    oxijolt::Vec3::new(0.0, 1.0, 0.0),
                ),
            )?),
            None => None,
        };
        for b in touching {
            self.flesh_contacts.keep_apart(body, b);
        }
        // (a new weld wakes its body: back to sleep, as it was made)
        if weld.is_some() {
            if let Ok(mut b) = self.world.body_mut(body) {
                b.deactivate()?;
            }
        }
        // how it is drawn: its shapes, its glowing boxes (lit until its lights go out), its
        // signs, about its body's origin
        let inv = rot.inverse();
        let local = |p: Vec3| inv * (p - origin);
        let lights = json!(t.lights);
        let mut vis: Vec<Vis> = t
            .shapes
            .iter()
            .map(|s| Vis {
                kind: if s.cyl { "cyl" } else { "box" },
                dims: if s.cyl {
                    [s.half.y, s.half.x, 0.0]
                } else {
                    s.half.into()
                },
                at: local(s.centre),
                rot: inv * s.rot,
                colour: json!({"s": s.slot}),
            })
            .collect();
        // (the page lets a thing with nothing lit on it rest while it lies still)
        if let Some(v) = vis.first_mut() {
            v.colour["thing"] = json!(1);
        }
        let halos: Vec<Value> = t
            .halos
            .iter()
            .map(|(p, c, size, ch)| {
                let l = local(*p);
                json!([l.x, l.y, l.z, size, c[0], c[1], c[2], ch])
            })
            .collect();
        for (b, ch, c) in &t.glows {
            let (lo, hi) = (Vec3::new(b[0], b[1], b[2]), Vec3::new(b[3], b[4], b[5]));
            vis.push(Vis {
                kind: "box",
                dims: ((hi - lo).abs() / 2.0).into(),
                at: local((lo + hi) / 2.0),
                rot: inv,
                colour: json!({"glows": *ch, "rgb": c, "lights": lights}),
            });
        }
        // (its halos, each about the body's origin, on a part of their own the page does not
        // draw)
        if !halos.is_empty() {
            vis.push(Vis {
                kind: "box",
                dims: [0.0; 3],
                at: Vec3::ZERO,
                rot: Quat::IDENTITY,
                colour: json!({"halos": halos, "lights": lights}),
            });
        }
        for s in &t.signs {
            // (a sign's face looks along (nx, nz); its plane is the part's own x and y)
            let face = Quat::from_rotation_y(s.nx.atan2(s.nz));
            vis.push(Vis {
                kind: "box",
                dims: [s.w / 2.0, s.h / 2.0, 0.0],
                at: local(Vec3::new(s.x, s.y, s.z)),
                rot: inv * face,
                // (a screen with no light of the town's lights itself, D-178)
                colour: if t.lights.is_empty() && s.screen.is_some() {
                    json!({"sign": s, "lights": lights, "own": true})
                } else {
                    json!({"sign": s, "lights": lights})
                },
            });
        }
        let id = self.add_obj(Some(body), None, vis);
        self.objs[id].mat = sp.mat;
        self.objs[id].thing = true;
        self.objs[id].burns = crate::fire::Burnable::of(sp.fuel, sp.mat);
        self.things.push(Fixture {
            kind: t.kind,
            obj: id,
            body,
            weld,
            // (three ticks of nothing held: made asleep, its weld has pulled at nothing yet)
            recent: VecDeque::from([(0.0, 0.0); 3]),
            // (its lights are its own to put out only if its file says it is a lamp)
            lights: if sp.lamp {
                t.lights.clone()
            } else {
                Vec::new()
            },
            hold: sp.hold.filter(|_| t.anchor.is_some()),
            feet: match (t.kind, t.anchor) {
                (Thing::Floodlight | Thing::Signal | Thing::Tree | Thing::Mast, Some(a)) => {
                    vec![a]
                }
                // (the dealership's flag poles and its pylon's column, D-128)
                (Thing::Flag | Thing::Pylon, Some(a)) => vec![a],
                // (the race track's timing tower's column, D-135)
                (Thing::TimingTower, Some(a)) => vec![a],
                // (the billboard's posts, each where it stands, D-126; the leaderboard's, D-135)
                (
                    Thing::Billboard
                    | Thing::LapBoard
                    | Thing::StartGantry
                    | Thing::PhotoBoard
                    | Thing::RecordBoard,
                    Some(a),
                ) => t
                    .shapes
                    .iter()
                    .filter(|s| !s.cyl && s.half.x < 0.2 && s.half.z < 0.2)
                    .map(|s| Vec3::new(s.centre.x, a.y, s.centre.z))
                    .collect(),
                _ => Vec::new(),
            },
            anchor: t.anchor,
            own_lights: t.lights.clone(),
            home_box: t.shapes.iter().fold(
                (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                |(lo, hi), sh| {
                    let m = glam::Mat3::from_quat(sh.rot);
                    let ext = Vec3::new(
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
                    (lo.min(sh.centre - ext), hi.max(sh.centre + ext))
                },
            ),
            down_since: None,
            owner: t.owner,
        });
        Ok(self.things.len() - 1)
    }

    /// Each tick (D-102): a thing's weld gives as a lamp's post's does (its force and torque
    /// averaged over three ticks, over what its kind holds); then it is free, and its lights go
    /// out.
    pub(crate) fn things(&mut self) {
        let mut gave = Vec::new();
        for (i, t) in self.things.iter_mut().enumerate() {
            let (Some(weld), Some((breaks, twist))) = (t.weld, t.hold) else {
                continue;
            };
            // (asleep, its weld's last pull stands: what it held when it fell asleep, nothing
            // when it was made; a sudden blow on one asleep is averaged over three ticks too)
            let now = self.world.constraint(weld).map_or((0.0, 0.0), |c| {
                (
                    Vec3::from(c.total_lambda_position()).length() / DT,
                    Vec3::from(c.total_lambda_rotation()).length() / DT,
                )
            });
            t.recent.push_back(now);
            if t.recent.len() > 3 {
                t.recent.pop_front();
            }
            let n = t.recent.len() as f32;
            let force = t.recent.iter().map(|r| r.0).sum::<f32>() / n;
            let torque = t.recent.iter().map(|r| r.1).sum::<f32>() / n;
            if force > breaks || torque > twist {
                let _ = self.world.remove_constraint(weld);
                t.weld = None;
                // (and it meets what it was held against again)
                self.flesh_contacts.release(t.body);
                if let Ok(mut b) = self.world.body_mut(t.body) {
                    b.invalidate_contact_cache();
                }
                gave.push((i, force, torque));
            }
        }
        for (i, force, torque) in gave {
            let lights = std::mem::take(&mut self.things[i].lights);
            self.dead_lights.extend(&lights);
            let (kind, obj) = (self.things[i].kind, self.things[i].obj);
            let at = pose(&self.world, self.things[i].body).map_or(Vec3::ZERO, |p| p.0);
            println!(
                "play: a {} gave ({:.1} kN, {:.1} kN·m)",
                kind.name(),
                force / 1000.0,
                torque / 1000.0
            );
            let mat = self.objs[obj].mat;
            self.event(
                "gave",
                at,
                json!({"obj": obj, "kind": kind.name(), "lights": lights, "mat": mat}),
            );
        }
    }
}

impl Game {
    /// Every half second (D-157's addition): each board of `MENDS` knocked down (its weld gone) or
    /// with its screen shot out is stood up again whole once it has been so for `MEND_TICKS` and
    /// its place is clear (`mend_clear`).
    pub(crate) fn mend_things(&mut self) {
        if self.tick % MEND_EVERY != 0 {
            return;
        }
        for i in 0..self.things.len() {
            let f = &self.things[i];
            // (one a spell took away is not there to stand up, spawnzs2)
            if !MENDS.contains(&f.kind) || f.anchor.is_none() || !self.objs[f.obj].alive {
                continue;
            }
            let body = f.body;
            let shot = self
                .screens
                .iter()
                .any(|s| s.dead && s.glass.is_some_and(|g| g.0 == body));
            if f.weld.is_some() && !shot {
                self.things[i].down_since = None;
                continue;
            }
            let since = *self.things[i].down_since.get_or_insert(self.tick);
            if self.tick - since < MEND_TICKS {
                continue;
            }
            match self.mend_clear(i) {
                Ok(()) => {
                    if let Err(e) = self.mend(i) {
                        eprintln!("play: the {} not stood up: {e}", self.things[i].kind.name());
                    }
                }
                Err(why) => {
                    // (said once a minute while it waits)
                    if (self.tick - since) % MEND_TICKS < MEND_EVERY {
                        println!(
                            "play: the {} waits to stand up: {why} in its place",
                            self.things[i].kind.name()
                        );
                    }
                }
            }
        }
    }

    /// Whether thing `i`'s place at home is clear (D-157's addition): no player standing within
    /// `MEND_ROOM` of the box it fills there, and no body but the town's own (its ground and what
    /// is held where it stands) and its own in that box; else what is in the way.
    pub(crate) fn mend_clear(&self, i: usize) -> Result<(), String> {
        let f = &self.things[i];
        let (lo, hi) = f.home_box;
        let (lo, hi) = (lo - Vec3::splat(MEND_ROOM), hi + Vec3::splat(MEND_ROOM));
        // (a player on foot or in what they are in, by where they are)
        for k in 0..self.players.len() {
            if let Some(a) = self.player_at(k) {
                if a.cmpge(lo).all() && a.cmple(hi + Vec3::Y * 2.0).all() {
                    return Err(format!("{} standing", self.players[k].name));
                }
            }
        }
        let held: HashSet<BodyId> = self
            .posts
            .iter()
            .filter(|p| p.weld.is_some())
            .map(|p| p.body)
            .chain(
                self.things
                    .iter()
                    .filter(|t| t.weld.is_some())
                    .map(|t| t.body),
            )
            .collect();
        let half = (hi - lo) / 2.0;
        let shape = Shape::new_box(half.into()).map_err(|e| e.to_string())?;
        let q = oxijolt::CollideShape::new(&shape, v3((lo + hi) / 2.0), Quat::IDENTITY.into());
        let hits = self
            .world
            .collide_shape(&q, &QueryFilter::new())
            .map_err(|e| e.to_string())?;
        match hits.into_iter().find(|h| {
            h.body != f.body
                && h.object_layer != oxijolt::ObjectLayer::NON_MOVING
                && !held.contains(&h.body)
        }) {
            Some(h) => Err(format!("body {:?}", h.body)),
            None => Ok(()),
        }
    }

    /// Thing `i` stood up again whole where it was made (D-157's addition): put back at its anchor,
    /// still, welded to the ground again, its lights lit and its screens' glass whole, and everyone
    /// told (a `mended` event).
    pub(crate) fn mend(&mut self, i: usize) -> Result<(), Box<dyn std::error::Error>> {
        let (body, anchor) = (
            self.things[i].body,
            self.things[i].anchor.ok_or("not held")?,
        );
        if let Some(weld) = self.things[i].weld.take() {
            let _ = self.world.remove_constraint(weld);
        }
        {
            let mut b = self.world.body_mut(body)?;
            b.set_position_and_rotation(
                v3(anchor),
                Quat::IDENTITY.into(),
                oxijolt::Activation::Activate,
            )?;
            b.set_linear_velocity(oxijolt::Vec3::new(0.0, 0.0, 0.0))?;
            b.set_angular_velocity(oxijolt::Vec3::new(0.0, 0.0, 0.0))?;
        }
        // (held, it passes through what it stood in or against again, as when it was made)
        let (lo, hi) = self.things[i].home_box;
        let shape = Shape::new_box(((hi - lo) / 2.0).into())?;
        let q = oxijolt::CollideShape::new(&shape, v3((lo + hi) / 2.0), Quat::IDENTITY.into());
        let mut touching: Vec<BodyId> = self
            .world
            .collide_shape(&q, &QueryFilter::new())?
            .into_iter()
            .filter(|h| h.body != body && h.object_layer == oxijolt::ObjectLayer::NON_MOVING)
            .map(|h| h.body)
            .collect();
        touching.sort();
        touching.dedup();
        for b in touching {
            self.flesh_contacts.keep_apart(body, b);
        }
        let weld = self.world.create_constraint(
            self.ground,
            body,
            &FixedConstraintSettings::new(
                v3(anchor),
                oxijolt::Vec3::new(1.0, 0.0, 0.0),
                oxijolt::Vec3::new(0.0, 1.0, 0.0),
            ),
        )?;
        let lights = self.things[i].own_lights.clone();
        let lamp = spec(self.things[i].kind).is_ok_and(|sp| sp.lamp);
        let f = &mut self.things[i];
        f.weld = Some(weld);
        f.recent = VecDeque::from([(0.0, 0.0); 3]);
        f.down_since = None;
        if lamp {
            f.lights = lights.clone();
        }
        let (kind, obj) = (f.kind, f.obj);
        self.dead_lights.retain(|l| !lights.contains(l));
        let mut screens = Vec::new();
        for (k, s) in self.screens.iter_mut().enumerate() {
            if s.glass.is_some_and(|g| g.0 == body) {
                s.dead = false;
                s.dark = false;
                s.play = None;
                // (its rows sent again at the next look)
                s.rows.clear();
                s.page = usize::MAX;
                screens.push(k);
            }
        }
        // (each boots as it comes back, D-178)
        for &k in &screens {
            self.shows.booted.push((k, self.tick));
        }
        println!(
            "play: the {} stood up again at ({:.1}, {:.1})",
            kind.name(),
            anchor.x,
            anchor.z
        );
        self.event(
            "mended",
            anchor,
            json!({"obj": obj, "kind": kind.name(), "lights": lights, "screens": screens}),
        );
        Ok(())
    }
}

impl Game {
    /// For pictures (D-102), `PLAY_BREAK_DEMO=lamp|sign|block` at `PLAY_BREAK_DEMO_AT` seconds
    /// (12 unless set): the dually sent at 40 km/h at the lit lamp's post nearest the start from
    /// 14 m off; a pistol round into the end of the lit board nearest the start; or the dually at
    /// 30 km/h at the block of rubble nearest the start with a clear run from the road. Where it
    /// will happen and from where is printed a tick in, for the camera.
    pub(crate) fn break_demo(&mut self) {
        let Ok(what) = std::env::var("PLAY_BREAK_DEMO") else {
            return;
        };
        let at_s = std::env::var("PLAY_BREAK_DEMO_AT")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(12.0);
        let at_tick = (at_s * 60.0) as u64;
        if self.tick != 1 && self.tick != at_tick {
            return;
        }
        let Some((target, out, i)) = self.demo_pick(&what) else {
            println!("play: PLAY_BREAK_DEMO {what}: nothing to do it to");
            return;
        };
        if self.tick == 1 && what == "block" {
            // (the block carried there, upright, asleep)
            let body = self.things[i].body;
            let half = Vec3::from(self.objs[self.things[i].obj].parts[0].dims);
            if let Ok(mut b) = self.world.body_mut(body) {
                let _ = b.set_position_and_rotation(
                    v3(target + Vec3::Y * (half.y + 0.02)),
                    Quat::IDENTITY.into(),
                    oxijolt::Activation::DontActivate,
                );
            }
        }
        if self.tick == 1 {
            println!(
                "play: PLAY_BREAK_DEMO {what} at ({:.2}, {:.2}, {:.2}) from ({:.3}, {:.3}) at {at_s} s",
                target.x, target.y, target.z, out.x, out.z
            );
            return;
        }
        println!("play: PLAY_BREAK_DEMO {what} now, at tick {}", self.tick);
        match what.as_str() {
            "lamp" => self.demo_send("dually", target, out, 40.0, 14.0),
            "block" => {
                // (where the block was carried at the start: the street is not clear now, it
                // stands there)
                let at = pose(&self.world, self.things[i].body).map_or(target, |p| p.0.with_y(0.0));
                self.demo_send("dually", at, out, 30.0, 15.0)
            }
            "sign" => {
                let (p, _) = pose(&self.world, self.things[i].body).unwrap_or_default();
                let b = &self.objs[self.things[i].obj].parts[0];
                let along = if b.dims[0] > b.dims[2] {
                    Vec3::X * b.dims[0]
                } else {
                    Vec3::Z * b.dims[2]
                };
                let at = p + b.at + along * 0.95 + out * 0.13;
                let body = self.things[i].body;
                self.event(
                    "shot",
                    at + out * 12.0 + Vec3::Y * -2.5,
                    json!({"by": 0, "to": [at.x, at.y, at.z]}),
                );
                self.round_hits(&[(body, at, -out)], 0, crate::guns::Kind::Pistol);
            }
            _ => {}
        }
    }

    /// What `PLAY_BREAK_DEMO` does it to: where, the way out to it, and its index (a post's or a
    /// thing's).
    fn demo_pick(&self, what: &str) -> Option<(Vec3, Vec3, usize)> {
        let s = Vec3::from(self.city.spawn);
        match what {
            "lamp" => {
                // (a lit one on a street, nothing parked within 20 m of it)
                let clear = |at: Vec3| {
                    self.vehs.iter().all(|v| {
                        pose(&self.world, v.built.chassis)
                            .is_none_or(|(c, _)| (c - at).with_y(0.0).length() > 20.0)
                    })
                };
                let (i, base) = self
                    .posts
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| !p.lights.is_empty() && p.reach.length() > 1.0)
                    .filter_map(|(i, p)| pose(&self.world, p.body).map(|q| (i, q.0)))
                    .filter(|(_, at)| clear(*at))
                    .min_by(|a, b| (a.1 - s).length().total_cmp(&(b.1 - s).length()))?;
                Some((base, self.posts[i].reach.normalize(), i))
            }
            "sign" => {
                let i = (0..self.things.len())
                    .filter(|&i| {
                        self.things[i].kind == Thing::Board && !self.things[i].lights.is_empty()
                    })
                    .min_by(|&a, &b| {
                        let d = |i: usize| {
                            pose(&self.world, self.things[i].body)
                                .map_or(f32::MAX, |p| (p.0 - s).length())
                        };
                        d(a).total_cmp(&d(b))
                    })?;
                let (p, _) = pose(&self.world, self.things[i].body)?;
                let b = &self.objs[self.things[i].obj].parts[0];
                let mid = p + b.at;
                let out = if b.dims[0] > b.dims[2] {
                    Vec3::Z
                } else {
                    Vec3::X
                };
                let out = if (mid - p).dot(out) >= 0.0 { out } else { -out };
                Some((mid, out, i))
            }
            "block" => {
                // the middle one of the town's blocks of rubble by mass, to be carried to a clear
                // stretch of the street south of the start (nothing within 15 m of its run)
                let mut by: Vec<(f32, usize)> = (0..self.things.len())
                    .filter(|&i| self.things[i].kind == Thing::Debris)
                    .filter_map(|i| {
                        let b = self.world.body(self.things[i].body).ok()?;
                        Some((b.mass()?, i))
                    })
                    .collect();
                by.sort_by(|a, b| a.0.total_cmp(&b.0));
                let (_, i) = *by.get(by.len() / 2)?;
                let block = self.things[i].body;
                let out = -Vec3::Z;
                let spot = [-62.0f32, -95.0, -75.0]
                    .iter()
                    .map(|&z| Vec3::new(self.city.streets[1], 0.0, z))
                    .find(|&p| {
                        [-1.5f32, 0.0, 1.5].iter().all(|&k| {
                            [0.5f32, 1.5].iter().all(|&up| {
                                let eye = p + out * 18.0 + Vec3::X * k + Vec3::Y * up;
                                let ray = oxijolt::RayCast::new(v3(eye), (-out * 21.0).into());
                                match self.world.cast_ray(&ray, &QueryFilter::new()) {
                                    Ok(None) => true,
                                    Ok(Some(h)) => h.body == block,
                                    Err(_) => false,
                                }
                            })
                        })
                    })?;
                Some((spot, out, i))
            }
            _ => None,
        }
    }

    /// `model` made again `from` m out along `out` from `target`, facing it, and set going at
    /// `kmh` (every body of it), as the lamp's posts' tests send a car (D-29).
    fn demo_send(&mut self, model: &str, target: Vec3, out: Vec3, kmh: f32, from: f32) {
        let Some(slot) = self.vehs.iter().position(|v| v.model == model) else {
            return;
        };
        let (model, group) = (self.vehs[slot].model, self.vehs[slot].group);
        let Ok(mut file) = vehicle::load(&self.root.join(vehicle::model_path(model))) else {
            return;
        };
        tune(&mut file);
        self.despawn_vehicle(slot);
        let dir = -out;
        let start = target.with_y(0.0) + out * from;
        if let Err(e) = self.spawn_vehicle(
            model,
            file,
            group,
            start,
            dir.x.atan2(dir.z).to_degrees(),
            false,
            None,
        ) {
            println!("play: PLAY_BREAK_DEMO: the {model} not made again: {e}");
            return;
        }
        let v = &self.vehs[slot];
        let bodies: Vec<BodyId> = std::iter::once(v.built.chassis)
            .chain(v.built.panels.iter().map(|p| p.body))
            .collect();
        for b in bodies {
            if let Ok(mut b) = self.world.body_mut(b) {
                b.activate();
                let _ = b.set_linear_velocity((dir * kmh / 3.6).into());
            }
        }
    }
}
