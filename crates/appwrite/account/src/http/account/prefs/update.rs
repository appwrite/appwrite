//! `PATCH /v1/account/prefs`: `Modules/Account/Http/Account/Prefs/Update.php`.

use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::database::documents::User;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result, params};

use crate::http::account::{update, updated};
use crate::http::inputs::Preferences;
use crate::{ACCOUNT, audit, receipts};

params! { Params {
    prefs: param!("prefs", Preferences, "Prefs key-value JSON object."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/account/prefs",
    name: "updatePrefs",
    sdk: "updatePrefs",
    scopes: ACCOUNT,
    event: "users.[userId].update.prefs",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    summary: "Update preferences",
    description: "/docs/references/account/update-prefs.md",
    group: "account",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "user")],
    serve: Rust(action)
);

/// `PATCH /v1/account/prefs`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    context.request_timestamp()?;
    // The request model's value: the `json` filter encodes it as PHP does.
    let prefs = Value::from_json(&params.prefs);
    let user = match prefs {
        Value::Array(prefs) if context.project().is_console() => {
            let id = context.user().map(|user| user.id.clone()).ok_or_else(|| Error::new(ErrorType::UserNotFound))?;
            context.commit();
            let stored = receipts::replace_prefs(&context.db()?, &id, &prefs).await??;
            if stored.is_empty() {
                return Err(Error::new(ErrorType::UserNotFound));
            }
            User::from(&stored)
        }
        prefs => {
            let mut updates = Document::default();
            updates.put("prefs", prefs);
            update(context, updates).await?
        }
    };
    updated(context, &user).await
}
