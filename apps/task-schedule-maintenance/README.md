# task-schedule-maintenance

The scheduler of projects' maintenance in Rust, on [`utopia-schedule`](../../crates/utopia/schedule). It is the only one: without it, projects get no maintenance. One process runs a scheduler per cohort:

| Cohort | Projects | What it publishes | Claim in Redis |
|---|---|---|---|
| Active | Accessed in the last 30 days | Each project to the deletes queue, once per `_APP_MAINTENANCE_INTERVAL`, at a second its ID hashes to | `schedule-maintenance-active-<region>` |
| Inactive | The rest | One slot of the period to the maintenance queue every five minutes, whose worker ([`worker-maintenance`](../worker-maintenance)) reads the slot's projects | `schedule-maintenance-<region>` |

Replicas elect a leader per cohort through its claim, and only the leader publishes; the others stand by and take over from the stored watermark.

While the oldest message of the deletes queue has waited 60 seconds or more, due active projects are skipped until their next turn, with a `schedule.maintenance.backpressure` span.

## Failures

A run that fails (Redis or a queue unreachable, or a connection that went silent) stops the other cohort, releases its claim and ends the process with an error span and exit code 1, so it needs a restart policy. The restarted process resumes at the watermarks in Redis: the inactive cohort catches up on up to one period of missed slots, the active one on up to five minutes. Each published slot writes a `schedule.maintenance.publish` span, one every five minutes at the default interval: none for longer than that means it stopped.

The platform database is read for the active cohort only. While it is unreachable, the active projects already known stay on schedule, with a `schedule.maintenance.reconcile` error span per failed read, and the inactive cohort is not affected.

## Build and test

```sh
cargo build --manifest-path apps/task-schedule-maintenance/Cargo.toml
cargo test --manifest-path apps/task-schedule-maintenance/Cargo.toml
```

The queue connection variables must match what the workers of both queues read. A self-hosted install leaves them unset and uses `_APP_REDIS_*` for everything.

## Configuration

Reads environment variables (over an optional YAML config file passed as the first argument):

| Environment variable | YAML path | Default | Purpose |
|---|---|---|---|
| `_APP_MAINTENANCE_INTERVAL` | `maintenance.interval` | `86400` | Seconds in which every active project is maintained once |
| `_APP_MAINTENANCE_INACTIVE_INTERVAL` | `maintenance.inactive_interval` | `604800` | Seconds in which every inactive project is maintained once |
| `_APP_MAINTENANCE_QUEUE_NAME` | `queue.name` | `v1-maintenance` | The inactive cohort's queue |
| `_APP_CONNECTIONS_QUEUE_MAINTENANCE` | `queue.dsn` | `_APP_REDIS_*` | `nats://` or `redis://` queue DSN, or a connection's name in `_APP_CONNECTIONS_QUEUE` |
| `_APP_DELETE_QUEUE_NAME` | `deletes.name` | `v1-deletes` | The active cohort's queue |
| `_APP_CONNECTIONS_QUEUE_DELETES` | `deletes.dsn` | `_APP_REDIS_*` | As above, for the deletes queue |
| `_APP_CONNECTIONS_QUEUE` | `connections.queue` | | Shared queue connections, `name=dsn[,name=dsn]`; the `queue` one unless the variable above names another |
| `_APP_CONNECTIONS_DB_CONSOLE` | `connections.console` | `_APP_DB_*` | The platform database's DSN, `[name=]dsn[,name=dsn]`; the last one, as in PHP |
| `_APP_DB_ADAPTER` / `_APP_DB_HOST` / `_APP_DB_PORT` / `_APP_DB_USER` / `_APP_DB_PASS` / `_APP_DB_SCHEMA` | `database.*` (`_APP_DB_PASS` env-only) | `postgresql://postgresql:5432/appwrite` | Self-hosted platform database |
| `_APP_DATABASE_PLATFORM_NAMESPACE` | `database.namespace` | `_console`, `console15x` on Appwrite Cloud | Prefix of the platform's tables |
| `_APP_CONNECTIONS_LOCKS` | `connections.locks` | `_APP_REDIS_*` | Lock connections, `name=dsn[,name=dsn]`; the last one holds the claims, as in PHP. `redis://` or `redis-multiplexing://` only |
| `_APP_REDIS_HOST` / `_APP_REDIS_PORT` / `_APP_REDIS_USER` / `_APP_REDIS_PASS` | `redis.*` (`_APP_REDIS_PASS` env-only) | `redis:6379` | Self-hosted Redis fallback for queues and claims |
| `_APP_REDIS_TIMEOUT` | `redis.timeout` | `3` | Seconds the claims' Redis may take to connect or reply, unless the lock DSN sets `connectTimeout` / `readTimeout` |
| `_APP_REGION` | `region` | `default` | Claim key suffix, the region whose projects are maintained and `region` span attribute |
| `_APP_TELEMETRY_ENDPOINT_METRICS` | `telemetry.metrics` | unset | OTLP HTTP endpoint for `utopia-schedule` metrics |
| `_APP_EDITION` | `edition` | `self-hosted` | Metrics `service.namespace` (`cloud` on Appwrite Cloud) |
| `_APP_LOGGING_CONFIG` | `logging.config` | unset | Sentry DSN (`sentry://PROJECT_ID:KEY@HOST/`); errors are reported to Sentry when set |
| `_APP_ENV` | `env` | `development` | Sentry `environment` (`production` when `production`, else `staging`) |
| `_APP_VERSION` | `version` | `UNKNOWN` | Sentry `release` |
| `_APP_LOGGING_SERVICE_IDENTIFIER` | `logging.service_identifier` | `HOSTNAME` | Sentry `server_name` |
