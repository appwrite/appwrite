//! `PATCH /v1/account/name`: `Modules/Account/Http/Account/Name/Update.php`.

use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::params;
use appwrite_core::platform::params::RequiredText;
use appwrite_core::platform::{ActionContext, Route};

use crate::http::account::{update, updated};
use crate::{ACCOUNT, audit};

params! { Params {
    name: param!("name", RequiredText(128), "User name. Max length: 128 chars."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/account/name",
    name: "updateName",
    sdk: "updateName",
    scopes: ACCOUNT,
    event: "users.[userId].update.name",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    summary: "Update name",
    description: "/docs/references/account/update-name.md",
    group: "account",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "user")],
    serve: Rust(action)
);

/// `PATCH /v1/account/name`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let name = params.name;
    let mut updates = Document::default();
    updates.put("name", Value::from(name.as_str()));
    let user = update(context, updates).await?;
    // PHP renames its `$user`: the event and the audit name the actor anew.
    if let Some(actor) = context.user_mut() {
        actor.name = user.name.clone();
    }
    updated(context, &user).await
}
