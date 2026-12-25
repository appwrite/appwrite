//! Model calls behind a review or a chat answer, and the usage metrics they add up to. The calls come
//! from the review service, not the project, so the metrics are published for the named project
//! directly, attributed to the repository the review or chat ran on.
use appwrite_core::Result;
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::{Project, unique_id};
use appwrite_core::event::{Metric, usage_message};
use appwrite_core::platform::Context;
use serde_json::Value as Json;
use utopia_database::{Document, Value};

use crate::service::{invalid, member, word};

/// A model call the service reports.
pub(crate) struct Call {
    role: String,
    provider: String,
    model: String,
    input: i64,
    output: i64,
    cached: i64,
    reasoning: i64,
    duration: i64,
}

impl Call {
    pub(crate) fn read_all(entries: &[(String, Json)]) -> Result<Vec<Self>> {
        entries
            .iter()
            .map(|(index, entry)| {
                Self::read(entry).ok_or_else(|| {
                    invalid(format!("Usage {index} is invalid: it needs role, provider, model, inputTokens, outputTokens and durationMs, with counts as non-negative integers."))
                })
            })
            .collect()
    }

    fn read(entry: &Json) -> Option<Self> {
        let text = |key, size| word(entry, key, size).map(str::to_owned);
        let count = |key| member(entry, key)?.as_i64().filter(|count| *count >= 0);
        let optional = |key| if member(entry, key).is_none() { Some(0) } else { count(key) };
        Some(Self {
            role: text("role", 32)?,
            provider: text("provider", 64)?,
            model: text("model", 128)?,
            input: count("inputTokens")?,
            output: count("outputTokens")?,
            cached: optional("cachedInputTokens")?,
            reasoning: optional("reasoningTokens")?,
            duration: count("durationMs")?,
        })
    }

    /// The call as a `reviewUsage` row of `resource`, a row of `collection`.
    pub(crate) fn row(&self, collection: &str, resource: &Document) -> Document {
        let mut row = Document::default();
        row.put("$id", unique_id().as_str().into());
        row.put("resourceType", collection.into());
        row.put("resourceId", resource.id().into());
        row.put("resourceInternalId", resource.sequence_text().as_str().into());
        row.put("role", self.role.as_str().into());
        row.put("provider", self.provider.as_str().into());
        row.put("model", self.model.as_str().into());
        row.put("inputTokens", Value::Int(self.input));
        row.put("outputTokens", Value::Int(self.output));
        row.put("cachedInputTokens", Value::Int(self.cached));
        row.put("reasoningTokens", Value::Int(self.reasoning));
        row.put("duration", Value::Int(self.duration));
        row
    }
}

/// Token totals, overall and per model.
pub(crate) async fn publish_tokens(context: &Context, project: &Project, resource: &Document, calls: &[Call]) {
    let mut metrics = Vec::with_capacity(calls.len() * 6);
    for call in calls {
        metrics.extend([
            ("reviews.tokens.input".to_owned(), call.input),
            ("reviews.tokens.output".to_owned(), call.output),
            ("reviews.tokens.cachedInput".to_owned(), call.cached),
            ("reviews.tokens.reasoning".to_owned(), call.reasoning),
            (format!("reviews.tokens.{}.input", call.model), call.input),
            (format!("reviews.tokens.{}.output", call.model), call.output),
        ]);
    }
    publish(context, project, resource, metrics).await;
}

pub(crate) async fn publish(context: &Context, project: &Project, resource: &Document, metrics: Vec<(String, i64)>) {
    if metrics.is_empty() || !context.state.config.usage_stats {
        return;
    }
    let repository = resource.string_or_empty("repositoryId");
    let sequence = resource.string_or_empty("repositoryInternalId");
    let metrics: Vec<Metric> = metrics
        .into_iter()
        .map(|(key, value)| Metric {
            key,
            value,
            service: "reviews".to_owned(),
            resource_type: "repository".to_owned(),
            resource_id: repository.clone(),
            resource_internal_id: sequence.clone(),
            ..Metric::default()
        })
        .collect();
    let mut message = usage_message(project.trimmed_payload(), &metrics);
    // The metrics are the named project's, so the request's query string is not theirs.
    context.state.hooks.usage(project, "", &mut message);
    context.enqueue(&context.state.config.queue_usage, &message).await;
}
