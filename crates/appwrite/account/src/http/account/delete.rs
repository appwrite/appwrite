//! `DELETE /v1/account`: `Modules/Account/Http/Account/Delete.php`.

use serde_json::json;
use utopia_database::Query;
use utopia_http::Response;

use appwrite_core::database::{filters, targets};
use appwrite_core::params;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::UserModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::{ACCOUNT, audit};

params! { Params {} }

pub const ROUTE: Route = route!(
    DELETE "/v1/account",
    name: "delete",
    sdk: "delete",
    scopes: ACCOUNT,
    audit: audit("user.delete", "user/{user.$id}"),
    dry_run: true,
    summary: "Delete account",
    description: "/docs/references/account/delete.md",
    group: "account",
    auth: &["Admin"],
    params: Params,
    responses: &[(204, "none")],
    serve: Rust(action)
);

/// `DELETE /v1/account`: the caller, with its identities, targets and
/// sessions, in one transaction. Its MQTT connections are revoked, its
/// presences deleted and the rest of what it owns left to the deletes worker.
pub async fn action(context: &mut ActionContext<'_>, _params: Params) -> Result<Response> {
    let Some(user) = context.roles_user().cloned() else {
        return Err(Error::new(ErrorType::UserNotFound));
    };
    let db = context.db()?;
    let owned = Query::equal("userInternalId", [user.sequence.to_string()]);
    context.commit();
    let deleted = db.with_transaction(|| {
        let (db, id, owned) = (db.clone(), user.id.clone(), owned.clone());
        async move {
            // The delete reads the user back; nothing reads its sub-queries.
            let skipped = filters::names(filters::USERS_SUBQUERIES);
            db.skip_filters(Some(skipped.as_slice()), db.delete_document("users", &id)).await?;
            let identities = vec![owned.clone(), Query::order_asc("", None)];
            db.delete_documents("identities", identities, utopia_database::database::BATCH_SIZE, None).await?;
            targets::delete(&db, vec![owned.clone()])
                .await
                .map_err(|error| utopia_database::Error::new(utopia_database::Kind::Exception, error.to_string()))?;
            db.delete_documents("sessions", vec![owned], utopia_database::database::BATCH_SIZE, None).await?;
            Ok(())
        }
    });
    db.authorization().skip(Box::pin(deleted)).await?;
    db.purge_cached_document("users", &user.id).await?;
    context.mqtt_revoke(&user.id).await;
    context.delete_presences(&user).await;

    let document = json!({
        "$id": user.id,
        "$sequence": user.sequence.to_string(),
        "$collection": "users",
        "$permissions": user.permissions,
        "email": user.email,
        "phone": user.phone,
        "name": user.name,
    });
    let message = appwrite_core::event::delete_message(&context.project().message_payload(), "document", document);
    context.events().deletes.push(message);
    context.event_param("userId", user.id.clone());
    context.event_payload(&UserModel { user: &user, render: context.render() });
    Ok(context.no_content())
}
