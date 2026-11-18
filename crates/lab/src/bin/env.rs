//! The environment server for the trainer: N learned bodies in N headless worlds, stepped
//! side by side across the cores, spoken to over stdin and stdout in little-endian binary.
//!
//! The trainer writes a header — `u32` envs, `u32` task (0 stand, 1 climb, 2 walk, 3 steer,
//! 4 getup, 5 crawl, 6 the spider's walk, `lab::spider`: its build from `LAB_SPIDER_BODY`,
//! in track mode a correction of `LAB_SHARE` on gmgof's walk; 7 the black robots' walk,
//! `lab::march_env`, a correction of `LAB_SHARE` on `march::Walker`; 9 the spider's climb onto a
//! wall, `lab::spider_wall`, a correction of `LAB_SHARE` on the hand-written climb), `u32`
//! repeat (physics ticks per decision), `u32` mode (0 targets, 1 residual, 2 track), `u64`
//! seed — and reads `u32` obs_len, `u32` act_len, then
//! `envs × obs_len` f32: the first observations. Then, per round, it writes one `u8`
//! command: `1` step, followed by `envs × act_len` f32 targets in [-1, 1]; `2` reset every
//! env on a fresh seed; `0` quit. A step answers `envs × (obs_len + 2)` f32 — observation,
//! reward, done (0 or 1) — and an env that finished has already been reset: its observation
//! is its new episode's first. A reset answers `envs × obs_len`.
//!
//! Each world runs single-threaded on its worker's thread (`world::env_world`), so N worlds
//! on T threads are embarrassingly parallel and Jolt starts no threads of its own.
//!
//! `cargo run --release -p lab --bin env -- --bench [secs]` runs two envs a core on random
//! targets and prints the rate, which bounds everything the trainer can do.

use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, Sender, channel};

use lab::env::{Env, Step, Task};
use lab::march_env::TrooperEnv;
use lab::policy::Mode;
use lab::spider::SpiderEnv;
use lab::spider_wall::WallEnv;

/// What a worker steps: the humanoid on one of its tasks, or the spider (D-29).
#[derive(Clone, Copy, Debug)]
enum Which {
    Human(Task),
    Spider,
    /// The black robots' walk with a learned correction (D-183): its body `LAB_BODY`, its style
    /// `LAB_ROBOT_STYLE`, the correction's reach `LAB_SHARE`.
    Trooper,
    SpiderClimb,
}

impl Which {
    fn from_code(code: u32) -> Option<Self> {
        match code {
            6 => Some(Which::Spider),
            7 => Some(Which::Trooper),
            9 => Some(Which::SpiderClimb),
            c => Task::from_code(c).map(Which::Human),
        }
    }

    fn act_len(self) -> usize {
        match self {
            Which::Human(_) => lab::learn::ACT_LEN,
            Which::Spider => lab::spider::ACT_LEN,
            Which::SpiderClimb => lab::spider_wall::act_len(),
            Which::Trooper => lab::learn::ACT_LEN,
        }
    }
}

enum Gym {
    Human(Env),
    Spider(SpiderEnv),
    Trooper(Box<TrooperEnv>),
    SpiderClimb(Box<WallEnv>),
}

impl Gym {
    fn new(seed: u64, which: Which, repeat: u32, mode: Mode) -> Self {
        match which {
            Which::Human(task) => {
                let mut e = Env::new(seed, task, repeat);
                e.set_mode(mode);
                Gym::Human(e)
            }
            Which::Spider => Gym::Spider(SpiderEnv::with(
                seed,
                repeat,
                lab::spider::Build::from_env(),
                mode,
                lab::motion::default_share(),
            )),
            Which::Trooper => Gym::Trooper(Box::new(TrooperEnv::new(
                seed,
                repeat,
                lab::motion::default_share(),
            ))),
            Which::SpiderClimb => Gym::SpiderClimb(Box::new(WallEnv::with(
                seed,
                repeat,
                mode,
                lab::motion::default_share(),
            ))),
        }
    }

    fn observe(&self) -> Vec<f32> {
        match self {
            Gym::Human(e) => e.observe(),
            Gym::Spider(e) => e.observe(),
            Gym::Trooper(e) => e.observe(),
            Gym::SpiderClimb(e) => e.observe(),
        }
    }

