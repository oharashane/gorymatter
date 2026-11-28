//! The lab's tour (D-210): each car, creature and prop made on its own, as the game makes it, and
//! written as the page draws it, so the wiki can show it turning with no server behind it.
//!
//!     target/release/play --tour demo/wiki
//!
//! The things are named in the tour pages' own heads (`demo/wiki/tour/*.tour`, a line `model: KIND
//! NAME`): `vehicle sedan`, `beam jeep3`, `zombie city-zombie`, `spider`, `robot trooper`, `dog`,
//! `bat`. Every free prop of the spawn list comes too. Each is made on a floor of its own far east
//! of the town, left a moment to settle on its springs or feet, and written as
//! `tour-<page>.json` (props `tour-prop-<file>.json`): its objects exactly as a welcome carries
//! them (`Game::obj_json`), each object's pose as a full snapshot sends it, and the meshes they
//! draw with (`Game::meshes_json`), its place taken off so it stands at the origin on the floor.
//! The game page draws such a file with its own `addObj` when it is opened as `/?tour=<url>`.
//! `tour-props.json` lists the props made. Nothing here runs while the game serves.

use super::*;

/// The tour's floor: far east of the town, its top at 0.
const FLOOR: Vec3 = Vec3::new(1000.0, 0.0, -600.0);
/// Its half size, and the spacing of the things on it.
const FLOOR_HALF: f32 = 450.0;
const SPACING: f32 = 55.0;
/// How long each thing settles before its picture is taken (s).
const SETTLE: f32 = 0.75;
/// How far from where it was made an object new since may be and be the thing's (m).
const REACH: f32 = 30.0;

/// One thing to make: the page it is for (the file's name), and what it is.
struct Want {
    page: String,
    kind: String,
    name: String,
    /// A zombie's parts cut off before its picture (`!thigh_l`): a crawler.
    cut: Vec<String>,
}

/// What the tour pages ask for, from their heads.
fn wanted(dir: &Path) -> Vec<Want> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir.join("tour")) else {
        return out;
    };
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "tour"))
        .collect();
    files.sort();
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else {
            continue;
        };
        let page = f
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        for line in text.lines() {
            if line.trim().is_empty() {
                break;
            }
            if let Some(v) = line.strip_prefix("model:") {
                let mut w = v.split_whitespace();
                let kind = w.next().unwrap_or("").to_string();
                let mut name = String::new();
                let mut cut = Vec::new();
                for x in w {
                    match x.strip_prefix('!') {
                        Some(c) => cut.push(c.to_string()),
                        None if name.is_empty() => name = x.to_string(),
                        None => {}
                    }
                }
                out.push(Want {
                    page: page.clone(),
                    kind,
                    name,
                    cut,
                });
            }
        }
    }
    out
}

/// Every object's pose as a full snapshot carries it.
fn poses(g: &mut Game) -> HashMap<usize, (Vec3, Quat)> {
    let snap = g.snapshot(true);
    let mut out = HashMap::new();
    let f = |b: &[u8], at: usize| f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    if snap.len() < 6 {
        return out;
    }
    let n = u16::from_le_bytes([snap[4], snap[5]]) as usize;
    let mut at = 6;
    for _ in 0..n {
        if at + 30 > snap.len() {
            break;
        }
        let id = u16::from_le_bytes([snap[at], snap[at + 1]]) as usize;
        let v: Vec<f32> = (0..7).map(|k| f(&snap, at + 2 + 4 * k)).collect();
        out.insert(
            id,
            (
                Vec3::new(v[0], v[1], v[2]),
                Quat::from_xyzw(v[3], v[4], v[5], v[6]),
            ),
        );
        at += 30;
    }
    out
}

fn alive(g: &Game) -> HashSet<usize> {
    (0..g.objs.len()).filter(|&i| g.objs[i].alive).collect()
}

/// Every number to a tenth of a millimetre (or less, as a colour is), so a mesh's file is not twice
/// its size in digits nobody draws.
fn rounded(v: Value) -> Value {
    match v {
        Value::Number(n) if n.is_f64() => {
            let x = n.as_f64().unwrap_or(0.0);
            let r = (x * 10000.0).round() / 10000.0;
            json!(if r == r.trunc() && r.abs() < 1e15 {
                json!(r as i64)
            } else {
                json!(r)
            })
        }
        Value::Array(a) => Value::Array(a.into_iter().map(rounded).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, rounded(v))).collect()),
        other => other,
    }
}

