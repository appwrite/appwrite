use std::borrow::Cow;
use std::sync::Arc;

use appwrite_compute::model::{DEPLOYMENT, payload};
use appwrite_compute::report::{Outcome, report_build};
use appwrite_core::database::Project;
use appwrite_core::database::documents::Attributes;
use appwrite_core::event::{self, FunctionMessage, Metric, WebhookMessage};
use appwrite_core::platform::State;
use appwrite_core::response::Render;
use appwrite_core::{Error, Result};
use serde::Serialize;
use serde_json::{Value, json};
use utopia_database::{Database, Document};
use utopia_span::Span;

use crate::callback::Artifact;
use crate::deployment::{Deployment, Finalized, branch};
use crate::rules::{self, Change};
use crate::runner::{Effects, Job, Limits};
use crate::state::{self, resource_type};

#[async_trait::async_trait]
pub trait Extension: Send + Sync {
    fn prepare(&self, _: &Database, _: &Project) -> Result<()> {
        Ok(())
    }

    async fn limits(&self, _: &Database, _: &Project) -> Result<Limits> {
        Ok(Limits::from_env())
    }

    fn artifact_message(&self, row: &Document, artifact: &Artifact) -> Option<&'static str> {
        artifact.user_message(row.string_or_empty("type") == "vcs")
    }

    fn enrich_usage(&self, _: &Project, _: &mut Value) {}

    async fn before_ready(&self, _: &Job<'_>, _: &Document, _: &Span) -> Result<()> {
        Ok(())
    }

    async fn after_finalized(&self, _: &Job<'_>, _: &Document, _: &Span) -> Result<()> {
        Ok(())
    }

    async fn rule_changed(&self, _: &Job<'_>, _: &Change) -> Result<()> {
        Ok(())
    }
}

pub struct Community;

impl Extension for Community {}

pub struct Appwrite<E> {
    state: Arc<State>,
    extension: E,
}

impl<E: Extension> Appwrite<E> {
    pub fn new(state: Arc<State>, extension: E) -> Self {
        Self { state, extension }
    }

    async fn publish(&self, queue: &str, message: &impl Serialize) -> Result<()> {
        self.state.publisher.publish(queue, message).await.map_err(Error::from)
    }

    async fn report(
        &self,
        deployment: &Deployment<'_>,
        project: &Project,
        resource: &Document,
        row: &Document,
        outcome: Outcome,
    ) {
        report_build(&self.state, deployment.platform, project, outcome, resource_type(row), resource, row).await;
    }
}

#[async_trait::async_trait]
impl<E: Extension> Effects for Appwrite<E> {
    fn prepare(&self, database: &Database, project: &Project) -> Result<()> {
        self.extension.prepare(database, project)
    }

    async fn limits(&self, platform: &Database, project: &Project) -> Result<Limits> {
        self.extension.limits(platform, project).await
    }