    fn step(&mut self, act: &[f32]) -> Step {
        match self {
            Gym::Human(e) => e.step(act),
            Gym::Spider(e) => e.step(act),
            Gym::Trooper(e) => e.step(act),
            Gym::SpiderClimb(e) => e.step(act),
        }
    }

    fn reset(&mut self, seed: u64) -> Vec<f32> {
        match self {
            Gym::Human(e) => e.reset(seed),
            Gym::Spider(e) => e.reset(seed),
            Gym::Trooper(e) => e.reset(seed),
            Gym::SpiderClimb(e) => e.reset(seed),
        }
    }
}

enum Cmd {
    /// Targets for this worker's envs, in its own order.
    Step(Vec<Vec<f32>>),
    Reset,
    Quit,
}

struct Worker {
    to: Sender<Cmd>,
    from: Receiver<Vec<Vec<f32>>>,
    /// Which envs, in the order this worker answers.
    envs: Vec<usize>,
}

/// `n` envs dealt round-robin over `threads` workers.
fn spawn_workers(
    n: usize,
    threads: usize,
    task: Which,
    repeat: u32,
    mode: Mode,
    seed: u64,
) -> Vec<Worker> {
    (0..threads)
        .map(|w| {
            let mine: Vec<usize> = (w..n).step_by(threads).collect();
            let (to, cmds) = channel::<Cmd>();
            let (reply, from) = channel::<Vec<Vec<f32>>>();
            let ids = mine.clone();
            std::thread::spawn(move || {
                let mut envs: Vec<Gym> = ids
                    .iter()
                    .map(|i| Gym::new(seed + *i as u64, task, repeat, mode))
                    .collect();
                let mut seeds: Vec<u64> = ids.iter().map(|i| seed + *i as u64).collect();
                let _ = reply.send(envs.iter().map(|e| e.observe()).collect());
                while let Ok(cmd) = cmds.recv() {
                    let rows: Vec<Vec<f32>> = match cmd {
                        Cmd::Step(acts) => envs
                            .iter_mut()
                            .zip(seeds.iter_mut())
                            .zip(acts)
                            .map(|((env, seed), act)| {
                                let s = env.step(&act);
                                let mut row = if s.done {
                                    *seed += n as u64;
                                    env.reset(*seed)
                                } else {
                                    s.obs
                                };
                                row.push(s.reward);
                                row.push(if s.done { 1.0 } else { 0.0 });
                                row
                            })
                            .collect(),
                        Cmd::Reset => envs
                            .iter_mut()
                            .zip(seeds.iter_mut())
                            .map(|(env, seed)| {
                                *seed += n as u64;
                                env.reset(*seed)
                            })
                            .collect(),
                        Cmd::Quit => break,
                    };
                    if reply.send(rows).is_err() {
                        break;
                    }
                }
            });
            Worker {
                to,
                from,
                envs: mine,
            }
        })
        .collect()
}

/// One round: deal the command, gather the rows back into env order.
fn round(workers: &[Worker], n: usize, acts: Option<&[f32]>, act_len: usize) -> Vec<Vec<f32>> {
    for w in workers {
        let cmd = match acts {
            Some(a) => Cmd::Step(
                w.envs
                    .iter()
                    .map(|i| a[i * act_len..(i + 1) * act_len].to_vec())
                    .collect(),
            ),
            None => Cmd::Reset,
        };
        let _ = w.to.send(cmd);
    }
    gather(workers, n)
}

fn gather(workers: &[Worker], n: usize) -> Vec<Vec<f32>> {
    let mut rows: Vec<Vec<f32>> = vec![Vec::new(); n];
    for w in workers {
        let got = w.from.recv().expect("a worker answers");
        for (i, row) in w.envs.iter().zip(got) {
            rows[*i] = row;
        }
    }
    rows
}

fn threads_for(n: usize) -> usize {
    std::thread::available_parallelism()
        .map_or(1, |t| t.get())
        .min(n.max(1))
}

