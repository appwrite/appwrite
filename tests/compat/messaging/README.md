# Messaging and email replay

Start `python3 tests/compat/messaging/server.py` on the same host as both
drivers. With PHP dependencies installed, run each command three times.
Keep each run's bench.json before the next overwrites it.

```sh
export COMPAT_PHP="php -d opcache.enable=1 -d opcache.enable_cli=1 -d opcache.jit_buffer_size=64M -d opcache.jit=tracing tests/compat/php/driver.php"
bin/compat bench messaging --host --write
bin/compat bench emails --host --write
```

Each entry in replay.json supplies the provider, total destinations, sizes
of successive sends, and HTTP replies in request order. A null reply
simulates a lost response. All inputs are synthetic. Neither driver sends
provider requests over the network. The loopback cases POST only the body
to the same local HTTP/1.1 fixture with connection reuse enabled.

A preflight compares digests of the method, URL, sorted application headers
and body plus the ordered delivery statuses. Host is in the URL. Transport
framing, the AWS date and dynamic Apple and AWS signatures are excluded.
Telesign timestamps are aligned after checking their 13-digit hexadecimal format.
The driver skips mismatches and fails the run. This includes intentional
differences such as unconfirmed delivery and the existing Resend single
message endpoint. A missing row is not a pass.

In-memory calls include both building and parsing. For providers with a
limit of one, build_one also covers a full batch. Success is the one-message
baseline. An atomic API uses two sends to represent a mixed outcome.
The PHP replay replaces multi-request scheduling with ordered callbacks.
Consequently these are local CPU comparisons, not measurements of network
concurrency. APNS and FCM use warmed Rust tokens and a PHP fixture token.
Their separate signing cases run in fresh drivers, comparing the signed
input with fixed claims and using ephemeral keys. SES signs every request
and also has an isolated fixed-time signing case. Only Rust reports
allocation counts.
