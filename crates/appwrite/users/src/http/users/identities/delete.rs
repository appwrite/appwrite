//! `DELETE /v1/users/identities/:identityId`: `Modules/Users/Http/Users/Identities/Delete.php`.

use utopia_http::Response;

use appwrite_core::database::documents::{self, Identity};
use appwrite_core::params;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::IdentityModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::{WRITE, audit};

params! { Params {
    identity_id: param!("identityId", Uid, "Identity ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/users/identities/:identityId",
    name: "deleteIdentity",
    sdk: "deleteIdentity",
    scopes: WRITE,
    summary: "Delete identity",
    description: "/docs/references/users/delete-identity.md",
    group: "identities",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    event: "users.[userId].identities.[identityId].delete",
    audit: audit("identity.delete", "identity/{request.$identityId}"),
    dry_run: true,
    serve: Rust(action)
);

/// `DELETE /v1/users/identities/:identityId`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let Some(identity) = documents::get::<Identity>(&db, "identities", &params.identity_id).await? else {
        return Err(Error::new(ErrorType::UserIdentityNotFound));
    };
    context.commit();
    db.delete_document("identities", &params.identity_id).await?;
    context.event_param("userId", identity.user_id.clone().unwrap_or_default());
    context.event_param("identityId", identity.id.clone());
    context.event_payload(&IdentityModel { identity: &identity, render: context.render() });
    Ok(context.no_content())
}
