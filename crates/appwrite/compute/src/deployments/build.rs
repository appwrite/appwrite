//! Persistence and Jobs handoff shared by deployment creation routes.
use appwrite_core::bus::events::RuleCreated;
use appwrite_core::database::{documents::Attributes, unique_id};
use appwrite_core::platform::ActionContext;
use appwrite_core::{CustomType, Error, ErrorType, Result};
use md5::{Digest, Md5};
use serde_json::Value as Json;
use utopia_database::{
    Database, Document, PermissionType, Query, Value,
    datetime::{self, Timestamp},
};
use utopia_system::env_or;

use super::job;

/// Record upload progress without starting a build.
pub async fn upload(
    context: &mut ActionContext<'_>,
    resource: &Document,
    mut deployment: Document,
) -> Result<Document> {
    let db = context.db()?;
    if deployment.sequence().is_some() {
        let id = deployment.id().to_owned();
        return Ok(db.update_document("deployments", &id, deployment).await?);
    }
    deployment.put("$permissions", Value::from_json(&serde_json::json!(["read(\"any\")"])));
    deployment.put("resourceInternalId", resource.sequence().cloned().unwrap_or_default());
    deployment.put("resourceId", resource.id().into());
    deployment.put("resourceType", resource.collection().into());
    Ok(db.create_document("deployments", deployment).await?)
}

/// A site gets a preview once when its deployment is first created.
pub async fn preview(
    context: &mut ActionContext<'_>,
    resource: &Document,
    deployment: &Document,
    include_search: bool,
) -> Result<()> {
    let domains = context.config().platform["sitesDomain"].as_str().unwrap_or_default();
    let domain = format!("{}.{}", unique_id(), domains);
    let id = if context.config().rules_md5 { hex::encode(Md5::digest(domain.as_bytes())) } else { unique_id() };
    let project = context.project();
    let mut rule = Document::from_pairs([
        ("$id", id.as_str().into()),
        ("projectId", project.id.as_str().into()),
        ("projectInternalId", project.sequence.as_str().into()),
        ("domain", domain.as_str().into()),
        ("type", "deployment".into()),
        ("trigger", "deployment".into()),
        ("deploymentId", deployment.id().into()),
        ("deploymentInternalId", deployment.sequence_text().as_str().into()),
        ("deploymentResourceType", "site".into()),
        ("deploymentResourceId", resource.id().into()),
        ("deploymentResourceInternalId", resource.sequence_text().as_str().into()),
        ("status", "verified".into()),
        ("certificateId", "".into()),
        ("owner", "Appwrite".into()),
        ("region", project.region.as_str().into()),
    ])?;
    if include_search {
        rule.put("search", format!("{id} {domain}").as_str().into());
    }
    let db = context.platform_db()?;
    let rule = db.authorization().skip(db.create_document("rules", rule)).await?;
    context.dispatch(&RuleCreated { rule }).await;
    Ok(())
}

pub(super) fn runtime_key(resource: &Document) -> String {
    resource.string_or_empty(if resource.collection() == "sites" { "buildRuntime" } else { "runtime" })
}

pub fn assert_buildable(context: &ActionContext<'_>, resource: &Document) -> Result<()> {
    if let Some(reason) =
        context.runtime_stages().refusal(&runtime_key(resource), Timestamp::now(), resource.collection())
    {
        return Err(Error::with_message(ErrorType::FunctionRuntimeFrozen, reason));
    }
    Ok(())
}

const LIMIT: CustomType = CustomType {
    name: "deployment_rate_limit_exceeded",
    code: 429,
    description: "This project has reached the number of deployments its organization's plan allows in this period. Please try again after the limit resets, or upgrade to a higher plan.",
    publish: true,
};

