<?php

namespace Utopia\Usage\Tests\E2E\Adapter;

use DateTimeImmutable;
use Exception;
use Utopia\Usage\Adapter\ClickHouse as ClickHouseAdapter;
use Utopia\Usage\Usage;

/**
 * The meter's reads (cloud rfc/usage.md, "Meter reads"), on tables carrying
 * the two projections exactly as the RFC defines them.
 */
class ClickHouseMeterTest extends ClickHouseTestCase
{
    private const string TEAM = '42';

    public function testEventTotalsAreReadByArrivalAndALateRowIsFlagged(): void
    {
        $adapter = $this->meterAdapter('utopia_usage_meter_events');
        $events = $this->resolveTableName($adapter, 'getEventsTableName');

        $this->event($adapter, $events, '7', 'network.requests', 5, '2026-11-10 10:15:00', '2026-11-10 10:15:03');
        $this->event($adapter, $events, '7', 'network.requests', 3, '2026-11-30 23:58:00', '2026-12-01 00:02:00');
        $this->event($adapter, $events, '7', 'network.requests', 100, '2026-11-15 09:00:00', '2026-12-01 01:00:00');
        $this->event($adapter, $events, '7', 'network.requests', 9, '2026-10-31 23:00:00', '2026-10-31 23:30:00');
        $this->event($adapter, $events, '8', 'network.requests', 2, '2026-11-20 12:00:00', '2026-11-20 12:00:01', team: '43');

        $totals = $adapter->getMeterEventTotals(self::TEAM, new DateTimeImmutable('2026-11-01 00:00:00'), new DateTimeImmutable('2026-12-01 00:00:00'));

        $this->assertSame([['tenant' => '7', 'metric' => 'network.requests', 'resourceType' => 'site', 'late' => false, 'value' => 5]], $totals, 'Only what arrived inside the window, and only the team\'s');

        $next = $adapter->getMeterEventTotals(self::TEAM, new DateTimeImmutable('2026-12-01 00:00:00'), new DateTimeImmutable('2027-01-01 00:00:00'));
        usort($next, static fn (array $a, array $b): int => $a['value'] <=> $b['value']);
        $this->assertSame([
            ['tenant' => '7', 'metric' => 'network.requests', 'resourceType' => 'site', 'late' => true, 'value' => 103],
        ], $next, 'Rows that happened before the window but arrived in it are billed here, flagged late');
    }

    public function testLatestTotalsFoldEnvironmentsIntoTheirParent(): void
    {
        $adapter = $this->meterAdapter('utopia_usage_meter_totals');
        $gauges = $this->resolveTableName($adapter, 'getGaugesTableName');

        $this->gauge($adapter, $gauges, '7', 'files.storage', 40, '2026-11-05 10:00:00');
        $this->gauge($adapter, $gauges, '7', 'files.storage', 50, '2026-11-20 10:00:00');
        $this->gauge($adapter, $gauges, '9', 'files.storage', 100, '2026-11-25 10:00:00', parent: '7');
        $this->gauge($adapter, $gauges, '11', 'files.storage', 30, '2026-09-01 10:00:00');
        $this->gauge($adapter, $gauges, '7', 'files.storage', 999, '2026-12-01 00:30:00');
        $this->gauge($adapter, $gauges, '7', 'storage', 5, '2026-11-20 10:00:00');

        $totals = $adapter->getMeterLatestTotals(self::TEAM, [['files.storage', 'project']], new DateTimeImmutable('2026-12-01 00:00:00'));
        usort($totals, static fn (array $a, array $b): int => strcmp($a['project'], $b['project']));

        $this->assertSame([
            ['project' => '11', 'metric' => 'files.storage', 'resourceType' => 'project', 'value' => 30],
            ['project' => '7', 'metric' => 'files.storage', 'resourceType' => 'project', 'value' => 150],
        ], $totals, 'Each tenant\'s latest reading before the end; the environment folded into its parent; an idle project\'s old total stands');
    }

