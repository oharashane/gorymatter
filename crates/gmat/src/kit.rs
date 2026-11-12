//! Bolt-on kits (D-158; the owner: "the factory needs to be big and used for building other
//! contraptions", and "maybe stuff that we already have code for (like adding blades or cold air
//! boosters to other cars? or plows, or trailer hitches?), maybe stuff we dont have yet?").
//!
//! A kit is a text file in `kits/` (`kits/README.md`): the panels it adds to a vehicle, placed
//! against one of the vehicle's mounts (its nose, its tail, its roof), what it changes in the
//! vehicle's file beyond that (rams under its springs, its dampers, its front springs), the points
//! the game works it by (a tow ball, a winch's fairlead, a saw's hub) and the vehicles it fits. A
//! kit is fitted by adding its panels to the vehicle's file and building the vehicle again where it
//! stands (`vehicle::spawn` welds every panel when a vehicle is built), so a kit's panels are
//! vehicle panels like any other: welded or hinged to the chassis, with their mass, in the
//! vehicle's collision group, torn off past their ratings. Nothing is bought or made: fitting is
//! free.
//!
//! Where a mount is, in the chassis's frame (+X its left, +Z its nose, as a vehicle file's panels):
//!
//! - `front`: the middle of the front of the vehicle (its furthest panel forward, or its chassis's
//!   end), at the ground's height under it standing; a kit's `z` runs on forward from there and its
//!   `y` up from the ground.
//! - `rear`: the same at the back; a kit's `z` runs on backward as it goes negative.
//! - `roof`: the top of its roof (a panel whose id has "roof" in it, else its highest), over that
//!   panel's middle; a kit's `y` runs up from it.
//! - `middle`: the chassis's centre.
//!
//! A kit with a `width` is drawn for a vehicle that wide (its front track plus a tyre's width): on
//! another its placing and its sizes are scaled by that vehicle's width over it, between
//! `SCALE_MOST` either way, its masses by the square (a plate's).

use std::collections::BTreeMap;
use std::path::Path;

use glam::Vec3;
use serde::Deserialize;

use crate::powered::RamSpec;
use crate::vehicle::{Panel, VehicleFile, panel_problems};

/// A kit drawn for another width is scaled to the vehicle's by no less than `SCALE_LEAST` and no
/// more than `SCALE_MOST`.
pub const SCALE_LEAST: f32 = 0.6;
pub const SCALE_MOST: f32 = 1.25;
/// The gravity a vehicle's springs sag under, standing (m/s²).
const G: f32 = 9.81;

/// A kit's file (see the module's note).
#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct KitFile {
    /// What the menu calls it.
    pub name: String,
    #[serde(default)]
    pub about: String,
    /// Where it is placed: `front`, `rear`, `roof` or `middle`.
    pub mount: String,
    /// What it takes up on a vehicle (its mount, if not given): two kits that take up the same
    /// slot are never on one vehicle together.
    #[serde(default)]
    pub slot: Option<String>,
    #[serde(default)]
    pub fits: Fits,
    /// Its keys while you drive, as the help and the dash show them: `[["L", "the blade up, down"]]`.
    #[serde(default)]
    pub keys: Vec<[String; 2]>,
    /// The vehicle width it is drawn for, m (see the module's note); none, as drawn on any.
    #[serde(default)]
    pub width: Option<f32>,
    #[serde(default, rename = "panel")]
    pub panels: Vec<Panel>,
    /// Hydraulic rams under the springs (D-141's, `powered::Ram`), their forces drawn for a vehicle
    /// of `hydraulics_mass` kg: on another, times its mass over that.
    #[serde(default)]
    pub hydraulics: Option<RamSpec>,
    #[serde(default)]
    pub hydraulics_mass: Option<f32>,
    /// The dampers' ratio it sets (its own dampers), if any.
    #[serde(default)]
    pub damping: Option<f32>,
    /// The front springs' frequency times this (heavier springs for a heavy nose), if any.
    #[serde(default)]
    pub front_springs: Option<f32>,
    /// The springs it puts in, if any: their frequency (Hz, front and back alike) and their
    /// shortest and longest travel (m), as a vehicle file's `[wheels]` gives them (a lowrider's
    /// short stiff coils, which its rams throw it on).
    #[serde(default)]
    pub frequency: Option<f32>,
    #[serde(default)]
    pub suspension: Option<[f32; 2]>,
    /// Points the game works it by, against its mount as its panels are (a tow ball, a fairlead,
    /// a hub).
    #[serde(default)]
    pub points: BTreeMap<String, [f32; 3]>,
    /// Not fitted yet, and why (the menu says so): a kit waiting on something not in the game.
    #[serde(default)]
    pub stub: Option<String>,
    /// A gun it carries (D-163): its numbers, worked by the game (play's `mounted.rs`).
    #[serde(default)]
    pub gun: Option<GunSpec>,
}

