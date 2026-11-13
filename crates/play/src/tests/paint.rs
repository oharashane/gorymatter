//! D-156: paint that shows, and the pit garage's cars standing ready.
//!
//! The owner, 2026-11-11: "let's also make sure the color changes are working (it felt like the 18
//! wheeler and track car and maybe the rally car and maybe others mostly kept a standard color, not
//! new ones". Every vehicle (every file in `vehicles/` and the beam jeeps) made in a paint none of
//! them comes in, and what the page is sent for it read back: each panel in its body's colour
//! carries the paint, and no part anywhere is left in the colour it comes in.
//!
//! "let's have a few more prebuilt options available in the pit garage - 2 track cars, 2
//! motorcycles, 2 rally cars ... red and blue each, if someone takes them the new ones are orange
//! and green, then back to red and blue, alternating": `ready_cars_stand_and_come_back_in_turn`.

use super::*;

/// A paint no vehicle comes in: a bright cyan-green.
const PAINT: &str = "#14e0a8";

/// A game with one player, stepped once (the town's last vehicles and the pit garage's ready cars
/// are made at the first step), and a floor 3 km long at x 1000 to take things to.
fn game() -> Game {
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let (tx, rx) = mpsc::channel();
    std::mem::forget(rx);
    g.join(tx);
    g.world
        .create_body(
            &Shape::new_box(oxijolt::Vec3::new(60.0, 1.0, 1500.0)).unwrap(),
            &BodySettings::new_static()
                .position(RVec3::new(1000.0, -1.0, 0.0))
                .friction(0.9),
        )
        .unwrap();
    g.step();
    g
}

/// The colour names a model's body is in, in its file: what a paint goes on (the panels the page
/// draws in them; glass, tyres, chrome, lamps and black trim keep theirs).
fn body_colours(model: &str) -> &'static [&'static str] {
    match model {
        // (the 18-wheeler's cab is navy; the hatch yellow; the tuk tuk and the e-bike teal; the
        // school bus yellow)
        "semi" => &["navy"],
        "hatch" | "bus" => &["yellow"],
        "tuktuk" | "ebike" => &["teal"],
        // (its box and its skirts)
        "trailer" => &["concrete"],
        _ => &["maroon", "olive"],
    }
}

/// Whether a drawn colour is the paint.
fn is_paint(c: &Value) -> bool {
    c["hex"]
        .as_str()
        .is_some_and(|h| h.eq_ignore_ascii_case(PAINT))
}

/// What one vehicle made in `PAINT` is drawn with: its parts in the paint, its body's panels not
/// in it (id, file colour, drawn colour), and its parts still in the colour it comes in.
struct Seen {
    painted: usize,
    missed: Vec<String>,
    stock: Vec<String>,
}

