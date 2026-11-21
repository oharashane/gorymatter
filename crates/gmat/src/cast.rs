//! Dark magic's fields (D-203): the numbers in a data file a spell may change, each with its unit,
//! its range and whether it takes hold on a thing already in the world. The owner, 2026-10-28
//! (D-14): "everything is a text file an LLM can write and a command can check and try"; D-127:
//! "dark magic (an LLM pointed at a thing) edits files, not code"; D-03: a spell changes real
//! physical numbers within ranges, it never scripts an effect.
//!
//! - **Three formats**: a vehicle file (`vehicles/*.toml`), a thing file (`things/*.toml`) and a
//!   creature's brain file (`policies/<model>/brain.toml`, its `[tune]` table). Each field is a
//!   dotted key in the file (`chassis.mass`, `wheels.grip`, `friction`, `tune.run_rate`).
//! - **Ranges are the format's**: `gmat check` (each format's `load`) refuses a file whose value
//!   lies outside its field's range, so every shipped file is inside, and a spell can never put a
//!   value outside it either (`allowed`). Before D-203 the checks only said "positive".
//! - **How far a spell may move a value** (`MOVE_MOST`): at most four times or a quarter of what the
//!   file says, inside the range; a field whose file value is 0 (a restitution) moves within its
//!   range alone.
//! - **Live or at the next spawn** (`Field::live`): a live field changes a thing already in the
//!   world (its body's mass, friction or restitution, its tyres' grip, its springs, a zombie's
//!   gaits); the others take hold when the next one is made from the file (an engine's torque, the
//!   brakes). A spell at one thing (pointed at) may change only live fields.
//! - **Publishing** writes a value into the file's text (`edit_text`), keeping its comments and
//!   layout, and checks the result reads back as that value.

use crate::brain::BrainFile;
use crate::thing::ThingFile;
use crate::vehicle::VehicleFile;

/// Which kind of data file a field is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Format {
    Vehicle,
    Thing,
    Brain,
}

impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Format::Vehicle => "vehicle",
            Format::Thing => "thing",
            Format::Brain => "creature",
        }
    }

    pub fn parse(s: &str) -> Option<Format> {
        match s {
            "vehicle" => Some(Format::Vehicle),
            "thing" => Some(Format::Thing),
            "creature" | "brain" | "zombie" => Some(Format::Brain),
            _ => None,
        }
    }

    /// The file a kind of this format is read from, against the repo's root.
    pub fn path(self, kind: &str) -> String {
        match self {
            Format::Vehicle => format!("vehicles/{kind}.toml"),
            Format::Thing => format!("things/{kind}.toml"),
            Format::Brain => format!("policies/{kind}/brain.toml"),
        }
    }

    pub fn fields(self) -> &'static [Field] {
        match self {
            Format::Vehicle => VEHICLE,
            Format::Thing => THING,
            Format::Brain => BRAIN,
        }
    }
}

/// A number a spell may change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    /// Its dotted key in the file.
    pub key: &'static str,
    pub unit: &'static str,
    /// What the format allows (every shipped file is inside it).
    pub min: f32,
    pub max: f32,
    /// Whether it changes a thing already in the world, or only the next one made.
    pub live: bool,
    /// What it does, for the model and the page.
    pub about: &'static str,
}

/// At most this many times, or this share, of what the file says (inside the range).
pub const MOVE_MOST: f32 = 4.0;
/// At most this many fields changed by one spell.
pub const CHANGES_MOST: usize = 4;

pub const VEHICLE: &[Field] = &[
    Field {
        key: "chassis.mass",
        unit: "kg",
        min: 5.0,
        max: 60_000.0,
        live: true,
        about: "the chassis's mass, the vehicle less its panels (doors, glass, bonnet); heavier pushes harder in a crash and is slower to speed up, turn and stop",
    },
    Field {
        key: "chassis.restitution",
        unit: "",
        min: 0.0,
        max: 0.95,
        live: true,
        about: "how much it bounces off what it hits, chassis and panels: 0 none (every vehicle as built), 0.95 almost all its speed back",
    },
    Field {
        key: "wheels.grip",
        unit: "x",
        min: 0.2,
        max: 4.0,
        live: true,
        about: "its tyres' grip across (cornering), as a share of a road tyre's; stickier tyres corner harder before they slide",
    },
    Field {
        key: "wheels.grip_along",
        unit: "x",
        min: 0.2,
        max: 4.0,
        live: true,
        about: "its tyres' grip along (pulling away and braking), as a share of a road tyre's; stickier spins its wheels less and stops shorter",
    },
    Field {
        key: "wheels.frequency",
        unit: "Hz",
        min: 0.3,
        max: 25.0,
        live: true,
        about: "its springs' stiffness as the frequency it bobs at: lower is softer and wallows and bounces more, higher is stiffer",
    },
    Field {
        key: "wheels.damping",
        unit: "",
        min: 0.05,
        max: 3.0,
        live: true,
        about: "its shock absorbers, the springs' damping ratio: lower lets it bounce on and on, 1 settles at once",
    },
    Field {
        key: "wheels.brake",
        unit: "N·m",
        min: 50.0,
        max: 50_000.0,
        live: false,
        about: "each wheel's brake torque; takes hold on the next one made",
    },
    Field {
        key: "engine.torque",
        unit: "N·m",
        min: 1.0,
        max: 20_000.0,
        live: false,
        about: "its engine's (or motor's) peak torque: more pulls harder and reaches its top speed sooner; takes hold on the next one made",
    },
];

