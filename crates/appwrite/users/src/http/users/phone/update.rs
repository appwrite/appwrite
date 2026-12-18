//! `PATCH /v1/users/:userId/phone`: `Modules/Users/Http/Users/Phone/Update.php`.

use utopia_database::{Document, Kind, Value as DbValue};
use utopia_http::Response;

use appwrite_core::database::documents::{self, User, text};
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
    number: param!("number", UpdatedContact(ContactKind::Phone), "User phone number."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/phone",
    name: "updateUserPhone",
    sdk: "updatePhone",
    scopes: WRITE,
    summary: "Update phone",
    description: "Update the user phone by its unique ID.",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("user")],
    event: "users.[userId].update.phone",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    serve: Rust(action)
);

/// `PATCH /v1/users/:userId/phone`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let number = params.number;
    let user = base::load_for_change(&db, &params.user_id, &[]).await?;
    if !number.is_empty() && base::target_by_identifier(&db, &number, Some(&user.sequence)).await?.is_some() {
        return Err(Error::new(ErrorType::UserTargetAlreadyExists));
    }
    // Null rather than empty, so the unique index allows many users without one.
    let value = if number.is_empty() { None } else { Some(number.as_str()) };
    let mut updates = Document::default();
    updates.put("phone", text(value));
    updates.put("phoneVerification", DbValue::Bool(false));

    // Under the user's row lock: the number it had then moves (or loses)
    // its target, and a change of number voids the proofs sent to the old one.
    context.commit();
    let locked = Box::pin(db.with_transaction(|| {
        let db = db.clone();
        let id = user.id.clone();
        let updates = updates.clone();
        let number = number.clone();
        Box::pin(async move {
            let current = db.get_document("users", &id, Vec::new(), true).await?;
            if current.is_empty() {
                return Ok(None);
            }
            let locked_phone = documents::Attributes::string(&current, "phone");
            let skipped = base::skipped(&[]);
            let mut updated =
                db.skip_filters(Some(skipped.as_slice()), db.update_document("users", &id, updates)).await?;
            let targets = filters::sub_query(&db, base::TARGETS, &updated).await?;
            updated.put("targets", targets);
            let mut user = User::from(&updated);
            let old = locked_phone.as_deref().and_then(|l| user.targets.iter().position(|t| t.identifier == l));
            match old {
                Some(index) if !number.is_empty() => {
                    let mut moved = Document::default();
                    moved.put("identifier", DbValue::from(number.as_str()));
                    db.update_document("targets", &user.targets[index].id, moved).await?;
                    user.targets[index].identifier = number.clone();
                }
                // The deleted target stays in the response (PHP keeps it in memory).
                Some(index) => {
                    db.delete_document("targets", &user.targets[index].id).await?;
                }
                None if !number.is_empty() => {
                    let target = db.create_document("targets", base::new_target(&user, "sms", &number)).await?;
                    user.targets.push((&target).into());
                }
                None => {}
            }
            if locked_phone.as_deref() != value_of(&number) {
                User::void_address_proofs(&db, &user.sequence, "phone").await?;
            }
            Ok(Some(user))
        })
    }))
    .await;
    let updated = match locked {
        Ok(Some(updated)) => updated,
        Ok(None) => return Err(Error::new(ErrorType::UserNotFound)),
        Err(e) if e.is_a(Kind::Duplicate) => return Err(Error::new(ErrorType::UserPhoneAlreadyExists)),
        Err(e) => return Err(e.into()),
    };
    db.purge_cached_document("users", &updated.id).await?;
    respond(context, &updated)
}

/// The stored phone of `number`: none when it is empty.
fn value_of(number: &str) -> Option<&str> {
    if number.is_empty() { None } else { Some(number) }
}