    fn artifact_message(&self, row: &Document, artifact: &Artifact) -> Option<&'static str> {
        self.extension.artifact_message(row, artifact)
    }

    async fn before_ready(&self, job: &Job<'_>, row: &Document, span: &Span) -> Result<()> {
        self.extension.before_ready(job, row, span).await
    }

    async fn finalized(&self, job: &Job<'_>, finalized: &Finalized, span: &Span) -> Result<()> {
        let row = &finalized.row;
        let resource = &finalized.resource;
        let collection = resource_type(row);
        let status = row.string_or_empty("status");
        if finalized.applied && !resource.is_empty() {
            for change in &finalized.rules {
                self.extension.rule_changed(job, change).await?;
            }
            if status == "ready" {
                let branch = branch(row);
                let is_site = collection == "sites";
                if let Some(branch) = branch
                    && (is_site || row.boolean("activate") != Some(true))
                {
                    if is_site {
                        let sites_domain = self.state.config.platform["sitesDomain"].as_str().unwrap_or_default();
                        if let Some(change) =
                            rules::preview(job.deployment.platform, job.project, resource, row, &branch, sites_domain)
                                .await?
                        {
                            self.extension.rule_changed(job, &change).await?;
                        }
                    }
                    for change in
                        rules::point(job.deployment.platform, job.project, resource, row, vec![branch]).await?
                    {
                        self.extension.rule_changed(job, &change).await?;
                    }
                }
                if is_site {
                    self.publish(
                        &self.state.config.queue_screenshots,
                        &json!({
                            "project": job.project.trimmed_payload(),
                            "deploymentId": row.id(),
                        }),
                    )
                    .await?;
                }
            }
            job.deployment.schedule(collection, resource, utopia_database::datetime::Timestamp::now()).await?;
            if status == "ready" {
                self.report(&job.deployment, job.project, resource, row, Outcome::Ready).await;
            } else if status == "failed" {
                self.report(&job.deployment, job.project, resource, row, Outcome::Failed).await;
            }
        }
        self.extension.after_finalized(job, row, span).await
    }

    async fn processing(&self, deployment: &Deployment<'_>, project: &Project, row: &Document) {
        if appwrite_compute::report::is_shown(row) {
            match deployment.resource(row).await {
                Ok(resource) => self.report(deployment, project, &resource, row, Outcome::Processing).await,
                Err(error) => tracing::warn!(%error, "Build processing status could not be reported"),
            }
        }
    }

    async fn realtime(&self, project: &Project, row: &Document) -> Result<()> {
        let (pattern, params, events) = event_details(row)?;
        let readers = project.read_roles();
        let parent = project.document.string_or_empty("parentId");
        let environment = project.document.string_or_empty("environmentId");
        let scope = if parent.is_empty() || environment.is_empty() {
            Cow::Borrowed(project.id.as_str())
        } else {
            Cow::Owned(format!("{parent}.environments.{environment}"))
        };
        if let Some(target) = event::console_realtime_target(&pattern, &params, &scope, &readers) {
            let value = php_std::Value::Array(row.array_copy()).to_json();
            let text = serde_json::value::to_raw_value(&value).map_err(|error| Error::internal(error.to_string()))?;
            if let Some(message) = target.message(None, &events, &text)
                && let Err(error) = self.state.publish("realtime", &message).await
            {
                tracing::warn!(%error, "Realtime send failed");
            }
        }
        Ok(())
    }

    async fn terminal(&self, project: &Project, row: &Document) -> Result<()> {
        let (_, _, events) = event_details(row)?;
        let project = project.message_payload();
        let mut body = payload(Render::default(), &DEPLOYMENT, row, &[])?;
        if let Some(fields) = body.as_object_mut() {
            // The queue event uses the PHP deployment model's nullable fields.
            fields.remove("buildId");
            for (name, value) in fields {
                if matches!(row.raw(name), Some(utopia_database::Value::Null)) {
                    *value = Value::Null;
                }
            }
        }
        let body = serde_json::value::to_raw_value(&body).map_err(|error| Error::internal(error.to_string()))?;
        let webhook = WebhookMessage::new(&project, &Value::Null, &body, &events);
        self.publish(&self.state.config.queue_webhooks, &webhook).await?;
        let function = FunctionMessage::new(&project, &Value::Null, &body, &events, &self.state.config.platform);
        self.publish(&self.state.config.queue_functions, &function).await
    }

    async fn usage(
        &self,
        project: &Project,
        resource: &Document,
        row: &Document,
        extension: Option<i64>,
    ) -> Result<()> {
        let specification = appwrite_runtimes::specification(&resource.string_or_empty("buildSpecification"));
        let seconds = if row.string_or_empty("buildStartedAt").is_empty() {
            if extension.is_some() {
                return Ok(());
            }
            0
        } else {
            extension.or_else(|| state::duration(row)).unwrap_or_default()
        };
        let duration = seconds.saturating_mul(1000);
        let megabyte_seconds = seconds.saturating_mul(specification.memory).saturating_mul(specification.cpus as i64);
        let collection = resource_type(row);
        let mut metrics = Vec::new();
        let mut add = |key: &str, value| {
            metrics.push(Metric {
                key: key.to_owned(),
                value,
                resource_type: collection.trim_end_matches('s').to_owned(),
                resource_id: resource.id().to_owned(),
                resource_internal_id: resource.sequence_text(),
                ..Metric::default()
            })
        };
        if extension.is_none() {
            let status = if row.string_or_empty("status") == "ready" { "success" } else { "failed" };
            add(&format!("builds.{status}"), 1);
            add(&format!("builds.compute.{status}"), duration);
            add(&format!("{collection}.builds.{status}"), 1);
            add(&format!("{collection}.builds.compute.{status}"), duration);
            add("builds", 1);
            add("builds.storage", state::size(row, "buildSize"));
        } else {
            add("builds.compute.failed", duration);
            add(&format!("{collection}.builds.compute.failed"), duration);
        }
        add("builds.compute", duration);
        add("builds.mbSeconds", megabyte_seconds);
        if extension.is_none() {
            add(&format!("{collection}.builds"), 1);
            add(&format!("{collection}.builds.storage"), state::size(row, "buildSize"));
        }
        add(&format!("{collection}.builds.compute"), duration);
        add(&format!("{collection}.builds.mbSeconds"), megabyte_seconds);
        let mut message = event::usage_message(project.trimmed_payload(), &metrics);
        self.extension.enrich_usage(project, &mut message);
        self.publish(&self.state.config.queue_usage, &message).await
    }
}

type Event = (String, Vec<(String, String)>, Vec<String>);

fn event_details(row: &Document) -> Result<Event> {
    let kind = resource_type(row);
    let name = if kind == "sites" { "siteId" } else { "functionId" };
    let pattern = format!("{kind}.[{name}].deployments.[deploymentId].update");
    let params =
        vec![(name.to_owned(), row.string_or_empty("resourceId")), ("deploymentId".to_owned(), row.id().to_owned())];
    let events = event::generate_events(&pattern, &params).map_err(Error::internal)?;
    Ok((pattern, params, events))
}
