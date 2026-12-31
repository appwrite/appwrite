use super::store::{COLLECTION, check_grant};
use crate::http::project::inputs::{Description, Expiry, KeyName, Scopes};
use crate::http::project::*;
use crate::model::Key;
use appwrite_core::auth::{KeyType, new_project_key_secret};
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::{documents, unique_id};
use appwrite_core::platform::params::PlatformCustomId;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::{Document, Kind, Query, Value};

params! { Params {
    key_id: param!("keyId", PlatformCustomId, "Key ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", KeyName, "Key name. Max length: 128 chars."),
    scopes: param!("scopes", Scopes, "Key scopes list. Maximum of 200 scopes are allowed."),
    expire: param!("expire", Expiry, "Expiration time in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. Use null for unlimited expiration."),
    description: param!("description", Description, "Optional description for the key."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/keys",
    namespace: "project", aliases: &["/v1/projects/:projectId/keys"],
    name: "createProjectKey", sdk: "createKey",
    scopes: &["keys.write"],
    event: Some("keys.[keyId].create"),
    audit: Some(Audit { event: "project.key.create", resource: "project.key/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Create project key",
    description: "Create a new API key. It's recommended to have multiple API keys with strict scopes for separate functions within your project.\n\nYou can also create an ephemeral API key if you need a short-lived key instead.",
    group: "keys", auth: &["Admin"],
    params: Params, responses: &[(201, "key")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { key_id, name, scopes, expire, description } = params;
    if ctx.api_key().is_some_and(|key| matches!(key.kind, KeyType::Standard | KeyType::Ephemeral | KeyType::Dynamic)) {
        return Err(Error::new(ErrorType::KeyCreationDenied));
    }
    check_grant(ctx, &scopes, expire)?;

    let id = if key_id == "unique()" { unique_id() } else { key_id };
    let project = ctx.project();
    let project_id = project.id.clone();
    let team = project.team_internal_id.clone();
    let key = Document::from_pairs([
        ("$id", id.as_str().into()),
        ("$permissions", documents::strings(&[])),
        ("resourceInternalId", project.sequence.as_str().into()),
        ("resourceId", project_id.as_str().into()),
        ("resourceType", "projects".into()),
        ("name", name.as_str().into()),
        ("description", description.as_str().into()),
        ("scopes", documents::strings(&scopes)),
        ("expire", expire.map_or(Value::Null, Value::from)),
        ("sdks", documents::strings(&[])),
        ("accessedAt", Value::Null),
        ("secret", new_project_key_secret().as_str().into()),
    ])?;

    let db = ctx.platform_db()?;
    ctx.commit();
    // A transfer claim deletes the project's keys as it moves the project. Without the lock a key created
    // meanwhile would survive it with the previous owner.
    let transaction = db.with_transaction(|| async {
        let owner = vec![Query::select(["teamInternalId"])];
        let locked = db.get_document("projects", &project_id, owner, true).await?;
        if locked.is_empty() || locked.string_or_empty("teamInternalId") != team {
            return Ok(None);
        }
        db.create_document(COLLECTION, key.clone()).await.map(Some)
    });
    let created = db.authorization().skip(transaction).await.map_err(|error| {
        if error.is_a(Kind::Duplicate) { Error::new(ErrorType::KeyAlreadyExists) } else { error.into() }
    })?;
    let Some(created) = created else {
        return Err(Error::new(ErrorType::ProjectNotFound));
    };
    ctx.forget_project(&db).await?;
    ctx.event_param("keyId", created.id());

    Ok(ctx.created(&Key::new(&created, ctx.key_attributes())))
}
