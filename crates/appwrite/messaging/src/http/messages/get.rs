//! `GET /v1/messaging/messages/:messageId`: `Modules/Messaging/Http/Messages/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Result, ok, params};

use crate::MESSAGES_READ;
use crate::model::Message;

params! { Params {
    message_id: param!("messageId", ProjectUid, "Message ID."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/messaging/messages/:messageId",
    name: "getMessage",
    scopes: MESSAGES_READ,
    resource: "messages",
    summary: "Get message",
    description: "Get a message by its unique ID.\n",
    group: "messages",
    params: Params,
    responses: &[ok!("message")],
    serve: Rust(action)
);

pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let message = Message::load(&db, &params.message_id).await?;
    Ok(context.ok(&message.for_reader(context)?))
}
