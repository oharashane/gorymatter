//! A world's own job pool (D-68): Jolt's jobs run on threads of ours, handed over through
//! oxijolt's caller job system, in place of Jolt 5.6.0's `JobSystemThreadPool`.
//!
//! Why it exists: Jolt 5.6.0's update barrier (`JobSystemWithBarrier::BarrierImpl`, which
//! Jolt's pool and joltc's caller job system share) sets itself on a job before it counts
//! that job's finish. A job that is queued, runs and finishes in between signals the barrier
//! before it is counted. When the job adding it is the last unfinished job of the step (the
//! soft bodies' `SoftBodyPrepare` adding its `SoftBodyCollide` jobs, whose successors all
//! finished meanwhile), the stepping thread sees the count reach zero and leaves
//! `PhysicsSystem::Update` while that job is still inside `AddJobs`, reading job handles on
//! the update's stack frame that is gone; job references and Jolt's free list of jobs are
//! corrupted, and a later step waits on its barrier forever.
//!
//! So a job queued by a job running on one of these threads is held back until that job
//! returns: every job Jolt queues from inside a job is already in the barrier or one that job
//! adds to it before it returns (`PhysicsSystem.cpp`, Jolt 5.6.0), so it is counted before it
//! can run. Jobs queued from
//! the stepping thread go straight to the queue: the stepping thread is not waiting on the
//! barrier while it adds them. The barrier lets the stepping thread run any job it holds, so
//! holding one back delays it on these threads only.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;

use oxijolt::{Job, JobSystem};

/// `workers` threads that run the jobs queued to them, oldest first. Dropping the pool (the
/// world's last reference) stops and joins them; a job still queued then is dropped, which runs
/// it if its step has not already (it has: a step waits for all of its jobs).
pub struct Pool {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

struct Shared {
    state: Mutex<State>,
    ready: Condvar,
}

#[derive(Default)]
struct State {
    jobs: VecDeque<Job>,
    quit: bool,
}

thread_local! {
    /// Set while one of a pool's threads runs a job.
    static IN_JOB: Cell<bool> = const { Cell::new(false) };
    /// The jobs queued by the job running on this thread, held until it returns.
    static HELD: RefCell<Vec<Job>> = const { RefCell::new(Vec::new()) };
}

impl Pool {
    pub fn new(workers: u32) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::new(State::default()),
            ready: Condvar::new(),
        });
        let threads = (0..workers.max(1))
            .map(|i| {
                let shared = Arc::clone(&shared);
                std::thread::Builder::new()
                    .name(format!("jobs {}", i + 1))
                    .spawn(move || work(&shared))
                    .expect("a job thread")
            })
            .collect();
        Self { shared, threads }
    }
}

impl Shared {
    fn push(&self, jobs: impl IntoIterator<Item = Job>) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let before = state.jobs.len();
        state.jobs.extend(jobs);
        let added = state.jobs.len() - before;
        drop(state);
        match added {
            0 => {}
            1 => self.ready.notify_one(),
            _ => self.ready.notify_all(),
        }
    }
}

fn work(shared: &Shared) {
    loop {
        let job = {
            let mut state = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
            loop {
                if let Some(job) = state.jobs.pop_front() {
                    break job;
                }
                if state.quit {
                    return;
                }
                state = shared
                    .ready
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        };
        IN_JOB.with(|f| f.set(true));
        job.run();
        IN_JOB.with(|f| f.set(false));
        let held = HELD.with(|h| std::mem::take(&mut *h.borrow_mut()));
        shared.push(held);
    }
}

impl JobSystem for Pool {
    fn max_concurrency(&self) -> u32 {
        // the pool's threads and the stepping thread, as Jolt's own pool counts
        self.threads.len() as u32 + 1
    }

    fn queue_job(&self, job: Job) {
        if IN_JOB.with(Cell::get) {
            HELD.with(|h| h.borrow_mut().push(job));
        } else {
            self.shared.push([job]);
        }
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        let jobs = {
            let mut state = self
                .shared
                .state
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            state.quit = true;
            std::mem::take(&mut state.jobs)
        };
        self.shared.ready.notify_all();
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
        drop(jobs);
    }
}

/// A pool of `workers` threads as a world's job system.
pub fn pool(workers: u32) -> Arc<dyn JobSystem> {
    Arc::new(Pool::new(workers))
}
