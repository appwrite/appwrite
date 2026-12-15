# worker-executions

The `v1-executions` queue's worker. It writes function and site execution snapshots to ClickHouse, the rows `Appwrite\Execution\Store` reads. The image installs it as `worker-executions`.

It reads the queue through `utopia-queue`, from NATS JetStream or Redis, whichever `_APP_CONNECTIONS_QUEUE_EXECUTIONS` names: a DSN, or the name of a connection in `_APP_CONNECTIONS_QUEUE`. Without either it reads the Redis of a self-hosted install, from `_APP_REDIS_HOST`, `_APP_REDIS_PORT`, `_APP_REDIS_USER` and `_APP_REDIS_PASS`, where the API publishes the queue. The ClickHouse DSN has no default, so the worker does not start with a password every install shares.

It collects messages into batches with utopia-queue's `consume_batch`, and writes each batch in one insert, at most 500 ms after its first message, then acknowledges each message once ClickHouse has stored it. A pod so makes about two inserts a second, and scaling the worker out adds inserts. A batch is written at once when it holds 2,500 messages, 2,500 rows, 16 MiB of documents, or an execution's first snapshot (`waiting` or `scheduled`): the API answers the create before the snapshot exists. Up to 5,000 messages are held at once.

An insert that fails is retried on the queue's backoff. When ClickHouse refuses the rows themselves (HTTP 400), each message is written on its own instead: the one holding the bad row is dead-lettered, and the rest are stored. A message that holds no execution is dead-lettered at once.

## Configuration

The worker reads the environment, as the PHP workers of an install name it. Started with a YAML file as its first argument (`worker-executions /etc/appwrite/executions.yaml`), it reads that file too, and a variable that is set overrides the file. A value that is not valid, or a file that cannot be read, stops the worker at its start with every problem in the `process.start` span.

| Variable | File | Default | |
| --- | --- | --- | --- |
| `_APP_CONNECTIONS_QUEUE_EXECUTIONS` | `queue.dsn` | `_APP_REDIS_*` | The queue's `nats://` or `redis://` DSN, `redis://user:password@host:port`, or a connection's name in `_APP_CONNECTIONS_QUEUE` |
| `_APP_CONNECTIONS_QUEUE` | `connections.queue` | | Shared queue connections, `name=dsn[,name=dsn]`; the `queue` one unless the variable above names another |
| `_APP_REDIS_HOST`, `_APP_REDIS_PORT`, `_APP_REDIS_USER`, `_APP_REDIS_PASS` | `redis.host`, `redis.port`, `redis.user` | `redis`, `6379`, none, none | The queue's Redis when no queue DSN is set |
| `_APP_EXECUTIONS_QUEUE_NAME` | `queue.name` | `v1-executions` | |
| `_APP_CONNECTIONS_DB_EXECUTIONS`, else `_APP_CONNECTIONS_DB_USAGE` | `database.dsn` | required | ClickHouse DSN, `http://user:password@host:8123/database[?secure=true]` |
| `_APP_MAINTENANCE_RETENTION_EXECUTION` | `retention` | `1209600` | Seconds a snapshot is kept |
| `_APP_TELEMETRY_ENDPOINT_METRICS` | `telemetry.metrics` | none | Where utopia-queue's metrics are exported, OTLP over HTTP as service `executions` |
| `_APP_EDITION` | `edition` | `self-hosted` | The metrics' `service.namespace` (`cloud` on Appwrite Cloud) |
| `_APP_REGION` | `region` | | The spans' `region`, as the PHP workers' |
| `_APP_LOGGING_CONFIG` | `logging.config` | none | Sentry DSN (`sentry://PROJECT_ID:KEY@HOST/`); errors are reported to Sentry when set |
| `_APP_ENV` | `env` | `development` | Sentry `environment` (`production` when `production`, else `staging`) |
| `_APP_VERSION` | `version` | `UNKNOWN` | Sentry `release` |
| `_APP_LOGGING_SERVICE_IDENTIFIER` | `logging.service_identifier` | `HOSTNAME` | Sentry `server_name` |

The schema is [`src/config.rs`](src/config.rs), loaded with [`utopia-config`](../../crates/utopia/config).

## Development

The queue tests need JetStream (CI runs them):

```bash
docker run -d --name nats -p 4222:4222 nats:2.12-alpine --jetstream
NATS_URL=nats://localhost:4222 cargo test --manifest-path apps/worker-executions/Cargo.toml -- --include-ignored
```

`cargo build --release --manifest-path apps/worker-executions/Cargo.toml` builds the binary.
