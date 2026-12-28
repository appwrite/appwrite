//! The messages the actions publish: a job for the videos worker (`Event\Message\Video`), and
//! the cleanup of a deleted row's files for the deletes worker.

use serde_json::{Value as Json, json};
use utopia_database::{Document, Value};

use appwrite_core::database::documents::sequence_text;
use appwrite_core::event::delete_message;
use appwrite_core::platform::Context;
use appwrite_core::{Error, Result};

/// A job of the videos worker, with the documents it works on as they were when queued.
pub(crate) enum Job<'a> {
    /// Probe the source, extract its captions and tile its thumbnails.
    Timeline,
    /// Package a caption file as WebVTT.
    Caption(&'a Document),
    /// Encode `rendition` against `profile`.
    Encode { profile: &'a Document, rendition: &'a Document, output: &'a str },
}

/// `$document->getArrayCopy()` as a worker reads it: PHP's `$sequence` is a string.
fn copy(document: &Document) -> Json {
    let mut document = document.clone();
    let sequence = sequence_text(&document);
    document.put("$sequence", Value::from(sequence.as_str()));
    php_std::Value::Array(document.plain_copy()).to_json()
}

/// Publishes `job` on `video`. As in PHP, a job that cannot be queued fails the request.
pub(crate) async fn enqueue(context: &mut Context, video: &Document, job: Job<'_>) -> Result<()> {
    let project = &context.project;
    let mut message = json!({
        "project": { "$id": project.id, "$sequence": project.sequence, "database": project.database },
        "action": match job {
            Job::Timeline => "timeline",
            Job::Caption(_) => "caption",
            Job::Encode { .. } => "encode",
        },
        "video": copy(video),
        "profile": null,
        "caption": null,
        "rendition": null,
        "output": "",
    });
    match job {
        Job::Timeline => {}
        Job::Caption(caption) => message["caption"] = copy(caption),
        Job::Encode { profile, rendition, output } => {
            message["profile"] = copy(profile);
            message["rendition"] = copy(rendition);
            message["output"] = output.into();
        }
    }
    let state = &context.state;
    state
        .publisher
        .publish(&state.config.queue_videos, &message)
        .await
        .map_err(|error| Error::internal(format!("Could not enqueue the video job: {error}")))?;
    Ok(())
}

/// `DELETE_TYPE_DOCUMENT`: the deletes worker removes what the row's collection leaves behind.
/// Published at once, ahead of a purge that may fail: the row is already gone, so a retried
/// request could not queue it again.
pub(crate) async fn clean(context: &Context, document: &Document) -> Result<()> {
    let message = delete_message(&context.project.message_payload(), "document", copy(document));
    let state = &context.state;
    state
        .publisher
        .publish(&state.config.queue_deletes, &message)
        .await
        .map_err(|error| Error::internal(format!("Could not enqueue the cleanup: {error}")))?;
    Ok(())
}
