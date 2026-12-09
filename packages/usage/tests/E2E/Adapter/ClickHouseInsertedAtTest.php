<?php

namespace Utopia\Usage\Tests\E2E\Adapter;

use Utopia\Usage\Adapter\ClickHouse as ClickHouseAdapter;
use Utopia\Usage\Usage;

/**
 * `insertedAt` arrives on tables that already hold rows. Until every part
 * stores it, its default is evaluated at read time, so it has to be `time`
 * and stay `time` until materializeInsertedAt() has rewritten every part.
 */
class ClickHouseInsertedAtTest extends ClickHouseTestCase
{
    public function testANewTableStoresInsertedAtAsTimeOnInsert(): void
    {
        $adapter = $this->freshAdapter('utopia_usage_inserted_at_new');
        $usage = new Usage($adapter);
        $usage->migrate();

        $this->insert($usage, '2026-11-03 10:00:00');

        foreach (['getEventsTableName', 'getGaugesTableName'] as $accessor) {
            $table = $this->resolveTableName($adapter, $accessor);
            $this->assertSame(1, $this->partsStoring($adapter, $table), "{$table}: a part written after the column exists stores it");
            $this->assertSame([['2026-11-03 10:00:00.000', '2026-11-03 10:00:00.000']], $this->insertedAndTime($adapter, $table));
        }
        $this->assertSame([], $usage->inspect());
    }

    public function testRowsWrittenBeforeTheColumnReadTimeUntilMaterializedPartitionByPartition(): void
    {
        $adapter = $this->freshAdapter('utopia_usage_inserted_at_legacy');
        $database = $this->databaseName($adapter);
        $eventsName = $this->resolveTableName($adapter, 'getEventsTableName');
        $gaugesName = $this->resolveTableName($adapter, 'getGaugesTableName');

        $usage = new Usage($adapter);
        $usage->migrate();
        foreach ([$eventsName, $gaugesName] as $table) {
            $this->queryRaw($adapter, "ALTER TABLE `{$database}`.`{$table}` DROP COLUMN `insertedAt` SETTINGS mutations_sync = 2");
        }
        $this->insert($usage, '2026-10-20 08:00:00');
        $this->insert($usage, '2026-11-03 10:00:00');

        $this->assertSame([
            "{$eventsName} column.missing insertedAt",
            "{$gaugesName} column.missing insertedAt",
        ], $this->summarize($usage->inspect()));
        $this->assertNull($adapter->getInsertedAtBacklog(Usage::TYPE_EVENT));

        $usage->migrate();
        $this->assertSame([
            ['partition' => '202610', 'parts' => 1, 'rows' => 1],
            ['partition' => '202611', 'parts' => 1, 'rows' => 1],
        ], $adapter->getInsertedAtBacklog(Usage::TYPE_EVENT));

        $findings = $usage->inspect();
        $this->assertSame([
            "{$eventsName} column.unmaterialized insertedAt",
            "{$gaugesName} column.unmaterialized insertedAt",
        ], $this->summarize($findings));
        $this->assertSame('parts without it, by partition: 202610 (1 parts, 1 rows), 202611 (1 parts, 1 rows)', $findings[0]['detail']);
        $this->assertSame([
            ['2026-10-20 08:00:00.000', '2026-10-20 08:00:00.000'],
            ['2026-11-03 10:00:00.000', '2026-11-03 10:00:00.000'],
        ], $this->insertedAndTime($adapter, $eventsName), 'A part without the column reads its default, the row\'s own time');

        $this->insert($usage, '2026-12-01 09:00:00');
        $this->assertSame(
            'parts without it, by partition: 202610 (1 parts, 1 rows), 202611 (1 parts, 1 rows)',
            $this->detailFor($usage->inspect(), $eventsName),
            'A part written after migrate() already stores the column',
        );

        $adapter->materializeInsertedAt(Usage::TYPE_EVENT, '202610');
        $this->waitForMutations($adapter, [$eventsName]);
        $this->assertSame('parts without it, by partition: 202611 (1 parts, 1 rows)', $this->detailFor($usage->inspect(), $eventsName));
        $this->assertSame([['partition' => '202611', 'parts' => 1, 'rows' => 1]], $adapter->getInsertedAtBacklog(Usage::TYPE_EVENT));

        $adapter->materializeInsertedAt(Usage::TYPE_EVENT);
        $adapter->materializeInsertedAt(Usage::TYPE_GAUGE);
        $this->waitForMutations($adapter, [$eventsName, $gaugesName]);
        $this->assertSame([], $usage->inspect());
        $this->assertSame([], $adapter->getInsertedAtBacklog(Usage::TYPE_EVENT));
        $this->assertSame([], $adapter->getInsertedAtBacklog(Usage::TYPE_GAUGE));

        foreach ([$eventsName, $gaugesName] as $table) {
            $this->queryRaw($adapter, "ALTER TABLE `{$database}`.`{$table}` MODIFY COLUMN `insertedAt` DateTime64(3, 'UTC') DEFAULT now64(3) SETTINGS mutations_sync = 2");
            $this->assertSame(
                0,
                $this->rowsWhereInsertedAtIsNotTime($adapter, $table),
                "{$table}: once stored, a later default does not reach existing rows",
            );
        }
    }

