<?php

declare(strict_types=1);

namespace Tests\Unit\Execution;

use Appwrite\Execution\Store;
use PHPUnit\Framework\TestCase;
use Psr\Http\Client\ClientInterface;
use Psr\Http\Message\RequestInterface;
use Psr\Http\Message\ResponseInterface;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Psr7\Response;
use Utopia\Psr7\Stream;

final class StoreTest extends TestCase
{
    public function testDeleteWritesATombstoneThatOutlivesTheExecution(): void
    {
        $client = new CapturingClient();
        $store = $this->store($client);

        $store->delete('project', new Document([
            '$id' => 'execution',
            '$sequence' => 42,
            '$createdAt' => '2020-08-25T10:00:00.000+00:00',
            '$updatedAt' => '2020-08-25T10:00:01.000+00:00',
            '$permissions' => ['read("user:abc")'],
            'resourceInternalId' => '10',
            'resourceId' => 'function',
            'resourceType' => 'functions',
            'status' => 'completed',
            'logs' => 'done',
        ]));

        $request = $client->requests[0];
        $this->assertStringContainsString('INSERT+INTO+%60appwrite%60.%60executions%60', (string) $request->getUri());
        \parse_str($request->getUri()->getQuery(), $parameters);
        $this->assertSame('0', $parameters['async_insert'] ?? null);
        $row = \json_decode((string) $request->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $this->assertSame('project', $row['projectId']);
        $this->assertSame('execution', $row['id']);
        $this->assertSame(['user:abc'], $row['readRoles']);
        $this->assertSame(1, $row['deleted']);
        $this->assertSame(42, $row['sequence']);
        $this->assertStringContainsString('"logs":"done"', (string) $row['document']);
        // Kept for the retention from now, not from its creation, so it outlives every snapshot.
        $this->assertGreaterThan(\date('Y-m-d H:i:s', \time() + 1_209_600 - 60), $row['expiresAt']);
    }



    public function testUpsertManyWritesEveryExecutionInOneInsert(): void
    {
        $client = new CapturingClient();
        $store = $this->store($client);

        $store->upsertMany('project', [
            new Document(['$id' => 'first', '$createdAt' => '2026-08-25T10:00:00.000+00:00', 'resourceInternalId' => '11', 'resourceType' => 'functions', 'status' => 'completed']),
            new Document(['$id' => 'second', '$createdAt' => '2026-08-25T10:00:00.000+00:00', 'resourceInternalId' => '11', 'resourceType' => 'functions', 'status' => 'failed']),
        ]);
        $store->upsertMany('project', []);

        $this->assertCount(1, $client->requests);
        \parse_str($client->requests[0]->getUri()->getQuery(), $parameters);
        $this->assertSame('0', $parameters['async_insert'] ?? null);
        $rows = \array_map(
            fn (string $line) => \json_decode($line, true, flags: JSON_THROW_ON_ERROR),
            \array_values(\array_filter(\explode("\n", (string) $client->requests[0]->getBody())))
        );
        $this->assertSame(['first', 'second'], \array_column($rows, 'id'));
        $this->assertSame(['11', '11'], \array_column($rows, 'resourceInternalId'));
        $this->assertSame([0, 0], \array_column($rows, 'deleted'));
        // A live snapshot is kept for the retention from its creation.
        $this->assertSame(['2026-09-08 10:00:00.000', '2026-09-08 10:00:00.000'], \array_column($rows, 'expiresAt'));
    }

    public function testTerminalAndDeleteVersionsWinOverLatePendingWrites(): void
    {
        $client = new CapturingClient();
        $store = $this->store($client);
        $execution = new Document([
            '$id' => 'execution',
            '$createdAt' => '2026-08-25T10:00:00.000+00:00',
            'status' => 'waiting',
        ]);

        $store->upsertMany('project', [$execution]);
        $execution->setAttribute('status', 'completed');
        $store->upsertMany('project', [$execution]);
        $execution->setAttribute('status', 'waiting');
        $store->upsertMany('project', [$execution]);
        $store->delete('project', $execution);

        [$waiting, $completed, $lateWaiting, $deleted] = \array_map(
            fn ($request) => \json_decode((string) $request->getBody(), true, flags: JSON_THROW_ON_ERROR),
            $client->requests
        );

        $this->assertGreaterThan($waiting['version'], $completed['version']);
        $this->assertGreaterThan($lateWaiting['version'], $completed['version']);
        $this->assertGreaterThan($completed['version'], $deleted['version']);
    }

    public function testGetsLatestAuthorizedExecution(): void
    {
        $document = [
            '$id' => 'execution',
            '$createdAt' => '2026-08-25T10:00:00.000+00:00',
            'resourceType' => 'functions',
            'status' => 'completed',
        ];
        $client = new CapturingClient([
            $this->jsonResponse([['document' => \json_encode($document, JSON_THROW_ON_ERROR)]]),
        ]);

        $execution = $this->store($client)->get('project', 'execution', ['user:abc']);

        $this->assertSame('execution', $execution->getId());
        $this->assertSame('completed', $execution->getAttribute('status'));
        $body = (string) $client->requests[0]->getBody();
        $this->assertStringContainsString('argMax(source.document, source.version)', $body);
        $this->assertStringContainsString('AS source', $body);
        $this->assertStringContainsString('hasAny(readRoles', $body);
        $this->assertStringContainsString('user:abc', $body);
    }

    public function testFindsAndCountsWithExecutionQueries(): void
    {
        $document = [
            '$id' => 'execution',
            '$createdAt' => '2026-08-25T10:00:00.000+00:00',
            'resourceType' => 'functions',
            'status' => 'failed',
        ];
        $client = new CapturingClient([
            $this->jsonResponse([['document' => \json_encode($document, JSON_THROW_ON_ERROR)]]),
            $this->jsonResponse([['total' => 1]]),
        ]);
        $store = $this->store($client);
        $queries = [
            Query::equal('resourceType', ['functions']),
            Query::equal('status', ['failed']),
            Query::orderDesc('$createdAt'),
            Query::limit(10),
        ];

        $executions = $store->find('project', $queries);
        $total = $store->count('project', $queries, 5);

        $this->assertCount(1, $executions);
        $this->assertSame(1, $total);
        $find = (string) $client->requests[0]->getBody();
        $this->assertStringContainsString('resourceType IN', $find);
        $this->assertStringContainsString('status IN', $find);
        $this->assertStringContainsString('ORDER BY createdAt DESC, sequence DESC, id DESC', $find);
        $this->assertStringContainsString('LIMIT {param0:Int64}', $find);
        $this->assertStringContainsString('name="param_param0"', $find);
        $count = (string) $client->requests[1]->getBody();
        $this->assertStringContainsString('least(count()', $count);
        foreach ([$find, $count] as $body) {
            // Lists and counts read the latest snapshots with FINAL instead of
            // grouping every version of every execution, document included.
            $this->assertStringContainsString('FROM `appwrite`.`executions` FINAL WHERE (projectId = {projectId:String} AND deleted = 0', $body);
            $this->assertStringNotContainsString('argMax(', $body);
            $this->assertStringNotContainsString('GROUP BY', $body);
        }
    }

    public function testListFiltersApplyToTheLatestSnapshot(): void
    {
        $client = new CapturingClient([
            $this->jsonResponse([]),
            $this->jsonResponse([['total' => 0]]),
        ]);
        $store = $this->store($client);
        $queries = [
            Query::equal('resourceInternalId', ['1608']),
            Query::equal('resourceType', ['functions']),
            Query::greaterThanEqual('$createdAt', '2026-09-28T21:00:00.000+00:00'),
            Query::lessThan('$createdAt', '2026-09-28T22:00:00.000+00:00'),
            Query::orderDesc('$createdAt'),
        ];

        $store->find('project', $queries);
        $store->count('project', $queries, 5000);

        foreach ($client->requests as $request) {
            $body = (string) $request->getBody();
            // An execution finished by the functions worker carries a later
            // createdAt on its later versions. With FINAL the window decides on
            // the latest version, so no candidate subquery is needed.
            $this->assertStringContainsString('FINAL WHERE (projectId = {projectId:String}', $body);
            $this->assertStringContainsString('resourceInternalId IN', $body);
            $this->assertStringContainsString('createdAt >=', $body);
            $this->assertStringContainsString('createdAt <', $body);
            $this->assertStringNotContainsString('SELECT id FROM', $body);
            $this->assertStringNotContainsString('source.', $body);
        }
    }

    public function testGetStillResolvesTheLatestSnapshotPerId(): void
    {
        $client = new CapturingClient([$this->jsonResponse([])]);

        $this->store($client)->get('project', 'execution');

        // A single execution is looked up by id across resources, so it keeps
        // argMax per id rather than FINAL per sorting key.
        $body = (string) $client->requests[0]->getBody();
        $this->assertStringContainsString('GROUP BY source.projectId, source.id', $body);
        $this->assertStringNotContainsString('FINAL', $body);
    }

    public function testBulkDeleteUsesLatestSnapshots(): void
    {
        $client = new CapturingClient([$this->jsonResponse([['id' => 'b']])]);
        $store = $this->store($client);

        $store->deleteByResource('project', '10', 'functions', '2026-08-01T00:00:00.000+00:00');

        $this->assertCount(2, $client->requests);
        $body = (string) $client->requests[1]->getBody();
        $this->assertStringContainsString('INSERT INTO `appwrite`.`executions`', $body);
        $this->assertStringContainsString('argMax(source.deleted, source.version)', $body);
        $this->assertStringContainsString('source.resourceInternalId = {resourceInternalId:String}', $body);
        $this->assertStringContainsString('source.createdAt < {createdBefore:String}', $body);
        $this->assertStringContainsString('HAVING argMax(source.deleted, source.version) = 0', $body);
        $this->assertStringContainsString('now64(6) + INTERVAL 1209600 SECOND', $body);
    }

    public function testRetentionDeleteResolvesSnapshotsOnlyForLiveExecutions(): void
    {
        $client = new CapturingClient([$this->jsonResponse([['id' => 'b']])]);
        $store = $this->store($client);

        $store->deleteBefore('project', '2026-08-01T00:00:00.000+00:00');

        $this->assertCount(2, $client->requests);
        $body = (string) $client->requests[1]->getBody();
        $this->assertStringContainsString('INSERT INTO `appwrite`.`executions`', $body);
        // Tombstoned executions are dropped on id, version and deleted alone,
        // before any snapshot column is aggregated.
        $this->assertStringContainsString(
            'source.id IN (SELECT source.id AS id FROM `appwrite`.`executions` AS source WHERE source.projectId = {projectId:String} AND source.createdAt < {createdBefore:String} AND source.id > {after:String} AND source.id <= {last:String} GROUP BY source.id HAVING argMax(source.deleted, source.version) = 0)',
            $body,
        );
        $live = \substr($body, \strpos($body, 'source.id IN (SELECT'));
        $live = \substr($live, 0, \strpos($live, ' = 0)'));
        $this->assertStringNotContainsString('document', $live);
        $this->assertStringContainsString('WHERE deleted = 0', $body);
    }

    public function testBulkDeleteTombstonesEachRangeBetweenBoundaries(): void
    {
        $client = new CapturingClient([
            $this->jsonResponse([['id' => 'e0999'], ['id' => 'e1999'], ['id' => 'e2002']]),
        ]);
        $store = $this->store($client);

        $store->deleteByResource('project', '10', 'functions');

        // One boundary lookup, then one insert per range.
        $this->assertCount(4, $client->requests);
        $lookup = (string) $client->requests[0]->getBody();
        $this->assertStringContainsString('row_number() OVER (ORDER BY id) AS position', $lookup);
        $this->assertStringContainsString('WHERE position % 1000 = 0 OR position = total', $lookup);
        $this->assertStringNotContainsString('document', $lookup);
        $this->assertStringNotContainsString('INSERT', $lookup);

        $ranges = [['', 'e0999'], ['e0999', 'e1999'], ['e1999', 'e2002']];
        foreach ($ranges as $index => [$after, $last]) {
            $insert = $client->requests[$index + 1];
            $this->assertStringContainsString('INSERT INTO `appwrite`.`executions`', (string) $insert->getBody());
            $this->assertSame($after, $this->param($insert, 'after'));
            $this->assertSame($last, $this->param($insert, 'last'));
        }
    }

    public function testBulkDeleteWritesNothingWhenNoExecutionIsLive(): void
    {
        $client = new CapturingClient([$this->jsonResponse([])]);

        $this->store($client)->deleteProject('project');

        $this->assertCount(1, $client->requests);
        $this->assertStringNotContainsString('INSERT', (string) $client->requests[0]->getBody());
    }

    public function testRetentionCutoffReadsOnlyCreatedAtAndDeleted(): void
    {
        $client = new CapturingClient([$this->jsonResponse([['createdAt' => '2026-11-28 10:00:00.000000']])]);
        $store = $this->store($client);

        $cutoff = $store->retentionCutoff('project', '42', 'functions', 100);

        $this->assertSame('2026-11-28 10:00:00.000000', $cutoff);
        $this->assertCount(1, $client->requests);
        $body = (string) $client->requests[0]->getBody();
        $this->assertStringContainsString('argMax(source.createdAt, source.version) AS createdAt', $body);
        $this->assertStringContainsString('argMax(source.deleted, source.version) AS deleted', $body);
        $this->assertStringContainsString('source.resourceInternalId = {resourceInternalId:String}', $body);
        $this->assertStringContainsString('source.resourceType = {resourceType:String}', $body);
        $this->assertStringContainsString('WHERE deleted = 0', $body);
        $this->assertStringContainsString('ORDER BY createdAt DESC', $body);
        $this->assertStringContainsString('LIMIT 1 OFFSET 100', $body);
        $this->assertStringNotContainsString('document', $body);
    }

    public function testRetentionCutoffIsNullWhenTheResourceKeepsFewerExecutions(): void
    {
        $store = $this->store(new CapturingClient([$this->jsonResponse([])]));

        $this->assertNull($store->retentionCutoff('project', '42', 'functions', 100));
    }


    public function testCursorUsesEveryOrderAndReversesCursorBeforeOrdering(): void
    {
        $client = new CapturingClient([$this->jsonResponse([])]);
        $cursor = new Document([
            '$id' => 'execution',
            '$sequence' => 42,
            '$createdAt' => '2026-08-25T10:00:00.000+00:00',
            'status' => 'failed',
        ]);

        $this->store($client)->find('project', [
            Query::orderAsc('status'),
            Query::orderDesc('$createdAt'),
            Query::cursorBefore($cursor),
        ]);

        $body = (string) $client->requests[0]->getBody();
        $this->assertStringContainsString('ORDER BY status DESC, createdAt ASC, sequence DESC, id DESC', $body);
        $this->assertStringContainsString('status <', $body);
        $this->assertStringContainsString('status =', $body);
        $this->assertStringContainsString('createdAt >', $body);
        $this->assertStringContainsString('sequence <', $body);
        $this->assertStringContainsString('id <', $body);
    }

    public function testOrdersByIdWhenSequenceIsAlreadyUnique(): void
    {
        $client = new CapturingClient([$this->jsonResponse([])]);

        $this->store($client)->find('project', [Query::orderDesc('$sequence')]);

        $this->assertStringContainsString(
            'ORDER BY sequence DESC, id DESC',
            (string) $client->requests[0]->getBody()
        );
    }

    public function testDoesNotDuplicateExistingIdOrder(): void
    {
        $client = new CapturingClient([$this->jsonResponse([])]);

        $this->store($client)->find('project', [Query::orderAsc('$id')]);

        $body = (string) $client->requests[0]->getBody();
        $this->assertStringContainsString('ORDER BY id ASC', $body);
        $this->assertStringNotContainsString('id ASC, id ASC', $body);
    }

    public function testCompilesStringQueryOperators(): void
    {
        $client = new CapturingClient([$this->jsonResponse([])]);

        $this->store($client)->find('project', [
            Query::containsAny('requestPath', ['/users', '/teams']),
            Query::containsAll('requestPath', ['/v1', '/users']),
            Query::regex('requestPath', '^/v1/'),
        ]);

        $body = (string) $client->requests[0]->getBody();
        $this->assertStringContainsString(' OR ', $body);
        $this->assertStringContainsString(' AND ', $body);
        $this->assertStringContainsString('match(requestPath', $body);
    }

    public function testSetsUpExecutionTable(): void
    {
        $client = new CapturingClient();

        $this->store($client)->setup();

        $this->assertCount(4, $client->requests);
        $requests = \implode("\n", \array_map(
            fn (RequestInterface $request) => (string) $request->getBody(),
            $client->requests
        ));
        $this->assertStringContainsString('ReplacingMergeTree(version)', $requests);
        $this->assertStringContainsString('ORDER BY (projectId, resourceType, resourceInternalId, id)', $requests);
        $this->assertStringContainsString('MODIFY TTL if(expiresAt', $requests);
    }

    public function testHealthChecksExecutionSchema(): void
    {
        $client = new CapturingClient([
            $this->jsonResponse([['tables' => 1]]),
            $this->jsonResponse([]),
        ]);

        $health = $this->store($client)->healthCheck();

        $this->assertTrue($health['healthy']);
        $this->assertTrue($health['schemaReady']);
        $this->assertCount(2, $client->requests);
        $this->assertStringContainsString('resourceInternalId', (string) $client->requests[1]->getBody());
    }


    public function testTombstonesKeepPublicIso8601Timestamps(): void
    {
        $client = new CapturingClient();
        $store = $this->store($client);
        $stored = '2026-09-14 21:27:33.884';

        $store->delete('project', new Document([
            '$id' => 'execution',
            '$createdAt' => $stored,
            '$updatedAt' => $stored,
            'scheduledAt' => $stored,
            'resourceType' => 'functions',
            'status' => 'completed',
        ]));

        $row = \json_decode((string) $client->requests[0]->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $document = \json_decode((string) $row['document'], true, flags: JSON_THROW_ON_ERROR);

        $this->assertSame('2026-09-14T21:27:33.884+00:00', $document['$createdAt']);
        $this->assertSame('2026-09-14T21:27:33.884+00:00', $document['$updatedAt']);
        $this->assertSame('2026-09-14T21:27:33.884+00:00', $document['scheduledAt']);
        $this->assertSame('2026-09-14 21:27:33.884', $row['createdAt']);
        $this->assertSame('2026-09-14 21:27:33.884', $row['updatedAt']);
    }


    public function testReadsStoredDbTimestampsAsIso8601(): void
    {
        $stored = '2026-09-14 21:27:33.884';
        $client = new CapturingClient([
            $this->jsonResponse([['document' => \json_encode([
                '$id' => 'execution',
                '$createdAt' => $stored,
                '$updatedAt' => $stored,
                'scheduledAt' => $stored,
                'resourceType' => 'functions',
                'status' => 'completed',
            ], JSON_THROW_ON_ERROR)]]),
        ]);

        $execution = $this->store($client)->get('project', 'execution');

        $this->assertSame('2026-09-14T21:27:33.884+00:00', $execution->getCreatedAt());
        $this->assertSame('2026-09-14T21:27:33.884+00:00', $execution->getUpdatedAt());
        $this->assertSame('2026-09-14T21:27:33.884+00:00', $execution->getAttribute('scheduledAt'));
    }




    public function testWriteFailuresPropagate(): void
    {
        $store = $this->store(new FailingClient());
        $execution = new Document([
            '$id' => 'execution',
            '$createdAt' => '2026-08-25T10:00:00.000+00:00',
            'resourceType' => 'functions',
            'status' => 'completed',
        ]);

        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('ClickHouse execution insert failed');

        $store->delete('project', $execution);
    }

    public function testDeleteFailuresPropagate(): void
    {
        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('ClickHouse execution query failed');

        $this->store(new FailingClient())->deleteProject('project');
    }

    public function testSetupFailuresRemainVisible(): void
    {
        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('ClickHouse execution query failed');

        $this->store(new FailingClient())->setup();
    }

    public function testIsEnabledOnlyWithAConnection(): void
    {
        $this->assertTrue($this->store(new CapturingClient())->isEnabled());
        $this->assertFalse((new Store(dsn: '', client: new CapturingClient()))->isEnabled());
        $this->assertFalse((new Store(dsn: 'http://appwrite:secret@clickhouse:8123/appwrite', client: null))->isEnabled());
    }

    private function store(ClientInterface $client): Store
    {
        return new Store(
            dsn: 'http://appwrite:secret@clickhouse:8123/appwrite',
            client: $client,
        );
    }

    private function param(RequestInterface $request, string $name): ?string
    {
        $body = (string) $request->getBody();
        $part = \strpos($body, 'name="param_' . $name . '"');
        if ($part === false) {
            return null;
        }
        $start = \strpos($body, "\r\n\r\n", $part);
        $end = $start === false ? false : \strpos($body, "\r\n--", $start + 4);
        if ($start === false || $end === false) {
            return null;
        }

        return \substr($body, $start + 4, $end - $start - 4);
    }

    /** @param list<array<string, mixed>> $rows */
    private function jsonResponse(array $rows): ResponseInterface
    {
        return new Response(200, body: new Stream(\json_encode(['data' => $rows], JSON_THROW_ON_ERROR)));
    }
}
