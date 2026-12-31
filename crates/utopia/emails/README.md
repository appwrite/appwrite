# Utopia Emails

[![Discord](https://img.shields.io/discord/564160730845151244?label=discord)](https://discord.gg/GSeTUeA)

Email addresses parsed, validated and canonicalized per mail provider, optional embedded free/disposable domain lists, and async outgoing mail delivery with mandatory unsubscribe policy enforcement across SMTP, Resend, Mailgun, SendGrid, and Mock transports.

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
# Address parsing + free/disposable lists (default):
utopia-emails = { git = "https://github.com/appwrite/appwrite" }

# Sending only (without embedding free/disposable domain lists):
# utopia-emails = { git = "https://github.com/appwrite/appwrite", default-features = false, features = ["mail", "telemetry"] }
```

## Split and check an address

`Email::new` trims and lower-cases the address and splits it at its single `@`. It holds bytes, as a PHP string does.

```rust
use utopia_emails::Email;

let email = Email::new("  User.Name+Tag@Mail.Example.COM ")?;

assert_eq!(email.get(), b"user.name+tag@mail.example.com");
assert_eq!(email.local(), b"user.name+tag");
assert_eq!(email.domain(), b"mail.example.com");
assert!(email.is_valid() && email.has_valid_local() && email.has_valid_domain_syntax());
# Ok::<(), utopia_emails::Error>(())
```

## Canonical forms

A provider's aliases are removed: Gmail drops dots and `+tags`, Outlook and iCloud drop `+tags`, and each uses its canonical domain.

```rust
use utopia_emails::Email;

let email = Email::new("John.Doe+news@googlemail.com")?;

assert_eq!(email.canonical()?.address(), b"johndoe@gmail.com");
assert_eq!(email.canonical_domain(), Some("gmail.com"));
# Ok::<(), utopia_emails::Error>(())
```

## Free and disposable domains (`lists` feature)

The lists are embedded behind the `lists` feature (enabled by default). A disposable provider listed by its registrable domain owns its subdomains, so pass the registrable domain (from `utopia-domains`) too.

```rust
use utopia_emails::Lists;

let lists = Lists::global();

assert!(lists.is_on_free_list(b"gmail.com"));
assert!(lists.is_disposable(b"x.mailinator.com", b"mailinator.com"));
assert!(!lists.is_disposable(b"appwrite.io", b"appwrite.io"));
```

## Sending mail with unsubscribe enforcement (`mail` feature)

Every `Mailer<T, U>` pairs a `Transport` (`SmtpTransport` over [`utopia-smtp`](https://docs.rs/utopia-smtp), `ResendTransport`, `MailgunTransport`, `SendGridTransport`, or `MockTransport`) with an `Unsubscribe` policy (`NoUnsubscribe`, `ConditionalUnsubscribe`, or `OneClickPolicy`). Validation and unsubscribe enforcement always run before any transport is invoked.

Resend and SendGrid keep the existing single-recipient behavior, including the count of To, Cc and Bcc and retryable client errors. With multiple primary recipients, each result and the delivered count refer to To addresses only. Explicit Cc and Bcc lists apply to every copy. Resend sends attachments separately and continues after a lost reply. Check each result and never automatically resend a recipient marked `DeliveryStatus::Unconfirmed`. A lost batch reply returns `TransportError::Unconfirmed`. For batch transport errors, only `SendError::NotSent` permits retry. For multiple recipients, HTTP 429 and 503 are retryable refusals. Other 5xx replies leave delivery unconfirmed. In a successful Resend batch response, indexed errors mark refused recipients. Each remaining recipient needs a message ID in order, otherwise that delivery is unconfirmed.

```rust
use std::sync::Arc;
use utopia_emails::{Mail, Mailer, MockTransport, NoUnsubscribe, Recipient};

# tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
let mock = Arc::new(MockTransport::new());
let mailer = Mailer::new(Arc::clone(&mock), NoUnsubscribe);

let mail = Mail::single(
    Recipient::named("sender@example.com", "Sender"),
    Recipient::named("ada@example.com", "Ada"),
    "Welcome",
    "<p>Hello Ada</p>",
);

let outcome = mailer.send(&mail).await?;
assert_eq!(outcome.delivered, 1);
assert_eq!(mock.len(), 1);
# Ok::<(), utopia_emails::SendError>(())
# }).unwrap();
```

## Contributing

### Test

```bash
cargo test -p utopia-emails --all-features
cargo clippy -p utopia-emails --all-targets --all-features -- -D warnings
cargo fmt --all --check
```

## License

The code is MIT, see [LICENSE](LICENSE). The embedded domain lists are merged from other projects, whose notices are in [LICENSE-LISTS](LICENSE-LISTS).

### SES and Bird

With the `mail` feature, pass a `SesTransport` or `BirdTransport` to the same
`Mailer` used for other transports. Set Reply-To explicitly when the sender
should receive replies. Both transports report primary recipients only.

- SES takes at most 50 primary recipients. It creates a content-addressed
  template on a missing-template rejection and retries only rejected entries.
  Attachments use a separate raw MIME request for each recipient.
- Bird takes at most 100 primary recipients. The key prefix selects the region.
  Batches split by estimated bytes and fall back to individual messages only
  on a batch validation error for the To field.

An unconfirmed send can include accepted recipients. Reconcile it before any
manual retry. Run the offline fixtures with
`cargo test -p utopia-emails --features mail --test providers`.

### Injecting a client

Enable the `mail` feature and add `utopia-client` directly to your dependencies.

```toml
[dependencies]
utopia-emails = { git = "https://github.com/appwrite/appwrite", features = ["mail"] }
utopia-client = { git = "https://github.com/appwrite/appwrite" }
```

Mailgun, Resend, SendGrid, SES and Bird accept a replacement HTTP client.
It supplies its own timeouts. Use a single-attempt adapter so the caller
retains control over retries after a lost response.

```rust
use utopia_emails::{ResendConfig, ResendTransport};
let client = utopia_client::Client::new().with_follow_redirects(false);
let transport = ResendTransport::new(ResendConfig::new("example")).with_client(client);
```
