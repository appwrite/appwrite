//! SMS providers configured by the messaging worker.
mod geo;
pub use geo::{GeoSms, calling_code};

use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::STANDARD};
use php_std::encoding::rawurlencode;
use serde::Serialize;
use serde_json::{Value, json};
use utopia_client::{Client, RequestBuilder};

use crate::{Adapter, Channel, Error, Failure, Sms, Status, api};

/// Bird content classification.
#[derive(Clone, Copy, Default)]
pub enum Category {
    #[default]
    Transactional,
    Marketing,
    Authentication,
    Service,
}

impl Category {
    fn value(self) -> &'static str {
        match self {
            Self::Transactional => "transactional",
            Self::Marketing => "marketing",
            Self::Authentication => "authentication",
            Self::Service => "service",
        }
    }
}

/// Credentials stay with the adapter. A configured sender takes precedence
/// over the message sender. The mock endpoint must be explicitly supplied.
pub enum Provider {
    Twilio { account_sid: String, auth_token: String, from: Option<String>, service_sid: Option<String> },
    Telnyx { key: String, from: Option<String> },
    Vonage { key: String, secret: String, from: Option<String> },
    TextMagic { username: String, key: String, from: Option<String> },
    Telesign { customer_id: String, key: String },
    Inforu { sender_id: String, token: String },
    Fast2Sms { key: String, dlt: Option<Dlt> },
    Msg91 { sender_id: String, auth_key: String, template_id: String },
    Bird { key: String, from: Option<String>, category: Category },
    Mock { endpoint: String, user: String, secret: String },
}

pub struct Dlt {
    pub sender_id: String,
    pub message_id: String,
}

mod twilio;
pub use twilio::{Twilio, TwilioConfig};
fn basic(user: &str, key: &str) -> String {
    format!("Basic {}", STANDARD.encode(format!("{user}:{key}")))
}

fn form<'a>(request: RequestBuilder<'a>, fields: &[(&str, Option<&str>)]) -> RequestBuilder<'a> {
    let body = fields
        .iter()
        .filter_map(|(name, value)| value.map(|s| format!("{name}={}", rawurlencode(s.as_bytes()))))
        .collect::<Vec<_>>()
        .join("&");
    request.header("content-type", "application/x-www-form-urlencoded").body(body)
}

trait Vendor: Send + Sync {
    fn name(&self) -> &'static str;
    fn limit(&self) -> usize;
    fn request<'a>(&self, client: &'a Client, message: &Sms, to: &[String]) -> Result<RequestBuilder<'a>, Error>;
    fn classify(&self, status: u16, body: &Value) -> Status;
}

/// Shared HTTP delivery for the typed SMS adapters.
pub struct HttpSms<C> {
    config: C,
    client: Client,
}
impl<C> HttpSms<C> {
    pub fn with_client(mut self, client: Client) -> Self {
        self.client = client;
        self
    }
}
#[async_trait]
impl<C: Vendor> Adapter<Sms> for HttpSms<C> {
    fn name(&self) -> &'static str {
        self.config.name()
    }
    fn channel(&self) -> Channel {
        Channel::Sms
    }
    fn max_messages_per_request(&self) -> usize {
        self.config.limit()
    }
    async fn process(&self, message: &Sms, to: &[String]) -> Result<Vec<Status>, Error> {
        if to.is_empty() {
            return Err(Error::EmptyMessage);
        }
        if to.len() > self.config.limit() {
            return Err(Error::TooManyRecipients);
        }
        let request = self
            .config
            .request(&self.client, message, to)?
            .header("user-agent", format!("Appwrite {} Message Sender", self.name()))
            .build()
            .map_err(|_| Error::Request)?;
        let result = match self.client.send(request).await {
            Ok(reply) if reply.status().is_server_error() => Status::Unconfirmed("SMS delivery unconfirmed"),
            Ok(reply) => {
                self.config.classify(reply.status().as_u16(), &serde_json::from_slice(reply.body()).unwrap_or_default())
            }
            Err(_) => Status::Unconfirmed("Unknown error"),
        };
        Ok(vec![result; to.len()])
    }
}
trait Builtin: Adapter<Sms> {
    fn set_client(&mut self, client: Client);
}
impl<C: Vendor> Builtin for HttpSms<C> {
    fn set_client(&mut self, client: Client) {
        self.client = client;
    }
}

