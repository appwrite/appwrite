//! Msg91 SMS delivery.
use super::*;

pub struct Msg91Config {
    pub sender_id: String,
    pub auth_key: String,
    pub template_id: String,
}

pub type Msg91 = HttpSms<Msg91Config>;

impl Msg91 {
    pub fn new(config: Msg91Config) -> Result<Self, Error> {
        Ok(Self { config, client: api::client() })
    }
}
impl Vendor for Msg91Config {
    fn name(&self) -> &'static str {
        "Msg91"
    }
    fn limit(&self) -> usize {
        100
    }
    fn request<'a>(&self, client: &'a Client, message: &Sms, to: &[String]) -> Result<RequestBuilder<'a>, Error> {
        let Self { sender_id, auth_key, template_id } = self;
        let text = message.content.as_str();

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
    fn classify(&self, status: u16, _: &Value) -> Status {
        let ok = (200..300).contains(&status);
        if status == 200 {
            return Status::Success;
        }
        if ok {
            return Status::Unconfirmed("Unknown error");
        }
        let reason = "Unknown error";
        Status::Failure(Failure::rejected(reason, ""))
    }
}
