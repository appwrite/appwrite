# worker-webhooks

Rust worker for the `v1-webhooks` queue. Replaces `Appwrite\Platform\Workers\Webhooks` (`bin/worker-webhooks`) on MySQL/MariaDB and PostgreSQL installations (self-hosted Compose stays on the PHP worker until MongoDB support lands).

## Behavior

- Consumes `v1-webhooks` from NATS JetStream or Redis via `utopia-queue`, sharing the `worker` durable consumer with PHP during rolling deployments and draining cleanly on `SIGTERM`.
- Resolves the project and its enabled webhooks from the platform database (`MySQL`/`MariaDB` or `PostgreSQL`), decrypting `httpPass` with `_APP_OPENSSL_KEY_V*`.
- Signs deliveries with both `X-Appwrite-Webhook-Signature` (HMAC-SHA1) and `X-Appwrite-Webhook-Signature-256` (HMAC-SHA256 over `deliveryId.timestamp.body`), enforces SSRF protection (`PublicInternet` + `_APP_ALLOWED_INTERNAL_ADDRESSES`) at TCP dial time via `utopia-client`, and caps response bodies at 5 MiB.
- Tracks per-webhook redeliveries in Redis (`redelivery:webhooks:<md5>`) so retries re-send only failed webhooks under the same delivery ID.
- Atomically increments `attempts` and claims the pause transition (`enabled = false`) at `_APP_WEBHOOK_MAX_FAILED_ATTEMPTS` (default `10`) under a row lock (`SELECT ... FOR UPDATE`), purges cached `webhooks`/`projects` documents, publishes owner pause notifications (`v1-notifications`), and emits `webhooks.events.sent` / `webhooks.events.failed` usage metrics (`v1-stats-usage`).
- Logs receiver delivery failures to stdout (`error.type: webhook_delivery_failed`) and retries them through the broker without sending alerts to Sentry.

## Development

```sh
cargo test --manifest-path apps/worker-webhooks/Cargo.toml
docker build -f apps/worker-webhooks/Dockerfile -t appwrite/appwrite:dev-worker-webhooks .
```