fn seen(g: &Game, slot: usize) -> Seen {
    let v = &g.vehs[slot];
    let model = v.model;
    // (the colour it comes in, whatever it is: a hex, or a colour slot's name)
    // (the e-bike comes in no paint: its pearl frame and its teal guard, D-151)
    let stock: Vec<String> = crate::fastcars::paint_of(model)
        .or_else(|| crate::retro::paint(model))
        .or_else(|| (model == "bus").then(|| crate::bus::YELLOW.to_string()))
        .into_iter()
        .chain(
            (model == "ebike")
                .then(|| [crate::retro::PEARL, crate::ebike::BIKE_TEAL].map(String::from))
                .into_iter()
                .flatten(),
        )
        .collect();
    let in_stock = |c: &Value| {
        stock.iter().any(|s| {
            if s.starts_with('#') {
                c["hex"].as_str().is_some_and(|h| h.eq_ignore_ascii_case(s))
            } else {
                c["s"].as_str() == Some(s.as_str())
            }
        })
    };
    let mut out = Seen {
        painted: 0,
        missed: Vec::new(),
        stock: Vec::new(),
    };
    for &o in &v.objs {
        let parts = &g.objs[o].parts;
        out.painted += parts.iter().filter(|p| is_paint(&p.colour)).count();
        let name = g.objs[o].body.and_then(|b| {
            if b == v.built.chassis {
                Some("chassis".to_string())
            } else {
                v.built
                    .panels
                    .iter()
                    .find(|p| p.body == b)
                    .map(|p| p.id.clone())
            }
        });
        for (k, p) in parts.iter().enumerate() {
            if in_stock(&p.colour) {
                out.stock
                    .push(format!("{}#{k}", name.as_deref().unwrap_or("wheel")));
            }
        }
        // its body's panels (and the trailer's box, its chassis)
        let Some(name) = name else { continue };
        let file_colour = if name == "chassis" {
            v.file.chassis.colour.clone()
        } else {
            v.file
                .panels
                .iter()
                .find(|q| q.id == name)
                .map(|q| q.colour.clone())
                .unwrap_or_default()
        };
        let c = &parts[0].colour;
        let deliberate = c["hidden"] == true
            || c.get("glass").is_some()
            || c.get("lamp").is_some()
            // (a second tone on purpose: the police car's white, the lowrider's top and chrome, the
            // limo's chrome,
            // the restyled cars' bands, the e-bike's battery and the dually's plow)
            || c["s"] == "copwhite"
            || crate::lowrider::colour(model, &name).is_some()
            // (the stretch limo's chrome, its grille and the dark band at its break, D-155)
            || crate::limo::colour(model, &name).is_some()
            || crate::retro::colour(model, &name).is_some_and(|t| t[crate::retro::BODY] != true)
            || (model == "dually" && name.starts_with("plow"));
        // (the trailer's box is its chassis; the motorbike's frame is hidden in its fairings, D-151)
        let body = if name == "chassis" {
            model == "trailer"
        } else {
            body_colours(model).contains(&file_colour.as_str())
        };
        if body && !deliberate && !is_paint(c) {
            out.missed.push(format!("{name} ({file_colour}: {c})"));
        }
    }
    out
}

/// Every model the game has in `vehicles/` (the trailer comes with the 18-wheeler).
fn models() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = std::fs::read_dir(repo_root().join("vehicles"))
        .expect("the vehicles")
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.strip_suffix(".toml").map(|m| m.to_string())
        })
        .filter(|m| m != "trailer")
        .map(|m| &*Box::leak(m.into_boxed_str()))
        .collect();
    v.sort();
    v
}

/// Each vehicle made in a paint none comes in, as the dealership's and the pit garage's terminals
/// make one and the auto shop paints one: its body's panels in the paint, nothing left in the
/// colour it comes in, the 18-wheeler's trailer with it; the beam jeeps' bodies too.
#[test]
fn every_vehicle_takes_its_paint() {
    let mut g = game();
    let mut fails = Vec::new();
    for (n, model) in models().into_iter().enumerate() {
        let at = Vec3::new(1000.0, 0.0, -1400.0 + 40.0 * n as f32);
        let slots: Vec<usize> = if model == "semi" {
            let (t, r) = g
                .spawn_rig_painted(at, 0.0, Some(PAINT.into()))
                .expect("a rig");
            vec![t, r]
        } else {
            let mut file =
                vehicle::load(&repo_root().join(vehicle::model_path(model))).expect("its file");
            tune(&mut file);
            let slot = g.vehs.len();
            vec![
                g.spawn_vehicle(
                    model,
                    file,
                    slot as u32 + 1,
                    at,
                    0.0,
                    false,
                    Some(PAINT.into()),
                )
                .expect("made"),
            ]
        };
        for s in slots {
            let m = g.vehs[s].model;
            let r = seen(&g, s);
            println!(
                "PAINT {m}: {} parts in the paint; body panels not: {:?}; still in its own colour: {:?}",
                r.painted, r.missed, r.stock
            );
            if r.painted == 0 || !r.missed.is_empty() || !r.stock.is_empty() {
                fails.push(m);
            }
        }
    }
    for model in crate::beamcar::BEAM_MODELS {
        let car = g.spawn_beam_painted(model, Vec3::new(1040.0, 0.5, 0.0), 0.0, Some(PAINT.into()));
        let parts = &g.objs[g.beams[car].obj].parts;
        let painted = parts.iter().filter(|p| is_paint(&p.colour)).count();
        let olive = parts
            .iter()
            .filter(|p| p.colour["p"] == vehicle::colour("olive"))
            .count();
        println!("PAINT {model}: {painted} drawn parts in the paint, {olive} still olive");
        if painted == 0 || olive > 0 {
            fails.push(model);
        }
    }
    assert!(fails.is_empty(), "not in the paint: {fails:?}");
}

