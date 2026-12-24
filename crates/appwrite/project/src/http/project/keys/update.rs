use super::store;
use crate::http::project::inputs::{Expiry, KeyName, Scopes, UpdatedText};
use crate::http::project::*;
use crate::model::Key;
use appwrite_core::Result;
use appwrite_core::database::documents;
use appwrite_core::platform::params::PlatformUid;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use utopia_database::{Document, Value};

params! { Params {
    key_id: param!("keyId", PlatformUid, "Key ID."),
    name: param!("name", KeyName, "Key name. Max length: 128 chars."),
    scopes: param!("scopes", Scopes, "Key scopes list. Maximum of 200 scopes are allowed."),
    expire: param!("expire", Expiry, "Expiration time in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. Use null for unlimited expiration."),
    description: param!("description", UpdatedText(1024, 0), "Optional description for the key."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/keys/:keyId",
    namespace: "project", aliases: &["/v1/projects/:projectId/keys/:keyId"],
    name: "updateProjectKey", sdk: "updateKey",
    scopes: &["keys.write"],
    event: Some("keys.[keyId].update"),
    audit: Some(Audit { event: "project.key.update", resource: "project.key/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project key",
    description: "Update a key by its unique ID. Use this endpoint to update the name, scopes, or expiration time of an API key.",
    group: "keys", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("key")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { key_id, name, scopes, expire, description } = params;
    store::check_grant(ctx, &scopes, expire)?;

    let db = ctx.platform_db()?;
    let key = store::find(ctx, &db, &key_id).await?;

    let mut updates = Document::from_pairs([
        ("name", name.as_str().into()),
        ("scopes", documents::strings(&scopes)),
        ("expire", expire.map_or(Value::Null, Value::from)),
    ])?;
    if let Some(description) = description {
        updates.put("description", description.as_str().into());
    }

    ctx.commit();
    let updated = db.authorization().skip(db.update_document(store::COLLECTION, key.0.id(), updates)).await?;
    ctx.forget_project(&db).await?;
    ctx.event_param("keyId", updated.id());

    Ok(ctx.ok(&Key::new(&updated)))
}
