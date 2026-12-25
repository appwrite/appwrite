pub mod delete;
pub mod get;
pub mod update;

use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};

use crate::photos::Current;

/// The user whose photo a request changes, and the photo they have: the caller, or the user passed
/// as `userId`, which only callers with `users.write` (API keys and Console admins) may pass.
async fn target(ctx: &mut ActionContext<'_>, user_id: &str) -> Result<(String, Current)> {
    let caller = ctx.roles_user().map(|user| user.id.clone()).filter(|id| !id.is_empty());
    let id = match caller {
        Some(caller) if user_id.is_empty() || user_id == caller => caller,
        None if user_id.is_empty() => return Err(Error::new(ErrorType::UserUnauthorized)),
        _ if !ctx.has_scope("users.write") => {
            let message = "Missing users.write scope to change another user's photo";
            return Err(Error::with_message(ErrorType::GeneralUnauthorizedScope, message));
        }
        _ => user_id.to_owned(),
    };
    let user = ctx.db()?.get_document("users", &id, Vec::new(), false).await?;
    if user.is_empty() {
        return Err(Error::new(ErrorType::UserNotFound));
    }
    Ok((id, Current::of(&user)))
}
