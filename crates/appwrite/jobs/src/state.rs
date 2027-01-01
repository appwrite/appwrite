//! Build state shared by exit, completion and artifact callbacks.

use appwrite_core::database::documents::Attributes;
use php_std::datetime::{DateTime, TzInfo};
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Value};

use crate::callback::Exit;

const LOG_LENGTH_LIMIT: usize = 1_000_000;
const BUILD_TIMEOUT_HEADROOM: i64 = 300;

pub fn duration(deployment: &Document) -> Option<i64> {
    match deployment.get("buildDuration") {
        Some(Value::Int(value)) => Some(*value),
        _ => None,
    }
}

pub fn emitted_at(time: &str, now: Timestamp) -> Timestamp {
    Timestamp::parse(time).unwrap_or(now).min(now)
}

pub fn elapsed(deployment: &Document, timeout: i64, ended_at: Timestamp) -> i64 {
    let Some(started_at) = deployment
        .string("buildStartedAt")
        .filter(|value| !value.is_empty())
        .or_else(|| deployment.string("$createdAt"))
    else {
        return 0;
    };

    let timezone = TzInfo::utc();
    let Ok(started_at) = DateTime::new(started_at.as_bytes(), None, &timezone) else {
        return 0;
    };

    let Ok(ended_at) = DateTime::new(ended_at.format().as_bytes(), None, &timezone) else {
        return 0;
    };

    let mut seconds = ended_at.timestamp().saturating_sub(started_at.timestamp());
    if ended_at.microsecond() > started_at.microsecond() {
        seconds = seconds.saturating_add(1);
    }
    let elapsed = seconds.max(0);
    if timeout > 0 { elapsed.min(timeout.saturating_add(BUILD_TIMEOUT_HEADROOM)) } else { elapsed }
}

pub fn exit_duration(deployment: &Document, exit: &Exit, timeout: i64, ended_at: Timestamp) -> i64 {
    let measured = exit
        .duration_seconds
        .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
        .map_or(0, |seconds| seconds.ceil() as i64);

    if exit.error.as_ref().is_some_and(|error| error.code == "job_failed") {
        measured
    } else {
        measured.max(elapsed(deployment, timeout, ended_at))
    }
}

pub fn terminal(status: &str) -> bool {
    matches!(status, "ready" | "failed" | "canceled")
}

pub fn ready_to_check(deployment: &Document) -> bool {
    !terminal(&deployment.string_or_empty("status"))
        && duration(deployment).is_some()
        && !deployment.string_or_empty("buildEndedAt").is_empty()
        && (deployment.string_or_empty("resourceType") != "sites" || !deployment.string_or_empty("adapter").is_empty())
}

pub fn append_logs(deployment: &Document, chunk: &str, now: Timestamp) -> Document {
    let mut update = Document::empty();
    if chunk.is_empty() {
        return update;
    }

    let current = deployment.string_or_empty("buildLogs");
    update.put("buildLogs", Value::from(truncate(&format!("{current}{chunk}\n")).as_str()));
    if matches!(deployment.string_or_empty("status").as_str(), "waiting" | "processing") {
        update.put("status", Value::from("building"));
        if deployment.string_or_empty("buildStartedAt").is_empty() {
            update.put("buildStartedAt", now.into());
        }
    }
    update
}

pub fn truncate(logs: &str) -> String {
    let start = logs.len().saturating_sub(LOG_LENGTH_LIMIT);
    String::from_utf8_lossy(&php_std::mb::mb_scrub(&logs.as_bytes()[start..])).into_owned()
}

pub fn resource_type(deployment: &Document) -> &'static str {
    match deployment.get("resourceType").and_then(utopia_database::value::as_str) {
        Some("sites") => "sites",
        _ => "functions",
    }
}

pub fn size(deployment: &Document, key: &str) -> i64 {
    match deployment.get(key) {
        Some(Value::Int(value)) => *value,
        _ => 0,
    }
}

pub fn complete_update(deployment: &Document, ended_at: Timestamp, timeout: i64) -> Document {
    let mut update = Document::empty();
    let status = deployment.string_or_empty("status");
    if status != "failed" && !deployment.string_or_empty("buildEndedAt").is_empty() {
        return update;
    }
    update.put("buildEndedAt", ended_at.into());
    let existing = match status.as_str() {
        "failed" => Some(duration(deployment).unwrap_or_default()),
        "ready" | "canceled" => None,
        _ => duration(deployment),
    };
    if let Some(existing) = existing {
        update.put("buildDuration", existing.max(elapsed(deployment, timeout, ended_at)).into());
    }
    update
}

pub fn outcome_update(deployment: &Document, now: Timestamp, outcome: Result<i64, &str>) -> Document {
    let mut update = Document::empty();
    let trailer = match outcome {
        Ok(build_size) => {
            update.put("status", "ready".into());
            update.put("buildSize", build_size.into());
            update.put("totalSize", build_size.saturating_add(size(deployment, "sourceSize")).into());
            let formatted = now.format();
            let clock = &formatted[11..19];
            format!("\x1b[90m[{clock}] \x1b[90m[\x1b[0mappwrite\x1b[90m]\x1b[32m Deployment finished. \x1b[0m\n")
        }
        Err(message) => {
            update.put("status", "failed".into());
            let message = if message.is_empty() { "Build failed." } else { message };
            format!("\n{message}\n")
        }
    };
    let end = deployment.string_or_empty("buildEndedAt");
    update.put("buildEndedAt", if end.is_empty() { now.into() } else { end.as_str().into() });
    let logs = deployment.string_or_empty("buildLogs");
    update.put("buildLogs", truncate(&format!("{logs}{trailer}")).as_str().into());
    update
}
