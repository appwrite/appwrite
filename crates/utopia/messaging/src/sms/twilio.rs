//! Twilio SMS delivery.
use super::*;

pub struct TwilioConfig {
    pub account_sid: String,
    pub auth_token: String,
    pub from: Option<String>,
    pub service_sid: Option<String>,
}

pub type Twilio = HttpSms<TwilioConfig>;

impl Twilio {
    pub fn new(config: TwilioConfig) -> Result<Self, Error> {
        Ok(Self { config, client: api::client() })
    }
}

impl Vendor for TwilioConfig {
    fn name(&self) -> &'static str {
        "Twilio"
    }
    fn limit(&self) -> usize {
        1
    }
    fn request<'a>(&self, client: &'a Client, message: &Sms, to: &[String]) -> Result<RequestBuilder<'a>, Error> {
        let Self { account_sid, auth_token, from, service_sid } = self;
        let text = message.content.as_str();
        let fallback = message.from.as_deref();
        let first = to.first().ok_or(Error::EmptyMessage)?;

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
