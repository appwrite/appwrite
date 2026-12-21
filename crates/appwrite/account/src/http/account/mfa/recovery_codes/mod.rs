pub mod create;
pub mod get;
pub mod update;

use utopia_database::Document;

use appwrite_core::Result;
use appwrite_core::database::documents;
use appwrite_core::platform::ActionContext;
use appwrite_core::response::MfaRecoveryCodesModel;

use crate::http::account;

/// Stores the caller's new codes (the `encrypt` filter encrypts each one)
/// and names them in the event, which realtime leaves out.
pub(super) async fn store_codes(context: &mut ActionContext<'_>, codes: &[String]) -> Result<()> {
    let mut updates = Document::default();
    updates.put("mfaRecoveryCodes", documents::strings(codes));
    let user = account::update(context, updates).await?;
    context.event_param("userId", user.id);
    context.event_payload_sensitive(&MfaRecoveryCodesModel { recovery_codes: codes }, &["recoveryCodes"]);
    Ok(())
}
