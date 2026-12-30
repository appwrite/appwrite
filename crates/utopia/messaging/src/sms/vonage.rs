//! Vonage SMS delivery.
use super::*;

pub struct VonageConfig {
    pub key: String,
    pub secret: String,
    pub from: Option<String>,
}

pub type Vonage = HttpSms<VonageConfig>;

impl Vonage {
    pub fn new(config: VonageConfig) -> Result<Self, Error> {
        Ok(Self { config, client: api::client() })
    }
}

impl Vendor for VonageConfig {
    fn name(&self) -> &'static str {
        "Vonage"
    }
    fn limit(&self) -> usize {
        1
    }
    fn request<'a>(&self, client: &'a Client, message: &Sms, to: &[String]) -> Result<RequestBuilder<'a>, Error> {
        let Self { key, secret, from } = self;
        let text = message.content.as_str();
        let fallback = message.from.as_deref();
        let first = to.first().ok_or(Error::EmptyMessage)?;
        Ok(form(
            client.post("https://rest.nexmo.com/sms/json"),
            &[
                ("text", Some(text)),
                ("from", from.as_deref().or(fallback)),
                ("to", Some(first.trim_start_matches('+'))),
                ("api_key", Some(key)),
                ("api_secret", Some(secret)),
            ],
        ))
    }
    fn classify(&self, status: u16, body: &Value) -> Status {
        let value = &body["messages"][0]["status"];
        let code = value.as_i64().or_else(|| value.as_str()?.parse::<i64>().ok());
        let ok = (200..300).contains(&status);
        if code == Some(0) {
            return Status::Success;
        }
        if ok && code.is_none() {
            return Status::Unconfirmed("Unknown error");
        }
        let reason = "Unknown error";
        let detail = &body["messages"][0]["error-text"];
        Status::Failure(Failure::rejected(reason, &detail.to_string()))
    }
}
