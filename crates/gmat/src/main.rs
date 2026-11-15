//! `gmat`: the kit's command line. Scenarios first (D-14): small worlds in text files, run
//! headless, judged, and recorded for the lab page.
//!
//!     gmat check [FILE...]            # every problem in each file (scenario, vehicle, thing or
//!                                     # a screen's animation, `screens/*.txt`, D-178);
//!                                     # a thing is also built, dropped from 2 m and timed
//!     gmat run [FILE...] [--publish]  # run, judge, record; all of scenarios/ when no file
//!     gmat run FILE --trace=bike.lean,bike.steer [--every=0.1]
//!                                     # and print those quantities as it runs
//!
//! A run ends pass, fail or review (its checks held, and it asks a person a question). The
//! replays go to demo/replays as `test-<name>.bin`, listed in the lab's manifest under the
//! kind "test"; `--publish` copies them to the darkoak lab page. The exit code is 1 when
//! any scenario failed or would not load.

use gmat::{anim, expr, run, scenario, thing, vehicle};

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use lab::motion::repo_root;
use lab::runs;
use run::Verdict;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else {
        eprintln!(
            "usage: gmat check [FILE...] | gmat run [FILE...] [--publish] [--trace=Q,Q --every=S]"
        );
        return ExitCode::from(2);
    };
    let publish = args.iter().any(|a| a == "--publish");
    let flag = |name: &str| {
        args.iter()
            .find_map(|a| a.strip_prefix(&format!("--{name}=")).map(str::to_string))
    };
    let trace = match flag("trace") {
        None => None,
        // The quantities as an expression whose leaves are them, for its report of values.
        Some(qs) => match expr::Expr::parse(
            &qs.split(',')
                .map(|q| format!("{q} == {q}"))
                .collect::<Vec<_>>()
                .join(" and "),
        ) {
            Ok(of) => Some(run::Trace {
                of,
                every: flag("every").and_then(|s| s.parse().ok()).unwrap_or(0.1),
            }),
            Err(e) => {
                eprintln!("gmat: --trace: {e}");
                return ExitCode::from(2);
            }
        },
    };
    let mut files: Vec<PathBuf> = args[1..]
        .iter()
        .filter(|a| !a.starts_with("--"))
        .map(PathBuf::from)
        .collect();
    if files.is_empty() {
        files = all_scenarios();
    }
    match cmd.as_str() {
        "check" => check(&files),
        "run" => run_all(&files, publish, trace.as_ref()),
        _ => {
            eprintln!("gmat: unknown command {cmd:?}");
            ExitCode::from(2)
        }
    }
}

fn all_scenarios() -> Vec<PathBuf> {
    let root = repo_root();
    let dir = root.canonicalize().unwrap_or(root).join("scenarios");
    let mut out: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "toml"))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// A path as short as it can be shown: under the working directory when it is.
fn shown(p: &Path) -> String {
    std::env::current_dir()
        .ok()
        .and_then(|d| p.strip_prefix(d).ok().map(|r| r.display().to_string()))
        .unwrap_or_else(|| p.display().to_string())
}

