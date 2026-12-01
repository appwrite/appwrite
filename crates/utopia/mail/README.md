# utopia-mail

High-level email sending library for Rust with **mandatory unsubscribe policy enforcement** at the mailer boundary and pluggable delivery providers:

- **SMTP** (`SmtpProvider`, backed by [`utopia-smtp`](../smtp)) — kept-alive connection pooling, multi-host specs (`ssl://`, `tls://`, `[ipv6]:port`), SSRF-checked IP pinning with TLS SNI verification, and structured permanent/transient classification.
- **Resend** (`ResendProvider`, backed by [`utopia-client`](../client)) — `/emails/batch` and `/emails` (attachments up to 40 MiB), HTTP 422 provider-rejection mapping.
- **Mailgun** (`MailgunProvider`) — US/EU regional endpoints, `multipart/form-data`, Basic auth, custom headers, recipient variables, attachments up to 25 MiB.
- **SendGrid** (`SendGridProvider`) — `/v3/mail/send`, Bearer auth, personalizations, custom headers, attachments up to 25 MiB.
- **Mock** (`MockProvider`) — in-memory recording sender for testing policies and callers.

## Unsubscribe enforcement

Every `Mailer<P, U>` pairs a `Provider` with an `Unsubscribe` policy. `Mailer::send` runs:

1. Message validation (`Email::validate`).
2. `Unsubscribe::enforce` — validates/normalizes `List-Unsubscribe`, `List-Unsubscribe-Post`, `List-Id`, and `Feedback-ID` (e.g. via `OneClickPolicy`) and refuses unknown or non-compliant mail **before any provider is invoked**.
3. Header re-validation.
4. Provider delivery (`Provider::send`) and OpenTelemetry `messaging.send` counter recording.

Because enforcement happens in `Mailer` rather than inside an individual provider, SMTP, Resend, Mailgun, SendGrid, and any custom provider all share the exact same unsubscribe guarantees.