    public function testSwitchingTheDefaultBeforeMaterializingRestampsOldRows(): void
    {
        $adapter = $this->freshAdapter('utopia_usage_inserted_at_early_switch');
        $database = $this->databaseName($adapter);
        $eventsName = $this->resolveTableName($adapter, 'getEventsTableName');

        $usage = new Usage($adapter);
        $usage->migrate();
        $this->queryRaw($adapter, "ALTER TABLE `{$database}`.`{$eventsName}` DROP COLUMN `insertedAt` SETTINGS mutations_sync = 2");
        $this->insert($usage, '2026-10-20 08:00:00');
        $usage->migrate();

        $this->queryRaw($adapter, "ALTER TABLE `{$database}`.`{$eventsName}` MODIFY COLUMN `insertedAt` DateTime64(3, 'UTC') DEFAULT now64(3) SETTINGS mutations_sync = 2");

        $this->assertSame(1, $this->rowsWhereInsertedAtIsNotTime($adapter, $eventsName), 'Why migrate() declares DEFAULT time and never switches it');
    }

    public function testMigrateLeavesAnExistingInsertedAtAsItIs(): void
    {
        $adapter = $this->freshAdapter('utopia_usage_inserted_at_idempotent');
        $database = $this->databaseName($adapter);
        $eventsName = $this->resolveTableName($adapter, 'getEventsTableName');

        $usage = new Usage($adapter);
        $usage->migrate();
        $usage->migrate();
        $this->assertSame('time', $this->defaultExpression($adapter, $eventsName));

        $this->queryRaw($adapter, "ALTER TABLE `{$database}`.`{$eventsName}` MODIFY COLUMN `insertedAt` DateTime64(3, 'UTC') DEFAULT now64(3) SETTINGS mutations_sync = 2");
        $usage->migrate();

        $this->assertSame('now64(3)', $this->defaultExpression($adapter, $eventsName), 'migrate() must not move the default back once it has been switched');
    }

    public function testMaterializeRefusesAnUnknownTypeOrPartition(): void
    {
        $adapter = $this->freshAdapter('utopia_usage_inserted_at_refuse');
        $eventsName = $this->resolveTableName($adapter, 'getEventsTableName');
        new Usage($adapter)->migrate();

        foreach ([['daily', null], [Usage::TYPE_EVENT, '2026-11'], [Usage::TYPE_EVENT, '202613'], [Usage::TYPE_EVENT, '202611) SETTINGS x = 1']] as [$type, $partition]) {
            try {
                $adapter->materializeInsertedAt($type, $partition);
                $this->fail("materializeInsertedAt('{$type}', '{$partition}') should refuse");
            } catch (\Exception $e) {
                $this->assertStringStartsWith('Invalid', $e->getMessage());
            }
        }
        $this->assertSame(0, $this->mutations($adapter, $eventsName), 'Nothing was sent to ClickHouse');
    }