/// A mounted gun (D-163): a barrel panel on a powered hinge that elevates it, on a panel on a
/// powered hinge that turns it, aimed by whoever works it, firing the game's rounds from its
/// `muzzle` point along the barrel. `rpm` its rate of fire once spun up over `spin_up` s; each
/// round the pistol's (play fires `guns::Kind::Pistol`'s rounds) out to `reach` m, scattered up to
/// `spread` rad; `heat` added a round, `cool` taken
/// off a second (play takes a fifth of it while it fires), and it stops at 1 until it has cooled to `resume`. `yaw` and `pitch` are its hinges'
/// panels' ids; `turret`, worked by a passenger in the seat it names (a passenger seat panel), else
/// by the driver.
#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct GunSpec {
    pub yaw: String,
    pub pitch: String,
    pub rpm: f32,
    pub spin_up: f32,
    pub reach: f32,
    pub spread: f32,
    pub heat: f32,
    pub cool: f32,
    pub resume: f32,
    #[serde(default)]
    pub turret: Option<String>,
}

/// The vehicles a kit fits: of these kinds (`car` alone if not given), on so many wheels (any if
/// not given), these models only (any if none), never these, between these masses (kg, the
/// chassis's and its panels'), and none that has one of `clash`'s panels already (the dually's own
/// plow).
#[derive(Debug, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Fits {
    #[serde(default = "cars")]
    pub kinds: Vec<String>,
    #[serde(default)]
    pub wheels: Vec<usize>,
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default)]
    pub not: Vec<String>,
    #[serde(default)]
    pub mass: Option<[f32; 2]>,
    #[serde(default)]
    pub clash: Vec<String>,
}

impl Default for Fits {
    fn default() -> Self {
        Fits {
            kinds: cars(),
            wheels: Vec::new(),
            models: Vec::new(),
            not: Vec::new(),
            mass: None,
            clash: Vec::new(),
        }
    }
}

fn cars() -> Vec<String> {
    vec!["car".into()]
}

impl KitFile {
    /// The slot it takes up.
    pub fn slot(&self) -> &str {
        self.slot.as_deref().unwrap_or(&self.mount)
    }
}

/// A vehicle's mounts in its chassis's frame, worked out from its own file (before any kit), its
/// width (its front track plus a tyre's width) and its mass (its chassis's and its panels').
#[derive(Debug, Clone, Copy)]
pub struct Mounts {
    pub front: Vec3,
    pub rear: Vec3,
    pub roof: Vec3,
    /// The top of its bonnet (D-163): its `bonnet_rear` panel's, else its `bonnet`'s, over that
    /// panel's middle; a car with neither, its highest point in the metre behind its nose.
    pub bonnet: Vec3,
    pub ground: f32,
    pub width: f32,
    pub mass: f32,
}

