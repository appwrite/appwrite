# utopia-smtp

Async RFC 5321/5322 SMTP client and MIME message builder, mirroring `packages/smtp` (`utopia-php/smtp`).

## Features

- RFC 5321 client: `EHLO` (with 5xx `HELO` fallback), `STARTTLS`, implicit TLS (`SMTPS`), `AUTH PLAIN` and `AUTH LOGIN`, `SMTPUTF8` / `SIZE` checks, partial `RCPT TO` handling, dot-stuffing, and `Unconfirmed` semantics after the terminating dot.
- Checked-IP dialing with explicit TLS `peer_name` verification (for SSRF-safe callers that resolve DNS before connecting).
- RFC 5322 / MIME serializer: RFC 2047 UTF-8 Base64 header encoding, 78-octet folding, quoted-printable text, base64 attachments (inline `multipart/related` and file `multipart/mixed`), and RFC 2231 non-ASCII filenames.
- Structured `Reply`, `Outcome`, `Capabilities`, and `Error` with permanent vs. transient classification.
