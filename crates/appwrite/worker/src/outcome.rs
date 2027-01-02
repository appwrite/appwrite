//! How a worker's message span ends: `outcome` and `reason` on the one span written per message,
//! and `security` for the messages whose span is always written.
//!
//! `outcome` is one of [`Outcome`]'s values. `reason` says why a message was skipped, retried or
//! failed, in a short `snake_case` word such as `project_not_found`. The keys each worker wrote
//! before (`webhooks.skipped`, `execution.skipped`, `mail.status`) stay for one release.

use utopia_span::Span;

/// What became of a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The message did its work.
    Success,
    /// The message had nothing to do, such as for a project deleted since it was queued.
    Skipped,
    /// The message failed and the queue delivers it again.
    Retry,
    /// The message failed and is not delivered again.
    Failed,
}

impl Outcome {
    /// The value written as `outcome`.
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Success => "success",
            Outcome::Skipped => "skipped",
            Outcome::Retry => "retry",
            Outcome::Failed => "failed",
        }
    }
}

/// Records on `span` what became of its message, and why when `reason` is given.
pub fn record(span: &Span, outcome: Outcome, reason: Option<&str>) {
    span.set("outcome", outcome.as_str());
    if let Some(reason) = reason.filter(|r| !r.is_empty()) {
        span.set("reason", reason);
    }
}

/// Marks `span` as one of a security class, such as `auth.mail` or `webhook.delivery`, which the
/// workers' sampler always writes.
pub fn security(span: &Span, class: &str) {
    span.set("security", class);
}

/// Whether `span` is of a security class.
pub fn is_security(span: &Span) -> bool {
    span.get("security").as_str().is_some_and(|class| !class.is_empty())
}

#[cfg(test)]
mod tests {
    use utopia_span::Span;

    use super::{Outcome, is_security, record, security};
    use crate::sample;

    #[test]
    fn outcome_and_reason_are_written_on_the_span() {
        let span = Span::new("worker.webhooks");
        record(&span, Outcome::Skipped, Some("project_not_found"));
        assert_eq!(span.get("outcome").as_str(), Some("skipped"));
        assert_eq!(span.get("reason").as_str(), Some("project_not_found"));

        let span = Span::new("worker.webhooks");
        record(&span, Outcome::Success, None);
        assert_eq!(span.get("outcome").as_str(), Some("success"));
        assert!(span.get("reason").is_null());
    }

    #[test]
    fn security_spans_are_always_sampled() {
        let span = Span::new("worker.mails");
        span.set("level", "info").set("message.attempt", 1);
        assert!(!sample(&span));
        assert!(!is_security(&span));

        security(&span, "auth.mail");
        assert!(is_security(&span));
        assert!(sample(&span));
    }
}
