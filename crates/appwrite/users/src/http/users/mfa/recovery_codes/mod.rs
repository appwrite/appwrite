pub mod create;
pub mod get;
pub mod update;

use utopia_database::Document;

use appwrite_core::Result;
use appwrite_core::database::documents::{self, User};
use appwrite_core::platform::Context;

use crate::base;

/// Stores the codes (the `encrypt` filter encrypts each one).
pub(super) async fn store_codes(context: &mut Context, user: &User, codes: &[String]) -> Result<()> {
    let mut updates = Document::default();
    updates.put("mfaRecoveryCodes", documents::strings(codes));
    base::update_user(context, &user.id, updates, &[]).await?;
    context.event_param("userId", user.id.clone());
    Ok(())
}
