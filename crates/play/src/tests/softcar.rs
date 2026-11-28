//! Soft-body hybrid cars, phase 1 (D-202; the owner, 2026-11-21: "further soft body hybrid for
//! cars", then "things should bend and break on impact ... not to look real, but to feel real",
//! "the car physics sandbox has to be balanced against game fps", "fender benders shouldn't destroy
//! a car"). Each experiment is a sedan (`softcar/make.py` makes the files; none is in the game) or
//! a beam jeep as the reference that is too soft, put through one crash set, one set of handling
//! measures and one cost measure, so they compare.
//!
//! The crash set (`Scene`): into a 0.24 m post nose first, a parking nudge tail first into the
//! post, nose first into a parked sedan's tail, struck in its driver's door by a sedan, a scrape
//! along a wall, a dolly roll (sliding sideways into a kerb) and a drop onto its roof. Each run is
//! one line (`SOFTCAR`) and, with `SOFTCAR_FILM=1`, its frames for the contact sheets
//! (`train/runs/softcar/frames/`, drawn by `softcar/sheet.py`).
//!
//! `cargo test -p play --release softcar_ -- --ignored --nocapture --test-threads=3`;
//! `SOFTCAR_EXPS` (names, comma separated) and `SOFTCAR_SCENES` pick.

use super::*;
use crate::seats::Car;

mod mesh;

/// The far floor east of the town, as the crash tests have it.
const AT: Vec3 = Vec3::new(1000.0, 0.0, 0.0);
const MPH: f32 = 1.609_344;

/// An experiment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Exp {
    Today,
    Bumpers,
    Frame,
    Pieces,
    Skin,
    Cage,
    CageSoft,
    CageHard,
    Jeep4,
    Jeep3,
    /// D-202's addition: today's sedan as a mesh of points and beams on its Jolt chassis
    /// (`mesh`), not in `EXPS`.
    Mesh,
    /// D-202 step two: today's sedan with the game's cabin cage (`cagecar`), its strength
    /// `SOFTCAR_CAGE_STRENGTH` (1 if not set), not in `EXPS`.
    CageCar,
    /// A car of `CARS` as its file is now, or (true) as it was before D-202's stage A (master's
    /// files, copied into `train/runs/softcar/before/` by `git show`).
    Car(u8, bool),
}

/// The cars D-202's stage A gave sprung bumpers, measured each before and after (the limo's back
/// half is not: it stands only on its front half).
pub(super) const CARS: [&str; 23] = [
    "sedan", "saloon", "wagon", "police", "cab", "hatch", "mini", "muscle", "lowrider", "roadster",
    "roadcop", "van", "pickup", "jeep", "jeep2", "limo", "dually", "dump", "tow", "trash",
    "loader", "bus", "semi",
];

pub(super) const EXPS: [Exp; 10] = [
    Exp::Today,
    Exp::Bumpers,
    Exp::Frame,
    Exp::Pieces,
    Exp::Skin,
    Exp::Cage,
    Exp::CageSoft,
    Exp::CageHard,
    Exp::Jeep4,
    Exp::Jeep3,
];

impl Exp {
    pub fn name(self) -> &'static str {
        match self {
            Exp::Car(i, false) => CARS[i as usize],
            Exp::Car(i, true) => Box::leak(format!("{}-before", CARS[i as usize]).into_boxed_str()),
            Exp::Today => "today",
            Exp::Bumpers => "bumpers",
            Exp::Frame => "frame",
            Exp::Pieces => "pieces",
            Exp::Skin => "skin",
            Exp::Cage => "cage",
            Exp::CageSoft => "cage_soft",
            Exp::CageHard => "cage_hard",
            Exp::Jeep4 => "jeep4",
            Exp::Jeep3 => "jeep3",
            Exp::Mesh => "mesh",
            Exp::CageCar => "cagecar",
        }
    }

    /// The beam car's model, for the references.
    pub fn beam(self) -> Option<&'static str> {
        match self {
            Exp::Jeep4 => Some("jeep4"),
            Exp::Jeep3 => Some("jeep3"),
            _ => None,
        }
    }

    /// A cage's metal as a share of the cage's own: how far its beams' bending and breaking
    /// forces are scaled (a softer, aluminium-like frame, a harder one).
    pub fn cage_strength(self) -> Option<f32> {
        match self {
            Exp::Cage => Some(1.0),
            Exp::CageSoft => Some(0.6),
            Exp::CageHard => Some(1.6),
            _ => None,
        }
    }

    /// Its file as the game tunes it (a sedan's experiments).
    pub fn file(self) -> VehicleFile {
        if self == Exp::Mesh {
            return mesh::stripped(Exp::Today.file());
        }
        if self == Exp::CageCar {
            return Exp::Today.file();
        }
        let path = match self {
            Exp::Today => repo_root().join(vehicle::model_path("sedan")),
            Exp::Car(i, false) => repo_root().join(vehicle::model_path(CARS[i as usize])),
            Exp::Car(i, true) => repo_root()
                .join(
                    std::env::var("SOFTCAR_BEFORE_DIR")
                        .unwrap_or_else(|_| "train/runs/softcar/before".into()),
                )
                .join(format!("{}.toml", CARS[i as usize])),
            Exp::CageSoft | Exp::CageHard => repo_root()
                .join("crates/play/src/tests/softcar")
                .join("sedan-cage.toml"),
            e => repo_root()
                .join("crates/play/src/tests/softcar")
                .join(format!("sedan-{}.toml", e.name())),
        };
        let mut f = vehicle::load(&path).unwrap_or_else(|e| panic!("{path:?}: {e:?}"));
        tune(&mut f);
        f
    }
}

fn picked() -> Vec<Exp> {
    match std::env::var("SOFTCAR_EXPS") {
        Ok(s) => EXPS
            .iter()
            .copied()
            .chain([Exp::Mesh, Exp::CageCar])
            // (and the stage A cars by name, as their files are: caged with `SOFTCAR_CAGED`)
            .chain((0..CARS.len() as u8).map(|i| Exp::Car(i, false)))
            .filter(|e| s.split(',').any(|n| n.trim() == e.name()))
            .collect(),
        Err(_) => EXPS.to_vec(),
    }
}

/// A crash.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Scene {
    /// Nose first into a post 0.24 m across, at mph.
    Post(f32),
    /// Backing tail first into the post (a parking nudge), at mph.
    Tail(f32),
    /// Nose first into a parked sedan's tail, at mph.
    Rear(f32),
    /// Parked, struck square in its driver's door by a sedan at mph.
    Side(f32),
    /// Along a wall at 10 degrees, at mph.
    Scrape(f32),
    /// Thrown sideways at mph rolling over its right side at 5 rad/s, 0.3 m up (as a dolly
    /// test's car leaves its dolly: sliding sideways into a 0.25 m kerb at 30 mph stopped every
    /// sedan on its wheels, tilted 5 degrees at most).
    Roll(f32),
    /// Dropped upside down onto its roof from this many metres.
    Drop(f32),
}

impl Scene {
    fn word(self) -> String {
        match self {
            Scene::Post(v) => format!("post {v:.0} mph"),
            Scene::Tail(v) => format!("tail into post {v:.0} mph"),
            Scene::Rear(v) => format!("into a car's tail {v:.0} mph"),
            Scene::Side(v) => format!("struck in the door {v:.0} mph"),
            Scene::Scrape(v) => format!("scrape {v:.0} mph"),
            Scene::Roll(v) => format!("roll {v:.0} mph"),
            Scene::Drop(m) => format!("roof drop {m:.1} m"),
        }
    }

    fn file_word(self) -> String {
        match self {
            Scene::Post(v) => format!("post{v:.0}"),
            Scene::Tail(v) => format!("tail{v:.0}"),
            Scene::Rear(v) => format!("rear{v:.0}"),
            Scene::Side(v) => format!("side{v:.0}"),
            Scene::Scrape(v) => format!("scrape{v:.0}"),
            Scene::Roll(v) => format!("roll{v:.0}"),
            Scene::Drop(m) => format!("drop{:.0}", m * 10.0),
        }
    }

    /// With a passenger beside the driver (the hard hits).
    fn passenger(self) -> bool {
        matches!(self, Scene::Post(v) | Scene::Side(v) if v >= 20.0)
            || matches!(self, Scene::Roll(_) | Scene::Drop(_))
    }
}

pub(super) const SLOW: [Scene; 9] = [
    Scene::Post(3.0),
    Scene::Post(5.0),
    Scene::Post(10.0),
    Scene::Tail(2.0),
    Scene::Rear(3.0),
    Scene::Rear(5.0),
    Scene::Rear(10.0),
    Scene::Side(5.0),
    Scene::Scrape(15.0),
];
pub(super) const HARD: [Scene; 6] = [
    Scene::Post(20.0),
    Scene::Post(30.0),
    Scene::Post(40.0),
    Scene::Side(30.0),
    Scene::Roll(30.0),
    Scene::Drop(1.5),
];

fn scenes() -> Vec<Scene> {
    let all: Vec<Scene> = SLOW.iter().chain(HARD.iter()).copied().collect();
    match std::env::var("SOFTCAR_SCENES") {
        Ok(s) => all
            .into_iter()
            .filter(|sc| s.split(',').any(|n| n.trim() == sc.file_word()))
            .collect(),
        Err(_) => all,
    }
}

/// Where a panel belongs: the nose (on the front frame end, the bonnet), the tail (on the rear
/// end, the boot lid, the fins and wing), a bumper, or the cabin.
fn zone(file: &VehicleFile, id: &str) -> &'static str {
    if id.ends_with("bumper") {
        return "bumper";
    }
    let mut at = id.to_string();
    for _ in 0..8 {
        let Some(p) = file.panels.iter().find(|p| p.id == at) else {
            break;
        };
        if at.starts_with("frame_front") || at.starts_with("bonnet") {
            return "nose";
        }
        if at.starts_with("frame_rear")
            || at.starts_with("trunk")
            || at.starts_with("fin_")
            || at == "wing"
        {
            return "tail";
        }
        match &p.on {
            Some(o) => at = o.clone(),
            None => break,
        }
    }
    if id.starts_with("seat") {
        return "seat";
    }
    "cabin"
}

/// A game on the far floor with two players, the horde and spiders away.
fn game() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    for _ in 0..2 {
        let (tx, rx) = mpsc::channel();
        drop(rx);
        g.join(tx);
    }
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 400.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(AT.x, -1.0, AT.z))
                .friction(0.9),
        )
        .unwrap();
    crate::tests::smart::clear(&mut g);
    g.step();
    g
}

fn wall(g: &mut Game, at: Vec3, half: Vec3) -> BodyId {
    g.world
        .create_body(
            &Shape::new_box(half.into()).unwrap(),
            &BodySettings::new_static().position(v3(at)).friction(0.8),
        )
        .unwrap()
}

fn post(g: &mut Game, at: Vec3) -> BodyId {
    g.world
        .create_body(
            &Shape::new_cylinder(1.5, 0.12).unwrap(),
            &BodySettings::new_static()
                .position(v3(at + Vec3::Y * 1.5))
                .friction(0.8),
        )
        .unwrap()
}

/// A car in the game: a Jolt car's slot or a beam car's index.
#[derive(Clone, Copy, Debug)]
pub(super) enum Ours {
    Jolt(usize),
    Beam(usize),
}

/// `exp`'s car made at `at` facing `heading` (degrees), parked.
fn make(g: &mut Game, exp: Exp, at: Vec3, heading: f32) -> Ours {
    if let Exp::Car(i, _) = exp {
        let model = CARS[i as usize];
        let group = match g.vehs.iter().position(|v| v.model == model) {
            Some(slot) => {
                let group = g.vehs[slot].group;
                g.despawn_vehicle(slot);
                group
            }
            None => g.vehs.len() as u32 + 1,
        };
        let slot = g
            .spawn_vehicle(model, exp.file(), group, at, heading, false, None)
            .unwrap();
        cage_if_asked(g, slot);
        return Ours::Jolt(slot);
    }
    if let Some(model) = exp.beam() {
        let c = g
            .beams
            .iter()
            .position(|b| b.model == model)
            .expect("the beam car");
        g.reset_beam(c, at, heading);
        g.sleep.beams_off = true;
        return Ours::Beam(c);
    }
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "sedan")
        .expect("a sedan");
    let group = g.vehs[slot].group;
    g.despawn_vehicle(slot);
    let slot = g
        .spawn_vehicle("sedan", exp.file(), group, at, heading, false, None)
        .unwrap();
    if exp == Exp::CageCar && g.cage_of(slot).is_none() {
        assert!(g.add_cage_car(slot, cage_strength()), "a cage");
    }
    Ours::Jolt(slot)
}

/// A car of the stage A list given its file's cabin cage, with `SOFTCAR_CAGED` set (D-202 step
/// two, the sedan family measured).
fn cage_if_asked(g: &mut Game, slot: usize) {
    if std::env::var_os("SOFTCAR_CAGED").is_none() || g.cage_of(slot).is_some() {
        return;
    }
    if let Some(c) = g.vehs[slot].file.cage {
        assert!(g.add_cage_car(slot, c.strength), "a cage");
    }
}

/// The game cage's strength in the lab, `SOFTCAR_CAGE_STRENGTH` (1 if not set).
fn cage_strength() -> f32 {
    std::env::var("SOFTCAR_CAGE_STRENGTH")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0)
}

/// Another sedan as the town has it (a striker, a parked car), parked.
fn other(g: &mut Game, at: Vec3, heading: f32) -> usize {
    let file = Exp::Today.file();
    let group = g.vehs.len() as u32 + 1;
    g.spawn_vehicle("sedan", file, group, at, heading, false, None)
        .unwrap()
}

/// Its frame: place, rotation, velocity.
fn frame_of(g: &Game, o: Ours) -> (Vec3, Quat, Vec3) {
    match o {
        Ours::Jolt(s) => {
            let b = g.world.body(g.vehs[s].built.chassis).unwrap();
            (
                Vec3::from(b.position()),
                Quat::from(b.rotation()),
                Vec3::from(b.linear_velocity()),
            )
        }
        Ours::Beam(c) => {
            let (p, r) = g.beams[c].body.frame();
            (p, r, g.beams[c].body.velocity())
        }
    }
}

/// Every body of a Jolt car and whoever sits in it.
fn bodies_of(g: &Game, slot: usize) -> Vec<BodyId> {
    let veh = &g.vehs[slot];
    std::iter::once(veh.built.chassis)
        .chain(
            veh.built
                .panels
                .iter()
                .filter(|p| p.weld.is_some())
                .map(|p| p.body),
        )
        .chain(veh.seat.as_ref().map(|s| s.body))
        .chain(
            g.riders
                .iter()
                .filter(|r| r.car == Car::Jolt(slot))
                .filter_map(|r| r.seat.as_ref().map(|s| s.body)),
        )
        .collect()
}

/// Sets a car going at `v` (and turning at `w` about its middle).
fn launch(g: &mut Game, o: Ours, v: Vec3, w: Vec3) {
    match o {
        Ours::Jolt(s) => {
            let (c, _, _) = frame_of(g, o);
            for b in bodies_of(g, s) {
                if let Ok(mut b) = g.world.body_mut(b) {
                    let p = Vec3::from(b.position());
                    b.activate();
                    let _ = b.set_linear_velocity((v + w.cross(p - c)).into());
                    let _ = b.set_angular_velocity(w.into());
                }
            }
        }
        Ours::Beam(k) => {
            let (c, _, _) = frame_of(g, o);
            for n in g.beams[k].body.nodes.iter_mut() {
                n.v = v + w.cross(n.x - c);
            }
        }
    }
}

/// Turns a car about its middle by `q` and moves it up by `dy`, standing still.
fn turn_car(g: &mut Game, o: Ours, q: Quat, dy: f32) {
    let (c, _, _) = frame_of(g, o);
    match o {
        Ours::Jolt(s) => {
            for b in bodies_of(g, s) {
                if let Ok(mut b) = g.world.body_mut(b) {
                    let p = Vec3::from(b.position());
                    let r = Quat::from(b.rotation());
                    let np = c + q * (p - c) + Vec3::Y * dy;
                    let _ = b.set_position_and_rotation(
                        v3(np),
                        (q * r).into(),
                        oxijolt::Activation::Activate,
                    );
                    let _ = b.set_linear_velocity(oxijolt::Vec3::ZERO);
                    let _ = b.set_angular_velocity(oxijolt::Vec3::ZERO);
                }
            }
        }
        Ours::Beam(k) => {
            for n in g.beams[k].body.nodes.iter_mut() {
                n.x = c + q * (n.x - c) + Vec3::Y * dy;
                n.v = Vec3::ZERO;
            }
        }
    }
}

