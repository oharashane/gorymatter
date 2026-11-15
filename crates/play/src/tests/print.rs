//! The town's print (D-127): everything the generator places that moves or breaks, and a
//! summary of everything that stands still, written down once and compared on every run, so
//! that props made from text files come out where, how big and how heavy the generator's code
//! made them.
//!
//! The first run of `the_props_come_out_as_they_were` writes `crates/play/testdata/town/<seed>.txt` for
//! each seed and passes; every run after compares within a float tolerance (2 mm on a place or
//! an extent, a tenth of a percent on a mass) and names the first line that differs. Seed 1987
//! (the town the game runs) is written in full, one line a body and one a shape; the other seeds
//! as sums by kind. Delete a file to write it afresh, on purpose, with a decision.
//!
//!     cargo test -p play --release the_props_come_out_as_they_were
//!     cargo test -p play --release town_timing -- --ignored --nocapture

use super::*;
use crate::city::{self, Part, Shaped, Thing};
use std::fmt::Write as _;

/// The seeds compared (the game's, then the tests').
pub(super) const SEEDS: [u32; 7] = [1987, 1, 2, 3, 42, 777, 2024];

fn testdata(seed: u32) -> PathBuf {
    repo_root().join(format!("crates/play/testdata/town/{seed}.txt"))
}

/// A box's three half-axis vectors as made, each turned so its largest component is positive,
/// longest first: the same box however it was written down (a turned box with its extents in
/// one order, or an aligned one), for comparing within a tolerance.
fn axes(s: &Shaped) -> [Vec3; 3] {
    let mut v = [
        s.rot * (Vec3::X * s.half.x),
        s.rot * (Vec3::Y * s.half.y),
        s.rot * (Vec3::Z * s.half.z),
    ];
    for a in v.iter_mut() {
        let big = [a.x, a.y, a.z]
            .into_iter()
            .fold(0.0f32, |m, c| if c.abs() > m.abs() { c } else { m });
        if big < 0.0 {
            *a = -*a;
        }
    }
    v.sort_by(|a, b| {
        b.length()
            .total_cmp(&a.length())
            .then(b.x.total_cmp(&a.x))
            .then(b.y.total_cmp(&a.y))
            .then(b.z.total_cmp(&a.z))
    });
    v
}

fn f(v: f32) -> String {
    format!("{v:.4}")
}
fn v(p: Vec3) -> String {
    format!("{:.4} {:.4} {:.4}", p.x, p.y, p.z)
}

/// A shape's line: its kind, middle, axes (a box) or half height and radius (a cylinder), slot.
fn shape_line(s: &Shaped) -> String {
    if s.cyl {
        format!(
            "shape cyl {} {} {} {}",
            v(s.centre),
            f(s.half.y),
            f(s.half.x),
            s.slot
        )
    } else {
        let a = axes(s);
        format!(
            "shape box {} {} {} {} {}",
            v(s.centre),
            v(a[0]),
            v(a[1]),
            v(a[2]),
            s.slot
        )
    }
}

/// A shape's volume as drawn, m³.
fn volume(s: &Shaped) -> f64 {
    if s.cyl {
        std::f64::consts::PI * (s.half.x as f64).powi(2) * 2.0 * s.half.y as f64
    } else {
        8.0 * s.half.x as f64 * s.half.y as f64 * s.half.z as f64
    }
}

/// Sums over a set of shapes: how many, their middles, their volumes, and the second moments of
/// their middles (which tell a turned or moved part from the same part).
#[derive(Default)]
struct Sums {
    n: usize,
    c: [f64; 3],
    vol: f64,
    m2: [f64; 6],
    /// The sum of each box's axes' lengths and absolute components (its size and its turn).
    ax: [f64; 4],
}

