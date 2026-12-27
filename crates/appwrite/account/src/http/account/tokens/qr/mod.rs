use utopia_database::Document;
use utopia_database::datetime::Timestamp;

use appwrite_core::Result;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::ActionContext;

pub mod create;
pub mod get;
pub mod status;

// Pending challenges have no owner. Both reads use the selected project and accept only QR challenges.
async fn challenge(context: &mut ActionContext<'_>, token_id: &str) -> Result<Document> {
    let db = context.db()?;
    let token = db.authorization().skip(db.get_document("challenges", token_id, Vec::new(), false)).await?;
    Ok(if token.string("type").as_deref() == Some("qr") { token } else { Document::empty() })
}

// Expiry changes only the displayed status of an undecided challenge.
fn status(qr: &serde_json::Value, expire: Option<Timestamp>) -> &str {
    match qr.get("status").and_then(|value| value.as_str()).unwrap_or("pending") {
        "pending" if expire.is_some_and(|at| at < Timestamp::now()) => "expired",
        status => status,
    }
}