    public function testLatestTotalsAreReadPerResourceType(): void
    {
        $adapter = $this->meterAdapter('utopia_usage_meter_types');
        $gauges = $this->resolveTableName($adapter, 'getGaugesTableName');

        $this->gauge($adapter, $gauges, '7', 'databases.storage', 300, '2026-11-20 10:00:00');
        $this->gauge($adapter, $gauges, '7', 'databases.storage', 100, '2026-11-20 10:00:01', resource: 'db1', type: 'database');
        $this->gauge($adapter, $gauges, '7', 'databases.storage', 200, '2026-11-20 10:00:01', resource: 'db2', type: 'database');
        $this->gauge($adapter, $gauges, '7', 'builds.storage', 7, '2026-11-20 10:00:00', resource: '7', type: 'build');
        $this->gauge($adapter, $gauges, '7', 'builds.storage', 99, '2026-11-20 10:00:01', resource: 'f1', type: 'function');

        $totals = $adapter->getMeterLatestTotals(self::TEAM, [['databases.storage', 'project'], ['builds.storage', 'build']], new DateTimeImmutable('2026-12-01 00:00:00'));
        usort($totals, static fn (array $a, array $b): int => strcmp($a['metric'], $b['metric']));

        $this->assertSame([
            ['project' => '7', 'metric' => 'builds.storage', 'resourceType' => 'build', 'value' => 7],
            ['project' => '7', 'metric' => 'databases.storage', 'resourceType' => 'project', 'value' => 300],
        ], $totals, 'The series the aggregation bills, not the per-resource rows written under the same metric name');
    }

    public function testASeriesThatGainedItsParentTagIsCountedOnce(): void
    {
        $adapter = $this->meterAdapter('utopia_usage_meter_retagged');
        $gauges = $this->resolveTableName($adapter, 'getGaugesTableName');

        $this->gauge($adapter, $gauges, '7', 'files.storage', 100, '2026-11-20 10:00:00');
        $this->gauge($adapter, $gauges, '9', 'files.storage', 40, '2026-11-09 10:00:00');
        $this->gauge($adapter, $gauges, '9', 'files.storage', 50, '2026-11-10 10:00:00', parent: '7');

        $totals = $adapter->getMeterLatestTotals(self::TEAM, [['files.storage', 'project']], new DateTimeImmutable('2026-12-01 00:00:00'));

        $this->assertSame([
            ['project' => '7', 'metric' => 'files.storage', 'resourceType' => 'project', 'value' => 150],
        ], $totals, 'The environment\'s reading from before the parent tag is not a second series');
    }

    public function testPerResourceStorageIsSummedPerResourceTypeAndAgesOutLikeTheAggregation(): void
    {
        $adapter = $this->meterAdapter('utopia_usage_meter_per_resource');
        $gauges = $this->resolveTableName($adapter, 'getGaugesTableName');

        $this->gauge($adapter, $gauges, '7', 'storage', 70, '2026-11-29 18:00:00', resource: 'f1', type: 'function');
        $this->gauge($adapter, $gauges, '7', 'storage', 20, '2026-11-30 22:00:00', resource: 'f2', type: 'function');
        $this->gauge($adapter, $gauges, '7', 'storage', 10, '2026-11-30 20:00:00', resource: 'b1', type: 'bucket');
        $this->gauge($adapter, $gauges, '7', 'storage', 15, '2026-11-30 21:00:00', resource: 'b1', type: 'bucket');
        $this->gauge($adapter, $gauges, '7', 'storage', 5, '2026-11-30 21:00:00', resource: 'b2', type: 'bucket');
        $this->gauge($adapter, $gauges, '7', 'storage', 300, '2026-11-30 21:00:00', resource: 'db1', type: 'database');
        $this->gauge($adapter, $gauges, '8', 'storage', 40, '2026-11-28 10:00:00', resource: 'f3', type: 'function', insertedAt: '2026-11-28 10:00:05');
        $this->gauge($adapter, $gauges, '8', 'storage', 60, '2026-11-28 10:00:00', resource: 'b3', type: 'bucket', insertedAt: '2026-11-28 11:30:00');
        $this->gauge($adapter, $gauges, '9', 'storage', 90, '2026-11-10 10:00:00', resource: 'b4', type: 'bucket');
        $this->gauge($adapter, $gauges, '10', 'storage', 30, '2026-11-29 20:00:00', resource: 'f4', type: 'function');
        $this->gauge($adapter, $gauges, '10', 'storage', 25, '2026-11-30 12:00:00', resource: 'f5', type: 'function');
        $this->gauge($adapter, $gauges, '7', 'storage', 999, '2026-12-01 00:30:00', resource: 'f2', type: 'function');

        $totals = $adapter->getMeterPerResourceLatest(['7', '8', '9', '10'], 'storage', ['function', 'bucket'], new DateTimeImmutable('2026-12-01 00:00:00'), 7, 24);
        usort($totals, static fn (array $a, array $b): int => [$a['tenant'], $a['resourceType']] <=> [$b['tenant'], $b['resourceType']]);

        $this->assertSame([
            ['tenant' => '7', 'resourceType' => 'bucket', 'value' => 20],
            ['tenant' => '7', 'resourceType' => 'function', 'value' => 20],
            ['tenant' => '8', 'resourceType' => 'bucket', 'value' => 60],
            ['tenant' => '8', 'resourceType' => 'function', 'value' => 40],
            ['tenant' => '10', 'resourceType' => 'function', 'value' => 25],
        ], $totals, 'Each resource\'s latest summed per type; a project still reporting keeps what reported in the day before the window\'s end, as the aggregation does; an idle project keeps its last recount, one snapshot time flushed in batches that arrive far apart; nothing inside the lookback is absent');
    }

