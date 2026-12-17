//! Textmagic SMS delivery.
use super::*;

pub struct TextMagicConfig {
    pub username: String,
    pub key: String,
    pub from: Option<String>,
}

pub type TextMagic = HttpSms<TextMagicConfig>;

impl TextMagic {
    pub fn new(config: TextMagicConfig) -> Result<Self, Error> {
        Ok(Self { config, client: api::client() })
    }
}

impl Vendor for TextMagicConfig {
    fn name(&self) -> &'static str {
        "Textmagic"
    }
    fn limit(&self) -> usize {
        1000
    }
    fn request<'a>(&self, client: &'a Client, message: &Sms, to: &[String]) -> Result<RequestBuilder<'a>, Error> {
        let Self { username, key, from } = self;
        let text = message.content.as_str();
        let fallback = message.from.as_deref();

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
    fn classify(&self, status: u16, body: &Value) -> Status {
        let ok = (200..300).contains(&status);
        if ok {
            return Status::Success;
        }
        let reason = "Unknown error";
        let detail = &body["message"];
        Status::Failure(Failure::rejected(reason, &detail.to_string()))
    }
}
