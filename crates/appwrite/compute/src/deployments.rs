//! Deployments shared by Functions and Sites.
use appwrite_core::Result;
use appwrite_core::database::LIMIT_COUNT;
use appwrite_core::database::cursor::resolve_cursor;
use appwrite_core::database::documents::{query_text, resource_internal_id};
use appwrite_core::platform::params::{Parameter, Queries};
use serde_json::{Value, json};
use utopia_database::{Database, Document, PermissionType, Query};

pub enum Field {
    TemplateText,
    RootDirectory,
    ReferenceType(&'static str, &'static [&'static str]),
    VcsReference,
    Activate,
    DownloadType,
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
            Self::DownloadType => json!({
                "validator":"WhiteList", "default":"source", "optional":true, "strict":false,
                "values":["source", "output"], "enum":{"name":"DeploymentDownloadType"}
            }),
            Self::Activate => json!({"validator":"Boolean","default":false,"optional":true,"loose":false}),
        }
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
