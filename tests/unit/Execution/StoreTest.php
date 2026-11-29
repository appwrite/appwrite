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
    public function testCreatesExecutionSnapshot(): void
    {
        $client = new CapturingClient();
        $store = $this->store($client);

        $store->create('project', new Document([
            '$id' => 'execution',
            '$sequence' => 42,
            '$createdAt' => '2026-08-25T10:00:00.000+00:00',
            '$updatedAt' => '2026-08-25T10:00:00.000+00:00',
            '$permissions' => ['read("user:abc")'],
            'resourceInternalId' => '10',
            'resourceId' => 'function',
            'resourceType' => 'functions',
            'status' => 'waiting',
        ]));

        $request = $client->requests[0];
        $this->assertStringContainsString('INSERT+INTO+%60appwrite%60.%60executions%60', (string) $request->getUri());
        $row = \json_decode((string) $request->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $this->assertSame('project', $row['projectId']);
        $this->assertSame('execution', $row['id']);
        $this->assertSame(['user:abc'], $row['readRoles']);
        $this->assertSame('waiting', $row['status']);
        $this->assertSame(0, $row['deleted']);
        $this->assertSame(42, $row['sequence']);
        $this->assertGreaterThan(0, $row['version']);
        $this->assertSame('2026-09-08 10:00:00.000', $row['expiresAt']);
    }

    public function testUpdatesAndDeletesWithNewSnapshots(): void
    {
        $client = new CapturingClient();
        $store = $this->store($client);
        $execution = new Document([
            '$id' => 'execution',
            '$createdAt' => '2020-08-25T10:00:00.000+00:00',
            '$updatedAt' => '2020-08-25T10:00:01.000+00:00',
            'resourceInternalId' => '10',
            'resourceType' => 'sites',
            'status' => 'completed',
            'logs' => 'done',
        ]);

        $store->update('project', $execution);
        $store->delete('project', $execution);

        $updated = \json_decode((string) $client->requests[0]->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $deleted = \json_decode((string) $client->requests[1]->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $this->assertSame(0, $updated['deleted']);
        $this->assertSame(1, $deleted['deleted']);
        $this->assertGreaterThan($updated['version'], $deleted['version']);
        $this->assertGreaterThan($updated['expiresAt'], $deleted['expiresAt']);
        $this->assertStringContainsString('"logs":"done"', (string) $updated['document']);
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
        $this->assertStringContainsString('least(count()', (string) $client->requests[1]->getBody());
        $this->assertStringNotContainsString('source.id IN (SELECT id', $find);
    }

    public function testCreatedAtWindowNarrowsAggregationToMatchingExecutions(): void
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
            $this->assertStringContainsString('source.id IN (SELECT id FROM `appwrite`.`executions` WHERE projectId = {projectId:String}', $body);
            // The window only picks candidate executions; versions are not
            // filtered by it.
            $this->assertStringNotContainsString('source.createdAt >=', $body);
            $this->assertStringNotContainsString('source.createdAt <', $body);
        }
    }

    public function testBulkDeleteUsesLatestSnapshots(): void
    {
        $client = new CapturingClient([$this->jsonResponse([['executions' => 2, 'last' => 'b']])]);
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
        $client = new CapturingClient([$this->jsonResponse([['executions' => 2, 'last' => 'b']])]);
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

    public function testBulkDeleteTombstonesInBatchesAfterTheLastId(): void
    {
        $client = new CapturingClient([
            $this->jsonResponse([['executions' => 1000, 'last' => 'e0999']]),
            new Response(200),
            $this->jsonResponse([['executions' => 3, 'last' => 'e1002']]),
        ]);
        $store = $this->store($client);

        $store->deleteByResource('project', '10', 'functions');

        // A full batch asks for the next one; a short batch is the last.
        $this->assertCount(4, $client->requests);
        $first = (string) $client->requests[0]->getBody();
        $this->assertStringContainsString('SELECT count() AS executions, max(id) AS last', $first);
        $this->assertStringContainsString('ORDER BY source.id LIMIT 1000', $first);
        $this->assertStringNotContainsString('document', $first);
        $this->assertStringNotContainsString('INSERT', $first);

        $this->assertStringContainsString('INSERT INTO `appwrite`.`executions`', (string) $client->requests[1]->getBody());
        $this->assertSame('e0999', $this->param($client->requests[1], 'last'));
        $this->assertSame('e0999', $this->param($client->requests[2], 'after'));
        $this->assertSame('e1002', $this->param($client->requests[3], 'last'));
        $this->assertSame('e0999', $this->param($client->requests[3], 'after'));
    }

    public function testBulkDeleteWritesNothingWhenNoExecutionIsLive(): void
    {
        $client = new CapturingClient([$this->jsonResponse([['executions' => 0, 'last' => '']])]);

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

    public function testTerminalAndDeleteVersionsWinOverLatePendingWrites(): void
    {
        $client = new CapturingClient();
        $store = $this->store($client);
        $execution = new Document([
            '$id' => 'execution',
            '$createdAt' => '2026-08-25T10:00:00.000+00:00',
            'status' => 'waiting',
        ]);

        $store->upsert('project', $execution);
        $execution->setAttribute('status', 'completed');
        $store->upsert('project', $execution);
        $execution->setAttribute('status', 'waiting');
        $store->upsert('project', $execution);
        $store->delete('project', $execution);

        $waiting = \json_decode((string) $client->requests[0]->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $completed = \json_decode((string) $client->requests[1]->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $lateWaiting = \json_decode((string) $client->requests[2]->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $deleted = \json_decode((string) $client->requests[3]->getBody(), true, flags: JSON_THROW_ON_ERROR);

        $this->assertGreaterThan($waiting['version'], $completed['version']);
        $this->assertGreaterThan($lateWaiting['version'], $completed['version']);
        $this->assertGreaterThan($completed['version'], $deleted['version']);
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
        $this->assertStringContainsString('MODIFY TTL expiresAt DELETE', $requests);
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

    public function testAssignsSequenceFromCreatedAtWhenMissing(): void
    {
        $client = new CapturingClient();
        $store = $this->store($client);
        $createdAt = '2026-08-25T10:00:00.123456+00:00';

        $store->create('project', new Document([
            '$id' => 'execution-a',
            '$createdAt' => $createdAt,
            '$updatedAt' => $createdAt,
            'status' => 'waiting',
        ]));
        $store->create('project', new Document([
            '$id' => 'execution-b',
            '$createdAt' => $createdAt,
            '$updatedAt' => $createdAt,
            'status' => 'waiting',
        ]));
        $store->create('project', new Document([
            '$id' => 'execution-c',
            '$createdAt' => '2026-08-25T10:00:01.000000+00:00',
            '$updatedAt' => '2026-08-25T10:00:01.000000+00:00',
            'status' => 'waiting',
        ]));
        $store->create('project', new Document([
            '$id' => 'execution-d',
            '$sequence' => 42,
            '$createdAt' => $createdAt,
            '$updatedAt' => $createdAt,
            'status' => 'waiting',
        ]));

        $first = \json_decode((string) $client->requests[0]->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $sameCreatedAt = \json_decode((string) $client->requests[1]->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $later = \json_decode((string) $client->requests[2]->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $preserved = \json_decode((string) $client->requests[3]->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $document = \json_decode((string) $first['document'], true, flags: JSON_THROW_ON_ERROR);

        $this->assertGreaterThan(0, $first['sequence']);
        $this->assertSame($first['sequence'], $document['$sequence']);
        $this->assertSame($first['sequence'], $sameCreatedAt['sequence']);
        $this->assertNotSame($first['sequence'], $later['sequence']);
        $this->assertSame(42, $preserved['sequence']);
    }

    public function testPersistsPublicIso8601Timestamps(): void
    {
        $client = new CapturingClient();
        $store = $this->store($client);
        $stored = '2026-09-14 21:27:33.884';

        $store->create('project', new Document([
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

    public function testFillsMissingTimestampsAsIso8601(): void
    {
        $client = new CapturingClient();
        $this->store($client)->create('project', new Document([
            '$id' => 'execution',
            'resourceType' => 'functions',
            'status' => 'completed',
        ]));

        $row = \json_decode((string) $client->requests[0]->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $document = \json_decode((string) $row['document'], true, flags: JSON_THROW_ON_ERROR);

        $this->assertRfc3339($document['$createdAt']);
        $this->assertRfc3339($document['$updatedAt']);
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

    public function testWritesBypassAsyncInsertBuffer(): void
    {
        $client = new CapturingClient();
        $store = $this->store($client);

        $store->upsertMany('project', [
            new Document(['$id' => 'first', 'resourceType' => 'functions', 'status' => 'waiting']),
            new Document(['$id' => 'second', 'resourceType' => 'functions', 'status' => 'completed']),
        ]);
        $store->delete('project', new Document(['$id' => 'first', 'resourceType' => 'functions']));

        $this->assertCount(2, $client->requests);
        foreach ($client->requests as $request) {
            \parse_str($request->getUri()->getQuery(), $parameters);
            $this->assertSame('0', $parameters['async_insert'] ?? null);
        }
    }

    public function testInsertBufferWritesThroughAsyncInsert(): void
    {
        $client = new CapturingClient();
        $store = new Store(
            dsn: 'http://appwrite:secret@clickhouse:8123/appwrite',
            client: $client,
            insertBuffer: 1500,
        );

        $store->upsert('project', new Document(['$id' => 'first', 'resourceType' => 'functions', 'status' => 'completed']));
        $store->delete('project', new Document(['$id' => 'first', 'resourceType' => 'functions']));

        $this->assertCount(2, $client->requests);
        foreach ($client->requests as $request) {
            \parse_str($request->getUri()->getQuery(), $parameters);
            $this->assertSame('1', $parameters['async_insert'] ?? null);
            // The write must not return before its rows are stored.
            $this->assertSame('1', $parameters['wait_for_async_insert'] ?? null);
            $this->assertSame('0', $parameters['async_insert_use_adaptive_busy_timeout'] ?? null);
            $this->assertSame('1500', $parameters['async_insert_busy_timeout_max_ms'] ?? null);
        }
    }

    public function testFirstSnapshotBypassesInsertBuffer(): void
    {
        $client = new CapturingClient();
        $store = new Store(
            dsn: 'http://appwrite:secret@clickhouse:8123/appwrite',
            client: $client,
            insertBuffer: 500,
        );

        $store->upsert('project', new Document(['$id' => 'queued', 'resourceType' => 'functions', 'status' => 'waiting']));
        $store->upsert('project', new Document(['$id' => 'later', 'resourceType' => 'functions', 'status' => 'scheduled']));
        $store->upsertMany('project', [
            new Document(['$id' => 'queued', 'resourceType' => 'functions', 'status' => 'waiting']),
            new Document(['$id' => 'done', 'resourceType' => 'functions', 'status' => 'completed']),
        ]);

        $this->assertCount(4, $client->requests);
        $modes = \array_map(function ($request) {
            \parse_str($request->getUri()->getQuery(), $parameters);
            return $parameters['async_insert'] ?? null;
        }, $client->requests);
        // A mixed batch writes its first snapshots unbuffered and the rest buffered.
        $this->assertSame(['0', '0', '0', '1'], $modes);
        $this->assertStringContainsString('"queued"', (string) $client->requests[2]->getBody());
        $this->assertStringNotContainsString('"done"', (string) $client->requests[2]->getBody());
        $this->assertStringContainsString('"done"', (string) $client->requests[3]->getBody());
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

        $store->create('project', $execution);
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

    private function store(ClientInterface $client): Store
    {
        return new Store(
            dsn: 'http://appwrite:secret@clickhouse:8123/appwrite',
            client: $client,
        );
    }

    private function assertRfc3339(string $value): void
    {
        $parsed = \DateTimeImmutable::createFromFormat(\DateTimeInterface::RFC3339_EXTENDED, $value);
        $this->assertInstanceOf(\DateTimeImmutable::class, $parsed, $value);
        $this->assertSame($parsed->format(\DateTimeInterface::RFC3339_EXTENDED), $value);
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