impl Mounts {
    pub fn of(file: &VehicleFile) -> Mounts {
        let half = Vec3::from(file.chassis.size) / 2.0;
        let (mut lo, mut hi) = (-half, half);
        for p in &file.panels {
            let (at, h) = (Vec3::from(p.at), Vec3::from(p.size) / 2.0);
            lo = lo.min(at - h);
            hi = hi.max(at + h);
        }
        if let Some(hull) = &file.chassis.hull {
            for &[z, y] in hull {
                lo = lo.min(Vec3::new(lo.x, y, z));
                hi = hi.max(Vec3::new(hi.x, y, z));
            }
        }
        let w = &file.wheels;
        // the ground under it standing: its springs sagged under its weight (g over the spring's
        // angular frequency squared), no shorter than their shortest
        let sag = G / (std::f32::consts::TAU * w.frequency.max(0.1)).powi(2);
        let rest = (w.suspension[1] - sag).max(w.suspension[0]);
        let ground = w.attach - rest - w.radius;
        let roofs: Vec<&Panel> = file
            .panels
            .iter()
            .filter(|p| p.id.contains("roof"))
            .collect();
        let roof = match roofs
            .iter()
            .max_by(|a, b| (a.at[1] + a.size[1] / 2.0).total_cmp(&(b.at[1] + b.size[1] / 2.0)))
        {
            Some(p) => Vec3::new(0.0, p.at[1] + p.size[1] / 2.0, p.at[2]),
            None => Vec3::new(0.0, hi.y, (lo.z + hi.z) / 2.0),
        };
        let top = |p: &Panel| Vec3::new(0.0, p.at[1] + p.size[1] / 2.0, p.at[2]);
        let bonnet = match ["bonnet_rear", "bonnet"]
            .iter()
            .find_map(|id| file.panels.iter().find(|p| p.id == *id))
        {
            Some(p) => top(p),
            None => {
                let mut y = half.y;
                for p in &file.panels {
                    if p.at[2] + p.size[2] / 2.0 > hi.z - 1.0 {
                        y = y.max(p.at[1] + p.size[1] / 2.0);
                    }
                }
                for &[z, yy] in file.chassis.hull.iter().flatten() {
                    if z > hi.z - 1.0 {
                        y = y.max(yy);
                    }
                }
                Vec3::new(0.0, y, hi.z - 0.6)
            }
        };
        Mounts {
            front: Vec3::new(0.0, ground, hi.z),
            rear: Vec3::new(0.0, ground, lo.z),
            roof,
            bonnet,
            ground,
            width: w.track + w.width,
            mass: file.chassis.mass + file.panels.iter().map(|p| p.mass).sum::<f32>(),
        }
    }

    /// The point a kit's coordinates are against at `mount`.
    pub fn at(&self, mount: &str) -> Vec3 {
        match mount {
            "front" => self.front,
            "rear" => self.rear,
            "roof" => self.roof,
            "bonnet" => self.bonnet,
            _ => Vec3::ZERO,
        }
    }
}

/// A kit fitted to a vehicle's file: its file's name, the scale it was drawn at, the mass it added
/// (kg), and its points in the chassis's frame.
#[derive(Debug, Clone)]
pub struct Fitted {
    pub id: String,
    pub scale: f32,
    pub mass: f32,
    pub points: BTreeMap<String, Vec3>,
}

/// Why kit `kit` does not fit vehicle `model` (its file `file`, with `others` fitted already), or
/// none: it fits.
pub fn misfit(
    kit: &KitFile,
    model: &str,
    file: &VehicleFile,
    others: &[&KitFile],
) -> Option<String> {
    if let Some(why) = &kit.stub {
        return Some(why.clone());
    }
    let f = &kit.fits;
    if !f.kinds.iter().any(|k| *k == file.kind) {
        return Some(format!("not for a {}", kind_word(&file.kind)));
    }
    if !f.wheels.is_empty() && !f.wheels.contains(&file.wheel_count()) {
        return Some(format!("not on {} wheels", file.wheel_count()));
    }
    if (!f.models.is_empty() && !f.models.iter().any(|m| m == model))
        || f.not.iter().any(|m| m == model)
    {
        return Some("not for this one".into());
    }
    if let Some([least, most]) = f.mass {
        let m = Mounts::of(file).mass;
        if m < least {
            return Some("too light for it".into());
        }
        if m > most {
            return Some("too heavy for it".into());
        }
    }
    if f.clash
        .iter()
        .any(|id| file.panels.iter().any(|p| &p.id == id))
    {
        return Some("it has one of its own".into());
    }
    if kit.hydraulics.is_some() && file.hydraulics.is_some() {
        return Some("it has hydraulics of its own".into());
    }
    if let Some(o) = others.iter().find(|o| o.slot() == kit.slot()) {
        return Some(format!("the {} is in its place", o.name));
    }
    None
}

