//! `PATCH /v1/users/:userId/verification`: `Modules/Users/Http/Users/Verification/Update.php`.

use utopia_database::{Document, Value as DbValue};
use utopia_http::Response;
use utopia_validators::object::Boolean;

use appwrite_core::bus::events::EmailVerified;
use appwrite_core::platform::params::{RequiredBool, Uid};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::http::users::respond;
use crate::{WRITE, audit, base};

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    email_verification: param!("emailVerification", RequiredBool(Boolean::STRICT), "User email verification status."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/verification",
    name: "updateUserEmailVerification",
    sdk: "updateEmailVerification",
    scopes: WRITE,
    summary: "Update email verification",
    description: "Update the user email verification status by its unique ID.",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("user")],
    event: "users.[userId].update.verification",
    audit: audit("verification.update", "user/{request.userId}"),
    dry_run: true,
    serve: Rust(action)
);

/// `PATCH /v1/users/:userId/verification`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let user = base::load_for_change(&db, &params.user_id, &[]).await?;

    let mut updates = Document::default();
    updates.put("emailVerification", DbValue::Bool(params.email_verification));

    context.commit();
    let updated = base::store_user(&db, &user.id, updates, &[base::TARGETS]).await?;

    if params.email_verification && user.email_verification != Some(true) {
        context.dispatch(&EmailVerified { user: updated.clone() }).await;
    }

    respond(context, &updated)
}
