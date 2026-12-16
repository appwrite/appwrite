//! APNS and FCM single-device requests, with at most 25 requests in flight.
//! Retry only proven non-sends and transient refusals. A lost reply is unconfirmed.
mod payload;
#[doc(hidden)]
pub mod sign;

use crate::{Adapter, Channel, Error, Failure, Push, Status, api};
use async_trait::async_trait;
use futures_util::{StreamExt, stream};
use php_std::{datetime::time, encoding::rawurlencode};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use utopia_async::sync::Mutex;

struct Token {
    bearer: Arc<str>,
    refresh_at: i64,
}

impl Token {
    fn new(value: &str, now: i64, lifetime: i64) -> Self {
        Self { bearer: format!("Bearer {value}").into(), refresh_at: now + lifetime.clamp(0, 3600) - 60 }
    }
}

#[derive(Deserialize)]
struct AccessToken {
    access_token: String,
    expires_in: Option<i64>,
}

use utopia_client::{Bytes, Client, HyperAdapter, PublicInternet, Request, SendError};

const TOKEN_URL: &str = "https://www.googleapis.com/oauth2/v4/token";

fn push_client() -> Client {
    Client::with_adapter(HyperAdapter::http2())
        .with_destinations(Arc::new(PublicInternet::new()))
        .with_timeout(Duration::from_secs(30))
        .with_connect_timeout(Duration::from_secs(10))
        .with_follow_redirects(false)
        .with_connection_reuse(true)
}

fn authorized(builder: utopia_client::RequestBuilder<'_>, bearer: &str) -> Result<Request<Bytes>, Error> {
    let mut request = builder.header("authorization", bearer).build().map_err(|_| Error::Request)?;
    request.headers_mut().get_mut("authorization").ok_or(Error::Request)?.set_sensitive(true);
    Ok(request)
}

pub struct Apns {
    token: Mutex<Option<Token>>,
    key: String,
    key_id: String,
    team: String,
    bundle: String,
    sandbox: bool,
    client: Client,
}

impl Apns {
    pub fn new(key: String, key_id: String, team: String, bundle: String, sandbox: bool) -> Self {
        let client = push_client();
        Self { key, key_id, team, bundle, sandbox, client, token: Mutex::default() }
    }

    pub fn with_client(mut self, client: Client) -> Self {
        self.client = client;
        self
    }

    fn request(&self, message: &Push, body: Bytes, token: &str, authorization: &str) -> Result<Request<Bytes>, Error> {
        let host = if self.sandbox { "api.development.push.apple.com" } else { "api.push.apple.com" };
        let url = format!("https://{host}/3/device/{}", rawurlencode(token.as_bytes()));
        let background = payload::background(message);
        let mut request = self
            .client
            .post(url)
            .header("content-type", "application/json")
            .header("accept", "application/json")
            .body(body)
            .header("user-agent", "Appwrite APNS Message Sender")
            .header("apns-topic", self.bundle.as_str())
            .header("apns-push-type", if background { "background" } else { "alert" });
        if let Some(priority) = if background { Some("5") } else { message.priority.map(payload::priority) } {
            request = request.header("apns-priority", priority);
        }
        if let Some(tag) = message.tag.as_deref().filter(|s| s.len() <= 64) {
            request = request.header("apns-collapse-id", tag);
        }
        authorized(request, authorization)
    }
}

fn apple_error(body: &Value) -> Status {
    match body["reason"].as_str() {
        Some("ExpiredToken" | "BadDeviceToken" | "Unregistered") => Status::Expired,
        Some(reason) => Status::Failure(Failure::rejected("APNS rejected message", reason)),
        None => Status::Failure(Failure::rejected("Unknown error", "")),
    }
}

fn google_error(body: &Value) -> Status {
    let error = &body["error"];
    if matches!(error["status"].as_str(), Some("UNREGISTERED" | "NOT_FOUND")) {
        return Status::Expired;
    }
    Status::Failure(Failure::rejected("FCM request failed", error["message"].as_str().unwrap_or_default()))
}

enum Provider {
    Apple,
    Google,
}

fn retryable(description: &'static str) -> Status {
    Status::Failure(Failure { retryable: true, ..Failure::rejected(description, "") })
}

struct Batch {
    statuses: Vec<Status>,
    token_refusals: Vec<usize>,
}

trait PushSender: Sync {
    fn submit(&self, message: &Push, to: &[String]) -> impl Future<Output = Result<Batch, Error>> + Send;

