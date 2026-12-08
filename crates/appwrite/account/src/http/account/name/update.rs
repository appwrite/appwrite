//! `PATCH /v1/account/name`: `Modules/Account/Http/Account/Name/Update.php`.

use utopia_database::{Document, Value};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};

use crate::http::account::{update, updated};
use crate::{ACCOUNT, audit};

pub const ROUTE: Route = route!(
    PATCH "/v1/account/name",
    name: "updateName",
    sdk: "updateName",
    scopes: ACCOUNT,
    event: "users.[userId].update.name",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    action: action
);

/// `PATCH /v1/account/name`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let name = context.required_str("name", &Text::new(128))?;
    let mut updates = Document::default();
    updates.put("name", Value::from(name.as_str()));
    let user = update(context, updates).await?;
    // PHP renames its `$user`: the event and the audit name the actor anew.
    if let Some(actor) = context.user.as_mut() {
        actor.name = user.name.clone();
    }
    updated(context, &user).await
}
