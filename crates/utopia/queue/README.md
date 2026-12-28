# Utopia Queue

[![Discord](https://img.shields.io/discord/564160730845151244?label=discord)](https://discord.gg/GSeTUeA)

Queue workers that share their NATS JetStream or Redis queues with [utopia-php/queue](https://github.com/utopia-php/queue).

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
utopia-queue = { git = "https://github.com/appwrite/appwrite" }
```

A worker in Rust takes messages from the same NATS JetStream or Redis queue as the `utopia-php/queue` workers, at the same time, and settles them the way `Broker\Nats` or `Broker\Redis` does. A queue can move to Rust one replica at a time.

## Consume a queue

Connect with the queue's `nats://` or `redis://` DSN, name the queue, and give `consume` a handler. Each call gets one message: `Ok` commits it, and an `Err` rejects it, to come back on the queue's backoff. Up to `concurrency` calls run at once, and a message is held from when it arrives until it is settled, so it does not go back to another worker meanwhile. Once `stop` completes, `consume` lets the running calls finish, settles their messages and returns.

```rust
use utopia_queue::{Consume, Delivery, Worker};

let worker = Worker::connect("nats://user:password@nats:4222", "v1-mails").await?;
let stop = std::future::pending::<()>(); // tokio::signal::ctrl_c(), say

worker
    .consume(Consume::adaptive(1, 64), stop, async |delivery: &Delivery| {
        // Process delivery.envelope.payload.
        Ok(())
    })
    .await?;
```

To run a worker as a Kubernetes Job, one started when there is work and expected to exit, add `.until_empty()`: `consume` then returns once a pull ends without a message and the running calls are settled.

## Concurrency and prefetch

`Consume::adaptive(min, max)` adjusts concurrency between `min` and `max` from handler latency, `Failure::Retry` outcomes, local Tokio scheduling lag, and Linux cgroup working-set memory pressure (`>50%` exits slow start, `>75%` freezes growth, `>85%` backs off), sizes prefetch automatically from handler duration and broker RTT (dropping to `0` on slow handlers or quiet queues), and shares ephemeral warm-start hints via the broker (JetStream KV bucket `utopia_queue_adaptive_r{replicas}` on NATS, or `utopia-queue.adaptive.<queue>` with a 5-minute TTL on Redis). Use `.with_broker_hints(false)` on least-privilege NATS accounts scoped strictly to `Q_<NAME>*`.

For fan-out or heterogeneous queues (multi-tenant webhooks, bimodal cache-hit/miss jobs, variable-size deletes), use `Consume::resource_bounded(min, max)` to adapt on Tokio CPU lag, cgroup memory, and `Failure::Retry` without latency-gradient backoff. For queues that need a strict ceiling (ordered work, external rate limits), use `Consume::fixed(concurrency, prefetch)`:

| Handler | Fixed prefetch |
| --- | --- |
| Slow: builds, deletes, mails, webhooks | 0. A message waiting behind a slow call is one another worker could be running, and one a stop has to wait for. |
| Quick, about a round trip | About `concurrency` |

Prefetch or not, held messages count against the consumer's `maxAckPending`, which every worker on the queue shares, and a stop runs them before it returns. Messages come from a pull request held open on the server and handed over as they arrive, so a quiet queue is not asked once per message.

## Consume in batches

For work that is cheaper done together, such as one insert for many rows, implement `Batch` and call `consume_batch`. `add` takes each message into the open batch as it arrives, `full` says when to write before the batch has `size` messages, and `flush` writes it. A batch is written at most `linger` after its first message. Each message is held until its batch is written and gets its own result: an `Err` from `add` fails it alone, an `Err` from `flush` fails the whole batch, and `flush` can fail some messages by their position.

```rust
use std::time::Duration;
use utopia_queue::{Batch, Batches, Delivery, Failure, Flushed, Worker};

#[derive(Default)]
struct Rows(Vec<serde_json::Value>);

impl Batch for Rows {
    fn add(&mut self, delivery: &Delivery) -> Result<(), Failure> {
        self.0.push(delivery.envelope.payload.clone());
        Ok(())
    }

    async fn flush(self) -> Flushed {
        // Write self.0 in one insert.
        Ok(Vec::new())
    }
}

let batches = Batches { linger: Duration::from_millis(500), size: 1_000 };
worker.consume_batch(batches, stop, Rows::default).await?;
```

There is no concurrency to set: `add` does not wait on anything, and one batch is written at a time while the next one fills. A worker holds at most `2 × size` messages, so a write slower than the next batch fills stops it taking more until the write ends.

## Give up on a message

A failure no retry can fix, such as a payload naming something that does not exist, goes straight to the dead stream instead of spending its retries. `retry()` in PHP requeues it once the fault is fixed.

```rust
use utopia_queue::Failure;

// The handler's result for the message, or add's in a batch:
Err(Failure::Permanent)
```

## Metrics

A worker records the histograms `Utopia\Queue\Server` records, under the same names, buckets and attributes, so Rust and PHP workers on one queue share their series: `messaging.process.wait.duration` and `messaging.process.message.size` when a message is received, and `messaging.process.duration` when it is committed or rejected. `consume` also exports `messaging.process.concurrency.limit` and `messaging.process.prefetch.limit` gauges under the same `messaging.destination.*` attributes.

They go to the OpenTelemetry global meter provider as it is when the worker joins. Install an SDK with an exporter before that, or they are not recorded.

## Provision a queue

`connect` provisions the queue before it consumes, as `Broker\Nats` does on a PHP worker's first receive: the `Q_<NAME>` work stream, the `Q_<NAME>_DEAD` dead stream and the `worker` consumer, created or rewritten to what the DSN's query says. The query is read as `Broker\Nats::fromDSN()` reads it (`ackWait`, `maxDeliver`, `replicas`, `backoff`, `deadMaxAge`, `duplicateWindow`, `maxAge`, `maxMsgSize`, `maxMsgs`, `maxBytes`, `discard`, `maxAckPending`, `maxWaiting`), and anything else in it is refused. Given the same DSN, a Rust worker and a PHP one write the same configuration, so a DSN change reaches the queue when either restarts.

A configuration built some other way goes to `join` as a `Provision`:

```rust
use std::time::Duration;
use utopia_queue::{Provision, Worker};

let provision = Provision { ack_wait: Duration::from_secs(120), max_deliver: 10, replicas: 3, ..Default::default() };
let worker = Worker::join(js, "v1-mails", &provision).await?;
```

A stream that another queue's name maps to is refused rather than rewritten.

## Publish to a queue

`Publisher` enqueues onto a queue on the connection a `nats://` or `redis://` DSN names, as `Broker\Nats::publish()` and `Broker\Redis::enqueue()` do with the JSON codec: the envelope `{pid, queue, timestamp, payload}`, as JSON that decodes to what PHP's `json_encode()` would have written (the bytes can differ: PHP escapes `/` and non-ASCII characters and writes `1.0` as `1`). Each call returns the message's `pid`.

```rust
use utopia_queue::Publisher;

let publisher = Publisher::connect("nats://user:password@nats:4222?replicas=3").await?;
publisher.publish("v1-audits", &serde_json::json!({ "events": [] })).await?;
```

On NATS JetStream a message goes to `q.<name>.normal` with `Content-Type: application/json` and `Nats-Msg-Id` set to its `pid`, and the publish waits for the stream's acknowledgement. A publish the server could not take yet (no stream leader, a lost connection, an acknowledgement that never came) is repeated on `Broker\Nats`'s schedule, with no new attempt after 10 seconds, and the stream's duplicate window stores a repeat once. A stream without a leader is asked again until then. An attempt waits 2 seconds for its answers before the next one starts, and a late answer still counts, so one message can take up to about 16 seconds once its stream exists. The read of the stream's owner before a queue's first publish is repeated the same way when no stream answers. When it gets no answer at all, the message is handed to the client all the same, which can still send it after reconnecting. A queue whose name has other characters than lowercase letters, digits, hyphens and underscores is not sent to before that answer. The client holds up to 8,192 messages for a connection it has lost, and a publish that started without one is not handed to it again before the next connection. A stream that does not exist is created from the DSN's query, as a worker would create it, and one another queue owns is refused. The client connects in the background, so a server that is down when the publisher is made fails publishes, not the caller's start.

On Redis a message is pushed onto `utopia-queue.queue.<name>`.

`Publisher::age` is `getQueueAge()`: how many seconds the oldest message no worker has taken yet has waited, 0 when none is waiting or the queue does not exist. A producer reads it to hold back while consumers are behind.

A message that could not be enqueued is returned as an error and counted in `messaging.publish.failures`, and so is one whose caller stopped waiting, by queue (`messaging.destination.name`), on the process's global OpenTelemetry meter provider. Install the provider before making the publisher.

## What stays in PHP

Dead letters land on the same subjects with the same headers, so PHP's `retry()` and failed counts see them. A message that cannot be decoded, or that reaches the spare delivery, is dead-lettered on arrival.

The max-deliveries advisory and `reap()` stay with the PHP workers.

## Redis

A `redis://[user:password@]host[:port]` DSN consumes the queue as `Broker\Redis` keeps it, with `Broker\Redis`'s own Lua scripts, so nothing is provisioned. A rejected message goes to the failed list, terminal or not, and waits there for PHP's `retry()`. Once a minute one worker on the queue returns reservations nobody claimed and requeues claims whose worker died, as `Broker\Redis::maintain()` does, whether that worker runs Rust or PHP.