    // One refresh per batch. Only explicit provider-token refusals prove the
    // corresponding devices were not reached. Keep every other outcome in place.
    async fn refresh_once(&self, message: &Push, to: &[String]) -> Result<Vec<Status>, Error> {
        let Batch { mut statuses, token_refusals } = self.submit(message, to).await?;
        if !token_refusals.is_empty() {
            let refused: Vec<_> = token_refusals.iter().map(|&i| to[i].clone()).collect();
            // A local signing or request error on refresh cannot undo prior deliveries.
            if let Ok(retry) = self.submit(message, &refused).await {
                for (index, status) in token_refusals.into_iter().zip(retry.statuses) {
                    statuses[index] = status;
                }
            }
        }
        Ok(statuses)
    }
}

async fn multi(
    client: &Client,
    requests: Vec<Request<Bytes>>,
    provider: Provider,
    cache: &Mutex<Option<Token>>,
    used: &Arc<str>,
) -> Batch {
    let mut token_refusals = Vec::new();
    // Fill each freed slot immediately, preserving input order in the report.
    let mut statuses = vec![Status::Unconfirmed("Push delivery unconfirmed"); requests.len()];
    let mut replies = stream::iter(
        requests
            .into_iter()
            .enumerate()
            .map(|(index, request)| async move { (index, client.send_tracked(request).await) }),
    )
    .buffer_unordered(25);
    while let Some((index, result)) = replies.next().await {
        let reply = match result {
            Ok(reply) => reply,
            Err(SendError::NotSent(_)) => {
                statuses[index] = retryable("Push request not sent");
                continue;
            }
            Err(SendError::Unconfirmed(_)) => continue,
        };
        statuses[index] = match reply.status().as_u16() {
            200 => Status::Success,
            429 | 503 => retryable("Push request refused"),
            code @ 400..=499 if code != 408 => {
                let body: Value = serde_json::from_slice(reply.body()).unwrap_or_default();
                let invalid = match provider {
                    Provider::Google => code == 401,
                    Provider::Apple => {
                        matches!(body["reason"].as_str(), Some("ExpiredProviderToken" | "InvalidProviderToken"))
                    }
                };
                if invalid {
                    token_refusals.push(index);
                    // A late refusal must not evict a newer token from another send.
                    let mut slot = cache.lock().await;
                    if slot.as_ref().is_some_and(|token| Arc::ptr_eq(&token.bearer, used)) {
                        *slot = None;
                    }
                    Status::Failure(Failure::rejected("Push authorization rejected", ""))
                } else {
                    match provider {
                        Provider::Apple => apple_error(&body),
                        Provider::Google => google_error(&body),
                    }
                }
            }
            _ => continue,
        };
    }
    Batch { statuses, token_refusals }
}

#[async_trait]
impl Adapter<Push> for Apns {
    fn name(&self) -> &'static str {
        "APNS"
    }
    fn channel(&self) -> Channel {
        Channel::Push
    }
    fn max_messages_per_request(&self) -> usize {
        5000
    }
    async fn process(&self, message: &Push, to: &[String]) -> Result<Vec<Status>, Error> {
        message.validate()?;
        self.refresh_once(message, to).await
    }
}

impl PushSender for Apns {
    async fn submit(&self, message: &Push, to: &[String]) -> Result<Batch, Error> {
        let body = Bytes::from(
            php_std::json::to_vec(&payload::apple(message), php_std::json::Flags::NONE).map_err(|_| Error::Request)?,
        );
        let authorization = {
            let mut slot = self.token.lock().await;
            let now = time();
            if let Some(token) = slot.as_ref().filter(|t| t.refresh_at > now) {
                token.bearer.clone()
            } else {
                let jwt = sign::apple(&self.key, &self.key_id, &self.team, now)?;
                slot.insert(Token::new(&jwt, now, 3600)).bearer.clone()
            }
        };
        let requests = to
            .iter()
            .map(|token| self.request(message, body.clone(), token, &authorization))
            .collect::<Result<_, _>>()?;
        Ok(multi(&self.client, requests, Provider::Apple, &self.token, &authorization).await)
    }
}

pub struct Fcm {
    client: Client,
    endpoint: String,
    token: Mutex<Option<Token>>,
    key: String,
    email: String,
}

