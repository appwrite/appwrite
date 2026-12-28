<?php

declare(strict_types=1);

namespace Tests\Unit\Logs\Adapter;

use Appwrite\Logs\Adapter\ClickHouse;
use PHPUnit\Framework\TestCase;
use Psr\Http\Client\ClientInterface;
use Psr\Http\Message\RequestInterface;
use Psr\Http\Message\ResponseInterface;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Psr7\Response;
use Utopia\Psr7\Stream;

final class ClickHouseTest extends TestCase
{
    public function testUpsertsLogSnapshot(): void
    {
        $client = new CapturingClient();
        $store = $this->store($client);

        $store->upsert('project', [new Document([
            '$id' => 'log1',
            'resourceType' => 'functions',
            'resourceId' => 'fn',
            'resourceInternalId' => '10',
            'deploymentId' => 'dep',
            'region' => 'fra',
            'timestamp' => '2026-08-25T10:00:00.000+00:00',
            'stream' => 'stdout',
            'message' => 'hello',
        ])]);

        $request = $client->requests[0];
        $query = \urldecode((string) $request->getUri());
        $this->assertStringContainsString('INSERT INTO', $query);
        $this->assertStringContainsString('`appwrite`.`runtime_logs`', $query);
        $row = \json_decode((string) $request->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $this->assertSame('project', $row['projectId']);
        $this->assertSame('log1', $row['id']);
        $this->assertSame('functions', $row['resourceType']);
        $this->assertSame('dep', $row['deploymentId']);
        $this->assertSame('fra', $row['region']);
        $this->assertSame('stdout', $row['stream']);
        $this->assertSame('hello', $row['message']);
        $this->assertSame('2026-09-08 10:00:00.000', $row['expiresAt']);
    }

    public function testSetupCreatesMergeTreeTable(): void
    {
        $client = new CapturingClient([
            new Response(200),
            new Response(200),
            new Response(200),
            new Response(200),
            new Response(200),
        ]);

        $this->store($client)->setup();

        $bodies = \array_map(
            static fn (RequestInterface $request): string => (string) $request->getBody(),
            $client->requests
        );
        $this->assertStringContainsString('CREATE DATABASE IF NOT EXISTS', $bodies[0]);
        $this->assertStringContainsString('SELECT engine FROM system.databases', $bodies[1]);
        $this->assertStringContainsString('CREATE TABLE IF NOT EXISTS', $bodies[2]);
        $this->assertStringContainsString('ENGINE = MergeTree', $bodies[2]);
        $this->assertStringContainsString('ORDER BY (projectId, deploymentId, timestamp, id)', $bodies[2]);
        $this->assertStringContainsString('PARTITION BY toYYYYMMDD(expiresAt)', $bodies[2]);
        $this->assertStringContainsString('TTL expiresAt DELETE SETTINGS ttl_only_drop_parts = 1', $bodies[2]);
        $this->assertStringContainsString('ADD COLUMN IF NOT EXISTS region', $bodies[3]);
        $this->assertStringContainsString('ADD COLUMN IF NOT EXISTS expiresAt', $bodies[4]);
        // The TTL is set when the table is created, not altered again on every boot.
        $this->assertCount(5, $client->requests);
    }

    public function testSetupCreatesAReplicatedTableInAReplicatedDatabase(): void
    {
        $client = new CapturingClient([
            new Response(200),
            new Response(200, body: new Stream(\json_encode(['data' => [['engine' => 'Replicated']]], JSON_THROW_ON_ERROR))),
        ]);

        $this->store($client)->setup();

        $this->assertStringContainsString('ENGINE = ReplicatedMergeTree', (string) $client->requests[2]->getBody());
    }

    public function testFindsAndCountsWithDeploymentFilter(): void
    {
        $client = new FilteringClient([
            [
                'id' => 'log-stdout',
                'region' => 'fra',
                'resourceType' => 'functions',
                'resourceId' => 'fn',
                'resourceInternalId' => '10',
                'deploymentId' => 'dep',
                'timestamp' => '2026-08-25 10:00:00.000',
                'stream' => 'stdout',
                'message' => 'ok',
            ],
            [
                'id' => 'log-stderr',
                'region' => 'fra',
                'resourceType' => 'functions',
                'resourceId' => 'fn',
                'resourceInternalId' => '10',
                'deploymentId' => 'dep',
                'timestamp' => '2026-08-25 10:00:01.000',
                'stream' => 'stderr',
                'message' => 'boom',
            ],
            [
                'id' => 'log-other',
                'region' => 'fra',
                'resourceType' => 'functions',
                'resourceId' => 'fn',
                'resourceInternalId' => '10',
                'deploymentId' => 'other',
                'timestamp' => '2026-08-25 10:00:02.000',
                'stream' => 'stderr',
                'message' => 'other',
            ],
        ]);

        $store = $this->store($client);
        $queries = [
            Query::equal('deploymentId', ['dep']),
            Query::equal('stream', ['stderr']),
            Query::limit(10),
        ];

        $logs = $store->find('project', $queries);
        $total = $store->count('project', $queries, 100);

        $this->assertCount(1, $logs);
        $this->assertSame('log-stderr', $logs[0]->getId());
        $this->assertSame('stderr', $logs[0]->getAttribute('stream'));
        $this->assertSame('dep', $logs[0]->getAttribute('deploymentId'));
        $this->assertSame(1, $total);

        // Reads carry a server-side time limit, and the count stops scanning at the cap.
        foreach ($client->requests as $request) {
            $this->assertStringContainsString('max_execution_time=2', $request->getUri()->getQuery());
        }
        $this->assertStringContainsString('LIMIT 100)', (string) $client->requests[1]->getBody());
    }

    public function testFindsAndCountsWithRegionFilter(): void
    {
        $client = new FilteringClient([
            [
                'id' => 'log-fra',
                'resourceType' => 'functions',
                'resourceId' => 'fn',
                'resourceInternalId' => '10',
                'deploymentId' => 'dep',
                'region' => 'fra',
                'timestamp' => '2026-08-25 10:00:00.000',
                'stream' => 'stdout',
                'message' => 'from fra',
            ],
            [
                'id' => 'log-nyc',
                'resourceType' => 'functions',
                'resourceId' => 'fn',
                'resourceInternalId' => '10',
                'deploymentId' => 'dep',
                'region' => 'nyc',
                'timestamp' => '2026-08-25 10:00:01.000',
                'stream' => 'stdout',
                'message' => 'from nyc',
            ],
        ]);

        $store = $this->store($client);
        $queries = [
            Query::equal('deploymentId', ['dep']),
            Query::equal('region', ['nyc']),
            Query::limit(10),
        ];

        $logs = $store->find('project', $queries);
        $total = $store->count('project', $queries, 100);

        $this->assertCount(1, $logs);
        $this->assertSame('log-nyc', $logs[0]->getId());
        $this->assertSame('nyc', $logs[0]->getAttribute('region'));
        $this->assertSame(1, $total);
    }

    public function testDeletesProjectAndResourceRows(): void
    {
        $client = new CapturingClient([
            new Response(200),
            new Response(200),
        ]);
        $store = $this->store($client);

        $store->delete('project');
        $store->delete('project', 'functions', '10');

        $projectDelete = (string) $client->requests[0]->getBody();
        $this->assertStringContainsString('DELETE FROM', $projectDelete);
        $this->assertStringContainsString('projectId = {projectId:String}', $projectDelete);
        $this->assertStringContainsString('SETTINGS lightweight_deletes_sync = 2', $projectDelete);
        $this->assertStringContainsString('name="param_projectId"', $projectDelete);

        $resourceDelete = (string) $client->requests[1]->getBody();
        $this->assertStringContainsString('resourceInternalId = {resourceInternalId:String}', $resourceDelete);
        $this->assertStringContainsString('resourceType = {resourceType:String}', $resourceDelete);
        $this->assertStringContainsString('name="param_resourceInternalId"', $resourceDelete);
        $this->assertStringContainsString('name="param_resourceType"', $resourceDelete);
        $this->assertStringContainsString('SETTINGS lightweight_deletes_sync = 2', $resourceDelete);
    }

    public function testGet(): void
    {
        $client = new CapturingClient([
            $this->jsonResponse([[
                'id' => 'log1',
                'resourceType' => 'sites',
                'resourceId' => 'site',
                'resourceInternalId' => '2',
                'deploymentId' => 'dep',
                'timestamp' => '2026-08-25 10:00:00.000',
                'stream' => 'stdout',
                'message' => 'ok',
            ]]),
        ]);

        $log = $this->store($client)->get('project', 'log1');

        $this->assertSame('log1', $log->getId());
        $this->assertSame('sites', $log->getAttribute('resourceType'));
        $this->assertStringContainsString('id = {logId:String}', (string) $client->requests[0]->getBody());
    }

    public function testCountsLinesPerInterval(): void
    {
        $client = new CapturingClient([
            $this->jsonResponse([
                ['bucket' => '2026-08-25 10:00:00', 'total' => '12', 'stderr' => '3'],
                ['bucket' => '2026-08-25 10:05:00', 'total' => '4', 'stderr' => '0'],
            ]),
        ]);

        $buckets = $this->store($client)->histogram('project', [
            Query::equal('deploymentId', ['dep']),
            Query::greaterThanEqual('timestamp', '2026-08-25T10:00:00.000+00:00'),
            Query::orderDesc('timestamp'),
            Query::limit(10),
        ], 300);

        $this->assertSame([
            ['time' => '2026-08-25T10:00:00.000+00:00', 'total' => 12, 'stderr' => 3],
            ['time' => '2026-08-25T10:05:00.000+00:00', 'total' => 4, 'stderr' => 0],
        ], $buckets);

        $body = (string) $client->requests[0]->getBody();
        $this->assertStringContainsString('toStartOfInterval(timestamp, INTERVAL {interval:UInt32} SECOND)', $body);
        $this->assertStringContainsString("countIf(stream = 'stderr')", $body);
        $this->assertStringContainsString('GROUP BY bucket ORDER BY bucket', $body);
        $this->assertStringContainsString('projectId = {projectId:String}', $body);
        $this->assertStringContainsString('deploymentId IN', $body);
        // Order and limit don't apply to a histogram
        $this->assertStringNotContainsString('LIMIT', $body);
        $this->assertStringContainsString('max_execution_time=2', $client->requests[0]->getUri()->getQuery());
    }

    public function testRejectsEmptyHistogramInterval(): void
    {
        $this->expectException(\InvalidArgumentException::class);

        $this->store(new CapturingClient())->histogram('project', [], 0);
    }

    public function testCountsLinesPerProjectResourceDeploymentAndInterval(): void
    {
        $client = new CapturingClient([
            $this->jsonResponse([
                ['projectId' => 'a', 'resourceType' => 'functions', 'resourceId' => 'fn', 'resourceInternalId' => '7', 'deploymentId' => 'dep', 'region' => 'fra', 'bucket' => '2026-08-25 10:00:00', 'total' => '12', 'stderr' => '3'],
                ['projectId' => 'b', 'resourceType' => 'databases', 'resourceId' => 'db', 'resourceInternalId' => '', 'deploymentId' => '', 'region' => 'fra', 'bucket' => '2026-08-25 10:01:00', 'total' => '4', 'stderr' => '0'],
            ]),
        ]);

        $rows = $this->store($client)->volume('2026-08-25T10:00:00.000+00:00', '2026-08-25T10:02:00.000+00:00', 60);

        $this->assertSame([
            ['projectId' => 'a', 'resourceType' => 'functions', 'resourceId' => 'fn', 'resourceInternalId' => '7', 'deploymentId' => 'dep', 'region' => 'fra', 'time' => '2026-08-25T10:00:00.000+00:00', 'total' => 12, 'stderr' => 3],
            ['projectId' => 'b', 'resourceType' => 'databases', 'resourceId' => 'db', 'resourceInternalId' => '', 'deploymentId' => '', 'region' => 'fra', 'time' => '2026-08-25T10:01:00.000+00:00', 'total' => 4, 'stderr' => 0],
        ], $rows);

        $body = (string) $client->requests[0]->getBody();
        $this->assertStringContainsString('timestamp >= {from:String} AND timestamp < {to:String}', $body);
        $this->assertStringContainsString('GROUP BY projectId, resourceType, resourceId, resourceInternalId, deploymentId, region, bucket', $body);
        $this->assertStringContainsString("countIf(stream = 'stderr')", $body);
        // Every project: no tenant filter
        $this->assertStringNotContainsString('projectId = {projectId:String}', $body);
    }

    public function testRejectsEmptyVolumeInterval(): void
    {
        $this->expectException(\InvalidArgumentException::class);

        $this->store(new CapturingClient())->volume('2026-08-25T10:00:00.000+00:00', '2026-08-25T10:01:00.000+00:00', 0);
    }

    public function testCompilesContainsFilters(): void
    {
        $client = new CapturingClient([$this->jsonResponse([])]);

        $this->store($client)->find('project', [
            Query::contains('message', ['boom', 'fail']),
            Query::containsAll('message', ['disk', 'full']),
            Query::notContains('message', ['healthcheck']),
        ]);

        $body = (string) $client->requests[0]->getBody();
        $this->assertSame(5, \substr_count($body, 'position(message, '));
        $this->assertSame(1, \substr_count($body, ':String}) = 0'));
        $this->assertStringContainsString(' OR ', $body);
        $this->assertStringContainsString(' AND ', $body);
    }

    public function testCompilesExistsFilters(): void
    {
        $client = new CapturingClient([$this->jsonResponse([])]);

        $this->store($client)->find('project', [
            Query::exists(['region']),
            Query::notExists(['deploymentId']),
        ]);

        $body = (string) $client->requests[0]->getBody();
        $this->assertStringContainsString("(region != '')", $body);
        $this->assertStringContainsString("(deploymentId = '')", $body);
    }

    public function testRejectsInvalidStream(): void
    {
        $this->expectException(\InvalidArgumentException::class);
        $this->expectExceptionMessage('Log stream must be stdout or stderr');

        $this->store(new CapturingClient())->upsert('project', [new Document([
            '$id' => 'log1',
            'deploymentId' => 'dep',
            'stream' => 'other',
            'message' => 'x',
        ])]);
    }

    public function testInsertFailuresPropagate(): void
    {
        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('ClickHouse log insert failed');

        $this->store(new FailingClient())->upsert('project', [new Document([
            '$id' => 'log1',
            'deploymentId' => 'dep',
            'stream' => 'stdout',
            'message' => 'x',
        ])]);
    }

    public function testRejectsInvalidTable(): void
    {
        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('Invalid ClickHouse identifier: logs.lines');

        new ClickHouse(
            dsn: 'http://appwrite:secret@clickhouse:8123/appwrite',
            client: new CapturingClient(),
            table: 'logs.lines',
        );
    }

    private function store(ClientInterface $client): ClickHouse
    {
        return new ClickHouse(
            dsn: 'http://appwrite:secret@clickhouse:8123/appwrite',
            client: $client,
            table: 'runtime_logs',
        );
    }

    /** @param list<array<string, mixed>> $rows */
    private function jsonResponse(array $rows): ResponseInterface
    {
        return new Response(200, body: new Stream(\json_encode(['data' => $rows], JSON_THROW_ON_ERROR)));
    }
}

final class CapturingClient implements ClientInterface
{
    /** @var list<RequestInterface> */
    public array $requests = [];

