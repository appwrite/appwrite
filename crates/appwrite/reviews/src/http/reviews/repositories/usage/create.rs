use std::sync::atomic::{AtomicBool, Ordering};

use appwrite_core::database::documents::{Attributes, is_text};
use appwrite_core::database::unique_id;
use appwrite_core::platform::{Context, Group, Reply, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result, route};
use sha2::{Digest, Sha256};
use utopia_database::error::Kind;
use utopia_database::{Database, Document, Query};
use utopia_http::Method;
use utopia_validators::object::{AnyOf, Range, Text};

use super::super::pulls::pull_number;
use crate::service;
use crate::usage::{self, Call};

const MAX_ID: usize = 36;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/reviews/repositories/:repositoryId/usage",
    namespace: "", name: "createRepositoryUsage", sdk: "",
    scopes: &["public"], groups: &[Group::Api], labels: service::LABELS,
    serve: Ready(action),
);

async fn action(context: &mut Context) -> Result<Reply> {
    let repository_id = context.required_str("repositoryId", &uid())?;
    let project_id = context.required_str("projectId", &uid())?;
    let pull = pull_number(context)?;
    // A number, or a string on providers whose IDs are strings.
    let comment = AnyOf::new(vec![Box::new(Range::new(1, i64::MAX)), Box::new(Text::new(64))]);
    let comment_id = context.required_str("commentId", &comment)?;
    let entries = service::objects(context, "usage")?;
    let settled = context.optional_bool("settled", false)?;
    service::authenticate(context)?;

    let platform = context.platform_db()?;
    let (project, db) = service::open(context, &platform, &project_id).await?;
    let chat =
        db.authorization().skip(db.get_document("reviewChats", &chat_id(&comment_id), Vec::new(), false)).await?;
    if chat.is_empty()
        || !is_text(&chat, "repositoryId", &repository_id)
        || !is_text(&chat, "providerPullRequestId", &pull.to_string())
    {
        return Err(Error::new(ErrorType::ReviewChatNotFound));
    }

    let calls = Call::read_all(&entries)?;
    if calls.is_empty() {
        return Ok(context.no_content());
    }
    let rows: Vec<Document> = calls.iter().map(|call| call.row("reviewChats", &chat)).collect();

    // A chat is counted once, with its first usage: the service reports it only once a model ran,
    // so a comment it chose not to answer without asking one costs nothing. An answer that
    // resolved or dismissed a finding is not counted either: settling a finding is part of the
    // review it came from, and each settles only once. The first report decides, so a retry that
    // settles nothing does not count it later. The chat row is locked so concurrent reports for it
    // cannot both count it, and its first usage has a fixed id, so a second first usage is refused.
    context.commit();
    let answered = db.authorization().skip(Box::pin(create_usage(&db, &chat, rows))).await?;

    usage::publish_tokens(context, &project, &chat, &calls).await;
    if !answered && !settled {
        usage::publish(context, &project, &chat, vec![("reviews.chats".to_owned(), 1)]).await;
    }

    Ok(context.no_content())
}

/// Stores the usage of a chat, and returns whether the chat had usage before.
async fn create_usage(db: &Database, chat: &Document, mut rows: Vec<Document>) -> utopia_database::Result<bool> {
    let hash = hex::encode(Sha256::digest(chat.sequence_text().as_bytes()));
    let first = format!("first-{}", &hash[..MAX_ID - "first-".len()]);
    let fixed = AtomicBool::new(false);

    let stored = db
        .with_transaction(|| {
            let mut rows = rows.clone();
            let (first, fixed) = (&first, &fixed);
            async move {
                db.get_document("reviewChats", chat.id(), Vec::new(), true).await?;
                let earlier = vec![
                    Query::equal("resourceType", ["reviewChats"]),
                    Query::equal("resourceInternalId", [chat.sequence_text()]),
                ];
                let answered = !db.find_one("reviewUsage", earlier).await?.is_empty();
                fixed.store(!answered, Ordering::Relaxed);
                if !answered {
                    rows[0].put("$id", first.as_str().into());
                }
                db.create_documents("reviewUsage", rows, service::BATCH_SIZE, None).await?;
                Ok(answered)
            }
        })
        .await;

    match stored {
        // The check can read a view from before the lock, and miss the report that held it.
        Err(error) if error.is_a(Kind::Duplicate) && fixed.load(Ordering::Relaxed) => {
            if db.get_document("reviewUsage", &first, Vec::new(), false).await?.is_empty() {
                return Err(error);
            }
            rows[0].put("$id", unique_id().as_str().into());
            db.create_documents("reviewUsage", rows, service::BATCH_SIZE, None).await?;
            Ok(true)
        }
        stored => stored,
    }
}

/// The id of the chat row the webhook handler claimed the comment with: `chat-<comment id>`, hashed
/// when that is too long, as Origin's are.
fn chat_id(comment: &str) -> String {
    let id = format!("chat-{comment}");
    if id.len() <= MAX_ID {
        return id;
    }
    let hash = hex::encode(Sha256::digest(comment.as_bytes()));
    format!("chat-{}", &hash[..MAX_ID - "chat-".len()])
}
