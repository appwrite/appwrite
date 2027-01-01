//! CE's job handler for the alerts queue.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use appwrite_core::database::Project;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::State;
use appwrite_core::{Error, Result};
use serde::Deserialize;
use serde_json::Value;
use utopia_async::sync::Mutex;
use utopia_database::datetime::Timestamp;
use utopia_database::value::to_text;
use utopia_database::{Authorization, Database, Document};
use utopia_span::Span;

use crate::evaluation::{self, Notice, Publications, Reading, Status};
use crate::meter::Meter;
use crate::notice::Notifications;
use crate::{publications, schedules};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Job {
    pub project: ProjectContext,
    pub monitor_id: String,
    pub alert_id: String,
    pub result: Option<Value>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ProjectContext {
    #[serde(rename = "$id")]
    pub id: String,
    #[serde(rename = "$sequence")]
    pub sequence: String,
}

pub struct Handler {
    pub state: Arc<State>,
    pub registry: Value,
    pub regions: Value,
    pub config_directory: PathBuf,
    pub meter: Option<Meter>,
    ready: Mutex<Option<(Instant, bool)>>,
}

impl Handler {
    pub fn new(
        state: Arc<State>,
        registry: Value,
        regions: Value,
        config_directory: PathBuf,
        meter: Option<Meter>,
    ) -> Self {
        Self { state, registry, regions, config_directory, meter, ready: Mutex::new(None) }
    }

    pub async fn usage_ready(&self) -> Result<()> {
        let mut cache = self.ready.lock().await;
        let ready = match *cache {
            Some((checked, ready)) if checked.elapsed() < Duration::from_secs(15) => ready,
            _ => {
                let ready = self.state.check_usage_health().await.is_ok();
                *cache = Some((Instant::now(), ready));
                ready
            }
        };
        if !ready {
            return Err(Error::internal("Usage schema is not ready"));
        }
        Ok(())
    }

    pub async fn process(&self, job: &Job) -> Result<()> {
        let database = self.state.databases.platform(Arc::new(Authorization::default()))?;
        let project = project(&database, &job.project, &self.state.config.region).await?;
        let publisher = Publisher { handler: self, database: &database };
        if !job.alert_id.is_empty() {
            if let Some(span) = Span::current() {
                span.set("alert.id", job.alert_id.as_str());
            }
            return evaluation::due(&database, &project, &job.alert_id, &self.state.config.region, &publisher).await;
        }
        let span = Span::current();
        if let Some(span) = &span {
            span.set("monitor.id", job.monitor_id.as_str());
        }
        if project.is_empty() {
            return Ok(());
        }
        let monitor = database
            .authorization()
            .skip(database.get_document("monitors", &job.monitor_id, Vec::new(), false))
            .await?;
        if monitor.is_empty() {
            let mut monitor = Document::default();
            monitor.put("$id", job.monitor_id.as_str().into());
            monitor.put("region", project.string_or_empty("region").as_str().into());
            monitor.put("projectId", project.id().into());
            return schedules::stop(&database, &monitor).await;
        }
        if let Some(span) = &span {
            let id = monitor.string("monitorId").filter(|id| !id.is_empty()).unwrap_or_else(|| monitor.id().into());
            span.set("monitor.id", id.as_str());
        }
        if !enabled(&monitor, &project) || !self.state.config.usage_stats {
            return Ok(());
        }

        self.usage_ready().await?;
        let meter = self.meter.as_ref().ok_or_else(|| Error::internal("Usage schema is not ready"))?;
        let database_for_project =
            self.state.databases.project(&Project::from(&project), Arc::new(Authorization::default()))?;
        let at = Timestamp::now();
        match meter.measure(&database_for_project, &monitor, &project.sequence_text(), at).await? {
            Some(value) => {
                evaluation::evaluate(
                    &database,
                    &Reading { monitor: &monitor, project: &project, value, at },
                    &publisher,
                )
                .await
            }
            None => {
                if let Some(span) = &span {
                    span.set("monitor.noData", true);
                }
                evaluation::record_missing(&database, &monitor, at).await
            }
        }
    }
}

pub fn enabled(monitor: &Document, project: &Document) -> bool {
    monitor.boolean("enabled").unwrap_or_default()
        && monitor.get("projectInternalId").map(to_text).unwrap_or_default() == project.sequence_text()
}

pub async fn project(database: &Database, context: &ProjectContext, region: &str) -> Result<Document> {
    if context.id.is_empty() {
        return Ok(Document::default());
    }
    if context.id == Project::CONSOLE {
        let mut console = Document::default();
        console
            .put("$id", Project::CONSOLE.into())
            .put("$sequence", Project::CONSOLE.into())
            .put("name", "Console".into())
            .put("region", region.into());
        return Ok(console);
    }
    let project =
        database.authorization().skip(database.get_document("projects", &context.id, Vec::new(), false)).await?;
    if let Some(span) = Span::current() {
        span.set("project.id", project.id());
    }
    if !context.sequence.is_empty() && project.sequence_text() != context.sequence {
        return Ok(Document::default());
    }
    Ok(project)
}

struct Publisher<'a> {
    handler: &'a Handler,
    database: &'a Database,
}

impl Publications for Publisher<'_> {
    async fn opened(&self, _reading: &Reading<'_>, alert: Document) -> Result<Document> {
        Ok(alert)
    }

    async fn notify(&self, reading: &Reading<'_>, alert: &Document, notice: Notice<'_>) -> Result<Vec<String>> {
        let notifications = Notifications {
            state: &self.handler.state,
            database: self.database,
            registry: &self.handler.registry,
            regions: &self.handler.regions,
            config_directory: &self.handler.config_directory,
        };
        let path = format!("/projects/{}/usage", reading.project.id());
        notifications.usage_notice(reading, alert, notice, &path).await
    }

    async fn transition(&self, reading: &Reading<'_>, alert: &Document, status: Status) -> Result<()> {
        publications::transition(&self.handler.state, reading, alert, status, None).await
    }

    async fn usage(&self, reading: &Reading<'_>, status: Status) -> Result<()> {
        publications::usage(&self.handler.state, reading, status).await
    }
}