impl Sums {
    fn add_point(&mut self, p: Vec3) {
        let (x, y, z) = (p.x as f64, p.y as f64, p.z as f64);
        self.n += 1;
        self.c[0] += x;
        self.c[1] += y;
        self.c[2] += z;
        self.m2[0] += x * x;
        self.m2[1] += y * y;
        self.m2[2] += z * z;
        self.m2[3] += x * y;
        self.m2[4] += y * z;
        self.m2[5] += z * x;
    }
    fn add(&mut self, s: &Shaped) {
        self.add_point(s.centre);
        self.vol += volume(s);
        if s.cyl {
            self.ax[0] += s.half.y as f64;
            self.ax[1] += s.half.x as f64;
        } else {
            for a in axes(s) {
                self.ax[0] += a.length() as f64;
                self.ax[1] += a.x.abs() as f64;
                self.ax[2] += a.y.abs() as f64;
                self.ax[3] += a.z.abs() as f64;
            }
        }
    }
    fn line(&self) -> String {
        format!(
            "{} {:.4} {:.4} {:.4} {:.4} {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} {:.4} {:.4} {:.4} {:.4}",
            self.n,
            self.c[0],
            self.c[1],
            self.c[2],
            self.vol,
            self.m2[0],
            self.m2[1],
            self.m2[2],
            self.m2[3],
            self.m2[4],
            self.m2[5],
            self.ax[0],
            self.ax[1],
            self.ax[2],
            self.ax[3]
        )
    }
}

/// A prop's physics as the game makes it: mass, what its hold gives under (none: free), its
/// friction and what it sounds like.
struct Physics {
    mass: f32,
    hold: Option<(f32, f32)>,
    friction: f32,
    mat: String,
}

impl Physics {
    fn words(&self) -> String {
        let hold = match self.hold {
            Some((b, t)) => format!("{} {}", f(b), f(t)),
            None => "free free".into(),
        };
        format!(
            "mass {} hold {hold} friction {} mat {}",
            f(self.mass),
            f(self.friction),
            self.mat
        )
    }
}

/// A thing's physics, as `breakables` makes it from its file (D-127).
fn thing_physics(kind: Thing, shapes: &[Shaped]) -> Physics {
    let sp = crate::breakables::spec(kind).expect("its file");
    Physics {
        mass: crate::breakables::mass_of(&sp, shapes),
        hold: sp.hold,
        friction: sp.friction,
        mat: sp.mat.to_string(),
    }
}

/// A thing made whole from its file by name with `dims` (a lamp post, a barrel, a crate, a
/// loose thing of the yard): its physics as `Game::new` makes it.
fn file_physics(name: &str, dims: &[(&str, f32)]) -> Physics {
    let f = things().get(name).expect("its file");
    let built = f.build(dims).expect("built");
    Physics {
        mass: f.mass_of(&built),
        hold: f.hold(),
        friction: f.friction,
        mat: f.material().to_string(),
    }
}

/// A thing's parts from its file, placed at `at` turned `rot`, as shapes.
fn file_shapes(name: &str, dims: &[(&str, f32)], at: Vec3, rot: Quat) -> Vec<Shaped> {
    let f = things().get(name).expect("its file");
    f.build(dims)
        .expect("built")
        .iter()
        .map(|b| Shaped {
            centre: at + rot * b.centre,
            half: b.half,
            rot: rot * b.rot,
            cyl: b.cyl,
            slot: b.colour.clone(),
        })
        .collect()
}

/// A post's boxes as shapes.
fn post_shapes(p: &city::Post) -> Vec<Shaped> {
    p.boxes
        .iter()
        .map(|&(c, half, rot)| Shaped {
            centre: c,
            half,
            rot,
            cyl: false,
            slot: "metal".into(),
        })
        .collect()
}

