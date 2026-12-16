# Changelog

All notable changes to this project will be documented in this file.

This project follows semantic versioning.

## [Unreleased]

### Breaking

- `Adapter` gains `withDestinations()`. A custom adapter must implement it and check the address each connection actually reaches, on every connection and every redirect hop, throwing `DestinationException` on a refused address and dropping proxy settings unless the destinations permit a proxy. `Decorator` forwards the setting.

### Added

- `Utopia\Client\Destinations` decides where a client may connect. `Client` takes one as an optional second constructor argument and through `withDestinations()`; the default is `Anywhere`.
- Under destinations that refuse a proxy, the cURL adapter resolves the host and checks its addresses before connecting, then pins curl to the allowed ones with `CURLOPT_RESOLVE`, so a refused host is never contacted and the error cannot tell whether it would have answered. Outside a Swoole coroutine this needs `ext-sockets`.
- `Destinations\Anywhere` (any address, any proxy), `Destinations\PublicInternet` (refuses private, reserved and special-use ranges, except the `IPRange`s it is given), and `Destinations\IPRange` (validated in its constructor).
- `Utopia\Client\PHPStan\DisallowRawCurlExtension`, a PHPStan extension that reports `curl_init()` and `curl_multi_init()` outside the cURL adapter.

### Fixed

- The cURL adapter applies `CURLOPT_MAXFILESIZE` / `CURLOPT_MAXFILESIZE_LARGE` to the decoded body as well. Older libcurl checks the cap only against the bytes on the wire, so a small gzip or brotli response could expand far past it in memory; the transfer now aborts with a `NetworkException` (code `CURLE_FILESIZE_EXCEEDED`) once the decoded bytes pass the cap. The check reads a numeric-string limit the way cURL does and takes the smaller limit when both options are set.
- The cURL adapter owns the response body: a `CURLOPT_WRITEFUNCTION`, `CURLOPT_FILE` or `CURLOPT_RETURNTRANSFER` in the constructor options is ignored. Before, the adapter's own `CURLOPT_RETURNTRANSFER` overrode such an option, so the body went to standard output, the response came back empty, and the decoded-size cap did not apply.
- `Decorator\Retry::stream()` now retries a transient error response that carries a body, such as a proxy's `503` error page, when the adapter supports response streaming. Up to 64 KiB of the error body is held until the strategy decides, then discarded on retry or delivered to the sink once; a longer error body streams through and is not retried. Previously the body counted as delivered bytes, so the strategy was never consulted.

### Removed

- Remove the `Utopia\Client` and `Utopia\Psr18\StreamingClientInterface` aliases that 0.5 kept for the old names. Use `Utopia\Client\Client` and `Utopia\Client\Psr18\StreamingClientInterface`.

### Changed

- Move `Utopia\Client` to `Utopia\Client\Client` and `Utopia\Psr18\StreamingClientInterface` to `Utopia\Client\Psr18\StreamingClientInterface`, so the package declares a single `Utopia\Client\` prefix. The old names remained available as aliases in 0.5.
- Require `utopia-php/psr7` `^0.2.1` so `Request\Factory::multipart` always sets `Content-Type` with the body boundary.
- `Decorator\Retry::stream()` always passes an `onResponse` callback to an adapter that supports response streaming, so every request it streams through the cURL adapter parses headers before the body and rejects a final status outside `200`–`599` with an `InvalidResponseException`.

### Added

- `withFollowRedirects()` takes an optional `int $maxHops` (default `Redirect::MAX_HOPS`, 50) that caps how many redirects are followed before a `ProtocolException`. Callers need no change; custom `Adapter` implementations must add the parameter to their `withFollowRedirects()` signature.
- Initial PSR-18 HTTP client wrapper: `Utopia\Client`.
- Immutable client defaults for headers, base URI, basic auth, and bearer auth.
- cURL adapter for regular PHP runtimes.
- Swoole coroutine adapter for coroutine runtimes.
- Dependency on `utopia-php/psr7` for `Utopia\Psr7` PSR-7 messages and PSR-17 factories.
- End-to-end response streaming via `stream()`, delivering the body to a sink chunk-by-chunk with bounded memory.
- `Utopia\Psr18\StreamingClientInterface` for the streaming counterpart to PSR-18; the `Adapter` interface composes it with `Psr\Http\Client\ClientInterface`, and `Utopia\Client` implements `Adapter`.
- Bounded-memory request uploads on the cURL adapter, streaming the body through a read callback; `Stream\Factory::createStreamFromFile()` opens files lazily and `Stream::fromResource()` wraps a resource without copying it.
- Bounded-memory multipart file uploads on both adapters via lazy `Part::file()` and the `Multipart\Body` stream: cURL streams the serialised body from disk, while Swoole streams each file with native `addFile()` (zero-copy `sendfile()`).
- Typed PSR-18 exception hierarchy (`NetworkException`/`RequestException` and their subtypes) thrown by both adapters.
- Immutable timeout helpers for total and connection timeouts.
- Portable TLS configuration helpers — `withSslVerification()`, `withCustomCA()`, `withCertificate()`, `withMinTlsVersion()` — and the `Utopia\Client\Tls` enum.
- `withConnectionReuse()` to keep the underlying connection alive and reuse it across requests to the same origin, on both adapters (cURL persists and resets one handle; Swoole keeps a kept-alive coroutine client).
- `withFollowRedirects()` to follow HTTP `Location` redirects on both adapters (cURL maps to `CURLOPT_FOLLOWLOCATION`; Swoole follows `Location` in the adapter because the coroutine client has no native equivalent). Off by default, so a 3xx response is returned with its `Location` header. Constructor `CURLOPT_FOLLOWLOCATION` / `follow_location` values do not override the helper. Relative `Location` values use RFC 3986 resolution. Cross-origin hops and HTTPS to HTTP downgrades strip `Authorization`, `Cookie`, `Cookie2`, and `Proxy-Authorization`. Swoole streams the final hop through its write callback rather than buffering it first.
- `Utopia\Client\Pool` to borrow a reused client from a `utopia-php/pools` pool per request and reclaim it afterwards, sharing a bounded set of connections across concurrent callers.
- `Utopia\Client\Decorator\Retry` decorator with a pluggable `Strategy` and a default best-practice `Backoff` strategy (idempotent methods only, transient transport failures and `429`/`502`/`503`/`504`, exponential backoff with jitter, `Retry-After` honoured).
- Opt-in W3C Trace Context propagation via `withTracePropagation()` (off by default): forwards the active `utopia-php/span` trace downstream as a `traceparent` header.
- `Utopia\Client\Decorator` base class for composing adapter decorators.
- PHP 8.4+ tooling with Pint, PHPStan level 10, Rector, PHPUnit, Composer audit, and GitHub Actions CI.