    /** @param list<ResponseInterface> $responses */
    public function __construct(private array $responses = [])
    {
    }

    public function sendRequest(RequestInterface $request): ResponseInterface
    {
        $this->requests[] = $request;

        return \array_shift($this->responses) ?? new Response(200);
    }
}

/**
 * In-memory ClickHouse stand-in that applies equality filters from the
 * request's SQL placeholders and named bindings.
 */
final class FilteringClient implements ClientInterface
{
    /** @var list<RequestInterface> */
    public array $requests = [];

    /** @param list<array<string, mixed>> $rows */
    public function __construct(private readonly array $rows)
    {
    }

    public function sendRequest(RequestInterface $request): ResponseInterface
    {
        $this->requests[] = $request;
        $fields = $this->multipartFields((string) $request->getBody());
        $sql = $fields['query'] ?? '';
        $params = [];
        foreach ($fields as $name => $value) {
            if (\str_starts_with($name, 'param_')) {
                $params[\substr($name, 6)] = $value;
            }
        }

        $matched = $this->match($sql, $params);
        if (\str_contains($sql, 'SELECT count() AS total')) {
            $body = \json_encode(['data' => [['total' => \count($matched)]]], JSON_THROW_ON_ERROR);

            return new Response(200, body: new Stream($body));
        }

        $body = \json_encode(['data' => \array_values($matched)], JSON_THROW_ON_ERROR);

        return new Response(200, body: new Stream($body));
    }