/// How far ahead (+) and behind (-) of its middle, and to each side, a car reaches, in its frame.
fn reach(g: &Game, o: Ours) -> (Vec3, Vec3) {
    match o {
        Ours::Jolt(s) => g.vehs[s].bounds,
        Ours::Beam(c) => {
            let b = &g.beams[c].body;
            let (lo, hi) = b.shape.iter().fold(
                (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                |(a, z), p| (a.min(*p), z.max(*p)),
            );
            (lo, hi)
        }
    }
}

/// Each panel's eight corners in its car's frame (a Jolt car), by panel; or each point (a beam car).
fn shape_now(g: &Game, o: Ours) -> Vec<Vec<Vec3>> {
    let (cp, cr, _) = frame_of(g, o);
    let inv = cr.inverse();
    match o {
        Ours::Jolt(s) => {
            let v = &g.vehs[s];
            v.built
                .panels
                .iter()
                .zip(&v.file.panels)
                .map(|(p, f)| {
                    if p.weld.is_none() {
                        return Vec::new();
                    }
                    let Some((pp, pr)) = pose(&g.world, p.body) else {
                        return Vec::new();
                    };
                    let h = Vec3::from(f.size) / 2.0;
                    (0..8)
                        .map(|k| {
                            let c = Vec3::new(
                                if k & 1 == 0 { -h.x } else { h.x },
                                if k & 2 == 0 { -h.y } else { h.y },
                                if k & 4 == 0 { -h.z } else { h.z },
                            );
                            inv * (pp + pr * c - cp)
                        })
                        .collect()
                })
                .collect()
        }
        Ours::Beam(c) => g.beams[c]
            .body
            .nodes
            .iter()
            .map(|n| vec![inv * (n.x - cp)])
            .collect(),
    }
}

/// What one crash did.
#[derive(Default, Debug, Clone)]
pub(super) struct Out {
    pub met: f32,
    pub car_g: f32,
    pub driver_g: f32,
    pub driver_lost: f32,
    pub died: bool,
    pub thrown: bool,
    /// The most its driver's and its passenger's seat holds carried, over three ticks as the hold's
    /// own rule takes it (kN), and what they carried standing before the crash.
    pub seats: [f32; 2],
    pub seats_rest: [f32; 2],
    /// The most and the last the front or rear bumper stood pushed in (m).
    pub bumper_peak: f32,
    pub bumper_end: f32,
    /// What its bumpers' carriers (or, with none, the bumpers themselves) were left crushed (m):
    /// the crumple zone's first stage.
    pub crumple: f32,
    /// What its bumpers kept pushed in on what holds them (their frame end, or the chassis): the
    /// bumper's own crush, without a frame end's bend.
    pub bumper_own: f32,
    /// The fastest it came back off what it met (m/s, backwards along its first way).
    pub rebound: f32,
    /// The most any part moved against the car's frame once it had settled, by zone (m), with
    /// the part.
    pub nose: (f32, String),
    pub tail: (f32, String),
    pub cabin: (f32, String),
    /// Headroom lost over the driver's head, and the driver's door's inner face in (m).
    pub headroom: f32,
    pub door_in: f32,
    pub off: Vec<String>,
    /// Doors swinging on their hinges, their latches sprung (not counted as bent).
    pub opened: Vec<String>,
    /// The most it tilted (deg, its up from the world's).
    pub tilt: f32,
    pub gives: u32,
    pub glass_broke: bool,
    /// After it: backed 3 s with the wheel straight, metres and degrees turned (a fresh car's for
    /// the slow hits' "drives as before").
    pub backed: (f32, f32),
    /// The step of its world meanwhile (ms, mean).
    pub step_ms: f32,
    /// How far the front went in across it (m, kept, 3 s after): at each of `ACROSS` m from the
    /// middle, the frontmost face of the front panels against where it was built.
    pub front: Vec<(f32, f32)>,
}

fn fmt_mm(x: f32) -> String {
    format!("{:.0} cm", x * 100.0)
}

/// What car `slot`'s driver's seat hold and its first passenger's carry now (N): 0 for an empty
/// seat or a torn hold.
fn seat_holds(g: &Game, slot: usize) -> [f32; 2] {
    let force = |w: Option<ConstraintId<FixedConstraint>>| {
        w.and_then(|w| g.world.constraint(w).ok())
            .map_or(0.0, |c| Vec3::from(c.total_lambda_position()).length() / DT)
    };
    let driver = force(g.vehs[slot].seat.as_ref().map(|s| s.weld));
    let rider = force(
        g.riders
            .iter()
            .filter(|r| r.car == Car::Jolt(slot))
            .find_map(|r| r.seat.as_ref().map(|s| s.weld)),
    );
    [driver, rider]
}

pub(super) fn line(exp: Exp, s: Scene, o: &Out) -> String {
    format!(
        "SOFTCAR {} | {} | met {:.1} mph | car {:.0} g | driver {:.0} g, lost {:.0} mph{}{} | seats held {:.1}/{:.1} kN at most, {:.2}/{:.2} standing | bumper in {} at most, {} left | crumple {} | nose {} ({}) | cabin {} ({}) | tail {} ({}) | headroom -{} | door in {} | off [{}] | swung open [{}] | tilted {:.0} deg | joints gave {} | glass broke {} | backed {:.1} m turning {:.1} deg | step {:.2} ms",
        exp.name(),
        s.word(),
        o.met / MPH,
        o.car_g,
        o.driver_g,
        o.driver_lost / MPH,
        if o.died { ", DIED" } else { "" },
        if o.thrown { ", thrown" } else { "" },
        o.seats[0],
        o.seats[1],
        o.seats_rest[0],
        o.seats_rest[1],
        fmt_mm(o.bumper_peak),
        fmt_mm(o.bumper_end),
        fmt_mm(o.crumple),
        fmt_mm(o.nose.0),
        o.nose.1,
        fmt_mm(o.cabin.0),
        o.cabin.1,
        fmt_mm(o.tail.0),
        o.tail.1,
        fmt_mm(o.headroom),
        fmt_mm(o.door_in),
        o.off.join(" "),
        o.opened.join(" "),
        o.tilt,
        o.gives,
        o.glass_broke,
        o.backed.0,
        o.backed.1,
        o.step_ms
    )
}

/// Each bumper's middle in the frame of what holds it (its frame end, or the chassis).
fn bumpers_on_base(g: &Game, o: Ours) -> Vec<(String, Vec3)> {
    let Ours::Jolt(s) = o else {
        return Vec::new();
    };
    g.vehs[s]
        .built
        .panels
        .iter()
        .filter(|p| p.id.ends_with("bumper") && p.weld.is_some())
        .filter_map(|p| {
            let (bp, br) = pose(&g.world, p.base)?;
            let (pp, _) = pose(&g.world, p.body)?;
            Some((p.id.clone(), br.inverse() * (pp - bp)))
        })
        .collect()
}

/// Where across the front its depth is read (m from the middle, + left): the post meets the
/// middle; the corners are past the post's sides.
const ACROSS: [f32; 5] = [-0.75, -0.4, 0.0, 0.4, 0.75];

/// The frontmost face at `x` across the car (its frame) of the panels whose middle stood more
/// than 1.2 m forward and less than 0.2 m up when built (the bumper, grille, lamps, frame and
/// engine, not the bonnet, which folds up over the post; index-matched to `built`): each panel's four front corners make
/// its front edge, read where it spans `x`.
fn front_at(shape: &[Vec<Vec3>], built: &[Vec<Vec3>], x: f32) -> Option<f32> {
    shape
        .iter()
        .zip(built)
        .filter(|(_, b)| {
            b.len() == 8
                && b.iter().map(|c| c.z).sum::<f32>() / 8.0 > 1.2
                && b.iter().map(|c| c.y).sum::<f32>() / 8.0 < 0.2
        })
        .filter_map(|(c, _)| {
            if c.len() != 8 {
                return None;
            }
            let mut k: Vec<Vec3> = c.clone();
            k.sort_by(|a, b| b.z.total_cmp(&a.z));
            let front = &k[..4];
            let (mut l, mut r) = (front[0], front[0]);
            for q in front {
                if q.x < l.x {
                    l = *q;
                }
                if q.x > r.x {
                    r = *q;
                }
            }
            if x < l.x - 1e-3 || x > r.x + 1e-3 {
                return None;
            }
            let t = if (r.x - l.x).abs() < 1e-4 {
                0.5
            } else {
                (x - l.x) / (r.x - l.x)
            };
            Some(l.z + (r.z - l.z) * t)
        })
        .fold(None, |m: Option<f32>, z| Some(m.map_or(z, |m| m.max(z))))
}

/// How far in the front went at each of `ACROSS` (m, built against now).
fn front_depth(built: &[Vec<Vec3>], now: &[Vec<Vec3>]) -> Vec<(f32, f32)> {
    ACROSS
        .iter()
        .filter_map(|&x| {
            let b = front_at(built, built, x)?;
            let n = front_at(now, built, x).unwrap_or(b - 1.0);
            Some((x, b - n))
        })
        .collect()
}

/// The front and rear bumpers pushed in (m, against how they were built), the larger.
fn bumpers_in(g: &Game, o: Ours, built: &[Vec<Vec3>]) -> f32 {
    let Ours::Jolt(s) = o else {
        return 0.0;
    };
    let now = shape_now(g, o);
    let v = &g.vehs[s];
    let mut most = 0.0f32;
    for (i, p) in v.built.panels.iter().enumerate() {
        if !p.id.ends_with("bumper") || now[i].is_empty() {
            continue;
        }
        let mid = |c: &[Vec3]| c.iter().copied().sum::<Vec3>() / c.len() as f32;
        let d = mid(&now[i]).z - mid(&built[i]).z;
        let inward = if p.id.starts_with("front") { -d } else { d };
        most = most.max(inward);
    }
    most
}

/// The film's frames: every 6 ticks, each box of our car and the other car (world pose, half
/// extents, colour name), each sheet's and beam car's triangles, and the statics drawn.
struct Film {
    on: bool,
    frames: Vec<String>,
}

impl Film {
    fn new() -> Film {
        Film {
            on: std::env::var_os("SOFTCAR_FILM").is_some(),
            frames: Vec::new(),
        }
    }

    fn boxes_of(g: &Game, s: usize, out: &mut Vec<String>) {
        let v = &g.vehs[s];
        let mut add = |b: BodyId, h: Vec3, col: &str| {
            if let Some((p, r)) = pose(&g.world, b) {
                out.push(format!(
                    "[{:.3},{:.3},{:.3},{:.4},{:.4},{:.4},{:.4},{:.3},{:.3},{:.3},\"{}\"]",
                    p.x, p.y, p.z, r.x, r.y, r.z, r.w, h.x, h.y, h.z, col
                ));
            }
        };
        add(
            v.built.chassis,
            Vec3::from(v.file.chassis.size) / 2.0,
            &v.file.chassis.colour,
        );
        for (p, f) in v.built.panels.iter().zip(&v.file.panels) {
            // (a torn piece is drawn too: it lies where it fell)
            add(p.body, Vec3::from(f.size) / 2.0, &f.colour);
        }
        if let Ride::Car(id) = v.built.vehicle
            && let Ok(c) = g.world.vehicle(id)
        {
            for i in 0..c.wheel_count() {
                if let Some((p, r)) = c.wheel_world_transform(i) {
                    let (rad, w) = v.file.wheel_size(i as usize);
                    let p = Vec3::new(p.x as f32, p.y as f32, p.z as f32);
                    let r = Quat::from(r);
                    out.push(format!(
                        "[{:.3},{:.3},{:.3},{:.4},{:.4},{:.4},{:.4},{:.3},{:.3},{:.3},\"tyre\"]",
                        p.x,
                        p.y,
                        p.z,
                        r.x,
                        r.y,
                        r.z,
                        r.w,
                        rad * 0.75,
                        w / 2.0,
                        rad * 0.75
                    ));
                }
            }
        }
    }

    fn take(
        &mut self,
        g: &Game,
        ours: Ours,
        others: &[usize],
        statics: &[(Vec3, Vec3, bool)],
        cage: Option<&Cage>,
    ) {
        if !self.on {
            return;
        }
        let mut boxes = Vec::new();
        let mut tris = Vec::new();
        if let Some(c) = cage {
            let b = &c.body;
            // (its shell's panels carried on its points, as the page could draw them)
            let pts: Vec<Vec3> = b.nodes.iter().map(|n| n.x).collect();
            for sk in &c.skins {
                let (p, q) = sk.pose(&pts);
                let colour = if sk.colour == "steel" {
                    "steel"
                } else {
                    "maroon"
                };
                boxes.push(format!(
                    "[{:.3},{:.3},{:.3},{:.4},{:.4},{:.4},{:.4},{:.3},{:.3},{:.3},\"{}\"]",
                    p.x, p.y, p.z, q.x, q.y, q.z, q.w, sk.half.x, sk.half.y, sk.half.z, colour
                ));
            }
            // (a mesh's own triangles, D-202's addition)
            for f in &b.faces {
                let p = f.n.map(|i| b.nodes[i as usize].x);
                tris.push(format!(
                    "[{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},\"{}\"]",
                    p[0].x,
                    p[0].y,
                    p[0].z,
                    p[1].x,
                    p[1].y,
                    p[1].z,
                    p[2].x,
                    p[2].y,
                    p[2].z,
                    b.colours
                        .get(f.colour as usize)
                        .map_or("maroon", |s| s.as_str())
                ));
            }
            // (the pillars, drawn as thin boxes between their ends)
            for r in &b.rods {
                let (a, z) = (b.nodes[r.a as usize].x, b.nodes[r.b as usize].x);
                let mid = (a + z) / 2.0;
                let d = z - a;
                let q = Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y));
                boxes.push(format!(
                    "[{:.3},{:.3},{:.3},{:.4},{:.4},{:.4},{:.4},{:.3},{:.3},{:.3},\"black\"]",
                    mid.x,
                    mid.y,
                    mid.z,
                    q.x,
                    q.y,
                    q.z,
                    q.w,
                    r.r,
                    d.length() / 2.0,
                    r.r
                ));
            }
        }
        match ours {
            Ours::Jolt(s) => {
                Self::boxes_of(g, s, &mut boxes);
                for sh in &g.vehs[s].built.sheets {
                    if let Some(sheet) = sh.sheet.as_ref() {
                        let pts = sheet.points(&g.world);
                        for f in &sheet.faces {
                            let p = f.map(|i| pts[i as usize]);
                            tris.push(format!(
                                "[{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},\"{}\"]",
                                p[0].x,
                                p[0].y,
                                p[0].z,
                                p[1].x,
                                p[1].y,
                                p[1].z,
                                p[2].x,
                                p[2].y,
                                p[2].z,
                                sh.spec.colour
                            ));
                        }
                    }
                }
            }
            Ours::Beam(c) => {
                let b = &g.beams[c].body;
                for f in &b.faces {
                    let p = f.n.map(|i| b.nodes[i as usize].x);
                    tris.push(format!(
                        "[{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},\"{}\"]",
                        p[0].x,
                        p[0].y,
                        p[0].z,
                        p[1].x,
                        p[1].y,
                        p[1].z,
                        p[2].x,
                        p[2].y,
                        p[2].z,
                        b.colours
                            .get(f.colour as usize)
                            .map_or("olive", |s| s.as_str())
                    ));
                }
            }
        }
        for &s in others {
            Self::boxes_of(g, s, &mut boxes);
        }
        let st: Vec<String> = statics
            .iter()
            .map(|(p, h, cyl)| {
                format!(
                    "[{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{}]",
                    p.x, p.y, p.z, h.x, h.y, h.z, cyl
                )
            })
            .collect();
        let (c, _, _) = frame_of(g, ours);
        self.frames.push(format!(
            "{{\"t\":{},\"centre\":[{:.3},{:.3},{:.3}],\"boxes\":[{}],\"tris\":[{}],\"statics\":[{}]}}",
            self.frames.len(),
            c.x,
            c.y,
            c.z,
            boxes.join(","),
            tris.join(","),
            st.join(",")
        ));
    }

    fn save(&self, name: &str) {
        if !self.on || self.frames.is_empty() {
            return;
        }
        let dir = repo_root().join("train/runs/softcar/frames");
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(
            dir.join(format!("{name}.jsonl")),
            self.frames.join("\n") + "\n",
        );
    }
}

/// Backs the car 3 s with the wheel straight (reverse, W held): metres and degrees turned.
fn back_up(
    g: &mut Game,
    o: Ours,
    cage: &mut Option<Cage>,
    slot: Option<usize>,
    gear: i32,
) -> (f32, f32) {
    let (p0, r0, _) = frame_of(g, o);
    match o {
        Ours::Jolt(s) => g.set_gear(s, gear),
        Ours::Beam(c) => g.beams[c].body.set_gear(gear),
    }
    for _ in 0..(3.0 / DT) as usize {
        g.players[0].input.f = 1.0;
        g.players[0].input.s = 0.0;
        g.players[0].input.hb = false;
        tick(g, cage, slot);
    }
    g.players[0].input.f = 0.0;
    let (p1, r1, _) = frame_of(g, o);
    let h = |r: Quat| {
        let f = r * Vec3::Z;
        f.x.atan2(f.z)
    };
    let mut d = (h(r1) - h(r0)).to_degrees();
    while d > 180.0 {
        d -= 360.0;
    }
    while d < -180.0 {
        d += 360.0;
    }
    ((p1 - p0).with_y(0.0).length(), d)
}

