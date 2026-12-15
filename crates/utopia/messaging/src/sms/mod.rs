//! SMS providers configured by the messaging worker.
mod geo;
pub use geo::{GeoSms, calling_code};

use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::STANDARD};
use php_std::encoding::rawurlencode;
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

pub struct Sender {
    provider: Provider,
    client: Client,
}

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

impl Sender {
    pub fn new(provider: Provider) -> Result<Self, Error> {
        if let Provider::Bird { key, .. } = &provider {
            bird_region(key)?;
        }
        let client = if matches!(provider, Provider::Mock { .. }) {
            Client::new().with_follow_redirects(false)
        } else {
            api::client()
        };
        Ok(Self { provider, client })
    }

    pub fn with_client(mut self, client: Client) -> Self {
        self.client = client;
        self
    }

    fn request(&self, message: &Sms, to: &[String]) -> Result<RequestBuilder<'_>, Error> {
        let client = &self.client;
        let text = message.content.as_str();
        let fallback = message.from.as_deref();
        let first = to.first().ok_or(Error::EmptyMessage)?;
        match &self.provider {
            Provider::Twilio { account_sid, auth_token, from, service_sid } => {
                let url = format!("https://api.twilio.com/2010-04-01/Accounts/{account_sid}/Messages.json");
                Ok(form(
                    client.post(url).header("authorization", basic(account_sid, auth_token)),
                    &[
                        ("Body", Some(text)),
                        ("From", from.as_deref().or(fallback)),
                        ("MessagingServiceSid", service_sid.as_deref()),
                        ("To", Some(first)),
                    ],
                ))
            }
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
                let recipients: Vec<_> =
                    to.iter().map(|n| json!({"mobiles":n.trim_start_matches('+'),"content":text,"otp":text})).collect();
                let mut body = json!({"sender":sender_id,"template_id":template_id});
                body["recipients"] = Value::Array(recipients);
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
                    body[key.as_str()] = value.clone();
                }
                api::json(client.post("https://api.msg91.com/api/v5/flow/").header("authkey", auth_key.as_str()), &body)
            }
            Provider::Bird { key, from, category } => {
                let region = bird_region(key)?;
                let payload = |number: &str| {
                    let mut body = json!({"to":format!("+{}",number.trim_start_matches('+')),
                        "from":from.as_deref().or(fallback),"text":text,"category":category.value()});
                    if !message.metadata.is_empty() {
                        body["metadata"] = json!(message.metadata);
                    }
                    body
                };
                let (path, body) = if to.len() == 1 {
                    ("messages", payload(first))
                } else {
                    let mut batch = json!({});
                    batch["messages"] = Value::Array(to.iter().map(|n| payload(n)).collect());
                    ("batches", batch)
                };
                api::json(
                    client
                        .post(format!("https://{region}.platform.bird.com/v1/sms/{path}"))
                        .header("authorization", format!("Bearer {key}")),
                    &body,
                )
            }
            Provider::Mock { endpoint, user, secret } => api::json(
                client.post(endpoint.as_str()).header("x-username", user.as_str()).header("x-key", secret.as_str()),
                &json!({"message":text,"from":fallback,"to":to.join(",")}),
            ),
        }
    }

    fn classify(&self, status: u16, body: &Value) -> Status {
        let ok = (200..300).contains(&status);
        let accepted = match self.provider {
            Provider::Vonage { .. } => body["messages"][0]["status"].as_i64() == Some(0),
            Provider::Inforu { .. } => status == 200 && body["StatusId"] == 1,
            Provider::Fast2Sms { .. } => status == 200 && body["return"] == true,
            Provider::Telesign { .. } | Provider::Msg91 { .. } | Provider::Mock { .. } => status == 200,
            _ => ok,
        };
        if accepted {
            return Status::Success;
        }
        let detail = match self.provider {
            Provider::Twilio { .. } | Provider::TextMagic { .. } | Provider::Fast2Sms { .. } => &body["message"],
            Provider::Vonage { .. } => &body["messages"][0]["error-text"],
            Provider::Telesign { .. } => &body["errors"][0]["description"],
            Provider::Inforu { .. } => &body["StatusDescription"],
            Provider::Bird { .. } => &body["error"],
            _ => &Value::Null,
        };
        if ok && detail.is_null() {
            return Status::Unconfirmed("Unknown error");
        }
        // Never retain an arbitrary response, including structured error details.
        let reason = match self.provider {
            Provider::Telnyx { .. } | Provider::Bird { .. } => "Unknown error.",
            Provider::Mock { .. } => "Unknown Error.",
            _ => "Unknown error",
        };
        Status::Failure(Failure::rejected(reason, &detail.to_string()))
    }
}

#[async_trait]
impl Adapter<Sms> for Sender {
    fn name(&self) -> &'static str {
        match self.provider {
            Provider::Twilio { .. } => "Twilio",
            Provider::Telnyx { .. } => "Telnyx",
            Provider::Vonage { .. } => "Vonage",
            Provider::TextMagic { .. } => "Textmagic",
            Provider::Telesign { .. } => "Telesign",
            Provider::Inforu { .. } => "Inforu",
            Provider::Fast2Sms { .. } => "Fast2SMS",
            Provider::Msg91 { .. } => "Msg91",
            Provider::Bird { .. } => "Bird",
            Provider::Mock { .. } => "Mock",
        }
    }
    fn channel(&self) -> Channel {
        Channel::Sms
    }
    fn max_messages_per_request(&self) -> usize {
        match self.provider {
            Provider::Twilio { .. } | Provider::Telnyx { .. } | Provider::Vonage { .. } => 1,
            Provider::Bird { .. } | Provider::Msg91 { .. } | Provider::Inforu { .. } => 100,
            _ => 1000,
        }
    }
    async fn process(&self, message: &Sms, to: &[String]) -> Result<Vec<Status>, Error> {
        if to.len() > self.max_messages_per_request() {
            return Err(Error::TooManyRecipients);
        }
        let request = self
            .request(message, to)?
            .header("user-agent", format!("Appwrite {} Message Sender", self.name()))
            .build()
            .map_err(|_| Error::Request)?;
        let result = match self.client.send(request).await {
            Ok(response) => {
                self.classify(response.status().as_u16(), &serde_json::from_slice(response.body()).unwrap_or_default())
            }
            Err(_) => Status::Unconfirmed("Unknown error"),
        };
        Ok(vec![result; to.len()])
    }
}
