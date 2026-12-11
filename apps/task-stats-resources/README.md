# task-stats-resources

Schedules active projects for resource usage counts (`v1-stats-resources`) and samples realtime connection concurrency into ClickHouse (`projects_usage_gauges`), matching `Appwrite\Platform\Tasks\StatsResources` (CE) and `Appwrite\Cloud\Platform\Tasks\StatsResources` (Cloud).

## Parity with PHP

- **Scheduler & slots:** runs `utopia-schedule::Scheduler` (`tick: 1s`, `sync: min(interval, 60s)`, `snapshot: interval`, `MemoryStore`), placing `concurrency` on `Interval(interval)` and every project accessed in the last 24 hours on `Shifted::later(Interval(interval), crc32(id) % interval)`.
- **Cloud manager region:** when `_APP_EDITION=cloud` and `_APP_REGION=fra`, also schedules `console` in `snapshot()`.
- **Platform DB backends:** keyset-paginates `<namespace>_projects` (`_console` on self-hosted CE, `console15x` on Cloud, overridable via `_APP_DATABASE_PLATFORM_NAMESPACE`) across PostgreSQL, MySQL/MariaDB, and MongoDB, selecting only `_uid` and `_id`.
- **Realtime concurrency:** verbatim port of `Appwrite\Usage\Concurrency` (5-minute buckets, 5-minute lag, 6-hour trailing window, 168-hour catchup floor, 50,000-row pagination with split-bucket re-read, 0-clamping, chunked 1,000-row `JSONEachRow` gauge writes).
- **Schema readiness & backpressure:** checks ClickHouse schema readiness (15s TTL) on self-hosted CE (bypassed on Cloud), checks advisory queue depth (`pending >= batch` skips the round with a `schedule.stats.backpressure` span) across NATS JetStream (`worker` consumer `num_pending`) and Redis (`LLEN`), and isolates errors per occurrence.
- **Telemetry & spans:** exports all 7 `utopia-schedule` golden-signal metrics via `utopia-telemetry::OpenTelemetry` and emits `utopia-span` NDJSON + optional Sentry envelopes via `appwrite-worker`.
