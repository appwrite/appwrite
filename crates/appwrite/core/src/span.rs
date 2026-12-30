//! Error reporting (PHP: `app/init/span.php`): a request that fails with a server error
//! finishes an `http.request` span carrying the error, and the Sentry exporter of
//! `_APP_LOGGING_CONFIG` ([`appwrite_logging`]) reports it, as the queue workers' failed jobs
//! are.

use std::sync::Arc;
use std::time::Duration;

use appwrite_logging::Logging;
use utopia_span::exporter::SentryField;
use utopia_span::{Exporter, Failure, Span};
use utopia_system::{env, env_or};

use crate::error::Error;
use crate::platform::{Context, State};

/// How long [`flush`] waits for the envelopes still being sent.
const FLUSH: Duration = Duration::from_secs(2);

/// The span of a request, as `app/http.php` names it.
const ACTION: &str = "http.request";

/// The exporters of this process: Sentry when `_APP_LOGGING_CONFIG` holds a valid
/// `sentry://PROJECT_ID:KEY@HOST/` DSN, none otherwise.
pub fn exporters() -> Vec<Arc<dyn Exporter>> {
    let logging = Logging {
        config: env("_APP_LOGGING_CONFIG"),
        environment: env_or("_APP_ENV", "development").into_owned(),
        version: env_or("_APP_VERSION", "UNKNOWN").into_owned(),
        server_name: env("_APP_LOGGING_SERVICE_IDENTIFIER").or_else(|| env("HOSTNAME")),
    };
    appwrite_logging::sentry(&logging, classify)
        .into_iter()
        .map(|sentry| Arc::new(sentry) as Arc<dyn Exporter>)
        .collect()
}

/// Where a span attribute goes in a Sentry event: the workers' tags, and `shadow`.
pub fn classify(key: &str) -> SentryField {
    if key == "shadow" { SentryField::Tag } else { appwrite_logging::classify(key) }
}

/// Installs [`exporters`] for every span of the process and logs whether Sentry is among
/// them. Called once at startup.
pub fn install() {
    let exporters = exporters();
    tracing::info!(sentry = !exporters.is_empty(), "error reporting");
    Span::set_exporters(exporters);
}

/// Waits for the envelopes still being sent. Called before the process exits.
pub fn flush() {
    Span::flush(FLUSH);
}

/// Whether the request is a dry run or a replay ([`crate::shadow`]), whose body holds stored
/// rows: its error is reported and logged by type, without the message it was raised with.
pub(crate) fn carries_stored_rows(context: Option<&Context>) -> bool {
    crate::shadow::dry_run().is_some()
        || context.is_some_and(|context| {
            let content_type = context.request.header_or_empty("content-type");
            content_type
                .split(';')
                .next()
                .unwrap_or_default()
                .trim()
                .eq_ignore_ascii_case(crate::shadow::REPLAY_CONTENT_TYPE)
        })
}

/// Finishes the span of a request that failed with the server error `error`.
pub(crate) fn report(state: &State, context: Option<&Context>, error: &Error) {
    let span = Span::new(ACTION);
    span.set("region", state.config.region.as_str());
    if state.is_shadow() {
        span.set("shadow", "true");
    }
    if let Some(context) = context {
        span.set("http.method", context.request.method());
        span.set("http.path", context.route.path());
        if !context.project.id.is_empty() {
            span.set("project.id", context.project.id.as_str());
        }
    }
    span.set("http.response.status_code", i64::from(error.status()));
    let message = if carries_stored_rows(context) { error.kind.description() } else { &error.message };
    let failure = Failure::new(error.kind.name(), message.as_bytes())
        .code(i64::from(error.code))
        .at(error.location.file(), error.location.line());
    span.finish_with(None, Some(failure));
}