pub const THING: &[Field] = &[
    Field {
        key: "mass",
        unit: "kg",
        min: 0.5,
        max: 100_000.0,
        live: true,
        about: "its mass",
    },
    Field {
        key: "density",
        unit: "kg/m³",
        min: 10.0,
        max: 10_000.0,
        live: true,
        about: "its density over its parts (its mass where its size varies)",
    },
    Field {
        key: "friction",
        unit: "",
        min: 0.0,
        max: 2.0,
        live: true,
        about: "how it grips what it rests on or slides over: 0 ice, 1 rubber",
    },
    Field {
        key: "restitution",
        unit: "",
        min: 0.0,
        max: 0.95,
        live: true,
        about: "how much it bounces: 0 none (every thing as made), 0.95 almost all its speed back",
    },
];

pub const BRAIN: &[Field] = &[
    Field {
        key: "tune.walk_rate",
        unit: "x",
        min: 0.5,
        max: 2.0,
        live: true,
        about: "how fast its walk's stride runs against the motion it learned (1); faster strides its legs must carry, so it may stumble and fall more",
    },
    Field {
        key: "tune.run_rate",
        unit: "x",
        min: 0.5,
        max: 2.0,
        live: true,
        about: "how fast its run's stride runs against the motion it learned (1), for the ones that run at you; faster strides its legs must carry, so it may fall more",
    },
];

/// The field `key` of `format`.
pub fn field(format: Format, key: &str) -> Option<&'static Field> {
    format.fields().iter().find(|f| f.key == key)
}

/// The fields a vehicle file has: all for a car or a bike; a tracked vehicle's tracks have no
/// tyres; a helicopter has no wheels on the ground and no engine of Jolt's.
pub fn vehicle_fields(v: &VehicleFile) -> Vec<&'static Field> {
    VEHICLE
        .iter()
        .filter(|f| match v.kind.as_str() {
            "heli" => matches!(f.key, "chassis.mass" | "chassis.restitution"),
            "tracked" => !f.key.starts_with("wheels.grip"),
            _ => true,
        })
        .collect()
}

/// A vehicle file's value of `key`.
pub fn vehicle_get(v: &VehicleFile, key: &str) -> Option<f32> {
    Some(match key {
        "chassis.mass" => v.chassis.mass,
        "chassis.restitution" => v.chassis.restitution.unwrap_or(0.0),
        "wheels.grip" => v.wheels.grip,
        "wheels.grip_along" => v.wheels.grip_along,
        "wheels.frequency" => v.wheels.frequency,
        "wheels.damping" => v.wheels.damping,
        "wheels.brake" => v.wheels.brake,
        "engine.torque" => v.engine.torque,
        _ => return None,
    })
}

/// Sets a vehicle file's `key` (in memory); false for no such field.
pub fn vehicle_set(v: &mut VehicleFile, key: &str, x: f32) -> bool {
    match key {
        "chassis.mass" => v.chassis.mass = x,
        "chassis.restitution" => v.chassis.restitution = Some(x),
        "wheels.grip" => v.wheels.grip = x,
        "wheels.grip_along" => v.wheels.grip_along = x,
        "wheels.frequency" => {
            // (a front axle sprung apart keeps its share of the rest)
            if let Some(f) = v.wheels.front_frequency.as_mut()
                && v.wheels.frequency > 0.0
            {
                *f *= x / v.wheels.frequency;
            }
            v.wheels.frequency = x
        }
        "wheels.damping" => v.wheels.damping = x,
        "wheels.brake" => v.wheels.brake = x,
        "engine.torque" => v.engine.torque = x,
        _ => return false,
    }
    true
}

