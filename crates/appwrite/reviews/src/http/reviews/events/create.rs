use appwrite_core::database::documents::Attributes;
use appwrite_core::database::unique_id;
use appwrite_core::platform::{Context, Group, Reply, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Result, route};
use php_std::datetime::{DateTime, TzInfo};
use serde_json::{Value as Json, json};
use utopia_database::{Document, Value, datetime};
use utopia_http::Method;

use crate::service::{self, invalid, member, word};

pub const ROUTE: Route = route!(
    Method::POST, "/v1/reviews/:reviewId/events",
    namespace: "", name: "createReviewEvents", sdk: "",
    scopes: &["public"], groups: &[Group::Api], labels: service::LABELS,
    serve: Ready(action),
);

async fn action(context: &mut Context) -> Result<Reply> {
    let review_id = context.required_str("reviewId", &uid())?;
    let project_id = context.required_str("projectId", &uid())?;
    let entries = service::objects(context, "events")?;
    service::authenticate(context)?;

    let platform = context.platform_db()?;
    let (_, db) = service::open(context, &platform, &project_id).await?;
    let review = service::review(&db, &review_id).await?;
    let events = entries.iter().map(|(index, event)| row(index, event, &review)).collect::<Result<Vec<Document>>>()?;

    if !events.is_empty() {
        context.commit();
        db.authorization().skip(db.create_documents("reviewEvents", events, service::BATCH_SIZE, None)).await?;
    }

    Ok(context.no_content())
}

fn row(index: &str, event: &Json, review: &Document) -> Result<Document> {
    let empty = json!([]);
    let data = member(event, "data").unwrap_or(&empty);
    let (Some(kind), Some(at), true) =
        (word(event, "type", 64), event.get("at").and_then(Json::as_str), data.is_array() || data.is_object())
    else {
        return Err(invalid(format!("Event {index} is invalid: it needs type, at (ISO 8601) and an object as data.")));
    };
    let time = DateTime::new(at.as_bytes(), None, &TzInfo::utc())
        .map_err(|_| invalid(format!("Event {index} is invalid: at is not an ISO 8601 date.")))?;

    let mut row = Document::default();
    row.put("$id", unique_id().as_str().into());
    row.put("reviewId", review.id().into());
    row.put("reviewInternalId", review.sequence_text().as_str().into());
    row.put("type", kind.into());
    row.put("time", datetime::format(&time).as_str().into());
    row.put("data", Value::from_json(data));
    Ok(row)
}