impl Fcm {
    pub fn new(service_account: &str) -> Result<Self, Error> {
        let credentials: Value = serde_json::from_str(service_account).map_err(|_| Error::Configuration)?;
        let field = |name: &str| {
            credentials[name].as_str().filter(|s| !s.is_empty()).map(str::to_owned).ok_or(Error::Configuration)
        };
        Ok(Self {
            client: push_client(),
            endpoint: format!("https://fcm.googleapis.com/v1/projects/{}/messages:send", field("project_id")?),
            token: Mutex::default(),
            key: field("private_key")?,
            email: field("client_email")?,
        })
    }

    pub fn with_client(mut self, client: Client) -> Self {
        self.client = client;
        self
    }

    async fn exchange(&self, jwt: &str) -> Result<AccessToken, Failure> {
        let body = format!("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion={jwt}");
        let failure = |reason: &str| Failure::rejected("Failed to obtain FCM access token", reason);
        let response = self
            .client
            .post(TOKEN_URL)
            .header("content-type", "application/x-www-form-urlencoded")
            .header("user-agent", "Appwrite FCM Message Sender")
            .body(body)
            .send()
            .await
            .map_err(|error| Failure { retryable: error.is_retryable(), ..failure("") })?;
        if response.status().as_u16() != 200 {
            return Err(failure(response.status().as_str()));
        }
        let token: AccessToken = serde_json::from_slice(response.body()).map_err(|_| failure(""))?;
        if token.access_token.is_empty() {
            return Err(failure(""));
        }
        Ok(token)
    }
}

impl PushSender for Fcm {
    async fn submit(&self, message: &Push, to: &[String]) -> Result<Batch, Error> {
        // Serialize refresh, never hold the token lock during device sends.
        let authorization = {
            let mut slot = self.token.lock().await;
            let now = time();
            if let Some(token) = slot.as_ref().filter(|t| t.refresh_at > now) {
                token.bearer.clone()
            } else {
                let jwt = sign::google(&self.key, &self.email, now)?;
                let access = match self.exchange(&jwt).await {
                    Ok(access) => access,
                    Err(error) => {
                        return Ok(Batch {
                            statuses: vec![Status::Failure(error); to.len()],
                            token_refusals: Vec::new(),
                        });
                    }
                };
                slot.insert(Token::new(&access.access_token, now, access.expires_in.unwrap_or(3600))).bearer.clone()
            }
        };
        let mut body = json!({"message":payload::google(message)});
        let mut requests = Vec::with_capacity(to.len());
        for token in to {
            body["message"]["token"] = json!(token);
            let builder =
                api::json(self.client.post(&self.endpoint), &body)?.header("user-agent", "Appwrite FCM Message Sender");
            requests.push(authorized(builder, &authorization)?);
        }
        Ok(multi(&self.client, requests, Provider::Google, &self.token, &authorization).await)
    }
}

#[async_trait]
impl Adapter<Push> for Fcm {
    fn name(&self) -> &'static str {
        "FCM"
    }
    fn channel(&self) -> Channel {
        Channel::Push
    }
    fn max_messages_per_request(&self) -> usize {
        5000
    }
    async fn process(&self, message: &Push, to: &[String]) -> Result<Vec<Status>, Error> {
        message.validate()?;
        self.refresh_once(message, to).await
    }
}

/// Local request catcher. Only use with a trusted test endpoint.
pub struct Mock {
    pub client: Client,
    pub endpoint: String,
}

#[async_trait]
impl Adapter<Push> for Mock {
    fn name(&self) -> &'static str {
        "Mock"
    }
    fn channel(&self) -> Channel {
        Channel::Push
    }
    fn max_messages_per_request(&self) -> usize {
        1000
    }
    async fn process(&self, message: &Push, to: &[String]) -> Result<Vec<Status>, Error> {
        message.validate()?;
        let result = api::json(self.client.post(&self.endpoint), &payload::mock(message, to))?
            .header("user-agent", "Appwrite Mock Message Sender")
            .send()
            .await;
        let status = match result {
            Ok(reply) if reply.status().as_u16() == 200 => Status::Success,
            Ok(reply) if reply.status().is_client_error() && reply.status().as_u16() != 408 => {
                Status::Failure(Failure::rejected("Unknown Error.", ""))
            }
            _ => Status::Unconfirmed("Unknown Error."),
        };
        Ok(to.iter().map(|token| if token.starts_with("expired-") { Status::Expired } else { status }).collect())
    }
}
