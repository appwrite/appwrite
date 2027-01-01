//! Deployments shared by Functions and Sites.
use appwrite_core::Result;
use appwrite_core::database::LIMIT_COUNT;
use appwrite_core::database::cursor::resolve_cursor;
use appwrite_core::database::documents::{query_text, resource_internal_id};
use appwrite_core::device::{self, Code};
use appwrite_core::platform::params::{Input, Parameter, Queries};
use appwrite_core::platform::{ActionContext, Context};
use appwrite_core::unported::Reason;
use appwrite_executor::jobs::{self, Jobs};
use serde_json::{Value, json};
use utopia_database::{Database, Document, PermissionType, Query};
use utopia_storage::DeviceType;
use utopia_validators::object::WhiteList;

mod build;
mod job;
mod upload;

pub use build::{assert_buildable, preview, submit, upload};
pub use upload::{Archive, Budget, CodePart, FunctionId, Setting, budget, upload_code};

/// Decline before the first side effect if the deployment cannot run here.
pub fn check_build_access(context: &mut ActionContext<'_>, reason: impl Reason) -> Result<()> {
    let config = context.config();
    if config.jobs_host.is_empty()
        || config.jobs_secret.expose().is_empty()
        || !device::code_configured()
        || context.is_shadow()
        || appwrite_core::shadow::dry_run().is_some()
    {
        return Err(context.refuse(reason));
    }
    Ok(())
}

pub enum Field {
    TemplateText,
    RootDirectory,
    ReferenceType(&'static str, &'static [&'static str]),
    VcsReference,
    Activate,
    UploadFunctionId,
    Entrypoint,
    BuildSetting,
    Code,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::UploadFunctionId => {
                json!({"validator":"UID","default":"","nullable":true,"injections":["dbForProject"]})
            }
            Self::Entrypoint => json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":1028}),
            Self::BuildSetting => {
                json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":8192,"min":0})
            }
            Self::Code => json!({"validator":"File","default":[],"skipValidation":true}),
            Self::TemplateText => json!({"validator":"Text","default":"","min":0,"max":128}),
            Self::RootDirectory => json!({"validator":"Directory","default":"","max":128}),
            Self::ReferenceType(name, values) => json!({
                "validator":"WhiteList", "default":"", "values":values, "strict":false, "enum":{"name":name}
            }),
            Self::VcsReference => json!({"validator":"Text","default":"","max":255}),
            Self::Activate => json!({"validator":"Boolean","default":false,"optional":true,"loose":false}),
        }
    }
}

/// Which file of a deployment a download is of: `source`, or its build's `output`.
pub struct DownloadType;

const DOWNLOAD_TYPES: [&str; 2] = ["source", "output"];

impl Parameter for DownloadType {
    fn metadata(&self) -> Value {
        json!({
            "validator":"WhiteList", "default":"source", "optional":true, "strict":false,
            "values":DOWNLOAD_TYPES, "enum":{"name":"DeploymentDownloadType"}
        })
    }
}

impl Input for DownloadType {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "source", &WhiteList::new(&DOWNLOAD_TYPES))?.unwrap_or_default())
    }
}

/// `$deployments->cancel($deploymentId)`: stops the build of a deployment, and removes the source a
/// local build had staged, which no worker will move now. Best effort: the deployment is already
/// marked canceled, or gone.
pub async fn cancel(context: &ActionContext<'_>, deployment_id: &str) {
    let (config, project) = (context.config(), &context.project().id);
    let jobs = Jobs::new(config.jobs_host.clone(), config.jobs_secret.expose().clone());
    if let Err(error) = jobs.delete(&jobs::build_id(project, deployment_id)).await {
        tracing::warn!(deployment = deployment_id, error, "the build of a canceled deployment was not stopped");
        return;
    }
    let Ok(device) = device::code(Code::Builds, project) else { return };
    let staged = device.path(&format!("{deployment_id}/source.tar.gz"));
    // Deleting follows a parent directory the build made a link, so only one inside the builds.
    let directory = php_std::path::dirname(&staged);
    let real = utopia_async::fs::canonicalize(&directory).await;
    if device.kind() == DeviceType::Local
        && real.is_ok_and(|real| real.as_os_str() == directory.as_str())
        && let Err(error) = device.delete(&staged, false).await
    {
        tracing::warn!(deployment = deployment_id, %error, "the staged source of a canceled deployment stays");
    }
}

/// Preserve the selected attributes for the response model after pagination.
pub async fn list(
    db: &Database,
    owner: &Document,
    resource_type: &str,
    mut queries: Queries,
    total: bool,
) -> Result<(Vec<Document>, i64, Vec<String>)> {
    queries.push(resource_internal_id(owner));
    queries.push(Query::equal("resourceType", [resource_type]));
    let mut queries = queries.into_inner();
    resolve_cursor(db, "deployments", &mut queries, "Deployment").await?;

    let grouped = Query::group_by_type(&queries)?;
    let selected = grouped.selections.iter().flat_map(|query| query.values().values().map(query_text)).collect();
    let deployments = db.find("deployments", queries, PermissionType::Read).await?;
    let count = if total { db.count("deployments", grouped.filters, Some(LIMIT_COUNT)).await? } else { 0 };
    Ok((deployments, count, selected))
}
