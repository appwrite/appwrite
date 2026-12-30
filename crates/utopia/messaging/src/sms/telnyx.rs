//! Telnyx SMS delivery.
use super::*;

pub struct TelnyxConfig {
    pub key: String,
    pub from: Option<String>,
}

pub type Telnyx = HttpSms<TelnyxConfig>;

impl Telnyx {
    pub fn new(config: TelnyxConfig) -> Result<Self, Error> {
        Ok(Self { config, client: api::client() })
    }
}

impl Vendor for TelnyxConfig {
    fn name(&self) -> &'static str {
        "Telnyx"
    }
    fn limit(&self) -> usize {
        1
    }
    fn request<'a>(&self, client: &'a Client, message: &Sms, to: &[String]) -> Result<RequestBuilder<'a>, Error> {
        let Self { key, from } = self;
        let text = message.content.as_str();
        let fallback = message.from.as_deref();
        let first = to.first().ok_or(Error::EmptyMessage)?;
        api::json(
            client.post("https://api.telnyx.com/v2/messages").header("authorization", format!("Bearer {key}")),
            &json!({"text":text,"from":from.as_deref().or(fallback),"to":first}),
        )
    }
    fn classify(&self, status: u16, _: &Value) -> Status {
        let ok = (200..300).contains(&status);
        if ok {
            return Status::Success;
        }
        let reason = "Unknown error.";
        Status::Failure(Failure::rejected(reason, ""))
    }
}