/// Compatibility entry point for callers selecting providers at runtime.
pub struct Sender(Box<dyn Builtin>);
impl Sender {
    pub fn new(provider: Provider) -> Result<Self, Error> {
        match provider {
            Provider::Twilio { account_sid, auth_token, from, service_sid } => {
                Ok(Self(Box::new(Twilio::new(TwilioConfig { account_sid, auth_token, from, service_sid })?)))
            }
            provider => {
                if let Provider::Bird { key, .. } = &provider {
                    bird_region(key)?;
                }
                let client = if matches!(provider, Provider::Mock { .. }) {
                    Client::new().with_follow_redirects(false)
                } else {
                    api::client()
                };
                Ok(Self(Box::new(HttpSms { config: provider, client })))
            }
        }
    }
    pub fn with_client(mut self, client: Client) -> Self {
        self.0.set_client(client);
        self
    }
}
#[async_trait]
impl Adapter<Sms> for Sender {
    fn name(&self) -> &'static str {
        self.0.name()
    }
    fn channel(&self) -> Channel {
        Channel::Sms
    }
    fn max_messages_per_request(&self) -> usize {
        self.0.max_messages_per_request()
    }
    async fn process(&self, message: &Sms, to: &[String]) -> Result<Vec<Status>, Error> {
        self.0.process(message, to).await
    }
}
fn bird_region(key: &str) -> Result<&str, Error> {
    key.strip_prefix("bk_")
        .and_then(|s| s.split_once('_'))
        .map(|(region, _)| region)
        .filter(|r| {
            r.len() > 2
                && r.as_bytes()[..2].iter().all(u8::is_ascii_lowercase)
                && r.as_bytes()[2..].iter().all(u8::is_ascii_digit)
        })
        .ok_or(Error::Configuration)
}

fn tracking(value: &Value) -> Result<&str, Error> {
    value
        .as_str()
        .filter(|s| (1..=80).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c)))
        .ok_or(Error::Metadata)
}

