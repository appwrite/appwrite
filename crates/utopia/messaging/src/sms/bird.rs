//! Bird SMS delivery.
use super::*;

pub struct BirdConfig {
    pub key: String,
    pub from: Option<String>,
    pub category: Category,
}

pub type Bird = HttpSms<BirdConfig>;

impl Bird {
    pub fn new(config: BirdConfig) -> Result<Self, Error> {
        bird_region(&config.key)?;
        Ok(Self { config, client: api::client() })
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

impl Vendor for BirdConfig {
    fn name(&self) -> &'static str {
        "Bird"
    }
    fn limit(&self) -> usize {
        100
    }
    fn request<'a>(&self, client: &'a Client, message: &Sms, to: &[String]) -> Result<RequestBuilder<'a>, Error> {
        let Self { key, from, category } = self;
        let text = message.content.as_str();
        let fallback = message.from.as_deref();
        let first = to.first().ok_or(Error::EmptyMessage)?;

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
    fn classify(&self, status: u16, body: &Value) -> Status {
        let ok = (200..300).contains(&status);
        if ok {
            return Status::Success;
        }
        let reason = "Unknown error.";
        let detail = &body["error"];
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
        Status::Failure(failure)
    }
}
