//! `DELETE /v1/account/identities/:identityId`: `Modules/Account/Http/Account/Identities/Delete.php`.

use utopia_http::Response;

use appwrite_core::database::documents::{self, Identity};
use appwrite_core::params;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, AuditData, Route};
use appwrite_core::response::{IdentityModel, dt};
use appwrite_core::{Error, ErrorType, Result};

use crate::{ACCOUNT, audit};

params! { Params {
    identity_id: param!("identityId", Uid, "Identity ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/account/identities/:identityId",
    name: "deleteIdentity",
    sdk: "deleteIdentity",
    scopes: ACCOUNT,
    event: "users.[userId].identities.[identityId].delete",
    audit: audit("identity.delete", "identity/{request.identityId}"),
    dry_run: true,
    summary: "Delete identity",
    description: "/docs/references/account/delete-identity.md",
    group: "identities",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(204, "none")],
    serve: Rust(action)
);

/// `DELETE /v1/account/identities/:identityId`: an identity the caller may
/// read (its own).
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let identity_id = params.identity_id;
    let db = context.db()?;
    let Some(identity) = documents::get::<Identity>(&db, "identities", &identity_id).await? else {
        return Err(Error::new(ErrorType::UserIdentityNotFound));
    };
    context.commit();
    db.delete_document("identities", &identity_id).await?;
    // The identity is gone: which provider it was is kept, never its tokens.
    context.events().audit_data = AuditData {
        provider: identity.provider.clone().unwrap_or_default(),
        provider_email: identity.provider_email.clone().unwrap_or_default(),
        linked_at: dt(&identity.created_at),
        ..AuditData::default()
    };
    context.event_param("userId", identity.user_id.clone().unwrap_or_default());
    context.event_param("identityId", identity.id.clone());
    context.event_payload(&IdentityModel { identity: &identity, render: context.render() });
    Ok(context.no_content())
}