fn kind_word(kind: &str) -> &str {
    match kind {
        "bike" => "bike",
        "heli" => "helicopter",
        "tracked" => "tracked machine",
        _ => "car",
    }
}

/// Kit `id` (its file `kit`) added to vehicle file `file`, whose mounts (before any kit) are
/// `mounts`: its panels at the end of the file's list, placed and scaled (what it changes beyond
/// them is `apply_springs`'s).
pub fn apply(
    id: &str,
    kit: &KitFile,
    mounts: &Mounts,
    file: &mut VehicleFile,
) -> Result<Fitted, String> {
    let k = kit
        .width
        .map_or(1.0, |w| (mounts.width / w).clamp(SCALE_LEAST, SCALE_MOST));
    let base = mounts.at(&kit.mount);
    let place = |p: [f32; 3]| -> [f32; 3] { (base + Vec3::from(p) * k).into() };
    let mut added = 0.0;
    for p in &kit.panels {
        if file.panels.iter().any(|q| q.id == p.id) {
            return Err(format!("its panel {} is on it already", p.id));
        }
        let mut q = p.clone();
        q.at = place(p.at);
        q.size = (Vec3::from(p.size) * k).into();
        q.mass = p.mass * k * k;
        if let Some(h) = q.hinge.as_mut() {
            h.at = place(h.at);
        }
        if let Some(pin) = q.pin.as_mut() {
            pin.at = place(pin.at);
        }
        if let Some(b) = q.bend.as_mut() {
            b.at = place(b.at);
        }
        added += q.mass;
        file.panels.push(q);
    }
    let points = kit
        .points
        .iter()
        .map(|(n, p)| (n.clone(), Vec3::from(place(*p))))
        .collect();
    Ok(Fitted {
        id: id.to_string(),
        scale: k,
        mass: added,
        points,
    })
}

/// What kit `kit` changes in vehicle file `file` beyond its panels: rams under its springs (their
/// forces for its mass), its dampers, its springs. Done for every kit before any kit's panels are
/// placed (`fit_all`), so the mounts are where the vehicle stands on the springs it is given.
pub fn apply_springs(kit: &KitFile, file: &mut VehicleFile) {
    if let Some(mut spec) = kit.hydraulics {
        let by = kit
            .hydraulics_mass
            .map_or(1.0, |m| Mounts::of(file).mass / m);
        spec.force *= by;
        spec.front_force = spec.front_force.map(|f| f * by);
        file.hydraulics = Some(spec);
    }
    if let Some(d) = kit.damping {
        file.wheels.damping = d;
    }
    if let Some(f) = kit.frequency {
        file.wheels.frequency = f;
        file.wheels.front_frequency = None;
    }
    if let Some(s) = kit.suspension {
        file.wheels.suspension = s;
    }
    if let Some(x) = kit.front_springs {
        file.wheels.front_frequency =
            Some(file.wheels.front_frequency.unwrap_or(file.wheels.frequency) * x);
    }
}