/// The fields a thing file has: its mass or its density (whichever it gives), its friction, its
/// restitution.
pub fn thing_fields(t: &ThingFile) -> Vec<&'static Field> {
    THING
        .iter()
        .filter(|f| match f.key {
            "mass" => t.density.is_none(),
            "density" => t.density.is_some(),
            _ => true,
        })
        .collect()
}

pub fn thing_get(t: &ThingFile, key: &str) -> Option<f32> {
    match key {
        "mass" if t.density.is_none() => t.mass,
        "density" => t.density,
        "friction" => Some(t.friction),
        "restitution" => Some(t.restitution.unwrap_or(0.0)),
        _ => None,
    }
}

pub fn thing_set(t: &mut ThingFile, key: &str, x: f32) -> bool {
    match key {
        "mass" if t.density.is_none() => t.mass = Some(x),
        "density" if t.density.is_some() => t.density = Some(x),
        "friction" => t.friction = x,
        "restitution" => t.restitution = Some(x),
        _ => return false,
    }
    true
}

pub fn brain_get(b: &BrainFile, key: &str) -> Option<f32> {
    match key {
        "tune.walk_rate" => Some(b.tune.walk_rate),
        "tune.run_rate" => Some(b.tune.run_rate),
        _ => None,
    }
}

pub fn brain_set(b: &mut BrainFile, key: &str, x: f32) -> bool {
    match key {
        "tune.walk_rate" => b.tune.walk_rate = x,
        "tune.run_rate" => b.tune.run_rate = x,
        _ => return false,
    }
    true
}

/// The values of `fields` outside their ranges, as problems a check lists.
pub fn range_problems(format: Format, values: &[(&str, f32)]) -> Vec<String> {
    values
        .iter()
        .filter_map(|(k, x)| {
            let f = field(format, k)?;
            (!(x.is_finite() && *x >= f.min && *x <= f.max)).then(|| {
                format!(
                    "{k} = {x} is outside its range, {} to {} {} (D-203)",
                    num(f.min),
                    num(f.max),
                    f.unit
                )
            })
        })
        .collect()
}

/// The range a spell may set `f` to, from what the file says (`base`): its range, and at most
/// `MOVE_MOST` times or that share of `base` (a `base` of 0 moves within the range alone).
pub fn reach(f: &Field, base: f32) -> (f32, f32) {
    if base > 0.0 && base.is_finite() {
        ((base / MOVE_MOST).max(f.min), (base * MOVE_MOST).min(f.max))
    } else {
        (f.min, f.max)
    }
}

/// Whether a spell may set `f` to `x` from the file's `base`; why not.
pub fn allowed(f: &Field, base: f32, x: f32) -> Result<(), String> {
    if !x.is_finite() {
        return Err(format!("{}: not a number", f.key));
    }
    let (lo, hi) = reach(f, base);
    if x < lo || x > hi {
        return Err(format!(
            "{} = {} is outside what a spell may set it to, {} to {} {} (its file says {})",
            f.key,
            num(x),
            num(lo),
            num(hi),
            f.unit,
            num(base)
        ));
    }
    Ok(())
}

/// A value as a file or a line writes it: whole numbers whole, others to four significant figures.
pub fn num(x: f32) -> String {
    if x == x.round() && x.abs() < 1e7 {
        format!("{}", x as i64)
    } else {
        let digits = (4 - (x.abs().log10().floor() as i32 + 1)).clamp(0, 6) as usize;
        let s = format!("{x:.digits$}");
        let s = if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s
        };
        if s == "-0" { "0".into() } else { s }
    }
}

