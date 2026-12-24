//! Environment variables shared by Functions and Sites.
use appwrite_core::database::LIMIT_COUNT;
use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::documents::{is_text, resource_internal_id, sequence_text, strings};
use appwrite_core::platform::params::{Parameter, Queries};
use appwrite_core::{Error, ErrorType, Result};
use serde_json::{Value, json};
use utopia_database::{Database, Document, Kind, PermissionType, Query};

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

/// A variable's values: `None` where an update leaves one as it is.
pub struct Values {
    pub key: Option<String>,
    pub value: Option<String>,
    pub secret: Option<bool>,
    pub description: Option<String>,
}

impl Values {
    /// Whether `owner` must be deployed again to see the change.
    pub fn needs_deployment(&self) -> bool {
        self.key.is_some() || self.value.is_some() || self.secret.is_some()
    }

    /// The attributes to store on the variable `id` of `owner`.
    fn document(self, id: &str, owner: &Document, resource_type: &str) -> Document {
        let mut document = Document::default();
        if let Some(key) = self.key {
            document.put("search", format!("{id} {} {key} {resource_type}", owner.id()).as_str().into());
            document.put("key", key.as_str().into());
        }
        if let Some(value) = self.value {
            document.put("value", value.as_str().into());
        }
        if let Some(secret) = self.secret {
            document.put("secret", secret.into());
        }
        if let Some(description) = self.description {
            document.put("description", description.as_str().into());
        }
        document
    }
}

fn duplicate(error: utopia_database::Error) -> Error {
    if error.is_a(Kind::Duplicate) { Error::new(ErrorType::VariableAlreadyExists) } else { error.into() }
}

/// Stores the variable `id` of `owner`.
pub async fn create(
    db: &Database,
    owner: &Document,
    resource_type: &str,
    id: &str,
    permissions: &[String],
    values: Values,
) -> Result<Document> {
    let mut variable = values.document(id, owner, resource_type);
    variable.put("$id", id.into());
    variable.put("$permissions", strings(permissions));
    variable.put("resourceInternalId", sequence_text(owner).as_str().into());
    variable.put("resourceId", owner.id().into());
    variable.put("resourceType", resource_type.into());
    db.create_document("variables", variable).await.map_err(duplicate)
}

/// Refuses an update of `variable` that changes nothing, or that would show a secret.
pub fn check_update(variable: &Document, values: &Values) -> Result<()> {
    if values.secret == Some(false) && matches!(variable.get("secret"), Some(utopia_database::Value::Bool(true))) {
        return Err(Error::new(ErrorType::VariableCannotUnsetSecret));
    }
    if !values.needs_deployment() && values.description.is_none() {
        return Err(Error::new(ErrorType::GeneralArgumentInvalid));
    }
    Ok(())
}

/// Changes a variable that [`get`] found and [`check_update`] passed.
pub async fn update(
    db: &Database,
    owner: &Document,
    resource_type: &str,
    id: &str,
    values: Values,
) -> Result<Document> {
    db.update_document("variables", id, values.document(id, owner, resource_type)).await.map_err(duplicate)
}
