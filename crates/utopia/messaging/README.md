# utopia-messaging

Async SMS, push and Discord message types and delivery outcomes for Rust.
Email delivery lives in `utopia-emails`.

`send` handles one batch and rejects oversized input before contacting a provider.
`deliver` deduplicates a page of destinations, splits it at the adapter limit and
tries each batch up to five times with exponential backoff and jitter. Only
explicit transient failures enter the next request. Results follow the first
occurrence of each destination. Treat `Unconfirmed` as a possible delivery.
Reconcile it with the provider before deciding whether to send again.

Discord uses the destination in the webhook itself. Each call makes one POST.

```rust,no_run
use utopia_messaging::chat::{Discord, Message};

async fn notify(webhook: &str) -> Result<usize, utopia_messaging::Error> {
    let chat = Discord::new(webhook)?;
    let message = Message { content: "Build complete".into(), ..Default::default() };
    Ok(chat.send(&message).await?.delivered_to())
}
```

Use the default client for public endpoints. When injecting a client, disable
redirects and automatic retries. Keep request tracing and body logging off.
Run `cargo test -p utopia-messaging` to replay the local fixtures.

## SMS

Build a `sms::Sender` from a `sms::Provider` and pass it to `send` or `deliver`.
Twilio, Vonage, Vonage Messages and Telnyx take one recipient. Bird, Msg91 and Inforu take 100.
TextMagic, Telesign, Fast2SMS and the request catcher take 1000.
`sms::GeoSms` groups by adapter instance and splits at the underlying limit.
Use canonical E.164 destinations so formatting variants cannot defeat deduplication.

```rust,no_run
use utopia_messaging::{send, Sms, Response, Error, sms::{Provider, Sender}};

async fn send_sms(provider: Provider, number: String, content: String) -> Result<Response, Error> {
    let sender = Sender::new(provider)?;
    send(&sender, &Sms { content, ..Default::default() }, &[number]).await
}
```

## Push

Enable the `push` feature for `push::Apns`, `push::Fcm` and the local
`push::Mock` request catcher. Both providers multiplex over HTTP/2. APNS uses a P-256 signing key.
FCM accepts service account JSON and caches each access token until shortly before expiry. APNS reuses
its signed token for up to 59 minutes. Both accept up to 5000 devices and send at most 25 requests at once.
An expired device gets `Status::Expired`. A proven connection failure before sending, HTTP 429 or HTTP 503
allows retry. Lost replies, HTTP 408, other 5xx responses and unexpected non-error statuses get
`Status::Unconfirmed` and are never replayed. FCM 401 and the APNS reasons `ExpiredProviderToken` and
`InvalidProviderToken` trigger one credential refresh and one retry for just the devices refused for that
reason. A second token refusal is final. FCM exchanges the credential once for the retry batch.
APNS signs a new token locally.

Run `cargo test -p utopia-messaging --features push` to exercise local
HTTP/2 negotiation, generated signing keys and recorded requests.
With the repository PHP dependencies installed, run
`php crates/utopia/messaging/tests/fixtures/push.php` from the repository root
to verify the same payload fixtures against PHP. Both suites generate ephemeral
signing keys and intercept all provider requests.

### Custom SMS adapters

Run `cargo add async-trait@0.1` in your crate. The example uses the
`#[async_trait::async_trait]` macro, which requires a direct dependency.

Implement `Adapter<Sms>` for one attempt and return a status for each destination
in input order. This example accepts messages locally.

```rust
use utopia_messaging::{Adapter, Channel, Error, Sms, Status};
struct Local;
#[async_trait::async_trait]
impl Adapter<Sms> for Local {
    fn name(&self) -> &'static str { "Local" }
    fn channel(&self) -> Channel { Channel::Sms }
    fn max_messages_per_request(&self) -> usize { 1 }
    async fn process(&self, _: &Sms, to: &[String]) -> Result<Vec<Status>, Error> {
        Ok(vec![Status::Success; to.len()])
    }
}
```