    public function testSwitchingTheDefaultRefusesWhileAPartLacksTheColumn(): void
    {
        $adapter = $this->freshAdapter('utopia_usage_inserted_at_switch_refused');
        $eventsName = $this->resolveTableName($adapter, 'getEventsTableName');
        $this->legacyRows($adapter);

        try {
            $adapter->switchInsertedAtDefault(Usage::TYPE_EVENT);
            $this->fail('The default switched while a part still read it');
        } catch (\Exception $error) {
            $this->assertStringContainsString('still has parts without insertedAt', $error->getMessage());
        }

        $this->assertSame('time', $this->defaultExpression($adapter, $eventsName));
        $this->assertSame(0, $this->rowsWhereInsertedAtIsNotTime($adapter, $eventsName));
        $this->assertSame([['partition' => '202610', 'parts' => 1, 'rows' => 1]], $adapter->getInsertedAtBacklog(Usage::TYPE_EVENT));
    }

    public function testSwitchingTheDefaultRefusesATableWithoutTheColumn(): void
    {
        $adapter = $this->freshAdapter('utopia_usage_inserted_at_switch_missing');
        $database = $this->databaseName($adapter);
        $eventsName = $this->resolveTableName($adapter, 'getEventsTableName');
        (new Usage($adapter))->migrate();
        $this->queryRaw($adapter, "ALTER TABLE `{$database}`.`{$eventsName}` DROP COLUMN `insertedAt` SETTINGS mutations_sync = 2");

        try {
            $adapter->switchInsertedAtDefault(Usage::TYPE_EVENT);
            $this->fail('The default switched on a table without the column');
        } catch (\Exception $error) {
            $this->assertStringContainsString('has no insertedAt column', $error->getMessage());
        }

        $this->assertSame([], $this->rows(
            $adapter,
            "SELECT name FROM system.columns WHERE database = {database:String} AND table = {table:String} AND name = 'insertedAt' FORMAT JSON",
            ['database' => $database, 'table' => $eventsName],
        ));
    }

    public function testOnceEveryPartStoresItTheDefaultSwitchesAndOnlyNewRowsGetTheirInsertTime(): void
    {
        $adapter = $this->freshAdapter('utopia_usage_inserted_at_switch');
        $eventsName = $this->resolveTableName($adapter, 'getEventsTableName');
        $usage = $this->legacyRows($adapter);
        $adapter->materializeInsertedAt(Usage::TYPE_EVENT);
        $this->waitForMutations($adapter, [$eventsName]);
        $mutations = $this->mutations($adapter, $eventsName);

        $this->assertTrue($adapter->switchInsertedAtDefault(Usage::TYPE_EVENT));

        $this->assertSame('now64(3)', $this->defaultExpression($adapter, $eventsName));
        $this->assertSame($mutations, $this->mutations($adapter, $eventsName), 'Switching the default rewrites no part');
        $this->assertSame(0, $this->rowsWhereInsertedAtIsNotTime($adapter, $eventsName), 'Rows stored before the switch keep their own time');

        $switched = $this->serverNow($adapter);
        $this->insert($usage, '2026-10-20 09:00:00');
        $late = $this->rows(
            $adapter,
            "SELECT toString(insertedAt) AS insertedAt FROM `{$this->databaseName($adapter)}`.`{$eventsName}` WHERE time = '2026-10-20 09:00:00' FORMAT JSON",
        );
        $this->assertCount(1, $late);
        $this->assertGreaterThanOrEqual($switched, $this->text($late[0]['insertedAt'] ?? null), 'A row inserted after the switch records when it arrived, not when it happened');
        $this->assertSame([], $adapter->getInsertedAtBacklog(Usage::TYPE_EVENT));
    }

