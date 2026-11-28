A worker in Rust takes messages from the same NATS JetStream queue as the `utopia-php/queue` workers, at the same time, and settles them the way `Broker\Nats` does. A queue can move to Rust one replica at a time. This guide covers the common tasks.

## Consume a queue

Connect with the queue's `nats://` DSN, name the queue, and give `consume` a handler. Each call gets one message: `Ok` commits it, and an `Err` rejects it, to come back on the queue's backoff. Up to `concurrency` calls run at once, and a message is held from when it arrives until it is settled, so it does not go back to another worker meanwhile. Once `stop` completes, `consume` lets the running calls finish, settles their messages and returns.

```
use utopia_queue::{Consume, Delivery, Worker};

# async fn run() -> utopia_queue::Result<()> {
let worker = Worker::connect("nats://user:password@nats:4222", "v1-mails").await?;
let stop = std::future::pending::<()>(); // tokio::signal::ctrl_c(), say

worker
    .consume(Consume { concurrency: 6, prefetch: 0 }, stop, async |delivery: &Delivery| {
        // Process delivery.envelope.payload.
        Ok(())
    })
    .await?;
# Ok(())
# }
```

```php
use Utopia\DSN\DSN;
use Utopia\Queue;
use Utopia\Queue\Broker\Nats;
use Utopia\Queue\Consumer;
use Utopia\Queue\Message;

$consumer = fn (): Consumer => Nats::fromDSN(new DSN('nats://user:password@nats:4222'), 'worker-mails');
$server = new Queue\Server(new Queue\Adapter\Swoole($consumer, workerNum: 1));

$server
    ->job('v1-mails', 6)
    ->inject('message')
    ->action(function (Message $message) {
        // Process $message->getPayload(). A throw rejects it.
    });

$server->start();
```

## Prefetch

`prefetch` messages wait ahead of the running calls, so a call that ends finds the next one waiting instead of asking the server for it. That saves one round trip per call, and it is held against the queue's maxAckPending, which every worker on the queue shares, and run before a stop returns. Choose it by how long a call takes:

| Handler | Prefetch |
| --- | --- |
| Slow: builds, deletes, mails, webhooks | 0. A message waiting behind a slow call is one another worker could be running, and one a stop has to wait for. |
| Quick, about a round trip | About `concurrency` |
| [`batched`](#consume-in-batches) | 0. A call only waits for its batch, so `concurrency` already is the buffer: make it at least twice the largest batch, so the next fills while one is written. |

Prefetch or not, messages come from a pull request held open on the server and handed over as they arrive, so a quiet queue is not asked once per message. PHP's `prefetch` defaults to `coroutines`; there is no default here.

## Consume in batches

For work that is cheaper done together, such as one insert for many rows, implement `Batch` and pass `batched` as the handler. `add` takes each message in as it arrives, `full` says when to write before the linger ends, and `flush` writes the batch. A batch is written at most `linger` after its first message. Each message is held until its batch is written and gets its own result: an `Err` from `add` fails it alone, an `Err` from `flush` fails the whole batch, and `flush` can fail some messages by their position.

```
use std::time::Duration;
use utopia_queue::{Batch, Consume, Delivery, Failure, Flushed, Worker, batched};

#[derive(Default)]
struct Rows(Vec<serde_json::Value>);

impl Batch for Rows {
    fn add(&mut self, delivery: &Delivery) -> Result<(), Failure> {
        self.0.push(delivery.envelope.payload.clone());
        Ok(())
    }

    fn full(&self) -> bool {
        self.0.len() >= 1_000
    }

    async fn flush(self) -> Flushed {
        // Write self.0 in one insert.
        Ok(Vec::new())
    }
}

# async fn run(worker: Worker, stop: impl Future) -> utopia_queue::Result<()> {
let consume = Consume { concurrency: 2_000, prefetch: 0 };
worker.consume(consume, stop, batched(Duration::from_millis(500), Rows::default)).await?;
# Ok(())
# }
```

A batch holds at most `concurrency` messages, the calls `consume` runs at once. While one batch is written, the next one fills.

PHP has no batch handler: a job is one message.

## Give up on a message

A failure no retry can fix, such as a payload naming something that does not exist, goes straight to the dead stream instead of spending its retries. `retry()` in PHP requeues it once the fault is fixed.

```
use utopia_queue::Failure;

# fn result() -> Result<(), Failure> {
// The handler's result for the message, or add's in a batch:
Err(Failure::Permanent)
# }
```

```php
use Utopia\Queue\PermanentFailure;

throw new PermanentFailure('The region is not configured');
```

## What stays in PHP

The worker joins the `worker` consumer that `Broker\Nats` provisions, and waits for it if it starts first. It reads the redelivery budget and backoff from that consumer. Dead letters land on the same subjects with the same headers, so PHP's `retry()` and failed counts see them. A message that cannot be decoded, or that reaches the spare delivery `Broker\Nats` provisions, is dead-lettered on arrival.

Provisioning, the max-deliveries advisory and `reap()` stay with the PHP workers.
