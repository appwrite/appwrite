pub mod create;
pub mod delete;
pub mod list;
pub mod update;

use utopia_database::{Database, Document, PermissionType, Query, Value};

use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::Context;
use appwrite_core::{Error, ErrorType, Result};

use crate::{CAPTIONS, LIMIT_SUBQUERY, VIDEOS, access};

/// Captions of one video that may be packaged within [`crate::ENCODE_PERIOD`]. A caption is a
/// small text file, so more than renditions or videos.
const LIMIT: i64 = 30;

/// The types a caption may be made from.
const MIME_TYPES: &[&str] = &["text/vtt", "text/plain", "application/x-subrip"];

/// The file a caption is made from.
async fn source(context: &mut Context, bucket_id: &str, file_id: &str) -> Result<Document> {
    let file = access::file(context, bucket_id, file_id).await?;
    if !MIME_TYPES.contains(&file.string_or_empty("mimeType").as_str()) {
        return Err(Error::new(ErrorType::VideoCaptionNotValid));
    }
    Ok(file)
}

/// Counts a caption job of `video`: a new caption, or a new source for one.
async fn attempt(context: &mut Context, video: &Document) -> Result<()> {
    let key = format!("url:/v1/videos/captions,projectId:{},videoId:{}", context.project.id, video.id());
    context.check_action_limit(key, LIMIT, crate::ENCODE_PERIOD).await
}

fn defaulted(default: bool) -> Document {
    let mut update = Document::empty();
    update.put("default", Value::Bool(default));
    update
}

/// `clearDefault()`: makes `caption_id` the video's only default track.
///
/// The video's row is the lock. Without it, two requests promoting different tracks at once would
/// each demote the other's; under it the later one wins, and promotes its own again if the earlier
/// one demoted it.
async fn make_default(context: &Context, db: &Database, video: &Document, caption_id: &str) -> Result<()> {
    let trusted = access::trusted(context);
    let authorization = db.authorization();
    let locked = db.with_transaction(|| async {
        let lock = db.get_document(VIDEOS, video.id(), Vec::new(), true);
        let locked = if trusted { authorization.skip(lock).await? } else { lock.await? };
        if locked.is_empty() {
            return Ok(false);
        }
        let promote = async {
            let defaults = vec![
                Query::equal("videoInternalId", [sequence_text(video)]),
                Query::equal("default", [true]),
                Query::limit(LIMIT_SUBQUERY),
            ];
            let mut promoted = false;
            for current in db.find(CAPTIONS, defaults, PermissionType::Read).await? {
                if current.id() == caption_id {
                    promoted = true;
                } else {
                    db.update_document(CAPTIONS, current.id(), defaulted(false)).await?;
                }
            }
            if !promoted {
                db.update_document(CAPTIONS, caption_id, defaulted(true)).await?;
            }
            Ok(true)
        };
        authorization.skip(promote).await
    });
    if !access::without_lists(db, locked).await? {
        return Err(Error::new(ErrorType::VideoNotFound));
    }
    Ok(())
}
