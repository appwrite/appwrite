//! Discord webhook delivery. Only the webhook ID is returned to the caller.
use super::{Chat, Webhook};
use php_std::encoding::urlencode;
use serde_json::{Value, json};
use utopia_client::{Client, Uri};

use crate::{Channel, Delivery, Error, Failure, Response, Status, api};

#[derive(Default)]
pub struct DiscordMessage {
    pub content: String,
    pub username: Option<String>,
    pub avatar_url: Option<String>,
    pub tts: Option<bool>,
    pub embeds: Option<Value>,
    pub allowed_mentions: Option<Value>,
    pub components: Option<Value>,
    pub attachments: Option<Value>,
    pub flags: Option<String>,
    pub thread_name: Option<String>,
    pub wait: Option<bool>,
    pub thread_id: Option<String>,
}

pub struct Discord {
    client: Client,
    url: String,
    id: String,
}

impl Discord {
    pub fn new(url: &str) -> Result<Self, Error> {
        let uri = url.parse::<Uri>().map_err(|_| Error::Webhook)?;
        if uri.scheme_str() != Some("https") || uri.host() != Some("discord.com") {
            return Err(Error::Webhook);
        }
        let id = uri
            .path()
            .split_once("/webhooks/")
            .and_then(|(_, rest)| rest.split('/').next())
            .filter(|id| !matches!(*id, "" | "0"))
            .ok_or(Error::Webhook)?;
        Ok(Self { client: api::client(), url: url.into(), id: id.into() })
    }

    pub fn with_client(mut self, client: Client) -> Self {
        self.client = client;
        self
    }

    pub async fn send(&self, message: &DiscordMessage) -> Result<Response, Error> {
        let mut query = Vec::new();
        if let Some(wait) = message.wait {
            query.push(format!("wait={}", u8::from(wait)));
        }
        if let Some(id) = &message.thread_id {
            query.push(format!("thread_id={}", urlencode(id.as_bytes())));
        }
        let mut url = self.url.clone();
        if !query.is_empty() {
            url.push('?');
            url.push_str(&query.join("&"));
        }
        let body = json!({
            "content":message.content,"username":message.username,"avatar_url":message.avatar_url,
            "tts":message.tts,"embeds":message.embeds,"allowed_mentions":message.allowed_mentions,
            "components":message.components,"attachments":message.attachments,"flags":message.flags,
            "thread_name":message.thread_name
        });
        let request = api::json(self.client.post(url), &body)?
            .header("user-agent", "Appwrite Discord Message Sender")
            .build()
            .map_err(|_| Error::Request)?;
        let status = match self.client.send(request).await {
            Ok(reply) if reply.status().is_success() => Status::Success,
            Ok(reply) if reply.status().is_client_error() => Status::Failure(Failure::rejected("Bad Request.", "")),
            Ok(_) => Status::Failure(Failure::rejected("Unknown Error.", "")),
            Err(_) => Status::Unconfirmed("Unknown Error."),
        };
        Ok(Response { channel: Channel::Chat, results: vec![Delivery { recipient: self.id.clone(), status }] })
    }
}

#[async_trait::async_trait]
impl Webhook for Discord {
    async fn post(&self, chat: &Chat) -> Result<Response, Error> {
        self.send(&DiscordMessage { content: chat.content.clone(), ..Default::default() }).await
    }
}
