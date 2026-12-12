# task-stats-resources

Schedules active projects for resource usage counts (`v1-stats-resources`) and samples realtime connection concurrency into ClickHouse (`projects_usage_gauges`), matching `Appwrite\Platform\Tasks\StatsResources`.

## Parity with PHP

- **Scheduler & slots:** runs `utopia-schedule::Scheduler` (`tick: 1s`, `sync: min(interval, 60s)`, `snapshot: interval`, `MemoryStore`), placing `concurrency` on `Interval(interval)` and every project accessed in the last 24 hours on `Shifted::later(Interval(interval), crc32(id) % interval)`.
- **Platform DB backends:** keyset-paginates `<namespace>_projects` (default `_console`, configurable via `_APP_DATABASE_PLATFORM_NAMESPACE`) across PostgreSQL, MySQL/MariaDB, and MongoDB, selecting only `_uid` and `_id`.
- **Realtime concurrency:** verbatim port of `Appwrite\Usage\Concurrency` (5-minute buckets, 5-minute lag, 6-hour trailing window, 168-hour catchup floor, 50,000-row pagination with split-bucket re-read, 0-clamping, chunked 1,000-row `JSONEachRow` gauge writes).
- **Schema readiness & backpressure:** probes ClickHouse schema readiness with a 15-second TTL cache (disableable via `_APP_USAGE_READINESS_CHECK=disabled` when schema is provisioned out-of-band), checks advisory queue depth (`pending >= batch` skips the round with a `schedule.stats.backpressure` span) across NATS JetStream (`worker` consumer `num_pending`) and Redis (`LLEN`), and isolates errors per occurrence.
- **Telemetry & spans:** exports all 7 `utopia-schedule` golden-signal metrics via `utopia-telemetry::OpenTelemetry` and emits `utopia-span` NDJSON + optional Sentry envelopes via `appwrite-worker`.

## Extension Points

Downstream distributions can customize behavior without modifying CE code through either:

- **Configuration:** `_APP_DATABASE_PLATFORM_NAMESPACE`, `_APP_STATS_RESOURCES_EXTRA_PROJECTS` (comma-separated static project IDs always included in `snapshot()`), and `_APP_USAGE_READINESS_CHECK`.
- **Library entrypoint (`task_stats_resources::run_with`):** accepts custom [`Defaults`](src/lib.rs) and a `utopia_schedule::Source` decorator closure (mirroring PHP's `StatsResources::source()`), allowing downstream binaries to wrap `StatsSource` with arbitrary scheduling logic.
