# Utopia Queue

[![Discord](https://img.shields.io/discord/564160730845151244?label=discord)](https://discord.gg/GSeTUeA)

Queue workers that share their NATS JetStream queues with [utopia-php/queue](https://github.com/utopia-php/queue).

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
utopia-queue = { git = "https://github.com/appwrite/appwrite" }
```

A worker in Rust takes messages from the same NATS JetStream queue as the `utopia-php/queue` workers, at the same time, and settles them the way `Broker\Nats` does. A queue can move to Rust one replica at a time.

## Work a queue

Connect with the queue's `nats://` DSN, name the queue, and give `work` a handler. Each call gets the messages it is to process and returns one result per message, in order: `Ok` commits it, and an `Err` rejects it, to come back on the queue's backoff. `concurrency` calls run at once, and each call's messages are held while it runs, so none goes back to another worker before it ends. Once `stop` completes, `work` lets the running calls finish, settles their messages and returns.

```rust
use utopia_queue::{Delivery, Limits, Worker};

let worker = Worker::connect("nats://user:password@nats:4222", "v1-executions").await?;
let stop = std::future::pending::<()>(); // tokio::signal::ctrl_c(), say

worker
    .work(Limits { concurrency: 6, batch: 1 }, stop, async |deliveries: &[Delivery]| {
        // Process deliveries[0].envelope.payload.
        [Ok(())]
    })
    .await?;
```

## Work in batches

A `batch` over 1 gives a call up to that many messages, for work that is cheaper done together, such as one insert for many rows. A call never waits for a batch to fill: it takes what has arrived, so a quiet queue gets calls of one message and a backlog gets full ones. Each message still has its own result, so one bad message fails alone, and a result left out retries its message.

```rust
use utopia_queue::{Delivery, Limits, Worker};

worker
    .work(Limits { concurrency: 2, batch: 1_000 }, stop, async |deliveries: &[Delivery]| {
        // Write every delivery.envelope.payload in one insert.
        vec![Ok(()); deliveries.len()]
    })
    .await?;
```

## Give up on a message

A failure no retry can fix, such as a payload naming something that does not exist, goes straight to the dead stream instead of spending its retries. `retry()` in PHP requeues it once the fault is fixed.

```rust
use utopia_queue::Failure;

// The handler's result for the message:
Err(Failure::Permanent)
```

## Metrics

A worker records the histograms `Utopia\Queue\Server` records, under the same names, buckets and attributes, so Rust and PHP workers on one queue share their series: `messaging.process.wait.duration` and `messaging.process.message.size` when a message is received, and `messaging.process.duration` when it is committed or rejected.

They go to the OpenTelemetry global meter provider as it is when the worker joins. Install an SDK with an exporter before that, or they are not recorded.

## What stays in PHP

The worker joins the `worker` consumer that `Broker\Nats` provisions, and waits for it if it starts first. It reads the redelivery budget and backoff from that consumer. Dead letters land on the same subjects with the same headers, so PHP's `retry()` and failed counts see them. A message that cannot be decoded, or that reaches the spare delivery `Broker\Nats` provisions, is dead-lettered on arrival.

Provisioning, the max-deliveries advisory and `reap()` stay with the PHP workers.

## Contributing

Development happens in [appwrite/appwrite](https://github.com/appwrite/appwrite), where this crate lives at [`crates/utopia/queue`](https://github.com/appwrite/appwrite/tree/main/crates/utopia/queue). Run these commands from a checkout of it. The [contributing guide](https://utopia-docs.appwrite.network/contributing) covers each step.

### Test

```bash
cargo test -p utopia-queue
# The worker against a JetStream server, metrics included:
NATS_URL=nats://127.0.0.1:4222 cargo test -p utopia-queue -- --ignored
cargo clippy -p utopia-queue --all-targets -- -D warnings
cargo fmt --all --check
```

## License

BSD-3-Clause. See [LICENSE](LICENSE).
