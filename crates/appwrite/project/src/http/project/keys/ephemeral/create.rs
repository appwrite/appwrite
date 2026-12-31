use crate::http::project::inputs::{KeyDuration, Scopes};
use crate::http::project::keys::store::check_grant;
use crate::http::project::*;
use crate::model::EphemeralKey;
use appwrite_core::Result;
use appwrite_core::database::unique_id;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use utopia_database::datetime::Timestamp;

params! { Params {
    scopes: param!("scopes", Scopes, "Key scopes list. Maximum of 200 scopes are allowed."),
    duration: param!("duration", KeyDuration, "Time in seconds before ephemeral key expires. Maximum duration is 3600 seconds."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/keys/ephemeral",
    namespace: "project", aliases: &["/v1/projects/:projectId/jwts"],
    name: "createEphemeralProjectKey", sdk: "createEphemeralKey",
    scopes: &["keys.write"],
    event: Some("keys.[keyId].create"),
    audit: Some(Audit { event: "project.key.create", resource: "project.key/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Create ephemeral project key",
    description: "Create a new ephemeral API key. It's recommended to have multiple API keys with strict scopes for separate functions within your project.\n\nYou can also create a standard API key if you need a longer-lived key instead.",
    group: "keys", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "ephemeralKey")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { scopes, duration } = params;
    let expire = Timestamp::now().add_seconds(duration);
    check_grant(ctx, &scopes, Some(expire))?;

    let id = unique_id();
    ctx.event_param("keyId", id.as_str());
    ctx.events().audit_resource = Some(format!("project.key/{id}"));
    let secret = ctx.ephemeral_project_key(&scopes, duration);
    let key = EphemeralKey::new(id, &ctx.project().id, scopes, expire, secret, ctx.render(), ctx.key_attributes());

    Ok(ctx.created(&key))
}
