//! A monitor's transition after a reading has been measured.
//!
//! The worker's editions share the ordering of writes and publications. Cloud
//! can attach probe data and repair ownership on the alert before publishing it.

use std::future::Future;

use appwrite_core::database::documents::Attributes;
use appwrite_core::database::list_cache::md5;
use appwrite_core::{Error, Result};
use utopia_database::datetime::Timestamp;
use utopia_database::value::{list, to_text};
use utopia_database::{Database, Document, Kind, Query, Value};

use crate::{escalations, http};

const ALERTS: &str = "monitorAlerts";
const MONITORS: &str = "monitors";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Firing,
    Ok,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Firing => "firing",
            Self::Ok => "ok",
        }
    }
}

pub enum Comparator {
    Greater,
    GreaterOrEqual,
    Less,
    LessOrEqual,
}

impl Comparator {
    pub fn parse(comparator: &str) -> Result<Self> {
        match comparator {
            "greaterThan" => Ok(Self::Greater),
            "greaterThanEqual" => Ok(Self::GreaterOrEqual),
            "lessThan" => Ok(Self::Less),
            "lessThanEqual" => Ok(Self::LessOrEqual),
            _ => Err(Error::internal(format!("Invalid monitor comparator '{comparator}'"))),
        }
    }

    pub(crate) fn phrase(&self) -> &'static str {
        match self {
            Self::Greater => "above",
            Self::GreaterOrEqual => "at or above",
            Self::Less => "below",
            Self::LessOrEqual => "at or below",
        }
    }

    pub(crate) fn symbol(&self) -> &'static str {
        match self {
            Self::Greater => ">",
            Self::GreaterOrEqual => "≥",
            Self::Less => "<",
            Self::LessOrEqual => "≤",
        }
    }

    fn matches(&self, value: f64, threshold: f64) -> bool {
        match self {
            Self::Greater => value > threshold,
            Self::GreaterOrEqual => value >= threshold,
            Self::Less => value < threshold,
            Self::LessOrEqual => value <= threshold,
        }
    }

    fn worse(&self, value: f64, peak: f64) -> bool {
        match self {
            Self::Greater | Self::GreaterOrEqual => value > peak,
            Self::Less | Self::LessOrEqual => value < peak,
        }
    }
}

pub struct Reading<'a> {
    pub monitor: &'a Document,
    pub project: &'a Document,
    pub value: f64,
    pub at: Timestamp,
}

/// An escalation supplies an explicit audience and deduplication key. None
/// means the monitor's configured roles and the evaluation's identity.
pub struct Audience<'a> {
    pub roles: &'a [String],
    pub users: &'a [String],
    pub key: &'a str,
}

pub struct Notice<'a> {
    pub status: Status,
    pub at: Timestamp,
    pub audience: Option<Audience<'a>>,
}

pub trait Publications {
    fn owner(&self, reading: &Reading<'_>) -> (String, String) {
        let project = reading.project;
        (project.string_or_empty("teamId"), project.get("teamInternalId").map(to_text).unwrap_or_default())
    }