/// Makes the thing at `at` (on the floor, facing +z); an error says why not.
fn make(g: &mut Game, w: &Want, at: Vec3) -> Result<(), Box<dyn std::error::Error>> {
    match w.kind.as_str() {
        "vehicle" => {
            let file = vehicle::model_path(&w.name);
            if !repo_root().join(&file).exists() {
                return Err(format!("no vehicle file {file}").into());
            }
            let name: &'static str = Box::leak(w.name.clone().into_boxed_str());
            g.spawn_group(name, at, 0.0)?;
        }
        "beam" => {
            let name = beamcar::BEAM_MODELS
                .iter()
                .find(|m| **m == w.name)
                .ok_or("no such beam car")?;
            g.spawn_beam(name, at, 0.0);
        }
        "zombie" => {
            let kind = g.kit_for(&repo_root(), &w.name)?;
            g.spawn_zombie_of(kind, at + Vec3::Y * 0.05, 0.0)?;
            // (a crawler: the city zombie with what it lost cut off, as the game cuts it)
            let z = g.zombies.len() - 1;
            for c in &w.cut {
                let part = h::PARTS
                    .iter()
                    .position(|p| p.name == c.as_str())
                    .ok_or("no such part")?;
                g.cut_zombie(z, part)?;
            }
        }
        "spider" => g.spawn_spider(at + Vec3::Y * 0.05, 0.0)?,
        "robot" => {
            let kind = trooper::Kind::named(&w.name).ok_or("no such robot")?;
            let style = lab::march::Style::ALL[0];
            g.spawn_trooper_as(at, 0.0, style, kind)?;
        }
        "dog" => {
            g.spawn_dog(at, 0.0)?;
        }
        "bat" => {
            let o = g.add_obj(None, None, bats::vis(false));
            g.objs[o].fixed = Some((at + Vec3::Y * 1.2, Quat::IDENTITY));
        }
        "thing" => {
            let file = things().get(&w.name)?;
            let built = file.build(&[])?;
            let low = built
                .iter()
                .map(|b| {
                    let m = glam::Mat3::from_quat(b.rot);
                    b.centre.y
                        - (m.x_axis.y.abs() * b.half.x
                            + m.y_axis.y.abs() * b.half.y
                            + m.z_axis.y.abs() * b.half.z)
                })
                .fold(f32::MAX, f32::min);
            g.spawn_loose(
                &w.name,
                at + Vec3::Y * (0.02 - low),
                Quat::IDENTITY,
                &[],
                true,
            )?;
        }
        other => return Err(format!("no kind {other:?}").into()),
    }
    Ok(())
}

