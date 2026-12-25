//! `POST /v1/messaging/topics/:topicId/subscribers`:
//! `Modules/Messaging/Http/Topics/Subscribers/Create.php`.

use utopia_database::{Database, Document, Kind, Value};
use utopia_http::Response;

use appwrite_core::database::documents::{self, Target};
use appwrite_core::database::{filters, unique_id};
use appwrite_core::platform::params::{ProjectCustomId, ProjectUid};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result, params};

use crate::SUBSCRIBERS_WRITE;
use crate::model::{Owner, Subscriber, Topic};

params! { Params {
    subscriber_id: param!("subscriberId", ProjectCustomId, "Subscriber ID. Choose a custom Subscriber ID or a new Subscriber ID."),
    topic_id: param!("topicId", ProjectUid, "Topic ID. The topic ID to subscribe to."),
    target_id: param!("targetId", ProjectUid, "Target ID. The target ID to link to the specified Topic ID."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/topics/:topicId/subscribers",
    name: "createSubscriber",
    scopes: SUBSCRIBERS_WRITE,
    event: "topics.[topicId].subscribers.[subscriberId].create",
    audit: ("subscriber.create", "subscriber/{response.$id}"),
    resource: "subscribers",
    log_refusals: true,
    summary: "Create subscriber",
    description: "/docs/references/messaging/create-subscriber.md",
    group: "subscribers",
    auth: &["JWT", "Session", "Admin", "Key"],
    params: Params,
    responses: &[(201, "subscriber")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        // Resolve unique() once, outside transaction retries.
        subscriber_id,
        topic_id,
        target_id,
    } = params;

    let db = context.db()?;
    let topic = Topic::for_subscribers(&db, &topic_id).await?;
    topic.authorize_subscribe(&db)?;
    let not_found = || Error::new(ErrorType::UserTargetNotFound);
    let target =
        db.authorization().skip(documents::get::<Target>(&db, "targets", &target_id)).await?.ok_or_else(not_found)?;
    // A key or a privileged caller acts for the project. Anyone else subscribes their own target.
    let trusted = context.is_key() || context.is_privileged();
    if !trusted && context.user().is_none_or(|user| user.id != target.user_id) {
        return Err(not_found());
    }
    // A deleted user's targets go shortly after the user.
    let owner = Owner::of(&db, &target).await?.ok_or_else(not_found)?;
    let total = Topic::total(&target.provider_type)?;

    let id = if subscriber_id == "unique()" { unique_id() } else { subscriber_id };
    let row = Subscriber::row(&id, &topic, &target, &owner);

    context.commit();
    let created = insert(&db, row, topic.id(), total).await?;
    context.event_param("topicId", topic.id());
    context.event_param("subscriberId", id);

    Ok(context.created(&Subscriber::created(&created, target, owner)))
}

/// The subscriber and the topic's count of it commit together.
async fn insert(db: &Database, row: Document, topic_id: &str, total: &str) -> Result<Document> {
    let result = Box::pin(db.with_transaction(|| {
        let row = row.clone();
        Box::pin(async move {
            let created = db.create_document("subscribers", row).await?;
            let increase = db.increase_document_attribute("topics", topic_id, total, Value::Int(1), None);
            db.authorization().skip(db.skip_filters(Some(filters::TOPICS_SUBQUERIES), increase)).await?;
            Ok(created)
        })
    }))
    .await;
    match result {
        Err(error) if error.is_a(Kind::Duplicate) => Err(Error::new(ErrorType::SubscriberAlreadyExists)),
        // The topic was deleted meanwhile: the subscriber is rolled back with the count.
        Err(error) if error.is_a(Kind::NotFound) => Err(Error::new(ErrorType::TopicNotFound)),
        result => Ok(result?),
    }
}
