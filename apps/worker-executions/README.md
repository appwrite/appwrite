# worker-executions

The `v1-executions` queue's worker in Rust. It writes function and site execution snapshots to ClickHouse, the rows `Appwrite\Execution\Store` reads, in place of the PHP `executions` worker.

It reads the queue through `utopia-queue`, which consumes NATS JetStream only, so it serves an installation whose `_APP_CONNECTIONS_QUEUE_EXECUTIONS` is a `nats://` DSN. It shares the queue's `worker` consumer with the PHP worker, so either can take any message and they can run side by side during a switch.

It works the queue through utopia-queue's `Worker::work`, `_APP_WORKER_MAX_COROUTINES` calls at once. Each call takes the messages that have arrived, up to 1,000, and writes their rows in one insert, then acknowledges each message once ClickHouse has stored it. It never waits for more messages to arrive. Inserts go through ClickHouse's insert buffer (`_APP_EXECUTIONS_INSERT_BUFFER`) as the PHP store's do, so ClickHouse merges every pod's writes. An execution's first snapshot (`waiting` or `scheduled`) goes past the buffer, because the API answers the create before the snapshot exists.

An insert that fails is retried on the queue's backoff. When ClickHouse refuses the rows themselves (HTTP 400), each message is written on its own instead: the one holding the bad row is dead-lettered, and the rest are stored. A message that holds no execution is dead-lettered at once.

## Configuration

| Variable | Default | |
| --- | --- | --- |
| `_APP_CONNECTIONS_QUEUE_EXECUTIONS` | required | The queue's `nats://` DSN |
| `_APP_EXECUTIONS_QUEUE_NAME` | `v1-executions` | |
| `_APP_WORKER_MAX_COROUTINES` | `1` | Calls at once |
| `_APP_CONNECTIONS_DB_EXECUTIONS` | `_APP_CONNECTIONS_DB_USAGE` | ClickHouse DSN, `http://user:password@host:8123/database[?secure=true]` |
| `_APP_EXECUTIONS_INSERT_BUFFER` | `0` | Milliseconds ClickHouse buffers an insert for; 0 writes each at once |
| `_APP_MAINTENANCE_RETENTION_EXECUTION` | `1209600` | Seconds a snapshot is kept |
| `_APP_TELEMETRY_ENDPOINT_METRICS` | none | Where utopia-queue's metrics are exported, OTLP over HTTP as service `executions` |
| `_APP_REGION`, `_APP_SLOW_REQUEST_THRESHOLD_SECONDS` | | Span attributes and sampling, as the PHP workers' |

## Development

The queue tests need JetStream (CI runs them):

```bash
docker run -d --name nats -p 4222:4222 nats:2.12-alpine --jetstream
NATS_URL=nats://localhost:4222 cargo test --manifest-path apps/worker-executions/Cargo.toml -- --include-ignored
```

`cargo build --release --manifest-path apps/worker-executions/Cargo.toml` builds the binary. There is no image of its own yet: appwrite-labs/cloud builds it into its Rust worker image.
