A worker in Rust takes messages from the same NATS JetStream queue as the `utopia-php/queue` workers, at the same time, and settles them the way `Broker\Nats` does. A queue can move to Rust one replica at a time. This guide covers the common tasks.

## Work a queue

Connect with the queue's `nats://` DSN, name the queue, and give `work` a handler. Each call gets the messages it is to process and returns one result per message, in order: `Ok` commits it, and an `Err` rejects it, to come back on the queue's backoff. `concurrency` calls run at once, and each call's messages are held while it runs, so none goes back to another worker before it ends. Once `stop` completes, `work` lets the running calls finish, settles their messages and returns.

```
use utopia_queue::{Delivery, Limits, Worker};

# async fn run() -> utopia_queue::Result<()> {
let worker = Worker::connect("nats://user:password@nats:4222", "v1-executions").await?;
let stop = std::future::pending::<()>(); // tokio::signal::ctrl_c(), say

worker
    .work(Limits { concurrency: 6, batch: 1 }, stop, async |deliveries: &[Delivery]| {
        // Process deliveries[0].envelope.payload.
        [Ok(())]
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

$consumer = fn (): Consumer => Nats::fromDSN(new DSN('nats://user:password@nats:4222'), 'worker-executions');
$server = new Queue\Server(new Queue\Adapter\Swoole($consumer, workerNum: 1));

$server
    ->job('v1-executions', 6)
    ->inject('message')
    ->action(function (Message $message) {
        // Process $message->getPayload(). A throw rejects it.
    });

$server->start();
```

## Work in batches

A `batch` over 1 gives a call up to that many messages, for work that is cheaper done together, such as one insert for many rows. A call never waits for a batch to fill: it takes what has arrived, so a quiet queue gets calls of one message and a backlog gets full ones. Each message still has its own result, so one bad message fails alone, and a result left out retries its message.

```
use utopia_queue::{Delivery, Limits, Worker};

# async fn run(worker: Worker, stop: impl Future) -> utopia_queue::Result<()> {
worker
    .work(Limits { concurrency: 2, batch: 1_000 }, stop, async |deliveries: &[Delivery]| {
        // Write every delivery.envelope.payload in one insert.
        vec![Ok(()); deliveries.len()]
    })
    .await?;
# Ok(())
# }
```

PHP has no batch: each call is one message.

## Give up on a message

A failure no retry can fix, such as a payload naming something that does not exist, goes straight to the dead stream instead of spending its retries. `retry()` in PHP requeues it once the fault is fixed.

```
use utopia_queue::Failure;

# fn result() -> Result<(), Failure> {
// The handler's result for the message:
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