fn check(files: &[PathBuf]) -> ExitCode {
    let mut bad = 0;
    for f in files {
        // A vehicle file is checked as one.
        if std::fs::read_to_string(f).is_ok_and(|t| t.contains("[chassis]")) {
            match vehicle::load(f) {
                Ok(v) => {
                    let mass = v.chassis.mass + v.panels.iter().map(|p| p.mass).sum::<f32>();
                    println!(
                        "{}: ok, {} ({mass:.0} kg, {} panels): {}",
                        shown(f),
                        v.name,
                        v.panels.len(),
                        v.about
                    );
                }
                Err(errors) => {
                    bad += 1;
                    println!("{}: {} problem(s)", shown(f), errors.len());
                    for e in errors {
                        println!("  - {e}");
                    }
                }
            }
            continue;
        }
        // A screen's animation, its fonts or the robots' messages (D-178): `screens/*.txt`.
        if f.extension().is_some_and(|x| x == "txt")
            && f.parent()
                .and_then(|d| d.file_name())
                .is_some_and(|d| d == "screens")
        {
            let name = f
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let text = std::fs::read_to_string(f).unwrap_or_default();
            let said = match name.as_str() {
                "font" => anim::parse_fonts(&text).map(|fs| {
                    format!(
                        "{} font(s): {}",
                        fs.len(),
                        fs.iter()
                            .map(|(n, f)| format!(
                                "{n} ({} glyphs, {} high)",
                                f.glyphs.len(),
                                f.height
                            ))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }),
                "broadcast" => anim::parse_messages(&text).map(|m| format!("{} messages", m.len())),
                _ => anim::parse(&text, &name).map(|a| {
                    format!(
                        "{} ({} by {}, {} frames, {:.1} s{}): {}",
                        a.name,
                        a.cols,
                        a.lines,
                        a.frames.len(),
                        a.ms() as f32 / 1000.0,
                        if a.looped { ", looping" } else { "" },
                        a.about
                    )
                }),
            };
            match said {
                Ok(s) => println!("{}: ok, {s}", shown(f)),
                Err(errors) => {
                    bad += 1;
                    println!("{}: {} problem(s)", shown(f), errors.len());
                    for e in errors {
                        println!("  - {e}");
                    }
                }
            }
            continue;
        }
        // A thing file (D-127) is checked, then dropped from 2 m onto a floor and measured.
        if std::fs::read_to_string(f).is_ok_and(|t| t.contains("[[part]]")) {
            match thing::load(f) {
                Ok(t) => {
                    println!(
                        "{}: ok, {} ({}): {}",
                        shown(f),
                        t.name,
                        t.summary(),
                        t.about
                    );
                    match thing::trial(&t) {
                        Ok(tr) => println!("  {}", tr.words()),
                        Err(e) => {
                            bad += 1;
                            println!("  the trial failed: {e}");
                        }
                    }
                }
                Err(errors) => {
                    bad += 1;
                    println!("{}: {} problem(s)", shown(f), errors.len());
                    for e in errors {
                        println!("  - {e}");
                    }
                }
            }
            continue;
        }
        match scenario::load(f) {
            Ok(c) => println!(
                "{}: ok ({} s, {} bodies, {} vehicles, {} props, {} actions, {} checks{})",
                shown(f),
                c.scenario.seconds,
                c.scenario.bodies.len(),
                c.scenario.vehicles.len(),
                c.scenario.boxes.len() + c.scenario.balls.len(),
                c.scenario.actions.len(),
                c.expects.len(),
                if c.scenario.review.is_some() {
                    ", for review"
                } else {
                    ""
                }
            ),
            Err(errors) => {
                bad += 1;
                println!("{}: {} problem(s)", shown(f), errors.len());
                for e in errors {
                    println!("  - {e}");
                }
            }
        }
    }
    if bad > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// A scenario's id on the page: `test-` and its file's stem.
fn scene_id(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let slug: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    format!("test-{slug}")
}

fn run_all(files: &[PathBuf], publish: bool, trace: Option<&run::Trace>) -> ExitCode {
    let out_dir = repo_root().join("demo/replays");
    let _ = std::fs::create_dir_all(&out_dir);
    let listed = runs::listed(&out_dir);
    let mut entries = Vec::new();
    let (mut pass, mut fail, mut review, mut broken) = (0, 0, 0, 0);
    for f in files {
        let checked = match scenario::load(f) {
            Ok(c) => c,
            Err(errors) => {
                broken += 1;
                println!("✗ {}: does not load", shown(f));
                for e in errors {
                    println!("  - {e}");
                }
                continue;
            }
        };
        let sc = &checked.scenario;
        let outcome = match run::run(&checked, trace) {
            Ok(o) => o,
            Err(e) => {
                broken += 1;
                println!("✗ {}: {e}", shown(f));
                continue;
            }
        };
        let mark = match outcome.verdict {
            Verdict::Pass => {
                pass += 1;
                "✓"
            }
            Verdict::Fail => {
                fail += 1;
                "✗"
            }
            Verdict::Review => {
                review += 1;
                "?"
            }
        };
        println!(
            "{mark} {} — {} ({:.2} ms a step)",
            sc.name,
            outcome.verdict.word(),
            outcome.step_ms
        );
        let mut lines = Vec::new();
        for j in &outcome.judged {
            let line = format!(
                "{} {} {}: {} at {:.2} s",
                if j.held { "✓" } else { "✗" },
                j.that,
                j.when.describe(),
                if j.values.is_empty() {
                    "unread".to_string()
                } else {
                    j.values.clone()
                },
                j.at
            );
            println!("    {line}");
            lines.push(line);
        }
        if let Some(q) = &sc.review {
            println!("    ? {q}");
            lines.push(format!("For review: {q}"));
        }
        let base = scene_id(f);
        let file = format!("{base}.bin");
        let path = out_dir.join(&file);
        let before = runs::digest(&path).ok();
        let bytes = match outcome.recorder.write(&path) {
            Ok(b) => b,
            Err(e) => {
                broken += 1;
                println!("    cannot write the replay: {e}");
                continue;
            }
        };
        let mut blurb = String::new();
        if !sc.about.is_empty() {
            blurb.push_str(&sc.about);
            blurb.push(' ');
        }
        blurb.push_str(&format!(
            "Scenario {}, {}: {}",
            f.file_name()
                .map(|n| n.to_string_lossy())
                .unwrap_or_default(),
            outcome.verdict.word(),
            lines.join("; ")
        ));
        let body = sc
            .bodies
            .first()
            .map(|b| scenario::model_path(&b.model))
            .unwrap_or_default();
        let (target, distance, height, follow) = outcome.camera;
        let captions: serde_json::Value =
            serde_json::from_str(&outcome.recorder.captions_json()).unwrap_or_default();
        // A recording unlike the one listed under this scenario's name is a new run.
        let digest = runs::digest(&path).unwrap_or_default();
        let run = runs::run_of(listed.get(&base), before.as_deref(), &digest);
        entries.push(serde_json::json!({
            "id": runs::id(&base, run),
            "base": base,
            "run": run,
            "digest": digest,
            "title": runs::title(&format!("{mark} {}", sc.name), run),
            "file": file,
            "text": format!("{base}.txt"),
            "bytes": bytes,
            "frames": outcome.recorder.frames(),
            "blurb": blurb,
            "body": body,
            "kind": "test",
            "verdict": outcome.verdict.word(),
            "clip": "",
            "reach": null,
            "clip_speed": null,
            "speed": null,
            "camera": {"target": target, "distance": distance, "height": height, "follow": follow},
            "captions": captions,
        }));
    }
    if let Err(e) = merge_manifest(&out_dir, entries) {
        println!("cannot update the manifest: {e}");
        broken += 1;
    }
    println!("{pass} pass, {fail} fail, {review} for review, {broken} broken");
    if publish {
        let ok = std::process::Command::new(repo_root().join("demo/publish-lab.sh"))
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            println!("publishing failed");
            broken += 1;
        }
    }
    if fail + broken > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// The lab's manifest with these scenarios' scenes in place of their last runs (by base
/// name), and
/// `tests.jsonl` beside it (every test scene, one a line) for `lab demo` to keep when it
/// rewrites the manifest.
fn merge_manifest(
    dir: &Path,
    entries: Vec<serde_json::Value>,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = dir.join("manifest.json");
    let mut scenes: Vec<serde_json::Value> = match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str::<serde_json::Value>(&text)?["scenes"]
            .as_array()
            .cloned()
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    let new_bases: Vec<&str> = entries.iter().map(runs::base_of).collect();
    scenes.retain(|s| !new_bases.contains(&runs::base_of(s)));
    scenes.extend(entries.iter().cloned());
    let lines: Vec<String> = scenes
        .iter()
        .filter(|s| s["kind"] == "test")
        .map(|s| s.to_string())
        .collect();
    std::fs::write(dir.join("tests.jsonl"), lines.join("\n") + "\n")?;
    runs::write_manifest(dir, &scenes)?;
    Ok(())
}
