//! Telesign SMS delivery.
use super::*;

pub struct TelesignConfig {
    pub customer_id: String,
    pub key: String,
}

pub type Telesign = HttpSms<TelesignConfig>;

impl Telesign {
    pub fn new(config: TelesignConfig) -> Result<Self, Error> {
        Ok(Self { config, client: api::client() })
    }
}

impl Vendor for TelesignConfig {
    fn name(&self) -> &'static str {
        "Telesign"
    }
    fn limit(&self) -> usize {
        1000
    }
    fn request<'a>(&self, client: &'a Client, message: &Sms, to: &[String]) -> Result<RequestBuilder<'a>, Error> {
        let Self { customer_id, key } = self;
        let text = message.content.as_str();

        let recipients =
            to.iter().map(|n| format!("{n}:{}", php_std::system::uniqid("", false))).collect::<Vec<_>>().join(",");
        Ok(form(
            client
                .post("https://rest-ww.telesign.com/v1/verify/bulk_sms")
                .header("authorization", basic(customer_id, key)),
            &[("template", Some(text)), ("recipients", Some(&recipients))],
        ))
    }
    fn classify(&self, status: u16, body: &Value) -> Status {
        let ok = (200..300).contains(&status);
        if status == 200 {
            return Status::Success;
        }
        if ok {
            return Status::Unconfirmed("Unknown error");
        }
        let reason = "Unknown error";
        let detail = &body["errors"][0]["description"];
        Status::Failure(Failure::rejected(reason, &detail.to_string()))
    }
}
