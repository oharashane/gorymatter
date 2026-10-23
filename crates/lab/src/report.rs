//! Timing statistics and a seeded random source, so the spike needs no dependencies for either.

use std::time::Instant;

pub struct Stats {
    pub n: usize,
    pub mean_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub max_ms: f64,
}

impl Stats {
    pub fn of(samples_ms: &[f64]) -> Self {
        let mut sorted = samples_ms.to_vec();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let n = sorted.len();
        let rank = |p: f64| sorted[((p * n as f64).ceil() as usize).clamp(1, n) - 1];
        Stats {
            n,
            mean_ms: sorted.iter().sum::<f64>() / n.max(1) as f64,
            p50_ms: rank(0.50),
            p95_ms: rank(0.95),
            max_ms: sorted[n - 1],
        }
    }

    pub fn line(&self) -> String {
        format!(
            "mean {:.3} ms, p50 {:.3}, p95 {:.3}, max {:.3} over {} ticks",
            self.mean_ms, self.p50_ms, self.p95_ms, self.max_ms, self.n
        )
    }
}

/// Times a closure, in milliseconds.
pub fn timed<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let start = Instant::now();
    let out = f();
    (out, start.elapsed().as_secs_f64() * 1000.0)
}

/// xorshift64*, seeded; enough for shove directions and sizes.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.max(1))
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform in `[0, 1)`.
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

/// A hash of every body pose in a world, for determinism checks: bit for bit.
pub fn pose_digest(world: &oxijolt::PhysicsWorld, bodies: &[oxijolt::BodyId]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |bits: u32| {
        h ^= bits as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    for &id in bodies {
        let b = world.body(id).expect("a body");
        let p = b.position();
        let r = b.rotation();
        for v in [p.x, p.y, p.z, r.x, r.y, r.z, r.w] {
            mix(v.to_bits());
        }
    }
    h
}
