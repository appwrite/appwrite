# worker-mails

The `v1-mails` queue's worker in Rust: renders email templates and delivers mail over SMTP (pooled kept-alive connections for platform SMTP, and SSRF-checked, circuit-broken fresh connections for project SMTP).

## Build and test

```sh
cargo build --manifest-path apps/worker-mails/Cargo.toml
cargo test --manifest-path apps/worker-mails/Cargo.toml
```

## Configuration

Reads environment variables (over an optional YAML config file passed as the first argument):

| Environment variable | YAML path | Default | Purpose |
|---|---|---|---|
| `_APP_MAILS_QUEUE_NAME` | `queue.name` | `v1-mails` | Queue name |
| `_APP_CONNECTIONS_QUEUE_MAILS` | `queue.dsn` | `_APP_REDIS_*` | `nats://` or `redis://` queue DSN, or a connection's name in `_APP_CONNECTIONS_QUEUE` |
| `_APP_CONNECTIONS_QUEUE` | `connections.queue` | | Shared queue connections, `name=dsn[,name=dsn]`; the `queue` one unless the variable above names another |
| `_APP_CONNECTIONS_CACHE` | `cache.dsn` | `_APP_REDIS_*` | Redis DSN for project SMTP circuit breaker (`none://` disables) |
| `_APP_REDIS_HOST` / `_APP_REDIS_PORT` / `_APP_REDIS_USER` / `_APP_REDIS_PASS` | `redis.*` (`_APP_REDIS_PASS` env-only) | `redis:6379` | Self-hosted Redis fallback for queue and cache |
| `_APP_SMTP_HOST` / `_APP_SMTP_PORT` / `_APP_SMTP_USERNAME` / `_APP_SMTP_PASSWORD` | `smtp.*` (`_APP_SMTP_PASSWORD` env-only) | `""` / `25` | Platform/default SMTP server |
| `_APP_SMTP_SECURE` | `smtp.secure` | `""` | `tls` (STARTTLS), `ssl` (implicit TLS) or `none` (plaintext). Empty is deprecated plaintext |
| `_APP_SYSTEM_EMAIL_ADDRESS` / `_APP_SYSTEM_EMAIL_NAME` | `mail.*` | `team@localhost.test` / `Appwrite Server` | Default sender address and display name |
| `_APP_CONSOLE_DOMAIN` | `mail.console_domain` | `""` | Hostname used for `{{host}}` |
| `_APP_OPTIONS_FORCE_HTTPS` | `options.force_https` | `enabled` | `disabled` uses `http://` for `{{host}}` |
| `_APP_DNS_EXTERNAL` / `_APP_DNS` | `dns.*` | `8.8.8.8` | Recursive DNS servers for project SMTP SSRF checks |
| `_APP_ALLOWED_INTERNAL_ADDRESSES` | `dns.allowed_internal` | `""` | Extra CIDR/IP ranges permitted for project SMTP |
| `_APP_OPENSSL_KEY_V<n>` | env-only | unset | The server's encryption keys, which open the encrypted fields of a queued mail (`sealed`) |
| `_APP_WORKER_MAX_COROUTINES` | `worker.concurrency` | `1` | Maximum concurrent mail deliveries (`1..=512`) |
| `_APP_TELEMETRY_ENDPOINT_METRICS` | `telemetry.metrics` | unset | OTLP HTTP endpoint for `utopia-queue` and `messaging.send` metrics |
| `_APP_EDITION` | `edition` | `self-hosted` | Metrics `service.namespace` (`cloud` on Appwrite Cloud) |
| `_APP_REGION` | `region` | unset | `region` span attribute |
| `_APP_LOGGING_CONFIG` | `logging.config` | unset | Sentry DSN (`sentry://PROJECT_ID:KEY@HOST/`); errors are reported to Sentry when set |
| `_APP_ENV` | `env` | `development` | Sentry `environment` (`production` when `production`, else `staging`) |
| `_APP_VERSION` | `version` | `UNKNOWN` | Sentry `release` |
| `_APP_LOGGING_SERVICE_IDENTIFIER` | `logging.service_identifier` | `HOSTNAME` | Sentry `server_name` |