impl Vendor for Provider {
    fn request<'a>(&self, client: &'a Client, message: &Sms, to: &[String]) -> Result<RequestBuilder<'a>, Error> {
        let text = message.content.as_str();
        let fallback = message.from.as_deref();
        let first = to.first().ok_or(Error::EmptyMessage)?;
        match self {
            Provider::Telnyx { key, from } => api::json(
                client.post("https://api.telnyx.com/v2/messages").header("authorization", format!("Bearer {key}")),
                &json!({"text":text,"from":from.as_deref().or(fallback),"to":first}),
            ),
            Provider::Vonage { key, secret, from } => Ok(form(
                client.post("https://rest.nexmo.com/sms/json"),
                &[
                    ("text", Some(text)),
                    ("from", from.as_deref().or(fallback)),
                    ("to", Some(first.trim_start_matches('+'))),
                    ("api_key", Some(key)),
                    ("api_secret", Some(secret)),
                ],
            )),
            Provider::TextMagic { username, key, from } => {
                let numbers = to.iter().map(|n| n.trim_start_matches('+')).collect::<Vec<_>>().join(",");
                Ok(form(
                    client
                        .post("https://rest.textmagic.com/api/v2/messages")
                        .header("x-tm-username", username.as_str())
                        .header("x-tm-key", key.as_str()),
                    &[
                        ("text", Some(text)),
                        ("from", Some(from.as_deref().or(fallback).unwrap_or_default().trim_start_matches('+'))),
                        ("phones", Some(&numbers)),
                    ],
                ))
            }
            Provider::Telesign { customer_id, key } => {
                let recipients = to
                    .iter()
                    .map(|n| format!("{n}:{}", php_std::system::uniqid("", false)))
                    .collect::<Vec<_>>()
                    .join(",");
                Ok(form(
                    client
                        .post("https://rest-ww.telesign.com/v1/verify/bulk_sms")
                        .header("authorization", basic(customer_id, key)),
                    &[("template", Some(text)), ("recipients", Some(&recipients))],
                ))
            }
            Provider::Inforu { sender_id, token } => {
                let recipients: Vec<_> = to.iter().map(|n| json!({"Phone":n.trim_start_matches('+')})).collect();
                let mut body = json!({"Data":{"Message":text,"Recipients":null,"Settings":{"Sender":sender_id}}});
                body["Data"]["Recipients"] = Value::Array(recipients);
                api::json(
                    client
                        .post("https://capi.inforu.co.il/api/v2/SMS/SendSms")
                        .header("authorization", format!("Basic {token}")),
                    &body,
                )
            }
            Provider::Fast2Sms { key, dlt } => {
                let numbers = to
                    .iter()
                    .map(|n| {
                        let digits: String = n.chars().filter(char::is_ascii_digit).collect();
                        digits.chars().skip(calling_code(n).map_or(0, str::len)).collect::<String>()
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                let body = if let Some(dlt) = dlt {
                    json!({"numbers":numbers,"flash":0,"route":"dlt","sender_id":dlt.sender_id,"message":dlt.message_id,"variables_values":text})
                } else {
                    json!({"numbers":numbers,"flash":0,"route":"q","message":text})
                };
                api::json(
                    client.post("https://www.fast2sms.com/dev/bulkV2").header("authorization", key.as_str()),
                    &body,
                )
            }
            Provider::Msg91 { sender_id, auth_key, template_id } => {
                #[derive(Serialize)]
                struct Recipient<'a> {
                    mobiles: &'a str,
                    content: &'a str,
                    otp: &'a str,
                }
                #[derive(Serialize)]
                struct Flow<'a> {
                    sender: &'a str,
                    template_id: &'a str,
                    recipients: Vec<Recipient<'a>>,
                    #[serde(flatten)]
                    metadata: serde_json::Map<String, Value>,
                }
                let mut metadata = serde_json::Map::new();
                for (key, value) in &message.metadata {
                    match key.as_str() {
                        "clientId" => {
                            value.as_str().ok_or(Error::Metadata)?;
                        }
                        "CRQID" | "UUID" => {
                            tracking(value)?;
                        }
                        _ => continue,
                    }
                    metadata.insert(key.clone(), value.clone());
                }
                let recipients = to
                    .iter()
                    .map(|number| Recipient { mobiles: number.trim_start_matches('+'), content: text, otp: text })
                    .collect();
                let body = Flow { sender: sender_id, template_id, recipients, metadata };
                api::json(client.post("https://api.msg91.com/api/v5/flow/").header("authkey", auth_key.as_str()), &body)
            }
            Provider::Bird { key, from, category } => {
                let region = bird_region(key)?;
                #[derive(Serialize)]
                struct Payload<'a> {
                    to: String,
                    from: Option<&'a str>,
                    text: &'a str,
                    category: &'static str,
                    #[serde(skip_serializing_if = "serde_json::Map::is_empty")]
                    metadata: &'a serde_json::Map<String, Value>,
                }
                #[derive(Serialize)]
                struct Batch<'a> {
                    messages: Vec<Payload<'a>>,
                }
                let payload = |number: &str| Payload {
                    to: format!("+{}", number.trim_start_matches('+')),
                    from: from.as_deref().or(fallback),
                    text,
                    category: category.value(),
                    metadata: &message.metadata,
                };
                let request = |path: &str| {
                    client
                        .post(format!("https://{region}.platform.bird.com/v1/sms/{path}"))
                        .header("authorization", format!("Bearer {key}"))
                };
                if to.len() == 1 {
                    api::json(request("messages"), &payload(first))
                } else {
                    let messages = to.iter().map(|n| payload(n)).collect();
                    api::json(request("batches"), &Batch { messages })
                }
            }
            Provider::Mock { endpoint, user, secret } => api::json(
                client.post(endpoint.as_str()).header("x-username", user.as_str()).header("x-key", secret.as_str()),
                &json!({"message":text,"from":fallback,"to":to.join(",")}),
            ),
            _ => unreachable!("already converted to typed adapter"),
        }
    }
    fn classify(&self, status: u16, body: &Value) -> Status {
        let ok = (200..300).contains(&status);
        let vonage_status = || {
            let code = &body["messages"][0]["status"];
            code.as_i64().or_else(|| code.as_str()?.parse::<i64>().ok())
        };
        let accepted = match self {
            Provider::Vonage { .. } => vonage_status() == Some(0),
            Provider::Inforu { .. } => status == 200 && body["StatusId"] == 1,
            Provider::Fast2Sms { .. } => status == 200 && body["return"] == true,
            Provider::Telesign { .. } | Provider::Msg91 { .. } | Provider::Mock { .. } => status == 200,
            _ => ok,
        };
        if accepted {
            return Status::Success;
        }
        let detail = match self {
            Provider::TextMagic { .. } => &body["message"],
            Provider::Fast2Sms { .. } if body["message"].is_null() => &body["status_code"],
            Provider::Fast2Sms { .. } => &body["message"],
            Provider::Vonage { .. } => &body["messages"][0]["error-text"],
            Provider::Telesign { .. } => &body["errors"][0]["description"],
            Provider::Inforu { .. } => &body["StatusDescription"],
            Provider::Bird { .. } => &body["error"],
            _ => &Value::Null,
        };
        let rejected = match self {
            Provider::Vonage { .. } => vonage_status().is_some_and(|s| s != 0),
            Provider::Inforu { .. } => body["StatusId"].as_i64().is_some_and(|s| s != 1),
            Provider::Fast2Sms { .. } => body["return"] == false,
            _ => false,
        };
        if ok && !rejected {
            return Status::Unconfirmed("Unknown error");
        }
        // Never retain an arbitrary response, including structured error details.
        let reason = match self {
            Provider::Telnyx { .. } | Provider::Bird { .. } => "Unknown error.",
            Provider::Mock { .. } => "Unknown Error.",
            _ => "Unknown error",
        };
        // Bird may echo arbitrary metadata. Match only fields PHP uses in describe().
        if matches!(self, Provider::Bird { .. }) {
            let mut failure = Failure::rejected(reason, "");
            let mut check = |field: &Value| {
                if field.is_string() || field.is_number() {
                    failure.retryable |= Failure::rejected(reason, &field.to_string()).retryable;
                }
            };
            check(&detail["code"]);
            check(&detail["message"]);
            if let Some(details) = detail["details"].as_array() {
                for item in details {
                    if !item["param"].is_null() && !item["message"].is_null() {
                        check(&item["param"]);
                        check(&item["message"]);
                    }
                }
            }
            return Status::Failure(failure);
        }
        Status::Failure(Failure::rejected(reason, &detail.to_string()))
    }
    fn name(&self) -> &'static str {
        match self {
            Provider::Telnyx { .. } => "Telnyx",
            Provider::Vonage { .. } => "Vonage",
            Provider::TextMagic { .. } => "Textmagic",
            Provider::Telesign { .. } => "Telesign",
            Provider::Inforu { .. } => "Inforu",
            Provider::Fast2Sms { .. } => "Fast2SMS",
            Provider::Msg91 { .. } => "Msg91",
            Provider::Bird { .. } => "Bird",
            Provider::Mock { .. } => "Mock",
            _ => unreachable!("already converted to typed adapter"),
        }
    }
    fn limit(&self) -> usize {
        match self {
            Provider::Telnyx { .. } => 1,
            Provider::Vonage { .. } => 1,
            Provider::TextMagic { .. } => 1000,
            Provider::Telesign { .. } => 1000,
            Provider::Inforu { .. } => 100,
            Provider::Fast2Sms { .. } => 1000,
            Provider::Msg91 { .. } => 100,
            Provider::Bird { .. } => 100,
            Provider::Mock { .. } => 1000,
            _ => unreachable!("already converted to typed adapter"),
        }
    }
}
