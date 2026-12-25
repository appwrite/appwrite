use appwrite_core::database::documents::{Attributes, is_text};
use appwrite_core::platform::{Context, Group, Reply, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result, route};
use sha2::{Digest, Sha256};
use utopia_database::{Document, Query};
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
    // cannot both count it.
    context.commit();
    let answered = db
        .authorization()
        .skip(Box::pin(db.with_transaction(|| {
            let db = db.clone();
            let rows = rows.clone();
            let id = chat.id().to_owned();
            let sequence = chat.sequence_text();
            async move {
                db.get_document("reviewChats", &id, Vec::new(), true).await?;
                let earlier =
                    vec![Query::equal("resourceType", ["reviewChats"]), Query::equal("resourceInternalId", [sequence])];
                let answered = !db.find_one("reviewUsage", earlier).await?.is_empty();
                db.create_documents("reviewUsage", rows, service::BATCH_SIZE, None).await?;
                Ok(answered)
            }
        })))
        .await?;

    usage::publish_tokens(context, &project, &chat, &calls).await;
    if !answered && !settled {
        usage::publish(context, &project, &chat, vec![("reviews.chats".to_owned(), 1)]).await;
    }

    Ok(context.no_content())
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