    public function testAPerResourceLastNonZeroBillsADeletedProjectsResources(): void
    {
        $adapter = $this->meterAdapter('utopia_usage_meter_per_resource_deleted');
        $gauges = $this->resolveTableName($adapter, 'getGaugesTableName');

        $this->gauge($adapter, $gauges, '7', 'storage', 80, '2026-11-10 10:00:00', resource: 'f1', type: 'function');
        $this->gauge($adapter, $gauges, '7', 'storage', 30, '2026-11-11 10:00:00', resource: 'b1', type: 'bucket');
        $this->gauge($adapter, $gauges, '7', 'storage', 0, '2026-11-12 10:00:00', resource: 'f1', type: 'function');
        $this->gauge($adapter, $gauges, '7', 'storage', 0, '2026-11-12 10:00:00', resource: 'b1', type: 'bucket');

        $from = new DateTimeImmutable('2026-11-01 00:00:00');
        $to = new DateTimeImmutable('2026-12-01 00:00:00');
        $totals = $adapter->getMeterPerResourceLastNonZero(['7'], 'storage', ['function', 'bucket'], $from, $to, 7);
        usort($totals, static fn (array $a, array $b): int => strcmp($a['resourceType'], $b['resourceType']));

        $this->assertSame([
            ['tenant' => '7', 'resourceType' => 'bucket', 'value' => 30],
            ['tenant' => '7', 'resourceType' => 'function', 'value' => 80],
        ], $totals, 'A project deleted in the window is billed from each resource\'s last size, not from the deletion\'s zeros');
        $this->assertSame([], $adapter->getMeterPerResourceLatest(['7'], 'storage', ['function', 'bucket'], $to, 7, 24), 'Its zeros are older than the lookback by the next window');
    }

    public function testALastNonZeroTotalBillsAResourceDeletedDuringTheWindow(): void
    {
        $adapter = $this->meterAdapter('utopia_usage_meter_deleted');
        $gauges = $this->resolveTableName($adapter, 'getGaugesTableName');

        $this->gauge($adapter, $gauges, '7', 'files.storage', 80, '2026-11-10 10:00:00');
        $this->gauge($adapter, $gauges, '7', 'files.storage', 0, '2026-11-12 10:00:00');
        $this->gauge($adapter, $gauges, '8', 'files.storage', 60, '2026-10-01 10:00:00');
        $this->gauge($adapter, $gauges, '8', 'files.storage', 0, '2026-10-02 10:00:00');

        $from = new DateTimeImmutable('2026-11-01 00:00:00');
        $to = new DateTimeImmutable('2026-12-01 00:00:00');
        $latest = $adapter->getMeterLatestTotals(self::TEAM, [['files.storage', 'project']], $to);
        $lastNonZero = $adapter->getMeterLastNonZeroTotals(self::TEAM, [['files.storage', 'project']], $from, $to);

        $this->assertContains(['project' => '7', 'metric' => 'files.storage', 'resourceType' => 'project', 'value' => 0], $latest, 'The deletion zero is the latest reading');
        $this->assertSame([['project' => '7', 'metric' => 'files.storage', 'resourceType' => 'project', 'value' => 80]], $lastNonZero, 'Deleted in the window: billed from its last non-zero reading; deleted before it: nothing');
    }