/// The town of `seed`, written down: in full (`full`), or as sums by kind.
fn print(seed: u32, full: bool) -> String {
    let mut c = city::generate(seed);
    let loose = c.loose.clone();
    let crates = c.crates.clone();
    let props = city::take_props(&mut c);
    let mut out = String::new();
    writeln!(
        out,
        "# the town's print, seed {seed}: what the generator places that moves or breaks, and sums \
         of what stands still; written by the_props_come_out_as_they_were on its first run (D-127)"
    )
    .unwrap();
    writeln!(
        out,
        "summary parts {} lights {} signs {} glows {} cars {} wrecks {} parked {} crates {} loose {} posts {} barrels {} cops {} things {}",
        c.parts.len(),
        c.lights.len(),
        c.signs.len(),
        c.glow_boxes.len(),
        c.cars.len(),
        c.wrecks.len(),
        c.parked.len(),
        crates.len(),
        loose.len(),
        props.posts.len(),
        props.barrels.len(),
        props.cops.len(),
        props.things.len()
    )
    .unwrap();
    // what stands still, by slot
    let mut slots: std::collections::BTreeMap<String, Sums> = Default::default();
    for p in &c.parts {
        match p {
            Part::Gone => {}
            Part::Box { .. } | Part::Rbox { .. } | Part::Cyl { .. } => {
                let s = Shaped::of(p).unwrap();
                slots.entry(s.slot.clone()).or_default().add(&s);
            }
            Part::Quad { p0, u, v, s, .. } => {
                let e = slots.entry(format!("quad:{s}")).or_default();
                e.add_point(Vec3::from(*p0));
                e.add_point(Vec3::from(*p0) + Vec3::from(*u) + Vec3::from(*v));
            }
            Part::Cone {
                x, y, z, r, h, s, ..
            } => {
                let e = slots.entry(format!("cone:{s}")).or_default();
                e.add_point(Vec3::new(*x, *y, *z));
                e.add_point(Vec3::new(*r, *h, 0.0));
            }
            Part::Surface { v, s, .. } => {
                let e = slots.entry(format!("surface:{s}")).or_default();
                for p in v {
                    e.add_point(Vec3::from(*p));
                }
            }
            Part::Corner {
                x,
                z,
                r,
                w,
                h,
                a0,
                s,
                span,
                ..
            } => {
                let e = slots.entry(format!("corner:{s}")).or_default();
                e.add_point(Vec3::new(*x, *h, *z));
                e.add_point(Vec3::new(*r, *w, *a0));
                // (its turn, a quarter at a square corner, D-180)
                e.add_point(Vec3::new(*span, 0.0, 0.0));
            }
        }
    }
    for (slot, s) in &slots {
        writeln!(out, "slot {slot} {}", s.line()).unwrap();
    }
    // the lights, signs, glowing boxes and halos left in the town
    for ch in 0..city::CHANNELS as u8 {
        let mut s = Sums::default();
        let mut ir = 0.0f64;
        for l in c.lights.iter().filter(|l| l.ch == ch) {
            s.add_point(Vec3::new(l.x, l.y, l.z));
            ir += (l.i * l.r) as f64;
        }
        writeln!(out, "lights {ch} {} {ir:.4}", s.line()).unwrap();
        let mut h = Sums::default();
        let hs = &c.halos[ch as usize];
        for k in 0..hs.s.len() {
            h.add_point(Vec3::new(hs.p[k * 3], hs.p[k * 3 + 1], hs.p[k * 3 + 2]));
            h.vol += hs.s[k] as f64;
        }
        writeln!(out, "halos {ch} {}", h.line()).unwrap();
        let e = &c.emis[ch as usize];
        let mut g = Sums::default();
        for t in 0..e.p.len() / 3 {
            g.add_point(Vec3::new(e.p[t * 3], e.p[t * 3 + 1], e.p[t * 3 + 2]));
        }
        writeln!(out, "glow {ch} {}", g.line()).unwrap();
    }
    let mut s = Sums::default();
    for sg in &c.signs {
        s.add_point(Vec3::new(sg.x, sg.y, sg.z));
        s.add_point(Vec3::new(sg.nx, sg.nz, sg.w * sg.h));
    }
    writeln!(out, "signs {}", s.line()).unwrap();
    let mut s = Sums::default();
    for b in &c.glow_boxes {
        s.add_point(Vec3::new(b[0], b[1], b[2]));
        s.add_point(Vec3::new(b[3], b[4], b[5]));
    }
    writeln!(out, "glows {}", s.line()).unwrap();
    // the cars and vehicles placed
    let mut s = Sums::default();
    for car in &c.cars {
        s.add_point(car.at);
        s.add_point(Vec3::new(car.yaw, 0.0, 0.0));
    }
    writeln!(out, "cars {}", s.line()).unwrap();
    let mut s = Sums::default();
    for (at, yaw) in &c.wrecks {
        s.add_point(*at);
        s.add_point(Vec3::new(*yaw, 0.0, 0.0));
    }
    writeln!(out, "wrecks {}", s.line()).unwrap();
    for p in &c.parked {
        writeln!(out, "parked {} {} {}", p.model, v(p.at), f(p.heading)).unwrap();
    }
    for (at, yaw) in &props.cops {
        writeln!(out, "cop {} {}", v(*at), f(*yaw)).unwrap();
    }
    // what moves: the crates, the yard's loose things, the posts, the barrels, the things
    let mut body = |out: &mut String, head: String, ph: &Physics, shapes: &[Shaped]| {
        writeln!(out, "{head} {} shapes {}", ph.words(), shapes.len()).unwrap();
        for s in shapes {
            writeln!(out, "{}", shape_line(s)).unwrap();
        }
    };
    let mut kinds: std::collections::BTreeMap<String, (Sums, Sums, [f64; 4])> = Default::default();
    let mut tally = |kind: &str, ph: &Physics, anchor: Option<Vec3>, shapes: &[Shaped]| {
        let e = kinds.entry(kind.to_string()).or_default();
        for s in shapes {
            e.0.add(s);
        }
        e.1.add_point(anchor.unwrap_or(Vec3::ZERO));
        e.2[0] += ph.mass as f64;
        e.2[1] += ph.hold.map_or(0.0, |h| h.0) as f64;
        e.2[2] += ph.hold.map_or(0.0, |h| h.1) as f64;
        e.2[3] += ph.friction as f64;
    };
    for at in &crates {
        let shapes = file_shapes("crate", &[], *at, Quat::IDENTITY);
        let ph = file_physics("crate", &[]);
        if full {
            body(&mut out, "crate".into(), &ph, &shapes);
        }
        tally("crate", &ph, None, &shapes);
    }
    for l in &loose {
        let shapes = file_shapes(l.file, &l.dims, l.at, Quat::from_rotation_y(l.yaw));
        let ph = file_physics(l.file, &l.dims);
        // (named by its colour slot, as the print was first written)
        let kind = format!("loose {}", shapes[0].slot);
        if full {
            body(&mut out, kind.clone(), &ph, &shapes);
        }
        tally(&kind, &ph, None, &shapes);
    }
    for p in &props.posts {
        let shapes = post_shapes(p);
        let ph = file_physics(p.file, &[]);
        if full {
            body(
                &mut out,
                format!(
                    "post base {} head {} lit {} lights {}",
                    v(p.base),
                    v(p.head),
                    p.lit.map_or("-".to_string(), |c| c.to_string()),
                    p.lights.len()
                ),
                &ph,
                &shapes,
            );
        }
        tally("post", &ph, Some(p.base), &shapes);
    }
    for b in &props.barrels {
        let shapes = file_shapes("barrel", &[], b.at, Quat::IDENTITY);
        let ph = file_physics("barrel", &[]);
        if full {
            body(
                &mut out,
                format!(
                    "barrel at {} ch {} light {}",
                    v(b.at),
                    b.ch,
                    b.light.map_or("-".to_string(), |l| l.to_string())
                ),
                &ph,
                &shapes,
            );
        }
        tally("barrel", &ph, Some(b.at), &shapes);
    }
    for t in &props.things {
        let ph = thing_physics(t.kind, &t.shapes);
        if full {
            body(
                &mut out,
                format!(
                    "thing {} anchor {} lights {} glows {} halos {} signs {}",
                    t.kind.name().replace(' ', "-"),
                    t.anchor.map_or("free".to_string(), v),
                    t.lights.len(),
                    t.glows.len(),
                    t.halos.len(),
                    t.signs.len()
                ),
                &ph,
                &t.shapes,
            );
        }
        tally(&t.kind.name().replace(' ', "-"), &ph, t.anchor, &t.shapes);
    }
    for (kind, (shapes, anchors, ph)) in &kinds {
        writeln!(
            out,
            "kind {kind} shapes {} anchors {} mass {:.3} breaks {:.3} twist {:.3} friction {:.4}",
            shapes.line(),
            anchors.line(),
            ph[0],
            ph[1],
            ph[2],
            ph[3]
        )
        .unwrap();
    }
    out
}

