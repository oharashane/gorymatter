//! The lab: headless physics scenes that measure what the engine does and record what they
//! did as replays for the demo player; the humanoid, its hand-written controllers, the
//! learned body and its training environment. `src/main.rs` runs the scenes; `src/bin/env.rs`
//! serves environments to the trainer in `train/`.

pub mod bite;
pub mod climb;
pub mod control;
pub mod crowd;
pub mod demo;
pub mod diag;
pub mod diag2;
pub mod env;
pub mod glue;
pub mod horde;
pub mod humanoid;
pub mod jobs;
pub mod learn;
pub mod march;
pub mod march_env;
pub mod motion;
pub mod policy;
pub mod replay;
pub mod report;
pub mod roadgen;
pub mod runs;
pub mod soft;
pub mod spider;
pub mod spider_climb;
pub mod spider_gait;
pub mod spider_wall;
pub mod stand;
pub mod step;
pub mod wiggle;
pub mod world;
