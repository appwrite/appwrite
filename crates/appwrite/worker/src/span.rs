//! The spans the workers write.

use std::sync::Arc;

use appwrite_logging::Logging;
use utopia_span::{Exporter, Sentry, Span, Stdout};

use crate::Config;

/// A span with what every span of a worker carries, as `app/worker.php` sets it.
pub fn span(config: &Config, queue: &str, action: &str) -> Span {
    let span = Span::new(action);
    span.set("queue.name", queue);
    if let Some(region) = &config.region {
        span.set("region", region.as_str());
    }
    span
}

/// Continues on `span` the trace of the request or job that queued its message, as `app/worker.php`
/// does with the payload's optional `traceparent` and `requestId` keys.
///
/// A valid W3C `traceparent` (`00-<32 hex>-<16 hex>-<2 hex>`) gives the span its trace id, and its
/// parent id becomes `span.parent_id`; a request id of 8 to 128 ASCII letters, digits, `.`, `_`, `:`
/// or `-` is written as `request.id`. A message queued without them, or with malformed ones, keeps
/// the span's own new trace.
pub fn continue_trace(span: &Span, traceparent: Option<&str>, request_id: Option<&str>) {
    if let Some(traceparent) = traceparent {
        let parts: Vec<&str> = traceparent.split('-').collect();
        let xdigits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit());
        if parts.len() == 4
            && parts[0] == "00"
            && xdigits(parts[1], 32)
            && xdigits(parts[2], 16)
            && xdigits(parts[3], 2)
        {
            span.set("span.trace_id", parts[1]);
            span.set("span.parent_id", parts[2]);
        }
    }
    let valid = |id: &&str| {
        (8..=128).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
    };
    if let Some(request_id) = request_id.filter(valid) {
        span.set("request.id", request_id);
    }
}

/// The workers' sampler: a `worker.*` span is written only when it failed, is not `info`, or is
/// a retry. Every other span, such as `process.start`, is written.
pub fn sample(span: &Span) -> bool {
    if span.error().is_some() || !span.action().starts_with("worker.") {
        return true;
    }
    span.get("level").as_str() != Some("info") || span.get("message.attempt").to_number() > 1.0
}

/// Stdout plus Sentry when `_APP_LOGGING_CONFIG` holds a valid `sentry://PROJECT_ID:KEY@HOST/` DSN,
/// matching `app/init/span.php`.
pub fn exporters(config: &Config) -> Vec<Arc<dyn Exporter>> {
    let mut exporters: Vec<Arc<dyn Exporter>> = vec![Arc::new(Stdout::new().sampler(sample))];
    if let Some(sentry) = sentry(config) {
        exporters.push(Arc::new(sentry));
    }
    exporters
}