    fn opened(&self, reading: &Reading<'_>, alert: Document) -> impl Future<Output = Result<Document>>;

    fn notify(
        &self,
        reading: &Reading<'_>,
        alert: &Document,
        notice: Notice<'_>,
    ) -> impl Future<Output = Result<Vec<String>>>;

    fn transition(&self, reading: &Reading<'_>, alert: &Document, status: Status) -> impl Future<Output = Result<()>>;

    fn usage(&self, reading: &Reading<'_>, status: Status) -> impl Future<Output = Result<()>>;
}

/// Applies the same state and output order as the PHP alerts worker.
pub async fn evaluate(database: &Database, reading: &Reading<'_>, publications: &impl Publications) -> Result<()> {
    let monitor = reading.monitor;
    let value = reading.value;
    let comparator = Comparator::parse(&monitor.string_or_empty("comparator"))?;
    let status = if comparator.matches(value, number(monitor, "threshold").unwrap_or_default()) {
        Status::Firing
    } else {
        Status::Ok
    };
    let previous =
        if monitor.string_or_empty("status") == Status::Firing.as_str() { Status::Firing } else { Status::Ok };

    let mut changes = Document::default();
    changes.put("value", value.into()).put("evaluatedAt", reading.at.into());
    if status != previous {
        changes.put("status", status.as_str().into());
    }

    let announced = monitor.boolean("announced").unwrap_or_default();
    let silent = monitor.string_or_empty("escalationId").is_empty()
        && matches!(monitor.get("notify"), Some(Value::Array(roles)) if roles.is_empty());
    let mut notify = false;
    if status == Status::Firing && !announced && !silent {
        let cooled = match monitor.string("triggeredAt") {
            Some(at) => {
                let triggered_at =
                    Timestamp::parse(&at).ok_or_else(|| Error::internal("Invalid monitor triggeredAt"))?;
                reading.at.unix() - triggered_at.unix() >= integer(monitor, "cooldown")
            }
            None => true,
        };
        if cooled {
            changes.put("triggeredAt", reading.at.into()).put("announced", true.into());
            notify = true;
        }
    } else if status == Status::Ok && previous == Status::Firing {
        changes.put("announced", false.into());
        notify = announced;
    }

    let access = database.authorization();
    let mut alert = if status == Status::Firing {
        let alert = publications.opened(reading, open(database, reading, publications.owner(reading)).await?).await?;
        if alert.string_or_empty("status") != Status::Firing.as_str() {
            return Ok(());
        }
        changes.put("alertId", alert.id().into());
        alert
    } else {
        if previous == Status::Firing {
            changes.put("alertId", "".into());
        }
        access
            .skip(database.find_one(
                ALERTS,
                vec![
                    Query::equal("monitorInternalId", [monitor.sequence_text()]),
                    Query::equal("status", [Status::Firing.as_str()]),
                ],
            ))
            .await?
    };

    let mut update = Document::default();
    if !alert.is_empty() {
        update.put("value", value.into());
        if status == Status::Firing {
            if comparator.worse(value, number(&alert, "peak").unwrap_or(value)) {
                update.put("peak", value.into());
            }
            if notify {
                update.put("notifications", (integer(&alert, "notifications") + 1).into());
            }
        } else {
            update.put("status", "resolved".into()).put("resolvedAt", reading.at.into());
        }
    }

    if notify {
        alert = announce(database, reading, alert, status, publications).await?;
    }
    let transitioned = !alert.is_empty() && status != previous;
    if transitioned {
        let mut payload = alert.clone();
        payload.set_many(update.array_copy())?;
        payload.put("$updatedAt", reading.at.into());
        publications.transition(reading, &payload, status).await?;
    }
    if !update.is_empty() {
        alert = access.skip(database.update_document(ALERTS, alert.id(), update)).await?;
    }
    if status == Status::Ok && !alert.is_empty() {
        escalations::stop(database, alert).await?;
    }
    access.skip(database.update_document(MONITORS, monitor.id(), changes)).await?;
    if transitioned {
        publications.usage(reading, status).await?;
    }
    Ok(())
}

/// Processes a timer on the same queue as ordinary monitor evaluations.
pub async fn due(
    database: &Database,
    project: &Document,
    alert_id: &str,
    region: &str,
    publications: &impl Publications,
) -> Result<()> {
    let access = database.authorization();
    let alert = access.skip(database.get_document(ALERTS, alert_id, Vec::new(), false)).await?;
    if project.is_empty()
        || alert.is_empty()
        || alert.get("projectInternalId").map(to_text).unwrap_or_default() != project.sequence_text()
    {
        escalations::forget(database, alert_id, region).await?;
        return Ok(());
    }

    let sequence = alert.get("monitorInternalId").map(to_text).unwrap_or_default();
    let monitor = access.skip(database.find_one(MONITORS, vec![Query::equal("$sequence", [sequence])])).await?;
    if alert.string_or_empty("status") != Status::Firing.as_str()
        || alert.get("acknowledgedAt").is_some()
        || monitor.is_empty()
    {
        escalations::stop(database, alert).await?;
        return Ok(());
    }

    let reading = Reading {
        monitor: &monitor,
        project,
        value: number(&alert, "value").unwrap_or_default(),
        at: Timestamp::now(),
    };
    escalations::send_due(database, &reading, alert, publications).await?;
    Ok(())
}

async fn announce(
    database: &Database,
    reading: &Reading<'_>,
    alert: Document,
    status: Status,
    publications: &impl Publications,
) -> Result<Document> {
    let escalation_id = reading.monitor.string_or_empty("escalationId");
    let team = reading.project.get("teamInternalId").map(to_text).unwrap_or_default();
    if status == Status::Firing && !escalation_id.is_empty() {
        let escalation = http::stored(database, "escalations", "teamInternalId", &team, &escalation_id).await?;
        if let Some(escalation) = escalation {
            let alert = escalations::start(database, alert, &escalation, reading.at).await?;
            return escalations::send_due(database, reading, alert, publications).await;
        }
    }

    let users = alert.strings("escalationUserIds");
    let audience = if alert.string_or_empty("escalationId").is_empty() {
        None
    } else {
        if users.is_empty() {
            return Ok(alert);
        }
        Some(Audience { roles: &[], users: &users, key: "" })
    };
    publications.notify(reading, &alert, Notice { status, at: reading.at, audience }).await?;
    Ok(alert)
}

pub async fn record_missing(database: &Database, monitor: &Document, at: Timestamp) -> Result<()> {
    let mut changes = Document::default();
    changes.put("value", Value::Null).put("evaluatedAt", at.into());
    database.authorization().skip(database.update_document(MONITORS, monitor.id(), changes)).await?;
    Ok(())
}

async fn open(database: &Database, reading: &Reading<'_>, owner: (String, String)) -> Result<Document> {
    let monitor = reading.monitor;
    let access = database.authorization();
    let alert =
        access.skip(database.get_document(ALERTS, &monitor.string_or_empty("alertId"), Vec::new(), false)).await?;
    if alert.string_or_empty("status") == Status::Firing.as_str() {
        return Ok(alert);
    }

    let sequence = monitor.sequence_text();
    let evaluated_at = monitor.string("evaluatedAt").or_else(|| monitor.string("$createdAt")).unwrap_or_default();
    let alert_id = md5(&format!("{sequence}:{evaluated_at}"));
    let monitor_id = monitor.string("monitorId").filter(|id| !id.is_empty()).unwrap_or_else(|| monitor.id().into());
    let name = monitor.string_or_empty("name");
    let metric = monitor.string_or_empty("metric");
    let search = [alert_id.as_str(), &monitor_id, &name, &metric]
        .into_iter()
        .filter(|text| !text.is_empty() && *text != "0")
        .collect::<Vec<_>>()
        .join(" ");
    let mut alert = Document::default();
    alert
        .put("$id", alert_id.as_str().into())
        .put("$permissions", list(Vec::<Value>::new()))
        .put("name", name.as_str().into())
        .put("monitorId", monitor_id.as_str().into())
        .put("monitorInternalId", sequence.as_str().into())
        .put("teamId", owner.0.as_str().into())
        .put("teamInternalId", owner.1.as_str().into())
        .put("projectId", monitor.string_or_empty("projectId").as_str().into())
        .put(
            "projectInternalId",
            monitor.get("projectInternalId").filter(|id| id.truthy()).cloned().unwrap_or(Value::Null),
        )
        .put("region", monitor.string_or_empty("region").as_str().into())
        .put("status", Status::Firing.as_str().into())
        .put("rules", monitor.get("rules").cloned().unwrap_or_else(|| list(Vec::<Value>::new())))
        .put(
            "severity",
            monitor.string("severity").filter(|name| !name.is_empty()).as_deref().unwrap_or("warning").into(),
        )
        .put("type", monitor.string_or_empty("type").as_str().into())
        .put("resourceType", monitor.string_or_empty("resourceType").as_str().into())
        .put("resourceId", monitor.string_or_empty("resourceId").as_str().into())
        .put("metric", metric.as_str().into())
        .put("comparator", monitor.string_or_empty("comparator").as_str().into())
        .put("threshold", number(monitor, "threshold").unwrap_or_default().into())
        .put("value", reading.value.into())
        .put("peak", reading.value.into())
        .put("notifications", 0i64.into())
        .put("search", search.as_str().into());

    match access.skip(database.create_document(ALERTS, alert)).await {
        Err(error) if error.is_a(Kind::Duplicate) => {
            Ok(access.skip(database.get_document(ALERTS, &alert_id, Vec::new(), false)).await?)
        }
        result => Ok(result?),
    }
}

pub(crate) fn number(document: &Document, attribute: &str) -> Option<f64> {
    match document.get(attribute)? {
        Value::Float(value) => Some(*value),
        Value::Int(value) => Some(*value as f64),
        value => to_text(value).parse().ok(),
    }
}

pub(crate) fn integer(document: &Document, attribute: &str) -> i64 {
    match document.get(attribute) {
        Some(Value::Int(value)) => *value,
        Some(value) => to_text(value).parse().unwrap_or_default(),
        None => 0,
    }
}
