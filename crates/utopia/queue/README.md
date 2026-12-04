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
    .consume(Consume { concurrency: 6, prefetch: 0 }, stop, async |delivery: &Delivery| {
        // Process delivery.envelope.payload.
        Ok(())
    })
    .await?;
```

## Prefetch

`prefetch` messages wait ahead of the running calls, so a call that ends finds the next one waiting instead of asking the server for it. That saves one round trip per call, and it is held against the queue's maxAckPending, which every worker on the queue shares, and run before a stop returns. Choose it by how long a call takes:

| Handler | Prefetch |
| --- | --- |
| Slow: builds, deletes, mails, webhooks | 0. A message waiting behind a slow call is one another worker could be running, and one a stop has to wait for. |
| Quick, about a round trip | About `concurrency` |

Prefetch or not, messages come from a pull request held open on the server and handed over as they arrive, so a quiet queue is not asked once per message. PHP's `prefetch` defaults to `coroutines`; there is no default here.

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

## Store each message once

A queue delivers at least once: a worker killed after its write was stored, but before it acknowledged, has the messages delivered again, usually in another batch. To store each message once, implement `Store` and call `consume_once`. `add` takes a message in and returns its id, which every copy shares: the envelope's `pid` (kept through redeliveries and Redis requeues, and set by the publisher with `publish_with_id`) or an id in the payload. `begin` reads what of the messages is stored already, and `write` stores the rest together with the proof that it is stored, in one write the store commits whole or not at all.

The library does the rest. Copies in one batch are stored as the first; a copy another batch of the process is storing waits for it; each message is claimed in Redis across workers, and one another worker has goes back to the queue. A write that fails is never sent again: after a wait, the next attempt looks first. A lock store that can't be reached fails the attempt rather than storing unclaimed.

```rust
use std::collections::HashSet;
use std::time::Duration;
use utopia_queue::{Batches, Claims, Delivery, Failed, Failure, Lease, Once, Store, Worker};

#[derive(Default)]
struct Events(Vec<String>);

impl Store for Events {
    /// The ids the lookup found.
    type Attempt = HashSet<String>;

    fn add(&mut self, delivery: &Delivery) -> Result<String, Failure> {
        self.0.push(delivery.envelope.pid.clone());
        Ok(delivery.envelope.pid.clone())
    }

    async fn begin(&self, positions: &[usize]) -> Result<Self::Attempt, Failed> {
        // SELECT the markers of these ids.
        Ok(HashSet::new())
    }

    fn stored(&self, found: &Self::Attempt, position: usize) -> bool {
        found.contains(&self.0[position])
    }

    async fn write(&self, _: &Self::Attempt, positions: &[usize], lease: &Lease) -> Result<(), Failed> {
        lease.check()?;
        // INSERT the rows of these positions and their markers, as one part.
        Ok(())
    }
}

let once = Once {
    batches: Batches { linger: Duration::from_millis(500), size: 1_000 },
    claim: Duration::from_secs(120),
    fresh: Duration::from_secs(45),
    waits: vec![Duration::from_secs(5), Duration::from_secs(30)],
};
let claims = Claims::new(redis, "events:message");
worker.consume_once(&once, &claims, stop, &|failed: &Failed, attempt| eprintln!("{attempt}: {}", failed.error), Events::default).await?;
```

`claim` bounds how long a store that froze can take to commit a write before another worker may store the same messages, so it has to outlast `fresh` and the longest write together. A write that got no answer may still be running: return `Failed::running_until` with the store's own limit, and the next attempt waits that long before it looks.

## Give up on a message

A failure no retry can fix, such as a payload naming something that does not exist, goes straight to the dead stream instead of spending its retries. `retry()` in PHP requeues it once the fault is fixed.

```rust
use utopia_queue::Failure;

// The handler's result for the message, or add's in a batch:
Err(Failure::Permanent)
```

## Metrics

A worker records the histograms `Utopia\Queue\Server` records, under the same names, buckets and attributes, so Rust and PHP workers on one queue share their series: `messaging.process.wait.duration` and `messaging.process.message.size` when a message is received, and `messaging.process.duration` when it is committed or rejected.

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

`Publisher` enqueues onto a queue on the connection a `nats://` or `redis://` DSN names, as `Broker\Nats::publish()` and `Broker\Redis::enqueue()` do with the JSON codec: the envelope `{pid, queue, timestamp, payload}`, as JSON that decodes to what PHP's `json_encode()` would have written (the bytes can differ: PHP escapes `/` and non-ASCII characters and writes `1.0` as `1`). Each call returns the message's `pid`. `publish_with_id` and `publish_many_with_ids` take the id from the caller instead, so a retried publish is one message: name the work, never the clock.

```rust
use utopia_queue::Publisher;

let publisher = Publisher::connect("nats://user:password@nats:4222?replicas=3").await?;
publisher.publish("v1-audits", &serde_json::json!({ "events": [] })).await?;
```

On NATS JetStream a message goes to `q.<name>.normal` with `Content-Type: application/json` and `Nats-Msg-Id` set to its `pid`, and the publish waits for the stream's acknowledgement. A publish the server could not take yet (no stream leader, a lost connection, an acknowledgement that never came) is repeated on `Broker\Nats`'s schedule, for up to 10 seconds, and the stream's duplicate window stores a repeat once. A stream that does not exist is created from the DSN's query, as a worker would create it, and one another queue owns is refused. The client connects in the background, so a server that is down when the publisher is made fails publishes, not the caller's start.

On Redis a message is pushed onto `utopia-queue.queue.<name>`.

## What stays in PHP

Dead letters land on the same subjects with the same headers, so PHP's `retry()` and failed counts see them. A message that cannot be decoded, or that reaches the spare delivery, is dead-lettered on arrival.

The max-deliveries advisory and `reap()` stay with the PHP workers.

## Redis

A `redis://[user:password@]host[:port]` DSN consumes the queue as `Broker\Redis` keeps it, with `Broker\Redis`'s own Lua scripts, so nothing is provisioned. A rejected message goes to the failed list, terminal or not, and waits there for PHP's `retry()`. Once a minute one worker on the queue returns reservations nobody claimed and requeues claims whose worker died, under their own `pid`, as `Broker\Redis::maintain()` does, whether that worker runs Rust or PHP.