/// `exp` through scene `s`.
pub(super) fn crash(exp: Exp, s: Scene) -> Out {
    let mut g = game();
    let mut statics: Vec<(Vec3, Vec3, bool)> = Vec::new();
    let mut others: Vec<usize> = Vec::new();
    // ours at the far floor's middle, facing +z (backing in: facing -z; struck: parked)
    let heading = match s {
        Scene::Tail(_) => 180.0,
        _ => 0.0,
    };
    let start = AT + Vec3::new(0.0, 0.0, -20.0);
    let ours = make(&mut g, exp, start, heading);
    for _ in 0..60 {
        g.step();
    }
    let jslot = match ours {
        Ours::Jolt(s) => Some(s),
        Ours::Beam(_) => None,
    };
    let mut cage = cage_for(&g, exp, ours);
    match ours {
        Ours::Jolt(slot) => {
            g.enter_running(0, slot).expect("at the wheel");
            if s.passenger() && g.passenger_seats(Car::Jolt(slot)) > 0 {
                let _ = g.ride_shotgun_in(1, Car::Jolt(slot), 0);
            }
        }
        Ours::Beam(c) => g.enter_beam_running(0, c),
    }
    for _ in 0..40 {
        tick(&mut g, &mut cage, jslot);
    }
    let (lo, hi) = reach(&g, ours);
    let (c0, r0, _) = frame_of(&g, ours);
    let fwd = r0 * Vec3::Z;
    let left = r0 * Vec3::X;
    // the scene's things, placed against where it stands now
    let gap = 0.5;
    match s {
        Scene::Post(_) => {
            let p = c0 + fwd * (hi.z + gap + 0.12);
            post(&mut g, p.with_y(AT.y));
            statics.push((p.with_y(1.5), Vec3::new(0.12, 1.5, 0.12), true));
        }
        Scene::Tail(_) => {
            let p = c0 - fwd * (-lo.z + gap + 0.12);
            post(&mut g, p.with_y(AT.y));
            statics.push((p.with_y(1.5), Vec3::new(0.12, 1.5, 0.12), true));
        }
        Scene::Rear(_) => {
            // its tail 0.5 m ahead of our nose (a sedan's tail is 2.24 m behind its middle)
            let at = c0 + fwd * (hi.z + gap + 2.24);
            others.push(other(&mut g, at.with_y(AT.y), heading));
        }
        Scene::Side(_) => {
            // a sedan facing our left side, its nose 0.5 m off it, square on our driver's door (its
            // middle along the car, from the car's own file: the sedan's 0.6 m ahead of its middle)
            let door_z = match ours {
                Ours::Jolt(sl) => g.vehs[sl]
                    .file
                    .panels
                    .iter()
                    .find(|p| p.id == "door_l")
                    .map_or(0.6, |p| p.at[2]),
                Ours::Beam(_) => 0.6,
            };
            let at = c0 + left * (hi.x + gap + 2.24) + fwd * door_z;
            others.push(other(&mut g, at.with_y(AT.y), heading - 90.0));
        }
        Scene::Scrape(_) => {
            // a wall along our way, its face 0.5 m off our left side, from 3 m ahead on
            let half = Vec3::new(0.3, 1.0, 20.0);
            let p = c0 + left * (hi.x + gap + 1.5 + half.x) + fwd * 21.0;
            wall(&mut g, p.with_y(1.0), half);
            statics.push((p.with_y(1.0), half, false));
        }
        Scene::Roll(_) => {
            turn_car(&mut g, ours, Quat::IDENTITY, 0.3);
            if let Some(c) = cage.as_mut() {
                for nd in c.body.nodes.iter_mut() {
                    nd.x += Vec3::Y * 0.3;
                    nd.v = Vec3::ZERO;
                }
            }
        }
        Scene::Drop(m) => {
            // upside down, its roof's top `m` above the floor
            let q = Quat::from_axis_angle(fwd, std::f32::consts::PI);
            // (turned about its middle its roof's top, `hi.y` over the middle, is as far under)
            let dy = AT.y + m - (c0.y - hi.y);
            turn_car(&mut g, ours, q, dy);
            if let Some(c) = cage.as_mut() {
                for nd in c.body.nodes.iter_mut() {
                    nd.x = c0 + q * (nd.x - c0) + Vec3::Y * dy;
                    nd.v = Vec3::ZERO;
                }
            }
        }
    }
    for _ in 0..10 {
        tick(&mut g, &mut cage, jslot);
    }
    let built = shape_now(&g, ours);
    let on_base0 = bumpers_on_base(&g, ours);
    let cage_built = cage.as_ref().map(|c| c.local(&g.world));
    // the driver's head and outer shoulder, in the car's frame (a Jolt car)
    let (head, roof_low0, door0) = cabin_marks(&g, ours, cage.as_ref());
    let mph = match s {
        Scene::Post(v) | Scene::Tail(v) | Scene::Rear(v) | Scene::Scrape(v) | Scene::Roll(v) => v,
        Scene::Side(v) => v,
        Scene::Drop(_) => 0.0,
    };
    let v = mph * MPH / 3.6;
    // in the gear a driver would be in at that speed (as crash.rs), going as it says
    if let Ours::Jolt(slot) = ours
        && !matches!(s, Scene::Side(_) | Scene::Drop(_) | Scene::Roll(_))
        && !g.vehs[slot].file.engine.electric
    {
        let gear = if matches!(s, Scene::Tail(_)) {
            -1
        } else {
            1 + (v > 8.0) as i32 + (v > 14.0) as i32
        };
        g.set_gear(slot, gear);
    }
    match s {
        Scene::Post(_) | Scene::Rear(_) => launch(&mut g, ours, fwd * v, Vec3::ZERO),
        Scene::Tail(_) => launch(&mut g, ours, -fwd * v, Vec3::ZERO),
        Scene::Scrape(_) => {
            let way = (fwd * 10f32.to_radians().cos() + left * 10f32.to_radians().sin()) * v;
            launch(&mut g, ours, way, Vec3::ZERO)
        }
        Scene::Roll(_) => launch(&mut g, ours, -left * v, fwd * 5.0),
        Scene::Side(_) => {
            g.players[0].input.hb = true;
            let o = others[0];
            let bodies = bodies_of(&g, o);
            for b in bodies {
                if let Ok(mut b) = g.world.body_mut(b) {
                    b.activate();
                    let _ = b.set_linear_velocity((-left * v).into());
                }
            }
        }
        Scene::Drop(_) => {}
    }
    // (the frame set going with its car, as every body of the car is)
    if let (Some(c), Some(slot)) = (cage.as_mut(), jslot)
        && let Ok(b) = g.world.body(g.vehs[slot].built.chassis)
    {
        let (cp, cv, cw) = (
            Vec3::from(b.position()),
            Vec3::from(b.linear_velocity()),
            Vec3::from(b.angular_velocity()),
        );
        for nd in c.body.nodes.iter_mut() {
            nd.v = cv + cw.cross(nd.x - cp);
        }
    }
    let mut film = Film::new();
    let mut out = Out::default();
    let mut speeds: VecDeque<f32> = VecDeque::new();
    let mut vels: VecDeque<Vec3> = VecDeque::new();
    let mut dvels: VecDeque<Vec3> = VecDeque::new();
    let mut dspeeds: VecDeque<f32> = VecDeque::new();
    let mut seat_recent: [VecDeque<f32>; 2] = [VecDeque::new(), VecDeque::new()];
    // (`SOFTCAR_CONTACTS=1`: every new contact of its panels and its seated people printed)
    if std::env::var_os("SOFTCAR_CONTACTS").is_some()
        && let Some(slot) = jslot
        && let Ok(mut t) = g.flesh_contacts.trace.write()
    {
        for p in &g.vehs[slot].built.panels {
            t.insert(p.body, format!("{}:{}", g.vehs[slot].model, p.id));
        }
        if let Some(s) = g.vehs[slot].seat.as_ref() {
            t.insert(s.body, "driver".into());
        }
        for r in g.riders.iter().filter(|r| r.car == Car::Jolt(slot)) {
            if let Some(s) = r.seat.as_ref() {
                t.insert(s.body, "passenger".into());
            }
        }
    }
    if let Some(slot) = jslot {
        out.seats_rest = seat_holds(&g, slot).map(|f| f / 1000.0);
    }
    let secs = match s {
        Scene::Roll(_) => 6.0,
        _ => 4.0,
    };
    let (mut spent, mut ticks) = (0.0f64, 0u32);
    for i in 0..(secs / DT) as usize {
        if i % 6 == 0 {
            film.take(&g, ours, &others, &statics, cage.as_ref());
        }
        if std::env::var_os("SOFTCAR_CONTACTS").is_some() {
            println!("TICK {}", g.tick);
        }
        let t0 = std::time::Instant::now();
        tick(&mut g, &mut cage, jslot);
        spent += t0.elapsed().as_secs_f64();
        ticks += 1;
        let (_, cr, cv) = frame_of(&g, ours);
        // (backing in, its way is its tail's)
        let way = if matches!(s, Scene::Tail(_)) {
            -fwd
        } else {
            fwd
        };
        if i > 3 {
            out.rebound = out.rebound.max(-cv.dot(way));
        }
        out.tilt = out
            .tilt
            .max((cr * Vec3::Y).angle_between(Vec3::Y).to_degrees());
        speeds.push_back(cv.length());
        if speeds.len() > RAM_TICKS {
            speeds.pop_front();
        }
        let was = speeds.iter().copied().fold(0.0, f32::max);
        if i < 3 {
            out.met = out.met.max(cv.length() * 3.6);
        }
        vels.push_back(cv);
        if vels.len() > 4 {
            vels.pop_front();
        }
        if vels.len() == 4 {
            out.car_g = out
                .car_g
                .max((vels[3] - vels[0]).length() / (3.0 * DT) / 9.81);
        }
        let _ = was;
        if matches!(g.players[0].mode, Mode::Thrown { .. }) {
            out.thrown = true;
        }
        if let Some(slot) = jslot {
            for (k, f) in seat_holds(&g, slot).into_iter().enumerate() {
                let r = &mut seat_recent[k];
                r.push_back(f);
                if r.len() > 3 {
                    r.pop_front();
                }
                let avg = r.iter().sum::<f32>() / r.len() as f32 / 1000.0;
                out.seats[k] = out.seats[k].max(avg);
            }
        }
        if matches!(g.players[0].mode, Mode::Dead { .. }) {
            out.died = true;
        }
        if !out.died
            && let Some((_, dv)) = super::crash::body_of(&g, 0)
            && dv.is_finite()
        {
            dvels.push_back(dv);
            if dvels.len() > 4 {
                dvels.pop_front();
            }
            if dvels.len() == 4 {
                out.driver_g = out
                    .driver_g
                    .max((dvels[3] - dvels[0]).length() / (3.0 * DT) / 9.81);
            }
            dspeeds.push_back(dv.length());
            if dspeeds.len() > RAM_TICKS {
                dspeeds.pop_front();
            }
            let top = dspeeds.iter().copied().fold(0.0, f32::max);
            out.driver_lost = out.driver_lost.max((top - dv.length()) * 3.6);
        }
        out.bumper_peak = out.bumper_peak.max(bumpers_in(&g, ours, &built));
    }
    // (met: the speed as it began, for the striker its own)
    if let Scene::Side(_) = s {
        out.met = mph * MPH;
    }
    out.step_ms = (spent / ticks.max(1) as f64 * 1000.0) as f32;
    // settled three seconds more: a sprung bumper creeps back out once it has stood still
    g.players[0].input.hb = false;
    for i in 0..180 {
        if i % 6 == 0 {
            film.take(&g, ours, &others, &statics, cage.as_ref());
        }
        tick(&mut g, &mut cage, jslot);
    }
    film.take(&g, ours, &others, &statics, cage.as_ref());
    film.save(&format!("{}-{}", exp.name(), s.file_word()));
    out.bumper_end = bumpers_in(&g, ours, &built);
    out.front = match (cage.as_ref(), cage_built.as_ref()) {
        (Some(c), Some(b0)) if c.skins.is_empty() => mesh::front_depth(b0, &c.local(&g.world)),
        _ => front_depth(&built, &shape_now(&g, ours)),
    };
    out.bumper_own = bumpers_on_base(&g, ours)
        .iter()
        .zip(&on_base0)
        .map(|((id, a), (_, b))| {
            let d = a.z - b.z;
            if id.starts_with("front") { -d } else { d }
        })
        .fold(0.0, f32::max);
    let now = shape_now(&g, ours);
    match ours {
        Ours::Jolt(slot) => {
            let v = &g.vehs[slot];
            for (i, p) in v.built.panels.iter().enumerate() {
                if now[i].is_empty() {
                    out.off.push(p.id.clone());
                    continue;
                }
                let moved = now[i]
                    .iter()
                    .zip(&built[i])
                    .map(|(a, b)| a.distance(*b))
                    .fold(0.0, f32::max);
                let z = zone(&v.file, &p.id);
                // (the glass is its own: whether it broke)
                if p.id.contains("windscreen") {
                    continue;
                }
                if matches!(p.weld, Some(vehicle::Mount::Hinge(_))) && p.id.starts_with("door") {
                    out.opened.push(p.id.clone());
                    continue;
                }
                if p.id.ends_with("bumper_carrier")
                    || (p.id.ends_with("bumper")
                        && !v
                            .built
                            .panels
                            .iter()
                            .any(|q| q.id == format!("{}_carrier", p.id)))
                {
                    let mid = |c: &[Vec3]| c.iter().copied().sum::<Vec3>() / c.len() as f32;
                    let d = mid(&now[i]).z - mid(&built[i]).z;
                    let inward = if p.id.starts_with("front") { -d } else { d };
                    out.crumple = out.crumple.max(inward);
                }
                let slot = match z {
                    "nose" => &mut out.nose,
                    "tail" => &mut out.tail,
                    "cabin" => &mut out.cabin,
                    _ => continue,
                };
                if moved > slot.0 {
                    *slot = (moved, p.id.clone());
                }
                out.gives += p.joints.iter().map(|j| j.gives).sum::<u32>();
            }
            out.glass_broke = out
                .off
                .iter()
                .any(|id| id.starts_with("windscreen") || id == "rear_windscreen");
        }
        Ours::Beam(c) => {
            // the points by where they stood along it: the front quarter the nose, the back
            // quarter the tail
            let b = &g.beams[c].body;
            let (zlo, zhi) = b
                .shape
                .iter()
                .fold((f32::MAX, f32::MIN), |(a, z), p| (a.min(p.z), z.max(p.z)));
            let q = (zhi - zlo) / 4.0;
            for (i, pts) in now.iter().enumerate() {
                let moved = pts[0].distance(built[i][0]);
                let z = b.shape[i].z;
                let name = b
                    .names
                    .iter()
                    .find(|(_, k)| **k as usize == i)
                    .map_or(format!("point {i}"), |(n, _)| n.clone());
                let slot = if z > zhi - q {
                    &mut out.nose
                } else if z < zlo + q {
                    &mut out.tail
                } else {
                    &mut out.cabin
                };
                if moved > slot.0 {
                    *slot = (moved, name);
                }
            }
            out.off = vec![format!("{} beams torn", b.broken)];
        }
    }
    let (_, roof_low1, door1) = cabin_marks(&g, ours, cage.as_ref());
    if let Ours::Jolt(slot) = ours
        && let Some(c) = g.cage_of(slot)
    {
        let (d, name) = c.most_moved(&g.world);
        let now = c.local(&g.world);
        let inward = |n: &str| {
            let i = c.body.names[n] as usize;
            (c.built[i].x - now[i].x) * 100.0
        };
        println!(
            "CAGEDOOR {} | {} | door middle in {:.1} cm, B post foot in {:.1} cm, side middle in {:.1} cm | door off {}",
            exp.name(),
            s.word(),
            inward("m0l"),
            inward("b1l"),
            inward("m1l"),
            g.vehs[slot]
                .built
                .panels
                .iter()
                .any(|p| p.id == "door_l" && p.weld.is_none())
        );
        if d > out.cabin.0 {
            out.cabin = (d, format!("cage {name}"));
        }
        out.off.push(format!("{} cage beams torn", c.body.broken));
        out.gives = c
            .body
            .beams
            .iter()
            .filter(|b| (b.rest - b.rest0).abs() > 0.005)
            .count() as u32;
    }
    // the beam frame's points: the most any moved against the chassis, as the cabin's
    if let (Some(c), Some(b0)) = (cage.as_ref(), cage_built.as_ref()) {
        let now = c.local(&g.world);
        for (i, (a, b)) in now.iter().zip(b0).enumerate() {
            if c.body.anchors.iter().any(|an| an.node as usize == i) {
                continue;
            }
            let moved = a.distance(*b);
            if moved > out.cabin.0 {
                let name = c
                    .body
                    .names
                    .iter()
                    .find(|(_, k)| **k as usize == i)
                    .map_or(format!("point {i}"), |(n, _)| format!("frame {n}"));
                out.cabin = (moved, name);
            }
        }
        out.off.push(format!("{} frame beams torn", c.body.broken));
        out.gives = c
            .body
            .beams
            .iter()
            .filter(|b| (b.rest - b.rest0).abs() > 0.005)
            .count() as u32;
    }
    let _ = head;
    out.headroom = (roof_low0 - roof_low1).max(0.0);
    out.door_in = (door0 - door1).max(0.0);
    if !matches!(s, Scene::Drop(_) | Scene::Roll(_)) && !out.died {
        // (backed away from what it met: a tail hit drives off forward)
        let gear = if matches!(s, Scene::Tail(_)) { 1 } else { -1 };
        out.backed = back_up(&mut g, ours, &mut cage, jslot, gear);
    }
    out
}

/// The driver's head (in the car's frame), the lowest the roof stands over the driver's seat,
/// and the driver's door's inner face (how far out of the middle), for a Jolt car.
fn cabin_marks(g: &Game, o: Ours, cage: Option<&Cage>) -> (Vec3, f32, f32) {
    let Ours::Jolt(s) = o else {
        return (Vec3::ZERO, 0.0, 0.0);
    };
    if let Some(c) = cage.filter(|c| c.body.names.contains_key("atl")) {
        // (the roof's left rail over the driver, the door's middle)
        let roof = c.at(&g.world, "atl").y.min(c.at(&g.world, "btl").y);
        return (Vec3::ZERO, roof, c.at(&g.world, "dml").x);
    }
    let v = &g.vehs[s];
    let head = v
        .file
        .panels
        .iter()
        .find(|p| p.id == "seat_l")
        .map(|p| Vec3::from(p.at) + Vec3::Y * (p.size[1] / 2.0 + 2.0 * DRIVER_HALF[1]))
        .unwrap_or(Vec3::new(0.38, 0.73, -0.15));
    let now = shape_now(g, o);
    let mut roof = f32::MAX;
    let mut door = f32::MAX;
    for (i, p) in v.built.panels.iter().enumerate() {
        if now[i].is_empty() {
            continue;
        }
        // the roof's lowest corner within 0.5 m of the head across and along
        if p.id.starts_with("roof") {
            for c in &now[i] {
                if (c.x - head.x).abs() < 0.6 && (c.z - head.z).abs() < 1.0 {
                    roof = roof.min(c.y);
                }
            }
            // and the roof's plane over the head, where its corners straddle it
            let mid = now[i].iter().copied().sum::<Vec3>() / 8.0;
            roof = roof.min(mid.y + 0.0);
        }
        if p.id == "door_l" || p.id == "door_l_back" {
            for c in &now[i] {
                door = door.min(c.x);
            }
        }
    }
    (head, roof, door)
}

/// The crash set for each experiment picked, three at a time.
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_crashes -- --ignored --nocapture"]
fn softcar_crashes() {
    let jobs: Vec<(Exp, Scene)> = picked()
        .into_iter()
        .flat_map(|e| scenes().into_iter().map(move |s| (e, s)))
        .collect();
    let threads: usize = std::env::var("SOFTCAR_THREADS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3);
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some(&(e, s)) = jobs.get(k) else { break };
                    let o = crash(e, s);
                    println!("{}", line(e, s, &o));
                }
            });
        }
    });
}

// ---- handling ----

/// What the handling measures read: 0 to 60 mph (s), its top (mph), a held turn at 60 km/h and a
/// lane change at 100 km/h (fishtail's verdicts), the roll test's lane change at 80 km/h (the
/// most lateral g, the most roll, over), and the tilt table (uphill wheels off, over; degrees).
#[derive(Debug, Default)]
pub(super) struct Handling {
    pub to60: f32,
    pub top: f32,
    pub held: String,
    pub lane: String,
    pub roll: (f32, f32, f32, bool),
    pub tilt: (f32, f32),
    pub drive_ms: f32,
    /// The cage's beams bent by driving flat out (none should be).
    pub cage_bent: u32,
}

fn rig_of(exp: Exp) -> super::fishtail::Rig {
    if let Exp::Car(i, _) = exp {
        return super::fishtail::Rig::with_file(CARS[i as usize], |f| *f = exp.file());
    }
    match exp.beam() {
        Some(m) => super::fishtail::Rig::new(m),
        None => super::fishtail::Rig::with_file("sedan", |f| *f = exp.file()),
    }
}

/// A rig's tick with its cage ticked first (the cage experiment).
fn rig_step(
    r: &mut super::fishtail::Rig,
    cage: &mut Option<Cage>,
    f: f32,
    st: f32,
) -> super::fishtail::Tick {
    let before = cage.as_ref().and_then(|c| c.before(&r.g.world));
    let t = r.step(f, st);
    if let Some(c) = cage.as_mut() {
        let slot = r.slot;
        let mut ignore = bodies_of(&r.g, slot);
        ignore.extend(r.g.vehs[slot].built.panels.iter().map(|p| p.body));
        c.tick(&mut r.g.world, before, ignore);
    }
    t
}

fn rig_up(r: &mut super::fishtail::Rig, cage: &mut Option<Cage>, kmh: f32) {
    for _ in 0..(90.0 / DT) as u32 {
        if rig_step(r, cage, 1.0, 0.0).kmh >= kmh {
            break;
        }
    }
}

fn rig_with_cage(exp: Exp) -> (super::fishtail::Rig, Option<Cage>) {
    let mut r = rig_of(exp);
    // (up a gear on the engine's revs, as a player shifts: on what the gear makes of the speed,
    // the paddle waited at the limiter while the tyres slipped, D-202 step two, round nine)
    r.by_revs = true;
    if exp == Exp::CageCar && r.g.cage_of(r.slot).is_none() {
        let slot = r.slot;
        assert!(r.g.add_cage_car(slot, cage_strength()), "a cage");
    }
    if let Exp::Car(..) = exp {
        let slot = r.slot;
        cage_if_asked(&mut r.g, slot);
    }
    let cage = match exp.beam() {
        None => cage_for(&r.g, exp, Ours::Jolt(r.slot)),
        Some(_) => None,
    };
    (r, cage)
}

