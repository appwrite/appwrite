<?php

namespace Utopia\Usage\Tests\E2E\Adapter;

use DateTime;
use DateTimeZone;
use PHPUnit\Framework\Attributes\DataProvider;
use Utopia\Query\Query;
use Utopia\Usage\Adapter\ClickHouse as ClickHouseAdapter;
use Utopia\Usage\Metric;
use Utopia\Usage\Usage;
use Utopia\Usage\UsageQuery;

/**
 * A top-N by `path` groups on a hash of the path, then names the hashes it
 * returns. Every scenario asserts the page equals a projection-free top-N of
 * the same window grouped on the path itself.
 */
class ClickHouseHashedTopNTest extends ClickHouseTestCase
{
    private Usage $usage;

    private ClickHouseAdapter $adapter;

    private string $metric = 'hashed.metric';

    private string $other = 'hashed.other';

    /** Hour boundary the seeded window is laid out around. */
    private DateTime $origin;

    protected function setUp(): void
    {
        $this->adapter = new ClickHouseAdapter(
            getenv('CLICKHOUSE_HOST') ?: 'clickhouse',
            getenv('CLICKHOUSE_USER') ?: 'default',
            getenv('CLICKHOUSE_PASSWORD') ?: 'clickhouse',
            (int) (getenv('CLICKHOUSE_PORT') ?: 8123),
            (bool) (getenv('CLICKHOUSE_SECURE') ?: false),
            namespace: 'utopia_usage_hashed_top_n',
            database: getenv('CLICKHOUSE_DATABASE') ?: 'default',
            sharedTables: true,
        );
        $this->usage = new Usage($this->adapter);
        $this->usage->setup();
        $this->usage->purge('1');

        $origin = new DateTime('-9 days', new DateTimeZone('UTC'));
        $this->origin = $origin->setTime((int) $origin->format('H'), 0, 0);

        $rows = [];
        // Forty paths in every hour of three days, each at its own rate, so no two
        // totals tie at a page boundary.
        for ($hour = 0; $hour < 72; $hour++) {
            for ($i = 0; $i < 40; $i++) {
                $rows[] = [$this->metric, $this->instant($hour, $i, $i, $i * 7), ($i + 1) * 1000 + 1, "/v1/files/{$i}"];
                $rows[] = [$this->other, $this->instant($hour, $i, $i, $i * 7), ($i + 1) * 997 + 3, "/v1/files/{$i}"];
            }
        }
        // The busiest path of the window, last seen two and a half days before its
        // end: the newest slices never see it, so naming it has to widen.
        $rows[] = [$this->metric, $this->instant(1, 10), 50_000_000, '/v1/old'];
        // Events with no path group as one null path.
        for ($hour = 10; $hour < 20; $hour++) {
            $rows[] = [$this->metric, $this->instant($hour, 5), 400_001, null];
        }
        $this->insertRows($rows);
    }

    protected function tearDown(): void
    {
        $this->usage->purge('1');
    }

    private function instant(int $hour, int $minute = 0, int $second = 0, int $milli = 0): string
    {
        $time = (clone $this->origin)
            ->modify("{$hour} hours")
            ->modify("{$minute} minutes")
            ->modify("{$second} seconds");

        return $time->format('Y-m-d H:i:s.') . str_pad((string) $milli, 3, '0', STR_PAD_LEFT);
    }

    /**
     * @param array<int, array{0: string, 1: string, 2: int, 3: ?string}> $rows
     */
    private function insertRows(array $rows): void
    {
        $table = $this->resolveTableName($this->adapter, 'getEventsTableName');
        $database = $this->databaseName($this->adapter);

        // Batched: one statement travels as one form field, which has a size cap.
        foreach (array_chunk($rows, 1000) as $chunk) {
            $values = [];
            foreach ($chunk as [$metric, $time, $value, $path]) {
                $values[] = "('" . bin2hex(random_bytes(16)) . "', '{$metric}', {$value}, '{$time}', '1', "
                    . ($path === null ? 'NULL' : "'" . addslashes($path) . "'") . ')';
            }

            $this->queryRaw($this->adapter, "INSERT INTO `{$database}`.`{$table}` (id, metric, value, time, tenant, path) VALUES " . implode(', ', $values));
        }
    }

    /**
     * The top-N straight off the base table, grouped on the path itself with
     * projections disabled.
     *
     * @param array<int, string> $metrics
     * @return array<int, string> `metric|path|value` per row, in page order
     */
    private function rawTopN(array $metrics, string $start, string $end, int $limit, int $offset = 0, string $direction = 'DESC'): array
    {
        $database = $this->databaseName($this->adapter);
        $table = $this->resolveTableName($this->adapter, 'getEventsTableName');
        $in = implode(', ', array_map(fn (string $metric): string => "'{$metric}'", $metrics));

        $sql = "SELECT metric, path, sum(value) AS value FROM `{$database}`.`{$table}`"
            . " WHERE tenant = '1' AND metric IN ({$in}) AND time >= '{$start}' AND time <= '{$end}'"
            . " GROUP BY metric, path ORDER BY value {$direction} LIMIT {$limit} OFFSET {$offset}"
            . ' SETTINGS optimize_use_projections = 0 FORMAT JSONEachRow';

        $out = [];
        foreach (explode("\n", trim($this->queryRaw($this->adapter, $sql))) as $line) {
            $row = json_decode($line, true);
            if (is_array($row)) {
                $out[] = $this->line($row);
            }
        }

        return $out;
    }

