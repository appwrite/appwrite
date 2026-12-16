# Messaging worker

Consumes the existing Messaging queue with utopia-queue. The API continues to publish the same jobs. To build the image from the repository root, run

```sh
docker build -f apps/worker-messaging/Dockerfile -t appwrite-worker-messaging-dev .
```

The binary accepts the same configuration file argument as worker-mails. Supply the existing queue, tenant database, cache, storage and provider settings. The worker uses the project record to select a database. `_APP_MESSAGING_QUEUE_NAME` defaults to `v1-messaging`. The process runs up to `_APP_WORKERS_NUM` × `_APP_WORKER_MAX_COROUTINES` deliveries, each with at most ten batches in flight. SIGTERM stops intake and drains active deliveries.

## Delivery boundaries

The worker locks the message row and claims a scheduled or immediate job by writing processing and a fixed unconfirmed delivery error in the same transaction. The marker is visible until the owner commits the result. Competitors skip a claimed row. Draft and terminal jobs are also skipped. Calls to providers run outside database transactions.

The first route for an address wins across topics, users, explicit targets and raw emails. For mail with copies, an extra audience scan excludes every primary from CC and BCC. BCC takes precedence over CC. Only the first primary receives the remaining copy list. This can split one provider request into two while keeping one usage event per original batch. A broker publish and a wake signal are separate effects. A whole-batch exception stores one error and counts each failed recipient. Known refusals may be retried. A refused push credential gets one refresh and repeat for the refused devices. An ambiguous reply ends the attempt.

Internal SMS has no message row or usage event. Before sending, PHP and Rust each attempt to insert a receipt keyed by a digest of the publisher's message ID in the project's existing database cache index. Only the successful insert permits sending. Both publishers use a fresh database ID for a phone token, verification, challenge or invitation SMS. The first eight hexadecimal digits encode Unix seconds. This gives both workers the original age even if a broker changes its PID, timestamp or attempt count. An invalid ID fails closed. The receipt contains no recipient or message. Maintenance collects receipts on the normal cache schedule. Set the same existing `_APP_MAINTENANCE_RETENTION_CACHE` on maintenance and worker processes. Jobs at least that old are refused. Keep receipts intact while jobs are eligible and drain pending jobs before changing retention.

After dispatch, retry only the final database write. If all three writes fail, dead-letter the job and leave the marker. A crash after claiming may prevent delivery, lose usage accounting or leave a partial send. Reconcile interrupted jobs against provider records before taking any action. Never clear a receipt to retry an unknown send. Drain one consumer before switching. The accompanying PHP worker recognizes claimed external messages and internal receipts on redelivery. Older images lack these checks.

## Comparison

The CI replay runs the PHP worker with an in-memory database and passes synthetic publisher envelopes and expected effects to Rust with fresh SQLite databases. Both use a loopback HTTP server in a container with external networking disabled. APNs and FCM use disposable signing keys. The OAuth exchange checks the grant type and presence of an assertion. Request comparison checks the method, path, content type and raw body. The signing token and transport headers are excluded. The comparison checks the message result, target expiry, usage events, push ledger and broker payload. Timestamps are checked for presence. Two independent SQLite connections process concurrent copies and redelivery. A trigger blocks terminal writes in one case. A forced comparison mismatch verifies that only the fixture, field and index appear in diagnostics.

The SMS replay passes a PHP receipt to Rust and a Rust receipt to PHP. It models Redis requeue and NATS redrive with synthetic envelopes. The overlap fixture expects one delivery instead of four. The test also expects a second Rust request on APNs token refusal and fixed error descriptions where PHP includes target or provider text. It covers the adapters named in the fixtures. It does not exercise a live broker, a production database or real provider accounts.
