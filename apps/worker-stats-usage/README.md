# worker-stats-usage

The `v1-stats-usage` queue's worker in Rust: folds queued usage events into rows of `projects_usage_events` and writes each batch to ClickHouse in one insert. A batch's messages are acknowledged only once ClickHouse has stored it.

It writes the rows `Appwrite\Platform\Workers\StatsUsage` writes, with three differences:

- Messages are acknowledged after the insert, not when they are taken, so a stopped or killed worker loses nothing.
- An event with no `timestamp` is written at the time its message was published.
- A message may hold a list of events under `events`, and a metric may name its resource with `resourcePath`.

## Build and test

```sh
cargo build --manifest-path apps/worker-stats-usage/Cargo.toml
cargo test --manifest-path apps/worker-stats-usage/Cargo.toml
```

## Configuration

Reads environment variables (over an optional YAML config file passed as the first argument):

| Environment variable | YAML path | Default | Purpose |
|---|---|---|---|
| `_APP_STATS_USAGE_QUEUE_NAME` | `queue.name` | `v1-stats-usage` | Queue name |
| `_APP_CONNECTIONS_QUEUE_STATS_USAGE` | `queue.dsn` | `_APP_REDIS_*` | `nats://` or `redis://` queue DSN, or a connection's name in `_APP_CONNECTIONS_QUEUE` |
| `_APP_CONNECTIONS_QUEUE` | `connections.queue` | | Shared queue connections, `name=dsn[,name=dsn]`; the `queue` one unless the variable above names another |
| `_APP_REDIS_HOST` / `_APP_REDIS_PORT` / `_APP_REDIS_USER` / `_APP_REDIS_PASS` | `redis.*` (`_APP_REDIS_PASS` env-only) | `redis:6379` | Self-hosted Redis fallback for the queue |
| `_APP_CONNECTIONS_DB_USAGE` | `database.dsn` | from `_APP_USAGE_PASS` | ClickHouse DSN, `clickhouse://` or `http(s)://user:password@host:port/database` |
| `_APP_USAGE_PASS` | env-only | `""` | Password of the install's own ClickHouse (`http://appwrite:<password>@clickhouse:8123/appwrite`), used when no DSN is set |
| `_APP_USAGE_STATS` | `usage.stats` | `enabled` | `disabled` takes messages and drops them |
| `_APP_STATS_USAGE_BATCH_WAIT` | `batch.wait` | `5` | Seconds a batch has to fill after its first message (`0..=3600`) |
| `_APP_STATS_USAGE_GEO_ENDPOINT` | `geo.endpoint` | unset | Base URL of a geo service that locates each event's client; without it events keep only the country their producer sent |
| `_APP_GEO_SECRET` | env-only | `""` | The geo service's bearer token |
| `_APP_REGION` | `region` | unset | Region written for a metric that names none, and the `region` span attribute |
| `_APP_TELEMETRY_ENDPOINT_METRICS` | `telemetry.metrics` | unset | OTLP HTTP endpoint for `utopia-queue` and `usage.worker.*` metrics |
| `_APP_EDITION` | `edition` | `self-hosted` | Metrics `service.namespace` (`cloud` on Appwrite Cloud) |
| `_APP_LOGGING_CONFIG` | `logging.config` | unset | Sentry DSN (`sentry://PROJECT_ID:KEY@HOST/`); errors are reported to Sentry when set |
| `_APP_ENV` | `env` | `development` | Sentry `environment` (`production` when `production`, else `staging`) |
| `_APP_VERSION` | `version` | `UNKNOWN` | Sentry `release` |
| `_APP_LOGGING_SERVICE_IDENTIFIER` | `logging.service_identifier` | `HOSTNAME` | Sentry `server_name` |