pub(super) fn handling(exp: Exp) -> Handling {
    use super::fishtail::{Move, fmt_v, judge};
    let mut h = Handling::default();
    // 0 to 60 mph and the top: W held, the paddle up at 90% of the redline, 70 s at most
    {
        let (mut r, mut cage) = rig_with_cage(exp);
        let t0 = r.t;
        let (mut to60, mut top) = (f32::NAN, 0.0f32);
        let mut kmhs: Vec<f32> = Vec::new();
        let (mut spent, mut n) = (0.0f64, 0u32);
        for _ in 0..(70.0 / DT) as usize {
            let c = std::time::Instant::now();
            let t = rig_step(&mut r, &mut cage, 1.0, 0.0);
            spent += c.elapsed().as_secs_f64();
            n += 1;
            if to60.is_nan() && t.kmh >= 96.56 {
                to60 = t.t - t0;
            }
            top = top.max(t.kmh);
            kmhs.push(t.kmh);
            let k = kmhs.len();
            if k > 180 && t.kmh - kmhs[k - 181] < 0.2 && t.kmh > 100.0 {
                break;
            }
        }
        h.to60 = to60;
        h.top = top / MPH;
        h.drive_ms = (spent / n.max(1) as f64 * 1000.0) as f32;
        if let Some(c) = cage.as_ref() {
            h.cage_bent = c
                .body
                .beams
                .iter()
                .filter(|b| (b.rest - b.rest0).abs() > 0.002)
                .count() as u32;
        }
    }
    for (kmh, m, slot) in [(60.0, Move::Held, 0), (100.0, Move::Lane(0.25), 1)] {
        let (mut r, mut cage) = rig_with_cage(exp);
        rig_up(&mut r, &mut cage, kmh);
        r.t = 0.0;
        let mut ticks = Vec::new();
        for i in 0..(m.length() / DT).round() as u32 {
            let (f, s) = m.keys(i as f32 * DT);
            ticks.push(rig_step(&mut r, &mut cage, f, s));
        }
        let v = fmt_v(m, &judge(m, &ticks));
        if slot == 0 {
            h.held = v;
        } else {
            h.lane = v;
        }
    }
    // the roll test's lane change at 80 km/h, D then A 0.5 s each
    {
        let (mut r, mut cage) = rig_with_cage(exp);
        rig_up(&mut r, &mut cage, 80.0);
        let mut vels: VecDeque<Vec3> = VecDeque::new();
        let (mut most_g, mut most_roll, mut over) = (0.0f32, 0.0f32, false);
        for i in 0..(3.0 / DT) as u32 {
            let (f, s) = Move::Lane(0.5).keys(i as f32 * DT);
            rig_step(&mut r, &mut cage, f, s);
            let (_, _, v) = r.pose();
            let rot = match r.beam_index() {
                Some(c) => r.g.beams[c].body.frame().1,
                None => pose(&r.g.world, r.g.vehs[r.slot].built.chassis).unwrap().1,
            };
            vels.push_back(v);
            if vels.len() > 6 {
                vels.pop_front();
            }
            if vels.len() == 6 {
                let right = (rot * Vec3::NEG_X).with_y(0.0).normalize_or_zero();
                let g = ((vels[5] - vels[0]) / (5.0 * DT)).dot(right) / 9.81;
                most_g = most_g.max(g.abs());
            }
            let roll = (rot * Vec3::X).y.clamp(-1.0, 1.0).asin().to_degrees();
            most_roll = most_roll.max(roll.abs());
            over |= (rot * Vec3::Y).y < 0.5;
        }
        h.roll = (most_g, most_roll, 0.0, over);
    }
    h.tilt = (f32::NAN, f32::NAN);
    h
}

/// fishtail's tilt table for a file: gravity tilted toward its right half a degree a second on
/// ground gripping 4.0, braked: the angle its uphill wheels leave the ground and the angle it goes
/// over (30° up).
fn tilt(file: VehicleFile) -> (f32, f32) {
    let mut world = gmat::vehicle::new_world(2).expect("a world");
    world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(50.0, 1.0, 50.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(0.0, -1.0, 0.0))
                .friction(4.0),
        )
        .unwrap();
    let mut rec = Recorder::new(DT, 0.002);
    let mut b = vehicle::spawn(&mut world, &mut rec, &file, 1, Vec3::ZERO, 0.0, false).unwrap();
    let held = DriverInput {
        brake: 1.0,
        hand_brake: 1.0,
        ..Default::default()
    };
    let step = |world: &mut PhysicsWorld, b: &mut Built| {
        b.set_input(world, held);
        b.ride(world);
        b.tend_motors(world);
        let _ = world.step(DT);
        b.break_welds(world);
    };
    for _ in 0..120 {
        step(&mut world, &mut b);
    }
    let (mut lift, mut over) = (f32::NAN, f32::NAN);
    let mut angle = 0.0f32;
    while angle < 70.0 {
        angle += 0.5 * DT;
        let a = angle.to_radians();
        let _ = world.set_gravity(oxijolt::Vec3::new(-9.81 * a.sin(), -9.81 * a.cos(), 0.0));
        step(&mut world, &mut b);
        let Some((_, r)) = pose(&world, b.chassis) else {
            break;
        };
        let t = (r * Vec3::Y).angle_between(Vec3::Y).to_degrees();
        let off = match b.vehicle {
            Ride::Car(id) => world.vehicle(id).map_or(false, |c| {
                [0u32, 2]
                    .iter()
                    .all(|&i| c.wheel(i).is_some_and(|w| w.contact.is_none()))
            }),
            _ => false,
        };
        if lift.is_nan() && off {
            lift = angle;
        }
        if t > 30.0 {
            over = angle;
            break;
        }
    }
    (lift, over)
}

#[test]
#[ignore = "a measure: cargo test -p play --release softcar_handling -- --ignored --nocapture"]
fn softcar_handling() {
    let exps = picked();
    let threads = 3usize;
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some(&e) = exps.get(k) else { break };
                    let h = handling(e);
                    println!(
                        "SOFTCAR HANDLING {} | 0-60 mph {:.2} s | top {:.1} mph | held turn at 37 mph: {} | lane change at 62 mph: {} | lane change at 50 mph: {:.2} g at most, roll {:.1} deg{} | the town's step driving {:.2} ms | frame beams bent driving {}",
                        e.name(),
                        h.to60,
                        h.top,
                        h.held.trim(),
                        h.lane.trim(),
                        h.roll.0,
                        h.roll.1,
                        if h.roll.3 { ", OVER" } else { "" },
                        h.drive_ms,
                        h.cage_bent
                    );
                }
            });
        }
    });
}

// ---- cost ----

/// The server's cost per car: `n` of them in a world of their own (gmat's, the floor alone), each
/// stepped as the game steps a car (its ride, sheets, motors, the world, its welds; a beam car its
/// own solver): standing 5 s, driving 5 s at full throttle, and crashing into a post each at 30 mph
/// for 3 s. Mean ms a tick for all `n`, less the empty world's, over `n`; least of three tries.
pub(super) fn server_cost(exp: Exp, n: usize) -> (f32, f32, f32) {
    let mut best = (f32::MAX, f32::MAX, f32::MAX);
    for _ in 0..3 {
        let r = cost_once(exp, n);
        let e = cost_once_empty(n);
        best.0 = best.0.min(((r.0 - e.0) / n as f64) as f32);
        best.1 = best.1.min(((r.1 - e.1) / n as f64) as f32);
        best.2 = best.2.min(((r.2 - e.2) / n as f64) as f32);
    }
    best
}

fn floor_world(n: usize) -> PhysicsWorld {
    let mut world = gmat::vehicle::new_world(1).expect("a world");
    world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(200.0, 1.0, 400.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(0.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    for i in 0..n {
        let x = i as f32 * 8.0;
        world
            .create_body(
                &Shape::new_cylinder(1.5, 0.12).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(x, 1.5, 300.0))
                    .friction(0.8),
            )
            .unwrap();
    }
    world
}

fn cost_once_empty(n: usize) -> (f64, f64, f64) {
    let mut world = floor_world(n);
    let mut t = |ticks: usize, world: &mut PhysicsWorld| {
        let c = std::time::Instant::now();
        for _ in 0..ticks {
            let _ = world.step(DT);
        }
        c.elapsed().as_secs_f64() * 1000.0 / ticks as f64
    };
    (t(300, &mut world), t(300, &mut world), t(180, &mut world))
}

fn cost_once(exp: Exp, n: usize) -> (f64, f64, f64) {
    let mut world = floor_world(n);
    let mut rec = Recorder::new(DT, 0.002);
    enum Car {
        J(Built, Option<Cage>),
        B(gmat::beam::BeamBody),
    }
    let mut cars: Vec<Car> = (0..n)
        .map(|i| {
            let at = Vec3::new(i as f32 * 8.0, 0.0, -300.0);
            match exp.beam() {
                Some(m) => Car::B(crate::beamcar::build_beam(m, at, 0.0)),
                None => {
                    let b = vehicle::spawn(
                        &mut world,
                        &mut rec,
                        &exp.file(),
                        i as u32 + 1,
                        at,
                        0.0,
                        false,
                    )
                    .unwrap();
                    let cage = exp.cage_strength().map(|strength| {
                        let mass = |f: &VehicleFile| {
                            f.chassis.mass + f.panels.iter().map(|p| p.mass).sum::<f32>()
                        };
                        Cage::build(
                            &world,
                            b.chassis,
                            mass(&Exp::Bumpers.file()) - mass(&exp.file()),
                            strength,
                        )
                    });
                    let cage = cage.or_else(|| {
                        (exp == Exp::Mesh)
                            .then(|| mesh::build(&world, b.chassis, &Exp::Today.file(), 1.0))
                    });
                    Car::J(b, cage)
                }
            }
        })
        .collect();
    let mut tick = |world: &mut PhysicsWorld, cars: &mut Vec<Car>, gas: f32| {
        let mut beams: Vec<&mut gmat::beam::BeamBody> = Vec::new();
        for c in cars.iter_mut() {
            match c {
                Car::J(b, _) => {
                    b.set_input(
                        world,
                        DriverInput {
                            forward: gas,
                            ..Default::default()
                        },
                    );
                    b.ride(world);
                    b.tend_sheets(world, DT);
                    b.tend_motors(world);
                }
                Car::B(b) => {
                    b.set_controls(gmat::beam::Controls {
                        throttle: gas,
                        ..Default::default()
                    });
                    beams.push(b);
                }
            }
        }
        if !beams.is_empty() {
            gmat::beam::step_all(&mut beams, world, DT);
        }
        let befores: Vec<Option<(Vec3, Quat)>> = cars
            .iter()
            .map(|c| match c {
                Car::J(_, Some(cg)) => cg.before(world),
                _ => None,
            })
            .collect();
        let _ = world.step(DT);
        for (c, before) in cars.iter_mut().zip(befores) {
            if let Car::J(b, Some(cg)) = c {
                let ignore = std::iter::once(b.chassis)
                    .chain(b.panels.iter().map(|p| p.body))
                    .collect();
                cg.tick(world, before, ignore);
            }
        }
        for c in cars.iter_mut() {
            if let Car::J(b, _) = c {
                b.break_welds(world);
            }
        }
    };
    // settle, then standing
    for _ in 0..120 {
        tick(&mut world, &mut cars, 0.0);
    }
    // (put to sleep as the game's rule puts a parked car to sleep, `SOFTCAR_COST_SLEEP`: what a
    // parked car costs asleep, D-202's addition, the mesh sedan)
    if std::env::var_os("SOFTCAR_COST_SLEEP").is_some() {
        for c in cars.iter() {
            if let Car::J(b, _) = c {
                for id in std::iter::once(b.chassis).chain(b.panels.iter().map(|p| p.body)) {
                    if let Ok(mut body) = world.body_mut(id) {
                        let _ = body.deactivate();
                    }
                }
            }
        }
    }
    let timed = |ticks: usize,
                 world: &mut PhysicsWorld,
                 cars: &mut Vec<Car>,
                 gas: f32,
                 tick: &mut dyn FnMut(&mut PhysicsWorld, &mut Vec<Car>, f32)| {
        let c = std::time::Instant::now();
        for _ in 0..ticks {
            tick(world, cars, gas);
        }
        c.elapsed().as_secs_f64() * 1000.0 / ticks as f64
    };
    let stand = timed(300, &mut world, &mut cars, 0.0, &mut tick);
    let drive = timed(300, &mut world, &mut cars, 1.0, &mut tick);
    // each set going at 30 mph from 2.5 m short of its post
    for (i, c) in cars.iter_mut().enumerate() {
        let to = Vec3::new(i as f32 * 8.0, 0.0, 300.0 - 0.12 - 2.4 - 2.5);
        let v = Vec3::Z * 30.0 * MPH / 3.6;
        match c {
            Car::J(b, cage) => {
                let (cp, _) = pose(&world, b.chassis).unwrap();
                let d = to.with_y(cp.y) - cp;
                let ids: Vec<BodyId> = std::iter::once(b.chassis)
                    .chain(b.panels.iter().map(|p| p.body))
                    .collect();
                for id in ids {
                    if let Ok(mut body) = world.body_mut(id) {
                        let p = Vec3::from(body.position());
                        let r = body.rotation();
                        let _ = body.set_position_and_rotation(
                            v3(p + d),
                            r,
                            oxijolt::Activation::Activate,
                        );
                        let _ = body.set_linear_velocity(v.into());
                    }
                }
                b.set_input(&mut world, DriverInput::default());
                if let Some(c) = cage.as_mut() {
                    for nd in c.body.nodes.iter_mut() {
                        nd.x += d;
                        nd.v = v;
                    }
                }
            }
            Car::B(b) => {
                let (cp, _) = b.frame();
                let d = to.with_y(cp.y) - cp;
                for nd in b.nodes.iter_mut() {
                    nd.x += d;
                    nd.v = v;
                }
            }
        }
    }
    let crash = timed(180, &mut world, &mut cars, 0.0, &mut tick);
    (stand, drive, crash)
}

/// What the page is sent and redraws while `n` of a car crash into posts at 30 mph at once, over
/// 3 s from the moment they are let go (as the snapshot has it: a body's pose goes again when it
/// has moved `SENT_MOVE` or turned `SENT_TURN`, 30 bytes each; a sheet's, a beam car's or a cage's
/// mesh goes whole, 4 bytes and 6 a point, when a point has moved 3 mm, and the page writes all its
/// points again): the bytes a snapshot for the `n`, the bodies posed again a snapshot, and the
/// mesh points the page writes again a snapshot. A cage is not in the game: it is counted as the
/// shell's panels it carries (`Skin`), a pose each, as the page draws panels today (round 1 counted
/// it as a beam car's mesh: 1139 bytes, 26 bodies and 59 points a snapshot for four).
pub(super) fn page_cost(exp: Exp, n: usize) -> (f32, f32, f32) {
    let mut g = game();
    let mut cars = Vec::new();
    for i in 0..n {
        let at = AT + Vec3::new(i as f32 * 8.0 - 12.0, 0.0, -100.0);
        let o = if i == 0 {
            make(&mut g, exp, at, 0.0)
        } else if exp.beam().is_some() {
            // (one beam car of each model in the game)
            break;
        } else {
            let group = g.vehs.len() as u32 + 1;
            let slot = g
                .spawn_vehicle("sedan", exp.file(), group, at, 0.0, false, None)
                .unwrap();
            if exp == Exp::CageCar {
                g.add_cage_car(slot, cage_strength());
            }
            Ours::Jolt(slot)
        };
        cars.push(o);
    }
    for _ in 0..120 {
        g.step();
    }
    let mut cages: Vec<Option<Cage>> = cars.iter().map(|&o| cage_for(&g, exp, o)).collect();
    for (k, &o) in cars.iter().enumerate() {
        let (c, r, _) = frame_of(&g, o);
        let (_, hi) = reach(&g, o);
        let p = c + r * Vec3::Z * (hi.z + 2.5 + 0.12);
        post(&mut g, p.with_y(AT.y));
        let v = r * Vec3::Z * 30.0 * MPH / 3.6;
        launch(&mut g, o, v, Vec3::ZERO);
        if let Some(cg) = cages[k].as_mut() {
            for nd in cg.body.nodes.iter_mut() {
                nd.v = v;
            }
        }
    }
    // each body's pose (a Jolt car's chassis and panels, torn ones too) and each mesh's points
    let bodies = |g: &Game, o: Ours, cage: &Option<Cage>| -> Vec<(Vec3, Quat)> {
        let mut out: Vec<(Vec3, Quat)> = match o {
            Ours::Jolt(s) => std::iter::once(g.vehs[s].built.chassis)
                .chain(g.vehs[s].built.panels.iter().map(|p| p.body))
                .filter_map(|b| pose(&g.world, b))
                .collect(),
            Ours::Beam(_) => Vec::new(),
        };
        // (a cage drawn as the shell's panels it carries: a pose each, as a panel's)
        if let Some(c) = cage {
            let pts: Vec<Vec3> = c.body.nodes.iter().map(|n| n.x).collect();
            out.extend(c.skins.iter().map(|sk| sk.pose(&pts)));
        }
        out
    };
    let meshes = |g: &Game, o: Ours, cage: &Option<Cage>| -> Vec<Vec<Vec3>> {
        let mut out = Vec::new();
        if let Ours::Jolt(s) = o {
            for sh in &g.vehs[s].built.sheets {
                if let Some(sheet) = sh.sheet.as_ref() {
                    out.push(sheet.points(&g.world));
                }
            }
        }
        if let Ours::Beam(c) = o {
            out.push(g.beams[c].body.nodes.iter().map(|nd| nd.x).collect());
        }
        let _ = cage;
        out
    };
    let turn = (SENT_TURN / 2.0).cos();
    let mut sent: Vec<Vec<(Vec3, Quat)>> = cars
        .iter()
        .zip(&cages)
        .map(|(&o, c)| bodies(&g, o, c))
        .collect();
    let mut sent_mesh: Vec<Vec<Vec<Vec3>>> = cars
        .iter()
        .zip(&cages)
        .map(|(&o, c)| meshes(&g, o, c))
        .collect();
    let ticks = (3.0 / DT) as usize;
    let (mut bytes, mut posed, mut verts) = (0u64, 0u64, 0u64);
    for i in 0..ticks {
        let befores: Vec<Option<(Vec3, Quat)>> = cages
            .iter()
            .map(|c| c.as_ref().and_then(|c| c.before(&g.world)))
            .collect();
        g.step();
        for (k, &o) in cars.iter().enumerate() {
            if let (Some(c), Ours::Jolt(s)) = (cages[k].as_mut(), o) {
                let mut ignore = bodies_of(&g, s);
                ignore.extend(g.vehs[s].built.panels.iter().map(|p| p.body));
                c.tick(&mut g.world, befores[k], ignore);
            }
        }
        if i % SNAPSHOT_EVERY as usize != 1 {
            continue;
        }
        for (k, &o) in cars.iter().enumerate() {
            let now = bodies(&g, o, &cages[k]);
            for (j, (p, r)) in now.iter().enumerate() {
                let Some((q, t)) = sent[k].get(j).copied() else {
                    continue;
                };
                if q.distance(*p) > SENT_MOVE || t.dot(*r).abs() < turn {
                    posed += 1;
                    bytes += 30;
                    sent[k][j] = (*p, *r);
                }
            }
            let ms = meshes(&g, o, &cages[k]);
            for (j, m) in ms.iter().enumerate() {
                let moved = sent_mesh[k]
                    .get(j)
                    .is_none_or(|q| q.iter().zip(m).any(|(a, b)| a.distance(*b) > 0.003));
                if moved {
                    verts += m.len() as u64;
                    bytes += 4 + 6 * m.len() as u64;
                    if j < sent_mesh[k].len() {
                        sent_mesh[k][j] = m.clone();
                    }
                }
            }
        }
    }
    let snaps = (ticks / SNAPSHOT_EVERY as usize) as f32;
    (
        bytes as f32 / snaps,
        posed as f32 / snaps,
        verts as f32 / snaps,
    )
}

#[test]
#[ignore = "a measure: cargo test -p play --release softcar_cost -- --ignored --nocapture --test-threads=1"]
fn softcar_cost() {
    let n: usize = std::env::var("SOFTCAR_N")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4);
    for e in picked() {
        let (stand, drive, crash) = server_cost(e, n);
        let (bytes, posed, verts) = page_cost(e, n);
        let shown = if e.beam().is_some() { 1 } else { n };
        println!(
            "SOFTCAR COST {} | server ms a car ({n} in a world of their own): standing {:.3}, driving {:.3}, crashing {:.3} | page, {shown} crashing at 30 mph at once, over 3 s: {:.0} bytes a snapshot, {:.1} bodies posed again and {:.0} mesh points written again a snapshot",
            e.name(),
            stand,
            drive,
            crash,
            bytes,
            posed,
            verts
        );
    }
}

