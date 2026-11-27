//! Every drivable car's lamps (D-64): its headlamps and tail lamps as the page is sent them,
//! that they are the ones the page lights while that car is driven, and that the page's
//! headlight spots (`HEADLIGHTS` in index.html, each in its car's frame) sit at its headlamps.

use super::*;

/// The page's `HEADLIGHTS`: each model's spots, in the frame of the object the page poses it
/// by (a Jolt car's chassis, a beam car's frame).
fn page_spots() -> HashMap<String, Vec<Vec3>> {
    let page = include_str!("../../web/index.html");
    let line = page
        .lines()
        .find_map(|l| l.strip_prefix("const HEADLIGHTS = "))
        .expect("the page's HEADLIGHTS");
    // (its keys bare, as JavaScript allows: quoted, it is JSON)
    let mut json = String::new();
    let mut word = String::new();
    for ch in line.trim_end_matches(';').chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            word.push(ch);
            continue;
        }
        if !word.is_empty() {
            let key = ch == ':' && word.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
            json += &if key {
                format!("\"{word}\"")
            } else {
                word.clone()
            };
            word.clear();
        }
        json.push(ch);
    }
    let mut spots: HashMap<String, Vec<[f32; 3]>> = serde_json::from_str(&json).expect("JSON");
    // (and one given on a line of its own, `HEADLIGHTS.model = [...];`: the e-bike's, D-119)
    for l in page.lines() {
        if let Some((model, rest)) = l
            .strip_prefix("HEADLIGHTS.")
            .and_then(|r| r.split_once(" = "))
        {
            let v = rest.split(';').next().unwrap_or("");
            spots.insert(model.to_string(), serde_json::from_str(v).expect("JSON"));
        }
    }
    spots
        .into_iter()
        .map(|(k, v)| (k, v.into_iter().map(Vec3::from).collect()))
        .collect()
}

/// A lamp: which kind, its middle and turn in the car's frame, its half sizes.
struct Lamp {
    kind: String,
    at: Vec3,
    rot: Quat,
    half: Vec3,
}

impl Lamp {
    /// How far `p` (in the car's frame) is from the lamp's outside, m (0 within it).
    fn off(&self, p: Vec3) -> f32 {
        let q = self.rot.inverse() * (p - self.at);
        (q.abs() - self.half).max(Vec3::ZERO).length()
    }
}

/// Every lamp of the car the page knows as vehicle `veh` (its slot, or the Jolt cars' count
/// plus a beam car's index), in the frame of its pose on the page; and whether each is lit
/// by the page's rule while that vehicle is driven (a Jolt car's: tagged with `veh`; a beam
/// car's: on the object the page poses the car by).
/// Whether every lamp of Jolt vehicle `veh` is tagged to light while vehicle `by` is driven.
fn lamps_lit_by(g: &Game, veh: usize, by: usize) -> bool {
    g.vehs[veh].objs.iter().all(|&o| {
        g.objs[o]
            .parts
            .iter()
            .filter(|p| p.colour["lamp"].as_str().is_some())
            .all(|p| p.colour["veh"].as_u64() == Some(by as u64))
    })
}

fn lamps_of(g: &Game, veh: usize) -> (Vec<Lamp>, bool) {
    let mut out = Vec::new();
    let mut lit = true;
    if veh < g.vehs.len() {
        let v = &g.vehs[veh];
        let (cp, cr) = pose(&g.world, v.built.chassis).expect("its chassis");
        for &o in &v.objs {
            let Some(b) = g.objs[o].body else { continue };
            let Some((p, r)) = pose(&g.world, b) else {
                continue;
            };
            for part in &g.objs[o].parts {
                let Some(kind) = part.colour["lamp"].as_str() else {
                    continue;
                };
                lit &= part.colour["veh"].as_u64() == Some(veh as u64);
                let half = match part.kind {
                    // (a cylinder along its y: its half length, its radius)
                    "cyl" => Vec3::new(part.dims[1], part.dims[0], part.dims[1]),
                    _ => Vec3::from(part.dims),
                };
                out.push(Lamp {
                    kind: kind.to_string(),
                    at: cr.inverse() * (p + r * part.at - cp),
                    rot: cr.inverse() * r * part.rot,
                    half,
                });
            }
        }
    } else {
        let c = &g.beams[veh - g.vehs.len()];
        let pts = c.body.drawn_points();
        for (i, part) in g.objs[c.obj].parts.iter().enumerate() {
            let Some(kind) = part.colour["lamp"].as_str() else {
                continue;
            };
            // (what the page draws it over: as many points as each snapshot sends)
            assert_eq!(part.dims[0] as usize, pts.len(), "part {i}'s points");
            lit &= part.colour.get("veh").is_none();
            let idx: Vec<u32> = serde_json::from_value(part.colour["idx"].clone()).unwrap();
            // each lamp one side of the middle
            for s in [1.0f32, -1.0] {
                let side: Vec<Vec3> = idx
                    .iter()
                    .map(|&k| pts[k as usize])
                    .filter(|p| p.x * s > 0.0)
                    .collect();
                let lo = side.iter().copied().fold(Vec3::MAX, Vec3::min);
                let hi = side.iter().copied().fold(Vec3::MIN, Vec3::max);
                out.push(Lamp {
                    kind: kind.to_string(),
                    at: (lo + hi) * 0.5,
                    rot: Quat::IDENTITY,
                    half: (hi - lo) * 0.5,
                });
            }
        }
    }
    (out, lit)
}