fn bench(secs: f32, task: Which, repeat: u32) {
    let threads = threads_for(usize::MAX);
    let n = threads * 2;
    let workers = spawn_workers(n, threads, task, repeat, Mode::Targets, 100);
    let first = gather(&workers, n);
    let obs_len = first[0].len();
    let act_len = task.act_len();
    let start = std::time::Instant::now();
    let mut decisions = 0u64;
    let mut episodes = 0u64;
    let mut r = 0u32;
    while start.elapsed().as_secs_f32() < secs {
        r += 1;
        let acts: Vec<f32> = (0..n * act_len)
            .map(|k| (((k as u32 * 31 + r * 7) % 17) as f32 / 8.0) - 1.0)
            .collect();
        let rows = round(&workers, n, Some(&acts), act_len);
        decisions += n as u64;
        episodes += rows.iter().filter(|row| row[obs_len + 1] > 0.5).count() as u64;
    }
    let secs = start.elapsed().as_secs_f32();
    for w in &workers {
        let _ = w.to.send(Cmd::Quit);
    }
    println!(
        "env bench: {n} envs on {threads} threads, {task:?}, obs {obs_len} act {act_len}, repeat {repeat}"
    );
    println!(
        "  {decisions} decisions in {secs:.1} s: {:.0} decisions/s, {:.0} physics ticks/s ({:.0} per thread), {episodes} episodes",
        decisions as f32 / secs,
        decisions as f32 * repeat as f32 / secs,
        decisions as f32 * repeat as f32 / secs / threads as f32
    );
}

fn read_exact(n: usize) -> Option<Vec<u8>> {
    let mut buf = vec![0u8; n];
    std::io::stdin().read_exact(&mut buf).ok()?;
    Some(buf)
}

fn read_u32() -> Option<u32> {
    read_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn read_f32s(n: usize) -> Option<Vec<f32>> {
    read_exact(n * 4).map(|b| {
        b.as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect()
    })
}

fn write_rows(out: &mut impl Write, rows: &[Vec<f32>]) {
    let mut bytes = Vec::with_capacity(rows.iter().map(|r| r.len() * 4).sum());
    for row in rows {
        for x in row {
            bytes.extend_from_slice(&x.to_le_bytes());
        }
    }
    let _ = out.write_all(&bytes);
}

fn serve() {
    let n = read_u32().expect("header: envs") as usize;
    let task = Which::from_code(read_u32().expect("header: task")).expect("a task of 0 to 7");
    let repeat = read_u32().expect("header: repeat").clamp(1, 60);
    let mode = Mode::from_code(read_u32().expect("header: mode")).expect("a mode of 0 to 2");
    let seed = read_exact(8)
        .map(|b| u64::from_le_bytes(b.try_into().unwrap()))
        .expect("header: seed");
    let threads = threads_for(n);
    let act_len = task.act_len();
    let workers = spawn_workers(n, threads, task, repeat, mode, seed);
    let first = gather(&workers, n);
    let obs_len = first[0].len();
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    let _ = out.write_all(&(obs_len as u32).to_le_bytes());
    let _ = out.write_all(&(act_len as u32).to_le_bytes());
    write_rows(&mut out, &first);
    let _ = out.flush();
    while let Some(cmd) = read_exact(1) {
        match cmd[0] {
            1 => {
                let Some(acts) = read_f32s(n * act_len) else {
                    break;
                };
                let rows = round(&workers, n, Some(&acts), act_len);
                write_rows(&mut out, &rows);
            }
            2 => {
                let rows = round(&workers, n, None, act_len);
                write_rows(&mut out, &rows);
            }
            _ => break,
        }
        let _ = out.flush();
    }
    for w in &workers {
        let _ = w.to.send(Cmd::Quit);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(at) = args.iter().position(|a| a == "--bench") {
        let secs = args.get(at + 1).and_then(|s| s.parse().ok()).unwrap_or(5.0);
        let task = if args.iter().any(|a| a == "spiderclimb") {
            Which::SpiderClimb
        } else if args.iter().any(|a| a == "spider") {
            Which::Spider
        } else if args.iter().any(|a| a == "trooper") {
            Which::Trooper
        } else {
            Which::Human(
                args.iter()
                    .find_map(|a| Task::parse(a))
                    .unwrap_or(Task::Stand),
            )
        };
        let repeat = args
            .iter()
            .position(|a| a == "--repeat")
            .and_then(|i| args.get(i + 1))
            .and_then(|s| s.parse().ok())
            .unwrap_or(2);
        bench(secs, task, repeat);
    } else {
        serve();
    }
}
