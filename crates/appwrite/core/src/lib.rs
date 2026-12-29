//! Appwrite core for Rust.
//!
//! The Rust counterpart of `src/Appwrite` and `app/`: everything that is
//! Appwrite-specific but shared by every service module.
//!
//! | module        | PHP counterpart                                           |
//! |---------------|-----------------------------------------------------------|
//! | [`assets`]    | (Rust only) the repository's files the API reads          |
//! | [`config`]    | `app/init/constants.php`, env vars                        |
//! | [`error`]     | `Appwrite\Extend\Exception`, `app/config/errors.php`      |
//! | [`auth`]      | `Appwrite\Auth`, `app/config/roles.php`, JWT, keys        |
//! | [`bus`]       | `Utopia\Bus`, `src/Appwrite/Bus`, `app/listeners.php`     |
//! | [`crypto`]    | the `encrypt` database filter                             |
//! | [`database`]  | `Appwrite\Database`, collection documents and schemas     |
//! | [`detector`]  | `Appwrite\Detector` (session OS, client, device)           |
//! | [`event`]     | `Appwrite\Event` publishers                               |
//! | [`executions`] | `Appwrite\Execution\Store` (executions in ClickHouse)   |
//! | [`fallback`]  | (Rust only) PHP serves what Rust declines, `_APP_RUST_FALLBACK_ENDPOINT` |
//! | [`jobs`]      | (Rust only) the work a process does after its answers     |
//! | [`locale`]    | translations (`app/init.php` `Locale` setup, request locale) |
//! | [`network`]   | `Appwrite\Network` (CORS, origin, IP)                     |
//! | [`response`]  | `Appwrite\Utopia\Response` and models                     |
//! | [`platform`]  | `Appwrite\Platform`: modules, routes, request lifecycle   |
//! | [`process`]   | (Rust only) the process an API binary runs in: setup, runtime, server, exit |
//! | [`profiling`] | (Rust only) CPU profiles to Pyroscope, `_APP_RUST_PROFILING_URL` |
//! | [`request_id`] | (Rust only) the request's correlation ID, `X-Request-Id`   |
//! | [`searches`]  | `Appwrite\Database\Searches`: searches in Appwrite's own lists |
//! | [`shadow`]    | (Rust only) read-only shadow mode, `_APP_RUST_SHADOW`     |
//! | [`share`]     | (Rust only) how much of a database pool one project's lists hold |
//! | [`span`]      | `app/init/span.php`: server errors to Sentry, `_APP_LOGGING_CONFIG` |
//! | [`task`]      | `Utopia\Platform` tasks: operator commands                |
//! | [`unported`]  | (Rust only) refusing what the Rust API has no port of yet  |
//!
//! Service modules (Users, Teams, ...) live in their own crates and plug into
//! [`platform::Platform`]. Appwrite Cloud extends CE by registering extra
//! modules and implementing [`platform::Hooks`], without forking CE.

pub(crate) mod answer;
pub mod assets;
pub mod auth;
pub mod avatars;
pub mod bus;
mod cache_health;
mod cache_socket;
pub mod cleanups;
pub mod compute;
pub mod config;
pub mod console;
pub mod crypto;
pub mod database;
pub mod detector;
pub mod device;
pub mod error;
pub mod event;
pub mod executions;
pub mod fallback;
pub mod geo;
pub mod jobs;
pub mod locale;
pub mod locking;
pub mod mail;
pub mod network;
pub mod platform;
pub mod process;
pub mod profiling;
pub mod queue;
pub mod request;
pub mod request_id;
pub mod resend;
pub mod response;
pub mod response_cache;
pub mod runtimes;
pub mod searches;
pub mod shadow;
pub mod share;
pub mod span;
pub mod specification;
pub mod switches;
pub mod task;
pub mod telemetry;
pub mod template;
pub mod unported;
pub mod upload;
pub mod validators;
mod videos;

pub use error::{CustomType, Error, ErrorType};

/// Stable API version reported in error responses (`APP_VERSION_STABLE`).
pub const VERSION: &str = "2.8.2";

/// Result alias used across Appwrite crates.
pub type Result<T, E = Error> = std::result::Result<T, E>;

#[cfg(test)]
mod tests {
    /// `VERSION` follows PHP's `APP_VERSION_STABLE`, which a release bumps.
    #[test]
    fn version_is_php_stable_version() {
        let constants =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/init/constants.php"))
                .expect("app/init/constants.php");
        let line = constants.lines().find(|l| l.starts_with("const APP_VERSION_STABLE")).expect("APP_VERSION_STABLE");
        assert!(line.contains(&format!("'{}'", super::VERSION)), "{line}");
    }
}
