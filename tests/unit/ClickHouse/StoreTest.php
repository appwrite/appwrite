<?php

declare(strict_types=1);

namespace Tests\Unit\ClickHouse;

use PHPUnit\Framework\TestCase;
use Psr\Http\Message\RequestInterface;
use Tests\Unit\Execution\CapturingClient;
use Utopia\Database\Document;
use Utopia\Database\Exception\Order as OrderException;
use Utopia\Database\Query;
use Utopia\Psr7\Response;
use Utopia\Psr7\Stream;

final class StoreTest extends TestCase
{
    public function testSetsUpTheFrameAroundTheStoreColumns(): void
    {
        $client = new CapturingClient();

        $this->store($client)->setup();

        $create = (string) $client->requests[2]->getBody();
        $this->assertStringContainsString('CREATE TABLE IF NOT EXISTS `appwrite`.`requests`', $create);
        $this->assertStringContainsString('ENGINE = ReplacingMergeTree(version)', $create);
        $this->assertStringContainsString("readRoles Array(String),\nmethod LowCardinality(String),\ntags Array(String),\ncached UInt8,\nsize Nullable(UInt64),\ndocument String CODEC(ZSTD(3))", $create);
        $this->assertStringContainsString('ORDER BY (projectId, id)', $create);
        $this->assertStringNotContainsString('PARTITION BY', $create);
        $alter = (string) $client->requests[3]->getBody();
        $this->assertStringContainsString("ADD COLUMN IF NOT EXISTS method LowCardinality(String) AFTER readRoles,\nADD COLUMN IF NOT EXISTS tags Array(String) AFTER method,\nADD COLUMN IF NOT EXISTS cached UInt8 AFTER tags,\nADD COLUMN IF NOT EXISTS size Nullable(UInt64) AFTER cached,\nADD COLUMN IF NOT EXISTS expiresAt DateTime64(6)", $alter);
        $this->assertStringContainsString("MODIFY TTL if(expiresAt = toDateTime64('2299-12-31 23:59:59', 6), parseDateTime64BestEffort(createdAt) + toIntervalSecond(1209600 * (1 + deleted)), expiresAt) DELETE", (string) $client->requests[4]->getBody());
    }

    public function testCreatesAReplicatedTableInAReplicatedDatabase(): void
    {
        $client = new CapturingClient([new Response(200), $this->jsonResponse([['engine' => 'Replicated']])]);

        $this->store($client)->setup();

        $lookup = (string) $client->requests[1]->getBody();
        $this->assertStringContainsString('SELECT engine FROM system.databases WHERE name = {database:String}', $lookup);
        $this->assertStringContainsString('appwrite', $lookup);
        $this->assertStringContainsString('ENGINE = ReplicatedReplacingMergeTree(version)', (string) $client->requests[2]->getBody());

        // Any other database engine keeps the table on the one server.
        $client = new CapturingClient([new Response(200), $this->jsonResponse([['engine' => 'Atomic']])]);
        $this->store($client)->setup();
        $this->assertStringContainsString('ENGINE = ReplacingMergeTree(version)', (string) $client->requests[2]->getBody());
    }

    public function testZeroRetentionRemovesTheTtlATableStillHas(): void
    {
        $client = new CapturingClient([new Response(200), new Response(200), new Response(200), new Response(200), $this->jsonResponse([['tables' => 1]])]);

        $this->store($client, retention: 0)->setup();

        $this->assertStringContainsString("DEFAULT toDateTime64('2299-12-31 23:59:59', 6) AFTER document", (string) $client->requests[3]->getBody());
        $this->assertStringContainsString("engine_full LIKE '% TTL %'", (string) $client->requests[4]->getBody());
        $this->assertStringContainsString('ALTER TABLE `appwrite`.`requests` REMOVE TTL', (string) $client->requests[5]->getBody());

        $client = new CapturingClient([new Response(200), new Response(200), new Response(200), new Response(200), $this->jsonResponse([['tables' => 0]])]);
        $this->store($client, retention: 0)->setup();
        $this->assertCount(5, $client->requests);
    }