/// Reads and checks a kit's file, returning every problem found.
pub fn load(path: &Path) -> Result<KitFile, Vec<String>> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| vec![format!("{}: cannot read: {e}", path.display())])?;
    let kit: KitFile =
        toml::from_str(&text).map_err(|e| vec![format!("{}: {e}", path.display())])?;
    let errors = problems(&kit);
    if errors.is_empty() {
        Ok(kit)
    } else {
        Err(errors
            .into_iter()
            .map(|e| format!("{}: {e}", path.display()))
            .collect())
    }
}

/// What is wrong with a kit's file.
pub fn problems(kit: &KitFile) -> Vec<String> {
    let mut errors = Vec::new();
    if !["front", "rear", "roof", "bonnet", "middle"].contains(&kit.mount.as_str()) {
        errors.push(format!(
            "mount {:?}: front, rear, roof, bonnet or middle",
            kit.mount
        ));
    }
    if kit.name.trim().is_empty() {
        errors.push("name: what the menu calls it".into());
    }
    if kit.width.is_some_and(|w| !(w > 0.0 && w.is_finite())) {
        errors.push("width must be positive".into());
    }
    errors.extend(panel_problems(&kit.panels));
    if let Some(h) = &kit.hydraulics {
        if let Some(e) = h.problems() {
            errors.push(format!("hydraulics: {e}"));
        }
    }
    if kit
        .hydraulics_mass
        .is_some_and(|m| !(m > 0.0 && m.is_finite()))
    {
        errors.push("hydraulics_mass must be positive".into());
    }
    if kit.damping.is_some_and(|d| !(0.0..=2.0).contains(&d)) {
        errors.push("damping: 0 to 2".into());
    }
    if kit.front_springs.is_some_and(|x| !(x > 0.0 && x <= 4.0)) {
        errors.push("front_springs: above 0, at most 4".into());
    }
    if kit.frequency.is_some_and(|f| !(f > 0.0 && f <= 10.0)) {
        errors.push("frequency: above 0, at most 10 Hz".into());
    }
    if kit
        .suspension
        .is_some_and(|[a, b]| !(a >= 0.0 && b > a && b <= 1.0))
    {
        errors.push("suspension: [shortest, longest], 0 to 1 m, the longest the longer".into());
    }
    for (n, p) in &kit.points {
        if p.iter().any(|x| !x.is_finite()) {
            errors.push(format!("points.{n}: a point"));
        }
    }
    if let Some(g) = &kit.gun {
        for id in [&g.yaw, &g.pitch].into_iter().chain(g.turret.as_ref()) {
            if !kit.panels.iter().any(|p| &p.id == id) {
                errors.push(format!("gun: no panel {id:?}"));
            }
        }
        if !kit.points.contains_key("muzzle") {
            errors.push("gun: a points.muzzle".into());
        }
        let pos = |x: f32| x > 0.0 && x.is_finite();
        if !(pos(g.rpm) && g.rpm <= 3600.0 && g.spin_up >= 0.0 && pos(g.reach))
            || !(g.spread >= 0.0 && pos(g.heat) && g.cool >= 0.0 && (0.0..1.0).contains(&g.resume))
        {
            errors.push("gun: rpm 0 to 3600, reach above 0, heat above 0, resume 0 to 1".into());
        }
    }
    if kit.fits.kinds.is_empty() {
        errors.push("fits.kinds: one or more".into());
    }
    errors
}

