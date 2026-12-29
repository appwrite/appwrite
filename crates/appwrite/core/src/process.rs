//! The process every Appwrite Rust API runs in: `appwrite-rust` (`crates/appwrite/server`), and
//! an edition's own binary (Appwrite Cloud's), which serves its modules with its hooks.
//!
//! A binary's `main` calls, in order: [`init`], [`runtime`], and inside the runtime [`serve`]
//! with the service of its [`Platform`](crate::platform::Platform), then [`finish`].
//! What it adds of its own (its configuration, its hooks, what it loads at startup or flushes
//! before it exits) goes between those calls.

use std::convert::Infallible;
use std::future::Future;
use std::net::SocketAddr;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use crate::jobs::Jobs;
use crate::platform::{BoxFuture, State};
use tower::Service;
use utopia_http::{Body, Request, ServerOptions};

// Linked for `mi_option_set`: the binary makes it the global allocator.
use mimalloc as _;

/// `memory_get_peak_usage()`, which downloads send as `X-Peak`: here the process's peak resident
/// memory, in bytes.
pub fn peak() -> i64 {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: `getrusage` fills the struct it is given, which is zeroed and sized for it.
    let usage = unsafe {
        if libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) != 0 {
            return 0;
        }
        usage.assume_init()
    };
    let rss = (usage.ru_maxrss as i64).max(0);
    // macOS reports `ru_maxrss` in bytes; Linux reports KiB.
    #[cfg(target_os = "macos")]
    {
        rss
    }
    #[cfg(not(target_os = "macos"))]
    {
        rss.saturating_mul(1024)
    }
}

/// mysql_async's shared packet buffers (`MYSQL_ASYNC_BUFFER_POOL_CAP` and
/// `MYSQL_ASYNC_BUFFER_SIZE_CAP`, read once when the first connection opens):
/// how many it keeps for reuse, and the size each is shrunk to when handed back.
const MYSQL_BUFFER_POOL: [(&str, &str); 2] =
    [("MYSQL_ASYNC_BUFFER_POOL_CAP", "16"), ("MYSQL_ASYNC_BUFFER_SIZE_CAP", "65536")];

/// Sets [`MYSQL_BUFFER_POOL`], unless the environment sets them.
///
/// # Safety
///
/// No other thread may be running.
unsafe fn cap_mysql_buffers() {
    for (name, value) in MYSQL_BUFFER_POOL {
        if std::env::var_os(name).is_none() {
            // SAFETY: the caller guarantees no other thread is running (see `# Safety`).
            unsafe { std::env::set_var(name, value) };
        }
    }
}

/// mimalloc 3's `mi_option_purge_delay` and `mi_option_generic_collect`.
const MI_OPTION_PURGE_DELAY: std::ffi::c_int = 15;
const MI_OPTION_GENERIC_COLLECT: std::ffi::c_int = 34;

/// What mimalloc is set to at startup, unless the environment sets the option: freed memory
/// goes back to the OS at once rather than after 1 s, and each thread collects its free pages
/// every 1,000 allocations rather than every 10,000. A process that answers in bursts otherwise
/// holds memory it no longer uses.
const ALLOCATOR_OPTIONS: [(&str, std::ffi::c_int, std::ffi::c_long); 2] = [
    ("MIMALLOC_PURGE_DELAY", MI_OPTION_PURGE_DELAY, 0),
    ("MIMALLOC_GENERIC_COLLECT", MI_OPTION_GENERIC_COLLECT, 1_000),
];

unsafe extern "C" {
    fn mi_option_set(option: std::ffi::c_int, value: std::ffi::c_long);
}

/// Sets [`ALLOCATOR_OPTIONS`].
fn tune_allocator() {
    for (name, option, value) in ALLOCATOR_OPTIONS {
        if std::env::var_os(name).is_none() {
            // SAFETY: mimalloc is linked, and its options may be set at any time.
            unsafe { mi_option_set(option, value) };
        }
    }
}

/// Open files the process asks for, where the host allows it.
const OPEN_FILES: u64 = 65_536;

