//! `cargo run --release -p lab -- <scene>`: the measurements (`all`), the demo recorder
//! (`demo`), the learned body's checks (`learn`), a trained policy on its tests
//! (`policy <file.gmpl> [stand|climb|walk] [smooth=0.5]`) and a reference clip alone
//! (`track [stand|walk]`).

use lab::{climb, demo, diag, diag2, env, glue, horde, learn, policy, soft, stand, step, wiggle};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let scene = args.first().map_or("all", String::as_str);
    let run = |name: &str| -> Result<(), Box<dyn std::error::Error>> {
        println!("\n== {name} ==");
        match name {
            "stand" => stand::run(),
            "step" => step::run(),
            "climb" => climb::run(),
            "soft" => soft::run(),
            "horde" => horde::run(),
            "determinism" => horde::determinism(),
            "glue" => glue::run(),
            "diag" => diag::run(),
            "diag2" => diag2::run(),
            "learn" => learn_check(),
            // D-183: the robots' walks on their course (`lab march [STYLE] [BODY]`)
            "march" => lab::march::run(
                args.get(1).map(String::as_str),
                args.get(2).map(String::as_str),
            ),
            "march-test" => lab::march::test(args.get(1).map_or("lift", String::as_str)),
            "march-policy" => lab::march::policy_courses(
                args.get(1).map_or("", String::as_str),
                args.get(2).map(String::as_str),
            ),
            "march-search" => lab::march::search(
                args.get(1).map_or("march", String::as_str),
                args.get(2).and_then(|n| n.parse().ok()).unwrap_or(200),
                args.get(3).map(String::as_str),
            ),
            "wiggle" => wiggle::run(args.get(1).map(String::as_str)),
            // D-29: a spider walking a set course, into a replay for the lab's page
            // (`lab spider-replay WALKER [DIR] [ID]`; WALKER a policy file, or `gait` /
            // `gait:BUILD` for gmgof's walk alone, D-48; DIR demo/replays by default)
            "spider-replay" => {
                let what = args.get(1).ok_or(
                    "spider-replay: which walker? `spider-replay <file.gmpl|gait[:build]> [dir] [id]`",
                )?;
                let loaded;
                let walker = match spider_walker(what)? {
                    Ok(w) => w,
                    Err(p) => {
                        loaded = p;
                        lab::spider::Walker::Policy(&loaded)
                    }
                };
                let dir = args
                    .get(2)
                    .map(std::path::PathBuf::from)
                    .unwrap_or_else(|| lab::motion::repo_root().join("demo/replays"));
                std::fs::create_dir_all(&dir)?;
                let (rec, went, _) = lab::spider::replay(walker, 5);
                let (default_id, title, blurb) = match walker {
                    lab::spider::Walker::Gait(b) => (
                        "spider-gait-only",
                        "gmgof's spider walk on real legs, no learning".to_string(),
                        format!(
                            "The car-sized spider ({}) driven by gmgof's tetrapod walk alone (D-48): its motors aim for the old drawing, steered toward the way it is told; nothing learned. It covered {went:.1} m.",
                            b.name
                        ),
                    ),
                    lab::spider::Walker::Policy(p) if p.mode == lab::policy::Mode::Track => (
                        "spider-tetrapod",
                        "The spider walks gmgof's walk (learned correction)".to_string(),
                        format!(
                            "The car-sized spider ({}) on gmgof's tetrapod walk with a learned correction of {:.2} of each joint's travel (D-48). It covered {went:.1} m.",
                            p.body, p.share
                        ),
                    ),
                    lab::spider::Walker::Policy(_) => (
                        "spider-walk",
                        "The spider walks (learned)".to_string(),
                        format!(
                            "The car-sized spider (D-29), learned from scratch: told where to go and how fast, it walks a set course; it covered {went:.1} m."
                        ),
                    ),
                };
                let name = args.get(3).map_or(default_id, String::as_str);
                let path = dir.join(format!("{name}.bin"));
                let bytes = rec.write(&path)?;
                let entry = serde_json::json!({
                    "id": name, "base": name, "run": 1, "title": title,
                    "file": format!("{name}.bin"), "bytes": bytes, "frames": rec.frames(),
                    "blurb": blurb,
                    "body": "spider", "kind": "learned",
                    "camera": {"target": [0.0, 0.6, 0.0], "distance": 9.0, "height": 4.0, "follow": true},
                    "captions": serde_json::from_str::<serde_json::Value>(&rec.captions_json())?,
                });
                let mut scenes = lab::runs::scenes(&dir);
                match scenes.iter().position(|s| lab::runs::base_of(s) == name) {
                    Some(at) => scenes[at] = entry,
                    None => scenes.push(entry),
                }
                lab::runs::write_manifest(&dir, &scenes)?;
                println!(
                    "{name}: {} frames, {} KB, {went:.1} m covered -> {}",
                    rec.frames(),
                    bytes / 1024,
                    path.display()
                );
                Ok(())
            }
            // D-48: a spider walker told each speed straight ahead on a bare floor: what it
            // went, how high and level it held its body, how its feet slid, whether it fell
            // (`lab spider-trial WALKER [SECS]`)
            "spider-trial" => {
                let what = args.get(1).ok_or(
                    "spider-trial: which walker? `spider-trial <file.gmpl|gait[:build]> [secs]`",
                )?;
                let loaded;
                let walker = match spider_walker(what)? {
                    Ok(w) => w,
                    Err(p) => {
                        loaded = p;
                        lab::spider::Walker::Policy(&loaded)
                    }
                };
                let secs: f32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(10.0);
                let build = walker.env(5).spider().build;
                println!(
                    "{what}: build {} ({:.0} kg: body {:.0}, legs {:.0}), 2 s to start, then {secs} s",
                    build.name,
                    build.mass(),
                    build.ceph_mass + build.abd_mass,
                    build.mass() - build.ceph_mass - build.abd_mass
                );
                println!(
                    "  asked  went across | height  least | tilt  most | feet down  slip  >0.25 | pose err (swing lift knee) | bend | fell"
                );
                for speed in [0.0, 0.25, 0.5, 0.75, 1.0] {
                    for seed in [5u64, 6] {
                        let t = lab::spider::trial(walker, seed, speed, 2.0, secs);
                        println!(
                            "  {:5.2} {:5.2} {:6.2} | {:6.2} {:6.2} | {:4.1} {:5.1} | {:9.1} {:5.2} {:5.2} | {:7.3} ({:.3} {:.3} {:.3}) | {:4.1} | {}",
                            t.asked,
                            t.went,
                            t.across,
                            t.height,
                            t.lowest,
                            t.tilt,
                            t.tilt_most,
                            t.planted,
                            t.slip,
                            t.sliding,
                            t.pose_err,
                            t.pose_kind[0],
                            t.pose_kind[1],
                            t.pose_kind[2],
                            t.bend,
                            t.fell.map_or("no".to_string(), |s| format!("at {s:.1} s"))
                        );
                    }
                }
                Ok(())
            }
            // D-187's addition: the spider's climb onto a wall, `lab::spider_wall`: N episodes
            // (12 unless given) from seed S (9000) driven by a climbing policy or the hand-written
            // climb alone (`ref`); each episode's line and the summary
            // (`lab spider-climb <file.gmpl|ref> [N] [S]`; `LAB_CLIMB_*` set the walls)
            "spider-climb" => {
                let what = args.get(1).ok_or(
                    "spider-climb: which? `spider-climb <file.gmpl|ref> [episodes] [seed]`",
                )?;
                let n: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(12);
                let seed: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(9000);
                let loaded = if what == "ref" {
                    None
                } else {
                    let p = policy::Policy::load(std::path::Path::new(what))?;
                    if (p.act_len != lab::spider::ACT_LEN
                        && p.act_len != lab::spider::ACT_LEN + lab::spider::LEGS)
                        || p.obs_len != lab::spider_wall::OBS_LEN
                    {
                        return Err(format!(
                            "{what}: {} in, {} out: not a climbing spider's ({} in, {} out)",
                            p.obs_len,
                            p.act_len,
                            lab::spider_wall::OBS_LEN,
                            lab::spider::ACT_LEN
                        )
                        .into());
                    }
                    Some(p)
                };
                let trace = std::env::var("LAB_CLIMB_TRACE").is_ok_and(|v| v == "1");
                let runs = lab::spider_wall::measure(loaded.as_ref(), seed, n, trace);
                let t = |x: Option<f32>| x.map_or("-".to_string(), |s| format!("{s:.1} s"));
                for (k, c) in runs.iter().enumerate() {
                    println!(
                        "  episode {k}: a wall {:.1} m tall {:.1} m ahead{}, turned {:.2} rad{}: on the face {}, up 1.5 m {}, onto the deck {}, rose {:.2} m at most{}; return {:.1}",
                        c.wall.high,
                        c.wall.ahead,
                        if c.wall.deck { " with a deck" } else { "" },
                        c.wall.turn,
                        if c.wall.mount { "" } else { ", no mount" },
                        t(c.on_at),
                        t(c.up_at),
                        t(c.deck_at),
                        c.most,
                        if c.fell { ", fell" } else { "" },
                        c.ret
                    );
                    println!(
                        "    its whole body (the lower part's middle) each second: {}; {:.1} s at {} m or more{}, the most held 3 s {:.2} m, {} at the end",
                        c.trace
                            .iter()
                            .map(|h| format!("{h:.1}"))
                            .collect::<Vec<_>>()
                            .join(" "),
                        c.high_secs,
                        lab::spider_wall::HIGH_UP,
                        if c.fell_off {
                            ", fell off the face"
                        } else {
                            ""
                        },
                        lab::spider_wall::held_for(&c.trace, 3),
                        if c.down { "down" } else { "up" }
                    );
                }
                let on: Vec<f32> = runs.iter().filter_map(|c| c.on_at).collect();
                let up = runs.iter().filter(|c| c.up_at.is_some()).count();
                let decks = runs.iter().filter(|c| c.wall.deck).count();
                let deck = runs.iter().filter(|c| c.deck_at.is_some()).count();
                let fell = runs.iter().filter(|c| c.fell).count();
                let most = runs.iter().map(|c| c.most).sum::<f32>() / runs.len().max(1) as f32;
                let ret = runs.iter().map(|c| c.ret).sum::<f32>() / runs.len().max(1) as f32;
                let nn = runs.len().max(1) as f32;
                let high = runs.iter().map(|c| c.high_secs).sum::<f32>() / nn;
                let high_any = runs.iter().filter(|c| c.high_secs > 0.0).count();
                let held = runs
                    .iter()
                    .map(|c| lab::spider_wall::held_for(&c.trace, 3))
                    .sum::<f32>()
                    / nn;
                let held_up = runs
                    .iter()
                    .filter(|c| {
                        lab::spider_wall::held_for(&c.trace, 3) >= lab::spider_wall::HIGH_UP
                    })
                    .count();
                let down = runs.iter().filter(|c| c.down).count();
                println!(
                    "spider-climb, {n} episodes: on the face in {} (mean {:.1} s), up 1.5 m in {up}, onto the deck in {deck} of {decks}, fell in {fell}, rose {most:.2} m on average; mean return {ret:.1}; the whole body {} m up {high:.1} s on average (in {high_any}), held 3 s at {} m or more in {held_up} (the most held 3 s {held:.2} m on average), down at the end in {down}",
                    on.len(),
                    on.iter().sum::<f32>() / on.len().max(1) as f32,
                    lab::spider_wall::HIGH_UP,
                    lab::spider_wall::HIGH_UP
                );
                Ok(())
            }
            "policy" => {
                let file = args
                    .get(1)
                    .ok_or("policy: which file? `policy <file.gmpl> [stand|climb]`")?;
                let policy = policy::Policy::load(std::path::Path::new(file))?;
                println!(
                    "{file}: {} in, {} out, repeat {}, {:?}, {} layers",
                    policy.obs_len,
                    policy.act_len,
                    policy.repeat,
                    policy.mode,
                    policy.layers.len()
                );
                let task = args
                    .iter()
                    .skip(2)
                    .find_map(|s| env::Task::parse(s))
                    .unwrap_or(env::Task::Stand);
                let smooth = args
                    .iter()
                    .skip(2)
                    .find_map(|s| s.strip_prefix("smooth=").and_then(|v| v.parse().ok()))
                    .unwrap_or(1.0f32);
                if smooth < 1.0 {
                    println!("targets low-passed: {smooth} of the way each decision");
                }
                match task {
                    env::Task::Stand => {
                        println!(
                            "stillness, unshoved: {}",
                            learn::stillness(&policy, smooth)?
                        );
                        println!("stillness by hand:   {}", learn::stillness_by_hand()?);
                        let survived = learn::ladder(&policy, smooth, true, None)?;
                        println!("largest shove survived: {survived:.0} N·s");
                        let e = learn::episodes(&policy, smooth, task, 20);
                        println!(
                            "training task, 20 fresh episodes with shoves of 20 to 120 N·s every 2 s: {} of 20 stood the full 10 s, mean {:.1} s",
                            e.full, e.mean_secs
                        );
                    }
                    env::Task::Climb => {
                        let e = learn::episodes(&policy, smooth, task, 20);
                        println!(
                            "climb, 20 fresh episodes: climbed {} of 20 (both feet on the step, upright), {} stood the full 10 s, mean {:.1} s",
                            e.climbed, e.full, e.mean_secs
                        );
                        // (D-108: the step's height and how far off it starts, and the two
                        // together, climbed and still up at the end)
                        let high = env::step_heights().map_or(step::STEP_HEIGHT, |(low, _)| low);
                        let (near, span) = env::step_fronts().unwrap_or((step::STEP_FRONT, 0.0));
                        println!(
                            "the step {high:.2} m high, its face {near:.2} to {:.2} m ahead at the start: climbed and still up at 10 s in {} of 20",
                            near + span,
                            e.climbed_up
                        );
                    }
                    env::Task::Walk => {
                        if policy.mode == policy::Mode::Track {
                            let clip = policy.clip_handle()?.unwrap_or_else(|| task.clip());
                            println!(
                                "tracking {} with a correction share of {:.2} on {}",
                                clip.name(),
                                policy.share,
                                policy.body_handle()?.name
                            );
                        }
                        let e = learn::episodes(&policy, smooth, task, 20);
                        println!("walk, 20 fresh episodes: {}", walked(&e));
                        if e.kerbs > 0 {
                            // (LAB_KERBS, LAB_KERB_HEIGHTS: D-98's step-up measured in the lab)
                            println!(
                                "a kerb's slab across the way in {} of 20: both feet up on it, upright, in {}",
                                e.kerbs, e.climbed
                            );
                        }
                        if e.slopes > 0 {
                            // (LAB_SLOPES, LAB_SLOPE_GRADES, LAB_SLOPE_STEEP: D-186's addition)
                            let (low, span) = env::slope_grades();
                            let (steep, top) = env::slope_steep();
                            println!(
                                "on a slope in {} of 20 (grades {:.3} to {:.3}, {:.0}% up to {:.3}): stayed up the full 10 s in {}, mean {:.2} m forward",
                                e.slopes,
                                low,
                                low + span,
                                steep * 100.0,
                                top,
                                e.slopes_full,
                                e.slopes_distance
                            );
                        }
                    }
                    env::Task::Bite => {
                        // (D-185: `LAB_BITE_KIND` for one kind of target; else drawn)
                        let e = learn::episodes(&policy, smooth, task, 20);
                        println!(
                            "bite, 20 fresh episodes ({}): bitten in {} of 20, mean {:.1} s to the first bite, {} bites in all; its head touched them in {}; {} stayed up the full 10 s, mean {:.1} s",
                            std::env::var("LAB_BITE_KIND").unwrap_or_else(|_| "any target".into()),
                            e.bitten,
                            e.bite_secs,
                            e.bites,
                            e.touched,
                            e.full,
                            e.mean_secs
                        );
                    }
                    env::Task::Steer => {
                        if policy.mode == policy::Mode::Track {
                            let clip = policy.clip_handle()?.unwrap_or_else(|| task.clip());
                            println!(
                                "steering on {} with a correction share of {:.2} on {}",
                                clip.name(),
                                policy.share,
                                policy.body_handle()?.name
                            );
                        }
                        let e = learn::episodes(&policy, smooth, task, 20);
                        println!(
                            "steer, 20 fresh episodes of commands redrawn every 2.5 to 4 s: {} of 20 stayed up the full 10 s, mean {:.1} s; speed off the command by {:.2} m/s, facing off by {:.2} rad",
                            e.full, e.mean_secs, e.steer_speed_error, e.steer_turn_error
                        );
                    }
                    env::Task::GetUp => {
                        if policy.mode == policy::Mode::Track {
                            println!(
                                "getting up with a correction share of {:.2} on {}",
                                policy.share,
                                policy.body_handle()?.name
                            );
                        }
                        let e = learn::episodes(&policy, smooth, task, 20);
                        println!(
                            "getup, 20 fresh episodes from the floor: {} of 20 got to their feet, mean {:.1} s to stand; {} stayed up to the end, mean {:.1} s",
                            e.stood, e.stood_secs, e.full, e.mean_secs
                        );
                    }
                    env::Task::Crawl => {
                        let e = learn::episodes(&policy, smooth, task, 20);
                        println!(
                            "crawl, 20 fresh episodes from the floor on {}: {:.2} m toward {} in 10 s on average, paid {:.3} a decision",
                            policy.body_handle()?.name,
                            e.distance,
                            if env::crawl_aim() { "its way" } else { "+Z" },
                            e.pay
                        );
                    }
                }
                if policy.mode == policy::Mode::Track {
                    let e = learn::episodes(&policy, smooth, task, 20);
                    println!(
                        "pose error against the clip: {:.3} rad rms over the episodes",
                        e.pose_error.sqrt()
                    );
                }
                Ok(())
            }
            "track" => {
                // The clip alone, no policy: what animation does by itself when the body
                // is physical. The baseline a tracking policy has to beat.
                let task = args
                    .iter()
                    .skip(1)
                    .find_map(|s| env::Task::parse(s))
                    .unwrap_or(env::Task::Walk);
                let driver = learn::Driver::Nobody {
                    mode: policy::Mode::Track,
                    repeat: 2,
                };
                let e = learn::episodes_under(driver, 1.0, task, 20);
                println!(
                    "{task:?} clip alone ({}), 20 fresh episodes: {}; pose error {:.3} rad rms",
                    task.clip().name(),
                    walked(&e),
                    e.pose_error.sqrt()
                );
                Ok(())
            }
            "demo" => {
                let out =
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/replays");
                demo::run(&out)
            }
            other => Err(format!("no scene named {other}").into()),
        }
    };
    if scene == "all" {
        for name in [
            "stand",
            "step",
            "climb",
            "soft",
            "glue",
            "determinism",
            "horde",
        ] {
            run(name)?;
        }
        Ok(())
    } else {
        run(scene)
    }
}