/// Every kit in `root/kits`, by its file's name (sorted), and the problems of those that did not
/// load.
pub fn library(root: &Path) -> (Vec<(String, KitFile)>, Vec<String>) {
    let mut names: Vec<_> = std::fs::read_dir(root.join("kits"))
        .map(|d| {
            d.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "toml"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    let (mut kits, mut errors) = (Vec::new(), Vec::new());
    for p in names {
        let id = p
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        match load(&p) {
            Ok(k) => kits.push((id, k)),
            Err(e) => errors.extend(e),
        }
    }
    (kits, errors)
}

/// Kits `ids` (in that order, each from `library`) fitted to vehicle file `file` of `model`, its
/// mounts worked out from the file as it was: what each is, fitted. A kit that does not fit is
/// left out, and why is in the second list.
pub fn fit_all(
    library: &[(String, KitFile)],
    ids: &[String],
    model: &str,
    file: &mut VehicleFile,
) -> (Vec<Fitted>, Vec<String>) {
    let (mut fitted, mut refused) = (Vec::new(), Vec::new());
    let mut on: Vec<(&String, &KitFile)> = Vec::new();
    for id in ids {
        let Some((_, kit)) = library.iter().find(|(i, _)| i == id) else {
            refused.push(format!("{id}: no such kit"));
            continue;
        };
        let others: Vec<&KitFile> = on.iter().map(|(_, k)| *k).collect();
        if let Some(why) = misfit(kit, model, file, &others) {
            refused.push(format!("{id}: {why}"));
            continue;
        }
        on.push((id, kit));
    }
    // (the springs first, then the panels where it stands on them)
    for (_, kit) in &on {
        apply_springs(kit, file);
    }
    let mounts = Mounts::of(file);
    for (id, kit) in on {
        match apply(id, kit, &mounts, file) {
            Ok(f) => fitted.push(f),
            Err(e) => refused.push(format!("{id}: {e}")),
        }
    }
    (fitted, refused)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// Every kit loads, and fitted to every vehicle file it fits, the file's panels are still
    /// sound and nothing of a kit stands in its own wheels' sweeps where they stand on panels.
    #[test]
    fn every_kit_fits_what_it_says_it_fits() {
        let (kits, errors) = library(&root());
        assert!(errors.is_empty(), "{errors:#?}");
        assert!(!kits.is_empty());
        let mut models: Vec<_> = std::fs::read_dir(root().join("vehicles"))
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect();
        models.sort();
        let mut fitted = 0;
        for (id, kit) in &kits {
            let mut on = Vec::new();
            for path in &models {
                let model = path.file_stem().unwrap().to_string_lossy().into_owned();
                let mut file = crate::vehicle::load(path).unwrap();
                if misfit(kit, &model, &file, &[]).is_some() {
                    continue;
                }
                apply_springs(kit, &mut file);
                let m = Mounts::of(&file);
                let f = apply(id, kit, &m, &mut file).unwrap();
                let p = panel_problems(&file.panels);
                assert!(p.is_empty(), "{id} on {model}: {p:?}");
                if file.wheels.over_panels {
                    assert!(file.panels_in_sweeps().is_empty(), "{id} on {model}");
                }
                assert!(f.scale >= SCALE_LEAST && f.scale <= SCALE_MOST);
                on.push(model);
                fitted += 1;
            }
            println!("{id} ({}) fits {}: {on:?}", kit.name, on.len());
        }
        assert!(fitted > 0);
    }

    /// Fitting a kit adds its panels and their mass, and nothing else of the file moves.
    #[test]
    fn a_kit_adds_its_panels_at_the_end() {
        let (kits, _) = library(&root());
        let (id, plow) = kits.iter().find(|(i, _)| i == "plow").unwrap();
        let path = root().join("vehicles/sedan.toml");
        let mut file = crate::vehicle::load(&path).unwrap();
        let before: Vec<String> = file.panels.iter().map(|p| p.id.clone()).collect();
        let (fitted, refused) = fit_all(&kits, &[id.clone()], "sedan", &mut file);
        assert!(refused.is_empty(), "{refused:?}");
        assert_eq!(fitted.len(), 1);
        let ids: Vec<String> = file.panels.iter().map(|p| p.id.clone()).collect();
        assert_eq!(ids[..before.len()], before[..]);
        assert_eq!(ids.len(), before.len() + plow.panels.len());
        // (the dually has its own plow)
        let mut dually = crate::vehicle::load(&root().join("vehicles/dually.toml")).unwrap();
        let (_, refused) = fit_all(&kits, &[id.clone()], "dually", &mut dually);
        assert_eq!(refused.len(), 1, "{refused:?}");
    }
}
