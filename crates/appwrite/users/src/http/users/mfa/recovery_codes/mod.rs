pub mod create;
pub mod get;
pub mod update;

use utopia_database::Document;

use appwrite_core::Result;
use appwrite_core::database::documents::{self, User};
use appwrite_core::platform::ActionContext;

use crate::base;

/// Stores the codes (the `encrypt` filter encrypts each one).
pub(super) async fn store_codes(
    context: &mut ActionContext<'_>,
    db: &utopia_database::Database,
    user: &User,
    codes: &[String],
) -> Result<()> {
    let mut updates = Document::default();
    updates.put("mfaRecoveryCodes", documents::strings(codes));
    context.commit();
    base::store_user(db, &user.id, updates, &[]).await?;
    context.event_param("userId", user.id.clone());
    Ok(())
}
