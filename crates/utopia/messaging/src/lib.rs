//! Typed, single-attempt messaging adapters and optional worker-style batching.
#![forbid(unsafe_code)]

mod api;
pub mod chat;
pub use chat::{Chat, Webhook};
mod delivery;
#[cfg(feature = "push")]
pub mod push;
pub mod sms;

pub use delivery::{Adapter, Channel, Delivery, Error, Failure, Response, Status, deliver, send};
use serde_json::Value;

/// Message payloads omit destinations so retries can only see the pending slice.
/// Never format these values into logs, even in a transport error.
#[derive(Clone, Default)]
pub struct Sms {
    pub content: String,
    pub from: Option<String>,
    pub metadata: serde_json::Map<String, Value>,
    pub origin: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    Normal,
    High,
}

#[derive(Clone, Default)]
pub struct Push {
    pub title: Option<String>,
    pub body: Option<String>,
    pub data: Option<Value>,
    pub action: Option<String>,
    pub sound: Option<String>,
    pub image: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub tag: Option<String>,
    pub badge: Option<i64>,
    pub content_available: Option<bool>,
    pub critical: Option<bool>,
    pub priority: Option<Priority>,
    pub channel_id: Option<String>,
    pub mutable_content: Option<bool>,
    pub origin: Option<String>,
}

impl Push {
    pub fn validate(&self) -> Result<(), Error> {
        if self.title.is_none() && self.body.is_none() && self.data.is_none() {
            return Err(Error::EmptyMessage);
        }
        Ok(())
    }
}