/// Makes every thing the tour asks for and writes its file into `dir` (the wiki's folder).
pub(crate) fn capture(dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let root = repo_root();
    let mut wants = wanted(dir);
    // (every free prop of the spawn list, D-177)
    let mut g = Game::new(1987, &root)?;
    let props: Vec<(String, String)> = g
        .spells
        .list
        .iter()
        .filter(|s| s.kind == spells::Kind::Thing)
        .map(|s| (s.file.to_string(), s.name.clone()))
        .collect();
    for (file, _) in &props {
        wants.push(Want {
            page: format!("prop-{file}"),
            kind: "thing".into(),
            name: file.clone(),
            cut: Vec::new(),
        });
    }
    g.world.create_body(
        &Shape::new_box(oxijolt::Vec3::new(FLOOR_HALF, 1.0, FLOOR_HALF))?,
        &BodySettings::new_static()
            .position(RVec3::new(FLOOR.x, -1.0, FLOOR.z))
            .friction(0.9),
    )?;
    g.step();
    let per_row = ((FLOOR_HALF * 2.0 - SPACING) / SPACING).floor() as usize;
    let meshes = g.meshes_json(0);
    let (mut made, mut failed) = (0, 0);
    let mut props_made = Vec::new();
    for (i, w) in wants.iter().enumerate() {
        let at = FLOOR
            + Vec3::new(
                -FLOOR_HALF + SPACING * (1 + i % per_row) as f32,
                0.0,
                -FLOOR_HALF + SPACING * (1 + i / per_row) as f32,
            );
        let before = alive(&g);
        if let Err(e) = make(&mut g, w, at) {
            eprintln!("tour: {} ({} {}): not made: {e}", w.page, w.kind, w.name);
            failed += 1;
            continue;
        }
        for _ in 0..(SETTLE / DT).round() as usize {
            g.step();
        }
        let now = poses(&mut g);
        let mine: Vec<usize> = alive(&g)
            .difference(&before)
            .copied()
            .filter(|i| {
                now.get(i).is_some_and(|(p, _)| {
                    p.is_finite() && p.with_y(0.0).distance(at.with_y(0.0)) < REACH
                })
            })
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        if mine.is_empty() {
            eprintln!("tour: {}: nothing new was made", w.page);
            failed += 1;
            continue;
        }
        // (the meshes its objects draw with, by their index in the welcome's table)
        let meshes = if g.meshes_json(0).len() != meshes.len() {
            g.meshes_json(0)
        } else {
            meshes.clone()
        };
        let mut used = serde_json::Map::new();
        let mut objs = Vec::new();
        for &o in &mine {
            let mut v = g.obj_json(o);
            for p in v["parts"].as_array().cloned().unwrap_or_default() {
                if p["k"] == "mesh"
                    && let Some(m) = p["d"][0].as_f64()
                {
                    let m = m as usize;
                    if let Some(def) = meshes.get(m) {
                        used.insert(m.to_string(), def.clone());
                    }
                }
            }
            let (p, q) = now[&o];
            let p = p - at;
            v["p"] = json!([p.x, p.y, p.z]);
            v["q"] = json!([q.x, q.y, q.z, q.w]);
            objs.push(v);
        }
        let out = json!({
            "page": w.page,
            "what": format!("{} {}", w.kind, w.name).trim().to_string(),
            "made_by": "target/release/play --tour",
            "settled": SETTLE,
            "objs": objs,
            "meshes": used,
        });
        let path = dir.join(format!("tour-{}.json", w.page));
        std::fs::write(&path, rounded(out).to_string())?;
        if let Some(f) = w.page.strip_prefix("prop-") {
            let name = props
                .iter()
                .find(|(n, _)| n == f)
                .map(|(_, n)| n.clone())
                .unwrap_or_default();
            props_made.push(json!({"id": w.page, "file": f, "name": name}));
        }
        made += 1;
    }
    std::fs::write(
        dir.join("tour-props.json"),
        json!({"props": props_made}).to_string(),
    )?;
    println!("tour: {made} made, {failed} not, into {}", dir.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tour's files (D-210): a car and a spider asked for by two pages' heads come out as the
    /// page draws them, their objects round the origin on the floor, and the props with them.
    #[test]
    fn the_tour_makes_what_its_pages_ask_for() {
        let dir = std::env::temp_dir().join(format!("play-tour-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("tour")).unwrap();
        std::fs::write(
            dir.join("tour/car.tour"),
            "title: a car\nmodel: vehicle sedan\n\nWords.\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("tour/legs.tour"),
            "title: legs\nmodel: spider\n\nWords.\n",
        )
        .unwrap();
        capture(&dir).expect("the tour is made");
        for (page, most) in [("car", 30), ("legs", 10)] {
            let v: Value = serde_json::from_str(
                &std::fs::read_to_string(dir.join(format!("tour-{page}.json"))).expect("its file"),
            )
            .expect("its json");
            let objs = v["objs"].as_array().expect("objects");
            assert!(objs.len() >= most, "{page}: {} objects", objs.len());
            for o in objs {
                let p: Vec<f64> = o["p"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_f64().unwrap())
                    .collect();
                assert!(
                    p[0].abs() < 10.0 && p[2].abs() < 10.0 && p[1] > -0.5 && p[1] < 5.0,
                    "{page}: {p:?}"
                );
                assert!(!o["parts"].as_array().unwrap().is_empty());
            }
        }
        let props: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("tour-props.json")).unwrap())
                .unwrap();
        assert!(props["props"].as_array().is_some_and(|a| !a.is_empty()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
