use appwrite_core::platform::Route;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::{param, params};

use crate::TOPICS_WRITE;

params! { spec Params {
    param!("topicId", ProjectUid, "Topic ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/messaging/topics/:topicId",
    name: "deleteTopic",
    scopes: TOPICS_WRITE,
    event: "topics.[topicId].delete",
    audit: ("topic.delete", "topic/{request.$topicId}"),
    resource: "topics",
    summary: "Delete topic",
    description: "/docs/references/messaging/delete-topic.md",
    group: "topics",
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Php
);
