<?php

namespace Utopia\Usage\Tests\E2E\Adapter;

use Utopia\Usage\Adapter\ClickHouse as ClickHouseAdapter;
use Utopia\Usage\Usage;

/**
 * An environment's gauges are stored under its own tenant. `parentInternalId`
 * names the project it bills to, so a reader can fold them without a lookup
 * that a deleted environment no longer answers.
 */
class ClickHouseGaugeParentTest extends ClickHouseTestCase
{
    public function testInOneBatchAGaugeStoresItsParentAndOneWithoutItStoresNull(): void
    {
        $adapter = $this->freshAdapter('utopia_usage_gauge_parent_new');
        $usage = new Usage($adapter);
        $usage->migrate();

        $this->assertTrue($usage->addBatch([
            ['tenant' => '9', 'metric' => 'storage', 'value' => 1, 'time' => '2026-11-03 10:00:00', 'tags' => ['parentInternalId' => '7']],
            ['tenant' => '7', 'metric' => 'storage', 'value' => 1, 'time' => '2026-11-03 10:00:00', 'tags' => []],
        ], Usage::TYPE_GAUGE));

        $this->assertSame([
            ['tenant' => '7', 'parentInternalId' => null],
            ['tenant' => '9', 'parentInternalId' => '7'],
        ], $this->parents($adapter));
        $this->assertSame([], $usage->inspect());
    }

    public function testMigrateAddsTheColumnToAnExistingGaugeTable(): void
    {
        $adapter = $this->freshAdapter('utopia_usage_gauge_parent_existing');
        $gauges = $this->resolveTableName($adapter, 'getGaugesTableName');
        $usage = new Usage($adapter);
        $usage->migrate();
        $this->queryRaw($adapter, "ALTER TABLE `{$this->databaseName($adapter)}`.`{$gauges}` DROP INDEX `index-parentInternalId`, DROP COLUMN `parentInternalId`");

        $this->assertContains("{$gauges} column.missing parentInternalId", $this->summarize($usage->inspect()));
        $refused = null;
        try {
            $stored = $usage->addBatch([[
                'tenant' => '9',
                'metric' => 'storage',
                'value' => 1,
                'time' => '2026-11-03 10:00:00',
                'tags' => ['parentInternalId' => '7'],
            ]], Usage::TYPE_GAUGE);
        } catch (\Exception $e) {
            $refused = $e;
        }
        $this->assertNotNull($refused, 'An insert naming a column the table lacks was accepted: ' . \var_export($stored ?? null, true));
        $this->assertStringContainsString('parentInternalId', $refused->getMessage());
        $this->assertSame('0', $this->total($adapter, $gauges), 'Nothing of the refused insert was stored');

        $usage->migrate();

        $this->assertSame([], $usage->inspect());
        $this->gauge($usage, '9', ['parentInternalId' => '7']);
        $this->assertSame([['tenant' => '9', 'parentInternalId' => '7']], $this->parents($adapter));
    }

    public function testAGaugeBatchWithoutAParentStillWritesToATableWithoutTheColumn(): void
    {
        $adapter = $this->freshAdapter('utopia_usage_gauge_parent_old_table');
        $gauges = $this->resolveTableName($adapter, 'getGaugesTableName');
        $usage = new Usage($adapter);
        $usage->migrate();
        $this->queryRaw($adapter, "ALTER TABLE `{$this->databaseName($adapter)}`.`{$gauges}` DROP INDEX `index-parentInternalId`, DROP COLUMN `parentInternalId`");

        $this->gauge($usage, '7', []);
        $this->gauge($usage, '8', ['ordinal' => '1']);

        $this->assertSame('2', $this->total($adapter, $gauges), 'A release that knows the column must keep writing to a table that does not have it yet');
    }

    public function testTheEventsTableHasNoParentColumn(): void
    {
        $adapter = $this->freshAdapter('utopia_usage_gauge_parent_events');
        $usage = new Usage($adapter);
        $usage->migrate();

        $refused = null;
        try {
            $usage->addBatch([[
                'tenant' => '9',
                'metric' => 'requests',
                'value' => 1,
                'time' => '2026-11-03 10:00:00',
                'tags' => ['parentInternalId' => '7'],
            ]], Usage::TYPE_EVENT);
        } catch (\Exception $e) {
            $refused = $e;
        }
        $this->assertNotNull($refused, 'An event accepted parentInternalId');
        $this->assertStringContainsString("Unknown column 'parentInternalId'", $refused->getMessage());
    }

    /**
     * @param array<string, string> $tags
     */
    private function gauge(Usage $usage, string $tenant, array $tags): void
    {
        $this->assertTrue($usage->addBatch([[
            'tenant' => $tenant,
            'metric' => 'storage',
            'value' => 1,
            'time' => '2026-11-03 10:00:00',
            'tags' => ['service' => 'storage', 'resourceType' => 'bucket', 'resourceId' => 'b1', ...$tags],
        ]], Usage::TYPE_GAUGE));
    }

    /**
     * @return list<array{tenant: string, parentInternalId: string|null}>
     */
    private function parents(ClickHouseAdapter $adapter): array
    {
        $table = $this->resolveTableName($adapter, 'getGaugesTableName');
        $json = json_decode($this->queryRaw($adapter, "SELECT tenant, parentInternalId FROM `{$this->databaseName($adapter)}`.`{$table}` ORDER BY tenant FORMAT JSON"), true);
        $data = is_array($json) && is_array($json['data'] ?? null) ? $json['data'] : [];

        return array_values(array_map(
            static fn (array $row): array => [
                'tenant' => is_string($row['tenant'] ?? null) ? $row['tenant'] : '',
                'parentInternalId' => is_string($row['parentInternalId'] ?? null) ? $row['parentInternalId'] : null,
            ],
            array_filter($data, is_array(...)),
        ));
    }

    /**
     * @param list<array{table: string, kind: string, name: string, detail: string}> $findings
     * @return list<string>
     */
    private function summarize(array $findings): array
    {
        return array_map(
            static fn (array $finding): string => "{$finding['table']} {$finding['kind']} {$finding['name']}",
            $findings,
        );
    }

    private function freshAdapter(string $namespace): ClickHouseAdapter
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

        return $adapter;
    }

    private function total(ClickHouseAdapter $adapter, string $table): string
    {
        $json = json_decode($this->queryRaw($adapter, "SELECT count() AS total FROM `{$this->databaseName($adapter)}`.`{$table}` FORMAT JSON"), true);
        $data = is_array($json) && is_array($json['data'] ?? null) ? $json['data'] : [];
        $row = $data[0] ?? null;
        $total = is_array($row) ? ($row['total'] ?? null) : null;

        return is_scalar($total) ? (string) $total : '';
    }
}
