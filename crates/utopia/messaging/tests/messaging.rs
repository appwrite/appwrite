mod common;
use std::sync::Mutex;

use async_trait::async_trait;
use common::MockClient;
use utopia_client::Client;
use utopia_messaging::chat::{Discord, Message};
use utopia_messaging::{Adapter, Channel, Error, Failure, Push, Sms, Status, deliver, send};

#[tokio::test]
async fn discord_matches_php_query_nulls_and_escaping() {
    let mock = MockClient::new(vec![MockClient::json(204, ""), MockClient::json(429, "private")]);
    let hook = Discord::new("https://discord.com/api/webhooks/42/test")
        .unwrap()
        .with_client(Client::with_adapter(mock.clone()));
    let message =
        Message { content: "hello/é".into(), wait: Some(false), thread_id: Some("a b".into()), ..Default::default() };
    let result = hook.send(&message).await.unwrap();
    assert_eq!(result.delivered_to(), 1);
    assert_eq!(result.results[0].recipient, "42");
    let requests = mock.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.method, "POST");
    assert_eq!(request.uri, "https://discord.com/api/webhooks/42/test?wait=0&thread_id=a+b");
    assert_eq!(request.headers["user-agent"], "Appwrite Discord Message Sender");
    assert_eq!(request.headers["content-type"], "application/json");
    assert_eq!(request.headers["accept"], "application/json");
    assert_eq!(
        request.body,
        r#"{"content":"hello\/\u00e9","username":null,"avatar_url":null,"tts":null,"embeds":null,"allowed_mentions":null,"components":null,"attachments":null,"flags":null,"thread_name":null}"#
    );
    let rejected = hook.send(&message).await.unwrap();
    assert_eq!(rejected.results[0].status, Status::Failure(Failure::rejected("Bad Request.", "")));
    let lost = hook.send(&message).await.unwrap();
    assert!(matches!(lost.results[0].status, Status::Unconfirmed(_)));
    assert_eq!(mock.requests().len(), 3);
}

#[test]
fn rejects_bad_webhooks_and_empty_push() {
    for url in [
        "http://discord.com/webhooks/42",
        "https://discord.com.invalid/webhooks/42",
        "https://discord.com/webhooks/0/test",
        "https://discord.com/api",
    ] {
        assert!(matches!(Discord::new(url), Err(Error::Webhook)));
    }
    assert_eq!(Push::default().validate(), Err(Error::EmptyMessage));
    assert!(Push { data: Some(serde_json::json!({})), ..Default::default() }.validate().is_ok());
}

#[derive(Default)]
struct Script(Mutex<Vec<Vec<String>>>);

#[async_trait]
impl Adapter<Sms> for Script {
    fn name(&self) -> &'static str {
        "Script"
    }
    fn channel(&self) -> Channel {
        Channel::Sms
    }
    fn max_messages_per_request(&self) -> usize {
        4
    }
    async fn process(&self, _: &Sms, to: &[String]) -> Result<Vec<Status>, Error> {
        let mut calls = self.0.lock().unwrap();
        calls.push(to.to_vec());
        Ok(match calls.len() {
            1 => {
                vec![Status::Success, Status::Failure(Failure::rejected("Rejected", "Quota exceeded")), Status::Expired]
            }
            2 => vec![Status::Success],
            _ => vec![Status::Failure(Failure::rejected("Rejected", "invalid destination"))],
        })
    }
}

#[tokio::test]
async fn partial_batch_retries_only_explicit_transient_failures() {
    let adapter = Script::default();
    let message = Sms::default();
    let to = ["a", "b", "c", "d", "a", "e"].map(String::from);
    assert!(matches!(send(&adapter, &message, &to).await, Err(Error::TooManyRecipients)));
    let response = deliver(&adapter, &message, &to).await.unwrap();
    assert_eq!(*adapter.0.lock().unwrap(), vec![vec!["a", "b", "c", "d"], vec!["b"], vec!["e"]]);
    assert_eq!(response.delivered_to(), 2);
    assert_eq!(response.results.len(), 5);
    assert_eq!(response.results[2].status, Status::Expired);
    assert!(matches!(response.results[3].status, Status::Unconfirmed(_)));
}

#[test]
fn transient_errors_are_classified_without_retaining_provider_text() {
    for phrase in [
        "Throttled",
        "rate exceeded",
        "rate limit",
        "too many requests",
        "429",
        "quota",
        "service unavailable",
        "503",
        "timed out",
        "timeout",
        "temporarily",
    ] {
        let failure = Failure::rejected("Rejected", &format!("{phrase} private"));
        assert!(failure.retryable);
        assert!(!format!("{failure:?}").contains("private"));
    }
}

#[tokio::test]
async fn plain_chat_preserves_the_discord_request() {
    use utopia_messaging::{Chat, Webhook, chat::DiscordMessage};
    let mock = MockClient::new(vec![MockClient::json(204, ""), MockClient::json(204, "")]);
    let hook = Discord::new("https://discord.com/api/webhooks/42/test")
        .unwrap()
        .with_client(Client::with_adapter(mock.clone()));
    let chat = Chat { content: "hello/é".into() };
    let webhook: &dyn Webhook = &hook;
    webhook.post(&chat).await.unwrap();
    let message: Message = DiscordMessage { content: chat.content, ..Default::default() };
    hook.send(&message).await.unwrap();
    let requests = mock.requests();
    assert_eq!(requests.len(), 2);
    let (a, b) = (&requests[0], &requests[1]);
    assert!(a.method == b.method && a.uri == b.uri && a.headers == b.headers && a.body == b.body);
}
