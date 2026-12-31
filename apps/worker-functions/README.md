# worker-functions

The `v1-functions` queue's worker in Rust: executes Appwrite Functions (`http`, `schedule`, `event` fan-out, and one-shot `scheduleId`) via OpenRuntimes Executor, persists execution logs (`v1-executions`), emits usage (`v1-stats-usage`), triggers webhooks (`v1-webhooks`), and publishes Realtime updates.

## Build and test

```sh
cargo build --manifest-path apps/worker-functions/Cargo.toml
cargo test --manifest-path apps/worker-functions/Cargo.toml
```

## Extending

Downstream editions call `worker_functions::run_with` with a `RunPolicy`. `before_run` is asked before each event and scheduled run, and `before_api_run` before each async run created through the API. Either allows the run or names the reason to skip it. A run that already has an execution is marked as failed when it is skipped, and starts anyway when the policy cannot be read. `before_api_run` allows every run unless overridden, and `run` allows every run.

## Configuration

Reads environment variables (over an optional YAML config file passed as the first argument):

| Environment variable | YAML path | Default | Purpose |
|---|---|---|---|
| `_APP_FUNCTIONS_QUEUE_NAME` | `queue.functions` | `v1-functions` | Queue name |
| `_APP_EXECUTIONS_QUEUE_NAME` | `queue.executions` | `v1-executions` | Execution persistence queue |
| `_APP_USAGE_QUEUE_NAME` | `queue.usage` | `v1-stats-usage` | Usage metrics queue |
| `_APP_WEBHOOK_QUEUE_NAME` | `queue.webhooks` | `v1-webhooks` | Webhook events queue |
| `_APP_CONNECTIONS_QUEUE` / `_APP_CONNECTIONS_QUEUE_*` | `queue.*_dsn` | `_APP_REDIS_*` | `nats://` or `redis://` queue DSNs |
| `_APP_EXECUTOR_HOST` / `_APP_EXECUTOR_SECRET` | `executor.*` | required / `""` | OpenRuntimes Executor endpoint and auth secret |
| `_APP_CONNECTIONS_DB_CONSOLE` / `_APP_CONNECTIONS_DB_PROJECT` / `_APP_DB_*` | `database.*` | `postgresql://postgresql:5432/appwrite` | Platform and project database connections |
| `_APP_DATABASE_PLATFORM_NAMESPACE` | `database.platform_namespace` | `_console` | Platform DB table prefix (`console15x` on Cloud) |
| `_APP_DATABASE_SHARED_TABLES` / `_APP_DATABASE_MIGRATION_MAPPING` | `database.*` | `""` | Shared-table shards and shard migration redirects |
| `_APP_CONNECTIONS_CACHE` / `_APP_CACHE_NAMESPACE` | `redis.cache*` | `_APP_REDIS_*` / `""` | Redis cache for redelivery dedup and `accessedAt` throttling |
| `_APP_CONNECTIONS_LOCKS` | `redis.locks` | `_APP_REDIS_*` | Distributed lock Redis DSN |
| `_APP_CONNECTIONS_PUBSUB` | `redis.pubsub` | `_APP_REDIS_*` | Realtime Redis Pub/Sub DSN (`none://` disables) |
| `_APP_OPENSSL_KEY_V<n>` / `_APP_OPENSSL_KEY_CURRENT` | `openssl.current` | `1` | OpenSSL decryption keys for encrypted variables and schedules |
| `_APP_SIGNING_KEY_V<n>` / `_APP_SIGNING_KEY_CURRENT` | — | `1` | Required. Signs the ephemeral API key and user JWTs passed to executions; the worker does not start without it |
| `_APP_WORKER_MAX_COROUTINES` | `concurrency` | `1` | Maximum concurrent in-flight executions (`1..=1024`) |
| `_APP_DOMAIN` / `_APP_OPTIONS_FORCE_HTTPS` | `domain` / `force_https` | `localhost` / `disabled` | Fallback API endpoint for `APPWRITE_FUNCTION_API_ENDPOINT` |
| `_APP_FUNCTIONS_RUNTIMES` | `functions.runtimes` | `""` | Comma-separated allowlist for legacy v2 runtimes |
| `_APP_EXECUTIONS_SAMPLE_RATES` | `executions.sample_rates` | `""` | Optional per-tenant execution-log sampling rates (`tenant=rate`) |
| `_APP_UPDATE_TEAM_ACCESS` | `update_team_access` | `disabled` | When `enabled`, also updates `teams.accessedAt` |
| `_APP_TELEMETRY_ENDPOINT_METRICS` | `telemetry.metrics` | unset | OTLP HTTP endpoint for `utopia-queue` metrics |
| `_APP_EDITION` / `_APP_REGION` | `edition` / `region` | `self-hosted` / unset | Metrics namespace and span region |
| `_APP_LOGGING_CONFIG` / `_APP_ENV` / `_APP_VERSION` / `_APP_LOGGING_SERVICE_IDENTIFIER` | `logging.*` | unset | Sentry error reporting configuration |
