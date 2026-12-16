# worker-screenshots

Consumes the `v1-screenshots` queue, captures light and dark site deployment previews concurrently through the Appwrite browser service, stores the PNGs in the configured storage device, updates the `deployments` and `sites` records, and publishes Realtime deployment updates to the console.

## Parity with PHP (`Appwrite\Platform\Modules\Functions\Workers\Screenshots`)

- **Ephemeral JWT auth:** signs HS256 `ephemeral_<jwt>` tokens with `_APP_OPENSSL_KEY_V{_APP_OPENSSL_KEY_CURRENT}` (`purpose: "key"`, `hostnameOverride`, `disabledMetrics`, `bannerDisabled`, `previewAuthDisabled`, `deploymentStatusIgnored`, `runtimeEphemeral`, 900s TTL).
- **Cloud Zero preview auth:** when `_APP_EDITION=cloud` and the project carries the `zero` label under a `zero`-plan team with a pending transfer secret, sends `x-appwrite-zero-token` (`HMAC-SHA256("zero-access", secret)`).
- **Concurrent theme capture:** requests `light` and `dark` themes in parallel (`1280×720`, `deviceScaleFactor: 1.5`, framework-aware sleep: `5000ms` for `vue`/`lynx`/`flutter`, `3000ms` otherwise).
- **Rollback & abandonment:** deletes any uploaded screenshot files and `bucket_{seq}` rows if saving or updating fails; abandons (acks without dead-lettering) missing deployments/sites, missing rules/buckets, unroutable-host errors, or the final NATS attempt.
- **Storage backends:** supports `local`, `s3` (custom endpoints / path-style / AWS S3), `dospaces`, `backblaze`, `linode`, and `wasabi` via `utopia-storage`.
- **Database backends:** supports MySQL/MariaDB, PostgreSQL, and MongoDB, shared tables (`_tenant`) and dedicated project tables, sharded project DB pools (`_APP_CONNECTIONS_DB_PROJECT`) and migration mappings (`_APP_DATABASE_MIGRATION_MAPPING`), with Utopia cache purging.
- **Telemetry:** exports `worker.screenshots.capture` counter and `worker.screenshots.capture.duration` histogram (`s`) alongside shared worker traces and logs.
