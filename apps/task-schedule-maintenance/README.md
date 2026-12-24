# task-schedule-maintenance

The maintenance scheduler of the inactive cohort in Rust, on [`utopia-schedule`](../../crates/utopia/schedule): every five minutes it publishes one slot of the inactive period to the maintenance queue, so each inactive project is maintained once per period.

Replicas elect a leader through a claim in Redis, and only the leader publishes. The claim (`schedule-maintenance-<region>`) and the message are the ones of the inactive loop of the PHP `schedule-maintenance` task, so the two can run side by side: whichever holds the claim publishes, and the other stands by and takes over from the stored watermark. The active cohort stays with the PHP task.

## Rollout

The scheduler takes over from the PHP inactive loop in two steps, each one reversible:

1. **Standby.** Deploy it beside the PHP scheduler, with the same region, interval, lock connection and maintenance queue. In the self-hosted stack: `docker compose --profile task-schedule-maintenance up -d`. One of the two holds the claim and publishes; the other waits. The holder is the token's hostname in `redis-cli HGET schedule-maintenance-<region> token`.
2. **Takeover.** Set `_APP_MAINTENANCE_INACTIVE_LOOP=disabled` on the PHP scheduler and restart it. It keeps scheduling the active cohort. The Rust scheduler takes the claim, within a minute if the PHP one was killed while it held it, and goes on from the stored watermark. Check that the token names it and that `coveredUntil` in the same hash advances.

To roll back, set the variable to `enabled` (or remove it) and restart the PHP scheduler, then stop this one: it releases the claim as it stops. Never stop this one while the PHP loop is disabled, or inactive projects get no maintenance.

## Failures

A run that fails (Redis or the queue unreachable, or a connection that went silent) ends the process with an error span and exit code 1, so it needs a restart policy. The restarted process resumes at the watermark in Redis and catches up on up to one period of missed slots. Each published slot writes a `schedule.maintenance.publish` span, one every five minutes at the default interval: none for longer than that means it stopped.

## Build and test

```sh
cargo build --manifest-path apps/task-schedule-maintenance/Cargo.toml
cargo test --manifest-path apps/task-schedule-maintenance/Cargo.toml
```

In the development stack the service sits behind a profile: `docker compose --profile task-schedule-maintenance up -d`. The compose service passes only what the PHP scheduler receives there (`_APP_REDIS_*`), so both resolve the same region, claim and queue; the connection variables below are for deployments whose PHP side reads them too, as Appwrite Cloud's does.

## Configuration

Reads environment variables (over an optional YAML config file passed as the first argument):

| Environment variable | YAML path | Default | Purpose |
|---|---|---|---|
| `_APP_MAINTENANCE_INACTIVE_INTERVAL` | `maintenance.inactive_interval` | `604800` | Seconds in which every inactive project is maintained once |
| `_APP_MAINTENANCE_QUEUE_NAME` | `queue.name` | `v1-maintenance` | Queue name |
| `_APP_CONNECTIONS_QUEUE_MAINTENANCE` | `queue.dsn` | `_APP_REDIS_*` | `nats://` or `redis://` queue DSN, or a connection's name in `_APP_CONNECTIONS_QUEUE` |
| `_APP_CONNECTIONS_QUEUE` | `connections.queue` | | Shared queue connections, `name=dsn[,name=dsn]`; the `queue` one unless the variable above names another |
| `_APP_CONNECTIONS_LOCKS` | `connections.locks` | `_APP_REDIS_*` | Lock connections, `name=dsn[,name=dsn]`; the last one holds the claim, as in PHP. `redis://` or `redis-multiplexing://` only |
| `_APP_REDIS_HOST` / `_APP_REDIS_PORT` / `_APP_REDIS_USER` / `_APP_REDIS_PASS` | `redis.*` (`_APP_REDIS_PASS` env-only) | `redis:6379` | Self-hosted Redis fallback for queue and claim |
| `_APP_REDIS_TIMEOUT` | `redis.timeout` | `3` | Seconds the claim's Redis may take to connect or reply, unless the lock DSN sets `connectTimeout` / `readTimeout` |
| `_APP_REGION` | `region` | `default` | Claim key suffix, message `region` and `region` span attribute |
| `_APP_TELEMETRY_ENDPOINT_METRICS` | `telemetry.metrics` | unset | OTLP HTTP endpoint for `utopia-schedule` metrics |
| `_APP_EDITION` | `edition` | `self-hosted` | Metrics `service.namespace` (`cloud` on Appwrite Cloud) |
| `_APP_LOGGING_CONFIG` | `logging.config` | unset | Sentry DSN (`sentry://PROJECT_ID:KEY@HOST/`); errors are reported to Sentry when set |
| `_APP_ENV` | `env` | `development` | Sentry `environment` (`production` when `production`, else `staging`) |
| `_APP_VERSION` | `version` | `UNKNOWN` | Sentry `release` |
| `_APP_LOGGING_SERVICE_IDENTIFIER` | `logging.service_identifier` | `HOSTNAME` | Sentry `server_name` |