/// Whether two tokens agree: words exactly, numbers within `tol` (a vector of three: as a set
/// of three, for a box's axes, which may come out in another order when two are alike).
fn agree(a: &str, b: &str, tol: f64) -> bool {
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(x), Ok(y)) => (x - y).abs() <= tol + 1e-3 * tol * x.abs().max(y.abs()),
        _ => a == b,
    }
}

/// The first difference between two prints, if any: the line and the token. A body's shapes are
/// matched as a set (a thing drawn from its file may list two alike posts the other way round).
fn differs(before: &str, after: &str) -> Option<String> {
    let (bl, al): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
    if bl.len() != al.len() {
        return Some(format!("{} lines before, {} after", bl.len(), al.len()));
    }
    let is_shape = |l: &str| l.starts_with("shape ");
    let mut taken = vec![false; al.len()];
    for (n, b) in bl.iter().enumerate().skip(1) {
        if is_shape(b) {
            // among the after-print's shape lines of this body (the run of them about line n),
            // one not yet matched that agrees
            let mut k = n;
            while k > 0 && is_shape(al[k - 1]) {
                k -= 1;
            }
            let found = (k..al.len())
                .take_while(|&j| is_shape(al[j]))
                .find(|&j| !taken[j] && line_agrees(b, al[j]));
            match found {
                Some(j) => taken[j] = true,
                None => {
                    return Some(format!(
                        "line {}: no shape of this body matches it:\n  before {b}\n  after  {}",
                        n + 1,
                        al[n]
                    ));
                }
            }
            continue;
        }
        if !line_agrees(b, al[n]) {
            return Some(format!("line {}:\n  before {b}\n  after  {}", n + 1, al[n]));
        }
    }
    None
}

