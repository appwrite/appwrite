<?php

namespace Utopia\Usage\Tests\E2E\Adapter;

use DateTimeImmutable;
use DateTimeZone;
use Utopia\Query\Query;
use Utopia\Usage\Adapter\ClickHouse as ClickHouseAdapter;
use Utopia\Usage\Usage;

/**
 * addBatchBefore() and findIds(): what a writer needs to store a group of
 * rows with a row it can find again, and to know whether a store it gave up
 * on happened. The reader is cloud's usage ingestion (a marker row per queue
 * message, appwrite-labs/cloud rfc/usage-ingestion.md); nothing calls these yet.
 */
class ClickHouseIdsTest extends ClickHouseTestCase
{
    private const string TENANT = '~ingest';

    private const string METRIC = 'message';

    private const string HOUR = '2026-11-30 10:00:00';

    private function adapter(string $namespace, string $database = 'default'): ClickHouseAdapter
    {
        return new ClickHouseAdapter(
            getenv('CLICKHOUSE_HOST') ?: 'clickhouse',
            getenv('CLICKHOUSE_USER') ?: 'default',
            getenv('CLICKHOUSE_PASSWORD') ?: 'clickhouse',
            (int) (getenv('CLICKHOUSE_PORT') ?: 8123),
            (bool) (getenv('CLICKHOUSE_SECURE') ?: false),
            namespace: $namespace,
            database: $database,
            sharedTables: true,
            // As cloud runs it: the deadline insert must not become an async one.
            asyncInserts: true,
            asyncInsertWait: false,
        );
    }

    private function plain(): ClickHouseAdapter
    {
        $adapter = $this->adapter('utopia_usage_ids');
        $usage = new Usage($adapter);
        $usage->setup();
        $usage->purge(self::TENANT);
        $usage->purge('7');

        return $adapter;
    }

    private static function later(string $now, int $seconds): string
    {
        return new DateTimeImmutable($now, new DateTimeZone('UTC'))->modify("+{$seconds} seconds")->format('Y-m-d H:i:s.v');
    }

    /**
     * @return list<array<string, mixed>>
     */
    private static function group(int $rows, string ...$ids): array
    {
        $group = [];
        for ($i = 0; $i < $rows; $i++) {
            $group[] = ['tenant' => '7', 'metric' => 'executions', 'value' => 1, 'time' => self::HOUR, 'tags' => ['resourceId' => 'fn-' . $i]];
        }
        foreach ($ids as $id) {
            $group[] = ['tenant' => self::TENANT, 'metric' => self::METRIC, 'value' => $rows, 'time' => self::HOUR, 'id' => $id];
        }

        return $group;
    }

    public function testAGroupIsOneRequestAndItsMarkersAreFoundByTheirIds(): void
    {
        $adapter = $this->plain();
        $now = $adapter->findIds(self::TENANT, self::METRIC, [self::HOUR], ['m-1'])['now'];

        $before = $adapter->getConnectionStats()['request_count'];
        $adapter->addBatchBefore(self::group(2_500, 'm-1', "m-'2"), Usage::TYPE_EVENT, self::later($now, 10));
        $requests = $adapter->getConnectionStats()['request_count'] - $before;

        $lookup = $adapter->findIds(self::TENANT, self::METRIC, [self::HOUR, '2026-11-30 11:00:00'], ['m-1', "m-'2", 'm-3']);

        $this->assertSame(1, $requests, 'addBatch() would have sent three 1,000-row inserts');
        $this->assertEqualsCanonicalizing(
            [['id' => 'm-1', 'time' => self::HOUR . '.000'], ['id' => "m-'2", 'time' => self::HOUR . '.000']],
            $lookup['found'],
        );
        $this->assertSame(2_500, $adapter->sum('7', [Query::equal('metric', ['executions'])]));
        $this->assertMatchesRegularExpression('/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}\.\d{3}$/', $lookup['now']);
    }

    public function testAnInsertThatReachesTheServerAfterItsDeadlineStoresNothing(): void
    {
        $adapter = $this->plain();
        $now = $adapter->findIds(self::TENANT, self::METRIC, [self::HOUR], [])['now'];

        $refused = null;
        try {
            // The deadline is the server's clock at the lookup: already behind it.
            $adapter->addBatchBefore(self::group(10, 'm-late'), Usage::TYPE_EVENT, $now);
        } catch (\Exception $error) {
            $refused = $error->getMessage();
        }

        $this->assertNotNull($refused);
        $this->assertStringContainsString('deadline passed', $refused);
        $this->assertSame([], $adapter->findIds(self::TENANT, self::METRIC, [self::HOUR], ['m-late'])['found']);
        $this->assertSame(0, $adapter->sum('7', [Query::equal('metric', ['executions'])]));
    }

    /**
     * Two replicas of one table on one server, the second with fetches
     * stopped: it has been told of the part and doesn't have it.
     */
    public function testAReplicaThatCannotFetchThePartRefusesToAnswer(): void
    {
        $source = $this->adapter('utopia_usage_ids_repl');
        new Usage($source)->setup();
        $name = $this->resolveTableName($source, 'getEventsTableName');
        $path = '/utopia-usage-tests/' . bin2hex(random_bytes(6)) . '/events';

        $replicas = [];
        foreach (['r1', 'r2'] as $replica) {
            $database = 'utopia_usage_ids_' . $replica;
            $this->queryRaw($source, "DROP DATABASE IF EXISTS {$database} SYNC");
            $this->queryRaw($source, "CREATE DATABASE {$database}");
            $this->queryRaw($source, "CREATE TABLE {$database}.{$name} AS default.{$name}"
                . " ENGINE = ReplicatedMergeTree('{$path}', '{$replica}')"
                . ' PARTITION BY toYYYYMM(time) ORDER BY (tenant, metric, time, id) SETTINGS allow_nullable_key = 1');
            $replicas[$replica] = $this->adapter('utopia_usage_ids_repl', $database);
        }

        $this->queryRaw($source, "SYSTEM STOP FETCHES utopia_usage_ids_r2.{$name}");
        $now = $replicas['r1']->findIds(self::TENANT, self::METRIC, [self::HOUR], [])['now'];
        $replicas['r1']->addBatchBefore(self::group(3, 'm-1'), Usage::TYPE_EVENT, self::later($now, 10));

        $answer = null;
        try {
            $answer = $replicas['r2']->findIds(self::TENANT, self::METRIC, [self::HOUR], ['m-1'], timeout: 1);
        } catch (\Exception $error) {
            $this->assertStringContainsString('SYNC REPLICA', $error->getMessage());
        }
        $this->assertNull($answer, 'a replica without the part answered: ' . json_encode($answer));

        $this->queryRaw($source, "SYSTEM START FETCHES utopia_usage_ids_r2.{$name}");
        $this->assertSame(['m-1'], array_column($replicas['r2']->findIds(self::TENANT, self::METRIC, [self::HOUR], ['m-1'], timeout: 10)['found'], 'id'));

        foreach (array_keys($replicas) as $replica) {
            $this->queryRaw($source, "DROP DATABASE utopia_usage_ids_{$replica} SYNC");
        }
    }
}
