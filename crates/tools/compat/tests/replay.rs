//! Replays every recorded expectation (PHP's results, written by
//! `bin/compat record`) against the Rust adapters, without PHP. Cases that
//! need services (Redis, a database) run only with `COMPAT_SERVICES=1`.
//! `COMPAT_LIB=<lib>[ <lib>…]` (`!lib` leaves one out) and `COMPAT_CASE=<text>`
//! narrow the run.
//!
//! The cases split between one process per CPU, each this test again with
//! `COMPAT_PART`: the adapters keep PHP's static state (formats, filters) in
//! process globals, so cases do not share a process concurrently. With
//! `COMPAT_SERVICES=1` one part runs them all: parts would share the servers.

use std::num::NonZero;
use std::path::Path;
use std::process::{Command, Output};

use compat::runner::config::Config;
use compat::runner::engine::replay;
use compat::runner::spec;

const NAME: &str = "recorded_php_results_hold_in_rust";

/// What a part prints for the parent to add up.
const REPLAYED: &str = "replayed cases: ";

#[test]
fn recorded_php_results_hold_in_rust() {
    // Cases that need the driver as a child process (console) run the one
    // Cargo built for this test, wherever its build directory puts it.
    // SAFETY: set before any thread is spawned.
    unsafe { std::env::set_var("COMPAT_DRIVER_BIN", env!("CARGO_BIN_EXE_compat-driver")) };
    if std::env::var_os("COMPAT_PART").is_some() {
        replay_part();
        return;
    }
    // With services the parts would share one Redis, and opening a cache flushes it.
    let count = if std::env::var_os("COMPAT_SERVICES").is_some() {
        1
    } else {
        std::thread::available_parallelism().map_or(1, NonZero::get)
    };
    let binary = std::env::current_exe().expect("the test binary");
    let parts: Vec<_> = (1..=count)
        .map(|index| {
            let mut part = Command::new(&binary);
            part.args(["--exact", NAME, "--nocapture", "--test-threads=1"])
                .env("COMPAT_PART", format!("{index}of{count}"));
            std::thread::spawn(move || part.output())
        })
        .collect();
    let outputs: Vec<Output> =
        parts.into_iter().map(|part| part.join().expect("a part").expect("the test binary runs")).collect();
    let mut passed = 0;
    let mut failures = Vec::new();
    for (index, output) in outputs.iter().enumerate() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        passed += stdout.lines().filter_map(|line| line.strip_prefix(REPLAYED)?.parse::<usize>().ok()).sum::<usize>();
        if !output.status.success() {
            failures.push(format!(
                "part {} of {count}:\n{stdout}{}",
                index + 1,
                String::from_utf8_lossy(&output.stderr)
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    // Without services every case of a library that needs a database server
    // is skipped, so an empty replay only fails when the services are on.
    if std::env::var_os("COMPAT_SERVICES").is_some() {
        assert!(passed > 0, "no cases replayed");
    } else if passed == 0 {
        eprintln!("no cases replayed: every selected case needs services (COMPAT_SERVICES=1)");
    }
}

/// Replays on a thread with a 64 MiB stack: unoptimized builds poll the
/// database's document operations (writes through the relationships hook
/// back into the database) many frames deep, as `utopia-database`'s own
/// tests do.
fn replay_part() {
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(|| utopia_async::Builder::current_thread().build().expect("a runtime").block_on(replay_every_library()))
        .expect("a thread")
        .join()
        .unwrap_or_else(|e| std::panic::resume_unwind(e));
}

async fn replay_every_library() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").canonicalize().expect("repository root");
    // The drivers run from the repository root, where cases' relative paths
    // (fixtures under packages/) resolve.
    std::env::set_current_dir(&root).expect("repository root");
    compat::driver::php_umask();
    let cfg = Config::load(&root).expect("tests/compat/compat.json");
    let mut problems = Vec::new();
    let mut passed = 0;
    // `COMPAT_LIB` replays some libraries only, or all but `!lib` (and
    // `COMPAT_CASE` some of their cases).
    let selection = std::env::var("COMPAT_LIB").unwrap_or_default();
    let (except, only): (Vec<&str>, Vec<&str>) = selection.split_whitespace().partition(|l| l.starts_with('!'));
    for lib in spec::libs(&root) {
        if (!only.is_empty() && !only.contains(&lib.as_str())) || except.iter().any(|e| e[1..] == lib) {
            continue;
        }
        let report = replay(&cfg, &lib).await.unwrap_or_else(|e| panic!("{lib}: {e}"));
        passed += report.passed;
        problems.extend(report.differences);
        problems.extend(report.faults);
    }
    println!("{REPLAYED}{passed}");
    assert!(problems.is_empty(), "{} replayed cases failed:\n{}", problems.len(), problems.join("\n"));
}