/// `text` (a TOML file) with `key` (dotted: `table.key`, or a top-level `key`) set to `x`, its
/// comments and layout kept: the line that sets it has its value replaced (a comment after it
/// kept); a key the table does not have is added under the table's header, and a table the file
/// does not have is added at its end. Only plain tables and scalar keys (every field here is one).
pub fn edit_text(text: &str, key: &str, x: f32) -> Result<String, String> {
    if !x.is_finite() {
        return Err(format!("{key}: not a number"));
    }
    let (table, name) = match key.rsplit_once('.') {
        Some((t, n)) => (Some(t), n),
        None => (None, key),
    };
    let value = num(x);
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let header = |l: &str| -> Option<String> {
        let t = l.split('#').next().unwrap_or("").trim();
        (t.starts_with('[') && t.ends_with(']')).then(|| t.to_string())
    };
    // the table's lines: from after its header to the next header
    let (start, end) = match table {
        None => {
            let end = lines
                .iter()
                .position(|l| header(l).is_some())
                .unwrap_or(lines.len());
            (0, end)
        }
        Some(t) => {
            let want = format!("[{t}]");
            match lines
                .iter()
                .position(|l| header(l).as_deref() == Some(want.as_str()))
            {
                Some(h) => {
                    let end = lines[h + 1..]
                        .iter()
                        .position(|l| header(l).is_some())
                        .map(|i| h + 1 + i)
                        .unwrap_or(lines.len());
                    (h + 1, end)
                }
                None => {
                    let mut out = text.to_string();
                    if !out.ends_with('\n') && !out.is_empty() {
                        out.push('\n');
                    }
                    out.push_str(&format!("\n{want}\n{name} = {value}\n"));
                    return Ok(out);
                }
            }
        }
    };
    let sets = |l: &str| -> bool {
        let t = l.trim_start();
        t.strip_prefix(name)
            .is_some_and(|rest| rest.trim_start().starts_with('='))
    };
    let mut out = String::with_capacity(text.len() + 32);
    match (start..end).find(|&i| sets(lines[i])) {
        Some(i) => {
            for (j, l) in lines.iter().enumerate() {
                if j != i {
                    out.push_str(l);
                    continue;
                }
                let indent: String = l.chars().take_while(|c| c.is_whitespace()).collect();
                let (before_nl, nl) = match l.strip_suffix('\n') {
                    Some(b) => (b, "\n"),
                    None => (*l, ""),
                };
                let comment = before_nl
                    .find('#')
                    .map(|c| {
                        let gap = before_nl[..c].len() - before_nl[..c].trim_end().len();
                        format!("{}{}", " ".repeat(gap.max(1)), &before_nl[c..])
                    })
                    .unwrap_or_default();
                out.push_str(&format!("{indent}{name} = {value}{comment}{nl}"));
            }
        }
        None => {
            // after the table's last key line (or its header), before any blank or comment tail
            let last = (start..end)
                .rev()
                .find(|&i| {
                    let t = lines[i].trim();
                    !t.is_empty() && !t.starts_with('#')
                })
                .map(|i| i + 1)
                .unwrap_or(start);
            for (j, l) in lines.iter().enumerate() {
                if j == last {
                    out.push_str(&format!("{name} = {value}\n"));
                }
                out.push_str(l);
            }
            if last >= lines.len() {
                if !out.ends_with('\n') && !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(&format!("{name} = {value}\n"));
            }
        }
    }
    Ok(out)
}

