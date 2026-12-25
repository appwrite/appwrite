//! Environment variables shared by Functions and Sites.
use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::documents::{self, Attributes, is_text, resource_internal_id, sequence_text};
use appwrite_core::database::{LIMIT_COUNT, unique_id};
use appwrite_core::platform::params::{Input, Parameter, Queries};
use appwrite_core::platform::{ActionContext, Context, Reply};
use appwrite_core::{Error, ErrorType, Result};
use php_std::value::truthy;
use serde_json::{Value, json};
use utopia_database::{Database, Document, Kind, PermissionType, Query};
use utopia_http::{Response, StatusCode};
use utopia_validators::object::{Boolean, Nullable, Text, Validator};

use crate::model::{self, VARIABLE};

/// The declarations of the Sites routes PHP still answers.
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

/// A name a shell accepts for an environment variable.
struct Name;

impl Validator for Name {
    fn description(&self) -> String {
        "Value must contain only letters, digits and underscores and must not start with a digit, and be at most 255 chars."
            .to_owned()
    }

    fn is_valid(&self, value: &Value) -> bool {
        let Some(name) = value.as_str() else { return false };
        (1..=255).contains(&name.len())
            && !name.starts_with(|first: char| first.is_ascii_digit())
            && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    }
}

pub struct Key;

impl Parameter for Key {
    fn metadata(&self) -> Value {
        json!({"validator":"VariableKey","default":null,"max":255})
    }
}

impl Input for Key {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &Name)
    }
}

pub struct Content;

impl Parameter for Content {
    fn metadata(&self) -> Value {
        json!({"validator":"Text","default":null,"max":8192,"min":0})
    }
}

impl Input for Content {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &Text::with_min(8192, 0))
    }
}

pub struct Secret;

impl Parameter for Secret {
    fn metadata(&self) -> Value {
        json!({"validator":"Boolean","default":true,"optional":true,"loose":false})
    }
}

impl Input for Secret {
    type Output = bool;

    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        Ok(truthy(&context.optional(name, Value::Bool(true), &Boolean::default())?))
    }
}

pub struct Description;

impl Parameter for Description {
    fn metadata(&self) -> Value {
        json!({"validator":"Text","default":"","optional":true,"max":1024,"min":0})
    }
}

impl Input for Description {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &Text::with_min(1024, 0))?.unwrap_or_default())
    }
}

/// Null keeps the stored key.
pub struct UpdatedKey;

impl Parameter for UpdatedKey {
    fn metadata(&self) -> Value {
        json!({"validator":"VariableKey","default":null,"optional":true,"nullable":true,"max":255})
    }
}

impl Input for UpdatedKey {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Value::Null, &Nullable(Name))?;
        Ok(value.as_str().map(str::to_owned))
    }
}

/// A text of at most this length. Null keeps the stored one.
pub struct UpdatedText(pub usize);

impl Parameter for UpdatedText {
    fn metadata(&self) -> Value {
        json!({"validator":"Text","default":null,"optional":true,"nullable":true,"max":self.0,"min":0})
    }
}

impl Input for UpdatedText {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Value::Null, &Nullable(Text::with_min(self.0, 0)))?;
        Ok(value.as_str().map(str::to_owned))
    }
}

/// Null keeps the stored value.
pub struct UpdatedSecret;

impl Parameter for UpdatedSecret {
    fn metadata(&self) -> Value {
        json!({"validator":"Boolean","default":null,"optional":true,"nullable":true,"loose":false})
    }
}

impl Input for UpdatedSecret {
    type Output = Option<bool>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Value::Null, &Nullable(Boolean::default()))?;
        Ok((!value.is_null()).then(|| truthy(&value)))
    }
}

pub struct NewVariable {
    pub id: String,
    pub key: String,
    pub value: String,
    pub secret: bool,
    pub description: String,
}

/// What a request changes. `None` keeps what is stored.
pub struct Changes {
    pub key: Option<String>,
    pub value: Option<String>,
    pub secret: Option<bool>,
    pub description: Option<String>,
}

/// The function or the site a variable belongs to.
pub struct Owner<'a> {
    /// `functions` or `sites`.
    pub collection: &'static str,
    /// `function` or `site`.
    pub kind: &'static str,
    pub resource: &'a Document,
}