/// Whether two lines of a print agree within the tolerances: a box's axes as a set of three,
/// a mass to a tenth of a percent, a sum of second moments to 0.05, anything else to 2 mm.
fn line_agrees(b: &str, a: &str) -> bool {
    let (bt, at): (Vec<&str>, Vec<&str>) = (
        b.split_whitespace().collect(),
        a.split_whitespace().collect(),
    );
    if bt.len() != at.len() {
        return false;
    }
    if bt.first() == Some(&"shape") && bt.get(1) == Some(&"box") {
        let vecs = |t: &[&str]| -> Vec<[f64; 3]> {
            (0..3)
                .map(|k| {
                    let o = 5 + k * 3;
                    [
                        t[o].parse().unwrap_or(f64::NAN),
                        t[o + 1].parse().unwrap_or(f64::NAN),
                        t[o + 2].parse().unwrap_or(f64::NAN),
                    ]
                })
                .collect()
        };
        let (bv, av) = (vecs(&bt), vecs(&at));
        let close = |p: &[f64; 3], q: &[f64; 3]| {
            (0..3).all(|i| (p[i] - q[i]).abs() <= 2e-3)
                || (0..3).all(|i| (p[i] + q[i]).abs() <= 2e-3)
        };
        let matched = bv.iter().all(|p| av.iter().any(|q| close(p, q)))
            && av.iter().all(|q| bv.iter().any(|p| close(p, q)));
        let rest = bt[..5]
            .iter()
            .zip(&at[..5])
            .chain(bt[14..].iter().zip(&at[14..]))
            .all(|(x, y)| agree(x, y, 2e-3));
        return matched && rest;
    }
    bt.iter().zip(&at).enumerate().all(|(k, (x, y))| {
        // a mass by density over a drawn volume picks up the drawing's float noise: a tenth of
        // a percent; sums of second moments carry more digits; everything else is a place, an
        // extent or a count
        let tol = match bt.first() {
            _ if k > 0 && bt[k - 1] == "mass" => {
                1e-3 * x.parse::<f64>().unwrap_or(0.0).abs().max(1.0)
            }
            Some(&"slot") | Some(&"lights") | Some(&"halos") | Some(&"glow") | Some(&"signs")
            | Some(&"glows") | Some(&"cars") | Some(&"wrecks") | Some(&"kind")
                if k >= 2 =>
            {
                0.05
            }
            _ => 2e-3,
        };
        agree(x, y, tol)
    })
}

