//! The lab: headless physics scenes that measure what the engine does, and record what they
//! did as replays for the demo player. `cargo run --release -p lab -- all` runs the
//! measurements; `-- demo` records the demo scenes into `demo/replays`.

mod climb;
mod control;
mod demo;
mod diag;
mod diag2;
mod glue;
mod horde;
mod humanoid;
mod replay;
mod report;
mod soft;
mod stand;
mod step;
mod world;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let scene = std::env::args().nth(1).unwrap_or_else(|| "all".to_string());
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
        run(&scene)
    }
}
