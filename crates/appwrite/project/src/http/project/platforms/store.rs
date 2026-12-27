//! What the platform routes share. A platform ID is unique across projects.
use appwrite_core::database::{documents, unique_id};
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::{Database, Document, Kind, Value};
use utopia_validators::object::{Text, Validator};

use crate::model::PlatformRow;

const COLLECTION: &str = "platforms";

/// The fields of a new platform. `key` holds the identifier of an app.
pub(super) struct NewPlatform<'a> {
    pub id: String,
    pub r#type: &'a str,
    pub name: &'a str,
    pub key: &'a str,
    pub hostname: &'a str,
    pub fingerprints: Option<Vec<String>>,
}

pub(super) async fn create(ctx: &mut ActionContext<'_>, platform: NewPlatform<'_>) -> Result<Document> {
    let id = if platform.id == "unique()" { unique_id() } else { platform.id };
    let mut row = Document::default();
    row.put("$id", Value::from(id.as_str()));
    row.put("$permissions", documents::strings(&[]));
    row.put("projectInternalId", Value::from(ctx.project().sequence.as_str()));
    row.put("projectId", Value::from(ctx.project().id.as_str()));
    row.put("type", Value::from(platform.r#type));
    row.put("name", Value::from(platform.name));
    row.put("key", Value::from(platform.key));
    row.put("hostname", Value::from(platform.hostname));
    if let Some(fingerprints) = platform.fingerprints {
        row.put("fingerprints", documents::strings(&fingerprints));
    }

    let db = ctx.platform_db()?;
    ctx.commit();
    let created = db.authorization().skip(db.create_document(COLLECTION, row)).await.map_err(refusal)?;
    ctx.forget_project(&db).await?;
    ctx.event_param("platformId", created.id());

    Ok(created)
}

/// The platform, if it is one of the request's project.
pub(super) async fn find(ctx: &ActionContext<'_>, db: &Database, id: &str) -> Result<Document> {
    let platform = PlatformRow(db.authorization().skip(db.get_document(COLLECTION, id, Vec::new(), false)).await?);
    if !platform.belongs_to(&ctx.project().sequence) {
        return Err(Error::new(ErrorType::PlatformNotFound));
    }

    Ok(platform.0)
}

pub(super) async fn update(
    ctx: &mut ActionContext<'_>,
    db: &Database,
    platform: &Document,
    updates: Document,
) -> Result<Document> {
    ctx.commit();
    let write = db.update_document(COLLECTION, platform.id(), updates);
    let updated = db.authorization().skip(write).await.map_err(refusal)?;
    ctx.forget_project(db).await?;
    ctx.event_param("platformId", updated.id());

    Ok(updated)
}

/// Rename an app's platform and change its identifier. The route has to match the stored type.
pub(super) async fn update_app(
    ctx: &mut ActionContext<'_>,
    r#type: &str,
    id: &str,
    name: &str,
    key: &str,
    fingerprints: Option<Vec<String>>,
) -> Result<Document> {
    use appwrite_core::database::documents::Attributes;

    let db = ctx.platform_db()?;
    let platform = find(ctx, &db, id).await?;
    if platform.string("type").as_deref() != Some(r#type) {
        return Err(Error::new(ErrorType::PlatformMethodUnsupported));
    }

    let mut updates = Document::default();
    updates.put("name", Value::from(name));
    updates.put("key", Value::from(key));
    if let Some(fingerprints) = fingerprints {
        updates.put("fingerprints", documents::strings(&fingerprints));
    }

    update(ctx, &db, &platform, updates).await
}

pub(super) async fn delete(ctx: &mut ActionContext<'_>, id: &str) -> Result<()> {
    let db = ctx.platform_db()?;
    let platform = find(ctx, &db, id).await?;

    ctx.commit();
    if !db.authorization().skip(db.delete_document(COLLECTION, platform.id())).await? {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to remove document from DB"));
    }
    ctx.forget_project(&db).await?;
    ctx.event_param("platformId", platform.id());

    Ok(())
}

/// The validator of the parameter accepts a hostname of spaces only.
pub(super) fn refuse_blank_hostname(hostname: &str) -> Result<()> {
    let validator = Text::new(253).non_blank();
    if hostname.is_empty() || validator.is_valid(&hostname.into()) {
        return Ok(());
    }
    let message = format!("Param \"hostname\" is invalid: {}", validator.description());

    Err(Error::with_message(ErrorType::GeneralBadRequest, message))
}

fn refusal(error: utopia_database::Error) -> Error {
    if error.is_a(Kind::Duplicate) {
        return Error::new(ErrorType::PlatformAlreadyExists);
    }

    error.into()
}
