# Messaging worker

Consumes the existing Messaging queue with utopia-queue. The API continues to publish the same jobs. To build the image from the repository root, run

```sh
docker build -f apps/worker-messaging/Dockerfile -t appwrite-worker-messaging-dev .
```

The binary accepts the same configuration file argument as worker-mails. Supply the existing queue, tenant database, cache, storage and provider settings. The worker uses the project record to select a database. `_APP_MESSAGING_QUEUE_NAME` defaults to `v1-messaging`. The process runs up to `_APP_WORKERS_NUM` × `_APP_WORKER_MAX_COROUTINES` deliveries, each with at most ten batches in flight. SIGTERM stops intake and drains active deliveries.

## Delivery boundaries

Scheduled messages move to processing under a row lock. An immediate job arrives already processing. Deliveries of one message in the same process serialize and recheck status. Draft, sent and failed messages are skipped. The worker never calls a provider inside a retryable database transaction.

An ambiguous provider reply ends that attempt. A known refusal may be retried. A refused push credential gets one refresh and repeat for the refused devices. Errors stored on a message have fixed descriptions. Internal SMS bypasses the message row and usage reporting.

As with PHP, a crash between provider acceptance and the terminal write can cause redelivery. Two worker processes can both see processing. Internal SMS is exposed until acknowledgement. No transaction spans the queue, database and provider. Drain the old consumer before switching and before reverting. Inspect interrupted sends before allowing redelivery.

## Comparison

The CI replay runs the PHP worker with an in-memory database and passes synthetic publisher envelopes and expected effects to Rust with fresh SQLite databases. Both use a loopback HTTP server in a container with external networking disabled. APNs and FCM use disposable signing keys. The OAuth exchange checks the grant type and presence of an assertion. Request comparison checks the method, path, content type and raw body. The signing token and transport headers are excluded. The comparison checks the message result, target expiry, usage events, push ledger and broker payload. Timestamps are checked for presence. Each external Rust job runs concurrently with a duplicate and then once more after commit.

The test explicitly expects a second Rust request on APNs token refusal and fixed error descriptions where PHP includes target or provider text. It covers the adapters named in the fixtures. It does not exercise a live broker, a production database or real provider accounts.