/// The server's ms a car with the everyday cars as a town has them (D-202 stage A): 20 parked and 20
/// driving, the kinds taken in turn, in a world of their own; master's files (`-before`) against
/// these, the empty world's step taken off, the best of three.
fn mixed_cost(before: bool) -> f64 {
    const KINDS: [&str; 10] = [
        "sedan", "saloon", "wagon", "police", "cab", "hatch", "mini", "muscle", "van", "pickup",
    ];
    let n = 40;
    let once = || {
        let mut world = floor_world(n);
        let mut rec = Recorder::new(DT, 0.002);
        let mut cars: Vec<Built> = (0..n)
            .map(|i| {
                let k = KINDS[i % KINDS.len()];
                let c = CARS.iter().position(|c| *c == k).unwrap() as u8;
                // (the parked on the left, the driving on the right, 8 m apart)
                let at = Vec3::new(i as f32 * 8.0, 0.0, -300.0);
                vehicle::spawn(
                    &mut world,
                    &mut rec,
                    &Exp::Car(c, before).file(),
                    i as u32 + 1,
                    at,
                    0.0,
                    false,
                )
                .unwrap()
            })
            .collect();
        let mut tick = |world: &mut PhysicsWorld, cars: &mut Vec<Built>, go: bool| {
            for (i, b) in cars.iter_mut().enumerate() {
                b.set_input(
                    world,
                    DriverInput {
                        forward: if go && i % 2 == 1 { 0.6 } else { 0.0 },
                        ..Default::default()
                    },
                );
                b.ride(world);
                b.tend_sheets(world, DT);
                b.tend_motors(world);
            }
            let _ = world.step(DT);
            for b in cars.iter_mut() {
                b.break_welds(world);
            }
        };
        for _ in 0..120 {
            tick(&mut world, &mut cars, false);
        }
        // (under way first, then timed)
        for _ in 0..120 {
            tick(&mut world, &mut cars, true);
        }
        let c = std::time::Instant::now();
        for _ in 0..600 {
            tick(&mut world, &mut cars, true);
        }
        let ms = c.elapsed().as_secs_f64() * 1000.0 / 600.0;
        let mut empty = floor_world(n);
        let c = std::time::Instant::now();
        for _ in 0..600 {
            let _ = empty.step(DT);
        }
        (ms - c.elapsed().as_secs_f64() * 1000.0 / 600.0) / n as f64
    };
    (0..3).map(|_| once()).fold(f64::MAX, f64::min)
}

#[test]
#[ignore = "a measure: cargo test -p play --release softcar_mixed_cost -- --ignored --nocapture --test-threads=1"]
fn softcar_mixed_cost() {
    for round in 0..2 {
        let m = mixed_cost(true);
        let o = mixed_cost(false);
        println!(
            "SOFTCAR MIXED COST round {round} | server ms a car, 20 parked and 20 driving: master {m:.4}, these {o:.4}, {:+.4}",
            o - m
        );
    }
}

/// D-202's addition, the owner's: "i would imagine the front becoming concave, wrapping around the
/// post". Each car picked (`SOFTCAR_CARS`, the sedan if none) centre on into the post at 15, 25 and
/// 35 mph, with today's file and with the variant in `SOFTCAR_BEFORE_DIR`: how far in the front
/// went at the post and at its corners, and the server's ms a step.
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_wrap -- --ignored --nocapture"]
fn softcar_wrap() {
    let scenes = [Scene::Post(15.0), Scene::Post(25.0), Scene::Post(35.0)];
    let cars: Vec<u8> = if std::env::var_os("SOFTCAR_CARS").is_some() {
        cars_picked()
    } else {
        vec![CARS.iter().position(|c| *c == "sedan").unwrap() as u8]
    };
    let jobs: Vec<(Exp, Scene)> = cars
        .into_iter()
        .flat_map(|i| [Exp::Car(i, false), Exp::Car(i, true)])
        .flat_map(|e| scenes.iter().map(move |&s| (e, s)).collect::<Vec<_>>())
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..3 {
            sc.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some(&(e, s)) = jobs.get(k) else { break };
                    let o = crash(e, s);
                    let at = |x: f32| {
                        o.front
                            .iter()
                            .find(|f| (f.0 - x).abs() < 1e-3)
                            .map_or(f32::NAN, |f| f.1)
                    };
                    let corners = (at(-0.75) + at(0.75)) / 2.0;
                    println!(
                        "WRAP {} | {} | in at the post {} | at the corners {} | the post deeper by {} | across {} | off [{}] | {:.3} ms a step",
                        e.name(),
                        s.word(),
                        fmt_mm(at(0.0)),
                        fmt_mm(corners),
                        fmt_mm(at(0.0) - corners),
                        o.front
                            .iter()
                            .map(|f| format!("{:+.2}: {}", f.0, fmt_mm(f.1)))
                            .collect::<Vec<_>>()
                            .join(", "),
                        o.off.join(" "),
                        o.step_ms
                    );
                }
            });
        }
    });
}

/// D-202's addition, the owner's mesh sedan: today's sedan and the mesh into the post centre on at
/// 5, 15, 25 and 35 mph and nose first into a parked sedan's tail at 15 mph: how far in its front
/// went at the post and its corners, what tore, the server's ms a step; and the mesh's counts.
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_mesh -- --ignored --nocapture"]
fn softcar_mesh() {
    let scenes = [
        Scene::Post(5.0),
        Scene::Post(15.0),
        Scene::Post(25.0),
        Scene::Post(35.0),
        Scene::Rear(15.0),
    ];
    let only = std::env::var("SOFTCAR_SCENES").ok();
    let scenes: Vec<Scene> = scenes
        .into_iter()
        .filter(|s| {
            only.as_ref()
                .is_none_or(|o| o.split(',').any(|n| n.trim() == s.file_word()))
        })
        .collect();
    let exps: Vec<Exp> = if std::env::var_os("SOFTCAR_MESH_ONLY").is_some() {
        vec![Exp::Mesh]
    } else {
        vec![Exp::Today, Exp::Mesh]
    };
    let jobs: Vec<(Exp, Scene)> = exps
        .iter()
        .flat_map(|&e| scenes.iter().map(move |&s| (e, s)).collect::<Vec<_>>())
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..3 {
            sc.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some(&(e, s)) = jobs.get(k) else { break };
                    let o = crash(e, s);
                    let at = |x: f32| {
                        o.front
                            .iter()
                            .find(|f| (f.0 - x).abs() < 1e-3)
                            .map_or(f32::NAN, |f| f.1)
                    };
                    let corners = (at(-0.75) + at(0.75)) / 2.0;
                    println!(
                        "MESH {} | {} | in at the post {} | at the corners {} | across {} | car {:.0} g | off [{}] | {:.3} ms a step",
                        e.name(),
                        s.word(),
                        fmt_mm(at(0.0)),
                        fmt_mm(corners),
                        o.front
                            .iter()
                            .map(|f| format!("{:+.2}: {}", f.0, fmt_mm(f.1)))
                            .collect::<Vec<_>>()
                            .join(", "),
                        o.car_g,
                        o.off.join(" "),
                        o.step_ms
                    );
                }
            });
        }
    });
}

/// The mesh's counts: points, beams, triangles and points held to the chassis.
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_mesh_counts -- --ignored --nocapture"]
fn softcar_mesh_counts() {
    let mut r = crate::tests::fishtail::Rig::new("sedan");
    let c = mesh::build(
        &r.g.world,
        r.g.vehs[r.slot].built.chassis,
        &Exp::Today.file(),
        1.0,
    );
    let (n, b, f, h) = mesh::counts(&c);
    let _ = &mut r;
    println!("MESH COUNTS points {n}, beams {b}, triangles {f}, held {h}");
}

/// The lab's files load and every panel's mount is made (none refused).
#[test]
fn softcar_files_load() {
    for e in EXPS.iter().filter(|e| e.beam().is_none()) {
        let f = e.file();
        let mut world = gmat::vehicle::new_world(1).expect("a world");
        let mut rec = Recorder::new(DT, 0.002);
        let b = vehicle::spawn(&mut world, &mut rec, &f, 1, Vec3::ZERO, 0.0, false)
            .unwrap_or_else(|err| panic!("{}: {err}", e.name()));
        assert_eq!(b.panels.len(), f.panels.len(), "{}", e.name());
        let joints: usize = f.panels.iter().map(|p| p.joints.len()).sum();
        let made: usize = b.panels.iter().map(|p| p.joints.len()).sum();
        assert_eq!(joints, made, "{}: every joint made", e.name());
    }
}

// ---- the beam frame (Exp::Cage) ----

/// A beam frame inside a sedan whose cabin shell is taken off (`sedan-cage.toml`): pillars, roof
/// rails and bows, the beltline, a door and a side panel each side, stepped by the beam cars' own
/// solver (`gmat::beam`, 40 substeps a tick), its feet held to the chassis (`beam::Anchor`), what
/// its beams push on its feet handed to the chassis each tick, and its points meeting the world
/// as a beam car's do (spheres and its faces' edges), never its own car.
pub(super) struct Cage {
    pub body: gmat::beam::BeamBody,
    pub chassis: BodyId,
    /// Its free points as built in the chassis's frame, by index.
    pub built: Vec<Vec3>,
    /// The shell's panels it would carry, each drawn as a rigid box on the points round it
    /// (`Skin`): how the page could draw a cage as the panels it draws today.
    pub skins: Vec<Skin>,
    /// How its chassis carries it, a mesh (`meshcar::Carry`).
    pub carry: Option<crate::meshcar::Carry>,
}

/// A shell panel carried by a cage's points: the points, the panel's box, colour, and where it
/// sat and how it was turned in the frame those points made as built.
pub(super) struct Skin {
    pub nodes: Vec<u32>,
    pub half: Vec3,
    pub colour: String,
    offset: Vec3,
    rot0: Quat,
}

/// The frame three points make: the first to the second its x, the third's side its plane.
fn frame3(a: Vec3, b: Vec3, c: Vec3) -> Quat {
    let x = (b - a).normalize_or(Vec3::X);
    let z = x.cross(c - a).normalize_or(Vec3::Z);
    let y = z.cross(x);
    Quat::from_mat3(&glam::Mat3::from_cols(x, y, z)).normalize()
}

impl Skin {
    /// Its pose now (world), from its points now.
    pub fn pose(&self, pts: &[Vec3]) -> (Vec3, Quat) {
        let p: Vec<Vec3> = self.nodes.iter().map(|&i| pts[i as usize]).collect();
        let mid = p.iter().copied().sum::<Vec3>() / p.len() as f32;
        let f = frame3(p[0], p[1], p[2]);
        (mid + f * self.offset, f * self.rot0)
    }
}

/// What its beams are made of: spring (N/m), damping, the force past which each bends and stays
/// bent, the force past which it breaks.
pub(super) mod cage_stuff {
    use gmat::beam::Stuff;
    const fn s(k: f32, c: f32, deform: f32, breaks: f32) -> Stuff {
        Stuff {
            k,
            c,
            deform,
            breaks,
        }
    }
    pub const PILLAR: Stuff = s(4.0e6, 400.0, 30.0e3, 250.0e3);
    pub const RAIL: Stuff = s(4.0e6, 400.0, 30.0e3, 250.0e3);
    pub const BOW: Stuff = s(3.0e6, 400.0, 20.0e3, 200.0e3);
    /// (across the window openings and the roof: what stands in for the pillars' and the roof
    /// panel's own stiffness in bending, which a beam has none of)
    pub const WINDOW: Stuff = s(1.5e6, 300.0, 10.0e3, 100.0e3);
    pub const GLASS: Stuff = s(1.5e6, 300.0, 8.0e3, 30.0e3);
    pub const DOOR: Stuff = s(2.0e6, 300.0, 15.0e3, 120.0e3);
    pub const RING: Stuff = s(1.5e6, 300.0, 12.0e3, 120.0e3);
}

impl Cage {
    /// Built on `chassis` where it stands, its free points' mass `mass` in all.
    pub fn build(world: &PhysicsWorld, chassis: BodyId, mass: f32, strength: f32) -> Cage {
        use cage_stuff as st;
        use gmat::beam::{Anchor, Builder};
        let (cp, cr) = pose(world, chassis).expect("a chassis");
        let mut b = Builder::new();
        let free_n = 12.0;
        let m = mass / free_n;
        let mut anchors: Vec<(u32, Vec3)> = Vec::new();
        let mut put = |b: &mut Builder, name: &str, local: [f32; 3], held: bool| {
            let w = cp + cr * Vec3::from(local);
            let i = b.node(
                name,
                w.into(),
                if held { 5.0 } else { m },
                if held { 0.0 } else { 0.05 },
            );
            if held {
                anchors.push((i, Vec3::from(local)));
            }
            i
        };
        for (s, k) in [(1.0f32, "l"), (-1.0, "r")] {
            put(&mut b, &format!("af{k}"), [0.76 * s, 0.32, 0.85], true);
            put(&mut b, &format!("cf{k}"), [0.76 * s, 0.32, -1.20], true);
            put(&mut b, &format!("sa{k}"), [0.80 * s, -0.12, 1.15], true);
            put(&mut b, &format!("sb{k}"), [0.80 * s, -0.12, 0.06], true);
            put(&mut b, &format!("sc{k}"), [0.80 * s, -0.12, -1.15], true);
            put(&mut b, &format!("at{k}"), [0.76 * s, 0.80, 0.65], false);
            put(&mut b, &format!("bt{k}"), [0.79 * s, 0.83, 0.06], false);
            put(&mut b, &format!("ct{k}"), [0.76 * s, 0.80, -1.00], false);
            put(&mut b, &format!("bb{k}"), [0.81 * s, 0.30, 0.06], false);
            put(&mut b, &format!("dm{k}"), [0.84 * s, 0.07, 0.62], false);
            put(&mut b, &format!("qm{k}"), [0.84 * s, 0.07, -0.57], false);
        }
        let n = |b: &Builder, s: &str| b.n(s);
        for k in ["l", "r"] {
            let x = |s: &str| format!("{s}{k}");
            let pairs: [(&str, &str, gmat::beam::Stuff); 22] = [
                ("af", "at", st::PILLAR),
                ("sb", "bb", st::PILLAR),
                ("bb", "bt", st::PILLAR),
                ("cf", "ct", st::PILLAR),
                ("at", "bt", st::RAIL),
                ("bt", "ct", st::RAIL),
                ("af", "bb", st::RAIL),
                ("bb", "cf", st::RAIL),
                ("af", "bt", st::WINDOW),
                ("at", "bb", st::WINDOW),
                ("bb", "ct", st::WINDOW),
                ("bt", "cf", st::WINDOW),
                ("dm", "af", st::DOOR),
                ("dm", "bb", st::DOOR),
                ("dm", "sa", st::DOOR),
                ("dm", "sb", st::DOOR),
                ("qm", "bb", st::DOOR),
                ("qm", "cf", st::DOOR),
                ("qm", "sb", st::DOOR),
                ("qm", "sc", st::DOOR),
                ("bb", "sa", st::DOOR),
                ("bb", "sc", st::DOOR),
            ];
            for (a, c, s) in pairs {
                let (ia, ic) = (n(&b, &x(a)), n(&b, &x(c)));
                b.beam(ia, ic, s);
            }
        }
        let across: [(&str, &str, gmat::beam::Stuff); 12] = [
            ("atl", "atr", st::BOW),
            ("btl", "btr", st::BOW),
            ("ctl", "ctr", st::BOW),
            ("atl", "btr", st::WINDOW),
            ("atr", "btl", st::WINDOW),
            ("btl", "ctr", st::WINDOW),
            ("btr", "ctl", st::WINDOW),
            ("afl", "atr", st::GLASS),
            ("afr", "atl", st::GLASS),
            ("cfl", "ctr", st::GLASS),
            ("cfr", "ctl", st::GLASS),
            ("btl", "sbr", st::RING),
        ];
        for (a, c, s) in across {
            let (ia, ic) = (n(&b, a), n(&b, c));
            b.beam(ia, ic, s);
        }
        let (ia, ic) = (n(&b, "btr"), n(&b, "sbl"));
        b.beam(ia, ic, st::RING);
        let q = |b: &Builder, s: [&str; 4]| s.map(|x| b.n(x));
        let roof1 = q(&b, ["atl", "atr", "btr", "btl"]);
        b.quad(roof1, "maroon");
        let roof2 = q(&b, ["btl", "btr", "ctr", "ctl"]);
        b.quad(roof2, "maroon");
        for k in ["l", "r"] {
            let x = |s: &str| format!("{s}{k}");
            for (c, corners) in [
                ("dm", ["sa", "sb", "bb", "af"]),
                ("qm", ["sb", "sc", "cf", "bb"]),
            ] {
                for i in 0..4 {
                    let tri = [
                        b.n(&x(corners[i])),
                        b.n(&x(corners[(i + 1) % 4])),
                        b.n(&x(c)),
                        b.n(&x(c)),
                    ];
                    b.quad(tri, "maroon");
                }
            }
            for (a, c) in [("af", "at"), ("bb", "bt"), ("cf", "ct")] {
                let (ia, ic) = (b.n(&x(a)), b.n(&x(c)));
                b.rod(ia, ic, 0.035, "black");
            }
        }
        let drive = gmat::beam::jeep4(Vec3::ZERO, 0.0).drive.clone();
        let mut body = b.build(["afl", "afr", "cfl", "cfr"], drive, Vec3::ZERO, 0.0);
        for bm in body.beams.iter_mut() {
            bm.deform *= strength;
            bm.breaks *= strength;
        }
        body.still_air = true;
        // (as Jolt damps the panels it stands in for)
        body.damping = 0.05;
        body.anchors = anchors
            .into_iter()
            .map(|(node, local)| Anchor { node, local })
            .collect();
        let inv = cr.inverse();
        let built: Vec<Vec3> = body.nodes.iter().map(|nd| inv * (nd.x - cp)).collect();
        // the shell's panels on the points round each (left; the right mirrored)
        let file = Exp::Bumpers.file();
        let mut skins = Vec::new();
        let sides: [(&str, &[&str]); 4] = [
            ("door", &["sa", "sb", "bb", "af"]),
            ("side", &["sb", "sc", "cf", "bb"]),
            ("windscreen_f", &["af", "bb", "at", "bt"]),
            ("windscreen_r", &["bb", "cf", "bt", "ct"]),
        ];
        let mut want: Vec<(String, Vec<String>)> = Vec::new();
        for (k, sfx) in [("l", "l"), ("r", "r")] {
            for (id, ns) in sides {
                let pid = if id.starts_with("windscreen") {
                    format!("{id}{sfx}")
                } else {
                    format!("{id}_{sfx}")
                };
                want.push((pid, ns.iter().map(|n| format!("{n}{k}")).collect()));
            }
        }
        want.push((
            "roof".into(),
            ["atl", "atr", "ctl", "ctr", "btl", "btr"]
                .map(String::from)
                .to_vec(),
        ));
        want.push((
            "windscreen".into(),
            ["afl", "afr", "atl", "atr"].map(String::from).to_vec(),
        ));
        want.push((
            "rear_windscreen".into(),
            ["cfl", "cfr", "ctl", "ctr"].map(String::from).to_vec(),
        ));
        for (pid, ns) in want {
            let Some(p) = file.panels.iter().find(|p| p.id == pid) else {
                continue;
            };
            let nodes: Vec<u32> = ns.iter().map(|n| body.names[n.as_str()]).collect();
            let pts: Vec<Vec3> = nodes.iter().map(|&i| built[i as usize]).collect();
            let mid = pts.iter().copied().sum::<Vec3>() / pts.len() as f32;
            let f = frame3(pts[0], pts[1], pts[2]);
            let [tx, ty, tz] = p.tilt.map(f32::to_radians);
            let own = Quat::from_euler(glam::EulerRot::XYZ, tx, ty, tz);
            skins.push(Skin {
                nodes,
                half: Vec3::from(p.size) / 2.0,
                colour: p.colour.clone(),
                offset: f.inverse() * (Vec3::from(p.at) - mid),
                // (in the chassis's frame as built; drawn turned by the chassis now times the
                // points' frame's turn since)
                rot0: f.inverse() * own,
            });
        }
        Cage {
            body,
            chassis,
            built,
            skins,
            carry: None,
        }
    }