/// Player 0 set on their feet at `at` (the floor under it), still.
fn stand_at(g: &mut Game, at: Vec3) {
    let floor = g.floor_at(at.x, at.z, at.y + 2.0);
    let cid = g.players[0].character.unwrap();
    g.world
        .character_mut(cid)
        .unwrap()
        .set_position(v3(at.with_y(floor + 0.05)))
        .unwrap();
    g.step();
}

/// How many of vehicle `slot`'s drawn parts are in `hex`.
fn parts_in(g: &Game, slot: usize, hex: &str) -> usize {
    g.vehs[slot]
        .objs
        .iter()
        .flat_map(|&o| g.objs[o].parts.iter())
        .filter(|p| {
            p.colour["hex"]
                .as_str()
                .is_some_and(|h| h.eq_ignore_ascii_case(hex))
        })
        .count()
}

/// The pit garage's terminal builds the 18-wheeler in the paint picked, its trailer too, and the
/// dealership's a beam jeep in it (both came in their own colours whatever was picked); the auto
/// shop's repaint of a coupled rig paints both and leaves them coupled.
#[test]
fn the_terminals_paint_the_rig_and_the_beam_jeeps() {
    let mut g = game();
    let id = g.players[0].id;
    let order = |model: &str, paint: &str| shop::Order {
        order: "build".into(),
        model: Some(model.into()),
        paint: Some(paint.into()),
    };
    // the pit garage's terminal: the 18-wheeler in red
    let pits = g.city.pits.clone().expect("the pits");
    stand_at(&mut g, Vec3::from(pits.kiosk) + Vec3::new(0.0, 0.0, 1.0));
    g.order(id, order("semi", crate::ready::RED));
    for _ in 0..60 {
        g.step();
    }
    let (t, r) = g.pit_rig.expect("a rig built");
    let (rt, rr) = (
        parts_in(&g, t, crate::ready::RED),
        parts_in(&g, r, crate::ready::RED),
    );
    let coupled = g.coupled(t) == Some((t, r));
    println!("PAINT the pits' rig: tractor {rt} parts red, trailer {rr}, coupled {coupled}");
    assert!(rt >= 10 && rr >= 3 && coupled);
    // the auto shop's repaint of it (as `order("paint")` does once it stands in a bay)
    g.rebuild_vehicle(t, Some(crate::ready::GREEN.into()))
        .expect("painted");
    for _ in 0..30 {
        g.step();
    }
    let (gt, gr) = (
        parts_in(&g, t, crate::ready::GREEN),
        parts_in(&g, r, crate::ready::GREEN),
    );
    let coupled = g.coupled(t) == Some((t, r));
    println!("PAINT the rig repainted green: tractor {gt} parts, trailer {gr}, coupled {coupled}");
    assert!(gt == rt && gr == rr && coupled);
    // the dealership's: a v3 jeep in blue, then another order of one in orange made again
    let dealer = g.city.dealer.clone().expect("a dealership");
    stand_at(&mut g, Vec3::from(dealer.kiosk) + Vec3::new(0.0, 0.0, -1.0));
    for (k, paint) in [crate::ready::BLUE, crate::ready::ORANGE]
        .iter()
        .enumerate()
    {
        // (a player's orders are worked one a second, D-159)
        if k > 0 {
            for _ in 0..shop::ORDER_GAP {
                g.step();
            }
        }
        g.order(id, order("jeep3", paint));
        g.step();
        let car = g.built_beams.last().expect("built").0;
        let n = g.objs[g.beams[car].obj]
            .parts
            .iter()
            .filter(|p| p.colour["hex"] == *paint)
            .count();
        println!(
            "PAINT the dealership's jeep3, order {k}: beam car {car}, {n} drawn parts in {paint}"
        );
        assert!(n >= 1, "the v3 jeep not in {paint}");
    }
}

