# worker-maintenance

The `v1-maintenance` queue's worker in Rust. Every five minutes [`task-schedule-maintenance`](../task-schedule-maintenance) publishes one slot of the inactive cohort: projects not accessed in the last 30 days, or never. The worker reads the slot's projects from the platform database and publishes the maintenance of each to the deletes queue, whose worker does the cleaning.

One message is handled at a time. Before each block of projects the worker looks at the deletes queue: while its oldest message has waited 60 seconds or more it waits ten seconds once, then publishes the slot again with where to resume. A message older than a full period is dropped, because the slot has come round again. A failed message is retried by the queue, and maintaining a project twice is harmless.

Each message writes a `worker.maintenance` span with the slot, the projects published and, if it held back, the queue's age in `maintenance.deferred`.

## Build and test

```sh
cargo build --manifest-path apps/worker-maintenance/Cargo.toml
cargo test --manifest-path apps/worker-maintenance/Cargo.toml
```

## Configuration

Reads environment variables (over an optional YAML config file passed as the first argument):

| Environment variable | YAML path | Default | Purpose |
|---|---|---|---|
| `_APP_MAINTENANCE_QUEUE_NAME` | `queue.name` | `v1-maintenance` | The queue it consumes |
| `_APP_CONNECTIONS_QUEUE_MAINTENANCE` | `queue.dsn` | `_APP_REDIS_*` | `nats://` or `redis://` queue DSN, or a connection's name in `_APP_CONNECTIONS_QUEUE` |
| `_APP_DELETE_QUEUE_NAME` | `deletes.name` | `v1-deletes` | The queue it publishes projects' maintenance to |
| `_APP_CONNECTIONS_QUEUE_DELETES` | `deletes.dsn` | `_APP_REDIS_*` | As above, for the deletes queue |
| `_APP_CONNECTIONS_QUEUE` | `connections.queue` | | Shared queue connections, `name=dsn[,name=dsn]`; the `queue` one unless the variable above names another |
| `_APP_CONNECTIONS_DB_CONSOLE` | `connections.console` | `_APP_DB_*` | The platform database's DSN, `[name=]dsn[,name=dsn]`; the last one, as in PHP |
| `_APP_DB_ADAPTER` / `_APP_DB_HOST` / `_APP_DB_PORT` / `_APP_DB_USER` / `_APP_DB_PASS` / `_APP_DB_SCHEMA` | `database.*` (`_APP_DB_PASS` env-only) | `postgresql://postgresql:5432/appwrite` | Self-hosted platform database |
| `_APP_DATABASE_PLATFORM_NAMESPACE` | `database.namespace` | `_console`, `console15x` on Appwrite Cloud | Prefix of the platform's tables |
| `_APP_REDIS_HOST` / `_APP_REDIS_PORT` / `_APP_REDIS_USER` / `_APP_REDIS_PASS` | `redis.*` (`_APP_REDIS_PASS` env-only) | `redis:6379` | Self-hosted Redis fallback for queues |
| `_APP_REGION` | `region` | `default` | `region` span attribute |
| `_APP_TELEMETRY_ENDPOINT_METRICS` | `telemetry.metrics` | unset | OTLP HTTP endpoint for `utopia-queue` metrics |
| `_APP_EDITION` | `edition` | `self-hosted` | Metrics `service.namespace` (`cloud` on Appwrite Cloud) |
| `_APP_LOGGING_CONFIG` | `logging.config` | unset | Sentry DSN (`sentry://PROJECT_ID:KEY@HOST/`); errors are reported to Sentry when set |
| `_APP_ENV` | `env` | `development` | Sentry `environment` (`production` when `production`, else `staging`) |
| `_APP_VERSION` | `version` | `UNKNOWN` | Sentry `release` |
| `_APP_LOGGING_SERVICE_IDENTIFIER` | `logging.service_identifier` | `HOSTNAME` | Sentry `server_name` |
