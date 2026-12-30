# worker-errors

The `v1-errors` queue's worker. It groups the error events `POST /v1/errors/events` accepts into issues and writes them to ClickHouse, the rows `Appwrite\Errors\Adapter\ClickHouse` creates the tables for. The image installs it as `worker-errors`.

It reads the queue through `utopia-queue`, from NATS JetStream or Redis, whichever `_APP_CONNECTIONS_QUEUE_ERRORS` names: a DSN, or the name of a connection in `_APP_CONNECTIONS_QUEUE`. Without either it reads the Redis of a self-hosted install, from `_APP_REDIS_*`, where the API publishes the queue.

For each event it:

1. drops noise: bots, errors raised in browser extensions, `Script error.` without frames, benign browser warnings, and hydration errors on pages a translator changed (`appwrite_errors::filters`);
2. maps its JavaScript frames through the source maps uploaded to its release (`errorArtifacts`), found by the Debug ID the event names for a file, else by the file's URL or `~/` path; the frames as sent stay in each exception's `raw_stacktrace`, and a frame no map covers is left as it is (`appwrite_errors::sourcemaps`). Parsed maps are kept in an LRU of 64; a release's list of maps is read again after a minute. A map that cannot be read from the device retries the message, so it is never grouped on its minified frames;
3. fingerprints it: the client's `fingerprint`, or the raised exception's type, its message with numbers, IDs and emails collapsed, and the three in-app frames nearest the crash (`appwrite_errors::fingerprint`, grouping version `2026-12`);
4. finds or creates its release (`errorReleases`; a function's or a site's release is its deployment) and its issue (`errorIssues`, unique by fingerprint), in the project's database;
5. writes its row to `errors_events`, one insert per batch, at most 500 ms after the batch's first message or at 1,000 messages or 16 MiB.

A message is acknowledged once ClickHouse has stored it and its issue is updated. An insert that fails is retried on the queue's backoff; when ClickHouse refuses the rows themselves (HTTP 400), each message is written on its own, and only the one holding the bad row is dead-lettered. A message that holds no event is dead-lettered at once. Issue and release creation is idempotent, so a retry makes no second issue. An issue update that fails retries its messages: their events are already stored, so the retry writes no row and only updates the issue again.

After the insert, each touched issue gets its `count`, `userCount` and `lastSeen` from `errors_issue_hourly`, at most once a minute per issue, and its latest release and environments. A resolved issue reopens (`substatus` `regressed`) when an event comes from a release no older than the one it was resolved in, or when either has no release.

With `_APP_ERRORS=disabled` the worker connects to nothing and waits to be stopped.

## Configuration

The worker reads the environment, as the PHP workers of an install name it. Started with a YAML file as its first argument (`worker-errors /etc/appwrite/errors.yaml`), it reads that file too, and a variable that is set overrides the file. A value that is not valid, or a file that cannot be read, stops the worker at its start with every problem in the `process.start` span.

| Variable | File | Default | |
| --- | --- | --- | --- |
| `_APP_ERRORS` | `errors` | `enabled` | `disabled` turns the worker off |
| `_APP_CONNECTIONS_QUEUE_ERRORS` | `queue.dsn` | `_APP_REDIS_*` | The queue's `nats://` or `redis://` DSN, or a connection's name in `_APP_CONNECTIONS_QUEUE` |
| `_APP_CONNECTIONS_QUEUE` | `connections.queue` | | Shared queue connections, `name=dsn[,name=dsn]`; the `queue` one unless the variable above names another |
| `_APP_ERRORS_QUEUE_NAME` | `queue.name` | `v1-errors` | |
| `_APP_REDIS_HOST`, `_APP_REDIS_PORT`, `_APP_REDIS_USER`, `_APP_REDIS_PASS` | `redis.host`, `redis.port`, `redis.user` | `redis`, `6379`, none, none | The queue's Redis when no queue DSN is set, and the cache's when no cache DSN is |
| `_APP_CONNECTIONS_CACHE`, `_APP_CACHE_NAMESPACE`, `_APP_CACHE_CODEC` | `cache.dsn`, `cache.namespace`, `cache.codec` | `_APP_REDIS_*`, none (`v2:` on Cloud), igbinary | The database cache the API shares |
| `_APP_CONNECTIONS_DB_ERRORS`, else `_APP_CONNECTIONS_DB_EXECUTIONS`, else `_APP_CONNECTIONS_DB_USAGE` | `clickhouse.dsn` | required | ClickHouse DSN, `http://user:password@host:8123/database[?secure=true]` |
| `_APP_MAINTENANCE_RETENTION_ERRORS` | `retention` | `30` | Days an event is kept, written on each row; 0 keeps it forever |
| `_APP_CONNECTIONS_STORAGE_ERRORS`, else `_APP_STORAGE_DEVICE`, `_APP_CONNECTIONS_STORAGE` and `_APP_STORAGE_*` | `storage.errors.dsn`, `storage.device`, `storage.dsn`, `storage.*` | `local`, under `/storage/errors` | The device of the source maps uploaded to releases, as the API writes them |
| `_APP_CONNECTIONS_DB_CONSOLE`, else `_APP_DB_*` | `database.console_dsn` | | The platform database, where projects are looked up |
| `_APP_CONNECTIONS_DB_PROJECT` | `database.project_dsn` | `database_db_main` on `_APP_DB_*` | Project database shards, `name=dsn[,name=dsn]` |
| `_APP_DATABASE_SHARED_TABLES`, `_APP_DATABASE_MIGRATION_MAPPING`, `_APP_DATABASE_PLATFORM_NAMESPACE` | `database.shared_tables`, `database.migration_mapping`, `database.platform_namespace` | | As the API reads them |
| `_APP_TELEMETRY_ENDPOINT_METRICS` | `telemetry.metrics` | none | Where utopia-queue's metrics are exported, OTLP over HTTP as service `errors` |
| `_APP_EDITION` | `edition` | `self-hosted` | The metrics' `service.namespace` (`cloud` on Appwrite Cloud) |
| `_APP_REGION` | `region` | | The spans' `region`, as the PHP workers' |
| `_APP_LOGGING_CONFIG` | `logging.config` | none | Sentry DSN (`sentry://PROJECT_ID:KEY@HOST/`); errors are reported to Sentry when set |
| `_APP_ENV` | `env` | `development` | Sentry `environment` (`production` when `production`, else `staging`) |
| `_APP_VERSION` | `version` | `UNKNOWN` | Sentry `release` |
| `_APP_LOGGING_SERVICE_IDENTIFIER` | `logging.service_identifier` | `HOSTNAME` | Sentry `server_name` |

The schema is [`src/config.rs`](src/config.rs), loaded with [`utopia-config`](../../crates/utopia/config).

## Development

The flush tests run on a project database in memory and a stand-in for ClickHouse. The queue tests need JetStream (CI runs them):

```bash
docker run -d --name nats -p 4222:4222 nats:2.12-alpine --jetstream
NATS_URL=nats://localhost:4222 cargo test --manifest-path apps/worker-errors/Cargo.toml -- --include-ignored
```

`cargo build --release --manifest-path apps/worker-errors/Cargo.toml` builds the binary.
