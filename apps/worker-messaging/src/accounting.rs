//! Appwrite Usage Context and the stats-usage publisher's message.
use serde_json::{Value, json};

pub fn usage(
    project: &Value,
    id: &str,
    sequence: &str,
    channel: &str,
    provider: &str,
    total: usize,
    delivered: usize,
) -> Value {
    let mut metrics = Vec::with_capacity(9);
    for prefix in ["messages".to_owned(), format!("messages.{channel}"), format!("messages.{channel}.{provider}")] {
        for (suffix, value) in [("", total), (".sent", delivered), (".failed", total.saturating_sub(delivered))] {
            metrics.push(json!({"key":format!("{prefix}{suffix}"),"value":value,
                "path":"","method":"","status":0,"service":"","resourceType":"message",
                "resourceId":id,"resourceInternalId":sequence,"resourcePath":"","teamId":"",
                "teamInternalId":"","country":"","region":"","hostname":"","userAgent":"",
                "ip":"","sdk":"","sdkVersion":"","protocol":"","accept":"","acceptLanguage":"","queryKeys":""}));
        }
    }
    json!({"project":project,"metrics":metrics,"reduce":[]})
}

use appwrite_core::database::documents::Attributes;
use utopia_database::{Database, Document, Query, Value as Field};
use utopia_messaging::Status;

/// An adapter exception covers the pending addresses, even if earlier
/// attempts have already produced individual results for other addresses.
pub struct Outcomes {
    pub statuses: Vec<Status>,
    pub exception: Vec<usize>,
}
impl From<Vec<Status>> for Outcomes {
    fn from(statuses: Vec<Status>) -> Self {
        Self { statuses, exception: Vec::new() }
    }
}

#[derive(Default)]
pub struct Totals {
    pub sent: usize,
    pub expired: usize,
    pub failed: usize,
    pub unconfirmed: usize,
    pub wakes: usize,
    pub errors: Vec<&'static str>,
    pub providers: indexmap::IndexMap<String, String>,
}

impl Totals {
    pub fn provider(&mut self, p: &Document) {
        self.providers.entry(p.id().into()).or_insert_with(|| {
            format!("{} {} {}", p.string_or_empty("name"), p.string_or_empty("provider"), p.string_or_empty("type"))
        });
    }
    pub fn fail(&mut self, count: usize, description: &'static str) {
        self.failed += count;
        if self.errors.len() < 100 {
            self.errors.push(description);
        }
    }
    pub fn apply(&mut self, outcomes: &Outcomes, wake: bool) {
        let mut shared = outcomes.exception.iter().copied().peekable();
        for (index, status) in outcomes.statuses.iter().enumerate() {
            if wake {
                self.wakes += usize::from(*status == Status::Success);
                continue;
            }
            // Indices stay in recipient order as the pending set shrinks.
            if shared.next_if_eq(&index).is_some() && shared.peek().is_some() {
                self.failed += 1;
                self.unconfirmed += usize::from(matches!(status, Status::Unconfirmed(_)));
                continue;
            }
            match status {
                Status::Success => self.sent += 1,
                Status::Expired => self.expired += 1,
                Status::Failure(e) => self.fail(1, e.error),
                Status::Unconfirmed(_) => {
                    self.unconfirmed += 1;
                    self.fail(1, "Unconfirmed delivery");
                }
            }
        }
    }

    pub fn finish(mut self, message: &Document) -> Value {
        if self.providers.is_empty() {
            return failure("No valid recipients found.");
        }
        if self.sent == 0 && self.errors.is_empty() {
            self.errors.push(if self.expired > 0 { "No valid recipients found." } else { "Unknown error" });
        }
        let status = if self.failed == 0 && self.errors.is_empty() { "sent" } else { "failed" };
        let mut search = message.string_or_empty("search");
        for description in self.providers.values() {
            search.push(' ');
            search.push_str(description);
        }
        json!({"deliveryErrors":self.errors,"status":status,"search":search,"deliveredTotal":self.sent,"deliveredAt":utopia_database::datetime::now()})
    }
}

pub fn failure(error: &str) -> Value {
    json!({"status":"failed","deliveryErrors":[error]})
}

pub async fn expire(db: &Database, identifier: &str) -> utopia_database::Result<()> {
    let target = db.find_one("targets", vec![Query::equal("identifier", [identifier])]).await?;
    if !target.is_empty() {
        db.update_document("targets", target.id(), Document::from_pairs([("expired", Field::Bool(true))])?).await?;
        db.purge_cached_document("users", &target.string_or_empty("userId")).await?;
    }
    Ok(())
}
