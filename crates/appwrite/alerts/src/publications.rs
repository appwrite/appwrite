//! Alert events and usage queue messages.

use appwrite_core::database::Project;
use appwrite_core::database::documents::Attributes;
use appwrite_core::event::{self, FunctionMessage, Metric, Text, WebhookMessage};
use appwrite_core::platform::{ModelExtension, State};
use appwrite_core::response::{self, Render};
use appwrite_core::{Error, Result};
use serde_json::Value;
use utopia_database::Document;

use crate::Alert;
use crate::evaluation::{Reading, Status};

/// Publish webhooks and functions in order. The PHP realtime adapter logs errors
/// and continues, so a failed realtime publish does not retry the evaluation.
pub async fn transition(
    state: &State,
    reading: &Reading<'_>,
    alert: &Document,
    status: Status,
    extension: Option<&ModelExtension>,
) -> Result<()> {
    let project = Project::from(reading.project);
    if project.id.is_empty() || project.is_console() || alert.string_or_empty("projectId") != project.id {
        return Ok(());
    }

    let pattern = match status {
        Status::Firing => "monitors.[monitorId].alerts.[alertId].create",
        Status::Ok => "monitors.[monitorId].alerts.[alertId].update",
    };
    let params =
        [("monitorId".to_owned(), alert.string_or_empty("monitorId")), ("alertId".to_owned(), alert.id().to_owned())];
    let events = event::generate_events(pattern, &params).map_err(Error::internal)?;
    let model = Alert::answer(alert, Render::default(), extension)?;
    let json = String::from_utf8(response::current(&model)).map_err(|error| Error::internal(error.to_string()))?;
    let payload = Text::new(&json).map_err(|error| Error::internal(error.to_string()))?;
    let user = Value::Null;
    let context = project.message_payload();

    let webhook = WebhookMessage::new(&context, &user, &payload, &events);
    state.publisher.publish(&state.config.queue_webhooks, &webhook).await?;
    let function = FunctionMessage::new(&context, &user, &payload, &events, &state.config.platform);
    state.publisher.publish(&state.config.queue_functions, &function).await?;
    if let Some(target) = event::console_realtime_target(pattern, &params, &project.id, &project.read_roles())
        && let Some(message) = target.message(None, &events, &payload)
    {
        let _ = state.publish("realtime", &message).await;
    }
    Ok(())
}

pub async fn usage(state: &State, reading: &Reading<'_>, status: Status) -> Result<()> {
    let project = Project::from(reading.project);
    let monitor = reading.monitor;
    let key = match status {
        Status::Firing => "alerts.fired",
        Status::Ok => "alerts.resolved",
    };
    let metric = Metric {
        key: key.to_owned(),
        value: 1,
        service: "alerts".to_owned(),
        resource_type: "monitor".to_owned(),
        resource_id: monitor.string("monitorId").filter(|id| !id.is_empty()).unwrap_or_else(|| monitor.id().into()),
        resource_internal_id: monitor.sequence_text(),
        ..Metric::default()
    };
    let message = event::usage_message(project.trimmed_payload(), &[metric]);
    state.publisher.publish_value(&state.config.queue_usage, message).await?;
    Ok(())
}
