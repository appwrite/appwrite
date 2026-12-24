//! `PATCH /v1/users/:userId/email`: `Modules/Users/Http/Users/Email/Update.php`.

use utopia_database::{Document, Kind, Value as DbValue};
use utopia_http::Response;

use appwrite_core::database::documents::{self, User};
use appwrite_core::database::filters;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result};
use appwrite_core::{ok, params};

use crate::base;
use crate::http::users::respond;
use crate::{WRITE, audit};

use crate::http::users::inputs::{ContactKind, UpdatedContact};

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    email: param!("email", UpdatedContact(ContactKind::Email), "User email."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/email",
    name: "updateUserEmail",
    sdk: "updateEmail",
    scopes: WRITE,
    summary: "Update email",
    description: "Update the user email by its unique ID.",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("user")],
    event: "users.[userId].update.email",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    serve: Rust(action)
);

/// `PATCH /v1/users/:userId/email`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let email = params.email.to_lowercase();
    let user = base::load_for_change(&db, &params.user_id, &[]).await?;
    if !email.is_empty() {
        if base::identity_email_taken(&db, &email, Some(&user.sequence)).await? {
            return Err(Error::new(ErrorType::UserEmailAlreadyExists));
        }
        if base::target_by_identifier(&db, &email, Some(&user.sequence)).await?.is_some() {
            return Err(Error::new(ErrorType::UserTargetAlreadyExists));
        }
    }
    let meta = base::Metadata::of(Some(&email));
    context.check_email_policy(&email, &meta).await?;

    let mut updates = Document::default();
    updates.put("email", DbValue::from(email.as_str()));
    updates.put("emailVerification", DbValue::Bool(false));
    meta.apply(&mut updates);

    // Under the user's row lock: the address it had then moves (or loses)
    // its target, and a change of address voids the email-bound tokens
    // sent to the old one.
    context.commit();
    let locked = Box::pin(db.with_transaction(|| {
        let db = db.clone();
        let id = user.id.clone();
        let updates = updates.clone();
        let email = email.clone();
        Box::pin(async move {
            let current = db.get_document("users", &id, Vec::new(), true).await?;
            if current.is_empty() {
                return Ok(None);
            }
            let locked_email = documents::Attributes::string(&current, "email");
            let skipped = base::skipped(&[]);
            let mut updated =
                db.skip_filters(Some(skipped.as_slice()), db.update_document("users", &id, updates)).await?;
            let targets = filters::sub_query(&db, base::TARGETS, &updated).await?;
            updated.put("targets", targets);
            let mut user = User::from(&updated);
            let old = locked_email.as_deref().and_then(|l| user.targets.iter().position(|t| t.identifier == l));
            match old {
                Some(index) if !email.is_empty() => {
                    let mut moved = Document::default();
                    moved.put("identifier", DbValue::from(email.as_str()));
                    db.update_document("targets", &user.targets[index].id, moved).await?;
                    user.targets[index].identifier = email.clone();
                }
                // The deleted target stays in the response (PHP keeps it in memory).
                Some(index) => {
                    db.delete_document("targets", &user.targets[index].id).await?;
                }
                None if !email.is_empty() => {
                    let target = db.create_document("targets", base::new_target(&user, "email", &email)).await?;
                    user.targets.push((&target).into());
                }
                None => {}
            }
            if locked_email.as_deref() != Some(email.as_str()) {
                User::void_address_proofs(&db, &user.sequence, "email").await?;
            }
            Ok(Some(user))
        })
    }))
    .await;
    let updated = match locked {
        Ok(Some(updated)) => updated,
        Ok(None) => return Err(Error::new(ErrorType::UserNotFound)),
        Err(e) if e.is_a(Kind::Duplicate) => return Err(Error::new(ErrorType::UserEmailAlreadyExists)),
        Err(e) => return Err(e.into()),
    };
    db.purge_cached_document("users", &updated.id).await?;
    respond(context, &updated)
}
