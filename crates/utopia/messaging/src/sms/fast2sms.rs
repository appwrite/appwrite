//! Fast2SMS SMS delivery.
use super::*;

pub struct Fast2SmsConfig {
    pub key: String,
    pub dlt: Option<Dlt>,
}

pub type Fast2Sms = HttpSms<Fast2SmsConfig>;

impl Fast2Sms {
    pub fn new(config: Fast2SmsConfig) -> Result<Self, Error> {
        Ok(Self { config, client: api::client() })
    }
}

impl Vendor for Fast2SmsConfig {
    fn name(&self) -> &'static str {
        "Fast2SMS"
    }
    fn limit(&self) -> usize {
        1000
    }
    fn request<'a>(&self, client: &'a Client, message: &Sms, to: &[String]) -> Result<RequestBuilder<'a>, Error> {
        let Self { key, dlt } = self;
        let text = message.content.as_str();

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
        api::json(client.post("https://www.fast2sms.com/dev/bulkV2").header("authorization", key.as_str()), &body)
    }
    fn classify(&self, status: u16, body: &Value) -> Status {
        let ok = (200..300).contains(&status);
        if status == 200 && body["return"] == true {
            return Status::Success;
        }
        if ok && body["return"] != false {
            return Status::Unconfirmed("Unknown error");
        }
        let reason = "Unknown error";
        let detail = if body["message"].is_null() { &body["status_code"] } else { &body["message"] };
        Status::Failure(Failure::rejected(reason, &detail.to_string()))
    }
}