    /// The chassis's place and rotation before the world's step, for `tick` after it.
    pub fn before(&self, world: &PhysicsWorld) -> Option<(Vec3, Quat)> {
        pose(world, self.chassis)
    }

    /// One tick after the world's step: its feet carried along the chassis's own path through the
    /// step (from where it was, `before`, to where it is), its own substeps, what it pushed on the
    /// world handed out (its solver's), and what its beams pushed on its feet handed to the
    /// chassis for the next step. (Carried at the chassis's speed as the tick began, its feet ran
    /// 3 cm ahead of it a tick in a 30 mph crash, and its beams tore on that.)
    pub fn tick(
        &mut self,
        world: &mut PhysicsWorld,
        before: Option<(Vec3, Quat)>,
        ignore: Vec<BodyId>,
    ) {
        let (Some((p0, r0)), Some((p1, r1))) = (before, pose(world, self.chassis)) else {
            return;
        };
        // (a mesh on a chassis Jolt has put to sleep sleeps with it, D-202's addition: nothing
        // moves it but its chassis and what it meets, which wakes the chassis)
        if self.skins.is_empty() && world.body(self.chassis).is_ok_and(|b| b.is_sleeping()) {
            return;
        }
        let host = gmat::beam::Host {
            p: p0,
            r: r0,
            v: (p1 - p0) / DT,
            w: (r1 * r0.inverse()).to_scaled_axis() / DT,
        };
        self.body.host = Some(host);
        self.body.ignore = ignore;
        self.body.anchor_imp = Vec3::ZERO;
        self.body.anchor_turn = Vec3::ZERO;
        self.body.anchor_turn_p = Vec3::ZERO;
        gmat::beam::step_all(&mut [&mut self.body], world, DT);
        if let Some(k) = self.carry
            && !crate::meshcar::old_hand()
        {
            k.hand(world, self.chassis, &self.body, host);
            return;
        }
        let (imp, turn) = (self.body.anchor_imp, self.body.anchor_turn);
        // (its push at where the chassis was through the tick, and its turn about that place)
        let at = p0 + host.v * (DT / 2.0);
        if let Ok(mut c) = world.body_mut(self.chassis)
            && imp.is_finite()
            && turn.is_finite()
        {
            let _ = c.add_impulse_at_point(imp.into(), v3(at));
            let _ = c.add_angular_impulse(turn.into());
        }
    }

    /// Its points in the chassis's frame now.
    pub fn local(&self, world: &PhysicsWorld) -> Vec<Vec3> {
        let Some((cp, cr)) = pose(world, self.chassis) else {
            return Vec::new();
        };
        let inv = cr.inverse();
        self.body.nodes.iter().map(|n| inv * (n.x - cp)).collect()
    }

    pub fn at(&self, world: &PhysicsWorld, name: &str) -> Vec3 {
        let i = self.body.names[name] as usize;
        self.local(world)[i]
    }
}

/// The cage of a game's car, ticked before each step with its car's bodies left out.
pub(super) fn tick(g: &mut Game, cage: &mut Option<Cage>, slot: Option<usize>) {
    let before = cage.as_ref().and_then(|c| c.before(&g.world));
    if let (Some(c), Some(s)) = (cage.as_mut(), slot)
        && let Some(k) = c.carry.as_mut()
        && !crate::meshcar::old_hand()
    {
        crate::meshcar::install(g, s, k);
        k.begin(&mut g.world, c.chassis);
    }
    g.step();
    if let (Some(c), Some(s)) = (cage.as_mut(), slot) {
        let mut ignore = bodies_of(g, s);
        ignore.extend(g.vehs[s].built.panels.iter().map(|p| p.body));
        c.tick(&mut g.world, before, ignore);
    }
}

/// The beam frame for the cage experiment, built on its chassis where it stands, its mass the
/// shell's that its file left out.
fn cage_for(g: &Game, exp: Exp, ours: Ours) -> Option<Cage> {
    if let (Exp::Mesh, Ours::Jolt(s)) = (exp, ours) {
        let scale = std::env::var("SOFTCAR_MESH_SCALE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0);
        return Some(mesh::build(
            &g.world,
            g.vehs[s].built.chassis,
            &Exp::Today.file(),
            scale,
        ));
    }
    let (Some(strength), Ours::Jolt(s)) = (exp.cage_strength(), ours) else {
        return None;
    };
    let mass = |f: &VehicleFile| f.chassis.mass + f.panels.iter().map(|p| p.mass).sum::<f32>();
    let shell = mass(&Exp::Bumpers.file()) - mass(&exp.file());
    Some(Cage::build(
        &g.world,
        g.vehs[s].built.chassis,
        shell,
        strength,
    ))
}

// ---- D-202 stage A: sprung bumpers on every car ----

fn cars_picked() -> Vec<u8> {
    let want = std::env::var("SOFTCAR_CARS").ok();
    (0..CARS.len() as u8)
        .filter(|&i| {
            want.as_ref()
                .is_none_or(|w| w.split(',').any(|n| n.trim() == CARS[i as usize]))
        })
        .collect()
}

/// What a slow knock left: the bumper's most in and what it kept, the most any other part kept
/// moved against the car (which), what came off; backed off 3 s after.
fn knock_line(exp: Exp, s: Scene, o: &Out) -> String {
    let rest = [&o.nose, &o.cabin, &o.tail]
        .into_iter()
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .cloned()
        .unwrap_or_default();
    format!(
        "BUMPERS {} | {} | met {:.1} mph | bumper in {} at most, {} kept against the car, {} on its mount | came back off at {:.2} m/s | most else {} ({}) | off [{}] | backed {:.1} m turning {:.1} deg",
        exp.name(),
        s.word(),
        o.met / MPH,
        fmt_mm(o.bumper_peak),
        fmt_mm(o.bumper_end),
        fmt_mm(o.bumper_own),
        o.rebound,
        fmt_mm(rest.0),
        rest.1,
        o.off.join(" "),
        o.backed.0,
        o.backed.1
    )
}

/// Each car of `CARS` (`SOFTCAR_CARS` picks), before and after: into the post and into a parked
/// sedan's tail at 3, 5 and 10 mph.
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_bumpers -- --ignored --nocapture"]
fn softcar_bumpers() {
    let scenes = [
        Scene::Post(3.0),
        Scene::Post(5.0),
        Scene::Post(7.0),
        Scene::Post(10.0),
        Scene::Post(12.0),
        Scene::Post(15.0),
        Scene::Rear(3.0),
        Scene::Rear(5.0),
        Scene::Rear(7.0),
        Scene::Rear(10.0),
        Scene::Rear(15.0),
    ];
    let only = std::env::var("SOFTCAR_SCENES").ok();
    let scenes: Vec<Scene> = scenes
        .into_iter()
        .filter(|s| {
            only.as_ref()
                .is_none_or(|o| o.split(',').any(|n| n.trim() == s.file_word()))
        })
        .collect();
    let after_only = std::env::var_os("SOFTCAR_AFTER_ONLY").is_some();
    let jobs: Vec<(Exp, Scene)> = cars_picked()
        .into_iter()
        .flat_map(|i| [Exp::Car(i, true), Exp::Car(i, false)])
        .filter(|e| !(after_only && matches!(e, Exp::Car(_, true))))
        .flat_map(|e| scenes.iter().map(move |&s| (e, s)).collect::<Vec<_>>())
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..3 {
            sc.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some(&(e, s)) = jobs.get(k) else { break };
                    let o = crash(e, s);
                    println!("{}", knock_line(e, s, &o));
                }
            });
        }
    });
}

/// Each car's handling before and after (not the semi's or the limo's: the rig makes them from the
/// game's own files, coupled).
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_bumpers_handling -- --ignored --nocapture"]
fn softcar_bumpers_handling() {
    let exps: Vec<Exp> = cars_picked()
        .into_iter()
        .filter(|&i| !matches!(CARS[i as usize], "semi" | "limo"))
        .flat_map(|i| [Exp::Car(i, true), Exp::Car(i, false)])
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..3 {
            sc.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some(&e) = exps.get(k) else { break };
                    let h = handling(e);
                    println!(
                        "BUMPERS HANDLING {} | 0-60 mph {:.2} s | top {:.1} mph | held turn at 37 mph: {} | lane change at 62 mph: {}",
                        e.name(),
                        h.to60,
                        h.top,
                        h.held.trim(),
                        h.lane.trim()
                    );
                }
            });
        }
    });
}

/// How still a car stands with its sprung bumpers (D-202's addition): set down on a floor of its
/// own, its motors tended, the fastest its chassis moves over its third and fourth seconds (m/s)
/// and whether every body of it is asleep then. (A sheet bonnet is made only once its car has
/// stood still under 0.05 m/s; sleep needs the same.)
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_rest -- --ignored --nocapture"]
fn softcar_rest() {
    for model in CARS.iter().chain(["jeep2"].iter()) {
        let path = repo_root().join(vehicle::model_path(model));
        let mut file = vehicle::load(&path).unwrap();
        tune(&mut file);
        let mut world = gmat::vehicle::new_world(1).expect("a world");
        world
            .create_body(
                &Shape::new_box(oxijolt::Vec3::new(50.0, 1.0, 50.0)).unwrap(),
                &BodySettings::new_static()
                    .position(RVec3::new(0.0, -1.0, 0.0))
                    .friction(0.9),
            )
            .unwrap();
        let mut rec = Recorder::new(DT, 0.002);
        let mut b = vehicle::spawn(&mut world, &mut rec, &file, 1, Vec3::ZERO, 0.0, true).unwrap();
        let mut most = 0.0f32;
        for t in 0..240 {
            b.set_input(
                &mut world,
                DriverInput {
                    hand_brake: 1.0,
                    ..Default::default()
                },
            );
            b.ride(&mut world);
            b.tend_motors(&mut world);
            let _ = world.step(DT);
            b.break_welds(&mut world);
            if t >= 120 {
                let v = world
                    .body(b.chassis)
                    .map_or(0.0, |c| Vec3::from(c.linear_velocity()).length());
                most = most.max(v);
            }
        }
        let asleep = world.body(b.chassis).is_ok_and(|c| !c.is_active());
        println!("REST {model}: fastest {most:.4} m/s over 2 to 4 s, asleep {asleep}");
    }
}

/// D-202 step two: today's sedan with the game's cage, parked 5 s and driven 5 s: whether its
/// cabin holds up when nothing strikes it (the cage's most moved point, panels off), each second.
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_cage_rest -- --ignored --nocapture"]
fn softcar_cage_rest() {
    let mut g = game();
    let exp = if std::env::var("SOFTCAR_REST_TODAY").is_ok() {
        Exp::Today
    } else {
        Exp::CageCar
    };
    let ours = make(&mut g, exp, AT + Vec3::new(0.0, 0.0, -20.0), 0.0);
    let Ours::Jolt(slot) = ours else {
        unreachable!()
    };
    let report = |g: &Game, t: usize| {
        let empty = Vec::new();
        let frames = g.cage_of(slot).map_or(&empty, |c| &c.frames);
        let awake: Vec<String> =
            std::iter::once(("chassis".to_string(), g.vehs[slot].built.chassis))
                .chain(
                    g.vehs[slot]
                        .built
                        .panels
                        .iter()
                        .map(|p| (p.id.clone(), p.body)),
                )
                .chain(frames.iter().map(|f| {
                    (
                        format!("frame {}", g.vehs[slot].built.panels[f.panel].id),
                        f.ghost,
                    )
                }))
                .filter(|(_, b)| g.world.body(*b).is_ok_and(|b| b.is_active()))
                .map(|(n, _)| n)
                .collect();
        println!(
            "CAGEAWAKE t {:.2} s | {} awake: {:?}",
            t as f32 * DT,
            awake.len(),
            awake.iter().take(8).collect::<Vec<_>>()
        );
        let Some(c) = g.cage_of(slot) else { return };
        let (d, n) = c.most_moved(&g.world);
        let off: Vec<&str> = g.vehs[slot]
            .built
            .panels
            .iter()
            .filter(|p| p.weld.is_none())
            .map(|p| p.id.as_str())
            .collect();
        let (cp, _, cv) = frame_of(g, ours);
        println!(
            "CAGEREST t {:.2} s | most moved {:.1} cm ({n}) | torn {} | off {:?} | chassis y {:.3} speed {:.2}",
            t as f32 * DT,
            d * 100.0,
            c.body.broken,
            off,
            cp.y,
            cv.length()
        );
    };
    for t in 0..300 {
        // (a shove on the driver's door inward, `SOFTCAR_SHOVE` N·s, at 2 s)
        if t == 120
            && let Some(j) = std::env::var("SOFTCAR_SHOVE")
                .ok()
                .and_then(|v| v.parse::<f32>().ok())
        {
            let door = g.vehs[slot]
                .built
                .panels
                .iter()
                .find(|p| p.id == "door_l")
                .unwrap()
                .body;
            let (_, cr, _) = frame_of(&g, ours);
            if let Ok(mut b) = g.world.body_mut(door) {
                let _ = b.add_impulse((cr * Vec3::new(-j, 0.0, 0.0)).into());
            }
        }
        // (`SOFTCAR_REST_PROBE`: every body of it put to sleep at 2.5 s, to see what wakes first)
        if t == 150 && std::env::var_os("SOFTCAR_REST_PROBE").is_some() {
            let mut all: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
                .chain(g.vehs[slot].built.panels.iter().map(|p| p.body))
                .collect();
            if let Some(c) = g.cage_of(slot) {
                all.extend(c.frames.iter().map(|f| f.ghost));
            }
            for b in all {
                if let Ok(mut b) = g.world.body_mut(b) {
                    let _ = b.deactivate();
                }
            }
            report(&g, t);
        }
        g.step();
        if t % 30 == 0 || t < 10 || (120..130).contains(&t) || (150..154).contains(&t) {
            report(&g, t);
        }
    }
    g.enter_running(0, slot).expect("at the wheel");
    g.set_gear(slot, 1);
    for t in 300..600 {
        g.players[0].input.f = 1.0;
        g.step();
        if t % 30 == 0 {
            report(&g, t);
        }
    }
}

/// D-202 step two: the server's ms a car for the game's cage, in the game: `SOFTCAR_N` sedans
/// (4) on the far floor with cages and without, standing (asleep and kept awake), driving, and
/// crashing into posts at 30 mph; the game's step per tick, the difference a car, the best of
/// three.
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_cage_cost -- --ignored --nocapture --test-threads=1"]
fn softcar_cage_cost() {
    // (`SOFTCAR_CAGE_MODELS`: the cars measured, comma separated, each caged by its file; the
    // sedan if not set; run it with `PLAY_CAGE=0` so the cars come without one)
    let models = std::env::var("SOFTCAR_CAGE_MODELS").unwrap_or_else(|_| "sedan".into());
    for model in models.split(',').map(str::trim) {
        let model: &'static str = Box::leak(model.to_string().into_boxed_str());
        cage_cost_of(model);
    }
}

fn cage_cost_of(model: &'static str) {
    let n: usize = std::env::var("SOFTCAR_N")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4);
    let file = || vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    let once = |caged: bool| -> [f64; 6] {
        let mut g = game();
        let mut slots = Vec::new();
        for i in 0..n {
            let at = AT + Vec3::new(i as f32 * 8.0 - 12.0, 0.0, -100.0);
            let group = g.vehs.len() as u32 + 1;
            let f = file();
            let strength = f.cage.map_or(cage_strength(), |c| c.strength);
            let s = g
                .spawn_vehicle(model, f, group, at, 0.0, false, None)
                .unwrap();
            if caged && g.cage_of(s).is_none() {
                g.add_cage_car(s, strength);
            }
            slots.push(s);
        }
        let time = |g: &mut Game, ticks: usize, each: &mut dyn FnMut(&mut Game)| {
            let c = std::time::Instant::now();
            for _ in 0..ticks {
                each(g);
                g.step();
            }
            c.elapsed().as_secs_f64() * 1000.0 / ticks as f64
        };
        let asleep = time(&mut g, 300, &mut |_| {});
        let awake = time(&mut g, 300, &mut |g| {
            for &s in &slots {
                if let Ok(mut b) = g.world.body_mut(g.vehs[s].built.chassis) {
                    b.activate();
                }
            }
        });
        for (k, &s) in slots.iter().enumerate() {
            let (c, r, _) = frame_of(&g, Ours::Jolt(s));
            let (_, hi) = reach(&g, Ours::Jolt(s));
            post(
                &mut g,
                (c + r * Vec3::Z * (hi.z + 25.0 + 0.12)).with_y(AT.y),
            );
            let _ = k;
        }
        let spent0 = g.sleep.cages_spent;
        let driving = time(&mut g, 60, &mut |g| {
            for &s in &slots {
                let (_, r, v) = frame_of(g, Ours::Jolt(s));
                let want = r * Vec3::Z * 30.0 * MPH / 3.6;
                if v.length() < 1.0 {
                    launch(g, Ours::Jolt(s), want, Vec3::ZERO);
                }
            }
        });
        let spent1 = g.sleep.cages_spent;
        let crashing = time(&mut g, 120, &mut |_| {});
        let spent2 = g.sleep.cages_spent;
        // (the cages' own hooks a car a tick, driving and crashing: steadier than the step's
        // difference on a loaded machine)
        let own = |a: std::time::Duration, b: std::time::Duration, ticks: f64| {
            (b - a).as_secs_f64() * 1000.0 / ticks / n as f64
        };
        [
            asleep,
            awake,
            driving,
            crashing,
            own(spent0, spent1, 60.0),
            own(spent1, spent2, 120.0),
        ]
    };
    let mut best = [[f64::MAX; 6]; 2];
    for _ in 0..3 {
        for (k, caged) in [false, true].into_iter().enumerate() {
            let r = once(caged);
            for j in 0..6 {
                best[k][j] = best[k][j].min(r[j]);
            }
        }
    }
    let d = |j: usize| (best[1][j] - best[0][j]) / n as f64;
    println!(
        "SOFTCAR CAGECOST {n} of the {model} | step ms without / with: asleep {:.3} / {:.3}, awake {:.3} / {:.3}, driving {:.3} / {:.3}, crashing {:.3} / {:.3} | the cage's ms a car: asleep {:.3}, awake {:.3}, driving {:.3}, crashing {:.3} | its own hooks' ms a car a tick: driving {:.3}, crashing {:.3}",
        best[0][0],
        best[1][0],
        best[0][1],
        best[1][1],
        best[0][2],
        best[1][2],
        best[0][3],
        best[1][3],
        d(0),
        d(1),
        d(2),
        d(3),
        best[1][4],
        best[1][5]
    );
}

