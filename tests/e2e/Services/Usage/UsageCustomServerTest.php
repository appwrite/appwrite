<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Usage;

use Appwrite\Platform\Workers\StatsResources;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Group;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Tests\E2E\Services\Functions\FunctionsBase;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\RelationshipDeleteAction;
use Utopia\Database\RelationshipType;
use Utopia\Database\Validator\Authorization;
use Utopia\DSN\DSN;
use Utopia\System\System;

use function Swoole\Coroutine\run;

final class UsageCustomServerTest extends Scope
{
    use ProjectCustom;
    use SideServer;
    use FunctionsBase;
    private const string USAGE_EVENTS_TABLE = 'projects_usage_events';

    public function testListEventsReturnsRequestedEmptySeries(): void
    {
        $this->waitForUsageStats();

        $response = $this->call('/usage/events', [
            'metrics' => ['test.unknown.event'],
            'interval' => '1h',
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('1h', $response['body']['interval']);
        $this->assertSame('test.unknown.event', $response['body']['metrics'][0]['metric']);
        $this->assertSame([], $response['body']['metrics'][0]['points']);
    }

    public function testListGaugesReturnsEveryRequestedSeries(): void
    {
        $this->waitForUsageStats();

        $response = $this->call('/usage/gauges', [
            'metrics' => ['test.unknown.gauge', 'test.second.gauge'],
            'interval' => '1h',
            'aggregate' => 'max',
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(
            ['test.unknown.gauge', 'test.second.gauge'],
            array_column($response['body']['metrics'], 'metric'),
        );
        $this->assertSame([], $response['body']['metrics'][0]['points']);
        $this->assertSame([], $response['body']['metrics'][1]['points']);
    }

    public function testFlatEventAggregateNormalizesExplicitEndTime(): void
    {
        $this->waitForUsageStats();

        $response = $this->call('/usage/events', [
            'metrics' => ['test.unknown.event'],
            'endAt' => '2026-04-09T12:00:00.000Z',
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('2026-04-09T12:00:00.000+00:00', $response['body']['metrics'][0]['points'][0]['time']);
    }

    public function testUnknownMaxGaugeDoesNotFabricateZeroSeries(): void
    {
        $this->waitForUsageStats();

        $flat = $this->call('/usage/gauges', [
            'metrics' => ['test.unknown.max.gauge'],
            'aggregate' => 'max',
        ]);
        $interval = $this->call('/usage/gauges', [
            'metrics' => ['test.unknown.max.gauge'],
            'interval' => '1h',
            'aggregate' => 'max',
        ]);

        $this->assertSame(200, $flat['headers']['status-code']);
        $this->assertSame([], $flat['body']['metrics'][0]['points']);
        $this->assertSame(200, $interval['headers']['status-code']);
        $this->assertSame([], $interval['body']['metrics'][0]['points']);
    }

    public function testInvalidFilterAttributeIsRejected(): void
    {
        $this->waitForUsageStats();

        $response = $this->call('/usage/events', [
            'metrics' => ['network.requests'],
            'queries' => ['equal("osVersion", ["15"])'],
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_query_invalid', $response['body']['type']);
        $this->assertNotSame(500, $response['headers']['status-code']);
    }

    public function testStructuralFilterQueryIsRejected(): void
    {
        $this->waitForUsageStats();

        $response = $this->call('/usage/events', [
            'metrics' => ['network.requests'],
            'queries' => ['limit(10)'],
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_query_invalid', $response['body']['type']);
    }

    public function testDisabledStatsReturnCataloguedError(): void
    {
        if (System::getEnv('_APP_USAGE_STATS', 'enabled') !== 'disabled') {
            $this->markTestSkipped('_APP_USAGE_STATS is enabled on this stack; disabled-mode coverage needs a stack with _APP_USAGE_STATS=disabled');
        }

        $events = $this->call('/usage/events', [
            'metrics' => ['network.requests'],
        ]);
        $gauges = $this->call('/usage/gauges', [
            'metrics' => ['files.storage'],
        ]);

        $this->assertSame(403, $events['headers']['status-code']);
        $this->assertSame('general_usage_disabled', $events['body']['type']);
        $this->assertSame(403, $gauges['headers']['status-code']);
        $this->assertSame('general_usage_disabled', $gauges['body']['type']);
        $this->assertArrayHasKey('message', $events['body']);
        $this->assertNotSame('', $events['body']['message']);
    }

    public function testUsageReadScopeIsRequired(): void
    {
        $project = $this->getProject();
        $key = $this->getNewKey(['project.read']);
        $response = $this->client->call(Client::METHOD_GET, '/usage/events', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $key,
        ], [
            'metrics' => ['network.requests'],
        ]);

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);
    }

    public static function databaseApis(): \Iterator
    {
        yield 'documents' => ['databases', 'collections', 'documents', 'attributes', 'collectionId', 'documentId'];
        yield 'rows' => ['tablesdb', 'tables', 'rows', 'columns', 'tableId', 'rowId'];
    }

    #[DataProvider('databaseApis')]
    public function testDatabaseOperationResourceId(string $api, string $containers, string $records, string $attributes, string $containerIdKey, string $recordIdKey): void
    {
        self::$project = $this->getProject(true);
        $this->waitForUsageStats();
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $databaseIds = [Id::unique(), Id::unique()];
        $containerId = Id::unique();
        $paths = [];

        // Test for SUCCESS: each API shares the database operation emitters.
        foreach ($databaseIds as $databaseId) {
            $response = $this->client->call(Client::METHOD_POST, "/$api", $headers, [
                'databaseId' => $databaseId,
                'name' => 'Usage attribution ' . $databaseId,
            ]);
            $this->assertSame(201, $response['headers']['status-code']);
            $path = "/$api/$databaseId/$containers/$containerId";
            $response = $this->client->call(Client::METHOD_POST, "/$api/$databaseId/$containers", $headers, [
                $containerIdKey => $containerId,
                'name' => 'Usage attribution',
            ]);
            $this->assertSame(201, $response['headers']['status-code']);
            $response = $this->client->call(Client::METHOD_POST, "$path/$attributes/integer", $headers, [
                'key' => 'count',
                'required' => true,
            ]);
            $this->assertSame(202, $response['headers']['status-code']);
            $this->assertEventually(function () use ($path, $attributes, $headers) {
                $response = $this->client->call(Client::METHOD_GET, "$path/$attributes/count", $headers);
                $this->assertSame(200, $response['headers']['status-code']);
                $this->assertSame('available', $response['body']['status']);
            });
            $paths[] = "$path/$records";
        }

        $response = $this->client->call(Client::METHOD_GET, $paths[0], $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(0, $response['body']['total']);
        foreach ($paths as $path) {
            $response = $this->client->call(Client::METHOD_POST, $path, $headers, [
                $recordIdKey => 'single',
                'data' => ['count' => 1],
            ]);
            $this->assertSame(201, $response['headers']['status-code']);
            $response = $this->client->call(Client::METHOD_GET, "$path/single", $headers);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(1, $response['body']['count']);
        }
        $response = $this->client->call(Client::METHOD_GET, $paths[0], $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(1, $response['body']['total']);

        foreach ([Client::METHOD_PATCH, Client::METHOD_PUT] as $method) {
            $response = $this->client->call($method, "$paths[0]/single", $headers, ['data' => ['count' => 2]]);
            $this->assertSame(200, $response['headers']['status-code']);
        }
        foreach (['increment', 'decrement'] as $operation) {
            $response = $this->client->call(Client::METHOD_PATCH, "$paths[0]/single/count/$operation", $headers, ['value' => 1]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame($operation === 'increment' ? 3 : 2, $response['body']['count']);
        }
        $bulk = [
            ['$id' => 'bulk-a', 'count' => 1],
            ['$id' => 'bulk-b', 'count' => 1],
        ];
        $response = $this->client->call(Client::METHOD_POST, $paths[0], $headers, [$records => $bulk]);
        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertSame(2, $response['body']['total']);
        $queries = [Query::equal('$id', ['bulk-a', 'bulk-b'])->toString()];
        $response = $this->client->call(Client::METHOD_PATCH, $paths[0], $headers, [
            'queries' => $queries,
            'data' => ['count' => 2],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(2, $response['body']['total']);
        $response = $this->client->call(Client::METHOD_PUT, $paths[0], $headers, [$records => $bulk]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(2, $response['body']['total']);
        $response = $this->client->call(Client::METHOD_DELETE, "$paths[0]/single", $headers);
        $this->assertSame(204, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_DELETE, $paths[0], $headers, ['queries' => $queries]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(2, $response['body']['total']);

        // A single commit must retain the public ID of each database group.
        $response = $this->client->call(Client::METHOD_POST, "/$api/transactions", $headers);
        $this->assertSame(201, $response['headers']['status-code']);
        $transactionId = $response['body']['$id'];
        $operations = [];
        foreach ([$databaseIds[0], $databaseIds[1], $databaseIds[1]] as $index => $databaseId) {
            $operations[] = [
                'databaseId' => $databaseId,
                $containerIdKey => $containerId,
                $recordIdKey => 'transaction-' . $index,
                'action' => 'create',
                'data' => ['count' => 1],
            ];
        }
        $response = $this->client->call(Client::METHOD_POST, "/$api/transactions/$transactionId/operations", $headers, ['operations' => $operations]);
        $this->assertSame(201, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_PATCH, "/$api/transactions/$transactionId", $headers, ['commit' => true]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('committed', $response['body']['status']);

        // Project totals are unchanged; filtering must neither lose nor mix databases.
        $expected = [
            '' => [4, 18],
            $databaseIds[0] => [3, 15],
            $databaseIds[1] => [1, 3],
            $this->getProject()['$id'] => [0, 0],
            Id::unique() => [0, 0],
        ];
        $usageHeaders = array_merge($headers, ['x-appwrite-key' => $this->getNewKey(['usage.read'])]);
        foreach ($expected as $resourceId => $values) {
            $this->assertEventually(function () use ($resourceId, $values, $usageHeaders) {
                $response = $this->client->call(Client::METHOD_GET, '/usage/events', $usageHeaders, [
                    'metrics' => ['databases.operations.reads', 'databases.operations.writes'],
                    'queries' => $resourceId === '' ? [] : [Query::equal('resourceId', [$resourceId])->toString()],
                ]);
                $this->assertSame(200, $response['headers']['status-code']);
                foreach ($values as $index => $value) {
                    $this->assertEquals($value, array_sum(array_column($response['body']['metrics'][$index]['points'], 'value')), "Resource '$resourceId': " . $response['body']['metrics'][$index]['metric']);
                }
            }, 60_000, 500);
        }
    }

    #[DataProvider('databaseApis')]
    public function testNestedRelationshipOperationsAreMetered(string $api, string $containers, string $records, string $attributes, string $containerIdKey, string $recordIdKey): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->markTestSkipped('The database adapter does not support relationships');
        }

        self::$project = $this->getProject(true);
        $this->waitForUsageStats();
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $databaseId = Id::unique();
        $path = $this->createAlbumsWithTracks($api, $databaseId, $containers, $attributes, $containerIdKey, $headers);

        // Test for SUCCESS: a write is metered as its document plus every related document in its payload.
        $albums = "$path/albums/$records";
        $tracks = static fn (int $count): array => \array_map(
            static fn (int $index): array => ['$id' => 'track' . $index, 'name' => 'Track ' . $index],
            \range(1, $count),
        );
        $response = $this->client->call(Client::METHOD_POST, $albums, $headers, [
            $recordIdKey => 'album1',
            'data' => ['name' => 'Album', 'tracks' => $tracks(2)],
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_PATCH, "$albums/album1", $headers, [
            'data' => ['tracks' => $tracks(4)],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_PATCH, "$albums/album1", $headers, [
            'data' => ['name' => 'Renamed'],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        // Test for SUCCESS: a read is metered as every document it returns, related documents included.
        $select = [Query::select(['*', 'tracks.*'])->toString()];
        $response = $this->client->call(Client::METHOD_GET, "$albums/album1", $headers, ['queries' => $select]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertCount(4, $response['body']['tracks']);
        $this->assertSame('5', $response['headers']['x-debug-operations']);
        $response = $this->client->call(Client::METHOD_GET, $albums, $headers, ['queries' => $select]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(1, $response['body']['total']);
        $response = $this->client->call(Client::METHOD_GET, "$albums/album1", $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('1', $response['headers']['x-debug-operations']);

        $usageHeaders = array_merge($headers, ['x-appwrite-key' => $this->getNewKey(['usage.read'])]);
        $this->assertEventually(function () use ($databaseId, $usageHeaders) {
            $response = $this->client->call(Client::METHOD_GET, '/usage/events', $usageHeaders, [
                'metrics' => ['databases.operations.reads', 'databases.operations.writes'],
                'queries' => [Query::equal('resourceId', [$databaseId])->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertEquals(11, array_sum(array_column($response['body']['metrics'][0]['points'], 'value')), 'reads: 5 for the album with its four tracks, 5 for the same list, 1 without relationships');
            $this->assertEquals(9, array_sum(array_column($response['body']['metrics'][1]['points'], 'value')), 'writes: 3 for the create, 5 for the update with four tracks, 1 for the rename');
        }, 60_000, 500);
    }

    #[DataProvider('databaseApis')]
    public function testCachedListOperationsAreMetered(string $api, string $containers, string $records, string $attributes, string $containerIdKey, string $recordIdKey): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->markTestSkipped('The database adapter does not support relationships');
        }

        self::$project = $this->getProject(true);
        $this->waitForUsageStats();
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $databaseId = Id::unique();
        $path = $this->createAlbumsWithTracks($api, $databaseId, $containers, $attributes, $containerIdKey, $headers);
        $albums = "$path/albums/$records";
        $response = $this->client->call(Client::METHOD_POST, $albums, $headers, [
            $recordIdKey => 'album1',
            'data' => [
                'name' => 'Album',
                'tracks' => [
                    ['$id' => 'track1', 'name' => 'Track 1'],
                    ['$id' => 'track2', 'name' => 'Track 2'],
                ],
            ],
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        // Test for SUCCESS: a list served from the list cache meters the related documents it returns, as the uncached list does.
        $select = [Query::select(['*', 'tracks.*'])->toString()];
        $uncached = $this->client->call(Client::METHOD_GET, $albums, $headers, ['queries' => $select]);
        $this->assertSame(200, $uncached['headers']['status-code']);
        $this->assertArrayNotHasKey('x-appwrite-cache', $uncached['headers']);
        $miss = $this->client->call(Client::METHOD_GET, $albums, $headers, ['queries' => $select, 'ttl' => 60]);
        $this->assertSame(200, $miss['headers']['status-code']);
        $this->assertSame('miss', $miss['headers']['x-appwrite-cache']);
        $hit = $this->client->call(Client::METHOD_GET, $albums, $headers, ['queries' => $select, 'ttl' => 60]);
        $this->assertSame(200, $hit['headers']['status-code']);
        $this->assertSame('hit', $hit['headers']['x-appwrite-cache']);
        $this->assertCount(2, $hit['body'][$records][0]['tracks']);
        $this->assertSame($miss['body'][$records], $hit['body'][$records]);

        $usageHeaders = array_merge($headers, ['x-appwrite-key' => $this->getNewKey(['usage.read'])]);
        $this->assertEventually(function () use ($databaseId, $usageHeaders) {
            $response = $this->client->call(Client::METHOD_GET, '/usage/events', $usageHeaders, [
                'metrics' => ['databases.operations.reads'],
                'queries' => [Query::equal('resourceId', [$databaseId])->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(9, (int) array_sum(array_column($response['body']['metrics'][0]['points'], 'value')), 'reads: the album and its two tracks for the uncached list, the cache miss and the cache hit');
        }, 60_000, 500);
    }

    #[DataProvider('databaseApis')]
    public function testUpsertQueryAndCursorOperationsAreMetered(string $api, string $containers, string $records, string $attributes, string $containerIdKey, string $recordIdKey): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->markTestSkipped('The database adapter does not support relationships');
        }

        self::$project = $this->getProject(true);
        $this->waitForUsageStats();
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $databaseId = Id::unique();
        $path = $this->createAlbumsWithTracks($api, $databaseId, $containers, $attributes, $containerIdKey, $headers);

        // Test for SUCCESS: an upsert is metered as its document plus every related document in its payload.
        $albums = "$path/albums/$records";
        $response = $this->client->call(Client::METHOD_PUT, "$albums/album1", $headers, [
            'data' => [
                'name' => 'Album 1',
                'tracks' => [
                    ['$id' => 'track1', 'name' => 'Track 1'],
                    ['$id' => 'track2', 'name' => 'Track 2'],
                ],
            ],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_PUT, "$albums/album2", $headers, [
            'data' => [
                'name' => 'Album 2',
                'tracks' => [
                    ['$id' => 'track3', 'name' => 'Track 3'],
                ],
            ],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        // Test for SUCCESS: a query and a page after a cursor are metered as the documents they return, related documents included, and not the cursor document.
        $select = Query::select(['*', 'tracks.*'])->toString();
        $response = $this->client->call(Client::METHOD_POST, "$albums/query", $headers, [
            'queries' => [$select],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(['album1', 'album2'], array_column($response['body'][$records], '$id'));
        $this->assertCount(2, $response['body'][$records][0]['tracks']);
        $this->assertCount(1, $response['body'][$records][1]['tracks']);
        $response = $this->client->call(Client::METHOD_GET, $albums, $headers, [
            'queries' => [$select, Query::cursorAfter(new Document(['$id' => 'album1']))->toString()],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(['album2'], array_column($response['body'][$records], '$id'));
        $this->assertCount(1, $response['body'][$records][0]['tracks']);

        $usageHeaders = array_merge($headers, ['x-appwrite-key' => $this->getNewKey(['usage.read'])]);
        $this->assertEventually(function () use ($databaseId, $usageHeaders) {
            $response = $this->client->call(Client::METHOD_GET, '/usage/events', $usageHeaders, [
                'metrics' => ['databases.operations.reads', 'databases.operations.writes'],
                'queries' => [Query::equal('resourceId', [$databaseId])->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(7, (int) array_sum(array_column($response['body']['metrics'][0]['points'], 'value')), 'reads: 5 for the query of both albums with their three tracks, 2 for album2 and its track on the page after album1');
            $this->assertSame(5, (int) array_sum(array_column($response['body']['metrics'][1]['points'], 'value')), 'writes: 3 for the upsert of album1 with two tracks, 2 for the upsert of album2 with one');
        }, 60_000, 500);
    }

    #[DataProvider('databaseApis')]
    public function testStagedUpdateAndUpsertOperationsAreMetered(string $api, string $containers, string $records, string $attributes, string $containerIdKey, string $recordIdKey): void
    {
        self::$project = $this->getProject(true);
        $this->waitForUsageStats();
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $databaseId = Id::unique();
        $containerId = Id::unique();
        $path = "/$api/$databaseId/$containers/$containerId";

        $response = $this->client->call(Client::METHOD_POST, "/$api", $headers, [
            'databaseId' => $databaseId,
            'name' => 'Staged usage',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_POST, "/$api/$databaseId/$containers", $headers, [
            $containerIdKey => $containerId,
            'name' => 'Staged usage',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_POST, "$path/$attributes/integer", $headers, [
            'key' => 'count',
            'required' => true,
        ]);
        $this->assertSame(202, $response['headers']['status-code']);
        $this->assertEventually(function () use ($path, $attributes, $headers) {
            $response = $this->client->call(Client::METHOD_GET, "$path/$attributes/count", $headers);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame('available', $response['body']['status']);
        });
        $response = $this->client->call(Client::METHOD_POST, "$path/$records", $headers, [
            $recordIdKey => 'single',
            'data' => ['count' => 1],
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        // Test for SUCCESS: an update and an upsert staged in a transaction are metered when staged, before any commit.
        $response = $this->client->call(Client::METHOD_POST, "/$api/transactions", $headers);
        $this->assertSame(201, $response['headers']['status-code']);
        $transactionId = $response['body']['$id'];
        $response = $this->client->call(Client::METHOD_PATCH, "$path/$records/single", $headers, [
            'data' => ['count' => 2],
            'transactionId' => $transactionId,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_PUT, "$path/$records/single", $headers, [
            'data' => ['count' => 3],
            'transactionId' => $transactionId,
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_GET, "/$api/transactions/$transactionId", $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('pending', $response['body']['status']);
        $this->assertSame(2, $response['body']['operations']);

        $usageHeaders = array_merge($headers, ['x-appwrite-key' => $this->getNewKey(['usage.read'])]);
        $this->assertEventually(function () use ($databaseId, $usageHeaders) {
            $response = $this->client->call(Client::METHOD_GET, '/usage/events', $usageHeaders, [
                'metrics' => ['databases.operations.writes'],
                'queries' => [Query::equal('resourceId', [$databaseId])->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(3, (int) array_sum(array_column($response['body']['metrics'][0]['points'], 'value')), 'writes: 1 for the create, 1 for the staged update, 1 for the staged upsert');
        }, 60_000, 500);
    }

    /**
     * @param array<string, string> $headers
     */
    private function createAlbumsWithTracks(string $api, string $databaseId, string $containers, string $attributes, string $containerIdKey, array $headers): string
    {
        $path = "/$api/$databaseId/$containers";

        $response = $this->client->call(Client::METHOD_POST, "/$api", $headers, [
            'databaseId' => $databaseId,
            'name' => 'Albums and tracks',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        foreach (['albums', 'tracks'] as $containerId) {
            $response = $this->client->call(Client::METHOD_POST, $path, $headers, [
                $containerIdKey => $containerId,
                'name' => $containerId,
            ]);
            $this->assertSame(201, $response['headers']['status-code']);
            $response = $this->client->call(Client::METHOD_POST, "$path/$containerId/$attributes/string", $headers, [
                'key' => 'name',
                'size' => 64,
                'required' => false,
            ]);
            $this->assertSame(202, $response['headers']['status-code']);
        }
        $response = $this->client->call(Client::METHOD_POST, "$path/albums/$attributes/relationship", $headers, [
            'related' . \ucfirst($containerIdKey) => 'tracks',
            'type' => RelationshipType::OneToMany->value,
            'twoWay' => true,
            'key' => 'tracks',
            'twoWayKey' => 'album',
            'onDelete' => RelationshipDeleteAction::Cascade->value,
        ]);
        $this->assertSame(202, $response['headers']['status-code']);
        $this->assertEventually(function () use ($path, $attributes, $headers) {
            foreach (["albums/$attributes/name", "albums/$attributes/tracks", "tracks/$attributes/name", "tracks/$attributes/album"] as $attribute) {
                $response = $this->client->call(Client::METHOD_GET, "$path/$attribute", $headers);
                $this->assertSame(200, $response['headers']['status-code']);
                $this->assertSame('available', $response['body']['status']);
            }
        });

        return $path;
    }

    public function testMessageResourceId(): void
    {
        self::$project = $this->getProject(true);
        $this->waitForUsageStats();
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $providers = [];
        foreach (['sent' => (int) System::getEnv('_APP_SMTP_PORT', '1025'), 'failed' => 1] as $outcome => $port) {
            $response = $this->client->call(Client::METHOD_POST, '/messaging/providers/smtp', $headers, [
                'providerId' => Id::unique(),
                'name' => 'Usage ' . $outcome,
                'host' => System::getEnv('_APP_SMTP_HOST', 'maildev'),
                'port' => $port,
                'username' => System::getEnv('_APP_SMTP_USERNAME', 'user'),
                'password' => System::getEnv('_APP_SMTP_PASSWORD', 'password'),
                'autoTLS' => false,
                'fromName' => 'Appwrite',
                'fromEmail' => 'usage@appwrite.io',
                'enabled' => true,
            ]);
            $this->assertSame(201, $response['headers']['status-code']);
            $providers[$outcome] = $response['body']['$id'];
        }

        $response = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => \uniqid() . '@appwrite.io',
            'password' => 'password',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $userId = $response['body']['$id'];

        $messages = [];
        foreach (['sent' => 2, 'failed' => 1] as $outcome => $recipients) {
            $targets = [];
            for ($i = 0; $i < $recipients; $i++) {
                $response = $this->client->call(Client::METHOD_POST, "/users/$userId/targets", $headers, [
                    'targetId' => Id::unique(),
                    'providerType' => 'email',
                    'providerId' => $providers[$outcome],
                    'identifier' => \uniqid() . '@appwrite.io',
                ]);
                $this->assertSame(201, $response['headers']['status-code']);
                $targets[] = $response['body']['$id'];
            }

            $response = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', $headers, [
                'messageId' => Id::unique(),
                'targets' => $targets,
                'subject' => 'Usage ' . $outcome,
                'content' => 'Usage attribution',
            ]);
            $this->assertSame(201, $response['headers']['status-code']);
            $messageId = $response['body']['$id'];
            $messages[$outcome] = $messageId;

            $this->assertEventually(function () use ($messageId, $outcome, $headers) {
                $response = $this->client->call(Client::METHOD_GET, "/messaging/messages/$messageId", $headers);
                $this->assertSame(200, $response['headers']['status-code']);
                $this->assertSame($outcome, $response['body']['status']);
            }, 30_000, 500);
        }

        $expected = [
            '' => [2, 1],
            $messages['sent'] => [2, 0],
            $messages['failed'] => [0, 1],
            $this->getProject()['$id'] => [0, 0],
            Id::unique() => [0, 0],
        ];
        $usageHeaders = array_merge($headers, ['x-appwrite-key' => $this->getNewKey(['usage.read'])]);
        foreach ($expected as $resourceId => $values) {
            $this->assertEventually(function () use ($resourceId, $values, $usageHeaders) {
                $response = $this->client->call(Client::METHOD_GET, '/usage/events', $usageHeaders, [
                    'metrics' => ['messages.sent', 'messages.failed'],
                    'queries' => $resourceId === '' ? [] : [
                        Query::equal('resourceType', ['message'])->toString(),
                        Query::equal('resourceId', [$resourceId])->toString(),
                    ],
                ]);
                $this->assertSame(200, $response['headers']['status-code']);
                foreach ($values as $index => $value) {
                    $this->assertEquals($value, array_sum(array_column($response['body']['metrics'][$index]['points'], 'value')), "Message '$resourceId': " . $response['body']['metrics'][$index]['metric']);
                }
            }, 60_000, 500);
        }

        $this->assertEventually(function () use ($messages, $usageHeaders) {
            $response = $this->client->call(Client::METHOD_GET, '/usage/events', $usageHeaders, [
                'metrics' => ['messages.sent'],
                'dimensions' => ['resourceId'],
                'queries' => [Query::equal('resourceType', ['message'])->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $points = array_column($response['body']['metrics'][0]['points'], 'value', 'resourceId');
            $this->assertSame([$messages['sent'] => 2], $points);
        }, 60_000, 500);
    }

    public function testNetworkInboundCountsTheRequestBody(): void
    {
        self::$project = $this->getProject(true);
        $this->waitForUsageStats();
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $response = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => \uniqid() . '@appwrite.io',
            'password' => 'password',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $userId = $response['body']['$id'];

        $padding = \str_repeat('a', 50_000);
        $response = $this->client->call(Client::METHOD_PATCH, "/users/$userId/prefs", $headers, [
            'prefs' => ['padding' => $padding],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', $headers, [
            'bucketId' => Id::unique(),
            'name' => 'Inbound',
        ]);
        $this->assertSame(201, $bucket['headers']['status-code']);

        $source = __DIR__ . '/../../../resources/logo.png';
        $upload = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucket['body']['$id'] . '/files', \array_merge($headers, [
            'content-type' => 'multipart/form-data',
        ]), [
            'fileId' => Id::unique(),
            'file' => new \CURLFile(\realpath($source), 'image/png', 'logo.png'),
        ]);
        $this->assertSame(201, $upload['headers']['status-code']);

        $usageHeaders = \array_merge($headers, ['x-appwrite-key' => $this->getNewKey(['usage.read'])]);
        $this->assertEventually(function () use ($usageHeaders, $padding) {
            $response = $this->client->call(Client::METHOD_GET, '/usage/events', $usageHeaders, [
                'metrics' => ['network.requests', 'network.inbound'],
                'queries' => [Query::equal('method', ['PATCH'])->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertEquals(1, \array_sum(\array_column($response['body']['metrics'][0]['points'], 'value')), 'the prefs update must be counted');
            $this->assertGreaterThanOrEqual(
                \strlen($padding),
                \array_sum(\array_column($response['body']['metrics'][1]['points'], 'value')),
                'network.inbound must count the request body, not only the headers',
            );
        }, 60_000, 500);

        $size = \filesize($source);
        $this->assertEventually(function () use ($usageHeaders, $size) {
            $response = $this->client->call(Client::METHOD_GET, '/usage/events', $usageHeaders, [
                'metrics' => ['network.requests', 'network.inbound'],
                'queries' => [Query::equal('method', ['POST'])->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertEquals(3, \array_sum(\array_column($response['body']['metrics'][0]['points'], 'value')), 'the user, bucket and file creations must be counted');
            $inbound = \array_sum(\array_column($response['body']['metrics'][1]['points'], 'value'));
            $this->assertGreaterThanOrEqual($size, $inbound, 'network.inbound must count the uploaded file');
            $this->assertLessThan(2 * $size, $inbound, 'network.inbound must count the uploaded file once');
        }, 60_000, 500);
    }

    public function testAuthEmailsAreMetered(): void
    {
        self::$project = $this->getProject(true);
        $this->waitForUsageStats();
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $email = \uniqid() . '@appwrite.io';

        // The project fixture sends through its own SMTP server, which is not counted.
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/email', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/smtp', $headers, ['enabled' => false]);
        $this->assertSame(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        // Nothing is sent to an address without an account.
        foreach ([$email, \uniqid() . '@appwrite.io'] as $recipient) {
            $response = $this->client->call(Client::METHOD_POST, '/account/recovery', $headers, [
                'email' => $recipient,
                'url' => 'http://localhost/recovery',
            ]);
            $this->assertSame(201, $response['headers']['status-code']);
        }

        $usageHeaders = \array_merge($headers, ['x-appwrite-key' => $this->getNewKey(['usage.read'])]);
        $this->assertEventually(function () use ($usageHeaders) {
            $response = $this->client->call(Client::METHOD_GET, '/usage/events', $usageHeaders, [
                'metrics' => ['network.requests', METRIC_AUTH_METHOD_EMAIL],
                'dimensions' => ['path'],
                'queries' => [Query::startsWith('path', '/v1/account/')->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            [$requests, $emails] = \array_map(
                fn (array $metric) => \array_column($metric['points'], 'value', 'path'),
                $response['body']['metrics'],
            );
            $this->assertEquals(['/v1/account/tokens/email' => 1, '/v1/account/tokens/magic-url' => 1, '/v1/account/recovery' => 2], $requests);
            $this->assertEquals(['/v1/account/tokens/magic-url' => 1, '/v1/account/recovery' => 1], $emails);
        }, 60_000, 500);
    }

    public function testListEventsRanksTopPaths(): void
    {
        self::$project = $this->getProject(true);
        $this->waitForUsageStats();
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $users = [];
        foreach (['busy' => 3, 'quiet' => 1] as $name => $reads) {
            $response = $this->client->call(Client::METHOD_POST, '/users', $headers, [
                'userId' => Id::unique(),
                'email' => \uniqid() . '@appwrite.io',
                'password' => 'password',
            ]);
            $this->assertSame(201, $response['headers']['status-code']);
            $users[$name] = $response['body']['$id'];

            for ($i = 0; $i < $reads; $i++) {
                $response = $this->client->call(Client::METHOD_GET, '/users/' . $users[$name], $headers);
                $this->assertSame(200, $response['headers']['status-code']);
            }
        }

        $usageHeaders = \array_merge($headers, ['x-appwrite-key' => $this->getNewKey(['usage.read'])]);
        $topPaths = function (int $limit, int $offset) use ($usageHeaders): array {
            $response = $this->client->call(Client::METHOD_GET, '/usage/events', $usageHeaders, [
                'metrics' => ['network.requests'],
                'dimensions' => ['path'],
                // Only filters the path projection holds, so the read ranks on the hash.
                'queries' => [
                    Query::startsWith('path', '/v1/users/')->toString(),
                ],
                'limit' => $limit,
                'offset' => $offset,
            ]);
            $this->assertSame(200, $response['headers']['status-code']);

            return \array_column($response['body']['metrics'][0]['points'], 'value', 'path');
        };

        $this->assertEventually(function () use ($topPaths, $users) {
            $this->assertSame([
                '/v1/users/' . $users['busy'] => 3,
                '/v1/users/' . $users['quiet'] => 1,
            ], $topPaths(2, 0));
        }, 60_000, 500);

        $this->assertSame(['/v1/users/' . $users['quiet'] => 1], $topPaths(1, 1));
    }

    public function testDeletedResourceStorageGaugeIsZeroed(): void
    {
        self::$project = $this->getProject(true);
        $this->waitForUsageStats();
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $resources = [
            'function' => ['/functions', ['functionId' => Id::unique(), 'name' => 'Deleted', 'runtime' => 'node-22', 'entrypoint' => 'index.js']],
            'site' => ['/sites', ['siteId' => Id::unique(), 'name' => 'Deleted', 'framework' => 'other', 'buildRuntime' => 'node-22']],
            'bucket' => ['/storage/buckets', ['bucketId' => Id::unique(), 'name' => 'Deleted']],
            'database' => ['/tablesdb', ['databaseId' => Id::unique(), 'name' => 'Deleted']],
        ];
        $deleted = [];
        foreach ($resources as $resourceType => [$path, $params]) {
            $response = $this->client->call(Client::METHOD_POST, $path, $headers, $params);
            $this->assertSame(201, $response['headers']['status-code'], \json_encode($response['body']));
            $resourceId = $response['body']['$id'];

            $response = $this->client->call(Client::METHOD_DELETE, $path . '/' . $resourceId, $headers);
            $this->assertSame(204, $response['headers']['status-code']);
            $deleted[$resourceType] = $resourceId;
        }

        $usageHeaders = \array_merge($headers, ['x-appwrite-key' => $this->getNewKey(['usage.read'])]);
        foreach ($deleted as $resourceType => $resourceId) {
            $this->assertEventually(function () use ($usageHeaders, $resourceType, $resourceId) {
                $response = $this->client->call(Client::METHOD_GET, '/usage/gauges', $usageHeaders, [
                    'metrics' => ['storage'],
                    'queries' => [
                        Query::equal('resourceType', [$resourceType])->toString(),
                        Query::equal('resourceId', [$resourceId])->toString(),
                    ],
                ]);
                $this->assertSame(200, $response['headers']['status-code']);
                $this->assertCount(1, $response['body']['metrics'][0]['points'], "a deleted $resourceType must leave a zero storage row");
                $this->assertEquals(0, $response['body']['metrics'][0]['points'][0]['value']);
            }, 60_000, 500);
        }
    }

    public function testActiveTeamsFollowTheirConfirmedMembers(): void
    {
        self::$project = $this->getProject(true);
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $users = [];
        $sessions = [];
        foreach (['active', 'inviter'] as $name) {
            $response = $this->client->call(Client::METHOD_POST, '/users', $headers, [
                'userId' => Id::unique(),
                'email' => \uniqid($name) . '@localhost.test',
                'password' => 'password',
            ]);
            $this->assertSame(201, $response['headers']['status-code'], \json_encode($response['body']));
            $users[$name] = $response['body'];

            $response = $this->client->call(Client::METHOD_POST, '/users/' . $users[$name]['$id'] . '/sessions', $headers);
            $this->assertSame(201, $response['headers']['status-code'], \json_encode($response['body']));
            $sessions[$name] = [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-session' => $response['body']['secret'],
            ];
        }

        // The active user's own team, and a team of the inviter's that the active user is only invited to.
        $response = $this->client->call(Client::METHOD_POST, '/teams', $headers, ['teamId' => Id::unique(), 'name' => 'Joined']);
        $this->assertSame(201, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_POST, '/teams/' . $response['body']['$id'] . '/memberships', $headers, [
            'userId' => $users['active']['$id'],
            'roles' => ['member'],
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertTrue($response['body']['confirm']);

        $response = $this->client->call(Client::METHOD_POST, '/teams', $sessions['inviter'], ['teamId' => Id::unique(), 'name' => 'Invited']);
        $this->assertSame(201, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_POST, '/teams/' . $response['body']['$id'] . '/memberships', $sessions['inviter'], [
            'email' => $users['active']['email'],
            'roles' => ['member'],
            'url' => 'http://localhost:5000/join-us#title',
        ]);
        $this->assertSame(201, $response['headers']['status-code'], \json_encode($response['body']));
        $this->assertFalse($response['body']['confirm']);

        $response = $this->client->call(Client::METHOD_POST, '/teams', $headers, ['teamId' => Id::unique(), 'name' => 'Idle']);
        $this->assertSame(201, $response['headers']['status-code']);

        // The active user's first request marks the teams they belong to.
        $response = $this->client->call(Client::METHOD_GET, '/account', $sessions['active']);
        $this->assertSame(200, $response['headers']['status-code']);

        $gauges = [];
        $projectId = $this->getProject()['$id'];
        run(function () use ($projectId, &$gauges): void {
            global $register;
            $authorization = new Authorization();
            $factory = $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), $authorization);
            $authorization->skip(function () use ($factory, $projectId, &$gauges): void {
                $platform = $factory->platform();
                $project = $platform->getDocument('projects', $projectId);
                $sweep = new class () extends StatsResources {
                    /** @return array<int, array<string, mixed>> */
                    public function sweep(Document $project, Database $dbForProject, Database $platform): array
                    {
                        return $this->count($project, $dbForProject, $platform, fn () => $dbForProject);
                    }
                };
                foreach ($sweep->sweep($project, $factory->project($project), $platform) as $gauge) {
                    $gauges[$gauge['metric']] = $gauge['value'];
                }
            });
        });

        /**
         * Test for SUCCESS
         */
        $this->assertSame(3, $gauges[METRIC_TEAMS]);
        $this->assertSame(1, $gauges[METRIC_TEAMS_DAU], 'only the team with a confirmed active member is active');
        $this->assertSame(1, $gauges[METRIC_TEAMS_WAU]);
        $this->assertSame(1, $gauges[METRIC_TEAMS_MAU]);
    }

    /**
     * Breaks every usage insert for the whole stack, so it runs in a lane of its own.
     */
    #[Group('usageOutage')]
    public function testUsageEventsSurviveAFailedInsert(): void
    {
        self::$project = $this->getProject(true);
        $this->waitForUsageStats();
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $usageHeaders = \array_merge($headers, ['x-appwrite-key' => $this->getNewKey(['usage.read'])]);

        $response = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => \uniqid() . '@appwrite.io',
            'password' => 'password',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $userId = $response['body']['$id'];

        $this->assertEventually(function () use ($usageHeaders) {
            $this->assertSame(1, $this->countRequests($usageHeaders, 'POST'), 'the user creation must be counted before the outage starts');
        }, 60_000, 500);

        $this->clickhouse('ALTER TABLE ' . self::USAGE_EVENTS_TABLE . ' ADD CONSTRAINT appwrite_e2e_outage CHECK 0 = 1');
        try {
            $response = $this->client->call(Client::METHOD_PATCH, "/users/$userId/prefs", $headers, [
                'prefs' => ['outage' => true],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);

            // Longer than the worker's batch window, so its insert runs and fails.
            \sleep(8);
        } finally {
            $this->clickhouse('ALTER TABLE ' . self::USAGE_EVENTS_TABLE . ' DROP CONSTRAINT appwrite_e2e_outage');
        }

        $this->assertEventually(function () use ($usageHeaders) {
            $this->assertSame(1, $this->countRequests($usageHeaders, 'PATCH'), 'a request made while usage inserts fail must be counted once they succeed again');
        }, 90_000, 1_000);
    }

    /** @param array<string, string> $headers */
    private function countRequests(array $headers, string $method): int
    {
        $response = $this->client->call(Client::METHOD_GET, '/usage/events', $headers, [
            'metrics' => ['network.requests'],
            'queries' => [Query::equal('method', [$method])->toString()],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        return (int) \array_sum(\array_column($response['body']['metrics'][0]['points'], 'value'));
    }

    private function clickhouse(string $statement): void
    {
        $dsn = new DSN(System::getEnv('_APP_CONNECTIONS_DB_USAGE', ''));
        $handle = \curl_init('http://' . $dsn->getHost() . ':' . $dsn->getPort() . '/?database=' . \ltrim($dsn->getPath(), '/'));
        \curl_setopt_array($handle, [
            CURLOPT_POST => true,
            CURLOPT_POSTFIELDS => $statement,
            CURLOPT_USERPWD => $dsn->getUser() . ':' . $dsn->getPassword(),
            CURLOPT_RETURNTRANSFER => true,
        ]);
        $body = \curl_exec($handle);
        $status = \curl_getinfo($handle, CURLINFO_RESPONSE_CODE);

        $this->assertSame(200, $status, 'ClickHouse refused: ' . $statement . ': ' . \var_export($body, true));
    }

    private function waitForUsageStats(): void
    {
        if (System::getEnv('_APP_USAGE_STATS', 'enabled') === 'disabled') {
            $this->markTestSkipped('Usage stats are disabled on this stack');
        }

        $project = $this->getProject();
        $key = $this->getNewKey(['health.read']);

        // HTTP health can pass while the ClickHouse usage schema is still initializing.
        $this->assertEventually(function () use ($project, $key) {
            $response = $this->client->call(Client::METHOD_GET, '/health/usage', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $project['$id'],
                'x-appwrite-key' => $key,
            ]);

            $this->assertSame(200, $response['headers']['status-code'], 'Usage storage must be ready before testing usage queries');
        }, 60_000, 500);
    }

    /** @param array<string, mixed> $parameters */
    private function call(string $path, array $parameters): array
    {
        $project = $this->getProject();
        $key = $this->getNewKey(['usage.read']);

        return $this->client->call(Client::METHOD_GET, $path, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $key,
        ], $parameters);
    }

    public function testDeploymentUsageIsAttributedToItsFunction(): void
    {
        if (System::getEnv('_APP_USAGE_STATS', 'enabled') === 'disabled') {
            $this->markTestSkipped('Usage stats are disabled on this stack');
        }

        self::$project = $this->getProject(true);
        $project = $this->getProject();
        $healthKey = $this->getNewKey(['health.read']);

        $this->assertEventually(function () use ($project, $healthKey) {
            $response = $this->client->call(Client::METHOD_GET, '/health/usage', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $project['$id'],
                'x-appwrite-key' => $healthKey,
            ]);

            $this->assertSame(200, $response['headers']['status-code'], 'Usage storage must be ready before the deployment is created');
        }, 60_000, 500);

        $function = $this->createFunction([
            'functionId' => Id::unique(),
            'name' => 'Deployment usage attribution',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
        ]);
        $this->assertSame(201, $function['headers']['status-code']);

        $deployment = $this->createDeployment($function['body']['$id'], [
            'code' => $this->packageFunction('basic'),
            'activate' => 'false',
        ]);
        $this->assertSame(202, $deployment['headers']['status-code']);

        $usageHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $this->getNewKey(['usage.read']),
        ];

        $this->assertEventually(function () use ($usageHeaders) {
            $response = $this->client->call(Client::METHOD_GET, '/usage/events', $usageHeaders, [
                'metrics' => ['functions.deployments'],
                'dimensions' => ['resourceType'],
            ]);

            $this->assertSame(200, $response['headers']['status-code']);
            $points = $response['body']['metrics'][0]['points'];
            $this->assertSame(['function'], \array_column($points, 'resourceType'), 'Deployment usage must be attributed to the owning function, not the project');
            $this->assertSame(1, (int) $points[0]['value']);
        }, 60_000, 500);
    }
}