fn sentry(config: &Config) -> Option<Sentry> {
    let logging = Logging {
        config: config.logging.as_ref().map(|dsn| dsn.expose().clone()),
        environment: config.environment.clone(),
        version: config.version.clone(),
        server_name: config.service_identifier.clone().or_else(|| config.hostname.clone()),
    };
    appwrite_logging::sentry(&logging, appwrite_logging::classify)
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use utopia_config::{Config as _, Environment};
    use utopia_span::{Failure, Span};

    use super::{Config, continue_trace, sample, sentry, span};

    #[test]
    fn worker_spans_sample_errors_non_info_and_retries_only() {
        let ok = Span::new("worker.audits");
        ok.set("level", "info").set("message.attempt", 1).set("span.duration", 60.0);
        assert!(!sample(&ok));

        let retry = Span::new("worker.audits");
        retry.set("level", "info").set("message.attempt", 2);
        assert!(sample(&retry));

        let warn = Span::new("worker.audits");
        warn.set("level", "warn").set("message.attempt", 1);
        assert!(sample(&warn));

        let failed = Span::new("worker.audits");
        failed.set("level", "info").set_error(Failure::new("Error", "boom"));
        assert!(sample(&failed));

        let start = Span::new("process.start");
        start.set("level", "info");
        assert!(sample(&start));
    }

    #[test]
    fn a_queued_trace_continues_on_the_worker_span() {
        let worker = Span::new("worker.mails");
        let own = worker.get("span.id");
        continue_trace(
            &worker,
            Some("00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01"),
            Some("0b6f3c2e-8a1d-4f6b-9c3e-2d7a5b8e1f40"),
        );
        assert_eq!(worker.get("span.trace_id").as_str(), Some("0af7651916cd43dd8448eb211c80319c"));
        assert_eq!(worker.get("span.parent_id").as_str(), Some("b7ad6b7169203331"));
        assert_eq!(worker.get("span.id"), own);
        assert_eq!(worker.get("request.id").as_str(), Some("0b6f3c2e-8a1d-4f6b-9c3e-2d7a5b8e1f40"));
    }

    #[test]
    fn a_message_without_a_valid_trace_keeps_its_own() {
        for (traceparent, request_id) in [
            (None, None),
            (Some("not-a-traceparent"), Some("short")),
            (Some("01-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01"), Some("has space in it")),
            (Some("00-0af7651916cd43dd8448eb211c80319z-b7ad6b7169203331-01"), Some("newline\ninside")),
        ] {
            let worker = Span::new("worker.mails");
            let own = worker.get("span.trace_id");
            continue_trace(&worker, traceparent, request_id);
            assert_eq!(worker.get("span.trace_id"), own, "{traceparent:?}");
            assert!(worker.get("span.parent_id").is_null(), "{traceparent:?}");
            assert!(worker.get("request.id").is_null(), "{request_id:?}");
        }
    }

    #[test]
    fn sentry_exporter_converts_appwrite_dsn_and_tags_errors() {
        let config = Config::load(&[&Environment::from_iter([
            ("_APP_LOGGING_CONFIG", "sentry://42:pub_key@o0.ingest.sentry.io/"),
            ("_APP_ENV", "production"),
            ("_APP_VERSION", "1.53.219"),
            ("_APP_REGION", "fra"),
            ("HOSTNAME", "worker-audits-abc"),
        ])])
        .unwrap();

        let sentry = sentry(&config).expect("valid sentry:// DSN enables Sentry");
        let failed = span(&config, "v1-audits", "worker.audits");
        failed.set("table", "projects_audits").set("mail.template", "email-otp").set("mail.smtp_type", "project");
        failed.finish_with(None, Some(Failure::new("ClickHouse", "HTTP 500: overloaded")));

        let request = sentry.request(&failed).expect("error span builds a Sentry envelope");
        assert_eq!(request.url, "https://o0.ingest.sentry.io/api/42/envelope/");
        assert!(request.headers.iter().any(|(k, v)| *k == "X-Sentry-Auth" && v.contains("sentry_key=pub_key")));
        let body = String::from_utf8(request.body).unwrap();
        let event: Value = serde_json::from_str(body.lines().nth(2).unwrap()).unwrap();
        assert_eq!(event["environment"], "production");
        assert_eq!(event["release"], "1.53.219");
        assert_eq!(event["server_name"], "worker-audits-abc");
        assert_eq!(event["transaction"], "worker.audits");
        assert_eq!(event["tags"]["region"], "fra");
        assert_eq!(event["tags"]["mail.template"], "email-otp");
        assert_eq!(event["tags"]["mail.smtp_type"], "project");
        assert_eq!(event["contexts"]["custom"]["queue.name"], "v1-audits");
        assert_eq!(event["contexts"]["custom"]["table"], "projects_audits");
    }

    #[test]
    fn the_service_identifier_names_the_server_before_the_host() {
        let config = Config::load(&[&Environment::from_iter([
            ("_APP_LOGGING_CONFIG", "sentry://42:pub_key@o0.ingest.sentry.io/"),
            ("_APP_LOGGING_SERVICE_IDENTIFIER", "mails"),
            ("HOSTNAME", "worker-mails-abc"),
        ])])
        .unwrap();

        let sentry = sentry(&config).unwrap();
        let failed = span(&config, "v1-mails", "worker.mails");
        failed.finish_with(None, Some(Failure::new("Smtp", "refused")));
        let body = String::from_utf8(sentry.request(&failed).unwrap().body).unwrap();
        let event: Value = serde_json::from_str(body.lines().nth(2).unwrap()).unwrap();
        assert_eq!(event["server_name"], "mails");
    }

    #[test]
    fn invalid_logging_config_disables_sentry_instead_of_failing() {
        for bad in ["https://key@sentry.io/42", "sentry://onlyhost", "sentry://42@sentry.io/", "", "  "] {
            let config = Config::load(&[&Environment::from_iter([("_APP_LOGGING_CONFIG", bad)])]).unwrap();
            assert!(sentry(&config).is_none(), "{bad:?}");
        }
    }
}