    public function testSwitchingTheDefaultTwiceChangesNothingAndMigrateKeepsIt(): void
    {
        $adapter = $this->freshAdapter('utopia_usage_inserted_at_switch_twice');
        $eventsName = $this->resolveTableName($adapter, 'getEventsTableName');
        $usage = new Usage($adapter);
        $usage->migrate();
        $this->insert($usage, '2026-11-03 10:00:00');

        $this->assertTrue($adapter->switchInsertedAtDefault(Usage::TYPE_EVENT));
        $this->assertFalse($adapter->switchInsertedAtDefault(Usage::TYPE_EVENT));
        $usage->migrate();

        $this->assertSame('now64(3)', $this->defaultExpression($adapter, $eventsName));
        $this->assertSame('time', $this->defaultExpression($adapter, $this->resolveTableName($adapter, 'getGaugesTableName')), 'The gauge table switches on its own');
    }

    public function testTheBacklogAcrossReplicasNamesEachReplicaOrIsNullWithoutACluster(): void
    {
        $adapter = $this->freshAdapter('utopia_usage_inserted_at_replicas');
        $this->legacyRows($adapter);
        $cluster = $this->rows($adapter, "SELECT substitution FROM system.macros WHERE macro = 'cluster' FORMAT JSON");

        $backlog = $adapter->getInsertedAtBacklogAllReplicas(Usage::TYPE_EVENT);

        if ($cluster === []) {
            $this->assertNull($backlog, 'A server without a {cluster} macro has no other replica to read');

            return;
        }
        $this->assertNotNull($backlog);
        $replicas = $this->rows(
            $adapter,
            'SELECT count() AS total FROM system.clusters WHERE cluster = {cluster:String} FORMAT JSON',
            ['cluster' => $this->text($cluster[0]['substitution'] ?? null)],
        );
        $this->assertCount($this->number($replicas[0]['total'] ?? null), $backlog, 'One row per replica for the one unmaterialized partition');
        foreach ($backlog as $entry) {
            $this->assertSame(['partition' => '202610', 'parts' => 1, 'rows' => 1], ['partition' => $entry['partition'], 'parts' => $entry['parts'], 'rows' => $entry['rows']]);
            $this->assertNotSame('', $entry['replica']);
        }

        $adapter->materializeInsertedAt(Usage::TYPE_EVENT);
        $this->waitForMutations($adapter, [$this->resolveTableName($adapter, 'getEventsTableName')]);
        $this->assertSame([], $adapter->getInsertedAtBacklogAllReplicas(Usage::TYPE_EVENT));
    }

