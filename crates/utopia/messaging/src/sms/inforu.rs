//! Inforu SMS delivery.
use super::*;

pub struct InforuConfig {
    pub sender_id: String,
    pub token: String,
}

pub type Inforu = HttpSms<InforuConfig>;

impl Inforu {
    pub fn new(config: InforuConfig) -> Result<Self, Error> {
        Ok(Self { config, client: api::client() })
    }
}

impl Vendor for InforuConfig {
    fn name(&self) -> &'static str {
        "Inforu"
    }
    fn limit(&self) -> usize {
        100
    }
    fn request<'a>(&self, client: &'a Client, message: &Sms, to: &[String]) -> Result<RequestBuilder<'a>, Error> {
        let Self { sender_id, token } = self;
        let text = message.content.as_str();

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
    fn classify(&self, status: u16, body: &Value) -> Status {
        let ok = (200..300).contains(&status);
        if status == 200 && body["StatusId"] == 1 {
            return Status::Success;
        }
        if ok && body["StatusId"].as_i64().is_none_or(|s| s == 1) {
            return Status::Unconfirmed("Unknown error");
        }
        let reason = "Unknown error";
        let detail = &body["StatusDescription"];
        Status::Failure(Failure::rejected(reason, &detail.to_string()))
    }
}
