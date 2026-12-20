//! Environment variables shared by Functions and Sites.
use appwrite_core::database::LIMIT_COUNT;
use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::documents::{is_text, resource_internal_id, sequence_text};
use appwrite_core::platform::params::{Parameter, Queries};
use appwrite_core::{Error, ErrorType, Result};
use serde_json::{Value, json};
use utopia_database::{Database, Document, PermissionType, Query};

pub enum VariableField {
    Id,
    Key,
    Value,
    Secret,
    Description,
    UpdatedKey,
    UpdatedValue,
    UpdatedSecret,
    UpdatedDescription,
}

impl Parameter for VariableField {
    fn metadata(&self) -> Value {
        match self {
            Self::Id => json!({"validator":"CustomId","default":"","injections":["dbForProject"]}),
            Self::Key => json!({"validator":"VariableKey","default":null,"max":255}),
            Self::Value => json!({"validator":"Text","default":null,"max":8192,"min":0}),
            Self::Secret => json!({"validator":"Boolean","default":true,"optional":true,"loose":false}),
            Self::Description => json!({"validator":"Text","default":"","optional":true,"max":1024,"min":0}),
            Self::UpdatedKey => {
                json!({"validator":"VariableKey","default":null,"optional":true,"nullable":true,"max":255})
            }
            Self::UpdatedValue => {
                json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":8192,"min":0})
            }
            Self::UpdatedSecret => {
                json!({"validator":"Boolean","default":null,"optional":true,"nullable":true,"loose":false})
            }
            Self::UpdatedDescription => {
                json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":1024,"min":0})
            }
        }
    }
}

/// Match the parent's internal sequence and type before rendering the variable.
pub async fn get(db: &Database, owner: &Document, resource_type: &str, id: &str) -> Result<Document> {
    let variable = db.get_document("variables", id, Vec::new(), false).await?;
    if variable.is_empty()
        || !is_text(&variable, "resourceInternalId", &sequence_text(owner))
        || !is_text(&variable, "resourceType", resource_type)
    {
        return Err(Error::new(ErrorType::VariableNotFound));
    }
    Ok(variable)
}

/// A variable cursor must belong to this parent, just like the page itself.
pub async fn list(
    db: &Database,
    owner: &Document,
    resource_type: &str,
    queries: Queries,
    include_total: bool,
) -> Result<(Vec<Document>, i64)> {
    let mut queries = queries.into_inner();
    queries.push(Query::equal("resourceType", [resource_type]));
    queries.push(resource_internal_id(owner));
    queries.push(Query::order_asc("", None));
    if let Some(id) = cursor_id(&queries)? {
        let cursor = db
            .find_one(
                "variables",
                vec![
                    Query::equal("$id", [id.as_str()]),
                    Query::equal("resourceType", [resource_type]),
                    resource_internal_id(owner),
                ],
            )
            .await?;
        if cursor.is_empty() {
            return Err(Error::with_message(
                ErrorType::GeneralCursorNotFound,
                format!("Variable '{id}' for the 'cursor' value not found."),
            ));
        }
        set_cursor(&mut queries, cursor);
    }
    let filters = Query::group_by_type(&queries)?.filters;
    let variables = db.find("variables", queries, PermissionType::Read).await?;
    let total = if include_total { db.count("variables", filters, Some(LIMIT_COUNT)).await? } else { 0 };
    Ok((variables, total))
}