    /**
     * @param array<Metric> $metrics
     * @return array<int, string>
     */
    private function page(array $metrics): array
    {
        return array_values(array_map(fn (Metric $metric): string => $this->line($metric->getArrayCopy()), $metrics));
    }

    /**
     * @param array<mixed, mixed> $row
     */
    private function line(array $row): string
    {
        $metric = $row['metric'] ?? '';
        $path = $row['path'] ?? '';
        $value = $row['value'] ?? '';

        return (is_scalar($metric) ? (string) $metric : '')
            . '|' . (is_scalar($path) ? (string) $path : '')
            . '|' . (is_scalar($value) ? (string) $value : '');
    }

    /**
     * @param array<int, string> $metrics
     * @param array<Query> $extra
     * @return array<Metric>
     */
    private function topN(array $metrics, string $start, string $end, array $extra, string $queryId): array
    {
        $this->adapter->setNextQueryId($queryId);

        return $this->usage->find('1', array_merge([
            UsageQuery::groupBy('path'),
            Query::equal('metric', $metrics),
            Query::greaterThanEqual('time', $start),
            Query::lessThanEqual('time', $end),
        ], $extra), Usage::TYPE_EVENT);
    }

    /**
     * @return array<string, array{0: array{0: int, 1: int, 2: int, 3: int}, 1: array{0: int, 1: int, 2: int, 3: int}, 2: ?string}>
     */
    public static function windowProvider(): array
    {
        return [
            // Mid-hour edges: an hour-aligned interior on the projection plus two edges.
            'split' => [[0, 37, 21, 456], [71, 14, 3, 789], 'p_by_path'],
            // Whole hours: one query on the hourly key.
            'aligned' => [[0, 0, 0, 0], [70, 59, 59, 999], 'p_by_path'],
            // Inside one hour: nothing to route, so it groups on the path.
            'one_hour' => [[5, 3, 0, 0], [5, 41, 0, 0], null],
        ];
    }

    /**
     * @param array{0: int, 1: int, 2: int, 3: int} $from
     * @param array{0: int, 1: int, 2: int, 3: int} $to
     */
    #[DataProvider('windowProvider')]
    public function testTopNEqualsAPathGroupedScan(array $from, array $to, ?string $projection): void
    {
        $start = $this->instant(...$from);
        $end = $this->instant(...$to);
        $queryId = bin2hex(random_bytes(8));

        $page = $this->topN([$this->metric], $start, $end, [Query::limit(6)], $queryId);

        $this->assertCount(6, $page);
        $this->assertSame($this->rawTopN([$this->metric], $start, $end, 6), $this->page($page));

        $query = str_replace('`', '', $this->queryText($queryId));
        if ($projection === null) {
            $this->assertStringNotContainsString('cityHash64', $query);
            $this->assertSame([], $this->projections($queryId));
        } else {
            $this->assertStringContainsString('cityHash64(path)', $query);
            $this->assertStringNotContainsString('GROUP BY metric', $query, 'one metric keeps metric out of the key');
            $this->assertContains($projection, $this->projections($queryId));
        }
    }

    public function testRecentPathsAreNamedFromTheLatestDay(): void
    {
        $start = $this->instant(0, 37, 21, 456);
        $end = $this->instant(71, 14, 3, 789);

        $before = $this->requests();
        $page = $this->topN([$this->other], $start, $end, [Query::limit(3)], bin2hex(random_bytes(8)));
        $requests = $this->requests() - $before;

        $this->assertSame($this->rawTopN([$this->other], $start, $end, 3), $this->page($page));
        $this->assertSame(2, $requests, 'the top-N, then one naming read');
    }

    public function testAPathLastSeenDaysBeforeTheEndIsNamed(): void
    {
        $start = $this->instant(0, 37, 21, 456);
        $end = $this->instant(71, 14, 3, 789);

        $before = $this->requests();
        $page = $this->topN([$this->metric], $start, $end, [Query::limit(3)], bin2hex(random_bytes(8)));
        $requests = $this->requests() - $before;

        $this->assertSame("{$this->metric}|/v1/old|50000000", $this->page($page)[0]);
        $this->assertSame($this->rawTopN([$this->metric], $start, $end, 3), $this->page($page));
        // The latest day misses it, the next four days find it; no fallback read.
        $this->assertSame(3, $requests);
    }

    private function requests(): int
    {
        return $this->adapter->getConnectionStats()['request_count'];
    }

