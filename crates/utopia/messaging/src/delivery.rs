use std::collections::HashSet;
use std::time::Duration;

use async_trait::async_trait;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum Error {
    #[error("Too many recipients for one request")]
    TooManyRecipients,
    #[error("At least one of title, body or data must be set")]
    EmptyMessage,
    #[error("Invalid provider configuration")]
    Configuration,
    #[error("Invalid message metadata")]
    Metadata,
    #[error("Invalid Discord webhook URL")]
    Webhook,
    #[error("Could not build provider request")]
    Request,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Sms,
    Push,
    Chat,
}

/// Only fixed descriptions may cross the provider boundary. Even an error
/// document can contain the API key, destination, or complete message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Failure {
    pub error: &'static str,
    pub permanent: bool,
    pub code: i64,
    pub retryable: bool,
}

impl Failure {
    /// Match the PHP worker's transient phrases before discarding provider text.
    pub fn rejected(description: &'static str, detail: &str) -> Self {
        let detail = detail.to_ascii_lowercase();
        let retryable = [
            "throttl",
            "rate exceeded",
            "rate limit",
            "too many requests",
            "429",
            "quota",
            "service unavailable",
            "503",
            "timed out",
            "timeout",
            "temporarily",
        ]
        .iter()
        .any(|phrase| detail.contains(phrase));
        Self { error: description, permanent: false, code: 0, retryable }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Success,
    Failure(Failure),
    Expired,
    /// The provider might have accepted the request. Never resend.
    Unconfirmed(&'static str),
}

pub struct Delivery {
    pub recipient: String,
    pub status: Status,
}

pub struct Response {
    pub channel: Channel,
    pub results: Vec<Delivery>,
}

impl Response {
    pub fn delivered_to(&self) -> usize {
        self.results.iter().filter(|result| result.status == Status::Success).count()
    }
}

/// One status per input, in order. Return Err only before dispatch. A lost
/// reply or an incomplete batch must never trigger a whole-batch retry.
#[async_trait]
pub trait Adapter<M>: Send + Sync {
    fn name(&self) -> &'static str;
    fn channel(&self) -> Channel;
    fn max_messages_per_request(&self) -> usize;
    async fn process(&self, message: &M, to: &[String]) -> Result<Vec<Status>, Error>;
}

fn unique(to: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    to.iter().filter(|id| seen.insert(id.as_str())).cloned().collect()
}

/// Like PHP Adapter::send, reject an oversized batch before doing any I/O.
pub async fn send<M>(adapter: &dyn Adapter<M>, message: &M, to: &[String]) -> Result<Response, Error> {
    if to.len() > adapter.max_messages_per_request() {
        return Err(Error::TooManyRecipients);
    }
    dispatch(adapter, message, unique(to), 1).await
}

/// Deduplicate once across the page, then retry only explicit transient
/// rejections. This is opt-in. Internal SMS sends use [send] instead.
pub async fn deliver<M>(adapter: &dyn Adapter<M>, message: &M, to: &[String]) -> Result<Response, Error> {
    dispatch(adapter, message, unique(to), 5).await
}

async fn dispatch<M>(
    adapter: &dyn Adapter<M>,
    message: &M,
    to: Vec<String>,
    attempts: usize,
) -> Result<Response, Error> {
    let mut results = Vec::with_capacity(to.len());
    let limit = adapter.max_messages_per_request();
    if limit == 0 {
        return Err(Error::Configuration);
    }
    for batch in to.chunks(limit) {
        let mut statuses = vec![Status::Unconfirmed("Missing provider result"); batch.len()];
        let mut pending: Vec<_> = (0..batch.len()).collect();
        for attempt in 0..attempts {
            let recipients: Vec<_> = pending.iter().map(|&i| batch[i].clone()).collect();
            let replies = match adapter.process(message, &recipients).await {
                Ok(replies) => replies,
                Err(error) if results.is_empty() && attempt == 0 => return Err(error),
                // Preserve previous successes if a later request cannot be built.
                Err(_) => vec![Status::Failure(Failure::rejected("Invalid request", "")); pending.len()],
            };
            let mut retry = Vec::new();
            for (position, index) in pending.into_iter().enumerate() {
                let status = replies.get(position).copied().unwrap_or(Status::Unconfirmed("Missing provider result"));
                statuses[index] = status;
                if matches!(status, Status::Failure(f) if f.retryable && !f.permanent) {
                    retry.push(index);
                }
            }
            pending = retry;
            if pending.is_empty() || attempt + 1 == attempts {
                break;
            }
            let jitter = rand::random_range(0..=100_u64);
            utopia_async::sleep(Duration::from_millis((1000 + jitter) << attempt)).await;
        }
        results.extend(batch.iter().cloned().zip(statuses).map(|(recipient, status)| Delivery { recipient, status }));
    }
    Ok(Response { channel: adapter.channel(), results })
}
