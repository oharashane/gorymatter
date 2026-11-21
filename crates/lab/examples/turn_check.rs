//! How often a policy turns a body lying on its back face down, and how fast (D-199's addition,
//! the halves' two-stage training): `turn_check <policy.gmpl> [secs] [episodes]`, the crawl knobs
//! and `LAB_BODIES` read from the environment (set `LAB_CRAWL_SUPINE=1` to start every episode on
//! the back). Face down is the chest's front pointing down past -0.7 (as `crawl_cost`). Prints
//! one line: face down within `secs` (3 unless given) in K of N episodes, the mean time of those
//! that did, and how many were face down at the end.

use glam::Vec3;
use lab::env::{Env, Task};
use lab::humanoid::{self as h, State};
use lab::policy::Policy;

fn main() {
    let path = std::env::args().nth(1).expect("a policy file");
    let secs: f32 = std::env::args()
        .nth(2)
        .map_or(3.0, |s| s.parse().expect("seconds"));
    let n: u64 = std::env::args()
        .nth(3)
        .map_or(20, |s| s.parse().expect("episodes"));
    let policy = Policy::load(std::path::Path::new(&path)).expect("a policy");
    let (mut within, mut sum, mut at_end) = (0u32, 0.0f32, 0u32);
    for i in 0..n {
        let mut env = Env::new(10_000 + i, Task::Crawl, policy.repeat);
        env.set_body(policy.body_handle().expect("its body"));
        env.set_mode(policy.mode);
        let mut pilot = lab::learn::Pilot::for_env(&policy, 1.0);
        let mut obs = env.observe();
        let (mut t, mut turned, mut last) = (0.0f32, None, 0.0f32);
        loop {
            let a = pilot.decide(&obs).to_vec();
            let s = env.step(&a);
            t += policy.repeat as f32 / 60.0;
            let st = State::read(&env.world, &env.body);
            last = (st.rot[h::CHEST] * Vec3::Z).y;
            if turned.is_none() && last < -0.7 {
                turned = Some(t);
            }
            if s.done {
                break;
            }
            obs = s.obs;
        }
        if let Some(at) = turned.filter(|&at| at <= secs) {
            within += 1;
            sum += at;
        }
        at_end += (last < -0.7) as u32;
    }
    println!(
        "{path}: face down within {secs} s in {within} of {n} (mean {:.1} s), face down at the end in {at_end} of {n}",
        if within > 0 {
            sum / within as f32
        } else {
            f32::NAN
        }
    );
}
