//! Error reporting shared by Appwrite's Rust processes (PHP: `app/init/span.php`): the Sentry
//! span exporter `_APP_LOGGING_CONFIG` names. The API and the queue workers install it next to
//! their own exporters, so a span that finishes with an error becomes a Sentry issue.
#![forbid(unsafe_code)]

use utopia_dsn::Dsn;
use utopia_span::Sentry;
use utopia_span::exporter::SentryField;

/// What a process reports with, as its environment gives it.
#[derive(Debug, Clone, Default)]
pub struct Logging {
    /// `_APP_LOGGING_CONFIG`: a `sentry://PROJECT_ID:KEY@HOST/` DSN. `None` or blank reports
    /// nothing.
    pub config: Option<String>,
    /// `_APP_ENV`: `production` is Sentry's `production`, anything else its `staging`.
    pub environment: String,
    /// `_APP_VERSION`: the events' release.
    pub version: String,
    /// `_APP_LOGGING_SERVICE_IDENTIFIER`, else `HOSTNAME`: the events' server name.
    pub server_name: Option<String>,
}

/// The attributes sent as Sentry tags; every other one goes to the event's context.
pub const TAGS: [&str; 12] = [
    "region",
    "project.id",
    "project.region",
    "deployment.id",
    "function.id",
    "database.id",
    "resource.id",
    "resource.region",
    "domain",
    "type",
    "mail.template",
    "mail.smtp_type",
];

/// Where an attribute goes in a Sentry event: a tag when [`TAGS`] lists it, the context
/// otherwise.
pub fn classify(key: &str) -> SentryField {
    if TAGS.contains(&key) { SentryField::Tag } else { SentryField::Context }
}

/// The Sentry exporter of `logging`, or `None` when no DSN is configured. An invalid DSN is
/// written to standard error and reports nothing, as a blank one.
pub fn sentry(logging: &Logging, classifier: fn(&str) -> SentryField) -> Option<Sentry> {
    let raw = logging.config.as_deref()?.trim();
    if raw.is_empty() {
        return None;
    }
    match parse_sentry_dsn(raw).and_then(|dsn| exporter(&dsn, logging, classifier)) {
        Ok(sentry) => Some(sentry),
        Err(error) => {
            eprintln!("Invalid _APP_LOGGING_CONFIG, error reporting is disabled: {error}");
            None
        }
    }
}

/// The exporter to Sentry's own `dsn` (`https://KEY@HOST/PROJECT_ID`) with the environment,
/// release and server name of `logging`.
pub fn exporter(dsn: &str, logging: &Logging, classifier: fn(&str) -> SentryField) -> Result<Sentry, String> {
    let environment = if logging.environment == "production" { "production" } else { "staging" };
    let mut sentry = Sentry::new(dsn)
        .map_err(|error| error.to_string())?
        .environment(environment)
        .release(logging.version.clone())
        .classifier(classifier);
    if let Some(server) = &logging.server_name {
        sentry = sentry.server_name(server.clone());
    }
    Ok(sentry)
}

/// Sentry's DSN for Appwrite's `sentry://PROJECT_ID:KEY@HOST/`.
pub fn parse_sentry_dsn(raw: &str) -> Result<String, String> {
    let dsn = Dsn::parse(raw).map_err(|error| error.to_string())?;
    if dsn.scheme() != "sentry" {
        return Err("Only the sentry:// scheme is supported".to_string());
    }
    let project = String::from_utf8_lossy(dsn.user().unwrap_or_default());
    let key = String::from_utf8_lossy(dsn.password().unwrap_or_default());
    let host = dsn.host();
    if project.is_empty() || key.is_empty() || host.is_empty() {
        return Err("Invalid Sentry DSN: must include project ID, key, and host".to_string());
    }
    let port = dsn.port().map_or_else(String::new, |port| format!(":{port}"));
    Ok(format!("https://{key}@{host}{port}/{project}"))
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use utopia_span::{Failure, Span};

    use super::{Logging, classify, parse_sentry_dsn, sentry};

    fn logging(config: &str) -> Logging {
        Logging {
            config: Some(config.to_owned()),
            environment: "production".to_owned(),
            version: "1.53.219".to_owned(),
            server_name: Some("worker-audits-abc".to_owned()),
        }
    }

    #[test]
    fn an_appwrite_dsn_is_sentry_s_own() {
        assert_eq!(
            parse_sentry_dsn("sentry://42:pub_key@o0.ingest.sentry.io/").unwrap(),
            "https://pub_key@o0.ingest.sentry.io/42"
        );
        assert_eq!(
            parse_sentry_dsn("sentry://42:pub_key@sentry.internal:9000/").unwrap(),
            "https://pub_key@sentry.internal:9000/42"
        );
    }

    #[test]
    fn the_exporter_carries_the_environment_release_server_and_tags() {
        let sentry = sentry(&logging("sentry://42:pub_key@o0.ingest.sentry.io/"), classify).expect("a valid DSN");
        let failed = Span::new("worker.audits");
        failed.set("region", "fra").set("queue.name", "v1-audits");
        failed.finish_with(None, Some(Failure::new("ClickHouse", "HTTP 500: overloaded")));

        let request = sentry.request(&failed).expect("an error span builds an envelope");
        assert_eq!(request.url, "https://o0.ingest.sentry.io/api/42/envelope/");
        assert!(request.headers.iter().any(|(k, v)| *k == "X-Sentry-Auth" && v.contains("sentry_key=pub_key")));
        let body = String::from_utf8(request.body).unwrap();
        let event: Value = serde_json::from_str(body.lines().nth(2).unwrap()).unwrap();
        assert_eq!(event["environment"], "production");
        assert_eq!(event["release"], "1.53.219");
        assert_eq!(event["server_name"], "worker-audits-abc");
        assert_eq!(event["transaction"], "worker.audits");
        assert_eq!(event["tags"]["region"], "fra");
        assert_eq!(event["contexts"]["custom"]["queue.name"], "v1-audits");
    }

    #[test]
    fn any_environment_but_production_is_staging() {
        let mut logging = logging("sentry://42:pub_key@o0.ingest.sentry.io/");
        logging.environment = "development".to_owned();
        logging.server_name = None;
        let sentry = sentry(&logging, classify).unwrap();
        let failed = Span::new("job");
        failed.finish_with(None, Some(Failure::new("Error", "boom")));
        let body = String::from_utf8(sentry.request(&failed).unwrap().body).unwrap();
        let event: Value = serde_json::from_str(body.lines().nth(2).unwrap()).unwrap();
        assert_eq!(event["environment"], "staging");
        assert!(event.get("server_name").is_none());
    }

    #[test]
    fn no_or_an_invalid_dsn_reports_nothing() {
        assert!(sentry(&Logging::default(), classify).is_none());
        for bad in ["", "  ", "https://key@sentry.io/42", "sentry://onlyhost", "sentry://42@sentry.io/"] {
            assert!(sentry(&logging(bad), classify).is_none(), "{bad}");
        }
    }
}
