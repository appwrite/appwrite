use appwrite_core::platform::Route;
use appwrite_core::platform::params::RequiredText;
use appwrite_core::{param, params};

use crate::TOPICS_WRITE;
use crate::http::fields::Field;

params! { spec Params {
    param!("topicId", Field::ProjectCustomId, "Topic ID. Choose a custom Topic ID or a new Topic ID."),
    param!("name", RequiredText(128), "Topic Name."),
    param!("subscribe", Field::SubscriptionRoles, "An array of role strings with subscribe permission. By default all users are granted with any subscribe permission. [learn more about roles](https://appwrite.io/docs/permissions#permission-roles). Maximum of 100 roles are allowed, each 64 characters long."),
    param!("qos", Field::Qos, "MQTT delivery quality of service for this topic. 0 is fire-and-forget (delivered only to clients connected at publish time). 1 persists each message and replays it when a client reconnects without having acknowledged it. Null lets the subscriber choose."),
    param!("expiry", Field::Expiry, "Message retention in seconds for offline delivery. Max 7 days (604800). Null inherits the lowest expiry of the project's enabled Appwrite providers, or the 7-day ledger window if none sets one."),
    param!("description", Field::Description, "Optional description for the topic."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/messaging/topics",
    name: "createTopic",
    scopes: TOPICS_WRITE,
    event: "topics.[topicId].create",
    audit: ("topic.create", "topic/{response.$id}"),
    resource: "topics",
    summary: "Create topic",
    description: "/docs/references/messaging/create-topic.md",
    group: "topics",
    params: Params,
    responses: &[(201, "topic")],
    serve: Php
);