    public function testResourceReadsUseTheirLookbackAndFilters(): void
    {
        $adapter = $this->meterAdapter('utopia_usage_meter_resources');
        $gauges = $this->resolveTableName($adapter, 'getGaugesTableName');
        $events = $this->resolveTableName($adapter, 'getEventsTableName');

        $this->gauge($adapter, $gauges, '7', 'dedicatedDatabases.storage', 10, '2026-11-29 10:00:00', resource: 'db1', ordinal: '0');
        $this->gauge($adapter, $gauges, '7', 'dedicatedDatabases.storage', 12, '2026-11-30 10:00:00', resource: 'db1', ordinal: '0');
        $this->gauge($adapter, $gauges, '7', 'dedicatedDatabases.storage', 99, '2026-11-30 11:00:00', resource: 'db1', ordinal: '1');
        $this->gauge($adapter, $gauges, '7', 'dedicatedDatabases.storage', 7, '2026-10-01 10:00:00', resource: 'db2', ordinal: '0');

        $from = new DateTimeImmutable('2026-11-01 00:00:00');
        $to = new DateTimeImmutable('2026-12-01 00:00:00');
        $storage = $adapter->getMeterResourceLatest(['7'], 'dedicatedDatabases.storage', $from, $to, 1, ['ordinal' => '0']);
        $this->assertSame([['tenant' => '7', 'resourceId' => 'db1', 'value' => 12]], $storage, 'Ordinal 0 only; a reading older than the lookback is absent');

        $this->event($adapter, $events, '7', 'dedicatedDatabases.inbound', 4, '2026-11-10 10:00:00', '2026-11-10 10:00:01', resource: 'db1');
        $this->event($adapter, $events, '7', 'dedicatedDatabases.outbound', 6, '2026-11-10 10:00:00', '2026-11-10 10:00:01', resource: 'db1');
        $this->event($adapter, $events, '7', 'dedicatedDatabases.inbound', 50, '2026-10-01 10:00:00', '2026-11-02 10:00:00', resource: 'db1');

        $bandwidth = $adapter->getMeterResourceSums(['7'], ['dedicatedDatabases.inbound', 'dedicatedDatabases.outbound'], $from, $to, 7);
        $this->assertSame([['tenant' => '7', 'resourceId' => 'db1', 'value' => 10]], $bandwidth, 'Inbound plus outbound that arrived in the window, within the event-time lookback');
    }

    public function testAProjectionServedReadFailsWithoutItsProjectionInsteadOfScanning(): void
    {
        $adapter = $this->meterAdapter('utopia_usage_meter_force');
        $database = $this->databaseName($adapter);
        $events = $this->resolveTableName($adapter, 'getEventsTableName');
        $gauges = $this->resolveTableName($adapter, 'getGaugesTableName');
        $from = new DateTimeImmutable('2026-11-01 00:00:00');
        $to = new DateTimeImmutable('2026-12-01 00:00:00');

        $this->event($adapter, $events, '7', 'network.requests', 5, '2026-11-10 10:15:00', '2026-11-10 10:15:03');
        $this->gauge($adapter, $gauges, '7', 'files.storage', 50, '2026-11-20 10:00:00');
        $this->assertCount(1, $adapter->getMeterEventTotals(self::TEAM, $from, $to));
        $this->assertCount(1, $adapter->getMeterLatestTotals(self::TEAM, [['files.storage', 'project']], $to));

        $this->queryRaw($adapter, "ALTER TABLE `{$database}`.`{$events}` DROP PROJECTION p_meter_events SETTINGS mutations_sync = 2");
        $this->queryRaw($adapter, "ALTER TABLE `{$database}`.`{$gauges}` DROP PROJECTION p_meter_readings SETTINGS mutations_sync = 2");

        foreach ([
            'events' => fn (): array => $adapter->getMeterEventTotals(self::TEAM, $from, $to),
            'latest' => fn (): array => $adapter->getMeterLatestTotals(self::TEAM, [['files.storage', 'project']], $to),
            'last non-zero' => fn (): array => $adapter->getMeterLastNonZeroTotals(self::TEAM, [['files.storage', 'project']], $from, $to),
        ] as $read => $call) {
            try {
                $call();
                $this->fail("The {$read} read scanned the base table instead of failing without its projection");
            } catch (Exception $error) {
                $this->assertStringContainsString('PROJECTION_NOT_USED', $error->getMessage(), $read);
            }
        }
    }

    public function testMeterReadsNeedSharedTables(): void
    {
        $adapter = new ClickHouseAdapter(
            getenv('CLICKHOUSE_HOST') ?: 'clickhouse',
            getenv('CLICKHOUSE_USER') ?: 'default',
            getenv('CLICKHOUSE_PASSWORD') ?: 'clickhouse',
            (int) (getenv('CLICKHOUSE_PORT') ?: 8123),
            (bool) (getenv('CLICKHOUSE_SECURE') ?: false),
            namespace: 'utopia_usage_meter_unshared',
            database: getenv('CLICKHOUSE_DATABASE') ?: 'default',
            sharedTables: false,
        );

        $this->expectExceptionMessage('needs shared tables');
        $adapter->getMeterEventTotals(self::TEAM, new DateTimeImmutable('2026-11-01'), new DateTimeImmutable('2026-12-01'));
    }

