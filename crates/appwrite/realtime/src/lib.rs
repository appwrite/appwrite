//! Appwrite's Realtime server (PHP: `app/realtime.php`): clients open a WebSocket and receive
//! the events of the project they name.
//!
//! [`run`] serves until the process is told to stop, then ends as [`drain`] describes: no new
//! connection from that moment, the open ones closed spread over the drain time. [`health`] is
//! the container's check.
//!
//! So far: the listener, the upgrade, who may open a connection and with which channels, the
//! `connected` greeting, `ping`, the limits on a frame and on silence, the stop, and the events
//! of its subscriptions, filtered by their queries. Connections are counted per owner and
//! credentials checked for expiry before delivery. Clients can change subscriptions, and
//! permission changes trigger a fresh check of the roles that may read each event.
//! A session message can replace the user and rebind account channels. Usage, presence
//! and the console's own events are still to come.

mod access;
mod authentication;
mod caller;
mod channels;
mod connection;
mod drain;
mod events;
mod filter;
mod index;
mod limit;
mod message;
mod open;
mod outbox;
mod owners;
mod server;
mod subscriptions;

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use appwrite_core::config::{Config, cpus, env_int};
use appwrite_core::platform::{DefaultHooks, State};
use appwrite_core::process;
use utopia_span::Span;

/// PHP's `PORT`, which `app/realtime.php` listens on.
const PORT: &str = "PORT";
const DEFAULT_PORT: i64 = 80;

/// The drain time when the command names none: a single server gains nothing from a long one,
/// since no other server takes its clients meanwhile.
const DEFAULT_DRAIN: u64 = 5;
/// The longest drain time the command accepts, in seconds.
const LONGEST_DRAIN: u64 = 300;
const DRAIN_FLAG: &str = "--drain";

/// How long [`health`] waits for the server's answer.
const HEALTH_TIMEOUT: Duration = Duration::from_secs(3);

fn port() -> u16 {
    u16::try_from(env_int(PORT, DEFAULT_PORT)).unwrap_or(DEFAULT_PORT as u16)
}

/// The drain time the command's arguments name: `--drain <seconds>` or `--drain=<seconds>`.
fn drain_time(arguments: impl Iterator<Item = String>) -> Result<Duration, String> {
    let mut arguments = arguments.peekable();
    let mut seconds = DEFAULT_DRAIN;
    while let Some(argument) = arguments.next() {
        let value = match argument.strip_prefix(DRAIN_FLAG) {
            Some("") => arguments.next().ok_or_else(|| format!("{DRAIN_FLAG} needs a number of seconds"))?,
            Some(rest) => match rest.strip_prefix('=') {
                Some(value) => value.to_owned(),
                None => continue,
            },
            None => continue,
        };
        seconds = value
            .parse()
            .ok()
            .filter(|seconds| *seconds <= LONGEST_DRAIN)
            .ok_or_else(|| format!("{DRAIN_FLAG} takes 0 to {LONGEST_DRAIN} seconds, got \"{value}\""))?;
    }
    Ok(Duration::from_secs(seconds))
}

/// Serves Realtime until the process is told to stop (`SIGTERM` or Ctrl-C), then drains.
pub fn run() -> ExitCode {
    let drain = match drain_time(std::env::args().skip(1)) {
        Ok(drain) => drain,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    // SAFETY: the process has one thread until the runtime is built below.
    unsafe { process::init() };
    let workers = env_int("_APP_CPU_NUM", cpus() as i64).max(1) as usize;
    let runtime = process::runtime(workers);

    runtime.block_on(async move {
        let state = match State::new(Config::from_env(), Arc::new(DefaultHooks)).await {
            Ok(state) => state,
            Err(error) => {
                tracing::error!(%error, "startup failed");
                std::process::exit(1);
            }
        };
        let state = Arc::new(state);
        let options = server::Options { address: SocketAddr::from((Ipv4Addr::UNSPECIFIED, port())), drain };
        Span::new("process.start").set("process.name", "realtime").finish();
        tracing::info!(port = options.address.port(), drain = drain.as_secs(), "appwrite realtime starting");
        let served = server::serve(options, state.clone(), server::signals()).await;
        Span::new("process.stop").set("process.name", "realtime").finish();
        process::finish(&state, served).await;
    });
    ExitCode::SUCCESS
}

/// The container's check: succeeds when the local server answers that it takes connections.
pub fn health() -> ExitCode {
    match answers() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("realtime health: {error}");
            ExitCode::FAILURE
        }
    }
}

fn answers() -> std::io::Result<bool> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port()));
    let mut stream = TcpStream::connect_timeout(&address, HEALTH_TIMEOUT)?;
    stream.set_read_timeout(Some(HEALTH_TIMEOUT))?;
    stream.set_write_timeout(Some(HEALTH_TIMEOUT))?;
    write!(stream, "GET {} HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n", server::HEALTH_PATH)?;
    let mut answer = String::new();
    stream.take(1024).read_to_string(&mut answer)?;
    Ok(answer.lines().next().is_some_and(|status| status.split(' ').nth(1) == Some("200")))
}
