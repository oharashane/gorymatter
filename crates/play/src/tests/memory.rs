//! What a game leaves behind once dropped (softcar2-on, 2026-11-27): a full play suite grew to
//! about 26 GB over five hours and froze the machine, so a game made, run and dropped must give its
//! memory back.

use super::*;

/// This process's resident memory now and at most, from `/proc/self/status` (MB).
pub(crate) fn rss_mb() -> (f64, f64) {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kb = |k: &str| {
        s.lines()
            .find(|l| l.starts_with(k))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    (kb("VmRSS:") / 1024.0, kb("VmHWM:") / 1024.0)
}

/// A measure: games made, stepped `MEM_TICKS` ticks (300) and dropped, `MEM_GAMES` of them (6),
/// the resident memory after each.
#[test]
#[ignore = "a measure: cargo test -p play --release games_give_memory_back -- --ignored --nocapture --test-threads=1"]
fn games_give_memory_back() {
    let n: u32 = std::env::var("MEM_GAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(6);
    let ticks: u32 = std::env::var("MEM_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300);
    println!("MEM start {:.0?}", rss_mb());
    for i in 0..n {
        {
            let mut g = Game::new(1987, &repo_root()).expect("a game");
            let (tx, rx) = mpsc::channel();
            // (`MEM_FORGET_RX=1`: the receiver forgotten, as the tests had it before)
            if std::env::var_os("MEM_FORGET_RX").is_some() {
                std::mem::forget(rx);
            } else {
                drop(rx);
            }
            g.join(tx);
            for _ in 0..ticks {
                g.step();
            }
            println!("MEM game {i} running {:.0?}", rss_mb());
        }
        println!("MEM game {i} dropped {:.0?}", rss_mb());
    }
}
