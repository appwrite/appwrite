use appwrite_core::database::documents::Attributes;
use appwrite_core::database::unique_id;
use appwrite_core::platform::{Context, Group, Reply, Route};
use appwrite_core::validators::{public_url, uid};
use appwrite_core::{Result, route};
use utopia_database::Document;
use utopia_http::Method;
use utopia_validators::object::Text;

use crate::service;

/// The size of the `sourceUrl` column.
const MAX_SOURCE_URL: usize = 2048;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/reviews/repositories/:repositoryId/learnings",
    namespace: "", name: "createRepositoryLearning", sdk: "",
    scopes: &["public"], groups: &[Group::Api], labels: service::LABELS,
    serve: Ready(action),
);

async fn action(context: &mut Context) -> Result<Reply> {
    let repository_id = context.required_str("repositoryId", &uid())?;
    let project_id = context.required_str("projectId", &uid())?;
    let body = context.required_str("body", &Text::new(65535))?;
    let author = context.required_str("author", &Text::new(255))?;
    let mut source_url = public_url::optional(context, "sourceUrl").await?;
    service::authenticate(context)?;

    let platform = context.platform_db()?;
    let (_, db) = service::open(context, &platform, &project_id).await?;
    let repository = service::repository(&platform, &repository_id, &project_id).await?;

    // A link longer than the column is dropped instead of failing the learning.
    if source_url.len() > MAX_SOURCE_URL {
        source_url.clear();
    }

    let mut learning = Document::default();
    learning.put("$id", unique_id().as_str().into());
    learning.put("repositoryId", repository.id().into());
    learning.put("repositoryInternalId", repository.sequence_text().as_str().into());
    learning.put("body", body.as_str().into());
    learning.put("author", author.as_str().into());
    learning.put("sourceUrl", source_url.as_str().into());
    context.commit();
    db.authorization().skip(db.create_document("reviewLearnings", learning)).await?;

    Ok(context.no_content())
}
