use appwrite_core::platform::Route;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::{param, params};

use crate::SUBSCRIBERS_WRITE;
use crate::http::fields::Field;

params! { spec Params {
    param!("subscriberId", Field::ProjectCustomId, "Subscriber ID. Choose a custom Subscriber ID or a new Subscriber ID."),
    param!("topicId", ProjectUid, "Topic ID. The topic ID to subscribe to."),
    param!("targetId", ProjectUid, "Target ID. The target ID to link to the specified Topic ID."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/topics/:topicId/subscribers",
    name: "createSubscriber",
    scopes: SUBSCRIBERS_WRITE,
    event: "topics.[topicId].subscribers.[subscriberId].create",
    audit: ("subscriber.create", "subscriber/{response.$id}"),
    resource: "subscribers",
    summary: "Create subscriber",
    description: "/docs/references/messaging/create-subscriber.md",
    group: "subscribers",
    auth: &["JWT", "Session", "Admin", "Key"],
    params: Params,
    responses: &[(201, "subscriber")],
    serve: Php
);