    public function testEventsWithoutAPathKeepTheirNullGroup(): void
    {
        $start = $this->instant(0, 37, 21, 456);
        $end = $this->instant(71, 14, 3, 789);

        $page = $this->topN([$this->metric], $start, $end, [Query::limit(10)], bin2hex(random_bytes(8)));

        $nulls = array_values(array_filter($page, fn (Metric $metric): bool => $metric->getArrayCopy()['path'] === null));
        $this->assertCount(1, $nulls);
        $this->assertSame(4_000_010, (int) $nulls[0]->getValue(0));
        $this->assertSame($this->rawTopN([$this->metric], $start, $end, 10), $this->page($page));
    }

    public function testOffsetAndAscendingOrderPageTheSameRanking(): void
    {
        $start = $this->instant(0, 37, 21, 456);
        $end = $this->instant(71, 14, 3, 789);

        $second = $this->topN([$this->metric], $start, $end, [Query::limit(5), Query::offset(5)], bin2hex(random_bytes(8)));
        $this->assertSame($this->rawTopN([$this->metric], $start, $end, 5, 5), $this->page($second));

        $queryId = bin2hex(random_bytes(8));
        $smallest = $this->topN([$this->metric], $start, $end, [Query::limit(4), Query::orderAsc('value')], $queryId);
        $this->assertSame($this->rawTopN([$this->metric], $start, $end, 4, 0, 'ASC'), $this->page($smallest));
        $this->assertStringNotContainsString('cityHash64', $this->queryText($queryId), 'the rarest paths would walk every naming slice');
    }

    public function testSeveralMetricsShareOneRanking(): void
    {
        $start = $this->instant(0, 37, 21, 456);
        $end = $this->instant(71, 14, 3, 789);
        $queryId = bin2hex(random_bytes(8));

        $page = $this->topN([$this->metric, $this->other], $start, $end, [Query::limit(8)], $queryId);

        $this->assertSame($this->rawTopN([$this->metric, $this->other], $start, $end, 8), $this->page($page));
        $this->assertStringContainsString('GROUP BY metric', str_replace('`', '', $this->queryText($queryId)));
    }

    public function testAReadWithoutALimitStillGroupsOnThePath(): void
    {
        // Every hash would have to be named, which costs more than it saves.
        $start = $this->instant(0, 37, 21, 456);
        $end = $this->instant(71, 14, 3, 789);
        $queryId = bin2hex(random_bytes(8));

        $rows = $this->topN([$this->metric], $start, $end, [], $queryId);

        $this->assertCount(42, $rows);
        $this->assertStringNotContainsString('cityHash64', $this->queryText($queryId));

        // Past the cap the naming read's hash list would overflow a form field.
        $queryId = bin2hex(random_bytes(8));
        $this->topN([$this->metric], $start, $end, [Query::limit(5001)], $queryId);
        $this->assertStringNotContainsString('cityHash64', $this->queryText($queryId));
    }

    public function testAReadFilteredOffTheProjectionStillGroupsOnThePath(): void
    {
        // No projection holds resourceId, so each naming read would scan the base table.
        $start = $this->instant(0, 37, 21, 456);
        $end = $this->instant(71, 14, 3, 789);
        $queryId = bin2hex(random_bytes(8));

        $before = $this->requests();
        $this->topN([$this->metric], $start, $end, [Query::equal('resourceId', ['fn1']), Query::limit(3)], $queryId);

        $this->assertSame(1, $this->requests() - $before);
        $this->assertStringNotContainsString('cityHash64', $this->queryText($queryId));
    }

    private function queryText(string $queryId): string
    {
        $data = $this->queryLog($queryId, 'query');

        return is_string($data['query'] ?? null) ? $data['query'] : '';
    }

    /**
     * @return array<int, string> Projection names, without the table prefix.
     */
    private function projections(string $queryId): array
    {
        $data = $this->queryLog($queryId, 'projections');
        $projections = is_array($data['projections'] ?? null) ? $data['projections'] : [];

        $names = [];
        foreach ($projections as $projection) {
            if (is_string($projection)) {
                $parts = explode('.', $projection);
                $names[] = end($parts);
            }
        }

        return $names;
    }

    /**
     * @return array<string, mixed>
     */
    private function queryLog(string $queryId, string $column): array
    {
        $this->queryRaw($this->adapter, 'SYSTEM FLUSH LOGS');

        $raw = $this->queryRaw($this->adapter, "SELECT {$column} FROM system.query_log "
            . "WHERE query_id = '" . addslashes($queryId) . "' AND type = 'QueryFinish' "
            . 'ORDER BY event_time DESC LIMIT 1 FORMAT JSON');

        $json = json_decode($raw, true);
        $row = is_array($json) && is_array($json['data'] ?? null) ? ($json['data'][0] ?? null) : null;

        /** @var array<string, mixed> */
        return is_array($row) ? $row : [];
    }
}
