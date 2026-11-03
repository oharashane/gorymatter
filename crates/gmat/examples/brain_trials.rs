//! A brain's trials on a bare floor (D-55): how a model's brain, with any of its skills
//! swapped for another policy of the same body, takes shoves and switches gait.
//!
//!     cargo run --release -p gmat --example brain_trials -- MODEL [SKILL=NAME ...] \
//!         [shoves[=idle,walk,run]] [switches[=walk]] [threads=N]
//!
//! MODEL's skills are its `policies/MODEL/brain.toml`; `walk=walk-12_01` (or idle, run,
//! getup, getup_front, getup_side, crawl) puts `policies/MODEL/walk-12_01.gmpl` in that
//! skill's place.
//!
//! `shoves`: in each mode asked for, eight directions about its heading (every 45 degrees)
//! at two strengths (`STRENGTHS` N·s on the chest, with 40 N·s up, as the scenarios shove),
//! at `SHOVE_AT` s; each run `SHOVE_SECS` s. Counted: falls (the brain letting go), get-ups
//! begun and how many stood (by the way it lay), and on its feet at the end.
//!
//! `switches`: from one gait to another (each ordered pair of idle, walk and run; `=walk`
//! keeps the pairs with a walk in them) at eight points of a second (`SWITCH_AT` s plus
//! eighths of a second, about one stride; `phases=N` for N points across that second), each
//! run `AFTER` s past the switch: how many did not fall.
//!
//! `cuts` (the city zombie): walking, at `SWITCH_AT` s plus eighths of a second it loses a
//! leg, both legs, an arm or both arms (`city-zombie-one-leg`, `-no-legs`, `-one-arm`,
//! `-no-arms`) and its brain is what the game gives it then: legless or one-legged, that
//! body's crawl (`policies/<cut>/crawl.gmpl`) sent the way it walked; armless, its own
//! skills, walking again once up (`cuts=crawl`: every cut body on its own crawl;
//! `cuts=walk`: armless, walking on at once, never let go; `cuts=crawl-other`: also the
//! right leg off and the left arm off, each on the other side's crawl as it is;
//! `cuts=crawl-mirror`: those two on the other side's crawl driven mirrored). `CUT_SECS`
//! s after the cut: how far it went the way it
//! was sent, the share of that time face down, and (armless) falls.
//!
//! Every run is its own world on one thread, the same every time (rule 4); `threads` runs
//! that many at once (3 by default).

use std::sync::Mutex;

use glam::Vec3;

use gmat::brain::{self, Brain, Lie, Mode, Now, standing};
use lab::control::{self, Target};
use lab::humanoid::{self as h, State};
use lab::motion::repo_root;
use lab::policy::Policy;
use lab::world::{DT, env_world, floor};

const STRENGTHS: [f32; 2] = [100.0, 250.0];
const SHOVE_AT: f32 = 4.0;
const SHOVE_SECS: f32 = 40.0;
const SWITCH_AT: f32 = 4.0;
const AFTER: f32 = 10.0;
const CUT_SECS: f32 = 30.0;
/// The bodies cut into, and the cut body whose crawl it is given (the game's: the one leg's
/// for either leg, the one arm's for either arm). `mirror` adds the other side's cuts, the
/// bodies in `train/runs/trials/` (`gmbd-cut` files of the right leg and the left arm).
const CUTS: [(&str, &str); 4] = [
    ("city-zombie-one-leg", "city-zombie-one-leg"),
    ("city-zombie-no-legs", "city-zombie-no-legs"),
    ("city-zombie-one-arm", "city-zombie-one-arm"),
    ("city-zombie-no-arms", "city-zombie-no-arms"),
];
const MIRRORED: [(&str, &str); 2] = [
    (
        "train/runs/trials/city-zombie-one-leg-r.gmbd",
        "city-zombie-one-leg",
    ),
    (
        "train/runs/trials/city-zombie-one-arm-l.gmbd",
        "city-zombie-one-arm",
    ),
];
/// Ticks under the hand-written standing controller first, as a scenario settles a body.
const SETTLE_TICKS: usize = 30;

/// What one run did.
#[derive(Default, Clone, Copy)]
struct Tally {
    /// After a cut: metres the way it was sent, and the share of the time face down.
    went: f32,
    face_down: f32,
    falls: u32,
    /// Get-ups begun and how many stood, by the way it lay (back, front, side).
    began: [u32; 3],
    stood: [u32; 3],
    /// On its feet at the end, in the mode asked for.
    up_at_end: bool,
}