/// D-202 step two: the town's tick with every sedan caged against none (the coordinator: parked,
/// sleeping cars must cost nothing): the town standing 10 s after 20 s to settle and sleep, then a
/// sedan struck in the door at 30 mph on the far floor while the town ticks on; ms a tick, the best
/// of five.
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_cage_town -- --ignored --nocapture --test-threads=1"]
fn softcar_cage_town() {
    let once = |caged: bool| -> (usize, f64, f64, f64) {
        let mut g = game();
        let mut n = 0;
        if caged {
            // (every car of the town whose file has a cage: the sedan family)
            for s in 0..g.vehs.len() {
                let Some(c) = g.vehs[s].file.cage else {
                    continue;
                };
                if g.cage_of(s).is_none() && g.add_cage_car(s, c.strength) {
                    n += 1;
                }
            }
        }
        // (20 s for the town's cars to come to rest and sleep)
        for _ in 0..1200 {
            g.step();
        }
        let time = |g: &mut Game, ticks: usize| {
            let c = std::time::Instant::now();
            for _ in 0..ticks {
                g.step();
            }
            c.elapsed().as_secs_f64() * 1000.0 / ticks as f64
        };
        let standing = time(&mut g, 600);
        if caged {
            let awake: Vec<usize> = (0..g.vehs.len())
                .filter(|&s| g.cage_of(s).is_some() && !g.asleep(s))
                .collect();
            let t0 = std::time::Instant::now();
            for _ in 0..100 {
                g.cages_before();
                let a = g.cages_prepare();
                g.cages_finish(a);
            }
            println!(
                "CAGETOWN awake caged {:?} | the cages' own hooks {:.3} ms a tick",
                awake,
                t0.elapsed().as_secs_f64() * 1000.0 / 100.0
            );
        }
        // a parked sedan and one at 30 mph into its driver's door, on the far floor
        let at = AT + Vec3::new(0.0, 0.0, 60.0);
        let group = g.vehs.len() as u32 + 1;
        let struck = g
            .spawn_vehicle("sedan", Exp::Today.file(), group, at, 0.0, false, None)
            .unwrap();
        if caged {
            g.add_cage_car(struck, 1.0);
        }
        let group = g.vehs.len() as u32 + 1;
        let striker = g
            .spawn_vehicle(
                "sedan",
                Exp::Today.file(),
                group,
                at + Vec3::new(3.5, 0.0, 0.6),
                -90.0,
                false,
                None,
            )
            .unwrap();
        for _ in 0..60 {
            g.step();
        }
        let settled = time(&mut g, 60);
        launch(
            &mut g,
            Ours::Jolt(striker),
            Vec3::new(-30.0 * MPH / 3.6, 0.0, 0.0),
            Vec3::ZERO,
        );
        let spent0 = g.sleep.cages_spent;
        let crash = time(&mut g, 120);
        if caged {
            println!(
                "CAGETOWN the crash's 120 ticks: the cages' own hooks {:.3} ms a tick (of {crash:.3})",
                (g.sleep.cages_spent - spent0).as_secs_f64() * 1000.0 / 120.0
            );
        }
        let _ = settled;
        (n, standing, settled, crash)
    };
    let mut best = [(0usize, f64::MAX, f64::MAX, f64::MAX); 2];
    for _ in 0..5 {
        for (k, caged) in [false, true].into_iter().enumerate() {
            let r = once(caged);
            best[k] = (
                r.0,
                best[k].1.min(r.1),
                best[k].2.min(r.2),
                best[k].3.min(r.3),
            );
        }
    }
    println!(
        "SOFTCAR CAGETOWN {} cars caged | the town's ms a tick, none / caged: standing {:.3} / {:.3}, two sedans parked on the far floor {:.3} / {:.3}, one struck in the door at 30 mph {:.3} / {:.3}",
        best[1].0, best[0].1, best[1].1, best[0].2, best[1].2, best[0].3, best[1].3
    );
}