/// The pit garage's six ready cars: two motorbikes, two rally cars, two track cars, each pair red
/// and blue, standing in its west bay; one driven out of its spot comes again after
/// `ready::AFTER` s in the next colour (red, then orange), and the next time in the first again.
#[test]
fn ready_cars_stand_and_come_back_in_turn() {
    use crate::comeback::Kind;
    use crate::ready::{AFTER, BLUE, GREEN, ORANGE, RED};
    let mut g = game();
    let pits = g.city.pits.clone().expect("the pits");
    let bay = pits.garage[0];
    let homes: Vec<usize> = (0..g.comebacks.len())
        .filter(|&i| g.comebacks[i].kind == Kind::Ready)
        .collect();
    assert_eq!(homes.len(), 6, "six spots");
    for _ in 0..120 {
        g.step();
    }
    let mut seen_models = Vec::new();
    for &i in &homes {
        let s = g.comebacks[i].home[0];
        let v = &g.vehs[s];
        let (p, r) = pose(&g.world, v.built.chassis).unwrap();
        let inside = p.x > bay[0] && p.x < bay[2] && p.z > bay[1] && p.z < bay[3];
        println!(
            "READY {} in {:?} at ({:.2}, {:.2}, {:.2}), {:.2} m off its spot, up {:.3}, in the bay {inside}",
            v.model,
            v.paint,
            p.x,
            p.y,
            p.z,
            (p - g.comebacks[i].at).with_y(0.0).length(),
            (r * Vec3::Y).y
        );
        assert!(inside && (r * Vec3::Y).y > 0.95);
        assert!((p - g.comebacks[i].at).with_y(0.0).length() < 0.3);
        seen_models.push((v.model, v.paint.clone().unwrap_or_default()));
    }
    let want = [
        ("motorbike", RED),
        ("motorbike", BLUE),
        ("rally", RED),
        ("rally", BLUE),
        ("trackcar", RED),
        ("trackcar", BLUE),
    ];
    for (m, p) in want {
        assert!(seen_models.contains(&(m, p.to_string())), "no {p} {m}");
    }
    // the red rally car driven out of the bay and north 15 m, its driver out and gone away
    let i = *homes
        .iter()
        .find(|&&i| {
            let s = g.comebacks[i].home[0];
            g.vehs[s].model == "rally" && g.vehs[s].paint.as_deref() == Some(RED)
        })
        .unwrap();
    let blue = *homes
        .iter()
        .find(|&&i| {
            let s = g.comebacks[i].home[0];
            g.vehs[s].model == "rally" && g.vehs[s].paint.as_deref() == Some(BLUE)
        })
        .unwrap();
    let blue_slot = g.comebacks[blue].home[0];
    let first = g.comebacks[i].home[0];
    let home = g.comebacks[i].at;
    g.enter_running(0, first).expect("in it");
    let made0 = g.comebacks[i].made;
    let off = |g: &Game| {
        (g.body_at(g.vehs[first].built.chassis) - home)
            .with_y(0.0)
            .length()
    };
    // (gently, out of the bay's front and on 8 m, then the brake: the fence under the deck's edge
    // stands 13 m before its spot)
    g.players[0].input.f = 0.5;
    let (mut ticks, mut away_at) = (0, None);
    while off(&g) < 8.0 && ticks < 900 {
        g.step();
        ticks += 1;
        if away_at.is_none() && off(&g) > crate::comeback::AWAY {
            away_at = Some(g.tick);
        }
    }
    g.players[0].input.f = 0.0;
    g.players[0].input.hb = true;
    for _ in 0..90 {
        g.step();
        if away_at.is_none() && off(&g) > crate::comeback::AWAY {
            away_at = Some(g.tick);
        }
    }
    let driven = off(&g);
    let away_at = away_at.expect("taken");
    println!(
        "READY the red rally car driven {driven:.1} m from its spot ({:.2} s to 8 m)",
        ticks as f32 * DT
    );
    assert!(driven > crate::comeback::AWAY);
    assert!(
        matches!(g.players[0].mode, Mode::Drive { .. }),
        "its driver still in it"
    );
    g.out_by_door(0);
    for _ in 0..30 {
        g.step();
    }
    // (its driver far off, so the rule's nearness keeps nothing back)
    stand_at(&mut g, Vec3::new(1000.0, 0.0, 0.0));
    while g.comebacks[i].made == made0 && g.tick < away_at + ((AFTER + 5.0) / DT) as u64 {
        g.step();
    }
    let waited = (g.tick - away_at) as f32 * DT;
    let second = g.comebacks[i].home[0];
    for _ in 0..120 {
        g.step();
    }
    let (p, r) = pose(&g.world, g.vehs[second].built.chassis).unwrap();
    println!(
        "READY a fresh {} in {:?} {waited:.1} s after, {:.2} m off its spot, up {:.3}; the first {} still standing {driven:.1} m off; the blue one {:?}",
        g.vehs[second].model,
        g.vehs[second].paint,
        (p - home).with_y(0.0).length(),
        (r * Vec3::Y).y,
        if g.standing(first) { "is" } else { "is not" },
        g.vehs[blue_slot].paint,
    );
    assert!(second != first && g.vehs[second].model == "rally");
    assert_eq!(g.vehs[second].paint.as_deref(), Some(ORANGE));
    assert!((p - home).with_y(0.0).length() < 0.3 && (r * Vec3::Y).y > 0.95);
    assert!(waited >= AFTER && waited <= AFTER + 1.0, "{waited} s");
    assert!(g.standing(first), "the one driven away kept");
    assert_eq!(g.vehs[blue_slot].paint.as_deref(), Some(BLUE));
    // the orange one taken too (set down 40 m away, nobody in it): the next is red again
    let at = home + Vec3::new(0.0, 0.0, 40.0);
    g.despawn_vehicle(second);
    let b = city::Bay {
        model: "rally",
        name: "rally",
        at: [at.x, 0.0, at.z],
        heading: 0.0,
        spot: [at.x, 0.0, at.z],
        lines: None,
    };
    g.lot_vehicle_painted(&b, second, Some(ORANGE.into()))
        .expect("set down");
    let made1 = g.comebacks[i].made;
    let from = g.tick;
    while g.comebacks[i].made == made1 && g.tick < from + ((AFTER + 5.0) / DT) as u64 {
        g.step();
    }
    let third = g.comebacks[i].home[0];
    println!(
        "READY then a fresh {} in {:?} {:.1} s after the orange one was taken",
        g.vehs[third].model,
        g.vehs[third].paint,
        (g.tick - from) as f32 * DT
    );
    assert_eq!(g.vehs[third].paint.as_deref(), Some(RED));
    // and the blue spot's next is green
    assert_eq!(
        g.comebacks[blue].paints,
        vec![BLUE.to_string(), GREEN.to_string()]
    );
}