    public function testTheSwitchIsRefusedWhileAnotherServerOfTheClusterHoldsAPartWithoutTheColumn(): void
    {
        $portA = (int) getenv('CLICKHOUSE_PAIR_A_PORT');
        $portB = (int) getenv('CLICKHOUSE_PAIR_B_PORT');
        if ($portA === 0 || $portB === 0) {
            $this->markTestSkipped('Needs the clickhouse-a and clickhouse-b pair from docker-compose.yml');
        }
        $a = $this->freshAdapter('utopia_usage_inserted_at_pair', $portA);
        $b = $this->freshAdapter('utopia_usage_inserted_at_pair', $portB);
        $database = $this->databaseName($a);
        $eventsName = $this->resolveTableName($a, 'getEventsTableName');
        $usage = new Usage($a);
        $usage->migrate();
        $this->insert($usage, '2026-10-20 08:00:00');
        $this->queryRaw($b, "CREATE TABLE `{$database}`.`{$eventsName}` (`id` String, `metric` String, `value` Int64, `time` DateTime64(3, 'UTC'), `tenant` Nullable(String)) ENGINE = MergeTree PARTITION BY toYYYYMM(time) ORDER BY (metric, time, id)");
        $this->queryRaw($b, "INSERT INTO `{$database}`.`{$eventsName}` (id, metric, value, time, tenant) VALUES ('b', 'requests', 1, '2026-10-20 08:00:00', '1')");

        $this->assertSame([], $a->getInsertedAtBacklog(Usage::TYPE_EVENT), 'The server that answers has nothing left');
        $this->assertSame(
            [['replica' => 'clickhouse-b', 'partition' => '202610', 'parts' => 1, 'rows' => 1]],
            $a->getInsertedAtBacklogAllReplicas(Usage::TYPE_EVENT),
        );
        try {
            $a->switchInsertedAtDefault(Usage::TYPE_EVENT);
            $this->fail('The default switched while another replica still read it');
        } catch (\Exception $error) {
            $this->assertStringContainsString('clickhouse-b', $error->getMessage());
        }
        $this->assertSame('time', $this->defaultExpression($a, $eventsName));

        $this->queryRaw($b, "ALTER TABLE `{$database}`.`{$eventsName}` ADD COLUMN `insertedAt` DateTime64(3, 'UTC') DEFAULT time");
        $this->queryRaw($b, "ALTER TABLE `{$database}`.`{$eventsName}` MATERIALIZE COLUMN `insertedAt` SETTINGS mutations_sync = 2");

        $this->assertSame([], $a->getInsertedAtBacklogAllReplicas(Usage::TYPE_EVENT));
        $this->assertTrue($a->switchInsertedAtDefault(Usage::TYPE_EVENT));
        $this->assertSame('now64(3)', $this->defaultExpression($a, $eventsName));
    }

    /**
     * Rows stored before the column existed: one event and one gauge in
     * 202610, the column then added back by migrate() without rewriting them.
     */
    private function legacyRows(ClickHouseAdapter $adapter): Usage
    {
        $database = $this->databaseName($adapter);
        $usage = new Usage($adapter);
        $usage->migrate();
        foreach (['getEventsTableName', 'getGaugesTableName'] as $accessor) {
            $table = $this->resolveTableName($adapter, $accessor);
            $this->queryRaw($adapter, "ALTER TABLE `{$database}`.`{$table}` DROP COLUMN `insertedAt` SETTINGS mutations_sync = 2");
        }
        $this->insert($usage, '2026-10-20 08:00:00');
        $usage->migrate();

        return $usage;
    }

    private function serverNow(ClickHouseAdapter $adapter): string
    {
        $rows = $this->rows($adapter, "SELECT toString(now64(3, 'UTC')) AS now FORMAT JSON");

        return $this->text($rows[0]['now'] ?? null);
    }

    private function insert(Usage $usage, string $time): void
    {
        $this->assertTrue($usage->addBatch([[
            'tenant' => '1',
            'metric' => 'requests',
            'value' => 1,
            'time' => $time,
            'tags' => ['path' => '/v1/ping', 'resourceType' => 'site'],
        ]], Usage::TYPE_EVENT));
        $this->assertTrue($usage->addBatch([[
            'tenant' => '1',
            'metric' => 'storage',
            'value' => 1,
            'time' => $time,
            'tags' => ['service' => 'storage', 'resourceType' => 'bucket', 'resourceId' => 'b1'],
        ]], Usage::TYPE_GAUGE));
    }

    /**
     * @return list<array{string, string}>
     */
    private function insertedAndTime(ClickHouseAdapter $adapter, string $table): array
    {
        $rows = $this->rows($adapter, "SELECT toString(insertedAt) AS insertedAt, toString(time) AS time FROM `{$this->databaseName($adapter)}`.`{$table}` ORDER BY time FORMAT JSON");

        return array_map(fn (array $row): array => [$this->text($row['insertedAt'] ?? null), $this->text($row['time'] ?? null)], $rows);
    }

