# utopia-mail

High-level email sending library for Rust with **mandatory unsubscribe policy enforcement** at the mailer boundary and pluggable delivery providers:

- **SMTP** (`SmtpProvider`, backed by [`utopia-smtp`](https://docs.rs/utopia-smtp)) — kept-alive connection pooling, multi-host specs (`ssl://`, `tls://`, `[ipv6]:port`), checked-IP pinning with TLS SNI verification, and structured refusal/unconfirmed classification.
- **Resend** (`ResendProvider`, backed by [`utopia-client`](https://docs.rs/utopia-client)) — `/emails` delivery with Base64-aware attachment limits and HTTP 422 provider-rejection mapping.
- **Mailgun** (`MailgunProvider`) — US/EU regional endpoints, `multipart/form-data`, Basic auth, custom `h:*` headers, recipient variables, and attachments up to 25 MiB.
- **SendGrid** (`SendGridProvider`) — `/v3/mail/send`, Bearer auth, personalizations, custom headers, and Base64-aware attachment limits.
- **Mock** (`MockProvider`) — in-memory recording sender for testing policies and callers.

## Unsubscribe enforcement

Every `Mailer<P, U>` pairs a `Provider` with an `Unsubscribe` policy. `Mailer::send` runs:

1. Message validation (`Email::validate`).
2. `Unsubscribe::enforce` — validates/normalizes RFC 8058 `List-Unsubscribe` + `List-Unsubscribe-Post`, RFC 2919 `List-Id`, and `Feedback-ID` (e.g. via `OneClickPolicy`) and refuses non-compliant mail **before any provider is invoked**.
3. Header re-validation.
4. Provider delivery (`Provider::send`) and optional OpenTelemetry `messaging.send` counter recording (`telemetry` feature, enabled by default).

## Example

```rust
use std::sync::Arc;
use utopia_mail::{Email, Mailer, MockProvider, NoUnsubscribe, Recipient};

# tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
let mock = Arc::new(MockProvider::new());
let mailer = Mailer::new(Arc::clone(&mock), NoUnsubscribe);

let email = Email::single(
    Recipient::named("sender@example.com", "Sender"),
    Recipient::named("ada@example.com", "Ada"),
    "Welcome",
    "<p>Hello Ada</p>",
);

let outcome = mailer.send(&email).await?;
assert_eq!(outcome.delivered, 1);
assert_eq!(mock.len(), 1);
# Ok::<(), utopia_mail::SendError>(())
# }).unwrap();
```
