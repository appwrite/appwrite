//! `Modules/Messaging/Http/Topics/Subscribers`: the reads.

pub mod get;
pub mod list;

use utopia_database::{Database, Document, Value};

use appwrite_core::Result;

use crate::http::id;

/// The subscriber with its `target` and its user's name (`userName`), both read without
/// authorization, as `Get.php` and `XList.php` set them. The deletes worker removes a deleted
/// target's subscribers after the target is gone, so its target may be empty, and then so is
/// its user.
pub(crate) async fn with_target(db: &Database, mut subscriber: Document) -> Result<Document> {
    let target_id = id(&subscriber, "targetId");
    let target = db.authorization().skip(db.get_document("targets", &target_id, Vec::new(), false)).await?;
    let user = if target.is_empty() {
        Document::default()
    } else {
        let user_id = id(&target, "userId");
        db.authorization().skip(db.get_document("users", &user_id, Vec::new(), false)).await?
    };
    subscriber.put("target", Value::from(target));
    subscriber.put("userName", user.get("name").cloned().unwrap_or_else(|| Value::from("")));
    Ok(subscriber)
}