/// One run: the brain asked for `first`, then at `switch` (seconds, a mode) asked for
/// another, a shove at `shove` (seconds, N·s), for `secs` seconds.
fn trial(
    model: &str,
    skills: brain::Skills<&Policy>,
    side: Option<&brain::Side<'_>>,
    first: Mode,
    switch: Option<(f32, Mode)>,
    shove: Option<(f32, Vec3)>,
    secs: f32,
    cut: Option<(f32, (&str, &str))>,
    cut_as: &str,
) -> Result<Tally, String> {
    let e = |e: &dyn std::fmt::Display| e.to_string();
    let mut world = env_world().map_err(|x| e(&x))?;
    let ground = [floor(&mut world).map_err(|x| e(&x))?];
    let spec = h::Spec::from_name(&format!("bodies/{model}.gmbd")).map_err(|x| e(&x))?;
    let head_up = spec.parts[h::HEAD].centre.y + spec.pelvis_height;
    let settings = h::settings_for(&spec, 1.0, true);
    let body = h::spawn_with(&mut world, spec, &settings, Vec3::ZERO, 0.0).map_err(|x| e(&x))?;
    let mut stand = Target::standing(Vec3::ZERO);
    stand.kp = 3.0;
    stand.kd = 1.2;
    for _ in 0..SETTLE_TICKS {
        let s = control::tick(&mut world, &body, &stand);
        stand.support = control::feet_centre(&s, true, true);
        let _ = world.step(DT).map_err(|x| e(&x))?;
    }
    let mut b = Brain::new(skills, side, first, Vec3::Z);
    let mut tally = Tally::default();
    let (mut switched, mut shoved) = (false, false);
    let mut body = body;
    let mut cut_from: Option<(f32, Vec3)> = None;
    let mut down_ticks = 0usize;
    let mut crawl_policy: Option<Policy> = None;
    let mut mirror_crawl = false;
    let mut was = b.now;
    let ticks = (secs / DT).round() as usize;
    for tick in 0..ticks {
        let t = tick as f32 * DT;
        if let Some((_, mode)) = switch.filter(|s| !switched && t >= s.0) {
            b.ask(mode);
            switched = true;
        }
        if let Some((_, (into, crawler))) = cut.filter(|c| cut_from.is_none() && t >= c.0) {
            let lost = gmat::scenario::cut_into(&repo_root(), model, into)?;
            let mut rec = lab::replay::Recorder::new(DT, 0.002);
            let (cut_body, _fallen) =
                gmat::run::cut(&mut world, &mut rec, &body, into, &lost).map_err(|x| e(&x))?;
            body = cut_body;
            let legs = [h::THIGH_L, h::THIGH_R]
                .iter()
                .any(|&p| body.spec.parts[p].cut);
            let falls = b.falls;
            let mirror = into.starts_with("train/runs") && cut_as.contains("mirror");
            if legs || cut_as.starts_with("crawl") {
                mirror_crawl = mirror;
                let path = repo_root().join(format!("policies/{crawler}/crawl.gmpl"));
                crawl_policy = Some(Policy::load(&path).map_err(|x| e(&x))?);
            } else {
                let mut next = Brain::new(skills, side, Mode::Walk, Vec3::Z);
                if cut_as != "walk" {
                    next.down();
                }
                b = next;
            }
            let _ = falls;
            cut_from = Some((t, State::read(&world, &body).pos[h::PELVIS]));
        }
        if let Some(cp) = crawl_policy.take() {
            // (leaked for the run: a brain borrows its skills)
            let cp: &'static Policy = Box::leak(Box::new(cp));
            let crawl = brain::Skills {
                feet: None,
                side: None,
                crawl: Some(cp),
            };
            b = Brain::new(crawl, None, Mode::Crawl, Vec3::Z);
            if mirror_crawl {
                b = b.mirrored();
            }
        }
        if let Some((_, imp)) = shove.filter(|s| !shoved && t >= s.0) {
            if let Ok(mut c) = world.body_mut(body.parts[h::CHEST]) {
                let _ = c.add_impulse(imp.into());
            }
            shoved = true;
        }
        let state = State::read(&world, &body);
        if cut_from.is_some() && (state.rot[h::CHEST] * Vec3::Z).y < -0.5 {
            down_ticks += 1;
        }
        b.tick(&mut world, &body, &state, &ground, head_up)
            .map_err(|x| e(&x))?;
        let lie = |l: Option<Lie>| match l {
            Some(Lie::Front) => 1,
            Some(Lie::Side) => 2,
            _ => 0,
        };
        if was != b.now {
            match (was, b.now) {
                (_, Now::GettingUp) => tally.began[lie(b.lay)] += 1,
                (Now::GettingUp, Now::Skill) => tally.stood[lie(b.lay)] += 1,
                _ => {}
            }
            was = b.now;
        }
        let _ = world.step(DT).map_err(|x| e(&x))?;
    }
    tally.falls = b.falls;
    let state = State::read(&world, &body);
    tally.up_at_end = b.now == Now::Skill && standing(&state, head_up);
    if let Some((t0, p0)) = cut_from {
        tally.went = (state.pos[h::PELVIS] - p0).z;
        tally.face_down = down_ticks as f32 * DT / (secs - t0).max(DT);
    }
    Ok(tally)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let model = args
        .first()
        .ok_or("brain_trials MODEL [SKILL=NAME ...] [shoves[=MODES]] [switches[=walk]]")?
        .clone();
    let root = repo_root();
    let (mut file, _) = brain::load(&root, &model)?;
    let mut threads = 3usize;
    let mut phases = 8usize;
    let mut shoves: Option<Vec<Mode>> = None;
    let mut switches: Option<bool> = None;
    let mut cuts = false;
    let mut cut_as = String::new();
    for a in &args[1..] {
        let (k, v) = a.split_once('=').unwrap_or((a.as_str(), ""));
        let set = |slot: &mut Option<String>| *slot = Some(v.to_string());
        match k {
            "idle" => set(&mut file.idle),
            "walk" => set(&mut file.walk),
            "run" => set(&mut file.run),
            "getup" => set(&mut file.getup),
            "getup_front" => set(&mut file.getup_front),
            "getup_side" => set(&mut file.getup_side),
            "crawl" => set(&mut file.crawl),
            "threads" => threads = v.parse()?,
            "phases" => phases = v.parse()?,
            "shoves" => {
                shoves = Some(if v.is_empty() {
                    vec![Mode::Idle, Mode::Walk, Mode::Run]
                } else {
                    v.split(',')
                        .map(|m| Mode::parse(m).ok_or(format!("no mode {m}")))
                        .collect::<Result<_, _>>()?
                })
            }
            "switches" => switches = Some(v == "walk"),
            "cuts" => {
                cuts = true;
                cut_as = v.to_string();
            }
            _ => return Err(format!("what is {a}?").into()),
        }
    }
    let named = file.skills()?;
    println!(
        "{model}: idle {:?}, walk {:?}, run {:?}, getup {:?}, front {:?}, side {:?}",
        named.feet.map(|f| f[0]),
        named.feet.map(|f| f[1]),
        named.feet.map(|f| f[2]),
        named.feet.map(|f| f[3]),
        named.feet.map(|f| f[4]),
        named.side
    );
    let load = |n: &str| Policy::load(&root.join(gmat::scenario::policy_path(&model, n)));
    let feet: Vec<Policy> = named
        .feet
        .ok_or("a brain on its feet")?
        .iter()
        .map(|n| load(n))
        .collect::<Result<_, _>>()?;
    let side_policy = named.side.map(load).transpose()?;
    let skills = brain::Skills {
        feet: Some([&feet[0], &feet[1], &feet[2], &feet[3], &feet[4]]),
        side: side_policy.as_ref(),
        crawl: None,
    };
    let side = side_policy
        .as_ref()
        .map(|s| brain::Side::new(s, &feet[3], &feet[4]))
        .transpose()?;

    // The runs to make: (group, label, first mode, switch, shove, seconds, cut).
    type Run = (
        String,
        String,
        Mode,
        Option<(f32, Mode)>,
        Option<(f32, Vec3)>,
        f32,
        Option<(f32, (&'static str, &'static str))>,
    );
    let mut runs: Vec<Run> = Vec::new();
    if let Some(modes) = &shoves {
        for &m in modes {
            for &s in &STRENGTHS {
                for d in 0..8 {
                    let a = d as f32 * std::f32::consts::FRAC_PI_4;
                    let imp = Vec3::new(a.sin() * s, 40.0, a.cos() * s);
                    runs.push((
                        format!("shoves {} {s:.0}", m.word()),
                        format!("shove {} {s:.0} {}°", m.word(), d * 45),
                        m,
                        None,
                        Some((SHOVE_AT, imp)),
                        SHOVE_SECS,
                        None,
                    ));
                }
            }
        }
    }
    if let Some(walk_only) = switches {
        let gaits = [Mode::Idle, Mode::Walk, Mode::Run];
        for &a in &gaits {
            for &b in &gaits {
                if a == b || (walk_only && a != Mode::Walk && b != Mode::Walk) {
                    continue;
                }
                for k in 0..phases {
                    let at = SWITCH_AT + k as f32 / phases as f32;
                    runs.push((
                        format!("switch {} to {}", a.word(), b.word()),
                        format!("switch {} to {} at {at:.3}", a.word(), b.word()),
                        a,
                        Some((at, b)),
                        None,
                        at + AFTER,
                        None,
                    ));
                }
            }
        }
    }
    if cuts {
        let mirror = cut_as.contains("mirror") || cut_as.contains("other");
        for (into, crawler) in CUTS
            .iter()
            .chain(MIRRORED.iter().filter(|_| mirror))
            .copied()
        {
            for k in 0..8 {
                let at = SWITCH_AT + k as f32 / 8.0;
                runs.push((
                    format!("cut {into}"),
                    format!("cut {into} at {at:.3}"),
                    Mode::Walk,
                    None,
                    None,
                    at + CUT_SECS,
                    Some((at, (into, crawler))),
                ));
            }
        }
    }
    let results: Mutex<Vec<Option<Tally>>> = Mutex::new(vec![None; runs.len()]);
    let next = Mutex::new(0usize);
    std::thread::scope(|scope| {
        for _ in 0..threads.max(1) {
            scope.spawn(|| {
                loop {
                    let i = {
                        let mut n = next.lock().expect("the counter");
                        let i = *n;
                        *n += 1;
                        i
                    };
                    let Some((_, _, first, switch, shove, secs, cut)) = runs.get(i) else {
                        break;
                    };
                    let got = trial(
                        &model,
                        skills,
                        side.as_ref(),
                        *first,
                        *switch,
                        *shove,
                        *secs,
                        *cut,
                        &cut_as,
                    );
                    match got {
                        Ok(t) => results.lock().expect("the results")[i] = Some(t),
                        Err(e) => eprintln!("run {i}: {e}"),
                    }
                }
            });
        }
    });
    let results = results.into_inner()?;
    // Per run, then totals per kind of run.
    let mut groups: Vec<(String, Vec<Tally>)> = Vec::new();
    for ((group, label, ..), t) in runs.iter().zip(&results) {
        let Some(t) = t else { continue };
        if label.starts_with("cut") {
            println!(
                "{label:<40} went {:+.2} m, face down {:.0}% of the time, falls {}, up at end {}",
                t.went,
                t.face_down * 100.0,
                t.falls,
                t.up_at_end
            );
        }
        println!(
            "{label:<32} falls {}  got up {}/{} (back {}/{}, front {}/{}, side {}/{})  up at end {}",
            t.falls,
            t.stood.iter().sum::<u32>(),
            t.began.iter().sum::<u32>(),
            t.stood[0],
            t.began[0],
            t.stood[1],
            t.began[1],
            t.stood[2],
            t.began[2],
            t.up_at_end
        );
        let group = group.clone();
        match groups.iter_mut().find(|(g, _)| *g == group) {
            Some((_, v)) => v.push(*t),
            None => groups.push((group, vec![*t])),
        }
    }
    println!("\ntotals:");
    let mut all_shoves = Tally::default();
    let mut shove_runs = 0;
    for (g, v) in &groups {
        let falls: u32 = v.iter().map(|t| t.falls).sum();
        let up = v.iter().filter(|t| t.up_at_end).count();
        let unfallen = v.iter().filter(|t| t.falls == 0).count();
        let began: u32 = v.iter().map(|t| t.began.iter().sum::<u32>()).sum();
        let stood: u32 = v.iter().map(|t| t.stood.iter().sum::<u32>()).sum();
        if g.starts_with("cut") {
            let n = v.len() as f32;
            let went: Vec<String> = v.iter().map(|t| format!("{:+.1}", t.went)).collect();
            println!(
                "  {g:<30} went {} m (mean {:+.2}), face down {:.0}% of the time, over 1 m in {} of {}, falls {falls}, on its feet at the end {up}",
                went.join(" "),
                v.iter().map(|t| t.went).sum::<f32>() / n,
                v.iter().map(|t| t.face_down).sum::<f32>() / n * 100.0,
                v.iter().filter(|t| t.went > 1.0).count(),
                v.len()
            );
        } else if g.starts_with("switch") {
            println!(
                "  {g:<24} did not fall in {unfallen} of {} (falls {falls})",
                v.len()
            );
        } else {
            println!(
                "  {g:<24} {} runs: falls {falls}, got up {stood} of {began}, on its feet at the end {up}",
                v.len()
            );
            shove_runs += v.len();
            all_shoves.falls += falls;
            for t in v {
                for k in 0..3 {
                    all_shoves.began[k] += t.began[k];
                    all_shoves.stood[k] += t.stood[k];
                }
            }
        }
    }
    if shove_runs > 0 {
        let up: usize = groups
            .iter()
            .filter(|(g, _)| g.starts_with("shoves"))
            .map(|(_, v)| v.iter().filter(|t| t.up_at_end).count())
            .sum();
        let a = all_shoves;
        println!(
            "  all {shove_runs} shoves: falls {}, got up {} of {} (back {}/{}, front {}/{}, side {}/{}), on its feet at the end {up}",
            a.falls,
            a.stood.iter().sum::<u32>(),
            a.began.iter().sum::<u32>(),
            a.stood[0],
            a.began[0],
            a.stood[1],
            a.began[1],
            a.stood[2],
            a.began[2],
        );
    }
    Ok(())
}