/// The town for each seed comes out as it was written down: every prop (the crates, the yard's
/// loose things, the lamp posts, the barrels and the things that move and break) where it was,
/// as big as it was, as heavy, held as hard, and everything static as it was.
#[test]
fn the_props_come_out_as_they_were() {
    let mut wrote = Vec::new();
    let mut checked = 0;
    for seed in SEEDS {
        let now = print(seed, seed == 1987);
        let path = testdata(seed);
        match std::fs::read_to_string(&path) {
            Ok(before) => {
                if let Some(d) = differs(&before, &now) {
                    let fresh = path.with_extension("now.txt");
                    let _ = std::fs::write(&fresh, &now);
                    panic!(
                        "seed {seed}: the town is not as it was ({}; this run's print is in {}):\n{d}",
                        path.display(),
                        fresh.display()
                    );
                }
                checked += 1;
            }
            Err(_) => {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, &now).unwrap();
                wrote.push(seed);
            }
        }
    }
    println!(
        "PRINT: {checked} seeds as they were{}",
        if wrote.is_empty() {
            String::new()
        } else {
            format!("; wrote {wrote:?} (the first run: commit them)")
        }
    );
}

/// The costs (D-127): the town generated and its props lifted out, the whole game made, and one
/// prop spawned.
#[test]
#[ignore = "a measure: cargo test -p play --release town_timing -- --ignored --nocapture"]
fn town_timing() {
    let timed = |n: usize, mut f: Box<dyn FnMut()>| -> f64 {
        let mut ms = Vec::new();
        for _ in 0..n {
            let t = Instant::now();
            f();
            ms.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        ms.sort_by(f64::total_cmp);
        ms[ms.len() / 2]
    };
    // the town generated, then its props lifted out, timed one after the other in each run
    let mut gens = Vec::new();
    let mut lifts = Vec::new();
    for _ in 0..5 {
        let t = Instant::now();
        let mut c = city::generate(1987);
        gens.push(t.elapsed().as_secs_f64() * 1000.0);
        let t = Instant::now();
        std::hint::black_box(city::take_props(&mut c));
        lifts.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    gens.sort_by(f64::total_cmp);
    lifts.sort_by(f64::total_cmp);
    let (gen_ms, lift_ms) = (gens[2], lifts[2]);
    let game_ms = timed(
        3,
        Box::new(|| {
            std::hint::black_box(Game::new(1987, &repo_root()).expect("a game"));
        }),
    );
    // one prop spawned: a booth (held) and a bench (free), each made again 20 times on open
    // ground east of the town, 3 m apart
    let mut g = Game::new(1987, &repo_root()).expect("a game");
    let mut c = city::generate(1987);
    let props = city::take_props(&mut c);
    let mut spawn = |g: &mut Game, kind: Thing| -> f64 {
        let t = props
            .things
            .iter()
            .find(|t| t.kind == kind)
            .expect("one in the town")
            .clone();
        let mut us = Vec::new();
        for k in 0..20 {
            let mut t = t.clone();
            let from = t.anchor.unwrap_or_else(|| t.shapes[0].centre.with_y(0.0));
            let to = Vec3::new(600.0 + 3.0 * k as f32, from.y, 0.0);
            let shift = to - from;
            t.anchor = t.anchor.map(|a| a + shift);
            for s in &mut t.shapes {
                s.centre += shift;
            }
            t.lights.clear();
            t.glows.clear();
            t.halos.clear();
            t.signs.clear();
            let t0 = Instant::now();
            g.build_thing(&t, None).expect("spawned");
            us.push(t0.elapsed().as_secs_f64() * 1e6);
        }
        us.sort_by(f64::total_cmp);
        us[us.len() / 2]
    };
    let booth_us = spawn(&mut g, Thing::Booth);
    let bench_us = spawn(&mut g, Thing::Bench);
    eprintln!(
        "TIMING: the town generated {gen_ms:.1} ms (median of 5), its props lifted out in {lift_ms:.2} ms more, \
         the whole game made {game_ms:.0} ms (median of 3); one prop spawned (median of 20): a booth \
         {booth_us:.0} us, a bench {bench_us:.0} us"
    );
}
