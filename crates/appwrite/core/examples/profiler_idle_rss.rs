//! Whether an idle process's memory stays flat while the CPU profiler runs.
//!
//! `cargo run --release -p appwrite-core --example profiler_idle_rss [turns] [interval_s]`
//!
//! Starts the profiler (pushing to a closed local port, so every push fails fast and is
//! dropped) on an otherwise idle runtime, under the allocator the server runs with, and prints
//! the resident memory after each turn, then the growth per turn after the first one. Pick an
//! interval longer than the blocking pool keeps an idle thread (10 s, the default 11) so the
//! process is idle between turns, as an idle pod is. Linux only (`/proc/self/status`).

use std::time::Duration;

use appwrite_core::profiling::{self, Settings};

// The allocator the server runs with.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// The resident set, in KiB.
fn rss_kib() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))
        .and_then(|value| value.trim().trim_end_matches("kB").trim().parse().ok())
        .unwrap_or(0)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let turns: u32 = args.next().and_then(|n| n.parse().ok()).unwrap_or(30);
    let interval = Duration::from_secs(args.next().and_then(|n| n.parse().ok()).unwrap_or(11));
    let runtime = utopia_async::Builder::multi_thread().threads(2).build().expect("a runtime");
    runtime.block_on(async move {
        let settings = Settings {
            url: "http://127.0.0.1:9".to_owned(),
            app: "profiler-idle-rss".to_owned(),
            rate: 99,
            interval,
            labels: Vec::new(),
        };
        let profiler = profiling::start(Some(&settings)).expect("a profiler on Linux");
        // Half an interval in, so each reading falls between two turns.
        utopia_async::sleep(interval / 2).await;
        let mut readings = Vec::new();
        for turn in 1..=turns {
            utopia_async::sleep(interval).await;
            let rss = rss_kib();
            println!("turn {turn:>3}: {rss} KiB");
            readings.push(rss);
        }
        drop(profiler);
        if let (Some(first), Some(last)) = (readings.first(), readings.last())
            && readings.len() > 1
        {
            let per_turn = (*last as f64 - *first as f64) / (readings.len() - 1) as f64;
            println!("growth after turn 1: {} KiB, {per_turn:.1} KiB per turn", *last as i64 - *first as i64);
        }
    });
}
