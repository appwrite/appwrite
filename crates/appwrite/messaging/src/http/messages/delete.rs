use appwrite_core::platform::Route;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::{param, params};

use crate::MESSAGES_WRITE;

params! { spec Params {
    param!("messageId", ProjectUid, "Message ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/messaging/messages/:messageId",
    name: "delete",
    scopes: MESSAGES_WRITE,
    event: "messages.[messageId].delete",
    audit: ("message.delete", "message/{request.messageId}"),
    resource: "messages",
    summary: "Delete message",
    description: "/docs/references/messaging/delete-message.md",
    group: "messages",
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Php
);
