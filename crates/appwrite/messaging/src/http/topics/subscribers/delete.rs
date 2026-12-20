use appwrite_core::platform::Route;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::{param, params};

use crate::SUBSCRIBERS_WRITE;

params! { spec Params {
    param!("topicId", ProjectUid, "Topic ID. The topic ID subscribed to."),
    param!("subscriberId", ProjectUid, "Subscriber ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/messaging/topics/:topicId/subscribers/:subscriberId",
    name: "deleteSubscriber",
    scopes: SUBSCRIBERS_WRITE,
    event: "topics.[topicId].subscribers.[subscriberId].delete",
    audit: ("subscriber.delete", "subscriber/{request.$subscriberId}"),
    resource: "subscribers",
    summary: "Delete subscriber",
    description: "/docs/references/messaging/delete-subscriber.md",
    group: "subscribers",
    auth: &["JWT", "Session", "Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Php
);
