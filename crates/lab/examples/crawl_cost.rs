//! Diagnostic: a crawling policy from one start (`crawl_cost <policy.gmpl> [seed]`, the crawl
//! knobs read from the environment, e.g. `LAB_CRAWL_SUPINE=1` to start on the back). Prints
//! the mean joint speed, the waist's and the arms', where the chest faced (the mean, the end
//! and when it first faced down), and how far it went toward +Z.

use glam::Vec3;
use lab::env::{Env, Task};
use lab::humanoid::{self as h, State};
use lab::policy::Policy;
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let seed: u64 = std::env::args()
        .nth(2)
        .map_or(10_004, |s| s.parse().unwrap());
    let policy = Policy::load(std::path::Path::new(&path)).unwrap();
    let mut env = Env::new(seed, Task::Crawl, policy.repeat);
    env.set_body(policy.body_handle().unwrap());
    env.set_mode(policy.mode);
    let mut pilot = lab::learn::Pilot::for_env(&policy, 1.0);
    let mut obs = env.observe();
    let mut turned: Option<f32> = None;
    let mut last;
    let mut lead = 0.0f32;
    let (mut n, mut js, mut waist, mut belly, mut arms) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    loop {
        let a = pilot.decide(&obs).to_vec();
        let s = env.step(&a);
        let st = State::read(&env.world, &env.body);
        n += 1.0;
        js += st.joint_speed();
        waist += (st.ang[h::ABDOMEN] - st.ang[h::PELVIS]).length()
            + (st.ang[h::CHEST] - st.ang[h::ABDOMEN]).length();
        arms += [h::UPPER_ARM_L, h::FOREARM_L, h::UPPER_ARM_R, h::FOREARM_R]
            .iter()
            .map(|&i| (st.ang[i] - st.ang[h::PARTS[i].parent.unwrap() as usize]).length())
            .sum::<f32>()
            / 4.0;
        last = (st.rot[h::CHEST] * Vec3::Z).y;
        belly += last;
        lead += st.pos[h::HEAD].z - st.pos[h::PELVIS].z;
        if turned.is_none() && last < -0.7 {
            turned = Some(n * policy.repeat as f32 / 60.0);
        }
        if s.done {
            break;
        }
        obs = s.obs;
    }
    println!(
        "{path}: mean joint speed {:.2} rad/s, waist {:.2}, arm joints {:.2}, chest-front.y {:+.2} (end {:+.2}, face down from {}), went {:.2} m, head ahead of the pelvis {:+.2} m",
        js / n,
        waist / n,
        arms / n,
        belly / n,
        last,
        turned.map_or("never".into(), |t| format!("{t:.1} s")),
        env.went(),
        lead / n
    );
}
