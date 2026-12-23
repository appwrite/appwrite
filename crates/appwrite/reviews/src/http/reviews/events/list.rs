use crate::http::reviews::GROUPS;
use crate::model::{Event, EventList};
use appwrite_core::database::{collections, documents::Attributes};
use appwrite_core::platform::params::{Bool, ProjectUid, QueryList};
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_database::Query;
use utopia_http::Method;

params! { Params {
    review_id: param!("reviewId", ProjectUid, "Review ID."),
    queries: param!("queries", QueryList(&collections::REVIEW_EVENTS, "ReviewEventsQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: type, time"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews/:reviewId/events",
    namespace: "reviews", name: "listReviewEvents", sdk: "listEvents",
    scopes: &["reviews.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List review events",
    description: "List the steps the review agent took during a code review, oldest first. You can use the query params to filter your results.",
    group: "reviews", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[ok!("reviewEventList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        review_id,
        mut queries,
        total,
    } = params;

    let db = ctx.db()?;
    let review = db.get_document("reviews", &review_id, Vec::new(), false).await?;
    let sequence = review.sequence_text();
    if sequence.is_empty() {
        return Err(Error::new(ErrorType::ReviewNotFound));
    }

    queries.resolve_cursor::<Event>(&db, "reviewEvents", "Event", |event| event.belongs_to(&sequence)).await?;
    queries.default_order_asc("time");
    queries.push(Query::equal("reviewInternalId", [sequence.as_str()]));

    let (events, total) = queries.find_page::<Event>(&db, "reviewEvents", total).await?;

    Ok(ctx.ok(&EventList { total, events }))
}
