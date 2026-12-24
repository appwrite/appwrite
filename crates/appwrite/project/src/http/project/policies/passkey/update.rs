use crate::http::project::inputs::RelyingParty;
use crate::http::project::stored;
use crate::http::project::*;
use crate::model::Project;
use crate::passkeys;
use crate::unported::project_format;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use appwrite_core::{Error, ErrorType, Result};
use serde_json::Value;
use utopia_database::Query;
use utopia_database::datetime::Timestamp;
use utopia_domains::validator::registrable_domain;

const INVALID: &str = "Invalid `rpId` param: Value must be a lowercase domain name such as \"example.com\". IP addresses and public suffixes are not allowed. Use \"localhost\" for local development.";
const IN_USE: &str = "The relying party ID cannot change while users have passkeys registered or being registered.";

params! { Params {
    rp_id: param!("rpId", RelyingParty, "Relying party ID: the domain of your application, such as `example.com`. Use `localhost` for local development, or an empty string to unset it."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/passkey",
    namespace: "project",
    name: "updateProjectPasskeyPolicy", sdk: "updatePasskeyPolicy",
    scopes: &["policies.write","project.policies.write"],
    event: Some("projects.[projectId].policies.[policy].update"),
    audit: Some(Audit { event: "projects.[projectId].policies.[policy].update", resource: "project/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update passkey policy",
    description: "Set the relying party ID passkeys are bound to: the domain of your application. Passkeys work on the project's web platforms on that domain or its subdomains, and on the domain itself for Apple apps. A localhost web platform enables passkeys for local development without a relying party ID. The relying party ID cannot change while users have passkeys, and any change invalidates ceremonies in progress.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let rp_id = params.rp_id;

    // WebAuthn also allows `localhost` as the relying party for local development.
    if !rp_id.is_empty() && rp_id != passkeys::LOCALHOST && !registrable_domain(&rp_id) {
        return Err(Error::with_message(ErrorType::GeneralArgumentInvalid, INVALID));
    }
    let current = ctx.project().auth("passkeyRpId").and_then(Value::as_str).unwrap_or_default();
    if !current.is_empty() && rp_id != current && has_passkeys(ctx).await? {
        return Err(Error::with_message(ErrorType::GeneralArgumentInvalid, IN_USE));
    }

    let project = stored::change_policy(ctx, "passkey", |auths| {
        auths.set("passkeyRpId".into(), rp_id.as_str().into());
    })
    .await?;

    Ok(ctx.ok(&Project::new(&project, ctx.switches(), ctx.render())))
}

/// Passkeys are bound to the ID they were created for. One still being registered counts too, as it could
/// complete right after this check.
async fn has_passkeys(ctx: &mut ActionContext<'_>) -> Result<bool> {
    let db = ctx.db()?;
    let started = Timestamp::now().add_seconds(-passkeys::TIMEOUT);

    for filter in [Query::equal("verified", [true]), Query::greater_than("$createdAt", started.format())] {
        let queries = vec![Query::equal("type", ["passkey"]), filter];
        if !db.authorization().skip(db.find_one("authenticators", queries)).await?.is_empty() {
            return Ok(true);
        }
    }

    Ok(false)
}