/// `text` of a file of `format` with every `(key, value)` set, read back to check each is now
/// that value (to the precision written) and the file still passes its checks; why not.
pub fn edit_file(format: Format, text: &str, changes: &[(&str, f32)]) -> Result<String, String> {
    let mut out = text.to_string();
    for (k, x) in changes {
        if field(format, k).is_none() {
            return Err(format!("{k}: not a field a spell changes"));
        }
        out = edit_text(&out, k, *x)?;
    }
    let read: Box<dyn Fn(&str) -> Option<f32>> = match format {
        Format::Vehicle => {
            let v = crate::vehicle::parse(&out).map_err(|e| e.join("; "))?;
            Box::new(move |k| vehicle_get(&v, k))
        }
        Format::Thing => {
            let t = crate::thing::parse(&out).map_err(|e| e.join("; "))?;
            Box::new(move |k| thing_get(&t, k))
        }
        Format::Brain => {
            let b = crate::brain::parse(&out)?;
            Box::new(move |k| brain_get(&b, k))
        }
    };
    for (k, x) in changes {
        let want: f32 = num(*x).parse().unwrap_or(f32::NAN);
        match read(k) {
            Some(got) if (got - want).abs() <= 1e-6 * want.abs().max(1.0) => {}
            got => {
                return Err(format!(
                    "{k}: the file reads {got:?} after the edit, not {}",
                    num(*x)
                ));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_replaced_and_its_comment_kept() {
        let t = "name = \"x\"\n\n[chassis]\nsize = [1, 2, 3]\nmass = 760   # the floor pan\ncolour = \"dark\"\n\n[wheels]\nmass = 3\n";
        let out = edit_text(t, "chassis.mass", 1520.0).unwrap();
        assert!(out.contains("mass = 1520   # the floor pan\n"), "{out}");
        assert!(out.contains("[wheels]\nmass = 3\n"), "{out}");
        assert_eq!(out.lines().count(), t.lines().count());
    }

    #[test]
    fn a_missing_key_goes_under_its_table_and_a_missing_table_at_the_end() {
        let t = "name = \"x\"\n\n[chassis]\nmass = 760\n\n# panels\n[[panel]]\nid = \"a\"\n";
        let out = edit_text(t, "chassis.restitution", 0.4).unwrap();
        assert!(
            out.contains("[chassis]\nmass = 760\nrestitution = 0.4\n\n# panels"),
            "{out}"
        );
        let out = edit_text(t, "tune.run_rate", 1.3).unwrap();
        assert!(out.ends_with("\n[tune]\nrun_rate = 1.3\n"), "{out}");
        let out = edit_text(
            "material = \"wood\"\nfriction = 0.7\n\n[[part]]\nid = \"a\"\n",
            "friction",
            1.1,
        )
        .unwrap();
        assert!(
            out.starts_with("material = \"wood\"\nfriction = 1.1\n\n[[part]]"),
            "{out}"
        );
        let out = edit_text(
            "material = \"wood\"\n\n[[part]]\nid = \"a\"\n",
            "restitution",
            0.5,
        )
        .unwrap();
        assert!(
            out.starts_with("material = \"wood\"\nrestitution = 0.5\n\n[[part]]"),
            "{out}"
        );
    }

    #[test]
    fn numbers_are_written_plainly() {
        assert_eq!(num(1520.0), "1520");
        assert_eq!(num(1.15), "1.15");
        assert_eq!(num(0.123456), "0.1235");
        assert_eq!(num(2.0 / 3.0), "0.6667");
        assert_eq!(num(0.0), "0");
    }

    #[test]
    fn a_spell_moves_a_value_four_times_at_most_inside_its_range() {
        let f = field(Format::Vehicle, "chassis.mass").unwrap();
        assert!(allowed(f, 760.0, 1520.0).is_ok());
        assert!(allowed(f, 760.0, 3040.0).is_ok());
        assert!(allowed(f, 760.0, 3041.0).is_err());
        assert!(allowed(f, 760.0, 189.0).is_err());
        assert!(allowed(f, 760.0, f32::NAN).is_err());
        assert!(allowed(f, 760.0, f32::INFINITY).is_err());
        let r = field(Format::Vehicle, "chassis.restitution").unwrap();
        assert!(allowed(r, 0.0, 0.6).is_ok());
        assert!(allowed(r, 0.0, 0.96).is_err());
        assert!(allowed(r, 0.0, -0.1).is_err());
    }

    /// Every shipped file is inside its ranges (each format's `load` refuses one that is not).
    #[test]
    fn every_shipped_file_is_inside_its_ranges() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut n = 0;
        for dir in ["vehicles", "things"] {
            for e in std::fs::read_dir(root.join(dir)).unwrap().flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "toml") {
                    let r = if dir == "vehicles" {
                        crate::vehicle::load(&p).map(|_| ())
                    } else {
                        crate::thing::load(&p).map(|_| ())
                    };
                    assert!(r.is_ok(), "{}: {r:?}", p.display());
                    n += 1;
                }
            }
        }
        for e in std::fs::read_dir(root.join("policies")).unwrap().flatten() {
            let p = e.path().join("brain.toml");
            if p.exists() {
                let t = std::fs::read_to_string(&p).unwrap();
                assert!(crate::brain::parse(&t).is_ok(), "{}", p.display());
                n += 1;
            }
        }
        assert!(n > 70, "{n} files");
    }

    #[test]
    fn a_file_out_of_range_is_refused() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let t = std::fs::read_to_string(root.join("vehicles/sedan.toml")).unwrap();
        let bad = edit_text(&t, "wheels.grip", 9.0).unwrap();
        let e = crate::vehicle::parse(&bad).unwrap_err().join("; ");
        assert!(e.contains("wheels.grip = 9 is outside its range"), "{e}");
        let good = edit_file(
            Format::Vehicle,
            &t,
            &[("chassis.mass", 1520.0), ("wheels.grip", 1.6)],
        )
        .unwrap();
        let v = crate::vehicle::parse(&good).unwrap();
        assert_eq!((v.chassis.mass, v.wheels.grip), (1520.0, 1.6));
        let b = std::fs::read_to_string(root.join("policies/city-zombie/brain.toml")).unwrap();
        let out = edit_file(Format::Brain, &b, &[("tune.run_rate", 1.4)]).unwrap();
        assert_eq!(crate::brain::parse(&out).unwrap().tune.run_rate, 1.4);
        assert!(edit_file(Format::Brain, &b, &[("tune.run_rate", 7.0)]).is_err());
    }
}
