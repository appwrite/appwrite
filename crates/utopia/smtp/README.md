# utopia-smtp

An async RFC 5321/5322 SMTP client and MIME message builder for Rust, mirroring PHP's `Utopia\SMTP`.

## Features

- **SMTP client (`Client`)**: `EHLO` with `HELO` fallback, `STARTTLS` (with CVE-2011-0411 trailing-byte protection) and implicit TLS using `rustls` (`aws-lc-rs` + `webpki-roots`) with SNI/certificate `peer_name` verification, `AUTH PLAIN` (including RFC 4954 >512-byte two-step fallback) and `AUTH LOGIN`, `SIZE` / `SMTPUTF8`, bounded reply reading, bare CR/LF smuggling rejection, partial `RCPT TO` refusal tracking with `RSET`, post-dot `Error::Unconfirmed`, `noop`, `ping`, `reset`, and `close`.
- **MIME builder (`Message`)**: automatic `multipart/alternative`, `multipart/related`, and `multipart/mixed` trees, RFC 2047 encoded words, RFC 6532 UTF-8 structured headers, RFC 2231 non-ASCII filenames with ASCII fallback and continuations, quoted-printable and base64 wire encodings, and zero-copy `bytes::Bytes` attachments.
- **Host validation (`HostValidator`, `PublicHostname`, `RecursiveLookup`)**: recursive `A`/`AAAA` resolution via `utopia-dns` with `utopia-client` `PublicInternet` SSRF enforcement and semicolon-separated SMTP host parsing.

## Example

```rust
use utopia_smtp::{Address, Message};

let message = Message::builder(Address::new("sender@example.com", "Sender")?)
    .to(Address::new("ada@example.com", "Ada Lovelace")?)
    .subject("Hello from utopia-smtp")
    .text("Plain text fallback")
    .html("<p>Hello <strong>Ada</strong></p>")
    .build()?;

let wire_bytes = message.to_bytes()?;
assert!(wire_bytes.windows(16).any(|w| w == b"MIME-Version: 1."));
# Ok::<(), utopia_smtp::Error>(())
```