    private function rowsWhereInsertedAtIsNotTime(ClickHouseAdapter $adapter, string $table): int
    {
        $rows = $this->rows($adapter, "SELECT count() AS total FROM `{$this->databaseName($adapter)}`.`{$table}` WHERE insertedAt != time FORMAT JSON");

        return $this->number($rows[0]['total'] ?? null);
    }

    private function partsStoring(ClickHouseAdapter $adapter, string $table): int
    {
        $rows = $this->rows(
            $adapter,
            "SELECT count() AS total FROM system.parts_columns WHERE database = {database:String} AND table = {table:String} AND active AND column = 'insertedAt' FORMAT JSON",
            ['database' => $this->databaseName($adapter), 'table' => $table],
        );

        return $this->number($rows[0]['total'] ?? null);
    }

    private function defaultExpression(ClickHouseAdapter $adapter, string $table): string
    {
        $rows = $this->rows(
            $adapter,
            "SELECT default_expression AS expression FROM system.columns WHERE database = {database:String} AND table = {table:String} AND name = 'insertedAt' FORMAT JSON",
            ['database' => $this->databaseName($adapter), 'table' => $table],
        );

        return $this->text($rows[0]['expression'] ?? null);
    }

    private function mutations(ClickHouseAdapter $adapter, string $table): int
    {
        $rows = $this->rows(
            $adapter,
            'SELECT count() AS total FROM system.mutations WHERE database = {database:String} AND table = {table:String} FORMAT JSON',
            ['database' => $this->databaseName($adapter), 'table' => $table],
        );

        return $this->number($rows[0]['total'] ?? null);
    }

    /**
     * @param array<string, mixed> $params
     * @return list<array<mixed>>
     */
    private function rows(ClickHouseAdapter $adapter, string $sql, array $params = []): array
    {
        $json = json_decode($this->queryRaw($adapter, $sql, $params), true);

        $data = is_array($json) && is_array($json['data'] ?? null) ? $json['data'] : [];

        return array_values(array_filter($data, is_array(...)));
    }

    private function text(mixed $value): string
    {
        return is_string($value) ? $value : '';
    }

    private function number(mixed $value): int
    {
        return is_numeric($value) ? (int) $value : -1;
    }

    /**
     * @param list<array{table: string, kind: string, name: string, detail: string}> $findings
     */
    private function detailFor(array $findings, string $table): string
    {
        foreach ($findings as $finding) {
            if ($finding['table'] === $table && $finding['name'] === 'insertedAt') {
                return $finding['detail'];
            }
        }

        return '';
    }

    /**
     * @param list<array{table: string, kind: string, name: string, detail: string}> $findings
     * @return list<string>
     */
    private function summarize(array $findings): array
    {
        $lines = array_map(
            fn (array $finding): string => "{$finding['table']} {$finding['kind']} {$finding['name']}",
            $findings,
        );
        sort($lines);

        return $lines;
    }

    /**
     * @param list<string> $tables
     */
    private function waitForMutations(ClickHouseAdapter $adapter, array $tables): void
    {
        foreach ($tables as $table) {
            for ($attempt = 0; $attempt < 100; $attempt++) {
                $rows = $this->rows(
                    $adapter,
                    'SELECT count() AS total FROM system.mutations WHERE database = {database:String} AND table = {table:String} AND NOT is_done FORMAT JSON',
                    ['database' => $this->databaseName($adapter), 'table' => $table],
                );
                if ($this->number($rows[0]['total'] ?? null) === 0) {
                    continue 2;
                }
                usleep(100_000);
            }
            $this->fail("Mutations on {$table} did not finish");
        }
    }

    private function freshAdapter(string $namespace, ?int $port = null): ClickHouseAdapter
    {
        $adapter = new ClickHouseAdapter(
            getenv('CLICKHOUSE_HOST') ?: 'clickhouse',
            getenv('CLICKHOUSE_USER') ?: 'default',
            getenv('CLICKHOUSE_PASSWORD') ?: 'clickhouse',
            $port ?? (int) (getenv('CLICKHOUSE_PORT') ?: 8123),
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
}
