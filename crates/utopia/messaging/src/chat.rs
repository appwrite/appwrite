//! A webhook owns its destination. Each post sends one message.
mod discord;

use crate::{Error, Response};
/// Original name for the Discord-specific payload.
pub use discord::DiscordMessage as Message;
pub use discord::{Discord, DiscordMessage};

#[derive(Default)]
pub struct Chat {
    pub content: String,
}

#[async_trait::async_trait]
pub trait Webhook: Send + Sync {
    async fn post(&self, chat: &Chat) -> Result<Response, Error>;
}
