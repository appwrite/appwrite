//! Vonage Messages API SMS delivery.
use super::*;

pub struct VonageMessagesConfig {
    pub key: String,
    pub secret: String,
    pub from: Option<String>,
}

pub type VonageMessages = HttpSms<VonageMessagesConfig>;

impl VonageMessages {
    pub fn new(config: VonageMessagesConfig) -> Result<Self, Error> {
        Ok(Self { config, client: api::client() })
    }
}

impl Vendor for VonageMessagesConfig {
    fn name(&self) -> &'static str {
        "VonageMessages"
    }
    fn limit(&self) -> usize {
        1
    }
    fn request<'a>(&self, client: &'a Client, message: &Sms, to: &[String]) -> Result<RequestBuilder<'a>, Error> {
        let Self { key, secret, from } = self;
        let text = message.content.as_str();
        let fallback = message.from.as_deref();
        let first = to.first().ok_or(Error::EmptyMessage)?;
        // The Messages API takes E.164 numbers without the leading '+'.
        let mut body = json!({
            "message_type": "text",
            "channel": "sms",
            "to": first.trim_start_matches('+'),
            "text": text,
        });
        if let Some(sender) = from.as_deref().or(fallback) {
            body["from"] = json!(sender.trim_start_matches('+'));
        }
        api::json(
            client
                .post("https://api.nexmo.com/v1/messages")
                .header("authorization", basic(key, secret)),
            &body,
        )
    }
    fn classify(&self, status: u16, body: &Value) -> Status {
        if (200..300).contains(&status) {
            return Status::Success;
        }
        let reason = "Unknown error";
        let detail = body["detail"].as_str().or_else(|| body["title"].as_str()).unwrap_or("Unknown error");
        Status::Failure(Failure::rejected(reason, detail))
    }
}
