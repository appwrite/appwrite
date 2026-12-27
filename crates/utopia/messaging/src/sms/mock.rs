//! Mock SMS delivery.
use super::*;

pub struct MockConfig {
    pub endpoint: String,
    pub user: String,
    pub secret: String,
}

pub type Mock = HttpSms<MockConfig>;

impl Mock {
    pub fn new(config: MockConfig) -> Result<Self, Error> {
        Ok(Self { config, client: Client::new().with_follow_redirects(false) })
    }
}

impl Vendor for MockConfig {
    fn name(&self) -> &'static str {
        "Mock"
    }
    fn limit(&self) -> usize {
        1000
    }
    fn request<'a>(&self, client: &'a Client, message: &Sms, to: &[String]) -> Result<RequestBuilder<'a>, Error> {
        let Self { endpoint, user, secret } = self;
        let text = message.content.as_str();
        let fallback = message.from.as_deref();
        api::json(
            client.post(endpoint.as_str()).header("x-username", user.as_str()).header("x-key", secret.as_str()),
            &json!({"message":text,"from":fallback,"to":to.join(",")}),
        )
    }
    fn classify(&self, status: u16, _: &Value) -> Status {
        let ok = (200..300).contains(&status);
        if status == 200 {
            return Status::Success;
        }
        if ok {
            return Status::Unconfirmed("Unknown error");
        }
        let reason = "Unknown Error.";
        Status::Failure(Failure::rejected(reason, ""))
    }
}
