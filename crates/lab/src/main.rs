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
            "wiggle" => wiggle::run(args.get(1).map(String::as_str)),
            // D-29: a learned spider walking a set course, into a replay for the lab's page
            // (`lab spider-replay POLICY.gmpl [DIR]`; DIR demo/replays by default)
            "spider-replay" => {
                let file = args
                    .get(1)
                    .ok_or("spider-replay: which policy? `spider-replay <file.gmpl> [dir]`")?;
                let policy = policy::Policy::load(std::path::Path::new(file))?;
                let dir = args
                    .get(2)
                    .map(std::path::PathBuf::from)
                    .unwrap_or_else(|| lab::motion::repo_root().join("demo/replays"));
                let (rec, went) = lab::spider::replay(&policy, 5);
                let name = "spider-walk";
                let path = dir.join(format!("{name}.bin"));
                let bytes = rec.write(&path)?;
                let entry = serde_json::json!({
                    "id": name, "base": name, "run": 1, "title": "The spider walks (learned)",
                    "file": format!("{name}.bin"), "bytes": bytes, "frames": rec.frames(),
                    "blurb": format!("The car-sized spider (D-29), learned from scratch: told where to go and how fast, it walks a set course; it covered {went:.1} m."),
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
                            "crawl, 20 fresh episodes from the floor on {}: {:.2} m toward +Z in 10 s on average, paid {:.3} a decision",
                            policy.body_handle()?.name,
                            e.distance,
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