/// One line of what fresh episodes did on their feet.
fn walked(e: &learn::Episodes) -> String {
    format!(
        "{} of 20 stayed up the full 10 s, mean {:.1} s, mean {:.2} m forward ({:.2} m/s)",
        e.full,
        e.mean_secs,
        e.distance,
        e.distance / e.mean_secs.max(0.01)
    )
}

/// The learned body on one thread: the widths, that two seeds agree, and how fast one env
/// steps on random targets.
fn learn_check() -> Result<(), Box<dyn std::error::Error>> {
    println!(
        "observation {} numbers, action {}",
        learn::OBS_LEN,
        learn::ACT_LEN
    );
    for task in [env::Task::Stand, env::Task::Climb] {
        let mut a = env::Env::new(11, task, 2);
        let mut b = env::Env::new(11, task, 2);
        let mut same = true;
        let start = std::time::Instant::now();
        let mut decisions = 0u32;
        let mut episodes = 0u32;
        let mut returns = 0.0f32;
        let mut r = 0u32;
        while start.elapsed().as_secs_f32() < 2.0 {
            r += 1;
            let act: Vec<f32> = (0..learn::ACT_LEN)
                .map(|k| (((k as u32 * 31 + r * 7) % 17) as f32 / 8.0) - 1.0)
                .collect();
            let sa = a.step(&act);
            let sb = b.step(&act);
            same &= sa.obs == sb.obs && sa.reward == sb.reward;
            decisions += 1;
            returns += sa.reward;
            if sa.done {
                episodes += 1;
                a.reset(100 + episodes as u64);
                b.reset(100 + episodes as u64);
            }
        }
        let secs = start.elapsed().as_secs_f32();
        println!(
            "{task:?}: {} decisions/s on one thread ({} ticks/s), {episodes} episodes of random targets, mean reward {:.2}/tick, two seeds agree: {same}",
            (decisions as f32 / secs) as u32,
            (decisions as f32 * 2.0 / secs) as u32,
            returns / decisions as f32
        );
    }
    Ok(())
}

/// A spider walker named on the command line: `gait` or `gait:BUILD` for gmgof's walk alone
/// (`Ok`), or a policy file to load (`Err` carries it, for the caller to borrow).
fn spider_walker(
    what: &str,
) -> Result<Result<lab::spider::Walker<'static>, policy::Policy>, Box<dyn std::error::Error>> {
    if let Some(rest) = what.strip_prefix("gait") {
        let name = rest.strip_prefix(':').unwrap_or("spider-gait");
        let build = lab::spider::Build::from_name(name)
            .ok_or_else(|| format!("no spider build {name:?}"))?;
        return Ok(Ok(lab::spider::Walker::Gait(build)));
    }
    Ok(Err(policy::Policy::load(std::path::Path::new(what))?))
}