/// Every car on the lot (a Jolt car or a beam car): headlamps and tail lamps drawn, lit by
/// the page while it is driven, and each of the page's spots for its model within 0.1 m of
/// one of its headlamps.
#[test]
fn every_car_has_its_lamps_and_its_spots_at_them() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, _rx) = mpsc::channel();
    g.join(tx);
    for _ in 0..60 {
        g.step();
    }
    let spots = page_spots();
    let (mut seen, mut wrong) = (Vec::new(), Vec::new());
    let cars: Vec<(usize, &'static str)> = g
        .vehs
        .iter()
        .map(|v| v.model)
        .chain(g.beams.iter().map(|c| c.model))
        .enumerate()
        .collect();
    for (veh, model) in cars {
        if seen.contains(&model) {
            continue;
        }
        seen.push(model);
        let (lamps, lit) = lamps_of(&g, veh);
        // (the stretch limo's back half's lamps are lit while its front half is driven, its slot
        // before, D-155; its tail lamps are on its back half)
        let lit = lit || (model == crate::limo::REAR && lamps_lit_by(&g, veh, veh - 1));
        let tails = if model == crate::limo::FRONT {
            lamps_of(&g, veh + 1)
                .0
                .iter()
                .filter(|l| l.kind == "tail")
                .count()
        } else {
            lamps.iter().filter(|l| l.kind == "tail").count()
        };
        let heads: Vec<&Lamp> = lamps.iter().filter(|l| l.kind == "head").collect();
        // (the page's spots times the size the car was made at, as it places them, carscale)
        let k = g.vehs.get(veh).map_or(1.0, |v| v.file.made_at());
        let offs: Vec<f32> = spots
            .get(model)
            .map(|s| {
                s.iter()
                    .map(|&p| heads.iter().map(|l| l.off(p * k)).fold(f32::MAX, f32::min))
                    .collect()
            })
            .unwrap_or_default();
        let offs_s: Vec<String> = offs.iter().map(|d| format!("{d:.3}")).collect();
        println!(
            "LAMPS | {model} | {} head | {tails} tail | lit when driven {lit} | spots {} m from a headlamp",
            heads.len(),
            if offs.is_empty() {
                "none".to_string()
            } else {
                offs_s.join(", ")
            }
        );
        // (the 18-wheeler's trailer, D-112: tail and marker lamps, no headlamps to light; nor the
        // stretch limo's back half, D-155)
        let trailer = model == "trailer" || model == crate::limo::REAR;
        if (heads.is_empty() && !trailer) || tails == 0 {
            wrong.push(format!("{model}: lamps missing"));
        }
        if !lit {
            wrong.push(format!("{model}: its lamps not lit while it is driven"));
        }
        if !trailer && (offs.is_empty() || offs.iter().any(|&d| d >= 0.1)) {
            wrong.push(format!("{model}: a spot off its headlamps, or none"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    for m in [
        "jeep",
        "jeep2",
        "jeep3",
        "jeep4",
        "sedan",
        "police",
        "motorbike",
        "dually",
        "cyber",
        "semi",
        "trailer",
        "muscle",
        "trackcar",
        // (D-117)
        "saloon",
        "rally",
    ] {
        assert!(seen.contains(&m), "no {m} on the lot");
    }
}

/// Driving each beam jeep: the vehicle the page is told it drives is posed by the object its
/// lamps are on (so the page lights them), and the snapshot sends as many points as they are
/// drawn over.
#[test]
fn a_driven_beam_jeep_lights_its_own_lamps() {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, _rx) = mpsc::channel();
    g.join(tx);
    // (after the first step, which makes the muscle car and the track car, D-110: the page's
    // vehicles are the Jolt cars, then the beam cars)
    g.step();
    let welcome: Value = serde_json::from_str(&g.welcome(0)).expect("JSON");
    for model in ["jeep3", "jeep4"] {
        let c = g
            .beams
            .iter()
            .position(|b| b.model == model)
            .expect("a beam jeep");
        g.enter_beam_running(0, c);
        for _ in 0..10 {
            g.step();
        }
        let veh = match g.players[0].mode {
            Mode::Beam { car } => g.vehs.len() + car,
            _ => panic!("not in the {model}"),
        };
        let posed_by = welcome["vehicles"][veh]["chassis"]
            .as_u64()
            .expect("its object");
        let obj = g.beams[c].obj;
        let mut lamps: Vec<&str> = g.objs[obj]
            .parts
            .iter()
            .filter_map(|p| p.colour["lamp"].as_str())
            .collect();
        lamps.sort();
        let sent = g.beams[c].body.drawn_points().len();
        println!(
            "LAMPS {model} driven: the page's vehicle {veh} ({}), posed by object {posed_by}; the lamps {lamps:?} on object {obj}; {sent} points sent",
            welcome["vehicles"][veh]["model"]
        );
        assert_eq!(welcome["vehicles"][veh]["model"], json!(model));
        assert_eq!(posed_by, obj as u64);
        assert_eq!(lamps, ["head", "tail"]);
        g.exit_beam(0);
        for _ in 0..10 {
            g.step();
        }
    }
}