    public function testZeroRetentionWritesRowsThatNeverExpire(): void
    {
        $client = new CapturingClient([new Response(200), $this->jsonResponse([['id' => 'request']])]);
        $store = $this->store($client, retention: 0);

        $store->upsertMany('project', [$this->request()]);
        $store->deleteProject('project');

        $row = \json_decode((string) $client->requests[0]->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $this->assertSame('2299-12-31 23:59:59', $row['expiresAt']);
        $this->assertStringContainsString("SELECT projectId, id, createdAt, updatedAt, sequence, permissions, readRoles, method, tags, cached, size, document, toDateTime64('2299-12-31 23:59:59', 6), 1,", (string) $client->requests[2]->getBody());
    }

    public function testWritesBypassTheAsyncInsertBufferByDefault(): void
    {
        $client = new CapturingClient();

        $this->store($client)->upsertMany('project', [$this->request()]);

        $this->assertSame(['async_insert' => '0'], $this->settings($client->requests[0]));
    }

    public function testAsyncWritesAreBufferedWithoutWaitingForTheFlush(): void
    {
        $client = new CapturingClient();

        $this->store($client)->append('project', $this->request(), async: true);

        $this->assertSame(['async_insert' => '1', 'wait_for_async_insert' => '0'], $this->settings($client->requests[0]));
    }

    public function testWritesKeepTheStoreColumnsAndTheirRetention(): void
    {
        $client = new CapturingClient();
        $store = $this->store($client);

        $store->append('project', $this->request(), retention: 86_400);
        $store->upsertMany('project', [$this->request()]);

        $kept = \json_decode((string) $client->requests[0]->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $this->assertSame('GET', $kept['method']);
        $this->assertSame(['a', 'b'], $kept['tags']);
        $this->assertSame(1, $kept['cached']);
        $this->assertSame('2026-08-26 10:00:00.000', $kept['expiresAt']);
        $default = \json_decode((string) $client->requests[1]->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $this->assertSame('2026-09-08 10:00:00.000', $default['expiresAt']);

        // Tombstones keep the store's retention, so a longer one would let a deleted request reappear.
        $this->expectException(\InvalidArgumentException::class);
        $store->append('project', $this->request(), retention: 1_209_601);
    }

    public function testReadRolesComeFromTheReadPermissionsOnly(): void
    {
        $client = new CapturingClient();
        $request = $this->request();
        $request->setAttribute('$permissions', ['read("any")', 'update("any")', 'read("user:a")', 'read("")', 'read(any)']);

        $this->store($client)->append('project', $request);

        $row = \json_decode((string) $client->requests[0]->getBody(), true, flags: JSON_THROW_ON_ERROR);
        $this->assertSame(['any', 'user:a'], $row['readRoles']);
    }

    public function testHealthCheckProbesEveryColumnTheStoreWrites(): void
    {
        $client = new CapturingClient([
            $this->jsonResponse([['tables' => 1]]),
            $this->jsonResponse([]),
        ]);

        $health = $this->store($client)->healthCheck();

        $this->assertTrue($health['schemaReady']);
        $this->assertStringContainsString('SELECT projectId, id, createdAt, updatedAt, sequence, permissions, readRoles, method, tags, cached, size, document, expiresAt, deleted, version FROM `appwrite`.`requests` LIMIT 0', (string) $client->requests[1]->getBody());
    }

    public function testAnInvalidDatabaseNameIsRefused(): void
    {
        foreach (['1appwrite', 'app-write', 'app`write'] as $database) {
            $store = new RequestStore(dsn: "http://appwrite:secret@clickhouse:8123/{$database}", client: new CapturingClient());

            try {
                $store->setup();
                $this->fail("Database name '{$database}' was accepted");
            } catch (\RuntimeException $error) {
                $this->assertStringContainsString('Invalid ClickHouse identifier', $error->getMessage());
            }
        }

        $client = new CapturingClient();
        (new RequestStore(dsn: 'http://appwrite:secret@clickhouse:8123/_app_write2', client: $client))->setup();
        $this->assertStringContainsString('`_app_write2`.`requests`', (string) $client->requests[2]->getBody());
    }

    public function testArrayColumnsMatchOnTheirElements(): void
    {
        $client = new CapturingClient([$this->jsonResponse([])]);

        $this->store($client)->find('project', [
            Query::containsAny('tags', ['a', 'b']),
            Query::containsAll('tags', ['c']),
            Query::notContains('tags', ['d']),
            Query::equal('cached', [true]),
            Query::exists(['tags']),
            Query::notExists(['tags']),
        ]);

        $body = (string) $client->requests[0]->getBody();
        $this->assertStringContainsString('hasAny(tags, [{p1:String}, {p2:String}])', $body);
        $this->assertStringContainsString('hasAll(tags, [{p3:String}])', $body);
        $this->assertStringContainsString('NOT hasAny(tags, [{p4:String}])', $body);
        $this->assertStringContainsString('cached IN ({p5:UInt8})', $body);
        $this->assertStringContainsString('(notEmpty(tags))', $body);
        $this->assertStringContainsString('(empty(tags))', $body);
        $this->assertStringNotContainsString('positionCaseSensitive', $body);

        $this->store(new CapturingClient([$this->jsonResponse([['total' => 0]])]))->count('project', [Query::orderAsc('tags')], 10);

        $this->expectException(\InvalidArgumentException::class);
        $this->expectExceptionMessage('Unsupported request order attribute: tags');
        $this->store($client)->find('project', [Query::orderAsc('tags')]);
    }

    public function testNullableColumnsFilterOnNull(): void
    {
        $client = new CapturingClient([$this->jsonResponse([])]);

        $this->store($client)->find('project', [
            Query::isNull('size'),
            Query::isNotNull('size'),
            Query::exists(['size']),
            Query::notExists(['size']),
            Query::isNull('method'),
            Query::notExists(['method']),
            Query::isNull('tags'),
            Query::isNull('cached'),
            Query::isNotNull('cached'),
        ]);

        $body = (string) $client->requests[0]->getBody();
        $this->assertStringContainsString('size IS NULL AND size IS NOT NULL AND (size IS NOT NULL) AND (size IS NULL)', $body);
        // A string column keeps '' for none, an array no element, and any other column always has a value.
        $this->assertStringContainsString("method = '' AND (method = '') AND empty(tags) AND 0 AND 1", $body);
    }

    public function testNullableColumnsStoreNull(): void
    {
        $client = new CapturingClient();
        $request = $this->request();
        $store = $this->store($client);

        $store->append('project', $request);
        $store->append('project', $request->setAttribute('size', 512));

        $this->assertNull(\json_decode((string) $client->requests[0]->getBody(), true, flags: JSON_THROW_ON_ERROR)['size']);
        $this->assertSame(512, \json_decode((string) $client->requests[1]->getBody(), true, flags: JSON_THROW_ON_ERROR)['size']);
    }

    public function testNullableColumnsSortNullLastAndPageThroughIt(): void
    {
        $client = new CapturingClient(\array_fill(0, 4, $this->jsonResponse([])));
        $store = $this->store($client);
        $sized = new Document(['$id' => 'sized', '$sequence' => 7, 'size' => 512]);
        $unsized = new Document(['$id' => 'unsized', '$sequence' => 8, 'size' => null]);

        $store->find('project', [Query::orderAsc('size'), Query::cursorAfter($sized)]);
        $store->find('project', [Query::orderAsc('size'), Query::cursorAfter($unsized)]);
        $store->find('project', [Query::orderDesc('size'), Query::cursorBefore($sized)]);
        $store->find('project', [Query::orderDesc('size'), Query::cursorBefore($unsized)]);

        $bodies = \array_map(fn (RequestInterface $request): string => (string) $request->getBody(), $client->requests);

        $this->assertStringContainsString('ORDER BY size ASC NULLS LAST, sequence ASC, id ASC', $bodies[0]);
        // After a size: larger ones, then those without one.
        $this->assertStringContainsString('((size > {p1:UInt64} OR size IS NULL)) OR (size = {p1:UInt64} AND sequence > {p2:UInt64})', $bodies[0]);
        // After no size: only others without one.
        $this->assertStringContainsString('((size IS NULL AND sequence > {p1:UInt64}) OR (size IS NULL AND sequence = {p1:UInt64} AND id > {p2:String}))', $bodies[1]);
        $this->assertStringNotContainsString('IS NOT NULL', $bodies[1]);

        // Backwards the page is read in reverse, NULL first, and reversed afterwards.
        $this->assertStringContainsString('ORDER BY size ASC NULLS FIRST, sequence DESC, id DESC', $bodies[2]);
        $this->assertStringContainsString('((size > {p1:UInt64})', $bodies[2]);
        $this->assertStringNotContainsString('size IS NULL)', $bodies[2]);
        // Before no size: every size, then others without one.
        $this->assertStringContainsString('((size IS NOT NULL) OR (size IS NULL AND sequence < {p1:UInt64})', $bodies[3]);
    }

    public function testACursorWithoutAValueIsRefusedOnAColumnThatIsNotNullable(): void
    {
        $this->expectException(OrderException::class);

        $this->store(new CapturingClient([$this->jsonResponse([])]))->find('project', [
            Query::orderAsc('method'),
            Query::cursorAfter(new Document(['$id' => 'request', '$sequence' => 1])),
        ]);
    }

    public function testRefusesAnAttributeTheStoreDoesNotQuery(): void
    {
        $this->expectException(\InvalidArgumentException::class);
        $this->expectExceptionMessage('Unsupported request query attribute: path');

        $this->store(new CapturingClient())->find('project', [Query::equal('path', ['/'])]);
    }

    public function testDeleteProjectTombstonesOnlyTheProject(): void
    {
        $client = new CapturingClient([$this->jsonResponse([['id' => 'request']])]);

        $this->store($client)->deleteProject('project');

        $insert = (string) $client->requests[1]->getBody();
        $this->assertStringContainsString('INSERT INTO `appwrite`.`requests` (projectId, id, createdAt, updatedAt, sequence, permissions, readRoles, method, tags, cached, size, document, expiresAt, deleted, version)', $insert);
        $this->assertStringContainsString('WHERE source.projectId = {projectId:String} AND source.id > {after:String}', $insert);
    }

    private function store(CapturingClient $client, int $retention = 1_209_600): RequestStore
    {
        return new RequestStore(
            dsn: 'http://appwrite:secret@clickhouse:8123/appwrite',
            client: $client,
            retention: $retention,
        );
    }

    private function request(): Document
    {
        return new Document([
            '$id' => 'request',
            '$createdAt' => '2026-08-25T10:00:00.000+00:00',
            'method' => 'GET',
            'tags' => ['a', 'b'],
            'cached' => true,
        ]);
    }

    /** @return array<string, string> */
    private function settings(RequestInterface $request): array
    {
        \parse_str($request->getUri()->getQuery(), $parameters);
        unset($parameters['query']);

        return $parameters;
    }

    /** @param list<array<string, mixed>> $rows */
    private function jsonResponse(array $rows): Response
    {
        return new Response(200, body: new Stream(\json_encode(['data' => $rows], JSON_THROW_ON_ERROR)));
    }
}