/// Raises the soft limit on open files towards the hard one, up to [`OPEN_FILES`], and logs what
/// is in force. A container may start with 1,024, and each request that waits for another service
/// holds two connections. A process that may not raise it runs with the limit it has.
fn raise_open_files() {
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
    let limit = getrlimit(Resource::Nofile);
    // `None` is no limit.
    let wanted = limit.maximum.map_or(OPEN_FILES, |hard| hard.min(OPEN_FILES));
    if limit.current.is_some_and(|soft| soft < wanted)
        && let Err(error) = setrlimit(Resource::Nofile, Rlimit { current: Some(wanted), ..limit })
    {
        tracing::warn!(%error, "the limit on open files could not be raised");
    }
    let soft = getrlimit(Resource::Nofile).current;
    tracing::info!(before = ?limit.current, soft = ?soft, hard = ?limit.maximum, "open files");
}

/// Sets the process up, first thing in `main`: mysql_async's buffer caps, the allocator's
/// options (the binary's global allocator is mimalloc), logging at `_APP_RUST_LOG` (`info`) in
/// the format of `_APP_RUST_LOG_FORMAT` (`text`, or `json`), error reporting
/// ([`crate::span::install`]) and the limit on open files.
///
/// # Safety
///
/// No other thread may be running: it sets environment variables.
pub unsafe fn init() {
    // SAFETY: the caller's.
    unsafe { cap_mysql_buffers() };
    tune_allocator();
    let filter = || tracing_subscriber::EnvFilter::try_from_env("_APP_RUST_LOG").unwrap_or_else(|_| "info".into());
    match crate::config::LogFormat::from_env() {
        crate::config::LogFormat::Text => {
            tracing_subscriber::fmt().with_env_filter(filter()).with_target(false).with_ansi(false).init()
        }
        // One object a line: the event's fields at the top level, and the request's span
        // (`request.id`, `project.id`) under `span`.
        crate::config::LogFormat::Json => tracing_subscriber::fmt()
            .json()
            .flatten_event(true)
            .with_current_span(true)
            .with_span_list(false)
            .with_env_filter(filter())
            .with_target(false)
            .with_ansi(false)
            .init(),
    }
    crate::span::install();
    raise_open_files();
}

/// The runtime the API runs on: `workers` threads, and four blocking threads for each (at
/// least eight).
pub fn runtime(workers: usize) -> utopia_async::Runtime {
    utopia_async::Builder::multi_thread()
        .threads(workers)
        .blocking_threads((workers * 4).max(8))
        // Headroom for unoptimized builds, whose futures keep every
        // temporary on the stack. Transactions box their callbacks' futures
        // (`Database::with_transaction`), so the deepest routes
        // (`DELETE /v1/account`, an invite accepted with an account claim)
        // fit in the default 2 MiB even there.
        .stack_size(8 * 1024 * 1024)
        .build()
        .expect("async runtime")
}

/// `app/http.php` sets Swoole's package_max_length to 12MB. A larger body is 413.
const MAX_BODY: usize = 12 * 1024 * 1024;

/// Requests a shadow process holds before it answers 503. A request keeps running after the API
/// stops waiting for its copy, so without a cap a burst piles up until the pod runs out of memory.
const SHADOW_MAX_CONCURRENCY: usize = 256;

/// The server's cap on requests in flight: `configured`, and at most [`SHADOW_MAX_CONCURRENCY`]
/// in shadow mode.
fn max_concurrency(configured: usize, shadow: bool) -> usize {
    if shadow { configured.min(SHADOW_MAX_CONCURRENCY) } else { configured }
}

/// The server's options from the configured ones: a shadow process holds at most
/// [`SHADOW_MAX_CONCURRENCY`] requests and stops a request whose client (the API's copy) left.
fn server_options(configured: ServerOptions, shadow: bool) -> ServerOptions {
    let options = ServerOptions { max_concurrency: max_concurrency(configured.max_concurrency, shadow), ..configured };
    if shadow { crate::shadow::server_options(options) } else { options }
}

/// The options the environment configures (`_APP_RUST_MAX_CONCURRENCY`,
/// `_APP_RUST_MAX_BODY_MEMORY`), as a shadow process or a live one runs with them.
pub(crate) fn options(shadow: bool) -> ServerOptions {
    // Most requests carry no body, so the concurrency cap alone does not
    // bound memory (4,096 × 12 MiB is 48 GiB). Request bodies in memory
    // are bounded together instead: past 1 GiB, a request gets a 503.
    let body_memory = crate::config::env_int("_APP_RUST_MAX_BODY_MEMORY", 1024 * 1024 * 1024);
    server_options(
        ServerOptions {
            max_body: MAX_BODY,
            // The shared default of 1,000 rejects this process once a slow minute
            // (a busy machine, preview renders, chunked uploads) holds that many
            // requests. The benchmark client opens up to 1,040 of them at 500
            // req/s, and each rejection was a 503. 4,096 still bounds a flood.
            max_concurrency: crate::config::env_int("_APP_RUST_MAX_CONCURRENCY", 4_096).max(1) as usize,
            max_body_memory: body_memory.max(MAX_BODY as i64) as usize,
            // A request PHP is serving gets its answer: cut off here, it goes on in PHP and its
            // client never learns the result. The pod's `terminationGracePeriodSeconds` has to
            // hold this, its `preStop` and what the binary flushes afterwards.
            shutdown_grace: crate::fallback::TIMEOUT + Duration::from_secs(5),
            ..ServerOptions::default()
        },
        shadow,
    )
}