    private function meterAdapter(string $namespace): ClickHouseAdapter
    {
        $adapter = new ClickHouseAdapter(
            getenv('CLICKHOUSE_HOST') ?: 'clickhouse',
            getenv('CLICKHOUSE_USER') ?: 'default',
            getenv('CLICKHOUSE_PASSWORD') ?: 'clickhouse',
            (int) (getenv('CLICKHOUSE_PORT') ?: 8123),
            (bool) (getenv('CLICKHOUSE_SECURE') ?: false),
            namespace: $namespace,
            database: getenv('CLICKHOUSE_DATABASE') ?: 'default',
            sharedTables: true,
        );

        $database = $this->databaseName($adapter);
        $base = $this->resolveTableName($adapter, 'getTableName');
        foreach (['_events_daily_mv', '_events_daily', '_events', '_gauges', '_samples'] as $suffix) {
            $this->queryRaw($adapter, "DROP TABLE IF EXISTS `{$database}`.`{$base}{$suffix}` SYNC");
        }
        new Usage($adapter)->migrate();

        $events = $this->resolveTableName($adapter, 'getEventsTableName');
        $gauges = $this->resolveTableName($adapter, 'getGaugesTableName');
        $this->queryRaw($adapter, "ALTER TABLE `{$database}`.`{$events}` ADD PROJECTION IF NOT EXISTS p_meter_events (
            SELECT teamInternalId, tenant, metric, resourceType,
                   toStartOfHour(insertedAt, 'UTC') AS insertedHour,
                   toStartOfHour(time, 'UTC') AS eventHour,
                   sum(value) AS value
            GROUP BY teamInternalId, tenant, metric, resourceType, insertedHour, eventHour
        )");
        $this->queryRaw($adapter, "ALTER TABLE `{$database}`.`{$gauges}` ADD PROJECTION IF NOT EXISTS p_meter_readings (
            SELECT teamInternalId, tenant, parentInternalId, metric, resourceType, insertedAt, value
            ORDER BY teamInternalId, metric, resourceType, insertedAt
        )");

        return $adapter;
    }

    private function event(ClickHouseAdapter $adapter, string $table, string $tenant, string $metric, int $value, string $time, string $insertedAt, string $team = self::TEAM, string $resource = ''): void
    {
        $this->queryRaw(
            $adapter,
            "INSERT INTO `{$this->databaseName($adapter)}`.`{$table}` (id, tenant, teamInternalId, metric, value, time, insertedAt, resourceType, resourceId) VALUES "
            . '({id:String}, {tenant:String}, {team:String}, {metric:String}, {value:Int64}, {time:DateTime64(3)}, {insertedAt:DateTime64(3)}, {type:String}, {resource:String})',
            ['id' => bin2hex(random_bytes(8)), 'tenant' => $tenant, 'team' => $team, 'metric' => $metric, 'value' => $value, 'time' => $time, 'insertedAt' => $insertedAt, 'type' => $resource === '' ? 'site' : 'database', 'resource' => $resource],
        );
    }

    private function gauge(ClickHouseAdapter $adapter, string $table, string $tenant, string $metric, int $value, string $at, ?string $parent = null, string $resource = '', string $ordinal = '', string $type = 'project', ?string $insertedAt = null): void
    {
        $this->queryRaw(
            $adapter,
            "INSERT INTO `{$this->databaseName($adapter)}`.`{$table}` (id, tenant, teamInternalId, parentInternalId, metric, value, time, insertedAt, resourceType, resourceId, ordinal) VALUES "
            . '({id:String}, {tenant:String}, {team:String}, {parent:Nullable(String)}, {metric:String}, {value:Int64}, {at:DateTime64(3)}, {inserted:DateTime64(3)}, {type:String}, {resource:String}, {ordinal:String})',
            ['id' => bin2hex(random_bytes(8)), 'tenant' => $tenant, 'team' => self::TEAM, 'parent' => $parent ?? '\\N', 'metric' => $metric, 'value' => $value, 'at' => $at, 'inserted' => $insertedAt ?? $at, 'type' => $type, 'resource' => $resource, 'ordinal' => $ordinal],
        );
    }
}
