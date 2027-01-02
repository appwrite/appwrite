# Changelog

## Unreleased

### Added

- The meter's reads (cloud `rfc/usage.md`, "Meter reads"), on the ClickHouse adapter,
  each for one team with the window floored to the hour by arrival
  (`toStartOfHour(insertedAt, 'UTC')`):
  `getMeterEventTotals()` (Q1, event totals with a `late` flag),
  `getMeterLatestTotals()` (Q2, the latest reading before the window's end) and
  `getMeterLastNonZeroTotals()` (Q3, the last non-zero reading inside it) for
  project-level series, asked for as `(metric, resourceType)` pairs and keyed by
  `(tenant, metric, resourceType)` as the billing aggregation reads them, with
  environments folded into the parent their latest reading names. They read
  the `p_meter_events` and `p_meter_readings` projections with
  `force_optimize_projection = 1`, so a table without them makes the read
  fail instead of scanning. `getMeterPerResourceLatest()` and
  `getMeterPerResourceLastNonZero()` read a metric written once per resource,
  such as `storage`, from the base table's sort key with an event-time
  lookback, summed per tenant and resource type, the latest dropping a
  resource silent for `staleAfterHours` before its tenant's newest reading.
  `getMeterResourceLatest()` (Q4) and `getMeterResourceSums()` (Q5) read per
  resource from the base table's sort key with an event-time lookback. All need
  shared tables. The README's "Meter reads" lists the projections they need.
- Gauges carry `parentInternalId`: the parent project's internal id when the
  tenant is an environment, NULL otherwise. It is a gauge-only dimension with
  a bloom_filter skip index; events have no such column, since callers already
  store an environment's events under its parent. `migrate()` adds the column
  and index to an existing gauges table without rewriting a part, and
  `inspect()` reports them missing until it has.
- A gauge batch names `parentInternalId` only when one of its rows sets it, so
  a gauges table that does not have the column yet keeps taking batches that
  leave it unset.
- The Database adapter's collection appends the gauge-only column and index
  after `type`, so a collection created by an earlier release keeps its order.
- `ClickHouse::switchInsertedAtDefault(string $type)` changes `insertedAt`'s
  default from `time` to `now64(3)`, so rows record when they reached the
  table. It is a metadata change and rewrites no part. It refuses while any
  part does not store the column, on the replica that answers or on any other
  replica of the cluster, because such a part would take the switch time for
  every row at its next merge. It returns `false` when the default is already
  `now64(3)`, and `migrate()` never moves it back.
- `ClickHouse::getInsertedAtBacklogAllReplicas(string $type)` lists the parts
  without the column on every replica of the cluster the server's `{cluster}`
  macro names, by replica and partition, through `clusterAllReplicas`. It
  returns `null` when the server has no such macro and the table is not
  replicated, and throws for a replicated table without one rather than
  checking a single replica.

### Changed

- Retention drops whole months. The events and `events_daily` TTL is now
  `toDateTime(toStartOfMonth(time) + INTERVAL 1 MONTH, 'UTC') + INTERVAL N DAY` with
  `ttl_only_drop_parts = 1`, so a row is kept for up to a month longer than the
  window and never less. The per-row TTL rewrote the oldest month and rebuilt
  its projections each time some rows expired. `setup()` moves an existing
  table over; `migrate()` still leaves an existing table's retention as it is.

### Fixed

- The ClickHouse adapter sends a read (`SELECT`, `WITH`, `SHOW`, `DESCRIBE`,
  `EXISTS`, `EXPLAIN`) once more, on a new request, when its connection was
  dropped (reset, refused, closed, broken pipe, empty reply). A read that
  timed out is not sent again, so a heavy query does not double the load on a
  server that is already slow.
  A pooled keep-alive connection that the server closed while idle fails its
  next request with "Connection reset by peer"; a caller that polls (such as
  cloud's `task-usage-inserted-at`, every 30 s) met it on the first read after
  each pause. Writes are still sent once, because a failed `INSERT` or `ALTER`
  may have run.
- `migrate()` no longer rebuilds a skip index over the whole table when it
  drops another index that duplicates it. An extra index with the same column
  and type as a defined one (such as an old `index-resource` beside
  `index-resourceType`) is dropped, and the defined index is materialized only
  when it was missing; a live, correct defined index is left as it is. Before,
  the drop always came with a table-wide `MATERIALIZE INDEX`.

## 0.18.0 — insertedAt

### Added

- The events and gauges tables carry `insertedAt DateTime64(3, 'UTC')`, when a
  row reached the table, defaulting to `time`. `migrate()` adds it to new and
  existing tables as a metadata-only change and never alters it afterwards, so
  a default switched later stays switched. Parts written before the column
  existed do not store it: reads evaluate the default, the row's own `time`.
- `ClickHouse::materializeInsertedAt(string $type, ?string $partition = null)`
  stores the column in those parts, as a mutation over one partition
  (`202611`) or, without one, the whole table. Nothing calls it for you, and
  it does not wait for the mutation.
- `inspect()` reports `column.missing` for a table without `insertedAt`, and
  `column.unmaterialized` with the partitions, parts and rows that do not
  store it yet.
- `ClickHouse::getInsertedAtBacklog(string $type)` returns the same as a list
  of `partition`, `parts` and `rows`, oldest first, for a caller that drives
  the materialization partition by partition; `null` when the table lacks the
  column. It reads the replica that answers.

Do not change the default to `now64()` until `inspect()` reports no
`column.unmaterialized` for the table: a part that does not store the column
reads the new default, and the next merge or mutation writes it, so every
older row would be stamped with that moment for good.

## 0.17.0 — utopia-php/database 10

### Added

- Events carry an `ordinal` dimension: the replica ordinal of a multi-node
  resource, `0` for the first member. Counters such as dedicated-database
  inbound, outbound and compute can now tell members apart the way gauges
  already could. `setup()` adds the column to an existing event table, and the
  daily materialized view still groups by resource identity, so billing sums
  every member.
- `Usage::inspect()` reports where the storage differs from what `migrate()`
  leaves, without changing it. The ClickHouse adapter lists missing tables,
  missing or drifted columns and skip indexes, an index that duplicates a
  defined one, a missing projection, the partitions whose parts a projection
  has not been built for, and mutations that are unfinished or failing. It
  does not compare retention or a projection's definition. Other adapters
  report nothing.
- `Usage::migrate()` brings an existing schema up to date (tables, the daily
  materialized view, columns, skip indexes and projections) without touching
  an existing table's retention. A table it creates carries the configured
  retention TTL from its `CREATE TABLE`. `setup()` is now `migrate()`
  followed by the retention TTL, so a deployment can roll out a new column
  without re-applying a TTL it has not reviewed. Adapters inherit a `migrate()` that runs `setup()`; the ClickHouse
  adapter overrides it.

### Fixed

- A grouped event read filtered on `teamInternalId` is served by a
  projection. The `resourceType` event projection now carries the team and
  is named `p_by_resourceType_teamInternalId`. `migrate()` adds it to an
  existing table, where it covers only parts written afterwards. Run
  `ALTER TABLE <events> MATERIALIZE PROJECTION p_by_resourceType_teamInternalId`
  once so older data is covered. On a large table run it one partition at a
  time, newest first, by appending `IN PARTITION <partition>` (`202611` for
  November 2026); without the clause every run rewrites the whole table.
  Until a partition is materialized, its older and newer parts do not merge
  with each other. The previous `p_by_resourceType` is left in
  place and still serves reads without a team filter. Drop it by hand once
  the new projection is materialized.
- The Database adapter's `setup()` (and so `migrate()`) adds the attributes
  and indexes an existing `usage` collection lacks. It used to stop at the
  existing collection, so a column added to the schema never reached a
  collection created before it.
- `migrate()` (and so `setup()`) converges dimension columns that predate
  their current type or codec, such as a `protocol` column created as
  `Nullable(String)` before it became `LowCardinality(Nullable(String))`, or
  `accept` without `CODEC(ZSTD(3))`. Columns it adds now carry their codec,
  matching a freshly created table. A type change schedules a ClickHouse
  mutation that rewrites the column. A codec change applies to parts written
  or merged afterwards. ClickHouse refuses to change a column that a skip
  index covers, so the covering indexes are dropped first, then added and
  materialized again once the column is converged.
- `migrate()` (and so `setup()`) realigns skip indexes that drifted from
  their definition. Before, it added indexes by name with `IF NOT EXISTS`,
  so a defined name with another expression or type stayed as it was, and an
  index kept under an old name, such as `index-resource` on `resourceType`
  from before the column was renamed, stayed next to the `index-resourceType`
  that duplicates it. Both are now dropped and the defined index is added and
  materialized, which schedules a ClickHouse mutation that builds the index
  for existing parts. A table whose indexes match is not altered.
- `Accumulator::flush()` writes at most 1,000 entries per `addBatch()` call
  and drops each batch from the buffer as soon as it is written. Before, it
  handed the whole buffer to one `addBatch()` call, which inserts in chunks,
  so when a later chunk failed the next flush wrote the earlier chunks again.

### Breaking

- Requires PHP 8.5 and utopia-php/database 10. The Docker test image builds
  on `php:8.5.8-cli-alpine`.

### Changed

- The Database adapter creates its collection through the utopia-php/database
  8 schema API (`Collection`, `Attribute` and `Index` models). The collection
  is unchanged: the same columns, in the same order, with the same types,
  sizes, flags and indexes as 0.16 (on MariaDB the table is identical).
  `setup()` still leaves an existing collection alone, so a collection
  created by 0.16 is reused as it is.
- `SQL::getAttributeDocuments()` and `SQL::getIndexDocuments()` return
  `Utopia\Database\Attribute` and `Utopia\Database\Index` models, which are
  still `Document`s. The index models no longer carry the ClickHouse-only
  `indexType` hint; the ClickHouse adapter reads it from
  `Metric::getEventIndexes()` / `Metric::getGaugeIndexes()` as before.
- The Database adapter compiles `contains()` through `containsString()`
  instead of the deprecated `contains()` factory. Matching is unchanged: a
  substring match on the column.
- `utopia-php/database` is required as `^10.3.1` (was `^7.0.0`) and
  `utopia-php/query` as `^0.8.0` (was `^0.6 || ^0.7`).

## Unreleased — query 0.6.x builder

### Changed

- Require `utopia-php/client` ^0.6.

### Added

- Added a separate immutable ClickHouse sample ledger for billable usage. A
  canonical identity covers environment, region, project/database internal
  IDs, member, generation, sequence and metric. Identical retries are
  deduplicated at read time; conflicting payloads, sequence gaps, bounded-read
  truncation and exact ingestion-ID watermark exclusions are explicit in
  `SampleResult`. Conflict representatives are selected as one physical tuple,
  never assembled from independent column aggregates.
- Added `Usage::addSamples()`, `Usage::getSampleWatermark()` and
  `Usage::findSamples()`. Existing events, gauges and daily rollups are
  unchanged and are not used as a canonical sample source.

### Breaking

- Bumped `utopia-php/query` from `0.1.*` to `0.6.*`, then widened to
  `^0.6 || ^0.7`. Array and object cursors work on both lines.
  `Query::getMethod()` now returns the `Utopia\Query\Method` enum
  instead of a string, and the `Query::TYPE_*` /
  `UsageQuery::TYPE_GROUP_BY_INTERVAL` / `UsageQuery::TYPE_GROUP_BY`
  string constants are gone. Compare against `Method::GroupByTimeBucket`
  and `Method::GroupBy` instead; the `UsageQuery::groupByInterval()`
  and `UsageQuery::groupBy()` factories are unchanged (`groupBy()` also
  accepts an array of columns now, matching the base class).
- The ClickHouse adapter compiles its SQL through the utopia-php/query
  ClickHouse builder and schema layer (typed named bindings, schema-level
  CREATE TABLE / materialized view). Emitted DDL and query semantics are
  unchanged; projections, dim-column backfills and the daily
  materialized-view body stay raw SQL because the schema layer cannot
  express them yet.
- `contains()` / `containsAny()` / `notContains()` keep the
  utopia-php/database substring semantics, but now compile through the
  builder to `position(column, needle)` instead of `LIKE '%needle%'`.
  Needles are matched literally, so `%` and `_` no longer need
  escaping. Matching behaviour is unchanged.

## 0.11.0 — sdk dimensions

### Added

- Two event-only SDK dimensions in `Metric::EVENT_COLUMNS` and
  `Metric::getEventSchema()`: `sdk` (originating SDK name, e.g.
  `web`, `flutter`, `console`, `cli`) and `sdkVersion` (e.g.
  `14.0.0`). Both are optional strings. In ClickHouse both map to
  `LowCardinality(Nullable(String))` with `CODEC(ZSTD(3))`. Existing
  tables auto-materialize the columns on `setup()` via the
  `ADD COLUMN IF NOT EXISTS` path. Gauges are unchanged; these columns
  are not added to the primary key or indexes.

## 0.10.0 — premium geo dimensions

### Added

- Nine event-only premium geo dimensions in `Metric::EVENT_COLUMNS`
  and `Metric::getEventSchema()`: `city`, `continentCode`,
  `subdivisions`, `isp`, `autonomousSystemNumber`,
  `autonomousSystemOrganization`, `connectionType`,
  `connectionUsageType`, `connectionOrganization`. All are optional
  strings. In ClickHouse the lower-cardinality dims (`continentCode`,
  `subdivisions`, `connectionType`, `connectionUsageType`,
  `autonomousSystemNumber`) are `LowCardinality(Nullable(String))`;
  the high-cardinality dims (`city`, `isp`,
  `autonomousSystemOrganization`, `connectionOrganization`) are plain
  `Nullable(String)`. Existing tables auto-materialize the columns on
  `setup()` via the `ADD COLUMN IF NOT EXISTS` path. Gauges are
  unchanged; these columns are not added to the primary key or
  indexes.

## 0.9.0 — resourceType rename + queued time + ip dim + gauge fill

### Breaking

- Renamed the `resource` dimension to `resourceType` across the
  events, gauges, and events-daily tables. All Metric column
  constants, schema definitions, indexes, projections
  (`p_by_resource*` → `p_by_resourceType*`), materialized-view
  dimension list, and the `Metric::getResource()` getter (now
  `Metric::getResourceType()`) follow the new name. Callers must
  rename the `resource` tag key on writes and any queries that
  filter/group by the old name. A one-time ClickHouse column rename
  plus data backfill is required for existing deployments; that
  migration lives in the cloud repo, not in this library.

### Added

- `Accumulator::collect()` accepts an optional `\DateTime $time`
  argument. When provided, the row is written at that moment; when
  omitted the ClickHouse adapter still stamps `now()`. Events with
  the same (tenant, metric, tags) fold into the earliest supplied
  time; gauges follow last-write-wins on both value and time.
- `Usage::addBatch()` payloads may carry a `time` field per row
  (`DateTime|string`) — the ClickHouse adapter threads it through
  `formatDateTime()`.
- New event-only `ip` dimension in `Metric::EVENT_COLUMNS` and
  `Metric::getEventSchema()`. Stored as
  `LowCardinality(Nullable(String))` in ClickHouse, indexed with a
  `bloom_filter`, size 45 chars (IPv6 max). Gauges are unchanged.
  `Metric::getIp()` is a typed accessor. The base-table primary key
  is intentionally not extended with `ip`.
- Gauge time-series reads now carry the last observed value forward
  across empty buckets inside the window (LOCF) instead of collapsing
  to zero. Events keep zero-fill. Return shape is unchanged.

## 0.4.0 — Per-dimension ClickHouse projections and auto-routing

This release accelerates grouped reads against the events and gauges
tables by declaring ClickHouse `PROJECTION`s on the base tables. The
ClickHouse optimizer transparently routes any grouped query whose
GROUP BY shape matches a projection — no library-level routing
scaffolding required.

The projections live on the base tables themselves:

- `projects_usage_events.p_by_path`
- `projects_usage_events.p_by_country`
- `projects_usage_events.p_by_service`
- `projects_usage_gauges.p_by_service`
- `projects_usage_gauges.p_by_resource`
- `projects_usage_gauges.p_by_resourceId`
- `projects_usage_gauges.p_by_resource_resourceId`

`Usage::find()` issues a normal `GROUP BY` against the base table; the
optimizer picks the matching projection when one exists. The decision
is visible per query via `system.query_log.projections`.

### Upgrade note: projections are empty for pre-upgrade data

ClickHouse projections only capture rows inserted **after** the
projection is declared. Rows already in the events / gauges tables at
upgrade time are not materialized into the projection by
`ADD PROJECTION` alone. Queries that hit only pre-upgrade days will
return the same result either way (the optimizer falls back to the
base table when the projection can't satisfy the read), but to gain
the routing win on historical days you need to materialize each
projection per partition:

```sql
-- Materialize one partition at a time during off-peak hours.
ALTER TABLE <ns>_usage_events
  MATERIALIZE PROJECTION p_by_path
  IN PARTITION 'YYYYMM' SETTINGS mutations_sync = 2;
```

Repeat for `p_by_country`, `p_by_service` on events and
`p_by_service`, `p_by_resource`, `p_by_resourceId` on gauges. Throttle
by partition if the source table is large. Greenfield installs need
no action — projections capture all subsequent inserts.

### Other notable changes

- The pre-existing events daily MV (`projects_usage_events_daily`)
  and its routing in `Usage::sum()` / `Usage::getTotal()` are
  unchanged. The flat-sum path still chooses `daily` / `hybrid` /
  `raw` based on the query shape; the route log surfaces that choice.
- Gauges schema gains `service` and `resource` columns (idempotent
  `ALTER` applied in `setup()` for existing deployments).
- `ALTER TABLE ... MODIFY SETTING lightweight_mutation_projection_mode = 'rebuild'`
  is applied to the events and gauges tables so `DELETE` (the purge
  path) re-materializes affected projection parts atomically.
- The dual-read sampler now applies only to the events daily MV path
  (the one source that can drift from raw). Projection-routed reads
  are derived in the same write transaction as the parent insert and
  cannot diverge, so they're not sampled.
- The `daily` route on the events flat-sum path now requires both
  `time` bounds to fall on UTC midnight. A caller passing a mid-day
  bound (e.g. `time >= '2026-06-10 12:00:00'`) falls back to the raw
  scan; the daily MV stores rows at `toStartOfDay(time)` and a
  mid-day predicate would otherwise exclude the partial start day
  and over-include the partial end day.
- Narrow purges that target a column the events daily MV does not
  carry (e.g. `Query::equal('path', [...])`) AND carry no `time`
  bound are now treated as a no-op on the daily side. The raw
  events table still receives the narrow delete; the daily MV is
  left to overwrite stale rows on the next ingest cycle rather
  than issuing an unbounded `DELETE WHERE 1=1` that would wipe
  unrelated metrics. `value` is also removed from the daily-safe
  filter set: the daily `value` is a SUMmed aggregate, not a raw
  event value.
