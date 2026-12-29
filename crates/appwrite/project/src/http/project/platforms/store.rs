//! What the platform routes share. A platform ID is unique across projects.
use appwrite_core::database::{documents, unique_id};
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};
use serde_json::{Value as Json, json};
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
    pub integrity: Option<Json>,
}

/// The Play Integrity settings a request sends. What it leaves out keeps its stored value.
#[derive(Default)]
pub(super) struct PlayIntegrity {
    pub service_account: Option<String>,
    pub google_project_number: Option<String>,
    pub device_integrity: Option<String>,
    pub allow_unrecognized_version: Option<bool>,
}

impl PlayIntegrity {
    /// The settings to store over `stored`, `None` when the request sends none. An empty service
    /// account turns Play Integrity off.
    pub fn settings(self, stored: &Json) -> Result<Option<Json>> {
        if self.service_account.as_deref() == Some("") {
            return Ok(Some(json!([])));
        }
        if self.service_account.is_none()
            && self.google_project_number.is_none()
            && self.device_integrity.is_none()
            && self.allow_unrecognized_version.is_none()
        {
            return Ok(None);
        }

        let text = |key: &str| stored.get(key).and_then(Json::as_str).map(str::to_owned);
        let secret = match self.service_account {
            Some(account) => {
                refuse_service_account(&account)?;
                account
            }
            None => text("secret").ok_or_else(|| {
                invalid("Param \"serviceAccountJSON\" is required to set up Play Integrity.".to_owned())
            })?,
        };

        let number = self.google_project_number.or_else(|| text("googleProjectNumber")).unwrap_or_default();
        if number.is_empty() || !number.bytes().all(|digit| digit.is_ascii_digit()) {
            let message = "Param \"googleProjectNumber\" must be the Google Cloud project number, digits only.";
            return Err(invalid(message.to_owned()));
        }

        let stored_version = || stored.get("allowUnrecognizedVersion").and_then(Json::as_bool);
        Ok(Some(json!({
            "provider": "play-integrity",
            "secret": secret,
            "googleProjectNumber": number,
            "deviceIntegrity": self.device_integrity.or_else(|| text("deviceIntegrity")).unwrap_or_else(|| "none".to_owned()),
            "allowUnrecognizedVersion": self.allow_unrecognized_version.or_else(stored_version).unwrap_or(false),
        })))
    }
}

/// `new PlayIntegrity($credentials)`, which decodes the app's tokens in PHP.
fn refuse_service_account(credentials: &str) -> Result<()> {
    let account: Json = serde_json::from_str(credentials).unwrap_or_default();
    let field = |key: &str| account.get(key).and_then(Json::as_str);
    let (Some(_), Some(key)) = (field("client_email"), field("private_key")) else {
        return Err(invalid("Param \"serviceAccountJSON\" is invalid: Credentials must be a service account key with \"client_email\" and \"private_key\"".to_owned()));
    };
    // A `file://` key names a file of the server's.
    if key.starts_with("file://") || utopia_auth::jwt::rs256(key.as_bytes(), b"").is_err() {
        let message = "Param \"serviceAccountJSON\" is invalid: Credentials \"private_key\" is not a valid private key";
        return Err(invalid(message.to_owned()));
    }

    Ok(())
}

fn invalid(message: String) -> Error {
    Error::with_message(ErrorType::GeneralArgumentInvalid, message)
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
    if let Some(integrity) = platform.integrity {
        row.put("integrity", Value::from_json(&integrity));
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
    play_integrity: PlayIntegrity,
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
    if let Some(integrity) = play_integrity.settings(&platform.json("integrity").unwrap_or_default())? {
        updates.put("integrity", Value::from_json(&integrity));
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