/// "i don't like the custom color picker as a browser popup (only mac?) it needs to be inline or not
/// at all": no colour input anywhere on the page (a browser draws its own dialog for one), the
/// terminals' paints and your own colour picked on the page's inline picker, its strips taking a
/// pointer (mouse and touch alike) and no touch scrolling.
#[test]
fn no_colour_dialog_on_the_page() {
    let page =
        std::fs::read_to_string(repo_root().join("crates/play/web/index.html")).expect("the page");
    let lower = page.to_ascii_lowercase().replace(['"', '\''], "");
    for native in ["type=color", ".type = color", "showpicker", "eyedropper"] {
        assert!(!lower.contains(native), "the page has {native}");
    }
    assert_eq!(page.matches("function inlinePicker(").count(), 1);
    assert!(
        page.contains("inlinePicker($('shop-paints')"),
        "the terminals' paints"
    );
    assert!(
        page.contains("inlinePicker(colourPickEl"),
        "your own colour"
    );
    assert!(page.contains("'pointerdown'") && page.contains("touch-action:none"));
}

/// D-164 (the owner, 2026-11-12: "let's give the silver cybercab the same reflection treatment, and
/// allow gold and silver paint when getting cars directly from factory / and the full color picker
/// only from factory too otherwise just the presets"): a sedan made again in gold metal has every
/// painted part in the gold and marked metal, none left in the colour it comes in, and stays so made
/// again with no paint asked (a repair); the cyber truck's steel faces are brushed steel metal; the
/// factory's own console takes a colour of one's own and the metal paints, every terminal the
/// presets alone.
#[test]
fn metal_paints_go_on_as_metal_and_only_the_factory_takes_them() {
    let mut g = game();
    let slot = g
        .vehs
        .iter()
        .position(|v| v.model == "sedan")
        .expect("a sedan");
    let gold = crate::paint::metal("metal:gold").expect("gold").0;
    let count = |g: &Game, slot: usize| {
        let (mut metal, mut stock) = (0, 0);
        for &o in &g.vehs[slot].objs {
            for p in &g.objs[o].parts {
                if p.colour["hex"] == gold && p.colour["metal"] == "gold" {
                    metal += 1;
                }
                let c = &p.colour;
                if crate::paint::stock("sedan").iter().any(|s| {
                    c["hex"].as_str().is_some_and(|h| h.eq_ignore_ascii_case(s))
                        || c["s"].as_str() == Some(s.as_str())
                }) {
                    stock += 1;
                }
            }
        }
        (metal, stock)
    };
    g.rebuild_vehicle(slot, Some("metal:gold".into()))
        .expect("made in gold");
    g.step();
    let made = count(&g, slot);
    g.rebuild_vehicle(slot, None).expect("made again");
    g.step();
    let again = count(&g, slot);
    let kept = g.vehs[slot].paint.clone();
    let cyber = g
        .vehs
        .iter()
        .position(|v| v.model == "cyber")
        .expect("the cyber truck");
    let steel = g.vehs[cyber]
        .objs
        .iter()
        .flat_map(|&o| g.objs[o].parts.iter())
        .filter(|p| p.colour["s"] == crate::cyber::STEEL && p.colour["metal"] == "steel")
        .count();
    println!(
        "PAINT METAL: the sedan in gold metal {made:?} (metal parts, stock), made again {again:?}, its paint {kept:?}; the cyber truck's steel faces as metal {steel}"
    );
    assert!(made.0 >= 8 && made.1 == 0, "{made:?}");
    assert_eq!(again, made);
    assert_eq!(kept.as_deref(), Some("metal:gold"));
    assert!(steel >= 1);
    // (a bolt-on gun on a gold car keeps its own colours: the turret's olive drab, its gun's black)
    g.refit(slot, None, Some(vec!["turret".into(), "chaingun".into()]))
        .expect("the guns fitted");
    g.step();
    let v = &g.vehs[slot];
    let kit_bodies: Vec<_> = v
        .built
        .panels
        .iter()
        .filter(|p| p.id.starts_with("kit_"))
        .map(|p| p.body)
        .collect();
    let kit_parts: Vec<&Value> = v
        .objs
        .iter()
        .filter(|&&o| g.objs[o].body.is_some_and(|b| kit_bodies.contains(&b)))
        .flat_map(|&o| g.objs[o].parts.iter().map(|p| &p.colour))
        .collect();
    let gilded = kit_parts
        .iter()
        .filter(|c| c.get("metal").is_some() || c["hex"] == gold)
        .count();
    let body_metal = count(&g, slot).0;
    println!(
        "PAINT METAL GUNS: {} parts on {} kit bodies, {gilded} in the gold or metal; the body's metal parts {body_metal}",
        kit_parts.len(),
        kit_bodies.len()
    );
    assert!(kit_bodies.len() >= 4, "the guns not fitted");
    assert_eq!(gilded, 0, "a gun went gold");
    assert_eq!(body_metal, made.0, "the body's gold changed with the guns");
    use crate::shop::{factory_paint, preset_paint};
    assert_eq!(
        factory_paint("metal:silver").as_deref(),
        Some("metal:silver")
    );
    assert_eq!(factory_paint("#123456").as_deref(), Some("#123456"));
    assert_eq!(preset_paint("metal:gold"), None);
    assert_eq!(preset_paint("#123456"), None);
    assert_eq!(preset_paint("#B3261E").as_deref(), Some("#b3261e"));
}