async fn admit(context: &mut ActionContext<'_>, resource: &Document) -> Result<()> {
    assert_buildable(context, resource)?;
    if !context.config().edition.eq_ignore_ascii_case("cloud") {
        return Ok(());
    }
    if resource.collection() == "functions" && resource.string("version").as_deref().unwrap_or("v2") == "v2" {
        return Err(Error::with_message(
            ErrorType::FunctionRuntimeUnsupported,
            "This function uses the v2 runtime format, which is no longer supported. Create a new function to deploy this code.",
        ));
    }
    let mode = env_or("_APP_DEPLOYMENT_LIMITS", "disabled");
    if mode == "disabled" {
        return Ok(());
    }
    // PHP treats missing admission limits as zero. The upload budget still requires a valid team and plan.
    let Some(plan) = context.plan() else {
        tracing::warn!("Deployment plan unavailable, skipping deployment limits");
        return Ok(());
    };
    for count in [false, true] {
        for (window, field, seconds) in [("hour", "deploymentsPerHour", 3600), ("day", "deploymentsPerDay", 86400)] {
            let limit = plan.get(field).and_then(Json::as_i64).unwrap_or_default();
            if limit == 0 {
                continue;
            }
            let key = format!("deployments-{window}:{}", context.project().id);
            if let Some(reset) = context.deployment_limit(key, limit, seconds, count, mode == "enabled").await {
                if mode != "enabled" {
                    return Ok(());
                }
                let name = plan.get("name").and_then(Json::as_str).unwrap_or_default();
                let now = Timestamp::now();
                let stamp = now.add_seconds(reset - now.unix()).format();
                let at = stamp[..16].replace('T', " ");
                return Err(Error::with_message(
                    ErrorType::Custom(&LIMIT),
                    format!(
                        "This project has reached the {name} plan's limit of {limit} deployments per {window}. You can deploy again after {at} UTC."
                    ),
                ));
            }
        }
    }
    Ok(())
}

async fn unless_canceled(db: &Database, id: &str, changes: Document) -> Result<i64> {
    Ok(db
        .update_documents(
            "deployments",
            changes,
            vec![Query::equal("$id", [id]), Query::not_equal("status", "canceled")],
            1,
            None,
        )
        .await?)
}

async fn fail(db: &Database, id: &str, error: &Error, admission: bool) -> Result<()> {
    let message = if (admission && error.code < 500) || error.kind == ErrorType::VariableInvalidKey {
        error.message.as_ref()
    } else {
        "An internal error occurred while building. Please try again, and contact support if the problem persists."
    };
    let changes = Document::from_pairs([
        ("status", "failed".into()),
        ("buildLogs", format!("\n{message}\n").as_str().into()),
        ("buildEndedAt", datetime::now().as_str().into()),
    ])?;
    unless_canceled(db, id, changes).await?;
    Ok(())
}

/// API submission is direct to Jobs, including a manual upload with no remote source.
pub async fn submit(
    context: &mut ActionContext<'_>,
    resource: &Document,
    mut deployment: Document,
    timeout: i64,
    source: Option<Json>,
) -> Result<Document> {
    deployment.remove("status");
    let stored = upload(context, resource, deployment).await?;
    let id = stored.id();
    let db = context.db()?;
    if let Err(error) = admit(context, resource).await {
        fail(&db, id, &error, true).await?;
        return Err(error);
    }
    let path = job::path(context.config(), &context.project().id, id)?;
    let changes = Document::from_pairs([
        ("status", "waiting".into()),
        ("buildPath", path.as_str().into()),
        ("buildStartedAt", datetime::now().as_str().into()),
        ("buildDuration", Value::Null),
        ("buildEndedAt", Value::Null),
        ("adapter", "".into()),
    ])?;
    let queued = unless_canceled(&db, id, changes).await?;
    let row = db.get_document("deployments", id, Vec::new(), false).await?;
    if queued == 0 {
        return Ok(row);
    }
    if row.boolean("activate") == Some(true) {
        let others = db
            .find(
                "deployments",
                vec![
                    Query::equal("activate", [true]),
                    Query::equal("resourceId", [resource.id()]),
                    Query::equal("resourceType", [resource.collection()]),
                    Query::not_equal("$id", id),
                ],
                PermissionType::Read,
            )
            .await?;
        for other in &others {
            db.update_document("deployments", other.id(), Document::from_pairs([("activate", false.into())])?).await?;
        }
        if !others.is_empty() {
            let current = db.get_document("deployments", id, Vec::new(), false).await?;
            if current.string_or_empty("status") == "canceled" {
                for other in others {
                    db.update_document("deployments", other.id(), Document::from_pairs([("activate", true.into())])?)
                        .await?;
                }
                return Ok(current);
            }
        }
    }
    if let Err(error) = job::create(context, resource, &row, timeout, source).await {
        fail(&db, id, &error, false).await?;
        return Err(error);
    }
    Ok(row)
}