/// D-202 step two: what a cage adds to a car's handling, plain against caged, `SOFTCAR_CARS` (the
/// muscle car unless given): the mass and inertia the car's chassis carries with what hangs on it,
/// and a coast down from 30 m/s in neutral (its drag), and from rest at full throttle 5 s (how far).
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_cage_adds -- --ignored --nocapture"]
fn softcar_cage_adds() {
    let cars = std::env::var("SOFTCAR_CARS").unwrap_or("muscle".into());
    for model in cars.split(',') {
        let i = CARS.iter().position(|c| *c == model.trim()).expect("a car") as u8;
        for caged in [false, true] {
            let mut g = game();
            let ours = make(
                &mut g,
                Exp::Car(i, false),
                AT + Vec3::new(0.0, 0.0, -150.0),
                0.0,
            );
            let Ours::Jolt(s) = ours else { unreachable!() };
            if caged {
                let k = g.vehs[s].file.cage.map_or(1.0, |c| c.strength);
                g.add_cage_car(s, k);
            }
            for _ in 0..60 {
                g.step();
            }
            let ch = g.vehs[s].built.chassis;
            let b = g.world.body(ch).unwrap();
            let (m, inv_i, com) = (
                b.mass().unwrap_or(0.0),
                b.inverse_inertia_diagonal()
                    .map(|v| Vec3::new(v.x, v.y, v.z))
                    .unwrap_or(Vec3::ONE),
                Vec3::from(b.center_of_mass()) - Vec3::from(b.position()),
            );
            let welded: f32 = g.vehs[s]
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_some() && p.base == ch)
                .map(|p| p.mass_of(&g.world))
                .sum();
            let on_frames: f32 = g.vehs[s]
                .built
                .panels
                .iter()
                .filter(|p| p.weld.is_some() && p.base != ch)
                .map(|p| p.mass_of(&g.world))
                .sum();
            let springs: Vec<String> = match g.vehs[s].built.vehicle {
                Ride::Car(id) => g
                    .world
                    .vehicle_mut(id)
                    .map(|c| {
                        (0..4u32)
                            .filter_map(|w| c.suspension_spring(w))
                            .map(|(a, b, f)| {
                                format!("{a:.1}/{b:.2}/{}", if f { "freq" } else { "stiff" })
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            let loads: Vec<f32> = match g.vehs[s].built.vehicle {
                Ride::Car(id) => g
                    .world
                    .vehicle(id)
                    .map(|v| {
                        v.wheels()
                            .iter()
                            .map(|w| w.suspension_lambda.max(0.0) / DT / 9.81)
                            .collect()
                    })
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            println!("CAGEADDS {model} caged {caged} wheel loads (kg) {loads:.0?}");
            let ride_y = frame_of(&g, ours).0.y;
            println!("CAGEADDS {model} caged {caged} springs {springs:?} riding at {ride_y:.3}");
            let (p0, _, _) = frame_of(&g, ours);
            // full throttle from rest, 5 s
            g.enter_running(0, s).expect("at the wheel");
            g.set_gear(s, 1);
            for _ in 0..300 {
                g.players[0].input.f = 1.0;
                g.step();
            }
            let (p1, _, v1) = frame_of(&g, ours);
            println!(
                "CAGEADDS {model} caged {caged} | chassis in Jolt {m:.0} kg (inertia {:.0} {:.0} {:.0}, centre {com:.3?}), welded to it {welded:.0} kg, on frames {on_frames:.0} kg | 5 s full throttle from rest: {:.1} m, {:.1} mph",
                1.0 / inv_i.x,
                1.0 / inv_i.y,
                1.0 / inv_i.z,
                (p1 - p0).with_y(0.0).length(),
                v1.length() / MPH * 3.6
            );
        }
    }
}

/// D-202 step two: where a caged sedan's driver sits against a plain one's (the seat body's middle
/// and the driver's eye in the car's frame), with `PLAY_CAGE` set or not, over 3 s seated.
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_cage_seat -- --ignored --nocapture"]
fn softcar_cage_seat() {
    let (mut g, car) = crate::seats::tests::two_aboard("sedan");
    let Car::Jolt(slot) = car else { unreachable!() };
    let start = pose(&g.world, g.vehs[slot].built.chassis).unwrap().0;
    // (`SOFTCAR_SEAT_E=1`: the passenger gets in as the passenger's round's test has it)
    if std::env::var_os("SOFTCAR_SEAT_E").is_some() {
        crate::seats::tests::press_e(&mut g, 1);
    }
    for t in 0..180 {
        if t % 10 == 0 {
            let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            let v = g
                .world
                .body(g.vehs[slot].built.chassis)
                .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
            println!(
                "CAGECREEP caged {} t {:.2} s | chassis moved {:.3?} | speed {:.3} m/s",
                g.cage_of(slot).is_some(),
                t as f32 * DT,
                cp - start,
                v.length()
            );
        }
        if t % 30 == 0 {
            let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
            let seat = g.vehs[slot].seat.as_ref().map(|s| s.body);
            let sl = seat
                .and_then(|b| pose(&g.world, b))
                .map(|(p, _)| cr.inverse() * (p - cp));
            let eye = g.hand_eye(0).map(|e| cr.inverse() * (e - cp));
            println!(
                "CAGESEAT caged {} t {:.1} s | seat body {sl:.3?} | driver's eye {eye:.3?} | chassis y {:.3}",
                g.cage_of(slot).is_some(),
                t as f32 * DT,
                cp.y
            );
        }
        g.step();
    }
}

/// D-202 step two, round seven: how hard a parked sedan is to shove, caged or plain (the limo's
/// turn round the corner shoves one). A 2500 kg block without gravity pushed by a steady
/// `SOFTCAR_SHOVE_N` N (6000) into its tail (`SOFTCAR_SHOVE_SIDE=1`: its driver's door) from
/// 0.3 m off; each half second the block's speed, the sedan's travel and speed, and the
/// momentum the block gave against what the sedan took. `SOFTCAR_SHOVE_CAGED=1` cages it.
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_cage_shove -- --ignored --nocapture"]
fn softcar_cage_shove() {
    let mut g = game();
    let caged = std::env::var_os("SOFTCAR_SHOVE_CAGED").is_some();
    let side = std::env::var_os("SOFTCAR_SHOVE_SIDE").is_some();
    let force: f32 = std::env::var("SOFTCAR_SHOVE_N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(6000.0);
    let exp = if caged { Exp::CageCar } else { Exp::Today };
    let ours = make(&mut g, exp, AT + Vec3::new(0.0, 0.0, -20.0), 0.0);
    let Ours::Jolt(slot) = ours else {
        unreachable!()
    };
    for _ in 0..120 {
        g.step();
    }
    let (lo, hi) = reach(&g, ours);
    let (cp, cr, _) = frame_of(&g, ours);
    let half = Vec3::new(0.9, 0.3, 0.6);
    let (at, dir) = if side {
        (
            cp + cr * Vec3::new(lo.x - half.z - 0.3, 0.0, 0.3),
            cr * Vec3::X,
        )
    } else {
        (
            cp + cr * Vec3::new(0.0, 0.0, lo.z - half.z - 0.3),
            cr * Vec3::Z,
        )
    };
    let _ = hi;
    let at = at.with_y(0.65);
    let rot = Quat::from_rotation_arc(Vec3::Z, dir);
    let block = g
        .world
        .create_body(
            &Shape::new_box(half.into()).unwrap(),
            &BodySettings::new_dynamic()
                .position(v3(at))
                .rotation(rot.into())
                .mass(2500.0)
                .gravity_factor(0.0)
                .friction(0.5),
        )
        .unwrap();
    let start = frame_of(&g, ours).0;
    let mut given = 0.0f32;
    let mass = g
        .world
        .body(g.vehs[slot].built.chassis)
        .ok()
        .and_then(|b| b.mass())
        .unwrap_or(0.0);
    for t in 0..240 {
        if let Ok(mut b) = g.world.body_mut(block) {
            let _ = b.add_force((dir * force).into());
            let _ = b.activate();
        }
        let v0 = g
            .world
            .body(block)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        g.step();
        let v1 = g
            .world
            .body(block)
            .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
        // (what the sedan took from it this tick: the force's push less what the block kept)
        given += force * DT - 2500.0 * (v1 - v0).dot(dir);
        if t % 30 == 29 {
            let (p, _, v) = frame_of(&g, ours);
            println!(
                "CAGESHOVE caged {caged} side {side} {force} N t {:.1} s | block {:.2} m/s | sedan moved {:.2} m, {:.2} m/s | momentum given {:.0} N·s, the chassis's ({mass:.0} kg) {:.0} | cage {}",
                (t + 1) as f32 * DT,
                v1.dot(dir),
                (p - start).dot(dir),
                v.dot(dir),
                given,
                mass * v.dot(dir),
                g.cage_of(slot).is_some()
            );
        }
    }
}

/// D-202 step two, round eight: a launch at full throttle, caged (`SOFTCAR_CAGED=1`) or not, each
/// half second its speed, gear and pitch, and the time to 30 mph and from there to 60 (the police
/// car's 0 to 60 mph was 0.8 s slower caged, the sedan's not).
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_cage_launch -- --ignored --nocapture"]
fn softcar_cage_launch() {
    for exp in picked() {
        let (mut r, mut cage) = rig_with_cage(exp);
        let t0 = r.t;
        let (mut to30, mut to60) = (f32::NAN, f32::NAN);
        let mut line = String::new();
        for i in 0..(12.0 / DT) as usize {
            let t = rig_step(&mut r, &mut cage, 1.0, 0.0);
            if to30.is_nan() && t.kmh >= 30.0 * MPH {
                to30 = t.t - t0;
            }
            if to60.is_nan() && t.kmh >= 60.0 * MPH {
                to60 = t.t - t0;
            }
            if i % 30 == 29 {
                let (_, q) = pose(&r.g.world, r.g.vehs[r.slot].built.chassis).unwrap();
                let nose = q * Vec3::Z;
                let pitch = nose.y.asin().to_degrees();
                line += &format!(
                    " {:.1}s {:.0}mph g{} {:+.2}°",
                    t.t - t0,
                    t.kmh / MPH,
                    t.gear,
                    pitch
                );
            }
        }
        println!(
            "CAGELAUNCH {} caged {} | to 30 mph {to30:.2} s, 30 to 60 {:.2} s |{line}",
            exp.name(),
            r.g.cage_of(r.slot).is_some(),
            to60 - to30
        );
    }
}

/// D-202 step two, round nine: where a caged sedan's cage points stand against its cabin panels'
/// outer faces, in the car's frame (`SOFTCAR_EXPS` picks the cars, caged).
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_cage_skin -- --ignored --nocapture"]
fn softcar_cage_skin() {
    for exp in picked() {
        let mut g = game();
        let ours = make(&mut g, exp, AT + Vec3::new(0.0, 0.0, -20.0), 0.0);
        let Ours::Jolt(slot) = ours else { continue };
        if g.cage_of(slot).is_none()
            && let Some(c) = g.vehs[slot].file.cage
        {
            assert!(g.add_cage_car(slot, c.strength), "a cage");
        }
        let Some(c) = g.cage_of(slot) else { continue };
        let f = &g.vehs[slot].file;
        for (name, &i) in c
            .body
            .names
            .iter()
            .collect::<std::collections::BTreeMap<_, _>>()
        {
            let x = c.built[i as usize];
            let n = &c.body.nodes[i as usize];
            // (the nearest cabin panel's outer face across the car at its height and along it)
            let skin = f
                .panels
                .iter()
                .filter(|p| {
                    let (lo, hi) = (
                        Vec3::from(p.at) - Vec3::from(p.size) / 2.0,
                        Vec3::from(p.at) + Vec3::from(p.size) / 2.0,
                    );
                    x.y > lo.y - 0.05 && x.y < hi.y + 0.05 && x.z > lo.z - 0.05 && x.z < hi.z + 0.05
                })
                .map(|p| {
                    let face = if x.x >= 0.0 {
                        p.at[0] + p.size[0] / 2.0
                    } else {
                        p.at[0] - p.size[0] / 2.0
                    };
                    (face, p.id.clone())
                })
                .max_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
            println!(
                "CAGESKIN {} {name} at ({:.3}, {:.3}, {:.3}) r {:.3} | outer face across {:?}",
                exp.name(),
                x.x,
                x.y,
                x.z,
                n.r,
                skin.map(|(f, id)| format!("{f:.3} ({id}), {:.3} out", f.abs() - x.x.abs()))
            );
        }
    }
}

/// Softcar2-on's probe: every body of a sedan set going sideways at 25 mph on the far floor, as the
/// axle tests launch it; its chassis's speed each tick, caged or not (`PLAY_CAGE=0`).
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_cage_set_going -- --ignored --nocapture"]
fn softcar_cage_set_going() {
    let mut g = game();
    let at = AT + Vec3::new(0.0, 0.0, -20.0);
    let group = g.vehs.len() as u32 + 1;
    let slot = g
        .spawn_vehicle("sedan", Exp::Today.file(), group, at, 0.0, false, None)
        .unwrap();
    for _ in 0..90 {
        g.step();
    }
    let v = Vec3::X * 25.0 / 2.237;
    let bodies: Vec<BodyId> = std::iter::once(g.vehs[slot].built.chassis)
        .chain(g.vehs[slot].built.panels.iter().map(|p| p.body))
        .collect();
    for b in bodies {
        if let Ok(mut b) = g.world.body_mut(b) {
            b.activate();
            let _ = b.set_linear_velocity(v.into());
        }
    }
    let mut line = String::new();
    for t in 0..30 {
        g.step();
        let s = g
            .world
            .body(g.vehs[slot].built.chassis)
            .map_or(0.0, |b| Vec3::from(b.linear_velocity()).x);
        if t < 10 || t % 5 == 4 {
            line += &format!(" {t}:{:.2}", s * 2.237);
        }
    }
    println!(
        "CAGESETGOING caged {} | chassis sideways mph by tick:{line}",
        g.cage_of(slot).is_some()
    );
}

/// D-202 step two, softcar2-on (open, a measure): a steady load through the cage. A parked
/// sedan's roof pulled up and back with a steady 7.7 kN (128 N·s a tick along its length and 128
/// up), the pull's other end on the chassis, as the wand's was: what of it the cage's held points
/// pass to the chassis, and how far the car creeps in 4 s (a car takes such a pair without moving:
/// plain, `PLAY_CAGE=0`, it stands).
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_cage_steady_load -- --ignored --nocapture"]
fn softcar_cage_steady_load() {
    let mut g = game();
    let at = AT + Vec3::new(0.0, 0.0, -20.0);
    let group = g.vehs.len() as u32 + 1;
    let slot = g
        .spawn_vehicle("sedan", Exp::Today.file(), group, at, 0.0, false, None)
        .unwrap();
    for _ in 0..90 {
        g.step();
    }
    let chassis = g.vehs[slot].built.chassis;
    let roof = g.vehs[slot]
        .built
        .panels
        .iter()
        .find(|p| p.id == "roof")
        .map(|p| p.body)
        .expect("a roof");
    let (p0, _) = pose(&g.world, chassis).unwrap();
    let (mut passed, mut n) = (Vec3::ZERO, 0);
    for t in 0..240 {
        let (cp, cr) = pose(&g.world, chassis).unwrap();
        let j = cr * Vec3::new(0.0, 128.0, -128.0);
        let point = pose(&g.world, roof).unwrap().0;
        if let Ok(mut b) = g.world.body_mut(roof) {
            b.activate();
            let _ = b.add_impulse_at_point(j.into(), v3(point));
        }
        if let Ok(mut b) = g.world.body_mut(chassis) {
            b.activate();
            let _ = b.add_impulse_at_point((-j).into(), v3(cp + cr * Vec3::new(0.0, 0.5, 0.0)));
        }
        g.step();
        if t >= 60
            && let Some(c) = g.cage_of(slot)
        {
            passed += cr.inverse() * c.body.anchor_imp;
            n += 1;
        }
    }
    let (p1, _) = pose(&g.world, chassis).unwrap();
    let mean = if n > 0 { passed / n as f32 } else { Vec3::NAN };
    println!(
        "CAGESTEADY caged {} | pulled (0, 128, -128) N·s a tick in the car's frame; the cage's held points passed {mean:.1?} a tick (less its weight, 26 N·s down); crept {:.2} m in 4 s",
        g.cage_of(slot).is_some(),
        (p1 - p0).with_y(0.0).length()
    );
}

/// Softcar2-on's probe: a parked car's tail brushed. Its `SOFTCAR_BRUSH_PART` (the right
/// quarter as built) given 60 N·s sideways and 30 up at its middle, as a spider's leg might: the
/// chassis's mass, centre of mass and inertia in Jolt, and its speed and spin each tick after,
/// caged or not (`PLAY_CAGE=0`); `SOFTCAR_EXPS` the car (the police car if not set).
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_cage_brush -- --ignored --nocapture"]
fn softcar_cage_brush() {
    let model: &'static str = Box::leak(
        std::env::var("SOFTCAR_EXPS")
            .unwrap_or("police".into())
            .into_boxed_str(),
    );
    let part = std::env::var("SOFTCAR_BRUSH_PART").unwrap_or("quarter_r".into());
    let mut g = game();
    let at = AT + Vec3::new(0.0, 0.0, -20.0);
    let group = g.vehs.len() as u32 + 1;
    let file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    let slot = g
        .spawn_vehicle(model, file, group, at, 0.0, false, None)
        .unwrap();
    for _ in 0..180 {
        g.step();
    }
    let ch = g.vehs[slot].built.chassis;
    let (m, com, inv_i) = g
        .world
        .body(ch)
        .map(|b| {
            (
                b.mass().unwrap_or(0.0),
                Vec3::from(b.center_of_mass()) - Vec3::from(b.position()),
                b.inverse_inertia_diagonal()
                    .map(|v| Vec3::new(v.x, v.y, v.z))
                    .unwrap_or(Vec3::ZERO),
            )
        })
        .unwrap();
    let pb = g.vehs[slot]
        .built
        .panels
        .iter()
        .find(|p| p.id == part)
        .map(|p| p.body)
        .expect("the part");
    let (pp, _) = pose(&g.world, pb).unwrap();
    let (cp0, cq0) = pose(&g.world, ch).unwrap();
    if let Ok(mut b) = g.world.body_mut(pb) {
        b.activate();
        let _ = b.add_impulse_at_point(Vec3::new(60.0, 30.0, 0.0).into(), v3(pp));
    }
    let mut line = String::new();
    for t in 0..30 {
        g.step();
        if t < 6 || t % 6 == 5 {
            let b = g.world.body(ch).unwrap();
            let (v, w) = (
                Vec3::from(b.linear_velocity()),
                Vec3::from(b.angular_velocity()),
            );
            line += &format!(" | {t}: v {v:.3?} w {w:.3?}");
        }
    }
    let (cp1, cq1) = pose(&g.world, ch).unwrap();
    println!(
        "CAGEBRUSH {model} caged {} | chassis mass {m:.0} kg, centre of mass {com:.3?} off its middle, inverse inertia {inv_i:.5?} | moved {:.3?} turned {:.2}°{line}",
        g.cage_of(slot).is_some(),
        cp1 - cp0,
        cq1.angle_between(cq0).to_degrees()
    );
}

/// Softcar2-on's probe: a parked car shoved from behind, as the limo shoves the sedan in its way: a
/// steady `SOFTCAR_SHOVE` N (4000 if not set) forward at its rear bumper's middle for 4 s, its
/// handbrake on: each half second its speed, its pitch and yaw, and its front and rear wheels'
/// share of the load, caged or not (`PLAY_CAGE=0`); `SOFTCAR_EXPS` the car (the sedan).
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_cage_shoved -- --ignored --nocapture"]
fn softcar_cage_shoved() {
    let model: &'static str = Box::leak(
        std::env::var("SOFTCAR_EXPS")
            .unwrap_or("sedan".into())
            .into_boxed_str(),
    );
    let f: f32 = std::env::var("SOFTCAR_SHOVE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4000.0);
    let mut g = game();
    let at = AT + Vec3::new(0.0, 0.0, -20.0);
    let group = g.vehs.len() as u32 + 1;
    let file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
    let slot = g
        .spawn_vehicle(model, file, group, at, 0.0, false, None)
        .unwrap();
    for _ in 0..180 {
        g.step();
    }
    let ch = g.vehs[slot].built.chassis;
    let bumper = g.vehs[slot]
        .built
        .panels
        .iter()
        .find(|p| p.id == "rear_bumper")
        .map(|p| p.body)
        .expect("a rear bumper");
    let com = g
        .world
        .body(ch)
        .map(|b| Vec3::from(b.center_of_mass()) - Vec3::from(b.position()))
        .unwrap();
    let mut line = String::new();
    for t in 0..240 {
        let (bp, _) = pose(&g.world, bumper).unwrap();
        let (_, cq) = pose(&g.world, ch).unwrap();
        if let Ok(mut b) = g.world.body_mut(bumper) {
            b.activate();
            let _ = b.add_impulse_at_point((cq * Vec3::Z * f * DT).into(), v3(bp));
        }
        g.step();
        if t % 30 == 29 {
            let (_, q) = pose(&g.world, ch).unwrap();
            let v = g
                .world
                .body(ch)
                .map_or(Vec3::ZERO, |b| Vec3::from(b.linear_velocity()));
            let nose = q * Vec3::Z;
            let (mut front, mut rear) = (0.0, 0.0);
            if let gmat::vehicle::Ride::Car(id) = g.vehs[slot].built.vehicle
                && let Ok(c) = g.world.vehicle(id)
            {
                for (w, s) in c.wheels().iter().enumerate() {
                    if w < 2 {
                        front += s.suspension_lambda;
                    } else {
                        rear += s.suspension_lambda;
                    }
                }
            }
            line += &format!(
                " | {:.1}s {:.2} m/s pitch {:+.2}° yaw {:+.2}° front {:.0}%",
                (t + 1) as f32 * DT,
                v.length(),
                nose.y.asin().to_degrees(),
                nose.x.atan2(nose.z).to_degrees(),
                100.0 * front / (front + rear).max(1e-6)
            );
        }
    }
    println!(
        "CAGESHOVED {model} caged {} | centre of mass {com:.3?} off the chassis's middle{line}",
        g.cage_of(slot).is_some()
    );
}

/// A measure (softcar2-on, the muscle car's dials seen through its windscreen, caged): each car's
/// cabin panels where they stand against the chassis after 3 s at rest, against where its file has
/// them (cm and degrees), caged as the game has it or plain (`PLAY_CAGE=0`); `SOFTCAR_SAG_CARS`
/// (the sedan family).
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_cage_sag -- --ignored --nocapture"]
fn softcar_cage_sag() {
    let cars = std::env::var("SOFTCAR_SAG_CARS")
        .unwrap_or("sedan,police,saloon,wagon,hatch,mini,muscle,cab".into());
    for model in cars.split(',') {
        let model: &'static str = Box::leak(model.trim().to_string().into_boxed_str());
        let mut g = game();
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        let group = g.vehs.len() as u32 + 1;
        let slot = g
            .spawn_vehicle(
                model,
                file,
                group,
                AT + Vec3::new(0.0, 0.0, -20.0),
                0.0,
                false,
                None,
            )
            .unwrap();
        for _ in 0..180 {
            g.step();
        }
        let (cp, cr) = pose(&g.world, g.vehs[slot].built.chassis).unwrap();
        let v = &g.vehs[slot];
        for p in &v.built.panels {
            let Some(spec) = v.file.panels.iter().find(|s| s.id == p.id) else {
                continue;
            };
            let Some((x, q)) = pose(&g.world, p.body) else {
                continue;
            };
            let local = cr.inverse() * (x - cp);
            let turn = (cr.inverse() * q)
                .angle_between(Quat::IDENTITY)
                .to_degrees();
            let off = (local - Vec3::from(spec.at)) * 100.0;
            if off.length() > 0.5 || turn > 0.3 {
                println!(
                    "CAGESAG {model} caged {} | {} off its file's place by {off:.1?} cm, turned {turn:.2}°",
                    g.cage_of(slot).is_some(),
                    p.id
                );
            }
        }
    }
}

/// A measure (cagesettle, D-202's open steady-load item): where a caged car's resting weight goes.
/// Each car of `SOFTCAR_RIDE_CARS` (the sedan family) parked 3 s on the far floor, caged as the
/// game has it or plain (`PLAY_CAGE=0`), kept awake with `SOFTCAR_RIDE_AWAKE=1`: its chassis's
/// height and pitch, its wheels' suspension lengths and springs, what its suspension carries
/// against the weight of every body of the car, and, caged, what the cage's held points passed a
/// tick against its free points' weight and what its frames pushed on its points (the last second).
#[test]
#[ignore = "a measure: cargo test -p play --release softcar_cage_ride -- --ignored --nocapture"]
fn softcar_cage_ride() {
    let cars = std::env::var("SOFTCAR_RIDE_CARS")
        .unwrap_or("sedan,police,saloon,wagon,hatch,mini,muscle,cab".into());
    let awake = std::env::var("SOFTCAR_RIDE_AWAKE").is_ok_and(|v| v == "1");
    let ticks: usize = std::env::var("SOFTCAR_RIDE_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(180);
    // (`SOFTCAR_RIDE_ENTER=N`: the first player put in the driver's seat at tick N, as the
    // sightlines' scenes do at 90; `SOFTCAR_RIDE_TRACE=1` its height and sleep every 5 ticks)
    let enter: Option<usize> = std::env::var("SOFTCAR_RIDE_ENTER")
        .ok()
        .and_then(|v| v.parse().ok());
    let trace = std::env::var("SOFTCAR_RIDE_TRACE").is_ok_and(|v| v == "1");
    for model in cars.split(',') {
        let model: &'static str = Box::leak(model.trim().to_string().into_boxed_str());
        let mut g = game();
        let mut file = vehicle::load(&repo_root().join(vehicle::model_path(model))).unwrap();
        tune(&mut file);
        let group = g.vehs.len() as u32 + 1;
        let slot = g
            .spawn_vehicle(
                model,
                file,
                group,
                AT + Vec3::new(0.0, 0.0, -20.0),
                0.0,
                false,
                None,
            )
            .unwrap();
        let ch = g.vehs[slot].built.chassis;
        // (`SOFTCAR_RIDE_STIFF=1`: a plain car's springs set to the stiffness a cage's install
        // gives them, the chassis's own effective mass at each wheel times its frequency squared)
        if std::env::var("SOFTCAR_RIDE_STIFF").is_ok_and(|v| v == "1") && g.cage_of(slot).is_none()
        {
            let b = g.world.body(ch).unwrap();
            let (m, inv_i, axes) = (
                b.mass().unwrap(),
                b.inverse_inertia_diagonal().unwrap(),
                b.inertia_rotation().unwrap(),
            );
            let (p, r, com) = (
                Vec3::from(b.position()),
                Quat::from(b.rotation()),
                Vec3::from(b.center_of_mass()),
            );
            let axes = glam::Mat3::from_quat(Quat::from(axes));
            let own_inv = axes
                * glam::Mat3::from_diagonal(Vec3::new(inv_i.x, inv_i.y, inv_i.z))
                * axes.transpose();
            let com_local = r.inverse() * (com - p);
            if let gmat::vehicle::Ride::Car(id) = g.vehs[slot].built.vehicle
                && let Ok(mut c) = g.world.vehicle_mut(id)
            {
                for i in 0..g.vehs[slot].file.wheel_count() as u32 {
                    let (Some((at, _, _)), Some((f, zeta, true))) =
                        (c.wheel_geometry(i), c.suspension_spring(i))
                    else {
                        continue;
                    };
                    let arm = (Vec3::from(at) - com_local).cross(Vec3::Y);
                    let m_eff = 1.0 / (1.0 / m + arm.dot(own_inv * arm));
                    let w = std::f32::consts::TAU * f;
                    let _ =
                        c.set_suspension_spring(i, m_eff * w * w, 2.0 * zeta * m_eff * w, false);
                }
            }
        }
        let (mut passed, mut pulled, mut lam, mut n) = (Vec3::ZERO, Vec3::ZERO, 0.0f32, 0);
        let mut heights = Vec::new();
        let mut traced = String::new();
        for t in 0..ticks {
            if enter == Some(t) {
                g.enter_running(0, slot).expect("in it");
            }
            if awake && let Ok(mut b) = g.world.body_mut(ch) {
                b.activate();
            }
            g.step();
            if t % 30 == 29 {
                heights.push(pose(&g.world, ch).unwrap().0.y);
            }
            if trace && t % 5 == 4 {
                traced += &format!(
                    " {}:{:.4}{}",
                    t + 1,
                    pose(&g.world, ch).unwrap().0.y,
                    if g.world.body(ch).is_ok_and(|b| b.is_sleeping()) {
                        "z"
                    } else {
                        ""
                    }
                );
            }
            if t + 60 >= ticks {
                let (_, cr) = pose(&g.world, ch).unwrap();
                if let Some(c) = g.cage_of(slot) {
                    passed += cr.inverse() * c.body.anchor_imp;
                    pulled += cr.inverse() * c.pulled;
                }
                if let gmat::vehicle::Ride::Car(id) = g.vehs[slot].built.vehicle
                    && let Ok(c) = g.world.vehicle(id)
                {
                    lam += c.wheels().iter().map(|s| s.suspension_lambda).sum::<f32>();
                }
                n += 1;
            }
        }
        let n = n.max(1) as f32;
        let (cp, cr) = pose(&g.world, ch).unwrap();
        let nose = cr * Vec3::Z;
        let side = cr * Vec3::X;
        let sleeping = g.world.body(ch).is_ok_and(|b| b.is_sleeping());
        let jolt_mass = g.world.body(ch).ok().and_then(|b| b.mass()).unwrap_or(0.0);
        // (the chassis's own mass, what it carries of its cage less, and every panel's: a cabin
        // panel's mass is both its own body's and carried, its weight reaching the chassis
        // through the cage)
        let carried = g.carried_mass(slot);
        let mut bodies_mass = jolt_mass - carried;
        for p in &g.vehs[slot].built.panels {
            bodies_mass += p.mass_of(&g.world);
        }
        let (mut lens, mut springs) = (String::new(), String::new());
        if let gmat::vehicle::Ride::Car(id) = g.vehs[slot].built.vehicle {
            if let Ok(c) = g.world.vehicle(id) {
                for s in c.wheels() {
                    lens += &format!(" {:.4}", s.suspension_length);
                }
            }
            if let Ok(c) = g.world.vehicle_mut(id) {
                for i in 0..g.vehs[slot].file.wheel_count() as u32 {
                    if let Some((f, z, freq)) = c.suspension_spring(i) {
                        springs += &format!(" {f:.1}/{z:.1}{}", if freq { "Hz" } else { "N/m" });
                    }
                }
            }
        }
        let mut cage = String::new();
        if let Some(c) = g.cage_of(slot) {
            let held: Vec<u32> = c.body.anchors.iter().map(|a| a.node).collect();
            let free_m: f32 = c
                .body
                .nodes
                .iter()
                .enumerate()
                .filter(|(i, _)| !held.contains(&(*i as u32)))
                .map(|(_, x)| x.m)
                .sum();
            let (most, which) = c.most_moved(&g.world);
            cage = format!(
                " | cage: free points {free_m:.1} kg (weight {:.2} N·s a tick), carried in Jolt {carried:.1} kg; held points passed {:.2?} a tick, frames pushed its points {:.2?}; most moved {:.1} mm ({which})",
                free_m * 9.81 * DT,
                passed / n,
                pulled / n,
                most * 1000.0
            );
        }
        println!(
            "CAGERIDE {model} caged {} asleep {sleeping} | chassis y {:.4} (every half second{}) pitch {:+.3}° roll {:+.3}° | Jolt chassis {jolt_mass:.1} kg, every body {bodies_mass:.1} kg, weight {:.2} N·s a tick, suspension carried {:.2} | lengths{lens} | springs{springs}{cage}",
            g.cage_of(slot).is_some(),
            cp.y,
            heights
                .iter()
                .map(|h| format!(" {h:.4}"))
                .collect::<String>(),
            nose.y.asin().to_degrees(),
            side.y.asin().to_degrees(),
            bodies_mass * 9.81 * DT,
            lam / n,
        );
        if trace {
            println!("CAGERIDE {model} trace (tick:height, z asleep):{traced}");
        }
        // (`SOFTCAR_RIDE_PANEL`: that panel's place and turn in the chassis's frame, mm and
        // millidegrees, against its file's)
        if let Ok(id) = std::env::var("SOFTCAR_RIDE_PANEL") {
            let v = &g.vehs[slot];
            if let (Some(p), Some(spec)) = (
                v.built.panels.iter().find(|p| p.id == id),
                v.file.panels.iter().find(|s| s.id == id),
            ) && let Some((x, q)) = pose(&g.world, p.body)
            {
                let local = cr.inverse() * (x - cp);
                let [tx, ty, tz] = spec.tilt.map(f32::to_radians);
                let filed = Quat::from_euler(glam::EulerRot::XYZ, tx, ty, tz);
                let turn = (filed.inverse() * (cr.inverse() * q)).to_scaled_axis();
                println!(
                    "CAGERIDE {model} {id}: off its file's place {:.2?} mm, turned {:.1?} millidegrees",
                    (local - Vec3::from(spec.at)) * 1000.0,
                    turn * 180.0 / std::f32::consts::PI * 1000.0
                );
            }
        }
    }
}
