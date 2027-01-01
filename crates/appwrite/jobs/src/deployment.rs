//! Database changes owned by a deployment callback.

use appwrite_core::database::Project;
use appwrite_core::database::documents::Attributes;
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, Query, Result, Value};
use utopia_detector::{RenderingDetector, Ssr, Static};

use crate::rules::{self, Change};
use crate::state::{self, resource_type};

const DEPLOYMENTS: &str = "deployments";

pub struct Deployment<'a> {
    pub database: &'a Database,
    pub platform: &'a Database,
    pub id: &'a str,
}

pub struct Finalized {
    pub row: Document,
    pub resource: Document,
    pub applied: bool,
    pub rules: Vec<Change>,
}

impl Deployment<'_> {
    pub async fn read(&self) -> Result<Document> {
        self.database.get_document(DEPLOYMENTS, self.id, Vec::new(), false).await
    }

    pub async fn resource(&self, deployment: &Document) -> Result<Document> {
        self.database
            .get_document(resource_type(deployment), &deployment.string_or_empty("resourceId"), Vec::new(), false)
            .await
    }

    pub async fn update(&self, fields: Document, mut guards: Vec<Query>) -> Result<i64> {
        if fields.is_empty() {
            return Ok(0);
        }
        guards.push(Query::equal("$id", [self.id]));
        guards.push(Query::not_equal("status", "canceled"));
        self.database.update_documents(DEPLOYMENTS, fields, guards, 1, None).await
    }

    pub async fn detect(&self, deployment: &Document, files: &[serde_json::Value]) -> Result<Option<&'static str>> {
        let site =
            self.database.get_document("sites", &deployment.string_or_empty("resourceId"), Vec::new(), false).await?;
        let configured = site.string_or_empty("adapter");
        let mut fields = Document::empty();
        fields.put("adapter", if configured.is_empty() { "static" } else { configured.as_str() }.into());
        if !files.is_empty() && !site.is_empty() {
            let mut detector = RenderingDetector::new(site.string_or_empty("framework"));
            detector.add_option(Ssr::new()).add_option(Static::new());
            for file in files.iter().filter_map(serde_json::Value::as_str) {
                let file = file.trim();
                if !file.is_empty() {
                    detector.add_input(file.strip_prefix("./").unwrap_or(file));
                }
            }
            let rendering = detector.detect();
            if configured == "ssr" && rendering.name() == "static" {
                return Ok(Some("Adapter mismatch. Detected: static does not match with the set adapter: ssr"));
            }
            fields.put("adapter", rendering.name().into());
            if configured.is_empty() {
                let fallback = site.string_or_empty("fallbackFile");
                fields.put(
                    "fallbackFile",
                    if fallback.is_empty() { rendering.fallback_file().unwrap_or_default() } else { fallback.as_str() }
                        .into(),
                );
            }
        }
        self.update(fields, Vec::new()).await?;
        Ok(None)
    }

    pub async fn finalize(
        &self,
        outcome: std::result::Result<i64, &str>,
        now: Timestamp,
        project: &Project,
    ) -> Result<Finalized> {
        self.database
            .with_transaction(|| async {
                let deployment = self.database.get_document(DEPLOYMENTS, self.id, Vec::new(), true).await?;
                if deployment.is_empty() || state::terminal(&deployment.string_or_empty("status")) {
                    return Ok(Finalized {
                        row: deployment,
                        resource: Document::empty(),
                        applied: false,
                        rules: Vec::new(),
                    });
                }

                let collection = resource_type(&deployment);
                let adapter = deployment.string_or_empty("adapter");
                let resource_id = deployment.string_or_empty("resourceId");
                let lock_site = outcome.is_ok() && collection == "sites" && !adapter.is_empty();
                let resource = self.database.get_document(collection, &resource_id, Vec::new(), lock_site).await?;
                let configured = resource.string_or_empty("adapter");
                let outcome = if lock_site && adapter == "static" && configured == "ssr" {
                    Err("Adapter mismatch. Detected: static does not match with the set adapter: ssr")
                } else {
                    outcome
                };
                let applied = self.update(state::outcome_update(&deployment, now, outcome), Vec::new()).await? > 0;
                let row = self.read().await?;

                let mut rules = Vec::new();
                if applied && !resource.is_empty() {
                    if outcome.is_ok() && lock_site && configured.is_empty() {
                        let patch = Document::from_pairs([
                            ("adapter", adapter.as_str().into()),
                            ("fallbackFile", attribute(&row, "fallbackFile")),
                        ])?;
                        self.database.update_document(collection, resource.id(), patch).await?;
                    }
                    self.latest(collection, &resource).await?;
                    if outcome.is_ok() && row.boolean("activate") == Some(true) {
                        let mut branches = vec![String::new()];
                        if let Some(branch) = branch(&row) {
                            branches.push(branch);
                        }
                        rules = rules::point(self.platform, project, &resource, &row, branches)
                            .await
                            .map_err(|error| utopia_database::Error::database(error.to_string()))?;
                        self.activate(collection, &resource, &row).await?;
                    }
                }
                Ok(Finalized { row, resource, applied, rules })
            })
            .await
    }

    async fn latest(&self, collection: &str, resource: &Document) -> Result<()> {
        let latest = self
            .database
            .find_one(
                DEPLOYMENTS,
                vec![
                    Query::equal("resourceType", [collection]),
                    Query::equal("resourceInternalId", [resource.sequence_text()]),
                    Query::order_desc("$createdAt", None),
                    Query::order_desc("$sequence", None),
                ],
            )
            .await?;
        if !latest.is_empty() {
            let fields = Document::from_pairs([
                ("latestDeploymentId", latest.id().into()),
                ("latestDeploymentInternalId", latest.sequence_text().as_str().into()),
                ("latestDeploymentCreatedAt", attribute(&latest, "$createdAt")),
                ("latestDeploymentStatus", attribute(&latest, "status")),
            ])?;
            self.database.update_document(collection, resource.id(), fields).await?;
        }
        Ok(())
    }

    async fn activate(&self, collection: &str, resource: &Document, deployment: &Document) -> Result<()> {
        let mut update = Document::from_pairs([
            ("live", true.into()),
            ("deploymentId", deployment.id().into()),
            ("deploymentInternalId", deployment.sequence_text().as_str().into()),
            ("deploymentCreatedAt", attribute(deployment, "$createdAt")),
        ])?;
        if collection == "sites" {
            update.put("deploymentScreenshotDark", attribute(deployment, "screenshotDark"));
            update.put("deploymentScreenshotLight", attribute(deployment, "screenshotLight"));
        }
        self.database.update_document(collection, resource.id(), update).await?;
        Ok(())
    }

    pub async fn schedule(&self, collection: &str, resource: &Document, now: Timestamp) -> Result<()> {
        let schedule_id = resource.string_or_empty("scheduleId");
        if schedule_id.is_empty() {
            return Ok(());
        }
        let resource = self.database.get_document(collection, resource.id(), Vec::new(), false).await?;
        let schedule = self.platform.get_document("schedules", &schedule_id, Vec::new(), false).await?;
        if !schedule.is_empty() {
            let expression = resource.string_or_empty("schedule");
            let interval = state::size(&resource, "interval");
            let active =
                (!expression.is_empty() || interval != 0) && !resource.string_or_empty("deploymentId").is_empty();
            let update = Document::from_pairs([
                ("resourceUpdatedAt", now.into()),
                ("schedule", expression.as_str().into()),
                ("interval", interval.into()),
                ("active", active.into()),
            ])?;
            self.platform.update_document("schedules", &schedule_id, update).await?;
        }
        Ok(())
    }
}

fn attribute(document: &Document, attribute: &str) -> Value {
    document.get(attribute).cloned().unwrap_or_else(|| "".into())
}

pub fn branch(deployment: &Document) -> Option<String> {
    let branch = deployment.string_or_empty("providerBranch");
    let installation = deployment.string_or_empty("installationId");
    (!matches!(branch.as_str(), "" | "0") && !matches!(installation.as_str(), "" | "0")).then_some(branch)
}
