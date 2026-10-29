//! Diagnostic: a get-up tracked with no correction (zero actions), from wherever the env
//! starts it (`LAB_RSI` for starts partway through the capture). Prints, per episode, the
//! highest pelvis while the chest is upright and the posture at the end.
use lab::env::{Env, Task};
use lab::learn::ACT_LEN;
use lab::policy::Mode;

fn main() {
    let n: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(12);
    for seed in 0..n {
        let mut env = Env::new(20_000 + seed, Task::GetUp, 2);
        env.set_mode(Mode::Track);
        let (start_tall, start_up) = env.posture_now();
        let (mut best, mut ticks) = (0.0f32, 0);
        loop {
            let s = env.step(&vec![0.0; ACT_LEN]);
            ticks += 1;
            let (tall, up) = env.posture_now();
            if up > 0.9 {
                best = best.max(tall);
            }
            if s.done {
                break;
            }
        }
        let (tall, up) = env.posture_now();
        println!(
            "start {start_tall:.2}/{start_up:.2}  highest upright {best:.2}  end {tall:.2}/{up:.2}  {:.1} s{}",
            ticks as f32 * 2.0 / 60.0,
            if env.got_up().is_some() {
                "  stood"
            } else {
                ""
            }
        );
    }
}