    /** @return array<string, string> */
    private function multipartFields(string $body): array
    {
        $fields = [];
        $parts = \explode("\r\n\r\n", $body);
        for ($i = 0; $i < \count($parts) - 1; $i++) {
            $header = $parts[$i];
            $valuePart = $parts[$i + 1];
            $namePrefix = 'name="';
            $namePos = \strpos($header, $namePrefix);
            if ($namePos === false) {
                continue;
            }
            $nameStart = $namePos + \strlen($namePrefix);
            $nameEnd = \strpos($header, '"', $nameStart);
            if ($nameEnd === false) {
                continue;
            }
            $name = \substr($header, $nameStart, $nameEnd - $nameStart);
            $end = \strpos($valuePart, "\r\n");
            $fields[$name] = $end === false ? $valuePart : \substr($valuePart, 0, $end);
        }

        return $fields;
    }

    /**
     * @param array<string, string> $params
     * @return list<array<string, mixed>>
     */
    private function match(string $sql, array $params): array
    {
        $filters = [];
        foreach (['deploymentId', 'region', 'stream', 'resourceType', 'resourceId', 'resourceInternalId'] as $column) {
            $needle = $column . ' IN ({';
            $pos = \strpos($sql, $needle);
            if ($pos === false) {
                continue;
            }
            $start = $pos + \strlen($needle);
            $end = \strpos($sql, ':', $start);
            if ($end === false) {
                continue;
            }
            $key = \substr($sql, $start, $end - $start);
            if (isset($params[$key])) {
                $filters[$column] = $params[$key];
            }
        }

        $matched = [];
        foreach ($this->rows as $row) {
            if (($params['projectId'] ?? '') !== 'project') {
                continue;
            }
            $ok = true;
            foreach ($filters as $column => $value) {
                if (($row[$column] ?? null) !== $value) {
                    $ok = false;
                    break;
                }
            }
            if ($ok) {
                $matched[] = $row;
            }
        }

        return $matched;
    }
}

final class FailingClient implements ClientInterface
{
    public function sendRequest(RequestInterface $request): ResponseInterface
    {
        throw new \RuntimeException('ClickHouse unavailable');
    }
}