/// [`serve_until`] the process is told to stop (`SIGTERM` or Ctrl-C).
pub async fn serve<A>(state: &State, service: A) -> std::io::Result<()>
where
    A: Service<Request, Error = Infallible> + Clone + Send + 'static,
    A::Response: Into<http::Response<Body>>,
    A::Future: Send + 'static,
{
    serve_until(state, service, shutdown_signal()).await
}

/// Serves `service` on the port of `state`'s configuration until `stop`, then lets the requests in
/// flight and the work done after their answers ([`crate::jobs`]) finish.
pub async fn serve_until<A>(
    state: &State,
    service: A,
    stop: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()>
where
    A: Service<Request, Error = Infallible> + Clone + Send + 'static,
    A::Response: Into<http::Response<Body>>,
    A::Future: Send + 'static,
{
    let addr = SocketAddr::from(([0, 0, 0, 0], state.config.port));
    let options = options(state.shadow.is_some());
    let grace = options.shutdown_grace;
    finishing(&state.jobs, grace, stop, |stop| utopia_http::serve(addr, service, options, stop)).await
}

/// Runs the server `serve` makes until `stop`, then waits for `jobs`. The server's own wait and
/// this one end `grace` after `stop` together.
async fn finishing<'a, F>(
    jobs: &Jobs,
    grace: Duration,
    stop: impl Future<Output = ()> + Send + 'a,
    serve: impl FnOnce(BoxFuture<'a, ()>) -> F,
) -> std::io::Result<()>
where
    F: Future<Output = std::io::Result<()>>,
{
    let stopped = Arc::new(OnceLock::new());
    let at = stopped.clone();
    let served = serve(Box::pin(async move {
        stop.await;
        let _ = at.set(Instant::now());
    }))
    .await;
    let left = jobs.finish(*stopped.get_or_init(Instant::now) + grace).await;
    if left > 0 {
        tracing::warn!(left, "stopped before all work after the answers was done");
    }
    served
}

/// Ends a process whose server stopped with `served`: exports the metrics and sends the errors
/// it still holds, then exits with a failure if the server did.
pub async fn finish(state: &State, served: std::io::Result<()>) {
    if !state.telemetry.collect().await {
        tracing::warn!("metrics export failed on shutdown");
    }
    crate::span::flush();
    if let Err(e) = served {
        tracing::error!(error = %e, "server error");
        std::process::exit(1);
    }
    tracing::info!("shutdown complete");
}

async fn shutdown_signal() {
    use utopia_async::signal::{Kind, Signal};
    let mut term = Signal::new(Kind::Terminate).expect("SIGTERM handler");
    utopia_async::select! {
        _ = term.recv() => {}
        _ = utopia_async::signal::ctrl_c() => {}
    }
    tracing::info!("shutdown signal received");
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    use utopia_http::ServerOptions;

    use super::{
        ALLOCATOR_OPTIONS, MI_OPTION_GENERIC_COLLECT, MI_OPTION_PURGE_DELAY, SHADOW_MAX_CONCURRENCY, finishing,
        max_concurrency, mi_option_set, server_options, tune_allocator,
    };
    use crate::jobs::Jobs;
    use crate::platform::BoxFuture;

    unsafe extern "C" {
        fn mi_option_get(option: std::ffi::c_int) -> std::ffi::c_long;
    }

    /// The option numbers name the options meant: mimalloc 3's defaults for them are 1,000 ms
    /// and 10,000 allocations (unless the environment sets them).
    #[test]
    fn allocator_options_are_the_ones_meant() {
        // SAFETY: mimalloc is linked into this test binary, and its options may be set at any time.
        unsafe {
            for (name, option, default) in [
                ("MIMALLOC_PURGE_DELAY", MI_OPTION_PURGE_DELAY, 1_000),
                ("MIMALLOC_GENERIC_COLLECT", MI_OPTION_GENERIC_COLLECT, 10_000),
            ] {
                if std::env::var_os(name).is_none() {
                    assert_eq!(mi_option_get(option), default, "{name}");
                }
            }
            let purge_delay = mi_option_get(MI_OPTION_PURGE_DELAY);
            mi_option_set(MI_OPTION_PURGE_DELAY, purge_delay + 1);
            assert_eq!(mi_option_get(MI_OPTION_PURGE_DELAY), purge_delay + 1);
            mi_option_set(MI_OPTION_PURGE_DELAY, purge_delay);
        }
        startup_tuning_sets_the_allocator_options();
    }

    /// Startup tuning sets each option to its value in [`ALLOCATOR_OPTIONS`], and leaves one
    /// the environment sets alone. Called from the test above, as both change process-wide options.
    fn startup_tuning_sets_the_allocator_options() {
        assert_eq!(
            ALLOCATOR_OPTIONS.map(|(_, option, value)| (option, value)),
            [(MI_OPTION_PURGE_DELAY, 0), (MI_OPTION_GENERIC_COLLECT, 1_000)]
        );
        // SAFETY: mimalloc is linked into this test binary, and its options may be set at any time.
        unsafe {
            let before: Vec<_> = ALLOCATOR_OPTIONS.iter().map(|(_, option, _)| mi_option_get(*option)).collect();
            tune_allocator();
            for ((name, option, value), before) in ALLOCATOR_OPTIONS.iter().zip(&before) {
                let expected = if std::env::var_os(name).is_none() { *value } else { *before };
                assert_eq!(mi_option_get(*option), expected, "{name}");
                mi_option_set(*option, *before);
            }
        }
    }

    #[test]
    fn a_shadow_process_holds_at_most_the_shadow_cap() {
        assert_eq!(max_concurrency(4_096, true), SHADOW_MAX_CONCURRENCY);
        assert_eq!(max_concurrency(64, true), 64);
        assert_eq!(max_concurrency(4_096, false), 4_096);
    }

    #[test]
    fn a_shadow_server_stops_a_request_whose_client_left() {
        let configured = ServerOptions { max_concurrency: 4_096, ..ServerOptions::default() };
        let live = server_options(configured.clone(), false);
        assert!(!live.cancel_on_disconnect, "a live request runs to its end");
        assert_eq!(live.max_concurrency, 4_096);
        let shadow = server_options(configured, true);
        assert!(shadow.cancel_on_disconnect);
        assert_eq!(shadow.max_concurrency, SHADOW_MAX_CONCURRENCY);
    }

    /// Stops a server with no requests in flight that `jobs` belongs to; returns how long it took.
    async fn stop(jobs: &Jobs, grace: Duration) -> Duration {
        let started = Instant::now();
        let serve = |stop: BoxFuture<'static, ()>| async move {
            stop.await;
            Ok(())
        };
        finishing(jobs, grace, async {}, serve).await.expect("served");
        started.elapsed()
    }

    #[utopia_async::test]
    async fn a_stopping_server_finishes_the_work_after_an_answer() {
        let (jobs, done) = (Jobs::default(), Arc::new(AtomicBool::new(false)));
        let finished = done.clone();
        jobs.spawn(async move {
            utopia_async::sleep(Duration::from_millis(300)).await;
            finished.store(true, Ordering::SeqCst);
        });
        let took = stop(&jobs, Duration::from_secs(30)).await;
        assert!(done.load(Ordering::SeqCst));
        assert!(took < Duration::from_secs(10), "{took:?}");
    }

    #[utopia_async::test]
    async fn a_stopping_server_leaves_work_that_does_not_end_at_the_deadline() {
        let jobs = Jobs::default();
        jobs.spawn(std::future::pending());
        let took = stop(&jobs, Duration::from_millis(300)).await;
        assert!(took >= Duration::from_millis(300) && took < Duration::from_secs(10), "{took:?}");
        assert_eq!(jobs.finish(Instant::now()).await, 1);
    }

    #[utopia_async::test]
    async fn work_that_panics_does_not_hold_a_stopping_server() {
        let jobs = Jobs::default();
        jobs.spawn(async { panic!("the work failed") });
        let took = stop(&jobs, Duration::from_secs(30)).await;
        assert!(took < Duration::from_secs(10), "{took:?}");
        assert_eq!(jobs.finish(Instant::now()).await, 0);
    }
}