impl Owner<'_> {
    pub async fn create(&self, context: &mut ActionContext<'_>, variable: NewVariable) -> Result<Response> {
        let NewVariable { id, key, value, secret, description } = variable;
        let id = if id == "unique()" { unique_id() } else { id };
        let permissions = context.compute_permissions();
        let variable = Document::from_pairs([
            ("$id", id.as_str().into()),
            ("$permissions", documents::strings(&permissions)),
            ("resourceInternalId", self.resource.sequence_text().as_str().into()),
            ("resourceId", self.resource.id().into()),
            ("resourceType", self.kind.into()),
            ("key", key.as_str().into()),
            ("value", value.as_str().into()),
            ("secret", secret.into()),
            ("description", description.as_str().into()),
            ("search", self.search_text(&id, &key).as_str().into()),
        ])?;

        let db = context.db()?;
        context.commit();
        let variable = db.create_document("variables", variable).await.map_err(refusal)?;
        self.mark_outdated(&db).await?;

        let mut response = answer(context, &variable)?;
        response.set_status(StatusCode::CREATED);
        Ok(response)
    }

    pub async fn update(&self, context: &mut ActionContext<'_>, id: &str, changes: Changes) -> Result<Response> {
        let db = context.db()?;
        let Changes { key, value, secret, description } = changes;
        let changes_deployment = key.is_some() || value.is_some() || secret.is_some();
        let unchanged = !changes_deployment && description.is_none();

        let mut fields = Document::empty();
        if let Some(key) = key {
            fields.put("search", self.search_text(id, &key).as_str().into());
            fields.put("key", key.as_str().into());
        }
        if let Some(value) = value {
            fields.put("value", value.as_str().into());
        }
        if let Some(secret) = secret {
            fields.put("secret", secret.into());
        }
        if let Some(description) = description {
            fields.put("description", description.as_str().into());
        }

        context.commit();
        let locked = Box::pin(db.with_transaction(|| {
            let db = db.clone();
            let fields = fields.clone();
            async move {
                let variable = db.get_document("variables", id, Vec::new(), true).await?;
                if !belongs(&variable, self.resource, self.kind) {
                    return Ok(Err(ErrorType::VariableNotFound));
                }
                if secret == Some(false) && variable.boolean("secret") == Some(true) {
                    return Ok(Err(ErrorType::VariableCannotUnsetSecret));
                }
                if unchanged {
                    return Ok(Err(ErrorType::GeneralArgumentInvalid));
                }
                db.update_document("variables", variable.id(), fields).await.map(Ok)
            }
        }))
        .await
        .map_err(refusal)?;
        let variable = locked.map_err(Error::new)?;
        if changes_deployment {
            self.mark_outdated(&db).await?;
        }

        answer(context, &variable)
    }

    pub async fn delete(&self, context: &mut ActionContext<'_>, id: &str) -> Result<Reply> {
        let db = context.db()?;
        let variable = get(&db, self.resource, self.kind, id).await?;

        context.commit();
        db.delete_document("variables", variable.id()).await?;
        self.mark_outdated(&db).await?;
        context.event_param("variableId", variable.id());

        Ok(context.no_content())
    }

    /// The active deployment has the variables of its build, so a new one is needed.
    async fn mark_outdated(&self, db: &Database) -> Result<()> {
        let fields = Document::from_pairs([("live", false.into())])?;
        db.update_document(self.collection, self.resource.id(), fields).await?;
        Ok(())
    }

    fn search_text(&self, id: &str, key: &str) -> String {
        format!("{id} {} {key} {}", self.resource.id(), self.kind)
    }
}

/// A secret variable's value is in neither the answer nor the event, whose payload is the answer.
fn answer(context: &mut ActionContext<'_>, variable: &Document) -> Result<Response> {
    context.event_param("variableId", variable.id());
    model::render_one(context.render(), &VARIABLE, variable, &[])
}

fn refusal(error: utopia_database::Error) -> Error {
    if error.is_a(Kind::Duplicate) {
        return Error::new(ErrorType::VariableAlreadyExists);
    }
    error.into()
}

/// Match the parent's internal sequence and type before rendering the variable.
pub async fn get(db: &Database, owner: &Document, resource_type: &str, id: &str) -> Result<Document> {
    let variable = db.get_document("variables", id, Vec::new(), false).await?;
    if !belongs(&variable, owner, resource_type) {
        return Err(Error::new(ErrorType::VariableNotFound));
    }
    Ok(variable)
}

fn belongs(variable: &Document, owner: &Document, resource_type: &str) -> bool {
    !variable.is_empty()
        && is_text(variable, "resourceInternalId", &sequence_text(owner))
        && is_text(variable, "resourceType", resource_type)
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
