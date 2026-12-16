//! `GET /v1/messaging/messages/:messageId`: `Modules/Messaging/Http/Messages/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

use super::redact_image_url;
use crate::MESSAGES_READ;
use crate::model::{self, MESSAGE};
use appwrite_core::validators::uid_for;

pub const ROUTE: Route = route!(
    GET "/v1/messaging/messages/:messageId",
    name: "getMessage",
    scopes: MESSAGES_READ,
    resource: "messages",
    action: action
);

/// `GET /v1/messaging/messages/:messageId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let message_id = context.required_str("messageId", &uid_for(&db))?;

    let message = db.get_document("messages", &message_id, Vec::new(), false).await?;
    if message.is_empty() {
        return Err(Error::new(ErrorType::MessageNotFound));
    }
    model::one(&MESSAGE, &redact_image_url(context, message))
}
